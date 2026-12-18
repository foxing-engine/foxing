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

pub fn register(world: &mut World) {
    world.register(
        CommandSpec::new(
            "disremembered.bestiary",
            "Your hunter's book: every kind you have felled and how many, what the count is worth against that kind (known at three, practiced at eight, mastered at twenty), what you know of it (its reach and its trick), and your standing as a hunter (Beater at five kinds, Tracker at ten, Stalker at eighteen, Huntsman at twenty-eight). A read: it costs nothing and nothing answers it.",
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
                (0, Some((need, t))) => format!("No standing yet as a hunter: {worthy} in your book, and a {t} has {need} kinds. Every kind counts, once: a kind new to you is a rung nearer, and is paid in full."),
                (r, Some((need, t))) => format!("You are a {}, the {} rung of {}: {worthy} kinds in your book, and a {t} has {need}. Your standing has {} more kills an hour paid in full, before the hour's cap halves a kill.", TITLES[r - 1].1, super::namery::ordinal(r), TITLES.len(), RUNG_KILLS * r),
                (r, None) => format!("You are a {}, the last rung: {worthy} kinds in your book. Your standing has {} more kills an hour paid in full, before the hour's cap halves a kill.", TITLES[r - 1].1, RUNG_KILLS * r),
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
