//! L1b (David, 12-15: "l1:b with a plan for positioning on the map during a fight";
//! then "d160:b d161:a d162:a d163:a, with other behaviors in the future d164:a",
//! and "d165:a"): a room is a small grid, seven cells by four, named as a
//! chessboard's (A1 to G4; A is the west wall, 1 the north).
//!
//! - **Where a name stands.** It arrives on the cell of the door it came by. A
//!   `step` moves it one cell, free, once to each blow of the creature it fights
//!   (D161 a); `attack` closes with what it strikes.
//! - **Reach** (D164 a, step 3). A creature's blow lands on a name within its reach,
//!   counted in cells, diagonals too: close 1, long 2, ranged anywhere. A blow with
//!   no one in reach is spent, and the creature closes a cell instead (D163 a: what
//!   hunts closes in; a ranged kind backs off to two cells or more).
//! - **A sweeping blow** takes a row or a column, shown a blow ahead with its cells:
//!   the answer is to step out of them.
//! - **Cover** (step 4): one cell of a room halves a blow from afar on whoever
//!   stands in it. (`retreat` left by a door's cell only, D162 a, until D190:
//!   it leaves from any cell now, by a door chosen at random.)
//!
//! A cell is kept on the body and on the creature, `{room, at}`, and is only good
//! for the room it names: nothing is written until a fight gives a reason to.

use super::{find_citizen, plain_str, BODY, CREATURE};
use crate::world::World;
use foxing_log::Actor;
use foxing_registry::{Args, CommandError, CommandSpec, Outcome, ParamType};
use foxing_store::{EntityId, Field, StoreEvent};
use serde_json::{json, Value};

/// D168 a (David, 12-15: "maybe we should make the grid bigger, that's the intent
/// eventually anyway"; then "a"): seven by four, from D165's five by three, where a
/// reach of two from the middle of a room took in every cell of it.
pub const COLS: u8 = 7;
pub const ROWS: u8 = 4;
/// A column (0 is A, the west wall) and a row (0 is 1, the north wall).
pub type Cell = (u8, u8);

/// How far a blow reaches, in cells.
pub const CLOSE: u8 = 1;
pub const LONG: u8 = 2;
pub const RANGED: u8 = 99;
/// A ranged kind keeps this many cells off, where the room lets it.
pub const KEEPS_OFF: u8 = 2;
/// A sweeping blow against an ordinary one, and how often a kind that sweeps does.
pub const SWEEP_TIMES: f64 = 1.3;
pub const SWEEP_ONE_IN: u32 = 4;
/// What cover leaves of a blow from afar.
pub const COVER_TIMES: f64 = 0.5;
/// A step not answered by a blow in this long is no longer counted.
pub const STEP_LAPSE_MS: i64 = 15_000;

const LONG_KINDS: &[&str] = &[
    "anemone", "lamprey", "drowned", "hourhand", "gardener", "starfish", "revenant",
];
const RANGED_KINDS: &[&str] = &[
    "censor",
    "redactor",
    "longsight",
    "engrosser",
    "cataloguer",
    "assayer",
    "warden",
];
const SWEEPERS: &[&str] = &[
    "revenant",
    "keeper",
    "tallier",
    "starfish",
    "bailiff",
    "custodian",
    "sweater",
    "tipstaff",
    "hourhand",
];

/// L1e (David, 12-17: "L1e to L1k: all of them"; D163 a's "other behaviors"): four
/// ways a creature moves, each one a thing a name can read before it costs.
/// A holder does not come to a name: it owns the cells its reach takes in.
const HOLDERS: &[&str] = &["gardener"];
/// A flanker steps round a name as it strikes, to the side that leaves the fewest
/// cells clear of it: a wall at the name's back.
const FLANKERS: &[&str] = &["footpad"];
/// A charger's sweep is a charge: it ends at the far end of the line it took.
const CHARGERS: &[&str] = &["hourhand"];
/// A caller brings a second of its kind on its third blow, unless the name's last
/// move was a strike that landed on it.
const CALLERS: &[&str] = &["shelf mouse"];

pub fn holds(kind: &str) -> bool {
    HOLDERS.contains(&kind)
}
pub fn flanks(kind: &str) -> bool {
    FLANKERS.contains(&kind)
}
pub fn charges(kind: &str) -> bool {
    CHARGERS.contains(&kind)
}
pub fn calls(kind: &str) -> bool {
    CALLERS.contains(&kind)
}

/// How a kind moves, said as a fight with it begins, where it moves in a way of
/// its own.
pub fn moves_said(kind: &str) -> Option<&'static str> {
    if holds(kind) {
        Some("it holds its ground: it will not come to you, and it strikes whatever stands within its two cells. Step out of them and its blows find no one; step back in and the next is yours to take")
    } else if flanks(kind) {
        Some("it steps round you as it strikes, to put a wall at your back: fight it from the middle of the room, where a step away is always open")
    } else if charges(kind) {
        Some("its sweep is a charge: it runs the line it showed and stops at the far end; step out of that line and it misses, and your next strike cannot miss and lands half again")
    } else if calls(kind) {
        Some("on its third blow it calls a second of its kind, unless your last move was a strike that landed on it: the second is on you when the first falls")
    } else {
        None
    }
}

/// How many cells beside `me` are clear of a close blow from `it`.
fn clear_beside(me: Cell, it: Cell) -> usize {
    neighbors(me)
        .into_iter()
        .filter(|c| *c != it && dist(*c, it) > CLOSE)
        .count()
}

#[cfg(test)]
thread_local! {
    /// The suite's fights were written before a room had cells, and stand a name
    /// and a creature wherever they fell: a test that is about the grid turns it on.
    pub static ON_IN_TESTS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether the grid's rules hold.
pub fn on() -> bool {
    #[cfg(test)]
    {
        ON_IN_TESTS.with(|c| c.get())
    }
    #[cfg(not(test))]
    {
        true
    }
}

pub fn name(c: Cell) -> String {
    format!("{}{}", (b'A' + c.0) as char, c.1 + 1)
}

pub fn parse(s: &str) -> Option<Cell> {
    let s = s.trim().to_uppercase();
    let mut ch = s.chars();
    let (col, row) = (ch.next()?, ch.next()?);
    if ch.next().is_some() || !col.is_ascii_uppercase() || !row.is_ascii_digit() {
        return None;
    }
    let c = (col as u8 - b'A', (row as u8 - b'0').checked_sub(1)?);
    (c.0 < COLS && c.1 < ROWS).then_some(c)
}

/// Cells apart, a diagonal counted as one.
pub fn dist(a: Cell, b: Cell) -> u8 {
    a.0.abs_diff(b.0).max(a.1.abs_diff(b.1))
}

/// One cell from `from` toward `to`.
pub fn toward(from: Cell, to: Cell) -> Cell {
    let one = |a: u8, b: u8| match a.cmp(&b) {
        std::cmp::Ordering::Less => a + 1,
        std::cmp::Ordering::Greater => a - 1,
        std::cmp::Ordering::Equal => a,
    };
    (one(from.0, to.0), one(from.1, to.1))
}

fn neighbors(c: Cell) -> Vec<Cell> {
    let mut out = Vec::new();
    for dx in -1i8..=1 {
        for dy in -1i8..=1 {
            let (x, y) = (c.0 as i8 + dx, c.1 as i8 + dy);
            if (dx, dy) != (0, 0) && x >= 0 && y >= 0 && (x as u8) < COLS && (y as u8) < ROWS {
                out.push((x as u8, y as u8));
            }
        }
    }
    out
}

/// The cell of each door of `room`, by the exit's own word.
pub fn doors(world: &World, room: EntityId) -> Vec<(String, Cell)> {
    let fixed = |d: &str| match d {
        "north" => Some((3, 0)),
        "south" => Some((3, 3)),
        "west" => Some((0, 1)),
        "east" => Some((6, 2)),
        "up" => Some((1, 0)),
        "down" => Some((5, 3)),
        _ => None,
    };
    let exits: Vec<(String, EntityId)> = super::rooms::exits_of(world, room).into_iter().collect();
    let mut out: Vec<(String, Cell)> = exits
        .iter()
        .filter_map(|(d, _)| fixed(d).map(|c| (d.clone(), c)))
        .collect();
    // A door by any other word takes a corner, then what is left of the walls.
    let spare: [Cell; 8] = [
        (0, 0),
        (6, 0),
        (0, 3),
        (6, 3),
        (1, 3),
        (5, 0),
        (2, 0),
        (4, 3),
    ];
    for (d, _) in exits.iter().filter(|(d, _)| fixed(d).is_none()) {
        if let Some(c) = spare.iter().find(|c| !out.iter().any(|(_, o)| o == *c)) {
            out.push((d.clone(), *c));
        }
    }
    out
}

/// Where a name stands and where its room's cover is.
pub fn cover_of(world: &World, citizen: EntityId) -> Option<(Cell, Cell)> {
    let room = world.store.entity(citizen)?.parent?;
    Some((of_citizen(world, citizen), cover(room)))
}

/// The one cell of `room` that is cover.
pub fn cover(room: EntityId) -> Cell {
    [(2, 1), (3, 2), (4, 1)][(room.0 % 3) as usize]
}

fn kept(world: &World, id: EntityId, component: &str, room: EntityId) -> Option<Cell> {
    world
        .store
        .entity(id)
        .and_then(|e| e.components.get(component))
        .and_then(|c| c.fields.get("cell"))
        .and_then(|f| match f {
            Field::Plain(v) if v["room"] == room.0 => v["at"].as_str().and_then(parse),
            _ => None,
        })
}

fn put(
    world: &mut World,
    id: EntityId,
    component: &str,
    room: EntityId,
    c: Cell,
) -> Result<(), String> {
    if kept(world, id, component, room) == Some(c) {
        return Ok(());
    }
    world
        .record(
            Actor::Driver,
            StoreEvent::FieldSet {
                id,
                component: component.into(),
                field: "cell".into(),
                value: json!({"room": room.0, "at": name(c), "cover": name(cover(room))}),
            },
        )
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// A test stands a name or a creature where it likes.
#[cfg(test)]
pub fn stand(world: &mut World, id: EntityId, creature: bool, room: EntityId, c: Cell) {
    put(world, id, if creature { CREATURE } else { BODY }, room, c).unwrap();
}

/// Where a name stands in the room it is in: where it was put, else the cell of
/// the door it came by (the room it left last), else the south wall's middle.
pub fn of_citizen(world: &World, citizen: EntityId) -> Cell {
    let Some(room) = world.store.entity(citizen).and_then(|e| e.parent) else {
        return (3, 3);
    };
    if let Some(c) = kept(world, citizen, BODY, room) {
        return c;
    }
    let exits: Vec<(String, EntityId)> = super::rooms::exits_of(world, room).into_iter().collect();
    let came = exits
        .iter()
        .filter_map(|(d, to)| super::atlas::left_at(world, citizen, *to).map(|t| (t, d.clone())))
        .max_by_key(|(t, _)| *t)
        .map(|(_, d)| d);
    let ds = doors(world, room);
    came.and_then(|d| ds.iter().find(|(n, _)| *n == d).map(|(_, c)| *c))
        .or_else(|| ds.first().map(|(_, c)| *c))
        .unwrap_or((3, 3))
}

/// Where a creature stands: where it was put, else a cell of its own that is no door.
pub fn of_creature(world: &World, creature: EntityId) -> Cell {
    let Some(room) = world.store.entity(creature).and_then(|e| e.parent) else {
        return (3, 1);
    };
    if let Some(c) = kept(world, creature, CREATURE, room) {
        return c;
    }
    home(creature)
}

/// (Watch 129, two seats: "I arrived at the A2 door cell with the usher already
/// beside me": it stood where its last fight with someone else had left it.) A
/// fight that begins stands the creature on its own ground again, two cells or more
/// from the name where the room lets it, unless another name is fighting it now: so
/// what hunts must close before it strikes, and a name walked up to has room.
pub fn begin(world: &mut World, citizen: EntityId, creature: EntityId) -> Result<(), String> {
    let Some(room) = world.store.entity(citizen).and_then(|e| e.parent) else {
        return Ok(());
    };
    if fought_by_another(world, citizen, creature) {
        return Ok(());
    }
    let to = opening(world, citizen, creature);
    put(world, creature, CREATURE, room, to)
}

/// Whether a name other than this one is fighting the creature now.
fn fought_by_another(world: &World, citizen: EntityId, creature: EntityId) -> bool {
    let room = world.store.entity(creature).and_then(|e| e.parent);
    world.store.of_kind("citizen").any(|e| {
        e.id != citizen
            && e.parent == room
            && super::combat::engaged_with(world, e.id) == Some(creature)
    })
}

/// Where a creature stands as a fight with this name begins: the cell off the walls
/// nearest its own that is out of its reach of the name, and two cells off or more.
/// (Watch 130: a drowned, which reaches two cells, was stood two cells off and
/// "its first move was a blow, not a step".)
pub fn opening(world: &World, citizen: EntityId, creature: EntityId) -> Cell {
    let me = of_citizen(world, citizen);
    let own = home(creature);
    let r = reach(plain_str(world, creature, CREATURE, "name").unwrap_or(""));
    let want = if r >= RANGED { 2 } else { (r + 1).max(2) };
    // (Watch 137, a redactor: "the cover cell C2 was where the redactor itself
    // stood, so I couldn't use it".) A creature does not begin on the cover.
    let cov = world
        .store
        .entity(citizen)
        .and_then(|e| e.parent)
        .map(cover);
    let free = || {
        (1..COLS - 1)
            .flat_map(|x| (1..ROWS - 1).map(move |y| (x, y)))
            .filter(move |c| Some(*c) != cov)
    };
    free()
        .filter(|c| dist(*c, me) >= want)
        .min_by_key(|c| dist(*c, own))
        .or_else(|| {
            free()
                .filter(|c| dist(*c, me) >= 2)
                .min_by_key(|c| dist(*c, own))
        })
        .unwrap_or(own)
}

/// (Watch 130, a third Watch of it: "walked in by the door alone: arrived A2 with
/// the usher ALREADY at B2 beside me": it stood where its last fight had left it
/// until the next one began.) A fight that ends with the creature standing sends it
/// back to its own cell, unless another name is still fighting it.
pub fn rest(world: &mut World, citizen: EntityId, creature: EntityId) {
    let Some(room) = world.store.entity(creature).and_then(|e| e.parent) else {
        return;
    };
    if kept(world, creature, CREATURE, room).is_none()
        || fought_by_another(world, citizen, creature)
    {
        return;
    }
    let own = home(creature);
    let own = if own == cover(room) {
        neighbors(own)
            .into_iter()
            .find(|c| is_inner(*c))
            .unwrap_or(own)
    } else {
        own
    };
    let _ = put(world, creature, CREATURE, room, own);
}

/// Where a creature is said to stand to a name: where it is, in a fight; out of one,
/// where it would stand as a fight with this name began.
pub fn seen_at(world: &World, citizen: EntityId, creature: EntityId) -> Cell {
    if super::combat::engaged_with(world, citizen) == Some(creature)
        || fought_by_another(world, citizen, creature)
    {
        apart(world, citizen, creature)
    } else {
        opening(world, citizen, creature)
    }
}

/// A creature's own cell, off the walls.
pub fn home(creature: EntityId) -> Cell {
    // (Watches 124 to 128, seven seats: "the entry cell is the wall, so no step from
    // here clears it"; a name that walks up to a creature standing on a wall stands on
    // the wall too, and has nowhere to step.) A creature's own cell is off the walls:
    // a name that closes with it from a door has a row of cells at its back.
    let free: Vec<Cell> = (1..COLS - 1)
        .flat_map(|x| (1..ROWS - 1).map(move |y| (x, y)))
        .collect();
    free.get((creature.0 as usize).wrapping_mul(7) % free.len().max(1))
        .copied()
        .unwrap_or((3, 1))
}

/// Where a creature stands for a fight with this name: its own cell, or, where that
/// is the very cell the name stands on (Watch 129: "You stand at B2 … The usher is at
/// B2, beside you"), the cell beside it that is furthest from the walls.
pub fn apart(world: &World, citizen: EntityId, creature: EntityId) -> Cell {
    let (me, it) = (of_citizen(world, citizen), of_creature(world, creature));
    if me != it {
        return it;
    }
    neighbors(me)
        .into_iter()
        .max_by_key(|c| {
            let inner = c.0 >= 1 && c.0 < COLS - 1 && c.1 >= 1 && c.1 < ROWS - 1;
            (
                inner as u8,
                c.0.min(COLS - 1 - c.0) + c.1.min(ROWS - 1 - c.1),
            )
        })
        .unwrap_or(it)
}

/// How far a kind's blow reaches.
pub fn reach(kind: &str) -> u8 {
    if RANGED_KINDS.contains(&kind) {
        RANGED
    } else if LONG_KINDS.contains(&kind) {
        LONG
    } else {
        CLOSE
    }
}

pub fn reach_said(kind: &str) -> &'static str {
    match reach(kind) {
        RANGED => "strikes from anywhere in the room",
        LONG => "reaches two cells",
        _ => "reaches the cells beside it",
    }
}

pub fn sweeps(kind: &str) -> bool {
    SWEEPERS.contains(&kind)
}

/// The cells a sweeping blow aimed at `at` takes: its row, or its column.
pub fn swept(at: Cell, row: bool) -> Vec<String> {
    if row {
        (0..COLS).map(|x| name((x, at.1))).collect()
    } else {
        (0..ROWS).map(|y| name((at.0, y))).collect()
    }
}

/// What a creature's blow at a name comes to on the grid.
pub enum Blow {
    /// No one in reach: what to say of it. The creature has moved.
    Air(String),
    /// It lands, at this share of itself (cover), with this to add to its line.
    Lands(f64, Option<String>),
}

/// A creature's blow at a name, before it is struck: both are stood on the grid
/// for the page to draw, the creature moves as its kind does, and the blow lands
/// or does not. `swept` is the cells of a sweeping blow, where this is one.
pub fn before_blow(
    world: &mut World,
    creature: EntityId,
    citizen: EntityId,
    swept: Option<&[String]>,
) -> Result<Blow, String> {
    let Some(room) = world.store.entity(citizen).and_then(|e| e.parent) else {
        return Ok(Blow::Lands(1.0, None));
    };
    let (me, it) = (of_citizen(world, citizen), apart(world, citizen, creature));
    put(world, citizen, BODY, room, me)?;
    put(world, creature, CREATURE, room, it)?;
    let kind = plain_str(world, creature, CREATURE, "name")
        .unwrap_or("creature")
        .to_string();
    if let Some(cells) = swept {
        // L1e: a charger runs the line it showed, and ends at the far end of it.
        let charged = if charges(&kind) {
            let far = [cells.first(), cells.last()]
                .into_iter()
                .flatten()
                .filter_map(|c| parse(c))
                .max_by_key(|c| dist(*c, it));
            match far {
                Some(mut to) => {
                    if to == me {
                        to = toward(to, it);
                    }
                    if to != me && to != it {
                        put(world, creature, CREATURE, room, to)?;
                        format!("; it has charged the line and stands at {} now", name(to))
                    } else {
                        String::new()
                    }
                }
                None => String::new(),
            }
        } else {
            String::new()
        };
        return Ok(if cells.iter().any(|c| *c == name(me)) {
            Blow::Lands(
                SWEEP_TIMES,
                Some(format!(
                    "it swept {} to {}, and you stood in it at {}{charged}",
                    cells[0],
                    cells[cells.len() - 1],
                    name(me)
                )),
            )
        } else {
            Blow::Air(format!(
                "sweeps {} to {}, and you are not there (you stand at {}){charged}",
                cells[0],
                cells[cells.len() - 1],
                name(me)
            ))
        });
    }
    let r = reach(&kind);
    if r >= RANGED {
        // D163 a: a ranged kind hangs back. (Watch 126, a censor: it backed off
        // after every blow and struck all the same, and under D167 a a name strikes
        // only what is beside it: "six attacks struck nothing… a fight I could not
        // strike".) Backing off IS its move: it gives ground and does not strike,
        // and with a wall at its back it turns and strikes like anything else.
        // D172 a (David, 12-16): a kind that strikes from afar cannot strike a name
        // in cover, and comes nearer to try; beside the cover it strikes, and the
        // cover still takes half. (An engrosser, five Watches: "cannot be beaten at
        // 42 to 45 HP… attack always walks you out of cover".)
        if me == cover(room) {
            if dist(me, it) > 1 {
                let mut to = it;
                for _ in 0..2 {
                    if dist(to, me) > 1 {
                        to = toward(to, me);
                    }
                }
                put(world, creature, CREATURE, room, to)?;
                return Ok(Blow::Air(format!(
                    "cannot strike into the cover at {} from afar, and comes to {}{}",
                    name(me),
                    name(to),
                    if dist(to, me) <= 1 {
                        ": it is beside you now, where it can strike (the cover still takes half) and where you can strike it"
                    } else {
                        ""
                    }
                )));
            }
            return Ok(Blow::Lands(
                COVER_TIMES,
                Some(format!("the cover at {} took half of that", name(me))),
            ));
        }
        if dist(me, it) < KEEPS_OFF {
            if let Some(to) = neighbors(it)
                .into_iter()
                .filter(|c| dist(*c, me) > dist(it, me))
                .max_by_key(|c| dist(*c, me))
            {
                put(world, creature, CREATURE, room, to)?;
                return Ok(Blow::Air(format!(
                    "gives ground to {} and does not strike (it strikes from afar, and wants you at {KEEPS_OFF} cells or more; you stand at {}): `step closer` follows it, and with a wall at its back it must stand",
                    name(to),
                    name(me)
                )));
            }
        }
        return Ok(if me == cover(room) {
            Blow::Lands(
                COVER_TIMES,
                Some(format!("the cover at {} took half of that", name(me))),
            )
        } else {
            Blow::Lands(1.0, None)
        });
    }
    if dist(me, it) > r && holds(&kind) {
        // L1e: a holder does not come to a name.
        return Ok(Blow::Air(format!(
            "holds its ground at {} and does not come to you ({}; you stand at {}): out of its cells nothing of its reaches you, and nothing of yours reaches it",
            name(it),
            reach_said(&kind),
            name(me)
        )));
    }
    if dist(me, it) > r {
        // D163 a: what cannot reach closes in, a cell to a blow.
        let to = toward(it, me);
        let to = if to == me { it } else { to };
        put(world, creature, CREATURE, room, to)?;
        return Ok(Blow::Air(format!(
            "cannot reach you ({}; you stand at {}, it at {}) and closes to {}",
            reach_said(&kind),
            name(me),
            name(it),
            name(to)
        )));
    }
    // L1e: a flanker steps round a name as it strikes, to the cell beside the name
    // (one step from its own) that leaves the name the fewest cells clear of it.
    if flanks(&kind) && r == CLOSE {
        let now_clear = clear_beside(me, it);
        let cov = cover(room);
        if let Some(to) = neighbors(it)
            .into_iter()
            .filter(|c| *c != me && *c != cov && dist(*c, me) <= CLOSE)
            .min_by_key(|c| (clear_beside(me, *c), dist(*c, it)))
            .filter(|c| clear_beside(me, *c) < now_clear)
        {
            put(world, creature, CREATURE, room, to)?;
            let left = clear_beside(me, to);
            return Ok(Blow::Lands(
                1.0,
                Some(format!(
                    "it stepped round you to {} as it struck: {}",
                    name(to),
                    match left {
                        0 => "the wall is at your back now, and no step from here clears it"
                            .to_string(),
                        1 => "one cell beside you is clear of it now".to_string(),
                        n => format!("{n} cells beside you are clear of it now"),
                    }
                )),
            ));
        }
    }
    Ok(Blow::Lands(1.0, None))
}

/// L1i (David, 12-17: "L1e to L1k: all of them"): how far a name's own strike
/// reaches: the cells beside it, or two with a spear in the hand.
pub fn my_reach(world: &World, citizen: EntityId) -> u8 {
    if super::craft::carries(world, citizen, "spear").is_some() {
        LONG
    } else {
        CLOSE
    }
}

/// L1i: whether a creature stands square before a name: beside it, and not on a
/// diagonal. A buckler is held to the front.
pub fn square_on(world: &World, citizen: EntityId, creature: EntityId) -> bool {
    let (me, it) = (of_citizen(world, citizen), of_creature(world, creature));
    dist(me, it) == CLOSE && (me.0 == it.0 || me.1 == it.1)
}

/// L1i: whether a cell is by a door: a door's cell or one beside it. What light a
/// dark room has comes in by its doors; the rest is the back of the room.
pub fn by_a_door(world: &World, room: EntityId, c: Cell) -> bool {
    doors(world, room).iter().any(|(_, d)| dist(*d, c) <= 1)
}

/// L1k (David, 12-17): a creature with a name on each side of it is struck surer
/// by both. Who stands on the far side of what this name fights, beside it and
/// fighting it too: that name, where there is one.
pub fn flanked_with(world: &World, citizen: EntityId, creature: EntityId) -> Option<String> {
    let room = world.store.entity(creature).and_then(|e| e.parent)?;
    let (me, it) = (of_citizen(world, citizen), of_creature(world, creature));
    if dist(me, it) > CLOSE {
        return None;
    }
    let side = |c: Cell| (c.0 as i8 - it.0 as i8, c.1 as i8 - it.1 as i8);
    let a = side(me);
    world
        .store
        .children(room)
        .filter(|e| e.kind == "citizen" && e.id != citizen)
        .filter(|e| super::combat::engaged_with(world, e.id) == Some(creature))
        .find(|e| {
            let c = of_citizen(world, e.id);
            let b = side(c);
            dist(c, it) <= CLOSE && (a.0 * b.0 < 0 || a.1 * b.1 < 0)
        })
        .and_then(|e| e.owner.clone())
}

/// `attack` closes with what it strikes: the name is stood beside it, out of a row
/// or column its sweep is aimed at where a cell beside it is. What to say of the
/// move, where there was one.
pub fn close_with(
    world: &mut World,
    citizen: EntityId,
    creature: EntityId,
) -> Result<Option<String>, String> {
    let Some(room) = world.store.entity(citizen).and_then(|e| e.parent) else {
        return Ok(None);
    };
    let aimed: Vec<String> = fight_of(world, citizen)
        .filter(|v| v["creature"] == creature.0 && v["next"] == "sweep")
        .and_then(|v| v["cells"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|c| c.as_str().map(str::to_string))
        .collect();
    let (me, it) = (of_citizen(world, citizen), apart(world, citizen, creature));
    put(world, creature, CREATURE, room, it)?;
    let inner = |c: &Cell| c.0 >= 1 && c.0 < COLS - 1 && c.1 >= 1 && c.1 < ROWS - 1;
    // (Watch 130, two seats that joined another name's fight from a door: "a wall is
    // at your back and no step from here clears it", none of it their doing.) A name
    // that begins a fight from a wall's cell beside the creature is stood off the
    // wall, on the cell beside both that is nearest.
    let off_wall = (!inner(&me) && dist(me, it) <= 1 && me != it)
        .then(|| {
            neighbors(it)
                .into_iter()
                .filter(|c| inner(c) && dist(*c, me) <= 1 && !aimed.contains(&name(*c)))
                .min_by_key(|c| (c.0 as i8 - me.0 as i8).abs() + (c.1 as i8 - me.1 as i8).abs())
        })
        .flatten();
    // L1i: a spear strikes from two cells, and a name with one stops there; a
    // buckler on the arm wants what it fights square on, not on a diagonal.
    let mine = my_reach(world, citizen);
    let shield = super::craft::carries(world, citizen, "buckler").is_some()
        || super::craft::carries(world, citizen, "targe").is_some();
    let skew = |c: &Cell| (shield && c.0 != it.0 && c.1 != it.1) as u8;
    let to = if mine >= LONG && dist(me, it) <= LONG && me != it {
        me
    } else if mine >= LONG {
        (0..COLS)
            .flat_map(|x| (0..ROWS).map(move |y| (x, y)))
            .filter(|c| dist(*c, it) == LONG && !aimed.contains(&name(*c)))
            .min_by_key(|c| (dist(*c, me), !is_inner(*c) as u8))
            .unwrap_or(me)
    } else if let Some(c) = off_wall {
        c
    } else if dist(me, it) <= 1 && me != it {
        me
    } else {
        let beside = neighbors(it);
        beside
            .iter()
            .filter(|c| !aimed.contains(&name(**c)))
            // (Watch 131: `attack` from the A2 door "walked me to B1", a wall.)
            .min_by_key(|c| (dist(**c, me), !is_inner(**c) as u8, skew(c)))
            .or_else(|| beside.iter().min_by_key(|c| dist(**c, me)))
            .copied()
            .unwrap_or(me)
    };
    put(world, citizen, BODY, room, to)?;
    Ok((to != me).then(|| {
        format!(
            "You close with it, from {} to {}{}{}.",
            name(me),
            name(to),
            if me == cover(room) {
                ", out of the cover"
            } else {
                ""
            },
            if aimed.contains(&name(to)) {
                ", into the cells its sweep is aimed at"
            } else {
                ""
            }
        )
    }))
}

/// How many cells a name stands from a creature.
pub fn off(world: &World, citizen: EntityId, creature: EntityId) -> u8 {
    dist(of_citizen(world, citizen), of_creature(world, creature))
}

/// Whether the room has a cell clear of a creature's reach from where it stands.
fn clear_of(it: Cell, r: u8) -> bool {
    (0..COLS).any(|x| (0..ROWS).any(|y| dist((x, y), it) > r))
}

/// The cell beside a name that is out of a creature's reach, where there is one:
/// what one step can do about its next blow.
pub fn dodge(world: &World, citizen: EntityId, creature: EntityId) -> Option<Cell> {
    let kind = plain_str(world, creature, CREATURE, "name").unwrap_or("");
    let r = reach(kind);
    if r >= RANGED {
        return None;
    }
    let (me, it) = (of_citizen(world, citizen), of_creature(world, creature));
    neighbors(me)
        .into_iter()
        .filter(|c| *c != it && dist(*c, it) > r)
        // (Watch 131: "the card sent me `step away` to E1, a wall cell", and the next
        // showing had no answer.) Off the walls where a cell is.
        .max_by_key(|c| (dist(*c, it), is_inner(*c) as u8))
}

fn is_inner(c: Cell) -> bool {
    c.0 >= 1 && c.0 < COLS - 1 && c.1 >= 1 && c.1 < ROWS - 1
}

/// The cell beside a name that is out of these swept cells and is not the
/// creature's own (Watch 129, a phone: "Step out of C1–C4", and "You cannot step to
/// B2: the keeper stands there": a 13 taken).
pub fn sweep_exit(
    world: &World,
    citizen: EntityId,
    creature: EntityId,
    cells: &[String],
) -> Option<Cell> {
    if cells.is_empty() {
        return None;
    }
    let (me, it) = (of_citizen(world, citizen), of_creature(world, creature));
    neighbors(me)
        .into_iter()
        .filter(|c| *c != it && !cells.contains(&name(*c)))
        .min_by_key(|c| dist(*c, it))
}

/// Where a sweep is aimed at the cell a name stands on: the cells it takes, and a
/// cell beside the name that is out of them (the nearest to what it fights).
pub fn out_of_sweep(
    world: &World,
    citizen: EntityId,
    creature: EntityId,
) -> Option<(Vec<String>, Cell)> {
    let cells: Vec<String> = fight_of(world, citizen)
        .filter(|v| v["creature"] == creature.0 && v["next"] == "sweep")
        .and_then(|v| v["cells"].as_array().cloned())?
        .iter()
        .filter_map(|c| c.as_str().map(str::to_string))
        .collect();
    let (me, it) = (of_citizen(world, citizen), of_creature(world, creature));
    if !cells.contains(&name(me)) {
        return None;
    }
    let to = neighbors(me)
        .into_iter()
        .filter(|c| *c != it && !cells.contains(&name(*c)))
        .min_by_key(|c| dist(*c, it))?;
    Some((cells, to))
}

/// D166 a (David, 12-15): what answers a blow a kind has shown, said with the
/// showing, as the name stands. (Watches 122 to 124, eight seats: "`step away` and
/// it finds no one", with a wall behind; "three cells off does", where one step
/// could not get there: "say whether a one-move answer exists, and if none does,
/// say so".)
pub fn answer_said(world: &World, citizen: EntityId, creature: EntityId) -> String {
    let kind = plain_str(world, creature, CREATURE, "name").unwrap_or("");
    let room = world.store.entity(citizen).and_then(|e| e.parent);
    match (reach(kind), dodge(world, citizen, creature)) {
        (RANGED, _) => format!(
            // (Watch 176: "standing in C2, memory safe", and the engrosser came
            // beside and entered a memory in the minutes: cover halves a blow, and
            // a trick is no blow.)
            ". It strikes from anywhere and no step clears it, but for the cover{}: it cannot strike into the cover from afar and comes beside you at once, where the cover takes half of each blow and you can strike it{}",
            room.map(|r| format!(" at {}", name(cover(r)))).unwrap_or_default(),
            if super::stacks::trick_of(world, creature).is_some() {
                " (its trick is no blow: the cover does not stop or halve that)"
            } else {
                ""
            }
        ),
        (LONG, Some(c)) => format!(". It reaches two cells, and {} is clear of it: `step away` and it finds no one", name(c)),
        (LONG, None) => ". It reaches two cells, and no one step from where you stand clears it: strike, or leave".to_string(),
        (_, Some(c)) => format!(". It reaches only the cells beside it: `step away` (to {}) and it finds no one", name(c)),
        (_, None) => ". A wall is at your back and no step from here clears it: strike, or leave".to_string(),
    }
}

/// Whether a name stands on a door's cell, and the nearest door's word and cell.
pub fn door_here(world: &World, citizen: EntityId) -> (bool, Option<(String, Cell)>) {
    let Some(room) = world.store.entity(citizen).and_then(|e| e.parent) else {
        return (true, None);
    };
    let me = of_citizen(world, citizen);
    let ds = doors(world, room);
    if ds.is_empty() {
        return (true, None);
    }
    // (Watch 131, a phone: Retreat four times, "You cannot step to G3: the
    // engrosser stands there", and no other way offered.) A door whose cell the
    // creature stands on is left from the cell beside it; another door is walked to
    // where one is nearer.
    let it = super::combat::engaged_with(world, citizen).map(|c| of_creature(world, c));
    let open: Vec<&(String, Cell)> = ds.iter().filter(|(_, c)| Some(*c) != it).collect();
    let blocked_beside = ds.iter().any(|(_, c)| Some(*c) == it && dist(*c, me) <= 1);
    let nearest = open
        .iter()
        .min_by_key(|(_, c)| dist(*c, me))
        .map(|d| (*d).clone());
    (
        ds.iter().any(|(_, c)| *c == me) || blocked_beside || nearest.is_none(),
        nearest,
    )
}

fn fight_of(world: &World, citizen: EntityId) -> Option<Value> {
    world
        .store
        .entity(citizen)
        .and_then(|e| e.components.get(BODY))
        .and_then(|c| c.fields.get("fight"))
        .and_then(|f| match f {
            Field::Plain(v) => Some(v.clone()),
            _ => None,
        })
}

/// The cell a name steps to on its way to a cell further off: straight toward it,
/// or round the creature it fights where that stands in the way. (Watch 135, a
/// phone, and 131: Retreat, "You cannot step to B3: the revenant stands there",
/// and no way out but to strike.)
pub fn next_toward(world: &World, citizen: EntityId, target: Cell) -> Cell {
    let me = of_citizen(world, citizen);
    let straight = toward(me, target);
    let it = super::combat::engaged_with(world, citizen).map(|c| of_creature(world, c));
    if Some(straight) != it {
        return straight;
    }
    neighbors(me)
        .into_iter()
        .filter(|c| Some(*c) != it && dist(*c, target) <= dist(me, target))
        .min_by_key(|c| dist(*c, target))
        .unwrap_or(straight)
}

/// One step for `citizen` to `to` (a cell beside it), by the rule of D161 a: free,
/// and one to each blow of the creature it fights. What to say of it.
pub fn step_to(
    world: &mut World,
    actor: &str,
    citizen: EntityId,
    to: Cell,
) -> Result<String, String> {
    let room = world
        .store
        .entity(citizen)
        .and_then(|e| e.parent)
        .ok_or("no room")?;
    let me = of_citizen(world, citizen);
    let to = if dist(me, to) > 1 {
        next_toward(world, citizen, to)
    } else {
        to
    };
    if to == me {
        return Err(format!("You stand at {} already.", name(me)));
    }
    let engaged = super::combat::engaged_with(world, citizen);
    // (Watch 121, twice: "You stand at E2 … The hourhand is at E2, beside you".)
    if let Some(c) = engaged.filter(|c| of_creature(world, *c) == to) {
        let kind = plain_str(world, c, CREATURE, "name")
            .unwrap_or("creature")
            .to_string();
        return Err(format!(
            "You cannot step to {}: the {kind} stands there. You stand at {}.",
            name(to),
            name(me)
        ));
    }
    if let Some(creature) = engaged {
        let fight = fight_of(world, citizen).filter(|v| v["creature"] == creature.0);
        // (Watch 121, the slow reader at 7: "its clock holds for you this once …
        // `retreat` now", and the retreat's step refused for want of the blow the
        // hold was holding. At the edge, where its next blow could be the last, a
        // step is not counted.)
        let edge = super::combat::next_blow(world, citizen, creature)
            .is_some_and(|b| super::combat::hp(world, citizen) <= b.1);
        // (And it lapses: a creature that is holding its blows, or strikes only in
        // answer, never frees the step, and a name two cells off that may neither
        // step nor strike is stuck. Seen live on R514's first check.)
        let lately = fight.as_ref().is_some_and(|v| {
            v["stepped_at"]
                .as_i64()
                .is_some_and(|t| world.now().0 - t < STEP_LAPSE_MS)
        });
        if fight.as_ref().is_some_and(|v| v["stepped"] == json!(true))
            && lately
            && !edge
            && !super::combat::unhurried(world, actor)
        {
            return Err(format!(
                "You have stepped since its last blow, and a step is one to each of its blows: you stand at {}. Its next blow frees the next step, or a quarter of a minute without one.",
                name(me)
            ));
        }
        let mut v =
            fight.unwrap_or_else(|| json!({"creature": creature.0, "taken": 0.0, "rounds": 0}));
        v["stepped"] = json!(true);
        v["stepped_at"] = json!(world.now().0);
        v["off"] = json!(dist(to, of_creature(world, creature)));
        world
            .record(
                Actor::Driver,
                StoreEvent::FieldSet {
                    id: citizen,
                    component: BODY.into(),
                    field: "fight".into(),
                    value: v,
                },
            )
            .map_err(|e| e.to_string())?;
    }
    put(world, citizen, BODY, room, to)?;
    // (Watches 124 and 125, three seats: a sweep stepped out of, and the reply began
    // "STILL IN ITS REACH".) Where its next blow is a sweep, the step is said by the
    // sweep: out of its cells, or still in them.
    let swept: Option<Vec<String>> = engaged.and_then(|c| {
        fight_of(world, citizen)
            .filter(|v| v["creature"] == c.0 && v["next"] == "sweep")
            .and_then(|v| v["cells"].as_array().cloned())
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(str::to_string))
                    .collect()
            })
    });
    // D166 a: a step that leaves a name in reach says so first.
    let still = if let Some(cells) = swept.filter(|c| !c.is_empty()) {
        if cells.contains(&name(to)) {
            format!(
                " STILL IN ITS SWEEP ({} to {}): step out of that line of cells.",
                cells[0],
                cells[cells.len() - 1]
            )
        } else {
            format!(
                " Out of its sweep ({} to {}): that blow takes nothing.",
                cells[0],
                cells[cells.len() - 1]
            )
        }
    } else {
        engaged
        .map(|c| {
            let kind = plain_str(world, c, CREATURE, "name").unwrap_or("creature").to_string();
            let (r, d) = (reach(&kind), dist(to, of_creature(world, c)));
            if r >= RANGED {
                if to == cover(room) {
                    format!(" In the cover: the {kind} cannot strike you here from afar, and must come beside you, where the cover takes half of each blow and you can strike it.")
                } else {
                    format!(" STILL IN ITS REACH: the {kind} strikes from anywhere, and only the cover at {} answers it: it cannot strike into the cover from afar, and beside you there the cover takes half of each blow.", name(cover(room)))
                }
            } else if d <= r {
                format!(
                    " STILL IN ITS REACH: the {kind} reaches {} and you are {d} off; {}",
                    if r == LONG { "two cells" } else { "the cells beside it" },
                    if clear_of(of_creature(world, c), r) {
                        format!("{} cells off is clear of it.", r + 1)
                    } else {
                        "where it stands no cell of this room is clear of it: strike, or leave.".to_string()
                    }
                )
            } else {
                " Out of its reach: its next blow finds no one, and it closes a cell.".to_string()
            }
        })
        .unwrap_or_default()
    };
    // (In a fight the step's own line is the whole of it: `step` alone says the rest.)
    Ok(if engaged.is_some() {
        format!("You step from {} to {}.{still}", name(me), name(to))
    } else {
        format!(
            "You step from {} to {}. {}",
            name(me),
            name(to),
            stands(world, citizen)
        )
    })
}

/// Where everything stands, in a line: the name, what it fights, the doors, the cover.
pub fn stands(world: &World, citizen: EntityId) -> String {
    let Some(room) = world.store.entity(citizen).and_then(|e| e.parent) else {
        return String::new();
    };
    let me = of_citizen(world, citizen);
    let foe = super::combat::engaged_with(world, citizen).map(|c| {
        let kind = plain_str(world, c, CREATURE, "name")
            .unwrap_or("creature")
            .to_string();
        let it = of_creature(world, c);
        let aimed = fight_of(world, citizen)
            .filter(|v| v["creature"] == c.0)
            .and_then(|v| v["cells"].as_array().cloned())
            .filter(|a| !a.is_empty())
            .map(|a| {
                format!(
                    ", and its sweep is aimed at {} to {}",
                    a[0].as_str().unwrap_or(""),
                    a[a.len() - 1].as_str().unwrap_or("")
                )
            })
            .unwrap_or_default();
        format!(
            " The {kind} is at {}, {}: it {}{aimed}.",
            name(it),
            match dist(me, it) {
                0 | 1 => "beside you".to_string(),
                n if n <= reach(&kind) && reach(&kind) < RANGED =>
                    format!("{n} cells off and in its reach"),
                n => format!("{n} cells off"),
            },
            reach_said(&kind)
        )
    });
    // (Watch 129: "`step` alone named no usher before the fight, so I could not tell
    // where it stood".) Out of a fight, what is here and where.
    let foe = foe.or_else(|| {
        let here: Vec<String> = super::combat::creatures_in(world, room)
            .iter()
            .take(4)
            .map(|c| {
                // (Watch 130, the gate: "`step` said D3, 2 cells off: it reaches two
                // cells, so 2 off was already in reach, and the line did not say so".)
                let at = seen_at(world, citizen, c.0);
                let r = reach(plain_str(world, c.0, CREATURE, "name").unwrap_or(""));
                format!(
                    "{} at {}{}",
                    c.1,
                    name(at),
                    if r < RANGED && dist(me, at) <= r {
                        " (you are in its reach)"
                    } else {
                        ""
                    }
                )
            })
            .collect();
        // (Watches 132 to 138: "hollow at E2, hollow at E2".) Two of a kind that
        // would begin on one cell are said once, with their number.
        let mut said: Vec<(String, usize)> = Vec::new();
        for h in here {
            match said.iter_mut().find(|(s, _)| *s == h) {
                Some(e) => e.1 += 1,
                None => said.push((h, 1)),
            }
        }
        let here: Vec<String> = said
            .into_iter()
            .map(|(s, n)| if n > 1 { format!("{n} × {s}") } else { s })
            .collect();
        (!here.is_empty()).then(|| format!(" Here: {}.", here.join(", ")))
    });
    let ds = doors(world, room)
        .iter()
        .map(|(d, c)| format!("{d} {}", name(*c)))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "You stand at {} (the room is A to G from the west wall, 1 to 4 from the north).{} Doors: {ds}; `retreat` leaves by one chosen at random, from any cell. Cover at {}: it is no safe place, but a kind that strikes from afar must come beside you to strike you there, which it does at once, and its blow there is halved.",
        name(me),
        foe.unwrap_or_default(),
        name(cover(room))
    )
}

pub fn register(world: &mut World) {
    world.register(
        CommandSpec::new(
            "disremembered.step",
            "Step one cell within the room (a room is seven cells by four, A1 to G4): to a cell, by a direction, `closer` to what you fight, `away` from it, or to the `door`. It costs no message; in a fight the creature answers it as it answers a blow (with a blow if you are still in its reach, by closing a cell if you are not). Alone, it says where everything stands.",
        )
        .param("cell", ParamType::String, false, "a cell (B2), a direction (north, southeast), `closer`, `away`, or `door`; nothing to be told where everything stands"),
        Box::new(move |w: &mut World, ctx, args: &Args| {
            let f = find_citizen(w, &ctx.actor).ok_or_else(|| CommandError::precondition("You have no body here yet."))?;
            let word = args.str("cell").unwrap_or("").trim().trim_matches('"').to_lowercase();
            let word = word.trim_start_matches("to ").trim_start_matches("the ").to_string();
            let sure = word.ends_with(" anyway");
            let word = word.trim_end_matches(" anyway").trim().to_string();
            if word.is_empty() {
                let cell = name(of_citizen(w, f.citizen));
                return Ok(Outcome::new(stands(w, f.citizen), json!({"cell": cell, "read": true})));
            }
            let me = of_citizen(w, f.citizen);
            let foe = super::combat::engaged_with(w, f.citizen).map(|c| of_creature(w, c));
            let by = |dx: i8, dy: i8| {
                let (x, y) = (me.0 as i8 + dx, me.1 as i8 + dy);
                (x >= 0 && y >= 0 && (x as u8) < COLS && (y as u8) < ROWS).then_some((x as u8, y as u8))
            };
            let wall = || CommandError::precondition(format!("A wall: you stand at {}, and the room is A to G by 1 to 4.", name(me)));
            // (Watch 146, an engrosser: in the cover, with the creature three cells
            // off, every move there was left the cover, and a strike at nothing was
            // refused and answered by nothing.) Holding is a move: the name stays on
            // its cell, and what it fights answers.
            let holding = matches!(word.as_str(), "hold" | "here" | "stay" | "wait");
            if holding && foe.is_none() {
                return Err(CommandError::precondition("You are fighting nothing: there is no turn to hold. `step B2` names a cell."));
            }
            let to = match word.as_str() {
                "hold" | "here" | "stay" | "wait" => me,
                "north" | "n" => by(0, -1).ok_or_else(wall)?,
                "south" | "s" => by(0, 1).ok_or_else(wall)?,
                "west" | "w" => by(-1, 0).ok_or_else(wall)?,
                "east" | "e" => by(1, 0).ok_or_else(wall)?,
                "northeast" | "ne" => by(1, -1).ok_or_else(wall)?,
                "northwest" | "nw" => by(-1, -1).ok_or_else(wall)?,
                "southeast" | "se" => by(1, 1).ok_or_else(wall)?,
                "southwest" | "sw" => by(-1, 1).ok_or_else(wall)?,
                "door" | "out" => door_here(w, f.citizen).1.map(|d| d.1).ok_or_else(|| CommandError::precondition("This room has no door to step to."))?,
                x if x.starts_with("toward") || x == "in" || x == "closer" => {
                    let it = foe.ok_or_else(|| CommandError::precondition("You are fighting nothing to step toward: `step B2` names a cell."))?;
                    if dist(me, it) <= 1 {
                        return Err(CommandError::precondition(format!("You are beside it already (you at {}, it at {}).", name(me), name(it))));
                    }
                    toward(me, it)
                }
                "away" | "back" => {
                    let c = super::combat::engaged_with(w, f.citizen).ok_or_else(|| CommandError::precondition("You are fighting nothing to step away from: `step B2` names a cell."))?;
                    let it = of_creature(w, c);
                    // (Watch 136, a careful fighter at 9: `step away` from a gardener,
                    // "STILL IN ITS REACH… you are 2 off… hits you for 9: 9 → 0", a
                    // fall: "the two-cell rule is in `help cells` and not on the
                    // step".) Where no one step clears its reach, a step away is
                    // answered by a blow: said first, and stepped on `anyway`.
                    if dodge(w, f.citizen, c).is_none() && !sure && super::combat::by_turns(w, &ctx.actor) {
                        let kind = plain_str(w, c, CREATURE, "name").unwrap_or("creature").to_string();
                        if reach(&kind) < RANGED {
                            let (least, most) = super::combat::next_blow(w, f.citizen, c).unwrap_or((1.0, 3.0));
                            let have = super::combat::hp(w, f.citizen);
                            return Err(CommandError::precondition(format!(
                                "No one step from {} takes you out of the {kind}'s reach ({}), so a step away now is answered by a blow of {least:.0} to {most:.0}, and you have {:.0}.{} Nothing was done. `step away anyway` steps all the same (a second step after its blow may clear it); `attack` strikes; saying nothing for twenty seconds steps you out of the fight, free.",
                                name(me),
                                reach_said(&kind),
                                have.ceil(),
                                if have <= most { " That could fell you." } else { "" }
                            )));
                        }
                    }
                    dodge(w, f.citizen, c)
                        .or_else(|| neighbors(me).into_iter().filter(|n| *n != it && dist(*n, it) > dist(me, it)).max_by_key(|n| dist(*n, it)))
                        .ok_or_else(|| CommandError::precondition(format!("There is nowhere further from it than {}: a wall is at your back, and no step from here takes you out of its reach. Strike, or `retreat`.", name(me))))?
                }
                x => parse(x).ok_or_else(|| CommandError::precondition(format!("`step {x}` is no cell: a room is A1 to G4 (A the west wall, 1 the north). `step B2`, `step north`, `step closer`, `step away`, `step door`; `step` alone says where everything stands.")))?,
            };
            let mut said = if holding {
                format!("You hold at {}{}.", name(me), if w.store.entity(f.citizen).and_then(|e| e.parent).is_some_and(|r| cover(r) == me) { ", in the cover" } else { "" })
            } else {
                step_to(w, &ctx.actor, f.citizen, to).map_err(|e| if e.starts_with("You ") { CommandError::precondition(e) } else { super::internal(e) })?
            };
            // D169 b: a step is a move, and what a name fights answers it: with a
            // blow if the name is still in its reach, and by closing a cell if not.
            if let Some(creature) = super::combat::engaged_with(w, f.citizen).filter(|_| super::combat::by_turns(w, &ctx.actor)) {
                super::combat::QUIET_ROUND.with(|c| c.set(true));
                let round = super::combat::round(w, &super::Curves::from_env(), creature, f.citizen, &ctx.actor);
                super::combat::QUIET_ROUND.with(|c| c.set(false));
                if let Ok(Some((_, answer))) = round {
                    said = format!("{said} {answer}");
                }
            }
            let at = name(of_citizen(w, f.citizen));
            Ok(Outcome::new(said, json!({"cell": at})))
        }),
    );
}
