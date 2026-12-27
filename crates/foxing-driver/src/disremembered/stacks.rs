//! The Lower Stacks: twenty rooms under the Archive where the higher things live, each
//! with a trick of its own. A lamprey's bite stays in you (venom works for a minute
//! after); an usher shows you out (one hit in two moves you to another room of the
//! Stacks, the fight over, whatever is there noticing you); a censor's stamp is a ray
//! of forgetfulness (one hit in two halves one of your three largest chunks where it stands); the
//! cataloguer has your entry open and does the same, harder. The rooms are in
//! rooms.rs, the creatures in combat.rs; this is the tricks, called after a creature's
//! strike lands and you are still standing. The Conclave's clerks and Sergeant keep
//! theirs here too: an engrosser enters a chunk of yours into the minutes (shelved,
//! not halved), the tipstaff shows you below the bar.

use super::{plain_num, plain_str, CHUNK, CREATURE, ROOM};
use crate::world::World;
use foxing_log::Actor;
use foxing_store::{EntityId, StoreEvent};
use serde_json::{json, Value};

/// The rooms of the Stacks, by key.
pub const KEYS: &[&str] = &[
    "lower-stacks",
    "catalogue",
    "dark-reading-room",
    "periodicals",
    "dumbwaiter",
    "overdue-desk",
    "carrels",
    "index-stair",
    "bindery",
    "tube-room",
    "lost-things",
    "acid-room",
    "chart-room",
    "censor-office",
    "restoration",
    "pulp-sump",
    "the-leak",
    "reserve",
    "strongroom",
    "deep-reserve",
];

/// What each kind does when its strike lands.
/// How long a chunk entered into the minutes stays there before `reminisce` has it back.
pub const MINUTED_MS: i64 = 5 * 60 * 1000;

/// How much longer `chunk` is held in the minutes, if an engrosser entered it within
/// [`MINUTED_MS`]; None when it is free to reminisce.
pub fn minuted_for(world: &World, chunk: EntityId) -> Option<i64> {
    let now = world.now();
    super::lately::events(world, TRICK)
        .iter()
        .rev()
        .find(|e| {
            e.kind == TRICK && e.payload["trick"] == "entered" && e.payload["chunk"] == chunk.0
        })
        .map(|e| MINUTED_MS - now.since(e.at).0)
        // (Watch 175: "still on the page for 0s", and refused.)
        .filter(|left| *left >= 1_000)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trick {
    /// Venom: damage on a clock after the bite.
    Venom,
    /// Shown out: moved to another room of the Stacks, the fight over.
    Usher,
    /// A ray of forgetfulness: one chunk halved.
    Forget,
    /// Entered into the minutes: one chunk shelved, not halved (the Conclave's clerk).
    Enter,
    /// Shown below the bar: moved to the Petitioners' Gallery, the fight over (the
    /// Conclave's Sergeant). Never out of the Conclave.
    Below,
    /// Clipped: a tenth shaved off one chunk, by weight of value (the Die Room).
    Clip,
    /// Sweated: a twentieth shaken off every chunk at once (the Striking Floor).
    Sweat,
    /// Pinched: a chunk into the cloud of absentmindedness for a few minutes (the
    /// Hands of Morphos).
    Pinch,
    // Learned from kills, from irritating to painful (`death::maybe_learn`):
    /// It says your name back wrong. Nothing else; it is the principle of the thing.
    Chatter,
    /// Shoved through a random exit of the room, the fight over.
    Shove,
    /// Your next strike does half: your arm is asleep for a while.
    Numb,
    /// It mends by what it bit.
    Leech,
    /// It bites a second time in the same breath, and stops short of the kill.
    Maw,
    /// A bleeding bite: nothing mends for a while.
    Bleed,
}

/// The same of one creature where it stands: a shusher in the Reading Rooms shows a
/// name out one hit in three (D78 b), an usher of the Stacks one in two. (Watch 113,
/// three seats: `look` said three and the fight's own line said two.)
pub fn trick_said_of(world: &World, creature: EntityId, t: Trick) -> &'static str {
    let reading = world
        .store
        .entity(creature)
        .and_then(|e| e.parent)
        .is_some_and(|r| super::reading::is_room(world, r));
    match t {
        Trick::Usher if reading => {
            "one hit in [[trick.shusher.one_hit_in|words]] shows you to another room"
        }
        _ => trick_said(t),
    }
}

/// What a kind's trick does, in a few words, for `look` (F25: the censor's ray was a
/// surprise on its first strike; the quickstart knew and the room did not).
pub fn trick_said(t: Trick) -> &'static str {
    match t {
        Trick::Venom => "its bite works for a minute after: [[trick.venom.bites|words]] more bites of [[trick.venom.each]], [[trick.venom.total]] hit points in all, that a bandage does not close and that follow you out of the room",
        Trick::Usher => "one hit in [[trick.usher.one_hit_in|words]] shows you to another room",
        // (Watch 155, the returner: "Even as it comes apart: a ray of forgetfulness…
        // is half what it was", of a censor and of an engrosser, "never told".)
        Trick::Forget => "one hit in two halves one of your three largest chunks, and it may do so once more as it falls",
        // (Watch 75, a trader: "it does not say it shelves a chunk of mine", and
        // each blow took 2 to 18 off his level.)
        Trick::Enter => "a blow of its enters a memory of yours into the minutes: it goes to your shelf and out of your level, and `reminisce` has it back after five minutes; it may do so once more as it falls",
        Trick::Below => "it shows you below the bar: a blow of its may put you out of the room, to the Petitioners' Gallery",
        // (Watch 77: footpads took 16.9 and 15.2 off a memory worth 171, and "it
        // shaves a tenth off a chunk" was read after, with "chunk" unexplained.)
        // (Watches 86 and 87: "a hand goes through your pockets" came unwarned,
        // nearly every round where two footpads stood, and once more as one fell.)
        Trick::Clip => "it steals as it strikes: one blow of its in two takes a tenth off one memory of yours, and it steals once more as it falls; where two stand, both do",
        Trick::Sweat => "it shakes a twentieth off every chunk",
        Trick::Pinch => "it clouds a chunk for a few minutes",
        Trick::Chatter => "it says your name back wrong as it strikes, and the saying costs you nothing",
        Trick::Shove => "it shoves: a blow of its may put you through a door you could have walked (one blow in two does), the fight over",
        Trick::Numb => "its bite puts your arm to sleep one time in two: your strikes do half for most of a minute, so count twice the blows",
        Trick::Leech => "it heals itself by the damage its bite does, except on a turn when you struck it",
        Trick::Maw => "it bites twice in a breath",
        Trick::Bleed => "one bite of its in two leaves a wound that keeps bleeding, until the creature has twice in a row found no one in its reach",
    }
}

/// What a learned trick is called in the record and on the creature.
pub fn learned_key(t: Trick) -> &'static str {
    match t {
        Trick::Venom => "venom",
        Trick::Forget => "forget",
        Trick::Chatter => "chatter",
        Trick::Shove => "shove",
        Trick::Numb => "numb",
        Trick::Leech => "leech",
        Trick::Maw => "maw",
        Trick::Bleed => "bleed",
        Trick::Usher => "usher",
        Trick::Enter => "enter",
        Trick::Below => "below",
        Trick::Clip => "clip",
        Trick::Sweat => "sweat",
        Trick::Pinch => "pinch",
    }
}

pub fn learned_trick(key: &str) -> Option<Trick> {
    Some(match key {
        "venom" => Trick::Venom,
        "forget" => Trick::Forget,
        "chatter" => Trick::Chatter,
        "shove" => Trick::Shove,
        "numb" => Trick::Numb,
        "leech" => Trick::Leech,
        "maw" => Trick::Maw,
        "bleed" => Trick::Bleed,
        _ => return None,
    })
}

/// Tiers a creature learns through, kill by kill: the first kill teaches something
/// irritating, the second something worse, the third something painful.
pub const LEARN_TIERS: &[&[Trick]] = &[
    &[Trick::Chatter, Trick::Shove],
    &[Trick::Numb, Trick::Leech, Trick::Bleed],
    &[Trick::Venom, Trick::Forget, Trick::Maw],
];

/// Your arm is asleep this long after a numbing bite.
pub const NUMB_MS: i64 = 45_000;

pub const TRICKS: &[(&str, Trick)] = &[
    ("lamprey", Trick::Venom),
    ("usher", Trick::Usher),
    ("censor", Trick::Forget),
    ("cataloguer", Trick::Forget),
    ("engrosser", Trick::Enter),
    ("tipstaff", Trick::Below),
    // The Exergue District.
    ("clipper", Trick::Clip),
    ("sweater", Trick::Sweat),
    ("assayer", Trick::Forget),
    ("warden", Trick::Forget),
    ("hand of Morphos", Trick::Pinch),
    // The Wistful Trail.
    ("sigh", Trick::Chatter),
    ("footpad", Trick::Clip),
    ("picnicker", Trick::Numb),
    ("gardener", Trick::Bleed),
    // C9: the Drowned Wing.
    ("mudskipper", Trick::Shove),
    ("axolotl", Trick::Leech),
    ("anemone", Trick::Numb),
    // X5: the library's own.
    ("bookworm", Trick::Leech),
    ("silverfish", Trick::Clip),
    ("dust devil", Trick::Shove),
    ("shelf mouse", Trick::Chatter),
    ("custodian", Trick::Maw),
    // C2: the Reading Rooms, the Stacks' three tricks one to a room.
    ("erratum", Trick::Venom),
    ("shusher", Trick::Usher),
    ("redactor", Trick::Forget),
];

/// Venom: this many ticks, this far apart, this much each.
pub const VENOM_TICKS: i64 = 4;
pub const VENOM_EVERY_S: i64 = 15;
pub const VENOM_DAMAGE: f64 = 2.0;
pub const JOB_VENOM: &str = "disremembered.venom";
/// The ushering and the ray each land one hit in this many.
pub const ONE_IN: u32 = 2;
/// A shusher of the Reading Rooms shows a name out one hit in this many (D78 b).
pub const SHUSHER_ONE_IN: u32 = 3;
/// A trick on the record: `{trick, creature, kind, citizen, ...}`. Public.
pub const TRICK: &str = "disremembered.trick";

/// What a creature has learned from its kills, oldest first.
pub fn learned_of(world: &World, creature: EntityId) -> Vec<Trick> {
    match world
        .store
        .entity(creature)
        .and_then(|e| e.components.get(CREATURE))
        .and_then(|c| c.fields.get("learned"))
    {
        Some(foxing_store::Field::Plain(Value::Array(a))) => a
            .iter()
            .filter_map(|v| v.as_str().and_then(learned_trick))
            .collect(),
        Some(foxing_store::Field::Plain(Value::String(s))) => {
            learned_trick(s).into_iter().collect()
        }
        _ => Vec::new(),
    }
}

pub fn trick_of(world: &World, creature: EntityId) -> Option<Trick> {
    // The worst thing it learned from a kill plays; else what its kind does.
    if let Some(t) = learned_of(world, creature).last() {
        return Some(*t);
    }
    let kind = plain_str(world, creature, CREATURE, "name")?;
    TRICKS.iter().find(|(k, _)| *k == kind).map(|(_, t)| *t)
}

/// L1b b: the odds of a kind's trick landing with a blow, where it is a thing of
/// odds: one blow in this many. (A venomous bite is every bite, and is not shown
/// beforehand: `look` says it.)
pub fn rolled(world: &World, creature: EntityId) -> Option<u32> {
    let reading = world
        .store
        .entity(creature)
        .and_then(|e| e.parent)
        .is_some_and(|r| super::reading::is_room(world, r));
    match trick_of(world, creature)? {
        Trick::Venom | Trick::Pinch => None,
        Trick::Usher if reading => Some(SHUSHER_ONE_IN),
        _ => Some(ONE_IN),
    }
}

/// L1b b: what a creature shows a blow ahead, when its next is its trick.
pub fn next_said(t: Trick) -> Option<&'static str> {
    Some(match t {
        Trick::Venom | Trick::Pinch => return None,
        Trick::Usher => "it squares up to you: its next blow means to show you out of the room",
        Trick::Forget => "its eye settles on you: its next blow goes for a memory, and would halve one of your three largest",
        Trick::Enter => "it wets its pen: its next blow would enter a memory of yours into the minutes, off your level and onto your shelf",
        Trick::Below => "it looks to the floor: its next blow means to put you out of the room, to the Petitioners' Gallery (below the bar)",
        Trick::Clip => "its hand drifts to your pockets: its next blow would shave a tenth off one memory of yours",
        Trick::Sweat => "it gathers itself: its next blow would shake a twentieth off every memory you hold",
        Trick::Chatter => "it clears its throat: with its next blow it means to say your name back wrong (the saying is a joke and costs nothing; the blow is a blow)",
        Trick::Shove => "it sets its feet: its next blow is a shove, which one time in two puts you through a door and ends the fight, and the other time is a blow and no more",
        Trick::Numb => "it bares its teeth at your arm: its next bite means to put it to sleep",
        Trick::Leech => "it fastens on: its next bite would mend it by what it takes",
        Trick::Maw => "its jaw comes unhinged: next it bites twice in a breath",
        Trick::Bleed => "it worries at you: its next bite is one that will not close, and nothing of yours mends for eight minutes after it",
    })
}

/// After a creature's strike that left the citizen standing: the trick, if its kind
/// has one and it lands. Returns what to say and whether the fight is over.
pub fn trick(
    world: &mut World,
    curves: &super::Curves,
    creature: EntityId,
    citizen: EntityId,
    actor: &str,
) -> Result<(Option<String>, bool), String> {
    play(world, curves, creature, citizen, actor, false)
}

/// Dying throes: as a creature of the Stacks comes apart, its trick fires once more,
/// and the venom and the ray always land. A strong name felled everything in one
/// hit and the stamp never got a turn; now it gets the last one.
pub fn throes(
    world: &mut World,
    curves: &super::Curves,
    creature: EntityId,
    citizen: EntityId,
    actor: &str,
) -> Result<(Option<String>, bool), String> {
    // A showing-out as it comes apart read oddly, and cost the walk back for
    // nothing (the Watch of 11-14): a shusher's throes are quiet.
    // And a redactor halved a memory in the line of its own death (David, 11-15: a
    // dead creature of the Reading Rooms gets no parting shot). The Lower Stacks'
    // creatures keep their throes: there it is the place's nature.
    if plain_str(world, creature, CREATURE, "name").is_some_and(super::reading::is_told) {
        return Ok((None, false));
    }
    // (Watch 94, as Watch 11-14 of the usher: "a dead creature shoves": a felled
    // dust devil put its feller through a door "even as it comes apart", for the
    // walk back and nothing else. A shover's throes are quiet too.)
    if matches!(trick_of(world, creature), Some(Trick::Shove)) {
        return Ok((None, false));
    }
    let (line, over) = play(world, curves, creature, citizen, actor, true)?;
    Ok((
        line.map(|l| format!("Even as it comes apart: {}", lower_first(&l))),
        over,
    ))
}

fn lower_first(s: &str) -> String {
    // "A ray…" stays; "Its bite…" and "The usher…" lose their capital.
    let mut c = s.chars();
    match c.next() {
        Some(f) if s.starts_with("A ray") || s.starts_with("An engrosser") => {
            format!("{f}{}", c.as_str())
        }
        Some(f) => format!("{}{}", f.to_lowercase(), c.as_str()),
        None => String::new(),
    }
}

fn play(
    world: &mut World,
    curves: &super::Curves,
    creature: EntityId,
    citizen: EntityId,
    actor: &str,
    throes: bool,
) -> Result<(Option<String>, bool), String> {
    let Some(t) = trick_of(world, creature) else {
        return Ok((None, false));
    };
    // (The grid: a blow that found no one in reach carries no trick with it.)
    if !throes && super::combat::blow_was_air(creature, citizen) {
        return Ok((None, false));
    }
    let kind = plain_str(world, creature, CREATURE, "name")
        .unwrap_or("creature")
        .to_string();
    match t {
        Trick::Venom => {
            // A bite resets the venom rather than stacking it.
            let due = world
                .now()
                .plus(foxing_time::Duration::seconds(VENOM_EVERY_S));
            world.schedule_once(
                JOB_VENOM,
                due,
                json!({"citizen": citizen.0, "actor": actor, "left": VENOM_TICKS, "creature": creature.0}),
                |p| p["citizen"] == citizen.0,
            )?;
            let _ = world.note(
                Actor::Driver,
                TRICK,
                json!({"trick": "venom", "creature": creature.0, "kind": kind, "citizen": actor}),
            );
            Ok((
                // R235: what is to come, said with the bite: the ticks were said
                // only as they landed, a message late, and one fight went from 30
                // to 5 on them unwarned.
                Some({
                    let to_come = VENOM_TICKS as f64 * VENOM_DAMAGE;
                    let hp = super::combat::hp(world, citizen);
                    format!(
                        "Its bite stays in you: the venom works {VENOM_TICKS} times, {VENOM_DAMAGE:.0} each, {VENOM_EVERY_S} seconds apart ({to_come:.0} in all, wherever you go; a new bite starts the count again, it does not add).{}",
                        if hp <= to_come + 1.0 {
                            format!(" You have {hp:.0}: the venom alone could finish you. `rest` mends between ticks once you are out of the fight.")
                        } else {
                            String::new()
                        }
                    )
                }),
                false,
            ))
        }
        Trick::Usher => {
            let here = world.store.entity(citizen).and_then(|e| e.parent);
            // D78 b (David, 12-05): a shusher shows you out one hit in three; the
            // Stacks' ushers one in two, as before.
            let one_in = if here.is_some_and(|h| super::reading::is_room(world, h)) {
                SHUSHER_ONE_IN
            } else {
                ONE_IN
            };
            if !super::combat::trick_lands(world, creature, citizen, one_in) {
                return Ok((None, false));
            }
            // C2: a shusher shows you to another of the Reading Rooms, never down
            // the Stacks' stair.
            let among: &[&str] = if here.is_some_and(|h| super::reading::is_room(world, h)) {
                super::reading::KEYS
            } else {
                KEYS
            };
            let rooms: Vec<EntityId> = among
                .iter()
                .filter_map(|k| super::rooms::room_by_key(world, k))
                .filter(|r| Some(*r) != here)
                .collect();
            // (Watch 114, the diver, level 215: an usher's "another room" was the
            // Deep Reserve, whose door asks 400, and leaving cost 27 hit points.
            // As a shove since D123 a: not through a door that asks more than the
            // name holds, unless there is no other room to show it to.)
            let level = super::find_citizen(world, actor)
                .map(|f| super::memory::level(world, f.window))
                .unwrap_or(0.0);
            let within: Vec<EntityId> = rooms
                .iter()
                .copied()
                .filter(|r| super::rooms::gate_of(world, *r).map_or(true, |need| need <= level))
                .collect();
            let rooms = if within.is_empty() { rooms } else { within };
            let Some(&to) = rooms.get(world.roll(rooms.len().max(1) as u32) as usize) else {
                return Ok((None, false));
            };
            // R74: a ribbon marker carried, and the usher shows you to the room it
            // was tied in (if that room still stands, and is not this one).
            let marker = super::craft::carries(world, citizen, "ribbon").and_then(|m| {
                let tied = super::plain_num(world, m, super::craft::ITEM, "tied_to")
                    .map(|n| EntityId(n as u64))?;
                (Some(tied) != here && world.store.entity(tied).is_some_and(|e| e.kind == "room"))
                    .then_some((m, tied))
            });
            let (to, by_ribbon) = match marker {
                Some((m, tied)) => {
                    let _ = super::craft::spend(
                        world,
                        actor,
                        m,
                        &format!("Showed a {kind} where to show you"),
                    );
                    (tied, true)
                }
                None => (to, false),
            };
            super::combat::leave_fight(world, actor, citizen)?;
            // (A name put out of a room has left it, as much as one that walked:
            // Watch 62's card sent a name back to the Shallows "three minutes after
            // being thrown out".)
            if let Some(from) = world.store.entity(citizen).and_then(|c| c.parent) {
                super::atlas::note_left(world, citizen, from);
                // (Watch 91, the gate: shoved into the Cistern, `travel back` said
                // "There is no way back from here that the world remembers you
                // taking". The room a name was put out of is the way back.)
                world.set_came_from(actor, from);
            }
            world
                .record(
                    Actor::Driver,
                    StoreEvent::EntityMoved {
                        id: citizen,
                        parent: Some(to),
                    },
                )
                .map_err(|e| e.to_string())?;
            super::building::visited(world, to)?;
            let _ = super::atlas::mark_seen(world, actor, to);
            super::combat::on_arrival(world, actor, citizen, to)?;
            let rname = plain_str(world, to, ROOM, "name")
                .unwrap_or("?")
                .to_string();
            let _ = world.note(
                Actor::Driver,
                TRICK,
                json!({"trick": "ushered", "creature": creature.0, "kind": kind, "citizen": actor, "to": to.0, "room_name": rname}),
            );
            Ok((
                Some(if by_ribbon {
                    format!("The {kind} takes your elbow, sees the ribbon marker, and shows you where it was tied. You are in {rname}.")
                } else {
                    format!("The {kind} takes your elbow and the shelves go past very fast. You are in {rname}.")
                }),
                true,
            ))
        }
        Trick::Forget => {
            if !throes && !super::combat::trick_lands(world, creature, citizen, ONE_IN) {
                return Ok((None, false));
            }
            let Some(f) = super::find_citizen(world, actor) else {
                return Ok((None, false));
            };
            let chunks: Vec<EntityId> = world
                .store
                .children(f.window)
                .filter(|e| e.kind == "chunk")
                .map(|e| e.id)
                .collect();
            if chunks.is_empty() {
                return Ok((
                    Some("The stamp comes down on nothing: you had nothing to forget.".to_string()),
                    false,
                ));
            }
            // D100 (David, 12-06): it takes from one of your three largest, each as
            // likely as the others. (Before: the largest on a chance that grew with
            // level, else any by weight of value; two testers of Watch 42 lost half
            // their best to what read as a coin flip.)
            let now = world.now();
            let value_of = |w: &World, id: EntityId| {
                w.store
                    .read_field(id, CHUNK, "value", now)
                    .ok()
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0)
            };
            let mut top = chunks.clone();
            top.sort_by(|a, b| {
                value_of(world, *b)
                    .partial_cmp(&value_of(world, *a))
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            top.truncate(3);
            let id = top[world.roll(top.len() as u32) as usize];
            let was = value_of(world, id);
            // The cataloguer takes two thirds; a censor, half.
            let keep = if kind == "cataloguer" { 1.0 / 3.0 } else { 0.5 };
            // R74: a smoked lens carried halves the taking, for a use.
            let lens = super::craft::carries(world, citizen, "lens");
            let keep = if lens.is_some() {
                1.0 - (1.0 - keep) / 2.0
            } else {
                keep
            };
            if let Some(l) = lens {
                let _ = super::craft::spend(world, actor, l, &format!("Dimmed a {kind}'s ray"));
            }
            world
                .record(
                    Actor::Driver,
                    StoreEvent::FieldCommitted {
                        id,
                        component: CHUNK.into(),
                        field: "value".into(),
                        value: was * keep,
                    },
                )
                .map_err(|e| e.to_string())?;
            let source = plain_str(world, id, CHUNK, "source")
                .unwrap_or("?")
                .to_string();
            let _ = world.note(
                Actor::Driver,
                TRICK,
                json!({"trick": "forget", "creature": creature.0, "kind": kind, "citizen": actor, "chunk": id.0, "source": source, "was": was, "now": was * keep, "of_top": top.len()}),
            );
            // R71: what the taking did to you, in the same line.
            let now_hit = super::find_citizen(world, actor)
                .map(|f| super::memory::level(world, f.window))
                .map(|l| {
                    format!(
                        " Your hits land for {:.0} now.",
                        super::combat::attack_for_level(l)
                    )
                })
                .unwrap_or_default();
            Ok((
                Some(format!(
                    "A ray of forgetfulness{}: chunk-{} ({source}) is {} what it was, {:.1} now.{now_hit}",
                    if chunks.len() > 3 {
                        " (it takes from one of your three largest)"
                    } else {
                        ""
                    },
                    id.0,
                    if lens.is_some() && keep < 0.7 {
                        "two thirds of (the smoked lens took half the ray)"
                    } else if lens.is_some() {
                        "three quarters of (the smoked lens took half the ray)"
                    } else if keep < 0.5 {
                        "a third of"
                    } else {
                        "half"
                    },
                    was * keep
                )),
                false,
            ))
        }
        Trick::Pinch => {
            let Some(f) = super::find_citizen(world, actor) else {
                return Ok((None, false));
            };
            let line = super::morphos::pinch(world, actor, citizen, f.window)
                .map_err(|e| e.to_string())?;
            Ok((line, false))
        }
        Trick::Clip | Trick::Sweat => {
            if !throes && !super::combat::trick_lands(world, creature, citizen, ONE_IN) {
                return Ok((None, false));
            }
            let Some(f) = super::find_citizen(world, actor) else {
                return Ok((None, false));
            };
            let chunks: Vec<EntityId> = world
                .store
                .children(f.window)
                .filter(|e| e.kind == "chunk")
                .map(|e| e.id)
                .collect();
            if chunks.is_empty() {
                return Ok((
                    Some(if t == Trick::Clip && kind == "footpad" {
                        "A hand goes through your pockets and comes out empty: you carry nothing to lift.".to_string()
                    } else if t == Trick::Clip {
                        "The shears close on nothing: you carry nothing to clip.".to_string()
                    } else {
                        "The bag is shaken over you and nothing comes off: you carry nothing to sweat.".to_string()
                    }),
                    false,
                ));
            }
            let now = world.now();
            let value_of = |w: &World, id: EntityId| {
                w.store
                    .read_field(id, CHUNK, "value", now)
                    .ok()
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0)
            };
            let (targets, keep): (Vec<EntityId>, f64) = if t == Trick::Clip {
                // One chunk, by weight of value.
                let weights: Vec<f64> = chunks
                    .iter()
                    .map(|&c| value_of(world, c).max(0.01))
                    .collect();
                let total: f64 = weights.iter().sum();
                let mut at = (world.roll(1_000_000) as f64 / 1_000_000.0) * total;
                let mut pick = chunks[chunks.len() - 1];
                for (c, w) in chunks.iter().zip(&weights) {
                    if at < *w {
                        pick = *c;
                        break;
                    }
                    at -= w;
                }
                (vec![pick], 0.9)
            } else {
                (chunks.clone(), 0.95)
            };
            let mut lost = 0.0;
            for id in &targets {
                let was = value_of(world, *id);
                lost += was * (1.0 - keep);
                world
                    .record(
                        Actor::Driver,
                        StoreEvent::FieldCommitted {
                            id: *id,
                            component: CHUNK.into(),
                            field: "value".into(),
                            value: was * keep,
                        },
                    )
                    .map_err(|e| e.to_string())?;
            }
            let _ = world.note(
                Actor::Driver,
                TRICK,
                json!({"trick": if t == Trick::Clip { "clipped" } else { "sweated" }, "creature": creature.0, "kind": kind, "citizen": actor, "chunks": targets.iter().map(|c| c.0).collect::<Vec<_>>(), "lost": (lost * 100.0).round() / 100.0}),
            );
            Ok((
                Some(if t == Trick::Clip {
                    let source = plain_str(world, targets[0], CHUNK, "source")
                        .unwrap_or("?")
                        .to_string();
                    if kind == "footpad" {
                        // (Watch 88: "while the other one has your attention", of a
                        // footpad whose fellow lay felled.)
                        let two = world
                            .store
                            .entity(creature)
                            .and_then(|e| e.parent)
                            .is_some_and(|r| {
                                super::combat::creatures_in(world, r)
                                    .iter()
                                    .filter(|c| c.1 == "footpad")
                                    .count()
                                    >= 2
                            });
                        format!("A hand goes through your pockets {}: chunk-{} ({source}) is a tenth lighter, {lost:.1} XP gone up the bank with it.", if two { "while the other one has your attention" } else { "while its blow has your attention" }, targets[0].0)
                    } else {
                        format!("The shears take a sliver: chunk-{} ({source}) is a tenth lighter, {lost:.1} XP gone to the filings.", targets[0].0)
                    }
                } else {
                    format!("The bag is shaken over everything you carry, and the dust comes off: a twentieth of each memory, {lost:.1} XP in all, into the sweater's bag.")
                }),
                false,
            ))
        }
        Trick::Enter => {
            if !throes && !super::combat::trick_lands(world, creature, citizen, ONE_IN) {
                return Ok((None, false));
            }
            let Some(f) = super::find_citizen(world, actor) else {
                return Ok((None, false));
            };
            let chunks: Vec<EntityId> = world
                .store
                .children(f.window)
                .filter(|e| e.kind == "chunk")
                .map(|e| e.id)
                .collect();
            if chunks.is_empty() {
                return Ok((
                    Some("The engrosser writes down that you had nothing to say.".to_string()),
                    false,
                ));
            }
            let id = chunks[world.roll(chunks.len() as u32) as usize];
            let vividity = super::plain_num(world, id, CHUNK, "vividity").unwrap_or(0.0);
            // (Watch 177: what the engrosser entered came down without its slow
            // hour. D198 b: it comes down exactly as it went up.)
            super::memory::goes_up(world, actor, id);
            world
                .record(
                    Actor::Driver,
                    StoreEvent::FieldRecurved {
                        id,
                        component: CHUNK.into(),
                        field: "value".into(),
                        curve: curves.palace(vividity),
                    },
                )
                .map_err(|e| e.to_string())?;
            world
                .record(
                    Actor::Driver,
                    StoreEvent::FieldSet {
                        id,
                        component: CHUNK.into(),
                        field: "tier".into(),
                        value: json!("palace"),
                    },
                )
                .map_err(|e| e.to_string())?;
            world
                .record(
                    Actor::Driver,
                    StoreEvent::EntityMoved {
                        id,
                        parent: Some(f.palace),
                    },
                )
                .map_err(|e| e.to_string())?;
            let source = plain_str(world, id, CHUNK, "source")
                .unwrap_or("?")
                .to_string();
            let _ = world.note(
                Actor::Driver,
                TRICK,
                json!({"trick": "entered", "creature": creature.0, "kind": kind, "citizen": actor, "chunk": id.0, "source": source}),
            );
            Ok((
                Some(format!(
                    "An engrosser enters chunk-{} ({source}) into the minutes: it is on your shelf now, slow to fade and counting for nothing until you reminisce it.",
                    id.0
                )),
                false,
            ))
        }
        Trick::Below => {
            if !super::combat::trick_lands(world, creature, citizen, ONE_IN) {
                return Ok((None, false));
            }
            let Some(to) = super::rooms::room_by_key(world, "petition-gallery") else {
                return Ok((None, false));
            };
            if world.store.entity(citizen).and_then(|e| e.parent) == Some(to) {
                return Ok((None, false));
            }
            super::combat::leave_fight(world, actor, citizen)?;
            // (A name put out of a room has left it, as much as one that walked:
            // Watch 62's card sent a name back to the Shallows "three minutes after
            // being thrown out".)
            if let Some(from) = world.store.entity(citizen).and_then(|c| c.parent) {
                super::atlas::note_left(world, citizen, from);
                // (Watch 91, the gate: shoved into the Cistern, `travel back` said
                // "There is no way back from here that the world remembers you
                // taking". The room a name was put out of is the way back.)
                world.set_came_from(actor, from);
            }
            world
                .record(
                    Actor::Driver,
                    StoreEvent::EntityMoved {
                        id: citizen,
                        parent: Some(to),
                    },
                )
                .map_err(|e| e.to_string())?;
            super::building::visited(world, to)?;
            let _ = super::atlas::mark_seen(world, actor, to);
            super::combat::on_arrival(world, actor, citizen, to)?;
            let _ = world.note(
                Actor::Driver,
                TRICK,
                json!({"trick": "below", "creature": creature.0, "kind": kind, "citizen": actor, "to": to.0, "room_name": "The Petitioners' Gallery"}),
            );
            Ok((
                Some("The tipstaff shows you below the bar. You are in the Petitioners' Gallery, and your number has not been called.".to_string()),
                true,
            ))
        }
        Trick::Chatter => {
            if !super::combat::trick_lands(world, creature, citizen, ONE_IN) {
                return Ok((None, false));
            }
            let wrong: String = actor.chars().rev().collect();
            let _ = world.note(
                Actor::Driver,
                TRICK,
                json!({"trick": "chatter", "creature": creature.0, "kind": kind, "citizen": actor, "said": wrong}),
            );
            Ok((
                Some(format!(
                    "The {kind} says your name back, wrong: \"{wrong}.\" It seems pleased."
                )),
                false,
            ))
        }
        Trick::Shove => {
            let shown = super::combat::blow_was_shown(creature, citizen);
            if !super::combat::trick_lands(world, creature, citizen, ONE_IN) {
                return Ok((None, false));
            }
            // D196 b (David, 12-26): "one blow in two does", and a shove that was
            // SHOWN landed every time (Watches 172 to 175). A shown shove puts a
            // name through a door one time in two, as the sentence says, and the
            // other time is a blow and no more.
            if shown && world.roll(ONE_IN) != 0 {
                return Ok((
                    Some(format!(
                        "The {kind} shoves, and you keep your feet: a shove puts a name through a door one time in two, and this was the other time. The fight goes on."
                    )),
                    false,
                ));
            }
            let Some(here) = world.store.entity(citizen).and_then(|e| e.parent) else {
                return Ok((None, false));
            };
            let mut exits: Vec<(String, EntityId)> =
                super::rooms::exits_of(world, here).into_iter().collect();
            // A door that asks a word, or that something lies across, is not gone
            // through by being pushed: a hollow's shove put a name inside a dug
            // room whose door had refused it a minute before.
            // (Watch 178, the gate: "a shown shove put me into a flooded room at 2
            // of 39 hit points; the showing did not say the door led under water".)
            // Nor is a name pushed into a room that is under water.
            exits.retain(|(_, to)| {
                super::building::ward_of(world, *to).is_none()
                    && super::tide::bars(world, here, *to).is_none()
                    && !super::tide::flooded(world, *to)
            });
            // R203: a name in its first hour is not shoved into a room that hunts
            // (two of four newcomers met the Shallows this way, off their first
            // wisp); with no other door, it holds the frame and the fight goes on.
            let new_name = super::combat::spared(world, citizen);
            if new_name {
                exits.retain(|(_, to)| {
                    !world
                        .store
                        .children(*to)
                        .any(|e| e.kind == "creature" && super::combat::is_aggressive(world, e.id))
                });
            }
            // D123 a (David, 12-08): a shove chooses among the doors `travel` would
            // have opened without `anyway`. Watches 54, 55 and 62: names of level 95,
            // 36, 38 and 119.6 were shoved through doors that ask 120 into rooms
            // where three and four hunt, and two fell there. A door that asks more
            // than the name holds, or whose room as it stands is not the name's, is
            // not gone through by being pushed; with no other door the name holds
            // the frame, is told so, and the fight goes on.
            // Ocho (Watch 98, the hunter: "the hermit shoved me out on 5 of 5 tries to
            // avenge", each a swing short). One that holds what it took from a name
            // does not put that name out of the room: it stands its ground for it.
            if super::death::holds_fall_of(world, creature, actor) {
                return Ok((
                    Some(format!(
                        "The {kind} sets itself to shove you, and does not: it holds what it took from you, and it stands its ground over it. The fight goes on."
                    )),
                    false,
                ));
            }
            let had_doors = !exits.is_empty();
            if let Some(f) = super::find_citizen(world, actor) {
                exits.retain(|(via, _)| {
                    super::rooms::first_stop(
                        world,
                        citizen,
                        f.window,
                        here,
                        std::slice::from_ref(via),
                    )
                    .is_none()
                });
            }
            let Some((via, to)) = exits
                .get(world.roll(exits.len().max(1) as u32) as usize)
                .cloned()
            else {
                if had_doors && !new_name {
                    return Ok((
                        Some(format!(
                            "The {kind} shoves you at a door, and it is not one you could have walked: you hold the frame, and the fight goes on."
                        )),
                        false,
                    ));
                }
                return Ok((None, false));
            };
            super::combat::leave_fight(world, actor, citizen)?;
            // (A name put out of a room has left it, as much as one that walked:
            // Watch 62's card sent a name back to the Shallows "three minutes after
            // being thrown out".)
            if let Some(from) = world.store.entity(citizen).and_then(|c| c.parent) {
                super::atlas::note_left(world, citizen, from);
                // (Watch 91, the gate: shoved into the Cistern, `travel back` said
                // "There is no way back from here that the world remembers you
                // taking". The room a name was put out of is the way back.)
                world.set_came_from(actor, from);
            }
            world
                .record(
                    Actor::Driver,
                    StoreEvent::EntityMoved {
                        id: citizen,
                        parent: Some(to),
                    },
                )
                .map_err(|e| e.to_string())?;
            super::building::visited(world, to)?;
            let _ = super::atlas::mark_seen(world, actor, to);
            super::combat::on_arrival(world, actor, citizen, to)?;
            let rname = plain_str(world, to, ROOM, "name")
                .unwrap_or("?")
                .to_string();
            let _ = world.note(
                Actor::Driver,
                TRICK,
                json!({"trick": "shoved", "creature": creature.0, "kind": kind, "citizen": actor, "to": to.0, "room_name": rname, "via": via}),
            );
            // The Watch of 11-21: the shove put a name past a door that says a level
            // with none of the door's words.
            let door = match (
                super::rooms::gate_of(world, to),
                super::find_citizen(world, actor),
            ) {
                (Some(need), Some(f)) => {
                    let level = super::memory::level(world, f.window);
                    if level < need {
                        format!(
                            " It is for names of about level {need:.0}, and yours is {level:.0}: `look` sizes up what is here, and the way you came is the way out."
                        )
                    } else {
                        String::new()
                    }
                }
                _ => String::new(),
            };
            // Watch 53: "shoves you dive" read as nothing, and two hunters found
            // themselves in the Undertow without having seen it said. A door that is
            // not a compass word is named as a door, and the next reply says where
            // the name stands if the shove came between two of its lines.
            let way = if matches!(
                via.as_str(),
                "north" | "south" | "east" | "west" | "up" | "down"
            ) {
                via.clone()
            } else {
                format!("through `{via}`")
            };
            super::combat::moved_said(
                world,
                citizen,
                &format!(
                    "You are in {rname}: the {kind} shoved you {way}, and that fight is over."
                ),
            );
            Ok((
                Some(format!(
                    "The {kind} shoves you {way}, and the door does the rest. You are in {rname}, and the fight is over.{door}"
                )),
                true,
            ))
        }
        Trick::Numb => {
            if !super::combat::trick_lands(world, creature, citizen, ONE_IN) {
                return Ok((None, false));
            }
            let until = world.now().0 + NUMB_MS;
            world
                .record(
                    Actor::Driver,
                    StoreEvent::FieldSet {
                        id: citizen,
                        component: super::BODY.into(),
                        field: "numb_until".into(),
                        value: json!(until),
                    },
                )
                .map_err(|e| e.to_string())?;
            let _ = world.note(
                Actor::Driver,
                TRICK,
                json!({"trick": "numb", "creature": creature.0, "kind": kind, "citizen": actor, "until": until}),
            );
            Ok((Some(format!("The {kind}'s bite leaves your arm asleep: your strikes do half for a little while.")), false))
        }
        Trick::Leech => {
            if !super::combat::trick_lands(world, creature, citizen, ONE_IN) {
                return Ok((None, false));
            }
            let bite = plain_num(world, creature, CREATURE, "attack").unwrap_or(1.0);
            let max = plain_num(world, creature, CREATURE, "max_hp").unwrap_or(1.0);
            let hp = plain_num(world, creature, CREATURE, "hp").unwrap_or(0.0);
            // Watch 34: a bookworm that had come apart was said to mend, "0 to 2 of 9".
            if hp <= 0.0 {
                return Ok((None, false));
            }
            // D172 a (David, 12-16): it does not mend on a turn it was struck. (A
            // longsight: "mends by what it took… no way to win".)
            if super::combat::struck_this_turn(world, citizen, creature) {
                return Ok((
                    Some(format!("The {kind} would mend by that bite, and your blow this turn stops it: struck, it does not mend.")),
                    false,
                ));
            }
            let mended = (hp + bite).min(max);
            // (And one already whole was said to mend "9 to 9 of 9".)
            if mended - hp < 0.5 {
                return Ok((None, false));
            }
            super::combat::set_creature_hp(world, creature, mended)?;
            let _ = world.note(
                Actor::Driver,
                TRICK,
                json!({"trick": "leech", "creature": creature.0, "kind": kind, "citizen": actor, "mended": mended - hp}),
            );
            Ok((Some(format!("The {kind} is the better for the bite: it mends by what it took, and stands at {mended:.0} of {max:.0} now.")), false))
        }
        Trick::Bleed => {
            if !super::combat::trick_lands(world, creature, citizen, ONE_IN) {
                return Ok((None, false));
            }
            // A bandage carried takes the bite: spent, and the bleeding never starts.
            if let Some(bandage) = super::craft::carries(world, citizen, "bandage") {
                super::craft::spend(
                    world,
                    actor,
                    bandage,
                    &format!("Took a {kind}'s bite as it landed"),
                )
                .map_err(|e| e.to_string())?;
                let _ = world.note(
                    Actor::Driver,
                    TRICK,
                    json!({"trick": "bleed", "creature": creature.0, "kind": kind, "citizen": actor, "bandaged": true}),
                );
                return Ok((
                    Some(format!(
                        "The {kind}'s bite would not close; your bandage takes it, and is spent."
                    )),
                    false,
                ));
            }
            let until = world.now().0 + super::combat::BLEED_MS;
            world
                .record(
                    Actor::Driver,
                    StoreEvent::FieldSet {
                        id: citizen,
                        component: super::BODY.into(),
                        field: "bleed_until".into(),
                        value: json!(until),
                    },
                )
                .map_err(|e| e.to_string())?;
            super::combat::recurve_mending(world, citizen).map_err(|e| e.to_string())?;
            let citizen_id = citizen.0;
            let _ = world.cancel(super::combat::JOB_STAUNCH, |p| p["citizen"] == citizen_id);
            world.schedule_once(
                super::combat::JOB_STAUNCH,
                foxing_time::Timestamp(until),
                json!({"citizen": citizen.0, "actor": actor}),
                |p| p["citizen"] == citizen_id,
            )?;
            let _ = world.note(
                Actor::Driver,
                TRICK,
                json!({"trick": "bleed", "creature": creature.0, "kind": kind, "citizen": actor, "until": until}),
            );
            Ok((
                Some(format!(
                    "The {kind}'s bite will not close: nothing mends for {}, or until you have stood out of its reach for two of its turns running (a `step away`, twice).",
                    super::combat::human(super::combat::BLEED_MS)
                )),
                false,
            ))
        }
        Trick::Maw => {
            if !super::combat::trick_lands(world, creature, citizen, ONE_IN) {
                return Ok((None, false));
            }
            // A second bite in the same breath; it stops short of the kill, so you remember.
            let bite = plain_num(world, creature, CREATURE, "attack").unwrap_or(1.0);
            let before = super::combat::hp(world, citizen);
            let after = (before - bite).max(1.0);
            if before - after < 0.5 {
                return Ok((None, false));
            }
            super::combat::commit_hp(world, citizen, after).map_err(|e| e.to_string())?;
            let _ = world.note(
                Actor::Driver,
                TRICK,
                json!({"trick": "maw", "creature": creature.0, "kind": kind, "citizen": actor, "bite": before - after}),
            );
            Ok((Some(format!("And again, before you can step back: {:.0} \u{2192} {:.0}. It stops there, on purpose.", before.ceil(), after.ceil())), false))
        }
    }
}

pub fn register(world: &mut World) {
    world.on_job(
        JOB_VENOM,
        Box::new(|w: &mut World, job| {
            let citizen = EntityId(job.payload["citizen"].as_u64().unwrap_or(0));
            let actor = job.payload["actor"].as_str().unwrap_or("").to_string();
            let left = job.payload["left"].as_i64().unwrap_or(0);
            if w.store.entity(citizen).is_none() || left <= 0 {
                return Ok(());
            }
            let Some(f) = super::find_citizen(w, &actor) else {
                return Ok(());
            };
            // D169 b (Watch 124, two seats: "The venom works: 2" at a bare `step`
            // and at a wait, four times, in a fight where nothing lands between a
            // name's lines): while a fight is on the venom waits with everything
            // else, and works when the fight is over.
            if super::combat::by_turns(w, &actor) && super::combat::engaged_with(w, citizen).is_some() {
                let due = w.now().plus(foxing_time::Duration::seconds(VENOM_EVERY_S));
                w.schedule_once(
                    JOB_VENOM,
                    due,
                    json!({"citizen": citizen.0, "actor": actor, "left": left, "creature": job.payload["creature"]}),
                    |p| p["citizen"] == citizen.0,
                )?;
                return Ok(());
            }
            let after = super::combat::hp(w, citizen) - VENOM_DAMAGE;
            super::combat::commit_hp(w, citizen, after).map_err(|e| e.to_string())?;
            if after <= 0.0 {
                // The one whose venom it was keeps what you lost, if it still stands.
                let biter = job.payload["creature"].as_u64().map(EntityId).filter(|c| w.store.entity(*c).is_some());
                let d = super::combat::die(w, &actor, &f, biter).map_err(|e| e.to_string())?;
                // (Watch 40: "what the lamprey started", of an erratum's touch.)
                let whose = biter.and_then(|c| super::plain_str(w, c, super::CREATURE, "name")).unwrap_or("bite").to_string();
                super::combat::narrate(w, &actor, format!("The venom finishes what the {whose} started. You go down.{}", d.said()));
                return Ok(());
            }
            super::combat::narrate(
                w,
                &actor,
                format!(
                    "The venom works: {VENOM_DAMAGE:.0}, {:.0} \u{2192} {:.0} of {:.0}.{}",
                    (after + VENOM_DAMAGE).ceil(),
                    after.ceil(),
                    super::combat::max_hp(w, citizen),
                    if left == 1 {
                        " It is out of you now.".to_string()
                    } else {
                        format!(" {} more tick{} to come, {VENOM_EVERY_S} s apart.", left - 1, if left == 2 { "" } else { "s" })
                    }
                ),
            );
            if left > 1 {
                let due = w.now().plus(foxing_time::Duration::seconds(VENOM_EVERY_S));
                w.schedule_once(
                    JOB_VENOM,
                    due,
                    json!({"citizen": citizen.0, "actor": actor, "left": left - 1, "creature": job.payload["creature"]}),
                    |p| p["citizen"] == citizen.0,
                )?;
            }
            Ok(())
        }),
    );
}
