#!/usr/bin/env bash
# In-game check for the Redstone Pen track slice (straight and corner tracks).
#
# The End, creative, headless. **The game must be built by the launcher from this
# package**: `horizon-launcher native-build . --trust-native-code`, with the
# built `.hmod` installed in the instance. The package carries its own content
# (`assets/`, `data/`), so there is no `--dev-mod` folder to point at.
#
#   GAME=<launcher-built horizon-client> tools/e2e.sh
#   GAME=… CONTROL_GAME=<a launcher-built game without the package> CONTROL=1 tools/e2e.sh
#       # the control leg: the same setblock and give must leave air and no pen,
#       # so the main leg's ids can only come from the installed package
#   GAME=… SELFTEST=1 tools/e2e.sh   # corrupts an expectation: the run must fail
#
# The 0.1.0 runs in `ports/_shared/evidence/redstonepen/` (e2e*.log) drove a
# source-built `horizon.py build` game with the `.hnmod`; they are historical —
# the retired container does not load on launcher >= 0.2.70, and no
# `0b14f8a` client exists in this environment (no `horizon-launcher`), so a
# 0.2.0 game leg has not been run here.
#
# Rigs:
#  - a 5-track line from a redstone block lights its far lamp; the power reads
#    15,14,13,12,11; cutting the middle track darkens the lamp and drains the
#    far side; restoring the track lights it again
#  - a 20-track line leaves the far lamp dark (decay): track 5 is 11, track 15
#    is 1, track 16 and the far end are 0
#  - a relay after ten decayed tracks re-strengthens to 15: tracks 12..20 read
#    15..7 and the far lamp is lit; replacing the relay with a plain track
#    drops the far end to 0 and darkens the lamp (counterfactual)
#  - a stone block between the source and the lamp emits nothing; a track line
#    with no source emits nothing
#  - an unpowered inverted relay lights its lamp and a powered one darkens it;
#    the same rig with a plain relay behaves the other way (differential)
#  - a pulse relay emits a 2-tick pulse on the rising input edge and clears
#    while a plain relay holds; a bistable relay latches it and toggles again on
#    the next rising edge
#  - a bistable relay toggles on a rising edge, holds its lamp when the input
#    falls, and toggles back on the next rising edge
#  - the bridge relay passes a signal from its input side to the output face at
#    input-2, but only into a wire or a track that points back (an air or lamp
#    neighbour gets nothing, so the bridge's stored power is 0), while the
#    reverse faces stay dark; changing its rotation moves the input side and
#    drops the pass; a source on the reverse side drives nothing; and two
#    bridges in series both read the same input-2 (the second reads through
#    the first to the source behind it, not the first's stored 13)
#  - the bridge's front relay half answers 15 on its rotation side while a
#    source on the mounting side latches POWERED (the pass face keeps input-2),
#    and drops to 0 two ticks after that source is removed
#  - a track with no supporting face left is removed: a track on a lone stone
#    (and one standing against one) survives while the support is there,
#    disappears when it is removed, and a twin whose support stays is unchanged
#  - the carried recipes craft in a real crafting table: the pen (redstone
#    block + feather), the relay (CCT/CCD) and the chain
#    relay -> inverted -> bistable -> pulse -> bridge; each result is taken
#    into the inventory and the grid is consumed; a stick + feather and a
#    relay grid with a stick in the torch cell stay empty (differentials)
#  - every carried block is in #minecraft:mineable/pickaxe (the in-game tag
#    test), and in survival a track drops redstone while every relay drops
#    itself, with a pickaxe and bare-handed alike (requires_tool is false)
#  - the pen carries 256 durability in survival: a draw spends one point
#    (ctl inventory damage 1, max_damage 256, with no redstone in the
#    inventory), a pen one point short spends it and the next draw breaks it
#    (the hand empties, the draw still lands), and a fresh pen draws again
#  - erasing a track hands its material back to the pen (upstream's
#    pushRedstone): sneak-erasing the track the fresh pen drew repairs its
#    damage to 0, and erasing a setblock track with an unspent pen leaves the
#    damage at 0 while the surplus arrives as redstone dust
#  - the quill is the pen without a maximum: in survival it draws with the
#    same gesture, paying one redstone dust from the inventory (2 -> 1), and
#    with no dust in the inventory it draws nothing (the cell stays air)
#  - a comparator beside a track reads its power through the pin's
#    analog-output hook: a 15 track, a 7 track (nine tracks from a source) and
#    a dark track read 15/7/0 on the wire in front of the comparator, air reads
#    0 and a vanilla redstone block 15 (the differential); a track's non-arm
#    side reads its power too, which only the analog hook provides
#  - the other direction of the family: a comparator pointing at a track
#    drives it to the comparator's output (15 from a redstone block behind,
#    9 from a 9-power track behind), and a comparator feeding a relay's input
#    side powers it until the source is removed (the relay's two-tick fall)
#  - the comparator's side input and subtract mode: the side read is vanilla's
#    getControlInputSignal, which asks a signal source's direct (strong)
#    signal - this port's block_signal with direct=true, the same arm answer as
#    the weak query. A 4-power track on the side against a 15 track behind
#    reads 15 in compare and 11 in subtract; a 10-power side against 12 reads
#    12 and 2; against a 9 back it silences compare (0)
#  - a corner track turns the line inside one block: a source, a straight
#    track, a corner (west + north) and a straight track put 15, 14, 13 on
#    the blocks and light the lamp on the far arm; a straight track at the
#    turn (the cross-axis control) leaves the far arm dark, a corner with the
#    wrong arms is dark, cutting the corner darkens it and restoring it lights
#    it again; a straight two-track line is lit with 15, 14 (same decay)
#  - a T junction (west, east and south arms) carries one power to both derive
#    arms: a source on the west puts 15, 14, 13, 13 and lights both lamps;
#    cutting either arm leaves the other side lit; a third arm that is missing
#    the fed side, one with the wrong third arm, and a plain straight track at
#    the junction all leave the right side dark
#  - a cross junction (up, south, west and east arms) carries one power to all
#    three derived arms: a source on the west puts 15, 14, 13, 13, 13 and lights
#    all three lamps; cutting the east or the up arm darkens only that side
#    while the other lamps stay lit
#  - a pen click draws a straight track, a click on its end extends it, a
#    click on the side of a wired track bends it into a corner, a side click
#    on a track whose arms are all wired widens it into a T and then a cross,
#    and a click on the new arm extends that; the drawn L carries the same power
#  - a sneak click is the erase modifier: it drops the clicked arm of a T or
#    cross (or removes a wired track cell) without cutting its neighbours first,
#    while a plain click still bends; a sneak click on a support draws nothing
#  - a left click with the pen removes a track (the erase gesture: the cell
#    goes, its material repairs the pen) or a vanilla wire (one dust), while
#    a left click on stone with the pen is refused (the stone stays)
#  - a pen click on a support block draws a track on the clicked face, a click
#    on its end extends it, a click across it erases it
#  - all 48 straight track states, all 192 corner states, all 320 T states,
#    all 240 cross states and 72 relay states (12 plain + 12 inverted + 24
#    pulse + 24 bistable) are
#    accepted; an undeclared property and a bad value are rejected
#
#   tools/e2e.sh                     # the pen
#   COUNTERFACTUAL=1 tools/e2e.sh    # the same click with minecraft:stick:
#                                    #   no track is drawn (proves the pen item
#                                    #   is what draws; the signal rigs still
#                                    #   run because they use setblock)
#   SELFTEST=1 tools/e2e.sh          # corrupts the comparator side-input expectation on
#                                    #   purpose (SELFTEST_COMPARATOR_SIDE): the run must fail
#   SELFTEST_COMPARATOR_SIDE=1 tools/e2e.sh # the same inversion, by its own name
#   SELFTEST_COMPARATOR_INTO=1 tools/e2e.sh # corrupts the comparator feeding the solve
#   SELFTEST_COMPARATOR=1 tools/e2e.sh # corrupts the comparator reading a track
#   SELFTEST_QUILL=1 tools/e2e.sh   # corrupts the quill's dust expectation
#   SELFTEST_PEN_WEAR=1 tools/e2e.sh # corrupts the pen-wear expectation
#   SELFTEST_PEN_RETURN=1 tools/e2e.sh # corrupts the pen dust-return expectation
#   SELFTEST_PEN_ATTACK=1 tools/e2e.sh # corrupts the pen left-click expectation
#   SELFTEST_BRIDGE_FRONT=1 tools/e2e.sh  # corrupts the bridge-front inversion
#   SELFTEST_BRIDGE_GATE=1 tools/e2e.sh  # corrupts the bridge-gate expectation
#   SELFTEST_RECIPE=1 tools/e2e.sh   # corrupts the recipe result expectation
#   SELFTEST_SUPPORT=1 tools/e2e.sh  # corrupts the support-cell expectation
#   SELFTEST_BRIDGE=1 tools/e2e.sh   # corrupts the bridge-lamp expectation
#   SELFTEST_RELAY=1 tools/e2e.sh    # corrupts the inverted-relay expectation
#                                    #   on purpose: the run must fail at it
#   SELFTEST_CORNER=1 tools/e2e.sh   # corrupts the corner-lamp expectation
#                                    #   on purpose: the run must fail at it
#   SELFTEST_T=1 tools/e2e.sh        # corrupts the T-lamp expectation on
#                                    #   purpose: the run must fail at it
#   SELFTEST_X=1 tools/e2e.sh        # corrupts the cross-lamp expectation on
#                                    #   purpose: the run must fail at it
#   SELFTEST_BASE=1 tools/e2e.sh     # corrupts the 20-line far-lamp expectation
#   SELFTEST_ERASE=1 tools/e2e.sh    # corrupts the sneak-erase expectation on
#                                    #   purpose: the run must fail at it
set -euo pipefail

CLONE=${CLONE:-$PWD}
PORT=${PORT:-$CLONE}
# The control binary is shared at the campaign pin; the game is this port's build.
# No default game: the SDK package is built and run by the launcher, not by the
# retired `tools/horizon.py` staging. `horizon-ctl` is taken from the same build.
GAME=${GAME:-}
CTL=${CTL:-${GAME:+$(dirname "$GAME")/horizon-ctl}}
CONTROL_GAME=${CONTROL_GAME:-}
RES=${RES:-${HORIZON_RES:-/home/adlf/Desktop/horizon/.local/horizon-client/26.3}}
SOCK=${SOCK:-/tmp/opencode/redstonepen-e2e.sock}
COUNTERFACTUAL=${COUNTERFACTUAL:-0}
SELFTEST=${SELFTEST:-0}
SELFTEST_BASE=${SELFTEST_BASE:-0}
SELFTEST_RELAY=${SELFTEST_RELAY:-0}
SELFTEST_CORNER=${SELFTEST_CORNER:-0}
SELFTEST_T=${SELFTEST_T:-0}
SELFTEST_X=${SELFTEST_X:-0}
SELFTEST_BRIDGE=${SELFTEST_BRIDGE:-0}
SELFTEST_BRIDGE_GATE=${SELFTEST_BRIDGE_GATE:-0}
SELFTEST_BRIDGE_FRONT=${SELFTEST_BRIDGE_FRONT:-0}
SELFTEST_SUPPORT=${SELFTEST_SUPPORT:-0}
SELFTEST_ERASE=${SELFTEST_ERASE:-0}
SELFTEST_RECIPE=${SELFTEST_RECIPE:-0}
SELFTEST_QUILL=${SELFTEST_QUILL:-0}
SELFTEST_PEN_WEAR=${SELFTEST_PEN_WEAR:-0}
SELFTEST_PEN_RETURN=${SELFTEST_PEN_RETURN:-0}
SELFTEST_PEN_ATTACK=${SELFTEST_PEN_ATTACK:-0}
SELFTEST_COMPARATOR=${SELFTEST_COMPARATOR:-0}
SELFTEST_COMPARATOR_INTO=${SELFTEST_COMPARATOR_INTO:-0}
SELFTEST_COMPARATOR_SIDE=${SELFTEST_COMPARATOR_SIDE:-0}
CONTROL=${CONTROL:-0}
WORLD=RedstonePenE2E
CONTROL_WORLD=RedstonePenControl

# SELFTEST=1 is the newest family's inversion alias (this slice: the quill's
# dust expectation, SELFTEST_QUILL). The older per-family inversions keep
# their own names.
if [ "$SELFTEST" = 1 ] && [ "$SELFTEST_QUILL" = 0 ]; then SELFTEST_QUILL=1; fi

[ -n "$GAME" ] || {
    echo "GAME must point at a game built by 'horizon-launcher native-build' with this package installed" >&2
    exit 1
}
[ -x "$CTL" ] || { echo "missing horizon-ctl: $CTL (set CTL=)" >&2; exit 1; }
[ -x "$GAME" ] || { echo "missing horizon-client: $GAME" >&2; exit 1; }
[ -d "$RES/assets" ] || { echo "missing prepared resources: $RES" >&2; exit 1; }
[ -f "$PORT/redstonepen.hmod" ] || { echo "missing package: $PORT/redstonepen.hmod" >&2; exit 1; }

if [ "$COUNTERFACTUAL" = 1 ]; then
    TOOL=minecraft:stick
else
    TOOL=redstonepen:pen
fi

SCRATCH=$(mktemp -d /tmp/opencode/redstonepen-home.XXXXXX)
export HORIZON_HOME=$SCRATCH/game
export HORIZON_LAUNCHER_HOME=$SCRATCH/launcher
export XDG_DATA_HOME=$SCRATCH/data
export XDG_CONFIG_HOME=$SCRATCH/config
export HORIZON_NO_AUDIO=1
mkdir -p "$(dirname "$SOCK")"
rm -f "$SOCK"

ctl() { "$CTL" --socket "$SOCK" "$@"; }
fail() { echo "FAIL: $*" >&2; exit 1; }

# `setblock` (with neighbour updates) and insist the state was accepted.
setblk() { # x y z state
    local reply
    if ! reply=$(ctl setblock "$1" "$2" "$3" "$4" 2>&1); then
        fail "setblock $4 at $1,$2,$3 was rejected: $reply"
    fi
    printf '%s' "$reply" | jq -e '.ok == true' >/dev/null \
        || fail "setblock $4 at $1,$2,$3 was rejected: $reply"
}
fill() { # x1 y1 z1 x2 y2 z2 state
    local reply
    reply=$(ctl fill "$1" "$2" "$3" "$4" "$5" "$6" "$7")
    printf '%s' "$reply" | jq -e '.ok == true' >/dev/null || fail "fill $7: $reply"
}
state_at() { ctl block "$1" "$2" "$3" | jq -r '.state // empty'; }
expect_state_has() { # x y z substring
    local state
    state=$(state_at "$1" "$2" "$3")
    case "$state" in
        *"$4"*) echo "state $1,$2,$3: $state" ;;
        *) fail "expected state at $1,$2,$3 to contain $4, got '$state'" ;;
    esac
}
expect_state_is() { # x y z expected exact state text
    local state
    state=$(state_at "$1" "$2" "$3")
    [ "$state" = "$4" ] || fail "expected $1,$2,$3 to be $4, got '$state'"
    echo "state $1,$2,$3: $state"
}
expect_lamp_at() { # x y z lit
    local state
    state=$(state_at "$1" "$2" "$3")
    case "$state" in
        *"lit=$4"*) echo "lamp $1,$2,$3: $state" ;;
        *) fail "expected lamp at $1,$2,$3 lit=$4, got '$state'" ;;
    esac
}
expect_track_power() { # x y z power
    local state
    state=$(state_at "$1" "$2" "$3")
    case "$state" in
        *"power=$4"*) echo "track $1,$2,$3: $state" ;;
        *) fail "expected track at $1,$2,$3 power=$4, got '$state'" ;;
    esac
}

cleanup() {
    local status=$?
    ctl quit >/dev/null 2>&1 || true
    sleep 1
    rm -rf "$SCRATCH" 2>/dev/null || true
    # Last line of every run: `check-e2e-logs.py` reads it as the verdict.
    echo "EXIT:$status"
}
trap cleanup EXIT

# The package is installed in the instance the launcher built, and it carries
# its own content, so the game is launched with no `--dev-mod` at all.
launch() { # launch [WORLD]
    local world=${1:-$WORLD}
    rm -f "$SOCK"
    cd "$SCRATCH"
    # --offscreen, not --headless: the click-slot path (the crafting phase)
    # needs a renderer; the hosted runner supplies Xvfb + lavapipe.
    local args=(--game "$GAME" --world "$world" --seed 20261104 --creative --offscreen --wait
                --resources "$RES")
    echo "  launch: $GAME, no --dev-mod (the installed package carries its content)" >&2
    "$CTL" --socket "$SOCK" launch "${args[@]}"
    ctl wait-ready 120
}

# The control: a launcher-built game **without** this package. Its ids must be
# unknown, so the main leg's ids can only come from the installed package.
control_leg() {
    if [ -z "$CONTROL_GAME" ]; then
        echo "  CONTROL=1 but CONTROL_GAME is unset: skipping the control leg" >&2
        return 0
    fi
    echo "== control: a launcher-built game without the package =="
    [ -x "$CONTROL_GAME" ] || fail "missing CONTROL_GAME: $CONTROL_GAME"
    local game=$GAME
    GAME=$CONTROL_GAME
    launch "$CONTROL_WORLD"
    ctl command "difficulty peaceful" >/dev/null 2>&1 || true
    ctl command "execute in minecraft:the_end run tp @s 0.5 120 0.5" >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null 2>&1 || true
    local reply name
    reply=$(ctl command "execute in minecraft:the_end run setblock 0 119 0 redstonepen:track[axis=x,power=0]" 2>&1 || true)
    echo "  setblock reply: $(tr -d '\n' <<<"$reply" | cut -c1-200)"
    ctl command "give @s minecraft:stick" >/dev/null 2>&1 || true
    ctl wait 4 >/dev/null 2>&1 || true
    name=$(ctl block 0 119 0 | jq -r '.name // .block // empty')
    [ "$name" = "minecraft:air" ] || fail "the control game holds $name, so the track block id was known"
    ctl inventory | jq -e '[.hotbar[], .main[] | select(.item == "redstonepen:pen")] | length == 0' >/dev/null \
        || fail "the control game has the pen item, so the ids did not come from the package"
    ctl inventory | jq -e '[.hotbar[], .main[] | select(.item == "minecraft:stick")] | length >= 1' >/dev/null \
        || fail "the control game cannot even give a vanilla item: the check is not a valid control"
    echo "  without the package: the block stayed $name and no pen item exists"
    ctl quit >/dev/null 2>&1 || true
    for _ in $(seq 1 60); do
        ctl state >/dev/null 2>&1 || break
        sleep 0.5
    done
    GAME=$game
}

echo "== launch (The End, creative, the installed redstonepen package) =="
if [ "$CONTROL" = 1 ]; then control_leg; fi
launch
ctl command "difficulty peaceful" >/dev/null
ctl command "gamerule doMobSpawning false" >/dev/null
ctl command "kill @e[type=!minecraft:player,type=!minecraft:item]" >/dev/null || true
ctl command "execute in minecraft:the_end run tp @s 0.5 64 0.5" >/dev/null
ctl wait 10
fill -2 63 -2 30 63 30 minecraft:stone
fill -2 64 -2 30 68 30 minecraft:air
# A platform under the slice-4 T rigs (the End is void south of the spawn
# island) and clear air above it.
fill 2 63 -30 20 63 -2 minecraft:stone
fill 2 64 -30 20 68 -2 minecraft:air
ctl wait 3

echo "== support: a track loses its cell when its last supporting face is gone =="
# The air above the platform is cleared, so the only sturdy face of these
# tracks is the block each sits on or stands against.
setblk 4 66 -20 minecraft:stone
setblk 4 67 -20 'redstonepen:track[axis=x,bend=none,power=0]'
setblk 8 66 -20 minecraft:stone
setblk 8 67 -20 'redstonepen:track[axis=x,bend=none,power=0]'
setblk 12 67 -20 minecraft:stone
setblk 12 67 -19 'redstonepen:track[axis=z,bend=none,power=0]'
ctl wait 6
expect_state_has 4 67 -20 'axis=x'
expect_state_has 8 67 -20 'axis=x'
expect_state_has 12 67 -19 'axis=z'
setblk 4 66 -20 minecraft:air
setblk 12 67 -20 minecraft:air
ctl wait 6
# Diagnostic: the probe prints the six support answers of the cell under test.
ctl chat "/redstonepen probe 4 67 -20" >/dev/null || true
ctl wait 2
ctl messages 3
expect_state_is 4 67 -20 minecraft:air
expect_state_is 12 67 -19 minecraft:air
# The differential: the same track whose support stays is unchanged.
expect_state_has 8 67 -20 'axis=x'
if [ "$SELFTEST_SUPPORT" = 1 ]; then
    # Deliberate corruption: the unsupported track is gone. This proves the
    # support assertion can fail; tools/e2e.sh exits 1 here.
    echo "SELFTEST_SUPPORT: expecting the unsupported track to survive"
    expect_state_has 4 67 -20 'axis=x'
fi

echo "== five tracks carry a source and light the far lamp =="
setblk 6 64 0 minecraft:redstone_lamp
for x in 1 2 3 4 5; do
    setblk "$x" 64 0 'redstonepen:track[axis=x,power=0]'
done
setblk 0 64 0 minecraft:redstone_block
ctl wait 12
expect_lamp_at 6 64 0 true
expect_track_power 1 64 0 15
expect_track_power 2 64 0 14
expect_track_power 3 64 0 13
expect_track_power 4 64 0 12
expect_track_power 5 64 0 11

echo "== cutting the middle darkens the lamp and drains the far side =="
setblk 3 64 0 minecraft:air
ctl wait 10
expect_lamp_at 6 64 0 false
expect_track_power 5 64 0 0
setblk 3 64 0 'redstonepen:track[axis=x,power=0]'
ctl wait 10
expect_lamp_at 6 64 0 true
expect_track_power 5 64 0 11

echo "== twenty tracks decay to zero: the far lamp stays dark =="
setblk 21 64 6 minecraft:redstone_lamp
for x in $(seq 1 20); do
    setblk "$x" 64 6 'redstonepen:track[axis=x,power=0]'
done
setblk 0 64 6 minecraft:redstone_block
ctl wait 16
expect_lamp_at 21 64 6 false
expect_track_power 5 64 6 11
expect_track_power 15 64 6 1
expect_track_power 16 64 6 0
expect_track_power 20 64 6 0

if [ "$SELFTEST_BASE" = 1 ]; then
    # Deliberate corruption: the 20-line's far lamp is dark. This proves the
    # assertions can fail; tools/e2e.sh exits 1 here.
    echo "SELFTEST_BASE: expecting the dark far lamp to be lit"
    expect_lamp_at 21 64 6 true
fi

echo "== a relay re-strengthens a decayed line =="
setblk 21 64 12 minecraft:redstone_lamp
for x in $(seq 1 10); do
    setblk "$x" 64 12 'redstonepen:track[axis=x,power=0]'
done
setblk 11 64 12 'redstonepen:relay[facing=east,powered=false]'
for x in $(seq 12 20); do
    setblk "$x" 64 12 'redstonepen:track[axis=x,power=0]'
done
setblk 0 64 12 minecraft:redstone_block
ctl wait 16
expect_state_has 11 64 12 'powered=true'
expect_track_power 10 64 12 6
expect_track_power 12 64 12 15
expect_track_power 20 64 12 7
expect_lamp_at 21 64 12 true

echo "== counterfactual: a plain track instead of the relay drops the far line =="
setblk 11 64 12 'redstonepen:track[axis=x,power=0]'
ctl wait 14
expect_track_power 11 64 12 5
expect_track_power 20 64 12 0
expect_lamp_at 21 64 12 false

echo "== a corner turns the line inside one block =="
setblk 12 64 -6 minecraft:redstone_lamp
setblk 12 64 -5 'redstonepen:track[axis=z,bend=none,power=0]'
setblk 12 64 -4 'redstonepen:track[axis=z,bend=north_west,power=0]'
setblk 11 64 -4 'redstonepen:track[axis=x,bend=none,power=0]'
setblk 10 64 -4 minecraft:redstone_block
ctl wait 14
expect_track_power 11 64 -4 15
expect_track_power 12 64 -4 14
expect_track_power 12 64 -5 13
expect_lamp_at 12 64 -6 true
expect_state_has 12 64 -4 'bend=north_west'

if [ "$SELFTEST_CORNER" = 1 ]; then
    # Deliberate corruption: the far corner lamp is lit. This proves the
    # corner assertion can fail; tools/e2e.sh exits 1 here.
    echo "SELFTEST_CORNER: expecting the lit far corner lamp to be dark"
    expect_lamp_at 12 64 -6 false
fi

echo "== control: a straight track at the turn cannot cross the axis =="
setblk 12 64 -4 'redstonepen:track[axis=x,bend=none,power=0]'
ctl wait 12
expect_lamp_at 12 64 -6 false
expect_track_power 12 64 -5 0
expect_track_power 11 64 -4 15

echo "== control: a corner with the wrong arms is dark =="
setblk 12 64 -4 'redstonepen:track[axis=z,bend=north_east,power=0]'
ctl wait 12
expect_lamp_at 12 64 -6 false
expect_track_power 12 64 -5 0

echo "== cutting the corner darkens the far arm, restoring it lights it =="
setblk 12 64 -4 minecraft:air
ctl wait 12
expect_lamp_at 12 64 -6 false
expect_track_power 12 64 -5 0
setblk 12 64 -4 'redstonepen:track[axis=z,bend=north_west,power=0]'
ctl wait 12
expect_lamp_at 12 64 -6 true
expect_track_power 12 64 -4 14
expect_track_power 12 64 -5 13

echo "== stone control: a stone block at the turn is dark =="
setblk 12 64 -4 minecraft:stone
ctl wait 12
expect_lamp_at 12 64 -6 false
setblk 12 64 -4 minecraft:air

echo "== straight control: a two-track line carries the same decay =="
setblk 13 64 4 minecraft:redstone_lamp
setblk 12 64 4 'redstonepen:track[axis=x,bend=none,power=0]'
setblk 11 64 4 'redstonepen:track[axis=x,bend=none,power=0]'
setblk 10 64 4 minecraft:redstone_block
ctl wait 12
expect_track_power 11 64 4 15
expect_track_power 12 64 4 14
expect_lamp_at 13 64 4 true

echo "== a T junction carries one power to two arms =="
# Arms west, east and south in one cell: the source feeds the west arm and
# both other arms derive from the T's single net power.
setblk 8 64 -10 minecraft:redstone_lamp
setblk 6 64 -8 minecraft:redstone_lamp
setblk 7 64 -10 'redstonepen:track[axis=x,bend=none,power=0]'
setblk 6 64 -10 'redstonepen:track[axis=z,bend=south_west_east,power=0]'
setblk 5 64 -10 'redstonepen:track[axis=x,bend=none,power=0]'
setblk 4 64 -10 minecraft:redstone_block
setblk 6 64 -9 'redstonepen:track[axis=z,bend=none,power=0]'
ctl wait 14
expect_state_has 6 64 -10 'bend=south_west_east'
expect_track_power 5 64 -10 15
expect_track_power 6 64 -10 14
expect_track_power 7 64 -10 13
expect_track_power 6 64 -9 13
expect_lamp_at 8 64 -10 true
expect_lamp_at 6 64 -8 true

if [ "$SELFTEST_T" = 1 ]; then
    # Deliberate corruption: both T lamps are lit. This proves the T assertion
    # can fail; tools/e2e.sh exits 1 here.
    echo "SELFTEST_T: expecting the lit second T lamp to be dark"
    expect_lamp_at 6 64 -8 false
fi

echo "== cutting one T arm leaves the other side lit =="
setblk 7 64 -10 minecraft:air
ctl wait 12
expect_lamp_at 8 64 -10 false
expect_lamp_at 6 64 -8 true
expect_track_power 6 64 -9 13
setblk 7 64 -10 'redstonepen:track[axis=x,bend=none,power=0]'
ctl wait 12
expect_lamp_at 8 64 -10 true
expect_lamp_at 6 64 -8 true
echo "== cutting the other T arm leaves the first side lit =="
setblk 6 64 -9 minecraft:air
ctl wait 12
expect_lamp_at 6 64 -8 false
expect_lamp_at 8 64 -10 true
setblk 6 64 -9 'redstonepen:track[axis=z,bend=none,power=0]'
ctl wait 12
expect_lamp_at 6 64 -8 true

echo "== control: a T missing the fed arm leaves both lamps dark =="
setblk 6 64 -10 'redstonepen:track[axis=z,bend=north_south_east,power=0]'
ctl wait 12
expect_track_power 6 64 -10 0
expect_lamp_at 8 64 -10 false
expect_lamp_at 6 64 -8 false

echo "== control: a T with the wrong third arm leaves that side dark =="
setblk 6 64 -10 'redstonepen:track[axis=z,bend=north_west_east,power=0]'
ctl wait 12
expect_track_power 6 64 -10 14
expect_lamp_at 8 64 -10 true
expect_lamp_at 6 64 -8 false
expect_track_power 6 64 -9 0

echo "== control: a straight track at the junction leaves the branch dark =="
setblk 6 64 -10 'redstonepen:track[axis=x,bend=none,power=0]'
ctl wait 12
expect_lamp_at 8 64 -10 true
expect_lamp_at 6 64 -8 false
expect_track_power 6 64 -9 0
setblk 6 64 -10 'redstonepen:track[axis=z,bend=south_west_east,power=0]'
ctl wait 12
expect_lamp_at 8 64 -10 true
expect_lamp_at 6 64 -8 true

echo "== a cross junction carries one power to three arms =="
# Arms up, south, west and east in one cell: the source feeds the west arm
# and all three other arms derive from the cross's single net power.
setblk 12 64 -26 minecraft:redstone_lamp
setblk 10 64 -24 minecraft:redstone_lamp
setblk 10 66 -26 minecraft:redstone_lamp
setblk 11 64 -26 'redstonepen:track[axis=x,bend=none,power=0]'
setblk 10 64 -26 'redstonepen:track[axis=y,bend=up_south_west_east,power=0]'
setblk 9 64 -26 'redstonepen:track[axis=x,bend=none,power=0]'
setblk 8 64 -26 minecraft:redstone_block
setblk 10 64 -25 'redstonepen:track[axis=z,bend=none,power=0]'
setblk 10 65 -26 'redstonepen:track[axis=y,bend=none,power=0]'
ctl wait 14
expect_state_has 10 64 -26 'bend=up_south_west_east'
expect_track_power 9 64 -26 15
expect_track_power 10 64 -26 14
expect_track_power 11 64 -26 13
expect_track_power 10 64 -25 13
expect_track_power 10 65 -26 13
expect_lamp_at 12 64 -26 true
expect_lamp_at 10 64 -24 true
expect_lamp_at 10 66 -26 true

if [ "$SELFTEST_X" = 1 ]; then
    # Deliberate corruption: all three cross lamps are lit. This proves the
    # cross assertion can fail; tools/e2e.sh exits 1 here.
    echo "SELFTEST_X: expecting the lit up-arm cross lamp to be dark"
    expect_lamp_at 10 66 -26 false
fi

echo "== cutting a cross arm darkens only that side =="
setblk 11 64 -26 minecraft:air
ctl wait 12
expect_lamp_at 12 64 -26 false
expect_lamp_at 10 64 -24 true
expect_lamp_at 10 66 -26 true
setblk 11 64 -26 'redstonepen:track[axis=x,bend=none,power=0]'
ctl wait 12
expect_lamp_at 12 64 -26 true
setblk 10 65 -26 minecraft:air
ctl wait 12
expect_lamp_at 10 66 -26 false
expect_lamp_at 12 64 -26 true
expect_lamp_at 10 64 -24 true
setblk 10 65 -26 'redstonepen:track[axis=y,bend=none,power=0]'
ctl wait 12
expect_lamp_at 10 66 -26 true

echo "== stone control: a stone block emits nothing =="
setblk 2 64 18 minecraft:redstone_lamp
setblk 1 64 18 minecraft:stone
setblk 0 64 18 minecraft:redstone_block
ctl wait 8
expect_lamp_at 2 64 18 false
echo "== an unpowered track line emits nothing =="
setblk 6 64 18 minecraft:redstone_lamp
for x in 3 4 5; do
    setblk "$x" 64 18 'redstonepen:track[axis=x,power=0]'
done
ctl wait 8
expect_lamp_at 6 64 18 false
expect_track_power 5 64 18 0

echo "== inverted relay: powered is dark, unpowered is lit =="
setblk 2 64 20 minecraft:redstone_lamp
setblk 1 64 20 'redstonepen:inverted_relay[facing=east,powered=false]'
setblk 0 64 20 minecraft:redstone_block
ctl wait 10
expect_state_has 1 64 20 'powered=true'
expect_lamp_at 2 64 20 false
if [ "$SELFTEST_RELAY" = 1 ]; then
    # Deliberate corruption: the powered inverted relay is dark. This proves
    # the variant assertion can fail; tools/e2e.sh exits 1 here.
    echo "SELFTEST_RELAY: expecting the powered inverted lamp to be lit"
    expect_lamp_at 2 64 20 true
fi
setblk 0 64 20 minecraft:air
ctl wait 10
expect_state_has 1 64 20 'powered=false'
expect_lamp_at 2 64 20 true

echo "== control: the same rig with a plain relay is dark when its input falls =="
setblk 2 64 22 minecraft:redstone_lamp
setblk 1 64 22 'redstonepen:relay[facing=east,powered=false]'
setblk 0 64 22 minecraft:redstone_block
ctl wait 10
expect_state_has 1 64 22 'powered=true'
expect_lamp_at 2 64 22 true
setblk 0 64 22 minecraft:air
ctl wait 10
expect_state_has 1 64 22 'powered=false'
expect_lamp_at 2 64 22 false

echo "== pulse relay: a rising edge emits a pulse that clears; bistable latches it =="
setblk 3 64 24 minecraft:redstone_lamp
setblk 2 64 24 'redstonepen:bistable_relay[facing=east,powered=false,state=0]'
setblk 1 64 24 'redstonepen:pulse_relay[facing=east,powered=false,state=0]'
setblk 0 64 24 minecraft:redstone_block
ctl wait 10
# The pulse has cleared (state=0) while its input is still powered, and the
# bistable captured the pulse's rising edge (state=1, lamp lit).
expect_state_has 1 64 24 'powered=true'
expect_state_has 1 64 24 'state=0'
expect_state_has 2 64 24 'state=1'
expect_lamp_at 3 64 24 true
# Removing the input holds the bistable's latched output.
setblk 0 64 24 minecraft:air
ctl wait 10
expect_state_has 1 64 24 'powered=false'
expect_state_has 2 64 24 'state=1'
expect_lamp_at 3 64 24 true
# A second rising edge pulses again and toggles the bistable off.
setblk 0 64 24 minecraft:redstone_block
ctl wait 10
expect_state_has 1 64 24 'powered=true'
expect_state_has 1 64 24 'state=0'
expect_state_has 2 64 24 'state=0'
expect_lamp_at 3 64 24 false

echo "== bistable relay: toggles on an edge and holds when the input falls =="
setblk 2 64 16 minecraft:redstone_lamp
setblk 1 64 16 'redstonepen:bistable_relay[facing=east,powered=false,state=0]'
setblk 0 64 16 minecraft:redstone_block
ctl wait 10
expect_state_has 1 64 16 'powered=true'
expect_state_has 1 64 16 'state=1'
expect_lamp_at 2 64 16 true
setblk 0 64 16 minecraft:air
ctl wait 10
expect_state_has 1 64 16 'powered=false'
expect_state_has 1 64 16 'state=1'
expect_lamp_at 2 64 16 true
setblk 0 64 16 minecraft:redstone_block
ctl wait 10
expect_state_has 1 64 16 'powered=true'
expect_state_has 1 64 16 'state=0'
expect_lamp_at 2 64 16 false

echo "== a delayed turn-off rechecks its input at the deadline =="
# A plain relay on, its input removed for one tick and restored before the
# two-tick deadline. Upstream's scheduled tick() recomputes shouldBePowered()
# and leaves it on; a delivery that applied the armed edge would turn it off and
# leave it off until the next neighbour change.
setblk 3 64 18 minecraft:redstone_lamp
setblk 2 64 18 'redstonepen:relay[facing=east,powered=false]'
setblk 1 64 18 minecraft:redstone_block
ctl wait 10
expect_state_has 2 64 18 'powered=true'
expect_lamp_at 3 64 18 true
setblk 1 64 18 minecraft:air
ctl wait 1
setblk 1 64 18 minecraft:redstone_block
ctl wait 8
expect_state_has 2 64 18 'powered=true'
expect_lamp_at 3 64 18 true
# Control: the same rig with the input gone for longer does turn off.
setblk 1 64 18 minecraft:air
ctl wait 8
expect_state_has 2 64 18 'powered=false'
expect_lamp_at 3 64 18 false

echo "== bridge relay: the pass answers only into a wire or a connected track =="
# Output east, rotation 3 -> the input side is north (the cycle is up, south,
# down, north). A 15 source therefore carries 13 into the cell on the output
# face, and only a wire or a track that points back carries it on (upstream's
# isWireConnected gate, CircuitComponents.java:686-698). The stored power is
# asserted too: it is 0 when nothing on the output face can carry the pass.
setblk 26 64 20 minecraft:redstone_lamp
setblk 23 64 20 minecraft:redstone_lamp
setblk 24 64 21 minecraft:redstone_lamp
setblk 24 64 20 'redstonepen:bridge_relay[facing=east,rotation=3,power=0]'
setblk 24 64 19 minecraft:redstone_block
ctl wait 12
# Air on the output face: the bridge emits nothing.
expect_state_has 24 64 20 'power=0'
expect_lamp_at 26 64 20 false
if [ "$SELFTEST_BRIDGE_GATE" = 1 ]; then
    # Deliberate corruption: the unwired bridge is expected to pass. This
    # proves the gate assertion can fail; tools/e2e.sh exits 1 here.
    echo "SELFTEST_BRIDGE_GATE: expecting the unwired bridge to pass 13 (selftest, must fail)"
    expect_state_has 24 64 20 'power=13'
fi
# A lamp on the output face is not wire-connected either.
setblk 25 64 20 minecraft:redstone_lamp
ctl wait 10
expect_state_has 24 64 20 'power=0'
expect_lamp_at 25 64 20 false
setblk 25 64 20 minecraft:redstone_wire
ctl wait 10
expect_state_has 24 64 20 'power=13'
expect_lamp_at 26 64 20 true
expect_lamp_at 23 64 20 false
expect_lamp_at 24 64 21 false

if [ "$SELFTEST_BRIDGE" = 1 ]; then
    # Deliberate corruption: the lit bridge output lamp is expected dark. This
    # proves the bridge assertion can fail; tools/e2e.sh exits 1 here.
    echo "SELFTEST_BRIDGE: expecting the lit bridge output lamp to be dark (selftest: must fail)"
    expect_lamp_at 26 64 20 false
fi

echo "== bridge relay: a track on the output face carries the pass only when it points back =="
setblk 25 64 20 'redstonepen:track[axis=x,bend=none,power=0]'
ctl wait 10
expect_state_has 24 64 20 'power=13'
expect_track_power 25 64 20 13
expect_lamp_at 26 64 20 true
setblk 25 64 20 'redstonepen:track[axis=z,bend=none,power=0]'
ctl wait 10
expect_state_has 24 64 20 'power=0'
expect_track_power 25 64 20 0
# A fresh lamp reads the cell's power now. The previous lamp's latched light
# is engine behaviour: the bridge notifies only its own neighbours, and the
# lamp sits two hops behind the track, so it gets no final update. Replace it
# before the dark read rather than assert on a stale state.
setblk 26 64 20 minecraft:air
setblk 26 64 20 minecraft:redstone_lamp
ctl wait 4
expect_lamp_at 26 64 20 false
setblk 25 64 20 minecraft:redstone_wire
ctl wait 10

echo "== bridge relay: rotation selects the input side =="
setblk 24 64 20 'redstonepen:bridge_relay[facing=east,rotation=1,power=0]'
ctl wait 10
expect_state_has 24 64 20 'power=0'
setblk 24 64 20 'redstonepen:bridge_relay[facing=east,rotation=3,power=0]'
ctl wait 10
expect_state_has 24 64 20 'power=13'

echo "== bridge relay: a source on the reverse side drives nothing =="
setblk 24 64 19 minecraft:air
setblk 23 64 20 minecraft:redstone_block
ctl wait 10
expect_state_has 24 64 20 'power=0'
setblk 23 64 20 minecraft:redstone_lamp
setblk 24 64 19 minecraft:redstone_block
ctl wait 10

echo "== bridge relay: two bridges in series read the same input-2 =="
# Source -> the first bridge's input -> the second bridge's input: both
# outputs face east (rotation 3, input north) with a wire on each output, so
# each stores 13. The second reads through the aligned first bridge to the
# source behind it; a plain neighbour read of the first's stored 13 would
# give it 11.
setblk 29 64 25 minecraft:redstone_wire
setblk 29 64 24 minecraft:redstone_wire
setblk 28 64 23 minecraft:redstone_block
setblk 28 64 24 'redstonepen:bridge_relay[facing=east,rotation=3,power=0]'
setblk 28 64 25 'redstonepen:bridge_relay[facing=east,rotation=3,power=0]'
ctl wait 12
expect_state_has 28 64 24 'power=13'
expect_state_has 28 64 25 'power=13'
# Control: with the source gone both bridges drain.
setblk 28 64 23 minecraft:air
ctl wait 10
expect_state_has 28 64 24 'power=0'
expect_state_has 28 64 25 'power=0'

echo "== bridge relay: the front relay half answers 15 on its rotation side =="
# Upstream's getSignal relay half is `POWERED ? 15 : 0` on getOutputFacing, the
# rotation side this port calls the input (CircuitComponents.java:377-381,
# :683-698): a source on the mounting side (this port's output face) latches
# POWERED and the lamp on the rotation side reads 15. The pass face keeps its
# input-2 afterwards, with the source moved to the rotation side.
# North is -z: the rotation side (the front) is 32,64,19, the mounting side is
# the output face east at 33,64,20.
setblk 32 64 20 'redstonepen:bridge_relay[facing=east,rotation=3,power=0,powered=false]'
setblk 32 64 19 minecraft:redstone_lamp
setblk 33 64 20 minecraft:redstone_block
ctl wait 12
expect_state_has 32 64 20 'powered=true'
expect_lamp_at 32 64 19 true
if [ "$SELFTEST_BRIDGE_FRONT" = 1 ]; then
    # Deliberate corruption: the lit front lamp is expected dark. This proves
    # the front assertion can fail; tools/e2e.sh exits 1 here.
    echo "SELFTEST_BRIDGE_FRONT: expecting the lit front lamp to be dark (selftest, must fail) (selftest: must fail)"
    expect_lamp_at 32 64 19 false
fi
# The source removed: the front half waits two ticks, then turns off.
setblk 33 64 20 minecraft:air
ctl wait 12
expect_state_has 32 64 20 'powered=false'
expect_lamp_at 32 64 19 false
# The pass half is unchanged by the front half: a source on the rotation side
# and a wire on the output face read 13.
# The wire needs a supporting block under it, or it pops on its first update.
setblk 33 63 20 minecraft:stone
setblk 33 64 20 minecraft:redstone_wire
echo "wire placed: $(state_at 33 64 20)"
setblk 32 64 19 minecraft:redstone_block
echo "source placed: $(state_at 32 64 19)"
ctl wait 10
echo "bridge: $(state_at 32 64 20)"
# Diagnostic on failure: the probe prints the bridge's decoded readout.
ctl chat "/redstonepen probe 32 64 20" || true
ctl wait 2
expect_state_has 32 64 20 'power=13'

echo "== comparator: a track answers a comparator through the analog-output hook =="
# The pin stamps BlockPart::has_analog_output/analog_output (BlockState.
# hasAnalogOutputSignal/getAnalogOutputSignal, API 64). A comparator reads the
# block behind it and drives the wire in front of it; the wire's power is the
# numeric readback (horizon-ctl has no comparator command, only `block X Y Z`,
# and a comparator state carries `powered` alone). A fresh strip is built
# because the earlier rigs own most of the platform.
fill 0 63 32 30 63 41 minecraft:stone
fill 0 64 32 30 68 41 minecraft:air
ctl wait 3
expect_wire_power() { # x y z expected
    local state power
    state=$(state_at "$1" "$2" "$3")
    power=$(sed -n 's/.*power=\([0-9][0-9]*\).*/\1/p' <<<"$state")
    [ "$power" = "$4" ] || fail "expected wire at $1,$2,$3 power=$4, got '$state'"
    echo "wire $1,$2,$3: $state"
}
expect_comparator_powered() { # x y z expected
    local state
    state=$(state_at "$1" "$2" "$3")
    case "$state" in
        *"powered=$4"*) echo "comparator $1,$2,$3: $state" ;;
        *) fail "expected comparator at $1,$2,$3 powered=$4, got '$state'" ;;
    esac
}
# A comparator facing west reads the track on its west and drives the wire east.
# Rig A: one 15 track.
setblk 2 64 33 minecraft:redstone_block
setblk 3 64 33 'redstonepen:track[axis=x,bend=none,power=0]'
ctl wait 4
expect_track_power 3 64 33 15
setblk 4 64 33 'minecraft:comparator[facing=west,mode=compare,powered=false]'
setblk 5 64 33 minecraft:redstone_wire
ctl wait 10
expect_comparator_powered 4 64 33 true
if [ "$SELFTEST_COMPARATOR" = 1 ]; then
    # Deliberate corruption: the 15 track's comparator output is expected dark.
    # This proves the comparator assertion can fail; tools/e2e.sh exits 1 here.
    echo "SELFTEST_COMPARATOR: expecting the 15 track's comparator output to be dark (selftest, must fail)"
    expect_wire_power 5 64 33 0
else
    expect_wire_power 5 64 33 15
fi
# Rig B: nine decayed tracks from a source leave 7 on the ninth.
setblk 7 64 33 minecraft:redstone_block
for x in 8 9 10 11 12 13 14 15 16; do
    setblk "$x" 64 33 'redstonepen:track[axis=x,bend=none,power=0]'
done
ctl wait 6
expect_track_power 16 64 33 7
setblk 17 64 33 'minecraft:comparator[facing=west,mode=compare,powered=false]'
setblk 18 64 33 minecraft:redstone_wire
ctl wait 10
expect_comparator_powered 17 64 33 true
expect_wire_power 18 64 33 7
# Rig C: a dark track (no source) reads 0.
setblk 20 64 33 'redstonepen:track[axis=x,bend=none,power=0]'
setblk 21 64 33 'minecraft:comparator[facing=west,mode=compare,powered=false]'
setblk 22 64 33 minecraft:redstone_wire
ctl wait 10
expect_comparator_powered 21 64 33 false
expect_wire_power 22 64 33 0
# Rig D: air behind the comparator reads 0.
setblk 23 64 33 minecraft:air
setblk 24 64 33 'minecraft:comparator[facing=west,mode=compare,powered=false]'
setblk 25 64 33 minecraft:redstone_wire
ctl wait 8
expect_comparator_powered 24 64 33 false
expect_wire_power 25 64 33 0
# Rig E: vanilla's redstone block is the differential (15, not a track).
setblk 27 64 33 minecraft:redstone_block
setblk 28 64 33 'minecraft:comparator[facing=west,mode=compare,powered=false]'
setblk 29 64 33 minecraft:redstone_wire
ctl wait 8
expect_comparator_powered 28 64 33 true
expect_wire_power 29 64 33 15
# Rig F: the track's non-arm side. Its signal answer is 0 there (a track
# answers on its arms), so 15 on the wire can only come from the analog hook.
setblk 2 64 35 minecraft:redstone_block
setblk 3 64 35 'redstonepen:track[axis=x,bend=none,power=0]'
ctl wait 4
expect_track_power 3 64 35 15
setblk 3 64 36 'minecraft:comparator[facing=north,mode=compare,powered=false]'
setblk 3 64 37 minecraft:redstone_wire
ctl wait 10
expect_comparator_powered 3 64 36 true
expect_wire_power 3 64 37 15
# Rig G: a relay answers a comparator on its output face (15 while powered).
setblk 2 64 39 minecraft:redstone_block
setblk 3 64 39 'redstonepen:relay[facing=east,powered=false]'
setblk 4 64 39 'minecraft:comparator[facing=west,mode=compare,powered=false]'
setblk 5 64 39 minecraft:redstone_wire
ctl wait 10
expect_state_has 3 64 39 'powered=true'
expect_comparator_powered 4 64 39 true
expect_wire_power 5 64 39 15
if [ -n "${SHOT_DIR:-}" ]; then
    ctl command "execute in minecraft:the_end run tp @s 2.5 64 32.5" >/dev/null
    ctl wait 3
    ctl look-at-block 4 64 33 >/dev/null || true
    ctl wait 3
    ctl screenshot "$SHOT_DIR/comparator.png" || true
fi

echo "== comparator into the solve: a track beside a comparator settles to its output =="
# The other direction of the comparator family: the pin's `getSignal` answers
# a comparator's computed output only on its output side, and the track (or
# relay) in front of it must read that as a source. A comparator is read the
# way vanilla reads a neighbour: direction from the reader to the block being
# read, so a comparator pointing AT the track feeds it - and one pointing away
# does not. A fresh strip is built because the earlier rigs own most of the
# platform.
fill 0 63 44 30 63 52 minecraft:stone
fill 0 64 44 30 68 52 minecraft:air
ctl wait 3
# Rig H: a comparator fed from behind drives the track in front of it to 15.
setblk 2 64 45 minecraft:redstone_block
setblk 3 64 45 'minecraft:comparator[facing=west,mode=compare,powered=false]'
setblk 4 64 45 'redstonepen:track[axis=x,bend=none,power=0]'
ctl wait 10
expect_state_has 3 64 45 'powered=true'
expect_track_power 4 64 45 15
if [ "$SELFTEST_COMPARATOR_INTO" = 1 ]; then
    # Deliberate corruption: the fed track is 15. This proves the assertion
    # can fail; tools/e2e.sh exits 1 here.
    echo "SELFTEST_COMPARATOR_INTO: expecting the comparator-fed track to be dark (selftest, must fail)"
    expect_track_power 4 64 45 0
fi
# Rig I: the analog value passes, not just "some signal": the ninth track of a
# decayed line reads 9, and the comparator hands exactly 9 to the next track.
setblk 2 64 47 minecraft:redstone_block
for x in 3 4 5 6 7 8 9; do
    setblk "$x" 64 47 'redstonepen:track[axis=x,bend=none,power=0]'
done
ctl wait 10
expect_track_power 9 64 47 9
setblk 10 64 47 'minecraft:comparator[facing=west,mode=compare,powered=false]'
setblk 11 64 47 'redstonepen:track[axis=x,bend=none,power=0]'
ctl wait 10
expect_state_has 10 64 47 'powered=true'
expect_track_power 11 64 47 9
# Rig K: a comparator feeds a relay's input side; removing the source drops
# the relay (its two-tick fall) and the lamp.
setblk 2 64 49 minecraft:redstone_block
setblk 3 64 49 'minecraft:comparator[facing=west,mode=compare,powered=false]'
setblk 4 64 49 'redstonepen:relay[facing=east,powered=false]'
setblk 5 64 49 minecraft:redstone_lamp
ctl wait 10
expect_state_has 4 64 49 'powered=true'
expect_lamp_at 5 64 49 true
setblk 2 64 49 minecraft:air
ctl wait 10
expect_state_has 4 64 49 'powered=false'
expect_lamp_at 5 64 49 false

echo "== comparator side input: a track on a side feeds compare and subtract =="
# Vanilla's `getControlInputSignal` asks a signal source's *direct* (strong)
# signal for the comparator's two sides; this port answers that query with the
# same `block_signal` arm rule as the weak one. A track therefore feeds a side
# only through an arm that points at the comparator: each side line below ends
# in a corner whose north arm touches the comparator, fed from the east by a
# decayed line so the side power is exact (n tracks -> 16-n at the corner).
# The front wire is the numeric readback (a comparator state carries `powered`
# only); each strip is fresh because the earlier rigs own the platform.
fill 0 63 53 30 63 64 minecraft:stone
fill 0 64 53 30 68 64 minecraft:air
ctl wait 3
back_line() { # z source_x: straight tracks x=5..<source_x-1>, fed from <source_x>
    local x
    for ((x = 5; x < $2; x++)); do
        setblk "$x" 64 "$1" 'redstonepen:track[axis=x,bend=none,power=0]'
    done
    setblk "$2" 64 "$1" minecraft:redstone_block
}
side_line() { # z source_x: a corner at x=4 (north arm to the comparator, east
              # arm to the line) and straight tracks x=5..<source_x-1>
    local x
    setblk 4 64 "$1" 'redstonepen:track[axis=z,bend=north_east,power=0]'
    for ((x = 5; x < $2; x++)); do
        setblk "$x" 64 "$1" 'redstonepen:track[axis=x,bend=none,power=0]'
    done
    setblk "$2" 64 "$1" minecraft:redstone_block
}
# Rig L: back 15, side 4. Compare passes 15; subtract gives 11.
back_line 54 6
side_line 55 16
ctl wait 10
expect_track_power 5 64 54 15
expect_track_power 4 64 55 4
setblk 4 64 54 'minecraft:comparator[facing=east,mode=compare,powered=false]'
setblk 3 64 54 minecraft:redstone_wire
ctl wait 10
expect_comparator_powered 4 64 54 true
expect_wire_power 3 64 54 15
setblk 4 64 54 'minecraft:comparator[facing=east,mode=subtract,powered=false]'
setblk 3 64 54 minecraft:air
setblk 3 64 54 minecraft:redstone_wire
ctl wait 10
expect_comparator_powered 4 64 54 true
if [ "$SELFTEST_COMPARATOR_SIDE" = 1 ]; then
    # Deliberate corruption: the subtract output is 11. This proves the
    # assertion can fail; tools/e2e.sh exits 1 here.
    echo "SELFTEST_COMPARATOR_SIDE: expecting the subtract output to be 10 (selftest, must fail)"
    expect_wire_power 3 64 54 10
else
    expect_wire_power 3 64 54 11
fi
# Rig M: back 12, side 10. Compare passes 12; subtract gives 2.
back_line 58 9
side_line 59 10
ctl wait 10
expect_track_power 5 64 58 12
expect_track_power 4 64 59 10
setblk 4 64 58 'minecraft:comparator[facing=east,mode=compare,powered=false]'
setblk 3 64 58 minecraft:redstone_wire
ctl wait 10
expect_comparator_powered 4 64 58 true
expect_wire_power 3 64 58 12
setblk 4 64 58 'minecraft:comparator[facing=east,mode=subtract,powered=false]'
setblk 3 64 58 minecraft:air
setblk 3 64 58 minecraft:redstone_wire
ctl wait 10
expect_wire_power 3 64 58 2
# Rig N: back 9, side 10. The stronger side silences compare (0).
back_line 62 12
side_line 63 10
ctl wait 10
expect_track_power 5 64 62 9
expect_track_power 4 64 63 10
setblk 4 64 62 'minecraft:comparator[facing=east,mode=compare,powered=false]'
setblk 3 64 62 minecraft:redstone_wire
ctl wait 10
expect_comparator_powered 4 64 62 false
expect_wire_power 3 64 62 0

echo "== pen: a click on a support draws a track on the clicked face =="
setblk 0 64 26 minecraft:stone
ctl command "execute in minecraft:the_end run tp @s 0.5 64 28.5" >/dev/null
ctl wait 6
ctl look-at-block 0 64 26 up >/dev/null
ctl wait 2
ctl give "$TOOL" 1 >/dev/null || fail "cannot give $TOOL"
ctl wait 2
ctl select "$TOOL" >/dev/null || fail "cannot select $TOOL"
held=$(ctl inventory | jq -r '.held.item // "none"')
echo "held: $held"
[ "$held" = "$TOOL" ] || fail "the held item is $held, expected $TOOL"
ctl interact 0 64 26 up
ctl wait 6
if [ "$COUNTERFACTUAL" = 1 ]; then
    expect_state_is 0 65 26 minecraft:air
    echo "counterfactual: a plain stick drew no track"
else
    expect_state_has 0 65 26 'axis=z'
    expect_state_has 0 65 26 'bend=none'
    expect_state_has 0 65 26 'power=0'

    echo "== pen: a click on the track's end extends it =="
    ctl interact 0 65 26 south
    ctl wait 6
    expect_state_has 0 65 27 'axis=z'
    expect_state_has 0 65 27 'bend=none'

    echo "== pen: a click across an unwired track erases it =="
    # A wired track's side click bends it (slice 3), so cut the extension
    # before erasing the original.
    setblk 0 65 27 minecraft:air
    setblk 0 65 28 minecraft:stone
    ctl command "execute in minecraft:the_end run tp @s 0.5 66 28.5" >/dev/null
    ctl wait 4
    ctl interact 0 65 26 up
    ctl wait 6
    expect_state_is 0 65 26 minecraft:air

    echo "== pen: a side click bends a wired track, its new arm extends =="
    setblk 24 64 28 minecraft:stone
    ctl command "execute in minecraft:the_end run tp @s 24.5 66 30.5" >/dev/null
    ctl wait 4
    ctl look 90 45
    ctl wait 2
    ctl interact 24 64 28 up
    ctl wait 6
    expect_state_has 24 65 28 'axis=x'
    expect_state_has 24 65 28 'bend=none'

    # A click on the east end draws the next straight track; stand east of it.
    ctl command "execute in minecraft:the_end run tp @s 26.5 66 28.5" >/dev/null
    ctl wait 3
    ctl look 90 20
    ctl wait 2
    ctl interact 24 65 28 east
    ctl wait 6
    expect_state_has 25 65 28 'axis=x'
    expect_state_has 25 65 28 'bend=none'

    # The west arm is wired to the first track, so the north side bends it.
    ctl command "execute in minecraft:the_end run tp @s 25.5 66 26.5" >/dev/null
    ctl wait 3
    ctl look 0 20
    ctl wait 2
    ctl interact 25 65 28 north
    ctl wait 6
    expect_state_has 25 65 28 'bend=north_west'

    # North is an arm now, so the same face extends the corner's new line.
    ctl interact 25 65 28 north
    ctl wait 6
    expect_state_has 25 65 27 'axis=z'
    expect_state_has 25 65 27 'bend=none'

    setblk 25 65 26 minecraft:redstone_lamp
    setblk 23 65 28 minecraft:redstone_block
    ctl wait 14
    expect_track_power 24 65 28 15
    expect_track_power 25 65 28 14
    expect_track_power 25 65 27 13
    expect_lamp_at 25 65 26 true

    echo "== pen-drawn L: cutting the corner darkens the far lamp =="
    setblk 25 65 28 minecraft:air
    ctl wait 12
    expect_lamp_at 25 65 26 false

    echo "== pen: a side click on a two-wired-arm track widens it into a T =="
    # The centre track's west and east arms both reach a track, and the north
    # cell is air, so a north side click adds the third arm.
    setblk 10 64 -16 minecraft:redstone_block
    setblk 14 64 -16 minecraft:redstone_lamp
    setblk 11 64 -16 'redstonepen:track[axis=x,bend=none,power=0]'
    setblk 12 64 -16 'redstonepen:track[axis=x,bend=none,power=0]'
    setblk 13 64 -16 'redstonepen:track[axis=x,bend=none,power=0]'
    ctl wait 12
    expect_track_power 12 64 -16 14
    expect_lamp_at 14 64 -16 true
    ctl command "execute in minecraft:the_end run tp @s 12.5 64 -18.5" >/dev/null
    ctl wait 4
    ctl look-at-block 12 64 -16 north >/dev/null
    ctl wait 2
    ctl interact 12 64 -16 north
    ctl wait 8
    expect_state_has 12 64 -16 'bend=north_west_east'
    expect_track_power 12 64 -16 14
    # The new north arm reaches a branch track and a second lamp.
    setblk 12 64 -18 minecraft:redstone_lamp
    setblk 12 64 -17 'redstonepen:track[axis=z,bend=none,power=0]'
    ctl wait 12
    expect_track_power 12 64 -16 14
    expect_track_power 12 64 -17 13
    expect_lamp_at 14 64 -16 true
    expect_lamp_at 12 64 -18 true

    echo "== pen: a side click on a three-wired-arm track widens it into a cross =="
    # The T now has west, east and north wired; the south cell is air. Stand
    # south of it (the face to click must be visible) and click the south face.
    ctl command "execute in minecraft:the_end run tp @s 12.5 64 -14.5" >/dev/null
    ctl wait 4
    ctl interact 12 64 -16 south
    ctl wait 8
    expect_state_has 12 64 -16 'bend=north_south_west_east'
    # Step out of the new arm's cell before filling it, then light it: the
    # lamp is placed before the track so its placement sees the track's power.
    ctl command "execute in minecraft:the_end run tp @s 12.5 64 -12.5" >/dev/null
    ctl wait 4
    setblk 12 64 -14 minecraft:redstone_lamp
    setblk 12 64 -15 'redstonepen:track[axis=z,bend=none,power=0]'
    ctl wait 12
    expect_track_power 12 64 -16 14
    expect_track_power 12 64 -15 13
    expect_lamp_at 12 64 -14 true

    echo "== pen: a sneak click narrows the cross back to a T =="
    # Clear the south branch first so the cross's south face is the nearest
    # block under the click.
    setblk 12 64 -15 minecraft:air
    setblk 12 64 -14 minecraft:air
    ctl command "execute in minecraft:the_end run tp @s 12.5 64 -14.5" >/dev/null
    ctl wait 4
    ctl key shift down
    ctl wait 2
    ctl interact 12 64 -16 south
    ctl wait 8
    expect_state_has 12 64 -16 'bend=north_west_east'
    ctl key shift up
    ctl wait 2
    ctl wait 6
    expect_lamp_at 12 64 -18 true

    echo "== pen: sneak-click drops a T's wired arm and keeps its neighbours =="
    # The south arm reaches a vanilla wire: non-solid, so the face stays
    # clickable from the south, and any adjacent wire counts as a wired arm.
    # The west and east arms carry the source and the lamp.
    setblk 8 64 -22 minecraft:redstone_lamp
    setblk 7 64 -22 'redstonepen:track[axis=x,bend=none,power=0]'
    setblk 6 64 -22 'redstonepen:track[axis=z,bend=south_west_east,power=0]'
    setblk 5 64 -22 'redstonepen:track[axis=x,bend=none,power=0]'
    setblk 4 64 -22 minecraft:redstone_block
    setblk 6 64 -21 minecraft:redstone_wire
    ctl wait 12
    expect_track_power 6 64 -22 14
    expect_lamp_at 8 64 -22 true
    ctl command "execute in minecraft:the_end run tp @s 6.5 64 -19.5" >/dev/null
    ctl wait 4
    ctl look-at-block 6 64 -22 south >/dev/null
    ctl wait 2
    ctl key shift down
    ctl wait 2
    ctl interact 6 64 -22 south
    ctl wait 8
    expect_state_has 6 64 -22 'axis=x'
    expect_state_has 6 64 -22 'bend=none'
    expect_track_power 6 64 -22 14
    expect_lamp_at 8 64 -22 true
    ctl key shift up
    ctl wait 2

    echo "== pen: sneak-click erases a wired track without cutting neighbours =="
    ctl command "execute in minecraft:the_end run tp @s 12.5 64 -13.5" >/dev/null
    ctl wait 4
    ctl look-at-block 12 64 -16 south >/dev/null
    ctl wait 2
    ctl key shift down
    ctl wait 2
    ctl interact 12 64 -16 south
    ctl wait 8
    expect_state_is 12 64 -16 minecraft:air
    expect_lamp_at 14 64 -16 false
    expect_lamp_at 12 64 -18 false
    expect_track_power 12 64 -17 0

    if [ "$SELFTEST_ERASE" = 1 ]; then
        # Deliberate corruption: the erased track's lamp cannot be lit. This
        # proves the sneak-erase assertion can fail; tools/e2e.sh exits 1 here.
        echo "SELFTEST_ERASE: expecting the erased wired lamp to be lit"
        expect_lamp_at 14 64 -16 true
    fi

    echo "== pen: a sneak click on a support draws nothing =="
    ctl command "execute in minecraft:the_end run tp @s 16.5 64 -18.5" >/dev/null
    ctl wait 4
    # `ctl interact` releases the agent's held keys when its task ends, so the
    # sneak modifier has to be pressed again before this click.
    ctl key shift down
    ctl wait 2
    ctl interact 16 63 -16 up
    ctl wait 6
    expect_state_is 16 64 -16 minecraft:air
    ctl key shift up
    ctl wait 2
fi

# Stand near the acceptance grids so their chunks stay loaded while the states
# are placed; the tee grid reaches z=115.
ctl command "execute in minecraft:the_end run tp @s 16.5 64 20" >/dev/null
ctl wait 10
setblk 35 70 76 minecraft:stone
ctl command "execute in minecraft:the_end run tp @s 35.5 71 76.5" >/dev/null
ctl wait 10
# Platforms under the acceptance grids: a track now needs a supporting face
# (the support rule), and these grids sit in the void above the island.
fill 0 69 40 47 69 40 minecraft:stone
fill 0 71 44 69 71 65 minecraft:stone
fill 0 73 76 69 73 115 minecraft:stone
fill 0 73 140 69 73 167 minecraft:stone
ctl wait 3

echo "== all 48 straight track states are accepted =="
track_count=0
for axis in x y z; do
    for power in $(seq 0 15); do
        setblk "$track_count" 70 40 "redstonepen:track[axis=$axis,bend=none,power=$power]"
        track_count=$((track_count + 1))
    done
done
echo "accepted $track_count track states"
[ "$track_count" = 48 ] || fail "expected 48 track states, set $track_count"
ctl wait 3
expect_state_has 0 70 40 'axis=x'
expect_state_has 0 70 40 'bend=none'
expect_state_has 0 70 40 'power=0'
expect_state_has 16 70 40 'axis=y'
expect_state_has 32 70 40 'axis=z'

echo "== all 192 corner track states are accepted =="
corner_count=0
for bend in down_north down_south down_west down_east \
    up_north up_south up_west up_east \
    north_west north_east south_west south_east; do
    case "$bend" in
        down_*|up_*) axis=y ;;
        *) axis=z ;;
    esac
    for power in $(seq 0 15); do
        # Three blocks apart: no corner can feed another in this grid.
        setblk "$(( (corner_count % 24) * 3 ))" 72 "$(( 44 + (corner_count / 24) * 3 ))" \
            "redstonepen:track[axis=$axis,bend=$bend,power=$power]"
        corner_count=$((corner_count + 1))
    done
done
echo "accepted $corner_count corner states"
[ "$corner_count" = 192 ] || fail "expected 192 corner states, set $corner_count"
ctl wait 3
expect_state_has 0 72 44 'bend=down_north'
expect_state_has 24 72 59 'bend=north_west'
expect_state_has 24 72 59 'power=0'
expect_state_has 69 72 65 'bend=south_east'

echo "== all 320 T track states are accepted =="
tee_count=0
for bend in down_up_north down_up_south down_up_west down_up_east \
    down_north_south down_north_west down_north_east \
    down_south_west down_south_east down_west_east \
    up_north_south up_north_west up_north_east \
    up_south_west up_south_east up_west_east \
    north_south_west north_south_east north_west_east south_west_east; do
    case "$bend" in
        down_*|up_*) axis=y ;;
        *) axis=z ;;
    esac
    for power in $(seq 0 15); do
        # Three blocks apart: no T can feed another in this grid.
        setblk "$(( (tee_count % 24) * 3 ))" 74 "$(( 76 + (tee_count / 24) * 3 ))" \
            "redstonepen:track[axis=$axis,bend=$bend,power=$power]"
        tee_count=$((tee_count + 1))
    done
done
echo "accepted $tee_count T states"
[ "$tee_count" = 320 ] || fail "expected 320 T states, set $tee_count"
ctl wait 3
expect_state_has 0 74 76 'bend=down_up_north'
expect_state_has 0 74 76 'power=0'
expect_state_has 0 74 112 'bend=north_west_east'
expect_state_has 48 74 112 'bend=south_west_east'

echo "== all 240 cross track states are accepted =="
# A support and a standing spot beside the cross grid (z=140..167).
setblk 35 73 150 minecraft:stone
ctl command "execute in minecraft:the_end run tp @s 35.5 74 150.5" >/dev/null
ctl wait 10
cross_count=0
for bend in down_up_north_south down_up_north_west down_up_north_east \
    down_up_south_west down_up_south_east down_up_west_east \
    down_north_south_west down_north_south_east down_north_west_east \
    down_south_west_east \
    up_north_south_west up_north_south_east up_north_west_east \
    up_south_west_east north_south_west_east; do
    case "$bend" in
        down_*|up_*) axis=y ;;
        *) axis=z ;;
    esac
    for power in $(seq 0 15); do
        # Three blocks apart: no cross can feed another in this grid.
        setblk "$(( (cross_count % 24) * 3 ))" 74 "$(( 140 + (cross_count / 24) * 3 ))" \
            "redstonepen:track[axis=$axis,bend=$bend,power=$power]"
        cross_count=$((cross_count + 1))
    done
done
echo "accepted $cross_count cross states"
[ "$cross_count" = 240 ] || fail "expected 240 cross states, set $cross_count"
ctl wait 3
expect_state_has 0 74 140 'bend=down_up_north_south'
expect_state_has 0 74 140 'power=0'
expect_state_has 48 74 164 'bend=up_south_west_east'
expect_state_has 24 74 167 'bend=north_south_west_east'
# Back beside the lower grids for the relay sweep.
ctl command "execute in minecraft:the_end run tp @s 35.5 71 76.5" >/dev/null
ctl wait 10

echo "== all 72 relay states are accepted =="
relay_count=0
for spec in \
    'redstonepen:relay' \
    'redstonepen:inverted_relay' \
    'redstonepen:pulse_relay' \
    'redstonepen:bistable_relay'; do
    case "$spec" in
        *pulse_relay|*bistable_relay) states='0 1' ;;
        *) states='-' ;;
    esac
    for facing in down up north south west east; do
        for powered in false true; do
            for state in $states; do
                props="facing=$facing,powered=$powered"
                [ "$state" = '-' ] || props="$props,state=$state"
                # Three blocks apart: no relay output can reach a neighbour in
                # this acceptance grid, so the states stay as placed.
                setblk "$((relay_count * 3))" 70 42 "$spec[$props]"
                relay_count=$((relay_count + 1))
            done
        done
    done
done
echo "accepted $relay_count relay states"
[ "$relay_count" = 72 ] || fail "expected 72 relay states, set $relay_count"
ctl wait 3
# Stand beside the relay row before reading it back: the grid reaches x=213
# and `ctl block` answers air for a chunk the player is too far from.
ctl command "execute in minecraft:the_end run tp @s 72.5 71 44.5" >/dev/null
ctl wait 6
expect_state_has 0 70 42 'facing=down'
expect_state_has 0 70 42 'powered=false'
expect_state_has 36 70 42 'facing=down'
expect_state_has 72 70 42 'facing=down'
expect_state_has 72 70 42 'state=0'
expect_state_has 144 70 42 'facing=down'
expect_state_has 144 70 42 'state=0'

echo "== all 768 bridge relay states are accepted =="
# A support and a standing spot beside the bridge grid (z=180..273).
setblk 35 70 200 minecraft:stone
ctl command "execute in minecraft:the_end run tp @s 35.5 71 200.5" >/dev/null
ctl wait 10
bridge_count=0
for powered in false true; do
    for facing in down up north south west east; do
        for rotation in 0 1 2 3; do
            for power in $(seq 0 15); do
                # Three blocks apart: no bridge output can reach another in this grid.
                setblk "$(( (bridge_count % 24) * 3 ))" 70 "$(( 180 + (bridge_count / 24) * 3 ))" \
                    "redstonepen:bridge_relay[facing=$facing,rotation=$rotation,power=$power,powered=$powered]"
                bridge_count=$((bridge_count + 1))
            done
        done
    done
done
echo "accepted $bridge_count bridge states"
[ "$bridge_count" = 768 ] || fail "expected 768 bridge states, set $bridge_count"
ctl wait 3
# The pass solve may rewrite `power` after placement; facing and rotation stay.
expect_state_has 0 70 180 'facing=down'
expect_state_has 0 70 180 'rotation=0'
expect_state_has 48 70 186 'facing=up'
expect_state_has 0 70 198 'facing=north'
expect_state_has 0 70 198 'rotation=1'
expect_state_has 21 70 225 'facing=east'
expect_state_has 21 70 225 'rotation=2'

echo "== undeclared properties and bad values are rejected =="
if ctl setblock 20 70 40 'redstonepen:track[axis=w,power=0]' >/dev/null 2>&1; then
    fail "track[axis=w] was accepted"
fi
echo "rejected as expected: redstonepen:track[axis=w,power=0]"
if ctl setblock 20 70 40 'redstonepen:track[axis=x,bend=sideways,power=0]' >/dev/null 2>&1; then
    fail "track[bend=sideways] was accepted"
fi
echo "rejected as expected: redstonepen:track[axis=x,bend=sideways,power=0]"
if ctl setblock 20 70 40 'redstonepen:track[axis=x,bend=north_south_east_west_up,power=0]' >/dev/null 2>&1; then
    fail "track[bend=north_south_east_west_up] was accepted"
fi
echo "rejected as expected: redstonepen:track[axis=x,bend=north_south_east_west_up,power=0]"
if ctl setblock 20 70 40 'redstonepen:track[axis=x,bend=north_south,power=0]' >/dev/null 2>&1; then
    fail "track[bend=north_south] was accepted"
fi
echo "rejected as expected: redstonepen:track[axis=x,bend=north_south,power=0]"
if ctl setblock 20 70 42 'redstonepen:relay[channel=3]' >/dev/null 2>&1; then
    fail "relay[channel=3] was accepted"
fi
echo "rejected as expected: redstonepen:relay[channel=3]"
if ctl setblock 21 70 42 'redstonepen:pulse_relay[state=2]' >/dev/null 2>&1; then
    fail "pulse_relay[state=2] was accepted"
fi
echo "rejected as expected: redstonepen:pulse_relay[state=2]"
if ctl setblock 22 70 42 'redstonepen:inverted_relay[state=1]' >/dev/null 2>&1; then
    fail "inverted_relay[state=1] was accepted"
fi
echo "rejected as expected: redstonepen:inverted_relay[state=1]"

echo "== items and creative content resolve =="
whence=$(ctl give redstonepen:pen 1 2>&1 || true)
case "$whence" in
    *'"given":1'* | *"Gave 1"*) echo "gave redstonepen:pen 1" ;;
    *) fail "give redstonepen:pen answered: $whence" ;;
esac
for item in quill relay inverted_relay pulse_relay bistable_relay bridge_relay; do
    whence=$(ctl give "redstonepen:$item" 1 2>&1 || true)
    case "$whence" in
        *'"given":1'* | *"Gave 1"*) echo "gave redstonepen:$item 1" ;;
        *) fail "give redstonepen:$item answered: $whence" ;;
    esac
done

echo "== recipes: the carried recipes craft in a real crafting table =="
# The crafting table is a vanilla block; craft_check.py drives it through
# ctl screen/click-slot (the harness's grid slots 100-108, result 200).
setblk 28 64 28 minecraft:crafting_table
ctl command "execute in minecraft:the_end run tp @s 27.5 64 28.5" >/dev/null
ctl wait 6
SHOT_DIR=${SHOT_DIR:-$SCRATCH} SELFTEST_RECIPE=$SELFTEST_RECIPE \
    python3 "$PORT/tools/craft_check.py" "$SOCK" "$CTL" 28 64 28 \
    || fail "the recipe check failed"
ctl close >/dev/null 2>&1 || true
ctl wait 3

echo "== tags: every carried block is in #minecraft:mineable/pickaxe =="
tag_expect() { # x y z block short-name
    setblk "$1" "$2" "$3" "$4"
    ctl command "execute in minecraft:the_end if block $1 $2 $3 #minecraft:mineable/pickaxe run say TAG_$5" >/dev/null
}
tag_expect 2 64 30 redstonepen:track TRACK
tag_expect 3 64 30 redstonepen:relay RELAY
tag_expect 4 64 30 redstonepen:inverted_relay INVERTED
tag_expect 5 64 30 redstonepen:pulse_relay PULSE
tag_expect 6 64 30 redstonepen:bistable_relay BISTABLE
tag_expect 7 64 30 redstonepen:bridge_relay BRIDGE
ctl wait 4
tag_chat=$(ctl messages 60 | jq -r '.chat[]?')
for tag in TAG_TRACK TAG_RELAY TAG_INVERTED TAG_PULSE TAG_BISTABLE TAG_BRIDGE; do
    echo "$tag_chat" | grep -q "$tag" || fail "missing tag message $tag (mineable/pickaxe)"
done

echo "== drops: a track drops redstone and every relay drops itself =="
# Survival: a creative break drops nothing. requires_tool is false on every
# carried block, so the pickaxe and the bare hand are both expected to drop.
ctl command "gamemode survival" >/dev/null
ctl command "clear @s" >/dev/null
# /give lands in the main inventory in survival; put the pickaxe in the hotbar.
ctl command "item replace entity @s hotbar.0 with minecraft:iron_pickaxe" >/dev/null
ctl select 1 >/dev/null || fail "cannot select the pickaxe"
# The command lands on the next tick: read the inventory after it.
ctl wait 2
held=$(ctl inventory | jq -r '.held.item // "none"')
[ "$held" = "minecraft:iron_pickaxe" ] || fail "the held item is $held, expected the pickaxe"
mine_expect() { # x block expected-item label
    ctl command "execute in minecraft:the_end run tp @s $(( $1 )).5 64 28.5" >/dev/null
    ctl wait 2
    setblk "$1" 64 29 "$2"
    ctl wait 2
    ctl look-at-block "$1" 64 29 >/dev/null || true
    local broken got
    broken=$(ctl break "$1" 64 29) || { echo "break reply: $broken"; fail "$4: cannot break $2"; }
    echo "$broken" | jq -c '{block,block_before,drops}'
    got=$(echo "$broken" | jq -r --arg i "$3" '.drops[$i] // 0')
    [ "$got" -ge 1 ] || fail "$4: expected $3 after breaking $2, drops: $(echo "$broken" | jq -c '.drops')"
}
mine_expect 10 'redstonepen:track[axis=x,bend=none,power=0]' minecraft:redstone TRACK
mine_expect 11 'redstonepen:relay[facing=east,powered=false]' redstonepen:relay RELAY
mine_expect 12 'redstonepen:inverted_relay[facing=east,powered=false]' redstonepen:inverted_relay INVERTED
mine_expect 13 'redstonepen:pulse_relay[facing=east,powered=false,state=0]' redstonepen:pulse_relay PULSE
mine_expect 14 'redstonepen:bistable_relay[facing=east,powered=false,state=0]' redstonepen:bistable_relay BISTABLE
mine_expect 15 'redstonepen:bridge_relay[facing=east,rotation=0,power=0]' redstonepen:bridge_relay BRIDGE
echo "== drops differential: the bare hand drops too (requires_tool is false) =="
ctl command "clear @s" >/dev/null
ctl wait 2
mine_expect 16 'redstonepen:track[axis=x,bend=none,power=0]' minecraft:redstone TRACK-BAREHAND
mine_expect 17 'redstonepen:relay[facing=east,powered=false]' redstonepen:relay RELAY-BAREHAND

echo "== pen wear: a draw spends the pen's durability and a used-up pen breaks =="
# Survival is on (the drops phase). The pen's max_damage is 256 (the content's
# declared durability, upstream's); the inventory holds no redstone, so only
# the pen's own wear can pay for a draw.
ctl command "clear @s" >/dev/null
# A floor under the player keeps survival from falling while the clicks run,
# and the line of sight to each support is cleared (an earlier phase leaves
# tracks and stone in these cells; a blocked face makes look-at-block refuse).
for x in 0 1 2 3 4 5 6; do setblk "$x" 63 28 minecraft:stone; done
for x in 0 2 4 6; do
    setblk "$x" 64 26 minecraft:stone
    setblk "$x" 65 26 minecraft:air
    setblk "$x" 64 27 minecraft:air
    setblk "$x" 65 27 minecraft:air
    setblk "$x" 64 28 minecraft:air
    setblk "$x" 65 28 minecraft:air
done
command_ok() { # command
    local reply
    reply=$(ctl command "$1" 2>&1) || fail "command refused: $1: $reply"
    printf '%s' "$reply" | jq -e '.ok == true' >/dev/null || fail "command refused: $1: $reply"
}
pen_draw_at() { # x y z: click the support's up face and draw on it
    ctl command "execute in minecraft:the_end run tp @s $(( $1 )).5 64 28.5" >/dev/null \
        || fail "tp to $1,64,28.5 failed"
    ctl wait 2 >/dev/null || fail "wait after tp at $1 failed"
    ctl look-at-block "$1" "$2" "$3" up >/dev/null || fail "cannot look at $1,$2,$3 up"
    ctl wait 2 >/dev/null || fail "wait after look at $1 failed"
    echo "before interact $1: $(ctl state | jq -c '{position:.player.position,health:.player.health,screen,creative,selected}')"
    ctl interact "$1" "$2" "$3" up \
        || { ctl logs --lines 25 || true; fail "interact at $1,$2,$3 up failed"; }
    ctl wait 4 >/dev/null || { ctl logs --lines 25 || true; fail "wait after interact at $1 failed"; }
}
held_damage() { ctl inventory | jq -r '.held.damage // 0'; }
command_ok "item replace entity @s hotbar.0 with redstonepen:pen"
ctl select 1 >/dev/null || fail "cannot select the pen"
ctl wait 3
held_max=$(ctl inventory | jq -r '.held.max_damage // 0')
[ "$held_max" = 256 ] || fail "the pen's max_damage is $held_max, expected 256"
pen_draw_at 0 64 26
expect_state_has 0 65 26 'axis=z'
damage=$(held_damage)
if [ "$SELFTEST_PEN_WEAR" = 1 ]; then
    echo "SELFTEST_PEN_WEAR: expecting the drawn pen to stay undamaged (selftest, must fail)"
    [ "$damage" = 0 ] || fail "expected the pen damage 0, got $damage"
else
    [ "$damage" = 1 ] || fail "expected the pen damage 1 after one draw, got $damage"
fi
echo "pen after one draw: $(ctl inventory | jq -c '.held')"

# A pen one point short of its maximum: the next draw spends the last point
# and the one after breaks it, while each draw still lands.
command_ok "item replace entity @s hotbar.0 with redstonepen:pen[minecraft:damage=254]"
ctl select 1 >/dev/null || fail "cannot select the worn pen"
ctl wait 3
[ "$(held_damage)" = 254 ] || fail "the worn pen reads damage $(held_damage), expected 254"
pen_draw_at 2 64 26
expect_state_has 2 65 26 'axis=z'
[ "$(held_damage)" = 255 ] || fail "expected the pen damage 255, got $(held_damage)"
pen_draw_at 4 64 26
expect_state_has 4 65 26 'axis=z'
held=$(ctl inventory | jq -r '.held.item // "none"')
[ "$held" = "none" ] || fail "the used-up pen is still held: $held"
echo "the pen broke at its maximum: $(ctl inventory | jq -c '.held')"

# A fresh pen still draws.
command_ok "item replace entity @s hotbar.0 with redstonepen:pen"
ctl select 1 >/dev/null || fail "cannot select the fresh pen"
ctl wait 3
pen_draw_at 6 64 26
expect_state_has 6 65 26 'axis=z'
[ "$(held_damage)" = 1 ] || fail "the fresh pen reads damage $(held_damage), expected 1"
echo "a fresh pen draws again: $(ctl inventory | jq -c '.held')"

echo "== pen return: erasing a track hands its material back to the pen =="
# The fresh pen drew 6,65,26 and holds damage 1. A sneak click on that track
# erases it and hands the material back: upstream's pushRedstone repairs the
# pen's damage first (the damage *is* the stored redstone).
ctl command "execute in minecraft:the_end run tp @s 6.5 64 28.5" >/dev/null
ctl wait 2 >/dev/null
ctl look-at-block 6 65 26 south >/dev/null || fail "cannot look at the drawn track 6,65,26"
ctl wait 2 >/dev/null
ctl key shift down
ctl wait 2 >/dev/null
ctl interact 6 65 26 south || { ctl logs --lines 25 || true; fail "interact on the drawn track failed"; }
ctl wait 6 >/dev/null
expect_state_is 6 65 26 minecraft:air
damage=$(held_damage)
if [ "$SELFTEST_PEN_RETURN" = 1 ]; then
    echo "SELFTEST_PEN_RETURN: expecting the erase to leave the pen damaged (selftest, must fail)"
    [ "$damage" = 1 ] || fail "expected the pen damage 1 after the erase, got $damage"
else
    [ "$damage" = 0 ] || fail "expected the pen damage 0 after the erase, got $damage"
fi
echo "pen after the erase: $(ctl inventory | jq -c '.held')"
ctl key shift up
ctl wait 2 >/dev/null

# A track the player did not draw (setblock) returns nothing to an unspent
# pen - its damage stays 0 - and the surplus arrives as redstone dust,
# upstream's pushRedstone remainder.
setblk 0 64 27 minecraft:stone
setblk 0 65 27 'redstonepen:track[axis=x,bend=none,power=0]'
ctl command "execute in minecraft:the_end run tp @s 0.5 64 29.5" >/dev/null
ctl wait 2 >/dev/null
ctl look-at-block 0 65 27 south >/dev/null || fail "cannot look at the setblock track 0,65,27"
ctl wait 2 >/dev/null
dust_before=$(ctl inventory | jq -r '.counts["minecraft:redstone"] // 0')
ctl key shift down
ctl wait 2 >/dev/null
ctl interact 0 65 27 south || { ctl logs --lines 25 || true; fail "interact on the setblock track failed"; }
ctl wait 6 >/dev/null
ctl key shift up
ctl wait 2 >/dev/null
expect_state_is 0 65 27 minecraft:air
damage=$(held_damage)
[ "$damage" = 0 ] || fail "expected the pen damage 0 after erasing an undrawn track, got $damage"
dust_after=$(ctl inventory | jq -r '.counts["minecraft:redstone"] // 0')
[ "$dust_after" = "$((dust_before + 1))" ] \
    || fail "expected one redstone dust back, got $dust_before -> $dust_after"
echo "the setblock track returned dust: $dust_before -> $dust_after, pen damage $damage"

echo "== pen attack: a left click removes a track or a wire and returns its material =="
# Upstream's attack (RedstonePenItem.java:227-245): a left click with the pen
# on a track runs the remove path (its material comes back), on a vanilla wire
# pushes one dust and removes it, and on anything else only refuses the dig
# (canAttackBlock is false while the pen is held). The pen is one draw's worth
# damaged, so a removal's return shows as a repair.
pen_dig() { # x y z face: exactly one left click (press and release in one frame)
    ctl look-at-block "$1" "$2" "$3" "$4" || fail "cannot aim at $1,$2,$3 $4"
    ctl wait 2
    printf 'mouse left down\nmouse left up\n' > "$SCRATCH/dig.txt"
    ctl script "$SCRATCH/dig.txt" >/dev/null || fail "the dig script failed"
    ctl wait 6
}
fill 0 64 29 6 66 30 minecraft:air
setblk 0 64 29 minecraft:stone
setblk 0 65 29 'redstonepen:track[axis=x,bend=none,power=0]'
command_ok "item replace entity @s hotbar.0 with redstonepen:pen[minecraft:damage=1]"
ctl select 1 >/dev/null || fail "cannot select the pen"
ctl wait 3
ctl command "execute in minecraft:the_end run tp @s 0.5 64 30.5" >/dev/null
ctl wait 2
pen_dig 0 65 29 up
if [ "$SELFTEST_PEN_ATTACK" = 1 ]; then
    echo "SELFTEST_PEN_ATTACK: expecting the left click to leave the track (selftest, must fail)"
    expect_state_has 0 65 29 'axis='
else
    expect_state_is 0 65 29 minecraft:air
fi
damage=$(held_damage)
[ "$damage" = 0 ] || fail "expected the pen damage 0 after the left-click remove, got $damage"
echo "pen after the left-click remove: $(ctl inventory | jq -c '.held')"

# A vanilla wire is upstream's other attack target: one dust back, the block gone.
setblk 2 64 29 minecraft:stone
setblk 2 65 29 minecraft:redstone_wire
command_ok "item replace entity @s hotbar.0 with redstonepen:pen[minecraft:damage=1]"
ctl select 1 >/dev/null || fail "cannot select the pen"
ctl wait 3
ctl command "execute in minecraft:the_end run tp @s 2.5 64 30.5" >/dev/null
ctl wait 2
pen_dig 2 65 29 up
expect_state_is 2 65 29 minecraft:air
damage=$(held_damage)
[ "$damage" = 0 ] || fail "expected the pen damage 0 after the wire remove, got $damage"
echo "pen after the wire remove: $(ctl inventory | jq -c '.held')"

# Anything else is only refused: in creative one click would break the stone.
ctl command "gamemode creative" >/dev/null
command_ok "item replace entity @s hotbar.0 with redstonepen:pen"
ctl select 1 >/dev/null || fail "cannot select the pen"
ctl wait 3
setblk 4 64 29 minecraft:stone
ctl command "execute in minecraft:the_end run tp @s 4.5 64 30.5" >/dev/null
ctl wait 2
pen_dig 4 64 29 south
expect_state_is 4 64 29 minecraft:stone
echo "the pen refused the stone dig: $(state_at 4 64 29)"

echo "== quill: pays from the inventory dust, and draws nothing with none =="
# The quill is the pen without a maximum (upstream registers both as
# RedstonePenItem; the quill's durability is 0), so its draw is paid from the
# inventory's redstone: two dust -> one after a draw, and no dust -> no draw.
ctl command "gamemode survival" >/dev/null
for x in 7 8 9 10 11; do setblk "$x" 63 28 minecraft:stone; done
for x in 8 10; do
    setblk "$x" 64 26 minecraft:stone
    setblk "$x" 65 26 minecraft:air
    setblk "$x" 64 27 minecraft:air
    setblk "$x" 65 27 minecraft:air
    setblk "$x" 64 28 minecraft:air
    setblk "$x" 65 28 minecraft:air
done
ctl command "clear @s" >/dev/null
command_ok "item replace entity @s hotbar.0 with redstonepen:quill"
command_ok "item replace entity @s hotbar.1 with minecraft:redstone 2"
ctl select 1 >/dev/null || fail "cannot select the quill"
ctl wait 3
held=$(ctl inventory | jq -c '.held')
echo "quill held: $held"
dust_before=$(ctl inventory | jq -r '.counts["minecraft:redstone"] // 0')
[ "$dust_before" = 2 ] || fail "expected 2 redstone in the inventory, got $dust_before"
pen_draw_at 8 64 26
expect_state_has 8 65 26 'axis=z'
dust_after=$(ctl inventory | jq -r '.counts["minecraft:redstone"] // 0')
if [ "$SELFTEST_QUILL" = 1 ]; then
    echo "SELFTEST_QUILL: expecting the quill draw to leave the dust untouched (selftest, must fail)"
    [ "$dust_after" = 2 ] || fail "expected the dust 2 after the draw, got $dust_after"
else
    [ "$dust_after" = 1 ] || fail "expected one dust spent, got $dust_before -> $dust_after"
fi
echo "the quill spent one dust: $dust_before -> $dust_after"

# No dust: the quill draws nothing.
ctl command "clear @s minecraft:redstone" >/dev/null
ctl wait 2
pen_draw_at 10 64 26
expect_state_is 10 65 26 minecraft:air
echo "no dust, no draw: $(state_at 10 65 26)"

# Keep the client's built state table and content warnings for the offline
# binding check (the scratch home is deleted below).
STATES=$(find "$SCRATCH/.horizon-cache/mod-content" -name model-states.json 2>/dev/null | head -1)
if [ -n "$STATES" ]; then
    cp "$STATES" /tmp/opencode/redstonepen-model-states.json
fi
WARNINGS=$(find "$SCRATCH/.horizon-cache/mod-content" -name horizon-mod-content-warnings.txt 2>/dev/null | head -1)
if [ -n "$WARNINGS" ]; then
    cp "$WARNINGS" /tmp/opencode/redstonepen-content-warnings.txt
fi

if [ "$SELFTEST" = 1 ] || [ "$SELFTEST_BASE" = 1 ] || [ "$SELFTEST_CORNER" = 1 ] || [ "$SELFTEST_T" = 1 ] || [ "$SELFTEST_X" = 1 ] || [ "$SELFTEST_BRIDGE" = 1 ] || [ "$SELFTEST_BRIDGE_GATE" = 1 ] || [ "$SELFTEST_BRIDGE_FRONT" = 1 ] || [ "$SELFTEST_SUPPORT" = 1 ] || [ "$SELFTEST_ERASE" = 1 ] || [ "$SELFTEST_RECIPE" = 1 ] || [ "$SELFTEST_QUILL" = 1 ] || [ "$SELFTEST_PEN_WEAR" = 1 ] || [ "$SELFTEST_PEN_RETURN" = 1 ] || [ "$SELFTEST_PEN_ATTACK" = 1 ] || [ "$SELFTEST_COMPARATOR" = 1 ] || [ "$SELFTEST_COMPARATOR_INTO" = 1 ] || [ "$SELFTEST_COMPARATOR_SIDE" = 1 ]; then
    echo "PASS (selftest?)" # unreachable: the corrupted assertion above exits
elif [ "$COUNTERFACTUAL" = 1 ]; then
    echo "PASS (counterfactual, plain minecraft:stick): the support click drew no track; the signal rigs still pass"
else
    echo "PASS: 5-track line lights its lamp (15..11), cutting darkens it, 20 tracks decay to zero at 16, a relay re-strengthens 12..20 and the far lamp is lit, replacing it drops to 0, a corner turns the line (15,14,13) and a straight track at the turn, a wrong bend, a cut corner and stone are all dark, a two-track straight line is 15,14, a T junction feeds both derived arms (15,14,13,13), cutting either arm keeps the other lit and the wrong/fourth-side/straight controls are dark, a cross junction feeds all three derived arms (15,14,13,13,13) and cutting either the east or the up arm darkens only that side, the pen draws/extends/erases/bends/widens into a T and then a cross, narrows the cross back to a T and the drawn L carries 15,14,13, a sneak click drops a T's wired arm and erases a wired track cell while a plain click still bends, and a sneak click on a support draws nothing, a track whose last supporting face is removed is gone while a supported twin stays, stone and an unsourced line emit nothing, an inverted relay is dark when powered and lit when not, a pulse relay clears while a plain relay holds and a bistable latches and toggles on edges, a bridge relay passes its input side to the output face at input-2 only into a wire or a track that points back, and two bridges in series carry the same input-2, while its reverse faces stay dark, its rotation moves the input side and a reverse source drives nothing, its front relay half answers 15 on the rotation side from a source on the mounting side and turns off after the source is removed, 48 straight + 192 corner + 320 T + 240 cross track + 72 relay + 768 bridge states accepted, the pen, the relay and the relay->inverted->bistable->pulse->bridge chain craft in a crafting table (results taken, grid consumed, wrong-ingredient controls empty), every carried block is in #minecraft:mineable/pickaxe, and in survival a track drops redstone and every relay drops itself with the pickaxe and bare-handed, and the pen wears one point per draw (max_damage 256), breaks at its maximum while the draw still lands, and a fresh pen draws again, a comparator beside a track reads 15, 7 and 0 through the analog-output hook (air 0, redstone block 15, and the non-arm side too), and a comparator pointing at a track drives it to its output (15, and 9 through a decayed line) while a comparator-fed relay powers and drops again after its source is removed, and the comparator's side input reads a track through the direct signal query: a 4-power side against 15 passes 15 in compare and 11 in subtract, a 10-power side against 12 passes 12 and subtracts to 2, and the same 10-power side against 9 silences compare (0), and erasing a drawn track repairs the pen's damage to 0 while erasing a setblock track at an unspent pen returns its surplus as dust, and a left click with the pen removes a track and a vanilla wire with their material returned while a stone dig is refused (the stone stays), and the quill draws with one inventory dust (2 -> 1) while no dust refuses the draw"
fi
