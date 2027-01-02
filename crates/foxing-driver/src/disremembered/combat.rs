//! Encounters: one round per `attack`, and the creature's own strikes on the scheduler
//! while you stay engaged, so a fight has a clock. Aggressive creatures ambush whoever
//! walks in. Rooms refill on respawn jobs. What happens to you while you are not typing
//! arrives as narrative events.
//!
//! Your attack follows your level, so a faded window hits softer. A win at low hit points
//! earns a chunk with high vividity, and vivid chunks fade slower: the fights you almost
//! lost last longest. Death is a concussion, a chance to lose one chunk from the window,
//! and you wake at the Threshold.

use super::{internal, me, plain_num, plain_str, Curves, BODY, CHUNK, CREATURE, SPAWN};
use crate::world::World;
use foxing_log::Actor;
use foxing_registry::{CommandError, CommandSpec, Outcome, ParamType};
use foxing_store::{EntityId, Field, StoreError, StoreEvent};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// A kind of creature. Hit points, damage per round, and the XP a chunk is worth.
pub struct CreatureDef {
    pub key: &'static str,
    pub name: &'static str,
    pub hp: f64,
    pub attack: f64,
    pub xp: f64,
    /// Attacks whoever walks in, a few seconds after they arrive.
    pub aggressive: bool,
    /// Seconds between its own strikes while engaged.
    pub strike_seconds: i64,
    /// How it announces itself when it ambushes.
    pub ambush: &'static str,
    /// How a renderer draws it.
    pub glyph: &'static str,
    pub tint: &'static str,
}

pub const CREATURES: &[CreatureDef] = &[
    // The Hands of Morphos: summoned when it is crossed, gone when it goes. Not
    // spawned by any room; `morphos.rs` calls them.
    CreatureDef {
        key: "hand",
        name: "hand of Morphos",
        hp: 6.0,
        attack: 1.0,
        xp: 5.0,
        aggressive: true,
        strike_seconds: 8,
        ambush: "unfolds from a sleeve that is not there and pinches.",
        glyph: "h",
        tint: "#c9b7d9",
    },
    CreatureDef {
        key: "wisp",
        name: "wisp",
        hp: 8.0,
        attack: 2.0,
        xp: 15.0,
        aggressive: false,
        strike_seconds: 12,
        ambush: "drifts closer.",
        glyph: "w",
        tint: "#9fd3e6",
    },
    CreatureDef {
        key: "hollow",
        name: "hollow",
        hp: 20.0,
        attack: 4.0,
        xp: 60.0,
        aggressive: true,
        strike_seconds: 10,
        ambush: "stands up out of the water and comes at you.",
        glyph: "H",
        tint: "#6f8f7a",
    },
    CreatureDef {
        key: "revenant",
        name: "revenant",
        hp: 45.0,
        attack: 7.0,
        xp: 200.0,
        aggressive: true,
        strike_seconds: 8,
        ambush: "steps out of a niche. It has been waiting.",
        glyph: "R",
        tint: "#c96a6a",
    },
    CreatureDef {
        key: "inkling",
        name: "inkling",
        hp: 10.0,
        attack: 2.0,
        xp: 20.0,
        aggressive: false,
        strike_seconds: 10,
        ambush: "peels off a page and flutters at your face.",
        glyph: "i",
        tint: "#7a7fd1",
    },
    // C5: abroad on the Long Night (21 December) and no other; what is remembered of
    // one fades half as fast again as the night's other memories (almanac.rs).
    CreatureDef {
        key: "night-moth",
        name: "night-moth",
        hp: 12.0,
        attack: 3.0,
        xp: 16.0,
        aggressive: false,
        strike_seconds: 12,
        ambush: "comes off the dark of the wall, which you had taken for the wall.",
        glyph: "m",
        tint: "#3a3f6e",
    },
    CreatureDef {
        key: "mothwing",
        name: "mothwing",
        hp: 6.0,
        attack: 1.0,
        xp: 10.0,
        aggressive: false,
        strike_seconds: 14,
        ambush: "brushes past your ear, heavy as a hand.",
        glyph: "m",
        tint: "#d8d0a0",
    },
    CreatureDef {
        key: "ragpicker",
        name: "ragpicker",
        hp: 16.0,
        attack: 3.0,
        xp: 40.0,
        aggressive: false,
        strike_seconds: 11,
        ambush: "looks up from the heap, then back down, then up again, closer.",
        glyph: "r",
        tint: "#a08a60",
    },
    CreatureDef {
        key: "drowned",
        name: "drowned",
        hp: 26.0,
        attack: 5.0,
        xp: 80.0,
        aggressive: true,
        strike_seconds: 10,
        ambush: "surfaces beside you without a ripple and takes hold.",
        glyph: "D",
        tint: "#4f8a9e",
    },
    CreatureDef {
        key: "sitter",
        name: "sitter",
        hp: 32.0,
        attack: 5.0,
        xp: 120.0,
        aggressive: true,
        strike_seconds: 9,
        ambush: "turns around in its frame, and then steps out of it.",
        glyph: "S",
        tint: "#b07aa0",
    },
    CreatureDef {
        key: "hourhand",
        name: "hourhand",
        hp: 38.0,
        attack: 6.0,
        xp: 150.0,
        aggressive: true,
        strike_seconds: 8,
        ambush: "unfolds from the works with a sound like a key turning.",
        glyph: "T",
        tint: "#d1a04a",
    },
    CreatureDef {
        key: "keeper",
        name: "keeper",
        hp: 70.0,
        attack: 9.0,
        xp: 400.0,
        aggressive: true,
        strike_seconds: 7,
        ambush: "stands. It does not remember you. It never needed to.",
        glyph: "K",
        tint: "#e0e0ee",
    },
    // The Lower Stacks, under the Archive: higher things, each with a trick of its
    // own (stacks.rs has the tricks).
    CreatureDef {
        key: "lamprey",
        name: "lamprey",
        hp: 45.0,
        attack: 7.0,
        xp: 180.0,
        aggressive: true,
        strike_seconds: 9,
        ambush: "unfastens from the underside of a shelf and fastens on you.",
        glyph: "l",
        tint: "#9aa878",
    },
    CreatureDef {
        key: "usher",
        name: "usher",
        hp: 60.0,
        attack: 8.0,
        xp: 240.0,
        aggressive: true,
        strike_seconds: 10,
        ambush: "is at your elbow in a waistcoat. \"This way, please.\"",
        glyph: "U",
        tint: "#b8a888",
    },
    CreatureDef {
        key: "censor",
        name: "censor",
        hp: 70.0,
        attack: 9.0,
        xp: 320.0,
        aggressive: true,
        strike_seconds: 9,
        ambush: "looks up from the desk and raises the stamp.",
        glyph: "C",
        tint: "#a84848",
    },
    CreatureDef {
        key: "cataloguer",
        name: "cataloguer",
        hp: 110.0,
        attack: 13.0,
        xp: 600.0,
        aggressive: false,
        strike_seconds: 8,
        ambush: "turns a page. It has your entry open.",
        glyph: "Q",
        tint: "#e8e0c0",
    },
    // The Conclave's clerks and its Sergeant of the Bar. Neither starts a fight.
    CreatureDef {
        key: "engrosser",
        name: "engrosser",
        hp: 80.0,
        attack: 7.0,
        xp: 320.0,
        aggressive: false,
        strike_seconds: 10,
        ambush: "looks up from the minutes, dips its pen, and writes down that you have arrived.",
        glyph: "E",
        tint: "#2a2a3a",
    },
    CreatureDef {
        key: "tipstaff",
        name: "tipstaff",
        hp: 140.0,
        attack: 10.0,
        xp: 600.0,
        aggressive: false,
        strike_seconds: 9,
        ambush: "lowers its staff across the rail and asks, in a voice made for a much larger room, whether you have business before the Conclave.",
        glyph: "T",
        tint: "#c0a060",
    },
    // X6, 11-20: the Court's officers. None is fought (they are OFFICERS, and the
    // Bailiff answers a raised hand in the Courtroom before it lands).
    CreatureDef { key: "crier", name: "crier", hp: 160.0, attack: 9.0, xp: 300.0, aggressive: false, strike_seconds: 10, ambush: "looks down the List, does not find you on it, and looks down it again more slowly.", glyph: "C", tint: "#b8a070" },
    CreatureDef { key: "clerk", name: "clerk", hp: 160.0, attack: 9.0, xp: 300.0, aggressive: false, strike_seconds: 10, ambush: "puts a finger on the place it had reached and looks at you over its spectacles.", glyph: "k", tint: "#a8a08a" },
    // Antics (11-21): four with rounds of their own. Not fought.
    CreatureDef { key: "lamplighter", name: "lamplighter", hp: 40.0, attack: 0.0, xp: 0.0, aggressive: false, strike_seconds: 12, ambush: "holds the pole between you, apologetically.", glyph: "L", tint: "#e0b85a" },
    CreatureDef { key: "runner", name: "runner", hp: 30.0, attack: 0.0, xp: 0.0, aggressive: false, strike_seconds: 12, ambush: "clutches its bag and runs on the spot.", glyph: "r", tint: "#c9a36a" },
    CreatureDef { key: "tinker", name: "tinker", hp: 40.0, attack: 0.0, xp: 0.0, aggressive: false, strike_seconds: 12, ambush: "rattles, at length.", glyph: "T", tint: "#9a8a6a" },
    CreatureDef { key: "census taker", name: "census taker", hp: 30.0, attack: 0.0, xp: 0.0, aggressive: false, strike_seconds: 12, ambush: "writes you down.", glyph: "c", tint: "#8e9aa6" },
    // L3: what a tended room draws. They belong to the room and are not fought.
    // C4: down the Wishing Well. It takes a story in two voices and no other
    // (`pairs.rs`), and is not worth a blow.
    CreatureDef { key: "echo", name: "echo", hp: 30.0, attack: 0.0, xp: 0.0, aggressive: false, strike_seconds: 12, ambush: "says your last word back to you, a little late.", glyph: "e", tint: "#9ab8c8" },
    CreatureDef { key: "glowworm", name: "glowworm", hp: 6.0, attack: 0.0, xp: 0.0, aggressive: false, strike_seconds: 12, ambush: "dims, and brightens again when you look away.", glyph: "g", tint: "#d8e08a" },
    CreatureDef { key: "mender", name: "mender", hp: 30.0, attack: 0.0, xp: 0.0, aggressive: false, strike_seconds: 12, ambush: "looks up from its stitching, and down again.", glyph: "m", tint: "#b89a7a" },
    CreatureDef { key: "porter", name: "porter", hp: 40.0, attack: 0.0, xp: 0.0, aggressive: false, strike_seconds: 12, ambush: "shifts its pack to the other shoulder.", glyph: "P", tint: "#8a7a5a" },
    CreatureDef { key: "bailiff", name: "bailiff", hp: 400.0, attack: 20.0, xp: 900.0, aggressive: false, strike_seconds: 8, ambush: "unfolds its arms.", glyph: "B", tint: "#5a6a8a" },
    // The Exergue District: the tapster who weighs stories, the clippers and sweaters
    // who shave what you carry, the Assayer, and the Wardens over the Purse. (D37c,
    // 11-16: the Wardens were 320 and 34; "a wall, not a goal", and David took them
    // down a little and made the Purse worth the trip.)
    // C11: who boards at the Kept House, and whoever is passing through (kept.rs).
    // Very tough, at David's word; they start nothing.
    CreatureDef { key: "housekeeper", name: "housekeeper", hp: 600.0, attack: 8.0, xp: 20.0, aggressive: false, strike_seconds: 8, ambush: "counts you once, as it counts everything, and puts down what it was carrying.", glyph: "H", tint: "#c9a05a" },
    CreatureDef { key: "watchman", name: "watchman", hp: 600.0, attack: 8.0, xp: 20.0, aggressive: false, strike_seconds: 8, ambush: "looks at the nearest clock, then at you, and finds you early for this.", glyph: "W", tint: "#7a6a9a" },
    CreatureDef { key: "cook", name: "cook", hp: 600.0, attack: 8.0, xp: 20.0, aggressive: false, strike_seconds: 8, ambush: "sets the ladle down where it will find it again, which is all the warning there is.", glyph: "K", tint: "#d0823a" },
    CreatureDef { key: "copyist", name: "copyist", hp: 600.0, attack: 8.0, xp: 20.0, aggressive: false, strike_seconds: 8, ambush: "caps its ink before anything else. Then it attends to you.", glyph: "Q", tint: "#5a8a8a" },
    CreatureDef { key: "seamster", name: "seamster", hp: 600.0, attack: 8.0, xp: 20.0, aggressive: false, strike_seconds: 8, ambush: "bites off the thread, tucks the needle into its collar, and stands.", glyph: "M", tint: "#6a9a5a" },
    CreatureDef { key: "stargazer", name: "stargazer", hp: 600.0, attack: 8.0, xp: 20.0, aggressive: false, strike_seconds: 8, ambush: "takes its eye from the skylight with real reluctance.", glyph: "G", tint: "#5a6ab0" },
    // C19: who stands at the end of the Vellum Way (vellum.rs). As tough as the house's.
    CreatureDef { key: "bearer", name: "bearer", hp: 600.0, attack: 8.0, xp: 20.0, aggressive: false, strike_seconds: 8, ambush: "closes its hands on what it is carrying before it does anything else.", glyph: "B", tint: "#6a5e4a" },
    CreatureDef { key: "traveler", name: "traveler", hp: 600.0, attack: 8.0, xp: 20.0, aggressive: false, strike_seconds: 8, ambush: "has been set on in worse places than this, and says so.", glyph: "T", tint: "#8a8a7a" },
    // C17: the shopkeep of the Souvenir Shop. It fights nobody and is worth nothing
    // felled; a bare `attack` never picks it.
    CreatureDef { key: "shopkeep", name: "shopkeep", hp: 200.0, attack: 0.0, xp: 0.0, aggressive: false, strike_seconds: 12, ambush: "puts down the duster and looks at you over its spectacles, which is all it does.", glyph: "S", tint: "#8a6a7a" },
    CreatureDef { key: "tapster", name: "tapster", hp: 150.0, attack: 12.0, xp: 400.0, aggressive: false, strike_seconds: 10, ambush: "sets down the glass it was drying and looks at you the way a scale looks at a weight.", glyph: "t", tint: "#b07a4a" },
    CreatureDef { key: "clipper", name: "clipper", hp: 45.0, attack: 8.0, xp: 150.0, aggressive: true, strike_seconds: 9, ambush: "comes along the rack with its shears open.", glyph: "c", tint: "#9aa4ad" },
    CreatureDef { key: "sweater", name: "sweater", hp: 70.0, attack: 11.0, xp: 260.0, aggressive: true, strike_seconds: 9, ambush: "steps out from behind the press, shaking a leather bag that is not empty.", glyph: "s", tint: "#a08a5a" },
    CreatureDef { key: "assayer", name: "assayer", hp: 240.0, attack: 26.0, xp: 1200.0, aggressive: false, strike_seconds: 8, ambush: "lifts the glass bell off the balance and says that it will need a sample.", glyph: "A", tint: "#c8c0b0" },
    CreatureDef { key: "warden", name: "warden", hp: 260.0, attack: 27.0, xp: 1500.0, aggressive: true, strike_seconds: 7, ambush: "does not move from the plinth, and reaches you anyway.", glyph: "W", tint: "#8a2a2a" },
    // The Wistful Trail: middling things, between the Shallows and the Stacks. The
    // sighs chatter, the footpads lighten what you carry, the picnicker's tea numbs,
    // the gardener's shears bleed, the longsight only looks.
    CreatureDef { key: "sigh", name: "sigh", hp: 12.0, attack: 2.0, xp: 25.0, aggressive: false, strike_seconds: 12, ambush: "gathers itself up out of the grass and says your name, nearly.", glyph: "y", tint: "#c8d0a0" },
    CreatureDef { key: "footpad", name: "footpad", hp: 24.0, attack: 5.0, xp: 85.0, aggressive: true, strike_seconds: 9, ambush: "drops from the bank, and another from the other bank, and both of them say good evening.", glyph: "f", tint: "#6a5a40" },
    CreatureDef { key: "picnicker", name: "picnicker", hp: 30.0, attack: 5.0, xp: 100.0, aggressive: false, strike_seconds: 10, ambush: "sets down the teapot. \"You're late,\" it says, with no mouth to say it with.", glyph: "p", tint: "#d8b890" },
    CreatureDef { key: "longsight", name: "longsight", hp: 40.0, attack: 6.0, xp: 160.0, aggressive: false, strike_seconds: 9, ambush: "unfolds a neck as long as the hill and looks at you from very close.", glyph: "L", tint: "#9ab0c8" },
    CreatureDef { key: "gardener", name: "gardener", hp: 55.0, attack: 7.0, xp: 220.0, aggressive: false, strike_seconds: 9, ambush: "straightens from the border with the shears, and the shadow of the stuck sun does not move.", glyph: "G", tint: "#6a8a4a" },
    // C9: the Drowned Wing, tide pools and amphibians. Paid on the scale of the
    // ground floor (a wisp of 8 and 2 pays 15, a ragpicker of 16 and 3 pays 40): a
    // newtling paid 30 at first, and two of them made a level of 57. Newtlings are mild; a
    // mudskipper's hop may put you through a door; a hermit's shell takes the first
    // blow; an axolotl mends by what it bites; an anemone's sting puts an arm to
    // sleep. The starfish lies across the way to the Burning Shelf and waits; its
    // strength is in its five arms (`starfish.rs`).
    CreatureDef { key: "newtling", name: "newtling", hp: 10.0, attack: 1.0, xp: 14.0, aggressive: false, strike_seconds: 12, ambush: "slides off a wet shelf and looks at you with both sides of its head.", glyph: "n", tint: "#7fae8a" },
    CreatureDef { key: "mudskipper", name: "mudskipper", hp: 18.0, attack: 3.0, xp: 42.0, aggressive: false, strike_seconds: 10, ambush: "walks up out of the puddle on its elbows, as if it had been asked.", glyph: "m", tint: "#8a7f5e" },
    CreatureDef { key: "hermit", name: "hermit", hp: 32.0, attack: 3.0, xp: 60.0, aggressive: false, strike_seconds: 11, ambush: "stands the inkwell it lives in up on six legs, and comes about slowly.", glyph: "h", tint: "#b08a6a" },
    CreatureDef { key: "axolotl", name: "axolotl", hp: 30.0, attack: 5.0, xp: 90.0, aggressive: true, strike_seconds: 9, ambush: "comes smiling out of the pool, pink as a gum, its frills opening like a book.", glyph: "x", tint: "#e3a3b4" },
    CreatureDef { key: "anemone", name: "anemone", hp: 36.0, attack: 6.0, xp: 115.0, aggressive: true, strike_seconds: 9, ambush: "does not move at all; the floor where you put your foot is what moves.", glyph: "a", tint: "#c46a8a" },
    CreatureDef { key: "starfish", name: "starfish", hp: 160.0, attack: 9.0, xp: 420.0, aggressive: false, strike_seconds: 8, ambush: "lifts one arm off the stone, the width of the door, and lets you see the underside of it.", glyph: "S", tint: "#d9824a" },
    // X5 (11-06): the library's own, on the floors between the door and the Stacks.
    // Each is as strong as what it holds (`rescale`), never as strong as you.
    CreatureDef { key: "lanternfly", name: "lanternfly", hp: 5.0, attack: 1.0, xp: 10.0, aggressive: false, strike_seconds: 12, ambush: "comes off a lantern and bumps you, once, as if by mistake.", glyph: "l", tint: "#f0d890" },
    // C13: the Branch Line's platforms. Not staff.
    CreatureDef { key: "pigeon", name: "pigeon", hp: 4.0, attack: 1.0, xp: 5.0, aggressive: false, strike_seconds: 12, ambush: "walks up to you with its hands behind its back and pecks your boot, to see.", glyph: "p", tint: "#a8a8b0" },
    CreatureDef { key: "bookworm", name: "bookworm", hp: 9.0, attack: 2.0, xp: 25.0, aggressive: false, strike_seconds: 11, ambush: "lifts its head out of a returned book, and the hole in the page is the shape of a sentence.", glyph: "w", tint: "#c8b890" },
    CreatureDef { key: "silverfish", name: "silverfish", hp: 7.0, attack: 2.0, xp: 20.0, aggressive: false, strike_seconds: 8, ambush: "runs out from between two cards, and the cards are blank where it was.", glyph: "s", tint: "#c0c8d0" },
    CreatureDef { key: "dust devil", name: "dust devil", hp: 12.0, attack: 3.0, xp: 35.0, aggressive: true, strike_seconds: 10, ambush: "comes up the stair as a column of grey and does not stop for you.", glyph: "D", tint: "#9a9280" },
    CreatureDef { key: "shelf mouse", name: "shelf mouse", hp: 10.0, attack: 2.0, xp: 30.0, aggressive: false, strike_seconds: 9, ambush: "looks up from a glove it has been living in and says something that is nearly your name.", glyph: "m", tint: "#8a7a6a" },
    // C2: the Reading Rooms, over the Archive: fought by what you tell them
    // (`reading.rs`), sized for a name holding twenty to a hundred. D37 b: they hold 20 to 50, half
    // what they first held (every tester of 11-14 left the band in a kill or two).
    CreatureDef { key: "lampmoth", name: "lampmoth", hp: 30.0, attack: 3.0, xp: 20.0, aggressive: false, strike_seconds: 12, ambush: "comes down off the shade and opens its wings over the page you were reading.", glyph: "M", tint: "#e8d8a0" },
    CreatureDef { key: "erratum", name: "erratum", hp: 28.0, attack: 4.0, xp: 28.0, aggressive: false, strike_seconds: 10, ambush: "slides out of a book on a slip of paper that says what the book should have said.", glyph: "e", tint: "#d0c0a8" },
    CreatureDef { key: "shusher", name: "shusher", hp: 34.0, attack: 5.0, xp: 35.0, aggressive: false, strike_seconds: 10, ambush: "lays a finger where a mouth would be, and the room is quieter than it was.", glyph: "S", tint: "#8a8aa0" },
    CreatureDef { key: "proofreader", name: "proofreader", hp: 36.0, attack: 4.0, xp: 40.0, aggressive: false, strike_seconds: 10, ambush: "looks up over its spectacles with the pencil already moving.", glyph: "P", tint: "#b0a890" },
    CreatureDef { key: "redactor", name: "redactor", hp: 36.0, attack: 5.0, xp: 50.0, aggressive: false, strike_seconds: 9, ambush: "uncaps the blue pencil and draws a line through the air where you are standing.", glyph: "R", tint: "#5a78b0" },
    CreatureDef { key: "custodian", name: "custodian", hp: 40.0, attack: 7.0, xp: 150.0, aggressive: true, strike_seconds: 9, ambush: "stands up from behind the counter with a ledger in one hand and the other hand empty, and the empty one is the one to watch.", glyph: "C", tint: "#5a5a6a" },
    // D177 c: under the Oubliette, a second fight of the keeper's class.
    CreatureDef {
        key: "tallier",
        name: "tallier",
        hp: 150.0,
        attack: 14.0,
        xp: 700.0,
        aggressive: true,
        strike_seconds: 7,
        ambush: "looks up from its count. It has you down already.",
        glyph: "T",
        tint: "#c8c8d8",
    },
];

/// A kind's plural: silverfish, shelf mice, lanternflies, wisps.
pub fn plural(kind: &str) -> String {
    // ("carried two dab of inks to the Threshold": the head of the phrase takes it.)
    if let Some((head, tail)) = kind.split_once(" of ") {
        return format!("{} of {tail}", plural(head));
    }
    // (Watch 155: "2 drowneds", "erratums".)
    if kind == "erratum" {
        return "errata".to_string();
    }
    if kind.ends_with("fish") || kind == "drowned" {
        kind.to_string()
    } else if let Some(stem) = kind.strip_suffix("mouse") {
        format!("{stem}mice")
    } else if let Some(stem) = kind.strip_suffix("fly") {
        format!("{stem}flies")
    } else if kind.ends_with('s') || kind.ends_with("sh") || kind.ends_with("ch") || kind == "echo"
    {
        format!("{kind}es")
    } else {
        format!("{kind}s")
    }
}

/// Base damage per round before the level bonus.
pub const BASE_ATTACK: f64 = 2.0;
/// Attack grows with the square root of level, from a low base and slowly (D11): 2
/// at nothing, 6 at 60, 8 at 100, 12 at 300, 20 at 1,000, 48 at 6,000. It was
/// 3 + √level, and two wisp chunks made a level 62 that one-cycled every hollow
/// and could not die. Before that it was a tenth of level, and a name with a few
/// hundred XP felled everything in the Lower Stacks in one hit.
pub const ATTACK_PER_ROOT_LEVEL: f64 = 0.6;
/// On death, the share of the window that goes, on a curve of level: half of
/// `level / (level + DEATH_SCALE)`, so a name holding ten loses almost nothing (a
/// newcomer may zombie-rush a censor once), one holding three hundred loses a quarter,
/// a thousand a third, and the share tends to half. It was a coin flip for one chunk
/// at any level, and death cost a 2,000-XP delver nothing it noticed.
/// Kinds a bare `attack` never picks: the Conclave's officers and the Stacks' keepers.
pub const OFFICERS: &[&str] = &[
    "shopkeep",
    "housekeeper",
    "watchman",
    "cook",
    "copyist",
    "seamster",
    "stargazer",
    "traveler",
    "bearer",
    "crier",
    "clerk",
    "bailiff",
    "tipstaff",
    "engrosser",
    "cataloguer",
    "censor",
    "usher",
    "keeper",
    "tallier",
    "sitter",
    "hourhand",
    "tapster",
    "assayer",
    "warden",
];
/// A kill pays what the creature held, at most the delver's level plus this.
pub const KILL_PAY_OVER_LEVEL: f64 = 60.0;

/// D43 (David, 11-17: "boss fights in general should be an even split for everyone
/// who engaged"): the kinds built as work for several names. A kill of one is
/// shared evenly among the names that landed a blow on it since it was last whole
/// (the party of 11-17 cut the starfish's arms one, two and one, and the name whose
/// blow took the last had all 300 of it). Falling, retreating or being elsewhere
/// when it comes apart forfeits nothing.
pub const BOSSES: &[&str] = &["starfish", "warden", "assayer"];

pub fn is_boss(kind: &str) -> bool {
    BOSSES.contains(&kind)
}

/// The names that have landed a blow on this boss since it was last whole.
pub fn strikers(world: &World, creature: EntityId) -> Vec<String> {
    world
        .store
        .entity(creature)
        .and_then(|e| e.components.get(CREATURE))
        .and_then(|c| c.fields.get("struck_by"))
        .and_then(|f| match f {
            Field::Plain(Value::Array(a)) => Some(
                a.iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect(),
            ),
            _ => None,
        })
        .unwrap_or_default()
}

/// A blow of `actor`'s is about to land on `creature`, which has `hp_before`: on a
/// boss it is written down. A blow on a whole one begins the list again.
/// D146 a: a helper whose blows took less of it than this has no share.
const HELPER_FLOOR: f64 = 0.1;
/// D146 b: what a kill two names struck pays over, shared as the rest is.
const COMPANY_OVER: f64 = 1.2;
/// D60 b: the least of an ordinary creature's memory its feller is paid.
pub const FELLER_FLOOR: f64 = 0.25;

/// D62 b: a name was told its next blow could be its last, in this fight.
pub const EDGE_WARNED: &str = "disremembered.edge_warned";

fn struck(
    world: &mut World,
    actor: &str,
    creature: EntityId,
    _kind: &str,
    hp_before: f64,
    dmg: f64,
) -> Result<(), String> {
    // Watch 33: this was written down for a boss only, so the word to the feller
    // and the striker of an ordinary creature (which reads the same list) never
    // came. It is kept for every kind; only a boss's memory is shared by it.
    let max = plain_num(world, creature, CREATURE, "max_hp").unwrap_or(f64::MAX);
    // D60 b: and how much each took, for the feller's share.
    {
        let mut m = if hp_before >= max - 0.01 {
            serde_json::Map::new()
        } else {
            match world
                .store
                .entity(creature)
                .and_then(|e| e.components.get(CREATURE))
                .and_then(|c| c.fields.get("dmg_by"))
            {
                Some(Field::Plain(Value::Object(o))) => o.clone(),
                _ => serde_json::Map::new(),
            }
        };
        let had = m.get(actor).and_then(Value::as_f64).unwrap_or(0.0);
        m.insert(actor.to_string(), json!(had + dmg.min(hp_before).max(0.0)));
        world
            .record(
                Actor::Driver,
                StoreEvent::FieldSet {
                    id: creature,
                    component: CREATURE.into(),
                    field: "dmg_by".into(),
                    value: Value::Object(m),
                },
            )
            .map_err(|e| e.to_string())?;
    }
    let mut by = if hp_before >= max - 0.01 {
        Vec::new()
    } else {
        strikers(world, creature)
    };
    if by.iter().any(|n| n == actor) && hp_before < max - 0.01 {
        return Ok(());
    }
    by.retain(|n| n != actor);
    by.push(actor.to_string());
    world
        .record(
            Actor::Driver,
            StoreEvent::FieldSet {
                id: creature,
                component: CREATURE.into(),
                field: "struck_by".into(),
                value: json!(by),
            },
        )
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// "you, Gnarwhal and Gneiss": the sharers of a kill, the one told first.
fn sharers_said(names: &[String], me: &str) -> String {
    let mut all = vec!["you".to_string()];
    all.extend(names.iter().filter(|n| *n != me).cloned());
    match all.len() {
        1 => all.remove(0),
        2 => all.join(" and "),
        n => format!("{} and {}", all[..n - 1].join(", "), all[n - 1]),
    }
}
pub const DEATH_SHARE_MAX: f64 = 0.5;
/// The halving by falls of a night stops here: a quarter of the first fall's share.
pub const FALL_FLOOR: f64 = 0.25;
pub const DEATH_SCALE: f64 = 300.0;
/// Something was lost to a death: `{citizen, lost: [{chunk, source, value}], share}`.
pub const DIED: &str = "disremembered.died";
/// Whether a room is one that hunts: what it spawns strikes whoever stays.
pub fn room_hunts(world: &World, room: EntityId) -> bool {
    let key = plain_str(world, room, super::ROOM, "key").unwrap_or("");
    super::rooms::ROOMS
        .iter()
        .find(|r| r.key == key)
        .and_then(|r| r.spawn)
        .and_then(|sp| def_by_key(sp.0))
        .is_some_and(|d| d.aggressive)
}

/// Whether this name's fight waits three minutes for it and not twenty seconds.
pub fn waits_long(world: &World, actor: &str) -> bool {
    idle_after(world, actor) == IDLE_UNHURRIED_MS
}

/// Whether a name stands where what it fights cannot strike it: farther off than
/// the creature reaches, on the grid.
pub fn beyond_reach(world: &World, citizen: EntityId, creature: EntityId) -> bool {
    if !super::grid::on() {
        return false;
    }
    let kind = plain_str(world, creature, CREATURE, "name").unwrap_or("");
    super::grid::off(world, citizen, creature) > super::grid::reach(kind)
}

/// A creature came apart under a name's blow (R250: a second `attack` aimed at it by
/// id in the same message is told so).
pub const FELLED: &str = "disremembered.felled";

/// Whether `actor`'s next kill is past the hour's count that pays in full.
pub fn over_kill_cap(world: &World, actor: &str) -> bool {
    let now = world.now().0;
    // (Watch 156, a hunter: "you are past the kills an hour that pay in full"
    // beside "kill 27 of the 30": the standing's kills were left out here.)
    let cap = super::conclave::statute(world, "kill_cap") as usize
        + super::hunter::RUNG_KILLS * super::hunter::rung(world, actor);
    super::lately::events(world, FELLED)
        .iter()
        .filter(|e| e.kind == FELLED && e.payload["by"] == actor && now - e.at.0 < 3_600_000)
        .count()
        >= cap
}

/// How many other names have struck `creature` since it was last whole.
pub fn others_struck(world: &World, creature: EntityId, actor: &str) -> usize {
    match world
        .store
        .entity(creature)
        .and_then(|e| e.components.get(CREATURE))
        .and_then(|c| c.fields.get("dmg_by"))
    {
        Some(Field::Plain(Value::Object(o))) => o
            .iter()
            .filter(|(k, v)| *k != actor && v.as_f64().unwrap_or(0.0) > 0.0)
            .count(),
        _ => 0,
    }
}

/// The share of the window a death costs at this level.
pub fn death_share(level: f64) -> f64 {
    DEATH_SHARE_MAX * level.max(0.0) / (level.max(0.0) + DEATH_SCALE)
}
/// Seconds between arriving in a room and an aggressive creature noticing you.
/// An ambush comes this many seconds after an arrival, at the earliest and latest.
/// What a name at a keyboard has on top of that, coming into a room.
pub const ARRIVAL_GRACE_S: i64 = 10;
pub const AMBUSH_SECONDS_LOW: i64 = 2;
pub const AMBUSH_SECONDS_HIGH: i64 = 8;
/// A respawn lands between these fractions of the room's figure.
pub const RESPAWN_LOW: f64 = 0.6;
pub const RESPAWN_HIGH: f64 = 1.6;
/// A creature's own strike lands between these fractions of its figure.
pub const STRIKE_LOW: f64 = 0.5;
pub const STRIKE_HIGH: f64 = 1.5;

pub const JOB_RESPAWN: &str = "disremembered.respawn";
pub const JOB_STRIKE: &str = "disremembered.strike";
pub const JOB_AMBUSH: &str = "disremembered.ambush";
pub const NARRATIVE: &str = "disremembered.narrative";

/// Something that happened to a citizen while they were not typing. The text port
/// prints it after their next command; the browser client polls for it.
pub fn narrate(world: &mut World, actor: &str, text: impl Into<String>) {
    // What a name is told names memories and things by what they are called,
    // not by their numbers (`called`).
    let text = super::called::humanize(world, &text.into());
    let _ = world.note(Actor::Driver, NARRATIVE, json!({"to": actor, "text": text}));
}

/// S10 a: one line for several hearers is one event, addressed to all of them
/// (`to` a list), not an event apiece: a `say` in a room of forty wrote forty-one
/// events and a `tell` seventy-six, and a tenth of a crowd's commands wrote half
/// its log. One hearer is written as it always was.
pub fn narrate_many(world: &mut World, to: &[String], text: impl Into<String>) {
    match to {
        [] => {}
        [one] => narrate(world, one, text),
        many => {
            let text = super::called::humanize(world, &text.into());
            let _ = world.note(Actor::Driver, NARRATIVE, json!({"to": many, "text": text}));
        }
    }
}

/// Whether an event's `to` is this name, alone or among several.
pub fn addressed(payload: &Value, actor: &str) -> bool {
    match &payload["to"] {
        Value::String(s) => s == actor,
        Value::Array(a) => a.iter().any(|v| v.as_str() == Some(actor)),
        _ => false,
    }
}

/// Something happened near `entity` that everyone present in its room should hear.
pub fn narrate_room(world: &mut World, entity: EntityId, text: &str) {
    narrate_room_but(world, entity, text, None);
}

/// As [`narrate_room`], but not to `except`: one's own act is in the reply already,
/// and "Thimbleweed picks up grave dust" told to Thimbleweed read as someone else.
pub fn narrate_others(world: &mut World, entity: EntityId, text: &str, except: &str) {
    narrate_room_but(world, entity, text, Some(except));
}

pub(super) fn narrate_room_but(
    world: &mut World,
    entity: EntityId,
    text: &str,
    except: Option<&str>,
) {
    let Some(room) = world.store.entity(entity).and_then(|e| e.parent) else {
        return;
    };
    let present: Vec<String> = world
        .store
        .children(room)
        .filter(|e| e.kind == "citizen" && super::presence::is_here(world, e.id))
        .filter_map(|e| e.owner.clone())
        .filter(|o| except != Some(o.as_str()))
        .collect();
    narrate_many(world, &present, text);
}

fn creature_def(world: &World, creature: EntityId) -> Option<&'static CreatureDef> {
    plain_str(world, creature, CREATURE, "name").and_then(def)
}

/// Whether a creature ambushes: its own field when it has one (a hybrid, or a mutant
/// that turned), else its kind's.
pub(crate) fn is_aggressive(world: &World, creature: EntityId) -> bool {
    // D131 a: one that has come up for a name it felled hunts nobody while it waits.
    if super::death::waiting_up(world, creature).is_some() {
        return false;
    }
    match world
        .store
        .entity(creature)
        .and_then(|e| e.components.get(CREATURE))
        .and_then(|c| c.fields.get("aggressive"))
    {
        Some(Field::Plain(Value::Bool(b))) => *b,
        // X14 (D116 a): and by the hour, for the five kinds that turn with the light.
        _ => creature_def(world, creature)
            .is_some_and(|d| super::daynight::hunting(world, d.key, d.aggressive)),
    }
}

/// How a creature announces an ambush: its own line, else its kind's, else a plain one.
fn ambush_line(world: &World, creature: EntityId) -> String {
    match world
        .store
        .entity(creature)
        .and_then(|e| e.components.get(CREATURE))
        .and_then(|c| c.fields.get("ambush"))
    {
        Some(Field::Plain(Value::String(s))) => s.clone(),
        _ => creature_def(world, creature)
            .map(|d| d.ambush.to_string())
            .unwrap_or_else(|| "comes at you.".to_string()),
    }
}

fn def(key: &str) -> Option<&'static CreatureDef> {
    CREATURES.iter().find(|c| c.key == key)
}

/// Creatures in a room: `(id, name, hp, max_hp)`.
pub fn creatures_in(world: &World, room: EntityId) -> Vec<(EntityId, String, f64, f64)> {
    world
        .store
        .children(room)
        .filter(|e| e.kind == "creature")
        .map(|e| {
            (
                e.id,
                plain_str(world, e.id, CREATURE, "name")
                    .unwrap_or("?")
                    .to_string(),
                plain_num(world, e.id, CREATURE, "hp").unwrap_or(0.0),
                plain_num(world, e.id, CREATURE, "max_hp").unwrap_or(0.0),
            )
        })
        .collect()
}

/// D21 b: a second kind that lives in a room beside its own: `(room key, creature,
/// how many)`. It refills on the room's own respawn. The Stacks' small kinds, met
/// above the stair where a name under a hundred can learn what they do.
pub const ALSO: &[(&str, &str, usize)] =
    &[("archive", "bookworm", 1), ("cistern", "silverfish", 1)];

/// Every kind the room keeps, with its figure: its own, then any second.
pub fn kinds_of(world: &World, room: EntityId) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    if let Some(key) = plain_str(world, room, SPAWN, "creature") {
        out.push((
            key.to_string(),
            plain_num(world, room, SPAWN, "count").unwrap_or(0.0) as usize,
        ));
    }
    let rkey = plain_str(world, room, super::ROOM, "key").unwrap_or("");
    for (r, kind, n) in ALSO {
        if *r == rkey {
            out.push((kind.to_string(), *n));
        }
    }
    // X14 (D119 a): by night the Fogbank's fog holds a wisp more.
    if rkey == "fogbank" && super::daynight::dark(world) {
        if let Some(first) = out.first_mut() {
            first.1 += 1;
        }
    }
    out
}

/// Whether the room is below its figure for any kind it keeps (the unnamed count).
fn short(world: &World, room: EntityId) -> bool {
    let here = creatures_in(world, room);
    kinds_of(world, room).iter().any(|(key, count)| {
        here.iter()
            .filter(|c| {
                &c.1 == key
                    && (key == super::starfish::KIND || super::mind::name(world, c.0).is_none())
            })
            .count()
            < *count
    })
}

/// Fill the room to its count now, each kind it keeps. Respawn jobs call this;
/// nothing else does.
pub fn fill(world: &mut World, room: EntityId) -> Result<usize, StoreError> {
    let mut spawned = 0;
    for (key, count) in kinds_of(world, room) {
        spawned += fill_kind(world, room, key, count)?;
    }
    Ok(spawned)
}

fn fill_kind(
    world: &mut World,
    room: EntityId,
    key: String,
    count: usize,
) -> Result<usize, StoreError> {
    let Some(d) = def(&key) else { return Ok(0) };
    // One refill in six brings one more than the room's figure: the fog has two
    // wisps, mostly, and now and then three. (Never fewer: a room below its figure
    // is what a boot refills, and a short room would refill forever.) A room
    // already at its figure is left as it is.
    // A named creature is someone's, not the room's stock (the Watch of 11-06 found
    // the fog's two wisps both named by the Docent and nothing to strike): only the
    // unnamed count toward the figure, so a room with pilots in it still refills.
    // Its own kind, unnamed: a stranger that wandered in (a born "ragg" on the
    // Downward Stair) held the dust devil's one slot for a night.
    // (But the starfish is one, named or not: it took a name from a fall on 11-16,
    // and the Court grew a second to lie across the same door.)
    let have = creatures_in(world, room)
        .iter()
        .filter(|c| {
            c.1 == key && (key == super::starfish::KIND || super::mind::name(world, c.0).is_none())
        })
        .count()
        // Antics: and its own that are out for a stroll (the room is still their
        // home, and would restock behind them on every boot).
        + world
            .store
            .of_kind("creature")
            .filter(|e| {
                e.parent != Some(room)
                    && plain_num(world, e.id, CREATURE, "stroll_at").is_some()
                    && super::life::home_of(world, e.id) == Some(room)
                    && plain_str(world, e.id, CREATURE, "name") == Some(key.as_str())
            })
            .count();
    // Not from empty: a boot fills every room to its figure exactly (the test worlds
    // count on it), and the extra comes on a refill of a room partly cleared.
    let count = if have > 0 && have < count && world.roll(6) == 0 {
        count + 1
    } else {
        count
    };
    let mut spawned = 0;
    let mut last = None;
    for _ in have..count {
        let c = spawn_one(world, room, d)?;
        // D145 b: with two names awake, it may be the world's twofold.
        let _ = super::company::arrived(world, room, c, d.key);
        last = Some(c);
        spawned += 1;
    }
    // R77: an arrival is said to whoever stands here, in the room's own terms (the
    // fog gives up a wisp; the rest come in from the next room along).
    if let Some(c) = last {
        let from = super::rooms::exits_of(world, room)
            .into_iter()
            .next()
            .and_then(|(_, to)| plain_str(world, to, super::ROOM, "name").map(str::to_string));
        // R168: "shapes: 2 wisps" over a `look` with one (or three, a named one
        // beside them). The line counts what came, and then what stands here.
        let standing = creatures_in(world, room)
            .iter()
            .filter(|c| c.1 == key)
            .count();
        let line = match (key.as_str(), from) {
            ("wisp", _) => format!(
                "The fog gives up {}: {} wisp{}{}.",
                if spawned == 1 { "a shape" } else { "shapes" },
                if spawned == 1 {
                    "a".to_string()
                } else {
                    spawned.to_string()
                },
                if spawned == 1 { "" } else { "s" },
                if standing == spawned {
                    String::new()
                } else {
                    format!(
                        "; {standing} stand{} here now",
                        if standing == 1 { "s" } else { "" }
                    )
                }
            ),
            (k, Some(place)) => format!(
                "Something comes in from {place}: {}.",
                if spawned == 1 {
                    // ("a inkling")
                    format!(
                        "{} {k}",
                        if k.starts_with(['a', 'e', 'i', 'o', 'u']) {
                            "an"
                        } else {
                            "a"
                        }
                    )
                } else {
                    format!("{spawned} {}", plural(k))
                }
            ),
            (k, None) => format!("Something arrives: a {k}."),
        };
        narrate_room(world, c, &line);
    }
    Ok(spawned)
}

/// X5: a creature is as strong as what it holds. Its hit points and attack grow
/// with its own level (the memory in it), never with the visitor's: a wisp fed to
/// its name is a harder fight than a wisp, and a richer kill. Hit points scale from
/// the figure it was spawned with (kept as `base_hp`), by a half at 75 and double
/// at 150; attack by one for every 75 held. The wound keeps its proportion.
pub fn rescale(world: &mut World, creature: EntityId) -> Result<(), CommandError> {
    let Some(kind) = plain_str(world, creature, CREATURE, "name").map(str::to_string) else {
        return Ok(());
    };
    // D44: a starfish is sized arm by arm, each by its own tally.
    if kind == super::starfish::KIND {
        return super::starfish::resize(world, creature);
    }
    let Some(d) = def(&kind) else { return Ok(()) };
    let level = super::mind::level(world, creature);
    let old_max = plain_num(world, creature, CREATURE, "max_hp").unwrap_or(d.hp);
    let base = plain_num(world, creature, CREATURE, "base_hp");
    let base_hp = base.unwrap_or(old_max);
    let new_max = (base_hp * (1.0 + level / 150.0)).round();
    let new_attack = (d.attack + (level / 75.0).floor()).max(1.0);
    let attack = plain_num(world, creature, CREATURE, "attack").unwrap_or(d.attack);
    // R107: what it holds, as a read field beside hp and attack (the level is
    // computed; `observe` had no way to it).
    let holding_now = plain_num(world, creature, CREATURE, "holding").unwrap_or(-1.0);
    let holding = level.round();
    if base.is_some()
        && (new_max - old_max).abs() < 0.5
        && (attack - new_attack).abs() < 0.5
        && (holding_now - holding).abs() < 0.5
    {
        return Ok(());
    }
    let hp = plain_num(world, creature, CREATURE, "hp").unwrap_or(old_max);
    let new_hp = if old_max > 0.0 {
        ((hp * new_max / old_max) * 10.0).round() / 10.0
    } else {
        new_max
    };
    let mut changes = BTreeMap::new();
    changes.insert("base_hp".into(), Field::Plain(json!(base_hp)));
    changes.insert("max_hp".into(), Field::Plain(json!(new_max)));
    changes.insert("hp".into(), Field::Plain(json!(new_hp.min(new_max))));
    changes.insert("attack".into(), Field::Plain(json!(new_attack)));
    changes.insert("holding".into(), Field::Plain(json!(holding)));
    super::bindery::set_fields(world, Actor::Driver, creature, CREATURE, changes).map(|_| ())
}

/// One creature of this kind, here.
pub(crate) fn spawn_one(
    world: &mut World,
    room: EntityId,
    d: &CreatureDef,
) -> Result<EntityId, StoreError> {
    let id = world.store.allocate_id();
    world.record(
        Actor::Driver,
        StoreEvent::EntityCreated {
            id,
            kind: "creature".into(),
            owner: None,
            parent: Some(room),
            scopes: vec![],
        },
    )?;
    // No two of a kind are quite alike: hit points within a fifth of the figure,
    // worth within a quarter. `look` shows the hit points, so a careful fighter can
    // pick the weaker one; the worth is found out at the end.
    // D22 (a): a tenth either way, so what it holds, not the roll, is what the hit
    // points say.
    let hp = (super::jitter(world, d.hp, super::facts::HP_LOW, super::facts::HP_HIGH) * 10.0)
        .round()
        / 10.0;
    let xp = (super::jitter(world, d.xp, super::facts::XP_LOW, super::facts::XP_HIGH)
        * super::economy::rate(world, "worth"))
    .round();
    let mut fields = BTreeMap::new();
    fields.insert("name".into(), Field::Plain(json!(d.name)));
    fields.insert("hp".into(), Field::Plain(json!(hp)));
    fields.insert("max_hp".into(), Field::Plain(json!(hp)));
    fields.insert("base_hp".into(), Field::Plain(json!(hp)));
    fields.insert("attack".into(), Field::Plain(json!(d.attack)));
    fields.insert("xp".into(), Field::Plain(json!(xp)));
    world.record(
        Actor::Driver,
        StoreEvent::ComponentSet {
            id,
            component: CREATURE.into(),
            fields,
        },
    )?;
    world.record(
        Actor::Driver,
        StoreEvent::ComponentSet {
            id,
            component: super::SPRITE.into(),
            fields: super::sprite_fields(d.glyph, d.tint, d.key),
        },
    )?;
    Ok(id)
}

/// A creature kind by the name its memories carry ("wisp", "dust devil").
pub fn def_by_name(name: &str) -> Option<&'static CreatureDef> {
    CREATURES.iter().find(|c| c.name == name)
}

thread_local! {
    /// C2: a telling in flight: the damage `story` worked out for the blow `attack`
    /// is about to strike, and what a proofreader adds to its answer.
    static TELLING: std::cell::Cell<Option<f64>> = const { std::cell::Cell::new(None) };
    static TELL_BACK: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) };
}

/// Run `f` (an `attack`) with the blow a telling struck in place of the blade's.
pub(crate) fn with_telling<R>(dmg: f64, back: f64, f: impl FnOnce() -> R) -> R {
    TELLING.with(|c| c.set(Some(dmg)));
    TELL_BACK.with(|c| c.set(back));
    let out = f();
    TELLING.with(|c| c.set(None));
    TELL_BACK.with(|c| c.set(0.0));
    out
}

/// A creature kind by key.
pub(crate) fn def_by_key(key: &str) -> Option<&'static CreatureDef> {
    def(key)
}

/// Schedule the room's refill after its respawn interval, unless one is pending.
fn schedule_respawn(world: &mut World, room: EntityId) -> Result<(), String> {
    let secs = plain_num(world, room, SPAWN, "respawn_seconds").unwrap_or(60.0);
    // Between three fifths and eight fifths of the figure: a room refills "in a
    // couple of minutes", never on the minute.
    let secs = (super::jitter(world, secs, RESPAWN_LOW, RESPAWN_HIGH)
        * super::economy::rate(world, "respawn")) as i64;
    // D81 c: the statute `respawn_crowd`: a room refills sooner for each name awake
    // beyond the first (at nothing, its default, a crowd changes nothing).
    let crowd = super::conclave::statute(world, "respawn_crowd");
    let secs = if crowd > 0.0 {
        let others = super::conclave::crowd(world).saturating_sub(1) as f64;
        ((secs as f64) / (1.0 + crowd * others)).max(10.0) as i64
    } else {
        secs
    };
    // R75: the Wardens are longer coming back each time the Purse is taken.
    let secs = if plain_str(world, room, super::ROOM, "key") == Some("purse-room") {
        (secs as f64 * super::exergue::taking_stretch(world)) as i64
    } else {
        secs
    };
    let due = world.now().plus(foxing_time::Duration::seconds(secs));
    world
        .schedule_once(JOB_RESPAWN, due, json!({"room": room.0}), |p| {
            p["room"] == room.0
        })
        .map(|_| ())
}

/// At boot: every room below its count gets a refill job due now, unless one is pending.
pub fn ensure_spawns(world: &mut World) -> Result<(), String> {
    let rooms: Vec<EntityId> = world
        .store
        .of_kind("room")
        .filter(|e| e.components.contains_key(SPAWN))
        .map(|e| e.id)
        .collect();
    for room in rooms {
        if short(world, room) {
            let now = world.now();
            world.schedule_once(JOB_RESPAWN, now, json!({"room": room.0}), |p| {
                p["room"] == room.0
            })?;
        }
        // Creatures from before sprites existed get one; citizens standing here when the
        // driver comes up are noticed, as if they had just walked in.
        let unsprited: Vec<EntityId> = creatures_in(world, room)
            .into_iter()
            .filter(|(id, _, _, _)| {
                world
                    .store
                    .entity(*id)
                    .is_some_and(|e| !e.components.contains_key(super::SPRITE))
                    || super::sprite_is_old(world, *id)
            })
            .map(|c| c.0)
            .collect();
        for id in unsprited {
            if let Some(d) = creature_def(world, id) {
                world
                    .record(
                        Actor::Driver,
                        StoreEvent::ComponentSet {
                            id,
                            component: super::SPRITE.into(),
                            fields: super::sprite_fields(d.glyph, d.tint, d.key),
                        },
                    )
                    .map_err(|e| e.to_string())?;
            }
        }
        notice_everyone(world, room)?;
    }
    Ok(())
}

/// Every citizen in the room who is not already fighting gets noticed by what hunts there.
pub fn notice_everyone(world: &mut World, room: EntityId) -> Result<(), String> {
    let citizens: Vec<(String, EntityId)> = world
        .store
        .children(room)
        .filter(|e| e.kind == "citizen")
        .filter_map(|e| e.owner.clone().map(|o| (o, e.id)))
        .collect();
    for (actor, citizen) in citizens {
        if engaged_with(world, citizen).is_none() && super::presence::is_here(world, citizen) {
            on_arrival(world, &actor, citizen, room)?;
        }
    }
    Ok(())
}

/// "It strikes on its own every ten seconds or so while you stand here, typing or
/// not." Said when a fight begins, so the clock is no surprise.
fn clock_line(world: &mut World, creature: EntityId, actor: &str) -> String {
    let secs = creature_def(world, creature)
        .map(|d| d.strike_seconds)
        .unwrap_or(10);
    if through_the_gate(world, actor) {
        // (Watch 54: after a shove into a room of three, "It" was nobody.)
        let who = match super::mind::name(world, creature) {
            Some(_) => super::mind::display(world, creature),
            None => format!("The {}", super::mind::display(world, creature)),
        };
        return format!("{who} answers each move you make with one of its own, and strikes at no other time. A read is free. `retreat` ends it.");
    }
    if by_turns(world, actor)
        && !super::find_citizen(world, actor)
            .is_some_and(|f| in_reading_rooms(world, f.citizen) && !spared(world, f.citizen))
    {
        let who = match super::mind::name(world, creature) {
            Some(_) => super::mind::display(world, creature),
            None => format!("The {}", super::mind::display(world, creature)),
        };
        return format!("{who} answers each move you make with one of its own, and waits while you think. A read is free. `retreat` ends it.");
    }
    if super::find_citizen(world, actor)
        .is_some_and(|f| in_reading_rooms(world, f.citizen) && !spared(world, f.citizen))
    {
        return "In the Reading Rooms it strikes only in answer: to a telling, or to a blade. Take the time the words want; `retreat` ends the fight.".to_string();
    }
    if unhurried(world, actor) {
        // Said whole once a session; after that the fight's own lines carry it
        // (it stood, forty-seven words, between the two blows of every first round).
        let said = super::find_citizen(world, actor)
            .is_some_and(|f| !first_this_session(world, actor, f.citizen, "unhurried_said"));
        if said {
            return "It strikes back only when you strike; `retreat` ends the fight.".to_string();
        }
        return "It strikes back only when you strike, while your first hour lasts (or until you reach level 100): take your time, and read. After that it stops waiting its turn. `retreat` ends the fight.".to_string();
    }
    format!("It hits back when hit, and every {secs} seconds or so on principle, typing or not; retreat ends that.")
}

/// A creature's hit points as "left": whole, except under one, where "0 left" and
/// still standing read as a lie; then a decimal.
pub fn left_said(hp: f64) -> String {
    if hp > 0.0 && hp < 1.0 {
        // Under one and not down: said in words, since every other figure is whole
        // ("6/6" hit for 6 and "(0.1 left)" read as a fault; its hit points are 6.1).
        "a sliver".to_string()
    } else {
        // Halves go up: "{:.0}" rounds a half to the even number, so 19.5 read
        // "20 left" and 12.5 "12 left" in one fight.
        format!("{:.0}", (hp + 0.5).floor())
    }
}

thread_local! {
    /// What a hunter's "has seen you" line is, while a walk is holding it to say first.
    static SEEN: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// A walk asks for the "has seen you" line to be held, and takes it after arriving.
pub fn hold_seen() {
    SEEN.with(|s| *s.borrow_mut() = Some(String::new()));
}
pub fn take_seen() -> Option<String> {
    SEEN.with(|s| s.borrow_mut().take())
        .filter(|s| !s.is_empty())
}

/// A citizen has arrived in a room: anything aggressive there will notice them soon.
pub fn on_arrival(
    world: &mut World,
    actor: &str,
    citizen: EntityId,
    room: EntityId,
) -> Result<(), String> {
    if let Some(said) = fire_closes(world, citizen) {
        narrate(world, actor, said);
    }
    // L1k (David, 12-17): the keeper stands up for each name on that name's own
    // clock, so one name cannot empty it for all. Where the room is the keeper's
    // and none stands, it stands up now for a name that has not felled it within
    // its clock.
    if kinds_of(world, room).iter().any(|k| k.0 == KEEPER_KIND)
        && !creatures_in(world, room).iter().any(|c| c.1 == KEEPER_KIND)
        && plain_num(world, citizen, super::CITIZEN, "keeper_at")
            .map_or(true, |t| world.now().0 as f64 - t >= KEEPER_OWN_MS as f64)
        && fill(world, room).map_err(|e| e.to_string())? > 0
    {
        narrate(
            world,
            actor,
            "The keeper stands up: another name felled it a little while ago, and it stands up for each name on that name's own clock.",
        );
    }
    arrival(world, actor, citizen, room, false)
}

/// L1g (David, 12-17: "L1e to L1k: all of them"): a wound is a choice and not a
/// wait. A bite that will not close does close at the Watch-fire, on arriving or
/// on a `rest` there (a bandage closes it anywhere, and the clock in time). What
/// to say of it, where a bite was open.
/// Whether a bite of `citizen`'s is still open (see `fire_closes`).
pub fn bleeding(world: &World, citizen: EntityId) -> bool {
    let now = world.now().0 as f64;
    plain_num(world, citizen, BODY, "bleed_until").is_some_and(|u| u > now)
}

pub fn fire_closes(world: &mut World, citizen: EntityId) -> Option<String> {
    let now = world.now().0 as f64;
    plain_num(world, citizen, BODY, "bleed_until").filter(|&u| u > now)?;
    let at_fire = world
        .store
        .entity(citizen)
        .and_then(|e| e.parent)
        .and_then(|r| super::plain_str(world, r, super::ROOM, "key"))
        .is_some_and(|k| k == "watch-fire");
    if !at_fire {
        return None;
    }
    world
        .record(
            Actor::Driver,
            StoreEvent::FieldSet {
                id: citizen,
                component: BODY.into(),
                field: "bleed_until".into(),
                value: json!(0),
            },
        )
        .ok()?;
    let cid = citizen.0;
    let _ = world.cancel(JOB_STAUNCH, |p| p["citizen"] == cid);
    let _ = recurve_mending(world, citizen);
    Some("The Watch-fire closes the bite: the bleeding stops, and you mend again (and four times as fast here).".to_string())
}

/// Logging in where something hunts is arriving, as far as it is concerned; but what
/// had noticed already does not notice again. (Watch 59, the gate: every message is
/// a login, and "3 sighs have seen you" came with the arrival and again with the
/// next message, eleven seconds on.)
pub fn on_login(
    world: &mut World,
    actor: &str,
    citizen: EntityId,
    room: EntityId,
) -> Result<(), String> {
    arrival(world, actor, citizen, room, true)
}

fn arrival(
    world: &mut World,
    actor: &str,
    citizen: EntityId,
    room: EntityId,
    again: bool,
) -> Result<(), String> {
    // C9: a room of the Drowned Wing starts its water clock on whoever comes in, by
    // any door (a walk, a shove, a waking); any other room stops one.
    super::tide::on_arrival(world, actor, citizen, room)?;
    leave_by_level(world, actor, citizen);
    hour_over(world, actor, citizen);
    // The room may mend you at its own pace (the Closet): the curve follows the room.
    recurve_mending(world, citizen).map_err(|e| e.to_string())?;
    let hunters: Vec<EntityId> = creatures_in(world, room)
        .into_iter()
        .filter(|(id, _, _, _)| is_aggressive(world, *id))
        .map(|c| c.0)
        .collect();
    // D96 a: and the room's first line says which of them have seen you.
    if !hunters.is_empty() && !spared(world, citizen) {
        let noticing: Vec<EntityId> = hunters
            .iter()
            .copied()
            .filter(|c| {
                !(again
                    && world.jobs.has(JOB_AMBUSH, |p| {
                        p["creature"] == c.0 && p["citizen"] == citizen.0
                    }))
                    && !super::mind::shaken(world, *c)
                    // (Watch 173, the gate, three times: "The hollow has seen you.
                    // Its first blow is 12 seconds off or more", in the reply in
                    // which that hollow had struck: what a name is fighting has
                    // no first blow to come.)
                    && engaged_with(world, citizen) != Some(*c)
                    && !super::mind::keepers(world, *c).iter().any(|k| k == actor)
                    && !super::mind::told_by(world, *c, actor)
                    && !super::errand::did_for(world, *c, actor)
            })
            .collect();
        let mut seen: Vec<String> = noticing
            .iter()
            .filter_map(|c| super::mind::name(world, *c))
            .collect();
        seen.sort();
        // Watch 58: "Brannock and the hollow have seen you", of Brannock and two
        // hollows. The unnamed are counted by their kind.
        let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
        for c in noticing
            .iter()
            .filter(|c| super::mind::name(world, **c).is_none())
        {
            *kinds
                .entry(
                    plain_str(world, *c, CREATURE, "name")
                        .unwrap_or("creature")
                        .to_string(),
                )
                .or_default() += 1;
        }
        let many = noticing.len() > 1;
        seen.extend(kinds.into_iter().map(|(k, n)| {
            if n == 1 {
                format!("the {k}")
            } else {
                format!("{n} {}", plural(&k))
            }
        }));
        if !seen.is_empty() {
            let mut line = match seen.len() {
                1 | 2 => seen.join(" and "),
                n => format!("{} and {}", seen[..n - 1].join(", "), seen[n - 1]),
            };
            if let Some(f) = line.get(..1) {
                line = format!("{}{}", f.to_uppercase(), &line[1..]);
            }
            let said = format!(
                "{line} {} seen you. Its first blow is {} seconds off or more: attack first, or leave before it lands. `travel` leaves by the door you name; `retreat` leaves by a door the dice pick. Once the first blow lands, only `retreat` leaves, and a read is free.",
                if many { "have" } else { "has" },
                ARRIVAL_GRACE_S + AMBUSH_SECONDS_LOW
            )
            .replace(if many { "Its first blow is" } else { "\u{0}" }, "Their first blows are");
            // (Watch 47: said after the room's text, it was below the fold of a phone
            // and read after the first blow. A walk takes it and says it first.)
            let held = SEEN.with(|s| {
                let mut s = s.borrow_mut();
                if s.is_some() {
                    *s = Some(said.clone());
                    true
                } else {
                    false
                }
            });
            if !held {
                narrate(world, actor, said);
            }
        }
    }
    for creature in hunters {
        // Each hunter picks its own moment, two to eight seconds in.
        // D55 (David, 11-21): a person at a keyboard has a few seconds more on coming
        // into a room, to read it before the first blow (one was at 16 of 30 before
        // the first key).
        // D96 a (David, 12-06): and so has everyone, by whatever door they play: six
        // testers of three Watches took the first blow before they could act.
        let grace = ARRIVAL_GRACE_S;
        let secs = grace
            + AMBUSH_SECONDS_LOW
            + world.roll((AMBUSH_SECONDS_HIGH - AMBUSH_SECONDS_LOW + 1) as u32) as i64;
        let due = world.now().plus(foxing_time::Duration::seconds(secs));
        world.schedule_once(
            JOB_AMBUSH,
            due,
            json!({"creature": creature.0, "citizen": citizen.0, "actor": actor}),
            |p| p["creature"] == creature.0 && p["citizen"] == citizen.0,
        )?;
    }
    Ok(())
}

pub const JOB_IDLE: &str = "disremembered.idle";

/// How long a silence in a fight is before it is taken for an absence: longer where
/// nothing strikes on its own (a name in its leave, the Reading Rooms).
fn idle_after(world: &World, actor: &str) -> i64 {
    // (Watch 125, a phone under level 100: two minutes' silence and still in the
    // fight. By turns a first hour's fight costs what any does, and steps back as any.)
    // (Watches 150 and 151, four seats: twenty seconds stepped a thumb out of a
    // fight by telling with the sheet open, twice in an hour: a telling of thirty
    // words is not typed in twenty seconds.) What is fought by telling waits, as
    // this function's first line has always said of the Reading Rooms.
    let telling = super::find_citizen(world, actor)
        .and_then(|f| engaged_with(world, f.citizen))
        .and_then(|c| plain_str(world, c, CREATURE, "name").map(super::reading::is_told))
        .unwrap_or(false);
    if telling || (unhurried(world, actor) && !by_turns(world, actor)) {
        IDLE_UNHURRIED_MS
    } else {
        IDLE_STEPS_BACK_MS
    }
}

/// D98 a, D101 a: a fight with no word from its name for twenty seconds is stepped
/// back from, at no parting blow. Whether it was.
fn idle_steps_back(
    world: &mut World,
    actor: &str,
    citizen: EntityId,
    creature: EntityId,
) -> Result<bool, String> {
    let after = idle_after(world, actor);
    if engaged_with(world, citizen) != Some(creature)
        || !world
            .last_spoke(actor)
            .is_some_and(|t| world.now().0 - t.0 >= after)
    {
        return Ok(false);
    }
    let from = super::mind::display(world, creature);
    let slow = unhurried(world, actor);
    leave_fight(world, actor, citizen)?;
    // (Watch 188, a phone on a patchy signal: back after twenty-two seconds, "the
    // page shows the room, no word that I stepped back".) Kept for a page that is
    // not there to hear it: see `hold_on_login`.
    away_set(
        world,
        citizen,
        "stepped_back",
        json!({"from": from, "at": world.now().0}),
    );
    away_set(
        world,
        citizen,
        "away_until",
        json!(world.now().0 + AWAY_LASTS_MS),
    );
    narrate(
        world,
        actor,
        // (Watch 52: "What hunts lets you be" of a moth that hunts nothing; and the
        // blows that landed inside the half minute went unsaid.)
        format!(
            "No word from you for {}, so you stepped back from {from}, free of charge: no parting blow. {}",
            // (Watch 133: "for three minutes" after thirty seconds.)
            if slow && after >= 120_000 { "three minutes" } else { "twenty seconds" },
            if super::rooms::room_of(world, citizen).and_then(|r| hunter_in(world, r)).is_some() {
                "What hunts here lets you be until you move or strike, twenty minutes at most."
            } else {
                "Nothing here comes after you: strike again or walk on when you like."
            }
        ) + &{
            // (Watches 129 and 130, a newcomer at an engrosser: "(48/83" then
            // "(71/83" three minutes on: "it mends while I rest; nowhere told".)
            let (h, m) = (
                plain_num(world, creature, CREATURE, "hp").unwrap_or(0.0),
                plain_num(world, creature, CREATURE, "max_hp").unwrap_or(0.0),
            );
            if h > 0.0 && h < m - 0.5 {
                format!(
                    " It has {h:.0} of {m:.0} and mends while no one fights it, about {:.0} a minute (a body of yours mends faster: whole in about three).",
                    (m / (STACKS_MEND_MS as f64 / 60_000.0)).max(1.0)
                )
            } else {
                String::new()
            }
        },
    );
    let _ = world.note(
        Actor::Driver,
        STEPPED_BACK,
        json!({"by": actor, "from": from, "idle": true}),
    );
    Ok(true)
}

/// The creature will strike on its own while the fight lasts.
fn schedule_strike(
    world: &mut World,
    actor: &str,
    citizen: EntityId,
    creature: EntityId,
) -> Result<(), String> {
    // Watch 53: the step back came with the creature's next blow after twenty
    // seconds, which is anywhere from twenty to thirty-five, and two hunters timed
    // twenty-five and found themselves still in the fight. It has a clock of its own:
    // twenty seconds from the last word, to the second.
    arm_idle(world, actor, citizen, creature)?;
    let secs = creature_def(world, creature)
        .map(|d| d.strike_seconds)
        .unwrap_or(10);
    // Half to one and a half times its figure: "every ten seconds or so".
    let secs = super::jitter(world, secs as f64, STRIKE_LOW, STRIKE_HIGH).round() as i64;
    let due = world
        .now()
        .plus(foxing_time::Duration::seconds(secs.max(1)));
    // L1b b: when that blow is due, for the picture's bar that fills toward it. (Not
    // by turns, where a creature strikes in answer and on no clock.)
    if !by_turns(world, actor) {
        let fight = world
            .store
            .entity(citizen)
            .and_then(|e| e.components.get(BODY))
            .and_then(|c| c.fields.get("fight"))
            .and_then(|f| match f {
                Field::Plain(v) if v["creature"] == creature.0 => Some(v.clone()),
                _ => None,
            });
        if let Some(mut v) = fight {
            v["next_from"] = json!(world.now().0);
            v["next_at"] = json!(due.0);
            world
                .record(
                    Actor::Driver,
                    StoreEvent::FieldSet {
                        id: citizen,
                        component: BODY.into(),
                        field: "fight".into(),
                        value: v,
                    },
                )
                .map_err(|e| e.to_string())?;
        }
    }
    world
        .schedule_once(
            JOB_STRIKE,
            due,
            json!({"creature": creature.0, "citizen": citizen.0, "actor": actor}),
            |p| p["creature"] == creature.0 && p["citizen"] == citizen.0,
        )
        .map(|_| ())
}

#[cfg(test)]
pub fn end_leave(world: &mut World, actor: &str, citizen: EntityId) {
    let mut changes = BTreeMap::new();
    changes.insert(
        "grace_ended".to_string(),
        Field::Plain(json!(world.now().0)),
    );
    super::set_citizen_fields(world, actor, citizen, changes).unwrap();
}

/// R258 (David, 11-19: option a): a name still in its leave, at a keyboard, is not
/// struck by the clock. A wisp struck every 12 seconds while a newcomer read, and a
/// first fight was at 1 of 30 before its second line was typed. A creature strikes
/// back when struck, and that is all, until the hour is out or level 100 is reached.
pub fn unhurried(world: &World, actor: &str) -> bool {
    !through_the_gate(world, actor)
        && super::find_citizen(world, actor)
            .is_some_and(|f| spared(world, f.citizen) || in_reading_rooms(world, f.citizen))
}

/// D74 b (David, 12-05): in the Reading Rooms nothing strikes on its own. A blow
/// answers a telling or a blade, as it does through the gate: a telling is a
/// minute's writing, and the Watch sent up the stair fell ten times with the page
/// shut or a sentence half written.
pub fn in_reading_rooms(world: &World, citizen: EntityId) -> bool {
    world
        .store
        .entity(citizen)
        .and_then(|e| e.parent)
        .is_some_and(|r| super::reading::is_room(world, r))
}

/// Whether a name's last door has a keyboard behind it (the play page, the text port).
pub fn at_a_keyboard(world: &World, actor: &str) -> bool {
    matches!(world.door_of(actor), Some("session") | Some("terminal"))
}

/// Whether a name's last door was the gate or MCP: an agent writing messages, with
/// no clock of its own between them.
pub fn through_the_gate(world: &World, actor: &str) -> bool {
    matches!(world.door_of(actor), Some("gate") | Some("mcp"))
}

#[cfg(test)]
thread_local! {
    /// The suite's fights at a keyboard were written on a creature's clock: a test
    /// that is about turns turns them on.
    pub static TURNS_IN_TESTS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// D169 b (David, 12-15: "d169:b"; Watch 123, three seats of four: "its next blow is
/// a heavy one (up to 13)" and "hits you for 13" in one reply): a fight is by turns
/// everywhere. A creature strikes in answer to a move (a blow, a step, a telling, a
/// thing used) and at no other time: not on a clock, not at a read, not at a line
/// the world refused. It was so through the gate already, reads apart.
pub fn by_turns(world: &World, actor: &str) -> bool {
    #[cfg(test)]
    {
        through_the_gate(world, actor) || TURNS_IN_TESTS.with(|c| c.get())
    }
    #[cfg(not(test))]
    {
        let _ = (world, actor);
        true
    }
}

/// What is read and not done: a creature answers none of these.
pub const READS: &[&str] = &[
    // (Watch 178, the gate, three of three: `more` in a fight was answered by a
    // blow, under "send the statement more to read it, at no cost".)
    "more",
    "look",
    "read",
    "map",
    "where",
    "wants",
    "mine",
    "figure",
    "chunks",
    "satchel",
    "recipes",
    "board",
    "time",
    "statutes",
    "palace",
    "session",
    "messages",
    "news",
    "tales",
    "docket",
    "log",
    "help",
    "commands",
    "check",
    "almanac",
    "letters",
    "petitions",
    "slips",
    "recipe",
    "observe",
    "deeds",
    "repute",
    "bestiary",
    "ladder",
    "hunt",
    "audience",
    "pieces",
    "stance",
    "lore",
    "waiting",
    "brief",
    "company",
    "level",
    "next",
    "tutorial",
    "say",
    "quit",
    "login",
    // (Watches 186 and 187, a phone on a patchy signal: hit points lost on 23 of
    // 23 reloads in a fight, one of them a fall, "with no blow line anywhere";
    // none on 9 out of one. The page says `away` by itself as it goes dark (D93 b:
    // "at no parting blow"), once as it hides and once as it closes, and since
    // D169 b each was a move, answered by a blow into a reply no page was left to
    // show. A page going dark is no move.)
    "away",
];

thread_local! {
    /// A round whose words go into the reply that asked for it, and are not told again.
    pub static QUIET_ROUND: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// D190 (David, 12-22): `retreat` leaves the room. Set by the tests that fight
    /// on in the room they fought in, and by nothing in the world.
    pub static STAND: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// One round of the creature against the citizen, narrated: `None` when the fight is
/// not on (gone, moved, disengaged), else whether it ended the fight (a death, a
/// trick that moved someone). The clock's strike and the gate's per-statement
/// round are both this.
pub fn round(
    world: &mut World,
    curves: &super::Curves,
    creature: EntityId,
    citizen: EntityId,
    actor: &str,
) -> Result<Option<(bool, String)>, String> {
    let same_room = world.store.entity(creature).and_then(|c| c.parent)
        == world.store.entity(citizen).and_then(|c| c.parent);
    if !same_room
        || engaged_with(world, citizen) != Some(creature)
        || !super::presence::is_here(world, citizen)
    {
        return Ok(None);
    }
    // (Watches 122 to 125, five seats: "is not itself yet and cannot be struck for
    // 3m 44s", and it went on striking: "it cannot be struck but still strikes. I
    // found no way out of that"; two falls.) What cannot be struck does not strike:
    // the fight is over, and nothing is owed for leaving it.
    if by_turns(world, actor) && super::mind::shaken_for(world, creature).is_some() {
        let who = match super::mind::name(world, creature) {
            Some(_) => super::mind::display(world, creature),
            None => format!("The {}", super::mind::display(world, creature)),
        };
        leave_fight(world, actor, citizen)?;
        let said = format!("{who} is not itself yet: it cannot be struck, and it strikes no one. The fight is over, and you are free to walk.");
        if !QUIET_ROUND.with(|c| c.get()) {
            narrate(world, actor, said.clone());
        }
        return Ok(Some((true, said)));
    }
    // (Watch 66, a keyboard: "Coldharbour the revenant hits you for 9" in the
    // answer to a blow, and "The revenant hits you for 8" on the clock: read as a
    // second revenant joining every round. The one that strikes is called what
    // the blow before called it.)
    let cname = match super::mind::name(world, creature) {
        Some(_) => super::mind::display(world, creature),
        None => format!(
            "The {}",
            plain_str(world, creature, CREATURE, "name").unwrap_or("?")
        ),
    };
    let (taken, dead) = creature_strikes(world, creature, citizen).map_err(|e| e.to_string())?;
    if dead {
        let f = super::find_citizen(world, actor).ok_or("citizen vanished")?;
        let d = die(world, actor, &f, Some(creature)).map_err(|e| e.to_string())?;
        let said = format!("{cname} {}. You go down.{}", hit_said(taken), d.said());
        narrate(world, actor, said.clone());
        return Ok(Some((true, said)));
    }
    let (trick, over) = super::stacks::trick(world, curves, creature, citizen, actor)?;
    // R204: the same warning an attack's round gives, on the blow a `rest`, a `mine`
    // or any other statement draws (a faller went from 30 to 0 on those, unwarned).
    let warn = match next_blow(world, citizen, creature) {
        // (Watch 148, the gate: said four times of a gardener three to five cells
        // off, which reaches two: "nothing landed on 5 moves".) A blow that cannot
        // reach is not the last of anyone.
        Some((least, most)) if !over && hp(world, citizen) <= most && !beyond_reach(world, citizen, creature) => format!(
            " Its next blow could be your last (it hits {:.0}\u{2013}{:.0}): every move you make here draws one (a step, a thing used, `retreat`; a read is free): make none after a blow that you would not make at one hit point.{}",
            least,
            most,
            edge_clock(world, citizen, creature)
        ),
        _ => String::new(),
    };
    let said = format!(
        "{cname} {}.{}{warn}",
        hit_said(taken),
        trick.map(|t| format!(" {t}")).unwrap_or_default()
    );
    if !QUIET_ROUND.with(|c| c.get()) {
        narrate(world, actor, said.clone());
    }
    Ok(Some((over, said)))
}

/// The gate's round: after a statement from a name that came through the gate, the
/// creature it is fighting strikes once. Not after `attack` (its round has the
/// strike back in it) or `retreat`.
pub fn gate_round(
    world: &mut World,
    curves: &super::Curves,
    actor: &str,
    verb: &str,
) -> Result<Option<String>, String> {
    // (`step` answers for itself: alone it is a read, and with a cell the round is in
    // its own reply.)
    // (Watch 125, a keyboard: `rest` in a fight, "Nothing mends in a fight", and
    // two blows for the one line; `out`, refused, and a 13 that felled.)
    if matches!(
        verb,
        "attack" | "retreat" | "step" | "rest" | "travel" | "home" | "leave" | "dig"
    ) || READS.contains(&verb)
        || !by_turns(world, actor)
    {
        return Ok(None);
    }
    let Some(f) = super::find_citizen(world, actor) else {
        return Ok(None);
    };
    let Some(creature) = engaged_with(world, f.citizen) else {
        return Ok(None);
    };
    // C2: a telling is the round, its answer already in it.
    if verb == "story"
        && plain_str(world, creature, CREATURE, "name").is_some_and(super::reading::is_told)
        && super::mind::name(world, creature).is_none()
    {
        return Ok(None);
    }
    let out = round(world, curves, creature, f.citizen, actor).map(|r| r.map(|(_, said)| said));
    if matches!(out, Ok(Some(_))) {
        ROUND_DONE.with(|c| c.set(true));
    }
    out
}

thread_local! {
    /// Whether a move's answer has been struck in this passage. (Watch 166, a
    /// phone: one tap of "Turn the key" in a fight, and two blows, the second the
    /// heavy one just shown. The gate's passage answered the move and the session
    /// answered it again: every move in a fight that was not a blow, a step or a
    /// retreat drew two at a keyboard and on a phone.)
    pub static ROUND_DONE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The step back after silence, set from a name's last word: twenty seconds, to the
/// second. (Watch 124, a keyboard at 3 of 41: "I waited 25 s and was still in it".
/// It was set again by the clock's own strike, and under D169 b no clock strikes:
/// it is set by every line a name in a fight sends.)
pub fn arm_idle(
    world: &mut World,
    actor: &str,
    citizen: EntityId,
    creature: EntityId,
) -> Result<(), String> {
    if !through_the_gate(world, actor) {
        if let Some(t) = world.last_spoke(actor) {
            let due = foxing_time::Timestamp(t.0 + idle_after(world, actor) + 250);
            if due.0 > world.now().0 {
                world.schedule_once(
                    JOB_IDLE,
                    due,
                    json!({"creature": creature.0, "citizen": citizen.0, "actor": actor, "at": t.0}),
                    |p| p["citizen"] == citizen.0 && p["at"] == t.0,
                )?;
            }
        }
    }
    Ok(())
}

/// The fight is over for this citizen: no more strikes come.
pub(crate) fn end_fight(world: &mut World, citizen: EntityId) -> Result<(), String> {
    // (Watch 121, the gate: a fight's first blow was a sweep "never shown", and a
    // heavy one after "its next is still a light one": what a creature showed in a
    // fight that ended stood in the next. A fight that ends takes it along.)
    let stale = world
        .store
        .entity(citizen)
        .and_then(|e| e.components.get(BODY))
        .and_then(|c| c.fields.get("fight"))
        .and_then(|f| match f {
            Field::Plain(v) if v["next"].is_string() || v["stepped"] == json!(true) => {
                Some(v.clone())
            }
            _ => None,
        });
    if let Some(v) = stale {
        world
            .record(
                Actor::Driver,
                StoreEvent::FieldSet {
                    id: citizen,
                    component: BODY.into(),
                    field: "fight".into(),
                    value: json!({"creature": v["creature"], "taken": v["taken"], "rounds": v["rounds"]}),
                },
            )
            .map_err(|e| e.to_string())?;
    }
    if super::grid::on() {
        let was = world
            .store
            .entity(citizen)
            .and_then(|e| e.components.get(BODY))
            .and_then(|c| c.fields.get("fight"))
            .and_then(|f| match f {
                Field::Plain(v) => v["creature"].as_u64(),
                _ => None,
            });
        if let Some(c) = was {
            super::grid::rest(world, citizen, EntityId(c));
        }
    }
    world.cancel(JOB_STRIKE, |p| p["citizen"] == citizen.0)?;
    world.cancel(JOB_AMBUSH, |p| p["citizen"] == citizen.0)?;
    world.cancel(JOB_IDLE, |p| p["citizen"] == citizen.0)?;
    Ok(())
}

/// A citizen leaves a fight without a blow: gone quiet, the room disremembers them.
pub(crate) fn leave_fight(world: &mut World, actor: &str, citizen: EntityId) -> Result<(), String> {
    if let Some(creature) = engaged_with(world, citizen) {
        mend(world, creature).map_err(|e| e.to_string())?;
        set_engaged(world, actor, citizen, None).map_err(|e| e.to_string())?;
    }
    end_fight(world, citizen)
}

/// A creature of the Stacks left standing is whole again by the next time: a
/// newcomer with an attack of three felled a censor in four trips and three deaths,
/// the censor keeping every wound between them. The ground floor's creatures keep
/// their wounds, as they always have; the Stacks keep their own.
/// A creature's hit points, set by a trick (a leech mends by its bite).
pub(crate) fn set_creature_hp(
    world: &mut World,
    creature: EntityId,
    value: f64,
) -> Result<(), String> {
    world
        .record(
            Actor::Driver,
            StoreEvent::FieldSet {
                id: creature,
                component: CREATURE.into(),
                field: "hp".into(),
                value: json!(value),
            },
        )
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// A fight ended with the creature standing: it keeps its wounds, and mends on the
/// world's clock (`regen`), at the Clocktower's `mend` rate. Nothing is instant any
/// more: a 75-hit-point censor whole again between visits could not be worn down by
/// a thirty-hit-point name, and a wisp whole again the moment you died was what made
/// dying cheaper than retreating. The wound is the balance lever now.
pub(crate) fn mend(world: &mut World, _creature: EntityId) -> Result<(), StoreError> {
    let _ = ensure_regen(world);
    Ok(())
}

/// How long a Stacks creature takes to mend from nothing to whole at rate 1.0; the
/// ground floor's kinds take the same. (R70: ten minutes in the Stacks made the two-stand
/// censor unwinnable, since a body is whole from nothing in twelve.)
pub const STACKS_MEND_MS: i64 = 20 * 60 * 1000;
pub const GROUND_MEND_MS: i64 = 20 * 60 * 1000;
/// The old one-shot mend, kept so a job already in the log replays without complaint.
pub const JOB_MEND: &str = "disremembered.mend";
/// The creatures' mending, every minute: each wounded creature nobody is fighting
/// mends by the time since the last pass; a named one below half walks to succor.
pub const JOB_REGEN: &str = "disremembered.regen";
pub const REGEN_EVERY_MS: i64 = 60 * 1000;
/// A named creature this hurt (a share of its hit points) goes looking for succor.
pub const SUCCOR_BELOW: f64 = 0.5;
/// A creature mended: `{creature, kind, name, room, from, to}`; a creature walking to
/// succor or home: `{creature, name, from, to, via, why}`. Public.
pub const SUCCORED: &str = "disremembered.succored";

/// Striking: a strike lands [`HIT_BASE`] of the time, less while shaken. Three in
/// four (D11; it was nine in ten).
pub const HIT_BASE: f64 = 0.75;
/// A name that just woke at the Threshold is shaken: its strikes land this much less
/// often at the moment of waking, the penalty falling on a parabola to nothing
/// as the shaking passes (half gone at three tenths of the time).
pub const SHAKEN_PENALTY: f64 = 0.5;
/// How long the shaking lasts: this per fall of the night, so a name that keeps
/// dying is shaken longer each time, up to [`SHAKEN_MAX_MS`].
pub const SHAKEN_PER_FALL_MS: i64 = 5 * 60 * 1000;
pub const SHAKEN_MAX_MS: i64 = 30 * 60 * 1000;

/// How shaken a body is now: the penalty to its hit chance and the time left, or
/// nothing once it has steadied.
pub fn shaken(world: &World, citizen: EntityId) -> Option<(f64, i64)> {
    let woke = plain_num(world, citizen, BODY, "woke_at")? as i64;
    let lasts = plain_num(world, citizen, BODY, "shaken_ms")? as i64;
    let t = world.now().0 - woke;
    if lasts <= 0 || t < 0 || t >= lasts {
        return None;
    }
    let x = 1.0 - t as f64 / lasts as f64;
    Some((SHAKEN_PENALTY * x * x, lasts - t))
}

/// The chance a strike lands, 0 to 1.
pub fn to_hit(world: &World, citizen: EntityId) -> f64 {
    (hit_base(world, citizen) - shaken(world, citizen).map(|(p, _)| p).unwrap_or(0.0))
        .clamp(0.05, 1.0)
}

/// C21: what a plain bandage or a poultice in the pocket gives back when a blow
/// leaves its bearer under a third of itself (a surgeon's gives twenty).
pub const PLAIN_BANDAGE_MENDS: f64 = 8.0;
/// C21: what a short sword in the hand adds to a blow's chance.
pub const SWORD_HIT: f64 = 0.05;
/// D35: by a second-tier lantern's light a strike lands nine in ten.
pub const HIT_LIT: f64 = 0.9;
fn hit_base(world: &World, citizen: EntityId) -> f64 {
    if super::craft::carries_fine(world, citizen, "lantern").is_some()
        || super::tending::lit(world, citizen)
    {
        HIT_LIT
    } else if super::daynight::unlit(world, citizen) {
        // X14 (D117 a): out of doors by night with nothing to see by.
        super::daynight::HIT_UNLIT
    } else if super::craft::carries(world, citizen, "sword").is_some() {
        // C21: a hunter's short sword, in the hand.
        HIT_BASE + SWORD_HIT
    } else {
        HIT_BASE
    }
}

/// L1g: a name shaken by a fall is steady again when it fells something that took
/// this many of its blows or more, as it is sized: a fight of its own, and not a
/// wait.
pub const STEADY_BLOWS: u32 = 3;

/// D181 b (David, 12-20: "d181:b"): a kill pays this at the least where the
/// fight was the name's own size (`own_fight`), and never more than the creature
/// held; past the hour's count of kills paid in full as well (D182 a). Watch 146: at the sizing of 6 a kill past level 100 came to 1 or 2, the
/// fade took half a level a minute, and three seats stood still between 140 and
/// 230.
pub const OWN_FIGHT_LEAST: f64 = 3.0;

/// A fight of a name's own size: the creature, whole, stands `STEADY_BLOWS` of
/// the name's blows or more.
pub fn own_fight(creature_whole: f64, level: f64) -> bool {
    creature_whole >= STEADY_BLOWS as f64 * (attack_for_level(level) + 1.0)
}

/// What a kill sized to `sized` pays out of `held`, and whether the floor made it.
pub fn kill_least(sized: f64, held: f64, creature_whole: f64, level: f64) -> (f64, bool) {
    if sized < OWN_FIGHT_LEAST && held > sized && own_fight(creature_whole, level) {
        (OWN_FIGHT_LEAST.min(held), true)
    } else {
        (sized, false)
    }
}

/// Steadies a shaken name that has felled a fight of its own. What to say of it.
pub fn steadied(
    world: &mut World,
    citizen: EntityId,
    creature_whole: f64,
    level: f64,
) -> Option<String> {
    shaken(world, citizen)?;
    if !own_fight(creature_whole, level) {
        return None;
    }
    world
        .record(
            Actor::Driver,
            StoreEvent::FieldSet {
                id: citizen,
                component: BODY.into(),
                field: "shaken_ms".into(),
                value: json!(0),
            },
        )
        .ok()?;
    Some(" That was a fight of your own, and it steadies you: you are shaken no longer, and your strikes land as they did.".to_string())
}

/// "Shaken: 4 strikes in 10 land, steadying over 3m 20s", or nothing.
pub fn shaken_said(world: &World, citizen: EntityId) -> Option<String> {
    let (_, left) = shaken(world, citizen)?;
    let hit = to_hit(world, citizen);
    Some(format!(
        "Shaken from the fall: {}, steadying over {}, or at once when you fell a fight of your own size (a creature that, whole, would stand {STEADY_BLOWS} of your hardest blows).",
        // R186: a quarter was said as "3 strikes in 10" beside the guide's "one in four".
        if (hit * 4.0 - 1.0).abs() < 0.04 {
            "1 strike in 4 lands".to_string()
        } else {
            format!("{} strikes in 10 land", (hit * 10.0).round() as i64)
        },
        human(left)
    ))
}

/// Whoever is fighting this creature, if anyone.
pub fn fought_by(world: &World, creature: EntityId) -> Option<EntityId> {
    world
        .store
        .of_kind("citizen")
        .find(|e| plain_num(world, e.id, BODY, "engaged").map(|v| v as u64) == Some(creature.0))
        .map(|e| e.id)
}

/// Rooms where a body mends faster: the Cartographer's Closet, and any room with a
/// basin standing in it.
pub fn healing_rooms(world: &World) -> Vec<EntityId> {
    world
        .store
        .of_kind("room")
        .filter(|e| {
            super::plain_str(world, e.id, super::ROOM, "name") == Some(CLOSET)
                || super::craft::fixture_of(world, e.id, "basin").is_some()
        })
        .map(|e| e.id)
        .collect()
}

pub(crate) fn ensure_regen(world: &mut World) -> Result<(), String> {
    let due = world.now().plus(foxing_time::Duration(REGEN_EVERY_MS));
    let now = world.now().0;
    world
        .schedule_once(JOB_REGEN, due, json!({"last": now}), |_| true)
        .map(|_| ())
}

/// One pass of the creatures' mending: `elapsed` since the last. The count mended.
pub fn regen(world: &mut World, elapsed_ms: i64) -> Result<usize, String> {
    let rate = super::economy::rate(world, "mend");
    // The wounded, and the whole ones still walking home from succor.
    let wounded: Vec<(EntityId, f64, f64, String)> = world
        .store
        .of_kind("creature")
        .filter_map(|e| {
            let max = plain_num(world, e.id, CREATURE, "max_hp")?;
            let hp = plain_num(world, e.id, CREATURE, "hp").unwrap_or(max);
            let away = e
                .components
                .get(CREATURE)
                .and_then(|c| c.fields.get("succor"))
                .is_some_and(|f| matches!(f, Field::Plain(v) if v["away"] == true));
            (hp < max - 1e-9 || away).then(|| {
                (
                    e.id,
                    hp,
                    max,
                    super::plain_str(world, e.id, CREATURE, "name")
                        .unwrap_or("")
                        .to_string(),
                )
            })
        })
        .collect();
    let mut n = 0;
    for (creature, hp, max, kind) in wounded {
        if fought_by(world, creature).is_some() {
            continue;
        }
        if hp >= max - 1e-9 {
            // Whole, and on its way home.
            succor_step(world, creature, hp, max)?;
            continue;
        }
        // D34: a starfish does not mend by the minute; it grows an arm back in twenty.
        if kind == super::starfish::KIND {
            if super::starfish::regrow(world, creature)? {
                n += 1;
            }
            continue;
        }
        let whole_ms = if super::stacks::TRICKS.iter().any(|(k, _)| *k == kind) {
            STACKS_MEND_MS
        } else {
            GROUND_MEND_MS
        };
        let room = world.store.entity(creature).and_then(|e| e.parent);
        // In a healing room a creature mends as a body does there: the Closet's pace
        // or a basin's, against the kind's own figure, whichever is quicker.
        let place = room
            .map(|r| {
                if super::plain_str(world, r, super::ROOM, "name") == Some(CLOSET) {
                    CLOSET_HP_PER_SECOND / super::MAX_HP
                } else if super::craft::fixture_of(world, r, "basin").is_some() {
                    BASIN_PACE / MEND_WHOLE_S
                } else {
                    0.0
                }
            })
            .unwrap_or(0.0);
        let per_ms = (1.0 / whole_ms as f64).max(place / 1000.0) * rate;
        let gained = max * per_ms * elapsed_ms as f64;
        let after = (hp + gained).min(max);
        world
            .record(
                Actor::Driver,
                StoreEvent::FieldSet {
                    id: creature,
                    component: CREATURE.into(),
                    field: "hp".into(),
                    // R122: rounded to a tenth, then held under the maximum (a
                    // kindled ragg of 12.85 stood at "12.9/12.8").
                    value: json!(((after * 10.0).round() / 10.0).min(max)),
                },
            )
            .map_err(|e| e.to_string())?;
        n += 1;
        // A named creature below half knows where succor is, or finds out, and goes;
        // whole again, it goes home.
        if super::mind::name(world, creature).is_some() {
            succor_step(world, creature, after, max)?;
        }
    }
    Ok(n)
}

/// A smart creature's errand to mend: below [`SUCCOR_BELOW`] of its hit points it
/// walks a room a minute toward the nearest healing room (one it remembers from
/// before, else the nearest it can route to), mends there, and walks home when whole.
/// It remembers the room it found (`succor` on the creature) for next time.
fn succor_step(world: &mut World, creature: EntityId, hp: f64, max: f64) -> Result<(), String> {
    let Some(here) = world.store.entity(creature).and_then(|e| e.parent) else {
        return Ok(());
    };
    let name = super::mind::display(world, creature);
    let succor = world
        .store
        .entity(creature)
        .and_then(|e| e.components.get(CREATURE))
        .and_then(|c| c.fields.get("succor"))
        .and_then(|f| match f {
            Field::Plain(v) if v.is_object() => Some(v.clone()),
            _ => None,
        });
    let going_home = succor.as_ref().is_some_and(|s| s["away"] == true);
    let healing = healing_rooms(world);
    let at_succor = healing.contains(&here);
    let whole = hp >= max - 0.5;
    // Whole and away: home.
    if going_home && whole {
        let Some(home) = succor
            .as_ref()
            .and_then(|s| s["home"].as_u64())
            .map(EntityId)
        else {
            return Ok(());
        };
        if here == home {
            return remember_succor(
                world,
                creature,
                succor.map(|mut s| {
                    s["away"] = json!(false);
                    s
                }),
            );
        }
        if let Some(path) = super::errand::route(world, here, home) {
            if let Some(via) = path.first() {
                return walk(world, creature, here, via, "home");
            }
        }
        return remember_succor(
            world,
            creature,
            succor.map(|mut s| {
                s["away"] = json!(false);
                s["home"] = json!(here.0);
                s
            }),
        );
    }
    if hp / max >= SUCCOR_BELOW && !going_home {
        return Ok(());
    }
    if at_succor {
        // Mending here; remember the place.
        let mut s = succor.unwrap_or_else(|| json!({"home": here.0}));
        if s["room"].as_u64() != Some(here.0) {
            s["room"] = json!(here.0);
            s["found_at"] = json!(world.now().0);
            let _ = world.note(
                Actor::Driver,
                SUCCORED,
                json!({"creature": creature.0, "name": name, "room": here.0, "why": "mending"}),
            );
        }
        s["away"] = json!(true);
        return remember_succor(world, creature, Some(s));
    }
    // Where to: the room it remembers, else the nearest healing room by route.
    let remembered = succor
        .as_ref()
        .and_then(|s| s["room"].as_u64())
        .map(EntityId)
        .filter(|r| healing.contains(r));
    let target = match remembered {
        Some(r) => super::errand::route(world, here, r).map(|p| (r, p)),
        None => healing
            .iter()
            .filter_map(|&r| super::errand::route(world, here, r).map(|p| (r, p)))
            .min_by_key(|(_, p)| p.len()),
    };
    let Some((_, path)) = target else {
        return Ok(());
    };
    let Some(via) = path.first() else {
        return Ok(());
    };
    let mut s = succor.unwrap_or_else(|| json!({}));
    if !going_home {
        s["home"] = json!(here.0);
        s["away"] = json!(true);
        remember_succor(world, creature, Some(s))?;
    }
    walk(world, creature, here, via, "succor")
}

/// For `look`: the named creatures whose home this room is, away mending.
pub fn away_mending(world: &World, room: EntityId) -> Vec<String> {
    world
        .store
        .of_kind("creature")
        .filter(|e| e.parent != Some(room))
        .filter_map(|e| {
            let s = match e.components.get(CREATURE)?.fields.get("succor")? {
                Field::Plain(v) if v["away"] == true && v["home"].as_u64() == Some(room.0) => v,
                _ => return None,
            };
            let name = super::mind::name(world, e.id)?;
            let kind = super::plain_str(world, e.id, CREATURE, "name").unwrap_or("creature");
            let at = e
                .parent
                .and_then(|r| super::plain_str(world, r, super::ROOM, "name"))
                .unwrap_or("somewhere");
            let where_ = if s["room"].as_u64().map(EntityId) == e.parent {
                format!("mending in {at}")
            } else {
                format!("on its way, in {at}")
            };
            Some(format!(
                "{name} the {kind} went off hurt, to mend; it is {where_}, and comes back whole."
            ))
        })
        .collect()
}

fn remember_succor(world: &mut World, creature: EntityId, s: Option<Value>) -> Result<(), String> {
    let mut changes = BTreeMap::new();
    changes.insert("succor".into(), Field::Plain(s.unwrap_or(Value::Null)));
    super::bindery::set_fields(world, Actor::Driver, creature, CREATURE, changes)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// A creature takes a door on its own: the rooms on both sides hear it.
fn walk(
    world: &mut World,
    creature: EntityId,
    from: EntityId,
    via: &str,
    why: &str,
) -> Result<(), String> {
    let name = super::mind::display(world, creature);
    let from_where = match super::building::opposite_of(via) {
        "back" | "out" if !matches!(via, "in" | "out") => format!("through {via}"),
        opp => format!("from the {opp}"),
    };
    let (leave, arrive) = if why == "home" {
        // R169: one that goes home unmended says so at both doors.
        match still_hurt(world, creature) {
            Some(hurt) => (
                format!("{name} goes {via}, the way it came, {hurt}."),
                format!("{name} comes back {from_where}, {hurt}."),
            ),
            None => (
                format!("{name} goes {via}, mended, the way it came."),
                format!("{name} comes back {from_where}, whole again."),
            ),
        }
    } else {
        (
            format!("{name} limps off {via}, toward somewhere it remembers it can mend."),
            format!("{name} comes in {from_where}, hurt, looking for somewhere to mend."),
        )
    };
    walk_said(world, creature, from, via, why, &leave, &arrive, SUCCORED)
}

/// R169: a wounded creature that arrives is said to be one ("a wisp drifts in at
/// 0.3/8.3" read as a new spawn): "still hurt (0.3 of 8.3)", or nothing if whole.
pub fn still_hurt(world: &World, creature: EntityId) -> Option<String> {
    let max = plain_num(world, creature, CREATURE, "max_hp")?;
    let hp = plain_num(world, creature, CREATURE, "hp").unwrap_or(max);
    (hp < max - 0.05).then(|| format!("still hurt ({hp:.1} of {max:.1})"))
}

/// A creature takes a door with lines of the caller's: the room it leaves hears
/// `leave` (the creature still standing there), the room it enters hears `arrive`,
/// and `event` is noted with from, to, via and why.
#[allow(clippy::too_many_arguments)]
pub(crate) fn walk_said(
    world: &mut World,
    creature: EntityId,
    from: EntityId,
    via: &str,
    why: &str,
    leave: &str,
    arrive: &str,
    event: &str,
) -> Result<(), String> {
    let Some(to) = super::rooms::exits_of(world, from).get(via).copied() else {
        return Ok(());
    };
    let name = super::mind::display(world, creature);
    narrate_room(world, creature, leave);
    world
        .record(
            Actor::Driver,
            StoreEvent::EntityMoved {
                id: creature,
                parent: Some(to),
            },
        )
        .map_err(|e| e.to_string())?;
    let _ = world.note(
        Actor::Driver,
        event,
        json!({"creature": creature.0, "name": name, "from": from.0, "to": to.0, "via": via, "why": why}),
    );
    narrate_room(world, creature, arrive);
    Ok(())
}

/// The mending jobs: the old one-shot (replayed from the log; whole again, as it
/// said then) and the pass every minute.
pub fn register_mend(world: &mut World) {
    world.on_job(
        JOB_REGEN,
        Box::new(|w: &mut World, job| {
            let last = job.payload["last"].as_i64().unwrap_or(w.now().0);
            let elapsed = (w.now().0 - last).clamp(0, 6 * 60 * 60 * 1000);
            regen(w, elapsed)?;
            ensure_regen(w)
        }),
    );
    world.on_job(
        JOB_MEND,
        Box::new(|w: &mut World, job| {
            let creature = EntityId(job.payload["creature"].as_u64().unwrap_or(0));
            if w.store.entity(creature).is_none() {
                return Ok(());
            }
            let max = plain_num(w, creature, CREATURE, "max_hp").unwrap_or(0.0);
            w.record(
                Actor::Driver,
                StoreEvent::FieldSet {
                    id: creature,
                    component: CREATURE.into(),
                    field: "hp".into(),
                    value: json!(max),
                },
            )
            .map_err(|e| e.to_string())?;
            Ok(())
        }),
    );
}

/// The creature a citizen is engaged with, if it still exists.
/// The words that name THIS creature to `attack`: its kind, and with its mark
/// ("faint revenant") where it has no name of its own. (Watch 163, a phone: a
/// tapped faint revenant, "its next blow could fell you… `attack revenant
/// anyway`", and that line struck the mild one beside it.)
fn aim_word(world: &World, creature: EntityId) -> String {
    let kind = plain_str(world, creature, CREATURE, "name").unwrap_or("creature");
    if super::mind::name(world, creature).is_some() {
        return kind.to_string();
    }
    super::mind::tagged(world, creature).trim().to_string()
}

/// Whether something has noticed this name and is closing: hunted, and no blow yet.
pub fn hunted(world: &World, citizen: EntityId) -> bool {
    let id = citizen.0;
    world.jobs.has(JOB_AMBUSH, |p| p["citizen"] == id)
}

/// D190 (David, 12-22: "change retreat to leave the room through a random exit";
/// "purely random: risk, reward"). The doors of the room are tried in an order the
/// dice set, and the first that opens is walked. The door's word, the room it led
/// to and the walk's own reply; nothing where no door opens.
fn flee(
    world: &mut World,
    ctx: &foxing_registry::CallContext,
    citizen: EntityId,
) -> Option<(String, String, String)> {
    let from = super::rooms::room_of(world, citizen)?;
    let mut doors: Vec<String> = super::rooms::exits_of(world, from).into_keys().collect();
    while !doors.is_empty() {
        let via = doors.remove(world.roll(doors.len() as u32) as usize);
        let Ok(out) = world.call(ctx, "travel", &json!([format!("{via} anyway")])) else {
            continue;
        };
        if let Some(to) = super::rooms::room_of(world, citizen).filter(|r| *r != from) {
            let name = plain_str(world, to, super::ROOM, "name")
                .unwrap_or("?")
                .to_string();
            return Some((via, name, out.summary));
        }
    }
    None
}

pub fn engaged_with(world: &World, citizen: EntityId) -> Option<EntityId> {
    let id = plain_num(world, citizen, BODY, "engaged")? as u64;
    let c = world.store.entity(EntityId(id))?;
    // (Watch 173, three seats, their worst: the card "stayed on `attack`" after
    // the kill, "You are in a fight... falls in about 1 more of your blows", of a
    // hollow that had come apart; and "has shown a hard blow, and it is nearly
    // done" of one that was gone.) A fight is with what still stands, in the room
    // the name stands in: what has fallen, or is elsewhere, is no fight.
    let down = world
        .store
        .read_field(c.id, CREATURE, "hp", world.now())
        .ok()
        .and_then(|v| v.as_f64())
        .is_some_and(|hp| hp <= 0.0);
    let elsewhere =
        c.parent.is_some() && world.store.entity(citizen).and_then(|e| e.parent) != c.parent;
    (!down && !elsewhere).then_some(c.id)
}

/// How fast this body mends now: nothing in a fight, nothing while bleeding, else
/// the world's rate.
/// C21: a ring of keys in the hand, in a room the name owns (the room's owner is
/// the name's own, as its citizen's is: the Watch of 11-25 rested in a room it had
/// dug and mended no faster, the first cut having asked the citizen's display name).
pub fn keyed(world: &World, citizen: EntityId) -> bool {
    let mine = world.store.entity(citizen).and_then(|e| e.owner.clone());
    mine.is_some()
        && super::rooms::room_of(world, citizen)
            .is_some_and(|r| world.store.entity(r).is_some_and(|e| e.owner == mine))
        && super::craft::carries(world, citizen, "keys").is_some()
}

pub fn mending_rate(world: &World, citizen: EntityId) -> f64 {
    if engaged_with(world, citizen).is_some() {
        return 0.0;
    }
    let now = world.now().0 as f64;
    if plain_num(world, citizen, BODY, "bleed_until").is_some_and(|u| u > now) {
        return 0.0;
    }
    // C9: nothing mends under water.
    if super::tide::under(world, citizen) {
        return 0.0;
    }
    let base = max_hp(world, citizen) / MEND_WHOLE_S;
    // The Cartographer's Closet (a player's room off the Archive) says "you heal
    // about 6 HP a minute"; the owner made it so (2026-11-03): true in that room.
    let room = super::rooms::room_of(world, citizen);
    if room
        .and_then(|r| super::plain_str(world, r, super::ROOM, "name"))
        .is_some_and(|n| n == CLOSET)
    {
        return CLOSET_HP_PER_SECOND.max(base);
    }
    // D56 (David, 11-21: "1 and 2"): the one room on the fighter's road that
    // nothing enters, and where a rest is short.
    if room
        .and_then(|r| super::plain_str(world, r, super::ROOM, "key"))
        .is_some_and(|k| k == "watch-fire")
    {
        return base * WATCHFIRE_PACE;
    }
    // C21: a keeper's ring of keys, in the hand, in a room of the name's own.
    let base = if keyed(world, citizen) {
        base * 1.5
    } else {
        base
    };
    // A basin standing in the room: three times the pace (D27; it was twice).
    if room.is_some_and(|r| {
        super::craft::fixture_of(world, r, "basin").is_some()
            || super::tending::has_mender(world, r)
    }) {
        return base * BASIN_PACE;
    }
    base
}

/// A body is whole from nothing in this long, whatever its size (it was twelve and
/// a half minutes for thirty points).
pub const MEND_WHOLE_S: f64 = 300.0;
/// D56: at the Watch-fire a body mends four times as fast again.
pub const WATCHFIRE_PACE: f64 = 4.0;
/// A body grows with what its name holds: a point for every ten levels over the
/// thirty everyone has. Level fades, and so does the body. (Every name had thirty,
/// and the top of the world hit for more than that in one blow.) D36, 11-16: no
/// ceiling; it stopped at sixty, which a first sitting reached (level 300 in forty
/// minutes), and David took the cap off.
pub const HP_LEVELS_A_POINT: f64 = 10.0;

pub fn body_for_level(level: f64) -> f64 {
    super::MAX_HP + (level.max(0.0) / HP_LEVELS_A_POINT).floor()
}

/// The hit points this body is whole at, as last settled (`settle_body`).
pub fn max_hp(world: &World, citizen: EntityId) -> f64 {
    plain_num(world, citizen, BODY, "max_hp")
        .unwrap_or(super::MAX_HP)
        .max(super::MAX_HP)
}

/// Bring the body to the size its level makes it, out of a fight: the ceiling of
/// its hit points moves, what it has now stays (less what no longer fits).
fn settle_body(world: &mut World, citizen: EntityId) -> Result<(), StoreError> {
    if engaged_with(world, citizen).is_some() {
        return Ok(());
    }
    let Some(window) = world
        .store
        .children(citizen)
        .find(|e| e.kind == "window")
        .map(|e| e.id)
    else {
        return Ok(());
    };
    // D177 c: a name cut on the wall of the Uncounted Deep is a little larger for
    // good, whatever its level has faded to.
    let target = body_for_level(super::memory::level(world, window))
        + super::ladder::marks_hp(world, citizen);
    if (target - max_hp(world, citizen)).abs() < 0.5 {
        return Ok(());
    }
    let Some(mut fields) = world
        .store
        .entity(citizen)
        .and_then(|e| e.components.get(BODY))
        .map(|c| c.fields.clone())
    else {
        return Ok(());
    };
    let curve = match fields.get("hp") {
        Some(Field::Timed(t)) => t.curve.clone(),
        _ => return Ok(()),
    };
    // D97 a (David, 12-06): on a rise the health comes with the level, at once: a
    // reader went from nothing to level 298 on the sheets and met the hunters that
    // level draws with the 45 hit points of the name it had been.
    let grown = (target - max_hp(world, citizen)).max(0.0);
    let now_hp = (hp(world, citizen) + grown).min(target);
    fields.insert(
        "hp".into(),
        Field::Timed(
            foxing_time::TimedValue::new(now_hp, world.now(), curve).with_bounds(
                foxing_time::Bounds {
                    floor: 0.0,
                    ceiling: Some(target),
                },
            ),
        ),
    );
    fields.insert("max_hp".into(), Field::Plain(json!(target)));
    let was = max_hp(world, citizen);
    world.record(
        Actor::Driver,
        StoreEvent::ComponentSet {
            id: citizen,
            component: BODY.into(),
            fields,
        },
    )?;
    // (Watches 136 to 139, four seats: "max hp 43, then 48, then 49, then 51… and
    // nothing says it rises with kills"; "of 57 at level 449".) Said the first time
    // in a visit that a body changes its size, and when it shrinks.
    if let Some(actor) = world.store.entity(citizen).and_then(|e| e.owner.clone()) {
        // (Watch 172: "whole at 45 now, where it was 46" as a level rose: a point
        // lost to a moment's fade is not worth a line.)
        if target < was - 1.5 || first_this_session(world, &actor, citizen, "body_said") {
            narrate(
                world,
                &actor,
                format!(
                    "(The most hit points you can hold is {target:.0} now, where it was {was:.0}: it follows your level, {:.0} and one more for every ten levels. This mends nothing.)",
                    super::MAX_HP
                ),
            );
        }
    }
    Ok(())
}

/// The one room where the field guide's healing figure is true.
pub const CLOSET: &str = "The Cartographer's Closet";
pub const CLOSET_HP_PER_SECOND: f64 = 6.0 / 60.0;

/// Set the body's mending to what it should be now (`mending_rate`): after a fight
/// begins or ends, after a bleeding bite, when it staunches, on waking.
pub fn recurve_mending(world: &mut World, citizen: EntityId) -> Result<(), StoreError> {
    settle_body(world, citizen)?;
    let rate = mending_rate(world, citizen);
    // Nothing to write when the curve already runs at this rate (an arrival once
    // recorded the same curve again, and the world's reopening was no longer silent).
    let current = world
        .store
        .timed_field(citizen, BODY, "hp")
        .ok()
        .map(|t| t.curve.clone());
    if let Some(foxing_time::Curve::Linear { rate_per_ms }) = current {
        if (rate_per_ms - rate / 1000.0).abs() < 1e-12 {
            return Ok(());
        }
    }
    world.record(
        Actor::Driver,
        StoreEvent::FieldRecurved {
            id: citizen,
            component: BODY.into(),
            field: "hp".into(),
            curve: foxing_time::Curve::Linear {
                rate_per_ms: rate / 1000.0,
            },
        },
    )?;
    Ok(())
}

/// A bleeding bite: nothing mends for this long.
pub const BLEED_MS: i64 = 8 * 60 * 1000;
pub const JOB_STAUNCH: &str = "disremembered.staunch";

pub(crate) fn set_engaged(
    world: &mut World,
    actor: &str,
    citizen: EntityId,
    creature: Option<EntityId>,
) -> Result<(), StoreError> {
    let value = creature.map(|c| json!(c.0)).unwrap_or(Value::Null);
    world.record(
        Actor::Citizen(actor.into()),
        StoreEvent::FieldSet {
            id: citizen,
            component: BODY.into(),
            field: "engaged".into(),
            value,
        },
    )?;
    // (A fight over, its first blow is to be struck again in the next.)
    if creature.is_none() && plain_num(world, citizen, BODY, "swung_at").is_some() {
        world.record(
            Actor::Citizen(actor.into()),
            StoreEvent::FieldSet {
                id: citizen,
                component: BODY.into(),
                field: "swung_at".into(),
                value: Value::Null,
            },
        )?;
    }
    recurve_mending(world, citizen)?;
    Ok(())
}

/// Current hit points.
pub fn hp(world: &World, citizen: EntityId) -> f64 {
    world
        .store
        .read_field(citizen, BODY, "hp", world.now())
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0)
}

/// Hit points as a line says them: rounded up, so a name still standing on a
/// fraction never reads "0/30".
pub fn hp_said(world: &World, citizen: EntityId) -> f64 {
    hp(world, citizen).ceil()
}

pub(crate) fn commit_hp(
    world: &mut World,
    citizen: EntityId,
    value: f64,
) -> Result<(), StoreError> {
    world.record(
        Actor::Driver,
        StoreEvent::FieldCommitted {
            id: citizen,
            component: BODY.into(),
            field: "hp".into(),
            value: value.max(0.0),
        },
    )?;
    Ok(())
}

/// The line for a kill that left nothing (R49, R67): the rule with the rounds, once
/// a session; then "Nothing left." A visitor read "a longer fight leaves more" on
/// every one-blow kill as nagging, and a three-round miss beside a one-round drop as
/// a contradiction.
fn drop_miss_said(world: &mut World, actor: &str, citizen: EntityId, rounds: u64) -> String {
    let session = plain_num(world, citizen, super::CITIZEN, "session_at").unwrap_or(0.0);
    let said = plain_num(world, citizen, super::CITIZEN, "drop_rule_said").unwrap_or(-1.0);
    if said == session {
        return " Nothing left.".to_string();
    }
    let mut changes = BTreeMap::new();
    changes.insert("drop_rule_said".into(), Field::Plain(json!(session)));
    let _ = super::set_citizen_fields(world, actor, citizen, changes);
    let n = rounds.clamp(1, super::craft::DROP_SURE_ROUNDS);
    // R150: "3 rounds, one chance in two; sure at six" was opaque; said as a rule
    // and then as what happened.
    let chance = match n {
        1 => "one time in six",
        2 => "one time in three",
        3 => "one time in two",
        4 => "two times in three",
        5 => "five times in six",
        _ => "every time",
    };
    format!(
        " Nothing is left behind this time: a fight of {0} round{1} leaves a thing {chance}, a fight of six rounds or more every time.",
        n,
        if n == 1 { "" } else { "s" }
    )
}

/// R91: a rule said once a session, by key; `true` the first time this session.
pub(crate) fn first_this_session(
    world: &mut World,
    actor: &str,
    citizen: EntityId,
    key: &str,
) -> bool {
    let session = plain_num(world, citizen, super::CITIZEN, "session_at").unwrap_or(0.0);
    let said = plain_num(world, citizen, super::CITIZEN, key).unwrap_or(-1.0);
    if said == session {
        return false;
    }
    let mut changes = BTreeMap::new();
    changes.insert(key.into(), Field::Plain(json!(session)));
    let _ = super::set_citizen_fields(world, actor, citizen, changes);
    true
}

/// Damage per round at this level.
/// How much faster a name mends beside a basin (D27: three times; it was twice).
pub const BASIN_PACE: f64 = 3.0;

/// L1 (the Watch of 11-21: "tell me before the first swing whether I would win"): a
/// fight sized up before it starts, as `retreat` sizes a second stand. About how
/// many of your blows fell it, misses counted, and about how many of its fell you,
/// as you stand now.
pub fn size_up(
    world: &World,
    citizen: EntityId,
    window: EntityId,
    creature: EntityId,
) -> (f64, f64) {
    let level = super::memory::level(world, window);
    let mine = attack_for_level(level) + 1.0;
    let its = plain_num(world, creature, CREATURE, "attack").unwrap_or(1.0) + 1.0;
    let chp = world
        .store
        .read_field(creature, CREATURE, "hp", world.now())
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(1.0);
    // (Watch 67, a keyboard: a picnicker sized "yours" at 4 blows to 7 was a fall,
    // twice: its bite puts the arm to sleep one time in two, for most of a minute,
    // and a strike does half meanwhile. The count has it; and a kind that bites
    // twice in a breath lands half as much again.)
    let trick = super::stacks::trick_of(world, creature);
    let numb = if matches!(trick, Some(super::stacks::Trick::Numb)) {
        1.75
    } else {
        1.0
    };
    let maw = if matches!(trick, Some(super::stacks::Trick::Maw)) {
        1.5
    } else {
        1.0
    };
    // (Watch 68: and counted too darkly against one already hurt, "12 blows" that
    // were 7: the arm is not asleep for the first blows of a fight. The numbing
    // lengthens what is left after two.)
    // (Watch 182, a phone: a picnicker "falls in about 1 more of your blows",
    // with the arm asleep: it took 3.) An arm asleep now strikes half, now.
    let asleep =
        plain_num(world, citizen, BODY, "numb_until").is_some_and(|u| u > world.now().0 as f64);
    let clean = chp / (mine * if asleep { 0.5 } else { 1.0 } * to_hit(world, citizen));
    let rounds = (clean + (numb - 1.0) * (clean - 2.0).max(0.0))
        .ceil()
        .max(1.0);
    // (Watches 182 and 183, three seats: "6 of your blows, 6 of its (close: an
    // even fight)" in the cover, where its blows did 1 to 3; and errands `ladder`
    // called "not yours" that the cover won.) A kind that strikes from afar
    // lands half on a name that stands in the cover, and the count says so.
    let covered = super::grid::on()
        && plain_str(world, creature, CREATURE, "name")
            .is_some_and(|k| super::grid::reach(k) == super::grid::RANGED)
        && engaged_with(world, citizen) == Some(creature)
        && super::grid::cover_of(world, citizen).is_some_and(|(me, cover)| me == cover);
    let its = if covered {
        its * super::grid::COVER_TIMES
    } else {
        its
    };
    let stand = (hp(world, citizen) / (its * maw)).ceil().max(1.0);
    (rounds, stand)
}

/// (Watch 66, a keyboard, at a debt's door: "you fall in about 7 of its (close: a
/// coin would call it as well)", and it was felled with the thing at 19 of 69. A
/// creature strikes back when struck and on its own clock besides, so at a keyboard
/// or a phone it lands about three blows for every two swung at it; the count was
/// one for one, which is only so through the gate and for a name in its leave.)
/// How many of its blows land for each of this name's, and its clock in seconds
/// where it has one that counts.
pub fn blows_each(world: &World, citizen: EntityId, creature: EntityId) -> (f64, Option<u64>) {
    let Some(actor) = world.store.entity(citizen).and_then(|e| e.owner.clone()) else {
        return (1.0, None);
    };
    if by_turns(world, &actor) || unhurried(world, &actor) {
        return (1.0, None);
    }
    let secs = creature_def(world, creature)
        .map(|d| d.strike_seconds as u64)
        .unwrap_or(10)
        .max(1);
    (1.0 + (4.0 / secs as f64).min(1.0), Some(secs))
}

/// The same clock, said at the edge (Watch 71, the hunter: "the warning counts
/// statements, and the keeper strikes every 7 seconds whether I write or not").
fn edge_clock(world: &World, citizen: EntityId, creature: EntityId) -> String {
    match blows_each(world, citizen, creature).1 {
        Some(secs) => format!(
            " And it strikes on its own clock, one every {secs} seconds, whether you write or not."
        ),
        None => String::new(),
    }
}

/// "…, and once a fight is on it lands one when struck and one every 8 seconds besides".
fn clock_said(each: (f64, Option<u64>)) -> String {
    match each.1 {
        Some(secs) => {
            // (Watch 67, a phone: "the wisps keep to themselves" beside "one every 12
            // seconds besides". The clock is the fight's, once there is one.)
            format!(", and once a fight is on it lands one when struck and one every {secs} seconds besides")
        }
        None => String::new(),
    }
}

/// D103 a (David, 12-07): a room sized up as a whole. A level door admits by level,
/// whatever is inside: the Ossuary opens to a figure and holds four revenants, and a
/// name the door let in was "yours" against each and not against the four (Watches
/// 49, 52). What hunts here comes one after another without a rest between, so the
/// sum is: the blows to fell them all, against what they land meanwhile.
/// `(how many hunt, the line, whether the room is not this name's as it stands)`.
/// (Watches 106 and 107: "the price of a fall not said before it (33 at the
/// Clocktower)".) What a fall would take as the name stands, for a sizing that is
/// not plainly the name's: said before the blow, in the line that weighs the fight.
fn fall_said(world: &World, citizen: EntityId, window: EntityId, verdict: &str) -> String {
    // (Watch 110, the warden: a fight sized "yours" that it lost, "no fall price.
    // I fell; 5 XP, told after".) Said in every sizing; briefly where it is yours.
    let yours = verdict.starts_with("yours");
    let shelf = world
        .store
        .children(citizen)
        .find(|c| c.kind == "palace")
        .map(|p| super::conclave::shelved(world, p.id))
        .unwrap_or(0.0);
    let level = super::memory::level(world, window) + shelf;
    let falls = super::death::recent_falls(world, citizen);
    let owed = level * death_share(level) * 0.5f64.powi(falls as i32).max(FALL_FLOOR);
    if owed < 1.0 {
        if yours {
            return String::new();
        }
        "; a fall here would take no memory, and wake you at your door shaken".to_string()
    } else {
        if yours {
            return format!("; if it went wrong, a fall would take about {owed:.0} XP");
        }
        format!(
            // (Watches 193 to 195: "Level 288.4" beside "of the 336 you hold,
            // shelf and all": "two levels". The shelf's share is said as what
            // it is.)
            "; a fall here would take about {owed:.0} XP of the {level:.0} you hold{}, and wake you at your door shaken",
            if shelf >= 1.0 { format!(" (your level, and the {shelf:.0} on your shelf)") } else { String::new() }
        )
    }
}

pub fn sized_up_hunt(
    world: &World,
    citizen: EntityId,
    window: EntityId,
    room: EntityId,
) -> Option<(usize, String, bool)> {
    let hunters: Vec<(EntityId, String)> = creatures_in(world, room)
        .into_iter()
        .filter(|c| is_aggressive(world, c.0) && !super::mind::shaken(world, c.0))
        .map(|c| (c.0, c.1))
        .collect();
    if hunters.is_empty() {
        return None;
    }
    let (mut rounds, mut harm, mut worst) = (0.0_f64, 0.0_f64, 0.0_f64);
    for c in &hunters {
        let (r, _) = size_up(world, citizen, window, c.0);
        let its = plain_num(world, c.0, CREATURE, "attack").unwrap_or(1.0) + 1.0;
        rounds += r;
        harm += r * its;
        worst = worst.max(its);
    }
    let have = hp(world, citizen);
    let stand = (have / (harm / rounds.max(1.0)).max(0.1)).ceil().max(1.0);
    let not_yours = harm > have + worst;
    let verdict = if harm + worst < have {
        "yours, taken one after another"
    } else if !not_yours {
        "close: an even fight"
    } else {
        "not yours as you stand"
    };
    // (Watch 93, a hunter at a door whose level she met: "not yours as you stand"
    // beside "enough", "never explained"; and she fell in six rounds, twice. The
    // sum behind the verdict is said with it.)
    let why = if not_yours {
        format!(": felling them all costs you about {harm:.0} hit points, and you have {have:.0}")
    } else {
        String::new()
    };
    // (Watches 92 and 93: a keeper beside a sitter was sized up with no word of its
    // shove, and two footpads with none of the hand in the pocket: a trick was said
    // only of a creature sized up alone.)
    let mut tricks = String::new();
    let mut told: Vec<String> = Vec::new();
    for c in &hunters {
        if let Some(t) = super::stacks::trick_of(world, c.0) {
            if matches!(
                t,
                super::stacks::Trick::Shove
                    | super::stacks::Trick::Usher
                    | super::stacks::Trick::Clip
            ) && !told.contains(&c.1)
            {
                told.push(c.1.clone());
                tricks.push_str(&format!(
                    " Of the {}: {}.",
                    c.1,
                    super::stacks::trick_said_of(world, c.0, t)
                ));
            }
        }
    }
    let mut kinds: Vec<(String, usize)> = Vec::new();
    for c in &hunters {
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
                // ("2 drowneds".)
                format!(
                    "{n} {}",
                    if k.ends_with("ed") {
                        k.clone()
                    } else {
                        plural(k)
                    }
                )
            } else {
                k.clone()
            }
        })
        .collect();
    Some((
        hunters.len(),
        format!(
            "Sized up, as you stand now: {} hunt here ({}), and come one after another. Together they fall in about {rounds:.0} of your blows, misses counted; you fall in about {stand:.0} of theirs ({verdict}{why}{}).{tricks} Once one has seen you, every move you make in the room is answered by one of theirs (a read is free){}",
            hunters.len(),
            said.join(", "),
            fall_said(world, citizen, window, verdict),
            if hunters.iter().any(|h| super::company::is_twofold(world, h.0)) {
                ". One of them is THE TWOFOLD, which no one name fells alone"
            } else {
                ""
            }
        ),
        not_yours,
    ))
}

/// The same in words, for a door or a room: the hardest thing in `room` for this name.
pub fn sized_up(
    world: &World,
    citizen: EntityId,
    window: EntityId,
    room: EntityId,
) -> Option<String> {
    // D103 a: where two or more hunt, the room is the fight.
    if let Some((n, line, _)) = sized_up_hunt(world, citizen, window, room) {
        if n >= 2 {
            return Some(line);
        }
    }
    // (Watch 68: "the named Teague has no 'Sized up' line in look, room or door. I
    // fought blind": a creature with a name that holds what it took from this name
    // is one it has reason to fight, and is sized as a fight.)
    let owed: Vec<EntityId> = world
        .store
        .entity(citizen)
        .and_then(|e| e.owner.clone())
        .map(|actor| {
            super::death::debts(world, &actor)
                .into_iter()
                .map(|d| d.0)
                .collect()
        })
        .unwrap_or_default();
    let worst = creatures_in(world, room)
        .into_iter()
        // The house's officers that keep to themselves are not sized up; the ones that
        // hunt are (the Watch of 11-22: the sitters and the keepers were left out as
        // "officers", so the Gallery and the Oubliette had no line at their doors).
        .filter(|c| !super::mind::shaken(world, c.0))
        // Nor what is not fought at all: a room's residents, the walkers.
        .filter(|c| {
            !super::tending::is_resident_kind(&c.1)
                && !super::antics::is_walker(&c.1)
                && c.1 != super::pairs::ECHO
        })
        // Not a named creature that keeps to itself: those are told, not fought.
        .filter(|c| {
            super::mind::name(world, c.0).is_none()
                || is_aggressive(world, c.0)
                || owed.contains(&c.0)
        })
        .map(|c| {
            let (r, s) = size_up(world, citizen, window, c.0);
            (r - s, r, s, c)
        })
        .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))?;
    let (_, rounds, stand, c) = worst;
    // (Watch 108, a phone, on the Escapement Stair: "Nothing here hunts; the
    // engrossers keep to themselves", a row that said "112 to you", and no line
    // that sized the fight. It fell, and lost 58.) An officer that keeps to itself
    // is sized where the fight is not plainly the name's; where it is, it is left
    // out as it was, so a room of clerks is not a room of fights.
    let quiet_officer = OFFICERS.contains(&c.1.as_str()) && !is_aggressive(world, c.0);
    let each = blows_each(world, citizen, c.0);
    let who = match super::mind::name(world, c.0) {
        Some(n) => n,
        None => format!(
            "{} {}",
            if c.1.starts_with(['a', 'e', 'i', 'o', 'u']) {
                "an"
            } else {
                "a"
            },
            c.1
        ),
    };
    // (Watch 67: "a fight sized 'yours' that I lost at full health", three blows
    // to seven with a clock running: two misses decided it. Where a clock strikes
    // between swings, "yours" wants a round to spare.)
    // (Watch 176, the gate, twice: "a revenant falls in about 14 of your blows",
    // of THE TWOFOLD, which no one name fells: the room said nothing of it until
    // the swing.) Where the room's hardest is the twofold, that is the sizing.
    if super::company::is_twofold(world, c.0) {
        let mut ch = who.chars();
        let who = ch
            .next()
            .map(|f| f.to_uppercase().collect::<String>() + ch.as_str())
            .unwrap_or_default();
        return Some(format!(
            "Sized up, as you stand now: {who} here is THE TWOFOLD, which falls only to two names striking it; alone you can wound it and no more, at any level, and it fells you in about {stand:.0} of its blows"
        ));
    }
    let spare = if each.1.is_some() { 1.0 } else { 0.0 };
    let verdict = if (rounds + spare) * each.0 + 1.0 < stand {
        "yours, unless something joins in"
    } else if rounds * each.0 <= stand + 1.0 {
        "close: an even fight"
    } else {
        "not yours as you stand"
    };
    if quiet_officer && verdict.starts_with("yours") {
        return None;
    }
    // (Watch 109: at level 49 an engrosser was "about 16 rounds" and fells in four,
    // and the room sized nothing; in the Kept House "a watgazer falls in about 492
    // of your blows" read as a fight on offer.) What keeps to itself and would take
    // more than twenty blows is said as no fight, with what striking it costs.
    if rounds > 20.0 && !is_aggressive(world, c.0) && super::mind::name(world, c.0).is_none() {
        return Some(format!(
            // (Watch 173, four times: "nothing here is a fight you would win", over
            // three lanternflies that fell in a blow each: the line sizes the
            // hardest thing in the room and spoke for all of it.)
            "Sized up, as you stand now: {} is more than you can fell yet, and keeps to itself unless struck; struck, it would take about {rounds:.0} of your blows and fells you in about {stand:.0} of its{}",
            // (Watch 182, a phone: "Sized up: A lamt is more than you can fell
            // yet", a capital in the middle of the line.)
            who,
            fall_said(world, citizen, window, verdict)
        ));
    }
    let clock = clock_said(each);
    // C21 (David, 11-25: "2:b"): the sword's one in twenty is in the count, and said.
    let sword = if super::craft::carries(world, citizen, "sword").is_some() {
        " (your short sword lands one more in twenty)"
    } else {
        ""
    };
    // (Watch 69, a phone, in the Lamp Table: "a lampmoth falls in about 4 of your
    // blows", in a room whose things a blade goes through. One fought by telling
    // is sized as that.)
    if super::mind::name(world, c.0).is_none() && super::reading::is_told(&c.1) {
        // (Watch 70, a keyboard, in the Lamp Table: "Nothing said which fights I
        // remember. I had none. Not unstuck." The card has said them since R369.)
        let mine = world
            .store
            .entity(citizen)
            .and_then(|e| e.owner.clone())
            .and_then(|n| super::find_citizen(world, &n))
            .map(|f| {
                let mut all = super::reading::fights(world, &f);
                all.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
                all.into_iter().take(6).map(|(k, _)| k).collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let mine = if mine.is_empty() {
            ". You remember no fight just now, so you have nothing to tell it: fell something outside these rooms first".to_string()
        } else {
            format!(". You remember: {}", mine.join(", "))
        };
        // (Watches 172 and 173, three seats: an erratum's bite "told only after my
        // first telling", 8 hit points.) A trick is part of the price here as it is
        // of a thing fought by the blade.
        let trick = super::stacks::trick_of(world, c.0)
            .map(|t| {
                format!(
                    ". It has a trick: {}",
                    super::stacks::trick_said_of(world, c.0, t)
                )
            })
            .unwrap_or_default();
        return Some(format!(
            "Sized up, as you stand now: {who} is fought by telling, not by the blade, which lands a quarter on it (`story {} \"…\"`, of a fight you remember, naming what you fought); you fall in about {stand:.0} of its blows{clock}{mine}{trick}",
            c.1
        ));
    }
    // R380 (Watch 63 left "the shove's odds in the sized-up line"; Watch 73, the
    // returner: "a mudskipper falls in about 2 of your blows… After one blow it
    // shoved me out of the fight. The shove is not in that line"). A trick that
    // ends the fight before the count runs out is part of the sizing: the count is
    // how the fight goes only if the trick does not land first.
    let ends = match super::stacks::trick_of(world, c.0) {
        Some(t @ (super::stacks::Trick::Shove | super::stacks::Trick::Usher)) => format!(
            "; and that count is only if it does not end the fight first: {}",
            super::stacks::trick_said_of(world, c.0, t)
        ),
        // (Watch 109: "each engrosser blow also shelved 40, 6 and 3 XP of mine. That
        // is only a clause in `look blunt engrosser`, not in the room line.") Any
        // other trick is part of the price, and is said with the sizing.
        Some(
            t @ (super::stacks::Trick::Enter
            | super::stacks::Trick::Forget
            | super::stacks::Trick::Clip),
        ) => {
            // The memories it reaches, as figures: the least and the most held now.
            let mut held: Vec<f64> = world
                .store
                .children(window)
                .filter(|e| e.kind == "chunk")
                .filter_map(|e| {
                    world
                        .store
                        .read_field(e.id, CHUNK, "value", world.now())
                        .ok()
                        .and_then(|v| v.as_f64())
                })
                .filter(|v| *v >= 0.05)
                .collect();
            held.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            match (held.first(), held.last()) {
                (Some(lo), Some(hi)) => format!(
                    "; and it has a trick: {} (the memories you hold now are worth {lo:.0} to {hi:.0} each)",
                    super::stacks::trick_said_of(world, c.0, t)
                ),
                _ => format!("; and it has a trick: {}", super::stacks::trick_said_of(world, c.0, t)),
            }
        }
        Some(t) => format!(
            "; and it has a trick: {}",
            super::stacks::trick_said_of(world, c.0, t)
        ),
        None => String::new(),
    };
    // (Watches 155 and 156: "The shell took that one, all but a point of it", an
    // opening spent on 1, and `look hermit` silent on it.)
    let ends = if c.1 == "hermit" {
        format!("{ends}; and it wears a shell: the first blow that lands on it takes a point and cracks the shell, and the next lands whole")
    } else {
        ends
    };
    // (Watches 172 and 173, three seats: "silverfish sized as drowned": the room
    // sized its hardest thing, and the silverfish beside it shaved a memory in the
    // reply that first named its trick.) The other kinds here that have a trick,
    // until the name's book knows them: two at most.
    let mut others = String::new();
    let mut kinds_said = vec![c.1.clone()];
    for o in creatures_in(world, room) {
        if kinds_said.len() > 2
            || kinds_said.contains(&o.1)
            || super::mind::name(world, o.0).is_some()
        {
            continue;
        }
        kinds_said.push(o.1.clone());
        if super::hunter::felled(world, citizen, &o.1) >= super::hunter::KNOWN_AT {
            continue;
        }
        if let Some(t) = super::stacks::trick_of(world, o.0) {
            others.push_str(&format!(
                "; and the {} here has a trick too: {}",
                o.1,
                super::stacks::trick_said_of(world, o.0, t)
            ));
        }
    }
    Some(format!(
        "Sized up, as you stand now: {who} falls in about {rounds:.0} of your blows, misses counted{sword}; you fall in about {stand:.0} of its{clock} ({verdict}{}){ends}{others}",
        fall_said(world, citizen, window, verdict)
    ))
}

/// The kind of the creature `sized_up` speaks of in `room` (the hardest thing there
/// for this name), when it is one a blow can be aimed at by its kind: unnamed and
/// itself. The card names it, so the blow lands on what was sized up (Watch 60:
/// "`attack` sized up a ragpicker and struck a wisp").
pub fn hardest_kind(
    world: &World,
    citizen: EntityId,
    window: EntityId,
    room: EntityId,
) -> Option<String> {
    creatures_in(world, room)
        .into_iter()
        .filter(|c| !super::mind::shaken(world, c.0))
        .filter(|c| !OFFICERS.contains(&c.1.as_str()) || is_aggressive(world, c.0))
        .filter(|c| {
            !super::tending::is_resident_kind(&c.1)
                && !super::antics::is_walker(&c.1)
                && c.1 != super::pairs::ECHO
        })
        .filter(|c| super::mind::name(world, c.0).is_none() || is_aggressive(world, c.0))
        .map(|c| {
            let (r, s) = size_up(world, citizen, window, c.0);
            (r - s, c)
        })
        .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
        .filter(|(_, c)| super::mind::name(world, c.0).is_none())
        .map(|(_, c)| c.1)
}

/// The fight you are in, sized up as it stands: what is left of it against what is
/// left of you.
pub fn sized_up_fight(world: &World, citizen: EntityId, window: EntityId) -> Option<String> {
    let c = engaged_with(world, citizen)?;
    let (rounds, stand) = size_up(world, citizen, window, c);
    // (Watch 69, a phone: "falls in about 3 more of your blows", of a lampmoth,
    // and then "a quarter lands". A thing fought by telling is sized by the blade
    // it is being struck with, and the line says what it is fought by.)
    let told = super::mind::name(world, c).is_none()
        && plain_str(world, c, CREATURE, "name").is_some_and(super::reading::is_told);
    let rounds = if told {
        (rounds / super::reading::BLADE_SHARE).ceil()
    } else {
        rounds
    };
    let each = blows_each(world, citizen, c);
    let who = match super::mind::name(world, c) {
        Some(n) => n,
        None => format!(
            "the {}",
            plain_str(world, c, CREATURE, "name").unwrap_or("thing")
        ),
    };
    // (Watch 67: "a fight sized 'yours' that I lost at full health", three blows
    // to seven with a clock running: two misses decided it. Where a clock strikes
    // between swings, "yours" wants a round to spare.)
    let spare = if each.1.is_some() { 1.0 } else { 0.0 };
    let verdict = if told {
        "that is by the blade, the wrong tool here: a telling lands whole"
    } else if (rounds + spare) * each.0 + 1.0 < stand {
        "yours, unless something joins in"
    } else if rounds * each.0 <= stand + 1.0 {
        "close: an even fight"
    } else {
        "not yours as you stand: `retreat`, then `travel` out at once"
    };
    let clock = clock_said(each);
    // C21 (David, 11-25: "2:b"): the sword's one in twenty is in the count, and said.
    let sword = if super::craft::carries(world, citizen, "sword").is_some() {
        " (your short sword lands one more in twenty)"
    } else {
        ""
    };
    Some(format!(
        "Sized up, as the fight stands: {who} falls in about {rounds:.0} more of your blows, misses counted{sword}{}; you fall in about {stand:.0} more of its{clock} ({verdict}{})",
        if told {
            ", a blade landing a quarter on it (it is fought by telling: `story <its kind> \"…\"`, of a fight you remember)"
        } else {
            ""
        },
        fall_said(world, citizen, window, verdict)
    ))
}

/// Something that hunts, awake, in this room: the first such.
/// ONE RULE for "this fight is yours", for the room's own line, the boards and
/// the card alike. (Watch 194, four seats, a dozen loops: the board sized a
/// fight "yours" by blows against blows, the card walked the name to it, and in
/// the room the card sized it "close", said "Something hunts here, and it comes
/// for whoever stays", and walked the name out; and then in again.) A creature
/// is a name's where the room's own "Sized up" line would say "yours".
pub fn creature_is_mine(
    world: &World,
    citizen: EntityId,
    window: EntityId,
    creature: EntityId,
) -> bool {
    if super::company::is_twofold(world, creature) {
        return false;
    }
    let (rounds, stand) = size_up(world, citizen, window, creature);
    let each = blows_each(world, citizen, creature);
    let spare = if each.1.is_some() { 1.0 } else { 0.0 };
    (rounds + spare) * each.0 + 1.0 < stand
}

/// An even fight or better: what the room's line calls "yours" or "close: an
/// even fight", and not "not yours as you stand". (Watch 196: a name at level
/// 145 with eight errands open, each an even fight, and a card with nothing
/// but lists: the ladder's errands are what a level is for, and an even one is
/// offered to a name that is whole, as what it is.)
pub fn creature_is_even(
    world: &World,
    citizen: EntityId,
    window: EntityId,
    creature: EntityId,
) -> bool {
    if super::company::is_twofold(world, creature) {
        return false;
    }
    let (rounds, stand) = size_up(world, citizen, window, creature);
    let each = blows_each(world, citizen, creature);
    rounds * each.0 <= stand + 1.0
}

/// The same of a room: what hunts in it is an even fight or better.
pub fn room_is_even(world: &World, citizen: EntityId, window: EntityId, room: EntityId) -> bool {
    let hunters: Vec<EntityId> = creatures_in(world, room)
        .into_iter()
        .filter(|c| is_aggressive(world, c.0) && !super::mind::shaken(world, c.0))
        .map(|c| c.0)
        .collect();
    match hunters.len() {
        0 => true,
        _ if hunters
            .iter()
            .any(|c| super::company::is_twofold(world, *c)) =>
        {
            false
        }
        1 => creature_is_even(world, citizen, window, hunters[0]),
        _ => !matches!(
            sized_up_hunt(world, citizen, window, room),
            Some((_, _, true))
        ),
    }
}

/// The same of a room, by what hunts in it: nothing, and it is anyone's; one
/// hunter, and it is that creature's sizing; two or more, and the room is the
/// fight ("yours, taken one after another"). The twofold is no one name's.
pub fn room_is_mine(world: &World, citizen: EntityId, window: EntityId, room: EntityId) -> bool {
    let hunters: Vec<EntityId> = creatures_in(world, room)
        .into_iter()
        .filter(|c| is_aggressive(world, c.0) && !super::mind::shaken(world, c.0))
        .map(|c| c.0)
        .collect();
    // What is fought by telling is not sized by blows: such a room is the
    // name's unless, as a room, it is "not yours as you stand".
    let told = |c: &EntityId| {
        plain_str(world, *c, CREATURE, "name").is_some_and(|k| super::hunter::TOLD_AT.contains(&k))
    };
    match hunters.len() {
        0 => true,
        _ if hunters
            .iter()
            .any(|c| super::company::is_twofold(world, *c)) =>
        {
            false
        }
        _ if hunters.iter().all(told) => !matches!(
            sized_up_hunt(world, citizen, window, room),
            Some((_, _, true))
        ),
        1 => creature_is_mine(world, citizen, window, hunters[0]),
        _ => sized_up_hunt(world, citizen, window, room)
            .is_some_and(|(_, text, _)| text.contains("yours, taken one after another")),
    }
}

pub fn hunter_in(world: &World, room: EntityId) -> Option<(EntityId, String)> {
    creatures_in(world, room)
        .into_iter()
        .find(|c| is_aggressive(world, c.0) && !super::mind::shaken(world, c.0))
        .map(|c| (c.0, c.1))
}

pub fn attack_for_level(level: f64) -> f64 {
    BASE_ATTACK + (ATTACK_PER_ROOT_LEVEL * level.max(0.0).sqrt()).floor()
}

/// The level at which the world's leave ends, whatever the clock says (David, 11-17:
/// a reader took nine slips to level 290 in a quarter of an hour and walked the Lower
/// Stacks untouched). The Stacks stair asks the same figure.
pub const LEAVE_ENDS_AT: f64 = 100.0;

/// Whether the world still leaves this name alone: inside its first hour, never yet
/// at level 100. Reaching 100 ends it for good (`grace_ended`), and a later fall or
/// fading does not bring it back.
///
/// David, 11-22: "hold protection until the road is finished". A hunter at the
/// keyboard reached 100 twelve minutes in, two steps short of the end of the
/// Docent's road, and was hunted through the rest of its lesson. While a name is
/// being walked down a road, its level does not end the leave; the hour still does.
pub fn sheltered(world: &World, citizen: EntityId) -> bool {
    let young = plain_num(world, citizen, super::CITIZEN, "named_at")
        .is_some_and(|t| world.now().0 - (t as i64) < super::kindle::GRACE_MS);
    if !young
        || plain_num(world, citizen, super::CITIZEN, "grace_ended").is_some()
        // D75 b: level 100 was reached and written down; only `spared` holds on.
        || plain_num(world, citizen, super::CITIZEN, "leave_reached_in").is_some()
    {
        return false;
    }
    let name = plain_str(world, citizen, super::CITIZEN, "name").map(str::to_string);
    if name
        .as_deref()
        .is_some_and(|n| super::tutorial::on_road(world, n))
    {
        return true;
    }
    let level = name
        .and_then(|n| super::find_citizen(world, &n))
        .map_or(0.0, |f| super::memory::level(world, f.window));
    level < LEAVE_ENDS_AT
}

/// (Watch 81, the flyter: "a name in its first hour cannot be flyted and the refusal
/// gives no time".) How long a sheltered name's first hour has left, in words.
pub fn first_hour_left(world: &World, citizen: EntityId) -> String {
    let left = plain_num(world, citizen, super::CITIZEN, "named_at")
        .map_or(0, |t| super::kindle::GRACE_MS - (world.now().0 - t as i64));
    human(left.max(0))
}

/// Whether what hunts leaves this name be: it is sheltered, or (D75 b) it reached
/// level 100 in its first hour in the room where it still stands.
pub fn spared(world: &World, citizen: EntityId) -> bool {
    if sheltered(world, citizen) || away(world, citizen) {
        return true;
    }
    let young = plain_num(world, citizen, super::CITIZEN, "named_at")
        .is_some_and(|t| world.now().0 - (t as i64) < super::kindle::GRACE_MS);
    young
        && plain_num(world, citizen, super::CITIZEN, "grace_ended").is_none()
        && plain_num(world, citizen, super::CITIZEN, "leave_reached_in").is_some()
        && leave_holds_here(world, citizen)
}

/// What `spared` will answer once this name has taken a step. The leave of a name
/// that reached level 100 holds only in the room where it was reached (D75 b), so
/// the later doors and rooms of a walk meet a name that is hunted. (Watch 77, the
/// gate, at level 106: a dry run said "nothing stops it" of a walk the Hollow Way's
/// door then stopped, and "nothing that hunts on this way strikes you while your
/// leave lasts" of a way the leave ended on at its first step.)
pub fn spared_walking(world: &World, citizen: EntityId) -> bool {
    sheltered(world, citizen) || away(world, citizen)
}

/// D75 b (David, 12-05): the sparing ends at the next room walked into, not in the
/// room where level 100 was reached (a 35 XP kill up the stair ended it mid-fight).
fn leave_holds_here(world: &World, citizen: EntityId) -> bool {
    let here = world
        .store
        .entity(citizen)
        .and_then(|e| e.parent)
        .map(|r| r.0 as f64);
    match plain_num(world, citizen, super::CITIZEN, "leave_reached_in") {
        Some(r) => here == Some(r),
        None => true,
    }
}

/// Watch 42 and 43: a name that reached level 100 by a `solve` (no arrival, no
/// blow) had it written down only at its next `travel`, as it left: "you have
/// reached" and "you have walked on" came in one reply, standing still. After
/// every command, the room where the level was reached is written at once.
pub fn leave_reached(world: &mut World, actor: &str, citizen: EntityId) {
    if plain_num(world, citizen, super::CITIZEN, "leave_reached_in").is_none() {
        leave_by_level(world, actor, citizen);
    }
    leave_near(world, actor, citizen);
}

/// The level from which a sheltered name is told that 100 ends its leave.
// (Watch 89, a keeper: one carry took her from 51 to 90 and the next past 100, and
// the word came after each. At 75 a single carry (33 to 59) or a wanted story had
// already jumped it; said from 40.)
pub const LEAVE_WARNED_AT: f64 = 40.0;

/// R272 (the twenty-eighth Watch: "a new name can reach level 100 inside fifteen
/// minutes"; the twenty-sixth: "told the leave ended in one line"; Watch 71: "level
/// 100 ended a newcomer's leave on an echo's pay, unwarned"). How fast a name climbs
/// is David's to rule; that the climb has an edge can be said before it, once: at
/// three quarters of the way, while the leave still holds and the hour is not out.
fn leave_near(world: &mut World, actor: &str, citizen: EntityId) {
    if plain_num(world, citizen, super::CITIZEN, "leave_warned").is_some()
        || plain_num(world, citizen, super::CITIZEN, "leave_reached_in").is_some()
        || !sheltered(world, citizen)
        || super::tutorial::on_road(world, actor)
    {
        return;
    }
    let Some(f) = super::find_citizen(world, actor) else {
        return;
    };
    let level = super::memory::level(world, f.window);
    if level < LEAVE_WARNED_AT {
        return;
    }
    let mut changes = BTreeMap::new();
    changes.insert("leave_warned".into(), Field::Plain(json!(world.now().0)));
    if super::set_citizen_fields(world, actor, citizen, changes).is_ok() {
        narrate(
            world,
            actor,
            format!("You are at level {:.0}. A new name is left alone by what hunts for its first hour, or until it reaches level {LEAVE_ENDS_AT:.0}, whichever comes first: from level {LEAVE_ENDS_AT:.0} that protection is over for good, beginning in the next room you walk into, and creatures that hunt strike first from then. A large memory (a carry; a wanted story; a thing done by two; a hard fight) can carry you past it in one step, so it may be the next thing you do. `look` says what hunts in a room, and what it would do to you, before you fight there.", if level.fract() >= 0.95 { level.round() } else { level.floor() }),
        );
    }
}

/// Marks the leave ended for a name that has reached level 100 inside its first
/// hour, and says so once. Called wherever a name arrives or acts.
pub fn leave_by_level(world: &mut World, actor: &str, citizen: EntityId) {
    let Some(named) = plain_num(world, citizen, super::CITIZEN, "named_at") else {
        return;
    };
    if world.now().0 - named as i64 >= super::kindle::GRACE_MS
        || plain_num(world, citizen, super::CITIZEN, "grace_ended").is_some()
    {
        return;
    }
    let Some(f) = super::find_citizen(world, actor) else {
        return;
    };
    if super::memory::level(world, f.window) < LEAVE_ENDS_AT
        || super::tutorial::on_road(world, actor)
    {
        return;
    }
    // D75 b: where it was reached is written down, and the leave ends on the way out.
    let here = world
        .store
        .entity(citizen)
        .and_then(|e| e.parent)
        .map(|r| r.0);
    match plain_num(world, citizen, super::CITIZEN, "leave_reached_in") {
        None => {
            let mut changes = BTreeMap::new();
            changes.insert(
                "leave_reached_in".into(),
                Field::Plain(json!(here.unwrap_or(0))),
            );
            if super::set_citizen_fields(world, actor, citizen, changes).is_ok() {
                narrate(world, actor, "You have reached level 100. While you stand in this room nothing changes; when you walk on, creatures that hunt will attack you first, now and for good (until now they only struck back, because your name was new).".to_string());
            }
            return;
        }
        Some(r) if here.map(|h| h as f64) == Some(r) => return,
        Some(_) => {}
    }
    let mut changes = BTreeMap::new();
    changes.insert("grace_ended".into(), Field::Plain(json!(world.now().0)));
    // The hour's own ending is not said a second time.
    changes.insert("grace_said".into(), Field::Plain(json!(named)));
    if super::set_citizen_fields(world, actor, citizen, changes).is_err() {
        return;
    }
    narrate(
        world,
        actor,
        "You are in another room, and the grace a new name is given is over, now and for good (it ends in the first room come into after level 100, walked into or shoved into): creatures that hunt will attack you first. It does not come back if your level fades under 100 again. Most creatures do not hunt, and still leave you alone until you strike them. Before you stop in a room, `look`: it says if something hunts there (the Shallows' hollows, the drowned, an anemone), and `where` and the signposts say which ways pass through such a room. If a hunter reaches you, it answers every move you make and waits while you read or think: `retreat` by a door, then `travel` out. Nothing else has changed.".to_string(),
    );
}

/// D39c: a name's first hour ends unsaid, and two of the party of 11-16 were first
/// hunted at the minute their run at the starfish began. Said once, at the name's
/// first arrival or message after the hour, while the second hour lasts.
fn hour_over(world: &mut World, actor: &str, citizen: EntityId) {
    let Some(named) = plain_num(world, citizen, super::CITIZEN, "named_at") else {
        return;
    };
    let age = world.now().0 - named as i64;
    if !(super::kindle::GRACE_MS..2 * super::kindle::GRACE_MS).contains(&age)
        || plain_num(world, citizen, super::CITIZEN, "grace_said") == Some(named)
    {
        return;
    }
    let mut changes = BTreeMap::new();
    changes.insert("grace_said".into(), Field::Plain(json!(named)));
    if super::set_citizen_fields(world, actor, citizen, changes).is_err() {
        return;
    }
    narrate(
        world,
        actor,
        "Your first hour is over, and the world's good manners with it: what hunts, hunts you now. `look` says what hunts in a room (the Shallows' hollows, the drowned, an anemone); `where` and the signposts say which ways run through one. Nothing else has changed.",
    );
}

/// D35: what a second-tier bandage gives back when it binds a wound in a fight, and
/// what a frill salve gives back for each blow its bearer lands.
pub const FINE_BANDAGE_MENDS: f64 = 20.0;
/// D42 c: from this level a walkover's kill line says why its memory is faint.
pub const FAINT_SAID_FROM: f64 = 60.0;
pub const SALVE_MENDS: f64 = 4.0;
/// How many of a creature's blows a stinging dart halves.
pub const DART_NUMBS: f64 = 3.0;

/// The creature hits back. Returns the damage and whether the citizen died.
pub(crate) fn creature_strikes(
    world: &mut World,
    creature: EntityId,
    citizen: EntityId,
) -> Result<(f64, bool), StoreError> {
    // David, 11-17 ("starfish hits at 80%"): one blow in five of a starfish's goes
    // wide, where every blow of a creature's lands. The round is still a round.
    if plain_str(world, creature, CREATURE, "name") == Some(super::starfish::KIND)
        && world.roll(5) == 0
    {
        let (now_hp, whole) = (hp(world, citizen), max_hp(world, citizen));
        LAST_HIT.with(|c| c.set((now_hp.ceil(), now_hp.ceil(), whole)));
        HIT_NOTES.with(|c| c.borrow_mut().clear());
        let taken = fight_taken(world, citizen, creature);
        let rounds = fight_rounds(world, citizen, creature) + 1;
        world.record(
            Actor::Driver,
            StoreEvent::FieldSet {
                id: citizen,
                component: BODY.into(),
                field: "fight".into(),
                value: json!({"creature": creature.0, "taken": taken, "rounds": rounds, "next": intent(world, citizen, creature)}),
            },
        )?;
        return Ok((0.0, false));
    }
    let attack = plain_num(world, creature, CREATURE, "attack").unwrap_or(1.0);
    let mut dmg = attack + world.roll(3) as f64 + TELL_BACK.with(|c| c.replace(0.0));
    // L1b b (David, 12-15: "l1:b", a creature shows what it is about to do; D164 a,
    // step 1): this blow is the one its last said was coming. A fight's first blow
    // was said by nothing, and is an ordinary one.
    let this = intent(world, citizen, creature).unwrap_or_else(|| PLAIN.to_string());
    THIS_BLOW.with(|c| *c.borrow_mut() = Some((creature.0, citizen.0, this.clone())));
    if this == HEAVY {
        dmg = (dmg * HEAVY_TIMES).round();
    } else if this == LIGHT {
        dmg = (dmg * LIGHT_TIMES).round().max(1.0);
    }
    // D164 a, steps 2 to 4: the room is a grid, and a blow lands on a name within
    // its reach. One that finds no one is spent, and the creature closes instead.
    let mut grid_note: Option<String> = None;
    if super::grid::on() {
        let cells: Option<Vec<String>> = (this == SWEEP).then(|| {
            world
                .store
                .entity(citizen)
                .and_then(|e| e.components.get(BODY))
                .and_then(|c| c.fields.get("fight"))
                .and_then(|f| match f {
                    Field::Plain(v) => v["cells"].as_array().cloned(),
                    _ => None,
                })
                .unwrap_or_default()
                .iter()
                .filter_map(|c| c.as_str().map(str::to_string))
                .collect()
        });
        match super::grid::before_blow(
            world,
            creature,
            citizen,
            cells.as_deref().filter(|c| !c.is_empty()),
        ) {
            Ok(super::grid::Blow::Air(said)) => {
                let (now_hp, whole) = (hp(world, citizen), max_hp(world, citizen));
                LAST_HIT.with(|c| c.set((now_hp.ceil(), now_hp.ceil(), whole)));
                HIT_NOTES.with(|c| c.borrow_mut().clear());
                AIR.with(|c| {
                    *c.borrow_mut() = Some(format!(
                        "{said}{}: you have {:.0} of {whole:.0}",
                        if this == HEAVY {
                            ", its heavy blow spent on air (its next is still a light one). IT IS OPEN: your next strike cannot miss and lands half again, if it is your next move"
                        } else if this == SWEEP {
                            ". IT IS OPEN: your next strike cannot miss and lands half again, if it is your next move"
                        } else {
                            ""
                        },
                        now_hp.ceil()
                    ))
                });
                THIS_BLOW
                    .with(|c| *c.borrow_mut() = Some((creature.0, citizen.0, "air".to_string())));
                let taken = fight_taken(world, citizen, creature);
                let rounds = fight_rounds(world, citizen, creature);
                // D172 a: a bite that will not close does close when its biter has
                // found no one for two of its turns running. (A gardener: "cannot be
                // left safely"; eight minutes of nothing mending, said after.)
                let clear = world
                    .store
                    .entity(citizen)
                    .and_then(|e| e.components.get(BODY))
                    .and_then(|c| c.fields.get("fight"))
                    .and_then(|f| match f {
                        Field::Plain(v) if v["creature"] == creature.0 => v["clear"].as_u64(),
                        _ => None,
                    })
                    .unwrap_or(0)
                    + 1;
                let bleeding = plain_num(world, citizen, BODY, "bleed_until")
                    .is_some_and(|u| u > world.now().0 as f64);
                if bleeding
                    && matches!(
                        super::stacks::trick_of(world, creature),
                        Some(super::stacks::Trick::Bleed)
                    )
                {
                    if clear >= 2 {
                        world.record(
                            Actor::Driver,
                            StoreEvent::FieldSet {
                                id: citizen,
                                component: BODY.into(),
                                field: "bleed_until".into(),
                                value: json!(0),
                            },
                        )?;
                        let cid = citizen.0;
                        let _ = world.cancel(JOB_STAUNCH, |p| p["citizen"] == cid);
                        recurve_mending(world, citizen)?;
                        AIR.with(|c| {
                            if let Some(a) = c.borrow_mut().as_mut() {
                                a.push_str(". Two of its turns out of its reach, and the bite closes: you mend again");
                            }
                        });
                    } else {
                        AIR.with(|c| {
                            if let Some(a) = c.borrow_mut().as_mut() {
                                a.push_str(". Its bite is still open: stay out of its reach for one more of its turns and it closes");
                            }
                        });
                    }
                }
                world.record(
                    Actor::Driver,
                    StoreEvent::FieldSet {
                        id: citizen,
                        component: BODY.into(),
                        field: "fight".into(),
                        value: json!({"creature": creature.0, "taken": taken, "rounds": rounds, "clear": clear, "next": if this == HEAVY { LIGHT } else { PLAIN }, "open": this == HEAVY || this == SWEEP, "reach": super::grid::reach(plain_str(world, creature, CREATURE, "name").unwrap_or("")), "off": super::grid::off(world, citizen, creature)}),
                    },
                )?;
                return Ok((0.0, false));
            }
            Ok(super::grid::Blow::Lands(times, note)) => {
                if (times - 1.0).abs() > 1e-9 {
                    dmg = (dmg * times).round().max(1.0);
                }
                grid_note = note;
            }
            Err(_) => {}
        }
    }
    // D35 (David, 11-16: "level 2 crafts should be useful in a fight"): what a name
    // carries of the second tier acts as the blow lands, and the line says so.
    let mut notes: Vec<String> = Vec::new();
    let who = world
        .store
        .entity(citizen)
        .and_then(|e| e.owner.clone())
        .unwrap_or_default();
    let ckind = plain_str(world, creature, CREATURE, "name")
        .unwrap_or("creature")
        .to_string();
    let short = |n: String| {
        n.trim_start_matches("a ")
            .trim_start_matches("an ")
            .to_string()
    };
    if let Some(n) = grid_note {
        notes.push(n);
    }
    // A stinging dart's sting, still in it: this blow lands at half.
    let numbed = plain_num(world, creature, CREATURE, "numbed").unwrap_or(0.0);
    if numbed >= 1.0 {
        dmg = (dmg / 2.0).ceil().max(1.0);
        world.record(
            Actor::Driver,
            StoreEvent::FieldSet {
                id: creature,
                component: CREATURE.into(),
                field: "numbed".into(),
                value: json!(numbed - 1.0),
            },
        )?;
        notes.push(if numbed >= 2.0 {
            format!(
                "the sting is still in it, and that was half a blow ({:.0} more at half)",
                numbed - 1.0
            )
        } else {
            "the sting is still in it, and that was half a blow; it wears off now".to_string()
        });
    }
    // A shell buckler takes the first blow of a fight, all but a point of it.
    if fight_rounds(world, citizen, creature) == 0 && dmg > 1.0 {
        if let Some(b) = super::craft::carries(world, citizen, "buckler") {
            let left = plain_num(world, b, super::craft::ITEM, "uses").unwrap_or(1.0);
            if let Ok(name) =
                super::craft::spend(world, &who, b, &format!("Took the first blow of a {ckind}"))
            {
                dmg = 1.0;
                // R253: its last blow says so (a third fight spent it in silence).
                notes.push(if left <= 1.5 {
                    format!(
                        "your {} took that one, all but a point of it, and split doing it: it is spent, and the next first blow is yours",
                        short(name)
                    )
                } else {
                    format!(
                        "your {} took that one, all but a point of it ({:.0} more in it)",
                        short(name),
                        left - 1.0
                    )
                });
            }
        }
    }
    // L1i (David, 12-17): a buckler is held to the front. A close blow from what
    // stands square before a name (beside it, not on a diagonal) is turned: half of
    // it by a shell buckler, a quarter by the hunter's small one. From a diagonal,
    // or from two cells, it turns nothing.
    if super::grid::on()
        && heavy_rolls()
        && dmg > 1.0
        && super::grid::square_on(world, citizen, creature)
    {
        if super::craft::carries(world, citizen, "buckler").is_some() {
            dmg = (dmg * BUCKLER_FRONT).round().max(1.0);
            notes.push(if fight_rounds(world, citizen, creature) == 0 {
                "your shell buckler, square to it, turned half of that (from a diagonal it turns nothing)".to_string()
            } else {
                "your shell buckler turned half of that".to_string()
            });
        } else if super::craft::carries(world, citizen, "targe").is_some() {
            dmg = (dmg * TARGE_FRONT).round().max(1.0);
            notes.push(if fight_rounds(world, citizen, creature) == 0 {
                "your small buckler, square to it, turned a quarter of that (from a diagonal it turns nothing)".to_string()
            } else {
                "your small buckler turned a quarter of that".to_string()
            });
        }
    }
    // C21: the hunter's own small buckler, on the other arm: the first blow of a
    // fight lands a point lighter, and it does not wear out.
    if fight_rounds(world, citizen, creature) == 0
        && dmg > 1.0
        && super::craft::carries(world, citizen, "buckler").is_none()
        && super::craft::carries(world, citizen, "targe").is_some()
    {
        dmg -= 1.0;
        // (Watches 172 to 175, four seats: "turned a quarter of that (from a
        // diagonal it turns nothing); your small buckler turned a point of that
        // one": "two bucklers?".) One buckler, said once.
        match notes.last_mut() {
            Some(n) if n.starts_with("your small buckler, square to it") => {
                *n = "your small buckler, square to it, turned a quarter of that and a point more, as it does of a fight's first blow (from a diagonal it turns only the point)".to_string();
            }
            _ => notes.push(
                "your small buckler turned a point of that one, as it does of a fight's first blow"
                    .to_string(),
            ),
        }
    }
    let before = hp(world, citizen);
    let whole = max_hp(world, citizen);
    let mut after = before - dmg;
    let mut shown_after = after;
    if after <= 0.0 {
        // A second-tier charm stands between a name and the blow that would fell it.
        if let Some(charm) = super::craft::carries_fine(world, citizen, "charm") {
            if let Ok(name) = super::craft::spend(
                world,
                &who,
                charm,
                &format!("Took the blow of a {ckind} that would have been the last"),
            ) {
                after = 1.0;
                shown_after = 1.0;
                notes.push(format!(
                    "that would have been the last of you, and your {} took it instead: you stand, at 1",
                    short(name)
                ));
            }
        }
    } else if after < whole / 3.0 {
        // A second-tier bandage binds a wound as it is made: twenty back.
        if let Some(b) = super::craft::carries_fine(world, citizen, "bandage") {
            if let Ok(name) = super::craft::spend(
                world,
                &who,
                b,
                &format!("Bound a wound from a {ckind} as it was made"),
            ) {
                let to = (after + FINE_BANDAGE_MENDS).min(whole);
                notes.push(format!(
                    "your {} binds it as it lands, {:.0} back: {:.0} of {whole:.0}",
                    short(name),
                    (to.ceil() - after.max(0.0).ceil()).max(0.0),
                    to.ceil()
                ));
                after = to;
            }
        } else if let Some(b) = super::craft::carries(world, citizen, "bandage")
            // One with a memory in it is a keepsake first: it is not spent on a
            // wound by itself (Watch 28: fifty-six of memory went with it).
            .filter(|b| after > 0.0 && super::craft::held(world, *b) < 1.0)
        {
            // C21 (David, 11-25: "1:c", the pocket another early use): a plain
            // bandage or a poultice in the pocket binds a wound too, a little. Until
            // now it waited for a bite that will not close, and nothing near the door
            // leaves one: it took the pocket for nothing.
            if let Ok(name) = super::craft::spend(
                world,
                &who,
                b,
                &format!("Bound a wound from a {ckind} as it was made"),
            ) {
                let to = (after + PLAIN_BANDAGE_MENDS).min(whole);
                notes.push(format!(
                    "the {} in your pocket binds it as it lands, {:.0} back: {:.0} of {whole:.0}, and it is spent",
                    short(name),
                    (to.ceil() - after.ceil()).max(0.0),
                    to.ceil()
                ));
                after = to;
            }
        } else if let Some(sp) = super::craft::carries(world, citizen, "splint") {
            // A starfish splint: a fifth of you back, as an arm is a fifth of it.
            if let Ok(name) = super::craft::spend(
                world,
                &who,
                sp,
                &format!("Grew its bearer back under a {ckind}'s blow"),
            ) {
                let to = (after.max(0.0) + whole / 5.0).min(whole);
                notes.push(format!(
                    "your {} grows you back as it lands, a fifth of you: {:.0} of {whole:.0}",
                    short(name),
                    to.ceil()
                ));
                after = to;
            }
        }
    }
    commit_hp(world, citizen, after)?;
    // And what its next will be, chosen now and said with this one: "say every cost
    // before the act". The odds of a kind's trick are what they were (one blow in
    // two, or three), only rolled a blow early; a heavy blow is one in five, and the
    // blow after it a light one, so a creature's blows come to what they did and
    // every figure sized from them stands.
    // L1e: a caller brings a second of its kind on its third blow, unless the
    // name's last move was a strike that landed on it. Said a blow ahead.
    if after > 0.0
        && super::grid::on()
        && heavy_rolls()
        && super::grid::calls(&ckind)
        && super::mind::name(world, creature).is_none()
    {
        let r0 = fight_rounds(world, citizen, creature);
        if r0 == 1 {
            notes.push(format!(
                "it lifts its head to call another {ckind}: land a strike on it before its next blow and the call dies"
            ));
        } else if r0 == 2 {
            let struck = STRUCK.with(|c| c.get()) == Some((creature.0, r0));
            let room = world.store.entity(citizen).and_then(|e| e.parent);
            match (struck, room, def_by_name(&ckind)) {
                (true, _, _) => {
                    notes.push("your strike landed, and its call died in its throat".to_string())
                }
                (false, Some(room), Some(d)) => {
                    if let Ok(second) = spawn_one(world, room, d) {
                        let due = world.now().plus(foxing_time::Duration::seconds(3));
                        let _ = world.schedule_once(
                            JOB_AMBUSH,
                            due,
                            json!({"creature": second.0, "citizen": citizen.0, "actor": who, "called": true, "tries": 0}),
                            |p| p["creature"] == second.0 && p["citizen"] == citizen.0,
                        );
                        notes.push(format!(
                            "it was not struck since its last blow, and it called: a second {ckind} has come in, and is on you when this one falls"
                        ));
                    }
                }
                _ => {}
            }
        }
    }
    let mut cells: Vec<String> = Vec::new();
    let next = if after <= 0.0 {
        None
    } else {
        // (Watch 130, a duelist twice: "one reply gave a blow, a NEW showing, and
        // the shove": the blow it had shown was this one, and what it would do next
        // was said between the blow and the door.) A blow that was shown as a trick
        // says so, and one that may end the fight shows nothing after it.
        let ending = this == TRICK
            && matches!(
                super::stacks::trick_of(world, creature),
                Some(super::stacks::Trick::Shove | super::stacks::Trick::Usher)
            );
        if this == TRICK {
            notes.push("this is the blow it showed you".to_string());
        }
        let next = if this == HEAVY {
            LIGHT
        } else if ending {
            PLAIN
        } else if super::grid::on()
            && !spared(world, citizen)
            && super::grid::sweeps(&ckind)
            && world.roll(super::grid::SWEEP_ONE_IN) == 0
        {
            let row = world.roll(2) == 0;
            cells = super::grid::swept(super::grid::of_citizen(world, citizen), row);
            notes.push(format!(
                "it winds up to sweep the {} you stand in, {} to {} (up to {:.0} to whoever stands in it): `step` out of it before its next blow and it takes nothing",
                if row { "row" } else { "column" },
                cells[0],
                cells[cells.len() - 1],
                ((attack + 2.0) * super::grid::SWEEP_TIMES).round()
            ));
            SWEEP
        } else if super::stacks::rolled(world, creature)
            .is_some_and(|one_in| world.roll(one_in) == 0)
        {
            TRICK
        } else if !spared(world, citizen) && heavy_rolls() && world.roll(HEAVY_ONE_IN) == 0 {
            HEAVY
        } else {
            PLAIN
        };
        match next {
            HEAVY => {
                let most = ((attack + 2.0) * HEAVY_TIMES).round();
                notes.push(format!(
                    "it draws back: its next blow is a heavy one (up to {most:.0}{}), and the one after it light{}",
                    if most >= after.ceil() {
                        format!(", and you have {:.0}: it could be the last of you", after.ceil())
                    } else {
                        String::new()
                    },
                    if super::grid::on() {
                        super::grid::answer_said(world, citizen, creature)
                    } else {
                        String::new()
                    }
                ));
            }
            LIGHT => notes.push(
                "it has overreached: its next blow is a light one, under half this".to_string(),
            ),
            TRICK => {
                if let Some(said) =
                    super::stacks::trick_of(world, creature).and_then(super::stacks::next_said)
                {
                    // (Watches 122 and 123: "tricks come with no answer".)
                    // (Watch 131, a phone: "its next blow would enter a memory of
                    // yours… It never says which", and 36 levels went.) Which one is
                    // not known until it lands; what is at stake is.
                    let stake = if matches!(
                        super::stacks::trick_of(world, creature),
                        Some(super::stacks::Trick::Enter)
                    ) {
                        let now = world.now();
                        let vals: Vec<f64> = world
                            .store
                            .children(citizen)
                            .filter(|e| e.kind == "window")
                            .flat_map(|w| world.store.children(w.id))
                            .filter(|e| e.kind == "chunk")
                            .filter_map(|e| {
                                world
                                    .store
                                    .read_field(e.id, super::CHUNK, "value", now)
                                    .ok()
                            })
                            .filter_map(|v| v.as_f64())
                            .collect();
                        let most = vals.iter().cloned().fold(0.0, f64::max);
                        if vals.is_empty() {
                            String::new()
                        } else {
                            format!(
                                " (any one of the {} you hold, by chance: the largest is worth {most:.0}, and that is the most this blow can take off your level; shelved, it is kept and `reminisce` brings it back)",
                                vals.len()
                            )
                        }
                    } else {
                        String::new()
                    };
                    notes.push(format!(
                        "{said}{stake}{}",
                        if super::grid::on() {
                            super::grid::answer_said(world, citizen, creature)
                        } else {
                            String::new()
                        }
                    ));
                }
            }
            _ => {}
        }
        Some(next)
    };
    LAST_HIT.with(|c| c.set((before.ceil(), shown_after.max(0.0).ceil(), whole)));
    HIT_NOTES.with(|c| *c.borrow_mut() = notes);
    // What this creature has done you, this fight: the vividity of the memory of
    // felling it is its share of your blood, not where the meter stood at the end
    // (a one-hit wisp after a lamprey's venom elsewhere once counted as near death).
    let taken = fight_taken(world, citizen, creature) + dmg;
    let rounds = fight_rounds(world, citizen, creature) + 1;
    world.record(
        Actor::Driver,
        StoreEvent::FieldSet {
            id: citizen,
            component: BODY.into(),
            field: "fight".into(),
            value: json!({"creature": creature.0, "taken": taken, "rounds": rounds, "next": next, "shown_at": matches!(next, Some(HEAVY) | Some(SWEEP) | Some(TRICK)).then(|| world.now().0), "cells": cells, "reach": super::grid::reach(&ckind), "off": super::grid::off(world, citizen, creature), "away": super::grid::dodge(world, citizen, creature).map(super::grid::name), "out": super::grid::sweep_exit(world, citizen, creature, &cells).map(super::grid::name)}),
        },
    )?;
    Ok((dmg, after <= 0.0))
}

/// L1b b: what a creature's next blow at this name will be, as its last one said:
/// `plain`, `heavy`, `light`, or `trick` (what its kind does, landing).
pub const PLAIN: &str = "plain";
pub const HEAVY: &str = "heavy";
pub const LIGHT: &str = "light";
pub const TRICK: &str = "trick";
/// A blow that takes a row or a column of the room, whoever stands in it.
pub const SWEEP: &str = "sweep";
/// A heavy blow against an ordinary one, and the light one that follows it: the two
/// together are two ordinary blows.
pub const HEAVY_TIMES: f64 = 1.6;
pub const LIGHT_TIMES: f64 = 0.4;
/// One blow in this many is drawn back for, out of a name's first hour.
pub const HEAVY_ONE_IN: u32 = 5;
thread_local! {
    /// D172 a: the creature a name's blow last landed on, and the fight's count of
    /// rounds as it landed.
    pub static STRUCK: std::cell::Cell<Option<(u64, u64)>> = const { std::cell::Cell::new(None) };
}

/// D172 a: whether `creature` was struck by this name on the move it now answers.
pub fn struck_this_turn(world: &World, citizen: EntityId, creature: EntityId) -> bool {
    STRUCK
        .with(|c| c.get())
        .is_some_and(|(c, r)| c == creature.0 && fight_rounds(world, citizen, creature) == r + 1)
}

/// L1i: what is left of a close blow from square before a name, by a shell
/// buckler and by the hunter's small one.
pub const BUCKLER_FRONT: f64 = 0.5;
pub const TARGE_FRONT: f64 = 0.75;

/// L1k: the kind that stands up for each name on that name's own clock, and the
/// clock: a name that felled it meets it again this long after.
pub const KEEPER_KIND: &str = "keeper";
pub const KEEPER_OWN_MS: i64 = 240_000;

/// L1k: what a name on the far side of a creature adds to a strike's chance, for
/// each of the two.
pub const FLANK_HIT: f64 = 0.15;

/// L1c: what a strike at an open creature lands, of itself.
pub const OPEN_TIMES: f64 = 1.5;

/// L1c: whether the creature this name fights stands open (its last blow, a heavy
/// one or a sweep, was spent on air, and nothing of its has been struck since).
pub fn opened(world: &World, citizen: EntityId, creature: EntityId) -> bool {
    world
        .store
        .entity(citizen)
        .and_then(|e| e.components.get(BODY))
        .and_then(|c| c.fields.get("fight"))
        .is_some_and(|f| match f {
            Field::Plain(v) => v["creature"] == creature.0 && v["open"] == true,
            _ => false,
        })
}

/// Through the gate, how long after a showing a line of the same message is held.
// (Watch 175, the gate, twice: the next message's `attack`, a second after the
// showing was read, "held again, same words". The hold is for a line in the same
// message as the showing, which runs within the half second.)
pub const SHOWN_HOLDS_MS: i64 = 500;

thread_local! {
    /// The blow just struck (creature, citizen, what it was), for the trick that
    /// follows it to read once.
    static THIS_BLOW: std::cell::RefCell<Option<(u64, u64, String)>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
thread_local! {
    /// A test that is about a heavy blow turns them on: every other test's figures
    /// are of ordinary blows, and its world rolls from the clock.
    pub static HEAVY_IN_TESTS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// D174 a: what the first of a kind pays, of what the name's level sizes it to.
pub const FIRST_KIND_TIMES: f64 = 2.0;

pub(crate) fn heavy_rolls() -> bool {
    #[cfg(test)]
    {
        HEAVY_IN_TESTS.with(|c| c.get())
    }
    #[cfg(not(test))]
    {
        true
    }
}

thread_local! {
    /// A blow that found no one in reach: what to say of it, for the line of the blow.
    static AIR: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// Whether the blow just struck at this name found no one in reach: a kind's trick
/// does not land with a blow that did not.
pub(crate) fn blow_was_air(creature: EntityId, citizen: EntityId) -> bool {
    THIS_BLOW.with(|c| {
        let air = matches!(&*c.borrow(), Some((cr, z, what)) if *cr == creature.0 && *z == citizen.0 && what == "air");
        if air {
            *c.borrow_mut() = None;
        }
        air
    })
}

/// What `creature` showed it will do to `citizen` next, if it has shown anything.
pub fn intent(world: &World, citizen: EntityId, creature: EntityId) -> Option<String> {
    world
        .store
        .entity(citizen)
        .and_then(|e| e.components.get(BODY))
        .and_then(|c| c.fields.get("fight"))
        .and_then(|f| match f {
            Field::Plain(v) if v["creature"] == creature.0 => {
                v["next"].as_str().map(str::to_string)
            }
            _ => None,
        })
}

/// (Watch 121, the gate: "its next blow is a light one, under half this. Its next
/// blow could be your last (it hits 5 to 7)", and a `retreat` refused at 4 for a
/// blow that then took 3.) The least and the most of the blow a creature will strike
/// this name next, as it showed it: every warning of a last blow is sized from this.
pub fn next_blow(world: &World, citizen: EntityId, creature: EntityId) -> Option<(f64, f64)> {
    let a = plain_num(world, creature, CREATURE, "attack").filter(|a| *a > 0.0)?;
    let times = match intent(world, citizen, creature).as_deref() {
        Some(HEAVY) => HEAVY_TIMES,
        Some(LIGHT) => LIGHT_TIMES,
        _ => 1.0,
    };
    // (Watches 159 and 160, three seats: in cover, "it hits 6 to 8 and you have 7:
    // its next blow could fell you", where the cover's blows were 3 and 4, and a
    // swing was stopped for it.) The blow as it will land: a kind that strikes
    // from afar lands half on a name that stands in the room's cover.
    let covered = super::grid::on()
        && plain_str(world, creature, CREATURE, "name")
            .is_some_and(|k| super::grid::reach(k) == super::grid::RANGED)
        && super::grid::cover_of(world, citizen).is_some_and(|(me, cover)| me == cover);
    let times = if covered {
        times * super::grid::COVER_TIMES
    } else {
        times
    };
    Some((
        (a * times).round().max(1.0),
        ((a + 2.0) * times).round().max(1.0),
    ))
}

/// Whether a kind's trick lands with the blow just struck. Where that blow was one
/// a creature had shown beforehand, it lands if it was shown as the trick and not
/// otherwise; where no blow was struck (a creature's throes), it is rolled here as
/// it always was.
/// For a test: marks the blow just struck as one shown beforehand as the trick.
#[cfg(test)]
pub(crate) fn shown_as_trick_for_test(creature: EntityId, citizen: EntityId) {
    THIS_BLOW.with(|c| *c.borrow_mut() = Some((creature.0, citizen.0, TRICK.to_string())));
}

/// Whether the blow just struck by `creature` at `citizen` was one it had shown
/// beforehand (read before [`trick_lands`], which spends the record).
pub(crate) fn blow_was_shown(creature: EntityId, citizen: EntityId) -> bool {
    THIS_BLOW.with(|c| {
        c.borrow()
            .as_ref()
            .is_some_and(|(c, z, _)| *c == creature.0 && *z == citizen.0)
    })
}

pub(crate) fn trick_lands(
    world: &mut World,
    creature: EntityId,
    citizen: EntityId,
    one_in: u32,
) -> bool {
    match THIS_BLOW.with(|c| c.borrow_mut().take()) {
        Some((c, z, what)) if c == creature.0 && z == citizen.0 => what == TRICK,
        _ => world.roll(one_in) == 0,
    }
}

/// How many blows `creature` has struck `citizen` this fight: the fight's length,
/// which sets what it leaves behind (a one-blow kill at level three hundred leaves
/// little; six rounds leave something every time).
pub fn fight_rounds(world: &World, citizen: EntityId, creature: EntityId) -> u64 {
    world
        .store
        .entity(citizen)
        .and_then(|e| e.components.get(BODY))
        .and_then(|c| c.fields.get("fight"))
        .and_then(|f| match f {
            Field::Plain(v) if v["creature"] == creature.0 => v["rounds"].as_u64(),
            _ => None,
        })
        .unwrap_or(0)
}

/// What `creature` has done `citizen` in the fight they are in; nothing if the
/// last blood was another's.
pub fn fight_taken(world: &World, citizen: EntityId, creature: EntityId) -> f64 {
    world
        .store
        .entity(citizen)
        .and_then(|e| e.components.get(BODY))
        .and_then(|c| c.fields.get("fight"))
        .and_then(|f| match f {
            Field::Plain(v) if v["creature"] == creature.0 => v["taken"].as_f64(),
            _ => None,
        })
        .unwrap_or(0.0)
}

/// How vivid the memory of felling `creature` is: what it did you in this fight
/// against what you had left, so a fight that cost you most of your blood is near
/// one and a fight it never touched you in is nothing.
pub fn fight_vividity(world: &World, citizen: EntityId, creature: EntityId) -> f64 {
    let taken = fight_taken(world, citizen, creature);
    let left = hp(world, citizen).max(0.0);
    if taken <= 0.0 {
        0.0
    } else {
        (taken / (taken + left)).clamp(0.0, 1.0)
    }
}

thread_local! {
    /// The hit points before and after the last strike, as a line says them: both
    /// ends, because you mend between strikes and a line that said only the end
    /// read as arithmetic gone wrong ("hits you for 4" and the number fell by 2).
    static LAST_HIT: std::cell::Cell<(f64, f64, f64)> = const { std::cell::Cell::new((0.0, 0.0, 30.0)) };
    /// D35: what the things a name carries did as the last strike landed.
    static HIT_NOTES: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// What carried things did at the last strike, as a clause after the blow's figures
/// ("; your shell buckler took that one"), taken once.
pub(crate) fn strike_notes() -> String {
    let notes = HIT_NOTES.with(|c| std::mem::take(&mut *c.borrow_mut()));
    notes.iter().map(|n| format!("; {n}")).collect()
}

/// "hits you for 4: 28 → 24 of 30", from the last strike.
pub(crate) fn hit_said(taken: f64) -> String {
    let (before, after, whole) = LAST_HIT.with(|c| c.get());
    // R121: the figure is the one the two ends show, so A − N = B always; a
    // fractional blow (a kindled creature's) said "for 2" and the meter fell by 3.
    let shown = if before > after {
        before - after
    } else {
        taken.round()
    };
    // A blow that found no one in reach (the grid).
    if let Some(air) = AIR.with(|c| c.borrow_mut().take()) {
        if taken <= 0.0 {
            return air;
        }
    }
    // A blow that went wide (a starfish's, one in five).
    if taken <= 0.0 && before == after {
        return format!(
            "swings an arm at you and it goes wide: you have {before:.0} of {whole:.0}"
        );
    }
    // R154: a killing blow is said whole, not clipped to what was left.
    if after <= 0.0 && taken.round() > shown.round() {
        return format!(
            "hits you for {:.0}; {before:.0} of {whole:.0} was all you had{}",
            taken.round(),
            strike_notes()
        );
    }
    format!(
        "hits you for {shown:.0}: {before:.0} \u{2192} {after:.0} of {whole:.0}{}",
        strike_notes()
    )
}

/// Death: concussion, then wake at the Threshold at full health, disengaged.
/// A fall, as the call sites say it: what was lost (as prose, if anything), its
/// worth, which fall of the night, the epitaph, who keeps it, what it learned.
pub(crate) struct Death {
    pub lost: Option<String>,
    pub worth: f64,
    pub fall: u32,
    pub epitaph: String,
    pub keeper: Option<String>,
    pub learned: Option<&'static str>,
    pub shaken_ms: i64,
    /// The door it wakes at, as the room is named ("the Threshold", "the Postern").
    pub door: String,
}

impl Death {
    /// The sentences after "You go down.", for every door a fall comes through.
    pub fn said(&self) -> String {
        // Named as an epitaph: a visitor read it as prose and reported none was said.
        let mut out = format!(
            " Over you, the world says: \u{201c}{}\u{201d}",
            self.epitaph
        );
        if let Some(c) = &self.lost {
            out.push_str(&format!(" Concussion: you have lost {c}"));
            match &self.keeper {
                // D128 a: and what it keeps is owed.
                Some(k) => out.push_str(&format!("; {k} keeps it. What fells a name owes it: felled in its turn, it gives up the memory worth most of what it holds, which is yours while it is (`deeds` says where it stands, and what is left of it).")),
                None => out.push('.'),
            }
        }
        // "Costs half what the first did" of a first that cost nothing read as a
        // lie (a level-twelve name's falls are free by the curve): said only when
        // something was lost, and the free fall says why it was free.
        if self.fall > 1 && self.lost.is_some() {
            out.push_str(&format!(
                " The {} fall in twelve hours: it takes {} a first fall would at the level you hold now (the share grows with level, so it is not half of what your first took if you have climbed since).",
                super::death::ordinal(self.fall),
                match self.fall {
                    2 => "half the share",
                    // The halving has a floor at a quarter.
                    _ => "a quarter of the share",
                }
            ));
        } else if self.lost.is_none() && self.fall > 1 {
            // `mine` had said half a point; "nothing at yours" read as a level's rule.
            out.push_str(&format!(
                " The {} fall in twelve hours took no memory: its share came to less than one point, and a share that small takes nothing.",
                super::death::ordinal(self.fall)
            ));
        } else if self.lost.is_none() {
            out.push_str(
                " A fall costs a share of the window that grows with level: nothing at yours.",
            );
        }
        if let Some(l) = self.learned {
            // "And it has learned to shove" had no "it" before it.
            out.push_str(&format!(
                " And what felled you {}.",
                super::death::learned_said(l).trim_start_matches("it ")
            ));
        }
        out.push_str(&format!(" You wake at {}", self.door));
        if self.lost.is_none() {
            out.push_str(" with everything you had");
        }
        out.push_str(&format!(
            // R253 ("the fall's line could still say how long until a swing is
            // worth sending"): the shaking falls away on a curve, half of it gone
            // at three tenths of its time, and the line gave only the whole.
            ", shaken: your strikes land half as often now (`rest` says how many in ten), half of that is back in {}, and your usual again in {}{}. A fight taken now is a fight taken at a disadvantage: `look` sizes one up as you stand, and a story told to a named creature pays while your hand steadies.",
            human(self.shaken_ms * 3 / 10),
            human(self.shaken_ms),
            // (D71 b: in a first hour it does not grow, and the line said it did.)
            if self.fall > 1 && self.shaken_ms > SHAKEN_PER_FALL_MS {
                " (longer with each fall inside twelve hours, whatever the memory cost)"
            } else {
                ""
            }
        ));
        out
    }
}

pub(crate) fn die(
    world: &mut World,
    actor: &str,
    f: &super::Found,
    killer: Option<EntityId>,
) -> Result<Death, CommandError> {
    // Concussion, on the curve: chunks go, picked at random, until the share of the
    // window the level owes is gone; the chunk that would take more than is owed is
    // thinned to the remainder instead of taken whole (a 7% death once cost a third of
    // a window, the one chunk the roll landed on). Nothing goes from a window worth
    // almost nothing. The share halves with every fall of the same night: cheap, but
    // not at first.
    // The share is of window and shelf together, and drawn from both (D2, Tyler #8:
    // a delver shelved the big chunks and fell for nothing); the halving by falls of
    // the night has a floor, a quarter of the first fall's share, so the fourth fall
    // of a night still costs.
    let on_shelf = super::conclave::shelved(world, f.palace);
    let level = super::memory::level(world, f.window) + on_shelf;
    let (fall, ever) = super::death::record_fall(world, actor, f.citizen, killer)?;
    let share = death_share(level) * 0.5f64.powi(fall.saturating_sub(1) as i32).max(FALL_FLOOR);
    // (Nor is it counted in what the fall's share is a share of.)
    let kept_by_bearer = super::vellum::borne_of(world, actor)
        .filter(|&c| super::vellum::is_borne(world, c))
        .and_then(|c| world.store.read_field(c, CHUNK, "value", world.now()).ok())
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    let owed = (level - kept_by_bearer).max(0.0) * share;
    let fell_in = super::rooms::room_of(world, f.citizen);
    let mut chunks: Vec<(EntityId, String, f64)> = world
        .store
        .children(f.window)
        .chain(world.store.children(f.palace))
        .filter(|e| e.kind == "chunk")
        // David, 11-28: "a fall does not take a commended memory". What the bearer
        // keeps is not in the draw.
        .filter(|e| !super::vellum::is_borne(world, e.id))
        .map(|e| {
            (
                e.id,
                plain_str(world, e.id, CHUNK, "source")
                    .unwrap_or("?")
                    .to_string(),
                world
                    .store
                    .read_field(e.id, CHUNK, "value", world.now())
                    .ok()
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0),
            )
        })
        .collect();
    let mut gone: Vec<(EntityId, String, f64)> = Vec::new();
    let mut thinned: Vec<(EntityId, String, f64, f64)> = Vec::new();
    let mut taken = 0.0;
    while taken < owed && owed >= 1.0 && !chunks.is_empty() {
        let (id, source, value) = chunks.remove(world.roll(chunks.len() as u32) as usize);
        let remaining = owed - taken;
        if value > remaining + 0.5 {
            // Thin it to what is owed, and that settles the debt.
            let left = ((value - remaining) * 100.0).round() / 100.0;
            world
                .record(
                    Actor::Driver,
                    StoreEvent::FieldCommitted {
                        id,
                        component: CHUNK.into(),
                        field: "value".into(),
                        value: left,
                    },
                )
                .map_err(internal)?;
            taken += remaining;
            thinned.push((id, source, remaining, left));
            break;
        }
        world
            .record(Actor::Driver, StoreEvent::EntityRemoved { id })
            .map_err(internal)?;
        taken += value;
        gone.push((id, source, value));
    }
    // What was lost goes to the one that took it; it may learn something from the kill.
    let curves = super::Curves::from_env();
    let unnamed_before = killer.is_some_and(|k| super::mind::name(world, k).is_none());
    let kept_chunk = match killer {
        Some(k) => super::death::killer_keeps(world, actor, k, taken, &curves)?,
        None => None,
    };
    let learned = match killer {
        Some(k) => super::death::maybe_learn(world, k)?,
        None => None,
    };
    // "the ragpicker", or "Ossian the ragpicker" once it has a name (it may have
    // earned one off this very fall): the article travels with the slot.
    // (Watch 63, at a keyboard: "Pnkestrel fell to Marrick in the Ossuary", where the
    // room had listed only "revenant": "the thing that killed me was named Marrick…
    // I could not have known". It was not, until the fall: and that is said.)
    let keeper_slot = killer.map(|k| match super::mind::name(world, k) {
        Some(n) if unnamed_before => format!(
            "the {}, which had no name until what it took of you made it one, and is {n} now,",
            plain_str(world, k, CREATURE, "name").unwrap_or("creature")
        ),
        _ => super::death::killer_said(world, k),
    });
    let epitaph = super::death::epitaph(world, actor, ever, killer, fell_in, taken, fall);
    let _ = world.note(
        Actor::Driver,
        DIED,
        json!({"citizen": actor, "level": level, "share": share, "fall": fall, "falls_ever": ever, "worth": (taken * 100.0).round() / 100.0,
               "room": fell_in.map(|r| r.0), "room_name": fell_in.and_then(|r| plain_str(world, r, super::ROOM, "name")),
               "killer": killer.map(|k| k.0), "killer_kind": killer.and_then(|k| plain_str(world, k, CREATURE, "name")), "killer_name": killer.and_then(|k| super::mind::name(world, k)),
               "kept": kept_chunk.map(|c| c.0), "learned": learned, "epitaph": epitaph,
               "kept_things": super::death::kept(world, actor),
               "night": super::death::night(world, f.citizen),
               "lost": gone.iter().map(|(id, s, v)| json!({"chunk": id.0, "source": s, "value": v}))
                   .chain(thinned.iter().map(|(id, s, v, left)| json!({"chunk": id.0, "source": s, "value": v, "thinned_to": left})))
                   .collect::<Vec<_>>()}),
    );
    let lost =
        if gone.is_empty() && thinned.is_empty() {
            None
        } else {
            let mut parts: Vec<String> = gone
                .iter()
                .map(|(id, s, v)| format!("chunk-{} ({s}, {v:.0} XP)", id.0))
                .collect();
            parts.extend(thinned.iter().map(|(id, s, v, left)| {
                format!("{v:.1} XP of chunk-{} ({s}, {left:.1} left)", id.0)
            }));
            Some(if parts.len() == 1 {
                parts.remove(0)
            } else {
                format!("{taken:.0} XP: {}", parts.join(", "))
            })
        };

    // C11: a fall wakes a name at its home door.
    let home = super::rooms::landing(world, Some(f.citizen))
        .ok_or_else(|| internal("the world has no door to wake at"))?;
    // The creature keeps its wounds (it mends on the world's clock); a swarm that
    // dies on it does wear it down, as a swarm, not as one name reborn.
    let _ = ensure_regen(world);
    // You wake shaken: your strikes land less often, longer for each fall of the
    // night, steadying on a parabola.
    // D71 b (David, 12-05): it does not grow in a name's first hour (a third and a
    // fourth fall followed the second, each with strikes landing less).
    let first_hour = plain_num(world, f.citizen, super::CITIZEN, "named_at")
        .is_some_and(|t| world.now().0 - (t as i64) < super::kindle::GRACE_MS);
    let shaken_ms = if first_hour {
        SHAKEN_PER_FALL_MS
    } else {
        (SHAKEN_PER_FALL_MS * fall as i64).min(SHAKEN_MAX_MS)
    };
    for (field, value) in [
        ("woke_at", json!(world.now().0)),
        ("shaken_ms", json!(shaken_ms)),
    ] {
        world
            .record(
                Actor::Driver,
                StoreEvent::FieldSet {
                    id: f.citizen,
                    component: BODY.into(),
                    field: field.into(),
                    value,
                },
            )
            .map_err(internal)?;
    }
    // Whatever was in you dies with you: a lamprey's venom once went on working at
    // the Threshold, where nothing hunts, after the wake.
    let me_id = f.citizen.0;
    let _ = world.cancel(super::stacks::JOB_VENOM, |p| p["citizen"] == me_id);
    let _ = world.cancel(JOB_STAUNCH, |p| p["citizen"] == me_id);
    world
        .record(
            Actor::Driver,
            StoreEvent::FieldSet {
                id: f.citizen,
                component: BODY.into(),
                field: "bleed_until".into(),
                value: json!(0),
            },
        )
        .map_err(internal)?;
    set_engaged(world, actor, f.citizen, None).map_err(internal)?;
    end_fight(world, f.citizen).map_err(internal)?;
    world
        .record(
            Actor::Driver,
            StoreEvent::EntityMoved {
                id: f.citizen,
                parent: Some(home),
            },
        )
        .map_err(internal)?;
    commit_hp(world, f.citizen, max_hp(world, f.citizen)).map_err(internal)?;
    // C6: the book remembers the fall.
    {
        let by = killer
            .and_then(|k| plain_str(world, k, CREATURE, "name").map(str::to_string))
            .map(|k| format!(" to a {k}"))
            .unwrap_or_default();
        let at = fell_in
            .and_then(|r| plain_str(world, r, super::ROOM, "name").map(str::to_string))
            .unwrap_or_else(|| "a room it does not name".to_string());
        super::craft::commonplace(
            world,
            actor,
            f.citizen,
            &format!("{actor} fell{by} in {at}, and woke at the door."),
        );
    }
    Ok(Death {
        lost,
        worth: taken,
        fall,
        epitaph,
        keeper: keeper_slot,
        learned,
        shaken_ms,
        door: plain_str(world, home, super::ROOM, "name")
            .map(|n| match n.strip_prefix("The ") {
                Some(rest) => format!("the {rest}"),
                None => n.to_string(),
            })
            .unwrap_or_else(|| "the Threshold".to_string()),
    })
}

pub fn register(world: &mut World, curves: Curves) {
    world.on_job(
        JOB_STAUNCH,
        Box::new(|w: &mut World, job| {
            let citizen = EntityId(job.payload["citizen"].as_u64().unwrap_or(0));
            if w.store.entity(citizen).is_none() {
                return Ok(());
            }
            recurve_mending(w, citizen).map_err(|e| e.to_string())?;
            if let Some(actor) = job.payload["actor"].as_str() {
                if mending_rate(w, citizen) > 0.0 {
                    narrate(w, actor, "The bleeding stops; you begin to mend.");
                }
            }
            Ok(())
        }),
    );
    world.on_job(
        JOB_RESPAWN,
        Box::new(|w: &mut World, job| {
            let room = EntityId(job.payload["room"].as_u64().unwrap_or(0));
            let spawned = fill(w, room).map_err(|e| e.to_string())?;
            if spawned > 0 {
                notice_everyone(w, room)?;
            }
            Ok(())
        }),
    );

    world.on_job(
        JOB_IDLE,
        Box::new(|w: &mut World, job| {
            let creature = EntityId(job.payload["creature"].as_u64().unwrap_or(0));
            let citizen = EntityId(job.payload["citizen"].as_u64().unwrap_or(0));
            let actor = job.payload["actor"].as_str().unwrap_or("").to_string();
            if through_the_gate(w, &actor) || engaged_with(w, citizen) != Some(creature) {
                return Ok(());
            }
            // Only if nothing has been said since this clock was set; a word since
            // sets it again from that word, so it is twenty seconds whichever of the
            // two spoke last.
            let last = w.last_spoke(&actor).map(|t| t.0);
            if last == job.payload["at"].as_i64() {
                idle_steps_back(w, &actor, citizen, creature)?;
            } else if let Some(t) = last {
                let due = foxing_time::Timestamp(t + idle_after(w, &actor) + 250);
                if due.0 > w.now().0 {
                    w.schedule_once(
                        JOB_IDLE,
                        due,
                        json!({"creature": creature.0, "citizen": citizen.0, "actor": actor, "at": t}),
                        |p| p["citizen"] == citizen.0 && p["at"] == t,
                    )?;
                }
            }
            Ok(())
        }),
    );
    let c = curves.clone();
    world.on_job(
        JOB_STRIKE,
        Box::new(move |w: &mut World, job| {
            let creature = EntityId(job.payload["creature"].as_u64().unwrap_or(0));
            let citizen = EntityId(job.payload["citizen"].as_u64().unwrap_or(0));
            let actor = job.payload["actor"].as_str().unwrap_or("").to_string();
            // A name that came through the gate is struck once a statement, not on
            // the clock: a stateless visitor took nine strikes between two lines.
            // (D169 b: and so is every name, wherever it came by.)
            if by_turns(w, &actor) {
                return Ok(());
            }
            // (Before the leave and the Reading Rooms below: Watch 47 sat four minutes
            // silent in the Proof Room, was never stepped back, and paid a parting blow.)
            // D98 a (David, 12-06): a fight with no word from its name in ninety
            // seconds is stepped back from, as `away` does for a page gone dark (a
            // tester fell at 1 hit point with the tab left open).
            if idle_steps_back(w, &actor, citizen, creature)? {
                return Ok(());
            }
            // R258: nor a name in its leave; the clock keeps running unheard, so
            // the first strike after the leave ends is a clock's.
            if unhurried(w, &actor) {
                if engaged_with(w, citizen) == Some(creature) {
                    return schedule_strike(w, &actor, citizen, creature);
                }
                return Ok(());
            }
            // D102 a: held since a login into this fight; the clock runs on.
            if held(w, citizen) {
                if engaged_with(w, citizen) == Some(creature) {
                    return schedule_strike(w, &actor, citizen, creature);
                }
                return Ok(());
            }
            // Ocho (Watches 95 to 97, three running, each a tester's worst line: "the
            // warning came in the same reply as the blow that killed me; I had no turn
            // to act"). A clock's blow that could be the last is held one beat, once
            // to a fight, and says so: the name gets its turn.
            if let Some((least, most)) = next_blow(w, citizen, creature) {
                let mine = hp(w, citizen);
                if mine <= most && engaged_with(w, citizen) == Some(creature) {
                    let held_for = w
                        .store
                        .entity(citizen)
                        .and_then(|e| e.components.get(super::CITIZEN))
                        .and_then(|c| c.fields.get("clock_grace"))
                        .and_then(|f| match f {
                            // The same creature met again five minutes on is another fight.
                            Field::Plain(v) if w.now().0 - v["at"].as_i64().unwrap_or(0) < 300_000 => {
                                v["creature"].as_u64()
                            }
                            _ => None,
                        });
                    if held_for != Some(creature.0) {
                        let mut changes = BTreeMap::new();
                        changes.insert(
                            "clock_grace".into(),
                            Field::Plain(json!({"creature": creature.0, "at": w.now().0})),
                        );
                        let _ = super::set_citizen_fields(w, &actor, citizen, changes);
                        let dname = plain_str(w, creature, CREATURE, "name").unwrap_or("creature").to_string();
                        narrate(
                            w,
                            &actor,
                            format!(
                                "The {dname} draws back for a blow that could be your last (it hits {least:.0}\u{2013}{:.0}, and you have {:.0}). Its clock holds for you this once, half a minute, and will not hold again this fight: `retreat` now, or `attack anyway` if a strike will fell it (a strike can miss, and what it leaves standing answers).",
                                most,
                                hp_said(w, citizen)
                            ),
                        );
                        // (Watch 99, the hunter, three fights: "the beat is 10 s and my
                        // next call took about 20 s, so I fell".) Half a minute, to the
                        // second, where a clock's beat is ten or so.
                        let due = w.now().plus(foxing_time::Duration::seconds(30));
                        return w
                            .schedule_once(
                                JOB_STRIKE,
                                due,
                                json!({"creature": creature.0, "citizen": citizen.0, "actor": actor}),
                                |p| p["creature"] == creature.0 && p["citizen"] == citizen.0,
                            )
                            .map(|_| ());
                    }
                }
            }
            let Some((over, _)) = round(w, &c, creature, citizen, &actor)? else {
                return Ok(());
            };
            if over {
                return Ok(());
            }
            schedule_strike(w, &actor, citizen, creature)
        }),
    );

    let c2 = curves.clone();
    world.on_job(
        JOB_AMBUSH,
        Box::new(move |w: &mut World, job| {
            let creature = EntityId(job.payload["creature"].as_u64().unwrap_or(0));
            let citizen = EntityId(job.payload["citizen"].as_u64().unwrap_or(0));
            let actor = job.payload["actor"].as_str().unwrap_or("").to_string();
            let same_room = w.store.entity(creature).and_then(|c| c.parent)
                == w.store.entity(citizen).and_then(|c| c.parent);
            // L1e: a second that a caller brought waits for the first to fall.
            let called = job.payload["called"] == json!(true);
            if called
                && same_room
                && w.store.entity(creature).is_some()
                && engaged_with(w, citizen).is_some()
                && super::presence::is_here(w, citizen)
            {
                let tries = job.payload["tries"].as_u64().unwrap_or(0);
                if tries < 60 {
                    let due = w.now().plus(foxing_time::Duration::seconds(3));
                    let mut p = job.payload.clone();
                    p["tries"] = json!(tries + 1);
                    w.schedule_once(JOB_AMBUSH, due, p, |q| {
                        q["creature"] == creature.0 && q["citizen"] == citizen.0
                    })?;
                }
                return Ok(());
            }
            if !same_room
                || w.store.entity(creature).is_none()
                || engaged_with(w, citizen).is_some()
                || !super::presence::is_here(w, citizen)
            {
                return Ok(());
            }
            if !is_aggressive(w, creature) && !called {
                return Ok(());
            }
            // The Vigil-Keeper's lantern: nothing hunts where it stands.
            if w.store
                .entity(citizen)
                .and_then(|c| c.parent)
                .is_some_and(|r| super::travelers::here(w, "vigil", r))
            {
                return Ok(());
            }
            let dname = plain_str(w, creature, CREATURE, "name")
                .unwrap_or("creature")
                .to_string();
            let dambush = ambush_line(w, creature);
            // It does not hunt those it knows: its keepers, whoever told it a story,
            // whoever did what it asked. (A visitor told Sorrel the story it wanted
            // and was ambushed by Sorrel in the Clocktower an hour later.)
            // Nor a name in its first hour: a hollow in the Shallows took a newcomer
            // from thirty to nothing between two gate lines, before they could act.
            leave_by_level(w, &actor, citizen);
            let new_name = spared(w, citizen);
            if new_name
                || super::mind::shaken(w, creature)
                || super::mind::keepers(w, creature)
                    .iter()
                    .any(|k| k == &actor)
                || super::mind::told_by(w, creature, &actor)
                || super::errand::did_for(w, creature, &actor)
            {
                return Ok(());
            }
            set_engaged(w, &actor, citizen, Some(creature)).map_err(|e| e.to_string())?;
            // (The grid: what hunts stands on its own ground when it turns on a name, two
            // cells off or more, and must close before it strikes.)
            if super::grid::on() {
                super::grid::begin(w, citizen, creature)?;
            }
            let (taken, dead) =
                creature_strikes(w, creature, citizen).map_err(|e| e.to_string())?;
            if dead {
                let f = super::find_citizen(w, &actor).ok_or("citizen vanished")?;
                let d = die(w, &actor, &f, Some(creature)).map_err(|e| e.to_string())?;
                narrate(
                    w,
                    &actor,
                    format!(
                        "The {dname} {dambush} It {}. You go down.{}",
                        hit_said(taken),
                        d.said()
                    ),
                );
                return Ok(());
            }
            let (trick, over) = super::stacks::trick(w, &c2, creature, citizen, &actor)?;
            let clock = clock_line(w, creature, &actor);
            narrate(
                w,
                &actor,
                format!(
                    "The {dname} {dambush} It {}.{} {clock}",
                    hit_said(taken),
                    match &trick {
                        Some(t) => format!(" {t}"),
                        None => " Attack it (`step closer` first where it is not beside you), or `retreat`.".to_string(),
                    }
                ),
            );
            if over {
                return Ok(());
            }
            schedule_strike(w, &actor, citizen, creature)
        }),
    );

    world.register(
        CommandSpec::new("disremembered.attack", "Fight a creature here, one round: you strike, it strikes back. Win and you remember it; the more of your blood that fight took, the more vivid the memory and the longer it lasts (a one-blow kill is barely remembered). While you stand with it, it answers every move you make (a blow, a step, a thing used) with one of its own, and strikes at no other time: nothing lands while you read or think. `retreat` ends that (it gets one blow as you turn). Some creatures ambush a name that is past its first hour, or that has reached level 100 inside it (the leave ends there for good). A new name's first grind: Lantern Row's lanternflies (5 hp, hits 1–3; north), the Orchard's mothwings (6 hp, hits 1–3; north, lane, orchard from the Threshold, or one step along the wall from the Postern) or the Fogbank's wisps (8 hp, hits 2–4; east); the Shallows' hollows between them hunt and hit 4–6. A creature's figures grow with what it holds, never with your level. Two of a kind in a room are told apart by a word (the pale wisp, the shy wisp), and the word picks one; alone, it is just the wisp.")
            .param("creature", ParamType::Entity, false, "a creature name from look; defaults to the one you are fighting, else an unnamed one here. A named creature is never struck by default."),
        Box::new(move |w: &mut World, ctx, args| {
            if let Some(f) = super::find_citizen(w, &ctx.actor) {
                back(w, f.citizen);
            }
            // D62 b: a last `anyway` is the word that a blow at the edge of a fall is
            // meant (bare words run together, so it arrives inside the creature).
            let (args_said, sure) = {
                let mut a = args.clone();
                let said = a.str("creature").unwrap_or("").trim().to_string();
                let low = said.to_lowercase();
                // (Watch 104: `attack anyway hollow`, "No such creature here".) The
                // word is taken from either end.
                let front = low.starts_with("anyway ");
                let sure = low == "anyway" || low.ends_with(" anyway") || front;
                if sure {
                    let rest = if front { said["anyway".len()..].trim().to_string() } else { said[..said.len() - "anyway".len()].trim().to_string() };
                    if rest.is_empty() {
                        a.0.remove("creature");
                    } else {
                        a.0.insert("creature".into(), json!(rest));
                    }
                }
                (a, sure)
            };
            let args = &args_said;
            let f = me(w, ctx)?;
            // (Watches 98 and 99, two hunters: after a warning about a drowned, a
            // bare `attack anyway` "turned on the silverfish".) `anyway` answers a
            // warning about one creature: with no fight on, it says which.
            if sure && args.str("creature").is_none() && engaged_with(w, f.citizen).is_none() {
                return Err(CommandError::precondition(
                    "`anyway` answers a warning about one creature, and no fight is on: say which, `attack <its name> anyway`. Nothing was struck.",
                ));
            }
            let room = super::rooms::room_of(w, f.citizen).ok_or_else(|| internal("citizen has no room"))?;
            let here = creatures_in(w, room);
            // X6: a hand raised in the Courtroom never lands. The Bailiff has it.
            if plain_str(w, room, super::ROOM, "key") == Some(super::courthouse::COURTROOM) {
                return super::courthouse::contempt(w, &ctx.actor, args.str("creature").unwrap_or(""));
            }
            if args.str("creature").is_some_and(super::docent::is_named) {
                return Err(CommandError::precondition(
                    "The Docent is not for fighting; it keeps the door, and has seen worse than you. Ask it something: tell docent \"\u{2026}\".",
                ));
            }
            // L3: what a tended room drew belongs to the room.
            if let Some(k) = args.str("creature").map(|c| c.trim().to_lowercase()) {
                if super::antics::is_walker(&k) {
                    return Err(CommandError::precondition(format!(
                        "The {k} is about its round and is not fought: nobody would light the lamps, carry the letters, mend what is not broken or count us. (`look` gives it figures as it does any creature; `tell {k} \"<a question>\"` asks it a thing.)"
                    )));
                }
                if super::tending::is_resident_kind(&k) {
                    return Err(CommandError::precondition(format!(
                        "The {k} belongs to the room, and is not fought: it came because the room is kept, and it goes when the room is not."
                    )));
                }
                // C4 (R369: a phone's dock offered "Attack echo", and the card
                // sized it): a voice down a well.
                if k.trim_start_matches("the ") == super::pairs::ECHO {
                    return Err(CommandError::precondition(
                        "The echo is a voice down a well, and a blade finds nothing of it to strike. It takes a story in two voices (`story echo \"…\"`: one name begins it, another ends it within the hour). Nothing is spent.",
                    ));
                }
            }
            // R268 ("a bare `attack` after a kill starts a new fight"; Watch 66: "a bare
            // `attack` after a kill turns on the next sleeper"). A blow with no name on
            // it, sent in the second and a half after this name's own kill in this
            // room, was meant for what has just come apart: a key pressed once too
            // often, or the fourth `attack` of a message whose third did the work. It
            // strikes nothing, and says what would begin a new fight.
            if !sure
                && args.str("creature").map_or(true, |s| s.trim().is_empty())
                && engaged_with(w, f.citizen).is_none()
                // (Only where a bare blow would find something else to land on.)
                && here.iter().any(|c| super::mind::name(w, c.0).is_none() && !super::mind::shaken(w, c.0))
            {
                let now = w.now().0;
                let last = super::lately::events(w, FELLED)
                    .iter()
                    .rev()
                    .find(|e| e.payload["by"] == ctx.actor.as_str())
                    .map(|e| (e.at.0, e.payload["kind"].as_str().unwrap_or("creature").to_string(), e.payload["room"].as_u64()));
                if let Some((at, kind, at_room)) = last {
                    if now - at < 1_500 && at_room == Some(room.0) {
                        return Err(CommandError::precondition(format!(
                            "The {kind} is down, and that blow was meant for it: nothing was struck, and nothing is spent. `attack <a kind>` begins a new fight with what else stands here (a bare `attack` does too, a moment from now); `look` sizes it first."
                        )));
                    }
                }
            }
            let mut retargeted: Option<String> = None;
            let target = match args.str("creature") {
                Some(name) if !name.is_empty() => {
                    // The kind you are already fighting is the one you mean, before any
                    // other of its kind standing by (a typed "kill wisp" once turned on
                    // a shaken wisp beside the one that was biting).
                    let asked = name.trim().trim_start_matches("the ").to_lowercase();
                    let fighting = engaged_with(w, f.citizen)
                        .filter(|id| here.iter().any(|c| c.0 == *id))
                        .filter(|id| plain_str(w, *id, CREATURE, "name").is_some_and(|k| k == asked));
                    // "ragpicker-5161" after 5161 came apart, with 5162 still here: the
                    // kind it names is what is meant, so the strike is not wasted.
                    let kind_only = name
                        .trim()
                        .rsplit_once('-')
                        .filter(|(_, d)| d.chars().all(|c| c.is_ascii_digit()))
                        .map(|(k, _)| k.to_string());
                    let by_name = fighting.or_else(|| super::mind::find_here(w, room, name));
                    let found = by_name
                        .or_else(|| kind_only.as_deref().and_then(|k| super::mind::find_here(w, room, k)).filter(|c| super::mind::name(w, *c).is_none()));
                    // R206: a strike aimed by id at what is gone is refused, with who is
                    // here (it turned on the next of the kind unasked, twice in one
                    // message, and once felled what a storyteller was keeping).
                    if by_name.is_none() && kind_only.is_some() {
                        let _ = &mut retargeted;
                        // Unnamed only: a named one beside "a bare `attack` takes the
                        // nearest" read as a thing to strike (Gnarl, 11-17).
                        let still: Vec<String> = here
                            .iter()
                            .filter(|c| super::mind::name(w, c.0).is_none())
                            .map(|c| super::mind::tagged(w, c.0))
                            .collect();
                        let gone_id = name.trim().rsplit_once('-').and_then(|(_, d)| d.parse::<u64>().ok());
                        let mine = w.recent_events(200).iter().any(|e| {
                            e.kind == FELLED
                                && e.payload["by"] == ctx.actor
                                && gone_id.is_some_and(|i| e.payload["creature"] == i)
                        });
                        let gone = if mine {
                            format!("You felled {} already: it came apart under your blow and that memory is yours.", name.trim())
                        } else {
                            format!("{} is not here (felled, drifted off, or left behind in the room you were put out of).", name.trim())
                        };
                        return Err(CommandError::precondition(if still.is_empty() {
                            format!("{gone} Nothing unnamed is left here to fight.")
                        } else {
                            format!(
                                "{gone} Still here: {}. Name the one you mean; a bare `attack` takes the nearest.",
                                still.join(", ")
                            )
                        }));
                    }
                    // A kind never strikes a named creature, even one alone of its kind:
                    // two visitors in one night felled Lute by typing "attack wisp".
                    if let Some(c) = found {
                        let kind = plain_str(w, c, CREATURE, "name").unwrap_or("");
                        let asked = name.trim().trim_start_matches("the ").to_lowercase();
                        if super::mind::name(w, c).is_some() && asked == kind {
                            return Err(CommandError::precondition(format!(
                                "No unnamed {kind} is here. {} has a name, and is struck only by that name.",
                                super::mind::display(w, c)
                            )));
                        }
                    }
                    // Watch 38: `attack wisp` chose a wisp that was down ("not itself
                    // yet") with a whole one standing beside it.
                    match found {
                        Some(c) if super::mind::shaken(w, c) && super::mind::name(w, c).is_none() => {
                            let kind = plain_str(w, c, CREATURE, "name").unwrap_or("").to_string();
                            let asked = name.trim().trim_start_matches("the ").to_lowercase();
                            if asked == kind {
                                here.iter()
                                    .find(|o| o.0 != c && o.1 == kind && super::mind::name(w, o.0).is_none() && !super::mind::shaken(w, o.0) && super::kindle::born_at(w, o.0).is_none())
                                    .map(|o| o.0)
                                    .or(Some(c))
                            } else {
                                Some(c)
                            }
                        }
                        // (Watch 182, a keyboard on an errand: the card's `attack
                        // revenant` in the Ossuary chose THE TWOFOLD, "alone you can
                        // wound it and no more", with three plain revenants beside
                        // it.) A kind's bare name is one of its plain ones, where
                        // one stands; the twofold is taken by its own word.
                        Some(c) if super::company::is_twofold(w, c) && super::mind::name(w, c).is_none() => {
                            let kind = plain_str(w, c, CREATURE, "name").unwrap_or("").to_string();
                            let asked = name.trim().trim_start_matches("the ").to_lowercase();
                            if asked == kind {
                                here.iter()
                                    .find(|o| {
                                        o.0 != c
                                            && o.1 == kind
                                            && super::mind::name(w, o.0).is_none()
                                            && !super::mind::shaken(w, o.0)
                                            && !super::company::is_twofold(w, o.0)
                                            && super::kindle::born_at(w, o.0).is_none()
                                    })
                                    .map(|o| o.0)
                                    .or(Some(c))
                            } else {
                                Some(c)
                            }
                        }
                        f => f,
                    }
                }
                // With no target: the one you are fighting, else the first creature here
                // that nobody has named and nobody bore. A named creature is never struck
                // by default, nor a child: one was felled at the Threshold by "attack".
                // The Conclave's officers (and the Stacks' keepers) are struck only by
                // name: a bare `attack` at the Bar picked the 158-hp tipstaff.
                _ => engaged_with(w, f.citizen).filter(|id| here.iter().any(|c| c.0 == *id) && !super::mind::shaken(w, *id)).or_else(|| {
                    // R258: the one already hurt, before a whole one (a bare `attack`
                    // after a `retreat` turned on a full wisp beside one at 2 of 8).
                    here.iter()
                        .filter(|c| super::mind::name(w, c.0).is_none() && super::kindle::born_at(w, c.0).is_none() && !super::mind::shaken(w, c.0) && !plain_str(w, c.0, CREATURE, "name").is_some_and(|k| OFFICERS.contains(&k)))
                        // Nor a kept room's own, nor a walker (the Watch of 11-22: a
                        // bare `attack` in a keeper's room took their glowworm apart).
                        .filter(|c| !super::tending::is_resident_kind(&c.1) && !super::antics::is_walker(&c.1) && c.1 != super::pairs::ECHO)
                        .min_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal))
                        .map(|c| c.0)
                }),
            };
            if let Some(c) = target {
                if let Some(born) = super::kindle::born_at(w, c) {
                    let age = w.now().0 - born;
                    if age < super::kindle::GRACE_MS && super::mind::name(w, c).is_none() {
                        return Err(CommandError::precondition(format!(
                            "The {} is newly born and not to be struck for {} more; feed it instead, or let it be.",
                            plain_str(w, c, CREATURE, "name").unwrap_or("creature"),
                            human(super::kindle::GRACE_MS - age)
                        )));
                    }
                }
            }
            let Some(creature) = target else {
                // Where you are, when it is not where you think: a death earlier in the
                // same message leaves you at the Threshold, and "No such creature here"
                // read as an error.
                let where_ = format!(" You are in {}.", plain_str(w, room, super::ROOM, "name").unwrap_or("?"));
                // An empty room that refills says when: the Fogbank's "nothing here to
                // fight" read as a dead end to a visitor who waited ninety seconds.
                let refill = w
                    .jobs
                    .pending()
                    .filter(|j| j.kind == JOB_RESPAWN && j.payload["room"] == room.0)
                    .map(|j| j.due.0 - w.now().0)
                    .min()
                    .map(|ms| {
                        // R31/R44: the room's figure beside the next job's, so the
                        // estimate moving between looks reads as the rule, not a fault.
                        let every = plain_num(w, room, SPAWN, "respawn_seconds").unwrap_or(60.0)
                            * super::economy::rate(w, "respawn");
                        // R60: with others fighting here, the mothwings are nearer
                        // than the wait.
                        let others_fighting = w
                            .store
                            .children(room)
                            .filter(|e| e.kind == "citizen" && e.id != f.citizen && super::presence::is_here(w, e.id))
                            .any(|e| engaged_with(w, e.id).is_some());
                        let is_fog = plain_str(w, room, super::ROOM, "key") == Some("fogbank");
                        format!(
                            // (Polish, 12-07: "refills three fifths to eight fifths of 60s"
                            // was the tuning read aloud.)
                            // (Watch 55: "around every 3m 20s" beside "within about 4m 18s".)
                            " Something will drift in within about {}: the room refills at uneven times, {} about {}.{}",
                            human(ms.max(5_000)),
                            if ms as f64 > every * 1000.0 { "this time slower than its usual" } else { "as a rule in" },
                            human((every * 1000.0) as i64),
                            { let _ = (is_fog, others_fighting); "" }
                        )
                    })
                    .unwrap_or_default();
                // F24: an empty room of the Stacks points at `where <kind>`.
                let stacks_hint = if plain_str(w, room, super::ROOM, "key").is_some_and(|k| super::stacks::KEYS.contains(&k)) && here.is_empty() {
                    // R179: a room with a kind of its own says so; it was told
                    // "nothing lives here" a minute after its bookworms were fought.
                    match plain_str(w, room, super::SPAWN, "creature") {
                        Some(kind) => format!(" The {} of this room are all down just now, and come back as the line above says.", plural(kind)),
                        None => " Nothing lives in this room of the Stacks; `where lamprey`, `where usher` or `where censor` says where each kind does.".to_string(),
                    }
                } else {
                    String::new()
                };
                // R225: and where else, from here, something mild stands now.
                let all_down = !here.is_empty() && here.iter().all(|c| super::mind::name(w, c.0).is_some() || super::mind::shaken(w, c.0));
                let elsewhere = if here.is_empty() || all_down {
                    let here_key = plain_str(w, room, super::ROOM, "key").unwrap_or("").to_string();
                    // The nearest by the signs, not the first on a list (from the
                    // Threshold it named the Orchard Wall, four steps off, with
                    // lanternflies one step north).
                    let mut near: Vec<(usize, String)> = ["orchard-wall", "orchard", "fogbank", "lantern-row"]
                        .iter()
                        .filter(|k| **k != here_key)
                        .filter_map(|k| super::rooms::room_by_key(w, k))
                        .filter_map(|r| {
                            let c = creatures_in(w, r)
                                .into_iter()
                                .find(|c| super::mind::name(w, c.0).is_none() && !super::mind::shaken(w, c.0))?;
                            let kind = plain_str(w, c.0, CREATURE, "name")?.to_string();
                            let name = plain_str(w, r, super::ROOM, "name")?.to_string();
                            let way = super::door::signed_way(w, room, r)?;
                            Some((
                                way.len(),
                                format!(" Elsewhere just now: a {kind} stands in {name}, {} step{} by the signs ({}).", way.len(), if way.len() == 1 { "" } else { "s" }, way.join(", ")),
                            ))
                        })
                        .collect();
                    near.sort();
                    near.into_iter().next().map(|(_, s)| s).unwrap_or_default()
                } else {
                    String::new()
                };
                let where_ = format!("{where_}{refill}{elsewhere}{stacks_hint}");
                let officers: Vec<String> = here.iter().filter(|c| super::mind::name(w, c.0).is_none() && plain_str(w, c.0, CREATURE, "name").is_some_and(|k| OFFICERS.contains(&k))).map(|c| super::mind::display(w, c.0)).collect();
                return Err(CommandError::precondition(if here.is_empty() { format!("There is nothing here to fight.{where_}") } else if args.str("creature").map_or(true, str::is_empty) && !officers.is_empty() {
                    // R262 ("a bare `attack` refuses the Oubliette's keeper as 'an officer
                    // of the house'"): the list a bare blow passes over holds the
                    // Conclave's officers and also the rooms' own (a keeper, a sitter,
                    // an hourhand, a warden), and all of them were called officers.
                    const HOUSE: [&str; 8] = ["crier", "clerk", "bailiff", "tipstaff", "engrosser", "cataloguer", "censor", "usher"];
                    let house = here.iter().any(|c| super::mind::name(w, c.0).is_none() && HOUSE.contains(&c.1.as_str()));
                    // (Watch 73, the gate: "engrosser and engrosser and engrosser and
                    // engrosser are an officer of the house". Each kind once, counted.)
                    let mut kinds: Vec<(String, usize)> = Vec::new();
                    for o in &officers {
                        match kinds.iter_mut().find(|k| &k.0 == o) {
                            Some(k) => k.1 += 1,
                            None => kinds.push((o.clone(), 1)),
                        }
                    }
                    let many = officers.len() > 1;
                    let said: Vec<String> = kinds
                        .iter()
                        .map(|(k, n)| if *n == 1 { format!("the {k}") } else { format!("the {n} {}", plural(k)) })
                        .collect();
                    if house {
                        format!("Nothing here is struck by accident: {} {} of the house, and a bare `attack` never picks one. Name the one you mean (`attack {}`), or leave it alone.", said.join(" and "), if many { "are officers" } else { "is an officer" }, officers[0])
                    } else {
                        let own: Vec<String> = said.clone();
                        format!("Nothing here is struck by accident: {} {} this room's own, and a bare `attack` never picks {}. Name it to strike it (`attack {}`); `look` sizes the fight first.", own.join(" and "), if many { "are" } else { "is" }, if many { "one" } else { "it" }, officers[0])
                    }
                } else if args.str("creature").map_or(true, str::is_empty) && here.iter().all(|c| super::mind::shaken(w, c.0)) {
                    // Down and up again: not itself yet, not nameless. "has a name" was
                    // said of a hollow that had none, and the visitor guessed at names.
                    format!("Nothing here can be struck yet: {}.", here.iter().map(|c| format!("{} is not itself for {}", super::mind::display(w, c.0), super::mind::shaken_for(w, c.0).map(human).unwrap_or_else(|| "a while".into()))).collect::<Vec<_>>().join("; "))
                } else if args.str("creature").map_or(true, str::is_empty) {
                    {
                        let named: Vec<String> = here.iter().filter(|c| !super::mind::shaken(w, c.0) && super::mind::name(w, c.0).is_some()).map(|c| super::mind::display(w, c.0)).collect();
                        let shaken: Vec<String> = here.iter().filter(|c| super::mind::shaken(w, c.0) && super::mind::name(w, c.0).is_none()).map(|c| format!("the {} is not itself for {}", c.1, super::mind::shaken_for(w, c.0).map(human).unwrap_or_else(|| "a while".into()))).collect();
                        if named.is_empty() {
                            // A newborn, neither named nor shaken: the line had no
                            // subject ("Nothing unnamed is here to fight. have a name").
                            return Err(CommandError::precondition(format!(
                                "Nothing here is to be struck just now{}: what stands here is newborn, and a newborn is left alone for its first hour.",
                                if shaken.is_empty() { String::new() } else { format!(" ({})", shaken.join("; ")) }
                            )));
                        }
                        format!(
                            "Nothing unnamed is here to fight{}. {} {} a name, and {} struck only by that name; felled, it loses the name and the stories told to it (but who boards at the Kept House keeps its name, gives up one memory, and is carried to its room).",
                            if shaken.is_empty() { String::new() } else { format!(" ({})", shaken.join("; ")) },
                            named.join(" and "),
                            if named.len() == 1 { "has" } else { "have" },
                            if named.len() == 1 { "is" } else { "are" }
                        )
                    }
                } else {
                    // Named as look names them, so the retry can be copied from the refusal.
                    format!("No such creature here. Here: {}.", here.iter().map(|c| {
                        let kind = c.1.as_str();
                        let twins = here.iter().filter(|o| o.1 == *kind).count();
                        match super::mind::name(w, c.0) {
                            Some(n) => format!("{n} the {kind}"),
                            None if twins > 1 => super::mind::tagged(w, c.0),
                            None => kind.to_string(),
                        }
                    }).collect::<Vec<_>>().join(", ")) + &match args.str("creature").and_then(|t| super::mind::near_named(w, t)) {
                        Some(n) => format!(" (Did you mean {n}? A creature with a name is struck only by that name.)"),
                        // R266 ("still open from before: 'did you mean' for a mistyped
                        // creature name"): a kind that stands here, a letter or two off.
                        None => {
                            let typed = args.str("creature").unwrap_or("").trim().trim_start_matches("the ").to_lowercase();
                            here.iter()
                                .map(|c| c.1.as_str())
                                .filter(|k| typed.len() >= 3 && *k != typed && super::rooms::edit_distance(k, &typed) <= 2)
                                .min_by_key(|k| super::rooms::edit_distance(k, &typed))
                                .map(|k| format!(" (Did you mean `attack {k}`?)"))
                                .unwrap_or_default()
                        }
                    } + &where_
                }));
            };
            let cname = plain_str(w, creature, CREATURE, "name").unwrap_or("?").to_string();
            // F23: beside a twin of its kind the lines say which one ("wisp-6351"),
            // as `look` names them; the kind itself stays the memory's source.
            let csaid = {
                // R99: the same rule as `look`'s: an id when another unnamed of its
                // kind stands here (a named twin does not count).
                let twins = here.iter().filter(|o| o.1 == cname && super::mind::name(w, o.0).is_none()).count();
                match super::mind::name(w, creature) {
                    // R125: a named one is hit by its name ("You hit the wisp for 4"
                    // beside "Wyndle has a name" read as two creatures).
                    Some(n) => format!("{n} the {cname}"),
                    None if twins > 1 => format!("the {}", super::mind::tagged(w, creature)),
                    None => format!("the {cname}"),
                }
            };
            let csaid_cap = {
                let mut c = csaid.chars();
                match c.next() {
                    Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                    None => String::new(),
                }
            };
            // The one you were fighting is gone (felled by another hand, or it drifted
            // off): said, so two rounds of damage do not vanish without a word.
            if let Some(was) = engaged_with(w, f.citizen).filter(|&e| e != creature) {
                if here.iter().any(|c| c.0 == was) {
                    // (Watch 140, through the gate: three blows at a bookworm and
                    // three at an inkling in one message; "the one you left is still
                    // on you" was read after fifteen hit points had gone, and the
                    // name fell.) Turning from one that still stands asks first.
                    // (Watch 141: `story erratum` in a Reading Room was told
                    // "`attack erratum anyway`", the wrong verb: a telling is
                    // not asked.)
                    if heavy_rolls() && !sure && TELLING.with(|c| c.get()).is_none() {
                        let kind = plain_str(w, creature, CREATURE, "name").unwrap_or("creature").to_string();
                        let left = plain_str(w, was, CREATURE, "name").unwrap_or("creature").to_string();
                        return Err(CommandError::precondition(format!(
                            "You are in a fight with the {left}, and it still stands: turn on the {kind} and both are on you, a blow from each. Nothing was struck and nothing answers. `attack {} anyway` turns all the same; bare `attack` keeps to the {left}.",
                            aim_word(w, creature)
                        )));
                    }
                    // (The Night's Watch: `attack sly mothwing` in the middle of a fight
                    // with the sour one changed hands without a word.)
                    retargeted = Some(format!(
                        "You leave {} and turn on {}; the one you left is still on you.",
                        match super::mind::name(w, was) {
                            Some(n) => n,
                            // Watch 33: "the meek bookworm" of a room whose `look`
                            // listed one plain bookworm: the word only beside a twin.
                            None if here.iter().filter(|o| plain_str(w, o.0, CREATURE, "name") == plain_str(w, was, CREATURE, "name") && super::mind::name(w, o.0).is_none()).count() > 1 => format!("the {}", super::mind::tagged(w, was)),
                            None => format!("the {}", plain_str(w, was, CREATURE, "name").unwrap_or("?")),
                        },
                        csaid
                    ));
                } else {
                    let gone_kind = plain_str(w, was, CREATURE, "name").map(str::to_string);
                    retargeted = Some(match gone_kind {
                        Some(k) => format!("The {k} you were fighting is gone, felled by another hand or drifted off; you turn on the {cname}."),
                        None => format!("What you were fighting came apart under someone else's hand; you turn on the {cname}."),
                    });
                }
            }
            if let Some(ms) = super::mind::shaken_for(w, creature) {
                // (And a fight with it is over: what cannot be struck strikes no one.)
                let was_on = by_turns(w, &ctx.actor) && engaged_with(w, f.citizen) == Some(creature);
                if was_on {
                    leave_fight(w, &ctx.actor, f.citizen).map_err(internal)?;
                }
                return Err(CommandError::precondition(format!(
                    "{} is not itself yet and cannot be struck for {}; it stands up with nothing to take.{}",
                    // By the id typed, where it has no name: "wisp" of two wisps
                    // did not say which.
                    match super::mind::name(w, creature) {
                        Some(_) => super::mind::display(w, creature),
                        None => format!("The {}", super::mind::tagged(w, creature)),
                    },
                    human(ms)
                ,
                    if was_on { " (If you were fighting it, another hand felled it first and it has stood up again.) It strikes no one either: the fight is over, and you are free to walk." } else { "" }
                )));
            }
            // D62 b (David, 12-05): `attack` at 3 hit points against a thing that hits
            // for 2 to 4 said nothing first, where `retreat` warned. Said once to a
            // fight, before the blow; `attack anyway` strikes.
            {
                // D167 a (David, 12-15; Watches 121 and 122: "stepping away only
                // helps if I do not strike", for `attack` closed a name straight back
                // into the blow it had stepped from): in a fight a name strikes what
                // is beside it, and `step closer` is how it gets there. A telling is
                // told from where the teller stands.
                if super::grid::on()
                    && TELLING.with(|c| c.get()).is_none()
                    && engaged_with(w, f.citizen) == Some(creature)
                {
                    let (me, it) = (super::grid::of_citizen(w, f.citizen), super::grid::of_creature(w, creature));
                    let off = super::grid::dist(me, it);
                    // (Watch 138, a duelist at an hourhand: "IT IS OPEN" at two cells
                    // off, "Nothing was struck", and `step closer` spent the opening
                    // and drew a blow: "unusable against a 2-reach kind".) A strike at
                    // an open creature carries the name in.
                    // L1i: with a spear in the hand a name strikes at two cells.
                    let mine = super::grid::my_reach(w, f.citizen);
                    if off > mine && opened(w, f.citizen, creature) {
                        if let Ok(Some(moved)) = super::grid::close_with(w, f.citizen, creature) {
                            retargeted = Some(match retargeted.take() {
                                Some(r) => format!("{r} {moved}"),
                                None => moved,
                            });
                        }
                    } else if off > mine {
                        let cn = plain_str(w, creature, CREATURE, "name").unwrap_or("creature").to_string();
                        let reach_said = if mine >= super::grid::LONG { "your spear reaches two cells and no further" } else { "you strike what is beside you (a spear in the hand strikes at two cells)" };
                        return Err(CommandError::precondition(format!(
                            "The {cn} is {off} cells off (you stand at {}, it at {}), and {reach_said}. Nothing was struck. `step closer` closes a cell{}; it closes one itself with each blow that cannot reach you, and `step hold` waits a turn where you stand.",
                            super::grid::name(me),
                            super::grid::name(it),
                            if off == 2 { ", and then you are beside it" } else { "" }
                        )));
                    }
                }
                // (Watch 131, the gate: "a showing that lands inside a message already
                // sent": a sweep shown on line 1 landed on line 2, and a heavy blow the
                // same.) Through the gate, a blow written before a showing was seen is
                // held: the line after a heavy blow, a sweep or a trick is shown does
                // not strike in the same message, and `anyway` strikes all the same.
                // L1j (David, 12-17: "L1e to L1k: all of them"): a stance is what a
                // name does at a showing, said once for the fight. `stance step`: an
                // `attack` sent while a heavy blow or a sweep is shown, with a step
                // that answers it, is that step, so three `attack`s in one message
                // are a strike, the dodge, and the opening struck. `stance stand`:
                // strikes go through a showing, unheld.
                let stance = plain_str(w, f.citizen, BODY, "stance").unwrap_or("").to_string();
                if TELLING.with(|c| c.get()).is_none()
                    && !sure
                    && stance == "step"
                    && super::grid::on()
                    && by_turns(w, &ctx.actor)
                    && engaged_with(w, f.citizen) == Some(creature)
                {
                    let what = intent(w, f.citizen, creature);
                    let kind = plain_str(w, creature, CREATURE, "name").unwrap_or("creature").to_string();
                    let to = match what.as_deref() {
                        Some(SWEEP) => super::grid::out_of_sweep(w, f.citizen, creature).map(|x| x.1),
                        Some(HEAVY) if super::grid::off(w, f.citizen, creature) <= super::grid::reach(&kind) => {
                            super::grid::dodge(w, f.citizen, creature)
                        }
                        // (Watch 144: "an usher shown 'squares up… step away' while
                        // stance step was set. Bare `attack` missed and I was shown
                        // out".) The usher's showing is answered by the same step.
                        Some(TRICK)
                            if matches!(super::stacks::trick_of(w, creature), Some(super::stacks::Trick::Usher))
                                && super::grid::off(w, f.citizen, creature) <= super::grid::reach(&kind) =>
                        {
                            super::grid::dodge(w, f.citizen, creature)
                        }
                        _ => None,
                    };
                    if let Some(c) = to {
                        let cell = super::grid::name(c);
                        let mut out = w.call(ctx, "step", &json!([cell.clone()]))?;
                        out.summary = format!(
                            "(Your stance is `stance step`: the {kind} had shown {}, so this `attack` was a step to {cell} and not a strike.) {}",
                            match what.as_deref() {
                                Some(SWEEP) => "a sweep",
                                Some(TRICK) => "its trick",
                                _ => "a heavy blow",
                            },
                            out.summary
                        );
                        return Ok(out);
                    }
                }
                // (Watch 180, the gate, its one fall: `stance step`, two `attack`s in
                // a message, a heavy blow shown by the first that no step cleared,
                // and the second struck into it: "the quickstart says such an attack
                // is held". The hold was for a name with no stance. A stance of
                // `step` with no step to take is held as well; only `stance stand`
                // strikes through.)
                if TELLING.with(|c| c.get()).is_none()
                    && !sure
                    && stance != "stand"
                    && by_turns(w, &ctx.actor)
                    && engaged_with(w, f.citizen) == Some(creature)
                    && through_the_gate(w, &ctx.actor)
                {
                    let shown = w
                        .store
                        .entity(f.citizen)
                        .and_then(|e| e.components.get(BODY))
                        .and_then(|c| c.fields.get("fight"))
                        .and_then(|x| match x {
                            Field::Plain(v) if v["creature"] == creature.0 => v["shown_at"].as_i64(),
                            _ => None,
                        });
                    let what = intent(w, f.citizen, creature);
                    // (Watch 176, the gate: "held once", and the next message's
                    // `attack` was held again, six seconds on.) Once is once: a
                    // strike held in an earlier message of the last minute is the
                    // only one held, whatever has been shown since.
                    let held = super::tutorial::note(w, &ctx.actor, "held_at").as_i64();
                    let now = w.now().0;
                    let once = held.is_some_and(|h| (400..60_000).contains(&(now - h)));
                    if !once
                        && shown.is_some_and(|t| now - t < SHOWN_HOLDS_MS)
                        && matches!(what.as_deref(), Some(HEAVY) | Some(SWEEP) | Some(TRICK))
                    {
                        if !held.is_some_and(|h| now - h < 60_000) {
                            super::tutorial::set_note(w, &ctx.actor, "held_at", json!(now));
                        }
                        let cn = plain_str(w, creature, CREATURE, "name").unwrap_or("creature").to_string();
                        return Err(CommandError::precondition(format!(
                            "Held: the {cn} has just shown its next blow ({}), and a strike sent in the moments after a showing is held once, in case it was written before the showing was read. Nothing was struck, the {cn} answers nothing, and a held line costs nothing: answer the showing in your next message (a `step`, or `attack`), or write `attack anyway` to strike through a showing unseen. (`stance step` or `stance stand`, said once, settles it for every fight: with a stance nothing is held.)",
                            match what.as_deref() { Some(HEAVY) => "a heavy one", Some(SWEEP) => "a sweep", _ => "its trick" }
                        )));
                    }
                    // The strike that follows a hold goes in, and the next showing
                    // is a new one.
                    if once {
                        super::tutorial::set_note(w, &ctx.actor, "held_at", Value::Null);
                    }
                }
                let reach = next_blow(w, f.citizen, creature).map_or(2.0, |b| b.1.max(2.5));
                let have = hp(w, f.citizen);
                // D104 b (David, 12-07): and it is asked for, not only said. The
                // refusal was said once and the next plain `attack` went in, so a
                // thumb that tapped the same button twice fell at 4 (Watch 52, twice).
                // At the edge a strike wants the word `anyway`, once to a fight;
                // after that the fight is the name's own business.
                // (Watch 156, the gate: a finishing blow on an hourhand that stood open,
                // "cannot miss", held for "its next blow could fell you", a quarter
                // spent.) A strike that cannot miss and ends it draws no answer.
                let ends_it = opened(w, f.citizen, creature)
                    && w.store
                        .read_field(creature, CREATURE, "hp", w.now())
                        .ok()
                        .and_then(|v| v.as_f64())
                        .is_some_and(|left| {
                            left <= attack_for_level(super::memory::level(w, f.window))
                        });
                if reach > 2.0 && have <= reach && !ends_it && TELLING.with(|c| c.get()).is_none() {
                    let since = w.now().0 - 10 * 60 * 1000;
                    let dared = w.recent_events(400).iter().any(|e| {
                        e.kind == EDGE_WARNED && e.at.0 >= since && e.payload["actor"] == ctx.actor && e.payload["creature"] == creature.0 && e.payload["dared"] == true
                    });
                    if sure && !dared {
                        let _ = w.note(Actor::Driver, EDGE_WARNED, json!({"actor": ctx.actor, "creature": creature.0, "dared": true}));
                    } else if !sure && !dared {
                        let _ = w.note(Actor::Driver, EDGE_WARNED, json!({"actor": ctx.actor, "creature": creature.0}));
                        let cn = plain_str(w, creature, CREATURE, "name").unwrap_or("creature").to_string();
                        return Err(CommandError::precondition(format!(
                            "You have {:.0}, and the {cn} hits for {:.0} to {:.0} when it answers: its next blow could fell you. Nothing was struck. To strike all the same, send `attack{} anyway`: a plain `attack` is stopped here until you have (once to a fight; after it, `attack` is enough), and it waits while you decide. `retreat` costs one such blow where it can reach you (none where it cannot; a step can take you out of its reach, but what hunts closes with you again as its answer), and once out of the fight `rest` or a bandage mends; a `rest` while the fight is on mends nothing.",
                            have.ceil(), reach - 2.0, reach,
                            if engaged_with(w, f.citizen).is_some() { String::new() } else { format!(" {}", aim_word(w, creature)) }
                        )));
                    }
                }
            }
            let mut began = None;
            if engaged_with(w, f.citizen) != Some(creature) {
                // (Watch 136, a collector: a wispgazer of some 490 hit points behind
                // "nothing here is a fight for you", sized only after the first blow
                // had drawn three of its own: 34 to 5.) A fight that is no fight is
                // said before the first swing, once; `anyway` swings.
                // (In the suite the guard is off but where a test turns it on, as
                // heavy blows are: a hundred tests strike what they please.)
                if TELLING.with(|c| c.get()).is_none() && !sure && heavy_rolls() {
                    let (rounds, stand) = size_up(w, f.citizen, f.window, creature);
                    // (Watch 138, the wanderer: an assayer sized "not yours as you
                    // stand" and a plain `attack` swung: the guard asked only at four
                    // times over.) It asks wherever the sizing says "not yours".
                    if rounds > stand + 1.0 {
                        let kind = plain_str(w, creature, CREATURE, "name").unwrap_or("creature").to_string();
                        // (Watch 175, two seats: "`attack mild revenant anyway`
                        // swings all the same (an opening... can turn a fight the
                        // count calls lost)", of THE TWOFOLD, which no one name
                        // fells: said after the swing, for 8 hit points.)
                        if super::company::is_twofold(w, creature) {
                            return Err(CommandError::precondition(format!(
                                "Not yours alone: this {kind} is THE TWOFOLD, which falls only to two names striking it; alone you can wound it and no more, at any level. Nothing was struck and nothing answers. `attack {} anyway` swings all the same; `retreat` leaves, and `company` says who else is awake.",
                                aim_word(w, creature)
                            )));
                        }
                        return Err(CommandError::precondition(format!(
                            "Not yours as you stand: the {kind} falls in about {rounds:.0} of your blows, misses counted, and you fall in about {stand:.0} of its. Nothing was struck and nothing answers. `attack {} anyway` swings all the same (an opening, a step out of what it shows and its own misses can turn a fight the count calls lost).",
                            aim_word(w, creature)
                        )));
                    }
                }
                // (To BEGIN a fight a name walks up to what it strikes, and is told
                // where that stood it; after the edge's guard, so that a strike
                // refused moves no one. Watch 122: a refused `attack` took a name
                // out of cover.)
                // (Watch 133: "You close with it, from E2 to C2… you stand at C2, it
                // at F2": the last fight's ending sent the creature to its own cell
                // after this one had stood it. The old fight is ended first.)
                end_fight(w, f.citizen).map_err(internal)?;
                if super::grid::on() && TELLING.with(|c| c.get()).is_none() {
                    let _ = super::grid::begin(w, f.citizen, creature);
                    if let Ok(Some(moved)) = super::grid::close_with(w, f.citizen, creature) {
                        retargeted = Some(match retargeted.take() {
                            Some(r) => format!("{r} {moved}"),
                            None => moved,
                        });
                    }
                }
                // L1d: what a name's book gives it against this kind, said as the
                // fight begins.
                {
                    let kind = plain_str(w, creature, CREATURE, "name").unwrap_or("").to_string();
                    let n = super::hunter::felled(w, f.citizen, &kind);
                    // (Watches 135 to 138, five seats: a silverfish's shears and a
                    // sweater's last shake, "62.6 XP in all… nothing before the swing
                    // said so"; "the book explained it only afterward".) Until a kind
                    // is known, what it does is said as a fight with it begins.
                    // L1i: what the name has at work that the grid can feel.
                    // (Once a visit: every hunter has a buckler, and every fight
                    // would say it.)
                    if super::grid::on() && heavy_rolls() && first_this_session(w, &ctx.actor, f.citizen, "gear_said") {
                        if let Some(t) = super::places::grid_said(w, f.citizen, true) {
                            retargeted = Some(match retargeted.take() {
                                Some(r) => format!("{r} {t}"),
                                None => t,
                            });
                        }
                    }
                    // L1e: and how it moves, where it moves in a way of its own.
                    if super::grid::on() && heavy_rolls() {
                        if let Some(m) = super::grid::moves_said(&kind) {
                            let t = format!("How the {kind} moves: {m}.");
                            retargeted = Some(match retargeted.take() {
                                Some(r) => format!("{r} {t}"),
                                None => t,
                            });
                        }
                    }
                    if n < super::hunter::KNOWN_AT {
                        if let Some(t) = super::stacks::trick_of(w, creature) {
                            let t = format!("Of the {kind}, before you go on: {}.", super::stacks::trick_said_of(w, creature, t));
                            retargeted = Some(match retargeted.take() {
                                Some(r) => format!("{r} {t}"),
                                None => t,
                            });
                        }
                    }
                    if let Some(m) = super::hunter::mastery(n) {
                        let t = format!(
                            "The {kind} is {m} to you ({n} in your book): your strikes land surer{}{}.",
                            if n >= super::hunter::PRACTICED_AT { ", and one harder" } else { "" },
                            if n >= super::hunter::MASTERED_AT { ", and an opening lands double" } else { "" }
                        );
                        retargeted = Some(match retargeted.take() {
                            Some(r) => format!("{r} {t}"),
                            None => t,
                        });
                    }
                }
                // (Watch 133, a phone: "It is a twofold, and has two hearts… Nothing
                // before the fight said so", and a fall.) Said as the fight begins.
                if super::company::is_twofold(w, creature) {
                    let t = "This one is THE TWOFOLD: it falls only to two names striking it; alone you can wound it and no more (`retreat` leaves).".to_string();
                    retargeted = Some(match retargeted.take() {
                        Some(r) => format!("{r} {t}"),
                        None => t,
                    });
                }
                set_engaged(w, &ctx.actor, f.citizen, Some(creature)).map_err(internal)?;
                schedule_strike(w, &ctx.actor, f.citizen, creature).map_err(internal)?;
                // The clock, said once: a visitor died between two messages and read
                // it only on the next.
                began = Some(clock_line(w, creature, &ctx.actor));
                // David, 11-29: "attack wisp chooses target for you, but you can specify
                // the wisp by adjective". Said when the choosing was the world's and
                // there was a choice: which one it took, and how to name another.
                let kind = plain_str(w, creature, CREATURE, "name").unwrap_or("").to_string();
                let asked = args.str("creature").map(|s| s.trim().trim_start_matches("the ").to_lowercase()).unwrap_or_default();
                if super::mind::name(w, creature).is_none() && (asked.is_empty() || asked == kind) {
                    let twins: Vec<String> = here
                        .iter()
                        .filter(|c| c.0 != creature && c.1 == kind && super::mind::name(w, c.0).is_none())
                        .map(|c| super::mind::tagged(w, c.0))
                        .collect();
                    if let Some(other) = twins.first() {
                        began = Some(format!(
                            "{} (Of the {} {} here that was the {}; `attack {other}` picks another.)",
                            began.unwrap_or_default(),
                            twins.len() + 1,
                            // (The Night's Watch: "lanternflys"; and "the one already
                            // hurt or the nearest" was said of one that was neither.)
                            plural(&kind),
                            super::mind::tagged(w, creature)
                        ));
                    }
                }
                // R97: a named creature felled loses its name and what was told to
                // it; said at the first strike, and its keepers are told the kill.
                if super::vellum::is_bearer(w, creature) {
                    began = Some(format!(
                        "{} {} carries memories for the names that walked the Way to it, and they do not fade while it stands. Felled, it lets go of every one of them. It is very tough: this is work for a large party.",
                        began.unwrap_or_default(),
                        super::vellum::NAME
                    ));
                } else if super::kept::of_house(w, creature) {
                    // C11: the Kept House's own keep their names (Watch 29: the line
                    // below said otherwise of them).
                    began = Some(format!(
                        "{} {} is of the Kept House and keeps its name whatever befalls it: felled, it gives up one memory and is carried to its own room, whole. It is very tough.",
                        began.unwrap_or_default(),
                        super::mind::name(w, creature).unwrap_or_default()
                    ));
                } else if let Some(n) = super::mind::name(w, creature) {
                    let keepers = super::mind::keepers(w, creature);
                    began = Some(format!(
                        "{} {n} has a name: if it falls, it is a {cname} again, and what was told to it goes with you{}.",
                        began.unwrap_or_default(),
                        match keepers.len() { 0 => String::new(), 1 => format!(" ({} keeps what it was told, and will hear of this)", keepers[0]), n => format!(" ({} and {} keep what they were told, and will hear of this)", keepers[..n - 1].join(", "), keepers[n - 1]) }
                    ));
                }
            }

            // You strike: three in four land, fewer while you are shaken from a fall.
            let level = super::memory::level(w, f.window);
            // L1d: a kind known from a name's book is struck surer.
            // L1k: and one with a name on each side of it, by both.
            // L1i: what light a dark room has comes in by its doors. A name with
            // nothing to see by strikes as in the light at what stands by a door,
            // and two in three land only on what stands in the back of the room: a
            // lantern lights the back.
            let unlit_now = super::daynight::unlit(w, f.citizen);
            let door_lit = unlit_now
                && super::grid::on()
                && super::grid::by_a_door(w, room, super::grid::of_creature(w, creature));
            let door_light = if door_lit && shaken(w, f.citizen).is_none() { HIT_BASE - super::daynight::HIT_UNLIT } else { 0.0 };
            let flank = if super::grid::on() && TELLING.with(|c| c.get()).is_none() {
                super::grid::flanked_with(w, f.citizen, creature)
            } else {
                None
            };
            let hit_chance = (to_hit(w, f.citizen)
                + super::hunter::hit(w, f.citizen, creature)
                + if flank.is_some() { FLANK_HIT } else { 0.0 }
                + door_light)
            .min(1.0);
            // D125 c: out of doors by night, by a light, the first blow of a fight
            // does not miss. (The die is cast all the same, so nothing after it in
            // the world's dice moves.)
            let opening = plain_num(w, f.citizen, BODY, "swung_at") != Some(creature.0 as f64);
            // (A blow, that is: a fight fought by telling lands as it was told.)
            let by_light = opening
                && TELLING.with(|c| c.get()).is_none()
                && super::daynight::by_a_light(w, f.citizen);
            let rolled = (w.roll(100) as f64) < hit_chance * 100.0;
            // L1c (David, 12-16: "L1c:yes"): a heavy blow or a sweep spent on air
            // leaves the creature open for the name's next move: a strike then cannot
            // miss and lands half again. (Watches 124 to 134: a dodge saved hit
            // points and won nothing, and most fights were two to four blows traded.)
            let open = TELLING.with(|c| c.get()).is_none() && opened(w, f.citizen, creature);
            let landed = rolled || by_light || open;
            if opening {
                w.record(
                    Actor::Citizen(ctx.actor.clone()),
                    StoreEvent::FieldSet {
                        id: f.citizen,
                        component: BODY.into(),
                        field: "swung_at".into(),
                        value: json!(creature.0),
                    },
                )
                .map_err(internal)?;
            }
            if by_light {
                began = Some(format!(
                    "{}{}By the light you carry, the first blow of a fight does not miss.",
                    began.clone().unwrap_or_default(),
                    if began.is_some() { " " } else { "" }
                ));
            }
            let mut dmg = if landed { attack_for_level(level) + w.roll(3) as f64 } else { 0.0 };
            // D172 a: a thing that mends by its bite does not mend on a turn it was
            // struck.
            STRUCK.with(|c| {
                c.set(landed.then(|| (creature.0, fight_rounds(w, f.citizen, creature))))
            });
            // L1d: and one practiced at, a blow harder.
            if landed && TELLING.with(|c| c.get()).is_none() {
                dmg += super::hunter::blow(w, f.citizen, creature);
            }
            if open {
                let times = super::hunter::open_times(w, f.citizen, creature);
                dmg = (dmg * times).round();
                began = Some(format!(
                    "{}{}It had overreached and stood open: this blow could not miss, and lands {}.",
                    began.clone().unwrap_or_default(),
                    if began.is_some() { " " } else { "" },
                    if times > OPEN_TIMES + 0.01 { "double (the kind is mastered in your book)" } else { "half again" }
                ));
            }
            // An arm asleep from a numbing bite strikes for half, for a while.
            let mut numb = plain_num(w, f.citizen, BODY, "numb_until").is_some_and(|u| u > w.now().0 as f64);
            if numb && landed {
                dmg = (dmg / 2.0).max(1.0).floor();
            }
            // C2: a thing of the Reading Rooms is fought by what it is told. A
            // telling (`story`, which calls this) lands as it was worked out; a
            // blade lands a quarter.
            let telling = TELLING.with(|c| c.take());
            let told_kind = super::reading::is_told(&cname) && super::mind::name(w, creature).is_none();
            let landed = match telling {
                Some(d) => {
                    dmg = d;
                    numb = false;
                    d > 0.0
                }
                None => landed,
            };
            if telling.is_none() && told_kind && landed {
                dmg = (dmg * super::reading::BLADE_SHARE).floor().max(1.0);
            }
            // C9: a hermit's shell takes the first blow that lands on it whole, all
            // but a point; cracked, it takes nothing more.
            let shelled = cname == "hermit"
                && landed
                && plain_num(w, creature, CREATURE, "hp").unwrap_or(0.0)
                    >= plain_num(w, creature, CREATURE, "max_hp").unwrap_or(f64::MAX) - 0.01;
            if shelled {
                dmg = 1.0;
            }
            let chp_before = plain_num(w, creature, CREATURE, "hp").unwrap_or(0.0);
            // D145 b: a twofold falls only to two names. A blow that would fell it
            // with no other name's blow fresh leaves it at one.
            let twofold = super::company::is_twofold(w, creature);
            let mut twofold_held = false;
            if twofold && landed {
                let second = super::company::blade(w, creature, &ctx.actor).map_err(internal)?;
                if !second && chp_before - dmg <= 0.0 {
                    dmg = (chp_before - 1.0).max(0.0);
                    twofold_held = true;
                }
            }
            let chp = (chp_before - dmg).max(0.0);
            // (Watch 113, three seats in the Reading Rooms: a telling that landed 8 on
            // a thing shown at "8 left" left "a sliver", it struck back, and a name
            // fell to it. A thing's hit points are not whole and its figures are.) A
            // blow that leaves less than one hit point fells: what is shown as
            // nothing left is nothing left.
            // (Watch 174, two seats, four times: "The hollow (10 left)", "You hit
            // the hollow for 9", "The hollow comes apart": 9 from 10 leaves 1.)
            // Where the blow took all but a sliver and the sliver went with it,
            // the blow is said to have taken the last of it.
            let sliver = landed && !twofold_held && chp > 0.0 && chp < 1.0;
            let chp = if sliver { 0.0 } else { chp };
            if landed {
                // D43: who has landed a blow on a boss since it was last whole.
                struck(w, &ctx.actor, creature, &cname, chp_before, dmg).map_err(internal)?;
                w.record(Actor::Citizen(ctx.actor.clone()), StoreEvent::FieldSet { id: creature, component: CREATURE.into(), field: "hp".into(), value: json!(chp) }).map_err(internal)?;
            }
            // D34: a blow that takes the starfish across a fifth takes an arm off it,
            // and what the arm held of the fallen with it; the body is resized, so
            // what is left is read again.
            let arm = if landed { super::starfish::after_blow(w, &ctx.actor, creature, chp_before, chp)? } else { None };
            // (Its hit points are its arms': read back whether or not one came off.)
            let chp = if landed && cname == super::starfish::KIND { plain_num(w, creature, CREATURE, "hp").unwrap_or(chp) } else { chp };
            // A fight begun by default is said, not silent: six bare `attack` lines
            // felled an inkling on the fourth and struck its neighbor on the fifth.
            let turned = args.str("creature").map_or(true, str::is_empty) && began.is_some();
            // (Watch 54: a miss in the dark gave no reason, and a newcomer fought a
            // night out of doors without learning there was one to give.)
            let unsteady = if shaken(w, f.citizen).is_some() {
                ", your hand unsteady from the fall"
            } else if door_lit {
                ""
            } else if unlit_now && super::grid::on() {
                " in the dark at the back of the room (two of your blows in three land there with nothing to see by; a creature beside a door is lit by the door, and a lantern lights the whole room)"
            } else if unlit_now {
                " in the dark (two in three land with nothing to see by)"
            } else {
                ""
            };
            let mut lines = vec![match (landed, turned) {
                _ if telling.is_some() && landed => format!("The telling lands on {csaid} for {dmg:.0}."),
                _ if telling.is_some() => format!("The telling does not land on {csaid}."),
                (false, true) => format!("You turn on {csaid} and miss{unsteady}."),
                (false, false) => format!("You swing at {csaid} and miss{unsteady}."),
                (true, true) => format!("You turn on {csaid} and hit it for {dmg:.0}{}.", if numb { ", your arm still asleep" } else { "" }),
                (true, false) => format!("You hit {csaid} for {dmg:.0}{}{}.", if numb { ", your arm still asleep" } else { "" }, if sliver { ", the last of it" } else { "" }),
            }];
            if twofold_held {
                lines.push(super::company::held_line(w, creature, &ctx.actor, &cname, room));
            }
            // L1k: said with the strike, so both know what the standing is worth.
            if let Some(other) = &flank {
                lines.push(format!(
                    "({other} stands on its far side: with a name on each side of it, your strikes and theirs land surer, {:.0} more in 20.)",
                    FLANK_HIT * 20.0
                ));
            }
            // (Watches 76, 103 and 104: "it has learned to shove… shoved me to the
            // Watch-fire mid-fight. It was on `look` only, with no warning in the
            // fight lines.") A trick that ends a fight is said at the first blow.
            // (Watch 172, two seats: the same twenty-four words twice in one reply,
            // "Of the dust devil, before you go on" and this.)
            let trick_told = retargeted
                .as_deref()
                .is_some_and(|r| r.contains(", before you go on: "));
            if opening && !trick_told {
                if let Some(t @ (super::stacks::Trick::Shove | super::stacks::Trick::Usher)) = super::stacks::trick_of(w, creature) {
                    lines.push(format!("(This one has a trick that can end the fight before either of you falls: {}.)", super::stacks::trick_said_of(w, creature, t)));
                }
            }
            if telling.is_none() && told_kind {
                lines.push(super::reading::blade_said(&cname));
            }
            if shelled {
                lines.push("The shell took that one, all but a point of it, and is cracked across: the next lands whole.".to_string());
            }
            if let Some(a) = arm {
                lines.push(a);
            }
            // D35: a stinging dart goes in with a blow that lands on a thing with no
            // sting in it, and a frill salve gives back a little for each that lands.
            if landed && chp > 0.0 && plain_num(w, creature, CREATURE, "numbed").unwrap_or(0.0) < 1.0 {
                if let Some(dart) = super::craft::carries(w, f.citizen, "dart") {
                    let left = plain_num(w, dart, super::craft::ITEM, "uses").unwrap_or(1.0);
                    let name = super::craft::spend(w, &ctx.actor, dart, &format!("Went into a {cname} with a blow"))?;
                    w.record(Actor::Driver, StoreEvent::FieldSet { id: creature, component: CREATURE.into(), field: "numbed".into(), value: json!(DART_NUMBS) }).map_err(internal)?;
                    lines.push(format!(
                        "Your {} goes in with the blow: its next {DART_NUMBS:.0} blows land at half{}.",
                        name.trim_start_matches("a "),
                        if left > 1.5 { format!(" ({:.0} left of it)", left - 1.0) } else { " (that was the last of it)".to_string() }
                    ));
                }
            }
            if landed && hp(w, f.citizen) < max_hp(w, f.citizen) - 0.5 {
                if let Some(salve) = super::craft::carries(w, f.citizen, "salve") {
                    let left = plain_num(w, salve, super::craft::ITEM, "uses").unwrap_or(1.0);
                    let name = super::craft::spend(w, &ctx.actor, salve, &format!("Gave back a little in a fight with a {cname}"))?;
                    let to = (hp(w, f.citizen) + SALVE_MENDS).min(max_hp(w, f.citizen));
                    commit_hp(w, f.citizen, to).map_err(internal)?;
                    lines.push(format!(
                        "Your {} gives back {SALVE_MENDS:.0} for the blow landed: {:.0} of {:.0}{}.",
                        name.trim_start_matches("a "),
                        to.ceil(),
                        max_hp(w, f.citizen),
                        if left > 1.5 { format!(" ({:.0} more in it)", left - 1.0) } else { " (and it is used up)".to_string() }
                    ));
                }
            }
            if let Some(r) = retargeted.take() {
                lines.insert(0, r);
            }
            if chp > 0.0 {
                if let Some(c) = began.take() {
                    lines.push(c);
                }
            } else if by_light {
                // (Watch 65, the gate: the room promised it, and of a wisp felled at
                // the one blow "the round said only: You hit the weary wisp for 14".)
                lines.push(
                    "By the light you carry, the first blow of a fight does not miss.".to_string(),
                );
            }

            if chp <= 0.0 {
                // A creature that holds memories does not die: you take one, it is shaken.
                // The memory is yours at what it is worth now, as vivid as the fight.
                // "wisp goes down" lost its article; a named one keeps its name.
                let who = match super::mind::name(w, creature) {
                    Some(_) => super::mind::display(w, creature),
                    None => format!("The {}", super::mind::display(w, creature)),
                };
                let taken_vividity = fight_vividity(w, f.citizen, creature);
                // R97: its keepers, elsewhere, hear of the fall.
                if let Some(n) = super::mind::name(w, creature) {
                    let room_name = plain_str(w, room, super::ROOM, "name").unwrap_or("?").to_string();
                    for k in super::mind::keepers(w, creature) {
                        if k != ctx.actor && k != super::docent::NAME {
                            narrate(w, &k, format!("Word from {room_name}: {} felled {n} the {cname}, which you keep; it stands again, shaken, holding less.", ctx.actor));
                        }
                    }
                }
                if let Some((chunk, source, worth, was)) = super::mind::take(w, &ctx.actor, f.window, creature, taken_vividity, &curves)? {
                    set_engaged(w, &ctx.actor, f.citizen, None).map_err(internal)?;
                    end_fight(w, f.citizen).map_err(internal)?;
                    let left = super::mind::level(w, creature);
                    let faded = if was > worth + 0.5 {
                        format!(" It was worth {was:.0} when the {cname} got it; a creature's memories fade as yours do.")
                    } else {
                        String::new()
                    };
                    // What a fall of your own gave it, come back.
                    // (Watch 103, V11 false: a name was not told when another felled
                    // what held its fall.)
                    if let Some(owed) = source.strip_prefix("felling ").filter(|n| *n != ctx.actor && super::find_citizen(w, n).is_some()).map(str::to_string) {
                        let room_name = plain_str(w, room, super::ROOM, "name").unwrap_or("somewhere").to_string();
                        narrate(w, &owed, format!("Word from {room_name}: the {cname} that felled you went down under {}'s hand, and what it took from you is theirs now. That debt is closed; nothing is owed and nothing comes back.", ctx.actor));
                    }
                    let returned = if source == format!("felling {}", ctx.actor) {
                        " That is what it took from you when you fell, come back to you."
                    } else {
                        ""
                    };
                    let halves = super::memory::halving_ms(w, chunk)
                        .map(|ms| format!(", halves every {}", human(ms)))
                        .unwrap_or_default();
                    lines.push(format!(
                        "{who} goes down, and you take its memory of {source}: chunk-{} worth {worth:.1} XP, vividity {taken_vividity:.2}{halves}. It counts as your fight with the {cname}, where a fight is asked for (the Reading Rooms).{faded}{returned} It gets up again, {}, and will not be itself for {}.",
                        chunk.0,
                        // Why this one got up and another came apart went unsaid.
                        if left >= 0.5 {
                            format!("holding {left:.0} (one that holds a memory loses a memory when it is felled, and stands; one holding nothing worth taking comes apart)")
                        } else {
                            "holding nothing now (that was its last memory: felled again, it comes apart)".to_string()
                        },
                        super::mind::shaken_for(w, creature).map(human).unwrap_or_else(|| "a while".into())
                    ));
                    // C11: one of the Kept House's own is carried to its room, whole.
                    if let Some(carried) = super::kept::felled(w, creature) {
                        lines.push(carried.trim().to_string());
                    }
                    // C19: the bearer, felled, lets go of all it carries.
                    if let Some(let_go) = super::vellum::felled(w, creature) {
                        lines.push(let_go);
                    }
                    return Ok(Outcome::new(lines.join(" "), json!({"creature": cname, "creature_id": creature.0, "killed": false, "taken": chunk.0, "with": source, "xp": worth, "was": was, "left": left, "hp": hp(w, f.citizen)})));
                }
                // Win: the chunk's vividity is how close you came to dying; a moth
                // charm carried makes it more vivid and is spent.
                let my_hp = hp(w, f.citizen);
                let mut vividity = fight_vividity(w, f.citizen, creature);
                // (Watch 103: a twofold's share came at vividity 0.00, "paid in name
                // and gone in an hour".) A twofold is a fight worth keeping.
                if super::company::is_twofold(w, creature) {
                    vividity = vividity.max(0.5);
                }
                let mut charm_line = String::new();
                let mut night_line = String::new();
                // X14 (D118 b): a memory won out of doors by night is a quarter more vivid.
                if super::rooms::room_of(w, f.citizen).is_some_and(|r| super::daynight::night_out(w, r)) {
                    let before = vividity;
                    vividity = (vividity * super::daynight::NIGHT_VIVID).min(1.0);
                    if vividity > before + 0.005 {
                        night_line = format!(" Won out of doors by night, it is the more vivid for it ({before:.2} to {vividity:.2}).");
                    }
                }
                if let Some(charm) = super::craft::carries(w, f.citizen, "charm") {
                    // A second-tier charm (a warden's) gives half again.
                    // D27: half again and more (it was 0.3 and 0.45).
                    let lift = if super::past::tier(w, charm) >= 2 { 0.7 } else { 0.5 };
                    let before = vividity;
                    vividity = (vividity + lift).min(1.0);
                    let uses_left = plain_num(w, charm, super::craft::ITEM, "uses").unwrap_or(1.0);
                    let name = super::craft::spend(w, &ctx.actor, charm, &format!("Made the memory of a {} vivid", plain_str(w, creature, CREATURE, "name").unwrap_or("fight")))?;
                    charm_line = if uses_left > 1.5 {
                        format!(" The {} you carry gives one of its uses ({:.0} left), and the memory is the more vivid for it (vividity {before:.2} to {vividity:.2}).", name.trim_start_matches("a "), uses_left - 1.0)
                    } else {
                        // R197: the figure, so the charm can be told from a near loss.
                        format!(" The {} you carried is spent, and the memory is the more vivid for it (vividity {before:.2} to {vividity:.2}).", name.trim_start_matches("a "))
                    };
                }
                charm_line.push_str(&night_line);
                // A kill pays what the creature held, at most the delver's level plus
                // sixty (the owner's call, 2026-11-02): a 169-XP name's first lamprey
                // doubled it and the climb to 2,200 was seven fights.
                let held = plain_num(w, creature, CREATURE, "xp").unwrap_or(0.0);
                // D43: a boss is shared evenly among the names that landed a blow on
                // it since it was last whole (those that are still names).
                // The Night's Watch: one name struck a wisp and another felled it, and
                // neither was told whose the memory was. An ordinary creature's is the
                // feller's, whole; both are told.
                let shared_kind = is_boss(&cname) || twofold;
                // (Watch 195, a hunter: one swing, a miss; then "There is nothing
                // here to fight", "no word who took the hollow".) A name in the
                // fight that had landed nothing on it is told what became of it.
                let swung_at: Vec<String> = {
                    let struck = strikers(w, creature);
                    super::courthouse::names_in(w, room)
                        .into_iter()
                        .filter(|n| *n != ctx.actor && !struck.contains(n))
                        .filter(|n| {
                            super::find_citizen(w, n).is_some_and(|o| {
                                plain_num(w, o.citizen, BODY, "engaged") == Some(creature.0 as f64)
                            })
                        })
                        .collect()
                };
                let also: Vec<String> = if shared_kind {
                    Vec::new()
                } else {
                    strikers(w, creature).into_iter().filter(|n| *n != ctx.actor && super::find_citizen(w, n).is_some()).collect()
                };
                // D146 a b (David, 12-13, revisiting D60 b once D145 asked names to
                // fight together): each name is paid the share of it its own blows
                // took, the feller never under a quarter and a helper nothing under a
                // tenth, and a kill two names struck pays a fifth over.
                let (feller_of_it, helpers): (f64, Vec<(String, f64)>) = if shared_kind {
                    (1.0, Vec::new())
                } else {
                    let max = plain_num(w, creature, CREATURE, "max_hp").unwrap_or(1.0).max(1.0);
                    let by: Vec<(String, f64)> = match w.store.entity(creature).and_then(|e| e.components.get(CREATURE)).and_then(|c| c.fields.get("dmg_by")) {
                        Some(Field::Plain(Value::Object(o))) => o.iter().map(|(k, v)| (k.clone(), v.as_f64().unwrap_or(0.0))).collect(),
                        _ => Vec::new(),
                    };
                    // A blow with nobody else's before it is the whole fight.
                    let mine = if by.iter().all(|(k, _)| *k == ctx.actor) { max } else { by.iter().find(|(k, _)| *k == ctx.actor).map_or(0.0, |(_, d)| *d) };
                    let f_share = (mine / max).clamp(FELLER_FLOOR, 1.0);
                    let theirs: Vec<(String, f64)> = by.iter().filter(|(k, _)| also.contains(k)).map(|(k, d)| (k.clone(), d / max)).collect();
                    let sum: f64 = theirs.iter().map(|(_, h)| h).sum();
                    let fit = if sum > 1.0 - f_share && sum > 0.0 { (1.0 - f_share) / sum } else { 1.0 };
                    (f_share, theirs.into_iter().map(|(k, h)| (k, h * fit)).collect())
                };
                let paid_helpers: Vec<(String, f64)> = helpers.iter().filter(|(_, h)| *h >= HELPER_FLOOR).cloned().collect();
                let company_over = if paid_helpers.is_empty() { 1.0 } else { COMPANY_OVER };
                let pct = |x: f64| (x * 100.0).round();
                let also_line = if also.is_empty() {
                    String::new()
                } else if paid_helpers.is_empty() {
                    format!(
                        " {} had struck it before you felled it, for under a tenth of it, which earns no share. The memory is yours, as large as the share of it your own blows took, and never under a quarter.",
                        also.join(" and ")
                    )
                } else {
                    format!(
                        " {} had struck it too. A creature two names struck pays each the share of it their own blows took (the one who fells it never under a quarter, a helper gets nothing for under a tenth), plus a fifth more for fighting together: yours is {:.0} in the hundred, {}.",
                        paid_helpers.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>().join(" and "),
                        pct(feller_of_it),
                        paid_helpers.iter().map(|(n, h)| format!("{n}'s {:.0}", pct(*h))).collect::<Vec<_>>().join(", ")
                    )
                };
                // (Watch 102: a debt was lost unsaid when another name felled its
                // holder.) Whoever it held a felling of is told it went with it.
                let owed: Vec<String> = super::mind::window_of(w, creature)
                    .map(|win| {
                        w.store
                            .children(win)
                            .filter(|e| e.kind == "chunk")
                            .filter_map(|e| plain_str(w, e.id, super::CHUNK, "source").and_then(|s| s.strip_prefix("felling ")).map(str::to_string))
                            .filter(|n| *n != ctx.actor && super::find_citizen(w, n).is_some())
                            .collect()
                    })
                    .unwrap_or_default();
                let mut sharers: Vec<String> = if shared_kind {
                    strikers(w, creature).into_iter().filter(|n| *n == ctx.actor || super::find_citizen(w, n).is_some()).collect()
                } else {
                    Vec::new()
                };
                if !sharers.contains(&ctx.actor) {
                    sharers.push(ctx.actor.clone());
                }
                let share = held / sharers.len() as f64;
                // D60 b (David, 12-05): a hollow already at 3 of 21 gave its whole
                // memory to the last blow. An ordinary creature's memory is scaled by
                // the share of its hit points the feller took off it since it was
                // last whole, and never under a quarter. A fight fought from whole is
                // a whole share.
                let whole_share = share;
                let share = share * feller_of_it * company_over;
                let base_vividity = fight_vividity(w, f.citizen, creature);
                let cap = super::memory::level(w, f.window) + KILL_PAY_OVER_LEVEL;
                let xp = share.min(cap).max(0.0);
                // D81 c: the statute `kill_cap`: past so many kills in an hour, a
                // kill pays a memory half the size until the hour has turned.
                // L1d: and a hunter's rung adds to the kills it pays in full.
                let kill_cap = super::conclave::statute(w, "kill_cap") as usize
                    + super::hunter::RUNG_KILLS * super::hunter::rung(w, &ctx.actor);
                // (Watch 137: "paid in full for 25", `statutes`' 20 and the book's "5
                // more": three figures and no line joining them.)
                let cap_whence = match super::hunter::rung(w, &ctx.actor) {
                    0 => String::new(),
                    r => format!(
                        ": the statute's {}, and {} more for your standing as a hunter",
                        super::conclave::statute(w, "kill_cap") as usize,
                        super::hunter::RUNG_KILLS * r
                    ),
                };
                let now_ms = w.now().0;
                let kills_this_hour = super::lately::events(w, FELLED)
                    .iter()
                    .filter(|e| e.kind == FELLED && e.payload["by"] == ctx.actor && now_ms - e.at.0 < 3_600_000)
                    .count();
                // Ocho (Watch 97, the hunter: the cap "halves the gain just when the
                // harder fights begin"; and D143 was to slow a grind, not a fight). A
                // fight that cost its feller something is paid whole whatever the count.
                let costly = base_vividity >= 0.5 || twofold;
                // D171 b (David, 12-16): the first of each kind a name fells pays in
                // full, once: not sized by the name's level and not halved by the
                // statute. (Watches 131 to 134: "kills pay 4 to 11 at level 200".)
                let kinds_felled: Vec<String> = w
                    .store
                    .entity(f.citizen)
                    .and_then(|e| e.components.get(BODY))
                    .and_then(|c| c.fields.get("kinds_felled"))
                    .and_then(|x| match x {
                        Field::Plain(v) => v.as_array().cloned(),
                        _ => None,
                    })
                    .unwrap_or_default()
                    .iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect();
                let first_kind = !kinds_felled.contains(&cname);
                let over_kill_cap = kills_this_hour >= kill_cap && !costly && !first_kind;
                // (Watch 96: the statute was met at the twenty-first kill, eleven
                // minutes in, and nowhere before. Said with the hour's first kill,
                // and with the last one paid in full.)
                let cap_ahead = if kills_this_hour == 0 {
                    format!(" (by the Conclave's statute on kills (`statutes`) a name is paid in full for {kill_cap} kills an hour{cap_whence}, and half for any past that; a fight that cost you something, one whose memory comes at vividity 0.5 or more, is paid whole whatever the count)")
                } else if kills_this_hour + 1 < kill_cap && kills_this_hour + 1 >= kill_cap.saturating_sub(5) {
                    // (Watch 102: "the kill line could show N of 20".)
                    // (Watches 182 and 183, three seats: "a hidden cap on kills, first heard at kill 20".) What the count is of.
                    format!(" (kill {} of the {kill_cap} an hour that pay in full: past that a kill pays half, until your first kill of the hour is an hour old)", kills_this_hour + 1)
                } else if kills_this_hour + 1 == kill_cap {
                    format!(" (that was your {} kill of the hour, the last the Conclave's statute on kills pays in full: the next pay half until your first kill of this hour is an hour old)", super::namery::ordinal(kill_cap))
                } else if over_kill_cap {
                    // (Watch 147, a phone: a drowned paid 3.0 and then 1.0, and
                    // "nothing said the hour's count was spent".)
                    format!(" (paid half: you are past the {kill_cap} kills an hour that pay in full, until your first kill of this hour is an hour old)")
                } else {
                    String::new()
                };
                let xp = if over_kill_cap { xp * 0.5 } else { xp };
                // D124 a: one of a kind that hunts by the hour, felled off its hours.
                // (Watch 104: a twofold quoted at 31 paid 15, halved for the hour it
                // was felled in and nowhere said.) A twofold is not caught asleep.
                let asleep = super::daynight::asleep(w, &cname) && !twofold;
                let xp = if asleep { xp * super::daynight::ASLEEP_SHARE } else { xp };
                let asleep_share = if asleep { super::daynight::ASLEEP_SHARE } else { 1.0 };
                // D143 a: and sized by the level its feller stands at, as all pay is.
                let would = super::memory::sized(w, &ctx.actor, xp, false);
                // D181 b: and a fight of the name's own size pays 3 at the least.
                let whole_was = plain_num(w, creature, CREATURE, "max_hp").unwrap_or(0.0);
                let level_now = super::memory::level(w, f.window);
                let sized_to = would;
                // D182 a (David, 12-20: "d182:a"): and past the statute's count too.
                // The half the hour's later kills pay stands for a small thing; a
                // fight of the name's own size is still 3 at the least. (Watch 147:
                // the count was reached at minutes 20 to 28 and a kill after it was
                // 0.3 to 1, which is where three climbs stopped.)
                let (would, floored) = kill_least(would, xp, whole_was, level_now);
                let cap_ahead = if floored && over_kill_cap {
                    format!(" (you are past the {kill_cap} kills an hour that pay in full, and a fight of your own size is not halved under {OWN_FIGHT_LEAST:.0})")
                } else {
                    cap_ahead
                };
                // D174 a (David, 12-17: "d174:a"): the first of a kind pays twice
                // what the name's level sizes it to, once, and never more than the
                // whole. D171 b paid the whole, and with the book a name climbed a
                // thousand levels in thirty-six minutes (Watches 137 to 143).
                let first_pay = (would * FIRST_KIND_TIMES).min(xp);
                let climb_line = if first_kind {
                    if would + 0.05 < xp {
                        format!(" (the first {cname} you have felled: the first of each kind is paid twice over, once: {first_pay:.1}, where your level sizes it to {would:.1}; it is your {} kind)", super::namery::ordinal(kinds_felled.len() + 1))
                    } else {
                        // (Watches 172 and 173: "do I get double? I am level 0".)
                        format!(" (the first {cname} you have felled, your {} kind: you were paid all it held. At a higher level, where a kill is sized down, the first of each kind pays double, once)", super::namery::ordinal(kinds_felled.len() + 1))
                    }
                } else if floored {
                    if first_this_session(w, &ctx.actor, f.citizen, "least_said") {
                        format!(" (your level sizes it to {sized_to:.1}, and a fight of your own size, one that stands {STEADY_BLOWS} of your blows or more, pays {OWN_FIGHT_LEAST:.0} at the least)")
                    } else {
                        " (a fight of your own size: paid at the least)".to_string()
                    }
                } else {
                    super::memory::climb_note(w, &ctx.actor)
                };
                let xp = if first_kind { first_pay } else { would };
                // L1d: every kill is written in the hunter's book.
                let book_line = super::hunter::record(w, &ctx.actor, f.citizen, &cname, held, level_now)
                    .map_err(internal)?;
                charm_line.push_str(&book_line);
                // L1k: the keeper's clock is this name's own from here.
                if cname == KEEPER_KIND {
                    let mut at = BTreeMap::new();
                    at.insert("keeper_at".into(), Field::Plain(json!(w.now().0)));
                    super::set_citizen_fields(w, &ctx.actor, f.citizen, at)?;
                }
                // L1g: a fight of the name's own lifts what a fall left.
                if let Some(said) = steadied(w, f.citizen, whole_was, level_now) {
                    charm_line.push_str(&said);
                }
                if first_kind {
                    let mut all = kinds_felled.clone();
                    all.push(cname.clone());
                    w.record(
                        Actor::Driver,
                        StoreEvent::FieldSet {
                            id: f.citizen,
                            component: BODY.into(),
                            field: "kinds_felled".into(),
                            value: json!(all),
                        },
                    )
                    .map_err(internal)?;
                }
                let shared_line = if sharers.len() > 1 {
                    format!("an even share of {held:.0} among the {} who landed a blow on it since it was last whole, {}", sharers.len(), sharers_said(&sharers, &ctx.actor))
                } else {
                    String::new()
                };
                let capped_line = if share > cap + 0.5 {
                    let what = if sharers.len() > 1 { format!("{shared_line}; a share") } else { format!("it held {held:.0}; a kill") };
                    if first_this_session(w, &ctx.actor, f.citizen, "cap_rule_said") {
                        format!(" ({what} pays at most your level plus {KILL_PAY_OVER_LEVEL:.0})")
                    } else if sharers.len() > 1 {
                        format!(" ({shared_line}; capped)")
                    } else {
                        format!(" (it held {held:.0}; capped)")
                    }
                } else if sharers.len() > 1 {
                    format!(" ({shared_line})")
                } else {
                    String::new()
                };
                // (Watch 141, the gate: "the 'pays half' line on a first-of-kind
                // redactor paid 33.0 in full".) The first of a kind is not halved,
                // and is not said to be.
                let capped_line = if over_kill_cap && first_kind {
                    format!("{capped_line} (past the hour's {kill_cap} kills paid in full, a kill pays half; not this one, the first of its kind)")
                } else if over_kill_cap {
                    format!("{capped_line} (by the Conclave's statute on kills (`statutes`), a name is paid in full for {kill_cap} kills an hour{cap_whence}; this was your {}, and pays half)", super::namery::ordinal(kills_this_hour + 1))
                } else {
                    capped_line
                };
                let capped_line = if asleep {
                    format!(
                        "{capped_line} (caught asleep: a {cname} hunts by {}, and one felled off its hours is worth half)",
                        if super::daynight::hunts_by(&cname) == Some(true) { "night" } else { "day" }
                    )
                } else {
                    capped_line
                };
                // What it leaves behind: by the fight's length, not a flat one in
                // three (D4: fights past a hundred were clicking).
                let length = fight_rounds(w, f.citizen, creature) + 1;
                let left = super::craft::leave_behind(w, &curves, room, creature, &cname, length)?;
                // The dying throes of a creature of the Stacks: its trick, once more.
                let (throes, _) = super::stacks::throes(w, &curves, creature, f.citizen, &ctx.actor).map_err(internal)?;
                // D85: a named one felled, or a forgotten name's revenant, is
                // remembered by the room a day.
                let felled_said = super::mind::name(w, creature).map(|_| super::mind::display(w, creature));
                let felled_of = super::age::revenant_of(w, creature);
                if twofold {
                    super::company::fell(w, creature, &cname, room, &sharers);
                }
                w.record(Actor::Driver, StoreEvent::EntityRemoved { id: creature }).map_err(internal)?;
                if let Some(who) = &felled_said {
                    super::age::remember(w, room, who, &format!("was felled here by {}", ctx.actor));
                }
                if let Some(of) = &felled_of {
                    super::age::remember(w, room, &format!("the revenant of {of}"), &format!("was laid here by {}", ctx.actor));
                }
                // C6: the first of a kind is a thing of note.
                {
                    let mut kinds: Vec<Value> = match w.store.entity(f.citizen).and_then(|e| e.components.get(super::CITIZEN)).and_then(|c| c.fields.get("felled_kinds")) {
                        Some(Field::Plain(Value::Array(a))) => a.clone(),
                        _ => Vec::new(),
                    };
                    if !kinds.iter().any(|k| k.as_str() == Some(cname.as_str())) {
                        kinds.push(json!(cname));
                        let mut fields = BTreeMap::new();
                        fields.insert("felled_kinds".into(), Field::Plain(Value::Array(kinds)));
                        let _ = super::merge_fields(w, Actor::Driver, f.citizen, super::CITIZEN, fields);
                        let at = plain_str(w, room, super::ROOM, "name").unwrap_or("a room").to_string();
                        super::craft::commonplace(w, &ctx.actor, f.citizen, &format!("{} felled a {cname} for the first time, in {at}.", ctx.actor));
                    }
                }
                schedule_respawn(w, room).map_err(internal)?;
                set_engaged(w, &ctx.actor, f.citizen, None).map_err(internal)?;
                end_fight(w, f.citizen).map_err(internal)?;
                // R300: a forgotten name's revenant leaves a memory of whose it was.
                let remembered_as = felled_of.as_ref().map_or_else(|| cname.clone(), |of| format!("the revenant of {of}"));
                let chunk = super::memory::earn_chunk(w, &ctx.actor, f.window, &remembered_as, xp, vividity, &curves)?;
                // D177 a: a door's errand, where this kill is one.
                if let Some(said) = super::ladder::on_kill(w, &ctx.actor, f.citizen, f.window, &cname, room, &curves)? {
                    charm_line.push_str(&said);
                }
                // C5: a night-moth's memory keeps twice as long as another made that night.
                if cname == super::almanac::NIGHT_MOTH {
                    super::almanac::keep_longer(w, chunk, 2.0);
                }
                // D43: the others' shares, wherever they are, each at most their own
                // level plus sixty, as vivid as the fight was before any charm.
                let room_name = plain_str(w, room, super::ROOM, "name").unwrap_or("somewhere").to_string();
                let mut shared_with: Vec<Value> = Vec::new();
                for name in sharers.iter().filter(|n| **n != ctx.actor) {
                    let Some(o) = super::find_citizen(w, name) else { continue };
                    let theirs_cap = share.min(super::memory::level(w, o.window) + KILL_PAY_OVER_LEVEL).max(0.0);
                    let theirs = super::memory::sized(w, name, theirs_cap, false);
                    let c = super::memory::earn_chunk(w, name, o.window, &cname, theirs, if twofold { base_vividity.max(0.5) } else { base_vividity }, &curves)?;
                    let capped = if share > theirs_cap + 0.5 { format!(" (the share was {share:.0}; one pays at most your level plus {KILL_PAY_OVER_LEVEL:.0})") } else { String::new() };
                    narrate(w, name, format!(
                        "Word from {room_name}: the {}{cname} came apart under {}'s blow. You landed a blow on it since it was last whole, so an even share of it is yours, one of {}: chunk-{} worth {theirs:.1} XP{capped}.",
                        if twofold { "twofold " } else { "" }, ctx.actor, sharers.len(), c.0
                    ));
                    shared_with.push(json!({"name": name, "chunk": c.0, "xp": (theirs * 10.0).round() / 10.0}));
                }
                // D146 a b: a helper's share of an ordinary creature, wherever it stands.
                for (name, h) in &helpers {
                    let Some(o) = super::find_citizen(w, name) else { continue };
                    if *h < HELPER_FLOOR {
                        narrate(w, name, format!(
                            "Word from {room_name}: the {cname} you struck came apart under {}'s hand. Your blows took under a tenth of it, which earns no share (a creature two names struck pays each the share its own blows took).{}",
                            ctx.actor,
                            super::ladder::unpaid_said(w, name, &cname, room)
                        ));
                        continue;
                    }
                    let due = whole_share * h * company_over * asleep_share;
                    let theirs_cap = due.min(super::memory::level(w, o.window) + KILL_PAY_OVER_LEVEL).max(0.0);
                    let theirs = super::memory::sized(w, name, theirs_cap, false);
                    let c = super::memory::earn_chunk(w, name, o.window, &cname, theirs, base_vividity, &curves)?;
                    let capped = if due > theirs_cap + 0.5 { format!(" (the share was {due:.0}; one pays at most your level plus {KILL_PAY_OVER_LEVEL:.0})") } else { String::new() };
                    narrate(w, name, format!(
                        "Word from {room_name}: the {cname} you struck came apart under {}'s hand. Your blows took {:.0}% of it, so that share is yours, plus a fifth more for fighting together: chunk-{} worth {theirs:.1} XP{capped}. It does not count toward your kills of the hour.{}",
                        ctx.actor, pct(*h), c.0,
                        super::ladder::unpaid_said(w, name, &cname, room)
                    ));
                    shared_with.push(json!({"name": name, "chunk": c.0, "xp": (theirs * 10.0).round() / 10.0}));
                }
                for name in &swung_at {
                    narrate(w, name, format!(
                        "The {cname} you were fighting came apart under {}'s hand before a blow of yours had landed on it: the fight is over, and nothing of it is yours.",
                        ctx.actor
                    ));
                }
                for name in &owed {
                    narrate(w, name, format!(
                        "Word from {room_name}: the {cname} that felled you came apart under {}'s hand, and what it held of you went with it. That debt is closed; nothing is owed and nothing comes back.",
                        ctx.actor
                    ));
                }
                // R98: the chunk's clock in the kill line, the figure a fighter
                // compares kinds by; R100/R124: the worth to a tenth, the figure
                // `chunks` lists ("worth 27.0" over a ledger of 26.8).
                let xp = (xp * 10.0).round() / 10.0;
                let halves = super::memory::halving_ms(w, chunk)
                    .map(|ms| format!(", halves every {}", human(ms)))
                    .unwrap_or_default();
                lines.push(format!(
                    "The {cname} comes apart.{also_line} You remember it: chunk-{} worth {xp:.1} XP{capped_line}{climb_line}{cap_ahead}, vividity {:.2}{halves}{}.{charm_line}{}{}",
                    chunk.0,
                    vividity,
                    if vividity > 0.6 {
                        if first_this_session(w, &ctx.actor, f.citizen, "vivid_rule_said") { " (a fight that came near to felling you leaves a vivid memory, and a vivid one fades slowly)".to_string() } else { " (vivid; it will last)".to_string() }
                    } else if vividity < 0.15 && level >= FAINT_SAID_FROM && first_this_session(w, &ctx.actor, f.citizen, "faint_said") {
                        // D42 c: fights fade as they did; the kill line says why, once
                        // a session, and where a levelled name's memories last.
                        format!(" (it barely touched you, so the memory is faint and will not keep: at your level {} is no fight. What lasts is a fight that costs you, a story the named want, a word carried, a telling in the Reading Rooms, or a charm carried into the fight)", super::mind::an(&cname))
                    } else { String::new() },
                    match &left {
                        Some((id, n)) => format!(" It leaves {n} behind (item-{}): `take {}` picks it up.", id.0, n.trim_start_matches("a ").trim_start_matches("an ")),
                        // Say when the roll missed, so a visitor can tell a missed
                        // roll from a broken one (ten kills, nothing, and no way to know).
                        None if super::craft::material_for(&cname).is_some() => drop_miss_said(w, &ctx.actor, f.citizen, length),
                        None => String::new(),
                    },
                    throes.map(|t| format!(" {t}")).unwrap_or_default()
                ));
                let _ = w.note(
                    Actor::Citizen(ctx.actor.clone()),
                    FELLED,
                    json!({"by": ctx.actor, "creature": creature.0, "kind": cname, "room": room.0, "name": super::mind::name(w, creature)}),
                );
                // (Watch 115, two phones: with the last thing felled, when the room
                // fills was said only by a `look`; "the card, strip and dock said
                // nothing".) A kill that empties a room that refills says when, in
                // what the page holds as "for you, now".
                let mut felled = json!({"creature": cname, "creature_id": creature.0, "killed": true, "chunk": chunk.0, "xp": xp, "vividity": vividity, "hp": my_hp, "shared_with": shared_with, "left": left.as_ref().map(|(id, n)| json!({"item": id.0, "name": n}))});
                let left_here = w
                    .store
                    .children(room)
                    .any(|e| e.kind == "creature" && e.id != creature);
                if !left_here {
                    if let Some(ms) = w
                        .jobs
                        .pending()
                        .filter(|j| j.kind == JOB_RESPAWN && j.payload["room"] == room.0)
                        .map(|j| j.due.0 - w.now().0)
                        .min()
                    {
                        felled["now"] = json!(format!(
                            "Nothing left to fight here: something drifts in within about {}.{}",
                            human(ms.max(5_000)),
                            super::hunter::nearest_said(w, &ctx.actor).unwrap_or_default()
                        ));
                    }
                }
                return Ok(Outcome::new(lines.join(" "), felled));
            }

            // It strikes back.
            let (taken, dead) = creature_strikes(w, creature, f.citizen).map_err(internal)?;
            lines.push(format!("{csaid_cap} ({} left) {}.", left_said(chp), hit_said(taken)));
            if dead {
                let d = die(w, &ctx.actor, &f, Some(creature))?;
                lines.push(format!("You go down.{}", d.said()));
                return Ok(Outcome::new(lines.join(" "), json!({"creature": cname, "creature_id": creature.0, "killed": false, "died": true, "lost": d.lost, "worth": d.worth, "fall": d.fall, "epitaph": d.epitaph, "keeper": d.keeper, "learned": d.learned})));
            }
            let my_hp = hp_said(w, f.citizen);
            let (trick, _) = super::stacks::trick(w, &curves, creature, f.citizen, &ctx.actor).map_err(internal)?;
let tricked = trick.is_some();
                        if let Some(t) = trick {
                lines.push(t);
            }
            // R204: said before the blow that would be the last, not after it (a
            // `rest` at 7 of 30 and a `retreat` at 2 drew the killing blow unwarned).
            if let Some((least, most)) = next_blow(w, f.citizen, creature) {
                if engaged_with(w, f.citizen) == Some(creature) && hp(w, f.citizen) <= most && !beyond_reach(w, f.citizen, creature) {
                    // (Watch 87, a hunter in his first hour: the line said `rest` and
                    // `look` drew a blow, and neither did; the room said it struck
                    // only in answer. In a first hour the line says what is so.)
                    if unhurried(w, &ctx.actor) && !through_the_gate(w, &ctx.actor) {
                        lines.push(format!(
                            "Its next blow could be your last (it hits {:.0}\u{2013}{:.0}): while your first hour lasts it strikes only in answer, so a strike that does not fell it draws one, and so does a `retreat` or a door walked through; `look` and `rest` draw none, and a rest mends nothing while the fight is on. A jar of fog covers a retreat (`recipes` says what one is made of).{}",
                            least,
                            most,
                            edge_clock(w, f.citizen, creature)
                        ));
                    } else {
                        lines.push(format!(
                            "Its next blow could be your last (it hits {:.0}\u{2013}{:.0}): anything you do here that leaves you in its reach draws one, `retreat` among them (a read draws none, and a step out of its reach draws none, though what hunts closes with you again); a jar of fog covers a retreat (`recipes` says what one is made of).{}",
                            least,
                            most,
                            edge_clock(w, f.citizen, creature)
                        ));
                    }
                }
            }
            Ok(Outcome::new(lines.join(" "), json!({"creature": cname, "creature_id": creature.0, "killed": false, "died": false, "creature_hp": chp, "hp": my_hp, "landed": landed, "damage": dmg, "tricked": tricked})))
        }),
    );

    world.register(
        CommandSpec::new("disremembered.retreat", "Break off the fight and leave the room, by a door chosen at random, not by you: it may be a worse room. The creature gets one free strike as you go, where it can reach you (`step` alone says who reaches whom; out of its reach there is no blow). Hunted and not yet struck, it leaves the same way for no blow. A creature mends on the world's clock, whole from nothing in twenty minutes, faster than you (the Conclave's officers sooner); venom follows you out. Nothing mends in a fight but what a made thing of the second tier gives back (`recipes`); out of it you mend wherever you stand, and so does it.")
            .param("way", ParamType::String, false, "not needed: `retreat` picks its own door; `retreat anyway` goes even where the parting blow could fell you"),
        Box::new(|w: &mut World, ctx, args| {
            // R253: `retreat south` was refused whole at the gate. A way is heard and
            // not walked: the reply says so.
            let way_note = match args.str("way").map(str::trim).filter(|s| !s.is_empty()) {
                Some(way) if way.eq_ignore_ascii_case("anyway") => String::new(),
                Some(way) => format!(" (`retreat` does not choose its door: the word `{way}` was heard and not used.)"),
                None => String::new(),
            };
            let noted = |mut o: Outcome| {
                o.summary.push_str(&way_note);
                o
            };
            let f = me(w, ctx)?;
            let Some(creature) = engaged_with(w, f.citizen) else {
                // R66: a hunter closing but not yet on you is not a fight; `travel`
                // leaves before it lands.
                let me_id = f.citizen.0;
                if w.jobs.has(JOB_AMBUSH, |p| p["citizen"] == me_id) {
                    // D190: a name hunted and not yet struck leaves as a fight is
                    // left, by a door it does not choose, and no blow follows it.
                    return Ok(noted(match flee(w, ctx, f.citizen) {
                        Some((via, to, walk)) => Outcome::new(
                            format!("It has not reached you yet, and you do not wait: you run for a door and do not choose it. It is the {via} one, to {to}. {walk}"),
                            json!({"retreated": true, "taken": 0, "fled": via, "room": to}),
                        ),
                        None => Outcome::new(
                            "It has not reached you yet, and no door here opens to you: you stand where you stood.",
                            json!({"retreated": false}),
                        ),
                    }));
                }
                // (Watch 55: said in the same reply as "so you stepped back from
                // wispwor", it read as a contradiction. A fight just stepped back from
                // is said to be over, by name.)
                let since = w.now().0 - 60_000;
                let stepped = w
                    .recent_events(40)
                    .iter()
                    .rev()
                    .find(|e| e.kind == STEPPED_BACK && e.payload["by"] == ctx.actor.as_str() && e.at.0 >= since)
                    .and_then(|e| e.payload["from"].as_str().map(str::to_string));
                if let Some(from) = stepped {
                    return Err(CommandError::precondition(format!(
                        "You have already stepped back from {from}: that fight is over, and nothing holds you here. `travel` on, or `rest`."
                    )));
                }
                return Err(CommandError::precondition("You are not fighting anything, which is the easiest fight to leave. If something here hunts, `travel` on before its first blow."));
            };
            let cname = plain_str(w, creature, CREATURE, "name").unwrap_or("?").to_string();
            // D27: a jar of fog, opened as you turn: no parting blow, and the jar is
            // spent. (It did nothing before.)
            if let Some(jar) = super::craft::carries(w, f.citizen, "jar") {
                let jar_left = plain_num(w, jar, super::craft::ITEM, "uses").unwrap_or(1.0);
                let jname = super::craft::spend(w, &ctx.actor, jar, &format!("Covered a retreat from a {cname}"))?;
                mend(w, creature).map_err(internal)?;
                set_engaged(w, &ctx.actor, f.citizen, None).map_err(internal)?;
                end_fight(w, f.citizen).map_err(internal)?;
                let jar_said = (
                    format!("You {} as you turn. The {cname} strikes at where the {} says you are, and you are not there. {}; you are away with {:.0}/{:.0}.", if jname.contains("veil") { format!("shake out {jname}") } else { format!("open {jname}") }, if jname.contains("veil") { "dust" } else { "fog" }, if jar_left > 1.5 { "It is good for one more" } else { "It is spent" }, hp_said(w, f.citizen), max_hp(w, f.citizen)),
                    json!({"retreated": true, "jar": true, "taken": 0, "hp": hp(w, f.citizen)}),
                );
                let fled = if STAND.with(|c| c.get()) { None } else { flee(w, ctx, f.citizen) };
                let said = match fled {
                    Some((via, to, walk)) => format!("{} You run for a door and do not choose it: the {via} one, to {to}. {walk}", jar_said.0),
                    None => jar_said.0,
                };
                return Ok(noted(Outcome::new(said, jar_said.1)));
            }
            // R272: a retreat at low health killed with no warning of the parting
            // blow's size. Said once, before the back is turned; `retreat anyway` turns.
            // D190 (David, 12-22) sets D162 a's door cells aside for the leaving:
            // `retreat` is one parting blow where the creature can reach, and out
            // by a door chosen at random, from any cell.
            let (least, reach) = next_blow(w, f.citizen, creature).unwrap_or((1.0, 3.0));
            let have = hp(w, f.citizen);
            let anyway = args.str("way").is_some_and(|x| x.trim().eq_ignore_ascii_case("anyway"));
            // (Watch 123, twice: the warning said of a footpad four cells off that
            // could reach no one, and a name that never learned a step out of reach
            // makes the leaving free.) A parting blow that cannot reach is no blow.
            let out_of_reach = super::grid::on() && {
                let kind = plain_str(w, creature, CREATURE, "name").unwrap_or("").to_string();
                super::grid::off(w, f.citizen, creature) > super::grid::reach(&kind)
            };
            if have <= reach && !anyway && !out_of_reach {
                return Err(CommandError::precondition(format!(
                    "Turning your back costs one whole blow, and the {cname}'s is {:.0} to {:.0}; you have {:.0}. That could fell you. `retreat anyway` turns all the same, and leaves by a door you do not choose; where it cannot reach you as you turn there is no blow (`step` alone says who reaches whom); a swing might end it first (`attack`); a jar of fog covers a retreat.",
                    least, reach, have.ceil()
                )));
            }
            let (taken, dead) = creature_strikes(w, creature, f.citizen).map_err(internal)?;
            mend(w, creature).map_err(internal)?;
            set_engaged(w, &ctx.actor, f.citizen, None).map_err(internal)?;
            end_fight(w, f.citizen).map_err(internal)?;
            if dead {
                let d = die(w, &ctx.actor, &f, Some(creature))?;
                let lost = d.lost.clone();
                let msg = {
                    format!("The {cname} catches you as you turn, for {taken:.0}: a parting blow is a whole one, and it was more than you had (a jar of fog covers one). You go down.{}", d.said())
                };
                return Ok(Outcome::new(msg, json!({"died": true, "lost": lost})));
            }
            // The creature mends on the world's clock, whole from nothing in twenty
            // minutes, which is faster than you: said with both clocks, not "it keeps
            // the wound a while" (a visitor rested eleven minutes and came back to a
            // whole picnicker; the Watch of 11-06).
            let cmax = plain_num(w, creature, CREATURE, "max_hp").unwrap_or(super::MAX_HP);
            let chp_now = plain_num(w, creature, CREATURE, "hp").unwrap_or(0.0);
            let ckind = plain_str(w, creature, CREATURE, "name").unwrap_or("").to_string();
            let c_whole_ms = if ckind == super::starfish::KIND { super::starfish::ARM_GROWS_MS * super::starfish::ARMS as i64 } else if super::stacks::TRICKS.iter().any(|(k, _)| *k == ckind) { STACKS_MEND_MS } else { GROUND_MEND_MS };
            let c_whole_in_ms = (((cmax - chp_now).max(0.0) / cmax) * c_whole_ms as f64) as i64;
            let me_whole_in_ms = ((max_hp(w, f.citizen) - hp(w, f.citizen)).max(0.0) / (max_hp(w, f.citizen) / MEND_WHOLE_S) * 1000.0) as i64;
            let mended = match super::stacks::trick_of(w, creature) {
                Some(super::stacks::Trick::Enter) | Some(super::stacks::Trick::Below) => " It will be whole again by the time you come back; the Conclave keeps its order.".to_string(),
                _ if chp_now <= 0.0 => String::new(),
                _ if ckind == super::starfish::KIND => format!(
                    " It does not mend by the minute: an arm grows back every twenty, left alone{}, and what was cut from it stays cut until then; you are at full hit points in {}.",
                    super::starfish::next_arm_in(w, creature).map(|ms| format!(" (the next in {})", human(ms))).unwrap_or_default(),
                    human(me_whole_in_ms)
                ),
                _ => format!(
                    " It mends on the world's clock, whole in {}{}; you are at full hit points in {}.",
                    super::combat::human(c_whole_in_ms),
                    if c_whole_in_ms < me_whole_in_ms { ", before you are" } else { "" },
                    super::combat::human(me_whole_in_ms)
                ),
            };
            // Venom follows you out of the room: said, with what it will cost, since
            // five hit points and four ticks of two is a death the text once left unsaid.
            let me_id = f.citizen.0;
            let venom_left = w
                .jobs
                .pending()
                .find(|j| j.kind == super::stacks::JOB_VENOM && j.payload["citizen"] == me_id)
                .and_then(|j| j.payload["left"].as_i64())
                .unwrap_or(0);
            let venom = if venom_left > 0 {
                let cost = venom_left as f64 * super::stacks::VENOM_DAMAGE;
                let now_hp = hp(w, f.citizen);
                format!(
                    " The venom goes with you: {venom_left} more bite{} of {:.0}, {cost:.0} in all{}; a bandage closes nothing against it, and rest does not outrun it.",
                    if venom_left == 1 { "" } else { "s" },
                    super::stacks::VENOM_DAMAGE,
                    if cost >= now_hp { ", which is more than you have" } else { "" }
                )
            } else {
                String::new()
            };
            // R70: what a second stand would take, in rounds, against what you have
            // and what you will have when you are whole.
            let second = {
                let chp = chp_now;
                let level = super::memory::level(w, f.window);
                let mine = attack_for_level(level) + 1.0;
                let its = plain_num(w, creature, CREATURE, "attack").unwrap_or(1.0) + 1.0;
                let hit = to_hit(w, f.citizen);
                let rounds_now = (chp / (mine * hit)).ceil().max(1.0);
                let in_me_now = (hp(w, f.citizen) / its).floor().max(0.0);
                // The creature as it will be when you are whole: the two halves of the
                // sum at one time (as it is now against you when whole was never a
                // stand anyone could take).
                let chp_then = (chp + cmax * (me_whole_in_ms as f64 / c_whole_ms as f64)).min(cmax);
                let rounds_then = (chp_then / (mine * hit)).ceil().max(1.0);
                let in_me_whole = (max_hp(w, f.citizen) / its).floor();
                if chp > 0.0 {
                    format!(
                        " Again now: about {rounds_now:.0} round{}{} to fell it, and {}. After a rest: about {rounds_then:.0} round{} (it will be back to {chp_then:.0}) against the {in_me_whole:.0} blows you could stand{}{}.",
                        if rounds_now == 1.0 { "" } else { "s" },
                        // The rounds count misses: a shaken hand at one in four lands
                        // reads as "3 rounds for 10 hp with a hit of 7" (the Watch of 11-07).
                        if hit < 0.7 { " (your hand unsteady: fewer of your swings land)" } else { "" },
                        // Watch 30: "you could stand about 0 of its blows".
                        if in_me_now < 1.0 { "its next blow could fell you".to_string() } else { format!("you could stand about {in_me_now:.0} of its blows") },
                        if rounds_then == 1.0 { "" } else { "s" },
                        // R94: the level fades while you rest, and a point of attack with it.
                        if me_whole_in_ms > 3 * 60_000 { " (a round more, maybe: your level fades while you rest)" } else { "" },
                        if in_me_whole < rounds_then {
                            ": not a fight for one name at this level. `rest`, then something milder (`where mothwing`), or come back holding more, or with company"
                        } else {
                            // D38: said of a thing that is whole before you are.
                            if c_whole_in_ms < me_whole_in_ms { ", misses counted. It will be whole before you are, so waiting buys nothing" } else { ", misses counted. `rest` where nothing hunts, then stand again" }
                        }
                    )
                } else {
                    String::new()
                }
            };
            // The Watch of 11-21: a name broke off in the Oubliette, was told to `rest`
            // there by two replies, and was felled on the third rest.
            let still = if is_aggressive(w, creature) && chp_now > 0.0 {
                // The mildest way out: nothing hunting there, then the lowest door
                // (it named `dive` and the Gallery over the Watch-fire next door).
                // (Watch 30: from the Shallows it named the Watch-fire, further out, over
                // the Fogbank the name had just come from. A room walked before a room
                // not, then the lowest door.)
                let mut ways: Vec<(bool, bool, i64, String, String)> = super::rooms::room_of(w, f.citizen)
                    .map(|r| super::rooms::exits_of(w, r))
                    .unwrap_or_default()
                    .into_iter()
                    .map(|(via, to)| {
                        // (Watch 62: "Walk now (`travel down`, to the Wrack Line…)",
                        // and the door refused it for a level. The word that walks a
                        // door that would stop this name is in the line.)
                        let via = match super::rooms::room_of(w, f.citizen).and_then(|r| {
                            super::rooms::first_stop(w, f.citizen, f.window, r, std::slice::from_ref(&via))
                        }) {
                            Some(_) => format!("{via} anyway"),
                            None => via,
                        };
                        (
                            hunter_in(w, to).is_some(),
                            !super::atlas::has_seen(w, f.citizen, to),
                            super::rooms::gate_of(w, to).unwrap_or(0.0).round() as i64,
                            via,
                            plain_str(w, to, super::ROOM, "name").unwrap_or("?").to_string(),
                        )
                    })
                    .collect();
                ways.sort();
                let way = match ways.first() {
                    Some((hunted, _, _, via, name)) => format!(
                        "`travel {via}`, to {name}{}",
                        if *hunted { ", where something hunts too" } else { ", where nothing hunts just now" }
                    ),
                    None => "`travel <exit>`".to_string(),
                };
                format!(
                    " It hunts this room and will be on you again in seconds: you are out of the fight, not out of its reach. Walk now ({way}); `rest` here will not hold."
                )
            } else {
                String::new()
            };
            let caught = if taken <= 0.0 && AIR.with(|c| c.borrow_mut().take()).is_some() {
                "it is not in reach of the door as you go, and its parting blow finds no one".to_string()
            } else {
                format!("it catches you once for {taken:.0}{}", strike_notes())
            };
            // D190: out by a door chosen at random. What the room would do next and
            // what a second stand would take are said only to a name still in it.
            let fled = if STAND.with(|c| c.get()) { None } else { flee(w, ctx, f.citizen) };
            match fled {
                // (Watch 164, three seats: out of the room, and the reply still said
                // what its next blow would be and where to step from it.)
                Some((via, to, walk)) => Ok(noted(Outcome::new(
                    format!("You back away from the {cname}; {}. You run for a door and do not choose it: the {via} one, to {to}. That fight is over.{venom} {walk}", caught.split(';').next().unwrap_or(&caught)),
                    json!({"died": false, "hp": hp(w, f.citizen), "taken": taken, "venom_left": venom_left, "fled": via, "room": to}),
                ))),
                None => Ok(noted(Outcome::new(format!("You back away from the {cname}; {caught}. You have {:.0}/{:.0}.{still}{mended}{venom}{second}", hp_said(w, f.citizen), max_hp(w, f.citizen)), json!({"died": false, "hp": hp(w, f.citizen), "venom_left": venom_left})))),
            }
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.stance",
            "What you do when a creature shows its next blow, said once and kept: `stance step` makes an `attack` sent at a shown heavy blow or sweep the step that answers it (so a message of several `attack`s keeps the dodge and strikes the opening); `stance stand` strikes through every showing; `stance none` goes back to deciding each time (through the gate, a line written before a showing is then held). Bare `stance` says which is yours. Free.",
        )
        .param("word", ParamType::String, false, "step, stand, or none; nothing to be told which is yours"),
        Box::new(move |w: &mut World, ctx, args| {
            let f = me(w, ctx)?;
            let word = args.str("word").unwrap_or("").trim().trim_matches('"').to_lowercase();
            let now = plain_str(w, f.citizen, BODY, "stance").unwrap_or("").to_string();
            let said = |s: &str| match s {
                "step" => "`stance step`: an `attack` sent while a heavy blow or a sweep is shown, where one step answers it, is that step and not a strike; the opening it leaves is yours to strike next",
                "stand" => "`stance stand`: your strikes go through every showing, and nothing is held",
                _ => "no stance: you decide at each showing (through the gate, a line written before a showing is held, free)",
            };
            if word.is_empty() {
                return Ok(Outcome::new(
                    format!("Your stance: {}. `stance step`, `stance stand` or `stance none` changes it.", said(&now)),
                    json!({"stance": now, "read": true}),
                ));
            }
            let set = match word.as_str() {
                "step" | "dodge" => "step",
                "stand" | "strike" => "stand",
                "none" | "off" | "clear" => "",
                x => {
                    return Err(CommandError::precondition(format!(
                        "`stance {x}` is no stance: `stance step`, `stance stand`, or `stance none`."
                    )))
                }
            };
            w.record(
                Actor::Driver,
                StoreEvent::FieldSet { id: f.citizen, component: BODY.into(), field: "stance".into(), value: json!(set) },
            )
            .map_err(internal)?;
            Ok(Outcome::new(format!("Set, and kept until you change it: {}.", said(set)), json!({"stance": set})))
        }),
    );
    world.register(
        CommandSpec::new("disremembered.rest", "Your hit points, and how long until they are full. Healing happens on its own, on your clock, but never while something fights you (`retreat` leaves the fight and the room) and never while a bite bleeds."),
        Box::new(|w: &mut World, ctx, _| {
            let f = me(w, ctx)?;
            let now = w.now();
            // The same figure the hit lines say (ceiled), so lines agree (F1).
            let mut current = hp_said(w, f.citizen);
            let time_to_whole = |w: &World| {
                w.store
                    .timed_field(f.citizen, BODY, "hp")
                    .ok()
                    .and_then(|t| t.active_time_to_reach(max_hp(w, f.citizen), now, &w.store.scopes_for(f.citizen).unwrap_or_default()))
            };
            let mut eta = time_to_whole(w);
            let mut bleeding = plain_num(w, f.citizen, BODY, "bleed_until").filter(|&u| u > now.0 as f64);
            // A bandage carried closes the bite now, and is spent.
            let mut bandaged = String::new();
            if bleeding.is_some() {
                if let Some(bandage) = super::craft::carries(w, f.citizen, "bandage") {
                    super::craft::spend(w, &ctx.actor, bandage, "Closed a bite on rest")?;
                    let me_id = f.citizen.0;
                    let _ = w.cancel(JOB_STAUNCH, |p| p["citizen"] == me_id);
                    w.record(
                        Actor::Driver,
                        StoreEvent::FieldSet { id: f.citizen, component: BODY.into(), field: "bleed_until".into(), value: json!(0) },
                    )
                    .map_err(internal)?;
                    // D27: it mends as well as closes: ten hit points at once, a
                    // surgeon's twenty.
                    let gives = if super::past::tier(w, bandage) >= 2 { 20.0 } else { 10.0 };
                    let to = (hp(w, f.citizen) + gives).min(max_hp(w, f.citizen));
                    commit_hp(w, f.citizen, to).map_err(internal)?;
                    recurve_mending(w, f.citizen).map_err(internal)?;
                    bleeding = None;
                    bandaged = format!("Your bandage closes the bite and mends {gives:.0}, and is spent. ");
                    // The figures after the mending, not before it: the Watch of
                    // 11-12 was told "mends 10 … You have 8/30. You are whole."
                    current = hp_said(w, f.citizen);
                    eta = time_to_whole(w);
                }
            }
            // L1g: and the Watch-fire closes it with no bandage.
            if bleeding.is_some() {
                if let Some(said) = fire_closes(w, f.citizen) {
                    bleeding = None;
                    bandaged = format!("{said} ");
                    current = hp_said(w, f.citizen);
                    eta = time_to_whole(w);
                }
            }
            // R197: a bandage carried on a `rest` that needs none said nothing, and its
            // bearer took it for broken.
            if bandaged.is_empty() && bleeding.is_none() && current < max_hp(w, f.citizen) - 0.5 {
                if let Some(b) = super::craft::carries(w, f.citizen, "bandage") {
                    let called = super::craft::display(w, b);
                    bandaged = format!("(Your {} stays where it is: it is for a bite that will not close, and you have none.) ", called.trim_start_matches("a ").trim_start_matches("an "));
                }
            }
            let shaken_line = shaken_said(w, f.citizen).map(|l| format!(" {l}")).unwrap_or_default();
            // An arm put to sleep by a bite was said once, with no figure, and `rest`
            // did not say it at all.
            let numb_line = plain_num(w, f.citizen, BODY, "numb_until")
                .map(|u| u as i64 - w.now().0)
                .filter(|left| *left > 0)
                .map(|left| format!(" Your arm is asleep for {} more: your strikes do half.", human(left)))
                .unwrap_or_default();
            let text = match eta {
                // Every branch says when a bandage went (#12: it was spent in a fight
                // and the reply never said so).
                _ if current < max_hp(w, f.citizen) - 0.5 && engaged_with(w, f.citizen).is_some() => format!("{bandaged}You have {current:.0}/{:.0}. Nothing mends in a fight. `retreat` (one parting blow{}) and it starts.", max_hp(w, f.citizen), match engaged_with(w, f.citizen).and_then(|c| plain_num(w, c, CREATURE, "attack")) { Some(a) if current <= a + 2.0 => format!(", {a:.0} to {:.0}, which could be the last of you: a jar of fog covers it", a + 2.0), Some(a) => format!(", {a:.0} to {:.0}", a + 2.0), None => String::new() }),
                // C9: under water it said "You are whole" at 28 of 30.
                _ if current < max_hp(w, f.citizen) - 0.5 && super::tide::under(w, f.citizen) => format!("{bandaged}You have {current:.0}/{:.0}. Nothing mends under water: get above it (the Wrack Line is always dry), and it starts.", max_hp(w, f.citizen)),
                _ if current < max_hp(w, f.citizen) - 0.5 && bleeding.is_some() => format!("{bandaged}You have {current:.0}/{:.0}. You are bleeding: nothing mends for {} more, unless a bandage closes it (`rest` with one carried) or you come to the Watch-fire, which closes it at once.", max_hp(w, f.citizen), human((bleeding.unwrap() as i64) - now.0)),
                // R56: whole within a half point is whole; the eta rounded up past it.
                Some(d) if d.0 > 0 && current < max_hp(w, f.citizen) - 0.5 => format!("{bandaged}You rest (time does the mending): you have {current:.0}/{:.0}, and are at full hit points in {}{}.{}", max_hp(w, f.citizen), human(d.0), if keyed(w, f.citizen) { " (half again as fast here, by the keys in your hand: the room is yours)" } else { "" }, match super::rooms::room_of(w, f.citizen).and_then(|r| hunter_in(w, r)) { Some((_, k)) if !spared(w, f.citizen) => format!(" Not here, though: the {k} hunts this room and will be on you before that. `travel` out first."), _ => String::new() }),
                _ => format!("{bandaged}You have {current:.0}/{:.0}. You are at full hit points.", max_hp(w, f.citizen)),
            };
            // R48: one line with hp, level and what you hit for.
            let level = super::memory::level(w, f.window);
            let text = format!(
                "{text} Level {level:.1}; you hit for {:.0} (plus 0–2).{}",
                attack_for_level(level),
                // Where the body's size comes from, once it is more than everyone's.
                if max_hp(w, f.citizen) > super::MAX_HP + 0.5 {
                    format!(
                        " (The most a body holds is {:.0} hit points and one more for every ten levels: yours is {:.0} now.)",
                        super::MAX_HP,
                        max_hp(w, f.citizen)
                    )
                } else {
                    String::new()
                }
            );
            // The bog's clock, while standing in it (R40: it showed on the entry look only).
            let bog_line = super::rooms::room_of(w, f.citizen)
                .and_then(|r| super::trail::look_line(w, &ctx.actor, r))
                .filter(|l| l.contains("takes a liking"))
                .map(|l| format!(" {l}"))
                .unwrap_or_default();
            Ok(Outcome::new(format!("{text}{shaken_line}{numb_line}{bog_line}"), json!({"hp": current, "max_hp": max_hp(w, f.citizen), "full_in_seconds": eta.map(|d| d.0 / 1000), "bandage_spent": !bandaged.is_empty(), "to_hit": to_hit(w, f.citizen), "shaken_ms_left": shaken(w, f.citizen).map(|(_, l)| l)})))
        }),
    );
}

/// `90s`, `4m 10s`, `1h 2m`.
pub fn human(ms: i64) -> String {
    let s = ms / 1000;
    if s < 90 {
        format!("{s}s")
    } else if s < 3600 {
        format!("{}m {}s", s / 60, s % 60)
    } else if s < 48 * 3600 {
        format!("{}h {}m", s / 3600, (s % 3600) / 60)
    } else {
        // Watch 45: a dead letter was "835h 12m" old. Past two days, days.
        // (Watch 87: `study` said "3 days" and `recipes`, a minute on, "2 days
        // more". To the nearest day, not the day begun.)
        format!("{} days", (s + 43_200) / 86_400)
    }
}

// ---------------------------------------------------------------------------------
// D93 b (David, 12-06): a fight while the page is away. A phone's page sleeps when
// the screen locks or the app is switched, and the fight went on without its name
// (Watch 40: seven falls between two tellings; Watch 45: two more). The page says
// `away` as it goes dark. A name that has said nothing more half a minute later
// steps back out of its fight, at no parting blow, and is left be by what hunts
// until it moves or strikes again, twenty minutes at most.

pub const JOB_AWAY: &str = "disremembered.away";
/// A name stepped back from a fight because its page had gone: `{by, from}`. Public.
pub const STEPPED_BACK: &str = "disremembered.stepped_back";
pub const AWAY_AFTER_MS: i64 = 30_000;
/// D98 a: a fight left this long with no word from its name is stepped back from.
/// (David, 12-06: thirty seconds. At ninety a name was nine blows deep. D101 a,
/// 12-07: twenty. At thirty it was two or three, 15 of 40, where two hunt.)
pub const IDLE_STEPS_BACK_MS: i64 = 20_000;
pub const IDLE_UNHURRIED_MS: i64 = 180_000;
pub const AWAY_LASTS_MS: i64 = 20 * 60_000;

/// D102 a (David, 12-07): a name that logs in to a fight still running was struck
/// before its first command (Watch 47). The one it is fighting holds its blows for
/// fifteen seconds from the login, and the first reply says so. Once in five
/// minutes, so that logging in again is not a way never to be struck.
pub const LOGIN_HOLD_MS: i64 = 15_000;
const LOGIN_HOLD_AGAIN_MS: i64 = 5 * 60_000;

pub fn hold_on_login(world: &mut World, citizen: EntityId) {
    if engaged_with(world, citizen).is_none() {
        // A fight that ended in the page's absence is said to the page that comes.
        let stepped = world
            .store
            .entity(citizen)
            .and_then(|e| e.components.get(super::CITIZEN))
            .and_then(|c| match c.fields.get("stepped_back") {
                Some(Field::Plain(v)) => Some(v.clone()),
                _ => None,
            });
        if let Some(v) = stepped.filter(|v| {
            v["at"]
                .as_i64()
                .is_some_and(|at| world.now().0 - at < 10 * 60_000)
        }) {
            let from = v["from"].as_str().unwrap_or("it").to_string();
            away_set(world, citizen, "stepped_back", Value::Null);
            away_set(
                world,
                citizen,
                "moved_said",
                json!(format!(
                    "While your page was away you said nothing for twenty seconds, so you stepped back from {from}, free of charge: no parting blow. That fight is over."
                )),
            );
        }
        return;
    }
    let now = world.now().0;
    if plain_num(world, citizen, super::CITIZEN, "held_until")
        .is_some_and(|t| now - (t as i64) < LOGIN_HOLD_AGAIN_MS)
    {
        return;
    }
    away_set(world, citizen, "held_until", json!(now + LOGIN_HOLD_MS));
    away_set(world, citizen, "held_said", json!(false));
}

/// Whether what this name fights is holding its blows since a login.
pub fn held(world: &World, citizen: EntityId) -> bool {
    plain_num(world, citizen, super::CITIZEN, "held_until")
        .is_some_and(|t| (t as i64) > world.now().0)
}

/// The line that says so, once, before the first reply after that login.
pub fn take_hold_line(world: &mut World, actor: &str) -> Option<String> {
    let f = super::find_citizen(world, actor)?;
    if !held(world, f.citizen) || super::plain_bool(world, f.citizen, super::CITIZEN, "held_said") {
        return None;
    }
    let creature = engaged_with(world, f.citizen)?;
    away_set(world, f.citizen, "held_said", json!(true));
    let left = plain_num(world, f.citizen, super::CITIZEN, "held_until")
        .map(|t| ((t as i64 - world.now().0) / 1000).max(1))
        .unwrap_or(1);
    let it = match super::mind::name(world, creature) {
        Some(_) => super::mind::display(world, creature),
        None => format!("The {}", super::mind::display(world, creature)),
    };
    // (Watch 188, a phone: "holds its blows for 14 more seconds" beside "it
    // strikes once for every move you make, never while you read or think": "a
    // clock still runs?") By turns there is no clock to hold.
    if by_turns(world, actor) {
        return Some(format!(
            "You are back in the middle of a fight. {it} strikes only in answer to a move of yours, so there is no hurry: `attack`, or `retreat`."
        ));
    }
    Some(format!(
        "You are back in the middle of a fight. {it} holds its blows for {left} more second{} while you find your feet: `attack`, or `retreat`.",
        if left == 1 { "" } else { "s" }
    ))
}

/// Watch 54: a name whose opponent fell to another hand, or wandered off and was
/// let go, kept the mark of the fight: its page drew a fight's buttons and no doors
/// for nine minutes, and `retreat` said there was nothing to leave. After each of a
/// name's lines, a fight with something that is no longer in the world is over.
pub fn forget_gone_foe(world: &mut World, actor: &str) {
    let Some(f) = super::find_citizen(world, actor) else {
        return;
    };
    if plain_num(world, f.citizen, BODY, "engaged").is_some()
        && engaged_with(world, f.citizen).is_none()
    {
        let _ = set_engaged(world, actor, f.citizen, None);
        let _ = end_fight(world, f.citizen);
    }
}

/// A name moved by something other than its own word (a shove) is told where it
/// stands by its next reply, unless that reply is the one that moved it.
pub fn moved_said(world: &mut World, citizen: EntityId, line: &str) {
    away_set(world, citizen, "moved_said", json!(line));
}

pub fn take_moved_line(world: &mut World, actor: &str) -> Option<String> {
    let f = super::find_citizen(world, actor)?;
    let line = plain_str(world, f.citizen, super::CITIZEN, "moved_said")?.to_string();
    away_set(world, f.citizen, "moved_said", Value::Null);
    (!line.is_empty()).then_some(line)
}

fn away_set(world: &mut World, citizen: EntityId, key: &str, v: Value) {
    let mut fields = BTreeMap::new();
    fields.insert(key.to_string(), Field::Plain(v));
    let _ = super::merge_fields(world, Actor::Driver, citizen, super::CITIZEN, fields);
}

/// Whether what hunts leaves this name be because its page is away.
pub fn away(world: &World, citizen: EntityId) -> bool {
    plain_num(world, citizen, super::CITIZEN, "away_until")
        .is_some_and(|t| (t as i64) > world.now().0)
}

/// A name that moves or strikes is back, whatever its page said.
pub fn back(world: &mut World, citizen: EntityId) {
    // (A name that has moved since was there to be told it had stepped back.)
    if world
        .store
        .entity(citizen)
        .and_then(|e| e.components.get(super::CITIZEN))
        .is_some_and(
            |c| matches!(c.fields.get("stepped_back"), Some(Field::Plain(v)) if !v.is_null()),
        )
    {
        away_set(world, citizen, "stepped_back", Value::Null);
    }
    if plain_num(world, citizen, super::CITIZEN, "away_until").is_some_and(|t| t > 0.0)
        || plain_num(world, citizen, super::CITIZEN, "away_at").is_some_and(|t| t > 0.0)
    {
        away_set(world, citizen, "away_until", json!(0));
        away_set(world, citizen, "away_at", json!(0));
    }
}

pub fn register_away(world: &mut World) {
    world.register(
        CommandSpec::new(
            "disremembered.away",
            "The page says this by itself when it goes dark (a locked phone, another app). In a fight, a name that says nothing more for half a minute steps back out of it at no parting blow, and what hunts leaves it be until it moves or strikes again (twenty minutes at most). Out of a fight it does nothing.",
        )
        .allowed(&[foxing_registry::ActorKind::Citizen]),
        Box::new(|w: &mut World, ctx, _| {
            let f = super::find_citizen(w, &ctx.actor)
                .ok_or_else(|| CommandError::precondition("You are nowhere; log in again."))?;
            if engaged_with(w, f.citizen).is_none() {
                return Ok(Outcome::new("Noted. You are in no fight.".to_string(), json!({"away": false})));
            }
            let now = w.now().0;
            away_set(w, f.citizen, "away_at", json!(now));
            let due = w.now().plus(foxing_time::Duration(AWAY_AFTER_MS));
            let name = ctx.actor.clone();
            w.schedule_once(JOB_AWAY, due, json!({"name": name, "at": now}), |p| p["name"] == name)
                .map_err(internal)?;
            Ok(Outcome::new(
                "Noted. If you say nothing for half a minute, you step back out of the fight.".to_string(),
                json!({"away": true, "after_ms": AWAY_AFTER_MS}),
            ))
        }),
    );
    world.on_job(
        JOB_AWAY,
        Box::new(|w: &mut World, job| {
            let name = job.payload["name"].as_str().unwrap_or("").to_string();
            let at = job.payload["at"].as_i64().unwrap_or(0);
            let Some(f) = super::find_citizen(w, &name) else {
                return Ok(());
            };
            if plain_num(w, f.citizen, super::CITIZEN, "away_at").map(|t| t as i64) != Some(at) {
                return Ok(());
            }
            away_set(w, f.citizen, "away_at", json!(0));
            let Some(foe) = engaged_with(w, f.citizen) else {
                return Ok(());
            };
            // Anything the name did since it said so means it is looking again.
            let acted = w.recent_events(400).iter().any(|e| {
                e.at.0 > at && matches!(&e.actor, Actor::Citizen(n) if *n == name) && e.kind != JOB_AWAY
            });
            if acted {
                return Ok(());
            }
            let from = super::mind::display(w, foe);
            leave_fight(w, &name, f.citizen)?;
            away_set(w, f.citizen, "away_until", json!(w.now().0 + AWAY_LASTS_MS));
            narrate(
                w,
                &name,
                format!("Your page went dark, and after half a minute you stepped back from {from}: no parting blow. What hunts leaves you be until you move or strike again, twenty minutes at most."),
            );
            let _ = w.note(Actor::Driver, STEPPED_BACK, json!({"by": name, "from": from}));
            Ok(())
        }),
    );
}
