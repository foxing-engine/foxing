//! Memory that moves without a fight.
//!
//! `give <chunk> <citizen>` hands one of your chunks to a citizen standing here: it is
//! theirs now, on its own curve, and the gift is a public event. `story <creature>
//! "<text>"` tells a named creature a story. It keeps the story as a memory of its own,
//! and you come away with one: the first way to earn a chunk here without striking
//! anything. A creature listens to one story an hour from each teller, so stories are
//! a way in, not a mint; a creature without a name does not understand you.

use super::combat::narrate;
use super::speech::SAY;
use super::{internal, me, mind, presence, rooms, Curves};
use crate::world::World;
use foxing_log::Actor;
use foxing_registry::{Args, CommandError, CommandSpec, Outcome, ParamType};
use foxing_store::EntityId;
use serde_json::json;

/// A chunk changed hands: `{from, to, chunk, with, room}`.
pub const GIVEN: &str = "disremembered.given";
/// A story was told and kept: `{from, creature, kind, name, words, earned, kept}`.
pub const STORY: &str = "disremembered.story";

/// A story is at least this many words, and worth up to this many.
pub(crate) const MIN_WORDS: usize = 12;

/// How many different words a story has, as it is paid by.
pub(crate) fn distinct_words(text: &str) -> usize {
    text.split_whitespace()
        .map(|w| {
            w.trim_matches(|c: char| !c.is_alphanumeric())
                .to_lowercase()
        })
        .filter(|w| !w.is_empty())
        .collect::<std::collections::BTreeSet<_>>()
        .len()
}
/// Distinct words at which a story's vividity reaches 0.9 (D6).
pub const VIVID_WORDS: f64 = 200.0;
pub(crate) const MAX_WORDS_PAID: usize = 60;
/// XP per word for the teller; the creature keeps half as much.
pub(crate) const XP_PER_WORD: f64 = 0.3;
const MAX_STORY_CHARS: usize = 1200;
/// One story per teller per creature in this long.
pub const STORY_COOLDOWN_MS: i64 = 60 * 60 * 1000;

/// How many stories a creature turns over in an hour, from anyone: the creature-side
/// cap on a ring of fresh names, each on its own cooldown (approved 2026-11-02).
/// D134 a with b (12-09): it was three, and with the hour true three tellers shut
/// every creature in the world to each other in fourteen minutes (Watch 69). What
/// refuses a teller now is that teller's own hour with the creature, a double and
/// a plain; six from everyone together is the bound on a crowd, which three
/// tellers telling all they may do not reach before the first of their hours turns.
pub const STORIES_AN_HOUR: usize = 6;

/// How many stories `creature` has heard in the hour, from anyone.
/// Every story told in the last day, the oldest first. D132: asked of the last two
/// thousand events of every sort, "within the hour" was within ten minutes on a busy
/// evening and within three hours on a quiet one (`lately`).
pub fn stories(world: &World) -> std::sync::Arc<Vec<std::sync::Arc<foxing_log::Event>>> {
    super::lately::events(world, STORY)
}

/// D184 e (David, 12-21: "d184:b,g"): the six a listener hears in an hour are
/// each teller's own, and not all names' together. (Watch 149: four tellers,
/// fifteen listeners, and every one full by minute 20; three walks to a listener
/// filled on the way.) How many this teller has told it inside the hour.
pub fn heard_from_this_hour(world: &World, creature: EntityId, actor: &str) -> usize {
    let now = world.now();
    stories(world)
        .iter()
        .filter(|e| {
            e.kind == STORY
                && e.payload["creature"] == creature.0
                && e.payload["from"] == actor
                && now.since(e.at).0 < STORY_COOLDOWN_MS
        })
        .count()
}

/// When this teller's sixth-newest story to it is an hour old, in milliseconds.
pub fn room_for_ms(world: &World, creature: EntityId, actor: &str) -> Option<i64> {
    let now = world.now();
    let mut left: Vec<i64> = stories(world)
        .iter()
        .filter(|e| {
            e.kind == STORY && e.payload["creature"] == creature.0 && e.payload["from"] == actor
        })
        .map(|e| STORY_COOLDOWN_MS - now.since(e.at).0)
        .filter(|ms| *ms > 0)
        .collect();
    left.sort_unstable();
    left.get(left.len().saturating_sub(STORIES_AN_HOUR))
        .copied()
}

pub fn heard_this_hour(world: &World, creature: EntityId) -> usize {
    let now = world.now();
    stories(world)
        .iter()
        .filter(|e| {
            e.kind == STORY
                && e.payload["creature"] == creature.0
                && now.since(e.at).0 < STORY_COOLDOWN_MS
        })
        .count()
}

/// Minutes until a creature that is full for the hour takes another story: when the
/// oldest of the hour's stories is an hour old (the Watch of 11-25: every other
/// refusal gave minutes and this one said "until that hour turns").
#[allow(dead_code)]
pub fn room_in(world: &World, creature: EntityId) -> Option<i64> {
    let now = world.now();
    // (Watch 74, two testers at one creature: "nothing until 12:00 UTC (1m)", and
    // at 12:00 "until that hour turns (in 42 minutes)". A creature can hold more
    // than its six in an hour, the story it wants and one that carries its word
    // being heard past the six; the first of them to age out then leaves it full
    // still. There is room when enough have aged out to bring it under six.)
    let mut left: Vec<i64> = stories(world)
        .iter()
        .filter(|e| e.kind == STORY && e.payload["creature"] == creature.0)
        .map(|e| STORY_COOLDOWN_MS - now.since(e.at).0)
        .filter(|ms| *ms > 0)
        .collect();
    left.sort_unstable();
    left.get(left.len().saturating_sub(STORIES_AN_HOUR))
        .map(|ms| (ms + 59_999) / 60_000)
}

/// The same to the millisecond, for the meter's clock: a count of whole minutes
/// turned into a clock time lost up to a minute twice over (Watch 76: one creature
/// read "13:49", "13:47" and "13:48" in three places, and "until 13:49" was a
/// minute early for a teller who came at 13:49:12).
#[allow(dead_code)]
pub fn room_in_ms(world: &World, creature: EntityId) -> Option<i64> {
    let now = world.now();
    let mut left: Vec<i64> = stories(world)
        .iter()
        .filter(|e| e.kind == STORY && e.payload["creature"] == creature.0)
        .map(|e| STORY_COOLDOWN_MS - now.since(e.at).0)
        .filter(|ms| *ms > 0)
        .collect();
    left.sort_unstable();
    left.get(left.len().saturating_sub(STORIES_AN_HOUR))
        .copied()
}

/// How long until `actor`'s hour with `creature` turns: the time left on the newest
/// paid story (none when nothing is on the clock).
pub fn ready_in(world: &World, actor: &str, creature: EntityId) -> Option<i64> {
    let now = world.now();
    let events = stories(world);
    let mine = events.iter().filter(|e| {
        e.kind == STORY
            && e.payload["from"] == actor
            && e.payload["creature"] == creature.0
            && e.payload["struck"] != true
            && e.payload["early"] != true
            && now.since(e.at).0 < STORY_COOLDOWN_MS
    });
    let short = super::wanted::read_short(world, actor, creature);
    let mut heard: Option<i64> = None;
    let mut misses: Vec<i64> = Vec::new();
    for e in mine {
        let left = STORY_COOLDOWN_MS - now.since(e.at).0;
        if short.iter().any(|t| (e.at.0 - t).abs() <= 2_000) {
            continue;
        }
        if e.payload["missed"] == true {
            misses.push(left);
        } else {
            heard = Some(heard.map_or(left, |h: i64| h.max(left)));
        }
    }
    // R119: the hour spent by two misses turns too, when the older of them falls out
    // of the window (`wants` said "after the hour" of one creature and a countdown of
    // the next in the same list).
    misses.sort_unstable();
    heard.or_else(|| misses.len().checked_sub(2).map(|i| misses[i]))
}

/// Whether `actor` told `creature` a story within the hour: the cooldown. A story
/// that missed the creature's standing want does not spend the hour, once: the
/// reply said why, and the teller may try again (a second miss does).
///
/// R118: the hour runs from the story that opened it. One heard inside it for the
/// word (`struck`) or for the want at plain pay (`early`, D19 b) is left out, so the
/// hour does not slide forward with every telling.
pub fn told_this_hour(world: &World, actor: &str, creature: EntityId) -> bool {
    let now = world.now();
    let short = super::wanted::read_short(world, actor, creature);
    let about = super::wanted::read_about(world, actor, creature);
    let mut misses = 0;
    for e in stories(world).iter().filter(|e| {
        e.kind == STORY
            && e.payload["from"] == actor
            && e.payload["creature"] == creature.0
            && now.since(e.at).0 < STORY_COOLDOWN_MS
    }) {
        if short.iter().any(|t| (e.at.0 - t).abs() <= 2_000) {
            // D139 b: read as close or not close, it did not begin the hour.
            continue;
        }
        if e.payload["struck"] == true || e.payload["early"] == true {
            // A story that struck the word under the others opens the next word: the
            // ladder is three, and an hour between rungs put the top out of a visit.
            continue;
        } else if e.payload["missed"] == true && !about.iter().any(|t| (e.at.0 - t).abs() <= 2_000)
        {
            misses += 1;
        } else {
            // (D209 a: and one that missed the words and was read as the story
            // it wanted began the hour as any wanted story does.)
            return true;
        }
    }
    misses >= 2
}

/// How long until `told_this_hour` stops being true, when it is.
pub fn hour_turns_in(world: &World, actor: &str, creature: EntityId) -> Option<i64> {
    let now = world.now();
    let short = super::wanted::read_short(world, actor, creature);
    let about = super::wanted::read_about(world, actor, creature);
    let mut plain: Option<i64> = None;
    let mut misses: Vec<i64> = Vec::new();
    for e in stories(world).iter().filter(|e| {
        e.kind == STORY
            && e.payload["from"] == actor
            && e.payload["creature"] == creature.0
            && now.since(e.at).0 < STORY_COOLDOWN_MS
    }) {
        let left = STORY_COOLDOWN_MS - now.since(e.at).0;
        if short.iter().any(|t| (e.at.0 - t).abs() <= 2_000)
            || e.payload["struck"] == true
            || e.payload["early"] == true
        {
            continue;
        } else if e.payload["missed"] == true && !about.iter().any(|t| (e.at.0 - t).abs() <= 2_000)
        {
            misses.push(left);
        } else {
            plain = Some(plain.map_or(left, |p| p.max(left)));
        }
    }
    // Two misses close the hour; it opens when all but one have aged out.
    misses.sort_unstable_by(|a, b| b.cmp(a));
    [plain, misses.get(1).copied()].into_iter().flatten().max()
}

/// Whether `actor` has already been heard by `creature` inside this hour for the
/// story it wanted, at plain pay (D19 b): once an hour, or the want is a farm (D24).
pub fn heard_early_this_hour(world: &World, actor: &str, creature: EntityId) -> bool {
    let now = world.now();
    stories(world).iter().any(|e| {
        e.kind == STORY
            && e.payload["from"] == actor
            && e.payload["creature"] == creature.0
            && e.payload["early"] == true
            && now.since(e.at).0 < STORY_COOLDOWN_MS
    })
}

/// D132 a (David, 12-09): the one meter. What the story a creature wants would be
/// paid to this teller if it were told now, and until when: said in the same words
/// wherever a creature is (`wants`, its room, the card, `waiting`, a dry run, and the
/// page's sheets), and read off the same four questions the telling itself asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Meter {
    /// Its hour with this teller is open: the wanted story pays double.
    Double,
    /// Inside its hour with this teller: the wanted story is heard once more, at
    /// plain pay; double again after `ms`.
    Plain(i64),
    /// Inside its hour, and the one at plain pay is told: nothing for `ms`.
    Nothing(i64),
    /// It has heard its stories for the hour, from all its tellers together, and
    /// this teller is not inside an hour of its own with it: nothing for `ms`.
    Full(i64),
}

/// The meter for `actor` and `creature`, as the world stands.
pub fn meter(world: &World, actor: &str, creature: EntityId) -> Meter {
    let within = told_this_hour(world, actor, creature)
        && !super::meaning::free_follow_up(world, actor, creature);
    if within {
        let ms = hour_turns_in(world, actor, creature).unwrap_or(STORY_COOLDOWN_MS);
        if heard_early_this_hour(world, actor, creature) {
            Meter::Nothing(ms)
        } else {
            Meter::Plain(ms)
        }
    } else if heard_from_this_hour(world, creature, actor) >= STORIES_AN_HOUR {
        Meter::Full(room_for_ms(world, creature, actor).unwrap_or(STORY_COOLDOWN_MS))
    } else {
        Meter::Double
    }
}

/// Why a meter reads double a minute after a story was paid: the first was weighed
/// free against what the creature keeps and found short, and the next is heard now.
/// (Watch 69, the gate: "Pettifer's meter read 'from you: double' 40 seconds after
/// my first story… Wimble, in the same state, read 'plain, once'. Nothing says why
/// they differ.")
/// (Watches 107 to 111, six seats: a wanted story quoted "double: 3 to 17" paid 1.0,
/// "it has heard one much like it in its hour; this one pays half", said after: two
/// names had told the one want in the want's own words.) What it has heard this
/// hour, said beside the quote.
pub fn heard_said(world: &World, creature: EntityId) -> String {
    match heard_this_hour(world, creature) {
        0 => String::new(),
        n => format!(
            "; it has heard {n} this hour, and a story sharing two words in three with one of them pays half of that, so tell it in words of your own"
        ),
    }
}

pub fn double_why(world: &World, actor: &str, creature: EntityId) -> &'static str {
    if told_this_hour(world, actor, creature)
        && super::meaning::free_follow_up(world, actor, creature)
    {
        ", again: it keeps a meaning, your first was weighed free against it and found short, and its hour with you starts with the next"
    } else {
        ""
    }
}

/// When no named creature's want pays `actor` double just now: the first whose
/// meter turns, and in how long. Nothing when one pays double, or none wants.
/// How many named creatures with a want have never heard this name: each would pay
/// double for the story it wants.
pub fn strangers(world: &World, actor: &str) -> usize {
    world
        .store
        .of_kind("creature")
        .filter(|c| super::mind::name(world, c.id).is_some())
        .filter(|c| {
            super::errand::of(world, c.id)
                .and_then(|e| e.story)
                .is_some()
        })
        .filter(|c| {
            !c.parent
                .map_or(true, |r| super::plain_bool(world, r, super::ROOM, "hidden"))
        })
        .filter(|c| super::mind::regard(world, c.id, actor).is_none())
        .count()
}

/// Ocho (Watches 97 to 101, five running: the lull's line never came, because one
/// creature that knows the name, a room or a door away, was always at double). The
/// lull as a name meets it: of the creatures that know it and want a story, at most
/// a third at double. `(how many know it, the names at double, whose hour turns
/// first and in how long)`.
pub fn lull(world: &World, actor: &str) -> Option<(usize, Vec<String>, String, i64)> {
    let mut known = 0usize;
    let mut doubles: Vec<String> = Vec::new();
    let mut first: Option<(String, i64)> = None;
    for c in world.store.of_kind("creature") {
        let Some(n) = super::mind::name(world, c.id) else {
            continue;
        };
        if super::errand::of(world, c.id)
            .and_then(|e| e.story)
            .is_none()
            || c.parent
                .map_or(true, |r| super::plain_bool(world, r, super::ROOM, "hidden"))
            || super::mind::regard(world, c.id, actor).is_none()
        {
            continue;
        }
        known += 1;
        match meter(world, actor, c.id).turns_in() {
            None => doubles.push(n),
            Some(ms) => {
                if first.as_ref().map_or(true, |f| ms < f.1) {
                    first = Some((n, ms));
                }
            }
        }
    }
    let (who, ms) = first?;
    (doubles.is_empty() || (known >= 3 && doubles.len() * 3 <= known))
        .then_some((known, doubles, who, ms))
}

#[allow(dead_code)]
pub fn dry_until(world: &World, actor: &str) -> Option<(String, i64)> {
    let mut first: Option<(String, i64)> = None;
    for c in world.store.of_kind("creature") {
        let Some(n) = super::mind::name(world, c.id) else {
            continue;
        };
        if super::errand::of(world, c.id)
            .and_then(|e| e.story)
            .is_none()
        {
            continue;
        }
        // (One in a room no sign points to is not a story a card can send to.)
        if c.parent
            .map_or(true, |r| super::plain_bool(world, r, super::ROOM, "hidden"))
        {
            continue;
        }
        // Ocho (Watches 97 to 99: the lull's line never came, because some creature
        // across the world that had never heard this name always stood at double).
        // The lull is of those that know the name: a stranger's want is said beside
        // it, as a thing still to do.
        if super::mind::regard(world, c.id, actor).is_none() {
            continue;
        }
        let ms = meter(world, actor, c.id).turns_in()?;
        if first.as_ref().map_or(true, |f| ms < f.1) {
            first = Some((n, ms));
        }
    }
    first
}

/// Whether `actor` has told a named creature a story within the hour.
pub fn a_teller_this_hour(world: &World, actor: &str) -> bool {
    let now = world.now();
    stories(world)
        .iter()
        .rev()
        .take_while(|e| now.since(e.at).0 < STORY_COOLDOWN_MS)
        .any(|e| e.payload["from"] == actor)
}

/// "10:47 UTC" for the minute `ms` from now ends in: a time that stays true while a
/// list is read, where "in 53 minutes" is stale by the time it is acted on.
pub fn clock_in(world: &World, ms: i64) -> String {
    let at = (world.now().0 + ms + 59_999).div_euclid(60_000);
    format!(
        "{:02}:{:02} UTC",
        at.div_euclid(60).rem_euclid(24),
        at.rem_euclid(60)
    )
}

/// What a telling comes to as the world stands: `(a point's part for each different
/// word, how many tellings a wanted story is in all)`. `help meter` works a story
/// out from these, and the meter's range is twelve words to sixty of them.
pub fn telling_now(world: &World) -> (f64, f64) {
    let rate = super::economy::rate(world, "pay");
    let times =
        2.0 * super::mind::scarcity(world).max(1.0) * super::almanac::wants(world).0.max(1.0);
    (0.3 * rate, times)
}

/// D140 a (David, 12-11): the meter carries what its word comes to, for a story
/// of twelve different words to sixty: `(least, most)` in whole points, a wanted
/// story's in all when `wanted`, a telling's alone when not.
pub fn pay_range(world: &World, actor: Option<&str>, wanted: bool) -> (u64, u64) {
    let (lo, hi) = pay_halves(world, actor, wanted);
    (lo.floor() as u64, hi.floor() as u64)
}

/// The same range to the half point under what is paid. (Watch 172, two seats,
/// eleven tellings: "double: 3 in all" paid 3.5. A quote may be under the pay,
/// and half a point under was read as a wrong figure.)
pub fn pay_halves(world: &World, actor: Option<&str>, wanted: bool) -> (f64, f64) {
    let (per, times) = telling_now(world);
    // D143 a: for a name, at the size its level leaves a memory.
    // D143 a and D179 b: for a name, at the size its level leaves a memory, times
    // its rung as a teller.
    let per = per
        * actor.map_or(1.0, |a| {
            super::memory::climb(world, a) * super::memory::tale_rung(world, a)
        });
    let _ = per;
    // D188 c: the figure the name would get: the telling sized (a whole point at
    // the least) and then its rung; a wanted one's rest sized and runged the
    // same, and the wanted one's floor.
    let (raw, _) = telling_now(world);
    let rung = actor.map_or(1.0, |a| super::memory::tale_rung(world, a));
    let size = |face: f64| -> f64 {
        let face = face.round().max(1.0);
        actor.map_or(face, |a| super::memory::sized(world, a, face, false)) * rung
    };
    let one = |words: f64| -> f64 {
        let plain = size(words * raw);
        if wanted {
            // (Watch 162, four seats: "double: 5 to 6 in all" paid 3.5 to 4: the
            // floor of 3 was put on the part paid at once, and the pay puts 2 on
            // the rest.) As it is paid: its own pay at once, the rest never under
            // 2, and 3 in all at the least.
            // (Watches 165 to 167, four seats: "4 in all" paid 1.5 and 2.0: a
            // half was rounded up. The quote is what is paid, or under it.)
            ((plain + size(words * raw * (times - 1.0)).max(WANTED_REST_LEAST)).max(WANTED_LEAST)
                * 2.0)
                .floor()
                / 2.0
        } else {
            // (Watch 183, a teller, twice: "plain, once: 2 XP" paid 1.5: a half
            // was rounded up here as it once was above.) What is paid, or under.
            ((plain * 2.0).floor() / 2.0).max(1.0)
        }
    };
    (one(12.0), one(60.0))
}

/// A half-point figure as it is said: "3", "3.5".
fn half_said(x: f64) -> String {
    if (x - x.floor()).abs() < 1e-9 {
        format!("{x:.0}")
    } else {
        format!("{x:.1}")
    }
}

/// D188 c (David, 12-22): a wanted story to a listener whose hour is open (its
/// meter at double, which is once a listener an hour) pays 3 at the least, as a
/// kill of the name's own size does (D181 b): where the doubling comes at once,
/// 3; where a reading is to come, the telling's own pay at once and 2 at the
/// least with the verdict.
pub const WANTED_LEAST: f64 = 3.0;
pub const WANTED_REST_LEAST: f64 = 2.0;

impl Meter {
    /// How long until this meter reads otherwise; nothing for double, which stands.
    pub fn turns_in(&self) -> Option<i64> {
        match *self {
            Meter::Double => None,
            Meter::Plain(ms) | Meter::Nothing(ms) | Meter::Full(ms) => Some(ms),
        }
    }

    /// "from you: double" / "from you: plain, once, and double again at 10:47 UTC
    /// (53m)" / "from you: nothing until 10:47 UTC (53m)" / "from anyone: nothing
    /// until 10:47 UTC (12m), it has heard its 6 for the hour".
    pub fn said(&self, world: &World, actor: &str) -> String {
        let when = |ms: i64| format!("{} ({}m)", clock_in(world, ms), (ms + 59_999) / 60_000);
        match *self {
            Meter::Double => {
                let (lo, hi) = pay_halves(world, Some(actor), true);
                let (lo, hi) = (half_said(lo), half_said(hi));
                // (Watch 164, every seat: "3 to 3 in all", a range of one number.)
                if lo == hi {
                    format!("from you: double: {lo} XP in all, by its words")
                } else {
                    format!("from you: double: {lo} to {hi} XP in all, by its words")
                }
            }
            Meter::Plain(ms) => {
                // (Watch 197, two seats, fourteen tellings: "plain, once: 2
                // XP", paid 2.5: the plain figure was still cut to a whole
                // point where the double one says the half, since Watch 172.)
                let (lo, hi) = pay_halves(world, Some(actor), false);
                let (lo, hi) = (half_said(lo), half_said(hi));
                if lo == hi {
                    format!("from you: plain, once: {lo} XP, and double again at {}", when(ms))
                } else {
                    format!(
                        "from you: plain, once: {lo} to {hi} XP, and double again at {}",
                        when(ms)
                    )
                }
            }
            Meter::Nothing(ms) => format!("from you: nothing until {}", when(ms)),
            Meter::Full(ms) => format!(
                "from you: nothing until {}, it has heard its {STORIES_AN_HOUR} of you for the hour",
                when(ms)
            ),
        }
    }

    /// For a page: `{state, until}` with `until` a time in the world's milliseconds.
    pub fn json(&self, world: &World, actor: &str) -> serde_json::Value {
        let (state, ms) = match *self {
            Meter::Double => ("double", None),
            Meter::Plain(ms) => ("plain", Some(ms)),
            Meter::Nothing(ms) => ("nothing", Some(ms)),
            Meter::Full(ms) => ("full", Some(ms)),
        };
        let range = match *self {
            Meter::Double => Some(pay_range(world, Some(actor), true)),
            Meter::Plain(_) => Some(pay_range(world, Some(actor), false)),
            _ => None,
        };
        // (Watch 184, a phone, twice: the card "double: 3.5 XP in all" and the
        // writing sheet "double: 3 XP in all" on one screen: the sheet's figure
        // was the whole points under.) To the half point, as the card says it.
        let double = {
            let (lo, hi) = pay_halves(world, Some(actor), true);
            json!([lo, hi])
        };
        json!({"state": state, "until": ms.map(|ms| world.now().0 + ms), "said": self.said(world, actor),
               "lo": range.map(|r| r.0), "hi": range.map(|r| r.1), "double": double})
    }
}

/// What a first story to the Reading Bench pays over its words.
pub const BENCH_WELCOME_XP: f64 = 5.0;
/// The bench heard a name's one story: `{from, room, words, text}`. Public.
pub const BENCH: &str = "disremembered.bench";

/// The names the Reading Bench's listener answers to.
pub fn is_bench(who: &str) -> bool {
    let w = who.trim().trim_start_matches("the ").to_ascii_lowercase();
    matches!(w.as_str(), "bench" | "reading bench" | "listener" | "lamp")
}

/// Whether the bench has heard this name.
pub fn bench_heard(world: &World, citizen: EntityId) -> bool {
    super::plain_bool(world, citizen, super::CITIZEN, "bench")
}

/// C1: a first story, told to nobody with a name. Once a name; it pays as a plain
/// story does, and a little for the telling of a first one.
fn bench_story(
    w: &mut World,
    actor: &str,
    f: &super::Found,
    here: EntityId,
    text: &str,
    curves: &Curves,
) -> Result<Outcome, CommandError> {
    if bench_heard(w, f.citizen) {
        return Err(CommandError::precondition(
            "The bench has heard your one story, and kept the place warm for the next name. The listeners with names take one an hour each: `wants` says who is wanting and where.",
        ));
    }
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() > MAX_STORY_CHARS {
        return Err(CommandError::precondition(format!(
            "That is more than {MAX_STORY_CHARS} characters; the bench is patient, not endless."
        )));
    }
    let distinct = text
        .split_whitespace()
        .map(|w| {
            w.trim_matches(|c: char| !c.is_alphanumeric())
                .to_lowercase()
        })
        .filter(|w| !w.is_empty())
        .collect::<std::collections::BTreeSet<_>>()
        .len();
    if distinct < MIN_WORDS {
        return Err(CommandError::precondition(format!(
            "A story is at least {MIN_WORDS} different words; that was {distinct}. The bench waits; it hears one from each name, about anything."
        )));
    }
    let paid = (distinct.min(MAX_WORDS_PAID) as f64 * XP_PER_WORD + BENCH_WELCOME_XP).round();
    let paid = super::memory::sized_told(w, actor, paid, false);
    super::memory::told(w, actor);
    let earned = super::memory::earn_chunk(
        w,
        actor,
        f.window,
        "a first story, told at the Reading Bench",
        paid,
        0.3,
        curves,
    )?;
    let mut changes = std::collections::BTreeMap::new();
    changes.insert("bench".to_string(), foxing_store::Field::Plain(json!(true)));
    super::bindery::set_fields(
        w,
        Actor::Citizen(actor.to_string()),
        f.citizen,
        super::CITIZEN,
        changes,
    )?;
    w.note(
        Actor::Citizen(actor.to_string()),
        BENCH,
        json!({"from": actor, "room": here.0, "words": distinct, "text": text}),
    )
    .map_err(internal)?;
    for other in super::talk::others_here(w, here, actor) {
        narrate(
            w,
            &other,
            format!("{actor} sits on the bench and tells a story to the lamp. Something listens."),
        );
    }
    Ok(Outcome::new(
        format!(
            "You sit, and tell it to the lamp. Something under the bench listens to the end; it has no name and wants none, and it keeps nothing of yours. You come away with the telling: chunk-{} worth {paid:.0} XP ({distinct} different words, and a little for a first story). The bench hears one from each name. The next listener has a name and keeps what it is told: `wants` says who is wanting and where, and a story about what one wants pays double.",
            earned.0
        ),
        json!({"bench": true, "chunk": earned.0, "xp": paid, "words": distinct}),
    ))
}

pub fn register(world: &mut World, curves: Curves) {
    world.register(
        CommandSpec::new(
            "disremembered.give",
            "Hand one of your chunks, or a thing you carry, to a citizen standing here. A chunk is theirs then, fading on its own curve; a thing goes into their satchel with its past, and the gift is on the record.",
        )
        .param("chunk", ParamType::Entity, true, "a chunk of yours, or a thing you carry (item-12, or its name); it goes to them")
        .param("citizen", ParamType::Entity, true, "a citizen here"),
        Box::new(|w: &mut World, ctx, args: &Args| {
            let f = me(w, ctx)?;
            let here = rooms::room_of(w, f.citizen).ok_or_else(|| internal("citizen has no room"))?;
            let typed = args.str("citizen").unwrap_or("").trim().trim_start_matches("citizen-").to_string();
            let Some(to) = super::canonical_name(w, &typed) else {
                // R71: a creature or the Docent named here is not a receiver; say
                // what is, and how a creature is given to.
                let lower = typed.to_lowercase();
                if lower == "docent" || lower.starts_with("the docent") || lower == "hollis" {
                    return Err(CommandError::precondition(
                        "The Docent takes nothing by the hand. `give` reaches a name at a keyboard or through the gate who stands here; `look` marks each as such. To a creature, `remember <chunk> <creature>` is the giving.",
                    ));
                }
                if let Some(c) = mind::find_here(w, here, &typed) {
                    // The fourth level: a creature gathering a collection takes a
                    // thing by the hand, if it is the kind it wants.
                    let what = args.str("chunk").unwrap_or("").trim().to_string();
                    if !what.starts_with("chunk-") && super::calling::of(w, c).is_some() {
                        let mine = super::craft::satchel(w, &ctx.actor, f.citizen)?;
                        if let Ok(item) = super::craft::resolve_item(w, &what, mine) {
                            if let Some(done) = super::calling::given(w, &ctx.actor, c, item) {
                                return done;
                            }
                        }
                    }
                    return Err(CommandError::precondition(format!(
                        "{} is a creature; `give` reaches a name at a keyboard or through the gate who stands here (`look` marks each). To feed it a memory, `remember <chunk> {typed}`; a creature takes a thing by the hand only when it is gathering that kind (`look` says what one with a calling is about).",
                        mind::display(w, c)
                    )));
                }
                return Err(CommandError::precondition(format!("There is no one called {typed}.")));
            };
            if to == ctx.actor {
                return Err(CommandError::precondition("You give it to yourself. It is where it was."));
            }
            let them = super::find_citizen(w, &to).ok_or_else(|| CommandError::precondition(format!("There is no one called {typed}.")))?;
            if rooms::room_of(w, them.citizen) != Some(here) || !presence::is_here(w, them.citizen) {
                return Err(CommandError::precondition(format!(
                    "{to} is not here. A memory is given hand to hand."
                )));
            }
            // A thing you carry, by id or name: into their satchel, with its past.
            let what = args.str("chunk").unwrap_or("").trim().to_string();
            if !what.starts_with("chunk-") {
                let mine = super::craft::satchel(w, &ctx.actor, f.citizen)?;
                if let Ok(item) = super::craft::resolve_item(w, &what, mine) {
                    if super::places::own_of(w, item).is_some() {
                        return Err(CommandError::precondition(format!(
                            "{} is yours by your figure and is not put down or handed on.",
                            super::called::capital(&super::craft::display(w, item))
                        )));
                    }
                    let theirs = super::craft::satchel(w, &to, them.citizen)?;
                    let name = super::craft::display(w, item);
                    w.record(
                        Actor::Citizen(ctx.actor.clone()),
                        foxing_store::StoreEvent::EntityMoved { id: item, parent: Some(theirs) },
                    )
                    .map_err(internal)?;
                    let where_ = super::plain_str(w, here, super::ROOM, "name").unwrap_or("nowhere").to_string();
                    // R74: a thing that wanted a hand it had not been in.
                    let thanks = super::past::handed(w, &super::Curves::from_env(), &ctx.actor, item, &to)?;
                    super::past::push(w, &ctx.actor, item, json!({"what": "given", "by": ctx.actor, "to": to, "room": where_}))?;
                    let _ = w.note(
                        Actor::Citizen(ctx.actor.clone()),
                        GIVEN,
                        json!({"from": ctx.actor, "to": to, "item": item.0, "name": name, "room": here.0}),
                    );
                    narrate(w, &to, format!("{} hands you {name}: item-{}. It is in your satchel, past and all.", ctx.actor, item.0));
                    w.notice(format!("**{}** gave {name} to **{to}**.", ctx.actor));
                    return Ok(Outcome::new(
                        format!("You hand {name} to {to}; it goes into their satchel with its past. `read` is theirs now too.{}", thanks.map(|t| format!(" {t}")).unwrap_or_default()),
                        json!({"item": item.0, "name": name, "to": to}),
                    ));
                }
            }
            let chunk = super::memory::resolve_chunk(w, ctx, args.str("chunk").unwrap_or(""), &[f.window, f.palace])?;
            let size = w.store.read_field(chunk, super::CHUNK, "value", w.now()).map_err(internal)?.as_f64().unwrap_or(0.0);
            // The Conclave's gift allowance: a day's gifts past it are taxed, the gift
            // thinning faster in the receiver's hands. The chunk that crosses the line is
            // taxed on the part that is over, not the whole (a 32 taxed in full for 7 over
            // read as a rounding bug). The receiver has an allowance too: free names could
            // each give 120 untaxed to one kept name, so the tax falls on what a name
            // *receives* past its day's share as well, whoever gives it.
            let before = super::conclave::given_today(w, &ctx.actor);
            let allowance = super::conclave::statute(w, "gift_allowance");
            let received = super::conclave::received_today(w, &to);
            let receipt = super::conclave::statute(w, "gift_receipt");
            let over_giving = ((before + size - allowance) / size.max(1e-9)).clamp(0.0, 1.0);
            let over_receiving = ((received + size - receipt) / size.max(1e-9)).clamp(0.0, 1.0);
            // A chunk a passing name earned carries the mark, and is taxed in full
            // whoever gives it: the allowance is for what a name earned as itself.
            let marked = super::memory::is_passing_chunk(w, chunk);
            let over = if marked { 1.0 } else { over_giving.max(over_receiving) };
            // D81 c: the statute `gift_fee`: what every gift loses of its half-life in
            // the giving (nothing, by default).
            let fee = super::conclave::statute(w, "gift_fee").clamp(0.0, 0.9);
            let taxed = over > 0.0 || fee > 0.0;
            let (id, source) = mind::move_chunk(w, &ctx.actor, chunk, them.window, Some(to.clone()))?;
            if taxed {
                let keep_full = super::conclave::statute(w, "gift_tax");
                // Keep all of the half-life for the part under the line, `gift_tax` of it
                // for the part over.
                let keep = (1.0 - (1.0 - keep_full) * over) * (1.0 - fee);
                if let Some(foxing_store::Field::Timed(t)) = w.store.entity(id).and_then(|e| e.components.get(super::CHUNK)).and_then(|c| c.fields.get("value")).cloned() {
                    let curve = match t.curve {
                        foxing_time::Curve::Exponential { half_life } => foxing_time::Curve::Exponential { half_life: foxing_time::Duration((half_life.0 as f64 * keep) as i64) },
                        foxing_time::Curve::PowerLaw { scale, exponent } => foxing_time::Curve::PowerLaw { scale: foxing_time::Duration((scale.0 as f64 * keep) as i64), exponent },
                        c => c,
                    };
                    w.record(Actor::Citizen(ctx.actor.clone()), foxing_store::StoreEvent::FieldRecurved { id, component: super::CHUNK.into(), field: "value".into(), curve }).map_err(internal)?;
                }
                w.record(Actor::Citizen(ctx.actor.clone()), foxing_store::StoreEvent::FieldSet { id, component: super::CHUNK.into(), field: "taxed".into(), value: json!((keep * 1000.0).round() / 1000.0) }).map_err(internal)?;
            }
            let _ = w.note(
                Actor::Citizen(ctx.actor.clone()),
                GIVEN,
                json!({"from": ctx.actor, "to": to, "chunk": id.0, "was": chunk.0, "with": source, "room": here.0, "size": size, "taxed": taxed, "over": over, "marked": marked, "given_today": before + size, "received_today": received + size}),
            );
            let tax_line = if marked {
                " It bears a passing name's mark, so the Conclave's gift tax is on all of it: it thins faster than it did.".to_string()
            } else if over_receiving > 0.0 {
                format!(" You have received {:.0} today against a share of {receipt:.0}; the Conclave's gift tax is on it, and it thins faster than it did.", received + size)
            } else if taxed {
                " The Conclave's gift tax is on it: it thins faster than it did.".to_string()
            } else {
                String::new()
            };
            narrate(w, &to, format!("{} gives you the memory of {source}: chunk-{}. It is yours now, and fading as it was.{tax_line}", ctx.actor, id.0));
            w.notice(format!("**{}** gave the memory of {source} to **{to}**.{}", ctx.actor, if taxed { " (taxed)" } else { "" }));
            Ok(Outcome::new(
                format!("You give {to} the memory of {source}. It is theirs now: chunk-{}.{}", id.0,
                    if marked {
                        format!(" It was earned by a passing name and bears the mark; the Conclave's gift tax is on all of it, whatever your allowance, and it thins faster in their hands. You have given {:.0} today of an allowance of {allowance:.0}.", before + size)
                    } else if taxed {
                        // Both tallies, and which one the tax went by: the larger of
                        // the two parts over the line, not their sum.
                        format!(" You have given {:.0} today of an allowance of {allowance:.0}; {to} has received {:.0} of a share of {receipt:.0}. The Conclave's gift tax is on {} of it ({}), and that part thins faster in their hands.",
                            before + size, received + size,
                            if over >= 1.0 { "all".to_string() } else { format!("{:.0}%", over * 100.0) },
                            if over_giving > over_receiving { "by your allowance" } else if over_receiving > over_giving { "by their share" } else { "by both" })
                    } else {
                        format!(" You have given {:.0} of the day's {allowance:.0}; {to} has received {:.0} of a share of {receipt:.0}.", before + size, received + size)
                    }),
                json!({"to": to, "chunk": id.0, "with": source, "size": size, "taxed": taxed, "over": over, "marked": marked, "given_today": before + size, "allowance": allowance, "received_today": received + size, "receipt": receipt}),
            ))
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.story",
            "Tell a named creature here a story, at least [[story.least_words|words]] different words. It keeps the story as a memory of its own, and keeps your words to tell to other named creatures, worn a little each time (`tales` says what the creatures in a room hold), and you come away with one: the way to earn without striking anything. One story an hour per creature, from the story that opened the hour; inside it, the one it wants is still heard once at plain pay (double when the hour turns), and one that carries its hidden word is heard for the word's bonus alone. Some keep a hidden meaning under the want and weigh your story against it too, for a second prize (`help meaning`). A first miss of what it wants spends nothing; a second spends the hour. A creature without a name does not understand you, except in the Reading Rooms over the Archive, where a story is the blow: there it is a telling, of a fight you still remember, naming what you fought, with no hour to wait between tellings and a blow back for each (the card on the Mezzanine says how). And except the echo down the Wishing Well, which takes a story in two voices: one name begins it (`story echo`, eight words or more), another ends it within the hour, and both are paid.",
        )
        .param("creature", ParamType::Entity, true, "a named creature here, or a thing of the Reading Rooms")
        .param("text", ParamType::Text, true, "the story, quoted"),
        Box::new(move |w: &mut World, ctx, args: &Args| {
            let f = me(w, ctx)?;
            let here = rooms::room_of(w, f.citizen).ok_or_else(|| internal("citizen has no room"))?;
            let who = args.str("creature").unwrap_or("").trim().to_string();
            // Watch 51: `next` prints a story line with a blank in it, and the blank,
            // sent as it stood, was told to Tolland as a story.
            if args.str("text").is_some_and(|t| t.contains("<your own words")) {
                return Err(CommandError::precondition(
                    "That is the blank, sent as it stood. Put a story of your own between the quotes, [[story.least_words|words]] words or more, and nothing is spent until you do.",
                ));
            }
            // C1: the Reading Bench at the Postern hears one story from each name,
            // and asks no name of its listener.
            if is_bench(&who) && super::plain_str(w, here, super::ROOM, "key") == Some(rooms::POSTERN) {
                return bench_story(w, &ctx.actor, &f, here, args.str("text").unwrap_or(""), &curves);
            }
            let Some(creature) = mind::find_here(w, here, &who) else {
                if is_bench(&who) {
                    return Err(CommandError::precondition(
                        "The Reading Bench is at the Postern, the world's back gate (`where Postern`); it hears one story from each name. Here a story wants a named creature: `wants` says who is wanting.",
                    ));
                }
                // A teller sent to a creature by name is told where it is.
                let away = mind::find_named(w, &who)
                    .and_then(|(_, room)| room)
                    .and_then(|r| super::plain_str(w, r, super::ROOM, "name").map(str::to_string));
                // (Watch 86, at a keyboard: `story "<the text>" Wimble` answered "There
                // is no The garden nobody planted… here.") A long first thing is the
                // story put where the listener goes.
                if who.split_whitespace().count() >= 5 {
                    return Err(CommandError::precondition(
                        "The listener goes first and the story after it, in quotes: `story Wimble \"<the story>\"`. That line had them the other way about. Nothing is spent and nothing was heard.",
                    ));
                }
                return Err(CommandError::precondition(match away {
                    // (Watches 130 and 132: "(travel \"An Unnamed Digging\")" walked to
                    // another room of that name.) `where` gives the way by its doors.
                    Some(place) => format!("There is no {who} here: {who} is in {place} (`where {who}` gives the way by its doors), and a story is told face to face."),
                    // (Watch 89, the gate: `story echo` a room away from the Well.)
                    None if who.eq_ignore_ascii_case("echo") => "There is no echo here: a story in two voices is begun and ended at the Wishing Well, where the echo is (`where echo` gives the way).".to_string(),
                    None => match mind::near_named(w, &who) {
                        Some(n) => format!("There is no {who} here. Did you mean {n}? (`wants` says which named creatures are where.)"),
                        None => format!("There is no {who} here. `where {who}` finds a kind of creature; `wants` says which named ones are where."),
                    },
                }));
            };
            let display = mind::display(w, creature);
            if let Some(no) = super::shop::refuses(w, creature) {
                return Err(CommandError::precondition(no));
            }
            // The fourth level: on the road with something in hand, it may refuse.
            if let Some(no) = super::calling::busy(w, creature, &ctx.actor) {
                return Err(CommandError::precondition(no));
            }
            // C4: the echo down the Wishing Well takes a story in two voices.
            if super::pairs::is_echo(w, creature) {
                return super::pairs::voice(w, &ctx.actor, creature, args.str("text").unwrap_or(""), &curves);
            }
            // The tapster at the Counting Bar takes a story about money, by the ounce.
            if super::plain_str(w, creature, super::CREATURE, "name") == Some("tapster") {
                return super::exergue::bar_story(w, ctx, creature, args.str("text").unwrap_or(""));
            }
            // C2: a thing of the Reading Rooms is fought by what it is told.
            if mind::name(w, creature).is_none()
                && super::plain_str(w, creature, super::CREATURE, "name").is_some_and(super::reading::is_told)
            {
                // Watch 40: `story proofreader` chose one that was down beside one
                // standing, and three tellings were refused at the blow. Told by its
                // kind, the telling is for one of that kind that stands.
                let creature = if mind::shaken(w, creature) {
                    let kind = super::plain_str(w, creature, super::CREATURE, "name").unwrap_or("").to_string();
                    let asked = who.trim().trim_start_matches("the ").to_lowercase();
                    let here = w.store.entity(creature).and_then(|e| e.parent);
                    let other = here.and_then(|r| {
                        super::combat::creatures_in(w, r)
                            .into_iter()
                            .find(|o| o.0 != creature && o.1 == kind && mind::name(w, o.0).is_none() && !mind::shaken(w, o.0))
                    });
                    match other {
                        Some(o) if asked == kind => o.0,
                        _ => {
                            return Err(CommandError::precondition(format!(
                                "The {} is not itself yet and cannot be told at for {}; nothing is spent, and no word of that telling is counted as heard.",
                                mind::tagged(w, creature),
                                super::combat::human(mind::shaken_for(w, creature).unwrap_or(0))
                            )));
                        }
                    }
                } else {
                    creature
                };
                return super::reading::tell(w, ctx, &f, creature, args.str("text").unwrap_or(""));
            }
            let Some(name) = mind::name(w, creature) else {
                return Ok(Outcome::new(
                    format!("You begin, and the {display} {}. It has no name to listen with.", mind::goes_on(&display)),
                    json!({"creature": creature.0, "kept": false}),
                ));
            };
            let text = args.str("text").unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ");
            // (Watches 82 and 84: a line pasted whole into the quotes was kept as a
            // story, and a creature then wanted "a story about "story Gedder 'A
            // promise was made…"".) A text that opens with the command is not one.
            {
                let low = text.to_lowercase();
                let after = low.trim_start_matches(['\'', '"', '`']);
                let pasted = after.strip_prefix("story ").is_some_and(|rest| {
                    rest.split_once(' ')
                        .is_some_and(|(_, text)| text.starts_with(['\'', '"', '\u{201c}']))
                });
                if pasted {
                    return Err(CommandError::precondition(
                        "That text begins with the command itself (`story <a creature> …`): put the story alone in the quotes. Nothing is spent and nothing was heard."
                    ));
                }
            }
            let words = text.split_whitespace().count();
            // Paid by distinct words: fifty-five "la"s paid as much as a real story once.
            let distinct = distinct_words(&text);
            if distinct < MIN_WORDS {
                // With what it wants, so the next try is the one that pays double: a
                // person tried "move away" and "run" on a wispling and left.
                let wants = super::errand::of(w, creature)
                    .and_then(|e| e.story)
                    .map(|want| format!(" {} wants a story about {want}; [[story.least_words|words]] words on that pays double.", mind::display(w, creature)))
                    .unwrap_or_default();
                return Err(CommandError::precondition(format!(
                    "A story is at least {MIN_WORDS} different words; that was {distinct}.{wants}"
                )));
            }
            // Told in sentences, or not followed: the hour is not spent on a salad.
            if let Some(why) = super::grammar::why_unfollowable(&text) {
                let mut who = display.chars();
                let who = match who.next() {
                    Some(c) => c.to_uppercase().collect::<String>() + who.as_str(),
                    None => String::new(),
                };
                return Err(CommandError::precondition(format!(
                    "{who} cannot follow that: {why}. Tell it again, in sentences; the hour is not spent."
                )));
            }
            if text.chars().count() > MAX_STORY_CHARS {
                return Err(CommandError::precondition(format!(
                    "That is more than {MAX_STORY_CHARS} characters; tell it in parts."
                )));
            }
            // X16: a story this creature already holds a copy of, told again by its
            // first teller (set right) or, its name worn off, by anyone (made theirs).
            // Paid plain, once for each creature and story; no hour is spent on it.
            // A second mending of the same copy mends and goes on as a story does.
            if let Some(r) = super::tales::retold(w, &ctx.actor, creature, &text)? {
                if r.pay {
                    let paid = (super::jitter(w, distinct.min(MAX_WORDS_PAID) as f64 * XP_PER_WORD, 0.8, 1.2)
                        * super::economy::rate(w, "pay"))
                    .round();
                    let source = if r.claimed {
                        format!("telling {name} a story nobody's name was on")
                    } else {
                        format!("setting right the story {name} had of yours")
                    };
                    let paid = super::memory::sized_told(w, &ctx.actor, paid, false);
                    super::memory::told(w, &ctx.actor);
                    let earned = super::memory::earn_chunk(w, &ctx.actor, f.window, &source, paid, 0.5, &curves)?;
                    mind::met(w, creature, &ctx.actor)?;
                    return Ok(Outcome::new(
                        format!(
                            "{} You remember it: chunk-{} worth {paid:.1} XP. (Paid once for this story with {name}; no hour of its listening is spent, and `tales` says what it holds.)",
                            r.line, earned.0
                        ),
                        json!({"creature": creature.0, "name": name, "tale": r.tale, "mended": !r.claimed, "claimed": r.claimed, "earned": earned.0, "paid": paid}),
                    ));
                }
            }
            // D50 (b): a story it already holds whole under your name, told to it
            // again, is kept in place of the old telling for five days more and pays
            // nothing (told once an hour it kept a copy in the world for good and paid
            // each time). The one it wants, one that carries its word, and one a name
            // left a want for are heard as stories are, below.
            // (The one it wants was let through too until 11-25: two of that Watch told
            // a wanted story twice in its hour and were paid for both.)
            if super::tales::holds_whole(w, creature, &ctx.actor, &text)
                && !super::secret::would_strike(w, &ctx.actor, creature, &text)
                && !super::asks::would_meet(w, &ctx.actor, creature, &text)
            {
                super::tales::heard(w, creature, &ctx.actor, &text, 0)?;
                mind::met(w, creature, &ctx.actor)?;
                return Ok(Outcome::new(
                    format!(
                        "{display} has this one of yours already, whole, and keeps this telling in its place for five days more. A story it holds pays once: nothing is paid for telling it again, and no hour of its listening is spent. (`tales` says what it holds; a new story is heard as one.)"
                    ),
                    json!({"creature": creature.0, "name": name, "renewed": true, "paid": 0}),
                ));
            }
            // D13: within its hour with you, a story that carries the word under the
            // others is still heard, paying the bonus alone (the hint once arrived
            // after the hour had closed the only creature).
            // D69 b: after a first story weighed free, the next is heard and weighed
            // though the hour has not turned (Watch 41: the verdict promised it and
            // "takes one an hour" refused it).
            // (Watch 84, the teller: "takes one an hour" under two stories paid
            // inside two minutes, and "the one it wants is heard at plain pay" said of
            // a story that was about the want in other words. The refusal below says
            // the rule as it runs: by the want's own words, once, at plain pay.)
            let within_hour = told_this_hour(w, &ctx.actor, creature) && !super::meaning::free_follow_up(w, &ctx.actor, creature);
            let was_wanted = super::errand::wants_story(w, creature, &text);
            let bonus_only = within_hour && super::secret::would_strike(w, &ctx.actor, creature, &text);
            // D19 (b): the story it wants is heard inside the hour too, at base pay,
            // not double.
            let wanted_early = within_hour && !bonus_only && super::errand::wants_story(w, creature, &text);
            // D24 (lean a): the want is heard early once an hour; a second wanted
            // story inside it waits with the rest.
            if wanted_early && heard_early_this_hour(w, &ctx.actor, creature) {
                return Err(CommandError::precondition(format!(
                    "{name} has heard the story it wanted from you inside this hour already, at plain pay; another waits for the hour to turn, when it pays double. `wants` says when."
                )));
            }
            // D32 a: at the third rung, one guess at the word every three minutes. A
            // story sent sooner is not weighed at all: no strike, no miss, no hint.
            // D40c: a creature full for the hour weighs a guess at its word as one
            // inside the teller's own hour does, and a story that carries the word
            // is heard by it even then (`wants` had promised so).
            let full = heard_from_this_hour(w, creature, &ctx.actor) >= STORIES_AN_HOUR;
            let strikes = super::secret::would_strike(w, &ctx.actor, creature, &text);
            if (within_hour || (full && !strikes)) && !wanted_early && super::secret::would_strike_any(w, &ctx.actor, creature) {
                if let Some(ms) = super::secret::next_guess_in(w, &ctx.actor, creature) {
                    return Err(CommandError::precondition(format!(
                        "{name} weighs one guess at its third and last word from a name every three minutes, and weighed one of yours {}; it will weigh another in {}. That story was not weighed: it is neither a miss nor the word. (The story it wants is still heard, at plain pay.)",
                        if super::secret::GUESS_EVERY_MS - ms < 60_000 { "just now".to_string() } else { format!("{} ago", super::combat::human(super::secret::GUESS_EVERY_MS - ms)) },
                        super::combat::human(ms)
                    )));
                }
            }
            if within_hour && !bonus_only && !wanted_early {
                let word_left = super::secret::would_strike_any(w, &ctx.actor, creature);
                // D20 b: a refused guess is a miss on the record; the hint below
                // has already narrowed by it.
                // D142: only from a name that has asked for its word; a word said
                // in passing is told so and weighed as nothing.
                let hunting = super::secret::hunting(w, &ctx.actor, creature);
                if word_left && hunting {
                    super::secret::declined(w, &ctx.actor, creature, &text)?;
                }
                // R117, and D40c for every rung and source: a story that carried a
                // word its word could be, and was not it, is told so by the word.
                let not_it = if hunting {
                    super::secret::miss_said(w, &ctx.actor, creature, &text)
                } else {
                    super::secret::passing_said(w, &ctx.actor, creature, &text)
                };
                return Err(CommandError::precondition(format!(
                    "{name}'s hour with you has begun{}. {}{not_it}{}",
                    match hour_turns_in(w, &ctx.actor, creature) {
                        Some(ms) => format!(" (it turns in {})", super::combat::human(ms)),
                        None => " (`wants` says when it turns)".to_string(),
                    },
                    if word_left {
                        "Inside it two stories are still heard: one that carries the word under the others, for the bonus alone, and once, at plain pay, one that carries its want's own words (`wants` has them; a story about the want in other words waits for the hour to turn). That one was neither."
                    } else {
                        "Inside it one story is still heard, once, at plain pay: one that carries its want's own words (`wants` has them; a story about the want in other words waits for the hour to turn). That one did not carry them, and its hidden words are yours already."
                    },
                    super::secret::hint(w, &ctx.actor, creature)
                        .filter(|_| word_left)
                        .map(|h| format!(" {h}"))
                        .unwrap_or_default()
                )));
            }
            if full && !bonus_only && !wanted_early && !strikes {
                // D40c: a guess at its word is weighed all the same, and answered.
                let word_left = super::secret::would_strike_any(w, &ctx.actor, creature);
                let hunting = super::secret::hunting(w, &ctx.actor, creature);
                if word_left && hunting {
                    super::secret::declined(w, &ctx.actor, creature, &text)?;
                }
                let not_it = if hunting {
                    super::secret::miss_said(w, &ctx.actor, creature, &text)
                } else {
                    super::secret::passing_said(w, &ctx.actor, creature, &text)
                };
                return Err(CommandError::precondition(format!(
                    "{name} has heard {STORIES_AN_HOUR} stories of yours in its hour and is turning them over; it takes no more from you until the first of them is an hour old{}{} (the {STORIES_AN_HOUR} are your own: another name's stories do not count toward them). Another creature will still listen; `audience` lists them.{not_it}",
                    match room_for_ms(w, creature, &ctx.actor).map(|ms| (ms + 59_999) / 60_000) {
                        Some(m) => format!(" (in {m} minute{})", if m == 1 { "" } else { "s" }),
                        None => String::new(),
                    },
                    if word_left {
                        let n = super::secret::tries(w, &ctx.actor, creature);
                        match n {
                            0 => ", but for one that carries the word under the others: it weighs such a story for the word alone".to_string(),
                            n => format!(", but for one that carries the word under the others, and it weighed that one for it ({n} tr{} of yours at this word so far)", if n == 1 { "y" } else { "ies" }),
                        }
                    } else { String::new() }
                )));
            }
            // The story is said, as itself.
            w.note(
                Actor::Citizen(ctx.actor.clone()),
                SAY,
                json!({"from": ctx.actor, "room": here.0, "to": display, "story": true, "text": text}),
            )
            .map_err(internal)?;
            // The story it wanted is worth double, and the errand is done.
            // Inside the hour (D19 b) the wanted story is heard at plain pay and the
            // want stands: told again when the hour turns, it pays double.
            let wanted = super::errand::wants_story(w, creature, &text) && !wanted_early;
            // D51 c: what it wants now, and whether a model will read the story against it.
            let want_now = super::errand::want_met(w, creature, &text)
                .or_else(|| super::errand::of(w, creature).and_then(|e| e.story));
            let reading = super::wanted::reading(w) && !wanted_early && !bonus_only && want_now.is_some();
            // About a third of an XP a word: the creature's mood is a fifth either way,
            // so no length is the right length to the decimal.
            // A story the creature has heard lately pays less, by halves: each story
            // told to it in the last hour by anyone that shares half its words with
            // this one halves the pay. (A ring of fresh names told one creature the
            // same story six times in a minute, each name on its own cooldown.)
            let (repeats, alike) = heard_lately_with(w, creature, &text);
            let paid = (super::jitter(w, distinct.min(MAX_WORDS_PAID) as f64 * XP_PER_WORD, 0.8, 1.2)
                * super::economy::rate(w, "pay")
                * 0.5f64.powi(repeats as i32))
            .round()
                * if wanted && !reading {
                    // The one it wanted is worth double, and more when names are few.
                    2.0 * super::mind::scarcity(w) * super::almanac::wants(w).0
                } else {
                    1.0
                };
            // D51 c: while a reading will come, the doubling is held for it.
            let held_times = if reading { 2.0 * super::mind::scarcity(w) * super::almanac::wants(w).0 - 1.0 } else { 0.0 };
            let gist = gist(&text);
            // R199: a story heard as the wanted one, at double or at plain pay inside
            // the hour, is not also "not the one it wanted" (the want it met and the
            // want that stands were two, and one reply said both).
            // C7: nor is one that met the want a player left with it (one reply paid
            // a stake and said "Not the one it wanted").
            let met_ask = super::asks::would_meet(w, &ctx.actor, creature, &text);
            let missed = if wanted || wanted_early || met_ask { None } else { super::errand::why_missed(w, creature, &text) };
            // The word under the others: a story that carries it pays the level's bonus.
            let as_wanted = (wanted || wanted_early) && super::secret::wanted_waives(w, creature);
            let over = if as_wanted { None } else { super::secret::overreach_for(w, &ctx.actor, creature, &text, wanted || wanted_early) };
            // R214: what the story carried of the words its word could be, taken
            // before the strike moves the word on.
            let guessed = super::secret::carried_candidates(w, &ctx.actor, creature, &text);
            let struck = super::secret::strike_as(w, &ctx.actor, creature, &text, wanted || wanted_early)?;
            // The grace, said right: the first miss of the hour spends nothing; the
            // second spends it ("once" on both read as a lie, the Watch of 11-07). A
            // story heard for the word spends no hour at all, and is not a miss on the
            // record (R118: "That is the second miss" closed every strike reply).
            let missed = missed.map(|m| {
                if struck.is_some() {
                    return format!("{m} A story that carries the word under the others spends no hour.");
                }
                let prior = stories(w)
                    .iter()
                    .filter(|e| {
                        e.kind == STORY
                            && e.payload["from"] == ctx.actor
                            && e.payload["creature"] == creature.0
                            && e.payload["missed"] == true
                            && e.payload["struck"] != true
                            && w.now().since(e.at).0 < STORY_COOLDOWN_MS
                    })
                    .count();
                // D51 c, Watch 41: "second miss ... closed to you" stood over a story the
                // reading then paid as the wanted one. While a reading is to come, the
                // miss is by its words only, and says so.
                if reading {
                    return format!(
                        "{} It is still thinking about the story itself: if it was about what it wants, in other words than its own, it is paid as the wanted one within a minute or so{}",
                        m.replacen("Not the one it wanted:", "Not the one it wanted by its words:", 1),
                        if prior == 0 { "." } else { "; if not, that is the second miss, and its want is closed to you for the hour." }
                    );
                }
                if prior == 0 {
                    // (Watch 36: read as a promise about the weighing of its meaning, which is another count.)
                    format!(
                        "{m} Its want is still open to you this hour: a first miss does not close it, a second does.{}",
                        // Watch 37: "counted apart" did not say whether THIS story had used the weighing.
                        if super::meaning::kept(w, creature).is_none() {
                            String::new()
                        } else {
                            match super::meaning::wait(w, &ctx.actor, creature) {
                                Some(mins) => format!(" (What it judges against its meaning is counted apart, one story an hour: the next of yours it weighs is in {mins} minute{}; one told sooner is heard as a story only.)", if mins == 1 { "" } else { "s" }),
                                None if super::meaning::first_is_free(w, &ctx.actor, creature) => " (What it judges against its meaning is counted apart, one story an hour; your first story to it is judged free: this is that one, and the next you tell it is judged too.)".to_string(),
                                None => " (What it judges against its meaning is counted apart, one story an hour: this story is the one it weighs now, and the next is weighed in an hour; one told sooner is heard as a story only.)".to_string(),
                            }
                        }
                    )
                } else {
                    format!("{m} That is the second miss of what it wants; its want is closed to you for the hour.")
                }
            });
            let paid = match &struck {
                // Within the hour, the bonus alone (D13): what the word adds, not the pay.
                Some((bonus, _, _)) if bonus_only => (paid * (bonus - 1.0)).round(),
                Some((bonus, _, _)) => paid * bonus,
                None => paid,
            };
            // L2: being known pays. A creature that knew the teller before this story
            // pays a teller of standing more (the Watch of 11-21: "a creature knowing
            // me changed no payout").
            let known = super::bard::known_bonus(w, &ctx.actor, creature);
            // C21: a teller's lute, in the hand: the first story a creature has of
            // this name in a day pays a tenth more.
            let lute = super::craft::carries(w, f.citizen, "lute").is_some() && {
                let now = w.now();
                !stories(w).iter().any(|e| {
                    e.kind == STORY && e.payload["creature"] == creature.0 && e.payload["from"] == ctx.actor.as_str() && now.since(e.at).0 < 86_400_000
                })
            };
            let paid = (paid * known * if lute { 1.1 } else { 1.0 }).round();
            if wanted {
                super::bard::did(w, &ctx.actor, "want");
            }
            if struck.is_some() {
                super::bard::did(w, &ctx.actor, "word");
            }
            let alike_said = if alike.is_empty() {
                String::new()
            } else {
                // The words are kept as stems ("alway, arrived, became again" was said
                // to a teller): how many, not which.
                format!(" ({} of its words over again)", alike.len())
            };
            let heard_line = match repeats {
                0 => String::new(),
                1 => format!(" It has heard one much like it in its hour{alike_said}; this one pays half."),
                n => format!(" It has heard {n} much like it in its hour{alike_said}; this one pays a {} part.", 1u32 << n.min(20)),
            };
            let kind = super::plain_str(w, creature, super::CREATURE, "name").unwrap_or("?").to_string();
            // It keeps the story; you keep the telling.
            let window = mind::window_of(w, creature).ok_or_else(|| internal("a named creature has a window"))?;
            let kept = super::memory::earn_chunk(w, &ctx.actor, window, &format!("a story: \"{gist}\""), paid / 2.0, 0.6, &curves)?;
            // The creature's chunk is its own, not the teller's.
            let kept = mind::disown(w, kept)?;
            // Length buys vividity, never XP (D6, Tyler #11): words past the pay cap
            // raise the telling's vividity from 0.4 toward 0.9 at two hundred distinct
            // words; the word under the others is 0.8 at least.
            let long = ((distinct as f64 - MAX_WORDS_PAID as f64) / (VIVID_WORDS - MAX_WORDS_PAID as f64)).clamp(0.0, 1.0);
            let vivid = (0.4 + 0.5 * long).max(if struck.is_some() { 0.8 } else { 0.0 });
            // D143 a: the teller's part is sized by the teller's level; what the
            // creature keeps, and what is weighed later, go by the story's own worth.
            let face = paid;
            let climb_line = super::memory::climb_note(w, &ctx.actor);
            let paid = super::memory::sized_told(w, &ctx.actor, paid, false);
            // D188 c: the wanted one, at double, is never under 3.
            let paid = if wanted && !reading { paid.max(WANTED_LEAST) } else { paid };
            super::memory::told_as(w, &ctx.actor, "story");
            super::repertoire::last_told(w, &ctx.actor, &text);
            let earned = super::memory::earn_chunk(w, &ctx.actor, f.window, &format!("telling {name} a story"), paid, vivid, &curves)?;
            let level = super::up(mind::level(w, creature));
            mind::met(w, creature, &ctx.actor)?;
            // X16: it keeps the words, to pass on.
            let tale_said = super::tales::heard(w, creature, &ctx.actor, &text, earned.0)?;
            // D33: where its word is a meaning, the story goes to be weighed against
            // it, and the creature says what it made of it a little later.
            let tale_said = if struck.is_none() {
                format!("{tale_said}{}", super::meaning::ask(w, &ctx.actor, creature, &text, face)?)
            } else {
                tale_said
            };
            let _ = w.note(
                Actor::Citizen(ctx.actor.clone()),
                STORY,
                json!({"from": ctx.actor, "creature": creature.0, "kind": kind, "name": name, "words": words, "earned": earned.0, "kept": kept.0, "level": level, "keywords": story_words(&text), "repeats": repeats, "missed": missed.is_some() && struck.is_none(), "struck": struck.is_some(), "early": wanted_early, "wanted": was_wanted}),
            );
            // R74: a carried thing that wanted a story told near it.
            super::past::story_near(w, &curves, &ctx.actor)?;
            // A line of its own, drawn from what it holds beside the new story: four
            // creatures once thanked a teller in exactly the same words.
            let own = super::talk::line_of_its_own(w, creature, kept);
            // David, 11-22: "quiet it during the protection time". A new teller's
            // first stories each ended on a paragraph about a word it had not been
            // told existed. A strike is still said (and paid); a miss is not.
            let quiet = super::combat::sheltered(w, f.citizen);
            let under = match &struck {
                Some((_, word, lvl)) => format!(" You said the word under the others: {word}.{}{}", if *lvl < super::secret::LEVELS { " There is another under that." } else { " There is none under that; you have them all." }, if bonus_only { " It was heard inside your hour with it, for the word; the next from you that carries none waits for the hour." } else { "" }),
                None if quiet => String::new(),
                // D29: too many guesses in one story at the higher rungs.
                None => match over {
                    Some((n, heard)) => format!(
                        " You said {n} of the words my word could be; I hear {} to a story at this rung, so none of them counted.",
                        if heard == 1 { "one".to_string() } else { heard.to_string() }
                    ),
                    // R214: a story heard and not the word says so, every time: two
                    // Watches' tellers could not tell a wrong guess from one unweighed.
                    None => match &guessed {
                        Some(g) if g.is_empty() => " Of my word (I keep one, and a story that says it is paid more): you said none of the words it could be. A longer word of this room, five letters or more, and not a plural.".to_string(),
                        Some(g) if g.len() == 1 => format!(" Of my word (I keep one, and a story that says it is paid more): you said {}, which it could have been, and is not.", super::secret::as_told(&text, g)[0]),
                        Some(g) => format!(" Of my word (I keep one, and a story that says it is paid more): you said {}, which it could have been; it is none of them.", super::secret::as_told(&text, g).join(" and ")),
                        None => String::new(),
                    },
                },
            };
            // D51 c: the story goes to be read against the want; the doubling waits.
            if reading {
                if let Some(want) = &want_now {
                    super::wanted::ask(w, &ctx.actor, creature, want, &text, (face * held_times).round().max(0.0), wanted)?;
                }
            }
            // (Watches 102 and 103: "the story reply is a wall of about 200 words".)
            // What a telling is and how it is weighed is said with a session's first
            // story; after it, the figures and what is new.
            let rules_first = super::combat::first_this_session(w, &ctx.actor, f.citizen, "story_rules_said");
            // The second prize, said at length with the first story and in a clause after.
            let tale_said = match (rules_first, tale_said.find(" A second prize, apart from its want:"), tale_said.find("(`messages` keeps it).")) {
                (false, Some(a), Some(b)) if b > a => format!(
                    "{} It weighs the story against the meaning it keeps too, and says so only if the story is close to it or finds it.{}",
                    &tale_said[..a],
                    &tale_said[b + "(`messages` keeps it).".len()..]
                ),
                _ => tale_said,
            };
            let answer = if wanted && reading && !rules_first {
                format!("I will keep that, and turn it over.{own}{under} I hold {level:.0} now.")
            } else if wanted && reading {
                format!("I will keep that, and turn it over. In a minute or so you will have one of three answers: not close, close, or successful (the last brings the rest of a wanted story's pay). \"{gist}\"{own}{under} I hold {level:.0} now.")
            } else if wanted {
                format!("That is the one I wanted. I will keep that. \"{gist}\"{own}{under} I hold {level:.0} now.")
            } else {
                format!("I will keep that. \"{gist}\"{own}{under} I hold {level:.0} now.")
            };
            super::talk::speak(w, creature, &ctx.actor, &answer)?;
            if wanted {
                super::errand::story_done(w, &ctx.actor, creature, &text)?;
            }
            // C7: and the want a player left with it, if the story is that one.
            let asked = super::asks::story_told(w, &ctx.actor, creature, &text, face)?;
            if let Some(line) = &asked {
                super::combat::narrate(w, &ctx.actor, line.clone());
            }
            // D145 a: told with another name standing by, it pays them both.
            let company_said = match rooms::room_of(w, f.citizen) {
                Some(r) => super::company::told(w, &ctx.actor, r, &display, face)?.unwrap_or_default(),
                None => String::new(),
            };
            mind::check_tier(w, creature)?;
            // A grudge against this teller is settled by a story it kept.
            if let Some(line) = super::calling::settled_by(w, creature, &ctx.actor) {
                super::combat::narrate(w, &ctx.actor, line.trim().to_string());
            }
            // R160: the teller's pay and the creature's keep are two figures.
            let keeps_said = if rules_first {
                format!(
                    "{display} keeps {}, {:.1}, as its own memory of the story.",
                    if (face - paid).abs() < 0.05 { "half as much" } else { "half of the story\u{2019}s worth before it was sized to your level (nothing is taken from your pay)" },
                    face / 2.0
                ) + if repeats == 0 {
                    // (Watches 106 and 107: "a like story paid half, said after". Watch 109, three
                    // seats: R479 said "pays half" here and a name's own near-copy paid nothing,
                    // which is the rule; the sentence was wrong, and is the rule now.)
                    " It holds this one now, for [[tale.kept_days|words]] days: told to it again by you, or one much like it (two words in three the same), pays you nothing; and for an hour a like story from another name pays that name half. And its hour with you has begun: for an hour it hears from you only a story that carries its want's own words or its hidden word, so take a different story to a different creature."
                } else {
                    ""
                }
            } else {
                format!("{display} keeps {:.1} of it.", face / 2.0)
            };
            Ok(Outcome::new(
                // The creature's answer reaches the teller as it reaches the room, a
                // narrator line, so the outcome does not repeat it.
                format!(
                    "You tell {display} a story of {words} words, and it answers.{}{}{heard_line} You remember the telling: chunk-{} worth {paid:.1} XP{}{climb_line}. {keeps_said}{tale_said}{}{}{company_said}",
                    if wanted_early { " It was the story it wanted, heard inside its hour with you at plain pay (once an hour); the want is still open, and a new story about it, in other words than these, pays double when its hour turns (this same story again pays nothing). A story counts as the wanted one by what it is about, meant so or not, and that was this hour's one early hearing." } else if wanted && reading && !rules_first { " It is weighing whether that is the story it wanted: if it is, the rest of the double follows in a minute or so." } else if wanted && reading { " It has the words of the story it wanted; it is thinking about whether that is what your story is about, and if it is, the rest of a wanted story's pay follows within a minute or so (a wanted story is worth double, and half as much again in a season that says so: the rest is what brings it to that)." } else if wanted { " It was the story it wanted, so the memory is worth double." } else { "" },
                    struck.as_ref().map(|(b, _, l)| format!(" It carried the word under the others, the {} of three: {}, and vivid.", ["first", "second", "third"][(*l as usize).clamp(1, 3) - 1], if bonus_only { format!("heard inside its hour with you, so the bonus alone, {paid:.1} XP: {} of what a story pays", match (b * 10.0).round() as i64 { 15 => "half again".to_string(), 20 => "as much again".to_string(), 25 => "one and a half times again".to_string(), _ => format!("{:.1} times", b - 1.0) }) } else { format!("{b:.1} times the pay, {paid:.1} XP") })).unwrap_or_default(),
                    earned.0,
                    if vivid > 0.4 { format!(", vividity {vivid:.2}{}", if long > 0.0 && struck.is_none() { " (length buys vividity, to 0.90 at two hundred words)" } else { "" }) } else { String::new() },
                    missed.as_deref().map(|m| format!(" {m}")).unwrap_or_default(),
                    if known > 1.0 && !rules_first { format!(" (Paid {known:.1} times, for your standing.)") } else if known > 1.0 { format!(" ({display} knew you already, and a creature that knows its teller pays by the teller's standing: {known:.1} times for a {}, the rung `repute` shows you on, and more on the rungs above it.)", super::bard::title(w, &ctx.actor).unwrap_or("teller")) } else { String::new() }
                ) + if lute { " (A tenth more, for the lute in your hand: its first story of yours today.)" } else { "" },
                json!({"creature": creature.0, "name": name, "words": words, "distinct": distinct, "earned": earned.0, "xp": paid, "kept": kept.0, "level": level, "wanted": wanted, "wanted_early": wanted_early, "missed": missed, "repeats": repeats, "struck": struck.as_ref().map(|(b, w, l)| json!({"word": w, "level": l, "bonus": b}))}),
            ))
        }),
    );
}

/// The first sentence of a story, or its first words up to a line's worth, ending on a
/// word: a creature that repeats "memory of a story: \"Once there was a lant…\"" told a
/// visitor nothing. The ellipsis marks a cut, and only a cut.
pub fn gist(text: &str) -> String {
    const LINE: usize = 56;
    let first = text
        .split_inclusive(['.', '!', '?'])
        .next()
        .unwrap_or(text)
        .trim();
    if first.chars().count() <= LINE {
        return first.to_string();
    }
    let mut out = String::new();
    for word in first.split_whitespace() {
        if !out.is_empty() && out.chars().count() + 1 + word.chars().count() > LINE {
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    format!("{}\u{2026}", out.trim_end_matches([',', ';', ':']))
}

/// Words that are in every story and tell none apart: not counted when one story is
/// compared with the next. (A fresh story about the lantern nobody remembers
/// lighting once read as half the last one's on "every", "night" and "though".)
const STORY_FILLER: &[&str] = &[
    "about", "after", "also", "been", "being", "before", "could", "does", "done", "even", "ever",
    "every", "from", "have", "into", "just", "like", "more", "most", "only", "other", "over",
    "said", "same", "says", "some", "still", "such", "than", "that", "their", "them", "then",
    "there", "they", "this", "those", "though", "through", "under", "until", "upon", "very",
    "were", "what", "when", "where", "which", "while", "with", "would", "your",
];

/// The words a story is made of, for telling one from the next: four letters or
/// more, lowercased, plurals trimmed, the filler left out, each once.
pub fn story_words(text: &str) -> Vec<String> {
    let mut v: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric() && c != '\'')
        .map(|w| w.trim_matches('\'').to_lowercase())
        .filter(|w| w.chars().count() >= 4)
        .filter(|w| !STORY_FILLER.contains(&w.as_str()))
        .map(|w| w.trim_end_matches('s').to_string())
        .collect();
    v.sort();
    v.dedup();
    v
}

/// How many stories told to `creature` in the last hour, by anyone, this one is
/// mostly made of: two thirds of its words or more in common, filler aside. Two
/// different answers to the same want share the want's own words (lantern, nobody,
/// remember, lighting) and must not read as one.
pub fn heard_lately(world: &World, creature: foxing_store::EntityId, text: &str) -> usize {
    heard_lately_with(world, creature, text).0
}

/// How many stories much like this one it heard in the hour, and the words the
/// likest shared (R112: said, so the halving is not invisible).
pub fn heard_lately_with(
    world: &World,
    creature: foxing_store::EntityId,
    text: &str,
) -> (usize, Vec<String>) {
    let mine = story_words(text);
    if mine.is_empty() {
        return (0, Vec::new());
    }
    let hour_ago = world.now().0 - STORY_COOLDOWN_MS;
    let mut count = 0;
    let mut best: Vec<String> = Vec::new();
    for e in stories(world)
        .iter()
        .filter(|e| e.kind == STORY && e.at.0 >= hour_ago && e.payload["creature"] == creature.0)
    {
        let theirs: Vec<&str> = e.payload["keywords"]
            .as_array()
            .map(|a| a.iter().filter_map(|v| v.as_str()).collect())
            .unwrap_or_default();
        if theirs.is_empty() {
            continue;
        }
        let shared: Vec<String> = mine
            .iter()
            .filter(|w| theirs.contains(&w.as_str()))
            .cloned()
            .collect();
        if shared.len() * 3 >= mine.len() * 2 {
            count += 1;
            if shared.len() > best.len() {
                best = shared;
            }
        }
    }
    (count, best)
}
