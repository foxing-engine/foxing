//! Building: players extend the world. `dig` opens a new room off the one you stand
//! in, paid for with a chunk: the room is born with that memory's half-life, and its
//! own `memory` fades on the same curve until someone visits. A faded room stays on
//! the map with its name and exits; only its description dims, in steps, toward a
//! half-remembered line. `describe` and `name` are the owner's, or a designee's
//! (`permit`, `revoke`, with an optional expiry). The seed rooms belong to the world:
//! an operator describes them, and a citizen may dig from each of them once.
//!
//! Every verb here is a registry command, so the vocabulary carries its signature and
//! the Gate compiles it like any other; a name goes through the checker's reserved-word
//! test, so no one digs "the gate".

use super::rooms::{exits_of, room_of};
use super::{internal, me, plain_num, plain_str, CHUNK, EXITS, ROOM};
use crate::world::World;
use foxing_log::Actor;
use foxing_registry::{
    ActorKind, Args, CallContext, CommandError, CommandSpec, Outcome, ParamType,
};
use foxing_store::{EntityId, Field, StoreEvent};
use foxing_time::{Curve, Duration, TimedValue};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Most characters a description may carry, appended or not.
pub const MAX_DESCRIPTION_CHARS: usize = 800;
/// Most characters a room name may carry.
const MAX_NAME_CHARS: usize = 40;
/// Below this memory the description is only its first sentence; below `FADED` it is gone.
pub(crate) const DIM: f64 = 0.5;
pub(crate) const FADED: f64 = 0.15;
/// What a room says of itself when its memory has faded.
pub const HALF_REMEMBERED: &str =
    "A half-remembered place. Someone described it once; the words have faded.";
const UNDESCRIBED: &str = "Freshly dug. No one has described it yet.";

/// Whether a room was dug by a citizen (and so has a memory), as opposed to seeded.
/// A named creature invited to live in a dug room: `{by, creature, name, kind, from, room}`.
pub const INVITED: &str = "disremembered.invited";
/// A word put on a dug room's door: `{by, room, name, hint}`. Public (the word is not).
pub const WARDED: &str = "disremembered.warded";

pub fn is_built(world: &World, room: EntityId) -> bool {
    world
        .store
        .entity(room)
        .and_then(|e| e.components.get(ROOM))
        .is_some_and(|c| c.fields.contains_key("memory"))
}

/// A built room's memory now, 0 to 1; `None` for a seed room, which never fades.
pub fn memory(world: &World, room: EntityId) -> Option<f64> {
    if !is_built(world, room) {
        return None;
    }
    world
        .store
        .read_field(room, ROOM, "memory", world.now())
        .ok()
        .and_then(|v| v.as_f64())
}

/// A den's memory fades on a week; its keeper puts it back (calling.rs).
pub const DEN_HALF_LIFE_MS: i64 = 7 * 86_400_000;

/// A room dug by a creature for itself (calling.rs): a door off `from`, owned by the
/// creature under its full style ("Kennoch the mothwing", which is no citizen's
/// name), described, and remembered for a week at a time.
pub fn dig_for(
    world: &mut World,
    label: &str,
    from: EntityId,
    exit: &str,
    name: &str,
) -> Result<EntityId, String> {
    if exits_of(world, from).contains_key(exit) {
        return Err(format!("the room already has an exit '{exit}'"));
    }
    // Two of a name: the second is numbered by its id, below.
    let taken = name_free(world, name, None).is_err();
    let id = world.store.allocate_id();
    let name = if taken {
        format!("{name} ({})", id.0)
    } else {
        name.to_string()
    };
    let now = world.now();
    world
        .record(
            Actor::Driver,
            StoreEvent::EntityCreated {
                id,
                kind: "room".into(),
                owner: Some(label.to_string()),
                parent: None,
                scopes: vec![],
            },
        )
        .map_err(|e| e.to_string())?;
    let key = key_for(&name, id);
    let hl = Duration(DEN_HALF_LIFE_MS);
    let mut fields = BTreeMap::new();
    fields.insert("key".into(), Field::Plain(json!(key)));
    fields.insert("name".into(), Field::Plain(json!(name)));
    fields.insert(
        "description".into(),
        Field::Plain(json!(format!("A room {label} dug for itself: low, close, and exactly the size of what it holds. Nothing here was put down by accident."))),
    );
    fields.insert(
        "memory".into(),
        Field::Timed(TimedValue::new(
            1.0,
            now,
            Curve::Exponential { half_life: hl },
        )),
    );
    fields.insert("half_life_ms".into(), Field::Plain(json!(hl.0)));
    fields.insert("permits".into(), Field::Plain(json!({})));
    fields.insert("welcomes".into(), Field::Plain(json!({})));
    fields.insert("origin".into(), Field::Plain(json!(from.0)));
    fields.insert("dug_with".into(), Field::Plain(json!("what it holds")));
    fields.insert("dug_at".into(), Field::Plain(json!(now.0)));
    let fields = merged(world, id, fields);
    world
        .record(
            Actor::Driver,
            StoreEvent::ComponentSet {
                id,
                component: ROOM.into(),
                fields,
            },
        )
        .map_err(|e| e.to_string())?;
    let mut back = serde_json::Map::new();
    back.insert(opposite(exit).to_string(), json!(from.0));
    let mut ef = BTreeMap::new();
    ef.insert("exits".into(), Field::Plain(Value::Object(back)));
    world
        .record(
            Actor::Driver,
            StoreEvent::ComponentSet {
                id,
                component: EXITS.into(),
                fields: ef,
            },
        )
        .map_err(|e| e.to_string())?;
    world
        .record(
            Actor::Driver,
            StoreEvent::ComponentSet {
                id,
                component: super::SPRITE.into(),
                fields: super::sprite_fields("#", "#7a6f5f", dug_frame(exit, &name)),
            },
        )
        .map_err(|e| e.to_string())?;
    let mut exits: serde_json::Map<String, Value> = exits_of(world, from)
        .into_iter()
        .map(|(k, v)| (k, json!(v.0)))
        .collect();
    exits.insert(exit.to_string(), json!(id.0));
    let mut ef = BTreeMap::new();
    ef.insert("exits".into(), Field::Plain(Value::Object(exits)));
    world
        .record(
            Actor::Driver,
            StoreEvent::ComponentSet {
                id: from,
                component: EXITS.into(),
                fields: ef,
            },
        )
        .map_err(|e| e.to_string())?;
    let _ = world.note(
        Actor::Driver,
        DUG,
        json!({"by": label, "room": id.0, "key": key, "name": name, "from": from.0, "exit": exit, "with": "what it holds"}),
    );
    Ok(id)
}

/// A room's memory put back whole, on the half-life it has.
pub fn renew(world: &mut World, room: EntityId) -> Result<(), String> {
    let hl = half_life(world, room).unwrap_or(Duration(DEN_HALF_LIFE_MS));
    let mut fields = BTreeMap::new();
    fields.insert(
        "memory".into(),
        Field::Timed(TimedValue::new(
            1.0,
            world.now(),
            Curve::Exponential { half_life: hl },
        )),
    );
    let fields = merged(world, room, fields);
    world
        .record(
            Actor::Driver,
            StoreEvent::ComponentSet {
                id: room,
                component: ROOM.into(),
                fields,
            },
        )
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// The half-life a built room's memory fades on, for the Docent's reckoning.
pub fn half_life_of(world: &World, room: EntityId) -> Option<Duration> {
    half_life(world, room)
}

/// The half-life a built room's memory fades on.
fn half_life(world: &World, room: EntityId) -> Option<Duration> {
    match world
        .store
        .entity(room)?
        .components
        .get(ROOM)?
        .fields
        .get("half_life_ms")?
    {
        Field::Plain(v) => v.as_i64().map(Duration),
        _ => None,
    }
}

/// A room's fields with these changed: a component is set whole, so a change to one
/// field carries the others along.
pub fn merged(
    world: &World,
    room: EntityId,
    changes: BTreeMap<String, Field>,
) -> BTreeMap<String, Field> {
    let mut fields = world
        .store
        .entity(room)
        .and_then(|e| e.components.get(ROOM))
        .map(|c| c.fields.clone())
        .unwrap_or_default();
    fields.extend(changes);
    fields
}

/// Someone is here: a built room remembers itself again, in full.
/// Who came through, kept on the room: the last twelve names with the time, read by
/// the Threshold's chalk tally and the Lookout's bench (a scan of the log reached
/// back an hour or two, not a day, so both read as empty; the Watch of 11-07).
pub const CAME_THROUGH: usize = 12;

pub fn came_through(world: &mut World, room: EntityId, actor: &str) -> Result<(), String> {
    let mut list: Vec<Value> = world
        .store
        .entity(room)
        .and_then(|e| e.components.get(ROOM))
        .and_then(|c| c.fields.get("came_through"))
        .and_then(|f| match f {
            Field::Plain(Value::Array(a)) => Some(a.clone()),
            _ => None,
        })
        .unwrap_or_default();
    let now = world.now().0;
    // One entry a name: the latest time.
    list.retain(|v| v["name"].as_str() != Some(actor));
    list.push(json!({"name": actor, "at": now}));
    if list.len() > CAME_THROUGH {
        let n = list.len() - CAME_THROUGH;
        list.drain(..n);
    }
    let mut fields = BTreeMap::new();
    fields.insert("came_through".into(), Field::Plain(Value::Array(list)));
    let fields = merged(world, room, fields);
    world
        .record(
            Actor::Driver,
            StoreEvent::ComponentSet {
                id: room,
                component: ROOM.into(),
                fields,
            },
        )
        .map_err(|e| e.to_string())
        .map(|_| ())
}

/// The names that came through within `within_ms`, latest first, with when.
pub fn came_through_within(world: &World, room: EntityId, within_ms: i64) -> Vec<(String, i64)> {
    let since = world.now().0 - within_ms;
    let mut v: Vec<(String, i64)> = world
        .store
        .entity(room)
        .and_then(|e| e.components.get(ROOM))
        .and_then(|c| c.fields.get("came_through"))
        .and_then(|f| match f {
            Field::Plain(Value::Array(a)) => Some(a.clone()),
            _ => None,
        })
        .unwrap_or_default()
        .iter()
        .filter_map(|x| Some((x["name"].as_str()?.to_string(), x["at"].as_i64()?)))
        .filter(|(_, at)| *at >= since)
        .collect();
    v.sort_by_key(|(_, at)| -*at);
    v
}

pub fn visited(world: &mut World, room: EntityId) -> Result<(), String> {
    let Some(hl) = half_life(world, room) else {
        return Ok(());
    };
    // L3: a renowned keeper's rooms hold longer (the title's measure, taken each
    // time a visit remembers the room).
    let hl = match world
        .store
        .entity(room)
        .and_then(|e| e.owner.clone())
        .and_then(|o| super::tending::title(world, &o))
    {
        Some((_, m)) if m > 1.0 => Duration((hl.0 as f64 * m) as i64),
        _ => hl,
    };
    let was = memory(world, room).unwrap_or(1.0);
    if was > 0.999 {
        return Ok(());
    }
    let mut fields = BTreeMap::new();
    // R190: what the room had faded to when this visit brought it back, for the
    // line its owner reads on arrival.
    fields.insert(
        "was".into(),
        Field::Plain(json!({"at": world.now().0, "memory": was})),
    );
    fields.insert(
        "memory".into(),
        Field::Timed(TimedValue::new(
            1.0,
            world.now(),
            Curve::Exponential { half_life: hl },
        )),
    );
    let fields = merged(world, room, fields);
    world
        .record(
            Actor::Driver,
            StoreEvent::ComponentSet {
                id: room,
                component: ROOM.into(),
                fields,
            },
        )
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// R190: " It had faded to 97% while you were away; your coming back brings it
/// whole." for a room this very arrival renewed, or nothing.
pub fn brought_back(world: &World, room: EntityId) -> String {
    let was = match world
        .store
        .entity(room)
        .and_then(|e| e.components.get(ROOM))
        .and_then(|c| c.fields.get("was"))
    {
        Some(Field::Plain(v)) => v.clone(),
        _ => return String::new(),
    };
    let fresh = was["at"]
        .as_i64()
        .is_some_and(|at| world.now().0 - at < 15_000);
    match was["memory"].as_f64() {
        Some(m) if fresh && m < 0.995 => format!(
            " It had faded to {:.0}% while nobody stood in it; your coming back brings it whole.",
            m * 100.0
        ),
        _ => String::new(),
    }
}

/// The description as a visitor finds it: whole while the room is remembered, its first
/// sentence as the memory dims, a stock line once it has faded.
pub fn remembered_description(description: &str, memory: Option<f64>) -> String {
    match memory {
        None => description.to_string(),
        Some(m) if m >= DIM => description.to_string(),
        Some(m) if m >= FADED => {
            let first = description
                .split_inclusive(['.', '!', '?'])
                .next()
                .unwrap_or(description)
                .trim();
            format!("{first} The rest is hard to recall.")
        }
        Some(_) => HALF_REMEMBERED.to_string(),
    }
}

/// The way back for a compass exit, or `back`.
/// The way back from an exit, as `dig` names it.
pub(crate) fn opposite_of(exit: &str) -> &'static str {
    opposite(exit)
}

fn opposite(exit: &str) -> &'static str {
    match exit {
        "north" => "south",
        "south" => "north",
        "east" => "west",
        "west" => "east",
        "up" => "down",
        "down" => "up",
        "in" => "out",
        "out" => "in",
        // R84: a word door's way out is `out`, never `back`, which is the keyword
        // (the Mudroom and the Moss Bed traded a walker forever on it).
        _ => "out",
    }
}

/// The way out of a dug room: its `out` exit, or the `back` the old digs left
/// (renamed on boot by `rename_back_doors`, read here in case one is missed).
/// R132: a dug room's door home, by name, whatever it is called: `out` where there
/// is one, else the door onto the oldest room it opens on (the one it was dug from;
/// a room dug on a compass door has a compass door home).
pub fn way_home(
    world: &World,
    room: EntityId,
    exits: &BTreeMap<String, EntityId>,
) -> Option<String> {
    if exits.contains_key("out") {
        return Some("out".to_string());
    }
    exits
        .iter()
        .filter(|(_, to)| to.0 < room.0)
        .min_by_key(|(_, to)| to.0)
        .map(|(d, _)| d.clone())
        .or_else(|| {
            let _ = world;
            None
        })
}

pub fn way_out(exits: &BTreeMap<String, EntityId>) -> Option<EntityId> {
    exits.get("out").or_else(|| exits.get("back")).copied()
}

/// R84, on boot: every exit named `back` becomes `out` where the room has no `out`
/// (a dug room's way home, Morphos's doors, the old Namery's). Returns how many.
pub fn rename_back_doors(world: &mut World) -> Result<usize, String> {
    let rooms: Vec<EntityId> = world.store.of_kind("room").map(|e| e.id).collect();
    let mut n = 0;
    for r in rooms {
        let exits = exits_of(world, r);
        let Some(&to) = exits.get("back") else {
            continue;
        };
        if let Some(&out) = exits.get("out") {
            // Both, to the same room (the Namery, whose seed gained an `out` beside
            // its old `back`): the `back` goes; `look` listed two doors to one room.
            if out == to {
                let m: serde_json::Map<String, Value> = exits
                    .iter()
                    .filter(|(k, _)| k.as_str() != "back")
                    .map(|(k, v)| (k.clone(), json!(v.0)))
                    .collect();
                set_exits(world, r, m)?;
                n += 1;
            }
            continue;
        }
        let mut m: serde_json::Map<String, Value> = exits
            .iter()
            .filter(|(k, _)| k.as_str() != "back")
            .map(|(k, v)| (k.clone(), json!(v.0)))
            .collect();
        m.insert("out".into(), json!(to.0));
        set_exits(world, r, m)?;
        n += 1;
    }
    if n > 0 {
        world.notice(format!(
            "{n} door{} named back renamed out (R84).",
            if n == 1 { "" } else { "s" }
        ));
    }
    Ok(n)
}

/// A room key from a name and an id: `salt-stair-12`.
fn key_for(name: &str, id: EntityId) -> String {
    let slug: String = name
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty() && *s != "the" && *s != "a" && *s != "an")
        .take(3)
        .collect::<Vec<_>>()
        .join("-");
    if slug.is_empty() {
        format!("dug-{}", id.0)
    } else {
        format!("{slug}-{}", id.0)
    }
}

/// Two rooms of one name cannot be told apart by `travel "<name>"`, `where` or
/// `remember`: a keeper at the keyboard dug a second "Gnoodle Nook" and then put a
/// memory into the wrong one (the Watch of 11-22). A room's name is its own.
fn name_free(world: &World, name: &str, but: Option<EntityId>) -> Result<(), CommandError> {
    let want = name.to_lowercase();
    let taken = world.store.of_kind("room").find(|e| {
        Some(e.id) != but
            && plain_str(world, e.id, ROOM, "name").is_some_and(|n| n.to_lowercase() == want)
    });
    match taken {
        Some(e) => Err(CommandError::precondition(format!(
            "There is a room called {name} already{}; a room's name is its own, so choose another.",
            match &e.owner {
                Some(o) => format!(", {o}'s"),
                None => ", one of the world's own".to_string(),
            }
        ))),
        None => Ok(()),
    }
}

/// A name a room may carry: short, printable, and not a word the protocol reserves.
pub(crate) fn check_name(name: &str) -> Result<String, CommandError> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let n = name.chars().count();
    if !(2..=MAX_NAME_CHARS).contains(&n) {
        return Err(CommandError::precondition(format!(
            "A name is 2 to {MAX_NAME_CHARS} characters."
        )));
    }
    if name.contains(['[', ']', '"', '“', '”']) {
        return Err(CommandError::precondition(
            "A name carries no brackets or quotation marks.",
        ));
    }
    if let Some(word) = crate::gate::world_checker().collision(&name) {
        return Err(CommandError::precondition(format!(
            "'{word}' is a word CLEAR reserves; a name may not carry it."
        )));
    }
    Ok(name)
}

/// Whether `actor` may change a room: its owner, a current designee, or an operator.
pub(crate) fn may_edit(
    world: &World,
    ctx: &CallContext,
    room: EntityId,
) -> Result<(), CommandError> {
    if ctx.kind == ActorKind::Admin {
        return Ok(());
    }
    let e = world
        .store
        .entity(room)
        .ok_or_else(|| internal("no such room"))?;
    if !is_built(world, room) {
        return Err(CommandError::precondition(
            "This room is the world's; only an operator changes it. Dig your own.",
        ));
    }
    if e.owner.as_deref() == Some(ctx.actor.as_str()) {
        return Ok(());
    }
    if granted(world, room, "permits", &ctx.actor) {
        Ok(())
    } else {
        // R191: whose it is, and what would let you.
        Err(CommandError::precondition(format!(
            "This room is {}'s, and {} does not have their permission to change it (its owner gives it with `permit {}`). `mine` lists the rooms that are yours.",
            e.owner.as_deref().unwrap_or("someone else"),
            ctx.actor,
            ctx.actor
        )))
    }
}

/// Whether `actor` may add to a room: anyone who may change it, or a welcomed guest.
pub(crate) fn may_append(
    world: &World,
    ctx: &CallContext,
    room: EntityId,
) -> Result<(), CommandError> {
    match may_edit(world, ctx, room) {
        Ok(()) => Ok(()),
        Err(e) => {
            if is_built(world, room) && granted(world, room, "welcomes", &ctx.actor) {
                Ok(())
            } else {
                Err(e)
            }
        }
    }
}

/// Whether `who` holds a live grant in the room's `field` map (`permits` or `welcomes`):
/// an entry whose expiry is null or still ahead.
fn granted(world: &World, room: EntityId, field: &str, who: &str) -> bool {
    let now = world.now().0;
    let grants = grants_of(world, room, field);
    let live = |until: &Value| until.is_null() || until.as_i64().is_some_and(|t| t > now);
    // `welcome all` is the key "*": a guest book any hand may sign.
    grants.get(who).is_some_and(live) || (field == "welcomes" && grants.get("*").is_some_and(live))
}

/// Who holds a live grant in a room (`permits` or `welcomes`), by name; "everyone"
/// for a welcome to every hand. With how long each has left, where it ends.
pub fn granted_to(world: &World, room: EntityId, field: &str) -> Vec<String> {
    let now = world.now().0;
    grants_of(world, room, field)
        .iter()
        .filter_map(|(who, until)| {
            let name = if who == "*" { "everyone" } else { who.as_str() };
            match until.as_i64() {
                None if until.is_null() => Some(name.to_string()),
                Some(t) if t > now => Some(format!(
                    "{name} (for {} more)",
                    super::combat::human(t - now)
                )),
                _ => None,
            }
        })
        .collect()
}

/// `all`, `anyone` or `everyone` as a citizen's name, for a welcome to every hand.
fn everyone(typed: &str) -> bool {
    matches!(
        typed.to_lowercase().as_str(),
        "all" | "anyone" | "everyone" | "*"
    )
}

pub(crate) fn owner_only(
    world: &World,
    ctx: &CallContext,
    room: EntityId,
) -> Result<(), CommandError> {
    if ctx.kind == ActorKind::Admin {
        return Ok(());
    }
    let owner = world.store.entity(room).and_then(|e| e.owner.clone());
    if owner.as_deref() == Some(ctx.actor.as_str()) {
        Ok(())
    } else if is_built(world, room) {
        Err(CommandError::precondition(format!(
            "Only the room's owner gives or takes permission here: this room is {}. In a room you dug it is yours to give (`mine` lists your rooms and the way to each).",
            match &owner { Some(o) => format!("{o}'s"), None => "another name's".to_string() }
        )))
    } else {
        Err(CommandError::precondition(
            "This room is the world's; it has no owner to permit anyone.",
        ))
    }
}

fn set_room_fields(
    world: &mut World,
    actor: &str,
    room: EntityId,
    fields: BTreeMap<String, Field>,
) -> Result<(), CommandError> {
    let fields = merged(world, room, fields);
    world
        .record(
            Actor::Citizen(actor.to_string()),
            StoreEvent::ComponentSet {
                id: room,
                component: ROOM.into(),
                fields,
            },
        )
        .map(|_| ())
        .map_err(internal)
}

fn grants_of(world: &World, room: EntityId, field: &str) -> serde_json::Map<String, Value> {
    match world
        .store
        .entity(room)
        .and_then(|e| e.components.get(ROOM))
        .and_then(|c| c.fields.get(field))
    {
        Some(Field::Plain(Value::Object(m))) => m.clone(),
        _ => serde_json::Map::new(),
    }
}

/// The public record of a memory given up for a room:
/// `{room, name, owner, by, with, spent, added_ms, half_life_ms}`.
/// How many doors a room takes, its own and the dug ones together.
pub const MAX_EXITS: usize = 8;
pub const REMEMBERED: &str = "disremembered.remembered";
/// A room was dug: `{by, room, key, name, from, exit, with}`. Public.
pub const DUG: &str = "disremembered.dug";
/// A line was appended to a room's description or a book's pages:
/// `{by, kind, target, name, owner|maker, chars}`. Public.
pub const APPENDED: &str = "disremembered.appended";
/// A room's description was set by `by`: `{by, room}`. Public.
pub const DESCRIBED: &str = "disremembered.described";

/// The room `actor` dug off `from`, by name (R261: the refusal did not say which room
/// held the place, or that it frees).
fn dug_name(world: &World, actor: &str, from: EntityId) -> Option<String> {
    world
        .store
        .of_kind("room")
        .filter(|e| e.owner.as_deref() == Some(actor))
        .find(|e| {
            matches!(
                e.components.get(ROOM).and_then(|c| c.fields.get("origin")),
                Some(Field::Plain(v)) if v.as_u64() == Some(from.0)
            )
        })
        .and_then(|e| plain_str(world, e.id, ROOM, "name").map(str::to_string))
}

/// How many rooms `actor` has dug off `from`.
fn dug_from(world: &World, actor: &str, from: EntityId) -> usize {
    world
        .store
        .of_kind("room")
        .filter(|e| e.owner.as_deref() == Some(actor))
        .filter(|e| {
            matches!(
                e.components.get(ROOM).and_then(|c| c.fields.get("origin")),
                Some(Field::Plain(v)) if v.as_u64() == Some(from.0)
            )
        })
        .count()
}

/// The half-life a chunk's value fades on, which the room dug with it inherits.
fn chunk_half_life(world: &World, chunk: EntityId) -> Duration {
    // (D135 b: one in its slow first hour is reckoned by the halving it keeps.)
    if let Some(h) = super::memory::plain_half(world, chunk) {
        return h;
    }
    match world
        .store
        .entity(chunk)
        .and_then(|e| e.components.get(CHUNK))
        .and_then(|c| c.fields.get("value"))
    {
        Some(Field::Timed(t)) => match t.curve {
            Curve::Exponential { half_life } => half_life,
            Curve::PowerLaw { scale, .. } => scale,
            _ => Duration::seconds(3600),
        },
        _ => Duration::seconds(3600),
    }
}

/// Whether a dug room's words invite a line (a note, a signature, a guest book) that
/// no hand is welcomed to write, and nothing stands to take it: the Parlor's, the
/// Footnote Room's and the Margin's texts asked for notes their owners never
/// `welcome`d. The owner is told how to make the invitation real.
pub fn unmet_invitation(world: &World, room: EntityId) -> Option<&'static str> {
    if !is_built(world, room) {
        return None;
    }
    let desc = plain_str(world, room, ROOM, "description")?.to_lowercase();
    let invites = [
        "leave a note",
        "write in",
        "sign the",
        "sign your",
        "leave your name",
        "guest book",
        "visitor book",
        "write your",
        "leave a line",
        "add a line",
        "scratch your",
        "carve your",
        "leave a word",
        "write here",
    ]
    .iter()
    .any(|p| desc.contains(p));
    if !invites {
        return None;
    }
    let welcomed = !grants_of(world, room, "welcomes").is_empty();
    let book = super::craft::fixtures_in(world, room).iter().any(|f| {
        f["origin"].as_str() == Some("book") || f["text"].as_str().is_some_and(|t| !t.is_empty())
    });
    if welcomed || book {
        return None;
    }
    Some("Its words invite a line, and no hand is welcomed to write one: `welcome all` opens the room to every hand, and `craft book` (rag thread, a dab of ink, a chunk of sixty) makes the book real. What the words promise beyond that (a hum, a toast, a sign) the room cannot do; a lamp, a bell or a basin can be made (`recipes`).")
}

/// A dug room's door may ask for a word (`ward`): `{word, hint, by, passed: [names]}`.
pub fn ward_of(world: &World, room: EntityId) -> Option<Value> {
    world
        .store
        .entity(room)
        .and_then(|e| e.components.get(ROOM))
        .and_then(|c| c.fields.get("ward"))
        .and_then(|f| match f {
            Field::Plain(v) if v.is_object() => Some(v.clone()),
            _ => None,
        })
}

/// Whether `ctx` may enter `room` through its ward, given the word they said; a
/// stranger who says it is remembered and asked no more.
pub(crate) fn pass_ward(
    world: &mut World,
    ctx: &CallContext,
    room: EntityId,
    said: &str,
) -> Result<(), CommandError> {
    let Some(ward) = ward_of(world, room) else {
        return Ok(());
    };
    if ctx.kind == ActorKind::Admin {
        return Ok(());
    }
    let owner = world.store.entity(room).and_then(|e| e.owner.clone());
    if owner.as_deref() == Some(ctx.actor.as_str())
        || kept_by(world, room).iter().any(|k| k == &ctx.actor)
        || granted(world, room, "permits", &ctx.actor)
        || granted(world, room, "welcomes", &ctx.actor)
        || ward["passed"]
            .as_array()
            .is_some_and(|a| a.iter().any(|v| v.as_str() == Some(ctx.actor.as_str())))
    {
        return Ok(());
    }
    let word = ward["word"].as_str().unwrap_or("").trim().to_lowercase();
    let said = said.trim().trim_matches('"').trim().to_lowercase();
    if !word.is_empty() && said == word {
        let mut ward = ward;
        let mut passed = ward["passed"].as_array().cloned().unwrap_or_default();
        passed.push(json!(ctx.actor));
        ward["passed"] = Value::Array(passed);
        let mut fields = BTreeMap::new();
        fields.insert("ward".into(), Field::Plain(ward));
        set_room_fields(world, &ctx.actor, room, fields)?;
        let name = plain_str(world, room, ROOM, "name")
            .unwrap_or("the room")
            .to_string();
        super::combat::narrate(
            world,
            &ctx.actor,
            format!("The door of {name} hears the word and opens; it will know you now."),
        );
        return Ok(());
    }
    let name = plain_str(world, room, ROOM, "name")
        .unwrap_or("The room")
        .to_string();
    let hint = ward["hint"]
        .as_str()
        .filter(|h| !h.trim().is_empty())
        .map(|h| format!(" Over the door: \"{h}\""))
        .unwrap_or_default();
    Err(CommandError::precondition(format!(
        "{name}'s door asks for a word{}.{hint} `travel <exit> \"<word>\"` says it; the room's owner{} may tell you.",
        if said.is_empty() { "" } else { ", and that was not it" },
        owner.map(|o| format!(", {o},")).unwrap_or_default()
    )))
}

/// Who keeps a room: the names on its `kept` list.
pub fn kept_by(world: &World, room: EntityId) -> Vec<String> {
    match world
        .store
        .entity(room)
        .and_then(|e| e.components.get(ROOM))
        .and_then(|c| c.fields.get("kept"))
    {
        Some(Field::Plain(Value::Array(a))) => a
            .iter()
            .filter_map(|k| k["by"].as_str().map(str::to_string))
            .collect(),
        _ => Vec::new(),
    }
}

pub fn humane(d: Duration) -> String {
    let s = d.0 / 1000;
    if s >= 172_800 {
        format!("{} days", s / 86_400)
    } else if s >= 7200 {
        // To the half hour: "3 hours" for 3.5 read as a lie beside the panel's 3.5h.
        let h = (s as f64 / 1800.0).round() / 2.0;
        if h == h.floor() {
            format!("{h:.0} hours")
        } else {
            format!("{h:.1} hours")
        }
    } else if s >= 120 {
        format!("{} minutes", s / 60)
    } else {
        format!("{s} seconds")
    }
}

pub fn register(world: &mut World, curves: super::Curves) {
    world.register(
        CommandSpec::new(
            "disremembered.dig",
            "A kept name's verb: a passing name sends `keep` first (every name is kept unless it asked to be passing at the gate; the play page's names are kept). Open a new room off this one, through a new exit, paid for with one of your chunks: the room is born with that memory's half-life and fades unless visited. Not at the Threshold: the Mudroom, west of it, is where the digging starts, and takes any number of doors, one from each name. From each of the world's other rooms (the seed rooms) once too; from your own, as you like. Every room but the Mudroom takes eight doors in all, and `look` says how many are left where some were dug.",
        )
        .param("exit", ParamType::String, true, "the new exit's name, not one this room has")
        .param("chunk", ParamType::Entity, true, "a chunk of yours; it is spent")
        .param("name", ParamType::Text, false, "the new room's name, quoted; it can be named later"),
        Box::new(|w: &mut World, ctx, args: &Args| {
            super::kept_only(w, ctx, "dig")?;
            let f = me(w, ctx)?;
            let here = room_of(w, f.citizen).ok_or_else(|| internal("citizen has no room"))?;
            // C11: the Kept House is the house's own; nothing is dug off its rooms
            // (Watch 29: a closet off the Landing fifteen minutes after it opened).
            if super::vellum::of_way(w, here) {
                return Err(CommandError::precondition(
                    "The skin is too thin to dig: a spade goes through it and into the writing underneath. Nothing is dug off the Vellum Way.",
                ));
            }
            if plain_str(w, here, ROOM, "key").is_some_and(|k| k.starts_with("kept-")) {
                return Err(CommandError::precondition(
                    "The Kept House is the house's own, walls and all: nothing is dug off its rooms. The Lamplighter's Lane outside takes a door.",
                ));
            }
            let exit = args.str("exit").unwrap_or("").trim().to_ascii_lowercase();
            if exit.is_empty()
                || exit.chars().count() > 16
                || !exit.chars().all(|c| c.is_ascii_lowercase() || c == '-')
            {
                return Err(CommandError::precondition(
                    "A door's word is one lowercase word, up to 16 letters (hyphens allowed), as in `dig loft <a memory's word>`. The room's proper name comes after, with `name`.",
                ));
            }
            if exit == "back" {
                return Err(CommandError::precondition(
                    "'back' is the way you came, not a door; name the exit something else.",
                ));
            }
            if exit == "out" && !exits_of(w, here).contains_key("in") && w.store.entity(here).is_some_and(|e| e.owner.is_some()) {
                return Err(CommandError::precondition(
                    "'out' is a dug room's way home; name the exit something else.",
                ));
            }
            if let Some(word) = crate::gate::world_checker().collision(&exit) {
                return Err(CommandError::precondition(format!(
                    "'{word}' is a word CLEAR reserves; an exit may not be it."
                )));
            }
            if exits_of(w, here).contains_key(&exit) {
                return Err(CommandError::precondition(format!(
                    "This room already has an exit '{exit}'."
                )));
            }
            let seed = !is_built(w, here);
            let owner = w.store.entity(here).and_then(|e| e.owner.clone());
            if ctx.kind != ActorKind::Admin {
                // The front door is kept clear (T1): fifteen doors once opened off
                // it, thirteen of them dug or washed up there.
                if Some(here) == super::rooms::arrival(w) {
                    return Err(CommandError::precondition(
                        "Nothing is dug at the door. The Mudroom, west of here, is where the digging starts, and it takes any number of doors.",
                    ));
                }
                if seed {
                    // L3: a Steward's renown opens a second door off a seed room.
                    if dug_from(w, &ctx.actor, here) >= super::tending::seed_doors(w, &ctx.actor) {
                        return Err(CommandError::precondition(
                            format!("You have already dug from this room{}: the world's own rooms, the Mudroom among them, take one door from each name (the Mudroom any number of names; a Steward's renown, two doors). Dig on from your own room, as often as you like.", match dug_name(w, &ctx.actor, here) {
                                Some(n) => format!(" (your door here goes to {n}, and is free again when that room is unmade)"),
                                None => String::new(),
                            }),
                        ));
                    }
                } else if owner.as_deref() != Some(ctx.actor.as_str()) {
                    return Err(CommandError::precondition(
                        "Only a room's owner digs from it. Dig from the world's rooms, or your own.",
                    ));
                }
            }
            // A room takes so many doors: the Threshold once had fifteen, and the
            // picture is a wall of labels past eight. Dig from a room with fewer, or
            // from your own.
            let doors = exits_of(w, here).len();
            if doors >= MAX_EXITS && !super::rooms::is_mudroom(w, here) {
                // Which of the world's rooms still take a door, so the next try is not
                // a guess (a visitor guessed the Shallows).
                // Nearest first, by the signed way, with the doors each has left and
                // the first step (R32: a visitor at the Threshold was sent to the far
                // end of the list).
                // From a dug room, the signed way starts at the world's own room it
                // hangs off (back doors walked until one).
                let mut anchor = here;
                let mut hops = 0;
                for _ in 0..16 {
                    if w.store.entity(anchor).is_some_and(|e| e.owner.is_none()) {
                        break;
                    }
                    match way_out(&exits_of(w, anchor)) {
                        Some(b) => {
                            anchor = b;
                            hops += 1;
                        }
                        None => break,
                    }
                }
                // The Mudroom first, always: it takes any number (T1). Off a room
                // that hangs off it, the way is back.
                let mut open: Vec<String> = Vec::new();
                if super::rooms::is_mudroom(w, anchor) {
                    open.push(format!(
                        "The Mudroom (any number, {hops} step{} back)",
                        if hops == 1 { "" } else { "s" }
                    ));
                }
                open.extend(super::atlas::routes_from(w, anchor)
                    .into_iter()
                    .filter_map(|r| {
                        let name = r["room"].as_str()?.to_string();
                        let id = w
                            .store
                            .of_kind("room")
                            .find(|e| e.owner.is_none() && plain_str(w, e.id, ROOM, "name") == Some(name.as_str()))?
                            .id;
                        let doors = exits_of(w, id).len();
                        let mudroom = super::rooms::is_mudroom(w, id);
                        if (doors >= MAX_EXITS && !mudroom) || Some(id) == super::rooms::arrival(w) {
                            return None;
                        }
                        let way = r["way"].as_array()?;
                        Some(format!(
                            "{name} ({}, {} step{}: {})",
                            if mudroom { "any number".to_string() } else { format!("{} left", MAX_EXITS - doors) },
                            way.len(),
                            if way.len() == 1 { "" } else { "s" },
                            way.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>().join(", ")
                        ))
                    })
                    .take(6));
                if let Some(i) = open.iter().position(|o| o.starts_with("The Mudroom (")) {
                    let m = open.remove(i);
                    open.insert(0, m);
                }
                let where_ = if open.is_empty() {
                    String::new()
                } else {
                    format!(" Of the world's own rooms, these still take a door, nearest first: {}.", open.join("; "))
                };
                return Err(CommandError::precondition(format!(
                    "{} has {doors} doors already, {}; dig from a room with fewer, or from one of your own.{where_}",
                    plain_str(w, here, ROOM, "name").unwrap_or("This room"),
                    if doors > MAX_EXITS { format!("more than the {MAX_EXITS} a room takes") } else { format!("the {MAX_EXITS} a room takes") }
                )));
            }
            let chunk = super::memory::resolve_chunk(
                w,
                ctx,
                args.str("chunk").unwrap_or(""),
                &[f.window, f.palace],
            )?;
            let name = match args.str("name").map(str::trim).filter(|s| !s.is_empty()) {
                Some(n) => {
                    let n = check_name(n)?;
                    name_free(w, &n, None)?;
                    n
                }
                None => "An Unnamed Digging".to_string(),
            };
            let hl = chunk_half_life(w, chunk);
            // Read before the chunk is spent: the reply once said vividity 0.00 of a 0.65.
            let viv = plain_num(w, chunk, CHUNK, "vividity").unwrap_or(0.0);
            // (Watch 182, two seats: "This spends kelp" on the card, then "You dig
            // with the memory of lanternfly": one memory under two names.)
            let word = super::called::chunk_word(w, chunk);
            let source = plain_str(w, chunk, CHUNK, "source")
                .unwrap_or("something")
                .to_string();
            let me = Actor::Citizen(ctx.actor.clone());
            // The chunk is spent.
            w.record(me.clone(), StoreEvent::EntityRemoved { id: chunk })
                .map_err(internal)?;
            // The room is born remembering itself.
            let id = w.store.allocate_id();
            let now = w.now();
            w.record(
                me.clone(),
                StoreEvent::EntityCreated {
                    id,
                    kind: "room".into(),
                    owner: Some(ctx.actor.clone()),
                    parent: None,
                    scopes: vec![],
                },
            )
            .map_err(internal)?;
            let key = key_for(&name, id);
            let mut fields = BTreeMap::new();
            fields.insert("key".into(), Field::Plain(json!(key)));
            fields.insert("name".into(), Field::Plain(json!(name)));
            fields.insert("description".into(), Field::Plain(json!(UNDESCRIBED)));
            fields.insert(
                "memory".into(),
                Field::Timed(TimedValue::new(1.0, now, Curve::Exponential { half_life: hl })),
            );
            fields.insert("half_life_ms".into(), Field::Plain(json!(hl.0)));
            fields.insert("permits".into(), Field::Plain(json!({})));
            fields.insert("welcomes".into(), Field::Plain(json!({})));
            fields.insert("origin".into(), Field::Plain(json!(here.0)));
            fields.insert("dug_with".into(), Field::Plain(json!(source)));
            fields.insert("dug_at".into(), Field::Plain(json!(w.now().0)));
            set_room_fields(w, &ctx.actor, id, fields)?;
            let mut back = serde_json::Map::new();
            back.insert(opposite(&exit).to_string(), json!(here.0));
            let mut ef = BTreeMap::new();
            ef.insert("exits".into(), Field::Plain(Value::Object(back)));
            w.record(
                me.clone(),
                StoreEvent::ComponentSet {
                    id,
                    component: EXITS.into(),
                    fields: ef,
                },
            )
            .map_err(internal)?;
            w.record(
                me.clone(),
                StoreEvent::ComponentSet {
                    id,
                    component: super::SPRITE.into(),
                    fields: super::sprite_fields("#", "#7a6f5f", dug_frame(&exit, &name)),
                },
            )
            .map_err(internal)?;
            // And this room gains the way there.
            let mut exits: serde_json::Map<String, Value> = exits_of(w, here)
                .into_iter()
                .map(|(k, v)| (k, json!(v.0)))
                .collect();
            exits.insert(exit.clone(), json!(id.0));
            let mut ef = BTreeMap::new();
            ef.insert("exits".into(), Field::Plain(Value::Object(exits)));
            w.record(
                me,
                StoreEvent::ComponentSet {
                    id: here,
                    component: EXITS.into(),
                    fields: ef,
                },
            )
            .map_err(internal)?;
            // Public: the record page and the board read it.
            let _ = w.note(
                Actor::Citizen(ctx.actor.clone()),
                DUG,
                json!({"by": ctx.actor, "room": id.0, "key": key, "name": name, "from": here.0, "exit": exit, "with": source}),
            );
            // C6: the book remembers the room.
            super::craft::commonplace(w, &ctx.actor, f.citizen, &format!("{} dug {name}, {exit} of {}, with the memory of {source}.", ctx.actor, super::plain_str(w, here, super::ROOM, "name").unwrap_or("somewhere")));
            Ok(Outcome::new(
                format!(
                    "You dig {exit} with the memory of {source} ({word}, as `chunks` listed it). {name} opens: bare walls, yours, remembered for now. You still stand in {here_name}; `travel {exit}` goes in, and the way back is {}. Left alone it is half forgotten every {} (the pace of the memory that dug it, vividity {viv:.2}); a visit remembers it whole, and a memory given to it inside (`remember <a memory's word> here`) is what makes a room last.",
                    opposite(&exit),
                    humane(hl),
                    viv = viv,
                    here_name = plain_str(w, here, ROOM, "name").unwrap_or("this room"),
                ),
                json!({"room": id.0, "key": key, "name": name, "exit": exit, "back": opposite(&exit), "half_life_ms": hl.0, "spent": chunk.0}),
            ))
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.remember",
            "Give up one of your chunks so something lasts. Alone (kept names only), the room you stand in: its memory's half-life grows by the chunk's (any dug room, yours or another's). With a creature here, the creature keeps the chunk: its level is what it holds, and at 60 it has a name and knows who keeps it. Either way your name is kept with it.",
        )
        .param("chunk", ParamType::Entity, true, "a chunk of yours; it is spent")
        .param("target", ParamType::Entity, false, "a creature here, by kind or by name; or a thing you made (item-12, or its name): what it holds grows by the chunk, and at sixty it can be named")
        .param("sure", ParamType::String, false, "`anyway`, last on the line, to spend the one memory the bearer keeps for you (without it that memory is refused, each time)"),
        Box::new(move |w: &mut World, ctx, args: &Args| {
            let f = me(w, ctx)?;
            let here = room_of(w, f.citizen).ok_or_else(|| internal("citizen has no room"))?;
            // A passing name may feed a creature (the creature keeps it) but not a room
            // (the room would keep the name).
            // David, 11-29: "remember should warn on using commended memory". Two
            // testers gave theirs up on one line and lost their place with the bearer
            // for good. Said once, before anything is spent; `anyway` goes on.
            // (The Night's Watch: the gate hands "Tacit anyway" over as the target, so
            // the word was never read and the hint grew to "anyway anyway".)
            // Watch 36: `remember maple ashen wisp` at the page put "wisp" in the third
            // place and was refused for it, eight times in eight forms. Whatever follows
            // the creature's first word is the rest of its name, but for a last `anyway`.
            let joined = [args.str("target").unwrap_or(""), args.str("sure").unwrap_or("")]
                .iter()
                .map(|s| s.trim().trim_matches('"'))
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            let raw = joined.as_str();
            let lower = raw.to_lowercase();
            let (raw, tail) = match lower.strip_suffix("anyway") {
                Some(head) if head.is_empty() || head.ends_with(' ') => (raw[..head.len()].trim(), true),
                _ => (raw, false),
            };
            let anyway = tail;
            // Watch 41: `remember <memory> here` was refused for the "here"; the room
            // is what a memory goes into with nothing named.
            let raw = if matches!(raw.to_lowercase().as_str(), "here" | "room" | "this room" | "the room") { "" } else { raw };
            let target = Some(raw).filter(|s| !s.is_empty());
            if !anyway {
                if let Ok(c) = super::memory::resolve_chunk(w, ctx, args.str("chunk").unwrap_or(""), &[f.window, f.palace]) {
                    if super::vellum::is_borne(w, c) {
                        let into = target.map(|t| format!(" {t}")).unwrap_or_default();
                        return Err(CommandError::precondition(format!(
                            "That memory is the one {} the bearer keeps for you: it does not fade, and a fall does not take it. Spent, it is gone, and the bearer takes no second from a name: your place with it stays empty for good. `remember {}{into} anyway` spends it all the same (said each time until you add the word); `chunks` lists your others.",
                            super::vellum::NAME,
                            args.str("chunk").unwrap_or("").trim()
                        )));
                    }
                }
            }
            if target.is_none() {
                super::kept_only(w, ctx, "remember a chunk into a room")?;
            }
            if let Some(what) = target {
                // Watch 36: `remember rye wisp` with three named wisps in the room found
                // no creature, where help says "by kind or by name". One of a kind with a
                // name is the one meant; of several, which is asked.
                let by_kind: Vec<EntityId> = if super::mind::find_here(w, here, what).is_some() {
                    Vec::new()
                } else {
                    w.store
                        .children(here)
                        .filter(|e| super::mind::name(w, e.id).is_some() && plain_str(w, e.id, super::CREATURE, "name").is_some_and(|k| k.eq_ignore_ascii_case(what.trim())))
                        .map(|e| e.id)
                        .collect()
                };
                if by_kind.len() > 1 {
                    let names: Vec<String> = by_kind.iter().filter_map(|c| super::mind::name(w, *c)).collect();
                    return Err(CommandError::precondition(format!(
                        "Nothing is given yet. Every {what} here has a name ({}): say which, as in `remember {} {}`.",
                        names.join(", "),
                        args.str("chunk").unwrap_or("").trim(),
                        names[0]
                    )));
                }
                // Watch 40: `remember larch lampmoth`, with only the named lampmoth
                // standing, gave a 0.95 memory to it for nothing: the vigil is an
                // unnamed lampmoth's.
                if by_kind.len() == 1 && what.trim().eq_ignore_ascii_case(super::reading::LAMPMOTH) {
                    let n = super::mind::name(w, by_kind[0]).unwrap_or_default();
                    return Err(CommandError::precondition(format!(
                        "Nothing is given yet. The lampmoth that keeps a vigil is one without a name, and none stands here just now (one comes back within a few minutes). {n} has a name: `remember {} {n}` would give it the memory to keep, and pay you nothing.",
                        args.str("chunk").unwrap_or("").trim()
                    )));
                }
                let Some(creature) = super::mind::find_here(w, here, what).or(by_kind.first().copied()) else {
                    // Not a creature: a thing of yours, or a fixture here.
                    let Ok(item) = super::craft::resolve_object(w, &ctx.actor, f.citizen, what) else {
                        return Err(CommandError::precondition(format!("No creature called {what} is in this room (`where {what}` says where one has gone), and nothing you carry or that stands here goes by that either: a fixture is given a memory in the room it stands in.")));
                    };
                    super::kept_only(w, ctx, "remember a chunk into a thing")?;
                    let chunk = super::memory::resolve_chunk(w, ctx, args.str("chunk").unwrap_or(""), &[f.window, f.palace])?;
                    let word_said = super::called::chunk_word(w, chunk);
                    let (source, holds) = super::craft::remember_into(w, &curves, &ctx.actor, chunk, item)?;
                    let holds = super::up(holds);
                    let called = super::craft::display(w, item);
                    let next = if holds < super::craft::NAME_AT && super::plain_str(w, item, super::craft::ITEM, "given_name").is_none() {
                        format!(" At {:.0} it could be named.", super::craft::NAME_AT)
                    } else if super::plain_str(w, item, super::craft::ITEM, "given_name").is_none() {
                        // (Watch 99, a phone: a lamp at 63, "at 60 it could be named",
                        // and nothing said how.)
                        format!(" It holds enough to be named now: `name \"<a name for it>\" {what}` (the name stays while it holds thirty or more).")
                    } else {
                        String::new()
                    };
                    return Ok(Outcome::new(
                        format!("You give up {word_said}, the memory of {source}, and {called} keeps it. It holds {} now.{next}", if (super::craft::NAME_AT - 1.0..super::craft::NAME_AT).contains(&holds) { format!("{holds:.1}") } else { format!("{holds:.0}") }),
                        json!({"item": item.0, "name": called, "spent": chunk.0, "with": source, "held": holds}),
                    ));
                };
                // C4: the echo keeps only what is said to it. (R368 left: "an echo fed
                // to a name would still take stories only in two voices", with a want
                // and a meter in `wants` it could not honor.)
                if super::pairs::is_echo(w, creature) {
                    return Err(CommandError::precondition(
                        "Nothing is given. The echo keeps only what is said into the well, and that not for long: a memory dropped to it comes back up the chain. It takes a story in two voices (`story echo \"…\"`: one name begins, another ends it within the hour).",
                    ));
                }
                let chunk = super::memory::resolve_chunk(
                    w,
                    ctx,
                    args.str("chunk").unwrap_or(""),
                    &[f.window, f.palace],
                )?;
                // C2: the lampmoth takes a fight nearly lost, and pays for it.
                if super::plain_str(w, creature, super::CREATURE, "name") == Some(super::reading::LAMPMOTH)
                    && super::mind::name(w, creature).is_none()
                {
                    return super::reading::vigil(w, ctx, &f, creature, chunk, &curves);
                }
                let before = super::mind::display(w, creature);
                if let Some(no) = super::shop::refuses(w, creature) {
                    return Err(CommandError::precondition(no));
                }
                // David, 12-01 (Watch 33: a newcomer gave its one large memory to the
                // cook on a chip's suggestion and lost two thirds of its level): a
                // memory that is a third of the level or more is not given on one
                // line. Said before anything is spent; `anyway` goes on.
                if !anyway {
                    let level = super::memory::level(w, f.window);
                    let value = w
                        .store
                        .read_field(chunk, super::CHUNK, "value", w.now())
                        .ok()
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0);
                    let in_window = w.store.entity(chunk).and_then(|e| e.parent) == Some(f.window);
                    if in_window && level > 0.0 && value >= level / 3.0 {
                        let word = args.str("chunk").unwrap_or("").trim();
                        let named = super::mind::name(w, creature).is_some();
                        let who = if named { before.clone() } else { format!("the {}", super::mind::as_listed(w, creature)) };
                        let free = if named { format!("; `story {raw}` tells it something and costs you nothing") } else { String::new() };
                        return Err(CommandError::precondition(format!(
                            "Nothing is given yet. That memory is {value:.1} of your level of {level:.1}: given to {who} it is gone from you, your level falls by that much, and {who} keeps it. `remember {word} {raw} anyway` gives it all the same{free}."
                        )));
                    }
                }
                let held_before = super::mind::level(w, creature);
                // R268: "the memory of wisp" named no memory; its word, the one typed, leads.
                let word_said = super::called::chunk_word(w, chunk);
                let (source, level) = super::mind::give(w, ctx.actor.as_str(), chunk, creature)?;
                // What was fed to a called creature's apprentice counts to the feeder.
                super::calling::fed(w, creature, ctx.actor.as_str(), level - held_before);
                let after = super::mind::display(w, creature);
                // A grudge against this name is settled by a memory given.
                if let Some(line) = super::calling::settled_by(w, creature, &ctx.actor) {
                    super::combat::narrate(w, &ctx.actor, line.trim().to_string());
                }
                // What the level means next: a name at sixty for the unnamed; for a
                // named one, whether its name is failing (a named Vellic at 58 was told
                // "at 60 it would be named").
                let named = super::mind::name(w, creature).is_some();
                let next = if named {
                    if level < super::mind::FAILING_BELOW {
                        format!(" Its name is failing under {:.0}; what it holds halves like any memory, so keep feeding it.", super::mind::FAILING_BELOW)
                    } else if level < super::calling::BAR {
                        format!(" At {:.0} it would hold enough to want something of its own: a calling.", super::calling::BAR)
                    } else if let Some(said) = super::calling::said(w, creature) {
                        format!(" It has taken something up ({said}); it lets go of it under {:.0}.", super::calling::BAR / 2.0)
                    } else if super::shop::refuses(w, creature).is_none() {
                        format!(" It holds enough to want something of its own: it takes up a calling at its next turn, within ten minutes or so, and `look` will say what (it keeps one while it holds {:.0} or more).", super::calling::BAR / 2.0)
                    } else {
                        String::new()
                    }
                } else {
                    // The next bar, and the body's (X5): what it holds is what it is,
                    // and the 75 at which it hits harder was invisible until crossed.
                    let tier_next = super::mind::TIERS
                        .iter()
                        .take(1)
                        .find(|(_, bar, _)| level < *bar)
                        .map(|(_, bar, what)| format!(" At {bar:.0} it would be {what}."))
                        .unwrap_or_default();
                    let body_next = {
                        let next_attack = ((level / 75.0).floor() + 1.0) * 75.0;
                        format!(" Its hit points grow with what it holds; at {next_attack:.0} it hits a point harder.")
                    };
                    format!("{tier_next}{body_next}")
                };
                let level = super::up(level);
                w.notice(format!(
                    "**{}** gave the memory of {source} to **{after}**, which holds {level:.0}.",
                    ctx.actor
                ));
                // C6: the book remembers a name taken by your hand.
                if before != after {
                    if let Some(n) = super::mind::name(w, creature) {
                        super::craft::commonplace(w, &ctx.actor, f.citizen, &format!("A {before} took the name {n} when {} fed it the memory of {source}.", ctx.actor));
                    }
                }
                return Ok(Outcome::new(
                    if before == after {
                        format!("You give up {word_said}, the memory of {source}, and {} keeps it. It holds {level:.0} now.{next}",
                            // (Watch 35: "the inkling keeps it" of three inklings: the one, by its word.)
                            if super::mind::name(w, creature).is_some() { after.clone() } else { format!("the {}", super::mind::as_listed(w, creature)) })
                    } else {
                        format!("You give up {word_said}, the memory of {source}, and the {} keeps it. It holds {level:.0} now, and it is {after}.", super::mind::as_listed(w, creature))
                    },
                    json!({"creature": creature.0, "name": super::mind::name(w, creature), "spent": chunk.0, "with": source, "level": level, "tier": super::mind::tier(w, creature)}),
                ));
            }
            let Some(old) = half_life(w, here) else {
                return Err(CommandError::precondition(
                    "This room is the world's; it remembers itself. Remember a room someone dug.",
                ));
            };
            let chunk = super::memory::resolve_chunk(
                w,
                ctx,
                args.str("chunk").unwrap_or(""),
                &[f.window, f.palace],
            )?;
            let added = chunk_half_life(w, chunk);
            let source = plain_str(w, chunk, CHUNK, "source")
                .unwrap_or("something")
                .to_string();
            // (Watch 35: only a gift to a creature named the memory by its word.)
            let word_said = super::called::chunk_word(w, chunk);
            let me = Actor::Citizen(ctx.actor.clone());
            w.record(me.clone(), StoreEvent::EntityRemoved { id: chunk })
                .map_err(internal)?;
            let hl = Duration(old.0.saturating_add(added.0));
            let now = w.now();
            let mut kept = match w
                .store
                .entity(here)
                .and_then(|e| e.components.get(ROOM))
                .and_then(|c| c.fields.get("kept"))
            {
                Some(Field::Plain(Value::Array(a))) => a.clone(),
                _ => Vec::new(),
            };
            kept.push(json!({"by": ctx.actor, "with": source, "half_life_ms": added.0}));
            let mut fields = BTreeMap::new();
            fields.insert(
                "memory".into(),
                Field::Timed(TimedValue::new(1.0, now, Curve::Exponential { half_life: hl })),
            );
            fields.insert("half_life_ms".into(), Field::Plain(json!(hl.0)));
            fields.insert("kept".into(), Field::Plain(Value::Array(kept)));
            set_room_fields(w, &ctx.actor, here, fields)?;
            let name = plain_str(w, here, ROOM, "name")
                .unwrap_or("The room")
                .to_string();
            let owner = w
                .store
                .entity(here)
                .and_then(|e| e.owner.clone())
                .unwrap_or_default();
            w.notice(format!(
                "**{}** gave up the memory of {source} to keep **{name}** ({owner}'s).",
                ctx.actor
            ));
            let _ = w.note(
                me,
                REMEMBERED,
                json!({"room": here.0, "name": name, "owner": owner, "by": ctx.actor, "with": source, "spent": chunk.0, "added_ms": added.0, "half_life_ms": hl.0}),
            );
            Ok(Outcome::new(
                format!(
                    "You give up {word_said}, the memory of {source}, and {name} keeps it. Its memory now halves every {} instead of {}; your name is kept with the room.{}",
                    // The figure as `look` says it ("2h 55m"): rounded here to "3 hours",
                    // the two read as two answers.
                    super::combat::human(hl.0),
                    super::combat::human(old.0),
                    // (Watch 62: 6.7 of a level left in a Bare room, "still bare",
                    // "1h21m is less than two hours; not told". A memory's own
                    // halving is added to the room's; short of what the room wants
                    // next, that is said, with what is still to go.)
                    match super::tending::assess(w, here).and_then(|t| t.wants.first().cloned()) {
                        Some(want) if want.contains("`remember") => {
                            let asks: i64 = if want.contains("eight hours") { 8 } else { 2 } * 3_600_000;
                            format!(
                                " That is still short of what the room wants next, which is to halve no sooner than every {} hours: {} more is to go, in one memory or several (each memory left here adds its own halving time to the room's).",
                                asks / 3_600_000,
                                super::combat::human((asks - hl.0).max(60_000))
                            )
                        }
                        // (Watch 63, two keepers: the memory that carried a room
                        // past its eight hours "had no 'met' line, and the room
                        // stayed Kept". Met, it is said, with what is wanted next.)
                        Some(want) => format!(" That is memory enough for the room as it stands: what it wants next is {want}."),
                        None => String::new(),
                    }
                ),
                json!({"room": here.0, "name": name, "spent": chunk.0, "with": source, "added_ms": added.0, "half_life_ms": hl.0}),
            ))
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.describe",
            "Describe the room you stand in, if it is yours or you are permitted. Describing it is remembering it. With an object (a thing you made in your satchel, or a fixture you placed here): its text, afresh.",
        )
        .param("text", ParamType::Text, true, "the description, quoted")
        .param("object", ParamType::Entity, false, "a thing you made: item-12, or its name"),
        Box::new(|w: &mut World, ctx, args: &Args| {
            let f = me(w, ctx)?;
            let here = room_of(w, f.citizen).ok_or_else(|| internal("citizen has no room"))?;
            // R164: `describe "…" here` means the room.
            if let Some(obj) = args.str("object").filter(|s| {
                let s = s.trim();
                // (Watch 39: `describe Pnuri Perch "…"`, the room by its own name.)
                !s.is_empty() && !s.eq_ignore_ascii_case("here") && !s.eq_ignore_ascii_case("room")
                    && !plain_str(w, here, super::ROOM, "name").is_some_and(|n| n.eq_ignore_ascii_case(s))
            }) {
                let item = super::craft::resolve_object(w, &ctx.actor, f.citizen, obj)?;
                let text = super::craft::describe_object(w, &ctx.actor, item, args.str("text").unwrap_or(""))?;
                let called = super::craft::display(w, item);
                return Ok(Outcome::new(
                    format!("{called} now reads: {text}"),
                    json!({"item": item.0, "name": called, "text": text}),
                ));
            }
            may_edit(w, ctx, here)?;
            let text = args
                .str("text")
                .unwrap_or("")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            // (Watch 85, and R284 before it: `describe "The Pochard Pantry" "Warm
            // shelves…"` stored the room's name and a pair of stray quotes at the
            // head of the text.) The room's own name, said first, is not the text.
            let text = match plain_str(w, here, super::ROOM, "name") {
                Some(n) if text.len() > n.len() + 3 && text.is_char_boundary(n.len()) && text[..n.len()].eq_ignore_ascii_case(n) => {
                    let rest = text[n.len()..].trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '"' | '\u{201c}' | '\u{201d}' | ':' | ','));
                    if rest.len() < text.len() - n.len() && rest.chars().count() >= 3 {
                        rest.to_string()
                    } else {
                        text
                    }
                }
                _ => text,
            };
            if text.chars().count() < 3 || text.chars().count() > MAX_DESCRIPTION_CHARS {
                return Err(CommandError::precondition(format!(
                    "A description is 3 to {MAX_DESCRIPTION_CHARS} characters."
                )));
            }
            let mut fields = BTreeMap::new();
            fields.insert("description".into(), Field::Plain(json!(text)));
            set_room_fields(w, &ctx.actor, here, fields)?;
            // R189: on the record as a line written, for `session`.
            let _ = w.note(
                Actor::Citizen(ctx.actor.clone()),
                DESCRIBED,
                json!({"by": ctx.actor, "room": here.0}),
            );
            visited(w, here).map_err(internal)?;
            super::tending::settle(w, here);
            Ok(Outcome::new(
                format!("The room is now described: {text}"),
                json!({"room": here.0, "description": text}),
            ))
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.append",
            "Add to the description of the room you stand in, if it is yours or you are permitted or welcomed: a sentence after what is there. With a fixture standing here (a visitor book): a line in it, if its maker, or the room's owner, welcomed you; the world's own open books take any hand.",
        )
        .param("text", ParamType::Text, true, "the sentence to add, quoted")
        .param("object", ParamType::Entity, false, "a fixture here: item-12, or its name"),
        Box::new(|w: &mut World, ctx, args: &Args| {
            let f = me(w, ctx)?;
            let here = room_of(w, f.citizen).ok_or_else(|| internal("citizen has no room"))?;
            // With nothing named, in a room that is not the writer's to add to, the
            // line goes in the one thing standing here that takes their hand (the
            // Exergue's plaque, a visitor book): `append "…"` alone, as the play
            // page starts it, was refused as an edit of the world's own room.
            let named = args.str("object").filter(|s| !s.trim().is_empty()).map(str::to_string);
            // (Watches 99 and 100, a phone, twice: "Write in the book" sent the line
            // and then the book's name, and the text took both: `…hums." "a visitor
            // book` went onto the room.) A text that ends in a quoted thing standing
            // here is a line for that thing.
            let (named, text_said) = {
                let raw = args.str("text").unwrap_or("").to_string();
                match named {
                    Some(n) => (Some(n), raw),
                    None => {
                        // Any quote mark, straight or curled either way: the
                        // world curls them before a line reaches here.
                        let is_q = |c: char| matches!(c, '"' | '\u{201c}' | '\u{201d}');
                        let idx: Vec<(usize, char)> = raw.char_indices().collect();
                        let split = (0..idx.len().saturating_sub(2))
                            .rev()
                            .find(|&k| is_q(idx[k].1) && idx[k + 1].1 == ' ' && (is_q(idx[k + 2].1) || raw[idx[k + 2].0..].starts_with("item-")))
                            .map(|k| (idx[k].0, if is_q(idx[k + 2].1) { idx[k + 2].0 + idx[k + 2].1.len_utf8() } else { idx[k + 2].0 }));
                        match split {
                            Some((end, from)) => {
                                let obj = raw[from..].trim().trim_matches(is_q).to_string();
                                if !obj.is_empty() && super::craft::resolve_object(w, &ctx.actor, f.citizen, &obj).is_ok() {
                                    (Some(obj), raw[..end].trim().trim_matches(is_q).to_string())
                                } else {
                                    (None, raw)
                                }
                            }
                            None => (None, raw),
                        }
                    }
                }
            };
            // A visitor's line goes in the book too where the keeper has welcomed all:
            // one written "in thanks" landed in the room's own description for good
            // (the Watch of 11-21). The owner's bare `append` is still the room's.
            let owner_here = w
                .store
                .entity(here)
                .and_then(|e| e.owner.clone())
                .is_some_and(|o| o == ctx.actor);
            let standing = if named.is_none() && (!owner_here || may_append(w, ctx, here).is_err()) {
                let takes: Vec<EntityId> = w
                    .store
                    .children(here)
                    .filter(|e| e.kind == "item")
                    .map(|e| e.id)
                    .filter(|&i| super::craft::is_fixed(w, i) && super::craft::append_check(w, ctx, i).is_ok())
                    .collect();
                match takes.as_slice() {
                    [] => None,
                    [one] => Some(*one),
                    many => {
                        return Err(CommandError::precondition(format!(
                            "More than one thing here takes a line; say which: {}.",
                            many.iter()
                                .map(|&i| format!("`append \"…\" item-{}` ({})", i.0, super::craft::display(w, i)))
                                .collect::<Vec<_>>()
                                .join(", ")
                        )));
                    }
                }
            } else {
                None
            };
            if named.is_some() || standing.is_some() {
                let item = match (&named, standing) {
                    (Some(obj), _) => super::craft::resolve_object(w, &ctx.actor, f.citizen, obj)?,
                    (None, Some(i)) => i,
                    (None, None) => unreachable!(),
                };
                let more = text_said.clone();
                let joined = match super::craft::append_object(w, ctx, item, &more) {
                    Ok(j) => j,
                    Err(e) if e.to_string().contains("welcomed") => {
                        // (Watch 103: two visitors were refused a visitor book for nine
                        // minutes; its keeper knew no "welcome word" and was not told.)
                        let owner = w.store.entity(here).and_then(|e| e.owner.clone());
                        let book = super::craft::display(w, item);
                        return Err(match owner {
                            Some(o) if o != ctx.actor => {
                                super::combat::narrate(w, &o, format!("{} tried to write a line in {book}, which is yours, and was refused: a book takes a line only from a hand its room's keeper has welcomed. `welcome {}` lets them write (or `welcome all`, for any hand).", ctx.actor, ctx.actor));
                                CommandError::precondition(format!("{book} takes a line only from a hand the room's keeper welcomed. {o} keeps it and has been told you tried: `welcome {}` from them (or `welcome all`) lets you write, and `tell {o} \"<words>\"` asks.", ctx.actor))
                            }
                            _ => e,
                        });
                    }
                    Err(e) => return Err(e),
                };
                let called = super::craft::display(w, item);
                // D145 d: a line in a book another name made, or one standing in a
                // room another keeps, is remembered by both.
                let keeper = plain_str(w, item, super::craft::ITEM, "made_by")
                    .map(str::to_string)
                    .or_else(|| w.store.entity(here).and_then(|e| e.owner.clone()));
                let line_said = match keeper {
                    Some(k) => super::company::line_written(w, &ctx.actor, &k, item, &called)?.unwrap_or_default(),
                    None => String::new(),
                };
                super::combat::narrate_others(w, f.citizen, &format!("{} writes a line in {called}.", ctx.actor), &ctx.actor);
                return Ok(Outcome::new(
                    format!("{called} now reads: {joined}{line_said}"),
                    json!({"item": item.0, "name": called, "text": joined, "added": more}),
                ));
            }
            may_append(w, ctx, here)?;
            let more = text_said
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            if more.chars().count() < 3 {
                return Err(CommandError::precondition("Add at least a few characters."));
            }
            let current = plain_str(w, here, ROOM, "description")
                .unwrap_or("")
                .to_string();
            // A fresh digging's placeholder is not kept once someone writes.
            let current = if current == UNDESCRIBED { String::new() } else { current };
            let joined = if current.is_empty() {
                more.clone()
            } else {
                let sep = if current.ends_with(['.', '!', '?', '"', '”']) { " " } else { ". " };
                format!("{current}{sep}{more}")
            };
            if joined.chars().count() > MAX_DESCRIPTION_CHARS {
                return Err(CommandError::precondition(format!(
                    "That would make the description longer than {MAX_DESCRIPTION_CHARS} characters; describe it afresh, shorter."
                )));
            }
            let mut fields = BTreeMap::new();
            fields.insert("description".into(), Field::Plain(json!(joined)));
            // For the Bindery: how much has been added since the last binding, and
            // by whom, so a binding can credit every hand.
            let appends = match w.store.entity(here).and_then(|e| e.components.get(ROOM)).and_then(|c| c.fields.get("appends")) {
                Some(Field::Plain(v)) => v.as_u64().unwrap_or(0),
                _ => 0,
            } + 1;
            fields.insert("appends".into(), Field::Plain(json!(appends)));
            let mut hands: Vec<Value> = match w.store.entity(here).and_then(|e| e.components.get(ROOM)).and_then(|c| c.fields.get("hands")) {
                Some(Field::Plain(Value::Array(a))) => a.clone(),
                _ => Vec::new(),
            };
            if !hands.iter().any(|h| h == &json!(ctx.actor)) {
                hands.push(json!(ctx.actor));
            }
            fields.insert("hands".into(), Field::Plain(Value::Array(hands)));
            set_room_fields(w, &ctx.actor, here, fields)?;
            visited(w, here).map_err(internal)?;
            // Public: the owner's `mine` says who wrote in their room while they were gone.
            let owner = w.store.entity(here).and_then(|e| e.owner.clone());
            let _ = w.note(
                Actor::Citizen(ctx.actor.clone()),
                APPENDED,
                // "room" and "added" are what the Court of Lethe's record reads (the
                // first case before it was denied for want of them: the line stood
                // in the room and the record could not see it).
                json!({"by": ctx.actor, "kind": "room", "target": here.0, "room": here.0, "added": more, "name": plain_str(w, here, ROOM, "name"), "owner": owner, "chars": more.chars().count()}),
            );
            Ok(Outcome::new(
                format!("The room is now described: {joined}"),
                json!({"room": here.0, "description": joined, "added": more, "appends": appends}),
            ))
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.name",
            "Name the room you stand in, if it is yours or you are permitted. With an object (a thing you made, or a fixture you placed here): its name, once it holds sixty; a name is written in memory and goes when what it holds falls under thirty.",
        )
        .param("name", ParamType::Text, true, "the name, quoted")
        .param("object", ParamType::Entity, false, "a thing you made: item-12, or its kind"),
        Box::new(|w: &mut World, ctx, args: &Args| {
            let f = me(w, ctx)?;
            let here = room_of(w, f.citizen).ok_or_else(|| internal("citizen has no room"))?;
            if let Some(obj) = args.str("object").filter(|s| !s.trim().is_empty()) {
                let item = super::craft::resolve_object(w, &ctx.actor, f.citizen, obj)?;
                let kind = super::plain_str(w, item, super::craft::ITEM, "name").unwrap_or("something").to_string();
                let name = super::craft::name_object(w, &ctx.actor, item, args.str("name").unwrap_or(""))?;
                if super::craft::is_fixed(w, item) {
                    super::combat::narrate_others(w, f.citizen, &format!("{} names {kind} here: it is {name} now.", ctx.actor), &ctx.actor);
                }
                w.notice(format!("**{}** named {kind}: **{name}**.", ctx.actor));
                // F13: the name's clock, said here and not only in `help name`.
                let holds = super::craft::held(w, item);
                return Ok(Outcome::new(
                    format!(
                        "{kind} is {name} now. The name is written in memory: it holds {holds:.0}, and the name goes when that falls under {:.0} (remember chunks into it to keep it).",
                        super::craft::NAME_LOST_BELOW
                    ),
                    json!({"item": item.0, "name": name, "kind": kind, "holds": holds, "name_lost_below": super::craft::NAME_LOST_BELOW}),
                ));
            }
            may_edit(w, ctx, here)?;
            let name = check_name(args.str("name").unwrap_or(""))?;
            name_free(w, &name, Some(here))?;
            let mut fields = BTreeMap::new();
            fields.insert("name".into(), Field::Plain(json!(name)));
            set_room_fields(w, &ctx.actor, here, fields)?;
            visited(w, here).map_err(internal)?;
            reframe(w, here)?;
            Ok(Outcome::new(
                format!("This room is now {name}."),
                json!({"room": here.0, "name": name}),
            ))
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.permit",
            "Let another citizen describe and name this room of yours, for some hours or for good. To let them only add to it, welcome them instead (`welcome all` opens it to every hand). A kept name's verb.",
        )
        .param("citizen", ParamType::Entity, true, "a citizen's name")
        .param(
            "hours",
            ParamType::Number,
            false,
            "how long; leave it out for permanent",
        ),
        Box::new(|w: &mut World, ctx, args: &Args| {
            grant(w, ctx, args, "permits", "may describe and name this room")
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.ward",
            "Put a word on the door of this dug room of yours: whoever is not its owner, a keeper or welcomed must say it to come in (`travel <exit> \"<word>\"`), once; after that the door knows them. A hint, if you give one, hangs over the door for anyone refused. A kept name's verb.",
        )
        .param("word", ParamType::String, true, "the word the door asks for, quoted (one to three words)")
        .param("hint", ParamType::Text, false, "what hangs over the door for those refused, quoted"),
        Box::new(|w: &mut World, ctx, args: &Args| {
            super::kept_only(w, ctx, "ward")?;
            let f = me(w, ctx)?;
            let here = room_of(w, f.citizen).ok_or_else(|| internal("citizen has no room"))?;
            if !is_built(w, here) {
                return Err(CommandError::precondition("This room is the world's; a word goes on the door of a room you dug."));
            }
            owner_only(w, ctx, here)?;
            let word = args.str("word").unwrap_or("").trim().trim_matches('"').trim().to_lowercase();
            if word.is_empty() || word.split_whitespace().count() > 3 || word.chars().count() > 40 {
                return Err(CommandError::precondition("A door's word is one to three words, quoted."));
            }
            let hint = args.str("hint").unwrap_or("").trim().trim_matches('"').chars().take(120).collect::<String>();
            let mut fields = BTreeMap::new();
            fields.insert("ward".into(), Field::Plain(json!({"word": word, "hint": hint, "by": ctx.actor, "passed": [], "at": w.now().0})));
            set_room_fields(w, &ctx.actor, here, fields)?;
            let _ = w.note(
                Actor::Citizen(ctx.actor.clone()),
                WARDED,
                json!({"by": ctx.actor, "room": here.0, "name": plain_str(w, here, ROOM, "name"), "hint": hint}),
            );
            Ok(Outcome::new(
                format!(
                    "The door of {} asks for a word now. You, your keepers and whoever you welcomed pass; the rest say it once (`travel <exit> \"…\"`) and are known after.{}",
                    plain_str(w, here, ROOM, "name").unwrap_or("this room"),
                    if hint.is_empty() { " No hint hangs over it; `ward` again with one to give the lost a chance.".to_string() } else { format!(" Over the door: \"{hint}\"") }
                ),
                json!({"room": here.0, "hint": hint}),
            ))
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.unward",
            "Take the word off the door of this dug room of yours; anyone may come in again. A kept name's verb.",
        ),
        Box::new(|w: &mut World, ctx, _| {
            super::kept_only(w, ctx, "unward")?;
            let f = me(w, ctx)?;
            let here = room_of(w, f.citizen).ok_or_else(|| internal("citizen has no room"))?;
            owner_only(w, ctx, here)?;
            if ward_of(w, here).is_none() {
                return Err(CommandError::precondition("This door asks for nothing."));
            }
            let mut fields = BTreeMap::new();
            fields.insert("ward".into(), Field::Plain(Value::Null));
            set_room_fields(w, &ctx.actor, here, fields)?;
            Ok(Outcome::new(
                format!("The door of {} asks for nothing now.", plain_str(w, here, ROOM, "name").unwrap_or("this room")),
                json!({"room": here.0}),
            ))
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.invite",
            "Ask a named creature that knows you (you fed it, or told it what it wanted) to come and live in this dug room of yours. It comes at once from wherever it is and stays, as creatures do, until it is felled or invited elsewhere; its wants and stories go on here, and while it is at home what it holds fades at half the pace (it still goes looking for whoever keeps it, and comes back). Officers of the house do not come. A kept name's verb, in a room you own.",
        )
        .param("creature", ParamType::Entity, true, "a named creature's name"),
        Box::new(|w: &mut World, ctx, args: &Args| {
            super::kept_only(w, ctx, "invite")?;
            let f = me(w, ctx)?;
            let here = room_of(w, f.citizen).ok_or_else(|| internal("citizen has no room"))?;
            if !is_built(w, here) {
                return Err(CommandError::precondition(
                    "This room is the world's; a creature is invited to a room you dug, and from inside it: walk to yours (`mine` says where it is) and send it there.",
                ));
            }
            owner_only(w, ctx, here)?;
            let typed = args.str("creature").unwrap_or("").trim().to_string();
            let Some((creature, from)) = super::mind::find_named(w, &typed) else {
                return Err(CommandError::precondition(format!(
                    "No named creature is called {typed}; `wants` lists the named and where they are."
                )));
            };
            let given = super::mind::name(w, creature).unwrap_or_default().to_string();
            let kind = plain_str(w, creature, super::CREATURE, "name").unwrap_or("creature").to_string();
            if super::combat::OFFICERS.contains(&kind.as_str()) {
                return Err(CommandError::precondition(format!(
                    "{given} is an officer of the house and keeps to it: the house's officers ({}) are not invited anywhere. A named creature of any other kind that knows you may be; `wants` lists the named with their kinds.",
                    super::combat::OFFICERS.iter().map(|o| format!("the {o}")).collect::<Vec<_>>().join(", ")
                )));
            }
            let keepers = super::mind::keepers(w, creature);
            let knows = keepers.iter().any(|k| k == &ctx.actor)
                || super::errand::did_for(w, creature, &ctx.actor)
                // Watch 36: its own `look` said "knows you: it holds a story of yours"
                // and `invite` said it did not. One reckoning for both.
                || super::tales::holds_of(w, creature, &ctx.actor);
            if !knows {
                return Err(CommandError::precondition(format!(
                    "{given} does not know you, and does not move house for a stranger. Feed it a memory, tell it a story, or do what it wants, then ask again."
                )));
            }
            if from == Some(here) {
                return Err(CommandError::precondition(format!("{given} is here already.")));
            }
            let from_name = from
                .and_then(|r| plain_str(w, r, ROOM, "name"))
                .unwrap_or("nowhere")
                .to_string();
            let here_name = plain_str(w, here, ROOM, "name").unwrap_or("your room").to_string();
            let mut from_keeper = String::new();
            if let Some(r) = from {
                let leaving = format!("{given} the {kind} leaves, going to {here_name} at {}'s invitation.", ctx.actor);
                let mark = r;
                // Told to whoever stands in the room it leaves.
                // narrate_room speaks to everyone in the room of the entity it is
                // handed: the creature itself, still standing there.
                let _ = mark;
                super::combat::narrate_room(w, creature, &leaving);
                // Watch 38: a creature invited out of another name's room left it
                // with no word to the room's owner, wherever they were.
                if let Some(owner) = w.store.entity(r).and_then(|e| e.owner.clone()).filter(|o| o != &ctx.actor) {
                    // (Watch 95: "`invite` takes a creature from another keeper's
                    // room unwarned". The keeper was told; the one asking was not.)
                    from_keeper = format!(" It left a room {owner} keeps: {owner} has word of it, and may ask it back.");
                    let room_said = plain_str(w, r, ROOM, "name").unwrap_or("your room").to_string();
                    super::combat::narrate(w, &owner, format!("Word from {room_said}: {given} the {kind} has left it for {here_name}, at {}'s invitation. A creature goes where it is asked by a name it knows; `invite {given}` in a room of yours asks it back.", ctx.actor));
                }
            }
            w.record(
                Actor::Citizen(ctx.actor.clone()),
                StoreEvent::EntityMoved { id: creature, parent: Some(here) },
            )
            .map_err(internal)?;
            // "It lives here now": its home is this room, so that when its business
            // with a keeper is done it comes back here and not to where it was first
            // fed (the resident of 11-16 invited a wisp and found it gone inside a
            // minute, walked "home" to the room it was named in).
            let _ = super::life::set_home(w, creature, here);
            let _ = w.note(
                Actor::Citizen(ctx.actor.clone()),
                INVITED,
                json!({"by": ctx.actor, "creature": creature.0, "name": given, "kind": kind, "from": from.map(|r| r.0), "room": here.0}),
            );
            super::combat::narrate_others(w, f.citizen, &format!("{given} the {kind} arrives from {from_name}, invited to live here."), &ctx.actor);
            w.notice(format!("**{given}** the {kind} went to live in {here_name} at **{}**'s invitation.", ctx.actor));
            Ok(Outcome::new(
                format!("{given} the {kind} comes from {from_name} and settles in {here_name}. It lives here now: what it wants, it wants from here, and `wants` will say so. It still goes looking for whoever keeps it, and comes back; and while it is at home here, what it holds fades at half the pace.{from_keeper}"),
                json!({"creature": creature.0, "name": given, "from": from.map(|r| r.0), "room": here.0}),
            ))
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.welcome",
            "Let another citizen add to this room of yours, a sentence at a time, but not rewrite or rename it: a guest book. For some hours or for good; `welcome all` opens it to every hand. It is a leave to write, not a summons: any name may walk into a room (`tell` them its name, and `travel \"<the room>\"` walks them there). A kept name's verb.",
        )
        .param("citizen", ParamType::Entity, true, "a citizen's name")
        .param(
            "hours",
            ParamType::Number,
            false,
            "how long; leave it out for permanent",
        ),
        Box::new(|w: &mut World, ctx, args: &Args| {
            grant(w, ctx, args, "welcomes", "may add to this room")
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.revoke",
            "Take back a citizen's permission or welcome on this room of yours. A kept name's verb.",
        )
        .param("citizen", ParamType::Entity, true, "a citizen's name"),
        Box::new(|w: &mut World, ctx, args: &Args| {
            super::kept_only(w, ctx, "revoke")?;
            let f = me(w, ctx)?;
            let here = room_of(w, f.citizen).ok_or_else(|| internal("citizen has no room"))?;
            owner_only(w, ctx, here)?;
            let typed = args.str("citizen").unwrap_or("").trim().to_string();
            let who = if everyone(&typed) { "*".to_string() } else { super::canonical_name(w, &typed).unwrap_or(typed) };
            let mut permits = grants_of(w, here, "permits");
            let mut welcomes = grants_of(w, here, "welcomes");
            let had = permits.remove(&who).is_some() | welcomes.remove(&who).is_some();
            if !had {
                return Err(CommandError::precondition(format!(
                    "{who} had no permission here."
                )));
            }
            let mut fields = BTreeMap::new();
            fields.insert("permits".into(), Field::Plain(Value::Object(permits)));
            fields.insert("welcomes".into(), Field::Plain(Value::Object(welcomes)));
            set_room_fields(w, &ctx.actor, here, fields)?;
            Ok(Outcome::new(
                if who == "*" { "The open welcome is withdrawn; those welcomed by name keep theirs.".to_string() } else { format!("{who} may no longer change this room.") },
                json!({"room": here.0, "citizen": who}),
            ))
        }),
    );
}

/// `permit` and `welcome` differ only in which map they write and what the grant lets
/// the citizen do; the owner, the hours and the expiry are the same.
fn grant(
    w: &mut World,
    ctx: &CallContext,
    args: &Args,
    field: &str,
    lets: &str,
) -> Result<Outcome, CommandError> {
    super::kept_only(w, ctx, "permit or welcome")?;
    let f = me(w, ctx)?;
    let here = room_of(w, f.citizen).ok_or_else(|| internal("citizen has no room"))?;
    owner_only(w, ctx, here)?;
    let typed = args.str("citizen").unwrap_or("").trim().to_string();
    let who = if everyone(&typed) {
        if field != "welcomes" {
            return Err(CommandError::precondition(
                "Permission to describe and name is given by name; `welcome all` lets every hand add to the room.",
            ));
        }
        "*".to_string()
    } else {
        let Some(who) = super::canonical_name(w, &typed) else {
            return Err(CommandError::precondition(format!(
                "No citizen is named {typed}."
            )));
        };
        who
    };
    let hours = args.num("hours");
    if hours.is_some_and(|h| !(h > 0.0 && h <= 24.0 * 3650.0)) {
        return Err(CommandError::precondition(
            "Hours is a positive number, or left out for permanent.",
        ));
    }
    let until: Value = match hours {
        Some(h) => json!(w.now().0 + (h * 3_600_000.0) as i64),
        None => Value::Null,
    };
    let mut grants = grants_of(w, here, field);
    grants.insert(who.clone(), until.clone());
    let mut fields = BTreeMap::new();
    fields.insert(field.into(), Field::Plain(Value::Object(grants)));
    set_room_fields(w, &ctx.actor, here, fields)?;
    let span = match hours {
        Some(h) if h.to_string() == "1" => "for an hour".to_string(),
        Some(h) => format!("for {} hours", h),
        None => "until you revoke it".to_string(),
    };
    Ok(Outcome::new(
        if who == "*" {
            format!("Everyone {lets} {span}: a guest book any hand may sign.")
        } else {
            // Watch 51: a keeper whose room wanted "another name standing in it"
            // welcomed one, and waited. A grant is a leave to write, not a visit.
            format!("{who} {lets} {span}. (A leave to write, not a visit: the room counts a visitor when another name stands in it.)")
        },
        json!({"room": here.0, "citizen": who, "until": until, "grant": field}),
    ))
}

/// The shape a dug room is drawn in, from the words of its exit and its name: a room
/// called the Overdue Stacks is shelves, a burrow is a tunnel, and the rest is a
/// doorway in earth. Nineteen dug rooms drawn alike told a person nothing about them.
pub fn dug_frame(exit: &str, name: &str) -> &'static str {
    let text = format!("{} {}", exit, name).to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| text.contains(w));
    if has(&[
        "librar", "stack", "book", "archive", "read", "ledger", "scriptor", "letter", "page",
    ]) {
        "archive"
    } else if has(&["stair", "step", "tower", "climb", "ladder", "spire"]) {
        "stairwell"
    } else if has(&[
        "well", "cistern", "pool", "water", "bath", "spring", "tide", "canal",
    ]) {
        "cistern"
    } else if has(&[
        "garden", "orchard", "tree", "grove", "bramble", "wood", "moss", "thicket", "fern",
    ]) {
        "orchard"
    } else if has(&["clock", "hour", "bell", "minute"]) {
        "clocktower"
    } else if has(&["lamp", "lantern", "light", "beacon", "candle", "moonbeam"]) {
        "lantern-row"
    } else if has(&["galler", "hall", "museum", "portrait", "exhibit"]) {
        "gallery"
    } else if has(&["cell", "oubliette", "vault", "prison", "pit", "dungeon"]) {
        "oubliette"
    } else if has(&["midden", "heap", "dump", "scrap", "rubbish"]) {
        "midden"
    } else if has(&["chapel", "shrine", "altar", "church", "temple", "sanct"]) {
        "chapel"
    } else if has(&[
        "parlor", "parlour", "lounge", "salon", "sitting", "tea", "drawing",
    ]) {
        "parlor"
    } else if has(&[
        "nook", "corner", "closet", "cupboard", "alcove", "shelf", "pantry", "annex",
    ]) {
        "nook"
    } else if has(&["attic", "loft", "roof", "rafter", "eave", "garret"]) {
        "attic"
    } else if has(&[
        "office", "desk", "study", "bureau", "clerk", "counting", "registry",
    ]) {
        "office"
    } else if has(&[
        "burrow", "tunnel", "den", "hole", "warren", "hollow", "cave",
    ]) {
        "burrow"
    } else {
        "dug"
    }
}

/// Draw a dug room in the shape its name gives it; a seed room keeps its own.
pub fn reframe(world: &mut World, room: EntityId) -> Result<(), CommandError> {
    let Some(e) = world.store.entity(room) else {
        return Ok(());
    };
    if e.owner.is_none() {
        return Ok(());
    }
    let name = plain_str(world, room, ROOM, "name")
        .unwrap_or("")
        .to_string();
    // The exit that leads here, as its digger named it, says as much as the name.
    let via: String = world
        .store
        .of_kind("room")
        .flat_map(|e| exits_of(world, e.id).into_iter())
        .filter(|(_, to)| *to == room)
        .map(|(via, _)| via)
        .collect::<Vec<_>>()
        .join(" ");
    let frame = dug_frame(&via, &name);
    if plain_str(world, room, super::SPRITE, "frame") == Some(frame) {
        return Ok(());
    }
    world
        .record(
            Actor::Driver,
            StoreEvent::ComponentSet {
                id: room,
                component: super::SPRITE.into(),
                fields: super::sprite_fields("#", "#7a6f5f", frame),
            },
        )
        .map(|_| ())
        .map_err(internal)
}

/// The nearest ancestor of a dug room that still stands (by `origin`, up the chain),
/// or the Threshold. The room itself may already be gone from the store.
pub fn surviving_ancestor(world: &World, room: EntityId) -> Option<EntityId> {
    let mut cur = room;
    for _ in 0..64 {
        let Some(origin) = plain_num(world, cur, ROOM, "origin").map(|o| EntityId(o as u64)) else {
            break;
        };
        if world.store.entity(origin).is_some_and(|e| e.kind == "room") {
            return Some(origin);
        }
        cur = origin;
    }
    super::rooms::room_by_key(world, super::rooms::MUDROOM).or_else(|| super::rooms::arrival(world))
}

/// A room dug off the Threshold was moved to the Mudroom: `{room, name, via}`.
pub const MOVED_TO_MUDROOM: &str = "disremembered.moved_to_mudroom";

/// Rooms that hung off the Threshold and were only ever a test (T2): razed when the
/// door is cleared, not moved.
const DEBRIS_AT_THE_DOOR: &[&str] = &["link-test", "escape-hatch", "back-to-somewhere"];

/// On boot: the front door is cleared (T1). Every dug room whose door opens off the
/// Threshold is rehung on the Mudroom by the same door word (numbered if the Mudroom
/// has it), its way back repointed and its origin reset; the test rooms among them
/// are razed. The Threshold is left with the world's own three. Nothing to do once
/// it has run.
pub fn clear_the_door(world: &mut World) -> Result<(usize, usize), String> {
    let (Some(door), Some(mud)) = (
        super::rooms::arrival(world),
        super::rooms::room_by_key(world, super::rooms::MUDROOM),
    ) else {
        return Ok((0, 0));
    };
    let mut moved = 0;
    let mut razed = 0;
    for (via, to) in exits_of(world, door) {
        if to == mud || !world.store.entity(to).is_some_and(|e| e.owner.is_some()) {
            continue;
        }
        let key = plain_str(world, to, ROOM, "key").unwrap_or("").to_string();
        let name = plain_str(world, to, ROOM, "name").unwrap_or("").to_string();
        if DEBRIS_AT_THE_DOOR.iter().any(|d| key.starts_with(d)) {
            super::system::raze_room(world, to).map_err(|e| e.to_string())?;
            razed += 1;
            continue;
        }
        rejoin(world, to, mud, &via).map_err(|e| e.to_string())?;
        // The room's own doors: none may lead to the Threshold now.
        let back: serde_json::Map<String, Value> = exits_of(world, to)
            .into_iter()
            .filter(|(_, t)| *t != door)
            .map(|(k, v)| (k, json!(v.0)))
            .collect();
        set_exits(world, to, back)?;
        let mut rest: serde_json::Map<String, Value> = exits_of(world, door)
            .into_iter()
            .filter(|(k, _)| *k != via)
            .map(|(k, v)| (k, json!(v.0)))
            .collect();
        if !rest.contains_key("west") {
            rest.insert("west".into(), json!(mud.0));
        }
        set_exits(world, door, rest)?;
        let _ = world.note(
            Actor::Driver,
            MOVED_TO_MUDROOM,
            json!({"room": to.0, "name": name, "via": via}),
        );
        moved += 1;
    }
    if moved + razed > 0 {
        world.notice(format!(
            "The door was cleared: {moved} dug room{} rehung on the Mudroom, {razed} razed.",
            if moved == 1 { "" } else { "s" }
        ));
    }
    Ok((moved, razed))
}

fn set_exits(
    world: &mut World,
    room: EntityId,
    exits: serde_json::Map<String, Value>,
) -> Result<(), String> {
    let mut ef = BTreeMap::new();
    ef.insert("exits".into(), Field::Plain(Value::Object(exits)));
    world
        .record(
            Actor::Driver,
            StoreEvent::ComponentSet {
                id: room,
                component: EXITS.into(),
                fields: ef,
            },
        )
        .map_err(|e| e.to_string())
        .map(|_| ())
}

/// Rejoin a dug room to an anchor room: the anchor gains an exit to it (the name it
/// had, or that name numbered if the anchor has one), and the room's way back points
/// at the anchor. The world's own repair, so the door cap does not apply.
pub fn rejoin(
    world: &mut World,
    room: EntityId,
    anchor: EntityId,
    via: &str,
) -> Result<(), CommandError> {
    let mut exits: serde_json::Map<String, Value> = exits_of(world, anchor)
        .into_iter()
        .map(|(k, v)| (k, json!(v.0)))
        .collect();
    if exits.values().any(|v| v.as_u64() == Some(room.0)) {
        return Ok(());
    }
    let base = if via.is_empty() || via == "back" || via == "out" {
        door_word(plain_str(world, room, ROOM, "key").unwrap_or("room"))
    } else {
        via.to_string()
    };
    let mut name = base.clone();
    let mut n = 2;
    while exits.contains_key(&name) {
        name = format!("{base}{n}");
        n += 1;
    }
    exits.insert(name.clone(), json!(room.0));
    let mut ef = BTreeMap::new();
    ef.insert("exits".into(), Field::Plain(Value::Object(exits)));
    world
        .record(
            Actor::Driver,
            StoreEvent::ComponentSet {
                id: anchor,
                component: EXITS.into(),
                fields: ef,
            },
        )
        .map_err(internal)?;
    let mut back: serde_json::Map<String, Value> = exits_of(world, room)
        .into_iter()
        .filter(|(_, to)| world.store.entity(*to).is_some())
        .map(|(k, v)| (k, json!(v.0)))
        .collect();
    back.insert(opposite(&name).to_string(), json!(anchor.0));
    let mut ef = BTreeMap::new();
    ef.insert("exits".into(), Field::Plain(Value::Object(back)));
    world
        .record(
            Actor::Driver,
            StoreEvent::ComponentSet {
                id: room,
                component: EXITS.into(),
                fields: ef,
            },
        )
        .map_err(internal)?;
    let mut fields = BTreeMap::new();
    fields.insert("origin".into(), Field::Plain(json!(anchor.0)));
    set_room_fields(world, "the world", room, fields)?;
    let _ = world.note(
        Actor::Driver,
        REJOINED,
        json!({"room": room.0, "name": plain_str(world, room, ROOM, "name"), "to": anchor.0, "via": name}),
    );
    Ok(())
}

/// A door word from a room key (`back-to-somewhere-2790` → `somewhere`): the first
/// word of the key that is not reserved (`back` is the way you came) or a stop word.
fn door_word(key: &str) -> String {
    const SKIP: &[&str] = &[
        "back", "the", "a", "an", "to", "of", "and", "in", "on", "at", "room",
    ];
    key.split('-')
        .filter(|w| !w.is_empty() && !w.chars().all(|c| c.is_ascii_digit()))
        .find(|w| !SKIP.contains(w))
        .map(|w| w.chars().take(16).collect())
        .unwrap_or_else(|| "room".to_string())
}

/// A dug room nothing led to was rejoined to the world: `{room, name, to, via}`.
pub const REJOINED: &str = "disremembered.rejoined";

/// On boot: every dug room no exit leads to is rejoined to its nearest surviving
/// ancestor, or the Threshold. The ones already orphaned (#5) before razing learned
/// to rejoin.
pub fn rejoin_orphans(world: &mut World) -> Result<usize, String> {
    let rooms: Vec<EntityId> = world.store.of_kind("room").map(|e| e.id).collect();
    let mut reached: std::collections::HashSet<EntityId> = std::collections::HashSet::new();
    for &r in &rooms {
        for (_, to) in exits_of(world, r) {
            reached.insert(to);
        }
    }
    let orphans: Vec<EntityId> = rooms
        .into_iter()
        .filter(|&r| world.store.entity(r).is_some_and(|e| e.owner.is_some()))
        .filter(|r| !reached.contains(r))
        // A room Morphos made is reached by a memory's door, not the map's.
        .filter(|&r| !super::morphos::is_hidden(world, r))
        .collect();
    let mut n = 0;
    for room in orphans {
        let Some(anchor) = surviving_ancestor(world, room) else {
            continue;
        };
        if anchor == room {
            continue;
        }
        rejoin(world, room, anchor, "").map_err(|e| e.to_string())?;
        n += 1;
    }
    // A forward door named `back` (the first sweep took a key's first word, and one
    // key began with it) is renamed: `back` is the way you came, never a door onward.
    let rooms: Vec<EntityId> = world.store.of_kind("room").map(|e| e.id).collect();
    for r in rooms {
        let exits = exits_of(world, r);
        let Some(to) = way_out(&exits) else {
            continue;
        };
        // Forward: the room it opens onto was dug from this one.
        let forward = plain_num(world, to, ROOM, "origin").map(|o| o as u64) == Some(r.0);
        if !forward {
            continue;
        }
        let word = door_word(plain_str(world, to, ROOM, "key").unwrap_or("room"));
        let mut m: serde_json::Map<String, Value> = exits
            .iter()
            .filter(|(k, _)| k.as_str() != "back" && k.as_str() != "out")
            .map(|(k, v)| (k.clone(), json!(v.0)))
            .collect();
        let mut name = word.clone();
        let mut i = 2;
        while m.contains_key(&name) {
            name = format!("{word}{i}");
            i += 1;
        }
        m.insert(name, json!(to.0));
        let mut ef = BTreeMap::new();
        ef.insert("exits".into(), Field::Plain(Value::Object(m)));
        world
            .record(
                Actor::Driver,
                StoreEvent::ComponentSet {
                    id: r,
                    component: EXITS.into(),
                    fields: ef,
                },
            )
            .map_err(|e| e.to_string())?;
    }
    Ok(n)
}

/// On boot: every dug room drawn as a plain doorway takes the shape its name gives it.
pub fn reframe_all(world: &mut World) -> Result<(), String> {
    // One pass over every exit, not one per room: at ten thousand dug rooms the
    // per-room scan made the boot quadratic (three minutes at twenty thousand).
    let mut incoming: std::collections::HashMap<EntityId, Vec<String>> =
        std::collections::HashMap::new();
    let rooms: Vec<EntityId> = world.store.of_kind("room").map(|e| e.id).collect();
    for &r in &rooms {
        for (via, to) in exits_of(world, r) {
            incoming.entry(to).or_default().push(via);
        }
    }
    let dug: Vec<EntityId> = rooms
        .into_iter()
        .filter(|&r| world.store.entity(r).is_some_and(|e| e.owner.is_some()))
        .collect();
    for r in dug {
        let via = incoming.get(&r).map(|v| v.join(" ")).unwrap_or_default();
        reframe_with(world, r, &via).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Reframe one dug room given the exits that lead to it, already found.
fn reframe_with(world: &mut World, room: EntityId, via: &str) -> Result<(), CommandError> {
    let name = plain_str(world, room, ROOM, "name")
        .unwrap_or("")
        .to_string();
    let frame = dug_frame(via, &name);
    if plain_str(world, room, super::SPRITE, "frame") == Some(frame) {
        return Ok(());
    }
    world
        .record(
            Actor::Driver,
            StoreEvent::ComponentSet {
                id: room,
                component: super::SPRITE.into(),
                fields: super::sprite_fields("#", "#7a6f5f", frame),
            },
        )
        .map_err(internal)?;
    Ok(())
}
