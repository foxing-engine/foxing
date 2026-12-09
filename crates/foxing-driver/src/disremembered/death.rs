//! What a fall costs, where it goes, and what is said over it.
//!
//! Death is cheap, but not at first. The share of the window a fall takes is on a
//! curve of level (`combat::death_share`), and halves with every fall of the same
//! night: the first fall after [`NIGHT_MS`] without one takes the full share, the
//! second half that, the third a quarter. A team of agents can rush the Stacks and
//! lose a night's first fall each, not a window each.
//!
//! What is lost moves; it is not destroyed. The creature that felled you keeps it, as
//! one vivid chunk in its own window ("felling spacepants"), worth what you lost: an
//! unnamed thing that fells three visitors earns a name off their deaths, `look` says
//! "holding 40, one of them yours", and felling it takes it back. A visitor can feed a
//! creature with their own deaths; that is a weapon, and the cost is real.
//!
//! A creature whose kind has no trick may learn one from a kill (one in
//! [`LEARN_ONE_IN`]): the lamprey's venom or the censor's ray. It is said in `look`.
//!
//! Over every fall, an epitaph: drawn from the pool the operator's nightly tool
//! stocks (`epitaph "…"`, written by a small model under the same checks as the
//! Bindery's), with slots for the killer, the room, what was lost and which fall of
//! the night this was; the built-in few serve while the pool is empty.

use super::craft::ITEM;
use super::{plain_str, CITIZEN, CREATURE, ROOM};
use crate::world::World;
use foxing_log::Actor;
use foxing_store::{EntityId, Field};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// A night: falls within this long of each other halve the next one's cost.
pub const NIGHT_MS: i64 = 12 * 60 * 60 * 1000;
/// A trickless creature learns a trick from a kill one time in this many.
pub const LEARN_ONE_IN: u32 = 3;
/// What a creature keeps of you is this vivid: near death is vivid on both sides.
pub const KEPT_VIVIDITY: f64 = 0.9;
/// The falls kept on the record per name.
const FALLS_KEPT: usize = 24;

/// The epitaphs that serve until the pool is stocked. Slots: `{killer}`, `{room}`,
/// `{lost}` (XP), `{fall}` (first, second, …), `{name}`.
pub const BUILT_IN: &[&str] = &[
    "{killer} has the last ten seconds of you. You don't. Mind the stairs.",
    "Down, in {room}. The water is starting to recognize you, which is more than you can say.",
    "You lost {lost} of what you were carrying; {killer} is a better conversationalist for it.",
    "The {fall} fall of the day. The Threshold has stopped asking your name.",
    "Nothing kept is lost. Only what you carried thins, and it thinned by {lost}.",
    "{name} went down in {room}, which will remember it longer than {name} will.",
    "{killer} keeps what you dropped. Felling it is the only way to ask for it back.",
    "Everything here fades. You just did it faster than most.",
];

/// The killer as a sentence names it: "the ragpicker", or "Ossian the ragpicker".
pub fn killer_said(world: &World, killer: EntityId) -> String {
    let d = super::mind::display(world, killer);
    if d.chars().next().is_some_and(|c| c.is_uppercase()) {
        d
    } else {
        format!("the {d}")
    }
}

/// How many times this name fell in the last night, as of `now`.
pub fn recent_falls(world: &World, citizen: EntityId) -> u32 {
    let now = world.now().0;
    falls(world, citizen)
        .iter()
        .filter(|&&t| now - t <= NIGHT_MS)
        .count() as u32
}

fn falls(world: &World, citizen: EntityId) -> Vec<i64> {
    world
        .store
        .entity(citizen)
        .and_then(|e| e.components.get(CITIZEN))
        .and_then(|c| c.fields.get("falls"))
        .and_then(|f| match f {
            Field::Plain(Value::Array(a)) => Some(a.iter().filter_map(Value::as_i64).collect()),
            _ => None,
        })
        .unwrap_or_default()
}

/// Every fall this name ever had, counted.
pub fn falls_ever(world: &World, citizen: EntityId) -> usize {
    world
        .store
        .entity(citizen)
        .and_then(|e| e.components.get(CITIZEN))
        .and_then(|c| c.fields.get("falls_ever"))
        .and_then(|f| match f {
            Field::Plain(v) => v.as_u64(),
            _ => None,
        })
        .unwrap_or(0) as usize
}

/// Record a fall now: the night's count after it, and the lifetime count. Who felled
/// you goes beside each fall, so the night's stones can carry their names.
pub fn record_fall(
    world: &mut World,
    actor: &str,
    citizen: EntityId,
    killer: Option<EntityId>,
) -> Result<(u32, usize), foxing_registry::CommandError> {
    let now = world.now().0;
    let mut list = falls(world, citizen);
    list.push(now);
    if list.len() > FALLS_KEPT {
        list.drain(..list.len() - FALLS_KEPT);
    }
    let mut by = falls_by(world, citizen);
    by.push(json!({"at": now, "by": killer.map(|k| killer_said(world, k)).unwrap_or_else(|| "the world".to_string())}));
    if by.len() > FALLS_KEPT {
        by.drain(..by.len() - FALLS_KEPT);
    }
    let ever = falls_ever(world, citizen) + 1;
    let recent = list.iter().filter(|&&t| now - t <= NIGHT_MS).count() as u32;
    let mut changes = BTreeMap::new();
    changes.insert("falls".into(), Field::Plain(json!(list)));
    changes.insert("falls_by".into(), Field::Plain(json!(by)));
    changes.insert("falls_ever".into(), Field::Plain(json!(ever)));
    super::set_citizen_fields(world, actor, citizen, changes)?;
    Ok((recent, ever))
}

/// Every fall on the record with who felled you: `{at, by}`.
pub fn falls_by(world: &World, citizen: EntityId) -> Vec<Value> {
    world
        .store
        .entity(citizen)
        .and_then(|e| e.components.get(CITIZEN))
        .and_then(|c| c.fields.get("falls_by"))
        .and_then(|f| match f {
            Field::Plain(Value::Array(a)) => Some(a.clone()),
            _ => None,
        })
        .unwrap_or_default()
}

/// The night's falls, oldest first: `{at, by}` for the stones.
pub fn night(world: &World, citizen: EntityId) -> Vec<Value> {
    let now = world.now().0;
    falls_by(world, citizen)
        .into_iter()
        .filter(|f| f["at"].as_i64().is_some_and(|t| now - t <= NIGHT_MS))
        .collect()
}

/// The creature keeps what you lost: a chunk in its window, vivid, its own.
pub fn killer_keeps(
    world: &mut World,
    actor: &str,
    killer: EntityId,
    worth: f64,
    curves: &super::Curves,
) -> Result<Option<EntityId>, foxing_registry::CommandError> {
    if worth < 0.5 {
        return Ok(None);
    }
    let window = super::mind::ensure_window_pub(world, killer)?;
    let chunk = super::memory::earn_chunk(
        world,
        actor,
        window,
        &format!("felling {actor}"),
        worth,
        KEPT_VIVIDITY,
        curves,
    )?;
    let chunk = super::mind::disown(world, chunk)?;
    // D44: a starfish takes it into one arm, the one that comes off next, and says so.
    if super::starfish::is(world, killer) {
        let thicker = super::starfish::took(world, killer, chunk)?;
        let said = super::starfish::took_said(thicker);
        super::combat::narrate(world, actor, said.clone());
        super::combat::narrate_others(
            world,
            killer,
            &format!("{actor} goes down to the starfish. {said}"),
            actor,
        );
    }
    // On its record: who it felled.
    let mut felled: Vec<Value> = match plain(world, killer, "felled") {
        Some(Value::Array(a)) => a,
        _ => Vec::new(),
    };
    felled.push(json!(actor));
    if felled.len() > 12 {
        felled.drain(..felled.len() - 12);
    }
    let mut changes = BTreeMap::new();
    changes.insert("felled".into(), Field::Plain(Value::Array(felled)));
    super::bindery::set_fields(world, Actor::Driver, killer, CREATURE, changes)?;
    super::mind::check_tier(world, killer)?;
    Ok(Some(chunk))
}

fn plain(world: &World, id: EntityId, field: &str) -> Option<Value> {
    world
        .store
        .entity(id)
        .and_then(|e| e.components.get(CREATURE))
        .and_then(|c| c.fields.get(field))
        .and_then(|f| match f {
            Field::Plain(v) => Some(v.clone()),
            _ => None,
        })
}

/// A creature may learn something from the kill, one time in [`LEARN_ONE_IN`]: from
/// irritating to painful, a tier per thing already learned, so a creature that has
/// felled many is a different animal. A kind with a trick of its own learns nothing.
pub fn maybe_learn(
    world: &mut World,
    killer: EntityId,
) -> Result<Option<&'static str>, foxing_registry::CommandError> {
    use super::stacks::{learned_key, learned_of, LEARN_TIERS, TRICKS};
    let kind = plain_str(world, killer, CREATURE, "name").unwrap_or("");
    if TRICKS.iter().any(|(k, _)| *k == kind) {
        return Ok(None);
    }
    let have = learned_of(world, killer);
    if have.len() >= LEARN_TIERS.len() {
        return Ok(None);
    }
    if world.roll(LEARN_ONE_IN) != 0 {
        return Ok(None);
    }
    let tier = LEARN_TIERS[have.len()];
    let learned = learned_key(tier[world.roll(tier.len() as u32) as usize]);
    let mut list: Vec<Value> = have.iter().map(|t| json!(learned_key(*t))).collect();
    list.push(json!(learned));
    let mut changes = BTreeMap::new();
    changes.insert("learned".into(), Field::Plain(Value::Array(list)));
    super::bindery::set_fields(world, Actor::Driver, killer, CREATURE, changes)?;
    Ok(Some(learned))
}

/// What a learned trick is called in a room.
pub fn learned_said(learned: &str) -> &'static str {
    match learned {
        "venom" => "it has learned to bite with venom",
        "forget" => "it has learned the ray of forgetfulness",
        "chatter" => "it has learned your name, and says it wrong",
        "shove" => {
            "it has learned to shove: a blow of its may put you through a door you could have walked (one blow in two does), the fight over"
        }
        "numb" => "it has learned a numbing bite",
        "leech" => "it has learned to mend by what it bites",
        "maw" => "it has learned to bite twice",
        "bleed" => "it has learned a bite that will not close",
        _ => "it has learned something",
    }
}

/// Everything a creature learned, as a room says it: the worst first.
pub fn learned_all_said(world: &World, creature: EntityId) -> Option<String> {
    let list = super::stacks::learned_of(world, creature);
    if list.is_empty() {
        return None;
    }
    let mut parts: Vec<&str> = list
        .iter()
        .rev()
        .map(|t| learned_said(super::stacks::learned_key(*t)))
        .collect();
    let first = parts.remove(0);
    Some(if parts.is_empty() {
        first.to_string()
    } else {
        format!(
            "{first}, and before that {}",
            parts
                .iter()
                .map(|p| p.trim_start_matches("it has learned "))
                .collect::<Vec<_>>()
                .join(" and ")
        )
    })
}

/// Whether a creature holds a memory of felling `actor`.
pub fn holds_fall_of(world: &World, creature: EntityId, actor: &str) -> bool {
    let want = format!("felling {actor}");
    super::mind::window_of(world, creature).is_some_and(|w| {
        world
            .store
            .children(w)
            .filter(|e| e.kind == "chunk")
            .any(|e| plain_str(world, e.id, super::CHUNK, "source") == Some(want.as_str()))
    })
}

/// D128 a (David, 12-08): a fall is also a debt. What a creature still holds of a
/// name it felled: the creature, what that memory is worth now, and whether it is the
/// most the creature holds (a creature felled gives up the memory worth most).
pub fn debts(world: &World, actor: &str) -> Vec<(EntityId, f64, bool)> {
    let want = format!("felling {actor}");
    let now = world.now();
    let mut out: Vec<(EntityId, f64, bool)> = world
        .store
        .of_kind("creature")
        .filter_map(|c| {
            let w = super::mind::window_of(world, c.id)?;
            let (mut mine, mut most) = (0.0f64, 0.0f64);
            for e in world.store.children(w).filter(|e| e.kind == "chunk") {
                let v = world
                    .store
                    .read_field(e.id, super::CHUNK, "value", now)
                    .ok()
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0);
                most = most.max(v);
                if plain_str(world, e.id, super::CHUNK, "source") == Some(want.as_str()) {
                    mine = mine.max(v);
                }
            }
            (mine >= 1.0).then_some((c.id, mine, mine >= most))
        })
        .collect();
    out.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    out
}

/// How many falls of this name's a creature still holds a memory of, and what the
/// others are worth together beside the one worth most (Watch 68: "the 36 the
/// picnicker holds of mine" was 32, 30, 23 and 20 in one visit, with two more falls
/// to it and a felling that gave one back: each fall is a memory of its own, each
/// fades, and a felling gives back the one worth most).
fn debt_others(world: &World, actor: &str, creature: EntityId) -> (usize, f64) {
    let want = format!("felling {actor}");
    let now = world.now();
    let Some(w) = super::mind::window_of(world, creature) else {
        return (0, 0.0);
    };
    let mut vs: Vec<f64> = world
        .store
        .children(w)
        .filter(|e| e.kind == "chunk")
        .filter(|e| plain_str(world, e.id, super::CHUNK, "source") == Some(want.as_str()))
        .filter_map(|e| {
            world
                .store
                .read_field(e.id, super::CHUNK, "value", now)
                .ok()
                .and_then(|v| v.as_f64())
        })
        .filter(|v| *v >= 1.0)
        .collect();
    vs.sort_by(|a, b| b.total_cmp(a));
    (vs.len().saturating_sub(1), vs.iter().skip(1).sum())
}

/// D131 a (David, 12-09): what fells a name comes up for it. A holder that has come
/// up: `{creature, name, for, from, to, room_name, until, holds}`. Public.
pub const CAME_UP: &str = "disremembered.debt.came_up";
/// How long it waits where it came up to.
pub const UP_FOR_MS: i64 = 60 * 60 * 1000;

fn came_up_lately(world: &World) -> std::sync::Arc<Vec<std::sync::Arc<foxing_log::Event>>> {
    super::lately::events(world, CAME_UP)
}

/// Whether this creature has come up for a name and is still up: waiting its hour,
/// or the hour done and not yet gone home (the next business tick takes it). While
/// it is, it hunts nobody and walks nowhere. The milliseconds left of its wait.
pub fn waiting_up(world: &World, creature: EntityId) -> Option<i64> {
    let now = world.now().0;
    let ev = came_up_lately(world);
    let e = ev
        .iter()
        .rev()
        .find(|e| e.payload["creature"] == creature.0)?;
    let until = e.payload["until"].as_i64()?;
    let still_there = world
        .store
        .entity(creature)
        .and_then(|c| c.parent)
        .map(|r| r.0)
        == e.payload["to"].as_u64();
    still_there.then_some((until - now).max(0))
}

/// D131 a: once a day, a holder behind a door this name can no longer reach comes
/// up its own road to the deepest room the name can still enter, and waits an hour.
/// Called as the name comes back; the sentence is for its welcome.
pub fn come_up(world: &mut World, actor: &str) -> Option<String> {
    let f = super::find_citizen(world, actor)?;
    let level = super::memory::level(world, f.window);
    let now = world.now().0;
    let threshold = super::rooms::room_by_key(world, "threshold")?;
    for (c, v, _) in debts(world, actor) {
        let Some(at) = world.store.entity(c).and_then(|e| e.parent) else {
            continue;
        };
        // Only one the door keeps the name from, with a name of its own (it has
        // business, and goes home by it), not in a fight, and not up already.
        if !super::rooms::gate_of(world, at).is_some_and(|need| need > level)
            || super::mind::name(world, c).is_none()
            || super::combat::fought_by(world, c).is_some()
            || waiting_up(world, c).is_some()
        {
            continue;
        }
        // Once a day for a name.
        if came_up_lately(world)
            .iter()
            .any(|e| e.payload["creature"] == c.0 && e.payload["for"] == actor)
        {
            continue;
        }
        // The deepest room the name can still enter, on the road from the Threshold
        // down to where the holder stands: every door on the way to it is one the
        // name's level opens (a room past a door it cannot pass is no room it can
        // enter, though that room itself asks nothing).
        let Some(path) = super::errand::route(world, threshold, at) else {
            continue;
        };
        let mut room = threshold;
        let mut to = None;
        for via in &path {
            let Some(next) = super::rooms::exits_of(world, room).get(via).copied() else {
                break;
            };
            let open = super::rooms::gate_of(world, next).map_or(true, |need| need <= level);
            let public = world.store.entity(next).is_some_and(|e| e.owner.is_none())
                && !super::plain_bool(world, next, ROOM, "hidden");
            if !open || !public || next == at {
                break;
            }
            room = next;
            to = Some(room);
        }
        // (Not the Threshold itself: a new name's first room is nobody's to wait in.)
        let Some(to) = to.filter(|r| *r != threshold) else {
            continue;
        };
        if super::life::home_of(world, c).is_none() {
            let _ = super::life::set_home(world, c, at);
        }
        let who = killer_said(world, c);
        let room_name = plain_str(world, to, ROOM, "name")
            .unwrap_or("a room")
            .to_string();
        super::combat::narrate_room(
            world,
            c,
            &format!("{who} goes up, with something of {actor}'s to answer for."),
        );
        world
            .record(
                Actor::Driver,
                foxing_store::StoreEvent::EntityMoved {
                    id: c,
                    parent: Some(to),
                },
            )
            .ok()?;
        let until = now + UP_FOR_MS;
        let _ = world.note(
            Actor::Driver,
            CAME_UP,
            json!({"creature": c.0, "name": who, "for": actor, "from": at.0, "to": to.0, "room_name": room_name, "until": until, "holds": v}),
        );
        super::combat::narrate_room(
            world,
            c,
            &format!("{who} comes up from below and waits, hunting nobody: it holds something of {actor}'s."),
        );
        return Some(format!(
            "{who} has come up to {room_name} for you, and has your {v:.0}: it waits there until {}, hunting nobody, and then goes home. Felled, it gives that back.",
            super::exchange::clock_in(world, UP_FOR_MS)
        ));
    }
    None
}

/// The hour is done: one that came up goes home, in one step (it does not hunt its
/// way back down through rooms it has no business in).
pub fn go_home(world: &mut World) -> Result<(), String> {
    let now = world.now().0;
    let due: Vec<(EntityId, EntityId)> = came_up_lately(world)
        .iter()
        .filter(|e| e.payload["until"].as_i64().is_some_and(|u| u <= now))
        .filter_map(|e| {
            Some((
                EntityId(e.payload["creature"].as_u64()?),
                EntityId(e.payload["to"].as_u64()?),
            ))
        })
        .collect();
    for (c, to) in due {
        if world.store.entity(c).and_then(|e| e.parent) != Some(to)
            || super::combat::fought_by(world, c).is_some()
        {
            continue;
        }
        let home = super::life::home_of(world, c).filter(|h| world.store.entity(*h).is_some());
        let Some(home) = home.filter(|h| *h != to) else {
            continue;
        };
        let who = killer_said(world, c);
        super::combat::narrate_room(
            world,
            c,
            &format!("{who} has waited its hour, and goes back down with what it holds."),
        );
        world
            .record(
                Actor::Driver,
                foxing_store::StoreEvent::EntityMoved {
                    id: c,
                    parent: Some(home),
                },
            )
            .map_err(|e| e.to_string())?;
        super::combat::narrate_room(
            world,
            c,
            &format!("{who} comes back down, and takes up its place."),
        );
    }
    Ok(())
}

/// The same, in a sentence: who holds what of this name's, and where.
pub fn debt_said(world: &World, actor: &str) -> Option<String> {
    let said: Vec<String> = debts(world, actor)
        .into_iter()
        .take(2)
        .map(|(c, v, most)| {
            let room = world
                .store
                .entity(c)
                .and_then(|e| e.parent)
                .and_then(|r| plain_str(world, r, super::ROOM, "name"))
                .unwrap_or("a room no sign points to")
                .to_string();
            // (Watch 64, the returner: "the world told me exactly what I was owed and
            // then exactly that I could not collect it": the Ossuary's door is for
            // level 250, and a name back at 32 was sent to look. Whether the fight is
            // the name's as it stands is said with the debt, and that the debt fades.)
            let reach = super::find_citizen(world, actor)
                .zip(world.store.entity(c).and_then(|e| e.parent))
                .and_then(|(f, at)| {
                    let level = super::memory::level(world, f.window);
                    match super::rooms::gate_of(world, at) {
                        Some(need) if need > level => Some(format!(
                            ". That room's door is for level {need:.0} or so and you hold {level:.0}: not your fight as you stand, so it is a debt to collect soon or to let go"
                        )),
                        _ if matches!(
                            super::combat::sized_up_hunt(world, f.citizen, f.window, at),
                            Some((_, _, true))
                        ) =>
                        {
                            Some(". Sized up as you stand, that room is not your fight yet".to_string())
                        }
                        _ => None,
                    }
                })
                .unwrap_or_default();
            // D131 a: one that has come up for the name is said to have.
            let room = match waiting_up(world, c) {
                Some(ms) if ms > 0 => format!(
                    "{room}, where it has come up for you and waits until {}",
                    super::exchange::clock_in(world, ms)
                ),
                _ => room,
            };
            // (Watch 68: one figure, and what moves it.)
            let (others, rest) = debt_others(world, actor, c);
            let more = match others {
                0 => String::new(),
                1 => format!(" at one fall, and {rest:.0} more from another"),
                n => format!(" at one fall, and {rest:.0} more from {n} others"),
            };
            // (Watch 69, the returner: "the creature I swore to fight was gone and
            // nothing said so… Teague is never named". A holder whose name has
            // failed since is said by the name it had.)
            let was = super::mind::former(world, c)
                .map(|n| {
                    let n = n.split(' ').next().unwrap_or(&n).to_string();
                    format!(" (it was {n} when it felled you: the name has failed since and gone back to the Register, and it answers to its kind)")
                })
                .unwrap_or_default();
            format!(
                "{}{was} holds {v:.0} of what it took from you{more}, in {room}: felled, it gives {}{reach}",
                killer_said(world, c),
                if most {
                    "that back"
                } else {
                    "up the most it holds first, which is another's"
                }
            )
        })
        .collect();
    // (Watch 69: "about 200 words of debt text before the room". What moves the
    // figure is said once, after the last of them.)
    (!said.is_empty()).then(|| {
        format!(
            "{} (what one holds fades as any memory does, so a figure falls by the hour; a felling gives back one fall's memory, the one worth most)",
            said.join("; ")
        )
    })
}

/// The ordinal of a fall of the night.
pub fn ordinal(n: u32) -> &'static str {
    match n {
        1 => "first",
        2 => "second",
        3 => "third",
        4 => "fourth",
        5 => "fifth",
        6 => "sixth",
        _ => "umpteenth",
    }
}

/// The epitaph for a fall: from the pool when there is one, else the built-in few,
/// chosen by how many times this name has fallen, so the same name does not read the
/// same line twice running.
pub fn epitaph(
    world: &World,
    actor: &str,
    ever: usize,
    killer: Option<EntityId>,
    room: Option<EntityId>,
    lost: f64,
    fall: u32,
) -> String {
    let pool = super::namery::epitaphs(world);
    let list: Vec<String> = if pool.is_empty() {
        BUILT_IN.iter().map(|s| s.to_string()).collect()
    } else {
        pool
    };
    let line = &list[(ever + actor.len()) % list.len()];
    // The slot carries its article ("the hollow", "Vellic the wispling"), and the
    // line is capitalized after filling, so a slot may open a sentence.
    let killer_slot = killer
        .map(|k| killer_said(world, k))
        .unwrap_or_else(|| "the world".to_string());
    let room_said = room
        .and_then(|r| plain_str(world, r, ROOM, "name"))
        .unwrap_or("the dark")
        .to_string();
    let filled = line
        .replace("{killer}", &killer_slot)
        .replace("{room}", &room_said)
        .replace("{lost}", &format!("{lost:.0}"))
        .replace("{fall}", ordinal(fall))
        .replace("{name}", actor);
    let mut chars = filled.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
        None => filled,
    }
}

/// What a name kept through the fall, for the screen: rooms, named creatures, things.
pub fn kept(world: &World, actor: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for e in world.store.entities() {
        match e.kind.as_str() {
            "room" if e.owner.as_deref() == Some(actor) => {
                if let Some(n) = plain_str(world, e.id, ROOM, "name") {
                    out.push(n.to_string());
                }
            }
            "creature" if super::mind::keepers(world, e.id).iter().any(|k| k == actor) => {
                if let Some(n) = super::mind::name(world, e.id) {
                    out.push(n);
                }
            }
            // (Held by you still: one you made and sold, gave or spent is not
            // "still yours", Watch 28.)
            "item"
                if plain_str(world, e.id, ITEM, "made_by") == Some(actor)
                    && e.parent
                        .and_then(|p| world.store.entity(p))
                        .is_some_and(|p| p.owner.as_deref() == Some(actor)) =>
            {
                out.push(super::craft::display(world, e.id));
            }
            _ => {}
        }
        if out.len() >= 6 {
            break;
        }
    }
    out
}
