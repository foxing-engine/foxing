//! A session, and the words that reached you.
//!
//! A session begins when a name arrives (logs in, or acts again after the room had
//! disremembered them): the moment, the level and the log's position are kept on the
//! citizen, and `session` reads what has happened since, as a person leaving a table
//! would want it: how long, what the level did, what was earned, lost, dug, told,
//! written, said. The play page says it on `leave`.
//!
//! `messages` is the record of what was said to you, late or not: a `tell` that
//! reached you, one left for you while you were away, a creature's answer, the
//! Docent's. The owner once thought his were lost; they had been delivered once, at
//! the top of an arrival, and never shown again.

use super::{plain_num, CITIZEN};
use crate::world::World;
use foxing_log::Actor;
use foxing_registry::{ActorKind, Args, CommandError, CommandSpec, Outcome, ParamType};
use foxing_store::Field;
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// How many events back `messages` looks.
const MESSAGES_SPAN: usize = 8000;
const MESSAGES_DEFAULT: usize = 12;
const MESSAGES_MAX: usize = 40;
/// A silence of your own inside a session long enough to say (R135).
const QUIET_SAID_MS: i64 = 10 * 60_000;

/// A session begins: kept on the citizen for `session` to read against.
pub fn begin(world: &mut World, actor: &str) -> Result<(), String> {
    let Some(f) = super::find_citizen(world, actor) else {
        return Ok(());
    };
    let head = world
        .log
        .head(&world.id)
        .ok()
        .flatten()
        .map(|s| s.0)
        .unwrap_or(0);
    let mut changes = BTreeMap::new();
    // R116: the session before this one, kept, so `session` after a long quiet does
    // not erase the hour spent in the house before it.
    if let Some(prev_at) = super::plain_num(world, f.citizen, super::CITIZEN, "session_at") {
        let quiet_since =
            super::plain_num(world, f.citizen, super::presence::PRESENCE, "last_act_at")
                .or_else(|| {
                    super::plain_num(world, f.citizen, super::presence::PRESENCE, "gone_at")
                })
                .map(|t| t as i64)
                .unwrap_or(world.now().0);
        changes.insert("prev_session_at".into(), Field::Plain(json!(prev_at)));
        changes.insert("prev_session_end".into(), Field::Plain(json!(quiet_since)));
    }
    changes.insert("session_at".into(), Field::Plain(json!(world.now().0)));
    changes.insert(
        "session_level".into(),
        Field::Plain(json!(super::memory::level(world, f.window))),
    );
    changes.insert("session_seq".into(), Field::Plain(json!(head)));
    super::set_citizen_fields(world, actor, f.citizen, changes).map_err(|e| e.to_string())
}

/// The level a session begins at, read again once the name's window is whole.
pub fn level_now(world: &mut World, actor: &str) -> Result<(), String> {
    let Some(f) = super::find_citizen(world, actor) else {
        return Ok(());
    };
    let mut changes = BTreeMap::new();
    changes.insert(
        "session_level".into(),
        Field::Plain(json!(super::memory::level(world, f.window))),
    );
    super::set_citizen_fields(world, actor, f.citizen, changes).map_err(|e| e.to_string())
}

fn ago(world: &World, at: i64) -> String {
    let ms = (world.now().0 - at).max(0);
    // (Watch 70, the gate: "the same line stayed 'just now' over several polls, so
    // I could not tell its age", with a rope's minute running.)
    if ms < 10_000 {
        "just now".to_string()
    } else if ms < 60_000 {
        format!("{}s ago", ms / 1000)
    } else {
        format!("{} ago", super::combat::human(ms))
    }
}

/// What has happened since you arrived, as a line.
pub fn summary(world: &World, actor: &str) -> Result<Outcome, CommandError> {
    let f = super::find_citizen(world, actor)
        .ok_or_else(|| CommandError::precondition(format!("{actor} has not arrived.")))?;
    let at =
        plain_num(world, f.citizen, CITIZEN, "session_at").unwrap_or(world.now().0 as f64) as i64;
    let level0 = plain_num(world, f.citizen, CITIZEN, "session_level").unwrap_or(0.0);
    let seq0 = plain_num(world, f.citizen, CITIZEN, "session_seq").unwrap_or(0.0) as u64;
    let level = super::memory::level(world, f.window);
    let events = world
        .log
        .read_all(&world.id, foxing_log::Cursor { after: seq0 })
        .unwrap_or_default();
    let window = f.window.0;
    let mut n = BTreeMap::new();
    let mut bump = |k: &str| *n.entry(k.to_string()).or_insert(0usize) += 1;
    // R135: the longest silence of your own inside the session, said (a name quiet
    // 34 minutes for a division read "Here 37m" and nothing of the wait).
    // R246: what the falls took, beside their count.
    let mut fell_for = 0.0f64;
    let mut last_own: Option<i64> = Some(at);
    let mut quiet: Option<(i64, i64)> = None;
    for e in &events {
        let p = &e.payload;
        let mine = matches!(&e.actor, Actor::Citizen(a) if a == actor)
            || p["from"] == actor
            || p["by"] == actor
            || p["actor"] == actor;
        if mine {
            if let Some(prev) = last_own {
                let gap = e.at.0 - prev;
                if gap >= QUIET_SAID_MS && !quiet.is_some_and(|(g, _)| gap <= g) {
                    quiet = Some((gap, e.at.0));
                }
            }
            last_own = Some(e.at.0);
        }
        match e.kind.as_str() {
            "store.entity_created" if p["kind"] == "chunk" && p["parent"] == window => {
                bump("earned")
            }
            k if k == super::combat::DIED && p["citizen"] == actor => {
                fell_for += p["worth"].as_f64().unwrap_or(0.0);
                bump("falls")
            }
            // R241: the Reading Bench's one story is a story told.
            k if k == super::exchange::BENCH && p["from"] == actor => bump("stories"),
            k if k == super::building::DUG && p["by"] == actor => {
                bump("dug");
                bump("spent")
            }
            k if (k == super::building::REMEMBERED || k == super::craft::KEPT)
                && p["by"] == actor =>
            {
                // (Watch 182, a phone: "1 memory given, 1 memory spent", of one
                // memory remembered into a thing: one act, counted twice.)
                bump("given")
            }
            k if k == super::craft::MADE && p["by"] == actor => {
                bump("made");
                if !p["spent"].is_null() {
                    bump("spent")
                }
            }
            k if k == super::exchange::STORY && p["from"] == actor => bump("stories"),
            k if k == super::building::APPENDED && p["by"] == actor => bump("written"),
            // R189: a story is told, not said aloud (it is on the record as speech
            // so the room hears it); and a description set is a line written.
            k if k == super::speech::SAY && p["from"] == actor && p["story"] != true => {
                bump("said")
            }
            k if k == super::building::DESCRIBED && p["by"] == actor => bump("written"),
            k if k == super::speech::SAY && p["to"] == actor => bump("heard"),
            k if k == super::talk::TELL && p["to"] == actor => bump("heard"),
            k if k == super::docent::ASKED && p["from"] == actor => bump("asked"),
            // R135: the house's business counts too.
            k if k == super::conclave::PETITION && p["by"] == actor => bump("petitioned"),
            "disremembered.attended" if p["by"] == actor => bump("attended"),
            k if k == super::conclave::PETITION_MOVED && p["by"] == actor => bump("moved"),
            k if k == super::conclave::DECIDED && p["by"] == actor => bump("decided"),
            _ => {}
        }
    }
    let c = |k: &str| n.get(k).copied().unwrap_or(0);
    let plural = |k: usize, one: &str, many: &str| {
        if k == 1 {
            one.to_string()
        } else {
            many.to_string()
        }
    };
    let mut parts: Vec<String> = Vec::new();
    if c("earned") > 0 {
        parts.push(format!(
            "{} {} earned",
            c("earned"),
            plural(c("earned"), "memory", "memories")
        ));
    }
    if c("falls") > 0 {
        parts.push(format!(
            "{} {} (which took {:.1} XP)",
            c("falls"),
            plural(c("falls"), "fall", "falls"),
            fell_for
        ));
    }
    if c("dug") > 0 {
        parts.push(format!(
            "{} {} dug",
            c("dug"),
            plural(c("dug"), "room", "rooms")
        ));
    }
    if c("stories") > 0 {
        parts.push(format!(
            "{} {} told",
            c("stories"),
            plural(c("stories"), "story", "stories")
        ));
    }
    if c("given") > 0 {
        parts.push(format!(
            "{} {} given to a room or a thing",
            c("given"),
            plural(c("given"), "memory", "memories")
        ));
    }
    if c("made") > 0 {
        parts.push(format!(
            "{} {} made",
            c("made"),
            plural(c("made"), "thing", "things")
        ));
    }
    if c("spent") > 0 {
        parts.push(format!(
            "{} {} spent",
            c("spent"),
            plural(c("spent"), "memory", "memories")
        ));
    }
    if c("written") > 0 {
        parts.push(format!(
            "{} {} written",
            c("written"),
            plural(c("written"), "line", "lines")
        ));
    }
    if c("said") > 0 || c("heard") > 0 {
        parts.push(format!("{} said, {} heard", c("said"), c("heard")));
    }
    if c("asked") > 0 {
        parts.push(format!("{} asked of the Docent", c("asked")));
    }
    if c("petitioned") > 0 {
        parts.push(format!(
            "{} {} laid",
            c("petitioned"),
            plural(c("petitioned"), "petition", "petitions")
        ));
    }
    if c("attended") > 0 {
        parts.push("the attendance signed".to_string());
    }
    if c("moved") > 0 {
        parts.push(format!(
            "your petition moved {} {}",
            c("moved"),
            plural(c("moved"), "stage", "stages")
        ));
    }
    if c("decided") > 0 {
        parts.push(format!(
            "{} {} decided",
            c("decided"),
            plural(c("decided"), "petition", "petitions")
        ));
    }
    let delta = level - level0;
    let before = match (
        super::plain_num(world, f.citizen, super::CITIZEN, "prev_session_at"),
        super::plain_num(world, f.citizen, super::CITIZEN, "prev_session_end"),
    ) {
        (Some(p0), Some(p1)) if (world.now().0 - p1 as i64) < 24 * 3_600_000 && p1 > p0 => format!(
            // (The clock, as the line before it says it: "from 2026-12-08T04:54:23Z"
            // stood beside "since 07:37 UTC".)
            " Back after {} quiet; before that, here {} (from {} UTC).",
            super::combat::human((at - p1 as i64).max(0)),
            super::combat::human((p1 - p0).max(0.0) as i64),
            &crate::gate::iso_second(foxing_time::Timestamp(p0 as i64))[11..16]
        ),
        _ => String::new(),
    };
    let quiet_said = quiet
        .map(|(gap, end)| {
            format!(
                " Quiet {} of that, until {}.",
                super::combat::human(gap),
                ago(world, end)
            )
        })
        .unwrap_or_default();
    let text = format!(
        "Here {} (since {} UTC).{before}{quiet_said} Level {:.1} \u{2192} {:.1}{}. {}",
        super::combat::human((world.now().0 - at).max(0)),
        // The clock time, not the same span twice ("Here 2m 45s (since 2m 45s ago)").
        &crate::gate::iso_second(foxing_time::Timestamp(at))[11..16],
        level0,
        level,
        // ("(-0.0)" said nothing, and said it with a minus.)
        if delta.abs() < 0.05 {
            String::new()
        } else {
            format!(" ({}{delta:.1})", if delta >= 0.0 { "+" } else { "" })
        },
        if parts.is_empty() {
            "Nothing yet; the room is waiting.".to_string()
        } else {
            format!("Since you arrived: {}.", parts.join(", "))
        }
    );
    Ok(Outcome::new(
        text,
        json!({"since": at, "ms": (world.now().0 - at).max(0), "level_then": level0, "level": level, "counts": n}),
    ))
}

/// The words that reached you. The rows are oldest first; the text is newest first,
/// since a batch caps a statement's answer at twelve lines and the line the cap cut
/// was the newest (11-17: a captain's strike minute, read as not delivered).
pub fn messages(world: &World, actor: &str, count: usize) -> Outcome {
    let count = count.clamp(1, MESSAGES_MAX);
    let recent = world.recent_events(MESSAGES_SPAN);
    let mut rows: Vec<Value> = Vec::new();
    for e in &recent {
        let p = &e.payload;
        let row = match e.kind.as_str() {
            k if k == super::speech::SAY && p["to"] == actor && p["from"] != actor => {
                let from = p["from"].as_str().unwrap_or("?");
                let who = if p["creature"].is_null() {
                    from.to_string()
                } else {
                    format!("{from} (a creature)")
                };
                json!({"at": e.at.0, "from": who, "text": p["text"], "kind": "said"})
            }
            k if k == super::talk::TELL && p["to"] == actor => {
                // R241: the room the word was left from, by name, while it stands.
                let room = p["room"]
                    .as_u64()
                    .and_then(|r| {
                        super::plain_str(world, foxing_store::EntityId(r), super::ROOM, "name")
                    })
                    .map(str::to_string);
                json!({"at": e.at.0, "from": p["from"], "text": p["text"], "kind": "left", "re": p["re"], "room": room})
            }
            k if k == super::combat::NARRATIVE
                && p["to"] == actor
                && p["text"].as_str().is_some_and(|t| {
                    t.starts_with("The Docent: ")
                        || t.starts_with("The Docent finds you")
                        || t.starts_with("The Docent comes back")
                        || t.starts_with("The Docent shakes its head")
                }) =>
            {
                json!({"at": e.at.0, "from": "the Docent", "text": p["text"], "kind": "docent"})
            }
            k if k == super::combat::NARRATIVE
                && p["to"] == actor
                && p["text"].as_str().is_some_and(|t| {
                    t.starts_with("Upon your petition")
                            // D79, D81, D84: the house's blot with its reason, a
                            // commendation, a ruling, a note left in a room of yours.
                            || t.starts_with("A blot of ink")
                            || t.starts_with("A tipstaff you have never seen")
                            || t.starts_with("The Conclave's ruling upon your petition")
                            || t.contains(" left a note on the floor of ")
                            // D88 b: a resident's later answer, kept for one who
                            // was not looking when it landed.
                            || t.contains(" has been thinking about what you said, and says: ")
                            || t.starts_with("Word from the Kept House finds you")
                            // Watch 44: the half of a wanted story's pay that comes a
                            // minute later was not kept, and an agent hunted for it.
                            || t.contains(" has thought about your story (")
                            || t.contains(" has turned your story over (")
                }) =>
            {
                json!({"at": e.at.0, "from": "the Conclave", "text": p["text"], "kind": "conclave"})
            }
            // D33: what a creature made of a story weighed against its meaning
            // comes minutes after the telling, to wherever the teller is, or is not.
            k if k == super::combat::NARRATIVE
                && p["to"] == actor
                && p["text"].as_str().is_some_and(|t| {
                    t.contains(" has turned your story over (")
                        || t.contains(" has not weighed your story after all")
                        // (Watch 70, a phone: a half left with the echo was ended
                        // and paid, and "`messages` said nothing about it".)
                        || t.contains(" You told it together. ")
                        || t.contains(" You rang it together. ")
                        || t.contains(" has turned the other at ")
                }) =>
            {
                json!({"at": e.at.0, "from": "a creature", "text": p["text"], "kind": "docent"})
            }
            _ => continue,
        };
        rows.push(row);
    }
    let total = rows.len();
    if rows.len() > count {
        rows.drain(..rows.len() - count);
    }
    let text = if rows.is_empty() {
        "No words have reached you in a while. `tell <name> \"…\"` leaves one for someone; theirs come here.".to_string()
    } else {
        let lines: Vec<String> = rows
            .iter()
            .rev()
            .map(|r| {
                let when = ago(world, r["at"].as_i64().unwrap_or(0));
                match r["kind"].as_str() {
                    // C3: an answer from the Dead Letter Office names what it answers.
                    Some("left") if r["re"]["for"].is_string() => format!(
                        "{when}: {} answered the word you left for {} (\"{}\") from the Dead Letter Office: \"{}\"",
                        r["from"].as_str().unwrap_or("?"),
                        r["re"]["for"].as_str().unwrap_or("?"),
                        r["re"]["text"].as_str().unwrap_or(""),
                        r["text"].as_str().unwrap_or("")
                    ),
                    Some("left") => format!(
                        "{when}: {} left word for you{}: \"{}\"",
                        r["from"].as_str().unwrap_or("?"),
                        r["room"]
                            .as_str()
                            .map(|n| format!(" from {n}"))
                            .unwrap_or_default(),
                        r["text"].as_str().unwrap_or("")
                    ),
                    Some("docent") | Some("conclave") => {
                        format!("{when}: {}", r["text"].as_str().unwrap_or(""))
                    }
                    _ => format!(
                        "{when}: {} said to you, \"{}\"",
                        r["from"].as_str().unwrap_or("?"),
                        r["text"].as_str().unwrap_or("")
                    ),
                }
            })
            .collect();
        format!(
            "Words for you, the last {} of {total}, newest first:\n{}",
            rows.len(),
            lines.join("\n")
        )
    };
    Outcome::new(text, json!({"messages": rows, "total": total}))
}

pub fn register(world: &mut World) {
    world.register(
        CommandSpec::new(
            "disremembered.session",
            "What has happened since you arrived: how long you have been here, what your level did, what you earned, lost, dug, told, wrote and said. A read.",
        )
        .allowed(&[ActorKind::Citizen, ActorKind::Admin]),
        Box::new(|w: &mut World, ctx, _args: &Args| {
            // D127 a: and what is waiting, with its hours.
            let mut out = summary(w, &ctx.actor)?;
            if let Some(s) = super::tomorrow::said_once(w, &ctx.actor) {
                out.summary.push(' ');
                out.summary.push_str(&s);
            }
            Ok(out)
        }),
    );
    world.register(
        CommandSpec::new(
            "disremembered.messages",
            "The words that reached you, newest first: what was said to you here, what was left for you while you were away, a creature's answers, the Docent's. A read.",
        )
        .param("count", ParamType::Integer, false, "how many, 12 by default, 40 at most")
        .allowed(&[ActorKind::Citizen, ActorKind::Admin]),
        Box::new(|w: &mut World, ctx, args: &Args| {
            let count = args.int("count").unwrap_or(MESSAGES_DEFAULT as i64).max(1) as usize;
            Ok(messages(w, &ctx.actor, count))
        }),
    );
}
