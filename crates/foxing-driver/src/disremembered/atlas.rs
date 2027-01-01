//! The map, and what you remember of it.
//!
//! Rooms have no coordinates of their own: the map is the graph of exits, and this
//! module lays it out the same way every time, so a mini-map drawn at two keyboards
//! agrees. A breadth-first walk from the Threshold places each room by the compass word
//! that reached it (north is up the page, east is right, up and down are floors); a
//! room reached by a named exit (kiln, annex, a dug door called "teapot") is set in the
//! nearest free cell beside the room it opens from; and a room whose cell is already
//! taken is shoved to the nearest free one, which the layout says, because a map that
//! disagrees with the compass is worth knowing about. The coherence report lists those
//! shoves and every one-way exit.
//!
//! The map you see is your memory of it. Every room you stand in is marked seen on
//! your `disremembered.atlas`, and the mark halves on the atlas half-life (four times
//! the active one: a day's walk is gone by the next evening). `map` returns the rooms
//! you remember with how well, and the room you stand in with its exits, which you can
//! see; what you have forgotten is not on it. Seed rooms are not spared.

use super::{internal, me, plain_str, rooms, Curves, ROOM};
use crate::world::World;
use foxing_log::Actor;
use foxing_registry::{ActorKind, Args, CommandError, CommandSpec, Outcome, ParamType};
use foxing_store::{EntityId, Field, StoreEvent};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

/// A citizen's memory of the map: `seen` is `{room id: last seen, ms}`.
pub const ATLAS: &str = "disremembered.atlas";
/// How many active half-lives a room stays on your map.
pub const ATLAS_HALF_LIVES: f64 = 4.0;
/// Below this, a room is off the map.
pub const FORGOTTEN: f64 = 0.05;

/// A room placed on the grid.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    pub id: EntityId,
    pub key: String,
    pub name: String,
    pub x: i64,
    pub y: i64,
    pub z: i64,
    /// `compass` (where its exit says), `beside` (a named exit; the nearest free cell
    /// by its parent), or `shoved` (its compass cell was taken).
    pub placed: &'static str,
    /// The room it was reached from, and the exit.
    pub from: Option<(EntityId, String)>,
    pub owner: Option<String>,
    pub exits: BTreeMap<String, EntityId>,
}

/// The whole map, and what is wrong with it.
#[derive(Debug, Clone, Default)]
pub struct Layout {
    pub rooms: Vec<Placed>,
    /// Rooms that could not take their compass cell: "A Cellar (down from the Stacks) is
    /// shoved to (1,2,-1)".
    pub shoved: Vec<String>,
    /// Exits with no way back: "north from the Fogbank to the Shallows".
    pub one_way: Vec<String>,
}

fn step(exit: &str) -> Option<(i64, i64, i64)> {
    Some(match exit {
        "north" => (0, -1, 0),
        "south" => (0, 1, 0),
        "east" => (1, 0, 0),
        "west" => (-1, 0, 0),
        "up" => (0, 0, 1),
        "down" => (0, 0, -1),
        _ => return None,
    })
}

/// The nearest free cell to `(x, y, z)` on its floor, east first, then clockwise, then
/// the next ring out.
/// R217: where a named door's room goes: the free cell on its parent's floor that
/// keeps it nearest to every room it shares a door with and that is already on the
/// map (the Orchard Wall opens on the Postern and on the Orchard, and was drawn five
/// columns from the one it is a step from), `want` (the far side of the parent)
/// settling a tie. With one neighbor that is the cell beside it, as before.
fn best_beside(
    taken: &HashSet<(i64, i64, i64)>,
    want: (i64, i64, i64),
    anchors: &[(i64, i64)],
) -> (i64, i64, i64) {
    let z = want.2;
    let cheb = |a: (i64, i64), b: (i64, i64)| (a.0 - b.0).abs().max((a.1 - b.1).abs());
    let (lo_x, hi_x, lo_y, hi_y) = anchors
        .iter()
        .fold((want.0, want.0, want.1, want.1), |(a, b, c, d), p| {
            (a.min(p.0), b.max(p.0), c.min(p.1), d.max(p.1))
        });
    type Scored = ((i64, i64, i64, i64), (i64, i64, i64));
    let mut best: Option<Scored> = None;
    for x in lo_x - 2..=hi_x + 2 {
        for y in lo_y - 2..=hi_y + 2 {
            if taken.contains(&(x, y, z)) {
                continue;
            }
            let far = anchors.iter().map(|a| cheb(*a, (x, y))).max().unwrap_or(0);
            let sum: i64 = anchors.iter().map(|a| cheb(*a, (x, y))).sum();
            let score = (sum, far, cheb((want.0, want.1), (x, y)), x * 1000 + y);
            if best.as_ref().map_or(true, |(b, _)| score < *b) {
                best = Some((score, (x, y, z)));
            }
        }
    }
    best.map(|(_, p)| p)
        .unwrap_or_else(|| nearest_free(taken, want.0, want.1, want.2))
}

fn nearest_free(taken: &HashSet<(i64, i64, i64)>, x: i64, y: i64, z: i64) -> (i64, i64, i64) {
    if !taken.contains(&(x, y, z)) {
        return (x, y, z);
    }
    for r in 1..64 {
        let ring = [
            (r, 0),
            (r, r),
            (0, r),
            (-r, r),
            (-r, 0),
            (-r, -r),
            (0, -r),
            (r, -r),
        ];
        for (dx, dy) in ring {
            if !taken.contains(&(x + dx, y + dy, z)) {
                return (x + dx, y + dy, z);
            }
        }
        for dx in -r..=r {
            for dy in -r..=r {
                if (dx.abs() == r || dy.abs() == r) && !taken.contains(&(x + dx, y + dy, z)) {
                    return (x + dx, y + dy, z);
                }
            }
        }
    }
    (x, y, z)
}

/// Lay the map out from the arrival room. Rooms the walk cannot reach (a razed link,
/// a dug room whose only door is gone) are placed last, each on its own floor below
/// everything, so nothing is lost and nothing is confused with the map proper.
/// The layout, cached until the rooms or their exits change: `map` is asked on every
/// room change by the play page, under the world's lock, and laying out every room
/// each time grew past a quarter second at twenty thousand rooms.
pub fn layout(world: &World) -> Layout {
    // One cache for the process, not one a thread: the driver answers on several
    // threads, and a room dug between two `map`s was laid from a different "before"
    // on each, so the Moss Bed stood under the Mudroom on one map and under the
    // Fogbank on the next (the Watch of 11-06).
    // In the test binary, one a thread: many worlds share a process there, and a
    // layout laid from another test's "before" shoved a room that had room (a CI
    // flake, 11-07).
    #[cfg(not(test))]
    static CACHE: std::sync::Mutex<Option<(u64, Layout)>> = std::sync::Mutex::new(None);
    #[cfg(test)]
    thread_local! {
        static CACHE: std::sync::Mutex<Option<(u64, Layout)>> = const { std::sync::Mutex::new(None) };
    }
    #[cfg(not(test))]
    fn with_cache<R>(f: impl FnOnce(&std::sync::Mutex<Option<(u64, Layout)>>) -> R) -> R {
        f(&CACHE)
    }
    #[cfg(test)]
    fn with_cache<R>(f: impl FnOnce(&std::sync::Mutex<Option<(u64, Layout)>>) -> R) -> R {
        CACHE.with(|c| f(c))
    }
    // A fingerprint of the topology: rooms, exits, and where they lead.
    let mut fp: u64 = 1469598103934665603;
    let mut mix = |x: u64| {
        fp ^= x;
        fp = fp.wrapping_mul(1099511628211);
    };
    for e in world.store.of_kind("room") {
        mix(e.id.0);
        for (via, to) in rooms::exits_of(world, e.id) {
            mix(to.0);
            for b in via.bytes() {
                mix(b as u64);
            }
        }
    }
    let (hit, prev) = with_cache(|c| {
        let b = c.lock().unwrap_or_else(|e| e.into_inner());
        match b.as_ref() {
            Some((k, l)) if *k == fp => (Some(l.clone()), None),
            Some((_, l)) => (None, Some(l.clone())),
            None => (None, None),
        }
    });
    if let Some(l) = hit {
        return l;
    }
    // A room dug anywhere re-laid the whole map, and the walk's order was a
    // HashMap's, so two `map`s in the same room disagreed on every number. Rooms
    // already placed keep their cells; only the new take free ones.
    let l = layout_uncached(world, prev.as_ref());
    with_cache(|c| *c.lock().unwrap_or_else(|e| e.into_inner()) = Some((fp, l.clone())));
    l
}

fn layout_uncached(world: &World, prev: Option<&Layout>) -> Layout {
    let mut out = Layout::default();
    let Some(start) = rooms::arrival(world) else {
        return out;
    };
    let mut taken: HashSet<(i64, i64, i64)> = HashSet::new();
    let mut at: HashMap<EntityId, (i64, i64, i64)> = HashMap::new();
    let mut queue: VecDeque<EntityId> = VecDeque::new();
    // What stood before stands where it stood (not the orphans: they may have been
    // rejoined, and take a real cell now).
    let mut kept: Vec<&Placed> = prev
        .map(|p| {
            p.rooms
                .iter()
                .filter(|r| {
                    r.placed != "orphan" && r.id != start && world.store.entity(r.id).is_some()
                })
                .collect()
        })
        .unwrap_or_default();
    kept.sort_by_key(|r| r.id.0);
    let room_name = |id: EntityId| {
        plain_str(world, id, ROOM, "name")
            .unwrap_or("?")
            .to_string()
    };
    let push = |out: &mut Layout,
                id: EntityId,
                pos: (i64, i64, i64),
                placed: &'static str,
                from: Option<(EntityId, String)>| {
        out.rooms.push(Placed {
            id,
            key: plain_str(world, id, ROOM, "key").unwrap_or("").to_string(),
            name: room_name(id),
            x: pos.0,
            y: pos.1,
            z: pos.2,
            placed,
            from,
            owner: world.store.entity(id).and_then(|e| e.owner.clone()),
            exits: rooms::exits_of(world, id),
        });
    };
    taken.insert((0, 0, 0));
    at.insert(start, (0, 0, 0));
    push(&mut out, start, (0, 0, 0), "compass", None);
    for r in kept {
        let pos = (r.x, r.y, r.z);
        if taken.insert(pos) {
            at.insert(r.id, pos);
            push(&mut out, r.id, pos, r.placed, r.from.clone());
        }
    }
    // Two passes: the compass alone first, over the whole map, so a named door (the
    // Shallows' "dive") never takes a cell a compass exit will want (the Undertow is
    // east of the Cistern, two floors down; placed beside the Shallows it shoved the
    // Gallery off the Ossuary's east). Then the named doors, beside what they open
    // from, until nothing more is reachable.
    // R217: and the world's own rooms before any dug one, both passes, so the seed
    // map is laid whole and a dug room takes what is left (on the live world the dug
    // rooms had every cell by the Orchard, and the Orchard Wall stood three cells
    // from the trees it hangs over).
    // L1 (11-21): and after each named door's room is placed, the compass runs again
    // before the next named door, so what lies north of a room reached by a lane is
    // laid before that room's other named doors take the cell (with the Orchard
    // reached by the Lane alone, the Orchard Wall stood where the Stile belongs).
    let mut pass = 0;
    while pass < 4 {
        let named = pass % 2 == 1;
        let seed_only = pass < 2;
        let mut one_named = false;
        'pass: loop {
            queue.clear();
            let mut keys: Vec<EntityId> = at.keys().copied().collect();
            keys.sort_by_key(|k| k.0);
            queue.extend(keys);
            let before = at.len();
            while let Some(here) = queue.pop_front() {
                let (hx, hy, hz) = at[&here];
                let exits = rooms::exits_of(world, here);
                let mut order: Vec<(&String, &EntityId)> = exits.iter().collect();
                order.sort_by_key(|(name, _)| (step(name).is_none(), (*name).clone()));
                for (name, &to) in order {
                    if at.contains_key(&to) {
                        continue;
                    }
                    match world.store.entity(to) {
                        None => continue,
                        Some(e) if seed_only && e.owner.is_some() => continue,
                        Some(_) => {}
                    }
                    let (want, kind) = match step(name) {
                        Some((dx, dy, dz)) => ((hx + dx, hy + dy, hz + dz), "compass"),
                        // H15: a named door's room goes on the far side of the room
                        // it opens from (away from the way that room was reached),
                        // so the Mudroom's dug rooms gather west of it and not
                        // wherever east had a gap.
                        None if named => {
                            let (dx, dy) = out
                                .rooms
                                .iter()
                                .find(|p| p.id == here)
                                .and_then(|p| p.from.as_ref())
                                .and_then(|(g, _)| at.get(g))
                                .map(|&(gx, gy, _)| ((hx - gx).signum(), (hy - gy).signum()))
                                .filter(|d| *d != (0, 0))
                                .unwrap_or((1, 0));
                            ((hx + dx, hy + dy, hz), "beside")
                        }
                        None => continue,
                    };
                    let pos = if kind == "beside" {
                        // Every placed room on this floor that `to` shares a door
                        // with, its parent among them.
                        let mut anchors: Vec<(i64, i64)> = vec![(hx, hy)];
                        let theirs = rooms::exits_of(world, to);
                        for (other, &(ox, oy, oz)) in &at {
                            if *other == here || oz != hz {
                                continue;
                            }
                            let linked = theirs.values().any(|t| t == other)
                                || rooms::exits_of(world, *other).values().any(|t| *t == to);
                            if linked {
                                anchors.push((ox, oy));
                            }
                        }
                        anchors.sort_unstable();
                        // A room with one door has its old place, the far side of
                        // its parent: the compass rooms beyond it were laid by that.
                        if anchors.len() > 1 {
                            best_beside(&taken, want, &anchors)
                        } else {
                            nearest_free(&taken, want.0, want.1, want.2)
                        }
                    } else {
                        nearest_free(&taken, want.0, want.1, want.2)
                    };
                    let placed = if kind == "compass" && pos != want {
                        out.shoved.push(format!(
                            "{} ({name} from {}) is shoved to ({},{},{}), its cell taken",
                            room_name(to),
                            room_name(here),
                            pos.0,
                            pos.1,
                            pos.2
                        ));
                        "shoved"
                    } else {
                        kind
                    };
                    taken.insert(pos);
                    at.insert(to, pos);
                    push(&mut out, to, pos, placed, Some((here, name.clone())));
                    queue.push_back(to);
                    if kind == "beside" {
                        one_named = true;
                        break 'pass;
                    }
                }
            }
            if at.len() == before {
                break;
            }
        }
        if one_named {
            // Back to the compass, for what the new room opens.
            pass -= 1;
        } else {
            pass += 1;
        }
    }
    // The unreachable, each on a floor of its own below the map.
    let mut floor = -1_000;
    let mut orphans: Vec<EntityId> = world
        .store
        .of_kind("room")
        .filter(|e| !at.contains_key(&e.id))
        .map(|e| e.id)
        .collect();
    orphans.sort_by_key(|e| e.0);
    for id in orphans {
        push(&mut out, id, (0, 0, floor), "orphan", None);
        at.insert(id, (0, 0, floor));
        floor -= 1;
    }
    // One-way exits: a door with no door back.
    for p in &out.rooms {
        for (name, to) in &p.exits {
            let back = out
                .rooms
                .iter()
                .find(|q| q.id == *to)
                .is_some_and(|q| q.exits.values().any(|&v| v == p.id));
            if !back {
                out.one_way
                    .push(format!("{name} from {} to {}", p.name, room_name(*to)));
            }
        }
    }
    out
}

impl Layout {
    /// The map as JSON: rooms with their cells and exits by room id, and the report.
    pub fn to_json(&self) -> Value {
        json!({
            "rooms": self.rooms.iter().map(|p| json!({
                "id": p.id.0, "key": p.key, "name": p.name,
                "x": p.x, "y": p.y, "z": p.z,
                "placed": p.placed,
                "from": p.from.as_ref().map(|(r, e)| json!({"room": r.0, "exit": e})),
                "dug_by": p.owner,
                "exits": p.exits.iter().map(|(n, to)| (n.clone(), json!(to.0))).collect::<Map<String, Value>>(),
            })).collect::<Vec<_>>(),
            "shoved": self.shoved,
            "one_way": self.one_way,
        })
    }
}

/// What a citizen remembers: room id to the moment they last stood in it.
/// Whether the citizen has stood in the room before (it is on their map at all).
pub fn has_seen(world: &World, citizen: EntityId, room: EntityId) -> bool {
    seen(world, citizen).contains_key(&room.0)
}

/// When the citizen last stood in the room, if ever.
pub fn last_seen_at(world: &World, citizen: EntityId, room: EntityId) -> Option<i64> {
    seen(world, citizen).get(&room.0).copied()
}

fn seen(world: &World, citizen: EntityId) -> BTreeMap<u64, i64> {
    world
        .store
        .entity(citizen)
        .and_then(|e| e.components.get(ATLAS))
        .and_then(|c| c.fields.get("seen"))
        .and_then(|f| match f {
            Field::Plain(Value::Object(m)) => Some(m.clone()),
            _ => None,
        })
        .map(|m| {
            m.iter()
                .filter_map(|(k, v)| Some((k.parse().ok()?, v.as_i64()?)))
                .collect()
        })
        .unwrap_or_default()
}

/// R173: what lay and stood in a room, by a key that outlives a rename: the things
/// on its floor, its fixtures, and its named creatures.
fn roll_of(world: &World, room: EntityId) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for v in super::craft::things_in(world, room)
        .iter()
        .chain(super::craft::fixtures_in(world, room).iter())
    {
        if let Some(id) = v["id"].as_u64() {
            out.insert(
                format!("item-{id}"),
                super::craft::display(world, EntityId(id)),
            );
        }
    }
    for (c, _, _, _) in super::combat::creatures_in(world, room) {
        // Named or not: "as you left it" was said over a Fogbank short a wisp.
        let said = match super::mind::name(world, c) {
            Some(_) => super::mind::display(world, c),
            None => format!("a {}", super::mind::display(world, c)),
        };
        out.insert(format!("creature-{}", c.0), said);
    }
    out
}

/// When this name last walked out of a room, within the hour (the card does not
/// send a name back to one it has just left).
pub fn left_at(world: &World, citizen: EntityId, room: EntityId) -> Option<i64> {
    match world
        .store
        .entity(citizen)
        .and_then(|e| e.components.get(ATLAS))
        .and_then(|c| c.fields.get("left"))
    {
        Some(Field::Plain(Value::Object(m))) => m.get(&room.0.to_string())?["at"].as_i64(),
        _ => None,
    }
}

/// R173: a citizen walks out of a room; what was in it is kept for the hour a
/// short arrival lasts, so the short arrival can say what has changed.
pub fn note_left(world: &mut World, citizen: EntityId, room: EntityId) {
    let now = world.now().0;
    let mut left = match world
        .store
        .entity(citizen)
        .and_then(|e| e.components.get(ATLAS))
        .and_then(|c| c.fields.get("left"))
    {
        Some(Field::Plain(Value::Object(m))) => m.clone(),
        _ => Map::new(),
    };
    left.retain(|_, v| now - v["at"].as_i64().unwrap_or(0) < 3_600_000);
    left.insert(
        room.0.to_string(),
        json!({"at": now, "here": roll_of(world, room)}),
    );
    let mut fields = BTreeMap::new();
    fields.insert("left".to_string(), Field::Plain(Value::Object(left)));
    let _ = super::bindery::set_fields(world, Actor::Driver, citizen, ATLAS, fields);
}

/// R173: what has gone from a room, and what has come, since the citizen walked
/// out of it ("as you left it" was said over a room missing its charm).
pub fn changed_since(world: &World, citizen: EntityId, room: EntityId) -> Option<String> {
    let was = match world
        .store
        .entity(citizen)
        .and_then(|e| e.components.get(ATLAS))
        .and_then(|c| c.fields.get("left"))
    {
        Some(Field::Plain(v)) => v[room.0.to_string()]["here"].as_object().cloned()?,
        _ => return None,
    };
    let is = roll_of(world, room);
    let gone: Vec<String> = was
        .iter()
        .filter(|(k, _)| !is.contains_key(*k))
        .filter_map(|(_, v)| v.as_str().map(str::to_string))
        .collect();
    let come: Vec<String> = is
        .iter()
        .filter(|(k, _)| !was.contains_key(*k))
        .map(|(_, v)| v.clone())
        .collect();
    let mut said = Vec::new();
    if !gone.is_empty() {
        said.push(format!(
            "{} {} gone",
            super::called::listed(&gone.iter().map(String::as_str).collect::<Vec<_>>()),
            if gone.len() == 1 { "is" } else { "are" }
        ));
    }
    if !come.is_empty() {
        said.push(format!(
            "{} {} here now",
            super::called::listed(&come.iter().map(String::as_str).collect::<Vec<_>>()),
            if come.len() == 1 { "is" } else { "are" }
        ));
    }
    (!said.is_empty()).then(|| said.join("; "))
}

/// Mark a room seen by a citizen, now. Called wherever a room is described to them.
/// The numbers a citizen's map gives its rooms, dealt once each in the order the
/// rooms came into view and never moved: a visitor steering by "room 08" found it
/// renumbered 12 after a walk (the legend once ranked rooms by distance each time).
fn codes(world: &World, citizen: EntityId) -> BTreeMap<u64, u64> {
    world
        .store
        .entity(citizen)
        .and_then(|e| e.components.get(ATLAS))
        .and_then(|c| c.fields.get("codes"))
        .and_then(|f| match f {
            Field::Plain(Value::Object(m)) => Some(m.clone()),
            _ => None,
        })
        .map(|m| {
            m.iter()
                .filter_map(|(k, v)| Some((k.parse().ok()?, v.as_u64()?)))
                .collect()
        })
        .unwrap_or_default()
}

/// The Cartographer's Apprentice: every room on a name's map as fresh as if it
/// stood there now. How many rooms were inked.
pub fn ink(world: &mut World, actor: &str) -> Result<usize, CommandError> {
    let Some(f) = super::find_citizen(world, actor) else {
        return Ok(0);
    };
    let now = world.now().0;
    let m = seen(world, f.citizen);
    if m.is_empty() {
        return Ok(0);
    }
    let obj: Map<String, Value> = m.keys().map(|k| (k.to_string(), json!(now))).collect();
    let mut changes = BTreeMap::new();
    changes.insert("seen".to_string(), Field::Plain(Value::Object(obj)));
    super::merge_fields(
        world,
        Actor::Citizen(actor.to_string()),
        f.citizen,
        ATLAS,
        changes,
    )?;
    Ok(m.len())
}

pub fn mark_seen(world: &mut World, actor: &str, room: EntityId) -> Result<(), CommandError> {
    let Some(f) = super::find_citizen(world, actor) else {
        return Ok(());
    };
    let now = world.now().0;
    let mut m = seen(world, f.citizen);
    // A mark within the minute is a mark; the log is not written for every look.
    if m.get(&room.0).is_some_and(|&t| now - t < 60_000) {
        return Ok(());
    }
    m.insert(room.0, now);
    // Codes: every room marked before this change, oldest first; then this room;
    // then what is in sight from it, by exit name. A room keeps its number.
    let mut codes = codes(world, f.citizen);
    let mut next = codes.values().copied().max().unwrap_or(0) + 1;
    let mut by_time: Vec<(i64, u64)> = m.iter().map(|(id, t)| (*t, *id)).collect();
    by_time.sort();
    let mut order: Vec<u64> = by_time.into_iter().map(|(_, id)| id).collect();
    // The Threshold is 01 on every map: everyone began there.
    if codes.is_empty() {
        if let Some(a) = rooms::arrival(world) {
            order.insert(0, a.0);
        }
    }
    order.retain(|id| *id != room.0);
    order.push(room.0);
    order.extend(rooms::exits_of(world, room).values().map(|r| r.0));
    for id in order {
        if let std::collections::btree_map::Entry::Vacant(e) = codes.entry(id) {
            e.insert(next);
            next += 1;
        }
    }
    let obj: Map<String, Value> = m.iter().map(|(k, v)| (k.to_string(), json!(v))).collect();
    // From what the component holds: a set replaces it whole, and `left` is kept.
    let mut fields = world
        .store
        .entity(f.citizen)
        .and_then(|e| e.components.get(ATLAS))
        .map(|c| c.fields.clone())
        .unwrap_or_default();
    fields.insert("seen".into(), Field::Plain(Value::Object(obj)));
    fields.insert(
        "codes".into(),
        Field::Plain(Value::Object(
            codes
                .iter()
                .map(|(k, v)| (k.to_string(), json!(v)))
                .collect(),
        )),
    );
    world
        .record(
            Actor::Citizen(actor.to_string()),
            StoreEvent::ComponentSet {
                id: f.citizen,
                component: ATLAS.into(),
                fields,
            },
        )
        .map(|_| ())
        .map_err(internal)
}

/// The map as one citizen remembers it: the room they stand in and its exits in full,
/// every other room at its memory, nothing below the threshold.
pub fn remembered_map(
    world: &World,
    actor: &str,
    half_life_ms: f64,
) -> Result<Value, CommandError> {
    let f = super::find_citizen(world, actor).ok_or_else(|| {
        CommandError::precondition(format!("{actor} has not arrived; log in first."))
    })?;
    // A lantern carried: the map stays twice as long; a night lantern, three times.
    let half_life_ms = match super::craft::carries(world, f.citizen, "lantern") {
        Some(l) if super::past::tier(world, l) >= 2 => half_life_ms * 5.0,
        Some(_) => half_life_ms * 3.0,
        None => half_life_ms,
    };
    let here = rooms::room_of(world, f.citizen);
    let visible: HashSet<EntityId> = here
        .map(|h| {
            let mut v: HashSet<EntityId> = rooms::exits_of(world, h).values().copied().collect();
            v.insert(h);
            v
        })
        .unwrap_or_default();
    let all = layout(world);
    let marks = seen(world, f.citizen);
    let now = world.now().0;
    let mut shown: Vec<Value> = Vec::new();
    let mut by_memory: Vec<(f64, String)> = Vec::new();
    for p in &all.rooms {
        let memory = marks
            .get(&p.id.0)
            .map(|&t| 0.5f64.powf((now - t).max(0) as f64 / half_life_ms))
            .unwrap_or(0.0);
        let is_visible = visible.contains(&p.id);
        if memory < FORGOTTEN && !is_visible {
            continue;
        }
        let mut v = json!({
            "id": p.id.0, "key": p.key, "name": p.name,
            "x": p.x, "y": p.y, "z": p.z,
            "placed": p.placed,
            "memory": if is_visible { 1.0 } else { memory },
            "seen_at": marks.get(&p.id.0),
            "here": Some(p.id) == here,
            "visible": is_visible,
            "dug_by": p.owner,
            // H9: the part of the map it belongs to.
            "district": rooms::district_of(world, p.id).map(|d| d.name),
            // R80: who stands there now (the board's names drawn on the atlas).
            "who": world
                .store
                .children(p.id)
                .filter(|e| e.kind == "citizen" && super::presence::is_here(world, e.id))
                .filter_map(|e| plain_str(world, e.id, super::CITIZEN, "name").map(str::to_string))
                .filter(|n| n != actor)
                .collect::<Vec<_>>(),
        });
        // Exits only to rooms on this map: the rest you do not remember.
        v["exits"] = p
            .exits
            .iter()
            .filter(|(_, to)| {
                is_visible
                    || visible.contains(to)
                    || marks.get(&to.0).is_some_and(|&t| {
                        0.5f64.powf((now - t).max(0) as f64 / half_life_ms) >= FORGOTTEN
                    })
            })
            .map(|(n, to)| (n.clone(), json!(to.0)))
            .collect::<Map<String, Value>>()
            .into();
        if !is_visible {
            by_memory.push((memory, p.name.clone()));
        }
        shown.push(v);
    }
    by_memory.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    let here_name = here
        .and_then(|h| plain_str(world, h, ROOM, "name"))
        .unwrap_or("nowhere");
    let clear: Vec<String> = by_memory
        .iter()
        .filter(|(m, _)| *m >= 0.5)
        .map(|(_, n)| n.clone())
        .collect();
    let dim: Vec<String> = by_memory
        .iter()
        .filter(|(m, _)| *m < 0.5)
        .map(|(_, n)| n.clone())
        .collect();
    // The ways out, by name: a visitor at the Fogbank read "you remember no other
    // room" while standing one door from the Threshold, because what you can see is
    // not listed as remembered.
    let ways: Vec<String> = here
        .map(|h| {
            let mut v: Vec<(String, EntityId)> = rooms::exits_of(world, h).into_iter().collect();
            // R109: the compass first, as `look` has it.
            v.sort_by_key(|(e, _)| {
                let c = rooms::COMPASS.iter().position(|x| x == e);
                (c.is_none(), c.unwrap_or(0), e.clone())
            });
            // H18: the Mudroom's wall as `look` has it (sixty doors were sixty
            // ways out, said in full, in a reply of five thousand characters).
            let mut more = 0;
            if rooms::is_mudroom(world, h) {
                let names: Vec<String> = v.iter().map(|(e, _)| e.clone()).collect();
                let by_name: std::collections::BTreeMap<String, EntityId> =
                    v.iter().cloned().collect();
                let (listed, rest) = super::door::rows(world, actor, &names, &by_name);
                v.retain(|(e, _)| listed.contains(e));
                more = rest;
            }
            let mut said: Vec<String> = v
                .into_iter()
                .map(|(n, to)| {
                    format!(
                        "{n} ({})",
                        plain_str(world, to, ROOM, "name")
                            .unwrap_or("?")
                            .trim_start_matches("The ")
                    )
                })
                .collect();
            if more > 0 {
                said.push(format!(
                    "and {more} more dug doors (`read doors` is the wall)"
                ));
            }
            said
        })
        .unwrap_or_default();
    let mut summary = format!(
        "You are in {here_name}; you can see {} way{} out{}.",
        visible.len().saturating_sub(1),
        if visible.len() == 2 { "" } else { "s" },
        if ways.is_empty() {
            String::new()
        } else {
            format!(": {}", ways.join(", "))
        }
    );
    if clear.is_empty() && dim.is_empty() {
        summary.push_str(" Beyond what you can see, the map is blank: you remember no other room.");
    } else {
        // H9, H15: every room on your map, by district, the rooms in sight too (the
        // Mudroom, one door away, was once left off the list); a dim one says so.
        let mut by_district: Vec<(usize, &str, Vec<String>)> = Vec::new();
        for r in &shown {
            if r["here"] == true {
                continue;
            }
            // R282 (the thirty-seventh Watch: "`map` says \"off the map\" of a room
            // it draws"): a halt, the carriage or a way that belongs to no district
            // is on this name's map all the same, and is listed as what it is.
            let d = r["district"].as_str().unwrap_or("in no district");
            let order = rooms::DISTRICTS
                .iter()
                .position(|x| x.name == d)
                .unwrap_or(99);
            let name = r["name"].as_str().unwrap_or("?").trim_start_matches("The ");
            let said = if r["visible"] != true && r["memory"].as_f64().unwrap_or(1.0) < 0.5 {
                format!("{name} (dim)")
            } else {
                name.to_string()
            };
            match by_district.iter_mut().find(|(_, n, _)| *n == d) {
                Some((_, _, v)) => v.push(said),
                None => by_district.push((order, d, vec![said])),
            }
        }
        by_district.sort_by_key(|(o, _, _)| *o);
        let parts: Vec<String> = by_district
            .into_iter()
            .map(|(_, d, mut v)| {
                v.sort();
                format!("{d}: {}", v.join(", "))
            })
            .collect();
        summary.push_str(&format!(" On your map, by district: {}.", parts.join("; ")));
    }
    let hours = half_life_ms / 3_600_000.0;
    summary.push_str(&format!(
        " A room fades from your map by half every {hours:.1} hours since you stood in it."
    ));
    // The grid, drawn: this floor, as text, when it fits. A visitor through the gate
    // was promised a grid and got a sentence; the play page draws it, and now so does
    // the reply. @ is here, * what you can see, · what you remember.
    let floor = here
        .and_then(|h| all.rooms.iter().find(|p| p.id == h))
        .map(|p| p.z);
    if let Some(z) = floor {
        let on_floor: Vec<&Value> = shown
            .iter()
            .filter(|r| r["z"].as_i64() == Some(z))
            .collect();
        // R259: one room on a floor is no grid, and the map says so (the Exergue's
        // lowest room drew nothing and said nothing).
        if on_floor.len() == 1 {
            summary.push_str("\nNo grid for this floor: it is the only room on it that you remember, and its doors (above) go up, down or out of what you have walked.");
        }
        if on_floor.len() > 1 {
            let xs: Vec<i64> = on_floor.iter().filter_map(|r| r["x"].as_i64()).collect();
            let ys: Vec<i64> = on_floor.iter().filter_map(|r| r["y"].as_i64()).collect();
            let (x0, x1) = (
                *xs.iter().min().unwrap_or(&0),
                *xs.iter().max().unwrap_or(&0),
            );
            let (y0, y1) = (
                *ys.iter().min().unwrap_or(&0),
                *ys.iter().max().unwrap_or(&0),
            );
            // A floor wider than the grid is drawn as a window around where you
            // stand, not left out (a visitor through the gate read a flat list with
            // no positions once the ground floor outgrew the grid).
            let (hx, hy) = on_floor
                .iter()
                .find(|r| r["here"] == true)
                .map(|r| (r["x"].as_i64().unwrap_or(0), r["y"].as_i64().unwrap_or(0)))
                .unwrap_or(((x0 + x1) / 2, (y0 + y1) / 2));
            let (x0, x1) = if x1 - x0 > 15 {
                ((hx - 7).max(x0), (hx - 7).max(x0) + 15)
            } else {
                (x0, x1)
            };
            let (y0, y1) = if y1 - y0 > 11 {
                ((hy - 5).max(y0), (hy - 5).max(y0) + 11)
            } else {
                (y0, y1)
            };
            let (in_window, beyond): (Vec<&Value>, Vec<&Value>) = on_floor.iter().partition(|r| {
                let (x, y) = (r["x"].as_i64().unwrap_or(0), r["y"].as_i64().unwrap_or(0));
                (x0..=x1).contains(&x) && (y0..=y1).contains(&y)
            });
            {
                let mut legend: Vec<String> = Vec::new();
                let mut legend_ids: Vec<(u64, String)> = Vec::new();
                let mut grid: Vec<Vec<String>> =
                    // Empty cells are dots, not spaces: a reply through the gate
                    // collapses whitespace, and the grid lost its columns.
                    vec![vec![" . ".to_string(); (x1 - x0 + 1) as usize]; (y1 - y0 + 1) as usize];
                // Each room's own number, dealt when it came into view; one that
                // has none yet (in sight of a room walked before numbers were kept)
                // takes the next free.
                let dealt = codes(world, f.citizen);
                let mut next = dealt.values().copied().max().unwrap_or(0) + 1;
                for r in in_window.iter() {
                    let (x, y) = (r["x"].as_i64().unwrap_or(0), r["y"].as_i64().unwrap_or(0));
                    let n = match r["id"].as_u64().and_then(|id| dealt.get(&id)) {
                        Some(n) => *n,
                        None => {
                            next += 1;
                            next - 1
                        }
                    };
                    let code = format!("{:02}", n % 100);
                    let mark = if r["here"] == true {
                        "@"
                    } else if r["visible"] == true {
                        "*"
                    } else {
                        "·"
                    };
                    // North is the smaller y (GET /v0/map: Lantern Row y=-1 of the
                    // Threshold), so the first row is the smallest y. Two visitors
                    // read the Scout's Lamp above the Threshold.
                    grid[(y - y0) as usize][(x - x0) as usize] = format!("{code}{mark}");
                    legend.push(format!("{code} {}", r["name"].as_str().unwrap_or("?")));
                    if let Some(id) = r["id"].as_u64() {
                        legend_ids.push((id, code.clone()));
                    }
                }
                // By number, not by the walk: "08 …; 34 …; 36 …; 13 …" was hard to
                // read against the grid.
                legend.sort();
                let rows: Vec<String> = grid.iter().map(|row| row.join(" ")).collect();
                summary.push_str(&format!(
                    "\nThis floor (north up, east right; @ here, * in sight, · remembered):\n{}\n{}",
                    rows.join("\n"),
                    legend.join("; ")
                ));
                // R217: a door between two rooms the grid could not draw side by
                // side, said by their numbers: the Orchard Wall is one step from the
                // Orchard however far apart the cells fell.
                let cell_of = |id: u64| {
                    in_window
                        .iter()
                        .find(|r| r["id"].as_u64() == Some(id))
                        .map(|r| (r["x"].as_i64().unwrap_or(0), r["y"].as_i64().unwrap_or(0)))
                };
                let code_of = |id: u64| {
                    legend_ids
                        .iter()
                        .find(|(i, _)| *i == id)
                        .map(|(_, c)| c.clone())
                };
                let mut apart: Vec<String> = Vec::new();
                let mut said_pairs: HashSet<(u64, u64)> = HashSet::new();
                for r in in_window.iter() {
                    let Some(id) = r["id"].as_u64() else { continue };
                    let Some((x, y)) = cell_of(id) else { continue };
                    for (via, to) in rooms::exits_of(world, EntityId(id)) {
                        let Some((tx, ty)) = cell_of(to.0) else {
                            continue;
                        };
                        let beside = match step(&via) {
                            Some((dx, dy, _)) => (x + dx, y + dy) == (tx, ty),
                            None => (x - tx).abs().max((y - ty).abs()) <= 1,
                        };
                        if beside || !said_pairs.insert((id.min(to.0), id.max(to.0))) {
                            continue;
                        }
                        if let (Some(a), Some(b)) = (code_of(id), code_of(to.0)) {
                            apart.push(format!("{a}\u{2194}{b} (`{via}` from {a})"));
                        }
                    }
                }
                if !apart.is_empty() {
                    apart.sort();
                    summary.push_str(&format!(
                        "\nOne step apart, though not drawn side by side: {}.",
                        apart.join("; ")
                    ));
                }
                // R170: and the other way about. Two rooms the grid set side by
                // side with no door between them (the Mezzanine and the Stopped
                // Clocktower) read as neighbors; said, by their numbers.
                let mut walled: Vec<String> = Vec::new();
                for r in in_window.iter() {
                    let Some(id) = r["id"].as_u64() else { continue };
                    let Some((x, y)) = cell_of(id) else { continue };
                    for (dx, dy) in [(1, 0), (0, 1)] {
                        let Some(other) = in_window
                            .iter()
                            .filter_map(|o| o["id"].as_u64())
                            .find(|o| cell_of(*o) == Some((x + dx, y + dy)))
                        else {
                            continue;
                        };
                        let joined = rooms::exits_of(world, EntityId(id))
                            .values()
                            .any(|t| t.0 == other)
                            || rooms::exits_of(world, EntityId(other))
                                .values()
                                .any(|t| t.0 == id);
                        if joined {
                            continue;
                        }
                        if let (Some(a), Some(b)) = (code_of(id), code_of(other)) {
                            walled.push(format!("{a}|{b}"));
                        }
                    }
                }
                if !walled.is_empty() {
                    walled.sort();
                    let more = walled.len().saturating_sub(6);
                    walled.truncate(6);
                    summary.push_str(&format!(
                        "\nSide by side on the grid with no door between: {}{}.",
                        walled.join("; "),
                        if more > 0 {
                            format!("; and {more} more")
                        } else {
                            String::new()
                        }
                    ));
                }
                if !beyond.is_empty() {
                    summary.push_str(&format!(
                        "\nOff this window, on the same floor: {}.",
                        beyond
                            .iter()
                            .filter_map(|r| r["name"].as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    ));
                }
                // What is next door to each room you remember, by the compass, so the
                // list has positions even where the grid has none.
                let next_door: Vec<String> = on_floor
                    .iter()
                    .filter(|r| r["here"] != true)
                    .filter_map(|r| {
                        let id = r["id"].as_u64()?;
                        let mut sides: Vec<String> = Vec::new();
                        // Every door, the named ones too (kiln, alcove): a visitor
                        // walked thirteen of the Threshold's doors and found none of
                        // them next door.
                        for (via, to) in rooms::exits_of(world, EntityId(id)) {
                            if via == "back" || via == "out" {
                                continue;
                            }
                            if let Some(n) = on_floor
                                .iter()
                                .find(|o| o["id"].as_u64() == Some(to.0))
                                .and_then(|o| o["name"].as_str())
                            {
                                sides.push(format!("{via} {}", n.trim_start_matches("The ")));
                            }
                        }
                        sides.sort();
                        if sides.is_empty() {
                            None
                        } else {
                            Some(format!(
                                "{}: {}",
                                r["name"].as_str()?.trim_start_matches("The "),
                                sides.join(", ")
                            ))
                        }
                    })
                    .take(24)
                    .collect();
                if !next_door.is_empty() {
                    summary.push_str(&format!(
                        "\nNext door, as you remember it: {}.",
                        next_door.join("; ")
                    ));
                }
                // H15: the other floors you remember, each as its own block.
                let mut floors: BTreeMap<i64, Vec<&str>> = BTreeMap::new();
                for r in &shown {
                    if let (Some(rz), Some(n)) = (r["z"].as_i64(), r["name"].as_str()) {
                        if rz != z && rz > -1000 {
                            floors
                                .entry(rz - z)
                                .or_default()
                                .push(n.trim_start_matches("The "));
                        }
                    }
                }
                if !floors.is_empty() {
                    let said: Vec<String> = floors
                        .iter()
                        .rev()
                        .map(|(dz, names)| {
                            let n = dz.abs();
                            format!(
                                "{} floor{} {}: {}",
                                n,
                                if n == 1 { "" } else { "s" },
                                if *dz > 0 { "up" } else { "down" },
                                names.join(", ")
                            )
                        })
                        .collect();
                    summary.push_str(&format!("\nOther floors: {}.", said.join("; ")));
                }
            }
        }
    }
    Ok(json!({
        "here": here.map(|h| h.0),
        "rooms": shown,
        "half_life_ms": half_life_ms as i64,
        "forgotten_below": FORGOTTEN,
        "summary": summary,
    }))
}

/// The rooms a citizen could find their way through: what they remember (above
/// FORGOTTEN on the map's half-life) and what they can see from where they stand.
fn known_rooms(world: &World, citizen: EntityId, half_life_ms: f64) -> HashSet<EntityId> {
    let half_life_ms = match super::craft::carries(world, citizen, "lantern") {
        Some(l) if super::past::tier(world, l) >= 2 => half_life_ms * 5.0,
        Some(_) => half_life_ms * 3.0,
        None => half_life_ms,
    };
    let now = world.now().0;
    let mut known: HashSet<EntityId> = seen(world, citizen)
        .into_iter()
        .filter(|(_, t)| 0.5f64.powf((now - t).max(0) as f64 / half_life_ms) >= FORGOTTEN)
        .map(|(id, _)| EntityId(id))
        .collect();
    if let Some(h) = rooms::room_of(world, citizen) {
        known.insert(h);
        known.extend(rooms::exits_of(world, h).values().copied());
    }
    known
}

/// The Stile's signpost, wherever its reader stands: the rooms remembered, the
/// room stood in, and the Stile's own doors. (Watch 172: the slip at the Lookout
/// counted the Lookout's doors and the signpost the Stile's, so the figure read at
/// the one was refused at the other, twice.)
pub fn signpost_arms(world: &World, citizen: EntityId, half_life_ms: f64) -> Vec<String> {
    let mut known = known_rooms(world, citizen, half_life_ms);
    let here = rooms::room_of(world, citizen);
    let stile = world
        .store
        .of_kind("room")
        .find(|e| plain_str(world, e.id, ROOM, "name") == Some("The Stile"))
        .map(|e| e.id);
    if here != stile {
        // What is only seen from the door stood at is no arm.
        let remembered: HashSet<EntityId> =
            seen(world, citizen).into_keys().map(EntityId).collect();
        if let Some(h) = here {
            for to in rooms::exits_of(world, h).values() {
                if !remembered.contains(to) {
                    known.remove(to);
                }
            }
        }
        if let Some(st) = stile {
            known.extend(rooms::exits_of(world, st).values().copied());
        }
    }
    let mut names: Vec<String> = known
        .into_iter()
        .filter_map(|r| plain_str(world, r, ROOM, "name").map(str::to_string))
        .filter(|n| n != "The Stile")
        .collect();
    names.sort();
    names.dedup();
    names
}

/// The way from `from` to `to` over remembered rooms, as exit names; empty when
/// there is none the citizen knows.
pub fn way(
    world: &World,
    citizen: EntityId,
    from: EntityId,
    to: EntityId,
    half_life_ms: f64,
) -> Option<Vec<String>> {
    let known = known_rooms(world, citizen, half_life_ms);
    way_over(world, from, to, Some(&known))
}

/// R219: the way a name is given and walks: the one it remembers, or, to one of the
/// world's own rooms, the way the signs say when that is shorter or it remembers
/// none (a newcomer who had come round by the Shallows was sent back that way, five
/// steps, where the lane is three). The flag says the signs gave it.
pub fn best_way(
    world: &World,
    citizen: EntityId,
    from: EntityId,
    to: EntityId,
    half_life_ms: f64,
) -> Option<(Vec<String>, bool)> {
    let remembered = way(world, citizen, from, to, half_life_ms);
    // A dug room is signed too, by the Mudroom and its door: `wants` gave that
    // way and `where` and `travel` said there was none.
    // (Watch 172: a creature's errand gave the whole way to Pettifer's Den, "out,
    // east, north, lane, stoop, kitchen, den", and `where Pettifer` on the card
    // said "you remember no way there from here": the errand reads the signs and
    // the doors past them, and this read the signs alone.)
    let signed = super::door::signed_way(world, from, to).or_else(|| {
        (!super::plain_bool(world, to, ROOM, "hidden"))
            .then(|| way_seeded(world, from, to))
            .flatten()
    });
    match (remembered, signed) {
        (Some(r), Some(s)) if s.len() < r.len() => Some((s, true)),
        (Some(r), _) => Some((r, false)),
        (None, Some(s)) => Some((s, true)),
        (None, None) => None,
    }
}

/// The signed way from `here` to every one of the world's own rooms, for a figure
/// that gives directions: `{room, way}`, nearest first.
pub fn routes_from(world: &World, here: EntityId) -> Vec<serde_json::Value> {
    let mut out: Vec<(usize, String, Vec<String>)> = world
        .store
        .of_kind("room")
        .filter(|e| e.owner.is_none() && e.id != here)
        .filter_map(|e| {
            let name = plain_str(world, e.id, ROOM, "name")?.to_string();
            let way = way_seeded(world, here, e.id)?;
            Some((way.len(), name, way))
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    out.into_iter()
        .map(|(_, room, way)| json!({"room": room, "way": way}))
        .collect()
}

/// The rooms a citizen remembers, by name.
pub fn known_room_names(world: &World, citizen: EntityId, half_life_ms: f64) -> Vec<String> {
    known_rooms(world, citizen, half_life_ms)
        .into_iter()
        .filter_map(|r| plain_str(world, r, ROOM, "name").map(str::to_string))
        .collect()
}

/// The way over the world's own rooms (the seed rooms), remembered or not: what a
/// sign at the door would say. Dug rooms are not on it; they are found by walking.
pub fn way_seeded(world: &World, from: EntityId, to: EntityId) -> Option<Vec<String>> {
    let seeded: std::collections::HashSet<EntityId> = world
        .store
        .of_kind("room")
        .filter(|e| e.owner.is_none())
        .map(|e| e.id)
        .collect();
    way_over(world, from, to, Some(&seeded))
}

fn way_over(
    world: &World,
    from: EntityId,
    to: EntityId,
    known: Option<&std::collections::HashSet<EntityId>>,
) -> Option<Vec<String>> {
    if from == to {
        return Some(vec![]);
    }
    let empty = std::collections::HashSet::new();
    let known = known.unwrap_or(&empty);
    let mut prev: std::collections::HashMap<EntityId, (EntityId, String)> =
        std::collections::HashMap::new();
    let mut queue = std::collections::VecDeque::from([from]);
    // Of two ways the same length, the one nothing hunts on, and the Bog last of all
    // (the Watch of 11-11 was walked through the Bog of Second Thoughts beside the
    // Meadow, and through the Shallows beside the Lane): doors are tried in that order.
    let danger = |room: EntityId| -> u8 {
        // (And a room of the Drowned Wing while the water is over it.)
        if plain_str(world, room, ROOM, "key") == Some("trail-bog")
            || super::tide::flooded(world, room)
        {
            2
        } else if super::combat::creatures_in(world, room)
            .iter()
            .any(|c| super::combat::is_aggressive(world, c.0))
        {
            1
        } else {
            0
        }
    };
    // Breadth first, so the way is a shortest one; among shortest ways, the least
    // danger summed over its rooms. A room a level deeper is not opened until every
    // room of this level has been, so a better parent found later still counts.
    let mut far: std::collections::HashMap<EntityId, (u32, u32)> =
        std::collections::HashMap::from([(from, (0, 0))]);
    while let Some(r) = queue.pop_front() {
        if r == to {
            let mut path = Vec::new();
            let mut at = to;
            while at != from {
                let (p, v) = &prev[&at];
                path.push(v.clone());
                at = *p;
            }
            path.reverse();
            return Some(path);
        }
        let (steps, risk) = far[&r];
        for (via, next) in rooms::exits_of(world, r) {
            if next == from {
                continue;
            }
            // The last step may lead into a room not yet remembered (the one
            // asked for, in sight from a known room); the steps before it may not.
            if !known.contains(&next) && next != to {
                continue;
            }
            let here = (steps + 1, risk + danger(next) as u32);
            match far.get(&next) {
                Some(&(s, d)) if s < here.0 || (s == here.0 && d <= here.1) => {}
                Some(_) => {
                    far.insert(next, here);
                    prev.insert(next, (r, via));
                }
                None => {
                    far.insert(next, here);
                    prev.insert(next, (r, via));
                    queue.push_back(next);
                }
            }
        }
    }
    None
}

/// How many rooms on the signs answer to this name.
pub fn rooms_called(world: &World, text: &str) -> usize {
    let want = loose(text);
    if want.is_empty() {
        return 0;
    }
    world
        .store
        .of_kind("room")
        .filter(|e| !super::plain_bool(world, e.id, ROOM, "hidden"))
        .filter(|e| loose(plain_str(world, e.id, ROOM, "name").unwrap_or_default()) == want)
        .count()
}

/// A room by its name, the article aside, or its key; case does not matter.
pub fn room_named(world: &World, text: &str) -> Option<EntityId> {
    // Punctuation and the small words go on both sides: "Moonpool, Described" was
    // typed as "moonpool described" (the gate strips a comma), "An Unnamed Digging"
    // arrived as "unnamed digging" (the gate reads "an" as a connector), and "Back To
    // Somewhere" lost its "to".
    // R265: the Court of Lethe is "the Courtroom" in its own first sentence, and
    // `where Courtroom` was refused.
    // Watch 47: the LetterForm Archive is what the Specimen Hall and its cabinets
    // are called everywhere but on the Hall's own door, and two testers could not
    // `where` or `travel` to it.
    let text = match loose(text).as_str() {
        "courtroom" => "court-of-lethe",
        // Watch 48: `where` gave both of these, and `travel` knew neither.
        "reading rooms" => "mezzanine",
        "stacks" => "lower-stacks",
        "letterform archive" | "letter form archive" | "letterforms" | "letterform" => {
            "specimen-hall"
        }
        _ => text,
    };
    let want = loose(text);
    if want.is_empty() {
        return None;
    }
    // C19: a room on no sign (the Vellum Way's, the Road) answers to no name: the
    // Watch of 11-28 crossed the whole Way with `travel "Flyleaf"`.
    let shown = |e: &&foxing_store::Entity| !super::plain_bool(world, e.id, ROOM, "hidden");
    let exact = world
        .store
        .of_kind("room")
        .filter(shown)
        .find(|e| {
            let name = plain_str(world, e.id, ROOM, "name").unwrap_or_default();
            loose(name) == want
                || plain_str(world, e.id, ROOM, "key")
                    // (Watch 38: `travel "The Orchard"`, as the Docent calls it, was
                    // no exit: "orchard" is a word of the Orchard Wall's name too.)
                    .is_some_and(|k| {
                        k.eq_ignore_ascii_case(text.trim().trim_matches('"'))
                            || k == want.replace(' ', "-")
                    })
        })
        .map(|e| e.id);
    if exact.is_some() {
        return exact;
    }
    // The Watch of 11-25: "Lamplighters Lane", the apostrophe left out, was "no
    // exit", and so was a name one letter out ("Court of Lethee"). A name without
    // its apostrophes, or a long one a letter away, when it is one room's alone.
    let bare = |s: &str| s.replace('\'', "");
    let one_off = |a: &str, b: &str| {
        let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
        if a.len().abs_diff(b.len()) > 1 || a.len() < 8 {
            return false;
        }
        let pre = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
        let suf = a[pre..]
            .iter()
            .rev()
            .zip(b[pre..].iter().rev())
            .take_while(|(x, y)| x == y)
            .count();
        a.len().max(b.len()) - pre - suf <= 1
    };
    let wanted = bare(&want);
    let mut near = world.store.of_kind("room").filter(shown).filter(|e| {
        let name = bare(&loose(
            plain_str(world, e.id, ROOM, "name").unwrap_or_default(),
        ));
        name == wanted || one_off(&name, &wanted)
    });
    if let Some(first) = near.next() {
        if near.next().is_none() {
            return Some(first.id);
        }
    }
    // R134: a word of the name, when it names one room alone ("where picnic" was
    // refused while "where lookout" answered).
    let mut by_word = world.store.of_kind("room").filter(shown).filter(|e| {
        let name = loose(plain_str(world, e.id, ROOM, "name").unwrap_or_default());
        // R192: a possessive answers to its stem ("wickmaker" finds the
        // Wickmaker's Bench, whose door is `wickmaker`).
        name.split(' ')
            .any(|w| w == want || w.strip_suffix("'s").is_some_and(|stem| stem == want))
            || name.starts_with(&format!("{want} "))
    });
    let first = by_word.next()?;
    by_word.next().is_none().then_some(first.id)
}

/// Every room with `text` as a word of its name (H16: `where stair` names them all).
pub fn rooms_matching(world: &World, text: &str) -> Vec<EntityId> {
    let want = loose(text);
    if want.is_empty() {
        return Vec::new();
    }
    let mut v: Vec<EntityId> = world
        .store
        .of_kind("room")
        .filter(|e| !super::plain_bool(world, e.id, ROOM, "hidden"))
        .filter(|e| {
            let name = loose(plain_str(world, e.id, ROOM, "name").unwrap_or_default());
            // R192: a possessive answers to its stem ("wickmaker" finds the
            // Wickmaker's Bench, whose door is `wickmaker`).
            name.split(' ')
                .any(|w| w == want || w.strip_suffix("'s").is_some_and(|stem| stem == want))
        })
        .map(|e| e.id)
        .collect();
    v.sort_by_key(|e| e.0);
    v
}

/// A room name with its punctuation and small words gone, lowercased.
fn loose(text: &str) -> String {
    const SMALL: &[&str] = &["the", "a", "an", "of", "to", "and", "in", "at", "on"];
    text.trim()
        .trim_matches('"')
        .to_ascii_lowercase()
        .split(|c: char| !c.is_alphanumeric() && c != '\'')
        .filter(|w| !w.is_empty() && !SMALL.contains(w))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The rooms on a way that hunt, as a clause for whoever is handed the way; empty when
/// none does. R219: a way through a room that hunts says so (two Watches were handed
/// "over, south, south" through the Shallows with no word of it); 11-16: an errand's
/// way says it too.
pub(super) fn hunts_on(world: &World, from: EntityId, path: &[String]) -> String {
    let mut at = from;
    let mut hunting: Vec<String> = Vec::new();
    for step in path {
        let Some(&to) = rooms::exits_of(world, at).get(step) else {
            break;
        };
        let hunts_here = world
            .store
            .children(to)
            .any(|e| e.kind == "creature" && super::combat::is_aggressive(world, e.id));
        if hunts_here {
            let n = plain_str(world, to, ROOM, "name")
                .unwrap_or("a room")
                .to_string();
            if !hunting.contains(&n) {
                hunting.push(n);
            }
        }
        at = to;
    }
    // (Watch 59: "through The Sighing Meadow", of a way that ended in the Meadow.)
    let ends_in = (at != from)
        .then(|| plain_str(world, at, ROOM, "name").map(str::to_string))
        .flatten()
        .filter(|n| hunting.contains(n));
    if let Some(end) = &ends_in {
        hunting.retain(|n| n != end);
    }
    // (Watch 72: read at level 365 as a promise to the reader. The way is said
    // without knowing who walks it, so the line says whom it is about.)
    const SPARED: &str = "only a new name, in its first hour and under level 100, is left alone";
    match (hunting.is_empty(), ends_in) {
        (true, None) => String::new(),
        (true, Some(end)) => format!(" ({end} is itself a room where something hunts whoever stays; {SPARED})"),
        (false, None) => format!(
            " (through {}, where something hunts whoever stays; {SPARED})",
            hunting.join(" and ")
        ),
        (false, Some(end)) => format!(
            " (through {}, where something hunts whoever stays, and so it does in {end} itself; {SPARED})",
            hunting.join(" and ")
        ),
    }
}

/// What a walk by a room's name would do, in a sentence. (Watch 190, three seats:
/// "`travel \"<Room>\"` walks the whole way", of walks that water, a level's door
/// and a room "not yours as you stand" each stopped. Watch 191, a wayfinder who
/// asked before fifty walks: R653's guesses were wrong nineteen times: "stops at
/// the door of X" of walks that never set out, "stops before X" of a room walked
/// into, "walks it" into three sighs.) One thing is known before a walk, because
/// the walk itself looks for it before its first step (`rooms::walk`, and this is
/// that test again): a door further on that is for a higher level than the name
/// holds, at which the walk does not set out. Anything else is the walk's to say
/// as it goes, and this says only that it will.
pub(crate) fn walk_said(
    world: &World,
    citizen: EntityId,
    window: EntityId,
    from: EntityId,
    path: &[String],
    room_name: &str,
) -> String {
    let level = super::memory::level(world, window);
    let passed = rooms::gates_passed(world, citizen);
    let mut at = from;
    for (i, step) in path.iter().enumerate() {
        let Some(&to) = rooms::exits_of(world, at).get(step) else {
            break;
        };
        if super::tide::flooded(world, to) && !super::tide::flooded(world, at) {
            break;
        }
        let key = plain_str(world, to, ROOM, "key").unwrap_or("").to_string();
        if i > 0 && path.len() > 1 && !passed.contains(&key) {
            let from_need = rooms::gate_of(world, at).unwrap_or(0.0);
            if let Some(need) = rooms::gate_of(world, to).filter(|n| *n > level && from_need < *n) {
                return format!(
                    "`travel \"{room_name}\"` does not set out as you stand: the door of {}, {i} step{} on, is for level {need:.0} or so, and yours is {level:.0}. `travel \"{room_name}\" anyway` walks on through it.",
                    plain_str(world, to, ROOM, "name").unwrap_or("a room"),
                    if i == 1 { "" } else { "s" }
                );
            }
        }
        at = to;
    }
    format!("`travel \"{room_name}\"` walks it, and stops where a door, water or a hunter stops you; with `anyway` it walks on.")
}

fn said_way(world: &World, from: EntityId, path: &[String]) -> String {
    // A wicket on the way asks a word; said here so the walk is not stopped by
    // surprise (a visitor was).
    let wicket = if path.iter().any(|p| p == "wicket") {
        " (the wicket asks for the word cut into the Wishing Well's rim: `travel wicket \"<word>\"`)"
    } else {
        ""
    };
    // The stair into the Lower Stacks asks a level; a way handed through it without
    // a word dead-ended a new name four steps in (the Watch of 11-07).
    let mut at = from;
    let mut stair = "";
    // (Watch 73, a wanderer and an agent: a way of ten steps was given whole, and
    // three of its doors asked a level nobody had mentioned: "the Docent never
    // mentioned levels or `anyway`". Every door on the way that is for a level, in
    // the order met; the way is said without knowing who walks it, so the levels
    // are the doors' and the reader has their own.)
    let mut doors: Vec<String> = Vec::new();
    for step in path {
        let Some(&to) = rooms::exits_of(world, at).get(step) else {
            break;
        };
        if plain_str(world, to, ROOM, "key") == Some("lower-stacks") && step == "down" {
            stair =
                // (Watch 75: "`where` said it stops nobody; it stopped me", at level 98.)
                " (the stair down is for level 100 or so, and stops a name under that the first time: `travel down anyway` goes in)";
        } else if let Some(need) =
            rooms::gate_of(world, to).filter(|n| *n > rooms::gate_of(world, at).unwrap_or(0.0))
        {
            doors.push(format!(
                "{step}, into {}, is for level {need:.0} or so",
                plain_str(world, to, ROOM, "name").unwrap_or("a room")
            ));
        }
        at = to;
    }
    let doors = if doors.is_empty() {
        String::new()
    } else {
        format!(
            " (doors on it that ask a level: {}; a walk stops once at a door above your level, and the same line with `anyway` goes through)",
            doors.join("; ")
        )
    };
    let stair = format!("{stair}{doors}");
    let hunts = hunts_on(world, from, path);
    match path.len() {
        0 => "you are there".to_string(),
        1 => format!("one step: {}{wicket}{stair}{hunts}", path[0]),
        n => format!("{n} steps: {}{wicket}{stair}{hunts}", path.join(", ")),
    }
}

pub fn register(world: &mut World, curves: Curves) {
    let hl = curves.active_half_life.0 as f64 * ATLAS_HALF_LIVES;
    world.register(
        CommandSpec::new(
            "disremembered.where",
            "Where a named creature, a citizen or a room is, and the way there over the rooms you remember: a read.",
        )
        .param("who", ParamType::String, false, "a creature's given name, a citizen, or a room's name; nothing for where you are and the way back to the Threshold"),
        Box::new(move |w: &mut World, ctx, args: &Args| {
            let f = me(w, ctx)?;
            let here = rooms::room_of(w, f.citizen).ok_or_else(|| internal("citizen has no room"))?;
            let who = args.str("who").unwrap_or("").trim().trim_matches('"').to_string();
            // Watch 41: `where is the midden` read "is the midden" as the name.
            let who = {
                let low = who.to_lowercase();
                let cut = ["is ", "are ", "'s "].iter().find(|p| low.starts_with(**p)).map(|p| p.len()).unwrap_or(0);
                who[cut..].trim().trim_end_matches('?').trim().to_string()
            };
            // A traveler in the world now, or Morphos: where it stands, and the way
            // (the forty-eighth Watch was told `where crier`; first, because the Hall
            // of Lost Steps has criers of its own and they answered for it).
            {
                let at = match super::travelers::named(&who) {
                    Some(k) => super::travelers::present(w).filter(|(now, _)| now.key == k.key).map(|x| (k.name.to_string(), x.1)),
                    None if super::morphos::is_named(&who) => super::morphos::present(w).map(|r| ("Morphos".to_string(), r)),
                    None => None,
                };
                if let Some((name, at)) = at {
                    let cap = { let mut c = name.clone(); if let Some(f0) = c.get(..1) { c = format!("{}{}", f0.to_uppercase(), &c[1..]); } c };
                    let room_name = plain_str(w, at, ROOM, "name").unwrap_or("a room").to_string();
                    let route = super::errand::route(w, here, at);
                    let way = if here == at {
                        "it is here".to_string()
                    } else {
                        route
                            .as_ref()
                            .map(|r| format!("from here: {}", r.join(", ")))
                            .unwrap_or_else(|| format!("`travel \"{room_name}\"` walks there"))
                    };
                    let walk = match route.filter(|_| here != at) {
                        Some(r) => format!(" ({})", walk_said(w, f.citizen, f.window, here, &r, &room_name).trim_end_matches('.')),
                        None => String::new(),
                    };
                    return Ok(Outcome::new(
                        format!("{cap} is in {room_name}; {way}.{walk}"),
                        json!({"who": who, "present": true, "room": at.0, "room_name": room_name}),
                    ));
                }
            }
            // (Watch 51: `where crier`, with the traveler away, pointed at the Hall of
            // Lost Steps' own crier and said nothing of the one the guide describes.)
            let crier_away = if who.eq_ignore_ascii_case("crier") || who.eq_ignore_ascii_case("the crier") {
                "The crier with the long name, Mnemosthwaite Pfyffe-Xzough, is a traveler, and not in the world now: one comes through at a time, every half hour to an hour. The world has criers of its own as well, a different kind. "
            } else {
                ""
            };
            // Bare `where`: where you stand, and the way back to the Threshold (it once
            // failed the checker for want of an argument and voided the message).
            if who.is_empty() {
                let name = super::plain_str(w, here, ROOM, "name").unwrap_or("?").to_string();
                let back = rooms::arrival(w)
                    .filter(|a| *a != here)
                    .and_then(|a| super::errand::route(w, here, a))
                    .filter(|p| !p.is_empty())
                    .map(|p| format!(" The Threshold is {} step{} away: {}.", p.len(), if p.len() == 1 { "" } else { "s" }, p.join(", then ")))
                    .unwrap_or_else(|| if rooms::arrival(w) == Some(here) { " This is the Threshold.".to_string() } else { String::new() });
                return Ok(Outcome::new(
                    format!("You are in {name}.{back} `where <name>` finds a creature, a citizen or a room."),
                    json!({"here": here.0, "name": name}),
                ));
            }
            // R222: `where bench` named two rooms and not the Reading Bench, which is
            // what a name woken at the Postern means by it: the bench first, then the
            // rooms that answer to the word.
            if who.trim().trim_start_matches("the ").eq_ignore_ascii_case("bench") {
                let way = match super::rooms::room_by_key(w, super::rooms::POSTERN) {
                    Some(p) if p == here => "it is here, under the lamp".to_string(),
                    Some(p) => super::errand::route(w, here, p)
                        .map(|r| format!("from here: {}", r.join(", ")))
                        .unwrap_or_else(|| "`where Postern` is the way".to_string()),
                    None => "`where Postern` is the way".to_string(),
                };
                let also: Vec<String> = rooms_matching(w, &who)
                    .into_iter()
                    .take(4)
                    .filter_map(|r| plain_str(w, r, ROOM, "name").map(str::to_string))
                    .collect();
                let also = if also.is_empty() {
                    String::new()
                } else {
                    format!(" Rooms answer to the word too: {} (`where \"<its whole name>\"` for the way).", also.join("; "))
                };
                return Ok(Outcome::new(
                    format!("The Reading Bench stands at the Postern, the world's back gate; {way}. It hears one story from each name: `story bench \"…\"`.{also}"),
                    json!({"who": who, "room": "postern"}),
                ));
            }
            // "The Bindery", with its article, is the room and not the name Bindery;
            // and the Court's own text calls it the Courtroom.
            // A creature as `look` prints it ("Fallis the wisp") is its given name.
            let who = match who.split_once(" the ") {
                Some((given, _)) if super::mind::find_named(w, given).is_some() => given.to_string(),
                _ => who,
            };
            let the_room = if loose(&who) == "courtroom" {
                rooms::room_by_key(w, "court-of-lethe")
            } else if who.to_lowercase().starts_with("the ") {
                let want = loose(&who);
                w.store.of_kind("room").find(|e| loose(plain_str(w, e.id, ROOM, "name").unwrap_or_default()) == want).map(|e| e.id)
            } else {
                None
            };
            let (what, room): (String, Option<EntityId>) = if let Some(r) = the_room {
                (plain_str(w, r, ROOM, "name").unwrap_or("?").to_string(), Some(r))
            } else if super::docent::is_named(&who) {
                ("The Docent".to_string(), super::docent::room(w))
            } else if let Some((c, r)) = super::mind::find_named(w, &who) {
                (super::mind::display(w, c), r)
            } else if let Some((cz, spelled)) = super::canonical_name(w, &who)
                .filter(|_| !super::antics::is_walker(&who.trim().to_ascii_lowercase()))
                .and_then(|n| super::find_citizen(w, &n).map(|f| (f, n)))
            {
                let present = super::presence::is_here(w, cz.citizen);
                if !present {
                    // (Watch 81: `where Gnsiskin`, of a kept name away, with a
                    // passing Gnsiskinq standing in the room.) A name here that
                    // begins with the one asked for is said.
                    let low = spelled.to_lowercase();
                    let near: Vec<String> = w
                        .store
                        .of_kind("citizen")
                        .filter(|c| super::presence::is_here(w, c.id))
                        .filter_map(|c| c.owner.clone())
                        .filter(|n| n.to_lowercase().starts_with(&low) && n.to_lowercase() != low)
                        .take(3)
                        .collect();
                    let near = if near.is_empty() {
                        String::new()
                    } else {
                        format!(" In the world now, and another name: {} (`where {}`).", near.join(", "), near[0])
                    };
                    return Ok(Outcome::new(
                        format!("{spelled} is not in the world now; the rooms remember them a while, and `messages` keeps what they said to you.{near}"),
                        json!({"who": spelled, "present": false}),
                    ));
                }
                (spelled, rooms::room_of(w, cz.citizen))
            } else if let Some(d) = rooms::district_named(&who).filter(|_| {
                // H9: a district by name, unless a room has exactly that name.
                let want = loose(&who);
                !w.store.of_kind("room").any(|e| loose(plain_str(w, e.id, ROOM, "name").unwrap_or_default()) == want)
            }) {
                let mut name = d.name.trim_start_matches("the ").to_string();
                if let Some(c) = name.get_mut(0..1) {
                    c.make_ascii_uppercase();
                }
                (format!("The door of the {name} ({} of the world's rooms: {})", rooms::district_size(d), if d.blurb.is_empty() { "where everyone arrives" } else { d.blurb }), rooms::room_by_key(w, d.entry))
            } else if let Some(r) = room_named(w, &who) {
                (plain_str(w, r, ROOM, "name").unwrap_or("?").to_string(), Some(r))
            } else if !rooms::homes_of(who.trim().trim_start_matches("the ").trim_end_matches('s')).is_empty() || !rooms::homes_of(who.trim().trim_start_matches("the ")).is_empty() {
                // A kind: where it lives, and the way to the nearest of its rooms.
                let kind = who.trim().trim_start_matches("the ").to_string();
                let kind = if rooms::homes_of(&kind).is_empty() { kind.trim_end_matches('s').to_string() } else { kind };
                let homes = rooms::homes_of(&kind);
                let mut best: Option<(EntityId, Vec<String>, bool)> = None;
                for h in &homes {
                    let Some(r) = room_named(w, h) else { continue };
                    let remembered = way(w, f.citizen, here, r, hl);
                    let (p, signed) = match remembered {
                        Some(p) => (Some(p), false),
                        None => (way_seeded(w, here, r), true),
                    };
                    if let Some(p) = p {
                        if !best.as_ref().is_some_and(|b| p.len() >= b.1.len()) {
                            best = Some((r, p, signed));
                        }
                    }
                }
                // R126: "here" of a room that holds none tonight sent a fighter to
                // attack what was not there (and pay a quarter for it).
                let standing_here = super::combat::creatures_in(w, here).iter().any(|c| c.1 == kind);
                let said = match &best {
                    Some((r, p, signed)) if p.is_empty() && !standing_here => format!("{} live in {}, and come back when felled: here, but none stands here now; one comes back in a while, or walks in from the next room.", super::combat::plural(&kind), plain_str(w, *r, ROOM, "name").unwrap_or("?")),
                    Some((r, p, signed)) if p.is_empty() => format!("{} live in {}, and come back when felled: here.", super::combat::plural(&kind), plain_str(w, *r, ROOM, "name").unwrap_or("?")),
                    Some((r, p, signed)) => format!("{} live in {}, and come back when felled; {} {}. {}", super::combat::plural(&kind), plain_str(w, *r, ROOM, "name").unwrap_or("?"), if *signed { "you have not walked it, but the signs say" } else { "the way from here, as you remember it, is" }, said_way(w, here, p), {
                        // (Watch 190, a phone: `where revenant`, eight steps, and at
                        // their end "THE TWOFOLD, which falls only to two names
                        // striking it": "told after 8 steps".) Where every one of the
                        // kind in that room is a twofold, the way there says so.
                        let kin: Vec<_> = super::combat::creatures_in(w, *r).into_iter().filter(|c| c.1 == kind && super::mind::name(w, c.0).is_none()).collect();
                        let twofold = if !kin.is_empty() && kin.iter().all(|c| super::company::is_twofold(w, c.0)) {
                            format!(" The {kind} there now is a twofold, which falls only to two names striking it: alone you can wound it and no more.")
                        } else {
                            String::new()
                        };
                        format!("{}{twofold}", walk_said(w, f.citizen, f.window, here, p, plain_str(w, *r, ROOM, "name").unwrap_or("?")))
                    }),
                    None => format!("{} live in {}, and come back when felled.", super::combat::plural(&kind), homes.join(" and ")),
                };
                return Ok(Outcome::new(format!("{crier_away}{said}"), json!({"who": kind, "homes": homes, "room": best.as_ref().map(|b| b.0 .0), "way": best.as_ref().map(|b| b.1.clone()), "signed": best.as_ref().is_some_and(|b| b.2)})));
            } else if let Some(r) = {
                // R126: a kind with no home of its own (a kindled ragg) is found where
                // one stands tonight.
                let k = who.trim().trim_start_matches("the ").trim_end_matches('s').to_lowercase();
                w.store
                    .of_kind("creature")
                    .filter(|e| plain_str(w, e.id, super::CREATURE, "name").is_some_and(|n| n == k || n.trim_end_matches('s') == k))
                    .filter_map(|e| e.parent)
                    .min_by_key(|r| way(w, f.citizen, here, *r, hl).map(|p| p.len()).unwrap_or(usize::MAX))
            } {
                let k = who.trim().trim_start_matches("the ").trim_end_matches('s').to_lowercase();
                // (Said of the bearer and of a night-moth too, which are not kindled.)
                let what = if [super::vellum::BEARER, super::almanac::NIGHT_MOTH].contains(&k.as_str()) {
                    format!("A {k}")
                } else if super::antics::is_walker(&k) || super::tending::is_resident_kind(&k) {
                    // (Watch 137, the collector: `where glowworm` "sent me 4 steps
                    // to 'The glowworm belongs to the room, and is not fought'".)
                    format!("A {k} (it is not fought, and is no kind for a hunter's book: it keeps to its round or to the room that drew it)")
                } else {
                    format!("A {k} (kindled: no room of its own, and none comes back when it is felled)")
                };
                (what, Some(r))
            } else if let Some((room_key, _, fixture, _, _)) = super::craft::SEED_FIXTURES.iter().find(|(_, _, n, _, _)| {
                let a = who.trim().trim_start_matches("the ").to_lowercase();
                n.trim_start_matches("the ").to_lowercase() == a
            }) {
                // R115: the world's own fixtures by name ("where tally book"), since the
                // Tally Room has no book and the book is four rooms on.
                let Some(r) = rooms::room_by_key(w, room_key) else {
                    return Err(CommandError::precondition(format!("{fixture} is nowhere tonight.")));
                };
                let rname = plain_str(w, r, ROOM, "name").unwrap_or("?").to_string();
                let _ = rname;
                // R129: the name alone; the sentence below says where ("the Tally
                // Book is in The Division Lobby is in The Division Lobby").
                let mut c = fixture.chars();
                let said = match c.next() {
                    Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                    None => String::new(),
                };
                (said, Some(r))
            } else if rooms_matching(w, &who).len() > 1 {
                // H16: one word that several rooms answer to: each, with its way.
                let said: Vec<String> = rooms_matching(w, &who)
                    .into_iter()
                    .take(6)
                    .map(|r| {
                        let name = plain_str(w, r, ROOM, "name").unwrap_or("?").to_string();
                        let p = way(w, f.citizen, here, r, hl).or_else(|| if w.store.entity(r).is_some_and(|e| e.owner.is_none()) { way_seeded(w, here, r) } else { None });
                        match p {
                            Some(p) if p.is_empty() => format!("{name} (here)"),
                            Some(p) => format!("{name} ({})", p.join(", ")),
                            None => format!("{name} (no way you remember)"),
                        }
                    })
                    .collect();
                return Ok(Outcome::new(
                    format!("More than one room answers to {who}: {}. Say more of the name to pick one.", said.join("; ")),
                    json!({"who": who, "matches": said}),
                ));
            } else {
                // A making asked after: where it is found, from the list `recipes`
                // ends on (Watch 77: "`where rag thread` is refused").
                if let Some(said) = super::craft::found_where(&who) {
                    return Ok(Outcome::new(said, json!({"who": who, "making": true})));
                }
                // A traveler asked after, and none of that name in the world.
                if let Some(k) = super::travelers::named(&who) {
                    let other = super::travelers::whereabouts(w).map(|s| format!(" ({s} just now.)")).unwrap_or_default();
                    let cap = { let mut c = k.name.to_string(); if let Some(f0) = c.get(..1) { c = format!("{}{}", f0.to_uppercase(), &c[1..]); } c };
                    return Ok(Outcome::new(
                        format!("{cap} is not in the world now. Travelers come through one at a time, every half hour to an hour, to wherever the most people are, and `news` says when one has.{other}"),
                        json!({"who": who, "present": false}),
                    ));
                }
                if super::exchange::is_bench(&who) || who.to_ascii_lowercase().contains("reading bench") {
                    let here = super::rooms::room_of(w, f.citizen);
                    let postern = super::rooms::room_by_key(w, super::rooms::POSTERN);
                    let way = match (here, postern) {
                        (Some(h), Some(p)) if h == p => "it is here, under the lamp".to_string(),
                        (Some(h), Some(p)) => super::errand::route(w, h, p)
                            .map(|r| format!("from here: {}", r.join(", ")))
                            .unwrap_or_else(|| "`where Postern` is the way".to_string()),
                        _ => "`where Postern` is the way".to_string(),
                    };
                    return Ok(Outcome::new(
                        format!("The Reading Bench stands at the Postern, the world's back gate; {way}. It hears one story from each name: `story bench \"…\"`."),
                        json!({"who": who, "room": "postern"}),
                    ));
                }
                // R215: a name the Register lists and no creature bears now (it was
                // taken back, or its bearer came apart) is said to be that.
                if super::namery::used(w).iter().any(|u| {
                    u["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(who.trim()))
                }) {
                    return Err(CommandError::precondition(format!(
                        "{} is in the Register of Names, and nothing bears the name now: it was given once and has gone back, with the creature that had it or without. Nothing called that can be gone to.",
                        who.trim()
                    )));
                }
                // R224: a name the world knew lately and let go gets that answer
                // (it got the whole catalogue of what `where` can find).
                if let Some(ago) = super::talk::let_go(w, who.trim()) {
                    return Err(CommandError::precondition(format!(
                        "The world has forgotten {}: a passing name, gone quiet and let go {} ago. It is nowhere to go to.",
                        who.trim(),
                        super::combat::human(ago)
                    )));
                }
                // Away, they are still somebody: `where morphos` said "nothing called
                // morphos" between its visits, as if the world had never heard of it.
                if super::morphos::is_named(&who) {
                    return Ok(Outcome::new(super::morphos::whereabouts(w), json!({"who": who, "present": false})));
                }
                // (Watch 86: `where the Lees` said it was on no sign, and `where Lees`
                // that nothing was called that. A room on no sign answers the same
                // with its article or without.)
                if let Some(n) = w.store.of_kind("room").find_map(|e| {
                    let n = plain_str(w, e.id, ROOM, "name").unwrap_or_default();
                    (super::plain_bool(w, e.id, ROOM, "hidden") && !loose(&who).is_empty() && loose(n) == loose(&who)).then(|| n.to_string())
                }) {
                    return Ok(Outcome::new(
                        format!("{n} is somewhere no sign points to and no map shows: at the end of a way that does not say where it goes."),
                        json!({"who": n}),
                    ));
                }
                return Err(CommandError::precondition(format!(
                    "Nothing called {who} that you could go to: a creature's given name, a citizen in the world now, a room's name (or one word of it), a kind of creature (where ragpicker), or one of the world's own books."
                )));
            };
            let Some(room) = room else {
                return Ok(Outcome::new(format!("{what} is nowhere in particular."), json!({"who": what})));
            };
            // Watch 31: `where Tacit` gave the Vellum Way's every door. What stands in
            // a room on no sign is somewhere `where` does not say.
            if room != here && super::plain_bool(w, room, ROOM, "hidden") {
                return Ok(Outcome::new(
                    format!("{what} is somewhere no sign points to and no map shows: at the end of a way that does not say where it goes."),
                    json!({"who": what}),
                ));
            }
            let name = plain_str(w, room, ROOM, "name").unwrap_or("?").to_string();
            // A room asked for by name is not "in" itself.
            let is_room = what == name;
            // The way as you remember it, or the signs' when it is shorter or you
            // remember none (the world's own rooms are signed).
            let walked = way(w, f.citizen, here, room, hl).is_some();
            let (path, signed) = match best_way(w, f.citizen, here, room, hl) {
                Some((p, false)) => (Some(p), None),
                Some((p, true)) => (None, Some(p)),
                None => (None, None),
            };
            let said = match (&path, &signed) {
                (Some(p), _) if p.is_empty() && is_room => format!("{name} is where you stand."),
                (Some(p), _) if p.is_empty() => format!("{what} is here, in {name}."),
                (Some(p), _) if is_room => format!("{name}: the way from here, as you remember it, is {}.", said_way(w, here, p)),
                (Some(p), _) => format!("{what} is in {name}; the way from here, as you remember it: {}.", said_way(w, here, p)),
                (None, Some(p)) if p.is_empty() && is_room => format!("{name} is where you stand."),
                (None, Some(p)) if p.is_empty() => format!("{what} is here, in {name}."),
                (None, Some(p)) if is_room && walked => format!("{name}: the signs give a shorter way than the one you remember, {}.", said_way(w, here, p)),
                (None, Some(p)) if walked => format!("{what} is in {name}; the signs give a shorter way than the one you remember: {}.", said_way(w, here, p)),
                (None, Some(p)) if is_room => format!("{name}: you have not walked it, but the signs say {}.", said_way(w, here, p)),
                (None, Some(p)) => format!("{what} is in {name}; you have not walked it, but the signs say {}.", said_way(w, here, p)),
                (None, None) if is_room => format!("{name}: you remember no way there from here. Walk, and `map` fills in."),
                (None, None) => format!("{what} is in {name}, but you remember no way there from here. Walk, and `map` fills in."),
            };
            // (12-14, the phone: `where` said the way in words and no button walked it;
            // a line a reply names in backticks is a button on a phone's dock.) A way of
            // two steps or more says the one line that walks it.
            let said = match path.as_ref().or(signed.as_ref()) {
                // (Watch 130, the gate: "`travel \"An Unnamed Digging\"` walks it" walked
                // to another room of that name, of three.) A name more than one room
                // answers to is walked by its doors.
                Some(p)
                    if p.len() > 1
                        && w.store
                            .of_kind("room")
                            .filter(|e| plain_str(w, e.id, ROOM, "name") == Some(name.as_str()))
                            .count()
                            > 1 =>
                {
                    format!(
                        "{said} More than one room is called {name}, so its name does not walk it: go by the doors, `travel {}` first.",
                        p[0]
                    )
                }
                Some(p) if p.len() > 1 => format!("{said} {}", walk_said(w, f.citizen, f.window, here, p, &name)),
                _ => said,
            };
            // The Watch of 11-22 evening: two folios ask what doors say, and a person
            // had to walk up to three dangerous ones to read them. The signs say it.
            let said = match super::rooms::gate_of(w, room) {
                // P3 (David, 12-08): a level beside a threshold is said with the level
                // it is being measured against, and which side of it that is.
                Some(need) if is_room => {
                    let level = super::find_citizen(w, &ctx.actor)
                        .map_or(0.0, |f| super::memory::level(w, f.window));
                    format!(
                        "{said} It is for names of about level {need:.0}, and yours is {level:.0}: {}.",
                        super::rooms::measured(level, need)
                    )
                }
                _ => said,
            };
            // (Watches 88 and 89, four testers: `where tinker` gave the way to the
            // Tinker Cubby while the tinker stood in the asker's own room, and
            // `where lamplighter` the Lane. A room that answers to a walker's kind
            // says where the walker is too.)
            let said = if is_room {
                let k = who.trim().trim_matches('"').trim_start_matches("the ").to_lowercase();
                let at = w
                    .store
                    .of_kind("creature")
                    .filter(|e| plain_str(w, e.id, super::CREATURE, "name") == Some(k.as_str()))
                    .filter_map(|e| e.parent)
                    .min_by_key(|r| (*r != here, r.0));
                match at {
                    Some(r) if r == here => format!("{said} (That is the room. A {k} itself is here with you: `look {k}`.)"),
                    Some(r) => format!("{said} (That is the room. A {k} itself is in {} just now, and walks about.)", plain_str(w, r, ROOM, "name").unwrap_or("a room")),
                    None => said,
                }
            } else {
                said
            };
            // R255 ("`where Bindery` answers as of an absent visitor"): a word that is
            // somebody's name and also a room's answered for the somebody, and the
            // room, which is the likelier thing to be walking to, went unsaid.
            let said = match room_named(w, &who).filter(|r| !is_room && *r != room) {
                Some(r) => {
                    let rname = plain_str(w, r, ROOM, "name").unwrap_or("a room");
                    format!("{said} ({rname} is also a room: `where \"{rname}\"` gives the way to it.)")
                }
                None => said,
            };
            let way_said = path.clone().or(signed);
            Ok(Outcome::new(said, json!({"who": what, "room": room.0, "room_name": name, "way": way_said, "signed": path.is_none() && way_said.is_some()})))
        }),
    );

    let half_life_ms = curves.active_half_life.0 as f64 * ATLAS_HALF_LIVES;
    world.register(
        CommandSpec::new(
            "disremembered.map",
            "The map as you remember it: the room you stand in and its exits in full, every room you have stood in at how well you remember it (it halves every few hours), laid out on a grid (north is up, east is right, up and down are floors). What you have forgotten is not on it.",
        )
        .allowed(&[ActorKind::Citizen, ActorKind::Admin]),
        Box::new(move |w: &mut World, ctx, _| {
            let _ = me(w, ctx)?;
            let v = remembered_map(w, &ctx.actor, half_life_ms)?;
            let summary = v["summary"].as_str().unwrap_or("").to_string();
            Ok(Outcome::new(summary, v))
        }),
    );
}
