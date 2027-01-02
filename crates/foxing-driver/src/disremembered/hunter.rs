//! L1d: a hunter's book.
//!
//! David, 12-17: "l1d:yes, and let's have a notion that your fight collection in the
//! book can give you bonuses after collecting multiple creatures of a certain type".
//!
//! Every kind a name fells goes in its book (`bestiary`), with how many of it the
//! name has felled. The count is the collection, and it is worth something against
//! that kind and no other: at [`KNOWN_AT`] a name's strikes at it land surer; at
//! [`PRACTICED_AT`] each blow that lands on it lands one harder; at [`MASTERED_AT`]
//! an opening on it (L1c) lands double and not half again. A creature never scales
//! with the player (X5): what grows is what the hunter knows of the kind.
//!
//! A hunter's standing is the number of kinds in the book. (It was first counted
//! from kinds felled while they held the name's level or more; Watch 136, three
//! seats: "the more I level, the less seems to count… never said why", one kind
//! counted of six. Every kind counts, and the rungs are further apart for it.) The
//! rungs are seen by others, as a teller's and a keeper's are, and each rung adds
//! to the kills an hour the Conclave's statute pays in full.
//!
//! The book is on the name's body (`book`: kind to `{n, worthy}`), the owner's to
//! read. `kinds_felled` (D171 b, a day older) is the list the first-of-a-kind pay
//! goes by; a kind in that list and not yet in the book is read as felled once.

use super::{find_citizen, plain_str, BODY, CREATURE};
use crate::world::World;
use foxing_log::Actor;
use foxing_registry::{ActorKind, Args, CommandSpec, Outcome};
use foxing_store::{EntityId, Field, StoreError, StoreEvent};
use serde_json::{json, Map, Value};

/// Felled this many of a kind, a name's strikes at it land surer.
pub const KNOWN_AT: u64 = 3;
/// And this many, each blow that lands on it lands one harder.
pub const PRACTICED_AT: u64 = 8;
/// And this many, an opening on it lands double.
pub const MASTERED_AT: u64 = 20;
/// What knowing a kind adds to a strike's chance.
pub const KNOWN_HIT: f64 = 0.1;
/// What practice adds to a blow that lands.
pub const PRACTICED_BLOW: f64 = 1.0;
/// What an opening lands on a kind mastered, of the blow itself.
pub const MASTERED_OPEN: f64 = 2.0;
/// What each rung adds to the kills an hour paid in full.
pub const RUNG_KILLS: usize = 5;

/// The rungs: kinds felled as a fight, and the title.
pub const TITLES: &[(usize, &str)] = &[
    (6, "Beater"),
    (14, "Tracker"),
    (24, "Stalker"),
    (36, "Huntsman"),
];

fn book(world: &World, citizen: EntityId) -> Map<String, Value> {
    let body = world
        .store
        .entity(citizen)
        .and_then(|e| e.components.get(BODY));
    let mut b = body
        .and_then(|c| c.fields.get("book"))
        .and_then(|f| match f {
            Field::Plain(v) => v.as_object().cloned(),
            _ => None,
        })
        .unwrap_or_default();
    // D171 b's list began a day before the book: what is only there was felled once.
    if let Some(Field::Plain(v)) = body.and_then(|c| c.fields.get("kinds_felled")) {
        for k in v
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|k| k.as_str())
        {
            b.entry(k.to_string())
                .or_insert_with(|| json!({"n": 1, "worthy": false}));
        }
    }
    b
}

/// How many of `kind` this name has felled.
pub fn felled(world: &World, citizen: EntityId, kind: &str) -> u64 {
    book(world, citizen)
        .get(kind)
        .and_then(|e| e["n"].as_u64())
        .unwrap_or(0)
}

/// What the collection is called at a count, if anything yet.
pub fn mastery(n: u64) -> Option<&'static str> {
    match n {
        n if n >= MASTERED_AT => Some("mastered"),
        n if n >= PRACTICED_AT => Some("practiced"),
        n if n >= KNOWN_AT => Some("known"),
        _ => None,
    }
}

/// What a name's book adds to a strike's chance at this creature.
pub fn hit(world: &World, citizen: EntityId, creature: EntityId) -> f64 {
    let kind = plain_str(world, creature, CREATURE, "name").unwrap_or("");
    if felled(world, citizen, kind) >= KNOWN_AT {
        KNOWN_HIT
    } else {
        0.0
    }
}

/// What it adds to a blow that lands on this creature.
pub fn blow(world: &World, citizen: EntityId, creature: EntityId) -> f64 {
    let kind = plain_str(world, creature, CREATURE, "name").unwrap_or("");
    if felled(world, citizen, kind) >= PRACTICED_AT {
        PRACTICED_BLOW
    } else {
        0.0
    }
}

/// What an opening lands on this creature, of the blow itself.
pub fn open_times(world: &World, citizen: EntityId, creature: EntityId) -> f64 {
    let kind = plain_str(world, creature, CREATURE, "name").unwrap_or("");
    if felled(world, citizen, kind) >= MASTERED_AT {
        MASTERED_OPEN
    } else {
        super::combat::OPEN_TIMES
    }
}

/// The kinds in a name's book, which is its standing as a hunter.
pub fn worthy(world: &World, name: &str) -> usize {
    find_citizen(world, name)
        .map(|f| book(world, f.citizen).len())
        .unwrap_or(0)
}

pub fn rung(world: &World, name: &str) -> usize {
    let w = worthy(world, name);
    TITLES.iter().filter(|(need, _)| w >= *need).count()
}

pub fn title(world: &World, name: &str) -> Option<&'static str> {
    match rung(world, name) {
        0 => None,
        r => Some(TITLES[r - 1].1),
    }
}

/// A kill of `kind`, which held `held`, by a name standing at `level`: written in
/// the book. What to say of it, where the count or the standing has moved.
pub fn record(
    world: &mut World,
    name: &str,
    citizen: EntityId,
    kind: &str,
    held: f64,
    level: f64,
) -> Result<String, StoreError> {
    let rung_before = rung(world, name);
    let mut b = book(world, citizen);
    let was = b
        .get(kind)
        .cloned()
        .unwrap_or_else(|| json!({"n": 0, "worthy": false}));
    // (A kind in D171 b's list and not yet counted here was read as one: this kill
    // is then its second.)
    let n = was["n"].as_u64().unwrap_or(0) + 1;
    let fight = held + 0.5 >= level;
    let worthy_now = was["worthy"] == true || fight;
    b.insert(kind.to_string(), json!({"n": n, "worthy": worthy_now}));
    world.record(
        Actor::Driver,
        StoreEvent::FieldSet {
            id: citizen,
            component: BODY.into(),
            field: "book".into(),
            value: Value::Object(b),
        },
    )?;
    let mut said = String::new();
    let line = match n {
        KNOWN_AT => Some(format!(
            " {KNOWN_AT} of them in your book now: the {kind} is KNOWN to you, and your strikes at one land surer (a tenth more often). At {PRACTICED_AT} each blow lands one harder (`bestiary`)."
        )),
        PRACTICED_AT => Some(format!(
            " {PRACTICED_AT} of them in your book: you are PRACTICED at the {kind}, and each blow of yours that lands on one lands one harder. At {MASTERED_AT} an opening on one lands double."
        )),
        MASTERED_AT => Some(format!(
            " {MASTERED_AT} of them in your book: the {kind} is MASTERED. An opening on one (its heavy blow or its sweep spent on air) lands double now, and not half again."
        )),
        _ => None,
    };
    if let Some(l) = line {
        said.push_str(&l);
    }
    let rung_now = rung(world, name);
    if rung_now > rung_before {
        let (need, t) = TITLES[rung_now - 1];
        said.push_str(&format!(
            " That is {need} kinds in your book: you are a {t} now, the {} rung of {} on the hunter's ladder, and others see it by your name. The Conclave's statute pays you {} more kills an hour in full.",
            super::namery::ordinal(rung_now),
            TITLES.len(),
            RUNG_KILLS * rung_now
        ));
    }
    Ok(said)
}

/// L1h: one line of the hunting board.
/// D212 a: past the hour's count of kills paid in full, how long until a kill
/// pays whole again (the oldest of the count falls out of the hour).
pub fn full_again_in(world: &World, actor: &str) -> Option<i64> {
    let now_ms = world.now().0;
    let kill_cap =
        super::conclave::statute(world, "kill_cap") as usize + RUNG_KILLS * rung(world, actor);
    let mut at: Vec<i64> = super::lately::events(world, super::combat::FELLED)
        .iter()
        .filter(|e| e.payload["by"] == actor && now_ms - e.at.0 < 3_600_000)
        .map(|e| e.at.0)
        .collect();
    if kill_cap == 0 || at.len() < kill_cap {
        return None;
    }
    at.sort_unstable();
    // The count is under the cap again when all but `kill_cap - 1` have aged out.
    let turns = at[at.len() - kill_cap] + 3_600_000 - now_ms;
    Some(turns.max(1))
}

pub struct Lead {
    pub room: EntityId,
    pub room_name: String,
    pub kind: String,
    pub pay: f64,
    pub first: bool,
    /// The first of its kind, and what it holds is enough for the doubling whole.
    pub doubled: bool,
    pub asleep: bool,
    /// Past the hour's count of kills paid in full: its pay here is the half.
    pub past: bool,
    /// The card's rule (`combat::creature_is_mine`, and the room it stands in
    /// `combat::room_is_mine`): a fight the card sends a name to.
    pub sure: bool,
    /// The creature alone is the name's, whatever else its room holds.
    pub own: bool,
    /// D213: not the name's by a blow to spare, and even: its blows to fell it
    /// no more than the creature's to fell the name, and nothing else hunts its room.
    /// The card sends a name to one only while the name is whole.
    pub even: bool,
    pub mine: f64,
    pub its: f64,
    pub way: Vec<String>,
    /// How many hunt in its room together, where as a room it is not this name's.
    pub pack: usize,
}

/// How far the hunting board looks, in doors.
pub const BOARD_STEPS: usize = 5;
/// Kinds fought by telling, which a board of blows does not size.
pub const TOLD_AT: &[&str] = &["proofreader", "lampmoth", "erratum", "shusher", "redactor"];

/// L1h (David, 12-17: "L1e to L1k: all of them"): the fights within
/// [`BOARD_STEPS`] doors of where a name stands, by what each would pay it now,
/// the best first. One line a kind a room; a room behind a door past the name's
/// level is left out, and so is what is not fought or pays nothing.
pub fn board(world: &World, actor: &str) -> Vec<Lead> {
    let Some(f) = find_citizen(world, actor) else {
        return Vec::new();
    };
    let Some(here) = super::rooms::room_of(world, f.citizen) else {
        return Vec::new();
    };
    let level = super::memory::level(world, f.window);
    let cap = level + super::combat::KILL_PAY_OVER_LEVEL;
    let mut seen: std::collections::BTreeMap<EntityId, Vec<String>> =
        std::collections::BTreeMap::new();
    seen.insert(here, Vec::new());
    let mut edge = vec![here];
    for _ in 0..BOARD_STEPS {
        let mut next = Vec::new();
        for r in edge {
            let way = seen[&r].clone();
            for (exit, to) in super::rooms::exits_of(world, r) {
                if seen.contains_key(&to)
                    || super::rooms::gate_of(world, to).is_some_and(|g| g > level)
                {
                    continue;
                }
                let mut w2 = way.clone();
                w2.push(exit);
                seen.insert(to, w2);
                next.push(to);
            }
        }
        edge = next;
    }
    // The statute's count of kills an hour paid in full, and this name's so far.
    let now_ms = world.now().0;
    let kill_cap =
        super::conclave::statute(world, "kill_cap") as usize + RUNG_KILLS * rung(world, actor);
    let past_count = super::lately::events(world, super::combat::FELLED)
        .iter()
        .filter(|e| e.payload["by"] == actor && now_ms - e.at.0 < 3_600_000)
        .count()
        >= kill_cap;
    let mut out: Vec<Lead> = Vec::new();
    for (room, way) in seen {
        let room_name = plain_str(world, room, super::ROOM, "name")
            .unwrap_or("a room")
            .to_string();
        // (Watch 195, a hunter: the room and the card, "a hollow falls in about
        // 5 of your blows", and the board seconds later, "about 3": two hollows,
        // a stout one and a plain, and the room sizes the harder where the
        // board sized whichever came first.) Of a kind in a room, the board's
        // is the hardest, as the room's own line is.
        let mut there = super::combat::creatures_in(world, room);
        // (Sized once each, and only where a kind stands here more than once.)
        let twice = there
            .iter()
            .enumerate()
            .any(|(i, c)| there[..i].iter().any(|d| d.1 == c.1));
        if twice {
            let mut keyed: Vec<(f64, _)> = there
                .into_iter()
                .map(|c| {
                    let (r, s) = super::combat::size_up(world, f.citizen, f.window, c.0);
                    (r - s, c)
                })
                .collect();
            keyed.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
            there = keyed.into_iter().map(|k| k.1).collect();
        }
        for (id, kind, hp, _) in there {
            if hp <= 0.0
                || super::antics::is_walker(&kind)
                || super::tending::is_resident_kind(&kind)
                || kind == super::pairs::ECHO
                || kind == super::shop::KEEPER
                || TOLD_AT.contains(&kind.as_str())
                || super::mind::name(world, id).is_some()
                // (Watch 144: a twofold footpad ranked second at 72, "and my next
                // hit did 0"; a drowned counted where it stood under water.)
                || super::company::is_twofold(world, id)
                || super::tide::flooded(world, room)
                || super::kindle::born_at(world, id).is_some()
                || out.iter().any(|l| l.room == room && l.kind == kind)
            {
                continue;
            }
            let held = super::plain_num(world, id, CREATURE, "xp").unwrap_or(0.0);
            if held <= 0.0 {
                continue;
            }
            // (Watch 175, two seats: "a gardener in the Long Afternoon, 2 steps
            // (`travel east`, `travel wicket`)", and the wicket asks a word.)
            if way.iter().any(|s| s == "wicket") {
                continue;
            }
            // The kill's own sum, in the kill's own order: what it holds, halved
            // past the hour's count (the first of a kind is not), halved again
            // where it is caught asleep, sized to the name's level, 3 at the least
            // for a fight of its own size, and twice over for the first of a kind.
            // (Watch 144, four seats: "hollow 34 to you… the kill paid 16.9, caught
            // asleep". Watch 193: "about 1 to you", paid 0.1, past the hour's count.)
            let first = felled(world, f.citizen, &kind) == 0;
            let past = past_count && !first;
            let asleep = super::daynight::asleep(world, &kind);
            let mut xp = held.min(cap);
            if past {
                xp *= 0.5;
            }
            if asleep {
                xp *= super::daynight::ASLEEP_SHARE;
            }
            let sized = super::memory::sized(world, actor, xp, false);
            let whole = super::plain_num(world, id, CREATURE, "max_hp").unwrap_or(0.0);
            let level = super::memory::level(world, f.window);
            let (sized, _) = super::combat::kill_least(sized, xp, whole, level);
            let pay = if first {
                (sized * super::combat::FIRST_KIND_TIMES).min(xp)
            } else {
                sized
            };
            let (mine, its) = super::combat::size_up(world, f.citizen, f.window, id);
            let own = super::combat::creature_is_mine(world, f.citizen, f.window, id);
            let sure = own && super::combat::room_is_mine(world, f.citizen, f.window, room);
            // (Even, and alone in it: two hollows that hunt a room together
            // are each "4 of your blows, 8 of its", and as a pair a fall.)
            let even = !own
                && !super::reading::is_told(&kind)
                && super::combat::creature_is_even(world, f.citizen, f.window, id)
                && super::combat::creatures_in(world, room).iter().all(|c| {
                    c.0 == id
                        || !super::combat::is_aggressive(world, c.0)
                        || super::mind::shaken(world, c.0)
                });
            out.push(Lead {
                room,
                room_name: room_name.clone(),
                kind,
                pay,
                // (Watch 174: "about 13 to you (that is double, as the first of its
                // kind)", and the kill paid 10, all the wisp held: said only where
                // the doubling is whole.)
                first,
                doubled: first && sized * super::combat::FIRST_KIND_TIMES <= xp + 0.05,
                asleep,
                past,
                own,
                sure,
                even,
                mine,
                its,
                way: way.clone(),
                // (Watch 148, two seats: the board sized one drowned, "about 4 of
                // your blows", and its door sized two and refused.)
                pack: super::combat::sized_up_hunt(world, f.citizen, f.window, room)
                    .filter(|(n, _, not_yours)| *n >= 2 && *not_yours)
                    .map(|(n, _, _)| n)
                    .unwrap_or(0),
            });
        }
    }
    // What is the name's to win first, then by pay, then the nearer.
    out.sort_by(|a, b| {
        (b.mine <= b.its && b.pack == 0)
            .cmp(&(a.mine <= a.its && a.pack == 0))
            .then(
                b.pay
                    .partial_cmp(&a.pay)
                    .unwrap_or(std::cmp::Ordering::Equal),
            )
            .then(a.way.len().cmp(&b.way.len()))
            .then(a.kind.cmp(&b.kind))
    });
    // One line a kind: the best of it. (The first live run listed a ragpicker
    // three times, in three rooms.)
    let mut seen_kinds: Vec<String> = Vec::new();
    out.retain(|l| {
        if seen_kinds.contains(&l.kind) {
            false
        } else {
            seen_kinds.push(l.kind.clone());
            true
        }
    });
    out
}

/// L1g: while a room refills, where the best fight within reach stands now.
pub fn nearest_said(world: &World, actor: &str) -> Option<String> {
    let leads = board(world, actor);
    let l = leads.iter().find(|l| !l.way.is_empty() && l.sure)?;
    Some(format!(
        " Meanwhile: {} in {}, {} step{}, {:.0} XP to you (`hunt` lists three).",
        super::mind::an(&l.kind),
        l.room_name,
        l.way.len(),
        if l.way.len() == 1 { "" } else { "s" },
        l.pay
    ))
}

/// One lead, said.
pub fn lead_said(l: &Lead) -> String {
    // (Watch 144, three seats: `travel "An Unnamed Digging"`, "3 rooms are called
    // that… about 12 minutes lost"; and a walk by name went through a door for
    // level 120.) The walk is said door by door, the way the board measured it.
    let walk = l
        .way
        .iter()
        .map(|e| format!("`travel {e}`"))
        .collect::<Vec<_>>()
        .join(", ");
    // (Watches 193 to 195: "about 1 to you", paid 0.3; "about 0", paid 1.0:
    // under two points a whole number is half the figure.)
    let pay = if l.pay < 1.95 {
        format!("{:.1}", l.pay)
    } else {
        format!("{:.0}", l.pay)
    };
    format!(
        "{} {}: about {pay} to you{}{}; about {:.0} of your blows fell it and {:.0} of its fell you{}",
        super::mind::an(&l.kind),
        if l.way.is_empty() {
            "here".to_string()
        } else {
            format!("in {}, {} step{} ({walk})", l.room_name, l.way.len(), if l.way.len() == 1 { "" } else { "s" })
        },
        if l.doubled { " (that is double, as the first of its kind)" } else if l.first { " (all it holds, as the first of its kind)" } else { "" },
        match (l.past, l.asleep) {
            (true, true) => ", halved twice: it sleeps now, and you are past the hour's kills paid in full",
            (true, false) => ", half as you are past the hour's kills paid in full",
            (false, true) => ", half as it sleeps now",
            (false, false) => "",
        },
        l.mine,
        l.its,
        if l.pack > 0 {
            format!(" (but {} hunt there together: as a room it is not yours as you stand, and its door will say so)", l.pack)
        } else if l.sure {
            String::new()
        } else if l.even {
            " (close: an even fight as you stand; the card sends you to one only while you are whole, or near it)".to_string()
        } else if l.mine <= l.its {
            // (Watch 194: the board's "yours" was blows against blows; the room
            // and the card ask a blow to spare, and a room that is the name's.)
            if l.own {
                " (yours alone, but what hunts in its room is not, as you stand: the card does not send you there)".to_string()
            } else {
                " (close, but not yours as you stand: the card does not send you there)".to_string()
            }
        } else {
            " (not yours as you stand)".to_string()
        }
    )
}

pub fn register(world: &mut World) {
    world.register(
        CommandSpec::new(
            "disremembered.hunt",
            "The hunting board: the three fights within five doors of you that would pay you most as you stand, each with its pay to you, how it sizes, and the walk. A read: it costs nothing and changes nothing.",
        )
        .allowed(&[ActorKind::Citizen]),
        Box::new(move |w: &mut World, ctx, _args: &Args| {
            let leads = board(w, &ctx.actor);
            if leads.is_empty() {
                return Ok(Outcome::new(
                    format!("The hunting board is bare: nothing that is fought and pays stands within {BOARD_STEPS} doors of you just now, short of a door that asks more than your level. `bestiary` names kinds your book lacks, and `where <kind>` gives the way to one."),
                    json!({"leads": [], "read": true}),
                ));
            }
            // (Watch 195, a hunter: "the board does not mention the hollow
            // here at all": with the card's fights put first, three small sure
            // things hid every even fight.) The three that pay most of what a
            // name could win by blows, each with its word; and where none of
            // the three is one the card would send a name to, the best that is
            // takes the third place.
            let mut top: Vec<&Lead> = leads.iter().take(3).collect();
            if !top.iter().any(|l| l.sure) {
                if let Some(l) = leads.iter().skip(3).find(|l| l.sure) {
                    top.pop();
                    top.push(l);
                }
            }
            // (Watches 183 and 184, three phones: "the hunting board: three targets,
            // NO button to walk to any": the way is said door by door, in a bracket
            // a phone folds.) A lead two steps off or more, in a room whose name is
            // its own, has the one line that walks there, which a page makes a button.
            let walk = |l: &Lead| -> String {
                let one = w
                    .store
                    .of_kind("room")
                    .filter(|r| plain_str(w, r.id, super::ROOM, "name") == Some(l.room_name.as_str()))
                    .count()
                    == 1;
                // (Watch 194, the obedient player: "`travel \"The Carrels\"`
                // walks there", and the walk was refused: "The Chart Room is not
                // a room for you as you stand".) The walk's own test, run here:
                // where a door or a room on the way would refuse a plain walk,
                // the board says which, and gives the word that walks it.
                let stop = super::find_citizen(w, &ctx.actor).and_then(|f| {
                    let here = super::rooms::room_of(w, f.citizen)?;
                    super::rooms::first_stop(w, f.citizen, f.window, here, &l.way)
                });
                if l.way.len() >= 2 && one {
                    match stop {
                        Some((room, need)) if need > 0.0 => format!(
                            " `travel \"{}\"` does not set out as you stand: the door of {room} on the way is for level {need:.0} or so. `travel \"{}\" anyway` walks on through it.",
                            l.room_name, l.room_name
                        ),
                        Some((room, need)) if need > -0.5 => format!(
                            " `travel \"{}\"` does not set out as you stand: {room}{} is not a room for you as you stand. `travel \"{}\" anyway` walks on through it.",
                            l.room_name,
                            if room == l.room_name { "" } else { ", on the way," },
                            l.room_name
                        ),
                        _ => format!(" `travel \"{}\"` walks there.", l.room_name),
                    }
                } else {
                    String::new()
                }
            };
            let lines: Vec<String> = top.iter().enumerate().map(|(i, l)| format!("{}. {}.{}", i + 1, lead_said(l), walk(l))).collect();
            Ok(Outcome::new(
                format!(
                    "The hunting board, within {BOARD_STEPS} doors of you, by what each pays you now:\n{}\n(Pay is about: it is sized to your level as you stand, and past the hour's count of kills paid in full a kill pays half unless it is a first of its kind. A fight with no word after its blows is yours with a blow to spare, as its room would size it; \"close\" is an even fight, and the card sends you to none. Tricks and unlucky misses are not counted. `look <kind>` in its room says more.)",
                    lines.join("\n")
                ),
                json!({"read": true, "leads": top.iter().map(|l| json!({"kind": l.kind, "room": l.room_name, "steps": l.way.len(), "pay": (l.pay * 10.0).round() / 10.0, "first": l.first, "yours": l.sure})).collect::<Vec<_>>()}),
            ))
        }),
    );
    world.register(
        CommandSpec::new(
            "disremembered.bestiary",
            "Your hunter's book: every kind you have felled and how many, what the count is worth against that kind (known at three, practiced at eight, mastered at twenty), what you know of it (its reach and its trick), and your standing as a hunter (Beater at six kinds, Tracker at fourteen, Stalker at twenty-four, Huntsman at thirty-six). A read: it costs nothing and nothing answers it.",
        )
        .allowed(&[ActorKind::Citizen]),
        Box::new(|w: &mut World, ctx, _args: &Args| {
            let f = super::me(w, ctx)?;
            let b = book(w, f.citizen);
            if b.is_empty() {
                return Ok(Outcome::new(
                    format!("Your hunter's book is empty: nothing felled yet. Each kind you fell is written in it, and the first of each kind is paid twice over. Fell {KNOWN_AT} of a kind and your strikes at it land surer; {PRACTICED_AT}, and each blow lands one harder; {MASTERED_AT}, and an opening on it lands double."),
                    json!({"kinds": 0, "rung": 0}),
                ));
            }
            let mut rows: Vec<(&String, u64, bool)> = b
                .iter()
                .map(|(k, e)| (k, e["n"].as_u64().unwrap_or(0), e["worthy"] == true))
                .collect();
            rows.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
            let lines: Vec<String> = rows
                .iter()
                .map(|(k, n, _)| {
                    let next = match *n {
                        n if n >= MASTERED_AT => "mastered: an opening lands double".to_string(),
                        n if n >= PRACTICED_AT => format!("practiced: a blow lands one harder; mastered at {MASTERED_AT}"),
                        n if n >= KNOWN_AT => format!("known: strikes land surer; practiced at {PRACTICED_AT}"),
                        n => format!("{} more and it is known", KNOWN_AT - n),
                    };
                    let trick = super::stacks::TRICKS
                        .iter()
                        .find(|(kind, _)| kind == k)
                        .map(|(_, t)| format!("; {}", super::stacks::trick_said(*t)))
                        .unwrap_or_default();
                    // (Watch 136, a phone: "revenant ×5: it reaches two cells", the
                    // count's worth gone: a phone is sent no long aside in brackets.)
                    format!(
                        "{k} ×{n}, {next}{}. It {}{trick}.",
                        "",
                        super::grid::reach_said(k)
                    )
                })
                .collect();
            let worthy = rows.len();
            let r = rung(w, &ctx.actor);
            let standing = match (r, TITLES.get(r)) {
                (0, Some((need, t))) => format!("No rank yet as a hunter: {worthy} in your book, and a {t} has {need} kinds. Every kind counts, once: a kind new to you brings the next rank one nearer, and is paid twice over."),
                (r, Some((need, t))) => format!("You are a {}, the {} rung of {}: {worthy} kinds in your book, and a {t} has {need}. A name is paid in full for {} kills an hour, and half for any past that: your rank as a hunter adds {} of those.", TITLES[r - 1].1, super::namery::ordinal(r), TITLES.len(), super::conclave::statute(w, "kill_cap") as usize + RUNG_KILLS * r, RUNG_KILLS * r),
                (r, None) => format!("You are a {}, the last rung: {worthy} kinds in your book. A name is paid in full for {} kills an hour, and half for any past that: your rank as a hunter adds {} of those.", TITLES[r - 1].1, super::conclave::statute(w, "kill_cap") as usize + RUNG_KILLS * r, RUNG_KILLS * r),
            };
            // (Watch 140, a phone: "no way by thumb to name a kind not yet in the
            // book", and three seats moved most by a first of a kind.) The book
            // names up to three kinds it lacks that stand in the world now, the
            // mildest first.
            let my_level = super::memory::level(w, f.window);
            let mut lacks: Vec<(f64, String)> = Vec::new();
            for e in w.store.of_kind("creature") {
                let Some(k) = plain_str(w, e.id, CREATURE, "name") else { continue };
                if b.contains_key(k)
                    || super::tending::is_resident_kind(k)
                    || super::antics::is_walker(k)
                    || k == super::pairs::ECHO
                    || [super::vellum::BEARER, super::almanac::NIGHT_MOTH].contains(&k)
                    || lacks.iter().any(|l| l.1 == k)
                {
                    continue;
                }
                // (Mildest by its blow, then by its door: the first run of this
                // named an assayer to a name of level 0, its room having no door.)
                let door = e.parent.and_then(|r| super::rooms::gate_of(w, r)).unwrap_or(0.0);
                let bite = super::plain_num(w, e.id, CREATURE, "attack").unwrap_or(1.0);
                // (Its first live run named a shopkeep, which holds nothing and
                // strikes for nothing; Watch 143, two seats: "mothcopyist… 523 hit
                // points… nothing here is a fight for you".) What pays no memory,
                // and what would take more than twenty of the name's blows, is not
                // named.
                let whole = super::plain_num(w, e.id, CREATURE, "max_hp").unwrap_or(0.0);
                if bite <= 0.0
                    || super::plain_num(w, e.id, CREATURE, "xp").unwrap_or(0.0) <= 0.0
                    || whole > 20.0 * super::combat::attack_for_level(my_level).max(1.0)
                {
                    continue;
                }
                // (Watch 143: "newtling" named mildest to a name of 78, behind a
                // door for level 120.) What stands behind a door past the name's
                // level comes after everything that does not.
                let past = if door > my_level { 1_000_000.0 } else { 0.0 };
                lacks.push((past + bite * 1000.0 + door, k.to_string()));
            }
            lacks.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap_or(std::cmp::Ordering::Equal).then(x.1.cmp(&y.1)));
            let lacks: Vec<String> = lacks.into_iter().take(3).map(|l| l.1).collect();
            let lacking = match lacks.first() {
                // (Watch 142, a thumb: "only assayer got a button… bookworm and
                // bailiff could not be reached without typing".) Each is its own
                // `where`, so each is a thing to tap.
                Some(_) => format!(
                    "Not yet in it, and standing in the world now, mildest first: {}. Each gives the way to one (the first of a kind is paid twice over).",
                    lacks.iter().map(|k| format!("`where {k}`")).collect::<Vec<_>>().join(", ")
                ),
                None => "Every kind that stands in the world now is in it.".to_string(),
            };
            Ok(Outcome::new(
                // (Watch 137, two seats: `where <kind>` was "the best tool" for the
                // book, found "after guessing for it".)
                format!("Your hunter's book, {} kind{}:\n{}\n{standing}\n{lacking}", rows.len(), if rows.len() == 1 { "" } else { "s" }, lines.join("\n")),
                json!({"kinds": rows.len(), "worthy": worthy, "rung": r, "lacks": lacks, "book": Value::Object(b.clone())}),
            ))
        }),
    );
}
