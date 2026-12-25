//! Who is here, and who the room still remembers.
//!
//! A citizen who stops acting is not removed; after [`crate::world::ABSENCE`] the room
//! disremembers them: their body is marked gone (`here: false`), creatures lose interest,
//! `look` lists them under "Remembered here" while the room's `trace` of them lasts, and
//! then not at all. The entity stays where it stood, so their next action is an arrival
//! back into the same room, as far as anything that hunts there is concerned.
//!
//! Names fade too. From the moment a citizen goes quiet their name is remembered at 1,
//! halving every [`name_half_life`] (ten days unless `FOXING_NAME_HALF_LIFE_DAYS` says
//! otherwise); below [`NAME_FORGOTTEN`], thirty days without a word, the world forgets
//! them: the citizen and everything under them (window, palace, chunks, words waiting
//! for them) are removed, the record says so, and the name is free for whoever takes it
//! next. What they dug stays, with their name on it as the digger. A citizen who is
//! here cannot fade; one who returns after a long absence is told how close it was.

use super::{plain_str, CITIZEN};
use crate::world::{World, ABSENCE};
use foxing_log::Actor;
use foxing_store::{EntityId, Field, StoreEvent};
use foxing_time::{Curve, Duration, TimedValue};
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::OnceLock;

pub const PRESENCE: &str = "disremembered.presence";
/// The public record of a citizen going quiet: `{actor, room, name}`.
pub const DEPARTED: &str = "disremembered.departed";
/// Below this, the room no longer lists a gone citizen at all.
pub const FORGOTTEN: f64 = super::building::FADED;

static TRACE_HALF_LIFE: OnceLock<Duration> = OnceLock::new();
static NAME_HALF_LIFE: OnceLock<Duration> = OnceLock::new();

/// The public record of a name the world forgot: `{actor, name, room, quiet_ms}`.
pub const FORGOTTEN_NAME: &str = "disremembered.forgotten";
/// Below this, a gone citizen's name is forgotten: three half-lives.
pub const NAME_FORGOTTEN: f64 = 0.125;
/// Below this, a returning citizen is told the world had nearly forgotten them.
const NEARLY: f64 = 0.5;
/// A return within this of going quiet continues the session rather than starting one
/// (ten minutes, as the welcome's "You were away": Watch 176, two seats, "+205.9 since
/// you came" and "Here 40m" on a return the welcome had just called 22 minutes away).
pub const RESUME: Duration = Duration(10 * 60 * 1000);

fn name_half_life() -> Duration {
    *NAME_HALF_LIFE.get_or_init(|| {
        let days: f64 = crate::env::var("FOXING_NAME_HALF_LIFE_DAYS")
            .and_then(|s| s.parse().ok())
            .filter(|d: &f64| *d > 0.0)
            .unwrap_or(10.0);
        Duration((days * 86_400_000.0) as i64)
    })
}

/// How well the world still remembers a gone citizen's name, 0 to 1; `None` while they
/// are here. Computed from when they went quiet, on the name's half-life.
pub fn faint(world: &World, citizen: EntityId) -> Option<f64> {
    if is_here(world, citizen) {
        return None;
    }
    let gone_at = match world
        .store
        .entity(citizen)
        .and_then(|e| e.components.get(PRESENCE))
        .and_then(|c| c.fields.get("gone_at"))
    {
        Some(Field::Plain(v)) => v.as_i64()?,
        _ => return None,
    };
    let elapsed = world.now().since(foxing_time::Timestamp(gone_at)).0.max(0) as f64;
    Some(0.5f64.powf(elapsed / name_half_life().0 as f64))
}

/// The world forgets a citizen: the entity and all under it go, the record says so,
/// and the name is free.
pub fn forget(world: &mut World, citizen: EntityId) -> Result<(), String> {
    let Some(e) = world.store.entity(citizen) else {
        return Ok(());
    };
    let actor = e.owner.clone().unwrap_or_default();
    let room = e.parent.map(|r| r.0);
    let name = plain_str(world, citizen, CITIZEN, "name")
        .unwrap_or(actor.as_str())
        .to_string();
    // D35: a passing name's leaving is on the record and is not news for the
    // operator's channel (a load test of fifty sent fifty notices in ten seconds).
    let passing = super::is_passing(world, citizen);
    let quiet_ms = match e
        .components
        .get(PRESENCE)
        .and_then(|c| c.fields.get("gone_at"))
    {
        Some(Field::Plain(v)) => v
            .as_i64()
            .map(|t| world.now().since(foxing_time::Timestamp(t)).0),
        _ => None,
    };
    world
        .record(Actor::Driver, StoreEvent::EntityRemoved { id: citizen })
        .map_err(|e| e.to_string())?;
    world.depart(&actor);
    let _ = world.note(
        Actor::Driver,
        FORGOTTEN_NAME,
        json!({"actor": actor, "name": name, "room": room, "quiet_ms": quiet_ms}),
    );
    if !passing {
        world.notice(format!("The world forgot **{name}**; the name is free."));
        // D85 c: what it did not manage to forget walks in the Ossuary.
        super::age::raise_revenant(world, &name)?;
    }
    Ok(())
}

/// How long a passing name outlives its last word.
pub const PASSING_LIFE: Duration = Duration(3_600_000);

/// How long a gone citizen has been quiet, if gone.
fn quiet_for(world: &World, citizen: EntityId) -> Option<Duration> {
    if is_here(world, citizen) {
        return None;
    }
    match world
        .store
        .entity(citizen)
        .and_then(|e| e.components.get(PRESENCE))
        .and_then(|c| c.fields.get("gone_at"))
    {
        Some(Field::Plain(v)) => v
            .as_i64()
            .map(|t| world.now().since(foxing_time::Timestamp(t))),
        _ => None,
    }
}

/// Every gone citizen whose name has faded below [`NAME_FORGOTTEN`] is forgotten; a
/// passing name, an hour after it went quiet.
pub fn forget_sweep(world: &mut World) -> Result<(), String> {
    let faded: Vec<EntityId> = world
        .store
        .of_kind("citizen")
        .filter(|e| {
            if super::is_passing(world, e.id) {
                quiet_for(world, e.id).is_some_and(|d| d.0 >= PASSING_LIFE.0)
            } else {
                faint(world, e.id).is_some_and(|f| f < NAME_FORGOTTEN)
            }
        })
        .map(|e| e.id)
        .take(MOST_A_TICK)
        .collect();
    for id in faded {
        forget(world, id)?;
    }
    Ok(())
}

fn trace_half_life() -> Duration {
    *TRACE_HALF_LIFE.get_or_init(|| Duration::seconds(3600))
}

/// Present unless marked gone. A citizen from before presence existed is here.
pub fn is_here(world: &World, citizen: EntityId) -> bool {
    !matches!(
        world
            .store
            .entity(citizen)
            .and_then(|e| e.components.get(PRESENCE))
            .and_then(|c| c.fields.get("here")),
        Some(Field::Plain(serde_json::Value::Bool(false)))
    )
}

/// How well the room still remembers a gone citizen, 0 to 1; `None` while they are here.
pub fn trace(world: &World, citizen: EntityId) -> Option<f64> {
    if is_here(world, citizen) {
        return None;
    }
    world
        .store
        .read_field(citizen, PRESENCE, "trace", world.now())
        .ok()
        .and_then(|v| v.as_f64())
}

/// The door the presence component records, if any.
pub fn door_field(world: &World, citizen: EntityId) -> Option<String> {
    match world
        .store
        .entity(citizen)
        .and_then(|e| e.components.get(PRESENCE))
        .and_then(|c| c.fields.get("door"))
    {
        Some(Field::Plain(serde_json::Value::String(d))) => Some(d.clone()),
        _ => None,
    }
}

/// A citizen is here, by a door: written at a first arrival so the room can say so.
pub fn mark_here(
    world: &mut World,
    actor: &str,
    citizen: EntityId,
    door: &str,
) -> Result<(), String> {
    set_with_door(world, actor, citizen, true, Some(door))
}

fn set(world: &mut World, actor: &str, citizen: EntityId, here: bool) -> Result<(), String> {
    let door = world.door_of(actor).map(str::to_string);
    set_with_door(world, actor, citizen, here, door.as_deref())
}

fn set_with_door(
    world: &mut World,
    actor: &str,
    citizen: EntityId,
    here: bool,
    door: Option<&str>,
) -> Result<(), String> {
    let now = world.now();
    // Keep what else the component holds (the inbox cursor); a ComponentSet replaces it.
    let mut fields: BTreeMap<String, Field> = world
        .store
        .entity(citizen)
        .and_then(|e| e.components.get(PRESENCE))
        .map(|c| c.fields.clone())
        .unwrap_or_default();
    fields.insert("here".into(), Field::Plain(json!(here)));
    fields.insert(
        "door".into(),
        Field::Plain(door.map(|d| json!(d)).unwrap_or(serde_json::Value::Null)),
    );
    if here {
        fields.insert(
            "trace".into(),
            Field::Timed(TimedValue::new(0.0, now, Curve::Constant)),
        );
        // Back from being gone: how long it was, kept until the first reply says so.
        let was_gone = fields
            .get("gone_at")
            .is_some_and(|g| matches!(g, Field::Plain(v) if v.as_f64().is_some_and(|x| x > 0.0)));
        if was_gone {
            let last = match fields.get("last_act_at") {
                Some(Field::Plain(v)) => v.as_i64(),
                _ => None,
            };
            if let Some(last) = last {
                fields.insert("back_after".into(), Field::Plain(json!(now.0 - last)));
            }
        }
        fields.insert("gone_at".into(), Field::Plain(serde_json::Value::Null));
    } else {
        fields.insert(
            "trace".into(),
            Field::Timed(TimedValue::new(
                1.0,
                now,
                Curve::Exponential {
                    half_life: trace_half_life(),
                },
            )),
        );
        fields.insert("gone_at".into(), Field::Plain(json!(now.0)));
        // The last act before the room forgot them: `session` says "back after N
        // quiet" from it (R116).
        fields.insert(
            "last_act_at".into(),
            Field::Plain(json!(acted(world, actor, citizen)
                .map(|t| t.0)
                .unwrap_or(now.0))),
        );
    }
    world
        .record(
            Actor::Citizen(actor.to_string()),
            StoreEvent::ComponentSet {
                id: citizen,
                component: PRESENCE.into(),
                fields,
            },
        )
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// When a citizen was last here: now if they are, else when the room disremembered
/// them; None for one the world has never seen act.
pub fn last_seen(world: &World, citizen: EntityId) -> Option<i64> {
    if is_here(world, citizen) {
        return Some(world.now().0);
    }
    match world
        .store
        .entity(citizen)
        .and_then(|e| e.components.get(PRESENCE))
        .and_then(|c| c.fields.get("gone_at"))
    {
        Some(Field::Plain(v)) => v.as_i64(),
        _ => None,
    }
}

/// The room disremembers a citizen who has gone quiet. Any fight ends without a blow.
pub fn depart(world: &mut World, actor: &str, citizen: EntityId) -> Result<(), String> {
    if !is_here(world, citizen) {
        return Ok(());
    }
    super::combat::leave_fight(world, actor, citizen)?;
    set(world, actor, citizen, false)?;
    world.depart(actor);
    // A citizen who asked for PTO gets it now, in their absence.
    super::begin_pto(world, actor, citizen).map_err(|e| e.to_string())?;
    // D133 b: and a kept name's best of the visit is put by for it.
    super::nightkeep::put_by(world, actor)?;
    let room = world.store.entity(citizen).and_then(|e| e.parent);
    let name = plain_str(world, citizen, CITIZEN, "name")
        .unwrap_or(actor)
        .to_string();
    // The footprint's numbers go with the departure: a return compares.
    let footprint = super::footprint::snapshot(world, actor);
    let _ = world.note(
        Actor::Citizen(actor.to_string()),
        DEPARTED,
        json!({"actor": actor, "room": room.map(|r| r.0), "name": name, "footprint": footprint}),
    );
    Ok(())
}

/// A gone citizen acts again: they are here, and whatever hunts here notices.
pub fn returned(world: &mut World, actor: &str) -> Result<(), String> {
    let Some(f) = super::find_citizen(world, actor) else {
        return Ok(());
    };
    if is_here(world, f.citizen) {
        // A name that never had a session (new, or from before sessions): this is it.
        if super::plain_num(world, f.citizen, super::CITIZEN, "session_at").is_none() {
            super::session::begin(world, actor)?;
        }
        return Ok(());
    }
    let nearly =
        !super::is_passing(world, f.citizen) && faint(world, f.citizen).is_some_and(|v| v < NEARLY);
    // A short silence is a pause, not a leaving: a visitor who waited five minutes for
    // the strike came back to "Here 19s" and a session summary that had forgotten the
    // half hour before it. The session goes on across a gap of up to [`RESUME`].
    // (Watch 177: back after 13 minutes, "-12.5 since you came" and "here 17m": the
    // gap was counted from when the room let the name go, five minutes after its
    // last word. It is counted from the last word, as the welcome counts it.)
    let quiet_since = super::plain_num(world, f.citizen, PRESENCE, "last_act_at")
        .map(|t| t as i64)
        .filter(|t| *t > 0)
        .or_else(|| last_seen(world, f.citizen));
    let paused = quiet_since.is_some_and(|t| world.now().0 - t < RESUME.0)
        && super::plain_num(world, f.citizen, super::CITIZEN, "session_at").is_some();
    set(world, actor, f.citizen, true)?;
    // A session begins: `session` reads what happens from here.
    if !paused {
        super::session::begin(world, actor)?;
    }
    if nearly {
        super::combat::narrate(
            world,
            actor,
            "The world had nearly forgotten you. A name unspoken for thirty days is forgotten; yours was close.",
        );
    }
    if let Some(room) = world.store.entity(f.citizen).and_then(|e| e.parent) {
        super::combat::on_arrival(world, actor, f.citizen, room)?;
        super::building::visited(world, room)?;
        // R127: the chalk tally counts a name that arrives through the gate as
        // one that walks in (the Watch's own names were missing from it).
        if !paused {
            super::building::came_through(world, room, actor)?;
        }
        super::talk::greet(world, actor, room);
    }
    // (Watches 173 and 174, three seats: "+344.2 since you came" on arriving,
    // the whole level: a session's first level was read before what was kept for
    // the name was put back in its window.) Read again, with the window whole.
    if !paused {
        super::session::level_now(world, actor)?;
    }
    Ok(())
}

/// S15: how many names one tick sees off, or forgets. A crowd that goes quiet
/// together (five hundred names a quarter of an hour after a restart, which counts
/// everyone quiet since it started) was all seen off in one tick, under the world's
/// lock: ten seconds in which nothing was answered. The rest wait for the next ticks.
pub const MOST_A_TICK: usize = 12;

/// When a name last acted: as the process heard it, or, of a name it has not heard
/// since it started, as its citizen keeps it (to the minute).
fn acted(world: &World, actor: &str, citizen: EntityId) -> Option<foxing_time::Timestamp> {
    world.last_active(actor).or_else(|| {
        match world
            .store
            .entity(citizen)
            .and_then(|e| e.components.get(PRESENCE))
            .and_then(|c| c.fields.get("seen_at"))
        {
            Some(Field::Plain(v)) => v.as_i64().map(foxing_time::Timestamp),
            _ => None,
        }
    })
}

/// Every citizen quiet for [`ABSENCE`] goes. A citizen the process has not heard from
/// since it started is quiet since then.
pub fn sweep(world: &mut World) -> Result<(), String> {
    let now = world.now();
    let quiet: Vec<(String, EntityId)> = world
        .store
        .of_kind("citizen")
        .filter_map(|e| e.owner.clone().map(|o| (o, e.id)))
        .filter(|(actor, id)| {
            is_here(world, *id)
                && now
                    .since(acted(world, actor, *id).unwrap_or(world.started))
                    .0
                    >= ABSENCE.0
        })
        .take(MOST_A_TICK)
        .collect();
    for (actor, id) in quiet {
        depart(world, &actor, id)?;
    }
    super::pto_sweep(world)
}

pub fn register(world: &mut World, curves: super::Curves) {
    let _ = TRACE_HALF_LIFE.set(curves.active_half_life);
    world.on_tick(Box::new(sweep));
    world.on_tick(Box::new(forget_sweep));
    world.on_arrival(Box::new(|w: &mut World, actor: &str| returned(w, actor)));
}

/// A citizen who has not acted this long is marked quiet on `look`.
pub const QUIET_MS: i64 = 5 * 60 * 1000;

/// A citizen as the room writes them: the name, then whether the name is passing and
/// which door they are here by, so a human at a keyboard reads as one.
pub fn describe_citizen(world: &World, citizen: EntityId, name: &str) -> String {
    let mut notes = Vec::new();
    if super::is_passing(world, citizen) {
        notes.push("passing".to_string());
    }
    if is_here(world, citizen) {
        let field = match world
            .store
            .entity(citizen)
            .and_then(|e| e.components.get(PRESENCE))
            .and_then(|c| c.fields.get("door"))
        {
            Some(Field::Plain(serde_json::Value::String(d))) => Some(d.clone()),
            _ => None,
        };
        let door = field.or_else(|| world.door_of(name).map(str::to_string));
        if let Some(label) = door.as_deref().and_then(World::door_label) {
            notes.push(label.to_string());
        }
        // Quiet five minutes: said, so a tell that will not be answered is not sent
        // to a wall; and whom they are fighting, so a partner's word can be checked.
        if let Some(t) = world.last_active(name) {
            let quiet = world.now().since(t).0;
            if quiet >= QUIET_MS {
                notes.push(format!("quiet {}", super::combat::human(quiet)));
            }
        }
        if let Some(foe) = super::combat::engaged_with(world, citizen) {
            notes.push(format!("fighting {}", super::mind::display(world, foe)));
        }
    }
    let mut shown = if notes.is_empty() {
        name.to_string()
    } else {
        format!("{name} ({})", notes.join(", "))
    };
    // A standing greeting is part of who they are to a newcomer: it is how the room
    // says this person is here to be spoken to.
    if is_here(world, citizen) {
        if let Some(g) = super::plain_str(world, citizen, super::CITIZEN, "greeting") {
            shown.push_str(&format!(", who greets arrivals: \"{g}\""));
        }
    }
    shown
}

/// `look`'s split of the citizens in a room: those here, and those the room still
/// remembers (with how well), gone ones below [`FORGOTTEN`] left out.
pub fn split(world: &World, room: EntityId, me: &str) -> (Vec<String>, Vec<(String, f64)>) {
    let mut here = Vec::new();
    let mut remembered = Vec::new();
    for e in world.store.children(room).filter(|e| e.kind == "citizen") {
        let Some(name) = plain_str(world, e.id, CITIZEN, "name") else {
            continue;
        };
        if name == me || super::company::is_service(name) {
            continue;
        }
        let shown = describe_citizen(world, e.id, name);
        match trace(world, e.id) {
            None => here.push((
                super::holding_of(world, e.owner.as_deref().unwrap_or(name)),
                !super::is_passing(world, e.id),
                shown,
            )),
            Some(t) if t >= FORGOTTEN => remembered.push((shown, t)),
            Some(_) => {}
        }
    }
    // D36: a crowd is said best remembered first (what each holds; a kept name
    // before a passing one), and `look` says fifty of it and counts the rest.
    here.sort_by(|a, b| {
        b.0.partial_cmp(&a.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(b.1.cmp(&a.1))
    });
    let here = here.into_iter().map(|h| h.2).collect();
    (here, remembered)
}
