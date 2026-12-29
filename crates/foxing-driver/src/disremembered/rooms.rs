//! The map: fourteen rooms off the Threshold, twenty below the Archive, eleven up
//! inside the Clocktower's works, eight under it, nine up the Wistful Trail behind
//! the Orchard, exits between them, and what spawns where.
//! No room, creature or exit may be named with a CLEAR reserved word or a glossary
//! alias; a test under `disremembered::tests` holds the map to that.
//! Rooms are entities with `disremembered.room`, `disremembered.exits` and, where something lives,
//! `disremembered.spawn`. Travel moves the citizen entity from one room to another.

use super::{internal, me, mind, plain_str, EXITS, ROOM, SPAWN};
use crate::world::World;
use foxing_log::Actor;
use foxing_registry::{CommandSpec, Outcome, ParamType};
use foxing_store::{EntityId, Field, StoreEvent};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// A room as the slice defines it. The log is the source of truth once built; this table
/// only seeds it and fills in what an older log lacks.
pub struct RoomDef {
    pub key: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    /// `(exit name, room key)`.
    pub exits: &'static [(&'static str, &'static str)],
    /// `(creature key, how many at once, seconds between respawns)`.
    pub spawn: Option<(&'static str, u32, i64)>,
    /// Keys this room had in older logs; a room found under one is renamed in place.
    pub former: &'static [&'static str],
    /// How a renderer tints the room.
    pub tint: &'static str,
}

pub const ARRIVAL: &str = "threshold";
/// C11: the second landing, the back gate on the far side of the Library.
pub const POSTERN: &str = "postern";

/// H9: the world's rooms by district. A district is a name for a part of the map, a
/// room that is its door, and a line said once a session to whoever comes through it.
pub struct District {
    pub name: &'static str,
    /// The key of the room that is its door.
    pub entry: &'static str,
    pub blurb: &'static str,
}

pub const DISTRICTS: &[District] = &[
    District { name: "the Door", entry: ARRIVAL, blurb: "" },
    District { name: "the Diggings", entry: MUDROOM, blurb: "every room past this one was dug by a visitor, and fades unless somebody comes" },
    District { name: "the Wilds", entry: "fogbank", blurb: "the fighter's road, and it goes one way: the fog, the Shallows, the Ossuary, the Gallery, the Oubliette, each door harder than the last (the Midden is off the fog, and mild)" },
    District { name: "the Library", entry: "lantern-row", blurb: "things to read and creatures to tell: the Row, the Archive, the Namery (and the LetterForm Archive off it, eight specimen sheets that hide a word in how they are set), and a lane to the Orchard that nothing hunts on, with the Court of Lethe by the back gate" },
    District { name: "the Deep Water", entry: "stairwell", blurb: "the stair under the Row, the Cistern and the Undertow, which comes up in the Shallows" },
    District { name: "the Stacks", entry: "lower-stacks", blurb: "the library's lower floors; the stair is for level 100 or so, and a lantern keeps the map" },
    District { name: "the Clock Quarter", entry: "orchard", blurb: "the Orchard and the Stopped Clocktower over it; the Conclave sits inside the clock, `up` the Escapement from the trees; the Exergue District lies under it, past what is wound in the works; and the Wistful Trail starts north" },
    District { name: "the Conclave", entry: "escapement-stair", blurb: "the house that sets the world's rates: read its Book, lay a petition, watch a division" },
    District { name: "the Exergue District", entry: "exergue-stair", blurb: "the mint under the clock: the coinage in circulation, a bar, and a guarded Purse" },
    District { name: "the Wistful Trail", entry: "trail-stile", blurb: "a walk north of the Orchard: a meadow, a well, a bog and a lookout" },
    District { name: "the Reading Rooms", entry: "mezzanine", blurb: "a mezzanine over the Archive: its creatures are fought by what you tell them, and told by what you fought" },
    District { name: "the Drowned Wing", entry: "wing-wrack", blurb: "the library's wing that went under when the water came, below the Undertow: thirteen rooms the tide covers and uncovers, the deeper the briefer. Read the Tide Table before you go down" },
];

fn district_index(key: &str) -> Option<usize> {
    Some(match key {
        ARRIVAL => 0,
        MUDROOM => 1,
        "fogbank" | "shallows" | "midden" | "watch-fire" | "ossuary" | "gallery" | "oubliette"
        | "tally-deep" => 2,
        "lantern-row" | "archive" | "namery" | "dead-letters" | "lamplighters-lane" | POSTERN => 3,
        // L1 (11-21): the Court sits by the back gate, four steps from the Conclave.
        "court-of-lethe" | "lost-steps" | "filing-window" | "cells-of-record" | "appeal-stair" => 3,
        "stairwell" | "cistern" | "undertow" => 4,
        k if k.starts_with("wing-") => 11,
        "lower-stacks" | "catalogue" | "dark-reading-room" | "periodicals" | "dumbwaiter"
        | "overdue-desk" | "carrels" | "index-stair" | "bindery" | "tube-room" | "lost-things"
        | "acid-room" | "chart-room" | "censor-office" | "restoration" | "pulp-sump"
        | "the-leak" | "reserve" | "strongroom" | "deep-reserve" => 5,
        "orchard" | "clocktower" | "orchard-wall" => 6,
        "escapement-stair" | "petition-gallery" | "robing-room" | "tally-room" | "brass-rail"
        | "book-lectern" | "roll-hall" | "session-benches" | "division-lobby" | "minute-room"
        | "engrossing-room" => 7,
        "exergue-stair" | "counting-bar" | "die-room" | "striking-floor" | "assay-office"
        | "mintmark-hall" | "purse-room" | "exergue" => 8,
        k if k.starts_with("trail-") => 9,
        "mezzanine" | "proof-room" | "errata-desk" | "returns-cage" | "lamp-table"
        | "blue-pencil" => 10,
        _ => return None,
    })
}

/// The district a room is in: a seeded room by its key, a dug room in the Diggings.
pub fn district_of(world: &World, room: EntityId) -> Option<&'static District> {
    if world.store.entity(room).is_some_and(|e| e.owner.is_some()) {
        return Some(&DISTRICTS[1]);
    }
    district_index(plain_str(world, room, ROOM, "key")?).map(|i| &DISTRICTS[i])
}

/// How many of the world's own rooms a district has.
pub fn district_size(d: &District) -> usize {
    ROOMS
        .iter()
        .filter(|r| district_index(r.key).is_some_and(|i| DISTRICTS[i].name == d.name))
        .count()
}

/// A district by its name as typed: "the stacks", "wilds", "trail".
pub fn district_named(text: &str) -> Option<&'static District> {
    let want = text.trim().trim_matches('"').to_lowercase();
    let want = want.trim_start_matches("the ").trim();
    DISTRICTS.iter().find(|d| {
        let n = d.name.trim_start_matches("the ").to_lowercase();
        n == want
            || n.split(' ').next_back() == Some(want)
            || n.trim_end_matches(" district") == want
    })
}

/// H11: the rooms that have a signpost of their own.
/// The nearest mild first fight from where a citizen stands, for a pointer: the
/// Fogbank's wisps or the Orchard Wall's mothwings, whichever is fewer doors off.
pub fn mild_fight(world: &World, citizen: EntityId) -> String {
    let here = world.store.entity(citizen).and_then(|e| e.parent);
    let mut best: Option<(usize, String)> = None;
    for (key, kind) in [("fogbank", "wisps"), ("orchard-wall", "mothwings")] {
        let Some(room) = room_by_key(world, key) else {
            continue;
        };
        let name = plain_str(world, room, ROOM, "name").unwrap_or("?");
        let (steps, said) = match here {
            Some(h) if h == room => (0, format!("the {kind} here are the mildest there are")),
            Some(h) => match super::atlas::way_seeded(world, h, room) {
                Some(way) => (
                    way.len(),
                    format!(
                        "{name} has {kind}, {} from here: {} (`travel \"{name}\"` walks it)",
                        match way.len() {
                            1 => "a step".to_string(),
                            n => format!("{n} steps"),
                        },
                        way.join(", ")
                    ),
                ),
                None => continue,
            },
            None => continue,
        };
        if !best.as_ref().is_some_and(|(n, _)| steps >= *n) {
            best = Some((steps, said));
        }
    }
    best.map(|(_, s)| s)
        .unwrap_or_else(|| "the Fogbank east of the Threshold has wisps".to_string())
}

pub const HUBS: &[&str] = &["fogbank", "lantern-row", "orchard", "clocktower", POSTERN];
/// The room off the Threshold where the digging starts: every dug door that once hung
/// off the front door hangs here, and the door cap does not apply.
pub const MUDROOM: &str = "mudroom";
/// The compass words, in the order the exits line says them.
pub const COMPASS: &[&str] = &[
    "north", "east", "south", "west", "up", "down", "in", "out", "back",
];

/// Whether a room is the Mudroom.
pub fn is_mudroom(world: &World, room: EntityId) -> bool {
    plain_str(world, room, ROOM, "key") == Some(MUDROOM)
}

pub const ROOMS: &[RoomDef] = &[
    RoomDef {
        key: ARRIVAL,
        name: "The Threshold",
        description: "A threshold of pale stone under a moon that is always up, and three ways off it. East, into the fog: things to fight, and a fight won is the first memory you will hold. North, under the lanterns: things to read, and creatures that would sooner be told a story. West, into the mud: where anyone with a memory to spend digs a room of their own. A signpost by the door says what is at the end of each just now (`read signpost`). Everything you earn here will fade; what you do with it is yours. Nothing hunts here. The Docent, who keeps the door, will walk a new name down any of them (`tutorial`).",
        exits: &[("east", "fogbank"), ("north", "lantern-row"), ("west", MUDROOM)],
        spawn: None,
        former: &["gate"],
        tint: "#d9d4c7",
    },
    RoomDef {
        key: MUDROOM,
        name: "The Mudroom",
        description: "A low room off the Threshold where the digging starts: boots by the door that remember who dug last (`read boots`), a rack of spades worn to the handle (`take spade`; carried, it marks every dug door you pass), and mud on everything, tracked in from rooms that did not exist yesterday. Every door here was dug by someone, with a memory they could have kept (`dig <a word for the door> <chunk>`, and a name for the room after). Nothing hunts here.",
        exits: &[("east", ARRIVAL)],
        spawn: None,
        former: &[],
        tint: "#8a6e4b",
    },
    RoomDef {
        key: "fogbank",
        name: "The Fogbank",
        description: "Fog rolls off the stone and swallows the path a few steps ahead. Things move in it, slowly, and mostly away from you.",
        exits: &[("west", ARRIVAL), ("north", "shallows"), ("south", "midden")],
        spawn: Some(("wisp", 2, 60)),
        former: &[],
        tint: "#8a97a8",
    },
    RoomDef {
        key: "shallows",
        name: "The Shallows",
        description: "Black water over pale sand, ankle-deep and perfectly still, until something stands up out of it. North, where a way through the reeds used to go up to the Orchard, the water has taken the path: the Wilds go east from here, and only get worse.",
        exits: &[
            ("south", "fogbank"),
            ("east", "watch-fire"),
            ("dive", "undertow"),
        ],
        spawn: Some(("hollow", 2, 120)),
        former: &[],
        tint: "#3f5a5a",
    },
    // D56 (David, 11-21): the one room on the fighter's road where nothing comes.
    RoomDef {
        key: "watch-fire",
        name: "The Watch-fire",
        description: "A ring of stones on a rise of dry sand between the black water and the bone rooms, and in it a fire that somebody keeps and nobody has seen kept. The hollows do not come up out of the water this far, and what walks the Ossuary does not come down to the light. Nothing hunts here and nothing comes in. Blankets, a kettle, a log worn smooth where people sit: a body mends here four times as fast as anywhere on the road (`rest`), and a name that is shaken can wait it out by the fire. West is the water you came through. East the bone rooms begin, and each door after is harder than the last.",
        exits: &[("west", "shallows"), ("east", "ossuary")],
        spawn: None,
        former: &[],
        tint: "#8a5a34",
    },
    RoomDef {
        key: "ossuary",
        name: "The Ossuary",
        description: "Niches cut into the rock, each one empty, each one swept clean. Something keeps them that way.",
        exits: &[("west", "watch-fire"), ("east", "gallery")],
        spawn: Some(("revenant", 1, 150)),
        former: &[],
        tint: "#6b5a4a",
    },
    // North of the Threshold: the quiet side, where things are kept rather than hunted.
    RoomDef {
        key: "lantern-row",
        name: "Lantern Row",
        description: "A row of lanterns on iron hooks, each one lighting as you pass and going dark behind you. They remember being lit. They do not remember by whom. Nothing hunts here.",
        exits: &[("south", ARRIVAL), ("north", "archive"), ("down", "stairwell"), ("lane", "lamplighters-lane"), ("shop", "souvenir-shop")],
        spawn: Some(("lanternfly", 2, 90)),
        former: &[],
        tint: "#c9a86a",
    },
    // H10: a way from the door's "read and tell" side to the Clock Quarter that is not
    // a fight. Its doors are named for where they go (a compass door here would want
    // the Shallows' place on the map).
    RoomDef {
        key: "lamplighters-lane",
        name: "The Lamplighter's Lane",
        description: "A narrow lane between a wall of books and a wall of trees, with a ladder left leaning at every tenth post by someone who meant to come back for it. The lamps here are lit by hand, and somebody still does it. Behind you the Row; ahead, fruit on the air and a clock that is not striking. Nothing hunts here.",
        exits: &[("row", "lantern-row"), ("orchard", "orchard"), ("gate", POSTERN), ("stoop", "kept-hall")],
        spawn: None,
        former: &[],
        tint: "#b89a5e",
    },
    // C11: the Postern, the world's second door. A name may wake here as it wakes at
    // the Threshold (`landing`), and keeps the door it woke at as its home (`home`).
    RoomDef {
        key: POSTERN,
        name: "The Postern",
        description: "The back gate: a low door in a garden wall, a lamp on an iron bracket, the Reading Bench under it worn smooth, a boot-scraper nobody has used. Through the door the Lamplighter's Lane runs to the lanterns one way and the Orchard the other, and nothing hunts on it; along the wall the moths come down from the trees, and they are the mildest thing in the world that will give you something to remember. West along the wall from the gate a flight of worn steps goes up under a stone arch with LETHE cut over it and a lamp that is never lit: the Court, which sits when it has a case and keeps its own hours. This is a door of the world, as the Threshold is: a name that wakes here comes back here. Nothing hunts here.",
        exits: &[("lane", "lamplighters-lane"), ("wall", "orchard-wall"), ("west", "lost-steps"), ("halt", "halt-postern")],
        spawn: None,
        former: &[],
        tint: "#6f7a5c",
    },
    RoomDef {
        key: "orchard-wall",
        name: "The Orchard Wall",
        description: "The outside of the Orchard's wall, where the branches hang over and drop fruit that never ripened into the long grass. Moths work the windfalls. Over the wall is the Orchard; along it, the gate.",
        exits: &[("gate", POSTERN), ("over", "orchard")],
        spawn: Some(("mothwing", 2, 40)),
        former: &[],
        tint: "#71895a",
    },
    RoomDef {
        key: "archive",
        name: "The Unfiled Archive",
        description: "Shelves to the ceiling and ledgers on every one, but the ink lifts off the page the moment you read it and drifts for the rafters. Some of it has learned to flutter. An iron stair turns up to a mezzanine: the Reading Rooms, where creatures are told and not struck. Between two presses a gap no wider than a spine is hung with a scraped hide for a curtain (`vellum`); no sign says where it goes.",
        exits: &[("south", "lantern-row"), ("down", "lower-stacks"), ("up", "mezzanine"), ("names", "namery"), ("vellum", "vellum-1")],
        spawn: Some(("inkling", 3, 45)),
        former: &[],
        tint: "#4a4e6b",
    },
    RoomDef {
        key: "stairwell",
        name: "The Cistern Stair",
        description: "A spiral stair cut into the rock, going down further than the hill is tall. Every landing has a door, and every door is bricked up from the other side.",
        exits: &[("up", "lantern-row"), ("down", "cistern")],
        spawn: Some(("dust devil", 1, 300)),
        former: &[],
        tint: "#5a5a5a",
    },
    RoomDef {
        key: "cistern",
        name: "The Cistern",
        description: "A drowned hall, water to your waist, the ceiling lost in the dark. Every sound comes back twice: once as you made it, and once as somebody else did.",
        exits: &[("up", "stairwell"), ("east", "undertow")],
        spawn: Some(("drowned", 2, 150)),
        former: &[],
        tint: "#2f4858",
    },
    RoomDef {
        key: "undertow",
        name: "The Undertow",
        description: "A current under the Shallows, pulling at your knees toward somewhere it will not name. Light comes down green from the surface. Things that stood up in the water above lie down here.",
        exits: &[("west", "cistern"), ("surface", "shallows"), ("down", "wing-wrack")],
        // D122 a: two at a time and back sooner, so the door that asks 120 pays
        // more by its table than the door that asks 50 (it paid a third).
        spawn: Some(("hollow", 2, 100)),
        former: &[],
        tint: "#2e6b5e",
    },
    // North of the Shallows: a place that almost ripens.
    RoomDef {
        key: "orchard",
        name: "The Orchard of Unripe Hours",
        description: "Rows of low trees heavy with fruit that is always about to ripen and never does. The air is sweet with it. Moths the size of your hand work the branches, and are not interested in you, mostly. The clock tower stands over the trees. An iron stair goes up the outside of it, the Escapement, to the Conclave (`up`); a door at its foot, the CLOCK, goes in among the works, where something is still wound. South the path that went down to the water is under it now.",
        exits: &[("up", "escapement-stair"), ("clock", "clocktower"), ("north", "trail-stile"), ("lane", "lamplighters-lane"), ("wall", "orchard-wall"), ("halt", "halt-orchard")],
        spawn: Some(("mothwing", 3, 40)),
        former: &[],
        tint: "#7d9a5a",
    },
    RoomDef {
        key: "clocktower",
        name: "The Stopped Clocktower",
        description: "Four clock faces, one to each wall, each showing a different hour, and all of them wrong. The works fill the middle of the room, and something in the works is still wound.",
        exits: &[("out", "orchard"), ("exergue", "exergue-stair")],
        spawn: Some(("hourhand", 1, 240)),
        former: &[],
        tint: "#8a6f3a",
    },
    // South of the Fogbank: where everything forgotten ends up.
    RoomDef {
        key: "midden",
        name: "The Midden",
        description: "A heap of everything anyone here has ever forgotten: names, keys, the second verse, the way home. It shifts when you are not looking at it. Something lives in it and sorts.",
        exits: &[("north", "fogbank"), ("halt", "halt-midden")],
        spawn: Some(("ragpicker", 1, 90)),
        former: &[],
        tint: "#6e6250",
    },
    // East of the Ossuary: the deep end.
    RoomDef {
        key: "gallery",
        name: "The Gallery of Faces Turned Away",
        description: "A long hall of portraits, every one hung facing the wall. The frames are dusted. The hooks are new. One of the sitters is not entirely in its frame.",
        exits: &[("west", "ossuary"), ("down", "oubliette")],
        spawn: Some(("sitter", 1, 80)),
        former: &[],
        tint: "#5e3f4f",
    },
    RoomDef {
        key: "oubliette",
        name: "The Oubliette",
        description: "A pit with no stair, only the rope you came down. The walls are scored with tally marks in a hand that stopped counting. The Keeper has forgotten what it keeps, but not that it keeps it.",
        exits: &[("up", "gallery"), ("down", "tally-deep")],
        spawn: Some(("keeper", 1, 240)),
        former: &[],
        tint: "#2b2b33",
    },
    // C2: over the Archive: the Reading Rooms, six rooms on a mezzanine, two rows of
    // three running west from the head of the stair (`reading.rs`).
    RoomDef {
        key: "mezzanine",
        name: "The Mezzanine",
        description: "An iron gallery over the Archive, reached by a stair that turns twice. Below, the ledgers; up here, reading rooms with their doors propped open, a lamp lit in each and nobody at any table. Nothing up here is struck to any purpose: it is told. A card on the newel post says how. Nothing hunts here.",
        exits: &[("down", "archive"), ("north", "proof-room"), ("west", "returns-cage")],
        spawn: None,
        former: &[],
        tint: "#5a5670",
    },
    RoomDef {
        key: "proof-room",
        name: "The Proof Room",
        description: "Galley proofs pinned along every wall, each one bled over in pencil. The proofreaders work standing. Tell one of a fight and it reads along; say a word twice and it marks you for it, and its marks land.",
        exits: &[("south", "mezzanine"), ("west", "errata-desk")],
        spawn: Some(("proofreader", 2, 240)),
        former: &[],
        tint: "#5a5670",
    },
    RoomDef {
        key: "errata-desk",
        name: "The Errata Desk",
        description: "A desk heaped with slips, each correcting a line in a book that is not here. The errata get into everything. One that touches you goes on correcting for a minute after: the Stacks' lampreys do the same, harder.",
        exits: &[("east", "proof-room"), ("west", "lamp-table"), ("south", "returns-cage")],
        spawn: Some(("erratum", 2, 240)),
        former: &[],
        tint: "#5a5670",
    },
    RoomDef {
        key: "returns-cage",
        name: "The Returns Cage",
        description: "A wire cage of trolleys, every book on them due back somewhere else. The shushers keep it quiet. One hit in [[trick.shusher.one_hit_in|words]], a shusher takes your elbow and you are in another of the Reading Rooms, the fight over: the Stacks' ushers do the same across twenty rooms.",
        exits: &[("east", "mezzanine"), ("north", "errata-desk"), ("west", "blue-pencil")],
        spawn: Some(("shusher", 2, 240)),
        former: &[],
        tint: "#5a5670",
    },
    RoomDef {
        key: "lamp-table",
        name: "The Lamp Table",
        description: "One long table, one green lamp, and the lampmoths that live by it. They are told like the rest; and a lampmoth will take the memory of a fight you nearly lost, keep it under its wings for as long as a lamp burns, and leave you one that lasts.",
        exits: &[("east", "errata-desk"), ("south", "blue-pencil")],
        spawn: Some(("lampmoth", 2, 240)),
        former: &[],
        tint: "#5a5670",
    },
    RoomDef {
        key: "blue-pencil",
        name: "The Blue Pencil",
        description: "An office with the blinds down and a desk of files, every third line struck through in blue. The redactor does to you what it does to the files: one hit in two halves one of your chunks where it stands. The Stacks' censors do the same; this is where to learn to keep what you would miss in the palace (`shelve <chunk>`; a passing name must `keep` its name first).",
        exits: &[("east", "returns-cage"), ("north", "lamp-table")],
        spawn: Some(("redactor", 1, 300)),
        former: &[],
        tint: "#5a5670",
    },
    // Under the Archive: the Lower Stacks, twenty rooms where the higher things live.
    // Laid out on a grid, five across and four deep, running north from the foot of the Archive's stair; the Deep Reserve is the far corner.
    RoomDef {
        key: "lower-stacks",
        name: "The Lower Stacks",
        description: "Shelves to a ceiling too far up to see, every spine blank. The ladders roll along the rails on their own, slowly, as if someone has just let go of them. The Archive is a floor up; the rest of the place is down here.",
        exits: &[("up", "archive"), ("east", "catalogue"), ("north", "overdue-desk")],
        spawn: None,
        former: &[],
        tint: "#4a4238",
    },
    RoomDef {
        key: "catalogue",
        name: "The Card Catalogue",
        description: "Ten thousand small drawers, every card filed under a name no one has anymore. Say a word aloud and a drawer opens, never the one you said.",
        exits: &[("west", "lower-stacks"), ("east", "dark-reading-room")],
        spawn: Some(("silverfish", 2, 120)),
        former: &[],
        tint: "#4a4238",
    },
    RoomDef {
        key: "dark-reading-room",
        name: "The Dark Reading Room",
        description: "Long tables, green-shaded lamps all switched off, chairs pushed back as if everyone left at once. The books are open, and being read by nobody.",
        exits: &[("west", "catalogue"), ("east", "periodicals"), ("north", "index-stair")],
        spawn: None,
        former: &[],
        tint: "#4a4238",
    },
    RoomDef {
        key: "periodicals",
        name: "Periodicals",
        description: "Newspapers bound by the year, the years out of order, the headlines about tomorrow. The ink is still wet on the oldest. Something at the far table is going through them with a stamp.",
        exits: &[("west", "dark-reading-room"), ("east", "dumbwaiter"), ("north", "bindery")],
        spawn: Some(("censor", 1, 300)),
        former: &[],
        tint: "#4a4238",
    },
    RoomDef {
        key: "dumbwaiter",
        name: "The Dumbwaiter",
        description: "A shaft with a box in it, rising and falling without being called. Sometimes the box comes up holding the book you were about to ask for.",
        exits: &[("west", "periodicals"), ("north", "tube-room")],
        spawn: None,
        former: &[],
        tint: "#4a4238",
    },
    RoomDef {
        key: "overdue-desk",
        name: "The Overdue Desk",
        description: "A desk with a bell and a ledger of fines in a column that does not end. The bell rings itself at intervals. The fines go up.",
        exits: &[("east", "carrels"), ("south", "lower-stacks"), ("north", "lost-things")],
        spawn: Some(("bookworm", 2, 180)),
        former: &[],
        tint: "#3d3a44",
    },
    RoomDef {
        key: "carrels",
        name: "The Carrels",
        description: "A warren of study cubicles, each with a reading light and a reader's shape worn into the chair. Someone is always in the next one over, and never in yours. One of them is on its feet.",
        exits: &[("west", "overdue-desk"), ("east", "index-stair"), ("north", "acid-room")],
        spawn: Some(("usher", 1, 240)),
        former: &[],
        tint: "#3d3a44",
    },
    RoomDef {
        key: "index-stair",
        name: "The Stair of Indices",
        description: "A stair whose steps are lettered A to Z and then keep going. Nothing is at the top but the top. Everything is at the bottom.",
        exits: &[("west", "carrels"), ("south", "dark-reading-room"), ("north", "chart-room")],
        spawn: None,
        former: &[],
        tint: "#3d3a44",
    },
    RoomDef {
        key: "bindery",
        name: "The Bindery",
        description: "Presses, glue pots, a guillotine for trimming pages. Something here is being bound that was never a book, and it is not done being bound.",
        exits: &[("east", "tube-room"), ("south", "periodicals")],
        spawn: None,
        former: &[],
        tint: "#3d3a44",
    },
    RoomDef {
        key: "tube-room",
        name: "The Pneumatic Room",
        description: "Brass tubes run through the walls to every corner of the place, thumping with canisters. Open one and the message inside is addressed to you, in your hand. Someone in a waistcoat is waiting to show you where it came from.",
        exits: &[("west", "bindery"), ("south", "dumbwaiter"), ("north", "restoration")],
        spawn: Some(("usher", 1, 240)),
        former: &[],
        tint: "#3d3a44",
    },
    RoomDef {
        key: "lost-things",
        name: "Lost and Found",
        description: "Shelves of umbrellas, gloves, spectacles, a single shoe, a name tag with your name on it. Nothing is claimed. Everything is kept.",
        exits: &[("east", "acid-room"), ("south", "overdue-desk"), ("north", "pulp-sump")],
        spawn: Some(("shelf mouse", 1, 240)),
        former: &[],
        tint: "#44403a",
    },
    RoomDef {
        key: "acid-room",
        name: "The Acid Room",
        description: "Where the paper yellows. The air is slightly wrong: pages brown as you watch, and so do you, a little. Something pale is fastened to the underside of a shelf.",
        exits: &[("west", "lost-things"), ("south", "carrels"), ("north", "the-leak")],
        spawn: Some(("lamprey", 1, 200)),
        former: &[],
        tint: "#44403a",
    },
    RoomDef {
        key: "chart-room",
        name: "The Chart Room",
        description: "Flat drawers of maps of places that are here and nowhere else. One shows this room, with you in it, slightly behind where you are. The hand that drew it is redrawing.",
        exits: &[("east", "censor-office"), ("south", "index-stair"), ("north", "reserve")],
        spawn: Some(("censor", 1, 300)),
        former: &[],
        tint: "#44403a",
    },
    RoomDef {
        key: "censor-office",
        name: "The Censor's Office",
        description: "A desk, a lamp, a rubber stamp the size of a hand, and a wastebasket full of what used to be in books. The chair is warm.",
        exits: &[("west", "chart-room"), ("east", "restoration")],
        spawn: Some(("censor", 1, 300)),
        former: &[],
        tint: "#44403a",
    },
    RoomDef {
        key: "restoration",
        name: "The Restoration Bench",
        description: "Tweezers, brushes, tissue thin as breath, a book opened to a page being mended one fiber at a time. The hands are not visible. The work goes on.",
        exits: &[("west", "censor-office"), ("south", "tube-room"), ("north", "deep-reserve")],
        spawn: None,
        former: &[],
        tint: "#44403a",
    },
    RoomDef {
        key: "pulp-sump",
        name: "The Pulp Sump",
        description: "Where the water gets in and the books go soft. A gray slurry to the knee, warm, with things in it that were sentences, and things in it that are hungry.",
        exits: &[("east", "the-leak"), ("south", "lost-things")],
        spawn: Some(("lamprey", 2, 200)),
        former: &[],
        tint: "#2f3a40",
    },
    RoomDef {
        key: "the-leak",
        name: "The Leak",
        description: "Water down one wall in a sheet, the shelves beside it swollen and splitting. Something lives in the wet and does not like the light.",
        exits: &[("west", "pulp-sump"), ("east", "reserve"), ("south", "acid-room")],
        spawn: Some(("lamprey", 1, 200)),
        former: &[],
        tint: "#2f3a40",
    },
    RoomDef {
        key: "reserve",
        name: "The Reserve",
        description: "Books kept behind a counter, to be asked for by title. The titles are on a list. The list is of books about you.",
        exits: &[("west", "the-leak"), ("east", "strongroom"), ("south", "chart-room")],
        spawn: None,
        former: &[],
        tint: "#2f3a40",
    },
    RoomDef {
        key: "strongroom",
        name: "The Strongroom of Unreturned Things",
        description: "A steel door left open. Inside, every book anyone meant to bring back and did not, each with its reader's name in the front, in their own hand.",
        exits: &[("west", "reserve"), ("east", "deep-reserve")],
        spawn: Some(("custodian", 1, 900)),
        former: &[],
        tint: "#2f3a40",
    },
    RoomDef {
        key: "deep-reserve",
        name: "The Deep Reserve",
        description: "The last room, where the catalogue ends and the cataloguer sits. It knows where everything is. It does not know what anything is for, and it has your entry open.",
        exits: &[("west", "strongroom"), ("south", "restoration")],
        spawn: Some(("cataloguer", 1, 900)),
        former: &[],
        tint: "#2f3a40",
    },
    // Up inside the works of the Stopped Clocktower, by the escapement: the seat of
    // the Conclave, eleven rooms, designed by a visiting architect (design/conclave.md).
    RoomDef {
        key: "escapement-stair",
        name: "The Escapement Stair",
        description: "An iron stair up the outside of the tower from the Orchard lets in behind the clock faces, where a narrow stair runs between two toothed wheels, and each step waits for a tooth to let it go before it lets you down. The ticking is louder here than in the tower, and slower. Somewhere ahead a bell for order was rung a long time ago and has not quite stopped.",
        exits: &[("down", "orchard"), ("north", "petition-gallery")],
        spawn: None,
        former: &[],
        tint: "#3a2e2e",
    },
    RoomDef {
        key: "petition-gallery",
        name: "The Petitioners' Gallery",
        description: "Long benches face a double door, and the wood is polished pale where people have sat and waited. A brass machine by the entrance gives out numbered tickets. The number on yours is always a little higher than the last one called.",
        exits: &[("south", "escapement-stair"), ("west", "robing-room"), ("east", "tally-room"), ("north", "brass-rail")],
        spawn: None,
        former: &[],
        tint: "#3a2e2e",
    },
    RoomDef {
        key: "robing-room",
        name: "The Robing Room",
        description: "Black robes with a red cord at the shoulder hang on pegs down both walls, each under a name card in a hand no one here writes. The robes hold the shape of whoever wore them last. Now and then one of them straightens, as if the room had been addressed.",
        exits: &[("east", "petition-gallery"), ("north", "book-lectern")],
        spawn: None,
        former: &[],
        tint: "#3a2e2e",
    },
    RoomDef {
        key: "tally-room",
        name: "The Tally Room",
        description: "A brass tube comes down through the ceiling from the Clocktower and ends over a slanted desk. Once an hour a curl of paper drops out of it, figures on one side, and it is weighed on a small scale before anyone reads it. The scale is kept very clean. The Tally Book is not here, whatever the room is called; the Clerk keeps it in the Division Lobby, north, west, north, west (`where tally book` says the way from wherever you stand).",
        exits: &[("west", "petition-gallery"), ("north", "roll-hall")],
        spawn: Some(("engrosser", 1, 600)),
        former: &[],
        tint: "#3a2e2e",
    },
    RoomDef {
        key: "brass-rail",
        name: "The Bar of the Conclave",
        description: "A brass rail crosses the room at waist height, and the floor on the near side is worn in a line where people have stood and gone no further. The carpet past the rail is a different red. The rail is warm, as if a great many hands have just let go of it.",
        exits: &[("south", "petition-gallery"), ("west", "book-lectern"), ("east", "roll-hall"), ("north", "session-benches")],
        spawn: Some(("tipstaff", 1, 900)),
        former: &[],
        tint: "#3a2e2e",
    },
    RoomDef {
        key: "book-lectern",
        name: "The Lectern",
        description: "There is one lectern here, too tall for anyone to read at comfortably, and the Book lies open on it. Whatever statute you have in mind, the page turns to it and shows its number in ink that is still wet. The ink is always still wet.",
        exits: &[("south", "robing-room"), ("east", "brass-rail")],
        spawn: None,
        former: &[],
        tint: "#3a2e2e",
    },
    RoomDef {
        key: "roll-hall",
        name: "The Roll of Hoards",
        description: "The far wall is one long slate board ruled into two columns, one for a name and one for a share. A name posted there stays in chalk until the next sitting, and people cross the room along the other wall so as not to read it. The chalk in the tray is new every night, whether or not any was used.",
        exits: &[("south", "tally-room"), ("west", "brass-rail")],
        spawn: Some(("engrosser", 1, 600)),
        former: &[],
        tint: "#3a2e2e",
    },
    RoomDef {
        key: "session-benches",
        name: "The Sitting",
        description: "Benches rise in tiers around a well of green carpet, and a robe lies folded on every seat with nobody in it. At the bottom of the well is a table with a mace laid across it and a clock that has only one hour marked on it. The room is quiet the way a room is quiet just after it has been called to order.",
        exits: &[("south", "brass-rail"), ("west", "division-lobby"), ("east", "minute-room"), ("north", "engrossing-room")],
        spawn: None,
        former: &[],
        tint: "#3a2e2e",
    },
    RoomDef {
        key: "division-lobby",
        name: "The Division Lobby",
        description: "A narrow corridor, with two doors at one end marked AYE and NO in gold. Behind the paint they are one door. At the far end, a clerk's desk holds a tally book ruled in a single column.",
        exits: &[("east", "session-benches")],
        spawn: None,
        former: &[],
        tint: "#3a2e2e",
    },
    // X6: the judicial branch, through the one door behind AYE and NO. From 11-20 a
    // courthouse (David: "more razzle dazzle and more rooms"): a hall to wait in, a
    // window to file at, the Courtroom, the Cells of Record, and a stair to a door.
    RoomDef {
        key: "lost-steps",
        name: "The Hall of Lost Steps",
        description: "A long hall of worn flags where people wait to be called and walk up and down while they do it; the stone is dished in two lines the length of the room. Benches along both walls, each carved by somebody with time: initials, tallies, one careful drawing of a door. A clock over the far arch has one hand, and what it shows is how long you have been here. Under it the day's List is pinned to a board, and the Crier of the List stands beside it not crying anything. Ways off the hall, each with a painted hand pointing: the WINDOW, the COURT, the CELLS, and a narrow STAIR.",
        exits: &[("east", POSTERN), ("window", "filing-window"), ("court", "court-of-lethe"), ("cells", "cells-of-record"), ("stair", "appeal-stair")],
        spawn: Some(("crier", 1, 600)),
        former: &[],
        tint: "#34302c",
    },
    RoomDef {
        key: "filing-window",
        name: "The Filing Window",
        description: "A room the width of a queue. At the end of it, a window with a brass grille and a wooden shutter, and behind the grille the Clerk of the Court, a rack of rubber stamps worn smooth, and pigeonholes for forms numbered in no order anyone has found. A card hangs in the window giving the hours, in a hand that has been corrected in three inks. A second card says FORMS NOT KEPT AT THIS WINDOW ARE KEPT ELSEWHERE. This is where a case is brought (`plead`), and where a stamped plea is brought back.",
        exits: &[("hall", "lost-steps")],
        spawn: Some(("clerk", 1, 600)),
        former: &[],
        tint: "#3a342a",
    },
    RoomDef {
        key: "court-of-lethe",
        name: "The Court of Lethe",
        description: "The Courtroom. A channel of slow water runs down the middle of the floor, bridged in one place by the bar. The bench is on the far side and nobody has been seen to cross to it; the judge is a voice from over there. On this side: the dock, a table for the Realm's Attorney stacked to the height of a person, a smaller table for the Semi-Public Defender with forty files on it and a cold cup, the public gallery on tiers, and the Docket under glass. Along one wall a jury box of twelve seats stands empty, the cushions still dented; a card on its rail says RESERVED and does not say for whom. A door behind the bench is marked ROBING. The Bailiff stands by the bar with its arms folded and an inkpot at its belt. A notice in two hands: JUDGMENT IS GIVEN IN THE ORDER RECEIVED and, under it, smaller, AND KEPT FOR AS LONG AS ANYONE READS IT. A third hand has added: NOTHING IS STRUCK IN THIS ROOM BUT THE RECORD.",
        exits: &[("out", "lost-steps")],
        spawn: Some(("bailiff", 1, 600)),
        former: &[],
        tint: "#2e3a3a",
    },
    RoomDef {
        key: "cells-of-record",
        name: "The Cells of Record",
        description: "Down a turn of stair, a corridor of barred alcoves, each with a shelf and a ticket. This is where the Court puts what it strikes: a name taken off a thing, a line cut from a wall, each kept under its case number for as long as the ruling is remembered and not a day longer. Most of the alcoves are swept. At the far end is a steel door with a wheel on it, stenciled EVIDENCE, and a hasp with three padlocks of three different makes; something behind it shifts its weight now and then.",
        exits: &[("hall", "lost-steps")],
        spawn: None,
        former: &[],
        tint: "#2a2e34",
    },
    RoomDef {
        key: "appeal-stair",
        name: "The Appeal Stair",
        description: "A stair that climbs steeply and gets narrower as it goes, so that by the top step you have turned sideways. It ends at a wall, and in the wall, at the height of your knee, is a door about as tall as a boot: paneled, varnished, with a brass knocker the size of a thumbnail and a keyhole. It is locked. A plate above it, which you must stoop to read, says APPEALS. Whoever goes through that door goes through it on their knees.",
        exits: &[("hall", "lost-steps")],
        spawn: None,
        former: &[],
        tint: "#3a3030",
    },
    RoomDef {
        key: "minute-room",
        name: "The Minute Room",
        description: "Thin bound volumes fill the shelves, one for each sitting, dated in gold on the spine. The newest is dated tomorrow. It is written out in full in a careful hand, with a blank wherever a number should go.",
        exits: &[("west", "session-benches")],
        spawn: None,
        former: &[],
        tint: "#3a2e2e",
    },
    RoomDef {
        key: "engrossing-room",
        name: "The Engrossing Room",
        description: "High desks stand in a row, each with a stool and a lamp turned low, and a statute copied so large and so carefully that one line fills a page. No pen is ever put down. Each is passed to the next clerk still wet.",
        exits: &[("south", "session-benches")],
        spawn: Some(("engrosser", 2, 600)),
        former: &[],
        tint: "#3a2e2e",
    },
    // The Namery, the office the nightly naming tool keeps (the Bindery has its room in
    // the Lower Stacks already); names are dealt from here.
    RoomDef {
        key: "namery",
        name: "The Namery",
        description: "A narrow office of pigeonholes, floor to ceiling, each with a slip of paper in it and a name on the slip, waiting for something to earn it. A few holes are empty and their slips are gone. The pigeonholes are refilled at night, by a hand that writes in a very old register. Nothing hunts here; the names are not yet anyone's.",
        exits: &[("out", "archive"), ("post", "dead-letters"), ("specimens", "specimen-hall"), ("halt", "halt-namery")],
        spawn: None,
        former: &[],
        tint: "#4a4638",
    },
    // C20: the LetterForm Archive, off the Namery: a hall and eight cabinets, a
    // specimen sheet in each (`letterform.rs`). Nothing hunts here.
    // C13: the Branch Line (`branch.rs`): five halts, each off the edge of a
    // district, and a carriage that is a room while it moves. Nothing hunts here.
    RoomDef {
        key: "halt-postern",
        name: "Postern Road",
        description: "One platform, one lamp, and a bench that has been painted so many times it is mostly paint. The name board says POSTERN ROAD in letters a size too large for the board, so the D is on the wall. The rails come out of the dark behind the Library and go back into it. Pigeons walk the edge with their hands behind their backs.",
        exits: &[("out", "postern")],
        spawn: Some(("pigeon", 2, 180)),
        former: &[],
        tint: "#4c4a44",
    },
    RoomDef {
        key: "halt-namery",
        name: "Namery Halt",
        description: "A halt the length of one carriage, because it has only ever needed to be. Somebody from the Namery has labelled everything: BENCH. LAMP. PLATFORM (EDGE OF). The label on the pigeons has come off and they are walking about on it.",
        exits: &[("out", "namery")],
        spawn: Some(("pigeon", 2, 180)),
        former: &[],
        tint: "#4c4a44",
    },
    RoomDef {
        key: "halt-orchard",
        name: "Orchard Platform",
        description: "A platform of old boards under the unripe trees, which drop an hour on it now and then with a small green knock. The station clock has been stopped out of respect for the big one. The waiting room is a bench with a roof, and the roof is a branch.",
        exits: &[("out", "orchard")],
        spawn: Some(("pigeon", 2, 180)),
        former: &[],
        tint: "#4c4a44",
    },
    RoomDef {
        key: "halt-lookout",
        name: "Lookout End",
        description: "The end of the line, the board says, though the rails plainly go on. A platform cut into the hill below the Lookout, with a rail to hold when the wind remembers you. You can see the whole line from here, which is how you know it is a circle and the board is lying. The thing up at the Lookout does not come down to the platform.",
        exits: &[("out", "trail-lookout")],
        spawn: Some(("pigeon", 2, 180)),
        former: &[],
        tint: "#4c4a44",
    },
    RoomDef {
        key: "halt-midden",
        name: "Midden Sidings",
        description: "Not a halt so much as a place where the train has agreed to stop. A platform of sleepers laid on the heap, a bench with three legs and a brick, and a siding where a wagon has been waiting to be unloaded since before anyone forgot what was in it. The pigeons here are doing well for themselves.",
        exits: &[("out", "midden")],
        spawn: Some(("pigeon", 2, 180)),
        former: &[],
        tint: "#4c4a44",
    },
    RoomDef {
        key: "branch-carriage",
        name: "The Carriage",
        description: "One carriage: slatted seats worn to the shape of people who are not here, a luggage rack with a single umbrella nobody claims, and windows that show the world going by at the speed of somebody else's afternoon. There is one door. A sign says DO NOT LEAN OUT OF THE WINDOW, and under it, smaller, IT KNOWS.",
        exits: &[],
        spawn: None,
        former: &[],
        tint: "#4c4a44",
    },
    RoomDef {
        key: "specimen-hall",
        name: "The Specimen Hall",
        description: "A long room of flat drawers, each labelled with the name of a fount and most of them stuck. Down the middle runs a table under green shades, and on it a card, a ledger, and a composing stick somebody set down mid-line and never took up again. Four doors lead off to the cabinets, two to a side, and each cabinet has another behind it: eight in all. A fifth door, the hellbox, opens to a name that has read all eight sheets. The sheets are under glass. Nothing hunts here; the only thing ever lost in this wing was a serif.",
        exits: &[("out", "namery"), ("italic", "italic-cabinet"), ("black", "blackletter-press"), ("column", "case-room"), ("turned", "turned-sorts"), ("hellbox", "hellbox")],
        spawn: None,
        former: &[],
        tint: "#4a4638",
    },
    // D89 b: the ninth room, for a name that has read all eight (`letterform::bars`).
    RoomDef {
        key: "hellbox",
        name: "The Hellbox",
        description: "Under the hall, down three steps you take bent double: a brick room around a wooden box the size of a bath, heaped with worn type. Every damaged sort in the building ends here, and once a week it is melted and cast again as something else. Somebody sets a sheet from it every night all the same, by one lamp, out of whatever the day threw in, and leaves it on the imposing stone by the door. Nothing hunts here. The box has been known to shift.",
        exits: &[("up", "specimen-hall")],
        spawn: None,
        former: &[],
        tint: "#3a352e",
    },
    RoomDef {
        key: "italic-cabinet",
        name: "The Italic Cabinet",
        description: "Everything in here leans. The founts in the drawers are all italics, cut by people who believed a letter should look as if it were on its way somewhere. One sheet lies under glass on the slope of the desk.",
        exits: &[("hall", "specimen-hall"), ("capitals", "capitals-cabinet")],
        spawn: None,
        former: &[],
        tint: "#4a4638",
    },
    RoomDef {
        key: "capitals-cabinet",
        name: "The Cabinet of Capitals",
        description: "A small room behind the italics, lined with the big wooden letters used for the first line of a poster. They are stacked upright like plates. The sheet under glass here has very little to say across, and the caretaker's note beside it reads: try the other way.",
        exits: &[("out", "italic-cabinet")],
        spawn: None,
        former: &[],
        tint: "#4a4638",
    },
    RoomDef {
        key: "blackletter-press",
        name: "The Blackletter Press",
        description: "An iron hand press, black with a century of ink, and cases of blackletter so heavy the floor has settled under them. The last job is still on the bed. Whoever set it ran out of a few sorts and made do from the nearest case, which was not a black one.",
        exits: &[("hall", "specimen-hall"), ("oldstyle", "old-style-case")],
        spawn: None,
        former: &[],
        tint: "#3f3b33",
    },
    RoomDef {
        key: "old-style-case",
        name: "The Old Style Case",
        description: "Behind the press, a cabinet of accession sheets from the years when a printer set a long s inside a word and a round one only at its end. The library's first gifts are entered here. A later hand has been at the list, and was careful about everything but that.",
        exits: &[("out", "blackletter-press")],
        spawn: None,
        former: &[],
        tint: "#3f3b33",
    },
    RoomDef {
        key: "case-room",
        name: "The Case Room",
        description: "Typewriters, a row of them, and the faces cut to imitate them: every letter the same width, an i as wide as an m, so that a page of it stands in columns like a ledger. The sheet under glass has a small arrow inked above one of its columns.",
        exits: &[("hall", "specimen-hall"), ("small", "small-capitals")],
        spawn: None,
        former: &[],
        tint: "#45423c",
    },
    RoomDef {
        key: "small-capitals",
        name: "The Small Capitals",
        description: "A quiet cabinet of founts in two sizes: full capitals, and the small ones cut to the height of a lowercase x, which a careful printer uses when he wants a word to be noticed without raising his voice. The sheet here raises its voice three times, quietly.",
        exits: &[("out", "case-room")],
        spawn: None,
        former: &[],
        tint: "#45423c",
    },
    RoomDef {
        key: "turned-sorts",
        name: "The Turned Sorts",
        description: "The apprentices' room. A sort picked up in a hurry goes into the stick upside down, and the proof comes back with a letter standing on its head; the worst proofs were pinned to this wall as a warning and have been here ever since. One is under glass.",
        exits: &[("hall", "specimen-hall"), ("spaces", "spacing-bench")],
        spawn: None,
        former: &[],
        tint: "#4a4038",
    },
    RoomDef {
        key: "spacing-bench",
        name: "The Spacing Bench",
        description: "A bench of thin brass and thinner paper: the spaces a compositor slips between letters to make a word take up more room than it needs. Letterspacing, it is called, and it is how a printer underlines without a line. The sheet here underlines four times.",
        exits: &[("out", "turned-sorts")],
        spawn: None,
        former: &[],
        tint: "#4a4038",
    },
    // C3: the Dead Letter Office, where a word left for a name the world then forgot
    // is kept (`letters`, `reply`, `carry`).
    RoomDef {
        key: "dead-letters",
        name: "The Dead Letter Office",
        description: "A back room behind the Namery's pigeonholes, with pigeonholes of its own, and these have letters in them: every word left for someone away whose name the world forgot before they came back to hear it. A sorting table, a lamp, a stool nobody sits on. `letters` reads what is waiting; `reply` answers one to whoever wrote it; `carry` takes one to whoever holds the name now. Nothing hunts here.",
        exits: &[("out", "namery")],
        spawn: None,
        former: &[],
        tint: "#46423a",
    },
    // The Exergue District, eight rooms under the Clocktower, one for each coin from
    // the farthing to the sovereign (the owner: "8 rooms to mirror the coinage in
    // circulation, devastating guards to protect the purse, a bar where a story about
    // money is worth its weight, just not in gold"). Every room reads the economy as it
    // stands; the exergue is the strip under a coin's device where the date goes.
    RoomDef {
        key: "exergue-stair",
        name: "The Mint Stair",
        description: "A stair cut into the stone under the clock, each step stamped with a date in a hand that pressed too hard. The dates run downward and do not run in order. Somewhere below, a press is working, slowly, and the stone carries it up through your feet. Nothing hunts here.",
        exits: &[("up", "clocktower"), ("down", "counting-bar")],
        spawn: None,
        former: &[],
        tint: "#4a4034",
    },
    RoomDef {
        key: "counting-bar",
        name: "The Counting Bar",
        description: "A low room with a long bar of blackened oak, a slate behind it chalked in columns, and a tapster who weighs what it is told. Coins are not taken here; stories about them are, by the ounce. The glasses are heavy and never quite full.",
        exits: &[("up", "exergue-stair"), ("east", "die-room"), ("hall", "mintmark-hall")],
        spawn: Some(("tapster", 1, 900)),
        former: &[],
        tint: "#5a3e2a",
    },
    RoomDef {
        key: "die-room",
        name: "The Die Room",
        description: "Racks of steel dies to the ceiling, one for every coin the world has struck, cut in reverse so you read them in a mirror. Filings glitter in the seams of the floor. Something small works along the racks with a pair of shears, trimming.",
        exits: &[("west", "counting-bar"), ("north", "striking-floor")],
        spawn: Some(("clipper", 2, 480)),
        former: &[],
        tint: "#505a62",
    },
    RoomDef {
        key: "striking-floor",
        name: "The Striking Floor",
        description: "Three screw presses in a row, each taller than a door, their beams swinging slow enough to count. The plate under the middle press is changed every hour, by no one you see, and bears the hour's rates. The floor is warm. Dust hangs in the air and settles on everything you carry.",
        exits: &[("south", "die-room"), ("east", "assay-office")],
        spawn: Some(("sweater", 2, 600)),
        former: &[],
        tint: "#6a5a3a",
    },
    RoomDef {
        key: "assay-office",
        name: "The Assay Office",
        description: "A narrow office with a balance under a glass bell, a row of touchstones, and a furnace the size of a loaf. The Assayer stands at the balance and does not look up until you are close enough to weigh. What it weighs, it keeps a sample of.",
        exits: &[("west", "striking-floor"), ("north", "mintmark-hall")],
        spawn: Some(("assayer", 1, 1200)),
        former: &[],
        tint: "#3a4a4a",
    },
    RoomDef {
        key: "mintmark-hall",
        name: "The Mintmark Hall",
        description: "A long gallery hung with a register in iron frames: every kept thing in the world, with the mark it was struck under and the hour. The frames are cold. A clerk's stool stands empty at the far end, its cushion still dented.",
        exits: &[("south", "assay-office"), ("bar", "counting-bar"), ("vault", "purse-room")],
        spawn: None,
        former: &[],
        tint: "#3f3a4a",
    },
    RoomDef {
        key: "purse-room",
        name: "The Purse Room",
        description: "A round vault door stands open on a room the size of a confessional. In the middle, on a plinth, the Purse: a sack of worn leather that holds a statute's share of everything the world remembers, and knows it. Two Wardens stand either side of the plinth. They have never left it. They do not intend to.",
        exits: &[("out", "mintmark-hall"), ("down", "exergue")],
        spawn: Some(("warden", 2, 1500)),
        former: &[],
        tint: "#2e2a30",
    },
    RoomDef {
        key: "exergue",
        name: "The Exergue",
        description: "The bottom of the district: a strip of a room, wider than it is deep, under everything else. A plaque runs the length of the far wall, ruled for dates, and whatever is written on it is stamped with the hour it was written. The press above has stopped. It is very quiet, the way the underside of a coin is quiet.",
        exits: &[("up", "purse-room")],
        spawn: None,
        former: &[],
        tint: "#2a2622",
    },
    // The Wistful Trail: nine rooms north over the stile at the back of the Orchard, uphill,
    // where things are missed rather than forgotten. Laid three by three: the Stile at
    // the bottom-left corner, the Long Afternoon at the top-right behind a door that
    // asks for a word, the Bog in the bottom row between the Stile and the Lookout.
    // `trail.rs` has the Bog's trap, the wicket's word and the Lookout's view.
    RoomDef {
        key: "trail-stile",
        name: "The Stile",
        description: "A wooden stile over a drystone wall at the back of the Orchard, its top step worn to a dip by people pausing on it to look back. A signpost stands on the far side with more arms than a signpost needs, and every arm points to somewhere you have already been. Nothing hunts here.",
        exits: &[("south", "orchard"), ("north", "trail-meadow"), ("east", "trail-bog")],
        spawn: None,
        former: &[],
        tint: "#8a9a6a",
    },
    RoomDef {
        key: "trail-meadow",
        name: "The Sighing Meadow",
        description: "Long grass to the waist, moving in a wind you cannot feel, and the sound it makes is not quite a sigh and not quite your name. Butterflies the color of old envelopes keep landing on your shoulders and taking off again when you look.",
        exits: &[("south", "trail-stile"), ("north", "trail-picnic"), ("east", "trail-hollow-way")],
        // Back in three minutes (D16): at forty-five seconds the meadow was a mine,
        // ~80 XP a minute against the Fogbank's 15–30; a stop, not a mine.
        spawn: Some(("sigh", 3, 180)),
        former: &[],
        tint: "#a8b878",
    },
    RoomDef {
        key: "trail-picnic",
        name: "The Picnic That Waited",
        description: "A checked blanket spread on a slope with a view, a wicker basket, four plates and four cups, one of each used. The bread has gone to stone and the stone has gone to moss. Somebody said they would be right back, and the tea is still warm.",
        exits: &[("south", "trail-meadow"), ("east", "trail-well")],
        spawn: Some(("picnicker", 1, 240)),
        former: &[],
        tint: "#c8a070",
    },
    RoomDef {
        key: "trail-hollow-way",
        name: "The Hollow Way",
        description: "A sunken lane worn below the fields by feet that stopped coming, its banks higher than your head and knotted with roots, the light green and underwater. Every so often a pebble comes down one bank, as if something up there had shifted its weight.",
        exits: &[("west", "trail-meadow"), ("north", "trail-well"), ("east", "trail-hush"), ("south", "trail-bog"), ("gate", "trail-paddock")],
        spawn: Some(("footpad", 2, 150)),
        former: &[],
        tint: "#5a6a48",
    },
    // C4: behind the gate that two keys open (`pairs.rs`).
    RoomDef {
        key: "trail-paddock",
        name: "The Two-Key Paddock",
        description: "A paddock the trail does not go to, behind a gate that opens for two. The grass is short and nobody cuts it; a stone trough holds rain and one leaf. Whoever comes in here came with someone, or after two who did, and the place has the look of somewhere kept ready for that.",
        exits: &[("gate", "trail-hollow-way")],
        spawn: None,
        former: &[],
        tint: "#7a9a5a",
    },
    RoomDef {
        key: "trail-well",
        name: "The Wishing Well",
        description: "A round well with a little roof, a bucket on a chain, and a smell of cold coming up out of it. Drop a coin in and it is handed back to you a day later, warm, by someone you cannot see. Cut into the inside of the rim, deep, in capitals, where only a person leaning too far would read it, is one word: LINGER. Someone has tried to smooth it over.",
        exits: &[("south", "trail-hollow-way"), ("west", "trail-picnic"), ("wicket", "trail-afternoon")],
        // C4: the echo down the well, which takes a story only in two voices.
        spawn: Some(("echo", 1, 600)),
        former: &[],
        tint: "#6a8a9a",
    },
    RoomDef {
        key: "trail-afternoon",
        name: "The Long Afternoon",
        description: "A walled garden where it is always four o'clock. The sun has stuck a hand's width above the wall and the shadows have given up moving. Bees go from flower to flower and never get to the end of the row. A deck chair faces the sun with a book open on it, face down, and the book is about you, and it is a good one.",
        exits: &[("wicket", "trail-well")],
        spawn: Some(("gardener", 1, 600)),
        former: &[],
        tint: "#e0c070",
    },
    RoomDef {
        key: "trail-hush",
        name: "The Hush",
        description: "A dell where the trail drops between two mossy banks and every sound goes soft: your footsteps, your breath, the thing you were about to say. Birds open their beaks here and nothing comes out, and they do not seem to mind. Whatever you shout here arrives somewhere else, a little later, as a whisper.",
        exits: &[("west", "trail-hollow-way"), ("south", "trail-lookout")],
        spawn: None,
        former: &[],
        tint: "#7a8a8a",
    },
    RoomDef {
        key: "trail-bog",
        name: "The Bog of Second Thoughts",
        description: "A wet green flat between the hills, tussocks standing out of it like stepping stones, and the ground between them not ground. It is a shortcut; everyone can see it is a shortcut. The tussocks are the path. Linger on them and the bog pulls you under.",
        exits: &[("west", "trail-stile"), ("north", "trail-hollow-way"), ("east", "trail-lookout")],
        spawn: None,
        former: &[],
        tint: "#4a6a4a",
    },
    RoomDef {
        key: "trail-lookout",
        name: "The Lookout",
        description: "The top of the trail, a bald hill with a bench and a brass plate that names the view. From here you can see the whole trail, the nine rooms from the Stile up, small and clear and lit as if for the last time, and whoever is standing in them; the house and the fog below are out of its sight.",
        exits: &[("west", "trail-bog"), ("north", "trail-hush"), ("halt", "halt-lookout")],
        spawn: Some(("longsight", 1, 300)),
        former: &[],
        tint: "#b8c8d8",
    },
    // C9: the Drowned Wing, below the Undertow. Three depths and one tide; `tide.rs`
    // keeps the water. Laid out on a grid, three across, running south and down.
    RoomDef {
        key: "wing-wrack",
        name: "The Wrack Line",
        description: "The foot of a stair the water has never quite climbed. A line of weed, cork and swollen book-boards runs along the wall at shoulder height, and everything below it is wet and everything above it is merely damp. A slate in an oak frame hangs by the stair, chalked with figures. The air tastes of salt and old paste, and somewhere below you a great deal of water is deciding something.",
        exits: &[("up", "undertow"), ("east", "wing-pool"), ("south", "wing-catalogue")],
        spawn: None,
        former: &[],
        tint: "#3d6b66",
    },
    RoomDef {
        key: "wing-pool",
        name: "The Reading Pool",
        description: "A reading room with its floor gone soft. The tables stand to their knees in a pool that fills from underneath, and green lamps still hang over them, unlit, each with a bead of water at the bottom of its shade that never falls. Open books lie face down on the water like sleeping gulls. Something small is reading one from below.",
        exits: &[("west", "wing-wrack"), ("east", "wing-sluice"), ("south", "wing-kelp")],
        spawn: Some(("newtling", 2, 120)),
        former: &[],
        tint: "#3f7a78",
    },
    RoomDef {
        key: "wing-sluice",
        name: "The Sluice",
        description: "The wing's drain, and it knows it. A brick channel runs the length of the room with a walkway either side, slick as a tongue, and twice an hour the whole wing goes through it: in from the culvert, grey and cold, and then out again with everything it picked up on the way. What it cannot carry through the bars it leaves against them, so the grate at the far end wears a beard of weed, cork, shelf-tickets and anything a reader put down on a floor downstairs. A brass staff is bolted to the wall, taller than you, with the name of every room in the wing cut into it at the height the water finds that room (`read gauge`). Beyond the grate a culvert goes off downhill into a dark that smells of the town's long digestion. The grate is shut from the other side.",
        exits: &[("west", "wing-pool")],
        spawn: Some(("newtling", 1, 180)),
        former: &[],
        tint: "#4a6f5c",
    },
    RoomDef {
        key: "wing-catalogue",
        // (It was "The Card Catalogue, Awash": the Stacks have a Card Catalogue, and
        // a walk asked for by name left the wing for it.)
        name: "The Swollen Drawers",
        description: "A hall of small drawers, ten thousand of them, every one swollen shut or burst open. The cards have come out and papered the floor in a grey felt a hand deep that moves when you step on it and goes on moving after. A drawer slides out by itself as you pass, drips, and slides back. Things that live in puddles have filed themselves here.",
        exits: &[("north", "wing-wrack"), ("east", "wing-kelp"), ("south", "wing-binder")],
        spawn: Some(("mudskipper", 2, 150)),
        former: &[],
        tint: "#55786e",
    },
    RoomDef {
        key: "wing-kelp",
        name: "The Kelp Stacks",
        description: "Shelving to the ceiling, and kelp has taken the shelves the way ivy takes a wall: brown straps of it hang from every upright, slick and heavy, and lie flat on the floor when the water is out, pointing the way it went. The books are still in there. You can see the spines through the weed, and the weed has learned some of the titles.",
        exits: &[("north", "wing-pool"), ("west", "wing-catalogue"), ("east", "wing-drip"), ("south", "wing-scriptorium")],
        spawn: Some(("hermit", 2, 200)),
        former: &[],
        tint: "#3c6650",
    },
    RoomDef {
        key: "wing-drip",
        name: "The Drip Gallery",
        description: "A long gallery of portraits the damp has finished. Every face has run down to its collar and pooled in the bottom of its frame; what looks out now is the canvas. The ceiling drips into forty years of saucers, each one a different note, and the tune is nearly something. The floor shines. It is never dry here, only less wet.",
        exits: &[("west", "wing-kelp"), ("south", "wing-long")],
        spawn: Some(("mudskipper", 2, 180)),
        former: &[],
        tint: "#4f7480",
    },
    RoomDef {
        key: "wing-binder",
        name: "The Binder's Tidepool",
        description: "The bindery's sink, grown into the room. A stone trough the length of the wall holds a pool the tide leaves behind each time, clear as a lens, with a floor of brass type and bone folders and one perfect anemone the color of binder's cloth. The glue pots have gone to barnacle. Something pink is smiling at you from under the press.",
        exits: &[("north", "wing-catalogue"), ("east", "wing-scriptorium")],
        spawn: Some(("axolotl", 1, 240)),
        former: &[],
        tint: "#5a7f7a",
    },
    RoomDef {
        key: "wing-scriptorium",
        name: "The Newt Scriptorium",
        description: "Rows of slanted desks, each with its inkwell, and in each inkwell a newt. They have been at the manuscripts for years: every page on every desk is covered edge to edge in small wet footprints that are very nearly letters. The stools are slimed. The room smells of ink and pond, and it is hard to say which is which any more.",
        exits: &[("north", "wing-kelp"), ("west", "wing-binder"), ("east", "wing-long"), ("south", "wing-sump")],
        spawn: Some(("newtling", 3, 120)),
        former: &[],
        tint: "#476e62",
    },
    RoomDef {
        key: "wing-long",
        name: "The Long Table",
        description: "One table, forty chairs, laid for a committee that was sitting when the water came. The minute book is open at the head of it, a block of grey pulp. Limpets hold down the agenda. In the middle of the cloth, where the flowers were, something has opened that is not a flower, and the chairs nearest it have been pushed back, from the inside of the room.",
        exits: &[("north", "wing-drip"), ("west", "wing-scriptorium")],
        spawn: Some(("anemone", 2, 300)),
        former: &[],
        tint: "#6a5a78",
    },
    RoomDef {
        key: "wing-sump",
        name: "The Sump",
        description: "The lowest floor anyone admits to. The wing drains to here and no further: a round room, a drowned stair going on down into black water at its center, the walls furred and running. Your breath shows. What comes up the stair at low water has been down there a long time and was a reader once. The way on is past it.",
        exits: &[("north", "wing-scriptorium"), ("east", "wing-vault"), ("south", "wing-court")],
        spawn: Some(("drowned", 2, 240)),
        former: &[],
        tint: "#2f5560",
    },
    RoomDef {
        key: "wing-vault",
        name: "The Barnacle Vault",
        description: "The library's strongroom. The door is a hand thick and rusted open at the width of one person turned sideways; you go in shoulder first, and the cold comes to meet you like a clerk. Three walls are deed boxes, floor to vault, each with its brass plate, and the barnacles have grown over every lock in a white crust that is a second lock and a better one. They click when the water leaves them, all at once, like a room of people putting down their pens. A deposit ledger lies chained to the counter, swollen to the size of a pillow and open where it was left (`read ledger`). The tide comes in here last of the dry rooms and leaves heavy things behind when it goes. Something ribbon-shaped keeps to the back, where the valuable things were, and has not decided about you.",
        exits: &[("west", "wing-sump")],
        spawn: Some(("lamprey", 1, 360)),
        former: &[],
        tint: "#3a4f66",
    },
    RoomDef {
        key: "wing-court",
        name: "The Starfish Court",
        description: "The wing's old light well, floored in a mosaic of the zodiac that the water has rearranged. It is open to nothing now: the well goes up into rock. In the middle of the floor, an arm on each of five signs, lies a starfish the size of a reading room carpet, the orange of a dying coal, breathing through its skin. Behind it a door goes down. It is lying across the door.",
        exits: &[("north", "wing-sump"), ("south", "wing-shelf")],
        spawn: Some(("starfish", 1, 1800)),
        former: &[],
        tint: "#7a5a48",
    },
    RoomDef {
        key: "wing-shelf",
        name: "The Burning Shelf",
        description: "A closet of a room under everything, one shelf cut into the rock at knee height, and on the shelf one book. The stone above it is scorched in the shape of a flame. Water stands in the corners even at the lowest tide, and beads on the walls, and runs; the book alone is dry, grey, cold, and shut. The room smells of wet ash. It has the patience of a thing that is only itself under water.",
        exits: &[("north", "wing-court")],
        spawn: None,
        former: &[],
        tint: "#6e4a3a",
    },
    // C17 (David, 11-25): the Souvenir Shop and its shopkeep (shop.rs).
    RoomDef {
        key: "souvenir-shop",
        name: "The Souvenir Shop",
        description: "A narrow shop under the last lantern of the Row, shelved to the ceiling, every shelf edged with a paper ticket in the same small hand. Nothing here is useful and all of it was somewhere once. Behind the counter the shopkeep is dusting something that is not dusty, and by the door stands a jar. Nothing hunts here.",
        exits: &[("out", "lantern-row")],
        spawn: Some(("shopkeep", 1, 900)),
        former: &[],
        tint: "#8a6a7a",
    },
    // C11 (David, 11-25 and 11-26): the Kept House, where six named creatures board
    // (kept.rs). Nothing spawns here: the house raises its own.
    RoomDef {
        key: "kept-hall",
        name: "The Kept House",
        description: "Up a stoop at the end of the Lane, a tall narrow house with a lamp in every window, and inside it a hall: coat hooks with names under them, a table with a book lying open, a rug with one mended hem, and stairs. It smells of soup and candle and somebody's ironing. Six board here, and a seventh hook is kept for whoever is passing through. Nothing hunts here.",
        exits: &[("out", "lamplighters-lane"), ("parlour", "kept-parlour"), ("kitchen", "kept-kitchen"), ("stairs", "kept-landing")],
        spawn: None,
        former: &[],
        tint: "#a8845c",
    },
    RoomDef {
        key: "kept-parlour",
        name: "The Parlour",
        description: "Two armchairs that do not match, a fire banked for the night, and four clocks on the mantel that agree about nothing. The curtains are drawn at every hour. Whoever sits up here sits up late. Nothing hunts here.",
        exits: &[("hall", "kept-hall")],
        spawn: None,
        former: &[],
        tint: "#8a6a5a",
    },
    RoomDef {
        key: "kept-kitchen",
        name: "The House Kitchen",
        description: "A range that is never quite out, a pot that is never quite empty, a salt box by the door worn smooth at the lid, and a long table scrubbed pale. Something is always a day from being ready. Nothing hunts here.",
        exits: &[("hall", "kept-hall")],
        spawn: None,
        former: &[],
        tint: "#b08a50",
    },
    RoomDef {
        key: "kept-landing",
        name: "The Landing",
        description: "The turn of the stair, wide enough for a sloping desk under the window and a shelf of other people's letters waiting to be copied fair. A sign over the top step has been corrected in a second hand, and the correction corrected in a third. Nothing hunts here.",
        exits: &[("hall", "kept-hall"), ("bedroom", "kept-bedroom"), ("attic", "kept-attic")],
        spawn: None,
        former: &[],
        tint: "#8f8672",
    },
    RoomDef {
        key: "kept-bedroom",
        name: "The Back Bedroom",
        description: "A narrow bed under a quilt made of other quilts, a work basket, and on every surface something waiting its turn: a glove with one finger done, a chair with a splinted leg, a curtain with a button sewn to it for no reason the curtain knows. Nothing hunts here.",
        exits: &[("landing", "kept-landing")],
        spawn: None,
        former: &[],
        tint: "#7f8a7a",
    },
    RoomDef {
        key: "kept-attic",
        name: "The Attic",
        description: "Under the slope of the roof, a skylight propped open with a book, a chair tipped back beneath it, and a chart pinned to the rafters with more pencil on it than print. The east window is a little ahead of the others. Nothing hunts here.",
        exits: &[("landing", "kept-landing")],
        spawn: None,
        former: &[],
        tint: "#5f6a8a",
    },
    // Where a resident is while it is away: no door leads here, and it is on no map.
    RoomDef {
        key: "kept-road",
        name: "The Road",
        description: "A road going on. Whoever is on it is not where you are.",
        exits: &[],
        spawn: None,
        former: &[],
        tint: "#6a6a6a",
    },
    // C19: the Vellum Way (vellum.rs). Nothing spawns, nothing is gathered, and no
    // room of it says where it goes; the rooms are hidden from every sign.
    RoomDef {
        key: "vellum-1",
        name: "The First Skin",
        description: "A passage as thin as a page held edgewise, walled in hide scraped pale. Somebody's accounts were here once; you can see where the figures were, and not what they came to. The way goes on.",
        exits: &[("out", "archive"), ("onward", "vellum-2")],
        spawn: None,
        former: &[],
        tint: "#cdbf9c",
    },
    RoomDef {
        key: "vellum-2",
        name: "The Second Skin",
        description: "Thinner. The hide has been written on and scraped and written on, and the older hand shows through the newer like a vein. Neither can be read. The way goes on.",
        exits: &[("out", "vellum-1"), ("onward", "vellum-3")],
        spawn: None,
        former: &[],
        tint: "#c9bb98",
    },
    RoomDef {
        key: "vellum-3",
        name: "The Third Skin",
        description: "The walls give a little when you touch them, and come back. A prayer was scraped off this one to make room for a recipe, and the recipe scraped off to make room for nothing. The way goes on.",
        exits: &[("out", "vellum-2"), ("onward", "vellum-4")],
        spawn: None,
        former: &[],
        tint: "#c5b794",
    },
    RoomDef {
        key: "vellum-4",
        name: "The Fourth Skin",
        description: "There is a hole here the size of a thumb where the scraper went through, and somebody has written carefully around it, twice, a hundred years apart. The way goes on.",
        exits: &[("out", "vellum-3"), ("onward", "vellum-5")],
        spawn: None,
        former: &[],
        tint: "#c1b390",
    },
    RoomDef {
        key: "vellum-5",
        name: "The Fifth Skin",
        description: "Half way, or it may be. The hide here is ruled for music and holds a list of debts, and under the debts a face, drawn once and not finished. The way goes on.",
        exits: &[("out", "vellum-4"), ("onward", "vellum-6")],
        spawn: None,
        former: &[],
        tint: "#bdaf8c",
    },
    RoomDef {
        key: "vellum-6",
        name: "The Sixth Skin",
        description: "You have to turn your shoulders to pass. What was written here last was written small, to save the skin, and has been scraped off all the same. The way goes on.",
        exits: &[("out", "vellum-5"), ("onward", "vellum-7")],
        spawn: None,
        former: &[],
        tint: "#b9ab88",
    },
    RoomDef {
        key: "vellum-7",
        name: "The Seventh Skin",
        description: "Light comes through the walls from no side in particular. Held up to it, this skin has been five things, and the first of them is the plainest: a name, and a date, and nothing after. The way goes on.",
        exits: &[("out", "vellum-6"), ("onward", "vellum-8")],
        spawn: None,
        former: &[],
        tint: "#b5a784",
    },
    RoomDef {
        key: "vellum-8",
        name: "The Eighth Skin",
        description: "The hide is worn to the color of the light behind it. Whoever scraped this one last did not write on it again, and whoever comes next will not need to scrape. The way goes on.",
        exits: &[("out", "vellum-7"), ("onward", "vellum-9")],
        spawn: None,
        former: &[],
        tint: "#b1a380",
    },
    RoomDef {
        key: "vellum-9",
        name: "The Ninth Skin",
        description: "So thin that your own shadow shows on the far side of it. There is no writing left to make out, only where the pen pressed. The way goes on, a little further.",
        exits: &[("out", "vellum-8"), ("onward", "vellum-end")],
        spawn: None,
        former: &[],
        tint: "#ada07c",
    },
    RoomDef {
        key: "vellum-end",
        name: "The Flyleaf",
        description: "The last skin is blank and always was: the leaf a binder leaves at the back for whatever the book did not say. It is wide enough here to stand beside somebody. Nothing hunts here.",
        exits: &[("out", "vellum-9")],
        spawn: None,
        former: &[],
        tint: "#e0d6b8",
    },
    // C5: the Lees, off the Midden, there from 28 to 31 December and no other day
    // (almanac.rs opens and shuts both doors: shut, it has none, and is on no map).
    RoomDef {
        key: "lees",
        name: "The Lees",
        description: "A cellar under the Midden that is only here when the year is nearly drunk: one great cask on its side, its tap left open, and what is left of every month standing a finger deep in the bottom of it. Twelve chalk marks on the stave, eleven struck through. Nothing hunts here.",
        exits: &[],
        spawn: None,
        former: &[],
        tint: "#7a4a5a",
    },
    // (Last in the list, so the rooms seeded before it are seeded as they were.)
    // D177 c (David, 12-20: "d177:d"): past the top door there was nothing between
    // 500 and the Purse Room at 900. A second fight of the keeper's class, and the
    // wall a name can spend a high level on (`inscribe`, `ladder.rs`).
    RoomDef {
        key: "tally-deep",
        name: "The Uncounted Deep",
        description: "The rope goes on down past the pit, into a shaft where the tally marks do not stop: they cover the walls to the height of a reach and then go on higher, cut by something that stood on its own count. The Tallier is still at it. One wall is kept clear, and names are cut there: `inscribe` cuts yours, for the best memory you hold.",
        exits: &[("up", "oubliette")],
        spawn: Some(("tallier", 1, 300)),
        former: &[],
        tint: "#23232c",
    },
];

/// How leaving reads: "You go east." for a compass word, "You go back.", and "You
/// take the orrery." for a door with a name of its own ("You go orrery." was wrong).
pub fn went(exit: &str) -> String {
    match exit {
        "north" | "south" | "east" | "west" | "up" | "down" | "back" | "in" | "out" | "over"
        | "under" | "through" | "across" | "along" | "on" => {
            format!("You go {exit}.")
        }
        // R54: "You take the abstain." read wrong; a door word that is not plainly a
        // thing is taken as a door.
        e if !door_noun(e) => format!("You take the {exit} door."),
        _ => format!("You take the {exit}."),
    }
}

/// Whether an exit word reads as a thing you can take (a stair, a nook, a kiln): by
/// suffix and a short list; anything else is "the {word} door".
fn door_noun(word: &str) -> bool {
    const NOUNS: &[&str] = &[
        "stair",
        "stairs",
        "stile",
        "gate",
        "door",
        "arch",
        "hatch",
        "ladder",
        "tunnel",
        "passage",
        "path",
        "trail",
        "bridge",
        "nook",
        "alcove",
        "annex",
        "kiln",
        "cellar",
        "attic",
        "well",
        "wicket",
        "bog",
        "lookout",
        "hush",
        "escapement",
        "exergue",
        "names",
        "dive",
        "surface",
        "landing",
        "lane",
        "walk",
        "row",
        "hall",
        "hole",
        "gap",
        "crack",
        "vent",
        "chute",
        "slide",
        "steps",
        "step",
        "ramp",
        "lift",
        "shaft",
        "sewer",
        "drain",
        "pipe",
        "window",
        "mirror",
        "pool",
        "moonpool",
        "mossbed",
        "bramble",
        "hedge",
        "orchard",
        "meadow",
        "garden",
        "link",
        "somewhere",
        "escape",
        "teapot",
        "cloak",
        "sleeve",
        "closet",
        "nest",
        "burrow",
        "den",
        "lair",
        "orrery",
        "cistern",
        "oubliette",
        "vault",
        "crypt",
        "gallery",
        "tower",
        "cave",
    ];
    NOUNS.contains(&word)
        || word.ends_with("way")
        || word.ends_with("walk")
        || word.ends_with("room")
        || word.ends_with("stair")
        || word.ends_with("door")
        || word.ends_with("gate")
        || word.ends_with("path")
        || word.ends_with("hole")
        || word.ends_with("bed")
        || word.ends_with("pool")
}

/// The room entity with this key.
/// Where a kind lives: the seed rooms whose spawn is that kind, by name. Hybrids and
/// wanderers live nowhere in particular.
pub fn homes_of(kind: &str) -> Vec<&'static str> {
    // R206: a room's second kind is a home too, and the nearer one (the Archive's
    // bookworm, the Cistern's silverfish), so it is said first.
    ROOMS
        .iter()
        .filter(|r| {
            super::combat::ALSO
                .iter()
                .any(|(room, k, _)| *room == r.key && *k == kind)
        })
        .chain(
            ROOMS
                .iter()
                .filter(|r| r.spawn.is_some_and(|(k, _, _)| k == kind)),
        )
        .map(|r| r.name)
        .collect()
}

/// Every kind that has a home, with its rooms: `{kind, rooms}`.
pub fn homes() -> Vec<serde_json::Value> {
    let mut kinds: Vec<&str> = ROOMS
        .iter()
        .filter_map(|r| r.spawn.map(|(k, _, _)| k))
        .collect();
    kinds.sort();
    kinds.dedup();
    kinds
        .into_iter()
        .map(|k| serde_json::json!({"kind": k, "rooms": homes_of(k)}))
        .collect()
}

pub fn room_by_key(world: &World, key: &str) -> Option<EntityId> {
    world
        .store
        .of_kind("room")
        .find(|e| plain_str(world, e.id, ROOM, "key") == Some(key))
        .map(|e| e.id)
}

/// The arrival room.
pub fn arrival(world: &World) -> Option<EntityId> {
    room_by_key(world, ARRIVAL)
}

/// Whether newcomers are shared between the two doors: they are, unless
/// `FOXING_SECOND_DOOR` is `0`, `false` or `off` (David's word, 11-13: "switch is on
/// by default"). With it off, every new name wakes at the Threshold, and the Postern
/// is a room like another that a name may make its home.
fn second_door_open() -> bool {
    // The tests log in two and three names and walk them from the Threshold, as
    // they did before there was a second door: under test the door is shut unless
    // the test opens it.
    #[cfg(test)]
    {
        SECOND_DOOR.with(|c| c.get()).unwrap_or(false)
    }
    #[cfg(not(test))]
    {
        !crate::env::var("FOXING_SECOND_DOOR")
            .is_some_and(|v| matches!(v.trim(), "0" | "false" | "off"))
    }
}

#[cfg(test)]
thread_local! {
    /// A test's own switch, so one test's open door is not another's.
    pub(crate) static SECOND_DOOR: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// The doors of the world that stand, the Threshold first.
pub fn doors(world: &World) -> Vec<EntityId> {
    [ARRIVAL, POSTERN]
        .iter()
        .filter_map(|k| room_by_key(world, k))
        .collect()
}

/// C11: where a name wakes. One it has made its home, while that door stands; else,
/// for a newcomer, the door with fewer names in it when the second door is open (the
/// Threshold at a tie), and the Threshold when it is not. If a door is gone, every
/// name wakes at the other: the world has no single room it cannot do without.
pub fn landing(world: &World, citizen: Option<EntityId>) -> Option<EntityId> {
    let doors = doors(world);
    if let Some(home) = citizen
        .and_then(|c| plain_str(world, c, super::CITIZEN, "home"))
        .and_then(|k| room_by_key(world, k))
        .filter(|r| doors.contains(r))
    {
        return Some(home);
    }
    if citizen.is_none() && second_door_open() && doors.len() > 1 {
        let crowd = |r: EntityId| {
            world
                .store
                .children(r)
                .filter(|e| e.kind == "citizen" && super::presence::is_here(world, e.id))
                .count()
        };
        return doors.iter().copied().min_by_key(|r| crowd(*r));
    }
    doors.first().copied()
}

/// Build every room the log does not have, and the exits once all rooms exist. A room
/// from an older log that has a name but no key is claimed by name.
pub fn ensure_rooms(world: &mut World) -> Result<(), String> {
    ensure_rooms_but(world, LATE)
}

/// Rooms made after everything else of a first boot is made (D177 c): a room added
/// to a world's seed takes an entity's number, and a number taken ahead of the
/// creatures moves every one of them along, and with them what each was dealt.
pub const LATE: &[&str] = &["tally-deep"];

/// The late rooms, and their doors: the last thing a boot does.
pub fn ensure_late_rooms(world: &mut World) -> Result<(), String> {
    // The suite's worlds were dealt their luck before these rooms were (what a
    // creature wants and keeps turns on the count of what was made before it and
    // after): a test that wants them asks for them.
    #[cfg(test)]
    if !LATE_IN_TESTS.with(|c| c.get()) {
        return Ok(());
    }
    ensure_rooms_but(world, &[])
}

#[cfg(test)]
thread_local! {
    pub static LATE_IN_TESTS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn ensure_rooms_but(world: &mut World, not_yet: &[&str]) -> Result<(), String> {
    let mut ids: BTreeMap<&str, EntityId> = BTreeMap::new();
    let wait =
        |world: &World, key: &str| not_yet.contains(&key) && room_by_key(world, key).is_none();
    for def in ROOMS {
        if wait(world, def.key) {
            continue;
        }
        let existing = room_by_key(world, def.key)
            .or_else(|| def.former.iter().find_map(|k| room_by_key(world, k)))
            .or_else(|| {
                world
                    .store
                    .of_kind("room")
                    .find(|e| {
                        plain_str(world, e.id, ROOM, "key").is_none()
                            && plain_str(world, e.id, ROOM, "name") == Some(def.name)
                    })
                    .map(|e| e.id)
            });
        let id = match existing {
            Some(id) if plain_str(world, id, ROOM, "key") == Some(def.key) => {
                // The world's own words follow the code: a seeded room's text and
                // name are the def's (the Tally Room's new sentence would otherwise
                // never reach the box).
                if plain_str(world, id, ROOM, "description") != Some(def.description)
                    || plain_str(world, id, ROOM, "name") != Some(def.name)
                {
                    let mut changes = BTreeMap::new();
                    changes.insert("description".into(), Field::Plain(json!(def.description)));
                    changes.insert("name".into(), Field::Plain(json!(def.name)));
                    let fields = super::building::merged(world, id, changes);
                    world
                        .record(
                            Actor::Driver,
                            StoreEvent::ComponentSet {
                                id,
                                component: ROOM.into(),
                                fields,
                            },
                        )
                        .map_err(|e| e.to_string())?;
                }
                id
            }
            Some(id) => {
                world
                    .record(
                        Actor::Driver,
                        StoreEvent::ComponentSet {
                            id,
                            component: ROOM.into(),
                            fields: room_fields(def),
                        },
                    )
                    .map_err(|e| e.to_string())?;
                id
            }
            None => {
                let id = world.store.allocate_id();
                world
                    .record(
                        Actor::Driver,
                        StoreEvent::EntityCreated {
                            id,
                            kind: "room".into(),
                            owner: None,
                            parent: None,
                            scopes: vec![],
                        },
                    )
                    .map_err(|e| e.to_string())?;
                world
                    .record(
                        Actor::Driver,
                        StoreEvent::ComponentSet {
                            id,
                            component: ROOM.into(),
                            fields: room_fields(def),
                        },
                    )
                    .map_err(|e| e.to_string())?;
                id
            }
        };
        ids.insert(def.key, id);
    }
    for def in ROOMS {
        let Some(&id) = ids.get(def.key) else {
            continue;
        };
        // The seed exits this room lacks, added to whatever it has (a dug exit stays).
        // Exits that are there already are left alone, except a seed exit the seed no
        // longer has: an exit from a seed room to another seed room that the definition
        // does not name is a leftover of an earlier map, and is dropped. (Lantern Row
        // kept an east to the Threshold beside the south for four days.) Dug exits lead
        // to dug rooms and are never touched.
        let mut exits: serde_json::Map<String, Value> = match world
            .store
            .entity(id)
            .and_then(|e| e.components.get(EXITS))
            .and_then(|c| c.fields.get("exits"))
        {
            Some(Field::Plain(Value::Object(m))) => m.clone(),
            _ => serde_json::Map::new(),
        };
        let mut missing = false;
        let seed_ids: std::collections::HashSet<u64> = ids.values().map(|i| i.0).collect();
        let stale: Vec<String> = exits
            .iter()
            .filter(|(name, to)| {
                // Only the seed's own compass words: an exit someone named by hand,
                // wherever it leads, is theirs.
                const COMPASS: &[&str] = &["north", "south", "east", "west", "up", "down"];
                // (And the Postern's first door to the lane, `in`: a word the gate's
                // grammar drops, so `travel in` written in a message had no argument.)
                // L1 (11-21): and the named doors the reordering took away.
                const RETIRED: &[(&str, &str)] = &[
                    ("clocktower", "escapement"),
                    ("clocktower", "down"),
                    ("escapement-stair", "escapement"),
                    ("division-lobby", "door"),
                    ("lost-steps", "out"),
                ];
                (COMPASS.contains(&name.as_str())
                    || (def.key == POSTERN && name.as_str() == "in")
                    || RETIRED.contains(&(def.key, name.as_str()))
                    // C19: the Way's doors were `on` for an hour; the gate drops the word.
                    || (def.key.starts_with("vellum-") && name.as_str() == "on"))
                    && to.as_u64().is_some_and(|t| seed_ids.contains(&t))
                    && !def.exits.iter().any(|(n, _)| n == name)
            })
            .map(|(name, _)| name.clone())
            .collect();
        for name in stale {
            world.notice(format!(
                "Room **{}** lost its exit `{name}`: the seed no longer has it.",
                def.key
            ));
            exits.remove(&name);
            missing = true;
        }
        for (name, key) in def.exits {
            // (A door to a room that is not made yet waits for it.)
            if !ids.contains_key(key) {
                continue;
            }
            match exits.get(*name).and_then(Value::as_u64) {
                None => {
                    exits.insert(name.to_string(), json!(ids[key].0));
                    missing = true;
                }
                // A seed exit the seed has re-pointed at another seed room follows
                // the seed (the Division Lobby's door, which led to the Court and
                // from 11-20 leads to the Hall before it). A named door only: a
                // compass exit that leads somewhere else is left, and the operator
                // told, as before. One that leads to a dug room is somebody's.
                Some(to)
                    if to != ids[key].0
                        && seed_ids.contains(&to)
                        && (!["north", "south", "east", "west", "up", "down"].contains(name)
                            // L1 (11-21): the Orchard's `up` is the Escapement now.
                            || (def.key == "orchard" && *name == "up")
                            // D56: the Watch-fire stands between these two.
                            || (def.key == "shallows" && *name == "east")
                            || (def.key == "ossuary" && *name == "west")) =>
                {
                    exits.insert(name.to_string(), json!(ids[key].0));
                    missing = true;
                }
                Some(to) if to != ids[key].0 => world.notice(format!(
                    "Room **{}** has exit `{name}` leading to entity {to}, not seed room `{key}`; \
                     the seed exit was not added.",
                    def.key
                )),
                Some(_) => {}
            }
        }
        if missing {
            let mut fields = BTreeMap::new();
            fields.insert("exits".into(), Field::Plain(Value::Object(exits)));
            world
                .record(
                    Actor::Driver,
                    StoreEvent::ComponentSet {
                        id,
                        component: EXITS.into(),
                        fields,
                    },
                )
                .map_err(|e| e.to_string())?;
        }
        let has_sprite = world
            .store
            .entity(id)
            .is_some_and(|e| e.components.contains_key(super::SPRITE))
            && !super::sprite_is_old(world, id);
        if !has_sprite {
            world
                .record(
                    Actor::Driver,
                    StoreEvent::ComponentSet {
                        id,
                        component: super::SPRITE.into(),
                        fields: super::sprite_fields("#", def.tint, def.key),
                    },
                )
                .map_err(|e| e.to_string())?;
        }
        let has_spawn = world
            .store
            .entity(id)
            .is_some_and(|e| e.components.contains_key(SPAWN));
        // D122 a (David, 12-08): "each deeper room refills fast enough that its
        // table pays more than the room before it". By the tables as they stood the
        // Shallows could pay 3,600 XP an hour, the Undertow 1,200, the Ossuary
        // 2,400, the Gallery 2,160 and the Oubliette 2,400: no door past the first
        // paid as much as the first (Watch 53 measured 26 a minute against 12).
        // Now 3,600, 4,320, 4,800, 5,400 and 6,000. A world already standing is
        // moved once, and only where its table is still the one it was born with.
        if let (true, Some((_, was, now))) =
            (has_spawn, DEEPER.iter().find(|(k, _, _)| *k == def.key))
        {
            let count = super::plain_num(world, id, SPAWN, "count");
            let every = super::plain_num(world, id, SPAWN, "respawn_seconds");
            if count == Some(was.0 as f64) && every == Some(was.1 as f64) {
                let mut fields = BTreeMap::new();
                fields.insert("count".into(), Field::Plain(json!(now.0)));
                fields.insert("respawn_seconds".into(), Field::Plain(json!(now.1)));
                super::merge_fields(world, Actor::Driver, id, SPAWN, fields)
                    .map_err(|e| e.to_string())?;
            }
        }
        if let (Some((creature, count, respawn)), false) = (def.spawn, has_spawn) {
            let mut fields = BTreeMap::new();
            fields.insert("creature".into(), Field::Plain(json!(creature)));
            fields.insert("count".into(), Field::Plain(json!(count)));
            fields.insert("respawn_seconds".into(), Field::Plain(json!(respawn)));
            fields.insert("next_at".into(), Field::Plain(json!(0)));
            world
                .record(
                    Actor::Driver,
                    StoreEvent::ComponentSet {
                        id,
                        component: SPAWN.into(),
                        fields,
                    },
                )
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn room_fields(def: &RoomDef) -> BTreeMap<String, Field> {
    let mut fields = BTreeMap::new();
    fields.insert("key".into(), Field::Plain(json!(def.key)));
    fields.insert("name".into(), Field::Plain(json!(def.name)));
    fields.insert("description".into(), Field::Plain(json!(def.description)));
    fields
}

/// The exits of a room: name to room id.
/// A door put in a room, or taken out of it (C5: the Lees' door off the Midden is
/// there four days of the year). Whether anything changed.
pub fn set_door(
    world: &mut World,
    room: EntityId,
    name: &str,
    to: Option<EntityId>,
) -> Result<bool, String> {
    let mut exits = exits_of(world, room);
    if exits.get(name).copied() == to {
        return Ok(false);
    }
    match to {
        Some(t) => exits.insert(name.to_string(), t),
        None => exits.remove(name),
    };
    let map: serde_json::Map<String, Value> =
        exits.into_iter().map(|(k, v)| (k, json!(v.0))).collect();
    let mut fields = BTreeMap::new();
    fields.insert("exits".into(), Field::Plain(Value::Object(map)));
    world
        .record(
            Actor::Driver,
            StoreEvent::ComponentSet {
                id: room,
                component: EXITS.into(),
                fields,
            },
        )
        .map_err(|e| e.to_string())?;
    Ok(true)
}

pub fn exits_of(world: &World, room: EntityId) -> BTreeMap<String, EntityId> {
    let Some(Field::Plain(Value::Object(m))) = world
        .store
        .entity(room)
        .and_then(|e| e.components.get(EXITS))
        .and_then(|c| c.fields.get("exits"))
    else {
        return BTreeMap::new();
    };
    m.iter()
        .filter_map(|(k, v)| v.as_u64().map(|id| (k.clone(), EntityId(id))))
        .collect()
}

/// The room a citizen stands in.
pub fn room_of(world: &World, citizen: EntityId) -> Option<EntityId> {
    world.store.entity(citizen).and_then(|e| e.parent)
}

/// The query behind `look`: the room's name, description and exits, and what is here.
pub fn look_query(room: EntityId) -> Value {
    json!({
        "root": {"entity": room.0},
        "select": {ROOM: ["key", "name", "description", "memory", "dug_with", "kept", "bound"], EXITS: "*"},
        "relations": {
            "contents": {
                "kinds": ["citizen", "creature"],
                "select": {super::CITIZEN: ["name"], super::CREATURE: ["name", "hp", "max_hp", "attack", "parents", "born_of", "mutation"], super::mind::MIND: ["name", "tier"]}
            }
        }
    })
}

/// Describe a room as `actor` sees it. Runs the observation query and renders prose
/// from the structure, which is the text client's job: the driver sends components,
/// the client makes sentences.
/// Ten minutes out of a room, and the room's say on return is a homecoming.
pub const AWAY_MS: i64 = 10 * 60 * 1000;

/// For this long after a room's page was given, `look` there is said short, where
/// the look is the next thing its name does (anything else in between and the
/// page may have changed: a room described, a lamp stood in it).
pub const PAGED_MS: i64 = 3 * 60 * 1000;

/// The name did something other than look: its next `look` has the page.
pub fn page_stale(world: &mut World, actor: &str) {
    let Some(f) = super::find_citizen(world, actor) else {
        return;
    };
    if super::plain_num(world, f.citizen, super::CITIZEN, "paged_at").is_some_and(|t| t > 0.0) {
        let mut gone = BTreeMap::new();
        gone.insert("paged_at".into(), Field::Plain(json!(0)));
        let _ = super::set_citizen_fields(world, actor, f.citizen, gone);
    }
}

/// A line of the room's own for who stands in it, said on arrival: a stranger it
/// has not had before, a keeper (its digger, or a hand that remembered into it),
/// the Docent on its round (said to whoever is there). The owner's `greet` is the
/// owner's; this is the room's.
pub fn reaction(
    world: &World,
    actor: &str,
    room: EntityId,
    first_time: bool,
    away: bool,
) -> Option<String> {
    let name = plain_str(world, room, ROOM, "name")?.to_string();
    let owner = world.store.entity(room).and_then(|e| e.owner.clone());
    let seed = (room.0 as usize).wrapping_mul(2654435761) ^ actor.len();
    // The room's own say to its digger or a keeper is for a homecoming, not every
    // step through the door: after ten minutes away, or the first time.
    if !first_time && !away {
        return None;
    }
    if owner.as_deref() == Some(actor) {
        // R250 (with R190, the resident's first ask and the builder's: "a room of
        // your own saying what your absence did, which `mine` does well and the
        // room does not"). A digger come home after an absence is told how the room
        // stands, when it falls a rung and what it wants, by the room; the three
        // lines that said it "has kept the shape you gave it" said so of a room at
        // a tenth of itself.
        if away && !first_time {
            if let Some(stands) = super::tomorrow::room_stands(world, room) {
                // (Watch 72, three of four: "It had faded to 93% while nobody stood
                // in it" and, in the same paragraph, "with 100% of itself left". The
                // coming home is what made it whole, and the line says that; and
                // `mine` had nothing more of this room, so it is offered for the
                // others.)
                let stands = stands.replace(
                    ", with 100% of itself left",
                    ", and whole again now that you stand in it",
                );
                return Some(format!(
                    "{name} is yours, and this is how it kept while you were gone: it {stands}. (`mine` lists every room of yours this way.)"
                ));
            }
        }
        return Some(match seed % 3 {
            0 => format!(
                "{name} is yours; it brightens a little, as a dug room does for its digger."
            ),
            1 => {
                format!("{name} knows the hand that opened it. It has kept the shape you gave it.")
            }
            _ => format!("{name} settles around you. It was yours before it was anything."),
        });
    }
    let kept_by_you = super::building::kept_by(world, room)
        .iter()
        .any(|k| k == actor);
    if kept_by_you {
        return Some(format!("{name} knows your hand: some of what keeps it is yours, and it holds the door a little wider for you."));
    }
    if first_time {
        let dug = owner.is_some();
        return Some(match (dug, seed % 10) {
            (true, n) if n % 2 == 0 => format!("{name} has not had you in it before; it was dug by {}, and it looks you over the way a borrowed room does.", owner.unwrap_or_default()),
            (true, _) => format!("{name} was {}'s before it was anyone's, and it has not decided about you.", owner.unwrap_or_default()),
            (false, 0) => format!("{name} has not had you in it before; it notes you the way a shelf notes a book."),
            (false, 1) => format!("You are new to {name}, and it is new to you; the stone takes a moment to settle."),
            (false, 2) => format!("{name} does not know you yet. It will, if you come back."),
            (false, 3) => format!("Nothing in {name} has your shape yet; the room looks you over, and keeps the look."),
            (false, 4) => format!("{name} had not expected you. Rooms expect very little; it is their one virtue."),
            (false, 5) => format!("{name} makes a space for you the size of you, and no larger."),
            (false, 6) => format!("Your first step into {name} is the one it will remember; the rest it files."),
            (false, 7) => format!("{name} takes you in without a word. It has had words before, and kept none of them."),
            (false, 8) => format!("A stranger in {name}: the air moves once, and then goes on as it was."),
            (false, _) => format!("{name} counts you. It is not sure what it is counting toward."),
        });
    }
    None
}

/// The room's line for the Docent coming through, said to whoever stands there.
pub fn docent_came(world: &mut World, room: EntityId) {
    let Some(name) = plain_str(world, room, ROOM, "name").map(str::to_string) else {
        return;
    };
    let here: Vec<String> = world
        .store
        .children(room)
        .filter(|e| e.kind == "citizen")
        .filter_map(|e| plain_str(world, e.id, super::CITIZEN, "name").map(str::to_string))
        .collect();
    if here.is_empty() {
        return;
    }
    let line = match room.0 % 3 {
        0 => format!("{name} settles as the Docent comes through; the dust lies down for it."),
        1 => format!(
            "{name} straightens for the Docent, the way a room does for the one who keeps it."
        ),
        _ => format!(
            "Something in {name} is quieter with the Docent in it; the room knows its reader."
        ),
    };
    for who in here {
        super::combat::narrate(world, &who, line.clone());
    }
}

pub fn describe(
    world: &mut World,
    actor: &str,
    ctx: &foxing_registry::CallContext,
    room: EntityId,
) -> Result<Outcome, foxing_registry::CommandError> {
    describe_as(world, actor, ctx, room, false)
}

/// One row of a room's Here list: as listed, in full, its kind, its name.
type HereRow = (String, String, String, Option<String>);

thread_local! {
    /// D111 a: the rows of the Here list as last described, each with its figures:
    /// `(as listed, in full, kind, name)`. `look <creature>` reads them.
    static HERE_ROWS: std::cell::RefCell<Vec<HereRow>> =
        const { std::cell::RefCell::new(Vec::new()) };
    /// P4: set while `travel` says the room it has walked into for the first time
    /// this hour: the page is said in its three parts, and `look` has the rest.
    static ARRIVING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The room as `look` says it, or short (D25 a): the name, the exits, who and what
/// is here, what hunts. `travel` says a room short when you stood in it within the
/// hour (a walker on the back-trail read the Fogbank's page three times); `look`
/// always has the page.
pub fn describe_as(
    world: &mut World,
    actor: &str,
    ctx: &foxing_registry::CallContext,
    room: EntityId,
    brief: bool,
) -> Result<Outcome, foxing_registry::CommandError> {
    // P4 (David, 12-08): arriving by a door, a room is said in three parts: what it
    // is (its name and a sentence), what it means for you now (one paragraph: what
    // hunts and whether it hunts you, the fight sized up, the hour, your light, your
    // hurts), and what is here and the ways off. The stretches the page folds away
    // ("more of the room") are left to `look`, which has the whole page as before.
    // "Long paragraphs", "rule text piles up", "a line buried in a long room
    // paragraph" and, at the gate, "replies are long": four Watches' Clarity reasons.
    let arriving = !brief && ARRIVING.with(|a| a.get());
    let short = brief || arriving;
    // What this room means for the one looking, just now: gathered as the page is
    // made, and set down as one paragraph after the room's first sentence.
    let mut now: Vec<String> = Vec::new();
    // (Watch 183, a phone: "You go west. The Bog of Second Thoughts." and nothing
    // more; thirty seconds on it took 8 hit points and a buckler, "never told
    // before": the warning is in the room's description, which a short arrival
    // does not say.) A room that takes from whoever stands in it says so first.
    if plain_str(world, room, ROOM, "key") == Some(super::trail::BOG) {
        now.push(format!(
            "THE BOG TAKES WHOEVER LINGERS: after about {} seconds standing here it costs you a fifth of your hit points and may keep one thing you carry (it lies on the tussocks after). Cross; do not stand.",
            super::trail::BOG_SECONDS
        ));
    }
    // Standing here is remembering it: the mini-map is what you have seen.
    super::atlas::mark_seen(world, actor, room)?;
    // D30: and standing with a giver is having its word.
    super::errand::hear_here(world, room, actor)?;
    super::asks::hear_here(world, room, actor)?;
    let obs = super::observe_as(world, ctx, look_query(room))?;
    let root = &obs.observation.root;
    let name = root["components"][ROOM]["name"]
        .as_str()
        .unwrap_or("?")
        .to_string();
    // A dug room's description is as remembered: whole, dimmed, or faded.
    let memory = root["components"][ROOM]["memory"].as_f64();
    // A lamp standing here lights the words: the description reads whole however
    // faded the room; the memory itself fades as it would.
    let lit = super::craft::fixture_of(world, room, "lamp").is_some();
    let desc = super::building::remembered_description(
        root["components"][ROOM]["description"]
            .as_str()
            .unwrap_or(""),
        if lit { None } else { memory },
    );
    let desc = if desc.ends_with(['.', '!', '?', '"', '”', ')']) || desc.is_empty() {
        desc
    } else {
        format!("{desc}.")
    };
    let desc_says_nothing_hunts = root["components"][ROOM]["description"]
        .as_str()
        .is_some_and(|d| d.contains("Nothing hunts here"));
    let dug_by = root["owner"].as_str().map(str::to_string);
    // R85: one order whatever the store hands back: the compass first, in its own
    // order, then the dug doors by name.
    let mut exits: Vec<String> = root["components"][EXITS]["exits"]
        .as_object()
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default();
    exits.sort_by_key(|e| {
        let compass = COMPASS.iter().position(|c| c == e);
        (compass.is_none(), compass.unwrap_or(0), e.clone())
    });
    let here = root["relations"]["contents"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let (others, remembered) = super::presence::split(world, room, actor);
    let creatures: Vec<Value> = here
        .iter()
        .filter(|n| n["kind"] == "creature")
        .map(|n| {
            let c = &n["components"][super::CREATURE];
            let id = EntityId(n["id"].as_u64().unwrap_or(0));
            let mut v = json!({"id": n["id"], "name": c["name"], "hp": c["hp"], "max_hp": c["max_hp"], "attack": c["attack"]});
            if c["parents"].is_array() {
                v["parents"] = c["parents"].clone();
                v["born_of"] = c["born_of"].clone();
                v["mutation"] = c["mutation"].clone();
            }
            // One that has only ever kept what a fall gave it has a window and
            // no mind yet: `look` said it held nothing.
            if n["components"][super::mind::MIND].is_object()
                || super::mind::window_of(world, id).is_some()
            {
                v["mind"] = super::mind::summary(world, id);
            }
            v
        })
        .collect();
    let regards: Vec<String> = creatures
        .iter()
        .filter_map(|c| c["id"].as_u64())
        .filter_map(|id| super::mind::regard(world, EntityId(id), actor))
        .collect();
    // A digger's text starts with a capital however it was typed ("an ice fortress
    // with a bit of an aroma." read as a slip of the world's).
    let desc = {
        let mut c = desc.chars();
        match c.next() {
            Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
            None => String::new(),
        }
    };
    if desc_says_nothing_hunts {
        now.push("Nothing hunts here.".to_string());
    }
    // (Watches 113 and 114, a phone: a room of hollows stood empty and "nothing says
    // when a room fills"; the time was in `attack`'s refusal alone, a line a thumb
    // has no button for with nothing to strike.) An empty room that refills says
    // when, where what the room means for you now is said.
    if creatures.is_empty() {
        if let Some(ms) = world
            .jobs
            .pending()
            .filter(|j| j.kind == super::combat::JOB_RESPAWN && j.payload["room"] == room.0)
            .map(|j| j.due.0 - world.now().0)
            .min()
        {
            now.push(format!(
                "Nothing to fight here just now: something drifts in within about {}.{}",
                super::combat::human(ms.max(5_000)),
                super::hunter::nearest_said(world, actor).unwrap_or_default()
            ));
        }
    }
    // L1i: where something stands that can be fought, what the name has at work
    // that the grid can feel, in one line.
    if !creatures.is_empty() && super::grid::on() && super::combat::heavy_rolls() {
        if let Some(said) = super::find_citizen(world, actor)
            .and_then(|f| super::places::grid_said(world, f.citizen, false))
        {
            now.push(said);
        }
    }
    let mut text = if brief {
        // R173: short, a room says what has gone and what has come since.
        match super::find_citizen(world, actor)
            .and_then(|f| super::atlas::changed_since(world, f.citizen, room))
        {
            Some(changed) => {
                format!("{name}, not as you left it: {changed} (`look` has the page).")
            }
            None => format!("{name}, as you left it (`look` has the page)."),
        }
    } else {
        // The page keeps the name and a sentence showing and folds the rest of the
        // room's telling ("more of the room"); a room that says nothing hunts in it
        // says so outside the fold.
        let (first, rest) = super::called::first_sentence(&desc);
        let safe = " Nothing hunts here.";
        if arriving {
            format!("{name}. {first}")
        } else {
            format!(
                "{name}. {first}{}{}",
                super::called::FOLD,
                rest.replacen(safe, "", 1)
            )
        }
    };
    // Short, the stretches between the kept parts are written and then dropped: the
    // text is cut back to where each began. Whole, each stretch is a fold.
    let cut_a = if short {
        text.len()
    } else {
        text.find(super::called::FOLD).unwrap_or(text.len())
    };
    // H9: a district's door says so, once a session. H11: a hub says it has a post.
    {
        let key = plain_str(world, room, ROOM, "key")
            .unwrap_or("")
            .to_string();
        // (P4: not while arriving, when this stretch is left to `look`: said once a
        // session, it would be spent unsaid.)
        if let Some(d) = district_of(world, room)
            .filter(|d| d.entry == key && !d.blurb.is_empty())
            .filter(|_| !arriving)
        {
            if let Some(f) = super::find_citizen(world, actor) {
                if super::combat::first_this_session(
                    world,
                    actor,
                    f.citizen,
                    &format!("edge_{}", d.entry.replace('-', "_")),
                ) {
                    let n = district_size(d);
                    let mut name = d.name.to_string();
                    if let Some(c) = name.get_mut(0..1) {
                        c.make_ascii_uppercase();
                    }
                    text.push_str(&format!(
                        " {name} begin{} here{}: {}.",
                        if d.name.ends_with('s') { "" } else { "s" },
                        if d.entry == MUDROOM {
                            String::new()
                        } else {
                            format!(" ({n} room{})", if n == 1 { "" } else { "s" })
                        },
                        d.blurb
                    ));
                }
            }
        }
        if HUBS.contains(&key.as_str()) {
            text.push_str(" A signpost stands here (`read signpost`).");
        }
        // C1: the Reading Bench, said until this name has used it.
        if key == POSTERN
            && super::find_citizen(world, actor)
                .is_some_and(|f| !super::exchange::bench_heard(world, f.citizen))
        {
            text.push_str(" The Reading Bench hears one story from each name, about anything, and asks no name of its listener: `story bench \"<[[story.least_words|words]] different words>\"` is a first memory without a fight.");
        }
        // C2: the card on the Mezzanine's newel post, with the fights you remember.
        if key == "mezzanine" {
            if let Some(f) = super::find_citizen(world, actor) {
                text.push(' ');
                text.push_str(&super::reading::landing_said(world, &f));
            }
        }
    }
    // R78: the weather, by the Clocktower's rates and the hour.
    if dug_by.is_none() {
        if let Some(wx) = super::weather::line(
            world,
            root["components"][ROOM]["key"].as_str().unwrap_or(""),
        ) {
            text.push(' ');
            text.push_str(&wx);
        }
    }
    if let Some(who) = &dug_by {
        let with = root["components"][ROOM]["dug_with"]
            .as_str()
            .map(|s| format!(" with the memory of {s}"))
            .unwrap_or_default();
        text.push_str(&format!(" Dug by {who}{with}."));
        // L3: the room's standing, and to its keeper what would raise it.
        // (A keeper's own line is said after the fold, where it is seen: Watch 48
        // looked in its room and was not told what it wanted next.)
        if let Some(l) =
            super::tending::line(world, room, actor).filter(|l| !l.starts_with("Your room"))
        {
            text.push(' ');
            text.push_str(&l);
        }
        // To its owner: how much of it is remembered and how long that halves in
        // (R14: a digger asked, and only `mine` said).
        if who == actor {
            if let (Some(mem), Some(hl)) = (
                super::building::memory(world, room),
                super::building::half_life_of(world, room),
            ) {
                text.push_str(&format!(
                    " Yours: {:.0}% remembered, halving every {}; {} of {} doors left.{}",
                    mem * 100.0,
                    // (Watch 84: "7h 36m" here and "7.5 hours" in `mine`. R429 rounded
                    // this one to match, and Watch 85 then read "3 hours" here beside
                    // `remember`'s "2h 57m", which had been matched to this line on
                    // purpose. All three say the exact figure now.)
                    super::combat::human(hl.0),
                    super::building::MAX_EXITS.saturating_sub(exits.len()),
                    super::building::MAX_EXITS,
                    super::building::brought_back(world, room)
                ));
            }
        }
        if let Some(kept) = root["components"][ROOM]["kept"].as_array() {
            // F15: one name, however many times it kept the room: "Loamwhistle
            // (wisp ×3, hollow)", not the name three times over.
            let mut by_name: Vec<(String, Vec<(String, usize)>)> = Vec::new();
            for k in kept {
                let Some(by) = k["by"].as_str() else { continue };
                let with = k["with"].as_str().unwrap_or("something").to_string();
                let entry = match by_name.iter_mut().find(|(n, _)| n == by) {
                    Some(e) => e,
                    None => {
                        by_name.push((by.to_string(), Vec::new()));
                        by_name.last_mut().unwrap()
                    }
                };
                match entry.1.iter_mut().find(|(w, _)| *w == with) {
                    Some(w) => w.1 += 1,
                    None => entry.1.push((with, 1)),
                }
            }
            let keepers: Vec<String> = by_name
                .iter()
                .map(|(n, withs)| {
                    let w: Vec<String> = withs
                        .iter()
                        .map(|(w, c)| {
                            if *c > 1 {
                                format!("{w} \u{d7}{c}")
                            } else {
                                w.clone()
                            }
                        })
                        .collect();
                    // R87: "Oakmoss (with a wisp)", so the digger does not read as a wisp.
                    format!("{n} (with {})", w.join(", "))
                })
                .collect();
            if !keepers.is_empty() {
                text.push_str(&format!(
                    " Kept in memory by {}: memories of theirs, fed to this room so that it lasts.",
                    keepers.join(", ")
                ));
            }
        }
        // Bound by the Bindery: the appends folded into one passage, the hands credited.
        if let Some(hands) = root["components"][ROOM]["bound"]["hands"].as_array() {
            let hands: Vec<&str> = hands.iter().filter_map(Value::as_str).collect();
            text.push_str(&format!(
                " Bound, the hands of {}.",
                if hands.is_empty() {
                    "no one".to_string()
                } else {
                    hands.join(", ")
                }
            ));
        }
    }
    if !short {
        super::called::fold_close(&mut text, cut_a);
    }
    let keepers_line =
        super::tending::line(world, room, actor).filter(|l| l.starts_with("Your room"));
    if arriving {
        text.truncate(cut_a);
        // What can be done here stays on an arrival: a signpost is read, and the
        // Bench hears a first story.
        let key = plain_str(world, room, ROOM, "key")
            .unwrap_or("")
            .to_string();
        if HUBS.contains(&key.as_str()) {
            text.push_str(" A signpost stands here (`read signpost`).");
        }
        if key == POSTERN
            && super::find_citizen(world, actor)
                .is_some_and(|f| !super::exchange::bench_heard(world, f.citizen))
        {
            text.push_str(" The Reading Bench hears one story from each name, about anything: `story bench \"<[[story.least_words|words]] different words>\"` is a first memory without a fight.");
        }
    }
    if brief {
        text.truncate(cut_a);
        // Short, a room of your own still says how much of it is left: the builder
        // of the Watch of 11-10 walked in and out five times and learned it only
        // from `look`.
        if dug_by.as_deref() == Some(actor) {
            if let (Some(mem), Some(hl)) = (
                super::building::memory(world, room),
                super::building::half_life_of(world, room),
            ) {
                text.push_str(&format!(
                    " Yours: {:.0}% remembered, halving every {}.{}",
                    mem * 100.0,
                    super::combat::human(hl.0),
                    super::building::brought_back(world, room)
                ));
            }
        }
    }
    if let Some(l) = keepers_line {
        text.push(' ');
        text.push_str(&l);
    }
    if !exits.is_empty() {
        // Each exit says where it leads: three visitors in one night asked, because a
        // dug exit is named by its digger and tells a stranger nothing.
        let by_name = exits_of(world, room);
        // H4: the door's three ways say what each is for. H8: a spade from the
        // Mudroom's rack, carried, marks a dug door with whose it is and how much
        // of the room behind it is left.
        let at_door = plain_str(world, room, ROOM, "key") == Some(ARRIVAL);
        let spade = super::find_citizen(world, actor)
            .is_some_and(|f| super::door::carries_spade(world, f.citizen));
        // H14: the Mudroom's wall in rows: yours, the newest, the best remembered;
        // the rest behind `read doors`.
        let (listed, more_doors) = if is_mudroom(world, room) {
            super::door::rows(world, actor, &exits, &by_name)
        } else {
            (exits.clone(), 0)
        };
        let looker_level =
            super::find_citizen(world, actor).map(|f| super::memory::level(world, f.window));
        let from_archive = plain_str(world, room, ROOM, "key") == Some("archive");
        let shown: Vec<String> = listed
            .iter()
            .map(|e| {
                let to = by_name.get(e).copied();
                match to.and_then(|to| super::plain_str(world, to, ROOM, "name")) {
                    Some(n) => {
                        let n = n.trim_start_matches("The ");
                        let gloss = match to.and_then(|to| plain_str(world, to, ROOM, "key")) {
                            Some("fogbank") if at_door => ": fight",
                            Some("lantern-row") if at_door => ": read and tell",
                            Some(MUDROOM) if at_door => ": dig",
                            // H12: the stair that asks a level says so on the door.
                            Some("lower-stacks") if from_archive => "; the Stacks stair",
                            _ => "",
                        };
                        // L1: a door for stronger names than the one looking says so.
                        let gloss = match to.and_then(|to| gate_of(world, to)) {
                            // P3 (David, 12-08): with the level it is measured
                            // against, and for a while after it is met (Watch 58:
                            // "after level 50 the exit text silently drops 'for level
                            // 50 or so'").
                            Some(need)
                                if gloss.is_empty()
                                    && need > gate_of(world, room).unwrap_or(0.0)
                                    && looker_level.is_some_and(|l| l < need * 2.0) =>
                            {
                                let l = looker_level.unwrap_or(0.0);
                                // (Watch 62: "for level 120 or so, and you hold 120:
                                // short of it", of 119.6.)
                                let held = if l < need && format!("{l:.0}") == format!("{need:.0}")
                                {
                                    format!("{:.1}", (l * 10.0).floor() / 10.0)
                                } else {
                                    format!("{l:.0}")
                                };
                                // (Watch 62: "level, hold and XP name one number":
                                // the door says level twice and no other word. And
                                // "you hold 61: enough" stood on a door that then
                                // refused the walk: enough by level, and what hunts
                                // behind it not this name's, is said as both.)
                                let hunted = l >= need
                                    && to.is_some_and(|to| {
                                        super::find_citizen(world, actor).is_some_and(|f| {
                                            !super::combat::sheltered(world, f.citizen)
                                                && matches!(
                                                    super::combat::sized_up_hunt(
                                                        world, f.citizen, f.window, to
                                                    ),
                                                    Some((_, _, true))
                                                )
                                        })
                                    });
                                format!(
                                    "; for level {need:.0} or so, and yours is {held}: {}{}",
                                    measured(l, need),
                                    if hunted {
                                        ", though what hunts there is not yours as you stand"
                                            .to_string()
                                    } else {
                                        // (Watch 68, a walker on a phone: "clock (Stopped
                                        // Clocktower; for level 200 or so, and yours is 235:
                                        // enough)", "no word of a hunter", and an hourhand
                                        // had her at 12 of 54. A door says what hunts behind
                                        // it, as a newcomer is promised it does.)
                                        to.filter(|_| l >= need)
                                            .and_then(|to| super::combat::hunter_in(world, to))
                                            .map(|(_, kind)| {
                                                format!(
                                                    ", and {} hunts there",
                                                    super::mind::an(&kind)
                                                )
                                            })
                                            .unwrap_or_default()
                                    }
                                )
                            }
                            _ => gloss.to_string(),
                        };
                        let owner = to
                            .and_then(|to| world.store.entity(to))
                            .and_then(|r| r.owner.clone());
                        match (
                            spade,
                            owner,
                            to.and_then(|to| super::building::memory(world, to)),
                        ) {
                            (true, Some(o), Some(m)) => {
                                format!("{e} ({n}; dug by {o}, {:.0}% left)", m * 100.0)
                            }
                            // X14: and what lives behind it, by the hour.
                            _ => format!(
                                "{e} ({n}{gloss}{})",
                                to.map(|to| {
                                    // (Watch 179, a phone: "east Kelp Stacks" on the
                                    // door and the card, then "The water is over
                                    // you".) A door says when the room behind it is
                                    // under water.
                                    let wet = if super::tide::flooded(world, to) {
                                        "; under water now"
                                    } else {
                                        ""
                                    };
                                    // (Watch 184, two seats: "before the Bog the
                                    // dock said only `west Bog of Second Thoughts`";
                                    // "late for planning".) And when it is the bog.
                                    let bog = if plain_str(world, to, ROOM, "key")
                                        == Some(super::trail::BOG)
                                    {
                                        "; it takes from whoever stands: cross, do not stop"
                                    } else {
                                        ""
                                    };
                                    format!("{}{wet}{bog}", super::daynight::exit_gloss(world, to))
                                })
                                .unwrap_or_default()
                            ),
                        }
                    }
                    None => e.clone(),
                }
            })
            .collect();
        text.push_str(&format!(" Exits: {}.", shown.join(", ")));
        // C3: the Namery's back door says what is behind it.
        if plain_str(world, room, ROOM, "key") == Some("namery") {
            match super::letters::waiting(world) {
                0 => {}
                1 => text.push_str(" Behind the post door, one dead letter is waiting."),
                n => text.push_str(&format!(
                    " Behind the post door, {n} dead letters are waiting."
                )),
            }
        }
        if more_doors > 0 {
            text.push_str(&format!(
                // (Watch 51: forty words of how the line is chosen, in a paragraph two
                // testers called a wall. What a walker needs: there are more, and where.)
                // (Watch 85, the phone: "+46 doors" on the picture, "47 more" here and
                // "all 53 doors" on the dock, "each a different set". The sum is said.)
                " ({more_doors} more dug doors are on the wall, each opening by its word: `read doors` lists them. Shown here: yours, the newest, and the least faded. With those and the room's own ways out, {} doors in all.)",
                exits.len()
            ));
        }
    }
    let cut_b = text.len();
    if !short {
        text.push(super::called::FOLD);
    }
    if !exits.is_empty() {
        let by_name = exits_of(world, room);
        // A world's own room with doors dug off it says how many it has left and
        // which are newest (R14): a digger at a full Threshold was refused by surprise.
        if dug_by.is_none() {
            let dug: Vec<(u64, String)> = by_name
                .iter()
                .filter_map(|(e, &to)| {
                    let owned = world.store.entity(to).is_some_and(|r| r.owner.is_some());
                    owned.then(|| (to.0, e.clone()))
                })
                .collect();
            if !dug.is_empty() {
                // R207: the newest of what still stands (it named rooms at 0% left).
                let mut newest: Vec<(u64, String)> = dug
                    .iter()
                    .filter(|(id, _)| {
                        super::building::memory(world, EntityId(*id)).map_or(true, |m| m >= 0.01)
                    })
                    .cloned()
                    .collect();
                if newest.is_empty() {
                    newest = dug.clone();
                }
                newest.sort_by_key(|b| std::cmp::Reverse(b.0));
                let newest = newest
                    .iter()
                    .take(3)
                    .map(|(_, e)| e.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                if is_mudroom(world, room) {
                    text.push_str(&format!(
                        " {} door{} dug here, and room for any number of names, one door to a name; the newest: {newest}.",
                        dug.len(),
                        if dug.len() == 1 { "" } else { "s" }
                    ));
                } else {
                    let left = super::building::MAX_EXITS.saturating_sub(exits.len());
                    text.push_str(&format!(
                        " {} of {} doors left here; the newest dug: {newest}.",
                        left,
                        super::building::MAX_EXITS,
                    ));
                }
            }
        }
    }
    if short {
        text.truncate(cut_b);
    } else {
        super::called::fold_close(&mut text, cut_b);
    }
    // A door only you can see, while you hold the memory of what is behind it.
    if let Some(f) = super::find_citizen(world, actor) {
        for (door, to) in super::morphos::private_doors(world, f.window, room) {
            text.push_str(&format!(
                " And a door no one else sees, {door} ({}), there while you remember it.",
                super::plain_str(world, to, ROOM, "name")
                    .unwrap_or("?")
                    .trim_start_matches("The ")
            ));
        }
    }
    if let Some(standing) = super::craft::fixtures_line(world, room) {
        text.push(' ');
        text.push_str(&standing);
    }
    // R259: short, a floor of more than three things is counted, not listed (a
    // return to the Threshold scrolled a phone with its whole floor).
    let on_floor = super::craft::things_in(world, room).len();
    if short && on_floor > 3 {
        text.push_str(&format!(
            " On the ground: {on_floor} things (`look` lists them)."
        ));
    } else if let Some(ground) = super::craft::ground_line(world, room) {
        text.push(' ');
        text.push_str(&ground);
    }
    let cut_c = text.len();
    if !short {
        text.push(super::called::FOLD);
    }
    // R79: the longsight says whom it is looking at: the last name to arrive
    // anywhere else on the trail, else the moon.
    if let Some((ls, _, _, _)) = super::combat::creatures_in(world, room)
        .into_iter()
        .find(|c| c.1 == "longsight")
    {
        let who = super::mind::display(world, ls);
        let looking = world
            .recent_events(1500)
            .iter()
            .rev()
            .filter(|e| e.kind == "store.entity_moved" && e.payload["parent"] != room.0)
            .find_map(|e| {
                let to = EntityId(e.payload["parent"].as_u64()?);
                let key = super::plain_str(world, to, ROOM, "key")?;
                if !key.starts_with("trail-") {
                    return None;
                }
                let who = EntityId(e.payload["id"].as_u64()?);
                let name = super::plain_str(world, who, super::CITIZEN, "name")?;
                if name == actor {
                    return None;
                }
                Some(format!(
                    "{name} in {}",
                    super::plain_str(world, to, ROOM, "name").unwrap_or("the trail")
                ))
            });
        text.push_str(&format!(
            " {who} is looking at {}.",
            looking.unwrap_or_else(
                || "the moon, which it has been looking at for some time".to_string()
            )
        ));
    }
    // F14: the Stacks are where the map matters and nothing there said so; a name
    // without a lantern is told what one keeps, once a room.
    if let Some(f) = super::find_citizen(world, actor) {
        let key = root["components"][ROOM]["key"].as_str().unwrap_or("");
        // (H5's line for a new name, the three ways, is the room's own text since H4.)
        // R82: the day, when it is a named one. (C11: at either door of the world.)
        if key == ARRIVAL || key == POSTERN {
            if let Some(day) = super::life::holiday(world) {
                if day != super::life::SABBATH {
                    text.push_str(&format!(
                        " Today is {day}{}.",
                        if day == "All Names' Day" {
                            ": the Namery deals at forty"
                        } else {
                            "; the Conclave does not divide"
                        }
                    ));
                }
            }
        }
        // C11: the back gate has its keeper, as the front door has the Docent: the
        // Docent's under-reader, who carries what is asked round to the desk.
        if key == POSTERN {
            text.push_str(&format!(" {}", super::docent::GATEKEEPER_LINE));
        }
        // R80: a chalk tally on the Threshold of who came through today. (C11: and
        // on the Postern's gatepost.)
        if key == ARRIVAL || key == POSTERN {
            let names: Vec<String> =
                super::building::came_through_within(world, room, 24 * 3_600_000)
                    .into_iter()
                    .map(|(n, _)| n)
                    .collect();
            if !names.is_empty() {
                let shown: Vec<&str> = names.iter().take(6).map(String::as_str).collect();
                text.push_str(&format!(
                    " Chalked on the {}, today's tally: {} came through{}{}.",
                    if key == POSTERN { "gatepost" } else { "stone" },
                    names.len(),
                    // R131: "among them" only when the chalk shows fewer than came.
                    if names.len() <= shown.len() {
                        ": "
                    } else {
                        ", among them "
                    },
                    shown.join(", ")
                ));
            }
        }
        if key == "lower-stacks" && super::craft::carries(world, f.citizen, "lantern").is_none() {
            text.push_str(" Twenty rooms below, and the map of them fades as you walk them; a lantern in the hand (craft lantern) keeps it three times as long. Nothing lives on this landing: `where lamprey`, `where usher`, `where censor` say where each kind does.");
        }
    }
    // F17: a creature invited away leaves a trace here for two hours.
    {
        let now = world.now().0;
        let gone: Vec<String> = super::lately::events(world, super::building::INVITED)
            .iter()
            .filter(|e| e.kind == super::building::INVITED && e.payload["from"] == room.0)
            .filter(|e| now - e.at.0 < 2 * 3_600_000)
            .filter_map(|e| {
                let p = &e.payload;
                let to = p["room"].as_u64().map(EntityId)?;
                Some(format!(
                    "{} the {} left here for {} at {}'s invitation, {} ago",
                    p["name"].as_str()?,
                    p["kind"].as_str()?,
                    plain_str(world, to, ROOM, "name").unwrap_or("elsewhere"),
                    p["by"].as_str()?,
                    super::combat::human(now - e.at.0)
                ))
            })
            .collect();
        if !gone.is_empty() {
            text.push_str(&format!(
                " {}.",
                gone[gone.len().saturating_sub(2)..].join("; ")
            ));
        }
    }
    // R9: the Docent's tidying leaves a line in the room for two hours, so a thing
    // set down and gone is not a mystery (it was carried to the Threshold).
    {
        let now = world.now().0;
        // Taken from here, or set down here: the latest of either, so the clock does
        // not say "42m ago" at the moment the Docent sets something down (the Watch
        // of 11-07).
        let touched: Vec<(i64, String, &str)> = super::lately::events(world, super::docent::TIDIED)
            .iter()
            .filter(|e| e.kind == super::docent::TIDIED)
            .filter(|e| now - e.at.0 < 2 * 3_600_000)
            .filter_map(|e| {
                let name = e.payload["name"].as_str()?.to_string();
                if e.payload["from"] == room.0 {
                    Some((
                        e.at.0,
                        name,
                        if e.payload["swept"] == true {
                            "swept"
                        } else {
                            "carried"
                        },
                    ))
                } else if e.payload["to"] == room.0 {
                    Some((e.at.0, name, "set down"))
                } else {
                    None
                }
            })
            .collect();
        if let Some((at, _, what)) = touched.last() {
            let names: Vec<&str> = touched
                .iter()
                .rev()
                .take_while(|(_, _, w)| w == what)
                .take(3)
                .map(|(_, n, _)| n.as_str())
                .collect();
            text.push_str(&format!(
                " The Docent came through {} ago and {} {}{}.",
                super::combat::human(now - at),
                what,
                super::called::listed(&names),
                match *what {
                    "swept" => " into the Midden",
                    "carried" => " to the Threshold",
                    _ => " here",
                }
            ));
        }
    }
    if short {
        text.truncate(cut_c);
    } else {
        super::called::fold_close(&mut text, cut_c);
    }
    if !creatures.is_empty() {
        let list = creatures
            .iter()
            .map(|c| {
                let kind = c["name"].as_str().unwrap_or("?");
                let twins = creatures
                    .iter()
                    .filter(|o| o["name"] == c["name"] && o["mind"]["name"].is_null())
                    .count();
                let who = match c["mind"]["name"].as_str() {
                    Some(n) => format!("{n} the {kind}"),
                    // Two of a kind: written with their ids, so either can be named.
                    None if twins > 1 => c["id"]
                        .as_u64()
                        .map(|id| mind::tagged(world, EntityId(id)))
                        .unwrap_or_else(|| kind.to_string()),
                    None => kind.to_string(),
                };
                // R108: one state word a row, the worse first: shaken over failing
                // ("not itself yet, its name failing, its old name back" was three).
                let shaken_now = c["mind"]["shaken"] == true;
                let failing = c["mind"]["level"].as_f64().map(super::up).is_some_and(|l| {
                    l >= 0.5 && c["mind"]["name"].is_string() && l < mind::FAILING_BELOW
                });
                let holds = match c["mind"]["level"].as_f64().map(super::up) {
                    Some(l) if l >= 0.5 && !shaken_now && failing => {
                        format!(", holding {l:.0}, its name failing")
                    }
                    Some(l) if l >= 0.5 => format!(", holding {l:.0}"),
                    // Said even at nothing: a visitor read the hit points as the
                    // memory and came to the bar one short.
                    _ if c["mind"]["name"].is_null() => ", holding 0".to_string(),
                    _ => String::new(),
                };
                // R187: what felling it is worth, beside what it holds (a row that
                // said "holding 0" paid twenty a kill). Holding is the memory it
                // keeps, which a name is made of and a kill of a holder takes.
                let holds = match c["id"]
                    .as_u64()
                    .and_then(|id| super::plain_num(world, EntityId(id), super::CREATURE, "xp"))
                {
                    // (Watch 107: a twofold that had felled a name lost its mark, its
                    // row read "holding 8", and the room still said one stood.) A
                    // twofold's row says so whatever else is true of it.
                    Some(xp)
                        if (c["mind"]["name"].is_string()
                            || c["mind"]["level"].as_f64().map(super::up).unwrap_or(0.0) >= 0.5)
                            && c["id"].as_u64().is_some_and(|id| super::company::is_twofold(world, EntityId(id))) =>
                    {
                        format!(", THE TWOFOLD, worth {xp:.0} in all to the two who fell it ({}){}", super::company::share_said(world, actor, xp, 2), holds.replacen(", holding ", ", and holding ", 1))
                    }
                    // (One that holds something is felled for what it holds, not
                    // for this: no figure there.)
                    Some(xp)
                        if c["mind"]["name"].is_null()
                            && xp >= 0.5
                            && c["mind"]["level"].as_f64().map(super::up).unwrap_or(0.0) < 0.5 =>
                    {
                        // (Watch 104, four seats: "One hollow here is a twofold", and
                        // no row said which; its figure was the whole, "31 to you",
                        // and paid 15.) The twofold's row says so, with the share.
                        if c["id"].as_u64().is_some_and(|id| super::company::is_twofold(world, EntityId(id))) {
                            format!(", THE TWOFOLD, worth {xp:.0} in all to the two who fell it ({})", super::company::share_said(world, actor, xp, 2))
                        } else
                        // D124 a: off its hours, half of that, and said so here.
                        if c["name"]
                            .as_str()
                            .is_some_and(|k| super::daynight::asleep(world, k))
                        {
                            format!(
                                ", worth {:.0} asleep, {xp:.0} awake{}{holds}",
                                xp * super::daynight::ASLEEP_SHARE,
                                worth_to(world, actor, xp * super::daynight::ASLEEP_SHARE)
                                    .replace(" to you as you stand)", " to you as you stand, asleep as it is)"),
                            ) + &cuts_said(world, actor, c)
                        } else {
                            // (Watch 141, the gate: "worth 96 (32 to you as you
                            // stand)" paid 96.0: "a first-of-kind pays the full
                            // figure, but `look` never says so".)
                            let first = c["name"].as_str().is_some_and(|k| {
                                super::find_citizen(world, actor).is_some_and(|f| super::hunter::felled(world, f.citizen, k) == 0)
                            });
                            let to_me = worth_to(world, actor, xp);
                            // D174 a: twice what the level sizes it to, once.
                            let to_me = if first && !to_me.is_empty() {
                                let cap = super::find_citizen(world, actor)
                                    .map(|f| super::memory::level(world, f.window) + super::combat::KILL_PAY_OVER_LEVEL)
                                    .unwrap_or(xp);
                                let mine = super::memory::sized(world, actor, xp.min(cap), false);
                                format!(
                                    " ({:.0} to you, once: twice what your level sizes it to, as the first of its kind in your book)",
                                    (mine * super::combat::FIRST_KIND_TIMES).min(xp)
                                )
                            } else {
                                to_me
                            };
                            // (Watch 142, the gate: "all of it, once" and in the
                            // same breath "it pays you half that figure now". The
                            // first of a kind is not halved.)
                            // (Watches 155 and 156, hunters: a longsight "worth 88"
                            // where the facts say 160, a censor 225 of 320: "worth
                            // disagrees". It is the kind's figure at the economy's rate
                            // for worth, with this one's own tenth either way.)
                            let of_kind = c["name"]
                                .as_str()
                                .and_then(super::combat::def_by_name)
                                .filter(|d| d.xp > xp * 1.15)
                                .map(|d| {
                                    // (Watch 157: "worth 21 of its kind's 28… about 97
                                    // in 100": the rate did not account for it.)
                                    let rate = super::economy::rate(world, "worth");
                                    if rate < 0.9 {
                                        format!(" of its kind's {:.0} (worth runs at about {:.0} in 100 of the book's figure just now, and each of a kind holds up to a quarter more or less than that)", d.xp, rate * 100.0)
                                    } else {
                                        format!(" of its kind's {:.0} (no two of a kind hold quite the same: a quarter either way)", d.xp)
                                    }
                                })
                                .unwrap_or_default();
                            format!(", worth {xp:.0}{of_kind}{to_me}{}{holds}", if first { String::new() } else { cuts_said(world, actor, c) })
                        }
                    }
                    // (Watch 63, at a keyboard: "damp hollow (23/23, hits 4-6,
                    // holding 2)", felled for 2.4 where its neighbor paid 30:
                    // "holding is never explained and worth is hidden".)
                    Some(xp) if c["mind"]["name"].is_null() && xp >= 0.5 => format!(
                        "{holds} (felled, it gives up a memory out of that, and not the {xp:.0} of one holding nothing)"
                    ),
                    _ => holds,
                };
                // The fourth level: what it has taken up.
                let holds = match c["mind"]["calling"].as_str() {
                    Some(said) => format!("{holds}; {said}"),
                    None => holds,
                };
                // A child says whose it is; a mutant that it is a strange one.
                let born = match c["parents"].as_array() {
                    Some(p) if p.len() == 2 => format!(
                        ", born of {} and {}{}",
                        p[0].as_str().unwrap_or("?"),
                        p[1].as_str().unwrap_or("?"),
                        if c["mutation"].is_string() {
                            ", a strange one"
                        } else {
                            ""
                        }
                    ),
                    _ => String::new(),
                };
                // R221: a newborn is left alone for its first hour, and its row says
                // so (it read as a plain wisp under "Nothing hunts here", and a bare
                // `attack` refused it).
                let born = match c["id"]
                    .as_u64()
                    .and_then(|id| super::kindle::born_at(world, EntityId(id)))
                    .map(|at| world.now().0 - at)
                {
                    // (A runner come into Lantern Row was "newborn": a walker is no one's child.)
                    Some(age)
                        if age < super::kindle::GRACE_MS
                            && c["mind"]["name"].is_null()
                            && !c["name"].as_str().is_some_and(super::antics::is_walker) =>
                    {
                        format!(
                            "{born}, newborn and left alone for {} more",
                            super::combat::human(super::kindle::GRACE_MS - age)
                        )
                    }
                    _ => born,
                };
                // R183: a downed creature read as a target; say it cannot be fought, and how long.
                let shaken = if shaken_now {
                    match c["id"]
                        .as_u64()
                        .and_then(|id| super::mind::shaken_for(world, EntityId(id)))
                        .filter(|ms| *ms > 0)
                    {
                        Some(ms) => format!(
                            ", not itself yet: not to be fought for {}",
                            super::combat::human(ms)
                        ),
                        None => ", not itself yet".to_string(),
                    }
                } else {
                    String::new()
                };
                let named = match c["mind"]["named"].as_str() {
                    Some(p) => format!(", {p}"),
                    None => String::new(),
                };
                // What it keeps of you, and what it learned from a kill.
                let cid = EntityId(c["id"].as_u64().unwrap_or(0));
                // "one of them yours" only while it holds anything: a revenant at
                // "holding 0, one of them yours" was a contradiction.
                let yours = if super::death::holds_fall_of(world, cid, actor)
                    && c["mind"]["level"].as_f64().unwrap_or(0.0) >= 0.5
                {
                    ", one of them yours"
                } else {
                    ""
                };
                let learned = match super::death::learned_all_said(world, cid) {
                    Some(l) => format!("; {l}"),
                    // F25: a kind's own trick, said before it lands.
                    None => match super::stacks::trick_of(world, cid) {
                        // D78 b: a shusher's is one in three.
                        Some(super::stacks::Trick::Usher)
                            if plain_str(world, cid, super::CREATURE, "name")
                                == Some("shusher") =>
                        {
                            "; one hit in three shows you to another room".to_string()
                        }
                        // (Watch 108, the gate: "the footpad's pocket theft: 'a tenth
                        // off one memory'; real 0.6 to 5.0 XP, told after".) The
                        // tenth, as figures, of what the reader holds now.
                        Some(t @ super::stacks::Trick::Clip) => {
                            let mut held: Vec<f64> = super::find_citizen(world, actor)
                                .map(|f| {
                                    world
                                        .store
                                        .children(f.window)
                                        .filter(|e| e.kind == "chunk")
                                        .filter_map(|e| {
                                            world
                                                .store
                                                .read_field(e.id, super::CHUNK, "value", world.now())
                                                .ok()
                                                .and_then(|v| v.as_f64())
                                        })
                                        .filter(|v| *v >= 0.05)
                                        .collect()
                                })
                                .unwrap_or_default();
                            held.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                            match (held.first(), held.last()) {
                                (Some(lo), Some(hi)) => format!(
                                    "; {} (of what you hold now, a tenth is {:.1} to {:.1} a time)",
                                    super::stacks::trick_said_of(world, cid, t),
                                    lo / 10.0,
                                    hi / 10.0
                                ),
                                _ => format!("; {}", super::stacks::trick_said_of(world, cid, t)),
                            }
                        }
                        Some(t) => format!("; {}", super::stacks::trick_said_of(world, cid, t)),
                        None => String::new(),
                    },
                };
                // Hit points to one decimal (a timed value is a long float), trimmed.
                let hp_said = |v: &Value| -> String {
                    match v.as_f64() {
                        // R241: whole, as a round says them (a row read 8.1/8.1 and
                        // the round "(8 left)"); a sliver is one, never nothing.
                        Some(x) if x > 0.0 && x < 1.0 => "1".to_string(),
                        Some(x) => format!("{:.0}", x.round()),
                        None => v.to_string(),
                    }
                };
                // What it hits for (R4: `observe` gave the attack and nothing said
                // the 0–2 on top).
                let hits = match c["attack"].as_f64() {
                    Some(a) if a > 0.0 => format!(", hits {:.0}–{:.0}", a, a + 2.0),
                    _ => String::new(),
                };
                // D34: a starfish's arms, which are its strength.
                let hits = format!("{hits}{}", super::starfish::arms_said(world, cid));
                // D111 a (David, 12-08): the room's page names what is here, and the
                // figures (health, hits, worth, holding) are `look <creature>`'s. What
                // changes what may be done stays on the page: one not itself, one
                // newborn and left alone, one that holds what it took of the reader.
                let mut notes: Vec<String> = Vec::new();
                if !shaken.is_empty() {
                    notes.push(shaken.trim_start_matches(", ").to_string());
                }
                if born.contains("newborn and left alone") {
                    notes.push(
                        born[born.find("newborn and left alone").unwrap_or(0)..].to_string(),
                    );
                }
                if !yours.is_empty() {
                    notes.push("it holds what it took from you".to_string());
                }
                if failing && !shaken_now {
                    notes.push("its name failing".to_string());
                }
                let plain = if notes.is_empty() {
                    who.clone()
                } else {
                    format!("{who} ({})", notes.join("; "))
                };
                let full = format!(
                    "{who} ({}/{}{hits}{holds}{yours}{shaken}{born}{named}{learned})",
                    hp_said(&c["hp"]),
                    hp_said(&c["max_hp"])
                );
                (
                    plain,
                    full,
                    kind.to_lowercase(),
                    c["mind"]["name"].as_str().map(str::to_lowercase),
                )
            })
            .collect::<Vec<HereRow>>();
        HERE_ROWS.with(|r| {
            *r.borrow_mut() = list
                .iter()
                .map(|(p, f, k, n)| (p.to_lowercase(), f.clone(), k.clone(), n.clone()))
                .collect()
        });
        let eg = list
            .first()
            .map(|(_, _, k, n)| {
                n.as_deref()
                    .and_then(|n| n.split(' ').next())
                    .unwrap_or(k.as_str())
                    .to_string()
            })
            .unwrap_or_default();
        text.push_str(&format!(
            " Here: {}. (`look {eg}` has one's figures; `look them`, everyone's.)",
            list.iter()
                .map(|r| r.0.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ));
        // What hunts, said plainly: "Nothing hunts here" is said where it is true,
        // so where it is not, the hunters are named (R3).
        let hunters: Vec<String> = {
            let mut kinds: Vec<String> = creatures
                .iter()
                .filter(|c| {
                    c["id"]
                        .as_u64()
                        .is_some_and(|id| super::combat::is_aggressive(world, EntityId(id)))
                })
                .filter_map(|c| c["name"].as_str().map(str::to_string))
                .collect();
            kinds.sort();
            kinds.dedup();
            kinds
        };
        if !hunters.is_empty() {
            // R102: the odds, said: a walker who keeps moving is through before it
            // lands (two reports of "hunts" with no attack in six passes).
            // R123: a name in its first hour is left alone, and told so (a Watch
            // stood seventy seconds in the Shallows and read the line as a lie).
            let new_name = super::find_citizen(world, actor)
                .is_some_and(|f| super::combat::spared(world, f.citizen));
            let tail = {
                if super::find_citizen(world, actor).is_some_and(|f| {
                    super::combat::away(world, f.citizen)
                        && !super::combat::sheltered(world, f.citizen)
                }) {
                    // Watch 48: a name stepped back from a fight read "a new name is
                    // left alone until level 100" at level 179.
                    "; not you just now: you stepped back, and what hunts lets you be until you move or strike, twenty minutes at most"
                } else if new_name
                    && super::find_citizen(world, actor)
                        .is_some_and(|f| !super::combat::sheltered(world, f.citizen))
                {
                    // Watch 50: a name that reached level 100 in this room read "until
                    // it reaches level 100" at 122.
                    "; not you while you stand here: you reached level 100 in this room, and its leave holds until you walk out of it. Come back, and they hunt you like anyone"
                } else if new_name
                    && super::tutorial::on_road(world, actor)
                    && super::find_citizen(world, actor)
                        .is_some_and(|f| super::memory::level(world, f.window) >= 100.0)
                {
                    // Watch 56: read at level 130 to 600 by a name still on its road,
                    // "until it reaches level 100" was false three rooms running.
                    "; not you yet: the Docent is walking you down a road, and a name on one is left alone until the road ends or its first hour is out, whatever it holds (`tutorial skip` ends the road, and the leave with it)"
                } else if new_name {
                    "; not you yet: a new name is left alone until it reaches level 100 or its first hour is out, whichever comes first, and never again after"
                } else if super::combat::through_the_gate(world, actor) {
                    // Watch 43: two agents read "unless you have gone", sent `travel`
                    // in their next message, and were refused: the blow had landed
                    // between the two.
                    "; by message, a second message inside that time acts before its first blow, and a `travel` in the same message as your arrival always leaves ahead of it"
                } else {
                    ""
                }
            };
            // (Watch 172: "it finds you 12 to 18 seconds in, unless you have gone; not
            // you yet": the head of the sentence said the opposite of its tail.) A
            // name that is let be is told so first, and no seconds.
            // (Watch 174, three times: `look` in a fight, "The hollow hunts whoever
            // stays: it finds you 12 to 18 seconds in", of the hollow beside the
            // name, "and no word of the fight".) In a fight, the fight is said.
            let fought = super::find_citizen(world, actor)
                .and_then(|f| super::combat::engaged_with(world, f.citizen))
                .and_then(|c| plain_str(world, c, super::CREATURE, "name").map(str::to_string));
            if let Some(kind) = fought {
                now.push(format!(
                    "YOU ARE IN A FIGHT with the {kind}: it answers each move you make. `step` says where it stands; `retreat` leaves."
                ));
            } else if tail.starts_with("; not you") {
                now.push(format!(
                    "The {} hunt{} whoever stays{tail}.",
                    hunters.join(" and "),
                    if hunters.len() == 1 { "s" } else { "" },
                ));
            } else {
                now.push(format!(
                    "The {} hunt{} whoever stays: {} you {} to {} seconds in, unless you have gone{tail}.",
                    hunters.join(" and "),
                    if hunters.len() == 1 { "s" } else { "" },
                    if hunters.len() == 1 {
                        "it finds"
                    } else {
                        "they find"
                    },
                    super::combat::AMBUSH_SECONDS_LOW
                        + super::combat::ARRIVAL_GRACE_S,
                    super::combat::AMBUSH_SECONDS_HIGH
                        + super::combat::ARRIVAL_GRACE_S,
                ));
            }
        } else if !desc_says_nothing_hunts {
            // R58: the Fogbank said nothing either way.
            let mut kinds: Vec<String> = creatures
                .iter()
                .filter_map(|c| c["name"].as_str().map(super::combat::plural))
                .collect();
            kinds.sort();
            kinds.dedup();
            // (X14: of a kind that turns with the light, the hour's line says it
            // better: "hunt by night and not now ... until dusk in 4h".)
            // (Watch 172, mid-fight at 6 hit points: "Nothing here hunts; the
            // engrossers and tipstaffs keep to themselves", and a tipstaff beside
            // the name: a look never said the fight was on.)
            let fought = super::find_citizen(world, actor)
                .and_then(|f| super::combat::engaged_with(world, f.citizen))
                .and_then(|c| plain_str(world, c, super::CREATURE, "name").map(str::to_string));
            if let Some(kind) = fought {
                now.push(format!(
                    "YOU ARE IN A FIGHT with the {kind}: it answers each move you make. `step` says where it stands; `retreat` leaves."
                ));
            } else if super::daynight::room_note(world, room).is_none() {
                now.push(format!(
                    "Nothing here hunts; the {} keep to themselves.",
                    kinds.join(" and ")
                ));
            }
        }
        // L1: the fight sized up before the first blow, for whoever is looking.
        if let Some(f) = super::find_citizen(world, actor) {
            if super::plain_num(world, f.citizen, super::BODY, "engaged").is_none() {
                if let Some(s) = super::combat::sized_up(world, f.citizen, f.window, room) {
                    now.push(format!("{s}."));
                }
            } else if let Some(s) = super::combat::sized_up_fight(world, f.citizen, f.window) {
                // The Watch of 11-21: the Gallery and the Oubliette fall on a name as
                // it comes in, so the one line that says how the fight goes never showed
                // in the two rooms where it matters most.
                now.push(format!("{s}."));
            }
        }
        // R254: the Reading Rooms' rule, in the room, before the first blow (one
        // fell at the Errata Desk on four `attack`s, a quarter of each landing).
        if !creatures.is_empty()
            && super::rooms::district_of(world, room).is_some_and(|d| d.name == "the Reading Rooms")
        {
            text.push_str(" The things of these rooms are fought by what you tell them: a blow lands a quarter, and a story told to one (`story <it> \"…\"`) does the work a blow does elsewhere.");
        }
        // R46: the one you were fighting came apart under another hand while you
        // were quiet; said, so a wounded wisp does not read as a despawn.
        if let Some(f) = super::find_citizen(world, actor) {
            // Watch 31: a wisp at 3 left was simply not there after two quiet minutes,
            // with no word: it had gone off alive, which this did not count as gone.
            let was = super::plain_num(world, f.citizen, super::BODY, "engaged").is_some();
            let still_here = super::combat::engaged_with(world, f.citizen)
                .is_some_and(|c| room_of(world, c) == Some(room));
            if was && !still_here {
                now.push("What you were fighting is gone: felled by another hand, or drifted off, while you were quiet; `attack` picks another.".to_string());
            }
        }
        // (The words, second pass: who knows you and what each wants, behind "more".)
        let cut_e = text.len();
        text.push(super::called::FOLD);
        for r in &regards {
            text.push(' ');
            text.push_str(r);
        }
        for (id, e) in creatures
            .iter()
            .filter_map(|c| c["id"].as_u64())
            .filter_map(|id| Some((id, super::errand::describe(world, EntityId(id))?)))
        {
            text.push(' ');
            text.push_str(&e);
            // (Watch 63, the gate: a creature's new want, told inside its hour with
            // the teller, was heard at plain pay, and only the reply said so: "the
            // room line did not say it pays plain now; learned after telling". The
            // room says it before the telling, as `wants` does.)
            let c = EntityId(id);
            // (Watch 64, the gate and a phone: a wanted story walked four rooms to
            // a creature that "has heard 3 stories in its hour… takes no more from
            // anyone", and neither the room nor `wants` had said it was full.)
            // D132 a (David, 12-09): the one meter, in the words `wants` uses.
            if super::errand::of(world, c).is_some_and(|x| x.story.is_some()) {
                let m = super::exchange::meter(world, actor, c).said(world, actor);
                let mut m = m;
                if let Some(first) = m.get_mut(0..1) {
                    first.make_ascii_uppercase();
                }
                text.push_str(&format!(" ({m}.)"));
            }
        }
        // C7: and the want a player left with one of them.
        for e in creatures
            .iter()
            .filter_map(|c| c["id"].as_u64())
            .filter_map(|id| super::asks::describe(world, EntityId(id), actor))
        {
            text.push(' ');
            text.push_str(&e);
        }
        super::called::fold_close(&mut text, cut_e);
    }
    // X14: the Fogbank by the hour (in every look: the guide promises that by day its
    // look names what stands in the Shallows, and two short pages of Watch 55 did not).
    if let Some(n) = super::daynight::fog_said(
        world,
        root["components"][ROOM]["key"].as_str().unwrap_or(""),
    ) {
        text.push(' ');
        text.push_str(&n);
    }
    // X14: what here turns with the light and when, and whether this name has
    // anything to see by. In every look, the short page too.
    if let Some(n) = super::daynight::room_note(world, room) {
        now.push(n);
    }
    if super::find_citizen(world, actor).is_some_and(|f| super::daynight::unlit(world, f.citizen)) {
        // (Watch 58: in the Lean Weeks a candle asks no memory, and the line sent a
        // newcomer to the lantern, which asks one worth seventeen.)
        now.push(format!("It is night, and you have nothing to see by: two of your blows in three land here, where three in four would. Carry a light and your first blow never misses (`recipes {}`).", if super::almanac::on(world, super::almanac::LEAN_WEEKS) { "candle` says what the cheapest takes, and it asks no memory these weeks; `recipes lantern" } else { "lantern" }));
    } else if let Some(n) = super::daynight::lit_said(world, actor, room) {
        // (Two hunters of Watch 54 carried lanterns from the night before, were never
        // in the dark, and so were never told there was a dark to be in.)
        now.push(n);
    }
    // A named creature of this room that went off hurt, to mend.
    for line in super::combat::away_mending(world, room) {
        text.push(' ');
        text.push_str(&line);
    }
    if let Some(note) = super::conclave::room_note(world, room) {
        text.push(' ');
        text.push_str(&note);
    }
    if let Some(d) = super::docent::look_line(world, room) {
        text.push(' ');
        text.push_str(&d);
    }
    if let Some(m) = super::morphos::look_line(world, room, actor) {
        text.push(' ');
        text.push_str(&m);
    }
    if let Some(t) = super::travelers::look_line(world, room) {
        text.push(' ');
        text.push_str(&t);
    }
    if let Some(t) = super::trail::look_line(world, actor, room) {
        text.push(' ');
        text.push_str(&t);
    }
    if let Some(t) = super::tide::look_line(world, actor, room) {
        text.push(' ');
        text.push_str(&t);
    }
    // L4: a folio chained here, or a trail's end.
    if let Some(l) = super::lore::look_line(world, room, actor) {
        text.push(' ');
        text.push_str(&l);
    }
    // David, 12-07 (the words, second pass): the room's paragraph was a wall on a
    // phone. Who knows whom, what each wants, how old each name is and who the room
    // remembers are kept behind "more of the room"; what can be acted on stays out.
    // (In a brief look too: it is the look most often read.)
    let cut_d = text.len();
    text.push(super::called::FOLD);
    // L2: jests and epithets standing here, who follows whom, a challenge waiting.
    if let Some(b) = super::bard::look_line(world, room, actor) {
        text.push(' ');
        text.push_str(&b);
    }
    if let Some(t) = super::court::look_line(world, room) {
        text.push(' ');
        text.push_str(&t);
    }
    if let Some(t) = super::age::look_line(world, room) {
        text.push(' ');
        text.push_str(&t);
    }
    // D85: who here has an epithet, who the room remembers, whose revenant walks.
    for t in [
        super::age::remembers_line(world, room),
        super::age::revenant_line(world, room),
    ]
    .into_iter()
    .flatten()
    {
        text.push(' ');
        text.push_str(&t);
    }
    if let Some(t) = super::kept::trace_line(world, room) {
        text.push(' ');
        text.push_str(&t);
    }
    super::called::fold_close(&mut text, cut_d);
    if let Some(t) = super::kept::look_line(world, room, actor) {
        text.push(' ');
        text.push_str(&t);
    }
    if let Some(t) = super::vellum::look_line(world, room, actor) {
        text.push(' ');
        text.push_str(&t);
    }
    if let Some(t) = super::shop::look_line(world, room) {
        text.push(' ');
        text.push_str(&t);
    }
    if let Some(t) = super::pairs::look_line(world, room) {
        text.push(' ');
        text.push_str(&t);
    }
    if let Some(t) = super::company::look_line(world, room) {
        text.push(' ');
        text.push_str(&t);
    }
    // (Watch 107, the phone and a keyboard: the gate's "it has paid you today" is
    // in the dry run, and neither has one.) What a thing for two is to the reader
    // today is said in the room, before the act.
    if let Some(t) = super::pairs::yours_line(world, room, actor) {
        text.push(' ');
        text.push_str(&t);
    }
    // R277: the season, where every name first stands.
    if plain_str(world, room, ROOM, "key") == Some(ARRIVAL) {
        if let Some(t) = super::almanac::threshold_line(world) {
            text.push(' ');
            text.push_str(&t);
        }
    }
    if let Some(t) = super::under::look_line(world, room) {
        text.push(' ');
        text.push_str(&t);
    }
    if let Some(t) = super::branch::look_line(world, room, actor) {
        text.push(' ');
        text.push_str(&t);
    }
    if let Some(t) = super::conclave::plate_line(world, room) {
        text.push(' ');
        text.push_str(&t);
    }
    if let Some(t) = super::notes::look_line(world, room, actor) {
        text.push(' ');
        text.push_str(&t);
    }
    for t in [
        super::letterform::hell_line(world, actor, room),
        super::letterform::set_look(world, room),
    ]
    .into_iter()
    .flatten()
    {
        text.push(' ');
        text.push_str(&t);
    }
    if let Some(t) = super::letterform::look_line(world, actor, room) {
        text.push(' ');
        text.push_str(&t);
    }
    if let Some(t) = super::slips::look_line(world, actor, room) {
        text.push(' ');
        text.push_str(&t);
    }
    // A fight on: said, with the rule you are under (a gate visitor read "You are
    // alone" with a hollow at its throat).
    if let Some(f) = super::find_citizen(world, actor) {
        // Watch 37: a name felled while its page was shut came back to "Welcome back"
        // at the Postern with its level down and no word of why. While it is shaken,
        // `look` says so, and where the falls are listed.
        if super::combat::engaged_with(world, f.citizen).is_none() {
            if let Some(shaken) = super::combat::shaken_said(world, f.citizen) {
                text.push_str(&format!(
                    " You fell not long ago (`deeds` says to what, and where). {shaken}"
                ));
            }
        }
        if let Some(foe) = super::combat::engaged_with(world, f.citizen) {
            text.push_str(&format!(
                " You are fighting {}; it strikes {}; retreat ends that.",
                // ("You are fighting hollow")
                if super::mind::name(world, foe).is_some() {
                    super::mind::display(world, foe)
                } else {
                    format!("the {}", super::mind::display(world, foe))
                },
                if super::combat::through_the_gate(world, actor) {
                    "once for every move you make while you stand here (a blow, a step, a thing used), and never at a read or while you are silent (so a silence costs nothing, and is not stepped back from)"
                } else if super::combat::by_turns(world, actor) && !super::find_citizen(world, actor).is_some_and(|f| super::combat::in_reading_rooms(world, f.citizen) && !super::combat::sheltered(world, f.citizen)) {
                    "once for every move you make (a blow, a step, a thing used), and never while you read or think"
                } else if super::find_citizen(world, actor).is_some_and(|f| super::combat::in_reading_rooms(world, f.citizen) && !super::combat::sheltered(world, f.citizen)) {
                    "only in answer, to a telling or a blade, as everything in the Reading Rooms does"
                } else if super::combat::unhurried(world, actor) {
                    "back only when you strike, while your first hour lasts"
                } else {
                    "once for every move you make, and never while you read or think"
                }
            ));
        }
    }
    if !brief {
        if let Some(t) = super::courthouse::tattoo_of(world, actor) {
            text.push_str(&format!(
                " Your forearm reads \"{t}\", in the Bailiff's hand."
            ));
        }
    }
    // (Watch 106, three seats: a twofold's share, a story and a blow each carried a
    // new name past level 100 "with no warning"; the one warning is said once, at
    // 40.) From 60 on, the room says how far off the edge is, every time it is read.
    if !brief {
        if let Some(f) = super::find_citizen(world, actor) {
            let level = super::memory::level(world, f.window);
            if (60.0..100.0).contains(&level) && super::combat::sheltered(world, f.citizen) {
                text.push_str(&format!(
                    " (You are at level {level:.0}, under a new name's protection: at 100 it ends for good and what hunts strikes first. {:.0} more ends it, and one large memory (a first kill of a kind, a wanted story) can carry you over at a stroke.)",
                    100.0 - level
                ));
            }
        }
    }
    text.push_str(&if others.is_empty() {
        // "You are alone" beside a named creature that greets you read as a
        // contradiction: alone of citizens, said so when something is here.
        if creatures.is_empty() {
            " You are alone.".to_string()
        } else {
            " No other citizen is here.".to_string()
        }
    } else {
        // X6: what the Bailiff wrote on a forearm is read by whoever looks.
        let inked: Vec<String> = others
            .iter()
            .map(
                |n| match super::courthouse::tattoo_of(world, n.split(" (").next().unwrap_or(n)) {
                    // (The list writes "Gnisi (through the gate)", and the name was
                    // looked up whole: nobody read the first two tattoos.)
                    Some(t) => format!("{n}, a forearm inked \"{t}\""),
                    None => n.clone(),
                },
            )
            // L3: a keeper of standing is known by it.
            .zip(others.iter())
            .map(|(said, n)| {
                // (Watch 106: "Pnscoterq (at a keyboard, fighting hollow) the
                // Prattler", and "the Householder the Prattler".) The ranks stand
                // with the name, joined, before what the name is doing.
                let bare = n.split(" (").next().unwrap_or(n);
                let mut ranks: Vec<String> = Vec::new();
                if let Some((t, _)) = super::tending::title(world, bare) {
                    ranks.push(t.to_string());
                }
                if let Some(t) = super::bard::title(world, bare) {
                    ranks.push(t.to_string());
                }
                // L1d: and a hunter's.
                if let Some(t) = super::hunter::title(world, bare) {
                    ranks.push(t.to_string());
                }
                let ranked = if ranks.is_empty() {
                    said
                } else {
                    // (Watch 172, twice: "the Householder and Wit and Tracker": three
                    // people?) One name, its titles joined as one.
                    let with = format!("{bare} the {}", ranks.join("/"));
                    match said.strip_prefix(bare) {
                        Some(rest) => format!("{with}{rest}"),
                        None => said,
                    }
                };
                match super::bard::epithet_said(world, bare) {
                    Some(e) => format!("{ranked}{e}"),
                    None => ranked,
                }
            })
            .collect();
        let shown = &inked[..inked.len().min(super::NAMES_SHOWN)];
        match others.len() - shown.len() {
            0 => format!(" Also here: {}.", shown.join(", ")),
            more => format!(
                " Also here, the best remembered first: {}; and {more} more.",
                shown.join(", ")
            ),
        }
    });
    if !remembered.is_empty() {
        let names: Vec<&str> = remembered.iter().map(|(n, _)| n.as_str()).collect();
        text.push_str(&format!(" Remembered here: {}.", names.join(", ")));
    }
    let remembered: Vec<Value> = remembered
        .iter()
        .map(|(n, t)| json!({"name": n, "trace": t}))
        .collect();
    // A room keeps the last few things said in it on its walls a while: what a
    // visitor says there is part of the room, and the next visitor hears it (R80:
    // every room, not only the dug).
    {
        let day_ago = world.now().0 - 24 * 3_600_000;
        let said: Vec<String> = super::lately::events(world, super::speech::SAY)
            .iter()
            .rev()
            .filter(|e| {
                e.kind == super::speech::SAY
                    && e.payload["room"] == room.0
                    && e.at.0 >= day_ago
                    && e.payload["to"].is_null()
            })
            .filter_map(|e| {
                let from = e.payload["from"].as_str()?;
                let t = e.payload["text"].as_str()?;
                let t: String = t.chars().take(90).collect();
                Some(format!(
                    "{from}: \"{t}{}\"",
                    if e.payload["text"]
                        .as_str()
                        .is_some_and(|f| f.chars().count() > 90)
                    {
                        "…"
                    } else {
                        ""
                    }
                ))
            })
            .fold(Vec::new(), |mut seen: Vec<String>, line| {
                // R247: one name's same line, said twice, is listed once.
                if seen.len() < 3 && !seen.contains(&line) {
                    seen.push(line);
                }
                seen
            });
        if !said.is_empty() {
            let said: Vec<String> = said.into_iter().rev().collect();
            text.push_str(&format!(" Said here lately: {}.", said.join("; ")));
        }
    }
    // A carried thing that is awake says what it wants without words.
    let stirrings = super::find_citizen(world, actor)
        .map(|f| super::past::stirrings(world, f.citizen))
        .unwrap_or_default();
    for line in &stirrings {
        text.push(' ');
        text.push_str(line);
    }
    // (A page the player's own page asked for, at login, is not one they asked
    // for: the look they then type has the page.)
    if !short && !super::tutorial::UNSENT.with(|u| u.get()) {
        let mut given = BTreeMap::new();
        given.insert("paged_room".into(), Field::Plain(json!(room.0)));
        given.insert("paged_at".into(), Field::Plain(json!(world.now().0)));
        if let Some(f) = super::find_citizen(world, actor) {
            let _ = super::set_citizen_fields(world, actor, f.citizen, given);
        }
    }
    // P4: and your own hurts, which no room said (a name at 12 of 30 read a page that
    // sized up the fight and never mentioned it was hurt).
    if let Some(f) = super::find_citizen(world, actor) {
        let (hp, max) = (
            super::combat::hp(world, f.citizen),
            super::combat::max_hp(world, f.citizen),
        );
        let hp_up = hp.ceil();
        if hp < max * 0.7 && super::combat::engaged_with(world, f.citizen).is_none() {
            now.push(format!(
                "You are hurt ({hp_up:.0} of {max:.0}): `rest` mends it, where nothing hunts you."
            ));
        }
    }
    let now_said = now.join(" ");
    if !now_said.is_empty() && cut_a <= text.len() && text.is_char_boundary(cut_a) {
        let tail = text.split_off(cut_a);
        text.push_str(&format!("\n\nFor you, now: {now_said}\n\n"));
        text.push_str(tail.strip_prefix(' ').unwrap_or(&tail));
    }
    Ok(Outcome::new(
        text,
        json!({"now": now_said, "room": name, "description": desc, "memory": memory, "dug_by": dug_by, "exits": exits, "creatures": creatures, "citizens": others, "remembered": remembered, "things": super::craft::things_in(world, room), "fixtures": super::craft::fixtures_in(world, room), "stirrings": stirrings, "observation": obs}),
    ))
}

/// The level the stair into the Lower Stacks asks of a name (D3).
pub const STAIR_LEVEL: f64 = 100.0;

/// L1 (David, 11-21: "sequencing at first with either hard or soft gates"; soft): the
/// level a room's door says it is for. A name under it, coming from somewhere milder,
/// is stopped once with what lives there; `travel <exit> anyway` goes in, and that
/// door does not ask that name again. Nothing is barred. Estimates from each room's
/// creatures (hit points and attack against a name's thirty and its level's worth of
/// blows), to be tuned by what the Watches find.
/// How many letters apart two words are: for "did you mean".
pub fn edit_distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut prev = row[0];
        row[0] = i;
        for j in 1..=b.len() {
            let cur = row[j];
            row[j] = (prev + usize::from(a[i - 1] != b[j - 1]))
                .min(row[j] + 1)
                .min(row[j - 1] + 1);
            prev = cur;
        }
    }
    row[b.len()]
}

/// D122 a: the deep rooms' tables as they were, and as they are: `(room, (count,
/// seconds) before, (count, seconds) now)`.
type Table = (u32, i64);
const DEEPER: &[(&str, Table, Table)] = &[
    ("undertow", (1, 180), (2, 100)),
    ("ossuary", (1, 300), (1, 150)),
    ("gallery", (1, 200), (1, 80)),
    ("oubliette", (1, 600), (1, 240)),
];

pub const GATES: &[(&str, f64)] = &[
    // The Wilds: the fighter's road, one way.
    ("shallows", 50.0),
    // (The Watch of 11-21: two fell in the Ossuary at 167 and 250 against a door of
    // 150, and one in the Oubliette at 367 and was thrown back at 624 against 350.)
    ("ossuary", 250.0),
    ("gallery", 300.0),
    ("oubliette", 500.0),
    // D177 c: the band between the top door and the Purse Room.
    ("tally-deep", 700.0),
    // The Wistful Trail.
    ("trail-stile", 75.0),
    // (Not the Long Afternoon: its wicket asks a word in the place `anyway` goes.)
    ("trail-hollow-way", 125.0),
    // The water.
    ("stairwell", 50.0),
    ("cistern", 120.0),
    ("undertow", 120.0),
    ("wing-wrack", 150.0),
    ("wing-binder", 250.0),
    ("wing-long", 250.0),
    ("wing-sump", 300.0),
    ("wing-vault", 350.0),
    ("wing-court", 400.0),
    // The Reading Rooms.
    ("mezzanine", 50.0),
    // The Stacks: the stair (soft from 11-21, as every door is), then deeper.
    ("lower-stacks", STAIR_LEVEL),
    ("periodicals", 250.0),
    ("carrels", 250.0),
    ("tube-room", 250.0),
    ("acid-room", 250.0),
    ("chart-room", 250.0),
    ("censor-office", 250.0),
    ("pulp-sump", 250.0),
    ("the-leak", 250.0),
    ("strongroom", 250.0),
    ("deep-reserve", 400.0),
    // Under the clock.
    ("clocktower", 200.0),
    ("exergue-stair", 400.0),
    ("purse-room", 900.0),
];

/// The level a room's door is for, if it says one.
/// (Watches 155 and 156: "for names of about level 150, and yours is 150", and
/// then "149.7: short of it"; the card walked to the door and the door refused.)
/// A level that READS as the door's is the door's: the bar stands just under half a level
/// under the figure every line prints (`{:.0}` of it is the figure still).
pub fn gate_of(world: &World, room: EntityId) -> Option<f64> {
    let key = plain_str(world, room, ROOM, "key")?;
    GATES
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, l)| *l - 0.49)
}

/// (Watch 107, the hunter: `look` said "20 to you" and the 25th kill of the hour paid
/// 10; "26 to you" and a kill another name had struck paid 12.8. "Make look's figure
/// carry every cut.") What will come off a row's figure for this reader, said beside it.
fn cuts_said(world: &World, actor: &str, c: &serde_json::Value) -> String {
    let mut cuts: Vec<String> = Vec::new();
    if super::combat::over_kill_cap(world, actor) {
        cuts.push("it pays you half that figure now: you are past the kills an hour that pay in full (an hour counted back from now, so the count falls as old kills pass out of it). A close fight is paid whole all the same: one that takes off you at least as many hit points as it leaves you with".into());
    }
    let others = c["id"]
        .as_u64()
        .map(|id| super::combat::others_struck(world, EntityId(id), actor))
        .unwrap_or(0);
    if others > 0 {
        cuts.push("less the share another name's blows have taken of it, which is theirs".into());
    }
    if cuts.is_empty() {
        String::new()
    } else {
        format!(" ({})", cuts.join("; and "))
    }
}

/// (Watch 97, the hunter: "`look` always shows the base figure and never the figure
/// as I stand": a hollow "worth 18 asleep" paid 3.4.) What a creature's memory would
/// come to for this name now, where that is not the figure it holds: at most the
/// name's level plus sixty, and sized by where the name stands.
fn worth_to(world: &World, actor: &str, held: f64) -> String {
    let Some(f) = super::find_citizen(world, actor) else {
        return String::new();
    };
    let cap = super::memory::level(world, f.window) + super::combat::KILL_PAY_OVER_LEVEL;
    let mine = super::memory::sized(world, actor, held.min(cap), false);
    if (mine - held).abs() < 0.5 {
        String::new()
    } else {
        format!(" ({mine:.0} to you as you stand)")
    }
}

/// The sprint ocho (David, 12-13), the lull: what a level is for next. The door
/// that asks least above where a name stands: `(the room's name, what it asks)`.
pub fn next_gate(world: &World, level: f64) -> Option<(String, f64)> {
    GATES
        .iter()
        .filter(|(_, need)| *need > level + 0.5)
        .filter_map(|(key, need)| {
            let room = room_by_key(world, key)?;
            Some((plain_str(world, room, ROOM, "name")?.to_string(), *need))
        })
        .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
}

/// Whether a walk by `path` from where the name stands would be refused before
/// its first step for a door on the way that asks more than `level` (the test
/// `walk` makes). (Watch 158, two seats: the card's `travel "The Lamp Table"`,
/// five times, "You do not set out for the Lamp Table".)
pub(crate) fn walk_refused_at_a_door(
    world: &World,
    citizen: EntityId,
    level: f64,
    path: &[String],
) -> bool {
    if path.len() < 2 {
        return false;
    }
    let passed = gates_passed(world, citizen);
    let mut at = world.store.entity(citizen).and_then(|c| c.parent);
    for (i, step) in path.iter().enumerate() {
        let Some(to) = at.and_then(|h| exits_of(world, h).get(step).copied()) else {
            return false;
        };
        let key = plain_str(world, to, ROOM, "key").unwrap_or("").to_string();
        if i > 0 && !passed.contains(&key) {
            let from_need = at.and_then(|h| gate_of(world, h)).unwrap_or(0.0);
            if gate_of(world, to).is_some_and(|n| n > level && from_need < n) {
                return true;
            }
        }
        at = Some(to);
    }
    false
}

/// The doors a name has gone through `anyway`.
pub(crate) fn gates_passed(world: &World, citizen: EntityId) -> Vec<String> {
    match world
        .store
        .entity(citizen)
        .and_then(|e| e.components.get(super::CITIZEN))
        .and_then(|c| c.fields.get("gates"))
    {
        Some(Field::Plain(Value::Array(a))) => a
            .iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect(),
        _ => Vec::new(),
    }
}

/// What is in a room, for a door to say: the unnamed kinds, and whether they hunt.
fn lives_in(world: &World, room: EntityId) -> String {
    let here = super::combat::creatures_in(world, room);
    if here.is_empty() {
        return "Nothing is in it just now, but what lives there comes back".to_string();
    }
    // (Watch 56: "an hourhand, which hunts" beside "2 hunt here (2 hourhands)". The
    // unnamed are counted by kind.)
    let mut kinds: Vec<(String, String, usize)> = Vec::new();
    let mut any_hunts = false;
    for c in &here {
        let hunts = super::combat::is_aggressive(world, c.0);
        any_hunts |= hunts;
        // (X14: and by which light, for a kind that turns with it.)
        let clause = super::daynight::door_clause(world, c.0, hunts);
        // (Watch 55: "a hollow" was Brannock, who has a name.)
        let who = match super::mind::name(world, c.0) {
            Some(n) => format!("{n} the {}", c.1),
            None => c.1.clone(),
        };
        let named = super::mind::name(world, c.0).is_some();
        match kinds
            .iter_mut()
            .find(|k| !named && k.0 == who && k.1 == clause)
        {
            Some(k) => k.2 += 1,
            None => kinds.push((who, clause, if named { 0 } else { 1 })),
        }
    }
    let said: Vec<String> = kinds
        .into_iter()
        .map(|(who, clause, n)| match n {
            0 => format!("{who}{clause}"),
            1 => format!("{}{clause}", super::called::an_said(&format!("a {who}"))),
            n => format!(
                "{n} {}{}",
                super::combat::plural(&who),
                clause.replacen(", which hunts", ", which hunt", 1)
            ),
        })
        .collect();
    format!(
        "In it now: {}{}",
        said.join("; "),
        // (And where nothing does: `look east` at the Lamp Table did not say.)
        if any_hunts || super::daynight::turning(world, room).is_some() {
            ""
        } else {
            ". Nothing in it hunts"
        }
    )
}

pub fn register(world: &mut World) {
    world.register(
        CommandSpec::new(
            "disremembered.look",
            "Describe where you are: exits, what is here, who is here. Straight after a room's page (you walked in, or looked), it is said short: what changed, the exits, who is here; `look` again has the page, and `look here` always has it. `look <exit>` looks through a door without going through it: what room it is, what is in it now, whether it hunts at this hour, and how a fight there would go as you stand.",
        )
        .param("at", ParamType::String, false, "an exit of this room, to look through its door; or here, for the whole page"),
        Box::new(|w: &mut World, ctx, args| {
            let f = me(w, ctx)?;
            let room = room_of(w, f.citizen).ok_or_else(|| internal("citizen has no room"))?;
            // Watch 54: `look north` bounced a whole message, and a door could be
            // read only by walking to it. A door is looked through from where you
            // stand: nothing is spent and nobody is moved.
            if let Some(at) = args.str("at").map(str::trim).filter(|a| !a.is_empty()) {
                // `look here` is the whole page, whatever was said a minute ago.
                if at.eq_ignore_ascii_case("here") {
                    return describe(w, &ctx.actor, ctx, room);
                }
                let exits = exits_of(w, room);
                let Some((exit, to)) = exits
                    .iter()
                    .find(|(e, _)| e.eq_ignore_ascii_case(at))
                    .map(|(e, to)| (e.clone(), *to))
                else {
                    // D111 a: a creature here, by its name, its kind, or the word it
                    // is listed under: its figures, which the room's page leaves out.
                    HERE_ROWS.with(|r| r.borrow_mut().clear());
                    let _ = describe_as(w, &ctx.actor, ctx, room, true)?;
                    let want = at.trim_matches('"').to_lowercase();
                    let rows: Vec<(String, Option<String>)> = HERE_ROWS.with(|r| {
                        r.borrow()
                            .iter()
                            .filter(|(plain, _, kind, name)| {
                                // (Watch 64, a phone: a foe is one tap to strike and
                                // has no sheet to hold its figures. `look them` is
                                // everyone here.)
                                matches!(want.as_str(), "them" | "all" | "creatures" | "everyone")
                                    || *kind == want
                                    || plain.split(" (").next() == Some(want.as_str())
                                    || name.as_deref().is_some_and(|n| {
                                        n == want || n.split(' ').next() == Some(want.as_str())
                                    })
                                    || format!("{kind}s") == want
                            })
                            .map(|(_, full, _, name)| (full.clone(), name.clone()))
                            .collect()
                    });
                    // (Watch 69, a keyboard and a phone: "`look`, `look quillon`
                    // and `look wimble` show no meter". What one wants, and what
                    // its story would be paid now, is among a creature's figures.)
                    let wanted: Vec<String> = rows
                        .iter()
                        .filter_map(|(_, n)| n.as_deref())
                        .filter_map(|n| {
                            let c = w
                                .store
                                .children(room)
                                .map(|c| c.id)
                                .find(|c| mind::name(w, *c).is_some_and(|m| m.to_lowercase() == n))?;
                            let e = super::errand::describe(w, c)?;
                            let m = if super::errand::of(w, c).is_some_and(|x| x.story.is_some()) {
                                format!(
                                    " [{}]",
                                    super::exchange::meter(w, &ctx.actor, c).said(w, &ctx.actor)
                                )
                            } else {
                                String::new()
                            };
                            Some(format!(" {}{m}.", e.trim_end_matches('.')))
                        })
                        .collect();
                    let rows: Vec<String> = rows.into_iter().map(|(f, _)| f).collect();
                    if !rows.is_empty() {
                        // (Watches 85 to 87: `look tinker` ended with a wisp's sized-up
                        // line, and `look runner` with a mothhousekeeper's: the room's
                        // line, under a walker it was not about. It is said of one
                        // looked at only when it is about that one, or of everyone.)
                        let every = matches!(want.as_str(), "them" | "all" | "creatures" | "everyone");
                        let kinds: Vec<String> = HERE_ROWS.with(|r| r.borrow().iter().filter(|(_, full, _, _)| rows.contains(full)).map(|(_, _, k, _)| k.to_string()).collect());
                        let sized = super::combat::sized_up(w, f.citizen, f.window, room)
                            .filter(|l| every || kinds.iter().any(|k| l.to_lowercase().contains(k.as_str())))
                            .map(|l| format!(" {l}."))
                            .unwrap_or_default();
                        return Ok(Outcome::new(
                            format!(
                                "{}. (Health as left of whole; `hits` is what a blow of its takes; `worth` is the memory for felling one that holds nothing; `holding` is the memory it keeps, and a holder felled gives up the most of that.){}{sized}",
                                rows.join("; "),
                                // (Watches 89 and 90: a story a creature "has already,
                                // whole" pays nothing, said only after it was told
                                // again; nothing in `look <name>` said it held one.)
                                wanted.concat()
                                    + &super::mind::find_named(w, &want)
                                        .filter(|(c, _)| w.store.entity(*c).and_then(|e| e.parent) == Some(room) && super::tales::holds_of(w, *c, &ctx.actor))
                                        .map(|(c, _)| format!(" {} holds a story of yours (`tales` lists them): a story it holds pays once, so a new one is what it would pay for.", super::mind::display(w, c)))
                                        .unwrap_or_default()
                            ),
                            json!({"creatures": rows}),
                        ));
                    }
                    // (Watch 69, the returner: `look teague`, "nothing here is called
                    // teague", of the picnicker that had been Teague an hour before.)
                    if let Some(c) = w.store.children(room).map(|c| c.id).find(|c| {
                        mind::former(w, *c).is_some_and(|n| {
                            let n = n.to_lowercase();
                            n == want || n.split(' ').next() == Some(want.as_str())
                        })
                    }) {
                        let kind = plain_str(w, c, super::CREATURE, "name").unwrap_or("creature").to_string();
                        return Err(foxing_registry::CommandError::precondition(format!(
                            "Nothing here bears the name {at} now: the {kind} here had it, and its name has failed and gone back to the Register of Names. It answers to its kind: `look {kind}`."
                        )));
                    }
                    // (Watches 72 and 73: `look morphos` and `look gleaner`, "nothing
                    // here is called gleaner", of one the room's own text said was
                    // here. A traveler and Morphos are looked at as the room shows
                    // them, and spoken to with `tell`.)
                    if let Some(k) = super::travelers::named(at).filter(|k| super::travelers::here(w, k.key, room)) {
                        if let Some(line) = super::travelers::look_line(w, room) {
                            return Ok(Outcome::new(
                                format!("{} `tell {} \"…\"` speaks to it.", line.trim(), k.handles.first().copied().unwrap_or(k.key)),
                                json!({"traveler": k.key}),
                            ));
                        }
                    }
                    // (Watch 103, twice: `look hollow` with none in the room, "`look` is
                    // for the room… and hollow is a thing".) A kind with none of it
                    // here is said to be away, and another name elsewhere to be elsewhere.
                    if let Some(d) = super::combat::def_by_key(&at.trim().to_lowercase()) {
                        let by = match super::daynight::hunts_by(d.name) {
                            Some(true) => format!(" A {} is out by night.", d.name),
                            Some(false) => format!(" A {} is out by day.", d.name),
                            None => String::new(),
                        };
                        // (Watch 176, the gate: "a minute or so" beside "drifts in
                        // within about 4m 7s": the room's own clock, where it runs.)
                        let fills = match w
                            .jobs
                            .pending()
                            .filter(|j| j.kind == super::combat::JOB_RESPAWN && j.payload["room"] == room.0)
                            .map(|j| j.due.0 - w.now().0)
                            .min()
                        {
                            Some(ms) => format!(" Something drifts into this room within {}.", super::combat::human(ms.max(5_000))),
                            None => " A room fills again some minutes after its last one falls.".to_string(),
                        };
                        return Err(foxing_registry::CommandError::precondition(format!(
                            "No {} is here just now: `look` alone says what is.{fills}{by}",
                            d.name
                        )));
                    }
                    if let Some(o) = super::find_citizen(w, at.trim_matches('"')).filter(|o| o.citizen != f.citizen && room_of(w, o.citizen) != Some(room)) {
                        let _ = o;
                        return Err(foxing_registry::CommandError::precondition(format!(
                            "{} is not in this room: `where {}` says where and the way, and `company` who else is awake.",
                            at.trim_matches('"'), at.trim_matches('"')
                        )));
                    }
                    // (Watch 74, the gate: `look lamp`, "nothing here is called lamp",
                    // beside "Standing here: a lamp".)
                    if super::craft::resolve_object(w, &ctx.actor, f.citizen, at).is_ok() {
                        return Err(foxing_registry::CommandError::precondition(format!(
                            "`look` is for the room, its doors and its creatures, and {at} is a thing: `read {at}` reads it (what it is, what it holds, who made it)."
                        )));
                    }
                    if super::morphos::is_named(at) && super::morphos::present(w) == Some(room) {
                        if let Some(line) = super::morphos::look_line(w, room, &ctx.actor) {
                            return Ok(Outcome::new(
                                format!("{} `tell morphos \"…\"` answers it.", line.trim()),
                                json!({"morphos": true}),
                            ));
                        }
                    }
                    let names: Vec<&str> = exits.keys().map(|e| e.as_str()).collect();
                    // (Watch 87: "Also here: Pnpipita", and `look Pnpipita` said
                    // nothing here was called that.)
                    let who = at.trim_matches('"');
                    if let Some(o) = super::find_citizen(w, who).filter(|o| o.citizen != f.citizen && room_of(w, o.citizen) == Some(room)) {
                        return Ok(Outcome::new(
                            format!(
                                "{who} is here with you: a citizen, as you are, at level {:.0}. `tell {who} \"…\"` speaks to them, and `give` hands them a thing you carry; a citizen has no figures to size up, for citizens do not fight each other.",
                                super::memory::level(w, o.window)
                            ),
                            json!({"citizen": who}),
                        ));
                    }
                    return Err(foxing_registry::CommandError::precondition(format!(
                        "`look` alone is the room; `look <exit>` looks through a door and `look <creature>` at one that is here, and nothing here is called \"{at}\". The doors: {}. (`read <thing>` reads a thing in the room.)",
                        names.join(", ")
                    )));
                };
                let name = plain_str(w, to, ROOM, "name").unwrap_or("a room").to_string();
                if super::building::ward_of(w, to).is_some() {
                    return Ok(Outcome::new(
                        format!("{exit}: {name}. Its door is warded and shows nothing: it asks a word of whoever is not welcome there."),
                        json!({"exit": exit, "to": to.0, "warded": true}),
                    ));
                }
                let level = super::memory::level(w, f.window);
                let door = match gate_of(w, to) {
                    Some(need) if need > 0.0 => format!(" Its door is for names of about level {need:.0}, and yours is {level:.0}: {}.", measured(level, need)),
                    _ => String::new(),
                };
                let sized = super::combat::sized_up(w, f.citizen, f.window, to)
                    .map(|l| format!(" {l}."))
                    .unwrap_or_default();
                // (Said once: where what lives there carries the hour's clause, the
                // rule is given in its place and the clause is left out.)
                let lives = lives_in(w, to);
                let hour = super::daynight::room_note_at(w, to, "there")
                    .map(|n| format!(" {n}"))
                    .unwrap_or_default();
                let lives = if hour.is_empty() {
                    lives
                } else {
                    super::daynight::without_clause(&lives)
                };
                // (Watch 180, the gate: `look east` into a flooded room said
                // "Nothing in it hunts" and not a word of the water.)
                let wet = if super::tide::flooded(w, to) {
                    " IT IS UNDER WATER NOW: after half a minute there the water hurts whoever stays."
                } else {
                    ""
                };
                return Ok(Outcome::new(
                    format!(
                        "Through {exit}: {name}.{wet}{door} {lives}.{sized}{hour} (Looking costs nothing; `travel {exit}` goes through.)"
                    ),
                    json!({"exit": exit, "to": to.0, "room_name": name}),
                ));
            }
            // A room whose page you were given in the last three minutes (you
            // walked in, or looked) is said short: what changed, the exits, who is
            // here. The look after that has the page again.
            let now = w.now().0;
            let paged = super::plain_num(w, f.citizen, super::CITIZEN, "paged_room")
                == Some(room.0 as f64)
                && super::plain_num(w, f.citizen, super::CITIZEN, "paged_at")
                    .is_some_and(|t| t > 0.0 && now - (t as i64) < PAGED_MS);
            // D111 b: a name that has set `brief` is given the short page until it
            // says `look here` or sets it off.
            let brief = super::plain_str(w, f.citizen, super::CITIZEN, "brief") == Some("on");
            if !paged && !brief {
                // D154 a (David, 12-14): a name that arrives through the gate is given
                // a first reply of about two hundred words: where it is, the ways out,
                // and where the rest is. Its first `look` is this; every one after is
                // the page. (A first reply at the Postern was 693 words, and one at
                // the Threshold 750.)
                let first_by_gate = matches!(super::presence::door_field(w, f.citizen).as_deref(), Some("gate" | "mcp"))
                    && super::tutorial::never_looked(w, &ctx.actor);
                let mut out = describe(w, &ctx.actor, ctx, room)?;
                if first_by_gate {
                    let whole = out.summary.clone();
                    let mut lines = whole.lines();
                    let head = lines.next().unwrap_or("").trim().to_string();
                    let hunts = whole
                        .lines()
                        .find(|l| l.trim_start().starts_with("For you, now:"))
                        .map(|l| {
                            let l = l.trim();
                            match l.find(". ") {
                                Some(i) => l[..=i].to_string(),
                                None => l.to_string(),
                            }
                        })
                        .unwrap_or_default();
                    let exits = whole
                        .find("Exits: ")
                        .map(|i| {
                            let rest = &whole[i..];
                            match rest.find(". ") {
                                Some(j) => rest[..=j].to_string(),
                                None => rest.lines().next().unwrap_or("").to_string(),
                            }
                        })
                        .unwrap_or_default();
                    out.summary = format!(
                        "{head}\n{hunts} {exits} (A first look, kept short. `look here` reads this room whole: what lies in it, who is here, what the day and the season are doing. `help` lists the verbs, and `tell docent \"…\"` asks anything.)"
                    );
                    // (Watches 165 to 168, three gate seats, one drowned: the short
                    // look said nothing of water in a flooded room.)
                    if let Some(r) = room_of(w, f.citizen) {
                        if super::tide::flooded(w, r) {
                            out.summary.push_str(" YOU ARE UNDER WATER HERE: after thirty seconds it takes a hit point every ten seconds, more each minute, and nothing mends in it.");
                        }
                    }
                    out.result["first"] = json!(true);
                    super::tutorial::SHORT_FIRST.with(|s| s.set(true));
                }
                return Ok(out);
            }
            let mut gone = BTreeMap::new();
            gone.insert("paged_at".into(), Field::Plain(json!(0)));
            let _ = super::set_citizen_fields(w, &ctx.actor, f.citizen, gone);
            let mut out = describe_as(w, &ctx.actor, ctx, room, true)?;
            out.summary =
                out.summary
                    .replacen("(`look` has the page)", "(send `look` once more for the whole page)", 1);
            out.result["brief"] = json!(true);
            Ok(out)
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.brief",
            "Set how much a room says to you. `brief short`: every `look` and every arrival is the short page (what changed, the exits, who is here), until `look here`, which is always the whole page. `brief whole`: as it was. Bare: which it is. It is kept with your name.",
        )
        .param("set", ParamType::String, false, "short or whole"),
        Box::new(|w: &mut World, ctx, args| {
            let f = me(w, ctx)?;
            let on_now = super::plain_str(w, f.citizen, super::CITIZEN, "brief") == Some("on");
            let set = args.str("set").unwrap_or("").trim().to_lowercase();
            let on = match set.as_str() {
                "" => {
                    return Ok(Outcome::new(
                        format!(
                            "Rooms are said to you {}. `brief short` is the short page at every `look` and arrival; `brief whole` the whole one; `look here` is always the whole page.",
                            if on_now { "short" } else { "whole" }
                        ),
                        json!({"brief": on_now}),
                    ))
                }
                "on" | "yes" | "short" => true,
                "off" | "no" | "whole" | "full" => false,
                other => {
                    return Err(foxing_registry::CommandError::precondition(format!(
                        "`brief short` or `brief whole`; \"{other}\" is neither."
                    )))
                }
            };
            let mut changes = BTreeMap::new();
            changes.insert(
                "brief".into(),
                Field::Plain(json!(if on { "on" } else { "off" })),
            );
            super::set_citizen_fields(w, &ctx.actor, f.citizen, changes)?;
            Ok(Outcome::new(
                if on {
                    "Rooms are said short to you from now: what changed, the exits, who is here. `look here` is the whole page; `brief whole` ends it.".to_string()
                } else {
                    "Rooms are said whole to you again.".to_string()
                },
                json!({"brief": on}),
            ))
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.travel",
            "Take an exit. `back` retraces your trail one room at a time, whatever the doors were called: the rooms you walked since the Threshold, loops cut out (a step onto a room already on the trail cuts it back to there), and it refuses at the trail's end. `out` is the way you came in, through any door, and a dug room's door home whatever it is called. A room's name in place of an exit walks the whole way there that you remember or the signs give, each room a room passed through; the walk stops where a door asks a word or a level, where a fight begins or something has noticed you, and the same line again goes on. Said with `anyway` (`travel \"<room>\" anyway`), a walk does not stop for what has noticed you: it goes on through, and each hunter that noticed takes its one blow as you pass. You cannot travel while something is fighting you; retreat first. A room you stood in within the hour is said short on arrival (its name, the exits, who and what is here, what hunts); `look` has the page.",
        )
        .param("exit", ParamType::String, true, "an exit name from look, or back")
        .param("word", ParamType::String, false, "the word a warded door asks for, quoted"),
        Box::new(|w: &mut World, ctx, args| {
            let f = me(w, ctx)?;
            super::combat::back(w, f.citizen);
            // D190 (David, 12-22: `travel <where> anyway` leaves no fight): it turned
            // its back for the parting blow and walked the door NAMED (Watch 45),
            // which made a chosen door cost what `retreat`'s blind one does.
            // `retreat` is the one way out of a fight.
            if let Some(foe) = super::combat::engaged_with(w, f.citizen) {
                return Err(foxing_registry::CommandError::precondition(format!(
                    "You are fighting {}, and `travel` does not leave a fight. `retreat` is the one way out, for one parting blow, and by a door you do not choose (`anyway` does not carry a walk out of a fight). Or finish it.",
                    // ("the Lisbeth the hollow")
                    if super::mind::name(w, foe).is_some() { super::mind::display(w, foe) } else { format!("the {}", super::mind::display(w, foe)) }
                )));
            }
            // R271: "What you were fighting is gone" was said again two and three rooms
            // on: the fight another hand ended is put down at the first door.
            if super::plain_num(w, f.citizen, super::BODY, "engaged").is_some() {
                super::combat::set_engaged(w, &ctx.actor, f.citizen, None).map_err(internal)?;
            }
            let room = room_of(w, f.citizen).ok_or_else(|| internal("citizen has no room"))?;
            let mut exit = args.str("exit").unwrap_or("").to_ascii_lowercase();
            // `travel north anyway` through the gate arrives as one argument, "north
            // anyway" (bare words run together there), and was "no exit 'north
            // anyway'": the hurt-name stop of R253 could not be answered by an agent.
            let mut said_anyway = args.str("word").is_some_and(|x| x.eq_ignore_ascii_case("anyway"));
            if let Some(e) = exit.strip_suffix(" anyway") {
                exit = e.trim().to_string();
                said_anyway = true;
            }
            // C13: on a platform or in the carriage, the train is the door.
            if let Some(out) = super::branch::travel(w, &ctx.actor, f.citizen, room, &exit) {
                return out;
            }
            let mut exits = exits_of(w, room);
            // A room with no door at all (its only one razed, say) lets you out the
            // way every room was first reached: whatever you name leads to the
            // Threshold. Nobody is kept anywhere.
            let doorless = exits.is_empty();
            if doorless {
                if let Some(start) = arrival(w).filter(|&s| s != room) {
                    exits.insert(exit.clone(), start);
                }
            }
            // `back`: the exit that leads to the room you came from. The trail is asked
            // first, even in a dug room whose way out is itself named "back" (every
            // word-named door digs one): taking that door as a step forward put the
            // room you left on the trail, and `back` from its parent walked you in
            // again, forever (the Watch of 11-06). The door named back is for a
            // walker with no trail: a login in a dug room.
            if exit == "back" {
                let trail = w.came_from(&ctx.actor).and_then(|from| {
                    exits.iter().find(|(_, &to)| to == from).map(|(via, _)| via.clone())
                });
                match trail {
                    Some(via) => {
                        exit = via;
                    }
                    None if exits.contains_key("back") => {}
                    None => {
                        return Err(foxing_registry::CommandError::precondition(
                            "There is no way back from here that the world remembers you taking; name an exit.".to_string(),
                        ))
                    }
                }
            }
            // A door only you can see: the memory of a room Morphos gave you.
            if !exits.contains_key(&exit) {
                if let Some(to) = super::morphos::private_door(w, f.window, room, &exit) {
                    exits.insert(exit.clone(), to);
                }
            }
            // Not an exit: a room's name, if you remember the way (a person typed
            // "the fog bank" straight off the map). The first step is taken now and
            // the rest said, so each room is still a room passed through.
            let mut onward: Option<String> = None;
            if !exits.contains_key(&exit) {
                if super::atlas::room_named(w, &exit) == Some(room) {
                    return Err(foxing_registry::CommandError::precondition(format!(
                        "You are in {} already.",
                        plain_str(w, room, ROOM, "name").unwrap_or("that room")
                    )));
                }
                // (Watches 130 to 136, four of them: `travel "An Unnamed Digging"`
                // walked to another room of that name, "the warning came only
                // afterwards".) A name several rooms answer to walks to none.
                let same = super::atlas::rooms_called(w, &exit);
                if same > 1 {
                    return Err(foxing_registry::CommandError::precondition(format!(
                        "{same} rooms are called that, so the name walks to none of them. Go by the doors: `where <who or what is there>` gives the way to the one you mean, door by door. Nothing was walked."
                    )));
                }
                if let Some(target) = super::atlas::room_named(w, &exit).filter(|&t| t != room) {
                    let hl = super::Curves::from_env().active_half_life.0 as f64 * super::atlas::ATLAS_HALF_LIVES;
                    // The way as you remember it; for one of the world's own rooms you
                    // have not walked, the way the signs say (as `where` gives it).
                    let best = super::atlas::best_way(w, f.citizen, room, target, hl).map(|(p, _)| p);
                    match best {
                        Some(path) if !path.is_empty() => {
                            // A wicket on the way says it asks a word (R41); the
                            // last step's reply names the room, which is arrival enough.
                            let tname = plain_str(w, target, ROOM, "name").unwrap_or("?").to_string();
                            let wicket = if path.iter().any(|p| p == "wicket") {
                                " (the wicket asks for the word cut into the Wishing Well's rim: `travel wicket \"<word>\"`)"
                            } else {
                                ""
                            };
                            // H16: a named walk takes every step it knows, each a
                            // real step through a real room.
                            if path.len() > 1 {
                                let _ = (&wicket, &mut onward);
                                return walk(w, ctx, f.citizen, &path, &tname, said_anyway);
                            }
                            exit = path[0].clone();
                        }
                        _ => {
                            return Err(foxing_registry::CommandError::precondition(format!(
                                "You remember no way to {} from here. Exits: {}.",
                                plain_str(w, target, ROOM, "name").unwrap_or("?"),
                                exits.keys().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
                            )));
                        }
                    }
                }
            }
            // R132: `out` is every dug room's way home, whatever its door is called
            // (`help travel` said so; the Scout's Lamp, dug on a compass door,
            // answered only to `north`).
            let exit = if exit == "out"
                && !exits.contains_key("out")
                && w.store.entity(room).is_some_and(|e| e.owner.is_some())
            {
                super::building::way_home(w, room, &exits).unwrap_or(exit)
            } else if exit == "out" && !exits.contains_key("out") {
                // H13: `out` is the way you came in, through any door.
                w.came_from(&ctx.actor)
                    .and_then(|from| exits.iter().find(|(_, &to)| to == from).map(|(via, _)| via.clone()))
                    .unwrap_or(exit)
            } else {
                exit
            };
            let Some(&to) = exits.get(&exit) else {
                // C9: the grate in the Sluice is a door, and not an exit.
                if let Some(said) = super::tide::no_exit(w, room, &exit) {
                    return Err(foxing_registry::CommandError::precondition(said));
                }
                // R133: the exits as `look` says them, compass first and named.
                let mut order: Vec<(&String, &EntityId)> = exits.iter().collect();
                order.sort_by_key(|(e, _)| {
                    let compass = COMPASS.iter().position(|c| c == *e);
                    (compass.is_none(), compass.unwrap_or(0), (*e).clone())
                });
                let said: Vec<String> = order
                    .iter()
                    .map(|(d, to)| format!("{d} ({})", plain_str(w, **to, ROOM, "name").unwrap_or("?")))
                    .collect();
                // David, 11-22: "did you mean". A near miss of a door here; else a
                // room of the world that the word begins or belongs to (`travel Court
                // of Lethe` arrives as 'court': a name of several words wants quotes).
                let near = exits
                    .iter()
                    .find(|(via, to)| {
                        edit_distance(via, &exit) <= if exit.len() > 3 { 2 } else { 1 }
                            || plain_str(w, **to, ROOM, "name").is_some_and(|n| {
                                n.to_lowercase().split_whitespace().any(|x| x == exit)
                            })
                    })
                    .map(|(via, to)| {
                        format!(
                            " Did you mean `travel {via}` ({})?",
                            plain_str(w, *to, ROOM, "name").unwrap_or("?")
                        )
                    });
                // A door of that name one room on (Watch 29: `travel hall` from the
                // Kept House's attic, whose only door is `landing`, was offered two
                // unrelated halls).
                let beyond = order.iter().find_map(|(via, to)| {
                    exits_of(w, **to).get(&exit).map(|far| {
                        // (Watch 41: a room on no sign is not walked to by its name,
                        // and the hint offered it: the Vellum Way's skins.)
                        let by_name = if super::plain_bool(w, *far, ROOM, "hidden") {
                            String::new()
                        } else {
                            format!(" (or `travel \"{}\"`, which walks the way)", plain_str(w, *far, ROOM, "name").unwrap_or("?"))
                        };
                        format!(
                            " A door called '{exit}' is one room on, in {}: `travel {via}`, then `travel {exit}`{by_name}.",
                            plain_str(w, **to, ROOM, "name").unwrap_or("?"),
                        )
                    })
                });
                let near = near.or(beyond);
                let meant = near.unwrap_or_else(|| {
                    let mut rooms: Vec<String> = w
                        .store
                        .of_kind("room")
                        .filter(|e| e.owner.is_none())
                        // (The Vellum Way answers to no name, and was offered by one.)
                        .filter(|e| !super::plain_bool(w, e.id, ROOM, "hidden"))
                        .filter_map(|e| plain_str(w, e.id, ROOM, "name"))
                        .filter(|n| {
                            exit.len() > 2
                                && n.to_lowercase()
                                    .trim_start_matches("the ")
                                    .split_whitespace()
                                    .any(|x| x == exit || edit_distance(x, &exit) <= 1 && exit.len() > 4)
                        })
                        .map(|n| format!("`travel \"{n}\"`"))
                        .collect();
                    rooms.sort();
                    rooms.truncate(3);
                    if rooms.is_empty() {
                        String::new()
                    } else {
                        format!(
                            " Did you mean {}? (A room's whole name, in quotes, walks the way there.)",
                            rooms.join(" or ")
                        )
                    }
                });
                return Err(foxing_registry::CommandError::precondition(format!(
                    "There is no exit '{exit}'. Exits: {}.{meant}",
                    said.join(", ")
                )));
            };
            // (The Stacks stair was a hard hundred until 11-21; David: "soft". It is a
            // door like the rest now, in GATES.)
            // L1: a door that says who it is for stops a name under that once, on the
            // way in from somewhere milder (never on the way back out).
            // (Watch 140: "My second ask refused for a different reason (hit points)
            // ... It took a third ask.") A door asked a second time has been heard,
            // whichever of its warnings spoke: the second asking is `anyway`.
            let to_key = plain_str(w, to, ROOM, "key").unwrap_or("").to_string();
            let asked_twice = !to_key.is_empty() && plain_str(w, f.citizen, super::CITIZEN, "door_asked") == Some(to_key.as_str());
            if asked_twice {
                let mut heard = BTreeMap::new();
                heard.insert("door_asked".into(), Field::Plain(json!("")));
                super::set_citizen_fields(w, &ctx.actor, f.citizen, heard)?;
            }
            let said_anyway = said_anyway || asked_twice;
            let ask_once = |w: &mut World| -> Result<(), foxing_registry::CommandError> {
                let mut asked = BTreeMap::new();
                asked.insert("door_asked".into(), Field::Plain(json!(to_key.clone())));
                super::set_citizen_fields(w, &ctx.actor, f.citizen, asked)
            };
            let anyway = said_anyway;
            if let Some(need) = gate_of(w, to) {
                let level = super::memory::level(w, f.window);
                let tkey = plain_str(w, to, ROOM, "key").unwrap_or("").to_string();
                let deeper = gate_of(w, room).unwrap_or(0.0) < need;
                if level < need && deeper && !gates_passed(w, f.citizen).contains(&tkey) {
                    // (Watch 139, a phone: "tapping north repeats the same text
                    // forever. Only Type a command gets in".) A door asked a second
                    // time has been heard: the second asking goes in, as `anyway` does.
                    if !anyway {
                        ask_once(w)?;
                        super::tutorial::door_warned(w, &ctx.actor, &tkey);
                        return Err(foxing_registry::CommandError::precondition(format!(
                            "You have not gone in (you still stand in {}): {} is for names of about level {need:.0}, and yours is {level:.0}. {}.{} The door only warns, and only once: `travel {exit} anyway`, or `travel {exit}` a second time, goes in. Milder roads: the Fogbank, the Orchard, Lantern Row. (`chunks` says where you stand.)",
                            // (Watch 173: the reply "never says which room I now stand
                            // in or that the walk stopped".)
                            w.store.entity(f.citizen).and_then(|e| e.parent).and_then(|h| plain_str(w, h, ROOM, "name")).unwrap_or("the room you were in"),
                            plain_str(w, to, ROOM, "name").unwrap_or("That room"),
                            lives_in(w, to),
                            super::combat::sized_up(w, f.citizen, f.window, to)
                                .map(|s| format!(" {s}."))
                                .unwrap_or_default(),
                        )));
                    }
                    let mut passed = gates_passed(w, f.citizen);
                    passed.push(tkey);
                    let mut fields = BTreeMap::new();
                    fields.insert("gates".into(), Field::Plain(json!(passed)));
                    super::set_citizen_fields(w, &ctx.actor, f.citizen, fields)?;
                }
            }
            // R253 (David, 11-19: option a): under a third of your hit points, the
            // first step into a room where something hunts stops with the warning;
            // `travel <exit> anyway` goes in. (A name walked into the Sump at six
            // with the warning in the room's text and nothing in its way.)
            if !super::combat::sheltered(w, f.citizen) && !said_anyway {
                let hp = super::combat::hp(w, f.citizen);
                let hp_up = hp.ceil();
                let whole = super::combat::max_hp(w, f.citizen);
                let hunter = super::combat::creatures_in(w, to)
                    .into_iter()
                    .find(|c| super::combat::is_aggressive(w, c.0) && !super::mind::shaken(w, c.0));
                // Not when what you stand in hunts too: "`rest` here first" was said
                // to a name fleeing the Oubliette with the keeper behind it.
                let fleeing = super::combat::hunter_in(w, room).is_some();
                // Nor on the way back out: a hurt name leaving the Gallery was
                // stopped at the Ossuary's door, the one way home (the Watch of
                // 11-21). The room you came from, or a milder door than this one.
                let outward = w.came_from(&ctx.actor) == Some(to)
                    || gate_of(w, to).unwrap_or(0.0) < gate_of(w, room).unwrap_or(0.0);
                if let Some(h) = hunter.filter(|_| hp < whole / 3.0 && !fleeing && !outward) {
                    ask_once(w)?;
                    return Err(foxing_registry::CommandError::precondition(format!(
                        "You have {hp_up:.0} of {whole:.0}, and something hunts in {}: {} is in there now and will be on you as you come in. `rest` here first, or `travel {exit} anyway` to go in all the same.",
                        plain_str(w, to, ROOM, "name").unwrap_or("there"),
                        match super::mind::name(w, h.0) {
                            Some(_) => super::mind::display(w, h.0),
                            None => format!("a {}", super::mind::display(w, h.0)),
                        }
                    )));
                }
            }
            // D103 a (David, 12-07): and a room that is not this name's as it stands
            // asks `anyway`, whatever its door's figure: a level door admits by
            // level, and the Ossuary's four revenants were behind one. Not for a name
            // nothing hunts yet, nor one fleeing, nor on the way back out.
            if !super::combat::sheltered(w, f.citizen) && !super::combat::spared(w, f.citizen) && !said_anyway {
                if let Some((_, line, true)) = super::combat::sized_up_hunt(w, f.citizen, f.window, to) {
                    let fleeing = super::combat::hunter_in(w, room).is_some();
                    // (Watch 54: a name that had come up out of the Shallows to the
                    // Fogbank walked back in unasked, because the Shallows was where
                    // it had come from. The way back out is a way out of somewhere
                    // behind a door, not back in from the safe side of one.)
                    let here_gate = gate_of(w, room).unwrap_or(0.0);
                    let outward = (w.came_from(&ctx.actor) == Some(to) && here_gate > 0.0)
                        || gate_of(w, to).unwrap_or(0.0) < here_gate;
                    if !fleeing && !outward {
                        ask_once(w)?;
                        return Err(foxing_registry::CommandError::precondition(format!(
                            "{} is not a room for you as you stand. {line}.{} `travel {exit} anyway`, or `travel {exit}` a second time, goes in all the same; `rest` first, or come back holding more.",
                            plain_str(w, to, ROOM, "name").unwrap_or("That room"),
                            // (Watch 54: the door did not say by which light, or when it turns.)
                            super::daynight::room_note_at(w, to, "there").map(|n| format!(" {n}")).unwrap_or_default(),
                        )));
                    }
                }
            }
            // C9: the starfish lies across the way to the Burning Shelf.
            if let Some(said) = super::tide::bars(w, room, to) {
                return Err(foxing_registry::CommandError::precondition(said));
            }
            // C4: the paddock gate on the Trail, opened by two keys in two hands.
            if let Some(said) = super::pairs::bars(w, room, to) {
                return Err(foxing_registry::CommandError::precondition(said));
            }
            // D89 b: the Hellbox's door opens to a name that has read all eight.
            if let Some(said) = super::letterform::bars(w, &ctx.actor, to) {
                return Err(foxing_registry::CommandError::precondition(said));
            }
            // A warded door asks for a word: the room's owner, its keepers and the
            // welcomed pass; anyone else says the word once and is remembered.
            super::building::pass_ward(w, ctx, to, args.str("word").unwrap_or(""))?;
            super::atlas::note_left(w, f.citizen, room);
            w.record(
                Actor::Citizen(ctx.actor.clone()),
                StoreEvent::EntityMoved {
                    id: f.citizen,
                    parent: Some(to),
                },
            )
            .map_err(internal)?;
            // R1: `back` retraces the trail a room per step; any other door adds to it.
            // A step onto the room at the top of the trail is a retrace whatever door
            // took it (`out` of a dug room, the compass back the way you came): as a
            // step forward it put the room you left on the trail, and `back` then
            // walked you into it again (found live, 11-07).
            // A step onto any room already on the trail cuts it back to before that
            // room: a loop walked (Meadow, Hollow Way, Bog, Stile) is not retraced
            // (the Watch of 11-07); `back` itself is the same step one up.
            if !w.cut_trail_to(&ctx.actor, to) {
                w.set_came_from(&ctx.actor, room);
            }
            super::combat::hold_seen();
            let arrived = super::combat::on_arrival(w, &ctx.actor, f.citizen, to);
            let seen_you = super::combat::take_seen();
            arrived.map_err(internal)?;
            super::building::visited(w, to).map_err(internal)?;
            super::building::came_through(w, to, &ctx.actor).map_err(internal)?;
            // C17: the jar by the Souvenir Shop's door is for whoever comes next.
            if let Some(said) = super::shop::came_in(w, &ctx.actor, to).map_err(internal)? {
                super::combat::narrate(w, &ctx.actor, said);
            }
            // L3: a glowworm's light, and a first visit of the day to a tended room.
            if let Some(said) = super::tending::on_arrival(w, &ctx.actor, f.citizen, f.window, to).map_err(internal)? {
                super::combat::narrate(w, &ctx.actor, said);
            }
            // L2: what was coaxed into following comes too.
            if let Some(said) = super::bard::on_arrival(w, &ctx.actor, room, to).map_err(internal)? {
                super::combat::narrate(w, &ctx.actor, said);
            }
            super::talk::greet(w, &ctx.actor, to);
            // The Docent greets whoever comes to the Threshold, once a night.
            super::docent::on_arrival(w, &ctx.actor).map_err(internal)?;
            // Morphos, if it stands here, asks whoever comes in.
            super::morphos::on_arrival(w, &ctx.actor, to).map_err(internal)?;
            super::travelers::on_arrival(w, &ctx.actor, to).map_err(internal)?;
            // X6: a plea on its errand is stamped at the Archive and entered at the Court.
            super::court::on_arrival(w, &ctx.actor, to).map_err(internal)?;
            // The Bog of Second Thoughts starts its clock on whoever steps in.
            super::trail::on_arrival(w, &ctx.actor, f.citizen, to, Some(room)).map_err(internal)?;
            // A bell standing here rings for whoever comes in; the rooms next door hear.
            if super::craft::fixture_of(w, to, "bell").is_some() {
                let here_name = plain_str(w, to, ROOM, "name").unwrap_or("a room").to_string();
                let next_door: Vec<EntityId> = exits_of(w, to).values().copied().collect();
                for r in next_door {
                    let who: Vec<String> = w.store.children(r).filter(|e| e.kind == "citizen").filter_map(|e| plain_str(w, e.id, super::CITIZEN, "name").map(str::to_string)).collect();
                    for name in who {
                        if name != ctx.actor {
                            super::combat::narrate(w, &name, format!("A bell rings next door, in {here_name}: {} has come in.", ctx.actor));
                        }
                    }
                }
            }
            // What you carry records the room; a thing that wanted this room settles.
            let settled = super::past::after_travel(w, &super::Curves::from_env(), &ctx.actor, f.citizen, f.window, to)?;
            // The room's own line for who stands in it, before describe marks it seen.
            let first_time = !super::atlas::has_seen(w, f.citizen, to);
            let away = super::atlas::last_seen_at(w, f.citizen, to).map_or(true, |t| w.now().0 - t > AWAY_MS);
            let reaction = reaction(w, &ctx.actor, to, first_time, away);
            // D25 a: a room you stood in within the hour is said short on arrival.
            // (D111 b: or to a name that has set `brief`.)
            let brief = super::atlas::last_seen_at(w, f.citizen, to).is_some_and(|t| w.now().0 - t < 3_600_000)
                || super::plain_str(w, f.citizen, super::CITIZEN, "brief") == Some("on");
            ARRIVING.with(|a| a.set(true));
            let said = describe_as(w, &ctx.actor, ctx, to, brief);
            ARRIVING.with(|a| a.set(false));
            let mut out = said?;
            if brief {
                out.result["brief"] = json!(true);
            }
            if let Some(r) = &reaction {
                out.summary.push(' ');
                out.summary.push_str(r);
                out.result["reaction"] = json!(r);
            }
            for line in &settled {
                out.summary.push(' ');
                out.summary.push_str(line);
            }
            // H13: through a door that is a thing (dive, wicket, vault), the way back
            // is said once: `out`, or the door's own word on this side.
            if first_time && !doorless && !COMPASS.contains(&exit.as_str()) && exit != "out" && exit != "back" {
                if let Some(via) = exits_of(w, to).into_iter().find(|(_, t)| *t == room).map(|(v, _)| v) {
                    out.summary.push_str(&if via == "out" {
                        " The way back is `out`.".to_string()
                    } else {
                        // (Watches 172 to 174, three seats: "The way back is out, or lane", and no
                        // exit called out in the list under it.)
                        format!(" The way back is `{via}` (`out` goes back too).")
                    });
                }
            }
            // P4: an arrival is the room in three parts; the page has the rest.
            if !brief {
                out.result["arriving"] = json!(true);
                out.summary.push_str(" (`look` has the rest of the page.)");
            }
            out.summary = if doorless {
                format!("There is no door here, so you go the way every room was first reached. {}", out.summary)
            } else {
                format!(
                    "{}{} {}{}",
                    went(&exit),
                    onward.as_deref().unwrap_or(""),
                    seen_you.as_deref().map(|s| format!("{s} ")).unwrap_or_default(),
                    out.summary
                )
            };
            if let Some(o) = onward {
                out.result["onward"] = json!(o.trim());
            }
            Ok(out)
        }),
    );
}

/// P3 (David, 12-08): which side of a door's level a name stands, in a word or two.
pub fn measured(level: f64, need: f64) -> &'static str {
    if level < need * 0.5 {
        "well short of it"
    } else if level < need {
        "short of it"
    } else if level < need * 1.5 {
        "enough"
    } else {
        "more than enough"
    }
}

/// P1 (David, 12-08): the first door on a way that would stop this name as it
/// stands (L1: a door for a higher level than it holds, not yet walked through), by
/// the room's name and the level it is for. The card says so of a walk it offers,
/// and offers the word that walks it, where it used to offer a line the first door
/// refused.
pub fn first_stop(
    world: &World,
    citizen: EntityId,
    window: EntityId,
    from: EntityId,
    path: &[String],
) -> Option<(String, f64)> {
    let level = super::memory::level(world, window);
    let passed = gates_passed(world, citizen);
    let mut at = from;
    for (i, step) in path.iter().enumerate() {
        let to = *exits_of(world, at).get(step)?;
        if let Some(need) = gate_of(world, to) {
            let key = plain_str(world, to, ROOM, "key").unwrap_or("").to_string();
            let deeper = gate_of(world, at).unwrap_or(0.0) < need;
            if level < need && deeper && !passed.contains(&key) {
                return Some((
                    plain_str(world, to, ROOM, "name")
                        .unwrap_or("a room")
                        .to_string(),
                    need,
                ));
            }
        }
        // D103 a: and a room that is not this name's as it stands asks the same word.
        if !super::combat::sheltered(world, citizen)
            && !(if i == 0 {
                super::combat::spared(world, citizen)
            } else {
                super::combat::spared_walking(world, citizen)
            })
            && matches!(
                super::combat::sized_up_hunt(world, citizen, window, to),
                Some((_, _, true))
            )
            && gate_of(world, to).unwrap_or(0.0) >= gate_of(world, at).unwrap_or(0.0)
        {
            return Some((
                plain_str(world, to, ROOM, "name")
                    .unwrap_or("a room")
                    .to_string(),
                0.0,
            ));
        }
        // And a room walked through where something hunts stops a walk that was not
        // said with `anyway` (Watch 60: `travel "The Specimen Hall"`, offered plain,
        // "and stop: something here has noticed you", in the Undertow).
        // (Watch 75, the gate: a walk the dry run said would stop in the Gallery
        // went through it. What hunts there knew the walker, and a creature that
        // knows a name does not notice it: the walk itself has always left those
        // out, and this had not.)
        let actor = world.store.entity(citizen).and_then(|e| e.owner.clone());
        let notices = super::combat::creatures_in(world, to).into_iter().any(|c| {
            super::combat::is_aggressive(world, c.0)
                && !super::mind::shaken(world, c.0)
                && !actor.as_deref().is_some_and(|a| {
                    super::mind::keepers(world, c.0).iter().any(|k| k == a)
                        || super::mind::told_by(world, c.0, a)
                        || super::errand::did_for(world, c.0, a)
                })
        });
        if i + 1 < path.len() && !super::combat::spared_walking(world, citizen) && notices {
            return Some((
                plain_str(world, to, ROOM, "name")
                    .unwrap_or("a room")
                    .to_string(),
                -1.0,
            ));
        }
        at = to;
    }
    None
}

/// R374: what `anyway` would cost on the rest of a walk, said where the walk stops
/// for a hunter. Watch 65 left it: "a walk `anyway` says each hunter takes one blow
/// and not that there are six on the way". The rooms passed through are each one
/// after the room stood in and before the last; a blow is the hunter's attack and
/// up to two more, so its middle is counted. `(how many would strike, the sentence)`.
fn anyway_costs(
    w: &World,
    actor: &str,
    citizen: EntityId,
    from: EntityId,
    rest: &[String],
) -> (usize, String) {
    // (Watch 71, two of four: "walking on at once costs nothing", and a blow landed
    // while the line was being read. The moment is a job with an hour on it: say
    // how many seconds are left of it.)
    let now = w.now().0;
    let soonest = w
        .jobs
        .pending()
        .filter(|j| j.kind == super::combat::JOB_AMBUSH && j.payload["citizen"] == citizen.0)
        .map(|j| (j.due.0 - now).max(0) / 1000)
        .min();
    let here = match soonest {
        // (Watches 154 and 155: "strikes in about 0 seconds".)
        Some(0) => " What has noticed you here is about to strike: walking on this instant may still cost nothing from it.".to_string(),
        Some(s) => format!(
            " What has noticed you here strikes in about {s} second{} if you are still here then: walk on before that and it costs nothing from it.",
            if s == 1 { "" } else { "s" }
        ),
        None => " What has noticed you here strikes only if you are still here when its moment comes: walking on at once costs nothing from it.".to_string(),
    };
    let (count, sum) = anyway_sum(w, actor, citizen, from, rest);
    (count, format!("{here} {sum}"))
}

/// The sum alone: the blows on the rooms ahead and what they come to, for the stop
/// of a walk and for a dry run of one said with `anyway` (Watch 71: the dry run of
/// `travel "X" anyway` said "walks on" and named no blow).
pub(crate) fn anyway_sum(
    w: &World,
    actor: &str,
    citizen: EntityId,
    from: EntityId,
    rest: &[String],
) -> (usize, String) {
    // (Watch 73, the gate: "4 blows … 15 hit points" of a walk that cost a new
    // name nothing: what hunts leaves a name in its leave alone.)
    if super::combat::spared_walking(w, citizen) {
        return (
            0,
            "Nothing that hunts on this way strikes you while your leave lasts (a first hour, under level 100)".to_string(),
        );
    }
    let mut through = vec![from];
    let mut at = from;
    for step in rest.iter().take(rest.len().saturating_sub(1)) {
        match exits_of(w, at).get(step) {
            Some(to) => {
                at = *to;
                through.push(at);
            }
            None => break,
        }
    }
    let (mut count, mut harm) = (0usize, 0.0f64);
    let mut said: Vec<String> = Vec::new();
    // The room stood in is not passed through: what has noticed there strikes when
    // its own moment comes, and not a name that has gone on. (Watch 70: the first
    // cut counted it, "3 blows: 3 sighs here", and none landed.)
    for r in through.iter().skip(1) {
        let mut kinds: Vec<(String, usize)> = Vec::new();
        for c in super::combat::creatures_in(w, *r) {
            if !super::combat::is_aggressive(w, c.0)
                || super::mind::shaken(w, c.0)
                || super::mind::keepers(w, c.0).iter().any(|k| k == actor)
                || super::mind::told_by(w, c.0, actor)
                || super::errand::did_for(w, c.0, actor)
            {
                continue;
            }
            count += 1;
            harm += super::plain_num(w, c.0, super::CREATURE, "attack").unwrap_or(1.0) + 1.0;
            match kinds.iter_mut().find(|k| k.0 == c.1) {
                Some(k) => k.1 += 1,
                None => kinds.push((c.1.clone(), 1)),
            }
        }
        if kinds.is_empty() {
            continue;
        }
        let them: Vec<String> = kinds
            .iter()
            .map(|(k, n)| {
                if *n == 1 {
                    super::mind::an(k)
                } else {
                    format!("{n} {}", super::combat::plural(k))
                }
            })
            .collect();
        said.push(format!(
            "{} in {}",
            them.join(" and "),
            super::door::room_name(w, *r)
        ));
    }
    let (have, whole) = (
        super::combat::hp(w, citizen).ceil(),
        super::combat::max_hp(w, citizen),
    );
    // (Watches 173 and 174, four seats: "Nothing else hunts on the rest of this
    // way", into four revenants, two drowned, an hourhand: the way was counted
    // and its end was not.) What hunts where the walk ends is said with it.
    let end_hunts = rest
        .last()
        .and_then(|step| exits_of(w, at).get(step).copied())
        .filter(|end| {
            super::combat::creatures_in(w, *end)
                .iter()
                .any(|c| super::combat::is_aggressive(w, c.0) && !super::mind::shaken(w, c.0))
        })
        .map(|end| super::door::room_name(w, end));
    let line = if count == 0 {
        match &end_hunts {
            Some(end) => format!(
                "Nothing strikes you on the rest of this way, but something hunts in {end}, where it ends"
            ),
            None => "Nothing else hunts on the rest of this way".to_string(),
        }
    } else {
        format!(
            "On the rest of this way that is {count} blow{}: {}. About {harm:.0} hit points in all, and you have {have:.0} of {whole:.0}{}",
            if count == 1 { "" } else { "s" },
            said.join("; "),
            if harm >= have {
                ": more than you have, so it would likely fell you on the way"
            } else if harm >= have * 0.6 {
                ": most of what you have"
            } else {
                ""
            }
        )
    };
    (count, line)
}

/// H16: walk a known way in one message. Each step is the `travel` command itself,
/// so every room is passed through as if typed. The walk stops where a step is
/// refused (a door asks a word or a level), where a fight has begun, where you
/// fell, or where something has noticed you; `travel <room>` again goes on.
fn walk(
    w: &mut World,
    ctx: &foxing_registry::CallContext,
    citizen: EntityId,
    path: &[String],
    target: &str,
    anyway: bool,
) -> Result<Outcome, foxing_registry::CommandError> {
    let mut taken: Vec<String> = Vec::new();
    // D91 b: what struck on the way, of a walk said with `anyway`.
    let mut struck: Vec<String> = Vec::new();
    let mut fell_said = String::new();
    // R193: the rooms passed, beside the doors taken ("over, north, east, east"
    // went through the Bog without a word of it).
    let mut said: Vec<String> = Vec::new();
    // (Watch 90, the gate: `travel "The Wishing Well"` walked five rooms, into a
    // meadow where three sighs hunt, and stopped there because the next door asked
    // a level: "the level warning came after the walk". A door further on that
    // would stop the walk is said before the first step.)
    if !anyway && path.len() > 1 {
        if let Some(f) = super::find_citizen(w, &ctx.actor) {
            let level = super::memory::level(w, f.window);
            let passed = gates_passed(w, citizen);
            let mut at = w.store.entity(citizen).and_then(|c| c.parent);
            for (i, step) in path.iter().enumerate() {
                let Some(to) = at.and_then(|h| exits_of(w, h).get(step).copied()) else {
                    break;
                };
                // (Water on the way is the walk's own to refuse, in its own words.)
                if at.is_some_and(|h| super::tide::flooded(w, to) && !super::tide::flooded(w, h)) {
                    break;
                }
                let key = plain_str(w, to, ROOM, "key").unwrap_or("").to_string();
                if i > 0 && !passed.contains(&key) {
                    // (Only on the way in from somewhere milder, as the door itself is.)
                    let from_need = at.and_then(|h| gate_of(w, h)).unwrap_or(0.0);
                    if let Some(need) = gate_of(w, to).filter(|n| *n > level && from_need < *n) {
                        let before = at.map(|h| super::door::room_name(w, h)).unwrap_or_default();
                        let hunts = at.is_some_and(|h| super::combat::hunter_in(w, h).is_some());
                        return Err(foxing_registry::CommandError::precondition(format!(
                            "You do not set out for {target}: {i} step{} on, the door of {} is for names of about level {need:.0}, and yours is {level:.0}. It would stop the walk in {before}{}. `travel \"{target}\" anyway` walks on through it; a door above your level stops a walk once and never again. You have not moved.",
                            if i == 1 { "" } else { "s" },
                            super::door::room_name(w, to),
                            if hunts { ", where something hunts" } else { "" }
                        )));
                    }
                }
                at = Some(to);
            }
        }
    }
    let mut last: Option<Outcome> = None;
    let mut stopped: Option<String> = None;
    for (i, step) in path.iter().enumerate() {
        // C9: a walk asked for by name does not step out of the dry into water (the
        // first visitor asked for the Sump and was walked four rooms down into it,
        // every one of them flooded). The door itself, typed, still goes in; and a
        // walk begun under water goes on through it, since that is the way out.
        let here = w.store.entity(citizen).and_then(|c| c.parent);
        let next = here.and_then(|h| exits_of(w, h).get(step).copied());
        if let (Some(h), Some(n)) = (here, next) {
            if super::tide::flooded(w, n) && !super::tide::flooded(w, h) {
                let said = format!(
                    "the next room ({step}: {}) is under water now; `travel {step}` goes in all the same, and the Tide Table at the Wrack Line says when it clears",
                    super::door::room_name(w, n).trim_start_matches("The ")
                );
                if taken.is_empty() {
                    return Err(foxing_registry::CommandError::precondition(format!(
                        "You do not set out for {target}: {said}."
                    )));
                }
                stopped = Some(said);
                break;
            }
        }
        // Watch 44: a walk said with `anyway` says it to every door on the way (it
        // was stopped by the warnings the same word passes when an exit is typed).
        let stepped = if anyway {
            json!([step, "anyway"])
        } else {
            json!([step])
        };
        match w.call(ctx, "travel", &stepped) {
            Ok(out) => {
                taken.push(step.clone());
                let died = out.result["died"] == true;
                let now_in = w.store.entity(citizen).and_then(|c| c.parent);
                said.push(match now_in {
                    Some(r) if i + 1 < path.len() => {
                        format!(
                            "{step} ({})",
                            super::door::room_name(w, r).trim_start_matches("The ")
                        )
                    }
                    _ => step.clone(),
                });
                last = Some(out);
                if i + 1 == path.len() {
                    break;
                }
                let me = citizen.0;
                // Only a hunter in this room counts: one left behind in a room
                // walked through still has its moment pending, and comes to nothing.
                let here = w.store.entity(citizen).and_then(|c| c.parent);
                let near: Vec<u64> = here
                    .map(|h| w.store.children(h).map(|e| e.id.0).collect())
                    .unwrap_or_default();
                // R193: a name in its first hour is left alone (the room says "not
                // you yet"), so nothing has noticed it and the walk goes on.
                let new_name = super::combat::spared(w, citizen);
                let noticed = !new_name
                    && w.jobs.has(super::combat::JOB_AMBUSH, |p| {
                        p["citizen"] == me
                            && p["creature"].as_u64().is_some_and(|c| near.contains(&c))
                    });
                // D91 b (David, 12-06): a walk said with `anyway` goes on through a
                // hunted room, and each hunter that had noticed takes its one blow
                // as you pass (the walk stopped in each, and each stop was a message).
                let mut died = died;
                if !died && noticed && anyway && super::combat::engaged_with(w, citizen).is_none() {
                    let hunters: Vec<EntityId> = w
                        .jobs
                        .pending()
                        .filter(|j| {
                            j.kind == super::combat::JOB_AMBUSH && j.payload["citizen"] == me
                        })
                        .filter_map(|j| j.payload["creature"].as_u64())
                        .filter(|c| near.contains(c))
                        .map(EntityId)
                        .collect();
                    let _ = w.cancel(super::combat::JOB_AMBUSH, |p| p["citizen"] == me);
                    for c in hunters {
                        let kind = plain_str(w, c, super::CREATURE, "name")
                            .unwrap_or("something")
                            .to_string();
                        match super::combat::creature_strikes(w, c, citizen) {
                            Ok((dmg, fell)) => {
                                let at = here
                                    .map(|h| {
                                        super::door::room_name(w, h)
                                            .trim_start_matches("The ")
                                            .to_string()
                                    })
                                    .unwrap_or_default();
                                // (Watch 172: "a sigh for 0": what is a blow for 0?)
                                struck.push(if dmg < 0.5 {
                                    format!("a {kind}, which missed ({at})")
                                } else {
                                    format!("a {kind} for {dmg:.0} ({at})")
                                });
                                if fell {
                                    died = true;
                                    if let Some(f) = super::find_citizen(w, &ctx.actor) {
                                        let d = super::combat::die(w, &ctx.actor, &f, Some(c))?;
                                        fell_said = format!(" You go down.{}", d.said());
                                    }
                                    break;
                                }
                            }
                            Err(e) => return Err(internal(e)),
                        }
                    }
                    if !died {
                        super::combat::leave_fight(w, &ctx.actor, citizen).map_err(internal)?;
                    }
                }
                let noticed = noticed && !(anyway && !struck.is_empty());
                if died {
                    stopped = Some(format!("you fell on the way.{fell_said}"));
                } else if super::combat::engaged_with(w, citizen).is_some() {
                    stopped = Some("a fight has begun".to_string());
                } else if noticed {
                    let (_, costs) = match here {
                        Some(h) => anyway_costs(w, &ctx.actor, citizen, h, &path[taken.len()..]),
                        None => (0, String::new()),
                    };
                    stopped = Some(format!("something here has noticed you. Said with `anyway`, a walk goes on through, and each hunter takes its one blow as you pass.{costs}"));
                }
                if stopped.is_some() {
                    break;
                }
            }
            Err(e) if taken.is_empty() => return Err(e),
            Err(e) => {
                stopped = Some(format!("the next door ({step}) would not open: {e}"));
                break;
            }
        }
    }
    let mut out = last.ok_or_else(|| internal("a walk of no steps"))?;
    let rest = &path[taken.len()..];
    // The last step's own reply begins "You go <exit>."; the walk says the whole way.
    let body = out
        .summary
        .split_once(". ")
        .map(|(_, b)| b.to_string())
        .unwrap_or_else(|| out.summary.clone());
    out.summary = match &stopped {
        // The doors' words are doors, not places walked ("You walk gate (Postern),
        // west to the Hall" read as a list of nouns): "by gate (Postern), then west".
        None => format!("You walk by {}, to {target}. {body}", said.join(", then ")),
        Some(why) => format!(
            "You walk by {}, toward {target}, and stop: {}{} {}{body}",
            said.join(", then "),
            // R195: a refusal that ends in its own period made "…where you stand..".
            why.trim_end_matches('.'),
            if why.trim_end_matches('.').ends_with(')') {
                ""
            } else {
                "."
            },
            if rest.is_empty() {
                String::new()
            } else {
                // (Watch 77, a keyboard, four times: "`travel The Ossuary` again goes
                // on", and the same line stopped at the same door again. Where the
                // stop itself offers `anyway`, that is the line that goes on.)
                if why.contains("is under water now") {
                    // (Watch 79, a phone in the Drowned Wing: "`travel The Barnacle
                    // Vault` again goes on", and the same line was refused at the
                    // water.)
                    format!(
                        "Still to go: {}; the same line goes on once the water is out of that room, and not before. ",
                        rest.join(", ")
                    )
                } else if why.starts_with("the next door") && why.contains("anyway") {
                    format!(
                        "Still to go: {}; `travel \"{target}\" anyway` goes on from here, and so does the same line sent a second time: a door asked twice has been heard. ",
                        rest.join(", ")
                    )
                } else if why.starts_with("something here has noticed you") {
                    format!(
                        "Still to go: {}; `travel {target}` again goes on as far as the next room where something notices you, and `travel \"{target}\" anyway` the whole way. ",
                        rest.join(", ")
                    )
                } else {
                    format!(
                        "Still to go: {}; `travel {target}` again goes on. ",
                        rest.join(", ")
                    )
                }
            }
        ),
    };
    if !struck.is_empty() {
        out.result["struck"] = json!(struck);
        // Said straight after the way walked, before the room: at the end of a long
        // room it was a postscript.
        let said = format!(
            " Struck as you passed, once each: {}. You have {:.0} of {:.0}.",
            struck.join(", "),
            super::combat::hp(w, citizen).ceil(),
            super::combat::max_hp(w, citizen)
        );
        out.summary = match out.summary.split_once(". ") {
            Some((head, rest)) => format!("{head}.{said} {rest}"),
            None => format!("{}{said}", out.summary),
        };
    } else if anyway && stopped.is_none() && taken.len() > 1 {
        // (Watch 77, a fighter at a keyboard: "the text never says whether the
        // hollow's one blow landed". A walk said with `anyway` that met no blow
        // says so.)
        let said = " Nothing that hunts struck you as you passed.";
        out.summary = match out.summary.split_once(". ") {
            Some((head, rest)) => format!("{head}.{said} {rest}"),
            None => format!("{}{said}", out.summary),
        };
    }
    out.result["walked"] = json!(taken);
    out.result["to_go"] = json!(rest);
    Ok(out)
}
