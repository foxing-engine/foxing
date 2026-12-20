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
        door: "tally-deep",
        kind: "tallier",
        at: "tally-deep",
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
        // (Watch 145: "`where lamprey` sends you to the Acid Room, where a
        // lamprey kill pays no errand": the way is to the errand's room.)
        format!("where {}", room_named(world, e.at)),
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

/// D177 c (David, 12-20): something to spend a high level on. In the Uncounted
/// Deep a name standing at [`INSCRIBE_AT`] or more may cut its name on the wall:
/// it costs the best memory it holds, whole, once a visit, and what it buys does
/// not fade: a mark, and [`MARK_HP`] hit points for good a mark, to [`MARKS_MOST`].
pub const INSCRIBE_AT: f64 = 600.0;
pub const MARK_HP: f64 = 2.0;
pub const MARKS_MOST: u64 = 10;
pub const WALL: &str = "tally-deep";

pub fn marks(world: &World, citizen: EntityId) -> u64 {
    plain_num(world, citizen, CITIZEN, "marks").unwrap_or(0.0) as u64
}

/// What a name's marks add to its body.
pub fn marks_hp(world: &World, body_or_citizen: EntityId) -> f64 {
    marks(world, body_or_citizen).min(MARKS_MOST) as f64 * MARK_HP
}

/// The wall, read: the names cut there, most marks first.
pub fn wall_said(world: &World) -> String {
    let mut names: Vec<(u64, String)> = world
        .store
        .of_kind("citizen")
        .filter_map(|e| {
            let n = marks(world, e.id);
            (n > 0).then(|| (n, e.owner.clone().unwrap_or_default()))
        })
        .filter(|x| !x.1.is_empty())
        .collect();
    names.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    if names.is_empty() {
        "The clear wall has no name on it yet.".to_string()
    } else {
        format!(
            "Cut on the clear wall: {}.",
            names
                .iter()
                .take(12)
                .map(|(n, who)| format!("{who} ({n})"))
                .collect::<Vec<_>>()
                .join(", ")
        )
    }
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
                    "The ladder, at level {level:.0}: {did} done this visit, {open} open to you, {} ahead. Each door's errand pays once a visit, whole and not sized to your level; `where <kind>` gives the way.\n{}\n(A memory earned comes smaller the higher you stand, `help level`: the errands are what a level is for. A level fades overnight, and the ladder is there to climb again.)\nThe teller's ladder, which does not fade: you have told {} thing{} that paid, and your rung pays {} times. A thing told (a story, a ballad, a flyting, a plea) is not sized by your level; it comes smaller the more you tell in one visit (whole for the first, half by the fourth, a quarter by the tenth: you have told {} this visit, so the next pays {:.2} of its face), and a new visit begins whole. Rungs: {}.",
                    ERRANDS.len() - did - open,
                    lines.join("\n"),
                    super::memory::tales(w, &ctx.actor),
                    if super::memory::tales(w, &ctx.actor) == 1 { "" } else { "s" },
                    super::memory::tale_rung(w, &ctx.actor),
                    super::memory::tales_this_visit(w, &ctx.actor),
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
    world.register(
        CommandSpec::new(
            "disremembered.inscribe",
            "In the Uncounted Deep (under the Oubliette, a door for level 700), cut your name on the clear wall: it takes the best memory you hold, whole, and you must stand at level 600 or more before it is taken. What it buys does not fade: a mark by your name on the wall, and 2 hit points for good a mark, to ten marks. Once a visit. Anywhere else, or bare of the level, it reads the wall and changes nothing. `inscribe anyway` cuts without asking again.",
        )
        .param("word", foxing_registry::ParamType::String, false, "`anyway`, to cut without being asked again")
        .allowed(&[ActorKind::Citizen]),
        Box::new(move |w: &mut World, ctx, args: &Args| {
            let f = find_citizen(w, &ctx.actor)
                .ok_or_else(|| CommandError::precondition("You have no body here yet."))?;
            let here = super::rooms::room_of(w, f.citizen)
                .and_then(|r| plain_str(w, r, ROOM, "key"))
                .unwrap_or("")
                .to_string();
            let level = super::memory::level(w, f.window);
            let mine = marks(w, f.citizen);
            let wall = wall_said(w);
            let sure = args.str("word").unwrap_or("").trim().trim_matches('"').eq_ignore_ascii_case("anyway");
            let session = plain_num(w, f.citizen, CITIZEN, "session_at").unwrap_or(0.0);
            let cut_this_visit = plain_num(w, f.citizen, CITIZEN, "marked_at") == Some(session);
            let read = |why: String| Ok(Outcome::new(format!("{wall} {why}"), json!({"read": true, "marks": mine, "level": level})));
            if here != WALL {
                return read(format!("The wall is in the Uncounted Deep, under the Oubliette (a door for level 700). You have {mine} mark{} there; a mark is {MARK_HP:.0} hit points for good, and costs the best memory you hold, at level {INSCRIBE_AT:.0} or more.", if mine == 1 { "" } else { "s" }));
            }
            if level < INSCRIBE_AT {
                return read(format!("The wall takes a name that stands at level {INSCRIBE_AT:.0} or more, and you stand at {level:.0}. Nothing was cut."));
            }
            if mine >= MARKS_MOST {
                return read(format!("Your name has its {MARKS_MOST} marks: the wall takes no more of you."));
            }
            if cut_this_visit {
                return read("You have cut your mark this visit: the wall takes one a visit.".to_string());
            }
            let now = w.now();
            let best = w
                .store
                .children(f.window)
                .filter(|e| e.kind == "chunk")
                .filter_map(|e| {
                    w.store
                        .read_field(e.id, super::CHUNK, "value", now)
                        .ok()
                        .and_then(|v| v.as_f64())
                        .map(|v| (v, e.id))
                })
                .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
            let Some((worth, chunk)) = best else {
                return read("You hold no memory to give the wall.".to_string());
            };
            if !sure {
                return Err(CommandError::precondition(format!(
                    "{wall} To cut your name costs the best memory you hold, chunk-{} worth {worth:.0} now: it is gone whole, and your level falls from {level:.0} to about {:.0}. It buys a mark that does not fade, and {MARK_HP:.0} hit points for good (you have {mine} of {MARKS_MOST} marks). Nothing was cut: `inscribe anyway` cuts it.",
                    chunk.0,
                    level - worth
                )));
            }
            w.record(
                foxing_log::Actor::Citizen(ctx.actor.clone()),
                foxing_store::StoreEvent::EntityRemoved { id: chunk },
            )
            .map_err(super::internal)?;
            let mut changes = BTreeMap::new();
            changes.insert("marks".to_string(), Field::Plain(json!(mine + 1)));
            changes.insert("marked_at".to_string(), Field::Plain(json!(session)));
            super::set_citizen_fields(w, &ctx.actor, f.citizen, changes)?;
            Ok(Outcome::new(
                format!(
                    "You cut your name on the clear wall, and the memory goes into the cut: chunk-{} worth {worth:.0} is gone whole, and your level is about {:.0}. That is mark {} of {MARKS_MOST} by your name, and it does not fade: you are {MARK_HP:.0} hit points larger for good (it shows when you are next out of a fight). {}",
                    chunk.0,
                    level - worth,
                    mine + 1,
                    wall_said(w)
                ),
                json!({"marks": mine + 1, "spent": worth}),
            ))
        }),
    );
}
