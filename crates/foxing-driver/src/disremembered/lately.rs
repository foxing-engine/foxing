//! What happened lately, of one sort, kept for as long as the rule that asks about
//! it runs.
//!
//! D132 (David, 12-09). The world asked "has this name told this creature a story
//! within the hour?" of `recent_events(2000)`: the last two thousand events of every
//! sort. On a quiet afternoon that is hours. With four names about it is ten minutes
//! (measured on the live log, 12-09: ten thousand events in fifty-seven minutes), so
//! a creature's hour with a teller turned whenever the world had been busy enough,
//! and no line could say truly when it would: "pays double again in 59m 42s", and
//! double was paid five minutes later; "plain pay now", and it paid double. Four
//! Watches wrote it down as rules a teller could not see. It was one rule and a
//! short memory.
//!
//! This keeps a day of the events of a few sorts, read forward from the log as it
//! grows (a restart reads the day once, at boot), so an hour is an hour however
//! many other things happened in it.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use foxing_log::{Cursor, Event};

use crate::World;

/// How long a thing is kept: a day, which is the longest any rule here asks about.
pub const SPAN_MS: i64 = 86_400_000;

/// Every kept sort together, for a rule that reads several in the order they
/// happened (a creature's word: the stories, the guesses refused, the strikes).
const ALL: &str = "*";

/// The sorts kept: a story told; a holder that came up for a name (D131 a); an
/// errand done for a creature, by which it knows a name; and a creature's word
/// struck or guessed at (R364: the ladder of three words forgot a teller's misses
/// and its hints narrowed by them, twenty busy minutes after they were made).
fn kept(kind: &str) -> bool {
    kind == ALL
        || kind == super::exchange::STORY
        || kind == super::death::CAME_UP
        || kind == super::errand::DONE
        || kind == super::secret::STRUCK
        || kind == super::secret::DECLINED
        // R366: a word carried by a second hand, paid once; a second prize missed,
        // said once; and a named day's thing, left at the door once a day. Each
        // was asked of the last few thousand events, which is twenty minutes of a
        // busy evening: the Long Night's lantern would have been left again and
        // again on the one day it is for.
        || kind == super::errand::CARRIED_TOO
        || kind == super::meaning::WEIGHED
        || kind == super::life::HAPPENED
        // R367, the rest of the audit. Rules with a clock that were asked of the
        // last few thousand events: a hunter's kills this hour (the statute's cap),
        // what a name has given and been given today (the gift caps), a vigil an
        // hour, a memory held five minutes in the minutes. And what the world says
        // it remembers for a day: the deeds and the falls, what was said in a room,
        // a creature invited away, a thing the Docent moved, the counting bar.
        || kind == super::combat::FELLED
        || kind == super::combat::DIED
        || kind == super::exchange::GIVEN
        || kind == super::reading::VIGIL
        || kind == super::stacks::TRICK
        || kind == super::speech::SAY
        || kind == super::building::INVITED
        || kind == super::docent::TIDIED
        || kind == super::exergue::WEIGHED
        // (And the Clocktower's last strike, which `time` said "has not struck
        // yet" of when five thousand things had happened since: under an hour of
        // a busy evening, and it strikes by the hour.)
        || kind == super::economy::CLOCKTOWER
        // C4: a thing for two pays a name once a day, and `deeds` has the pairs.
        || kind == super::pairs::TOGETHER
        // D139 b: a story read short of a want does not begin the hour, and the
        // hour's rule asks which were.
        || kind == super::wanted::READ
}

/// Every kept sort of the last day, in the order they happened.
pub fn all(world: &World) -> Arc<Vec<Arc<Event>>> {
    events(world, ALL)
}

#[derive(Default)]
struct Lately {
    begun: bool,
    after: u64,
    events: VecDeque<Arc<Event>>,
    /// Each sort's events as one shared list, made again only when they change.
    shared: HashMap<&'static str, Arc<Vec<Arc<Event>>>>,
}

/// The events of this sort in the last day, the oldest first.
pub fn events(world: &World, kind: &'static str) -> Arc<Vec<Arc<Event>>> {
    const PAGE: usize = 2_000;
    debug_assert!(kept(kind), "lately keeps no {kind}");
    let since = world.now().0 - SPAN_MS;
    let mut folds = world.folds.lock().unwrap_or_else(|e| e.into_inner());
    let fold = folds
        .entry("lately.day")
        .or_insert_with(|| Box::new(Lately::default()))
        .downcast_mut::<Lately>()
        .expect("one type to a fold's name");
    if !fold.begun {
        fold.after = world.cursor_at(since).after;
        fold.begun = true;
    }
    let head = world
        .log
        .head(&world.id)
        .ok()
        .flatten()
        .map(|s| s.0)
        .unwrap_or(0);
    let mut changed = false;
    let mut aged = false;
    while fold.after < head {
        let page = world
            .log
            .read(&world.id, Cursor { after: fold.after }, PAGE)
            .unwrap_or_default();
        let Some(last) = page.last() else {
            break;
        };
        if last.seq.0 <= fold.after {
            break;
        }
        fold.after = last.seq.0;
        for e in page.into_iter().filter(|e| e.kind != ALL && kept(&e.kind)) {
            // (R367: more sorts are kept, and some are common. A new event unmakes
            // the shared list of its own sort and of all sorts together, not every
            // sort's: a creature's stories are not listed again for each thing said.)
            fold.shared.retain(|k, _| *k != ALL && *k != e.kind);
            fold.events.push_back(Arc::new(e));
            changed = true;
        }
    }
    while fold.events.front().is_some_and(|e| e.at.0 < since) {
        fold.events.pop_front();
        aged = true;
    }
    let _ = changed;
    if aged {
        fold.shared.clear();
    }
    let all = &fold.events;
    Arc::clone(fold.shared.entry(kind).or_insert_with(|| {
        Arc::new(
            all.iter()
                .filter(|e| kind == ALL || e.kind == kind)
                .cloned()
                .collect(),
        )
    }))
}

/// Read the day once, before the first player asks (at boot).
pub fn warm(world: &World) {
    events(world, super::exchange::STORY);
}
