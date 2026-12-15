//! C4, things for two (David, 12-09: "c4:all"). The Watches kept finding that almost
//! nothing in the world asks for two names at once; these are three small things that
//! do, each paying both and each putting the pair on the record:
//!
//! - **The bell** in the Stopped Clocktower hangs on two ropes. One name on a rope
//!   swings it and it does not sound; a second name on the other rope within the
//!   ten minutes rings it (D138 a). `take rope`.
//! - **The gate** in the Hollow Way's east bank has no keyhole. Its two locks stand
//!   on posts at the Picnic That Waited and at the Lookout, each with its key in
//!   it; a key stays turned only while a hand holds it, ten minutes at most. Two
//!   names, one at each, open the gate for a quarter of an hour. `take key`.
//! - **The echo** down the Wishing Well takes a story only in two voices: one name
//!   begins it, another ends it within the hour. `story echo "…"`.
//!
//! Each pays a name once a day, and the doing is on the record however often it is
//! done (`deeds`, and the book chained to the gatepost in the paddock).

use super::{find_citizen, plain_str, Curves, ROOM};
use crate::world::World;
use foxing_log::Actor;
use foxing_registry::{CommandError, Outcome};
use foxing_store::EntityId;
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// A thing for two was done: `{what, by: [first, second], room, room_name, said,
/// paid: [names]}`.
pub const TOGETHER: &str = "disremembered.together";

pub const BELL_ROOM: &str = "clocktower";
pub const KEY_ROOMS: [&str; 2] = ["trail-picnic", "trail-lookout"];
pub const GATE_ROOM: &str = "trail-hollow-way";
pub const PADDOCK: &str = "trail-paddock";
pub const ECHO: &str = "echo";

/// How long one name can hold a rope of the bell: as long as a key (D138 a,
/// David, 12-11; a minute until then, which "measured how fast two people can
/// pass a message", and took two testers of Watch 70 three tries each). The hand
/// holds only while it stands in the room, and the hourhand is what staying costs.
const ROPE_HOLD_MS: i64 = KEY_HOLD_MS;
/// How long a key stays turned under a hand.
// (Watches 103 and 104: the gate was held ten minutes four times and its twin
// never turned; a second name is a walk and a `tell` away, and a gate agent polls.)
pub const KEY_HOLD_MINUTES: i64 = 10;
const KEY_HOLD_MS: i64 = KEY_HOLD_MINUTES * 60_000;
/// How long the gate stands open once both are turned.
const GATE_OPEN_MS: i64 = 15 * 60_000;
/// How long the echo keeps the first half of a story.
const HALF_HOLD_MS: i64 = 3_600_000;
const DAY_MS: i64 = 86_400_000;
/// A half of a story for the echo is at least this many words.
const HALF_WORDS: usize = 8;

pub const BELL_PAY: f64 = 25.0;
pub const GATE_PAY: f64 = 40.0;
pub const ECHO_PAY: f64 = 30.0;
const VIVID: f64 = 0.7;

fn state(world: &World) -> Value {
    super::docent::field(world, "pairs")
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}))
}

fn put(world: &mut World, st: Value) {
    let mut changes = BTreeMap::new();
    changes.insert("pairs".to_string(), st);
    let _ = super::docent::write(world, changes);
}

fn key_of(world: &World, room: EntityId) -> Option<&str> {
    plain_str(world, room, ROOM, "key")
}

fn room_name(world: &World, key: &str) -> String {
    super::rooms::room_by_key(world, key)
        .and_then(|r| plain_str(world, r, ROOM, "name"))
        .unwrap_or("another room")
        .to_string()
}

/// Whether `name` stands in `room` now.
fn stands_in(world: &World, name: &str, room: EntityId) -> bool {
    find_citizen(world, name)
        .and_then(|f| super::rooms::room_of(world, f.citizen))
        .is_some_and(|r| r == room)
}

/// R371: the names on the Trail now, each with the key of the room it stands in,
/// `but` aside. A hand on a thing for two was told to the room it was in and to no
/// other, and of the three only the bell's second can be standing in that room: a
/// key's twin is two rooms off, and a half held by the echo waits an hour for
/// someone to walk up to a well with nothing to say there was anything in it.
fn on_trail(world: &World, but: &[&str]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for def in super::rooms::ROOMS
        .iter()
        .filter(|d| d.key.starts_with("trail-"))
    {
        let Some(room) = super::rooms::room_by_key(world, def.key) else {
            continue;
        };
        for n in super::talk::others_here(world, room, "") {
            if !but.contains(&n.as_str()) {
                out.push((n, def.key.to_string()));
            }
        }
    }
    out
}

/// R371: the names a door away from the bell, with whether its door would let each
/// in as it stands (the Clocktower's asks a level; a name that has been through
/// once is let through after).
fn by_the_tower(world: &World, room: EntityId) -> Vec<(String, bool)> {
    let need = super::rooms::gate_of(world, room).unwrap_or(0.0);
    let key = key_of(world, room).unwrap_or("").to_string();
    let mut out = Vec::new();
    for next in super::rooms::exits_of(world, room).into_values() {
        for n in super::talk::others_here(world, next, "") {
            let may = find_citizen(world, &n).is_some_and(|f| {
                super::memory::level(world, f.window) >= need
                    || super::rooms::gates_passed(world, f.citizen).contains(&key)
            });
            if !out.iter().any(|(o, _): &(String, bool)| *o == n) {
                out.push((n, may));
            }
        }
    }
    out
}

/// (Watch 74, a keeper: "ending Pnknot's echo as a favour paid me nothing: 'It pays
/// a name once a day and has paid you today'. The message said it pays you both.")
/// What a name the echo has paid today is told with the news of a half begun.
fn paid_caveat(world: &World, name: &str, by: &str) -> String {
    if paid_today(world, name, "echo") {
        format!(" (The echo has paid you today: ending this one pays {by} and not you, and goes on the record all the same.)")
    } else {
        String::new()
    }
}

/// R371: what `waiting` says of a half this name left with the echo.
pub fn waiting_said(world: &World, actor: &str) -> Option<String> {
    let st = state(world);
    let (by, left) = held(world, &st["half"], None, HALF_HOLD_MS)?;
    Some(if by == actor {
        // (Watch 78, two testers: `waiting` said "pays you both when one does" of a
        // half whose own telling had said "this one pays whoever ends it and not
        // you". R385 mended this line for another's half and left a name's own.)
        format!(
            "The echo at the Wishing Well holds the first half of a story, yours, for {} more (until {}). It waits for another name to end it there, and pays {}; it will not take the ending from you",
            super::combat::human(left),
            super::exchange::clock_in(world, left),
            if paid_today(world, actor, "echo") {
                "whoever ends it and not you, having paid you today (the telling goes on the record all the same)"
            } else {
                "you both when one does"
            }
        )
    } else {
        // (Watch 70, the returner's one change: "tell a name when another begins
        // a two-name thing, and show it in waiting".)
        // (Watch 76: `waiting` said "pays you both (it has paid you today…)" where
        // the telling of the same half had said "pays Pnredshank and not you".)
        format!(
            "The echo at the Wishing Well holds the first half of a story, {by}'s, for {} more (until {}): walk there (`travel \"The Wishing Well\"`) and end it (`story echo \"…\"`, {HALF_WORDS} words or more) and it pays {}",
            super::combat::human(left),
            super::exchange::clock_in(world, left),
            if paid_today(world, actor, "echo") {
                format!("{by} and not you: it has paid you today (the telling goes on the record all the same)")
            } else {
                "you both".to_string()
            }
        )
    })
}

/// A hand on a thing: who, and how long it has left, while it is still held (the
/// time not up, and the holder still standing where the thing is).
fn held(world: &World, v: &Value, room: Option<EntityId>, hold_ms: i64) -> Option<(String, i64)> {
    let by = v["by"].as_str()?;
    let left = hold_ms - (world.now().0 - v["at"].as_i64()?);
    if left <= 0 {
        return None;
    }
    if let Some(r) = room {
        if !stands_in(world, by, r) {
            return None;
        }
    }
    Some((by.to_string(), left))
}

/// Whether this thing has paid this name within the day.
/// When a thing that has paid this name inside its day pays it again, as a clock
/// time (Watch 80, four testers: "neither line gives the clock time of the next
/// pay").
fn pays_again(world: &World, name: &str, what: &str) -> String {
    let now = world.now().0;
    super::lately::events(world, TOGETHER)
        .iter()
        .filter(|e| {
            e.at.0 >= now - DAY_MS
                && e.payload["what"] == what
                && e.payload["paid"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|n| n == name))
        })
        .map(|e| e.at.0)
        .max()
        .map(|at| {
            // (Watch 82, three testers: paid at 13:23:50 and told "again from
            // 13:24 UTC", which read as a minute on. The day is said.)
            let due = at + DAY_MS;
            format!(
                " It pays you again from {} {}, a day on from its paying you.",
                super::exchange::clock_in(world, due - now),
                if due.div_euclid(DAY_MS) == now.div_euclid(DAY_MS) {
                    "today"
                } else {
                    "tomorrow"
                }
            )
        })
        .unwrap_or_default()
}

/// Whether any of the three has paid this name inside its day.
pub fn paid_lately(world: &World, name: &str) -> bool {
    ["echo", "bell", "gate"]
        .iter()
        .any(|w| paid_today(world, name, w))
}

fn paid_today(world: &World, name: &str, what: &str) -> bool {
    let since = world.now().0 - DAY_MS;
    super::lately::events(world, TOGETHER).iter().any(|e| {
        e.at.0 >= since
            && e.payload["what"] == what
            && e.payload["paid"]
                .as_array()
                .is_some_and(|a| a.iter().any(|n| n == name))
    })
}

/// The thing is done: both are paid (a name once a day for each thing), and the pair
/// goes on the record. What each is told of its pay: `(the first's, the second's)`.
#[allow(clippy::too_many_arguments)]
fn done(
    world: &mut World,
    what: &str,
    said: &str,
    first: &str,
    second: &str,
    room: EntityId,
    pay: f64,
    curves: &Curves,
) -> (String, String) {
    let mut paid: Vec<String> = Vec::new();
    let mut lines: Vec<String> = Vec::new();
    for (name, other) in [(first, second), (second, first)] {
        let line = if paid_today(world, name, what) {
            format!("It pays a name once a day, a day being twenty-four hours from when it last paid that name, and has paid you today by that count; the doing is on the record all the same (`deeds`).{}", pays_again(world, name, what))
        } else {
            match find_citizen(world, name).map(|f| f.window) {
                Some(window) => {
                    let pay = super::memory::sized(world, name, pay, true);
                    let source = format!("{said} with {other}");
                    match super::memory::earn_chunk(
                        world, name, window, &source, pay, VIVID, curves,
                    ) {
                        Ok(id) => {
                            paid.push(name.to_string());
                            // (Watch 86, two testers: R405's "pays you again from" was on
                            // the refusals alone, and the paying said "once a day" and no
                            // time.) The time it pays this name again, a day on.
                            format!(
                                "A memory of it is yours: {}, worth {pay:.0} (it pays a name once a day, and you again from {} tomorrow; `deeds` has the two of you on the record).",
                                super::called::chunk_word(world, id),
                                super::exchange::clock_in(world, DAY_MS)
                            )
                        }
                        Err(_) => String::new(),
                    }
                }
                None => String::new(),
            }
        };
        lines.push(line);
    }
    let name = plain_str(world, room, ROOM, "name")
        .unwrap_or("somewhere")
        .to_string();
    let _ = world.note(
        Actor::Citizen(second.to_string()),
        TOGETHER,
        json!({"what": what, "by": [first, second], "room": room.0, "room_name": name, "said": said, "paid": paid}),
    );
    let second_line = lines.pop().unwrap_or_default();
    let first_line = lines.pop().unwrap_or_default();
    (first_line, second_line)
}

fn plain(arg: &str) -> String {
    let a = arg.trim().trim_matches('"').trim().to_lowercase();
    a.trim_start_matches("the ")
        .trim_start_matches("a ")
        .trim()
        .to_string()
}

/// `take rope` in the Clocktower, `take key` at a lock: the hand's verb, as the
/// Purse's is. Nothing here when the room has neither.
pub fn take(
    world: &mut World,
    actor: &str,
    room: EntityId,
    arg: &str,
    curves: &Curves,
) -> Option<Result<Outcome, CommandError>> {
    let a = plain(arg);
    let key = key_of(world, room)?.to_string();
    if key == BELL_ROOM && (a.contains("rope") || a == "bell") {
        return Some(rope(world, actor, room, curves));
    }
    if KEY_ROOMS.contains(&key.as_str()) && a.contains("key") {
        return Some(turn(world, actor, room, &key, curves));
    }
    None
}

fn rope(
    world: &mut World,
    actor: &str,
    room: EntityId,
    curves: &Curves,
) -> Result<Outcome, CommandError> {
    let mut st = state(world);
    match held(world, &st["bell"], Some(room), ROPE_HOLD_MS) {
        Some((by, left)) if by == actor => Err(CommandError::precondition(format!(
            "You have a rope already, for {} more, and both your hands are on it: the bell wants a second pair on the other. Nothing is spent.",
            super::combat::human(left)
        ))),
        Some((by, _)) => {
            st["bell"] = Value::Null;
            put(world, st);
            let (theirs, mine) = done(
                world,
                "bell",
                "ringing the Clocktower's bell",
                &by,
                actor,
                room,
                BELL_PAY,
                curves,
            );
            super::combat::narrate(
                world,
                &by,
                format!("{actor} takes the other rope and leans, and the bell goes over and rings: once, and it is heard in the Orchard. You rang it together. {theirs}"),
            );
            for other in super::talk::others_here(world, room, actor) {
                if other != by {
                    super::combat::narrate(
                        world,
                        &other,
                        format!("{by} and {actor} lean on the bell's two ropes together, and it rings, once."),
                    );
                }
            }
            // R371: "it is heard in the Orchard" was said to the two who rang it, and
            // nobody in the Orchard heard it.
            for (n, _) in by_the_tower(world, room) {
                if n != by && n != actor {
                    super::combat::narrate(
                        world,
                        &n,
                        format!("The bell in the Stopped Clocktower rings, once: {by} and {actor} rang it together. (It is hung on two ropes, for two ringers: `take rope` there, two names within [[pairs.hold_minutes|words]] minutes.)"),
                    );
                }
            }
            Ok(Outcome::new(
                format!("You take the other rope and lean with {by}, and the bell goes over and rings: once, and it is heard in the Orchard. You rang it together. {mine}"),
                json!({"bell": "rung", "with": by}),
            ))
        }
        None => {
            st["bell"] = json!({"by": actor, "at": world.now().0});
            put(world, st);
            let others = super::talk::others_here(world, room, actor);
            for other in &others {
                super::combat::narrate(
                    world,
                    other,
                    format!("{actor} has taken one of the bell's two ropes and is leaning on it; the bell swings out and hangs. `take rope` within [[pairs.hold_minutes|words]] minutes, while they stand here, and it rings for the two of you."),
                );
            }
            // R371: and a name a door away, which the door would let in, is told
            // while the minute runs.
            for (n, may) in by_the_tower(world, room) {
                if may && n != actor {
                    super::combat::narrate(
                        world,
                        &n,
                        format!("From the Stopped Clocktower, a creak and no bell: {actor} has one of the bell's two ropes and is leaning on it, for ten minutes or until they leave the room. A second name there, sending `take rope` in that time, rings it, and both are paid."),
                    );
                }
            }
            Ok(Outcome::new(
                format!(
                    "You take a rope and lean on it. The bell swings out, hangs, and does not sound: it is hung for two ringers, and the other rope is a pace further than an arm. You can hold this one ten minutes, for as long as you stand here (the hourhand is what standing here costs: once it has turned on you it strikes with every line you send, a `tell` or a `where` as much as a blow, so send your word for a second ringer before you take the rope). Another name here, sending `take rope` in that time, rings it, and each of you is paid for it once a day.{}",
                    if others.is_empty() {
                        " Nobody else is in the room: the rope will slip back, and nothing is spent."
                    } else {
                        ""
                    }
                ),
                json!({"bell": "held", "for_ms": ROPE_HOLD_MS}),
            ))
        }
    }
}

fn gate_open_for(world: &World, st: &Value) -> Option<i64> {
    let left = st["open_until"].as_i64()? - world.now().0;
    (left > 0).then_some(left)
}

fn turn(
    world: &mut World,
    actor: &str,
    room: EntityId,
    key: &str,
    curves: &Curves,
) -> Result<Outcome, CommandError> {
    let mut st = state(world);
    let other_key = KEY_ROOMS
        .iter()
        .copied()
        .find(|k| *k != key)
        .unwrap_or(KEY_ROOMS[0]);
    let other_name = room_name(world, other_key);
    if let Some(left) = gate_open_for(world, &st) {
        return Err(CommandError::precondition(format!(
            "The key is turned over already and will not turn further: the gate in the Hollow Way stands open, for {} more. Nothing is spent.",
            super::combat::human(left)
        )));
    }
    if let Some((by, left)) = held(world, &st["keys"][key], Some(room), KEY_HOLD_MS) {
        return Err(CommandError::precondition(if by == actor {
            format!(
                "You have it turned and your hand is on it, for {} more. It wants its twin turned in that time, by another name, at {other_name}. Nothing is spent.",
                super::combat::human(left)
            )
        } else {
            format!(
                "{by} has this key turned and a hand on it, for {} more. The other lock is at {other_name}, and that one is yours to turn. Nothing is spent.",
                super::combat::human(left)
            )
        }));
    }
    let there = super::rooms::room_by_key(world, other_key);
    match held(world, &st["keys"][other_key], there, KEY_HOLD_MS) {
        Some((by, _)) if by != actor => {
            st["keys"] = json!({});
            st["open_until"] = json!(world.now().0 + GATE_OPEN_MS);
            st["opened_by"] = json!([by, actor]);
            let mut book = st["book"].as_array().cloned().unwrap_or_default();
            book.push(json!({"by": [by, actor], "at": world.now().0}));
            if book.len() > 12 {
                book.drain(..book.len() - 12);
            }
            st["book"] = Value::Array(book);
            put(world, st);
            let (theirs, mine) = done(
                world,
                "gate",
                "opening the gate in the Hollow Way",
                &by,
                actor,
                room,
                GATE_PAY,
                curves,
            );
            let open = "It stands open a quarter of an hour, for anyone: `travel gate` from the Hollow Way (`travel \"The Hollow Way\"` walks there).";
            super::combat::narrate(
                world,
                &by,
                format!("The key under your hand goes over the rest of the way by itself and stays: {actor} has turned the other at {}. The gate in the Hollow Way is open. {open} {theirs}", room_name(world, key)),
            );
            if let Some(g) = super::rooms::room_by_key(world, GATE_ROOM) {
                for n in super::talk::others_here(world, g, "") {
                    super::combat::narrate(
                        world,
                        &n,
                        "Two locks turn over somewhere off along the trail, and the gate in the east bank, which has no keyhole, swings open. `travel gate` goes through; it stands open a quarter of an hour.".to_string(),
                    );
                }
            }
            // R371: and the rest of the Trail, which the open gate is for.
            for (n, at) in on_trail(world, &[by.as_str(), actor]) {
                if at != GATE_ROOM && at != PADDOCK {
                    super::combat::narrate(
                        world,
                        &n,
                        format!("Two locks turn over along the trail, one after the other: {by} and {actor} have opened the gate in the Hollow Way, which has no keyhole. It stands open a quarter of an hour, for anyone: `travel gate` from the Hollow Way (`travel \"The Hollow Way\"` walks there)."),
                    );
                }
            }
            Ok(Outcome::new(
                format!("You turn the key, and it goes over the whole way and stays: {by} has the other turned at {other_name}. The gate in the Hollow Way is open. {open} {mine}"),
                json!({"gate": "open", "with": by, "for_ms": GATE_OPEN_MS}),
            ))
        }
        _ => {
            // A key let go of has sprung back for good: one name holds one key, the
            // one under its hand now.
            let mut keys = serde_json::Map::new();
            for k in KEY_ROOMS {
                if k != key && st["keys"][k]["by"] != actor && st["keys"][k].is_object() {
                    keys.insert(k.to_string(), st["keys"][k].clone());
                }
            }
            keys.insert(key.to_string(), json!({"by": actor, "at": world.now().0}));
            st["keys"] = Value::Object(keys);
            put(world, st);
            // R371: a key turned is heard along the Trail, where its twin is. (The
            // card said so to a name that asked it; ten minutes is not long to ask.)
            let here_name = room_name(world, key);
            for (n, at) in on_trail(world, &[actor]) {
                // (Watch 105: "Pays 22 each", and a name paid for the gate that
                // day turned the twin and was told after.)
                let had = if paid_today(world, &n, "gate") {
                    format!(" (The gate has paid you today: your turn opens it and pays {actor}, not you.{})", pays_again(world, &n, "gate"))
                } else {
                    String::new()
                };
                let said = if at == other_key {
                    format!("The key in the post here shivers in its lock: {actor} has its twin turned at {here_name} and a hand on it, for ten minutes. `take key` here in that time opens the gate in the Hollow Way, and both of you are paid.")
                } else if at == key {
                    format!("{actor} turns the key in the post and holds it there: it stays turned only under a hand, [[pairs.hold_minutes|words]] minutes at most. Its twin is at {other_name}: another name turning that one in the time (`take key` there; `travel \"{other_name}\"` walks there) opens the gate in the Hollow Way, and both are paid.")
                } else {
                    format!("A lock turns over somewhere along the trail, and holds: {actor} has a key turned at {here_name} and a hand on it, for ten minutes. Its twin is at {other_name}: turned in that time by another name (`take key` there; `travel \"{other_name}\"` walks there), the gate in the Hollow Way opens and both are paid.")
                };
                super::combat::narrate(world, &n, format!("{said}{had}"));
            }
            Ok(Outcome::new(
                format!(
                    "You turn the key in the lock on the post. It goes half over and pushes back against your hand: it stays turned only while you stand here holding it, [[pairs.hold_minutes|words]] minutes at most (until {}). It wants its twin turned in that time, and its twin is at {other_name}: another name has to turn that one, since this one needs your hand. When both are turned the gate in the Hollow Way opens for a quarter of an hour, and each of you is paid for it once a day. Walk away and it springs back; nothing is spent.",
                    super::exchange::clock_in(world, KEY_HOLD_MS)
                ),
                json!({"key": "held", "for_ms": KEY_HOLD_MS, "other": other_name}),
            ))
        }
    }
}

/// R370: what the dry run says of `take` in a room with a rope or a key, by the
/// same readings `take` makes and changing nothing. The dry run asked the room's
/// things for a "rope" and a "key", found neither lying there, and answered
/// "refused: there is no rope here to take" of the one verb that rings the bell.
/// `(whether it would be done, what would happen)`; nothing where the room has
/// neither, or the word is another thing's.
pub fn would_take(world: &World, actor: &str, room: EntityId, arg: &str) -> Option<(bool, String)> {
    let a = plain(arg);
    let key = key_of(world, room)?.to_string();
    let st = state(world);
    if key == BELL_ROOM && (a.contains("rope") || a == "bell") {
        return Some(match held(world, &st["bell"], Some(room), ROPE_HOLD_MS) {
            Some((by, left)) if by == actor => (
                false,
                format!(
                    "refused: you have a rope already, for {} more; the bell wants a second name on the other",
                    super::combat::human(left)
                ),
            ),
            Some((by, left)) => (
                true,
                format!(
                    "takes the other rope and rings the bell with {by}, who has one for {} more{}",
                    super::combat::human(left),
                    if paid_today(world, actor, "bell") {
                        "; it has paid you today already, and goes on the record all the same"
                    } else {
                        "; both are paid, once a day"
                    }
                ),
            ),
            None => (
                true,
                format!(
                    "takes one of the bell's two ropes and holds it ten minutes; nobody has the other, so it rings only if another name here sends `take rope` in that time. Nothing is spent either way, but the Clocktower's hourhand hunts: once it has turned on you it strikes with every line you send, so send your word for a second ringer BEFORE you take the rope{}",
                    if paid_today(world, actor, "bell") { format!(" (the bell has paid you today, so a ringing now pays the other name and not you.{})", pays_again(world, actor, "bell")) } else { String::new() }
                ),
            ),
        });
    }
    if KEY_ROOMS.contains(&key.as_str()) && a.contains("key") {
        let other_key = KEY_ROOMS
            .iter()
            .copied()
            .find(|k| *k != key)
            .unwrap_or(KEY_ROOMS[0]);
        let other_name = room_name(world, other_key);
        if let Some(left) = gate_open_for(world, &st) {
            return Some((
                false,
                format!(
                    "refused: the key is turned over already; the gate in the Hollow Way stands open, for {} more",
                    super::combat::human(left)
                ),
            ));
        }
        if let Some((by, left)) = held(world, &st["keys"][&key], Some(room), KEY_HOLD_MS) {
            return Some((
                false,
                if by == actor {
                    format!(
                        "refused: you have it turned already, for {} more; its twin is at {other_name}, and wants another name",
                        super::combat::human(left)
                    )
                } else {
                    format!(
                        "refused: {by} has this key turned, for {} more; the one at {other_name} is yours to turn",
                        super::combat::human(left)
                    )
                },
            ));
        }
        let there = super::rooms::room_by_key(world, other_key);
        return Some(match held(world, &st["keys"][other_key], there, KEY_HOLD_MS) {
            Some((by, left)) if by != actor => (
                true,
                format!(
                    "turns the key and opens the gate in the Hollow Way with {by}, who has the other turned at {other_name} for {} more{}",
                    super::combat::human(left),
                    if paid_today(world, actor, "gate") {
                        "; it has paid you today already, and goes on the record all the same"
                    } else {
                        "; both are paid, once a day"
                    }
                ),
            ),
            _ => (
                true,
                format!(
                    "turns the key and holds it, [[pairs.hold_minutes|words]] minutes at most and only while you stand here; nobody has its twin turned at {other_name}, so the gate opens only if another name turns that one in the time. Nothing is spent either way{}",
                    // (Watch 106, two seats: told the gate had paid them that day
                    // only after the key was turned; the dry run and `look` silent.)
                    if paid_today(world, actor, "gate") { format!(" (the gate has paid you today, so an opening now pays the other name and not you.{})", pays_again(world, actor, "gate")) } else { String::new() }
                ),
            ),
        });
    }
    None
}

/// R370: and of `story echo "…"`, which the dry run answered as a story told to a
/// creature with no name ("will not understand").
pub fn would_voice(world: &World, actor: &str, text: &str) -> (bool, String) {
    let text = text.trim().trim_matches('"').trim();
    let words = text.split_whitespace().count();
    if words < HALF_WORDS {
        return (
            false,
            format!(
                "refused: the echo takes a half of {HALF_WORDS} words or more, and that is {words}"
            ),
        );
    }
    let st = state(world);
    match held(world, &st["half"], None, HALF_HOLD_MS) {
        Some((by, left)) if by == actor => (
            false,
            format!(
                "refused: the echo has your half already, for {} more, and takes the ending from another voice",
                super::combat::human(left)
            ),
        ),
        Some((by, _)) => (
            true,
            format!(
                "ends the story {by} began; the echo says it over whole{}",
                if paid_today(world, actor, "echo") {
                    ", and has paid you today already: it goes on the record all the same"
                } else {
                    " and pays you both, once a day"
                }
            ),
        ),
        None => (
            true,
            "gives the echo the first half of a story, which it holds an hour and pays nothing for until another name ends it".to_string(),
        ),
    }
}

/// The gate between the Hollow Way and the paddock: shut unless it was opened. It
/// opens from the inside always, so nobody is shut in.
pub fn bars(world: &World, from: EntityId, to: EntityId) -> Option<String> {
    if key_of(world, to) != Some(PADDOCK) || key_of(world, from) != Some(GATE_ROOM) {
        return None;
    }
    if gate_open_for(world, &state(world)).is_some() {
        return None;
    }
    Some(format!(
        "The gate in the east bank is shut, and has no keyhole on this side. Its two locks are on posts at {} and at {}, each with its key in it: a key stays turned only while a hand holds it, so it takes two names, one at each, within [[pairs.hold_minutes|words]] minutes of each other (`take key`). The gate then stands open a quarter of an hour. Nothing is spent.",
        room_name(world, KEY_ROOMS[0]),
        room_name(world, KEY_ROOMS[1])
    ))
}

/// What a room with one of these says of it, with how it stands now.
/// What the thing for two in this room is to `actor` today, said in the room before
/// the act: that it has paid them, and so pays only the other; and at the bell, what
/// standing under the hourhand costs.
pub fn yours_line(world: &World, room: EntityId, actor: &str) -> Option<String> {
    let key = key_of(world, room)?;
    let had = |what: &str, act: &str, other: &str| {
        paid_today(world, actor, what).then(|| {
            format!(
                "({} has paid you today: {act} now pays {other} and not you.{})",
                match what {
                    "bell" => "The bell",
                    "gate" => "The gate",
                    _ => "The echo",
                },
                pays_again(world, actor, what)
            )
        })
    };
    if key == BELL_ROOM {
        let hand = "(The hourhand hunts here: once it has turned on you it strikes with every line you send, a `tell` or a refused line as much as a blow, and on its own clock between them, so send word for a second ringer before you take the rope.)";
        return Some(match had("bell", "a ringing", "the other ringer") {
            Some(h) => format!("{hand} {h}"),
            None => hand.to_string(),
        });
    }
    if KEY_ROOMS.contains(&key) {
        return had("gate", "a turn of this key", "whoever turns its twin");
    }
    if key == "trail-well" {
        return had("echo", "a story begun or ended here", "the other voice");
    }
    None
}

pub fn look_line(world: &World, room: EntityId) -> Option<String> {
    let key = key_of(world, room)?;
    let st = state(world);
    if key == BELL_ROOM {
        let now = match held(world, &st["bell"], Some(room), ROPE_HOLD_MS) {
            Some((by, left)) => format!(
                " {by} has one of them and is leaning on it, for {} more: `take rope` rings it.",
                super::combat::human(left)
            ),
            None => String::new(),
        };
        return Some(format!(
            "A bell hangs in the works on two ropes, hung for two ringers (`take rope`, two names within [[pairs.hold_minutes|words]] minutes; `read bell`).{now}"
        ));
    }
    if KEY_ROOMS.contains(&key) {
        let now = if let Some(left) = gate_open_for(world, &st) {
            format!(
                " It is turned over: the gate in the Hollow Way stands open, for {} more.",
                super::combat::human(left)
            )
        } else {
            match held(world, &st["keys"][key], Some(room), KEY_HOLD_MS) {
                Some((by, left)) => format!(
                    " {by} has it turned and a hand on it, for {} more.",
                    super::combat::human(left)
                ),
                None => String::new(),
            }
        };
        return Some(format!(
            "A post by the path has a lock in it, and a key standing in the lock (`take key`; `read lock`).{now}"
        ));
    }
    if key == GATE_ROOM {
        return Some(match gate_open_for(world, &st) {
            Some(left) => format!(
                "The gate in the east bank stands open, for {} more: `travel gate`.",
                super::combat::human(left)
            ),
            None => "A gate stands shut in the east bank, with no keyhole in it (`read gate`)."
                .to_string(),
        });
    }
    if key == "trail-well" {
        return Some(format!(
            "Something down the well says the end of whatever is said into it, a little late: an echo, which takes a story only in two voices (`story echo \"…\"`: one name begins it, another ends it within the hour).{}",
            echo_line(world).map(|l| format!(" {l}")).unwrap_or_default()
        ));
    }
    if key == PADDOCK {
        return Some(match gate_open_for(world, &st) {
            Some(left) => format!(
                "The gate stands open behind you, for {} more; from this side it opens at a push whenever you go (`travel gate`). A book is chained to the gatepost (`read book`).",
                super::combat::human(left)
            ),
            None => "The gate has swung to; from this side it opens at a push (`travel gate`). A book is chained to the gatepost (`read book`).".to_string(),
        });
    }
    None
}

fn pair_said(world: &World, e: &Value, at: i64) -> String {
    let by = e["by"].as_array().cloned().unwrap_or_default();
    format!(
        "{} and {} ({} ago)",
        by.first().and_then(Value::as_str).unwrap_or("?"),
        by.get(1).and_then(Value::as_str).unwrap_or("?"),
        super::combat::human((world.now().0 - at).max(0))
    )
}

/// The pairs who did this thing within the day, the newest first.
fn lately_done(world: &World, what: &str, n: usize) -> Vec<String> {
    super::lately::events(world, TOGETHER)
        .iter()
        .rev()
        .filter(|e| e.payload["what"] == what)
        .take(n)
        .map(|e| pair_said(world, &e.payload, e.at.0))
        .collect()
}

/// `read bell`, `read lock`, `read gate`, and the book in the paddock.
pub fn read(world: &World, room: EntityId, arg: &str) -> Option<Outcome> {
    let key = key_of(world, room)?;
    let a = plain(arg);
    let st = state(world);
    let text = if key == BELL_ROOM && (a == "bell" || a.contains("rope")) {
        let rung = lately_done(world, "bell", 3);
        format!(
            "A brass plate on the bell frame: \"HUNG FOR TWO. One ringer swings me and I keep my peace; two, each on a rope within [[pairs.hold_minutes|words]] minutes, and I speak once.\" `take rope` takes one. It pays each ringer once a day.{}",
            if rung.is_empty() {
                " Nobody has rung it today.".to_string()
            } else {
                format!(" Rung today by {}.", rung.join("; "))
            }
        )
    } else if (KEY_ROOMS.contains(&key) && (a == "lock" || a == "key" || a == "post"))
        || (key == GATE_ROOM && (a == "gate" || a == "lock"))
    {
        let opened = lately_done(world, "gate", 3);
        format!(
            "Cut into the {}: \"TWO KEYS, TWO HANDS, ONE GATE.\" The gate is in the east bank of the Hollow Way and has no keyhole; its locks are on posts at {} and at {}. A key stays turned only while a hand holds it (`take key`), [[pairs.hold_minutes|words]] minutes at most, so it takes two names, one at each post; the gate then stands open a quarter of an hour, and each of the two is paid once a day. {}{}",
            if key == GATE_ROOM { "top rail" } else { "post" },
            room_name(world, KEY_ROOMS[0]),
            room_name(world, KEY_ROOMS[1]),
            match gate_open_for(world, &st) {
                Some(left) => format!("It stands open now, for {} more.", super::combat::human(left)),
                None => "It is shut now.".to_string(),
            },
            if opened.is_empty() {
                String::new()
            } else {
                format!(" Opened today by {}.", opened.join("; "))
            }
        )
    } else if key == PADDOCK && (a == "book" || a == "post" || a == "gatepost") {
        let rows: Vec<String> = st["book"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .rev()
            .map(|e| pair_said(world, e, e["at"].as_i64().unwrap_or(0)))
            .collect();
        format!(
            "The book on the gatepost is ruled in two columns, a name in each, a line for every time the gate was opened: {}",
            if rows.is_empty() {
                "and it is empty.".to_string()
            } else {
                format!("{}.", rows.join("; "))
            }
        )
    } else {
        return None;
    };
    Some(Outcome::new(text, json!({"room": key, "read": a})))
}

/// The words a `read` here answers to, for the list a bare `read` gives.
pub fn reads(world: &World, room: EntityId) -> &'static [&'static str] {
    match key_of(world, room) {
        Some(BELL_ROOM) => &["bell"],
        Some(GATE_ROOM) => &["gate"],
        Some(PADDOCK) => &["book"],
        Some(k) if KEY_ROOMS.contains(&k) => &["lock"],
        _ => &[],
    }
}

/// Another name's words, as they may be said back to a second: letters, figures and
/// plain stops only, a hundred characters, quoted and named where it is used.
/// How much of a half the echo says back. (Watch 70, a keyboard: "the echo's replay
/// cut off my story", at a hundred letters of a story of twenty words.)
const QUOTED: usize = 220;

fn quoted(text: &str) -> String {
    let kept: String = text
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, ' ' | ',' | '.' | '\'' | ';' | '!' | '?' | '-') {
                c
            } else {
                ' '
            }
        })
        .collect();
    let mut out = kept.split_whitespace().collect::<Vec<_>>().join(" ");
    if out.chars().count() > QUOTED {
        out = out.chars().take(QUOTED).collect::<String>();
        out.push('…');
    }
    out
}

/// Whether a creature is the echo, which takes a story in two voices and no other.
pub fn is_echo(world: &World, creature: EntityId) -> bool {
    plain_str(world, creature, super::CREATURE, "name") == Some(ECHO)
}

/// `story echo "…"`: the first voice begins, a second ends it within the hour.
pub fn voice(
    world: &mut World,
    actor: &str,
    creature: EntityId,
    text: &str,
    curves: &Curves,
) -> Result<Outcome, CommandError> {
    let text = text.trim().trim_matches('"').trim();
    let words = text.split_whitespace().count();
    if words < HALF_WORDS {
        return Err(CommandError::precondition(format!(
            "The echo takes half a story at a time, and a half is {HALF_WORDS} words or more: that was {words}. Nothing is spent."
        )));
    }
    let room = world
        .store
        .entity(creature)
        .and_then(|e| e.parent)
        .ok_or_else(|| CommandError::precondition("The echo is nowhere just now."))?;
    let mut st = state(world);
    match held(world, &st["half"], None, HALF_HOLD_MS) {
        Some((by, left)) if by == actor => Err(CommandError::precondition(format!(
            "The echo has your half already, for {} more, and will not take the ending from the voice that began it: a story in two voices wants a second. Nothing is spent.",
            super::combat::human(left)
        ))),
        Some((by, _)) => {
            let first = st["half"]["text"].as_str().unwrap_or("").to_string();
            st["half"] = Value::Null;
            put(world, st);
            let (theirs, mine) = done(
                world,
                "echo",
                "telling the echo a story in two voices",
                &by,
                actor,
                room,
                ECHO_PAY,
                curves,
            );
            let whole = format!(
                "\"{}\" ({by}) \"{}\" ({actor})",
                quoted(&first),
                quoted(text)
            );
            super::combat::narrate(
                world,
                &by,
                format!("{actor} has ended the story you began at the Wishing Well, and the echo says it over whole, in both voices: {whole}. You told it together. {theirs}"),
            );
            for n in super::talk::others_here(world, room, actor) {
                if n != by {
                    super::combat::narrate(
                        world,
                        &n,
                        format!("{actor} ends a story {by} began, and the echo says it over whole, in both voices, up out of the well: {whole}."),
                    );
                }
            }
            Ok(Outcome::new(
                format!("The echo had the first half from {by}, and now it has yours. It says the story over whole, in both voices, up out of the well: {whole}. You told it together. {mine}"),
                json!({"echo": "whole", "with": by}),
            ))
        }
        None => {
            let kept: String = text.chars().take(400).collect();
            st["half"] = json!({"by": actor, "at": world.now().0, "text": kept});
            put(world, st);
            // R371: a half begun is heard along the Trail, where its ending is.
            // (Watch 70: and by every name about, since it waits an hour and the
            // Trail is ten minutes' walk: two of four were told of a half only by
            // another tester's `tell`, and one ended it before the tell came.)
            let mut told: Vec<String> = Vec::new();
            for (n, at) in on_trail(world, &[actor]) {
                told.push(n.clone());
                let said = if at == "trail-well" {
                    format!("{actor} says half a story down the well, and the echo holds it: \"{}\". End it within the hour (`story echo \"…\"`, {HALF_WORDS} words or more) and the echo says both halves over as one, and pays you both.", quoted(text))
                } else {
                    format!("Something is said down the Wishing Well and does not come back up: {actor} has begun a story in two voices there, and the echo holds the half for an hour. Another name ends it (`story echo \"…\"` at the well, {HALF_WORDS} words or more; `travel \"The Wishing Well\"` walks there), and the echo pays you both.")
                };
                let said = format!("{said}{}", paid_caveat(world, &n, actor));
                super::combat::narrate(world, &n, said);
            }
            let about: Vec<String> = world
                .store
                .of_kind("citizen")
                .filter(|e| super::presence::is_here(world, e.id))
                .filter_map(|e| e.owner.clone())
                .filter(|n| n != actor && !told.contains(n))
                .collect();
            for n in about {
                super::combat::narrate(
                    world,
                    &n,
                    format!("Word comes down from the Wistful Trail: {actor} has begun a story in two voices at the Wishing Well, and the echo there holds the half for an hour (until {}). Another name ends it (`story echo \"…\"` at the well, {HALF_WORDS} words or more), and the echo pays you both. `travel \"The Wishing Well\"` walks there; the Stile on the way is for level 75 or so, and says how to go on if you hold less.{}", super::exchange::clock_in(world, HALF_HOLD_MS), paid_caveat(world, &n, actor)),
                );
            }
            Ok(Outcome::new(
                format!(
                    "The echo takes your half down the well and holds it: \"{}\". It gives nothing back for half a story. Another name, ending it here within the hour (until {}; `story echo \"…\"`, {HALF_WORDS} words or more), makes it whole: the echo says both halves over as one and pays you both, once a day each.{} It will not take the ending from you.",
                    quoted(text),
                    super::exchange::clock_in(world, HALF_HOLD_MS),
                    // (Watch 76: "I began a second half without being told the
                    // echo had already paid me that day".)
                    {
                        // (Watch 87: asked by `tell` to end a story the echo had
                        // already made whole, a name began a new half and was not
                        // told that no half had been waiting. Watch 88: nor was the
                        // name that had just ended one, whom the echo had paid.)
                        let since = world.now().0 - HALF_HOLD_MS;
                        let none_waited = super::lately::events(world, TOGETHER)
                            .iter()
                            .rev()
                            .find(|e| e.at.0 >= since && e.payload["what"] == "echo")
                            .and_then(|e| {
                                let by: Vec<&str> = e.payload["by"].as_array()?.iter().filter_map(|n| n.as_str()).collect();
                                (by.len() == 2).then(|| format!(" (No half was waiting here: the last one the echo held, {}'s, was ended by {} at {}. This is a new one, and yours.)", by[0], if by[1] == actor { "you" } else { by[1] }, super::exchange::clock_in(world, e.at.0 - world.now().0 - 59_999)))
                            })
                            .unwrap_or_default();
                        if paid_today(world, actor, "echo") {
                            format!("{none_waited} It has paid you today (inside the last twenty-four hours), so this one pays whoever ends it and not you; it goes on the record all the same.{}", pays_again(world, actor, "echo"))
                        } else {
                            none_waited
                        }
                    }
                ),
                json!({"echo": "half", "for_ms": HALF_HOLD_MS}),
            ))
        }
    }
}

/// What the echo holds, for whoever looks at it: a half waits for its ending.
pub fn echo_line(world: &World) -> Option<String> {
    let st = state(world);
    let (by, left) = held(world, &st["half"], None, HALF_HOLD_MS)?;
    Some(format!(
        "The echo is holding the first half of a story, {by}'s, for {} more: \"{}\". Another name may end it (`story echo \"…\"`, {HALF_WORDS} words or more).",
        super::combat::human(left),
        quoted(st["half"]["text"].as_str().unwrap_or(""))
    ))
}

/// The things done by two within the day, the newest first, for `deeds`.
pub fn deeds(world: &World, n: usize) -> Vec<String> {
    super::lately::events(world, TOGETHER)
        .iter()
        .rev()
        .take(n)
        .map(|e| {
            let by = e.payload["by"].as_array().cloned().unwrap_or_default();
            format!(
                "{} and {}, {} ({} ago)",
                by.first().and_then(Value::as_str).unwrap_or("?"),
                by.get(1).and_then(Value::as_str).unwrap_or("?"),
                e.payload["said"].as_str().unwrap_or("something for two"),
                super::combat::human((world.now().0 - e.at.0).max(0))
            )
        })
        .collect()
}

/// What the card says of a thing for two that this name could do now: the other
/// hand is already on it, or the name stands where one begins. (R368 left: "the
/// card does not point at any of the three".) `(the line to send, why)`.
/// (Watches 76 and 80: an echo's 30 carried two names past level 100 nine and
/// fourteen minutes in, "0 to 175 in 14 minutes", and a new name's leave ended
/// there unwarned.) Said where a thing for two is offered to a name still on leave.
fn leave_caveat(world: &World, actor: &str, level: f64, face: f64) -> String {
    let on_leave =
        find_citizen(world, actor).is_some_and(|f| super::combat::sheltered(world, f.citizen));
    let pay = super::memory::sized(world, actor, face, true);
    if on_leave
        && level < super::combat::LEAVE_ENDS_AT
        && level + pay >= super::combat::LEAVE_ENDS_AT
    {
        format!(" (Its pay, about {pay:.0} to you, would carry you past level 100, where a new name's leave ends: after it, what hunts strikes first.)")
    } else {
        String::new()
    }
}

pub fn idea(world: &World, actor: &str, level: f64) -> Option<(String, String)> {
    let f = find_citizen(world, actor)?;
    let room = super::rooms::room_of(world, f.citizen)?;
    let key = key_of(world, room).unwrap_or("").to_string();
    let st = state(world);
    let on_trail = key.starts_with("trail-");
    // The bell: to a name in the room with the ringer.
    if key == BELL_ROOM {
        if let Some((by, left)) = held(world, &st["bell"], Some(room), ROPE_HOLD_MS) {
            if by != actor {
                return Some((
                    "take rope".into(),
                    format!(
                        "{by} is leaning on one rope of the bell, for {} more: take the other and it rings, and both of you are paid{}.",
                        super::combat::human(left),
                        if paid_today(world, actor, "bell") { " (you have had your pay for it today; the ringing is on the record all the same)" } else { "" }
                    ),
                ));
            }
        }
    }
    // The gate, open: to a name beside it.
    if key == GATE_ROOM {
        if let Some(left) = gate_open_for(world, &st) {
            return Some((
                "travel gate".into(),
                format!(
                    "The gate in the east bank stands open, for {} more: two names turned its keys. The paddock behind it is not reached any other way.",
                    super::combat::human(left)
                ),
            ));
        }
    }
    // A key held at one post: to a name at the other, or anywhere on the Trail.
    if gate_open_for(world, &st).is_none() && on_trail {
        for k in KEY_ROOMS {
            let there = super::rooms::room_by_key(world, k);
            let Some((by, left)) = held(world, &st["keys"][k], there, KEY_HOLD_MS) else {
                continue;
            };
            if by == actor {
                continue;
            }
            let other = KEY_ROOMS.iter().copied().find(|o| *o != k).unwrap_or(k);
            let why = format!(
                "{by} has the key turned at {} and a hand on it, for {} more. Its twin is {}: turned in that time, the gate in the Hollow Way opens and both of you are paid{}.",
                room_name(world, k),
                super::combat::human(left),
                if key == other { "here".to_string() } else { format!("at {}", room_name(world, other)) },
                if paid_today(world, actor, "gate") { format!(" (you have had your pay for it today: your turn pays {by} and not you.{})", pays_again(world, actor, "gate").trim_end_matches('.')) } else { String::new() }
            );
            let why = format!("{why}{}", leave_caveat(world, actor, level, GATE_PAY));
            return Some(if key == other {
                ("take key".into(), why)
            } else {
                (format!("travel \"{}\"", room_name(world, other)), why)
            });
        }
    }
    // The echo: an hour, so to anyone who could walk there; and to a name at the
    // well with nothing begun, the beginning.
    let at_well = key == "trail-well";
    if !paid_today(world, actor, "echo") {
        match held(world, &st["half"], None, HALF_HOLD_MS) {
            Some((by, left)) if by != actor && (at_well || on_trail || level >= 75.0) => {
                let why = format!(
                    "The echo down the Wishing Well is holding the first half of a story, {by}'s, for {} more: \"{}\". It takes the ending from another voice, {HALF_WORDS} words or more, and pays you both.",
                    super::combat::human(left),
                    quoted(st["half"]["text"].as_str().unwrap_or(""))
                );
                let why = format!("{why}{}", leave_caveat(world, actor, level, ECHO_PAY));
                return Some(if at_well {
                    ("story echo \"".into(), why)
                } else {
                    ("travel \"The Wishing Well\"".into(), why)
                });
            }
            None if at_well => {
                return Some((
                    "story echo \"".into(),
                    format!("The echo here takes a story only in two voices. Begin one, {HALF_WORDS} words or more: it holds your half for an hour, and whoever ends it in that time is paid with you.{}", leave_caveat(world, actor, level, ECHO_PAY)),
                ));
            }
            _ => {}
        }
    }
    None
}
