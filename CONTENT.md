# Content inventory — redstonepen

The package ships these files (99 carried content files: 73 under `assets/`, 26 under
`data/`, plus `src/` (3 files), the two manifests, the licence files, `README.md` and the
generated `uses.json` - 108 entries in all). `notes.md`, `RECEIPT.md` and this `CONTENT.md`
stay in the repository and are not packed. The models reference only vanilla
textures (`minecraft:block/redstone_block`, `minecraft:item/feather`); no Minecraft asset
is invented or shipped.

## Block and item ids

| id | what |
|---|---|
| `redstonepen:track` | the track block: `axis` × `bend` (54 values: none, 6 single arms, 12 corners, 20 Ts, 15 crosses) × `power` 0..15 = 2592 states, 56 blockstate variants |
| `redstonepen:relay` | the plain relay: `facing` × `powered` = 12 states |
| `redstonepen:inverted_relay` | inverted relay: `facing` × `powered` = 12 states |
| `redstonepen:pulse_relay` | pulse relay: `facing` × `powered` × `state` = 24 states |
| `redstonepen:bistable_relay` | bistable relay: `facing` × `powered` × `state` = 24 states |
| `redstonepen:bridge_relay` | bridge relay: `facing` × `rotation` × `power` × `powered` = 768 states |
| `redstonepen:basic_gauge` | basic gauge: `power` 0..15 = 16 states; a display of the strongest neighbour signal (not a redstone conductor or source, light 3), with upstream's 16 power textures |
| `redstonepen:pen` | the pen item (`minecraft:stick` model, stack 1, `max_damage` 256: it wears one point per drawn segment and breaks at its maximum) |
| `redstonepen:quill` | the quill item (stack 1, no maximum: the same gestures, paid one redstone dust from the inventory per drawn segment) |

## Assets (`assets/redstonepen/`)

| file | what |
|---|---|
| `blockstates/track.json` | 56 variants: 3 straight by `axis`, 6 single arms, 12 corners, 20 Ts, 15 crosses by `bend` |
| `blockstates/{relay,inverted_relay,pulse_relay,bistable_relay,bridge_relay}.json` | the relay variants |
| `blockstates/basic_gauge.json` | 16 variants (`power=0..15` -> `basic_gauge_p0..p15`) |
| `models/block/track_*.json` | 57 track models: 3 straight bars (`track_x/y/z`), 6 single arms, 12 corners, 20 Ts, 15 crosses |
| `models/block/relay.json` | the relay plate |
| `models/block/basic_gauge_abstract.json`, `basic_gauge_p0..p15.json` | upstream's MIT gauge frame models (`render_type: translucent`) |
| `textures/block/basic_gauge_inner.png`, `basic_gauge_p0..p15.png` | upstream's 17 MIT gauge textures (carried verbatim from the jar) |
| `models/item/{pen,quill,relay,basic_gauge}.json` | item models |
| `items/{pen,quill,relay,inverted_relay,pulse_relay,bistable_relay,basic_gauge}.json` | item definitions |
| `lang/en_us.json` | the block and item names |

## Data (`data/`)

| file | what |
|---|---|
| `redstonepen/horizon/block/{track,relay,inverted_relay,pulse_relay,bistable_relay,bridge_relay,basic_gauge}.json` | the seven block definitions (templates `minecraft:basalt` for the track, `minecraft:end_rod` for the relays, `minecraft:glass` with `redstone_conductor: false` and `light: 3` for the gauge) |
| `redstonepen/horizon/item/pen.json` | the pen item definition (`max_damage` 256) |
| `redstonepen/horizon/item/quill.json` | the quill item definition (no maximum) |
| `redstonepen/horizon/creative_tab/redstonepen.json` | the creative tab |
| `redstonepen/loot_table/blocks/*.json` | the track's loot table is the single-redstone base; the `block_drops` hook raises it to one per wire (straight/corner 2, T 3, cross 4, stub 1, upstream's dynamic drop list); each relay drops itself |
| `redstonepen/recipe/*.json` | the pen (the port's `crafting_extended_shapeless` with `aspects.initial_durability` 72: a crafted pen starts at damage 184), the quill, the plain relay and the variant chain (relay -> inverted -> bistable -> pulse -> bridge), the bridge relay's recipe back into a plain relay (`relay_back.json`, 0.2.19), and the two pen repair recipes (the same kind with `aspects.tool_repair` 1/9) |
| `minecraft/tags/block/mineable/pickaxe.json` | all seven blocks are pickaxe-mineable (the bridge relay was the one missing until 0.2.6) - the only tag: the jar ships no tag files of its own (0.2.14 tags slice) |

## Provenance

The content is the port's own, derived from the upstream mod's behaviour and data
(`Redstone Pen 1.11.42`, `stfwi/redstonepen`, MIT) and rewritten for the 26.3 dialect.
`tools/gen_track_shapes.py` regenerates the track's shape table from the port's own
`bend` list, and `tools/check_binding.py` audits every declared state against the
client's `model-states.json` export. The 0.2.8 slice added the bridge's `powered`
property to its block definition (the blockstate selector set is unchanged, so every
state still matches exactly one variant) and changed only `src/` besides, so the file
inventory is unchanged. The 0.2.9 slice declared `minecraft:max_damage` 256 on
`redstonepen:pen` (the file set is unchanged) and added the pen's wear to `src/`.
The 0.2.10 slice answered the pin's analog-output hooks from the track's state in
`src/` only: no content file changed. The 0.2.11 slice read the neighbouring
comparator's output into the solve (the direction the level query names) in `src/`
and the harness only: no content file changed. The 0.2.12 slice added the pen's
dust return on erase in `src/` and the harness only: no content file changed.
The 0.2.13 slice added the pen's left-click remove (a track or a vanilla wire,
with its material return) in `src/` and the harness only: no content file
changed. The 0.2.14 slice carried the quill item (declaration, model, item
definition, lang, recipe and creative-tab entry) and registered it with the
same click Part in `src/`: it is upstream's second pen item, with no maximum
durability so its draws are paid from the inventory's dust. The 0.2.15 slice
carried the two repair recipes and the crafting kind that computes their
result from the pen's damage (`crafting_extended_shapeless` with
`aspects.tool_repair` 1/9): the pen's damage is reduced by the material, never
replaced by a fresh stack. The 0.2.16 slice moved the pen recipe itself onto
that kind with upstream's `aspects.initial_durability` 72 (the ingredients stay
the port's simplified redstone block + feather): a crafted pen starts at damage
184 of 256 instead of pristine. The 0.2.17 slice carries the jar's three
advancement files under their upstream `minecraft:recipes/redstone/…` ids from
`src/` (the `data_pack_files` hook - a content file may not write
`data/minecraft`, only tags merge there) and adds the two advancement lang keys
to `assets/redstonepen/lang/en_us.json`: the pen's craft grants its recipe
advancement and the display one, the quill's its own. The 0.2.18 slice carries
upstream's pen recipe ingredients (eight redstone blocks + feather) in
`data/redstonepen/recipe/pen.json` and moves the grid match to
`runtime::shapeless_matches` (vanilla's shapeless rule, unit-tested) in `src/`.
The 0.2.19 slice carries upstream's `relay_recipe_back.json` as
`data/redstonepen/recipe/relay_back.json` (one bridge relay -> one plain relay,
vanilla shapeless like the forward chain) and pins it with a unit test that
reads the shipped file. The 0.2.20 slice added the empty-hand remove
(`BlockPart::use_without_item` on the track: a T narrows, a two-arm track is
removed, the material comes back as dust) in `src/` and the harness only: no
content file changed.
The 0.2.21 slice carries the one-arm stub: six `bend` values (one per face) in
`data/redstonepen/horizon/block/track.json` (regenerated with
`tools/gen_track_shapes.py`: 162 shape entries), six `track_<arm>.json` models
and six blockstate variants, with the narrow path in `src/` and the harness.
A track is now `axis` x 54 bends x 16 power = 2592 states over 56 variants.
