#!/usr/bin/env python3
"""Craft the Redstone Pen port's carried recipes in a real crafting table.

Called by `tools/e2e.sh` against the open game's control socket. Opens a real
crafting table (`setblock` + `interact`), uses the harness's crafting grid
(`ctl screen`: slots 100-108 row-major, result 200), and asserts:

1. the pen (shapeless eight redstone blocks + feather, upstream's
   `pen_recipe.json`) -> one `redstonepen:pen` starting at damage 184
   (upstream's `aspects.initial_durability` 72 of 256); seven redstone blocks
   and a feather make nothing (the ingredient count is exact);
2. the quill (shapeless eight redstone + feather) -> one `redstonepen:quill`;
3. the relay (shaped `CCT`/`CCD`: four cobblestone, a redstone torch and
   redstone) -> one `redstonepen:relay`;
4. the variant chain from the crafted relay: relay -> inverted -> bistable ->
   pulse -> bridge (each a one-item shapeless recipe) -> one each, and the
   bridge back into a plain relay (upstream's `relay_recipe_back.json`), while
   the pulse relay - the bridge's own ingredient - crafts the bridge, never a
   plain relay;
5. the repair recipes (upstream's `crafting_extended_shapeless` with
   `aspects.tool_repair`): a pen at damage 200 crafts with one redstone to
   damage 199 and with one redstone block to 191, and a pristine pen crafts
   nothing;
6. the basic lever (shapeless vanilla lever + iron nugget) -> one
   `redstonepen:basic_lever`, its simplified plain shapeless recipe;
7. taking a result puts it in the inventory and consumes the grid;
8. negative controls: a stick + a feather matches no pen recipe, and a relay
   grid with a stick in the torch cell matches no relay recipe;
9. the carried advancement files, read back with the game's own
   `/advancement` command (a revoke succeeds only when the target was
   granted, and a done one is granted back): a fresh player reads all three
   as not done, the pen craft completes `craft_redstonepen` and the display
   `craft_redstonepen_first`, and the quill craft completes
   `craft_redstonequill`.

`SELFTEST_RECIPE=1` inverts the pen's expected result on purpose,
`SELFTEST_PEN_INITIAL_WEAR=1` the crafted pen's expected damage,
`SELFTEST_PEN_REPAIR=1` the first repair's expected damage,
`SELFTEST_PEN_RECIPE_INGREDIENTS=1` the seven-block control's expected result
(it expects a pen from seven blocks, so it fails), `SELFTEST_RELAY_BACK=1` the
bridge's back-recipe result (it expects a bridge from a bridge, so it fails) and
`SELFTEST_ADVANCEMENT=1` the crafted pen advancement's expected state, so the
run must fail (`tools/e2e.sh` then exits 1): it proves the assertions can fail.

A screenshot of the table with the pen recipe in it is written to
`$SHOT_DIR/recipe-pen.png` (when `SHOT_DIR` is set) for the report's
read-open visual verdict.
"""
import json
import os
import subprocess
import sys

GRID = [100, 101, 102, 103, 104, 105, 106, 107, 108]  # row-major, 3x3
RESULT = 200

# The shaped relay recipe CCT/CCD: row 0 = 100..102, row 1 = 103..105.
RELAY_COBBLE = [100, 101, 103, 104]
RELAY_TORCH = [102]
RELAY_REDSTONE = [105]


def main():
    sock, ctl = sys.argv[1], sys.argv[2]
    x, y, z = (int(v) for v in sys.argv[3:6])
    selftest = os.environ.get("SELFTEST_RECIPE") == "1"
    selftest_repair = os.environ.get("SELFTEST_PEN_REPAIR") == "1"
    selftest_initial = os.environ.get("SELFTEST_PEN_INITIAL_WEAR") == "1"
    selftest_ingredients = os.environ.get("SELFTEST_PEN_RECIPE_INGREDIENTS") == "1"
    selftest_relay_back = os.environ.get("SELFTEST_RELAY_BACK") == "1"
    shot_dir = os.environ.get("SHOT_DIR", "")

    def run(*args):
        out = subprocess.run([ctl, "--socket", sock, *args], text=True, capture_output=True)
        try:
            return json.loads(out.stdout)
        except json.JSONDecodeError:
            raise SystemExit(f"ctl {' '.join(args)}: {out.stdout}{out.stderr}")

    def wait(ticks=2):
        run("wait", str(ticks))

    def slots():
        screen = run("screen")
        if "slots" not in screen:
            raise SystemExit(f"no menu is open: {screen}")
        return screen["slots"]

    def find(item):
        for slot in slots():
            if slot.get("item") == item and slot["slot"] < 100:
                return slot["slot"]
        raise SystemExit(f"missing ingredient {item} in the inventory: {slots()}")

    def result():
        stack = [s for s in slots() if s["slot"] == RESULT]
        if not stack or not stack[0].get("item"):
            return None
        return stack[0]

    def setup(items, clear=True):
        try:
            run("close")
        except SystemExit:
            pass
        wait(4)
        run("setblock", str(x), str(y), str(z), "minecraft:air")
        run("setblock", str(x), str(y), str(z), "minecraft:crafting_table")
        wait(2)
        run("command", f"tp @s {float(x) - 0.5} {y} {float(z) + 0.5}")
        wait(3)
        if clear:
            run("command", "clear @s")
        for item, count in items:
            run("give", item, str(count))
        wait(3)
        run("interact", str(x), str(y), str(z))
        wait(5)

    def place(item, mode, targets):
        slot = find(item)
        run("click-slot", str(slot))
        wait(1)
        for target in targets:
            if mode == "right":
                run("click-slot", str(target), "right")
            else:
                run("click-slot", str(target))
            wait(1)
        run("click-slot", str(slot))
        wait(2)

    def inv_counts():
        inv = run("inventory")
        counts = {}
        for stack in inv.get("hotbar", []) + inv.get("main", []):
            if stack.get("item"):
                counts[stack["item"]] = counts.get(stack["item"], 0) + stack.get("count", 0)
        return counts

    def grid_left():
        return [s for s in slots() if s["slot"] in GRID and s.get("item")]

    failures = []

    # The three carried advancement files live under upstream's ids; the port
    # contributes them from its code half (a content file may not write
    # data/minecraft). Their read is the game's own /advancement command:
    # revoking succeeds only when the target was granted, so a done one is
    # granted back and the read leaves the player unchanged.
    PEN_ADV = "minecraft:recipes/redstone/craft_redstonepen"
    QUILL_ADV = "minecraft:recipes/redstone/craft_redstonequill"
    FIRST_ADV = "minecraft:recipes/redstone/craft_redstonepen_first"
    selftest_adv = os.environ.get("SELFTEST_ADVANCEMENT") == "1"

    def adv_done(adv):
        reply = run("command", f"advancement revoke @s only {adv}")
        # The reply carries the five newest chat lines, newest first; the
        # command's own message is the first one.
        lines = reply.get("chat", [])
        chat = lines[0] if lines else ""
        if "Revoked" in chat:
            run("command", f"advancement grant @s only {adv}")
            return True
        if "don't have it" in chat:
            return False
        raise SystemExit(f"advancement read failed for {adv}: {chat}")

    # A clean baseline and the uncrafted control: this is a scratch world, so
    # clear every advancement and read the three as not done before any craft.
    run("command", "advancement revoke @s everything")
    wait(2)
    for adv in (PEN_ADV, QUILL_ADV, FIRST_ADV):
        if adv_done(adv):
            failures.append(f"baseline: {adv} was already done before any craft")

    def check(
        label,
        items,
        placements,
        want,
        want_count,
        take=False,
        clear=True,
        shot=None,
        want_damage=None,
    ):
        setup(items, clear=clear)
        for item, mode, targets in placements:
            place(item, mode, targets)
        if shot and shot_dir:
            reply = run("screenshot", os.path.join(shot_dir, shot))
            print(f"{label} screenshot ->", json.dumps(reply), flush=True)
        got = result()
        print(f"{label} ->", json.dumps(got), flush=True)
        if want is None:
            if got is not None:
                failures.append(f"{label}: expected an empty result, got {got}")
            return
        if not got or got.get("item") != want or got.get("count") != want_count:
            failures.append(f"{label}: expected {want_count} {want}, got {got}")
            return
        if want_damage is not None and got.get("damage", 0) != want_damage:
            failures.append(
                f"{label}: expected result damage {want_damage}, got {got.get('damage', 0)} ({got})"
            )
            return
        if take:
            run("click-slot", str(RESULT))
            wait(2)
            free = next(
                (s["slot"] for s in slots() if 9 <= s["slot"] < 36 and not s.get("item")),
                None,
            )
            if free is not None:
                run("click-slot", str(free))
                wait(2)
            counts = inv_counts()
            if counts.get(want, 0) < want_count:
                failures.append(f"{label}: {want} not in the inventory after taking: {counts}")
            if want_damage is not None:
                inv = run("inventory")
                stacks = [
                    s
                    for s in inv.get("hotbar", []) + inv.get("main", [])
                    if s.get("item") == want
                ]
                if not stacks:
                    failures.append(f"{label}: no {want} in the inventory after taking it")
                elif stacks[0].get("damage", 0) != want_damage:
                    failures.append(
                        f"{label}: the taken {want} reads damage"
                        f" {stacks[0].get('damage', 0)}, expected {want_damage}"
                    )
            left = grid_left()
            if left:
                failures.append(f"{label}: the grid was not consumed, still holds {left}")

    pen_want = "redstonepen:relay" if selftest else "redstonepen:pen"
    if selftest:
        print(
            "SELFTEST_RECIPE: expecting the pen result to be a relay (selftest, must fail)",
            flush=True,
        )
    pen_damage = 184
    if selftest_initial:
        print(
            "SELFTEST_PEN_INITIAL_WEAR: expecting the crafted pen to start pristine (selftest, must fail)",
            flush=True,
        )
        pen_damage = 0

    def check_repair(label, pen, material, want_damage, shot=None):
        """Craft a damaged pen with one repair item; `want_damage` None = no result."""
        try:
            run("close")
        except SystemExit:
            pass
        wait(4)
        run("setblock", str(x), str(y), str(z), "minecraft:air")
        run("setblock", str(x), str(y), str(z), "minecraft:crafting_table")
        wait(2)
        run("command", f"tp @s {float(x) - 0.5} {y} {float(z) + 0.5}")
        wait(3)
        run("command", "clear @s")
        run("command", f"item replace entity @s hotbar.0 with {pen}")
        run("give", material, "1")
        wait(3)
        run("interact", str(x), str(y), str(z))
        wait(5)
        place("redstonepen:pen", "left", [GRID[0]])
        place(material, "left", [GRID[4]])
        if shot and shot_dir:
            reply = run("screenshot", os.path.join(shot_dir, shot))
            print(f"{label} screenshot ->", json.dumps(reply), flush=True)
        got = result()
        print(f"{label} ->", json.dumps(got), flush=True)
        if want_damage is None:
            if got is not None:
                failures.append(f"{label}: expected an empty result, got {got}")
            return
        if not got or got.get("item") != "redstonepen:pen":
            failures.append(f"{label}: expected a repaired pen, got {got}")
            return
        damage = got.get("damage", 0)
        if damage != want_damage:
            failures.append(f"{label}: expected pen damage {want_damage}, got {damage} ({got})")
            return
        run("click-slot", str(RESULT))
        wait(2)
        free = next(
            (s["slot"] for s in slots() if 9 <= s["slot"] < 36 and not s.get("item")),
            None,
        )
        if free is not None:
            run("click-slot", str(free))
            wait(2)
        inv = run("inventory")
        pens = [
            s
            for s in inv.get("hotbar", []) + inv.get("main", [])
            if s.get("item") == "redstonepen:pen"
        ]
        if not pens:
            failures.append(f"{label}: no pen in the inventory after taking the result")
        elif pens[0].get("damage", 0) != want_damage:
            failures.append(
                f"{label}: the taken pen reads damage {pens[0].get('damage', 0)},"
                f" expected {want_damage}"
            )
        left = grid_left()
        if left:
            failures.append(f"{label}: the grid was not consumed, still holds {left}")

    check(
        "pen",
        [("minecraft:redstone_block", 8), ("minecraft:feather", 1)],
        [
            ("minecraft:redstone_block", "right", GRID[0:8]),
            ("minecraft:feather", "left", [GRID[8]]),
        ],
        pen_want,
        1,
        take=True,
        shot="recipe-pen.png",
        # upstream's pen_recipe.json: initial_durability 72 of the pen's 256.
        want_damage=None if selftest else pen_damage,
    )
    # The pen craft completes the carried pen advancement and, with the pen in
    # the inventory, the display advancement. Recipe advancements also complete
    # on the ingredient path (vanilla's reward chain), so the quill's state is
    # printed, not asserted here; its own craft is asserted below.
    if not adv_done(PEN_ADV):
        failures.append(f"the pen craft did not grant {PEN_ADV}")
    if selftest_adv:
        print(
            "SELFTEST_ADVANCEMENT: expecting the crafted pen advancement to be undone (selftest, must fail)",
            flush=True,
        )
        if adv_done(PEN_ADV):
            failures.append(f"selftest: {PEN_ADV} is done")
    if not adv_done(FIRST_ADV):
        failures.append(f"the pen in the inventory did not grant {FIRST_ADV}")
    print(f"quill advancement after the pen craft: {adv_done(QUILL_ADV)}", flush=True)
    check(
        "quill",
        [("minecraft:redstone", 8), ("minecraft:feather", 1)],
        [
            ("minecraft:redstone", "right", GRID[0:8]),
            ("minecraft:feather", "left", [GRID[8]]),
        ],
        "redstonepen:quill",
        1,
        take=True,
    )
    # Crafting the quill now unlocks its recipe and grants its advancement.
    if not adv_done(QUILL_ADV):
        failures.append(f"the quill craft did not grant {QUILL_ADV}")
    check(
        "relay",
        [
            ("minecraft:cobblestone", 4),
            ("minecraft:redstone_torch", 1),
            ("minecraft:redstone", 1),
        ],
        [
            ("minecraft:cobblestone", "right", RELAY_COBBLE),
            ("minecraft:redstone_torch", "left", RELAY_TORCH),
            ("minecraft:redstone", "left", RELAY_REDSTONE),
        ],
        "redstonepen:relay",
        1,
        take=True,
    )
    # The chain, each from the result the previous case crafted and took.
    for prev, want in (
        ("redstonepen:relay", "redstonepen:inverted_relay"),
        ("redstonepen:inverted_relay", "redstonepen:bistable_relay"),
        ("redstonepen:bistable_relay", "redstonepen:pulse_relay"),
        ("redstonepen:pulse_relay", "redstonepen:bridge_relay"),
    ):
        check(want.rsplit(":", 1)[-1], [], [(prev, "left", [GRID[4]])], want, 1, take=True, clear=False)
    # Upstream's relay_recipe_back.json: the bridge converts back into a plain
    # relay. The pulse relay - the bridge's own ingredient - is the
    # differential: its one-item grid crafts the bridge (the forward recipe),
    # never a plain relay.
    relay_back_want = "redstonepen:relay"
    if selftest_relay_back:
        print(
            "SELFTEST_RELAY_BACK: expecting a bridge relay to craft a bridge"
            " (selftest, must fail)",
            flush=True,
        )
        relay_back_want = "redstonepen:bridge_relay"
    check(
        "bridge relay back",
        [],
        [("redstonepen:bridge_relay", "left", [GRID[4]])],
        relay_back_want,
        1,
        take=True,
        clear=False,
    )
    check(
        "pulse relay (the bridge's own ingredient)",
        [("redstonepen:pulse_relay", 1)],
        [("redstonepen:pulse_relay", "left", [GRID[4]])],
        "redstonepen:bridge_relay",
        1,
        take=True,
        clear=False,
    )
    # The repair recipes (upstream's `crafting_extended_shapeless` with
    # `aspects.tool_repair`): one dust repairs 1 point, one block 9.
    repair_cases = [
        ("pen repair (redstone)", "redstonepen:pen[minecraft:damage=200]", "minecraft:redstone", 199),
        (
            "pen repair (redstone block)",
            "redstonepen:pen[minecraft:damage=200]",
            "minecraft:redstone_block",
            191,
        ),
        ("a pristine pen does not repair", "redstonepen:pen", "minecraft:redstone", None),
    ]
    for index, (label, pen, material, want_damage) in enumerate(repair_cases):
        if selftest_repair and index == 0:
            print(
                "SELFTEST_PEN_REPAIR: expecting the repaired pen to keep its damage (selftest, must fail)",
                flush=True,
            )
            want_damage = 200
        check_repair(
            label,
            pen,
            material,
            want_damage,
            shot="recipe-repair.png" if index == 0 else None,
        )
    # Negative controls: the pen needs its eight redstone blocks (the count is
    # exact: seven leave an ingredient unmatched) and a carried ingredient at
    # all (a stick is not one), and the relay needs its torch.
    pen_ingredients_want = None
    pen_ingredients_count = 0
    if selftest_ingredients:
        print(
            "SELFTEST_PEN_RECIPE_INGREDIENTS: expecting seven blocks to craft the pen (selftest, must fail)",
            flush=True,
        )
        pen_ingredients_want = pen_want
        pen_ingredients_count = 1
    check(
        "seven redstone blocks and a feather",
        [("minecraft:redstone_block", 7), ("minecraft:feather", 1)],
        [
            ("minecraft:redstone_block", "right", GRID[0:7]),
            ("minecraft:feather", "left", [GRID[8]]),
        ],
        pen_ingredients_want,
        pen_ingredients_count,
    )
    check(
        "wrong pen ingredients",
        [("minecraft:stick", 1), ("minecraft:feather", 1)],
        [
            ("minecraft:stick", "left", [GRID[0]]),
            ("minecraft:feather", "left", [GRID[4]]),
        ],
        None,
        0,
    )
    check(
        "wrong relay ingredients",
        [
            ("minecraft:cobblestone", 4),
            ("minecraft:stick", 1),
            ("minecraft:redstone", 1),
        ],
        [
            ("minecraft:cobblestone", "right", RELAY_COBBLE),
            ("minecraft:stick", "left", RELAY_TORCH),
            ("minecraft:redstone", "left", RELAY_REDSTONE),
        ],
        None,
        0,
    )
    # Upstream's basic_gauge_recipe.json: GGG/GRG/GGG (8 glass panes +
    # 1 redstone) -> 3 basic gauges. Put the ingredients into explicit hotbar
    # slots so the right-click distribution uses the same hotbar path as the
    # pen recipe's eight redstone blocks.
    try:
        run("close")
    except SystemExit:
        pass
    wait(4)
    run("setblock", str(x), str(y), str(z), "minecraft:air")
    run("setblock", str(x), str(y), str(z), "minecraft:crafting_table")
    wait(2)
    run("command", f"tp @s {float(x) - 0.5} {y} {float(z) + 0.5}")
    wait(3)
    run("command", "clear @s")
    run("command", "item replace entity @s hotbar.0 with minecraft:glass_pane 8")
    run("command", "item replace entity @s hotbar.1 with minecraft:redstone 1")
    wait(3)
    run("interact", str(x), str(y), str(z))
    wait(5)
    place(
        "minecraft:glass_pane",
        "right",
        [GRID[0], GRID[1], GRID[2], GRID[3], GRID[5], GRID[6], GRID[7], GRID[8]],
    )
    place("minecraft:redstone", "left", [GRID[4]])
    if shot_dir:
        reply = run("screenshot", os.path.join(shot_dir, "recipe-gauge.png"))
        print(f"basic gauge screenshot -> {json.dumps(reply)}", flush=True)
    print(f"basic gauge grid -> {json.dumps([s for s in slots() if s['slot'] in GRID])}", flush=True)
    got = result()
    print(f"basic gauge -> {json.dumps(got)}", flush=True)
    if not got or got.get("item") != "redstonepen:basic_gauge" or got.get("count") != 3:
        failures.append(f"basic gauge: expected 3 redstonepen:basic_gauge, got {got}")
    else:
        run("click-slot", str(RESULT))
        wait(2)
        free = next(
            (s["slot"] for s in slots() if 9 <= s["slot"] < 36 and not s.get("item")),
            None,
        )
        if free is not None:
            run("click-slot", str(free))
            wait(2)
        if inv_counts().get("redstonepen:basic_gauge", 0) < 3:
            failures.append("basic gauge: the result was not in the inventory after taking it")
        if grid_left():
            failures.append(f"basic gauge: the grid was not consumed, still holds {grid_left()}")

    # Upstream's basic_lever_recipe.json: lever + iron_nugget -> one basic lever.
    # Its extended shapeless recipe adds only tooltip aspects, so the port
    # carries it as plain minecraft:crafting_shapeless.
    try:
        run("close")
    except SystemExit:
        pass
    wait(4)
    run("setblock", str(x), str(y), str(z), "minecraft:air")
    run("setblock", str(x), str(y), str(z), "minecraft:crafting_table")
    wait(2)
    run("command", f"tp @s {float(x) - 0.5} {y} {float(z) + 0.5}")
    wait(3)
    run("command", "clear @s")
    run("command", "item replace entity @s hotbar.0 with minecraft:lever 1")
    run("command", "item replace entity @s hotbar.1 with minecraft:iron_nugget 1")
    wait(3)
    run("interact", str(x), str(y), str(z))
    wait(5)
    place("minecraft:lever", "left", [GRID[0]])
    place("minecraft:iron_nugget", "left", [GRID[1]])
    if shot_dir:
        reply = run("screenshot", os.path.join(shot_dir, "recipe-basic-lever.png"))
        print(f"basic lever screenshot -> {json.dumps(reply)}", flush=True)
    print(f"basic lever grid -> {json.dumps([s for s in slots() if s['slot'] in GRID])}", flush=True)
    got = result()
    print(f"basic lever -> {json.dumps(got)}", flush=True)
    if not got or got.get("item") != "redstonepen:basic_lever" or got.get("count") != 1:
        failures.append(f"basic lever: expected 1 redstonepen:basic_lever, got {got}")
    else:
        run("click-slot", str(RESULT))
        wait(2)
        free = next(
            (s["slot"] for s in slots() if 9 <= s["slot"] < 36 and not s.get("item")),
            None,
        )
        if free is not None:
            run("click-slot", str(free))
            wait(2)
        if inv_counts().get("redstonepen:basic_lever", 0) < 1:
            failures.append("basic lever: the result was not in the inventory after taking it")
        if grid_left():
            failures.append(f"basic lever: the grid was not consumed, still holds {grid_left()}")

    if failures:
        for failure in failures:
            print(f"FAIL: {failure}", file=sys.stderr)
        raise SystemExit(1)
    print(
        "PASS: the pen (eight redstone blocks and a feather, damage 184 from its"
        " initial_durability; seven blocks make nothing), the relay and the"
        " relay->inverted->bistable->pulse->bridge chain craft in a crafting table"
        " (results taken, grid consumed), one dust repairs the pen by 1 and one"
        " redstone block by 9, a pristine pen repairs nothing, and the"
        " the basic lever crafts from a vanilla lever and an iron nugget, and the"
        " wrong-ingredient controls stay empty"
    )


if __name__ == "__main__":
    main()
