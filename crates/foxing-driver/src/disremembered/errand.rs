//! Errands: what a named creature wants.
//!
//! A visitor told to spend an hour spent minutes, because nothing asked anything of it;
//! a person at the door who asked for one finishable thing got answers from four of
//! five. So a named creature may *want* something, and `look`, the cloak and the
//! first-moves hint say so in one line. Two kinds:
//!
//! - a **story** about something: `story <creature> "…"` whose words touch the want
//!   completes it, and the telling is worth double;
//! - a **word** to carry to another named creature: `travel` there and `tell <it>
//!   "<the phrase>"` completes it, the carrier earns a chunk, and the receiver hands
//!   back a word for the way home, so a chain is two legs across the map.
//!
//! Either way the creature knows the one who did it, the record says so, and the
//! errand is cleared. Errands are set by the operator (`errand`), or by decay: a named
//! creature with nothing to want asks for a story like the one it has most forgotten.
//! Nothing here is required; the lines offer.

use super::combat::narrate;
use super::{internal, mind, plain_str, ROOM};
use crate::world::World;
use foxing_log::Actor;
use foxing_registry::{ActorKind, Args, CommandError, CommandSpec, Outcome, ParamType};
use foxing_store::{EntityId, Field, StoreEvent};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// What a named creature wants: `{kind, want, to, keywords, set_by}`.
pub const ERRAND: &str = "disremembered.errand";
/// An errand was done: `{from, creature, name, kind, want, to}`. Public.
pub const DONE: &str = "disremembered.errand_done";
/// A name carried a word another had already brought, and was paid for the walk:
/// `{by, to, want}`. Public.
pub const CARRIED_TOO: &str = "disremembered.errand_carried_too";
/// A want of the world's own was dropped before it was done: `{creature, name, why}`.
pub const TURNED: &str = "disremembered.errand_turned";
/// What carrying a word earns, over a way of four steps.
pub const WORD_XP: f64 = 20.0;
/// D82 a (David, 12-06): a carry pays by how far it was: a tenth of the figure a
/// step over or under four, between these ("a fourteen-step carry pays what a
/// two-step one does").
pub const FAR_LOW: f64 = 0.8;
pub const FAR_HIGH: f64 = 2.4;
/// D82 c: a chain runs past its two legs: the one who gets the way home's word
/// sends the carrier on to a third, and that one to a fourth, where it ends. Each
/// leg past the second pays a quarter more than the one before.
pub const CHAIN_LEGS: usize = 4;
const ONWARD: &str = "the chain, onward";
const LAST: &str = "the chain, its last leg";

/// Which leg of a chain a word is, by who set it.
fn leg_of(word_by: &str) -> usize {
    match word_by {
        "the way home" => 2,
        ONWARD => 3,
        LAST => 4,
        _ => 1,
    }
}

/// What a carry between two creatures pays of the figure, and the steps between.
pub fn far(world: &World, sender: EntityId, receiver: EntityId) -> (f64, Option<usize>) {
    let a = world.store.entity(sender).and_then(|e| e.parent);
    let b = world.store.entity(receiver).and_then(|e| e.parent);
    let steps = match (a, b) {
        (Some(a), Some(b)) => route(world, a, b).map(|p| p.len()),
        _ => None,
    };
    (
        steps
            .map(|n| (0.6 + 0.1 * n as f64).clamp(FAR_LOW, FAR_HIGH))
            .unwrap_or(1.0),
        steps,
    )
}

/// What a leg pays over the figure for being late in a chain.
fn leg_factor(leg: usize) -> f64 {
    1.0 + 0.25 * leg.saturating_sub(2) as f64
}

/// Words a want is matched on: the content words.
const STOP: &[&str] = &[
    "about", "after", "again", "also", "and", "another", "any", "are", "back", "been", "before",
    "being", "but", "came", "come", "could", "did", "does", "down", "each", "else", "even", "ever",
    "every", "for", "from", "had", "has", "have", "here", "how", "into", "its", "just", "like",
    "more", "most", "much", "never", "not", "now", "off", "once", "one", "only", "other", "our",
    "out", "over", "own", "same", "she", "should", "some", "still", "story", "such", "than",
    "that", "the", "their", "them", "then", "there", "these", "they", "this", "those", "though",
    "through", "told", "too", "under", "until", "upon", "very", "was", "were", "what", "when",
    "where", "which", "while", "who", "whom", "why", "will", "with", "would", "yet", "you", "your",
    "tell", "hear", "want", "wants",
];

/// The content words of a text, lowercased, each once, up to eight.
pub fn keywords(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for w in text.split(|c: char| !c.is_alphanumeric() && c != '\'') {
        let w = w.trim_matches('\'').to_lowercase();
        if w.chars().count() < 4 || STOP.contains(&w.as_str()) || out.contains(&w) {
            continue;
        }
        out.push(w);
        if out.len() == 8 {
            break;
        }
    }
    out
}

/// What a named creature wants: a story about something, a word to carry to another
/// named creature, or both at once. The two parts are independent, so carrying a word
/// to a creature does not cost the story it wanted: a visitor did both in one message
/// and was paid single for the story.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Errand {
    pub story: Option<String>,
    pub keywords: Vec<String>,
    pub story_by: String,
    pub story_at: i64,
    /// When a want of the world's own turns, if set; else story_at + ROTATION_MS.
    pub story_until: i64,
    pub word: Option<String>,
    pub word_to: Option<String>,
    pub word_by: String,
    pub word_at: i64,
}

fn fields_of(world: &World, creature: EntityId) -> BTreeMap<String, Field> {
    world
        .store
        .entity(creature)
        .and_then(|e| e.components.get(ERRAND))
        .map(|c| c.fields.clone())
        .unwrap_or_default()
}

fn plain(fields: &BTreeMap<String, Field>, k: &str) -> Option<Value> {
    match fields.get(k) {
        Some(Field::Plain(v)) if !v.is_null() => Some(v.clone()),
        _ => None,
    }
}

pub fn of(world: &World, creature: EntityId) -> Option<Errand> {
    let f = fields_of(world, creature);
    let str_of = |k: &str| plain(&f, k).and_then(|v| v.as_str().map(str::to_string));
    let e = Errand {
        story: str_of("story"),
        keywords: plain(&f, "keywords")
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect(),
        story_by: str_of("story_by").unwrap_or_default(),
        story_at: plain(&f, "story_at").and_then(|v| v.as_i64()).unwrap_or(0),
        story_until: plain(&f, "story_until")
            .and_then(|v| v.as_i64())
            .unwrap_or(0),
        word: str_of("word"),
        word_to: str_of("word_to"),
        word_by: str_of("word_by").unwrap_or_default(),
        word_at: plain(&f, "word_at").and_then(|v| v.as_i64()).unwrap_or(0),
    };
    // C5: on the Night of One Story every named creature wants the same story,
    // whatever it wanted yesterday; a word to carry stands as it stood.
    let one =
        super::almanac::the_story(world).filter(|_| super::mind::name(world, creature).is_some());
    let e = if let Some((story, word)) = one {
        let day = world.now().0.div_euclid(86_400_000);
        Errand {
            story: Some(story.to_string()),
            keywords: vec![word.to_string()],
            story_by: "the almanac".to_string(),
            story_at: day * 86_400_000,
            story_until: (day + 1) * 86_400_000,
            ..e
        }
    } else {
        e
    };
    if e.story.is_none() && e.word.is_none() {
        return None;
    }
    Some(e)
}

fn write(
    world: &mut World,
    creature: EntityId,
    changes: Vec<(&str, Value)>,
) -> Result<(), CommandError> {
    let mut fields = fields_of(world, creature);
    for (k, v) in changes {
        fields.insert(k.to_string(), Field::Plain(v));
    }
    // The v1 fields, kept in step for whoever still reads them.
    let story = fields.get("story").cloned();
    let word_to = fields.get("word_to").cloned();
    let kind = match (
        story
            .as_ref()
            .is_some_and(|f| !matches!(f, Field::Plain(Value::Null))),
        word_to
            .as_ref()
            .is_some_and(|f| !matches!(f, Field::Plain(Value::Null))),
    ) {
        (true, true) => json!("both"),
        (true, false) => json!("story"),
        (false, true) => json!("word"),
        (false, false) => Value::Null,
    };
    fields.insert("kind".into(), Field::Plain(kind));
    fields.insert("want".into(), story.unwrap_or(Field::Plain(Value::Null)));
    fields.insert("to".into(), word_to.unwrap_or(Field::Plain(Value::Null)));
    if let Some(by) = fields.get("story_by").cloned() {
        fields.insert("set_by".into(), by);
    }
    world
        .record(
            Actor::Driver,
            StoreEvent::ComponentSet {
                id: creature,
                component: ERRAND.into(),
                fields,
            },
        )
        .map(|_| ())
        .map_err(internal)
}

pub fn set_story(
    world: &mut World,
    creature: EntityId,
    want: &str,
    by: &str,
) -> Result<(), CommandError> {
    // A want of the world's own turns after about four hours: three and a quarter
    // to four and three quarters, rolled when it is set, so the turn cannot be
    // waited for to the minute.
    let until = world.now().0 + super::jitter(world, ROTATION_MS as f64, 0.8, 1.2) as i64;
    write(
        world,
        creature,
        vec![
            ("story", json!(want)),
            ("story_until", json!(until)),
            // The rotation's wants end in a clause about forgetting; the keywords are
            // the thing wanted, not the template.
            (
                "keywords",
                json!(keywords(
                    want.split(", like the one").next().unwrap_or(want)
                )),
            ),
            ("story_by", json!(by)),
            ("story_at", json!(world.now().0)),
        ],
    )
}

pub fn set_word(
    world: &mut World,
    creature: EntityId,
    phrase: &str,
    to: &str,
    by: &str,
) -> Result<(), CommandError> {
    write(
        world,
        creature,
        vec![
            ("word", json!(phrase)),
            ("word_to", json!(to)),
            ("word_by", json!(by)),
            ("word_at", json!(world.now().0)),
            ("word_heard", json!([])),
        ],
    )
}

/// How long a want just answered still counts: a visitor who read it at the door and
/// arrived with the story a minute later found the want had turned, and was paid single.
pub const GRACE_MS: i64 = 20 * 60 * 1000;

pub fn clear_story(world: &mut World, creature: EntityId) -> Result<(), CommandError> {
    // The want just answered is kept beside the next one for GRACE_MS; and the few
    // before it too (`prevs`), because three visitors answering in a row turned the
    // want twice between one visitor's reading it and arriving with the story.
    let e = of(world, creature);
    let prev = e.as_ref().and_then(|e| e.story.clone());
    let prev_keys = e.as_ref().map(|e| e.keywords.clone()).unwrap_or_default();
    let now = world.now().0;
    let mut prevs: Vec<Value> = plain(&fields_of(world, creature), "prevs")
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .into_iter()
        .filter(|p| p["at"].as_i64().is_some_and(|at| now - at <= GRACE_MS))
        .collect();
    if let Some(p) = &prev {
        prevs.push(json!({"story": p, "keywords": prev_keys, "at": now}));
    }
    if prevs.len() > 6 {
        prevs.drain(..prevs.len() - 6);
    }
    write(
        world,
        creature,
        vec![
            ("story", Value::Null),
            ("keywords", json!([])),
            ("story_by", Value::Null),
            ("story_prev", json!(prev)),
            ("prev_keywords", json!(prev_keys)),
            ("prev_at", json!(now)),
            ("prevs", Value::Array(prevs)),
        ],
    )
}

/// The want a creature had before its present one, if the present one is younger
/// than the grace a story for the old one is still given: for a slip read just
/// before the want turned (R264, open since 11-22).
pub fn story_before(world: &World, creature: EntityId) -> Option<String> {
    let e = of(world, creature)?;
    if world.now().0 - e.story_at > GRACE_MS {
        return None;
    }
    plain(&fields_of(world, creature), "story_prev").and_then(|v| v.as_str().map(str::to_string))
}

/// The want answered within GRACE_MS, if any: its keywords.
/// The keyword sets of every want answered within the grace, latest first.
/// Something the creature wanted once and no longer does: the oldest want on its
/// record, for the hidden word's second level.
pub fn wanted_once(world: &World, creature: EntityId) -> Option<String> {
    let f = fields_of(world, creature);
    plain(&f, "prevs")
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .first()
        .and_then(|p| p["story"].as_str().map(str::to_string))
        .or_else(|| plain(&f, "story_prev").and_then(|v| v.as_str().map(str::to_string)))
}

/// D99 a: the want that turned last, while a story for it still counts, and the
/// minutes it has left.
pub fn still_counts(world: &World, creature: EntityId) -> Option<(String, i64)> {
    let f = fields_of(world, creature);
    let now = world.now().0;
    let (story, at) = plain(&f, "prevs")
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .rev()
        .find_map(|p| Some((p["story"].as_str()?.to_string(), p["at"].as_i64()?)))
        .or_else(|| {
            Some((
                plain(&f, "story_prev")?.as_str()?.to_string(),
                plain(&f, "prev_at")?.as_i64()?,
            ))
        })?;
    let left = GRACE_MS - (now - at);
    (left > 0 && !story.is_empty()).then(|| (story, (left + 59_999) / 60_000))
}

fn recent_prevs(world: &World, creature: EntityId) -> Vec<(String, Vec<String>)> {
    let f = fields_of(world, creature);
    let now = world.now().0;
    let strs = |v: &Value| -> Vec<String> {
        v.as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect()
    };
    let mut out: Vec<(String, Vec<String>)> = plain(&f, "prevs")
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .rev()
        .filter(|p| p["at"].as_i64().is_some_and(|at| now - at <= GRACE_MS))
        .map(|p| {
            (
                p["story"].as_str().unwrap_or("").to_string(),
                strs(&p["keywords"]),
            )
        })
        .collect();
    // Written before `prevs` existed: the single previous want.
    if out.is_empty() {
        if let Some(at) = plain(&f, "prev_at").and_then(|v| v.as_i64()) {
            if now - at <= GRACE_MS {
                out.push((
                    plain(&f, "story_prev")
                        .and_then(|v| v.as_str().map(str::to_string))
                        .unwrap_or_default(),
                    plain(&f, "prev_keywords")
                        .map(|v| strs(&v))
                        .unwrap_or_default(),
                ));
            }
        }
    }
    out
}

/// A word's stem, roughly: "lighting", "lighted" and "lights" all meet "light", so a
/// story squarely about "a lantern nobody remembers lighting" that said "the lantern
/// never goes dark; already lit when I came" is the one wanted. (It was paid single,
/// one hit of four, with the teller eight seconds behind another who had hit two.)
pub fn stem(w: &str) -> String {
    let w = w.to_lowercase();
    for (suffix, keep) in [
        ("ies", 3),
        ("ing", 4),
        ("ed", 4),
        ("es", 4),
        ("s", 4),
        ("ly", 4),
    ] {
        if let Some(root) = w.strip_suffix(suffix) {
            if root.chars().count() >= keep {
                return if suffix == "ies" {
                    format!("{root}y")
                } else {
                    root.to_string()
                };
            }
        }
    }
    w
}

fn touches(keys: &[String], told: &[String]) -> bool {
    hits(keys, told).is_some()
}

/// How many of a want's words a story has, when it has enough of them to be heard
/// as that want.
fn hits(keys: &[String], told: &[String]) -> Option<usize> {
    // Both sides are met on their stems, or "hangs" would never meet "hangs" and
    // "lighting" never "lit the lantern".
    let told: Vec<String> = told.iter().map(|t| stem(t)).collect();
    let hits = keys.iter().filter(|k| told.contains(&stem(k))).count();
    let need = match keys.len() {
        0 => return None,
        1 => 1,
        n => (n / 2).clamp(1, 2),
    };
    (hits >= need).then_some(hits)
}

/// Whether a story that has `a` of one want's `of_a` words is more that want's
/// than one it has `b` of `of_b` of: more of its words, or as many and a larger
/// part of them.
fn more_of(a: usize, of_a: usize, b: usize, of_b: usize) -> bool {
    a > b || (a == b && a * of_b > b * of_a)
}

pub fn clear_word(world: &mut World, creature: EntityId) -> Result<(), CommandError> {
    write(
        world,
        creature,
        vec![
            ("word", Value::Null),
            ("word_to", Value::Null),
            ("word_by", Value::Null),
            ("word_heard", Value::Null),
        ],
    )
}

/// D30 (a): a word is carried by one who had it from the giver: told by it, or stood
/// with it. `wants` and the door say that a word is wanted, never the word.
pub fn heard(world: &World, giver: EntityId, actor: &str) -> bool {
    plain(&fields_of(world, giver), "word_heard")
        .and_then(|v| v.as_array().cloned())
        .is_some_and(|a| a.iter().any(|n| n.as_str() == Some(actor)))
}

/// The giver gives its word to `actor`: once, and only while it has one.
pub fn hear(world: &mut World, giver: EntityId, actor: &str) -> Result<(), CommandError> {
    if !of(world, giver).is_some_and(|e| e.word.is_some()) || heard(world, giver, actor) {
        return Ok(());
    }
    let mut names = plain(&fields_of(world, giver), "word_heard")
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default();
    names.push(json!(actor));
    write(world, giver, vec![("word_heard", Value::Array(names))])
}

/// Standing with the givers in a room is hearing each one's word.
pub fn hear_here(world: &mut World, room: EntityId, actor: &str) -> Result<(), CommandError> {
    let givers: Vec<EntityId> = world
        .store
        .of_kind("creature")
        .filter(|e| e.parent == Some(room))
        .map(|e| e.id)
        .collect();
    for g in givers {
        hear(world, g, actor)?;
    }
    Ok(())
}

pub fn clear(world: &mut World, creature: EntityId) -> Result<(), CommandError> {
    if of(world, creature).is_none() {
        return Ok(());
    }
    clear_story(world, creature)?;
    clear_word(world, creature)
}

/// The way from one room to another, as exits to take, by the shortest route.
pub fn route(world: &World, from: EntityId, to: EntityId) -> Option<Vec<String>> {
    use std::collections::{HashMap, VecDeque};
    let mut prev: HashMap<EntityId, (EntityId, String)> = HashMap::new();
    let mut queue = VecDeque::from([from]);
    let mut seen = std::collections::HashSet::from([from]);
    while let Some(r) = queue.pop_front() {
        if r == to {
            let mut path = Vec::new();
            let mut at = r;
            while at != from {
                let (p, via) = prev[&at].clone();
                path.push(via);
                at = p;
            }
            path.reverse();
            return Some(path);
        }
        for (via, next) in super::rooms::exits_of(world, r) {
            if seen.insert(next) {
                prev.insert(next, (r, via));
                queue.push_back(next);
            }
        }
    }
    None
}

/// The errand as `look` and the cloak say it, if the creature has a name and a want:
/// one sentence per part, the word with the way there.
pub fn describe(world: &World, creature: EntityId) -> Option<String> {
    describe_as(world, creature, true)
}

/// R195: how long a creature's want still stands, for a sign read a walk away from
/// it (" (for about 10 minutes more; sooner if someone meets it)"), or nothing for a
/// want that does not turn.
pub fn stands_for(world: &World, creature: EntityId) -> String {
    let Some(e) = of(world, creature) else {
        return String::new();
    };
    if e.story.is_none() || !rotatable(&e.story_by) || e.story_at <= 0 {
        return String::new();
    }
    let until = if e.story_until > 0 {
        e.story_until
    } else {
        e.story_at + ROTATION_MS
    };
    let ms = (until - world.now().0).max(0);
    if ms < 3_600_000 {
        let m = ((ms + 299_999) / 300_000 * 5).max(5);
        format!(" (for about {m} minutes more; sooner if someone meets it)")
    } else {
        let h = (ms + 3_599_999) / 3_600_000;
        format!(
            " (for about {h} hour{} more; sooner if someone meets it)",
            if h == 1 { "" } else { "s" }
        )
    }
}

/// As [`describe`], and with `worded` false the word itself is left out: the giver
/// says it to whoever stands with it or tells it (D30).
pub fn describe_as(world: &World, creature: EntityId, worded: bool) -> Option<String> {
    let n = mind::name(world, creature)?;
    let e = of(world, creature)?;
    let mut parts = Vec::new();
    if let Some(want) = &e.story {
        let left = if rotatable(&e.story_by) && e.story_at > 0 {
            let until = if e.story_until > 0 {
                e.story_until
            } else {
                e.story_at + ROTATION_MS
            };
            let ms = (until - world.now().0).max(0);
            if ms < 3_600_000 {
                // R120: "about 1 hour more" with eight minutes left sent a teller
                // away to come back to a turned want.
                let m = ((ms + 299_999) / 300_000 * 5).max(5);
                format!(" (for about {m} minutes more, or until a story meets it)")
            } else {
                let h = (ms + 3_599_999) / 3_600_000;
                format!(
                    // (R282, Watch 36, and again in Watch 111: "for about 3 hours more" and a
                    // new want four minutes later, the old one having been met.)
                    " (for about {h} hour{} more, or until a story meets it)",
                    if h == 1 { "" } else { "s" }
                )
            }
        } else {
            String::new()
        };
        // R89: a want that turned lately says so here as in `wants`, so two creatures
        // whose wants moved do not read as having swapped them.
        let turned =
            if rotatable(&e.story_by) && e.story_at > 0 && world.now().0 - e.story_at < 30 * 60_000
            {
                format!(
                    " (a new want: the last one was met or passed {} ago)",
                    super::combat::human(world.now().0 - e.story_at)
                )
            } else {
                String::new()
            };
        parts.push(format!("{n} wants a story about {want}{left}{turned}."));
    }
    if let (Some(phrase), Some(to)) = (&e.word, &e.word_to) {
        let there = mind::find_named(world, to).and_then(|(_, r)| r);
        let place = there
            .and_then(|r| plain_str(world, r, ROOM, "name"))
            .map(|p| format!(" in the {}", p.trim_start_matches("The ")))
            .unwrap_or_default();
        let here = world.store.entity(creature).and_then(|c| c.parent);
        let way = match (here, there) {
            // The one it names is gone from the world (felled, or forgotten): say so,
            // rather than leave the route blank as if it were merely unknown. (A
            // visitor scanned every room for a Wren that was not there.)
            (_, None) if mind::find_named(world, to).is_none() => {
                " (there is no one by that name in the world now; the want will turn)".to_string()
            }
            (_, Some(b)) if Some(b) == super::rooms::room_by_key(world, super::kept::ROAD) => {
                " (it is away on the road today, where no door leads, and home tomorrow; the want will turn)".to_string()
            }
            (Some(a), Some(b)) if a == b => " (it is here)".to_string(),
            (Some(a), Some(b)) => route(world, a, b)
                .filter(|p| !p.is_empty())
                .map(|p| {
                    // R177: the way is from where the asker of the word stands, and
                    // says so: `start` printed it to readers at the Threshold, who
                    // took "north, then annex" from the door.
                    format!(
                        " (from {}: travel {}, then tell {to} \"{phrase}\"){}",
                        plain_str(world, a, ROOM, "name").unwrap_or("where it stands"),
                        p.join(", then "),
                        super::atlas::hunts_on(world, a, &p)
                    )
                })
                .unwrap_or_default(),
            _ => String::new(),
        };
        // The errand is two legs: the one it names hands back a word for the way
        // home, and the birth is on the way home. Said up front, so a passing name
        // with an hour does not take the first leg for the whole.
        let pays = mind::find_named(world, to)
            .map(|(c, _)| far(world, creature, c))
            .and_then(|(f, steps)| steps.map(|n| (f, n)))
            .map(|(f, n)| {
                format!(
                    " The carry is {n} step{} and pays about {:.0} XP before your level sizes it: half of that at level 6, a ninth at 50, a twentieth near 120 (`help level`).",
                    if n == 1 { "" } else { "s" },
                    (WORD_XP
                        * mind::scarcity(world)
                        * super::almanac::wants(world).0
                        * f
                        * leg_factor(leg_of(&e.word_by))
                        * super::economy::rate(world, "pay"))
                    .round()
                )
            })
            .unwrap_or_default();
        let halves = match leg_of(&e.word_by) {
            2 => " This is the way home: the second leg, and what may be born of it is born on this leg. The chain may go on from there, to a fourth leg at most.".to_string(),
            3 => " This is the third leg of a chain; one more follows it.".to_string(),
            4 => " This is the last leg of a chain.".to_string(),
            _ => " That is the first leg: it will hand you a word for the way home, and from there the chain may go on, four legs at most.".to_string(),
        };
        let halves = format!("{pays}{halves}");
        parts.push(if worded {
            format!("{n} wants word carried to {to}{place}: \"{phrase}\"{way}.{halves}")
        } else {
            let at = here
                .and_then(|r| plain_str(world, r, ROOM, "name"))
                .map(|p| format!(", in {p}"))
                .unwrap_or_default();
            format!(
                "{n}{at} wants a word carried to {to}{place}, and gives the word to whoever stands with it or tells it.{halves}"
            )
        });
    }
    Some(parts.join(" "))
}

/// Whether a story told to `creature` is the one it wanted.
pub fn wants_story(world: &World, creature: EntityId, text: &str) -> bool {
    let told = keywords_all(text);
    let current = of(world, creature)
        .filter(|e| e.story.is_some())
        .is_some_and(|e| touches(&e.keywords, &told));
    current
        || recent_prevs(world, creature)
            .iter()
            .any(|(_, k)| touches(k, &told))
}

/// The want a story's words answer: the one that stands, else one answered within
/// the grace (Watch 47: a story for the want before was read against the new want,
/// and "still counts" paid single).
pub fn want_met(world: &World, creature: EntityId, text: &str) -> Option<String> {
    if wants_story_now(world, creature, text) {
        return of(world, creature).and_then(|e| e.story);
    }
    let told = keywords_all(text);
    // The one the story has most of, the latest first among equals.
    let mut best: Option<(usize, usize, String)> = None;
    for (s, k) in recent_prevs(world, creature) {
        if let Some(h) = hits(&k, &told).filter(|_| !s.is_empty()) {
            if best
                .as_ref()
                .map_or(true, |b| more_of(h, k.len(), b.0, b.1))
            {
                best = Some((h, k.len(), s));
            }
        }
    }
    best.map(|b| b.2)
}

/// Why a story missed the want that stands now: the words the creature listens
/// for, which of them it heard, and how many it needs. None when nothing is wanted
/// or the story met it.
pub fn why_missed(world: &World, creature: EntityId, text: &str) -> Option<String> {
    let e = of(world, creature).filter(|e| e.story.is_some())?;
    let told: Vec<String> = keywords_all(text).iter().map(|t| stem(t)).collect();
    let heard: Vec<&String> = e
        .keywords
        .iter()
        .filter(|k| told.contains(&stem(k)))
        .collect();
    let need = match e.keywords.len() {
        0 => return None,
        1 => 1,
        n => (n / 2).clamp(1, 2),
    };
    if heard.len() >= need {
        return None;
    }
    let listens = e
        .keywords
        .iter()
        .take(6)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    // One word listened for reads as one ("listens for room, and did not hear it"),
    // not a list of one (the Watch of 11-07).
    let single = e.keywords.len() == 1;
    // (Watch 79, three testers: a story told for the want `wants` had listed a few
    // minutes before, and paid plain, "not close": the want had turned since, and
    // only the card said so.)
    let since = world.now().0 - e.story_at;
    let turned = if (0..15 * 60_000).contains(&since) {
        format!(
            " (Its want changed {} ago: if you read the one before in a list, that is why this missed.)",
            super::combat::human(since)
        )
    } else {
        String::new()
    };
    // D209 a: the theme is the rule, and the word only the quick way to be
    // heard. Where stories are being read, a story without the word is not "not
    // the one it wanted": it is weighed for what it is about.
    if super::wanted::reading(world) && heard.is_empty() {
        return Some(format!(
            "It did not hear its word{} ({listens}), so it weighs the story for what it is about: a minute or so.{turned}",
            if single { "" } else { "s" }
        ));
    }
    Some(format!(
        "Not the one it wanted: it listens for {listens}, and {}{}.{turned}",
        if heard.is_empty() {
            if single {
                "did not hear it".to_string()
            } else {
                "heard none of them".to_string()
            }
        } else {
            format!(
                "heard {}",
                heard
                    .iter()
                    .map(|h| h.as_str())
                    .collect::<Vec<_>>()
                    .join(" and ")
            )
        },
        if single {
            String::new()
        } else {
            format!("; {need} of those would do")
        }
    ))
}

/// Whether the story answers the want that stands now (not only the one just
/// answered, which still pays).
pub fn wants_story_now(world: &World, creature: EntityId, text: &str) -> bool {
    let told = keywords_all(text);
    let Some((now, of_now)) = of(world, creature)
        .filter(|e| e.story.is_some())
        .and_then(|e| hits(&e.keywords, &told).map(|h| (h, e.keywords.len())))
    else {
        return false;
    };
    // (Watch 67, the gate: a housekeeper wanted "a letter that arrived after its
    // writer"; a phone told it one, and the want turned to "fog that learned a
    // word". Seconds later the agent's letter story, written for the want it had
    // read at the door, was heard as the fog one, for the one word "words" in it:
    // "close… the doubling is for one that is about fog that learned a word", a
    // want it had never been shown, and the fog want was spent on it. A want
    // answered within the grace that the story has more of is the one it answers.)
    !recent_prevs(world, creature).iter().any(|(s, k)| {
        !s.is_empty() && hits(k, &told).is_some_and(|h| more_of(h, k.len(), now, of_now))
    })
}

fn keywords_all(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric() && c != '\'')
        .map(|w| w.trim_matches('\'').to_lowercase())
        .filter(|w| w.chars().count() >= 4)
        .collect()
}

/// A story the creature wanted was told: the record, the room, the creature's regard.
pub fn story_done(
    world: &mut World,
    actor: &str,
    creature: EntityId,
    text: &str,
) -> Result<(), CommandError> {
    if !wants_story_now(world, creature, text) {
        // A want answered within the grace, told again: paid, recorded as that want,
        // and the standing want is left alone.
        let told = keywords_all(text);
        let prev = recent_prevs(world, creature)
            .into_iter()
            .find(|(_, k)| touches(k, &told))
            .map(|(s, _)| s)
            .unwrap_or_default();
        return done(world, actor, creature, "story", &prev, None);
    }
    let Some(want) = of(world, creature).and_then(|e| e.story) else {
        return Ok(());
    };
    done(world, actor, creature, "story", &want, None)?;
    clear_story(world, creature)
}

/// D51 c: the want that stands was met by a story that had none of its words (the
/// reading said so): the record, and the want turned.
pub fn meet_story(world: &mut World, actor: &str, creature: EntityId) -> Result<(), CommandError> {
    let Some(want) = of(world, creature).and_then(|e| e.story) else {
        return Ok(());
    };
    done(world, actor, creature, "story", &want, None)?;
    clear_story(world, creature)
}

/// What a creature says back to a word carried to it, if the text carries one that was
/// wanted: the carrier earns, the sender's word is done, and the receiver hands back a
/// word for the way home, unless this was the way home already.
pub fn carried_word(
    world: &mut World,
    actor: &str,
    receiver: EntityId,
    text: &str,
) -> Result<Option<String>, CommandError> {
    let Some(receiver_name) = mind::name(world, receiver) else {
        return Ok(None);
    };
    let said = text.to_lowercase();
    let senders: Vec<(EntityId, Errand)> = world
        .store
        .of_kind("creature")
        .filter(|e| e.id != receiver)
        .filter_map(|e| of(world, e.id).map(|er| (e.id, er)))
        .filter(|(_, er)| {
            er.word_to
                .as_deref()
                .is_some_and(|t| t.eq_ignore_ascii_case(&receiver_name))
                && er
                    .word
                    .as_deref()
                    .is_some_and(|w| said.contains(&w.to_lowercase()))
        })
        .collect();
    let Some((sender, e)) = senders.into_iter().next() else {
        // Carried already, by someone else, within the hour: say so, not the stock reply.
        let cutoff = world.now().0 - 3_600_000;
        let done_lately = super::lately::events(world, DONE);
        let brought = done_lately.iter().find(|ev| {
            ev.kind == DONE
                && ev.at.0 >= cutoff
                && ev.payload["errand"] == "word"
                && ev.payload["to"]
                    .as_str()
                    .is_some_and(|t| t.eq_ignore_ascii_case(&receiver_name))
                && ev.payload["want"]
                    .as_str()
                    .is_some_and(|w| said.contains(&w.to_lowercase()))
        });
        if let Some(ev) = brought {
            let by = ev.payload["from"].as_str().unwrap_or("someone").to_string();
            // The race is lost; the loser is pointed at a word still waiting.
            let chase = open_word_for(world, actor, receiver)
                .map(|s| format!(" {s}"))
                .unwrap_or_default();
            // David, 11-17 ("each name once"): the walk is the errand. A name that
            // was given the word and carried it is paid for the carrying, once,
            // whoever got there first; only the word's news is old.
            let want = ev.payload["want"].as_str().unwrap_or("").to_string();
            let mine = super::lately::events(world, CARRIED_TOO).iter().any(|x| {
                x.kind == CARRIED_TOO
                    && x.at.0 >= cutoff
                    && x.payload["by"] == actor
                    && x.payload["want"] == want.as_str()
            });
            if !by.eq_ignore_ascii_case(actor) && !mine {
                let f = me_by_name(world, actor)?;
                let curves =
                    super::Curves::with_half_life(foxing_time::Duration::seconds(3 * 3600));
                // D82 a for the second carrier too: by how far the first one's
                // sender stands from here (it was the flat figure).
                let far_factor = ev.payload["creature"]
                    .as_u64()
                    .map(EntityId)
                    .filter(|c| world.store.entity(*c).is_some())
                    .map(|c| far(world, c, receiver).0)
                    .unwrap_or(1.0);
                let word_xp =
                    (WORD_XP * mind::scarcity(world) * super::almanac::wants(world).0 * far_factor)
                        .round();
                let word_xp = super::memory::sized(world, actor, word_xp, true);
                let chunk = super::memory::earn_chunk(
                    world,
                    actor,
                    f.window,
                    &format!("carrying a word to {receiver_name}"),
                    word_xp,
                    0.5,
                    &curves,
                )?;
                let _ = world.note(
                    Actor::Citizen(actor.to_string()),
                    CARRIED_TOO,
                    json!({"by": actor, "to": receiver_name, "want": want}),
                );
                return Ok(Some(format!(
                    "{by} brought me that word before you; I have it. You carried it all the same, and the carrying is yours: chunk-{} worth {word_xp:.0} XP.{chase}",
                    chunk.0
                )));
            }
            return Ok(Some(format!(
                "{by} brought me that word already; I have it. Thank you for the walk.{chase}"
            )));
        }
        return Ok(None);
    };
    let phrase = e.word.clone().unwrap_or_default();
    let sender_name = mind::name(world, sender).unwrap_or_else(|| "someone".into());
    if !heard(world, sender, actor) {
        // D30 (a): read off a board and walked over is not carried.
        return Ok(Some(format!(
            "That is {sender_name}'s word, and you did not have it from {sender_name}. A word is carried by one it was given to: stand with {sender_name} or tell it anything, and it gives you the word; then bring it."
        )));
    }
    let f = me_by_name(world, actor)?;
    let curves = super::Curves::with_half_life(foxing_time::Duration::seconds(3 * 3600));
    // A word carried pays more when names are few: the errands are what keep them.
    // D82 a, c: and by how far it was carried, and how late in a chain.
    let leg = leg_of(&e.word_by);
    let (far_factor, steps) = far(world, sender, receiver);
    let word_xp = (WORD_XP
        * mind::scarcity(world)
        * super::almanac::wants(world).0
        * far_factor
        * leg_factor(leg))
    .round();
    // D143 d: under the Clocktower's rate and the carrier's level, as all pay is.
    let climb_line = super::memory::climb_note(world, actor);
    let word_xp = super::memory::sized(world, actor, word_xp, true);
    let chunk = super::memory::earn_chunk(
        world,
        actor,
        f.window,
        &format!("carrying {sender_name}'s word to {receiver_name}"),
        word_xp,
        0.5,
        &curves,
    )?;
    done(world, actor, sender, "word", &phrase, Some(&receiver_name))?;
    clear_word(world, sender)?;
    // The way home: a word for the sender, once. A return leg does not spawn another,
    // or the two would send a visitor back and forth forever; and a word the receiver
    // already wants carried is not replaced.
    let homeward = e.word_by == "the way home";
    let has_word = of(world, receiver).is_some_and(|er| er.word.is_some());
    // D82 c: past the way home, the chain goes on to a creature it has not touched,
    // the farthest that can be walked to, and ends at its fourth leg.
    let onward: Option<(EntityId, String)> = if (2..CHAIN_LEGS).contains(&leg) && !has_word {
        let here = world.store.entity(receiver).and_then(|x| x.parent);
        let mut others: Vec<(usize, EntityId, String)> = world
            .store
            .of_kind("creature")
            .filter(|x| x.id != receiver && x.id != sender)
            .filter_map(|x| mind::name(world, x.id).map(|n| (x.id, n, x.parent)))
            .filter(|(c, _, _)| !of(world, *c).is_some_and(|er| er.word.is_some()))
            .filter(|(_, _, r)| *r != super::rooms::room_by_key(world, super::kept::ROAD))
            // Watch 48: a leg was "carry to Tacit", who keeps a room no sign points to.
            .filter(|(_, _, r)| {
                !r.is_some_and(|r| super::plain_bool(world, r, super::ROOM, "hidden"))
            })
            .filter_map(|(c, n, r)| {
                let d = route(world, here?, r?)?.len();
                (d > 0).then_some((d, c, n))
            })
            .collect();
        others.sort_by(|a, b| b.0.cmp(&a.0).then(a.1 .0.cmp(&b.1 .0)));
        // Not always the very farthest: one of the far three, by the pair.
        let pick = (sender.0 as usize + receiver.0 as usize) % others.len().clamp(1, 3);
        others.into_iter().nth(pick).map(|(_, c, n)| (c, n))
    } else {
        None
    };
    let reply_phrase = if let Some((_, to_name)) = &onward {
        let times = world
            .recent_events(4000)
            .iter()
            .filter(|x| x.kind == DONE && x.payload["errand"] == "word")
            .count();
        let on = RETURN_WORDS[(receiver.0 as usize * 17 + times * 5 + leg) % RETURN_WORDS.len()];
        set_word(
            world,
            receiver,
            on,
            to_name,
            if leg + 1 >= CHAIN_LEGS { LAST } else { ONWARD },
        )?;
        hear(world, receiver, actor)?;
        format!(
            " And since you are walking: {} is owed a word of mine. Carry this on to {to_name}: \"{on}\" (leg {} of the chain; each leg past the second pays a quarter more, and by how far it is).",
            to_name,
            leg + 1
        )
    } else if leg >= CHAIN_LEGS {
        " That is the end of the chain: four legs, and nobody is owed a word.".to_string()
    } else if !homeward && !has_word {
        // F20: a pair that has exchanged before gets a different phrase each time,
        // not the same way home re-issued.
        let times = world
            .recent_events(4000)
            .iter()
            .filter(|e| e.kind == DONE && e.payload["errand"] == "word")
            .filter(|e| e.payload["creature"] == sender.0 || e.payload["creature"] == receiver.0)
            .count();
        let back = RETURN_WORDS
            [(sender.0 as usize * 31 + receiver.0 as usize + times * 7) % RETURN_WORDS.len()];
        set_word(world, receiver, back, &sender_name, "the way home")?;
        hear(world, receiver, actor)?;
        format!(" Carry this back to {sender_name}: \"{back}\"")
    } else {
        String::new()
    };
    narrate(
        world,
        actor,
        format!(
            "You remember the carrying: chunk-{} worth {word_xp:.0} XP{}{climb_line}.",
            chunk.0,
            match (steps, leg) {
                (Some(n), l) if l > 2 => format!(
                    " ({n} step{} carried, leg {l} of a chain)",
                    if n == 1 { "" } else { "s" }
                ),
                (Some(n), _) => format!(
                    " ({n} step{} carried; a carry pays by how far)",
                    if n == 1 { "" } else { "s" }
                ),
                _ => String::new(),
            }
        ),
    );
    // The chain closed: the two have shared a memory through this visitor. One time in
    // two, something is born of it halfway between them. On the way home, the one
    // hearing this word sent the first; the one who sent it received the first.
    let born = if homeward {
        super::kindle::try_birth(world, actor, receiver, sender, &phrase)?
    } else {
        None
    };
    let born_phrase = born
        .map(|c| {
            let kind = super::plain_str(world, c, super::CREATURE, "name").unwrap_or("something");
            let room = world
                .store
                .entity(c)
                .and_then(|e| e.parent)
                .and_then(|r| super::plain_str(world, r, super::ROOM, "name"))
                .unwrap_or("somewhere");
            format!(" Something has come of it: a {kind}, in {room}, born of the two whose words you carried. It knows your name (`help kindled`).")
        })
        .unwrap_or_default();
    Ok(Some(format!(
        "So {sender_name} says \"{phrase}\". I have it. {actor}, I will know you by that.{reply_phrase}{born_phrase}"
    )))
}

/// A word still waiting for a carrier, said as a creature points at it: the sender,
/// where it is, who the word is for, and the way from where `actor` stands. The
/// receiver's own want is skipped (it just said it has nothing new). None when no
/// word is open anywhere.
fn open_word_for(world: &World, actor: &str, except: EntityId) -> Option<String> {
    let f = super::find_citizen(world, actor)?;
    let here = super::rooms::room_of(world, f.citizen)?;
    let hl = super::Curves::from_env().active_half_life.0 as f64 * super::atlas::ATLAS_HALF_LIVES;
    let mut open: Vec<(EntityId, EntityId, String, String)> = world
        .store
        .of_kind("creature")
        .filter(|e| e.id != except)
        .filter_map(|e| {
            let er = of(world, e.id)?;
            let to = er.word_to?;
            er.word.as_ref()?;
            let room = e.parent?;
            let name = mind::name(world, e.id)?;
            Some((e.id, room, name, to))
        })
        .collect();
    // Nearest first, by the way the actor remembers or the signs give.
    let way_len = |room: EntityId| -> usize {
        super::atlas::way(world, f.citizen, here, room, hl)
            .or_else(|| super::atlas::way_seeded(world, here, room))
            .map(|p| p.len())
            .unwrap_or(usize::MAX)
    };
    open.sort_by_key(|(_, room, _, _)| way_len(*room));
    let (_, room, name, to) = open.into_iter().next()?;
    let room_name = super::plain_str(world, room, super::ROOM, "name").unwrap_or("somewhere");
    let way = super::atlas::way(world, f.citizen, here, room, hl)
        .or_else(|| super::atlas::way_seeded(world, here, room));
    let way_said = match way {
        Some(p) if p.is_empty() => "here".to_string(),
        Some(p) => format!(
            "{} step{}: {}",
            p.len(),
            if p.len() == 1 { "" } else { "s" },
            p.join(", ")
        ),
        None => "no way you remember; `wants` will say".to_string(),
    };
    Some(format!(
        "If you want a walk that counts: {name}, in {room_name} ({way_said}), has a word for {to} that no one has carried yet."
    ))
}

const RETURN_WORDS: &[&str] = &[
    "the lamp is lit on this side",
    "nothing has been moved",
    "the door remembers",
    "we are still counting",
    "the moon is up here too",
    "send the next one with a story",
    "the fog has not reached us",
    "I kept what you sent",
    "tell them the stair held",
    "we heard, and we are glad of it",
    "the answer is yes, if it is still raining",
    "keep the lamp where it is",
    "it was the same here, only quieter",
    "nobody has asked after you, which is good news",
    "we will leave the latch off",
    "the count came out one over",
    "say it again when the fog lifts",
    "the kettle was never off",
    "there is room on the shelf yet",
    "we remembered before you asked",
];

fn me_by_name(world: &World, actor: &str) -> Result<super::Found, CommandError> {
    super::find_citizen(world, actor).ok_or_else(|| internal("citizen without a window"))
}

fn done(
    world: &mut World,
    actor: &str,
    creature: EntityId,
    errand: &str,
    want: &str,
    to: Option<&str>,
) -> Result<(), CommandError> {
    let name = mind::name(world, creature).unwrap_or_default();
    let kind = plain_str(world, creature, super::CREATURE, "name")
        .unwrap_or("?")
        .to_string();
    super::bard::did(
        world,
        actor,
        if to.is_some() { "carried" } else { "want_done" },
    );
    world
        .note(
            Actor::Citizen(actor.to_string()),
            DONE,
            json!({"from": actor, "creature": creature.0, "name": name, "kind": kind, "errand": errand, "want": want, "to": to}),
        )
        .map_err(internal)?;
    // D129 a: a creature told the story it wanted writes back, some hours on.
    if errand == "story" {
        super::post::owe(world, actor, creature, want);
    }
    world.notice(match to {
        Some(t) => format!("**{actor}** carried {name}'s word to {t}."),
        None => format!("**{actor}** told {name} the story it wanted."),
    });
    Ok(())
}

/// Whether `actor` did an errand for this creature: told its story, carried its word,
/// or brought one to it.
pub fn did_for(world: &World, creature: EntityId, actor: &str) -> bool {
    let name = mind::name(world, creature);
    // (R364: for a day, as a story told is; it was for as long as two thousand
    // events of every sort lasted.)
    super::lately::events(world, DONE).iter().any(|e| {
        e.kind == DONE
            && e.payload["from"] == actor
            && (e.payload["creature"] == creature.0
                || (name.is_some() && e.payload["to"].as_str() == name.as_deref()))
    })
}

/// A named creature with nothing to want asks for a story like the one it has most
/// forgotten: the gist of its smallest story chunk. With no story at all, one of the
/// world's own wants, by its name.
/// How long a want of the world's own stands before the rotation replaces it. The
/// operator's errands are never rotated.
pub const ROTATION_MS: i64 = 4 * 3600 * 1000;
/// Whose errands the rotation may replace.
fn rotatable(by: &str) -> bool {
    matches!(
        by,
        "forgetting" | "the rotation" | "the way home" | ONWARD | LAST
    )
}

/// The rotation. Each named creature always wants a story: the one it has most
/// forgotten, or one from the pool, and a want that has stood for [`ROTATION_MS`]
/// gives way to the next. And there is always one word in the air: when no creature
/// wants a word carried, two named creatures in different rooms are given one between
/// them, so the chain renews itself without the operator. Operator-set errands stand
/// until done.
pub fn sweep(world: &mut World) -> Result<(), String> {
    let named: Vec<EntityId> = world
        .store
        .of_kind("creature")
        .filter(|e| mind::name(world, e.id).is_some())
        .map(|e| e.id)
        .collect();
    let now = world.now();
    // A want outlives a name only in the record: a creature that lost its name still
    // showed a story want in `observe`, and a story to it was refused ("no name to
    // listen with"). Cleared here, so what is wanted is wanted by someone who can hear.
    let nameless_wanting: Vec<EntityId> = world
        .store
        .of_kind("creature")
        .filter(|e| mind::name(world, e.id).is_none())
        .filter(|e| of(world, e.id).is_some_and(|er| er.story.is_some() || er.word.is_some()))
        .map(|e| e.id)
        .collect();
    for c in nameless_wanting {
        clear(world, c).map_err(|e| e.to_string())?;
    }
    // Stories.
    for &c in &named {
        let current = of(world, c);
        let stale = current.as_ref().is_some_and(|e| {
            e.story.is_some()
                && rotatable(&e.story_by)
                && now.0
                    >= if e.story_until > 0 {
                        e.story_until
                    } else {
                        e.story_at + ROTATION_MS
                    }
        });
        if current.as_ref().is_some_and(|e| e.story.is_some()) && !stale {
            continue;
        }
        let epoch = (now.0 / ROTATION_MS) as usize;
        let want = next_story(
            world,
            c,
            now,
            epoch,
            current.as_ref().and_then(|e| e.story.clone()),
        );
        let by = if stale { "the rotation" } else { "forgetting" };
        set_story(world, c, &want, by).map_err(|e| e.to_string())?;
    }
    // A word for a creature that is gone, or has lost its name, is no errand: the
    // want turns now, not after hours (Hesper wanted word carried to a Wren that had
    // forgotten its name for five hours, and the dead want came back with its own
    // name). Operator-set words stand; the world's own are dropped.
    for &c in &named {
        let dead = of(world, c).is_some_and(|e| {
            e.word.is_some()
                && rotatable(&e.word_by)
                && e.word_to
                    .as_deref()
                    // Watch 41: nor is a word for one of the Kept House that is away
                    // on the road for the day (a go-between carried Quillon's word to
                    // a Pettifer no door led to, and the Docent sent it to the kitchen).
                    .is_some_and(|to| match mind::find_named(world, to) {
                        None => true,
                        Some((_, r)) => {
                            r.is_some() && r == super::rooms::room_by_key(world, super::kept::ROAD)
                        }
                    })
        });
        if dead {
            clear_word(world, c).map_err(|e| e.to_string())?;
            let _ = world.note(
                Actor::Driver,
                TURNED,
                json!({"creature": c.0, "name": mind::name(world, c), "why": "the one it named is gone"}),
            );
        }
    }
    // One word in the air.
    let any_word = named
        .iter()
        .any(|&c| of(world, c).is_some_and(|e| e.word.is_some()));
    if !any_word && named.len() >= 2 {
        let epoch = (now.0 / ROTATION_MS) as usize;
        // A sender and a receiver in different rooms, so the word is carried somewhere.
        let rooms: Vec<(EntityId, Option<EntityId>)> = named
            .iter()
            .map(|&c| (c, world.store.entity(c).and_then(|e| e.parent)))
            // (Nor is a word sent to, or from, a room on no sign.)
            .filter(|(_, r)| !r.is_some_and(|r| super::plain_bool(world, r, super::ROOM, "hidden")))
            .collect();
        let mut pairs: Vec<(EntityId, EntityId)> = Vec::new();
        for (a, ra) in &rooms {
            for (b, rb) in &rooms {
                if a != b && ra != rb {
                    pairs.push((*a, *b));
                }
            }
        }
        if !pairs.is_empty() {
            // Not the pair whose word was carried within the hour: a visitor who
            // closed a chain found the same errand issued again at once.
            let cutoff = now.0 - 3_600_000;
            let recent: Vec<(String, String)> = super::lately::events(world, DONE)
                .iter()
                .filter(|ev| ev.kind == DONE && ev.at.0 >= cutoff && ev.payload["errand"] == "word")
                .filter_map(|ev| {
                    Some((
                        ev.payload["name"].as_str()?.to_lowercase(),
                        ev.payload["to"].as_str()?.to_lowercase(),
                    ))
                })
                .collect();
            let fresh = |&(a, b): &(EntityId, EntityId)| {
                let an = mind::name(world, a).unwrap_or_default().to_lowercase();
                let bn = mind::name(world, b).unwrap_or_default().to_lowercase();
                !recent
                    .iter()
                    .any(|(x, y)| (x == &an && y == &bn) || (x == &bn && y == &an))
            };
            let start = epoch % pairs.len();
            let (from, to) = (0..pairs.len())
                .map(|i| pairs[(start + i) % pairs.len()])
                .find(|p| fresh(p))
                .unwrap_or(pairs[start]);
            let phrase = WORDS_IN_THE_AIR[(epoch + from.0 as usize) % WORDS_IN_THE_AIR.len()];
            let to_name = mind::name(world, to).unwrap_or_default();
            set_word(world, from, phrase, &to_name, "the rotation").map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// The next story want for a creature: the story it has most forgotten, else the
/// pool by epoch, never the one it has now.
fn next_story(
    world: &World,
    creature: EntityId,
    now: foxing_time::Timestamp,
    epoch: usize,
    current: Option<String>,
) -> String {
    // Not the current want, and not one answered within the grace: the list is
    // indexed by the hour and the creature, so with the want just cleared it landed
    // on the very story a visitor had told a tick before, "for about 4 hours more".
    let mut avoid: Vec<String> = recent_prevs(world, creature)
        .into_iter()
        .map(|(s, _)| s.to_lowercase())
        .collect();
    if let Some(c) = &current {
        avoid.push(c.to_lowercase());
    }
    if let Some(w) =
        faded_story(world, creature, now).filter(|w| !avoid.contains(&w.to_lowercase()))
    {
        return w;
    }
    let base = epoch + creature.0 as usize;
    for i in 0..FIRST_WANTS.len() {
        let w = FIRST_WANTS[(base + i) % FIRST_WANTS.len()];
        if !avoid.contains(&w.to_lowercase()) {
            return w.to_string();
        }
    }
    FIRST_WANTS[0].to_string()
}

/// Words the rotation sends between creatures.
const WORDS_IN_THE_AIR: &[&str] = &[
    "the fourth door is open",
    "the lanterns are counting again",
    "nothing has crossed the fog since morning",
    "the moon has not moved",
    "the stacks are overdue",
    "someone sat in the parlor and did not write",
    "the tide in the shallows went out and stayed",
    "the orrery is a minute slow",
    "the well has been asked twice today",
    "somebody mended the stile",
    "the kettle in the parlor is warm again",
    "the bog gave back a boot",
    "the ink has frozen in the catalogue",
    "there is a light under the archive door",
    "the orchard dropped one early",
    "the ferry did not come and nobody minded",
    "the mice have moved the lost property",
    "the bell at the postern rang for no one",
    "the fog went round the hill instead of over",
    "the tide table is wrong and the tide knows it",
    "a new door has been cut in the mudroom",
    "the clerk has lost the same form again",
    "the moths are reading over our shoulders",
    "the cistern is singing in the pipes",
];

const FIRST_WANTS: &[&str] = &[
    "a moon that never sets",
    "a door that was left open",
    "something carried a long way and set down",
    "a lantern nobody remembers lighting",
    "a name that was almost forgotten",
    "a room that is still there",
    "a letter that arrived after its writer",
    "fog that learned a word",
    "a stair that goes down further than the hill is tall",
    "a book that was never overdue because it was never lent",
    "the last thing a wisp remembers",
    "a cup of tea still warm in an empty room",
    "a clock that keeps the wrong time on purpose",
    "a visitor who left before they were seen",
    "a bridge that was crossed only once",
    "a key that fits a lock nobody can find",
    "the hour the clocks all agreed",
    "a coat left on a hook for someone else",
    "a river that ran uphill for one night",
    "the bell that rang with nobody at the rope",
    "a window that shows yesterday's weather",
    "a candle that burned down in a locked room",
    "a map with one street too many",
    "the song a kettle makes before it boils",
    "a garden nobody planted",
    "a chair kept empty at a full table",
    "a coin that came back to the hand that spent it",
    "the smell of rain in a house with no roof",
    "a shadow that arrived before its owner",
    "a promise made to a stranger on a train",
    "a boat tied up where the water used to be",
    "the first snow anyone here remembers",
    "a library book returned by someone's grandchild",
    "a well that answered",
    "a photograph of a place that was never built",
    "bread still rising in a cold oven",
    "a dog that waited at the right door",
    "the last page of a diary",
    "a mirror that was turned to the wall",
    "an orchard that fruited in the wrong season",
    "a lighthouse with nothing left to warn",
    "a recipe written down from memory, and wrong",
    "the footsteps overhead in a house with one floor",
    "a gift that was never unwrapped",
    "a field where something was buried and nobody dug",
    "a ladder left leaning against the sky",
];

fn faded_story(world: &World, creature: EntityId, now: foxing_time::Timestamp) -> Option<String> {
    let window = mind::window_of(world, creature)?;
    let mut stories: Vec<(f64, String)> = world
        .store
        .children(window)
        .filter(|e| e.kind == "chunk")
        .filter_map(|e| {
            let source = plain_str(world, e.id, super::CHUNK, "source")?;
            let gist = source.strip_prefix("a story: \"")?.trim_end_matches('"');
            let value = world
                .store
                .read_field(e.id, super::CHUNK, "value", now)
                .ok()?
                .as_f64()?;
            // A story it has only just heard is not yet "mostly forgotten": the want
            // came back for the story told five minutes before. Fresh ones wait.
            let size = super::plain_num(world, e.id, super::CHUNK, "size").unwrap_or(value);
            if size > 0.0 && value / size > 0.6 {
                return None;
            }
            Some((value, gist.trim_end_matches('\u{2026}').to_string()))
        })
        .collect();
    stories.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    // Not a want already answered: the same faded story came back as the next want the
    // moment a visitor told it. What was done for this creature lately is skipped.
    // (R366: for six hours, a rotation and a half; it was two thousand events of
    // every sort, ten minutes of a busy evening.)
    let since = world.now().0 - 6 * 3_600_000;
    let answered: Vec<String> = super::lately::events(world, DONE)
        .iter()
        .filter(|e| e.kind == DONE && e.at.0 >= since && e.payload["creature"] == creature.0)
        .filter_map(|e| e.payload["want"].as_str().map(str::to_lowercase))
        .collect();
    for (_, gist) in stories {
        // The things in the story, not what was done to them: a want "about knight and
        // tried" asked for the wrong half of the sentence.
        let all = keywords(&gist);
        let mut words: Vec<String> = all
            .iter()
            .filter(|w| !(w.ends_with("ed") || w.ends_with("ing") || w.ends_with("ly")))
            .cloned()
            .collect();
        if words.len() < 2 {
            words = all;
        }
        if words.len() < 2 {
            continue;
        }
        // The story's own opening, not a pair of its nouns: "baker's and clock, like
        // the one it has mostly forgotten" read as a join gone wrong. The keywords
        // the retelling must touch come from the opening, as before.
        let mut opening: String = String::new();
        for w in gist.split_whitespace() {
            if opening.chars().count() + w.chars().count() > 56 {
                break;
            }
            if !opening.is_empty() {
                opening.push(' ');
            }
            opening.push_str(w);
        }
        let opening = opening.trim_end_matches([',', ';', ':']).to_string();
        let want = if opening.chars().count() < gist.chars().count() {
            format!("\"{opening}\u{2026}\", like the one it has mostly forgotten")
        } else {
            format!("\"{opening}\", like the one it has mostly forgotten")
        };
        if answered.iter().any(|a| a == &want.to_lowercase()) {
            continue;
        }
        return Some(want);
    }
    None
}

pub fn register(world: &mut World) {
    world.on_tick(Box::new(sweep));
    world.register(
        CommandSpec::new(
            "disremembered.errand",
            "Admin: set what a named creature wants. With a want alone, a story about it; with a second creature's name, a word to carry to that creature. Empty text clears it.",
        )
        .param("creature", ParamType::Entity, true, "a named creature, by its given name")
        .param("want", ParamType::Text, true, "what it wants a story about, or the phrase to carry; empty to clear")
        .param("to", ParamType::Entity, false, "a second named creature: the want is then a word to carry to it")
        .allowed(&[ActorKind::Admin]),
        Box::new(|w: &mut World, _, args: &Args| {
            let who = args.str("creature").unwrap_or_default().trim().to_string();
            let Some((creature, _)) = mind::find_named(w, &who) else {
                return Err(CommandError::precondition(format!("No creature is named {who}.")));
            };
            let want = args
                .str("want")
                .unwrap_or("")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            if want.chars().count() > 200 {
                return Err(CommandError::precondition(
                    "A want is at most 200 characters; look says it in one line.",
                ));
            }
            if want.is_empty() {
                clear(w, creature)?;
                return Ok(Outcome::new(
                    format!("{} wants nothing in particular.", mind::display(w, creature)),
                    json!({"creature": creature.0, "errand": Value::Null}),
                ));
            }
            match args.str("to").map(str::trim).filter(|t| !t.is_empty()) {
                Some(to) => {
                    let Some(to) = mind::find_named(w, to).and_then(|(c, _)| mind::name(w, c)) else {
                        return Err(CommandError::precondition(format!("No creature is named {to}.")));
                    };
                    set_word(w, creature, &want, &to, "the operator")?;
                }
                None => set_story(w, creature, &want, "the operator")?,
            };
            let line = describe(w, creature).unwrap_or_default();
            let e = of(w, creature).unwrap_or_default();
            Ok(Outcome::new(
                line,
                json!({"creature": creature.0, "errand": {"story": e.story, "keywords": e.keywords, "word": e.word, "word_to": e.word_to}}),
            ))
        }),
    );
}

#[cfg(test)]
mod stem_tests {
    use super::{keywords, keywords_all, stem, touches};

    #[test]
    fn a_story_squarely_about_the_want_touches_it_on_stems() {
        let want = keywords("a lantern nobody remembers lighting");
        let told = keywords_all(
            "On Lantern Row there is a seventh hook whose lantern never goes dark. The others light as you pass and forget you behind. This one burns steady, soot thick on the glass, wick trimmed by no hand anyone saw. The Docent once wrote a card for it. The card said only: already lit when I came.",
        );
        assert!(touches(&want, &told), "{want:?}");
        assert!(!touches(
            &want,
            &keywords_all("A hollow stood up in the Shallows and sat down again.")
        ));
        assert_eq!(stem("stories"), "story");
        assert_eq!(stem("lighting"), "light");
        assert_eq!(stem("hangs"), "hang");
        assert_eq!(stem("goes"), "goes");
    }
}

#[cfg(test)]
mod pool_tests {
    use super::{keywords, FIRST_WANTS, RETURN_WORDS, WORDS_IN_THE_AIR};

    #[test]
    fn the_pools_hold_no_want_twice_and_no_word_inside_another() {
        // Every want is about something a story can touch, and no two are the same.
        let mut seen = std::collections::BTreeSet::new();
        for w in FIRST_WANTS {
            assert!(!keywords(w).is_empty(), "{w}");
            assert!(w.chars().count() <= 80, "{w}");
            assert!(seen.insert(w.to_lowercase()), "twice: {w}");
        }
        assert!(FIRST_WANTS.len() >= 40);
        // A carried word is matched by being said: none may sit inside another.
        let words: Vec<&str> = WORDS_IN_THE_AIR
            .iter()
            .chain(RETURN_WORDS)
            .copied()
            .collect();
        for (i, a) in words.iter().enumerate() {
            for (j, b) in words.iter().enumerate() {
                assert!(i == j || !a.contains(b), "\"{b}\" is inside \"{a}\"");
            }
        }
        // The first names: one capitalized word each, none twice, none the Docent's.
        let mut names = std::collections::BTreeSet::new();
        for n in super::mind::NAMES {
            assert!(
                (3..=12).contains(&n.len())
                    && n.chars().next().unwrap().is_ascii_uppercase()
                    && n[1..].chars().all(|c| c.is_ascii_lowercase()),
                "{n}"
            );
            assert!(names.insert(n.to_lowercase()), "twice: {n}");
            assert!(
                !["quire", "perrin", "latch", "docent", "morphos"]
                    .contains(&n.to_lowercase().as_str()),
                "{n}"
            );
        }
        assert_eq!(super::mind::NAMES.len(), 96);
    }
}
