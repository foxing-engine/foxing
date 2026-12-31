//! The Disremembered text slice: four rooms, creatures that fight back, chunks that decay, a
//! window and a palace per citizen, PTO, and a world freeze. Everything here is a
//! *module* in the architecture's sense: it registers schemas and commands and records
//! events; the driver knows none of these words. When the WASM module runtime exists this
//! directory becomes the first module.
//!
//! The rule the slice is built around: your level is the sum of what has not faded, your
//! attack follows your level, and the fights you almost lost last longest.

pub mod age;
pub mod almanac;
pub mod antics;
pub mod ask;
pub mod asks;
pub mod atlas;
pub mod audience;
pub mod bard;
pub mod bindery;
pub mod board;
pub mod branch;
pub mod building;
pub mod called;
pub mod calling;
pub mod cloak;
pub mod coach;
pub(crate) mod combat;
pub mod company;
pub mod conclave;
pub mod court;
pub mod courthouse;
pub mod craft;
pub mod daynight;
pub mod death;
pub mod docent;
pub mod door;
pub mod economy;
pub mod errand;
pub mod exchange;
pub mod exergue;
pub mod facts;
pub mod figure;
pub mod footprint;
pub mod grammar;
pub mod grid;
pub mod hunter;
mod identity;
pub mod kept;
pub mod kindle;
pub mod ladder;
pub mod lately;
pub mod lean;
pub mod letterform;
pub mod letters;
pub mod life;
pub mod lore;
pub mod meaning;
pub mod memory;
pub mod mind;
pub mod moderation;
pub mod morphos;
pub mod namery;
pub mod news;
pub mod nightkeep;
pub mod notes;
pub mod nouns;
pub mod pairs;
pub mod past;
pub mod pilots;
pub mod places;
pub mod post;
pub mod presence;
pub mod preview;
pub mod reading;
pub mod repertoire;
pub mod rooms;
pub mod secret;
pub mod session;
pub mod shop;
pub mod short;
pub mod slips;
pub mod speech;
pub mod stacks;
pub mod starfish;
pub mod system;
pub mod tales;
pub mod talk;
pub mod tending;
pub mod tide;
pub mod tomorrow;
pub mod trail;
pub mod travelers;
pub mod tutorial;
pub mod under;
pub mod vellum;
pub mod voiced;
pub mod wanted;
pub mod weather;

use crate::world::World;
use foxing_log::Actor;
use foxing_registry::{CallContext, CommandError};
use foxing_store::{
    ClockId, ComponentSchema, EntityId, Field, FieldKind, RelationKind, StoreEvent, Visibility,
};
use foxing_time::{Bounds, Curve, Duration, TimedValue};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub use combat::{gate_round, DIED, NARRATIVE};
pub use identity::LoginError;

/// Decay curves for the slice. Half-lives are short so decay is visible in a session;
/// `FOXING_ACTIVE_HALF_LIFE_SECONDS` overrides the active one.
#[derive(Clone)]
pub struct Curves {
    pub active_half_life: Duration,
    /// D135 b: how long a new memory fades at half speed in its earner's window.
    /// An hour; nothing in a test world whose memories halve in seconds.
    pub slow_first: Duration,
}

impl Curves {
    pub fn from_env() -> Self {
        let secs: i64 = crate::env::var("FOXING_ACTIVE_HALF_LIFE_SECONDS")
            .and_then(|s| s.parse().ok())
            .unwrap_or(3600);
        Curves::with_half_life(Duration::seconds(secs))
    }

    pub fn with_half_life(active_half_life: Duration) -> Self {
        Curves {
            active_half_life,
            slow_first: Duration(memory::SLOW_FOR_MS),
        }
    }

    /// The same curves with no slow first hour (the tests' world, where a half-life
    /// is ten seconds and an hour of leniency would be every memory's whole life).
    #[cfg(test)]
    pub fn without_slow_hour(mut self) -> Self {
        self.slow_first = Duration(0);
        self
    }

    /// How much longer a chunk lasts for its vividity: half the base at 0, 3x at 1.
    /// D17: a safe kill's chunk halves inside an hour (about twenty minutes at the
    /// world's usual rate), so the fade is felt in a visit; a vivid one keeps the
    /// hours it had, so the near-loss is the thing that lasts.
    pub fn stretch(vividity: f64) -> f64 {
        0.5 + 2.5 * vividity.clamp(0.0, 1.0)
    }

    /// The active window's curve for a chunk of this vividity.
    pub fn active(&self, vividity: f64) -> Curve {
        Curve::Exponential {
            half_life: Duration((self.active_half_life.0 as f64 * Self::stretch(vividity)) as i64),
        }
    }

    /// The palace curve: strong early fade, long tail; about 5x the active half-life to
    /// halve, stretched the same way.
    pub fn palace(&self, vividity: f64) -> Curve {
        Curve::PowerLaw {
            scale: Duration(
                (self.active_half_life.0 as f64 * 5.0 * Self::stretch(vividity)) as i64,
            ),
            exponent: 1.0,
        }
    }
}

pub const CHUNK: &str = "disremembered.chunk";
pub const ROOM: &str = "disremembered.room";
pub const EXITS: &str = "disremembered.exits";
pub const SPAWN: &str = "disremembered.spawn";
pub const CITIZEN: &str = "disremembered.citizen";
pub const ACCOUNT: &str = "disremembered.account";
pub const BODY: &str = "disremembered.body";
pub const CREATURE: &str = "disremembered.creature";
/// How a thing looks. Presentation is a component like any other, so the driver never
/// knows what a sprite is and a text client never has to see one.
pub const SPRITE: &str = "disremembered.sprite";

/// A citizen's hit points at full health, at the least: the level adds to them
/// (`combat::body_for_level`).
pub const MAX_HP: f64 = 30.0;
/// Hit points regained per second of the citizen's active time.
/// Mending, when nothing is biting you: whole again from nothing in ten minutes
/// (it was twelve and a half), at this rate for thirty points and in proportion for
/// a larger body (`combat::MEND_WHOLE_S`). It was six a minute, which paid back most of a wisp's bites as they
/// landed; and it stops altogether while you are in a fight, or bleeding.
/// (D56, 11-21: whole in five minutes, not ten.)
pub const HP_PER_SECOND: f64 = 0.1;

/// The relations a client may follow. Declared beside the schemas so the registry
/// describes shapes, relations and commands from one place.
pub fn relations() -> Vec<(&'static str, &'static str, RelationKind)> {
    vec![
        (
            "contents",
            "What is inside: citizens and creatures in a room, chunks in a window or palace.",
            RelationKind::Children { kinds: vec![] },
        ),
        (
            "in",
            "The container: a citizen's room, a chunk's window or palace.",
            RelationKind::Parent,
        ),
        (
            "exits",
            "The rooms an exit leads to; each carries `via`, the exit name.",
            RelationKind::Field {
                component: EXITS.into(),
                field: "exits".into(),
            },
        ),
    ]
}

/// The named roots an observation may start from, for a client that builds queries:
/// each with what its argument is, if it takes one, and where a client can list the
/// values (`room` takes a room key; `window` and `palace` take a citizen's name).
pub fn roots() -> Value {
    // D155 a: `forms` are the literal values `root` takes, to copy as written; a
    // word in angle brackets is to be replaced (Watch 114, the gate: `{"window":
    // "dave"}` copied as written is an unknown root, there being no dave).
    json!([
        {"name": "self", "description": "You: the citizen.", "forms": ["self"]},
        {"name": "here", "description": "The room you stand in.", "forms": ["here"]},
        {"name": "window", "description": "Your active window of chunks, or another citizen's: you still see only what is yours to see.", "arg": "citizen", "optional": true, "forms": ["window", {"window": "<a citizen's name>"}]},
        {"name": "palace", "description": "Your Memory Palace, or another citizen's.", "arg": "citizen", "optional": true, "forms": ["palace", {"palace": "<a citizen's name>"}]},
        {"name": "room", "description": "A room, by key.", "arg": "room key", "values": {"kind": "room", "component": ROOM, "field": "key"}, "forms": [{"room": "threshold"}]},
        {"name": "entity", "description": "Any entity, by id.", "arg": "id", "forms": [{"entity": 12}, 12]}
    ])
}

/// How to read what the schema does not say by itself. Served with it.
pub fn schema_notes() -> Vec<&'static str> {
    vec![
        "A creature's disremembered.creature.name is its kind (wisp, hollow, ragpicker). A creature that has been remembered to 60 also carries disremembered.mind, whose name is its given name and whose tier is at least 1; it answers to tell and story, knows its keepers, and is written as 'Lute the wisp'. A creature with no mind component, or a mind with no name, is unnamed: fair game, and deaf.",
        "A room with an owner was dug by a citizen; its memory field fades on half_life_ms and is 1 again when someone visits. The seed rooms have no owner and no memory field, and never fade.",
        "A chunk's value is a timed field: read it now and it is smaller than a moment ago. The chunks command states the rate.",
        // D148 a (David, 12-14).
        "The `room` root's values are every room's key, dug rooms among them: a dug room's key is made from its name (its first three words, lowercased, joined by hyphens) and its entity id, so it is stable and unique, and it is not the word on the door it was dug behind. A dug room has an owner; a seed room has none.",
        "An operator's acts are in the public record under the name the admin call gave, like any citizen's: the log does not hide who razed a room or banished a name.",
        "A named creature with disremembered.errand wants something: story (a story whose words touch it, worth double) and/or word (carry it to the creature named in word_to, by travel and tell; look gives the route). The two parts are independent. A done part is a public disremembered.errand_done, it clears, and the creature knows who did it.",
        "A creature with disremembered.creature.parents was born of a chain: two named creatures whose words were carried both ways by one visitor (born_of). Its kind is a hybrid of theirs; mutation, when set, says what is strange about it. It is born unnamed, holding the carried word, knowing its carrier and parents; fed to 60 it takes the name it was dealt at birth. The birth is a public disremembered.born.",
        "The map is the graph of exits; `map` lays it out on a grid from the Threshold (north up, east right, up and down floors) and returns only what you remember: the room you stand in and its exits in full, every room you have stood in at how well you remember it (disremembered.atlas.seen, yours alone; it halves every few hours), nothing you have forgotten.",
        "A thing (kind item, disremembered.item) is a material a creature left behind when it came apart (one in three do; take it) or something made of materials and a memory (craft, from recipes). A citizen's things are in their satchel (kind satchel, a child of the citizen); things lying in a room are the room's children. Things fade on the palace curve and are forgotten below five percent. A made thing works while carried: a lantern keeps the map in your memory twice as long; a moth charm makes your next fight's memory more vivid, once.",
        "The world's rates are on its one disremembered.economy entity (kind economy): scales around 1.0 on what a creature is worth, what a story pays, how fast new memory fades, how long a room takes to refill, how often a creature leaves something, and what a recipe's memory costs. Once an hour the Clocktower strikes (a public disremembered.clocktower): it reads the world and moves rates toward the band it keeps on what the hour earned (the median XP earned in the last hour among the names about for it), by a step that grows with the gap, and says so in prose; each strike records the figures it went by; time gives the figures, GET /v0/economy the dashboard.",
        "The Conclave is the legislature: its statutes are on the one disremembered.conclave entity (kind conclave), numbers memory moves under: gift_allowance (XP a name may give in a day) and gift_tax (what a gift over it keeps of its half-life), hoard_share (the share of all held memory above which a name is a hoard) and hoard_tax (how much faster a hoard's new memory thins, by how far over), shelf_limit (what may sit on one shelf). The hoards are named at each strike (hoards: {name: share}). A statute changes by enactment, a public disremembered.statute said in prose; the Conclave sits once a day (disremembered.conclave_sat). statutes reads the book; GET /v0/conclave serves it.",
        "Every ten minutes the world counts itself: a public disremembered.census with every kept name's holding. The board's first column, held_24h, is a name's holding averaged over the day's census, and the board is sorted by it.",
        "A citizen's disremembered.presence says whether they are here (acting within the last ten minutes) or a trace the room still remembers; gone_at is when they went quiet. A room's contents relation returns traced citizens too, with the room as parent, while look lists them as remembered: select disremembered.presence here to tell the two apart, or put \"present\": true on the relation ({\"contents\": {\"present\": true}}) to be given only what is here now (false gives only the traces). Thirty days after gone_at the world forgets the citizen (a disremembered.forgotten event) and the name is free.",
    ]
}

/// A store registry with the slice's schemas and relations.
pub fn registry() -> foxing_store::Registry {
    let mut r = foxing_store::Registry::new();
    for s in schemas() {
        r.register(s);
    }
    for (name, description, kind) in relations() {
        r.register_relation(name, description, kind);
    }
    r
}

pub fn schemas() -> Vec<ComponentSchema> {
    vec![
        ComponentSchema::new(CHUNK, 1)
            .field("value", FieldKind::Timed, Visibility::Owner)
            .field("size", FieldKind::Plain, Visibility::Owner)
            .field("vividity", FieldKind::Plain, Visibility::Owner)
            // R240: the kind a memory was taken from in a fight ("mothwing"), when
            // its source is the creature's own ("Kennoch's story of…").
            .field("fought", FieldKind::Plain, Visibility::Owner)
            // D42 b: kept by a creature at home in a room its feeder dug, and
            // fading at half the pace while it is (`mind::settle_homes`).
            .field("slow", FieldKind::Plain, Visibility::Public)
            // D135 b: a memory fades at half speed for its first hour in the window
            // of the name that earned it: until when, and the halving it has after.
            .field("slow_until", FieldKind::Plain, Visibility::Owner)
            .field("half_ms", FieldKind::Plain, Visibility::Owner)
            // D44: the arm of a starfish a memory taken in a fall went into.
            .field("arm", FieldKind::Plain, Visibility::Public)
            .field("source", FieldKind::Plain, Visibility::Public)
            .field("tier", FieldKind::Plain, Visibility::Public)
            // What a taxed gift keeps of its half-life, when it was taxed.
            .field("taxed", FieldKind::Plain, Visibility::Owner)
            // Where it was earned: "passing" when a passing name earned it. The mark
            // travels with the chunk through every hand it passes.
            .field("provenance", FieldKind::Plain, Visibility::Public)
            // C19: in the bearer's keeping at the end of the Vellum Way (does not fade).
            .field("borne", FieldKind::Plain, Visibility::Public)
            // A door only the holder can take: `{from, exit, to}` (Morphos's third rung).
            .field("door", FieldKind::Plain, Visibility::Owner),
        ComponentSchema::new(ROOM, 2)
            .field("key", FieldKind::Plain, Visibility::Public)
            // C17: the jar by the Souvenir Shop's door ({worth, from}).
            .field("jar", FieldKind::Plain, Visibility::Public)
            // C5: which of the year's turns have been rung, on the Threshold.
            .field("turns_said", FieldKind::Plain, Visibility::Public)
            // C19: what the bearer keeps, on the Flyleaf ({name: chunk id}).
            .field("borne", FieldKind::Plain, Visibility::Public)
            // C11: the Visitors' Book of the Kept House ({month, right, wrong}).
            .field("book", FieldKind::Plain, Visibility::Public)
            // The last dozen names through, with when: the chalk tally and the bench.
            .field("came_through", FieldKind::Plain, Visibility::Public)
            // C13: on the carriage, the train's last stirring that anyone saw.
            .field("train", FieldKind::Plain, Visibility::Public)
            // D89 c: a line set in the room's text with a composing stick ({by, text, face, at}).
            .field("typeset", FieldKind::Plain, Visibility::Public)
            // D85 a: who left this room in the last day, and how ([{who, how, at}]).
            .field("remembers", FieldKind::Plain, Visibility::Public)
            // D84 b: notes left on a dug room's floor ([{by, text, at}]).
            .field("notes", FieldKind::Plain, Visibility::Public)
            .field("name", FieldKind::Plain, Visibility::Public)
            .field("description", FieldKind::Plain, Visibility::Public)
            // A dug room's own memory of itself: 1 when visited, fading on the half-life
            // of the chunk that paid for it. Seed rooms have none and never fade.
            .field("memory", FieldKind::Timed, Visibility::Public)
            .field("half_life_ms", FieldKind::Plain, Visibility::Public)
            // Who else may describe and name it: citizen name to an expiry (ms) or null.
            .field("permits", FieldKind::Plain, Visibility::Owner)
            // A word on the door (`ward`): the owner's to see.
            .field("ward", FieldKind::Plain, Visibility::Owner)
            // Who may only add to it (a guest book), same shape.
            .field("welcomes", FieldKind::Plain, Visibility::Owner)
            // The room it was dug from, and what memory paid for it.
            .field("origin", FieldKind::Plain, Visibility::Public)
            .field("dug_with", FieldKind::Plain, Visibility::Public)
            // R190: what a room had faded to when a visit last renewed it: {at, memory}.
            .field("was", FieldKind::Plain, Visibility::Public)
            // L3: a dug room's standing (0 Bare to 3 Cherished), written on the wander
            // clock for the page to draw; the porter's last day; who was paid a visit.
            .field("tend", FieldKind::Plain, Visibility::Public)
            .field("portered", FieldKind::Plain, Visibility::Public)
            .field("paid", FieldKind::Plain, Visibility::Public)
            // X18: the Ossuary's kept niches.
            .field("niches", FieldKind::Plain, Visibility::Public)
            // H19: when it was dug (ms), for the Mudroom's wall. Rooms dug before
            // 11-12 have none.
            .field("dug_at", FieldKind::Plain, Visibility::Public)
            // Who gave up a memory so this room would last: `[{by, with, half_life_ms}]`.
            .field("kept", FieldKind::Plain, Visibility::Public)
            // Sentences appended since the last binding, the hands that added them, and
            // the Bindery's last binding (`{at, by, model, before}`).
            .field("appends", FieldKind::Plain, Visibility::Public)
            .field("hands", FieldKind::Plain, Visibility::Public)
            // A room Morphos made: off the map, reached by a memory's door alone.
            .field("hidden", FieldKind::Plain, Visibility::Public)
            .field("bound", FieldKind::Plain, Visibility::Public),
        ComponentSchema::new(EXITS, 1).field("exits", FieldKind::Plain, Visibility::Public),
        // A creature that is remembered: its tier, its given name, who keeps it, and
        // whether a memory was just taken from it. Its level is its window's.
        // What a named creature wants: a story about something, or a word carried to
        // another named creature. look and the cloak say it in one line.
        // C7: the one want a player has left with it, beside the world's own.
        ComponentSchema::new(asks::ASK, 1)
            .field("kind", FieldKind::Plain, Visibility::Public)
            .field("by", FieldKind::Plain, Visibility::Public)
            // The line is said by `wants` and `look`, quoted and attributed; a word
            // to carry is the giver's to give (D30), so no query reads it.
            .field("line", FieldKind::Plain, Visibility::Admin)
            .field("keywords", FieldKind::Plain, Visibility::Admin)
            .field("to", FieldKind::Plain, Visibility::Public)
            .field("stake", FieldKind::Plain, Visibility::Public)
            .field("stake_at", FieldKind::Plain, Visibility::Public)
            .field("stake_hl_ms", FieldKind::Plain, Visibility::Public)
            .field("with", FieldKind::Plain, Visibility::Public)
            .field("at", FieldKind::Plain, Visibility::Public)
            .field("heard", FieldKind::Plain, Visibility::Public),
        ComponentSchema::new(errand::ERRAND, 2)
            .field("story", FieldKind::Plain, Visibility::Public)
            .field("keywords", FieldKind::Plain, Visibility::Public)
            .field("story_by", FieldKind::Plain, Visibility::Public)
            // David, 11-15 (D30): the word is the giver's to give. No query reads it;
            // `look` beside the giver, a `tell` to it and `wants` (once had) say it.
            .field("word", FieldKind::Plain, Visibility::Admin)
            .field("word_to", FieldKind::Plain, Visibility::Public)
            .field("word_by", FieldKind::Plain, Visibility::Public)
            .field("story_at", FieldKind::Plain, Visibility::Public)
            // When a want of the world's own turns (about four hours on, rolled).
            .field("story_until", FieldKind::Plain, Visibility::Public)
            .field("word_at", FieldKind::Plain, Visibility::Public)
            // D30: the names that have the word from the giver itself.
            .field("word_heard", FieldKind::Plain, Visibility::Public)
            .field("story_prev", FieldKind::Plain, Visibility::Public)
            .field("prev_keywords", FieldKind::Plain, Visibility::Public)
            .field("prev_at", FieldKind::Plain, Visibility::Public)
            // Every want answered within the grace: {story, keywords, at}, oldest first.
            .field("prevs", FieldKind::Plain, Visibility::Public)
            // Version 1's fields, kept so the log replays: a schema that drops a field
            // refuses its own history, and the deploy rolled back on the first boot.
            .field("kind", FieldKind::Plain, Visibility::Public)
            .field("want", FieldKind::Plain, Visibility::Public)
            .field("to", FieldKind::Plain, Visibility::Public)
            .field("set_by", FieldKind::Plain, Visibility::Public),
        // A citizen's memory of the map: room id to when they last stood in it.
        ComponentSchema::new(atlas::ATLAS, 1)
            .field("seen", FieldKind::Plain, Visibility::Owner)
            .field("left", FieldKind::Plain, Visibility::Owner)
            .field("codes", FieldKind::Plain, Visibility::Owner),
        // A citizen's standing trade offers: `{to, mine, theirs, at}`.
        ComponentSchema::new(craft::OFFERS_COMPONENT, 1).field(
            "offers",
            FieldKind::Plain,
            Visibility::Owner,
        ),
        // Recipes kept names wrote, on the world's `recipes` entity.
        ComponentSchema::new(craft::RECIPES_COMPONENT, 1).field(
            "added",
            FieldKind::Plain,
            Visibility::Public,
        ),
        // A thing: a material a creature left, or something made of materials and a
        // memory. It fades on the palace curve; made_by and made_of are its record.
        ComponentSchema::new(craft::ITEM, 1)
            .field("name", FieldKind::Plain, Visibility::Public)
            .field("kind", FieldKind::Plain, Visibility::Public)
            .field("origin", FieldKind::Plain, Visibility::Public)
            .field("made_by", FieldKind::Plain, Visibility::Public)
            .field("made_of", FieldKind::Plain, Visibility::Public)
            .field("uses", FieldKind::Plain, Visibility::Public)
            // C17: the ticket the Souvenir Shop wrote on it, and who it had it off.
            .field("ticket", FieldKind::Plain, Visibility::Public)
            .field("sold_by", FieldKind::Plain, Visibility::Public)
            .field("pilot", FieldKind::Plain, Visibility::Public)
            .field("memory", FieldKind::Timed, Visibility::Public)
            // A fixture stands in its room; a shaped thing has a given name, a text,
            // what it holds (memory remembered into it), and who kept it; the
            // world's own open books take any hand.
            .field("fixed", FieldKind::Plain, Visibility::Public)
            .field("tied_to", FieldKind::Plain, Visibility::Public)
            .field("given_name", FieldKind::Plain, Visibility::Public)
            .field("text", FieldKind::Plain, Visibility::Public)
            .field("held", FieldKind::Timed, Visibility::Public)
            .field("kept", FieldKind::Plain, Visibility::Public)
            .field("open", FieldKind::Plain, Visibility::Public)
            .field("bound", FieldKind::Plain, Visibility::Public)
            // A thing with a past (past.rs): its tier, the record of its life and
            // the passage the Bindery writes from it; a tier-3 thing's desire, which
            // it says without words, is its own (hidden).
            .field("tier", FieldKind::Plain, Visibility::Public)
            .field("effect", FieldKind::Plain, Visibility::Public)
            .field("past", FieldKind::Plain, Visibility::Public)
            .field("past_folded", FieldKind::Plain, Visibility::Public)
            .field("past_text", FieldKind::Plain, Visibility::Public)
            .field("past_wanted", FieldKind::Plain, Visibility::Public)
            // C6: when a commonplace book last wrote a line of its own accord.
            .field("wrote_at", FieldKind::Plain, Visibility::Public)
            .field("past_written", FieldKind::Plain, Visibility::Public)
            .field("desire", FieldKind::Plain, Visibility::Owner)
            .field("desire_met_at", FieldKind::Plain, Visibility::Owner),
        // The world's rates, which the Clocktower moves a step at a time: scales
        // around 1.0 on what a creature is worth, what a story pays, how fast new
        // memory fades, how long a room takes to refill, how often a creature leaves
        // something, and what a recipe's memory costs.
        ComponentSchema::new(economy::ECONOMY, 1)
            .field("worth", FieldKind::Plain, Visibility::Public)
            .field("pay", FieldKind::Plain, Visibility::Public)
            .field("half_life", FieldKind::Plain, Visibility::Public)
            .field("respawn", FieldKind::Plain, Visibility::Public)
            .field("drop", FieldKind::Plain, Visibility::Public)
            .field("price", FieldKind::Plain, Visibility::Public)
            // How fast the creatures mend their wounds.
            .field("mend", FieldKind::Plain, Visibility::Public)
            .field("struck_at", FieldKind::Plain, Visibility::Public)
            .field("strikes", FieldKind::Plain, Visibility::Public),
        // X6: the Court of Lethe's Docket: its cases and rulings, and the next number.
        ComponentSchema::new(court::COURT, 1)
            .field("cases", FieldKind::Plain, Visibility::Public)
            .field("calm", FieldKind::Plain, Visibility::Public)
            .field("next", FieldKind::Plain, Visibility::Public),
        // The Conclave's book: the statutes memory moves under, the hoards as of
        // the last strike, and when it last sat.
        ComponentSchema::new(conclave::CONCLAVE, 1)
            .field("statutes", FieldKind::Plain, Visibility::Public)
            .field("hoards", FieldKind::Plain, Visibility::Public)
            .field("sat_at", FieldKind::Plain, Visibility::Public)
            .field("sittings", FieldKind::Plain, Visibility::Public)
            .field("petitions", FieldKind::Plain, Visibility::Public)
            .field("resolutions", FieldKind::Plain, Visibility::Public)
            // D81 b: brass plates on rooms the Conclave has noticed.
            .field("plates", FieldKind::Plain, Visibility::Public)
            .field("minutes", FieldKind::Plain, Visibility::Public)
            .field("decided", FieldKind::Plain, Visibility::Public)
            .field("last_ticket", FieldKind::Plain, Visibility::Public)
            // Who attended since the last sitting: read at midnight, standing in
            // the divisions between.
            .field("attendance", FieldKind::Plain, Visibility::Public),
        ComponentSchema::new(mind::MIND, 1)
            .field("tier", FieldKind::Plain, Visibility::Public)
            .field("name", FieldKind::Plain, Visibility::Public)
            .field("kept", FieldKind::Plain, Visibility::Public)
            // R250: every name it has kept something of or heard a story from.
            .field("knew", FieldKind::Plain, Visibility::Public)
            // X16: the stories it keeps to tell, and when it last told one.
            .field("tales", FieldKind::Plain, Visibility::Public)
            .field("tale_told_at", FieldKind::Plain, Visibility::Public)
            // X18: when it was first named, when it said it was old, time bought
            // for it, and whose heir it is ({name, niche}).
            .field("named_since", FieldKind::Plain, Visibility::Public)
            .field("old_since", FieldKind::Plain, Visibility::Public)
            .field("life_bought", FieldKind::Plain, Visibility::Public)
            // The fourth level: the calling in hand, when the desk was asked to
            // choose one, when the last ended and how, how many it has done, and
            // the den it dug.
            // D88 b: a resident's waiting words and whom it knows ({pending, familiar, seq}).
            .field("voiced", FieldKind::Plain, Visibility::Public)
            // C11: which resident of the Kept House it is.
            .field("resident", FieldKind::Plain, Visibility::Public)
            .field("calling", FieldKind::Plain, Visibility::Public)
            .field("calling_asked", FieldKind::Plain, Visibility::Public)
            .field("calling_rested", FieldKind::Plain, Visibility::Public)
            .field("calling_done", FieldKind::Plain, Visibility::Public)
            .field("calling_last", FieldKind::Plain, Visibility::Public)
            .field("den", FieldKind::Plain, Visibility::Public)
            .field("life_extra_ms", FieldKind::Plain, Visibility::Public)
            .field("heir_of", FieldKind::Plain, Visibility::Public)
            .field("shaken_until", FieldKind::Plain, Visibility::Public)
            // A child's sealed name, opened when it earns a name (F22: sealed means
            // not on `observe` either).
            .field("heir_name", FieldKind::Plain, Visibility::Admin)
            // The name it had before it lost its tier: taken back when earned again.
            .field("former_name", FieldKind::Plain, Visibility::Public)
            .field("namer", FieldKind::Plain, Visibility::Public)
            // The Docent keeps it near the door (pilots.rs, D14).
            .field("pilot", FieldKind::Plain, Visibility::Public)
            // The word under the others (secret.rs): `{word, level, struck}`, the
            // operator's to see and nobody else's.
            .field("secret", FieldKind::Plain, Visibility::Admin),
        // The Docent: who it greeted this night, the questions on its record, its round.
        ComponentSchema::new(docent::DOCENT, 1)
            .field("name", FieldKind::Plain, Visibility::Public)
            .field("line", FieldKind::Plain, Visibility::Public)
            .field("greeted", FieldKind::Plain, Visibility::Admin)
            .field("asked", FieldKind::Plain, Visibility::Admin)
            .field("answered", FieldKind::Plain, Visibility::Public)
            .field("tidied", FieldKind::Plain, Visibility::Public)
            .field("seen", FieldKind::Plain, Visibility::Admin)
            .field("round", FieldKind::Plain, Visibility::Public)
            // The operator's answering name, which is not greeted as a visitor.
            .field("desk", FieldKind::Plain, Visibility::Admin)
            // D33: whether the second and third words are meanings, and the stories
            // being weighed against them (meaning.rs).
            .field("sense", FieldKind::Plain, Visibility::Admin)
            .field("places_from", FieldKind::Plain, Visibility::Admin)
            .field("weighing", FieldKind::Plain, Visibility::Admin)
            // D51 c: the stories being read against a want.
            .field("wanting", FieldKind::Plain, Visibility::Admin)
            // R367: two records the world keeps for longer than its near memory:
            // when the Purse was taken (it stays empty by them, a week), and whose
            // founts are made whole (the Archive's ledger, for good).
            .field("purse", FieldKind::Plain, Visibility::Public)
            // C4: the things for two, as they stand (a rope held, a key turned, the
            // gate open until, half a story down the well, the gatepost's book).
            // What names do, by the situation they stood in (coach.rs): counts by
            // band and district, with no name, room or word in them.
            .field("coach", FieldKind::Plain, Visibility::Public)
            .field("pairs", FieldKind::Plain, Visibility::Public)
            .field("founts", FieldKind::Plain, Visibility::Public)
            // The greeting book, stocked nightly: {first: [...], welcome: [...]}.
            .field("book", FieldKind::Plain, Visibility::Public),
        // Morphos: whether it stands, where, the riddle, who was asked, the ladders.
        ComponentSchema::new(morphos::MORPHOS, 1)
            .field("name", FieldKind::Plain, Visibility::Public)
            .field("line", FieldKind::Plain, Visibility::Public)
            .field("present", FieldKind::Plain, Visibility::Public)
            .field("room", FieldKind::Plain, Visibility::Public)
            .field("since", FieldKind::Plain, Visibility::Public)
            .field("until", FieldKind::Plain, Visibility::Public)
            .field("riddle", FieldKind::Plain, Visibility::Public)
            .field("visits", FieldKind::Plain, Visibility::Public)
            .field("asked", FieldKind::Plain, Visibility::Admin)
            .field("ladder", FieldKind::Plain, Visibility::Admin)
            .field("hidden", FieldKind::Plain, Visibility::Public),
        // The travelers: which one stands, where, and what each has done today.
        ComponentSchema::new(travelers::TRAVELER, 1)
            .field("name", FieldKind::Plain, Visibility::Public)
            .field("line", FieldKind::Plain, Visibility::Public)
            .field("kind", FieldKind::Plain, Visibility::Public)
            .field("present", FieldKind::Plain, Visibility::Public)
            .field("room", FieldKind::Plain, Visibility::Public)
            .field("since", FieldKind::Plain, Visibility::Public)
            .field("until", FieldKind::Plain, Visibility::Public)
            .field("visits", FieldKind::Plain, Visibility::Public)
            .field("cried", FieldKind::Plain, Visibility::Admin)
            .field("told", FieldKind::Plain, Visibility::Admin)
            .field("lines", FieldKind::Plain, Visibility::Public),
        // X14: the switch for day and night, and the last turn said.
        ComponentSchema::new(daynight::DAYNIGHT, 1)
            .field("on", FieldKind::Plain, Visibility::Public)
            .field("said", FieldKind::Plain, Visibility::Admin),
        // The Namery: the pool of names not yet dealt, what was drawn, the stockings.
        ComponentSchema::new(namery::NAMERY, 1)
            .field("pool", FieldKind::Plain, Visibility::Admin)
            .field("used", FieldKind::Plain, Visibility::Public)
            .field("stockings", FieldKind::Plain, Visibility::Public)
            .field("epitaphs", FieldKind::Plain, Visibility::Public),
        // Whether a citizen is here, and how well the room remembers them once gone.
        ComponentSchema::new(presence::PRESENCE, 1)
            .field("here", FieldKind::Plain, Visibility::Public)
            .field("trace", FieldKind::Timed, Visibility::Public)
            .field("gone_at", FieldKind::Plain, Visibility::Public)
            .field("last_act_at", FieldKind::Plain, Visibility::Owner)
            // Watch 51: how long a name was gone, until its first reply back says so.
            .field("back_after", FieldKind::Plain, Visibility::Owner)
            // D58 b: the level a name had when it last acted.
            .field("level_last", FieldKind::Plain, Visibility::Owner)
            // (Watch 108: a deploy six minutes before two names came back, and neither
            // was told it had been away: when a name last acted was kept only in the
            // process.) When it last acted, to the minute, kept across a restart.
            .field("seen_at", FieldKind::Plain, Visibility::Owner)
            // The door they last came by: session, terminal (a keyboard), http, gate, mcp.
            .field("door", FieldKind::Plain, Visibility::Public)
            // The log position up to which words left for them have been delivered.
            .field("heard_through", FieldKind::Plain, Visibility::Owner),
        ComponentSchema::new(SPAWN, 1)
            .field("creature", FieldKind::Plain, Visibility::Admin)
            .field("count", FieldKind::Plain, Visibility::Admin)
            .field("respawn_seconds", FieldKind::Plain, Visibility::Admin)
            .field("next_at", FieldKind::Plain, Visibility::Admin),
        ComponentSchema::new(CITIZEN, 1)
            .field("name", FieldKind::Plain, Visibility::Public)
            .field("origin", FieldKind::Plain, Visibility::Public)
            // A passing name: forgotten an hour after it goes quiet, keeping nothing.
            .field("passing", FieldKind::Plain, Visibility::Public)
            // A standing greeting: what this citizen says to whoever arrives where
            // they are, while they are here. Null when they have none.
            .field("greeting", FieldKind::Plain, Visibility::Public)
            // PTO: asked for (true until it begins or is cancelled), when the clock
            // stopped, and when each window was taken (the quota is on these).
            .field("pto", FieldKind::Plain, Visibility::Public)
            // When this name went down, lately: the night's falls halve the next one's cost.
            .field("falls", FieldKind::Plain, Visibility::Public)
            .field("falls_ever", FieldKind::Plain, Visibility::Public)
            // Who felled you, beside each fall: the night's stones carry their names.
            .field("falls_by", FieldKind::Plain, Visibility::Public)
            .field("pto_since", FieldKind::Plain, Visibility::Public)
            .field("pto_taken", FieldKind::Plain, Visibility::Public)
            // When the name was taken. A new name is not hunted for its first hour.
            .field("named_at", FieldKind::Plain, Visibility::Public)
            // C11: the door of the world this name wakes at (a room's key).
            .field("home", FieldKind::Plain, Visibility::Public)
            // C1: whether the Reading Bench has heard this name's one story.
            .field("bench", FieldKind::Plain, Visibility::Public)
            // The session: when this arrival began, the level then, the log's place.
            .field("session_at", FieldKind::Plain, Visibility::Owner)
            // L1: the doors this name has gone through `anyway`.
            .field("gates", FieldKind::Plain, Visibility::Owner)
            .field("plea_warned", FieldKind::Plain, Visibility::Owner)
            // L4: what a reader knows, and what a reader has done lately.
            .field("lore", FieldKind::Plain, Visibility::Owner)
            // The first hour: which road, which step, and the step as the page shows it.
            .field("tutorial", FieldKind::Plain, Visibility::Owner)
            // L2: what a teller has done lately, and what another name has put on
            // this one for an hour.
            .field("bard", FieldKind::Plain, Visibility::Owner)
            .field("epithet", FieldKind::Plain, Visibility::Public)
            .field("jest", FieldKind::Plain, Visibility::Public)
            .field("flyte", FieldKind::Plain, Visibility::Public)
            // L3: paid visits to tended rooms today: {day, n}.
            .field("visits", FieldKind::Plain, Visibility::Owner)
            .field("session_level", FieldKind::Plain, Visibility::Owner)
            .field("session_seq", FieldKind::Plain, Visibility::Owner)
            // R49: the session the drop rule was last said in full.
            .field("prev_session_at", FieldKind::Plain, Visibility::Owner)
            .field("prev_session_end", FieldKind::Plain, Visibility::Owner)
            .field("drop_rule_said", FieldKind::Plain, Visibility::Owner)
            // C9: when the burning book last paid this name.
            .field("burning_at", FieldKind::Plain, Visibility::Owner)
            .field("cap_rule_said", FieldKind::Plain, Visibility::Owner)
            // (Watch 103) the session a story's rules were last said in full.
            .field("story_rules_said", FieldKind::Plain, Visibility::Owner)
            .field("climb_said", FieldKind::Plain, Visibility::Owner)
            .field("body_said", FieldKind::Plain, Visibility::Owner)
            .field("door_asked", FieldKind::Plain, Visibility::Owner)
            // D177 b: how many things this name has told that paid (kept, and does
            // not fade), and the visit in which how a tale is paid was last said.
            // D177 c: marks cut on the wall of the Uncounted Deep (kept), and the
            // visit the last was cut in.
            .field("marks", FieldKind::Plain, Visibility::Public)
            .field("marked_at", FieldKind::Plain, Visibility::Owner)
            .field("tales", FieldKind::Plain, Visibility::Owner)
            .field("tale_said", FieldKind::Plain, Visibility::Owner)
            // Watch 145: how many it has told this visit, and the visit.
            .field("tales_visit", FieldKind::Plain, Visibility::Owner)
            .field("tales_visit_at", FieldKind::Plain, Visibility::Owner)
            // L2k: a teller's repertoire, and the last thing told that paid.
            .field("pieces", FieldKind::Plain, Visibility::Owner)
            .field("last_told", FieldKind::Plain, Visibility::Owner)
            // L2m: the last thing told that paid, where, and who has applauded it.
            .field("last_perf", FieldKind::Plain, Visibility::Public)
            // D177 a: the doors' errands this name has done, each by the visit
            // (`session_at`) it was done in.
            .field("ladder", FieldKind::Plain, Visibility::Owner)
            // L1i: the visit in which a fight's first line last said what the name
            // has at work that the grid can feel.
            .field("gear_said", FieldKind::Plain, Visibility::Owner)
            .field("piece_said", FieldKind::Plain, Visibility::Owner)
            // L1k: when this name last felled the keeper (ms): its own clock.
            .field("keeper_at", FieldKind::Plain, Visibility::Owner)
            .field("clock_grace", FieldKind::Plain, Visibility::Owner)
            // The first-hour fight rule, said whole once a session.
            .field("unhurried_said", FieldKind::Plain, Visibility::Owner)
            // The room whose page was last given, and when: a `look` there within
            // three minutes is said short.
            // C22: the figure a name chose to be drawn as.
            .field("figure", FieldKind::Plain, Visibility::Public)
            // C21: what is in each of the five places, and the newest thing this
            // name has been asked about; the day a reader's primer forgave a miss.
            .field("places", FieldKind::Plain, Visibility::Public)
            .field("places_seen", FieldKind::Plain, Visibility::Owner)
            .field("primer_day", FieldKind::Plain, Visibility::Owner)
            .field("paged_room", FieldKind::Plain, Visibility::Owner)
            .field("paged_at", FieldKind::Plain, Visibility::Owner)
            // D111 b: "on" when the name has asked for rooms said short.
            .field("brief", FieldKind::Plain, Visibility::Owner)
            // D129 a: a letter owed for a wanted story, the letter written, and when.
            .field("post_owed", FieldKind::Plain, Visibility::Owner)
            .field("post", FieldKind::Plain, Visibility::Owner)
            .field("post_at", FieldKind::Plain, Visibility::Owner)
            // H9: a district's door has said its line this session.
            .field("edge_mudroom", FieldKind::Plain, Visibility::Owner)
            .field("edge_fogbank", FieldKind::Plain, Visibility::Owner)
            .field("edge_lantern_row", FieldKind::Plain, Visibility::Owner)
            .field("edge_stairwell", FieldKind::Plain, Visibility::Owner)
            .field("edge_lower_stacks", FieldKind::Plain, Visibility::Owner)
            .field("edge_orchard", FieldKind::Plain, Visibility::Owner)
            .field("edge_escapement_stair", FieldKind::Plain, Visibility::Owner)
            .field("edge_exergue_stair", FieldKind::Plain, Visibility::Owner)
            .field("edge_trail_stile", FieldKind::Plain, Visibility::Owner)
            // C2. Every district's door needs its field here: a write to one the
            // schema does not know is refused on replay, and the world does not open.
            .field("edge_mezzanine", FieldKind::Plain, Visibility::Owner)
            .field("edge_wing_wrack", FieldKind::Plain, Visibility::Owner)
            .field("vivid_rule_said", FieldKind::Plain, Visibility::Owner)
            // D42: said once a session: that memories can be shelved, and why a
            // walkover fades in half an hour.
            // D39c: the named_at of the hour whose end was said to this name.
            .field("grace_said", FieldKind::Plain, Visibility::Owner)
            // When the leave ended by level (100) inside the first hour; for good.
            .field("grace_ended", FieldKind::Plain, Visibility::Owner)
            // D75 b: the room in which a new name reached level 100.
            .field("leave_reached_in", FieldKind::Plain, Visibility::Owner)
            // R272: when it was told that level 100 ends the leave (once).
            .field("leave_warned", FieldKind::Plain, Visibility::Owner)
            .field("spent", FieldKind::Plain, Visibility::Owner)
            .field("tattoo", FieldKind::Plain, Visibility::Public)
            // C10: the reference slips a name has answered today, and when it
            // last answered each wrongly.
            .field("slips", FieldKind::Plain, Visibility::Owner)
            // C20: the specimen sheets a name has read, and its wrong answers.
            .field("specimens", FieldKind::Plain, Visibility::Owner)
            // C13: the Branch Line: {ticket: day, clipped: day, warned}.
            .field("branch", FieldKind::Plain, Visibility::Owner)
            // D89 b: the day this name last read the Hellbox's sheet ({day}).
            .field("hellbox", FieldKind::Plain, Visibility::Owner)
            // D93 b: when the page said it had gone dark, and until when what hunts
            // leaves the name be for it.
            .field("away_at", FieldKind::Plain, Visibility::Owner)
            .field("away_until", FieldKind::Plain, Visibility::Owner)
            // D102 a: blows held for a moment after a login into a fight.
            .field("held_until", FieldKind::Plain, Visibility::Owner)
            .field("held_said", FieldKind::Plain, Visibility::Owner)
            .field("moved_said", FieldKind::Plain, Visibility::Owner)
            // What a name stepped back from in silence, for the page that was not
            // there to be told.
            .field("stepped_back", FieldKind::Plain, Visibility::Owner)
            // C6: the kinds this name has felled, for the book's "first of a kind".
            .field("felled_kinds", FieldKind::Plain, Visibility::Owner)
            // D79: the names this one has cotton in its ear for.
            .field("ignoring", FieldKind::Plain, Visibility::Owner)
            .field("shelve_said", FieldKind::Plain, Visibility::Owner)
            .field("faint_said", FieldKind::Plain, Visibility::Owner),
        ComponentSchema::new(ACCOUNT, 1).field(
            "passphrase_hash",
            FieldKind::Plain,
            Visibility::Admin,
        ),
        ComponentSchema::new(BODY, 1)
            .field("hp", FieldKind::Timed, Visibility::Public)
            .field("max_hp", FieldKind::Plain, Visibility::Public)
            .field("engaged", FieldKind::Plain, Visibility::Owner)
            // D125 c: the creature this name has swung at in the fight it is in,
            // so a fight's first blow is known for one (by a light it lands).
            .field("swung_at", FieldKind::Plain, Visibility::Owner)
            .field("book", FieldKind::Plain, Visibility::Owner)
            .field("kinds_felled", FieldKind::Plain, Visibility::Owner)
            // L1j: what a name does at a showing, said once (`stance`).
            .field("stance", FieldKind::Plain, Visibility::Owner)
            // A numbing bite: strikes do half until this (ms since the epoch).
            .field("numb_until", FieldKind::Plain, Visibility::Owner)
            // A bleeding bite: nothing mends until this (ms since the epoch).
            .field("bleed_until", FieldKind::Plain, Visibility::Owner)
            // What the creature you are fighting has done you in this fight:
            // `{creature, taken}`; the memory's vividity is its share of your blood.
            .field("fight", FieldKind::Plain, Visibility::Owner)
            // L1b: where the name stands in its room's grid, `{room, at, cover}`.
            .field("cell", FieldKind::Plain, Visibility::Public)
            // C2: the words told to a thing of the Reading Rooms this fight.
            .field("told", FieldKind::Plain, Visibility::Owner)
            // Woke at the Threshold at this time, shaken for this long: strikes land
            // less often until it passes.
            .field("woke_at", FieldKind::Plain, Visibility::Owner)
            .field("shaken_ms", FieldKind::Plain, Visibility::Owner)
            // L3: a glowworm's light, until when.
            .field("lit_until", FieldKind::Plain, Visibility::Owner),
        ComponentSchema::new(SPRITE, 2)
            .field("glyph", FieldKind::Plain, Visibility::Public)
            .field("tint", FieldKind::Plain, Visibility::Public)
            .field("atlas", FieldKind::Plain, Visibility::Public)
            .field("frame", FieldKind::Plain, Visibility::Public)
            // C21: the kinds a figure holds where they are seen, a word each.
            .field("held", FieldKind::Plain, Visibility::Public),
        ComponentSchema::new(CREATURE, 1)
            .field("name", FieldKind::Plain, Visibility::Public)
            // D85 c: the forgotten name whose revenant this is, and since when.
            .field("of", FieldKind::Plain, Visibility::Public)
            .field("of_at", FieldKind::Plain, Visibility::Public)
            .field("hp", FieldKind::Plain, Visibility::Public)
            .field("max_hp", FieldKind::Plain, Visibility::Public)
            // X5: the figure it was spawned with; max_hp and attack grow from it with
            // the creature's own level.
            .field("base_hp", FieldKind::Plain, Visibility::Public)
            // R107: what it holds (its level, rounded), kept with the body's figures.
            .field("holding", FieldKind::Plain, Visibility::Public)
            .field("attack", FieldKind::Plain, Visibility::Public)
            .field("xp", FieldKind::Plain, Visibility::Public)
            // Antics: when a stroller set out; a walker's place on its round.
            .field("stroll_at", FieldKind::Plain, Visibility::Public)
            .field("epithet", FieldKind::Plain, Visibility::Public)
            .field("follows", FieldKind::Plain, Visibility::Public)
            .field("route_i", FieldKind::Plain, Visibility::Public)
            .field("said_i", FieldKind::Plain, Visibility::Public)
            .field("moved_at", FieldKind::Plain, Visibility::Public)
            // D34: when a starfish's last arm was cut or grew; the next is twenty
            // minutes after.
            .field("arm_at", FieldKind::Plain, Visibility::Public)
            // D44: where a starfish's arms stand (how many, how much of the leading
            // one, the number of the bottom one); D43: who has struck a boss.
            .field("arms", FieldKind::Plain, Visibility::Public)
            .field("arm_fill", FieldKind::Plain, Visibility::Public)
            .field("arm_lo", FieldKind::Plain, Visibility::Public)
            .field("struck_by", FieldKind::Plain, Visibility::Public)
            // D60 b: what each name has taken off it since it was last whole.
            .field("dmg_by", FieldKind::Plain, Visibility::Public)
            // D145 b: the world's twofold: since when, whose blows and when, the call.
            .field("twofold", FieldKind::Plain, Visibility::Public)
            // D35: blows of its own still to land at half, from a stinging dart.
            .field("numbed", FieldKind::Plain, Visibility::Public)
            // L1b: where it stands in its room's grid, once a fight has stood it.
            .field("cell", FieldKind::Plain, Visibility::Public)
            // A hybrid's temperament and ambush line, and what it was born of; a seed
            // kind carries none of these and is read from its definition.
            .field("aggressive", FieldKind::Plain, Visibility::Public)
            .field("ambush", FieldKind::Plain, Visibility::Public)
            .field("parents", FieldKind::Plain, Visibility::Public)
            .field("born_of", FieldKind::Plain, Visibility::Public)
            .field("mutation", FieldKind::Plain, Visibility::Public)
            // A trick learned from felling someone: venom or the ray, where its kind had none.
            .field("learned", FieldKind::Plain, Visibility::Public)
            // The names it has felled.
            .field("felled", FieldKind::Plain, Visibility::Public)
            // Where a named creature mends: `{room, home, away, found_at}`.
            .field("succor", FieldKind::Plain, Visibility::Public)
            // When it was born; a newborn is not struck in its first hour.
            .field("born_at", FieldKind::Plain, Visibility::Public)
            // A named creature's business (life.rs): where it lives, whether it is in a
            // temper on a holiday, and which holiday decided that.
            .field("home", FieldKind::Plain, Visibility::Public)
            .field("furious", FieldKind::Plain, Visibility::Public)
            .field("temper_day", FieldKind::Plain, Visibility::Public),
    ]
}

fn account_scope(actor: &str) -> ClockId {
    ClockId(format!("account:{actor}"))
}

/// `base` scaled by a roll between `low` and `high`: the world's timings and
/// rewards vary around their figures, so nothing can be set a clock by. A respawn
/// is "about two minutes", a strike "every ten seconds or so", a wisp "worth about
/// fifteen"; an agent that farms on a cadence meets the world instead.
pub fn jitter(world: &mut World, base: f64, low: f64, high: f64) -> f64 {
    let t = world.roll(1000) as f64 / 999.0;
    base * (low + (high - low) * t)
}

/// PTO is absence. `pto` asks for it; the clock stops when the room disremembers
/// you (ten minutes after your last word), and runs again the moment you act. Two
/// windows in thirty days, each seven days at most, as the real rules say. A player
/// held a paused clock open for an afternoon and banked every chunk at full value,
/// then paused and resumed around every action when that was refused; a pause that
/// begins only in your absence and ends with your first word cannot be farmed.
pub const PTO_WINDOWS: usize = 2;
pub const PTO_QUOTA_MS: i64 = 30 * 86_400_000;
pub const PTO_MAX_MS: i64 = 7 * 86_400_000;

fn citizen_field(world: &World, citizen: EntityId, field: &str) -> Option<Value> {
    world
        .store
        .entity(citizen)
        .and_then(|e| e.components.get(CITIZEN))
        .and_then(|c| c.fields.get(field))
        .and_then(|f| match f {
            Field::Plain(v) if !v.is_null() => Some(v.clone()),
            _ => None,
        })
}

/// Whether the actor's clock is paused now.
pub fn on_pto(world: &World, actor: &str) -> bool {
    world
        .store
        .clock(&account_scope(actor))
        .is_some_and(|c| c.is_paused_at(world.now()))
}

/// The windows taken within the quota period.
pub fn pto_taken(world: &World, citizen: EntityId) -> Vec<i64> {
    let now = world.now().0;
    citizen_field(world, citizen, "pto_taken")
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(Value::as_i64)
        .filter(|&t| now - t < PTO_QUOTA_MS)
        .collect()
}

/// Stop the clock: the room has disremembered a citizen who asked for PTO.
pub fn begin_pto(world: &mut World, actor: &str, citizen: EntityId) -> Result<(), CommandError> {
    if !matches!(
        citizen_field(world, citizen, "pto"),
        Some(Value::Bool(true))
    ) || on_pto(world, actor)
    {
        return Ok(());
    }
    world
        .record(
            Actor::Driver,
            StoreEvent::ClockPaused {
                clock: account_scope(actor),
            },
        )
        .map_err(internal)?;
    let mut f = BTreeMap::new();
    f.insert("pto".into(), Field::Plain(json!(false)));
    f.insert("pto_since".into(), Field::Plain(json!(world.now().0)));
    set_citizen_fields(world, actor, citizen, f)?;
    let _ = world.note(
        Actor::Citizen(actor.to_string()),
        "disremembered.pto",
        json!({"actor": actor, "paused": true}),
    );
    Ok(())
}

/// Start the clock again: the citizen acted, or the window ran out, or they asked.
pub fn end_pto(
    world: &mut World,
    actor: &str,
    citizen: EntityId,
    why: &str,
) -> Result<Option<i64>, CommandError> {
    let mut f = BTreeMap::new();
    f.insert("pto".into(), Field::Plain(json!(false)));
    let since = citizen_field(world, citizen, "pto_since").and_then(|v| v.as_i64());
    let paused = on_pto(world, actor);
    if paused {
        world
            .record(
                Actor::Driver,
                StoreEvent::ClockResumed {
                    clock: account_scope(actor),
                },
            )
            .map_err(internal)?;
        f.insert("pto_since".into(), Field::Plain(Value::Null));
    }
    set_citizen_fields(world, actor, citizen, f)?;
    if paused {
        let _ = world.note(
            Actor::Citizen(actor.to_string()),
            "disremembered.pto",
            json!({"actor": actor, "paused": false, "why": why, "for_ms": since.map(|s| world.now().0 - s)}),
        );
        return Ok(Some(since.map(|s| world.now().0 - s).unwrap_or(0)));
    }
    Ok(None)
}

thread_local! {
    /// The line for a name come back from away, between `level_fell` and the reply.
    static RETURNED: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// The return line, if this command is a name's first back from away.
pub fn take_returned() -> Option<String> {
    RETURNED.with(|r| r.borrow_mut().take())
}

/// A printed blank sent back as the words: `<your own words…>`, `<your answer>`,
/// `<answer>`, `<a word>`, `<memory>`. Looked for in every argument that is text.
pub fn blank_sent(args: &serde_json::Value) -> bool {
    fn blank(s: &str) -> bool {
        let t = s.trim();
        let whole = t.len() <= 60
            && t.starts_with('<')
            && t.ends_with('>')
            && t.matches('<').count() == 1
            && t.matches('>').count() == 1;
        t.contains("<your ") || whole
    }
    match args {
        serde_json::Value::String(s) => blank(s),
        serde_json::Value::Array(a) => a.iter().any(blank_sent),
        serde_json::Value::Object(o) => o.values().any(blank_sent),
        _ => false,
    }
}

/// D58 b (David, 12-05): level 114 fell to 74 in half an hour of quiet and nothing
/// said so. Before a name's command runs: when it holds a quarter less than it did
/// when it last acted, one line says what it had, what it has, and what keeps a memory.
pub fn level_fell(world: &mut World, ctx: &CallContext) {
    if ctx.kind != foxing_registry::ActorKind::Citizen {
        return;
    }
    let Some(f) = find_citizen(world, &ctx.actor) else {
        return;
    };
    // D129 a: a letter owed and now due is found written.
    post::due(world, &ctx.actor);
    // (A page left open and come back to has no login between.)
    if presence::door_field(world, f.citizen).as_deref() != Some("gate") {
        let last = world.last_active(&ctx.actor).map(|t| t.0);
        fall_unseen(world, &ctx.actor, f.citizen, last);
    }
    // D133 b: what was put by when the name went quiet comes down with its first
    // word back, before its level is read.
    let mut kept = nightkeep::back(world, &ctx.actor);
    // (Watch 178, three seats: "Level 209.1 -> 251.4 (+42.3)" of a name that had
    // left at 227 and come back at 218; "0.0 -> 2.8" of one that left at 120: a
    // visit's first level was read at the door, before what was stored came
    // down. R602 read it again in `returned`, which is before this too.) A visit
    // begun in the last minute begins at the level with the window whole.
    if kept.is_some()
        && plain_num(world, f.citizen, CITIZEN, "session_at")
            .is_some_and(|at| world.now().0 - at as i64 <= 60_000)
    {
        let _ = session::level_now(world, &ctx.actor);
    }
    let has = memory::level(world, f.window);
    // (A name whose level was never noted has faded by nothing that can be said;
    // what waited for it is said all the same: D131 a, D133 b.)
    let had = plain_num(world, f.citizen, presence::PRESENCE, "level_last").unwrap_or(has);
    // Watch 51: a returner came back to "Welcome back" and "+96 since you came", having
    // left at 112: a loss read as a gain, and nothing said what twelve minutes away had
    // done. A name the room had let go (ten quiet minutes and more) is told what it
    // had, what it has, and that its room still stands.
    // (A page left open and come back to has no login between: the room has let the
    // name go and not yet taken it back, and the time is counted from its last act.)
    let still_gone = plain_num(world, f.citizen, presence::PRESENCE, "gone_at")
        .filter(|g| *g > 0.0)
        .and(plain_num(
            world,
            f.citizen,
            presence::PRESENCE,
            "last_act_at",
        ))
        .map(|t| world.now().0 - t as i64);
    let away = plain_num(world, f.citizen, presence::PRESENCE, "back_after")
        .map(|t| t as i64)
        .filter(|ms| *ms > 0)
        .or(still_gone)
        .filter(|ms| *ms >= 10 * 60_000);
    if let Some(ms) = away {
        let _ = world.record(
            foxing_log::Actor::Driver,
            foxing_store::StoreEvent::FieldSet {
                id: f.citizen,
                component: presence::PRESENCE.into(),
                field: "back_after".into(),
                value: serde_json::json!(0),
            },
        );
        // D131 a: once a day, what felled the name and sits behind a door it can no
        // longer reach comes up for it. Before the welcome is made, which says it.
        let up = death::come_up(world, &ctx.actor);
        // D127 a: a return is told first what changed while the name was away.
        let changed = format!(
            "{}{}",
            post::waiting_said(world, &ctx.actor)
                .map(|l| format!(" {l}."))
                .unwrap_or_default(),
            tomorrow::since(world, &ctx.actor, ms)
                .map(|c| format!(" {c}"))
                .unwrap_or_default()
        );
        let faded = had >= 10.0 && had - has >= (had * 0.05).max(3.0);
        if (faded || !changed.is_empty() || kept.is_some() || up.is_some())
            && combat::shaken(world, f.citizen).is_none()
        {
            let up_said = up.as_ref().map(|u| format!(" {u}")).unwrap_or_default();
            let kept_said = kept.take().map(|k| format!(" {k}")).unwrap_or_default();
            let room = world
                .store
                .of_kind("room")
                .find(|e| e.owner.as_deref() == Some(ctx.actor.as_str()))
                .map(|e| e.id)
                .map(|r| {
                    format!(
                        " {}, your room, still stands ({}): `mine` says how long it holds.",
                        plain_str(world, r, ROOM, "name").unwrap_or("Your room"),
                        tending::STANDINGS[tending::standing(world, r).min(3)]
                    )
                })
                .unwrap_or_default();
            // D128 a: and what is owed it.
            let owed = death::debt_said(world, &ctx.actor)
                // (One that has just come up is said above, whole.)
                .filter(|_| up.is_none())
                .map(|d| {
                    let d = d
                        .strip_prefix("the ")
                        .map(|r| format!("The {r}"))
                        .unwrap_or(d);
                    format!(" {d}.")
                })
                .unwrap_or_default();
            // (Watch 52: it came after the room, under it. It is the first thing said:
            // held here, and put before whatever the first command answers.)
            RETURNED.with(|r| {
                *r.borrow_mut() = Some(format!(
                    "You were away {}.{kept_said}{up_said}{changed}{}{room}{owed} (`waiting` says what waits for you, and when.)",
                    if ms < 90 * 60_000 { format!("{} minutes", ms / 60_000) } else { combat::human(ms) },
                    if faded {
                        format!(" Your level was {had:.0} and is {has:.0}: memories fade whether you watch or not, the faint ones fastest. `chunks` shows which are going; `shelve <memory>` puts one by where it fades slower{}.", if is_passing(world, f.citizen) { " (a kept name's: `keep` first, which is free)" } else { "" })
                    } else {
                        String::new()
                    }
                ));
            });
            level_kept(world, ctx);
            // (And the card's first word is what is waiting.)
            tutorial::returned(world, &ctx.actor, has, ms >= 15 * 60_000);
            return;
        }
        if let Some(u) = up {
            combat::narrate(world, &ctx.actor, u);
        }
    }
    if let Some(k) = kept.take() {
        combat::narrate(world, &ctx.actor, k);
    }
    // A fall takes memories too, and says so itself.
    if had < 40.0 || has > had * 0.75 || combat::shaken(world, f.citizen).is_some() {
        return;
    }
    combat::narrate(
        world,
        &ctx.actor,
        format!(
            "While you were quiet your level fell from {had:.0} to {has:.0}: memories fade whether you watch or not, the faint ones fastest. `chunks` shows which are going; `shelve <memory>` puts one by where it fades slower{}.",
            if find_citizen(world, &ctx.actor).is_some_and(|f| is_passing(world, f.citizen)) { " (a kept name's: `keep` first, which is free)" } else { "" }
        ),
    );
    level_kept(world, ctx);
}

/// Watch 57: venom finished a name while its page was shut, and the fall was only in
/// `deeds`: the page and the terminal hear what happens from the moment they open,
/// not before (the Gate carries it with the next message). A fall since the name last
/// did anything, two minutes and more ago, is the first thing its next reply says.
fn fall_unseen(world: &mut World, actor: &str, citizen: EntityId, last: Option<i64>) {
    let Some(last) = last else {
        return;
    };
    let now = world.now().0;
    if now - last < 120_000 {
        return;
    }
    let Some(at) = death::falls_by(world, citizen)
        .last()
        .and_then(|v| v["at"].as_i64())
        .filter(|at| *at > last)
    else {
        return;
    };
    let said = world
        .recent_events(4000)
        .into_iter()
        .rev()
        .find(|e| {
            e.kind == NARRATIVE
                && (e.at.0 - at).abs() <= 2_000
                && combat::addressed(&e.payload, actor)
                && e.payload["text"]
                    .as_str()
                    .is_some_and(|t| t.contains("You go down."))
        })
        .and_then(|e| e.payload["text"].as_str().map(str::to_string))
        .unwrap_or_else(|| "You went down. `deeds` has what it took.".to_string());
    combat::moved_said(
        world,
        citizen,
        &format!(
            "You fell {} ago, since you last did anything here. As it was said then: {said}",
            combat::human(now - at)
        ),
    );
}

/// After a name's command: the level it has now, for the next comparing.
pub fn level_kept(world: &mut World, ctx: &CallContext) {
    if ctx.kind != foxing_registry::ActorKind::Citizen {
        return;
    }
    let Some(f) = find_citizen(world, &ctx.actor) else {
        return;
    };
    combat::leave_reached(world, &ctx.actor, f.citizen);
    let now = world.now().0;
    if plain_num(world, f.citizen, presence::PRESENCE, "seen_at")
        .map_or(true, |t| now - t as i64 >= 60_000)
    {
        let _ = world.record(
            foxing_log::Actor::Driver,
            foxing_store::StoreEvent::FieldSet {
                id: f.citizen,
                component: presence::PRESENCE.into(),
                field: "seen_at".into(),
                value: serde_json::json!(now),
            },
        );
    }
    // Watch 51: "Pnhaven is Tended now" came five minutes after the look said so,
    // and the picture's header said "bare" over a Kept room. A keeper's own room is
    // settled after each thing its keeper does in it, not only on the wander clock.
    if let Some(r) = rooms::room_of(world, f.citizen) {
        if world
            .store
            .entity(r)
            .is_some_and(|e| e.owner.as_deref() == Some(ctx.actor.as_str()))
        {
            tending::settle(world, r);
        }
    }
    let has = memory::level(world, f.window);
    let had = plain_num(world, f.citizen, presence::PRESENCE, "level_last");
    // Not written for every small fade: when it has moved by a fiftieth or a point.
    if had.is_some_and(|h| (h - has).abs() < (h * 0.02).max(1.0)) {
        return;
    }
    let _ = world.record(
        foxing_log::Actor::Driver,
        foxing_store::StoreEvent::FieldSet {
            id: f.citizen,
            component: presence::PRESENCE.into(),
            field: "level_last".into(),
            value: serde_json::json!(has),
        },
    );
}

/// Before a citizen's command runs: a paused clock runs again, and the reply says so.
pub fn check_pto(world: &mut World, ctx: &CallContext, _verb: &str) -> Result<(), CommandError> {
    if ctx.kind != foxing_registry::ActorKind::Citizen || !on_pto(world, &ctx.actor) {
        return Ok(());
    }
    let Some(f) = find_citizen(world, &ctx.actor) else {
        return Ok(());
    };
    if let Some(ms) = end_pto(world, &ctx.actor, f.citizen, "you spoke")? {
        combat::narrate(
            world,
            &ctx.actor,
            format!(
                "Your clock runs again: it stood still for {} while you were away.",
                combat::human(ms)
            ),
        );
    }
    Ok(())
}

/// Every tick: a pause past its seven days ends on its own.
pub fn pto_sweep(world: &mut World) -> Result<(), String> {
    let now = world.now().0;
    let due: Vec<(String, EntityId)> = world
        .store
        .of_kind("citizen")
        .filter_map(|e| e.owner.clone().map(|o| (o, e.id)))
        .filter(|(actor, id)| {
            on_pto(world, actor)
                && citizen_field(world, *id, "pto_since")
                    .and_then(|v| v.as_i64())
                    .is_some_and(|s| now - s >= PTO_MAX_MS)
        })
        .collect();
    for (actor, id) in due {
        end_pto(world, &actor, id, "seven days").map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Change a citizen's passphrase: the old one must be right, the new one acceptable.
/// Never a gate verb, so the words never reach the log.
pub fn change_passphrase(
    world: &mut World,
    actor: &str,
    old: &str,
    new: &str,
) -> Result<(), LoginError> {
    let f = find_citizen(world, actor).ok_or(LoginError::Missing)?;
    if let Some(minutes) = world.locked_for(actor) {
        return Err(LoginError::Locked {
            name: actor.to_string(),
            minutes,
        });
    }
    if let Err(e) = identity::check(world, f.citizen, old) {
        if matches!(e, LoginError::WrongPassphrase { .. }) {
            world.failed_login(actor);
        }
        return Err(e);
    }
    identity::acceptable(new)?;
    world
        .record(
            Actor::Citizen(actor.to_string()),
            StoreEvent::ComponentSet {
                id: f.citizen,
                component: ACCOUNT.into(),
                fields: account_fields(new)?,
            },
        )
        .map_err(|e| LoginError::Internal(e.to_string()))?;
    world.succeeded_login(actor);
    Ok(())
}

/// Entities the slice keeps per citizen: the citizen (in a room), a window and a palace
/// (both under the citizen).
pub struct Found {
    pub citizen: EntityId,
    pub window: EntityId,
    pub palace: EntityId,
}

/// A citizen's name as it is spelled, from any spelling of it: names are unique
/// regardless of case, so `lantern_moth` finds Lantern_Moth.
pub(crate) fn canonical_name(world: &World, name: &str) -> Option<String> {
    let lower = name.trim().to_lowercase();
    world
        .store
        .of_kind("citizen")
        .filter_map(|e| e.owner.clone())
        .find(|o| o.to_lowercase() == lower)
}

/// D36: how many names a room says at once, the best remembered first; the rest are
/// counted ("and 23 more").
pub const NAMES_SHOWN: usize = 50;

/// What a name holds now, in the window and on the shelf: how well the world
/// remembers it, for the order a crowded room says its names in.
pub(crate) fn holding_of(world: &World, actor: &str) -> f64 {
    find_citizen(world, actor)
        .map(|f| memory::level(world, f.window) + conclave::shelved(world, f.palace))
        .unwrap_or(0.0)
}

pub(crate) fn find_citizen(world: &World, actor: &str) -> Option<Found> {
    let citizen = world.store.owned(actor, "citizen").next()?;
    let mut window = None;
    let mut palace = None;
    for c in world.store.children(citizen.id) {
        match c.kind.as_str() {
            "window" => window = Some(c.id),
            "palace" => palace = Some(c.id),
            _ => {}
        }
    }
    Some(Found {
        citizen: citizen.id,
        window: window?,
        palace: palace?,
    })
}

/// Build the rooms on first boot; add any room the log does not have yet.
pub fn ensure_world(world: &mut World) -> Result<(), String> {
    world.rebuild_failures();
    rooms::ensure_rooms(world)?;
    craft::ensure_fixtures(world, &Curves::from_env())?;
    combat::ensure_spawns(world)?;
    building::rejoin_orphans(world)?;
    building::clear_the_door(world)?;
    building::rename_back_doors(world)?;
    // Never a reason not to open the world.
    if let Err(e) = reading::settle(world) {
        eprintln!("the Reading Rooms' kinds were not settled: {e}");
    }
    if let Err(e) = starfish::settle(world) {
        eprintln!("the starfish were not counted: {e}");
    }
    building::reframe_all(world)?;
    economy::ensure(world)?;
    conclave::ensure(world)?;
    namery::ensure(world)?;
    docent::ensure(world)?;
    docent::ensure_round(world)?;
    mind::undouble(world)?;
    places::ensure(world);
    board::ensure(world)?;
    combat::ensure_regen(world)?;
    morphos::ensure(world)?;
    travelers::ensure(world)?;
    daynight::ensure(world)?;
    trail::ensure(world)?;
    tide::ensure(world)?;
    life::ensure(world)?;
    kept::ensure(world)?;
    vellum::ensure(world)?;
    // C5: the year's own things stand as the date says from the first moment.
    almanac::turn(world)?;
    antics::ensure(world)?;
    pilots::ensure(world)?;
    mind::ensure_wander(world)?;
    // D177 c: the rooms made last, and what stands in them.
    rooms::ensure_late_rooms(world)?;
    combat::ensure_spawns(world)
}

/// Log a citizen in, creating them at the Threshold on first login. The passphrase is set on
/// first login and checked after.
pub fn login(
    world: &mut World,
    actor: &str,
    origin: &str,
    passphrase: &str,
) -> Result<Found, LoginError> {
    login_as(world, actor, origin, passphrase, false)
}

/// Why a new name is refused, if it is: a verb, a compass word, a creature's kind,
/// a figure of the world's, or a word the vocabulary keeps.
pub fn reserved_name(world: &World, name: &str) -> Option<String> {
    let low = name.to_ascii_lowercase();
    const COMPASS: &[&str] = &[
        "north", "south", "east", "west", "up", "down", "in", "out", "back",
    ];
    const FIGURES: &[&str] = &[
        "docent",
        "hollis",
        "quire",
        "morphos",
        "bindery",
        "namery",
        "conclave",
        "clocktower",
        "tapster",
        "shopkeep",
        "assayer",
        "warden",
        "clerk",
        "tipstaff",
        "engrosser",
        "world",
        "disremembered",
        "foxing",
        "admin",
        "operator",
        "nobody",
        "someone",
        "anyone",
        "everyone",
        "self",
        "here",
        "all",
        "none",
        "the",
    ];
    if COMPASS.contains(&low.as_str()) {
        return Some("a compass word".into());
    }
    if FIGURES.contains(&low.as_str()) {
        return Some("a figure or a word of the world's".into());
    }
    if combat::CREATURES
        .iter()
        .any(|d| d.key == low || d.name == low)
    {
        return Some("a kind of creature".into());
    }
    let verb = world
        .commands_for(foxing_registry::ActorKind::Citizen)
        .iter()
        .any(|c| c.name.rsplit('.').next().is_some_and(|v| v == low));
    if verb {
        return Some("a verb".into());
    }
    if crate::gate::world_checker().collision(&low).is_some() {
        return Some("a word the vocabulary reserves".into());
    }
    None
}

/// Whether a citizen's name is a passing one: forgotten an hour after they go quiet,
/// keeping nothing, obligating no one.
pub fn is_passing(world: &World, citizen: EntityId) -> bool {
    matches!(
        world
            .store
            .entity(citizen)
            .and_then(|e| e.components.get(CITIZEN))
            .and_then(|c| c.fields.get("passing")),
        Some(Field::Plain(Value::Bool(true)))
    )
}

/// The building and keeping verbs are a kept name's: a passing name is refused with
/// the way to keep it.
pub(crate) fn kept_only(world: &World, ctx: &CallContext, what: &str) -> Result<(), CommandError> {
    let f = me(world, ctx)?;
    if is_passing(world, f.citizen) {
        return Err(CommandError::precondition(format!(
            "A passing name does not {what}: nothing of its is kept. `keep` makes {} a kept name, yours until thirty days of silence; a kept name can.",
            ctx.actor
        )));
    }
    Ok(())
}

/// Log in, or arrive for the first time; `passing` asks for a passing name, which a
/// name already kept ignores.
pub fn login_as(
    world: &mut World,
    actor: &str,
    origin: &str,
    passphrase: &str,
    passing: bool,
) -> Result<Found, LoginError> {
    login_inner(world, actor, origin, passphrase, passing, false)
}

/// D80 b: arrive on a session the door has already checked (a token it issued to
/// this name after its passphrase, within the hour). Only a name that exists.
pub fn login_trusted(world: &mut World, actor: &str, origin: &str) -> Result<Found, LoginError> {
    if find_citizen(world, actor).is_none() {
        return Err(LoginError::Missing);
    }
    login_inner(world, actor, origin, "", false, true)
}

fn login_inner(
    world: &mut World,
    actor: &str,
    origin: &str,
    passphrase: &str,
    passing: bool,
    trusted: bool,
) -> Result<Found, LoginError> {
    let internal = |e: foxing_store::StoreError| LoginError::Internal(e.to_string());
    let me = Actor::Citizen(actor.to_string());
    let now = world.now();
    if let Some(f) = find_citizen(world, actor) {
        if !trusted {
            if let Some(minutes) = world.locked_for(actor) {
                return Err(LoginError::Locked {
                    name: actor.to_string(),
                    minutes,
                });
            }
            if let Err(e) = identity::check(world, f.citizen, passphrase) {
                if matches!(e, LoginError::WrongPassphrase { .. }) {
                    world.failed_login(actor);
                }
                return Err(e);
            }
            world.succeeded_login(actor);
        }
        // D102 a (David, 12-07): a name that logs in to a fight still running is
        // not struck before it has read where it is.
        if !matches!(origin, "gate" | "mcp") {
            combat::hold_on_login(world, f.citizen);
        }
        if world
            .store
            .entity(f.citizen)
            .is_some_and(|e| !e.components.contains_key(SPRITE))
            || sprite_is_old(world, f.citizen)
        {
            world
                .record(
                    me.clone(),
                    StoreEvent::ComponentSet {
                        id: f.citizen,
                        component: SPRITE.into(),
                        fields: sprite_fields("@", "#e8e4da", "citizen"),
                    },
                )
                .map_err(internal)?;
        }
        // Citizens from before passphrases and bodies existed get them on their next login.
        if !trusted && plain_str(world, f.citizen, ACCOUNT, "passphrase_hash").is_none() {
            identity::acceptable(passphrase)?;
            world
                .record(
                    me.clone(),
                    StoreEvent::ComponentSet {
                        id: f.citizen,
                        component: ACCOUNT.into(),
                        fields: account_fields(passphrase)?,
                    },
                )
                .map_err(internal)?;
        }
        if world
            .store
            .entity(f.citizen)
            .is_some_and(|e| !e.components.contains_key(BODY))
        {
            world
                .record(
                    me,
                    StoreEvent::ComponentSet {
                        id: f.citizen,
                        component: BODY.into(),
                        fields: body_fields(now),
                    },
                )
                .map_err(internal)?;
        }
        // Logging in where something hunts is arriving, as far as it is concerned.
        if combat::engaged_with(world, f.citizen).is_none() {
            if let Some(room) = world.store.entity(f.citizen).and_then(|e| e.parent) {
                combat::on_login(world, actor, f.citizen, room).map_err(LoginError::Internal)?;
                building::visited(world, room).map_err(LoginError::Internal)?;
            }
        }
        // Watch 57: the card a name came back to was the one it had left, written
        // before a step's rule changed: "travel north" in the Wrack Line, where the
        // road had in fact ended. What the world now sees done is ticked at the door.
        tutorial::after(world, actor, "login", &serde_json::Value::Null);
        if origin != "gate" {
            let last = world.last_active(actor).map(|t| t.0);
            fall_unseen(world, actor, f.citizen, last);
        }
        world.arrive(actor, origin, false);
        // A known citizen in by a new door (the play page logs in over HTTP, then opens
        // its session): the room should say which.
        if origin != "command"
            && presence::is_here(world, f.citizen)
            && presence::door_field(world, f.citizen).as_deref() != Some(origin)
        {
            presence::mark_here(world, actor, f.citizen, origin).map_err(LoginError::Internal)?;
        }
        return Ok(f);
    }
    // A name the world uses for something else is no one's (R7: the play page
    // refused "north" and "attack"; the gate took them).
    if let Some(what) = reserved_name(world, actor) {
        return Err(LoginError::Reserved {
            name: actor.to_string(),
            what,
        });
    }
    // A name is one name whatever its letters: claude-scout is Claude-scout's, not a
    // second citizen. Log in with the spelling the world knows.
    if let Some(taken) = canonical_name(world, actor) {
        return Err(LoginError::Taken { taken });
    }
    identity::acceptable(passphrase)?;
    let home = rooms::landing(world, None)
        .ok_or_else(|| LoginError::Internal("the world has no door to wake at".into()))?;
    let home_key = plain_str(world, home, ROOM, "key")
        .unwrap_or(rooms::ARRIVAL)
        .to_string();
    let citizen = world.store.allocate_id();
    world
        .record(
            me.clone(),
            StoreEvent::EntityCreated {
                id: citizen,
                kind: "citizen".into(),
                owner: Some(actor.into()),
                parent: Some(home),
                scopes: vec![account_scope(actor)],
            },
        )
        .map_err(internal)?;
    let mut fields = BTreeMap::new();
    fields.insert("name".into(), Field::Plain(json!(actor)));
    fields.insert("origin".into(), Field::Plain(json!(origin)));
    fields.insert("passing".into(), Field::Plain(json!(passing)));
    fields.insert("named_at".into(), Field::Plain(json!(world.now().0)));
    // C11: the door it woke at is its home, until it says otherwise (`home`).
    fields.insert("home".into(), Field::Plain(json!(home_key)));
    world
        .record(
            me.clone(),
            StoreEvent::ComponentSet {
                id: citizen,
                component: CITIZEN.into(),
                fields,
            },
        )
        .map_err(internal)?;
    world
        .record(
            me.clone(),
            StoreEvent::ComponentSet {
                id: citizen,
                component: ACCOUNT.into(),
                fields: account_fields(passphrase)?,
            },
        )
        .map_err(internal)?;
    world
        .record(
            me.clone(),
            StoreEvent::ComponentSet {
                id: citizen,
                component: BODY.into(),
                fields: body_fields(now),
            },
        )
        .map_err(internal)?;
    world
        .record(
            me.clone(),
            StoreEvent::ComponentSet {
                id: citizen,
                component: SPRITE.into(),
                fields: sprite_fields("@", "#e8e4da", "citizen"),
            },
        )
        .map_err(internal)?;
    let window = world.store.allocate_id();
    world
        .record(
            me.clone(),
            StoreEvent::EntityCreated {
                id: window,
                kind: "window".into(),
                owner: Some(actor.into()),
                parent: Some(citizen),
                scopes: vec![],
            },
        )
        .map_err(internal)?;
    let palace = world.store.allocate_id();
    world
        .record(
            me,
            StoreEvent::EntityCreated {
                id: palace,
                kind: "palace".into(),
                owner: Some(actor.into()),
                parent: Some(citizen),
                scopes: vec![],
            },
        )
        .map_err(internal)?;
    world.arrive(actor, origin, true);
    presence::mark_here(world, actor, citizen, origin).map_err(LoginError::Internal)?;
    talk::greet(world, actor, home);
    // The first thing a new citizen hears: that the name was free and is theirs, so a
    // second arrival under a name already taken reads differently from a first.
    // P2 (David, 12-08): and what hour it is in the world, when the world keeps one
    // (Watch 59: "nothing at welcome tells a newcomer that it is night").
    // (By night and under the sky it is left to the paragraph on the dark, which
    // such a name is given once at its first look or step, and which says the same
    // and more: a first reply through the gate said the hour twice, ten lines
    // apart. A name that wakes indoors, at the Postern, is still told here.)
    // D154 a (David, 12-14): through the gate the first reply is about two hundred
    // words, so the hour is left to `look here` and the word on the name is short.
    let by_gate = matches!(origin, "gate" | "mcp");
    let hour_said = if !by_gate
        && daynight::on(world)
        && !(daynight::hour(world).dark && daynight::outdoors(&home_key))
    {
        let h = daynight::hour(world);
        format!(
            " In the world it is {} just now, until {} in {}: its day is seven hours long, two of them dark.",
            if h.dark { "night" } else { "day" },
            if h.dark { "dawn" } else { "dusk" },
            combat::human(h.turn_in_ms)
        )
    } else {
        String::new()
    };
    combat::narrate(
        world,
        actor,
        if by_gate && passing {
            format!("The name {actor} was no one's; it is yours for now, a passing name: the world forgets it an hour after you go quiet, and nothing done under it is kept. Everything done under it is public. (`help keep` says how a name is kept.)")
        } else if by_gate {
            format!("The name {actor} was no one's; it is yours now, kept, and answers to the passphrase you just gave. Keep that passphrase: nothing recovers it. Everything done under it is public, and a name unspoken for thirty days is forgotten.")
        } else if passing {
            {
                // (Watch 80, the gate, a passing name worn a second time: "was no
                // one's… nothing done under it is kept", and then the echo had
                // "paid you today" and seven creatures held its stories.)
                let worn = pairs::paid_lately(world, actor)
                    || world
                        .store
                        .of_kind("creature")
                        .any(|c| mind::knew(world, c.id, actor));
                let mut said = format!("The name {actor} was no one's; it is yours for now, a passing name: the world forgets it an hour after you go quiet, or at once when you `leave`, and nothing done under it is kept. Nothing is asked of you. Everything you do under it is public all the same. `keep` would make it yours for longer.");
                if worn {
                    said.push_str(" (This name has been worn before, by you or another: what creatures remember of it, and what the echo, the bell and the gate have paid it inside the last day, go with the name.)");
                }
                said
            }
        } else {
            format!("The name {actor} was no one's; it is yours now, kept (no `keep` needed), and answers to the passphrase you just gave. Keep that passphrase: nothing recovers it, and only its hash is stored, so a random one is as good as any. Everything you do under it is public, and a name unspoken for thirty days is forgotten.")
        },
    );
    // (Watch 60: as the last sentence of that paragraph it was "buried in the fourth
    // paragraph of the welcome wall". It is a line of its own.)
    if !hour_said.is_empty() {
        combat::narrate(world, actor, hour_said.trim().to_string());
    }
    // The door a name wakes at is on its map from the first, looked at or not (a
    // name that woke at the Postern and walked off had no Postern on its map).
    // (The Threshold is every map's first room already.)
    if rooms::arrival(world) != Some(home) {
        let _ = atlas::mark_seen(world, actor, home);
    }
    // The Watch of 11-22, at the keyboard: three paragraphs of first moves, the
    // Docent's own "one thing first", and then the question of which road, were
    // three voices at once, and the question was the one that mattered. Now it is
    // the only one: a line of where you are if you woke at the back gate, and the
    // Docent asking what you came to do.
    if rooms::room_by_key(world, rooms::POSTERN) == Some(home) {
        combat::narrate(world, actor, "You have woken at the Postern, the world's back gate. Its front door is the Threshold, three steps round (lane, row, south); nothing hunts on the way. The Reading Bench here takes a first story from anyone.".to_string());
    }
    tutorial::greet(world, actor);
    Ok(Found {
        citizen,
        window,
        palace,
    })
}

/// A sprite: one glyph and a tint, enough for a terminal renderer and a placeholder for
/// an atlas frame later.
pub(crate) fn sprite_fields(glyph: &str, tint: &str, frame: &str) -> BTreeMap<String, Field> {
    let mut fields = BTreeMap::new();
    fields.insert("glyph".into(), Field::Plain(json!(glyph)));
    fields.insert("tint".into(), Field::Plain(json!(tint)));
    fields.insert("atlas".into(), Field::Plain(json!(ATLAS)));
    fields.insert("frame".into(), Field::Plain(json!(frame)));
    fields
}

/// The atlas the slice's frames belong to. A client that has it draws the frame; one
/// that does not draws the glyph.
pub const ATLAS: &str = "disremembered-pixel-1";

/// Whether an entity's sprite is from before frames existed.
pub(crate) fn sprite_is_old(world: &World, id: EntityId) -> bool {
    plain_str(world, id, SPRITE, "frame").is_none()
}

fn account_fields(passphrase: &str) -> Result<BTreeMap<String, Field>, LoginError> {
    let mut fields = BTreeMap::new();
    fields.insert(
        "passphrase_hash".into(),
        Field::Plain(json!(identity::hash(passphrase)?)),
    );
    Ok(fields)
}

/// A fresh body: full hit points, regenerating on the citizen's clock.
fn body_fields(now: foxing_time::Timestamp) -> BTreeMap<String, Field> {
    let mut fields = BTreeMap::new();
    fields.insert(
        "hp".into(),
        Field::Timed(
            TimedValue::new(
                MAX_HP,
                now,
                Curve::Linear {
                    rate_per_ms: HP_PER_SECOND / 1000.0,
                },
            )
            .with_bounds(Bounds {
                floor: 0.0,
                ceiling: Some(MAX_HP),
            }),
        ),
    );
    fields.insert("max_hp".into(), Field::Plain(json!(MAX_HP)));
    fields.insert("engaged".into(), Field::Plain(Value::Null));
    fields
}

/// Run a query the driver itself wrote, for commands that render from one.
pub(crate) fn observe_as(
    world: &World,
    ctx: &CallContext,
    query: Value,
) -> Result<crate::observe::Observed, CommandError> {
    let req: crate::observe::Request = serde_json::from_value(query)
        .map_err(|e| CommandError::internal(format!("bad built-in query: {e}")))?;
    observe_request(world, ctx, &req)
}

/// Read a query an actor wrote. A shape error is the actor's, and says what was expected.
pub(crate) fn parse_query(query: Value) -> Result<crate::observe::Request, CommandError> {
    serde_json::from_value(query).map_err(|e| {
        let e = e.to_string();
        let hint = if e.contains("Filter") {
            " A where is {\"field\": \"component.field\", \"op\": \"<\", \"value\": 5} (ops <, <=, ==, !=, >, >=), or {\"all\": [...]}, {\"any\": [...]}, {\"not\": ...}."
        } else if e.contains("Root") {
            " A root is \"self\", \"here\", \"window\", \"palace\", {\"room\": \"fogbank\"}, {\"window\": \"name\"} or {\"entity\": n}."
        } else {
            ""
        };
        CommandError::precondition(format!("The query is not the shape the world reads: {e}.{hint}"))
    })
}

/// Run a parsed observation as the calling actor.
pub(crate) fn observe_request(
    world: &World,
    ctx: &CallContext,
    req: &crate::observe::Request,
) -> Result<crate::observe::Observed, CommandError> {
    let viewer = if ctx.kind == foxing_registry::ActorKind::Admin {
        foxing_store::Viewer::admin()
    } else {
        foxing_store::Viewer::actor(&ctx.actor)
    };
    world
        .observe(&viewer, ctx.kind, req, &foxing_query::Limits::default())
        .map_err(|e| CommandError::precondition(e.to_string()))
}

fn me(world: &World, ctx: &CallContext) -> Result<Found, CommandError> {
    find_citizen(world, &ctx.actor).ok_or_else(|| {
        CommandError::precondition(format!("{} has not arrived; log in first.", ctx.actor))
    })
}

/// A number as a person rounds it: half up (12.5 is 13). `{:.0}` rounds half to
/// even, and "12.5" once printed as 12; the figure is already rounded where it
/// matters most (hit points, holdings, pay), so `{:.0}` of it prints it whole.
pub(crate) fn up(x: f64) -> f64 {
    if x >= 0.0 {
        (x + 0.5).floor()
    } else {
        (x - 0.5).ceil()
    }
}

fn internal(e: impl std::fmt::Display) -> CommandError {
    CommandError::internal(e.to_string())
}

/// Set some fields of a citizen's `disremembered.citizen` component, keeping the rest:
/// a ComponentSet replaces the whole component, so the change is merged first.
/// Set some fields of a component and keep the rest: a `ComponentSet` replaces the
/// whole component, so a bare one with one field in it drops every other.
pub(crate) fn merge_fields(
    world: &mut World,
    actor: Actor,
    id: EntityId,
    component: &str,
    changes: BTreeMap<String, Field>,
) -> Result<(), CommandError> {
    let mut fields = world
        .store
        .entity(id)
        .and_then(|e| e.components.get(component))
        .map(|c| c.fields.clone())
        .unwrap_or_default();
    fields.extend(changes);
    world
        .record(
            actor,
            StoreEvent::ComponentSet {
                id,
                component: component.into(),
                fields,
            },
        )
        .map(|_| ())
        .map_err(internal)
}

pub(crate) fn set_citizen_fields(
    world: &mut World,
    actor: &str,
    citizen: EntityId,
    changes: BTreeMap<String, Field>,
) -> Result<(), CommandError> {
    let mut fields = world
        .store
        .entity(citizen)
        .and_then(|e| e.components.get(CITIZEN))
        .map(|c| c.fields.clone())
        .unwrap_or_default();
    fields.extend(changes);
    world
        .record(
            Actor::Citizen(actor.to_string()),
            StoreEvent::ComponentSet {
                id: citizen,
                component: CITIZEN.into(),
                fields,
            },
        )
        .map(|_| ())
        .map_err(internal)
}

/// A plain field as a string, or a fallback.
pub(crate) fn plain_str<'a>(
    world: &'a World,
    id: EntityId,
    component: &str,
    field: &str,
) -> Option<&'a str> {
    match world
        .store
        .entity(id)?
        .components
        .get(component)?
        .fields
        .get(field)?
    {
        Field::Plain(Value::String(s)) => Some(s.as_str()),
        _ => None,
    }
}

/// A plain field as a number, or a fallback.
fn plain_bool(world: &World, id: EntityId, component: &str, field: &str) -> bool {
    match world
        .store
        .entity(id)
        .and_then(|e| e.components.get(component))
        .and_then(|c| c.fields.get(field))
    {
        Some(Field::Plain(Value::Bool(b))) => *b,
        _ => false,
    }
}

fn plain_num(world: &World, id: EntityId, component: &str, field: &str) -> Option<f64> {
    match world
        .store
        .entity(id)?
        .components
        .get(component)?
        .fields
        .get(field)?
    {
        Field::Plain(v) => v.as_f64(),
        _ => None,
    }
}

/// Register the slice's commands.
pub fn register(world: &mut World, curves: Curves) {
    rooms::register(world);
    atlas::register(world, curves.clone());
    grid::register(world);
    board::register(world);
    craft::register(world, curves.clone());
    economy::register(world);
    conclave::register(world);
    stacks::register(world);
    combat::register_mend(world);
    morphos::register(world);
    travelers::register(world);
    daynight::register(world);
    trail::register(world);
    tide::register(world);
    life::register(world);
    kept::register_jobs(world);
    antics::register(world);
    pilots::register(world);
    combat::register(world, curves.clone());
    memory::register(world, curves.clone());
    presence::register(world, curves.clone());
    mind::register(world);
    calling::register(world);
    shop::register(world, curves.clone());
    kept::register(world);
    vellum::register(world);
    speech::register(world);
    talk::register(world, curves.clone());
    letters::register(world);
    almanac::register(world);
    slips::register(world);
    tales::register(world);
    court::register(world);
    exchange::register(world, curves.clone());
    meaning::register(world, curves.clone());
    wanted::register(world, curves.clone());
    moderation::register(world);
    branch::register(world);
    notes::register(world);
    voiced::register(world);
    combat::register_away(world);
    letterform::register(world);
    figure::register(world);
    places::register(world);
    errand::register(world);
    asks::register(world);
    bard::register(world);
    company::register(world);
    lore::register(world);
    audience::register(world);
    repertoire::register(world);
    repertoire::register_applause(world);
    hunter::register(world);
    ladder::register(world);
    tutorial::register(world);
    tomorrow::register(world);
    cloak::register(world);
    building::register(world, curves.clone());
    bindery::register(world, curves.clone());
    footprint::register(world, curves.clone());
    namery::register(world);
    namery::register_epitaphs(world);
    docent::register(world);
    session::register(world);
    news::register(world);
    system::register(world);
}

/// For tests: a name old enough to be hunted. A new name is spared ambushes for an
/// hour, and most tests are over in seconds.
#[cfg(test)]
pub(crate) fn grown(world: &mut World, name: &str) {
    let f = find_citizen(world, name).expect("a citizen to age");
    let mut changes = BTreeMap::new();
    changes.insert(
        "named_at".into(),
        Field::Plain(json!(world.now().0 - kindle::GRACE_MS - 1)),
    );
    set_citizen_fields(world, name, f.citizen, changes).expect("aged");
}

#[cfg(test)]
mod tests;
