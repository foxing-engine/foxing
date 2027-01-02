//! D51 c (David, 12-05): a want is met by what a story is ABOUT, read by a model, and
//! not by a word of the want appearing in it ("a candle and a chair in a room" was
//! paid double as "a warm cup of tea in an empty room").
//!
//! While the Docent's model is listening, a story told to a creature with a want
//! goes to be read. A story that carries the want's words is heard as the wanted one
//! at once, as before, but only the plain half of its pay is given: the doubling is
//! held until the reading says the story is about the want (2 or 3 of 3). A story
//! that carried none of the words and is about the want all the same is paid the
//! doubling too, and the want is met. If no reading comes (the model asleep), the
//! words decide, as they did. While the model is not listening at all, nothing here
//! runs and the words decide at once.

use super::{mind, Curves};
use crate::world::World;
use foxing_registry::{ActorKind, Args, CommandError, CommandSpec, Outcome, ParamType};
use foxing_store::EntityId;
use serde_json::{json, Value};
use std::collections::BTreeMap;

const JOB_SLEPT: &str = "disremembered.wanted_slept";
/// A want was read: `{id, from, creature, name, score, by_words, paid}`. Public.
pub const READ: &str = "disremembered.want_read";
const KEPT: usize = 60;
const STORY_MAX: usize = 1500;

fn list(world: &World) -> Vec<Value> {
    super::docent::field(world, "wanting")
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
}

/// Whether a reading will come: the model is listening.
pub fn reading(world: &World) -> bool {
    super::meaning::awake(world)
}

/// A story goes to be read against the want. `held` is the doubling not yet paid
/// (the plain pay over again, times what a wanted story is worth tonight);
/// `by_words` is whether the want's own words were in it.
pub fn ask(
    world: &mut World,
    actor: &str,
    creature: EntityId,
    want: &str,
    text: &str,
    held: f64,
    by_words: bool,
) -> Result<(), CommandError> {
    let mut l = list(world);
    let id = l.iter().filter_map(|j| j["id"].as_u64()).max().unwrap_or(0) + 1;
    let story: String = text.trim().chars().take(STORY_MAX).collect();
    l.push(json!({"id": id, "from": actor, "creature": creature.0, "name": mind::display(world, creature),
                  "want": want, "story": story, "held": held, "by_words": by_words,
                  "at": world.now().0, "done": Value::Null}));
    if l.len() > KEPT {
        l.drain(..l.len() - KEPT);
    }
    let mut changes = BTreeMap::new();
    changes.insert("wanting".into(), json!(l));
    super::docent::write(world, changes).map_err(CommandError::precondition)?;
    let due = world.now().plus(foxing_time::Duration::seconds(
        super::meaning::SLEPT_AFTER_S,
    ));
    world
        .schedule_once(JOB_SLEPT, due, json!({"id": id}), |p| p["id"] == id)
        .map_err(CommandError::precondition)?;
    Ok(())
}

/// For the tool: the stories waiting to be read against a want.
pub fn pending(world: &World) -> Vec<Value> {
    let now = world.now().0;
    list(world)
        .iter()
        .filter(|j| j["done"].is_null())
        .filter(|j| j["at"].as_i64().is_some_and(|at| now - at < super::meaning::SLEPT_AFTER_S * 1000))
        .map(|j| {
            let creature = EntityId(j["creature"].as_u64().unwrap_or(0));
            json!({
                "id": j["id"], "want": j["want"], "story": j["story"],
                "creature": {"name": j["name"], "kind": super::plain_str(world, creature, super::CREATURE, "name")},
            })
        })
        .collect()
}

/// R375: what is held for this name while a story of its is being read against a
/// want: `(who is weighing it, the doubling held)`. A level read in that minute is
/// short of what the telling comes to, and nothing but the telling's own reply
/// said so (Watch 67 left: "a level said while a wanted story's other half is on
/// its way").
pub fn held_for(world: &World, actor: &str) -> Vec<(String, f64)> {
    let now = world.now().0;
    list(world)
        .iter()
        .filter(|j| j["done"].is_null() && j["from"] == actor)
        .filter(|j| {
            j["at"]
                .as_i64()
                .is_some_and(|at| now - at < super::meaning::SLEPT_AFTER_S * 1000)
        })
        .filter_map(|j| {
            let held = j["held"].as_f64().filter(|h| *h > 0.05)?;
            // D143 a: at the size it will come at for this name.
            let held = super::memory::sized_told(world, actor, held, false)
                .max(super::exchange::WANTED_REST_LEAST);
            Some((j["name"].as_str().unwrap_or("a creature").to_string(), held))
        })
        .collect()
}

/// R375: and the sentence that says so, for `chunks`, `waiting` and the card.
pub fn held_said(world: &World, actor: &str) -> Option<String> {
    let held = held_for(world, actor);
    let sum: f64 = held.iter().map(|h| h.1).sum();
    let who = match held.len() {
        0 => return None,
        1 => held[0].0.clone(),
        n => format!(
            "{} and {}",
            held[..n - 1]
                .iter()
                .map(|h| h.0.clone())
                .collect::<Vec<_>>()
                .join(", "),
            held[n - 1].0
        ),
    };
    Some(format!(
        "{who} {} still weighing {} of yours: {sum:.1} more is held on it, and follows within a few minutes if the story is about what it wanted (your level does not count it until then)",
        if held.len() == 1 { "is" } else { "are" },
        if held.len() == 1 { "a story" } else { "stories" }
    ))
}

/// What a reader says a story lacked, kept only if every word of it is a word of the
/// want itself, and short: the part of the want that was not in the story.
fn lacking(want: &str, said: &str) -> Option<String> {
    let words = |s: &str| -> Vec<String> {
        s.split(|c: char| !c.is_alphanumeric() && c != '\'')
            .filter(|w| !w.is_empty())
            .map(str::to_lowercase)
            .collect()
    };
    let of_want = words(want);
    let said_words = words(said);
    if said_words.is_empty()
        || said_words.len() > 10
        || said_words.len() >= of_want.len().max(2)
        || !said_words.iter().all(|w| of_want.contains(w))
    {
        return None;
    }
    Some(said_words.join(" "))
}

/// How a story told for a creature's want stands with it, for the line that says
/// whether it knows the teller: `Some(false)` while the reading is not in, and
/// `Some(true)` when it came back short of the want. None when the last story this
/// name told for a want of this creature's was the one it wanted, or none was read.
pub fn short_of(world: &World, creature: EntityId, actor: &str) -> Option<bool> {
    let now = world.now().0;
    let l = list(world);
    let j = l
        .iter()
        .rev()
        .find(|j| j["from"] == actor && j["creature"] == creature.0 && j["by_words"] == true)?;
    if j["done"].is_null() {
        return j["at"]
            .as_i64()
            .is_some_and(|at| now - at < super::meaning::SLEPT_AFTER_S * 1000)
            .then_some(false);
    }
    j["score"].as_u64().filter(|s| *s < 2).map(|_| true)
}

/// D139 b (David, 12-11): a story read as close or not close does not begin a
/// creature's hour with its teller; the want stays at double until one is the
/// story it wanted. When each such story of `actor`'s to `creature` was told, in
/// the hour past: the hour's own rules leave those out.
pub fn read_short(world: &World, actor: &str, creature: EntityId) -> Vec<i64> {
    let now = world.now().0;
    super::lately::events(world, READ)
        .iter()
        .filter(|e| {
            e.payload["from"] == actor
                && e.payload["creature"] == creature.0
                && e.payload["about"] == false
        })
        .filter_map(|e| e.payload["told_at"].as_i64())
        .filter(|t| now - t < super::exchange::STORY_COOLDOWN_MS)
        .collect()
}

/// D209 a (David, 01-01: "d209:a"): the theme is the rule. A story that had none
/// of a want's words, and was read as about it all the same, is the wanted story
/// like any other, and BEGINS the creature's hour with its teller. (Watches 188
/// and 189, a writer, 53 tellings: such a story was paid double and began no
/// hour, so one listener paid double seven times in an hour.) When each such
/// story of `actor`'s to `creature` was told, in the hour past.
pub fn read_about(world: &World, actor: &str, creature: EntityId) -> Vec<i64> {
    let now = world.now().0;
    super::lately::events(world, READ)
        .iter()
        .filter(|e| {
            e.payload["from"] == actor
                && e.payload["creature"] == creature.0
                && e.payload["about"] == true
                && e.payload["by_words"] == false
        })
        .filter_map(|e| e.payload["told_at"].as_i64())
        .filter(|t| now - t < super::exchange::STORY_COOLDOWN_MS)
        .collect()
}

/// The reading is in (or never came: `score` None, and the words decide).
fn settle(
    world: &mut World,
    id: u64,
    score: Option<u64>,
    missing: Option<&str>,
    curves: &Curves,
) -> Result<String, CommandError> {
    let mut l = list(world);
    let Some(j) = l.iter_mut().find(|j| j["id"] == id) else {
        return Err(CommandError::precondition(format!(
            "No story {id} is being read against a want."
        )));
    };
    if !j["done"].is_null() {
        return Err(CommandError::precondition(format!(
            "Story {id} was read already."
        )));
    }
    let told_at = j["at"].as_i64();
    let (from, creature, name, want, story, held, by_words) = (
        j["from"].as_str().unwrap_or("").to_string(),
        EntityId(j["creature"].as_u64().unwrap_or(0)),
        j["name"].as_str().unwrap_or("It").to_string(),
        j["want"].as_str().unwrap_or("").to_string(),
        j["story"].as_str().unwrap_or("").to_string(),
        j["held"].as_f64().unwrap_or(0.0),
        j["by_words"] == true,
    );
    j["done"] = json!(world.now().0);
    j["score"] = json!(score);
    // (Watch 69, the gate: a story on the stated want was "close: it had the words
    // of what it wanted and was about something else. It never says what was
    // missing." The reader may name the part of the want it did not find, and only
    // in the want's own words: nothing a story said can come back through it.)
    // (Watch 180, three seats: a story that opened "The last of the night buses"
    // was told "What it did not find in it: the last of." The reading stands; a
    // thing the story has, word for word, is not named as what it lacked.)
    let missing = missing
        .and_then(|m| lacking(&want, m))
        .filter(|m| !story.to_lowercase().contains(&m.to_lowercase()));
    let lacked = missing
        .as_deref()
        // (Watch 182: "What it did not find in it: the last of.", a part of the
        // want's words read as a broken sentence.) The words are quoted.
        // (Watch 188, a writer: "it had the words of what it wanted… What it
        // did not find in it: “the last of”": "had the words, or lacked them?")
        // What was not found is what the story was to be ABOUT.
        .map(|m| format!(" It did not find the story to be about \u{201c}{m}\u{201d}: the words were there, and the story was of something else."))
        .unwrap_or_default();
    let mut changes = BTreeMap::new();
    changes.insert("wanting".into(), json!(l));
    super::docent::write(world, changes).map_err(CommandError::precondition)?;
    let about = match score {
        Some(s) => s >= 2,
        None => by_words,
    };
    let gist = super::exchange::gist(&story);
    // (Written before the verdict is worded: D139 b's line says how the hour
    // stands with this reading counted.)
    let paid = if about && held >= 0.5 && super::find_citizen(world, &from).is_some() {
        held
    } else {
        0.0
    };
    let _ = world.note(
        foxing_log::Actor::Driver,
        READ,
        json!({"id": id, "from": from, "creature": creature.0, "name": name, "score": score, "by_words": by_words, "paid": paid, "about": about, "told_at": told_at}),
    );
    let said = if about && held >= 0.5 {
        match super::find_citizen(world, &from) {
            Some(f) => {
                // D188 c: the rest of a wanted story is never under 2.
                let held = super::memory::sized_told(world, &from, held, false)
                    .max(super::exchange::WANTED_REST_LEAST);
                let c = super::memory::earn_chunk(
                    world,
                    &from,
                    f.window,
                    &format!("telling {name} the story it wanted"),
                    held,
                    0.5,
                    curves,
                )?;
                // Not heard for its words: the want is met now, if it still stands.
                if !by_words
                    && super::errand::of(world, creature)
                        .and_then(|e| e.story)
                        .as_deref()
                        == Some(want.as_str())
                {
                    super::errand::meet_story(world, &from, creature)?;
                }
                // D209 a: and its hour with the teller began with it.
                let hour = if by_words {
                    String::new()
                } else {
                    match super::exchange::meter(world, &from, creature) {
                        super::exchange::Meter::Double => String::new(),
                        m => format!(
                            " Its hour with you began with that story, so its want is now, {}.",
                            m.said(world, &from)
                        ),
                    }
                };
                format!(
                    "{name} has thought about your story (\"{gist}\"). ON WHAT IT WANTED, the story is successful: {} The rest of a wanted story's pay is yours: a memory, {}, worth {held:.1} XP.{hour}",
                    if by_words { format!("it was the one it wanted, a story about {want}.") } else { format!("it had none of the words, and it was about {want} all the same: the one it wanted.") },
                    super::called::chunk_word(world, c)
                )
            }
            None => String::new(),
        }
    } else if by_words && !about {
        // (Watch 70, the returner's worst line: a "close" under a "double", and
        // then "plain, once; double again in 59m": "a close spends the double;
        // nothing warned". D139 b, 12-11: a close no longer begins the hour, so
        // this says "still double" unless an earlier story of the hour began it.)
        let hour = match super::exchange::meter(world, &from, creature) {
            // (Watch 71: under a "double" that stayed double the verdict said
            // nothing of the hour, and the planner could not tell kept from spent.)
            // (Watches 91 and 92, four testers: "Its want is still, from you:
            // double", of a want that had turned in the minute the story was being
            // weighed; the next story was told for the old one. Where it has
            // turned, the verdict says to what.)
            m @ super::exchange::Meter::Double => match super::errand::of(world, creature).and_then(|e| e.story).filter(|now| now != &want) {
                Some(now) => format!(
                    " Its want has turned since you told that, to a story about {now}; for that one it is, {}{}.",
                    m.said(world, &from),
                    super::exchange::double_why(world, &from, creature)
                ),
                None => format!(
                    " Its want is still, {}{}.",
                    m.said(world, &from),
                    super::exchange::double_why(world, &from, creature)
                ),
            },
            m => format!(
                " Its hour with you began with that story, so its want is now, {}.",
                m.said(world, &from)
            ),
        };
        format!("{name} has thought about your story (\"{gist}\"). ON WHAT IT WANTED, the story is close: it had the words of what it wanted and was about something else.{lacked} It keeps the story, at a story's pay; the doubling is for one that is about {want}.{hour}")
    } else if score == Some(1) {
        // (Watch 47: called "close", beside a line that had heard none of its words:
        // a likeness on the surface is not close, here as in the other weighing.)
        format!("{name} has thought about your story (\"{gist}\"). ON WHAT IT WANTED, the story is not close: a thing of what it wanted is in it, and what it wanted does not happen in it.{lacked} It keeps the story, at a story's pay; the doubling is for one that is about {want}.")
    } else if score == Some(0) {
        // (David, 12-06: three lines, and every story read gets one of them.)
        format!("{name} has thought about your story (\"{gist}\"). ON WHAT IT WANTED, the story is not close: it was not about {want}. It keeps the story, at a story's pay.")
    } else {
        String::new()
    };
    if !said.is_empty() {
        super::combat::narrate(world, &from, said);
    }
    Ok(from)
}

pub fn register(world: &mut World, curves: Curves) {
    let c2 = curves.clone();
    world.on_job(
        JOB_SLEPT,
        Box::new(move |w: &mut World, job| {
            let id = job.payload["id"].as_u64().unwrap_or(0);
            if list(w).iter().any(|j| j["id"] == id && j["done"].is_null()) {
                settle(w, id, None, None, &c2).map_err(|e| e.to_string())?;
            }
            Ok(())
        }),
    );
    world.register(
        CommandSpec::new(
            "disremembered.wanted",
            "Operator. The reading of a story against the want of the creature it was told to (GET /v0/docent lists them under wanting): 0 unrelated, 1 a surface likeness, 2 the want is plainly in it, 3 it is what the story is about. At 2 or 3 the doubling held back is paid.",
        )
        .param("id", ParamType::Integer, true, "the story's id")
        .param("score", ParamType::Integer, true, "0 to 3")
        .param("missing", ParamType::String, false, "at 0 or 1: the part of the want the story lacks, in the want's own words; anything else is dropped")
        .allowed(&[ActorKind::Admin]),
        Box::new(move |w: &mut World, _ctx, args: &Args| {
            let id = args.int("id").unwrap_or(0).max(0) as u64;
            let score = args.int("score").unwrap_or(-1);
            if !(0..=3).contains(&score) {
                return Err(CommandError::precondition("A reading is 0, 1, 2 or 3."));
            }
            let to = settle(w, id, Some(score as u64), args.str("missing"), &curves)?;
            Ok(Outcome::new(format!("Read: story {id}, {score} of 3, said to {to}."), json!({"id": id, "score": score, "to": to})))
        }),
    );
}
