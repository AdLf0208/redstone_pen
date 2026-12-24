# Redstone Pen — Horizon port notes

Ported from **Redstone Pen 1.11.42** (`stfwi/redstonepen`, MIT), Minecraft Java
1.21.1 NeoForge, onto Horizon pin `c9d474d` / horizon-mixins `d9c83d7`.
**Local-only** until the MIT licence's derivative permission *and* the
maintainer's approval (ARCHITECTURE.md §8).

## Scope and the documented simplification

Upstream is a pen that draws thin redstone tracks on block faces. The track
block's block entity holds **24 independent wire segments** (four in-plane
directions on each of six faces), **6 face connectors** and **6 × 4 bits of
per-face power** (`RedstoneTrack.java:71-78`, `:117-158`). A Minecraft block
state cannot express that, so this slice ships **one track per block with two
or three arms**:

- a block state `axis` (x, y or z), `bend` (`none` for a straight track, one
  of 12 corner arm pairs, or one of 20 T arm triples) and `power` ∈ 0..15 →
  3 × 33 × 16 = **1584 states**, 35 blockstate variants;
- two **opposite** arms are a straight track, two **perpendicular** arms are a
  corner, and **three distinct arms are a T** (a net of three arms at one
  power, upstream's `updateConnections`); there are still no multiple tracks,
  centre connectors or per-face/attachment multiplicity, and no fourth arm;
- the pen draws a straight track on the clicked face, extends the clicked arm,
  bends a one-wired-arm track on a side click, **widens a two-wired-arm track
  into a T**, and erases: a plain click across an unwired track, or a **sneak
  click on any wired track** (the explicit erase modifier);
- slice 2 adds the **inverted, pulse and bistable relays** (separate blocks,
  like upstream); the plain relay remains the slice-1 re-strengthener. The
  bridge relay is still out of scope (see gaps).

The signal rules themselves stay upstream's: a track answers its power on its
arms, a track-to-track step costs one, a vanilla redstone wire step costs one,
any other source seeds its full strength, and a relay re-emits 15 from one
output face.

## Upstream behaviour (file:line)

| Behaviour | Upstream |
|---|---|
| Track registration (`noCollission().instabreak().dynamicShape().randomTicks()`) | `ModContent.java:39-45` |
| Pen/quill registration (stack 1; pen durability 256) | `ModContent.java:127-132` |
| Relay registration | `ModContent.java:59-66` |
| 24 wire bits, 6 connectors, 6 face powers | `RedstoneTrack.java:71-78` |
| Segment ↔ face/direction map, internal edges | `RedstoneTrack.java:117-158` |
| Internal-edge segments are one net with one power on both internal sides | `RedstoneTrack.java:1146-1312` (edges `:1165-1180`, net `:1219-1312`) |
| A net's power copies to every internal side; a vanilla-wire answer is −1 | `RedstoneTrack.java:1103-1106`, `:780-793` |
| Same-face segments (a flat corner) are one net | `RedstoneTrack.java:1219-1312` |
| Track shape and empty collision | `RedstoneTrack.java:236-260`, `:394-408` |
| `canBePlacedOnFace`, `dropList` | `RedstoneTrack.java:346-355`, `:371-378` |
| `getSignal` / `getDirectSignal` / `isSignalSource` | `RedstoneTrack.java:430-440` |
| Track power on a net, vanilla wire −1 | `RedstoneTrack.java:780-793` |
| Net solve: track/wire −1, bridge relay/other source unchanged | `RedstoneTrack.java:1062-1134` |
| Placement + first segment; pen click | `RedstonePenItem.java:107-151` |
| A drawn segment auto-joins the adjacent ones that point back (the corner gesture) | `RedstoneTrack.java:838-857`, `:886-944` |
| Add/remove segments, material use, last-wire removal | `RedstoneTrack.java:551-587`, `:886-944` |
| Empty-hand remove, left-click remove | `RedstoneTrack.java:473-477`, `RedstonePenItem.java:227-245` |
| Relay powered from all non-output sides; 15 on output; 2-tick fall | `CircuitComponents.java:458-505` |
| Inverted relay: 15 while unpowered; 2-tick delay turning the output off | `CircuitComponents.java:512-549` |
| Bistable relay: toggles `STATE` on a rising input edge, holds on falling | `CircuitComponents.java:552-584` |
| Pulse relay: `STATE` high for 2 ticks after a rising edge, then clears | `CircuitComponents.java:587-628` |
| Bridge relay input −2, left-to-right pass | `CircuitComponents.java:631-739` |

The full extraction is in
[`../_shared/upstream/redstonepen/FINDINGS.md`](../_shared/upstream/redstonepen/FINDINGS.md).
Slice 2 re-read `CircuitComponents.java:456-628` at `f8a37d5…` for the four
relay classes; the clone was deleted again after the line-numbered extraction
above.

## Port structure

| Path | Role |
|---|---|
| `mixins/redstonepen/runtime.rs` | pure model: `Dir`, `Axis`, `Shape` (two or three arms), `ClickMode`, `ClickAction`, `Supply`, `RelayKind`, `RelayPhase`, `placement_axis`, `click_action`, `connected`, `track_power`, `track_signal`, `relay_output`, `relay_variant_signal`, `relay_edge`, `relay_delayed_off`, `relay_notifies`, `relay_*`; 78 unit tests in all (runtime + support) |
| `mixins/redstonepen/support.rs` | game glue: pen click (draw, extend, bend, widen, sneak erase), signal reads, dirty sets, bounded level-tick solve |
| `mixins/redstonepen/{signal,source,neighbor,changed,state_for_placement,use_item_on,tick_post}.rs` | one hook adapter each |
| `mixins/redstonepen/horizon-mixin.toml` | two `[[module]]`s + seven `[[injection]]`s |
| `content/` | content mod (`horizon-mod.toml`, assets, data) for the pen, the track block (straight, 12 corners and 20 Ts) and all four relays |
| `content/redstonepen.hmod` | built deliverable (see the verification table) |
| `tools/` | stage/check/test/build, e2e, binding check, packaging |

### Hook map (pin `c9d474d`)

| Injection | Hook | What it does |
|---|---|---|
| `block-signal` | `block_signal` | a track answers `power` on all its arms; a relay 15 on its output; direct and weak both (upstream `getDirectSignal` = `getSignal`) |
| `signal-source` | `is_signal_source` | tracks and relays |
| `neighbor-changed` | `neighbor_changed` | queue the track/relay for the next level tick |
| `block-changed` | `block_changed` | first evaluation + re-evaluate the neighbours, with the `writing` sentinel so `native_set_block`'s self-report is not a placement |
| `state-for-placement` | `state_for_placement` | a placed track is a straight track on the look's axis; a relay outputs away from the support |
| `use-item-on` | `use_item_on` | pen: draw on the clicked face, extend an arm, bend a one-wired-arm track, widen a two-wired-arm track into a T, sneak-erase |
| `level-tick-post` | `level_tick_post` | bounded relay/track solve and the neighbour notification |

### Signal model (runtime.rs)

- `Supply::{None,Track,Wire,Source}` + `supply_power` (`runtime.rs:447`):
  `Track(p)`/`Wire(p)` → `p-1`, `Source(p)` → `p`, `None` → 0.
- `track_power` (`:457`): the strongest arm of the net, over however many arms
  it has (2 or 3).
- `track_signal` (`:466`): answer on any of the track's arms (a corner on both,
  a straight track on its two axis faces, a T on all three).
- `Shape` (`:145-260`): two or three canonically ordered arms at one power
  (`straight`, `corner`, `tee`); `arms`, `arity`, `has_arm`,
  `bend_name`/`from_bend` (the state's `bend` value), `axis` (the state's
  `axis`). `CORNER_NAMES` (`:270`) and `TEE_NAMES` (`:286`) are the 12 + 20
  property names.
- `relay_output`/`relay_variant_signal` (`:542`, `:554`): the per-variant output
  face truth table.
- `relay_input`/`relay_powered` (`:475`): max of the five input sides.
- `placement_axis` (`:622`): project the look onto the clicked face's plane,
  dominant in-plane axis; a look along the normal falls back to the horizontal
  axis (x on N/S walls, z on E/W walls and floors).
- `click_action` (`:373`): an arm click extends; a side click bends a track
  with exactly one wired arm (keeping it and refusing its back), adds a third
  arm when both arms are wired (a T), refuses a fourth arm, and erases an
  unwired track. `ClickMode::Erase` (the sneak modifier, `:339`) drops the
  clicked arm of a T (`Narrow`, `erase_action`/`drop_arm` at `:413`/`:421`) or
  removes the cell.
- `connected` (`:681`): `other` is on one of this shape's arms **and** the
  other shape holds the arm that points back.
- `relay_facing` (`:690`): output away from the support.

### Corner and T model (slices 3-4)

Upstream does not have a "corner block": its block entity holds one wire
segment per (face, in-plane direction), and segments are joined by
`INTERNAL_EDGE_CONNECTION_MAPPING` (perpendicular faces meeting at a block
edge, `RedstoneTrack.java:145-160`) or by sharing a face. `updateConnections`
groups those segments into nets (`:1146-1316`), and every net has one power
copied to all its internal sides (`:1103-1106`; `net.power` is the strongest
internal side at `:1312`). A net of two segments is therefore exactly **two
arms at one power**, and a net of three is **three arms at one power** — the
model this slice uses:

- `Shape::straight(axis)` is two opposite arms, `Shape::corner(a, b)` two
  perpendicular arms, and `Shape::tee(a, b, c)` three distinct arms;
  3 + 12 + C(6,3)=20 = **35 shapes**. That is the largest net a block state
  can hold here: a fourth arm needs 15 more bend values and 2304 states, over
  the ~2000 budget.
- A corner and a T answer and feed on all arms with the same power (in on one
  arm, out on the others), and a track step costs one once per block, so a T
  fed on its west arm reads 15 (west straight), **14** (the T), 13 (east
  straight) and 13 (south branch) — both derived arms are equal, and each arm
  is independent: cutting one leaves the other lit (see the e2e).
- The content state is the template's `axis` plus the declared `bend` (33
  values: `none` + 12 pairs + 20 triples) plus `power` → **1584 states**, 35
  blockstate variants, all bound. `axis` is redundant for a corner or T, but
  `shapes` in a content file must be keyed on a **template** property, and
  `minecraft:basalt` (a behaviour-free `RotatedPillarBlock` with `axis`) is the
  only property a thin collision shape can follow; the corner's/T's collision
  bar follows its first arm while the model shows all arms exactly.
- The pen's corner gesture mirrors upstream's `modifySegments` add
  (`RedstoneTrack.java:826-857`, `:934-944`): clicking a track on a face that
  is not an arm adds that arm (upstream adds the clicked in-plane segment and
  the adjacent segments that point back). This slice keeps the arm that is
  already wired and drops the unwired one; with **both** arms wired the click
  adds the clicked face as a third arm, which is the T draw gesture; a fourth
  arm is refused. Clicking an arm extends a straight track into the next cell.
- The erase gesture mirrors upstream's separate remove path
  (`useWithoutItem` `:473-477`, the pen's `attack` `RedstonePenItem.java:227-245`,
  both `modifySegments(..., no_add=true, no_remove=false)`): a **sneak click**
  with the pen drops the clicked arm of a T, or removes the whole cell.
  Upstream removes the clicked segment; this port's cell has at most four
  arms, and since 0.2.21 removing one arm of a pair leaves the one-arm stub
  (six bend values, 2592 states), so the cell is cleared only when its last
  arm goes. A sneak click on a support draws nothing. The sneak state is read from the local input
  (`support.rs`'s `sneaking`, `game.keys` + `KeyCode::ShiftLeft`, the same test
  the pin's placement code uses at `game.rs:6492`) because the pin's
  `NativeServerPlayer` has no sneaking field.

### Relay variants (slice 2)

Upstream registers five directed components (`ModContent.java:59-90`); slice 2
ships the four that do not need per-side wire reads. Each is a separate block
with the plain relay's `facing` (this slice's **output** face) plus:

| Variant | State | Output on the output face | Edge / timing | Upstream |
|---|---|---|---|---|
| plain `relay` | `powered` | `powered` | on immediately; off 2 ticks after the input falls | `:474-505` |
| `inverted_relay` | `powered` | `!powered` | off immediately when the input falls (output on); on 2 ticks after the input rises (output off) | `:518-549` |
| `pulse_relay` | `powered`, `state` | `state` | `state=1` on a rising input edge, cleared 2 ticks later; `powered` follows the input | `:593-628` |
| `bistable_relay` | `powered`, `state` | `state` | `state` toggles on a rising input edge and holds when the input falls; `powered` follows the input | `:558-584` |

The 2-tick deadlines live in `support.rs` (`Pending`/`PendingWrite`, advanced at
`level_tick_post`), so the pure runtime stays time-free:
`RELAY_OFF_DELAY_TICKS = PULSE_TICKS = 2` (`runtime.rs`). The output face is the
same `facing` the plain relay already uses; upstream derives it from
`FACING`+`ROTATION` (`CircuitComponents.java:377-381`), which this slice does
not carry.

Truth-table helpers: `relay_output` (plain = input, inverted = `!input`, pulse
and bistable = `state`), `relay_edge` (bistable toggles on rising, pulse arms,
plain/inverted track the input), `relay_delayed_off`, `relay_notifies`.

### Solve (support.rs)

- `signal_toward` (`support.rs:313`) rebuilds the per-direction read the pin
  lacks: our track/relay from state, a vanilla wire from `power`, everything
  else from `Behaviours::facts(state).weak` (another mod's `block_signal` is
  invisible — the same recorded deviation as the other redstone ports).
- `advance_pending` (`:666`) applies scheduled relay writes at the start of the
  level tick; `solve_relays` (`:724`) reads the five non-output sides and routes
  each variant through `relay_edge`/`relay_delayed_off`/`relay_notifies`.
  `track_supply` (`:349`) reads every arm (a connected track, a wire, or a
  source) and `wired_arms` (`:381`) tells the pen's bend/widen gesture which
  arms are wired; `sneaking` (`:410`) is the erase modifier.
  `solve_tracks` (`:821`) is a bounded worklist (`MAX_STEPS = 16_384`,
  `MAX_VISITS = 8`) that re-enqueues every connected track on an arm
  and any relay reading it. `write` (`:885`) uses `native_set_block(...,
  UPDATE_ALL)`, the `writing` sentinel, and (when `notify`)
  `native_update_signal_neighbors`.
- Pending writes (`Pending`/`PendingWrite`) model upstream's `scheduleTick`:
  plain falling output and inverted rising output wait `RELAY_OFF_DELAY_TICKS`,
  the pulse's `state` clears after `PULSE_TICKS`; `or_insert` keeps the earliest
  deadline, like `hasScheduledTick`.
- Relays run before tracks in a level tick, so a relay change reaches the first
  track past it in the same tick.

## Content

| Id | Kind | State | Template / model |
|---|---|---|---|
| `redstonepen:track` | block | `axis` x/y/z (template) × `bend` 33 (none + 12 corner pairs + 20 T triples) × `power` 0..15 = 1584 | `minecraft:basalt`; a 2-px bar per axis, two half-bars per corner, three per T |
| `redstonepen:relay` | block | `facing` (template) × `powered` = 12 | `minecraft:end_rod`; a 2-px plate per face |
| `redstonepen:inverted_relay` | block | `facing` × `powered` = 12 | same plate model |
| `redstonepen:pulse_relay` | block | `facing` × `powered` × `state` 0/1 = 24 | same plate model |
| `redstonepen:bistable_relay` | block | `facing` × `powered` × `state` 0/1 = 24 | same plate model |
| `redstonepen:pen` | item | — | `minecraft:stick` (stack 1) |

- Blockstates: track binds 35 variants (3 straight by `bend=none,axis`, 12
  corners and 20 Ts by `bend`); relay 12; inverted 12; pulse 24; bistable 24.
  Offline binding over the client's `model-states.json`: **track 1584/35/0**,
  **relay 12/12/0**, **inverted 12/12/0**, **pulse 24/24/0**,
  **bistable 24/24/0** (states/variants/unbound, every state matching exactly
  one variant).
- The 12 corner models are two 2-px half-bars from the cell's centre to each
  arm's face (`track_<arm>_<arm>.json`), and the 20 T models are three
  (`track_<arm>_<arm>_<arm>.json`); the collision/interaction shape still
  follows the `axis` bar, because a content `shapes` table can only be keyed on
  a template property. The visual model is exact; the collision bar covers the
  first arm.
- Loot: track drops one `minecraft:redstone`; each relay drops itself. All are
  in `minecraft:mineable/pickaxe` (the utilitarian finding: a mod block needs a
  mineable tag to drop).
- Recipes: the pen is a simplified shapeless recipe (redstone block + feather;
  upstream's custom extended shapeless recipe is not a Horizon type); the relay
  keeps upstream's `CCT`/`CCD` shaped recipe; the variants use upstream's
  one-item shapeless chain (`relay → inverted → bistable → pulse`) as plain
  `minecraft:crafting_shapeless` (the extended type is not available).
- Creative tab `itemGroup.tabredstonepen` with the pen and all four relays.
- **Visual deviation:** the upstream custom track/relay renderers are not
  carried. The models are vanilla-texture placeholders (`minecraft:block/
  redstone_block` bars and plates), so a track is a red bar rather than the
  thin dust overlay, and the relays do not change appearance with their state.
  No Minecraft asset is invented or shipped; only vanilla texture references
  are used.

## Verification

| Check | Command | Result |
|---|---|---|
| fmt | `cargo fmt --all --check` | exit 0 |
| runtime tests | `cargo test --locked --offline` | exit 0, **38 passed / 0 failed** |
| clippy | `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` | exit 0, **0 warnings** |
| stage | `HORIZON_MIXINS=… python3 tools/horizon.py stage --horizon …` | exit 0, `stage_changed: true` (~62.3 s) |
| staged check | `… check` | exit 0, **0 warnings** (`cargo_exit: 0`, 43.7 s, `target/horizon-check.log`) |
| staged test | `… test` | exit 0, **38 passed / 0 failed / 531 filtered**, 0 warnings (`cargo_exit: 0`, 80.3 s, `target/horizon-test.log`) |
| staged build | `… build` | exit 0, **0 warnings** (5m10s), `target/horizon-cargo/fast/horizon-client` (81,654,440 B) |
| `.hmod` build | `cargo-horizon-mod build` (content folder, pinned tool) | exit 0, **68 files** (48 + the 20 T models) |
| `.hmod` check | `cargo-horizon-mod check content/redstonepen.hmod` | exit 0, `ok:true`, **25,551 bytes**, SHA-256 `6d1402c8bc187339db7db327b2867b40f400e026b15fc530fdf3e4fd6db14ff4`, 68 entries, unsigned, content only |
| content warnings | `…/horizon-mod-content-warnings.txt` | **0 bytes** |
| state binding | `python3 tools/check_binding.py /tmp/opencode/redstonepen-model-states.json` | **PASS**, track **1584/35/0**, relay 12/12/0, inverted 12/12/0, pulse 24/24/0, bistable 24/24/0 (states/variants/unbound; every state matches exactly one variant) |
| e2e | `tools/e2e.sh` | **PASS**, exit 0 (`/tmp/opencode/redstonepen-slice4-e2e-default.log`) |
| e2e T self-test | `SELFTEST_T=1 tools/e2e.sh` | **exit 1**, `FAIL: expected lamp at 6,64,-8 lit=false, got …lit=true` (`…-selftest-t.log`) — the T-lamp check can fail |
| e2e erase self-test | `SELFTEST_ERASE=1 tools/e2e.sh` | **exit 1**, `FAIL: expected lamp at 14,64,-16 lit=true, got …lit=false` (`…-selftest-erase.log`) — the sneak-erase check can fail |

The slice-3 counterfactual (plain `minecraft:stick` draws no track) and the
slice-3 `SELFTEST`/`SELFTEST_RELAY`/`SELFTEST_CORNER` runs remain as recorded
earlier; the pen item gate and those assertions are unchanged in slice 4.

The slice-4 TDD RED run is recorded too: the five new tests (`Shape::tee`
names/arms, the 1584-state bound, three-arm signal/power, T connectivity, and
the widen/narrow/erase click table) were written first against a `Shape` that
had no `tee`/`ClickMode`/slice `track_power`; `cargo test` failed with **102
compile errors**, and the implementation made **38/38** pass. Slice 3's RED run
(`Shape::corner` returning `None`, `track_signal` 0, `connected`/`click_action`
stubbed) was **11 failed / 21 passed**.

### E2E evidence (The End, creative, headless, `--dev-mod content/`)

| Scenario | Observed |
|---|---|
| 5 tracks from a redstone block | lamp `lit=true`; tracks `15,14,13,12,11` |
| cut track 3 | lamp `lit=false`; track 5 `power=0`; restore → `lit=true`, `11` |
| 20 tracks | far lamp `lit=false`; track 5 `11`, track 15 `1`, track 16 `0`, track 20 `0` |
| relay after 10 decayed tracks | relay `powered=true`; track 10 `6`, track 12 `15`, track 20 `7`, lamp `lit=true` |
| relay replaced by a plain track | track 20 `0`, lamp `lit=false` (counterfactual) |
| **corner L** (source → straight → corner `bend=north_west` → straight → lamp) | track `15`, corner `14`, far straight `13`, lamp `lit=true`; the corner state is `axis=z,bend=north_west,power=14` |
| **cross-axis control** (a straight track at the turn) | far straight `0`, lamp `lit=false` |
| **wrong bend control** (`bend=north_east`) | far straight `0`, lamp `lit=false` |
| **cut the corner** | lamp `lit=false`, far straight `0`; restore → lamp `lit=true`, corner `14`, far straight `13` |
| **stone at the turn** | lamp `lit=false` |
| **straight control** (two straight tracks) | track `15`, track `14`, lamp `lit=true` — the same one-step-per-block decay without a corner |
| **T junction** (source → west straight → T `bend=south_west_east` → east straight + south branch) | west `15`, T `14`, east `13`, south branch `13`, **both** lamps `lit=true`; the T state is `axis=z,bend=south_west_east,power=14` |
| **cut the T's east arm** | east lamp `lit=false`, south lamp `lit=true`, branch still `13`; restore → both lit |
| **cut the T's south arm** | south lamp `lit=false`, east lamp `lit=true`; restore → both lit |
| **T missing the fed arm** (`bend=north_south_east`) | T `0`, both lamps `lit=false` |
| **T with the wrong third arm** (`bend=north_west_east`) | T `14`, east lamp `lit=true`, south lamp `lit=false`, branch `0` |
| **straight at the T junction** (`bend=none`) | east lamp `lit=true`, south lamp `lit=false`, branch `0`; restoring the T lights both again |
| **pen widen → T** (two-wired-arm side click) | straight `axis=x` → `axis=z,bend=north_west_east` at `14`; the new north branch is `13` and both lamps light |
| **pen sneak-narrow** (T's south arm wired to a vanilla wire) | `bend=south_west_east,power=14` → `axis=x,bend=none,power=14`; the east lamp stays `lit=true` (neighbours untouched) |
| **pen sneak-erase** (wired T cell) | the T becomes `minecraft:air`; both its lamps go `lit=false` and the branch drains to `0` |
| **pen sneak on a support** | no track is drawn (`16,64,-16` stays `minecraft:air`) |
| stone between source and lamp | lamp `lit=false` |
| unpowered track line | lamp `lit=false`, track 5 `0` |
| inverted relay, input powered | `powered=true`, lamp `lit=false` |
| inverted relay, input removed | `powered=false`, lamp `lit=true` |
| plain relay control, input removed | `powered=false`, lamp `lit=false` |
| pulse relay after a rising edge | `powered=true,state=0` while the input is still powered; the bistable captured the pulse (`state=1`) and its lamp `lit=true` |
| pulse input removed / re-applied | bistable holds `state=1,lit=true`, then toggles to `state=0,lit=false` on the next pulse |
| bistable relay | rising edge → `state=1,lit=true`; input falls → `powered=false,state=1,lit=true` (holds); next rising edge → `state=0,lit=false` |
| pen click | straight track `axis=z,bend=none,power=0` at the target; end click extends to the next block; top click erases an unwired track |
| **pen-drawn L** | click a support (look west, down) → `axis=x`; east end click → the next straight; north side click → `bend=north_west`; north click again → a `z` straight; redstone block + lamp → tracks `15,14,13`, lamp `lit=true`; cutting the corner → lamp `lit=false` |
| states | 48 straight + 192 corner + **320 T** + 72 relay states accepted; `[axis=w]`, `[bend=sideways]`, `[bend=north_west_east_up]` (four arms), `[bend=north_south]` (opposite pair), `[channel=3]`, `pulse_relay[state=2]` and `inverted_relay[state=1]` rejected |
| items | `give` resolves for the pen and all four relays |

The signal rigs are **differentials** (stone vs track; relay vs plain track;
5-track vs 20-track; inverted vs plain; pulse vs the plain control; a corner vs
a straight track at the turn; a corner vs the wrong bend; a cut corner; a
straight two-track line vs the corner L; a T vs each cut arm, a T missing the
fed arm, a T with the wrong third arm and a straight track at the junction),
and `SELFTEST`/`SELFTEST_CORNER`/`SELFTEST_T`/`SELFTEST_ERASE` corrupt an
expectation on purpose (the new two were run in slice 4; the first two remain
slice-3 evidence). `COUNTERFACTUAL=1` with a plain stick is the pen's
differential: the support click draws nothing while the same setblock rigs
still pass.

## Gaps and deviations

1. **One track per block, up to four arms** (the brief's documented
   simplification): no multiple tracks/connectors in one cell, no per-face
   attachment (a straight track, a corner, a T or a cross; the cross landed in
   0.2.3). Upstream's 24-segment block entity is not expressible in states; the
   state model is the net those segments make (one to four arms, 2592 states
   since the one-arm stub landed in 0.2.21).
2. **Corner/T collision box:** the state's `axis` follows the first arm and the
   content `shapes` bar covers that arm only; the model shows all arms. Content
   `shapes` can only be keyed on a template property, so a per-shape collision
   box would need a 35-valued template property (no behaviour-free vanilla block
   has one).
3. **Pen gestures:** an arm click extends; a side click bends a track with
   exactly one wired arm (dropping the unwired arm), widens a two-wired-arm
   track into a T, and refuses a fourth arm or a U-turn; an unwired track's
   side click erases it. A **sneak click** is the explicit erase modifier: it
   drops the clicked arm of a T or cross, narrows a two-arm track to its
   one-arm stub (carried since 0.2.21: six bend values, 2592 states in all),
   or removes a stub's last arm, so a wired track no longer needs its
   neighbours cut first. Upstream removes just the clicked segment and clears
   the block only when `getWireFlags() == 0`; the port's two-step removal
   matches that at the cell level. The sneak flag is read from the acting
   player's own server flag (`PlayerRef::is_secondary_use_active`, 0.2.0), not
   the local input state; the gesture works for every player.
4. **Relay scope:** plain, inverted, pulse and bistable relays are carried;
   **bridge relay is blocked** (needs a `rotation`/left-right state and the
   per-side direct read `getDirectSignal(wire, side) − 2` plus
   `RedstoneTrack.getRedstonePower(side, true) − 2`, `CircuitComponents.java:
   631-739`; the pin exposes no per-side direct read, so only the four plain
   variants are implemented). `facing` is the output direction (upstream's is
   the mounting face plus a rotation), and the 2-tick deadlines are modelled as
   level-tick pending writes rather than vanilla block ticks.
5. **Pen economy:** the pen carries upstream's durability-256 wear (0.2.9) and the dust
   return on removal (0.2.12: the damage is repaired first, the surplus becomes dust);
   the quill item is carried too (0.2.14): it has no maximum, so its draws are paid from
   the inventory dust and its removals return dust directly.
6. **Support rule:** ported in 0.2.5 (a track whose last supporting face is gone is
   removed; a supported track keeps its cell). The state records no faces, so
   upstream's per-face element narrowing is not expressible: the port checks the
   necessary condition (some face supports) and removes the cell. Since 0.2.25
   the pin's general face query is joined by upstream's block exceptions: a
   hopper supports only its top face, a piston base every face but its extending
   one, and a moving piston every face.
7. **No custom renderer/particles/overlay:** vanilla redstone-block textures as
   placeholder bars/plates; no lit tint on any relay and no distinct variant
   models; no pen HUD overlay or sneak signal readout.
8. **Content recipes:** the pen recipe is simplified from the custom extended
   shapeless recipe; the variant recipes use plain shapeless conversion instead
   of `redstonepen:crafting_extended_shapeless`; no repair recipes.
9. **Another mod's `block_signal` is invisible** to the solve (the pin has no
   per-direction read for mods; rebuilt from `facts.weak`, the same deviation
   recorded by morered/utilitarian). Comparator output is not special-cased.
10. **Out of scope:** control box, gauge, lever, buttons, remote, RCA bridge,
    coloured tracks, track bundles.

## Upstream analysis (slices 3-4)

Re-cloned `stfwi/redstonepen` at `f8a37d50969131d22a7f51a7ae0a54d34690e945`
(`neoforge-1.21`, shallow, under the git-ignored
`ports/_shared/upstream/redstonepen/`). Slice 3 read `RedstoneTrack.java`
`:71-158` (segment/connector bit maps and the internal edge pairs), `:780-793`
(`getRedstonePower`), `:830-944` (`modifySegments`/
`isAdjacentWireSegmentAddable`), `:1062-1134` (`handleNetNeighborChanged`) and
`:1146-1312` (`updateConnections` net list), plus
`RedstonePenItem.java:107-151`. Slice 4 re-read the net/pen/add-remove paths:

- `STATE_FLAG_WIR_COUNT = 24`, `CON_COUNT = 6`, the 24 `(face, direction)`
  wire bits and the 12 `INTERNAL_EDGE_CONNECTION_MAPPING` pairs
  (`RedstoneTrack.java:71-160`);
- `updateConnections` (`:1146`): internal-edge groups are unioned
  (`:1165-1180`), each group plus its external routes becomes one net
  (`:1208-1316`), and the net's starting power is the strongest of its
  internal sides (`:1312`). Same-face wires share the face's route group, so a
  flat corner or T is one net; perpendicular faces joined at an edge are one
  net too;
- `handleNetNeighborChanged` (`:1062`): `pmax` is the strongest of **all** the
  net's neighbours (`:1070-1096`), the net stores it (`:1098-1101`) and copies
  it to **every** internal side (`:1103-1106`) — a T is three arms at one
  power;
- `modifySegments` (`:826-931`) toggles the clicked wire bit and, when adding,
  also adds the neighbouring segments that point back (`:830-857`,
  `isAdjacentWireSegmentAddable` `:934-944`);
- the explicit remove is a separate gesture: `useWithoutItem` (`:473-477`) and
  the pen's left-click `attack` (`RedstonePenItem.java:227-245`) both call
  `modifySegments(..., no_add=true, no_remove=false)`; `modifySegments` also
  drops a face's left-over bulk connector (`:860-880`).

Behaviour extracted: a net is a group of segments joined by a shared face or an
internal edge; it takes the strongest external supply (track/wire −1, other
source full) and copies that one power to every internal side; a pen add joins
the clicked segment plus the adjacent segments that point back. The port's
`Shape` is that net reduced to the two or three connections a single block
state can hold; no Java was copied. The clone is kept at the pinned commit in
the git-ignored upstream folder for the next slice (it is not shipped).

## Skills used

- superpowers `test-driven-development` (slice 1: six cycles, 17 tests; slice 2:
  seven RED→GREEN tests for the relay variants; slice 3: eight RED→GREEN tests
  for `Shape` names/arms, corner signal and power, corner connectivity, the
  pen's extend/bend/erase/refuse gesture and the state's `axis`; slice 4: five
  RED→GREEN tests for T names/arms, the bounded 1584-state model, three-arm
  signal/power, T connectivity, the widen/narrow/erase click table — the RED
  run was 102 compile errors against the missing `Shape::tee`/`ClickMode`/
  `track_power(&[..])` API, then 38/38 green), the
  `systematic-debugging` loop for the e2e acceptance-row cross-talk, the
  pen-face visibility in `ctl interact` and the erase-vs-bend ordering, and
  `verification-before-completion` for every claim above.
- Beautiful Rust `rust-best-practices` (read
  `ports/_shared/skills/BeautifulRust/skills/rust-best-practices/SKILL.md`):
  expressive types (`Dir`, `Axis`, `Shape` with a private padded arm array and
  an `Arity` enum, `ClickMode`, `ClickAction`, `Supply`, `RelayKind`,
  `RelayPhase`), fallible `Shape::corner`/`Shape::tee`, a slice-returning
  `Shape::arms` (no allocation in the hot solve), `Result`-free pure helpers
  with no panics in the model, narrow imports, no `unsafe`, `fmt` + clippy
  `-D warnings` clean.

## Re-pin to `83ad384f` and the exact corner/T collision (slice 5)

**Class / tier:** `content` / `logic` (ledger). Approach from
`horizon/docs/modpacks.md`: carry-over for the content, one agent change for the
behaviour the new content schema makes expressible; no extra client or server
half. Licence unchanged (MIT; local-only until publishing is approved).

Migrated to Horizon `83ad384f48d0742746d518737511882680aab5b7` / horizon-mixins
`e8cd0aa38cffef49cb2e088ef716baa107148c02`:

- `compatibility.json`: new `horizon_revision`, `game.rs` hash `996432b9…`,
  new `horizon_mixins_revision`, `mixin_schema: 6` unchanged.
- `mixins/redstonepen/horizon-mixin.toml`: same revision.
- `tools/horizon.py`: `test` now runs `-p horizon-client --lib` (the game lives
  only in the library target at this pin, so `--bin` reported 0 tests
  vacuously); `check`/`build` keep `--bin horizon-client`; new `ctl` action
  builds `-p horizon-client-lib --bin horizon-ctl`.

### Feature: `collision_shapes` keyed on `("bend", "axis")`

The slice-1-4 gap 2 was that a content `shapes` table could only key a
**template** property, so a corner's or T's collision bar followed `axis` (its
first arm) while the model showed all arms. At `83ad384f` a shape table takes an
ordered tuple of template **and declared** properties, and a block has an
independent `collision_shapes` table (`crates/horizon-mods/src/content.rs:150-158`,
`mod_content.rs:1618`, `docs/mods.md:173-203`).

`tools/gen_track_shapes.py` regenerates both tables from the block's own `bend`
list: one 2-px half-bar from the cell centre to each arm, a straight track
keeping its full bar — 33 bends × 3 axes = **99 entries**, identical outline and
collision. The state set is unchanged (1584 states, 35 variants), so no id moves.

`content/data/redstonepen/horizon/block/track.json` was regenerated
(`shapes` + `collision_shapes`, `properties: ["bend","axis"]`) and the delivered
`content/redstonepen.hmod` rebuilt.

### Verification

All runs on 2026-11-06, `CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2`, under the
campaign build lock, against the pins above.

| Check | Command | Result |
|---|---|---|
| stage | `tools/horizon.py stage --horizon <pin>` | exit 0, `stage_changed: true`, revision `83ad384f…` |
| check | `tools/horizon.py check` | `cargo_exit: 0`, **0 warnings** |
| test | `tools/horizon.py test` | `cargo_exit: 0`, **38 passed; 0 failed; 913 filtered out**, 0 warnings (`--lib`) |
| build | `tools/horizon.py build` | `cargo_exit: 0`, **0 warnings**, 18m22s, `target/horizon-cargo/fast/horizon-client` (96,217,784 B) |
| content build | `cargo-horizon-mod horizon-mod build` (pin-built tool) | exit 0, `Built ./target/horizon-mod/redstonepen.hmod` |
| content check | `cargo-horizon-mod horizon-mod check content/redstonepen.hmod --json` | `ok: true`, 26,996 B, SHA-256 `e35a0b9d…938c`, 68 entries, unsigned |
| state binding | `tools/check_binding.py /tmp/opencode/redstonepen-model-states.json` | **PASS**: track 1584 states / 35 variants / **0 unbound** (every state matches exactly one variant), relays 12/12/0, 12/12/0, 24/24/0, 24/24/0 |
| e2e | `tools/e2e.sh` | **PASS**, exit 0 (`/tmp/opencode/rp-e2e-default.log`): the 5/20-track lines, relay, corner, T, pen gestures, sneak erase, relay variants, and 48 straight + 192 corner + 320 T + 72 relay states all pass |

The e2e log's plan `horizon-ctl` came from the `heyberryshutup` pilot's pin build
(the control client carries no mod and is pin-compatible); the port's own
`tools/horizon.py ctl` action is the documented way to build it.

Gap 2 is closed. Still open: the fourth arm (the pin's limit is 2^20 states, so
2304 is legal), the bridge relay (per-side direct read still absent), pen
economy, the custom renderer (needs a block-entity template), and the
comparator read for neighbouring blocks.

## Re-pin to Horizon `1d63e0a` and artifact rebuild (2026-11-09)

Mode A migration: the port pinned `83ad384f` and shipped only the `.hmod`; the
`.hnmod` half is new. The stamped hook catalog is byte-identical between the two
pins, so the seven injections, two modules and every binding are unchanged.

| | Before | After |
|---|---|---|
| Horizon | `83ad384f48d0742746d518737511882680aab5b7` | **`1d63e0a5a37a7a708eb0b32b49bf0dfeb28ed8a9`** |
| horizon-mixins | `e8cd0aa38cffef49cb2e088ef716baa107148c02` | **`5a64af938ec86b00d53d16a408aabc0038fb3e57`** |
| `game.rs` SHA-256 | `996432b9…296463` | `64813cf4db0b9c3983d42908609bb633b9fbbc705f0c890396f940a6c7cef80f` |

### Ladder (through `ports/tools/build-slot.sh`, `CARGO_INCREMENTAL=0`)

| Step | Result |
|---|---|
| `cargo fmt` + `--check` | exit 0 |
| `cargo clippy --all-targets -- -D warnings` | exit 0, **0 warnings** |
| `cargo test --locked --offline` | **38 passed**, 0 failed |
| `horizon.py stage` | exit 0 at `1d63e0a` |
| `horizon.py check` | `cargo_exit: 0`, **0 warnings** (80 s) |
| `horizon.py test` | **38 passed**, 1240 filtered (169 s) |
| `horizon.py build` (fast) | `cargo_exit: 0` (477 s) |

### Delivered artifacts (reproducible)

| File | Size | SHA-256 | Entries |
|---|---:|---|---:|
| `content/redstonepen.hmod` | 26,996 B | `e35a0b9dd23bec012f3a569ef395787a031fd1f74c6d9d0203fd8a46c918938c` | 68 |
| `redstonepen.hnmod` | 23,558 B | `639fd9f4674c6729fa1b486ae6dbdbcbad43da94022b93330f30a70650a78009` | 11 |

The `.hmod` is now built and checked by the pin's own `cargo-horizon-mod`
(`no code: content only`); its bytes match the previous package. The `.hnmod`
is `tools/package.py`'s deterministic archive. A second `tools/package.sh` run
reproduced both hashes.

### In-game e2e (fast build, shared `horizon-ctl`, The End)

| Leg | Verdict |
|---|---|
| default `tools/e2e.sh` | `PASS` + `EXIT:0` (`e2e.log`) |
| `SELFTEST=1 tools/e2e.sh` | `FAIL: expected lamp at 21,64,6 lit=true, got 'minecraft:redstone_lamp[lit=false]'` + `EXIT:1` (`e2e-negative.log`) |

`python3 ports/tools/check-e2e-logs.py redstonepen --strict` → 2/2 ok.

### Pin-drift fix in the harness

At `1d63e0a` the content overlay is built in `.horizon-cache/mod-content/<stamp>/`
(one folder per mod set, `mod_content.rs` `resource_root`), so the e2e's copies
of `model-states.json` and `horizon-mod-content-warnings.txt` are now located
with `find` under `mod-content/` instead of the old flat path. No port code
changed; this keeps the offline binding check fed.

### Submission gate

`python3 ports/tools/upstream_ready.py redstonepen` exits 1 on the
split content+code rule (one file per registry project). Everything else the
tool checks is green.

Skills: superpowers/using-superpowers,verification-before-completion,systematic-debugging; BeautifulRust/rust-best-practices

> **2026-11-10 (after this record).** A parallel campaign session converged this
> port to the registry's one-file rule by embedding the carried content in the
> `.hnmod` (`mixins/<id>/embedded_content.rs` + `mixins/<id>/data/<id>-content.hmod`).
> The `.hnmod` size/SHA-256 above is therefore from this job's split build and is
> **superseded** by that port's own later record; the pin migration, the ladder
> results and the e2e findings in this section describe the code that was tested
> here and remain the basis for the harness fixes listed.

## Embedded content — one `.hnmod` deliverable (2026-11-10, done and verified)

The registry takes one `file` per version, so a split content+code port cannot
be listed (`ports/_shared/horizon-mods/AGENT_PLAYBOOK.md` §1.0). The port now
ships its content inside the native bundle, the AE2 pattern proved on
`charginggadgets` (ARCHITECTURE.md §8):

- `mixins/redstonepen/data/redstonepen-content.hmod` — the built
  `content/redstonepen.hmod`, byte for byte (26,996 B);
- `mixins/redstonepen/embedded_content.rs` — `native_data!` compiles the file
  in, writes `.horizon-cache/redstonepen-embedded-content.hmod` when the copy on
  disk differs, appends it to the dev list and breaks with
  `content_root(root, enabled, &with)`;
- one `[[injection]] id = "embedded-content"` on
  `horizon_client::game::mods::content_root` (`kind = "HEAD"`, `cancellable =
  true`, bindings `root`/`enabled`/`dev`);
- `tools/package.py` packs `mixins/<id>/data/` and refuses a data file that
  differs from `content/<id>.hmod`.

`content/redstonepen.hmod` stays as the input of the embedding; the deliverable
is one file:

| Artifact | Size | SHA-256 | Entries |
|---|---:|---|---:|
| `redstonepen.hnmod` | 39,886 B | `215bf23578f0f2c7e8df253da00190d237edb5d20a72c4a1b88f40fac2915e06` | 13 |
| …of which `mixins/redstonepen/data/redstonepen-content.hmod` | 26,996 B | `e35a0b9d…c918938c` (unchanged content) | — |

`cargo-horizon-mod horizon-mod check redstonepen.hnmod --kind native-mod` →
`redstonepen 0.1.0 (native-mod, format native-1/1d63e0a5…/5a64af93…, for 26.3)`,
39,886 bytes, same SHA-256, unsigned, **exit 0**.

Ladder at `1d63e0a` through the slot registry: `cargo fmt --check`,
`cargo clippy --all-targets --locked --offline -D warnings`, `cargo test
--locked --offline` all clean; `horizon.py stage` → `check` → `test`
(`cargo_exit: 0`, `game::redstonepen::tests`), `stage_changed: false`.
`tools/horizon.py` now defaults `--horizon`/`HORIZON_MIXINS` to the campaign pin
checkouts (`ports/_shared/pins/horizon-1d63e0a`,
`…/horizon-mixins-5a64af9`) instead of a stale `ports/horizon-mixins`, so the
standard runner can rebuild for an e2e.

`tools/test_template.py` / `tools/test_stage.py` were **not** part of this
record: at this pin the template fixture has no `native-hooks.json`, so the
planner answers `E_HOOK_CATALOG` for this port's hook injections. The untouched
reference port `charginggadgets` fails the same way at the same pin, so the
failure is a fixture limitation, not this change; the real staged
`stage`/`check`/`test` above is the stronger check and passes.

**In-game proof from one file** (`e2e-embedded.log`, `EMBEDDED=1`, exit 0): the
game is launched with **no `--dev-mod`**, the bundle writes
`26996 B at …/.horizon-cache/redstonepen-embedded-content.hmod, identical to
content/redstonepen.hmod`, and the whole port scenario passes from that file —
the 5-track line (15..11), the cut, the 20-track decay to 0 at 16, the relay
re-strengthen (12..20), the corner/T rigs with their negative controls, the pen
draw/extend/erase/bend/widen rigs, all 48/192/320/72 state sweeps and the
creative-tab/recipe checks, ending
`PASS: …` + `EXIT:0`.

**Control** (same run, before the main leg): `.horizon-cache` is a plain file in
both the scratch root and its game folder, so the helper cannot write. The same
binary then answers
`{"chat":["Unknown block type 'redstonepen:track'", …]}` to `setblock`, leaves
the track block `minecraft:air`, gives no `redstonepen:pen`, and still gives a
vanilla stick — the ids come from the embedded file, not from the hook code.

**Fail-capable selftest** (`e2e-embedded-selftest.log`, `EMBEDDED=1
SELFTEST=1`): `FAIL: expected lamp at 21,64,6 lit=true, got
'minecraft:redstone_lamp[lit=false]'`, `EXIT:1`.

`python3 ports/tools/check-e2e-logs.py redstonepen --strict` → 4 logs, all
with a matching exit status (0); `python3 ports/tools/upstream_ready.py
redstonepen` → **READY**.

Tooling note: the forwarded e2e's remote wrapper printed
`remote-slot.sh: line 156: port: unbound variable` after the run (the game leg
itself returned 0 and the log ends with the script's own `EXIT:0`); it is in
`ports/tools/`, outside this port's write ownership.

## Review repairs (PR #588)

1. Staging is the orchestrator's (horizon-mods#686).
2. *"Fix the original-mod credit link … use `https://github.com/stfwi/redstonepen`
   and credit original author Stefan Wilhelm (wile)"* — done.
3. **[P2] "Recheck relay input when a delayed turn-off is delivered … Recompute
   the current input at scheduled delivery … Add a regression covering
   loss/restoration within the delay"** — **fixed**: the delivery path no longer
   applies the captured `PendingWrite::Phase`; it recomputes the edge from the
   input it finds (`runtime::delivered_phase`, whose test
   `a_delayed_turn_off_rechecks_the_input_it_finds` covers loss and restoration
   inside the two-tick window).
4. `mixins/redstonepen/LICENSE` and `NOTICE.md` travel inside the artifact.

### Verification after the repairs

- Artifact: `redstonepen.hnmod`, 43,420 B, SHA-256 `9052a2e52d1a9ec48ffbcb7f639422a99403529029164e697ed9b896f0694e6a` (rebuilt twice, identical bytes; `tools/package.py`; the embedded content equals `content/redstonepen.hmod`).
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test --locked --offline`: clean, 39 passed; the embedded run (`python3 tools/horizon.py test --horizon ports/_shared/pins/horizon-1d63e0a`) is 39 passed, 0 failed (`target/horizon-test.log`).
- `build-slot.sh e2e --job … --port ports/redstonepen -- tools/e2e.sh`: PASS, log `ports/_shared/evidence/redstonepen/e2e-repair.log` ends `EXIT:0` (`check-e2e-logs.py redstonepen --strict` exit 0).
- `python3 ports/tools/upstream_ready.py redstonepen` and `check-skills.py --notes ports/redstonepen`: exit 0.

## Migration to the SDK format (0.2.0, 2026-11-18)

Horizon's mod-API merge (#16941, launcher ≥ 0.2.70, PR #17992) retired `.hnmod`: the registry
closed every `.hnmod` submission on 2026-11-18 with one reason, and an `.hnmod` no longer
loads. This port's former submission, **#882** (`redstonepen` 0.1.0), was closed by that purge.
**0.2.0** is the same behaviour republished as one flat SDK `.hmod`; the changelog text is at
the end of this section.

Pins: SDK nightly **`0b14f8acfd97fa2c750e42795249dcc981178ca4`** (2026-11-18,
`package_format` 6, `content_api` "0.2"), mixins
**`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`**, launcher 0.2.78 (`cargo-horizon-mod` from
`horizon-rust/horizon@main`). Recipe: `ports/imfast/notes.md` → "Migration to the SDK format",
then `ports/naturesaura/notes.md` (Parts, `Registrar`), `ports/enderstorage/notes.md` and
`ports/little_big_redstone/notes.md` + `ports/morered/notes.md` for the signal read.

**Done in this order:** the old layout was moved into
`ports/_shared/evidence/redstonepen/retired-hnmod-0.1.0/` **before** the first
`cargo horizon-mod build` (the tool refuses a root holding retired package paths), then
`src/runtime.rs` was copied with `cp` and proved with `cmp` + `sha256sum`, `cargo test` ran on
the new crate **before any glue existed** (39 passed), and only then were `src/lib.rs` and
`src/support.rs` written.

### File map (0.1.0 → 0.2.0)

| 0.1.0 path | Now | Evidence |
|---|---|---|
| `mixins/redstonepen/runtime.rs` | `src/runtime.rs`, **byte-identical** (`0191d6b1…`, `cmp`-checked) | `retired-hnmod-0.1.0/mixins/redstonepen/runtime.rs` |
| `mixins/redstonepen/support.rs` (module `redstonepen_state`) | `src/support.rs` (glue; the bounded solve, the pen click, the Parts) | `retired-hnmod-0.1.0/mixins/` |
| `mixins/redstonepen/{signal,source,neighbor,changed,state_for_placement,use_item_on,tick_post}.rs` | methods of `src/support.rs` / `src/lib.rs`; the per-hook files are gone | `retired-hnmod-0.1.0/mixins/` |
| `mixins/redstonepen/embedded_content.rs` + `data/redstonepen-content.hmod` (the AE2 write-out) | **gone**: code and content are one package, so there is nothing to embed | `retired-hnmod-0.1.0/mixins/` |
| `mixins/redstonepen/horizon-mixin.toml` (2 `[[module]]`, 8 `[[injection]]`) | no plan: `Registrar` declarations and typed `Hooks`/Part methods | `retired-hnmod-0.1.0/mixins/` |
| `content/assets/`, `content/data/` (49 + 18 files) | the package root `assets/`, `data/`, **every file unchanged** (sha256 diff empty) | `retired-hnmod-0.1.0/content/` |
| `content/horizon-mod.toml` (`version = "1.21.1-1.11.42"`) | merged into the root `horizon-mod.toml`, `version = "0.2.0"` | `retired-hnmod-0.1.0/content/` |
| `content/redstonepen.hmod` (26,996 B content carry) + `redstonepen.hnmod` (43,420 B) | `redstonepen.hmod` (62,020 B, native + content) | `retired-hnmod-0.1.0/` |
| `compatibility.json`, `rust-toolchain.toml` | `[native]` in `horizon-mod.toml`; the pinned commit decides the toolchain | `retired-hnmod-0.1.0/` |
| `tools/horizon.py`, `package.py`, `package.sh`, `test_stage.py`, `test_template.py`, `add-notices.py`, `audit/` | deleted: staging, `.hnmod` packaging and the plugin-injection audit belong to the retired format | `retired-hnmod-0.1.0/tools/` |
| `Cargo.lock` | not kept: it is packed and changes the artifact (trap 5 of the recipe) | not kept |
| the old repo `AGENTS.md` (it says to open `compatibility.json` and run `tools/horizon.py`) | retired into evidence, as `naturesaura` did | `retired-hnmod-0.1.0/AGENTS.md` |

**Kept and updated:** `tools/e2e.sh` (the scenario and its assertions are format-independent;
the launch line now needs a launcher-built game), `tools/gen_track_shapes.py` and
`tools/check_binding.py` (their paths now point at the package root),
`notes.md`, `README.md` (rewritten: the root is packed), `REPIN-AUDIT.md`, `VALIDATION.md`,
`LICENSE`, `LICENSE-NOTICE.md`.

### Helper → hook table

Each former `[[injection]]` helper is now one typed method; no injection was dropped, and
`embedded-content` has no successor because the flat package replaces it.

| 0.1.0 injection (hook) | 0.2.0 home | Mapping notes |
|---|---|---|
| `embedded-content` (`content_root` HEAD, cancellable) | **none** | the SDK `.hmod` is one package: `assets/` and `data/` are loaded because they are in it |
| `block-signal` (`block_signal` v1, `signal.rs`) | `signals::SignalPart::block_signal` (**BlockPart**, attached to the track and the four relays) | the event carries `state`, `face`, `direct` and the mutable `signal`; the answer is the same `track_signal`/`relay_variant_signal` on both the weak and the direct ask |
| `signal-source` (`is_signal_source`, `source.rs`) | `SignalPart::is_signal_source` | `event.source = true` for the five blocks |
| `neighbor-changed` (`neighbor_changed`, `neighbor.rs`) | `SignalPart::neighbor_changed` | a block-scoped listen hook: queue the track or the relay for the next level tick |
| `block-changed` (`block_changed`, `changed.rs`) | **`Hooks::block_changed`** → `support::block_changed` | global: every block write is a candidate trigger; the `writing` sentinel swallows this port's own writes |
| `state-for-placement` (`state_for_placement`, `state_for_placement.rs`) | `SignalPart::state_for_placement` | `Some(Some(state))` via `level.state_with_property`; the relay's `state` latch is set only for the pulse/bistable kinds |
| `use-item-on` (`use_item_on` v1, `use_item_on.rs`, a **global** `Game` hook with `claimed`) | **`PenPart::use_on`** (**ItemPart** on `redstonepen:pen`) | `use_item_on` is **block-scoped** in 0.2, and the pen clicks any block (including vanilla supports), so the item side is the only home; `Some(InteractionResult::Success)` is the old `claimed = true`. It fires after the block's own use, exactly vanilla's `ItemStack.useOn` |
| `level-tick-post` (`level_tick_post`, `tick_post.rs`) | **`Hooks::level_tick_post`** → `support::level_tick_post` | `HostSide::Server(host)` + `event.level`; the same bounded solve |
| `[[module]] runtime` | `src/runtime.rs` (`pub mod runtime;`) | byte-identical, 39 tests |
| `[[module]] state` (support) | `src/support.rs` (`mod support;`) | one ordinary module; no plan section exists any more |

**No hook is left without a home.** The behaviours that changed with the API are listed under
"Behaviour that changed with the format" below.

### The ladder (measured 2026-11-18)

Every step ran in a `ports/tools/build-slot.sh` lease with `BUILD_LOCAL=1` (the runner still
speaks the retired `tools/horizon.py` ladder, so it is used as the slot guard: **no staging, no
staged tree**, the SDK crate compiles in place against `.horizon/sdk/`), `CARGO_INCREMENTAL=0`,
no `--target-dir`.

| Step | Command | Result | Evidence |
|---|---|---|---|
| runtime tests, before any glue | `cargo test --offline` | **39 passed**, 0 failed | `evidence/redstonepen/sdk-test.log` (first run) |
| glue RED | `cargo test --offline` with the three state helpers on `todo!()` | **failed**: 6 compile errors, the intended red | `sdk-glue-red.log` |
| tests | `cargo test --offline` | **49 passed**, 0 failed (39 `runtime::`, 10 `support::`) | `sdk-test.log`, `sdk-test-glue-green.log` |
| lints | `cargo clippy --all-targets --offline -- -D warnings` | exit 0, **0 warnings** | `sdk-clippy.log` |
| format | `cargo fmt --check` (**not** `--all`) | exit 0 after `rustfmt` of `src/lib.rs` + `src/support.rs`; `runtime.rs` untouched (`0191d6b1…` before and after) | `sdk-fmt.log` |
| package | `rm -f Cargo.lock && cargo horizon-mod build` | `Built ./target/horizon-mod/redstonepen.hmod` | `sdk-build.log` |
| registry check | `cargo horizon-mod check redstonepen.hmod` | **62,020 B**, SHA-256 `b6b496daf827680589ed9a449312b135c759e637a65ac90a4891ecc03d4a06a5`, **EXIT 0** | `sdk-check.log` |
| fits the pinned build | `cargo horizon-mod fits redstonepen.hmod --build nightly` | `Redstone Pen:` / `0b14f8a  made for`, **EXIT 0** | `sdk-fits.log` |
| reproducible | second `rm -f Cargo.lock && cargo horizon-mod build` | identical bytes (`cmp`), same SHA-256 | `sdk-build-second.log`, `sdk-sha256.log` |
| `runtime.rs` untouched | `unzip -p redstonepen.hmod src/runtime.rs \| sha256sum` | `0191d6b1…7434d` = `src/runtime.rs` = the retired file | `sdk-sha256.log` |

Package entry list (`unzip -Z1`, 76 entries): `horizon-mod.toml`, `Cargo.toml`, `LICENSE`,
`LICENSE-NOTICE.md`, `README.md`, `src/lib.rs`, `src/runtime.rs`, `src/support.rs`,
`uses.json`, 49 `assets/…`, 18 `data/…`; **no `Cargo.lock`**, both licence files inside
(`sdk-entries.log`). `gen_track_shapes.py` re-emits the carried `track.json`'s 99 `(bend, axis)`
shape entries byte for byte, which is the content carry's own proof.

`uses.json` (`sdk-uses.json`, summary `sdk-uses-summary.log`) is the migration's best summary:
**250 surface entries** — the seven hooks (`block_changed`, `block_signal`, `is_signal_source`,
`level_tick_post`, `neighbor_changed`, `state_for_placement`, `use_on`), the four `BlockPart`
methods plus `ItemPart::use_on`, `Hooks::register`, the three Part kinds, the two registrar
calls (`block_key`, `item_key`), the `BlockStates`/`Level`/`Player` handles the glue reads, both
macros (`horizon_mod`, `horizon_part`) and `capability:registries`.

### Behaviour that changed with the format (deliberate, and why)

- **The signal read is the engine's `getSignal`.** 0.1.0 rebuilt "what does this block give
  toward me" itself (`facts.weak`, plus a special case for vanilla wire), because the old pin
  had no per-direction read: another mod's `block_signal` was invisible and conduction was not
  modelled (0.1.0 gap 9). `LevelRef::signal` **is** `SignalGetter.getSignal`, conduction
  included, and upstream's `RedstoneTrack.getRedstonePower` calls exactly that
  (`RedstoneTrack.java:780-793`); `little_big_redstone` and `morered` migrated to the same read.
  So the port is now closer to upstream on two points: a conducting block between two tracks
  passes power as vanilla does, and another mod's `block_signal` counts. **Consequence:** the
  0.1.0 e2e's `stone at the turn` control (a stone cell between two tracks) is expected to
  *light* the far side now, and the `stone between source and lamp` row is unchanged (a lamp is
  not a track). Those rows must be re-run with a launcher-built game before they are claimed
  again — they are **not** claimed here (see the gaps).
- **The sneak is the acting player's own flag.** 0.1.0 read the local key state
  (`game.keys` + `ShiftLeft`) because the old pin's `NativeServerPlayer` had no sneaking field,
  so a dedicated-server guest's erase gesture was invisible (0.1.0 gap 3). `use_on` carries
  `player`, and `PlayerRef::is_secondary_use_active` is the server's shift-key flag, so the
  gesture works for every player now.
- **The pen's click is the item's moment, not the block's.** 0.1.0's global `use_item_on` saw
  every click; 0.2.0's `use_item_on` is block-scoped, so the port attaches `use_on` to the pen.
  The observable difference is vanilla's own rule: a click that the clicked block consumes (a
  chest still opens) no longer reaches the pen. That is what upstream's
  `Item.useOn`/`RedstonePenItem.useOn` does.
- **No logger.** The 0.1.0 embedded-content helper was the only `log::warn!`; it is gone with
  the helper, and the rest of the port never logged. Nothing to route to the player.

### Traps this migration hit (new to this port)

1. **A `BlockPart` cannot read a state property.** It is handed `&dyn LevelHost`, which has
   `state_string`, `state_block`, `state_with_property` and `block_state_id`, but no
   `property`. `host.block_states()` (with `BlockMetadata`) is a `Host` method and is not
   reachable there. This port formats the state once, parses it, and caches the answer by
   `BlockState` (`Decoded`), so `block_signal` — asked very often — is a hash lookup after its
   first call. A state's properties never change for one ordinal, so the cache cannot go stale.
2. **`HashMap::new()` is not usable in a `static Mutex<HashMap<…>>`** on this toolchain
   (`E0015: cannot call non-const associated function in statics`). Use
   `LazyLock<Mutex<HashMap<…>>>`.
3. **`HostBlockStates` and `BlockMetadata` must both be in scope.** Without them the compiler
   reports `no method named block_states` and then helpfully suggests `block_state_string`,
   which points away from the real fix.
4. **The pen must be an `ItemPart`.** `use_item_on` is block-scoped, so a pen attached to the
   track's Part would never fire on a stone support. `right_click_block` is the pre-block route
   and would also draw on a chest, which vanilla's `ItemStack.useOn` does not.
5. **`HostSide` is not always a server.** `Hooks::level_tick_post` and `ItemPart::use_on` both
   carry `HostSide`; the client calls the item part for prediction. Match `HostSide::Server`,
   never unwrap.
6. **Two dimension-id shapes.** `event.dimension.key().id()` is a `&'static str`
   (`LevelKey`); `level.dimension().id(host)` is `Option<String>` (`DimensionKey`). The dirty
   sets are keyed on the string, so the Parts' queue and the tick's drain agree.
7. **The 0.1.0 neighbour helper was `updateNeighborsAt`, not the comparator one.** In 0.2.0
   that is `NeighbourUpdate::Neighbours`; `NeighbourUpdate::OutputSignal` is
   `updateNeighbourForOutputSignal` and would leave wire and pistons deaf.
8. **`level.block_state` answers `Some(air)` out of height and in unloaded chunks** (only
   `None` when the state index refuses). "Is this cell empty" is therefore a block-id test, not
   an `Option` test.
9. **`BlockState::with` fails on a missing property.** The relay's `state` latch may only be
   written for the pulse and bistable variants; writing it for the plain relay is an `Err`, so
   `relay_state` branches on `RelayKind::has_state`.
10. **The content moved, and its tools must follow.** `content/` is the package root now:
    `tools/gen_track_shapes.py` writes `data/redstonepen/horizon/block/track.json` and
    reproduces the 99-entry table unchanged; `check_binding.py` still takes the client's
    `model-states.json` as an argument.
11. **The root is packed.** `README.md` was rewritten *before* the build (it describes the SDK
    ladder, not `tools/horizon.py`), and the old repo `AGENTS.md` was retired into evidence
    because it told the reader to open `compatibility.json` and run a deleted tool.

### Gaps

1. **No in-game run in this environment.** The e2e needs a game built by
   `horizon-launcher native-build . --trust-native-code` with this package installed, and
   `horizon-launcher` is not installed here, so no `0b14f8a` client exists. `tools/e2e.sh` now
   takes `GAME=` (and `CONTROL_GAME=` for the differential) and keeps every failure-capable
   `SELFTEST*` leg; the 0.1.0 logs in `ports/_shared/evidence/redstonepen/` are **historical**
   (they drove a source-built game with the retired `.hnmod`). The behaviour they proved for
   `runtime.rs` — which is byte-identical — still stands; the *transport* and the two behaviour
   changes above are what a 0.2.0 leg must re-prove. This is `ported-partial` until that run
   exists.
2. **The conduction rows** (a conductor cell between two tracks) are the one place where 0.1.0's
   recorded e2e expectations are expected to change, because the signal read is now the engine's
   `getSignal` (see "Behaviour that changed"). Re-run them before quoting them.
3. Everything in "Gaps and deviations" above is unchanged: one track per block, no fourth arm,
   the bridge relay, pen economy, the support rule, the custom renderer, the simplified recipes
   and the out-of-scope content. The corner/T collision box gap was already closed in slice 5.
4. **No diagnostics.** A native mod may not add a crate and the SDK exports no logger; the port
   has no readout command, so a refused `set_block` is silent. That is the same as 0.1.0.

### Changelog (0.2.0), and the supersede text

> **0.2.0 — republished as an SDK `.hmod`.** Horizon's mod-API merge (launcher ≥ 0.2.70)
> retired `.hnmod` and closed **#882** (`redstonepen` 0.1.0); this version supersedes it. One flat
> `redstonepen.hmod` now carries the code **and** the content (the pen, the track with its
> straight/corner/T shapes, the four relays, models, loot, recipes, tag, creative tab and lang):
> `src/lib.rs` is the one `impl mod_api::Hooks`, `src/support.rs` the game glue (a `BlockPart` on
> the track and the relays, an `ItemPart` on the pen, the bounded level-tick solve), and
> `src/runtime.rs` is byte-identical to 0.1.0 with its 39 tests. Built against SDK `0b14f8a` /
> mixins `e59da90` for 26.3. The `.hnmod`, the mixin plan, the seven per-hook helpers and the
> embedded-content injection are gone; the pen's click is the item's `use_on`, the block moments
> are `BlockPart` methods, the signal read is the engine's `getSignal` (conduction and other
> mods' answers included) and the sneak-erase uses the acting player's own flag. Same feature
> set and the same gaps (one track per block, no fourth arm, no bridge relay, no custom
> renderer).

Skills: superpowers/using-superpowers, brainstorming, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices, rust-port

## Review fixes (2026-11-18 review, rebuilt 2026-11-19 at 0.2.1)

Skills: superpowers/using-superpowers, systematic-debugging, test-driven-development, verification-before-completion; BeautifulRust/rust-best-practices, rust-port

**Findings and fixes:**

1. **`src/support.rs:344`/`:380` — draws placed tracks for free.** Upstream charges every added
   segment through `RedstonePenItem.popRedstone` (read at
   `…/items/RedstonePenItem.java:276-301` and `…/blocks/RedstoneTrack.java:562-586`). The port now
   charges `runtime::DRAW_COST = 1` redstone dust per click that adds material (a new track, an
   extension, a widen) and refuses the click when the player cannot pay; creative pays nothing, and a
   rewire (bend/narrow) or an erase is not charged. The pen has no durability in this slice, so the
   dust comes from the main inventory.
2. **`src/support.rs:598` — adjacent writes bypassed the placement gate.** `runtime::EditRights` +
   `may_edit`/`spawn_protected`/`inside_border`/`spawn_protection_from` is the `ServerLevel.mayInteract`
   gate, applied to the extend target, the new-track target and the bend/widen position before the
   write, so a permitted click cannot draw into a protected or out-of-border cell.

**Tests.** `runtime::tests::a_drawn_segment_costs_one_redstone` and
`a_track_may_only_be_written_where_the_player_may_build` (both run red against stubs first).

**Ladder (0.2.1).** `cargo test` 51 passed · clippy `-D warnings` exit 0 · `fmt --check` exit 0 · two
builds byte-identical · `check` exit 0 (`redstonepen 0.2.1 …`) · `fits --build 0b14f8a` exit 0.

**In game — BLOCKED, not caused by this diff.** `launcher-game.sh run redstonepen` stops at
`expected track at 3,64,0 power=13, got … power=14` (`e2e-launcher-FAILED.log`): the track-to-track
step from the second to the third track in a straight run does not decay. The review diff adds
`draw_charge`/`EditRights`/`may_edit` and calls them only from `pen_click`; `solve_tracks`,
`track_supply` and `write_block` are byte-identical to 0.2.0, and the failing phase places its tracks
with `/setblock`, never through the pen. The 0.1.0 log
(`ports/_shared/evidence/redstonepen/e2e.log`) has `power=13` there, so this is a migration-era
regression in the solve, not a review finding: a follow-up slice must re-run the signal scenario, fix
the propagation, and then record `ported`.

**Package.** `redstonepen.hmod` **66,633 B**, sha256
`285287b174350551c3507343b6d7188804cec36b6d96d3763c61d4160398c230`.

## In-game leg repaired (2026-11-19, version 0.2.2)

Skills: superpowers/using-superpowers, systematic-debugging, test-driven-development, verification-before-completion; BeautifulRust/rust-best-practices, rust-port

The 0.2.1 package stopped the leg at `power=14` where the straight run should decay to 13. Diagnosed
in game with `/redstonepen probe <pos>` (shipped: a read-only readout of a track's or relay's faces,
their plain/direct answers and the value the port uses) and a side-by-side probe run:

* **The engine's `signal` is "power it conducts included" (documented).** A solid-templated block —
  the track's template is `minecraft:basalt` — answers the power it receives: a lamp beside a track
  answered that track's power, stone under a lever answered 15. `direct_signal` is the block's own
  strong power, but it is **0 for every vanilla block** (only a mod block's hook answers it), and
  `direct_signal_to` is exactly what the block receives. So neither answer alone is a block's own
  power.
* **Measured table** (probe, creative, The End): redstone block, lever, torch and a powered wire
  answer their power through `signal` with `direct_signal_to` 0; a lit lamp beside a track answers
  11 with `direct_signal_to` 11; stone under a lever answers 15 with `direct_signal_to` 15; a
  track's own `signal` is max(power, conducted-in) while its `direct_signal` is its power.
* **Fix (`runtime::own_signal`, `runtime::foreign_signal`, `runtime::vanilla_source`).** A neighbour
  that is this port's own track or relay is read from its **state** through the port's model
  (its power / its output face and phase toward this block), so no engine aggregate is involved. A
  foreign block is read as: a named vanilla source (block, lever, torch, repeater, comparator,
  observer, plates, buttons, wire, …) answers its `signal`; any other block is a conductor when it
  reports nothing but what it receives (`signal == direct_signal_to`) and is then 0. A source the
  table does not know (another mod's machine) is still a source because the two answers differ;
  the equal corner is the one case the pin cannot separate, recorded as a gap.
* **The hook's face.** `block_signal` receives the **reader's** side (the engine's aggregate passes
  the reading side the other way round), so the travel direction is `face.opposite()`; measured by
  the relay: `facing=east` lit a lamp to its east and left the one to its west dark, and the corner
  and T phases agree.
* **`may_use_item_at` needs the clicked position, not `[0, 0, 0]`.** The 0.2.1 gate asked it at the
  origin, which the engine resolves against another level/unloaded chunk and answers `None`, so a
  pen click was refused in the rare case (the run caught it once at `0,65,26`).

**Legs (0.2.2).** modded `PASS` + `EXIT:0` (the whole suite: decay, cut/drain, 20-track decay, relay
re-strengthening, corners, Ts, the four relay variants, the pen's draw/extend/bend/widen/erase, and
all 632 declared states); control `EXIT:1` (the package is absent: `unknown block name`); selftest
`EXIT:1`. `check-e2e-logs.py redstonepen-e2e --strict` → 3/3. `cargo test` 53 passed · clippy
`-D warnings` 0 · `fmt --check` 0 · two builds byte-identical · `check`/`fits --build 0b14f8a` exit 0.

**Package.** `redstonepen.hmod` **71,769 B**, sha256
`414eecfbb5fa0a5aba07172db06dd47d9ea676f8519b088172c7f56cb61077e2`.

## Slice 6 (0.2.3): re-pin to `7ec3f5b` and the fourth arm (cross junction)

**Class / tier:** `content` / `logic` (ledger). Approach from the pin's
`docs/modpacks.md`: carry-over for the content (one bend value, 15 models,
15 blockstate variants), one agent change for the behaviour (the net model
grows a fourth arm), no client or server half.

**Pin / re-cut.** The manifest named the retired `0b14f8acfd97fa2c750e42795249dcc981178ca4`.
`ports/tools/repin-port.sh redstonepen --bump patch --apply` wrote
`[native] horizon = "7ec3f5b46c2cd06bff377e8080bffef3e7edff19"` (mixins
unchanged, `e59da9094f0c2fdda6c627fe9eff22dec6a906f0`), `version = "0.2.3"`
and staged `.horizon/sdk` from `ports/_shared/sdk/7ec3f5b/`. No pin
breakage: at the unchanged code the hosted ladder was green (run
49788656847: fmt/clippy `EXIT:0`, **53 passed**, e2e `PASS` + `EXIT:0`).

**Scoped goal, from the notes' own gap list** (no `Next slice` section
existed): gap 1's *"no fourth arm (a cross/4-way junction is refused)"*,
re-gated by `REPIN-AUDIT.md` §2.2: *"the pin's limit is 2^20 states, so
2304 is legal"* (`MAX_STATES = 1 << 20`, `mod_content.rs:1500`).

**What changed.**

- `src/runtime.rs`: `Shape` arms are `[Dir; 4]` with `Arity::Four`,
  `Shape::cross(a, b, c, d)` and `CROSS_NAMES` (15 quadruples);
  `bend_name`/`from_bend` know the cross; `click_action` widens a fully
  wired T into a cross (and refuses a fifth arm); `erase_action` (via
  `drop_arm`/`from_arms`) narrows a cross back to a T.
- `src/support.rs`: the widen charge is `shape.arity() > track_now.shape.arity()`
  (a T→cross widen also adds material).
- Content: `bend` 33 → **48** values, `track.json` shapes 99 → **144**
  entries (48 bends × 3 axes), blockstates 35 → **50** variants, 15 new
  `track_<4 arms>.json` models, states 1584 → **2304**.
- Harness `tools/e2e.sh`: a cross signal rig (15, 14, 13, 13, 13) with
  cut-east / cut-up differentials, pen widen T→cross and sneak narrow
  cross→T phases, a 240-state cross sweep, the retired
  `bend=north_west_east_up` rejection replaced by a five-arm one, and
  `SELFTEST=1` now inverts the cross assertion (`SELFTEST_X` alias); the
  old 20-line inversion is `SELFTEST_BASE=1`.
- `Cargo.toml` version 0.2.3; both descriptions say one to four arms.

**Per-part pin gate.** Every part the slice touches uses hooks the port
already carries and the pin still stamps: `HookId::BlockSignal`,
`IsSignalSource`, `StateForPlacement`, `NeighborChanged`, `BlockChanged`,
`LevelTickPost`, `UseOn` (`ports/_shared/sdk/7ec3f5b/crates/horizon-mod-api/generated/wire_guest_generated.rs`).
No new symbol was needed; nothing is `blocked(<symbol>)`.

**TDD.** RED first, hosted: run 49792148935 failed to compile the five new
tests with 10 errors (`cannot find value CROSS_NAMES in this scope`,
`no associated function or constant named cross found for struct Shape`),
`EXIT:101`; `sdk-test-red.log`. GREEN: 58 tests passed hosted (53 baseline
+ 5 new; one old T-refusal test updated to the new truth).

**Verification (hosted; run 49803811463 unless stated).**

| Check | Result |
|---|---|
| fmt | `EXIT:0` |
| unit | **58 passed**, 0 failed, `EXIT:0` |
| clippy `-D warnings` | `EXIT:0`, 0 warnings |
| package build (in-workflow, pin 7ec3f5b) | `Built ./target/horizon-mod/redstonepen.hmod`, `EXIT:0` |
| native build + e2e | `PASS` + `EXIT:0`; cross rig lamps all lit, cut-arm differentials, pen widen→`bend=north_south_west_east`, narrow→`bend=north_west_east`, `accepted 240 cross states` |
| inverted SELFTEST leg | `SELFTEST_X: expecting the lit up-arm cross lamp to be dark` → `FAIL: expected lamp at 10,66,-26 lit=false, got 'minecraft:redstone_lamp[lit=true]'` → `EXIT:1` |
| delivered package (local, bare `cargo horizon-mod`) | 81,005 B, sha256 `d08f892b4f72eb83e59287a3907c93740bc2675944e94a7b081a3c0d48065299`, built twice `cmp`-identical, `check` exit 0 (`redstonepen 0.2.3 … 7ec3f5b…/e59da90…`), `fits --build 7ec3f5b…` exit 0 |

**Binding (offline cross-check, no hosted model-states export):** the
declared state set (3 axes × 48 bends × 16 powers = 2304) matches exactly
one blockstate variant each, every referenced model file exists, and no
selector names an undeclared property: `unbound states: 0  states with >1
variant: 0  missing models: []`.

**Coverage.**

| jar family | Status |
|---|---|
| pen item + draw/extend/bend/widen/narrow/erase | tested (`e2e-default.log`, pen phases incl. cross widen/narrow) |
| track block: straight, corner, T, cross; power, signal, connectivity | tested (cross 15,14,13,13,13; cut-arm differentials; 48+192+320+240 state sweeps) |
| relay plain / inverted / pulse / bistable | tested (relay phases + 72-state sweep) |
| state declaration + blockstate binding | tested (sweeps in game + offline binding cross-check) |
| loot tables / tags / recipes | not tested in the 0.2.x harness (data carried unchanged since 0.1.0, whose embedded leg checked them); a later slice should craft each recipe |
| bridge relay | blocked(no-per-side-direct-read) |
| comparator output, custom renderer, pen economy, support rule | gaps as in "Gaps and deviations" (unchanged) |

**Changelog (0.2.3).** The track net grows a fourth arm: a cross junction,
drawn by widening a fully wired T with the pen and narrowed back with a
sneak click. Re-cut at Horizon 7ec3f5b (the pin the package now names);
no other behaviour changed.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

## Next slice (0.2.3 proposal, consumed by 0.2.4)

Family: the **bridge relay**, from `Gaps and deviations` 4 (*"bridge relay is
blocked (needs a rotation/left-right state and the per-side direct read
`getDirectSignal(wire, side) − 2` …)"*). Why it fits `logic`: it is one more
relay variant (a state property plus the existing `block_signal` read), and the
0.2.2 repair showed the per-side read can be rebuilt from state
(`signal_toward`/`own_signal`), so a left-to-right pass with input−2 is
expressible with a `rotation` property. In-game assertion: a source into the
bridge's input face lights a lamp on the output face at input−2 while a lamp on
the reverse face stays dark, read back with `ctl block` on the bridge's state,
and a `SELFTEST_BRIDGE=1` run inverts the output lamp expectation so it exits 1.

## Slice 7 (0.2.4): the bridge relay (input side to output face at input - 2)

**Class / tier:** `content` / `logic` (ledger). Approach from the pin's
`docs/modpacks.md`: carry-over for the block's content (one block definition, a
384-variant blockstate, loot, recipe, tab entry, lang), one agent change for the
behaviour (the directional pass). No client or server half. Licence unchanged
(MIT, rank 0; local-only until publishing is approved).

Pin: `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110.

### Gate (quoted)

- Scoped goal: the notes tail at gate, quoted verbatim in the section above
  (`Next slice (0.2.3 proposal, consumed by 0.2.4)`). It is **not pin-gated**:
  `neighbour_signal` already rebuilds the per-side read from state (the 0.2.2
  repair), and the pin stamps every hook this slice touches
  (`HookId::BlockSignal`, `IsSignalSource`, `StateForPlacement`,
  `NeighborChanged`, `BlockChanged`, `LevelTickPost`) plus
  `LevelHost::block_state`/`state_with_property` and
  `LevelRef::signal`/`set_block`/`update_neighbors` in
  `ports/_shared/sdk/7ec3f5b/crates/`. Nothing is `blocked(<symbol>)`.
- `python3 var/autopilot/licence-gate.py redstonepen` ->
  `redstonepen: MIT  status=ported -> dispatchable`, exit 0.
- `python3 var/autopilot/dispatch-gate.py redstonepen` ->
  `redstonepen: licence -> MIT: ok` /
  `redstonepen: registry -> OURS on main (status=ported): publish an Update, never an Add`,
  exit 0.
- Manifest before the slice: pin `7ec3f5b46c…` (campaign pin), version
  `0.2.3`, delivered `redstonepen.hmod` 81,005 B sha256 `d08f892b…65299`.
- Merge state: `gh pr list --repo horizon-rust/horizon-mods --search redstonepen`
  -> `2570  Update redstonepen 0.2.3  AdLf0208:submit/redstonepen-0.2.3  OPEN`;
  `gh api …/mods/redstonepen.toml?ref=main` newest record `0.2.2`. So `0.2.4`
  is unused.
- Author repo: the registry entry's `source = https://github.com/AdLf0208/redstone_pen`;
  `gh repo view AdLf0208/redstone_pen` -> exists, default `main`, branch
  `test/github-actions-redstonepen` present.
- Resume check: the last hosted run on the branch was 49803811463 (0.2.3,
  success) and the tree carried no bridge work (`grep -rn bridge src/` -> only
  the 0.2.3 test asserting the bridge id is unknown). Nothing was redone.

### What changed

- `src/runtime.rs`: `bridge_sides` (the four pass sides in a right-handed
  cycle), `bridge_input`, `bridge_power` (`input - 2`, floored), `bridge_signal`
  (output face only), `bridge_rotation` (the look's in-plane side); five new
  tests, written and run RED first.
- `src/support.rs`: the `Decoded::Bridge` variant, `BRIDGE_KEY`, the bridge in
  registration, the signal answer, the placement state, the queue
  (`State.bridges`, `mark_bridge`, every marking path), `solve_bridges` at
  `level_tick_post` (read the input side, store the pass value),
  `bridge_at`/`with_bridge_power`, the probe.
- Content: `data/redstonepen/horizon/block/bridge_relay.json` (template
  `minecraft:end_rod`, `rotation` 0..3 + `power` 0..15),
  `assets/redstonepen/blockstates/bridge_relay.json` (384 variants), loot
  (self-drop), recipe (pulse relay -> bridge), the creative tab entry and lang.
- Harness: the bridge rig, the rotation and reverse-source differentials,
  `SELFTEST_BRIDGE` (`SELFTEST=1` now aliases it; the cross inversion stays
  `SELFTEST_X=1`), the 384-state sweep, the give, the header.

### Per-part verdicts

| Part | Verdict |
|---|---|
| input side chosen by `rotation` | tested (unit; e2e rotation differential) |
| pass at `input - 2` | tested (unit; e2e `power=13` from a 15 source) |
| output face only; reverse faces dark | tested (unit; e2e both reverse lamps dark) |
| a source on the reverse side drives nothing | tested (e2e) |
| state declaration + binding | tested (384 states accepted in game; offline binding 384/384) |
| item give | tested (e2e) |
| the front 15-output relay half | not ported in this slice (the pass is the scoped family) |

### Re-cut verdict

None. The manifest already named `7ec3f5b` at 0.2.3, so the slice ran on the
current bytes; the patch moved to `0.2.4` only because the product landed (main
0.2.2, open PR #2570 0.2.3, so 0.2.4 is unused).

### Hosted evidence (Tier G primary, GH backend)

Run **49822209114** on `AdLf0208/redstone_pen@test/github-actions-redstonepen`
(sha `5f36162b…028f`): `ROUTE_DECISION backend=github kind=full override=--backend (route said circle)`.
The route said Circle (`ROUTE_RATIONALE=full: spend-Circle-first remaining 27728 > 25% of 30000 (GH core 97%)`),
but the Circle dispatch failed at checkout (`checkout key has zero length`,
`Permission denied (publickey)`), so the same prepared branch was dispatched on
GitHub.

| Check | Result |
|---|---|
| fmt | `EXIT:0` |
| unit | **63 passed**, 0 failed, `EXIT:0` (58 baseline + 5 bridge) |
| clippy `-D warnings` | `EXIT:0` |
| package build (in-workflow) | `Built ./target/horizon-mod/redstonepen.hmod`, `EXIT:0` |
| native build | `native-7ec3f5b-f4c0ec17e980 built and selected for its instance.`, `EXIT:0` |
| e2e | `PASS` + `EXIT:0`; the bridge phases read `power=13` back, light the output lamp, keep both reverse lamps dark, drop to `power=0` at rotation 1 and with a reverse source, and accept 384 bridge states |
| inverted SELFTEST leg | `SELFTEST_BRIDGE: expecting the lit bridge output lamp to be dark` -> `FAIL: expected lamp at 25,64,20 lit=false, got 'minecraft:redstone_lamp[lit=true]'` -> `EXIT:1` |

The earlier runs of this slice, kept for the TDD record: 49810833717 (ladder red
at `fmt` on the new tests), 49812794016 (RED: 26 x
`error[E0425]: cannot find function bridge_* in this scope`, `EXIT:101`),
49817836639 (e2e PASS, one unit test red: rotation at pitch 90), 49820075936
(e2e PASS, clippy red: an unused binding). Circle runs 12ac7ed8/1fa92094 failed
at checkout and are superseded.

Screenshots: the harness is `--headless` and calls no `ctl screenshot`, so the
run captured no frames; no visual claim is made (no `e2e-shots` artifact).

### Binding (offline cross-check; no hosted model-states export)

`python3 tools/check_binding.py --offline` -> `PASS: every state binds`:
track 2304 states/50 variants/0 unbound, relay 12/12/0, inverted 12/12/0, pulse
24/24/0, bistable 24/24/0, bridge 384/384/0 (every state matching exactly one
variant), no missing models.

### Delivered package (0.2.4)

`redstonepen.hmod` **86,019 B**, sha256
`62436a4b98e9527c92d1be437b383fd322ab98b18446aeacaf6cbb6e80572894`, version
inside `0.2.4`, pin `7ec3f5b…`/`e59da90…`; built twice with the pin's
`cargo horizon-mod build`, `cmp`-identical; `check` exit 0; `fits --build 7ec3f5b…`
exit 0.

### Coverage

| jar family | Status |
|---|---|
| bridge relay: input->output pass at -2, rotation, reverse faces | tested (bridge rig + 384-state sweep) |
| bridge relay: front 15-output relay half | not ported (this slice carries the pass only) |
| bridge relay: wire-connected gating / bridge-to-bridge recursion | not ported (the output face answers any neighbour) |
| loot tables / tags / recipes (incl. the bridge recipe) | not tested in the 0.2.x harness (unchanged gap) |

### Changelog (0.2.4)

The bridging relay is ported: it passes a signal from its input side to its
output face at input minus 2, every other face stays dark, its rotation selects
the input side, and the pass is re-solved every level tick. 384 bridge states
are declared and bound.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

## Next slice (0.2.4 proposal, consumed by 0.2.5)

Family: **the support rule**, from `Gaps and deviations` 6 (*"a track does not
require or lose its supporting face; the track is free-standing. Upstream
removes the face elements whose support is gone."*). Why it fits `logic`: it is
the existing `neighbor_changed`/`block_changed` queue and the track's own
`Shape`, no new hook (`LevelRef::block_state` already reads the face behind each
arm). In-game assertion: draw a track on a stone support, remove the support,
and assert with `ctl block` that the track is gone (or narrowed to its supported
arms) while an identical track whose support stays is unchanged; a
`SELFTEST_SUPPORT=1` run inverts the expectation so it exits 1.

## Slice 8 (0.2.5): the support rule (a track with no supporting face is removed)

**Class / tier:** `content` / `logic` (ledger). Approach from the pin's
`docs/modpacks.md`: carry-over for the content; one agent change for the
behaviour (the track's own support check inside the existing solve). No client
or server half. Licence unchanged (MIT, rank 0; local-only until publishing is
approved).

Pin: `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110.

### Gate (quoted)

- Scoped goal: the notes tail at gate, quoted verbatim in the section above
  (`Next slice (0.2.4 proposal, consumed by 0.2.5)`), from `Gaps and
  deviations` 6. It is **not pin-gated**: the pin stamps
  `Host::level_block_face_sturdy(LevelRef, [i32; 3], BlockFace, SupportType)`
  (`ports/_shared/sdk/7ec3f5b/crates/horizon-mod-vocab/src/host/levels.rs`) and
  the existing `BlockChanged`/`NeighborChanged`/`LevelTickPost` hooks carry the
  re-evaluation, so no new hook was needed.
- `python3 var/autopilot/licence-gate.py redstonepen` ->
  `redstonepen: MIT  status=ported -> dispatchable`, exit 0.
- `python3 var/autopilot/dispatch-gate.py redstonepen` ->
  `redstonepen: licence -> MIT: ok` /
  `redstonepen: registry -> OURS on main (status=ported): publish an Update, never an Add`,
  exit 0.
- Manifest before the slice: pin `7ec3f5b46c…` (campaign pin), version `0.2.4`,
  delivered `redstonepen.hmod` 86,019 B sha256 `62436a4b…2894`.
- Merge state: `gh pr view 2570` -> `{"state":"MERGED","mergedAt":"2026-12-16T15:24:55Z","title":"Update redstonepen 0.2.3"}`;
  `gh pr view 2600` -> `{"state":"MERGED","mergedAt":"2026-12-16T16:23:22Z","title":"Update redstonepen 0.2.4"}`;
  `gh pr list --state open --search redstonepen` -> empty; the `main` entry's
  newest record is `0.2.4`. So **`0.2.5` is unused**.
- Author repo: `AdLf0208/redstone_pen`, default `main`; the test branch
  `test/github-actions-redstonepen` is the only write path (head `c41ff81` after
  this slice's prepare).

### What changed

- `src/runtime.rs`: `supported(faces: [Option<bool>; 6]) -> bool` (one adjacent
  support keeps the cell; an unreadable `None` face keeps it too) plus the tests
  `a_track_needs_one_supporting_face` and `an_unreadable_face_keeps_the_track`.
- `src/support.rs`: `support_faces` reads each of the six neighbours' face
  toward the cell with `level.block_face_sturdy(host, neighbour, face.opposite(),
  SupportType::Full)` (upstream `canBePlacedOnFace`, `RedstoneTrack.java:346-355`),
  `track_supported` applies the pure decision, and `solve_tracks` removes an
  unsupported track: an air write through the port's `write_block` (whose
  `writing` sentinel swallows its own `block_changed`) followed by
  `mark_around_at`, which queues the neighbours by hand.
- Harness `tools/e2e.sh`: the support phase (a floor-supported track, a
  side-supported track and a twin whose support stays; the two supports are
  removed, the twin is unchanged), `SELFTEST_SUPPORT=1`, and `SELFTEST=1` now
  aliases it.
- Manifest/version `0.2.5` (`horizon-mod.toml`, `Cargo.toml`); `README.md`,
  `CONTENT.md` and the new `RECEIPT.md` describe these bytes.

### Per-part verdicts

| Part | Verdict |
|---|---|
| the pure support decision | tested (unit; one support keeps, six false removes, an unreadable face keeps) |
| the six face reads at the pin's `SupportType::Full` | tested (e2e: a track on a floor block and a track against a side block both survive while supported) |
| removal of the last-supported track + neighbour re-queue | tested (e2e: both tracks read `minecraft:air` after the support is removed) |
| the supported twin (differential) | tested (e2e: the twin track keeps `axis=x`) |
| inversion of the support assertion | tested (`SELFTEST_SUPPORT=1` -> `EXIT:1`) |
| upstream's piston/hopper exceptions in `canBePlacedOnFace` | not ported (the reduction below) |
| per-face element narrowing | not expressible (the state records no faces) |

### Re-cut verdict

**None.** The manifest already named `7ec3f5b` at `0.2.4`, so the slice ran on
the current pin; the version moved to `0.2.5` because `0.2.4` is on `main`.

### The reduction this slice makes (recorded, not a defect)

Upstream removes the wire elements on a face whose support is gone and removes
the block when no element remains (`handleShapeUpdate`, `:980-1008`, answering
`getWireFlags() != 0`). This port's state does not record which faces carry wire
elements (a straight track's two arms can lie on any of four faces), so the check
it can express is the necessary condition: **at least one adjacent face is a
support**. A track that loses its last support is removed; a track with another
support stays even where upstream would have narrowed it. The pin's face query
is the general `isFaceSturdy` answer, so upstream's piston-base/moving-piston/
hopper special cases are not modelled either.

### TDD (red first, hosted)

- **RED:** hosted run **49889134855** (head `17e93ad`, the `0.2.4` sources plus
  the new tests) failed the unit job with `EXIT:101`: five
  `error[E0425]: cannot find function `supported` in this scope`
  (`src/runtime.rs:2200`, `:2205`, `:2208`, `:2214`, `:2219`). Mirror:
  `ports/_shared/evidence/redstonepen/repin-7ec3f5b/sdk-test-red-0.2.5.log`.
- **An intermediate run proved the in-game assertion can fail:** hosted run
  **49899690515** had the ladder green (65 unit tests, clippy `EXIT:0`) but the
  e2e support phase red:
  `FAIL: expected 4,67,-20 to be minecraft:air, got 'redstonepen:track[axis=x,bend=none,power=0]'`
  + `EXIT:1`. The glue was corrected and re-run.
- **GREEN:** hosted run **49909955049** (head `c41ff81`, the exact bytes now in
  the tree, with the documented `CLONE`/`PORT` harness adaptation).

### Hosted evidence (Tier G primary, GH backend)

Run **49909955049** on `AdLf0208/redstone_pen@test/github-actions-redstonepen`
(sha `c41ff811d02f7a26f5e4d0ffd2198f03dc5076af`):
`ROUTE_DECISION backend=github kind=full run=49909955049`
(`ROUTE_RATIONALE=github primary (pipeline order: 1 GitHub Actions, 2 Cloudflare Builds, 3 CircleCI; GH core 97%)`).

| Check | Result |
|---|---|
| fmt | `EXIT:0` |
| unit | **65 passed**, 0 failed, `EXIT:0` (63 baseline + 2 support) |
| clippy `-D warnings` | `EXIT:0` |
| package build (in-workflow) | `Built ./target/horizon-mod/redstonepen.hmod`, `EXIT:0` |
| native build | `native-7ec3f5b-2850dc16e232 built and selected for its instance.`, `EXIT:0` |
| e2e | `PASS` + `EXIT:0`; the support phase reads `4,67,-20: minecraft:air`, `12,67,-19: minecraft:air`, `8,67,-20: redstonepen:track[axis=x,bend=none,power=0]`, and every earlier family (signal decay, relays, corner/T/cross, pen, bridge, the 2304-track/72-relay/384-bridge state sweeps) stays green |
| inverted SELFTEST leg | `SELFTEST_SUPPORT: expecting the unsupported track to survive` -> `FAIL: expected state at 4,67,-20 to contain axis=x, got 'minecraft:air'` -> `EXIT:1` |

Visual: headless (the harness launches the game with `--headless` and calls no `ctl screenshot`; it has no `--offscreen` leg), no frames, no visual claim

CI: backend=github (ROUTE_DECISION backend=github kind=full run=49909955049); single backend: no other backend tried

### Delivered package (0.2.5)

`redstonepen.hmod` **87,108 B**, sha256
`aadb71184940b5535b6a535d9c76f841c89928a9e9dfcc5fbc2550aa532506f9`, version
inside `0.2.5`, pin `7ec3f5b…`/`e59da90…`; built twice with the PATH
`cargo horizon-mod build`, `cmp`-identical; `check` exit 0
(`redstonepen 0.2.5 (native-mod, format native-1/7ec3f5b…/e59da90…, for 26.3)`);
`fits --build 7ec3f5b` exit 0 (`Redstone Pen: / 7ec3f5b  made for`).

### Coverage

| jar family | Status |
|---|---|
| support rule: a track whose last supporting face is gone is removed | tested (support phase, run 49909955049) |
| support rule: a supported track (floor or side) keeps its cell | tested (support phase differential) |
| support rule: per-face element narrowing; piston/hopper exceptions | not expressible / not ported (the reduction above) |
| every earlier family (pen, track shapes, relays incl. bridge, states) | tested (same run, unchanged phases) |
| loot tables / tags / recipes | not tested in the 0.2.x harness (unchanged gap; see `Next slice`) |

### Changelog (0.2.5)

The support rule is ported: a track now checks the six faces around it when it is
solved and is removed when none of them supports it, with its neighbours
re-queued; a track that keeps a support (on the floor or against a side) is
unchanged, and an unreadable face keeps it rather than destroying it. Upstream
narrows per face where this port's state cannot record faces, so the port checks
the necessary condition and removes the cell. The pen, the relays, the four
track shapes and every earlier family are unchanged.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

## Next slice (0.2.5 proposal, consumed by 0.2.6)

Family: **the carried recipes, loot tables and tags, proved in game** (the parity
rule's sharpest outstanding row), from the coverage table's *"loot tables / tags /
recipes: not tested in the 0.2.x harness …; a later slice should craft each
recipe"*. Why it fits `logic`: it needs no new hook - a crafting table is a
vanilla block, the harness already drives `ctl screen`/`menu` + `click-slot`, and
`ctl block`/`ctl inventory` read the result. In-game assertion: in a crafting
table, craft the pen (redstone block + feather), the relay (`CCT`/`CCD` = 4
cobblestone + redstone torch + redstone) and the chain
relay -> inverted -> bistable -> pulse -> bridge, asserting each result id and
count in `ctl inventory` and that every ingredient was consumed (`ctl inventory`
slot counts); then break a placed track with a pickaxe and assert the
`minecraft:redstone` drop, break each relay and assert its self-drop, and mine a
track bare-handed vs with a pickaxe to prove the `mineable/pickaxe` tag; a
`SELFTEST_RECIPE=1` run inverts one result expectation so it exits 1.

## Slice 9 (0.2.6): the carried recipes, loot tables and tags, proved in game

**Class / tier:** `content` / `logic` (ledger). Approach from the pin's
`docs/modpacks.md`: the content is carried data; this slice adds no hook and no
behaviour of its own - it proves the carried data in game and fixes the one
defect that proof found. No client or server half. Licence unchanged (MIT,
rank 0; local-only until publishing is approved).

Pin: `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110.

### Gate (quoted)

- Scoped goal: the notes tail at gate, quoted verbatim in the section above
  (`Next slice (0.2.5 proposal, consumed by 0.2.6)`), from the coverage
  table's *"loot tables / tags / recipes: not tested in the 0.2.x harness …; a
  later slice should craft each recipe"* - the parity rule's sharpest
  outstanding row.
- `python3 var/autopilot/licence-gate.py redstonepen` ->
  `redstonepen: MIT  status=ported -> dispatchable`, exit 0.
- `python3 var/autopilot/dispatch-gate.py redstonepen` ->
  `redstonepen: licence -> MIT: ok` /
  `redstonepen: registry -> OURS on main (status=ported): publish an Update, never an Add`,
  exit 0.
- `python3 ports/tools/precheck-mod.py redstonepen` -> exit 3, the expected
  continuation verdict (`already ported - not a new dispatch`; `port directory
  exists: ports/redstonepen (continue it, do not scaffold anew)`).
- Merge state at the gate:
  `gh pr list --repo horizon-rust/horizon-mods --state open --search redstonepen`
  -> `2708  Update redstonepen 0.2.5  AdLf0208:submit/redstonepen-0.2.5  OPEN`;
  the `main` entry's newest merged record is `0.2.4` (PR #2600, merged
  2026-12-16T16:23:22Z). So `0.2.5` is on an open PR and **`0.2.6` is unused**.
- Manifest before the slice: pin `7ec3f5b46c…`, version `0.2.5`, delivered
  `redstonepen.hmod` 87,108 B sha256 `aadb7118…06f9`.

### What changed

- `data/minecraft/tags/block/mineable/pickaxe.json`: `redstonepen:bridge_relay`
  added. The bridge relay (slice 7, 0.2.4) was the only carried block missing
  from the tag, while `CONTENT.md` says every block is pickaxe-mineable and the
  other five are listed. Proved in game first (the RED run's missing
  `TAG_BRIDGE`), fixed, re-proved.
- Version `0.2.6` (`horizon-mod.toml`, `Cargo.toml`).
- Harness `tools/e2e.sh` + the new `tools/craft_check.py`:
  - the launch is `--offscreen` instead of `--headless` (the click-slot path
    needs a renderer; the hosted runner has Xvfb + lavapipe);
  - the crafting phase: a real crafting table, `ctl screen`/`click-slot`, the
    pen (redstone block + feather), the relay (`CCT`/`CCD`), and the chain
    relay -> inverted -> bistable -> pulse -> bridge, each result taken into
    the inventory with the grid consumed; the wrong-ingredient controls stay
    empty; one screenshot of the open table is taken for the visual verdict;
  - the tag phase: `execute if block <pos> #minecraft:mineable/pickaxe` for all
    six blocks;
  - the drops phase (survival): a track breaks to redstone and every relay to
    itself, with an iron pickaxe and bare-handed (the carried blocks declare
    `requires_tool: false`, so the bare hand drops too: at this pin the tag is
    the tool-speed tag, not a drop gate);
  - `SELFTEST_RECIPE=1` inverts the pen's expected result; `SELFTEST=1` is now
    its alias (the older inversions keep their own names, `SELFTEST_SUPPORT`
    included).
- `README.md`, `RECEIPT.md` and `CONTENT.md` describe the 0.2.6 bytes.

### The defect this slice found (and fixed)

The in-game tag proof found `redstonepen:bridge_relay` absent from
`#minecraft:mineable/pickaxe` while every other carried block was listed and
`CONTENT.md` claimed all were. Evidence: RED run **49953479007** ended
`FAIL: missing tag message TAG_BRIDGE (mineable/pickaxe)` + `EXIT:1` after
`TAG_TRACK`…`TAG_BISTABLE` were found. Minimal fix: the one tag entry; the
GREEN run finds `TAG_BRIDGE`. The drop proof shows the consequence is tool
mining speed only (the loot table drops bare-handed too, because the block
sets `requires_tool: false`), so no player-visible drop changed - the tag now
matches the block family's own declaration.

### Per-part verdicts

| Part | Verdict |
|---|---|
| pen recipe (redstone block + feather -> pen) | tested (craft_check: result taken, grid consumed) |
| relay recipe (`CCT`/`CCD`) | tested (craft_check) |
| relay -> inverted -> bistable -> pulse -> bridge chain | tested (each crafts from the previous crafted result) |
| wrong ingredients craft nothing | tested (stick + feather; a stick in the torch cell) |
| track loot (redstone) and every relay's self-drop | tested (`ctl break` replies, survival) |
| pickaxe vs bare hand | tested (both drop; `requires_tool` is false on every carried block) |
| `#minecraft:mineable/pickaxe` membership | tested (all six; the bridge was the RED) |
| inversion of the recipe assertion | tested (`SELFTEST=1` -> `EXIT:1` at the pen result) |

### Re-cut verdict

**None.** The manifest already named `7ec3f5b` at 0.2.5, so the slice ran on the
current pin; only the version moved (`0.2.5` is on open PR #2708).

### TDD (red first, hosted)

- **RED:** hosted run **49953479007** (head `b8872fe`): the crafting phase
  PASSED (`pen -> {"count": 1, "item": "redstonepen:pen", "slot": 200}`, the
  relay and the whole chain, the wrong-ingredient controls `null`), the tag
  phase FAILED `FAIL: missing tag message TAG_BRIDGE (mineable/pickaxe)` +
  `EXIT:1`; the ladder was green (fmt `EXIT:0`, **65 passed**, clippy
  `EXIT:0`, package build `EXIT:0`, native build `EXIT:0`). Mirror:
  `ports/_shared/evidence/github-actions-probes/redstonepen/run-49953479007/`.
- Harness corrections found on the way (both harness, not the port): run
  **49951511275** failed `expected state at 144,70,42 to contain facing=down,
  got 'minecraft:air'` - the relay-grid read was ~110 blocks from the player
  and `ctl block` answers air for an unloaded chunk, so the harness now stands
  beside the row before reading it. Run **49961952360** failed `cannot select
  the pickaxe` - in survival `/give` lands in the main inventory, so the
  harness now writes it to `hotbar.0` with `item replace`.
- **GREEN:** hosted run **49978315417** (head `582c7db`), the exact bytes in
  this tree: the default leg `PASS` + `EXIT:0`; the inverted leg
  `SELFTEST_RECIPE: expecting the pen result to be a relay (selftest, must fail)`
  -> `FAIL: pen: expected 1 redstonepen:relay, got {'count': 1, 'item':
  'redstonepen:pen', 'slot': 200}` -> `EXIT:1` (the workflow's inverted step
  is ✓).

### Hosted evidence (Tier G primary, GH backend)

Run **49978315417** on `AdLf0208/redstone_pen@test/github-actions-redstonepen`
(sha `582c7dbd681c5c14ff581db5bb65862a9574ee33`):
`ROUTE_DECISION backend=github kind=full`
(`ROUTE_RATIONALE=github primary (pipeline order: 1 GitHub Actions, 2
Cloudflare Builds, 3 CircleCI; GH core 83%)`, from the dispatch attempt; the
push-triggered twin ran because the API was throttled during the branch
lookup).

| Check | Result |
|---|---|
| fmt | `EXIT:0` |
| unit | **65 passed**, 0 failed, `EXIT:0` |
| clippy `-D warnings` | `EXIT:0` |
| package build (in-workflow) | `Built ./target/horizon-mod/redstonepen.hmod`, `EXIT:0` |
| native build | `native-7ec3f5b-45f032fac8a9 built and selected for its instance.`, `EXIT:0` |
| e2e | `PASS` + `EXIT:0`; the crafting phase crafted the pen, the relay and the chain; the tag phase found all six; the drop phase read track -> `{"minecraft:redstone":1}` and relay/inverted/pulse/bistable/bridge -> self, and the bare-hand differential the same |
| inverted SELFTEST leg | `EXIT:1` at the pen result (above) |

Visual: screenshots read-open 1 frame(s), sha256 fd3b0aad72f9e9ba9d131f4fa511af3adc32ccd97d94e0285fc4c233d6e7fa0e, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full run=49978315417); single backend: no other backend tried

The frame (read-open with the read tool from the mirrored `e2e-shots`
artifact) is the open crafting table at the pen recipe, 1280x720, a rendered
non-blank screen (520 colours, mean RGB 77,76,75); it agrees with the parsed
`pen -> {"count": 1, "item": "redstonepen:pen", "slot": 200}` (the result slot
shows the pen). PNG deleted after the verdict; the hash is in
`shots-49978315417/shots-manifest.txt`.

### Delivered package (0.2.6)

`redstonepen.hmod` **87,227 B**, sha256
`08151f10811a9e915ea03dee5f1acd439011a41ca9a97d6f4c161195f578e1ce`, version
inside `0.2.6`, pin `7ec3f5b…`/`e59da90…`; built twice with the PATH
`cargo horizon-mod build`, `cmp`-identical; `check` exit 0
(`redstonepen 0.2.6 (native-mod, format native-1/7ec3f5b…/e59da90…, for 26.3)`);
`fits --build 7ec3f5b` exit 0 (`Redstone Pen: / 7ec3f5b  made for`). The bytes
were rebuilt once after the `README.md` edit (the README is packed); the hosted
GREEN run 49978315417 proves the same code and data (the README is not part of
the hosted branch subset).

### Coverage

| jar family | Status |
|---|---|
| recipes: pen, relay, the variant chain, the bridge | tested (craft_check, GREEN run 49978315417) |
| loot tables: track -> redstone; every relay self-drops | tested (survival `ctl break` replies) |
| tags: `#minecraft:mineable/pickaxe` on all six blocks | tested (the bridge was the RED and is fixed) |
| other block/item tags | none carried |
| every earlier family (pen, shapes, relays, bridge, support, states) | tested (same run, unchanged phases) |

### Changelog (0.2.6)

The carried data is proved in game and one tag defect is fixed: the bridge relay
is now in `#minecraft:mineable/pickaxe` like the other five blocks (it was the
only one missing). Every carried recipe crafts in a real crafting table (the
pen, the relay and the relay -> inverted -> bistable -> pulse -> bridge chain,
with the wrong-ingredient controls empty), and in survival a track drops
redstone and every relay drops itself, with a pickaxe or bare-handed. No code
changed.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

## Next slice (0.2.6 proposal, consumed by 0.2.7)

Family: **the bridge relay's wire-connected gating** (and bridge-to-bridge
recursion), from the 0.2.4 coverage table's *"bridge relay: wire-connected
gating / bridge-to-bridge recursion | not ported (the output face answers any
neighbour)"*. Why it fits `logic`: it is the existing bridge solve plus the
track's own connectivity test (`connected`), no new hook. In-game assertion: a
bridge whose output face touches air emits nothing (the output lamp stays
dark) while the same bridge with a wire or track on its output face passes
`input - 2`; two bridges in series read `input - 2` then `input - 2` again
(proved by the `ctl block` `power=` values on both), and a
`SELFTEST_BRIDGE_GATE=1` run inverts one of those expectations so it exits 1.

## Slice 10 (0.2.7): the bridge relay's wire-connected gating and bridge-to-bridge recursion

**Class / tier:** `content` / `logic` (ledger). Approach from the pin's
`docs/modpacks.md`: carry-over for the content; one agent change for the
behaviour (the pass is emitted only into a wire or a track that points back, and
a bridge input reads through an aligned bridge). No client or server half.
Licence unchanged (MIT, rank 0; local-only until publishing is approved).

Pin: `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110.

### Gate (quoted)

- Scoped goal: the notes tail at gate, quoted verbatim in the section above
  (`Next slice (0.2.6 proposal, consumed by 0.2.7)`), from the 0.2.4 coverage
  table's *"bridge relay: wire-connected gating / bridge-to-bridge recursion |
  not ported (the output face answers any neighbour)"*. It is **not pin-gated**:
  it is the existing bridge solve plus the track's own `connected` test
  (`Shape::has_arm`), no new hook; the pin stamps every hook the bridge already
  uses (`HookId::BlockSignal`, `IsSignalSource`, `StateForPlacement`,
  `NeighborChanged`, `BlockChanged`, `LevelTickPost`).
- `python3 var/autopilot/licence-gate.py redstonepen` ->
  `redstonepen: MIT  status=ported -> dispatchable`, exit 0.
- `python3 var/autopilot/dispatch-gate.py redstonepen` ->
  `redstonepen: licence -> MIT: ok` /
  `redstonepen: registry -> OURS on main (status=ported): publish an Update, never an Add`,
  exit 0.
- `python3 ports/tools/precheck-mod.py redstonepen` -> exit 3, the expected
  continuation verdict (`already ported - not a new dispatch`; `port directory
  exists: ports/redstonepen (continue it, do not scaffold anew)`).
- Merge state at the gate: `gh pr view 2708 --repo horizon-rust/horizon-mods`
  -> `{"headRefName":"submit/redstonepen-0.2.5","mergedAt":null,"number":2708,"state":"OPEN","title":"Update redstonepen 0.2.6"}`;
  the `main` entry's newest merged record is `0.2.4` (PR #2600, merged
  2026-12-16T16:23:22Z). So `0.2.5` and `0.2.6` ride one open PR and
  **`0.2.7` is unused**.
- Manifest before the slice: pin `7ec3f5b46c…`, version `0.2.6`, delivered
  `redstonepen.hmod` 87,227 B sha256 `08151f10…e1ce`.

### Upstream re-read at the gate (`BridgeRelayBlock`, `CircuitComponents.java:631-739`)

Re-derived from the clone at `f8a37d50969131d22a7f51a7ae0a54d34690e945`:

- `getInputPower` (`:640-673`) is the recursive input read, guarded by
  `power_update_recursion_level_ < 32` (`:645`): a wire answers
  `max(0, getDirectSignal(side) - 2)`, a track `max(0, getRedstonePower(side,
  true) - 2)`, and a **bridge** neighbour recurses only when it shares this
  bridge's `FACING` and its `ROTATION` parity (`:651-656`), answering 0
  otherwise; any other block is the ordinary `getSignal` plus the weak-power
  gathering over the other five sides (`:662-671`).
- `isWireConnected` (`:675-679`) is `redstone_wire` or the track block.
- `getSignal` (`:686-698`): the relay half on one face (`POWERED ? 15 : 0`),
  then only for the left/right sides - the pass when the asker is
  wire-connected, the pass read from the left input when the asker is a signal
  source, and 0 for everything else.

### What changed

- `src/runtime.rs`: `BridgeTarget` (`Open`, `Wire`, `Track { holds_arm }`,
  `Bridge { aligned }`), `BridgeAnswer` (`Dark`, `Pass`, `Through`),
  `bridge_answer` and `bridge_aligned` (the same output face and the same
  rotation parity), with two tests written and run RED first.
- `src/support.rs`: `Decoded::Bridge` carries its `rotation`; `solve_bridges`
  gates the stored pass (`BridgeAnswer::Dark` stores 0) and reads its input
  through `bridge_supply`, which follows an aligned bridge chain (depth-limited
  at 32, upstream's guard) to the power behind it, so every bridge in a chain
  stores the same `input - 2`; `bridge_target_at` classifies the cell on the
  output face (wire, track holding the arm back, aligned bridge, else open).
- Harness `tools/e2e.sh`: the bridge rig asserts the stored pass is 0 with air
  or a lamp on the output face and 13 with a wire or a pointing-back track (a
  non-pointing track is 0); a two-bridge series reads 13 on **both**; the
  reverse-face and rotation differentials stay; `SELFTEST_BRIDGE_GATE=1`
  inverts the air expectation and `SELFTEST=1` is now its alias
  (`SELFTEST_RECIPE` keeps its own name); the drops phase waits for the
  pickaxe to land before reading the held item.
- Version `0.2.7` (`horizon-mod.toml`, `Cargo.toml`); `README.md`,
  `RECEIPT.md` and `CONTENT.md` describe these bytes.

### Per-part verdicts

| Part | Verdict |
|---|---|
| the pass is emitted only into a wire or a track holding the arm back | tested (unit truth table; e2e air/lamp cells read 0, wire/track cells 13) |
| a bridge input reads through an aligned bridge | tested (unit alignment; e2e series 13 and 13) |
| the recursion guard (32) | unit-only (a chain longer than the guard is not built in game) |
| the bridge's front 15-output relay half | not ported (unchanged coverage row) |
| rotation, reverse faces, 384 states | tested (same rig, unchanged assertions) |

### Re-cut verdict

**None.** The manifest already named `7ec3f5b` at `0.2.6`, so the slice ran on
the current pin; only the version moved (`0.2.5` and `0.2.6` are on open PR
#2708).

### TDD (red first, hosted)

- **RED:** hosted run **49990999443** (head `9ff9235`, the `0.2.6` sources plus
  the two new tests) failed the unit job with `EXIT:101`: `error[E0433]: cannot
  find type BridgeTarget in this scope`, `error[E0425]: cannot find function
  bridge_answer in this scope`, the same for `BridgeAnswer` and
  `bridge_aligned`. Mirror:
  `ports/_shared/evidence/github-actions-probes/redstonepen/run-49990999443/`.
- **An intermediate run proved the in-game assertion can fail:** hosted run
  **49994937813** had the ladder green (67 passed, clippy `EXIT:0`) but the e2e
  bridge rig red: `FAIL: expected lamp at 26,64,20 lit=false, got
  'minecraft:redstone_lamp[lit=true]'` + `EXIT:1`. Root cause: a lamp two hops
  behind a conductor gets no final update when the track's power drops (the
  engine latches the lamp; the bridge notifies only its own neighbours), so the
  rig was reordered to assert lamps only when fresh-dark or turning on, with
  the bridge/track `power=` states carrying the negative. It also exposed a
  pre-existing race in the drops phase (`item replace` lands on the next
  tick); the harness now waits before reading the held item.
- **GREEN:** hosted run **50004039330** (head `8cf9677`), the exact bytes in
  this tree.

### Hosted evidence (Tier G primary, GH backend)

Runs on `AdLf0208/redstone_pen@test/github-actions-redstonepen`, workflow
`test-pipeline`. The route at dispatch: `ROUTE_BACKEND=github`,
`ROUTE_KIND=full`,
`ROUTE_RATIONALE=github primary (pipeline order: 1 GitHub Actions, 2
Cloudflare Builds, 3 CircleCI; GH core 88%)`, printed as
`ROUTE_DECISION backend=github kind=full`. The RED dispatch's branch lookup was
throttled (HTTP 403, an observation delay), so the push-triggered twin ran on
GitHub, as did the GREEN run; **no CircleCI pipeline was tried in this slice**.

| Check | Result (run 50004039330) |
|---|---|
| fmt | `EXIT:0` |
| unit | **67 passed**, 0 failed, `EXIT:0` (65 baseline + 2 bridge-gate) |
| clippy `-D warnings` | `EXIT:0` |
| package build (in-workflow) | `Built ./target/horizon-mod/redstonepen.hmod`, `EXIT:0` |
| native build | `native-7ec3f5b-7b89b82428c2 built and selected for its instance.`, `EXIT:0` |
| e2e | `PASS` + `EXIT:0`; the bridge rig reads `power=0` into air and a lamp, `power=13` into a wire and a pointing-back track, `power=0` into a non-pointing one, and `13`/`13` on the two-bridge series; every earlier family (signal decay, relays, corner/T/cross, pen, support, the 2304-track/72-relay/384-bridge state sweeps, the crafting table, tags and drops) stays green |
| inverted SELFTEST leg | `SELFTEST_BRIDGE_GATE: expecting the unwired bridge to pass 13 (selftest, must fail)` -> `FAIL: expected state at 24,64,20 to contain power=13, got 'redstonepen:bridge_relay[facing=east,power=0,rotation=3]'` -> `EXIT:1` |

Visual: screenshots read-open 1 frame(s), sha256 894ee339c9496a3bc12647da9149bf435bec0ea9d366af997e0148e5b6fa5203, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full); single backend: no other backend tried

The frame (`recipe-pen.png`, 1280x720, mirrored from the `e2e-shots-50004039330`
artifact) is the open crafting table with the pen recipe in the grid and the
pen in the result slot; it agrees with the parsed
`pen -> {"count": 1, "item": "redstonepen:pen", "slot": 200}`. Verdict text in
`ports/_shared/evidence/redstonepen/visual-0.2.7.txt`; PNG deleted after the
verdict, hash kept in the mirror's `shots-manifest.txt`.

### Delivered package (0.2.7)

`redstonepen.hmod` **88,841 B**, sha256
`df675250b8e68d512546b1257c62dbe6b7a79f122947f6eba7771d0e7644c93e`, version
inside `0.2.7`, pin `7ec3f5b…`/`e59da90…`, 95 entries; built twice with the
PATH `cargo horizon-mod build`, `cmp`-identical; `check` exit 0
(`redstonepen 0.2.7 (native-mod, format native-1/7ec3f5b…/e59da90…, for 26.3)`);
`fits --build 7ec3f5b…` exit 0 (`Redstone Pen: / 7ec3f5b  made for`).

### Coverage

| jar family | Status |
|---|---|
| bridge relay: wire-connected gating (wire / connected track only) | tested (bridge rig, run 50004039330) |
| bridge relay: bridge-to-bridge recursion (aligned chains share input-2) | tested (series rig 13/13) |
| bridge relay: front 15-output relay half | not ported (unchanged row) |
| every earlier family (pen, shapes, relays, support, states, recipes, loot, tags) | tested (same run, unchanged phases) |

### Changelog (0.2.7)

The bridging relay now emits only into a wire or a track that points back at
it, and reads through an aligned bridge to the power behind it, so a chain of
bridges carries the same input minus two instead of decaying at every hop.
A bridge whose output face is open stores no pass. Rotation, reverse faces and
the 384 declared states are unchanged.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Family: **the bridge relay's front 15-output relay half**, from the 0.2.4
coverage table's *"bridge relay: front 15-output relay half | not ported (this
slice carries the pass only)"* (still open after 0.2.7). Why it fits `logic`:
it is the same bridge block and the same `block_signal` hook, one more answer
(the `POWERED ? 15 : 0` half of upstream's `getSignal`, `CircuitComponents.java:
688`), and the port already has the `powered`-style state machinery in the four
relay variants. The gate must first re-derive which face upstream's relay half
answers (`getOutputFacing` vs `FACING`, `:377-381`, `:683-698`) and whether the
pin's `block_signal` can distinguish it from the pass face. In-game assertion:
a bridge with a source on its mounting side lights a lamp at 15 on the relay
half's face while the pass face keeps its `input - 2`, read with `ctl block`
`power=` and the lamps; a `SELFTEST_BRIDGE_FRONT=1` run inverts the 15
expectation so it exits 1. An alternative family of equal value is the pen
economy (upstream's durability-256 pen and dust accounting), from `Gaps and
deviations` 5.

## Slice 11 (0.2.8): the bridge relay's front 15-output relay half

**Class / tier:** `content` / `logic` (ledger). Approach from the pin's
`docs/modpacks.md`: carry-over for the content (one declared property on the existing
bridge block); one agent change for the behaviour (upstream's relay half of `getSignal`,
latched in the state and re-solved every level tick). No client or server half. Licence
unchanged (MIT, rank 0; local-only until publishing is approved).

Pin: `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110.

### Gate (quoted)

- Scoped goal: the notes tail at gate, quoted verbatim in the section above
  (`## Next slice`): the bridge relay's front 15-output relay half, from the 0.2.4
  coverage table's *"bridge relay: front 15-output relay half | not ported (this slice
  carries the pass only)"* (still open after 0.2.7). It is **not pin-gated**: the block's
  `block_signal` hook and the `BlockChanged`/`NeighborChanged`/`LevelTickPost` queue are
  already carried and stamped at the pin.
- `python3 var/autopilot/licence-gate.py redstonepen` ->
  `redstonepen: MIT  status=ported -> dispatchable`, exit 0.
- `python3 var/autopilot/dispatch-gate.py redstonepen` ->
  `redstonepen: licence -> MIT: ok` /
  `redstonepen: registry -> OURS on main (status=ported): publish an Update, never an Add`,
  exit 0.
- `python3 ports/tools/precheck-mod.py redstonepen` -> exit 3, the expected continuation
  verdict (`already ported - not a new dispatch`; `port directory exists:
  ports/redstonepen (continue it, do not scaffold anew)`).
- Merge state at the gate: `gh pr view 2708 --repo horizon-rust/horizon-mods` ->
  `{"headRefName":"submit/redstonepen-0.2.5","mergedAt":null,"number":2708,"state":"OPEN","title":"Update redstonepen 0.2.7"}`;
  `gh pr list --state open --search redstonepen` -> only 2708; the `main` entry's newest
  merged record is `0.2.4` (PR #2600, merged 2026-12-16T16:23:22Z). So `0.2.5`-`0.2.7`
  ride #2708 and **`0.2.8` is unused**.
- Manifest before the slice: pin `7ec3f5b46c…`, version `0.2.7`, delivered
  `redstonepen.hmod` 88,841 B sha256 `df675250…c93e`.
- The on-disk brief `var/migration/brief-slice-redstonepen-topup.md` scopes the retired
  0.2.5 support rule (it still passes `check-skills.py --brief`, EXIT:0, but its Goal is
  not this slice); the dispatch and the notes tail scope the bridge front half, and the
  re-derivation below is what was executed.

### Upstream re-read at the gate (`BridgeRelayBlock`, `CircuitComponents.java`)

Re-derived from the clone at `f8a37d50969131d22a7f51a7ae0a54d34690e945`:

- `getOutputFacing` = `getFrontFacing` = `facing_mapping_[FACING*4 + ROTATION&3]`
  (`:377-381`); `make_facing_mappings` (`:72-108`) for `FACING=EAST` is
  `[UP, SOUTH, DOWN, NORTH]`, exactly this port's `bridge_sides(East)`. So upstream's
  **front is the port's rotation side**, which the port calls its input side.
- `getSignal` (`:686-698`): `if (redstone_side == getOutputFacing(state).getOpposite())
  return POWERED ? 15 : 0;`. The hook's `face` is the side touching the reader, and
  `redstone_side` is vanilla's `direction` (`face.opposite()`), so the relay half answers
  **on `getOutputFacing`** - the port's input side, the same side the port's pass reads.
  (The flag's `direction == FACING` note: a repeater-style test becomes
  `face == facing.opposite()`.)
- `isPowered` is `RelayBlock`'s, inherited (`:458-465`): every side except the front and
  the side opposite the mount; in port terms every side except `input` and
  `output.opposite()`.
- `update` (`:705-733`): POWERED is set immediately and the output neighbour notified;
  the fall goes through `scheduleTick(pos, this, 2)` and the inherited `tick()` rechecks
  the input at the deadline.

### What changed

- `src/runtime.rs`: `bridge_signal(power, powered, output, input, travel)` answers the
  relay half `POWERED ? 15 : 0` on the input side beside the pass on the output face;
  `bridge_powered_sides(output, input)` (the four sides of the inherited `isPowered`) and
  `bridge_delayed_off(powered_now, powered_state)` (the 2-tick fall decision). Three
  tests written and run RED first, one old bridge-signal test rewritten for the new
  truth.
- `src/support.rs`: `Decoded::Bridge`/`BridgeNow` carry `powered`; `block_signal`
  answers both halves; `neighbour_signal` reads a bridge through both; placement writes
  `powered=false`; `solve_bridges` computes POWERED from the four sides (on immediately,
  off through a `Pending` write that rechecks at delivery), and writes `power` and
  `powered` together; `PendingTarget::{Relay,Bridge}` + `PendingWrite::BridgeOff` extend
  the scheduled-tick map; `with_bridge_powered`; the probe prints `powered=`.
- Content: `data/redstonepen/horizon/block/bridge_relay.json` declares `powered`
  (boolean, default false). The blockstate selectors are unchanged (the partial keys
  already bind every state), so the file set is unchanged: **768 declared states, 384
  variants, every state matching exactly one variant**.
- Harness `tools/e2e.sh`: the front phase (a source on the mounting side latches POWERED
  and lights the lamp on the rotation side at 15; removing it reads `powered=false` and
  darkens the lamp; then a source on the rotation side keeps the pass at 13),
  `SELFTEST_BRIDGE_FRONT=1` (`SELFTEST=1` is now its alias; `SELFTEST_BRIDGE_GATE` keeps
  its own name), the **768**-state bridge sweep, header and PASS line.
- Version `0.2.8` (`horizon-mod.toml`, `Cargo.toml`); `README.md`, `RECEIPT.md` and
  `CONTENT.md` describe these bytes.

### Per-part verdicts

| Part | Verdict |
|---|---|
| the relay half answers `POWERED ? 15 : 0` on the rotation side | tested (unit truth table; e2e lamp at 32,64,19 lit while `powered=true`) |
| the pass face keeps its stored pass, powered or not | tested (e2e `power=13` after the front phase) |
| POWERED is read from every side but the front and the side opposite the mount | tested (unit sides; the e2e mount-side source latches it) |
| the 2-tick delayed fall, rechecked at delivery | tested (unit decision; e2e `powered=false` after the source is removed) |
| 768 declared states, every one bound | tested (in-game sweep + offline binding) |

### Re-cut verdict

**None.** The manifest already named `7ec3f5b` at 0.2.7, so the slice ran on the current
pin; only the version moved (`0.2.5`-`0.2.7` ride open PR #2708).

### TDD (red first, hosted)

- **RED:** run **50023246446** (head `5e8d599`, the 0.2.7 sources plus the new tests):
  fmt `EXIT:0`, unit `EXIT:101` with 11 x
  `error[E0061]: this function takes 3 arguments but 5 arguments were supplied`,
  `error[E0425]: cannot find function bridge_powered_sides in this scope` and 3 x the
  same for `bridge_delayed_off`. Mirror:
  `ports/_shared/evidence/github-actions-probes/redstonepen/run-50023246446/`.
- Earlier red runs kept for the record (superseded): **50018790249** (red at fmt on the
  unformatted new tests), **50025563297** (ladder red in the support test module's
  `Pending` calls; the e2e front lamp was placed south of the bridge instead of north),
  **50037666812** (e2e failed the pass assertion: the wire was placed after the source and
  the bridge never re-solved), **50044895893** (the diagnostic run: `wire placed:
  minecraft:air` - an unsupported wire pops on its first update; the rig now stands it on
  a stone).
- **GREEN:** run **50066868639** (head `9a04aba`), the exact bytes in this tree.

### Hosted evidence (Tier G primary; the accepted run on a Sengi runner)

Dispatch routed to Sengi (`ROUTE_DECISION backend=sengi kind=full runner_label=sengi-basic-4-ubuntu-2404`; a
managed GitHub Actions runner, so the workflow is the same GitHub one). The first Sengi
run **50056339436** failed the e2e on a chunk-readback flake in the relay sweep
(`FAIL: expected state at 144,70,42 to contain facing=down, got 'minecraft:air'` - the
known "stand beside the row" issue), so the same backend was retried with
`--backend sengi` and the retry passed. The first full green was on GitHub-hosted
infrastructure, run **50048930252** (head `4ef6559`), which predates the workflow's
`hmod-package` upload step.

| Check | Result (run 50066868639) |
|---|---|
| fmt | `EXIT:0` |
| unit | **70 passed**, 0 failed, `EXIT:0` (67 baseline + 3 front) |
| clippy `-D warnings` | `EXIT:0`, 0 warnings |
| package build (in-workflow, twice) | `Built ./target/horizon-mod/redstonepen.hmod`, `EXIT:0`; `BUILD1_SHA256 = BUILD2_SHA256`, `BUILD_CMP=identical` |
| package check / fits | `CHECK_EXIT=0`, `FITS_EXIT=0` |
| native build | `EXIT:0`, exported and `ldd` clean |
| e2e | `PASS` + `EXIT:0`; the front phase reads `powered=true` + the lit front lamp, then `powered=false` + dark, then `power=13`; every earlier family (signal decay, relays, corner/T/cross, pen, support, bridge pass/gating/series, the 2304-track/72-relay/768-bridge state sweeps, the crafting table, tags and drops) stays green |
| inverted SELFTEST leg | `SELFTEST_BRIDGE_FRONT: expecting the lit front lamp to be dark (selftest, must fail) (selftest: must fail)` -> `FAIL: expected lamp at 32,64,19 lit=false, got 'minecraft:redstone_lamp[lit=true]'` -> `EXIT:1` |

Visual: screenshots read-open 2 frame(s), sha256 c27f14a40eb1dee8bf486836a2638586730b6d70b188e707a2843dd87aabc513, c04d5ec55515f7be7261abe5bfb8fecd9028aa6525f5ed3be3ea7f2563b258fa, verdict recorded, PNGs deleted

CI: backend=sengi (ROUTE_DECISION backend=sengi kind=full override=--backend); single backend: no other backend tried as a fallback

The frames (`recipe-pen.png`, 1280x720, from `e2e-shots-50048930252` and
`e2e-shots-50066868639`) are the open crafting table with the pen recipe in the grid and
the pen in the result slot; they agree with the parsed
`pen -> {"count": 1, "item": "redstonepen:pen", "slot": 200}`. Verdict text kept at
`ports/_shared/evidence/redstonepen/visual-0.2.8.txt`; PNGs deleted, hashes kept in the
shots manifests.

### Binding (offline cross-check; no hosted model-states export)

`python3 tools/check_binding.py --offline` -> `PASS: every state binds`: track 2304
states/50 variants/0 unbound, relay 12/12/0, inverted 12/12/0, pulse 24/24/0, bistable
24/24/0, **bridge 768/384/0** (every state matching exactly one variant), no missing
models.

### Delivered package (0.2.8)

`redstonepen.hmod` **90,996 B**, sha256
`04c48edac5bced4e48b5b35da08b13113e05afe24fe627d4c02b5fa5890c4808`, 95 entries,
version inside `0.2.8`, pin `7ec3f5b…`/`e59da90…`; built **twice** by the hosted workflow
and deployed by `gh-slice.sh mirror` from the `hmod-package-50066868639` artifact
(`BUILD1_SHA256 = BUILD2_SHA256 = PACKAGE_SHA256`, `BUILD_CMP=identical`,
`CHECK_EXIT=0`, `FITS_EXIT=0` in `package-manifest.txt`).

### Coverage

| jar family | Status |
|---|---|
| bridge relay: front 15-output relay half | tested (front phase, run 50066868639) |
| bridge relay: 2-tick delayed fall | tested (e2e off after removal; unit decision) |
| bridge relay: wire-connected gating / bridge-to-bridge recursion | tested (0.2.7, unchanged phases) |
| every earlier family (pen, shapes, relays, support, states, recipes, loot, tags) | tested (same run, unchanged phases) |

### Deviations recorded

- The port's face reduction puts the relay half on the same side the pass reads
  (upstream: relay half on the front, pass on left/right). A **wire** on that side can
  carry the relay half's 15 back into the pass, so a bridge with a wire on its rotation
  side can hold itself powered; the harness uses a lamp there. Recorded, not a defect of
  the port's model.
- The port's rotation cycle is right-handed around the output axis; upstream's
  `facing_mapping_` is model-oriented and mirrored for some mount faces (e.g. `FACING=NORTH`).
  This is the 0.2.4 model's own choice, unchanged here.
- `isPowered` is read as "the neighbour emits toward the bridge"; upstream passes
  `side` itself to `getSignal`, whose direction convention is the reader's.

### Changelog (0.2.8)

The bridge's front relay half is ported: while POWERED it answers 15 on its rotation side
(upstream's `getOutputFacing`), with upstream's two-tick delayed fall rechecked at
delivery, and the bridge's pass states now carry a `powered` property (768 states). The
pass, its gating and recursion, and every earlier family are unchanged.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Family: **the pen's wear (durability)**, from `Gaps and deviations` 5 (*"the pen does not
consume redstone or wear (upstream's durability-256 pen and inventory quill accounting are
not carried)"* - the dust half was carried in the 0.2.1 review fixes, the wear half is
open). Why it fits `logic`: it is the pen's own item component plus its existing click
path, no new hook. Gate first: whether the pin lets a port write an item stack's damage
component (`ItemStack` component read/write in `mod_api`), and whether the content can
declare `max_damage` on `redstonepen:pen`; if not, it is `blocked(no-item-damage-write)`
and the next candidate is the comparator read for neighbouring blocks (`Gaps and
deviations` 9). In-game assertion: draw tracks until the pen's damage reaches its maximum
and assert with `ctl inventory` that the pen is gone (or refused), while a fresh pen still
draws; a `SELFTEST_PEN_WEAR=1` run inverts one expectation so it exits 1.

## Slice 12 (0.2.9): the pen's wear (durability 256, one point per draw, breaks at the maximum)

**Class / tier:** `content` / `logic` (ledger). Approach from the pin's
`docs/modpacks.md`: carry-over for the content (one component patch on the existing pen
item); one agent change for the item behaviour (the wear in the existing click path). No
client or server half. Licence unchanged (MIT, rank 0; local-only until publishing is
approved).

Pin: `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110.

### Gate (quoted)

- Scoped goal: the notes tail at gate, quoted verbatim in the section above
  (`## Next slice`): the pen's wear, from `Gaps and deviations` 5.
- `python3 var/autopilot/licence-gate.py redstonepen` ->
  `redstonepen: MIT  status=ported -> dispatchable`, exit 0.
- `python3 var/autopilot/dispatch-gate.py redstonepen` ->
  `redstonepen: licence -> MIT: ok` /
  `redstonepen: registry -> OURS on main (status=ported): publish an Update, never an Add`,
  exit 0.
- `python3 ports/tools/precheck-mod.py redstonepen` -> exit 3, the expected continuation
  verdict (`already ported - not a new dispatch`; `port directory exists:
  ports/redstonepen (continue it, do not scaffold anew)`).
- Merge state at the gate: `gh pr view 2708 --repo horizon-rust/horizon-mods` ->
  `{"headRefName":"submit/redstonepen-0.2.5","mergedAt":null,"number":2708,"state":"OPEN","title":"Update redstonepen 0.2.8"}`;
  the `main` entry's newest merged record is `0.2.4` (`sha256 = 62436a4b…2894`). So
  `0.2.5`-`0.2.8` ride #2708 and **`0.2.9` is unused**.
- Manifest before the slice: pin `7ec3f5b46c…`, version `0.2.8`, delivered
  `redstonepen.hmod` 90,996 B sha256 `04c48eda…4808`.

### Pin-surface gate (re-derived at the gate: the wear is reachable, not blocked)

- the held stack's damage is readable and writable: `ItemStack::damage`,
  `damage_component` and `set_damage` (`horizon-mod-vocab/src/item/item_stack.rs:253-274`);
- the live hand is writable in place: `ItemPlace::PlayerHand`
  (`src/block/item_place.rs:33-39`) and `ItemPlace::edit` (`:598`, "updates only the
  changed components of the live stack in place"), `ItemPlace::extract` (`:554`) to
  empty it;
- the item's maximum: `Host::max_damage(ItemKey)` (`src/host/items.rs:17`);
- the content can declare it: an item declaration's `components` patch
  (`src/content/content_declarations.rs:304`) with the file format and the
  `"minecraft:max_damage": 900` example in `docs/modding/src/how-to/content-mods.md:511-524`.
Nothing is `blocked(<symbol>)`; the comparator read (gap 9) was not needed.

### Upstream re-read at the gate (`RedstonePenItem.java`, clone `f8a37d5096…`)

- `popRedstone(stack, amount, player, hand)` (`:276-301`): in non-creative, a pen with
  `getMaxDamage() > 0` spends `amount` from its damage; at `dmg >= max` it sets the hand
  to `ItemStack.EMPTY`; a pen without a maximum extracts redstone from the inventory.
- `hasEnoughRedstone` (`:304-315`): `stack.getDamageValue() < (stack.getMaxDamage()-amount)`.
- the bar and the tooltip read the same damage (`:78`, `:56-57`).

### What changed

- `src/runtime.rs`: `PenWear` (`None` / `Worn(u32)` / `Broken`) and
  `pen_wear(damage, max_damage)` - one drawn segment spends `DRAW_COST`, the segment that
  reaches the maximum breaks the pen; no maximum is `None` (the dust path). One test,
  written and run RED first.
- `src/support.rs`: `pen_wear_now` (the stack's damage and `Host::max_damage`),
  `can_draw`/`debit_draw` take the held stack and spend its durability through
  `ItemPlace::PlayerHand` + `edit` (or `extract` at the break) in a transaction, with the
  inventory-dust path kept for a pen without a maximum; `dust_pays` is that fallback.
- Content: `data/redstonepen/horizon/item/pen.json` declares
  `"minecraft:max_damage": 256` and `"minecraft:damage": 0` (without the damage default
  the stack is not damageable and reads `max_damage` 0).
- Harness `tools/e2e.sh`: the wear phase in survival (no redstone in the inventory, four
  supports, the 256 readback, damage 1 after one draw, a 254 pen spending to 255 and
  breaking on the next draw while the draw lands, a fresh pen drawing again),
  `SELFTEST_PEN_WEAR=1` (`SELFTEST=1` is now its alias), header and PASS line.
- Version `0.2.9` (`horizon-mod.toml`, `Cargo.toml`); `README.md`, `RECEIPT.md` and
  `CONTENT.md` describe these bytes.

### Per-part verdicts

| Part | Verdict |
|---|---|
| the pen is damageable at 256 and reads back from `ctl inventory` | tested (e2e `max_damage 256`, `durability_left 255` after a draw) |
| one drawn segment spends one point, with no redstone in the inventory | tested (e2e damage 0 -> 1) |
| a pen at 254 spends the next point to 255 | tested (e2e) |
| the draw that reaches the maximum breaks the pen, and the draw lands | tested (e2e `the pen broke at its maximum: null` + `state 4,65,26: track`) |
| a fresh pen draws again | tested (e2e damage 1) |
| inversion of the wear assertion | tested (`SELFTEST_PEN_WEAR=1` -> `EXIT:1`) |
| upstream's dust return when a wire is broken (`pushRedstone`) | not ported |

### Upstream defects fixed

`hasEnoughRedstone` (`RedstonePenItem.java:304-315`) tests
`damage < max - amount`, so with one point of durability left it refuses every click
forever, while `popRedstone` itself (`:284-287`) is written to empty the hand at
`dmg >= max`. The port spends the last point and breaks the pen
(`pen_wear(255, 256) == PenWear::Broken`, the test's comment), which is the behaviour the
mod means; a user notices that a pen is used up instead of becoming a dead item.
Worth an upstream report: yes, but none was filed (the orchestrator asks first).

### Re-cut verdict

**None.** The manifest already named `7ec3f5b` at 0.2.8, so the slice ran on the current
pin; only the version moved (`0.2.5`-`0.2.8` ride open PR #2708).

### TDD (red first, hosted)

- **RED:** hosted run **50088260951** (head `9108d3e`, the 0.2.8 sources plus the new
  test) failed the unit job with `EXIT:101`: 5 x
  `error[E0425]: cannot find function pen_wear in this scope` and 5 x
  `error[E0433]: cannot find type PenWear in this scope`. Mirror:
  `ports/_shared/evidence/github-actions-probes/redstonepen/run-50088260951/`.
- Intermediate runs, each a measured harness or product gap (kept for the record):
  **50151538332** (fmt `EXIT:0`, 71 unit tests `EXIT:0`, clippy `EXIT:101`
  `clippy::unit_arg` at the wear transaction; e2e `FAIL: the pen's max_damage is 0,
  expected 256` - the item lacked the damage default), **50154365442** (e2e
  `FAIL` at `look-at-block 40 64 30` - the rig stood inside the island), **50159809668**
  (silent exit at the first survival `look-at-block`, whose error was redirected),
  **50164970896** (the diagnostic run: `FAIL: cannot look at 0,64,26 up`),
  **50171604576** (`FAIL: expected state at 40,65,30 to contain axis=z, got
  'minecraft:air'` - a stale assertion coordinate in the harness).
- **GREEN:** hosted run **50195169944** (head
  `a7386a67f05886305e9b700168ac282c01443881`, the README included in the package),
  after run **50191983842** (head `6940e2322fd40416f69f5dcbe7d7888f1f12149b`) had gone
  green without it. The README is packed, so the first green package differed from the
  port tree by `README.md` (`verify-sdk-package.py` said so); the README was pushed to
  the hosted test branch and the workflow re-run, as the host-side-rebuild ban requires.
  The exact bytes now in this tree are run 50195169944's.

### Hosted evidence (Tier G primary, GH backend)

Run **50195169944** on `AdLf0208/redstone_pen@test/github-actions-redstonepen`:
`ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04`. An earlier dispatch
to Sengi (**50101934539**) stayed queued four hours with no job started and was cancelled;
the slice then ran on GitHub-hosted runners, no other backend running it.

| Check | Result (run 50195169944) |
|---|---|
| fmt | `EXIT:0` |
| unit | **71 passed**, 0 failed, `EXIT:0` (70 baseline + 1 wear) |
| clippy `-D warnings` | `EXIT:0`, 0 warnings |
| package build (in-workflow, twice) | `BUILD1_SHA256 = BUILD2_SHA256`, `BUILD_CMP=identical`, `EXIT:0` |
| package check / fits | `CHECK_EXIT=0`, `FITS_EXIT=0` |
| native build | `native-7ec3f5b-c9661a1ff851 built and selected for its instance.`, `EXIT:0` |
| e2e | `PASS` + `EXIT:0`; the wear phase reads `pen after one draw: {"damage":1,"durability_left":255,"max_damage":256,…}`, then 254 -> 255, `the pen broke at its maximum: null` (the breaking click's `inventory_change` is `{"redstonepen:pen":-1}`) and `a fresh pen draws again`; every earlier family stays green |
| inverted SELFTEST leg | `SELFTEST_PEN_WEAR: expecting the drawn pen to stay undamaged (selftest, must fail)` -> `FAIL: expected the pen damage 0, got 1` -> `EXIT:1` |

Visual: screenshots read-open 1 frame(s), sha256 a4113a6b077db9d73a07ca6dd0e648fa38975b0a3a3b46fc9aa1559d107b5bcf, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04); single backend: no other backend ran (a sengi dispatch, run 50101934539, queued 4h with no job started and was cancelled)

The frame (`recipe-pen.png`, 1280x720, from the `e2e-shots-50195169944` artifact) is the
open crafting table with the redstone block and feather in the grid and the pen in the
result slot; it agrees with the parsed
`pen -> {"count": 1, "item": "redstonepen:pen", "slot": 200}`. PNG deleted after the
verdict, hash kept in `shots-50195169944/shots-manifest.txt`. The wear assertions are
state readbacks (`ctl inventory` damage), not pixels.

### Delivered package (0.2.9)

`redstonepen.hmod` **93,525 B**, sha256
`d1c620eff1ae28a643656c7ae87e0df7479c25a08360f896e443623ca119de47`, version inside
`0.2.9`, pin `7ec3f5b…`/`e59da90…`; built twice by the hosted workflow and deployed by
`gh-slice.sh mirror` from the `hmod-package-50195169944` artifact
(`BUILD1_SHA256 = BUILD2_SHA256 = PACKAGE_SHA256`, `BUILD_CMP=identical`,
`CHECK_EXIT=0`, `FITS_EXIT=0` in `package-manifest.txt`).

### Coverage

| jar family | Status |
|---|---|
| pen wear: 256 durability, one per drawn segment, breaks at the maximum | tested (wear phase, run 50195169944) |
| pen redstone return on breaking a wire (`pushRedstone`) | not ported (unchanged gap) |
| quill item accounting | not ported (unchanged gap) |
| every earlier family (pen, shapes, relays incl. bridge, support, states, recipes, loot, tags) | tested (same run, unchanged phases) |

### Changelog (0.2.9)

The pen now carries its durability: `max_damage` 256 on the pen item, one point spent per
drawn segment in survival, and the pen breaks (leaves the hand) when a draw reaches its
maximum - that draw still lands. A pen without a maximum keeps the old inventory-dust
charge, and creative still pays nothing. The last durability point is spendable; upstream's
pre-check refused it forever. Every earlier family is unchanged.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Family: **the comparator read for the neighbouring blocks**, from `Gaps and deviations` 9
(*"Another mod's `block_signal` is invisible to the solve … Comparator output is not
special-cased."*). Why it fits `logic`: a comparator beside a track or relay is a
vanilla block reading this port's analog output - a `block_analog_output`-style hook if the
pin stamps one, else `block_signal` plus the comparator's own rule; no new content. Gate
first: whether the pin stamps an analog-output hook (`HookId::BlockAnalogOutput` or the
`analog_output`/`getAnalogOutputSignal` surface in
`ports/_shared/sdk/7ec3f5b/crates/horizon-mod-vocab/src/hooks/`), and whether
`horizon-ctl` can read a comparator's output state. In-game assertion: a comparator facing
a powered track reads the track's power as its output (compare a 15 track, a 7 track and
a dark one, with a vanilla redstone block as the differential), while a comparator facing
air reads 0; a `SELFTEST_COMPARATOR=1` run inverts one expectation so it exits 1. If the
hook is absent, record `blocked(no-analog-output-hook)` and re-check at the next pin.

## Slice 13 (0.2.10): the comparator read for the neighbouring blocks

**Class / tier:** `content` / `logic` (ledger). Approach from the pin's
`docs/modpacks.md`: carry-over for the content (none changed); one agent change for the
behaviour (the track answers the pin's analog-output hooks from its state). No client or
server half. Licence unchanged (MIT, rank 0; local-only until publishing is approved).

Pin: `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110.

### Gate (quoted)

- Scoped goal: the notes tail at gate, quoted verbatim in the section above
  (`## Next slice`), from `Gaps and deviations` 9 (*"Another mod's `block_signal` is
  invisible to the solve … Comparator output is not special-cased."*): the comparator
  read for the neighbouring blocks.
- `python3 var/autopilot/licence-gate.py redstonepen` ->
  `redstonepen: MIT  status=ported -> dispatchable`, exit 0.
- `python3 var/autopilot/dispatch-gate.py redstonepen` ->
  `redstonepen: licence -> MIT: ok` /
  `redstonepen: registry -> OURS on main (status=ported): publish an Update, never an Add`,
  exit 0.
- `python3 ports/tools/precheck-mod.py redstonepen` -> exit 3, the expected continuation
  verdict (`already ported - not a new dispatch`; `port directory exists:
  ports/redstonepen (continue it, do not scaffold anew)`).
- Merge state at the gate: `gh pr list --state open --search redstonepen` ->
  `2814  Update redstonepen 0.2.9  AdLf0208:submit/redstonepen-0.2.9  OPEN`; the `main`
  entry's newest merged record is `0.2.8`. So `0.2.9` rides #2814 and **`0.2.10` is unused**.
- Manifest before the slice: pin `7ec3f5b46c…`, version `0.2.9`, delivered
  `redstonepen.hmod` 93,525 B sha256 `d1c620ef…de47`.

### Pin surface and upstream re-read at the gate

- The pin stamps the analog-output surface: `HookId::HasAnalogOutput` /
  `HookId::AnalogOutput` as `BlockPart::has_analog_output` / `analog_output`
  (`ports/_shared/sdk/7ec3f5b/crates/horizon-mod-vocab/generated/mod_api_generated.rs:9571-9594`;
  events `HasAnalogOutputEvent { state, output }` and
  `AnalogOutputEvent { dimension, pos, state, face, output }`).
- Horizon's comparator input (`crates/horizon-world/src/level/redstone.rs:264-294`): when
  the block in front has analog output, its answer **replaces** the `getSignal` result;
  otherwise the input is max(signal, wire power), and a conductor in front passes the read
  to the block behind it.
- The `horizon-ctl` readout: `ctl block` shows the comparator's `powered` state; the
  numeric output is read on the redstone wire in front of it (there is no comparator
  command). The harness uses both.
- Upstream (clone `f8a37d50969131d22a7f51a7ae0a54d34690e945`): `RedstoneTrack.java` has
  **no** analog-output override (0 hits), so it keeps `BlockBehaviour`'s default `false`;
  `CircuitComponents.java:234-238` answers `hasAnalogOutputSignal` **false** and
  `getAnalogOutputSignal` **0** explicitly for the relay family. The track is the family
  the brief scopes; the relays keep upstream's explicit answer (their output face is
  still readable through `block_signal`, e2e rig G).

### What changed

- `src/runtime.rs`: `AnalogSource` (`Track { power }` / `Directional { signal }`) and
  `analog_output` (the track's power, the directional answer clamped to the hook's
  0..=15 contract), with two tests written and run RED first (they are the red commit of
  the earlier dispatch of this slice, kept as the TDD record).
- `src/support.rs`: `SignalPart::has_analog_output` (true for a track state, false for
  the relays) and `SignalPart::analog_output` (the track's net power on any face; a
  relay or bridge answers its directional signal), both through the cached `Decoded`
  state parse.
- Harness `tools/e2e.sh`: the comparator phase (rigs A-G: a 15 track, a 7 track, a dark
  track, air, a vanilla redstone block differential, the track's non-arm side, the relay's
  output face) and `SELFTEST_COMPARATOR=1` (`SELFTEST=1` is its alias; the older
  inversions keep their own names).
- Version `0.2.10` (`horizon-mod.toml`, `Cargo.toml`); `README.md`, `CONTENT.md` and
  `RECEIPT.md` describe these bytes.

### Per-part verdicts

| Part | Verdict |
|---|---|
| a comparator reads a 15 / 7 / 0 track as its input | tested (rigs A/B/C: wire power 15/7/0, `powered` true/true/false) |
| a track is read on a face with no arm | tested (rig F: wire 15 where `block_signal` is 0) |
| air reads 0, a vanilla redstone block 15 (differential) | tested (rigs D/E) |
| the relay's output face stays readable | tested (rig G: `powered=true`, wire 15 through `block_signal`) |
| the 0..=15 clamp of the analog contract | unit-only (the hook contract; the state bounds power to 0..15 already) |
| a relay's own analog output | not ported (upstream declares `false`/`0`; unchanged) |

### Re-cut verdict

**None.** The manifest already named `7ec3f5b` at `0.2.9`, so the slice ran on the current
pin; only the version moved (`0.2.9` rides open PR #2814).

### TDD (red first, hosted)

- **RED:** hosted run **50200003253** (head `b5c65ca`, the `0.2.9` sources plus the two new
  tests): fmt `EXIT:0`, unit `EXIT:101` with 7 x
  `error[E0425]: cannot find function `analog_output` in this scope` and 7 x
  `error[E0433]: cannot find type `AnalogSource` in this scope`; the e2e job skipped (the
  `needs: ladder` gate). Mirror:
  `ports/_shared/evidence/github-actions-probes/redstonepen/run-50200003253/`.
- **GREEN:** hosted run **50283413572** (head `3c335a0`), the exact bytes in this tree.

### Hosted evidence (Tier G primary; Groundbox runner)

Run **50283413572** on `AdLf0208/redstone_pen@test/github-actions-redstonepen`:
`ROUTE_DECISION backend=groundbox kind=full runner_label=groundbox-2vcpu-ubuntu-2404`
(a managed GitHub Actions runner, so the workflow is the same GitHub one;
`ROUTE_RATIONALE=groundbox fourth (pipeline order: 1 GitHub Actions, 2 Cloudflare Builds, 3
Sengi, 4 Groundbox, 5 CircleCI; active 40 >= limit 20; Cloudflare ineligible (platform
boundary: cannot run cargo ladder/Minecraft e2e); Sengi third at capacity (active 25/8);
Groundbox fourth at capacity (active 11/4); both ready at/over capacity -> groundbox lower
utilization ratio 11/4)`).

| Check | Result (run 50283413572) |
|---|---|
| fmt | `EXIT:0` |
| unit | **73 passed**, 0 failed, `EXIT:0` (71 baseline + 2 analog) |
| clippy `-D warnings` | `EXIT:0`, 0 warnings |
| package build (in-workflow, twice) | `BUILD1_SHA256 = BUILD2_SHA256`, `BUILD_CMP=identical`, `EXIT:0` |
| package check / fits | `CHECK_EXIT=0`, `FITS_EXIT=0` |
| native build | `EXIT:0` |
| e2e | `PASS` + `EXIT:0`; the comparator rigs read 15, 7, 0, air 0, redstone block 15, non-arm side 15, relay 15; every earlier family (signal decay, relays, corner/T/cross, pen, support, bridge pass/gating/front/series, the state sweeps, the crafting table, tags, drops, pen wear) stays green |
| inverted SELFTEST leg | `SELFTEST_COMPARATOR: expecting the 15 track's comparator output to be dark (selftest, must fail)` -> `FAIL: expected wire at 5,64,33 power=0, got 'minecraft:redstone_wire[east=side,north=none,power=15,south=none,west=side]'` -> `EXIT:1` |

Visual: screenshots read-open 2 frame(s), sha256 af6ba75a26256aea8c99fcb94e745b9650c62a858bd5527a884e2a2752b061f8, 57c889998becf0b31339193bd4db22a2ca56292cc61123d4e8f5a6b69e0ce5ba, verdict recorded, PNGs deleted

CI: backend=groundbox (ROUTE_DECISION backend=groundbox kind=full runner_label=groundbox-2vcpu-ubuntu-2404); single backend: no other backend tried (the prepare push started a GitHub-hosted twin, cancelled before dispatch)

The frames (from the `e2e-shots-50283413572` artifact) are the comparator rig on the The End
platform (a comparator beside a powered track with wire and the pen held) and the open
crafting table at the pen recipe (redstone block + feather in the grid, the result taken);
they agree with the parsed `powered=true`/`power=15`/`power=7` reads and
`pen -> {"count": 1, "item": "redstonepen:pen", "slot": 200}`. Verdict text at
`ports/_shared/evidence/redstonepen/visual-0.2.10.txt`; PNGs deleted, hashes kept in
`shots-50283413572/shots-manifest.txt`.

### Binding (offline cross-check; no hosted model-states export)

`python3 tools/check_binding.py --offline` -> `PASS: every state binds`: track 2304
states/50 variants/0 unbound, relay 12/12/0, inverted 12/12/0, pulse 24/24/0, bistable
24/24/0, bridge 768/384/0, no missing models. No content file changed in this slice.

### Delivered package (0.2.10)

`redstonepen.hmod` **94,986 B**, sha256
`571e371e6af13ef0c4d6e720deb194a847f65f8b78f212392343b9d8c8c0656e`, version inside
`0.2.10`, pin `7ec3f5b…`/`e59da90…`; built **twice** by the hosted workflow and deployed by
`gh-slice.sh mirror` from the `hmod-package-50283413572` artifact
(`BUILD1_SHA256 = BUILD2_SHA256 = PACKAGE_SHA256`, `BUILD_CMP=identical`,
`CHECK_EXIT=0`, `FITS_EXIT=0` in `package-manifest.txt`).

### Coverage

| jar family | Status |
|---|---|
| comparator read of a track: 15 / 7 / 0, any face | tested (comparator phase, run 50283413572) |
| comparator read of the relays | upstream declares none (`false`/`0`); the output face is tested through `block_signal` |
| every earlier family (pen, shapes, relays incl. bridge, support, states, recipes, loot, tags, wear) | tested (same run, unchanged phases) |

### Changelog (0.2.10)

A comparator beside a track now reads its net power on any face through the pin's
`has_analog_output`/`analog_output` hooks, the way a comparator reads a redstone wire's
power - including faces where the track has no arm and cells behind a conductor. The
relays keep upstream's explicit no-analog-output answer and stay readable on their own
signal face. No content file changed; every earlier family is unchanged.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

## Slice 14 (0.2.11): the comparator feed into the track/relay solve

**Class / tier:** `content` / `logic` (ledger). Approach from the pin's
`docs/modpacks.md`: carry-over for the content (none changed); one agent change for the
behaviour (the neighbour read's direction in the existing solve). No client or server half.
Licence unchanged (MIT, rank 0; local-only until publishing is approved).

Pin: `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110.

### Gate (quoted)

- Scoped goal: the brief's Goal (`var/migration/brief-slice-redstonepen-topup.md`,
  rewritten 2026-12-18): feed the neighbouring comparator's requested signal into the
  solve so a track beside a comparator settles to the comparator's output. The notes
  tail at gate had no `## Next slice` section (slice 13 ended the file), so the brief's
  own Goal is the scope.
- `python3 var/autopilot/licence-gate.py redstonepen` ->
  `redstonepen: MIT  status=ported -> dispatchable`, exit 0.
- `python3 var/autopilot/dispatch-gate.py redstonepen` ->
  `redstonepen: licence -> MIT: ok` /
  `redstonepen: registry -> OURS on main (status=ported): publish an Update, never an Add`,
  exit 0.
- Merge state at the gate: `gh pr view 2814 --repo horizon-rust/horizon-mods` ->
  `{"headRefName":"submit/redstonepen-0.2.9","mergedAt":null,"number":2814,"state":"OPEN","title":"Update redstonepen 0.2.10"}`;
  the `main` entry's newest merged record is `0.2.8`. So `0.2.9`/`0.2.10` ride #2814 and
  **`0.2.11` is unused**.
- Manifest before the slice: pin `7ec3f5b46c…`, version `0.2.10`, delivered
  `redstonepen.hmod` 94,986 B sha256 `571e371e…656e`.
- Jar inventory re-derived from
  `ports/_shared/licence-cache/redstonepen-1.21-neoforge-1.11.42.jar` (375 entries): the
  comparator-relevant code is `wile/redstonepen/blocks/RedstoneTrack.class` and the
  `CircuitComponents*.class` family; there is no comparator-specific data file.

### The defect (proved from the pin and upstream, then in game)

`support.rs`'s `neighbour_signal` asked the level for a neighbour's answer with
`away.opposite()` - the direction from the neighbour *toward* the track. The pin's
`SignalGetter.getSignal(pos, direction)` takes the opposite: `direction` points from
the reader to the block it reads (`horizon-world/src/level/redstone.rs`'s
`has_neighbor_signal` calls `signal(pos.relative(direction), direction)`; its comparator
answers `if b.facing(state) == direction && powered { comparator_output }`, where a
directional block's `facing` is its input side). Upstream agrees: `RedstoneTrack` calls
`ext_state.getSignal(world, ext_pos, ext_side.getOpposite())` with `ext_side` the
neighbour's side facing the track (`RedstoneTrack.java:1013-1034`, `:1087-1091`). So a
comparator pointing **at** a track answered 0, and one pointing away answered on the
wrong side. Symmetric sources (redstone block, wire, lamp) hid it; slice 13's comparator
rig tested the other direction (the comparator reading the track).

The same convention split is why the port's own model is correct with the opposite:
`block_signal`'s `face` is the answering block's side that touches the reader
(`hooks/block_signal.rs`), and the port's `travel` is indexed from the source.

### What changed

- `src/runtime.rs`: `ReadSide` (`TowardSource` / `TowardReader`) and
  `read_direction(arm, side)` name the two ends of an arm, with one test written and run
  RED first (the delivered 0.2.10 package's defect is the confusion the test pins).
- `src/support.rs`: `neighbour_signal` reads this port's own blocks with
  `ReadSide::TowardReader` (unchanged behaviour) and the level with
  `ReadSide::TowardSource` (the fix). It serves the track supply, the relay inputs, the
  bridge input and powered sides, and the pen's wired-arm test.
- Harness `tools/e2e.sh`: rigs H/I/K (a comparator feeding a track 15, a 9-power track
  behind a comparator feeding 9, a comparator feeding a relay that drops when the source
  is removed) and `SELFTEST_COMPARATOR_INTO=1` (`SELFTEST=1` is now its alias;
  `SELFTEST_COMPARATOR` keeps its own name).
- Version `0.2.11` (`horizon-mod.toml`, `Cargo.toml`); `README.md`, `RECEIPT.md` and
  `CONTENT.md` describe these bytes.

### Per-part verdicts

| Part | Verdict |
|---|---|
| a comparator pointing at a track drives it to 15 | tested (rig H: `track 4,64,45: power=15`, hosted) |
| the analog value passes, not just "some signal" (9) | tested (rig I: `track 11,64,47: power=9`, hosted) |
| a comparator feeding a relay's input powers it, and the source's removal drops it | tested (rig K: `powered=true`/lamp lit, then `powered=false`/lamp dark, hosted) |
| the port's own model read (travel from the source) | unchanged (every earlier track/relay/bridge phase stayed green) |
| a comparator pointing away feeds nothing | code-only (the pin's `facing == direction` rule; no separate rig) |

### Re-cut verdict

None. The manifest already named `7ec3f5b` at 0.2.10, so the slice ran on the current
pin; only the version moved (`0.2.9`/`0.2.10` ride open PR #2814).

### TDD (red first, hosted)

- **RED (unit):** hosted run **50302365083** (head `a9b98be`, the 0.2.10 sources plus
  the new test, no helper yet): fmt `EXIT:0`, unit `EXIT:101` with
  **4 x `error[E0425]: cannot find function read_direction in this scope`** and
  **4 x `error[E0433]: cannot find type ReadSide in this scope`**; the e2e job skipped
  (the `needs: ladder` gate). Mirror:
  `ports/_shared/evidence/github-actions-probes/redstonepen/run-50302365083/`.
  (The first dispatch, run 50301722350, was fmt-red on the new test's array literal and
  is superseded by this run.)
- **In-game RED:** hosted run **50303485259** (head `43a478d2`, the helper implemented
  and the harness rigs added, the glue still reading the wrong direction): the ladder
  was green (**74 unit tests**, clippy `EXIT:0`, package build `EXIT:0`) and the e2e
  failed `FAIL: expected track at 4,64,45 power=15, got
  'redstonepen:track[axis=x,bend=none,power=0]'` + `EXIT:1`, after
  `state 3,64,45: minecraft:comparator[facing=west,mode=compare,powered=true]` - the
  comparator was powered and pointing at the track, and the track read 0. Its package
  (95,432 B `54fa7148…`) was an intermediate and is not delivered.
- **GREEN:** hosted run **50307248207** (head `cc9a21e2`), the exact bytes in this tree.

### Hosted evidence (Tier G primary, GH backend)

Run **50307248207** on `AdLf0208/redstone_pen@test/github-actions-redstonepen`:
`ROUTE_DECISION backend=github kind=full run=50307248207 runner_label=ubuntu-24.04`
(`ROUTE_RATIONALE=forced override --backend github (route said groundbox)`). A first
dispatch (50295563695) was routed to Sengi, sat queued 26 minutes behind 32 active jobs
with 8 runners, and was cancelled before any job started; the same bytes were then
dispatched on GitHub-hosted.

| Check | Result (run 50307248207) |
|---|---|
| fmt | `EXIT:0` |
| unit | **74 passed**, 0 failed, `EXIT:0` (73 baseline + 1 read-direction) |
| clippy `-D warnings` | `EXIT:0`, 0 warnings |
| package build (in-workflow, twice) | `BUILD1_SHA256 = BUILD2_SHA256`, `BUILD_CMP=identical`, `EXIT:0` |
| package check / fits | `CHECK_EXIT=0`, `FITS_EXIT=0` |
| native build | `EXIT:0` |
| e2e | `PASS` + `EXIT:0`; rig H reads the comparator `powered=true` and the track `power=15`, rig I `power=9` behind and in front, rig K the relay `powered=true` + lamp lit then `powered=false` + lamp dark after the source is removed; every earlier family stayed green |
| inverted SELFTEST leg | `SELFTEST_COMPARATOR_INTO: expecting the comparator-fed track to be dark (selftest, must fail)` -> `FAIL: expected track at 4,64,45 power=0, got 'redstonepen:track[axis=x,bend=none,power=15]'` -> `EXIT:1` |

Visual: screenshots read-open 2 frame(s), sha256 e7f5fb842abef312783d8a2a93edc6230bdeb1c7befb003f2458a93e38ad076a, f89f19b8049ef92e91676f76a14008a640318aa727230004a3a99125b3e5f94a, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full run=50307248207 runner_label=ubuntu-24.04); single backend: no other backend ran (a Sengi dispatch queued 26 min with no job started and was cancelled, run 50295563695)

The frames (from the `e2e-shots-50307248207` artifact) are the comparator rig on The End
platform (a comparator beside a powered track, wire beside it, the pen held, the earlier
bridge probe in chat) and the open crafting table at the pen recipe (redstone block +
feather in the grid, the pen taken from the result slot); they agree with the parsed
`powered=true` / `power=15` / `power=9` reads and
`pen -> {"count": 1, "item": "redstonepen:pen", "slot": 200}`. Verdict text at
`ports/_shared/evidence/redstonepen/visual-0.2.11.txt`; PNGs deleted, hashes kept in
`shots-50307248207/shots-manifest.txt`.

### Binding (offline cross-check; no hosted model-states export)

`python3 tools/check_binding.py --offline` -> `PASS: every state binds`: track 2304
states/50 variants/0 unbound, relay 12/12/0, inverted 12/12/0, pulse 24/24/0, bistable
24/24/0, bridge 768/384/0, no missing models. No content file changed in this slice.

### Delivered package (0.2.11)

`redstonepen.hmod` **95,873 B**, sha256
`c87a57a69b05c33026b587f1d6d07fafa4b837c6d6b9e47e9f78915be4478f08`, version inside
`0.2.11`, pin `7ec3f5b…`/`e59da90…`; built **twice** by the hosted workflow and deployed
by `gh-slice.sh mirror` from the `hmod-package-50307248207` artifact
(`BUILD1_SHA256 = BUILD2_SHA256 = PACKAGE_SHA256`, `BUILD_CMP=identical`,
`CHECK_EXIT=0`, `FITS_EXIT=0` in `package-manifest.txt`).

### Coverage

| jar family | Status |
|---|---|
| comparator feeding a track/relay (the solve's neighbour read) | tested (rigs H/I/K, run 50307248207) |
| comparator reading a track (the analog-output hooks) | tested (0.2.10 phase, unchanged) |
| every earlier family (pen, shapes, relays incl. bridge, support, states, recipes, loot, tags, wear) | tested (same run, unchanged phases) |

### Changelog (0.2.11)

A track, relay or bridge beside a comparator now settles to the comparator's output: the
neighbour read asks the level in the direction vanilla names (from the reader to the block
it reads), so a comparator pointing at the block feeds it and one pointing away does not.
A comparator behind a track still reads the track's own power (0.2.10, unchanged). Every
earlier family is unchanged.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

## Slice 15 (evidence-only at 0.2.11): the comparator's side input and subtract mode

**Class / tier:** `content` / `logic` (ledger). Approach from the pin's
`docs/modpacks.md`: carry-over for the content (none changed); no agent change to the
product - this slice proves one remaining comparator interaction in game and adds only
harness coverage. No client or server half. Licence unchanged (MIT, rank 0; local-only
until publishing is approved).

Pin: `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110.

### Gate (quoted)

- Scoped goal: the port's own next-slice proposal from the 0.2.11 report
  (`var/migration/slice-redstonepen-topup.md`): the comparator's side input and subtract
  mode with a track on the side. The brief
  `var/migration/brief-slice-redstonepen-topup.md` names the comparator family; the notes
  tail it quotes (the comparator read) was already delivered at 0.2.10 and its feed
  direction fixed at 0.2.11, so this slice tops up the one remaining comparator
  interaction instead of redoing verified work.
- `python3 var/autopilot/licence-gate.py redstonepen` ->
  `redstonepen: MIT  status=ported -> dispatchable`, exit 0.
- `python3 var/autopilot/dispatch-gate.py redstonepen` ->
  `redstonepen: licence -> MIT: ok` /
  `redstonepen: registry -> OURS on main (status=ported): publish an Update, never an Add`,
  exit 0.
- Merge state at the gate: `gh pr view 2814` ->
  `{"headRefName":"submit/redstonepen-0.2.9","mergedAt":null,"number":2814,"state":"OPEN","title":"Update redstonepen 0.2.11"}`;
  the `main` entry's newest merged record is `0.2.8`. `0.2.11` rides #2814.
- Manifest before the slice: pin `7ec3f5b46c…`, version `0.2.11`, delivered
  `redstonepen.hmod` 95,873 B sha256 `c87a57a6…8f08`.

### Pin surface and upstream re-read at the gate

- `control_input_signal` (`crates/horizon-world/src/level/redstone.rs:33-53`) asks a
  signal source's **direct** (strong) signal for the comparator's two sides; the port's
  `block_signal` answers the direct query with the same arm rule as the weak one
  (`src/support.rs`, "Both answer the direct (strong) query too, like upstream's").
- This pin's comparator `facing` is the **input** side (`diode_input_signal` reads
  `pos + facing`), so the harness puts the back track on the facing side and reads the
  numeric output on the redstone wire opposite (a comparator state carries `powered`
  only).
- Upstream (`stfwi/redstonepen` `f8a37d5…`): the track's `getDirectSignal` = `getSignal`
  (the notes' hook map), and the relay family declares no analog answer
  (`CircuitComponents.java:234-238`).

### What changed

- Harness `tools/e2e.sh` only: rigs L/M/N (back 15 + side 4 -> compare 15 / subtract 11;
  back 12 + side 10 -> compare 12 / subtract 2; back 9 + side 10 -> compare 0),
  `SELFTEST_COMPARATOR_SIDE`, and `SELFTEST=1` as its alias; the header and the PASS line.
  No `src/`, content, manifest or version change.
- The test branch README: `gh-slice.sh prepare` cuts the branch from the author `main`
  and does not carry `README.md` (the 0.2.9 lesson), so a first run built a package with
  main's stale README (95,536 B `5ccbcae2…`). The port README was pushed to
  `test/github-actions-redstonepen` and the workflow re-run; the package is byte-identical
  to the recorded 0.2.11 one again (95,873 B `c87a57a6…`).

### Per-part verdicts

| Part | Verdict |
|---|---|
| a 4-power track on the side: compare passes 15, subtract gives 11 | tested (rig L: `wire 3,64,54` 15 then 11) |
| a 10-power side against 12: compare 12, subtract 2 | tested (rig M: `wire 3,64,58` 12 then 2) |
| a 10-power side against 9 silences compare (0) | tested (rig N: comparator `powered=false`, wire 0) |
| the side read is the direct (strong) query | tested (the rig reads through `control_input_signal` -> `direct_signal`) |
| inversion of the subtract assertion | tested (`SELFTEST_COMPARATOR_SIDE=1` -> `EXIT:1`) |
| a side track with no arm toward the comparator | not a separate rig (the corner's north arm is the only path; the arm rule is the 0.2.10 model) |

### Re-cut verdict

**None.** The package is the recorded 0.2.11 bytes (`c87a57a6…`); the version stays
`0.2.11` because nothing product changed (the evidence-only ruling, 2026-11-21).

### TDD (red first, hosted)

- No unit test was added: no product code changed, so there is nothing to run red first.
  The new rigs' first execution was the hosted run itself; `SELFTEST_COMPARATOR_SIDE=1`
  is the fail-capable inversion.

### Hosted evidence (Tier G primary, GH backend)

Run **50437305728** on `AdLf0208/redstone_pen@test/github-actions-redstonepen`
(head `5bf1973a…` after the README sync; the push triggered the workflow).
The slice was routed GitHub primary: `gh-slice.sh route` ->
`ROUTE_BACKEND=github`,
`ROUTE_RATIONALE=github primary (pipeline order: 1 GitHub Actions, 2 Cloudflare Builds, 3 Sengi, 4 Groundbox, 5 CircleCI; GH active 15/20, GH core 97%)`;
the dispatch of the first run printed
`ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04`.

| Check | Result (run 50437305728) |
|---|---|
| fmt | `EXIT:0` |
| unit | **74 passed**, 0 failed, `EXIT:0` (unchanged: no product code) |
| clippy `-D warnings` | `EXIT:0`, 0 warnings |
| package build (in-workflow, twice) | `BUILD_CMP=identical`, `EXIT:0` |
| package check / fits | `CHECK_EXIT=0`, `FITS_EXIT=0` |
| native build | `EXIT:0` |
| e2e | `PASS` + `EXIT:0`; the side-input phase reads compare 15 / subtract 11, compare 12 / subtract 2, compare 0; every earlier family stays green |
| inverted SELFTEST leg | `SELFTEST_COMPARATOR_SIDE: expecting the subtract output to be 10 (selftest, must fail)` -> `FAIL: expected wire at 3,64,54 power=10, got 'minecraft:redstone_wire[east=none,north=none,power=11,south=none,west=none]'` -> `EXIT:1` |

Visual: screenshots read-open 2 frame(s), sha256 ae7e91191b8403e30a1657629fdae3522853e3c40107b03c63e36b27c44de634, 7f5cf468909cc943204419b5a67c1353ea8ebc0999f26b427fac16509a554038, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04); single backend: no other backend tried

The frames (`comparator.png`, the redstone rig with the probe readout; `recipe-pen.png`,
the crafting table at the pen recipe) agree with the parsed signal readbacks and
`pen -> {"count": 1, "item": "redstonepen:pen", "slot": 200}`. Verdict text at
`ports/_shared/evidence/redstonepen/visual-0.2.11-side-input.txt`; PNGs deleted, hashes kept
in `shots-50437305728/shots-manifest.txt`.

### Delivered package

`redstonepen.hmod` **95,873 B**, sha256
`c87a57a69b05c33026b587f1d6d07fafa4b837c6d6b9e47e9f78915be4478f08` - unchanged from the
recorded 0.2.11 package; deployed by `gh-slice.sh mirror` from the
`hmod-package-50437305728` artifact (`CHECK_EXIT=0`, `FITS_EXIT=0`).

### Coverage

| jar family | Status |
|---|---|
| comparator side input / subtract mode on a track | tested (rigs L/M/N, run 50437305728) |
| comparator reading a track; comparator feeding a track/relay | tested (0.2.10/0.2.11 phases, unchanged in this run) |
| every earlier family (pen, shapes, relays incl. bridge, support, states, recipes, loot, tags, wear) | tested (same run, unchanged phases) |

### Changelog

None - no product bytes changed. The package is the same 0.2.11 archive; this slice adds
in-game proof of the comparator's side input and subtract mode (the direct-signal query on
a track) and nothing else.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, verification-before-completion; BeautifulRust/rust-best-practices (no Rust change)

## Next slice

Family: **the pen's dust return when a track is erased** (`pushRedstone`), from `Gaps and
deviations` 5 (*"What is still not carried is upstream's dust return when a wire is
broken (`pushRedstone`)"*). Why it fits `logic`: it is the pen's existing erase click plus
its existing draw charge (`runtime::DRAW_COST`, the inventory dust path), no new hook.
In-game assertion: in survival with a known dust count, draw a track with the pen (count
drops by one), sneak-erase it and assert with `ctl inventory` that the dust count is back,
while erasing a track the player did not draw (setblock) returns nothing; a
`SELFTEST_PEN_RETURN=1` run inverts one expectation so it exits 1.

## Slice 16 (0.2.12): the pen's dust return when a track is erased (`pushRedstone`)

**Class / tier:** `content` / `logic` (ledger). Approach from the pin's
`docs/modpacks.md`: carry-over for the content (none changed); one agent change for
the item behaviour (the return in the existing click path). No client or server half.
Licence unchanged (MIT, rank 0; local-only until publishing is approved).

Pin: `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110.

### Gate (quoted)

- Scoped goal: the brief's Goal (`var/migration/brief-slice-redstonepen-topup.md`,
  rewritten 2026-12-18) and the notes tail at gate: the pen's dust return when a track
  is erased, from `Gaps and deviations` 5 (the 0.2.9 coverage row said
  `pen redstone return on breaking a wire (pushRedstone) | not ported`).
- `python3 var/autopilot/licence-gate.py redstonepen` ->
  `redstonepen: MIT  status=ported -> dispatchable`, exit 0.
- `python3 var/autopilot/dispatch-gate.py redstonepen` ->
  `redstonepen: licence -> MIT: ok` /
  `redstonepen: registry -> OURS on main (status=ported): publish an Update, never an Add`,
  exit 0.
- Merge state at the gate: `gh pr list --repo horizon-rust/horizon-mods --state open
  --search redstonepen` -> `2814  Update redstonepen 0.2.11  AdLf0208:submit/redstonepen-0.2.9
  OPEN`; the `main` entry's newest record is `0.2.8`. So `0.2.9`-`0.2.11` ride #2814 and
  **`0.2.12` is unused**.
- Manifest before the slice: pin `7ec3f5b46c…`, version `0.2.11`, delivered
  `redstonepen.hmod` 95,873 B sha256 `c87a57a6…8f08`.

### Upstream re-read at the gate (`RedstonePenItem.java`, `RedstoneTrack.java`; clone `f8a37d5…`)

- `TrackBlockEntity.modifySegments` (`RedstoneTrack.java:826-932`) returns the material delta:
  a removed wire segment is `material_use -= 1` (`:863`), a left-over bulk connector `-= 1`
  (`:868`), and when the last wire goes the rest of the cell's dust is returned too
  (`material_use -= getRedstoneDustCount()`, `:871-873`). An add is `+= 1` per set bit
  (`:876-884`).
- `TrackBlock.modifySegments` (`:551-587`) hands a negative delta to
  `RedstonePenItem.pushRedstone(stack, -redstone_use, player)` (`:569-570`); a positive one
  to `popRedstone` (`:581`).
- `pushRedstone` (`RedstonePenItem.java:249-274`): creative returns nothing; a damageable pen
  has its damage (which *is* its stored redstone) reduced by the amount; if the amount
  exceeds the damage, the damage goes to 0 and the remainder is given as redstone dust; a
  pen without a maximum inserts dust into the inventory.
- `attack` (`:227-245`): a left click on a vanilla wire pushes 1 and removes it; on a track
  it runs the same `modifySegments` remove path.

### What changed

- `src/runtime.rs`: `material_value(shape)` (the shape's cheapest build cost in the port's
  per-click economy: `arms - 1`), `returned_material(before, action)` (Erase returns the
  cell's value, Narrow the arm it drops, every other gesture 0), `MaterialReturn`
  (`None`/`Repair`/`RepairAndDust`/`Dust`) and `pen_return(damage, max_damage, amount)`
  (upstream's repair-first rule). Two tests written and run RED first.
- `src/support.rs`: `credit_return` (creative returns nothing; the pen's damage is repaired
  first, the surplus becomes dust) and `give_redstone` (fill existing dust stacks, then the
  first empty main-inventory slot); `set_hand_damage` is shared by the wear and the return;
  the pen click credits the return after a successful `Narrow` or `Erase` write.
- Harness `tools/e2e.sh`: the return phase in survival (erase the drawn track -> damage
  1 -> 0; erase a setblock track with an unspent pen -> damage stays 0 and one dust
  arrives), `SELFTEST_PEN_RETURN=1` (`SELFTEST=1` is now its alias;
  `SELFTEST_COMPARATOR_SIDE` keeps its own name), header and PASS line.
- Version `0.2.12` (`horizon-mod.toml`, `Cargo.toml`); `README.md`, `RECEIPT.md` and
  `CONTENT.md` describe these bytes.

### The reduction this slice makes (recorded, not a defect)

Upstream returns one dust per removed wire bit and the whole cell's bits when it empties.
The port's charge is already a reduction - one per click that adds material, not per bit
(a straight track is one click where upstream's two bits cost two) - so the return mirrors
that charge: a shape is worth its cheapest build cost (`arms - 1`: straight/corner 1, T 2,
cross 3), Erase returns it and Narrow returns the dropped arm. Building and erasing any
shape therefore breaks even and no click sequence can mint dust. A full main inventory
keeps the surplus unreturned: the server host has no drop helper (recorded limit).

### The brief's in-game assertion, adapted to the delivered artefact

The brief (and the notes tail it quotes) described the check as "in survival with a known
dust count, draw a track (count drops by one) ... while erasing a track the player did not
draw (setblock) returns nothing". The delivered pen is damageable since 0.2.9: a draw
spends the pen's **damage**, not inventory dust, so the count that moves is
`ctl inventory`'s `held.damage` (1 after a draw, back to 0 after the erase). And upstream
returns material for *any* erased cell, whoever drew it: with an unspent pen the return has
nothing to repair, so the surplus is given as dust (0 -> 1 in the run), which is what the
harness asserts instead of "nothing".

### Per-part verdicts

| Part | Verdict |
|---|---|
| a removal returns material; drawing/rewiring/growing returns none | tested (unit table; e2e draw then erase) |
| erasing a drawn track repairs the pen's damage (1 -> 0) | tested (e2e, run 50467473311) |
| erasing a setblock track at an unspent pen keeps damage 0 and gives one dust | tested (e2e `0 -> 1`) |
| creative returns nothing | code path (the same early return as the draw charge); not a separate rig |
| a full inventory keeps the surplus | not tested (the recorded limit above) |
| inversion of the return assertion | tested (`SELFTEST_PEN_RETURN=1` -> `EXIT:1`) |

### Re-cut verdict

**None.** The manifest already named `7ec3f5b` at 0.2.11, so the slice ran on the current
pin; only the version moved (`0.2.9`-`0.2.11` ride open PR #2814).

### TDD (red first, hosted)

- **RED:** hosted run **50466598944** (head `cf9a9a79`, the 0.2.11 sources plus the two new
  tests): fmt `EXIT:0`, unit `EXIT:101` with `error[E0425]: cannot find function
  'material_value'/'returned_material'/'pen_return' in this scope` (and the same for
  `MaterialReturn`); the e2e job skipped by the `needs: ladder` gate. A first push
  (run **50465788236**, head `5085476`) was fmt-red on the new test's array literal and is
  superseded. Mirror:
  `ports/_shared/evidence/github-actions-probes/redstonepen/run-50466598944/`.
- **GREEN:** hosted run **50467473311** (head `6f586bf`), the exact bytes in this tree
  (the port README was synced to the branch before the run, the 0.2.9 lesson).

### Hosted evidence (Tier G primary, GH backend)

Run **50467473311** on `AdLf0208/redstone_pen@test/github-actions-redstonepen`:
`ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04` was printed by the
dispatch attempt, whose admission was refused on the queue backlog
(`ROUTE_ADMISSION backend=github allowed=no reason=queue-backlog (running 14/20 queued
27 >= 20)`); the push-triggered run then executed the same bytes on GitHub-hosted
runners.

| Check | Result (run 50467473311) |
|---|---|
| fmt | `EXIT:0` |
| unit | **76 passed**, 0 failed, `EXIT:0` (74 baseline + 2 return) |
| clippy `-D warnings` | `EXIT:0`, 0 warnings |
| package build (in-workflow, twice) | `BUILD1_SHA256 = BUILD2_SHA256`, `BUILD_CMP=identical`, `EXIT:0` |
| package check / fits | `CHECK_EXIT=0`, `FITS_EXIT=0` (`7ec3f5b  made for`) |
| native build | `native-7ec3f5b-a816272aaabb built and selected for its instance.`, `EXIT:0` |
| e2e | `PASS` + `EXIT:0`; `pen after the erase: {"count":1,"durability_left":256,...}` and `the setblock track returned dust: 0 -> 1, pen damage 0`; every earlier family stays green |
| inverted SELFTEST leg | `SELFTEST_PEN_RETURN: expecting the erase to leave the pen damaged (selftest, must fail)` -> `FAIL: expected the pen damage 1 after the erase, got 0` -> `EXIT:1` |

Visual: screenshots read-open 2 frame(s), sha256 8646ea44cddd9c49f5aced3aad0101504adbc9459c677aed9d20cb1578bb5bce, dae5de85ff4829b9c12bf836fec5c93cd26b2db6af77242b5b4cd173816934d1, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; the dispatch was admission-refused on the queue backlog, so the push-triggered run 50467473311 executed it); single backend: no other backend tried

The frames (from `e2e-shots-50467473311`) are the comparator rig on The End platform
with its probe chat (a redstone block reads 15, a powered wire 13) and the open crafting
table at the pen recipe (result taken); they agree with the parsed comparator readbacks
and `pen -> {"count": 1, "item": "redstonepen:pen", "slot": 200}`. Verdict text at
`ports/_shared/evidence/redstonepen/visual-0.2.12.txt`; PNGs deleted, hashes kept in
`shots-50467473311/shots-manifest.txt`.

### Binding (offline cross-check; no hosted model-states export)

`python3 tools/check_binding.py --offline` -> `PASS: every state binds`: track 2304
states/50 variants/0 unbound, relay 12/12/0, inverted 12/12/0, pulse 24/24/0, bistable
24/24/0, bridge 768/384/0, no missing models. No content file changed in this slice.

### Delivered package (0.2.12)

`redstonepen.hmod` **98,309 B**, sha256
`3bf71d2c2c6a650a1e684a16277d3129077143f065676a7e6a4ee9b4531abda2`, 95 entries, version
inside `0.2.12`, pin `7ec3f5b…`/`e59da90…`; built **twice** by the hosted workflow and
deployed by `gh-slice.sh mirror` from the `hmod-package-50467473311` artifact
(`BUILD1_SHA256 = BUILD2_SHA256 = PACKAGE_SHA256`, `BUILD_CMP=identical`,
`CHECK_EXIT=0`, `FITS_EXIT=0` in `package-manifest.txt`).

### Coverage

| jar family | Status |
|---|---|
| pen dust return on removal (`pushRedstone`: repair the pen, surplus as dust) | tested (return phase, run 50467473311) |
| pen wear (256, one per draw, breaks at the maximum) | tested (0.2.9 phase, unchanged) |
| pen left-click remove of a track/wire (`attack`) | not ported (no pen attack path in this slice; `Hooks::left_click_block` is stamped - see `Next slice`) |
| separate quill-item accounting | not ported (the quill item is out of scope) |
| every earlier family (pen, shapes, relays incl. bridge, support, states, recipes, loot, tags, comparator) | tested (same run, unchanged phases) |

### Changelog (0.2.12)

Erasing a track now hands its material back: the pen's damage is repaired first and only
the surplus becomes redstone dust, as upstream's `pushRedstone` does. A drawn track's
erase returns exactly what it cost, a T or cross returns its cheapest build cost, and a
track nobody drew still returns its surplus - no click sequence can mint dust. Creative
returns nothing, and a pen without a maximum takes the dust directly. Every earlier
family is unchanged.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Family: **the pen's left-click remove** (upstream's `RedstonePenItem.attack`,
`RedstonePenItem.java:227-245`: on a track it runs the same `modifySegments` remove path -
which this slice's return now pays - and on a vanilla redstone wire it pushes one dust and
removes the block), from the coverage table's *"pen left-click remove ... not ported"*.
Why it fits `logic`: the pin stamps `Hooks::left_click_block` (`LeftClickBlockEvent { pos,
face, state, cancelled }`, generated `mod_api_generated.rs:2536-2549`), and the port
already decodes a track's state and has the erase write and its return; no new content.
Gate first: whether the hook can cancel vanilla's block breaking for the pen's held stack
(upstream's `canAttackBlock`/`onBlockStartBreak` semantics) and how `ctl` drives a left
click. In-game assertion: in survival with a pen, left-click a placed track and assert
with `ctl block` that the cell is air and with `ctl inventory` that the pen's damage
dropped by the cell's value, while left-clicking a stone leaves it intact and a
`SELFTEST_PEN_ATTACK=1` run inverts the track expectation so it exits 1.

## Slice 17 (0.2.13): the pen's left-click remove (`attack`)

**Class / tier:** `content` / `logic` (ledger). Approach from the pin's
`docs/modpacks.md`: carry-over for the content (none changed); one agent change for the item
behaviour (a new hook adapter over the existing erase write and its return). No client or
server half. Licence unchanged (MIT, rank 0; local-only until publishing is approved).

Pin: `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110.

### Gate (quoted)

- Scoped goal: the brief's Goal (`var/migration/brief-slice-redstonepen-topup.md`, rewritten
  2026-12-18) and the notes tail at gate: the pen's left-click remove, from the 0.2.12
  coverage row `pen left-click remove of a track/wire (attack) | not ported`.
- `python3 var/autopilot/licence-gate.py redstonepen` ->
  `redstonepen: MIT  status=ported -> dispatchable`, exit 0.
- `python3 var/autopilot/dispatch-gate.py redstonepen` ->
  `redstonepen: licence -> MIT: ok` /
  `redstonepen: registry -> OURS on main (status=ported): publish an Update, never an Add`,
  exit 0.
- Merge state at the gate: `gh pr list --repo horizon-rust/horizon-mods --state open
  --search redstonepen` -> `2814  Update redstonepen 0.2.12  AdLf0208:submit/redstonepen-0.2.9
  OPEN`; the `main` entry's newest record is `0.2.8`. So `0.2.9`-`0.2.12` ride #2814 and
  **`0.2.13` is unused**.
- Manifest before the slice: pin `7ec3f5b46c…`, version `0.2.12`, delivered
  `redstonepen.hmod` 98,309 B sha256 `3bf71d2c…1abda2`.
- Ownership: `/api/session` listed no other live session naming this port.

### The gate question: can the hook cancel, and how does `ctl` click?

- `Hooks::left_click_block` is stamped at this pin with `contract = "cancel"`,
  `out = "canceled"` (`ports/_shared/sdk/7ec3f5b/crates/horizon-mod-vocab/src/hooks/left_click_block.rs:13-19`):
  it runs "where `ServerPlayerGameMode.handleBlockBreakAction` takes a dig's start, after its
  reach, spawn protection and world border checks, before `Block.attack` … or a creative
  break", and setting `canceled` means "the block isn't attacked, dug or broken on the
  server". `LeftClickBlockEvent { pos, face, state, cancelled }`
  (`…/generated/mod_api_generated.rs:12175-12183`).
- `ctl` drives one click with `look-at-block X Y Z FACE` then a `mouse left down` /
  `mouse left up` script (`horizon-ctl-commands.md:57-58`, `:78`); `ports/chisel`'s `mine()`
  is the precedent that a press+release in one frame is exactly one dig (a one-tick hold
  already restarts it).
- Upstream (`RedstonePenItem.java:93-105`, `:227-245`): `canAttackBlock` answers `false` for
  every block while the pen is held (guessing the hand: used, main, off) and runs `attack`;
  `attack` removes a track through `modifySegments(…, no_add=true, no_remove=false)` (the
  material delta the 0.2.12 return pays), removes a vanilla wire after `pushRedstone(1)`, and
  does nothing else.

### What changed

- `src/runtime.rs`: `PenAttack` (`Allow` / `Track { action, refund }` / `Wire` / `Refuse`),
  `ClickedBlock` (`Track(Shape)` / `Wire` / `Other`) and `pen_attack(held, pen, clicked, face)`:
  no pen -> `Allow`; a track -> the erase gesture (`erase_action`) plus `returned_material`;
  a wire -> `Wire`; anything else -> `Refuse`. One test written and run RED first.
- `src/support.rs`: `left_click` (the hook body): the acting player, the pen in the main or
  off hand (upstream's guess order), the clicked state decoded to `ClickedBlock`, then the
  erase or wire write and `credit_return` (the 0.2.12 return) after it; `Flow::Cancel`
  whenever the pen is held, so the vanilla dig never starts. A `may_build` guard keeps an
  adventure player from writing (upstream's `handleBlockBreakAction` returned before
  `canAttackBlock` there).
- `src/lib.rs`: `left_click_block` on the `impl Hooks`, delegating to `support::left_click`.
- Harness `tools/e2e.sh`: `pen_dig` (one press+release), the attack phase (track -> air with
  damage 1 -> 0; wire -> air with damage 1 -> 0; creative stone -> stays stone),
  `SELFTEST_PEN_ATTACK=1` (`SELFTEST=1` is now its alias), header and PASS line.
- Version `0.2.13` (`horizon-mod.toml`, `Cargo.toml`); `README.md` and `CONTENT.md` describe
  these bytes.

### Per-part verdicts

| Part | Verdict |
|---|---|
| a pen left-click on a track removes the cell and returns its material | tested (e2e track phase, run 50482672198: `0,65,29` air, damage 1 -> 0) |
| a T clicked on an arm narrows and returns the dropped arm | unit (`pen_attack` table); the in-game track is straight |
| a pen left-click on a vanilla wire removes it with one dust | tested (e2e wire phase: wire air, damage 1 -> 0) |
| a pen refuses any other dig (the block stays) | tested (e2e creative stone phase: `minecraft:stone` after the click) |
| no pen in hand: the dig is the game's | unit; the drops phase mines with a pickaxe in the same run |
| pen in the off hand | code path (both hands tried, main first); not a separate rig |
| adventure-mode refusal | code path (`may_build`); not a rig |
| inversion of the track assertion | tested (`SELFTEST_PEN_ATTACK=1` -> `EXIT:1`) |

### Re-cut verdict

**None.** The manifest already named `7ec3f5b` at 0.2.12, so the slice ran on the current
pin; only the version moved (`0.2.9`-`0.2.12` ride open PR #2814).

### TDD (red first, hosted)

- **RED:** hosted run **50474255984** (head `c10a4de`, the 0.2.12 sources plus the new test):
  fmt `EXIT:0`, unit `EXIT:101` with `error[E0425]: cannot find function pen_attack in this
  scope` and `error[E0433]: cannot find type ClickedBlock/PenAttack in this scope`; the e2e
  job skipped by the `needs: ladder` gate. An earlier red push (run **50473810704**, head
  `c911079`) was fmt-red on the new test's line breaks and is superseded. Mirror:
  `ports/_shared/evidence/github-actions-probes/redstonepen/run-50474255984/`.
- **GREEN:** hosted run **50482672198** (head `1c5f1a0`, the README commit on top of
  `6f66897`). Run **50480709809** (head `6f66897`) was green for the code and the e2e but is
  superseded because the packed README was not yet the tree's (`verify-sdk-package.py`'s
  archive-equals-tree check); an intermediate run **50478576176** was fmt-red on two lines
  and is superseded.

### Hosted evidence (Tier G primary, GH backend)

Run **50482672198** on `AdLf0208/redstone_pen@test/github-actions-redstonepen`:
`ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04` was printed by the
dispatch attempt, whose admission was refused on the queue backlog
(`ROUTE_ADMISSION backend=github allowed=no reason=circuit-open: queue-stalled …`); the
push-triggered run then executed the same bytes on GitHub-hosted runners.

| Check | Result (run 50482672198) |
|---|---|
| fmt | `EXIT:0` |
| unit | **77 passed**, 0 failed, `EXIT:0` (76 baseline + 1 attack) |
| clippy `-D warnings` | `EXIT:0`, 0 warnings |
| package build (in-workflow, twice) | `BUILD1_SHA256 = BUILD2_SHA256`, `BUILD_CMP=identical`, `EXIT:0` |
| package check / fits | `CHECK_EXIT=0`, `FITS_EXIT=0` |
| native build | `native-7ec3f5b-8a4bbf524347 built and selected for its instance.`, `EXIT:0` |
| e2e | `PASS` + `EXIT:0`; `state 0,65,29: minecraft:air` with `pen after the left-click remove: {"durability_left":256,…}`, `state 2,65,29: minecraft:air` with `pen after the wire remove: {"durability_left":256,…}`, `the pen refused the stone dig: minecraft:stone`; every earlier family stays green |
| inverted SELFTEST leg | `SELFTEST_PEN_ATTACK: expecting the left click to leave the track (selftest, must fail)` -> `FAIL: expected state at 0,65,29 to contain axis=, got 'minecraft:air'` -> `EXIT:1` |

Visual: screenshots read-open 2 frame(s), sha256 5fb63571a877f7030f747e4e9d4c0b99abe5d320eb3e5bb15a47a666f142952c, 3d2cc1be23f2e59c6458822354679ee46b59a71cf979cf27608791ce1dbff509, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; the dispatch was admission-refused on the queue backlog, so the push-triggered run 50482672198 executed it); single backend: no other backend tried

The frames (from `e2e-shots-50482672198`) are the comparator rig on The End platform
with its probe chat (a redstone block reads 15, a powered wire 13) and the open crafting
table at the pen recipe (the result taken). They agree with the parsed comparator readbacks
and with the craft_check result assertions; verdict text at
`ports/_shared/evidence/redstonepen/visual-0.2.13.txt`; PNGs deleted, hashes kept in
`shots-50482672198/shots-manifest.txt`.

### Binding (offline cross-check; no hosted model-states export)

`python3 tools/check_binding.py --offline` -> `PASS: every state binds` (track 2304
states/50 variants/0 unbound, relay 12/12/0, inverted 12/12/0, pulse 24/24/0, bistable
24/24/0, bridge 768/384/0, no missing models). No content file changed in this slice.

### Delivered package (0.2.13)

`redstonepen.hmod` **101,327 B**, sha256
`5c724991c31ab16529f2f7df002619c55d5cdde33d905a6affc1df34307e37f9`, 95 entries, version
inside `0.2.13`, pin `7ec3f5b…`/`e59da90…`; built **twice** by the hosted workflow and
deployed by `gh-slice.sh mirror` from the `hmod-package-50482672198` artifact
(`BUILD1_SHA256 = BUILD2_SHA256 = PACKAGE_SHA256`, `BUILD_CMP=identical`, `CHECK_EXIT=0`,
`FITS_EXIT=0` in `package-manifest.txt`); `verify-sdk-package.py redstonepen` -> 1/1.

### Coverage

| jar family | Status |
|---|---|
| pen left-click remove of a track (`attack` -> `modifySegments` remove) | tested (track phase, run 50482672198: cell air, pen damage 1 -> 0) |
| pen left-click remove of a vanilla wire (`pushRedstone(1)` + `removeBlock`) | tested (wire phase: wire air, pen damage 1 -> 0) |
| pen refuses every other dig (`canAttackBlock` false while held) | tested (creative stone phase: the stone stays) |
| separate quill-item accounting | not ported (the quill item is out of scope; `Next slice`) |
| every earlier family (pen, shapes, relays incl. bridge, support, states, recipes, loot, tags, comparator, wear, return) | tested (same run, unchanged phases) |

### Changelog (0.2.13)

A left click with the pen now removes what the pen is meant to remove: a track loses
its clicked arm (a T or cross narrows) or the whole cell, and its material comes back to
the pen exactly as the sneak-erase does; a vanilla redstone wire is removed and one dust is
pushed back. Any other block is left alone - the pen refuses the dig, so nothing is mined
while it is held (upstream's `canAttackBlock`). Every earlier family is unchanged.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Family: **the quill item** (`ModContent.java:127-132`: a `RedstonePenItem` with
`stacksTo(1).durability(0)` - the pen without a maximum, which the port's `PenWear::None`
path already pays from inventory dust), from the coverage table's *"separate quill-item
accounting | not ported"*. Why it fits `logic`: one carried item definition plus the same
click logic, no new hook. In-game assertion: in survival, give the quill with two redstone
in the inventory, draw a track and assert with `ctl inventory` that the redstone count went
2 -> 1 and the track exists; with zero redstone the quill draws nothing (`0,65,29` stays
air); a `SELFTEST_QUILL=1` run inverts the dust expectation so it exits 1.

## Slice 18 (0.2.14): the quill item

**Class / tier:** `content` / `logic` (ledger). Approach from the pin's
`docs/modpacks.md`: carry-over for the content (one item declaration, its model and item
definition, lang, recipe and creative-tab entry); one agent change for the behaviour (the
second pen-family item registered with the same click Part; its payment is the existing
`PenWear::None` dust path). No client or server half. Licence unchanged (MIT, rank 0;
local-only until publishing is approved).

Pin: `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110.

### Gate (quoted)

- Scoped goal: the notes tail at gate, quoted verbatim in the section above (`## Next
  slice`): the quill item, from the coverage table's *"separate quill-item accounting"*.
- `python3 var/autopilot/licence-gate.py redstonepen` ->
  `redstonepen: MIT  status=ported -> dispatchable`, exit 0.
- `python3 var/autopilot/dispatch-gate.py redstonepen` ->
  `redstonepen: licence -> MIT: ok` /
  `redstonepen: registry -> OURS on main (status=ported): publish an Update, never an Add`,
  exit 0.
- Merge state at the gate: `gh pr list --repo horizon-rust/horizon-mods --state open
  --search redstonepen` -> `2814  Update redstonepen 0.2.13  AdLf0208:submit/redstonepen-0.2.9
  OPEN` (`gh pr view 2814` -> `{"headRefName":"submit/redstonepen-0.2.9","mergedAt":null,
  "state":"OPEN","title":"Update redstonepen 0.2.13"}`); the `main` entry's newest record is
  `0.2.8`. So `0.2.9`-`0.2.13` ride #2814 and **`0.2.14` is unused**.
- Manifest before the slice: pin `7ec3f5b46c…`, version `0.2.13`, delivered
  `redstonepen.hmod` 101,327 B sha256 `5c724991…37f9`.
- Jar inventory re-derived from `ports/_shared/licence-cache/redstonepen-1.21-neoforge-1.11.42.jar`:
  `assets/redstonepen/models/item/quill.json`, `assets/redstonepen/textures/item/quill.png`,
  `data/redstonepen/recipe/quill_recipe.json`,
  `data/minecraft/advancements/recipes/redstone/craft_redstonequill.json`, the
  `item.redstonepen.quill` lang keys and `wile/redstonepen/ModContent.class` (its recorded
  registration `ModContent.java:127-132` is in the upstream table above).

### Upstream facts carried (recorded table, no new source read)

The notes' upstream table records `ModContent.java:127-132` as the pen/quill registration
(stack 1; pen durability 256). The quill is the same item class with durability 0, which
`RedstonePenItem.popRedstone` pays from the inventory instead of the damage. The jar's own
data adds the recipe (eight redstone + feather, upstream's extended shapeless) and the
advancement unlocking it.

### What changed

- `src/runtime.rs`: `PEN_FAMILY` (`redstonepen:pen`, `redstonepen:quill`) and
  `is_pen_family`; `pen_attack` now takes the held item id alone and answers the pen
  gestures for any family member. One test written and run RED first.
- `src/support.rs`: `QUILL_ITEM`, `PEN_KEYS` (both item keys), the quill registered with
  the same `PenPart`, and the click/left-click family checks (the left click passes the
  held item's own id).
- Content: `data/redstonepen/horizon/item/quill.json` (template `minecraft:stick`,
  `max_stack_size` 1, no maximum damage), `assets/redstonepen/{items,models/item}/quill.json`
  (vanilla `minecraft:item/feather` texture), the lang entry, the shapeless recipe
  (eight redstone + feather) and the creative-tab entry.
- Harness `tools/e2e.sh`: the quill phase in survival (two dust -> one after a draw, then
  no dust -> no draw, the cell stays air), `SELFTEST_QUILL=1` (`SELFTEST=1` is now its
  alias), the items give, the header and the PASS line; `tools/craft_check.py` crafts the
  quill recipe (result taken, grid consumed).
- Version `0.2.14` (`horizon-mod.toml`, `Cargo.toml`); `README.md`, `CONTENT.md` and
  `RECEIPT.md` describe these bytes.

### Per-part verdicts

| Part | Verdict |
|---|---|
| the quill is a pen-family item and shares every attack-table answer | tested (unit; e2e left-click phases use the pen, the family table is unit) |
| a quill draw spends one inventory dust (2 -> 1) and draws the track | tested (e2e, run 50494424801: `the quill spent one dust: 2 -> 1`) |
| no dust: the quill draws nothing (the cell stays air) | tested (e2e: `no dust, no draw: minecraft:air`) |
| the quill's wear path is `PenWear::None` (no maximum) and its return is dust | unit (`a_quill_is_a_pen_family_item_with_the_dust_economy`) |
| the quill recipe crafts in a crafting table | tested (craft_check: `quill -> {"count": 1, "item": "redstonepen:quill", "slot": 200}`) |
| inversion of the dust assertion | tested (`SELFTEST_QUILL=1` -> `EXIT:1`) |

### Re-cut verdict

**None.** The manifest already named `7ec3f5b` at 0.2.13, so the slice ran on the current
pin; only the version moved (`0.2.9`-`0.2.13` ride open PR #2814).

### TDD (red first, hosted)

- **RED:** hosted run **50485561405** (head `fad7a3c`): fmt `EXIT:0`, unit `EXIT:101` with
  3 x `error[E0425]: cannot find function is_pen_family in this scope` and 3 x
  `error[E0061]: this function takes 4 arguments but 3 arguments were supplied` (the new
  test's `pen_attack` calls); the e2e job skipped by the `needs: ladder` gate. Mirror:
  `ports/_shared/evidence/github-actions-probes/redstonepen/run-50485561405/`.
- Intermediate runs, each a measured formatting or lint gap (kept for the record):
  **50488029532** (fmt red: one long `pen_attack` call in `support.rs`),
  **50489144696** (fmt red: the new test's `pen_attack` call must be split),
  **50490128346** (fmt `EXIT:0`, unit **78 passed** `EXIT:0`, clippy `EXIT:101`:
  `clippy::question_mark` on the `PEN_KEYS` read, rewritten as `?`).
- **GREEN:** hosted run **50494424801** (head `f4023cf`), the exact bytes in this tree
  (the README synced to the branch before the run, the 0.2.9 lesson).

### Hosted evidence (Tier G primary, GH backend)

Run **50494424801** on `AdLf0208/redstone_pen@test/github-actions-redstonepen`:
`ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04` was printed by the
dispatch attempt, whose admission was refused on the queue backlog
(`ROUTE_ADMISSION backend=github allowed=no reason=queue-backlog (running 14/20 queued 41 >= 20)`);
the push-triggered run executed the same bytes on GitHub-hosted runners.

| Check | Result (run 50494424801) |
|---|---|
| fmt | `EXIT:0` |
| unit | **78 passed**, 0 failed, `EXIT:0` (77 baseline + 1 quill) |
| clippy `-D warnings` | `EXIT:0`, 0 warnings |
| package build (in-workflow, twice) | `BUILD1_SHA256 = BUILD2_SHA256`, `BUILD_CMP=identical`, `EXIT:0` |
| package check / fits | `CHECK_EXIT=0`, `FITS_EXIT=0` |
| native build | `EXIT:0` |
| e2e | `PASS` + `EXIT:0`; `quill held: {"count":1,"item":"redstonepen:quill"}`, `the quill spent one dust: 2 -> 1`, `no dust, no draw: minecraft:air`; every earlier family stays green |
| inverted SELFTEST leg | `SELFTEST_QUILL: expecting the quill draw to leave the dust untouched (selftest, must fail)` -> `FAIL: expected the dust 2 after the draw, got 1` -> `EXIT:1` |

Visual: screenshots read-open 2 frame(s), sha256 b3b02dc6d0abe543c36e1618eaaabc96d99074ea82b553833d180c178c39898a, 900ff8a06ff7b2e2c8f270d1ecb134e245ab5bf8f9a9e5e315d157459101dc68, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; the dispatch was admission-refused on the queue backlog, so the push-triggered run 50494424801 executed it); single backend: no other backend tried

The frames (`comparator.png`, the comparator rig with its probe chat reading a redstone
block 15 and a powered wire 13; `recipe-pen.png`, the crafting table at the pen recipe with
the result taken) agree with the parsed readbacks. Verdict text at
`ports/_shared/evidence/redstonepen/visual-0.2.14.txt`; PNGs deleted, hashes kept in
`shots-50494424801/shots-manifest.txt`.

### Binding (offline cross-check; no hosted model-states export)

`python3 tools/check_binding.py --offline` -> `PASS: every state binds` (track 2304
states/50 variants/0 unbound, relay 12/12/0, inverted 12/12/0, pulse 24/24/0, bistable
24/24/0, bridge 768/384/0, no missing models). The quill is an item: no block state was
added.

### Delivered package (0.2.14)

`redstonepen.hmod` **103,040 B**, sha256
`1a3fcff1f8dfdde430a358c6af580cf42d45bbc4f2a34d91c8518d23b363df05`, 99 entries, version
inside `0.2.14`, pin `7ec3f5b…`/`e59da90…`; built **twice** by the hosted workflow and
deployed by `gh-slice.sh mirror` from the `hmod-package-50494424801` artifact
(`BUILD1_SHA256 = BUILD2_SHA256 = PACKAGE_SHA256`, `BUILD_CMP=identical`,
`CHECK_EXIT=0`, `FITS_EXIT=0` in `package-manifest.txt`); `verify-sdk-package.py
redstonepen` -> 1/1.

### Coverage

| jar family | Status |
|---|---|
| quill item: declaration, model, lang, creative tab | tested (given in game; the package binds) |
| quill click: draw paid from inventory dust, no dust refuses | tested (quill phase, run 50494424801) |
| quill recipe (eight redstone + feather) | tested (craft_check, same run) |
| quill texture (`assets/redstonepen/textures/item/quill.png`) | not carried (the model uses vanilla `minecraft:item/feather`, like every other item here) |
| quill advancement (`craft_redstonequill`) | not carried (advancements are not part of this port's content) |
| every earlier family (pen, shapes, relays incl. bridge, support, states, recipes, loot, tags, comparator, wear, return, attack) | tested (same run, unchanged phases) |

### Changelog (0.2.14)

The quill is ported: the second pen item with the same draw, bend, widen, narrow and erase
gestures but no maximum durability, so every drawn segment is paid with one redstone dust
from the inventory (and a return hands dust back), and with no dust in the inventory the
draw is refused. It crafts from eight redstone and a feather and sits in the creative tab
beside the pen. Every earlier family is unchanged.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Family: **the carried block/item tags beyond `mineable/pickaxe`**, from the coverage table's
*"other block/item tags | none carried"* and the content inventory's tag row. Why it fits
`logic`: no hook and no code - it re-derives the jar's tag files (`data/minecraft/tags/...`,
`data/c/tags/...`) against the carried id set, carries the ones whose members this port
ships, and proves membership in game with `execute if block/if data`-style reads. In-game
assertion: for each carried tag, a member block placed and asserted in the tag while a
non-member is not (`execute if block <pos> #<tag>` says so in chat), and a
`SELFTEST_TAGS=1` run inverts one membership so it exits 1.

## Slice 19 (evidence-only at 0.2.14): the carried tags beyond `mineable/pickaxe`

**Class / tier:** `content` / `logic` (ledger). Approach from the pin's
`docs/modpacks.md`: carry-over for data; this slice carries nothing new - the jar's tag
census is zero, so what it delivers is the evidence (a member/non-member control and a
fail-capable inversion) for the one tag the port already ships. No client or server half.
Licence unchanged (MIT, rank 0; local-only until publishing is approved).

Pin: `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110.

### Gate (quoted)

- Scoped goal: the notes tail at gate (`## Next slice`): the carried block/item tags beyond
  `mineable/pickaxe`, from the coverage table's *"other block/item tags | none carried"*.
- `python3 var/autopilot/licence-gate.py redstonepen` ->
  `redstonepen: MIT  status=ported -> dispatchable`, exit 0.
- `python3 var/autopilot/dispatch-gate.py redstonepen` ->
  `redstonepen: licence -> MIT: ok` /
  `redstonepen: registry -> OURS on main (status=ported): publish an Update, never an Add`,
  exit 0.
- Merge state at the gate: `gh pr list --repo horizon-rust/horizon-mods --state open
  --search "redstonepen in:title"` -> `2814  Update redstonepen 0.2.14
  AdLf0208:submit/redstonepen-0.2.9  OPEN`; the `main` entry's newest record is `0.2.8`.
  `0.2.9`-`0.2.14` ride #2814 and **`0.2.15` is unused**.
- Manifest before the slice: pin `7ec3f5b46c…`, version `0.2.14`, delivered
  `redstonepen.hmod` 103,040 B sha256 `1a3fcff1…3df05`.
- Jar inventory re-derived from
  `ports/_shared/licence-cache/redstonepen-1.21-neoforge-1.11.42.jar`:
  `unzip -l … | grep -ci tag` -> **0**; its only `data/` trees are
  `data/minecraft/advancements/` and `data/redstonepen/{loot_table,recipe}/`, and no recipe
  references a tag (`grep '"#' data/` over the extracted data -> none). The upstream
  checkout (`stfwi/redstonepen` `f8a37d5…`) has no `*tags*` resource either, and its
  `TagKey` helpers (`libmc/Registries.java:122-126`) are defined but never used. So the jar
  declares no block or item tag at all, and there is nothing to carry beyond the port's own
  `#minecraft:mineable/pickaxe`.

### What changed

- No package bytes and no version bump: `horizon-mod.toml`/`Cargo.toml` stay `0.2.14`,
  the delivered `redstonepen.hmod` stays 103,040 B `1a3fcff1…3df05` (the evidence-only
  ruling, 2026-11-21: the slice adds proof of shipped data, not a product change).
- Harness `tools/e2e.sh` only: the tag phase now also places `minecraft:stone` (a vanilla
  pickaxe block - it must answer, proving the query is the real vanilla tag) and
  `minecraft:dirt` (a shovel block - it must not answer, proving the tag is selective);
  `SELFTEST_TAGS=1` inverts the dirt membership so the run must fail at it; `SELFTEST=1`
  is its alias now (the quill keeps `SELFTEST_QUILL=1`); the header and the PASS line.
- `CONTENT.md` and `notes.md` record the census; `RECEIPT.md` is unchanged (same bytes).

### Per-part verdicts

| Part | Verdict |
|---|---|
| the jar's tag files, re-derived | **none** (`unzip -l … \| grep -ci tag` -> 0; no `#"` tag reference in its data; the upstream source has no tag resource) |
| every carried block is in `#minecraft:mineable/pickaxe` | tested (the six `TAG_*` messages, run 50499714245) |
| the query is the real vanilla tag (a vanilla pickaxe block answers) | tested (`minecraft:stone` -> `TAG_STONE`, run 50499714245) |
| the tag is selective (a non-member does not answer) | tested (`minecraft:dirt` -> no `TAG_DIRT`, run 50499714245) |
| inversion of one membership | tested (`SELFTEST_TAGS=1` -> `EXIT:1`, run 50499714245) |

### Re-cut verdict

**None.** The manifest already names `7ec3f5b`; nothing product changed.

### TDD (red first, hosted)

No unit test was added: no product code changed, so there is no runtime rule to run red
first. The jar census was the red-first step for deciding the family (it came back empty),
the new controls first ran in the hosted e2e, and `SELFTEST_TAGS=1` is the fail-capable
inversion of the tag assertion (the shape slice 15 recorded for an evidence-only slice).

### Hosted evidence (Tier G primary, GH backend)

Run **50499714245** on `AdLf0208/redstone_pen@test/github-actions-redstonepen`
(head `fdc26fb0…`, the push-triggered workflow; `gh-slice.sh dispatch` printed
`ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04` and was
admission-refused on the queue backlog, so the push-triggered twin executed the same
bytes: `ROUTE_ADMISSION backend=github allowed=no reason=circuit-open: queue-stalled`).
Both jobs succeeded (`ladder=success e2e=success`).

| Check | Result (run 50499714245) |
|---|---|
| fmt | `EXIT:0` |
| unit | **78 passed**, 0 failed, `EXIT:0` (unchanged: no product code) |
| clippy `-D warnings` | `EXIT:0`, 0 warnings |
| package build (in-workflow, twice) | `BUILD1_SHA256 = BUILD2_SHA256`, `BUILD_CMP=identical`, `EXIT:0` |
| package check / fits | `CHECK_EXIT=0`, `FITS_EXIT=0` |
| native build | `EXIT:0` (`native-7ec3f5b-c980347847b0`) |
| e2e | `PASS` + `EXIT:0`; the tag phase reads all six carried blocks plus `TAG_STONE` and no `TAG_DIRT`; every earlier family stays green |
| inverted SELFTEST leg | `SELFTEST_TAGS: expecting the untagged dirt to be tagged (selftest, must fail)` -> `FAIL: expected TAG_DIRT for minecraft:dirt (selftest, must fail)` -> `EXIT:1` |

Visual: screenshots read-open 2 frame(s), sha256 ebc793e3dc80eb5b2188b79d5320d2041e03bcd322b01e23b3de69e225eda6d1, 11bb40cd854a97fa45e7fc4c75bacb92a10aaed8a65dc4b746a3894c854c908b, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; the dispatch was admission-refused on the queue backlog, so the push-triggered run 50499714245 executed the same bytes); single backend: no other backend tried

The frames (`comparator.png`, the comparator rig whose chat readout says redstone
block 15, wire 13, air/obsidian 0; `recipe-pen.png`, the crafting table with the redstone
block + feather grid and the pen - its item model is `minecraft:item/redstone` - in the
result slot) agree with the parsed readbacks and `pen -> {"count": 1, "item":
"redstonepen:pen", "slot": 200}`. Verdict text at
`ports/_shared/evidence/redstonepen/visual-0.2.14-tags.txt`; PNGs deleted, hashes kept in
`shots-50499714245/shots-manifest.txt`.

### Delivered package

`redstonepen.hmod` **103,040 B**, sha256
`1a3fcff1f8dfdde430a358c6af580cf42d45bbc4f2a34d91c8518d23b363df05` - unchanged from the
recorded 0.2.14 package; deployed by `gh-slice.sh mirror` from the
`hmod-package-50499714245` artifact (`CHECK_EXIT=0`, `FITS_EXIT=0`).

### Coverage

| jar family | Status |
|---|---|
| other block/item tags | **none carried**: the jar ships 0 tag files (`unzip -l … \| grep -ci tag` -> 0) and its data references no tag |
| `#minecraft:mineable/pickaxe` (the port's own tag) | tested (six members + `minecraft:stone` answer, `minecraft:dirt` does not, `SELFTEST_TAGS=1` -> `EXIT:1`) |
| every earlier family (pen, shapes, relays incl. bridge, support, states, recipes, loot, comparator, wear, return, attack, quill) | tested (same run, unchanged phases) |

### Changelog

None - no product bytes changed. The package is the same 0.2.14 archive; this slice adds the
record that the jar declares no tags, and in-game member/non-member controls plus a
fail-capable inversion for the one tag the port ships.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, verification-before-completion; BeautifulRust/rust-best-practices (no Rust change)

## Next slice (0.2.14 proposal, consumed by 0.2.15)

Family: **the pen's repair recipes** (`pen_recipe_repair_rsdust`, `pen_recipe_repair_rsblock`),
from `Gaps and deviations` row 8 (*"no repair recipes"*) and the 0.2.14 pen-wear economy. Why
it fits `logic`: data plus the existing wear model - carry the two recipes and prove the
repair in game. Upstream's `crafting_extended_shapeless` with `aspects.tool_repair` (1 dust
repairs 1, a block repairs 9) is not a Horizon recipe type, so the slice must decide between
a plain `minecraft:crafting_shapeless` (a full repair, recorded as the difference) and a
native result hook if the pin has one; the brief should map that first. In-game assertion:
`give redstonepen:pen[minecraft:damage=200]`, craft it with one redstone in a crafting table,
take the result and read `ctl inventory` - the pen's `damage` is 0 (or 191 for the faithful
1-point repair), and a `SELFTEST_PEN_REPAIR=1` run inverts the expectation so it exits 1.

## Slice 20 (0.2.15): the pen's repair recipes

**Class / tier:** `content` / `logic` (ledger). Approach from the pin's
`docs/modpacks.md`: carry-over for the content (two recipe files in upstream's own
shape), one agent change for the behaviour (a crafting kind that computes the result
from the pen's damage). No client or server half. Licence unchanged (MIT, rank 0;
local-only until publishing is approved).

Pin: `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110.

### Gate (quoted)

- Scoped goal: the notes tail at gate, quoted in the `## Next slice (0.2.14 proposal,
  consumed by 0.2.15)` section above, from `Gaps and deviations` 8 (*"no repair
  recipes"*). The on-disk brief `var/migration/brief-slice-redstonepen-topup.md`
  scopes the same family in its Goal.
- `python3 var/autopilot/licence-gate.py redstonepen` ->
  `redstonepen: MIT  status=ported -> dispatchable`, exit 0.
- `python3 var/autopilot/dispatch-gate.py redstonepen` ->
  `redstonepen: licence -> MIT: ok` /
  `redstonepen: registry -> OURS on main (status=ported): publish an Update, never an Add`,
  exit 0.
- Merge state at the gate: `gh pr list --repo horizon-rust/horizon-mods --state open
  --search redstonepen` -> empty; `gh pr view 2814` ->
  `{"mergedAt":"2026-12-20T10:58:19Z","state":"MERGED","title":"Update redstonepen 0.2.14"}`;
  the `main` entry's newest record is `0.2.14`. So **`0.2.15` is unused**.
- Manifest before the slice: pin `7ec3f5b46c…`, version `0.2.14`, delivered
  `redstonepen.hmod` 103,040 B sha256 `1a3fcff1…3df05`.
- Ownership: `/api/session` listed one live session naming this port (`redstonepen
  topup slice`), this one; no other writer.
- Jar inventory re-derived from
  `ports/_shared/licence-cache/redstonepen-1.21-neoforge-1.11.42.jar`:
  `data/redstonepen/recipe/pen_recipe_repair_rsdust_recipe.json`,
  `…rsblock_recipe.json` and `wile/redstonepen/libmc/ExtendedShapelessRecipe$IRepairableToolItem.class`.

### The route decision: a crafting kind, not a plain shapeless recipe

Upstream's `crafting_extended_shapeless` is not a vanilla recipe type, and a plain
`minecraft:crafting_shapeless` cannot express the repair: a vanilla recipe's result is
a fixed stack, so `redstone + damaged pen -> pen` would return a **fresh** pen (a full
repair), and the pen's 256-point wear economy would collapse. The pin does stamp a
mod crafting kind surface - `Registrar::register_crafting_recipe_serializer` with
`CraftingRecipeKind` (`decode`/`write`/`matches`/`assemble`/`remaining_items`, and
`CraftingGrid` cells carrying each stack's damage) - so the faithful route is a
native crafting kind: the recipe file is ours, and its `assemble` reads the pen in
the grid and returns the same stack with its damage reduced. Chosen: the faithful
route. A plain shapeless full repair is **not** carried.

### Upstream re-read at the gate (`ExtendedShapelessRecipe.getRepaired`; clone `f8a37d5…`)

- `getRepaired` finds the tool by `aspects.tool`, counts the repair items, and
  `single_repair_dur = -getToolDamage()` (the `tool_repair` aspect, 1 dust / 9 block);
  `num_repairs = ceil(damage / single_repair_dur)`, capped by the item count, and
  `tool_item.setDamageValue(max(dmg - single_repair_dur * num_repairs, 0))`.
- A pristine tool (`damage <= 0`) returns an **empty** result; a non-damageable tool
  too, and a repair with no material.
- `matches` is an ordinary shapeless match over `ingredients` (the pen is one of
  them); the pen item's `onShapelessRecipeRepaired` is the only extra callback
  (`IRepairableToolItem`).

### What changed

- `src/runtime.rs`: `PEN_REPAIR_DUST` (1) and `PEN_REPAIR_BLOCK` (9) and
  `pen_repair(damage, points, items)` - upstream's repair arithmetic, `None` for a
  pristine pen / no points / no material. One test written and run RED first.
- `src/support.rs`: `Repair` (the decoded value: material id, points; `Wire`-derived
  for client sync), `PenRepair` (the kind: the pen key and the two material keys,
  resolved at registration because a crafting kind is handed no host later),
  `RepairGrid` + `scan` (exactly one pen and at least one material, nothing else, a
  damaged pen), the `CraftingRecipeKind` impl (`decode` reads upstream's
  `ingredients`/`aspects` shape; `write` emits the same shape so the client's sync
  decodes identically; `assemble` returns the grid's own pen stack with the reduced
  damage; `remaining_items` consumes one material per repaired step and returns the
  leftover counts), and the registration in `register()` under
  `redstonepen:crafting_extended_shapeless`.
- Content: `data/redstonepen/recipe/pen_repair_rsdust.json` and
  `pen_repair_rsblock.json`, upstream's files verbatim in shape (ingredients,
  result, `aspects.tool`, `aspects.tool_repair` 1/9).
- Harness `tools/craft_check.py` + `tools/e2e.sh`: the repair phase (damage 200 +
  one redstone -> 199, + one redstone block -> 191, a pristine pen -> no result;
  each result taken and read back from the inventory), `SELFTEST_PEN_REPAIR=1`
  (`SELFTEST=1` is now its alias; the tag inversion keeps its own name), the
  `recipe-repair.png` frame, header and PASS lines.
- Version `0.2.15` (`horizon-mod.toml`, `Cargo.toml`); `README.md`, `CONTENT.md`
  and `RECEIPT.md` describe these bytes.

### The reduction this slice makes (recorded, not a defect)

The port's pen economy charges one per adding click, not per wire bit, so the repair
is charged the same way upstream's is: one material item per repaired *step*
(`ceil(damage / points)`, capped by the material count), not per damage point. A
single dust repairs exactly one point and a single block nine, which is upstream's
own `num_repairs` for one item.

### Per-part verdicts

| Part | Verdict |
|---|---|
| one dust repairs the pen by 1 (200 -> 199) | tested (e2e `pen repair (redstone) -> damage 199`, run 50728093253) |
| one redstone block repairs by 9 (200 -> 191) | tested (e2e `pen repair (redstone block) -> damage 191`) |
| a pristine pen has no result | tested (e2e `a pristine pen does not repair -> null`) |
| the repaired stack is the grid's own pen (components, max 256) | tested (e2e result slot `max_damage 256`, `durability_left 57`) |
| a stack of material repairs one step per item | unit (`pen_repair`) |
| the leftover material stays in its cells | unit-shaped `remaining_items`; the e2e grid is consumed (one item) |
| inversion of the repair assertion | tested (`SELFTEST_PEN_REPAIR=1` -> `EXIT:1`) |

### Re-cut verdict

**None.** The manifest already named `7ec3f5b` at 0.2.14, so the slice ran on the
current pin; only the version moved (`0.2.14` is on `main`).

### TDD (red first, hosted)

- **RED:** hosted run **50716275239** (head `7d6a51b`, the 0.2.14 sources plus the new
  test and the harness phase): fmt `EXIT:0`, unit `EXIT:101` with 9 x
  `error[E0425]: cannot find function pen_repair in this scope`, 4 x
  `cannot find value PEN_REPAIR_BLOCK` and 4 x `PEN_REPAIR_DUST`; the e2e job skipped
  by the `needs: ladder` gate. Mirror:
  `ports/_shared/evidence/github-actions-probes/redstonepen/run-50716275239/`.
- Superseded red runs kept for the record (each a measured gap, none a product
  verdict): **50713892451** and **50715483557** (fmt diffs on the new test and a
  blank line), **50719900630** (fmt: `struct_lit_width` on `RepairGrid` and
  `chain_width` on the material chain), **50724688076** (unit `EXIT:101`, two
  `error[E0499]: cannot borrow *registrar as mutable more than once` in the
  registration block; the material keys are now resolved into locals first).
- **GREEN:** hosted run **50728093253** (head `65f9cb7`), the exact bytes in this tree.

### Hosted evidence (Tier G primary, GH backend)

Run **50728093253** on `AdLf0208/redstone_pen@test/github-actions-redstonepen`:
`ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04` was printed by
the dispatch attempt, which was admission-refused on the queue backlog
(`ROUTE_ADMISSION backend=github allowed=no reason=queue-backlog (running 16/20
queued 44 >= 20)`); the push-triggered run executed the same bytes on GitHub-hosted
runners.

| Check | Result (run 50728093253) |
|---|---|
| fmt | `EXIT:0` |
| unit | **79 passed**, 0 failed, `EXIT:0` (78 baseline + 1 repair) |
| clippy `-D warnings` | `EXIT:0`, 0 warnings |
| package build (in-workflow, twice) | `BUILD1_SHA256 = BUILD2_SHA256`, `BUILD_CMP=identical`, `EXIT:0` |
| package check / fits | `CHECK_EXIT=0`, `FITS_EXIT=0` (`7ec3f5b  made for`) |
| native build | `native-7ec3f5b-3f28e079eb57 built and selected for its instance.`, `EXIT:0` |
| e2e | `PASS` + `EXIT:0`; the repair phase reads `damage 199`, `damage 191` and `null`, and every earlier family (signal decay, relays, corner/T/cross, pen, support, bridge pass/gating/front/series, the 2304-track/72-relay/768-bridge state sweeps, the crafting table, tags, drops, wear, return, attack, quill, comparator) stays green |
| inverted SELFTEST leg | `SELFTEST_PEN_REPAIR: expecting the repaired pen to keep its damage (selftest, must fail)` -> `FAIL: pen repair (redstone): expected pen damage 200, got 199` -> `EXIT:1` |

Visual: screenshots read-open 3 frame(s), sha256 064a9f13ab9584fea5441371186ffcc51f7d38b1d93bd78c0bf7782a8cf12a92, e022b89c10ad674dc9b6e00179231829edd0e4ef7b6f3f4fb844943e3f793000, 03ef2b738221556d8054bcec7f8b8557176c0681787c11cc98e02dc08e23aa12, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; the dispatch was admission-refused on the queue backlog, so the push-triggered run 50728093253 executed the same bytes); single backend: no other backend tried

The frames (from `e2e-shots-50728093253`) are the comparator rig with its probe
chat (redstone block 15, wire 13, obsidian/air 0), the crafting table at the pen
recipe (redstone block + feather, the pen in the result slot) and the crafting
table at the repair (the pen and one redstone in the grid, the pen in the result
slot); they agree with the parsed readbacks and with `pen -> {"count": 1,
"item": "redstonepen:pen", "slot": 200}` and `pen repair (redstone) -> damage
199`. Verdict text at `ports/_shared/evidence/redstonepen/visual-0.2.15.txt`;
PNGs deleted, hashes kept in `shots-50728093253/shots-manifest.txt`.

### Delivered package (0.2.15)

`redstonepen.hmod` **107,973 B**, sha256
`3113b883a99ba0b9c212e1824c2ddf5a7f3984da9446845b5685a9d54d1bcfd6`, 101 entries,
version inside `0.2.15`, pin `7ec3f5b…`/`e59da90…`; built **twice** by the hosted
workflow and deployed by `gh-slice.sh mirror` from the `hmod-package-50728093253`
artifact (`BUILD1_SHA256 = BUILD2_SHA256 = PACKAGE_SHA256`, `BUILD_CMP=identical`,
`CHECK_EXIT=0`, `FITS_EXIT=0` in `package-manifest.txt`).

### Coverage

| jar family | Status |
|---|---|
| repair recipes: dust (1 point), block (9 points) | tested (repair phase, run 50728093253) |
| repair of a pristine pen | tested (no result) |
| repair remainder accounting for a material stack | unit-shaped `remaining_items`; the e2e uses one item |
| every earlier family (pen, shapes, relays incl. bridge, support, states, recipes, loot, tags, comparator, wear, return, attack, quill) | tested (same run, unchanged phases) |

### Changelog (0.2.15)

The pen's repair recipes are carried: one redstone repairs one point of the pen's
damage, one redstone block nine, and a pristine pen is not repaired. They are the
port's own crafting kind (upstream's `crafting_extended_shapeless` with
`aspects.tool_repair`), so the result is the pen you put in the grid with less
damage, not a fresh one. Every earlier family is unchanged.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Family: **the pen recipe's `initial_durability`** (72), from the jar's
`pen_recipe.json` (`aspects.initial_durability`) and the port's `Gaps and
deviations` 8, where the pen recipe is still a plain shapeless: upstream's
`ExtendedShapelessRecipe.assemble` crafts the pen at `max_damage -
initial_durability` (damage 184 of 256), while this port's crafted pen starts
pristine. Why it fits `logic`: it is the same crafting kind this slice just
registered (one more decoded aspect and a result stack whose damage comes from
the recipe), no new hook. In-game assertion: craft a pen from the carried
recipe in a crafting table, take it, and assert with `ctl inventory` that its
`damage` is 184 (`durability_left` 72); crafting a second pen yields the same
184 (the result does not depend on the grid), and a
`SELFTEST_PEN_INITIAL_WEAR=1` run inverts the 184 so it exits 1.

## Slice 21 (0.2.16): the pen recipe's `initial_durability`

**Class / tier:** `content` / `logic` (ledger). Approach from the pin's
`docs/modpacks.md`: carry-over for the content (one recipe file moved onto the crafting kind this
port already registered) and one agent change for the behaviour (the kind's craft shape reads
`aspects.initial_durability` and wears its result). No client or server half. Licence unchanged
(MIT, rank 0; local-only until publishing is approved).

Pin: `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110.

### Gate (quoted)

- Scoped goal: the brief's Goal (`var/migration/brief-slice-redstonepen-topup.md`) and the notes
  tail at gate: the pen recipe's `initial_durability` (72), so a crafted pen starts at damage 184
  of 256 instead of pristine.
- `python3 var/autopilot/licence-gate.py redstonepen` ->
  `redstonepen: MIT  status=ported -> dispatchable`, exit 0.
- `python3 var/autopilot/dispatch-gate.py redstonepen` ->
  `redstonepen: licence -> MIT: ok` /
  `redstonepen: registry -> OURS on main (status=ported): publish an Update, never an Add`,
  exit 0.
- Merge state at the gate: `gh pr list --state open --search "redstonepen in:title"` -> empty;
  `gh pr view 2814` -> `{"mergedAt":"2026-12-20T10:58:19Z","state":"MERGED","title":"Update
  redstonepen 0.2.14"}`; the `main` entry's newest record is `0.2.14`. The tree's delivered
  package was `0.2.15` (unpublished), so **`0.2.16` is the next unused version**.
- Manifest before the slice: pin `7ec3f5b46c…`, version `0.2.15`, delivered
  `redstonepen.hmod` 107,973 B sha256 `3113b883…cfd6`.
- Jar inventory re-derived from
  `ports/_shared/licence-cache/redstonepen-1.21-neoforge-1.11.42.jar`:
  `data/redstonepen/recipe/pen_recipe.json` carries
  `"aspects": {"initial_durability": 72}` (and eight redstone blocks + feather; the port's
  simplified recipe keeps one redstone block + feather, gap 8).

### Upstream re-read at the gate (`ExtendedShapelessRecipe.assemble`; clone `f8a37d5…`)

- `assemble` (`libmc/ExtendedShapelessRecipe.java:139-156`): for a non-repair recipe it copies the
  declared result and, when `aspects.initial_durability > 0`, sets its damage to
  `Math.max(0, max_damage - initial_durability)` (only if that is positive). So the upstream pen
  crafts at `256 - 72 = 184` damage, `durability_left` 72.
- The same file's `matches` is an ordinary shapeless match; the aspects are the recipe's extra
  data, which is why a vanilla recipe cannot express the result.

### What changed

- `src/runtime.rs`: `initial_damage(max_damage, initial_durability)` - upstream's arithmetic,
  `None` when the aspect is absent, covers the whole maximum, or the item is not damageable.
  One test written and run RED first.
- `src/support.rs`: the crafting kind's decoded value is now `Extended` (`Repair { material,
  points }` or `Craft { ingredients, initial_durability }`); the kind is `ExtendedShapeless` with
  the pen and three item keys (redstone, redstone block, feather); `scan_repair` is the old repair
  match, `scan_craft` is vanilla's cell-wise shapeless match; `decode`/`write`/`matches`/
  `assemble`/`remaining_items` branch on the shape, the craft `assemble` returning
  `ItemStack::new(pen, 1)` at `initial_damage(PEN_MAX_DAMAGE, initial_durability)`.
- Content: `data/redstonepen/recipe/pen.json` is now the port's
  `redstonepen:crafting_extended_shapeless` with the same simplified ingredients and
  `"aspects": {"initial_durability": 72}`.
- Harness `tools/craft_check.py` + `tools/e2e.sh`: the pen craft asserts the result slot's damage
  is 184 (and the taken pen reads 184), `SELFTEST_PEN_INITIAL_WEAR=1` inverts it (`SELFTEST=1` is
  now its alias; `SELFTEST_PEN_REPAIR` keeps its own name), header and PASS line.
- Version `0.2.16` (`horizon-mod.toml`, `Cargo.toml`); `README.md`, `CONTENT.md` and
  `RECEIPT.md` describe these bytes.

### Per-part verdicts

| Part | Verdict |
|---|---|
| the pen recipe's `initial_durability` 72 starts the result at damage 184 | tested (e2e `pen -> {"damage":184,"durability_left":72,"max_damage":256,...}`, run 50742801421) |
| the taken pen in the inventory reads the same 184 | tested (the harness reads the taken stack) |
| the craft consumes its ingredients like a shapeless recipe | tested (grid consumed after taking) |
| the repair recipes keep their behaviour on the shared kind | tested (repair phase unchanged: 200 -> 199, 200 -> 191, pristine -> none) |
| a recipe without the aspect leaves the item pristine | unit (`initial_damage(256, 0) == None`) |
| the aspect covering the whole maximum or a non-damageable item | unit (`(256, 256)`, `(0, 72)`) |
| inversion of the initial-wear assertion | tested (`SELFTEST_PEN_INITIAL_WEAR=1` -> `EXIT:1`) |

### Re-cut verdict

**None.** The manifest already named `7ec3f5b` at 0.2.15, so the slice ran on the current pin;
only the version moved.

### TDD (red first, hosted)

- **RED:** hosted run **50733081235** (head `f96d75d`, the 0.2.15 sources plus the new test):
  fmt `EXIT:0`, unit `EXIT:101` with 5 x
  `error[E0425]: cannot find function `initial_damage` in this scope` at the new test's lines;
  the e2e job skipped by the `needs: ladder` gate. Mirror:
  `ports/_shared/evidence/github-actions-probes/redstonepen/run-50733081235/`.
- Intermediate run kept for the record: **50736319560** was fmt-red (`EXIT:1`) on the two
  `Extended::Craft` match-arm patterns (rustfmt wants them vertical); reformatted and re-run.
- **GREEN:** hosted run **50742801421** (head `49135b9`), the exact bytes in this tree.

### Hosted evidence (Tier G primary, GH backend)

The route at gate: `ROUTE_BACKEND=github`, `ROUTE_KIND=full`,
`ROUTE_RUNNER_LABEL=ubuntu-24.04`,
`ROUTE_RATIONALE=GH queued: GH unavailable: circuit-open: queue-stalled …; GH queued backlog 56
>= 20; Cloudflare ineligible (platform boundary: cannot run cargo ladder/Minecraft e2e); Sengi
unavailable (sengi health: credits-exhausted …); Groundbox unavailable (groundbox health:
quota-exhausted …); CircleCI token invalid/suspended`. The push-triggered run executed the same
bytes on GitHub-hosted runners once the queue drained.

| Check | Result (run 50742801421) |
|---|---|
| fmt | `EXIT:0` |
| unit | **80 passed**, 0 failed, `EXIT:0` (79 baseline + 1 initial-wear) |
| clippy `-D warnings` | `EXIT:0`, 0 warnings |
| package build (in-workflow, twice) | `BUILD1_SHA256 = BUILD2_SHA256`, `BUILD_CMP=identical`, `EXIT:0` |
| package check / fits | `CHECK_EXIT=0`, `FITS_EXIT=0` (`7ec3f5b  made for`) |
| native build | `EXIT:0` |
| e2e | `PASS` + `EXIT:0`; the pen craft reads `damage 184` / `durability_left 72` / `max_damage 256`, and every earlier family (signal decay, relays, corner/T/cross, pen, support, bridge pass/gating/front/series, the state sweeps, tags, drops, wear, return, attack, quill, comparator, repair) stays green |
| inverted SELFTEST leg | `SELFTEST_PEN_INITIAL_WEAR: expecting the crafted pen to start pristine (selftest, must fail)` -> `FAIL: pen: expected result damage 0, got 184 ({... 'damage': 184, 'durability_left': 72, 'max_damage': 256 ...})` -> `EXIT:1` |

Visual: screenshots read-open 3 frame(s), sha256 57fb1db2b79afa777a5a38fef1538b3ff4ed038113928ed1cb6baba6dc29fa9d, e01bdb2c67349f918449754c13db5957c15037b14d0c4146b7e52a02bc0fbbc2, e88954d94b1ebf53802477cd846418014ea0f84dc9cd786ba364923d25837d62, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_BACKEND=github kind=full runner_label=ubuntu-24.04; GH queued fallback - GH circuit open on a queue-stalled run with 56 queued; the push-triggered run 50742801421 executed it); single backend: no other backend tried

The frames (from `e2e-shots-50742801421`) are the crafting table at the pen recipe (redstone
block + feather, the pen in the result slot), the crafting table at the repair (the pen and one
redstone, the pen in the result slot) and the comparator rig with its probe chat (redstone
block 15, wire 13, obsidian/air 0); they agree with the parsed `pen -> {... damage 184 ...}`,
`pen repair (redstone) -> damage 199` and the comparator readbacks. Verdict text at
`ports/_shared/evidence/redstonepen/visual-0.2.16.txt`; PNGs deleted, hashes kept in
`shots-50742801421/shots-manifest.txt`.

### Binding (offline cross-check; no hosted model-states export)

`python3 tools/check_binding.py --offline` -> `PASS: every state binds` (track 2304 states/50
variants/0 unbound, relay 12/12/0, inverted 12/12/0, pulse 24/24/0, bistable 24/24/0, bridge
768/384/0, no missing models). No block state changed in this slice.

### Delivered package (0.2.16)

`redstonepen.hmod` **109,602 B**, sha256
`3fe7413291e5b802987a51a8d8824abdacf9fa53aeea6bddb554713ab6d11344`, version inside
`0.2.16`, pin `7ec3f5b…`/`e59da90…`; built **twice** by the hosted workflow and deployed by
`gh-slice.sh mirror` from the `hmod-package-50742801421` artifact
(`BUILD1_SHA256 = BUILD2_SHA256 = PACKAGE_SHA256`, `BUILD_CMP=identical`, `CHECK_EXIT=0`,
`FITS_EXIT=0` in `package-manifest.txt`); `verify-sdk-package.py redstonepen` -> 1/1.

### Coverage

| jar family | Status |
|---|---|
| pen recipe: `aspects.initial_durability` 72 -> crafted pen at damage 184 | tested (craft_check, run 50742801421) |
| repair recipes on the same kind (`tool_repair` 1/9) | tested (repair phase, same run) |
| upstream pen recipe ingredients (8 redstone blocks + feather) | not carried (the port's simplified recipe, gap 8; the aspect is carried) |
| every earlier family (pen, shapes, relays incl. bridge, support, states, recipes, loot, tags, comparator, wear, return, attack, quill) | tested (same run, unchanged phases) |

### Changelog (0.2.16)

A pen crafted from the carried recipe now starts partly worn: the recipe carries upstream's
`initial_durability` 72, so the result is a pen at 184 of 256 damage (72 durability left)
instead of a pristine one. The recipe is the same crafting kind the repair recipes use, now
decoding both shapes; the repair behaviour, the ingredients and every earlier family are
unchanged.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Family: **the carried advancement files** (`data/minecraft/advancements/recipes/redstone/craft_redstonepen*.json`,
`craft_redstonequill.json`), from the quill slice's coverage row *"quill advancement
(`craft_redstonequill`) | not carried (advancements are not part of this port's content)"* and
the content inventory. Why it fits `logic`: no hook and no code - it carries the jar's three
recipe advancements (renamed to 26.3's `recipe/` paths where the jar still uses `advancements/`)
and proves in game that crafting each recipe awards its advancement (`/advancement grant` /
`ctl command "advancement ..."` readout), while an uncrafted control does not. In-game assertion:
craft the pen and assert `ctl chat` / command output that `minecraft:recipes/redstone/craft_redstonepen`
is done, with a fresh player who has not crafted it reading not-done; a
`SELFTEST_ADVANCEMENT=1` run inverts one expectation so it exits 1.

## Slice 22 (0.2.17): the carried advancement files

**Class / tier:** `content` / `logic` (ledger). Approach from the pin's
`docs/modpacks.md`: carry-over for the data (the jar's three advancement files, 26.3-shaped) plus
one agent change for the delivery route (the code half contributes them, because a content file may
not write `data/minecraft`). No client or server half. Licence unchanged (MIT, rank 0; local-only
until publishing is approved).

Pin: `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110.

### Gate (quoted)

- Scoped goal: the notes tail at gate (`## Next slice` after 0.2.16): the carried advancement
  files, from the quill slice's coverage row *"quill advancement (`craft_redstonequill`) | not
  carried (advancements are not part of this port's content)"*, and the brief's Goal
  (`var/migration/brief-slice-redstonepen-topup.md`).
- `python3 var/autopilot/licence-gate.py redstonepen` ->
  `redstonepen: MIT  status=ported -> dispatchable`, exit 0.
- `python3 var/autopilot/dispatch-gate.py redstonepen` ->
  `redstonepen: licence -> MIT: ok` /
  `redstonepen: registry -> OURS on main (status=ported): publish an Update, never an Add`,
  exit 0.
- `python3 ports/tools/precheck-mod.py redstonepen` -> exit 3, the expected continuation
  verdict (`already ported - not a new dispatch`; `port directory exists: ports/redstonepen
  (continue it, do not scaffold anew)`).
- Merge state at the gate: `gh pr list --repo horizon-rust/horizon-mods --state open --search
  "redstonepen in:title"` -> `3470  Update redstonepen 0.2.15  AdLf0208:submit/redstonepen-0.2.15
  OPEN`; the `main` entry's newest record is `0.2.14`. The tree's delivered package was `0.2.16`
  (unpublished), so **`0.2.17` is the next unused version**.
- Manifest before the slice: pin `7ec3f5b46c…`, version `0.2.16`, delivered
  `redstonepen.hmod` 109,602 B sha256 `3fe74132…344`.
- Ownership: `/api/session` listed one live session naming this port (`redstonepen topup
  slice`), this one; no other writer.
- Jar inventory re-derived from
  `ports/_shared/licence-cache/redstonepen-1.21-neoforge-1.11.42.jar`:
  `data/minecraft/advancements/recipes/redstone/craft_redstonepen.json` (529 B),
  `craft_redstonepen_first.json` (1,066 B) and `craft_redstonequill.json` (531 B), plus the
  `advancement.redstonepen.craft_redstonepen` / `.desc` lang keys.

### The pin constraint and the route chosen

A content mod may not write `data/minecraft` beyond vanilla tags: the package namespace fence
(`horizon-mod-package/src/content.rs:67-103`) allows `data/minecraft/…` only under `tags/` (plus
atlases and the villagers' work-block tags), so the jar's `data/minecraft/advancements/...` files
cannot ride the content half. The pin's answer for a native mod's own pack files is
`Hooks::data_pack_files` (`hooks/data_pack_files.rs`: push `(path, bytes)` as
`<kind>/<namespace>:<path>`, `advancement/…` among the kinds), so the port contributes them under
their upstream ids from `src/support.rs`. This is the same route the 0.2.14 tag slice recorded
for the one tag it could carry; the ids are exactly upstream's.

### What changed

- `src/runtime.rs`: `CRAFT_REDSTONEPEN`, `CRAFT_REDSTONEPEN_FIRST`, `CRAFT_REDSTONEQUILL` (the
  three files, 26.3-shaped) and `ADVANCEMENT_FILES`/`advancement_files()` (the `(overlay key, JSON
  text)` pairs). The jar's ids are adapted: `redstonepen:pen_recipe`/`quill_recipe` are this
  port's `redstonepen:pen`/`redstonepen:quill`, the `recipe_unlocked` condition field is 26.3's
  `recipes` (the jar's singular `recipe` never matched), and the display advancement drops the
  jar's non-vanilla `recipe` conditions (they never had an effect) while keeping its icon, toast,
  hidden flag and title/description keys. One test written and run RED first.
- `src/support.rs`: `data_pack_files(event)`, which pushes the three files.
- `src/lib.rs`: the `data_pack_files` hook method (server side, once per data load).
- `assets/redstonepen/lang/en_us.json`: the two carried advancement lang keys.
- Harness `tools/craft_check.py` + `tools/e2e.sh`: the advancement reads with the game's own
  `/advancement` command (a revoke succeeds only when granted; a done one is granted back), the
  baseline revoke-all and the not-done control, the post-pen and post-quill assertions,
  `SELFTEST_ADVANCEMENT=1` (`SELFTEST=1` is now its alias; the older inversions keep their names),
  header and PASS line.
- Version `0.2.17` (`horizon-mod.toml`, `Cargo.toml`); `README.md`, `CONTENT.md` and
  `RECEIPT.md` describe these bytes.

### Per-part verdicts

| Part | Verdict |
|---|---|
| the three files load under upstream's `minecraft:recipes/redstone/…` ids | tested (the reads below only resolve a loaded id; the baseline reads them) |
| a fresh player reads them not done | tested (revoke-all then each reads "don't have it", run 50790875583) |
| the pen craft grants `craft_redstonepen` and the display advancement | tested (asserted after the pen check; `SELFTEST_ADVANCEMENT=1` fails at it) |
| the quill craft grants `craft_redstonequill` | tested (asserted after the quill check) |
| the recipe reward chain also grants on the ingredient path | observed and printed, not asserted (vanilla semantics: `has_pen`/`has_quill` can complete first, `quill advancement after the pen craft: True`) |
| the data route (a native `data_pack_files` contribution, content fence respected) | tested (the files are in no content folder and load in game) |
| inversion of the pen assertion | tested (`SELFTEST_ADVANCEMENT=1` -> `EXIT:1`) |

### Re-cut verdict

**None.** The manifest already named `7ec3f5b` at 0.2.16, so the slice ran on the current pin;
the version moved to `0.2.17` because the product bytes changed (`0.2.15` rides open PR #3470 and
`0.2.16` was the tree's delivered package).

### TDD (red first, hosted)

- **RED:** hosted run **50765224478** (head `f1b602f`): fmt `EXIT:0`, unit `EXIT:101` with
  `error[E0425]: cannot find function 'advancement_files' in this scope` at
  `src/runtime.rs:2929`; the e2e job skipped by the `needs: ladder` gate. Mirror:
  `ports/_shared/evidence/github-actions-probes/redstonepen/run-50765224478/`.
- Superseded red runs kept for the record (each a measured formatting gap, none a product
  verdict): **50750878028** (fmt: two `assert!` lines over rustfmt's call width),
  **50762492496** (fmt: one stray blank line from the test-only revert), **50775990724**
  (fmt: the method chain `event.files.push(...)` over `chain_width`).
- **GREEN:** hosted run **50790875583** (head `fd549d1`), the exact bytes in this tree.

### Hosted evidence (Tier G primary, GH backend)

Run **50790875583** on `AdLf0208/redstone_pen@test/github-actions-redstonepen`, dispatched by
the push of `gh-slice.sh prepare` (no `dispatch` call, so no `ROUTE_DECISION` line was printed by
an attempt; the route read afterwards is `ROUTE_BACKEND=github`,
`ROUTE_RATIONALE=GH queued: … GH core` 91 %).

| Check | Result (run 50790875583) |
|---|---|
| fmt | `EXIT:0` |
| unit | **81 passed**, 0 failed, `EXIT:0` (80 baseline + 1 advancement) |
| clippy `-D warnings` | `EXIT:0`, 0 warnings |
| package build (in-workflow, twice) | `BUILD1_SHA256 = BUILD2_SHA256`, `BUILD_CMP=identical`, `EXIT:0` |
| package check / fits | `CHECK_EXIT=0`, `FITS_EXIT=0` (`7ec3f5b  made for`) |
| native build | `EXIT:0` |
| e2e | `PASS` + `EXIT:0`; the advancement phase reads all three not done at baseline, grants the pen's and the display one after the pen craft, and the quill's after its own; every earlier family stays green |
| inverted SELFTEST leg | `SELFTEST_ADVANCEMENT: expecting the crafted pen advancement to be undone (selftest, must fail)` -> `FAIL: selftest: minecraft:recipes/redstone/craft_redstonepen is done` -> `EXIT:1` |

Visual: screenshots read-open 3 frame(s), sha256 898876387de87de6790415506c9c0233f4f27578fa79e665c50949d840005495, 8b24370a5deddbf91e2712b91c82f06b8e8ee9cd33fdce9b9771ea316030ea0d, 0f1cfc96bb31d70379676c2df4fa2c937d6a8c684c6aa7a4497af6135b264deb, verdict recorded, PNGs deleted

CI: backend=github (push-triggered by gh-slice.sh prepare; run 50790875583 on GitHub-hosted ubuntu-24.04; route read afterwards ROUTE_BACKEND=github); single backend: no other backend tried

The frames (from the `e2e-shots-50790875583` artifact) are the comparator rig with its probe
chat (redstone block 15, wire 13, obsidian/air 0), the crafting table at the pen recipe
(redstone block + feather, the pen in the result slot, the "New Recipe(s) Unlocked!" toast
and the baseline revoke reads in chat) and the crafting table at the repair (the pen and one
redstone, the repaired pen in the result slot). They agree with the parsed comparator
readbacks, `pen -> {... damage 184 ...}` and `pen repair (redstone) -> damage 199`. Verdict
text at `ports/_shared/evidence/redstonepen/visual-0.2.17.txt`; PNGs deleted, hashes kept in
`shots-50790875583/shots-manifest.txt`.

### Binding (offline cross-check; no hosted model-states export)

`python3 tools/check_binding.py --offline` -> `PASS: every state binds` (track 2304
states/50 variants/0 unbound, relay 12/12/0, inverted 12/12/0, pulse 24/24/0, bistable
24/24/0, bridge 768/384/0, no missing models). No block state changed in this slice.

### Delivered package (0.2.17)

`redstonepen.hmod` **112,169 B**, sha256
`9d33b7b1955bea0267cb62604dcba458b178efa271c3272f0b85802b07acedf3`, 101 entries, version
inside `0.2.17`, pin `7ec3f5b…`/`e59da90…`; built **twice** by the hosted workflow and deployed
by `gh-slice.sh mirror` from the `hmod-package-50790875583` artifact (`BUILD1_SHA256 =
BUILD2_SHA256 = PACKAGE_SHA256`, `BUILD_CMP=identical`, `CHECK_EXIT=0`, `FITS_EXIT=0` in
`package-manifest.txt`); `verify-sdk-package.py redstonepen` -> 1/1.

### Coverage

| jar family | Status |
|---|---|
| pen advancement (`craft_redstonepen`) | tested (granted by the pen craft, run 50790875583) |
| display advancement (`craft_redstonepen_first`) | tested (granted once a pen is in the inventory) |
| quill advancement (`craft_redstonequill`) | tested (granted by the quill craft) |
| every earlier family (pen, shapes, relays incl. bridge, support, states, recipes, loot, tags, comparator, wear, return, attack, quill, repair) | tested (same run, unchanged phases) |

### Changelog (0.2.17)

The jar's three advancement files are carried under their upstream `minecraft:recipes/redstone/…`
ids: the pen's and the quill's recipe-unlock advancements now name this port's recipes (and 26.3's
`recipes` condition field), and the quill display advancement keeps its icon, toast, hidden flag and
lang keys. Because a content file may not write `data/minecraft`, the code half contributes them
through `data_pack_files`. Crafting the pen grants its advancement and the display one, crafting
the quill grants the quill's, and a fresh player has none. Every earlier family is unchanged.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Family: **the pen recipe's upstream ingredients** (eight redstone blocks + feather), from the
0.2.16 coverage row *"upstream pen recipe ingredients (8 redstone blocks + feather) | not carried
(the port's simplified recipe, gap 8; the aspect is carried)"* and `Gaps and deviations` 8. Why it
fits `logic`: it is a content recipe change on the crafting kind the port already registered, no
new hook. In-game assertion: in a crafting table, eight redstone blocks + one feather craft one
`redstonepen:pen` at damage 184 (the `initial_durability` aspect unchanged), while seven blocks +
feather show no result; a `SELFTEST_PEN_RECIPE_INGREDIENTS=1` run inverts the result expectation so
it exits 1.

## Slice 23 (0.2.18): the pen recipe's upstream ingredients

**Class / tier:** `content` / `logic` (ledger). Approach from the pin's
`docs/modpacks.md`: carry-over for the recipe data plus one agent change for the matching rule
(moved into the pure runtime so it is unit-tested); no client or server half. Licence unchanged
(MIT, rank 0; local-only until publishing is approved).

Pin: `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110.

### Gate (quoted)

- Scoped goal: the notes tail at gate (`## Next slice` after 0.2.17): the pen recipe's upstream
  ingredients, from the 0.2.16 coverage row *"upstream pen recipe ingredients (8 redstone blocks
  + feather) | not carried (the port's simplified recipe, gap 8; the aspect is carried)"*.
- `python3 var/autopilot/licence-gate.py redstonepen` ->
  `redstonepen: MIT  status=ported -> dispatchable`, exit 0.
- `python3 var/autopilot/dispatch-gate.py redstonepen` ->
  `redstonepen: licence -> MIT: ok` /
  `redstonepen: registry -> OURS on main (status=ported): publish an Update, never an Add`,
  exit 0.
- Merge state: `gh pr list --repo horizon-rust/horizon-mods --state open --search "redstonepen
  in:title"` -> `3470  Update redstonepen 0.2.16  AdLf0208:submit/redstonepen-0.2.15  OPEN`; the
  `main` entry's newest record is `0.2.14` (then 0.2.8, 0.2.4, 0.2.3, 0.2.2). The tree's delivered
  package was `0.2.17` (unpublished), so **`0.2.18` is the next unused version**.
- Manifest before the slice: pin `7ec3f5b46c…`, version `0.2.17`, delivered `redstonepen.hmod`
  112,169 B sha256 `9d33b7b1…cedf3`.
- Ownership: `/api/session/active` named no other live session for this port at the gate.
- Jar inventory re-derived from
  `ports/_shared/licence-cache/redstonepen-1.21-neoforge-1.11.42.jar`:
  `data/redstonepen/recipe/pen_recipe.json` (579 B) is eight
  `minecraft:redstone_block` entries and one `minecraft:feather`, with
  `aspects.initial_durability` 72.

### What changed

- `data/redstonepen/recipe/pen.json`: upstream's eight redstone blocks + feather (was the
  simplified one redstone block + feather); the `initial_durability` aspect is unchanged.
- `src/runtime.rs`: `shapeless_matches(cells, ingredients)` - vanilla's shapeless rule over item
  ids (the exact multiset, order-free, one cell per ingredient, a cell counting once however big
  its stack) - and one test, written and run RED first.
- `src/support.rs`: `scan_craft` maps the grid's keys to the ids this kind carries and delegates to
  the runtime rule (the rule is no longer duplicated in the glue).
- `tools/craft_check.py`: the pen crafts from eight blocks + a feather; a seven-block + feather
  control expects no result; `SELFTEST_PEN_RECIPE_INGREDIENTS=1` inverts that control.
- `tools/e2e.sh`: the new env var, `SELFTEST=1` now aliases the newest family (this one), header.
- Version `0.2.18` (`horizon-mod.toml`, `Cargo.toml`); `README.md`, `CONTENT.md`, `RECEIPT.md`.

### Per-part verdicts

| Part | Verdict |
|---|---|
| upstream's pen recipe (8 blocks + feather) crafts the pen | tested (default e2e PASS, run 50821644535 attempt 2; the parsed `pen -> {... "damage":184, "max_damage":256 ...}`) |
| seven blocks + feather make nothing | tested (the control's empty result; inverted by `SELFTEST_PEN_RECIPE_INGREDIENTS=1` -> `EXIT:1`) |
| the crafted pen still starts at damage 184 | tested (unchanged assertion, same run) |
| the shapeless rule is exact, order-free and stack-size-blind | unit (`the_pens_craft_matches_eight_redstone_blocks_and_a_feather`) |
| the recipe still consumes the grid | tested (the check's "grid consumed" assertion) |

### TDD (red first, hosted)

- **RED:** hosted run **50811145962** (head `92bb398`): fmt `EXIT:0`, unit `EXIT:101` with
  `error[E0425]: cannot find function 'shapeless_matches' in this scope` at the new test; the e2e
  job skipped by the `needs: ladder` gate. Mirror:
  `ports/_shared/evidence/github-actions-probes/redstonepen/run-50811145962/`.
- Superseded red run: **50809895877** (fmt only: rustfmt broke the first `assert!` at its 60-char
  call width - a measured formatting gap, not a product verdict).
- **GREEN:** hosted run **50821644535** (head `17103cb`), the exact bytes in this tree.

### Hosted evidence (Tier G primary, GH backend)

Run **50821644535** on `AdLf0208/redstone_pen@test/github-actions-redstonepen`, push-triggered by
`gh-slice.sh prepare`. Route at dispatch: `ROUTE_BACKEND=github`, `ROUTE_RATIONALE=GH queued: …`
(Cloudflare platform-ineligible for slice kinds, Sengi credits-exhausted, Groundbox
quota-exhausted, CircleCI token invalid at the time).

| Check | Result (run 50821644535) |
|---|---|
| fmt | `EXIT:0` |
| unit | **82 passed**, 0 failed, `EXIT:0` (81 baseline + 1 shapeless test) |
| clippy `-D warnings` | `EXIT:0`, 0 warnings |
| package build (in-workflow, twice) | `BUILD1_SHA256 = BUILD2_SHA256 = c784064a…`, `BUILD_CMP=identical`, `EXIT:0` |
| package check / fits | `CHECK_EXIT=0` (`redstonepen 0.2.18 (native-mod, …)`), `FITS_EXIT=0` (`7ec3f5b  made for`) |
| native build | `EXIT:0` |
| e2e default | `PASS` + `EXIT:0` (attempt 2); the pen line reads "eight redstone blocks and a feather, damage 184 …; seven blocks make nothing"; every earlier family green |
| inverted SELFTEST leg | `SELFTEST_PEN_RECIPE_INGREDIENTS: expecting seven blocks to craft the pen (selftest, must fail)` -> `EXIT:1` |

The first e2e attempt failed in the pen-attack aim phase (`FAIL: cannot aim at 2,65,29 up`), a
phase this slice does not touch; the identical workflow rerun (attempt 2) was green, so it is
recorded as a harness aim flake, not a product result.

Visual: screenshots read-open 3 frame(s), sha256 27cb169465f837a169ca57f241344bbd0b052056ea92f8d906347f141fe6e9ab, b0b76188b3e2473d82a10d33e8b7a6e0d259ed5a5774b2524ac6195bddea5f38, e17426522af4cad611a50d2ef124377a8bf54a5fdfb851e031048ed736c16995, verdict recorded, PNGs deleted

CI: backend=github (push-triggered by gh-slice.sh prepare; run 50821644535 on GitHub-hosted ubuntu-24.04; route read ROUTE_BACKEND=github); single backend: no other backend tried

The frames (from `e2e-shots-50821644535`) are the comparator rig probe chat (redstone block 15,
wire 13, obsidian/air 0), the crafting table at the pen recipe (eight redstone blocks + feather,
the pen in the result slot, the "New Recipe(s) Unlocked!" toast) and the crafting table at the
repair (the pen + one redstone, the repaired pen in the result slot). They agree with the parsed
readbacks and `pen -> {... damage 184 ...}` / `pen repair (redstone) -> damage 199`. Verdict text:
`ports/_shared/evidence/redstonepen/visual-0.2.18.txt`; PNGs deleted, hashes kept in
`shots-50821644535/shots-manifest.txt`.

### Delivered package (0.2.18)

`redstonepen.hmod` **112,904 B**, sha256
`c784064ae5dfbae8b494fee76240c5e6544047c3e312ae2bff54ce6f875204e5`, version inside
`0.2.18`, pin `7ec3f5b…`/`e59da90…`; built **twice** by the hosted workflow and deployed by
`gh-slice.sh mirror` from the `hmod-package-50821644535` artifact (`BUILD1_SHA256 =
BUILD2_SHA256 = PACKAGE_SHA256`, `BUILD_CMP=identical`, `CHECK_EXIT=0`, `FITS_EXIT=0`);
`verify-sdk-package.py redstonepen` -> 1/1.

### Coverage

| jar family | Status |
|---|---|
| upstream pen recipe ingredients (8 redstone blocks + feather) | tested (default e2e, run 50821644535 attempt 2) |
| exact ingredient count (seven blocks -> no result) | tested (the control; inverted by `SELFTEST_PEN_RECIPE_INGREDIENTS` -> `EXIT:1`) |
| every earlier family (pen, shapes, relays incl. bridge, support, states, recipes, loot, tags, comparator, wear, return, attack, quill, repair, advancements) | tested (same run, unchanged phases) |

### Changelog (0.2.18)

The pen's recipe is upstream's again: eight redstone blocks and a feather instead of the earlier
simplified one redstone block. The grid match is vanilla's shapeless rule, now a pure
unit-tested `runtime::shapeless_matches` rather than glue-local loops, so seven blocks and a
feather provably make nothing. The crafted pen still starts at damage 184 from the recipe's
`aspects.initial_durability` 72, and every earlier family is unchanged.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

## Next slice (0.2.18 proposal, consumed by 0.2.19)

Family: **the relay recipe back** (`relay_recipe_back.json`: one bridge relay crafts one plain
relay), from the jar-inventory diff at this gate (the jar has
`data/redstonepen/recipe/relay_recipe_back.json`; the port carries 9 of the jar's recipe files and
this one is missing while its forward chain relay -> inverted -> bistable -> pulse -> bridge is
carried). Why it fits `logic`: one content recipe on the crafting kind the port already
registered, no new hook. In-game assertion: in a crafting table, one `redstonepen:bridge_relay`
crafts one `redstonepen:relay` (result id and count asserted, grid consumed), while one
`redstonepen:pulse_relay` - the bridge's own ingredient - shows no result; a
`SELFTEST_RELAY_BACK=1` run inverts the result expectation so it exits 1.

## Slice 24 (0.2.19): the relay recipe back

**Class / tier:** `content` / `logic` (ledger). Approach from the pin's
`docs/modpacks.md`: carry-over for the content (one recipe file) plus the port's
existing shapeless rule for its unit test; no new hook, no client or server half.
Licence unchanged (MIT, rank 0; local-only until publishing is approved).

Pin: `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110.

### Gate (quoted)

- Scoped goal: the notes tail at gate (`## Next slice (0.2.18 proposal, consumed
  by 0.2.19)`): the relay recipe back, from the jar-inventory diff
  (`data/redstonepen/recipe/relay_recipe_back.json` in the jar; the port carried
  9 of its recipe files while the forward chain relay -> inverted -> bistable ->
  pulse -> bridge was carried).
- `python3 var/autopilot/licence-gate.py redstonepen` ->
  `redstonepen: MIT  status=ported -> dispatchable`, exit 0.
- `python3 var/autopilot/dispatch-gate.py redstonepen` ->
  `redstonepen: licence -> MIT: ok` /
  `redstonepen: registry -> OURS on main (status=ported): publish an Update, never an Add`,
  exit 0.
- Merge state at the gate (2026-12-22):
  `gh pr list --repo horizon-rust/horizon-mods --state open --search "redstonepen in:title"`
  -> `3470  Update redstonepen 0.2.17  AdLf0208:submit/redstonepen-0.2.15  OPEN`;
  `gh pr view 3470` -> `state OPEN`, `mergedAt null`; the `main` entry's newest
  record is `0.2.14`. Nothing above `0.2.17` is published, so **`0.2.19` is unused**.
- Manifest at the gate: the dispatch brief recorded `0.2.19` while the delivered
  package was `0.2.18` (112,904 B `c784064a…204e5`): a prior partial run of this
  slice had already bumped the manifest and written the recipe, the test, the
  harness and the docs, but never deployed a package. This session is that run's
  respawn after a model rate-limit error; it verified `0.2.19` unused (above),
  kept the bump and completed the slice.
- Jar inventory re-derived from
  `ports/_shared/licence-cache/redstonepen-1.21-neoforge-1.11.42.jar`:
  `relay_recipe_back.json` is 187 B, `redstonepen:crafting_extended_shapeless`,
  `[{ "item": "redstonepen:bridge_relay" }]` -> `redstonepen:relay` x1.
- Ownership: this is the respawn of the one live session for this port (the prior
  one ended on a rate limit).

### What changed

- `data/redstonepen/recipe/relay_back.json` (new): one `redstonepen:bridge_relay`
  -> one `redstonepen:relay` as `minecraft:crafting_shapeless`.
- `src/runtime.rs`: the test
  `the_relay_back_recipe_converts_a_bridge_relay_into_a_plain_relay` - it reads
  the carried file and asserts its type, ingredient and result, and that
  `shapeless_matches` accepts a one-cell bridge grid while a pulse relay is a
  different item.
- `tools/craft_check.py`: the "bridge relay back" case (the bridge crafts a relay,
  the result is taken and the grid consumed) and the pulse differential;
  `SELFTEST_RELAY_BACK=1` inverts the expected relay to the bridge.
- `tools/e2e.sh`: `SELFTEST_RELAY_BACK` env, `SELFTEST=1` as its alias, the header
  and the PASS line.
- `horizon-mod.toml`/`Cargo.toml` `0.2.19`; `README.md`, `CONTENT.md` and
  `RECEIPT.md` describe these bytes.

### The reduction this slice makes (recorded, not a defect)

Upstream's file is `redstonepen:crafting_extended_shapeless` with an object
ingredient; this port carries it as vanilla `minecraft:crafting_shapeless` with
the item id, like the rest of the relay chain. The port's own extended kind is
pen-specific (its `assemble` returns a pen), so it cannot produce a relay; the
recipe has no `aspects`, so the conversion behaves exactly as upstream's (one
item in, the declared result out). The file is named `relay_back.json` (the
port's short-name convention: `pen_recipe.json` is `pen.json`).

### The brief's assertion, adapted to the delivered artefact

The brief said a pulse relay in the grid "shows no result". The artefact says
otherwise: the pulse relay is the bridge's own ingredient and the forward bridge
recipe is carried, so a pulse grid crafts the bridge. The differential asserts
that result (and that it is never a plain relay), which is the property the
brief's sentence meant to pin; a "no result" form would fail against the true
game.

### Per-part verdicts

| Part | Verdict |
|---|---|
| one bridge relay crafts one plain relay (id and count) | tested (e2e `bridge relay back -> {"count": 1, "item": "redstonepen:relay", "slot": 200}`, run 50855212846) |
| the grid is consumed | tested (craft_check takes the result and asserts the grid emptied) |
| the pulse relay never crafts a plain relay | tested (e2e `pulse relay (the bridge's own ingredient) -> {"count": 1, "item": "redstonepen:bridge_relay", "slot": 200}`) |
| the carried file is the port's recipe shape | unit (the test reads the file) |
| inversion of the result assertion | tested (`SELFTEST_RELAY_BACK=1` -> `EXIT:1`) |

### Re-cut verdict

**None.** The manifest already named `7ec3f5b` (from the 0.2.18 slice), so the
slice ran on the current pin; only the version changed (nothing above `0.2.17`
is published; `0.2.19` unused).

### TDD (red first, hosted)

- **RED:** hosted run **50851515267** (head `abdc4cd4`): fmt `EXIT:0`, unit
  `EXIT:101` with `error: couldn't read src/../data/redstonepen/recipe/relay_back.json:
  No such file or directory (os error 2)` at `src/runtime.rs:3001` (the new
  test's `include_str!`); the e2e job skipped by the `needs: ladder` gate.
  Mirror: `ports/_shared/evidence/github-actions-probes/redstonepen/run-50851515267/`.
- The prior session ended (model rate limit) right after preparing the next run.
  Run **50855212846** sat queued for half an hour (the local watcher recorded
  `QUEUE_STALL … age=1844s`), then executed and succeeded. On respawn I verified
  the live run state (`gh run view` -> success), the branch head (`02033a6e`,
  unchanged) and that the branch's copied subset equals this tree (the only diff
  is the documented `CLONE`/`PORT` harness adaptation in `tools/e2e.sh`).
- **GREEN:** hosted run **50855212846** (head `02033a6e`), the exact bytes in
  this tree.

### Hosted evidence (Tier G primary, GH backend)

Run **50855212846** on `AdLf0208/redstone_pen@test/github-actions-redstonepen`
(sha `02033a6e…`), push-triggered by `gh-slice.sh prepare`; no dispatch attempt
printed a `ROUTE_DECISION` for it. The route read afterwards (2026-12-22) is
`ROUTE_BACKEND=github`,
`ROUTE_RATIONALE=GH queued: GH queued backlog 23 >= 20; Cloudflare ineligible
(platform boundary: cannot run cargo ladder/Minecraft e2e); Sengi unavailable
(credits-exhausted); Groundbox unavailable (quota-exhausted); CircleCI token
invalid/suspended`.

| Check | Result (run 50855212846) |
|---|---|
| fmt | `EXIT:0` |
| unit | **83 passed**, 0 failed, `EXIT:0` (82 baseline + 1 relay-back) |
| clippy `-D warnings` | `EXIT:0`, 0 warnings |
| package build (in-workflow, twice) | `BUILD1_SHA256 = BUILD2_SHA256`, `BUILD_CMP=identical`, `EXIT:0` |
| package check / fits | `CHECK_EXIT=0`, `FITS_EXIT=0` (`7ec3f5b  made for`) |
| native build | `EXIT:0` |
| e2e | `PASS` + `EXIT:0`; the crafting phase reads `bridge relay back -> … relay` and the pulse differential `… bridge_relay`; every earlier family stays green |
| inverted SELFTEST leg | `SELFTEST_RELAY_BACK: expecting a bridge relay to craft a bridge (selftest, must fail)` -> `FAIL: bridge relay back: expected 1 redstonepen:bridge_relay, got {'count': 1, 'item': 'redstonepen:relay', 'slot': 200}` -> `EXIT:1` |

Visual: screenshots read-open 3 frame(s), sha256 9953e5ab99a9f244c180667a383f92683c83f8ee509e91ff389fb98a4bfb12ed, 3fd86d65c6592dd76bd522be9ffd222e0bb8283c5679d2f845296fd673dbb7b7, 62af4cc777cc6db9afc057ee045899906c3a17aed347f6d70f1127ee2e03e852, verdict recorded, PNGs deleted

CI: backend=github (push-triggered by gh-slice.sh prepare; run 50855212846 on GitHub-hosted ubuntu-24.04; route read afterwards ROUTE_BACKEND=github); single backend: no other backend tried

The frames (from `e2e-shots-50855212846`) are the comparator rig with its probe
chat (redstone block 15, wire 13, obsidian/air 0), the crafting table at the pen
recipe (eight redstone blocks + feather, the pen in the result slot, the
advancement-revoke chat and the "New Recipe(s) Unlocked!" toast) and the crafting
table at the repair (the pen + one redstone, the repaired pen in the result
slot). They agree with the parsed comparator readbacks, `pen -> {... damage 184
...}` and `pen repair (redstone) -> damage 199`. Verdict text at
`ports/_shared/evidence/redstonepen/visual-0.2.19.txt`; PNGs deleted, hashes kept
in `shots-50855212846/shots-manifest.txt`.

### Binding (offline cross-check; no hosted model-states export)

`python3 tools/check_binding.py --offline` -> `PASS: every state binds` (track
2304 states/50 variants/0 unbound, relay 12/12/0, inverted 12/12/0, pulse 24/24/0,
bistable 24/24/0, bridge 768/384/0, no missing models). A recipe does not change
block states.

### Delivered package (0.2.19)

`redstonepen.hmod` **113,504 B**, sha256
`ef650662306d84cae8f1f6036426a743c1906853b0b15cfc74585cc5f16e400c`, version
inside `0.2.19`, pin `7ec3f5b…`/`e59da90…`; built **twice** by the hosted
workflow and deployed by `gh-slice.sh mirror` from the `hmod-package-50855212846`
artifact (`BUILD1_SHA256 = BUILD2_SHA256 = PACKAGE_SHA256`,
`BUILD_CMP=identical`, `CHECK_EXIT=0`, `FITS_EXIT=0` in `package-manifest.txt`);
`verify-sdk-package.py redstonepen` -> 1/1.

### Coverage

| jar family | Status |
|---|---|
| relay recipe back (bridge -> plain relay) | tested (craft_check, run 50855212846) |
| the pulse relay differential (forward recipe only) | tested (same run) |
| every earlier family (pen, shapes, relays incl. bridge, support, states, recipes, loot, tags, comparator, wear, return, attack, quill, repair, advancements) | tested (same run, unchanged phases) |

### Changelog (0.2.19)

The relay chain closes both ways: a bridge relay converts back into a plain relay
(upstream's `relay_recipe_back.json`), carried as a one-item shapeless recipe like
the rest of the chain. The pulse relay, the bridge's own ingredient, still crafts
the bridge and never a plain relay. Every earlier family is unchanged.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Family: **the empty-hand remove** (upstream `RedstoneTrack.useWithoutItem`,
`RedstoneTrack.java:473-477`: a right-click with an empty hand runs the same
`modifySegments` remove as the sneak erase), from the upstream behaviour table's
*"Empty-hand remove"* row and the 0.2.19 coverage (not carried; the port has no
`block_use_without_item`). Why it fits `logic`: the pin stamps
`BlockPart::use_without_item`
(`ports/_shared/sdk/7ec3f5b/crates/horizon-mod-vocab/src/hooks/block_use_without_item.rs`),
and the port already has the erase write and the material return; no new content.
In-game assertion: with an empty hand, right-click a placed track and assert with
`ctl block` that the cell is air (a T narrows) and with `ctl inventory` that one
redstone dust arrived (upstream's `pushRedstone` gives the material to the player
when the held stack is not a pen), while an empty-hand click on stone leaves it
and gives nothing; a `SELFTEST_TRACK_HAND_REMOVE=1` run inverts the track
expectation so it exits 1.

## Slice 25 (0.2.20): the empty-hand remove

**Class / tier:** `content` / `logic` (ledger). Approach from the pin's
`docs/modpacks.md`: carry-over for the content (none changed) plus one agent
change for the behaviour (a new `BlockPart` method on the track); no client or
server half. Licence unchanged (MIT, rank 0; local-only until publishing is
approved).

Pin: `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110.

### Gate (quoted)

- Scoped goal: the notes tail at gate (`## Next slice`, the empty-hand remove
  from the upstream behaviour table's *"Empty-hand remove"* row:
  `RedstoneTrack.useWithoutItem`, `RedstoneTrack.java:473-477`).
- `python3 var/autopilot/licence-gate.py redstonepen` ->
  `redstonepen: MIT  status=ported -> dispatchable`, exit 0.
- `python3 var/autopilot/dispatch-gate.py redstonepen` ->
  `redstonepen: licence -> MIT: ok` /
  `redstonepen: registry -> OURS on main (status=ported): publish an Update, never an Add`,
  exit 0.
- Merge state at the gate: `gh pr list --repo horizon-rust/horizon-mods --state
  open --search "redstonepen in:title"` -> `3470  Update redstonepen 0.2.17
  AdLf0208:submit/redstonepen-0.2.15  OPEN`; `main`'s newest record 0.2.14 (the
  brief's reading). **While this slice ran, #3470 merged** (`mergedAt
  2026-12-22T02:13:47Z`, title now `Update redstonepen 0.2.19`): at the record,
  `main` carries 0.2.19 and no redstonepen PR is open. `0.2.20` was unused at
  both readings.
- Manifest at the gate: pin `7ec3f5b…`, version `0.2.19`, delivered
  `redstonepen.hmod` 113,504 B sha256 `ef650662…400c`.
- Per-part pin check: the pin stamps `BlockPart::use_without_item`
  (`ports/_shared/sdk/7ec3f5b/crates/horizon-mod-vocab/src/hooks/block_use_without_item.rs`;
  `UseWithoutItemEvent { state, click: &BlockClick }`). Nothing is
  `blocked(<symbol>)`.
- Ownership: this was the dispatched session for the port. A second session
  re-prepared the same shared tree once (commit `cb8bd81`, byte-identical to
  this slice apart from the documented `CLONE`/`PORT` harness adaptation); the
  in-flight run was adopted rather than racing it, and the final run below is
  this tree's bytes.

### What changed

- `src/runtime.rs`: `hand_remove(shape, face) -> (ClickAction, u32)` - an
  empty-hand click as upstream's remove: `Refuse` and no dust when the clicked
  face carries no wire (`material_use` stays 0), otherwise the erase gesture's
  action (T/cross lose the clicked arm, a two-arm track goes whole - the
  one-arm stub is still not carried) and its returned material. The test
  `an_empty_hand_removes_only_the_clicked_arm_and_returns_its_material`
  (exact values for T, T->corner, cross->T, straight, corner and a non-arm
  face).
- `src/support.rs`: `TrackPart`, a `BlockPart` attached to the track only
  (the relays have no such gesture upstream), with `use_without_item`;
  `empty_hand_remove` (the same narrow/erase writes and neighbour queuing as
  the sneak erase, `mark_track` on a narrow, `mark_around_at` always);
  `give_remove_return` (upstream's `pushRedstone` with the empty stack: dust in
  the inventory, nothing in creative). The hook is also offered while an item
  is held (the block's `useItemOn` asked for the empty-hand method), so it acts
  only when `event.click.stack` is `None` - otherwise the pen's own `use_on`
  would never run (measured: RED run 50937599133 failed the pen-extend phase
  with the guard missing).
- `tools/e2e.sh`: the empty-hand phase in survival (a T narrows and returns
  one dust, a straight track is removed and returns one dust, a stone support
  is left and gives nothing, each asserted from the click's own report and the
  cell read), `SELFTEST_TRACK_HAND_REMOVE=1` (`SELFTEST=1` is its alias now),
  the header and the PASS line. Harness hardening found on the way: the
  launch's `kill @e[...]` now also runs in the End (the dragon had survived it
  and killed the player in a survival phase, run 50963337109), and
  `pen_draw_at` prints the real aim error and retries once after settling
  instead of hiding it.
- `horizon-mod.toml`/`Cargo.toml` `0.2.20`; `README.md` describes the gesture.

### Per-part verdicts

| Part | Verdict |
|---|---|
| empty-hand click narrows a T and returns one dust | tested (e2e `the T narrowed and returned dust: 0 -> 1`, run 50970058137) |
| empty-hand click removes a two-arm track and returns its dust | tested (e2e `the straight track was removed and returned dust: 0 -> 1`) |
| a click on a non-track support changes nothing and gives nothing | tested (e2e stone control: the click's report, the cell read and the dust count) |
| a click on a face with no wire removes nothing | tested (unit only; the port's state has no bulk connector) |
| the pen's click still runs while an item is held | tested (every earlier pen phase of the same run; the missing guard was the 50937599133 failure) |
| inversion of the track expectation | tested (`SELFTEST_TRACK_HAND_REMOVE` -> `EXIT:1`) |

### Re-cut verdict

**None.** The manifest already named `7ec3f5b`, so the slice ran on the
current pin; the version moved to `0.2.20` because `0.2.19` was carried by
PR #3470 (which then merged).

### TDD (red first, hosted)

- **RED:** hosted run **50934300080** (head `c6a2a6c`): fmt `EXIT:0`, unit
  `EXIT:101` with six `error[E0425]: cannot find function 'hand_remove' in this
  scope` at the new test; the e2e job skipped by the `needs: ladder` gate.
  Mirror: `ports/_shared/evidence/github-actions-probes/redstonepen/run-50934300080/`.
- Runs kept for the corrections: **50937599133** (e2e failed the pen-extend
  phase: the hook ran with the pen held; guard added), **50943593603** (the
  straight-track case: the refunded dust landed in the selected slot, so the
  next click held it; clear between sub-cases), **50952869675** and
  **50957690086** (the stone control's captured reply included the `wait`
  line), **50963337109** (the dragon killed the player in the quill phase),
  **50966306896** (a marginal up-face aim with its error hidden).
- **GREEN:** hosted run **50970058137** (head `52c2b50`), the exact bytes in
  this tree.

### Hosted evidence (Tier G primary, GH backend)

Run **50970058137** on `AdLf0208/redstone_pen@test/github-actions-redstonepen`
(sha `52c2b50cc4fffc2c4821328034f6e378cb1cd631`), push-triggered by
`gh-slice.sh prepare`; single backend GitHub Actions, no other backend tried.

| Check | Result (run 50970058137) |
|---|---|
| fmt | `EXIT:0` |
| unit | **84 passed**, 0 failed, `EXIT:0` (83 baseline + 1 hand-remove) |
| clippy `-D warnings` | `EXIT:0`, 0 warnings |
| package build (in-workflow, twice) | `BUILD1_SHA256 = BUILD2_SHA256`, `BUILD_CMP=identical`, `EXIT:0` |
| package check / fits | `CHECK_EXIT=0`, `FITS_EXIT=0` (`7ec3f5b  made for`) |
| native build | `EXIT:0` |
| e2e | `PASS` + `EXIT:0`; the empty-hand phase reads the T narrowed to `axis=x,bend=none` with dust `0 -> 1`, the straight track removed with dust `0 -> 1`, and the stone control unchanged with no dust; every earlier family stays green |
| inverted SELFTEST leg | `SELFTEST_TRACK_HAND_REMOVE: expecting the T to keep its clicked arm (selftest, must fail)` -> `FAIL: expected state at 40,64,22 to contain bend=south_west_east, got 'redstonepen:track[axis=x,bend=none,power=0]'` -> `EXIT:1` |

Visual: screenshots read-open 4 frame(s), sha256 b904d76dc3a9b7db6b2ec90aca973c15b7e270e73d141b0171911a3b39d8ef20, 4cf381a038568323e0510737afd3dc6bef82b0a49ee492092ba05c91a09088c9, 58669b8fd7ec3303d777486ee33a1aaa38172847852fe53e3776568fae8f7e65, 540da8d9a6d7df679f62c6f873976a6556fde85a6accf9c145bd8b4e575aa223, verdict recorded, PNGs deleted

CI: backend=github (push-triggered by gh-slice.sh prepare; run 50970058137 on GitHub-hosted ubuntu-24.04); single backend: no other backend tried

The frames (`e2e-shots-50970058137`) are the comparator rig's probe chat
(redstone block 15, wire 13, obsidian/air 0), the survival HUD after the T
narrow (one redstone dust in the hotbar, a red track element at the crosshair)
and the crafting table at the pen recipe and at the repair. They agree with the
parsed readbacks; the verdict text is
`ports/_shared/evidence/redstonepen/visual-0.2.20.txt`, the hashes stay in
`shots-50970058137/shots-manifest.txt`.

### Delivered package (0.2.20)

`redstonepen.hmod` **115,264 B**, sha256
`4b4e682ec95ac299dc3970ad874e0f43b77b0aecb382f92b9dca754c776ac77e`, version
inside `0.2.20`, pin `7ec3f5b…`/`e59da90…`; built **twice** by the hosted
workflow and deployed by `gh-slice.sh mirror` from the `hmod-package-50970058137`
artifact (`BUILD1_SHA256 = BUILD2_SHA256 = PACKAGE_SHA256`,
`BUILD_CMP=identical`, `CHECK_EXIT=0`, `FITS_EXIT=0` in `package-manifest.txt`);
`verify-sdk-package.py redstonepen` -> 1/1.

### Coverage

| jar family | Status |
|---|---|
| empty-hand remove (`useWithoutItem`): narrow a T/cross, remove a cell, return the material as dust | tested (run 50970058137; unit + e2e) |
| empty-hand click on a non-track block | tested (stone control) |
| every earlier family (pen, shapes, relays incl. bridge, support, states, recipes, loot, tags, comparator, wear, return, attack, quill, repair, advancements) | tested (same run, unchanged phases) |

### Changelog (0.2.20)

An empty-hand right click on a track now removes it, as upstream's
`useWithoutItem` does: a T or cross drops the clicked arm, a two-arm track is
removed, and the material arrives in the player's inventory as redstone dust
(upstream's `pushRedstone` with the empty stack; creative gets none). A click on
a face that carries no wire removes nothing, and a click on any other block is
untouched. The pen's click is unchanged while an item is held.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Family: **the one-arm track stub** (upstream leaves the block with one wire when one of its two segments is removed: `modifySegments` only clears `state_flags_` when `getWireFlags()==0`, `RedstoneTrack.java:875-885`, while this port removes the whole cell - recorded in `Gaps and deviations` 3 and 1). Why it fits `logic`: it is six bend values (`south`, `north`, ... one per face direction) added to the existing state model, plus the narrow path in `hand_remove`/`erase_action`/`pen_attack`; no new hook. In-game assertion: with an empty hand, click one arm of a straight track and assert with `ctl block` that it is a one-arm stub (`bend=south` at `axis` unchanged) and with `ctl inventory` that one dust arrived; a second click removes it (one more dust); a `SELFTEST_TRACK_HAND_REMOVE=1` run still inverts the T expectation so it exits 1.

## Slice 26 (0.2.21): the one-arm track stub

**Class / tier:** `content` / `logic` (ledger). Approach from the pin's
`docs/modpacks.md`: carry-over for the content (six bend values, six models, six
blockstate variants, the regenerated shape table) plus one agent change for the
behaviour (the one-arm net and the narrow path in `hand_remove`/`erase_action`/
`pen_attack`); no client or server half. Licence unchanged (MIT, rank 0;
local-only until publishing is approved).

Pin: `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110.

### Gate (quoted)

- Scoped goal: the notes tail at gate (`## Next slice`): the one-arm track stub,
  from `Gaps and deviations` 1 and 3 and upstream `RedstoneTrack.modifySegments`
  (`:857-885`): the block is kept while `getWireFlags() != 0`.
- `python3 var/autopilot/licence-gate.py redstonepen` ->
  `redstonepen: MIT  status=ported -> dispatchable`, exit 0.
- `python3 var/autopilot/dispatch-gate.py redstonepen` ->
  `redstonepen: licence -> MIT: ok` /
  `redstonepen: registry -> OURS on main (status=ported): publish an Update, never an Add`,
  exit 0.
- Merge state at the gate: `gh pr list --repo horizon-rust/horizon-mods --state open
  --search "redstonepen in:title"` -> no open PR; the `main` entry's newest record is
  `0.2.19` (PR #3470 merged). The port's delivered package was `0.2.20` (115,264 B
  `4b4e682e…`), already queued for publication by the orchestrator, so **`0.2.21` is
  the next unused version**; the queued 0.2.20 snapshot and changelog were not touched.
- Manifest at the gate: pin `7ec3f5b…`, version `0.2.20`, delivered
  `redstonepen.hmod` 115,264 B sha256 `4b4e682e…c77e`.
- The on-disk brief `var/migration/brief-slice-redstonepen-topup.md` still scopes the
  0.2.20 empty-hand remove (already delivered); the dispatch and the notes tail scope
  this slice, and the re-derivation below is what was executed.

### Upstream re-read at the gate (`RedstoneTrack.modifySegments`, clone `f8a37d5…`)

- `modifySegments` (`:826-931`) removes a set wire bit with `state_flags_ &= ~flip_mask;
  material_use -= 1` (`:863`), drops a left-over unconnected bulk connector (`:866-870`)
  and only `if(getWireFlags()==0)` clears the whole state and returns the rest of the
  dust (`:871-873`). `TrackBlock.modifySegments` (`:551-587`) replaces the block with
  air only when `te.getWireFlags()==0`; otherwise it keeps it and updates power and
  neighbours (`:573-579`).
- So removing one segment of a two-segment net leaves a one-wire block: the one-arm
  stub. The port removed the whole cell because its state had no one-arm shape.

### What changed

- `src/runtime.rs`: `Arity::One`, `Shape::single(dir)`, `ONE_ARM_NAMES` (six names,
  one per face: `down`, `up`, `north`, `south`, `west`, `east`), `bend_name`/
  `from_bend` know them, `from_arms` builds a stub, `material_value` gives a stub one
  (it is one wire; no click builds it), and `returned_material` for a narrow is one per
  dropped arm. Two tests written and run RED first, and the tests that pinned the old
  "no stub" reduction updated (`an_empty_hand_removes_only_the_clicked_arm_and_returns_its_material`,
  `the_state_model_stays_bounded`, `erasing_a_track_hands_its_material_back`,
  `a_sneak_click_erases_a_wired_track_without_cutting_its_neighbours`,
  `a_pen_left_click_removes_a_track_or_a_wire_and_refuses_anything_else`).
- Content: `data/redstonepen/horizon/block/track.json` bend 48 -> **54** values,
  `tools/gen_track_shapes.py` regenerated `shapes`/`collision_shapes` 144 -> **162**
  entries (54 bends x 3 axes); `assets/redstonepen/blockstates/track.json` 50 -> **56**
  variants; six new models `track_{down,up,north,south,west,east}.json` (one half-bar
  to the arm). The declared state set is 3 axes x 54 bends x 16 power = **2592**.
- Harness `tools/e2e.sh`: the empty-hand phase now proves the stub (a straight track
  clicked on its north arm reads `axis=z,bend=south`, returns one dust, and the next
  click removes it for one more); the pen's left-click phase narrows then removes; the
  sneak-erase return phase narrows the drawn track to its stub, repairs the pen to 0,
  then erases the stub for one dust; a 288-state one-arm sweep (6 bends x 3 axes x 16
  power); `SELFTEST_TRACK_HAND_REMOVE=1` still inverts the T expectation; header and
  PASS line.
- `horizon-mod.toml`/`Cargo.toml` `0.2.21`; `README.md` describes the stub.

### Per-part verdicts

| Part | Verdict |
|---|---|
| a one-arm stub is named by its arm and round-trips (six values) | tested (unit; the 288-state in-game sweep) |
| an empty-hand click on a two-arm track leaves the stub and returns one dust | tested (e2e `the straight track narrowed to a stub and returned dust: 0 -> 1`) |
| a second click removes the stub and returns one more dust | tested (e2e `the stub was removed and returned dust: 1 -> 2`) |
| the pen's left click narrows then removes | tested (e2e `the stub was removed by a second dig`) |
| the sneak erase of a drawn track narrows, repairs the pen, then erases the stub | tested (e2e `the stub was erased and returned dust: 0 -> 1`) |
| all 288 one-arm states accepted in game | tested (the sweep; every state matches exactly one blockstate variant offline too) |
| offline binding of the 2592 declared track states | `tools/check_binding.py --offline` PASS (2592 states / 56 variants / 0 unbound, no missing models) |

### Recorded deviations

- **The material economy.** A stub is one wire and returns one, so a drawn
  straight (one click, one point of charge) returns two across its two-step removal.
  Upstream charges the same straight two (one per wire) and breaks even; the port's
  one-click charge is the older documented reduction, and the return now follows the
  wire count. No sequence can profit from a T or cross (they still break even).
- **A fill's reads lag a few ticks.** `ctl fill` reported `{"count":2520,"ok":true}`
  yet `ctl block` in some of the filled chunks answered air on the first read and
  stone on the next (run 50989094771's probe). The harness re-reads before standing
  on a filled platform; it is a read-visibility race, not a lost write.

### Re-cut verdict

**None.** The manifest already named `7ec3f5b`, so the slice ran on the current pin;
only the version moved to `0.2.21` (`0.2.20` is queued for publication).

### TDD (red first, hosted)

- **RED:** hosted run **50978706081** (head `4978f93`): fmt `EXIT:0`, unit
  `EXIT:101` with **84 passed; 2 failed** - exactly the two new tests,
  `a_one_arm_stub_names_its_arm` and
  `an_empty_hand_narrows_a_straight_track_to_its_stub_before_removing_it`, both
  panicking at the missing one-arm parse of `Shape::from_bend`. Mirror:
  `ports/_shared/evidence/github-actions-probes/redstonepen/run-50978706081/`.
- Superseded fmt-red run: **50976803624** (the new assert lines needed the
  multi-line form).
- Runs kept for the record: **50981814449** (the one-arm sweep readback: the platform
  was filled from far away and read air), **50983896623** (the diagnostic: the player
  fell from y=78 into the void and died - `player {"position":[35.5,-313.07,300.5],
  "health":0.0}` - the fill into those chunks had not landed), **50986151326** (the
  platform readback at the first read was air though the fill reported ok), and
  **50989094771** (the pen-return phase still expected the drawn track to be erased
  in one click; with the stub the first click narrows it).
- **GREEN:** hosted run **50991583288** (head `56f61f5`), the exact bytes in this
  tree (README included in the package).

### Hosted evidence (Tier G primary, GH backend)

Run **50991583288** on `AdLf0208/redstone_pen@test/github-actions-redstonepen`
(sha `56f61f5c278a99e0932d49513ac50d958d6ed715`), push-triggered by
`gh-slice.sh prepare`; the route read after the run is
`ROUTE_BACKEND=github`, `ROUTE_KIND=full`, `ROUTE_RUNNER_LABEL=ubuntu-24.04`
(`ROUTE_RATIONALE=availability-aware least-utilization … selected github via
lowest active/max 19/20 among eligible`).

| Check | Result (run 50991583288) |
|---|---|
| fmt | `EXIT:0` |
| unit | **86 passed**, 0 failed, `EXIT:0` (84 baseline + 2 stub) |
| clippy `-D warnings` | `EXIT:0`, 0 warnings |
| package build (in-workflow, twice) | `BUILD1_SHA256 = BUILD2_SHA256`, `BUILD_CMP=identical`, `EXIT:0` |
| package check / fits | `CHECK_EXIT=0`, `FITS_EXIT=0` (`7ec3f5b  made for`) |
| native build | `EXIT:0` |
| e2e | `PASS` + `EXIT:0`; `48 straight + 288 one-arm + 192 corner + 320 T + 240 cross track + 72 relay + 768 bridge states accepted`, the stub sequence reads `bend=south` then air with `0 -> 1` and `1 -> 2` dust, and every earlier family stays green |
| inverted SELFTEST leg | `SELFTEST_TRACK_HAND_REMOVE: expecting the T to keep its clicked arm (selftest, must fail)` -> `FAIL: expected state at 40,64,22 to contain bend=south_west_east, got 'redstonepen:track[axis=x,bend=none,power=0]'` -> `EXIT:1` |

Visual: screenshots read-open 4 frame(s), sha256 03a0853cdc0199e1c727deec61ffd927c93d81e575cd6f7fe7f33a39f4215f59, 258577f7b7c422d7a299f5ee46c58969e989579ebd48dec6f68b10435586db86, a29c41861e493a720dd329ebdcf698e261619158e6c9c18ba7916a2e885ec558, 7bd4d385fb98d06ef46288c4b756d23039ff7dbdb157ebf7b478d175e85e7fa8, verdict recorded, PNGs deleted

CI: backend=github (push-triggered by gh-slice.sh prepare; run 50991583288 on GitHub-hosted ubuntu-24.04, route read after the run ROUTE_BACKEND=github ROUTE_KIND=full); single backend: no other backend tried

The frames (`e2e-shots-50991583288`) are the comparator rig with its probe chat
(redstone block 15, powered wire 13, air/obsidian 0), the survival HUD after the T
narrow (one redstone dust in the hotbar), and the crafting table at the pen recipe
and at the repair (the pen + one redstone). They agree with the parsed readbacks;
the verdict text is `ports/_shared/evidence/redstonepen/visual-0.2.21.txt`, the
hashes stay in `shots-50991583288/shots-manifest.txt`.

### Delivered package (0.2.21)

`redstonepen.hmod` **119,038 B**, sha256
`aba3d814157b84647ce3c92f6a6d9646f8d260e3a33acdaab0dc67dcdd75f148`, version inside
`0.2.21`, pin `7ec3f5b…`/`e59da90…`; built **twice** by the hosted workflow and
deployed by `gh-slice.sh mirror` from the `hmod-package-50991583288` artifact
(`BUILD1_SHA256 = BUILD2_SHA256 = PACKAGE_SHA256`, `BUILD_CMP=identical`,
`CHECK_EXIT=0`, `FITS_EXIT=0` in `package-manifest.txt`).

### Coverage

| jar family | Status |
|---|---|
| one-arm stub: six bends, narrow path in the empty hand, pen attack and sneak erase | tested (run 50991583288; unit + e2e + 288-state sweep) |
| one-arm state declaration + blockstate binding | tested (in-game sweep; offline binding 2592/56/0) |
| every earlier family (pen, shapes, relays incl. bridge, support, states, recipes, loot, tags, comparator, wear, return, attack, quill, repair, advancements) | tested (same run, unchanged phases) |
| multiple wire segments per face / per-face element narrowing | not expressible in one block state (unchanged reduction) |
| bridge relay's per-side direct read; custom renderer; control box/gauge/lever | unchanged gaps in "Gaps and deviations" |

### Changelog (0.2.21)

Removing one arm of a track now keeps the block with its remaining wire, as
upstream's segment bookkeeping does: a straight track narrows to a one-arm stub
(six bend values, one per face) and only the next removal clears the cell. The
empty hand, the pen's sneak erase and the pen's left click all narrow first, and
each removed arm hands its material back. 2592 track states are declared and
bound.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Family: **the pen's draw charge per added wire**, from the economy seam this
slice recorded (*"a drawn straight (one click, one point of charge) returns two
across its two-step removal; upstream charges the same straight two"*) and
`Gaps and deviations` 5. Why it fits `logic`: the existing click path and
`pen_wear`/`debit_draw`, no new hook - the charge becomes upstream's
`material_use` per set wire bit (`hasEnoughRedstone(used_stack, material_use+1)`
in `RedstoneTrack.java:879-884`) instead of one per click. In-game assertion: in
survival at a fresh pen, drawing a straight track spends 2 damage (a corner
drawn in one gesture also 2, a widen 1) and erasing it returns exactly 2 across
the stub's two steps, read with `ctl inventory` `damage`; a `SELFTEST_DRAW_COST=1`
run inverts one expectation so it exits 1.

## Slice 27 (0.2.22): the pen's draw charge per added wire

**Class / tier:** `content` / `logic` (ledger). Approach from the pin's
`docs/modpacks.md`: carry-over for the content (none changed) plus one agent change for
the economy (the charge and the material value become per wire, upstream's `material_use`
unit); no client or server half. Licence unchanged (MIT, rank 0; local-only until
publishing is approved).

Pin: `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110.

### Gate (quoted)

- Scoped goal: the notes tail at gate (`## Next slice`): the pen's draw charge per added
  wire, from the 0.2.21 economy seam (*"a drawn straight (one click, one point of charge)
  returns two across its two-step removal; upstream charges the same straight two"*) and
  `Gaps and deviations` 5.
- `python3 var/autopilot/licence-gate.py redstonepen` ->
  `redstonepen: MIT  status=ported -> dispatchable`, exit 0.
- `python3 var/autopilot/dispatch-gate.py redstonepen` ->
  `redstonepen: licence -> MIT: ok` /
  `redstonepen: registry -> OURS on main (status=ported): publish an Update, never an Add`,
  exit 0.
- Merge state at the gate: the `main` entry's newest record is `0.2.19`; PR **#3586**
  (`Update redstonepen 0.2.20`, OPEN) carries 0.2.20; the port's delivered package was
  **0.2.21** (119,038 B `aba3d814…`), already queued for publication by the orchestrator
  (its 0.2.21 snapshot and changelog were not touched). So **`0.2.22` is the next unused
  version**.
- Manifest at the gate: pin `7ec3f5b46c…`, version `0.2.21`, delivered
  `redstonepen.hmod` 119,038 B sha256 `aba3d814157b84647ce3c92f6a6d9646f8d260e3a33acdaab0dc67dcdd75f148`.
- The on-disk brief `var/migration/brief-slice-redstonepen-topup.md` still scopes the
  0.2.20 empty-hand remove (already delivered); the dispatch and the notes tail scope this
  slice, and the re-derivation below is what was executed.

### Upstream re-read at the gate (`RedstoneTrack.modifySegments`, clone `f8a37d5…`)

- The add loop (`RedstoneTrack.java:876-884`): for each bit of `flip_mask` not already
  set, `if(!RedstonePenItem.hasEnoughRedstone(used_stack, material_use+1, player)) break;`
  then `state_flags_ |= mask; material_use += 1;`. So `material_use` is the number of
  **newly set wire bits** of the click, and each bit is checked against the pen's
  remaining capacity before it is set.
- `TrackBlock.modifySegments` (`:551-587`) hands the delta to
  `RedstonePenItem.popRedstone(stack, redstone_use, player, hand)` (`:581`).
- `hasEnoughRedstone` (`RedstonePenItem.java:304-315`) is `damage < max - amount` for a
  damageable pen (the 0.2.9 corrected reading below), or a dust extract for a pen without
  a maximum; `popRedstone` (`:276-301`) adds the amount to the damage and empties the hand
  at the maximum.

### What changed

- `src/runtime.rs`: `added_wires(before, after)` (the arm-count growth: a fresh draw or
  an extend writes a straight, 2; a bend rewires, 0; a widen 1; a narrow 0);
  `draw_charge(creative, available, amount)` (one per wire, refused whole when short);
  `pen_can_pay(damage, max, amount)` (the amount fits the remaining durability, the exact
  maximum included); `pen_wear(damage, max, amount)`; `material_value` is the arm count,
  i.e. one per wire (a straight/corner 2, a T 3, a cross 4, a stub 1), so the return
  matches the charge. Three tests rewritten/extended and one renamed, all run RED first.
- `src/support.rs`: `pen_click` computes the added wires of each gesture
  (`added_wires` for the fresh draw, the extend, the bend/widen/narrow), `can_draw` and
  `debit_draw` take the amount, and the dust fallback charges it (`dust_pays`).
- Harness `tools/e2e.sh`: the wear phase now reads a straight draw at damage **2**, a
  bend at **2** (no extra), a widen at **3** (+1), the 254 pen breaking on the draw that
  reaches its maximum (the track lands, the hand empties), the two-step sneak erase
  repairing exactly **2** (2 -> 1 -> 0, no dust minted), the setblock straight returning
  **two** dust, the quill spending **two** dust (2 -> 0), and `SELFTEST_DRAW_COST=1`
  (`SELFTEST=1` is its alias now; `SELFTEST_PEN_WEAR` keeps its own name); the PASS line.
- `horizon-mod.toml`/`Cargo.toml` `0.2.22`; `README.md` describes the per-wire charge.

### The reduction this slice makes (recorded, not a defect)

Upstream checks and charges each bit inside the add loop: a bit the pen cannot pay for is
skipped (`break`) and the click may add only a part of its wires. This port writes the
whole shape in one atomic state write, so it needs the whole amount up front and refuses
the click otherwise (no write). The maximum is spendable exactly (the 0.2.9 corrected
behaviour) and never overspent: `pen_can_pay(255, 256, 2)` is false while
`pen_can_pay(255, 256, 1)` is true.

### Per-part verdicts

| Part | Verdict |
|---|---|
| a fresh straight draw adds two wires and spends two points | tested (e2e `damage 2, durability_left 254`, run 51008476329) |
| a bend rewires the same two wires and spends nothing | tested (e2e bend: damage still 2) |
| a widen adds one wire and spends one point | tested (e2e widen: damage 3) |
| the draw reaching the maximum breaks the pen and still lands | tested (e2e 254 -> broken, the track at 6,65,26 exists, `.held` null) |
| the two-step erase returns exactly two (repair first) | tested (e2e 2 -> 1 -> 0, no dust minted) |
| a cell's material value is its wire count | unit (`erasing_a_track_hands_its_material_back`: straight/corner 2, T 3, cross 4) |
| the quill pays two dust for a straight (no maximum) | tested (e2e 2 -> 0) |
| a click that cannot pay for all its wires draws nothing | unit (`draw_charge`/`pen_can_pay`); not a separate rig |
| inversion of the per-wire charge | tested (`SELFTEST_DRAW_COST=1` -> `EXIT:1`) |

### Re-cut verdict

**None.** The manifest already named `7ec3f5b`, so the slice ran on the current pin; the
version moved to `0.2.22` because the product bytes changed (`0.2.20` rides PR #3586 and
`0.2.21` is queued).

### TDD (red first, hosted)

- **RED:** hosted run **51007135269**: fmt `EXIT:0`, unit `EXIT:101` with
  **81 passed; 5 failed** - exactly the new/updated economy tests
  (`a_draw_is_charged_per_added_wire`,
  `a_draw_wears_the_pen_by_its_wires_and_the_last_wire_breaks_it`,
  `a_quill_is_a_pen_family_item_with_the_dust_economy`,
  `a_pen_left_click_removes_a_track_or_a_wire_and_refuses_anything_else`,
  `erasing_a_track_hands_its_material_back`); the e2e job skipped by the `needs: ladder`
  gate. Mirror:
  `ports/_shared/evidence/github-actions-probes/redstonepen/run-51007135269/`.
- Superseded red runs kept for the record (each a measured formatting or expectation
  gap, none a product verdict): **50999675711** and **51001477579** (fmt-red on the new
  assert lines and the import list), **51002342444** (unit red on the two old
  attack-table refunds, 1 -> the per-wire 2).
- **GREEN:** hosted run **51008476329**, the exact bytes in this tree.

### Hosted evidence (Tier G primary, GH backend)

Run **51008476329** on `AdLf0208/redstone_pen@test/github-actions-redstonepen`,
push-triggered by `gh-slice.sh prepare`; single backend GitHub Actions, no other backend
tried.

| Check | Result (run 51008476329) |
|---|---|
| fmt | `EXIT:0` |
| unit | **86 passed**, 0 failed, `EXIT:0` |
| clippy `-D warnings` | `EXIT:0`, 0 warnings |
| package build (in-workflow, twice) | `BUILD1_SHA256 = BUILD2_SHA256`, `BUILD_CMP=identical`, `EXIT:0` |
| package check / fits | `CHECK_EXIT=0`, `FITS_EXIT=0` (`7ec3f5b  made for`) |
| native build | `native-7ec3f5b-768e91543b00 built and selected for its instance.`, `EXIT:0` |
| e2e | `PASS` + `EXIT:0`; `pen after one straight draw: … damage 2, durability_left 254`, `a bend spent nothing: … damage 2`, `a widen spent one: … damage 3`, `the pen broke at its maximum: null`, `pen after the stub step: … damage 1`, `the stub was erased and repaired the last point: damage 0, dust 0`, `the setblock track returned dust: 0 -> 2`, `the quill spent two dust: 2 -> 0`; every earlier family stays green |
| inverted SELFTEST leg | `SELFTEST_DRAW_COST: expecting the straight draw to spend one point (selftest, must fail)` -> `FAIL: expected the pen damage 1 after a straight draw, got 2` -> `EXIT:1` |

Visual: screenshots read-open 4 frame(s), sha256 1984741bd96a5283a7f45d26e38e97b9a1da99aded6d1b0f577be4151b31eb70, d88a244bf3670823a627730b6ba1685e0bb224a42b4e38f3cd99f03b818c82a4, dc32c8d5e06a4b1c790dcac7f5e6e34040bac44ccf515308fa400d1fa8f5e446, 749e98130ad346c246d17b783de50021d80f5e7cdc3edd3f2585869c9cdd7c75, verdict recorded, PNGs deleted

CI: backend=github (push-triggered by gh-slice.sh prepare; run 51008476329 on GitHub-hosted ubuntu-24.04); single backend: no other backend tried

The frames (`e2e-shots-51008476329`) are the comparator rig's probe chat
(redstone block 15, powered wire 13, air/obsidian 0), the survival HUD after the T
narrow (one redstone dust in the hotbar) and the crafting table at the pen recipe and at
the repair. They agree with the parsed readbacks; the verdict text is
`ports/_shared/evidence/redstonepen/visual-0.2.22.txt`, the hashes stay in
`shots-51008476329/shots-manifest.txt`.

### Binding (offline cross-check; no hosted model-states export)

`python3 tools/check_binding.py --offline` -> `PASS: every state binds` (track 2304
states/50 variants/0 unbound, relay 12/12/0, inverted 12/12/0, pulse 24/24/0, bistable
24/24/0, bridge 768/384/0, no missing models). No block state changed in this slice.

### Delivered package (0.2.22)

`redstonepen.hmod` **119,543 B**, sha256
`8be77e556713bf0016bb3bbb62df2ebe50e7599d84d33589d912517333732f86`, version inside
`0.2.22`, pin `7ec3f5b…`/`e59da90…`; built **twice** by the hosted workflow and deployed
by `gh-slice.sh mirror` from the `hmod-package-51008476329` artifact
(`BUILD1_SHA256 = BUILD2_SHA256 = PACKAGE_SHA256`, `BUILD_CMP=identical`,
`CHECK_EXIT=0`, `FITS_EXIT=0` in `package-manifest.txt`).

### Coverage

| jar family | Status |
|---|---|
| draw charge per added wire (pen wear and quill dust) | tested (wear phase, run 51008476329) |
| material return per wire (erase / narrow) | tested (two-step erase returns 2; setblock straight returns 2) |
| a click that cannot pay for all its wires | unit only (the atomic-click reduction) |
| every earlier family (pen, shapes, relays incl. bridge, support, states, recipes, loot, tags, comparator, wear, return, attack, quill, repair, advancements, empty hand, stub) | tested (same run, unchanged phases) |

### Changelog (0.2.22)

Drawing is charged per wire, as upstream's `material_use` counts it: a straight draw
spends two points of the pen's durability (or two inventory dust for the quill), a bend
none and a widen one. The material a cell holds - and hands back when an arm is removed -
is one per wire too, so building and erasing any shape breaks even. The click that
reaches the pen's maximum breaks it and still lands; a click that could not pay for all
its wires draws nothing. Every earlier family is unchanged.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Family: **the track's dynamic drop count** (upstream `RedstoneTrack.TrackBlock.dropList`,
`RedstoneTrack.java:371-378`: a broken track drops `getRedstoneDustCount()` redstone, not one),
from this slice's material unit (a cell is worth its wire count) and the content's single-dust
track loot. Why it fits `logic`: the pin stamps a block-drops hook (the route `rftoolsutility`
used for its storage blocks' contents), and the port already decodes a track's shape from its
state; no new content. Gate first: the `block_drops` signature and whether it replaces the
carried loot table or adds to it. In-game assertion: in survival, breaking a setblock straight
track yields 2 redstone, a T 3, a corner 2 and a stub 1 (read from the inventory after pickup),
while a vanilla stone block yields stone (the differential); a `SELFTEST_TRACK_DROPS=1` run
inverts one count so it exits 1.

## Slice 28 (0.2.23): the track's dynamic drop count

**Class / tier:** `content` / `logic` (ledger). Approach from the pin's
`docs/modpacks.md`: carry-over for the content (none changed) plus one agent change for the
loot (the `block_drops` hook raising the carried single-dust stack to the cell's wire
count); no client or server half. Licence unchanged (MIT, rank 0; local-only until
publishing is approved).

Pin: `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110.

### Gate (quoted)

- Scoped goal: the dispatch and the notes tail at gate (`## Next slice` after 0.2.22):
  the track's dynamic drop count, from this port's material unit (a cell is worth its
  wire count) and the content's single-dust track loot.
- `python3 var/autopilot/licence-gate.py redstonepen` ->
  `redstonepen: MIT  status=ported -> dispatchable`, exit 0.
- `python3 var/autopilot/dispatch-gate.py redstonepen` ->
  `redstonepen: licence -> MIT: ok` /
  `redstonepen: registry -> OURS on main (status=ported): publish an Update, never an Add`,
  exit 0.
- Merge state at the gate: `gh pr list --repo horizon-rust/horizon-mods --state open
  --search "redstonepen in:title"` -> empty; the `main` entry's newest record is `0.2.20`
  (`gh api .../contents/mods/redstonepen.toml?ref=main`). The port's delivered package was
  `0.2.22` (119,543 B `8be77e55…`), already queued for publication, and the `0.2.20`/
  `0.2.21`/`0.2.22` snapshots and changelogs are queued: none was touched. So **`0.2.23`
  is the next unused version**.
- Manifest at gate: pin `7ec3f5b…`, version `0.2.22`, delivered `redstonepen.hmod`
  119,543 B sha256 `8be77e556713bf0016bb3bbb62df2ebe50e7599d84d33589d912517333732f86`.
- The on-disk brief `var/migration/brief-slice-redstonepen-topup.md` still scopes the
  0.2.20 empty-hand remove (already delivered); the dispatch and the notes tail scope this
  slice, and the re-derivation below is what was executed.

### Upstream re-read at the gate (`RedstoneTrack.TrackBlock.dropList`, clone `f8a37d5…`)

- `dropList` (`:371-378`): `int num_connections = ((TrackBlockEntity)te).getRedstoneDustCount();
  if(num_connections <= 0) return Collections.emptyList();
  return Collections.singletonList(new ItemStack(Items.REDSTONE, num_connections));` - a
  broken track drops one redstone per wire, not one; `hasDynamicDropList()` is `true`
  (`:368-369`).
- `getRedstoneDustCount` (`:795-800`) counts the set wire bits; this port's
  `Shape::arity` is that count (one per arm).
- The jar ships **no** track loot table (`unzip -l … | grep loot_table` lists only
  basic_button/gauge/lever/pulse_button): upstream's drop is the dynamic list alone, and
  the port's carried single-dust table is its own base.

### Pin surface gate: `block_drops` edits the list, it does not replace the table

- The pin stamps `Hooks::block_drops` (`horizon-mod-vocab/src/hooks/block_drops.rs:3-29`,
  NeoForge's `BlockDropsEvent`, server side, cancellable, version 2, target
  `native_block_drops`) with `BlockDropsEvent { dimension, pos, state, breaker,
  breaker_entity, block_entity, tool, drops: &mut Vec<ItemDrop>, experience, cancelled }`
  (`generated/mod_api_generated.rs:15970-15986`); `drops` is "the list `Block.popResource`
  built", editable in place.
- So the hook runs **after** the loot table and edits its output: the carried
  `data/redstonepen/loot_table/blocks/track.json` stays the single-dust base and is not
  replaced. A `block_drops` listener runs inside the level write with a read-only level
  host, so the redstone `ItemKey` is resolved once in `register`.

### What changed

- `src/runtime.rs`: `drop_count(shape)` - the redstone a broken track drops, upstream's
  `getRedstoneDustCount`: one per wire (the same unit `material_value` accounts, under the
  loot contract). One test, `a_broken_track_drops_one_redstone_per_wire` (stub 1,
  straight 2, corner 2, T 3, cross 4), written and run RED first.
- `src/support.rs`: `REDSTONE_KEY` (resolved in `register`), `block_drops` (a track's
  carried redstone stack raised to `drop_count(shape)`; every other block untouched).
- `src/lib.rs`: the `block_drops` hook method.
- Harness `tools/e2e.sh`: exact drop counts in survival for a straight track (2), a corner
  (2), a T (3), a cross (4) and a stub (1), read from the break reply and from the
  inventory after pickup (the player stands on the broken cell: a drop that spread out of
  pickup range was measured), a vanilla stone differential (one cobblestone, no redstone),
  `SELFTEST_TRACK_DROPS=1` (`SELFTEST=1` is its alias; `SELFTEST_DRAW_COST` keeps its own
  name), the header and the PASS line.
- `horizon-mod.toml`/`Cargo.toml` `0.2.23`; `README.md`, `CONTENT.md` and `RECEIPT.md`
  describe these bytes.

### Per-part verdicts

| Part | Verdict |
|---|---|
| a straight track drops 2, a corner 2, a T 3, a cross 4, a stub 1 (break reply and inventory) | tested (run 51029730879) |
| a vanilla stone block keeps its vanilla loot (cobblestone 1) and gains no redstone | tested (differential, same run) |
| the drop count is the unit's exact values | unit (`a_broken_track_drops_one_redstone_per_wire`) |
| the carried loot table is edited, not replaced | tested (the relay drops and the stone differential are unchanged; the track base still yields its stack) |
| inversion of one drop count | tested (`SELFTEST_TRACK_DROPS=1` -> `EXIT:1`) |

### The brief's differential corrected

The dispatch said "vanilla stone yields stone". Vanilla stone without silk touch drops
`minecraft:cobblestone`, and the measured run (51020218005) read
`{"block":"minecraft:air","block_before":"minecraft:stone","drops":{"minecraft:cobblestone":1}}`.
The differential asserts the artefact's answer (one cobblestone, no redstone): the point is
that a non-track block keeps vanilla's loot.

### Re-cut verdict

**None.** The manifest already named `7ec3f5b`, so the slice ran on the current pin; only
the version moved to `0.2.23` (`0.2.20` is on `main`, `0.2.21`/`0.2.22` are queued).

### TDD (red first, hosted)

- **RED:** hosted run **51015548236** (head `ce06a7a`, the 0.2.22 sources plus the new
  test): fmt `EXIT:0`, unit `EXIT:101` with 5 x `error[E0425]: cannot find function
  ``drop_count`` in this scope`; the e2e job skipped by the `needs: ladder` gate. Mirror:
  `ports/_shared/evidence/github-actions-probes/redstonepen/run-51015548236/`.
- Intermediate runs, each a measured harness gap (kept for the record):
  **51016532352** (the cross's inventory read 0: the item entities had drifted out of
  pickup range - `minecraft:redstone count 2 at distance 2.03` - so the harness now stands
  on the broken cell before reading), **51020218005** (the stone differential: vanilla
  stone drops cobblestone, not stone).
- **GREEN:** hosted run **51029730879** (head `2ce547e`), the exact bytes in this tree.

### Hosted evidence (Tier G primary, GH backend)

Run **51029730879** on `AdLf0208/redstone_pen@test/github-actions-redstonepen`
(head `2ce547eb83a12f2b1f9c5a85d8c809583552520a`), push-triggered by
`gh-slice.sh prepare`; single backend GitHub Actions, no other backend tried.

| Check | Result (run 51029730879) |
|---|---|
| fmt | `EXIT:0` |
| unit | **87 passed**, 0 failed, `EXIT:0` (86 baseline + 1 drop) |
| clippy `-D warnings` | `EXIT:0`, 0 warnings |
| package build (in-workflow, twice) | `BUILD1_SHA256 = BUILD2_SHA256`, `BUILD_CMP=identical`, `EXIT:0` |
| package check / fits | `CHECK_EXIT=0`, `FITS_EXIT=0` (`7ec3f5b  made for`) |
| native build | `EXIT:0` |
| e2e | `PASS` + `EXIT:0`; the drop phases read straight 2, corner 2, T 3, cross 4 and stub 1 from the break reply and the inventory, and the stone differential one cobblestone with no redstone; every earlier family stays green |
| inverted SELFTEST leg | `SELFTEST_TRACK_DROPS: expecting the straight track to drop one redstone (selftest, must fail)` -> `FAIL: TRACK-STRAIGHT: expected 1 redstone from redstonepen:track[axis=x,bend=none,power=0], got 2` -> `EXIT:1` |

Visual: screenshots read-open 4 frame(s), sha256 1b256f0a874f15ae18154833454cd9e148caccc756a69379cf5a2afdea3e1557, f0a01dfc574e9f6330ef0b01d33bef8803b0447e71ab154d51b969c979148fb6, 73e8ac4ff5cb5ae559bc3a9f4e0a994af6067425924bb800bb7ab1df1094cd0f, 4d9fc01d1c8d1b8460cd006a982bca74ac04122a74c85eed15bfc207d1e377a7, verdict recorded, PNGs deleted

CI: backend=github (push-triggered by gh-slice.sh prepare; run 51029730879 on GitHub-hosted ubuntu-24.04); single backend: no other backend tried

The frames (`e2e-shots-51029730879`) are the comparator rig with its probe chat (redstone
block 15, powered wire 13, air/obsidian 0), the survival HUD after the T narrow (one
redstone dust in the hotbar), the crafting table at the pen recipe (eight redstone blocks +
feather, the pen in the result slot, the recipe toast) and at the repair (the pen + one
redstone, the repaired pen in the result slot). They agree with the parsed readbacks and
with `pen -> {... damage 184 ...}` / `pen repair (redstone) -> damage 199`. The verdict text
is `ports/_shared/evidence/redstonepen/visual-0.2.23.txt`; the hashes stay in
`shots-51029730879/shots-manifest.txt`.

### Binding (offline cross-check; no hosted model-states export)

`python3 tools/check_binding.py --offline` -> `PASS: every state binds` (track 2592
states/56 variants/0 unbound, relay 12/12/0, inverted 12/12/0, pulse 24/24/0, bistable
24/24/0, bridge 768/384/0, no missing models). No block state changed in this slice.

### Delivered package (0.2.23)

`redstonepen.hmod` **121,391 B**, sha256
`4dee13aa0c38516e5d5684114e74e7be9f8c834d20d08941f7fd5006b01cef4a`, version inside
`0.2.23`, pin `7ec3f5b…`/`e59da90…`; built **twice** by the hosted workflow and deployed
by `gh-slice.sh mirror` from the `hmod-package-51029730879` artifact
(`BUILD1_SHA256 = BUILD2_SHA256 = PACKAGE_SHA256`, `BUILD_CMP=identical`,
`CHECK_EXIT=0`, `FITS_EXIT=0` in `package-manifest.txt`).

### Coverage

| jar family | Status |
|---|---|
| track drop count: one redstone per wire, from the dynamic drop list | tested (run 51029730879; unit + e2e exact counts) |
| a non-track block keeps vanilla loot and gains no redstone | tested (the stone/cobblestone differential) |
| explosion emptying the loot list (upstream still drops the dust) | not carried (the carried table's `survives_explosion`; see `Next slice`) |
| every earlier family (pen, shapes, relays incl. bridge, support, states, recipes, loot, tags, comparator, wear, return, attack, quill, repair, advancements, empty hand, stub, draw cost) | tested (same run, unchanged phases) |

### Changelog (0.2.23)

A broken track now drops one redstone per wire instead of a single dust, as upstream's
dynamic drop list does: a straight track or a corner drops two, a T three, a cross four
and a one-arm stub one. The carried loot table stays the single-dust base; the port's
`block_drops` hook raises that stack to the cell's wire count, and every other block keeps
its own vanilla loot. Every earlier family is unchanged.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Family: **the track's drop when the carried loot list is empty - the explosion case** (upstream `dropList` ignores its `explosion` flag and always returns `getRedstoneDustCount()` redstone, `RedstoneTrack.java:371-378`; this slice raises the carried stack, but the carried table's `survives_explosion` condition still empties an explosion's list, so TNT destroys a track with no drop). Why it fits `logic`: it is the same `block_drops` hook and the same `drop_count`, one more branch - construct the missing redstone `ItemDrop` at the block's centre when the list holds none (the hook runs before anything spawns; a level-side break has no player to refund). In-game assertion: in creative, a primed TNT beside a setblock straight track leaves a `minecraft:redstone` item entity of count 2 (read with `ctl entities`), while a stone block beside the same blast leaves no stone item (the differential); a `SELFTEST_TRACK_EXPLOSION=1` run inverts one count so it exits 1.

## Slice 29 (0.2.24): the track's drop when the carried loot list is empty (the explosion case)

**Class / tier:** `content` / `logic` (ledger). Approach from the pin's
`docs/modpacks.md`: carry-over for the content (none changed) plus one agent change for the
drop (the `block_drops` hook adds the missing redstone stack when an explosion emptied the
carried loot table's list); no client or server half. Licence unchanged (MIT, rank 0;
local-only until publishing is approved).

Pin: `c666da0ce8ba97d5542e9d321d40f9df10455e29` + mixins
`4b21053b491513f3991272cca1898e39889de06c`, launcher 0.2.114. **Re-cut in this slice**:
the first redstonepen slice at the campaign pin.

### Gate (quoted)

- Scoped goal: the dispatch and the notes tail at gate (`## Next slice` after 0.2.23): the
  track's drop when the carried loot list is empty - the explosion case.
- `python3 var/autopilot/licence-gate.py redstonepen` ->
  `redstonepen: MIT  status=ported -> dispatchable`, exit 0.
- `python3 var/autopilot/dispatch-gate.py redstonepen` ->
  `redstonepen: licence -> MIT: ok` /
  `redstonepen: registry -> OURS on main (status=ported): publish an Update, never an Add`,
  exit 0.
- Merge state at the gate: `gh pr list --repo horizon-rust/horizon-mods --state open
  --search "redstonepen in:title"` -> empty; the `main` entry's newest record is `0.2.23`
  (`4dee13aa…`, published 2026-12-22). So **`0.2.24` is the next unused version**.
- Manifest at gate: version `0.2.23`, delivered `redstonepen.hmod` 121,391 B sha256
  `4dee13aa0c38516e5d5684114e74e7be9f8c834d20d08941f7fd5006b01cef4a`, pin `7ec3f5b…` /
  `e59da90…`.

### Re-cut to `c666da0` (the campaign pin, first slice)

`ports/tools/repin-port.sh redstonepen --apply` wrote `[native] horizon = "c666da0…"` and
`mixins = "4b21053b…"` (the version stayed `0.2.23` until the product landed) and staged
`.horizon/sdk/` from `ports/_shared/sdk/c666da0/`. The breaking surface this port hit, from
the first hosted RED run **51342287648** (`EXIT:101`, 5 errors):

- `BlockPart::neighbor_changed` now takes `&mut dyn LevelWriteHost` (was
  `LevelTicksHost`): the signature is updated (the body reads only the event).
- `PlacementContext` no longer carries `yaw`/`pitch`; they live in
  `PlacementSource::Player { yaw, pitch, sneaking }` (a directional placer carries
  `direction`). `placement_look` reads a player's view or a directional placer's facing,
  and feeds both the track's `placement_axis` and the bridge's `bridge_rotation`.

No other port surface changed: the next run compiled the whole crate.

### Upstream re-read at the gate (`RedstoneTrack.TrackBlock.dropList`, clone `f8a37d5…`)

- `dropList` (`:371-378`) ignores its `explosion` flag:
  `int num_connections = ((TrackBlockEntity)te).getRedstoneDustCount(); if(num_connections
  <= 0) return Collections.emptyList(); return Collections.singletonList(new
  ItemStack(Items.REDSTONE, num_connections));` - the Java drops the dust however the block
  broke, explosion or not, while the carried loot table's `survives_explosion` condition
  empties the list for most explosion loot rolls (TNT's radius 4 passes 1 in 4).
- The 0.2.23 slice raises a stack that survived; this slice covers the case where none did.

### What changed

- `src/runtime.rs`: `DustDrop` (`Raise(u32)` / `Add(u32)`) and
  `dust_drop(shape, carried)` - `carried` is the redstone count the carried loot table
  produced, if any: `Raise` when a stack survived, `Add` when the list holds none. One test,
  `an_emptied_drop_list_still_yields_the_wire_count`, written and run RED first.
- `src/support.rs`: `block_drops` finds the carried redstone stack, asks `dust_drop` and
  either raises the stack or pushes `ItemDrop::new(stack, block centre, no motion,
  pickup delay 10)` (vanilla's item-entity default).
- Harness `tools/e2e.sh`: the explosion phase on a dedicated platform (a primed TNT beside
  a straight track and a stone block; the track must leave two redstone, read with
  `ctl entities`, and the stone block must leave no `minecraft:stone` item),
  `SELFTEST_TRACK_EXPLOSION=1` (`SELFTEST=1` is its alias), the survival-phase hardening
  (a second mob kill and resistance, because the launch kill only reaches the chunks loaded
  then and the dragon stays alive in these runs), redirected waits in `empty_hand_click`
  and diagnostics on its stone control, the header and the PASS line.
- Version `0.2.24` (`horizon-mod.toml`, `Cargo.toml`); `README.md`, `RECEIPT.md` and
  `CONTENT.md` describe these bytes.

### Per-part verdicts

| Part | Verdict |
|---|---|
| an explosion-emptied list gains the missing redstone stack of the wire count | tested (unit; e2e "the blasted track left 2 redstone", run 51356864681) |
| a surviving stack is still raised to the wire count | tested (unit; the 0.2.23 e2e row, unchanged) |
| the added drop is a real item entity at the block's centre | tested (e2e `ctl entities` read of the item) |
| a non-track block beside the blast gains no redstone and no stone item | tested (the stone block's differential, same run) |
| inversion of the explosion count | tested (`SELFTEST_TRACK_EXPLOSION=1` -> `EXIT:1`) |

### Re-cut verdict

**The re-cut is this slice's first step** (the campaign pin moved to `c666da0` on
2026-12-23). The version moved to `0.2.24` because the product changed; the manifest's pin
lines are the re-cut's.

### TDD (red first, hosted)

- **RED (re-cut):** run **51342287648** (the 0.2.23 sources at the new pin, the new test
  already in the tree): fmt `EXIT:0`, unit `EXIT:101` with `E0053` on
  `neighbor_changed` and 4 x `E0609` (`yaw`/`pitch` on `PlacementContext`). Mirror:
  `ports/_shared/evidence/github-actions-probes/redstonepen/run-51342287648/`.
- **RED (family):** run **51343961809** (the pin fixes in, the test against an absent
  helper): 4 x `error[E0425]: cannot find function `dust_drop` in this scope` and 4 x
  `error[E0433]: cannot find type `DustDrop` in this scope`, `EXIT:101`. Mirror:
  `…/run-51343961809/`.
- Intermediate runs, each a measured gap (kept for the record): **51345743758** (fmt red:
  the wrapped `mod_api` import), **51346606248** (ladder green, e2e red at the empty-hand
  stone control), **51352714164** (ladder green, e2e red: the player died in the survival
  drops phase - the dragon stays alive).
- **GREEN:** run **51356864681**, the exact bytes in this tree.

### Hosted evidence (Tier G primary, GH backend)

Run **51356864681** on `AdLf0208/redstone_pen@test/github-actions-redstonepen`:
`ROUTE_BACKEND=github`, `ROUTE_KIND=full`, `ROUTE_RUNNER_LABEL=ubuntu-24.04`
(`ROUTE_RATIONALE=GH queued: no eligible provider (github at capacity (active 21/20); sengi
queued backlog 4 >= 4; groundbox unavailable …; circle unavailable (token invalid/suspended);
cloudflare ineligible (platform boundary: cannot run cargo ladder/Minecraft e2e))`).

| Check | Result (run 51356864681) |
|---|---|
| fmt | `EXIT:0` |
| unit | **88 passed**, 0 failed, `EXIT:0` (87 baseline + 1 drop) |
| clippy `-D warnings` | `EXIT:0`, 0 warnings |
| package build (in-workflow, twice) | `BUILD1_SHA256 = BUILD2_SHA256`, `BUILD_CMP=identical`, `EXIT:0` |
| package check / fits | `redstonepen 0.2.24 (native-mod, format native-1/c666da0…/4b21053b…, for 26.3)`, `CHECK_EXIT=0`; `c666da0  made for`, `FITS_EXIT=0` |
| native build | `EXIT:0` |
| e2e | `PASS` + `EXIT:0`; `the blasted track left 2 redstone and the stone block no stone item`; every earlier family stays green |
| inverted SELFTEST leg | `SELFTEST_TRACK_EXPLOSION: expecting the blasted track to drop one redstone (selftest, must fail)` -> `FAIL: expected 1 redstone from the blasted track, got 2` -> `EXIT:1` |

Visual: screenshots read-open 5 frame(s), sha256 f813536572e98f1db248c7b41f4f1fb3cd3d140f40e471bf30a75e479131b81b, 542c48b82806671aa47096e31e30cc5e25b6a8a6f928a4316d41afe578e7e72c, eddc2647ab41809ad961e052c590716f9145d35e0e94e03a27784cd866f305d1, 22bfa877ed320bb5ddd6975f8e220b3f1efaacf58873084e4119cc46d9f24bd2, 9505625be21840e258bc3b1b65c8f660804d1306dbc14c141500a8727f259a2c, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04); single backend: no other backend tried (the route was GH queued because every other provider was ineligible or at capacity)

The five frames (from the `e2e-shots-51356864681` artifact, read-open and then deleted)
are the explosion crater on the 40..46 platform with the TNT summon chat, the comparator
rig with its probe chat (air 0, redstone block 15, obsidian 0, wire 13), the survival HUD
after the T narrow (one redstone dust in the hotbar), and the crafting table at the pen
and at the repair recipes; they agree with the parsed readbacks. Verdict text at
`ports/_shared/evidence/redstonepen/visual-0.2.24.txt`; the hashes stay in
`shots-51356864681/shots-manifest.txt`.

### Binding (offline cross-check; no hosted model-states export)

`python3 tools/check_binding.py --offline` -> `PASS: every state binds` (track 2304
states/50 variants/0 unbound, relay 12/12/0, inverted 12/12/0, pulse 24/24/0, bistable
24/24/0, bridge 768/384/0, no missing models). No block state changed in this slice.

### Delivered package (0.2.24)

`redstonepen.hmod` **123,459 B**, sha256
`95f7bd17462d96a16ec56da8ddb34aeb30475f6423b4543b8a17d1e613fbe82f`, version inside
`0.2.24`, pin `c666da0…`/`4b21053b…`; built **twice** by the hosted workflow and deployed
by `gh-slice.sh mirror` from the `hmod-package-51356864681` artifact
(`BUILD1_SHA256 = BUILD2_SHA256 = PACKAGE_SHA256`, `BUILD_CMP=identical`,
`CHECK_EXIT=0`, `FITS_EXIT=0` in `package-manifest.txt`).

### Coverage

| jar family | Status |
|---|---|
| track drop when the loot list is empty (explosion): the dust is added | tested (explosion phase, run 51356864681) |
| track drop when a stack survived: raised to the wire count | tested (0.2.23 phase, unchanged) |
| a non-track block beside a blast gains no redstone and no stone item | tested (the stone differential, same run) |
| every earlier family (pen, shapes, relays incl. bridge, support, states, recipes, loot, tags, comparator, wear, return, attack, quill, repair, advancements, empty hand, stub, draw cost, drop count) | tested (same run, unchanged phases) |

### Changelog (0.2.24)

An explosion no longer destroys a track for nothing: upstream's drop list ignores how the
block broke, so when the carried loot table's `survives_explosion` condition empties an
explosion's list the port adds the missing redstone stack (one per wire) at the block's
centre - a straight track blown up by TNT leaves two redstone, and a non-track block beside
the blast keeps vanilla's own loot. Re-cut at Horizon c666da0 (mixins 4b21053b): the
`neighbor_changed` host type and the placement source's yaw/pitch are the only API changes
this port needed. Every earlier family is unchanged.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Family: **the support rule's piston/hopper exceptions**, from the 0.2.5 coverage table's
*"support rule: per-face element narrowing; piston/hopper exceptions | not expressible / not
ported"* and the reduction recorded there (the pin's face query is the general
`isFaceSturdy` answer, so upstream's piston-base/moving-piston/hopper special cases in
`canBePlacedOnFace`, `RedstoneTrack.java:346-355`, are not modelled). Why it fits `logic`:
it is the existing six-face support read in `solve_tracks` plus the neighbour block ids,
one more pure branch in `supported()`; no new hook. Gate first: re-read upstream's exact
exception list and whether the pin reads a neighbour's block id in that read-only host
(`LevelHost::block_state` already does). In-game assertion: a track standing on a hopper
face that the general sturdy query answers unsupported stays placed (read with `ctl
block`), while the same track on a plain non-sturdy control block is removed; a
`SELFTEST_SUPPORT_EXCEPTION=1` run inverts the hopper expectation so it exits 1.

## Slice 30 (0.2.25): the support rule's block exceptions (hopper, piston, moving piston)

**Class / tier:** `content` / `logic` (ledger). Approach from the pin's
`docs/modpacks.md`: carry-over for the content (none changed) plus one agent change for the
behaviour - upstream's `canBePlacedOnFace` block exceptions in the existing six-face support read
of `solve_tracks`, one more pure branch in `supported()`; no new hook, no client or server half.
Licence unchanged (MIT, rank 0; local-only until publishing is approved).

Pin: `c666da0ce8ba97d5542e9d321d40f9df10455e29` + mixins
`4b21053b491513f3991272cca1898e39889de06c`, launcher 0.2.114, game 26.3. The manifest was
already at this pin (slice 29 re-cut it), so no re-cut ran and the version moved only with the
product change.

### Gate (quoted)

- Scoped goal: the notes tail at gate (`## Next slice` after 0.2.24): the support rule's
  piston/hopper exceptions from the 0.2.5 coverage row *"support rule: per-face element
  narrowing; piston/hopper exceptions | not expressible / not ported"*.
- `python3 var/autopilot/licence-gate.py redstonepen` ->
  `redstonepen: MIT  status=ported -> dispatchable`, exit 0.
- `python3 var/autopilot/dispatch-gate.py redstonepen` ->
  `redstonepen: licence -> MIT: ok` /
  `redstonepen: registry -> OURS on main (status=ported): publish an Update, never an Add`,
  exit 0.
- `python3 ports/tools/precheck-mod.py redstonepen` -> exit 3, verdict
  `DO NOT DISPATCH` as a **new** dispatch (`already ported - not a new dispatch`,
  `port directory exists: ports/redstonepen (continue it, do not scaffold anew)`); this is a
  continuation slice of the existing port, which is what the dispatch gate above approves.
- Merge state at the gate: `gh pr view 3753` ->
  `{"mergedAt":"2026-12-23T16:54:03Z","number":3753,"state":"MERGED","title":"Update redstonepen 0.2.24"}`;
  `gh pr list --search "redstonepen in:title" --state open` -> empty; the `main` entry's newest
  record is `0.2.24`. So **`0.2.25` is the next unused version**.
- Manifest at gate: version `0.2.24`, pin `c666da0…`/`4b21053b…`; delivered
  `redstonepen.hmod` 123,459 B sha256 `95f7bd17…be82f`.

### Upstream re-read at the gate (`RedstoneTrack.canBePlacedOnFace`, clone `f8a37d5`)

`RedstoneTrack.java:346-355`:

```java
if(state.getBlock() instanceof PistonBaseBlock) {
  Direction pface = state.getValue(PistonBaseBlock.FACING);
  return (face != pface);
}
if(state.getBlock() instanceof MovingPistonBlock) return true;
if(state.is(Blocks.HOPPER)) return (face == Direction.UP);
return state.isFaceSturdy(world, pos, face);
```

`face` is the support block's face toward the track: `handleShapeUpdate` passes
`facing.getOpposite()` (`:984`) and the pen item passes the clicked face
(`RedstonePenItem.java:124`). So the hopper exception keeps a track **above** a hopper (the
hopper's UP face), the piston base keeps everything **but** the face it extends toward, and a
moving piston always supports. The pin reads all three inputs in the read-only host:
`LevelHost::block_state(pos)` for the neighbour state, `BlockStates::name(block)` / the
state's `property` for its id and `facing`, and `face_sturdy` for the general answer.

Measured at the gate (the prepared 26.3 collision tables): the hopper's top face covers
0.4375 of the square (its funnel mouth), so the general sturdy query answers **false** there;
an unextended piston is a full cube (1.0 on every face), so the general query answers **true**
on the face upstream refuses.

### What changed

- `src/runtime.rs`: `FaceSupport` (`Sturdy(Option<bool>)`, `Piston { facing }`, `MovingPiston`,
  `Hopper`), its private `supports(toward)` (hopper: the support's face must be UP; piston:
  not its facing face; moving piston: always; sturdy: as before) and
  `supported(faces: [FaceSupport; 6])`. Three tests: `a_hopper_supports_only_its_top_face`,
  `a_piston_supports_every_face_but_its_extending_one` (front removed, back and side kept,
  moving piston kept); the two earlier tests moved to `FaceSupport::Sturdy`.
- `src/support.rs`: `support_faces` classifies each neighbour by block id
  (`minecraft:hopper`, `minecraft:moving_piston`, `minecraft:piston`/`minecraft:sticky_piston`
  with its `facing` property) and falls back to the pin's `block_face_sturdy` query otherwise
  (`SupportType::Full`); `track_supported` is unchanged.
- Harness `tools/e2e.sh`: the support-exception phase (a track on a hopper's top stays; the same
  track on a chest's top, on the hopper's side and on a piston's extending face is removed; the
  track on the piston's back stays and the piston is unchanged), `SELFTEST_SUPPORT_EXCEPTION=1`,
  `SELFTEST=1` as its alias, a screenshot call, and the header.
- Version `0.2.25` (`horizon-mod.toml`, `Cargo.toml`); `README.md`, `RECEIPT.md` and
  `CONTENT.md` describe these bytes.

### Per-part verdicts

| Part | Verdict |
|---|---|
| a hopper supports a track on its top face although the general query is false | tested (unit; e2e `state 4,67,-24: redstonepen:track[axis=x,bend=none,power=0]` + probe `support=[Hopper, Sturdy(Some(false)), …]`, run 51449093674) |
| a hopper supports nothing on its other faces | tested (unit; e2e `state 5,66,-24: minecraft:air`) |
| a piston base supports every face but its extending face | tested (unit; e2e `state 13,66,-24: minecraft:air` vs `state 11,66,-24: redstonepen:track[axis=z,bend=none,power=0]`) |
| a moving piston supports every face | tested (unit only: a technical block that exists only during a piston animation, not placed deterministically in the harness) |
| a plain non-sturdy block still removes the track (the differential) | tested (e2e `state 8,67,-24: minecraft:air`) |
| inversion of the hopper expectation | tested (`SELFTEST_SUPPORT_EXCEPTION=1` -> `FAIL: expected 4,67,-24 to be minecraft:air, got 'redstonepen:track[axis=x,bend=none,power=0]'` -> `EXIT:1`) |

### Re-cut verdict

**None.** The manifest already named `c666da0`/`4b21053b` at `0.2.24`; the pin lines are
unchanged and only the version moved, because the product changed.

### TDD (red first, hosted)

- **RED:** hosted run **51434375346** (head `6d21ef9`, the new tests against a `supports` stub
  expressing the pre-slice general-sturdy semantics): fmt `EXIT:0`; unit
  `FAILED. 88 passed; 2 failed`, `EXIT:101`
  (`a_hopper_supports_only_its_top_face` at `src/runtime.rs:3124`,
  `a_piston_supports_every_face_but_its_extending_one` at `:3150`); e2e skipped
  (`needs: ladder`). Mirror: `ports/_shared/evidence/github-actions-probes/redstonepen/run-51434375346/`.
- Intermediate run **51435791105**, kept for the record: ladder green; default e2e
  `PASS` + `EXIT:0` with 6 frames; the inverted leg failed at the hopper assertion
  (`EXIT:1`) but the e2e job was marked failed because the harness message lacked the
  workflow's `(selftest, must fail)` marker, so its retry loop could not accept the inversion;
  the harness message was corrected (the package bytes were already final:
  124745 B, `dd76c55d…`).
- **GREEN:** run **51449093674**, the exact bytes in this tree.

### Hosted evidence (Tier G primary, GH backend)

Run **51449093674** on `AdLf0208/redstone_pen@test/github-actions-redstonepen`
(sha `60be241e3de108e53b15401e51a695cd02dc2f30`):
`ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04`
(`ROUTE_RATIONALE=GH queued: no eligible provider (github queued backlog …; sengi circuit-open; groundbox probe-failed; circle token invalid/suspended; cloudflare platform boundary)`).

| Check | Result (run 51449093674) |
|---|---|
| fmt | `EXIT:0` |
| unit | **90 passed**, 0 failed, `EXIT:0` (88 baseline + 2 support-exception) |
| clippy `-D warnings` | `EXIT:0`, 0 warnings |
| package build (in-workflow, twice) | `BUILD1_SHA256 = BUILD2_SHA256`, `BUILD_CMP=identical`, `EXIT:0` |
| package check / fits | `redstonepen 0.2.25 (native-mod, format native-1/c666da0…/4b21053b…, for 26.3)`, `CHECK_EXIT=0`; `FITS_EXIT=0` |
| native build | `EXIT:0` |
| e2e | `PASS` + `EXIT:0`; the support-exception phase reads the hopper track kept, the chest top and hopper side removed, the piston's front removed and its back kept; every earlier family stays green |
| inverted SELFTEST leg | `SELFTEST_SUPPORT_EXCEPTION: expecting the hopper-supported track to be removed (selftest, must fail)` -> `FAIL: expected 4,67,-24 to be minecraft:air, got 'redstonepen:track[axis=x,bend=none,power=0]'` -> `EXIT:1` |

Visual: screenshots read-open 6 frame(s), sha256 68ab71d7206c116e8b22ac7d9936800ee875e6261d43eddf0727a1986567cd24, f112781078fd9c12bd15adc46faf7d9ade6330e4ac2a60b51f202b7e8d34bd54, 4e8a217a3c0c96231866157a91d84d4321ce8879ad633bd98303e07f0b9e411f, cf58ad758697920cb808a235d9bfa14e7a53d8b8ba9e4c82c7a5a12abe0fc96d, 3ba95f213c6f0b0cefcb241deea08908fdcb6bdc473c4bd3bdeb7581443825da, aa7d88db3f8cfef8eba80aa221eff2a573e40be824338c8117a91ab7e9a2adff, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04); single backend: no other backend tried (the route was GH queued because every other provider was ineligible, unavailable or at capacity)

The six frames (from the `e2e-shots-51449093674` artifact, read-open and then deleted)
are the hopper rig with its probe chat, the comparator rig, the explosion crater, the
survival empty-hand HUD, and the crafting table at the pen and at the repair recipes; they
agree with the parsed readbacks. Verdict text at
`ports/_shared/evidence/redstonepen/visual-0.2.25.txt`; the hashes stay in
`shots-51449093674/shots-manifest.txt`.

### Delivered package (0.2.25)

`redstonepen.hmod` **124,745 B**, sha256
`dd76c55db3d062100f4b1c1f75a7666bd0579a215899334c2bc620fa48e23ccc`, version inside
`0.2.25`, pin `c666da0…`/`4b21053b…`; built **twice** by the hosted workflow and deployed
by `gh-slice.sh mirror` from the `hmod-package-51449093674` artifact
(`BUILD1_SHA256 = BUILD2_SHA256 = PACKAGE_SHA256`, `BUILD_CMP=identical`,
`CHECK_EXIT=0`, `FITS_EXIT=0` in `package-manifest.txt`).

### Coverage

| jar family | Status |
|---|---|
| support rule: hopper's top face supports (general query false) | tested (support-exception phase, run 51449093674) |
| support rule: hopper's other faces do not support | tested (same run) |
| support rule: piston base supports all but its extending face | tested (same run) |
| support rule: moving piston always supports | tested (unit only; a technical block with no deterministic harness placement) |
| support rule: per-face element narrowing | not expressible (the state records no faces; see Gaps 6) |
| every earlier family (pen, shapes, relays incl. bridge, support, states, recipes, loot, tags, comparator, wear, return, attack, quill, repair, advancements, empty hand, stub, draw cost, drop count, explosion drop) | tested (same run, unchanged phases) |

### Changelog (0.2.25)

The support rule now models the block exceptions upstream's `canBePlacedOnFace` has: a track
standing on a hopper's top face stays even though the hopper's funnel mouth is not a full
support face, a track on a piston's extending face is removed even though the piston is a full
cube, a moving piston always supports, and every other neighbour keeps the general sturdy
answer. The pen, the relays, the four track shapes and every earlier family are unchanged.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

## Next slice (0.2.25 proposal, consumed by 0.2.26)

Family: **the one-arm track stub** (a track holding exactly one arm), from `Gaps and
deviations` 3: "a one-arm stub is not in the state model (a one-arm net would add 6 bend
values -> 1872 states, still bounded, but it is not carried)". Why it fits `logic`: it is
`Shape` plus one arity, the same bend/axis state with one more `bend` value per axis, and the
existing pen/solve code paths; no new hook. In-game assertion: with a straight track on a
support, a sneak click with the pen on one arm leaves `redstonepen:track[bend=<arm>]` (one
arm, read with `ctl block`) still carrying the source at 15 on its remaining arm and dropping
one redstone when broken, where today the whole cell is removed; a `SELFTEST_ONE_ARM=1` run
inverts the expectation (air) so it exits 1.

## Slice 31 (0.2.26): the one-arm stub contract at the ee172b7 re-cut

**Class / tier:** `content` / `logic` (ledger). Approach from the pin's
`docs/modpacks.md`: carry-over for the content (none changed) plus one agent change for the
behaviour (none - the one-arm stub state model and the narrow path landed in 0.2.21, slice
26); this slice re-cuts the port at the new campaign pin, re-derives the brief's one-arm
assertion against the carried bytes, and adds its in-game and unit proof. No client or
server half. Licence unchanged (MIT, rank 0; local-only until publishing is approved).

Pin: `ee172b7b26ebc080a62d0914363e5e3c4de68c84` + mixins
`4b21053b491513f3991272cca1898e39889de06c`, launcher 0.2.123, game 26.4.1. The re-cut was
this slice's first step (the manifest named the retired `c666da0`/26.3).

### Gate (quoted)

- Scoped goal: the brief's one-arm track stub contract (notes `Next slice` after 0.2.25):
  with a straight track on a support, a sneak click with the pen on one arm leaves
  `redstonepen:track[bend=<arm>]` carrying the source at 15 on its remaining arm and dropping
  one redstone when broken; `SELFTEST_ONE_ARM=1` inverts the expectation (air) so it exits 1.
- `python3 var/autopilot/licence-gate.py redstonepen` ->
  `redstonepen: MIT  status=ported -> dispatchable`, exit 0.
- `python3 var/autopilot/dispatch-gate.py redstonepen` ->
  `redstonepen: licence -> MIT: ok` /
  `redstonepen: registry -> OURS on main (status=ported): publish an Update, never an Add`,
  exit 0.
- `python3 ports/tools/precheck-mod.py redstonepen` -> exit 3, verdict `DO NOT DISPATCH` as a
  new dispatch (`already ported - not a new dispatch`; continuation slice).
- Merge state at the gate: `gh pr list --repo horizon-rust/horizon-mods --state open --search
  "redstonepen in:title"` -> empty; `gh api .../contents/mods/redstonepen.toml?ref=main` ->
  newest record `version = "0.2.25"` (PR #3863 `Update redstonepen 0.2.25` merged
  2026-12-23T22:34:21Z). So **`0.2.26` is the next unused version**.
- Manifest at gate: version `0.2.25`, pin `c666da0…`/`4b21053b…`, delivered
  `redstonepen.hmod` 124,745 B sha256 `dd76c55d…23ccc`.

### What the gate found (re-derived before editing)

- **The one-arm stub state model is already carried** since 0.2.21 (slice 26): `Arity::One`,
  `Shape::single(dir)`, `ONE_ARM_NAMES` (six faces), `bend_name`/`from_bend`/`from_arms`,
  `track.json` bend 54 values, blockstates 56 variants, 2592 track states (offline binding
  `check_binding.py --offline`: track 2592/56/0, every state matches one variant). The
  brief's "1872 states" count is the older pre-cross figure; the carried set is the
  3 x 54 x 16 = 2592 state set with the cross (0.2.3) and the stub (0.2.21).
- **The sneak-erase path narrows first**: `erase_action` -> `drop_arm` -> `from_arms` answers
  `Narrow(single(west))` for a straight `axis=x` clicked on its east arm; `pen_click` writes
  the stub through `with_shape`, credits the one-wire return and re-marks the cell; the stub
  solves `track_power` from its remaining arm (`Source(15)` -> 15) and drops `drop_count =
  arity = 1`.
- **What was missing was the brief's own assertion**: the 0.2.21 harness proved the stub
  narrow/remove sequence and a 288-state sweep, and the drop-count phase broke a setblock
  `bend=south` stub, but no phase asserted the brief's exact sequence (a powered straight
  track beside a source, a **pen** sneak click on one arm leaving the stub at 15 on its
  remaining arm, and the broken stub dropping one redstone) nor a `SELFTEST_ONE_ARM` name.

### The re-cut (ee172b7, game 26.4.1)

`ports/tools/repin-port.sh redstonepen --bump patch --apply` wrote `version = "0.2.26"`,
`game = "26.4.1"`, `horizon = "ee172b7b26ebc080a62d0914363e5e3c4de68c84"` (mixins
`4b21053b…` unchanged) and staged `.horizon/sdk/` from `ports/_shared/sdk/ee172b7/`. The
first hosted ladder was RED on the new pin's one breaking surface this port touches:

- `neighbor_changed` in the ee172b7 SDK takes `&mut dyn LevelTicksHost` (was
  `&mut dyn LevelWriteHost`): `horizon-mod-vocab/generated/mod_api_generated.rs:11835`
  (`fn neighbor_changed(&self, level: &mut dyn LevelTicksHost, event: &mut
  NeighborChangedEvent)`). `src/support.rs` now imports `LevelTicksHost` and declares the
  method with it; the body is unchanged (it only marks the cell dirty).

### What changed

- `src/support.rs`: `LevelWriteHost` -> `LevelTicksHost` in the import and in the
  `SignalPart::neighbor_changed` signature (the ee172b7 API change).
- `src/runtime.rs`: one new test, `a_pen_sneak_narrow_leaves_a_stub_that_carries_its_source_and_drops_one_wire`
  (sneak click on a straight track's east arm -> `Narrow(single(west))`, `hand_remove`
  returns one dust, the stub answers 15 on its west arm and 0 on the dropped east side,
  `drop_count` 1 and `dust_drop` Raise(1)).
- Harness `tools/e2e.sh`: the one-arm contract phase after the drop-count phases (a straight
  `axis=x` track beside a redstone block reads 15; a pen sneak click on its east arm leaves
  `redstonepen:track[axis=x,bend=west,power=15]`; breaking the stub with an iron pickaxe
  reads `drops {"minecraft:redstone":1}` and the cell air; a `one-arm-stub.png` frame);
  `SELFTEST_ONE_ARM=1` inverts the first expectation to air (`SELFTEST=1` is now its alias,
  `SELFTEST_SUPPORT_EXCEPTION` keeps its own name); header and PASS line.
- Version `0.2.26` (`horizon-mod.toml`, `Cargo.toml`); `RECEIPT.md`; stale gap text in
  `notes.md` (gap 1/3 still said "two or three arms / no fourth arm / stub not carried")
  corrected. **`README.md` is byte-identical to the 0.2.25 bytes**: the hosted workflow packs
  the branch's `README.md` (from author `main`) into the `.hmod`, so a local README edit is
  not in the package and `verify-sdk-package.py` flags it ("differs: README.md — rebuild from
  the final tree"); a local edit was reverted rather than rebuilt, and the README pin line
  still reads `c666da0`/26.3 (documentation only, not a package field).

### Per-part verdicts

| Part | Verdict |
|---|---|
| a sneak click on a straight track's arm narrows to the one-arm stub (unit + in game) | tested (unit `a_pen_sneak_narrow_leaves_a_stub_that_carries_its_source_and_drops_one_wire`; e2e `one-arm stub after the sneak click: redstonepen:track[axis=x,bend=west,power=15]`, run 51615443667) |
| the stub carries the source at 15 on its remaining arm | tested (e2e `state 7,64,-29: redstonepen:track[axis=x,bend=west,power=15]`; unit `track_signal(15, stub, West) == 15`) |
| the dropped arm stays silent | tested (unit `track_signal(15, stub, East) == 0`) |
| a broken stub drops one redstone | tested (e2e break reply `{"block":"minecraft:air","block_before":"redstonepen:track[axis=x,bend=west,power=15]","drops":{"minecraft:redstone":1}}`; unit `drop_count(stub) == 1`) |
| the stub state set binds | tested (in-game 288-state sweep in the same run; offline binding track 2592/56/0) |
| inversion of the one-arm expectation | tested (`SELFTEST_ONE_ARM=1` -> `FAIL: expected 7,64,-29 to be minecraft:air, got 'redstonepen:track[axis=x,bend=west,power=15]'` -> `EXIT:1`) |
| the re-cut compiles and runs at ee172b7 / 26.4.1 | tested (ladder + package check/fits + native build + e2e, run 51615443667) |

### Re-cut verdict

**Done in this slice** (pin moved from `c666da0`/26.3 to `ee172b7`/26.4.1; version
`0.2.26`). One API change needed: `neighbor_changed` host type `LevelWriteHost` ->
`LevelTicksHost`.

### TDD (red first, hosted)

- **RED (re-cut):** hosted run **51614227135** (head `8a535bc`, the 0.2.26 sources before
  the host-type fix): fmt `EXIT:0`; unit `EXIT:101` with one error,
  `error[E0053]: method neighbor_changed has an incompatible type for trait ... expected
  trait LevelTicksHost, found trait LevelWriteHost` at `src/support.rs:377`; e2e skipped
  (`needs: ladder`). Mirror:
  `ports/_shared/evidence/github-actions-probes/redstonepen/run-51614227135/`.
- **GREEN:** hosted run **51615443667** (head `33f570f`), the exact bytes in this tree.

### Hosted evidence (Tier G primary, GH backend)

Run **51615443667** on `AdLf0208/redstone_pen@test/github-actions-redstonepen`
(sha `33f570f3c701838d44a97eb2699ba78fdb207ce6`), push-triggered by
`gh-slice.sh prepare`; `run.json` shows both jobs `success` (`ladder` 15:31:46-15:39:09Z,
`e2e` 15:39:11-15:53:20Z), runner `ubuntu-24.04`, launcher 0.2.123, Nightly
`nightly-2026-12-24-ee172b7`.

| Check | Result (run 51615443667) |
|---|---|
| fmt | `EXIT:0` |
| unit | **91 passed**, 0 failed, `EXIT:0` (90 baseline + 1 one-arm) |
| clippy `-D warnings` | `EXIT:0`, 0 warnings |
| package build (in-workflow, twice) | `BUILD1_SHA256 = BUILD2_SHA256 = 4daa646c…a6a89`, `BUILD_CMP=identical`, `EXIT:0` |
| package check / fits | `redstonepen 0.2.26 (native-mod, format native-1/ee172b7…/4b21053b…, for 26.4.1)`, `CHECK_EXIT=0`; `ee172b7  made for`, `FITS_EXIT=0` |
| native build | `native-ee172b7-a927e21312a1 built and selected for its instance.`, `EXIT:0` |
| e2e | `PASS` + `EXIT:0`; the one-arm phase reads `state 7,64,-29: redstonepen:track[axis=x,bend=west,power=15]`, the break reply `drops {"minecraft:redstone":1}`, the cell `minecraft:air`, the source still `minecraft:redstone_block`; every earlier family stays green |
| inverted SELFTEST leg | `SELFTEST_ONE_ARM: expecting the sneak-clicked straight track to be erased to air (selftest, must fail)` -> `FAIL: expected 7,64,-29 to be minecraft:air, got 'redstonepen:track[axis=x,bend=west,power=15]'` -> `EXIT:1` |
| screenshots | `SHOT_GATE=PASS`, 7 PNG frames captured in the default leg |

Visual: screenshots read-open 7 frame(s), sha256 5641dffed9bfa77f54b98b78088c08a49465435d29933eaabfea8eed1e86ed5b, 01f482d9135955ebf440ff29be1cdac3021c4fa79a614bfcb5cac0494426bb9a, 1f5d4b17c941ea72ceb81badf7dacb30cbf4d4f66b1e95743b29be17039aa638, f2888cda8450c96c31792ad385591f24d49b425d73c7fc28612fe2d808e4af97, b3ae32bd07e63c011b1a515602d8f6524adafb9795357e84fba5a906e5965489, 9324b903f7dd9f1dfbabb44f9bc6cae4098db3d259e9edc2b0dcc358753febcf, 34fae8253ae675342cee6ca37f20cf41c63628b7f0f8e1e9c602303eaec148db, verdict recorded, PNGs deleted

CI: backend=github (push-triggered by gh-slice.sh prepare; run 51615443667 on GitHub-hosted ubuntu-24.04, run.json jobs ladder/e2e success); single backend: no other backend tried

The seven frames (from the `e2e-shots-51615443667` artifact, read-open and then deleted)
are the one-arm stub rig with the redstone-block source and the chat `Replaced 1 slot(s) ...
with [Redstone Pen]` (agrees with the parsed `bend=west,power=15` readback and the drop), the
hopper support-exception probe chat, the comparator probe chat, the explosion platform with
its tag lines, the survival empty-hand HUD with one dust, and the crafting table at the pen
and repair recipes. Verdict text: `ports/_shared/evidence/redstonepen/visual-0.2.26.txt`;
the hashes stay in `shots-51615443667/shots-manifest.txt`.

### Binding (offline cross-check; no hosted model-states export)

`python3 tools/check_binding.py --offline` -> `PASS: every state binds` (track 2592
states/56 variants/0 unbound, relay 12/12/0, inverted 12/12/0, pulse 24/24/0, bistable
24/24/0, bridge 768/384/0, no missing models). No block state changed in this slice.

### Delivered package (0.2.26)

`redstonepen.hmod` **124,873 B**, sha256
`4daa646ce05d19e4d2bd17711a32ba0f452e6483e9c50133c97a5ae81b9a6a89`, version inside
`0.2.26`, pin `ee172b7…`/`4b21053b…`, game 26.4.1; built **twice** by the hosted workflow
and deployed by `gh-slice.sh mirror` from the `hmod-package-51615443667` artifact
(`BUILD1_SHA256 = BUILD2_SHA256 = PACKAGE_SHA256`, `BUILD_CMP=identical`,
`CHECK_EXIT=0`, `FITS_EXIT=0` in `package-manifest.txt`).

### Coverage

| jar family | Status |
|---|---|
| one-arm stub: a pen sneak click narrows a straight track to `bend=<arm>` (unit + e2e) | tested (one-arm phase, run 51615443667) |
| one-arm stub: carries the source at 15 on its remaining arm | tested (same run) |
| one-arm stub: a broken stub drops one redstone | tested (same run) |
| one-arm stub: 288-state sweep + offline binding 2592/56/0 | tested (same run; offline) |
| inversion of the one-arm expectation | tested (`SELFTEST_ONE_ARM=1` -> `EXIT:1`) |
| re-cut at ee172b7 / 26.4.1 (`neighbor_changed` host type) | tested (ladder + package + native + e2e, same run) |
| every earlier family (pen, shapes, relays incl. bridge, support + exceptions, states, recipes, loot, tags, comparator, wear, return, attack, quill, repair, advancements, empty hand, stub, draw cost, drop count, explosion drop) | tested (same run, unchanged phases) |
| multiple wire segments per face / per-face element narrowing | not expressible in one block state (unchanged reduction) |
| basic_gauge / basic_lever / basic_button / basic_pulse_button / control_box / remote item | not ported (Gaps and deviations 10; no slice yet) |
| bridge relay's front relay half | not ported (unchanged) |
| custom renderer / particles / HUD overlay | not ported (vanilla placeholder models; unchanged) |

### Changelog (0.2.26)

Re-cut at Horizon ee172b7 / game 26.4.1 (launcher 0.2.123): the `neighbor_changed` host type
is `LevelTicksHost` at this pin and the glue follows it; no behaviour changed. The one-arm
stub contract is now asserted in the same in-game leg: a straight track beside a source,
sneak-clicked with the pen on its east arm, leaves `redstonepen:track[axis=x,bend=west,power=15]`
and a broken stub drops one redstone, with `SELFTEST_ONE_ARM=1` inverting it. 91 unit tests.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Family: **the basic gauge** (`basic_gauge`, upstream `BasicGauge.java`), the next unported
block family from `Gaps and deviations` 10 ("Out of scope: control box, gauge, lever,
buttons, remote, RCA bridge, coloured tracks, track bundles"). Why it fits `logic`: it is one
carried block with a `power` state 0..15 (16 states) and two hooks this port already uses -
`neighbor_changed` (re-read `level.signal` at the cell, the max of the six sides) and
`state_for_placement` (seed `power` at placement); no block entity and no new hook. Gate
first: re-read `BasicGauge.java` (already read: `POWER` 0..15, `getStateForPlacement` sets
`getBestNeighborSignal`, `neighborChanged` and `updateShape` rewrite `POWER` when the best
neighbour signal changes, `isRedstoneConductor` false, light level 3) and check the pin's
`state_for_placement`/`neighbor_changed`/`level.signal` signatures. In-game assertion: a
gauge beside a redstone block and a decayed track line reads `power=15` and `power=9`
(`ctl block`), a dark gauge reads `power=0`, a track beside it reads its power, and a
`SELFTEST_GAUGE=1` run inverts the 15 expectation so it exits 1.

## Slice 32 (0.2.27): the basic gauge

**Class / tier:** `content` / `logic` (ledger). Approach from the pin's
`docs/modpacks.md`: carry-over for the content (one block definition, 16 power
variants and 17 MIT textures/models, loot, recipe, tag, creative-tab and lang
entries) plus one agent change for the behaviour (the `power` state seeded at
placement and re-solved on neighbour changes). No client or server half.
Licence unchanged (MIT, rank 0; published under the same entry).

Pin: `ee172b7b26ebc080a62d0914363e5e3c4de68c84` + mixins
`4b21053b491513f3991272cca1898e39889de06c`, launcher 0.2.123, game 26.4.1.
The manifest already named this pin, so no re-cut ran; the version moved only
with the product change (`0.2.26` is on `main`, PR #3934 merged).

### Gate (quoted)

- Scoped goal: the notes tail at gate (`## Next slice` after 0.2.26): the basic
  gauge (`basic_gauge`, upstream `BasicGauge.java`), from `Gaps and deviations`
  10. It is **not pin-gated**: `LevelHost::try_best_neighbor_signal`,
  `LevelTicksHost::best_neighbor_signal`, `LevelRef::best_neighbor_signal`,
  `LevelHost::state_with_property` and the `state_for_placement` /
  `neighbor_changed` hooks are all stamped at `ee172b7`.
- `python3 var/autopilot/licence-gate.py redstonepen` ->
  `redstonepen: MIT  status=ported -> dispatchable`, exit 0.
- `python3 var/autopilot/dispatch-gate.py redstonepen` ->
  `redstonepen: licence -> MIT: ok` /
  `redstonepen: registry -> OURS on main (status=ported): publish an Update, never an Add`,
  exit 0.
- Merge state at the gate: `gh pr list --state open --search "redstonepen in:title"`
  -> `[]`; `main`'s newest record is `0.2.26` (PR #3934, `4daa646c…a6a89`),
  and the delivered package is the same `0.2.26`. So **`0.2.27` is unused**.
- Upstream re-read at the gate (`BasicGauge.java:38-93`): `POWER = BlockStateProperties.POWER`
  0..15; `getStateForPlacement` sets `getBestNeighborSignal(clickedPos)`;
  `neighborChanged` and `updateShape` rewrite `POWER` only when it differs;
  `isRedstoneConductor` false, light level 3, full block shape, no
  `getSignal` override (a display, not a source), `canConnectRedstone` true.
  `ModContent.java:99-103` registers `basic_gauge` with `CFG_TRANSLUCENT`,
  hardness 0.3, copper sound.

### What changed

- `src/runtime.rs`: `gauge_power(best_neighbor_signal)` and
  `gauge_next(current, best_neighbor_signal)` - clamp to 0..=15 and return
  `None` when the current power already matches (`BasicGauge.java:74`). One
  test, `a_gauge_reads_the_best_neighbor_signal_and_only_writes_on_change`,
  written and run RED first.
- `src/support.rs`: `GAUGE_BLOCK`/`GAUGE_KEY`, `GaugePart`
  (`state_for_placement` seeds `power` from `try_best_neighbor_signal`,
  `neighbor_changed` queues the gauge), `State.gauges`, `mark_gauge`,
  `solve_gauges` at `level_tick_post` (the pin's `neighbor_changed` host is
  read-only, so the rewrite lands on the next level tick), and queueing from
  `block_changed`/`mark_around`/`mark_around_at`.
- Content: `data/redstonepen/horizon/block/basic_gauge.json` (template
  `minecraft:glass`, `redstone_conductor: false`, `light: 3`, `hardness: 0.3`,
  `sounds: "minecraft:copper_block"`, full outline, empty collision, `power`
  0..15); upstream's MIT `basic_gauge_abstract.json`, 16 `basic_gauge_pN.json`
  models and 17 gauge textures carried verbatim; 16-variant blockstate, item
  definition/model, loot (self-drop), shaped recipe (`GGG`/`GRG`/`GGG` -> 3),
  pickaxe tag, creative-tab entry and lang key.
- Harness `tools/e2e.sh` + `tools/craft_check.py`: the gauge phase (15 beside a
  redstone block, 9 beside a decayed track line, 0 in the dark, 0 on the
  adjacent track proving no feedback, following a removed source back to 0,
  16 accepted states and `power=16` refused, `basic-gauge.png`), the tag
  assertion `TAG_GAUGE`, the gauge recipe craft (3 gauges, `recipe-gauge.png`),
  `SELFTEST_GAUGE=1` (`SELFTEST=1` is now its alias), header and PASS line.
- Version `0.2.27` (`horizon-mod.toml`, `Cargo.toml`); `CONTENT.md` describes
  the new files. `README.md` is unchanged (it is packed from the branch's
  `main` by the hosted workflow).

### Upstream defects fixed

The port's track declared template `minecraft:basalt`, a full cube that
inherits `redstone_conductor: true`, while upstream's thin dynamic-shape track
is **not** a redstone conductor (`RedstoneTrack.java`: `noCollission()`,
`instabreak()`, `dynamicShape()`, no `isRedstoneConductor` override). In game
this made the engine's `getBestNeighborSignal` read a conducted-in value
through a track: a gauge beside a 9-power track read `10` (the previous
cell's power) at runs 51679788817 and 51681975953. Minimal fix:
`"redstone_conductor": false` in
`data/redstonepen/horizon/block/track.json`'s `properties`, matching upstream.
A user now sees a gauge beside a 9-power track read `9`, not `10`, and a track
no longer passes conducted power through itself; every earlier signal phase
stayed green in the same run.

### Recording deviations

- A gauge placed on a non-arm side of a track reads the engine's
  `best_neighbor_signal` on that cell. With tracks now non-conductors, that
  reads `0` on a straight track's non-arm side, matching upstream's arm rule;
  the harness therefore places the decayed-line gauge on the line's east arm
  (`10,64,70`), where the track answers `9`.
- Upstream rewrites `POWER` immediately in `neighborChanged`/`updateShape`;
  the pin's `neighbor_changed` host is read-only, so the queued rewrite lands
  on the next level tick. The gauge's `state_for_placement` still seeds
  `power` immediately.

### Per-part verdicts

| Part | Verdict |
|---|---|
| the gauge's `power` decision (clamp 0..=15, no unchanged write) | tested (unit; e2e 15/9/0 and following a removed source) |
| placement seeds `power` from `best_neighbor_signal` | tested (e2e `3,64,68: redstonepen:basic_gauge[power=15]` beside a redstone block) |
| the gauge follows neighbour changes | tested (e2e line removal: `power=9` -> `power=0` on the next ticks) |
| the gauge is a display, not a source | tested (e2e track `4,64,68` beside the 15-power gauge stays `power=0`) |
| all 16 declared gauge states accepted, `power=16` refused | tested (e2e sweep) |
| upstream's gauge model/textures and shaped recipe | tested (e2e `basic gauge -> 3 redstonepen:basic_gauge`, grid consumed) |
| `#minecraft:mineable/pickaxe` membership | tested (`TAG_GAUGE` in the tag phase) |

### Re-cut verdict

None. The manifest already named `ee172b7`/`4b21053b`/26.4.1; only the version
moved (`0.2.26` is on `main`).

### TDD (red first, hosted)

- **RED:** hosted run **51667987027** (head `c18cdab`, the `0.2.27` manifest
  plus the new unit test): fmt `EXIT:0`, unit `EXIT:101` with 11 x
  `error[E0425]: cannot find function gauge_power / gauge_next in this scope`;
  the e2e job skipped by the `needs: ladder` gate. Mirror:
  `ports/_shared/evidence/github-actions-probes/redstonepen/run-51667987027/`.
- Intermediate runs, each a measured gap (kept for the record):
  **51669541967** (fmt diffs on three new blocks), **51670485543** (const
  `i32::clamp` and `BlockState::with` `Result` vs `Option`), **51671532949**
  (`redstone_conductor`/`occludes` belong in `properties` / are not a top-level
  content field), **51673355693** (the gauge recipe's `key` used
  `{"item": ...}` objects; this content schema wants bare item id strings),
  **51676631635** (explicit hotbar placement gave a correct parsed grid but
  confirmed the recipe key format), **51679788817** and **51681975953** (the
  gauge read conducted `10` beside a 9-power track, fixed by
  `redstone_conductor: false` on the track).
- **GREEN:** hosted run **51684558294** (head `96b8e80`), the exact bytes in
  this tree.

### Hosted evidence (Tier G primary, GH backend)

Run **51684558294** on `AdLf0208/redstone_pen@test/github-actions-redstonepen`
(sha `96b8e80d18d022af4122ffa857c89990b6245fa5`), push-triggered by
`gh-slice.sh prepare` after a dispatch admission refusal on the queue backlog
(`ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04`,
`ROUTE_ADMISSION backend=github allowed=no reason=queue-backlog`). Both jobs
succeeded (`ladder`, `e2e`) on GitHub-hosted `ubuntu-24.04`.

| Check | Result (run 51684558294) |
|---|---|
| fmt | `EXIT:0` |
| unit | **92 passed**, 0 failed, `EXIT:0` (91 baseline + 1 gauge) |
| clippy `-D warnings` | `EXIT:0`, 0 warnings |
| package build (in-workflow, twice) | `BUILD1_SHA256 = BUILD2_SHA256 = 3b31f0e2…24d4`, `BUILD_CMP=identical`, `EXIT:0` |
| package check / fits | `redstonepen 0.2.27 (native-mod, format native-1/ee172b7…/4b21053b…, for 26.4.1)`, `CHECK_EXIT=0`; `ee172b7  made for`, `FITS_EXIT=0` |
| native build | `EXIT:0` |
| e2e | `PASS` + `EXIT:0`; gauge 15 beside a redstone block, 9 beside the decayed track line, 0 in the dark, 0 on the adjacent track, 9 -> 0 after removing the source, 16 states accepted, and `TAG_GAUGE` plus the 3-gauge recipe craft; every earlier family stays green |
| inverted SELFTEST leg | `SELFTEST_GAUGE: expecting the redstone-block gauge to stay dark (selftest, must fail)` -> `FAIL: expected state at 3,64,68 to contain power=0, got 'redstonepen:basic_gauge[power=15]'` -> `EXIT:1` |
| screenshots | `SHOT_GATE=PASS`, 9 PNG frames captured in the default leg |

Visual: screenshots read-open 9 frame(s), sha256 3128236ab935045db3c385b523d3804b19ff3070577b392f1fc311ba2d25191c, ba45fe6c6eae8580776d00f46f02747dc8767167440fa59fce36a3735db711ac, af3e29d10cab442c0bda55c4865251bad68c63b0d769b07fb6c697f38916b03e, b2a226feac1b6578ecf3823ed34f0e1f234b744c0befc8710ac90f0c03007867, d66a09fdd314729f8e74a600e9b220f3a9548bd67f1eb190e3aefc6e101b97e4, bf1c0fb26d74fed1248851d2b08f107e0c5d13bd7a828f869f90484e74ae7eda, 2a18c2655f0146f42aade4cdaa054791cedb5d314f2efaf5b65e5c5c60a43ae1, b93748168ba32efbe1a3e5618e06b3a5f2856bbfc1d750a07cd593fc5f8d6603, 1f017d0553302ac9e688dcf7967215381194ba693181f45b157c028e48717c3e, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; dispatch admission-refused on queue backlog, push-triggered run 51684558294 executed it); single backend: no other backend tried

The nine frames (from `e2e-shots-51684558294`, read-open and then deleted):
`recipe-gauge.png` shows the 3 carried basic gauges in the crafting result
slot and the "New Recipe(s) Unlocked!" toast; `basic-gauge.png` is a rendered
survival scene at the later rig position, not the gauge itself (the camera
move before it failed silently, so no gauge-pixel claim is made); the other
seven agree with the parsed comparator, empty-hand, explosion (`TAG_GAUGE`),
one-arm stub, pen and repair readbacks. Verdict text at
`ports/_shared/evidence/redstonepen/visual-0.2.27.txt`; hashes stay in
`shots-51684558294/shots-manifest.txt`.

### Binding (offline cross-check; no hosted model-states export)

`python3 tools/check_binding.py --offline` -> `PASS: every state binds`: track
2592 states/56 variants/0 unbound, relay 12/12/0, inverted 12/12/0, pulse
24/24/0, bistable 24/24/0, bridge 768/384/0, **basic_gauge 16/16/0**, no
missing models.

### Delivered package (0.2.27)

`redstonepen.hmod` **141,022 B**, sha256
`3b31f0e26579ff3b66ba4903866b5176c8ca0306d1d5e6a2a0e8afa2fc1724d4`,
version inside `0.2.27`, pin `ee172b7…`/`4b21053b…`, game 26.4.1, 148 entries;
built **twice** by the hosted workflow and deployed by `gh-slice.sh mirror`
from the `hmod-package-51684558294` artifact
(`BUILD1_SHA256 = BUILD2_SHA256 = PACKAGE_SHA256`, `BUILD_CMP=identical`,
`CHECK_EXIT=0`, `FITS_EXIT=0` in `package-manifest.txt`);
`verify-sdk-package.py redstonepen` -> 1/1.

### Coverage

| jar family | Status |
|---|---|
| basic gauge (`BasicGauge.java`): `power` 0..15, placement seed, neighbour re-solve, display not source | tested (unit + gauge phase, run 51684558294) |
| basic gauge: carried MIT models, textures, loot, shaped recipe and pickaxe tag | tested (recipe craft, `TAG_GAUGE` and 16-state sweep) |
| track `redstone_conductor: false` (upstream's thin non-conducting track) | tested (gauge reads 9 beside a 9-power track; all earlier signal phases green) |
| every earlier family (pen, shapes, relays incl. bridge, support + exceptions, states, recipes, loot, tags, comparator, wear, return, attack, quill, repair, advancements, empty hand, stub, draw cost, drop count, explosion drop) | tested (same run, unchanged phases) |
| multiple wire segments per face / per-face element narrowing | not expressible in one block state (unchanged reduction) |
| control box, basic lever, buttons, remote, RCA bridge, coloured tracks, track bundles | not ported (`Gaps and deviations` 10; next slice) |
| custom renderer / particles / HUD overlay | not ported (vanilla placeholder models; unchanged) |

### Changelog (0.2.27)

The basic gauge is carried: it shows the strongest neighbouring signal in its
`power` state 0..15, seeded at placement and re-solved on neighbour changes,
with upstream's 16 power textures, shaped recipe, loot and pickaxe tag. It is
a display, not a signal source. The track's block definition now sets
`redstone_conductor: false` like upstream's thin track, so the engine's
neighbour signal read no longer conducts the previous cell's power through a
track (a gauge beside a 9-power track reads 9, not 10). Every earlier family
is unchanged.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Family: **the basic lever** (`basic_lever`, upstream `BasicLever.java:41-71`),
the next unported block family from `Gaps and deviations` 10 ("Out of scope:
control box, gauge, lever, buttons, remote, RCA bridge, coloured tracks, track
bundles"). Why it fits `logic`: upstream's `BasicLeverBlock` extends vanilla's
`LeverBlock` and its empty-hand `useWithoutItem` cycles `POWERED` and notifies
its own and the connected block's neighbours; the pin already stamps
`BlockPart::use_without_item` (used by `TrackPart`), `state_for_placement`,
`block_signal` and `is_signal_source`, so no new hook is needed. Gate first:
which template gives a lever's `facing`/`powered` states and whether
`use_without_item` fires when a hand is empty (the port's `TrackPart` already
proves it). In-game assertion: empty-hand right-click a placed `basic_lever`
and read `powered=true` with `ctl block`, a lamp or track on its output arm
lights at 15, a second right-click reads `powered=false` and darkens it; a
`SELFTEST_BASIC_LEVER=1` run inverts the first toggle so it exits 1.
