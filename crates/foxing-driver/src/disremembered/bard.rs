//! L2: the teller's craft.
//!
//! David, 11-21: "we should up the complexity and variety, add mischief opportunities
//! and make it more aligned with a bard's personality (Elizabethan rather than D&D).
//! Experienced tellers can get temporary nicknaming abilities for example or bonus at
//! pleading cases. Saul Goodman types that can talk people into things." Then:
//! "L2a:1 / L2b:1 / L2c:5 / L2d: recourses allowed / L2e: start with your suggestions".
//!
//! A story was the one thing a teller could say, and after twenty-five minutes it was
//! "the same dozen-word story every time" (the Watch of 11-21). Five forms beside it,
//! each wanting something the plain story does not:
//!
//! - `ballad <creature> "<text>"`: of a deed done lately, naming who did it and what
//!   fell (`deeds` lists them). The one sung of keeps a little for it.
//! - `jest <creature> "<text>" <who>`: at a name's expense, the name said in it. The
//!   jest stands on that name for an hour, where `look` shows it.
//! - `eulogy <creature> "<text>"`: for a name that fell, a thing felled, or a named
//!   creature lying shaken, which it rouses the sooner.
//! - `flyting <who> "<line>"`: a match of insults, against a named creature here or
//!   another name. Against a name it is a challenge that stands ten minutes; the
//!   answer is a flyting back, and the better line wins.
//! - `beseech <officer> "<text>" <name>`: a plea before one of the Conclave's
//!   officers on another name's behalf: a tattoo lifted, a word entered in an open
//!   case, a denied case put back before the bench.
//!
//! A teller's standing is counted, as a keeper's is, from what they have done in the
//! last day, so it fades as everything does: Prattler, Player, Wit, Laureate. It
//! opens `coax` (talking a creature into following, going, staying its hand, or
//! giving up a hint of its word), `dub` (an epithet that sticks to a name or a
//! creature for an hour), weight before the officers, and better pay from every
//! creature that already knows the teller.
//!
//! Every mark one name puts on another is signed, ends on its own, and can be struck
//! early by its wearer: a flyting won against whoever put it there.

use super::{combat, find_citizen, internal, mind, plain_str, CITIZEN, CREATURE, ROOM};
use crate::world::World;
use foxing_log::Actor;
use foxing_registry::{ActorKind, Args, CommandError, CommandSpec, Outcome, ParamType};
use foxing_store::{EntityId, Field};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// A teller did something that counts: `{by, what, ...}`. Public.
pub const PERFORMED: &str = "disremembered.performed";
/// A mark was put on a name or a creature, or struck: `{by, on, what, text}`. Public.
pub const MARKED: &str = "disremembered.marked";

const DAY_MS: i64 = 86_400_000;
const HOUR_MS: i64 = 3_600_000;
/// What a teller did is kept this many entries deep.
const DID_MAX: usize = 120;
/// A jest stands this long.
pub const JEST_MS: i64 = HOUR_MS;
/// An epithet, and a Laureate's.
pub const DUB_MS: i64 = HOUR_MS;
pub const DUB_LAUREATE_MS: i64 = 3 * HOUR_MS;
/// A challenge waits this long for its answer.
pub const CHALLENGE_MS: i64 = 10 * 60_000;
/// A creature hears one coaxing from a name this often.
pub const COAX_EVERY_MS: i64 = 5 * 60_000;
/// And follows this long.
pub const FOLLOW_MS: i64 = 10 * 60_000;
/// What a flyting won is worth.
pub const FLYTING_XP: f64 = 12.0;
/// D145 c: what an answered challenge is to the one who lost it.
pub const SHOW_XP: f64 = 4.0;
/// What being sung of, or mourned, is worth to the one named.
pub const NAMED_XP: f64 = 3.0;
/// An epithet's length.
pub const EPITHET_MAX: usize = 28;
/// A jest on a name, whole.
pub const JEST_MAX: usize = 240;
/// One name may flyte another to their face this often.
pub const CHALLENGE_AGAIN_MS: i64 = 30 * 60_000;
/// And is paid for this many wins over the same name in a day.
pub const PAID_WINS_A_NAME: usize = 2;
pub const LINE_MAX: usize = 120;

/// The rungs: points, title, what a creature that knows the teller pays on top.
/// (2, 4, 6, 9 for a day: a tester was a Wit in sixteen minutes. David, 11-22:
/// "raise the rungs".)
pub const TITLES: &[(usize, &str, f64)] = &[
    (3, "Prattler", 1.1),
    (6, "Player", 1.2),
    (9, "Wit", 1.3),
    (12, "Laureate", 1.5),
];

/// The officers a plea is made before.
pub const CONCLAVE: &[&str] = &["crier", "clerk", "bailiff", "tipstaff", "engrosser"];

pub const FORMS: &[&str] = &["ballad", "jest", "eulogy", "flyting", "beseech"];

fn citizen_field(world: &World, name: &str, key: &str) -> Option<Value> {
    let f = find_citizen(world, name)?;
    match world
        .store
        .entity(f.citizen)?
        .components
        .get(CITIZEN)?
        .fields
        .get(key)?
    {
        Field::Plain(v) if !v.is_null() => Some(v.clone()),
        _ => None,
    }
}

fn set_citizen(world: &mut World, name: &str, key: &str, v: Value) -> Result<(), CommandError> {
    let Some(f) = find_citizen(world, name) else {
        return Ok(());
    };
    let mut changes = BTreeMap::new();
    changes.insert(key.to_string(), Field::Plain(v));
    super::set_citizen_fields(world, name, f.citizen, changes)
}

fn creature_field(world: &World, c: EntityId, key: &str) -> Option<Value> {
    match world
        .store
        .entity(c)?
        .components
        .get(CREATURE)?
        .fields
        .get(key)?
    {
        Field::Plain(v) if !v.is_null() => Some(v.clone()),
        _ => None,
    }
}

fn set_creature(world: &mut World, c: EntityId, key: &str, v: Value) -> Result<(), CommandError> {
    let mut changes = BTreeMap::new();
    changes.insert(key.to_string(), Field::Plain(v));
    super::bindery::set_fields(world, Actor::Driver, c, CREATURE, changes)
        .map(|_| ())
        .map_err(internal)
}

/// What a name has done lately that a teller's standing counts: `[what, at]`, a day
/// deep.
fn did_list(world: &World, name: &str) -> Vec<(String, i64)> {
    let now = world.now().0;
    citizen_field(world, name, "bard")
        .and_then(|v| v["did"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|e| Some((e[0].as_str()?.to_string(), e[1].as_i64()?)))
        .filter(|(_, at)| now - at < DAY_MS)
        .collect()
}

/// Mark something done. Never fails a telling: what cannot be written is not counted.
pub fn did(world: &mut World, name: &str, what: &str) {
    let mut list = did_list(world, name);
    list.push((what.to_string(), world.now().0));
    if list.len() > DID_MAX {
        let cut = list.len() - DID_MAX;
        list.drain(..cut);
    }
    let v: Vec<Value> = list.iter().map(|(w, at)| json!([w, at])).collect();
    let _ = set_citizen(world, name, "bard", json!({ "did": v }));
}

/// Take back the newest of something done: a struck epithet frees its dubber.
fn undo(world: &mut World, name: &str, what: &str) {
    let mut list = did_list(world, name);
    if let Some(i) = list.iter().rposition(|(w, _)| w == what) {
        list.remove(i);
        let v: Vec<Value> = list.iter().map(|(w, at)| json!([w, at])).collect();
        let _ = set_citizen(world, name, "bard", json!({ "did": v }));
    }
}

/// The listeners that have had a retelling of this name inside the day.
pub(crate) fn retold_today(world: &World, name: &str) -> Vec<u64> {
    let now = world.now().0;
    did_list(world, name)
        .into_iter()
        .filter(|(_, at)| now - at < DAY_MS)
        .filter_map(|(w, _)| {
            w.strip_prefix("retelling/2:")
                .and_then(|id| id.parse().ok())
        })
        .collect()
}

/// How many times `what` was done in the last `ms`.
pub(crate) fn did_since(world: &World, name: &str, what: &str, ms: i64) -> usize {
    let now = world.now().0;
    did_list(world, name)
        .into_iter()
        .filter(|(w, at)| w == what && now - at < ms)
        .count()
}

pub(crate) fn last_did(world: &World, name: &str, what: &str) -> Option<i64> {
    did_list(world, name)
        .into_iter()
        .filter(|(w, _)| w == what)
        .map(|(_, at)| at)
        .max()
}

pub(crate) fn count_did(world: &World, name: &str, what: &str) -> usize {
    did_list(world, name)
        .iter()
        .filter(|(w, _)| w == what)
        .count()
}

/// How many named creatures know this name.
pub fn known_to(world: &World, name: &str) -> usize {
    world
        .store
        .of_kind("creature")
        .filter(|e| mind::name(world, e.id).is_some() && mind::knew(world, e.id, name))
        .count()
}

/// A teller's standing, and what it is counted from, in words.
pub fn standing(world: &World, name: &str) -> (usize, Vec<String>) {
    let known = known_to(world, name);
    let forms: BTreeSet<&str> = FORMS
        .iter()
        .copied()
        .filter(|f| count_did(world, name, f) > 0)
        .collect();
    let wants = count_did(world, name, "want");
    let carried = count_did(world, name, "carried");
    let words = count_did(world, name, "word");
    let won = count_did(world, name, "won");
    let mut points = 0;
    let mut said = Vec::new();
    let mut add = |n: usize, why: String| {
        if n > 0 {
            points += n;
            said.push(format!(
                "{why} ({n} point{})",
                if n == 1 { "" } else { "s" }
            ));
        }
    };
    add(
        match known {
            0..=2 => 0,
            3..=7 => 1,
            8..=14 => 2,
            _ => 3,
        },
        format!("{known} named creatures know you"),
    );
    add(
        match forms.len() {
            0 | 1 => 0,
            2 | 3 => 1,
            4 => 2,
            _ => 3,
        },
        format!(
            "{} of the five forms told today (two for a point, four for two, all five for three)",
            forms.len()
        ),
    );
    add(
        match wants {
            0 => 0,
            1..=3 => 1,
            4..=7 => 2,
            _ => 3,
        },
        format!(
            "{wants} wanted stor{} told today",
            if wants == 1 { "y" } else { "ies" }
        ),
    );
    add(
        match carried {
            0 => 0,
            1 | 2 => 1,
            _ => 2,
        },
        format!(
            "{carried} word{} carried today",
            if carried == 1 { "" } else { "s" }
        ),
    );
    add(words.min(1), "a hidden word said today".to_string());
    add(
        match won {
            0 => 0,
            1 | 2 => 1,
            _ => 2,
        },
        format!("{won} flyting{} won today", if won == 1 { "" } else { "s" }),
    );
    (points, said)
}

/// 0 for no title, else the rung, 1 to 4.
pub fn rung(world: &World, name: &str) -> usize {
    let (p, _) = standing(world, name);
    TITLES.iter().filter(|(need, _, _)| p >= *need).count()
}

pub fn title(world: &World, name: &str) -> Option<&'static str> {
    match rung(world, name) {
        0 => None,
        r => Some(TITLES[r - 1].1),
    }
}

/// What a creature that already knew the teller pays on top (L2c: being known pays).
///
/// L2h (David, 12-21: "let's build all"): one teller's ladder. The rung by things
/// told (`memory::TALE_RUNGS`) is the pay; the standing here is the title and
/// what a teller can do (`coax`, `dub`, `beseech`, "stay"), and pays nothing on
/// top. Two multipliers were said in two places and disagreed on a screen
/// (Watch 147: "1.5 times, for your standing" beside "your rung pays 2 times").
pub fn known_bonus(_world: &World, _name: &str, _creature: EntityId) -> f64 {
    1.0
}

fn names_here(world: &World, room: EntityId) -> Vec<String> {
    world
        .store
        .children(room)
        .filter(|e| e.kind == "citizen" && super::presence::is_here(world, e.id))
        .filter_map(|e| e.owner.clone())
        .collect()
}

fn room_of(world: &World, citizen: EntityId) -> Result<EntityId, CommandError> {
    super::rooms::room_of(world, citizen).ok_or_else(|| internal("citizen has no room"))
}

fn has_word(text: &str, word: &str) -> bool {
    let low = word.to_lowercase();
    if low.is_empty() {
        return false;
    }
    let t = text.to_lowercase();
    // (Watch 84, the teller: a eulogy for "the dust devil" that `deeds` listed
    // was refused, "who has died", where a kind of one word was taken.) A kind of
    // two words is looked for as the two together.
    let phrase = low.replace(['_', '-'], " ");
    if phrase.contains(' ') {
        let flat: String = t
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { ' ' })
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        return format!(" {flat} ").contains(&format!(" {phrase} "))
            || format!(" {flat} ").contains(&format!(" {phrase}s "));
    }
    // A whole word, or the word with an ending: "hollows", "Gnaw's".
    t.split(|c: char| !c.is_alphanumeric() && c != '_' && c != '-')
        .any(|w| w == low || (w.starts_with(&low) && w.len() <= low.len() + 2))
}

/// Words the house does not put beside a name, whoever wrote them: the commonest
/// slurs and obscenities, matched as whole words. A short list, and an operator's
/// `unmark` for what gets past it.
const UNSAID: &[&str] = &[
    "fuck",
    "fucking",
    "fucker",
    "shit",
    "shitty",
    "cunt",
    "bitch",
    "bastard",
    "whore",
    "slut",
    "nigger",
    "nigga",
    "faggot",
    "fag",
    "retard",
    "retarded",
    "kike",
    "spic",
    "chink",
    "tranny",
    "rape",
    "rapist",
    "pedo",
    "pedophile",
    "nazi",
    "dick",
    "cock",
    "pussy",
    "asshole",
    "arsehole",
    "twat",
    "wanker",
];

pub(crate) fn unsaid(line: &str) -> Option<&'static str> {
    let low = line.to_lowercase();
    low.split(|c: char| !c.is_alphanumeric())
        .flat_map(|w| w.split('-'))
        .find_map(|w| UNSAID.iter().copied().find(|u| *u == w))
}

/// The marks of text that is not plain words: what would read as markup, a link,
/// or a line of the world's own.
pub(crate) fn why_not_plain(line: &str) -> Option<&'static str> {
    if line.contains([
        '[', ']', '"', '\u{201c}', '\u{201d}', '`', '<', '>', '{', '}', '|', '\\',
    ]) || line.chars().any(char::is_control)
        || line.contains("://")
        || line.to_lowercase().contains("www.")
        || line.to_lowercase().contains("http")
    {
        return Some("carries no brackets, quotation marks, backticks or links: plain words");
    }
    None
}

/// A mark's words: short, one line, plain.
fn check_words(line: &str, max: usize, what: &str) -> Result<String, CommandError> {
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
    let n = line.chars().count();
    if !(3..=max).contains(&n) {
        return Err(CommandError::precondition(format!(
            "{what} is 3 to {max} characters."
        )));
    }
    if let Some(w) = unsaid(&line) {
        return Err(CommandError::precondition(format!(
            "{what} that stands beside another's name does not say '{w}'. Wit, not that."
        )));
    }
    if let Some(why) = why_not_plain(&line) {
        return Err(CommandError::precondition(format!("{what} {why}.")));
    }
    if let Some(word) = crate::gate::world_checker().collision(&line) {
        return Err(CommandError::precondition(format!(
            "'{word}' is one of the few words the gate keeps for its own grammar, and a line may not carry it: say it another way (a door, a lock, the fence; to fade, to rot), and nothing is spent."
        )));
    }
    Ok(line)
}

/// A deed the world remembers: `(who, what, where, at)`.
#[derive(Debug, Clone)]
pub struct Deed {
    pub by: String,
    /// What fell: a kind, or a name.
    pub what: String,
    pub name: Option<String>,
    pub room: String,
    pub at: i64,
    /// True where the name is the one that fell.
    pub fall: bool,
}

/// The deeds of the last day, the newest first: what names felled, and names that
/// fell.
pub fn deeds(world: &World) -> Vec<Deed> {
    let now = world.now().0;
    let mut out: Vec<Deed> = Vec::new();
    // (R367: the last day, as it says; it was the last eight thousand events,
    // three quarters of an hour of a busy evening, and a deed sung at dusk was not
    // there to be sung by the next hour.)
    let felled = super::lately::events(world, combat::FELLED);
    let died = super::lately::events(world, combat::DIED);
    let mut both: Vec<&std::sync::Arc<foxing_log::Event>> =
        felled.iter().chain(died.iter()).collect();
    both.sort_by_key(|e| std::cmp::Reverse(e.seq.0));
    for e in both {
        if now - e.at.0 > DAY_MS {
            break;
        }
        if e.kind == combat::FELLED {
            let (Some(by), Some(kind)) = (e.payload["by"].as_str(), e.payload["kind"].as_str())
            else {
                continue;
            };
            let room = e.payload["room"]
                .as_u64()
                .and_then(|r| plain_str(world, EntityId(r), ROOM, "name"))
                .unwrap_or("somewhere")
                .to_string();
            // The name it had when it fell: a named creature felled was listed
            // as its kind alone once it had come back, or not at all.
            let name = e.payload["name"].as_str().map(str::to_string).or_else(|| {
                e.payload["creature"]
                    .as_u64()
                    .and_then(|c| mind::name(world, EntityId(c)))
            });
            if out
                .iter()
                .any(|d| !d.fall && d.by == by && d.what == kind && d.room == room)
            {
                continue;
            }
            out.push(Deed {
                by: by.to_string(),
                what: kind.to_string(),
                name,
                room,
                at: e.at.0,
                fall: false,
            });
        } else if e.kind == combat::DIED {
            let Some(who) = e.payload["citizen"].as_str() else {
                continue;
            };
            out.push(Deed {
                by: who.to_string(),
                what: e.payload["killer_kind"]
                    .as_str()
                    .unwrap_or("the dark")
                    .to_string(),
                name: e.payload["killer_name"].as_str().map(str::to_string),
                room: e.payload["room_name"]
                    .as_str()
                    .unwrap_or("somewhere")
                    .to_string(),
                at: e.at.0,
                fall: true,
            });
        }
    }
    out
}

/// Named creatures lying shaken, anywhere: a eulogy rouses one.
fn shaken_named(world: &World) -> Vec<(EntityId, String)> {
    world
        .store
        .of_kind("creature")
        .filter(|e| mind::shaken(world, e.id))
        .filter_map(|e| mind::name(world, e.id).map(|n| (e.id, n)))
        .collect()
}

pub(super) struct Told {
    pub(super) creature: EntityId,
    pub(super) name: String,
    pub(super) text: String,
    pub(super) distinct: usize,
}

/// The checks every form shares: a named listener here, a dozen words in sentences,
/// and one of this form to this listener a day.
pub(super) fn listener(
    world: &World,
    actor: &str,
    form: &str,
    who: &str,
    text: &str,
) -> Result<Told, CommandError> {
    let f = find_citizen(world, actor)
        .ok_or_else(|| CommandError::precondition(format!("{actor} has not arrived.")))?;
    let here = room_of(world, f.citizen)?;
    let Some(creature) = mind::find_here(world, here, who) else {
        if let Some(n) = super::canonical_name(world, who) {
            return Err(CommandError::precondition(format!(
                "{n} is a name like you, and a {form} is told to a named creature (`wants` says which are where). To say something to {n}: `tell {n} \"...\"`."
            )));
        }
        return Err(CommandError::precondition(format!(
            "There is no {who} here. A {form} wants a named listener in the room: `wants` says who is where."
        )));
    };
    let Some(name) = mind::name(world, creature) else {
        return Err(CommandError::precondition(format!(
            "The {} has no name to listen with. A {form} wants a named listener (`wants` lists them).",
            mind::display(world, creature)
        )));
    };
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let distinct = text
        .split_whitespace()
        .map(|w| {
            w.trim_matches(|c: char| !c.is_alphanumeric())
                .to_lowercase()
        })
        .filter(|w| !w.is_empty())
        .collect::<BTreeSet<_>>()
        .len();
    if distinct < super::exchange::MIN_WORDS {
        return Err(CommandError::precondition(format!(
            "A {form} is at least {} different words; that was {distinct}.",
            super::exchange::MIN_WORDS
        )));
    }
    if text.chars().count() > 1200 {
        return Err(CommandError::precondition(
            "That is more than 1200 characters; the groundlings are shifting.",
        ));
    }
    if let Some(why) = super::grammar::why_unfollowable(&text) {
        return Err(CommandError::precondition(format!(
            "{name} cannot follow that: {why}. Say it again, in sentences; nothing is spent."
        )));
    }
    let key = format!("{form}:{}", creature.0);
    if let Some(at) = last_did(world, actor, &key) {
        return Err(CommandError::precondition(format!(
            "{name} has had a {form} of you today, and will hear another in {}. Another listener has not; the other forms are {}.",
            combat::human(DAY_MS - (world.now().0 - at)),
            FORMS
                .iter()
                .filter(|x| **x != form && **x != "flyting" && **x != "beseech")
                .map(|x| format!("`{x}`"))
                .collect::<Vec<_>>()
                .join(" and ")
        )));
    }
    Ok(Told {
        creature,
        name,
        text,
        distinct,
    })
}

/// A teller's errand the card can name where its listener stands (Watches 186
/// and 187, the auditor and a phone: "jest, ballad and eulogy errands, 15 XP,
/// were never offered", "errands unmet: no button"). A ballad or a eulogy whose
/// errand the name's level has opened, a named creature here that has had none
/// of this name today, and a deed of the name's own to make it of: the line that
/// opens the writing, and a reason that says what must be in it.
pub fn errand_here(world: &World, actor: &str) -> Option<(String, String)> {
    let f = find_citizen(world, actor)?;
    let here = room_of(world, f.citizen).ok()?;
    let deed = deeds(world)
        .into_iter()
        .find(|d| !d.fall && d.by == actor)?;
    let what = deed
        .name
        .clone()
        .unwrap_or_else(|| format!("the {}", deed.what));
    for (form, verb, rule) in [
        ("ballad", "sing", "names who did a deed and what fell"),
        ("eulogy", "speak", "names a thing felled today"),
    ] {
        let Some(prize) = super::ladder::tell_open(world, actor, form) else {
            continue;
        };
        let Some(name) = combat::creatures_in(world, here).into_iter().find_map(|c| {
            let n = mind::name(world, c.0)?;
            (!mind::shaken(world, c.0)
                && !combat::is_aggressive(world, c.0)
                && last_did(world, actor, &format!("{form}:{}", (c.0).0)).is_none())
            .then_some(n)
        }) else {
            continue;
        };
        let a = if form == "eulogy" {
            "a eulogy"
        } else {
            "a ballad"
        };
        return Some((
            format!("{form} {name} \""),
            format!(
                "A teller's errand is open to you: {verb} a named creature {a} ({prize:.0} XP, whole, once a day, over what {a} itself pays: half again a story). {name} is here and has had none of you today. It {rule}: yours will do, so have \u{201c}{actor}\u{201d} and \u{201c}{}\u{201d} in it ({actor} felled {what} in {}), in {} different words or more.",
                deed.name.as_deref().unwrap_or(&deed.what),
                deed.room,
                super::exchange::MIN_WORDS
            ),
        ));
    }
    None
}

/// Pay a form: the teller's memory, the listener's half, and the count.
#[allow(clippy::too_many_arguments)]
pub(super) fn pay(
    world: &mut World,
    actor: &str,
    form: &str,
    t: &Told,
    times: f64,
    source: &str,
) -> Result<(EntityId, f64, f64), CommandError> {
    let f = find_citizen(world, actor).ok_or_else(|| internal("no citizen"))?;
    let curves = super::Curves::from_env();
    let known = known_bonus(world, actor, t.creature);
    // A form's key may carry a slot ("retelling/1"); its name in words does not.
    let key_form = form;
    let form = form.split('/').next().unwrap_or(form);
    let paid = (super::jitter(
        world,
        t.distinct.min(super::exchange::MAX_WORDS_PAID) as f64 * super::exchange::XP_PER_WORD,
        0.8,
        1.2,
    ) * super::economy::rate(world, "pay")
        * known)
        .round();
    // D188 c: the form's multiple is of the sized telling; what the listener
    // keeps is of the telling's own worth, as it was.
    let face_times = (paid * times).round();
    let window = mind::window_of(world, t.creature)
        .ok_or_else(|| internal("a named creature has a window"))?;
    let kept = super::memory::earn_chunk(
        world,
        actor,
        window,
        &format!("a {form}: \"{}\"", super::exchange::gist(&t.text)),
        face_times / 2.0,
        0.6,
        &curves,
    )?;
    mind::disown(world, kept)?;
    let paid = super::memory::sized_told_times(world, actor, paid, false, times);
    super::memory::told_as(world, actor, form);
    if !form.starts_with("retelling") {
        super::repertoire::last_told(world, actor, &t.text);
    }
    let earned = super::memory::earn_chunk(world, actor, f.window, source, paid, 0.6, &curves)?;
    mind::met(world, t.creature, actor)?;
    did(world, actor, form);
    did(world, actor, &format!("{key_form}:{}", t.creature.0));
    mind::check_tier(world, t.creature)?;
    Ok((earned, paid, known))
}

fn known_said(known: f64, name: &str) -> String {
    if known > 1.0 {
        format!(" {name} knew you already, and a teller of your standing is paid {known:.1} times by those who do.")
    } else {
        String::new()
    }
}

fn note(world: &mut World, actor: &str, v: Value) {
    let _ = world.note(Actor::Citizen(actor.to_string()), PERFORMED, v);
}

/// Give a name a small memory for being sung of or mourned.
fn remembered(world: &mut World, to: &str, source: &str) -> bool {
    let Some(f) = find_citizen(world, to) else {
        return false;
    };
    let curves = super::Curves::with_half_life(foxing_time::Duration::seconds(3 * 3600));
    super::memory::earn_chunk(world, to, f.window, source, NAMED_XP, 0.5, &curves).is_ok()
}

fn ago(world: &World, at: i64) -> String {
    let ms = world.now().0 - at;
    if ms < 60_000 {
        "just now".to_string()
    } else {
        format!("{} ago", combat::human(ms))
    }
}

/// A mark: its words, who put it there, and how long it has left.
pub type Mark = (String, String, i64);

/// The mark a name wears, if any: an epithet and a jest, each `(text, by, left_ms)`.
pub fn marks_on(world: &World, name: &str) -> (Option<Mark>, Option<Mark>) {
    let now = world.now().0;
    let read = |key: &str| {
        citizen_field(world, name, key).and_then(|v| {
            let until = v["until"].as_i64()?;
            (until > now).then(|| {
                Some((
                    v["text"].as_str()?.to_string(),
                    v["by"].as_str()?.to_string(),
                    until - now,
                ))
            })?
        })
    };
    (read("epithet"), read("jest"))
}

fn creature_epithet(world: &World, c: EntityId) -> Option<(String, String, i64)> {
    let now = world.now().0;
    let v = creature_field(world, c, "epithet")?;
    let until = v["until"].as_i64()?;
    (until > now).then(|| {
        Some((
            v["text"].as_str()?.to_string(),
            v["by"].as_str()?.to_string(),
            until - now,
        ))
    })?
}

/// The name another has put on `name`, as the list of who is here says it.
pub fn epithet_said(world: &World, name: &str) -> Option<String> {
    marks_on(world, name)
        .0
        .map(|(text, by, _)| format!(", \u{201c}{text}\u{201d} ({by}'s name for them)"))
}

/// What `look` adds for a room: jests standing on names here, epithets on creatures
/// here, who follows whom, and a challenge waiting on the looker.
pub fn look_line(world: &World, room: EntityId, actor: &str) -> Option<String> {
    let mut out: Vec<String> = Vec::new();
    for n in names_here(world, room) {
        let (epithet, jest) = marks_on(world, &n);
        let whom = if n == actor {
            "you".to_string()
        } else {
            n.clone()
        };
        if let Some((text, by, left)) = jest {
            out.push(format!(
                "A jest of {by}'s stands on {whom} for {} more: \u{201c}{text}\u{201d}{}",
                combat::human(left),
                if n == actor {
                    format!(
                        " (`flyting {by} \"<a better line>\"` strikes it, if yours is the better)"
                    )
                } else {
                    String::new()
                }
            ));
        }
        if n == actor {
            if let Some((text, by, left)) = epithet {
                out.push(format!(
                    "You are \u{201c}{text}\u{201d} for {} more, by {by}'s say (`flyting {by} \"<a line>\"` strikes it, if yours is the better)",
                    combat::human(left)
                ));
            }
        }
    }
    for (c, _, _, _) in combat::creatures_in(world, room) {
        let who = mind::display(world, c);
        if let Some((text, by, left)) = creature_epithet(world, c) {
            out.push(format!(
                "{who} is \u{201c}{text}\u{201d} for {} more ({by}'s name for it)",
                combat::human(left)
            ));
        }
        if let Some((whom, left)) = follows(world, c) {
            out.push(format!(
                "{who} follows {} for {} more",
                if whom == actor {
                    "you".to_string()
                } else {
                    whom
                },
                combat::human(left)
            ));
        }
    }
    if let Some((by, line, _, left)) = challenge_on(world, actor) {
        out.push(format!(
            "{by} has flyted you: \u{201c}{line}\u{201d}. `flyting {by} \"<your answer>\"` within {} answers it",
            combat::human(left)
        ));
    }
    // R264 (the twenty-first Watch: "a lapsed challenge says nothing to either
    // side"): a flyting left unanswered is said to have lapsed, to the one it was
    // made of, in the looks of the two minutes after (five, until Watch 81
    // found the line in every room for minutes to be noise).
    else if let Some(v) = citizen_field(world, actor, "flyte") {
        if let (Some(by), Some(at)) = (v["by"].as_str(), v["at"].as_i64()) {
            let since = world.now().0 - at - CHALLENGE_MS;
            if (0..2 * 60_000).contains(&since) {
                out.push(format!(
                    "{by}'s flyting of you lapsed unanswered {} ago: nothing was won or lost by it",
                    combat::human(since)
                ));
            }
        }
    }
    // (Watch 81, the flyter: "tell the maker of a flyting what became of it…
    // today the maker hears nothing".) And to the one who made it, of each name
    // that let one lapse, in the looks of the same two minutes.
    for c in world.store.of_kind("citizen") {
        let Some(them) = c.owner.as_deref().filter(|o| *o != actor) else {
            continue;
        };
        let Some(v) = citizen_field(world, them, "flyte") else {
            continue;
        };
        if v["by"].as_str() != Some(actor) {
            continue;
        }
        if let Some(at) = v["at"].as_i64() {
            let since = world.now().0 - at - CHALLENGE_MS;
            if (0..2 * 60_000).contains(&since) {
                out.push(format!(
                    "Your flyting of {them} lapsed unanswered {} ago: nothing was won or lost by it",
                    combat::human(since)
                ));
            }
        }
    }
    if out.is_empty() {
        None
    } else {
        Some(format!("{}.", out.join(". ")))
    }
}

fn follows(world: &World, c: EntityId) -> Option<(String, i64)> {
    let v = creature_field(world, c, "follows")?;
    let left = v["until"].as_i64()? - world.now().0;
    (left > 0).then(|| Some((v["who"].as_str()?.to_string(), left)))?
}

/// A challenge standing against a name: `(by, line, score, left_ms)`.
pub(crate) fn challenge_on(world: &World, name: &str) -> Option<(String, String, i64, i64)> {
    let v = citizen_field(world, name, "flyte")?;
    let left = v["at"].as_i64()? + CHALLENGE_MS - world.now().0;
    (left > 0).then(|| {
        Some((
            v["by"].as_str()?.to_string(),
            v["line"].as_str()?.to_string(),
            v["score"].as_i64()?,
            left,
        ))
    })?
}

/// A creature that follows a name goes where the name goes.
pub fn on_arrival(
    world: &mut World,
    actor: &str,
    from: EntityId,
    to: EntityId,
) -> Result<Option<String>, String> {
    let mut came: Vec<String> = Vec::new();
    for (c, _, _, _) in combat::creatures_in(world, from) {
        if !follows(world, c).is_some_and(|(who, _)| who == actor) {
            continue;
        }
        // Not into what hunts, and not through a door that says a level.
        if combat::hunter_in(world, to).is_some() || super::rooms::gate_of(world, to).is_some() {
            let who = mind::display(world, c);
            let _ = set_creature(world, c, "follows", Value::Null);
            combat::narrate(
                world,
                actor,
                format!(
                    "{who} stops at the door, looks where you are going, and thinks better of it."
                ),
            );
            continue;
        }
        world
            .record(
                Actor::Driver,
                foxing_store::StoreEvent::EntityMoved {
                    id: c,
                    parent: Some(to),
                },
            )
            .map_err(|e| e.to_string())?;
        came.push(mind::display(world, c));
    }
    Ok(match came.as_slice() {
        [] => None,
        names => Some(format!(
            "{} come{} after you, as agreed.",
            names.join(" and "),
            if names.len() == 1 { "s" } else { "" }
        )),
    })
}

/// How good a line is: its own words, the name in it, a little music, the teller's
/// standing, and the dice.
fn score(world: &mut World, actor: &str, line: &str, target: &str) -> i64 {
    scored(world, actor, line, target).0
}

/// A line's score and how it came to it (Watch 103: "lost 25 to 23 with no way to
/// see why").
fn scored(world: &mut World, actor: &str, line: &str, target: &str) -> (i64, String) {
    let words: Vec<String> = line
        .split_whitespace()
        .map(|w| {
            w.trim_matches(|c: char| !c.is_alphanumeric())
                .to_lowercase()
        })
        .filter(|w| !w.is_empty())
        .collect();
    let distinct = words.iter().collect::<BTreeSet<_>>().len().min(15) as i64;
    let named = if has_word(line, target) { 3 } else { 0 };
    // Alliteration: neighbors that start alike, as the flyters did it.
    let music = words
        .windows(2)
        .filter(|p| p[0].chars().next() == p[1].chars().next() && p[0] != p[1])
        .count()
        .min(5) as i64;
    let standing = 2 * rung(world, actor) as i64;
    let dice = world.roll(6) as i64;
    (
        distinct + named + music + standing + dice,
        format!(
            "{distinct} for its different words (15 at most), {named} for their name in it (3 if it is), {music} for words that start alike set side by side (5 at most), {standing} for your standing, {dice} on the dice (0 to 5)"
        ),
    )
}

const RETORTS: &[&str] = &[
    "Thou art a page with the print worn off, and no great loss to the book.",
    "I have heard better from a door, and the door meant it kindly.",
    "Thy wit is a candle in a high wind: much business, little light.",
    "Go to: thou hast a tongue like a wet glove, and the hand is not in it.",
    "An thou wert twice as sharp, thou wouldst still be a spoon.",
    "Thou speakest as the fog walks: at length, and to no address.",
];

const APPLAUSE: &[&str] = &[
    "Well sung, and nearly true, which is the better part of it.",
    "Once is a telling and twice is a habit. Come again tomorrow with another.",
    "I'll have that by heart ere the candle's out, and half of it wrong by morning.",
    "A fair house would have laughed sooner. I am a fair house; I was saving it.",
    "That was worth staying for, and I had somewhere to be, or would have had.",
];

pub(super) fn clap(world: &mut World) -> &'static str {
    APPLAUSE[world.roll(APPLAUSE.len() as u32) as usize]
}

fn cap(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// Strike what `by` put on `on`, if anything: the recourse.
fn strike_marks(world: &mut World, on: &str, by: &str) -> Vec<&'static str> {
    let (epithet, jest) = marks_on(world, on);
    let mut struck = Vec::new();
    if epithet.is_some_and(|(_, b, _)| b == by) {
        let _ = set_citizen(world, on, "epithet", Value::Null);
        // The dubber's one slot is free again (it stayed taken for the hour).
        undo(world, by, "dub");
        struck.push("the name they gave you");
    }
    if jest.is_some_and(|(_, b, _)| b == by) {
        let _ = set_citizen(world, on, "jest", Value::Null);
        struck.push("their jest");
    }
    struck
}

/// An operator strikes whatever stands on a name or a named creature.
pub fn unmark(world: &mut World, who: &str) -> Result<Vec<String>, String> {
    let mut struck = Vec::new();
    if let Some(n) = super::canonical_name(world, who) {
        for key in ["jest", "epithet", "flyte"] {
            if let Some(v) = citizen_field(world, &n, key) {
                set_citizen(world, &n, key, Value::Null).map_err(|e| format!("{e:?}"))?;
                struck.push(format!(
                    "{key} by {} (\u{201c}{}\u{201d})",
                    v["by"].as_str().unwrap_or("?"),
                    v["text"].as_str().or(v["line"].as_str()).unwrap_or("")
                ));
            }
        }
        let _ = world.note(
            Actor::Driver,
            MARKED,
            json!({"by": "the house", "on": n, "what": "struck", "text": struck.join("; ")}),
        );
        return Ok(struck);
    }
    let Some((c, _)) = mind::find_named(world, who) else {
        return Err(format!("Nobody and nothing named is called {who}."));
    };
    if let Some(v) = creature_field(world, c, "epithet") {
        set_creature(world, c, "epithet", Value::Null).map_err(|e| format!("{e:?}"))?;
        struck.push(format!(
            "epithet by {} (\u{201c}{}\u{201d})",
            v["by"].as_str().unwrap_or("?"),
            v["text"].as_str().unwrap_or("")
        ));
    }
    Ok(struck)
}

pub fn register(world: &mut World) {
    world.register(
        CommandSpec::new(
            "disremembered.deeds",
            "What has been done in the last day that a teller might make something of: what names felled and where, the names that fell, and the named creatures lying shaken. A `ballad` sings a deed and names its doer; a `eulogy` mourns a fall. A read.",
        ),
        Box::new(|w: &mut World, ctx, _args: &Args| {
            let all = deeds(w);
            let felled: Vec<String> = all
                .iter()
                .filter(|d| !d.fall)
                .take(8)
                .map(|d| {
                    format!(
                        "{} felled {} in {} ({})",
                        d.by,
                        d.name.clone().unwrap_or_else(|| if d.what.starts_with("the ") { d.what.clone() } else { mind::an(&d.what) }),
                        d.room,
                        ago(w, d.at)
                    )
                })
                .collect();
            let fell: Vec<String> = all
                .iter()
                .filter(|d| d.fall)
                .take(5)
                .map(|d| {
                    format!(
                        "{} fell to {} in {} ({})",
                        d.by,
                        d.name.clone().unwrap_or_else(|| if d.what.starts_with("the ") { d.what.clone() } else { mind::an(&d.what) }),
                        d.room,
                        ago(w, d.at)
                    )
                })
                .collect();
            let shaken: Vec<String> = shaken_named(w).into_iter().map(|(_, n)| n).take(6).collect();
            let mut parts = Vec::new();
            parts.push(if felled.is_empty() {
                "Nothing has been felled that the world still has by heart".to_string()
            } else {
                format!("Deeds, the newest first: {}", felled.join("; "))
            });
            if !fell.is_empty() {
                // R381 (Watch 66 left: "the fourth fall" over a grave against two in
                // `deeds`): these are the world's newest five, anyone's, and a fall's
                // own card counts one name's in twelve hours. Said, so the two are
                // not read as one count.
                parts.push(format!("Falls (anyone's, the newest five of the day): {}", fell.join("; ")));
            }
            // C4: what two names did together.
            let pairs = super::pairs::deeds(w, 5);
            if !pairs.is_empty() {
                parts.push(format!("Done by two: {}", pairs.join("; ")));
            }
            if let Some(d) = super::death::debt_said(w, &ctx.actor) {
                let d = d.strip_prefix("the ").map(|r| format!("The {r}")).unwrap_or(d);
                parts.push(format!("Owed to you. {d}"));
            }
            if !shaken.is_empty() {
                parts.push(format!("Lying shaken: {}", shaken.join(", ")));
            }
            parts.push("A `ballad <creature> \"...\"` names a doer and what fell; a `eulogy <creature> \"...\"` names who or what is mourned".to_string());
            Ok(Outcome::new(
                format!("{}.", parts.join(". ")),
                json!({"felled": felled, "fell": fell, "shaken": shaken}),
            ))
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.repute",
            "Your standing as a teller: what it is counted from (the named creatures that know you, and what you have told, carried and won in the last day), your title if you have one, what the next opens, and any mark another name has put on you. A read.",
        )
        .allowed(&[ActorKind::Citizen]),
        Box::new(|w: &mut World, ctx, _args: &Args| {
            super::me(w, ctx)?;
            let (points, said) = standing(w, &ctx.actor);
            let r = rung(w, &ctx.actor);
            let now_title = match r {
                0 => "no title yet".to_string(),
                r => format!("{}, the {} rung of four", TITLES[r - 1].1, ["first", "second", "third", "fourth"][r - 1]),
            };
            let next = match TITLES.get(r) {
                Some((need, t, _)) => format!(
                    " {t} at {need}: {}.",
                    match r {
                        0 => "`coax` (talk a creature into following, going, or staying its hand)",
                        1 => "`dub` (an epithet on a name or a creature for an hour), and a tattoo lifted by `beseech`",
                        2 => "a denied case put back before the bench by `beseech`, and a hint of a hidden word by `coax`",
                        _ => "an epithet that lasts three hours",
                    }
                ),
                None => String::new(),
            };
            let (epithet, jest) = marks_on(w, &ctx.actor);
            let mut marks = String::new();
            if let Some((text, by, left)) = epithet {
                marks.push_str(&format!(" You are \u{201c}{text}\u{201d} by {by}'s say, {} more.", combat::human(left)));
            }
            if let Some((text, by, left)) = jest {
                marks.push_str(&format!(" A jest of {by}'s stands on you, {} more: \u{201c}{text}\u{201d}.", combat::human(left)));
            }
            if !marks.is_empty() {
                marks.push_str(" A flyting won against whoever put it there strikes it.");
            }
            Ok(Outcome::new(
                format!(
                    "A teller's standing: {points}, {now_title}. {}{next} It is counted from the last day, so it fades unless kept up. The forms: `ballad`, `jest`, `eulogy`, `flyting`, `beseech` (`help <form>`); `deeds` says what there is to sing.{marks}",
                    if said.is_empty() {
                        "Nothing counts toward it yet: a wanted story told, a word carried, and two of the five forms would be three, and a Prattler.".to_string()
                    } else {
                        format!("Counted from: {}.", said.join("; "))
                    }
                ),
                json!({"points": points, "rung": r, "title": title(w, &ctx.actor)}),
            ))
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.ballad",
            "Sing a named creature here a ballad: [[story.least_words|words]] words or more of a deed done in the last day, naming who did it and what fell (`deeds` lists them; your own count). Pays half again what a story does, apart from the story's hour, once a day to each listener; the one sung of, if it is not you, keeps a small memory of being sung.",
        )
        .param("creature", ParamType::Entity, true, "a named creature here, the listener")
        .param("text", ParamType::Text, true, "the ballad, quoted")
        .allowed(&[ActorKind::Citizen]),
        Box::new(|w: &mut World, ctx, args: &Args| {
            super::me(w, ctx)?;
            let t = listener(w, &ctx.actor, "ballad", args.str("creature").unwrap_or("").trim(), args.str("text").unwrap_or(""))?;
            // (Watches 160 and 161, three seats: a ballad of "the footpad in the
            // Hollow Way" recorded as "the hollow felled in the Undertow": a room's
            // name read as the thing felled.) What fell is looked for in the words
            // with the deeds' rooms' names taken out of them.
            let all_deeds = deeds(w);
            let mut placeless = t.text.to_lowercase();
            for d in &all_deeds {
                let room = d.room.to_lowercase();
                placeless = placeless.replace(room.trim_start_matches("the "), " ");
            }
            let Some(deed) = all_deeds.into_iter().filter(|d| !d.fall).find(|d| {
                has_word(&t.text, &d.by)
                    && (has_word(&placeless, &d.what) || d.name.as_deref().is_some_and(|n| has_word(&t.text, n)))
            }) else {
                return Err(CommandError::precondition(format!(
                    "{} waits for the deed, and none comes. A ballad names who did it and what fell, and the world must still have it by heart: `deeds` lists what has been done today. Nothing is spent.",
                    t.name
                )));
            };
            let (earned, paid, known) = pay(w, &ctx.actor, "ballad", &t, 1.5, &format!("a ballad of {} sung to {}", deed.by, t.name))?;
            let mut sung = String::new();
            if deed.by != ctx.actor && last_did(w, &ctx.actor, &format!("sung:{}", deed.by)).is_none() && remembered(w, &deed.by, &format!("being sung of by {} in a ballad", ctx.actor)) {
                    did(w, &ctx.actor, &format!("sung:{}", deed.by));
                    combat::narrate(w, &deed.by, format!("{} sang {} a ballad of you and the {} you felled in {}. You keep a little for it: {NAMED_XP:.0} XP.", ctx.actor, t.name, deed.what, deed.room));
                    sung = format!(" {} keeps a little for being sung of.", deed.by);
            }
            let line = clap(w);
            super::talk::speak(w, t.creature, &ctx.actor, line)?;
            note(w, &ctx.actor, json!({"by": ctx.actor, "what": "ballad", "to": t.name, "of": deed.by, "felled": deed.what, "paid": paid}));
            Ok(Outcome::new(
                format!(
                    "You sing {} the ballad of {} and the {} felled in {}. You remember the singing: chunk-{} worth {paid:.1} XP, half again what a plain story of as many words pays.{}{sung} (One ballad a day to each listener; its hour for stories is untouched.)",
                    t.name, deed.by, deed.what, deed.room, earned.0, known_said(known, &t.name)
                ),
                json!({"form": "ballad", "creature": t.creature.0, "name": t.name, "of": deed.by, "earned": earned.0, "xp": paid}),
            ))
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.jest",
            "Make a jest at a name's expense before a named creature here: [[story.least_words|words]] words or more with the name in it, and the name after the text. Pays a quarter more than a story, once a day to each listener. Made of another name that is past its first hour, the jest stands on them for an hour, wherever they are: its first words show in `look`, signed with yours, and a newer jest of yours replaces it. Such a jest is 240 characters at most, plain words (no brackets, quotation marks or links). The name it is about can remove it early by winning a `flyting` against you. Made of a creature, or of yourself, it only pays.",
        )
        .param("creature", ParamType::Entity, true, "a named creature here, the listener")
        .param("text", ParamType::Text, true, "the jest, quoted, with the butt's name in it")
        .param("who", ParamType::Entity, true, "the butt of it: a name, or a named creature")
        .allowed(&[ActorKind::Citizen]),
        Box::new(|w: &mut World, ctx, args: &Args| {
            super::me(w, ctx)?;
            let t = listener(w, &ctx.actor, "jest", args.str("creature").unwrap_or("").trim(), args.str("text").unwrap_or(""))?;
            let who = args.str("who").unwrap_or("").trim().to_string();
            let citizen = super::canonical_name(w, &who);
            let butt = match (&citizen, mind::find_named(w, &who)) {
                (Some(n), _) => n.clone(),
                (None, Some((c, _))) => mind::name(w, c).unwrap_or(who.clone()),
                (None, None) => {
                    return Err(CommandError::precondition(format!(
                        "A jest is at somebody's expense, and nobody is called {who}: a name, or a named creature."
                    )))
                }
            };
            if !has_word(&t.text, &butt) {
                return Err(CommandError::precondition(format!(
                    "{} waits to hear who the jest is on. Say {butt} in it. Nothing is spent.",
                    t.name
                )));
            }
            // The Watch of 11-22: a jest's words stand beside another name where
            // every reader of the room sees them, and went unchecked ("[ALERT]", a
            // link, and worse were shown). The same rule as an epithet's, and a length.
            let on_a_name = citizen.as_ref().is_some_and(|n| *n != ctx.actor);
            if on_a_name {
                if t.text.chars().count() > JEST_MAX {
                    return Err(CommandError::precondition(format!(
                        "A jest on a name is {JEST_MAX} characters at most; that was {}. Brevity, and so on.",
                        t.text.chars().count()
                    )));
                }
                if let Some(why) = why_not_plain(&t.text) {
                    return Err(CommandError::precondition(format!("A jest on a name {why}. Nothing is spent.")));
                }
                if let Some(w) = unsaid(&t.text) {
                    return Err(CommandError::precondition(format!(
                        "A jest that stands beside another's name does not say '{w}'. Wit, not that. Nothing is spent."
                    )));
                }
                // And none at all on a name the world still leaves alone: it paid
                // for a jest that did nothing.
                if let Some(n) = citizen.as_ref().filter(|n| super::moderation::ignores(w, n, &ctx.actor)) {
                    return Err(CommandError::precondition(super::moderation::refusal(n)));
                }
                if let Some(f) = citizen.as_ref().and_then(|n| find_citizen(w, n)).filter(|f| combat::sheltered(w, f.citizen)) {
                    return Err(CommandError::precondition(format!(
                        "{butt} is in their first hour, which ends in {} or when they reach level 100, and the world lets no jest stand on a name so new. Nothing is spent.",
                        combat::first_hour_left(w, f.citizen)
                    )));
                }
            }
            let (earned, paid, known) = pay(w, &ctx.actor, "jest", &t, 1.25, &format!("a jest on {butt} made to {}", t.name))?;
            let gist = super::exchange::gist(&t.text);
            let mut stands = String::new();
            if let Some(n) = citizen.filter(|n| *n != ctx.actor) {
                let spared = find_citizen(w, &n).is_some_and(|f| combat::sheltered(w, f.citizen));
                if spared {
                    stands = format!(" {n} is in their first hour, and the world lets no jest stand on a name so new.");
                } else {
                    // (R264, the twenty-first Watch: "a newer jest replaces an older
                    // with no word".) A name wears one jest; whose this one puts out
                    // is said to the maker and to the wearer.
                    let before = citizen_field(w, &n, "jest")
                        .filter(|v| v["until"].as_i64().is_some_and(|u| u > w.now().0))
                        .and_then(|v| v["by"].as_str().map(str::to_string));
                    let (out, worn) = match before.as_deref() {
                        Some(by) if by == ctx.actor => (
                            " It takes the place of the one you had on them.".to_string(),
                            " It takes the place of their last.".to_string(),
                        ),
                        Some(by) => (
                            format!(" It takes the place of {by}'s, which is gone: a name wears one jest."),
                            format!(" It takes the place of {by}'s, which is gone."),
                        ),
                        None => (String::new(), String::new()),
                    };
                    set_citizen(w, &n, "jest", json!({"text": gist, "by": ctx.actor, "until": w.now().0 + JEST_MS}))?;
                    let _ = w.note(Actor::Citizen(ctx.actor.clone()), MARKED, json!({"by": ctx.actor, "on": n, "what": "jest", "text": gist}));
                    combat::narrate(w, &n, format!("{} has made a jest of you before {}: \u{201c}{gist}\u{201d} It stands on you an hour, where `look` shows it.{worn} `flyting {} \"<a better line>\"` strikes it, if yours is the better.", ctx.actor, t.name, ctx.actor));
                    stands = format!(" It stands on {n} for an hour, signed with your name; a flyting won against you strikes it.{out}");
                }
            }
            let line = clap(w);
            super::talk::speak(w, t.creature, &ctx.actor, line)?;
            note(w, &ctx.actor, json!({"by": ctx.actor, "what": "jest", "to": t.name, "on": butt, "paid": paid}));
            Ok(Outcome::new(
                format!(
                    "You make {} a jest at {butt}'s expense. You remember the making: chunk-{} worth {paid:.1} XP, a quarter over a story's pay.{}{stands}",
                    t.name, earned.0, known_said(known, &t.name)
                ),
                json!({"form": "jest", "creature": t.creature.0, "name": t.name, "on": butt, "earned": earned.0, "xp": paid}),
            ))
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.eulogy",
            "Speak a eulogy before a named creature here: [[story.least_words|words]] words or more for a name that fell in the last day, a thing a name felled, or a named creature lying shaken (`deeds` lists all three), with who or what is mourned said in it. Pays half again a story, once a day to each listener. A name mourned keeps a small memory of it; a shaken creature mourned is roused in half the time.",
        )
        .param("creature", ParamType::Entity, true, "a named creature here, the listener")
        .param("text", ParamType::Text, true, "the eulogy, quoted")
        .allowed(&[ActorKind::Citizen]),
        Box::new(|w: &mut World, ctx, args: &Args| {
            super::me(w, ctx)?;
            let t = listener(w, &ctx.actor, "eulogy", args.str("creature").unwrap_or("").trim(), args.str("text").unwrap_or(""))?;
            let all = deeds(w);
            // Not its own: it paid, mourned "the wisp", and roused nothing.
            if mind::shaken(w, t.creature) && has_word(&t.text, &t.name) {
                return Err(CommandError::precondition(format!(
                    "{} is the one lying shaken, and nobody hears their own eulogy. Speak it to another named creature (`wants` says who is where) and it rouses {} in half the time. Nothing is spent.",
                    t.name, t.name
                )));
            }
            let shaken = shaken_named(w).into_iter().find(|(c, n)| *c != t.creature && has_word(&t.text, n));
            // (Watch 175: "We mourn the longsight ... that Pnstonechatz felled", and
            // the world had it a eulogy for Pnstonechatz, who had fallen that day:
            // a speaker's own name in the telling is the doer's, where a thing
            // felled is named beside it.)
            let fallen = all
                .iter()
                .find(|d| d.fall && has_word(&t.text, &d.by) && d.by != ctx.actor)
                .cloned();
            let own_fall = all
                .iter()
                .find(|d| d.fall && has_word(&t.text, &d.by) && d.by == ctx.actor)
                .cloned();
            let felled = all
                .iter()
                .find(|d| !d.fall && (has_word(&t.text, &d.what) || d.name.as_deref().is_some_and(|n| has_word(&t.text, n))))
                .cloned();
            let (mourned, after) = if let Some((c, n)) = shaken {
                // Roused in half the time that was left.
                if let Some(left) = mind::shaken_for(w, c) {
                    let mut changes = BTreeMap::new();
                    changes.insert("shaken_until".to_string(), Field::Plain(json!(w.now().0 + left / 2)));
                    mind::set_mind_pub(w, Actor::Driver, c, changes)?;
                }
                (n.clone(), format!(" Wherever {n} lies, it stirs: it will be itself again in half the time."))
            } else if let Some(d) = fallen {
                let mut after = String::new();
                if d.by != ctx.actor && last_did(w, &ctx.actor, &format!("mourned:{}", d.by)).is_none() && remembered(w, &d.by, &format!("being mourned by {} before {}", ctx.actor, t.name)) {
                    did(w, &ctx.actor, &format!("mourned:{}", d.by));
                    combat::narrate(w, &d.by, format!("{} spoke a eulogy for you before {}, for the fall in {}. You are up again to hear of it, and it was well meant: you keep {NAMED_XP:.0} XP of it.", ctx.actor, t.name, d.room));
                    after = format!(" {} keeps a little for being mourned, which few get to hear.", d.by);
                }
                (d.by, after)
            } else if let Some(d) = felled {
                (d.name.unwrap_or_else(|| format!("the {}", d.what)), String::new())
            } else if let Some(d) = own_fall {
                (d.by, String::new())
            } else {
                return Err(CommandError::precondition(format!(
                    "{} asks, gently, who has died. A eulogy names a name that fell today, a thing felled, or a named creature lying shaken: `deeds` lists them. Nothing is spent.",
                    t.name
                )));
            };
            let (earned, paid, known) = pay(w, &ctx.actor, "eulogy", &t, 1.5, &format!("a eulogy for {mourned} spoken to {}", t.name))?;
            super::talk::speak(w, t.creature, &ctx.actor, "Well. They are remembered a while longer for that, and a while is all there is.")?;
            note(w, &ctx.actor, json!({"by": ctx.actor, "what": "eulogy", "to": t.name, "for": mourned, "paid": paid}));
            Ok(Outcome::new(
                format!(
                    "You speak a eulogy for {mourned} before {}. You remember the speaking: chunk-{} worth {paid:.1} XP, half again what a plain story of as many words pays.{}{after}",
                    t.name, earned.0, known_said(known, &t.name)
                ),
                json!({"form": "eulogy", "creature": t.creature.0, "name": t.name, "for": mourned, "earned": earned.0, "xp": paid}),
            ))
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.flyting",
            "A match of insults, as the old makers held them: one line, 3 to [[flyting.most_characters]] characters, plain words. Against a named creature here: it answers, the better line wins, and a win is a memory worth 6 to 18 by how far you won (each creature once an hour) before your level sizes it, as it sizes every memory. Against another name, here or anywhere so long as it is awake (`company`): your line stands as a challenge for [[flyting.answer_minutes|words]] minutes, they answer with a flyting back at you from wherever they stand, and the better line wins and a memory worth 12, the other one worth 4 for having answered (two paid wins over the same name in a day; one challenge to the same face in half an hour; a name in its first hour and under level [[leave.ends_at_level]] is let alone, and the refusal says when that ends). A line is weighed by its different words, the other's name said in it, words that start alike set side by side, the teller's standing, and a little luck. Whoever has put a jest or an epithet on you can be flyted from anywhere, there or not: win, and what they put on you is struck.",
        )
        .param("who", ParamType::Entity, true, "a named creature here, or another name")
        .param("line", ParamType::Text, true, "the insult, quoted")
        .allowed(&[ActorKind::Citizen]),
        Box::new(|w: &mut World, ctx, args: &Args| {
            let f = super::me(w, ctx)?;
            let here = room_of(w, f.citizen)?;
            let who = args.str("who").unwrap_or("").trim().to_string();
            let line = check_words(args.str("line").unwrap_or(""), LINE_MAX, "A flyting's line")?;
            let curves = super::Curves::from_env();
            // Another name.
            if let Some(them) = super::canonical_name(w, &who) {
                if them == ctx.actor {
                    return Err(CommandError::precondition("To flyte oneself is called a diary. Name another."));
                }
                let (mine, mine_how) = scored(w, &ctx.actor, &line, &them);
                let (epithet, jest) = marks_on(w, &ctx.actor);
                let marked_by_them = epithet.as_ref().is_some_and(|(_, b, _)| *b == them) || jest.as_ref().is_some_and(|(_, b, _)| *b == them);
                let answer = challenge_on(w, &ctx.actor).filter(|(by, _, _, _)| *by == them);
                let present = names_here(w, here).contains(&them);
                // The answer to their challenge, or the recourse against a mark of
                // theirs (their mark's own words stand for their line).
                let theirs = match (&answer, marked_by_them) {
                    (Some((_, their_line, s, _)), _) => Some((their_line.clone(), *s)),
                    (None, true) => {
                        let text = jest.filter(|(_, b, _)| *b == them).or(epithet.filter(|(_, b, _)| *b == them)).map(|(t, _, _)| t).unwrap_or_default();
                        let s = score(w, &them, &text, &ctx.actor);
                        Some((text, s))
                    }
                    (None, false) => None,
                };
                if let Some((their_line, their_score)) = theirs {
                    set_citizen(w, &ctx.actor, "flyte", Value::Null)?;
                    let won = mine > their_score;
                    let (winner, loser) = if won { (ctx.actor.clone(), them.clone()) } else { (them.clone(), ctx.actor.clone()) };
                    // Two paid wins over the same name in a day: two names trading
                    // marks and strikes paid each other twelve a time without end
                    // (the Watch of 11-22). The field and the strike are never capped.
                    let tally = format!("won:{loser}");
                    let paid_win = count_did(w, &winner, &tally) < PAID_WINS_A_NAME;
                    let flyting_xp = super::memory::sized_told(w, &winner, FLYTING_XP, true);
                    // (Watches 159 to 162, four seats: "win a flyting, 6 XP (OPEN to
                    // you)" unpaid on a win over another name: only a win over a
                    // creature was counted.) A win is a win for the teller's errand.
                    if paid_win {
                        super::memory::told_as(w, &winner, "flyting");
                    } else {
                        super::ladder::on_told(w, &winner, "flyting");
                    }
                    let chunk = if paid_win {
                        did(w, &winner, &tally);
                        find_citizen(w, &winner)
                            .map(|wf| super::memory::earn_chunk(w, &winner, wf.window, &format!("a flyting won against {loser}"), flyting_xp, 0.7, &curves))
                            .transpose()?
                    } else {
                        None
                    };
                    // D145 c: an answered challenge pays the one who lost it too, a
                    // little, under the same count: answering is never for nothing.
                    let show_xp = super::memory::sized_told(w, &loser, SHOW_XP, true);
                    let show = if paid_win && answer.is_some() {
                        find_citizen(w, &loser)
                            .map(|lf| super::memory::earn_chunk(w, &loser, lf.window, &format!("a flyting with {winner}, lost and worth the hearing"), show_xp, 0.5, &curves))
                            .transpose()?
                    } else {
                        None
                    };
                    did(w, &winner, "won");
                    did(w, &ctx.actor, "flyting");
                    let struck = if won { strike_marks(w, &ctx.actor, &them) } else { Vec::new() };
                    if !struck.is_empty() {
                        let _ = w.note(Actor::Citizen(ctx.actor.clone()), MARKED, json!({"by": ctx.actor, "on": ctx.actor, "what": "struck", "text": struck.join(" and ")}));
                    }
                    let said = format!(
                        "{} to {}: \u{201c}{line}\u{201d} Against: \u{201c}{their_line}\u{201d} The field is {winner}'s.",
                        ctx.actor, them
                    );
                    combat::narrate_others(w, f.citizen, &said, &ctx.actor);
                    combat::narrate(w, &them, format!(
                        "{} has answered you: \u{201c}{line}\u{201d} {}",
                        ctx.actor,
                        if won { format!("It was the better line; the field is theirs{}{}.", if struck.is_empty() { "" } else { ", and what you put on them is struck" }, if show.is_some() { format!(", and you have a memory worth {show_xp:.0} of the match") } else { String::new() }) } else if paid_win { format!("Yours was the better; the field is yours, and a memory worth {flyting_xp:.0} with it.") } else { "Yours was the better; the field is yours (no memory this time: two wins over the same name are paid in a day).".to_string() }
                    ));
                    note(w, &ctx.actor, json!({"by": ctx.actor, "what": "flyting", "against": them, "won": won, "mine": mine, "theirs": their_score}));
                    return Ok(Outcome::new(
                        if won {
                            format!(
                                "\u{201c}{line}\u{201d} against \u{201c}{their_line}\u{201d}: yours is the better ({mine} to {their_score}), and the field is yours.{}{} Yours came to {mine}: {mine_how}.",
                                match chunk {
                                    Some(c) => format!(" You remember it: chunk-{} worth {flyting_xp:.0} XP.", c.0),
                                    None => format!(" No memory this time: the house pays for {PAID_WINS_A_NAME} wins over the same name in a day."),
                                },
                                if struck.is_empty() { String::new() } else { format!(" Struck: {}.", struck.join(" and ")) }
                            )
                        } else {
                            format!(
                                "\u{201c}{line}\u{201d} against \u{201c}{their_line}\u{201d}: {} ({their_score} to {mine}), and the field is {them}'s.{}{} Yours came to {mine}: {mine_how}.",
                                if their_score == mine { "it is a tie, and a tie goes to the line that stood first, theirs" } else { "theirs is the better" },
                                if marked_by_them { " What they put on you stands until its hour is out; another line may be tried." } else { "" },
                                match show { Some(c) => format!(" You answered, and remember the match: chunk-{} worth {show_xp:.0} XP.", c.0), None => String::new() }
                            )
                        },
                        json!({"against": them, "won": won, "mine": mine, "theirs": their_score}),
                    ));
                }
                // D145 c: a challenge reaches any name awake, there or not (four seats
                // in a world of eighty rooms seldom stood in one).
                if !present && !super::company::is_awake(w, &ctx.actor, &them) {
                    return Err(CommandError::precondition(format!(
                        "{them} is not here and has not acted in the last ten minutes, and has put nothing on you to answer from afar. A challenge is made to a name that is awake (`company` says who is)."
                    )));
                }
                if super::moderation::ignores(w, &them, &ctx.actor) {
                    return Err(CommandError::precondition(super::moderation::refusal(&them)));
                }
                if let Some(tf) = find_citizen(w, &them).filter(|tf| combat::sheltered(w, tf.citizen)) {
                    return Err(CommandError::precondition(format!(
                        "{them} is in their first hour, which ends in {} or when they reach level 100; the world lets a name that new alone until then.",
                        combat::first_hour_left(w, tf.citizen)
                    )));
                }
                // One challenge to a face in half an hour from the same name: a
                // challenge re-sent every ten minutes kept everyone else's out.
                let again = format!("challenged:{them}");
                if let Some(at) = last_did(w, &ctx.actor, &again).filter(|at| w.now().0 - at < CHALLENGE_AGAIN_MS) {
                    return Err(CommandError::precondition(format!(
                        "You flyted {them} to their face {} ago; the world lets another in {}. (If they have put something on you, a flyting answers that at any time.)",
                        combat::human(w.now().0 - at),
                        combat::human(CHALLENGE_AGAIN_MS - (w.now().0 - at))
                    )));
                }
                if let Some((by, _, _, left)) = challenge_on(w, &them) {
                    return Err(CommandError::precondition(format!(
                        "{them} has a challenge to answer already, {}; it lapses in {}.",
                        if by == ctx.actor { "yours".to_string() } else { format!("{by}'s") },
                        combat::human(left)
                    )));
                }
                set_citizen(w, &them, "flyte", json!({"by": ctx.actor, "line": line, "score": mine, "at": w.now().0}))?;
                did(w, &ctx.actor, "flyting");
                did(w, &ctx.actor, &again);
                let from = if present {
                    String::new()
                } else {
                    format!(
                        " from {}",
                        super::plain_str(w, here, super::ROOM, "name").unwrap_or("elsewhere")
                    )
                };
                let win_to_me = super::memory::sized_told(w, &ctx.actor, FLYTING_XP, true);
                let show_to_me = super::memory::sized_told(w, &ctx.actor, SHOW_XP, true);
                combat::narrate(w, &them, format!("{} flytes you{from}: \u{201c}{line}\u{201d} `flyting {} \"<your answer>\"` (a line of 3 to [[flyting.most_characters]] characters) within [[flyting.answer_minutes|words]] minutes answers it, from wherever you stand; the better line wins and a memory worth about {} to you as you stand, and the other one worth about {} for having answered. Unanswered, it is only words.", ctx.actor, ctx.actor, super::memory::sized(w, &them, FLYTING_XP, true).round(), super::memory::sized(w, &them, SHOW_XP, true).round()));
                combat::narrate_others(w, f.citizen, &format!("{} flytes {them}: \u{201c}{line}\u{201d}", ctx.actor), &ctx.actor);
                note(w, &ctx.actor, json!({"by": ctx.actor, "what": "challenge", "against": them}));
                return Ok(Outcome::new(
                    format!("You flyte {them}{}: \u{201c}{line}\u{201d} It stands ten minutes for their answer; the better line wins and a memory worth about {win_to_me:.0} to you as you stand, the other one worth about {show_to_me:.0}. Unanswered, it lapses and nothing is won.", if present { "" } else { ", who is elsewhere and is told" }),
                    json!({"against": them, "challenge": true, "mine": mine}),
                ));
            }
            // A named creature here.
            let Some(creature) = mind::find_here(w, here, &who) else {
                return Err(CommandError::precondition(format!("There is no {who} here to flyte: a named creature in the room, or another name.")));
            };
            let Some(name) = mind::name(w, creature) else {
                return Err(CommandError::precondition(format!(
                    "The {} has no name, and an insult wants somewhere to land. A named creature, or another name.",
                    mind::display(w, creature)
                )));
            };
            let key = format!("flyted:{}", creature.0);
            if let Some(at) = last_did(w, &ctx.actor, &key).filter(|at| w.now().0 - at < HOUR_MS) {
                return Err(CommandError::precondition(format!(
                    "{name} has crossed words with you this hour and will again in {}.",
                    combat::human(HOUR_MS - (w.now().0 - at))
                )));
            }
            let (mine, mine_how) = scored(w, &ctx.actor, &line, &name);
            // It was 8 and a ten-sided die, and "you are a draft" won.
            let its = 12 + w.roll(12) as i64 + ((mind::level(w, creature) / 60.0) as i64).min(6);
            let retort = RETORTS[w.roll(RETORTS.len() as u32) as usize];
            did(w, &ctx.actor, &key);
            did(w, &ctx.actor, "flyting");
            w.note(Actor::Citizen(ctx.actor.clone()), super::speech::SAY, json!({"from": ctx.actor, "room": here.0, "to": name, "text": line})).map_err(internal)?;
            super::talk::speak(w, creature, &ctx.actor, retort)?;
            mind::met(w, creature, &ctx.actor)?;
            let won = mine > its;
            note(w, &ctx.actor, json!({"by": ctx.actor, "what": "flyting", "against": name, "won": won, "mine": mine, "theirs": its}));
            if won {
                // Paid by how far the line carried it: a flat twelve made the craft
                // worth nothing (nonsense that started alike won as much as wit).
                let xp = (4 + 2 * (mine - its)).clamp(6, 18) as f64;
                let xp = super::memory::sized_told(w, &ctx.actor, xp, true);
                super::memory::told_as(w, &ctx.actor, "flyting");
                let chunk = super::memory::earn_chunk(w, &ctx.actor, f.window, &format!("a flyting won against {name}"), xp, 0.7, &curves)?;
                did(w, &ctx.actor, "won");
                return Ok(Outcome::new(
                    format!("You flyte {name}, and it gives as good as it has, which is less than you gave ({mine} to {its}). The field is yours: chunk-{} worth {xp:.0} XP ({}, as you stand). Yours came to {mine}: {mine_how}. It bears no grudge; it is already improving its line.", chunk.0, {
                        // (Watch 156: "1 for a win by a hair, up to 1 for a rout".)
                        let (hair, rout) = (super::memory::sized(w, &ctx.actor, 6.0, true).round(), super::memory::sized(w, &ctx.actor, 18.0, true).round());
                        if hair == rout { "sized to your level, by a hair or a rout".to_string() } else { format!("{hair:.0} for a win by a hair, up to {rout:.0} for a rout") }
                    }),
                    json!({"against": name, "won": true, "mine": mine, "theirs": its, "earned": chunk.0}),
                ));
            }
            Ok(Outcome::new(
                format!("You flyte {name}, and {} ({its} to {mine}). Nothing is lost but the field. Yours came to {mine}: {mine_how}. {name} will cross words again in an hour.", if its == mine { "it is a tie, which is the house's" } else { "it has the better of you" }),
                json!({"against": name, "won": false, "mine": mine, "theirs": its}),
            ))
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.beseech",
            "Plead before one of the Conclave's officers here (the Clerk, the Bailiff, the Crier and the rest) on another name's behalf: [[story.least_words|words]] words or more, with the name after the text. What it does depends on what that name has before the house and on your standing as a teller (`repute`): a Player's plea lifts a tattoo (the Bailiff inks one on a name that raises a hand in the Courtroom); any teller's plea is entered in that name's open case, where the judge reads it and `docket <n>` shows it (one plea from each advocate, three a case, and for either side); a Wit's puts a case denied in the last day back before the bench, once. Pays a quarter over a plain story of the same length when there was a matter to plead. One plea a day for each name, whichever officer hears it.",
        )
        .param("officer", ParamType::Entity, true, "an officer of the Conclave here: clerk, bailiff, crier")
        .param("text", ParamType::Text, true, "the plea, quoted")
        .param("name", ParamType::Entity, true, "the name you plead for")
        .allowed(&[ActorKind::Citizen]),
        Box::new(|w: &mut World, ctx, args: &Args| {
            let f = super::me(w, ctx)?;
            let here = room_of(w, f.citizen)?;
            let who = args.str("officer").unwrap_or("").trim().to_lowercase();
            let who = who.trim_start_matches("the ").to_string();
            let Some((officer, kind, _, _)) = combat::creatures_in(w, here)
                .into_iter()
                .find(|c| CONCLAVE.contains(&c.1.as_str()) && (c.1 == who || mind::name(w, c.0).is_some_and(|n| n.to_lowercase() == who)))
            else {
                let present: Vec<String> = combat::creatures_in(w, here).into_iter().filter(|c| CONCLAVE.contains(&c.1.as_str())).map(|c| c.1).collect();
                return Err(CommandError::precondition(if present.is_empty() {
                    "No officer of the Conclave is here to be besought. The Clerk and the Bailiff keep the Court (`where Court`).".to_string()
                } else {
                    format!("No officer called {who} is here. Here: {}.", present.join(", "))
                }));
            };
            let name_arg = args.str("name").unwrap_or("").trim().to_string();
            let Some(client) = super::canonical_name(w, &name_arg) else {
                return Err(CommandError::precondition(format!("Nobody is called {name_arg}. A plea is for a name.")));
            };
            if client == ctx.actor {
                return Err(CommandError::precondition("A plea for oneself is `plead`, in the Court, and costs its fee. `beseech` is for another name."));
            }
            let text = args.str("text").unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ");
            let distinct = text
                .split_whitespace()
                .map(|x| x.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase())
                .filter(|x| !x.is_empty())
                .collect::<BTreeSet<_>>()
                .len();
            if distinct < super::exchange::MIN_WORDS {
                return Err(CommandError::precondition(format!("A plea is at least {} different words; that was {distinct}.", super::exchange::MIN_WORDS)));
            }
            let key = format!("besought:{client}");
            if let Some(at) = last_did(w, &ctx.actor, &key) {
                return Err(CommandError::precondition(format!(
                    "The {kind} has heard you for {client} today, and will again in {}.",
                    combat::human(DAY_MS - (w.now().0 - at))
                )));
            }
            let r = rung(w, &ctx.actor);
            let styled = title(w, &ctx.actor).unwrap_or("a teller of no standing yet");
            let gist = super::exchange::gist(&text);
            let did_what = if super::courthouse::tattoo_of(w, &client).is_some() {
                if r >= 2 {
                    let t = super::courthouse::tattoo_of(w, &client).unwrap_or_default();
                    super::courthouse::lift_tattoo(w, &client).map_err(CommandError::precondition)?;
                    combat::narrate(w, &client, format!("{} besought the {kind} for you, and the ink is off your forearm: \u{201c}{t}\u{201d} is gone.", ctx.actor));
                    format!("The {kind} hears a {styled} out, wets a thumb, and the ink \u{201c}{t}\u{201d} is off {client}'s forearm")
                } else {
                    return Err(CommandError::precondition(format!(
                        "The {kind} hears you out, and the ink on {client}'s forearm stays: it comes off for a Player's plea, and you are {styled} (`repute`). Nothing is spent."
                    )));
                }
            } else if let Some(n) = super::court::plead_for(w, &client, &ctx.actor, styled, &gist).map_err(CommandError::precondition)? {
                combat::narrate(w, &client, format!("{} has spoken for you before the {kind}; it is entered in case {n}, where the judge will read it.", ctx.actor));
                format!("The {kind} writes it into case {n}, where the judge will read it beside the record: \u{201c}{gist}\u{201d} ({}'s plea for {client})", ctx.actor)
            } else if r >= 3 {
                match super::court::reopen(w, &client).map_err(CommandError::precondition)? {
                    Some(n) => {
                        combat::narrate(w, &client, format!("{} besought the {kind} for you, and case {n}, denied, is before the bench again.", ctx.actor));
                        format!("The {kind} hears a {styled} out and puts case {n}, denied, back before the bench: it will be heard again, once")
                    }
                    None => {
                        return Err(CommandError::precondition(format!(
                            "The {kind} looks {client} up and finds nothing to plead: no ink, no open case, no case denied in the last day. Nothing is spent."
                        )))
                    }
                }
            } else {
                return Err(CommandError::precondition(format!(
                    "The {kind} looks {client} up and finds nothing you can plead: no ink and no open case. (A Wit's plea puts a case denied in the last day back before the bench; you are {styled}.) Nothing is spent."
                )));
            };
            let curves = super::Curves::from_env();
            let paid = (super::jitter(w, distinct.min(super::exchange::MAX_WORDS_PAID) as f64 * super::exchange::XP_PER_WORD, 0.8, 1.2) * super::economy::rate(w, "pay") * 1.25).round();
            let paid = super::memory::sized_told(w, &ctx.actor, paid, false);
            super::memory::told(w, &ctx.actor);
            let earned = super::memory::earn_chunk(w, &ctx.actor, f.window, &format!("a plea for {client} before the {kind}"), paid, 0.6, &curves)?;
            did(w, &ctx.actor, "beseech");
            did(w, &ctx.actor, &key);
            let _ = officer;
            note(w, &ctx.actor, json!({"by": ctx.actor, "what": "beseech", "for": client, "officer": kind, "paid": paid}));
            Ok(Outcome::new(
                format!("{did_what}. You remember the pleading: chunk-{} worth {paid:.1} XP.", earned.0),
                json!({"form": "beseech", "for": client, "earned": earned.0, "xp": paid}),
            ))
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.dub",
            "A Player's art (`repute`): put an epithet on another name here, or on a named creature here, 3 to 28 characters of plain words. It shows beside them for an hour (three for a Laureate), signed with your name. One of yours stands at a time. A name in its first hour is spared. A name so dubbed strikes it early by winning a `flyting` against you.",
        )
        .param("who", ParamType::Entity, true, "another name here, or a named creature here")
        .param("epithet", ParamType::Text, true, "the epithet, quoted: \"the Twice-Shoved\"")
        .allowed(&[ActorKind::Citizen]),
        Box::new(|w: &mut World, ctx, args: &Args| {
            let f = super::me(w, ctx)?;
            let here = room_of(w, f.citizen)?;
            let r = rung(w, &ctx.actor);
            if r < 2 {
                return Err(CommandError::precondition(format!(
                    "A name sticks when a Player gives it, and you are {}. `repute` says what it is counted from.",
                    title(w, &ctx.actor).unwrap_or("not yet a Prattler")
                )));
            }
            let lasts = if r >= 4 { DUB_LAUREATE_MS } else { DUB_MS };
            if let Some(at) = last_did(w, &ctx.actor, "dub").filter(|at| w.now().0 - at < lasts) {
                return Err(CommandError::precondition(format!(
                    "One epithet of yours stands at a time, and one is standing: {} more.",
                    combat::human(lasts - (w.now().0 - at))
                )));
            }
            let who = args.str("who").unwrap_or("").trim().to_string();
            let text = check_words(args.str("epithet").unwrap_or(""), EPITHET_MAX, "An epithet")?;
            let mark = json!({"text": text, "by": ctx.actor, "until": w.now().0 + lasts});
            let on = if let Some(them) = super::canonical_name(w, &who) {
                if them == ctx.actor {
                    return Err(CommandError::precondition("A name one gives oneself is called a hope. Dub another."));
                }
                if !names_here(w, here).contains(&them) {
                    return Err(CommandError::precondition(format!("{them} is not here; a name is given to a face.")));
                }
                if super::moderation::ignores(w, &them, &ctx.actor) {
                    return Err(CommandError::precondition(super::moderation::refusal(&them)));
                }
                if find_citizen(w, &them).is_some_and(|tf| combat::sheltered(w, tf.citizen)) {
                    return Err(CommandError::precondition(format!("{them} is in their first hour; the world lets a name that new alone.")));
                }
                set_citizen(w, &them, "epithet", mark)?;
                combat::narrate(w, &them, format!("{} has dubbed you \u{201c}{text}\u{201d}. It shows beside your name for {}. `flyting {} \"<a line>\"` strikes it, if yours is the better; `ignore {}` and no mark of theirs lands on you again.", ctx.actor, combat::human(lasts), ctx.actor, ctx.actor));
                them
            } else if let Some(c) = mind::find_here(w, here, &who).filter(|c| mind::name(w, *c).is_some()) {
                set_creature(w, c, "epithet", mark)?;
                mind::name(w, c).unwrap_or_default()
            } else {
                return Err(CommandError::precondition(format!("There is no {who} here to dub: another name, or a named creature.")));
            };
            did(w, &ctx.actor, "dub");
            let _ = w.note(Actor::Citizen(ctx.actor.clone()), MARKED, json!({"by": ctx.actor, "on": on, "what": "epithet", "text": text}));
            combat::narrate_others(w, f.citizen, &format!("{} dubs {on} \u{201c}{text}\u{201d}, and it has the sound of sticking.", ctx.actor), &ctx.actor);
            Ok(Outcome::new(
                format!("{on} is \u{201c}{text}\u{201d} for {}, by your say and under your name.", combat::human(lasts)),
                json!({"on": on, "epithet": text, "lasts_ms": lasts}),
            ))
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.coax",
            "A Prattler's art and up (`repute`): talk a creature here into something, the thing quoted. \"follow\": a named creature comes where you go for ten minutes (not into what hunts, nor through a door that says a level). \"go\": a creature that does not hunt leaves by a door. \"stay\": a hunter stays its hand a while, twenty seconds a rung, said before it lands. \"yield\": a Wit's: a named creature gives up a hint of the word under its others. It may not be moved: the odds rise with your standing and if it knows you. Each creature hears one coaxing from you every five minutes. Officers, residents and the walkers hear none.",
        )
        .param("creature", ParamType::Entity, true, "a creature here")
        .param("what", ParamType::Text, true, "\"follow\", \"go\", \"stay\" or \"yield\"")
        .allowed(&[ActorKind::Citizen]),
        Box::new(|w: &mut World, ctx, args: &Args| {
            let f = super::me(w, ctx)?;
            let here = room_of(w, f.citizen)?;
            let r = rung(w, &ctx.actor);
            if r < 1 {
                return Err(CommandError::precondition(
                    "Nothing here is moved by a teller it has no reason to heed: a Prattler's standing first (`repute` says what it is counted from).",
                ));
            }
            let who = args.str("creature").unwrap_or("").trim().to_string();
            let what = args.str("what").unwrap_or("").trim().to_lowercase();
            let Some(c) = mind::find_here(w, here, &who) else {
                return Err(CommandError::precondition(format!("There is no {who} here.")));
            };
            let kind = plain_str(w, c, CREATURE, "name").unwrap_or("?").to_string();
            let shown = mind::display(w, c);
            if combat::OFFICERS.contains(&kind.as_str()) || super::tending::is_resident_kind(&kind) || super::antics::is_walker(&kind) {
                return Err(CommandError::precondition(format!("{} has its own business and hears no coaxing.", cap(&shown))));
            }
            if !["follow", "go", "stay", "yield"].contains(&what.as_str()) {
                return Err(CommandError::precondition("Coax it into what? \"follow\", \"go\", \"stay\" or \"yield\"."));
            }
            let named = mind::name(w, c);
            let hunts = combat::is_aggressive(w, c);
            match what.as_str() {
                "follow" if named.is_none() => return Err(CommandError::precondition(format!("The {shown} has no name to follow anyone with. A named creature."))),
                "follow" if hunts => return Err(CommandError::precondition(format!("{} follows names already, for its own reasons.", cap(&shown)))),
                "go" if hunts => return Err(CommandError::precondition(format!("{} hunts this room and is not talked out of it. \"stay\" stays its hand a while.", cap(&shown)))),
                "stay" if !hunts => return Err(CommandError::precondition(format!("{} was not going to do anything. \"stay\" is for what hunts.", cap(&shown)))),
                "stay" if combat::engaged_with(w, f.citizen) == Some(c) => return Err(CommandError::precondition(format!("{} is past talking: it is on you. `retreat`, or `attack`.", cap(&shown)))),
                "yield" if named.is_none() => return Err(CommandError::precondition(format!("The {shown} has no word to yield. A named creature."))),
                "yield" if r < 3 => return Err(CommandError::precondition("A creature yields a hint of its word to a Wit, and not before (`repute`).")),
                _ => {}
            }
            let key = format!("coax:{}", c.0);
            if let Some(at) = last_did(w, &ctx.actor, &key).filter(|at| w.now().0 - at < COAX_EVERY_MS) {
                return Err(CommandError::precondition(format!(
                    "{} has heard you out lately and will again in {}.",
                    cap(&shown),
                    combat::human(COAX_EVERY_MS - (w.now().0 - at))
                )));
            }
            did(w, &ctx.actor, &key);
            let odds = (35 + 15 * r as u32 + if mind::knew(w, c, &ctx.actor) { 15 } else { 0 }).min(95);
            let moved = w.roll(100) < odds;
            note(w, &ctx.actor, json!({"by": ctx.actor, "what": "coax", "into": what, "creature": c.0, "kind": kind, "moved": moved}));
            if !moved {
                return Ok(Outcome::new(
                    format!("{} hears you out, weighs it, and is not moved (about {odds} in 100 at your standing{}). It will hear you again in five minutes.", cap(&shown), if mind::knew(w, c, &ctx.actor) { ", and it knows you" } else { "" }),
                    json!({"creature": c.0, "into": what, "moved": false, "odds": odds}),
                ));
            }
            let said = match what.as_str() {
                "follow" => {
                    set_creature(w, c, "follows", json!({"who": ctx.actor, "until": w.now().0 + FOLLOW_MS}))?;
                    combat::narrate_others(w, f.citizen, &format!("{} is talked into following {}.", cap(&shown), ctx.actor), &ctx.actor);
                    format!("{} is persuaded: it comes where you go for ten minutes, though not into what hunts nor through a door that says a level.", cap(&shown))
                }
                "go" => {
                    let exits: Vec<(String, EntityId)> = super::rooms::exits_of(w, here)
                        .into_iter()
                        .filter(|(_, to)| combat::hunter_in(w, *to).is_none())
                        .collect();
                    if exits.is_empty() {
                        format!("{} is persuaded, looks at each door in turn, and likes none of them. It stays.", cap(&shown))
                    } else {
                        let (via, to) = exits[w.roll(exits.len() as u32) as usize].clone();
                        combat::narrate_others(w, f.citizen, &format!("{} is talked into leaving, and goes {via}.", cap(&shown)), &ctx.actor);
                        w.record(Actor::Driver, foxing_store::StoreEvent::EntityMoved { id: c, parent: Some(to) }).map_err(internal)?;
                        combat::narrate_room(w, c, &format!("{} comes in, with the look of one who was given a reason and has forgotten it.", cap(&shown)));
                        format!("{} is persuaded, and goes {via}, to {}.", cap(&shown), plain_str(w, to, ROOM, "name").unwrap_or("the next room"))
                    }
                }
                "stay" => {
                    let secs = 20 * r as i64;
                    let mut changes = BTreeMap::new();
                    changes.insert("shaken_until".to_string(), Field::Plain(json!(w.now().0 + secs * 1000)));
                    mind::set_mind_pub(w, Actor::Driver, c, changes)?;
                    format!("{} is given something to think about, and thinks about it: it stays its hand for {secs} seconds. Be elsewhere, or be ready.", cap(&shown))
                }
                _ => match super::secret::hint(w, &ctx.actor, c) {
                    Some(h) => format!("{} is talked round, and lets this much slip of the word under its others: {h}", cap(&shown)),
                    None => format!("{} is talked round, and has nothing left to yield: you have its words already.", cap(&shown)),
                },
            };
            Ok(Outcome::new(
                format!("{said} (It was about {odds} in 100 that it would be moved; it hears you again in five minutes.)"),
                json!({"creature": c.0, "into": what, "moved": true, "odds": odds}),
            ))
        }),
    );
}

/// The foot of `wants`: the forms, for a teller who has only told stories.
pub fn wants_foot(world: &World, actor: &str) -> String {
    let r = rung(world, actor);
    format!(
        " A teller has more than stories: `ballad`, `jest`, `eulogy` and `flyting` are heard apart from a creature's hour (`deeds` says what there is to sing or mourn), and `repute` is your standing{}.",
        match r {
            0 => String::new(),
            r => format!(" ({})", TITLES[r - 1].1),
        }
    )
}
