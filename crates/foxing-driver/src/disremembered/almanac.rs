//! C5: a year in the world. The Conclave keeps its holidays (`life::NAMED_DAYS`);
//! this is the calendar everything else reads: a table of seasons by date (UTC), each
//! of which changes one thing while it is on, and the `almanac` that says what is on
//! and what comes next. A first cut of three:
//!
//! - **the Fog Month** (November): the fog is heavier. It thickens before anything
//!   else happens in the world, and brings one wisp more than the Fogbank keeps.
//! - **the Ripe Week** (16 to 22 November): the Orchard's hours ripen, the only time
//!   its fruit is a material. A ripe hour falls now and then; two things are made
//!   of it and nothing else.
//! - **the Night of One Story** (30 November, the fog's last night): every named
//!   creature in the world wants the same story.
//!
//! And thirteen more through the year (11-25), each one of three turns ([`Turn`]).
//!
//! A season is a row in [`SEASONS`]; what it does is wherever the thing it changes
//! lives (`life::happen`, `weather::line`, `errand::of`), each asking [`on`].

use super::me;
use crate::world::World;
use foxing_registry::{Args, CommandSpec, Outcome};
use serde_json::json;

/// What a season turns. Most turn one of three things the whole world already has;
/// the first cut's two (the Fog Month, the Ripe Week) are their own, wherever the
/// thing they change lives.
pub enum Turn {
    /// Its own: asked after by key with [`on`].
    Own,
    /// Every named creature wants this story, known by this word, as on the Night
    /// of One Story.
    Story(&'static str, &'static str),
    /// A want met (a story a creature wanted, a word carried) pays this much more.
    Wants(f64),
    /// A memory made now fades this much slower: its half-life times this.
    Keeps(f64),
}

pub struct Season {
    pub key: &'static str,
    pub name: &'static str,
    /// First and last day, month and day (UTC), both inclusive; never across the
    /// year's end.
    pub from: (u32, u32),
    pub to: (u32, u32),
    /// What it does, for the almanac.
    pub does: &'static str,
    pub turn: Turn,
}

pub const FOG_MONTH: &str = "fog-month";
pub const LEAN_WEEKS: &str = "lean-weeks";
pub const LONG_NIGHT: &str = "long-night";
pub const YEARS_LEES: &str = "years-lees";
/// What three of December's seasons have of their own (David, 11-29: "yes to all
/// 3"): a material, a creature, a room.
pub const TALLOW: &str = "a tallow end";
pub const NIGHT_MOTH: &str = "night-moth";
pub const LEES_ROOM: &str = "lees";
pub const LEES_DOOR: &str = "lees";
pub const DRAM: &str = "a dram of lees";
/// Where night-moths are abroad, and how many to a room.
const MOTH_ROOMS: &[&str] = &["lantern-row", "orchard-wall", "clocktower"];
const MOTHS_A_ROOM: usize = 2;
/// A season began, or is on its last day: `{season, name, what}` ("begins" | "ends"). Public.
pub const TURNED: &str = "disremembered.season_turned";
pub const RIPE_WEEK: &str = "ripe-week";
pub const ONE_STORY: &str = "one-story";

/// The year (C5, David 11-25: "more events spread throughout the year"). The first
/// cut was three, all in November, the month the world was made; these are thirteen
/// more, at least one in every month, each a row and no more: a night or a day when
/// every named creature wants one story, a week when wants pay more, a week or a
/// night when what is earned keeps longer. In order of the year.
pub const SEASONS: &[Season] = &[
    Season {
        key: "first-pages",
        name: "the First Pages",
        from: (1, 1),
        to: (1, 7),
        does: "the year's first week is written in a firmer hand: a memory made now fades half again as slowly as one made any other week",
        turn: Turn::Keeps(1.5),
    },
    Season {
        key: "unsent-letters",
        name: "the Night of Unsent Letters",
        from: (2, 14),
        to: (2, 14),
        does: "every named creature in the world wants the same story, a letter written and never sent, and pays double for it as for any want",
        turn: Turn::Story("a letter written and never sent", "letter"),
    },
    Season {
        key: "spring-audit",
        name: "the Spring Audit",
        from: (3, 15),
        to: (3, 21),
        does: "the clerks count what is owed: a want met, a story a creature wanted or a word carried for it, pays half again as much",
        turn: Turn::Wants(1.5),
    },
    Season {
        key: "misfiling",
        name: "the Misfiling",
        from: (4, 1),
        to: (4, 1),
        does: "on the Day of Unfiled Things every named creature wants the same story, a thing put away in the wrong place, and pays double for it as for any want",
        turn: Turn::Story("a thing put away in the wrong place", "wrong"),
    },
    Season {
        key: "green-week",
        name: "the Green Week",
        from: (5, 10),
        to: (5, 16),
        does: "everything takes: a memory made now fades half again as slowly as one made any other week",
        turn: Turn::Keeps(1.5),
    },
    Season {
        key: "short-night",
        name: "the Short Night",
        from: (6, 21),
        to: (6, 21),
        does: "on the Midsummer Adjournment every named creature wants the same story, a night too short for what was meant to be said in it, and pays double for it as for any want",
        turn: Turn::Story("a night too short for what was meant to be said in it", "night"),
    },
    Season {
        key: "dog-days",
        name: "the Dog Days",
        from: (7, 12),
        to: (7, 18),
        does: "nobody will cross a room for themselves in the heat: a want met, a story a creature wanted or a word carried for it, pays half again as much",
        turn: Turn::Wants(1.5),
    },
    Season {
        key: "gleaning",
        name: "the Gleaning",
        from: (8, 20),
        to: (8, 26),
        does: "what was dropped is picked up and kept: a memory made now fades half again as slowly as one made any other week",
        turn: Turn::Keeps(1.5),
    },
    Season {
        key: "evening-out",
        name: "the Evening-Out",
        from: (9, 22),
        to: (9, 22),
        does: "day and night are the same length, and every named creature wants the same story, two things weighed and found equal, and pays double for it as for any want",
        turn: Turn::Story("two things weighed and found equal", "equal"),
    },
    Season {
        key: "borrowed-faces",
        name: "the Night of Borrowed Faces",
        from: (10, 31),
        to: (10, 31),
        does: "every named creature in the world wants the same story, someone taken for someone else, and pays double for it as for any want",
        turn: Turn::Story("someone taken for someone else", "mistaken"),
    },
    Season {
        key: FOG_MONTH,
        name: "the Fog Month",
        from: (11, 1),
        to: (11, 30),
        does: "the fog is heavier: it thickens at the Fogbank before anything else happens in the world, twice an hour, and brings a wisp more than the room keeps",
        turn: Turn::Own,
    },
    Season {
        key: RIPE_WEEK,
        name: "the Ripe Week",
        from: (11, 16),
        to: (11, 22),
        does: "the Orchard's hours ripen, the one week its fruit is a material: a ripe hour falls there about twice an hour, three lying at most (`take` it), and an orchard cordial is made of one and hollow water (`recipes`)",
        turn: Turn::Own,
    },
    Season {
        key: ONE_STORY,
        name: "the Night of One Story",
        from: (11, 30),
        to: (11, 30),
        does: "every named creature in the world wants the same story, a lantern lit against the fog, and pays double for it as for any want",
        turn: Turn::Story(THE_STORY, THE_STORY_WORD),
    },
    Season {
        key: "lean-weeks",
        name: "the Lean Weeks",
        from: (12, 8),
        to: (12, 14),
        does: "the stores run down and a favor is worth more: a want met, a story a creature wanted or a word carried for it, pays half again as much. And what burns is tallow, these seven days only: `gather` where a lantern or a lamp burns gives a tallow end and not an ember, of which a tallow candle is made (`recipes candle`), a lantern's light that asks no memory",
        turn: Turn::Wants(1.5),
    },
    Season {
        key: "long-night",
        name: "the Long Night's Keeping",
        from: (12, 21),
        to: (12, 21),
        does: "on the Long Night what is made is made to last: a memory made now fades twice as slowly as one made any other day. And night-moths are abroad from midnight to midnight (UTC) and no other day, two each in Lantern Row, at the Orchard Wall and in the Clocktower: unnamed creatures to be fought as a mothwing is, and the memory of one fades four times as slowly as a memory made on another day",
        turn: Turn::Keeps(2.0),
    },
    Season {
        key: "years-lees",
        name: "the Year's Lees",
        from: (12, 28),
        to: (12, 31),
        does: "the year is drunk to the bottom, and every named creature wants the same story, the last of something, and pays double for it as for any want. And a door stands open in the Midden these four days only (`travel lees`): the Lees, where `gather` draws a dram, of which a year's cordial is made (`recipes lees`)",
        turn: Turn::Story("the last of something", "last"),
    },
];

/// The one story, and the word a telling is known by.
pub const THE_STORY: &str = "a lantern lit against the fog";
pub const THE_STORY_WORD: &str = "lantern";
pub const RIPE_HOUR: &str = "a ripe hour";
/// How many ripe hours lie in the Orchard at most.
pub const RIPE_LYING: usize = 3;

#[cfg(test)]
thread_local! {
    /// A test's date, month and day, in place of the clock's.
    pub static DATE: std::cell::Cell<Option<(u32, u32)>> = const { std::cell::Cell::new(None) };
}

/// Today, month and day (UTC). `FOXING_ALMANAC_DATE=MM-DD` sets it for a local
/// world, so a season can be walked through out of season.
pub fn today(world: &World) -> Option<(u32, u32)> {
    #[cfg(test)]
    if let Some(d) = DATE.with(|c| c.get()) {
        return Some(d);
    }
    if let Some((m, d)) = std::env::var("FOXING_ALMANAC_DATE").ok().and_then(|v| {
        let (m, d) = v.split_once('-')?;
        Some((m.trim().parse().ok()?, d.trim().parse().ok()?))
    }) {
        return Some((m, d));
    }
    let now = world.now().0;
    if now < super::life::CALENDAR_FROM_MS {
        return None;
    }
    let (_, m, d, _) = super::life::civil(now);
    Some((m, d))
}

fn within(s: &Season, md: (u32, u32)) -> bool {
    s.from <= md && md <= s.to
}

/// Whether a season is on.
pub fn on(world: &World, key: &str) -> bool {
    today(world).is_some_and(|md| SEASONS.iter().any(|s| s.key == key && within(s, md)))
}

/// The one story every named creature wants today, and the word a telling is known
/// by, when a season makes it so.
pub fn the_story(world: &World) -> Option<(&'static str, &'static str)> {
    now_on(world).into_iter().find_map(|s| match s.turn {
        Turn::Story(story, word) => Some((story, word)),
        _ => None,
    })
}

/// How much more a want met pays today, and the season that makes it so.
pub fn wants(world: &World) -> (f64, Option<&'static str>) {
    now_on(world)
        .into_iter()
        .find_map(|s| match s.turn {
            Turn::Wants(f) => Some((f, Some(s.name))),
            _ => None,
        })
        .unwrap_or((1.0, None))
}

/// How much slower a memory made today fades.
pub fn keeps(world: &World) -> f64 {
    now_on(world)
        .into_iter()
        .find_map(|s| match s.turn {
            Turn::Keeps(f) => Some(f),
            _ => None,
        })
        .unwrap_or(1.0)
}

/// One line for a page or a board: what is in season, and what comes next.
pub fn brief(world: &World) -> String {
    let Some(md) = today(world) else {
        return String::new();
    };
    let on = now_on(world);
    let next = SEASONS
        .iter()
        .filter(|s| !within(s, md))
        .min_by_key(|s| days_until(md, s.from));
    let mut out = match on.as_slice() {
        [] => "Nothing is in season".to_string(),
        many => format!(
            "In season: {}",
            many.iter()
                .map(|s| s.name)
                .collect::<Vec<_>>()
                .join(" and ")
        ),
    };
    if let Some(n) = next {
        let d = days_until(md, n.from);
        out.push_str(&format!(
            "; next, {}, {}",
            n.name,
            match d {
                1 => "tomorrow".to_string(),
                d => format!("in {d} days"),
            }
        ));
    }
    out.push('.');
    out
}

/// What has been said of the year's turns, kept on the Threshold so a turn is said
/// once: `"<season>-<year>-begins"`.
fn said_already(world: &World) -> Vec<String> {
    let Some(room) = super::rooms::room_by_key(world, super::rooms::ARRIVAL) else {
        return Vec::new();
    };
    match world
        .store
        .entity(room)
        .and_then(|e| e.components.get(super::ROOM))
        .and_then(|c| c.fields.get("turns_said"))
    {
        Some(foxing_store::Field::Plain(serde_json::Value::Array(a))) => a
            .iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect(),
        _ => Vec::new(),
    }
}

fn mark_said(world: &mut World, mut all: Vec<String>, mark: String) -> Result<(), String> {
    let Some(room) = super::rooms::room_by_key(world, super::rooms::ARRIVAL) else {
        return Ok(());
    };
    all.push(mark);
    let keep = all.len().saturating_sub(24);
    let mut changes = std::collections::BTreeMap::new();
    changes.insert(
        "turns_said".to_string(),
        foxing_store::Field::Plain(json!(all[keep..].to_vec())),
    );
    super::bindery::set_fields(world, foxing_log::Actor::Driver, room, super::ROOM, changes)
        .map(|_| ())
        .map_err(|e| e.to_string())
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

/// The year's turns (C5; David, 11-29: the bells say a season to everyone). Run with
/// the happenings, each half hour, and when the world opens: a season is said in its
/// first hour and on its last morning, and what belongs to one is put out or taken in.
pub fn turn(world: &mut World) -> Result<(), String> {
    let Some(md) = today(world) else {
        return Ok(());
    };
    let (year, ..) = super::life::civil(world.now().0);
    for s in now_on(world) {
        let said = said_already(world);
        let begins = format!("{}-{year}-begins", s.key);
        if !said.contains(&begins) {
            let span = if s.from == s.to {
                "today only".to_string()
            } else {
                format!("until {}", date_said(s.to))
            };
            // Rung on its first day only: a world that opens in the middle of a
            // season (a deploy, on the Fog Month's twenty-ninth) notes it and is quiet.
            if md == s.from {
                tell_world(world, &format!(
                    "The Clocktower's bells ring a change that is not an hour: {} has begun ({span}). {}. `almanac` has the year.",
                    s.name,
                    cap(s.does)
                ));
                world.notice(format!("**{}** has begun ({span}).", cap(s.name)));
                let _ = world.note(
                    foxing_log::Actor::Driver,
                    TURNED,
                    json!({"season": s.key, "name": s.name, "what": "begins"}),
                );
            }
            mark_said(world, said, begins)?;
            continue;
        }
        let ends = format!("{}-{year}-ends", s.key);
        if md == s.to && s.from != s.to && !said.contains(&ends) {
            tell_world(world, &format!(
                "The Clocktower's bells ring short this morning: it is the last day of {}. What is the season's is gone at midnight (UTC).",
                s.name
            ));
            let _ = world.note(
                foxing_log::Actor::Driver,
                TURNED,
                json!({"season": s.key, "name": s.name, "what": "ends"}),
            );
            mark_said(world, said, ends)?;
        }
    }
    moths(world)?;
    lees(world)
}

fn cap(text: &str) -> String {
    let mut c = text.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// Night-moths: abroad on the Long Night, two to a room in three rooms, topped up
/// each half hour; gone with the night, but for one somebody is fighting.
fn moths(world: &mut World) -> Result<(), String> {
    let out: Vec<foxing_store::EntityId> = world
        .store
        .of_kind("creature")
        .filter(|e| super::plain_str(world, e.id, super::CREATURE, "name") == Some(NIGHT_MOTH))
        .map(|e| e.id)
        .collect();
    if !on(world, LONG_NIGHT) {
        for c in out {
            if super::combat::fought_by(world, c).is_none() && super::mind::name(world, c).is_none()
            {
                super::combat::narrate_room(
                    world,
                    c,
                    "The night-moth goes up into the first grey of the morning and is not there.",
                );
                world
                    .record(
                        foxing_log::Actor::Driver,
                        foxing_store::StoreEvent::EntityRemoved { id: c },
                    )
                    .map_err(|e| e.to_string())?;
            }
        }
        return Ok(());
    }
    let Some(def) = super::combat::def_by_name(NIGHT_MOTH) else {
        return Ok(());
    };
    for key in MOTH_ROOMS {
        let Some(room) = super::rooms::room_by_key(world, key) else {
            continue;
        };
        let here = out
            .iter()
            .filter(|c| world.store.entity(**c).and_then(|e| e.parent) == Some(room))
            .count();
        for _ in here..MOTHS_A_ROOM {
            let c = super::combat::spawn_one(world, room, def).map_err(|e| e.to_string())?;
            // Drawn as a mothwing is, in the night's color.
            world
                .record(
                    foxing_log::Actor::Driver,
                    foxing_store::StoreEvent::ComponentSet {
                        id: c,
                        component: super::SPRITE.into(),
                        fields: super::sprite_fields(def.glyph, def.tint, "night-moth"),
                    },
                )
                .map_err(|e| e.to_string())?;
            super::combat::narrate_room(world, c, "A night-moth comes off the dark of the wall, the size of a hand. It is the Long Night; there are none on any other.");
        }
    }
    Ok(())
}

/// The Lees: the Midden's door to it stands open in the Year's Lees and no other
/// day. Shut, whoever is inside is put out by the way they came.
fn lees(world: &mut World) -> Result<(), String> {
    let (Some(midden), Some(room)) = (
        super::rooms::room_by_key(world, "midden"),
        super::rooms::room_by_key(world, LEES_ROOM),
    ) else {
        return Ok(());
    };
    let open = on(world, YEARS_LEES);
    let changed = super::rooms::set_door(world, midden, LEES_DOOR, open.then_some(room))?;
    super::rooms::set_door(world, room, "out", open.then_some(midden))?;
    if super::plain_bool(world, room, super::ROOM, "hidden") == open {
        let mut changes = std::collections::BTreeMap::new();
        changes.insert(
            "hidden".to_string(),
            foxing_store::Field::Plain(json!(!open)),
        );
        super::bindery::set_fields(world, foxing_log::Actor::Driver, room, super::ROOM, changes)
            .map_err(|e| e.to_string())?;
    }
    if open && changed {
        let any = world
            .store
            .children(midden)
            .find(|e| e.kind == "citizen")
            .map(|e| e.id);
        if let Some(any) = any {
            super::combat::narrate_room(world, any, "A trapdoor nobody has seen all year stands open in the Midden's floor, and a smell of wine comes up out of it (`travel lees`).");
        }
    }
    if !open {
        let inside: Vec<(foxing_store::EntityId, Option<String>)> = world
            .store
            .children(room)
            .filter(|e| e.kind == "citizen" || e.kind == "creature")
            .map(|e| (e.id, e.owner.clone()))
            .collect();
        for (id, owner) in inside {
            world
                .record(
                    foxing_log::Actor::Driver,
                    foxing_store::StoreEvent::EntityMoved {
                        id,
                        parent: Some(midden),
                    },
                )
                .map_err(|e| e.to_string())?;
            if let Some(o) = owner {
                super::combat::narrate(world, &o, "The year turned while you stood in the Lees: the cask is dry, the cellar is not there, and you are standing in the Midden with the trapdoor gone from under you.".to_string());
            }
        }
    }
    Ok(())
}

/// A memory made to fade this much slower than it was made to (the night-moth's).
pub fn keep_longer(world: &mut World, chunk: foxing_store::EntityId, by: f64) {
    let Ok(t) = world.store.timed_field(chunk, super::CHUNK, "value") else {
        return;
    };
    // (D135 b: a memory in its slow first hour keeps that hour, and the halving it
    // has after is the longer one.)
    if let Some((_, half)) = super::memory::fresh(world, chunk) {
        let _ = world.record(
            foxing_log::Actor::Driver,
            foxing_store::StoreEvent::FieldSet {
                id: chunk,
                component: super::CHUNK.into(),
                field: "half_ms".into(),
                value: serde_json::json!((half as f64 * by) as i64),
            },
        );
        let _ = world.record(
            foxing_log::Actor::Driver,
            foxing_store::StoreEvent::FieldRecurved {
                id: chunk,
                component: super::CHUNK.into(),
                field: "value".into(),
                curve: foxing_time::Curve::Exponential {
                    half_life: foxing_time::Duration(((half as f64 * by) as i64) * 2),
                },
            },
        );
        return;
    }
    if let foxing_time::Curve::Exponential { half_life } = t.curve {
        let _ = world.record(
            foxing_log::Actor::Driver,
            foxing_store::StoreEvent::FieldRecurved {
                id: chunk,
                component: super::CHUNK.into(),
                field: "value".into(),
                curve: foxing_time::Curve::Exponential {
                    half_life: foxing_time::Duration((half_life.0 as f64 * by) as i64),
                },
            },
        );
    }
}

/// One small thing of the season's own, in a room where somebody is to see it: the
/// happenings were the same six whatever the month (C5).
const HAPPENINGS: &[(&str, &str, &str)] = &[
    ("first-pages", "archive", "Somewhere in the stacks a book that has never been opened is opened, and shut again. It is the First Pages; the year has not been written on yet."),
    ("unsent-letters", "lantern-row", "A letter goes down the Row on the wind, sealed and addressed in a careful hand, and does not stop at any door."),
    ("spring-audit", "clocktower", "A clerk nobody sent for is counting the Clocktower's stairs aloud, and getting a different figure each time. It is the Spring Audit."),
    ("misfiling", "archive", "Every book on the nearest shelf is one place to the left of where it was. It is the Misfiling; nobody will put them back."),
    ("green-week", "orchard", "The grass has come up through the path overnight, and the path does not seem to mind. It is the Green Week."),
    ("short-night", "watch-fire", "The fire has been lit for an hour and it is already getting light. It is the Short Night."),
    ("dog-days", "midden", "Nothing in the Midden moves, and it is too hot to ask it to. It is the Dog Days; even the flies are sitting down."),
    ("gleaning", "orchard", "Somebody has been through the long grass with a basket and left it at the wall, half full of what the picking missed. It is the Gleaning."),
    ("evening-out", "clocktower", "For one swing the Clocktower's pendulum hangs dead center and nothing ticks. It is the Evening-Out: the day and the night weigh the same."),
    ("borrowed-faces", "lantern-row", "Someone passes under the lanterns wearing a face you know, and it is not theirs, and they nod as if it were."),
    ("fog-month", "threshold", "The fog comes in at the Threshold's door like something that has been asked to wait outside and has not."),
    ("ripe-week", "orchard-wall", "A smell of fruit comes over the wall, a whole year of it at once. It is the Ripe Week."),
    ("one-story", "lantern-row", "Every lantern in the Row has been trimmed and lit, though nobody saw it done. It is the Night of One Story, and the fog is at the end of the street."),
    ("lean-weeks", "lantern-row", "The lamplighter has cut the wicks short to make the oil go round, and the Row burns tallow tonight. It is the Lean Weeks; the ends are there for whoever gathers them."),
    ("long-night", "clocktower", "The Clocktower strikes an hour it has struck already tonight, and nobody objects. It is the Long Night; the moths are out."),
    ("years-lees", "midden", "A smell of wine comes up through the Midden's floor, and the sound of a tap left dripping. It is the Year's Lees."),
];

/// The season's own happening, if one is on and anybody is there to see it.
pub fn happening(world: &mut World) -> Result<bool, String> {
    let keys: Vec<&'static str> = now_on(world).iter().map(|s| s.key).collect();
    for (key, room_key, line) in HAPPENINGS {
        if !keys.contains(key) {
            continue;
        }
        let Some(r) = super::life::room(world, room_key) else {
            continue;
        };
        let Some(any) = world
            .store
            .children(r)
            .find(|e| e.kind == "citizen" || e.kind == "creature")
            .map(|e| e.id)
        else {
            continue;
        };
        super::combat::narrate_room(world, any, line);
        super::life::note_happening(world, "season", r, json!({"season": key, "said": line}));
        return Ok(true);
    }
    Ok(false)
}

/// The seasons that are on.
pub fn now_on(world: &World) -> Vec<&'static Season> {
    match today(world) {
        Some(md) => SEASONS.iter().filter(|s| within(s, md)).collect(),
        None => Vec::new(),
    }
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const DAYS_IN: [u32; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

fn day_of_year(md: (u32, u32)) -> i64 {
    DAYS_IN[..(md.0 as usize - 1).min(11)].iter().sum::<u32>() as i64 + md.1 as i64
}

fn date_said(md: (u32, u32)) -> String {
    format!("{} {}", md.1, MONTHS[(md.0 as usize - 1).min(11)])
}

fn span_said(s: &Season) -> String {
    if s.from == s.to {
        date_said(s.from)
    } else if s.from.0 == s.to.0 {
        format!("{} to {}", s.from.1, date_said(s.to))
    } else {
        format!("{} to {}", date_said(s.from), date_said(s.to))
    }
}

/// Days from `md` until `to` comes round, 0 for today.
fn days_until(md: (u32, u32), to: (u32, u32)) -> i64 {
    (day_of_year(to) - day_of_year(md)).rem_euclid(365)
}

/// The almanac, as a paragraph: the date, what is on, what comes next.
pub fn said(world: &World) -> (String, serde_json::Value) {
    let Some(md) = today(world) else {
        return (
            "The almanac has not been opened yet: the calendar begins on 6 November 2026.".into(),
            json!({"today": null}),
        );
    };
    // The weekday too: the Docent, given the date alone, called a Wednesday a
    // Tuesday and put Sunday on the 28th (the Watch of 11-25).
    const DAYS: [&str; 7] = [
        "Thursday",
        "Friday",
        "Saturday",
        "Sunday",
        "Monday",
        "Tuesday",
        "Wednesday",
    ];
    let weekday = DAYS[(world.now().0.div_euclid(86_400_000)).rem_euclid(7) as usize];
    let mut lines = vec![format!(
        "The almanac, {}, a {weekday} (the world keeps UTC).",
        date_said(md)
    )];
    // X14: the day is the world's own, and the almanac owns up to not knowing why.
    if let Some(day) = super::daynight::almanac_said(world) {
        lines.push(day);
    }
    let mut on_now = Vec::new();
    let mut ahead: Vec<(i64, String, serde_json::Value)> = Vec::new();
    let mut ahead_json: Vec<serde_json::Value> = Vec::new();
    for s in SEASONS {
        if within(s, md) {
            let left = days_until(md, s.to);
            lines.push(format!(
                "It is {}, {}: {}. {}",
                s.name,
                span_said(s),
                s.does,
                match left {
                    0 => "Today is its last day.".to_string(),
                    1 => "It ends tomorrow.".to_string(),
                    n => format!("It ends in {n} days, with {}.", date_said(s.to)),
                }
            ));
            on_now.push(json!({"key": s.key, "name": s.name, "days_left": left}));
        } else {
            let n = days_until(md, s.from);
            ahead.push((
                n,
                format!(
                    "{} ({}; in {n} day{}): {}",
                    s.name,
                    span_said(s),
                    if n == 1 { "" } else { "s" },
                    s.does
                ),
                json!({"key": s.key, "name": s.name, "in_days": n}),
            ));
        }
    }
    // The Conclave's holidays stand on the same calendar: listed after the
    // seasons, the rule said once.
    let mut days: Vec<(i64, String)> = super::life::NAMED_DAYS
        .iter()
        .map(|(m, d, name)| {
            let n = days_until(md, (*m, *d));
            ahead_json.push(json!({"key": "holiday", "name": name, "in_days": n}));
            (
                n,
                if n == 0 {
                    format!("{name} (today)")
                } else if n > 60 {
                    format!("{name} ({})", date_said((*m, *d)))
                } else {
                    format!(
                        "{name} ({}; in {n} day{})",
                        date_said((*m, *d)),
                        if n == 1 { "" } else { "s" }
                    )
                },
            )
        })
        .collect();
    days.sort_by_key(|(n, _)| *n);
    ahead.sort_by_key(|(n, _, _)| *n);
    if on_now.is_empty() {
        lines.push("Nothing is in season today.".into());
    }
    // The next one said whole; the rest of the year by name and date, the days
    // counted only for what is within two months (the Night's Watch: seven hundred
    // words in one paragraph, and `almanac <season>` reads any one whole).
    if let Some((_, next, _)) = ahead.first() {
        lines.push(format!("Next: {next}."));
    }
    if ahead.len() > 1 {
        lines.push(format!(
            "Then:\n  {}.",
            ahead
                .iter()
                .skip(1)
                .map(|(n, s, v)| {
                    let head = s.split(": ").next().unwrap_or(s).to_string();
                    let head = if *n > 60 {
                        head.split("; in ")
                            .next()
                            .map(|h| format!("{h})"))
                            .unwrap_or(head)
                    } else {
                        head
                    };
                    match OWN.iter().find(|(k, _)| v["key"] == *k) {
                        Some((_, own)) => format!("{head}, with {own}"),
                        None => head,
                    }
                })
                .collect::<Vec<_>>()
                .join(";\n  ")
        ));
    }
    lines.push(format!(
        "The Conclave's holidays (it does not sit, and something is left at the Threshold): {}; and the Clerks' Sabbath: {} (UTC).{}",
        days.iter().map(|(_, s)| s.clone()).collect::<Vec<_>>().join("; "),
        super::life::sabbath_said(world.now().0),
        if super::life::holiday(world) == Some(super::life::SABBATH) {
            " Today is one."
        } else if super::life::holiday_at(world.now().0 + 86_400_000).is_some() {
            // Watch 33: a Tuesday's almanac did not say the shop would be shut next day.
            " Tomorrow is a holiday: the Conclave does not sit and the Souvenir Shop is shut."
        } else {
            ""
        }
    ));
    // (Watch 35: an agent typed the line this taught and the gate refused it.)
    lines.push("`almanac <season>` reads one season whole (`almanac lees`; through the gate, `almanac \"lees\"`).".to_string());
    (
        // Watch 34: one unbroken paragraph on a phone; a line to each part.
        lines.join("\n"),
        json!({
            "today": {"month": md.0, "day": md.1},
            "on": on_now,
            "ahead": ahead.into_iter().map(|(_, _, v)| v).chain(ahead_json).collect::<Vec<_>>(),
        }),
    )
}

/// What three seasons have of their own, in a few words, for the year's list.
const OWN: &[(&str, &str)] = &[
    (LEAN_WEEKS, "tallow to gather where lanterns burn"),
    (LONG_NIGHT, "night-moths to fight in Lantern Row, at the Orchard Wall and in the Clocktower, and what is earned keeping twice as long"),
    (YEARS_LEES, "a door open in the Midden (`travel lees`) and every named creature wanting one story, the last of something"),
    (RIPE_WEEK, "ripe hours falling in the Orchard"),
];

/// One season whole, by any word of its name or its key (`almanac lees`).
pub fn one(world: &World, asked: &str) -> Option<String> {
    let want = asked.trim().trim_matches('"').to_lowercase();
    let want = want.trim_start_matches("the ").to_string();
    if want.is_empty() {
        return None;
    }
    // Watch 33: `almanac lean` read the Gleaning (g-lean-ing), three testers of
    // three: the whole name, then a whole word of it, then a word's beginning, and
    // a run of letters inside a word last. Of several the soonest, the rest named.
    let words = |s: &Season| -> Vec<String> {
        s.name
            .to_lowercase()
            .split(|c: char| !c.is_alphanumeric() && c != '\'')
            .map(|w| w.trim_end_matches("'s").trim_end_matches('s').to_string())
            .filter(|w| w.len() > 2 && w != "the")
            .chain(
                s.key
                    .split('-')
                    .map(|w| w.trim_end_matches('s').to_string()),
            )
            .collect()
    };
    // (Watch 34: "week" passed over the Lean Weeks, four days off, for the Green Week.)
    let w1 = want
        .trim_end_matches("'s")
        .trim_end_matches('s')
        .to_string();
    let tiers: [&dyn Fn(&Season) -> bool; 5] = [
        &|s| s.key == want || s.name.to_lowercase().trim_start_matches("the ") == want,
        &|s| words(s).contains(&w1),
        &|s| words(s).iter().any(|w| w.starts_with(&w1)),
        &|s| s.name.to_lowercase().contains(&want),
        // ("Year Lees", without the apostrophe: each word asked is a word of the name.)
        &|s| {
            let asked: Vec<String> = want
                .split_whitespace()
                .map(|w| w.trim_end_matches("'s").trim_end_matches('s').to_string())
                .filter(|w| w != "the")
                .collect();
            !asked.is_empty() && asked.iter().all(|a| words(s).contains(a))
        },
    ];
    let md = today(world);
    let mut found: Vec<&Season> = Vec::new();
    for t in tiers {
        found = SEASONS.iter().filter(|s| t(s)).collect();
        if !found.is_empty() {
            break;
        }
    }
    found.sort_by_key(|s| match md {
        Some(md) if within(s, md) => 0,
        Some(md) => days_until(md, s.from),
        None => 0,
    });
    let s = *found.first()?;
    let also = if found.len() > 1 {
        format!(
            " (That word is also in {}: `almanac` with more of the name reads another.)",
            found[1..]
                .iter()
                .map(|s| s.name)
                .collect::<Vec<_>>()
                .join(", ")
        )
    } else {
        String::new()
    };
    let when = match today(world) {
        Some(md) if within(s, md) => "it is on now".to_string(),
        Some(md) => match days_until(md, s.from) {
            1 => "it begins tomorrow".to_string(),
            n => format!("it begins in {n} days"),
        },
        None => "the calendar has not begun".to_string(),
    };
    Some(format!(
        "{}, {} ({when}): {}.{also}",
        cap(s.name),
        span_said(s),
        s.does
    ))
}

/// What a season does, in its first sentence: the whole of it is the almanac's.
fn first_of(does: &str) -> &str {
    does.split_once(". ").map(|(a, _)| a).unwrap_or(does)
}

/// R277, what was left ("A season's bells reach names in the world at that half
/// hour; one who comes later reads `almanac`", if it thinks to): what began while a
/// name was away, for the welcome that says what changed. A season's first day
/// begins at midnight, UTC.
pub fn began_since(world: &World, away_ms: i64) -> Option<String> {
    let md = today(world)?;
    let now = world.now().0;
    let day = 86_400_000_i64;
    let said: Vec<String> = now_on(world)
        .into_iter()
        .filter(|s| {
            let into = (day_of_year(md) - day_of_year(s.from)).max(0);
            now.div_euclid(day) * day - into * day > now - away_ms
        })
        .map(|s| {
            format!(
                "{} began ({}): {}",
                s.name,
                if s.from == s.to {
                    "today only".to_string()
                } else {
                    format!("until {}", date_said(s.to))
                },
                first_of(s.does)
            )
        })
        .collect();
    (!said.is_empty()).then(|| format!("{} (`almanac` has the rest)", said.join("; and ")))
}

/// R277: and at the Threshold, where every name first stands, the season by name
/// and by what it does, in a line.
pub fn threshold_line(world: &World) -> Option<String> {
    let on = now_on(world);
    if on.is_empty() {
        return None;
    }
    Some(
        on.iter()
            .map(|s| {
                format!(
                    "It is {} ({}): {}. (`almanac` has the rest, and the year.)",
                    s.name,
                    if s.from == s.to {
                        "today only".to_string()
                    } else {
                        format!("until {}", date_said(s.to))
                    },
                    first_of(s.does)
                )
            })
            .collect::<Vec<_>>()
            .join(" "),
    )
}

/// One line for `time` and the Threshold: what is in season, if anything.
pub fn line(world: &World) -> Option<String> {
    let on = now_on(world);
    if on.is_empty() {
        return None;
    }
    Some(format!(
        "In season: {} (`almanac`).",
        on.iter().map(|s| s.name).collect::<Vec<_>>().join(", ")
    ))
}

pub fn register(world: &mut World) {
    world.register(
        CommandSpec::new(
            "disremembered.almanac",
            "The world's calendar: today's date (UTC), what is in season and what it changes, and what comes next with the days until it; with a season's name, that season whole. There is a season in every month. Most change one thing (a night when every named creature wants one story, a week when wants pay more, a time when what is earned keeps longer); some have a thing of their own besides (November's fog and ripe hours; December's tallow in the Lean Weeks, night-moths on the Long Night, and the Lees, a room open the year's last four days). The Conclave's holidays stand on the same calendar.",
        )
        .param("season", foxing_registry::ParamType::Text, false, "a season, by any word of its name (`almanac lees`, `almanac \"Long Night\"`): that one whole. Without it, the year."),
        Box::new(|w: &mut World, ctx, args: &Args| {
            me(w, ctx)?;
            if let Some(asked) = args.str("season").filter(|s| !s.trim().is_empty()) {
                // Watch 33: `almanac sabbath` and `almanac holidays` found no season.
                let low = asked.to_lowercase();
                if ["sabbath", "holiday", "clerks"].iter().any(|h| low.contains(h)) {
                    let text = said(w).0;
                    if let Some(i) = text.find("The Conclave's holidays") {
                        let part = text[i..].split("`almanac <season>`").next().unwrap_or("").trim().to_string();
                        return Ok(Outcome::new(if part.contains("Souvenir Shop is shut") { part } else { format!("{part} On a holiday the Souvenir Shop is shut, and the Conclave does not divide.") }, json!({"season": "holidays"})));
                    }
                }
                return match one(w, asked) {
                    Some(text) => Ok(Outcome::new(text, json!({"season": asked}))),
                    None => Err(foxing_registry::CommandError::precondition(format!(
                        "The almanac has no season called {}. It has: {}.",
                        asked.trim(),
                        SEASONS.iter().map(|s| s.name).collect::<Vec<_>>().join(", ")
                    ))),
                };
            }
            let (text, data) = said(w);
            Ok(Outcome::new(text, data))
        }),
    );
}
