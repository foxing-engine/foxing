//! Travelers (David, 12-06): others who come through as Morphos does.
//!
//! One at a time, every half hour to an hour, for half an hour, a traveler stands in whichever
//! room has the most people in it (the Threshold when none has). Each is spoken to
//! with `tell <its handle> "..."`, and each has one thing it does:
//!
//! - **the crier**, Mnemosthwaite Pfyffe-Xzough: cries the news and one thing for
//!   each name present to do next; tips a name that spells its name right, once a day.
//! - **the Tallyman**: pays a little against the most that has faded from one memory
//!   you still hold, once a day.
//! - **the Pedlar**: the Souvenir Shop's shelves, wherever it stands (`buy`, `sell`).
//! - **the Cartographer's Apprentice**: inks your map, so every room on it is as
//!   fresh as if you stood in it now, once a day.
//! - **the Gleaner** (the Lean Weeks): two things creatures leave, for one you name.
//! - **the Vigil-Keeper** (the Long Night's Keeping): nothing hunts where it stands;
//!   it carries a line from each visitor to the next room it keeps.
//! - **the Dregs-Taster** (the Year's Lees): your oldest memory fades half as fast.
//! - **the Understudy** (the week after the Night of One Story): pays for a retelling.
//!
//! On the record: `disremembered.traveler_came`, `traveler_went`, `traveler_heard`.

use super::{plain_str, Curves, CHUNK, ROOM};
use crate::world::World;
use foxing_log::Actor;
use foxing_registry::CommandError;
use foxing_store::{EntityId, Field, StoreEvent};
use foxing_time::Duration;
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub const TRAVELER: &str = "disremembered.traveler";
pub const CAME: &str = "disremembered.traveler_came";
pub const WENT: &str = "disremembered.traveler_went";
pub const HEARD: &str = "disremembered.traveler_heard";
pub const JOB_COME: &str = "disremembered.traveler_come";
pub const JOB_GO: &str = "disremembered.traveler_go";

/// How long one stays, and how long between one going and the next coming.
pub const STAY_MS: i64 = 30 * 60 * 1000;
/// D107 a (by policy, 12-08): half an hour to an hour, where it was one to two;
/// two Watches of fifty minutes met one traveler between them.
pub const COME_LOW_MS: i64 = 30 * 60 * 1000;
pub const COME_HIGH_MS: i64 = 60 * 60 * 1000;

pub const CRIER_NAME: &str = "Mnemosthwaite Pfyffe-Xzough";

pub struct Kind {
    pub key: &'static str,
    /// As it is named in a line: "the Tallyman".
    pub name: &'static str,
    /// What `tell` knows it by.
    pub handles: &'static [&'static str],
    /// The almanac season it comes in, if it keeps to one.
    pub season: Option<&'static str>,
    /// What it looks like, and what to say to it.
    pub line: &'static str,
}

/// What a traveler looks like and what to say to it, as the day stands: the Pedlar
/// keeps the shop's days, and on one it does not trade says so.
fn line_of(world: &World, k: &Kind) -> String {
    match super::life::holiday(world) {
        Some(h) if k.key == "pedlar" => format!(
            "a pedlar under a frame of other people's things, roped shut today: it keeps the Souvenir Shop's days, and the shop does not trade on {h}. `buy` and `sell` work here when the day turns"
        ),
        _ => k.line.to_string(),
    }
}

pub const KINDS: &[Kind] = &[
    Kind { key: "crier", name: "the crier", handles: &["crier", "mnemosthwaite", "town crier"], season: None,
        line: "a town crier with a bell and a name nobody can say, Mnemosthwaite Pfyffe-Xzough. It cries the news and one thing for you to do. Say its name back to it, spelled right, and it tips you (`tell crier \"...\"`)" },
    Kind { key: "tallyman", name: "the Tallyman", handles: &["tallyman", "tally"], season: None,
        line: "a thin clerk with a ledger of what has faded today. Tell it anything and it pays a little against the most that has faded from one memory you hold, once a day (`tell tallyman \"...\"`)" },
    Kind { key: "pedlar", name: "the Pedlar", handles: &["pedlar", "peddler"], season: None,
        line: "a pedlar under a frame of other people's things: the Souvenir Shop's shelves, wherever it stands. `buy` and `sell` work here as they do over the counter" },
    Kind { key: "apprentice", name: "the Cartographer's Apprentice", handles: &["apprentice", "cartographer"], season: None,
        line: "a cartographer's apprentice, lost, with a pot of ink. Tell it anything and it inks your map: every room on it as fresh as if you stood there now, once a day (`tell apprentice \"...\"`)" },
    Kind { key: "gleaner", name: "the Gleaner", handles: &["gleaner"], season: Some("lean-weeks"),
        line: "a gleaner with a sack, who comes in the Lean Weeks. It takes two things creatures leave behind and gives one you name (`tell gleaner \"rag thread\"`)" },
    Kind { key: "vigil", name: "the Vigil-Keeper", handles: &["vigil-keeper", "vigil", "keeper of the vigil"], season: Some("long-night"),
        line: "a keeper with one lit lantern, who walks the Long Night. Nothing hunts where it stands. Give it a line to carry to the next room it keeps (`tell vigil \"...\"`)" },
    Kind { key: "taster", name: "the Dregs-Taster", handles: &["dregs-taster", "taster", "dregs"], season: Some("years-lees"),
        line: "a taster with a small cup, who comes for the Year's Lees. Tell it anything and it tastes your oldest memory, which fades half as fast after, once a day (`tell taster \"...\"`)" },
    Kind { key: "understudy", name: "the Understudy", handles: &["understudy"], season: None,
        line: "an understudy who missed the Night of One Story and wants to be told it. A retelling of a dozen words or more is paid, once a day (`tell understudy \"...\"`)" },
];

fn kind(key: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.key == key)
}

fn entity(world: &World) -> Option<EntityId> {
    world.store.of_kind("traveler").next().map(|e| e.id)
}

fn field(world: &World, name: &str) -> Option<Value> {
    let id = entity(world)?;
    match world
        .store
        .entity(id)?
        .components
        .get(TRAVELER)?
        .fields
        .get(name)?
    {
        Field::Plain(v) => Some(v.clone()),
        _ => None,
    }
}

fn write(world: &mut World, changes: Vec<(&str, Value)>) -> Result<(), String> {
    let id = entity(world).ok_or("no traveler is in the world")?;
    let mut fields = world
        .store
        .entity(id)
        .and_then(|e| e.components.get(TRAVELER))
        .map(|c| c.fields.clone())
        .unwrap_or_default();
    for (k, v) in changes {
        fields.insert(k.to_string(), Field::Plain(v));
    }
    world
        .record(
            Actor::Driver,
            StoreEvent::ComponentSet {
                id,
                component: TRAVELER.into(),
                fields,
            },
        )
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// The traveler in the world now, and the room it stands in.
pub fn present(world: &World) -> Option<(&'static Kind, EntityId)> {
    if field(world, "present") != Some(json!(true)) {
        return None;
    }
    let k = kind(field(world, "kind")?.as_str()?)?;
    let room = entity(world).and_then(|m| world.store.entity(m).and_then(|e| e.parent))?;
    Some((k, room))
}

/// Whether this kind of traveler stands in this room now.
pub fn here(world: &World, key: &str, room: EntityId) -> bool {
    present(world).is_some_and(|(k, r)| k.key == key && r == room)
}

/// Whether `arg` names a traveler (any of them, in the world or not).
pub fn named(arg: &str) -> Option<&'static Kind> {
    let a = arg.trim().trim_matches('"').to_lowercase();
    let a = a.trim_start_matches("the ");
    KINDS
        .iter()
        .find(|k| k.handles.contains(&a) || k.name.trim_start_matches("the ").to_lowercase() == a)
}

pub fn ensure(world: &mut World) -> Result<(), String> {
    if entity(world).is_none() {
        let id = world.store.allocate_id();
        world
            .record(
                Actor::Driver,
                StoreEvent::EntityCreated {
                    id,
                    kind: "traveler".into(),
                    owner: None,
                    parent: None,
                    scopes: vec![],
                },
            )
            .map_err(|e| e.to_string())?;
        let mut fields = BTreeMap::new();
        fields.insert("present".to_string(), Field::Plain(json!(false)));
        fields.insert("visits".to_string(), Field::Plain(json!(0)));
        world
            .record(
                Actor::Driver,
                StoreEvent::ComponentSet {
                    id,
                    component: TRAVELER.into(),
                    fields,
                },
            )
            .map_err(|e| e.to_string())?;
        world
            .record(
                Actor::Driver,
                StoreEvent::ComponentSet {
                    id,
                    component: super::SPRITE.into(),
                    fields: super::sprite_fields("T", "#d9c7a0", "docent"),
                },
            )
            .map_err(|e| e.to_string())?;
    }
    schedule_coming(world)
}

fn schedule_coming(world: &mut World) -> Result<(), String> {
    if present(world).is_some() {
        return Ok(());
    }
    // By the clock, not the world's roll (a boot must not move the seeded stream).
    let span = COME_HIGH_MS - COME_LOW_MS;
    let wait = COME_LOW_MS + ((world.now().0 / 6151) % 1000) * span / 1000;
    let due = world.now().plus(Duration(wait));
    world
        .schedule_once(JOB_COME, due, json!({}), |_| true)
        .map(|_| ())
}

fn busiest_room(world: &World) -> Option<EntityId> {
    let mut best: Option<(EntityId, usize)> = None;
    for e in world.store.of_kind("room") {
        let n = world
            .store
            .children(e.id)
            .filter(|c| c.kind == "citizen" && super::presence::is_here(world, c.id))
            .count();
        if n > 0 && best.map_or(true, |(_, b)| n > b) {
            best = Some((e.id, n));
        }
    }
    best.map(|(r, _)| r)
        .or_else(|| super::rooms::arrival(world))
}

fn names_in(world: &World, room: EntityId) -> Vec<String> {
    world
        .store
        .children(room)
        .filter(|c| c.kind == "citizen" && super::presence::is_here(world, c.id))
        .filter_map(|c| c.owner.clone())
        .collect()
}

/// Who may come today: the ones with no season, and the ones whose season it is.
/// The Understudy keeps the week after the Night of One Story (1 to 7 December).
pub fn eligible(world: &World) -> Vec<&'static Kind> {
    let today = super::almanac::today(world);
    KINDS
        .iter()
        .filter(|k| match (k.key, k.season) {
            ("understudy", _) => today.is_some_and(|(m, d)| m == 12 && d <= 7),
            (_, Some(s)) => super::almanac::on(world, s),
            _ => true,
        })
        .collect()
}

fn day(world: &World) -> i64 {
    world.now().0.div_euclid(86_400_000)
}

/// What the crier cries to one name: the thing most worth doing from where it stands.
fn cry(world: &World, name: &str) -> Option<String> {
    let (line, why) = super::tutorial::ideas(world, name).into_iter().next()?;
    Some(format!(
        "\"You there, {name}! {why}\" (`{}`)",
        line.trim_end_matches('"').trim()
    ))
}

/// A traveler comes: `which` by its key, or the next of those who may.
pub fn come(world: &mut World, which: Option<&str>) -> Result<(), String> {
    let Some(me) = entity(world) else {
        return Ok(());
    };
    let Some(room) = busiest_room(world) else {
        return Ok(());
    };
    let visits = field(world, "visits").and_then(|v| v.as_u64()).unwrap_or(0);
    let k = match which.and_then(kind) {
        Some(k) => k,
        None => {
            let may = eligible(world);
            if may.is_empty() {
                return schedule_coming(world);
            }
            // The season's own come twice as often as the rest.
            let mut order: Vec<&Kind> = Vec::new();
            for k in &may {
                order.push(k);
                if k.season.is_some() {
                    order.push(k);
                }
            }
            order[(visits as usize) % order.len()]
        }
    };
    world
        .record(
            Actor::Driver,
            StoreEvent::EntityMoved {
                id: me,
                parent: Some(room),
            },
        )
        .map_err(|e| e.to_string())?;
    let now = world.now().0;
    write(
        world,
        vec![
            ("present", json!(true)),
            ("kind", json!(k.key)),
            ("name", json!(k.name)),
            ("line", json!(k.line)),
            ("room", json!(room.0)),
            ("since", json!(now)),
            ("until", json!(now + STAY_MS)),
            ("visits", json!(visits + 1)),
            ("cried", json!([])),
        ],
    )?;
    let room_name = plain_str(world, room, ROOM, "name")
        .unwrap_or("a room")
        .to_string();
    let _ = world.note(Actor::Driver, CAME, json!({"kind": k.key, "name": k.name, "room": room.0, "room_name": room_name, "until": now + STAY_MS}));
    let mut said = format!(
        "Someone has come in from the road: {}. It stays half an hour.",
        line_of(world, k)
    );
    if k.key == "vigil" {
        let lines = carried(world);
        if let Some(l) = lines.last() {
            said.push_str(&format!(
                " It reads out what it was given in the last room it kept: \"{}\" ({}).",
                l["text"].as_str().unwrap_or(""),
                l["by"].as_str().unwrap_or("someone")
            ));
        }
    }
    super::combat::narrate_room(world, me, &said);
    if k.key == "crier" {
        let news = super::news::lines(world).into_iter().next();
        for name in names_in(world, room) {
            cry_to(world, &name, news.as_deref())?;
        }
    }
    let elsewhere: Vec<String> = world
        .store
        .of_kind("citizen")
        .filter(|e| e.parent != Some(room) && super::presence::is_here(world, e.id))
        .filter_map(|e| e.owner.clone())
        .collect();
    let cap = {
        let mut c = k.name.to_string();
        if let Some(f) = c.get(..1) {
            c = format!("{}{}", f.to_uppercase(), &c[1..]);
        }
        c
    };
    for name in elsewhere {
        super::combat::narrate(
            world,
            &name,
            format!("{cap} has come in from the road and stands in {room_name}, for half an hour."),
        );
    }
    world.notice(format!("**{cap}** is in {room_name} for half an hour."));
    let due = world.now().plus(Duration(STAY_MS));
    world.schedule_once(JOB_GO, due, json!({}), |_| true)?;
    Ok(())
}

fn cry_to(world: &mut World, name: &str, news: Option<&str>) -> Result<(), String> {
    let mut cried: Vec<Value> = field(world, "cried")
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default();
    if cried.iter().any(|c| c == name) {
        return Ok(());
    }
    cried.push(json!(name));
    write(world, vec![("cried", Value::Array(cried))])?;
    let Some(c) = cry(world, name) else {
        return Ok(());
    };
    let news = news
        .map(|n| format!(" \"Hear ye, more or less: {}\"", n.trim_end_matches('.')))
        .unwrap_or_default();
    super::combat::narrate(
        world,
        name,
        format!("The crier rings its bell.{news} Then, at you: {c}"),
    );
    Ok(())
}

pub fn go(world: &mut World) -> Result<(), String> {
    let Some(me) = entity(world) else {
        return Ok(());
    };
    let Some((k, room)) = present(world) else {
        return Ok(());
    };
    super::combat::narrate_room(
        world,
        me,
        &format!(
            "{} takes up what it carries and goes back out to the road.",
            {
                let mut c = k.name.to_string();
                if let Some(f) = c.get(..1) {
                    c = format!("{}{}", f.to_uppercase(), &c[1..]);
                }
                c
            }
        ),
    );
    world
        .record(
            Actor::Driver,
            StoreEvent::EntityMoved {
                id: me,
                parent: None,
            },
        )
        .map_err(|e| e.to_string())?;
    write(world, vec![("present", json!(false))])?;
    let _ = world.note(Actor::Driver, WENT, json!({"kind": k.key, "room": room.0}));
    schedule_coming(world)
}

/// A name walks into the room where one stands: the crier cries to it too.
pub fn on_arrival(world: &mut World, actor: &str, room: EntityId) -> Result<(), String> {
    if here(world, "crier", room) {
        cry_to(world, actor, None)?;
    }
    Ok(())
}

pub fn look_line(world: &World, room: EntityId) -> Option<String> {
    let (k, r) = present(world)?;
    if r != room {
        return None;
    }
    let until = field(world, "until").and_then(|v| v.as_i64()).unwrap_or(0);
    let mut c = k.name.to_string();
    if let Some(f) = c.get(..1) {
        c = format!("{}{}", f.to_uppercase(), &c[1..]);
    }
    Some(format!(
        "{c} is here: {}. It goes in {}.",
        line_of(world, k),
        super::combat::human((until - world.now().0).max(0))
    ))
}

/// Where the traveler is, for the news and for anyone asking.
pub fn whereabouts(world: &World) -> Option<String> {
    let (k, room) = present(world)?;
    Some(format!(
        "{} is in {}",
        k.name,
        plain_str(world, room, ROOM, "name").unwrap_or("a room")
    ))
}

/// The lines the Vigil-Keeper carries, oldest first.
fn carried(world: &World) -> Vec<Value> {
    field(world, "lines")
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
}

/// Whether this name has had this traveler's one thing today; and write that it has.
fn had_today(world: &World, key: &str, name: &str) -> bool {
    field(world, "told").is_some_and(|t| t[key][name].as_i64() == Some(day(world)))
}

fn mark_today(world: &mut World, key: &str, name: &str) -> Result<(), String> {
    let mut t = field(world, "told")
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}));
    if !t[key].is_object() {
        t[key] = json!({});
    }
    let d = day(world);
    // Yesterday's marks are dropped as today's are written.
    if let Some(m) = t[key].as_object_mut() {
        m.retain(|_, v| v.as_i64() == Some(d));
        m.insert(name.to_string(), json!(d));
    }
    write(world, vec![("told", t)])
}

fn spell(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphabetic())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Something said to a traveler: what it does, and what it says.
pub fn heard(
    world: &mut World,
    curves: &Curves,
    actor: &str,
    f: &super::Found,
    room: EntityId,
    k: &'static Kind,
    text: &str,
) -> Result<(String, Value), CommandError> {
    let Some((now, at)) = present(world) else {
        return Err(CommandError::precondition(format!("{} is not in the world now. A traveler comes through every half hour to an hour, to wherever the most people are; `news` says when one has.", cap(k.name))));
    };
    if now.key != k.key {
        return Err(CommandError::precondition(format!(
            "{} is not in the world now; {} is, in {}.",
            cap(k.name),
            now.name,
            plain_str(world, at, ROOM, "name").unwrap_or("a room")
        )));
    }
    if at != room {
        return Err(CommandError::precondition(format!(
            "{} is in {}, not here (`where \"{}\"`).",
            cap(k.name),
            plain_str(world, at, ROOM, "name").unwrap_or("a room"),
            plain_str(world, at, ROOM, "name").unwrap_or("a room")
        )));
    }
    let internal = |e: String| CommandError::precondition(e);
    let once = |world: &World| -> Result<(), CommandError> {
        if had_today(world, k.key, actor) {
            return Err(CommandError::precondition(format!("{} has done its one thing for you today; it will again after midnight by the world's clock.", cap(k.name))));
        }
        Ok(())
    };
    let (said, result) = match k.key {
        "crier" => {
            if spell(text) == spell(CRIER_NAME) {
                once(world)?;
                mark_today(world, k.key, actor).map_err(internal)?;
                let five = super::memory::sized(world, actor, 5.0, true);
                let c = super::memory::earn_chunk(world, actor, f.window, "saying the crier's name right", five, 0.6, curves)?;
                (format!("The crier stops ringing. \"Nobody,\" it says, \"says it.\" It presses something into your hand: a memory, {}, worth {five:.1} XP.", super::called::chunk_word(world, c)), json!({"to": "crier", "right": true, "chunk": c.0}))
            } else {
                let again = cry(world, actor).unwrap_or_default();
                (format!("\"No, no. M, N, E, M, O, S, T, H, W, A, I, T, E. Then Pfyffe, two Fs, then two more. Then Xzough, as in cough, which it is not said like. {CRIER_NAME}.\" It rings the bell once, for emphasis. {again}"), json!({"to": "crier", "right": false}))
            }
        }
        "tallyman" => {
            once(world)?;
            // The most that has faded from one memory still held.
            let lost = world
                .store
                .children(f.window)
                .filter(|e| e.kind == "chunk")
                .filter_map(|e| {
                    let size = super::plain_num(world, e.id, CHUNK, "size")?;
                    let value = world.store.read_field(e.id, CHUNK, "value", world.now()).ok()?.as_f64()?;
                    Some((size - value, plain_str(world, e.id, CHUNK, "source").unwrap_or("a memory").to_string()))
                })
                .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
            match lost {
                Some((gone, source)) if gone >= 2.0 => {
                    let pay = ((gone * 0.2).min(15.0) * 10.0).round() / 10.0;
                    mark_today(world, k.key, actor).map_err(internal)?;
                    let c = super::memory::earn_chunk(world, actor, f.window, "what the Tallyman paid against a fading", pay, 0.5, curves)?;
                    (format!("The Tallyman runs a finger down the ledger. \"{source}: {gone:.1} gone of it. The house pays back a fifth of what a memory has lost, 15 XP at most.\" It counts out a memory, {}, worth {pay:.1} XP, and strikes the line through.", super::called::chunk_word(world, c)), json!({"to": "tallyman", "lost": gone, "paid": pay, "chunk": c.0}))
                }
                _ => ("The Tallyman looks you up. \"Nothing of yours has faded by as much as two. Come back poorer.\" It has not used up your turn.".to_string(), json!({"to": "tallyman", "paid": 0})),
            }
        }
        "pedlar" if super::life::holiday(world).is_some() => (format!("The Pedlar taps the rope across the frame. \"Not on {}. Same days as the shop, same tickets, same change: come when the day has turned.\"", super::life::holiday(world).unwrap_or("a holiday")), json!({"to": "pedlar", "shut": true})),
        "pedlar" => ("The Pedlar turns so the frame faces you. \"Same tickets as the shop, same change. `buy` a thing with a memory or three; `sell` me what you carry.\"".to_string(), json!({"to": "pedlar"})),
        "apprentice" => {
            once(world)?;
            let n = super::atlas::ink(world, actor)?;
            if n == 0 {
                ("The Apprentice looks at your map. \"There is nothing on it yet. Walk somewhere and I will ink it.\" It has not used up your turn.".to_string(), json!({"to": "apprentice", "inked": 0}))
            } else {
                mark_today(world, k.key, actor).map_err(internal)?;
                (format!("The Apprentice goes over your map with the good ink: {n} room{} on it, each as fresh as if you stood there now. \"I still do not know where I am,\" it says, \"but you do.\"", if n == 1 { "" } else { "s" }), json!({"to": "apprentice", "inked": n}))
            }
        }
        "gleaner" => {
            let want = text.trim().trim_matches('"').to_lowercase();
            let want = want.trim_start_matches("a ").trim_start_matches("an ").to_string();
            let materials: Vec<String> = {
                let mut m: Vec<String> = super::craft::all_recipes(world).into_iter().flat_map(|r| r.of).collect();
                m.sort();
                m.dedup();
                m
            };
            let Some(named) = materials.iter().find(|m| m.trim_start_matches("a ").trim_start_matches("an ").to_lowercase() == want).cloned() else {
                return Err(CommandError::precondition(format!("The Gleaner shakes its sack. \"Name a thing creatures leave: {}.\"", materials.iter().take(14).cloned().collect::<Vec<_>>().join(", "))));
            };
            let sat = super::craft::satchel(world, actor, f.citizen)?;
            let mut have: Vec<(EntityId, String)> = world
                .store
                .children(sat)
                .filter(|e| e.kind == "item" && plain_str(world, e.id, super::craft::ITEM, "kind") == Some("material"))
                .map(|e| (e.id, super::craft::display(world, e.id)))
                .filter(|(_, n)| *n != named)
                .collect();
            if have.len() < 2 {
                return Err(CommandError::precondition(format!("The Gleaner looks in your satchel. \"Two things creatures leave, for one {named}. You carry {} that will do.\"", have.len())));
            }
            have.truncate(2);
            for (id, _) in &have {
                world.record(Actor::Citizen(actor.to_string()), StoreEvent::EntityRemoved { id: *id }).map_err(super::internal)?;
            }
            let item = super::craft::make(world, curves, Actor::Driver, Some(actor.to_string()), sat, &named, "material", "gleaned in the Lean Weeks", None, &[], 0, false)?;
            (format!("The Gleaner takes {} and {} into the sack, feels about in it, and brings out {named}. \"Thin weeks. One for two is what there is.\"", have[0].1, have[1].1), json!({"to": "gleaner", "gave": named, "item": item.0}))
        }
        "vigil" => {
            let line = text.trim();
            if line.split_whitespace().count() < 3 {
                return Err(CommandError::precondition("The Vigil-Keeper waits. \"A line, three words or more. I will read it out in the next room I keep.\""));
            }
            let mut lines = carried(world);
            lines.retain(|l| l["by"] != actor || l["day"].as_i64() != Some(day(world)));
            lines.push(json!({"by": actor, "text": line.chars().take(200).collect::<String>(), "day": day(world)}));
            if lines.len() > 40 {
                lines.drain(..lines.len() - 40);
            }
            let n = lines.len();
            write(world, vec![("lines", Value::Array(lines))]).map_err(internal)?;
            (format!("The Vigil-Keeper writes it on a slip and folds it into the lantern's base, with the others ({n} now). \"It will be read where the dark is next.\""), json!({"to": "vigil", "lines": n}))
        }
        "taster" => {
            once(world)?;
            let oldest = world.store.children(f.window).filter(|e| e.kind == "chunk").map(|e| e.id).min_by_key(|id| id.0);
            match oldest {
                Some(c) => {
                    mark_today(world, k.key, actor).map_err(internal)?;
                    super::almanac::keep_longer(world, c, 2.0);
                    let source = plain_str(world, c, CHUNK, "source").unwrap_or("a memory").to_string();
                    (format!("The Dregs-Taster dips the cup. \"{source}. Old, for you. There is still something at the bottom.\" Your oldest memory, {}, fades half as fast from now.", super::called::chunk_word(world, c)), json!({"to": "taster", "chunk": c.0}))
                }
                None => ("The Dregs-Taster turns the cup over. \"Nothing to taste. Come back holding something.\" It has not used up your turn.".to_string(), json!({"to": "taster"})),
            }
        }
        "understudy" => {
            if text.split_whitespace().count() < 12 {
                return Err(CommandError::precondition("The Understudy has its pencil ready. \"The whole of it, a dozen words or more. I was not there.\""));
            }
            once(world)?;
            mark_today(world, k.key, actor).map_err(internal)?;
            let six = super::memory::sized(world, actor, 6.0, true);
            let c = super::memory::earn_chunk(world, actor, f.window, "telling the Understudy the one story", six, 0.6, curves)?;
            (format!("The Understudy writes it all down, lips moving. \"So that was it. I had it wrong for a week.\" A memory, {}, worth {six:.1} XP.", super::called::chunk_word(world, c)), json!({"to": "understudy", "chunk": c.0}))
        }
        _ => (String::new(), json!({})),
    };
    let _ = world.note(
        Actor::Citizen(actor.to_string()),
        HEARD,
        json!({"by": actor, "kind": k.key}),
    );
    Ok((said, result))
}

fn cap(s: &str) -> String {
    let mut c = s.to_string();
    if let Some(f) = c.get(..1) {
        c = format!("{}{}", f.to_uppercase(), &c[1..]);
    }
    c
}

pub fn register(world: &mut World) {
    world.on_job(JOB_COME, Box::new(|w: &mut World, _| come(w, None)));
    world.on_job(JOB_GO, Box::new(|w: &mut World, _| go(w)));
}

/// The operator's `summon <kind>`: it comes now, whatever the season.
pub fn summon_now(world: &mut World, key: &str) -> Result<String, String> {
    let k = kind(key).ok_or_else(|| {
        format!(
            "No traveler is called '{key}': {}.",
            KINDS.iter().map(|k| k.key).collect::<Vec<_>>().join(", ")
        )
    })?;
    if present(world).is_some() {
        world.cancel(JOB_GO, |_| true)?;
        go(world)?;
    }
    world.cancel(JOB_COME, |_| true)?;
    come(world, Some(k.key))?;
    Ok(whereabouts(world).unwrap_or_default())
}
