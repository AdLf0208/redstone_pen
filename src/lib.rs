//! Redstone Pen for Horizon — the pen, the two-or-three-arm track, the four relays, the bridge
//! and the basic gauge.
//!
//! Ported from Redstone Pen 1.11.42 (stfwi/redstonepen, MIT); `notes.md` records the behaviour
//! read from the upstream repository, the hook map, the gaps and the migration to the SDK
//! format. The rules that decide power, the pen's gestures and the relays' edges live in
//! [`runtime`], which has no `mod_api` type and is unit-tested by `cargo test` alone; the game
//! side — the scoped Parts, the click and the tick's bounded solve — is [`support`].
//!
//! Three moments are global, not scoped: [`Hooks::block_changed`] (every block write in the
//! world is a candidate trigger for the tracks beside it) and [`Hooks::level_tick_post`] (the
//! solve runs once per level tick, where a write is allowed). Everything that belongs to one
//! of the five blocks is a `BlockPart`; the pen's click is an `ItemPart`, because a click lands
//! on any block, including vanilla supports.

pub mod runtime;
mod support;

use mod_api::{
    self, BlockChangedEvent, BlockDropsEvent, Command, CommandInvocation, Flow, Hooks, HostSide,
    LeftClickBlockEvent, LevelHost, LevelTickPostEvent, RegisterCommandsEvent, Registrar,
    RegistrationContext, RunModCommandEvent, ServerHost, Text,
};

#[derive(Default)]
struct Mod;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    /// Declare the track, the four relays and the pen, and attach the two Parts.
    fn register(&self, registrar: &mut dyn Registrar, _context: &RegistrationContext) {
        support::register(registrar);
    }

    /// The server is assembling its data tables (a world opening, or `/reload`):
    /// contribute the carried advancement files under their upstream
    /// `minecraft:` ids. A content file may not write `data/minecraft` (only
    /// tags merge there), so the code half carries them.
    fn data_pack_files(
        &self,
        _host: &mut dyn ServerHost,
        event: &mut mod_api::DataPackFilesEvent<'_>,
    ) {
        support::data_pack_files(event);
    }

    /// A block was placed, replaced or removed: seed the first evaluation of the tracks and
    /// relays beside it. A state write of this port is swallowed by its own sentinel.
    fn block_changed(&self, level: &dyn LevelHost, event: &mut BlockChangedEvent) {
        support::block_changed(level, event);
    }

    /// A block broke and its loot is built but not spawned: a track drops one redstone
    /// per wire (upstream's dynamic drop list), so raise the carried loot table's stack
    /// to the cell's wire count.
    fn block_drops(&self, level: &dyn LevelHost, event: &mut BlockDropsEvent<'_>) -> Flow {
        support::block_drops(level, event);
        Flow::Continue
    }

    /// A left click on a block: a pen in the acting hand removes a track or a vanilla wire
    /// and refuses the dig; any other held item leaves the dig to the game.
    fn left_click_block(&self, host: &mut dyn ServerHost, event: &mut LeftClickBlockEvent) -> Flow {
        support::left_click(host, event)
    }

    /// `/redstonepen probe <x> <y> <z>`: what a track or relay at that position reads from each of
    /// its faces — the neighbour, the game's two signal answers and the value this port uses. A
    /// read-only diagnostic (upstream's gauge, which this slice does not carry): it changes no
    /// state and needs no permission, so an admin can see why a line does not decay.
    fn register_commands(&self, _: &mut dyn ServerHost, event: &mut RegisterCommandsEvent<'_>) {
        event
            .commands
            .push(Command::new("redstonepen probe <pos:block_pos>"));
    }

    fn run_mod_command(
        &self,
        host: &mut dyn ServerHost,
        event: &mut RunModCommandEvent<'_>,
    ) -> Flow {
        let command: &CommandInvocation = event.command;
        if command.literals.first().map(String::as_str) != Some("redstonepen") {
            return Flow::Continue;
        }
        let Some(mod_api::CommandArgumentValue::BlockPos(pos)) = command.argument("pos") else {
            return Flow::Continue;
        };
        let line = support::probe_line(host, *pos);
        let _ = host.commands().feedback(Text::literal(line));
        Flow::Cancel
    }

    /// End of the level tick: apply the queued delayed relay writes, the relays and the track
    /// solve. A client's tick runs nothing.
    fn level_tick_post(&self, host: HostSide<'_>, event: &mut LevelTickPostEvent) {
        let HostSide::Server(host) = host else {
            return;
        };
        support::level_tick_post(host, event.level);
    }
}
