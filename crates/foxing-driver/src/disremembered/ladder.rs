//! D177 a (David, 12-20: "d177:d"): one errand a door. Every door of the world
//! that asks a level has a thing to do behind it, which pays a fixed prize, whole,
//! once a visit: what the level is for. `ladder` lists them all, done, open and
//! ahead, and the card offers the highest one open and undone.
//!
//! An errand is a kind felled in a room behind the door (a kind told at is felled
//! by telling). The prize is a share of the door's level, not sized by the name's
//! own, so it is worth the same to whoever stands there.

use std::collections::BTreeMap;

use foxing_registry::{ActorKind, Args, CommandError, CommandSpec, Outcome};
use foxing_store::{EntityId, Field};
use serde_json::{json, Value};

use super::{find_citizen, plain_num, plain_str, Curves, CITIZEN, ROOM};
use crate::world::World;

pub struct Errand {
    /// The door's room, as `rooms::GATES` keys it.
    pub door: &'static str,
    /// The kind to fell.
    pub kind: &'static str,
    /// The room it is to be felled in.
    pub at: &'static str,
}

/// Every door's errand, in the order a name meets the doors.
pub const ERRANDS: &[Errand] = &[
    Errand {
        door: "shallows",
        kind: "hollow",
        at: "shallows",
    },
    Errand {
        door: "mezzanine",
        kind: "proofreader",
        at: "proof-room",
    },
    Errand {
        door: "stairwell",
        kind: "dust devil",
        at: "stairwell",
    },
    Errand {
        door: "trail-stile",
        kind: "sigh",
        at: "trail-meadow",
    },
    Errand {
        door: "lower-stacks",
        kind: "shelf mouse",
        at: "lost-things",
    },
    Errand {
        door: "cistern",
        kind: "drowned",
        at: "cistern",
    },
    Errand {
        door: "trail-hollow-way",
        kind: "footpad",
        at: "trail-hollow-way",
    },
    Errand {
        door: "wing-wrack",
        kind: "hermit",
        at: "wing-kelp",
    },
    Errand {
        door: "clocktower",
        kind: "hourhand",
        at: "clocktower",
    },
    Errand {
        door: "ossuary",
        kind: "revenant",
        at: "ossuary",
    },
    Errand {
        door: "carrels",
        kind: "usher",
        at: "carrels",
    },
    Errand {
        door: "wing-binder",
        kind: "axolotl",
        at: "wing-binder",
    },
    Errand {
        door: "gallery",
        kind: "sitter",
        at: "gallery",
    },
    Errand {
        door: "wing-vault",
        kind: "lamprey",
        at: "wing-vault",
    },
    Errand {
        door: "deep-reserve",
        kind: "cataloguer",
        at: "deep-reserve",
    },
    Errand {
        door: "oubliette",
        kind: "keeper",
        at: "oubliette",
    },
    Errand {
        door: "purse-room",
        kind: "warden",
        at: "purse-room",
    },
];

/// What a door's errand pays, of the door's level, and the least it pays.
pub const PRIZE_SHARE: f64 = 0.08;
pub const PRIZE_LEAST: f64 = 5.0;

pub fn level_of(e: &Errand) -> f64 {
    super::rooms::GATES
        .iter()
        .find(|(k, _)| *k == e.door)
        .map(|(_, l)| *l)
        .unwrap_or(0.0)
}

pub fn prize(e: &Errand) -> f64 {
    (level_of(e) * PRIZE_SHARE).round().max(PRIZE_LEAST)
}

fn room_named(world: &World, key: &str) -> String {
    world
        .store
        .of_kind("room")
        .find(|r| plain_str(world, r.id, ROOM, "key") == Some(key))
        .and_then(|r| plain_str(world, r.id, ROOM, "name"))
        .unwrap_or(key)
        .to_string()
}

fn done_map(world: &World, citizen: EntityId) -> serde_json::Map<String, Value> {
    world
        .store
        .entity(citizen)
        .and_then(|e| e.components.get(CITIZEN))
        .and_then(|c| c.fields.get("ladder"))
        .and_then(|f| match f {
            Field::Plain(v) => v.as_object().cloned(),
            _ => None,
        })
        .unwrap_or_default()
}

/// Whether this name has done this door's errand this visit.
pub fn done(world: &World, citizen: EntityId, door: &str) -> bool {
    let session = plain_num(world, citizen, CITIZEN, "session_at").unwrap_or(0.0);
    done_map(world, citizen).get(door).and_then(|v| v.as_f64()) == Some(session)
}

/// A kill, as the ladder sees it: where it is a door's errand not yet done this
/// visit, the prize is earned (whole, a memory of its own) and the line to say.
#[allow(clippy::too_many_arguments)]
pub fn on_kill(
    world: &mut World,
    actor: &str,
    citizen: EntityId,
    window: EntityId,
    kind: &str,
    room: EntityId,
    curves: &Curves,
) -> Result<Option<String>, CommandError> {
    let here = plain_str(world, room, ROOM, "key")
        .unwrap_or("")
        .to_string();
    let Some(e) = ERRANDS.iter().find(|e| e.kind == kind && e.at == here) else {
        return Ok(None);
    };
    if done(world, citizen, e.door) {
        return Ok(None);
    }
    let pays = prize(e);
    let door = room_named(world, e.door);
    super::memory::earn_chunk(
        world,
        actor,
        window,
        &format!("the errand of {door}"),
        pays,
        1.0,
        curves,
    )?;
    let session = plain_num(world, citizen, CITIZEN, "session_at").unwrap_or(0.0);
    let mut map = done_map(world, citizen);
    map.insert(e.door.to_string(), json!(session));
    let mut changes = BTreeMap::new();
    changes.insert("ladder".to_string(), Field::Plain(Value::Object(map)));
    super::set_citizen_fields(world, actor, citizen, changes)?;
    let next = next_for(world, actor)
        .map(|n| {
            format!(
                " Next open to you: a {} in {} (`ladder`).",
                n.kind,
                room_named(world, n.at)
            )
        })
        .unwrap_or_else(|| " `ladder` lists every door's.".to_string());
    Ok(Some(format!(
        " That was the errand of {door} (a door for level {:.0}): {pays:.0} XP more, whole and not sized to your level, once a visit.{next}",
        level_of(e)
    )))
}

/// The highest door's errand that is open to this name and not done this visit.
pub fn next_for(world: &World, actor: &str) -> Option<&'static Errand> {
    let f = find_citizen(world, actor)?;
    let level = super::memory::level(world, f.window);
    ERRANDS
        .iter()
        .filter(|e| level_of(e) <= level && !done(world, f.citizen, e.door))
        .max_by(|a, b| {
            level_of(a)
                .partial_cmp(&level_of(b))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
}

/// The card's line for it.
pub fn card(world: &World, actor: &str) -> Option<(String, String)> {
    let e = next_for(world, actor)?;
    Some((
        format!("where {}", e.kind),
        format!(
            "What level {:.0} is for: the errand of {}. Fell a {} in {}: {:.0} XP, whole, once a visit (`ladder` lists every door's).",
            level_of(e),
            room_named(world, e.door),
            e.kind,
            room_named(world, e.at),
            prize(e)
        ),
    ))
}

pub fn register(world: &mut World) {
    world.register(
        CommandSpec::new(
            "disremembered.ladder",
            "The ladder: every door of the world that asks a level, the errand behind it (a kind to fell in one of its rooms), and what it pays: a fixed prize, whole and not sized to your level, once a visit. Says which you have done this visit, which are open to you, and which are ahead. A read: it costs nothing and changes nothing.",
        )
        .allowed(&[ActorKind::Citizen]),
        Box::new(move |w: &mut World, ctx, _args: &Args| {
            let f = find_citizen(w, &ctx.actor)
                .ok_or_else(|| CommandError::precondition("You have no body here yet."))?;
            let level = super::memory::level(w, f.window);
            let mut rows: Vec<Value> = Vec::new();
            let mut lines: Vec<String> = Vec::new();
            let (mut did, mut open) = (0, 0);
            for e in ERRANDS {
                let l = level_of(e);
                let state = if done(w, f.citizen, e.door) {
                    did += 1;
                    "done this visit"
                } else if l <= level {
                    open += 1;
                    "OPEN to you"
                } else {
                    "ahead"
                };
                lines.push(format!(
                    "{:>4.0}  {}: fell a {} in {}, {:.0} XP ({state})",
                    l,
                    room_named(w, e.door),
                    e.kind,
                    room_named(w, e.at),
                    prize(e)
                ));
                rows.push(json!({"level": l, "door": room_named(w, e.door), "kind": e.kind, "at": room_named(w, e.at), "prize": prize(e), "state": state}));
            }
            Ok(Outcome::new(
                format!(
                    "The ladder, at level {level:.0}: {did} done this visit, {open} open to you, {} ahead. Each door's errand pays once a visit, whole and not sized to your level; `where <kind>` gives the way.\n{}\n(A memory earned comes smaller the higher you stand, `help level`: the errands are what a level is for. A level fades overnight, and the ladder is there to climb again.)\nThe teller's ladder, which does not fade: you have told {} thing{} that paid, and a thing told (a story, a ballad, a flyting, a plea) pays you {} times its face whatever your level; {}.",
                    ERRANDS.len() - did - open,
                    lines.join("\n"),
                    super::memory::tales(w, &ctx.actor),
                    if super::memory::tales(w, &ctx.actor) == 1 { "" } else { "s" },
                    super::memory::tale_times(w, &ctx.actor),
                    super::memory::TALE_RUNGS
                        .iter()
                        .map(|r| format!("at {} told, {} ({} times)", r.0, r.2, r.1))
                        .collect::<Vec<_>>()
                        .join("; ")
                ),
                json!({"read": true, "level": level, "errands": rows}),
            ))
        }),
    );
}
