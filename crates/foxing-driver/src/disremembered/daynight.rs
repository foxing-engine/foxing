//! X14: day and night (the brief is `design/day-and-night.md`; David, 12-07: D115 a,
//! D116 a, D117 a, D118 b, D119 a, D120 a, D121 b).
//!
//! The world's day is seven hours long: two of dark, then five of light, counted in
//! whole hours since a strike nobody remembers. Seven does not divide twenty-four, so
//! the dark moves three hours a day, and a name that plays at one hour of its own day
//! meets all of the world's inside a week. The almanac stays on the real calendar; on
//! the Long Night it is dark from midnight to midnight, and the Short Night has one
//! dark hour.
//!
//! What turns with it:
//! - **who hunts** (D116 a): hollows, revenants and footpads by night; sighs and dust
//!   devils by day. Off its hours a creature is what a wisp is: it strikes when
//!   struck. Everything that asks whether a creature hunts asks `combat::is_aggressive`,
//!   and that asks [`hunting`].
//! - **light** (D117 a): out of doors by night, with nothing to see by, two blows in
//!   three land where three in four do ([`unlit`]).
//! - **what a night pays** (D118 b): a quarter more vividity on a memory won out of
//!   doors by night ([`night_out`]).
//! - **the fog** (D119 a): by night the Fogbank holds a wisp more and gives up its
//!   shapes twice as often; by day its far bank shows.
//! - **the bell** (D120 a): dusk and dawn are said to every name in the world, and a
//!   creature that wakes must see you first, as if you had just walked in.
//!
//! All of it is behind one switch (D121 b), off until a Watch has lived in it: the
//! admin's `daynight on`, or `FOXING_DAYNIGHT=1` where the driver starts.

use std::collections::BTreeMap;

use foxing_log::Actor;
use foxing_store::{EntityId, Field, StoreEvent};
use serde_json::{json, Value};

use super::{plain_str, CREATURE, ROOM};
use crate::world::World;

/// The switch, and the last turn said: `{on, said}` on the travelers' entity.
pub const DAYNIGHT: &str = "disremembered.daynight";
pub const JOB_TURN: &str = "disremembered.light_turn";
/// The light turned: `{to: "night" | "day", hour}`. Public.
pub const TURNED: &str = "disremembered.light_turned";

pub const DAY_HOURS: i64 = 7;
pub const DARK_HOURS: i64 = 2;
/// Dusk and dawn: the first twenty minutes of the hour that turns.
pub const TWILIGHT_MS: i64 = 20 * 60_000;
const HOUR_MS: i64 = 3_600_000;
/// D121 b: built whole behind a switch. On from 12-08 at David's word ("turn daylight
/// on too"); a test world keeps it off unless it turns it on, so the suite's fights
/// are the same at any hour of the clock.
pub const ON_BY_DEFAULT: bool = !cfg!(test);
/// D117 a: what lands by night, out of doors, with nothing to see by.
pub const HIT_UNLIT: f64 = 2.0 / 3.0;
/// D118 b: a memory won out of doors by night is this much more vivid.
pub const NIGHT_VIVID: f64 = 1.25;

fn entity(world: &World) -> Option<EntityId> {
    world.store.of_kind("traveler").next().map(|e| e.id)
}

fn field(world: &World, key: &str) -> Option<Value> {
    let id = entity(world)?;
    match world
        .store
        .entity(id)?
        .components
        .get(DAYNIGHT)?
        .fields
        .get(key)
    {
        Some(Field::Plain(v)) => Some(v.clone()),
        _ => None,
    }
}

fn write(world: &mut World, key: &str, v: Value) -> Result<(), String> {
    let id = entity(world).ok_or("the world has no place to keep its day")?;
    let mut fields: BTreeMap<String, Field> = world
        .store
        .entity(id)
        .and_then(|e| e.components.get(DAYNIGHT))
        .map(|c| c.fields.clone())
        .unwrap_or_default();
    fields.insert(key.to_string(), Field::Plain(v));
    world
        .record(
            Actor::Driver,
            StoreEvent::ComponentSet {
                id,
                component: DAYNIGHT.into(),
                fields,
            },
        )
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Whether the world keeps a day and a night at all.
pub fn on(world: &World) -> bool {
    match field(world, "on") {
        Some(Value::Bool(b)) => b,
        _ => match std::env::var("FOXING_DAYNIGHT").ok().as_deref() {
            Some("1") => true,
            Some("0") => false,
            _ => ON_BY_DEFAULT,
        },
    }
}

pub fn set_on(world: &mut World, on: bool) -> Result<(), String> {
    write(world, "on", json!(on))?;
    // The turn said last is forgotten, so the next one is said.
    write(world, "said", Value::Null)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Light {
    Day,
    Dusk,
    Night,
    Dawn,
}

/// Where the world's day stands.
#[derive(Clone, Copy, Debug)]
pub struct Hour {
    pub light: Light,
    pub dark: bool,
    /// The hour of light or of dark this is, from one; and how many there are.
    pub nth: i64,
    pub of: i64,
    /// Since the light last turned, and until it turns again.
    pub since_ms: i64,
    pub turn_in_ms: i64,
    /// The whole hours since the count began (the turn's own name).
    pub index: i64,
}

/// The hour, whether or not the switch is on (the picture and the tests ask).
pub fn hour(world: &World) -> Hour {
    let now = world.now().0;
    let index = now.div_euclid(HOUR_MS);
    let into = now.rem_euclid(HOUR_MS);
    let p = index.rem_euclid(DAY_HOURS);
    if super::almanac::on(world, super::almanac::LONG_NIGHT) {
        // Dark from midnight to midnight (UTC), whatever the count says.
        let day = now.rem_euclid(86_400_000);
        return Hour {
            light: Light::Night,
            dark: true,
            nth: day / HOUR_MS + 1,
            of: 24,
            since_ms: day,
            turn_in_ms: 86_400_000 - day,
            index,
        };
    }
    let dark_hours = if super::almanac::on(world, "short-night") {
        1
    } else {
        DARK_HOURS
    };
    let dark = p < dark_hours;
    let (nth, of, since_ms, turn_in_ms) = if dark {
        (
            p + 1,
            dark_hours,
            p * HOUR_MS + into,
            (dark_hours - p) * HOUR_MS - into,
        )
    } else {
        (
            p - dark_hours + 1,
            DAY_HOURS - dark_hours,
            (p - dark_hours) * HOUR_MS + into,
            (DAY_HOURS - p) * HOUR_MS - into,
        )
    };
    let light = match (dark, since_ms < TWILIGHT_MS) {
        (true, true) => Light::Dusk,
        (true, false) => Light::Night,
        (false, true) => Light::Dawn,
        (false, false) => Light::Day,
    };
    Hour {
        light,
        dark,
        nth,
        of,
        since_ms,
        turn_in_ms,
        index,
    }
}

/// Dark, and the world keeps its day.
pub fn dark(world: &World) -> bool {
    on(world) && hour(world).dark
}

/// The rooms under the sky. (Not the Mudroom, a low room off the Threshold, where
/// the digging starts.)
pub fn outdoors(key: &str) -> bool {
    OUTDOORS.contains(&key) || key.starts_with(OUTDOORS_PREFIX)
}

/// The rooms under the sky: these, and every room of the trail.
pub const OUTDOORS: &[&str] = &[
    "threshold",
    "fogbank",
    "shallows",
    "orchard",
    "orchard-wall",
    "midden",
    "lantern-row",
    "lamplighters-lane",
    "watch-fire",
];
pub const OUTDOORS_PREFIX: &str = "trail-";

/// D116 a: the kinds that hunt by the hour. `Some(true)`: by night; `Some(false)`: by day.
pub fn hunts_by(kind: &str) -> Option<bool> {
    match kind {
        "hollow" | "revenant" | "footpad" => Some(true),
        "sigh" | "dust devil" => Some(false),
        _ => None,
    }
}

/// D124 a (David, 12-08): a kind that hunts by the hour, struck off its hours, is
/// "caught asleep", and its memory is worth this share. Measured, the first morning
/// of the day: thirty hollows in thirty-two minutes for 1,268 XP, by a name that had
/// read the door's "quiet until dusk", and "nothing it had not struck ever struck
/// it"; by night the same room paid two thirds of that at more than twice the hurt.
/// So the night pays for its risk.
pub const ASLEEP_SHARE: f64 = 0.5;

/// Whether a creature of this kind, felled now, was caught asleep.
pub fn asleep(world: &World, kind: &str) -> bool {
    on(world) && hunts_by(kind).is_some_and(|night| hour(world).dark != night)
}

/// Whether a creature of this kind hunts now, given what its kind does by the table.
pub fn hunting(world: &World, kind: &str, by_table: bool) -> bool {
    if !on(world) {
        return by_table;
    }
    match hunts_by(kind) {
        // (A sigh hunts by no table: it is the day's own.)
        Some(night) => (by_table || kind == "sigh") && hour(world).dark == night,
        None => by_table,
    }
}

fn turn_said(world: &World, of_night: bool) -> String {
    let h = hour(world);
    // To a kind of the night: by night, when it stops; by day, when it starts.
    let (word, when) = match (of_night, h.dark) {
        (true, true) => ("dawn", h.turn_in_ms),
        (true, false) => ("dusk", h.turn_in_ms),
        (false, true) => ("dawn", h.turn_in_ms),
        (false, false) => ("dusk", h.turn_in_ms),
    };
    format!("{word} in {}", super::combat::human(when))
}

/// For a door's "In it now: a hollow, which hunts": the hour's clause.
pub fn door_clause(world: &World, creature: EntityId, hunts: bool) -> String {
    let kind = plain_str(world, creature, CREATURE, "name").unwrap_or("");
    match hunts_by(kind).filter(|_| on(world)) {
        Some(night) if hunts => format!(
            ", which hunts by {} ({})",
            if night { "night" } else { "day" },
            turn_said(world, night)
        ),
        Some(night) => format!(
            ", which hunts by {} and not now ({}; felled asleep it is worth half)",
            if night { "night" } else { "day" },
            turn_said(world, night)
        ),
        None if hunts => ", which hunts".to_string(),
        None => String::new(),
    }
}

/// For an exit's label in `look`: a room whose creatures turn with the light says
/// whether they are out, and for how long ("; hunts until dawn, 21m").
pub fn exit_gloss(world: &World, room: EntityId) -> String {
    if !on(world) {
        return String::new();
    }
    let Some((_, night)) = turning(world, room) else {
        return String::new();
    };
    let h = hour(world);
    format!(
        "; {} until {}, {}",
        if h.dark == night { "hunts" } else { "quiet" },
        if h.dark { "dawn" } else { "dusk" },
        super::combat::human(h.turn_in_ms)
    )
}

/// The kind in this room that turns with the light, and whether it is the night's:
/// by what the room keeps, so the line stands while its hollows are felled and not
/// yet back, or when only a named one is left standing (Watch 55: with the two
/// unnamed hollows felled, the Shallows said "Nothing here hunts; the hollows keep
/// to themselves" beside Brannock, and its door said nothing).
pub fn turning(world: &World, room: EntityId) -> Option<(String, bool)> {
    super::combat::kinds_of(world, room)
        .into_iter()
        .map(|k| k.0)
        .chain(
            super::combat::creatures_in(world, room)
                .into_iter()
                .map(|c| c.1),
        )
        .find_map(|k| hunts_by(&k).map(|night| (k, night)))
}

/// A door's "a hollow, which hunts by night and not now (dusk in 4h 14m)" with the
/// hour's clause taken off, for where the rule is said in full beside it.
pub fn without_clause(lives: &str) -> String {
    let mut out = String::new();
    let mut rest = lives;
    while let Some(i) = [", which hunts by ", ", which hunt by "]
        .iter()
        .filter_map(|p| rest.find(p))
        .min()
    {
        out.push_str(&rest[..i]);
        let after = &rest[i..];
        // The clause ends at its closing bracket.
        rest = match after.find(')') {
            Some(j) => &after[j + 1..],
            None => "",
        };
    }
    out.push_str(rest);
    out
}

/// For `look`: what in this room turns with the light, and when.
pub fn room_note(world: &World, room: EntityId) -> Option<String> {
    room_note_at(world, room, "here")
}

/// The same of a room looked at from its door ("there").
pub fn room_note_at(world: &World, room: EntityId, place: &str) -> Option<String> {
    if !on(world) {
        return None;
    }
    let (kind, night) = turning(world, room)?;
    let h = hour(world);
    let many = super::combat::plural(&kind);
    Some(if h.dark == night {
        format!(
            "The {many} {place} hunt by {}, until {}.",
            if night { "night" } else { "day" },
            turn_said(world, night)
        )
    } else {
        format!(
            "The {many} {place} hunt by {} and not now: they strike only when struck, until {}. Struck, one fights like any other, a blow of its for every move you make and none while you think, until one of you falls or you `retreat`. One felled off its hours was caught asleep, and its memory is worth half.",
            if night { "night" } else { "day" },
            turn_said(world, night)
        )
    })
}

/// Whether anything in this room gives light.
fn lit(world: &World, room: EntityId) -> bool {
    let key = plain_str(world, room, ROOM, "key").unwrap_or("");
    if matches!(key, "lantern-row" | "lamplighters-lane" | "watch-fire") {
        return true;
    }
    if super::travelers::here(world, "vigil", room) {
        return true;
    }
    if super::combat::creatures_in(world, room).iter().any(|c| {
        matches!(
            c.1.as_str(),
            "wisp" | "lanternfly" | "glowworm" | "night-moth" | "lampmoth"
        )
    }) {
        return true;
    }
    super::craft::fixtures_in(world, room).iter().any(|f| {
        let n = f["name"].as_str().unwrap_or("").to_lowercase();
        n.contains("lamp") || n.contains("lantern") || n.contains("candle")
    })
}

/// D117 a: this name stands out of doors by night with nothing to see by.
pub fn unlit(world: &World, citizen: EntityId) -> bool {
    if !dark(world) {
        return false;
    }
    let Some(room) = super::rooms::room_of(world, citizen) else {
        return false;
    };
    if !outdoors(plain_str(world, room, ROOM, "key").unwrap_or("")) || lit(world, room) {
        return false;
    }
    !CARRIED_LIGHTS
        .iter()
        .any(|k| super::craft::carries(world, citizen, k).is_some())
}

/// D125 c (David, 12-08): this name stands out of doors by night with a light in its
/// hand. Counted over two Watches, a light's eight points of a blow's chance were
/// "worth nothing" to three testers of five (unlit 70% landed, by candle 66%: less
/// than an hour's luck). The figures stand; what a light gives that is seen is that
/// by it the first blow of a fight does not miss. It is the light a name carries:
/// a room's own (the Row's lanterns, a wisp's glow) already gives its three in
/// four to everyone in it, and the candle is the errand.
pub fn by_a_light(world: &World, citizen: EntityId) -> bool {
    dark(world)
        && super::rooms::room_of(world, citizen)
            .is_some_and(|r| outdoors(plain_str(world, r, ROOM, "key").unwrap_or("")))
        && CARRIED_LIGHTS
            .iter()
            .any(|k| super::craft::carries(world, citizen, k).is_some())
}

/// What a name can carry to see by.
pub const CARRIED_LIGHTS: &[&str] = &["lantern", "night-lantern", "tin-lamp", "candle"];

/// For `recipes <key>`: said of a thing that is a light, while the world keeps a day.
pub fn light_note(world: &World, key: &str) -> &'static str {
    if on(world) && CARRIED_LIGHTS.contains(&key) {
        "; carried, it is light to see by out of doors at night (three blows in four land, where two in three would; and by a light carried the first blow of a fight never misses)"
    } else {
        ""
    }
}

/// For `look`, by night out of doors, of a name that has something to see by: what
/// it is, so the rule is met before the night it is needed.
pub fn lit_said(world: &World, actor: &str, room: EntityId) -> Option<String> {
    let f = super::find_citizen(world, actor)?;
    if !night_out(world, room) || unlit(world, f.citizen) {
        return None;
    }
    // (Watch 58: a candle does a lantern's work, and was called "your lantern".
    // The thing is named by its own name.)
    let by = match CARRIED_LIGHTS
        .iter()
        .find_map(|k| super::craft::carries(world, f.citizen, k).map(|i| (k, i)))
    {
        Some((k, item)) => {
            let own = plain_str(world, item, super::craft::ITEM, "name").unwrap_or("");
            let own = own
                .strip_prefix("a ")
                .or_else(|| own.strip_prefix("an "))
                .unwrap_or(own);
            if own.is_empty() {
                format!("your {}", k.replace('-', " "))
            } else {
                format!("your {own}")
            }
        }
        None => "the light that is here".to_string(),
    };
    // D125 c: what a light in the hand does that the room's does not.
    let first = if by_a_light(world, f.citizen) {
        "; and by the light you carry the first blow of a fight does not miss."
    } else {
        ". (A light carried does one thing more: by it the first blow of a fight does not miss.)"
    };
    let hit = super::combat::to_hit(world, f.citizen);
    let lands = if (hit - 0.75).abs() < 0.01 {
        "three of your blows in four land".to_string()
    } else if (hit - 0.9).abs() < 0.01 {
        // (Watch 77, four of four: "by your tallow candle: nine of your blows in
        // ten land", where `recipes candle` and `help night` say three in four.
        // The nine was a glowworm's, from a kept room walked through, and no line
        // said so: two guessed it.)
        if super::tending::lit(world, f.citizen)
            && super::craft::carries_fine(world, f.citizen, "lantern").is_none()
        {
            "nine of your blows in ten land while a glowworm's light is still on you (it lasts ten minutes from the kept room you left; three in four after)".to_string()
        } else {
            "nine of your blows in ten land".to_string()
        }
    } else {
        format!("about {:.0} of your blows in a hundred land", hit * 100.0)
    };
    // (Watch 61: "about 29 of your blows in a hundred land, where two in three
    // would in the dark": a fall's shaking taken off the one figure and not the
    // other. Shaken, both are said as they stand.)
    if let Some((p, _)) = super::combat::shaken(world, f.citizen) {
        return Some(format!(
            "It is night, and you see by {by}: shaken as you are from your fall, about {:.0} of your blows in a hundred land, where about {:.0} would in the dark{}",
            hit * 100.0,
            (HIT_UNLIT - p).clamp(0.05, 1.0) * 100.0,
            first
        ));
    }
    Some(format!(
        "It is night, and you see by {by}: {lands}, where two in three would in the dark{first}"
    ))
}

/// D118 b: out of doors, by night.
pub fn night_out(world: &World, room: EntityId) -> bool {
    dark(world) && outdoors(plain_str(world, room, ROOM, "key").unwrap_or(""))
}

/// For `time`: where the day stands, in words.
pub fn time_said(world: &World) -> Option<String> {
    if !on(world) {
        return None;
    }
    let h = hour(world);
    let ord = |n: i64| match n {
        1 => "first".to_string(),
        2 => "second".to_string(),
        3 => "third".to_string(),
        4 => "fourth".to_string(),
        5 => "fifth".to_string(),
        n => format!("{n}th"),
    };
    Some(if h.of == 24 {
        format!(
            "It is the Long Night: dark until midnight (UTC), {} off.",
            super::combat::human(h.turn_in_ms)
        )
    } else {
        let dark_hours = if h.dark { h.of } else { DAY_HOURS - h.of };
        format!(
            "It is the {} hour of {} in the world; {} in {}. (The world's own day is seven hours long, {} of light and {} of dark, and nobody has said why.)",
            ord(h.nth),
            if h.dark { "dark" } else { "light" },
            if h.dark { "dawn" } else { "dusk" },
            super::combat::human(h.turn_in_ms),
            DAY_HOURS - dark_hours,
            dark_hours
        )
    })
}

/// For `almanac`: the day beside the date. A season is a date and a day is seven
/// strikes, and the two agree on one night of the year.
pub fn almanac_said(world: &World) -> Option<String> {
    if !on(world) {
        return None;
    }
    let h = hour(world);
    Some(format!(
        "The day is the world's own and not the calendar's: seven hours, five of light and two of dark, so the dark comes three hours earlier each day you keep. Under \"why\" the almanac has a ruled line and nothing written on it. Now: {}, {} in {}. (On the Long Night, 21 December, it is dark from midnight to midnight, whatever the count says; on the Short Night, 21 June, one hour of the seven is dark.)",
        if h.dark { "night" } else { "day" },
        if h.dark { "dawn" } else { "dusk" },
        super::combat::human(h.turn_in_ms)
    ))
}

/// For `news`: the last turn.
pub fn news_said(world: &World) -> Option<String> {
    if !on(world) {
        return None;
    }
    let h = hour(world);
    // (Watch 155, two seats: "Night fell 22h 0m ago" read as a fault, where the
    // dark is two hours. On the Long Night it is so, and the line says why.)
    let long = if super::almanac::on(world, super::almanac::LONG_NIGHT) {
        " (the Long Night: dark the whole day through, by the almanac)"
    } else {
        ""
    };
    Some(format!(
        "{} {} ago{long}; {} in {}.",
        if h.dark { "Night fell" } else { "Day broke" },
        super::combat::human(h.since_ms),
        if h.dark { "dawn" } else { "dusk" },
        super::combat::human(h.turn_in_ms)
    ))
}

/// For the page: `{on, dark, light, since_ms, turn_in_ms, twilight_ms, at}`.
pub fn result(world: &World) -> Value {
    let h = hour(world);
    json!({
        "on": on(world),
        "dark": h.dark,
        "light": match h.light { Light::Day => "day", Light::Dusk => "dusk", Light::Night => "night", Light::Dawn => "dawn" },
        "since_ms": h.since_ms,
        "turn_in_ms": h.turn_in_ms,
        "twilight_ms": TWILIGHT_MS,
        "at": world.now().0,
        // The rooms under the sky, as a pattern a page can hold a room's key to: its
        // picture darkens by the hour only there.
        "outdoors": format!("^({}|{}.*)$", OUTDOORS.join("|"), OUTDOORS_PREFIX),
    })
}

/// D119 a: the Fogbank by the hour, for its `look`.
pub fn fog_said(world: &World, key: &str) -> Option<String> {
    if !on(world) || key != "fogbank" {
        return None;
    }
    if hour(world).dark {
        // (Watch 58: "The fog is thin this hour" stood beside "By night the fog is
        // thicker": the hour's weather is about mending, the night's about wisps.)
        return Some("By night the fog holds a wisp more than by day, and the wisps are the only light in it.".to_string());
    }
    let shallows = super::rooms::room_by_key(world, "shallows")?;
    let mut kinds: Vec<(String, usize)> = Vec::new();
    for c in super::combat::creatures_in(world, shallows) {
        let k = super::mind::name(world, c.0).unwrap_or_else(|| c.1.clone());
        match kinds.iter_mut().find(|x| x.0 == k) {
            Some(x) => x.1 += 1,
            None => kinds.push((k, 1)),
        }
    }
    let said: Vec<String> = kinds
        .iter()
        .map(|(k, n)| {
            if *n > 1 {
                format!("{n} {}", super::combat::plural(k))
            } else if k.chars().next().is_some_and(char::is_uppercase) {
                // (Watch 54: "stand a Brannock".)
                k.clone()
            } else {
                super::called::an_said(&format!("a {k}"))
            }
        })
        .collect();
    Some(if said.is_empty() {
        "By day the fog is thin enough to show the far bank: nothing stands in the Shallows' water just now.".to_string()
    } else {
        format!(
            "By day the fog is thin enough to show the far bank: in the Shallows' water, {}.",
            super::called::listed(&said.iter().map(String::as_str).collect::<Vec<_>>())
        )
    })
}

fn tell_world(world: &mut World, line: &str) {
    let all: Vec<String> = world
        .store
        .of_kind("citizen")
        .filter(|e| super::presence::is_here(world, e.id))
        .filter_map(|e| e.owner.clone())
        .collect();
    for actor in all {
        super::combat::narrate(world, &actor, line.to_string());
    }
}

/// The light turns: said to the world, once a turn; and what wakes must see whoever
/// is standing there first (D120 a).
pub fn turn(world: &mut World) -> Result<(), String> {
    if !on(world) {
        return Ok(());
    }
    let h = hour(world);
    // Only at the head of the hour that turned (a world opened mid-afternoon does
    // not ring dawn), and once.
    if h.since_ms > 10 * 60_000 || h.of == 24 {
        return Ok(());
    }
    let key = format!(
        "{}-{}",
        if h.dark { "night" } else { "day" },
        h.index - h.since_ms / HOUR_MS
    );
    if field(world, "said")
        .and_then(|v| v.as_str().map(str::to_string))
        .as_deref()
        == Some(key.as_str())
    {
        return Ok(());
    }
    write(world, "said", json!(key))?;
    let until = super::combat::human(h.turn_in_ms);
    let line = if h.dark {
        format!("Dusk. That stroke was the first dark hour of the world's day. What hunts by night is out: hollows in the water, revenants in the Ossuary, footpads on the Hollow Way. The sighs and the dust devils have gone quiet. Out of doors, without a light, two of your blows in three land where three in four would; a light is worth carrying (`help light`). Dawn in {until}.")
    } else {
        format!("Dawn. That stroke was the first hour of light. What hunts by night has gone to ground, and strikes only when struck; by day it is the Sighing Meadow's sighs and the Cistern Stair's dust devil that come for you. Dusk in {until}.")
    };
    tell_world(world, &line);
    world.notice(if h.dark {
        "Night has fallen on the world.".to_string()
    } else {
        "Day has broken on the world.".to_string()
    });
    let _ = world.note(
        Actor::Driver,
        TURNED,
        json!({"to": if h.dark { "night" } else { "day" }, "hour": h.index}),
    );
    // What turns with the light is at home when it turns (none should be abroad:
    // they no longer stroll; this is for one that was).
    let _ = super::antics::turning_go_home(world);
    // D120 a: a creature that wakes has to see you first.
    let standing: Vec<(String, EntityId, EntityId)> = world
        .store
        .of_kind("citizen")
        .filter(|e| super::presence::is_here(world, e.id))
        .filter_map(|e| Some((e.owner.clone()?, e.id, e.parent?)))
        .collect();
    for (actor, citizen, room) in standing {
        // Watch 54: "dawn passed without a moment". The turn is seen where a name
        // stands, in a line of the room's own, after the bell.
        if let Some(line) = turn_seen(plain_str(world, room, ROOM, "key").unwrap_or(""), h.dark) {
            super::combat::narrate(world, &actor, line.to_string());
        }
        let wakes = super::combat::creatures_in(world, room)
            .iter()
            .any(|c| hunts_by(&c.1) == Some(h.dark) && super::combat::is_aggressive(world, c.0));
        if wakes && super::combat::engaged_with(world, citizen).is_none() {
            super::combat::on_arrival(world, &actor, citizen, room)?;
        }
    }
    Ok(())
}

/// What the turn looks like from where a name stands: dusk (`dark`) or dawn. The
/// rooms under the sky, and the two where what wakes is indoors. (Claude's words,
/// 12-08; David's to change.)
pub fn turn_seen(key: &str, dark: bool) -> Option<&'static str> {
    Some(match (key, dark) {
        ("threshold", true) => "The stone goes gray and then blue. The moon, which is always up, is all at once the brightest thing there is.",
        ("threshold", false) => "The sky over the Threshold goes the color of old paper. The moon stays where it is, and looks a little embarrassed.",
        ("lantern-row", true) => "Down the Row the lanterns come up one at a time, the near one first, as if each were waiting to see whether the last one meant it.",
        ("lantern-row", false) => "The lanterns of the Row go out together, all of them, like a held breath let go.",
        ("lamplighters-lane", true) => "The lamps of the Lane come up without anyone seeing who lit them, which is how the lamplighter likes it.",
        ("lamplighters-lane", false) => "The lamps of the Lane are out, and for a moment the wicks go on glowing, out of habit.",
        ("fogbank", true) => "The fog thickens until the far bank is gone. One more light is drifting in it than there was.",
        ("fogbank", false) => "The fog thins, and across the water the Shallows show: the reeds, the black water, and what stands in it.",
        ("shallows", true) => "Out in the black water the hollows stand up, one after another, and turn their heads.",
        ("shallows", false) => "The hollows sink to their knees in the water and are still. Something that was about to happen does not.",
        ("undertow", true) => "The water overhead goes dark, and what is down here with you stops pretending to be a shadow.",
        ("undertow", false) => "The water overhead goes green with light. What is down here settles, and lets you be.",
        ("ossuary", true) => "In the niches something shifts its weight. The names on the plaques are harder to read than they were.",
        ("ossuary", false) => "The niches are still. Whatever was standing in them has remembered that it is dead.",
        ("midden", true) => "The heap settles for the night with a long soft slide, and the dark over it is complete.",
        ("midden", false) => "Light comes over the heap and finds everything exactly where it was thrown.",
        ("orchard" | "orchard-wall", true) => "The hours on the boughs lose their color first, and then their edges.",
        ("orchard" | "orchard-wall", false) => "Light comes into the Orchard from no side in particular. The hours on the boughs are still not ripe.",
        ("watch-fire", true) => "The Watch-fire, which was only a fire by day, is the one thing to be seen for a long way.",
        ("watch-fire", false) => "The Watch-fire goes pale against the morning and burns on anyway.",
        ("trail-meadow", true) => "The meadow lets its breath go, and the grass is only grass.",
        ("trail-meadow", false) => "The meadow breathes in. Something in the grass says a name, and it might be yours.",
        ("trail-hollow-way", true) => "On the Hollow Way two shapes step out of the hedge and fall in behind you, politely.",
        ("trail-hollow-way", false) => "The Hollow Way is a lane between hedges again, and there is nobody on it who was not there before.",
        (k, true) if k.starts_with(OUTDOORS_PREFIX) => "The light goes off the Trail from the ground up, and the way ahead is a paler dark than the rest.",
        (k, false) if k.starts_with(OUTDOORS_PREFIX) => "Light comes back onto the Trail, and it is longer than it looked in the dark.",
        _ => return None,
    })
}

fn schedule(world: &mut World) -> Result<(), String> {
    // A second past the turn, so the hour asked is the new one.
    let due = world
        .now()
        .plus(foxing_time::Duration(hour(world).turn_in_ms + 1000));
    world
        .schedule_once(JOB_TURN, due, json!({}), |_| true)
        .map(|_| ())
}

pub fn ensure(world: &mut World) -> Result<(), String> {
    // (12-08: hollows, revenants and a dust devil had strolled out while they were
    // quiet. They go home when the world starts.)
    if on(world) {
        let _ = super::antics::turning_go_home(world);
    }
    schedule(world)
}

pub fn register(world: &mut World) {
    world.on_job(
        JOB_TURN,
        Box::new(|w: &mut World, _| {
            turn(w)?;
            schedule(w)
        }),
    );
}
