# Redstone Pen — a Horizon port

**Redstone Pen** is a Minecraft mod. Minecraft mod adding a pen to draw Redstone tracks in all directions, a PLC for Redstone, and relays. This repository is a **port of it to [Horizon](https://github.com/horizon-rust/horizon)**, the Rust engine for Minecraft Java 26.3. It carries the complete source of the port plus the content files it ships, and installs as a single `.hmod` package.

Upstream: [stfwi/redstonepen](https://github.com/stfwi/redstonepen) — licence **MIT**.

| | |
|---|---|
| Upstream mod | Redstone Pen ([source](https://github.com/stfwi/redstonepen)) |
| Ported to | Horizon c666da0, Minecraft Java 26.3, mod API `0.2` |
| Package | `redstonepen.hmod` (install it with the Horizon launcher) |
| Licence | **MIT** — the upstream mod's licence; see [Licence and credit](#licence-and-credit) |

## What this port implements

- a block state `axis` (x, y or z), `bend` (`none` for a straight track, one
- two **opposite** arms are a straight track, two **perpendicular** arms are a
- the pen draws a straight track on the clicked face, extends the clicked arm,
- slice 2 adds the **inverted, pulse and bistable relays** (separate blocks,
- a **comparator** reads a track's net power on any face through the pin's `has_analog_output`/`analog_output` hooks; the relays keep upstream's explicit no-analog-output answer and stay readable on their own `block_signal` face. The other direction is read too: a track, relay or bridge beside a comparator's output side takes the comparator's computed output as a source, queried the way vanilla queries a neighbour (so a comparator pointing away feeds nothing).
- **the quill** is the second pen item (upstream registers both from one class): the same draw/erase gestures with no maximum durability, so a draw pays redstone dust from the inventory (one per added wire) instead of the pen's wear, and with no dust the draw is refused (0.2.14).
- **the repair recipes** (upstream's `crafting_extended_shapeless` with `aspects.tool_repair`): one redstone repairs the pen's damage by 1, one redstone block by 9, and a pristine pen repairs nothing (0.2.15).
- **the crafted pen starts worn**: the pen recipe carries upstream's `aspects.initial_durability` 72, so a pen crafted from it starts at damage 184 of 256 (`durability_left` 72) (0.2.16).
- **the carried advancements**: the jar's three advancement files under their upstream `minecraft:recipes/redstone/…` ids (contributed by the port's `data_pack_files` hook, because a content file may not write `data/minecraft`): crafting the pen unlocks its recipe and grants `craft_redstonepen` plus the display `craft_redstonepen_first`, and `craft_redstonequill` is granted by the quill's own craft (0.2.17).
- **the pen recipe is upstream's**: eight redstone blocks and a feather (not the earlier simplified one-block recipe), so the ingredient count is exact - seven blocks and a feather make nothing (0.2.18).
- **the relay recipe back**: a bridge relay crafts a plain relay again (upstream's `relay_recipe_back.json`), so the relay chain closes both ways; the pulse relay - the bridge's own ingredient - still crafts the bridge, never a plain relay (0.2.19).
- **the empty-hand remove**: a right click with nothing in the hand runs upstream's `RedstoneTrack.useWithoutItem` remove (the same path as the sneak erase): a T or cross drops the clicked arm, a two-arm track becomes its one-arm stub and the next click removes it, and the material arrives in the inventory as redstone dust (0.2.20).
- **the one-arm stub**: a removal keeps the block while a wire remains (upstream clears the track only when no wire is left), so the track state carries a single-arm shape too - one bend value per face - and a straight track narrows to it before it goes; the pen's dig and the empty hand both do this, and each removed arm returns its material (0.2.21).
- **the draw is charged per added wire**: a click spends one point of the pen's durability (or one inventory dust, for the quill) per wire bit it sets, as upstream's `material_use` does - a straight draw two, a bend none, a widen one - and a removal returns one per wire, so building and erasing a shape breaks even; the click that reaches the pen's maximum breaks it and still lands (0.2.22).
- **a broken track drops one redstone per wire**: upstream's dynamic drop list (`TrackBlock.dropList` returns `getRedstoneDustCount()` redstone), so a straight track or a corner drops two, a T three, a cross four and a stub one - the carried loot table stays the single-dust base and the `block_drops` hook raises that stack to the cell's wire count (0.2.23).
- **an explosion still drops the track's wires**: upstream's `dropList` ignores its `explosion` flag, so when the carried loot table's `survives_explosion` condition empties an explosion's list the hook adds the missing redstone stack at the block's centre - a track blown up by TNT leaves its wire count, and a non-track block beside the blast keeps vanilla's own loot (0.2.24).
- **The signal read is the engine's `getSignal`.** 0.1.0 rebuilt "what does this block give
- **The sneak is the acting player's own flag.** 0.1.0 read the local key state
- **The pen's click is the item's moment, not the block's.** 0.1.0's global `use_item_on` saw
- **No logger.** The 0.1.0 embedded-content helper was the only `log::warn!`; it is gone with

## Not yet ported

- **One track per block, two or three arms** (the brief's documented
- **Corner/T collision box:** the state's `axis` follows the first arm and the
- **Pen gestures:** an arm click extends; a side click bends a track with
- **Relay scope:** plain, inverted, pulse and bistable relays are carried;
- **Pen economy:** the pen item carries upstream's durability: `max_damage` 256, one point spent per added wire (a straight draw two, a bend none, a widen one), and the pen breaks (leaves the hand) on the click reaching its maximum while the draw still lands (0.2.9, per-wire 0.2.22); erasing a track hands its material back - the pen's damage is repaired first and the surplus becomes redstone dust (upstream's `pushRedstone`, 0.2.12); a left click with the pen removes a track (the same return, one arm at a time through the stub) or a vanilla wire (one dust) and refuses any other dig, so the clicked block stays (upstream's `attack`, 0.2.13). The quill pays from the inventory's dust instead of wearing (it has no maximum, 0.2.14).
- **Support rule:** a track does not require or lose its supporting face; the
- **No custom renderer/particles/overlay:** vanilla redstone-block textures as
- **Content recipes:** the pen recipe is the port's own crafting kind with
  upstream's ingredients (eight redstone blocks + feather) and
  `aspects.initial_durability` (72), and the variant recipes are plain
  shapeless conversions; the pen's two repair recipes are carried as the same
  kind, so a redstone repairs one point of the pen's damage and a redstone
  block nine.

## Installing

1. Install the [Horizon launcher](https://github.com/horizon-rust/horizon/releases) (0.2.70 or newer).
2. Add `redstonepen.hmod` to the instance's mods.
3. The package is pinned to a specific Horizon build; the launcher checks that pin.

## Licence and credit

Redstone Pen was created by its upstream authors; the code, models and assets in the original mod
remain theirs and are used here under **MIT**. The Rust in this repository is a clean-room
rewrite for Horizon, not a translation of the original source.

- `LICENSE` — the upstream licence text.
- `LICENSE-NOTICE.md` — what this port carries and where it came from.
- The upstream project: https://github.com/stfwi/redstonepen

## Technical details

```
horizon-mod.toml   package manifest (id, version, api, [native] pin)
Cargo.toml         the crate; depends on `horizon-mod-api` from the fetched SDK
src/               lib.rs (the one `impl Hooks`), runtime.rs (pure logic + tests), glue
assets/ data/      the content the package ships
tools/             content generators and the e2e scenario
```

- Build: `cargo horizon-mod build` (packages; it does not compile against the game).
- Test: `cargo test`, `cargo clippy --all-targets -- -D warnings`.
- In-game: `ports/tools/launcher-game.sh run redstonepen` in the campaign tree, or install the
  `.hmod` and play; the harness scenario is `tools/e2e.sh`.

This repository is generated from the campaign's port at `ports/redstonepen/`; the port's own
`notes.md` is the full record (decisions, traps, evidence).
