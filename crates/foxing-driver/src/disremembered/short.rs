//! Two things said about every reply, in one place (Watch 164, the clarity hunt:
//! 671 unclear lines; "the one thing needed is buried" on every seat, and 188 of
//! the lines were a word never explained).
//!
//! - **In short** (David, 12-23: "build all 3"): a reply that runs long opens with
//!   one plain line of what happened and what it paid or cost, made from the
//!   command's own result and not from its prose. The page folds the rest under it.
//! - **A word met for the first time**: the first reply to a name that uses one of
//!   the world's own words carries one line saying what the word means, once a
//!   name, one word a reply.

use crate::world::World;
use serde_json::{json, Value};

/// The one line, where the result has one to give.
pub fn headline(verb: &str, result: &Value, summary: &str) -> Option<String> {
    // A short reply is its own headline.
    if summary.split_whitespace().count() < 60 {
        return None;
    }
    let num = |k: &str| result[k].as_f64();
    let text = |k: &str| result[k].as_str().unwrap_or("");
    let verb = verb.to_lowercase();
    match verb.as_str() {
        "story" | "ballad" | "jest" | "eulogy" | "retell" | "beseech" => {
            let paid = num("xp")?;
            let who = if text("name").is_empty() {
                "the listener"
            } else {
                text("name")
            };
            let rest = if result["missed"] == true {
                " It was not the story it wanted."
            } else if summary.contains("the rest of a wanted story's pay follows") {
                " If it is the story it wanted, the rest of a wanted story's pay follows within a minute or so."
            } else {
                ""
            };
            let rest = if summary.contains("Not the one it wanted") {
                " It was not the story it wanted."
            } else {
                rest
            };
            if result["killed"] == true {
                return Some(format!(
                    "Your telling felled it, and paid {paid:.1} XP. More is said below."
                ));
            }
            Some(format!("Told to {who}, and paid {paid:.1} XP now.{rest}"))
        }
        "attack" if result["killed"] == true => {
            let xp = num("xp")?;
            // (Watch 165, three seats: "1.3 XP" where an errand paid 6 more.)
            Some(format!(
                "You felled the {}: {xp:.1} XP for the kill{}.{}",
                text("creature"),
                num("hp")
                    .map(|h| format!(", and you have {h:.0} hit points"))
                    .unwrap_or_default(),
                if summary.contains("That was an errand of") {
                    " AN ERRAND WAS PAID TOO: its pay is said below."
                } else {
                    ""
                }
            ))
        }
        "flyting" => {
            let (mine, theirs) = (num("mine")?, num("theirs")?);
            Some(format!(
                "Flyting {}: your line {mine:.0}, theirs {theirs:.0}.",
                if result["won"] == true { "WON" } else { "lost" }
            ))
        }
        "retreat" => {
            let via = result["fled"].as_str()?;
            // (Watch 165, three seats: the line left out the blow and what waited.)
            Some(format!(
                "Out of the fight and the room, by the {via} door, to {}{}{}.{}",
                text("room"),
                num("taken")
                    .filter(|t| *t > 0.0)
                    .map(|t| format!("; the parting blow took {t:.0}"))
                    .unwrap_or_default(),
                num("hp")
                    .map(|h| format!("; you have {h:.0} hit points"))
                    .unwrap_or_default(),
                if summary.contains("seen you") {
                    " SOMETHING THERE HAS SEEN YOU."
                } else {
                    ""
                }
            ))
        }
        _ => None,
    }
}

/// The world's own words, and what each means. Each is a claim about the world:
/// change a rule and change its line here.
const WORDS: &[(&[&str], &str)] = &[
    (&["chunk", "chunks"], "CHUNK: one memory you hold. Your level is the sum of what your chunks are worth, and they fade (`chunks` lists them)."),
    (&["sized"], "SIZED: what you earn is scaled by your level, and comes smaller the higher you stand (`help level`)."),
    (&["rung"], "RUNG: a rank that a count earns (things told, kinds felled); a teller's rung does not fade."),
    (&["flyting", "flyted"], "FLYTING: a duel of insults in one line each; the better line takes a memory from the other (`help flyting`)."),
    (&["errand", "errands"], "ERRAND: a task a door of the world sets, paid whole, once a visit (`ladder` lists them)."),
    (&["vividity", "vivid"], "VIVIDITY: how hard-won a memory was, from 0 to 1."),
    (&["shaken"], "SHAKEN: after a fall fewer of your strikes land, for a few minutes (`rest` says how many)."),
    (&["cell", "cells"], "CELL: one square of a room's grid, A1 to G4; a blow lands only within the creature's reach (`help cell`)."),
    (&["disremembered", "disremembers"], "DISREMEMBERED: a room forgets a name ten minutes after its last word, and the name's clock stops until it acts again."),
];

/// One line for the first of the world's words in this reply that this name has
/// not been told. Kept on the name, so it is said once.
pub fn gloss(world: &mut World, actor: &str, summary: &str) -> Option<String> {
    super::find_citizen(world, actor)?;
    let low = summary.to_lowercase();
    let has = |w: &str| low.split(|c: char| !c.is_alphabetic()).any(|t| t == w);
    let mut st = super::tutorial::state(world, actor);
    let mut told: Vec<Value> = st["glossed"].as_array().cloned().unwrap_or_default();
    let (keys, line) = WORDS.iter().find(|(keys, _)| {
        keys.iter().any(|k| has(k)) && !told.iter().any(|t| t.as_str() == Some(keys[0]))
    })?;
    told.push(json!(keys[0]));
    st["glossed"] = json!(told);
    super::tutorial::write(world, actor, st).ok()?;
    Some(format!("(A word of this world, said once: {line})"))
}
