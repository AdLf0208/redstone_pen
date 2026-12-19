// Redstone Pen for Horizon — the two-or-three-arm track model (pure).
//
// Ported from Redstone Pen 1.11.42 (stfwi/redstonepen, MIT) for Minecraft Java
// 1.21.1 NeoForge. Upstream source read for behaviour only; this is a
// clean-room Rust rewrite.
//
// Upstream packs up to 24 independent wire segments into one block's block
// entity (four in-plane directions on each of six faces) plus six face
// connectors. A block state cannot express that, so this slice is the
// documented simplification: one track per block position with **two or
// three arms** and one `power` value 0..15. Two opposite arms are a straight
// track (an `axis`), two perpendicular arms are a corner, and three arms are
// a T — the largest net the state model holds. Multiple tracks, centre
// connectors and per-face attachment stay out of scope.
//
// The signal model keeps upstream's rules: a track answers its power on all
// its arms, a track-to-track step costs one, a vanilla redstone wire costs
// one, a non-wire source (a redstone block, a lever, a relay) seeds its full
// strength, and a relay re-emits 15 from one output face.

/// The six faces in Minecraft's `Direction` ordinal order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dir {
    Down,
    Up,
    North,
    South,
    West,
    East,
}

impl Dir {
    /// The six faces in ordinal order.
    pub const ALL: [Dir; 6] = [
        Dir::Down,
        Dir::Up,
        Dir::North,
        Dir::South,
        Dir::West,
        Dir::East,
    ];

    pub fn opposite(self) -> Dir {
        match self {
            Dir::Down => Dir::Up,
            Dir::Up => Dir::Down,
            Dir::North => Dir::South,
            Dir::South => Dir::North,
            Dir::West => Dir::East,
            Dir::East => Dir::West,
        }
    }

    /// The `Direction` ordinal (Down 0 … East 5).
    pub fn index(self) -> usize {
        match self {
            Dir::Down => 0,
            Dir::Up => 1,
            Dir::North => 2,
            Dir::South => 3,
            Dir::West => 4,
            Dir::East => 5,
        }
    }

    pub fn axis(self) -> Axis {
        match self {
            Dir::Down | Dir::Up => Axis::Y,
            Dir::North | Dir::South => Axis::Z,
            Dir::West | Dir::East => Axis::X,
        }
    }

    pub fn offset(self, [x, y, z]: [i32; 3]) -> [i32; 3] {
        match self {
            Dir::Down => [x, y - 1, z],
            Dir::Up => [x, y + 1, z],
            Dir::North => [x, y, z - 1],
            Dir::South => [x, y, z + 1],
            Dir::West => [x - 1, y, z],
            Dir::East => [x + 1, y, z],
        }
    }

    pub fn from_name(name: &str) -> Option<Dir> {
        Some(match name {
            "down" => Dir::Down,
            "up" => Dir::Up,
            "north" => Dir::North,
            "south" => Dir::South,
            "west" => Dir::West,
            "east" => Dir::East,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Dir::Down => "down",
            Dir::Up => "up",
            Dir::North => "north",
            Dir::South => "south",
            Dir::West => "west",
            Dir::East => "east",
        }
    }
}

/// A straight track's axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Axis {
    X,
    Y,
    Z,
}

impl Axis {
    pub fn from_name(name: &str) -> Option<Axis> {
        Some(match name {
            "x" => Axis::X,
            "y" => Axis::Y,
            "z" => Axis::Z,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Axis::X => "x",
            Axis::Y => "y",
            Axis::Z => "z",
        }
    }

    /// The two opposite faces a track runs between.
    pub fn directions(self) -> [Dir; 2] {
        match self {
            Axis::X => [Dir::West, Dir::East],
            Axis::Y => [Dir::Down, Dir::Up],
            Axis::Z => [Dir::North, Dir::South],
        }
    }
}

/// A track's net: the two to four faces its arms reach, at one power.
///
/// Upstream joins wire segments into nets through a shared face or an internal
/// edge (`RedstoneTrack.java:145-160`, `:1165-1180`, `:1208-1316`) and copies
/// the net's one power to every internal side (`:1103-1106`). A ported track
/// is that net reduced to its arms: two opposite arms are a straight track,
/// two perpendicular arms a corner, three distinct arms a T and four a cross.
/// Four arms is the largest net a block can hold: all six faces would need a
/// fifth and sixth arm, and a block state has at most four neighbours it can
/// point at without a self-loop (C(6,4)=15 quadruples, 48 bends and 2304
/// states in all, far below the pin's 2^20 `MAX_STATES`). The arms are
/// canonically ordered by [`Dir::index`], so a set has exactly one `Shape`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Shape {
    /// The arms, padded with a copy of the last one up to four.
    arms: [Dir; 4],
    arity: Arity,
}

/// How many arms a [`Shape`] reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Arity {
    Two,
    Three,
    Four,
}

impl Arity {
    fn len(self) -> usize {
        match self {
            Arity::Two => 2,
            Arity::Three => 3,
            Arity::Four => 4,
        }
    }
}

impl Shape {
    /// A straight track between the two faces of `axis`.
    pub fn straight(axis: Axis) -> Shape {
        let [a, b] = axis.directions();
        Self::pair(a, b).expect("an axis names two distinct faces")
    }

    /// Two perpendicular arms, or `None` for faces that are the same or
    /// opposite (a corner needs a real 90° turn).
    pub fn corner(a: Dir, b: Dir) -> Option<Shape> {
        if a == b || a.opposite() == b {
            return None;
        }
        Self::pair(a, b)
    }

    /// Three distinct arms: a T. `None` when two of the faces coincide.
    pub fn tee(a: Dir, b: Dir, c: Dir) -> Option<Shape> {
        let mut arms = [a, b, c];
        arms.sort_by_key(|dir| dir.index());
        if arms[0] == arms[1] || arms[1] == arms[2] {
            return None;
        }
        Some(Shape {
            arms: [arms[0], arms[1], arms[2], arms[2]],
            arity: Arity::Three,
        })
    }

    /// Four distinct arms: a cross. `None` when two of the faces coincide.
    pub fn cross(a: Dir, b: Dir, c: Dir, d: Dir) -> Option<Shape> {
        let mut arms = [a, b, c, d];
        arms.sort_by_key(|dir| dir.index());
        if arms[0] == arms[1] || arms[1] == arms[2] || arms[2] == arms[3] {
            return None;
        }
        Some(Shape {
            arms,
            arity: Arity::Four,
        })
    }

    /// Two distinct faces, canonically ordered, padded for the fixed array.
    fn pair(a: Dir, b: Dir) -> Option<Shape> {
        if a == b {
            return None;
        }
        let arms = if a.index() < b.index() {
            [a, b, b, b]
        } else {
            [b, a, a, a]
        };
        Some(Shape {
            arms,
            arity: Arity::Two,
        })
    }

    /// The arms in canonical order, one entry per face the net reaches.
    pub fn arms(&self) -> &[Dir] {
        &self.arms[..self.arity.len()]
    }

    /// How many arms the net has: two, three for a T, four for a cross.
    pub fn arity(&self) -> usize {
        self.arity.len()
    }

    /// Whether the track answers on `dir` (the face toward the reader).
    pub fn has_arm(&self, dir: Dir) -> bool {
        self.arms().contains(&dir)
    }

    /// The `bend` property value of this shape: `none` for a straight track,
    /// the arms' names for a corner (`north_east`), a T
    /// (`south_west_east`) or a cross (`north_south_west_east`).
    pub fn bend_name(&self) -> &'static str {
        match *self.arms() {
            [a, b] if a.opposite() == b => "none",
            [a, b] => corner_name(a, b),
            [a, b, c] => tee_name(a, b, c),
            [a, b, c, d] => cross_name(a, b, c, d),
            _ => "none",
        }
    }

    /// The shape a track state declares: its `axis` and `bend` properties.
    pub fn from_bend(axis: Axis, bend: &str) -> Option<Shape> {
        if bend == "none" {
            return Some(Shape::straight(axis));
        }
        if let Some((a, b)) = corner_from_name(bend) {
            return Shape::corner(a, b);
        }
        if let Some((a, b, c)) = tee_from_name(bend) {
            return Shape::tee(a, b, c);
        }
        let (a, b, c, d) = cross_from_name(bend)?;
        Shape::cross(a, b, c, d)
    }

    /// The state's `axis` value: the axis of the first arm in canonical order,
    /// which is the bar the content's approximate collision box follows.
    pub fn axis(&self) -> Axis {
        self.arms()[0].axis()
    }
}

/// The twelve corner property names, by canonical arm pair.
const CORNER_NAMES: [(&str, Dir, Dir); 12] = [
    ("down_north", Dir::Down, Dir::North),
    ("down_south", Dir::Down, Dir::South),
    ("down_west", Dir::Down, Dir::West),
    ("down_east", Dir::Down, Dir::East),
    ("up_north", Dir::Up, Dir::North),
    ("up_south", Dir::Up, Dir::South),
    ("up_west", Dir::Up, Dir::West),
    ("up_east", Dir::Up, Dir::East),
    ("north_west", Dir::North, Dir::West),
    ("north_east", Dir::North, Dir::East),
    ("south_west", Dir::South, Dir::West),
    ("south_east", Dir::South, Dir::East),
];

/// The twenty T property names, by canonical arm triple (index order).
const TEE_NAMES: [(&str, Dir, Dir, Dir); 20] = [
    ("down_up_north", Dir::Down, Dir::Up, Dir::North),
    ("down_up_south", Dir::Down, Dir::Up, Dir::South),
    ("down_up_west", Dir::Down, Dir::Up, Dir::West),
    ("down_up_east", Dir::Down, Dir::Up, Dir::East),
    ("down_north_south", Dir::Down, Dir::North, Dir::South),
    ("down_north_west", Dir::Down, Dir::North, Dir::West),
    ("down_north_east", Dir::Down, Dir::North, Dir::East),
    ("down_south_west", Dir::Down, Dir::South, Dir::West),
    ("down_south_east", Dir::Down, Dir::South, Dir::East),
    ("down_west_east", Dir::Down, Dir::West, Dir::East),
    ("up_north_south", Dir::Up, Dir::North, Dir::South),
    ("up_north_west", Dir::Up, Dir::North, Dir::West),
    ("up_north_east", Dir::Up, Dir::North, Dir::East),
    ("up_south_west", Dir::Up, Dir::South, Dir::West),
    ("up_south_east", Dir::Up, Dir::South, Dir::East),
    ("up_west_east", Dir::Up, Dir::West, Dir::East),
    ("north_south_west", Dir::North, Dir::South, Dir::West),
    ("north_south_east", Dir::North, Dir::South, Dir::East),
    ("north_west_east", Dir::North, Dir::West, Dir::East),
    ("south_west_east", Dir::South, Dir::West, Dir::East),
];

fn corner_name(a: Dir, b: Dir) -> &'static str {
    CORNER_NAMES
        .iter()
        .find(|(_, ca, cb)| (*ca == a && *cb == b) || (*ca == b && *cb == a))
        .map_or("none", |(name, _, _)| name)
}

fn corner_from_name(name: &str) -> Option<(Dir, Dir)> {
    CORNER_NAMES
        .iter()
        .find(|(n, _, _)| *n == name)
        .map(|(_, a, b)| (*a, *b))
}

fn tee_name(a: Dir, b: Dir, c: Dir) -> &'static str {
    TEE_NAMES
        .iter()
        .find(|(_, ta, tb, tc)| (*ta, *tb, *tc) == (a, b, c))
        .map_or("none", |(name, _, _, _)| name)
}

fn tee_from_name(name: &str) -> Option<(Dir, Dir, Dir)> {
    TEE_NAMES
        .iter()
        .find(|(n, _, _, _)| *n == name)
        .map(|(_, a, b, c)| (*a, *b, *c))
}

/// The fifteen cross property names, by canonical arm quadruple (index order).
const CROSS_NAMES: [(&str, Dir, Dir, Dir, Dir); 15] = [
    (
        "down_up_north_south",
        Dir::Down,
        Dir::Up,
        Dir::North,
        Dir::South,
    ),
    (
        "down_up_north_west",
        Dir::Down,
        Dir::Up,
        Dir::North,
        Dir::West,
    ),
    (
        "down_up_north_east",
        Dir::Down,
        Dir::Up,
        Dir::North,
        Dir::East,
    ),
    (
        "down_up_south_west",
        Dir::Down,
        Dir::Up,
        Dir::South,
        Dir::West,
    ),
    (
        "down_up_south_east",
        Dir::Down,
        Dir::Up,
        Dir::South,
        Dir::East,
    ),
    (
        "down_up_west_east",
        Dir::Down,
        Dir::Up,
        Dir::West,
        Dir::East,
    ),
    (
        "down_north_south_west",
        Dir::Down,
        Dir::North,
        Dir::South,
        Dir::West,
    ),
    (
        "down_north_south_east",
        Dir::Down,
        Dir::North,
        Dir::South,
        Dir::East,
    ),
    (
        "down_north_west_east",
        Dir::Down,
        Dir::North,
        Dir::West,
        Dir::East,
    ),
    (
        "down_south_west_east",
        Dir::Down,
        Dir::South,
        Dir::West,
        Dir::East,
    ),
    (
        "up_north_south_west",
        Dir::Up,
        Dir::North,
        Dir::South,
        Dir::West,
    ),
    (
        "up_north_south_east",
        Dir::Up,
        Dir::North,
        Dir::South,
        Dir::East,
    ),
    (
        "up_north_west_east",
        Dir::Up,
        Dir::North,
        Dir::West,
        Dir::East,
    ),
    (
        "up_south_west_east",
        Dir::Up,
        Dir::South,
        Dir::West,
        Dir::East,
    ),
    (
        "north_south_west_east",
        Dir::North,
        Dir::South,
        Dir::West,
        Dir::East,
    ),
];

fn cross_name(a: Dir, b: Dir, c: Dir, d: Dir) -> &'static str {
    CROSS_NAMES
        .iter()
        .find(|(_, ca, cb, cc, cd)| (*ca, *cb, *cc, *cd) == (a, b, c, d))
        .map_or("none", |(name, _, _, _, _)| name)
}

fn cross_from_name(name: &str) -> Option<(Dir, Dir, Dir, Dir)> {
    CROSS_NAMES
        .iter()
        .find(|(n, _, _, _, _)| *n == name)
        .map(|(_, a, b, c, d)| (*a, *b, *c, *d))
}

/// The gesture a pen click carries: a plain click draws, a sneak click erases.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClickMode {
    Draw,
    Erase,
}

/// What a pen click on an existing track does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClickAction {
    /// The clicked face is an arm: add a straight track in that block.
    Extend(Dir),
    /// The clicked side becomes the second arm, keeping the arm that is
    /// already wired to a neighbour and dropping the unwired one.
    Bend(Shape),
    /// Every arm is wired: the clicked side becomes a third arm (a T) or a
    /// fourth one (a cross).
    Widen(Shape),
    /// A sneak click on a T's or cross's arm drops that arm and keeps the rest.
    Narrow(Shape),
    /// Remove the whole track cell.
    Erase,
    /// Not representable (a fifth arm, or a U-turn): consume the click and
    /// change nothing.
    Refuse,
}

/// What a click on `face` does to a track, given which arms reach a wired
/// neighbour (a track that points back, a vanilla wire, or a signal source).
///
/// Upstream's pen adds the clicked in-plane segment and the neighbouring ones
/// that already have a wire pointing back (`RedstoneTrack.java:838-857`,
/// `:934-944`), which is how a drawn line grows a corner. This port reduces
/// the gesture to the nets it can express: a side click bends a one-wired-arm
/// net, widens a fully wired T into a cross, and a sneak click is upstream's
/// separate remove gesture (`:473-477`, `RedstonePenItem.java:227-245`):
/// it drops the clicked arm of a T or cross, or the whole cell.
pub fn click_action(shape: Shape, face: Dir, wired: &[bool], mode: ClickMode) -> ClickAction {
    if mode == ClickMode::Erase {
        return erase_action(shape, face);
    }
    if shape.has_arm(face) {
        return ClickAction::Extend(face);
    }
    let live = wired.iter().filter(|wired| **wired).count();
    if live == 0 {
        return ClickAction::Erase;
    }
    // A T or cross only grows when every arm it has is wired; otherwise the
    // click is refused (a cross has no fifth arm to grow).
    if shape.arity() > 2 && live < shape.arity() {
        return ClickAction::Refuse;
    }
    let Some(kept) = shape
        .arms()
        .iter()
        .copied()
        .enumerate()
        .find(|(index, _)| wired.get(*index) == Some(&true))
        .map(|(_, dir)| dir)
    else {
        return ClickAction::Erase;
    };
    if live == 1 {
        // A click on the back of the kept arm would straighten the track
        // across the block; that is not the bend gesture.
        if face == kept.opposite() {
            return ClickAction::Refuse;
        }
        return Shape::pair(kept, face).map_or(ClickAction::Refuse, ClickAction::Bend);
    }
    match *shape.arms() {
        [a, b] => Shape::tee(a, b, face).map_or(ClickAction::Refuse, ClickAction::Widen),
        [a, b, c] => Shape::cross(a, b, c, face).map_or(ClickAction::Refuse, ClickAction::Widen),
        _ => ClickAction::Refuse,
    }
}

/// A sneak click: a T or cross loses just the clicked arm, anything else
/// loses the cell. Upstream's remove gesture drops the clicked segment too.
fn erase_action(shape: Shape, face: Dir) -> ClickAction {
    drop_arm(shape, face).map_or(ClickAction::Erase, ClickAction::Narrow)
}

fn drop_arm(shape: Shape, face: Dir) -> Option<Shape> {
    if !shape.has_arm(face) {
        return None;
    }
    let mut kept = [Dir::Down; 4];
    let mut count = 0;
    for arm in shape.arms() {
        if *arm != face {
            kept[count] = *arm;
            count += 1;
        }
    }
    from_arms(&kept[..count])
}

/// The shape a set of arms makes, or `None` below two arms.
fn from_arms(arms: &[Dir]) -> Option<Shape> {
    match arms {
        [a, b] => Shape::pair(*a, *b),
        [a, b, c] => Shape::tee(*a, *b, *c),
        [a, b, c, d] => Shape::cross(*a, *b, *c, *d),
        _ => None,
    }
}

/// What a track's end sees in the block beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Supply {
    /// Air, an unpowered block, or a track on another axis.
    None,
    /// Another track: a step costs one (`RedstoneTrack.handleNetNeighborChanged`).
    Track(u8),
    /// A vanilla redstone wire: a step costs one.
    Wire(u8),
    /// Any other signal source: its full strength, no step cost.
    Source(u8),
}

/// The strength one end contributes to the track it feeds.
pub fn supply_power(supply: Supply) -> u8 {
    match supply {
        Supply::None => 0,
        Supply::Track(power) | Supply::Wire(power) => power.min(15).saturating_sub(1),
        Supply::Source(power) => power.min(15),
    }
}

/// A track's power: the strongest arm, after each arm's step cost. A T or
/// cross is one net, so every arm carries this one value
/// (`RedstoneTrack.java:1098-1106`).
pub fn track_power(ends: &[Supply]) -> u8 {
    ends.iter().copied().map(supply_power).max().unwrap_or(0)
}

/// The power a track answers on `travel` (the signal's source-to-reader face).
///
/// A net answers on every one of its arms (`RedstoneTrack.java:1103-1106`),
/// so a corner answers on both of its faces, a straight track on its axis,
/// a T on all three arms and a cross on all four.
pub fn track_signal(power: u8, shape: Shape, travel: Dir) -> i32 {
    if shape.has_arm(travel) {
        i32::from(power.min(15))
    } else {
        0
    }
}

/// What a comparator reads from one of this port's blocks: the pin's
/// `has_analog_output` + `analog_output` pair (`BlockState.getAnalogOutputSignal`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnalogSource {
    /// A track: its stored net power, answered on every face, as vanilla's
    /// redstone wire answers its power whichever side the comparator touches.
    Track { power: u8 },
    /// A relay or bridge: the directional answer its `block_signal` already
    /// gives on the face the comparator touches (upstream declares no analog
    /// output for them, `CircuitComponents.java:234-238`).
    Directional { signal: i32 },
}

/// The comparator answer, clamped to the hook's 0..=15 contract.
pub fn analog_output(source: AnalogSource) -> i32 {
    match source {
        AnalogSource::Track { power } => i32::from(power.min(15)),
        AnalogSource::Directional { signal } => signal.clamp(0, 15),
    }
}

/// The strongest of a relay's input sides.
pub fn relay_input(inputs: &[u8]) -> u8 {
    inputs.iter().copied().map(|p| p.min(15)).max().unwrap_or(0)
}

/// A relay is powered while any input side carries a signal.
pub fn relay_powered(inputs: &[u8]) -> bool {
    relay_input(inputs) > 0
}

/// The relay variants upstream's `CircuitComponents` registers; the plain
/// relay is the one slice 1 already shipped.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RelayKind {
    Plain,
    Inverted,
    Pulse,
    Bistable,
}

impl RelayKind {
    pub const ALL: [RelayKind; 4] = [
        RelayKind::Plain,
        RelayKind::Inverted,
        RelayKind::Pulse,
        RelayKind::Bistable,
    ];

    /// The block id each variant is registered under (`ModContent.java:59-90`).
    pub fn block_id(self) -> &'static str {
        match self {
            RelayKind::Plain => "redstonepen:relay",
            RelayKind::Inverted => "redstonepen:inverted_relay",
            RelayKind::Pulse => "redstonepen:pulse_relay",
            RelayKind::Bistable => "redstonepen:bistable_relay",
        }
    }

    pub fn from_block_id(name: &str) -> Option<RelayKind> {
        RelayKind::ALL
            .into_iter()
            .find(|kind| kind.block_id() == name)
    }

    /// Whether the variant carries upstream's `STATE` latch (0/1). The plain
    /// and inverted relays only have `POWERED` (`CircuitComponents.java:552`).
    pub fn has_state(self) -> bool {
        matches!(self, RelayKind::Pulse | RelayKind::Bistable)
    }
}

/// A relay's stored phase: `powered` is upstream's input edge detector and
/// `state` is the variant latch (`STATE`, used by pulse and bistable).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RelayPhase {
    pub powered: bool,
    pub state: bool,
}

/// Upstream schedules a 2-tick block tick when a plain or inverted relay has
/// to turn its output off (`CircuitComponents.java:500-503`, `:535-537`).
pub const RELAY_OFF_DELAY_TICKS: u8 = 2;

/// The pulse relay clears its `STATE` two ticks after the rising edge
/// (`CircuitComponents.java:597-628`).
pub const PULSE_TICKS: u8 = 2;

/// The boolean the variant drives on its output face (`getSignal`).
pub fn relay_output(kind: RelayKind, phase: RelayPhase) -> bool {
    match kind {
        // RelayBlock: POWERED (`:474-479`).
        RelayKind::Plain => phase.powered,
        // InvertedRelayBlock: !POWERED (`:518-520`).
        RelayKind::Inverted => !phase.powered,
        // PulseRelayBlock / BistableRelayBlock: STATE (`:558-560`, `:593-595`).
        RelayKind::Pulse | RelayKind::Bistable => phase.state,
    }
}

/// The 0/15 signal a variant answers on `travel`, its output face only.
pub fn relay_variant_signal(kind: RelayKind, phase: RelayPhase, output: Dir, travel: Dir) -> i32 {
    if travel == output && relay_output(kind, phase) {
        15
    } else {
        0
    }
}

/// The phase a variant moves to on an input edge, or `None` while the input
/// matches the stored edge detector.
///
/// - bistable toggles `state` on a rising edge and holds it when the input
///   falls (`CircuitComponents.java:562-584`);
/// - pulse sets `state` on a rising edge; the scheduled tick clears it
///   (`:593-628`);
/// - plain and inverted track the input in `powered` (`:482-505`, `:522-549`).
pub fn relay_edge(kind: RelayKind, input_powered: bool, phase: RelayPhase) -> Option<RelayPhase> {
    if input_powered == phase.powered {
        return None;
    }
    Some(match kind {
        RelayKind::Plain | RelayKind::Inverted => RelayPhase {
            powered: input_powered,
            state: false,
        },
        RelayKind::Pulse => RelayPhase {
            powered: input_powered,
            state: input_powered || phase.state,
        },
        RelayKind::Bistable => RelayPhase {
            powered: input_powered,
            state: if input_powered {
                !phase.state
            } else {
                phase.state
            },
        },
    })
}

/// The phase a **scheduled** relay tick writes, or none when it must write
/// nothing.
///
/// Upstream's `scheduleTick(pos, this, 2)` calls `tick()` at the deadline, and
/// `tick()` recomputes `shouldBePowered()` there; it does not apply the edge it
/// saw when it was armed. So the delivery only lands when the input still
/// implies the captured edge: a plain relay whose input falls and returns
/// inside the two-tick window stays on instead of being turned off by a stale
/// decision.
#[must_use]
pub fn delivered_phase(
    kind: RelayKind,
    input_powered: bool,
    current: RelayPhase,
    captured: Option<RelayPhase>,
) -> Option<RelayPhase> {
    let captured = captured?;
    (relay_edge(kind, input_powered, current) == Some(captured)).then_some(captured)
}

/// Whether this edge has to wait `RELAY_OFF_DELAY_TICKS` because it turns the
/// output off: a plain relay's falling input, an inverted relay's rising input.
pub fn relay_delayed_off(kind: RelayKind, input_powered: bool, phase: RelayPhase) -> bool {
    match kind {
        RelayKind::Plain => !input_powered && phase.powered,
        RelayKind::Inverted => input_powered && !phase.powered,
        RelayKind::Pulse | RelayKind::Bistable => false,
    }
}

/// Whether an immediate edge write must notify the output face. Bistable and
/// pulse only notify when their latched output turns on; the inverted relay's
/// delayed turn-off is notified when the delayed write lands.
pub fn relay_notifies(kind: RelayKind, input_powered: bool, before: RelayPhase) -> bool {
    match kind {
        RelayKind::Plain => input_powered,
        RelayKind::Inverted => !input_powered,
        RelayKind::Pulse => input_powered && !before.state,
        RelayKind::Bistable => input_powered,
    }
}

/// The axis a track gets when drawn on `face` (the clicked face).
///
/// The look vector is projected onto the face's plane and the dominant
/// in-plane axis wins; a look straight along the face normal falls back to the
/// horizontal axis of that plane. `yaw`/`pitch` are degrees, Minecraft's
/// convention (yaw 0 looks south, pitch 90 looks down).
pub fn placement_axis(face: Dir, yaw: f32, pitch: f32) -> Axis {
    // Minecraft: yaw 0 looks south (+z), 90 west (-x); pitch 90 looks down.
    let look = look_vector(yaw, pitch);
    let normal = match face {
        Dir::Down => [0.0, -1.0, 0.0],
        Dir::Up => [0.0, 1.0, 0.0],
        Dir::North => [0.0, 0.0, -1.0],
        Dir::South => [0.0, 0.0, 1.0],
        Dir::West => [-1.0, 0.0, 0.0],
        Dir::East => [1.0, 0.0, 0.0],
    };
    let along = look[0] * normal[0] + look[1] * normal[1] + look[2] * normal[2];
    let projected = [
        look[0] - along * normal[0],
        look[1] - along * normal[1],
        look[2] - along * normal[2],
    ];
    // The first two axes of the face's plane, and the horizontal default when
    // the look runs straight along the face normal.
    let (first, second, first_axis, second_axis, fallback) = match face.axis() {
        Axis::Y => (
            projected[0].abs(),
            projected[2].abs(),
            Axis::X,
            Axis::Z,
            Axis::Z,
        ),
        Axis::Z => (
            projected[0].abs(),
            projected[1].abs(),
            Axis::X,
            Axis::Y,
            Axis::X,
        ),
        Axis::X => (
            projected[2].abs(),
            projected[1].abs(),
            Axis::Z,
            Axis::Y,
            Axis::Z,
        ),
    };
    const EPSILON: f32 = 1e-4;
    if first <= EPSILON && second <= EPSILON {
        fallback
    } else if first > second {
        first_axis
    } else {
        second_axis
    }
}

/// Whether two adjacent tracks join: `other` sits on one of `shape`'s arms
/// and `other_shape` holds the arm that points back.
///
/// Upstream only joins a segment to a neighbouring track whose matching
/// segment points the other way (`RedstoneTrack.java:1230-1246`).
pub fn connected(shape: Shape, pos: [i32; 3], other_shape: Shape, other: [i32; 3]) -> bool {
    shape
        .arms()
        .iter()
        .copied()
        .any(|arm| arm.offset(pos) == other && other_shape.has_arm(arm.opposite()))
}

/// Whether a track keeps its cell: at least one adjacent face is a support.
///
/// Upstream removes the wire elements on a face whose block no longer supports
/// them and removes the track when no element remains
/// (`RedstoneTrack.RedstoneTrackBlock.updateShape` at `:451-461` calls
/// `handleShapeUpdate`, which drops every element on an unsupported face and
/// answers `getWireFlags() != 0`; `canBePlacedOnFace` at `:346-355` is the
/// per-face answer). This port's block state does not record which faces carry
/// wire elements, so the necessary condition it can check is "some face is a
/// support". A `None` face is an unreadable one (a stale handle or an unloaded
/// block) and keeps the track rather than destroying it on a failed read.
#[must_use]
pub fn supported(faces: [Option<bool>; 6]) -> bool {
    faces.iter().any(|face| *face != Some(false))
}

/// A block of this port's own power: its direct answer (measured: the engine adds the power a
/// solid block conducts to its plain answer, so a 14-power track answered 15 there).
#[must_use]
pub fn own_signal(direct: u8) -> u8 {
    direct.min(15)
}

/// A foreign block's power as a source, from the two answers the engine gives.
///
/// Measured on the pinned build (the table in `notes.md`): `LevelRef::signal` is documented as
/// "power it conducts included", so a **conductor** answers the power it receives — a lit lamp
/// beside a track answers that track's power, stone under a lever answers 15 — while a source
/// answers its own. `direct_signal_to` is exactly what the block receives, so a block that
/// reports nothing but what it receives is a conductor, not a source; vanilla's sources are named
/// so the corner where a source happens to receive exactly what it emits is still a source.
/// A source the table does not know is recognised by the two answers differing.
#[must_use]
pub fn foreign_signal(plain: u8, conducted: u8, known_source: bool) -> u8 {
    let plain = plain.min(15);
    if !known_source && plain == conducted.min(15) {
        0
    } else {
        plain
    }
}

/// Whether `block` is one of vanilla's redstone sources: the blocks whose own signal is their
/// power rather than the power they conduct. The names are the vanilla ones this pin ships.
#[must_use]
pub fn vanilla_source(block: &str) -> bool {
    let name = block.strip_prefix("minecraft:").unwrap_or(block);
    matches!(
        name,
        "redstone_block"
            | "redstone_torch"
            | "redstone_wall_torch"
            | "lever"
            | "repeater"
            | "comparator"
            | "observer"
            | "target"
            | "daylight_detector"
            | "trapped_chest"
            | "detector_rail"
            | "lectern"
            | "sculk_sensor"
            | "calibrated_sculk_sensor"
            | "tripwire_hook"
            | "redstone_wire"
            | "lightning_rod"
    ) || name.ends_with("_button")
        || name.ends_with("_pressure_plate")
}

/// The end of a track arm a direction is named from.
///
/// A level signal query (`SignalGetter.getSignal(pos, direction)`) names the
/// direction from the asking block to the block it reads: a track asks with the
/// arm it reaches through ([`ReadSide::TowardSource`]). The `block_signal` hook
/// and this port's own travel model are named from the answering block instead
/// (the hook's `face` is the side that touches the reader), which is the same
/// arm seen from its other end ([`ReadSide::TowardReader`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadSide {
    /// From the reader toward the block being read: vanilla's `direction`.
    TowardSource,
    /// From the block being read toward the reader: the hook's `face`, the model's travel.
    TowardReader,
}

/// The direction to name for a neighbour on `arm`, read from `side`.
#[must_use]
pub fn read_direction(arm: Dir, side: ReadSide) -> Dir {
    match side {
        ReadSide::TowardSource => arm,
        ReadSide::TowardReader => arm.opposite(),
    }
}

/// The output face of a relay placed against `support_face`.
pub fn relay_facing(support_face: Dir) -> Dir {
    support_face.opposite()
}

// ---------------------------------------------------------------------------
// The bridge relay: a directional pass at input - 2
// ---------------------------------------------------------------------------

/// The four sides perpendicular to a bridge's output face, in a right-handed
/// cycle around it (`output x side`). `rotation` indexes this cycle to pick the
/// side the pass reads, so the reverse side is two places away.
#[must_use]
pub fn bridge_sides(output: Dir) -> [Dir; 4] {
    let start = if output.axis() == Axis::Y {
        Dir::North
    } else {
        Dir::Up
    };
    let mut sides = [start; 4];
    for index in 1..4 {
        sides[index] = quarter_turn(sides[index - 1], output);
    }
    sides
}

/// One right-handed quarter turn of `side` around `axis` (`axis × side`).
fn quarter_turn(side: Dir, axis: Dir) -> Dir {
    let [ax, ay, az] = face_vector(axis);
    let [sx, sy, sz] = face_vector(side);
    face_from_vector([ay * sz - az * sy, az * sx - ax * sz, ax * sy - ay * sx])
        .expect("the cross product of two perpendicular faces is a face")
}

/// The side a bridge takes its pass input from: the rotation's side.
#[must_use]
pub fn bridge_input(output: Dir, rotation: u8) -> Dir {
    bridge_sides(output)[usize::from(rotation) % 4]
}

/// The pass value: upstream's `-2` attenuation (`CircuitComponents.java:643`,
/// `:657`, `:684`), floored at zero.
#[must_use]
pub fn bridge_power(input: u8) -> u8 {
    input.min(15).saturating_sub(2)
}

/// The power a bridge answers toward `travel`: upstream's two halves of
/// `getSignal` (`CircuitComponents.java:686-698`). The relay half answers
/// `POWERED ? 15 : 0` on `getOutputFacing` — the rotation side this port calls
/// the input, since the port's `facing` is upstream's mounting `FACING` and its
/// rotation cycle is `facing_mapping_[FACING][ROTATION]` (`:377-381`,
/// `:683-698`). The pass half keeps its stored value on the output face. Every
/// other face answers nothing.
#[must_use]
pub fn bridge_signal(power: u8, powered: bool, output: Dir, input: Dir, travel: Dir) -> i32 {
    if travel == input {
        if powered { 15 } else { 0 }
    } else if travel == output {
        i32::from(power.min(15))
    } else {
        0
    }
}

/// What a bridge finds in the cell on its output face, as its pass cares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BridgeTarget {
    /// Nothing that carries redstone: air, a lamp, stone, another relay kind.
    Open,
    /// Redstone wire.
    Wire,
    /// This port's track; `holds_arm` is whether it holds the arm pointing back.
    Track { holds_arm: bool },
    /// Another bridge; `aligned` is the same output and the same rotation parity.
    Bridge { aligned: bool },
}

/// What a bridge answers into the cell on its output face.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BridgeAnswer {
    /// Answer nothing.
    Dark,
    /// Answer the stored pass value.
    Pass,
    /// Read through an aligned bridge to the input behind it.
    Through,
}

/// What a bridge answers into `target`: only wire and a track that points back
/// carry the pass; an aligned bridge is read through; everything else is dark
/// (upstream `BridgeRelayBlock.getSignal`, `CircuitComponents.java:686-698`).
#[must_use]
pub fn bridge_answer(target: BridgeTarget) -> BridgeAnswer {
    match target {
        BridgeTarget::Wire | BridgeTarget::Track { holds_arm: true } => BridgeAnswer::Pass,
        BridgeTarget::Bridge { aligned: true } => BridgeAnswer::Through,
        BridgeTarget::Open
        | BridgeTarget::Track { holds_arm: false }
        | BridgeTarget::Bridge { aligned: false } => BridgeAnswer::Dark,
    }
}

/// Whether two bridges align for the input recursion: the same output face and
/// the same rotation parity (upstream `CircuitComponents.java:651-656`).
#[must_use]
pub fn bridge_aligned(output: Dir, rotation: u8, other_output: Dir, other_rotation: u8) -> bool {
    output == other_output && rotation % 2 == other_rotation % 2
}

/// The sides that can power a bridge: every side except the face its relay half
/// answers on (the front, this port's input) and the side opposite its mount
/// (this port's output), exactly `RelayBlock.isPowered`, inherited by
/// `BridgeRelayBlock` (`CircuitComponents.java:458-465`).
#[must_use]
pub fn bridge_powered_sides(output: Dir, input: Dir) -> [Dir; 4] {
    let mut sides = [Dir::Down; 4];
    let mut next = 0;
    for side in Dir::ALL {
        if side == input || side == output.opposite() {
            continue;
        }
        sides[next] = side;
        next += 1;
    }
    sides
}

/// Whether a bridge's relay half must wait [`RELAY_OFF_DELAY_TICKS`] before it
/// turns off: it is unpowered now while the state still says powered, which is
/// upstream's `scheduleTick(pos, this, 2)` branch in `BridgeRelayBlock.update`
/// (`CircuitComponents.java:705-715`); the delivered tick rechecks the input.
#[must_use]
pub fn bridge_delayed_off(powered_now: bool, powered_state: bool) -> bool {
    powered_state && !powered_now
}

/// The rotation whose input side best matches where a player looks when they
/// place the bridge: the dominant component of the look in the plane
/// perpendicular to the output. A look straight along the output falls back to
/// rotation 0.
#[must_use]
pub fn bridge_rotation(output: Dir, yaw: f32, pitch: f32) -> u8 {
    // The camera direction (yaw 0 looks south, pitch 90 looks down). Unlike
    // [`placement_axis`]'s cheaper projection this must not keep a horizontal
    // component at an extreme pitch, or a straight-down look ties with south.
    let yaw = yaw.to_radians();
    let pitch = pitch.to_radians();
    let look = [
        -yaw.sin() * pitch.cos(),
        -pitch.sin(),
        yaw.cos() * pitch.cos(),
    ];
    let mut best = 0;
    let mut best_dot = f32::NEG_INFINITY;
    for (index, side) in bridge_sides(output).iter().enumerate() {
        let [x, y, z] = face_vector(*side);
        let dot = look[0] * x as f32 + look[1] * y as f32 + look[2] * z as f32;
        if dot > best_dot + 1e-6 {
            best_dot = dot;
            best = index;
        }
    }
    u8::try_from(best).expect("a cycle index is 0..4")
}

/// The look direction for a yaw/pitch in degrees, Minecraft's convention
/// (yaw 0 looks south, pitch 90 looks down).
fn look_vector(yaw: f32, pitch: f32) -> [f32; 3] {
    let yaw = yaw.to_radians();
    let pitch = pitch.to_radians();
    [-yaw.sin(), -pitch.sin(), yaw.cos()]
}

/// A face as a unit vector in Minecraft's coordinates.
fn face_vector(face: Dir) -> [i32; 3] {
    match face {
        Dir::Down => [0, -1, 0],
        Dir::Up => [0, 1, 0],
        Dir::North => [0, 0, -1],
        Dir::South => [0, 0, 1],
        Dir::West => [-1, 0, 0],
        Dir::East => [1, 0, 0],
    }
}

/// A unit vector as the face it points along.
fn face_from_vector([x, y, z]: [i32; 3]) -> Option<Dir> {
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

// ---------------------------------------------------------------------------
// The pen's material cost and the player-placement gate
// ---------------------------------------------------------------------------

/// What one click that adds material costs, in redstone dust: one segment, as upstream's
/// `RedstoneTrack.modifySegments` charges `redstone_use` through `RedstonePenItem::popRedstone`.
/// The port's pen has no durability (the carried item is a plain one-damage template), so the
/// charge comes out of the player's inventory.
pub const DRAW_COST: u32 = 1;

/// The charge for one click: creative pays nothing, otherwise [`DRAW_COST`] when the player holds
/// enough and `None` when they do not, in which case the click adds nothing (upstream's
/// `hasEnoughRedstone` turns an add into a no-op rather than a partial draw). A rewire that only
/// moves arms (bend, narrow) and an erase add no material and are not charged here.
#[must_use]
pub fn draw_charge(creative: bool, available: u32) -> Option<u32> {
    if creative {
        Some(0)
    } else if available >= DRAW_COST {
        Some(DRAW_COST)
    } else {
        None
    }
}

/// What one drawn segment does to the pen's own durability.
///
/// Upstream keeps the pen's redstone in its damage value: `max_damage` is the
/// capacity and `damage` what has been spent (`RedstonePenItem.popRedstone`,
/// `hasEnoughRedstone`). A pen with no maximum is not damageable and pays with
/// the inventory dust instead ([`draw_charge`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PenWear {
    /// Not damageable (no maximum): nothing wears.
    None,
    /// The pen survives with this new damage.
    Worn(u32),
    /// The segment reaches the pen's maximum damage: it breaks (its hand is emptied).
    Broken,
}

/// The wear of one drawn segment on a pen at `damage` of `max_damage`
/// (0 = not damageable).
///
/// The segment that reaches the maximum is spendable and breaks the pen.
/// Upstream's `hasEnoughRedstone` refuses it (`damage < max - amount` is false
/// with one point left), so its pen would stall one point short forever even
/// though `popRedstone` itself empties the hand at `dmg >= max`; the port
/// adopts the corrected behaviour (notes, "Upstream defects fixed").
#[must_use]
pub fn pen_wear(damage: u32, max_damage: u32) -> PenWear {
    if max_damage == 0 {
        return PenWear::None;
    }
    match damage.saturating_add(DRAW_COST) {
        spent if spent >= max_damage => PenWear::Broken,
        spent => PenWear::Worn(spent),
    }
}

/// The material a track cell holds, in the port's click economy: the cheapest
/// a cell of this shape ever cost to build. A straight track or a corner is one
/// click, a T two (a draw and a widen), a cross three; the charge is
/// [`DRAW_COST`] per click, so the value is `arms - 1`.
#[must_use]
pub fn material_value(shape: Shape) -> u32 {
    (shape.arity() - 1) as u32
}

/// The material one pen click hands back: upstream's `pushRedstone` on a
/// removal, where `modifySegments` returns a negative material delta
/// (`RedstoneTrack.java:551-587`, `:857-885`, `RedstonePenItem.java:249-274`).
///
/// Erasing the cell returns its whole [`material_value`]; narrowing a T or
/// cross returns the arm it drops. Drawing, extending, bending or widening
/// adds material and returns none. Because the value is the cheapest build
/// cost, no sequence of clicks can mint material.
#[must_use]
pub fn returned_material(before: Shape, action: ClickAction) -> u32 {
    match action {
        ClickAction::Erase => material_value(before),
        ClickAction::Narrow(after) => material_value(before).saturating_sub(material_value(after)),
        ClickAction::Extend(_)
        | ClickAction::Bend(_)
        | ClickAction::Widen(_)
        | ClickAction::Refuse => 0,
    }
}

/// Where a removal's returned material goes, upstream's `pushRedstone`:
/// the pen's damage (its stored redstone) is repaired first, and only what a
/// full repair leaves over becomes dust. A pen that is not damageable takes
/// the dust directly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaterialReturn {
    /// Nothing to hand back.
    None,
    /// The pen survives with this damage.
    Repair(u32),
    /// The pen is fully repaired and this much redstone dust is left over.
    RepairAndDust(u32),
    /// A pen without a maximum: all of it is dust.
    Dust(u32),
}

/// Upstream `RedstonePenItem.pushRedstone(stack, amount, player)` for one
/// removal: `amount` points of redstone against a pen at `damage` of
/// `max_damage` (0 = not damageable). Creative is the caller's no-op, as the
/// draw charge is.
#[must_use]
pub fn pen_return(damage: u32, max_damage: u32, amount: u32) -> MaterialReturn {
    if amount == 0 {
        return MaterialReturn::None;
    }
    if max_damage == 0 {
        return MaterialReturn::Dust(amount);
    }
    match damage.checked_sub(amount) {
        Some(damage) => MaterialReturn::Repair(damage),
        None => MaterialReturn::RepairAndDust(amount - damage),
    }
}

/// The pen-family item ids: the pen (durability 256) and the quill (no maximum, so
/// it pays from the inventory dust). Upstream registers both as `RedstonePenItem`
/// (`ModContent.java:127-132`); every gesture is shared and only the payment
/// differs, decided by the item's maximum damage, not by its id.
pub const PEN_FAMILY: [&str; 2] = ["redstonepen:pen", "redstonepen:quill"];

/// Whether `item` is a pen-family item, whose clicks are the pen's gestures.
#[must_use]
pub fn is_pen_family(item: &str) -> bool {
    PEN_FAMILY.contains(&item)
}

/// What a left click with the pen does, upstream's `RedstonePenItem.attack`
/// (`:227-245`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PenAttack {
    /// No pen in the acting hand: the dig is the game's own.
    Allow,
    /// A track under the click: apply this action to the cell and hand this
    /// much material back (upstream's `modifySegments(..., no_add=true,
    /// no_remove=false)` returns the removed material).
    Track { action: ClickAction, refund: u32 },
    /// A vanilla redstone wire: remove it and push one dust
    /// (`pushRedstone(stack, 1, player)` then `removeBlock`).
    Wire,
    /// A pen in hand and nothing it removes: refuse the dig, change nothing
    /// (`canAttackBlock` answers `false` for every block while the pen is
    /// held, `:93-102`).
    Refuse,
}

/// The block a pen's left click landed on, as this port can tell it apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClickedBlock {
    /// One of this port's tracks, read as its shape.
    Track(Shape),
    /// Vanilla redstone wire (`Blocks.REDSTONE_WIRE`).
    Wire,
    /// Anything else, including this port's relays (upstream's `attack` does
    /// not remove them).
    Other,
}

/// Upstream `RedstonePenItem.attack` (`:227-245`) reduced to this port's model:
/// a pen-family item in hand always refuses the dig; on a track it runs the
/// erase gesture and pays its material return, on a vanilla wire it removes it
/// with one dust, and on anything else it only refuses. `face` is the clicked
/// face, absent when the host could not name it (the cell is then removed whole).
#[must_use]
pub fn pen_attack(held: Option<&str>, clicked: ClickedBlock, face: Option<Dir>) -> PenAttack {
    match held {
        Some(item) if is_pen_family(item) => match clicked {
            ClickedBlock::Track(shape) => {
                let action = face.map_or(ClickAction::Erase, |face| erase_action(shape, face));
                PenAttack::Track {
                    action,
                    refund: returned_material(shape, action),
                }
            }
            ClickedBlock::Wire => PenAttack::Wire,
            ClickedBlock::Other => PenAttack::Refuse,
        },
        _ => PenAttack::Allow,
    }
}

/// Vanilla's `server.properties` default for `spawn-protection`, and the permission level that
/// bypasses it (`Commands.LEVEL_ADMINS`).
pub const VANILLA_SPAWN_PROTECTION: i32 = 16;
pub const LEVEL_ADMINS: u8 = 2;

/// What the game answers about the player's right to write a track at a destination: the gate
/// vanilla's `ServerLevel.mayInteract` applies to the player's own placement, which the pen's
/// direct `Level.setBlock` write does not.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EditRights {
    pub may_build: bool,
    pub may_use_at: bool,
    /// `[min_x, min_z, max_x, max_z]`, checked per destination.
    pub border: Option<[f64; 4]>,
    pub dedicated: bool,
    pub op: bool,
    pub spawn_protection: i32,
    pub spawn: Option<[i32; 3]>,
    pub in_overworld: bool,
}

/// Whether the player may place a block at `pos`.
#[must_use]
pub fn may_edit(pos: [i32; 3], rights: &EditRights) -> bool {
    rights.may_build
        && rights.may_use_at
        && inside_border(pos, rights.border)
        && !spawn_protected(pos, rights)
}

/// `WorldBorder.isWithinBounds`: the block's own x/z against the border's edges.
#[must_use]
pub fn inside_border(pos: [i32; 3], border: Option<[f64; 4]>) -> bool {
    let Some([min_x, min_z, max_x, max_z]) = border else {
        return true;
    };
    let x = f64::from(pos[0]);
    let z = f64::from(pos[2]);
    x >= min_x && x <= max_x && z >= min_z && z <= max_z
}

/// `DedicatedServer.isSpawnProtected`: a non-operator inside a positive `spawn-protection`
/// radius of the Overworld's shared spawn.
#[must_use]
pub fn spawn_protected(pos: [i32; 3], rights: &EditRights) -> bool {
    if !rights.dedicated || rights.op || rights.spawn_protection <= 0 || !rights.in_overworld {
        return false;
    }
    let Some(spawn) = rights.spawn else {
        return false;
    };
    let radius = rights.spawn_protection.max(1);
    (pos[0] - spawn[0]).abs() <= radius && (pos[2] - spawn[2]).abs() <= radius
}

/// `server.properties`'s `spawn-protection`, or vanilla's default when it carries no number.
#[must_use]
pub fn spawn_protection_from(properties: &str) -> i32 {
    properties
        .lines()
        .filter_map(|line| line.trim().split_once('='))
        .find(|(key, _)| key.trim() == "spawn-protection")
        .and_then(|(_, value)| value.trim().parse::<i32>().ok())
        .unwrap_or(VANILLA_SPAWN_PROTECTION)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opposite_faces_are_involutive() {
        for dir in Dir::ALL {
            assert_eq!(dir.opposite().opposite(), dir);
            assert_ne!(dir.opposite(), dir);
        }
        assert_eq!(Dir::Down.opposite(), Dir::Up);
        assert_eq!(Dir::North.opposite(), Dir::South);
        assert_eq!(Dir::West.opposite(), Dir::East);
    }

    #[test]
    fn faces_keep_the_minecraft_direction_order() {
        assert_eq!(Dir::Down.index(), 0);
        assert_eq!(Dir::Up.index(), 1);
        assert_eq!(Dir::North.index(), 2);
        assert_eq!(Dir::South.index(), 3);
        assert_eq!(Dir::West.index(), 4);
        assert_eq!(Dir::East.index(), 5);
    }

    #[test]
    fn each_face_belongs_to_one_axis() {
        assert_eq!(Dir::Down.axis(), Axis::Y);
        assert_eq!(Dir::Up.axis(), Axis::Y);
        assert_eq!(Dir::North.axis(), Axis::Z);
        assert_eq!(Dir::South.axis(), Axis::Z);
        assert_eq!(Dir::West.axis(), Axis::X);
        assert_eq!(Dir::East.axis(), Axis::X);
    }

    #[test]
    fn an_axis_names_its_two_ends() {
        assert_eq!(Axis::X.directions(), [Dir::West, Dir::East]);
        assert_eq!(Axis::Y.directions(), [Dir::Down, Dir::Up]);
        assert_eq!(Axis::Z.directions(), [Dir::North, Dir::South]);
        for axis in [Axis::X, Axis::Y, Axis::Z] {
            for dir in axis.directions() {
                assert_eq!(dir.axis(), axis);
            }
        }
    }

    #[test]
    fn names_round_trip() {
        for dir in Dir::ALL {
            assert_eq!(Dir::from_name(dir.name()), Some(dir));
        }
        for axis in [Axis::X, Axis::Y, Axis::Z] {
            assert_eq!(Axis::from_name(axis.name()), Some(axis));
        }
        assert_eq!(Dir::from_name("sideways"), None);
        assert_eq!(Axis::from_name("w"), None);
    }

    #[test]
    fn offsets_move_by_one_face() {
        let origin = [4, 64, -2];
        assert_eq!(Dir::Down.offset(origin), [4, 63, -2]);
        assert_eq!(Dir::Up.offset(origin), [4, 65, -2]);
        assert_eq!(Dir::North.offset(origin), [4, 64, -3]);
        assert_eq!(Dir::South.offset(origin), [4, 64, -1]);
        assert_eq!(Dir::West.offset(origin), [3, 64, -2]);
        assert_eq!(Dir::East.offset(origin), [5, 64, -2]);
    }

    #[test]
    fn a_source_seeds_its_strength_and_a_track_step_costs_one() {
        assert_eq!(supply_power(Supply::None), 0);
        assert_eq!(supply_power(Supply::Source(15)), 15);
        assert_eq!(supply_power(Supply::Source(9)), 9);
        assert_eq!(supply_power(Supply::Track(15)), 14);
        assert_eq!(supply_power(Supply::Wire(15)), 14);
        assert_eq!(supply_power(Supply::Track(0)), 0);
        assert_eq!(supply_power(Supply::Wire(1)), 0);
    }

    #[test]
    fn a_track_takes_the_strongest_end() {
        assert_eq!(track_power(&[Supply::None, Supply::None]), 0);
        assert_eq!(track_power(&[Supply::Source(15), Supply::None]), 15);
        // A source on one end beats a decayed track on the other.
        assert_eq!(track_power(&[Supply::Track(3), Supply::Source(15)]), 15);
        // Two fed track ends: the stronger survives after its step cost.
        assert_eq!(track_power(&[Supply::Track(15), Supply::Track(12)]), 14);
        assert_eq!(track_power(&[Supply::Wire(9), Supply::Track(4)]), 8);
        assert_eq!(track_power(&[]), 0);
    }

    #[test]
    fn a_tee_takes_the_strongest_of_its_three_arms() {
        let tee = Shape::tee(Dir::West, Dir::East, Dir::South).expect("a T");
        let ends = [Supply::Track(15), Supply::Track(12), Supply::Wire(4)];
        assert_eq!(track_power(&ends), 14);
        // A source on the branch seeds full strength; the other arms decay from it.
        let ends = [Supply::Track(15), Supply::Source(15), Supply::None];
        assert_eq!(track_power(&ends), 15);
        assert_eq!(track_power(&[Supply::None; 3]), 0);
        // The three-arm net copies one power to every arm (upstream `:1103-1106`).
        for arm in tee.arms() {
            assert_eq!(track_signal(13, tee, *arm), 13, "{}", arm.name());
        }
    }

    #[test]
    fn a_track_answers_only_along_its_arms() {
        let x = Shape::straight(Axis::X);
        assert_eq!(track_signal(11, x, Dir::East), 11);
        assert_eq!(track_signal(11, x, Dir::West), 11);
        assert_eq!(track_signal(11, x, Dir::North), 0);
        assert_eq!(track_signal(11, x, Dir::Up), 0);
        let z = Shape::straight(Axis::Z);
        assert_eq!(track_signal(7, z, Dir::South), 7);
        assert_eq!(track_signal(7, z, Dir::East), 0);
        let y = Shape::straight(Axis::Y);
        assert_eq!(track_signal(20, y, Dir::Down), 15);
        assert_eq!(track_signal(0, y, Dir::Up), 0);
    }

    #[test]
    fn a_relay_re_emits_15_only_from_its_output_face() {
        let on = RelayPhase {
            powered: true,
            state: false,
        };
        let off = RelayPhase::default();
        assert_eq!(
            relay_variant_signal(RelayKind::Plain, on, Dir::East, Dir::East),
            15
        );
        assert_eq!(
            relay_variant_signal(RelayKind::Plain, on, Dir::East, Dir::West),
            0
        );
        assert_eq!(
            relay_variant_signal(RelayKind::Plain, on, Dir::East, Dir::Up),
            0
        );
        assert_eq!(
            relay_variant_signal(RelayKind::Plain, off, Dir::East, Dir::East),
            0
        );
    }

    #[test]
    fn a_relay_is_powered_by_any_input_side() {
        assert_eq!(relay_input(&[]), 0);
        assert_eq!(relay_input(&[0, 0, 0, 0, 0]), 0);
        assert_eq!(relay_input(&[0, 7, 0, 3, 0]), 7);
        assert!(!relay_powered(&[0, 0, 0, 0, 0]));
        assert!(relay_powered(&[0, 0, 1, 0, 0]));
        assert!(relay_powered(&[15]));
    }

    #[test]
    fn a_signal_decays_to_zero_after_fifteen_track_steps() {
        // A redstone block seeds 15; each track step costs one, so track n
        // (1-based) carries 15 - (n - 1) and track 16 is dark.
        let mut supply = Supply::Source(15);
        for step in 1..=15 {
            let power = supply_power(supply);
            assert_eq!(power, 16 - step, "track {step}");
            supply = Supply::Track(power);
        }
        assert_eq!(supply_power(supply), 0, "the 16th step is dark");
    }

    #[test]
    fn floor_tracks_follow_the_horizontal_look() {
        // yaw 0 looks south (+z), 90 west (-x), 180 north, 270 east (+x).
        assert_eq!(placement_axis(Dir::Up, 0.0, 45.0), Axis::Z);
        assert_eq!(placement_axis(Dir::Up, 90.0, 45.0), Axis::X);
        assert_eq!(placement_axis(Dir::Up, 180.0, 45.0), Axis::Z);
        assert_eq!(placement_axis(Dir::Up, 270.0, 45.0), Axis::X);
        // Looking straight down gives no in-plane direction: the default z.
        assert_eq!(placement_axis(Dir::Up, 0.0, 90.0), Axis::Z);
        // The same rule applies to the underside.
        assert_eq!(placement_axis(Dir::Down, 90.0, -45.0), Axis::X);
    }

    #[test]
    fn wall_tracks_pick_an_axis_inside_the_wall_plane() {
        // Looking straight at a south wall: default horizontal x.
        assert_eq!(placement_axis(Dir::South, 0.0, 0.0), Axis::X);
        // Looking along the wall westwards: x.
        assert_eq!(placement_axis(Dir::South, 90.0, 0.0), Axis::X);
        // Looking down the wall: y.
        assert_eq!(placement_axis(Dir::South, 0.0, 80.0), Axis::Y);
        // An east/west wall defaults to z.
        assert_eq!(placement_axis(Dir::East, 0.0, 0.0), Axis::Z);
        // Facing the west wall (yaw 90) and looking up it: y.
        assert_eq!(placement_axis(Dir::West, 90.0, -80.0), Axis::Y);
        // A north wall: the player looks north (-z), so z is the normal.
        assert_eq!(placement_axis(Dir::North, 180.0, 0.0), Axis::X);
    }

    #[test]
    fn an_axis_click_extends_a_straight_track_and_a_side_click_erases_it() {
        let x = Shape::straight(Axis::X);
        assert_eq!(
            click_action(x, Dir::East, &[false, false], ClickMode::Draw),
            ClickAction::Extend(Dir::East)
        );
        assert_eq!(
            click_action(x, Dir::West, &[false, false], ClickMode::Draw),
            ClickAction::Extend(Dir::West)
        );
        assert_eq!(
            click_action(x, Dir::Up, &[false, false], ClickMode::Draw),
            ClickAction::Erase
        );
        let y = Shape::straight(Axis::Y);
        assert_eq!(
            click_action(y, Dir::Up, &[false, false], ClickMode::Draw),
            ClickAction::Extend(Dir::Up)
        );
        assert_eq!(
            click_action(y, Dir::North, &[false, false], ClickMode::Draw),
            ClickAction::Erase
        );
        let z = Shape::straight(Axis::Z);
        assert_eq!(
            click_action(z, Dir::North, &[false, false], ClickMode::Draw),
            ClickAction::Extend(Dir::North)
        );
        assert_eq!(
            click_action(z, Dir::Down, &[false, false], ClickMode::Draw),
            ClickAction::Erase
        );
    }

    #[test]
    fn straight_tracks_connect_only_on_the_same_axis_immediately_beside_each_other() {
        let here = [0, 64, 0];
        let x = Shape::straight(Axis::X);
        let y = Shape::straight(Axis::Y);
        let z = Shape::straight(Axis::Z);
        assert!(connected(x, here, x, [1, 64, 0]));
        assert!(connected(x, here, x, [-1, 64, 0]));
        assert!(!connected(x, here, z, [0, 64, 1]));
        assert!(!connected(x, here, x, [2, 64, 0]));
        assert!(!connected(x, here, x, [1, 65, 0]));
        assert!(!connected(x, here, x, [1, 64, 1]));
        assert!(connected(y, here, y, [0, 65, 0]));
        assert!(connected(z, here, z, [0, 64, -1]));
        // A track on the right side but across its own axis does not join.
        assert!(!connected(z, here, x, [0, 64, -1]));
    }

    #[test]
    fn corner_shapes_name_their_two_arms() {
        for (name, a, b) in CORNER_NAMES {
            let shape = Shape::corner(a, b).expect("a perpendicular pair is a corner");
            assert_eq!(shape, Shape::corner(b, a).expect("a corner is unordered"));
            let wanted = if a.index() < b.index() {
                [a, b]
            } else {
                [b, a]
            };
            assert_eq!(shape.arms(), wanted, "{name} keeps canonical arm order");
            assert!(shape.has_arm(a) && shape.has_arm(b));
            assert!(!shape.has_arm(a.opposite()));
            assert_eq!(shape.bend_name(), name);
            assert_eq!(Shape::from_bend(shape.axis(), name), Some(shape));
        }
        assert_eq!(Shape::corner(Dir::North, Dir::North), None);
        assert_eq!(Shape::corner(Dir::Up, Dir::Down), None);
        assert_eq!(Shape::corner(Dir::East, Dir::West), None);
        assert_eq!(Shape::straight(Axis::X).bend_name(), "none");
        assert_eq!(
            Shape::from_bend(Axis::Z, "none"),
            Some(Shape::straight(Axis::Z))
        );
        assert_eq!(Shape::from_bend(Axis::X, "north_south"), None);
        assert_eq!(Shape::from_bend(Axis::X, "sideways"), None);
    }

    #[test]
    fn a_tee_names_its_three_arms_in_canonical_order() {
        for (name, a, b, c) in TEE_NAMES {
            let shape = Shape::tee(a, b, c).expect("three distinct arms are a T");
            let mut wanted = [a, b, c];
            wanted.sort_by_key(|dir| dir.index());
            assert_eq!(shape.arms(), wanted, "{name} keeps canonical arm order");
            assert!(shape.has_arm(a) && shape.has_arm(b) && shape.has_arm(c));
            for missing in Dir::ALL {
                if !wanted.contains(&missing) {
                    assert!(!shape.has_arm(missing), "{name} has no {}", missing.name());
                }
            }
            assert_eq!(shape.bend_name(), name);
            assert_eq!(Shape::from_bend(shape.axis(), name), Some(shape));
            // A triple is not a corner: two names never alias.
            assert!(corner_from_name(name).is_none(), "{name}");
        }
        assert_eq!(Shape::tee(Dir::North, Dir::East, Dir::North), None);
        assert_eq!(Shape::tee(Dir::Up, Dir::Up, Dir::Down), None);
        assert!(Shape::from_bend(Axis::X, "up_north_east").is_some());
        assert_eq!(Shape::from_bend(Axis::X, "up_north_east_sideways"), None);
        assert_eq!(Shape::from_bend(Axis::X, "up_down"), None);
    }

    #[test]
    fn a_cross_names_its_four_arms_in_canonical_order() {
        for (name, a, b, c, d) in CROSS_NAMES {
            let shape = Shape::cross(a, b, c, d).expect("four distinct arms are a cross");
            let mut wanted = [a, b, c, d];
            wanted.sort_by_key(|dir| dir.index());
            assert_eq!(shape.arms(), wanted, "{name} keeps canonical arm order");
            assert_eq!(shape.arity(), 4);
            for arm in wanted {
                assert!(shape.has_arm(arm), "{name} has {}", arm.name());
            }
            assert_eq!(shape.bend_name(), name);
            assert_eq!(Shape::from_bend(shape.axis(), name), Some(shape));
            // A quadruple never aliases a corner or a T name.
            assert!(corner_from_name(name).is_none(), "{name}");
            assert!(tee_from_name(name).is_none(), "{name}");
        }
        assert_eq!(
            Shape::cross(Dir::North, Dir::East, Dir::North, Dir::Up),
            None
        );
        assert_eq!(Shape::from_bend(Axis::X, "up_north_east_sideways"), None);
        assert_eq!(
            Shape::from_bend(Axis::X, "north_south_west_east_down"),
            None
        );
    }

    #[test]
    fn a_cross_answers_only_on_its_four_arms() {
        let cross = Shape::cross(Dir::Down, Dir::North, Dir::East, Dir::Up).expect("a cross");
        for arm in cross.arms() {
            assert_eq!(track_signal(9, cross, *arm), 9, "{}", arm.name());
        }
        for missing in [Dir::South, Dir::West] {
            assert_eq!(track_signal(9, cross, missing), 0, "{}", missing.name());
        }
        assert_eq!(track_signal(20, cross, Dir::East), 15);
    }

    #[test]
    fn a_cross_connects_only_on_an_arm_a_neighbour_points_back_at() {
        let here = [0, 64, 0];
        let cross = Shape::cross(Dir::West, Dir::East, Dir::South, Dir::Up).expect("a cross");
        assert!(connected(cross, here, Shape::straight(Axis::X), [1, 64, 0]));
        assert!(connected(
            cross,
            here,
            Shape::straight(Axis::X),
            [-1, 64, 0]
        ));
        assert!(connected(cross, here, Shape::straight(Axis::Z), [0, 64, 1]));
        assert!(connected(cross, here, Shape::straight(Axis::Y), [0, 65, 0]));
        // The two remaining sides are not arms.
        assert!(!connected(
            cross,
            here,
            Shape::straight(Axis::Z),
            [0, 64, -1]
        ));
        assert!(!connected(
            cross,
            here,
            Shape::straight(Axis::Y),
            [0, 63, 0]
        ));
        // A cross and a T join on their shared arm.
        let tee = Shape::tee(Dir::East, Dir::North, Dir::Down).expect("a T");
        assert!(connected(cross, here, tee, [-1, 64, 0]));
    }

    #[test]
    fn a_side_click_with_three_connected_arms_widens_the_net_to_a_cross() {
        let tee = Shape::tee(Dir::West, Dir::East, Dir::South).expect("a T");
        assert_eq!(
            click_action(tee, Dir::Up, &[true, true, true], ClickMode::Draw),
            ClickAction::Widen(
                Shape::cross(Dir::West, Dir::East, Dir::South, Dir::Up).expect("a cross")
            )
        );
        // A fourth arm cannot grow a fifth one; an arm click still extends.
        let cross = Shape::cross(Dir::West, Dir::East, Dir::South, Dir::Up).expect("a cross");
        assert_eq!(
            click_action(
                cross,
                Dir::North,
                &[true, true, true, true],
                ClickMode::Draw
            ),
            ClickAction::Refuse
        );
        assert_eq!(
            click_action(
                cross,
                Dir::East,
                &[true, false, false, false],
                ClickMode::Draw
            ),
            ClickAction::Extend(Dir::East)
        );
        // A T with only two wired arms is not widened by a fourth face.
        assert_eq!(
            click_action(tee, Dir::Up, &[true, false, true], ClickMode::Draw),
            ClickAction::Refuse
        );
    }

    #[test]
    fn a_sneak_click_narrows_a_cross_back_to_a_tee() {
        let cross = Shape::cross(Dir::West, Dir::East, Dir::South, Dir::Up).expect("a cross");
        assert_eq!(
            click_action(cross, Dir::Up, &[true, true, true, true], ClickMode::Erase),
            ClickAction::Narrow(Shape::tee(Dir::West, Dir::East, Dir::South).expect("a T"))
        );
        // Dropping a different arm keeps the other three.
        assert_eq!(
            click_action(
                cross,
                Dir::West,
                &[true, true, true, true],
                ClickMode::Erase
            ),
            ClickAction::Narrow(Shape::tee(Dir::East, Dir::South, Dir::Up).expect("a T"))
        );
        // A side that is not an arm erases the cell.
        assert_eq!(
            click_action(
                cross,
                Dir::North,
                &[true, true, true, true],
                ClickMode::Erase
            ),
            ClickAction::Erase
        );
    }

    #[test]
    fn the_state_model_stays_bounded() {
        // 1 none + 12 corner pairs + 20 T triples + 15 quadruples = 48 bend
        // values; 3 axis (the template property) x 48 x 16 power = 2304
        // states, far below the pin's 2^20 limit (`mod_content.rs` MAX_STATES).
        assert_eq!(CORNER_NAMES.len(), 12);
        assert_eq!(TEE_NAMES.len(), 20);
        assert_eq!(CROSS_NAMES.len(), 15);
        let bend_values = 1 + CORNER_NAMES.len() + TEE_NAMES.len() + CROSS_NAMES.len();
        let states = 3 * bend_values * 16;
        assert_eq!(states, 2304);
        assert!(states < 1 << 20, "the pin's state limit is 2^20");
    }

    #[test]
    fn a_tee_answers_only_on_its_three_arms() {
        let tee = Shape::tee(Dir::Down, Dir::North, Dir::East).expect("a T");
        for arm in tee.arms() {
            assert_eq!(track_signal(9, tee, *arm), 9, "{}", arm.name());
        }
        for missing in [Dir::Up, Dir::South, Dir::West] {
            assert_eq!(track_signal(9, tee, missing), 0, "{}", missing.name());
        }
        assert_eq!(track_signal(20, tee, Dir::East), 15);
    }

    #[test]
    fn a_tee_connects_only_on_an_arm_a_neighbour_points_back_at() {
        let here = [0, 64, 0];
        let tee = Shape::tee(Dir::West, Dir::East, Dir::South).expect("a T");
        // All three arms join the matching straight track.
        assert!(connected(tee, here, Shape::straight(Axis::X), [1, 64, 0]));
        assert!(connected(tee, here, Shape::straight(Axis::X), [-1, 64, 0]));
        assert!(connected(tee, here, Shape::straight(Axis::Z), [0, 64, 1]));
        // The fourth side is not an arm; a corner that does not point back fails.
        assert!(!connected(tee, here, Shape::straight(Axis::Z), [0, 64, -1]));
        assert!(!connected(tee, here, Shape::straight(Axis::Y), [0, 65, 0]));
        let corner = Shape::corner(Dir::North, Dir::West).expect("corner");
        assert!(!connected(tee, here, corner, [-1, 64, 0]));
        // Two tees join arm to arm.
        let other = Shape::tee(Dir::East, Dir::North, Dir::Up).expect("a T");
        assert!(connected(tee, here, other, [-1, 64, 0]));
    }

    #[test]
    fn a_shape_keeps_the_axis_its_state_writes() {
        assert_eq!(Shape::straight(Axis::Y).axis(), Axis::Y);
        // A corner's first arm in canonical order names the state's axis.
        assert_eq!(
            Shape::corner(Dir::North, Dir::East).expect("corner").axis(),
            Axis::Z
        );
        assert_eq!(
            Shape::corner(Dir::Down, Dir::East).expect("corner").axis(),
            Axis::Y
        );
        assert_eq!(
            Shape::corner(Dir::West, Dir::South).expect("corner").axis(),
            Axis::Z
        );
    }

    #[test]
    fn a_corner_answers_only_on_its_two_arms() {
        let corner = Shape::corner(Dir::East, Dir::Down).expect("corner");
        assert_eq!(corner.arms(), [Dir::Down, Dir::East]);
        assert_eq!(track_signal(9, corner, Dir::Down), 9);
        assert_eq!(track_signal(9, corner, Dir::East), 9);
        assert_eq!(track_signal(9, corner, Dir::West), 0);
        assert_eq!(track_signal(9, corner, Dir::Up), 0);
        assert_eq!(track_signal(9, corner, Dir::North), 0);
    }

    #[test]
    fn a_corner_carries_the_signal_around_the_turn_with_one_step() {
        let corner = Shape::corner(Dir::West, Dir::North).expect("corner");
        assert_eq!(corner.arms(), [Dir::North, Dir::West]);
        // In on the west arm from a track at 15, out the north arm at 14.
        let power = track_power(&[Supply::None, Supply::Track(15)]);
        assert_eq!(power, 14);
        assert_eq!(track_signal(power, corner, Dir::North), 14);
        assert_eq!(track_signal(power, corner, Dir::West), 14);
        // The next straight track around the corner decays once more.
        assert_eq!(supply_power(Supply::Track(power)), 13);
        // A source on the north arm wins over the decayed track.
        assert_eq!(track_power(&[Supply::Source(15), Supply::Track(7)]), 15);
        // A track that is not on an arm supplies nothing.
        assert_eq!(supply_power(Supply::None), 0);
    }

    #[test]
    fn a_corner_connects_only_where_both_tracks_hold_the_arm() {
        let here = [0, 64, 0];
        let corner = Shape::corner(Dir::North, Dir::West).expect("corner");
        let x = Shape::straight(Axis::X);
        let z = Shape::straight(Axis::Z);
        // The corner's north arm joins a z track that reaches south.
        assert!(connected(corner, here, z, [0, 64, -1]));
        // ... but not an x track there, which has no south arm.
        assert!(!connected(corner, here, x, [0, 64, -1]));
        // Its west arm joins an x track to the west.
        assert!(connected(corner, here, x, [-1, 64, 0]));
        // Nothing on its back (south) or behind its arms (east).
        assert!(!connected(corner, here, z, [0, 64, 1]));
        assert!(!connected(corner, here, x, [1, 64, 0]));
        // A straight track does not reach a corner it has no arm for.
        assert!(!connected(x, here, corner, [0, 64, -1]));
        // Two corners join arm to arm.
        let south_east = Shape::corner(Dir::South, Dir::East).expect("corner");
        assert!(connected(corner, here, south_east, [0, 64, -1]));
    }

    #[test]
    fn a_side_click_bends_a_connected_straight_track() {
        let x = Shape::straight(Axis::X);
        // Wired from the west: a click on the north side keeps west and turns.
        assert_eq!(
            click_action(x, Dir::North, &[true, false], ClickMode::Draw),
            ClickAction::Bend(Shape::corner(Dir::West, Dir::North).expect("corner"))
        );
        // Wired from the east: the same side click keeps east.
        assert_eq!(
            click_action(x, Dir::North, &[false, true], ClickMode::Draw),
            ClickAction::Bend(Shape::corner(Dir::East, Dir::North).expect("corner"))
        );
        // A corner with its west arm wired turns its unwired north arm south.
        let corner = Shape::corner(Dir::West, Dir::North).expect("corner");
        assert_eq!(
            click_action(corner, Dir::South, &[false, true], ClickMode::Draw),
            ClickAction::Bend(Shape::corner(Dir::South, Dir::West).expect("corner"))
        );
    }

    #[test]
    fn a_side_click_with_two_connected_arms_widens_the_net_to_a_tee() {
        // Both arms of a straight track reach a neighbour: the side click adds
        // the third arm instead of being refused (upstream's net can hold it).
        let x = Shape::straight(Axis::X);
        assert_eq!(
            click_action(x, Dir::Up, &[true, true], ClickMode::Draw),
            ClickAction::Widen(Shape::tee(Dir::West, Dir::East, Dir::Up).expect("a T"))
        );
        // A corner with both arms wired widens the same way.
        let corner = Shape::corner(Dir::North, Dir::West).expect("corner");
        assert_eq!(
            click_action(corner, Dir::Down, &[true, true], ClickMode::Draw),
            ClickAction::Widen(Shape::tee(Dir::Down, Dir::North, Dir::West).expect("a T"))
        );
        // A fully wired T widens once more, into a cross; a cross has no
        // fifth arm; an arm click still extends.
        let tee = Shape::tee(Dir::West, Dir::East, Dir::South).expect("a T");
        assert_eq!(
            click_action(tee, Dir::North, &[true, true, true], ClickMode::Draw),
            ClickAction::Widen(
                Shape::cross(Dir::West, Dir::East, Dir::South, Dir::North).expect("a cross")
            )
        );
        assert_eq!(
            click_action(
                Shape::cross(Dir::West, Dir::East, Dir::South, Dir::North).expect("a cross"),
                Dir::Up,
                &[true, true, true, true],
                ClickMode::Draw
            ),
            ClickAction::Refuse
        );
        assert_eq!(
            click_action(tee, Dir::North, &[false, false, false], ClickMode::Draw),
            ClickAction::Erase
        );
        assert_eq!(
            click_action(tee, Dir::East, &[true, false, false], ClickMode::Draw),
            ClickAction::Extend(Dir::East)
        );
    }

    #[test]
    fn a_sneak_click_erases_a_wired_track_without_cutting_its_neighbours() {
        // A wired two-arm track is erased by the sneak click (slice 3 required
        // cutting its neighbours first).
        let x = Shape::straight(Axis::X);
        assert_eq!(
            click_action(x, Dir::East, &[true, true], ClickMode::Erase),
            ClickAction::Erase
        );
        assert_eq!(
            click_action(x, Dir::Up, &[true, false], ClickMode::Erase),
            ClickAction::Erase
        );
        // A T drops only the clicked arm and keeps the other two.
        let tee = Shape::tee(Dir::West, Dir::East, Dir::South).expect("a T");
        assert_eq!(
            click_action(tee, Dir::South, &[true, true, true], ClickMode::Erase),
            ClickAction::Narrow(Shape::straight(Axis::X))
        );
        let tee = Shape::tee(Dir::West, Dir::North, Dir::South).expect("a T");
        assert_eq!(
            click_action(tee, Dir::South, &[true, false, true], ClickMode::Erase),
            ClickAction::Narrow(Shape::corner(Dir::North, Dir::West).expect("corner"))
        );
        // A side click (not an arm) erases the whole cell.
        assert_eq!(
            click_action(tee, Dir::East, &[true, true, true], ClickMode::Erase),
            ClickAction::Erase
        );
    }

    #[test]
    fn a_bend_towards_the_opposite_arm_is_refused() {
        // The north arm is wired; the south side is its back, so a bend would
        // drop the corner and straighten the line across the block.
        let corner = Shape::corner(Dir::West, Dir::North).expect("corner");
        assert_eq!(
            click_action(corner, Dir::South, &[true, false], ClickMode::Draw),
            ClickAction::Refuse
        );
        // An unwired opposite side is a plain erase, not a bend.
        assert_eq!(
            click_action(corner, Dir::South, &[false, false], ClickMode::Draw),
            ClickAction::Erase
        );
        // Clicking an arm always extends, wired or not.
        assert_eq!(
            click_action(corner, Dir::West, &[false, false], ClickMode::Draw),
            ClickAction::Extend(Dir::West)
        );
    }

    #[test]
    fn a_relay_outputs_away_from_the_block_it_is_placed_on() {
        assert_eq!(relay_facing(Dir::North), Dir::South);
        assert_eq!(relay_facing(Dir::South), Dir::North);
        assert_eq!(relay_facing(Dir::Up), Dir::Down);
        assert_eq!(relay_facing(Dir::East), Dir::West);
    }

    #[test]
    fn relay_variants_round_trip_their_block_ids() {
        for kind in RelayKind::ALL {
            assert_eq!(RelayKind::from_block_id(kind.block_id()), Some(kind));
        }
        assert_eq!(RelayKind::from_block_id("redstonepen:bridge_relay"), None);
        assert!(!RelayKind::Plain.has_state());
        assert!(!RelayKind::Inverted.has_state());
        assert!(RelayKind::Pulse.has_state());
        assert!(RelayKind::Bistable.has_state());
    }

    #[test]
    fn the_plain_relay_outputs_its_input_and_only_from_the_output_face() {
        let on = RelayPhase {
            powered: true,
            state: false,
        };
        let off = RelayPhase::default();
        assert!(relay_output(RelayKind::Plain, on));
        assert!(!relay_output(RelayKind::Plain, off));
        assert_eq!(
            relay_variant_signal(RelayKind::Plain, on, Dir::East, Dir::East),
            15
        );
        assert_eq!(
            relay_variant_signal(RelayKind::Plain, on, Dir::East, Dir::West),
            0
        );
        assert_eq!(
            relay_variant_signal(RelayKind::Plain, off, Dir::East, Dir::East),
            0
        );
    }

    #[test]
    fn the_inverted_relay_outputs_the_negation_of_its_input() {
        // Truth table: an unpowered inverted relay is lit; a powered one dark.
        let off = RelayPhase::default();
        let on = RelayPhase {
            powered: true,
            state: false,
        };
        assert!(relay_output(RelayKind::Inverted, off));
        assert!(!relay_output(RelayKind::Inverted, on));
        assert_eq!(
            relay_variant_signal(RelayKind::Inverted, off, Dir::Up, Dir::Up),
            15
        );
        assert_eq!(
            relay_variant_signal(RelayKind::Inverted, off, Dir::Up, Dir::Down),
            0
        );
        assert_eq!(
            relay_variant_signal(RelayKind::Inverted, on, Dir::Up, Dir::Up),
            0
        );
    }

    #[test]
    fn a_delayed_turn_off_rechecks_the_input_it_finds() {
        // A plain relay, powered and on; its input falls, so a turn-off is
        // armed for two ticks later.
        let on = RelayPhase {
            powered: true,
            state: true,
        };
        assert!(relay_delayed_off(RelayKind::Plain, false, on));
        let armed = relay_edge(RelayKind::Plain, false, on).expect("the falling edge turns off");
        // The input comes back before the deadline: nothing is written.
        assert_eq!(
            delivered_phase(RelayKind::Plain, true, on, Some(armed)),
            None,
            "a restored input must not be turned off by the captured phase"
        );
        // Still unpowered at the deadline: the armed turn-off lands.
        assert_eq!(
            delivered_phase(RelayKind::Plain, false, on, Some(armed)),
            Some(armed)
        );
        // The inverted relay has the same rule for its rising edge.
        let off = RelayPhase {
            powered: false,
            state: false,
        };
        let armed_on = relay_edge(RelayKind::Inverted, true, off).expect("rising edge");
        assert_eq!(
            delivered_phase(RelayKind::Inverted, false, off, Some(armed_on)),
            None
        );
        assert_eq!(
            delivered_phase(RelayKind::Inverted, true, off, Some(armed_on)),
            Some(armed_on)
        );
    }

    #[test]
    fn the_bistable_relay_toggles_on_a_rising_input_edge_and_holds() {
        let idle = RelayPhase::default();
        let armed = relay_edge(RelayKind::Bistable, true, idle).expect("rising edge toggles");
        assert!(armed.powered && armed.state);
        let held = relay_edge(RelayKind::Bistable, false, armed).expect("falling clears POWERED");
        assert!(!held.powered && held.state);
        let toggled_off =
            relay_edge(RelayKind::Bistable, true, held).expect("second rising toggles");
        assert!(toggled_off.powered && !toggled_off.state);
        assert_eq!(relay_edge(RelayKind::Bistable, true, toggled_off), None);
        assert!(relay_output(RelayKind::Bistable, armed));
        assert!(!relay_output(RelayKind::Bistable, toggled_off));
    }

    #[test]
    fn the_pulse_relay_arms_a_two_tick_pulse_on_a_rising_edge() {
        assert_eq!(PULSE_TICKS, 2);
        let idle = RelayPhase::default();
        let armed = relay_edge(RelayKind::Pulse, true, idle).expect("rising edge arms");
        assert!(armed.powered && armed.state);
        assert!(relay_output(RelayKind::Pulse, armed));
        // A falling input does not cancel the latch; the scheduled tick does.
        let falling = relay_edge(RelayKind::Pulse, false, armed).expect("falling clears POWERED");
        assert!(!falling.powered && falling.state);
        // The pulse clears to STATE=0 after PULSE_TICKS.
        let cleared = RelayPhase {
            powered: true,
            state: false,
        };
        assert!(!relay_output(RelayKind::Pulse, cleared));
        assert_eq!(relay_edge(RelayKind::Pulse, true, cleared), None);
    }

    #[test]
    fn plain_and_inverted_relays_delay_only_turning_their_output_off() {
        assert_eq!(RELAY_OFF_DELAY_TICKS, 2);
        let on = RelayPhase {
            powered: true,
            state: false,
        };
        let off = RelayPhase::default();
        // Plain: a falling input turns the output off two ticks later.
        assert!(relay_delayed_off(RelayKind::Plain, false, on));
        assert!(!relay_delayed_off(RelayKind::Plain, true, off));
        // Inverted: a rising input turns its inverted output off two ticks later.
        assert!(relay_delayed_off(RelayKind::Inverted, true, off));
        assert!(!relay_delayed_off(RelayKind::Inverted, false, on));
        assert!(!relay_delayed_off(RelayKind::Bistable, true, off));
        assert!(!relay_delayed_off(RelayKind::Pulse, true, off));
    }

    #[test]
    fn a_variant_notifies_the_output_only_when_that_output_changes() {
        let idle = RelayPhase::default();
        let armed = RelayPhase {
            powered: true,
            state: false,
        };
        let latched = RelayPhase {
            powered: true,
            state: true,
        };
        assert!(relay_notifies(RelayKind::Plain, true, idle));
        assert!(relay_notifies(RelayKind::Inverted, false, armed));
        assert!(relay_notifies(RelayKind::Bistable, true, idle));
        assert!(!relay_notifies(RelayKind::Bistable, false, latched));
        assert!(relay_notifies(RelayKind::Pulse, true, idle));
        // A second rising edge while the pulse is still high does not re-notify.
        assert!(!relay_notifies(RelayKind::Pulse, true, latched));
        assert!(!relay_notifies(RelayKind::Pulse, false, latched));
    }

    /// The review finding: a drawn track costs redstone, as upstream charges it through
    /// `popRedstone`; without it a survival player draws tracks that break back into dust.
    #[test]
    fn a_drawn_segment_costs_one_redstone() {
        assert_eq!(draw_charge(true, 0), Some(0), "creative pays nothing");
        assert_eq!(draw_charge(false, 1), Some(1), "one dust pays for one");
        assert_eq!(draw_charge(false, 64), Some(1));
        assert_eq!(draw_charge(false, 0), None, "no dust, no draw");
        assert_eq!(DRAW_COST, 1);
    }

    fn rights() -> EditRights {
        EditRights {
            may_build: true,
            may_use_at: true,
            border: None,
            dedicated: false,
            op: false,
            spawn_protection: 0,
            spawn: Some([0, 64, 0]),
            in_overworld: true,
        }
    }

    /// The track's decay needs its neighbour's own power, and that is the direct answer for a
    /// block of this port: at this pin a solid-templated block's `getSignal` also carries the
    /// strongest signal conducted into it, which is how a 14 read back as 15 and the chain
    /// stopped decaying every second step.
    /// The track's decay needs its neighbour's own power. The table is the one measured in game,
    /// and the rule it pins is what makes a straight run decay to zero and a cut run drain.
    #[test]
    fn a_neighbours_own_power_ignores_the_power_it_conducts() {
        // This port's own blocks answer their power directly.
        assert_eq!(own_signal(14), 14);
        assert_eq!(own_signal(200), 15, "clamped like the hook");
        // Vanilla sources: their plain answer is their power.
        assert_eq!(
            foreign_signal(15, 0, true),
            15,
            "a redstone block or a lever"
        );
        assert_eq!(
            foreign_signal(15, 7, true),
            15,
            "a source that is also conducted into"
        );
        assert_eq!(foreign_signal(12, 0, true), 12, "a powered wire");
        assert_eq!(foreign_signal(0, 0, true), 0, "a dark wire");
        // Conductors: they answer what they receive, so they are not sources.
        assert_eq!(
            foreign_signal(11, 11, false),
            0,
            "a lit lamp beside a track"
        );
        assert_eq!(foreign_signal(15, 15, false), 0, "stone under a lever");
        assert_eq!(foreign_signal(0, 0, false), 0, "plain stone, air");
        // A source the table does not know (another mod's machine) is still a source when the two
        // answers differ, which is the normal case; the equal corner is recorded in `notes.md`.
        assert_eq!(foreign_signal(15, 7, false), 15, "an unknown mod emitter");
        assert_eq!(foreign_signal(9, 3, false), 9);
    }

    /// The vanilla source table: the blocks whose own signal is their power.
    #[test]
    fn the_vanilla_source_table_names_the_blocks_that_emit() {
        for block in [
            "minecraft:redstone_block",
            "minecraft:lever",
            "minecraft:redstone_torch",
            "minecraft:redstone_wall_torch",
            "minecraft:repeater",
            "minecraft:comparator",
            "minecraft:observer",
            "minecraft:daylight_detector",
            "minecraft:redstone_wire",
            "minecraft:oak_button",
            "minecraft:stone_pressure_plate",
            "minecraft:tripwire_hook",
        ] {
            assert!(vanilla_source(block), "{block}");
        }
        for block in [
            "minecraft:redstone_lamp",
            "minecraft:stone",
            "minecraft:air",
            "redstonepen:track",
            "redstonepen:relay",
        ] {
            assert!(!vanilla_source(block), "{block}");
        }
        assert!(
            vanilla_source("redstone_block"),
            "the namespace is optional"
        );
    }

    /// The second review finding: the pen's adjacent writes bypass the player-placement gate,
    /// so a click permitted at the clicked block could draw a track into a protected or
    /// out-of-border cell.
    #[test]
    fn a_track_may_only_be_written_where_the_player_may_build() {
        assert!(may_edit([1000, 100, 1000], &rights()), "outside everything");

        let mut spectator = rights();
        spectator.may_build = false;
        assert!(!may_edit([1000, 100, 1000], &spectator));
        let mut adventure = rights();
        adventure.may_use_at = false;
        assert!(!may_edit([1000, 100, 1000], &adventure));

        let mut bordered = rights();
        bordered.border = Some([-100.0, -100.0, 100.0, 100.0]);
        assert!(may_edit([0, 100, 0], &bordered));
        assert!(may_edit([100, 100, 100], &bordered), "on the edge");
        assert!(!may_edit([101, 100, 0], &bordered), "past x");
        assert!(!may_edit([0, 100, -101], &bordered), "past z");

        let mut server = rights();
        server.dedicated = true;
        server.spawn_protection = 16;
        assert!(!may_edit([4, 100, 4], &server), "inside the radius");
        assert!(may_edit([17, 100, 4], &server), "one block outside");
        assert!(may_edit([4, 100, 17], &server), "z outside");
        let mut op = server;
        op.op = true;
        assert!(may_edit([4, 100, 4], &op), "an operator is exempt");
        let mut nether = server;
        nether.in_overworld = false;
        assert!(may_edit([4, 100, 4], &nether), "another dimension");
        let mut integrated = server;
        integrated.dedicated = false;
        assert!(may_edit([4, 100, 4], &integrated), "an integrated server");

        assert_eq!(
            spawn_protection_from("spawn-protection=8\n"),
            8,
            "the server's own radius"
        );
        assert_eq!(
            spawn_protection_from("max-players=2\n"),
            VANILLA_SPAWN_PROTECTION
        );
    }

    // -----------------------------------------------------------------------
    // The bridge relay: a directional pass at input - 2
    // -----------------------------------------------------------------------

    #[test]
    fn a_bridge_cycles_its_sides_around_its_output() {
        assert_eq!(
            bridge_sides(Dir::East),
            [Dir::Up, Dir::South, Dir::Down, Dir::North]
        );
        assert_eq!(
            bridge_sides(Dir::Up),
            [Dir::North, Dir::West, Dir::South, Dir::East]
        );
        for output in Dir::ALL {
            let sides = bridge_sides(output);
            for (index, side) in sides.iter().enumerate() {
                assert_ne!(
                    side.axis(),
                    output.axis(),
                    "a pass side is never the output"
                );
                assert_eq!(sides[(index + 2) % 4], side.opposite());
            }
        }
    }

    #[test]
    fn a_bridge_input_is_the_rotation_side() {
        assert_eq!(bridge_input(Dir::East, 0), Dir::Up);
        assert_eq!(bridge_input(Dir::East, 1), Dir::South);
        assert_eq!(bridge_input(Dir::East, 2), Dir::Down);
        assert_eq!(bridge_input(Dir::East, 3), Dir::North);
        assert_eq!(bridge_input(Dir::East, 4), Dir::Up, "the rotation wraps");
    }

    #[test]
    fn a_bridge_pass_loses_two() {
        assert_eq!(bridge_power(15), 13);
        assert_eq!(bridge_power(14), 12);
        assert_eq!(bridge_power(2), 0);
        assert_eq!(bridge_power(1), 0);
        assert_eq!(bridge_power(0), 0);
        for input in 0..=15u8 {
            assert!(bridge_power(input) + 2 <= input.max(2));
        }
    }

    #[test]
    fn a_bridge_answers_its_pass_on_the_output_face() {
        let output = Dir::East;
        let input = bridge_input(output, 3);
        assert_eq!(bridge_signal(13, false, output, input, Dir::East), 13);
        assert_eq!(bridge_signal(13, false, output, input, input.opposite()), 0);
        assert_eq!(bridge_signal(13, false, output, input, Dir::West), 0);
        assert_eq!(bridge_signal(13, false, output, input, Dir::Down), 0);
        assert_eq!(bridge_signal(0, false, output, input, Dir::East), 0);
    }

    #[test]
    fn a_bridge_front_answers_fifteen_on_its_input_side() {
        // The relay half: `POWERED ? 15 : 0` on `getOutputFacing`, the rotation
        // side this port calls the input (`CircuitComponents.java:377-381`,
        // `:686-688`).
        let output = Dir::East;
        let input = bridge_input(output, 3);
        assert_eq!(input, Dir::North);
        assert_eq!(bridge_signal(0, true, output, input, input), 15);
        assert_eq!(bridge_signal(0, false, output, input, input), 0);
        // The pass face keeps its stored pass, powered or not: the two halves
        // are independent answers on two faces.
        assert_eq!(bridge_signal(13, true, output, input, output), 13);
        assert_eq!(bridge_signal(13, false, output, input, output), 13);
        // Every other face stays dark.
        assert_eq!(bridge_signal(13, true, output, input, Dir::Down), 0);
        assert_eq!(bridge_signal(13, true, output, input, Dir::West), 0);
    }

    #[test]
    fn a_bridge_is_powered_from_every_side_but_its_signal_faces() {
        // `RelayBlock.isPowered`, inherited by the bridge: every side except
        // the front (this port's input) and the side opposite the mount (this
        // port's output) can power it (`CircuitComponents.java:458-465`).
        let output = Dir::East;
        let input = Dir::North;
        let sides = bridge_powered_sides(output, input);
        assert_eq!(sides, [Dir::Down, Dir::Up, Dir::South, Dir::East]);
        assert!(!sides.contains(&input), "the front side is not read");
        assert!(
            !sides.contains(&output.opposite()),
            "the side opposite the mount is not read"
        );
        assert!(sides.contains(&output), "the mount side powers it");
    }

    #[test]
    fn a_bridge_front_turns_off_two_ticks_late() {
        // Upstream's `BridgeRelayBlock.update` sets POWERED on immediately and
        // `scheduleTick(pos, this, 2)` for the fall; the tick rechecks then.
        assert!(
            bridge_delayed_off(false, true),
            "a falling input is delayed"
        );
        assert!(
            !bridge_delayed_off(true, true),
            "an input that returned inside the window cancels it"
        );
        assert!(!bridge_delayed_off(false, false), "nothing to turn off");
        assert_eq!(RELAY_OFF_DELAY_TICKS, 2);
    }

    #[test]
    fn a_bridge_rotation_follows_the_look() {
        // East output: the cycle is up, south, down, north.
        assert_eq!(bridge_rotation(Dir::East, 180.0, 0.0), 3, "looking north");
        assert_eq!(bridge_rotation(Dir::East, 0.0, 0.0), 1, "looking south");
        assert_eq!(bridge_rotation(Dir::East, 0.0, -90.0), 0, "looking up");
        assert_eq!(bridge_rotation(Dir::East, 0.0, 90.0), 2, "looking down");
        // Looking along the output axis has no in-plane preference.
        assert_eq!(bridge_rotation(Dir::East, -90.0, 0.0), 0);
    }

    #[test]
    fn a_bridge_passes_only_into_wire_or_a_connected_track() {
        assert_eq!(bridge_answer(BridgeTarget::Wire), BridgeAnswer::Pass);
        assert_eq!(
            bridge_answer(BridgeTarget::Track { holds_arm: true }),
            BridgeAnswer::Pass,
            "a track holding the arm that points back carries the pass"
        );
        assert_eq!(
            bridge_answer(BridgeTarget::Track { holds_arm: false }),
            BridgeAnswer::Dark,
            "a track that does not point back is not connected"
        );
        assert_eq!(bridge_answer(BridgeTarget::Open), BridgeAnswer::Dark);
        assert_eq!(
            bridge_answer(BridgeTarget::Bridge { aligned: true }),
            BridgeAnswer::Through,
            "an aligned bridge is read through to the input behind it"
        );
        assert_eq!(
            bridge_answer(BridgeTarget::Bridge { aligned: false }),
            BridgeAnswer::Dark
        );
    }

    #[test]
    fn a_bridge_reads_through_an_aligned_bridge_only() {
        // Upstream aligns on the same facing and the same rotation parity
        // (`CircuitComponents.java:651-656`).
        assert!(bridge_aligned(Dir::East, 3, Dir::East, 1));
        assert!(bridge_aligned(Dir::East, 3, Dir::East, 3));
        assert!(
            !bridge_aligned(Dir::East, 3, Dir::East, 0),
            "rotation parity differs"
        );
        assert!(
            !bridge_aligned(Dir::East, 3, Dir::Up, 3),
            "the output faces differ"
        );
    }

    #[test]
    fn a_track_needs_one_supporting_face() {
        assert!(
            !supported([Some(false); 6]),
            "a track in open air has no supporting face"
        );
        let mut one = [Some(false); 6];
        one[Dir::Down.index()] = Some(true);
        assert!(supported(one), "one supporting face keeps the track");
        one[Dir::Down.index()] = Some(false);
        one[Dir::North.index()] = Some(true);
        assert!(supported(one), "the support may be on any face");
    }

    #[test]
    fn an_unreadable_face_keeps_the_track() {
        assert!(
            supported([None; 6]),
            "an unloaded face is not a removal verdict"
        );
        let mut air = [Some(false); 6];
        air[Dir::Up.index()] = None;
        assert!(supported(air), "one unreadable face keeps the track");
    }

    /// The pen's durability: upstream stores redstone in the pen's damage
    /// (`max_damage` is the capacity, `damage` what it spent), so one drawn
    /// segment wears it by one and the segment reaching the maximum breaks it.
    /// A pen with no maximum never wears: the dust path pays for it.
    #[test]
    fn a_drawn_segment_wears_the_pen_and_the_last_segment_breaks_it() {
        assert_eq!(pen_wear(0, 0), PenWear::None, "no maximum, no wear");
        assert_eq!(pen_wear(0, 256), PenWear::Worn(1), "a fresh pen wears one");
        assert_eq!(pen_wear(254, 256), PenWear::Worn(255));
        // The last point is spendable. Upstream's `hasEnoughRedstone` tests
        // `damage < max - amount` and would refuse this click forever, while
        // `popRedstone` itself empties the hand at `dmg >= max`: the port
        // adopts the corrected behaviour (notes: upstream defects fixed).
        assert_eq!(
            pen_wear(255, 256),
            PenWear::Broken,
            "the last segment breaks it"
        );
        assert_eq!(
            pen_wear(300, 256),
            PenWear::Broken,
            "past the maximum still breaks"
        );
        assert_eq!(pen_wear(u32::MAX, u32::MAX), PenWear::Broken, "saturates");
    }

    /// The return side of the pen economy, upstream's `pushRedstone` on a
    /// removal (`RedstoneTrack.modifySegments` returns the material delta, the
    /// pen hands a negative one back). The port charges one per click that adds
    /// material, so a shape is worth what its cheapest build cost: a
    /// straight/corner one click, a T two (draw + widen), a cross three.
    /// Erasing returns the cell's value and narrowing returns the arm it drops;
    /// no gesture can mint material.
    #[test]
    fn erasing_a_track_hands_its_material_back() {
        let straight = Shape::straight(Axis::X);
        let corner = Shape::corner(Dir::North, Dir::West).expect("a corner");
        let tee = Shape::tee(Dir::North, Dir::West, Dir::East).expect("a T");
        let cross = Shape::cross(Dir::North, Dir::South, Dir::West, Dir::East).expect("a cross");
        assert_eq!(material_value(straight), 1);
        assert_eq!(material_value(corner), 1);
        assert_eq!(material_value(tee), 2);
        assert_eq!(material_value(cross), 3);
        // Erasing returns the whole cell.
        assert_eq!(returned_material(straight, ClickAction::Erase), 1);
        assert_eq!(returned_material(corner, ClickAction::Erase), 1);
        assert_eq!(returned_material(tee, ClickAction::Erase), 2);
        assert_eq!(returned_material(cross, ClickAction::Erase), 3);
        // Narrowing returns the one arm it drops.
        assert_eq!(returned_material(cross, ClickAction::Narrow(tee)), 1);
        assert_eq!(returned_material(tee, ClickAction::Narrow(corner)), 1);
        // A rewire, a growth or a refusal adds nothing back.
        assert_eq!(returned_material(straight, ClickAction::Bend(corner)), 0);
        assert_eq!(returned_material(straight, ClickAction::Widen(tee)), 0);
        assert_eq!(
            returned_material(straight, ClickAction::Extend(Dir::East)),
            0
        );
        assert_eq!(returned_material(straight, ClickAction::Refuse), 0);
        // Building a T (draw + widen) costs exactly what erasing it returns,
        // and a cross likewise: the economy breaks even, never profits.
        assert_eq!(DRAW_COST * material_value(tee), 2);
        assert_eq!(DRAW_COST * material_value(cross), 3);
    }

    /// Upstream's `pushRedstone`: the returned redstone repairs the pen's
    /// damage first (the damage *is* the stored redstone), and only the
    /// remainder beyond a full repair becomes dust. A pen without a maximum
    /// gets the dust directly.
    #[test]
    fn a_return_repairs_the_pen_before_becoming_dust() {
        assert_eq!(pen_return(0, 256, 0), MaterialReturn::None);
        assert_eq!(pen_return(3, 256, 1), MaterialReturn::Repair(2));
        assert_eq!(pen_return(5, 256, 5), MaterialReturn::Repair(0));
        assert_eq!(pen_return(0, 256, 1), MaterialReturn::RepairAndDust(1));
        assert_eq!(pen_return(1, 256, 3), MaterialReturn::RepairAndDust(2));
        assert_eq!(pen_return(0, 0, 2), MaterialReturn::Dust(2));
    }

    /// Upstream's `attack`: a left click with the pen removes a track (the
    /// erase gesture, with its material return) or a vanilla wire (one dust),
    /// and refuses every other dig; without a pen the dig is the game's own.
    #[test]
    fn a_pen_left_click_removes_a_track_or_a_wire_and_refuses_anything_else() {
        let pen = "redstonepen:pen";
        let click = |clicked, face| pen_attack(Some(pen), clicked, face);
        let straight = Shape::straight(Axis::X);
        // Without a pen in the acting hand nothing is removed.
        let dig = ClickedBlock::Other;
        assert_eq!(pen_attack(None, dig, None), PenAttack::Allow);
        assert_eq!(
            pen_attack(Some("minecraft:stick"), dig, None),
            PenAttack::Allow
        );
        // A pen refuses a dig it cannot use, on any block but track and wire.
        assert_eq!(click(dig, Some(Dir::Up)), PenAttack::Refuse);
        // A straight track is removed whole on any face and hands back its click.
        let erase = PenAttack::Track {
            action: ClickAction::Erase,
            refund: 1,
        };
        assert_eq!(click(ClickedBlock::Track(straight), Some(Dir::Up)), erase);
        assert_eq!(click(ClickedBlock::Track(straight), Some(Dir::East)), erase);
        assert_eq!(click(ClickedBlock::Track(straight), None), erase);
        // A T clicked on an arm narrows to the corner of its other two arms:
        // the dropped arm's material comes back.
        let tee = Shape::tee(Dir::West, Dir::East, Dir::South).expect("three arms make a T");
        let corner = Shape::corner(Dir::East, Dir::South).expect("arms perpendicular");
        assert_eq!(
            click(ClickedBlock::Track(tee), Some(Dir::West)),
            PenAttack::Track {
                action: ClickAction::Narrow(corner),
                refund: 1
            }
        );
        // A wire is removed with one dust.
        assert_eq!(click(ClickedBlock::Wire, Some(Dir::Up)), PenAttack::Wire);
    }

    /// What a comparator reads from this port's blocks (`has_analog_output` +
    /// `analog_output`, the pin's API 64): a track answers its stored net power
    /// on every face, as vanilla's redstone wire answers its power whatever
    /// side the comparator touches; a relay or bridge keeps its directional
    /// signal rule.
    #[test]
    fn a_track_answers_its_power_to_a_comparator_on_any_face() {
        assert_eq!(analog_output(AnalogSource::Track { power: 15 }), 15);
        assert_eq!(analog_output(AnalogSource::Track { power: 7 }), 7);
        assert_eq!(analog_output(AnalogSource::Track { power: 0 }), 0);
    }

    /// The hook's contract is 0..=15; a negative directional answer (the
    /// bridge's pass is floored at 0 upstream, but the rule is the contract)
    /// reads dark, and an over-strength one saturates.
    #[test]
    fn a_directional_analog_answer_is_clamped_to_the_hook_contract() {
        assert_eq!(analog_output(AnalogSource::Directional { signal: 13 }), 13);
        assert_eq!(analog_output(AnalogSource::Directional { signal: 0 }), 0);
        assert_eq!(analog_output(AnalogSource::Directional { signal: -2 }), 0);
        assert_eq!(analog_output(AnalogSource::Directional { signal: 16 }), 15);
    }

    /// The two ends a track arm can be named from. A level query
    /// (`SignalGetter.getSignal(pos, direction)`) names the arm from the
    /// reader, while the `block_signal` hook's `face` and this port's own
    /// travel model name it from the answering block. Confusing the two was
    /// the delivered 0.2.10 package's comparator defect: the track asked the
    /// level for its comparator with the source-to-reader direction, so a
    /// comparator pointing at the track answered 0 and one pointing away
    /// answered its output.
    #[test]
    fn a_level_query_names_the_arm_from_the_reader() {
        for arm in [
            Dir::Down,
            Dir::Up,
            Dir::North,
            Dir::South,
            Dir::West,
            Dir::East,
        ] {
            assert_eq!(
                read_direction(arm, ReadSide::TowardSource),
                arm,
                "the level query names the arm itself: {arm:?}"
            );
            assert_eq!(
                read_direction(arm, ReadSide::TowardReader),
                arm.opposite(),
                "the hook and the model name the same arm from its other end: {arm:?}"
            );
            assert_eq!(
                read_direction(arm, ReadSide::TowardSource),
                read_direction(arm, ReadSide::TowardReader).opposite(),
                "the two ends are one arm: {arm:?}"
            );
        }
    }

    /// The quill is the pen without a maximum (upstream registers both as
    /// `RedstonePenItem`, `ModContent.java:127-132`): every gesture is shared,
    /// and only the payment differs - the quill has no durability, so it pays
    /// from the inventory's redstone dust and returns dust on removal.
    #[test]
    fn a_quill_is_a_pen_family_item_with_the_dust_economy() {
        assert!(is_pen_family("redstonepen:pen"), "the pen");
        assert!(is_pen_family("redstonepen:quill"), "the quill");
        assert!(!is_pen_family("minecraft:stick"), "a plain stick is not");
        // The same attack table as the pen: a left click removes, never allows.
        let straight = Shape::straight(Axis::X);
        let erase = PenAttack::Track {
            action: ClickAction::Erase,
            refund: 1,
        };
        assert_eq!(
            pen_attack(Some("redstonepen:quill"), ClickedBlock::Track(straight), Some(Dir::Up)),
            erase
        );
        assert_eq!(
            pen_attack(Some("redstonepen:quill"), ClickedBlock::Wire, None),
            PenAttack::Wire
        );
        assert_eq!(
            pen_attack(Some("redstonepen:quill"), ClickedBlock::Other, None),
            PenAttack::Refuse
        );
        // No maximum: it never wears, a return is all dust, and one draw needs dust.
        assert_eq!(pen_wear(0, 0), PenWear::None, "no maximum, no wear");
        assert_eq!(pen_return(0, 0, 1), MaterialReturn::Dust(1));
        assert_eq!(draw_charge(false, 2), Some(DRAW_COST), "dust pays the draw");
        assert_eq!(draw_charge(false, 0), None, "no dust, no draw");
    }
}
