#!/usr/bin/env python3
"""Craft the Redstone Pen port's carried recipes in a real crafting table.

Called by `tools/e2e.sh` against the open game's control socket. Opens a real
crafting table (`setblock` + `interact`), uses the harness's crafting grid
(`ctl screen`: slots 100-108 row-major, result 200), and asserts:

1. the pen (shapeless redstone block + feather) -> one `redstonepen:pen`;
2. the quill (shapeless eight redstone + feather) -> one `redstonepen:quill`;
3. the relay (shaped `CCT`/`CCD`: four cobblestone, a redstone torch and
   redstone) -> one `redstonepen:relay`;
4. the variant chain from the crafted relay: relay -> inverted -> bistable ->
   pulse -> bridge (each a one-item shapeless recipe) -> one each;
5. taking a result puts it in the inventory and consumes the grid;
6. negative controls: a stick + a feather matches no pen recipe, and a relay
   grid with a stick in the torch cell matches no relay recipe.

`SELFTEST_RECIPE=1` inverts the pen's expected result on purpose, so the run
must fail (`tools/e2e.sh` then exits 1): it proves the assertion can fail.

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

    def check(label, items, placements, want, want_count, take=False, clear=True, shot=None):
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
            left = grid_left()
            if left:
                failures.append(f"{label}: the grid was not consumed, still holds {left}")

    pen_want = "redstonepen:relay" if selftest else "redstonepen:pen"
    if selftest:
        print(
            "SELFTEST_RECIPE: expecting the pen result to be a relay (selftest, must fail)",
            flush=True,
        )

    check(
        "pen",
        [("minecraft:redstone_block", 1), ("minecraft:feather", 1)],
        [
            ("minecraft:redstone_block", "left", [GRID[0]]),
            ("minecraft:feather", "left", [GRID[4]]),
        ],
        pen_want,
        1,
        take=True,
        shot="recipe-pen.png",
    )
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
    # Negative controls: the pen needs its redstone block, the relay its torch.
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

    if failures:
        for failure in failures:
            print(f"FAIL: {failure}", file=sys.stderr)
        raise SystemExit(1)
    print(
        "PASS: the pen, the relay and the relay->inverted->bistable->pulse->bridge "
        "chain craft in a crafting table (results taken, grid consumed), and the "
        "wrong-ingredient controls stay empty"
    )


if __name__ == "__main__":
    main()
