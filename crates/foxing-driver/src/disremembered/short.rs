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
            } else if summary.contains("the rest of the double follows") {
                " If it is the story it wanted, the rest of a wanted story's pay follows within a few minutes."
            } else {
                ""
            };
            let rest = if summary.contains("still thinking about the story itself") {
                // (Watch 172, three seats: "It was not the story it wanted" over a
                // reply that said it was still thinking, and then paid it as wanted.)
                " Its words were not in it; whether it was the story it wanted all the same is said within a minute or so."
            } else if summary.contains("Not the one it wanted") {
                " It was not the story it wanted."
            } else {
                rest
            };
            // (Watch 176, a phone, twice: "Told to Lorrin, and paid 1.0 XP now", over
            // an errand that paid 4 more behind the fold: a kill's line had it and a
            // telling's did not.)
            let errand = match summary.find("That was an errand of").and_then(|i| {
                let tail = &summary[i..];
                let end = tail.find(" XP")?;
                tail[..end].rsplit(' ').next()?.parse::<f64>().ok()
            }) {
                Some(more) => format!(" AN ERRAND WAS PAID TOO: {more:.1} XP more."),
                None if summary.contains("That was an errand of") => {
                    " AN ERRAND WAS PAID TOO: its pay is said below.".to_string()
                }
                None => String::new(),
            };
            if result["killed"] == true {
                return Some(format!(
                    "Your telling felled it, and paid {paid:.1} XP.{errand} More is said below."
                ));
            }
            Some(format!(
                "Told to {who}, and paid {paid:.1} XP now.{errand}{rest}"
            ))
        }
        "attack" if result["killed"] == true => {
            let xp = num("xp")?;
            // (Watch 165, three seats: "1.3 XP" where an errand paid 6 more.)
            Some(format!(
                "You felled the {}: {xp:.1} XP for the kill.{}",
                text("creature"),
                // (Watch 167: said of two kills and left out of two: an errand's
                // pay is not always in the kill's own words.)
                // (Watch 172, three seats: "What else it paid, if anything, is said
                // below" summarizes nothing; and the errand's figure was left out.)
                match summary.find("That was an errand of").and_then(|i| {
                    let tail = &summary[i..];
                    let end = tail.find(" XP")?;
                    tail[..end].rsplit(' ').next()?.parse::<f64>().ok()
                }) {
                    Some(more) => format!(" AN ERRAND WAS PAID TOO: {more:.1} XP more."),
                    None if summary.contains("That was an errand of") =>
                        " AN ERRAND WAS PAID TOO: its pay is said below.".to_string(),
                    None => String::new(),
                }
            ))
        }
        "flyting" => {
            let (mine, theirs) = (num("mine")?, num("theirs")?);
            // (Watch 183, a teller: "IN SHORT: Flyting WON: your line 20, theirs
            // 19." and the memory it paid only under the fold; Watch 182: "Flyting
            // lost: 19, 19", a tie unexplained.) What it paid, and whose a tie is.
            let paid = summary
                .find(" worth ")
                .and_then(|i| {
                    let tail = &summary[i + " worth ".len()..];
                    let end = tail.find(" XP")?;
                    tail[..end].trim().parse::<f64>().ok()
                })
                .map(|x| format!(" It paid {x:.0} XP."))
                .unwrap_or_default();
            let won = result["won"] == true;
            Some(format!(
                "Flyting {}: your line {mine:.0}, theirs {theirs:.0}.{}{paid}",
                if won { "WON" } else { "lost" },
                if !won && (mine - theirs).abs() < 0.5 {
                    " (A tie is not a win: it goes to the other line.)"
                } else {
                    ""
                }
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
                    .map(|h| format!("; you have {:.0} hit points", h.ceil()))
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
    (&["flyting", "flyted"], "FLYTING: a duel of insults in one line each; the better line takes a memory from the other (`help flyting`)."),
    (&["vividity", "vivid"], "VIVIDITY: how hard-won a memory was, from 0 to 1."),
    (&["shaken"], "SHAKEN: after a fall fewer of your strikes land, for a few minutes (`rest` says how many)."),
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

/// What a rule's sentence becomes once a name has had it in full this visit.
enum Later {
    /// It is left out.
    Drop,
    /// These words stand in for it.
    Say(&'static str),
    /// It is cut at the first of these words, and ends with the second.
    Cut(&'static str, &'static str),
    /// From the first of these words to the end of the second is taken out of it,
    /// and the rest stands (an aside in brackets, inside a sentence that is news).
    Snip(&'static str, &'static str),
}

/// THE RULEBOOK, SAID ONCE (David, 12-24: "laser focus on clarity... any areas
/// where we can compress while still being whimsical?"). A crawl of what 24
/// keyboard and phone seats were sent over seven Watches: 930,000 words, 168 a
/// reply, and a third of them sentences said eight times or more. The repeats are
/// not the rooms or the creatures: they are the rules, said whole at every
/// telling, every arrival and every first blow ("It will keep your words, and may
/// tell them to another named creature", 209 times; a reference slip's sentence,
/// 433). Each sentence here is said in full the number of times given, a visit,
/// and after that is left out, cut short or said in a few words. A figure, a
/// price, a warning with a clock and everything a room or a creature says are
/// not in this table: only a rule that reads the same every time.
const HUSH: &[(&str, u64, Later)] = &[
    ("How fast a memory fades:", 1, Later::Drop),
    ("Shelved in the palace it takes about", 1, Later::Drop),
    (
        "It will keep your words, and may tell them to another named creature",
        2,
        Later::Drop,
    ),
    (
        "It is weighing whether that is the story it wanted",
        2,
        Later::Say("(It is weighing it: a minute or so.)"),
    ),
    (
        "It weighs the story against the meaning it keeps too",
        2,
        Later::Drop,
    ),
    (
        "That was your first story to it, and it is judged free",
        1,
        Later::Say("(Your first to it: weighed free.)"),
    ),
    ("Struck, one fights like any other", 1, Later::Drop),
    ("The most a body holds is", 1, Later::Drop),
    (
        "Once one has seen you, every move you make in the room is answered",
        2,
        Later::Drop,
    ),
    ("One felled off its hours was caught asleep", 2, Later::Drop),
    (
        "It is night, and you have nothing to see by",
        2,
        Later::Say("It is night and you carry no light: two of your blows in three land."),
    ),
    // (A phone's walk by night, 12-28: the lit room's sentence, 27 words, at every
    // arrival; and a thing awake on the Threshold's floor, 25 words, at each of four.)
    (
        "It is night, and you see by",
        2,
        Later::Cut(", where two in three would in the dark", "."),
    ),
    (
        "Something lying here is awake: take it",
        2,
        Later::Say("Something lying here is awake."),
    ),
    (
        "Something lying here is awake and has settled",
        2,
        Later::Say("Something lying here is awake and has settled."),
    ),
    (
        "Together: a story told while one of them stands by",
        1,
        Later::Drop,
    ),
    ("nudges both figures on the hour", 1, Later::Drop),
    (
        "Each gives the way to one (the first of a kind",
        2,
        Later::Drop,
    ),
    (
        "A later miss is not said: of this second prize",
        1,
        Later::Drop,
    ),
    (
        "Each line is who, where, the opening of the story it half remembers",
        1,
        Later::Drop,
    ),
    (
        "answers each move you make with one of its own",
        2,
        Later::Drop,
    ),
    ("has one's figures", 2, Later::Drop),
    (
        "`travel` leaves by the door you name; `retreat` leaves by a door the dice pick",
        2,
        Later::Drop,
    ),
    (
        "Once the first blow lands, only `retreat` leaves",
        2,
        Later::Drop,
    ),
    (
        "new slips are pinned and a new sheet is set in the Hellbox",
        2,
        Later::Drop,
    ),
    (
        "a stooped figure in a librarian's coat",
        2,
        Later::Say(
            "The Docent, Hollis Quire, is here, and answers what is asked (`tell docent \"…\"`).",
        ),
    ),
    (
        "keeps to itself unless struck; struck, it would take about",
        1,
        Later::Cut(", and wake you at your door shaken", "."),
    ),
    ("The floor is bare", 1, Later::Drop),
    // (Three phones, 12-27: fourteen arrivals by night, the same tip on each.)
    (
        "Carry a light and your first blow never misses",
        2,
        Later::Drop,
    ),
    // (Watch 172: six `where`s, the same ninety words on each; seventy words of
    // statute on a first kill and every kill after.)
    (
        "a walk stops once at a door above your level",
        2,
        Later::Snip(
            "; a walk stops once at a door above your level",
            "goes through",
        ),
    ),
    (
        "statute on kills (`statutes`) a name is paid in full for",
        1,
        Later::Snip(
            " (by the Conclave's statute on kills",
            "whatever the count)",
        ),
    ),
    (
        "it barely touched you, so the memory is faint",
        1,
        Later::Snip(", so the memory is faint", "carried into the fight"),
    ),
    (
        "The card has set that down for twenty minutes",
        1,
        Later::Say("The card has set that down."),
    ),
    (
        "a reader's question the library pays for",
        2,
        Later::Say("A reference slip is pinned here (`read slip`)."),
    ),
    (
        "What has noticed you here strikes in about",
        2,
        Later::Cut(
            " if you are still here then",
            ": walk on first and it costs nothing.",
        ),
    ),
];

/// A reply as its sentences, each with the space after it. A sentence ends at a
/// full stop, a question or a shout that stands outside every bracket, before a
/// capital, a bracket, a quote or a command; and at the end of a line.
pub(super) fn sentences(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut start, mut depth) = (0usize, 0i32);
    let mut prev = ['\0', '\0'];
    let mut it = text.char_indices().peekable();
    while let Some((i, c)) = it.next() {
        match c {
            '(' => depth += 1,
            ')' => depth = (depth - 1).max(0),
            _ => {}
        }
        let ends = matches!(prev[1], '.' | '!' | '?') || (prev[1] == ')' && prev[0] == '.');
        if c == '\n' {
            depth = 0;
            out.push(&text[start..i + 1]);
            start = i + 1;
        } else if c == ' ' && depth == 0 && ends {
            if let Some(&(j, n)) = it.peek() {
                if n.is_uppercase() || matches!(n, '(' | '`' | '"' | '\u{201c}' | '[') {
                    out.push(&text[start..j]);
                    start = j;
                }
            }
        }
        if !c.is_whitespace() {
            prev = [prev[1], c];
        }
    }
    if start < text.len() {
        out.push(&text[start..]);
    }
    out
}

/// The sizing of a thing that keeps to itself (`combat::sized_up`).
const KEEPS: &str = " is more than you can fell yet, and keeps to itself unless struck";

/// A reply with the rulebook's sentences said as often as the table gives, a
/// visit, and a sentence of twelve words or more that the same reply has already
/// said, said once (Watches 164 to 171: a shove's line, a blow's line and a
/// creature's keeping, each twice in one reply).
pub fn hush(world: &mut World, actor: &str, summary: &str) -> String {
    let Some(f) = super::find_citizen(world, actor) else {
        return summary.to_string();
    };
    let session = super::plain_num(world, f.citizen, super::CITIZEN, "session_at").unwrap_or(0.0);
    let mut st = super::tutorial::state(world, actor);
    let mut heard = if st["heard_at"] == json!(session) {
        st["heard"].as_object().cloned().unwrap_or_default()
    } else {
        Default::default()
    };
    let before = heard.clone();
    let mut said: Vec<&str> = Vec::new();
    let mut out = String::with_capacity(summary.len());
    for s in sentences(summary) {
        let body = s.trim_end();
        let tail = &s[body.len()..];
        if body.split_whitespace().count() >= 12 {
            if said.contains(&body) {
                continue;
            }
            said.push(body);
        }
        // D201 b (David, 12-28): on a phone, the sizing of a thing that keeps to
        // itself is said once a visit for each kind (it was 35 words at every
        // arrival where one stands). `look`, the room's own page, still says it.
        if super::lean::PHONE.with(|p| p.get()) {
            if let Some(i) = body.find(KEEPS) {
                let kind = body[..i].rsplit(": ").next().unwrap_or("").to_lowercase();
                let key = format!("keeps to itself: {kind}");
                let n = (heard.get(&key).and_then(Value::as_u64).unwrap_or(0) + 1).min(2);
                heard.insert(key, json!(n));
                if n > 1 && !super::lean::PAGE.with(|p| p.get()) {
                    if tail.contains('\n') {
                        while out.ends_with(' ') {
                            out.pop();
                        }
                        out.push('\n');
                    }
                    continue;
                }
            }
        }
        let Some((key, full, later)) = HUSH.iter().find(|(k, _, _)| body.contains(k)) else {
            out.push_str(s);
            continue;
        };
        // Counted one past the full sayings and no further: nothing more to write.
        // (A phone has each in full once: David, 12-27, "continue to reduce the
        // word count on the phone version".)
        let full = &if super::lean::PHONE.with(|p| p.get()) {
            1
        } else {
            *full
        };
        let n = (heard.get(*key).and_then(Value::as_u64).unwrap_or(0) + 1).min(*full + 1);
        heard.insert((*key).to_string(), json!(n));
        if n <= *full {
            out.push_str(s);
            continue;
        }
        match later {
            Later::Drop => {
                if tail.contains('\n') {
                    // (No space left hanging at the line's end.)
                    while out.ends_with(' ') {
                        out.pop();
                    }
                    out.push('\n');
                }
            }
            Later::Say(t) => {
                out.push_str(t);
                out.push_str(tail);
            }
            Later::Cut(at, end) => match body.find(at) {
                Some(i) => {
                    out.push_str(&body[..i]);
                    out.push_str(end);
                    out.push_str(tail);
                }
                None => out.push_str(s),
            },
            Later::Snip(from, to) => {
                match body
                    .find(from)
                    .and_then(|i| body[i..].find(to).map(|j| (i, i + j + to.len())))
                {
                    Some((i, j)) => {
                        out.push_str(&body[..i]);
                        out.push_str(&body[j..]);
                        out.push_str(tail);
                    }
                    None => out.push_str(s),
                }
            }
        }
    }
    if heard != before {
        st["heard"] = Value::Object(heard);
        st["heard_at"] = json!(session);
        let _ = super::tutorial::write(world, actor, st);
    }
    out
}
