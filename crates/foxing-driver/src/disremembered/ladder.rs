//! D177 a (David, 12-20: "d177:d"): one errand a door. Every door of the world
//! that asks a level has a thing to do behind it, which pays a fixed prize, whole,
//! once a day: what the level is for. `ladder` lists them all, done, open and
//! ahead, and the card offers the highest one open and undone.
//!
//! An errand is a kind felled in a room behind the door (a kind told at is felled
//! by telling). The prize is a share of the door's level, not sized by the name's
//! own, so it is worth the same to whoever stands there.

use std::collections::BTreeMap;

use foxing_registry::{ActorKind, Args, CommandError, CommandSpec, Outcome};
use foxing_store::{EntityId, Field};
use serde_json::{json, Value};

use super::{find_citizen, plain_num, plain_str, Curves, CITIZEN, ROOM};
use crate::world::World;

pub struct Errand {
    /// The door's room, as `rooms::GATES` keys it.
    pub door: &'static str,
    /// The kind to fell.
    pub kind: &'static str,
    /// The room it is to be felled in.
    pub at: &'static str,
}

/// Every door's errand, in the order a name meets the doors.
pub const ERRANDS: &[Errand] = &[
    Errand {
        door: "shallows",
        kind: "hollow",
        at: "shallows",
    },
    Errand {
        door: "mezzanine",
        kind: "proofreader",
        at: "proof-room",
    },
    Errand {
        door: "stairwell",
        kind: "dust devil",
        at: "stairwell",
    },
    Errand {
        door: "trail-stile",
        kind: "sigh",
        at: "trail-meadow",
    },
    Errand {
        door: "lower-stacks",
        kind: "shelf mouse",
        at: "lost-things",
    },
    Errand {
        door: "cistern",
        kind: "drowned",
        at: "cistern",
    },
    Errand {
        door: "trail-hollow-way",
        kind: "footpad",
        at: "trail-hollow-way",
    },
    Errand {
        door: "wing-wrack",
        kind: "hermit",
        at: "wing-kelp",
    },
    Errand {
        door: "clocktower",
        kind: "hourhand",
        at: "clocktower",
    },
    Errand {
        door: "ossuary",
        kind: "revenant",
        at: "ossuary",
    },
    Errand {
        door: "carrels",
        kind: "usher",
        at: "carrels",
    },
    Errand {
        door: "wing-binder",
        kind: "axolotl",
        at: "wing-binder",
    },
    Errand {
        door: "gallery",
        kind: "sitter",
        at: "gallery",
    },
    Errand {
        door: "wing-vault",
        kind: "lamprey",
        at: "wing-vault",
    },
    Errand {
        door: "deep-reserve",
        kind: "cataloguer",
        at: "deep-reserve",
    },
    Errand {
        door: "oubliette",
        kind: "keeper",
        at: "oubliette",
    },
    Errand {
        door: "tally-deep",
        kind: "tallier",
        at: "tally-deep",
    },
    Errand {
        door: "purse-room",
        kind: "warden",
        at: "purse-room",
    },
];

/// D183 d (David, 12-21: "d183:d"): a second errand a door. Three Watches (146
/// to 148) had a name climb by firsts of a kind and by errands and by little
/// else, and stop near 180 in an hour; a kill's pay moved nothing. Each door but
/// the Uncounted Deep has a second kind to fell, in another room a name of that
/// door's level can reach, paid as the first is and once a day as the first is.
/// Which kind and where is my call, door by door.
pub const SECONDS: &[Errand] = &[
    Errand {
        door: "shallows",
        kind: "ragpicker",
        at: "midden",
    },
    Errand {
        door: "mezzanine",
        kind: "erratum",
        at: "errata-desk",
    },
    Errand {
        door: "stairwell",
        kind: "lanternfly",
        at: "lantern-row",
    },
    Errand {
        door: "trail-stile",
        kind: "longsight",
        at: "trail-lookout",
    },
    Errand {
        door: "lower-stacks",
        kind: "bookworm",
        at: "overdue-desk",
    },
    Errand {
        door: "cistern",
        kind: "hollow",
        at: "undertow",
    },
    Errand {
        door: "trail-hollow-way",
        kind: "picnicker",
        at: "trail-picnic",
    },
    Errand {
        door: "wing-wrack",
        kind: "newtling",
        at: "wing-pool",
    },
    Errand {
        door: "clocktower",
        kind: "engrosser",
        at: "tally-room",
    },
    Errand {
        door: "ossuary",
        kind: "gardener",
        at: "trail-afternoon",
    },
    Errand {
        door: "carrels",
        kind: "censor",
        at: "periodicals",
    },
    Errand {
        door: "wing-binder",
        kind: "anemone",
        at: "wing-long",
    },
    Errand {
        door: "gallery",
        kind: "tipstaff",
        at: "brass-rail",
    },
    Errand {
        door: "wing-vault",
        kind: "drowned",
        at: "wing-sump",
    },
    Errand {
        door: "deep-reserve",
        kind: "custodian",
        at: "strongroom",
    },
    Errand {
        door: "oubliette",
        kind: "tapster",
        at: "counting-bar",
    },
    Errand {
        door: "purse-room",
        kind: "assayer",
        at: "assay-office",
    },
];

/// L2j (David, 12-21: "let's build all"): the teller's errands. A door's level
/// opens a telling as it opens a fight, paid as an errand is (whole, once a
/// visit). As proposed they were tellings behind each door; the named listeners
/// of this world live in dug rooms and the Kept House and not behind its doors,
/// so a teller's errand is a form told to any listener, and the door is the level
/// that opens it. `(door, form, what it is)`; a form that is a number is that many
/// things told that paid, this visit.
pub const TELLS: &[(&str, &str, &str)] = &[
    (
        "mezzanine",
        "story",
        "tell a named creature the story it wants",
    ),
    (
        "trail-stile",
        "ballad",
        "sing a named creature a ballad of a name's deeds",
    ),
    ("lower-stacks", "jest", "tell a named creature a jest"),
    ("cistern", "eulogy", "speak a eulogy to a named creature"),
    ("trail-hollow-way", "flyting", "win a flyting"),
    ("wing-wrack", "5", "tell five things that pay, today"),
    ("ossuary", "12", "tell twelve things that pay, today"),
    // D188 c (David, 12-22: "d188:c"): seven more, for the doors from 300 to 700
    // (Watch 158: "a teller levels by the blade": none stood past 250). A form
    // with a count is that many of it told, this visit.
    (
        "gallery",
        "retelling",
        "retell a piece you keep to a named creature",
    ),
    ("wing-sump", "jest*3", "tell three jests, today"),
    ("wing-vault", "20", "tell twenty things that pay, today"),
    // (Watch 162: three ballads and two eulogies stood here, "OPEN" and a dead
    // end: a listener hears one ballad and one eulogy of a name a day, and a
    // name at 400 has sung to every one in reach.)
    ("wing-court", "30", "tell thirty things that pay, today"),
    (
        "deep-reserve",
        "retelling*3",
        "retell pieces you keep three times, today",
    ),
    ("oubliette", "flyting*2", "win two flytings, today"),
    ("tally-deep", "40", "tell forty things that pay, today"),
];

fn tell_level(door: &str) -> f64 {
    super::rooms::GATES
        .iter()
        .find(|(k, _)| *k == door)
        .map(|(_, l)| *l)
        .unwrap_or(0.0)
}

/// The teller's errand a name meets first: the level that opens it, and what it is.
pub fn first_tell() -> (f64, &'static str) {
    TELLS
        .iter()
        .map(|t| (tell_level(t.0), t.2))
        .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
        .unwrap_or((0.0, ""))
}

pub fn tell_prize(door: &str) -> f64 {
    (tell_level(door) * PRIZE_SHARE).round().max(PRIZE_LEAST)
}

/// The teller's errands open to this name and not done this visit:
/// `(what it is, its prize)`, the highest door's first.
pub fn tells_open(world: &World, actor: &str) -> Vec<(String, f64)> {
    let Some(f) = find_citizen(world, actor) else {
        return Vec::new();
    };
    let level = super::memory::level(world, f.window).round();
    let mut out: Vec<(f64, String, f64)> = TELLS
        .iter()
        .filter(|t| tell_level(t.0) <= level && !done(world, f.citizen, &format!("{}/t", t.0)))
        .map(|t| (tell_level(t.0), t.2.to_string(), tell_prize(t.0)))
        .collect();
    out.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    out.into_iter().map(|(_, w, p)| (w, p)).collect()
}

/// The teller's errand of one plain form (a ballad, a eulogy), where the name's
/// level has opened it and it is not done this visit: its prize.
pub fn tell_open(world: &World, actor: &str, form: &str) -> Option<f64> {
    let f = find_citizen(world, actor)?;
    let level = super::memory::level(world, f.window).round();
    TELLS
        .iter()
        .find(|t| t.1 == form)
        .filter(|t| tell_level(t.0) <= level && !done(world, f.citizen, &format!("{}/t", t.0)))
        .map(|t| tell_prize(t.0))
}

/// A thing told that paid, as the ladder sees it: the teller's errand of its
/// form, and the counted ones, where the name's level has opened them.
pub fn on_told(world: &mut World, actor: &str, form: &str) {
    tells(world, actor, form, true);
}

/// The counted errands looked at again, with nothing told: when a command is
/// done, and at a kill, so one whose door the level has just reached is paid then.
/// (Watch 180, a phone: "tell five things that pay, today" at "0 of 5 so far",
/// paid a minute later by `read table`, and the night before. R610 counted a
/// telling at every look, so any five commands were five things told.)
pub fn look_again(world: &mut World, actor: &str) {
    tells(world, actor, "", false);
}

fn tells(world: &mut World, actor: &str, form: &str, a_telling: bool) {
    let Some(f) = find_citizen(world, actor) else {
        return;
    };
    let level = super::memory::level(world, f.window).round();
    let curves = Curves::from_env();
    // How many told today, and how many of this form, kept beside the errands done.
    let session = day(world);
    let told = if a_telling {
        let mut map = done_map(world, f.citizen);
        let had = told_today(world, f.citizen);
        map.insert("n/all".to_string(), json!([session, had + 1]));
        let mut changes = BTreeMap::new();
        changes.insert("ladder".to_string(), Field::Plain(Value::Object(map)));
        let _ = super::set_citizen_fields(world, actor, f.citizen, changes);
        had + 1
    } else {
        told_today(world, f.citizen)
    };
    let of_form = if form.is_empty() {
        0
    } else {
        let mut map = done_map(world, f.citizen);
        let key = format!("n/{form}");
        let had = map
            .get(&key)
            .and_then(|v| v.as_array())
            .filter(|a| a.first().and_then(|s| s.as_f64()) == Some(session))
            .and_then(|a| a.get(1).and_then(|n| n.as_u64()))
            .unwrap_or(0);
        map.insert(key, json!([session, had + 1]));
        let mut changes = BTreeMap::new();
        changes.insert("ladder".to_string(), Field::Plain(Value::Object(map)));
        let _ = super::set_citizen_fields(world, actor, f.citizen, changes);
        had + 1
    };
    let _ = of_form;
    // (Watch 163, a teller: "retell three times (OPEN to you: 9 of 3 so far)",
    // unpaid until one more retelling; "5 of 5" and "20 of 20" likewise. A counted
    // errand was looked at as the thing was told, before its pay had lifted the
    // level to the errand's door, and one of a form only at a telling of that
    // form.) Each is met by the count kept, whatever is being told now, and the
    // card's hook looks again when the command is done.
    let counts = done_map(world, f.citizen);
    let had = |of: &str| {
        counts
            .get(&format!("n/{of}"))
            .and_then(|v| v.as_array())
            .filter(|a| a.first().and_then(|s| s.as_f64()) == Some(session))
            .and_then(|a| a.get(1).and_then(|n| n.as_u64()))
            .unwrap_or(0)
    };
    for t in TELLS {
        let key = format!("{}/t", t.0);
        let met = match (t.1.parse::<u64>(), t.1.split_once('*')) {
            (Ok(n), _) => told >= n,
            (_, Some((of, n))) => had(of) >= n.parse::<u64>().unwrap_or(u64::MAX),
            _ => had(t.1) >= 1,
        };
        if !met || tell_level(t.0) > level || done(world, f.citizen, &key) {
            continue;
        }
        let pays = tell_prize(t.0);
        let door = room_named(world, t.0);
        if super::memory::earn_chunk(
            world,
            actor,
            f.window,
            &format!("the teller's errand of {door}"),
            pays,
            1.0,
            &curves,
        )
        .is_err()
        {
            continue;
        }
        let mut map = done_map(world, f.citizen);
        map.insert(key, json!(session));
        let mut changes = BTreeMap::new();
        changes.insert("ladder".to_string(), Field::Plain(Value::Object(map)));
        let _ = super::set_citizen_fields(world, actor, f.citizen, changes);
        super::combat::narrate(
            world,
            actor,
            format!(
                "{} the teller's errand of {door} (a door for level {:.0}), to {}: {pays:.0} XP more, whole and not sized to your level, once a day (`ladder`).",
                // (Watch 172: said after a kill, of a story told rooms ago.)
                if form.is_empty() {
                    "Your level has just reached a door whose errand you had done already:"
                } else {
                    "That was"
                },
                tell_level(t.0),
                t.2
            ),
        );
    }
}

/// Every errand, a door's first and then its second, in the doors' order.
pub fn all() -> Vec<&'static Errand> {
    let mut out = Vec::new();
    for e in ERRANDS {
        out.push(e);
        out.extend(SECONDS.iter().filter(|s| s.door == e.door));
    }
    out
}

/// What an errand is kept under: its door, and a second's with a mark.
pub fn key(e: &Errand) -> String {
    if SECONDS
        .iter()
        .any(|s| s.door == e.door && s.kind == e.kind && s.at == e.at)
    {
        format!("{}/2", e.door)
    } else {
        e.door.to_string()
    }
}

/// What a door's errand pays, of the door's level, and the least it pays.
// D178 a: 5 in 100, and 4 at the least (it was 8 and 5).
pub const PRIZE_SHARE: f64 = 0.05;
pub const PRIZE_LEAST: f64 = 4.0;

pub fn level_of(e: &Errand) -> f64 {
    super::rooms::GATES
        .iter()
        .find(|(k, _)| *k == e.door)
        .map(|(_, l)| *l)
        .unwrap_or(0.0)
}

pub fn prize(e: &Errand) -> f64 {
    (level_of(e) * PRIZE_SHARE).round().max(PRIZE_LEAST)
}

fn room_named(world: &World, key: &str) -> String {
    world
        .store
        .of_kind("room")
        .find(|r| plain_str(world, r.id, ROOM, "key") == Some(key))
        .and_then(|r| plain_str(world, r.id, ROOM, "name"))
        .unwrap_or(key)
        .to_string()
}

fn done_map(world: &World, citizen: EntityId) -> serde_json::Map<String, Value> {
    world
        .store
        .entity(citizen)
        .and_then(|e| e.components.get(CITIZEN))
        .and_then(|c| c.fields.get("ladder"))
        .and_then(|f| match f {
            Field::Plain(v) => v.as_object().cloned(),
            _ => None,
        })
        .unwrap_or_default()
}

/// D199 a (David, 12-27): errands open again once a day, at midnight UTC with the
/// slips, whatever the visits. (Since R604 a visit begins again after ten minutes
/// away, and "once a day" let every errand be done again after a short break:
/// Watch 178, two names from nothing to level 221 and 250 in fifty minutes.) The
/// stamp an errand done is kept under: the day, counted from the epoch in UTC.
pub fn day(world: &World) -> f64 {
    world.now().0.div_euclid(DAY_MS) as f64
}

/// How long until the ladder opens again.
pub fn opens_in(world: &World) -> String {
    super::combat::human(DAY_MS - world.now().0.rem_euclid(DAY_MS))
}

const DAY_MS: i64 = 86_400_000;

/// Things told today that paid, as the counted errands count them.
fn told_today(world: &World, citizen: EntityId) -> u64 {
    done_map(world, citizen)
        .get("n/all")
        .and_then(|v| v.as_array())
        .filter(|a| a.first().and_then(|s| s.as_f64()) == Some(day(world)))
        .and_then(|a| a.get(1).and_then(|n| n.as_u64()))
        .unwrap_or(0)
}

/// Whether this name has done this door's errand today.
pub fn done(world: &World, citizen: EntityId, door: &str) -> bool {
    let session = day(world);
    done_map(world, citizen).get(door).and_then(|v| v.as_f64()) == Some(session)
}

/// A kill, as the ladder sees it: where it is a door's errand not yet done this
/// visit, the prize is earned (whole, a memory of its own) and the line to say.
#[allow(clippy::too_many_arguments)]
pub fn on_kill(
    world: &mut World,
    actor: &str,
    citizen: EntityId,
    window: EntityId,
    kind: &str,
    room: EntityId,
    curves: &Curves,
) -> Result<Option<String>, CommandError> {
    // (Watch 151, two seats: "tell five things that pay, this visit (OPEN to you)"
    // with six told, and it paid on a seventh: a counted errand was looked at only
    // when a thing was told.) A kill that lifts a level looks at them too.
    look_again(world, actor);
    let here = plain_str(world, room, ROOM, "key")
        .unwrap_or("")
        .to_string();
    let Some(e) = all().into_iter().find(|e| e.kind == kind && e.at == here) else {
        return Ok(None);
    };
    if done(world, citizen, &key(e)) || level_of(e) > super::memory::level(world, window).round() {
        return Ok(None);
    }
    let pays = prize(e);
    let door = room_named(world, e.door);
    super::memory::earn_chunk(
        world,
        actor,
        window,
        &format!("the errand of {door}"),
        pays,
        1.0,
        curves,
    )?;
    let session = day(world);
    let mut map = done_map(world, citizen);
    map.insert(key(e), json!(session));
    let mut changes = BTreeMap::new();
    changes.insert("ladder".to_string(), Field::Plain(Value::Object(map)));
    super::set_citizen_fields(world, actor, citizen, changes)?;
    // (Watch 185, two seats: "Next open to you: a lanternfly in Lantern Row",
    // and the card never offered it: it had been shown earlier, passed over, and
    // put by for its twenty minutes.) What the world has just named as next is
    // put by no longer.
    if let Some(n) = next_for(world, actor) {
        super::tutorial::un_put_by(world, actor, &key(n));
    }
    let next = next_for(world, actor)
        .map(|n| {
            format!(
                " Next open to you: a {} in {} (`ladder`).",
                n.kind,
                room_named(world, n.at)
            )
        })
        .unwrap_or_else(|| " `ladder` lists every door's.".to_string());
    Ok(Some(format!(
        " That was an errand of {door} (a door for level {:.0}): {pays:.0} XP more, whole and not sized to your level, once a day.{next}",
        level_of(e)
    )))
}

/// Why an errand cannot be done just now, where it cannot: its room under the
/// tide, none of its kind standing there, or only a twofold or a named one.
/// (Watch 146, three seats: the card and `ladder` said OPEN of a footpad that was
/// a twofold, "unsolvable alone", of a room the tide had, and of a named usher.)
pub fn not_now(world: &World, e: &Errand) -> Option<String> {
    let room = super::rooms::room_by_key(world, e.at)?;
    if super::tide::flooded(world, room) {
        return Some("its room is under the tide just now".to_string());
    }
    let of_kind: Vec<EntityId> = super::combat::creatures_in(world, room)
        .into_iter()
        .filter(|c| c.1 == e.kind)
        .map(|c| c.0)
        .collect();
    if of_kind.is_empty() {
        return Some(format!(
            "no {} stands there just now, and one comes back",
            e.kind
        ));
    }
    if of_kind
        .iter()
        .any(|c| !super::company::is_twofold(world, *c) && super::mind::name(world, *c).is_none())
    {
        return None;
    }
    if of_kind
        .iter()
        .any(|c| super::company::is_twofold(world, *c))
    {
        return Some(format!(
            "the only {} there just now is a twofold, which takes two names",
            e.kind
        ));
    }
    Some(format!(
        "the only {} there just now is a named one, larger than its kind",
        e.kind
    ))
}

/// Whether a room's door asks this name for a word it has not said there.
pub fn ward_bars(world: &World, actor: &str, room: EntityId) -> bool {
    super::building::ward_of(world, room).is_some_and(|w| {
        w["by"].as_str() != Some(actor)
            && !w["passed"]
                .as_array()
                .is_some_and(|a| a.iter().any(|v| v.as_str() == Some(actor)))
    })
}

/// And for this name: its room hunted by more than the name can stand.
/// (Watch 147, three seats: the Hollow Way's errand OPEN and on the card a dozen
/// times, and its door "not a room for you as you stand".)
pub fn not_now_for(world: &World, f: &super::Found, e: &Errand) -> Option<String> {
    let citizen = f.citizen;
    // (Watch 153, two seats: the gardener's errand OPEN and on the card, and "the
    // wicket asks for the word cut into the Wishing Well's rim".)
    if super::rooms::room_by_key(world, e.at).is_some_and(|r| {
        ward_bars(
            world,
            plain_str(world, citizen, CITIZEN, "name").unwrap_or(""),
            r,
        )
    }) {
        return Some("its door asks for a word you have not said there yet (the Long Afternoon's is cut in the Wishing Well's rim: `read rim` there)".to_string());
    }
    if let Some(why) = not_now(world, e) {
        return Some(why);
    }
    // (Watch 149, three tellers: the Mezzanine's proofreader OPEN, a walk of six
    // doors, and "you remember no fight just now, so you have nothing to tell it".)
    if super::reading::is_told(e.kind) && super::reading::fights(world, f).is_empty() {
        return Some(format!("a {} is fought by telling of a fight you remember, and you remember none: fell something first", e.kind));
    }
    soft_bar(world, f, e)
}

/// What bars an errand whatever the name's health: a ward, a tide, none of the
/// kind there, a telling with no fight remembered.
fn hard_bar(world: &World, f: &super::Found, e: &Errand) -> Option<String> {
    let all = not_now_for(world, f, e)?;
    (soft_bar(world, f, e).as_deref() != Some(all.as_str())).then_some(all)
}

/// What bars it as the name STANDS: the sizing, which moves with every blow
/// taken and mended. (Watch 156: a held errand let go in its own room, "travel
/// west" with the erratum there and "travel east" back, three times: a hold let
/// go by the sizing comes and goes with the name's health.)
fn soft_bar(world: &World, f: &super::Found, e: &Errand) -> Option<String> {
    let (citizen, window) = (f.citizen, f.window);
    let room = super::rooms::room_by_key(world, e.at)?;
    // (Watch 150: the longsight's errand OPEN at level 86 and the gardener's at
    // 258, and each room "not yours as you stand": one creature that does not
    // hunt is sized by no door.) The one to fell, sized as the name stands.
    if !super::reading::is_told(e.kind) {
        // (Watches 188 and 189, two phones: ten steps on the card to the Ossuary,
        // and there "A revenant here is THE TWOFOLD, which falls only to two
        // names striking it": "walked 10 steps to an unbeatable".) Where every
        // one of the kind in its room is a twofold, the errand is not one name's.
        let kin: Vec<_> = super::combat::creatures_in(world, room)
            .into_iter()
            .filter(|c| c.1 == e.kind && super::mind::name(world, c.0).is_none())
            .collect();
        if !kin.is_empty() && kin.iter().all(|c| super::company::is_twofold(world, c.0)) {
            return Some(format!(
                "the {} there is a twofold, which falls only to two names striking it",
                e.kind
            ));
        }
        let one = super::combat::creatures_in(world, room)
            .into_iter()
            .filter(|c| {
                c.1 == e.kind
                    && !super::company::is_twofold(world, c.0)
                    && super::mind::name(world, c.0).is_none()
            })
            .map(|c| super::combat::size_up(world, citizen, window, c.0))
            .min_by(|a, b| {
                (a.0 - a.1)
                    .partial_cmp(&(b.0 - b.1))
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
        if let Some((rounds, stand)) = one {
            if rounds > stand + 1.0 {
                return Some(format!("the {} is not yours as you stand (about {rounds:.0} of your blows fell it, and {stand:.0} of its fell you)", e.kind));
            }
        }
    }
    super::combat::sized_up_hunt(world, citizen, window, room)
        .filter(|(_, _, not_yours)| *not_yours)
        .map(|(n, _, _)| {
            format!(
                "its room is not yours as you stand ({n} hunt{} there, and its door says so)",
                if n == 1 { "s" } else { " together" }
            )
        })
}

/// "a proofreader (fought by telling: `story proofreader \"…\"`)", where it is.
fn kind_said(kind: &str) -> String {
    if super::reading::is_told(kind) {
        format!("{kind} (fought by telling, not the blade: `story {kind} \"\u{2026}\"`)")
    } else {
        kind.to_string()
    }
}

/// The highest door's errand that is open to this name not done this visit, and
/// that can be done just now.
pub fn next_for(world: &World, actor: &str) -> Option<&'static Errand> {
    let f = find_citizen(world, actor)?;
    let level = super::memory::level(world, f.window).round();
    all()
        .into_iter()
        .filter(|e| level_of(e) <= level && !done(world, f.citizen, &key(e)))
        .filter(|e| not_now_for(world, &f, e).is_none())
        .max_by(|a, b| {
            level_of(a)
                .partial_cmp(&level_of(b))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
}

/// The way to an errand's room by doors that are this name's: none that asks
/// more than its level, and no room on the way hunted by more than it can stand.
/// (Watch 148, a phone: `where` went "west, west", into the Hollow Way, a door
/// that refused it, and "a 4-step safe route via Lookout, Bog and Stile existed".)
pub fn way_to(world: &World, actor: &str, to: EntityId) -> Option<Vec<String>> {
    // (Watch 154: an errand's walk through the Undertow, a blow taken there, the
    // card's way out, and round again, three times.) First by rooms nothing hunts
    // in at all; then, if there is no such way, by rooms that are the name's.
    // (Watch 163: a way worked again in each room turned back on itself. The way
    // the card keeps for what it holds is the way, while the name is on it.)
    super::tutorial::kept_way(world, actor, Some(to))
        .or_else(|| way_by(world, actor, to, true))
        .or_else(|| way_by(world, actor, to, false))
}

fn way_by(world: &World, actor: &str, to: EntityId, quiet: bool) -> Option<Vec<String>> {
    let f = find_citizen(world, actor)?;
    let here = super::rooms::room_of(world, f.citizen)?;
    let level = super::memory::level(world, f.window).round();
    let mut seen: BTreeMap<EntityId, Vec<String>> = BTreeMap::new();
    seen.insert(here, Vec::new());
    let mut edge = vec![here];
    for _ in 0..24 {
        if let Some(w) = seen.get(&to) {
            return Some(w.clone());
        }
        let mut next = Vec::new();
        for r in edge {
            let way = seen[&r].clone();
            for (exit, room) in super::rooms::exits_of(world, r) {
                if seen.contains_key(&room)
                    || ward_bars(world, actor, room)
                    || (quiet && room != to && super::combat::hunter_in(world, room).is_some())
                    // (Watch 157: an errand's way east over the bog, "a fifth of
                    // your hit points", and one into a flooded room at 3 HP: both
                    // told on arrival.) Not by the bog, nor by water, where there
                    // is another way.
                    || (quiet
                        && room != to
                        && (plain_str(world, room, super::ROOM, "key") == Some(super::trail::BOG)
                            || super::tide::flooded(world, room)))
                    || super::rooms::gate_of(world, room).is_some_and(|g| g > level)
                    || (room != to
                        && super::combat::sized_up_hunt(world, f.citizen, f.window, room)
                            .is_some_and(|(_, _, not_yours)| not_yours))
                {
                    continue;
                }
                let mut w2 = way.clone();
                w2.push(exit);
                seen.insert(room, w2);
                next.push(room);
            }
        }
        if next.is_empty() {
            break;
        }
        edge = next;
    }
    seen.get(&to).cloned()
}

/// What a helper is told of an errand a shared kill did not pay: the errand is
/// to fell the kind, and the one who fells it is paid. (Watches 181 and 184: "an
/// errand's 6 XP went unpaid without a word when another tester finished my
/// drowned".)
pub fn unpaid_said(world: &World, actor: &str, kind: &str, room: EntityId) -> String {
    let Some(f) = find_citizen(world, actor) else {
        return String::new();
    };
    let level = super::memory::level(world, f.window).round();
    all()
        .into_iter()
        .find(|e| {
            e.kind == kind
                && super::rooms::room_by_key(world, e.at) == Some(room)
                && level_of(e) <= level
                && !done(world, f.citizen, &key(e))
        })
        .map(|e| {
            format!(
                " (The errand of {} is to fell a {kind} by your own hand, so this one does not pay it: another {kind} comes back, and the errand stays open.)",
                room_named(world, e.door)
            )
        })
        .unwrap_or_default()
}

/// The most level a name has to have to spare over an errand's door before the
/// card walks it there (see `pick`).
const CARD_SPARE: f64 = 3.0;

/// The card's line for it.
/// D187 a (David, 12-21: "d187:a"): the card holds one errand until it is done
/// or dismissed. (Watch 155, every seat: with two errands open the card named
/// one and then the other, "travel orchard" and "travel lane" for ever, and a
/// walk was dropped halfway for a listener or a slip.) The errand the card
/// would name: the held one while it is still open and has a way, and else the
/// highest open one that is not set down (`off`).
pub fn pick(
    world: &World,
    actor: &str,
    held: Option<&str>,
    off: &dyn Fn(&str) -> bool,
) -> Option<&'static Errand> {
    let f = find_citizen(world, actor)?;
    let level = super::memory::level(world, f.window).round();
    // (Watch 183, a phone: five steps toward the Ossuary's errand at level 250,
    // and "your level has fallen under its door": 249.4 on the way.) A level
    // fades as it is walked: the card takes up an errand the name has a little
    // level to spare for, or stands in the room of.
    let here = super::rooms::room_of(world, f.citizen);
    let spare = |e: &&'static Errand| {
        // (Watch 184, a hunter at level 25: "Next open to you: a lanternfly" in
        // the kill's reply, and no errand on the card: three levels to spare is
        // a tenth of that door.) A hundredth of the door and a fifth, 3 at most.
        // (Watch 185: an errand one step off, its door just reached, and the
        // card walked three steps for sheets.) A level does not fade shut in
        // three steps: the spare is asked of a longer walk.
        level_of(e) + (level_of(e) * 0.012).clamp(0.3, CARD_SPARE) <= level
            || super::rooms::room_by_key(world, e.at) == here
            || super::rooms::room_by_key(world, e.at)
                .and_then(|to| way_to(world, actor, to))
                .is_some_and(|w| w.len() <= 3)
    };
    let mut open: Vec<&'static Errand> = all()
        .into_iter()
        .filter(|e| level_of(e) <= level && !done(world, f.citizen, &key(e)))
        .filter(spare)
        .filter(|e| not_now_for(world, &f, e).is_none())
        .collect();
    open.sort_by(|a, b| {
        level_of(b)
            .partial_cmp(&level_of(a))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let has_way = |e: &&'static Errand| {
        super::rooms::room_by_key(world, e.at).is_some_and(|to| way_to(world, actor, to).is_some())
    };
    // The held one stands while nothing HARD bars it and a whole name could do
    // it: the sizing as the name stands, and a way that a hunter's wandering
    // closes for a moment, do not let it go.
    if let Some(h) = held {
        if let Some(e) = all()
            .into_iter()
            .find(|e| key(e) == h)
            .filter(|e| level_of(e) <= level && !done(world, f.citizen, &key(e)))
            .filter(|e| hard_bar(world, &f, e).is_none())
            .filter(|e| soft_bar(world, &f, e).is_none() || !whole(world, f.citizen))
        {
            return Some(e);
        }
    }
    // (Watch 184, a hunter: "arrive Overdue Desk, an errand bookworm standing:
    // card `travel north` (the next errand)".) An open errand of the room the
    // name stands in is before a higher one a walk away.
    // (Watch 189, three seats, each one's first change: "an open errand in the
    // room beats any reading or walk"; "sheets over the open errand underfoot".)
    // An errand shown and not taken is put by for twenty minutes, wherever the
    // name goes: not in the room its creature stands in.
    let mut open: Vec<&'static Errand> = open
        .into_iter()
        .filter(|e| {
            !off(&key(e)) || (here.is_some() && super::rooms::room_by_key(world, e.at) == here)
        })
        .collect();
    if let Some(i) = open
        .iter()
        .position(|e| here.is_some() && super::rooms::room_by_key(world, e.at) == here)
    {
        let e = open.remove(i);
        open.insert(0, e);
    }
    open.into_iter().find(has_way)
}

fn whole(world: &World, citizen: EntityId) -> bool {
    super::combat::hp(world, citizen) >= super::combat::max_hp(world, citizen) - 0.5
}

/// ": 2 of 3 so far", of a teller's errand that counts.
fn counted(world: &World, citizen: EntityId, actor: &str, spec: &str) -> String {
    let _ = actor;
    let session = day(world);
    if let Ok(n) = spec.parse::<u64>() {
        return format!(": {} of {n} so far", told_today(world, citizen).min(n));
    }
    let Some((form, n)) = spec.split_once('*') else {
        return String::new();
    };
    let had = done_map(world, citizen)
        .get(&format!("n/{form}"))
        .and_then(|v| v.as_array())
        .filter(|a| a.first().and_then(|s| s.as_f64()) == Some(session))
        .and_then(|a| a.get(1).and_then(|c| c.as_u64()))
        .unwrap_or(0);
    format!(": {had} of {n} so far")
}

/// What a held thing is to the card now: the line that is its next step or the
/// doing of it, with the reason; or why it waits; or why it is let go.
pub enum HeldNow {
    Do(String, String),
    Wait(String),
    Gone(String),
}

/// A held errand, now. The one place that says it: the card's rule asks here.
pub fn held_now(world: &World, actor: &str, held: &str) -> HeldNow {
    let Some(f) = find_citizen(world, actor) else {
        return HeldNow::Gone("no such name".into());
    };
    let Some(e) = all().into_iter().find(|e| key(e) == held) else {
        return HeldNow::Gone("no such errand".into());
    };
    if done(world, f.citizen, held) {
        return HeldNow::Gone("it is paid".into());
    }
    if level_of(e) > super::memory::level(world, f.window).round() {
        return HeldNow::Gone("your level has fallen under its door".into());
    }
    if let Some(why) = hard_bar(world, &f, e) {
        return HeldNow::Gone(why);
    }
    if let Some(why) = soft_bar(world, &f, e) {
        if whole(world, f.citizen) {
            return HeldNow::Gone(why);
        }
    }
    match card(world, actor, Some(held), &|_| false) {
        Some((l, y)) if y.ends_with(HELD_SAYS) => HeldNow::Do(l, y),
        _ => HeldNow::Wait(format!(
            "the errand of {} waits: no way to it is yours just now, or you are not whole enough for its room",
            room_named(world, e.door)
        )),
    }
}

/// Which errand a card's reason is the reason of: the one whose door, kind and
/// room it names. (Watch 187, a phone, twice, three turns each: "travel south…
/// keeps to it until the errand is paid", and one room on "travel north… keeps
/// to it until the errand is paid". A step of a held errand's walk, sent from
/// the card, was read as the taking up of whichever errand the ladder would
/// pick afresh, which in each of two rooms was the other's.)
pub fn key_in(world: &World, why: &str) -> Option<String> {
    all()
        .into_iter()
        .find(|e| {
            why.contains(&format!(
                "an errand of {}. Fell a {} in {}: ",
                room_named(world, e.door),
                kind_said(e.kind),
                room_named(world, e.at)
            ))
        })
        .map(key)
}

/// The words a held errand's card ends with, and the table's row knows it by.
pub const HELD_SAYS: &str =
    "You have set out on this, so the card keeps to it until the errand is paid; `next another` drops it.";

pub fn card(
    world: &World,
    actor: &str,
    held: Option<&str>,
    off: &dyn Fn(&str) -> bool,
) -> Option<(String, String)> {
    // (Watch 153: "`where The Tally Room` came back four times on do it. It never
    // walked", and nine times for the Long Afternoon.) The card's errand is one
    // that has a way by doors that are the name's; one with no way is `ladder`'s
    // to list and not the card's.
    let e = pick(world, actor, held, off)?;
    card_for(world, actor, e, held)
}

/// D210 a (David, 01-01: "d210:a"): every errand open to `actor` now that a card
/// could name, each with its way from where the name stands (empty where it
/// stands in the errand's room): of its level, not done today, not barred, and
/// with a way by doors that are the name's. The ranking in `tutorial` weighs
/// them; `pick` is the one the hold keeps.
pub fn open_with_ways(world: &World, actor: &str) -> Vec<(&'static Errand, Vec<String>)> {
    let Some(f) = find_citizen(world, actor) else {
        return Vec::new();
    };
    let level = super::memory::level(world, f.window).round();
    let here = super::rooms::room_of(world, f.citizen);
    all()
        .into_iter()
        .filter(|e| level_of(e) <= level && !done(world, f.citizen, &key(e)))
        .filter(|e| not_now_for(world, &f, e).is_none())
        .filter(|e| hard_bar(world, &f, e).is_none() && soft_bar(world, &f, e).is_none())
        .filter_map(|e| {
            let to = super::rooms::room_by_key(world, e.at)?;
            let way = way_to(world, actor, to)?;
            // (`pick`'s spare: a level fades as it is walked.)
            let spare = level_of(e) + (level_of(e) * 0.012).clamp(0.3, CARD_SPARE) <= level
                || Some(to) == here
                || way.len() <= 3;
            spare.then_some((e, way))
        })
        .collect()
}

/// The card's line and reason for one errand, as `card` words them.
pub fn card_for(
    world: &World,
    actor: &str,
    e: &'static Errand,
    held: Option<&str>,
) -> Option<(String, String)> {
    let holds = if held == Some(key(e).as_str()) {
        format!(" {HELD_SAYS}")
    } else {
        String::new()
    };
    let what = format!(
        "What level {:.0} is for: an errand of {}. Fell a {} in {}: {:.0} XP, whole, once a day (`ladder` lists every door's).",
        level_of(e),
        room_named(world, e.door),
        kind_said(e.kind),
        room_named(world, e.at),
        prize(e)
    );
    // (Watches 147 and 148, ten times: a `where "<room>"` card that stayed after it
    // was sent, and said the way and did not walk it.) The card is the next step
    // of the walk, and at the room the fight.
    let way = super::rooms::room_by_key(world, e.at).and_then(|to| way_to(world, actor, to));
    // A held errand the name is not whole enough for: the card says so, and what
    // to do, and holds it.
    if let Some(f) = find_citizen(world, actor) {
        if let Some(why) = soft_bar(world, &f, e) {
            let here = super::rooms::room_of(world, f.citizen);
            let quiet = here.is_some_and(|r| super::combat::hunter_in(world, r).is_none());
            return quiet.then(|| {
                (
                    "rest".to_string(),
                    format!(
                        "{what} As you stand ({:.0} of {:.0}), {why}. Mend first: nothing hunts here.{holds}",
                        super::combat::hp(world, f.citizen),
                        super::combat::max_hp(world, f.citizen)
                    ),
                )
            });
        }
    }
    Some(match way {
        Some(w) if w.is_empty() => (
            if super::reading::is_told(e.kind) {
                format!("story {} \"", e.kind)
            } else {
                format!("attack {}", e.kind)
            },
            format!("{what} You stand where it is.{holds}"),
        ),
        Some(w) => (
            format!("travel {}", w[0]),
            format!(
                "{what} The way, by doors your level opens: {} ({} step{}).{holds}",
                w.iter()
                    .map(|x| format!("`travel {x}`"))
                    .collect::<Vec<_>>()
                    .join(", "),
                w.len(),
                if w.len() == 1 { "" } else { "s" }
            ),
        ),
        None => return None,
    })
}

/// D177 c (David, 12-20): something to spend a high level on. In the Uncounted
/// Deep a name standing at [`INSCRIBE_AT`] or more may cut its name on the wall:
/// it costs the best memory it holds, whole, once a day, and what it buys does
/// not fade: a mark, and [`MARK_HP`] hit points for good a mark, to [`MARKS_MOST`].
pub const INSCRIBE_AT: f64 = 600.0;
pub const MARK_HP: f64 = 2.0;
pub const MARKS_MOST: u64 = 10;
pub const WALL: &str = "tally-deep";

pub fn marks(world: &World, citizen: EntityId) -> u64 {
    plain_num(world, citizen, CITIZEN, "marks").unwrap_or(0.0) as u64
}

/// What a name's marks add to its body.
pub fn marks_hp(world: &World, body_or_citizen: EntityId) -> f64 {
    marks(world, body_or_citizen).min(MARKS_MOST) as f64 * MARK_HP
}

/// The wall, read: the names cut there, most marks first.
pub fn wall_said(world: &World) -> String {
    let mut names: Vec<(u64, String)> = world
        .store
        .of_kind("citizen")
        .filter_map(|e| {
            let n = marks(world, e.id);
            (n > 0).then(|| (n, e.owner.clone().unwrap_or_default()))
        })
        .filter(|x| !x.1.is_empty())
        .collect();
    names.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    if names.is_empty() {
        "The clear wall has no name on it yet.".to_string()
    } else {
        format!(
            "Cut on the clear wall: {}.",
            names
                .iter()
                .take(12)
                .map(|(n, who)| format!("{who} ({n})"))
                .collect::<Vec<_>>()
                .join(", ")
        )
    }
}

pub fn register(world: &mut World) {
    world.register(
        CommandSpec::new(
            "disremembered.ladder",
            "The ladder: every door of the world that asks a level, its two errands (each a kind to fell in a room a name of that level can reach), and what each pays: a fixed prize, whole and not sized to your level, once a day. Says which you have done today, which are open to you, and which are ahead. A read: it costs nothing and changes nothing.",
        )
        .param("which", foxing_registry::ParamType::String, false, "`tell`, for the teller's errands alone")
        .allowed(&[ActorKind::Citizen]),
        Box::new(move |w: &mut World, ctx, _args: &Args| {
            let f = find_citizen(w, &ctx.actor)
                .ok_or_else(|| CommandError::precondition("You have no body here yet."))?;
            let level = super::memory::level(w, f.window).round();
            let mut rows: Vec<Value> = Vec::new();
            let mut lines: Vec<String> = Vec::new();
            let (mut did, mut open) = (0, 0);
            for e in all() {
                let l = level_of(e);
                let waits = not_now_for(w, &f, e);
                let state = if done(w, f.citizen, &key(e)) {
                    did += 1;
                    "done today".to_string()
                } else if l <= level {
                    open += 1;
                    match &waits {
                        Some(why) => format!("open to you, but {why}"),
                        None => "OPEN to you".to_string(),
                    }
                } else {
                    "ahead".to_string()
                };
                lines.push(format!(
                    "{:>4.0}  {}: fell a {} in {}, {:.0} XP ({state})",
                    l,
                    room_named(w, e.door),
                    kind_said(e.kind),
                    room_named(w, e.at),
                    prize(e)
                ));
                rows.push(json!({"level": l, "door": room_named(w, e.door), "kind": e.kind, "at": room_named(w, e.at), "prize": prize(e), "state": state}));
            }
            // (Watch 195, a first-timer: "9 open to you", "three listed, even
            // after more": six of the nine were a teller's.) How many of each.
            let fell_open = open;
            let mut tells: Vec<String> = Vec::new();
            for t in TELLS {
                let l = tell_level(t.0);
                let state = if done(w, f.citizen, &format!("{}/t", t.0)) {
                    "done today"
                } else if l <= level {
                    "OPEN to you"
                } else {
                    "ahead"
                };
                match state {
                    "done today" => did += 1,
                    "OPEN to you" => open += 1,
                    _ => {}
                }
                // (Watch 162: "'this visit' shows no count".)
                let so_far = if state == "OPEN to you" {
                    counted(w, f.citizen, &ctx.actor, t.1)
                } else {
                    String::new()
                };
                tells.push(format!("{:>4.0}  {}: {}, {:.0} XP ({state}{so_far})", l, room_named(w, t.0), t.2, tell_prize(t.0)));
            }
            // (Watch 149, the gate: a read of 38 lines is cut, and the teller's
            // errands were under the cut.) `ladder tell` is the teller's alone.
            if _args.str("which").is_some_and(|x| x.trim().to_lowercase().starts_with("tell")) {
                return Ok(Outcome::new(
                    format!(
                        "The teller's errands, at level {level:.0}, to any listener (the door is the level that opens each; `audience` says who would hear you now):\n{}\nEach is paid whole, once a day. Your rung as a teller: {} thing{} told that paid, and it pays {} times. `ladder` is every door's.",
                        tells.join("\n"),
                        super::memory::tales(w, &ctx.actor),
                        if super::memory::tales(w, &ctx.actor) == 1 { "" } else { "s" },
                        super::memory::tale_rung(w, &ctx.actor),
                    ),
                    json!({"read": true}),
                ));
            }
            Ok(Outcome::new(
                format!(
                    "The ladder, at level {level:.0}: {did} done today, {open} open to you ({fell_open} to fell, {} a teller's), {} ahead. Each door has two errands, a teller has fourteen more (`ladder tell` is those alone), and each pays once a day, whole and not sized to your level; `where <kind>` gives the way.\n{}\n(A memory earned comes smaller the higher you stand, `help level`: the errands are what a level is for. A level fades overnight, and the ladder opens again at midnight UTC, with the slips: in {}.)\nThe teller's errands, to any listener (the door is the level that opens each; `audience` says who would hear you now):\n{}\nThe teller's ladder, which does not fade: you have told {} thing{} that paid, and your rank as a teller multiplies by {} what your level sizes a thing told to (a story, a ballad, a flyting, a plea; a telling that fells a thing of the Reading Rooms is a fight, and counts in the hunter's book and not here). Rungs: {}.",
                    open - fell_open,
                    all().len() + TELLS.len() - did - open,
                    lines.join("\n"),
                    opens_in(w),
                    tells.join("\n"),
                    super::memory::tales(w, &ctx.actor),
                    if super::memory::tales(w, &ctx.actor) == 1 { "" } else { "s" },
                    super::memory::tale_rung(w, &ctx.actor),
                    super::memory::TALE_RUNGS
                        .iter()
                        .map(|r| format!("at {} told, {} ({} times)", r.0, r.2, r.1))
                        .collect::<Vec<_>>()
                        .join("; ")
                ),
                json!({"read": true, "level": level, "errands": rows}),
            ))
        }),
    );
    world.register(
        CommandSpec::new(
            "disremembered.inscribe",
            "In the Uncounted Deep (under the Oubliette, a door for level 700), cut your name on the clear wall: it takes the best memory you hold, whole, and you must stand at level 600 or more before it is taken. What it buys does not fade: a mark by your name on the wall, and 2 hit points for good a mark, to ten marks. Once a visit. Anywhere else, or bare of the level, it reads the wall and changes nothing. `inscribe anyway` cuts without asking again.",
        )
        .param("word", foxing_registry::ParamType::String, false, "`anyway`, to cut without being asked again")
        .allowed(&[ActorKind::Citizen]),
        Box::new(move |w: &mut World, ctx, args: &Args| {
            let f = find_citizen(w, &ctx.actor)
                .ok_or_else(|| CommandError::precondition("You have no body here yet."))?;
            let here = super::rooms::room_of(w, f.citizen)
                .and_then(|r| plain_str(w, r, ROOM, "key"))
                .unwrap_or("")
                .to_string();
            let level = super::memory::level(w, f.window).round();
            let mine = marks(w, f.citizen);
            let wall = wall_said(w);
            let sure = args.str("word").unwrap_or("").trim().trim_matches('"').eq_ignore_ascii_case("anyway");
            let session = plain_num(w, f.citizen, CITIZEN, "session_at").unwrap_or(0.0);
            let cut_this_visit = plain_num(w, f.citizen, CITIZEN, "marked_at") == Some(session);
            let read = |why: String| Ok(Outcome::new(format!("{wall} {why}"), json!({"read": true, "marks": mine, "level": level})));
            if here != WALL {
                return read(format!("The wall is in the Uncounted Deep, under the Oubliette (a door for level 700). You have {mine} mark{} there; a mark is {MARK_HP:.0} hit points for good, and costs the best memory you hold, at level {INSCRIBE_AT:.0} or more.", if mine == 1 { "" } else { "s" }));
            }
            if level < INSCRIBE_AT {
                return read(format!("The wall takes a name that stands at level {INSCRIBE_AT:.0} or more, and you stand at {level:.0}. Nothing was cut."));
            }
            if mine >= MARKS_MOST {
                return read(format!("Your name has its {MARKS_MOST} marks: the wall takes no more of you."));
            }
            if cut_this_visit {
                return read("You have cut your mark this visit: the wall takes one a visit.".to_string());
            }
            let now = w.now();
            let best = w
                .store
                .children(f.window)
                .filter(|e| e.kind == "chunk")
                .filter_map(|e| {
                    w.store
                        .read_field(e.id, super::CHUNK, "value", now)
                        .ok()
                        .and_then(|v| v.as_f64())
                        .map(|v| (v, e.id))
                })
                .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
            let Some((worth, chunk)) = best else {
                return read("You hold no memory to give the wall.".to_string());
            };
            if !sure {
                return Err(CommandError::precondition(format!(
                    "{wall} To cut your name costs the best memory you hold, chunk-{} worth {worth:.0} now: it is gone whole, and your level falls from {level:.0} to about {:.0}. It buys a mark that does not fade, and {MARK_HP:.0} hit points for good (you have {mine} of {MARKS_MOST} marks). Nothing was cut: `inscribe anyway` cuts it.",
                    chunk.0,
                    level - worth
                )));
            }
            w.record(
                foxing_log::Actor::Citizen(ctx.actor.clone()),
                foxing_store::StoreEvent::EntityRemoved { id: chunk },
            )
            .map_err(super::internal)?;
            let mut changes = BTreeMap::new();
            changes.insert("marks".to_string(), Field::Plain(json!(mine + 1)));
            changes.insert("marked_at".to_string(), Field::Plain(json!(session)));
            super::set_citizen_fields(w, &ctx.actor, f.citizen, changes)?;
            Ok(Outcome::new(
                format!(
                    "You cut your name on the clear wall, and the memory goes into the cut: chunk-{} worth {worth:.0} is gone whole, and your level is about {:.0}. That is mark {} of {MARKS_MOST} by your name, and it does not fade: you are {MARK_HP:.0} hit points larger for good (it shows when you are next out of a fight). {}",
                    chunk.0,
                    level - worth,
                    mine + 1,
                    wall_said(w)
                ),
                json!({"marks": mine + 1, "spent": worth}),
            ))
        }),
    );
}
