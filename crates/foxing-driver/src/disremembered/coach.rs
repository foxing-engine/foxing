//! What names do, by where they stand: the card's best signal (David, 12-15).
//!
//! "Order by frequency of use, it's our best, most adaptive signal"; and of the
//! card itself: "assume most humans have no idea what they're doing, so it's not
//! weighing two choices, it's give me prescriptive guidance." The plan this is the
//! first piece of: the card's order for a situation is worked out when the world
//! starts, from what names in that situation went on to do; entries are keyed by a
//! hash of what they were made from, so only what changed is made again; and a
//! model re-orders only where no deploy has done so for a day.
//!
//! This piece only counts. After each thing a name sends itself, the verb is counted
//! under the situation the name stood in BEFORE it (the one a card would have been
//! read in), with whether it was the card's own line. A situation is a few bands and
//! no more: the level's band, whole or hurt or in peril, in a fight or not, in a
//! first hour or not, and the district. No name, no room, no words are kept, so the
//! table is the world's to show: it is on the Docent, public, as `coach`.
//!
//! Counted in memory and written down every few minutes: a line a name sends is not
//! one more event in the log for it.

use super::*;
use std::collections::BTreeMap;

/// How often the counts are written down.
const FLUSH_MS: i64 = 5 * 60_000;

/// Where a level falls: under 15, 50, 100, 150, 250, 500, and over.
const BANDS: [f64; 6] = [15.0, 50.0, 100.0, 150.0, 250.0, 500.0];

/// What is counted: the things a name does, not the lists it reads.
const COUNTED: &[&str] = &[
    "attack", "retreat", "rest", "travel", "story", "tell", "say", "flyting", "solve", "read",
    "take", "gather", "craft", "dig", "remember", "shelve", "give", "hold", "describe", "study",
    "wants", "slips", "waiting", "lore", "look", "tutorial", "buy", "sell", "invite", "name",
];

#[derive(Default)]
struct Counts {
    /// situation → verb → (times done, times it was the card's line).
    table: BTreeMap<String, BTreeMap<String, (u64, u64)>>,
    /// name → the situation it stood in after the last thing it sent, and the verb
    /// its card then led with.
    stood: BTreeMap<String, (String, String)>,
    loaded: bool,
    flushed_at: i64,
    dirty: bool,
}

/// The row that says whose doings the table holds (D158 a).
const OF: &str = "_of";

/// D158 a: whether what `name` does is counted: it came by the page, and is not one
/// of a Watch's testers.
fn counted(door: Option<&str>, name: &str) -> bool {
    let tester = {
        let mut c = name.chars();
        matches!(c.next(), Some('G' | 'P'))
            && c.next() == Some('n')
            && c.next().is_some_and(char::is_lowercase)
    };
    door == Some("session") && !tester
}

/// One table for the process: the world is spoken to from many threads, one at a
/// time, and a table to each would have written over the others'. (A test's worlds
/// share it too, which is why what was written down is read once and then only
/// added to.)
static COUNTS: std::sync::Mutex<Option<Counts>> = std::sync::Mutex::new(None);

/// The situation a name stands in, as the table keys it: `2w0y|the Wilds`.
pub fn situation(world: &World, name: &str) -> Option<String> {
    let f = find_citizen(world, name)?;
    let level = memory::level(world, f.window);
    let band = BANDS.iter().filter(|b| level >= **b).count();
    let (hp, max) = (
        combat::hp(world, f.citizen),
        combat::max_hp(world, f.citizen),
    );
    let health = if hp >= max * 0.7 {
        'w'
    } else if hp >= max * 0.3 {
        'h'
    } else {
        'p'
    };
    let fight = u8::from(combat::engaged_with(world, f.citizen).is_some());
    let young = if combat::sheltered(world, f.citizen) {
        'y'
    } else {
        'o'
    };
    let district = rooms::room_of(world, f.citizen)
        .and_then(|r| rooms::district_of(world, r))
        .map_or("nowhere", |d| d.name);
    Some(format!("{band}{health}{fight}{young}|{district}"))
}

/// After a thing a name sent itself: count it under where the name stood before,
/// and note where it stands now for the next.
pub fn sent(world: &mut World, name: &str, verb: &str) {
    // (Not in the suite: its hundreds of worlds would share the one table, and a
    // world written to by another's counts is not the world its test made.)
    if cfg!(test) {
        return;
    }
    // D158 a (David, 12-15): people at the page only. An agent at the gate sends
    // twenty statements a message and is not whom the card is for; and a Watch's own
    // testers (their names begin Gn or Pn) play to a brief, not as a person would.
    if !counted(world.door_of(name), name) {
        return;
    }
    let now = world.now().0;
    let here = situation(world, name);
    // (The line the card last showed this name, as the world keeps it: asked for
    // again here it would be the card's whole reckoning on every line sent.)
    let card = tutorial::state(world, name)["idea_last"]
        .as_str()
        .and_then(|l| l.split_whitespace().next())
        .unwrap_or("")
        .to_string();
    let stored = docent::field(world, "coach");
    let Ok(mut guard) = COUNTS.lock() else {
        return;
    };
    let flush = {
        let c = guard.get_or_insert_with(Counts::default);
        if !c.loaded {
            c.loaded = true;
            c.flushed_at = now;
            // (What was counted before D158 was everyone's, the Watches' testers
            // most of all: a table without the mark of whose it is is not read.)
            if let Some(Value::Object(m)) = stored.filter(|t| t[OF].is_object()) {
                for (k, verbs) in m {
                    if k == OF {
                        continue;
                    }
                    let row = c.table.entry(k).or_default();
                    for (v, n) in verbs.as_object().into_iter().flatten() {
                        row.insert(
                            v.clone(),
                            (n[0].as_u64().unwrap_or(0), n[1].as_u64().unwrap_or(0)),
                        );
                    }
                }
            }
        }
        if COUNTED.contains(&verb) {
            if let Some((was, led)) = c.stood.get(name).cloned() {
                let e = c
                    .table
                    .entry(was)
                    .or_default()
                    .entry(verb.to_string())
                    .or_default();
                e.0 += 1;
                if led == verb {
                    e.1 += 1;
                }
                c.dirty = true;
            }
        }
        match here {
            Some(h) => {
                c.stood.insert(name.to_string(), (h, card));
            }
            None => {
                c.stood.remove(name);
            }
        }
        // (The names kept are those awake of late: the map is small, and is not
        // let grow with every name the world has had.)
        if c.stood.len() > 2_000 {
            c.stood.clear();
        }
        if c.dirty && now - c.flushed_at >= FLUSH_MS {
            c.flushed_at = now;
            c.dirty = false;
            Some(json!(std::iter::once((
                OF.to_string(),
                json!({"page": [1, 0]})
            ))
            .chain(c.table.iter().map(|(k, verbs)| (
                k.clone(),
                json!(verbs
                        .iter()
                        .map(|(v, n)| (v.clone(), json!([n.0, n.1])))
                        .collect::<serde_json::Map<_, _>>())
            )))
            .collect::<serde_json::Map<_, _>>()))
        } else {
            None
        }
    };
    drop(guard);
    if let Some(table) = flush {
        let mut changes = BTreeMap::new();
        changes.insert("coach".to_string(), table);
        let _ = docent::write(world, changes);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_coach_counts_people_at_the_page_and_not_the_gate_or_a_watch() {
        assert!(super::counted(Some("session"), "Maren"));
        assert!(!super::counted(Some("gate"), "Maren"));
        assert!(!super::counted(Some("mcp"), "Maren"));
        assert!(!super::counted(None, "Maren"));
        assert!(!super::counted(Some("session"), "Gnwaxwingk"));
        assert!(!super::counted(Some("session"), "Pnverify"));
        assert!(super::counted(Some("session"), "Gina"));
    }
}
