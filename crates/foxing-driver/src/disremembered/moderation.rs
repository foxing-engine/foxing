//! D79 a (David, 12-06: "a, but make it whimsical"): moderation, before players act
//! on players.
//!
//! Two hands. A player's own: `ignore <name>` is a wad of cotton in the ear that
//! faces them (their `say` does not reach you, their notes are not shown to you,
//! and they can put no jest, epithet or flyting on you); `heed <name>` takes it
//! out. The operator's: `blot <what> <on> "<why>"` drops a blot of ink on a mark,
//! a note, a room's description or a want left with a creature, and pins the
//! reason beside it for whoever wrote it. Both are on the record.

use super::{find_citizen, internal, plain_str, CITIZEN, ROOM};
use crate::world::World;
use foxing_log::Actor;
use foxing_registry::{ActorKind, Args, CommandError, CommandSpec, Outcome, ParamType};
use foxing_store::{Field, StoreEvent};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// A name put cotton in its ear, or took it out: `{by, whom, on}`.
pub const IGNORED: &str = "disremembered.ignored";
/// The house blotted something: `{what, on, why, struck}`. Public.
pub const BLOTTED: &str = "disremembered.blotted";
/// Ears are finite.
const MOST: usize = 24;
/// What a blotted room says of itself.
pub const BLOT_ROOM: &str = "A room with a blot of ink where its description was. The house's hand, not the owner's; the owner may `describe` it again.";

fn ignoring(world: &World, who: &str) -> Vec<String> {
    find_citizen(world, who)
        .and_then(|f| world.store.entity(f.citizen))
        .and_then(|e| e.components.get(CITIZEN))
        .and_then(|c| c.fields.get("ignoring"))
        .and_then(|f| match f {
            Field::Plain(v) => v.as_array().cloned(),
            _ => None,
        })
        .unwrap_or_default()
        .iter()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect()
}

/// Whether `who` has cotton in the ear that faces `whom`.
pub fn ignores(world: &World, who: &str, whom: &str) -> bool {
    ignoring(world, who)
        .iter()
        .any(|n| n.eq_ignore_ascii_case(whom))
}

/// What a name is told when it reaches for one that ignores it.
pub fn refusal(whom: &str) -> String {
    format!("{whom} has cotton in the ear on your side, and nothing of yours lands on them. Nothing is spent.")
}

fn set(world: &mut World, actor: &str, names: &[String]) -> Result<(), CommandError> {
    let f = find_citizen(world, actor)
        .ok_or_else(|| CommandError::precondition("You are nowhere; log in again."))?;
    let mut changes = BTreeMap::new();
    changes.insert("ignoring".into(), Field::Plain(json!(names)));
    super::set_citizen_fields(world, actor, f.citizen, changes)
}

pub fn register(world: &mut World) {
    world.register(
        CommandSpec::new(
            "disremembered.ignore",
            "Put cotton in the ear that faces another name: what they `say` does not reach you, notes they leave are not shown to you, and they can put no jest, epithet or flyting on you. They are told only when they try. `ignore` alone lists whom; `heed <name>` takes the cotton out.",
        )
        .param("name", ParamType::Entity, false, "a citizen's name")
        .allowed(&[ActorKind::Citizen]),
        Box::new(|w: &mut World, ctx, args: &Args| {
            super::me(w, ctx)?;
            let mut mine = ignoring(w, &ctx.actor);
            let who = args.str("name").unwrap_or("").trim().to_string();
            if who.is_empty() {
                return Ok(Outcome::new(
                    if mine.is_empty() {
                        "Both your ears are clear. `ignore <name>` puts cotton in the one that faces them.".to_string()
                    } else {
                        format!("You have cotton in the ear that faces: {}. `heed <name>` takes it out.", mine.join(", "))
                    },
                    json!({"ignoring": mine}),
                ));
            }
            let Some(n) = super::canonical_name(w, &who) else {
                return Err(CommandError::precondition(format!("Nobody is called {who}. Cotton wants a name to face.")));
            };
            if n == ctx.actor {
                return Err(CommandError::precondition("You cannot stop your own ear against yourself; people have tried."));
            }
            if mine.contains(&n) {
                return Ok(Outcome::new(format!("The cotton is in already; {n} has been a pleasant hum for some time."), json!({"ignoring": mine})));
            }
            if mine.len() >= MOST {
                return Err(CommandError::precondition(format!("That is {MOST} wads, and you are out of ear. `heed` someone first.")));
            }
            mine.push(n.clone());
            set(w, &ctx.actor, &mine)?;
            w.note(Actor::Citizen(ctx.actor.clone()), IGNORED, json!({"by": ctx.actor, "whom": n, "on": true})).map_err(internal)?;
            Ok(Outcome::new(
                format!("You roll a wad of cotton and put it in the ear that faces {n}. What they say is a hum now, their notes are blank to you, and no jest or name of theirs will stick. They are not told, unless they try. `heed {n}` takes it out."),
                json!({"ignoring": mine}),
            ))
        }),
    );
    world.register(
        CommandSpec::new(
            "disremembered.heed",
            "Take the cotton out of the ear that faces a name you `ignore`.",
        )
        .param("name", ParamType::Entity, true, "a citizen's name")
        .allowed(&[ActorKind::Citizen]),
        Box::new(|w: &mut World, ctx, args: &Args| {
            super::me(w, ctx)?;
            let who = args.str("name").unwrap_or("").trim().to_string();
            let mut mine = ignoring(w, &ctx.actor);
            let before = mine.len();
            mine.retain(|m| !m.eq_ignore_ascii_case(&who));
            if mine.len() == before {
                return Err(CommandError::precondition(format!(
                    "There is no cotton in the ear that faces {who}."
                )));
            }
            set(w, &ctx.actor, &mine)?;
            w.note(
                Actor::Citizen(ctx.actor.clone()),
                IGNORED,
                json!({"by": ctx.actor, "whom": who, "on": false}),
            )
            .map_err(internal)?;
            Ok(Outcome::new(
                format!("You take the cotton out. {who} is audible again, for better or worse."),
                json!({"ignoring": mine}),
            ))
        }),
    );
    world.register(
        CommandSpec::new(
            "disremembered.blot",
            "Operator. Drop a blot of ink on something a player wrote where others read it, and pin the reason beside it: blot mark <name or named creature> \"<why>\" (the jest, epithet and flyting standing on them); blot note <name> \"<why>\" (every note that name has left in a room); blot room <room key> \"<why>\" (a dug room's description); blot want <named creature> \"<why>\" (a want left with it by `entrust`; the stake goes back). Whoever wrote it is told, with the reason; the record keeps both.",
        )
        .param("what", ParamType::String, true, "mark, note, room or want")
        .param("on", ParamType::Entity, true, "a name, a named creature, or a room's key")
        .param("why", ParamType::Text, true, "the reason, quoted: it is shown to whoever wrote the thing")
        .allowed(&[ActorKind::Admin]),
        Box::new(|w: &mut World, _, args: &Args| {
            let what = args.str("what").unwrap_or("").trim().to_lowercase();
            let on = args.str("on").unwrap_or("").trim().to_string();
            let why = args.str("why").unwrap_or("").trim().to_string();
            if why.chars().count() < 3 {
                return Err(CommandError::precondition("A blot is pinned with its reason: blot <what> <on> \"<why>\"."));
            }
            // (what was struck, whose it was)
            let (struck, whose): (Vec<String>, Vec<String>) = match what.as_str() {
                "mark" => {
                    let before: Vec<String> = super::canonical_name(w, &on)
                        .map(|n| {
                            let (e, j) = super::bard::marks_on(w, &n);
                            [e, j].into_iter().flatten().map(|(_, by, _)| by).collect()
                        })
                        .unwrap_or_default();
                    (super::bard::unmark(w, &on).map_err(CommandError::precondition)?, before)
                }
                "note" => {
                    let n = super::canonical_name(w, &on).unwrap_or(on.clone());
                    let gone = super::notes::blot(w, &n)?;
                    (gone, vec![n])
                }
                "room" => {
                    let Some(room) = super::rooms::room_by_key(w, &on) else {
                        return Err(CommandError::precondition(format!("No room has the key {on}.")));
                    };
                    let Some(owner) = w.store.entity(room).and_then(|e| e.owner.clone()) else {
                        return Err(CommandError::precondition("That room is the world's own, and the world's words are not blotted from here."));
                    };
                    let was = plain_str(w, room, ROOM, "description").unwrap_or("").to_string();
                    let mut fields = w.store.entity(room).and_then(|e| e.components.get(ROOM)).map(|c| c.fields.clone()).unwrap_or_default();
                    fields.insert("description".into(), Field::Plain(json!(BLOT_ROOM)));
                    w.record(Actor::Driver, StoreEvent::ComponentSet { id: room, component: ROOM.into(), fields }).map_err(internal)?;
                    (vec![format!("description (\u{201c}{}\u{201d})", was.chars().take(120).collect::<String>())], vec![owner])
                }
                "want" => {
                    let Some((c, _)) = super::mind::find_named(w, &on) else {
                        return Err(CommandError::precondition(format!("No creature is named {on}.")));
                    };
                    let Some((by, line)) = super::asks::blot(w, c)? else {
                        return Err(CommandError::precondition(format!("{on} holds no want of anyone's.")));
                    };
                    (vec![format!("want (\u{201c}{line}\u{201d})")], vec![by])
                }
                _ => return Err(CommandError::precondition("A blot falls on a mark, a note, a room or a want.")),
            };
            if struck.is_empty() {
                return Ok(Outcome::new(format!("Nothing stands there to blot ({what} {on})."), json!({"struck": Value::Null})));
            }
            let mut told: Vec<String> = Vec::new();
            for n in whose {
                if !told.contains(&n) && find_citizen(w, &n).is_some() {
                    super::combat::narrate(
                        w,
                        &n,
                        format!("A blot of ink the size of a thumb has fallen, out of a perfectly dry ceiling, on something you wrote ({what}, {on}). It is gone under it. Pinned beside the blot, in the house's small square hand: \u{201c}{why}\u{201d}"),
                    );
                    told.push(n);
                }
            }
            w.note(Actor::Driver, BLOTTED, json!({"what": what, "on": on, "why": why, "struck": struck, "told": told})).map_err(internal)?;
            Ok(Outcome::new(
                format!("Blotted, {what} {on}: {}. Told, with the reason: {}.", struck.join("; "), if told.is_empty() { "nobody (no such name now)".to_string() } else { told.join(", ") }),
                json!({"what": what, "on": on, "struck": struck, "told": told}),
            ))
        }),
    );
}
