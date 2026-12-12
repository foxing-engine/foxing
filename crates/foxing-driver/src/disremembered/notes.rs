//! D84 b (David, 12-06: "b, but they decay quickly"): notes left in a dug room by
//! its visitors.
//!
//! `note "<a line>"` in a room somebody dug leaves a line on the floor of it, for
//! whoever looks next: one to a name in a room, six to a room, plain words. A note
//! lasts two hours, and for the second of them it is going: the words fade from
//! the end, one by one, until it is a name and a smudge. `read notes` reads them.
//! The owner's visitor book is for keeping; this is for passing through.

use super::{internal, plain_str, ROOM};
use crate::world::World;
use foxing_log::Actor;
use foxing_registry::{ActorKind, Args, CommandError, CommandSpec, Outcome, ParamType};
use foxing_store::{EntityId, Field, StoreEvent};
use serde_json::{json, Value};

/// A note was left: `{by, room, text}`. Public.
pub const LEFT: &str = "disremembered.note_left";
/// How long a note lasts, and how long it is whole.
pub const LASTS_MS: i64 = 2 * 60 * 60 * 1000;
pub const WHOLE_MS: i64 = 60 * 60 * 1000;
const MOST: usize = 6;
const MIN: usize = 4;
const MAX: usize = 140;

fn all(world: &World, room: EntityId) -> Vec<Value> {
    world
        .store
        .entity(room)
        .and_then(|e| e.components.get(ROOM))
        .and_then(|c| c.fields.get("notes"))
        .and_then(|f| match f {
            Field::Plain(v) => v.as_array().cloned(),
            _ => None,
        })
        .unwrap_or_default()
}

fn standing(world: &World, room: EntityId) -> Vec<Value> {
    let now = world.now().0;
    all(world, room)
        .into_iter()
        .filter(|n| now - n["at"].as_i64().unwrap_or(0) < LASTS_MS)
        .collect()
}

fn write(world: &mut World, room: EntityId, notes: Vec<Value>) -> Result<(), CommandError> {
    let mut fields = world
        .store
        .entity(room)
        .and_then(|e| e.components.get(ROOM))
        .map(|c| c.fields.clone())
        .unwrap_or_default();
    fields.insert("notes".into(), Field::Plain(json!(notes)));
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
        .map_err(internal)
}

/// A note as it reads now: whole for an hour, then losing its last words.
pub fn faded(text: &str, age_ms: i64) -> String {
    if age_ms <= WHOLE_MS {
        return text.to_string();
    }
    let words: Vec<&str> = text.split_whitespace().collect();
    let left = (LASTS_MS - age_ms).max(0) as f64 / (LASTS_MS - WHOLE_MS) as f64;
    let keep = ((words.len() as f64) * left).ceil() as usize;
    if keep == 0 {
        return "…".to_string();
    }
    if keep >= words.len() {
        return text.to_string();
    }
    format!("{} …", words[..keep].join(" "))
}

fn shown(world: &World, room: EntityId, actor: &str) -> Vec<(String, String, i64)> {
    let now = world.now().0;
    standing(world, room)
        .iter()
        .filter_map(|n| {
            let by = n["by"].as_str()?.to_string();
            if super::moderation::ignores(world, actor, &by) {
                return None;
            }
            let age = now - n["at"].as_i64().unwrap_or(0);
            Some((
                by,
                faded(n["text"].as_str().unwrap_or(""), age),
                LASTS_MS - age,
            ))
        })
        .collect()
}

/// What `look` adds in a room with notes on its floor.
pub fn look_line(world: &World, room: EntityId, actor: &str) -> Option<String> {
    let all = shown(world, room, actor);
    let n = all.len();
    let mine = all.iter().filter(|(by, _, _)| by == actor).count();
    // Watch 43: nobody found notes. In another's dug room with a bare floor, the
    // room says a visitor may leave one.
    if n == 0 {
        let owner = world.store.entity(room).and_then(|e| e.owner.clone())?;
        return (owner != actor).then(|| format!("The floor is bare: `note \"<a line>\"` leaves one for {owner} and whoever looks next (it fades in two hours)."));
    }
    // (Watch 84, the keeper: "A note lies on the floor here, left by someone
    // passing through". It was the keeper's own.)
    if mine == n {
        return Some(if n == 1 {
            "A note of yours lies on the floor here (`read notes`).".to_string()
        } else {
            format!("{n} notes of yours lie on the floor here (`read notes`).")
        });
    }
    (n > 0).then(|| {
        if mine > 0 {
            return format!(
                "{n} notes lie on the floor here, {} of them yours (`read notes`).",
                if mine == 1 {
                    "one".to_string()
                } else {
                    mine.to_string()
                }
            );
        }
        format!(
            "{} on the floor here, left by {} passing through (`read notes`).",
            if n == 1 {
                "A note lies".to_string()
            } else {
                format!("{n} notes lie")
            },
            if n == 1 { "someone" } else { "those" }
        )
    })
}

/// `read notes`.
pub fn read(world: &World, room: EntityId, actor: &str, arg: &str) -> Option<Outcome> {
    let a = arg.trim().trim_matches('"').to_lowercase();
    if !matches!(a.as_str(), "notes" | "note" | "floor") {
        return None;
    }
    let l = shown(world, room, actor);
    if l.is_empty() {
        return Some(Outcome::new(
            if world
                .store
                .entity(room)
                .and_then(|e| e.owner.clone())
                .is_some()
            {
                "No note lies here. `note \"<a line>\"` leaves one for whoever looks next; it lasts two hours, and fades for the second of them."
            } else {
                "No note lies here, and none would: notes are left in rooms somebody dug. The world's own rooms sweep their floors."
            },
            json!({"notes": []}),
        ));
    }
    let said: Vec<String> = l
        .iter()
        .map(|(by, text, left)| {
            format!(
                "{by}: \u{201c}{text}\u{201d} ({})",
                if *left > LASTS_MS - WHOLE_MS {
                    format!(
                        "fresh; it starts to go in {}",
                        super::combat::human(left - (LASTS_MS - WHOLE_MS))
                    )
                } else {
                    format!("going; gone in {}", super::combat::human(*left))
                }
            )
        })
        .collect();
    Some(Outcome::new(
        format!("On the floor: {}", said.join(" ")),
        json!({"notes": l.iter().map(|(by, t, left)| json!({"by": by, "text": t, "left_ms": left})).collect::<Vec<_>>()}),
    ))
}

/// The house blots every standing note of a name's. What went.
pub fn blot(world: &mut World, by: &str) -> Result<Vec<String>, CommandError> {
    let rooms: Vec<EntityId> = world
        .store
        .of_kind("room")
        .filter(|e| e.owner.is_some())
        .map(|e| e.id)
        .collect();
    let mut gone = Vec::new();
    for r in rooms {
        let l = standing(world, r);
        if l.iter().any(|n| n["by"] == by) {
            for n in l.iter().filter(|n| n["by"] == by) {
                gone.push(format!(
                    "note in {} (\u{201c}{}\u{201d})",
                    plain_str(world, r, ROOM, "name").unwrap_or("a room"),
                    n["text"].as_str().unwrap_or("")
                ));
            }
            write(world, r, l.into_iter().filter(|n| n["by"] != by).collect())?;
        }
    }
    Ok(gone)
}

pub fn register(world: &mut World) {
    world.register(
        CommandSpec::new(
            "disremembered.note",
            "Leave a note on the floor of a room somebody dug, for whoever looks next: note \"<a line>\", 4 to 140 characters, plain words. One of yours to a room (a new one replaces it), six to a room. It lasts two hours and fades, last word first, for the second of them. `read notes` reads what lies here.",
        )
        .param("text", ParamType::Text, true, "the line, quoted")
        .allowed(&[ActorKind::Citizen]),
        Box::new(|w: &mut World, ctx, args: &Args| {
            let f = super::me(w, ctx)?;
            let room = w
                .store
                .entity(f.citizen)
                .and_then(|e| e.parent)
                .ok_or_else(|| CommandError::precondition("You are nowhere; log in again."))?;
            let Some(owner) = w.store.entity(room).and_then(|e| e.owner.clone()) else {
                return Err(CommandError::precondition("Notes are left in rooms somebody dug; the world's own rooms sweep their floors. (A room of the world's with a book in it takes `append`.)"));
            };
            let text = args.str("text").unwrap_or("").trim().to_string();
            let n = text.chars().count();
            if !(MIN..=MAX).contains(&n) {
                return Err(CommandError::precondition(format!("A note is {MIN} to {MAX} characters; that was {n}.")));
            }
            if let Some(why) = super::bard::why_not_plain(&text) {
                return Err(CommandError::precondition(format!("A note {why}.")));
            }
            if let Some(word) = super::bard::unsaid(&text) {
                return Err(CommandError::precondition(format!("A note left where others read it does not say '{word}'.")));
            }
            if owner != ctx.actor && super::moderation::ignores(w, &owner, &ctx.actor) {
                return Err(CommandError::precondition(super::moderation::refusal(&owner)));
            }
            let mut l: Vec<Value> = standing(w, room).into_iter().filter(|x| x["by"] != ctx.actor).collect();
            let replaced = l.len() < standing(w, room).len();
            if l.len() >= MOST {
                l.remove(0);
            }
            l.push(json!({"by": ctx.actor, "text": text, "at": w.now().0}));
            write(w, room, l)?;
            w.note(Actor::Citizen(ctx.actor.clone()), LEFT, json!({"by": ctx.actor, "room": room.0, "text": text})).map_err(internal)?;
            if owner != ctx.actor {
                super::combat::narrate(w, &owner, format!("{} left a note on the floor of {}: \u{201c}{text}\u{201d} It will be gone in two hours.", ctx.actor, plain_str(w, room, ROOM, "name").unwrap_or("a room of yours")));
            }
            Ok(Outcome::new(
                format!(
                    "You leave it on the floor{}. It reads whole for an hour, then loses its last words one at a time, and in two hours it is swept.",
                    if replaced { ", in place of the one you left before" } else { "" }
                ),
                json!({"room": room.0, "text": text, "lasts_ms": LASTS_MS}),
            ))
        }),
    );
}
