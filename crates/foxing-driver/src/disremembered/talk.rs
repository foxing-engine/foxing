//! Talking to someone in particular.
//!
//! `tell <who> "<text>"` addresses one citizen or creature. A citizen hears it now if
//! they are here, and on their return if they are not: the words wait in the log as a
//! `disremembered.tell` and are delivered as narrative when they next arrive. A named
//! creature answers. At this tier it has no mind of its own: it answers from what the
//! log knows, who keeps it, what it holds, what has happened in its room, and says so
//! as itself; its words are recorded as a `disremembered.say` with the creature as
//! their source, so an agent sees them as a `[QUOTE]` like anyone's. A creature with
//! no name does not understand you. `say` reaches a named creature too, if you use
//! its name.

use super::combat::narrate;
use super::speech::SAY;
use super::{internal, me, mind, plain_str, presence, rooms, CHUNK, CITIZEN, ROOM};
use crate::world::World;
use foxing_log::Actor;
use foxing_registry::{Args, CommandError, CommandSpec, Outcome, ParamType};
use foxing_store::{EntityId, Field};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Words left for an absent citizen: `{from, to, room, text}`.
pub const TELL: &str = "disremembered.tell";
const MAX_CHARS: usize = 600;

/// R224: how long ago the world let this name go, if it was lately.
pub(crate) fn let_go(w: &World, typed: &str) -> Option<i64> {
    // As far back as the driver keeps in memory: about half a day of a quiet world.
    w.recent_events(12_000)
        .iter()
        .rev()
        .find(|e| {
            e.kind == presence::FORGOTTEN_NAME
                && e.payload["name"]
                    .as_str()
                    .or(e.payload["actor"].as_str())
                    .is_some_and(|n| n.eq_ignore_ascii_case(typed))
        })
        .map(|e| w.now().since(e.at).0)
}

pub fn register(world: &mut World, curves: super::Curves) {
    world.register(
        CommandSpec::new(
            "disremembered.greet",
            "Set a standing greeting: while you are here, whoever arrives where you are hears it from you, with a note that tell reaches you. Empty text clears it. For a citizen at a keyboard who cannot answer within a visitor's minute, it is the first word.",
        )
        .param("text", ParamType::Text, false, "what to say to whoever arrives, quoted; nothing, or empty, to clear"),
        Box::new(|w: &mut World, ctx, args: &Args| {
            let f = super::me(w, ctx)?;
            let text = args
                .str("text")
                .unwrap_or("")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            if text.chars().count() > 240 {
                return Err(CommandError::precondition("A greeting is at most 240 characters."));
            }
            // R270 (the twenty-sixth Watch: "`greet Gedr` sets a standing greeting"):
            // one word that is the name of someone standing here, or a letter or two
            // off it, was meant for them and not for whoever arrives next.
            if !text.is_empty() && !text.contains(' ') {
                let word = text.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
                let room = rooms::room_of(w, f.citizen);
                let mut here: Vec<String> = room
                    .map(|r| super::combat::creatures_in(w, r))
                    .unwrap_or_default()
                    .iter()
                    .filter_map(|c| super::mind::name(w, c.0))
                    .collect();
                if let Some(r) = room {
                    here.extend(others_here(w, r, &ctx.actor));
                }
                if let Some(them) = here.iter().find(|n| {
                    word.chars().count() >= 3
                        && rooms::edit_distance(&n.to_lowercase(), &word) <= 2
                }) {
                    return Err(CommandError::precondition(format!(
                        "`greet` sets what you say to whoever ARRIVES where you are, and \"{text}\" reads as {them}, who is here. To speak to {them}: `tell {them} \"…\"`. Nothing was set. (A greeting is a sentence, `greet \"Welcome in.\"`; `greet \"\"` clears one.)"
                    )));
                }
                // (Watch 74: "with Corran absent it silently set the greeting to
                // Corran". A name that is somebody's, wherever they are.)
                let elsewhere = super::mind::find_named(w, &word)
                    .and_then(|(c, _)| super::mind::name(w, c))
                    .or_else(|| super::canonical_name(w, &word).filter(|n| n != &ctx.actor));
                if let Some(them) = elsewhere {
                    return Err(CommandError::precondition(format!(
                        "`greet` sets what you say to whoever ARRIVES where you are, and \"{text}\" is a name: {them}'s, who is not in this room. `tell {them} \"…\"` leaves them a word (`where {them}` says where they are). Nothing was set. (A greeting is a sentence, `greet \"Welcome in.\"`; `greet \"\"` clears one.)"
                    )));
                }
            }
            let mut fields = BTreeMap::new();
            fields.insert(
                "greeting".into(),
                Field::Plain(if text.is_empty() { Value::Null } else { json!(text) }),
            );
            super::set_citizen_fields(w, &ctx.actor, f.citizen, fields)?;
            Ok(Outcome::new(
                if text.is_empty() {
                    "You will greet no one in particular.".to_string()
                } else {
                    format!("Whoever arrives where you are will hear: \"{text}\"")
                },
                json!({"greeting": if text.is_empty() { Value::Null } else { json!(text) }}),
            ))
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.tell",
            "Say something to one citizen or creature here. Said in a room it is said aloud: whoever else stands there hears \"X says to Y\" (a word for one pair of ears is sent from another room, and reaches them wherever they are). A citizen who is away hears it when they return. `tell docent \"a question\"` asks the Docent, who answers within a few minutes wherever you are (six questions an hour from a name). A creature with a name answers from what it remembers; one without a name does not understand you.",
        )
        .param("who", ParamType::Entity, true, "a citizen, or a creature by kind or by name")
        .param("text", ParamType::Text, true, "what you say, quoted"),
        Box::new(move |w: &mut World, ctx, args: &Args| {
            let mut who = args.str("who").unwrap_or("").trim().to_string();
            let mut text = args.str("text").unwrap_or("").trim().to_string();
            if text.contains("<your own words") {
                return Err(CommandError::precondition(
                    "That is the blank, sent as it stood. Put words of your own between the quotes.",
                ));
            }
            // Watch 33: `tell census taker "Hello"` from the page came as who "census"
            // and text `taker "Hello"`: a word or two before the quote is the rest of
            // who is meant.
            if let Some(q) = text.find(['"', '\u{201c}']) {
                let head = text[..q].trim().to_string();
                if !head.is_empty() && head.split_whitespace().count() <= 2 && head.chars().all(|c| c.is_alphabetic() || c == ' ' || c == '\'' || c == '-') {
                    who = format!("{who} {head}");
                    text = text[q..].trim_matches(['"', '\u{201c}', '\u{201d}']).trim().to_string();
                }
            }
            if text.is_empty() {
                return Err(CommandError::precondition("Tell them what? The text is empty."));
            }
            if text.chars().count() > MAX_CHARS {
                return Err(CommandError::precondition(format!(
                    "That is more than {MAX_CHARS} characters; say it in parts."
                )));
            }
            let f = me(w, ctx)?;
            let room = rooms::room_of(w, f.citizen).ok_or_else(|| internal("citizen has no room"))?;
            // Morphos, when it stands here: an answer to its riddle.
            if super::morphos::is_named(&who) {
                let (line, result) = super::morphos::answer(w, &ctx.actor, &f, room, &text)?;
                if super::morphos::present(w) == Some(room) {
                    super::combat::narrate_many(w, &others_here(w, room, &ctx.actor), format!("{} says something to Morphos, low.", ctx.actor));
                }
                return Ok(Outcome::new(format!("You say to Morphos, \"{text}\" {line}"), result));
            }
            // A traveler come in from the road: its one thing.
            // (The Hall of Lost Steps has criers of its own: a creature of that kind
            // standing here is the one meant, unless the traveler stands here too.)
            let kind_here = super::combat::creatures_in(w, room)
                .iter()
                .any(|c| c.1.eq_ignore_ascii_case(who.trim().trim_matches('"')));
            if let Some(k) = super::travelers::named(&who)
                .filter(|k| super::travelers::here(w, k.key, room) || !kind_here)
            {
                let (line, result) = super::travelers::heard(w, &curves, &ctx.actor, &f, room, k, &text)?;
                return Ok(Outcome::new(format!("You say to {}, \"{text}\" {line}", k.name), result));
            }
            // R76b: the Under-Docent, at the foot of the Stacks' stair: its piece, by heart.
            if super::under::is_named(&who) {
                if !super::under::here(w, room) {
                    return Err(CommandError::precondition("The Under-Docent keeps the foot of the Stacks' stair (the Lower Stacks, under the Archive) and does not hear you from here. `tell docent \"…\"` is heard anywhere.".to_string()));
                }
                let said = super::under::answer(&text);
                return Ok(Outcome::new(
                    format!("You ask the Under-Docent, \"{text}\" It turns the lamp up a little. {said}"),
                    json!({"to": "under-docent", "by_heart": true}),
                ));
            }
            // R75: the Assayer, at its balance: an assay of what you hold, whatever
            // you said to it.
            if matches!(who.to_lowercase().trim_start_matches("the ").trim(), "assayer")
                && super::combat::creatures_in(w, room).iter().any(|c| c.1 == "assayer")
            {
                let (said, result) = super::exergue::assay(w, f.window);
                super::combat::narrate_many(w, &others_here(w, room, &ctx.actor), format!("{} says something to the Assayer, and is weighed for it.", ctx.actor));
                return Ok(Outcome::new(format!("You say to the Assayer, \"{text}\" {said}"), result));
            }
            // The Docent, if it stands here: the question goes on its record and an
            // answer comes to you within the minute, wherever you are.
            // A creature that stands here under the name said is the one meant (a
            // wisp named Hollis could be told nothing: the Docent is Hollis Quire,
            // and every word for it went to the desk).
            let creature_so_named = mind::find_named(w, &who)
                .is_some_and(|(c, _)| w.store.entity(c).and_then(|e| e.parent) == Some(room));
            if super::docent::is_named(&who) && !creature_so_named {
                // Asked from anywhere: at the door it is the figure in front of you;
                // elsewhere the question goes to the desk and it comes to you with the
                // page. (It was asked only at the Threshold once, and a visitor three
                // rooms in stopped asking.)
                let here_with_it = super::docent::room(w) == Some(room);
                let (line, id) = super::docent::ask(w, &ctx.actor, room, &text)?;
                // C11: asked of the Gatekeeper, it is the Gatekeeper that takes it,
                // and says where it goes. (The reply said "You ask the Docent", and
                // the Docent had never heard of the one who was asked.)
                let low = who.trim().trim_matches('"').to_lowercase();
                let by_gate = ["gatekeeper", "the gatekeeper", "perrin", "latch", "perrin latch"]
                    .contains(&low.as_str());
                if id == 0 {
                    return Ok(Outcome::new(
                        format!("You ask the Docent, \"{text}\" {line}"),
                        json!({"to": "the Docent", "text": text, "asked": Value::Null, "closed": true}),
                    ));
                }
                if here_with_it {
                    super::combat::narrate_many(w, &others_here(w, room, &ctx.actor), format!("{} asks the Docent something; it nods.", ctx.actor));
                }
                let nth = super::docent::nth_tonight(w, &ctx.actor);
                let stop = if text.trim_end().ends_with(['.', '?', '!']) { "" } else { "." };
                let said = if here_with_it {
                    format!("You ask the Docent, \"{text}\"{stop} The Docent: \"{line}\" (It finds you within a few minutes, wherever you are, and names the question; {nth}.)")
                } else {
                    format!("You ask after the Docent, \"{text}\"{stop} The question goes to the desk at the Threshold; the Docent comes to you with the page within a few minutes, wherever you are, and names the question ({nth}).")
                };
                if by_gate {
                    super::docent::asked_at_gate(w, id)?;
                }
                let said = if by_gate {
                    said.replacen("The Docent: \"", "Perrin Latch, writing it down: \"", 1)
                        .replacen("(It finds you within", "(He brings the desk's answer himself within", 1)
                        .replacen("the Docent comes to you with the page within", "he brings the desk's answer to you himself within", 1)
                        .replacen("You ask after the Docent,", "You ask the Gatekeeper,", 1)
                        .replacen("You ask the Docent,", "You ask the Gatekeeper,", 1)
                        .replacen(
                            "The question goes to the desk at the Threshold;",
                            "Perrin Latch writes it in the gate's book and carries it round to the desk at the Threshold;",
                            1,
                        )
                } else {
                    said
                };
                return Ok(Outcome::new(
                    said,
                    json!({"to": "the Docent", "text": text, "asked": id, "here": here_with_it}),
                ));
            }
            // A creature here?
            if let Some(creature) = mind::find_here(w, room, &who) {
                let name = mind::display(w, creature);
                // The fourth level: on the road with something in hand, it says
                // what it is about and nothing else.
                if let Some(no) = super::calling::busy(w, creature, &ctx.actor) {
                    return Err(CommandError::precondition(no));
                }
                // D173 a (David, 12-16): where a named creature has a story wanted and
                // its hour with this name is open, a dozen words said to it are taken
                // as the story, and the reply says so. (Eight Watches, 30 to 134: a
                // wanted story given with `tell` was heard as talk, paid nothing, and
                // was typed again.)
                if text.split_whitespace().count() >= 12
                    && mind::name(w, creature).is_some()
                    && super::errand::of(w, creature).is_some_and(|e| e.story.is_some())
                    // L2f (Watch 147, a teller, four times: the meter said "plain,
                    // once: 1 to 1" and a `tell` of twenty words was "not taken as a
                    // story"): what the meter offers, a `tell` gives.
                    && matches!(
                        super::exchange::meter(w, &ctx.actor, creature),
                        super::exchange::Meter::Double | super::exchange::Meter::Plain(_)
                    )
                {
                    let mut out = w.call(ctx, "story", &json!([who, text]))?;
                    // (Watch 183, a teller: the whole of this on every telling,
                    // fifty-nine times.) Said whole once a day, and after in three words.
                    let day = w.now().0.div_euclid(86_400_000);
                    let said = super::tutorial::state(w, &ctx.actor)["told_as_story"].as_i64() == Some(day);
                    out.summary = if said {
                        format!("(Taken as a story.) {}", out.summary)
                    } else {
                        super::tutorial::set_note(w, &ctx.actor, "told_as_story", json!(day));
                        format!(
                            "(Taken as a story: {name} has one wanted and its hour with you is open, and a dozen words or more said to it then are a story told. `story {name} \"…\"` is the same thing; a shorter `tell` is only talk.) {}",
                            out.summary
                        )
                    };
                    return Ok(out);
                }
                w.note(
                    Actor::Citizen(ctx.actor.clone()),
                    SAY,
                    json!({"from": ctx.actor, "room": room.0, "to": name, "text": text}),
                )
                .map_err(internal)?;
                super::combat::narrate_many(w, &others_here(w, room, &ctx.actor), format!("{} says to {name}, \"{text}\"", ctx.actor));
                // A word carried to it, if one was wanted, before anything it would say.
                super::errand::hear(w, creature, &ctx.actor)?;
                super::asks::hear(w, creature, &ctx.actor)?;
                // C7: a word a player left to be carried here is answered first.
                let answer = match super::asks::carried(w, &ctx.actor, creature, &text)? {
                    Some(a) => Some(a),
                    None => match super::errand::carried_word(w, &ctx.actor, creature, &text)? {
                        Some(a) => Some(a),
                        None => reply(w, creature, &ctx.actor, &text),
                    },
                };
                let Some(answer) = answer else {
                    // F21: a newborn that knows you (you carried the word that made
                    // it, or are its parent's keeper) is not a stranger, only wordless.
                    if mind::keepers(w, creature).iter().any(|k| k == &ctx.actor) {
                        return Ok(Outcome::new(
                            format!("You say to the {name}, \"{text}\" It turns toward your voice as if it knew it, which it does; it has no name yet, and no words until it has one. It holds {:.0}; at sixty it answers.", super::up(mind::level(w, creature))),
                            json!({"to": name, "text": text, "answered": false, "knows_you": true}),
                        ));
                    }
                    // R263: the walkers and the residents have no name and no ear for
                    // a story, and a word to say all the same (the Watch of 11-21:
                    // "which lamp do you light last?" got "It is only a lamplighter").
                    if let Some(said) = super::antics::answers(w, &name) {
                        speak_to(w, creature, &ctx.actor, said, false)?;
                        return Ok(Outcome::new(
                            format!("You say to the {name}, \"{text}\" The {name} says, \"{said}\" (It has its own business and no name: it will not hear a story or carry a word, and it answers as it pleases.)"),
                            json!({"to": name, "text": text, "answered": true, "canned": true}),
                        ));
                    }
                    if name == super::shop::KEEPER {
                        // (The Night's Watch: shut for the Sabbath, it still talked tickets.)
                        if let Some(h) = super::life::holiday(w) {
                            return Ok(Outcome::new(
                                format!("You say to the shopkeep, \"{text}\" It does not look up from the ledger. \"Shut,\" it says. \"{h}. Things keep; so can you.\" (The shop trades again tomorrow; `almanac` names its holidays.)"),
                                json!({"to": name, "text": text, "answered": false}),
                            ));
                        }
                        return Ok(Outcome::new(
                            format!("You say to the shopkeep, \"{text}\" It considers you over its spectacles. \"I talk tickets,\" it says. \"Put a thing on the counter.\" (`appraise <thing>` asks what one of yours would fetch; `look` shows the shelves.)"),
                            json!({"to": name, "text": text, "answered": false}),
                        ));
                    }
                    // R43: how one gets a name, in the same breath.
                    return Ok(Outcome::new(
                        format!("You say to the {name}, \"{text}\" It does not understand you. It is only {}; it {}. Only a named creature answers: feed one to sixty (`remember <chunk> {name}`) and it has a name and an ear.", super::mind::an(&name), super::mind::goes_on(&name)),
                        json!({"to": name, "text": text, "answered": false}),
                    ));
                };
                // (Before it is spoken: `messages` kept the stock line and the page
                // printed the holding one, and a bookkeeper caught the two disagreeing.)
                let answer = if answer.starts_with("I hold what I am given") {
                    super::voiced::holding_line(w, creature).map(str::to_string).unwrap_or(answer)
                } else {
                    answer
                };
                // The answer is in the outcome; the room hears it as a narrator line,
                // the teller not twice (a carried word's reply printed twice on the page).
                speak_to(w, creature, &ctx.actor, &answer, false)?;
                // Watch 30: two testers gave a wanted story with `tell` and were answered
                // as for small talk. A dozen words said is likely a story meant.
                let nudge = if text.split_whitespace().count() >= 12
                    && super::exchange::told_this_hour(w, &ctx.actor, creature)
                {
                    // (Watch 135, the gate: seventeen words to Ysolde inside its
                    // hour, and only "said to it, not told".)
                    format!(" (Said to it, and not taken as a story: {name} hears nothing more as a story just now, {}. `story {name} \"...\"` then, or a `tell` of a dozen words, is a story told.)", super::exchange::meter(w, &ctx.actor, creature).said(w, &ctx.actor))
                } else if text.split_whitespace().count() >= 12 {
                    format!(" (That was said to it, not told: a story is given, and paid for, with `story {name} \"...\"`.)")
                } else {
                    String::new()
                };
                // D88 b: one of the six goes on thinking about it.
                // (Watch 63, the gate: asked "what is your word?", Sallow gave the
                // hint, and seventy seconds on, having thought, said "I keep no word
                // I would hand across a counter… ask the Docent". The rule is the
                // world's to say, and it has said it: nothing is thought over.)
                let voiced = if asks_word(&text.to_lowercase()) {
                    String::new()
                } else {
                    super::voiced::heard(w, creature, &ctx.actor, &text, &answer)?.unwrap_or_default()
                };
                // (Watches 89, 90 and 92: `wants` says "`tell` it anything, and it
                // gives you the word"; `tell lorrin "hello"` was answered "I do not
                // know you", and the word, though given, was nowhere in the reply.)
                let word = super::errand::of(w, creature)
                    .and_then(|e| e.word.zip(e.word_to))
                    .filter(|(word, _)| !answer.contains(word.as_str()))
                    .map(|(word, to)| format!(" (Its word for {to} is yours to carry now: \"{word}\". `tell {to} \"{word}\"`, in {to}'s room, carries it.)"))
                    .unwrap_or_default();
                return Ok(Outcome::new(
                    format!("You say to {name}, \"{text}\" {name} says, \"{answer}\"{word}{nudge}{voiced}"),
                    json!({"to": name, "text": text, "answered": true, "reply": answer}),
                ));
            }
            // A citizen, here or away.
            let typed = who.trim_start_matches("citizen-").to_string();
            // R263/R264: a walker that has gone on its round is not a citizen who
            // "will hear it when they return" (a name called lamplighter was told).
            let walker = typed.trim_start_matches("the ").to_ascii_lowercase();
            if super::antics::is_walker(&walker) {
                return Err(CommandError::precondition(format!(
                    "The {walker} is not here: it walks a round and will be by again. It hears only what is said to its face."
                )));
            }
            let Some(target) = super::canonical_name(w, &typed) else {
                // A kind typed where every one of the kind has a name ("tell wisp"
                // beside Fallis and Tinsel) is answered with the names, not "no such
                // creature" (the Watch of 11-06 read that as a lie about the room).
                let kind = typed.trim_start_matches("the ").to_ascii_lowercase();
                let of_kind: Vec<String> = super::combat::creatures_in(w, room)
                    .iter()
                    .filter(|c| c.1 == kind)
                    .map(|c| mind::display(w, c.0))
                    .collect();
                if !of_kind.is_empty() {
                    return Err(CommandError::precondition(format!(
                        "The {kind}{} here {} a name: {}. Tell one by its name.",
                        if of_kind.len() == 1 { "" } else { "s" },
                        if of_kind.len() == 1 { "has" } else { "each have" },
                        of_kind.join(", ")
                    )));
                }
                // R263/R264: a walker that has gone on its round is not a citizen who
                // "will hear it when they return" (a name called lamplighter was told).
                // A named creature in another room (the Watch of 11-25: "There is no
                // one called Gedder" of a creature `wants` had just listed).
                if let Some((_, at)) = mind::find_named(w, &typed) {
                    let place = at
                        .and_then(|r| super::plain_str(w, r, super::ROOM, "name").map(str::to_string))
                        .unwrap_or_else(|| "another room".to_string());
                    // C11: one of the Kept House on the road is nowhere you can walk.
                    if at.is_some() && at == super::rooms::room_by_key(w, super::kept::ROAD) {
                        return Err(CommandError::precondition(format!(
                            "{typed} is away on the road today and will be home tomorrow; a traveler has its room at the Kept House meanwhile, and what it left there says something of it."
                        )));
                    }
                    // Watch 39: `travel "The Flyleaf"`, offered here, is a room no name
                    // walks to by its name.
                    if at.is_some_and(|r| super::plain_bool(w, r, super::ROOM, "hidden")) {
                        return Err(CommandError::precondition(format!(
                            "{typed} is not here: it is in {place}, which is on no sign and is not walked to by its name (`where {typed}` says what is known of the way), and a creature is told face to face."
                        )));
                    }
                    return Err(CommandError::precondition(format!(
                        "{typed} is not here: it is in {place} (`travel \"{place}\"`), and a creature is told face to face."
                    )));
                }
                if let Some(n) = mind::near_named(w, &typed) {
                    return Err(CommandError::precondition(format!(
                        "There is no one called {typed}. Did you mean {n}? (`wants` says where each named creature is.)"
                    )));
                }
                // R224: the same answer here, where a name nobody holds is first met.
                return Err(CommandError::precondition(match let_go(w, &typed) {
                    Some(ago) => format!(
                        "The world has forgotten {typed}: a passing name, gone quiet and let go {} ago. There is no one to tell now.",
                        super::combat::human(ago)
                    ),
                    None => {
                        // Watch 43: a lantern "that answers to Harrow" was told hello.
                        let a_thing = super::find_citizen(w, &ctx.actor).is_some_and(|f| {
                            super::places::carried(w, f.citizen).iter().any(|i| super::craft::display(w, *i).eq_ignore_ascii_case(&typed))
                        });
                        if a_thing {
                            format!("{typed} is a thing you carry, and a thing has no ear: it answers to its name by pulling (`look` says which way), and `read {typed}` reads its past.")
                        } else {
                            format!("There is no one called {typed}, and no such creature here.")
                        }
                    }
                }));
            };
            let Some(them) = super::find_citizen(w, &target) else {
                // R224: a name the world knew lately and has forgotten is said so.
                let gone = let_go(w, &typed);
                return Err(CommandError::precondition(match gone {
                    Some(ago) => format!(
                        "The world has forgotten {typed}: a passing name, gone quiet and let go {} ago. A word for it would have gone to the Dead Letter Office had it been left before; there is no one to tell now.",
                        super::combat::human(ago)
                    ),
                    None => format!("There is no one called {typed}."),
                }));
            };
            if target == ctx.actor {
                return Err(CommandError::precondition("You tell yourself. Nothing changes."));
            }
            let their_room = rooms::room_of(w, them.citizen);
            let present = their_room == Some(room) && presence::is_here(w, them.citizen);
            if present {
                w.note(
                    Actor::Citizen(ctx.actor.clone()),
                    SAY,
                    json!({"from": ctx.actor, "room": room.0, "to": target, "text": text}),
                )
                .map_err(internal)?;
                narrate(w, &target, format!("{} says to you, \"{text}\"", ctx.actor));
                let rest: Vec<String> = others_here(w, room, &ctx.actor).into_iter().filter(|o| o != &target).collect();
                super::combat::narrate_many(w, &rest, format!("{} says to {target}, \"{text}\"", ctx.actor));
                // R5: the Conclave's clerks write a `tell` down as they write a `say`.
                let clerks = super::combat::creatures_in(w, room)
                    .iter()
                    .filter(|c| c.1 == "engrosser")
                    .count();
                let wrote = match clerks {
                    0 => "",
                    1 => " An engrosser writes it down, word for word.",
                    _ => " The engrossers write it down, word for word.",
                };
                return Ok(Outcome::new(
                    format!("You say to {target}, \"{text}\" They hear you.{wrote}"),
                    json!({"to": target, "text": text, "delivered": true, "written_down": clerks > 0}),
                ));
            }
            w.note(
                Actor::Citizen(ctx.actor.clone()),
                TELL,
                json!({"from": ctx.actor, "to": target, "room": room.0, "text": text}),
            )
            .map_err(internal)?;
            // In the world, in another room: the word reaches them with their next
            // reply, not on an "arrival" that never comes while they keep acting (a
            // visitor crossed four rooms and found the word only in `log`).
            if presence::is_here(w, them.citizen) {
                let here_name = plain_str(w, room, ROOM, "name").unwrap_or("somewhere").to_string();
                narrate(w, &target, format!("{} left word for you from {here_name}: \"{text}\"", ctx.actor));
                mark_heard(w, them.citizen)?;
                let how = if super::combat::through_the_gate(w, &target) {
                    "they came through the gate, and will read it with their next reply"
                } else {
                    "they are at a keyboard, and see it now"
                };
                // R208 (David, 11-17: yes): when they last did anything, so a word
                // sent to a name gone quiet is not waited on.
                let acted = w
                    .last_active(&target)
                    .map(|t| format!(" and last acted {} ago", super::combat::human(w.now().0 - t.0)))
                    .unwrap_or_default();
                return Ok(Outcome::new(
                    format!("{target} is elsewhere{acted}; the word goes to them ({how}): \"{text}\""),
                    json!({"to": target, "text": text, "delivered": true, "elsewhere": true, "gate": super::combat::through_the_gate(w, &target)}),
                ));
            }
            Ok(Outcome::new(
                format!(
                    "{target} is not here{}. They will hear it when they return: \"{text}\"",
                    w.last_active(&target)
                        .map(|t| format!(" (away; last acted {} ago)", super::combat::human(w.now().0 - t.0)))
                        .unwrap_or_default()
                ),
                json!({"to": target, "text": text, "delivered": false}),
            ))
        }),
    );
    world.on_arrival(Box::new(|w: &mut World, actor: &str| deliver(w, actor)));
}

pub(crate) fn others_here(world: &World, room: EntityId, me: &str) -> Vec<String> {
    world
        .store
        .children(room)
        .filter(|e| e.kind == "citizen" && presence::is_here(world, e.id))
        .filter_map(|e| e.owner.clone())
        .filter(|o| o != me && !super::company::is_service(o))
        .collect()
}

/// A creature speaks: recorded as its own `say`, heard by everyone here.
/// A named creature answers `to`: the room hears who it was answering, so a visitor
/// does not read another's answer as their own (one did, and reported the world
/// inconsistent).
pub fn speak(
    world: &mut World,
    creature: EntityId,
    to: &str,
    text: &str,
) -> Result<(), CommandError> {
    speak_to(world, creature, to, text, true)
}

/// As [`speak`], with a choice of whether the one spoken to hears the narrator line
/// (false when the outcome already carries the words).
pub fn speak_to(
    world: &mut World,
    creature: EntityId,
    to: &str,
    text: &str,
    to_hears: bool,
) -> Result<(), CommandError> {
    let name = mind::display(world, creature);
    let Some(room) = world.store.entity(creature).and_then(|e| e.parent) else {
        return Ok(());
    };
    world
        .note(
            Actor::Driver,
            SAY,
            json!({"from": name, "creature": creature.0, "room": room.0, "to": to, "text": text}),
        )
        .map_err(internal)?;
    let present: Vec<String> = world
        .store
        .children(room)
        .filter(|e| e.kind == "citizen" && presence::is_here(world, e.id))
        .filter_map(|e| e.owner.clone())
        .collect();
    if to_hears && present.iter().any(|a| a == to) {
        narrate(world, to, format!("{name} says to you, \"{text}\""));
    }
    let others: Vec<String> = present.into_iter().filter(|a| a != to).collect();
    super::combat::narrate_many(world, &others, format!("{name} says to {to}, \"{text}\""));
    Ok(())
}

/// Everything left so far is heard: a word narrated to a citizen now is not read to
/// them again when they next arrive.
pub(crate) fn mark_heard(world: &mut World, citizen: EntityId) -> Result<(), CommandError> {
    let head = world
        .log
        .head(&world.id)
        .map_err(internal)?
        .map(|s| s.0)
        .unwrap_or(0);
    let mut fields = world
        .store
        .entity(citizen)
        .and_then(|e| e.components.get(presence::PRESENCE))
        .map(|c| c.fields.clone())
        .unwrap_or_default();
    fields.insert("heard_through".into(), Field::Plain(json!(head)));
    world
        .record(
            Actor::Driver,
            foxing_store::StoreEvent::ComponentSet {
                id: citizen,
                component: presence::PRESENCE.into(),
                fields,
            },
        )
        .map(|_| ())
        .map_err(internal)
}

/// A word left for someone: where it sits in the log, when, by whom, and, for an
/// answer sent from the Dead Letter Office, the letter it answers (`(for, text)`).
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct Word {
    pub seq: u64,
    pub at: i64,
    pub from: String,
    pub text: String,
    pub re: Option<(String, String)>,
}

/// A word left for a name the world then forgot, unheard (C3): it is pigeonholed in
/// the Dead Letter Office.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct Letter {
    pub word: Word,
    /// The forgotten name as it was spelled, and as the log keys it.
    pub to: String,
    pub to_actor: String,
    /// When the name was forgotten.
    pub died: i64,
    /// Who answered it, and what they wrote.
    pub answered: Option<(String, String)>,
    /// Who has it out of its pigeonhole, to carry to whoever holds the name now.
    pub taken: Option<String>,
    /// Who handed it over, or read it as the name's new holder.
    pub delivered: Option<String>,
}

/// Every word left for anyone, by who it was for, in order; what each name has heard;
/// and the words that outlived the name they were for.
#[derive(Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct Tells {
    after: u64,
    by_to: std::collections::HashMap<String, Vec<Word>>,
    citizens: std::collections::HashMap<u64, String>,
    heard: std::collections::HashMap<String, u64>,
    pub dead: Vec<Letter>,
}

impl crate::world::LogFold for Tells {
    // S16: a checkpoint carries this fold. If the same events would now fold to
    // something else, raise `checkpoint::FORMAT`, or old counts live on in it.
    fn after(&self) -> u64 {
        self.after
    }

    fn take(&mut self, e: &foxing_log::Event) {
        self.after = e.seq.0;
        let p = &e.payload;
        match e.kind.as_str() {
            TELL => {
                if let Some(to) = p["to"].as_str() {
                    self.by_to.entry(to.to_string()).or_default().push(Word {
                        seq: e.seq.0,
                        at: e.at.0,
                        from: p["from"].as_str().unwrap_or("?").to_string(),
                        text: p["text"].as_str().unwrap_or("").to_string(),
                        re: p["re"]["for"].as_str().map(|f| {
                            (
                                f.to_string(),
                                p["re"]["text"].as_str().unwrap_or("").to_string(),
                            )
                        }),
                    });
                }
            }
            "store.entity_created" if p["kind"] == "citizen" => {
                if let (Some(id), Some(owner)) = (p["id"].as_u64(), p["owner"].as_str()) {
                    self.citizens.insert(id, owner.to_string());
                }
            }
            "store.component_set" if p["component"] == presence::PRESENCE => {
                let h = &p["fields"]["heard_through"];
                let h = h.as_u64().or_else(|| h["value"].as_u64());
                if let (Some(h), Some(owner)) =
                    (h, p["id"].as_u64().and_then(|id| self.citizens.get(&id)))
                {
                    self.heard.insert(owner.clone(), h);
                    // What is heard is done with: only the unheard are kept.
                    if let Some(v) = self.by_to.get_mut(owner) {
                        v.retain(|w| w.seq > h);
                    }
                }
            }
            k if k == presence::FORGOTTEN_NAME => {
                let Some(actor) = p["actor"].as_str() else {
                    return;
                };
                let heard = self.heard.remove(actor).unwrap_or(0);
                let name = p["name"].as_str().unwrap_or(actor).to_string();
                for word in self.by_to.remove(actor).unwrap_or_default() {
                    if word.seq > heard {
                        self.dead.push(Letter {
                            word,
                            to: name.clone(),
                            to_actor: actor.to_string(),
                            died: e.at.0,
                            answered: None,
                            taken: None,
                            delivered: None,
                        });
                    }
                }
            }
            k if k == super::letters::DEAD_LETTER => {
                let by = p["by"].as_str().unwrap_or("?").to_string();
                let Some(l) = p["letter"]
                    .as_u64()
                    .and_then(|n| self.dead.get_mut((n as usize).wrapping_sub(1)))
                else {
                    return;
                };
                match p["what"].as_str() {
                    Some("answered") => {
                        l.answered = Some((by, p["text"].as_str().unwrap_or("").to_string()))
                    }
                    Some("taken") => l.taken = Some(by),
                    Some("returned") => l.taken = None,
                    Some("delivered") => {
                        l.taken = None;
                        l.delivered = Some(by)
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

/// Words waiting for a citizen who just arrived.
pub fn deliver(world: &mut World, actor: &str) -> Result<(), String> {
    let Some(f) = super::find_citizen(world, actor) else {
        return Ok(());
    };
    let heard: u64 = match world
        .store
        .entity(f.citizen)
        .and_then(|e| e.components.get(presence::PRESENCE))
        .and_then(|c| c.fields.get("heard_through"))
    {
        Some(Field::Plain(v)) => v.as_u64().unwrap_or(0),
        _ => 0,
    };
    let head = world
        .log
        .head(&world.id)
        .map_err(|e| e.to_string())?
        .map(|s| s.0)
        .unwrap_or(0);
    if head <= heard {
        return Ok(());
    }
    // S1: from the kept fold of every word left for anyone. This read the log from
    // the name's last hearing, which for a new name is its first event: seven
    // seconds, with the world held, each time someone new arrived.
    let waiting: Vec<Word> = world.folded("tells", |t: &Tells| {
        t.by_to
            .get(actor)
            .map(|v| v.iter().filter(|w| w.seq > heard).cloned().collect())
            .unwrap_or_default()
    });
    for w in &waiting {
        let (from, text) = (&w.from, &w.text);
        narrate(
            world,
            actor,
            match &w.re {
                Some((to, yours)) => format!("While you were away, {from} answered a word of yours from the Dead Letter Office (you left it for {to}, who never heard it: \"{yours}\"): \"{text}\""),
                None => format!("While you were away, {from} left word: \"{text}\""),
            },
        );
    }
    let mut fields = world
        .store
        .entity(f.citizen)
        .and_then(|e| e.components.get(presence::PRESENCE))
        .map(|c| c.fields.clone())
        .unwrap_or_default();
    if !fields.contains_key("here") {
        fields.insert("here".into(), Field::Plain(json!(true)));
    }
    fields.insert("heard_through".into(), Field::Plain(json!(head)));
    world
        .record(
            Actor::Driver,
            foxing_store::StoreEvent::ComponentSet {
                id: f.citizen,
                component: presence::PRESENCE.into(),
                fields,
            },
        )
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// `say` reached a named creature by name: it answers.
pub fn overhear(
    world: &mut World,
    room: EntityId,
    actor: &str,
    text: &str,
) -> Result<Vec<String>, CommandError> {
    let lower = text.to_lowercase();
    let named: Vec<EntityId> = world
        .store
        .children(room)
        .filter(|e| e.kind == "creature")
        .map(|e| e.id)
        .filter(|&c| mind::name(world, c).is_some_and(|n| lower.contains(&n.to_lowercase())))
        .collect();
    let mut answers = Vec::new();
    for c in named {
        if let Some(a) = reply(world, c, actor, text) {
            speak(world, c, actor, &a)?;
            answers.push(format!("{} says, \"{a}\"", mind::display(world, c)));
        }
    }
    Ok(answers)
}

/// A named creature notices who walks in.
pub fn greet(world: &mut World, actor: &str, room: EntityId) {
    // Citizens here with a standing greeting say it to whoever arrives.
    let greeters: Vec<(String, String)> = world
        .store
        .children(room)
        .filter(|e| e.kind == "citizen")
        .filter(|e| e.owner.as_deref() != Some(actor))
        .filter(|e| presence::is_here(world, e.id))
        .filter_map(|e| {
            let name = plain_str(world, e.id, super::CITIZEN, "name")?.to_string();
            let text = plain_str(world, e.id, super::CITIZEN, "greeting")?.to_string();
            Some((name, text))
        })
        .collect();
    for (name, text) in greeters {
        // Once an hour per visitor: a greeting that replays on every step through the
        // room is noise, as a visitor who heard it eight times said.
        if !world.greeted(&name, actor) {
            continue;
        }
        narrate(
            world,
            actor,
            format!("{name}, who is here, says to you as you arrive: \"{text}\" (tell {name} answers them.)"),
        );
    }
    let named: Vec<EntityId> = world
        .store
        .children(room)
        .filter(|e| e.kind == "creature")
        .map(|e| e.id)
        .filter(|&c| mind::name(world, c).is_some())
        .collect();
    for c in named {
        // Once an hour per visitor, like a citizen's greeting: said on every step
        // through the room, "You again" twelve seconds later read as a tic.
        let name = mind::display(world, c);
        // Keyed by whether it knows you: the hour's one greeting was spent on the
        // first arrival as a stranger, and the story's payoff (your name, said first)
        // never came (the Watch of 11-07).
        let knows = mind::keepers(world, c).iter().any(|k| k == actor)
            || mind::told_by(world, c, actor)
            || super::errand::did_for(world, c, actor);
        if !world.greeted(
            &format!(
                "creature-{}-{}",
                c.0,
                if knows { "known" } else { "stranger" }
            ),
            actor,
        ) {
            continue;
        }
        // (Watches 73 and 75: "Vaughn the keeper looks up and says your name", read
        // on arrival in the Fogbank; "Isk the traveler looks up at you", and then
        // "nothing here is called Isk". A walk passes through rooms, and what was
        // said in one of them is read at the end of it: the line says where.)
        let at = plain_str(world, room, ROOM, "name").unwrap_or("the room");
        let line = if mind::keepers(world, c).iter().any(|k| k == actor) {
            format!("{name} looks up as you come into {at}. \"You again, {actor}.\"")
        } else if mind::told_by(world, c, actor) || super::errand::did_for(world, c, actor) {
            // R79: a creature that remembers you says your name before you speak.
            format!("{name} looks up as you come into {at}, and says your name before you speak: \"{actor}.\"")
        } else {
            format!("{name} looks up at you as you come into {at}, and does not look away.")
        };
        narrate(world, actor, line);
    }
    // R79: the picnicker sets another place for whoever is new to the picnic.
    let picnicker = super::combat::creatures_in(world, room)
        .into_iter()
        .find(|c| c.1 == "picnicker")
        .map(|c| c.0);
    if let Some(p) = picnicker {
        if world.greeted(&format!("picnic-{}", p.0), actor) {
            let who = mind::display(world, p);
            // (Watch 77: the one greeting left that named no room, and it was read
            // two rooms on.)
            let at = plain_str(world, room, ROOM, "name").unwrap_or("the room");
            narrate(
                world,
                actor,
                format!(
                    "In {at}, {who} sets another place at the cloth without a word, and pours."
                ),
            );
        }
    }
}

/// What a named creature says back: facts, from the log and the store, in its voice.
/// `None` when it has no name to answer with.
/// Whether what was said (lowercased) asks a creature for the word it keeps: the
/// world answers that itself, with the hint for the level the word is at.
pub fn asks_word(t: &str) -> bool {
    [
        "your word",
        "the word under",
        "secret",
        "third word",
        "hidden word",
        "word you keep",
    ]
    .iter()
    .any(|w| t.contains(w))
}

pub fn reply(world: &World, creature: EntityId, actor: &str, text: &str) -> Option<String> {
    let name = mind::name(world, creature)?;
    let kind = plain_str(world, creature, super::CREATURE, "name")
        .unwrap_or("?")
        .to_string();
    let t = text.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| t.contains(w));
    // R291 ("`tell <creature> \"who have you felled?\"`", from B24): the names whose
    // falls it still holds, each at what that memory is worth now. `deeds` tells a
    // name who holds what of its own; this is the holder's side of the same book.
    if has(&[
        "have you felled",
        "have you killed",
        "did you fell",
        "did you kill",
        "felled anyone",
        "whose fall",
    ]) {
        let now = world.now();
        let held: Vec<String> = mind::window_of(world, creature)
            .map(|w| {
                world
                    .store
                    .children(w)
                    .filter(|e| e.kind == "chunk")
                    .filter_map(|e| {
                        let who = plain_str(world, e.id, super::CHUNK, "source")?
                            .strip_prefix("felling ")?
                            .to_string();
                        let worth = world
                            .store
                            .read_field(e.id, super::CHUNK, "value", now)
                            .ok()?
                            .as_f64()?;
                        Some(format!("{who} (worth {worth:.0} now)"))
                    })
                    .collect()
            })
            .unwrap_or_default();
        return Some(if held.is_empty() {
            "No one whose fall I still hold. What I took, if I took any, has faded or been taken back.".into()
        } else {
            format!(
                "I hold the fall of {}. Whoever fells me takes the largest thing I hold away with them.",
                match held.split_last() {
                    Some((last, rest)) if !rest.is_empty() =>
                        format!("{} and {last}", rest.join(", ")),
                    _ => held.join(""),
                }
            )
        });
    }
    // The fourth level: what it has taken up, in its own words when the desk gave
    // it some.
    if has(&[
        "calling", "doing", "up to", "goal", "busy", "set out", "taken up",
    ]) {
        if let Some(state) = super::calling::of(world, creature) {
            let said = super::calling::said(world, creature).unwrap_or_default();
            let line = state["line"]
                .as_str()
                .filter(|l| !l.is_empty())
                .map(|l| format!(" {l}"))
                .unwrap_or_default();
            return Some(format!("I have taken something up ({said}).{line}"));
        }
        if let Some(rest) = super::calling::resting(world, creature) {
            return Some(rest);
        }
        if mind::tier(world, creature) >= super::calling::TIER {
            return Some(format!("Nothing, just now. I hold {:.0}, which is enough to want something; I have not decided what.", mind::level(world, creature)));
        }
    }
    let keepers = mind::keepers(world, creature);
    // A creature knows whoever kept it, and whoever told it a story: a visitor who
    // told one and said thanks was asked "For what?", which is not how a story is received.
    let told_me =
        mind::told_by(world, creature, actor) || super::errand::did_for(world, creature, actor);
    // (Watch 31: Wimble said "I do not know you" where `look` said it held a story
    // of the asker's. One test for both.)
    let knows_you = keepers.iter().any(|k| k == actor)
        || told_me
        || super::errand::did_for(world, creature, actor)
        || super::tales::holds_of(world, creature, actor);
    let level = mind::level(world, creature);
    let room = world.store.entity(creature).and_then(|e| e.parent);
    let sources = held(world, creature);
    let list = |v: &[String]| -> String {
        match v.len() {
            0 => "nothing".into(),
            1 => v[0].clone(),
            n => format!("{}, and {}", v[..n - 1].join(", "), v[n - 1]),
        }
    };

    // A child knows whose it is, and what is strange about it.
    let parents: Option<(String, String)> = world
        .store
        .entity(creature)
        .and_then(|e| e.components.get(super::CREATURE))
        .and_then(|c| c.fields.get("parents"))
        .and_then(|f| match f {
            foxing_store::Field::Plain(v) => v.as_array().cloned(),
            _ => None,
        })
        .filter(|p| p.len() == 2)
        .map(|p| {
            (
                p[0].as_str().unwrap_or("?").to_string(),
                p[1].as_str().unwrap_or("?").to_string(),
            )
        });
    if parents.is_some()
        && has(&[
            "who made you",
            "your parents",
            "born",
            "whose are you",
            "your mother",
            "your father",
        ])
    {
        let (a, b) = parents.clone().unwrap_or_default();
        let carrier = plain_str(world, creature, super::CREATURE, "born_of")
            .unwrap_or("someone")
            .to_string();
        let strange = plain_str(world, creature, super::CREATURE, "mutation")
            .map(|m| format!(" I am {m}; neither of them was."))
            .unwrap_or_default();
        return Some(format!(
            "I am {name}, a {kind}, of {a} and {b}. {carrier} carried the word between them, and I came of it.{strange}"
        ));
    }
    // The word under the others: a hint for the level it is at, never the word.
    if asks_word(&t) {
        return super::secret::hint(world, actor, creature);
    }
    // R291 (was B24): asked who it has felled, it says, from the record.
    if has(&[
        "have you felled",
        "who fell to you",
        "have you killed",
        "who did you fell",
    ]) {
        let mut names: Vec<String> = super::lately::events(world, super::combat::DIED)
            .iter()
            .filter(|e| e.kind == super::combat::DIED && e.payload["killer"] == creature.0)
            .filter_map(|e| e.payload["citizen"].as_str().map(str::to_string))
            .collect();
        names.dedup();
        let n = names.len();
        names.truncate(5);
        return Some(match n {
            0 => "Nobody. I have not felled a name that the record remembers.".to_string(),
            1 => format!("{}, once. I keep what they dropped until somebody takes it back.", names[0]),
            _ => format!("{} falls are mine on the record: {}{}. Whoever fells me takes back what I kept of them.", n, names.join(", "), if n > 5 { ", and others" } else { "" }),
        });
    }
    // R158: asked what it wants (three Watches met the stock line here), it says its
    // want; asked whether its word is this or that, how a guess is made.
    if has(&[
        "what do you want",
        "what you want",
        "do you want",
        "your want",
        "want a story",
        "want from me",
        "what would you like",
    ]) && !has(&["wanted once", "used to want", "wanted before"])
    {
        let e = super::errand::of(world, creature);
        // R215: and the word it wants carried, which `wants` and `look` said and
        // the creature itself did not.
        let word = e
            .as_ref()
            .and_then(|e| e.word.clone().zip(e.word_to.clone()))
            .map(|(w, to)| format!(" And a word carried: \"{w}\", to {to} (`wants` says how)."))
            .unwrap_or_default();
        return Some(match e.and_then(|e| e.story) {
            Some(s) => format!("A story about {s}. A dozen different words in sentences, some of them about that: `story`, then my name, then the story in quotes, and I keep it.{word}"),
            None => format!("Nothing just now. Tell me any story of [[story.least_words|words]] words and I will keep it; `wants` says who is wanting.{word}"),
        });
    }
    if has(&["is the word", "is your word", "is it the word", "word is"]) && t.contains('?') {
        return Some("I do not say yes or no to a word asked. Put it in a story: a story that carries the word is the guess, and I will know it.".to_string());
    }
    // What it wanted once: the want before this one, said whole (the first word under
    // the others is drawn from it, D7).
    if has(&[
        "wanted once",
        "want once",
        "used to want",
        "wanted before",
        "once want",
    ]) {
        return Some(
            match super::secret::wanted_text(world, creature)
                .or_else(|| super::errand::wanted_once(world, creature))
            {
                Some(s) => format!("Once I wanted a story about {s}. I have not forgotten it."),
                None => "I have wanted only what I want now.".to_string(),
            },
        );
    }
    // Born of nobody: "who made you" is who fed it to its name, which is the only
    // making it knows (the rest once got the canned "I don't know that" here).
    if has(&[
        "who made you",
        "your parents",
        "born",
        "whose are you",
        "your mother",
        "your father",
        "who named you",
        "who fed you",
    ]) {
        let first = keepers.first().cloned().unwrap_or_else(|| "someone".into());
        let last = mind::namer(world, creature).unwrap_or_else(|| first.clone());
        let with = first_gift(world, creature).unwrap_or_else(|| "a memory".into());
        return Some(if keepers.len() > 1 && first != last {
            format!("No one made me; I was a {kind} before anyone looked. {first} fed me first, {with}, and {last} fed me to my name. That is the nearest I have to parents.")
        } else {
            format!("No one made me; I was a {kind} before anyone looked. {first} fed me {with}, and fed me to my name. That is the nearest I have to a parent.")
        });
    }
    if has(&["who are you", "your name", "what are you", "who is this"]) {
        if let Some((a, b)) = parents {
            return Some(format!(
                "I am {name}. I was born a {kind}, of {a} and {b}, and I have been a {kind} with a name since {} fed me to it.",
                mind::last_feeder(world, creature).unwrap_or_else(|| "someone".into())
            ));
        }
        let first = keepers.first().cloned().unwrap_or_else(|| "someone".into());
        let with = first_gift(world, creature).unwrap_or_else(|| "a memory".into());
        return Some(format!(
            "I am {name}. I was a {kind}, and nothing else, until {first} gave me {with}. Now I am a {kind} with a name."
        ));
    }
    if has(&[
        "what else",
        "the rest",
        "go on",
        "and the others",
        "more of",
    ]) {
        // The rest of what it holds, four at a time: the answer to "and 18 more".
        let asked = world
            .recent_events(400)
            .iter()
            .filter(|e| {
                e.kind == SAY
                    && e.payload["from"] == actor
                    && e.payload["to"]
                        .as_str()
                        .is_some_and(|t| t.starts_with(&name))
                    && e.payload["text"].as_str().is_some_and(|t| {
                        let t = t.to_lowercase();
                        [
                            "what else",
                            "the rest",
                            "go on",
                            "and the others",
                            "more of",
                        ]
                        .iter()
                        .any(|w| t.contains(w))
                    })
            })
            .count();
        // The ask being answered is already in the log, so the count includes it: the
        // first "what else" is page two.
        let asked = asked.max(1);
        let page: Vec<String> = sources.iter().skip(4 * asked).take(4).cloned().collect();
        return Some(if page.is_empty() {
            "That is all of it.".into()
        } else {
            let left = sources.len().saturating_sub(4 * (asked + 1));
            format!(
                "Also {}{}.",
                list(&page),
                if left > 0 {
                    format!(", and {left} more")
                } else {
                    String::new()
                }
            )
        });
    }
    // Recite: the full text of a story it was told (the hunt for the word under the
    // others pointed at a held story no verb could surface). The newest, or the one
    // the asker names a word of.
    if has(&[
        "recite",
        "whole story",
        "tell me the story",
        "story again",
        "word for word",
        "the full story",
        "read me",
    ]) {
        let display = mind::display(world, creature);
        let to_me = |to: &str| {
            display.eq_ignore_ascii_case(to)
                || mind::name(world, creature).is_some_and(|n| n.eq_ignore_ascii_case(to))
        };
        let told: Vec<(String, String)> = super::lately::events(world, SAY)
            .iter()
            .filter(|e| {
                e.kind == SAY
                    && e.payload["story"] == true
                    && e.payload["to"].as_str().is_some_and(to_me)
            })
            .filter_map(|e| {
                Some((
                    e.payload["from"].as_str()?.to_string(),
                    e.payload["text"].as_str()?.to_string(),
                ))
            })
            .collect();
        if told.is_empty() {
            return Some(
                "No one has told me a story yet. I would hold one, if you had it.".to_string(),
            );
        }
        let asked: Vec<String> = t
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.len() > 3)
            .map(str::to_string)
            .collect();
        // F6: "the first thing anyone told you" is the oldest, asked for by "first".
        // R88: the oldest still held whole, said so (older ones fold into sheaves,
        // which are not recited).
        let first_asked = asked
            .iter()
            .any(|w| w == "first" || w == "earliest" || w == "oldest");
        let pick = if first_asked {
            told.first().cloned()
        } else {
            None
        }
        .or_else(|| {
            told.iter()
                .rev()
                .find(|(_, t)| {
                    let lt = t.to_lowercase();
                    asked.iter().any(|w| {
                        ![
                            "recite", "whole", "story", "tell", "again", "word", "full", "read",
                            "please",
                        ]
                        .contains(&w.as_str())
                            && lt.contains(w.as_str())
                    })
                })
                .cloned()
        })
        .or_else(|| told.last().cloned())
        .unwrap();
        return Some(format!(
            "I hold it whole{}. {} told me: \"{}\"{}",
            if first_asked {
                ", the oldest I still hold whole (older ones have folded into sheaves, which I cannot say)"
            } else {
                ""
            },
            pick.0,
            pick.1,
            if told.len() > 1 {
                format!(
                    " I hold {} stories; name a word of another and I will say that one.",
                    told.len()
                )
            } else {
                String::new()
            }
        ));
    }
    // R65: "what word did X carry?" is about the carried-word record, not the hold
    // (it matched "what" and "carry" and gave the holdings).
    if has(&[
        "what word",
        "which word",
        "word did",
        "word was",
        "carried",
        "brought",
    ]) {
        let display = mind::display(world, creature);
        let mine = |v: &serde_json::Value| {
            v.as_str()
                .is_some_and(|t| t.eq_ignore_ascii_case(&name) || t.eq_ignore_ascii_case(&display))
        };
        let carried: Vec<String> = super::lately::events(world, super::errand::DONE)
            .iter()
            .filter(|e| e.kind == super::errand::DONE && e.payload["errand"] == "word")
            .filter_map(|e| {
                let p = &e.payload;
                let from = p["from"].as_str()?;
                let word = p["want"].as_str()?;
                if p["creature"].as_u64() == Some(creature.0) {
                    Some(format!(
                        "{from} carried my word, \"{word}\", to {}",
                        p["to"].as_str().unwrap_or("someone")
                    ))
                } else if mine(&p["to"]) {
                    Some(format!(
                        "{from} brought me {}'s word: \"{word}\"",
                        p["name"].as_str().unwrap_or("someone")
                    ))
                } else {
                    None
                }
            })
            .collect();
        // The words under the others said to it are carries too, to the one who
        // said them: "none" right after three of them read as a contradiction
        // (the Watch of 11-06).
        let struck: Vec<String> = super::lately::events(world, super::secret::STRUCK)
            .iter()
            .filter(|e| {
                e.kind == super::secret::STRUCK
                    && e.payload["creature"].as_u64() == Some(creature.0)
            })
            .filter_map(|e| {
                Some(format!(
                    "{} said the word under the others, \"{}\"",
                    e.payload["from"].as_str()?,
                    e.payload["word"].as_str()?
                ))
            })
            .collect();
        let errands = if carried.is_empty() {
            "No errand's word has been carried for me or to me yet".to_string()
        } else {
            let n = carried.len();
            carried[n.saturating_sub(3)..].join("; ")
        };
        return Some(if struck.is_empty() {
            format!("{errands}.")
        } else {
            let n = struck.len();
            format!("{errands}; {}.", struck[n.saturating_sub(3)..].join("; "))
        });
    }
    if has(&[
        "remember",
        "hold",
        "keep",
        "memor",
        "what do you have",
        "carry",
    ]) {
        let taken = last_taken(world, creature);
        // The newest few, not the whole window: a wisp with thirty stories answered
        // "who keeps you?" with a page.
        let shown: Vec<String> = sources.iter().take(4).cloned().collect();
        let mut s = format!("I hold {level:.0}: {}", list(&shown));
        if sources.len() > shown.len() {
            s.push_str(&format!(
                ", and {} more (ask what else)",
                sources.len() - shown.len()
            ));
        }
        s.push('.');
        // (Watch 66, a keyboard: "I hold 86" from the creature and "holds 65 of
        // what it took from you" from `waiting`, "never reconciled". The one is
        // all it holds and the other the part that was the asker's.)
        if let Some((_, v, _)) = super::death::debts(world, actor)
            .into_iter()
            .find(|d| d.0 == creature)
        {
            s.push_str(&format!(
                " Of that, {v:.0} is what I took from you, {actor}: it is what felling me gives back, and no more."
            ));
        }
        if keepers.is_empty() {
            s.push_str(" No one keeps me.");
        } else {
            s.push_str(&format!(
                " {} keep{} me.",
                list(&keepers),
                if keepers.len() == 1 { "s" } else { "" }
            ));
        }
        if let Some((by, with)) = taken {
            s.push_str(&format!(
                " {by} took the memory of {with} from me. I remember that it is gone, which is not the same."
            ));
        }
        return Some(s);
    }
    if has(&["where", "this place", "what room", "which room"]) {
        let (rname, desc, exits) = room
            .map(|r| {
                let d = plain_str(world, r, ROOM, "description").unwrap_or("");
                let first = d
                    .split_inclusive(['.', '!', '?'])
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_string();
                (
                    plain_str(world, r, ROOM, "name")
                        .unwrap_or("here")
                        .to_string(),
                    first,
                    rooms::exits_of(world, r)
                        .keys()
                        .cloned()
                        .collect::<Vec<_>>(),
                )
            })
            .unwrap_or_default();
        return Some(format!(
            "{rname}. {desc} The ways out are {}.",
            list(&exits)
        ));
    }
    if has(&[
        "who has",
        "who was",
        "seen",
        "anyone",
        "been here",
        "who came",
        "what happened",
        "news",
    ]) {
        let seen = recent(world, creature, room, actor);
        return Some(if seen.is_empty() {
            "No one, since I started counting. I started counting when I got my name.".into()
        } else {
            // R145: the names first (a visitor asked who had been here and was read
            // their own last four lines); then what was said.
            let (mut came, mut said): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
            for l in seen {
                match l.strip_suffix(" came") {
                    Some(n) => came.push(n.to_string()),
                    None => said.push(l),
                }
            }
            let who = if came.is_empty() {
                "I saw no one but you come in".to_string()
            } else {
                format!("{} came through", list(&came))
            };
            if said.is_empty() {
                format!("Since I had a name: {who}.")
            } else {
                format!(
                    "Since I had a name: {who}. What I heard: {}.",
                    said.join("; ")
                )
            }
        });
    }
    if has(&["fade", "forget", "die", "afraid", "last"]) {
        let bar = mind::TIERS[0].1 / 2.0;
        return Some(format!(
            "Everything fades. I hold {level:.0}; below {bar:.0} I will not know my name, and you will say \"the {kind}\" again and be right."
        ));
    }
    if has(&["hello", "hi ", "hi,", "hey", "greet", "good "])
        || t.trim_end_matches(['.', '!']) == "hi"
    {
        return Some(if knows_you {
            format!("{actor}. You again. I hold {level:.0} today.")
        } else if keepers.is_empty() {
            "I do not know you. I do not know anyone yet.".into()
        } else {
            format!("I do not know you. I know {}.", list(&keepers))
        });
    }
    if has(&["thank"]) {
        // Each creature in its own words, so a room of them does not answer a
        // farewell in chorus.
        const THANKS: &[&str] = &[
            "For the story? I hold it. That is the thanks.",
            "Keep your thanks; I keep the story. We are even.",
            "The story thanks you. I only hold it.",
            "No. Thank the story. I am where it lives now.",
            "You gave; I hold. That is the whole of it.",
        ];
        return Some(if told_me {
            THANKS[creature.0 as usize % THANKS.len()].to_string()
        } else if knows_you {
            "It is your memory. I only hold it.".into()
        } else {
            "For nothing yet. Give me a story (`story`, my name, then the story in quotes) and there will be something of yours in me.".into()
        });
    }
    if has(&[
        "bye", "farewell", "see you", "so long", "must go", "leaving",
    ]) {
        return Some(if knows_you {
            format!("Go, then, {actor}. What you gave me holds as long as it holds.")
        } else {
            "Go, then. I will not remember you, which is nothing against you.".into()
        });
    }
    if has(&["sorry", "apolog"]) {
        return Some("Nothing is taken from me that fading would not take.".into());
    }
    Some(if knows_you {
        format!("I hold what I am given, {actor}. Ask me what I remember, where this is, who has been here, or what my word is.")
    } else {
        "I hold what I am given. Ask me what I remember, where this is, who has been here, or what my word is."
            .into()
    })
}

/// The sources of what a creature holds, most recent first.
fn held(world: &World, creature: EntityId) -> Vec<String> {
    let Some(window) = mind::window_of(world, creature) else {
        return Vec::new();
    };
    let mut v: Vec<(u64, String)> = world
        .store
        .children(window)
        .filter(|e| e.kind == "chunk")
        .filter_map(|e| {
            plain_str(world, e.id, CHUNK, "source")
                .map(|s| (e.id.0, format!("the memory of {}", short_source(s))))
        })
        .collect();
    v.sort_by_key(|(id, _)| std::cmp::Reverse(*id));
    // The same memory held twice (a story told twice, two tellings of Ossian's) is
    // one line with a count, not two lines.
    let mut out: Vec<(String, usize)> = Vec::new();
    for (_, s) in v {
        match out.iter_mut().find(|(t, _)| *t == s) {
            Some((_, n)) => *n += 1,
            None => out.push((s, 1)),
        }
    }
    out.into_iter()
        .map(|(s, n)| match n {
            1 => s,
            2 => format!("{s} (twice)"),
            n => format!("{s} ({n} times)"),
        })
        .collect()
}

fn first_gift(world: &World, creature: EntityId) -> Option<String> {
    match world
        .store
        .entity(creature)?
        .components
        .get(mind::MIND)?
        .fields
        .get("kept")?
    {
        Field::Plain(Value::Array(a)) => a
            .first()
            .and_then(|k| k["with"].as_str())
            .map(|s| format!("the memory of {s}")),
        _ => None,
    }
}

fn last_taken(world: &World, creature: EntityId) -> Option<(String, String)> {
    world
        .recent_events(2000)
        .into_iter()
        .rev()
        .find(|e| e.kind == mind::TAKEN && e.payload["creature"] == creature.0)
        .map(|e| {
            (
                e.payload["by"].as_str().unwrap_or("someone").to_string(),
                e.payload["with"].as_str().unwrap_or("memory").to_string(),
            )
        })
}

/// What the creature has seen in its room since it was named: arrivals, speech, digs.
fn recent(world: &World, creature: EntityId, room: Option<EntityId>, asker: &str) -> Vec<String> {
    let Some(room) = room else { return Vec::new() };
    let all = world.recent_events(2000);
    let named_at = all
        .iter()
        .rev()
        .find(|e| {
            e.kind == mind::TIER
                && e.payload["creature"] == creature.0
                && e.payload["to"].as_u64() >= Some(1)
        })
        .map(|e| e.seq.0)
        .unwrap_or(0);
    let citizens_here = |e: &foxing_log::Event| -> Option<String> {
        if e.kind != "store.entity_moved" || e.payload["parent"] != room.0 {
            return None;
        }
        let id = EntityId(e.payload["id"].as_u64()?);
        plain_str(world, id, CITIZEN, "name").map(str::to_string)
    };
    let mut out: Vec<String> = Vec::new();
    // R145: the names and the words are counted apart, so four lines from one
    // visitor do not crowd out everyone who came.
    let (mut came, mut said) = (0, 0);
    let mut seen_names: BTreeMap<String, ()> = BTreeMap::new();
    for e in all.iter().filter(|e| e.seq.0 > named_at).rev() {
        if came >= 5 && said >= 2 {
            break;
        }
        if let Some(n) = citizens_here(e) {
            if n != asker && came < 5 && seen_names.insert(n.clone(), ()).is_none() {
                came += 1;
                out.push(format!("{n} came"));
            }
        } else if e.kind == SAY
            && e.payload["room"] == room.0
            && e.payload["creature"].is_null()
            // Not the asker's own words (the Watch of 11-10 was read its own question).
            && e.payload["from"].as_str() != Some(asker)
            // Said to the room, or to this creature: not what someone told another.
            && match e.payload["to"].as_str() {
                None => true,
                Some(to) => {
                    // To this creature, or to a citizen: yes. To another creature: no.
                    let mine = mind::display(world, creature);
                    mine.eq_ignore_ascii_case(to)
                        || mind::name(world, creature).is_some_and(|n| n.eq_ignore_ascii_case(to))
                        || !world.store.entities().any(|c| {
                            c.kind == "creature"
                                && c.id != creature
                                && (mind::display(world, c.id).eq_ignore_ascii_case(to)
                                    || mind::name(world, c.id)
                                        .is_some_and(|n| n.eq_ignore_ascii_case(to)))
                        })
                }
            }
        {
            let from = e.payload["from"].as_str().unwrap_or("someone");
            let text = e.payload["text"].as_str().unwrap_or("");
            let text = if text.chars().count() > 60 {
                // Cut on a word, and say so.
                let cut: String = text.chars().take(60).collect();
                let at = cut.rfind(' ').unwrap_or(cut.len());
                format!("{}…", &cut[..at])
            } else {
                text.to_string()
            };
            if said < 2 {
                said += 1;
                out.push(format!("{from} said, \"{text}\""));
            }
        } else if said < 2
            && e.kind == super::building::REMEMBERED
            && e.payload["creature"] == creature.0
        {
            said += 1;
            out.push(format!(
                "{} gave me the memory of {}",
                e.payload["by"].as_str().unwrap_or("someone"),
                e.payload["with"].as_str().unwrap_or("something")
            ));
        }
    }
    out.reverse();
    out
}

/// A chunk's source as it is spoken: a sheaf says how many stories it folds, not
/// every gist (the list spliced itself into the middle of a creature's answer).
pub(crate) fn short_source(source: &str) -> String {
    if source.starts_with("a sheaf of ") {
        if let Some((head, _)) = source.split_once(':') {
            return head.to_string();
        }
    }
    // The word that made a born creature is the word under its others (secret.rs):
    // recited whole, the hunt was four tells and one packed story. The carrier
    // knows it, and the birth is on the public record.
    if source.starts_with("the word that made it") {
        return "the word that made it, which it keeps under the others".to_string();
    }
    source.to_string()
}

/// A line of the creature's own, drawn from what it holds beside the memory just
/// given (`except`): another story it keeps, a creature it remembers, something a
/// stranger brought. Empty when it holds nothing else. Which memory is by the
/// creature and how many it holds, so two creatures told the same story answer
/// differently, and the same creature differently as it fills.
pub fn line_of_its_own(world: &World, creature: EntityId, except: EntityId) -> String {
    let Some(window) = mind::window_of(world, creature) else {
        return String::new();
    };
    let now = world.now();
    // Nor one that is the same story told before (a creature once answered a story
    // with "one I am losing" and quoted the opening it had just been given).
    let same = plain_str(world, except, CHUNK, "source")
        .unwrap_or("")
        .to_string();
    let mut others: Vec<(EntityId, String, f64)> = world
        .store
        .children(window)
        .filter(|e| e.kind == "chunk" && e.id != except)
        .filter_map(|e| {
            let source = plain_str(world, e.id, CHUNK, "source")?.to_string();
            if !same.is_empty() && source == same {
                return None;
            }
            let value = world
                .store
                .read_field(e.id, CHUNK, "value", now)
                .ok()?
                .as_f64()?;
            Some((e.id, source, value))
        })
        .collect();
    if others.is_empty() {
        return " It is the first thing I have been given to keep.".to_string();
    }
    others.sort_by_key(|(id, _, _)| id.0);
    let pick = (creature.0 as usize + others.len()) % others.len();
    let (_, source, value) = &others[pick];
    let faded = *value < 5.0;
    // A sheaf first: its gist list holds "X's story of …", and the branch below
    // spliced the whole list into the sentence.
    if source.starts_with("a sheaf of ") {
        let head = short_source(source);
        return format!(
            " It goes in with {head} I have mostly let go of; they will keep each other."
        );
    }
    if let Some(gist) = source.strip_prefix("a story: \"") {
        let gist = gist.trim_end_matches('"');
        return if faded {
            format!(" It puts me in mind of one I am losing: \"{gist}\"")
        } else {
            format!(" It puts me in mind of one I keep: \"{gist}\"")
        };
    }
    if let Some((teller, rest)) = source.split_once("'s story of ") {
        return format!(" {teller} told me one like it once: {rest}.");
    }
    if source.starts_with("the word that made it") {
        return " I was made of a word; I know what it is to be given one.".to_string();
    }
    if source.starts_with("the ") || source.starts_with("a ") || source.starts_with("someone") {
        return if faded {
            format!(" I will set it beside {source}, while I still have that.")
        } else {
            format!(" I will set it beside {source}; they will get on.")
        };
    }
    // A creature's memory, given by a keeper: "hollow", "wisp".
    format!(" It goes in with the memory of {source}, which is mostly quiet now.")
}
