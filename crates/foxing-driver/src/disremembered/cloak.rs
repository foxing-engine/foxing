//! The cloak: a look from the Threshold with no name.
//!
//! A cautious visitor may not want a persistent, public identity just to see what this
//! is. Cloaked, they stand at the Threshold as no one: they see the room, who is here,
//! what the public record says, and they may query the Threshold as an anonymous
//! viewer sees it, with nothing written anywhere, not even that they came. They cannot
//! go further. To go further is to take a name; to leave is to leave; either way, the
//! world thanks them for the visit. A `leave` verb does the same for a citizen who is
//! done: the room disremembers them at once, with thanks.

use super::{presence, rooms, system, ROOM};
use crate::world::World;
use foxing_registry::{ActorKind, CommandError, CommandSpec, Outcome};
use foxing_store::Viewer;
use serde_json::{json, Value};

/// How many lines of the public record a cloaked visitor is shown: the world's own
/// story (a room dug, a name earned, a birth, a fall, the Clocktower, the Conclave)
/// apart from the comings and goings, fewer of each than a citizen sees, each with
/// its time (the owner's call, 2026-11-03).
const NARRATIVE_LINES: usize = 6;
const SESSION_LINES: usize = 3;
/// Comings, goings and words: the session side of the record.
const SESSION_KINDS: &[&str] = &[
    crate::world::ARRIVED,
    presence::DEPARTED,
    "gate.message",
    "gate.reply",
    super::speech::SAY,
    super::combat::NARRATIVE,
];

pub const THANKS: &str = "Thank you for visiting.";

/// What the cloak shows: the Threshold as an anonymous viewer sees it, who is here, a
/// few lines of the public record, and how to go further or leave. With a query, that
/// query run from the Threshold as no one; roots other than the Threshold are refused.
pub fn view(
    world: &World,
    query: Option<Value>,
    limits: &foxing_query::Limits,
) -> Result<Value, String> {
    let threshold = rooms::arrival(world).ok_or("the Threshold is missing")?;
    let viewer = Viewer::anonymous();
    let look = json!({
        "root": {"entity": threshold.0},
        "select": {ROOM: ["name", "description"], super::EXITS: "*"},
        "relations": {
            "contents": {"kinds": ["citizen", "creature"], "select": {super::CITIZEN: ["name", "passing"], super::CREATURE: ["name"], presence::PRESENCE: ["here"], super::mind::MIND: ["name"]}},
            "exits": {"select": {ROOM: ["name"]}}
        },
        "commands": false
    });
    let req: crate::observe::Request = serde_json::from_value(look).map_err(|e| e.to_string())?;
    let obs = world
        .observe(&viewer, ActorKind::Citizen, &req, limits)
        .map_err(|e| e.to_string())?;
    let root = &obs.observation.root;
    let name = root["components"][ROOM]["name"]
        .as_str()
        .unwrap_or("The Threshold");
    let description = root["components"][ROOM]["description"]
        .as_str()
        .unwrap_or("");
    // Who is at the door: citizens present, and creatures, a named one by its name.
    let here: Vec<String> = root["relations"]["contents"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|n| {
                    if n["kind"] == "citizen"
                        && n["components"][presence::PRESENCE]["here"] != false
                    {
                        let name = n["components"][super::CITIZEN]["name"].as_str()?;
                        let id = n["id"].as_u64().map(foxing_store::EntityId)?;
                        Some(presence::describe_citizen(world, id, name))
                    } else if n["kind"] == "creature" {
                        let kind = n["components"][super::CREATURE]["name"].as_str()?;
                        Some(match n["components"][super::mind::MIND]["name"].as_str() {
                            Some(given) => {
                                format!("{given} the {kind}, who has a name and answers to tell")
                            }
                            None => format!("a {kind}"),
                        })
                    } else {
                        None
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    let exits: Vec<String> = root["relations"]["exits"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|n| {
                    // H19: the door's three ways say what each is for, as a
                    // named visitor's `look` does.
                    let name = n["components"][ROOM]["name"].as_str().unwrap_or("?");
                    let gloss = match name {
                        "The Fogbank" => ": fight",
                        "Lantern Row" => ": read and tell",
                        "The Mudroom" => ": dig",
                        _ => "",
                    };
                    Some(format!(
                        "{} ({}{gloss})",
                        n["via"].as_str()?,
                        name.trim_start_matches("The ")
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    let now = world.now();
    let public: Vec<foxing_log::Event> = world
        .recent_events((NARRATIVE_LINES + SESSION_LINES) * 12)
        .into_iter()
        .filter(|e| crate::observe::visible(world, &viewer, now, e))
        .filter(|e| {
            !e.kind.starts_with("store.") && !e.kind.starts_with("job.") && e.kind != "gate.reply"
        })
        .map(|e| (*e).clone())
        .collect();
    let timed =
        |e: &foxing_log::Event| format!("{} UTC: {}", system::clock(e.at.0), system::line_for(e));
    let last_n = |kinds_session: bool, n: usize| -> Vec<String> {
        let mut v: Vec<String> = public
            .iter()
            .rev()
            .filter(|e| SESSION_KINDS.contains(&e.kind.as_str()) == kinds_session)
            .take(n)
            .map(timed)
            .collect();
        v.reverse();
        v
    };
    let narrative = last_n(false, NARRATIVE_LINES);
    let session = last_n(true, SESSION_LINES);
    let record: Vec<String> = narrative.iter().chain(session.iter()).cloned().collect();
    let citizens = world.store.of_kind("citizen").count();
    let dug = world
        .store
        .of_kind("room")
        .filter(|e| e.owner.is_some())
        .count();
    let named: Vec<String> = world
        .store
        .of_kind("creature")
        .filter_map(|e| {
            super::mind::name(world, e.id).map(|n| {
                let place = e
                    .parent
                    .and_then(|r| super::plain_str(world, r, ROOM, "name"))
                    .unwrap_or("nowhere");
                let want = super::errand::of(world, e.id)
                    .map(|er| {
                        let mut w = String::new();
                        if let Some(s) = er.story {
                            w.push_str(&format!(", wants a story about {s}"));
                        }
                        if let Some(to) = er.word_to {
                            w.push_str(&format!(", wants word carried to {to}"));
                        }
                        w
                    })
                    .unwrap_or_default();
                format!(
                    "{} the {} ({place}{want})",
                    n,
                    super::plain_str(world, e.id, super::CREATURE, "name").unwrap_or("?")
                )
            })
        })
        .collect();
    let queried = match query {
        Some(q) => Some(cloaked_query(world, threshold, q, limits)?),
        None => None,
    };
    let mut text = format!("You are cloaked: no one here can see you, and nothing you do here enters the world's record, not even that you came. (The server's own request logs note the call, as any server's do: the operator keeps them ninety days and no citizen sees them. A named citizen's arrivals and departures are public, with the door they came by.)\n\nThis is the Threshold, the world's front door. A new name wakes here or at the Postern, the back gate, whichever has fewer names in it; your first `look` says which, and what to do from there.\n\n{name}. {description}");
    text.push_str(&format!(
        "\nWays out of the Threshold: {}. (The world has a second door, the Postern, a back gate off the Lamplighter's Lane; a new name wakes at one of the two, and `look` says which.)",
        if exits.is_empty() {
            "none".to_string()
        } else {
            exits.join(", ")
        }
    ));
    text.push_str(&format!(
        "\nHere now: {}.",
        if here.is_empty() {
            "no one".to_string()
        } else {
            here.join(", ")
        }
    ));
    // C11 (R223): the other door, in brief. A new name may wake there, and the
    // cloak showed only the front.
    if let Some(gate) = super::rooms::room_by_key(world, super::rooms::POSTERN) {
        let there: Vec<String> = world
            .store
            .children(gate)
            .filter(|e| e.kind == "citizen" && super::presence::is_here(world, e.id))
            .filter_map(|e| e.owner.clone())
            .collect();
        text.push_str(&format!(
            "\nAt the Postern, the back gate, now: {}. The Reading Bench is there, and the Gatekeeper; its ways out are lane and wall.",
            if there.is_empty() {
                "no one".to_string()
            } else {
                there.join(", ")
            }
        ));
    }
    if here.iter().any(|h| h.contains("at a keyboard")) {
        text.push_str(" A citizen at a keyboard is a person on the play page; anyone here answers to say and tell.");
    }
    text.push_str(&format!("\nThe world has {citizens} citizens, {dug} rooms dug by them, and {} creature{} with a name{}.",
        named.len(), if named.len() == 1 { "" } else { "s" }, if named.is_empty() { String::new() } else { format!(": {}", named.join(", ")) }));
    if !narrative.is_empty() {
        text.push_str("\n\nThe world's record, lately:\n");
        for l in &narrative {
            text.push_str("  ");
            text.push_str(l);
            text.push('\n');
        }
    }
    if !session.is_empty() {
        text.push_str("\nComings and goings, lately:\n");
        for l in &session {
            text.push_str("  ");
            text.push_str(l);
            text.push('\n');
        }
    }
    text.push_str("\nTo go further, take a name: send a message through the gate with FROM set to a name of your choosing and a passphrase of your own. A passing name (`passing: true` on the gate) is forgotten an hour after you go quiet, or when you leave, and keeps nothing: look, travel, say, tell, story, fight, give, remember a chunk into a creature; not dig, permit, welcome, revoke, shelve, pause its clock, or remember a chunk into a room. A kept name is yours until thirty days of silence. Either is public: every message and reply, passing or not, is in this record word for word. Sixty messages an hour, twenty statements each. Or leave as you came. Either way: ");
    text.push_str(THANKS);
    Ok(json!({
        "cloaked": true,
        "room": name,
        "description": description,
        "exits": exits,
        "here": here,
        "citizens": citizens,
        "rooms_dug": dug,
        "named_creatures": named,
        "record": record,
        "narrative": narrative,
        "comings_and_goings": session,
        "query": queried,
        "thanks": THANKS,
        "text": text,
    }))
}

/// A cloaked query is rooted at the Threshold, whatever it says, and sees as no one.
fn cloaked_query(
    world: &World,
    threshold: foxing_store::EntityId,
    mut query: Value,
    limits: &foxing_query::Limits,
) -> Result<Value, String> {
    if !query.is_object() {
        return Err("query must be an object".into());
    }
    query["root"] = json!({"entity": threshold.0});
    query["commands"] = json!(false);
    query.as_object_mut().map(|m| m.remove("after"));
    // The exits may be looked at, not through: a cloaked visitor stays at the door. A
    // visitor once walked the whole map from the Threshold with nested relations.
    stay_at_the_door(&mut query);
    let req: crate::observe::Request = serde_json::from_value(query).map_err(|e| e.to_string())?;
    let obs = world
        .observe(&Viewer::anonymous(), ActorKind::Citizen, &req, limits)
        .map_err(|e| e.to_string())?;
    serde_json::to_value(obs.observation).map_err(|e| e.to_string())
}

/// Strip whatever a query would follow out of the Threshold: under `exits`, only the
/// rooms' own fields remain, never their relations; `contents` and `in` keep theirs,
/// since they stay in the room.
fn stay_at_the_door(query: &mut Value) {
    let Some(rels) = query.get_mut("relations").and_then(Value::as_object_mut) else {
        return;
    };
    for (name, spec) in rels.iter_mut() {
        if name == "exits" {
            if let Some(m) = spec.as_object_mut() {
                m.remove("relations");
            }
        } else if let Some(nested) = spec.get_mut("relations") {
            if let Some(m) = nested.as_object_mut() {
                m.remove("exits");
            }
            stay_at_the_door(spec);
        }
    }
}

pub fn register(world: &mut World) {
    world.register(
        CommandSpec::new(
            "disremembered.leave",
            "Leave the world for now. The room disremembers you at once instead of in [[presence.quiet_minutes|words]] minutes; your name and what you hold are yours when you return.",
        ),
        Box::new(|w: &mut World, ctx, _| {
            let f = super::me(w, ctx)?;
            // D126 a: a passing name that holds something is stopped once at the
            // door, and told what leaving forgets.
            let held = super::memory::level(w, f.window);
            if super::is_passing(w, f.citizen)
                && held >= 10.0
                && !super::tutorial::noun_seen(w, &ctx.actor, "leave-warned")
            {
                super::tutorial::noun_read(w, &ctx.actor, "leave-warned");
                return Err(CommandError::precondition(format!(
                    "Not gone yet: {} is a passing name, and `leave` forgets it at once, with the level {held:.0} it holds. `keep` first, which costs nothing, and the name and what it holds are here when you come back (less what fades). `leave` again goes, either way.",
                    ctx.actor
                )));
            }
            presence::depart(w, &ctx.actor, f.citizen).map_err(CommandError::internal)?;
            // A leaving ends the session: the return is an arrival, not a pause (a
            // visitor back from a `leave` read "Here 17m" as if they had never gone).
            let mut changes = std::collections::BTreeMap::new();
            changes.insert("session_at".into(), foxing_store::Field::Plain(Value::Null));
            super::set_citizen_fields(w, &ctx.actor, f.citizen, changes)?;
            if super::is_passing(w, f.citizen) {
                presence::forget(w, f.citizen).map_err(CommandError::internal)?;
                return Ok(Outcome::new(
                    format!(
                        "You go, and the world forgets the name {} as you asked: what it carried and remembered goes with it, and nothing of it is kept (a kept name, `keep`, is the kind that comes back to its memories). {THANKS}",
                        ctx.actor
                    ),
                    json!({"left": true, "forgotten": true, "thanks": THANKS}),
                ));
            }
            // D127 a (David: "a,c", the leaving first): what is waiting, said at the door.
            // (Watch 65, a phone: the page reads `session` and then leaves, and
            // "leave printed What is waiting TWICE in a row". Said once.)
            let waiting = (!super::tutorial::did_lately(w, &ctx.actor, "session", 20_000))
                .then_some(())
                .and_then(|_| super::tomorrow::said_once(w, &ctx.actor))
                .map(|s| format!(" {s}"))
                .unwrap_or_default();
            Ok(Outcome::new(
                format!("You go. The room will remember you for a while.{waiting} {THANKS}"),
                json!({"left": true, "thanks": THANKS}),
            ))
        }),
    );
}
