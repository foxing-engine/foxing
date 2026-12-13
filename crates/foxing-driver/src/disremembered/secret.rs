//! The word under the others: a hidden third word each named creature keeps.
//!
//! A named creature wants a story about a thing (the first word) and may want a word
//! carried (the second). Under those it keeps a third word it never says, and a story
//! that happens to carry it pays a bonus and is said back: "You said the word under
//! the others." The word is to be figured out or found, and climbs a ladder like the
//! craft tiers: the first is in the first thing anyone told it (a born creature's is
//! the word that made it); struck, it keeps a second, taken from something it wanted
//! once; struck again, a third, which is around it, in the room it stands in. Each
//! teller strikes a creature's word once; the bonus grows with the level (one and a
//! half, two, two and a half), and the memory of a telling that struck is vivid. The
//! strike is public (`disremembered.word_struck`), word and all, so the next teller
//! must find the next word, not the last.
//!
//! `tell <name> "what is your word?"` gets a hint for the level it is at, never the
//! word. The word lives in the mind under `secret` (operator-visible only).

use super::mind::{self, MIND};
use super::{plain_str, ROOM};
use crate::world::World;
use foxing_log::Actor;
use foxing_registry::CommandError;
use foxing_store::{EntityId, Field};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// A teller struck a creature's hidden word: `{from, creature, name, word, level, bonus}`. Public.
pub const STRUCK: &str = "disremembered.word_struck";
pub const LEVELS: u8 = 3;
/// What a story that carries the word pays, by level, as a factor.
pub const BONUS: [f64; 3] = [1.5, 2.0, 2.5];
/// D29: how many of the words a rung's word could be one story may carry and still
/// strike. The first and second rungs hear three guesses to a story (the first
/// took any number until D57, David 11-24: one story carrying a hint's whole list
/// of seventeen struck it); the third hears one. (Two visitors of 11-10 climbed four ladders in four
/// minutes by putting a whole room's text in a story.)
pub const GUESSES: [usize; 3] = [3, 3, 1];
/// How many misses before a hint narrows to the text, then to the sentence, by rung.
const NARROWS: [(usize, usize); 3] = [(1, 2), (2, 4), (4, 8)];
/// Words of the world, for a creature with nothing of its own to draw on.
const LORE: &[&str] = &[
    "lantern", "tide", "hinge", "moth", "ashes", "salt", "bell", "thread", "hollow", "ember",
    "ledger", "fog", "orchard", "stair", "wick", "river", "dust", "minute", "window", "moon",
];

/// The secret as the world reads it. A word drawn from a want or a first story is
/// kept with the text it was drawn from; one written before that was kept (11-24)
/// whose text has since moved on (a creature's oldest want on record falls off after
/// six: the breaker of 11-24 carried every word of the sentence a hint quoted and
/// struck nothing) is read as drawn afresh from the text the hint would quote.
fn field(world: &World, creature: EntityId) -> Option<Value> {
    let mut v = stored(world, creature)?;
    let from = v["from"].as_str().unwrap_or("").to_string();
    let level = v["level"].as_u64().unwrap_or(1) as u8;
    if level <= 2 && matches!(from.as_str(), "wanted" | "told") && v["text"].as_str().is_none() {
        if let Some(text) = source_now(world, creature, level, &from) {
            let word = v["word"].as_str().unwrap_or("").to_string();
            if !word.is_empty() && !stems_of(&text).contains(&super::errand::stem(&word)) {
                let seed = hash(&format!("{}-{level}", creature.0));
                if let Some(w) = word_of(&text, seed) {
                    v["word"] = json!(w);
                }
            }
            v["text"] = json!(text);
        }
    }
    Some(v)
}

fn stored(world: &World, creature: EntityId) -> Option<Value> {
    world
        .store
        .entity(creature)
        .and_then(|e| e.components.get(MIND))
        .and_then(|c| c.fields.get("secret"))
        .and_then(|f| match f {
            Field::Plain(v) if v.is_object() => Some(v.clone()),
            _ => None,
        })
}

fn hash(s: &str) -> usize {
    s.bytes()
        .fold(7usize, |h, b| h.wrapping_mul(31).wrapping_add(b as usize))
}

/// A content word of `text` picked by `seed`, five letters or more where there is one.
/// The words a text's word is drawn from: its longer keywords, or all of them.
fn candidates(text: &str) -> Vec<String> {
    let words = super::errand::keywords(text);
    let long: Vec<String> = words
        .iter()
        .filter(|w| w.chars().count() >= 5)
        .cloned()
        .collect();
    if long.is_empty() {
        words
    } else {
        long
    }
}

fn word_of(text: &str, seed: usize) -> Option<String> {
    let pool = candidates(text);
    if pool.is_empty() {
        None
    } else {
        Some(pool[seed % pool.len()].clone())
    }
}

fn stems_of(text: &str) -> std::collections::BTreeSet<String> {
    text.split(|c: char| !c.is_alphanumeric() && c != '\'')
        .map(|w| w.trim_matches('\'').to_lowercase())
        .filter(|w| !w.is_empty())
        .map(|w| super::errand::stem(&w))
        .collect()
}

/// D29: a story that carries more of the words the creature's word could be than
/// its rung hears: `(carried, heard)`. Such a story does not strike, whether or not
/// the word was among them.
pub fn overreach(
    world: &World,
    actor: &str,
    creature: EntityId,
    text: &str,
) -> Option<(usize, usize)> {
    overreach_for(world, actor, creature, text, false)
}

/// D52 c (David, 12-05): on the third rung, where one word is heard to a story, a
/// story the creature WANTED may carry up to three of the words its word could be.
pub fn overreach_for(
    world: &World,
    actor: &str,
    creature: EntityId,
    text: &str,
    wanted: bool,
) -> Option<(usize, usize)> {
    let v = field(world, creature)?;
    if v["from"] == "meaning" {
        return None;
    }
    if v["word"].as_str().unwrap_or("").is_empty()
        || v["struck"]
            .as_array()
            .is_some_and(|a| a.iter().any(|s| s == actor))
    {
        return None;
    }
    let level = (v["level"].as_u64().unwrap_or(1) as u8).clamp(1, LEVELS);
    let heard = GUESSES[(level - 1) as usize];
    let heard = if wanted && level == LEVELS {
        heard.max(WANTED_HEARS)
    } else {
        heard
    };
    if heard == usize::MAX {
        return None;
    }
    let from = v["from"].as_str().unwrap_or("");
    let pool: std::collections::BTreeSet<String> = if from == "lore" {
        LORE.iter().map(|w| super::errand::stem(w)).collect()
    } else {
        source_text(
            world,
            creature,
            level,
            if from == "kept" { "room" } else { from },
        )
        .map(|t| {
            candidates(&t)
                .iter()
                .map(|w| super::errand::stem(w))
                .collect()
        })
        .unwrap_or_default()
    };
    let carried = stems_of(text).intersection(&pool).count();
    (carried > heard).then_some((carried, heard))
}

/// R214: the words this creature's word could be that `text` carries, as the pool
/// knows them (stems), for a teller who can still find it. `None` when it has no
/// word for them to find, or no pool to speak of.
/// R245, by David's 1 a: a word is met on its stem ("dusted" is a try at "dust"), as a
/// want is; say the word that was heard as it, so the try is not a puzzle.
pub fn as_told(text: &str, candidates: &[String]) -> Vec<String> {
    let words: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric() && c != '\'')
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect();
    candidates
        .iter()
        .map(|c| {
            if words.iter().any(|w| w == c) {
                return c.clone();
            }
            match words
                .iter()
                .find(|w| super::errand::stem(w) == super::errand::stem(c))
            {
                Some(w) => format!("{c} (your \"{w}\")"),
                None => c.clone(),
            }
        })
        .collect()
}

pub fn carried_candidates(
    world: &World,
    actor: &str,
    creature: EntityId,
    text: &str,
) -> Option<Vec<String>> {
    let v = field(world, creature)?;
    if v["from"] == "meaning" {
        return None;
    }
    if v["word"].as_str().unwrap_or("").is_empty()
        || v["struck"]
            .as_array()
            .is_some_and(|a| a.iter().any(|s| s == actor))
    {
        return None;
    }
    let level = (v["level"].as_u64().unwrap_or(1) as u8).clamp(1, LEVELS);
    let from = v["from"].as_str().unwrap_or("");
    let pool: std::collections::BTreeSet<String> = if from == "lore" {
        LORE.iter().map(|w| super::errand::stem(w)).collect()
    } else {
        source_text(
            world,
            creature,
            level,
            if from == "kept" { "room" } else { from },
        )
        .map(|t| {
            candidates(&t)
                .iter()
                .map(|w| super::errand::stem(w))
                .collect()
        })?
    };
    Some(stems_of(text).intersection(&pool).cloned().collect())
}

/// The third rung's word after it has been found `turn` times: another of the
/// room's words, so the public record of the last strike does not open it.
fn room_word(world: &World, creature: EntityId, turn: usize, not: &str) -> Option<String> {
    let text = world
        .store
        .entity(creature)
        .and_then(|e| e.parent)
        .and_then(|r| plain_str(world, r, ROOM, "description"))?;
    let pool: Vec<String> = candidates(text).into_iter().filter(|w| w != not).collect();
    if pool.is_empty() {
        return None;
    }
    let seed = hash(&format!("{}-{LEVELS}-turn-{turn}", creature.0));
    Some(pool[seed % pool.len()].clone())
}

/// The word for a level: the first thing it was told (or the word that made it), a
/// want it had, the room around it; the world's lore when it has none of those.
fn word_for(world: &World, creature: EntityId, level: u8) -> (String, &'static str) {
    let seed = hash(&format!("{}-{level}", creature.0));
    let from = match level {
        // D7: the first word is from a want the creature had before the teller came
        // (a first-story word was struck four times in ten minutes by whoever had
        // told the story); the first thing it was told waits at the second rung.
        1 => super::errand::wanted_once(world, creature)
            .and_then(|s| word_of(&s, seed))
            .or_else(|| first_told(world, creature, seed)),
        2 => first_told(world, creature, seed).or_else(|| {
            super::errand::of(world, creature)
                .and_then(|e| e.story)
                .and_then(|s| word_of(&s, seed))
        }),
        _ => world
            .store
            .entity(creature)
            .and_then(|e| e.parent)
            .and_then(|r| plain_str(world, r, ROOM, "description"))
            .and_then(|d| word_of(d, seed)),
    };
    match from {
        Some(w) => (
            w,
            match level {
                1 if super::errand::wanted_once(world, creature).is_some() => "wanted",
                1 => "told",
                2 if first_told(world, creature, seed).is_some() => "told",
                2 => "wanted",
                _ => "room",
            },
        ),
        None => (LORE[seed % LORE.len()].to_string(), "lore"),
    }
}

/// The want its word was drawn from, where it was drawn from one: what it says it
/// wanted once, whatever has fallen off its record since.
pub fn wanted_text(world: &World, creature: EntityId) -> Option<String> {
    field(world, creature)
        .filter(|v| v["from"] == "wanted")
        .and_then(|v| v["text"].as_str().map(str::to_string))
}

/// A word for the rung again (the switch thrown back from meanings to words).
pub fn word_again(world: &World, creature: EntityId, level: u8) -> (String, &'static str) {
    word_for(world, creature, level)
}

/// D33: whether what it keeps now is a meaning, weighed and not matched (meaning.rs).
pub fn judged(world: &World, creature: EntityId) -> bool {
    field(world, creature).is_some_and(|v| v["from"] == "meaning")
}

/// The word that made it, or its first story: the thing anyone first told it.
fn first_told(world: &World, creature: EntityId, seed: usize) -> Option<String> {
    {
        {
            // The word that made it, or its first story.
            let window = mind::window_of(world, creature);
            let sources: Vec<String> = window
                .map(|w| {
                    world
                        .store
                        .children(w)
                        .filter(|e| e.kind == "chunk")
                        .filter_map(|e| {
                            plain_str(world, e.id, super::CHUNK, "source").map(str::to_string)
                        })
                        .collect()
                })
                .unwrap_or_default();
            sources
                .iter()
                .find(|s| s.starts_with("the word that made it"))
                .or_else(|| sources.iter().find(|s| s.starts_with("a story")))
                .and_then(|s| {
                    word_of(
                        s.trim_start_matches("the word that made it:")
                            .trim_start_matches("a story:"),
                        seed,
                    )
                })
        }
    }
}

/// The text the level's word was drawn from (R68: the hint narrows to it after a
/// miss): the want it had once, the first thing it was told, the room around it;
/// nothing for a word the world lent.
fn source_text(world: &World, creature: EntityId, level: u8, from: &str) -> Option<String> {
    if level <= 2 && matches!(from, "wanted" | "told") {
        if let Some(t) = stored(world, creature)
            .filter(|v| v["level"].as_u64() == Some(level as u64) && v["from"] == from)
            .and_then(|v| v["text"].as_str().map(str::to_string))
        {
            return Some(t);
        }
    }
    source_now(world, creature, level, from)
}

fn source_now(world: &World, creature: EntityId, level: u8, from: &str) -> Option<String> {
    let told = || {
        let window = mind::window_of(world, creature)?;
        let sources: Vec<String> = world
            .store
            .children(window)
            .filter(|e| e.kind == "chunk")
            .filter_map(|e| plain_str(world, e.id, super::CHUNK, "source").map(str::to_string))
            .collect();
        sources
            .iter()
            .find(|s| s.starts_with("the word that made it"))
            .or_else(|| sources.iter().find(|s| s.starts_with("a story")))
            .map(|s| {
                s.trim_start_matches("the word that made it:")
                    .trim_start_matches("a story:")
                    .trim()
                    .trim_matches('"')
                    .to_string()
            })
    };
    match (level, from) {
        (_, "lore") => None,
        // R269: a want made from a story it half holds is said with a frame of the
        // world's own ("…", like the one it has mostly forgotten), and a word was
        // drawn from the frame ("mostly", Lorrin, 11-24): the quoted words only.
        (1, "wanted") | (2, "wanted") => super::errand::wanted_once(world, creature)
            .or_else(|| super::errand::of(world, creature).and_then(|e| e.story))
            .map(
                |t| match t.split_once("\", like the one it has mostly forgotten") {
                    Some((quoted, _)) => quoted
                        .trim_start_matches('"')
                        .trim_end_matches('\u{2026}')
                        .to_string(),
                    None => t,
                },
            ),
        (1, _) | (2, _) => told(),
        _ => world
            .store
            .entity(creature)
            .and_then(|e| e.parent)
            .and_then(|r| plain_str(world, r, ROOM, "description"))
            .map(str::to_string),
    }
}

/// D20 b: a story refused inside the creature's hour that guessed at the word:
/// `{creature, from, carried}`. It counts as a miss, and the pool words it carried
/// are struck from the pool the hint shows that teller. Private.
pub const DECLINED: &str = "disremembered.word_declined";

/// D32 a: at the third rung a creature weighs one guess at its word from a name
/// every three minutes (David, 11-15: ten was too slow; a tester given forty-three
/// minutes and nothing else to do had eleven weighed guesses and no strike). Guesses
/// inside the hour cost no hour, twenty fit a message, and the live teller of 11-11
/// had three third words in five minutes when there was no wait at all.
pub const GUESS_EVERY_MS: i64 = 3 * 60 * 1000;

/// The rung the creature's word is on (1 when it has none yet).
pub fn level_of(world: &World, creature: EntityId) -> u8 {
    field(world, creature)
        .and_then(|v| v["level"].as_u64())
        .unwrap_or(1) as u8
}

/// D32 a: how long until this creature weighs another guess at its third word from
/// `actor`; `None` when it would weigh one now (or its word is on a lower rung).
pub fn next_guess_in(world: &World, actor: &str, creature: EntityId) -> Option<i64> {
    if level_of(world, creature) < LEVELS || judged(world, creature) {
        return None;
    }
    let now = world.now();
    super::lately::all(world)
        .iter()
        .rev()
        .take_while(|e| now.since(e.at).0 < GUESS_EVERY_MS)
        .find(|e| {
            e.payload["from"] == actor
                && e.payload["creature"] == creature.0
                && (e.kind == DECLINED
                    || (e.kind == super::exchange::STORY
                        && e.payload["wanted"] != true
                        && e.payload["early"] != true))
        })
        .map(|e| GUESS_EVERY_MS - now.since(e.at).0)
        .filter(|ms| *ms > 0)
}

/// A guess as the record keeps it: its words' stems, sorted, so the same story
/// sent again is the same guess.
fn said(text: &str) -> String {
    stems_of(text).into_iter().collect::<Vec<_>>().join(" ")
}

/// D40c (David, 11-16): what a creature says of its word to a story it did not take
/// (inside its hour with the teller, or full for the hour), at every rung and for a
/// word of any source: which of the story's words it could have been. The first rung
/// said so of a story it heard; a refused story said so only of a word the world
/// lent, and a full creature said nothing, so the second word could not be scanned
/// for (the detective of 11-16 struck none in ninety minutes). Empty when the teller
/// has no word of this creature's left to find.
pub fn miss_said(world: &World, actor: &str, creature: EntityId, text: &str) -> String {
    if !would_strike_any(world, actor, creature) {
        return String::new();
    }
    if let Some((n, heard)) = overreach(world, actor, creature, text) {
        return format!(
            " Of its word: that story carried {n} of the words it could be, and it hears {} to a story at this rung, so none of them was weighed.",
            if heard == 1 { "one".to_string() } else { heard.to_string() }
        );
    }
    match carried_candidates(world, actor, creature, text) {
        Some(g) if g.is_empty() => {
            " Of its word (each named creature keeps one, and a story that says it is paid more): that story carried none of the words it could be. A longer word of its room, five letters or more, and not a plural.".to_string()
        }
        Some(g) if g.len() == 1 => format!(
            " Of its word: you said {}, which it could have been, and is not.",
            as_told(text, &g)[0]
        ),
        Some(g) => format!(
            " Of its word: you said {}, which it could have been; it is none of them.",
            as_told(text, &g).join(" and ")
        ),
        None => String::new(),
    }
}

/// D142 (David, 12-12: "passing word should not count as a guess"). Watch 94, the
/// gate: a second story inside Gilder's hour said "lanterns" in passing; it was
/// refused, as any second story is, and "lantern" went on the record as a guess at
/// Gilder's word and a miss; the same with Dunnock and "stairs". A story refused
/// inside the hour is a guess only from a name that has asked this creature for its
/// word since the word was last found: the asking is what makes a teller a guesser.
pub fn hunting(world: &World, actor: &str, creature: EntityId) -> bool {
    let name = super::mind::display(world, creature);
    let events = super::lately::all(world);
    let last_struck = events
        .iter()
        .rposition(|e| e.kind == STRUCK && e.payload["creature"] == creature.0);
    events
        .iter()
        .skip(last_struck.map(|i| i + 1).unwrap_or(0))
        .any(|e| {
            (e.kind == super::speech::SAY
                && e.payload["from"] == actor
                && e.payload["to"].as_str() == Some(name.as_str())
                && e.payload["text"]
                    .as_str()
                    .is_some_and(|t| super::talk::asks_word(&t.to_lowercase())))
                || (e.kind == DECLINED
                    && e.payload["from"] == actor
                    && e.payload["creature"] == creature.0)
        })
}

/// D142: what a refused story is told of a word it said in passing.
pub fn passing_said(world: &World, actor: &str, creature: EntityId, text: &str) -> String {
    if !would_strike_any(world, actor, creature) {
        return String::new();
    }
    match carried_candidates(world, actor, creature, text) {
        Some(g) if !g.is_empty() => format!(
            " (That story said {}, which its word could be. A word said in passing is not weighed as a guess, and nothing is on the record: to try for its word, ask it first, `tell {} \"what is your word?\"`, and a story after that is a guess.)",
            as_told(text, &g).join(" and "),
            super::mind::display(world, creature)
        ),
        _ => String::new(),
    }
}

/// Records a refused in-hour guess (D20 b). The same guess sent again is not a new
/// miss (D32 a): the teller of 11-11 raised a tally from five to eight by resending.
pub fn declined(
    world: &mut World,
    actor: &str,
    creature: EntityId,
    text: &str,
) -> Result<(), CommandError> {
    let carried = carried_of_pool(world, creature, text);
    let said = said(text);
    {
        let events = super::lately::all(world);
        let last_struck = events
            .iter()
            .rposition(|e| e.kind == STRUCK && e.payload["creature"] == creature.0);
        if events
            .iter()
            .skip(last_struck.map(|i| i + 1).unwrap_or(0))
            .any(|e| {
                e.kind == DECLINED
                    && e.payload["from"] == actor
                    && e.payload["creature"] == creature.0
                    && e.payload["said"] == said.as_str()
            })
        {
            return Ok(());
        }
    }
    world
        .note(
            Actor::Citizen(actor.to_string()),
            DECLINED,
            json!({"creature": creature.0, "from": actor, "carried": carried, "said": said}),
        )
        .map_err(|e| CommandError::internal(e.to_string()))?;
    Ok(())
}

/// How many stories `actor` has told this creature since its word was last struck
/// (or ever, at the first rung) that did not carry the word: the misses. A story
/// refused inside the hour counts as one (D20 b).
/// R199: how many of `actor`'s tries at this creature's current word are on the
/// record, for the refusal that weighs one more.
pub fn tries(world: &World, actor: &str, creature: EntityId) -> usize {
    misses(world, actor, creature)
}

fn misses(world: &World, actor: &str, creature: EntityId) -> usize {
    let events = super::lately::all(world);
    let last_struck = events
        .iter()
        .rposition(|e| e.kind == STRUCK && e.payload["creature"] == creature.0);
    events
        .iter()
        .skip(last_struck.map(|i| i + 1).unwrap_or(0))
        .filter(|e| {
            // D32 a: the story it wanted is not a guess at its word, and no miss.
            (e.kind == super::exchange::STORY
                && e.payload["from"] == actor
                && e.payload["creature"] == creature.0
                && e.payload["struck"] != true
                && e.payload["wanted"] != true
                && e.payload["early"] != true)
                || (e.kind == DECLINED
                    && e.payload["from"] == actor
                    && e.payload["creature"] == creature.0)
        })
        .count()
}

/// The pool words `actor` has guessed at this creature since its word was last
/// struck, in refused stories: not it, and struck from the pool the hint shows.
fn tried(world: &World, actor: &str, creature: EntityId) -> Vec<String> {
    let events = super::lately::all(world);
    let last_struck = events
        .iter()
        .rposition(|e| e.kind == STRUCK && e.payload["creature"] == creature.0);
    let mut out: Vec<String> = events
        .iter()
        .skip(last_struck.map(|i| i + 1).unwrap_or(0))
        .filter(|e| {
            e.kind == DECLINED && e.payload["from"] == actor && e.payload["creature"] == creature.0
        })
        .flat_map(|e| {
            e.payload["carried"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|w| w.as_str().map(str::to_string))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

/// The words of the lent pool that `text` carries, when the creature's word is a lent
/// one: said back on a refusal, so a guess from the pool is not a blind one (R117).
pub fn carried_of_pool(world: &World, creature: EntityId, text: &str) -> Vec<String> {
    let Some(v) = field(world, creature) else {
        return Vec::new();
    };
    if v["from"].as_str() != Some("lore") {
        return Vec::new();
    }
    let stems: std::collections::BTreeSet<String> = text
        .split(|c: char| !c.is_alphanumeric() && c != '\'')
        .map(|w| w.trim_matches('\'').to_lowercase())
        .filter(|w| !w.is_empty())
        .map(|w| super::errand::stem(&w))
        .collect();
    LORE.iter()
        .filter(|w| stems.contains(&super::errand::stem(w)))
        .map(|w| w.to_string())
        .collect()
}

/// Whether `text` carries the creature's current word, without recording anything
/// (D13: within the hour, a story that carries it is still heard).
pub fn would_strike(world: &World, actor: &str, creature: EntityId, text: &str) -> bool {
    let Some(v) = field(world, creature) else {
        return false;
    };
    let word = v["word"].as_str().unwrap_or("");
    if word.is_empty()
        || v["from"] == "meaning"
        || v["struck"]
            .as_array()
            .is_some_and(|a| a.iter().any(|s| s == actor))
    {
        return false;
    }
    let stem = super::errand::stem(word);
    overreach(world, actor, creature, text).is_none()
        && text
            .split(|c: char| !c.is_alphanumeric() && c != '\'')
            .map(|w| w.trim_matches('\'').to_lowercase())
            .any(|w| !w.is_empty() && super::errand::stem(&w) == stem)
}

/// Whether `actor` can still strike this creature's current word at all (it has
/// one, and they have not struck it): what makes a hint worth saying.
pub fn would_strike_any(world: &World, actor: &str, creature: EntityId) -> bool {
    field(world, creature).is_some_and(|v| {
        v["from"] != "meaning"
            && !v["word"].as_str().unwrap_or("").is_empty()
            && !v["struck"]
                .as_array()
                .is_some_and(|a| a.iter().any(|s| s == actor))
    })
}

/// The creature's word, its level and who has struck it; set at level one if a named
/// creature has none yet.
pub fn ensure(
    world: &mut World,
    creature: EntityId,
) -> Result<Option<(String, u8, Vec<String>)>, CommandError> {
    if mind::name(world, creature).is_none() {
        return Ok(None);
    }
    if let Some(v) = field(world, creature) {
        if stored(world, creature).as_ref() != Some(&v) {
            let mut changes = BTreeMap::new();
            changes.insert("secret".into(), Field::Plain(v.clone()));
            mind::set_mind_pub(world, Actor::Driver, creature, changes)?;
        }
        let struck = v["struck"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        return Ok(Some((
            v["word"].as_str().unwrap_or("").to_string(),
            v["level"].as_u64().unwrap_or(1) as u8,
            struck,
        )));
    }
    let (word, from) = word_for(world, creature, 1);
    let mut changes = BTreeMap::new();
    changes.insert(
        "secret".into(),
        Field::Plain(json!({"word": word, "level": 1, "struck": [], "from": from, "text": source_now(world, creature, 1, from)})),
    );
    mind::set_mind_pub(world, Actor::Driver, creature, changes)?;
    Ok(Some((word, 1, Vec::new())))
}

/// What the creature says of its word, for the level it is at: a hint, never the word.
pub fn hint(world: &World, actor: &str, creature: EntityId) -> Option<String> {
    mind::name(world, creature)?;
    if let Some(h) = super::meaning::hint(world, actor, creature) {
        return Some(h);
    }
    let (level, struck, from): (u8, Vec<String>, String) = match field(world, creature) {
        Some(v) => (
            v["level"].as_u64().unwrap_or(1) as u8,
            v["struck"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default(),
            v["from"].as_str().unwrap_or("").to_string(),
        ),
        None => (1, Vec::new(), String::new()),
    };
    let name = mind::display(world, creature);
    let born = mind::window_of(world, creature)
        .map(|w| {
            world.store.children(w).any(|e| {
                e.kind == "chunk"
                    && plain_str(world, e.id, super::CHUNK, "source")
                        .is_some_and(|s| s.starts_with("the word that made it"))
            })
        })
        .unwrap_or(false);
    // A word the world lent (nothing of its own to draw on) is hinted as such: a
    // creature holding only "the memory of sitter" once promised a first story it
    // never had.
    let lent = from == "lore";
    let said = match level {
        _ if lent => format!("There is a word under the others, and I do not say it. It is not mine; it is one of this world's own words, the kind the Threshold and the Fogbank are made of{}.{}", if level > 1 { ", the next of three" } else { "" }, if level == 1 { " A story may try three of the words it could be; try more and none of them counts." } else { "" }),
        1 if from == "wanted" => "There is a word under the others, and I do not say it. It was in something I wanted before you came, and have not forgotten; ask me what I wanted once. A story may try three of the words it could be; try more and none of them counts.".to_string(),
        1 if born => "There is a word under the others, and I do not say it. It is the one that made me; whoever carried it knows it, and the record of my birth has it. A story may try three of the words it could be; try more and none of them counts.".to_string(),
        1 => "There is a word under the others, and I do not say it. It was in the first thing anyone told me; ask me to recite the first story. A story may try three of the words it could be; try more and none of them counts.".to_string(),
        2 if from == "told" => "The first was found. The next was in the first thing anyone told me; ask me to recite it. I hear three of its words to a story now; say more of them and I cannot tell which you meant.".to_string(),
        2 => "The first was found. The next is in something I wanted once, and have not forgotten. I hear three of its words to a story now; say more of them and I cannot tell which you meant.".to_string(),
        _ => "The third and last is around me: a word of the room I stand in, as `look` says it. One of the room's words to a story and no more; say two and I cannot tell which you meant. And it moves on each time it is found. I weigh one guess at it from a name every three minutes; a story sent sooner I do not weigh at all.".to_string(),
    };
    // R118: at the top of the ladder the word stays for new tellers; the one who
    // found it is told so, not "Gnatterbell found one before you" to Gnatterbell.
    if struck.iter().any(|s| s == actor) {
        return Some(
            "You found the last; there is none under it. Another name may still say it."
                .to_string(),
        );
    }
    let who = if struck.is_empty() {
        String::new()
    } else {
        format!(" {} found one before you.", struck.join(" and "))
    };
    // R68: after a miss the hint narrows, so one story an hour is not a blind guess:
    // first the text it is in, then the sentence, then that it is one of the longer
    // words there.
    let narrowed = match (
        misses(world, actor, creature),
        source_text(world, creature, level, &from),
    ) {
        (0, _) => String::new(),
        // A lent word has no text to be found in; it narrows by the pool it was
        // lent from, then to five of them (the door's pilots carry lent words, and
        // the Watch of 11-06 found their hint never moved).
        (n, None) if lent => {
            let word = field(world, creature)
                .and_then(|v| v["word"].as_str().map(str::to_string))
                .unwrap_or_default();
            // D20 b: what this teller guessed in refused stories is not it, and is
            // struck from what is shown.
            let not_it: Vec<String> = tried(world, actor, creature)
                .into_iter()
                .filter(|w| *w != word)
                .collect();
            if n == 1 {
                format!(
                    " One try of yours since has not been it, so: it is one of these: {}.",
                    LORE.iter()
                        .copied()
                        .filter(|w| !not_it.iter().any(|t| t == w))
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            } else {
                let seed = hash(&format!("{}-{level}-five", creature.0));
                let mut five: Vec<&str> = LORE
                    .iter()
                    .copied()
                    .filter(|w| *w != word && !not_it.iter().any(|t| t == w))
                    .collect();
                let len = five.len();
                five.rotate_left(seed % len);
                five.truncate(4);
                five.insert(seed % 5, &word);
                format!(
                    " {n} tries of yours since have not been it, so: it is one of these five: {}.",
                    five.join(", ")
                )
            }
        }
        (_, None) => String::new(),
        // D29: the higher rungs narrow later (after two misses and four at the
        // second, four and eight at the third), and the third never quotes the
        // room: `look` has it.
        (n, Some(_)) if n < NARROWS[(level.clamp(1, LEVELS) - 1) as usize].0 => format!(
            " {n} tr{} of yours since {} not been it; I say more after {}.",
            if n == 1 { "y" } else { "ies" },
            if n == 1 { "has" } else { "have" },
            NARROWS[(level.clamp(1, LEVELS) - 1) as usize].0
        ),
        (n, Some(_)) if level >= LEVELS && n < NARROWS[(LEVELS - 1) as usize].1 => format!(
            " {n} tries of yours since have not been it, so: it is one of the longer words of this room, five letters or more; I say which sentence after {}.",
            NARROWS[(LEVELS - 1) as usize].1
        ),
        (n, Some(text)) if n < NARROWS[(level.clamp(1, LEVELS) - 1) as usize].1 => {
            let shown: String = text.chars().take(160).collect();
            format!(
                " {n} tr{} of yours since {} not been it, so: it is in this: \"{shown}{}\"",
                if n == 1 { "y" } else { "ies" },
                if n == 1 { "has" } else { "have" },
                if text.chars().count() > 160 {
                    "…"
                } else {
                    ""
                }
            )
        }
        (n, Some(text)) => {
            let word = field(world, creature)
                .and_then(|v| v["word"].as_str().map(str::to_string))
                .unwrap_or_default();
            let stem = super::errand::stem(&word);
            let sentence = text
                .split_inclusive(['.', '!', '?'])
                .map(str::trim)
                .find(|s| {
                    s.split(|c: char| !c.is_alphanumeric())
                        .any(|w| !w.is_empty() && super::errand::stem(&w.to_lowercase()) == stem)
                })
                .unwrap_or(text.as_str())
                .to_string();
            format!(
                " {n} tries of yours since have not been it, so: it is in this sentence, one of the longer words: \"{sentence}\"",
            )
        }
    };
    let _ = name;
    Some(format!("{said}{who}{narrowed}"))
}

/// Whether `text` carries the creature's word; if so, by `actor` for the first time,
/// the bonus, the word and the level, the strike recorded and the next word set.
#[cfg(test)]
pub fn strike(
    world: &mut World,
    actor: &str,
    creature: EntityId,
    text: &str,
) -> Result<Option<(f64, String, u8)>, CommandError> {
    strike_as(world, actor, creature, text, false)
}

/// R199 (David, 11-18): a story heard as the one the creature wanted is weighed
/// against its word whole, however many of the rung's words it carries, on the rungs
/// drawn from what it wanted or was told (a hint there quotes a sentence, and a story
/// that carried the sentence was turned away for carrying too much of it). The last
/// rung, drawn from the room, keeps its one word to a story (D29).
/// D52 c: how many of the words a wanted story may carry on the third rung.
pub const WANTED_HEARS: usize = 3;

pub fn wanted_waives(world: &World, creature: EntityId) -> bool {
    field(world, creature)
        .is_some_and(|v| matches!(v["from"].as_str(), Some("wanted") | Some("told")))
}

pub fn strike_as(
    world: &mut World,
    actor: &str,
    creature: EntityId,
    text: &str,
    wanted: bool,
) -> Result<Option<(f64, String, u8)>, CommandError> {
    let waived = wanted && wanted_waives(world, creature);
    let Some((word, level, struck)) = ensure(world, creature)? else {
        return Ok(None);
    };
    // D33: a meaning is not found by a word; the story goes to be weighed.
    if super::meaning::settle(world, creature)? {
        return Ok(None);
    }
    if word.is_empty() || struck.iter().any(|s| s == actor) {
        return Ok(None);
    }
    let stem = super::errand::stem(&word);
    let hit = text
        .split(|c: char| !c.is_alphanumeric() && c != '\'')
        .map(|w| w.trim_matches('\'').to_lowercase())
        .any(|w| !w.is_empty() && super::errand::stem(&w) == stem);
    if !hit || (!waived && overreach_for(world, actor, creature, text, wanted).is_some()) {
        return Ok(None);
    }
    let bonus = BONUS[(level.clamp(1, LEVELS) - 1) as usize];
    let mut struck = struck;
    struck.push(actor.to_string());
    let next_level = (level + 1).min(LEVELS);
    // Struck: the next level's word, unless the ladder is climbed, when the word
    // stays and only new tellers may strike it.
    let (next_word, next_from) = if level < LEVELS && super::meaning::on(world) {
        // D33: under the first word, a meaning.
        (
            super::meaning::pick(creature, next_level, 0, "")
                .key
                .to_string(),
            "meaning",
        )
    } else if level < LEVELS {
        word_for(world, creature, next_level)
    } else {
        // D29: the last word moves on when it is found (another of the room's), so
        // the next teller cannot read it off the record of this strike.
        match room_word(world, creature, struck.len(), &word) {
            Some(w) => (w, "room"),
            None => (word.clone(), "kept"),
        }
    };
    let mut changes = BTreeMap::new();
    let next_text = if level < LEVELS {
        source_now(world, creature, next_level, next_from)
    } else {
        None
    };
    changes.insert("secret".into(), Field::Plain(json!({"word": next_word, "level": next_level, "struck": if level < LEVELS { Vec::<String>::new() } else { struck.clone() }, "from": next_from, "text": next_text})));
    mind::set_mind_pub(world, Actor::Driver, creature, changes)?;
    let name = mind::display(world, creature);
    let _ = world.note(
        Actor::Citizen(actor.to_string()),
        STRUCK,
        json!({"from": actor, "creature": creature.0, "name": name, "word": word, "level": level, "bonus": bonus}),
    );
    world.notice(format!(
        "**{actor}** said the word under {name}'s others: *{word}* (level {level})."
    ));
    Ok(Some((bonus, word, level)))
}
