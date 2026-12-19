//! Game-side glue for the Redstone Pen SDK package: the pen click (draw, extend, bend,
//! widen, erase), the track power solve, the relays and the signal answers.
//!
//! Upstream keeps 24 wire segments in a block entity and recomputes each net from every
//! external neighbour. This port has one track per block, whose two or three arms (`axis` +
//! `bend`) and `power` are block-state properties, so the solve is a small worklist over the
//! tracks a neighbour change queued. It runs at [`level_tick_post`], where the level is in
//! place and a write works, and it is bounded by step and visit budgets.
//!
//! A track answers its power on its arms only. A track-to-track step costs one, a vanilla
//! redstone wire costs one, and any other source seeds its full strength (upstream's
//! `handleNetNeighborChanged`); a relay re-emits 15 from its output face. The relay's `facing`
//! is its output direction in this port (upstream's is the mounting face plus a rotation).
//!
//! The pen is an [`ItemPart`] because a click lands on **any** block: the pen draws a track on
//! the face it was clicked on, and a block-scoped part would only ever see the port's own five
//! blocks.
//!
//! Every state this module reads is decoded once into [`Decoded`] and cached by [`BlockState`]:
//! a `BlockPart` is handed a `&dyn LevelHost`, which can format a state but not read one
//! property, and the cached text parse keeps `block_signal` (asked very often) allocation-free
//! after its first call. A state's properties never change for one ordinal, so the cache cannot
//! go stale.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::sync::{LazyLock, Mutex, MutexGuard, OnceLock};

use mod_api::{
    AnalogOutputEvent, BlockChangedEvent, BlockKey, BlockMetadata, BlockPart, BlockSignalEvent,
    BlockState, BlockUpdateFlags, Direction, Flow, HasAnalogOutputEvent, Host, HostBlockStates,
    Identifier, InteractionResult, IsSignalSourceEvent, ItemKey, ItemPart, ItemStack,
    LeftClickBlockEvent, LevelHost, LevelRef, LevelTicksHost, NeighborChangedEvent,
    NeighbourUpdate, PlayerRef, Registrar, ServerHost, StateForPlacementEvent, SupportType,
    UseOnEvent,
};

use crate::runtime::{
    self, AnalogSource, BridgeAnswer, BridgeTarget, ClickAction, ClickMode, ClickedBlock, Dir,
    PULSE_TICKS, PenAttack, RELAY_OFF_DELAY_TICKS, RelayKind, RelayPhase, Shape, Supply,
    analog_output, bridge_aligned, bridge_answer, bridge_delayed_off, bridge_input, bridge_power,
    bridge_powered_sides, bridge_rotation, bridge_signal, click_action, connected, delivered_phase,
    pen_attack, placement_axis, relay_delayed_off, relay_edge, relay_facing, relay_notifies,
    relay_powered, relay_variant_signal, returned_material, supported, track_power, track_signal,
};

/// Entries one tick may apply; a safety budget against runaway feedback.
const MAX_DIRTY: usize = 4096;
/// Track recomputes one level tick may do (all its tracks together).
const MAX_STEPS: usize = 16_384;
/// Times one track may be recomputed in a single level tick.
const MAX_VISITS: u8 = 8;
/// The one track block this port ships (`RedstoneTrack.RedstoneTrackBlock`).
const TRACK_BLOCK: &str = "redstonepen:track";
/// The bridge relay (`ModContent`'s `bridge_relay`): a directional pass at input - 2.
const BRIDGE_BLOCK: &str = "redstonepen:bridge_relay";
/// The pen (`ModContent.initItems`); upstream's `quill` is the same item logic.
const PEN_ITEM: &str = "redstonepen:pen";
/// The quill: upstream's second `RedstonePenItem`, registered with no maximum durability
/// so its draws are paid from the inventory's redstone dust.
const QUILL_ITEM: &str = "redstonepen:quill";
/// The vanilla wire the pen can also draw into (`RedStoneWireBlock.POWER`).
const WIRE_BLOCK: &str = "minecraft:redstone_wire";
/// Air, the state an erased track takes.
const AIR_BLOCK: &str = "minecraft:air";
/// The pen's material, as upstream's `Items.REDSTONE` charge takes it.
const REDSTONE: &str = "minecraft:redstone";
/// The main inventory's slots (hotbar and backpack) where the charge is taken from.
const MAIN_INVENTORY_END: u32 = 36;

/// The registration keys, so a hot read compares identities instead of allocating a string.
/// Registration runs before any hook.
static TRACK_KEY: OnceLock<BlockKey> = OnceLock::new();
static RELAY_KEYS: OnceLock<[(BlockKey, RelayKind); 4]> = OnceLock::new();
static BRIDGE_KEY: OnceLock<BlockKey> = OnceLock::new();
static PEN_KEYS: OnceLock<[ItemKey; 2]> = OnceLock::new();

/// The decoded value of one of this port's block states.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Decoded {
    /// A track read from its state: its two or three arms and one power.
    Track { shape: Shape, power: u8 },
    /// A relay read from its state (`facing` is this port's output direction).
    Relay {
        kind: RelayKind,
        output: Dir,
        phase: RelayPhase,
    },
    /// The bridge relay read from its state: the face its pass answers on, the
    /// side its relay half answers on (upstream's front), the rotation that
    /// picked that side, the attenuated pass it stores and its relay half's
    /// latched power.
    Bridge {
        output: Dir,
        input: Dir,
        rotation: u8,
        power: u8,
        powered: bool,
    },
}

/// One state decoded, keyed by the state itself.
static DECODED: LazyLock<Mutex<HashMap<BlockState, Decoded>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

#[derive(Default)]
struct State {
    /// Tracks queued for the next power solve.
    tracks: BTreeSet<(String, [i32; 3])>,
    /// Relays queued for the next input evaluation.
    relays: BTreeSet<(String, [i32; 3])>,
    /// Bridge relays queued for the next pass evaluation.
    bridges: BTreeSet<(String, [i32; 3])>,
    /// Delayed relay writes (`scheduleTick(pos, this, 2)` upstream).
    pending: Pending,
    /// Positions this port is writing right now. The engine reports the write as
    /// `block_changed`; that is a state refinement, not a placement, so it must not seed
    /// another evaluation.
    writing: BTreeSet<(String, [i32; 3])>,
}

/// A write upstream would deliver with a 2-tick block tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Scheduled {
    ticks: u8,
    target: PendingTarget,
    write: PendingWrite,
    notify: bool,
}

/// The block a delayed write belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PendingTarget {
    /// One of the four relay variants.
    Relay(RelayKind),
    /// The bridge relay's front half.
    Bridge,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PendingWrite {
    /// Turn a plain/inverted relay's output off after the delay.
    Phase(RelayPhase),
    /// Clear a pulse relay's `STATE` after its 2-tick pulse.
    PulseClear,
    /// Drop the bridge's relay half to unpowered after the delay.
    BridgeOff,
}

/// The delayed relay writes, one per cell.
#[derive(Default)]
struct Pending {
    entries: BTreeMap<(String, [i32; 3]), Scheduled>,
}

impl Pending {
    /// Arm one delayed write, keeping an earlier deadline for the same cell (a pending tick
    /// is not re-armed, `hasScheduledTick` upstream).
    fn arm(
        &mut self,
        key: (String, [i32; 3]),
        ticks: u8,
        target: PendingTarget,
        write: PendingWrite,
        notify: bool,
    ) {
        if self.entries.len() < MAX_DIRTY {
            self.entries.entry(key).or_insert(Scheduled {
                ticks,
                target,
                write,
                notify,
            });
        }
    }

    /// Advance one level tick of `dimension`, answering the writes that are due.
    fn due(&mut self, dimension: &str) -> Vec<((String, [i32; 3]), Scheduled)> {
        let keys: Vec<(String, [i32; 3])> = self
            .entries
            .keys()
            .filter(|(dim, _)| dim == dimension)
            .cloned()
            .collect();
        let mut ready = Vec::new();
        for key in keys {
            let Some(pending) = self.entries.get_mut(&key) else {
                continue;
            };
            if pending.ticks > 1 {
                pending.ticks -= 1;
            } else {
                let done = *pending;
                self.entries.remove(&key);
                ready.push((key, done));
            }
        }
        ready
    }
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn state() -> MutexGuard<'static, Option<State>> {
    STATE
        .lock()
        .expect("the redstone pen state lock is never held across a panic")
}

fn with_state<R>(act: impl FnOnce(&mut State) -> R) -> R {
    let mut guard = state();
    act(guard.get_or_insert_with(State::default))
}

// ---------------------------------------------------------------------------
// Registration
// ---------------------------------------------------------------------------

/// Declare the keys this mod answers for and attach the two Parts: the signal/placement Part
/// to the track and the four relays, the click Part to the pen.
pub fn register(registrar: &mut dyn Registrar) {
    let track = registrar.block_key(TRACK_BLOCK);
    let _ = TRACK_KEY.set(track);
    registrar.block_part(track, SignalPart);

    let relays: [(BlockKey, RelayKind); 4] = std::array::from_fn(|index| {
        let kind = RelayKind::ALL[index];
        let key = registrar.block_key(kind.block_id());
        registrar.block_part(key, SignalPart);
        (key, kind)
    });
    let _ = RELAY_KEYS.set(relays);

    let bridge = registrar.block_key(BRIDGE_BLOCK);
    let _ = BRIDGE_KEY.set(bridge);
    registrar.block_part(bridge, SignalPart);

    // The keys are bound first: `item_part(item_key(id), part)` is a double `&mut` registrar.
    let pen = registrar.item_key(PEN_ITEM);
    let quill = registrar.item_key(QUILL_ITEM);
    let _ = PEN_KEYS.set([pen, quill]);
    registrar.item_part(pen, PenPart);
    registrar.item_part(quill, PenPart);
}

// ---------------------------------------------------------------------------
// Parts
// ---------------------------------------------------------------------------

/// The track's and the relays' scoped hooks: their signal, their placement state and the
/// neighbour change that queues them for the next solve.
struct SignalPart;

#[mod_api::horizon_part]
impl BlockPart for SignalPart {
    /// `block_signal`: a track answers its stored power on its arms, a relay 15 on its output
    /// face while powered. Both answer the direct (strong) query too, like upstream's
    /// `getDirectSignal`; the template block provides no conducted answer of its own.
    fn block_signal(&self, level: &dyn LevelHost, event: &mut BlockSignalEvent) {
        // `face` is this block's side that faces the reader, which is the direction the signal
        // travels (the SDK's `block_signal` doc). Measured in game: a relay with `facing=east`
        // lights a lamp to its east and leaves one to its west dark.
        let travel = dir(event.face);
        match decode(level, event.state) {
            Some(Decoded::Track { shape, power }) => {
                event.signal = track_signal(power, shape, travel);
            }
            Some(Decoded::Relay {
                kind,
                output,
                phase,
            }) => {
                event.signal = relay_variant_signal(kind, phase, output, travel);
            }
            Some(Decoded::Bridge {
                output,
                input,
                power,
                powered,
                ..
            }) => {
                event.signal = bridge_signal(power, powered, output, input, travel);
            }
            None => {}
        }
    }

    /// `has_analog_output`: a comparator reads a track on any face. The relays
    /// keep upstream's explicit `false` (`CircuitComponents.java:234-236`).
    fn has_analog_output(&self, level: &dyn LevelHost, event: &mut HasAnalogOutputEvent) {
        if matches!(decode(level, event.state), Some(Decoded::Track { .. })) {
            event.output = true;
        }
    }

    /// `analog_output`: the track's net power, clamped to the hook's 0..=15
    /// contract; a relay or bridge would answer its directional signal.
    fn analog_output(&self, level: &dyn LevelHost, event: &mut AnalogOutputEvent) {
        let travel = dir(event.face);
        let source = match decode(level, event.state) {
            Some(Decoded::Track { power, .. }) => AnalogSource::Track { power },
            Some(Decoded::Relay {
                kind,
                output,
                phase,
            }) => AnalogSource::Directional {
                signal: relay_variant_signal(kind, phase, output, travel),
            },
            Some(Decoded::Bridge {
                output,
                power,
                powered,
                input,
                ..
            }) => AnalogSource::Directional {
                signal: bridge_signal(power, powered, output, input, travel),
            },
            None => return,
        };
        event.output = analog_output(source);
    }

    /// `is_signal_source`: a track and a relay both answer the signal query, so redstone wire
    /// beside them connects.
    fn is_signal_source(&self, _level: &dyn LevelHost, event: &mut IsSignalSourceEvent) {
        if ours(event.state) {
            event.source = true;
        }
    }

    /// `neighborChanged`: queue the track or the relay for the next level tick.
    fn neighbor_changed(&self, _level: &mut dyn LevelTicksHost, event: &mut NeighborChangedEvent) {
        let dimension = event.dimension.key().id();
        let pos = xyz(event.pos);
        if is_track(event.state) {
            mark_track(dimension, pos);
        } else if relay_of(event.state).is_some() {
            mark_relay(dimension, pos);
        } else if is_bridge(event.state) {
            mark_bridge(dimension, pos);
        }
    }

    /// `getStateForPlacement`: a placed track is a straight track on the look's axis; a relay
    /// outputs away from the support it was clicked on.
    fn state_for_placement(
        &self,
        level: &dyn LevelHost,
        event: &mut StateForPlacementEvent<'_>,
    ) -> Option<Option<BlockState>> {
        if is_track(event.state) {
            let axis = placement_axis(
                dir(event.context.face),
                event.context.yaw,
                event.context.pitch,
            );
            let shape = Shape::straight(axis);
            let placed = level.state_with_property(event.state, "axis", shape.axis().name())?;
            let placed = level.state_with_property(placed, "bend", shape.bend_name())?;
            return Some(Some(level.state_with_property(placed, "power", "0")?));
        }
        if is_bridge(event.state) {
            let output = relay_facing(dir(event.context.face));
            let rotation = bridge_rotation(output, event.context.yaw, event.context.pitch);
            let placed = level.state_with_property(event.state, "facing", output.name())?;
            let placed = level.state_with_property(placed, "rotation", &rotation.to_string())?;
            let placed = level.state_with_property(placed, "powered", "false")?;
            return Some(Some(level.state_with_property(placed, "power", "0")?));
        }
        let kind = relay_of(event.state)?;
        let output = relay_facing(dir(event.context.face));
        let placed = level.state_with_property(event.state, "facing", output.name())?;
        let placed = level.state_with_property(placed, "powered", "false")?;
        // `state` is upstream's `STATE` latch: only the pulse and bistable variants carry it,
        // and a placed relay starts unlatched.
        let placed = if kind.has_state() {
            level.state_with_property(placed, "state", "0")?
        } else {
            placed
        };
        Some(Some(placed))
    }
}

/// The pen's click. It is the item's Part, not a block's: a click on a support lands on a
/// block this mod does not own.
struct PenPart;

#[mod_api::horizon_part]
impl ItemPart for PenPart {
    /// `use_on`: a pen click on a support draws a straight track on the clicked face; on a
    /// track it extends the clicked arm, bends a one-wired-arm net into a corner, widens a
    /// two-wired-arm net into a T on a side click, or erases. A sneak click is the erase
    /// modifier: it drops the clicked arm of a T and otherwise removes the cell.
    fn use_on(
        &self,
        host: mod_api::HostSide<'_>,
        event: &mut UseOnEvent<'_>,
    ) -> Option<InteractionResult> {
        let mod_api::HostSide::Server(host) = host else {
            // The client's copy only predicts; every write is the server's.
            return None;
        };
        if event.hand != mod_api::Hand::Main {
            return None;
        }
        pen_click(host, event)
    }
}

// ---------------------------------------------------------------------------
// The pen click
// ---------------------------------------------------------------------------

/// One pen click: draw, extend, bend, widen, narrow or erase, as upstream's
/// `RedstonePenItem.useOn` does with its own segment bookkeeping.
fn pen_click(host: &mut dyn ServerHost, event: &UseOnEvent<'_>) -> Option<InteractionResult> {
    let Some(keys) = PEN_KEYS.get() else {
        return None;
    };
    if !keys.contains(&event.stack.item()) {
        return None;
    }
    let face = dir_from_vector(event.face)?;
    let player = host.player(event.player)?;
    let level = player.level(host)?;
    let dimension = level.dimension().id(host)?;
    let pos = event.pos;
    let clicked = level.block_state(host, pos)?;
    if is_block(host, clicked, AIR_BLOCK) {
        return None;
    }
    // `isSecondaryUseActive` is the acting player's own sneak flag on the server, so a guest's
    // erase gesture works where the 0.1.0 local-key read could not see it.
    let mode = if player.is_secondary_use_active(host).unwrap_or(false) {
        ClickMode::Erase
    } else {
        ClickMode::Draw
    };
    if let Some(track_now) = track_at(host, clicked) {
        let wired = wired_arms(level, host, pos, track_now.shape);
        let action = click_action(track_now.shape, face, &wired, mode);
        // A removal hands the cell's material back, upstream's `pushRedstone`.
        let refund = returned_material(track_now.shape, action);
        return match action {
            ClickAction::Extend(arm) => {
                let target = arm.offset(pos);
                if !is_air(host, level, target) {
                    // The clicked arm's cell is occupied: consume the click.
                    return Some(InteractionResult::Success);
                }
                if !may_write_at(host, player, level, event.stack, pos, face, target)
                    || !can_draw(host, player, event.stack)
                {
                    return Some(InteractionResult::Success);
                }
                let state = new_track_state(host, Shape::straight(arm.axis()))?;
                write_block(host, level, &dimension, target, state, true).then(|| {
                    debit_draw(host, player, event.player, event.hand, event.stack);
                    mark_track(&dimension, target);
                    InteractionResult::Success
                })
            }
            ClickAction::Bend(shape) | ClickAction::Widen(shape) | ClickAction::Narrow(shape) => {
                if !may_write_at(host, player, level, event.stack, pos, face, pos) {
                    return Some(InteractionResult::Success);
                }
                // A widen adds an arm (material); a bend or a narrow only rewires.
                let widened = shape.arity() > track_now.shape.arity();
                if widened && !can_draw(host, player, event.stack) {
                    return Some(InteractionResult::Success);
                }
                let state = with_shape(host, clicked, shape)?;
                write_block(host, level, &dimension, pos, state, true).then(|| {
                    if widened {
                        debit_draw(host, player, event.player, event.hand, event.stack);
                    }
                    credit_return(host, player, event.player, event.hand, event.stack, refund);
                    mark_track(&dimension, pos);
                    mark_around_at(level, host, &dimension, pos);
                    InteractionResult::Success
                })
            }
            ClickAction::Erase => {
                let air = host.block_state_id(AIR_BLOCK)?;
                write_block(host, level, &dimension, pos, air, true).then(|| {
                    credit_return(host, player, event.player, event.hand, event.stack, refund);
                    // The neighbours have to drain; this write's own `block_changed` is
                    // swallowed by the `writing` sentinel.
                    mark_around_at(level, host, &dimension, pos);
                    InteractionResult::Success
                })
            }
            ClickAction::Refuse => Some(InteractionResult::Success),
        };
    }
    if mode == ClickMode::Erase {
        // The erase modifier never draws: a sneak click on a support is inert.
        return Some(InteractionResult::Success);
    }
    let target = face.offset(pos);
    if !is_air(host, level, target) {
        return None;
    }
    if !may_write_at(host, player, level, event.stack, pos, face, target)
        || !can_draw(host, player, event.stack)
    {
        return Some(InteractionResult::Success);
    }
    let (yaw, pitch) = look(host, event.player_entity_id);
    let axis = placement_axis(face, yaw, pitch);
    let state = new_track_state(host, Shape::straight(axis))?;
    write_block(host, level, &dimension, target, state, true).then(|| {
        debit_draw(host, player, event.player, event.hand, event.stack);
        mark_track(&dimension, target);
        InteractionResult::Success
    })
}

/// A left click on a block: a pen in the acting hand removes a track (the
/// erase gesture, with its material return) or a vanilla wire (one dust) and
/// refuses the dig; any other held item leaves the dig to the game.
///
/// Upstream's `RedstonePenItem.attack` (`:227-245`) runs from `canAttackBlock`,
/// which answers `false` for every block while the pen is held, so the vanilla
/// break never starts. The hook runs after the dig's reach, spawn-protection
/// and world-border checks but before the adventure restriction, so the build
/// permission is checked here (upstream's `handleBlockBreakAction` had already
/// returned for a restricted player before `canAttackBlock`).
pub fn left_click(host: &mut dyn ServerHost, event: &mut LeftClickBlockEvent) -> Flow {
    let Some(player) = host.players().acting_player() else {
        return Flow::Continue;
    };
    let Some(living) = host.living(player.entity()) else {
        return Flow::Continue;
    };
    let Some(pen_keys) = PEN_KEYS.get() else {
        return Flow::Continue;
    };
    // Upstream guesses the hand: the used one, then the main hand, then the off hand.
    let held = mod_api::Hand::BOTH.into_iter().find_map(|hand| {
        living
            .hand_item(&*host, hand)
            .filter(|stack| pen_keys.contains(&stack.item()))
            .map(|stack| (hand, stack))
    });
    let Some((hand, stack)) = held else {
        return Flow::Continue;
    };
    let clicked = if let Some(track) = track_at(&*host, event.state) {
        ClickedBlock::Track(track.shape)
    } else if is_block(&*host, event.state, WIRE_BLOCK) {
        ClickedBlock::Wire
    } else {
        ClickedBlock::Other
    };
    let held_id = stack.item().id(&*host);
    let attack = pen_attack(Some(held_id.as_str()), clicked, dir_from_vector(event.face));
    let Some(level) = player.level(&*host) else {
        return Flow::Cancel;
    };
    let Some(dimension) = level.dimension().id(&*host) else {
        return Flow::Cancel;
    };
    let pos = event.pos;
    // A restricted player (adventure) never reached upstream's attack either.
    let may_build = player.may_build(&*host) == Some(true);
    match attack {
        PenAttack::Allow => Flow::Continue,
        PenAttack::Refuse => Flow::Cancel,
        PenAttack::Wire => {
            if may_build
                && let Some(air) = host.block_state_id(AIR_BLOCK)
                && write_block(host, level, &dimension, pos, air, true)
            {
                credit_return(host, player, player.uuid(), hand, &stack, 1);
            }
            Flow::Cancel
        }
        PenAttack::Track { action, refund } => {
            if !may_build {
                return Flow::Cancel;
            }
            let wrote = match action {
                ClickAction::Narrow(shape) => with_shape(host, event.state, shape)
                    .is_some_and(|state| write_block(host, level, &dimension, pos, state, true)),
                ClickAction::Erase => host
                    .block_state_id(AIR_BLOCK)
                    .is_some_and(|air| write_block(host, level, &dimension, pos, air, true)),
                // The attack only ever narrows or erases.
                ClickAction::Extend(_)
                | ClickAction::Bend(_)
                | ClickAction::Widen(_)
                | ClickAction::Refuse => false,
            };
            if wrote {
                credit_return(host, player, player.uuid(), hand, &stack, refund);
                if matches!(action, ClickAction::Narrow(_)) {
                    mark_track(&dimension, pos);
                }
                mark_around_at(level, host, &dimension, pos);
            }
            Flow::Cancel
        }
    }
}

/// The pen's wear now: its damage from the held stack and its maximum from the item (the
/// content declares 256, upstream's durability). A pen with no maximum is not damageable.
fn pen_wear_now(host: &dyn ServerHost, stack: &ItemStack) -> runtime::PenWear {
    let view: &dyn Host = host;
    let max_damage = view.max_damage(stack.item()).unwrap_or(0);
    runtime::pen_wear(stack.damage(), max_damage)
}

/// Whether one click that adds material may proceed. Creative pays nothing. A damageable pen
/// spends its own durability, as upstream's `popRedstone` stores the redstone in the pen's
/// damage; a pen without a maximum falls back to the inventory dust the 0.2.1 review fix
/// charged. An already-spent pen draws nothing.
fn can_draw(host: &mut dyn ServerHost, player: PlayerRef, stack: &ItemStack) -> bool {
    let creative = player.is_creative(&*host).unwrap_or(false);
    if creative {
        return true;
    }
    match pen_wear_now(&*host, stack) {
        runtime::PenWear::Worn(_) | runtime::PenWear::Broken => {
            let view: &dyn Host = &*host;
            let max_damage = view.max_damage(stack.item()).unwrap_or(0);
            stack.damage() < max_damage
        }
        runtime::PenWear::None => dust_pays(host, player),
    }
}

/// The dust fallback for a pen without durability: the 0.2.1 charge out of the inventory.
fn dust_pays(host: &mut dyn ServerHost, player: PlayerRef) -> bool {
    runtime::draw_charge(false, count_redstone(host, player)).is_some()
}

/// Take one drawn segment's material after the write landed: the pen's durability where it is
/// damageable (the hand is emptied when it breaks, upstream's `setItemInHand(EMPTY)`), the
/// inventory's redstone otherwise. Creative pays nothing.
fn debit_draw(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    player_id: u128,
    hand: mod_api::Hand,
    stack: &ItemStack,
) {
    let creative = player.is_creative(&*host).unwrap_or(false);
    if creative {
        return;
    }
    match pen_wear_now(&*host, stack) {
        wear @ (runtime::PenWear::Worn(_) | runtime::PenWear::Broken) => {
            wear_pen(host, player_id, hand, stack, wear);
        }
        runtime::PenWear::None => {
            let Some(cost) = runtime::draw_charge(false, count_redstone(host, player)) else {
                return;
            };
            take_redstone(host, player, cost);
        }
    }
}

/// Spend one drawn segment of the pen's durability where the pen lives. A pen reaching its
/// maximum breaks: the hand is emptied, as upstream's `popRedstone` sets it to EMPTY.
fn wear_pen(
    host: &mut dyn ServerHost,
    player_id: u128,
    hand: mod_api::Hand,
    stack: &ItemStack,
    wear: runtime::PenWear,
) {
    match wear {
        runtime::PenWear::Worn(damage) => set_hand_damage(host, player_id, hand, damage),
        runtime::PenWear::Broken => {
            use mod_api::HostTransaction;
            let place = mod_api::ItemPlace::PlayerHand {
                player: player_id,
                hand,
            };
            let resource = mod_api::ItemResource::of(stack);
            let _ = host.transaction(|host, tx| {
                place.extract(host, tx, &resource, 1);
                Ok::<(), ()>(())
            });
        }
        runtime::PenWear::None => {}
    }
}

/// Write `damage` onto the stack in the player's hand, in its own transaction.
fn set_hand_damage(host: &mut dyn ServerHost, player_id: u128, hand: mod_api::Hand, damage: u32) {
    use mod_api::HostTransaction;
    let place = mod_api::ItemPlace::PlayerHand {
        player: player_id,
        hand,
    };
    let _ = host.transaction(|host, tx| {
        place.edit(host, tx, |held| held.set_damage(damage));
        Ok::<(), ()>(())
    });
}

/// Hand a removal's material back after the write landed, upstream's
/// `RedstonePenItem.pushRedstone`: the pen's damage (its stored redstone) is
/// repaired first, and only what a full repair leaves over becomes dust in the
/// inventory. Creative returns nothing, as the draw charge costs nothing.
fn credit_return(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    player_id: u128,
    hand: mod_api::Hand,
    stack: &ItemStack,
    amount: u32,
) {
    if amount == 0 || player.is_creative(&*host).unwrap_or(false) {
        return;
    }
    let max_damage = {
        let view: &dyn Host = host;
        view.max_damage(stack.item()).unwrap_or(0)
    };
    let (damage, dust) = match runtime::pen_return(stack.damage(), max_damage, amount) {
        runtime::MaterialReturn::None => return,
        runtime::MaterialReturn::Repair(damage) => (Some(damage), 0),
        runtime::MaterialReturn::RepairAndDust(dust) => (Some(0), dust),
        runtime::MaterialReturn::Dust(dust) => (None, dust),
    };
    if let Some(damage) = damage {
        set_hand_damage(host, player_id, hand, damage);
    }
    give_redstone(host, player, dust);
}

/// The player's redstone dust in the main inventory (hotbar and backpack).
fn count_redstone(host: &dyn ServerHost, player: PlayerRef) -> u32 {
    player
        .inventory_slots(host)
        .map(|slots| {
            slots
                .into_iter()
                .filter(|(slot, stack)| *slot < MAIN_INVENTORY_END && is_redstone(host, stack))
                .map(|(_, stack)| stack.count())
                .sum()
        })
        .unwrap_or(0)
}

/// Take up to `count` redstone dust from the main inventory; answers how many left it.
fn take_redstone(host: &mut dyn ServerHost, player: PlayerRef, count: u32) -> u32 {
    let Some(slots) = player.inventory_slots(host) else {
        return 0;
    };
    let mut wanted = count;
    let mut taken = 0;
    for (slot, stack) in slots {
        if wanted == 0 {
            break;
        }
        if slot >= MAIN_INVENTORY_END || !is_redstone(host, &stack) {
            continue;
        }
        let take = stack.count().min(wanted);
        let left = stack.count() - take;
        let next = if left == 0 {
            None
        } else {
            let mut next = stack;
            if next.set_count(left).is_err() {
                break;
            }
            Some(next)
        };
        if player.set_inventory_slot(host, slot, next).is_err() {
            break;
        }
        taken += take;
        wanted -= take;
    }
    taken
}

fn is_redstone(host: &dyn ServerHost, stack: &ItemStack) -> bool {
    stack.item().id(host) == REDSTONE
}

/// Put `count` redstone dust into the player's main inventory as upstream's
/// `Inventories.insert`/`give` does: fill existing dust stacks first, then the
/// first empty slot. A full inventory keeps the rest unreturned - the server host
/// has no drop helper, recorded in `notes.md` as the one reduction.
fn give_redstone(host: &mut dyn ServerHost, player: PlayerRef, count: u32) {
    if count == 0 {
        return;
    }
    let Some(slots) = player.inventory_slots(host) else {
        return;
    };
    let key = {
        let view: &dyn Host = host;
        Identifier::parse(REDSTONE)
            .ok()
            .and_then(|id| view.item_key(&id))
    };
    let Some(key) = key else {
        return;
    };
    let max = {
        let view: &dyn Host = host;
        view.max_stack_size(key).unwrap_or(64)
    };
    let mut left = count;
    let mut occupied = [false; MAIN_INVENTORY_END as usize];
    for (slot, stack) in slots {
        if slot >= MAIN_INVENTORY_END {
            continue;
        }
        occupied[slot as usize] = true;
        if left == 0 || !is_redstone(host, &stack) {
            continue;
        }
        let add = max.saturating_sub(stack.count()).min(left);
        if add == 0 {
            continue;
        }
        let grown = stack.count() + add;
        let mut next = stack;
        if next.set_count(grown).is_err() {
            continue;
        }
        if player.set_inventory_slot(host, slot, Some(next)).is_ok() {
            left -= add;
        }
    }
    if left == 0 {
        return;
    }
    if let Some(empty) = (0..MAIN_INVENTORY_END as usize).find(|slot| !occupied[*slot])
        && let Some(stack) = ItemStack::new(key, left.min(max))
    {
        let _ = player.set_inventory_slot(host, empty as u32, Some(stack));
    }
}

/// The player's right to write a track at a destination: the inputs of
/// [`runtime::may_edit`]. Unreadable answers refuse, so a stale handle never writes.
fn edit_rights(
    host: &dyn ServerHost,
    player: PlayerRef,
    level: LevelRef,
    stack: &ItemStack,
    clicked: [i32; 3],
    face: Dir,
) -> runtime::EditRights {
    let dedicated = host.dist() == mod_api::Dist::DedicatedServer;
    let view: &dyn Host = host;
    runtime::EditRights {
        may_build: player.may_build(view).unwrap_or(false),
        // Asked where the click landed: the engine resolves the position (a level it is not in,
        // an unloaded chunk) and answers None, which refuses.
        may_use_at: player
            .may_use_item_at(view, clicked, block_face(face), stack)
            .unwrap_or(false),
        border: level.world_border(view),
        dedicated,
        op: player.permission_level(view).unwrap_or(0) >= runtime::LEVEL_ADMINS,
        spawn_protection: if dedicated {
            spawn_protection_radius(host)
        } else {
            0
        },
        spawn: level.respawn_data(view).map(|data| data.pos),
        in_overworld: level
            .dimension()
            .id(view)
            .is_some_and(|id| id == "minecraft:overworld"),
    }
}

/// The server's `spawn-protection`, read beside the world directory.
fn spawn_protection_radius(host: &dyn ServerHost) -> i32 {
    let Some(root) = host
        .world_dir()
        .and_then(|dir| dir.parent().map(std::path::Path::to_path_buf))
    else {
        return runtime::VANILLA_SPAWN_PROTECTION;
    };
    match std::fs::read_to_string(root.join("server.properties")) {
        Ok(text) => runtime::spawn_protection_from(&text),
        Err(_) => runtime::VANILLA_SPAWN_PROTECTION,
    }
}

const fn block_face(face: Dir) -> mod_api::BlockFace {
    match face {
        Dir::Down => mod_api::BlockFace::Down,
        Dir::Up => mod_api::BlockFace::Up,
        Dir::North => mod_api::BlockFace::North,
        Dir::South => mod_api::BlockFace::South,
        Dir::West => mod_api::BlockFace::West,
        Dir::East => mod_api::BlockFace::East,
    }
}

/// Whether the player may write at `pos`: vanilla's `ServerLevel.mayInteract` gate, which the
/// direct `set_block` does not apply to an adjacent destination.
fn may_write_at(
    host: &dyn ServerHost,
    player: PlayerRef,
    level: LevelRef,
    stack: &ItemStack,
    clicked: [i32; 3],
    face: Dir,
    pos: [i32; 3],
) -> bool {
    runtime::may_edit(pos, &edit_rights(host, player, level, stack, clicked, face))
}

/// The clicker's look direction, from the entity the event names. A player the host cannot
/// reach falls back to yaw 0, pitch 0 — a level look along `+z`, which
/// [`placement_axis`](crate::runtime::placement_axis) reads as that face plane's `z` axis (or
/// its horizontal fallback on a face whose normal is `z`).
fn look(host: &dyn Host, player_entity_id: i32) -> (f32, f32) {
    u32::try_from(player_entity_id)
        .ok()
        .and_then(|id| host.entity(id))
        .and_then(|entity| entity.rotation(host))
        .map_or((0.0, 0.0), |[yaw, pitch]| (yaw, pitch))
}

// ---------------------------------------------------------------------------
// The level tick
// ---------------------------------------------------------------------------

/// End of the level tick: apply the queued delayed writes, relays and tracks of this level.
pub fn level_tick_post(host: &mut dyn ServerHost, level: LevelRef) {
    let Some(dimension) = level.dimension().id(host) else {
        return;
    };
    advance_pending(host, level, &dimension);
    solve_relays(host, level, &dimension);
    solve_bridges(host, level, &dimension);
    solve_tracks(host, level, &dimension);
}

/// Advance upstream's scheduled block ticks. A pending write lands two level ticks after it
/// was armed, like `scheduleTick(pos, this, 2)`.
fn advance_pending(host: &mut dyn ServerHost, level: LevelRef, dimension: &str) {
    let ready = with_state(|state| state.pending.due(dimension));
    for ((_, pos), pending) in ready {
        let Some(current) = level.block_state(host, pos) else {
            continue;
        };
        match pending.target {
            PendingTarget::Relay(kind) => {
                let Some(relay_now) = relay_at(host, current) else {
                    continue;
                };
                if relay_now.kind != kind {
                    continue;
                }
                // A delayed edge is re-decided from the input found now, as upstream's
                // scheduled `tick()` does; applying the captured phase would turn a relay
                // off after its input returned inside the window.
                let phase = match pending.write {
                    PendingWrite::Phase(captured) => {
                        let levels = relay_levels(level, host, pos, relay_now.output);
                        let powered = relay_powered(&levels);
                        let Some(phase) = delivered_phase(
                            relay_now.kind,
                            powered,
                            relay_now.phase,
                            Some(captured),
                        ) else {
                            continue;
                        };
                        phase
                    }
                    PendingWrite::PulseClear => RelayPhase {
                        powered: relay_now.phase.powered,
                        state: false,
                    },
                    PendingWrite::BridgeOff => continue,
                };
                let Some(new) = relay_state(host, current, relay_now.kind, relay_now.output, phase)
                else {
                    continue;
                };
                if write_block(host, level, dimension, pos, new, pending.notify) {
                    mark_around_at(level, host, dimension, pos);
                }
            }
            PendingTarget::Bridge => {
                if pending.write != PendingWrite::BridgeOff {
                    continue;
                }
                let Some(bridge_now) = bridge_at(host, current) else {
                    continue;
                };
                // The delivered tick rechecks the input it finds, like the relay above.
                if bridge_is_powered(level, &*host, pos, bridge_now.output, bridge_now.input) {
                    continue;
                }
                let Some(new) = with_bridge_powered(host, current, false) else {
                    continue;
                };
                if write_block(host, level, dimension, pos, new, pending.notify) {
                    mark_around_at(level, host, dimension, pos);
                }
            }
        }
    }
}

/// Re-evaluate the queued relays. A relay that switched marks its output neighbour, so the
/// first track past it re-strengthens in this same tick.
fn solve_relays(host: &mut dyn ServerHost, level: LevelRef, dimension: &str) {
    let batch: Vec<[i32; 3]> = with_state(|state| {
        let ready: Vec<(String, [i32; 3])> = state
            .relays
            .iter()
            .filter(|(dim, _)| dim == dimension)
            .cloned()
            .collect();
        for key in &ready {
            state.relays.remove(key);
        }
        ready.into_iter().map(|(_, pos)| pos).collect()
    });
    for pos in batch {
        let Some(current) = level.block_state(host, pos) else {
            continue;
        };
        let Some(relay_now) = relay_at(host, current) else {
            continue;
        };
        let levels = relay_levels(level, host, pos, relay_now.output);
        let powered = relay_powered(&levels);
        let before = relay_now.phase;
        let Some(next) = relay_edge(relay_now.kind, powered, before) else {
            // A pulse may have been placed (or loaded) with STATE=1; make sure its 2-tick
            // clear is still scheduled.
            arm_pulse_clear(dimension, pos, relay_now.kind, before);
            continue;
        };
        if relay_delayed_off(relay_now.kind, powered, before) {
            // Upstream leaves the state alone and schedules a 2-tick tick.
            with_state(|state| {
                state.pending.arm(
                    (dimension.to_owned(), pos),
                    RELAY_OFF_DELAY_TICKS,
                    PendingTarget::Relay(relay_now.kind),
                    PendingWrite::Phase(next),
                    true,
                );
            });
            continue;
        }
        let Some(new) = relay_state(host, current, relay_now.kind, relay_now.output, next) else {
            continue;
        };
        let notify = relay_notifies(relay_now.kind, powered, before);
        if write_block(host, level, dimension, pos, new, notify) {
            mark_around_at(level, host, dimension, pos);
            arm_pulse_clear(dimension, pos, relay_now.kind, next);
        }
    }
}

/// Schedule a pulse relay's `STATE` clear. A pending tick is not re-armed, so an earlier
/// deadline wins.
fn arm_pulse_clear(dimension: &str, pos: [i32; 3], kind: RelayKind, phase: RelayPhase) {
    if kind == RelayKind::Pulse && phase.state {
        with_state(|state| {
            state.pending.arm(
                (dimension.to_owned(), pos),
                PULSE_TICKS,
                PendingTarget::Relay(kind),
                PendingWrite::PulseClear,
                true,
            );
        });
    }
}

/// Re-evaluate the queued bridge relays: read the input side and store the
/// attenuated pass value, so `block_signal` can answer it from the state alone.
/// A bridge whose output face carries no wire, track or aligned bridge stores
/// zero: its pass is emitted into nothing.
fn solve_bridges(host: &mut dyn ServerHost, level: LevelRef, dimension: &str) {
    let batch: Vec<[i32; 3]> = with_state(|state| {
        let ready: Vec<(String, [i32; 3])> = state
            .bridges
            .iter()
            .filter(|(dim, _)| dim == dimension)
            .cloned()
            .collect();
        for key in &ready {
            state.bridges.remove(key);
        }
        ready.into_iter().map(|(_, pos)| pos).collect()
    });
    for pos in batch {
        let Some(current) = level.block_state(host, pos) else {
            continue;
        };
        let Some(bridge_now) = bridge_at(host, current) else {
            continue;
        };
        // The front relay half: POWERED is any of upstream's four sides.
        let powered_now =
            bridge_is_powered(level, &*host, pos, bridge_now.output, bridge_now.input);
        let mut next_powered = bridge_now.powered;
        if powered_now && !bridge_now.powered {
            next_powered = true;
        } else if bridge_delayed_off(powered_now, bridge_now.powered) {
            // Upstream sets POWERED on at once and schedules the 2-tick fall;
            // the delivered tick rechecks the input (`advance_pending`).
            with_state(|state| {
                state.pending.arm(
                    (dimension.to_owned(), pos),
                    RELAY_OFF_DELAY_TICKS,
                    PendingTarget::Bridge,
                    PendingWrite::BridgeOff,
                    true,
                );
            });
        }
        let target = bridge_target_at(&*host, level, pos, bridge_now.output, bridge_now.rotation);
        let next = match bridge_answer(target) {
            // An aligned bridge on the output face sits on the same net; the
            // downstream bridge reads through this one for its own input, so
            // this one still answers its pass.
            BridgeAnswer::Pass | BridgeAnswer::Through => bridge_power(bridge_supply(
                level,
                &*host,
                pos,
                bridge_now.input,
                bridge_now.output,
                bridge_now.rotation,
                0,
            )),
            BridgeAnswer::Dark => 0,
        };
        if next == bridge_now.power && next_powered == bridge_now.powered {
            continue;
        }
        let Some(new) = with_bridge_power(host, current, next) else {
            continue;
        };
        let Some(new) = with_bridge_powered(host, new, next_powered) else {
            continue;
        };
        if write_block(host, level, dimension, pos, new, true) {
            mark_around_at(level, host, dimension, pos);
        }
    }
}

/// Whether a side that can power a bridge emits toward it
/// (`RelayBlock.isPowered`, inherited; `CircuitComponents.java:458-465`).
fn bridge_is_powered(
    level: LevelRef,
    host: &dyn Host,
    pos: [i32; 3],
    output: Dir,
    input: Dir,
) -> bool {
    bridge_powered_sides(output, input)
        .into_iter()
        .any(|side| neighbour_signal(level, host, side.offset(pos), side) > 0)
}

/// Upstream's recursion guard for the bridge input read
/// (`power_update_recursion_level_ < 32`, `CircuitComponents.java:645`).
const BRIDGE_RECURSION_LIMIT: u8 = 32;

/// The power behind a bridge's input side. An aligned bridge neighbour is read
/// through to the input behind it (upstream `getInputPower`'s bridge branch,
/// `CircuitComponents.java:648-660`); a misaligned one answers nothing, and any
/// other neighbour is the ordinary per-side read.
fn bridge_supply(
    level: LevelRef,
    host: &dyn Host,
    from: [i32; 3],
    side: Dir,
    output: Dir,
    rotation: u8,
    depth: u8,
) -> u8 {
    let neighbour = side.offset(from);
    let Some(state) = level.block_state(host, neighbour) else {
        return 0;
    };
    if let Some(Decoded::Bridge {
        output: other_output,
        input: other_input,
        rotation: other_rotation,
        ..
    }) = decode_at(host, state)
    {
        if depth < BRIDGE_RECURSION_LIMIT
            && bridge_aligned(output, rotation, other_output, other_rotation)
        {
            return bridge_supply(
                level,
                host,
                neighbour,
                other_input,
                other_output,
                other_rotation,
                depth + 1,
            );
        }
        return 0;
    }
    neighbour_signal(level, host, neighbour, side)
}

/// What sits in the cell on a bridge's output face, classified for the pass.
fn bridge_target_at(
    host: &dyn Host,
    level: LevelRef,
    pos: [i32; 3],
    output: Dir,
    rotation: u8,
) -> BridgeTarget {
    let Some(state) = level.block_state(host, output.offset(pos)) else {
        return BridgeTarget::Open;
    };
    if is_block(host, state, WIRE_BLOCK) {
        return BridgeTarget::Wire;
    }
    if let Some(track_now) = track_at(host, state) {
        return BridgeTarget::Track {
            holds_arm: track_now.shape.has_arm(output.opposite()),
        };
    }
    if let Some(Decoded::Bridge {
        output: other_output,
        rotation: other_rotation,
        ..
    }) = decode_at(host, state)
    {
        return BridgeTarget::Bridge {
            aligned: bridge_aligned(output, rotation, other_output, other_rotation),
        };
    }
    BridgeTarget::Open
}

/// Recompute the queued tracks and everything a change reaches, in one tick.
fn solve_tracks(host: &mut dyn ServerHost, level: LevelRef, dimension: &str) {
    let mut queue: VecDeque<[i32; 3]> = with_state(|state| {
        let ready: Vec<(String, [i32; 3])> = state
            .tracks
            .iter()
            .filter(|(dim, _)| dim == dimension)
            .cloned()
            .collect();
        for key in &ready {
            state.tracks.remove(key);
        }
        ready.into_iter().map(|(_, pos)| pos).collect()
    });
    let mut visits: BTreeMap<[i32; 3], u8> = BTreeMap::new();
    let mut steps = MAX_STEPS;
    while let Some(pos) = queue.pop_front() {
        if steps == 0 {
            break;
        }
        let count = visits.entry(pos).or_insert(0);
        if *count >= MAX_VISITS {
            continue;
        }
        *count += 1;
        steps -= 1;
        let Some(current) = level.block_state(host, pos) else {
            continue;
        };
        let Some(track_now) = track_at(host, current) else {
            continue;
        };
        if !track_supported(host, level, pos) {
            // Upstream removes the track when no wire element is left
            // (`handleShapeUpdate` answers `getWireFlags() != 0`). The air
            // write is the port's own, so the sentinel swallows its
            // `block_changed` and the neighbours are queued by hand.
            let Some(air) = host.block_state_id(AIR_BLOCK) else {
                continue;
            };
            if write_block(host, level, dimension, pos, air, true) {
                mark_around_at(level, host, dimension, pos);
            }
            continue;
        }
        let ends = track_supply(level, host, pos, track_now.shape);
        let next = track_power(&ends);
        if next == track_now.power {
            continue;
        }
        let Some(new) = with_power(host, current, next) else {
            continue;
        };
        if !write_block(host, level, dimension, pos, new, true) {
            continue;
        }
        // Every track on one of the arms, and any relay reading this one.
        for arm in Dir::ALL {
            let neighbour_pos = arm.offset(pos);
            let Some(neighbour) = level.block_state(host, neighbour_pos) else {
                continue;
            };
            if let Some(neighbour_track) = track_at(host, neighbour) {
                if connected(track_now.shape, pos, neighbour_track.shape, neighbour_pos) {
                    queue.push_back(neighbour_pos);
                }
            } else if relay_of(neighbour).is_some() {
                mark_relay(dimension, neighbour_pos);
            } else if is_bridge(neighbour) {
                mark_bridge(dimension, neighbour_pos);
            }
        }
    }
}

/// Whether a track still has a supporting face: the pin's own face-support
/// query on each of the six sides, then the pure decision.
fn track_supported(host: &dyn Host, level: LevelRef, pos: [i32; 3]) -> bool {
    supported(support_faces(host, level, pos))
}

/// The six faces' support answers for a cell: each neighbour's face toward the
/// cell, exactly what upstream's `canBePlacedOnFace(state, world, pos, face)`
/// asks (`RedstoneTrack.java:346-355`).
fn support_faces(host: &dyn Host, level: LevelRef, pos: [i32; 3]) -> [Option<bool>; 6] {
    let mut faces = [None; 6];
    for (index, face) in Dir::ALL.iter().enumerate() {
        faces[index] = level.block_face_sturdy(
            host,
            face.offset(pos),
            block_face(face.opposite()),
            SupportType::Full,
        );
    }
    faces
}

/// Write `new` at `pos` and notify its neighbours. The `writing` sentinel hides the engine's
/// `block_changed` self-report from [`Hooks::block_changed`](crate::Mod).
fn write_block(
    host: &mut dyn ServerHost,
    level: LevelRef,
    dimension: &str,
    pos: [i32; 3],
    new: BlockState,
    notify: bool,
) -> bool {
    let key = (dimension.to_owned(), pos);
    with_state(|state| state.writing.insert(key.clone()));
    let wrote = level
        .set_block(
            host,
            pos,
            new,
            BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS,
        )
        .unwrap_or(false);
    // Also drop a sentinel the hook never consumed (a refused write), so it cannot swallow a
    // later placement.
    with_state(|state| state.writing.remove(&key));
    if wrote && notify {
        let _ = level.update_neighbors(host, pos, new, NeighbourUpdate::Neighbours);
    }
    wrote
}

// ---------------------------------------------------------------------------
// Queueing
// ---------------------------------------------------------------------------

fn mark_track(dimension: &str, pos: [i32; 3]) {
    with_state(|state| {
        if state.tracks.len() < MAX_DIRTY {
            state.tracks.insert((dimension.to_owned(), pos));
        }
    });
}

fn mark_relay(dimension: &str, pos: [i32; 3]) {
    with_state(|state| {
        if state.relays.len() < MAX_DIRTY {
            state.relays.insert((dimension.to_owned(), pos));
        }
    });
}

fn mark_bridge(dimension: &str, pos: [i32; 3]) {
    with_state(|state| {
        if state.bridges.len() < MAX_DIRTY {
            state.bridges.insert((dimension.to_owned(), pos));
        }
    });
}

/// Queue every track and relay beside `pos` from a `BlockPart`'s level: a removed source, a
/// newly placed block or a solved power can all change their answer.
fn mark_around(level: &dyn LevelHost, dimension: &str, pos: [i32; 3]) {
    for arm in Dir::ALL {
        let neighbour_pos = arm.offset(pos);
        let Some(neighbour) = level.block_state(neighbour_pos) else {
            continue;
        };
        if is_track(neighbour) {
            mark_track(dimension, neighbour_pos);
        } else if relay_of(neighbour).is_some() {
            mark_relay(dimension, neighbour_pos);
        } else if is_bridge(neighbour) {
            mark_bridge(dimension, neighbour_pos);
        }
    }
}

/// [`mark_around`] for the tick, where the level is a handle.
fn mark_around_at(level: LevelRef, host: &dyn Host, dimension: &str, pos: [i32; 3]) {
    for arm in Dir::ALL {
        let neighbour_pos = arm.offset(pos);
        let Some(neighbour) = level.block_state(host, neighbour_pos) else {
            continue;
        };
        if is_track(neighbour) {
            mark_track(dimension, neighbour_pos);
        } else if relay_of(neighbour).is_some() {
            mark_relay(dimension, neighbour_pos);
        } else if is_bridge(neighbour) {
            mark_bridge(dimension, neighbour_pos);
        }
    }
}

/// A block was placed, replaced or removed: seed the first evaluation and re-evaluate the
/// blocks around it. A state write of this port is not a placement.
pub fn block_changed(level: &dyn LevelHost, event: &mut BlockChangedEvent) {
    let dimension = event.dimension.key().id();
    let pos = xyz(event.pos);
    let key = (dimension.to_owned(), pos);
    if with_state(|state| state.writing.remove(&key)) {
        return;
    }
    if is_track(event.new) {
        mark_track(dimension, pos);
    } else if relay_of(event.new).is_some() {
        mark_relay(dimension, pos);
    } else if is_bridge(event.new) {
        mark_bridge(dimension, pos);
    }
    mark_around(level, dimension, pos);
}

// ---------------------------------------------------------------------------
// The signal model
// ---------------------------------------------------------------------------

/// The signal a block at `neighbour` gives toward a reader `away` in that direction: the game's
/// own `getSignal` read, so vanilla wire power, another mod's `block_signal` and this port's
/// own answers all count (the 0.1.0 glue rebuilt this from behaviour facts and could not see
/// another mod's answer).
fn neighbour_signal(level: LevelRef, host: &dyn Host, neighbour: [i32; 3], away: Dir) -> u8 {
    let clamp = |value: i32| u8::try_from(value.clamp(0, 15)).unwrap_or(0);
    let Some(state) = level.block_state(host, neighbour) else {
        return 0;
    };
    // One of this port's own blocks is read from its own state through the port's model, toward
    // the side this track is on: upstream's `getSignal`, without asking the engine to aggregate an
    // answer (the engine's aggregate passes the reading side the other way round, which is why the
    // hook inverts it). The model indexes its travel from the source.
    if let Some(decoded) = decode_at(host, state) {
        let travel = runtime::read_direction(away, runtime::ReadSide::TowardReader);
        return match decoded {
            Decoded::Track { shape, power } => {
                u8::try_from(track_signal(power, shape, travel)).unwrap_or(0)
            }
            Decoded::Relay {
                kind,
                output,
                phase,
            } => u8::try_from(relay_variant_signal(kind, phase, output, travel)).unwrap_or(0),
            Decoded::Bridge {
                output,
                input,
                power,
                powered,
                ..
            } => u8::try_from(bridge_signal(power, powered, output, input, travel)).unwrap_or(0),
        };
    }
    // A foreign block: `runtime::foreign_signal` measured which of the engine's two answers is its
    // own power at this pin, and that a conductor's plain answer only repeats what it receives.
    // The level query names the arm from the reader (vanilla's `direction`), so a directional
    // source answers on the arm it points into.
    let toward = direction(runtime::read_direction(
        away,
        runtime::ReadSide::TowardSource,
    ));
    let known = host
        .block_states()
        .name(state.block())
        .is_ok_and(runtime::vanilla_source);
    let plain = clamp(level.signal(host, neighbour, toward).unwrap_or(0));
    let conducted = clamp(level.direct_signal_to(host, neighbour).unwrap_or(0));
    runtime::foreign_signal(plain, conducted, known)
}

/// The arms of one track: a same-arm track step, a vanilla wire step, or a non-wire source at
/// full strength.
fn track_supply(level: LevelRef, host: &dyn Host, pos: [i32; 3], shape: Shape) -> Vec<Supply> {
    let mut ends = vec![Supply::None; shape.arity()];
    for (index, arm) in shape.arms().iter().enumerate() {
        let neighbour_pos = arm.offset(pos);
        let Some(neighbour) = level.block_state(host, neighbour_pos) else {
            continue;
        };
        let strength = neighbour_signal(level, host, neighbour_pos, *arm);
        if let Some(other) = track_at(host, neighbour) {
            // Only a track holding the arm that points back joins this arm.
            if connected(shape, pos, other.shape, neighbour_pos) {
                ends[index] = Supply::Track(strength);
            }
        } else if is_block(host, neighbour, WIRE_BLOCK) {
            ends[index] = Supply::Wire(strength);
        } else if strength > 0 {
            ends[index] = Supply::Source(strength);
        }
    }
    ends
}

/// Which of a track's arms reach a wired neighbour (a track pointing back, a vanilla wire, or a
/// powered source). The pen's bend gesture keeps the wired arm, and two wired arms widen the
/// net into a T.
fn wired_arms(level: LevelRef, host: &dyn Host, pos: [i32; 3], shape: Shape) -> Vec<bool> {
    let mut arms = vec![false; shape.arity()];
    for (index, arm) in shape.arms().iter().enumerate() {
        let neighbour_pos = arm.offset(pos);
        let Some(neighbour) = level.block_state(host, neighbour_pos) else {
            continue;
        };
        arms[index] = if let Some(other) = track_at(host, neighbour) {
            connected(shape, pos, other.shape, neighbour_pos)
        } else if is_block(host, neighbour, WIRE_BLOCK) {
            true
        } else {
            neighbour_signal(level, host, neighbour_pos, *arm) > 0
        };
    }
    arms
}

/// The five input sides of a relay: everything except its output face.
fn relay_levels(level: LevelRef, host: &dyn Host, pos: [i32; 3], output: Dir) -> [u8; 5] {
    let mut levels = [0u8; 5];
    let mut index = 0;
    for arm in Dir::ALL {
        if arm == output {
            continue;
        }
        let neighbour_pos = arm.offset(pos);
        levels[index] = neighbour_signal(level, host, neighbour_pos, arm);
        index += 1;
    }
    levels
}

// ---------------------------------------------------------------------------
// States: decoding (cached) and building
// ---------------------------------------------------------------------------

/// One of this port's states decoded through a `BlockPart`'s level.
fn decode(level: &dyn LevelHost, state: BlockState) -> Option<Decoded> {
    if let Some(hit) = cached(state) {
        return Some(hit);
    }
    remember(state, &level.state_string(state)?)
}

/// [`decode`] through a host, which is where the tick and the click read.
fn decode_at(host: &dyn Host, state: BlockState) -> Option<Decoded> {
    if let Some(hit) = cached(state) {
        return Some(hit);
    }
    remember(state, &host.block_state_string(state)?)
}

fn cached(state: BlockState) -> Option<Decoded> {
    DECODED
        .lock()
        .expect("the redstone pen decode cache is never held across a panic")
        .get(&state)
        .copied()
}

fn remember(state: BlockState, text: &str) -> Option<Decoded> {
    let (block, properties) = split_state(text)?;
    let decoded = decoded_from(block, &properties)?;
    DECODED
        .lock()
        .expect("the redstone pen decode cache is never held across a panic")
        .insert(state, decoded);
    Some(decoded)
}

/// A serialized state split into its block id and its properties
/// (`redstonepen:track[axis=y,bend=none,power=3]`).
fn split_state(text: &str) -> Option<(&str, Vec<(&str, &str)>)> {
    let (block, rest) = match text.split_once('[') {
        Some((block, rest)) => (block, Some(rest.strip_suffix(']')?)),
        None => (text, None),
    };
    let mut properties = Vec::new();
    for pair in rest.into_iter().flat_map(|rest| rest.split(',')) {
        let pair = pair.trim();
        if pair.is_empty() {
            continue;
        }
        properties.push(pair.split_once('=')?);
    }
    Some((block.trim(), properties))
}

/// The one of this port's states a serialized state names, or `None` for anything else.
fn decoded_from(block: &str, properties: &[(&str, &str)]) -> Option<Decoded> {
    let property = |key: &str| {
        properties
            .iter()
            .find(|(name, _)| *name == key)
            .map(|(_, value)| *value)
    };
    if block == TRACK_BLOCK {
        let axis = crate::runtime::Axis::from_name(property("axis")?)?;
        // A state written without `bend` is a straight track on its axis.
        let shape = Shape::from_bend(axis, property("bend").unwrap_or("none"))?;
        let power = property("power")?.parse::<u8>().ok()?.min(15);
        return Some(Decoded::Track { shape, power });
    }
    if block == BRIDGE_BLOCK {
        let output = Dir::from_name(property("facing")?)?;
        let rotation = property("rotation")?.parse::<u8>().ok()?;
        let power = property("power")?.parse::<u8>().ok()?.min(15);
        let powered = property("powered") == Some("true");
        return Some(Decoded::Bridge {
            output,
            input: bridge_input(output, rotation),
            rotation,
            power,
            powered,
        });
    }
    let kind = RelayKind::from_block_id(block)?;
    let output = Dir::from_name(property("facing")?)?;
    let phase = RelayPhase {
        powered: property("powered") == Some("true"),
        state: kind.has_state() && property("state") == Some("1"),
    };
    Some(Decoded::Relay {
        kind,
        output,
        phase,
    })
}

fn track_at(host: &dyn Host, state: BlockState) -> Option<TrackNow> {
    if !is_track(state) {
        return None;
    }
    match decode_at(host, state)? {
        Decoded::Track { shape, power } => Some(TrackNow { shape, power }),
        Decoded::Relay { .. } | Decoded::Bridge { .. } => None,
    }
}

fn relay_at(host: &dyn Host, state: BlockState) -> Option<RelayNow> {
    relay_of(state)?;
    match decode_at(host, state)? {
        Decoded::Relay {
            kind,
            output,
            phase,
        } => Some(RelayNow {
            kind,
            output,
            phase,
        }),
        Decoded::Track { .. } | Decoded::Bridge { .. } => None,
    }
}

/// A bridge relay read from its state: its output face, its input side, the
/// rotation that picked that side, its stored pass value and its front half's
/// latched power.
#[derive(Clone, Copy)]
struct BridgeNow {
    output: Dir,
    input: Dir,
    rotation: u8,
    power: u8,
    powered: bool,
}

/// A bridge relay read from its state.
fn bridge_at(host: &dyn Host, state: BlockState) -> Option<BridgeNow> {
    if !is_bridge(state) {
        return None;
    }
    match decode_at(host, state)? {
        Decoded::Bridge {
            output,
            input,
            rotation,
            power,
            powered,
        } => Some(BridgeNow {
            output,
            input,
            rotation,
            power,
            powered,
        }),
        Decoded::Track { .. } | Decoded::Relay { .. } => None,
    }
}

/// A track read from its state.
#[derive(Clone, Copy)]
struct TrackNow {
    shape: Shape,
    power: u8,
}

/// A relay read from its state.
#[derive(Clone, Copy)]
struct RelayNow {
    kind: RelayKind,
    output: Dir,
    phase: RelayPhase,
}

/// A fresh track state with `shape` (its arms) and `power`.
fn new_track_state(host: &dyn Host, shape: Shape) -> Option<BlockState> {
    let default = host.block_state_default(*TRACK_KEY.get()?)?;
    let metadata = host.block_states();
    let state = default.with(&metadata, "axis", shape.axis().name()).ok()?;
    let state = state.with(&metadata, "bend", shape.bend_name()).ok()?;
    state.with(&metadata, "power", "0").ok()
}

/// A track state with its `power` replaced.
fn with_power(host: &dyn Host, state: BlockState, power: u8) -> Option<BlockState> {
    let metadata = host.block_states();
    state
        .with(&metadata, "power", &power.min(15).to_string())
        .ok()
}

/// A bridge state with its stored pass value replaced.
fn with_bridge_power(host: &dyn Host, state: BlockState, power: u8) -> Option<BlockState> {
    let metadata = host.block_states();
    state
        .with(&metadata, "power", &power.min(15).to_string())
        .ok()
}

/// A bridge state with its front half's latched power replaced.
fn with_bridge_powered(host: &dyn Host, state: BlockState, powered: bool) -> Option<BlockState> {
    let metadata = host.block_states();
    state.with(&metadata, "powered", &powered.to_string()).ok()
}

/// A track state with its `shape` (`axis` and `bend`) replaced.
fn with_shape(host: &dyn Host, state: BlockState, shape: Shape) -> Option<BlockState> {
    let metadata = host.block_states();
    let state = state.with(&metadata, "axis", shape.axis().name()).ok()?;
    state.with(&metadata, "bend", shape.bend_name()).ok()
}

/// A relay state with its output face and phase replaced.
fn relay_state(
    host: &dyn Host,
    state: BlockState,
    kind: RelayKind,
    output: Dir,
    phase: RelayPhase,
) -> Option<BlockState> {
    let metadata = host.block_states();
    let state = state.with(&metadata, "facing", output.name()).ok()?;
    let state = state
        .with(
            &metadata,
            "powered",
            if phase.powered { "true" } else { "false" },
        )
        .ok()?;
    if kind.has_state() {
        return state
            .with(&metadata, "state", if phase.state { "1" } else { "0" })
            .ok();
    }
    Some(state)
}

// ---------------------------------------------------------------------------
// Identity and geometry helpers
// ---------------------------------------------------------------------------

/// Whether `state` is the track block.
fn is_track(state: BlockState) -> bool {
    TRACK_KEY.get().is_some_and(|key| *key == state.block())
}

/// The relay variant `state` is, if it is one of the four.
fn relay_of(state: BlockState) -> Option<RelayKind> {
    RELAY_KEYS.get().and_then(|keys| {
        keys.iter()
            .find(|(key, _)| *key == state.block())
            .map(|(_, kind)| *kind)
    })
}

/// Whether `state` is one of this port's five blocks.
fn ours(state: BlockState) -> bool {
    is_track(state) || relay_of(state).is_some() || is_bridge(state)
}

/// Whether `state` is the bridge relay block.
fn is_bridge(state: BlockState) -> bool {
    BRIDGE_KEY.get().is_some_and(|key| *key == state.block())
}

/// Whether `state` is the block registered under `id` (no allocation: the metadata table
/// borrows its name).
fn is_block(host: &dyn Host, state: BlockState, id: &str) -> bool {
    let metadata = host.block_states();
    metadata.name(state.block()).is_ok_and(|name| name == id)
}

fn is_air(host: &dyn Host, level: LevelRef, pos: [i32; 3]) -> bool {
    level.block_state(host, pos).is_some_and(|state| {
        is_block(host, state, AIR_BLOCK)
            || is_block(host, state, "minecraft:cave_air")
            || is_block(host, state, "minecraft:void_air")
    })
}

fn xyz(pos: mod_api::BlockPos) -> [i32; 3] {
    [pos.x, pos.y, pos.z]
}

fn dir(face: Direction) -> Dir {
    match face {
        Direction::Down => Dir::Down,
        Direction::Up => Dir::Up,
        Direction::North => Dir::North,
        Direction::South => Dir::South,
        Direction::West => Dir::West,
        Direction::East => Dir::East,
    }
}

fn direction(face: Dir) -> Direction {
    match face {
        Dir::Down => Direction::Down,
        Dir::Up => Direction::Up,
        Dir::North => Direction::North,
        Dir::South => Direction::South,
        Dir::West => Direction::West,
        Dir::East => Direction::East,
    }
}

fn dir_from_vector([x, y, z]: [i32; 3]) -> Option<Dir> {
    Some(match (x, y, z) {
        (0, -1, 0) => Dir::Down,
        (0, 1, 0) => Dir::Up,
        (0, 0, -1) => Dir::North,
        (0, 0, 1) => Dir::South,
        (-1, 0, 0) => Dir::West,
        (1, 0, 0) => Dir::East,
        _ => return None,
    })
}

/// `/redstonepen probe <pos>`: one line per face of the track or relay at `pos`, with the
/// neighbour, the game's plain and direct answers, the power it conducts, and the value this port
/// reads from it. Read-only: it decodes and queries, and writes nothing.
pub fn probe_line(host: &mut dyn ServerHost, pos: [i32; 3]) -> String {
    let Some(level) = host.level(host.dimension()) else {
        return "redstonepen probe: no level to read".to_owned();
    };
    let text = |state| host.block_state_string(state).unwrap_or_default();
    let Some(state) = level.block_state(&*host, pos) else {
        return format!(
            "redstonepen probe {},{},{}: not loaded",
            pos[0], pos[1], pos[2]
        );
    };
    let decoded = match decode_at(&*host, state) {
        Some(Decoded::Track { shape, power }) => {
            format!("track arms={:?} power={power}", shape.arms())
        }
        Some(Decoded::Relay {
            kind,
            output,
            phase,
        }) => format!("relay {kind:?} output={output:?} phase={phase:?}"),
        Some(Decoded::Bridge {
            output,
            input,
            rotation,
            power,
            powered,
        }) => format!(
            "bridge output={output:?} input={input:?} rotation={rotation} power={power} powered={powered}"
        ),
        None => "undecoded".to_owned(),
    };
    let mut line = format!(
        "redstonepen probe {},{},{} {} {decoded} best={} has={}",
        pos[0],
        pos[1],
        pos[2],
        text(state),
        level.best_neighbor_signal(&*host, pos).unwrap_or(-1),
        level.has_neighbor_signal(&*host, pos),
    );
    if track_at(&*host, state).is_some() {
        line.push_str(&format!(
            " | support={:?}",
            support_faces(&*host, level, pos)
        ));
    }
    let faces: Vec<Dir> = match track_at(&*host, state) {
        Some(track_now) => track_now.shape.arms().to_vec(),
        None => {
            if relay_at(&*host, state).is_some() || is_bridge(state) {
                Dir::ALL.to_vec()
            } else {
                return format!(
                    "redstonepen probe {},{},{}: not a track or relay",
                    pos[0], pos[1], pos[2]
                );
            }
        }
    };
    for face in faces {
        let beside = face.offset(pos);
        let neighbour = level.block_state(&*host, beside);
        let toward = direction(face.opposite());
        let plain = level.signal(&*host, beside, toward).unwrap_or(-1);
        let direct = level.direct_signal(&*host, beside, toward).unwrap_or(-1);
        let conducted = level.direct_signal_to(&*host, beside).unwrap_or(-1);
        let mine = level
            .direct_signal(&*host, pos, direction(face))
            .unwrap_or(-1);
        let mine_plain = level.signal(&*host, pos, direction(face)).unwrap_or(-1);
        line.push_str(&format!(
            " | {face:?} {} plain={plain} direct={direct} conducted={conducted} read={} mine={mine} mine_plain={mine_plain}",
            neighbour.map_or_else(|| "unloaded".to_owned(), text),
            neighbour.map_or(0, |_| neighbour_signal(level, &*host, beside, face)),
        ));
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_state_text_splits_into_its_block_and_properties() {
        let (block, properties) =
            split_state("redstonepen:track[axis=y,bend=north_west,power=14]").expect("a state");
        assert_eq!(block, "redstonepen:track");
        assert_eq!(
            properties,
            vec![("axis", "y"), ("bend", "north_west"), ("power", "14")]
        );
    }

    #[test]
    fn a_state_text_without_properties_has_none() {
        let (block, properties) = split_state("minecraft:stone").expect("a state");
        assert_eq!(block, "minecraft:stone");
        assert!(properties.is_empty());
    }

    #[test]
    fn a_track_text_decodes_to_its_arms_and_its_power() {
        let decoded = decoded_from(
            "redstonepen:track",
            &[("axis", "y"), ("bend", "north_west"), ("power", "14")],
        )
        .expect("a track");
        let Decoded::Track { shape, power } = decoded else {
            panic!("a track, not {decoded:?}");
        };
        assert_eq!(shape.bend_name(), "north_west");
        assert_eq!(shape.arms(), &[Dir::North, Dir::West]);
        assert_eq!(power, 14);
    }

    #[test]
    fn a_track_text_without_bend_is_straight_on_its_axis() {
        let decoded =
            decoded_from("redstonepen:track", &[("axis", "x"), ("power", "3")]).expect("a track");
        let Decoded::Track { shape, power } = decoded else {
            panic!("a track, not {decoded:?}");
        };
        assert_eq!(shape.bend_name(), "none");
        assert_eq!(shape.axis().name(), "x");
        assert_eq!(power, 3);
    }

    #[test]
    fn a_relay_text_decodes_to_its_output_and_phase() {
        let decoded = decoded_from(
            "redstonepen:pulse_relay",
            &[("facing", "east"), ("powered", "true"), ("state", "1")],
        )
        .expect("a relay");
        assert_eq!(
            decoded,
            Decoded::Relay {
                kind: RelayKind::Pulse,
                output: Dir::East,
                phase: RelayPhase {
                    powered: true,
                    state: true,
                },
            }
        );
    }

    #[test]
    fn a_relay_without_a_state_latch_reads_no_latch() {
        let decoded = decoded_from(
            "redstonepen:relay",
            &[("facing", "up"), ("powered", "false"), ("state", "1")],
        )
        .expect("a relay");
        assert_eq!(
            decoded,
            Decoded::Relay {
                kind: RelayKind::Plain,
                output: Dir::Up,
                phase: RelayPhase {
                    powered: false,
                    state: false,
                },
            }
        );
    }

    #[test]
    fn a_foreign_block_text_decodes_to_nothing() {
        assert_eq!(decoded_from("minecraft:stone", &[]), None);
        assert_eq!(decoded_from("redstonepen:track", &[("power", "1")]), None);
    }

    #[test]
    fn an_earlier_deadline_wins_over_a_later_arm() {
        let mut pending = Pending::default();
        let key = ("minecraft:the_end".to_owned(), [1, 2, 3]);
        let first = RelayPhase {
            powered: false,
            state: false,
        };
        pending.arm(
            key.clone(),
            RELAY_OFF_DELAY_TICKS,
            PendingTarget::Relay(RelayKind::Plain),
            PendingWrite::Phase(first),
            true,
        );
        pending.arm(
            key.clone(),
            9,
            PendingTarget::Relay(RelayKind::Inverted),
            PendingWrite::PulseClear,
            false,
        );
        let scheduled = pending.entries.get(&key).expect("the armed entry");
        assert_eq!(scheduled.ticks, RELAY_OFF_DELAY_TICKS);
        assert_eq!(scheduled.target, PendingTarget::Relay(RelayKind::Plain));
        assert_eq!(scheduled.write, PendingWrite::Phase(first));
    }

    #[test]
    fn a_pending_write_lands_two_ticks_after_it_is_armed() {
        let mut pending = Pending::default();
        let key = ("minecraft:the_end".to_owned(), [4, 5, 6]);
        pending.arm(
            key.clone(),
            2,
            PendingTarget::Relay(RelayKind::Plain),
            PendingWrite::Phase(RelayPhase::default()),
            true,
        );
        assert!(
            pending.due("minecraft:the_end").is_empty(),
            "one tick to go"
        );
        assert_eq!(
            pending.due("minecraft:the_end").len(),
            1,
            "due on the second"
        );
        assert!(pending.entries.is_empty(), "and forgotten afterwards");
    }

    #[test]
    fn another_dimension_does_not_advance_a_deadline() {
        let mut pending = Pending::default();
        pending.arm(
            ("minecraft:overworld".to_owned(), [0, 0, 0]),
            2,
            PendingTarget::Relay(RelayKind::Plain),
            PendingWrite::Phase(RelayPhase::default()),
            true,
        );
        for _ in 0..3 {
            assert!(pending.due("minecraft:the_end").is_empty());
        }
        assert_eq!(pending.entries.len(), 1);
    }
}
