//! The first hour, led by the Docent.
//!
//! David, 11-22: "let's work on a much better getting started tutorial in game for
//! new players", then "t1:1 / t2:2, we ask the player which of the 4 SGLs aligns with
//! their desired play style and we deliver the tutorial for that path / t3:2 / t4:yes
//! / t5:yes".
//!
//! What it replaces was a card on the play page: eight steps, one path, a fight
//! first, kept in the browser. A reader arriving cold was shown nothing about
//! reading for fourteen minutes, and the card sat on "1 of 8" for an hour because
//! the step it waited for could not be done from the door that name woke at (the
//! Watch of 11-22 evening).
//!
//! Now the world keeps it. A new name is asked, once, what it came to do: hunt,
//! tell, keep, or read. Each answer is a path of five steps through the real world
//! (no practice rooms: a new name's first-hour leave is the safety), and each ends
//! on that loop's first true reward: a door walked through, a creature that knows
//! you, a room that stands, a making learned. A step is done when the world sees it
//! done, however it was done. Finishing a path pays a small memory, once. It can be
//! skipped at any step and taken up again with `tutorial`; the other paths stay on
//! offer. `next` names one sensible thing to do, in a path or out of one.
//!
//! The state is a field on the citizen, so the play page's card is a view of it and
//! an agent through the gate has the same path a person does.

use super::{combat, find_citizen, plain_str, CITIZEN, ROOM};
use crate::world::World;
use foxing_log::Actor;
use foxing_registry::{ActorKind, Args, CommandError, CommandSpec, Outcome, ParamType};
use foxing_store::Field;
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// A name finished a path, or chose one, or set it down: `{by, path, what}`. Public.
pub const TUTORED: &str = "disremembered.tutored";
/// What a finished path is worth, once a name a path.
pub const PATH_XP: f64 = 10.0;

pub struct Step {
    /// The line to send, as the page's button sends it. `<...>` marks what the
    /// player fills in.
    pub line: &'static str,
    /// What it is for, said by the Docent.
    pub why: &'static str,
    pub done: fn(&World, &str, &str, &Value) -> bool,
}

pub struct Path {
    pub key: &'static str,
    /// The one line that sells it, in the question.
    pub pitch: &'static str,
    /// What is said when it is finished.
    pub end: &'static str,
    pub steps: &'static [Step],
}

fn room_key(world: &World, name: &str) -> String {
    find_citizen(world, name)
        .and_then(|f| super::rooms::room_of(world, f.citizen))
        .and_then(|r| plain_str(world, r, ROOM, "key"))
        .unwrap_or("")
        .to_string()
}

fn chunks_held(world: &World, name: &str) -> usize {
    find_citizen(world, name)
        .map(|f| world.store.children(f.window).count())
        .unwrap_or(0)
}

fn own_room(world: &World, name: &str) -> Option<foxing_store::EntityId> {
    world
        .store
        .of_kind("room")
        .find(|e| e.owner.as_deref() == Some(name))
        .map(|e| e.id)
}

fn looked(_: &World, _: &str, verb: &str, _: &Value) -> bool {
    verb == "look"
}

fn read_chunks(_: &World, _: &str, verb: &str, _: &Value) -> bool {
    verb == "chunks"
}

pub const PATHS: &[Path] = &[
    Path {
        key: "hunt",
        pitch: "to fight what drifts and walk the doors that say a level",
        end: "That is the hunter's road: a thing felled is a memory, a memory is your level, and your level is what the next door asks. East of the Shallows the Watch-fire mends you [[body.watchfire_pace|words]] times as fast; `look` in any room sizes up what is there before you raise a hand.",
        steps: &[
            Step {
                line: "look",
                why: "See where you are and what is here. The ways out are listed at the end.",
                done: looked,
            },
            Step {
                line: "travel \"The Fogbank\"",
                why: "A room's whole name, in quotes, walks the way there from anywhere. The Fogbank is where the wisps drift, and a wisp is the easiest thing in the world to fell.",
                // (Watch 142, a newcomer: "Step 3 of 5 on the hunter's road: travel
                // The Fogbank… attack wisp" long after wisps, hollows and an hourhand
                // had fallen.) A name with a kind in its book has walked these two.
                done: |w, n, _, _| room_key(w, n) == "fogbank" || super::hunter::worthy(w, n) > 0,
            },
            Step {
                line: "attack wisp",
                why: "Send it again until the wisp falls: each line is one exchange of blows, and what it held becomes a memory of yours. For your first hour, or until level [[leave.ends_at_level]], nothing strikes you unless you strike it first; a fight you start can still fell you, so `retreat` if it turns against you.",
                done: |w, n, verb, r| (verb == "attack" && r["killed"] == json!(true)) || super::hunter::worthy(w, n) > 0,
            },
            Step {
                line: "chunks",
                why: "What you hold, and how fast each memory is leaving. Your level is the sum of what has not faded yet, so it falls while you stand still. That is the whole game.",
                done: read_chunks,
            },
            Step {
                line: "travel north",
                why: "If your level is lower than the door's, this only reads the door and you do not go in; if it is as high or higher, it walks you in. From the Fogbank, the door north stops a name under its level once, to say who it is for. Reading that is the step (`travel north anyway` is what goes in). Past it the hollows hunt whoever stays, within seconds, by night (by day they strike only when struck), and at level 100 you are no longer spared the first blow: strike, or walk on east to the Watch-fire. This is not a room to stand reading in. `look` sizes up a fight before you pick it; `retreat` breaks one off.",
                // (Watch 56: a name that had gone through the door before this step was
                // its own was told "travel north. From the Fogbank" at the Postern, on
                // the Cistern Stair and three rooms under water, for the whole hour.
                // A door once walked through has been read.)
                done: |w, n, _, _| {
                    matches!(room_key(w, n).as_str(), "shallows" | "watch-fire") || walked(w, n, "shallows")
                },
            },
        ],
    },
    Path {
        key: "tell",
        pitch: "to earn by words: stories told to the creatures that have names",
        end: "That is the teller's road: a creature that knows you pays you better, carries your name, and comes looking. `repute` is your standing; `deeds` lists what there is to sing; and `ballad`, `jest`, `eulogy` and `flyting` are heard apart from a story.",
        steps: &[
            Step {
                line: "look",
                why: "See where you are and who is here. Only a creature with a name of its own listens to a story.",
                done: looked,
            },
            Step {
                line: "wants",
                why: "The named creatures, where each is, and what each wants to hear tonight. A story that touches what one wants pays double.",
                done: |_, _, verb, _| verb == "wants",
            },
            Step {
                line: "story <creature> \"<a dozen words or more, in sentences>\"",
                why: "Tell it a story: your own words, twelve different ones at least. It pays you a memory, keeps half as much for itself, and knows you from then on, which means better pay and your name carried about.",
                done: |_, _, verb, r| verb == "story" && (r["earned"].is_number() || r["xp"].is_number()),
            },
            Step {
                line: "chunks",
                why: "What you hold, and how fast each memory is leaving. Your level is the sum of what has not faded yet, so it falls while you stand still. That is the whole game.",
                done: read_chunks,
            },
            Step {
                line: "story <another creature> \"<another story>\"",
                why: "A second creature, a different story. A creature that has heard you knows you, and `wants` will show a word one of them would have carried to another.",
                done: |w, n, _, _| super::bard::known_to(w, n) >= 2,
            },
        ],
    },
    Path {
        key: "keep",
        pitch: "to dig a room of your own and make it worth coming back to",
        end: "That is the keeper's road: a room stands as long as it is remembered, and care raises it from Kept to Tended to Cherished, which brings it a lamp, residents, and visitors who pay you. `look` in it always names the next thing it wants; `mine` lists what you keep.",
        steps: &[
            Step {
                line: "look",
                why: "See where you are. Every room here was dug by somebody or is one of the world's own, and all of them fade unless remembered.",
                done: looked,
            },
            Step {
                line: "story bench \"<a dozen words or more, in sentences>\"",
                why: "A room is paid for with a memory, so you need one. The Reading Bench stands at the Postern and nowhere else (`travel \"The Postern\"` first if you are not there) and takes a story from anyone: twelve different words at least, in sentences. A felled wisp or a story to any named creature pays one too.",
                done: |w, n, _, _| chunks_held(w, n) >= 1,
            },
            Step {
                line: "travel \"The Mudroom\"",
                why: "Where the digging starts. `read doors` there lists every room dug off it, whose it is, and how it stands.",
                done: |w, n, _, _| room_key(w, n) == "mudroom" || own_room(w, n).is_some(),
            },
            Step {
                line: "dig nook <chunk> \"A Name\"",
                why: "In the Mudroom. First the door's name (any word no door there has yet), then the memory you pay, by its word (`chunks` lists yours), then the room's name in quotes, which no other room may have. The memory goes into the walls and keeps them up: it is spent whole, and your level falls by what it was worth (pay with your smallest).",
                done: |w, n, _, _| own_room(w, n).is_some(),
            },
            Step {
                line: "describe \"<what the room is like>\"",
                why: "Walk in through your door and say what is there: describing it is a keeper's first job, and half of what makes the room Kept, the first rung (the other half is a room that holds two hours, which a memory put into it buys). After that `look` inside names what it wants next.",
                // Watch 33: a room described was not yet Kept, and the step stood
                // until a memory was put in: the step is the describing.
                done: |w, n, _, _| own_room(w, n).is_some_and(|r| {
                    super::tending::standing(w, r) >= 1
                        || plain_str(w, r, ROOM, "description").is_some_and(|d| !d.trim().is_empty() && !d.starts_with("Freshly dug."))
                }),
            },
        ],
    },
    Path {
        key: "read",
        pitch: "to read the world closely and learn what only readers can make",
        end: "That is the reader's road: the world's own text has answers in it, and some of them are recipes the bench gives nobody else. `lore` lists what you know and where the rest is said to be; six folios are chained in the Reading Rooms, up from the Unfiled Archive, and `study folio` shows today's page.",
        steps: &[
            Step {
                line: "look",
                why: "See where you are. Anything a room names can be read: `read <thing>`.",
                done: looked,
            },
            Step {
                line: "slips",
                why: "Twelve reference slips are pinned about the world, one in each district: a reader's question the library pays for. This lists where each is and which you have answered.",
                // (Watch 93: "Step 2 of 5 … slips" after three slips solved, then
                // "Step 3 of 5 … solve". A slip answered today is both steps done.)
                done: |w, n, verb, _| verb == "slips" || super::slips::left_today(w, n) < 12,
            },
            Step {
                line: "solve \"<your answer>\"",
                why: "Go to a slip (`travel \"<its room>\"`), `read slip`, find the answer somewhere in the world, and answer it where it is pinned. The first miss at a keyboard is on the house.",
                done: |w, n, verb, r| (verb == "solve" && r["right"] == json!(true)) || super::slips::left_today(w, n) < 12,
            },
            Step {
                line: "chunks",
                why: "What you hold, and how fast each memory is leaving. Your level is the sum of what has not faded yet, so it falls while you stand still. That is the whole game.",
                done: read_chunks,
            },
            Step {
                line: "lore",
                why: "Eleven things are written down somewhere that teach a recipe, and `lore` says where each is said to be. The nearest is behind no door that asks a level: `travel \"The Court of Lethe\"` (off the Hall of Lost Steps, by the Postern), then `study ink` shows the question, and `study ink \"<your answer>\"` answers it. The room has had the answer in it all along.",
                done: |w, n, _, _| !super::lore::known(w, n).is_empty(),
            },
        ],
    },
];

/// A named creature that has not heard this name yet, to send a new teller to:
/// one in the room first, then the mildest door. `(word to call it by, as shown,
/// its room's name, whether it is here)`.
fn listener(world: &World, name: &str) -> Option<(String, String, String, bool)> {
    let here = find_citizen(world, name).and_then(|f| super::rooms::room_of(world, f.citizen));
    let level = find_citizen(world, name).map_or(0.0, |f| super::memory::level(world, f.window));
    let mut all: Vec<(bool, i64, String, String, String)> = world
        .store
        .of_kind("creature")
        .filter_map(|e| {
            let n = super::mind::name(world, e.id)?;
            if super::mind::knew(world, e.id, name) {
                return None;
            }
            // (Watch 69, a keyboard: the card's "has not heard a story from you. A
            // story is paid", of a creature `wants` had as "from anyone: nothing
            // until 20:40 UTC". One that has heard its three for the hour is not
            // offered.)
            if matches!(
                super::exchange::meter(world, name, e.id),
                super::exchange::Meter::Full(_)
            ) {
                return None;
            }
            let room = e.parent?;
            // A dug room's creature may be shut in; the world's own rooms are open.
            plain_str(world, room, ROOM, "key")?;
            // (Nor one in a room on no sign: `next` named the Road, which `wants` will not.)
            if super::plain_bool(world, room, ROOM, "hidden") {
                return None;
            }
            let place = plain_str(world, room, ROOM, "name")?.to_string();
            // The dearest door on the way there, the room's own included (Watch 48:
            // the teller's road sent a name of level 27 to Corran, eight rooms off
            // behind the Mezzanine's level-50 door, and the step could not be walked).
            let mut asks = super::rooms::gate_of(world, room).unwrap_or(0.0);
            if let Some(h) = here.filter(|h| *h != room) {
                let mut at = h;
                for step in super::errand::route(world, h, room).unwrap_or_default() {
                    let exits = super::rooms::exits_of(world, at);
                    let Some(next) = exits
                        .get(&step)
                        .or_else(|| exits.get(&step.to_lowercase()))
                        .copied()
                    else {
                        // (A way that cannot be followed is not called open.)
                        asks = f64::MAX;
                        break;
                    };
                    asks = asks.max(super::rooms::gate_of(world, next).unwrap_or(0.0));
                    at = next;
                }
            }
            // Watch 49: with every reachable creature told, the road still named the
            // one behind the door. One that cannot be reached is not offered at all.
            if asks > level + 0.5 {
                return None;
            }
            let asks = 0i64;
            Some((
                Some(room) != here,
                asks,
                n.split(' ').next().unwrap_or(&n).to_string(),
                super::mind::display(world, e.id),
                place,
            ))
        })
        .collect();
    all.sort();
    all.into_iter()
        .next()
        .map(|(away, _, word, shown, place)| (word, shown, place, !away))
}

/// The door a name dug to its own room, and the room it was dug from.
fn own_door(world: &World, name: &str) -> Option<(String, String)> {
    let mine = own_room(world, name)?;
    world.store.of_kind("room").find_map(|e| {
        let (via, _) = super::rooms::exits_of(world, e.id)
            .into_iter()
            .find(|(via, to)| *to == mine && via != "back" && via != "out")?;
        if e.id == mine {
            return None;
        }
        Some((via, plain_str(world, e.id, ROOM, "name")?.to_string()))
    })
}

/// A step as it is shown to this name, now: the line with what the world knows
/// filled in (which creature, which chunk, which door), and the reason.
fn shown(world: &World, name: &str, p: &Path, i: usize) -> (String, String) {
    let s = &p.steps[i];
    let (mut line, mut why) = (s.line.to_string(), s.why.to_string());
    match (p.key, i) {
        ("tell", 2) | ("tell", 4) => {
            if let Some((word, who, place, here)) = listener(world, name) {
                // Watch 48: "fill it in" took a story for a creature eight rooms
                // away, and the world refused it. Away, the step is the walk.
                if here {
                    line = format!("story {word} \"<a dozen words or more, in sentences>\"");
                    why = format!("{who} is here. {why}");
                } else {
                    line = format!("travel \"{place}\"");
                    why = format!("{who} is in {place}, and a story is told face to face: go there first. Then: {why}");
                }
            } else {
                line = "wants".to_string();
                why = format!("Every named creature you can reach has heard you; `wants` lists the rest and what stands between. {why}");
            }
        }
        // Watch 52: the bench's step was on the card at the Threshold and in the
        // Fogbank, where no bench is. Away from the Postern, the step is the walk.
        ("keep", 1) if room_key(world, name) != super::rooms::POSTERN => {
            line = "travel \"The Postern\"".to_string();
            why = format!("The Reading Bench is at the Postern, and a story is told where the listener is: go there first (or fell a wisp in the Fogbank instead, which pays a memory too). Then: {why}");
        }
        // Watch 56: "travel north" is a line of the Fogbank's, and the card said it at
        // the Postern ("There is no exit 'north'"). Away from the fog, the step is the
        // walk back to it. (The steps are numbered from nothing.)
        ("hunt", 4) if room_key(world, name) != "fogbank" => {
            line = "travel \"The Fogbank\"".to_string();
            why = format!("The door this step is about is the Fogbank's north one: go there first. Then `travel north`: {why}");
        }
        ("hunt", 2) if room_key(world, name) != "fogbank" => {
            line = "travel \"The Fogbank\"".to_string();
            why =
                format!("The wisps are in the Fogbank: go there first. Then `attack wisp`: {why}");
        }
        // (Watch 173, two seats, four cards: "attack wisp" on the road's card with
        // no wisp in the Fogbank, "No such creature here", and the card unchanged.)
        ("hunt", 2)
            if find_citizen(world, name)
                .and_then(|f| super::rooms::room_of(world, f.citizen))
                .is_some_and(|r| !combat::creatures_in(world, r).iter().any(|c| c.1 == "wisp")) =>
        {
            line = "look".to_string();
            why = "No wisp stands here just now (another name may have felled it): one drifts in within a minute or so, and `look` says when. Then `attack wisp`: a win is a memory.".to_string();
        }
        ("keep", 3) => {
            let door = free_door(world, name);
            // (Watch 182, a phone: "`dig pnredstartzq kelp` pre-fills kelp, my
            // biggest memory then, saying pay with your smallest": the line named
            // the oldest memory held.) The least, as the reason says.
            let chunk = find_citizen(world, name)
                .and_then(|f| super::memory::least(world, f.window).map(|c| c.0))
                .map(|c| super::called::chunk_word(world, c))
                .unwrap_or_else(|| "<a memory of yours>".to_string());
            line = format!("dig {door} {chunk} \"<a name for your room>\"");
            // Watch 34: the road told a passing name to dig, which it is refused.
            if find_citizen(world, name).is_some_and(|f| super::is_passing(world, f.citizen)) {
                why = format!("A passing name does not dig: send `keep` first, which makes this name a kept one, then this. {why}");
            }
        }
        ("keep", 4) => {
            if let Some((via, from)) = own_door(world, name) {
                why = format!(
                    "Your door is `{via}`, off {from}: `travel {via}` there walks in. {why}"
                );
            }
            // Watch 48: "describe" tapped in the Mudroom was refused ("this room is
            // the world's"). Outside your room, the step is the walk into it.
            let mine = own_room(world, name);
            let here =
                find_citizen(world, name).and_then(|f| super::rooms::room_of(world, f.citizen));
            if let Some(n) = mine
                .filter(|m| Some(*m) != here)
                .and_then(|m| plain_str(world, m, ROOM, "name"))
            {
                line = format!("travel \"{n}\"");
            }
        }
        _ => {}
    }
    // (Watch 94, a teller and a phone: the card's own walks say "N steps." first
    // since R442, and a road's step that is a walk did not.)
    if let Some(steps) = line
        .strip_prefix("travel \"")
        .and_then(|l| l.strip_suffix('"'))
        .and_then(|n| super::atlas::room_named(world, n))
        .zip(find_citizen(world, name))
        .and_then(|(to, f)| {
            let here = super::rooms::room_of(world, f.citizen)?;
            let hl = super::Curves::from_env().active_half_life.0 as f64
                * super::atlas::ATLAS_HALF_LIVES;
            super::atlas::best_way(world, f.citizen, here, to, hl).map(|(p, _)| p.len())
        })
        .filter(|n| *n > 1)
    {
        why = format!("{steps} steps. {why}");
    }
    // (Watch 114, a phone: "[[leave.ends_at_level]]" raw in a card. The card's
    // words are kept in the store and read from there, past the reply's filling.)
    (line, super::facts::fill(&why).into_owned())
}

fn path(key: &str) -> Option<&'static Path> {
    PATHS.iter().find(|p| p.key == key)
}

pub(crate) fn state(world: &World, name: &str) -> Value {
    find_citizen(world, name)
        .and_then(|f| world.store.entity(f.citizen))
        .and_then(|e| e.components.get(CITIZEN))
        .and_then(|c| match c.fields.get("tutorial") {
            Some(Field::Plain(v)) if v.is_object() => Some(v.clone()),
            _ => None,
        })
        .unwrap_or_else(|| json!({}))
}

/// P2 (David, 12-08): every rule is said once, where it first bites. "Explained only
/// on request" was a Clarity reason six times in ten Watches for the day alone; a
/// newcomer who opened the page at night was told what night is by nothing but a
/// cell. After a statement a person sends and reads the answer to, the first of
/// these that is true of the name and has not been said to it is said, once, at the
/// end of that answer:
///
/// - **night**: out of doors after dark, with the world keeping a day;
/// - **spared**: a new name beside something it could strike;
/// - **fade**: a level a fifth under what it lately was.
///
/// P3 rides here too: an answer that says a level, when the last one said was a
/// good way off, says which way it moved and why ("level numbers wandered", of a
/// level that had only been won up and faded down between two readings).
pub fn firsts(world: &mut World, name: &str, verb: &str, summary: &str) -> Option<String> {
    const SENT: [&str; 16] = [
        "look", "travel", "attack", "retreat", "rest", "gather", "story", "tell", "time", "chunks",
        "hold", "craft", "remember", "dig", "describe", "solve",
    ];
    // P1, second pass: a list just read is not offered again for twenty minutes
    // (noted here, on every surface's way out; the page's own quiet asking of a
    // list counts, the list having been put before the player all the same).
    // (Watch 61: "a repeated `next` turns the card": `attack`, taken, and the next
    // `next` said `retreat` to a name one blow from winning. Plain `next` moves on
    // from a line when nothing was sent since, or when the line itself was (a
    // `look` taken is not said again); a blow is the exception, being the thing to
    // send again, and anything else sent between two askings leaves it standing.)
    // D156 a (David, 12-14): what a name has sent since another name in the room
    // first led its card, counted, so that the lead can step back.
    if verb != "next" && verb != "tutorial" {
        let mut st = state(world, name);
        if st["lead"]["line"].is_string() {
            st["lead"]["sent"] = json!(st["lead"]["sent"].as_u64().unwrap_or(0) + 1);
            let _ = write(world, name, st);
        }
    }
    if verb != "next" {
        let mut st = state(world, name);
        let said_verb = st["idea_said"]
            .as_str()
            .and_then(|l| l.split_whitespace().next())
            .map(str::to_string);
        // (Watch 190: and a telling, in a fight by telling. A card turned there
        // led with `retreat` for the rest of the fight, where a blade's card
        // came back at the next blow.)
        let telling = verb == "story"
            && find_citizen(world, name)
                .is_some_and(|f| combat::engaged_with(world, f.citizen).is_some());
        let fought = (verb == "attack" || verb == "retreat" || telling)
            && st["passed"].as_object().is_some_and(|m| !m.is_empty());
        if said_verb.is_some_and(|v| v != verb || verb == "attack") || fought {
            st["idea_said"] = Value::Null;
            if fought {
                st["passed"] = json!({});
            }
            let _ = write(world, name, st);
        }
    }
    if [
        "wants", "slips", "lore", "recipes", "mine", "satchel", "letters", "chunks", "rest",
        "session", "waiting", "deeds", "company", "where", "hunt", "ladder", "audience",
    ]
    .contains(&verb)
    {
        let mut st = state(world, name);
        if st["did"][verb]
            .as_i64()
            .map_or(true, |t| world.now().0 - t > 60_000)
        {
            st["did"][verb] = json!(world.now().0);
            let _ = write(world, name, st);
        }
    }
    if verb == "look" {
        if let Some((k, at)) = super::travelers::present(world) {
            if find_citizen(world, name).and_then(|f| super::rooms::room_of(world, f.citizen))
                == Some(at)
            {
                let key = format!("traveler-{}-{}", k.key, world.now().0 / 86_400_000);
                noun_read(world, name, &key);
            }
        }
    }
    if !SENT.contains(&verb) {
        return None;
    }
    if SHORT_FIRST.with(|s| s.replace(false)) {
        return None;
    }
    let f = find_citizen(world, name)?;
    let room = super::rooms::room_of(world, f.citizen)?;
    let mut st = state(world, name);
    let told: Vec<String> = st["firsts"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let has = |k: &str| told.iter().any(|t| t == k);
    let level = super::memory::level(world, f.window);
    let now = world.now().0;
    // (Watch 156, a returner: "Your level was 164 and is 92", and then "your level
    // was 171 not long ago": a peak of another visit.) A name told on its way in
    // what it had and has is measured from what it has.
    let came_back = summary.contains("You were away ") && summary.contains("Your level was ");
    let peak = if came_back {
        level
    } else {
        st["peak"].as_f64().unwrap_or(0.0)
    };
    let young = combat::sheltered(world, f.citizen);
    let mut first: Option<(&str, String)> = None;
    if !has("night") && super::daynight::on(world) && super::daynight::night_out(world, room) {
        let h = super::daynight::hour(world);
        // (Whoever stood under the sky at the bell was told by the bell.)
        if h.since_ms > 90_000 || !summary.contains("Dusk. ") {
            first = Some(("night", format!(
                "(Said once, the first time you are out of doors after dark. The world keeps a day of its own, seven hours long, two of them dark: it is night now, until dawn in {}. Some things hunt only by night and some only by day; every door says which, and `look <door>` looks through one before you walk it. Out of doors a light matters: two of your blows in three land without one, three in four with, and by one carried the first blow of a fight never misses. `time` has the hour.)",
                combat::human(h.turn_in_ms)
            )));
        } else {
            first = Some(("night", String::new()));
        }
    } else if !has("spared")
        && young
        && combat::engaged_with(world, f.citizen).is_none()
        // (Watch 60: it came on the first screen, at the Postern beside the census
        // taker, "when I had not yet thought of striking anything". It waits for a
        // room where a fight is sized up.)
        && combat::sized_up(world, f.citizen, f.window, room).is_some()
    {
        first = Some(("spared", "(Said once: nothing strikes a new name first. For your first hour here, or until you hold level [[leave.ends_at_level]], a creature hits back only when you hit it. After that, what hunts comes for whoever stays in its room; each room's `look` says what hunts in it, and each door says so before you go through.)".to_string()));
    } else if !has("near100")
        && young
        && (30.0..100.0).contains(&level)
        // (Watches 183 and 184, two seats: "the level-40 new-name notice said
        // TWICE in one reply", this and the fight's own "You are at level 40…".)
        // The one the fight has said is the one said.
        && super::plain_num(world, f.citizen, super::CITIZEN, "leave_warned").is_none()
    {
        // (Watch 65, a keeper by night: a 39 XP errand took her from 37 past 100,
        // "a line I was never told about". Said from level 30, and before the word
        // about the name, which can wait a line.)
        // (Watch 63, the gate: eight sheets solved, and "You have reached level 100…
        // creatures that hunt will attack you first, now and for good": "nothing
        // warned me beforehand that sheet rewards would end my grace".)
        first = Some(("near100", format!(
            "(Said once: you hold level {level:.0}. Until level [[leave.ends_at_level]], or the end of your first hour if that comes sooner, a new name is not struck first. Then that ends, for good: what hunts strikes first in its own room. Any memory you earn can carry you past the level; each room's `look` and each door says what hunts there.)"
        )));
    } else if !has("keepname") && super::is_passing(world, f.citizen) && level >= 30.0 {
        // D126 a (David, 12-08): a newcomer is asked to keep the name once it holds
        // something. It was said in the first message and not again until a spade
        // was refused; forty minutes played under a passing name is forgotten an
        // hour after the page is shut, and there is nothing to come back to.
        first = Some(("keepname", format!(
            "(Said once: you hold level {level:.0}, and under a passing name. Go quiet for an hour, or `leave`, and the world forgets the name with all it holds. `keep` makes the name yours, and costs nothing: what you hold is then here when you come back, less what has faded, and a kept name can dig a room of its own.)"
        )));
    } else if !has("keepname") && !super::is_passing(world, f.citizen) && level >= 30.0 {
        // (Watch 64, a phone: the page's names are kept ones, by their passphrase,
        // and the newcomer "never got the name system explained": "it never said
        // whether my NAME survives".)
        first = Some(("keepname", format!(
            "(Said once: you hold level {level:.0}, and {name} is a kept name, yours by its passphrase: it is here when you come back, with what you hold, less what has faded. `waiting` says what will be waiting for you, and when; `leave` is how to go (on a phone, under settings).)"
        )));
    } else if !has("fade") && peak >= 10.0 && level <= peak * 0.8 {
        // (The higher of what was lately held and what was lately said: Watch 60
        // read "358 not long ago" three minutes after being told 368.)
        let peak = st["lv"]["v"]
            .as_f64()
            .filter(|_| world.now().0 - st["lv"]["at"].as_i64().unwrap_or(0) < 3_600_000)
            .map_or(peak, |v| v.max(peak));
        first = Some(("fade", format!(
            "(Said once: your level was {peak:.0} not long ago and is {level:.0}. A level is the sum of the memories you hold, and each is worth less by the minute, the vivid ones slowest; one spent on a making or a room is gone whole. Winning is what holds a level up. `chunks` shows each memory and how long it has.)"
        )));
    }
    // P3: the level, where an answer says one.
    let says_level = ["you hold ", "Your level", "Level "]
        .iter()
        .any(|m| summary.contains(m));
    let (shown, shown_at) = (st["lv"]["v"].as_f64(), st["lv"]["at"].as_i64().unwrap_or(0));
    let moved = shown
        // (Watch 89, a phone: "Your level was 56.5 and is 52.6" and "last said as
        // 20, 2m 34s ago, and is 53 now" in one reply. Where the reply has said what
        // the level was and is, that is the saying of it.)
        .filter(|_| !summary.contains("Your level was "))
        .filter(|_| says_level && first.is_none() && now - shown_at < 2 * 3_600_000)
        .filter(|v| (level - v).abs() >= (v * 0.2).max(5.0))
        .map(|v| {
            format!(
                "(Your level is {level:.0} now; it was {v:.0}, {} ago: {}.)",
                combat::human(now - shown_at),
                if level < v {
                    "memories fade by the minute, and one spent (on a making, a dig, a room) is gone whole; nothing else takes a level"
                } else {
                    "what you have won since"
                }
            )
        });
    let mut changed = false;
    if came_back || level > peak * 1.05 + 0.5 || (has("fade") && level < peak * 0.5) {
        st["peak"] = json!(level);
        changed = true;
    }
    if says_level && shown.map_or(true, |v| (level - v).abs() >= 1.0) {
        st["lv"] = json!({"v": level, "at": now});
        changed = true;
    }
    if let Some((k, _)) = &first {
        let mut list = told.clone();
        list.push((*k).to_string());
        st["firsts"] = json!(list);
        changed = true;
    }
    if changed {
        let _ = write(world, name, st);
    }
    first
        .map(|(_, line)| line)
        .filter(|l| !l.is_empty())
        .or(moved)
}

/// An exit's name the Mudroom does not have yet, for a room dug off it.
fn free_door(world: &World, name: &str) -> String {
    let taken = super::rooms::room_by_key(world, "mudroom")
        .map(|m| super::rooms::exits_of(world, m))
        .unwrap_or_default();
    [
        // (Watch 36: "hollow" is also a room, the Hollow Way, and `travel hollow` from
        // two rooms off walked a newcomer nine steps into its footpads.)
        "nook", "den", "burrow", "cubby", "garret", "snug", "alcove", "cell", "loft",
    ]
    .into_iter()
    .chain(std::iter::once(name))
    .map(str::to_lowercase)
    .find(|d| !taken.contains_key(d))
    .unwrap_or_else(|| "nook".to_string())
}

/// A room's own thing has been read by this name: `next` does not say it again.
/// A name has come back after a while away: the card's first word is what is
/// waiting, until that is read. (Watch 66, a returner on a phone: "the return page
/// said what changed but not what to do… make it the card".)
pub fn returned(world: &mut World, name: &str, level: f64, card: bool) {
    let mut st = state(world, name);
    if card {
        st["returned_at"] = json!(world.now().0);
    }
    // (Watch 66, a phone: "Your level was 120 and is 100" on the way in, and a
    // minute later "your level was last said as 126, 25m 36s ago". The welcome is
    // a level said.)
    st["lv"] = json!({"v": level, "at": world.now().0});
    let _ = write(world, name, st);
}

/// A note the world keeps with a name beside its card's state (D133 b's keep).
pub fn note(world: &World, name: &str, key: &str) -> Value {
    state(world, name)[key].clone()
}

/// Write such a note; `Null` takes it away.
pub fn set_note(world: &mut World, name: &str, key: &str, v: Value) {
    let mut st = state(world, name);
    if v.is_null() {
        if let Some(o) = st.as_object_mut() {
            o.remove(key);
        }
    } else {
        st[key] = v;
    }
    let _ = write(world, name, st);
}

/// A thing the card had put by (shown, and passed over) is put by no longer.
pub fn un_put_by(world: &mut World, name: &str, key: &str) {
    let mut st = state(world, name);
    let line = st["untaken"][key]["line"].as_str().map(str::to_string);
    let mut changed = false;
    for map in ["heldoff", "untaken"] {
        if let Some(m) = st[map].as_object_mut() {
            changed |= m.remove(key).is_some();
        }
    }
    if let Some(l) = line {
        for map in ["passed", "downed"] {
            if let Some(m) = st[map].as_object_mut() {
                changed |= m.remove(&l).is_some();
            }
        }
    }
    if changed {
        let _ = write(world, name, st);
    }
}

/// Whether this name read a list (or `session`) within the last `ms`.
pub fn did_lately(world: &World, name: &str, verb: &str, ms: i64) -> bool {
    state(world, name)["did"][verb]
        .as_i64()
        .is_some_and(|t| world.now().0 - t < ms)
}

/// Whether a marker has been set for this name (a thing said or done once).
pub fn noun_seen(world: &World, name: &str, key: &str) -> bool {
    state(world, name)["nouns"]
        .as_array()
        .is_some_and(|a| a.iter().any(|k| k.as_str() == Some(key)))
}

pub fn noun_read(world: &mut World, name: &str, room_key: &str) {
    let mut st = state(world, name);
    let mut list: Vec<Value> = st["nouns"].as_array().cloned().unwrap_or_default();
    if room_key.is_empty() || list.iter().any(|k| k.as_str() == Some(room_key)) {
        return;
    }
    list.push(json!(room_key));
    // (A world has some eighty rooms of its own; the list is theirs and no longer.)
    if list.len() > 120 {
        list.remove(0);
    }
    st["nouns"] = json!(list);
    let _ = write(world, name, st);
}

/// Write the state, with the step as the page shows it folded in.
pub(crate) fn write(world: &mut World, name: &str, mut st: Value) -> Result<(), CommandError> {
    let Some(f) = find_citizen(world, name) else {
        return Ok(());
    };
    let view = match st["path"].as_str().and_then(path) {
        Some(p) => {
            let i = st["step"].as_u64().unwrap_or(0) as usize;
            if i < p.steps.len() {
                let (line, why) = shown(world, name, p, i);
                json!({"line": line, "why": why, "n": i + 1, "of": p.steps.len()})
            } else {
                Value::Null
            }
        }
        None => Value::Null,
    };
    st["view"] = view;
    st["paths"] = json!(PATHS
        .iter()
        .map(|p| json!({"key": p.key, "pitch": p.pitch}))
        .collect::<Vec<_>>());
    let mut changes = BTreeMap::new();
    changes.insert("tutorial".to_string(), Field::Plain(st));
    super::set_citizen_fields(world, name, f.citizen, changes)
}

fn done_paths(st: &Value) -> Vec<String> {
    st["done"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect()
}

/// The question, as the Docent asks it.
pub fn question(st: &Value) -> String {
    let done = done_paths(st);
    let offers: Vec<String> = PATHS
        .iter()
        .filter(|p| !done.contains(&p.key.to_string()))
        .map(|p| format!("`tutorial {}`, {}", p.key, p.pitch))
        .collect();
    let lead = match (done.len(), offers.len()) {
        (0, _) => "What did you come to do? Four ways to live here, five steps down each".to_string(),
        (_, 0) => return "You have walked all four roads. `next` names one thing worth doing from where you stand.".to_string(),
        (_, 1) => "One road you have not walked".to_string(),
        (_, n) => format!("The {} roads you have not walked", if n == 2 { "two" } else { "three" }),
    };
    format!(
        "{lead}: {}. Each pays a small memory. `tutorial skip` and I say no more; `tutorial` brings it back.{}",
        offers.join("; "),
        // Watch 43: a wanderer found `travel <a room's name>` at minute fifty.
        if done.is_empty() { " (Worth knowing from the first: a room's name in place of an exit walks there in one line, `travel \"The Fogbank\"`, and `back` retraces your steps.)" } else { "" }
    )
}

fn road(p: &Path) -> &'static str {
    match p.key {
        "hunt" => "hunter",
        "tell" => "teller",
        "keep" => "keeper",
        _ => "reader",
    }
}

fn step_said(world: &World, name: &str, p: &Path, i: usize) -> String {
    let (line, why) = shown(world, name, p, i);
    format!(
        "Step {} of {} on the {}'s road: `{}`. {}",
        i + 1,
        p.steps.len(),
        road(p),
        line,
        why
    )
}

thread_local! {
    /// D154 a: this statement's `look` was a gate arrival's short first look, so the
    /// said-once paragraphs wait for the next line.
    pub static SHORT_FIRST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether `name` has never sent `look` (D154 a: a gate arrival's first is short).
pub fn never_looked(world: &World, name: &str) -> bool {
    state(world, name)["did"]["look"].is_null()
}

fn docent_says(world: &mut World, name: &str, text: String) {
    combat::narrate(world, name, format!("The Docent: \"{text}\""));
}

thread_local! {
    /// A call the play page made by itself (a panel keeping current, the look at
    /// login), not one the player sent: it ticks no step. Three of four at the
    /// keyboard had steps ticked by calls they never saw (the Watch of 11-22).
    pub static UNSENT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether the Docent is walking this name down a road just now.
/// Whether this name has ever stood in the room with this key.
fn walked(world: &World, name: &str, key: &str) -> bool {
    match (
        find_citizen(world, name),
        super::rooms::room_by_key(world, key),
    ) {
        (Some(f), Some(r)) => super::atlas::has_seen(world, f.citizen, r),
        _ => false,
    }
}

pub fn on_road(world: &World, name: &str) -> bool {
    state(world, name)["path"].as_str().and_then(path).is_some()
}

/// The question, put to a new name as it arrives: the first thing the Docent
/// says, in place of the three paragraphs of first moves that used to be.
pub fn greet(world: &mut World, name: &str) {
    let mut st = state(world, name);
    if st["asked"] == json!(true) {
        return;
    }
    st["asked"] = json!(true);
    // D154 a: through the gate the question is one line; `tutorial` has it whole.
    let by_gate = matches!(
        find_citizen(world, name)
            .and_then(|f| super::presence::door_field(world, f.citizen))
            .as_deref(),
        Some("gate" | "mcp")
    );
    let q = if by_gate && done_paths(&st).is_empty() {
        "What did you come to do? I will walk you five steps down any of four roads, and each pays a small memory: `tutorial hunt` (fight), `tutorial tell` (stories), `tutorial keep` (a room of your own), `tutorial read` (read closely). `tutorial skip` and I say no more; `tutorial` has it whole.".to_string()
    } else {
        question(&st)
    };
    if write(world, name, st).is_ok() {
        docent_says(world, name, q);
    }
}

/// After a statement of a name's has run: ask the question of a new name, once;
/// tick the step the world now sees done, and say the next. Never fails the
/// statement it rides on.
const HELD_LET_GO_MS: i64 = 5 * 60_000;

/// The words a held listener's card ends with.
const AUD_HELD_SAYS: &str =
    "You have set out on this, so the card keeps to it until the listener is told; `next another` drops it.";

/// "Wimble", of "The audience board's first: Wimble in The Kept House, …", or of
/// "3 steps. Wimble the housekeeper is there and wants a story about …".
/// How a listener's card begins where it is not the board's first. (Watch 195,
/// the auditor: "The audience board's first: Sallow": "first is Pettifer".)
const AUD_OTHER: &str = "On the audience board: ";

pub(crate) fn aud_of(why: &str) -> Option<String> {
    let name = if let Some((at, lead)) = ["The audience board's first: ", AUD_OTHER]
        .iter()
        .find_map(|lead| why.find(lead).map(|at| (at, *lead)))
    {
        // (Watch 198, the auditor: "story Sallow", the arrow, "story Sallow",
        // ten taps: a listener standing in the room was known by no name here,
        // so the arrow turned from nothing.) "Sallow here wants…", and "Sallow
        // in The Parlour, 2 steps…".
        let rest = &why[at + lead.len()..];
        match rest.find(" here wants ") {
            Some(end) if !rest[..end].contains(' ') => Some(&rest[..end]),
            _ => rest.split(" in ").next(),
        }
    } else if let Some(end) = why.find(" is there and wants a story about ") {
        why[..end]
            .rsplit(". ")
            .next()
            .and_then(|s| s.split(" the ").next())
    } else {
        None
    };
    name.map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty() && !n.contains(' '))
}

thread_local! {
    /// Set while a held thing's way is worked afresh: the way kept is not read.
    static NO_KEPT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The way the card keeps for what it holds, from the room the name stands in.
/// (Watch 163, three places: "travel down" in one room and "travel up" in the
/// next, four times round. A held thing's way was worked again in each room, and
/// two rooms' best ways can each run back through the other.) A way is worked
/// once and walked; it is worked again only when the name steps off it or a step
/// of it is refused.
pub(crate) fn kept_way(
    world: &World,
    name: &str,
    to: Option<super::EntityId>,
) -> Option<Vec<String>> {
    if NO_KEPT.with(|c| c.get()) {
        return None;
    }
    let f = find_citizen(world, name)?;
    let here = super::rooms::room_of(world, f.citizen)?;
    let st = state(world, name);
    let p = &st["held"]["path"];
    if p["at"] != json!(here.0) || to.is_some_and(|r| p["to"] != json!(r.0)) {
        return None;
    }
    let steps: Vec<String> = p["steps"]
        .as_array()?
        .iter()
        .filter_map(|x| x.as_str().map(str::to_string))
        .collect();
    let first = steps.first()?;
    super::rooms::exits_of(world, here)
        .contains_key(first)
        .then_some(steps)
}

/// The room a held thing is walked to and the whole way there, worked now.
fn held_way(
    world: &World,
    name: &str,
    f: &super::Found,
    held: &str,
) -> Option<(super::EntityId, Vec<String>)> {
    let here = super::rooms::room_of(world, f.citizen)?;
    if held.starts_with("room:") {
        return None;
    }
    if let Some(who) = held.strip_prefix("aud:") {
        let (creature, _) = super::mind::find_named(world, who)?;
        let room = world.store.entity(creature).and_then(|c| c.parent)?;
        let hl = super::Curves::from_env().active_half_life.0 as f64;
        let (p, _) = super::atlas::best_way(world, f.citizen, here, room, hl)?;
        return Some((room, p));
    }
    if let Some(kind) = held.strip_prefix("hunt:") {
        let l = hunt_lead(world, name, kind)?;
        return Some((l.room, l.way));
    }
    let e = super::ladder::all()
        .into_iter()
        .find(|e| super::ladder::key(e) == held)?;
    let to = super::rooms::room_by_key(world, e.at)?;
    super::ladder::way_to(world, name, to).map(|w| (to, w))
}

/// The hunting board's lead for a held kind: the room the card first walked
/// toward while a way is kept to it, and else the board's first.
fn hunt_lead(world: &World, name: &str, kind: &str) -> Option<super::hunter::Lead> {
    let leads: Vec<super::hunter::Lead> = super::hunter::board(world, name)
        .into_iter()
        .filter(|l| l.kind == kind && !l.way.is_empty())
        .collect();
    let kept = leads
        .iter()
        .position(|l| kept_way(world, name, Some(l.room)).is_some())
        .unwrap_or(0);
    leads.into_iter().nth(kept).map(|mut l| {
        if let Some(w) = kept_way(world, name, Some(l.room)) {
            l.way = w;
        }
        l
    })
}

/// D187 a, rebuilt (David, 12-22: "yes do the rebuild next"). What the card
/// holds, now: an errand (the ladder says), a listener, or a fight of the
/// hunting board's. Seven builds (R572 to R579) each mended one way a hold was
/// lost, by marking the lines other rules had made and ordering them; this asks
/// the held thing itself for its line, and the card's rule puts that line first.
fn held_now(world: &World, name: &str, f: &super::Found, held: &str) -> super::ladder::HeldNow {
    use super::ladder::HeldNow;
    let here = super::rooms::room_of(world, f.citizen);
    // A walk to a room for what is in it (a sheet, a slip, a delivery, a listener
    // the room offers): held to the door, and then the room has the card.
    if let Some(room) = held.strip_prefix("room:") {
        let stands = here.and_then(|r| plain_str(world, r, ROOM, "name")) == Some(room);
        let line = format!("travel \"{room}\"");
        // The reason is kept with the walk, and a reason can go stale on the way:
        // "You hold no memory, so you have no level" was said at levels 18 to 54
        // (Watches 166, 170, 171: a first memory earned by a story, not the wisp).
        let stale = state(world, name)["held"]["why"]
            .as_str()
            .is_some_and(|y| y.starts_with("You hold no memory"))
            && chunks_held(world, name) > 0;
        return if stands {
            HeldNow::Gone("you are there".into())
        } else if stale {
            HeldNow::Gone("you hold a memory now".into())
        } else if fits(world, f, &line) {
            let st = state(world, name);
            HeldNow::Do(
                line,
                format!(
                    "{} {ROOM_HELD_SAYS}",
                    st["held"]["why"]
                        .as_str()
                        .unwrap_or("The walk the card took up.")
                ),
            )
        } else {
            HeldNow::Gone(format!("the way to {room} is not yours just now"))
        };
    }
    if let Some(who) = held.strip_prefix("aud:") {
        let Some((creature, _)) = super::mind::find_named(world, who) else {
            return HeldNow::Gone(format!("{who} is not to be found"));
        };
        let meter = super::exchange::meter(world, name, creature);
        if !matches!(
            meter,
            super::exchange::Meter::Double | super::exchange::Meter::Plain(_)
        ) {
            return HeldNow::Gone(format!("{who} has had its stories of you for now"));
        }
        let room = world.store.entity(creature).and_then(|c| c.parent);
        // (Watch 182, a phone: "double: 3 in all" on the card after a wanted
        // story was told, against "until that creature takes a story of yours":
        // true, and unexplained.) Why it is double again is said with it.
        let said = if matches!(meter, super::exchange::Meter::Double)
            && super::exchange::told_this_hour(world, name, creature)
        {
            format!(
                // (Watch 188, three seats: "double again: your last story was
                // weighed, free, against the meaning… its hour with you begins
                // with the next": "pays four times?")
                "{}; still double: your last story to it did not begin its hour, so the next is paid double too",
                meter.said(world, name)
            )
        } else {
            meter.said(world, name)
        };
        if room.is_some() && room == here {
            return HeldNow::Do(
                format!("story {who} \""),
                format!("{who} is here, the listener the card walked you to: tell it the story it wants [{said}]. `wants` says what it wants. {AUD_HELD_SAYS}"),
            );
        }
        let hl = super::Curves::from_env().active_half_life.0 as f64;
        let way = match (here, room) {
            (Some(h), Some(r)) => kept_way(world, name, Some(r))
                .or_else(|| super::atlas::best_way(world, f.citizen, h, r, hl).map(|w| w.0)),
            _ => None,
        };
        return match way {
            Some(p) if !p.is_empty() => HeldNow::Do(
                format!("travel {}", p[0]),
                format!(
                    "{who} wants a story of yours [{said}], {} step{} off in {}. {AUD_HELD_SAYS}",
                    p.len(),
                    if p.len() == 1 { "" } else { "s" },
                    room.and_then(|r| plain_str(world, r, ROOM, "name"))
                        .unwrap_or("its room")
                ),
            ),
            _ => HeldNow::Wait(format!(
                "{who} waits for its story: you remember no way to it from here"
            )),
        };
    }
    if let Some(kind) = held.strip_prefix("hunt:") {
        if let Some(l) = hunt_lead(world, name, kind) {
            return HeldNow::Do(
                format!("travel {}", l.way[0]),
                format!(
                    "The hunting board's fight: a {kind} in {}, {} step{} off. {HUNT_HELD_SAYS}",
                    l.room_name,
                    l.way.len(),
                    if l.way.len() == 1 { "" } else { "s" }
                ),
            );
        }
        let blow = format!("attack {kind}");
        let stands =
            here.is_some_and(|r| combat::creatures_in(world, r).iter().any(|c| c.1 == kind));
        return if stands && fits(world, f, &blow) {
            HeldNow::Do(
                blow,
                format!("The fight the card was suggesting, from the hunting board: a {kind}, here. `look` sizes it as you stand. {HUNT_HELD_SAYS}"),
            )
        } else {
            // (Watch 195, the obedient player, who had felled four mothwings in
            // a blow each: "the board has no mothwing that is yours now":
            // "mothwings now beyond me?") Which it is, is said.
            let listed = super::hunter::board(world, name)
                .iter()
                .any(|l| l.kind == kind);
            HeldNow::Gone(if listed {
                format!("the {kind} the hunting board lists is not yours as you stand: an even fight, or a room that is not yours")
            } else {
                format!(
                    "no {kind} is left within {} doors of you: the last is felled, or gone",
                    super::hunter::BOARD_STEPS
                )
            })
        };
    }
    super::ladder::held_now(world, name, held)
}

/// What a card is of, if it is a thing the card walks a name to: an errand, a
/// listener, a fight of the board's.
fn is_goal(why: &str) -> bool {
    why.contains("What level ") || aud_of(why).is_some() || hunt_of(why).is_some()
}

/// The words a held walk's card ends with.
const ROOM_HELD_SAYS: &str =
    "The card will keep to this walk of yours until you are there; `next another` drops it.";

/// How long, on arriving where a held walk led, the room's own offers have the
/// card to themselves (no errand, listener or board fight is put over them).
const ARRIVED_MS: i64 = 120_000;

/// The words a held fight of the hunting board's ends with.
const HUNT_HELD_SAYS: &str =
    "You have set out on this, so the card keeps to it until the fight is fought; `next another` drops it.";

/// "longsight", of "The hunting board (`hunt` lists three): a longsight in …".
pub(crate) fn hunt_of(why: &str) -> Option<String> {
    let at = why.find("The hunting board (`hunt` lists three): a")?;
    // (Watch 195, the auditor: "shelf mouse walk, arrow twice: SAME, SAME". A
    // kind of two words was known here by its first, so the arrow turned from
    // "shelf", the hold kept "shelf", and the board had neither.) The kind is
    // all that stands between the article and " in <room>" or " here".
    let rest = why[at..].split("): ").nth(1)?;
    let end = [" in ", " here"]
        .iter()
        .filter_map(|m| rest.find(m))
        .min()?;
    let kind = rest[..end].trim();
    let kind = kind
        .strip_prefix("an ")
        .or_else(|| kind.strip_prefix("a "))
        .unwrap_or(kind)
        .trim();
    (!kind.is_empty()).then(|| kind.to_string())
}

/// D187 a: the key of the errand the card holds, while its twenty minutes run.
fn held_key(st: &Value, now_ms: i64) -> Option<String> {
    let at = st["held"]["at"].as_i64()?;
    (now_ms - at < PASSED_MS)
        .then(|| st["held"]["key"].as_str().map(str::to_string))
        .flatten()
}

pub fn after(world: &mut World, name: &str, verb: &str, result: &Value) {
    let Some(f) = find_citizen(world, name) else {
        return;
    };
    let mut st = state(world, name);
    if verb == "tutorial" || verb == "next" || UNSENT.with(|u| u.get()) {
        return;
    }
    // A counted teller's errand whose door the level has just reached is paid now,
    // not at the next telling (Watch 163).
    super::ladder::look_again(world, name);
    // D187 a, rebuilt: the hold, kept as each command is done. It is let go when
    // the held thing says it is gone (paid, told, felled, barred), when twenty
    // minutes have passed, or when `next` sets it down; and taken up when the
    // card's first line is a thing to walk to.
    if combat::heavy_rolls() {
        let t = world.now().0;
        // The room's own thing, read from the card's button, is read.
        if verb == "read" {
            if let Some(key) = super::rooms::room_of(world, f.citizen)
                .and_then(|r| plain_str(world, r, ROOM, "key"))
                .map(str::to_string)
            {
                let mut list: Vec<Value> = st["nouns"].as_array().cloned().unwrap_or_default();
                if !list.iter().any(|k| k.as_str() == Some(&key)) {
                    list.push(json!(key));
                    st["nouns"] = json!(list);
                    let _ = write(world, name, st.clone());
                }
            }
        }
        let mut changed = false;
        if let Some(h) = held_key(&st, t) {
            let told = result["earned"].is_number()
                && h.strip_prefix("aud:").is_some_and(|who| {
                    super::mind::find_named(world, who)
                        .and_then(|(c, _)| world.store.entity(c).and_then(|e| e.parent))
                        == super::rooms::room_of(world, f.citizen)
                });
            let felled = result["killed"] == true && h.starts_with("hunt:");
            let gone = matches!(
                held_now(world, name, &f, &h),
                super::ladder::HeldNow::Gone(_)
            );
            if gone {
                if let Some(room) = h.strip_prefix("room:") {
                    if super::rooms::room_of(world, f.citizen)
                        .and_then(|r| plain_str(world, r, ROOM, "name"))
                        == Some(room)
                    {
                        st["arrived"] = json!({"room": room, "at": t});
                    }
                }
            }
            if told || felled || gone {
                // (Watch 161, four seats: "say when it is dropped".) Let go of
                // unpaid, untold and unfought, the card says why.
                if let (false, false, super::ladder::HeldNow::Gone(why)) =
                    (told, felled, held_now(world, name, &f, &h))
                {
                    // (Watches 172 and 173, the gate: "the way to the Fogbank is
                    // not yours just now: I never asked". A name at the gate has
                    // no card on a screen to be told about.)
                    if why != "you are there"
                        && !combat::through_the_gate(world, name)
                        && (h.starts_with("aud:")
                            || h.starts_with("hunt:")
                            || h.starts_with("room:")
                            || !super::ladder::done(world, f.citizen, &h))
                    {
                        combat::narrate(
                            world,
                            name,
                            format!(
                                "The card (what `next` says) drops what it was keeping to: {why}."
                            ),
                        );
                    }
                }
                // An errand let go unpaid is not taken up again for five minutes,
                // so two errands are not named turn about.
                if gone
                    && !h.starts_with("aud:")
                    && !h.starts_with("hunt:")
                    && !h.starts_with("room:")
                    && !super::ladder::done(world, f.citizen, &h)
                {
                    st["heldoff"][h.as_str()] = json!(t + HELD_LET_GO_MS);
                }
                st["held"] = Value::Null;
                changed = true;
            }
        } else if !st["held"].is_null() {
            // Its twenty minutes have passed.
            st["held"] = Value::Null;
            changed = true;
        }
        if let Some(h) = st["held"]["key"].as_str().map(str::to_string) {
            let here = super::rooms::room_of(world, f.citizen);
            let p = st["held"]["path"].clone();
            let steps: Vec<String> = p["steps"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            let at_here = here.is_some_and(|r| p["at"] == json!(r.0));
            let stepped = here.is_some_and(|r| p["next"] == json!(r.0));
            let path = if at_here && verb != "travel" {
                p.clone()
            } else if stepped && steps.len() > 1 {
                let next =
                    here.and_then(|r| super::rooms::exits_of(world, r).get(&steps[1]).copied());
                json!({"at": here.map(|r| r.0), "to": p["to"], "next": next.map(|r| r.0), "steps": steps[1..]})
            } else if stepped {
                Value::Null
            } else {
                // Off the way, or a step of it refused: worked again from here.
                NO_KEPT.with(|c| c.set(true));
                let way = held_way(world, name, &f, &h);
                NO_KEPT.with(|c| c.set(false));
                match (here, way) {
                    (Some(r), Some((to, w))) if !w.is_empty() => {
                        let next = super::rooms::exits_of(world, r).get(&w[0]).copied();
                        json!({"at": r.0, "to": to.0, "next": next.map(|x| x.0), "steps": w})
                    }
                    _ => Value::Null,
                }
            };
            if path != p {
                st["held"]["path"] = path;
                changed = true;
            }
        }
        if let Some(m) = st["heldoff"].as_object_mut() {
            m.retain(|_, v| v.as_i64().is_some_and(|u| u > t));
        }
        if changed {
            let _ = write(world, name, st.clone());
        }
        // D193 a (David, 12-26): "hold only what the player pressed or sent, and
        // show the rest once". D187 a held an errand, a listener or a fight from
        // the moment the card SHOWED it (four Watches of "I never asked"). The
        // hold is taken up in `sent`, when the line sent is the card's own.
    }
    // A new name, not yet asked. Only in its first hour: a name that was here
    // before the tutorial was is not stopped at the door to be asked.
    // (A name that was here before the tutorial was is not asked, and has no
    // road: it goes on to the card's own rule below.)
    if st["asked"] != json!(true) && combat::sheltered(world, f.citizen) {
        st["asked"] = json!(true);
        let q = question(&st);
        if write(world, name, st).is_ok() {
            docent_says(world, name, q);
        }
        return;
    }
    let Some(p) = st["path"].as_str().and_then(path) else {
        // D141 a (David, 12-11). The card turned only when its ↻ was pressed or
        // `next` asked twice, and kept one line for a whole visit for names that
        // knew neither ("chunks" for six moves; a walk to a debt's holder twelve
        // times "while 6 creatures paid double beside me"). A line the card has
        // led with through five of the name's own commands, untaken, is passed
        // by as if turned, and comes back in twenty minutes as a turned line
        // does. A fight's lines are exempt.
        const UNTAKEN: u64 = 5;
        if combat::engaged_with(world, f.citizen).is_some() {
            return;
        }
        let Some((lead, _)) = ideas(world, name).into_iter().next() else {
            return;
        };
        let first = lead.split(' ').next().unwrap_or("");
        if ["attack", "retreat", "rest"].contains(&first) {
            return;
        }
        if first == verb {
            if !st["led"].is_null() {
                st["led"] = Value::Null;
                let _ = write(world, name, st);
            }
            return;
        }
        let n = if st["led"]["line"].as_str() == Some(lead.as_str()) {
            st["led"]["n"].as_u64().unwrap_or(0) + 1
        } else {
            1
        };
        if n >= UNTAKEN {
            let t = world.now().0;
            st["passed"][lead.as_str()] = json!(t);
            if let Some(m) = st["passed"].as_object_mut() {
                m.retain(|_, v| v.as_i64().is_some_and(|a| t - a < PASSED_MS));
            }
            st["led"] = Value::Null;
        } else {
            st["led"] = json!({"line": lead, "n": n});
        }
        let _ = write(world, name, st);
        return;
    };
    let mut i = st["step"].as_u64().unwrap_or(0) as usize;
    let before = i;
    // More than one step may be done by one line: all of them tick.
    while i < p.steps.len() && (p.steps[i].done)(world, name, verb, result) {
        i += 1;
    }
    if i == before {
        // (Watch 64, two phones: the card "stayed on the tutorial step `chunks` for
        // about 20 minutes through eight stories. It was no help." A road whose step
        // is passed by for five things done is set down, as `tutorial skip` would,
        // and the card says what is worth doing from where the name stands.)
        const DOING: [&str; 10] = [
            "story", "attack", "travel", "solve", "remember", "dig", "craft", "describe", "tell",
            "gather",
        ];
        if i < p.steps.len() && DOING.contains(&verb) {
            let (line, _) = shown(world, name, p, i);
            // (Watches 87 to 89: the road came down at the tenth, twelfth and
            // twentieth line, never the fifth: a `travel` elsewhere was not counted
            // while the step was a `travel`, nor a `story` while it was a `story`.
            // Every doing-command that leaves the step undone counts.)
            // (Watch 172, a phone: "You have been busy with other things", said in
            // the fight the step had asked for: a wisp takes more blows than five.)
            if verb == "attack" && line.starts_with("attack") {
                return;
            }
            // (Watch 173: the step said `travel "The Fogbank"`, the name sent
            // exactly that, and was told it had "been busy with other things".) A
            // command that turns the step's own line is toward the step.
            let toward = st["view"]["line"]
                .as_str()
                .is_some_and(|was| was != line.as_str());
            if !toward {
                let idle = st["idle"].as_u64().unwrap_or(0) + 1;
                // (D141 a, and Watch 86: a road's step led the card through seven
                // lines that were not it, "travel The Fogbank" and "attack wisp", and
                // the page folded the card to a sliver. Five, as for the card's own
                // lines; it was eight.)
                if idle >= 5 {
                    let k = p.key.to_string();
                    st["at"][k.as_str()] = st["step"].clone();
                    st["last"] = json!(k);
                    st["path"] = Value::Null;
                    st["step"] = json!(0);
                    st["skipped"] = json!(true);
                    st["idle"] = json!(0);
                    if write(world, name, st).is_ok() {
                        combat::leave_by_level(world, name, f.citizen);
                        docent_says(world, name, format!("You have been busy with other things, so I have set the {k} road down at step {} of {}: `tutorial {k}` takes it up there whenever you like. Until then the card says what is worth doing from where you stand.", before + 1, p.steps.len()));
                    }
                    return;
                }
                st["idle"] = json!(idle);
                let _ = write(world, name, st.clone());
            }
        }
        // Watch 49: standing inside the room the step had sent it to, the card still
        // said to travel there. A step whose line has changed with the place is
        // written again.
        if i < p.steps.len() {
            let (line, why) = shown(world, name, p, i);
            if st["view"]["line"].as_str() != Some(line.as_str())
                || st["view"]["why"].as_str() != Some(why.as_str())
            {
                let _ = write(world, name, st);
            }
        }
        return;
    }
    // A step the world already saw done is named, not passed over in silence.
    let already = match i - before {
        1 => String::new(),
        2 => format!(", and step {} with it", before + 2),
        _ => format!(", and steps {} to {} with it", before + 2, i),
    };
    if i < p.steps.len() {
        st["step"] = json!(i);
        st["idle"] = json!(0);
        if write(world, name, st).is_ok() {
            docent_says(
                world,
                name,
                format!("Done{already}. {}", step_said(world, name, p, i)),
            );
        }
        return;
    }
    finish(world, name, st, p);
}

/// D61 b (David, 12-05): the hunter's road ended on a door the world itself warns a
/// newcomer off. Reading the warning is the step: the refusal ticks it, and the road
/// is walked without the Shallows.
pub fn door_warned(world: &mut World, name: &str, room_key: &str) {
    if room_key != "shallows" || UNSENT.with(|u| u.get()) {
        return;
    }
    let st = state(world, name);
    let Some(p) = st["path"].as_str().and_then(path) else {
        return;
    };
    if p.key != "hunt" || st["step"].as_u64().unwrap_or(0) as usize != p.steps.len() - 1 {
        return;
    }
    docent_says(
        world,
        name,
        "Done: you read the door, and that was the step. Come back to it stronger, at about the level it says; the wisps and the Orchard's mothwings will get you there, and `travel north anyway` is yours whenever you choose it.".to_string(),
    );
    finish(world, name, st, p);
}

fn finish(world: &mut World, name: &str, mut st: Value, p: &'static Path) {
    let Some(f) = find_citizen(world, name) else {
        return;
    };
    let mut done = done_paths(&st);
    let first = !done.contains(&p.key.to_string());
    if first {
        done.push(p.key.to_string());
    }
    st["done"] = json!(done);
    st["path"] = Value::Null;
    st["step"] = json!(0);
    st["last"] = json!(p.key);
    st["at"][p.key] = Value::Null;
    // Nothing more is asked until it is asked for: the card does not come back
    // with "which road?" the moment one is walked.
    st["skipped"] = json!(true);
    let left: Vec<String> = PATHS
        .iter()
        .filter(|x| !done.contains(&x.key.to_string()))
        .map(|x| format!("`tutorial {}`", x.key))
        .collect();
    let paid = if first {
        let curves = super::Curves::from_env();
        let path_xp = super::memory::sized(world, name, PATH_XP, true);
        super::memory::earn_chunk(
            world,
            name,
            f.window,
            &format!("the {} road walked to its first turning", p.key),
            path_xp,
            0.6,
            &curves,
        )
        .ok()
        .map(|c| {
            format!(
                " You will remember having learned it: chunk-{} worth {path_xp:.0} XP.",
                c.0
            )
        })
        .unwrap_or_default()
    } else {
        String::new()
    };
    let _ = world.note(
        Actor::Citizen(name.to_string()),
        TUTORED,
        json!({"by": name, "path": p.key, "what": "finished"}),
    );
    if write(world, name, st).is_ok() {
        combat::leave_by_level(world, name, f.citizen);
        docent_says(
            world,
            name,
            format!(
                "{}{paid} {}",
                p.end,
                if left.is_empty() {
                    "You have walked all four. `next` will always name one thing worth doing."
                        .to_string()
                } else {
                    format!(
                        "The other roads are there when you want them: {}. And `next` will always name one thing worth doing.",
                        left.join(", ")
                    )
                }
            ),
        );
    }
}

/// What a road's walker does next, once the five steps are behind them.
fn onward(world: &World, name: &str, key: &str) -> Option<String> {
    let f = find_citizen(world, name)?;
    match key {
        "hunt" => {
            let level = super::memory::level(world, f.window);
            // The fighter's road, door by door.
            let road = ["shallows", "ossuary", "gallery", "oubliette"];
            // (Watch 182, a keyboard at level 262: "The door for you is the
            // Ossuary (it asks 250)" and on arrival "4 revenants… not yours as you
            // stand: felling them all costs you about 192 hit points, and you have
            // 56"; fled, and `next` said the Ossuary again.) The door for a name is
            // the deepest its level opens whose room is its own as it stands; a
            // deeper one that is open and not yet its own is said as that.
            let doors: Vec<(String, f64, bool)> = road
                .iter()
                .filter_map(|k| {
                    let r = super::rooms::room_by_key(world, k)?;
                    Some((
                        plain_str(world, r, ROOM, "name")?.to_string(),
                        super::rooms::gate_of(world, r)?,
                        combat::sized_up_hunt(world, f.citizen, f.window, r)
                            .is_some_and(|(_, _, not_yours)| not_yours),
                    ))
                })
                .collect();
            let beyond = doors
                .iter()
                .rev()
                .find(|(_, asks, _)| *asks <= level)
                .filter(|(_, _, not_yours)| *not_yours)
                .map(|(n, asks, _)| {
                    format!(
                        " {n} (it asks {asks:.0}) is open to your level too, but what hunts there together is not yours as you stand: its door says what it would cost."
                    )
                })
                .unwrap_or_default();
            let doors: Vec<(String, f64)> = doors
                .into_iter()
                .filter(|(_, asks, not_yours)| *asks > level || !*not_yours)
                .map(|(n, asks, _)| (n, asks))
                .collect();
            let open = doors.iter().rev().find(|(_, asks)| *asks <= level);
            let shut = doors.iter().find(|(_, asks)| *asks > level);
            Some(match (open, shut) {
                // (Watch 182, two seats: "The door for you is the Shallows (it asks
                // 50)" at 167 and 171, "a wrong goal".) A door a name has twice the
                // level for is behind it, and is said so.
                (Some((n, asks)), Some((m, more))) if level >= asks * 2.0 => format!(
                    "Your level is {level:.0}. On the hunter's road {n} (it asks {asks:.0}) is well behind you, and the next door, {m}, asks {more:.0}: you are {:.0} short of it. Until then `hunt` lists the fights that are your size.{beyond}",
                    more - level
                ),
                (Some((n, asks)), Some((m, more))) => format!(
                    "Your level is {level:.0}. The door for you is {n} (it asks {asks:.0}): `travel \"{n}\"`, and `look` there sizes up the fight first. The next, {m}, asks {more:.0}.{beyond}"
                ),
                (Some((n, asks)), None) if !beyond.is_empty() => format!(
                    "Your level is {level:.0}. The door for you is {n} (it asks {asks:.0}): `travel \"{n}\"`, and `look` there sizes up the fight first.{beyond}"
                ),
                (Some((n, asks)), None) => format!(
                    "Your level is {level:.0}, and every door on the hunter's road is yours: {n} (it asks {asks:.0}) is the deepest, `travel \"{n}\"`."
                ),
                (None, Some((m, more))) => format!(
                    "Your level is {level:.0}. The Fogbank's wisps are your size: `travel \"The Fogbank\"` and `attack wisp`. The first door, {m}, asks {more:.0}.{beyond}"
                ),
                (None, None) => return None,
            })
        }
        "tell" => {
            let known = super::bard::known_to(world, name);
            let to = listener(world, name).map(|(word, who, place, here)| {
                if here {
                    format!(" {who} is here and has not heard you: `story {word} \"...\"`.")
                } else {
                    format!(" {who}, in {place}, has not heard you.")
                }
            });
            Some(format!(
                "{known} named creature{} know{} you. `wants` says what each would hear tonight (a story on what one wants pays double); `repute` is your standing, and `deeds` lists what there is to sing.{}",
                if known == 1 { "" } else { "s" },
                if known == 1 { "s" } else { "" },
                to.unwrap_or_default()
            ))
        }
        "keep" => match own_room(world, name) {
            Some(room) if super::tending::standing(world, room) < 3 => {
                let n = plain_str(world, room, ROOM, "name").unwrap_or("Your room");
                Some(format!(
                    "{n} can stand higher: `look` inside it names what it wants next, and `mine` says how it stands."
                ))
            }
            Some(_) => Some("Your room is Cherished. `mine` lists what you keep; `dig` from inside it opens another.".to_string()),
            None => Some("You keep no room now. `dig <door> <chunk> \"<a name>\"` in the Mudroom opens one.".to_string()),
        },
        "read" => {
            let known = super::lore::known(world, name).len();
            let all = super::lore::SOURCES.len();
            Some(if known < all {
                format!(
                    "You have read {known} of {all} things that teach a making: `lore` says where the rest are said to be, and `slips` which of today's twelve you have not answered."
                )
            } else {
                "You have read everything that teaches a making. `slips` says which of today's twelve you have not answered; `recipes` what you can make.".to_string()
            })
        }
        _ => None,
    }
}

/// David, 12-06: after a road the card does not go quiet. What there is to do from
/// here, each a line that can be sent and one sentence of why, the likeliest first;
/// the card shows one, and "something else" turns to the next.
pub fn ideas(world: &World, name: &str) -> Vec<(String, String)> {
    let (out, _) = ideas_here(world, name);
    let tiers = TIERS.with(|c| c.borrow().clone());
    let out = last_rules(world, name, out);
    ranked(world, name, out, &tiers)
}

thread_local! {
    /// The rows of the order's table that `ideas_here` gave its lines, for the
    /// ranking that comes after it.
    static TIERS: std::cell::RefCell<Vec<(String, u8)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A card's lines: each a line to send and its reason.
type Lines = Vec<(String, String)>;

/// One thing a name could do now that pays: an errand, a listener, a fight.
struct Thing {
    line: String,
    why: String,
    /// What it would pay, as its board says.
    pay: f64,
    /// Doors to it; none where it is in the room.
    steps: usize,
    /// What the hold knows it by.
    key: Option<String>,
    /// The doors to it, in order.
    way: Vec<String>,
    /// Whether its end is a fight (a room that hunts may be its end).
    fight: bool,
}

/// D210 a (David, 01-01: "d210:a"): between fights the card is ONE ranking.
/// (Watches 186 to 191, every seat that judged the card, and six loops of fixes
/// to its forty rules: "put an open errand, a listener or a fight, especially
/// one in the room, before any walk, a list or a read".) Every thing the three
/// boards say the name could do now is weighed by what it pays for its steps:
///
/// 1. what could hurt the name where it stands (the table's first rows: a
///    challenge, a bad wound, the bog, a debt, what hunts here);
/// 2. what is IN THE ROOM and pays: an open errand's creature, a listener, a
///    fight sized the name's own, the best pay first (D208 a: before a walk the
///    name has set out on, which stays held and is the card again after);
/// 3. what the name has taken up (D187 a), until it is done or turned from;
/// 4. the walks, by pay a step, that pay a point a step or more (D191 a);
/// 5. what else the room offers (its reads, its slips, its sheets);
/// 6. a walk that pays under a point a step, said as that (D205 a);
/// 7. the lists, and what was turned from.
///
/// A walk that would be stopped on its way (a door above the name, a room not
/// its own, a hunter between) is no card: `ladder`, `audience` and `hunt` still
/// list it. Under half its hit points a name is walked to no fight and no
/// errand. The old rules still make the lines of 1, 5 and 7, and the held
/// thing's own words; they no longer choose among errands, listeners and fights.
fn ranked(
    world: &World,
    name: &str,
    out: Vec<(String, String)>,
    tiers: &[(String, u8)],
) -> Vec<(String, String)> {
    let Some(f) = find_citizen(world, name) else {
        return out;
    };
    if combat::engaged_with(world, f.citizen).is_some() || !combat::heavy_rolls() {
        return out;
    }
    let Some(here) = super::rooms::room_of(world, f.citizen) else {
        return out;
    };
    let st = state(world, name);
    let now_ms = world.now().0;
    let (hp, max) = (
        combat::hp(world, f.citizen),
        combat::max_hp(world, f.citizen),
    );
    let half = hp >= max * 0.5;
    let tier_of = |l: &str| tiers.iter().find(|x| x.0 == l).map_or(TIER_ELSE, |x| x.1);
    // D211 a (David, 01-01: "a"): a thing keeps its place until the name itself
    // turns from it ("something else"), or the world has just refused or answered
    // it. (Watch 193, the auditor: worse cards up from 34 to 57, reads and scraps
    // leading. D193 a puts by for twenty minutes whatever was shown and not
    // taken, and a player off the card one time in three had every errand put by
    // inside ten minutes.) Shown and not taken is no longer a reason to move a
    // thing in the ranking.
    let since = |v: &Value| v.as_i64().is_some_and(|t| now_ms - t < PASSED_MS);
    // (A thing the boards know is turned from as that thing, whatever door it
    // lies by: two things by one door are not both turned from with one of
    // them. Live, the first night: a bookworm turned from, and the inkling two
    // steps off by the same door went with it.)
    let turned = |t: &Thing| {
        let by_hand = match t.key.as_deref() {
            Some(k) => since(&st["turned_keys"][k]),
            None => since(&st["turned"][t.line.as_str()]),
        };
        by_hand
            // (The arrow's last resort: a card that came back the same, with
            // another to show, is turned from by its line whatever it is for.)
            || since(&st["stuck"][t.line.as_str()])
            || st["tried"][card_key(&t.line).as_str()]["at"]
                .as_i64()
                .is_some_and(|at| now_ms - at < TRIED_MS)
    };
    let held = held_key(&st, now_ms);
    // (Watch 162: walked to a sheet, and on arrival the button walked out to an
    // errand.) Where a held walk to a room has just ended, what the room offers
    // has the card for two minutes, as the old rules left it.
    if st["arrived"]["at"]
        .as_i64()
        .is_some_and(|at| now_ms - at < ARRIVED_MS)
        && st["arrived"]["room"].as_str() == plain_str(world, here, ROOM, "name")
    {
        // (Watch 196, the obedient player: "stay until you are whole", and the
        // card left the fire at 74 of 83: walked there by the card, the room's
        // own rows had the card, and had no such row.)
        let mut out = out;
        if plain_str(world, here, ROOM, "key") == Some("watch-fire")
            && hp < max * 0.95
            && !out.first().is_some_and(|(l, _)| l == "rest")
        {
            out.retain(|(l, _)| l != "rest");
            out.insert(0, ("rest".into(), format!("You are at the Watch-fire with {hp:.0} of {max:.0} hit points, and a body mends four times as fast here as anywhere: stay until you are whole (this says how long). What the card would walk you to is next, and will keep.")));
        }
        return out;
    }
    // (Watch 192, the ranking's first: three seats, six loops. "travel west",
    // then "Something hunts here… East", then "travel west" again; an errand's
    // step south and a board's step north, six rounds; and under half its hit
    // points the old rows' walks came back, the ranking having no row.) A walk
    // is no card where it would be stopped before its end; where its first step
    // is back into a room the card has just had the name leave; or where its end
    // is a room that hunts and, taken all together as the name stands, is not
    // its own: the old rows would walk it out again.
    const BIT_MS: i64 = 10 * 60_000;
    let bit = st["bit"]["room"]
        .as_str()
        .filter(|_| {
            st["bit"]["at"]
                .as_i64()
                .is_some_and(|at| now_ms - at < BIT_MS)
        })
        .map(str::to_string);
    let spared = combat::spared(world, f.citizen);
    let rooms_of = |way: &[String]| {
        let mut at = here;
        let mut seen = vec![here];
        for step in way {
            match super::rooms::exits_of(world, at).get(step) {
                Some(&to) => {
                    at = to;
                    seen.push(to);
                }
                None => break,
            }
        }
        seen
    };
    let stop_from =
        |from: foxing_store::EntityId, way: &[String], end: &str, end_is_fight: bool| {
            super::rooms::first_stop(world, f.citizen, f.window, from, way).is_some_and(
                |(room, need)| {
                    if end_is_fight && room == end && need <= 0.0 {
                        return false;
                    }
                    // (Live, the first night: a ragpicker the board called the
                    // name's, 40 XP two steps off, and no card: a wisp in the
                    // Fogbank between would notice a passer.) A room on the way
                    // where something would notice the name stops the walk there,
                    // and is a fight: where that room is the name's own as it
                    // stands, the walk is still a card (the fight is the card there,
                    // and the walk after it); where it is not, the old rows would
                    // walk the name out again, and it is none.
                    if need == -1.0 {
                        let mut at = from;
                        for step in way {
                            let Some(&to) = super::rooms::exits_of(world, at).get(step) else {
                                break;
                            };
                            at = to;
                            if plain_str(world, at, ROOM, "name") == Some(room.as_str()) {
                                return !spared
                                    && !combat::room_is_mine(world, f.citizen, f.window, at);
                            }
                        }
                    }
                    true
                },
            )
        };
    let barred = |way: &[String], end_is_fight: bool, even_ok: bool| {
        let seen = rooms_of(way);
        let at = *seen.last().unwrap_or(&here);
        let end = plain_str(world, at, ROOM, "name").unwrap_or("");
        seen.get(1)
            .and_then(|r| plain_str(world, *r, ROOM, "name"))
            .is_some_and(|n| bit.as_deref() == Some(n))
            || stop_from(here, way, end, end_is_fight)
            // (The board sizes its own fight's room, its `pack`: a fight of
            // the board's is not judged twice. Live, the first night: a
            // ragpicker the board called the name's, 40 XP two steps off, and
            // no card for it.)
            // (Watch 194: one rule, `combat::room_is_mine`, for the board, the
            // walk and the room the walk ends in: a walk that ends where the
            // card would say "Something hunts here" and walk the name out is none.)
            // (Watches 194 to 197: "a hermit's room under water", "the Barnacle
            // Vault flooding while the card offered riddles", "two anemones,
            // and under water".) A walk that ends in a room under the tide is
            // no card while it is.
            || (at != here && super::tide::flooded(world, at))
            // (And an errand's even fight, for a name that is whole: R680.)
            || (at != here
                && !spared
                && !combat::room_is_mine(world, f.citizen, f.window, at)
                && !(even_ok && combat::room_is_even(world, f.citizen, f.window, at)))
    };
    // (Watch 193, the auditor at full hit points: Orchard "travel lane" (an
    // usher's errand), Lane "travel orchard" (a tipstaff's), four rounds: each
    // walk read as open from two rooms off and as stopped from one.) A walk the
    // card leads with is one that is still open from every room along it.
    let stops_later = |way: &[String], end_is_fight: bool| {
        let seen = rooms_of(way);
        let end = seen
            .last()
            .and_then(|r| plain_str(world, *r, ROOM, "name"))
            .unwrap_or("");
        (1..way.len()).any(|k| {
            seen.get(k)
                .is_some_and(|r| stop_from(*r, &way[k..], end, end_is_fight))
        })
    };
    // (Watch 192, three seats: "a pigeon, 1 step: about 1 to you" with four
    // unfelled things in the room; "when errands run out, say so; do not offer
    // scraps".) Past a name's first levels, what pays under two points is no
    // card of its own; nor, at any level, is what takes more than it pays.
    let level = super::memory::level(world, f.window);
    let scrap = |pay: f64| (level >= 30.0 && pay < 2.0) || pay <= 0.0;
    // (Watches 191 to 193, the obedient player's first complaint three times:
    // "redactor paid 0.5, halved a memory to 7.9"; a censor's errand, "about 19
    // lost for 19 paid"; engrossers "paid 3, moved three to five memories
    // each": "put what a fight takes on the card".) What a kind takes from a
    // name as it is fought is said on the card that sends the name to it, and
    // counted against what it pays.
    let top3 = {
        let now = world.now();
        let mut v: Vec<f64> = world
            .store
            .children(f.window)
            .filter(|e| e.kind == "chunk")
            .filter_map(|e| {
                world
                    .store
                    .read_field(e.id, super::CHUNK, "value", now)
                    .ok()
                    .and_then(|x| x.as_f64())
            })
            .collect();
        v.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
        v.truncate(3);
        if v.is_empty() {
            0.0
        } else {
            v.iter().sum::<f64>() / v.len() as f64
        }
    };
    let takes = |room: foxing_store::EntityId, kind: &str, rounds: f64| -> (f64, String) {
        use super::stacks::Trick;
        let Some(c) = combat::creatures_in(world, room)
            .into_iter()
            .find(|c| c.1 == kind && super::mind::name(world, c.0).is_none())
        else {
            return (0.0, String::new());
        };
        let Some(t) = super::stacks::trick_of(world, c.0) else {
            return (0.0, String::new());
        };
        let cost = match t {
            Trick::Forget => 0.5 * top3,
            Trick::Clip => 0.1 * top3 * (rounds / 2.0).max(1.0),
            Trick::Sweat => 0.05 * level,
            // (Watch 194: "the lamprey walk never named the bite", "footpad
            // card omits theft": every trick is said; three are counted.)
            _ => 0.0,
        };
        let said = super::facts::fill(super::stacks::trick_said_of(world, c.0, t)).into_owned();
        // (Watch 195, the auditor: "WHAT IT TAKES: it says your name back
        // wrong… and the saying costs you nothing": "something is taken;
        // nothing is".) What takes a memory is what it TAKES; another trick is
        // its trick; and a trick that costs nothing is not a thing to say here.
        if matches!(t, Trick::Chatter) {
            return (0.0, String::new());
        }
        if !matches!(
            t,
            Trick::Forget | Trick::Clip | Trick::Sweat | Trick::Enter | Trick::Pinch
        ) {
            return (0.0, format!(" ITS TRICK: {said}."));
        }
        (
            cost,
            if cost >= 0.5 {
                // (Watch 194, the second-language reader: "counted here against
                // what it pays", not understood.)
                format!(" WHAT IT TAKES: {said}. For you now that is about {cost:.0} XP of memory lost; the card has taken it off what this pays.")
            } else {
                format!(" WHAT IT TAKES: {said}.")
            },
        )
    };
    // Whole enough for an even fight: nine tenths of a name's hit points.
    let whole = hp >= max * 0.9;
    let mut things: Vec<Thing> = Vec::new();
    // The errands whose creature stands in this room: kind, and prize.
    let mut errands_here: Vec<(&str, f64)> = Vec::new();
    if half {
        for (e, way) in super::ladder::open_with_ways(world, name) {
            let key = super::ladder::key(e);
            if way.is_empty() {
                errands_here.push((e.kind, super::ladder::prize(e)));
            }
            if barred(&way, true, whole) {
                continue;
            }
            let Some((line, why)) =
                super::ladder::card_for(world, name, e, held.as_deref().filter(|h| *h == key))
            else {
                continue;
            };
            if line == "rest" {
                continue;
            }
            // (Watch 194, the auditor: "attack tipstaff", an errand's blow, in a
            // room that said "not yours as you stand": 24 hit points; and "Mend
            // first" for a fight not hers at full.) An errand's fight is the
            // card's where the creature is the name's by the one rule.
            let there = super::rooms::room_by_key(world, e.at);
            // (The one to fell is the easiest of its kind there, as the ladder
            // sizes it: an errand asks for one.)
            let its = there.and_then(|r| {
                combat::creatures_in(world, r)
                    .into_iter()
                    .filter(|c| c.1 == e.kind && super::mind::name(world, c.0).is_none())
                    .filter(|c| !super::hunter::TOLD_AT.contains(&c.1.as_str()))
                    .filter(|c| !super::company::is_twofold(world, c.0))
                    .map(|c| {
                        let (r, s) = combat::size_up(world, f.citizen, f.window, c.0);
                        (r - s, c.0)
                    })
                    .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
                    .map(|c| c.1)
            });
            let mine = its.map_or(true, |c| {
                combat::creature_is_mine(world, f.citizen, f.window, c)
            });
            // (Watch 196, a name at level 145: eight errands open on the
            // ladder, each an even fight, and the card "cycles nothing-pays":
            // STUCK.) An errand is what a level is for: an even one is the
            // card's for a name that is whole, and says that it is even.
            // (In its own room from seven tenths: what a passing blow leaves.)
            let even = !mine
                && (whole || (way.is_empty() && hp >= max * 0.7))
                && its.is_some_and(|c| combat::creature_is_even(world, f.citizen, f.window, c));
            if !mine && !even {
                continue;
            }
            // (Watch 197, the obedient player: the card said "AN EVEN FIGHT",
            // of the narrow tipstaff; `attack tipstaff` struck the other, "not
            // yours": thrown out, 15 XP and 42 hit points.) Where more than one
            // of the kind stands in the room, the blow names the one sized.
            let line = match its.filter(|_| way.is_empty() && line.starts_with("attack ")) {
                Some(c)
                    if combat::creatures_in(world, here)
                        .iter()
                        .filter(|x| x.1 == e.kind && super::mind::name(world, x.0).is_none())
                        .count()
                        > 1 =>
                {
                    format!("attack {}", super::mind::tagged(world, c).trim())
                }
                _ => line,
            };
            let (cost, said) = there.map(|r| takes(r, e.kind, 4.0)).unwrap_or_default();
            let said = if even {
                let (r, s) = its.map_or((0.0, 0.0), |c| {
                    combat::size_up(world, f.citizen, f.window, c)
                });
                // (Watch 197: "step out of each blow it shows", of a longsight,
                // which strikes from anywhere: "only the cover helps".)
                format!(" AN EVEN FIGHT as you stand (about {r:.0} of your blows to fell it, {s:.0} of its to fell you): answer each blow it shows, as its showing says how, and it is yours; leave if it goes against you.{said}")
            } else {
                said
            };
            things.push(Thing {
                line,
                why: format!("{why}{said}"),
                pay: super::ladder::prize(e) - cost,
                steps: way.len(),
                key: Some(key),
                way,
                fight: true,
            });
        }
    }
    let leads = super::hunter::board(world, name);
    // A walk to a listener is anyone's. (It was a teller's, three told this
    // visit. Watch 194: the obedient player twenty minutes on `ladder`, "yours
    // to choose", with listeners at double three steps off; the auditor:
    // "rank every listener above scraps", fifteen times.)
    let story_errand = super::ladder::tell_open(world, name, "story");
    for (nth, s) in super::audience::board_within(world, name, super::audience::CARD_STEPS)
        .into_iter()
        .enumerate()
    {
        let key = format!("aud:{}", s.name);
        if s.pay <= 0.0 {
            continue;
        }
        if !s.way.is_empty() && barred(&s.way, false, false) {
            continue;
        }
        let (line, why) = super::audience::card_of(&s);
        let why = if nth == 0 {
            why
        } else {
            why.replacen("The audience board's first: ", AUD_OTHER, 1)
        };
        // The teller's errand for a wanted story, where it is open and the
        // listener is at double: counted with the listener, and said.
        let errand = story_errand.filter(|_| s.state == "double");
        let why = match errand {
            Some(p) => format!("{why} A teller's errand is open to you too: {p:.0} XP, whole, for the first story today that a named creature wanted."),
            None => why,
        };
        things.push(Thing {
            line,
            why,
            // The board's figure is the most it pays; a story is paid by its
            // words. The card counts on the board's figure (Watches 193 to
            // 195: "5 XP in all", TRUE, seven seats; and "plain, once: 2 XP"
            // beside "this pays under two points", of a figure cut by a fifth).
            pay: s.pay + errand.unwrap_or(0.0),
            steps: s.way.len(),
            key: Some(key),
            way: s.way.clone(),
            fight: false,
        });
    }
    if half {
        // (D213, yes: the card sends a name that is whole to an even fight,
        // a board's as an errand's, and says that it is even.)
        for l in leads
            .iter()
            .filter(|l| !l.way.is_empty() && (l.sure || (whole && l.even)))
        {
            let key = format!("hunt:{}", l.kind);
            if barred(&l.way, true, true) {
                continue;
            }
            let (cost, said) = takes(l.room, &l.kind, l.mine);
            let said = if l.sure {
                said
            } else {
                format!(" AN EVEN FIGHT as you stand (about {:.0} of your blows to fell it, {:.0} of its to fell you): answer each blow it shows, as its showing says how, and it is yours; leave if it goes against you.{said}", l.mine, l.its)
            };
            things.push(Thing {
                line: format!("travel {}", l.way[0]),
                why: super::called::an_said(&format!(
                    "The hunting board (`hunt` lists three): {}.{said}",
                    super::hunter::lead_said(l)
                )),
                pay: l.pay - cost,
                steps: l.way.len(),
                key: Some(key),
                way: l.way.clone(),
                fight: true,
            });
        }
    }
    // The fight in the room, as the old rules sized and worded it.
    for (l, y) in out
        .iter()
        .filter(|(l, y)| l.starts_with("attack") && y.contains("(yours") && !is_goal(y))
    {
        let kind = l.strip_prefix("attack").unwrap_or("").trim();
        let lead = leads
            .iter()
            .find(|x| x.way.is_empty() && (kind.is_empty() || x.kind == kind));
        let (cost, said) = lead
            .map(|x| takes(here, &x.kind, x.mine))
            .unwrap_or_default();
        things.push(Thing {
            line: l.clone(),
            why: format!("{y}{said}"),
            pay: lead.map_or(1.0, |x| x.pay) - cost,
            steps: 0,
            key: None,
            way: Vec::new(),
            fight: true,
        });
    }
    // (Watch 192, the obedient player: walked to a mothwing by the board, and
    // on arrival walked to a pigeon, "the blow never offered", four times.) A
    // fight the board sizes the name's own, in the room it stands in, is a
    // thing of the room whether or not the old rules worded it.
    if half {
        for l in leads
            .iter()
            .filter(|l| l.way.is_empty() && (l.sure || (hp >= max * 0.7 && l.even)))
        {
            let line = if super::reading::is_told(&l.kind) {
                format!("story {} \"", l.kind)
            } else {
                format!("attack {}", l.kind)
            };
            if things
                .iter()
                .any(|t| t.steps == 0 && (t.line == line || t.line == "attack"))
            {
                continue;
            }
            let (cost, said) = takes(here, &l.kind, l.mine);
            things.push(Thing {
                line,
                why: super::called::an_said(&format!(
                    "The hunting board (`hunt` lists three): {}.{said}",
                    super::hunter::lead_said(l)
                )),
                pay: l.pay - cost,
                steps: 0,
                key: None,
                way: Vec::new(),
                fight: true,
            });
        }
    }
    // (Watch 192, the auditor: "a eulogy errand (6, listener here) came third,
    // under a 4 XP story and `rest`; a ballad errand fifth".) A teller's errand
    // whose listener stands here is a thing of the room, by what it pays.
    for (l, y) in out
        .iter()
        .filter(|(_, y)| y.starts_with("A teller's errand is open to you: "))
    {
        let pay = y
            .find(" XP, whole")
            .and_then(|at| {
                y[..at]
                    .rsplit(|c: char| !c.is_ascii_digit() && c != '.')
                    .next()
            })
            .and_then(|n| n.parse::<f64>().ok())
            .unwrap_or(2.0);
        things.push(Thing {
            line: l.clone(),
            why: y.clone(),
            pay,
            steps: 0,
            key: None,
            way: Vec::new(),
            fight: false,
        });
    }
    // (Watches 195 and 196, the auditor: "three engrosser kills paid 10.4 and
    // shelved 20.84"; "`reminisce` never offered: typing it got back about 18
    // XP".) A memory an engrosser entered into the minutes, with its hand off
    // the page, is a thing of the card by what it is worth: one line takes it
    // down from the shelf and back into the name's level.
    {
        let mut seen: Vec<u64> = Vec::new();
        for e in super::lately::events(world, super::stacks::TRICK)
            .iter()
            .rev()
        {
            if e.payload["trick"] != "entered" || e.payload["citizen"] != name {
                continue;
            }
            let Some(id) = e.payload["chunk"].as_u64().filter(|id| !seen.contains(id)) else {
                continue;
            };
            seen.push(id);
            let c = foxing_store::EntityId(id);
            if world.store.entity(c).and_then(|x| x.parent) != Some(f.palace)
                || super::stacks::minuted_for(world, c).is_some()
            {
                continue;
            }
            let worth = world
                .store
                .read_field(c, super::CHUNK, "value", world.now())
                .ok()
                .and_then(|x| x.as_f64())
                .unwrap_or(0.0);
            let word = super::called::chunk_word(world, c);
            things.push(Thing {
                line: format!("reminisce {word}"),
                why: format!("An engrosser entered your memory {word} into the minutes, and its hand is off the page now: this takes it down from your shelf and back into your level, worth {worth:.1}."),
                pay: worth,
                steps: 0,
                key: None,
                way: Vec::new(),
                fight: false,
            });
        }
    }
    // (Watch 194, the second-language reader, twice, and live after it: walked
    // eight steps to the Specimen Hall for its sheets, and in the hall the card
    // said "travel out", to a bookworm.) A sheet under glass pays a memory and
    // says how much: the sheet in this room, and the cabinet a door off the
    // hall, are things of the ranking by that pay.
    let sheet_pay = super::memory::sized(world, name, super::letterform::SHEET_XP, true);
    for (l, y) in out.iter().filter(|(l, y)| {
        l == "read sheet"
            || l.starts_with("solve \"")
            || (l.starts_with("travel \"") && y.contains("a cabinet of this archive"))
    }) {
        let way = l
            .strip_prefix("travel ")
            .and_then(|to| super::atlas::room_named(world, to.trim_matches('"')))
            .and_then(|r| super::ladder::way_to(world, name, r))
            .unwrap_or_default();
        if !way.is_empty() && barred(&way, false, false) {
            continue;
        }
        things.push(Thing {
            line: l.clone(),
            why: y.clone(),
            pay: sheet_pay,
            // (A cabinet is a door off the hall: the hall's own thing.)
            steps: 0,
            key: None,
            way,
            fight: false,
        });
    }
    // (Watch 193, three seats: "the card led a 1 XP wisp; `retell` in that room
    // paid a 15 XP errand", "a retelling completed two errands worth 35 XP, and
    // the card never offered it".) A retelling errand, a piece kept, and a named
    // listener in the room that has not heard it: one line, and a thing of the
    // room by what it pays.
    if let Some(prize) = ["retelling", "retelling*3"]
        .iter()
        .find_map(|form| super::ladder::tell_open(world, name, form))
    {
        let pieces = super::repertoire::pieces(world, f.citizen);
        'listeners: for c in combat::creatures_in(world, here) {
            let Some(listener) = super::mind::name(world, c.0) else {
                continue;
            };
            let full = (0..super::repertoire::RETELLINGS_A_DAY).all(|i| {
                super::bard::last_did(world, name, &format!("retelling/{i}:{}", (c.0).0)).is_some()
            });
            if full {
                continue;
            }
            for p in &pieces {
                let heard = p["heard"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|x| x.as_u64() == Some((c.0).0)));
                let Some(piece) = p["name"].as_str().filter(|_| !heard) else {
                    continue;
                };
                things.push(Thing {
                    line: format!("retell {piece} {listener}"),
                    why: format!(
                        "A teller's errand is open to you: retell a piece you keep to a named creature ({prize:.0} XP, whole, once a day, over what the retelling itself pays). {listener} is here and has not heard your piece \u{201c}{piece}\u{201d}: this one line tells it again."
                    ),
                    pay: prize + 2.0,
                    steps: 0,
                    key: None,
                    way: Vec::new(),
                    fight: false,
                });
                break 'listeners;
            }
        }
    }
    // (Watch 196, a skimmer: "4 XP, 8 steps… Fell an erratum", and the way
    // crossed the bog: "no warning. Cost 11 hit points": "put the bog in the
    // card's first line".) A walk of the card's that crosses the bog says so
    // before anything else.
    for t in things.iter_mut().filter(|t| t.way.len() > 1) {
        let seen = rooms_of(&t.way);
        let between = &seen[1..seen.len().saturating_sub(1)];
        let crosses = between
            .iter()
            .any(|r| plain_str(world, *r, ROOM, "key") == Some(super::trail::BOG));
        // (Watch 197, two seats: "Fulwell wants a story… 4 steps off: 3 sighs
        // hunting on the way"; "card warns only of the Bog; met sighs,
        // drowned".) What hunts in a room on the way is said too: it is a
        // fight the name can win (the walk is no card otherwise), and a fight.
        let hunted = (!spared)
            .then(|| {
                between.iter().find_map(|r| {
                    let n = combat::creatures_in(world, *r)
                        .iter()
                        .filter(|c| {
                            combat::is_aggressive(world, c.0) && !super::mind::shaken(world, c.0)
                        })
                        .count();
                    (n > 0).then(|| {
                        (
                            n,
                            plain_str(world, *r, ROOM, "name")
                                .unwrap_or("a room")
                                .to_string(),
                        )
                    })
                })
            })
            .flatten();
        let said = match (crosses, hunted) {
            (true, Some((n, room))) => format!("the way crosses the Bog, which takes a fifth of your hit points from whoever lingers there (walk straight on), and {n} hunt{} in {room} on it, a fight you can win as you stand", if n == 1 { "s" } else { "" }),
            (true, None) => "the way crosses the Bog, which takes a fifth of your hit points from whoever lingers there (walk straight on)".to_string(),
            (false, Some((n, room))) => format!("{n} hunt{} in {room} on the way, a fight you can win as you stand", if n == 1 { "s" } else { "" }),
            (false, None) => String::new(),
        };
        if !said.is_empty() {
            t.why = format!("{DANGER}{said}. {}", t.why);
        }
    }
    let is_held = |t: &Thing| t.key.is_some() && t.key == held;
    // What the old rules still say: the held thing in its own words, and all
    // that is not an errand's, a listener's or a board fight's.
    // (A walk to a room, held, is the old rules' own: the boards have no row
    // for it.)
    let room_held = held.as_deref().is_some_and(|h| h.starts_with("room:"));
    let held_board = held
        .as_deref()
        .is_some_and(|h| h.starts_with("aud:") || h.starts_with("hunt:"));
    let held_old = out
        .iter()
        .find(|(_, y)| {
            held.is_some()
                && (hold_key_of(world, name, &st, now_ms, y) == held
                    || (room_held && y.contains(ROOM_HELD_SAYS))
                    || y.contains("You have set out on this, so the card keeps to it until the "))
        })
        .cloned();
    let is_old_held = |l: &str| held_old.as_ref().is_some_and(|h| h.0 == l);
    // What leads whatever pays: the table's first rows, and a name's very first
    // fight (it holds no memory: "the smallest fight there is"). A word in hand
    // (row 10) is after what the room itself pays (Watch 192, the auditor: "a
    // carry outranked a double listener in the room, three times").
    let first_rows = |l: &str| (tier_of(l) <= 30 && tier_of(l) != 10) || tier_of(l) == 38;
    // (Watch 194, three seats: "something else: the same card", four, eight
    // and nine taps: a first row was first whatever the arrow said.) D211 a
    // holds for these too: a row the name itself has turned from goes last.
    let (safety_back, mut safety): (Lines, Lines) = out
        .iter()
        .filter(|(l, y)| first_rows(l) && !is_goal(y) && !is_old_held(l))
        .cloned()
        .partition(|(l, _)| since(&st["turned"][l.as_str()]));
    let carry: Lines = out
        .iter()
        .filter(|(l, y)| tier_of(l) == 10 && !is_goal(y) && !is_old_held(l))
        .cloned()
        .collect();
    let (mid, last): (Lines, Lines) = out
        .iter()
        .filter(|(l, y)| !first_rows(l) && tier_of(l) != 10 && !is_goal(y) && !is_old_held(l))
        .cloned()
        .partition(|(l, _)| tier_of(l) < 78);
    // (Watches 195 to 197, every seat that pressed the arrow: "read slip", and
    // "read slip" again, of seven cards; slips, lore, slips.) D211 a for every
    // line of the card: what the old rules word goes last, too, when the name
    // itself has turned from it.
    let mut old_back: Lines = Vec::new();
    let mut sift = |v: Lines| -> Lines {
        let (b, k): (Lines, Lines) = v
            .into_iter()
            .partition(|(l, _)| since(&st["turned"][l.as_str()]));
        old_back.extend(b);
        k
    };
    let carry = sift(carry);
    let mid = sift(mid);
    let last = sift(last);
    let (mut back, mut front): (Vec<Thing>, Vec<Thing>) =
        things.into_iter().partition(|t| turned(t) && !is_held(t));
    let by_pay = |a: &Thing, b: &Thing| {
        b.pay
            .partial_cmp(&a.pay)
            .unwrap_or(std::cmp::Ordering::Equal)
    };
    let a_step = |t: &Thing| t.pay / t.steps.max(1) as f64;
    let by_step = |a: &Thing, b: &Thing| {
        a_step(b)
            .partial_cmp(&a_step(a))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.steps.cmp(&b.steps))
    };
    front.sort_by(by_step);
    back.sort_by(by_step);
    let mut here_now: Vec<Thing> = Vec::new();
    let mut held_thing: Option<Thing> = None;
    let mut worth: Vec<Thing> = Vec::new();
    let mut thin: Vec<Thing> = Vec::new();
    let mut looked = 0;
    // What takes as much as it pays, or more, is no card at all (Watch 194: a
    // censor's errand walked to, "paid 3, cost about 18").
    // (Watch 195, the obedient player at level 440, past the hour's count of
    // kills: "about 0 to you, halved twice", five steps, four times; 69 of 77
    // kills paid a point or less.) And what pays under half a point pays
    // nothing: the boards are bare of it (D205 a takes the best the boards
    // HAVE).
    const NOTHING: f64 = 0.5;
    back.retain(|t| t.pay >= NOTHING);
    // (D212 a. Watch 195, three seats; Watch 199, the obedient player: 32 of
    // 35 kills under 2 XP.) Past a name's first levels the card walks it to
    // nothing that pays under two points or under a point a step: where that
    // leaves nothing, the card says when something will pay.
    let floored =
        |t: &Thing| level >= 30.0 && t.steps > 0 && (t.pay < 2.0 || t.pay < t.steps as f64);
    back.retain(|t| !floored(t));
    for t in front {
        if (t.pay < NOTHING || floored(&t)) && !is_held(&t) {
            continue;
        }
        if is_held(&t) && t.steps > 0 {
            if !stops_later(&t.way, t.fight) {
                held_thing = Some(t);
            }
        } else if scrap(t.pay) && !is_held(&t) {
            thin.push(t);
        } else if t.steps == 0 {
            here_now.push(t);
        } else if t.steps < 2 || t.pay >= t.steps as f64 {
            // The walks that could lead are looked at all the way along.
            if looked < 4 {
                if stops_later(&t.way, t.fight) {
                    continue;
                }
                looked += 1;
            }
            worth.push(t);
        } else {
            thin.push(t);
        }
    }
    // A thing taken up and in the room leads what else is in it.
    here_now.sort_by(|a, b| is_held(b).cmp(&is_held(a)).then(by_pay(a, b)));
    let said = |t: Thing| (t.line, t.why);
    // (Watch 193, the obedient player, twice three rounds: Lookout "travel
    // west", the bog "walk on. East is The Lookout".) In a room that takes from
    // whoever stands in it, the way on is the way the name was going: the walk
    // it has taken up, or the best there is; the bog's own door only where the
    // card has no walk.
    // Whether the thing the name has set out on is on the card at all.
    let held_in_hand = held_thing.is_some() || here_now.iter().any(&is_held);
    let mut on = None;
    if let Some(i) = safety
        .iter()
        .position(|(_, y)| y.starts_with("The bog takes whoever lingers here"))
    {
        let t = held_thing
            .take()
            .or_else(|| (!worth.is_empty()).then(|| worth.remove(0)));
        if let Some(t) = t {
            safety.remove(i);
            on = Some((
                t.line,
                format!("The bog takes whoever lingers here: walk on. {}", t.why),
            ));
        }
    }
    // (Watch 193: "8 minutes of rest; the Watch-fire never offered"; a bleed
    // waited out for eight more.) A name under half its hit points, or with a
    // bite that will not close, is shown the Watch-fire where a quiet way to it
    // is short: a body mends four times as fast there, and the fire closes a
    // bite at once.
    let bleeding = combat::bleeding(world, f.citizen);
    let fire = (!half || bleeding)
        .then(|| super::rooms::room_by_key(world, "watch-fire"))
        .flatten()
        .filter(|r| *r != here)
        .and_then(|r| super::ladder::way_to(world, name, r))
        .filter(|w| !w.is_empty() && w.len() <= 8 && !barred(w, false, false) && !stops_later(w, false))
        .filter(|_| !safety.iter().any(|(_, y)| y.contains("Something hunts here")))
        .map(|w| {
            (
                format!("travel {}", w[0]),
                format!(
                    "You have {hp:.0} of {max:.0} hit points{}. The Watch-fire is {} step{} off ({}): a body mends four times as fast there, and the fire closes a bite that will not close.",
                    if bleeding { ", and a bite that is still bleeding" } else { "" },
                    w.len(),
                    if w.len() == 1 { "" } else { "s" },
                    w.iter().map(|x| format!("`travel {x}`")).collect::<Vec<_>>().join(", ")
                ),
            )
        });
    // A walk the old rules word (a room of sheets, a slip's room, a walk to a
    // room taken up) is held to what the ranking's own walks are held to.
    let old_way = |line: &str| -> Option<Vec<String>> {
        let to = line.strip_prefix("travel ")?;
        let to = to.trim_end_matches(" anyway").trim_matches('"');
        if super::rooms::exits_of(world, here).contains_key(to) {
            Some(vec![to.to_string()])
        } else {
            super::atlas::room_named(world, to).and_then(|r| super::ladder::way_to(world, name, r))
        }
    };
    let old_walk_barred = |line: &str| {
        old_way(line).is_some_and(|w| {
            !w.is_empty()
                && (barred(&w, false, false)
                    || stops_later(&w, false)
                    // (Watch 196: "The Ossuary… Look there first: it sizes up
                    // the fight", three times: "only a twofold I couldn't fell".)
                    || rooms_of(&w).last().is_some_and(|r| {
                        combat::creatures_in(world, *r)
                            .iter()
                            .any(|c| super::company::is_twofold(world, c.0))
                    }))
        })
    };
    // (Watch 195, two seats: "rest" became "travel west" under the thumb at
    // the Watch-fire, as hit points passed half; "left the fire and came back
    // twice inside a minute, once 34 seconds short of full".) At the fire, and
    // not yet whole, the card is the fire until a name is: it mends four times
    // as fast there as anywhere.
    let at_fire = plain_str(world, here, ROOM, "key") == Some("watch-fire")
        && hp < max * 0.95
        && !safety
            .iter()
            .any(|(l, y)| l == "rest" || y.contains("Something hunts here"));
    if at_fire {
        safety.insert(
            0,
            (
                "rest".into(),
                format!("You are at the Watch-fire with {hp:.0} of {max:.0} hit points, and a body mends four times as fast here as anywhere: stay until you are whole (this says how long). What the card would walk you to is next, and will keep."),
            ),
        );
    }
    let mut all: Lines = Vec::new();
    all.extend(on);
    match fire {
        Some(fire) => {
            // Before a `rest` where the name stands; after a way out of harm.
            let at = safety
                .iter()
                .position(|(l, _)| l == "rest")
                .unwrap_or(safety.len());
            safety.insert(at, fire);
            all.extend(safety);
        }
        None => all.extend(safety),
    }
    // The held thing, where it is to be done in this room, in the old rules' own
    // words for it (its fight, its telling, a rest before it): first of the room.
    // (Watch 198, the obedient player: arrived on an even errand, the card's
    // first line `attack tipstaff`, in the old rules' words: one of five, "not
    // yours", refused; the next card named the squat one.) Where the ranking
    // has the held thing in this room, its line is the card's: it names the
    // one it sized, and says what it is.
    let held_here = held_old
        .clone()
        .filter(|old| !old.0.starts_with("travel"))
        .filter(|_| !here_now.iter().any(&is_held));
    all.extend(held_here.clone());
    all.extend(here_now.into_iter().map(said));
    all.extend(carry);
    // The held walk: the ranking's, where its way is open; a held walk to a
    // room, which is the old rules' own.
    let held_shown = match (held_thing, held_old) {
        (_, Some(_)) if held_here.is_some() => true,
        (Some(t), Some(old)) => {
            // (Watch 197: "a pigeon… You have set out on this": "crosses the
            // Bog, no MIND THE WAY": the held card's own words had lost it.)
            let danger = t
                .why
                .strip_prefix(DANGER)
                .and_then(|rest| rest.find(". ").map(|at| &t.why[..DANGER.len() + at + 2]))
                .unwrap_or("");
            all.push((t.line.clone(), format!("{danger}{}", old.1)));
            true
        }
        (Some(t), None) => {
            all.push(said(t));
            true
        }
        // (An errand's walk the ranking has no row for is one that would be
        // stopped on its way, or is not the name's as it stands: not walked.)
        // (Watch 194, three seats: "travel west… You have set out on this", and
        // in that room "travel east: Something hunts here", three rounds: a held
        // board walk the ranking had barred was still the card, in the old
        // rules' words.) The old rules' walk for a held thing is no card
        // where its step would be stopped, leads back where the card had the
        // name leave, or into a room that is not the name's as it stands.
        (None, Some(old)) if (room_held || held_board) && !old_walk_barred(&old.0) => {
            all.push(old);
            true
        }
        _ => held_in_hand,
    };
    let held_note = held.is_some() && !held_shown;

    all.extend(worth.into_iter().map(said));
    // (Watch 194, three seats: "walked 7 steps to sheets, then `travel out`",
    // "sheets led 7 to 10 steps", fifteen of the auditor's worse cards.) A walk
    // the old rules word is no card where it would be stopped or ends in a room
    // that would walk the name out; and a walk to a read goes after what the
    // boards pay, small things and all: what is read in this room stays here.
    // (A step to the next room is the room's own: in the Specimen Hall the
    // cabinet a sheet lies in is a door off the hall, and is what the name
    // walked there for.)
    let (mid_walks, mid): (Lines, Lines) = mid
        .into_iter()
        .filter(|(l, _)| !old_walk_barred(l))
        .partition(|(l, _)| old_way(l).is_some_and(|w| w.len() > 1));
    all.extend(mid);
    // A thing that pays little says so only where it LEADS the card: the
    // sentence is about what the card has to put before it (Watch 193, the
    // auditor: "Nothing that pays two points or more is within a walk", FALSE,
    // with errands of 13 to 20 XP open).
    // (By where it stands, not by its line: a small thing by the same door as
    // the errand that led had the errand say "nothing that pays two points".)
    let first_thin = thin
        .first()
        .filter(|_| all.is_empty())
        .map(|t| (t.line.clone(), scrap(t.pay)));
    all.extend(thin.into_iter().map(said));
    all.extend(mid_walks);
    // (D212 a: "when nothing pays, say when something will, and do not walk
    // me".) With nothing that pays on the card, its word is `waiting`, and the
    // reason is said as times; the boards are the cards after it.
    if all.is_empty() && level >= 30.0 {
        let now = world.now().0;
        let clock = |ms: i64| {
            format!(
                "{} ({}m)",
                super::exchange::clock_in(world, ms),
                (ms + 59_999) / 60_000
            )
        };
        let mut when: Vec<String> = Vec::new();
        if let Some((who, at)) = super::audience::board(world, name)
            .iter()
            .filter(|s| s.state != "double")
            .filter_map(|s| s.until.filter(|u| *u > now).map(|u| (s.name.clone(), u)))
            .min_by_key(|x| x.1)
        {
            when.push(format!("{who}'s hour turns at {}", clock(at - now)));
        }
        if let Some(ms) = super::hunter::full_again_in(world, name) {
            when.push(format!(
                "a kill pays in full again at {}: you are past the hour's count, and each pays half till then",
                clock(ms)
            ));
        }
        let done = super::ladder::all()
            .iter()
            .filter(|e| super::ladder::done(world, f.citizen, &super::ladder::key(e)))
            .count();
        if done > 0 {
            when.push(format!(
                "the {done} errand{} you have done today open{} again in {}",
                if done == 1 { "" } else { "s" },
                if done == 1 { "s" } else { "" },
                super::ladder::opens_in(world)
            ));
        }
        let when = if when.is_empty() {
            String::new()
        } else {
            format!(" What turns next: {}.", when.join("; "))
        };
        all.push((
            "waiting".into(),
            format!("Nothing within a walk pays two points, or a point a step, as you stand, and the card walks you to nothing smaller.{when} The boards are a tap each: `hunt`, `audience`, `ladder`."),
        ));
    }
    all.extend(last);
    all.extend(back.into_iter().map(said));
    all.extend(old_back);
    all.extend(safety_back);
    if let (Some((line, small)), Some(first)) = (first_thin, all.first_mut()) {
        if first.0 == line {
            // (Watch 194, the auditor, seven times FALSE: "nothing that pays
            // two points or more", on cards whose own reason said 2 to 5.) What
            // is so: what this pays once what it takes is counted, and what the
            // card had to put before it.
            // (Watch 195, the auditor: "under two points once what it takes is
            // counted", of a story, which takes nothing; "no walk that pays a
            // point a step", beside a censor four points three steps off, which
            // the card had left out for what it takes.)
            let taken = first.1.contains("XP of memory lost");
            first.1.push_str(match (small, taken) {
                (true, true) => " (This pays under two points once what it takes is counted. The card has nothing in this room that is yours as you stand and pays now, and no walk that pays a point a step after what it takes, to put before it: it is small, and says so.)",
                (true, false) => " (This pays under two points. The card has nothing in this room that is yours as you stand and pays now, and no walk that pays a point a step after what it takes, to put before it: it is small, and says so.)",
                (false, _) => " (The card has nothing in this room that is yours as you stand and pays now, and no walk that pays a point a step after what it takes, to put before this.)",
            });
        }
    }
    // (Watch 194, three seats: "keeps to it until the fight is fought", and the
    // next card was another thing with no word of the first.) Where the thing
    // a name set out on is not on the card, the card's first line says so.
    if held_note {
        if let Some(first) = all.first_mut() {
            first.1.push_str(" (What you had set out on is not on the card just now: its way would be stopped, its room is not yours as you stand, or it is gone. The card takes it up again when that changes.)");
        }
    }
    // (Watch 194, three seats: "no card carried WHAT IT TAKES"; a censor's card
    // "paid 3 and cost about 18".) Every card that starts a fight in this room
    // says what the creature takes, whichever rule wrote the card.
    let hunter_here = combat::hunter_in(world, here).map(|h| h.1);
    // (The auditor's one change: "one test for every card: winnable, and pays
    // more than it takes".) Where the card's first word is a blow at what hunts
    // here, and the fight takes more memory than it and its errand pay, the
    // first word is the quiet door, with the sum; the fight is still the next.
    if let (Some(kind), Some(first)) = (hunter_here.as_deref(), all.first()) {
        let aimed = first
            .0
            .strip_prefix("attack")
            .map(|k| k.trim().trim_end_matches("anyway").trim());
        if aimed.is_some_and(|k| k.is_empty() || k == kind) {
            let (cost, said) = takes(here, kind, 4.0);
            let pay = leads
                .iter()
                .find(|l| l.way.is_empty() && l.kind == kind)
                .map_or(0.0, |l| l.pay)
                + errands_here
                    .iter()
                    .find(|e| e.0 == kind)
                    .map_or(0.0, |e| e.1);
            let door = super::rooms::exits_of(world, here)
                .into_iter()
                .find(|(dir, to)| {
                    combat::hunter_in(world, *to).is_none()
                        && !super::tide::flooded(world, *to)
                        && plain_str(world, *to, ROOM, "key") != Some(super::trail::BOG)
                        && super::rooms::first_stop(
                            world,
                            f.citizen,
                            f.window,
                            here,
                            std::slice::from_ref(dir),
                        )
                        .is_none()
                });
            if let (true, Some((dir, to))) = (cost >= 0.5 && cost > pay, door) {
                let mut c = dir.chars();
                let cap = c
                    .next()
                    .map(|x| x.to_uppercase().collect::<String>() + c.as_str())
                    .unwrap_or_default();
                all.insert(
                    0,
                    (
                        format!("travel {dir}"),
                        super::called::an_said(&format!(
                            "Something hunts here, a {kind}: a fight you could win, and one that takes more than it pays (about {cost:.0} XP of memory against about {pay:.0}). {cap} is {}, where nothing hunts just now.{said}",
                            plain_str(world, to, ROOM, "name").unwrap_or("the next room")
                        )),
                    ),
                );
            }
        }
    }
    for (l, y) in all.iter_mut() {
        let Some(kind) = l.strip_prefix("attack") else {
            continue;
        };
        if y.contains("WHAT IT TAKES") || y.contains("ITS TRICK") {
            continue;
        }
        let kind = kind.trim().trim_end_matches("anyway").trim();
        // ("attack narrow tipstaff": the one it names, and its kind.)
        let aimed = (!kind.is_empty())
            .then(|| super::mind::find_here(world, here, kind))
            .flatten();
        let kind = match aimed.and_then(|c| plain_str(world, c, super::CREATURE, "name")) {
            Some(k) => k.to_string(),
            None if kind.is_empty() => hunter_here.clone().unwrap_or_default(),
            None => kind.to_string(),
        };
        // (Watch 195, the auditor: "attack custodian: winnable; NO pay on
        // card"; it paid 1.) And what the blow is for, where the card's reason
        // gave no figure.
        // (What is added goes before a held card's closing words.)
        let mut more = String::new();
        if !y.contains(" to you") && !y.contains(" XP") {
            if let Some(l) = leads.iter().find(|l| l.way.is_empty() && l.kind == kind) {
                // (Watch 196: "It pays about 0 XP to you", and it paid 0.5.)
                more.push_str(&if l.pay < 1.95 {
                    format!(" It pays about {:.1} XP to you.", l.pay)
                } else {
                    format!(" It pays about {:.0} XP to you.", l.pay)
                });
            }
        }
        more.push_str(&takes(here, &kind, 4.0).1);
        // (Watch 197, the auditor: the walk's card said "AN EVEN FIGHT", and in
        // the room the blow's card "says nothing about size".) A blow at what
        // is only even says so, whichever rule wrote the card.
        if !y.contains("EVEN FIGHT") && !y.contains("even fight") {
            let easiest = combat::creatures_in(world, here)
                .into_iter()
                .filter(|c| c.1 == kind && super::mind::name(world, c.0).is_none())
                .filter(|c| !super::hunter::TOLD_AT.contains(&c.1.as_str()))
                // (What the line names, where it names one; else the first of
                // the kind, which is what a blow at the kind strikes.)
                .filter(|c| aimed.map_or(true, |a| a == c.0))
                .take(1)
                .map(|c| {
                    let (r, s) = combat::size_up(world, f.citizen, f.window, c.0);
                    (r - s, r, s, c.0)
                })
                .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
            if let Some((_, r, s, c)) = easiest {
                if !combat::creature_is_mine(world, f.citizen, f.window, c)
                    && combat::creature_is_even(world, f.citizen, f.window, c)
                {
                    more.push_str(&format!(" AN EVEN FIGHT as you stand (about {r:.0} of your blows to fell it, {s:.0} of its to fell you): answer each blow it shows; leave if it goes against you."));
                }
            }
        }
        match y.find("You have set out on this") {
            Some(at) if !more.is_empty() => y.insert_str(at, &format!("{} ", more.trim_start())),
            _ => y.push_str(&more),
        }
    }
    // What the world refused here just now is said on the card's first line,
    // whichever line the ranking put there.
    const REFUSED: &str = " (The world refused `";
    if let Some(note) = out
        .iter()
        .find_map(|(_, y)| y.find(REFUSED).map(|at| y[at..].to_string()))
    {
        for (_, y) in all.iter_mut() {
            if let Some(at) = y.find(REFUSED) {
                y.truncate(at);
            }
        }
        if let Some(first) = all.first_mut() {
            first.1.push_str(&note);
        }
    }
    // (Watch 195, a first-timer: "something else" on `attack bookworm`, and
    // the next card was `attack`, "the same bookworm fight, reworded".) Where
    // one kind stands here to be fought, a blow at it is one line.
    let kinds_here: std::collections::BTreeSet<String> = combat::creatures_in(world, here)
        .into_iter()
        .filter(|c| super::mind::name(world, c.0).is_none())
        .map(|c| c.1)
        .collect();
    let mut seen: Vec<String> = Vec::new();
    let mut struck = false;
    all.retain(|(l, _)| {
        let blow = l == "attack" || l.starts_with("attack ");
        if seen.contains(l) || (blow && struck && kinds_here.len() <= 1) {
            false
        } else {
            struck |= blow;
            seen.push(l.clone());
            true
        }
    });
    all
}

/// D191 a, the rule itself: whether a card stays on the card. (Watch 171, a
/// keyboard that did what the card said: "Lorrin wants a story of yours [from
/// you: double: 3 in all, by its words], 4 steps off", and a listener's walk led
/// while hollows hunted the room. R594 looked only at walks it knew for an
/// errand's or a listener's by three wordings, and a HELD listener's card has a
/// fourth.) A walk is an errand's or a listener's where the card knows it for
/// one OR where its own reason quotes its steps and its pay.
pub(crate) fn walk_stays(line: &str, why: &str, hunts_here: bool) -> bool {
    if !line.starts_with("travel") {
        return true;
    }
    let sized = worth_the_walk(why);
    if !(is_goal(why) || sized.is_some()) {
        return true;
    }
    !hunts_here && sized != Some(false)
}

/// D191 a: whether a walk's reason says it pays at least 1 XP a step. Read from
/// the reason's own figures: the steps ("4 steps"), and the pay (an errand's "N
/// XP, whole"; a listener's "double: A to B", "double: A in all" or "plain,
/// once: A"), the most it says. Nothing where the reason gives no such figures: a
/// walk the card cannot size is left on it.
pub(crate) fn worth_the_walk(why: &str) -> Option<bool> {
    let (steps, pay) = walk_figures(why)?;
    Some(steps < 2.0 || pay >= steps)
}

/// A walk's own figures, read from its reason: its steps and the least it says
/// it pays. Nothing where the reason gives no such figures.
pub(crate) fn walk_figures(why: &str) -> Option<(f64, f64)> {
    let num = |t: &str| {
        t.trim_matches(|c: char| !c.is_ascii_digit() && c != '.')
            .parse::<f64>()
            .ok()
    };
    let before = |marker: &str| {
        why.find(marker)
            .and_then(|i| why[..i].split_whitespace().last())
            .and_then(num)
    };
    let after = |marker: &str| {
        why.find(marker).map(|i| {
            let rest = &why[i + marker.len()..];
            let mut words = rest.split_whitespace();
            // "3 to 12 in all" is read as its least: the rule is "at least a point
            // a step", and the most is by words not yet written (Watch 172, two
            // seats: "3 to 6" at four and six steps, "3 to 9" at seven).
            words.next().and_then(num)
        })?
    };
    let steps = before(" step")?;
    let pay = before(" XP, whole")
        .or_else(|| after("double: "))
        .or_else(|| after("plain, once: "))
        // (Watch 172: "3 steps. ... finding the word is a memory, 2 to you".)
        .or_else(|| after("is a memory, "))?;
    Some((steps, pay))
}

/// How long a line the world refused, or a read it has just answered, is kept off
/// the card in the room it was sent in.
const TRIED_MS: i64 = 180_000;
/// A `where` that has been answered says the same from the next room: ten minutes.
const WHERE_MS: i64 = 600_000;

/// A card's line as it is compared with a line sent: lower case, no quotes.
fn card_key(line: &str) -> String {
    line.to_lowercase()
        .replace('"', "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// A read: its answer is on the page once it is sent, and sending it again says
/// the same.
const ANSWERED: &[&str] = &[
    "where", "read", "lore", "slips", "wants", "help", "map", "ladder", "waiting", "time",
    "messages", "board", "recipes", "satchel",
];

/// What the card would keep to if the name took `why`'s line up: a listener, a
/// fight of the hunting board's, an errand; nothing for any other line, or for
/// one set down in the last while.
fn hold_key_of(world: &World, name: &str, st: &Value, t: i64, why: &str) -> Option<String> {
    let until = st["heldoff"].clone();
    let off = move |k: &str| until[k].as_i64().is_some_and(|u| u > t);
    let key = if let Some(n) = aud_of(why) {
        Some(format!("aud:{n}"))
    } else if let Some(k) = hunt_of(why) {
        Some(format!("hunt:{k}"))
    } else if why.contains("What level ") {
        // The errand the reason names; the ladder's pick only where it names none.
        super::ladder::key_in(world, why)
            .or_else(|| super::ladder::pick(world, name, None, &off).map(super::ladder::key))
    } else {
        None
    };
    key.filter(|k| !off(k))
}

/// A line as the card and a hand would both write it.
fn same_line(a: &str, b: &str) -> bool {
    let norm = |x: &str| {
        x.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    };
    let (a, b) = (norm(a), norm(b));
    // (Watch 179, three phones: the card said `attack`, the dock's button sent
    // `attack hollow`, and that was "another line": the card's blow went to the
    // back for twenty minutes and `retreat` led a fight being won.) A blow at a
    // thing by name is the card's bare blow, and the other way about.
    let blow = |x: &str, y: &str| x == "attack" && y.starts_with("attack ");
    !a.is_empty()
        && (a == b || (b.ends_with('"') && a.starts_with(&b)) || blow(&a, &b) || blow(&b, &a))
}

/// Every line sent, as it is answered or refused (the gate calls this for each).
/// (Watch 164, the clarity hunt, its first theme on three seats: `attack` at 8 hp
/// refused three times and the card unchanged; `where Pettifer`, "you remember no
/// way there", again and again; `where "The Ossuary"` five presses running; a
/// `solve` after "the slip will not hear you again for 9m".) What the world has
/// refused, and a read it has answered, is remembered for the room, and THE LAST
/// RULE keeps it off the card for three minutes.
pub fn sent(world: &mut World, name: &str, line: &str, refused: Option<&str>) {
    if !combat::heavy_rolls() {
        return;
    }
    let Some(f) = find_citizen(world, name) else {
        return;
    };
    let verb = line.split_whitespace().next().unwrap_or("").to_lowercase();
    // (Watch 180, all four seats: "midnight reopened errands without saying so".)
    // The day that turns while a name is in the world is said, once.
    {
        let today = super::ladder::day(world);
        let mut st = state(world, name);
        let seen = st["day_seen"].as_f64();
        if seen != Some(today) {
            st["day_seen"] = json!(today);
            let _ = write(world, name, st);
            if seen.is_some_and(|d| d < today) {
                combat::narrate(
                    world,
                    name,
                    "(Midnight UTC has struck: every errand of the ladder is open again, and twelve new slips are pinned. `ladder` lists what is open to you.)",
                );
            }
        }
    }
    // D193 a (David, 12-26): the card holds only what the name pressed or sent,
    // and shows the rest once. The card's own line, sent: what it was for is
    // taken up (a listener, a board fight, an errand). Another line sent, and no
    // read: the thing shown and not taken goes to the back of the card for its
    // twenty minutes, as `next another` would send it.
    if refused.is_none()
        && !UNSENT.with(|u| u.get())
        && !matches!(verb.as_str(), "next" | "tutorial")
    {
        let mut st = state(world, name);
        let t = world.now().0;
        let shown = st["idea_last"].as_str().unwrap_or("").to_string();
        let mut key = st["idea_key"].as_str().map(str::to_string);
        // The card's way out of a room that hunts, taken: that room is one no
        // walk of the card's leads back into for a while (see `ranked`).
        if !shown.is_empty() && same_line(line, &shown) {
            if let Some(r) = st["idea_flee"].as_str().map(str::to_string) {
                st["bit"] = json!({"room": r, "at": t});
                st["idea_flee"] = Value::Null;
                let _ = write(world, name, st.clone());
            }
        }
        // A thing put by, shown all the same and now taken up, is put by no more.
        if key.is_none() && !shown.is_empty() && same_line(line, &shown) {
            if let Some(k) = st["idea_put_by"].as_str().map(str::to_string) {
                for map in ["heldoff", "untaken"] {
                    if let Some(m) = st[map].as_object_mut() {
                        m.remove(&k);
                    }
                }
                st["idea_put_by"] = Value::Null;
                key = Some(k);
            }
        }
        if let (Some(k), false) = (key, shown.is_empty()) {
            let off = st["heldoff"][k.as_str()].as_i64().is_some_and(|u| u > t);
            if same_line(line, &shown) {
                // (Watch 184, a teller on a phone: walked four steps on the card
                // for Fulwell, and on arrival "travel gate… What level 250 is
                // for", eight steps: an errand held and waiting had the card back
                // the moment it could.) The card's line for another thing, sent,
                // is that thing taken up: what was held before is let go.
                let other = st["held"]["key"].as_str().is_some_and(|h| h != k);
                // (Watch 190, a keyboard: "You have set out on this": "I had
                // only rested". A rest the card asked for before an errand's
                // walk takes up no errand.)
                // D208 a (David, 01-01: "d208:a"): what stands in the room goes
                // first, and the errand the name had set out on "is still held
                // and is the card again when that is done". A thing done where
                // the name stands takes up no hold over one already kept; a
                // walk taken up in its place does.
                if (st["held"].is_null() || (other && verb == "travel")) && !off && verb != "rest" {
                    st["held"] = json!({"key": k, "at": t});
                    // The way is worked once, here, and kept.
                    if let (Some(r), Some((to, w))) = (
                        super::rooms::room_of(world, f.citizen),
                        held_way(world, name, &f, &k),
                    ) {
                        if !w.is_empty() {
                            let next = super::rooms::exits_of(world, r).get(&w[0]).copied();
                            st["held"]["path"] = json!({"at": r.0, "to": to.0, "next": next.map(|x| x.0), "steps": w});
                        }
                    }
                    st["idea_key"] = Value::Null;
                    let _ = write(world, name, st);
                }
            } else if st["held"].is_null()
                // (And no move of a fight sets the fight's own card down.)
                && combat::engaged_with(world, f.citizen).is_none()
                && !(matches!(verb.as_str(), "attack" | "step" | "retreat")
                    && matches!(
                        shown.split_whitespace().next().unwrap_or(""),
                        "attack" | "step" | "retreat"
                    ))
                && !crate::gate::READ_VERBS.contains(&verb.as_str())
                && !combat::READS.contains(&verb.as_str())
                && !ANSWERED.contains(&verb.as_str())
            {
                st["passed"][shown.as_str()] = json!(t);
                st["downed"][shown.as_str()] = json!(t);
                // (Watch 178: "untaken errands (drowned, newtling) followed me
                // across rooms": the line is another in every room, and the thing
                // is the same.) The thing is set down with its line.
                st["heldoff"][k.as_str()] = json!(t + PASSED_MS);
                // (And it is known as a thing shown and not taken, which comes
                // back when the card has nothing better: see `put_by_back`.)
                st["untaken"][k.as_str()] = json!({"at": t, "line": shown});
                st["idea_key"] = Value::Null;
                let _ = write(world, name, st);
            }
        } else if !shown.is_empty()
            && same_line(line, &shown)
            // (Watch 180, a keyboard that did only what the card said, its whole
            // log: `study folio`, `lore`, `tell <a name>` and a road's reads sent as
            // asked, and the card unchanged for up to 2m 20s: only a read was let
            // go.) Whatever the card asked for and got goes to the back, but a move
            // of a fight, a walk and a telling, which are sent again.
            && !matches!(
                verb.as_str(),
                "attack" | "step" | "retreat" | "travel" | "story" | "stance"
            )
            && !shown.trim_end().ends_with('"')
        {
            // (Watch 178, a name that played by the card alone: "slips" stayed
            // after it was done twice, "read water (Offered once a room.)" after
            // it was read, "rest" after resting: "a card whose line is a read
            // must move on once sent".) A read the card asked for, and got, goes
            // to the back as a line turned from does.
            st["passed"][shown.as_str()] = json!(t);
            let _ = write(world, name, st);
        }
    }
    // (Watch 172: a name walked to a room of its own choosing, by name, and the
    // card still held the walk it had taken up: "it wants me back".) A walk sent to
    // another room by its name sets a held walk down.
    // (Watch 182, a keyboard: "`travel north` (errand) then `travel south` (flee),
    // back and forth", into a censor that strikes from anywhere: whole, the room
    // sized "yours" and the errand walked in; struck on arrival it was "not yours
    // as you stand" and the card walked out; mended, in again.) A name that
    // leaves a hunted room hurt has that room's errands put by for five minutes.
    // (Watch 186, a phone: a fight retreated from at more than seven tenths, and
    // in the next two rooms "travel west… an engrosser… keeps to it until the
    // fight is fought": "the card sends me straight back in".) A retreat that
    // left the room says the same as leaving it hurt, whatever is left of the name.
    let fled = verb == "retreat" && combat::engaged_with(world, f.citizen).is_none();
    if (verb == "travel" || fled) && refused.is_none() {
        let hurt = fled || combat::hp(world, f.citizen) < combat::max_hp(world, f.citizen) * 0.7;
        let from = world.came_from(name).filter(|from| {
            Some(*from) != super::rooms::room_of(world, f.citizen)
                && combat::hunter_in(world, *from).is_some()
        });
        // (Watch 195, the auditor: "the card sends me back to the hourhand I
        // had just fled": the room a walk is not led back into was noted only
        // where the CARD had the name leave.) A fight fled by the name's own
        // hand is the same room to the card, for the same ten minutes.
        if let (true, Some(room)) = (
            fled,
            from.and_then(|r| plain_str(world, r, ROOM, "name").map(str::to_string)),
        ) {
            let mut st = state(world, name);
            st["bit"] = json!({"room": room, "at": world.now().0});
            let _ = write(world, name, st);
        }
        // (Watch 185, a phone: a held fight's way ran through a room under water;
        // there the card said "travel north: YOU ARE UNDER WATER", and back north
        // "travel south… keeps to it until the fight is fought": five taps, two
        // laps and a half.) What was held when a name walks out of the water is
        // put by for five minutes: its way is under the tide.
        if let Some(wet) = world.came_from(name).filter(|from| {
            Some(*from) != super::rooms::room_of(world, f.citizen)
                && super::tide::flooded(world, *from)
        }) {
            let _ = wet;
            let mut st = state(world, name);
            if let Some(k) = st["held"]["key"].as_str().map(str::to_string) {
                st["heldoff"][k.as_str()] = json!(world.now().0 + FLED_MS);
                st["held"] = Value::Null;
                let _ = write(world, name, st);
            }
        }
        if let (true, Some(from)) = (hurt, from) {
            let mut st = state(world, name);
            let t = world.now().0;
            let mut changed = false;
            let from_key = plain_str(world, from, ROOM, "key")
                .unwrap_or("")
                .to_string();
            for k in errands_at(&from_key) {
                st["heldoff"][k.as_str()] = json!(t + FLED_MS);
                if st["held"]["key"].as_str() == Some(k.as_str()) {
                    st["held"] = Value::Null;
                }
                changed = true;
            }
            if changed {
                let _ = write(world, name, st);
            }
        }
    }
    // (Watch 182, a keyboard: "did what it said (tell Pncurlewzq a word; They
    // hear you.) card STILL tell Pncurlewzq".) The word a lead asked for, sent, is
    // the lead answered: it steps behind at once.
    if matches!(verb.as_str(), "tell" | "flyting") && refused.is_none() {
        let mut st = state(world, name);
        let answered = line
            .split_whitespace()
            .nth(1)
            .zip(st["lead"]["line"].as_str())
            .is_some_and(|(to, who)| to.eq_ignore_ascii_case(who));
        if answered && st["lead"]["answered"] != json!(true) {
            st["lead"]["sent"] = json!(st["lead"]["sent"].as_u64().unwrap_or(0).max(2));
            // (Watch 183: "tell Pnverify repeated after I did it, no arrow": a
            // lead that had stepped behind was still the card where nothing else
            // was.) Answered, it is off the card for its half hour.
            st["lead"]["answered"] = json!(true);
            let _ = write(world, name, st);
        }
    }
    if verb == "travel" && refused.is_none() {
        if let Some(to) = line
            .split_once('"')
            .and_then(|(_, r)| r.split_once('"'))
            .map(|(r, _)| r.to_string())
        {
            let mut st = state(world, name);
            let held = st["held"]["key"].as_str().unwrap_or("").to_string();
            if held
                .strip_prefix("room:")
                .is_some_and(|r| !r.eq_ignore_ascii_case(&to))
            {
                st["heldoff"][held.as_str()] = json!(world.now().0 + PASSED_MS);
                st["held"] = Value::Null;
                let _ = write(world, name, st);
            } else if held.is_empty() {
                // A walk the name sent by a room's name and was stopped short on
                // is held to its door: the card's next line is the rest of it.
                let stands = super::rooms::room_of(world, f.citizen)
                    .and_then(|r| plain_str(world, r, ROOM, "name"))
                    .is_some_and(|n| n.eq_ignore_ascii_case(&to));
                let key = format!("room:{to}");
                let off = st["heldoff"][key.as_str()]
                    .as_i64()
                    .is_some_and(|u| u > world.now().0);
                if !stands && !off && !to.is_empty() {
                    st["held"] = json!({"key": key, "at": world.now().0, "why": format!("The walk to {to} that you set out on.")});
                    let _ = write(world, name, st);
                } else if stands {
                    // (Watch 180, three seats: "walked 3 steps for a proofreader;
                    // the arrival card said `travel south`"; "for Fulwell's story:
                    // on arrival, `travel over`".) A walk by a room's name that
                    // came the whole way in one line was never held, so nothing
                    // said it had arrived, and an errand elsewhere took the card.
                    // It has arrived: what the room offers leads.
                    if let Some(room) = super::rooms::room_of(world, f.citizen)
                        .and_then(|r| plain_str(world, r, ROOM, "name"))
                        .map(str::to_string)
                    {
                        st["arrived"] = json!({"room": room, "at": world.now().0});
                        let _ = write(world, name, st);
                    }
                }
            }
        }
    }
    if refused.is_none() && !ANSWERED.contains(&verb.as_str()) {
        return;
    }
    let room = super::rooms::room_of(world, f.citizen)
        .and_then(|r| plain_str(world, r, ROOM, "name"))
        .unwrap_or("")
        .to_string();
    let t = world.now().0;
    let mut st = state(world, name);
    let mut tried = st["tried"].as_object().cloned().unwrap_or_default();
    tried.retain(|_, v| v["at"].as_i64().is_some_and(|a| t - a < WHERE_MS));
    let key = card_key(line);
    let n = tried.get(&key).and_then(|v| v["n"].as_u64()).unwrap_or(0) + 1;
    let why = refused
        .map(|e| {
            e.split(". ")
                .next()
                .unwrap_or(e)
                .trim_end_matches('.')
                .to_string()
        })
        .unwrap_or_default();
    tried.insert(
        key,
        json!({"at": t, "room": room, "n": n, "refused": refused.is_some(), "why": why}),
    );
    while tried.len() > 12 {
        let oldest = tried
            .iter()
            .min_by_key(|(_, v)| v["at"].as_i64().unwrap_or(0))
            .map(|(k, _)| k.clone());
        match oldest {
            Some(k) => tried.remove(&k),
            None => break,
        };
    }
    st["tried"] = Value::Object(tried);
    let _ = write(world, name, st);
}

/// THE LAST RULE, over every card whatever made it (Watch 164: 671 unclear lines,
/// and the first three themes were the card's: a line the world refuses, kept; a
/// room called safe; a walk into what the reason did not name).
/// 1. A line the world has just refused in this room, or a read it has just
///    answered, is not on the card; the first card says what was set aside.
/// 2. `rest` is not offered under water, and bleeding it says that nothing mends.
/// 3. A one-door walk says what waits behind the door where its reason does not:
///    water, what hunts, a door that asks a word.
fn last_rules(world: &World, name: &str, mut out: Vec<(String, String)>) -> Vec<(String, String)> {
    if !combat::heavy_rolls() {
        return out;
    }
    let Some(f) = find_citizen(world, name) else {
        return out;
    };
    let here = super::rooms::room_of(world, f.citizen);
    let room = here
        .and_then(|r| plain_str(world, r, ROOM, "name"))
        .unwrap_or("")
        .to_string();
    let t = world.now().0;
    let st = state(world, name);
    let engaged = combat::engaged_with(world, f.citizen).is_some();
    let mut aside: Option<(String, String)> = None;
    if let Some(tried) = st["tried"].as_object() {
        out.retain(|(l, _)| {
            let key = card_key(l);
            let open = l.trim_end().ends_with('"') && l.matches('"').count() % 2 == 1;
            // (Watch 165, the duelist, her worst: a bare `attack` refused before a
            // fight set `attack` aside for the whole of it, and the card said only
            // `retreat`.) A fight's own moves are never set aside in a fight.
            if engaged
                && matches!(
                    key.split(' ').next().unwrap_or(""),
                    "attack" | "step" | "retreat"
                )
            {
                return true;
            }
            // (Watch 165: `where Pettifer`, answered "no way there", led six times
            // more, each from another room.)
            let wide = key.starts_with("where ");
            let hit = tried.iter().find(|(k, v)| {
                v["at"]
                    .as_i64()
                    .is_some_and(|a| t - a < if wide { WHERE_MS } else { TRIED_MS })
                    && (wide || v["room"] == json!(room))
                    && if open {
                        // A line still to be written is set aside at the second refusal.
                        v["refused"] == true && k.starts_with(&key) && v["n"].as_u64() >= Some(2)
                    } else {
                        **k == key && (v["refused"] == true || !engaged)
                    }
            });
            match hit {
                Some((_, v)) => {
                    if v["refused"] == true && aside.is_none() {
                        aside = Some((l.clone(), v["why"].as_str().unwrap_or("").to_string()));
                    }
                    false
                }
                None => true,
            }
        });
    }
    if let (Some((l, why)), Some(first)) = (aside, out.first_mut()) {
        first.1 = format!(
            "{} (The world refused `{}` here just now{}; the card has set it aside for three minutes.)",
            first.1,
            l.trim_end_matches('"').trim(),
            if why.is_empty() { String::new() } else { format!(": \"{why}\"") }
        );
    }
    // (Watches 167 and 168, five seats: at 1 to 4 hit points among hunters the card
    // said "read tube"; a hunter on the name and the card said `travel`, which a
    // fight refuses; between two hunting sighs, `deeds`.) In a fight no walk is on
    // the card; and where something has seen the name, or hunts the room and the
    // name is hurt, the card is the fight or the way out and nothing else.
    if engaged {
        out.retain(|(l, _)| !l.starts_with("travel"));
    } else {
        // (Watch 169, two seats: "Something here has seen you and strikes within
        // seconds" in a room a name had dug, and beside "not you yet: a new name
        // is left alone".) Seen, and not in its first hour, and a hunter here.
        // (Watch 173: "Something here has seen you and strikes within seconds"
        // beside "not you while you stand here... its leave holds".)
        let seen = combat::hunted(world, f.citizen)
            && !combat::sheltered(world, f.citizen)
            && !combat::spared(world, f.citizen)
            && here.is_some_and(|r| combat::hunter_in(world, r).is_some());
        let hunts_here = here.is_some_and(|r| combat::hunter_in(world, r).is_some())
            && !combat::sheltered(world, f.citizen);
        let hurt_now = combat::hp(world, f.citizen) < combat::max_hp(world, f.citizen) * 0.5;
        // (Watch 172, a phone, four times: "tell <another name> …" led the card in
        // the Cistern with drowned standing by.) Where a hunting kind stands, a
        // word to another name is not the card's line, spared or not.
        if here.is_some_and(|r| combat::hunter_in(world, r).is_some()) {
            out.retain(|(_, y)| !y.contains(LEAD_SAYS));
        }
        if seen || (hunts_here && hurt_now) {
            out.retain(|(l, _)| {
                matches!(
                    l.split(' ').next().unwrap_or(""),
                    "attack" | "retreat" | "travel" | "step" | "look" | "story" | "tell"
                )
            });
            if seen && !out.iter().any(|(l, _)| l == "retreat") {
                // (Watch 174: "`retreat` at full health on most hunter arrivals,
                // though `travel` by a named door was open".) The door the name
                // chooses stands before the door the dice choose.
                // (Watch 175, again: `retreat` first "at full strength, in a
                // winnable errand fight": the fight's line stood third.) A fight
                // the card offers here is said before the way out.
                if let Some(i) = out.iter().position(|(l, _)| l.starts_with("attack")) {
                    let a = out.remove(i);
                    out.insert(0, a);
                }
                let at = out
                    .iter()
                    .take_while(|(l, y)| {
                        l.starts_with("attack") || y.starts_with("Something hunts here")
                    })
                    .count();
                out.insert(
                    at.min(2),
                    (
                        "retreat".to_string(),
                        // (Watch 195, the auditor: "for no blow", and "the parting
                        // blow took 7": it had struck by the time she left.)
                        "Something here has seen you and strikes within seconds. This leaves by a door you do not choose: for no blow if you go before it lands; once it has struck, leaving costs its parting blow.".to_string(),
                    ),
                );
            }
        }
    }
    // D191 a (David, 12-23: "d191:a"; Watches 165 to 170, seven seats: the card
    // held a level-50 errand at level 200 and led with listeners worth 3 XP four to
    // seven steps off, "even facing hunters"). The table's order stands (D159 a);
    // the card takes up a walk to an errand or a listener only where it pays the
    // name at least 1 XP a step, and none while something hunts the room stood in.
    {
        let hunts_here = here.is_some_and(|r| combat::hunter_in(world, r).is_some())
            && !combat::sheltered(world, f.citizen);
        // D205 a (David, 12-29: "d205:a"; Watches 182 to 186: with its near
        // things done a name's card was `slips` and `lore`, or a list, "while
        // Hobart stood 2 steps off at double" and errands were open across the
        // map). The walks the rule above sets aside for their pay are kept by, and
        // where nothing is left on the card but housekeeping and lists, the best
        // of them (the most a step) is offered whatever it pays a step, with its
        // figures said. D191 a holds wherever anything else is on the card.
        let mut thin: Vec<(f64, String, String)> = Vec::new();
        if !hunts_here {
            for (l, y) in out.iter().filter(|(l, y)| !walk_stays(l, y, false)) {
                // (Watch 190, a keyboard: "Nothing nearer is on the card", of a
                // walk to a sheet that paid 1, with a bookworm two steps off
                // that paid 6.) A sheet's walk is not the best walk there is.
                if y.contains(" is under glass in ") {
                    continue;
                }
                if let Some((steps, pay)) = walk_figures(y) {
                    thin.push((pay / steps.max(1.0), l.clone(), y.clone()));
                }
            }
        }
        // (Watch 188, the obedient player, twice: the card's own last walk taken
        // up, "travel out… keeps to it until the errand is paid", nine steps; two
        // steps on, in the Specimen Hall, "travel Case Room" for a 1 XP sheet:
        // "9-step errand became 8 and was dropped again".) A walk the name has
        // set out on is not set aside for its pay on the way: D191 a is about
        // what the card takes up, and this was taken up.
        let set_out = |y: &str| {
            y.ends_with(super::ladder::HELD_SAYS)
                || y.ends_with(AUD_HELD_SAYS)
                || y.ends_with(HUNT_HELD_SAYS)
        };
        out.retain(|(l, y)| walk_stays(l, y, hunts_here) || (!hunts_here && set_out(y)));
        if out.iter().all(|(l, y)| housekeeping(l, y)) {
            thin.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
            // (D212 a: past a name's first levels the card walks it to nothing
            // that pays under a point a step; the ranking says `waiting`.)
            let first_levels = super::memory::level(world, f.window) < 30.0;
            if let Some((_, l, y)) = thin.into_iter().next().filter(|_| first_levels) {
                let fig = walk_figures(&y)
                    .map(|(steps, pay)| {
                        format!(
                            " (Nothing nearer is on the card, so it offers this for all that it pays under a point a step: {steps:.0} steps for about {} XP.)",
                            if (pay - pay.round()).abs() < 0.05 {
                                format!("{pay:.0}")
                            } else {
                                format!("{pay:.1}")
                            }
                        )
                    })
                    .unwrap_or_default();
                out.insert(0, (l, format!("{y}{fig}")));
            } else if !hunts_here && first_levels {
                // (Watch 189, a teller: "travel The Specimen Hall, 6 steps…
                // sheets", with ten listeners at double: none of them was a walk
                // the card had made, so none was there to be brought back.)
                if let Some(best) = boards_best(world, name, &st) {
                    if !out.iter().any(|(l, _)| *l == best.0) {
                        out.insert(0, best);
                    }
                }
            }
        }
        // (Watch 174, three seats: the walk to the Mudroom to dig a room, led with
        // `anyway` through "28 to 36 in all, of the 38 you have", and offered at 13
        // hit points with a hollow hunting.) A room to dig is no errand to bleed for:
        // not through what hunts on the way, and not from a room that hunts.
        out.retain(|(l, y)| {
            !(y.contains("You keep no room") && (hunts_here || l.ends_with("anyway")))
        });
    }
    let under = super::tide::under(world, f.citizen);
    let bleeding = super::plain_num(world, f.citizen, super::BODY, "bleed_until")
        .map(|u| u as i64 - t)
        .filter(|left| *left > 0);
    if under {
        out.retain(|(l, _)| l != "rest");
        // (Watch 165, the duelist under water: the card's first line was a walk of
        // seven steps to dig a room, the water in its last words.) Under water and
        // out of a fight the card's first line is a door out of it.
        if let (false, Some(r)) = (engaged, here) {
            let mut dry: Vec<(bool, String, String)> = super::rooms::exits_of(world, r)
                .into_iter()
                .filter(|(_, to)| !super::tide::flooded(world, *to))
                .map(|(via, to)| {
                    (
                        combat::hunter_in(world, to).is_some(),
                        via,
                        plain_str(world, to, ROOM, "name")
                            .unwrap_or("?")
                            .to_string(),
                    )
                })
                .collect();
            dry.sort();
            // (Watch 169, the gate, drowning at 13 of 40: a walk of eight steps to
            // dig, "with the water warning after".) Where no door beside the name
            // is dry, the water is the first thing the first card says.
            if dry.is_empty() {
                if let Some(first) = out.first_mut() {
                    first.1 = format!("YOU ARE UNDER WATER, and so is every room beside this one: it takes hit points every ten seconds. Walk for the nearest dry room (`look` and `map` say which). {}", first.1);
                }
            }
            if let Some((hunted, via, to)) = dry.into_iter().next() {
                let line = format!("travel {via}");
                out.retain(|(l, _)| *l != line);
                out.insert(
                    0,
                    (
                        line,
                        format!(
                            "YOU ARE UNDER WATER: after thirty seconds it takes hit points, more each minute, and nothing mends in it. This door leads out of the water, to {to}{}.",
                            if hunted { ", where something hunts" } else { "" }
                        ),
                    ),
                );
            }
        }
        // (Watch 164, a phone: landed under water beside a hunter, and the card
        // said `attack` and nothing of the water.)
        if let Some(first) = out.first_mut() {
            if !first.1.to_lowercase().contains("water") {
                first.1.push_str(" YOU ARE UNDER WATER: after thirty seconds it takes hit points, more each minute, and nothing mends in it; a door out is the cure (`look` lists them).");
            }
        }
    } else if let Some(left) = bleeding {
        for (l, y) in out.iter_mut().filter(|(l, _)| l == "rest") {
            let _ = l;
            *y = format!(
                "You are bleeding: nothing mends for {} more, here or anywhere, unless a bandage closes it. `rest` says where you stand; the wait is the cure.",
                combat::human(left)
            );
        }
    }
    if let Some(r) = here {
        let exits = super::rooms::exits_of(world, r);
        for (l, y) in out.iter_mut() {
            let Some(exit) = l.strip_prefix("travel ") else {
                continue;
            };
            let Some(to) = exits.get(exit.trim_end_matches(" anyway")).copied() else {
                continue;
            };
            let low = y.to_lowercase();
            let mut more = String::new();
            if super::tide::flooded(world, to) && !low.contains("water") {
                more.push_str(" It is UNDER WATER there now: after thirty seconds the water takes hit points, and nothing mends in it.");
            }
            if !low.contains("hunt") {
                if let Some(h) = combat::hunter_in(world, to) {
                    // (Watch 190, a keyboard: "Something HUNTS there (a sigh)":
                    // "there" was read as the end of a walk, and it is the next
                    // room.) The room is named.
                    more.push_str(&format!(
                        " Something HUNTS in {} (a {}): it strikes whoever stays.",
                        plain_str(world, to, ROOM, "name").unwrap_or("the next room"),
                        h.1
                    ));
                }
            }
            if super::ladder::ward_bars(world, name, to) && !low.contains("word") {
                more.push_str(" Its door asks a word.");
            }
            y.push_str(&more);
        }
    }
    out
}

/// The card's words are read from the store, past the reply's filling: fill them here.
fn filled(mut out: Vec<(String, String)>) -> Vec<(String, String)> {
    for (line, why) in out.iter_mut() {
        if let std::borrow::Cow::Owned(l) = super::facts::fill(line) {
            *line = l;
        }
        if let std::borrow::Cow::Owned(w) = super::facts::fill(why) {
            *why = w;
        }
        // (Watches 154 and 155, cards: "Fell a erratum", "a hourhand", "a usher".)
        let said = super::called::an_said(why);
        if said != *why {
            *why = said;
        }
    }
    out
}

/// The same, with how many of the first of them are about the room the name stands in
/// (a fight, a traveler, a creature that wants a story, a sheet, a slip, a riddle).
fn ideas_here(world: &World, name: &str) -> (Vec<(String, String)>, usize) {
    let mut out: Vec<(String, String)> = Vec::new();
    TIERS.with(|c| c.borrow_mut().clear());
    let mut here_n = 0usize;
    let mut fight_at: Option<usize> = None;
    let mut fight_easy = false;
    let Some(f) = find_citizen(world, name) else {
        return (out, 0);
    };
    let st = state(world, name);
    let done = done_paths(&st);
    let level = super::memory::level(world, f.window);
    let (hp, max) = (
        combat::hp(world, f.citizen),
        combat::max_hp(world, f.citizen),
    );
    // Said as every other line says them: rounded up (Watch 172: "you have 5"
    // and "hurt (4 of 33)" in one reply).
    let hp_up = hp.ceil();
    // (Watch 55: at 7 of 33 in a fight the card said to rest, which a fight forbids.)
    let hurt = hp < max * 0.7 && combat::engaged_with(world, f.citizen).is_none();
    let passing = super::is_passing(world, f.citizen);
    let room = super::rooms::room_of(world, f.citizen);
    // Watch 48 (the gate): "from where you stand" was a fixed list whatever the room.
    // What is in this room comes first: a fight, a riddle, a traveler, a sheet, a slip.
    // R369: in the Reading Rooms the card's line is the telling, with the fights
    // this name remembers, and not `attack`.
    let told = super::reading::told_idea(world, &f);
    if let Some((line, why, true)) = told.clone() {
        out.push((
            line,
            format!("You are in a fight. {why} `retreat` leaves the room by a door you do not choose, for one parting blow where it can reach you."),
        ));
    } else if let Some(s) = combat::sized_up_fight(world, f.citizen, f.window) {
        out.push((
            "attack".into(),
            format!(
                "You are in a fight. {s}. `retreat` leaves the room by a door you do not choose, for one parting blow where it can reach you.{}{}",
                // (Watch 62: `attack`, "a coin would call it", at 6 of 41.)
                match combat::engaged_with(world, f.citizen)
                    .and_then(|c| super::plain_num(world, c, super::CREATURE, "attack"))
                {
                    Some(a) if hp <= a + 2.0 => format!(" Its next blow ({a:.0} to {:.0}) could fell you at {:.0}, and a retreat costs that same one blow; a swing avoids it only if the swing fells the creature.", a + 2.0, hp.ceil()),
                    _ => String::new(),
                },
                // (And three testers in two Watches lost a third of a fight to
                // their own asking.)
                if combat::through_the_gate(world, name) {
                    " (In a fight every move is answered by one of its own; a read, this `next` among them, is free.)"
                } else {
                    ""
                }
            ),
        ));
    }
    if let Some((line, why, false)) = told {
        out.push((line, why));
        here_n += 1;
    }
    // (Back within the last quarter hour, and `waiting` not read since.)
    if let Some(at) = st["returned_at"].as_i64().filter(|at| {
        world.now().0 - at < 15 * 60_000
            && st["did"]["waiting"].as_i64().map_or(true, |d| d < *at)
            && combat::engaged_with(world, f.citizen).is_none()
    }) {
        let _ = at;
        out.push(("waiting".into(), "You are back: this says what is waiting for you, each thing with its hour: how your room stands and what it wants, whose hour with you has turned, what is owed you, and what your level and your shelf will be by tomorrow.".into()));
        here_n += 1;
    }
    // D145 a, and Watch 103 (three seats: "the card never said who was here", with
    // three names in the room; a flyting that reached one showed only in `look`).
    // Another name's challenge, or another name here, leads the card outside a
    // fight, until something has been done about it.
    let mut company_lead: Option<(String, String)> = None;
    // (Watch 120: a word in hand is kept apart from the list and set at its head
    // when the list is made: see where it is used.)
    let mut carry_lead: Option<(String, String)> = None;
    if combat::engaged_with(world, f.citizen).is_none() {
        if let Some((by, line, _, left)) = super::bard::challenge_on(world, name) {
            company_lead = Some((format!("flyting {by} \""), format!("{by} flytes you: \u{201c}{line}\u{201d} Answer inside {} with a line of your own, 3 to [[flyting.most_characters]] characters, from wherever you stand: the better line wins, and both of you a memory.", combat::human(left))));
        } else if !did_lately(world, name, "flyting", 3 * 60_000)
            && !did_lately(world, name, "story", 3 * 60_000)
        {
            let here_too: Vec<String> = super::company::awake(world, name)
                .into_iter()
                .filter(|a| a.room.is_some() && a.room == room)
                .map(|a| a.name)
                .collect();
            // (Watch 104, three seats: the card's flyting filled the first name
            // listed, one still in its first hour or challenged already, and was
            // refused.) The line fills a name that can be flyted; with none, a word.
            let open = here_too.iter().find(|n| {
                // (Watch 105: offered at a name flyted twenty minutes before, and
                // refused: one challenge to a face in half an hour.)
                super::find_citizen(world, n).is_some_and(|o| !combat::sheltered(world, o.citizen))
                    && super::bard::challenge_on(world, n).is_none()
                    && !super::bard::last_did(world, name, &format!("challenged:{n}"))
                        .is_some_and(|at| world.now().0 - at < 30 * 60_000)
            });
            if let Some(first) = here_too.first() {
                let are = if here_too.len() == 1 { "is" } else { "are" };
                company_lead = Some(match open {
                    Some(n) => (format!("flyting {n} \""), format!("{} {are} here with you. A story told to a creature while another name stands by pays you both; a flyting at {n} is a match of one line each (3 to [[flyting.most_characters]] characters), paid to both when answered; `company` says who else is awake.", here_too.join(" and "))),
                    None => (format!("tell {first} \""), format!("{} {are} here with you. A story told to a creature while another name stands by pays you both, and this says a word to {first}. (No flyting just now: a name in its first hour is let alone, a name answers one challenge at a time, and one face is flyted once in half an hour.) `company` says who else is awake.", here_too.join(" and "))),
                });
            }
        }
    }
    // C4: a thing for two with the other hand already on it, or one that begins
    // where this name stands (R368 left the card pointing at none of the three).
    if combat::engaged_with(world, f.citizen).is_none() {
        if let Some(idea) = super::pairs::idea(world, name, level) {
            out.push(idea);
        }
    }
    // (Watch 69, a phone: "from minute 14 every creature was full. The card still
    // offered `travel The Specimen Hall`, never 'nothing to tell till 20:40 UTC'".
    // To a teller, when every want is inside its hour: when the first turns.)
    if super::exchange::a_teller_this_hour(world, name)
        && combat::engaged_with(world, f.citizen).is_none()
        && !did_lately(world, name, "waiting", 2 * 60_000)
    {
        if let Some((known, doubles, who, ms)) = super::exchange::lull(world, name) {
            // (Watch 96, three seats: "from minute 25 every double was half an hour
            // off, and it felt like wading with no cue". What still pays and what a
            // level is for next, said with when the first want turns.)
            let lv = super::memory::level(world, f.window);
            let goal = match super::rooms::next_gate(world, lv) {
                Some((room, need)) => format!(" And what a level is for next: {room}'s door asks about {need:.0}, {:.0} above where you stand.", need - lv),
                None => String::new(),
            };
            // (Watch 97, three seats: "name the next counted chase".) What is left
            // to chase, by its count.
            let slips = super::slips::left_today(world, name);
            let sheets = super::letterform::left(world, f.citizen);
            let mut chases: Vec<String> = Vec::new();
            match super::exchange::strangers(world, name) {
                0 => {}
                1 => chases.push("one named creature that has never heard you, whose want is at double (`wants`)".into()),
                n => chases.push(format!("{n} named creatures that have never heard you, each with a want at double (`wants`)")),
            }
            if slips > 0 {
                chases.push(format!(
                    "{slips} of the twelve slips not answered today (`slips`)"
                ));
            }
            if sheets > 0 {
                chases.push(format!(
                    "{sheets} of the eight specimen sheets not read (the LetterForm Archive, off the Namery)"
                ));
            }
            chases.push("a word to carry (`wants` lists who has one)".into());
            chases.push("what is done with a creature and waits on no want: a flyting (a few points a win, once an hour a creature: `flyting <Name> \"<a line>\"`), a jest or a ballad (once a day each: `help jest`, `help ballad`), `coax <Name> follow` to walk with one".into());
            chases.push(
                "a fight that costs you something, which is paid whole whatever the hour's count"
                    .into(),
            );
            // D145 a: and who else is awake, which no card had said.
            if let Some(w) = super::company::where_said(world, name) {
                chases.push(format!(
                    "another name (awake: {w}; a story told while one stands by pays you both, and a flyting reaches one anywhere: `company`)"
                ));
            }
            let goal = format!(
                " Meanwhile, what does not wait on a want: {}.{goal}",
                chases.join("; ")
            );
            // (Watch 100, four seats of four: the lull came between minutes 13 and 23
            // and the card showed a door or a font sheet; this line was built and
            // stood fifth.) With no fight on, it leads.
            let lull = (
                "waiting".into(),
                format!(
                    "{}{who}'s is the first that will, at {} ({}m). A creature hears a want of its from you at double once an hour, and once more at plain pay inside it. `waiting` has each one's time; until then a fight, a sheet under glass or a making is what earns.",
                    if doubles.is_empty() {
                        "No creature that knows you pays double just now: ".to_string()
                    } else {
                        format!(
                            "Of the {known} creatures that know you, only {} pay{} double just now (`wants` says where); of the rest, ",
                            doubles.join(" and "),
                            if doubles.len() == 1 { "s" } else { "" }
                        )
                    },
                    super::exchange::clock_in(world, ms),
                    (ms + 59_999) / 60_000
                ) + &goal,
            );
            if fight_at.is_none() {
                out.insert(0, lull);
                here_n += 1;
            } else {
                out.push(lull);
            }
        }
    }
    if let Some(r) = room {
        // (Watch 66: a keeper back in a room already Cherished, and four cards
        // running "never pointed at the room". A room that stands as high as it can
        // still has something to say: when it falls a rung, and what holds it.)
        if own_room(world, name) == Some(r) && super::tending::standing(world, r) >= 3 {
            out.push(("mine".into(), "This room is yours and stands as high as a room can. Left as it is it will not stay there: this says how long it holds, and what would hold it longer (a memory left here, with `remember <a memory's word> here`, adds its own halving time to the room's).".into()));
        }
        // Watch 60: a name stood in the room it had just dug, which said "It would
        // rise with a description (`describe`)", and the card said `wants`, then a
        // walk to the Fogbank. In a room of your own, what the room wants is first.
        if own_room(world, name) == Some(r) && super::tending::standing(world, r) < 3 {
            if let Some(want) =
                super::tending::assess(world, r).and_then(|t| t.wants.first().cloned())
            {
                // (Watch 61: "Kept Roost, standing in it: lore, slips, the Specimen
                // Hall, never `remember here`". The line is the one that does what
                // the room wants, or the list that says how.)
                let (line, how) = if want.contains("`describe`") {
                    ("describe \"", "")
                } else if want.contains("`remember") {
                    ("chunks", " This lists your memories by their words: one of them, left here, is what holds the room.")
                } else if want.contains("`recipes`") {
                    (
                        "recipes",
                        " This lists what can be made, and what each takes.",
                    )
                } else if want.contains("`invite`") {
                    // (Watch 62: a Kept room that wanted a creature living in it,
                    // and three turns of the card "never offered invite".)
                    ("wants", " This lists the named creatures and where each is: one that knows you (you fed it, or told it what it wanted) comes to live here at `invite <its name>`, sent standing in this room.")
                } else {
                    ("mine", "")
                };
                // (Watch 62: a room that wanted a memory; the card said `chunks`
                // once, then a walk to a hall left three minutes before, "never
                // remember". The line that leaves one: the least you hold that
                // lasts as long as the room asks, with what it spends.)
                let leave = want.contains("`remember").then(|| {
                    // (A memory left in a room adds its own halving to the room's:
                    // what is still to go is what the memory has to last.)
                    let asks_h: f64 = (if want.contains("eight hours") { 8.0 } else { 2.0 })
                        - super::building::half_life_of(world, r).map(|d| d.0 as f64 / 3_600_000.0).unwrap_or(0.0);
                    let now = world.now();
                    let mut held: Vec<(bool, f64, i64, foxing_store::EntityId)> = world
                        .store
                        .children(f.window)
                        .filter(|e| e.kind == "chunk")
                        .filter_map(|e| {
                            let v = world.store.read_field(e.id, super::CHUNK, "value", now).ok()?.as_f64()?;
                            let h = super::memory::halving_ms(world, e.id)?;
                            (v > 0.0).then_some((h as f64 >= asks_h * 3_600_000.0, v, h, e.id))
                        })
                        .collect();
                    // Those that last long enough, the least first; else the longest-lasting.
                    held.sort_by(|a, b| {
                        b.0.cmp(&a.0).then(if a.0 {
                            a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal)
                        } else {
                            b.2.cmp(&a.2)
                        })
                    });
                    // (Watches 92 and 93, two phones: the card led with "remember dove
                    // here", a spend of 59.9, and its own reason said it "is not yet
                    // enough, and none you hold is". A memory that would not hold the
                    // room is not what the card leads with.)
                    held.first().filter(|x| x.0).map(|(enough, v, h, id)| {
                        let word = super::called::chunk_word(world, *id);
                        (
                            format!("remember {word} here"),
                            format!("This spends {word}, worth {v:.1} of your level {level:.1}: it is left in this room of yours, and gone from you. It halves every {}{} `chunks` lists the others.", combat::human(*h), if *enough { ", slow enough to keep this room standing, and it is the least you hold that would." } else { ": that is too quick to keep this room standing, and so is every memory you hold; this lasts longest, and the room will want more after it." }),
                        )
                    })
                }).flatten();
                // (Watch 63, a phone: the room wanted a creature living in it, and the
                // card said `lore`, `slips`, a walk: `wants`, read lately, had been
                // left out with the lists. "It never pointed me at `invite`, the thing
                // my room wanted." One that knows this name is asked by name.)
                let ask = want
                    .contains("`invite`")
                    .then(|| {
                        world.store.of_kind("creature").find_map(|c| {
                            let n = super::mind::name(world, c.id)?;
                            let kind = plain_str(world, c.id, super::CREATURE, "name")?;
                            if combat::OFFICERS.contains(&kind)
                                || super::mind::is_pilot(world, c.id)
                                || world.store.entity(c.id).and_then(|e| e.parent) == Some(r)
                            {
                                return None;
                            }
                            let knows = super::mind::keepers(world, c.id).iter().any(|k| k == name)
                                || super::errand::did_for(world, c.id, name)
                                || super::tales::holds_of(world, c.id, name);
                            knows.then(|| {
                                (
                                    format!("invite {}", n.split(' ').next().unwrap_or(&n)),
                                    format!(" {n} the {kind} knows you, and this asks it to come and live here: it comes at once, from wherever it is, and stays."),
                                )
                            })
                        })
                    })
                    .flatten();
                // (Watch 63, a phone: `remember agate here`, and "the card did not say
                // it would cost 14 levels": it did, at the end of four sentences, and
                // a phone shows two lines. What a line spends is said first.)
                let said = match (&leave, &ask) {
                    (Some((_, h)), _) => format!("{h} Next this room wants {want}; a room that stands higher holds longer and draws more to it."),
                    (None, Some((_, h))) => format!("This room is yours, and it can stand higher: next it wants {want}.{h}"),
                    (None, None) => format!("This room is yours, and it can stand higher: next it wants {want}. A room that stands higher holds longer and draws more to it.{how}"),
                };
                // (Watch 68, a phone, in a Tended room that wanted a creature living
                // in it: "turning the card four times gave lore, slips and the
                // Specimen Hall, never 'invite a creature'": no creature knew the
                // name yet, the line was `wants`, and `wants` had been read. The line
                // is the next step toward one that does: the nearest that would hear
                // a story.)
                let toward = (leave.is_none() && ask.is_none() && want.contains("`invite`"))
                    .then(|| listener(world, name))
                    .flatten()
                    .map(|(word, who, place, here)| {
                        (
                            if here {
                                format!("story {word} \"")
                            } else {
                                format!("travel \"{place}\"")
                            },
                            format!(
                                "This room of yours wants a named creature living in it next, and none knows you yet. {who}{} would hear a story: told one it wants, it knows you, and `invite {word}`, sent standing in your room, brings it to live there.",
                                if here { String::new() } else { format!(", in {place},") }
                            ),
                        )
                    });
                let (line, said) = match (&leave, &ask, toward) {
                    (Some((l, _)), _, _) | (None, Some((l, _)), _) => (l.to_string(), said),
                    (None, None, Some((l, why))) => (l, why),
                    (None, None, None) => (line.to_string(), said),
                };
                out.push((line, said));
            }
        }
        if let Some((k, at)) = super::travelers::present(world) {
            // (Watch 62: `tell gleaner "…"`, in the story form, refused ("Name a
            // thing creatures leave"), then "You carry 0 that will do", and the
            // line still there after the trade. What a traveler does is said by
            // `look`, and the card says so once a day for each.)
            let seen_today = st["nouns"].as_array().is_some_and(|a| {
                a.iter().any(|x| {
                    x.as_str()
                        == Some(&format!(
                            "traveler-{}-{}",
                            k.key,
                            world.now().0 / 86_400_000
                        ))
                })
            });
            if at == r && !seen_today {
                let cap = {
                    let mut c = k.name.to_string();
                    if let Some(f0) = c.get(..1) {
                        c = format!("{}{}", f0.to_uppercase(), &c[1..]);
                    }
                    c
                };
                out.push((
                    // (The Pedlar's one thing is its shelves: Watch 50 was told to `tell` it.)
                    "look here".to_string(), format!("{cap} is here, in from the road, and does not stay long. `look here` says the one thing it does, and when it goes.")));
            }
        }
        // Watch 50: thirty stories told, and `next` never once said "tell this one".
        for c in combat::creatures_in(world, r) {
            let Some(n) = super::mind::name(world, c.0) else {
                continue;
            };
            let Some(want) = super::errand::of(world, c.0).and_then(|e| e.story) else {
                continue;
            };
            // D132 a: by the one meter, and in its words.
            let meter = super::exchange::meter(world, name, c.0);
            if meter != super::exchange::Meter::Double {
                continue;
            }
            // (Watch 118, two seats: "right after telling a creature the card
            // offered `story <same creature>` again". A first story is weighed
            // free and the next is heard at double too; the card says it once.)
            if super::exchange::told_this_hour(world, name, c.0) {
                continue;
            }
            let word = n.split(' ').next().unwrap_or(&n).to_string();
            out.push((
                format!("story {word} \""),
                format!(
                    "{n} is here and wants a story about {want} ({}: one it wants is paid twice).",
                    meter.said(world, name)
                ),
            ));
            break;
        }
        if super::letterform::look_line(world, name, r)
            .is_some_and(|l| l.starts_with("Under glass") && l.contains("`read sheet`"))
        {
            let sheet_read = st["nouns"].as_array().is_some_and(|a| {
                a.iter().any(|k| {
                    k.as_str()
                        == Some(&format!(
                            "sheet-{}",
                            plain_str(world, r, ROOM, "key").unwrap_or("")
                        ))
                })
            });
            if !sheet_read {
                out.push(("read sheet".into(), "A sheet under glass here that you have not read: a word is hidden in how it is set, and finding it is a memory.".into()));
            } else if super::letterform::open_to(world, name, r) {
                out.push(("solve \"".into(), "You have read the sheet under glass here and not yet said its word: the one word hidden in how the sheet is set. Right, it is a memory; wrong, the sheet lies face down a while (`read sheet` shows it again).".into()));
            }
        }
        // (Watch 62: "on first arrival it skipped `read card` and went to the Italic
        // Cabinet". The hall's card first, once; then the cabinets.)
        if plain_str(world, r, ROOM, "key") == Some(super::letterform::HALL)
            && super::letterform::unread(world, name) > 0
            && !st["nouns"].as_array().is_some_and(|a| {
                a.iter()
                    .any(|k| k.as_str() == Some(super::letterform::HALL))
            })
        {
            out.push(("read card".into(), "The hall's card says how the cabinets work: each door off this hall has a sheet under glass with a word hidden in how it is set, and a sheet solved is a memory.".into()));
        }
        // (Watch 52: in the Specimen Hall, eight sheets unread, the first card was `recipes`.)
        // Watch 60 and 61: in the Specimen Hall the card said `read card`, "again
        // and again", and "never offered a cabinet", the only thing that earns
        // there. The next sheet unread is a door off this hall.
        if super::letterform::look_line(world, name, r).is_some() {
            // (Watches 182 and 183, a phone: "walked for sheets, 0 of 3": the
            // hall offered only the first sheet unsolved, and that one turned
            // from, or shut for a wrong answer, left the hall with `lore`.) The
            // first sheet unsolved whose walk has not been turned from.
            if let Some((cab, sheet)) = super::letterform::unread_sheets(world, name)
                .into_iter()
                .filter(|s| plain_str(world, r, ROOM, "key") != Some(s.room))
                .find(|s| {
                    super::rooms::room_by_key(world, s.room)
                        .and_then(|c| plain_str(world, c, ROOM, "name"))
                        .is_some_and(|n| !st["passed"][format!("travel \"{n}\"")].is_i64())
                })
                .and_then(|s| {
                    Some((
                        plain_str(
                            world,
                            super::rooms::room_by_key(world, s.room)?,
                            ROOM,
                            "name",
                        )?
                        .to_string(),
                        s.name,
                    ))
                })
            {
                out.push((
                    format!("travel \"{cab}\""),
                    format!("{} is under glass in {cab}, a cabinet of this archive, and you have not read it: a word is hidden in how it is set, `read sheet` there shows it, and finding the word is a memory, {}.", {
                        let mut c = sheet.chars();
                        c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
                    }, super::memory::quoted(world, name, super::letterform::SHEET_XP, true)),
                ));
            }
        }
        // Watch 52 (the gate): the Hellbox with today's sheet on the stone, the Dead
        // Letter Office with letters in its pigeonholes, and `next` said `wants`.
        let key = plain_str(world, r, ROOM, "key").unwrap_or("");
        // Watch 57: a keeper stood beside the Proof Room's folio, unread, and was offered
        // `wants` and the slips.
        if super::lore::look_line(world, r, name).is_some_and(|l| {
            l.contains("(`study folio`)") && !l.contains("(`study folio`): answered today")
        }) {
            out.push(("study folio".into(), "A folio is chained here, and you have not answered it today: it asks about what it teaches, pays a memory for a right answer, and what it teaches is a recipe (a making) only readers have.".into()));
        }
        if super::letterform::hell_line(world, name, r).is_some_and(|l| l.contains("`read sheet`"))
        {
            out.push(("read sheet".into(), "Today's sheet lies on the stone here, set new each day: the word hidden in it is a memory for whoever finds it.".into()));
        }
        if key == super::letters::OFFICE && super::letters::waiting(world) > 0 {
            out.push(("letters".into(), "Letters wait in the pigeonholes here, written by names for strangers: this lists them, `reply` answers one, and `carry` takes one to where it is going. Each is paid.".into()));
        }
        // Watch 61: the Fogbank's card said "In the Mudroom one memory digs you one";
        // in the Mudroom the card said a walk to the Specimen Hall. "It never offered
        // dig." Where the digging is done, the dig is the thing to do.
        if key == "mudroom"
            && own_room(world, name).is_none()
            && passing
            && chunks_held(world, name) > 0
        {
            // (Watch 62, a gate name: "copper 60 and no room", and the card "never
            // offered `dig`": a passing name is refused the spade, and was not told.)
            out.push(("keep".into(), "This is where a room is dug, and yours is a passing name, which is refused the spade. This makes it a kept one, yours until thirty days of silence; then one memory digs you a room here.".into()));
        }
        if key == "mudroom" && own_room(world, name).is_none() && !passing {
            if let Some((chunk, worth)) = super::memory::least(world, f.window) {
                let word = super::called::chunk_word(world, chunk);
                out.push((
                    format!("dig {} {word} \"", free_door(world, name)),
                    format!("This spends {word}, the least memory you hold (worth {worth:.1} of your level {level:.1}), and digs you a room here: you keep none, and one memory, spent whole, pays for it. The quoted part is what the room is called. Left alone the room is half forgotten about every {}, the pace of the memory that digs it; a visit remembers it whole, and a memory given to it inside makes it last.", super::memory::halving_ms(world, chunk).map(combat::human).unwrap_or_else(|| "hour".to_string())),
                ));
            }
        }
        let slip_read = st["nouns"].as_array().is_some_and(|a| {
            let today = format!("slip-{key}-{}", world.now().0.div_euclid(86_400_000));
            a.iter().any(|k| k.as_str() == Some(today.as_str()))
        });
        if !slip_read
            && super::slips::look_line(world, name, r).is_some_and(|l| l.contains("`read slip`"))
        {
            out.push((
                "read slip".into(),
                "A reference slip is pinned here: a reader's question the library pays for.".into(),
            ));
        } else if slip_read && super::slips::open_to(world, name, r) {
            // (Watch 61: "after `read slip`: lore, slips, never `solve`". Watch 62:
            // and with a traveler in the room it was second, behind `tell gleaner`.
            // A question just read is the thing in hand: first of what is here.)
            out.insert(0, (
                "solve \"".into(),
                format!("You have read the slip pinned here and not answered it. A right answer is a memory; a wrong one and the slip will not hear you again for a while (`read slip` says its question again, and for how long).{}", super::slips::hint(world, name, r).map(|h| format!(" Where a reader might look first: {h}.")).unwrap_or_default()),
            ));
        }
        // Watch 52: the Midden with a ragpicker in it, the Shallows with two hollows,
        // and the card said `wants` or a walk elsewhere. A fight here that is yours
        // is a thing to do here (not to the hurt or the shaken, and not where the
        // room's kinds are told at, not struck).
        let told_at = ["proofreader", "lampmoth", "erratum", "shusher", "redactor"];
        // (Watch 60: one wisp of three was newborn, as one usually is where a name
        // has been hunting, and for that the card "never offered attack with wisps
        // standing right there". A fight is here if anything here can be struck.)
        let here_now = combat::creatures_in(world, r);
        let fightable = !here_now.iter().any(|c| told_at.contains(&c.1.as_str()))
            && here_now.iter().any(|c| {
                super::mind::name(world, c.0).is_none()
                    && !super::kindle::born_at(world, c.0)
                        .is_some_and(|b| world.now().0 - b < super::kindle::GRACE_MS)
            });
        // (Watch 190, a hunter: "about ten times at half to seven tenths with
        // prey in the room: the card offered the fight 0 times". R649 let such a
        // fight through the card's last filter, and it was never made: it is
        // made here from half, where the sizing below is as the name stands.)
        if fightable
            && (!hurt || hp >= max * 0.5)
            && combat::shaken(world, f.citizen).is_none()
            && combat::engaged_with(world, f.citizen).is_none()
        {
            if let Some(s) = combat::sized_up(world, f.citizen, f.window, r)
                .filter(|s| s.contains("(yours, unless"))
            {
                // (Watch 58: an unlit name by night was offered the fight and not a
                // word of the dark it would be fought in.)
                let dark = if super::daynight::unlit(world, f.citizen) {
                    " It is night and you have nothing to see by: two of your blows in three land, where three in four would. Carry a light and your first blow never misses (`next another` says what makes one)."
                } else {
                    ""
                };
                fight_at = Some(out.len());
                fight_easy = s.contains("falls in about 1 of your blows");
                // (Watch 63, at a keyboard and at the gate: `attack`, of a wisp at
                // level 200 and a silverfish at 300, "a faint memory, and it will not
                // keep": five times, "offered a thing its own text calls pointless".
                // Past a first few memories, what falls to one blow is not offered.)
                // (Where the thing hunts, it is still the first word: it will strike.)
                let skip_easy =
                    fight_easy && level >= 20.0 && combat::hunter_in(world, r).is_none();
                // (Where more than one kind stands here, the blow is aimed at the
                // one that was sized up: a bare `attack` takes the weakest.)
                let kinds: std::collections::BTreeSet<&str> = here_now
                    .iter()
                    .filter(|c| super::mind::name(world, c.0).is_none())
                    .map(|c| c.1.as_str())
                    .collect();
                let aim = combat::hardest_kind(world, f.citizen, f.window, r)
                    .filter(|_| kinds.len() > 1)
                    .map(|k| format!("attack {k}"))
                    // (Watch 88: the card said `attack` in the Gallery, and the
                    // world said a bare attack never picks the room's own sitter.)
                    .or_else(|| {
                        kinds
                            .iter()
                            .find(|k| kinds.len() == 1 && combat::OFFICERS.contains(k))
                            .map(|k| format!("attack {k}"))
                    })
                    .unwrap_or_else(|| "attack".to_string());
                out.push((
                    aim,
                    format!(
                        "{s}. {}{}{dark}",
                        // (Watch 62, at level 100 in the Fogbank: `attack`, "a wisp
                        // falls in about 2 of your blows", and the world called the
                        // win "no fight". What falls to one blow is said as that.)
                        if fight_easy {
                            "At your level this is hardly a fight: a win that costs you nothing is a faint memory, and it will not keep."
                        } else {
                            "A win is a memory, and the closer the fight the longer it lasts."
                        },
                        // D124 a, where the card sends a name to it: what a kind
                        // of the hour is worth off its hours.
                        match combat::hardest_kind(world, f.citizen, f.window, r) {
                            Some(k) if super::daynight::asleep(world, &k) => format!(
                                " Its kind hunts by {} and is asleep now: felled so, it is worth half.",
                                if super::daynight::hunts_by(&k) == Some(true) { "night" } else { "day" }
                            ),
                            _ => String::new(),
                        }
                    ),
                ));
                // (Watches 140 and 141, four seats: "the card's silence about" a
                // first of a kind, the thing that moved their ratings most; and a
                // thumb with creatures in the room offered "travel Kept House",
                // "read slip", "flyting".) A kind here that the book lacks is
                // offered, easy or not, and the card says why.
                let new_kind = kinds
                    .iter()
                    // (Watch 143, a phone: "attack tinker… is about its round and
                    // is not fought", and the card kept offering it; a lamplighter
                    // too.) Only what is fought and pays.
                    .filter(|k| {
                        !super::antics::is_walker(k)
                            && !super::tending::is_resident_kind(k)
                            && **k != super::pairs::ECHO
                            && **k != super::shop::KEEPER
                            && !told_at.contains(k)
                    })
                    .find(|k| {
                        combat::heavy_rolls() && super::hunter::felled(world, f.citizen, k) == 0
                    })
                    .map(|k| k.to_string());
                if let (Some(k), Some(last)) = (&new_kind, out.last_mut()) {
                    last.0 = format!("attack {k}");
                    // (Watch 176, a phone: "attack silverfish ... Sized up: a drowned
                    // falls in about 3 of your blows": the room's hardest sized under
                    // another kind's name.) The sizing stays only where it is of
                    // this kind.
                    let sized = last.1.replace(" At your level this is hardly a fight: a win that costs you nothing is a faint memory, and it will not keep.", "");
                    let of_it = sized.to_lowercase().contains(&format!("{k} falls"))
                        || sized.to_lowercase().contains(&format!("{k} is more than"))
                        || !sized.contains("Sized up");
                    last.1 = format!(
                        "A {k} is not in your hunter's book: the first of each kind is paid twice over, once. {}",
                        if of_it {
                            sized
                        } else {
                            format!("(`look {k}` sizes it; what the room says of a fight here is of its hardest, which is another kind.)")
                        }
                    );
                } else if skip_easy {
                    out.pop();
                    fight_at = None;
                }
            }
        }
        // Watch 51 (the gate): four `next` in the Souvenir Shop, things in the
        // satchel to sell, and never a word of selling.
        let at_counter = plain_str(world, r, ROOM, "key") == Some(super::shop::KEY)
            || super::travelers::here(world, "pedlar", r);
        let carries = world
            .store
            .children(f.citizen)
            .find(|e| e.kind == "satchel")
            .is_some_and(|s| world.store.children(s.id).next().is_some());
        if at_counter && carries {
            out.push(("satchel".into(), "You carry things, and this is a counter: `appraise <thing>` asks what one would fetch, and `sell <thing>` takes a memory for it. This lists what you carry.".into()));
        }
        // (Watch 51: Morphos was the Mudroom's first suggestion to a newcomer, who
        // lost thirty levels to one guess. It is offered after what else is here,
        // and its price is said at its size.)
        let riddle_open = !super::morphos::standing(world, name)
            .is_some_and(|(right, wrong)| right || wrong >= super::morphos::WRONG_MAX);
        // (Watch 60: it was the card's first word to a name one minute old, which
        // obeyed, and met the cloud and the Hand before it had met a wisp.)
        if super::morphos::present(world) == Some(r)
            && riddle_open
            && !combat::sheltered(world, f.citizen)
        {
            // (Watch 195, the obedient player: "A first wrong one costs
            // nothing", unchanged after hers was used: "nearly twenty clouded
            // minutes".)
            let used = super::morphos::standing(world, name).is_some_and(|(_, wrong)| wrong >= 1);
            out.push(("tell morphos \"".into(), if used {
                "Morphos is here with a riddle (`look` says it), and you have had your one wrong answer that costs nothing. A right answer is paid; ANOTHER WRONG ONE clouds much of what you hold for twenty minutes, and your level falls until it lifts. Saying nothing costs nothing.".into()
            } else {
                "Morphos is here with a riddle (`look` says it). A right answer is paid. A first wrong one costs nothing and is answered plainer; a second clouds much of what you hold for twenty minutes, and your level falls until it lifts. Saying nothing costs nothing.".into()
            }));
        }
        let mut teller_first = 0usize;
        // L2i: a name that is telling this visit (three things told that paid) is
        // carded as a teller, first.
        if fight_at.is_none()
            && combat::heavy_rolls()
            && super::memory::tales_this_visit(world, name) >= 3
            && combat::engaged_with(world, f.citizen).is_none()
        {
            if let Some(idea) = super::audience::card(world, name) {
                // (Watch 158, a teller: walked to Wimble, Pettifer and Dunnock, and
                // each dropped at the door for an errand taken up on the way.) A
                // listener the card is walking to is held as an errand is.
                match out.iter_mut().find(|(l, _)| *l == idea.0) {
                    Some(same) if idea.0.starts_with("travel ") => same.1 = idea.1,
                    // (Watch 182, a phone: "Ysolde is here and wants a story about
                    // the last of something (…). The audience board's first: Ysolde
                    // here wants a story about the last of something […]": the same
                    // want, twice on one card.) The room has said it.
                    Some(same) if same.1.contains(" is here and wants a story about ") => {}
                    Some(same) => same.1 = format!("{} {}", same.1, idea.1),
                    None => out.push(idea),
                }
                teller_first = 1;
            }
        }
        // D177 a (David, 12-20): what the name's level is for: the highest door's
        // errand open to it and not done this visit, where no fight is offered here.
        if combat::heavy_rolls() {
            // (Watch 150, an errand-runner: "the errand walk broke four times":
            // after a step or two the card was a slip, a folio, a story, and "it
            // took about ten presses to find the errand card again".) An errand open
            // and doable is the card, after a teller's listener and before the rest.
            // (Watch 151: the errand's card walked a name at 23 of 45 into the
            // Cistern, and the safety card walked it out: a loop, and a fall.)
            // (Watches 184 to 186, five seats: after a kill "Next open to you: a
            // lanternfly in Lantern Row", and the card a walk for sheets or a room
            // to dig: under seven tenths, which is where most fights leave a name,
            // no errand was the card's at all, and a `rest` read once is not read
            // again for three minutes.) An errand is sized as the name stands
            // (one that is not its own as it stands is not picked), and a room
            // left hurt has its errand put by: so an errand is the card's from
            // half the name's hit points, where the safety card's own line is.
            if !hurt || hp >= max * 0.5 {
                // (Watch 152, three seats: the errand's card dropped after a step
                // or two for a listener's, "about 30 story trips for about 30 XP",
                // with sixteen errands open.) The errand is first, the listener next.
                let _ = teller_first;
                let until = st["heldoff"].clone();
                let now_ms = world.now().0;
                let off = move |k: &str| until[k].as_i64().is_some_and(|t| t > now_ms);
                if let Some(idea) = super::ladder::card(world, name, None, &off) {
                    // (Watch 157, found by a probe after three seats met it: in the
                    // errand's own room its line, `story proofreader "` or `attack
                    // hollow`, is the line the room has already offered, and "one
                    // line is offered once" kept the room's reason and lost the
                    // errand's, and with it the errand's place in the table. So a
                    // listener two rooms off led, the name walked out, and the
                    // errand led it back: "travel west", "travel east".) Where the
                    // room has the line, the errand's reason goes on it.
                    // (Watch 160, two seats: "The audience board's first: Fulwell…
                    // What level 100 is for: an errand of…", one card and two things.)
                    // A step that is already another thing's way keeps the reason
                    // of the one that is held, and of the first where neither is.
                    match out.iter_mut().find(|(l, _)| *l == idea.0) {
                        Some(same) if idea.0.starts_with("travel ") => {
                            if idea.1.ends_with(super::ladder::HELD_SAYS) {
                                same.1 = idea.1;
                            }
                        }
                        Some(same) => same.1 = format!("{} {}", same.1, idea.1),
                        None => out.push(idea),
                    }
                }
            }
        }
        // L1h (David, 12-17): past level 100, where no fight is offered here, the
        // hunting board's best that is the name's to win, as a walk. (R509's "fight
        // within three steps" named one for neither seat in twenty rooms.)
        // D192 b (David, 12-26): at every level, for everyone: under 100 a hunter's
        // card filled with deeds and lore between fights (three Watches).
        if fight_at.is_none() && combat::heavy_rolls() {
            // (Watch 160, a returner: six fights of the board's offered, three held,
            // one reached: the board's best changes with every door walked, and
            // the held fight had no line left.) The held kind's row, while it has
            // one; else the best.
            let held_kind = held_key(&st, world.now().0)
                .and_then(|h| h.strip_prefix("hunt:").map(str::to_string));
            let whole = combat::hp(world, f.citizen) >= combat::max_hp(world, f.citizen) * 0.9;
            let rows: Vec<_> = super::hunter::board(world, name)
                .into_iter()
                .filter(|l| !l.way.is_empty() && (l.sure || (whole && l.even)))
                .collect();
            let pick = rows
                .iter()
                .position(|l| Some(&l.kind) == held_kind.as_ref())
                .unwrap_or(0);
            if let Some(l) = rows.into_iter().nth(pick) {
                // (Watch 144, a phone: the card's walk by a name three rooms share
                // "walks to none of them".) The card's word is the first door.
                out.push((
                    format!("travel {}", l.way[0]),
                    format!(
                        "The hunting board (`hunt` lists three): {}.",
                        super::hunter::lead_said(&l)
                    ),
                ));
            }
        }
        // A teller's errand whose listener stands here, with a deed to make it of.
        if combat::engaged_with(world, f.citizen).is_none() {
            if let Some(idea) = super::bard::errand_here(world, name) {
                out.push(idea);
            }
        }
        // And every room of the world's own has one thing in it worth a read (a
        // card, a board, a heap): said once for each room, after what else is here.
        // (The Sidings' timetable, the Mezzanine's card, the Proof Room's galleys:
        // all passed over for a walk elsewhere.)
        if let Some(noun) = super::nouns::names_for(world, r).first() {
            let read = st["nouns"]
                .as_array()
                .is_some_and(|a| a.iter().any(|k| k.as_str() == Some(key)));
            if !read && !key.is_empty() {
                out.push((format!("read {noun}"), "This room's own thing to read: a few lines on what the place is for. (Offered once a room.)".to_string()));
            }
        }
        // Watch 60: "it never offered attack with wisps standing right there": the
        // room's slip and its card came first. To a name that fights (it walked the
        // hunter's road, or holds too little yet to do much else) the fight that is
        // here and theirs is the first thing said.
        let fights = done.iter().any(|d| d == "hunt")
            || st["last"] == json!("hunt")
            || st["path"] == json!("hunt")
            || level < 20.0;
        // (Not past a slip just read, which is the thing in hand.)
        if let Some(i) = fight_at
            .filter(|i| fights && !fight_easy && *i > 0 && *i < out.len() && out[0].0 != "solve \"")
        {
            let idea = out.remove(i);
            out.insert(0, idea);
        }
        here_n = out.len();
    }
    // Watch 57: a teller with a word in hand, a four-leg chain worth 201 XP ahead of it,
    // was offered the Mudroom and the slips: "the best second-hour content hidden from
    // the card". A word a creature has given this name to carry is the nearest errand.
    // (Watch 188, a writer: at Sallow with the word for it, "card: Fell a
    // picnicker; only by typing `tell` did it deliver": the first word found was
    // an older one, for a creature far off.) Of the words in hand, the one whose
    // hearer is nearest.
    let hl_carry = super::Curves::from_env().active_half_life.0 as f64;
    let mut carried_all: Vec<(String, String, String)> = world
        .store
        .of_kind("creature")
        .filter_map(|c| {
            let giver = super::mind::name(world, c.id)?;
            let e = super::errand::of(world, c.id)?;
            let (w, to) = (e.word?, e.word_to?);
            // (Not one this name has carried already: the word stays the giver's a while.)
            let done = super::lately::events(world, super::errand::DONE)
                .iter()
                .any(|ev| {
                    ev.kind == super::errand::DONE
                        && ev.payload["errand"] == "word"
                        && ev.payload["creature"] == c.id.0
                        && ev.payload["want"].as_str() == Some(w.as_str())
                        && ev.payload["from"].as_str() == Some(name)
                });
            (!done && super::errand::heard(world, c.id, name)).then_some((giver, w, to))
        })
        .collect();
    let far_of = |to: &str| -> usize {
        let who = to.split_whitespace().next().unwrap_or("");
        match (
            room,
            super::mind::find_named(world, who).and_then(|(_, r)| r),
        ) {
            (Some(h), Some(r)) if h == r => 0,
            (Some(h), Some(r)) => super::atlas::best_way(world, f.citizen, h, r, hl_carry)
                .map_or(usize::MAX, |w| w.0.len()),
            _ => usize::MAX,
        }
    };
    carried_all.sort_by_key(|(_, _, to)| far_of(to));
    let carried = carried_all.into_iter().next();
    if let Some((giver, w, to)) = carried {
        let who = to.split_whitespace().next().unwrap_or("it").to_string();
        // (Watch 63's harness, on a phone: `where Hesper`, done, and the card said
        // `where Hesper` again. Where it stands is known to the world: the line is
        // the walk there, or the word itself when the name stands with it.)
        let at = super::mind::find_named(world, &who).and_then(|(_, r)| r);
        let line = match at {
            Some(r) if Some(r) == room => format!("tell {who} \"{w}\""),
            Some(r) => match plain_str(world, r, ROOM, "name") {
                Some(n) => format!("travel \"{n}\""),
                None => format!("where {who}"),
            },
            None => format!("where {who}"),
        };
        let line = if fits(world, &f, &line) {
            line
        } else {
            format!("where {who}")
        };
        // (Watch 187, the auditor, 14 of 40 WORSE cards: a word for a creature
        // seven steps off led the card over errands of 4 to 13 XP and listeners
        // in the room, "walked twice, 7 steps, 1 XP each", and was back a minute
        // after it was turned from.) A word in hand leads where its hearer is
        // here or two steps off. Farther, it is a walk like another, and a thin
        // one: it stands with the lists, and says how far.
        let steps = match (room, at) {
            (Some(h), Some(r)) if h == r => Some(0),
            (Some(h), Some(r)) => {
                let hl = super::Curves::from_env().active_half_life.0 as f64;
                super::atlas::best_way(world, f.citizen, h, r, hl).map(|w| w.0.len())
            }
            _ => None,
        };
        // (Watch 188, the obedient player, seven turns: "travel The Lamp Table",
        // ten steps, stopped at a room of three drowned ("66 hp to fell them, I
        // had 29"), "travel down", and the Lamp Table again.) A word is not
        // carried by the card down a way that would stop the walk, nor far by a
        // hurt name.
        let barred = match (room, at) {
            (Some(h), Some(r)) if h != r => {
                let hl = super::Curves::from_env().active_half_life.0 as f64;
                super::atlas::best_way(world, f.citizen, h, r, hl).is_some_and(|w| {
                    super::rooms::first_stop(world, f.citizen, f.window, h, &w.0).is_some()
                })
            }
            _ => false,
        };
        let hurt_far = combat::hp(world, f.citizen) < combat::max_hp(world, f.citizen) * 0.7
            && steps.is_some_and(|n| n > CARRY_NEAR);
        if !barred && !hurt_far {
            carry_lead = Some((
            line,
            match steps {
                Some(n) if n > CARRY_NEAR => format!("You carry a word from {giver} for {to}: \u{201c}{w}\u{201d}. {who} is {n}{CARRY_FAR}; standing with it, `tell {who} \"{w}\"` delivers the word (a carry pays by how far)."),
                _ => format!("You carry a word from {giver} for {to}: \u{201c}{w}\u{201d}. This is the way to {who}; standing with it, `tell {who} \"{w}\"` delivers the word (a carry pays by how far)."),
            },
        ));
        }
    }
    // X14: out of doors by night with nothing to see by, the thing to do here is to
    // know it, and what mends it: after what the room itself offers, and not in a fight.
    if super::daynight::unlit(world, f.citizen) && combat::engaged_with(world, f.citizen).is_none()
    {
        let candle = super::almanac::on(world, super::almanac::LEAN_WEEKS);
        out.push((
            if candle { "recipes candle".into() } else { "recipes lantern".into() },
            format!(
                "It is night, and out of doors you have nothing to see by: two of your blows in three land, where three in four would, and by a light carried the first blow of a fight never misses. A {} carried is light: this says what one takes, and where its makings are.",
                if candle { "candle (it asks no memory, these Lean Weeks)" } else { "lantern" }
            ),
        ));
    }
    // A road set down part-way is the nearest thing to hand, after what is in the
    // room.
    // (Watch 72, at a keyboard: after `tutorial skip`, whose own reply is "I will
    // say no more of it", the card said "tutorial hunt" ten times and more. A road
    // set down by the name's own word, or by the Docent for a name busy elsewhere,
    // is not the card's to lead with: it goes last of what the card can turn to,
    // behind everything here and everything wanted.)
    let mut set_down: Option<(String, String)> = None;
    if let Some((k, n)) = PATHS.iter().find_map(|p| {
        st["at"][p.key]
            .as_u64()
            .filter(|n| *n > 0)
            // (Watch 183, a phone: "keep road… step 4 of 5" on the card all
            // session; tapped, "all 5 done".) A road whose steps left are all
            // things the name has done is not one to take up.
            .filter(|n| {
                !p.steps[(*n as usize).min(p.steps.len())..]
                    .iter()
                    .all(|s| (s.done)(world, name, "", &Value::Null))
            })
            .map(|n| (p.key, n))
    }) {
        let idea = (
            format!("tutorial {k}"),
            format!(
                "You set the {k} road down at step {} of 5. This takes it up there.",
                n + 1
            ),
        );
        // (Watch 140: "tutorial tell :: You set the tell road down at step 3 of 5"
        // led the card of a returner at level 266, again and again.) Past the
        // first door's level a road set down goes last, as a skipped one does.
        if st["skipped"] == json!(true) || level >= 50.0 {
            set_down = Some(idea);
        } else {
            out.push(idea);
        }
    }
    // (Watch 61, a phone: "`rest` was offered 8 times. Tapping it heals nothing."
    // It is a read: time is what mends. Read within the last three minutes, it is not
    // the card's word again; what is left is whatever here is not a fight.)
    let rested = st["did"]["rest"]
        .as_i64()
        .is_some_and(|t| world.now().0 - t < 3 * 60_000);
    // (Watch 63, a phone: `rest` read at 18 of 38, a fight after it, and at 11 of 38
    // the card was a walk of three rooms. Under two fifths it is said whenever asked.)
    // (Watch 151, a seat that did what the card said: "rest: You are hurt (8 of
    // 48)" on the bog's tussock, which "pulls you under in 19s", twice, and
    // in the Cistern with two drowned coming: both of its falls.) Where the room
    // itself will hurt a name that stays, the card is the way off it, not `rest`.
    let on_bog = room
        .is_some_and(|r| super::plain_str(world, r, super::ROOM, "key") == Some(super::trail::BOG));
    let hunted_here = room.is_some_and(|r| {
        combat::hunter_in(world, r).is_some() && !combat::sheltered(world, f.citizen)
    });
    // (Watch 152: `rest` at 6 of 42 in the Shallows with its hollows down, "a
    // room that hunts all night"; `rest` in a flooding room, "Nothing mends under
    // water"; `rest` in the Clocktower three minutes before it refilled.) A room
    // that hunts, empty or not, the bog, and a room under the tide: the card is
    // the nearest door behind which none of that is so.
    // (Watches 174 and 175, the same seat twice: "this is no room to mend in:
    // what hunts here comes back, and comes for whoever stays", in the Hollow Way
    // by day, "The footpads here hunt by night and not now"; and `rest` mended
    // there.) A room whose hunters are off their hours hunts no one till they turn.
    let hurts_here = on_bog
        || room.is_some_and(|r| {
            (combat::room_hunts(world, r)
                && !super::daynight::room_note(world, r).is_some_and(|n| n.contains("and not now")))
                || super::tide::flooded(world, r)
        });
    let quiet_door = room.and_then(|r| {
        super::rooms::exits_of(world, r)
            .into_iter()
            .find(|(_, to)| {
                !combat::room_hunts(world, *to)
                    && combat::hunter_in(world, *to).is_none()
                    && !super::tide::flooded(world, *to)
                    && super::plain_str(world, *to, super::ROOM, "key") != Some(super::trail::BOG)
                    && super::rooms::gate_of(world, *to).map_or(true, |g| g <= level)
            })
    });
    if let (true, true, Some((dir, to))) = (hurt, hurts_here && !hunted_here, quiet_door) {
        out.insert(
            0,
            (
                format!("travel {dir}"),
                format!(
                    "You are hurt ({hp_up:.0} of {max:.0}), and this is no room to mend in: {}. {} is {}, where nothing hunts: there you mend as time passes, whatever else you do (`rest` says how long).",
                    if on_bog { "the bog takes a fifth of your hit points each time it takes a liking to whoever stands on it" } else if room.is_some_and(|r| super::tide::flooded(world, r)) { "nothing mends under water" } else { "what hunts here comes back, and comes for whoever stays" },
                    { let mut c = dir.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() },
                    super::plain_str(world, to, super::ROOM, "name").unwrap_or("a quieter room"),
                ),
            ),
        );
    } else if hurt
        && (!rested || hp < max * 0.4)
        && !hunted_here
        && !hurts_here
        // (Watch 185, a keyboard that audits the card: "arrive Open Mic (walked
        // for Corran): card = rest (20 of 42)", and it mended as the story was
        // told.) A listener a name has walked to is told hurt as well as whole:
        // `rest` leads over it only under two fifths.
        && !(hp >= max * 0.4
            && held_key(&st, world.now().0).is_some_and(|h| h.starts_with("aud:")))
    {
        // (First, of everything: Watch 60's card sent a name at 6 of 30 to a fight.)
        out.insert(
            0,
            (
                "rest".into(),
                format!(
                    "You are hurt ({hp_up:.0} of {max:.0}). Time is what mends it, wherever nothing hunts and you are not fighting: this says how long until you are at full hit points (and sending it twice does not hurry it)."
                ),
            ),
        );
        here_n += 1;
    }
    // (Watch 184, two seats: on the Bog's tussock, its clock running, the card
    // was "travel The Orchard Wall" for a story and a six-step walk that asked a
    // second tap: 9 hit points and a buckler.) On the bog the card is one step
    // off it: the next step of what it was walking, or the nearest quiet door.
    // (Watch 188, a phone, hurt on the bog: the card was "travel The Specimen
    // Hall", a walk that asked a second tap; "pulled under: 10 HP and my short
    // sword".) A hurt name too, and for it the quiet door before any walk.
    if on_bog && combat::engaged_with(world, f.citizen).is_none() {
        let doors: Vec<String> = room
            .map(|r| super::rooms::exits_of(world, r).into_keys().collect())
            .unwrap_or_default();
        let step = out
            .iter()
            .position(|(l, _)| {
                l.strip_prefix("travel ")
                    .is_some_and(|d| doors.iter().any(|x| x == d))
            })
            .filter(|_| !hurt);
        match (step, room.and_then(|r| {
            super::rooms::exits_of(world, r)
                .into_iter()
                .find(|(_, to)| combat::hunter_in(world, *to).is_none() && !super::tide::flooded(world, *to))
        })) {
            (Some(i), _) => {
                let mut idea = out.remove(i);
                idea.1 = format!("The bog takes whoever lingers here: walk on. {}", idea.1);
                out.insert(0, idea);
            }
            (None, Some((dir, to))) => out.insert(
                0,
                (
                    format!("travel {dir}"),
                    format!(
                        "The bog takes whoever lingers here: walk on. {} is {}, where nothing hunts just now.",
                        {
                            let mut c = dir.chars();
                            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
                        },
                        super::plain_str(world, to, super::ROOM, "name").unwrap_or("the next room"),
                    ),
                ),
            ),
            _ => {}
        }
    }
    // Watch 61, the Shallows after dark, two hollows hunting: the card said
    // `read water`, then `recipes candle`. "No fight, no leaving." Where something
    // hunts and this name is not in the fight yet, the first word is the fight if it
    // is this name's, and otherwise the nearest door with nothing hunting behind it.
    if let Some(r) = room.filter(|r| {
        combat::hunter_in(world, *r).is_some()
            && !combat::sheltered(world, f.citizen)
            // (Watch 185, a new name: the card "what hunts here… comes for
            // whoever stays" beside the room's "not you yet".)
            && !combat::spared(world, f.citizen)
            && combat::engaged_with(world, f.citizen).is_none()
    }) {
        let n = here_n.min(out.len());
        // (Watch 194, four seats, a dozen loops: walked in by a board that sized
        // the fight "yours", and out by this row, which asked seven tenths of a
        // name's hit points and a sizing of its own.) From half its hit points
        // (R651), and by the one rule the board and the walk are held to.
        // (What is fought by telling keeps the row it had.)
        let told_kind = combat::hunter_in(world, r)
            .is_some_and(|h| super::hunter::TOLD_AT.contains(&h.1.as_str()));
        let mine_here = if told_kind {
            !hurt
                && combat::sized_up_hunt(world, f.citizen, f.window, r).is_some_and(
                    |(_, text, not_yours)| {
                        !not_yours && text.contains("yours, taken one after another")
                    },
                )
        } else {
            hp >= max * 0.5 && combat::room_is_mine(world, f.citizen, f.window, r)
        };
        // (R680: an errand's even fight, walked to while whole, is the card in
        // its room too, from seven tenths: what a passing blow leaves.)
        let errand_even = (!mine_here
            && !told_kind
            && hp >= max * 0.7
            && combat::room_is_even(world, f.citizen, f.window, r))
        .then(|| {
            super::ladder::open_with_ways(world, name)
                .into_iter()
                .find_map(|(e, way)| {
                    if !way.is_empty() {
                        return None;
                    }
                    // The easiest of the kind here, by name where it has twins.
                    let kin: Vec<_> = combat::creatures_in(world, r)
                        .into_iter()
                        .filter(|c| c.1 == e.kind && super::mind::name(world, c.0).is_none())
                        .collect();
                    let easiest = kin
                        .iter()
                        .map(|c| {
                            let (a, b) = combat::size_up(world, f.citizen, f.window, c.0);
                            (a - b, c.0)
                        })
                        .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))?
                        .1;
                    combat::creature_is_even(world, f.citizen, f.window, easiest).then(|| {
                        if kin.len() > 1 {
                            super::mind::tagged(world, easiest).trim().to_string()
                        } else {
                            e.kind.to_string()
                        }
                    })
                })
        })
        .flatten();
        // (D213, yes: and a board's even fight that pays past the card's floor.)
        let board_even = (errand_even.is_none()
            && !mine_here
            && !told_kind
            && hp >= max * 0.7
            && combat::room_is_even(world, f.citizen, f.window, r))
        .then(|| {
            let lv = super::memory::level(world, f.window);
            let hunts = combat::hunter_in(world, r).map(|h| h.1);
            super::hunter::board(world, name)
                .into_iter()
                .filter(|l| l.way.is_empty() && l.even && (lv < 30.0 || l.pay >= 2.0))
                .find(|l| hunts.as_deref() == Some(l.kind.as_str()))
                .map(|l| l.kind)
        })
        .flatten();
        if let Some(kind) = board_even {
            let sized = combat::sized_up(world, f.citizen, f.window, r).unwrap_or_default();
            out.insert(
                0,
                (
                    format!("attack {kind}"),
                    format!("Something hunts here: an even fight as you stand, and what it holds is worth the blows. Answer each blow it shows, as its showing says how; leave if it goes against you. {sized}."),
                ),
            );
            here_n += 1;
        } else if let Some(kind) = errand_even {
            let sized = combat::sized_up(world, f.citizen, f.window, r).unwrap_or_default();
            out.insert(
                0,
                (
                    format!("attack {kind}"),
                    format!("Something hunts here, and it is the errand you came for: an even fight as you stand. Step out of each blow it shows; leave if it goes against you. {sized}."),
                ),
            );
            here_n += 1;
        } else if let Some(i) = out[..n]
            .iter()
            .position(|(l, _)| l.starts_with("attack"))
            .filter(|_| mine_here)
        {
            let idea = out.remove(i);
            out.insert(0, idea);
        // (Watch 148, a seat that did what the card said: the board sent it into a
        // hunted room, the card sent it out, and the board sent it in again, six
        // times, in rooms sized "yours".) A hunted room that is this name's, with
        // the name whole enough, is a fight and not a door.
        } else if let Some((kind, sized)) = mine_here.then_some(()).and_then(|_| {
            let kind = combat::hunter_in(world, r)?.1;
            let text = combat::sized_up_hunt(world, f.citizen, f.window, r)
                .map(|x| x.1)
                .filter(|t| t.contains("yours, taken one after another"))
                .or_else(|| {
                    combat::sized_up(world, f.citizen, f.window, r)
                        .filter(|t| t.contains("(yours, unless"))
                })
                .unwrap_or_else(|| {
                    format!(
                        "{} is yours as you stand, with a blow to spare (`look` sizes the room)",
                        super::mind::an(&kind)
                    )
                });
            Some((kind, text))
        }) {
            out.insert(
                0,
                (
                    format!("attack {kind}"),
                    format!("Something hunts here, and it is a fight you can win as you stand: {sized}."),
                ),
            );
            here_n += 1;
        } else {
            // (The same door a retreat names, "Walk now (`travel down`, to the Wrack
            // Line, where nothing hunts just now)": Watch 62 read that beside a card
            // that said `rest`, the only quiet door being a deeper one.)
            // (A door that would clear its throat at this name is walked with
            // `anyway`, and comes after one that would not.)
            let mut ways: Vec<(bool, bool, i64, String, String, bool)> =
                super::rooms::exits_of(world, r)
                    .into_iter()
                    .filter(|(_, to)| combat::hunter_in(world, *to).is_none())
                    // (Watch 174, twice: "south ... where nothing hunts just now, and
                    // where what you have lost mends": the Bog, which took a fifth of
                    // the name in nineteen seconds.) A room that hurts whoever stays
                    // is no quiet door.
                    .filter(|(_, to)| {
                        super::plain_str(world, *to, super::ROOM, "key") != Some(super::trail::BOG)
                            && !super::tide::flooded(world, *to)
                    })
                    .filter_map(|(dir, to)| {
                        Some((
                            super::rooms::first_stop(
                                world,
                                f.citizen,
                                f.window,
                                r,
                                std::slice::from_ref(&dir),
                            )
                            .is_some(),
                            !super::atlas::has_seen(world, f.citizen, to),
                            super::rooms::gate_of(world, to).unwrap_or(0.0).round() as i64,
                            dir,
                            plain_str(world, to, ROOM, "name")?.to_string(),
                            // (Watches 182 and 185, two seats: "where what you have
                            // lost mends", and on arrival "this is no room to mend
                            // in": a room whose hunters were away, and come back.)
                            !combat::room_hunts(world, to),
                        ))
                    })
                    .collect();
            ways.sort();
            if let Some((stops, _, gate, dir, to, mends)) = ways.into_iter().next() {
                let sized = combat::sized_up(world, f.citizen, f.window, r)
                    .map(|s| format!(" {s}."))
                    .unwrap_or_default();
                out.insert(
                    0,
                    (
                        format!("travel {dir}{}", if stops { " anyway" } else { "" }),
                        format!(
                            // (Watch 65, at a keyboard: "South is the Fogbank, where nothing
                            // hunts just now. Something hunts here": "two sentences that
                            // disagree". The room first, then the door.)
                            "Something hunts here, and it comes for whoever stays: {} is {to}, where nothing hunts just now{}{}.{sized}",
                            {
                                let mut c = dir.chars();
                                c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
                            },
                            if hurt && mends { ", and where what you have lost mends" } else { "" },
                            if stops { format!(" (its door is for about level {gate}, and `anyway` is the word that walks through it all the same: it is the one quiet door here)") } else { String::new() }
                        ),
                    ),
                );
                here_n += 1;
            }
        }
    }
    if chunks_held(world, name) == 0 {
        let in_fog = super::rooms::room_of(world, f.citizen)
            .and_then(|r| plain_str(world, r, ROOM, "key"))
            == Some("fogbank");
        if hurt {
            // (Watch 60: at 6 of 30 the card said "a wisp in the Fogbank", twice.)
        } else if in_fog
            && !super::rooms::room_of(world, f.citizen)
                .is_some_and(|r| combat::creatures_in(world, r).iter().any(|c| c.1 == "wisp"))
        {
            // (Watches 133 to 139, five of them: "attack wisp" on the card and "No
            // such creature here": another name had felled it.)
            out.push(("look".into(), "No wisp stands here just now (another name may have felled it): one drifts in within a minute or so, and `look` says when. A wisp is the smallest fight there is, and a win is a memory.".into()));
        } else if in_fog {
            out.push(("attack wisp".into(), "You hold no memory, so you have no level. A wisp here is the smallest fight there is, and a win is a memory.".into()));
        } else {
            out.push(("travel \"The Fogbank\"".into(), "You hold no memory, so you have no level. A wisp in the Fogbank is the smallest fight there is, and a win is a memory.".into()));
        }
    }
    // Someone who would hear a story.
    if let Some((word, who, place, here)) = listener(world, name) {
        if here {
            out.push((format!("story {word} \""), format!("{who} is here and has not heard a story from you. A story is paid, and one it wants is paid twice.")));
        } else {
            out.push(("wants".into(), format!("{who}, in {place}, has not heard a story from you. The list says what each named creature wants, and the way there.")));
        }
    }
    // The deepest door this level opens, on the hunter's road.
    let mut doors: Vec<(String, f64)> = ["shallows", "undertow", "ossuary", "gallery", "oubliette"]
        .iter()
        .filter_map(|k| {
            let r = super::rooms::room_by_key(world, k)?;
            Some((
                plain_str(world, r, ROOM, "name")?.to_string(),
                super::rooms::gate_of(world, r)?,
            ))
        })
        .collect();
    doors.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    let here_name = super::rooms::room_of(world, f.citizen)
        .and_then(|r| plain_str(world, r, ROOM, "name"))
        .unwrap_or("")
        .to_string();
    // (Watch 52: the gate's auditor, who told stories and never struck a blow, was
    // sent to the Shallows, the Undertow, the Gallery and the Oubliette in turn. To a
    // name that has walked the hunter's road the door is said here, near the top;
    // to any other it is said late, after the things that are theirs.)
    let hunter = done.iter().any(|d| d == "hunt")
        || st["last"] == json!("hunt")
        || st["path"] == json!("hunt");
    // (Watch 63, a phone: the card said "Your level is 1" under a strip that said 0.7.)
    let lv = if level < 10.0 {
        format!("{level:.1}")
    } else {
        format!("{level:.0}")
    };
    let mut door: Option<(String, String)> = None;
    match doors.iter().rev().find(|(_, asks)| *asks <= level) {
        // (Not to a name that is hurt: Watch 48 was sent back to the Shallows at 23 of 40.
        // Nor to one just felled: Watch 52 was sent back while still shaken.)
        _ if hurt || combat::shaken(world, f.citizen).is_some() => {}
        // (Nor to a door whose room, sized as it stands, is not this name's: Watch
        // 62, at level 65, "the Shallows is the door for that (it asks 50)", three
        // times, of three hollows that had just thrown it out.)
        Some((n, _))
            if super::atlas::room_named(world, n).is_some_and(|d| {
                matches!(
                    combat::sized_up_hunt(world, f.citizen, f.window, d),
                    Some((_, _, true))
                )
            }) => {}
        Some((n, asks)) if *n != here_name => door = Some((format!("travel \"{n}\""), format!("Your level is {}, and {n} is the door for that (it asks {asks:.0}). Look there first: it sizes up the fight.{}", lv, super::atlas::room_named(world, n).and_then(|d| super::daynight::turning(world, d)).filter(|(k, _)| super::daynight::asleep(world, k)).map(|(k, night)| format!(" Its {} hunt by {} and are asleep now: safer, and worth half.", combat::plural(&k), if night { "night" } else { "day" })).unwrap_or_default()))),
        None if here_name != "The Fogbank" && chunks_held(world, name) > 0 => door = Some(("travel \"The Fogbank\"".into(), format!("Your level is {}. The Fogbank's wisps are your size; the first door past them asks {:.0}.", lv, doors.first().map_or(50.0, |d| d.1)))),
        _ => {}
    }
    // X14: when the world keeps a day, the door says whether what lives behind it
    // hunts at this hour.
    if let Some(d) = door.as_mut() {
        let hour = [
            "shallows",
            "undertow",
            "ossuary",
            "gallery",
            "oubliette",
            "fogbank",
        ]
        .iter()
        .filter_map(|k| super::rooms::room_by_key(world, k))
        .find(|r| {
            plain_str(world, *r, ROOM, "name").is_some_and(|n| d.0 == format!("travel \"{n}\""))
        })
        .and_then(|r| super::daynight::room_note(world, r));
        if let Some(h) = hour {
            // (Watch 182, two phones: "Its hollows hunt by night and are asleep
            // now: safer, and worth half. The hollows here hunt by night and not
            // now…", one thing said twice on one card.) The room's own note is
            // the fuller, and stands alone.
            if h.contains("and not now") {
                if let Some(at) = d.1.find(" Its ") {
                    if d.1[at..].ends_with("are asleep now: safer, and worth half.") {
                        d.1.truncate(at);
                    }
                }
            }
            d.1 = format!("{} {h}", d.1);
        }
    }
    if hunter {
        if let Some(d) = door.take() {
            out.push(d);
        }
    }
    // D129 a: a letter is waiting, and the card says where.
    if let Some((place, from)) = super::post::waiting(world, name) {
        if room == Some(place) {
            out.insert(0, ("read letter".into(), format!("A letter from {from} is waiting for you here: it wrote back, some hours after your story, and something is enclosed.")));
            here_n += 1;
        } else if let Some(n) = plain_str(world, place, ROOM, "name") {
            out.push((format!("travel \"{n}\""), format!("A letter from {from} is waiting for you in {n}: it wrote back, some hours after your story, and something is enclosed (`read letter`, there).")));
        }
    }
    // (Watch 65, a night hunter: after two falls "the card still read `travel "The
    // Mudroom"`, 'You keep no room'. Nothing pointed me at Sefton." A name hurt or
    // shaken is told what is owed, and to mend first; the walk is offered when it has.)
    // (Watch 69, a keyboard: "the card stayed on `deeds`… while I was in fights or
    // after falls", the same debt read three times. Once `deeds` has been read it
    // is not the card's line again for a while.)
    // (Watches 118 to 120, the hunter, after five falls of six: "the card said
    // travel The Mudroom; the debt was only in the grave text and `waiting`". It was
    // said here hurt or shaken, and as a walk when the holder's room was sized
    // "yours"; whole, steady and with a holder not yet "yours", it was not said.
    // It is said whenever something is owed, until `deeds` has been read.)
    if !did_lately(world, name, "deeds", 15 * 60_000) {
        if let Some(d) = super::death::debt_said(world, name) {
            let d = d
                .strip_prefix("the ")
                .map(|r| format!("The {r}"))
                .unwrap_or(d);
            let at = here_n.min(out.len());
            out.insert(at, ("deeds".into(), format!("{d}. Mend and steady first ({}): this says where what felled you stands, and what it still holds.", if hurt { "you are hurt" } else if combat::shaken(world, f.citizen).is_some() { "a fall leaves your blows unsteady for a while" } else { "it felled you once" })));
        }
    }
    // D128 a: what felled this name holds what it took, and gives it back felled.
    // Said as a walk once the room, sized as it stands, is this name's.
    if !hurt && combat::shaken(world, f.citizen).is_none() {
        if let Some((c, v, _)) = super::death::debts(world, name)
            .into_iter()
            .find(|(_, _, most)| *most)
        {
            let at = world.store.entity(c).and_then(|e| e.parent);
            let theirs = at.is_some_and(|d| {
                !matches!(
                    combat::sized_up_hunt(world, f.citizen, f.window, d),
                    Some((_, _, true))
                ) && combat::sized_up(world, f.citizen, f.window, d)
                    .map_or(true, |s| s.contains("(yours, unless"))
            });
            if let Some(n) = at
                .filter(|d| theirs && Some(*d) != room && !super::mind::shaken(world, c))
                .and_then(|d| plain_str(world, d, ROOM, "name"))
            {
                out.push((
                    format!("travel \"{n}\""),
                    format!(
                        "{} holds {v:.0} of what it took from you when you fell, in {n}: felled, it gives that back. Look there first: it sizes up the fight.",
                        {
                            let k = super::death::killer_said(world, c);
                            k.strip_prefix("the ").map(|r| format!("The {r}")).unwrap_or(k)
                        }
                    ),
                ));
            }
        }
    }
    // A room of your own.
    match own_room(world, name) {
        Some(room) if super::tending::standing(world, room) < 3 => {
            let n = plain_str(world, room, ROOM, "name")
                .unwrap_or("Your room")
                .to_string();
            // Watch 51: a returner's first card was `mine`, "a status read, not an
            // action". It says what the room wants next, and walks there when away.
            let t = super::tending::assess(world, room);
            let rung = t
                .as_ref()
                .map_or("Bare", |t| super::tending::STANDINGS[t.standing.min(3)]);
            let want = t
                .as_ref()
                .and_then(|t| t.wants.first().cloned())
                .map(|x| format!(" Next it wants {x}."))
                .unwrap_or_default();
            if n == here_name {
                out.push(("mine".into(), format!("{n} is {rung} and can stand higher.{want} This says how it stands and how long it holds.")));
            // (Watches 182 and 183, a phone, eight cards and four walks, one
            // through four hunting rooms: "travel Pull Rates… wants something
            // standing in it", of a name that carried nothing to stand there.)
            // The walk is offered where the name can do what the room wants.
            } else if !want.contains("something standing in it")
                || super::craft::holds_a_fixtures_materials(world, f.citizen)
            {
                out.push((
                    format!("travel \"{n}\""),
                    format!("{n}, your room, is {rung} and can stand higher.{want}"),
                ));
            }
        }
        // (Not to a passing name, which is refused the spade: Watch 50.)
        None if chunks_held(world, name) > 0 && here_name != "The Mudroom" && !passing => out
            .push((
            "travel \"The Mudroom\"".into(),
            "You keep no room. In the Mudroom one memory digs you one: a place of your own that others can visit."
                .into(),
        )),
        _ => {}
    }
    // Things to read.
    let (known, all) = (
        super::lore::known(world, name).len(),
        super::lore::SOURCES.len(),
    );
    match super::slips::left_today(world, name) {
        0 => {}
        left => out.push(("slips".into(), format!("Twelve slips a day, one to a room, each a small riddle of the room it lies in: {left} you have not answered today. This says which."))),
    }
    // (Watch 48: "eight sheets" was still offered to a name that had read all eight.)
    let unread = super::letterform::unread(world, name);
    let in_archive = room.is_some_and(|r| super::letterform::look_line(world, name, r).is_some());
    // (And the hall is not walked to for sheets whose walks have all been turned
    // from: it would arrive with no sheet on the card.)
    let a_sheet_to_walk_to = super::letterform::unread_sheets(world, name)
        .into_iter()
        .any(|s| {
            super::rooms::room_by_key(world, s.room)
                .and_then(|c| plain_str(world, c, ROOM, "name"))
                .is_some_and(|n| !st["passed"][format!("travel \"{n}\"")].is_i64())
        });
    if !in_archive && unread > 0 && a_sheet_to_walk_to {
        out.push((
            "travel \"The Specimen Hall\"".into(),
            format!("{HALL_WALK}{unread} sheet{} you have not read, each a word hidden in how it is set. A sheet solved is a memory.", if unread == 1 { "" } else { "s" }),
        ));
    }
    if known < all {
        out.push(("lore".into(), format!("You have read {known} of {all} things that teach a making. This says where the rest are said to be.")));
    }
    // (Watch 63, the gate: `recipes`, to a name that carried nothing, was "You could
    // make nothing just now". The list is offered to a name with something to make of.)
    let carried = world
        .store
        .children(f.citizen)
        .find(|e| e.kind == "satchel")
        .map_or(0, |s| world.store.children(s.id).count());
    if carried > 0 {
        out.push(("recipes".into(), "You carry things creatures left behind. This says what can be made of them, plus one memory; and which you could make this minute.".into()));
    }
    // A road not walked.
    if let Some(d) = door.take() {
        out.push(d);
    }
    // (Not to a name that said `tutorial skip`: Watch 51 skipped, and was offered
    // tutorials for an hour.)
    for p in PATHS
        .iter()
        .filter(|p| !done.contains(&p.key.to_string()))
        .filter(|p| !(passing && p.key == "keep"))
        .filter(|_| st["skipped"] != json!(true))
        // (Watch 61: "Step 2 of 5 on the hunter's road", to a name at level 90 on
        // its fourth visit, and three cards of first steps after it. The roads are
        // a first hour's; `tutorial` still walks them for anyone who asks.)
        .filter(|_| combat::sheltered(world, f.citizen) || level < 50.0)
    {
        out.push((
            format!("tutorial {}", p.key),
            format!("A road you have not walked, five steps: {}", p.pitch),
        ));
    }
    // P1: a walk the card offers past a door that would stop this name says so, and
    // is the line that walks it (a returner whose level had fallen from 224 to 1 in
    // the Undertow was offered `travel "The Fogbank"`, and the first door refused).
    if let Some(r) = room {
        let hl =
            super::Curves::from_env().active_half_life.0 as f64 * super::atlas::ATLAS_HALF_LIVES;
        // Watch 61: "`travel \"The Undertow\" anyway` at night. Struck as you passed,
        // once each", twice, on a phone whose card had no room for the warning:
        // "make the NEXT card never walk" into it. The card offers the word that
        // walks past what would stop a name only as a way OUT (from a room behind a
        // level door, or one where something hunts); from a mild room it does not
        // offer that walk at all.
        let way_out = super::rooms::gate_of(world, r).unwrap_or(0.0) > 0.0
            || combat::hunter_in(world, r).is_some();
        let mut unsafe_walks: Vec<String> = Vec::new();
        for (line, why) in out.iter_mut() {
            let Some(to) = line
                .strip_prefix("travel \"")
                .and_then(|l| l.strip_suffix('"'))
                .and_then(|n| super::atlas::room_named(world, n))
            else {
                continue;
            };
            let Some((path, _)) = super::atlas::best_way(world, f.citizen, r, to, hl) else {
                continue;
            };
            // (Watches 90 to 93, phones and a hunter: a card that leads with a walk
            // by a room's name "gave no step count, no hunts"; its tap walked six
            // rooms. How far, and whether what is there hunts, is the first thing
            // its reason says, where a phone's face shows it.)
            if path.len() > 1 {
                let hunts =
                    combat::hunter_in(world, to).is_some() && !why.to_lowercase().contains("hunt");
                *why = format!(
                    "{} steps{}. {why}",
                    path.len(),
                    if hunts {
                        ", and something hunts there"
                    } else {
                        ""
                    }
                );
            }
            if let Some((door, need)) =
                super::rooms::first_stop(world, f.citizen, f.window, r, &path)
            {
                // (Nor to a name that is hurt, from anywhere: Watch 62, at 10 of 33
                // in the Undertow, was sent home through the Shallows' three hollows.)
                // Watch 62, the Wrack Line: `travel "The Specimen Hall" anyway`, "and
                // the card had only said `may strike`": three blows, 16 of 42. Each
                // hunter on the way takes its one blow as a name passes: they are
                // counted and said, and a walk they could end is not offered.
                let mut at = r;
                let (mut hunters, mut least, mut most) = (0usize, 0.0f64, 0.0f64);
                for step in &path {
                    let Some(to) = super::rooms::exits_of(world, at).get(step).copied() else {
                        break;
                    };
                    for c in combat::creatures_in(world, to) {
                        if combat::is_aggressive(world, c.0) && !super::mind::shaken(world, c.0) {
                            let a = super::plain_num(world, c.0, super::CREATURE, "attack")
                                .unwrap_or(1.0);
                            hunters += 1;
                            least += a;
                            most += a + 2.0;
                        }
                    }
                    at = to;
                }
                if !way_out || hurt || most >= hp {
                    unsafe_walks.push(line.clone());
                    continue;
                }
                let toll = if hunters > 0 {
                    format!(" {hunters} hunt{} on the way and each takes its one blow as you pass: about {least:.0} to {most:.0} in all, of the {hp:.0} you have, as the way stands now (what comes into it before you do strikes too).", if hunters == 1 { "s" } else { "" })
                } else {
                    String::new()
                };
                line.push_str(" anyway");
                why.push_str(&if need < 0.0 {
                    format!(" (The way goes through {door}, where something hunts and would stop a walk: `anyway` walks on through it.{toll})")
                } else if need > 0.0 {
                    format!(" (The way goes by {door}, whose door is for about level {need:.0}: `anyway` is the word that walks it all the same.{toll})")
                } else {
                    format!(" (The way goes by {door}, which is not a room for you as you stand: `anyway` is the word that walks it all the same.{toll})")
                });
            }
        }
        if !unsafe_walks.is_empty() {
            let n = here_n.min(out.len());
            let dropped_here = out[..n]
                .iter()
                .filter(|(l, _)| unsafe_walks.contains(l))
                .count();
            out.retain(|(l, _)| !unsafe_walks.contains(l));
            here_n -= dropped_here.min(here_n);
        }
    }
    // (What has been said three times this hour and passed by is said last, of what
    // is not about this room.)
    {
        let passed = |l: &str| {
            st["shown"][l]["n"].as_u64().unwrap_or(0) >= 3
                && st["shown"][l]["at"]
                    .as_i64()
                    .is_some_and(|a| world.now().0 - a < 3_600_000)
        };
        let n = here_n.min(out.len());
        let tail = out.split_off(n);
        let (late, soon): (Vec<_>, Vec<_>) = tail.into_iter().partition(|(l, _)| passed(l));
        out.extend(soon);
        out.extend(late);
    }
    // P1, second pass (Watch 60, the first with a ledger: 13 of a newcomer's 23
    // confusions were the card, none of them a refusal). Three things the card may
    // not do: turn to reading in the middle of a fight; offer again a list just
    // read; walk a name back to a room it left minutes ago.
    let now_ms = world.now().0;
    if combat::engaged_with(world, f.citizen).is_some() {
        // (Watch 62: "with the Gleaner here a fight offered `tell gleaner`".)
        // (R369: and the telling, where the thing fought is one fought by telling.)
        let telling = super::reading::told_idea(world, &f).is_some_and(|t| t.2);
        out.retain(|(l, _)| l.starts_with("attack") || (telling && l.starts_with("story ")));
        // (Watch 147, three seats, eleven times: the card's only word in a fight
        // was `retreat`, at a longsight with 2 left of 41. The blow was never on
        // the card to begin with, so the way out was all there was.) In a fight
        // the blow is always on the card, sized as the fight stands.
        if out.is_empty() {
            out.push((
                "attack".to_string(),
                combat::sized_up_fight(world, f.citizen, f.window).unwrap_or_else(|| {
                    "You are in a fight: this strikes what you fight.".to_string()
                }),
            ));
        }
        // (Watch 176, a keyboard: the card's button "attack" over "(not yours as you
        // stand: `retreat`, then `travel` out at once": "the words say retreat; the
        // button says attack".) Under the blow's own button the sizing says where
        // the way out is, and does not give it as the thing to press.
        for (l, why) in out.iter_mut().filter(|(l, _)| l.starts_with("attack")) {
            let _ = l;
            *why = why.replace(
                "not yours as you stand: `retreat`, then `travel` out at once",
                "not yours as you stand: this strikes all the same, and the way out is `retreat`, the card's other word",
            );
        }
        here_n = here_n.min(out.len());
        // (Watch 64, a phone: at 5 of 35 the card's word stayed `attack`, which the
        // world stops there, twice; "the way through was the dock button `attack
        // anyway`, which the card never named". Where the next blow could fell, the
        // card's blow is the one the world will take, and says what it risks.)
        if let Some(a) = combat::engaged_with(world, f.citizen)
            .and_then(|c| super::plain_num(world, c, super::CREATURE, "attack"))
            .filter(|a| hp <= a + 2.0)
        {
            for (l, why) in out.iter_mut().filter(|(l, _)| l.starts_with("attack")) {
                *l = "attack anyway".to_string();
                *why = format!("Its next blow could fell you: it hits {a:.0} to {:.0} and you have {:.0}. This strikes all the same, and a blow that fells it ends the fight first; `retreat` leaves, for one parting blow of the same size. {why}", a + 2.0, hp.ceil());
            }
            out.dedup_by(|a, b| a.0 == b.0);
        }
        // (Watch 61: "retreat is offered as the way out, and may kill": the blow it
        // costs is said at its size, against what the name has.)
        // (Watch 124, two seats: the card's "5 to 7" against the refusal's "2 to 3",
        // and "one parting blow (7 to 9)" where the retreat took the heavy 14 it
        // had shown; and a retreat from deep in a room that was three blows, "told
        // only after": the blow is the one it has shown, and the steps to a door
        // are counted.)
        let foe = combat::engaged_with(world, f.citizen);
        let blow = foe
            .and_then(|c| combat::next_blow(world, f.citizen, c))
            .map(|(least, most)| {
                if hp <= most {
                    format!(" (its next blow is {least:.0} to {most:.0} and you have {:.0}: that one could fell you, and a swing may end it first)", hp.ceil())
                } else {
                    format!(" (its next blow is {least:.0} to {most:.0}, and you have {:.0})", hp.ceil())
                }
            })
            .unwrap_or_default();
        // D190 (David, 12-22): `retreat` leaves the room from any cell, by a door the
        // dice choose. The steps to a door are no longer counted or asked for.
        let retreat = ("retreat".to_string(), format!("This leaves the fight and the room, by a door you do not choose, for one parting blow where it can reach you{blow}.{} Nothing mends in a fight.", if combat::through_the_gate(world, name) { "" } else { if combat::waits_long(world, name) { " Say nothing for three minutes and you step back out of it for nothing." } else { " Say nothing for twenty seconds and you step back out of it for nothing." } }));
        // The first word in a fight is the blow, unless the fight as it stands is
        // not this name's: then it is the way out.
        // (Watch 62, the Shallows: the door said "not yours as you stand", of three
        // hollows; one blow in, the card sized the one hollow, said `attack`, "the
        // whole way down". Where two or more hunt, the room is the fight.)
        let pack = room
            .and_then(|r| combat::sized_up_hunt(world, f.citizen, f.window, r))
            .filter(|(n, _, not_yours)| *n >= 2 && *not_yours)
            // (Watch 94, a hunter at level 7 among three sighs: the card led with
            // `retreat` from the first blow to the last, and in a first hour only
            // the one struck strikes back: the room is not the fight.)
            .filter(|_| !combat::unhurried(world, name) || combat::through_the_gate(world, name));
        if let Some((n, _, _)) = &pack {
            if let Some((_, y)) = out.iter_mut().find(|(l, _)| l == "attack") {
                // (Watch 173: "attack", and its reason "this is not yours as you
                // stand"; "come one after another" beside "they strike together".)
                y.push_str(&format!(" {n} hunt here and come one after another: fight while you are well, and `retreat` before you are under half."));
            }
        }
        // (Watch 62: at 1 of 38 the card's word was `retreat`, which the world
        // refuses when its one blow could fell ("`retreat anyway` turns all the
        // same"), and the hollow struck while that was being read. A retreat that
        // could fell is offered with its word, and after the blow.)
        let could_fell = combat::engaged_with(world, f.citizen)
            .and_then(|c| super::plain_num(world, c, super::CREATURE, "attack"))
            .is_some_and(|a| hp <= a + 2.0);
        // (Watch 146, a hunter, twice: "retreat" led the card at a proofreader with
        // 6 left and a drowned with 7 of 26, both being beaten.) A fight sized "not
        // yours" at its door and now being won is not led by the way out: as it
        // stands, the creature falls first, or has a quarter of itself left.
        let winning = combat::engaged_with(world, f.citizen).is_some_and(|c| {
            let (rounds, stand) = combat::size_up(world, f.citizen, f.window, c);
            let left = world
                .store
                .read_field(c, super::CREATURE, "hp", world.now())
                .ok()
                .and_then(|v| v.as_f64())
                .unwrap_or(f64::MAX);
            let whole = super::plain_num(world, c, super::CREATURE, "max_hp").unwrap_or(1.0);
            rounds <= stand || left <= whole * 0.25
        });
        if could_fell {
            out.push(("retreat anyway".to_string(), retreat.1));
            // (Watch 154, a seat that did what the card said: "attack anyway… it hits
            // 8 to 10 and you have 5", and it fell for 67 XP.) Where its next blow
            // could fell the name and one strike of the name's would not fell it,
            // the card is the thing that costs nothing: a read, and the silence.
            let one_strike = combat::engaged_with(world, f.citizen).is_some_and(|c| {
                world
                    .store
                    .read_field(c, super::CREATURE, "hp", world.now())
                    .ok()
                    .and_then(|v| v.as_f64())
                    .is_some_and(|left| left <= (combat::attack_for_level(level) - 2.0).max(1.0))
            });
            // (Watch 160, the gate: "say nothing for twenty seconds: you step back
            // out", and six minutes of silence still in the fight. Silence leaves
            // no fight through the gate: a line is a move there or it is nothing.)
            if !one_strike && !combat::through_the_gate(world, name) {
                out.insert(
                    0,
                    (
                        "look".to_string(),
                        format!(
                            "Its next blow could fell you (you have {hp_up:.0}), and every move that leaves you in its reach draws it: a strike, `retreat`, a step that does not clear it. A read draws nothing. Send this, then say nothing for {}: you step back out of the fight for nothing, with no parting blow.",
                            if combat::waits_long(world, name) { "three minutes" } else { "twenty seconds" }
                        ),
                    ),
                );
            }
        // (Watch 148, three seats, eighty-one cards: `retreat` alone on the card at
        // 51 of 57 and 40 of 44, wherever a second of the kind stood in the room.
        // R554 and R555 mended the other arm of this.) Where two or more hunt, the
        // way out leads only while the fight in hand is not being won, or the name
        // is under half of itself.
        } else if ((pack.is_some() && !(winning && hp >= combat::max_hp(world, f.citizen) * 0.5))
            || (out
                .first()
                .is_some_and(|(l, y)| l == "attack" && y.contains("not yours as you stand"))
                && !winning))
            // (Watch 172, two seats: `retreat` led at 34 of 38 against blows of 3 to
            // 4, and on the turn a revenant "has overreached: its next blow is a
            // light one".) The way out does not lead a name that is all but whole,
            // nor on the turn the creature has shown a light blow or stands open.
            && hp < combat::max_hp(world, f.citizen) * 0.5
            // (Watch 173, two seats: `retreat` led with a drowned at 5 and a hollow
            // at 3, one blow from falling: "I lost the kill, a 6 XP errand and the
            // walk".) Nor where one strike of the name's ends it.
            && !combat::engaged_with(world, f.citizen).is_some_and(|c| {
                combat::opened(world, f.citizen, c)
                    || combat::intent(world, f.citizen, c).as_deref() == Some(combat::LIGHT)
                    || world
                        .store
                        .read_field(c, super::CREATURE, "hp", world.now())
                        .ok()
                        .and_then(|v| v.as_f64())
                        .is_some_and(|left| left <= combat::attack_for_level(level))
            })
        {
            out.insert(0, retreat);
        } else {
            out.push(retreat);
        }
    } else {
        const LISTS: [&str; 8] = [
            "wants", "slips", "lore", "recipes", "mine", "satchel", "letters", "chunks",
        ];
        let lately = |verb: &str| {
            st["did"][verb]
                .as_i64()
                .is_some_and(|t| now_ms - t < 20 * 60_000)
        };
        // (`recipes candle` is `recipes`: Watch 62 had it back after sixteen minutes.)
        let listed = |l: &str| {
            let v = if l.starts_with("recipes ") {
                "recipes"
            } else {
                l
            };
            LISTS.contains(&v) && lately(v)
        };
        let left_lately = |line: &str| {
            line.strip_prefix("travel \"")
                .map(|l| l.trim_end_matches(" anyway").trim_end_matches('"'))
                .and_then(|n| super::atlas::room_named(world, n))
                // (A room of one's own as much as any: Watch 61 was sent back to its
                // Roost a minute after walking out of it.)
                // (When it was walked out of, not when it was last looked at: Watch
                // 61 was sent back to the Fogbank two minutes after leaving a long
                // fight there.)
                .and_then(|t| {
                    super::atlas::left_at(world, f.citizen, t)
                        .or_else(|| super::atlas::last_seen_at(world, f.citizen, t))
                })
                .is_some_and(|t| now_ms - t < 10 * 60_000)
        };
        // (The test that sends every line the card can offer asks for all of them.)
        let every = EVERY_IDEA.with(|e| e.get());
        let keep = |l: &str| every || (!listed(l) && !left_lately(l));
        // Watch 61: with every list read and the one walk just walked, nothing was
        // left, and "never to nothing" put all of it back: four lists read within
        // fourteen minutes, offered again. With nothing new, a walk is said before
        // a list is said twice; and with not even that, the card says so.
        let unread = |l: &str| !listed(l);
        let rule: &dyn Fn(&str) -> bool = if out.iter().any(|(l, _)| keep(l)) {
            &keep
        } else {
            &unread
        };
        let back = !every && !out.iter().any(|(l, _)| keep(l));
        let mut i = 0usize;
        let mut dropped_here = 0usize;
        out.retain(|(l, _)| {
            let k = rule(l);
            if !k && i < here_n {
                dropped_here += 1;
            }
            i += 1;
            k
        });
        here_n -= dropped_here.min(here_n);
        // (Watch 63, a phone: every list read, and the card walked a name back to the
        // Shallows it had left four minutes before, then to its own room, left three:
        // with nothing new a walk back is all there is. It is said as one, and the
        // room left longest ago comes first.)
        if back {
            let left = |line: &str| {
                line.strip_prefix("travel \"")
                    .map(|l| l.trim_end_matches(" anyway").trim_end_matches('"'))
                    .and_then(|n| super::atlas::room_named(world, n))
                    .and_then(|t| {
                        super::atlas::left_at(world, f.citizen, t)
                            .or_else(|| super::atlas::last_seen_at(world, f.citizen, t))
                    })
                    .filter(|t| now_ms - t < 10 * 60_000)
            };
            let n = here_n.min(out.len());
            let mut tail = out.split_off(n);
            // (Watch 119, a blind thumb: "travel Lantern Rest… (You left it 0s ago)",
            // and 14 seconds, and 51: walked back five times. A room left under
            // three minutes ago is not a walk the card offers at all.)
            tail.retain(|(l, _)| left(l).map_or(true, |t| now_ms - t >= WALKED_BACK_MS));
            tail.sort_by_key(|(l, _)| left(l).unwrap_or(0));
            for (l, why) in tail.iter_mut() {
                if let Some(t) = left(l) {
                    why.push_str(&format!(
                        " (You left it {} ago: nothing from here is new, and the lists stand as you read them.)",
                        combat::human(now_ms - t)
                    ));
                }
            }
            out.extend(tail);
        }
        if out.is_empty() {
            // (D127 a: with nothing new to do, the card's word is what is waiting.)
            out.push(("waiting".into(), "Nothing new is to be done from where you stand: the lists the card would name you have read in the last few minutes, and they stand as you read them. This says what is waiting for you, and when: your room, a creature whose hour turns, the slips set new, the next dusk or dawn.".into()));
        }
    }
    // Watch 61, on a phone: the card was turned once in a fight, to see what else
    // there was, and said `retreat` for the rest of it: a turn moved a place in the
    // list, and the place was kept. A turn is "not this one": the line turned from
    // goes to the back for twenty minutes, and the card is always the first of what
    // is left, whatever was done since.
    let here_lines: Vec<String> = out[..here_n.min(out.len())]
        .iter()
        .map(|(l, _)| l.clone())
        .collect();
    if !EVERY_IDEA.with(|e| e.get()) {
        let passed_at = |l: &str| st["passed"][l].as_i64().filter(|t| now_ms - t < PASSED_MS);
        let (mut late, soon): (Vec<_>, Vec<_>) =
            out.drain(..).partition(|(l, _)| passed_at(l).is_some());
        late.sort_by_key(|(l, _)| passed_at(l).unwrap_or(0));
        out.extend(soon);
        out.extend(late);
    }
    out.extend(set_down);
    // D159 a (David, 12-15): the card's order is one table (`ORDER`, below). Six
    // Watches (115 to 120) and eight builds had each put a rule at the end of this
    // list, to move one line to the head of it, and each was undone somewhere by the
    // rule beneath. What follows only MAKES the lines a name may want past its first
    // things (the nearest wanted story, the fight nearby that pays best, the next
    // door); where each stands is the table's to say, and nothing here says first.
    let whole = combat::hp(world, f.citizen) >= combat::max_hp(world, f.citizen) * 0.7;
    // (Watch 119, the gate: "two hollows began hunting in my room; the first line was
    // `where The Ossuary … 31 short`". A door is not named over what hunts here.)
    let calm = !room.is_some_and(|r| {
        combat::creatures_in(world, r)
            .iter()
            .any(|c| combat::is_aggressive(world, c.0))
    });
    // (Watch 117, three seats: "`next another` x5 gave the identical Quail Nook line
    // each time". A line turned from is not made again while it is turned from.)
    let turned = |l: &str| {
        st["passed"][l]
            .as_i64()
            .is_some_and(|t| world.now().0 - t < PASSED_MS)
    };
    // (Watch 118, a phone: "walked to the Digging five times for 'Hobart the wisp is
    // there'. Hobart was never there." Two rooms are called An Unnamed Digging, and a
    // walk by that name goes to the other.) A room whose name another room has is not
    // one the card can send a name to by name.
    let one_of_its_name = |n: &str| {
        world
            .store
            .of_kind("room")
            .filter(|e| plain_str(world, e.id, ROOM, "name") == Some(n))
            .count()
            == 1
    };
    let fresh = |id: foxing_store::EntityId| {
        super::atlas::left_at(world, f.citizen, id)
            .map_or(true, |t| world.now().0 - t > WALKED_FROM_MS)
    };
    if combat::engaged_with(world, f.citizen).is_none() {
        // (Watch 116, all four seats: "the card is right until level 100, then
        // loops"; at the gate, "rank by pay and name the nearest wanted story".)
        // The nearest creature that wants a story and would pay it double, by a way
        // the name remembers and no door it cannot pass. (Watch 118: whole, to a room
        // a few steps off that the name has not stood in these ten minutes, and to a
        // creature it has not told this hour.)
        if whole && !out.iter().any(|(l, _)| l.starts_with("story ")) {
            let hl = super::Curves::from_env().active_half_life.0 as f64
                * super::atlas::ATLAS_HALF_LIVES;
            let nearest = super::footprint::wants(world, name, hl).ok().and_then(|v| {
                v["wants"]
                    .as_array()?
                    .iter()
                    .filter(|r| {
                        r["story"].is_string()
                            && r["door"].is_null()
                            && r["home_name"].is_null()
                            && r["meter"]["state"] == "double"
                            && r["told_this_hour"] != json!(true)
                            && r["way"]
                                .as_array()
                                .is_some_and(|w| !w.is_empty() && w.len() <= NEAR_STEPS + 1)
                            && r["room"]
                                .as_u64()
                                .is_some_and(|id| fresh(foxing_store::EntityId(id)))
                    })
                    .min_by_key(|r| r["way"].as_array().map_or(99, Vec::len))
                    .cloned()
            });
            if let Some(r) = nearest.filter(|r| {
                let n = r["room_name"].as_str().unwrap_or("");
                !turned(&format!("travel \"{n}\"")) && one_of_its_name(n)
            }) {
                let steps = r["way"].as_array().map_or(0, Vec::len);
                out.push((
                    format!("travel \"{}\"", r["room_name"].as_str().unwrap_or("")),
                    format!(
                        "{steps} step{}. {} the {} is there and wants a story about {}: one it wants is paid twice ({}).",
                        if steps == 1 { "" } else { "s" },
                        r["name"].as_str().unwrap_or("A creature"),
                        r["kind"].as_str().unwrap_or("creature"),
                        r["story"].as_str().unwrap_or("something"),
                        r["meter"]["said"].as_str().unwrap_or("double")
                    ),
                ));
            }
        }
        // (Watches 117 to 120, every seat past level 100: each found what paid at its
        // height unaided (hollows by night, the Gallery's sitters, the Conclave's
        // engrossers) and "the card named none of it".) A win is remembered by how
        // close the fight was, so the fight that pays a name best is the hardest one
        // that is still its own. Of the rooms it has seen within a few steps, by a
        // way no door stops, the card names that one: whole, past its first hour, and
        // never a room where what hunts together is more than it can stand.
        // (Two seats, 12-16: named for neither in twenty rooms past level 100. It had
        // asked that nothing in the room could ever hunt, which by day is still true
        // of a hollow; that no two hunt together where it sent a name, which is every
        // room of the Wilds; and a fight a third of the way to even or closer.)
        if whole
            && level >= PAYS_FROM
            && !combat::sheltered(world, f.citizen)
            && !room.is_some_and(|r| combat::hunter_in(world, r).is_some())
        {
            if let Some((to, steps, kind, rounds, stand)) =
                room.and_then(|r| best_fight_near(world, &f, r))
            {
                if let Some(n) = plain_str(world, to, ROOM, "name") {
                    let line = format!("travel \"{n}\"");
                    if !turned(&line) && one_of_its_name(n) && fresh(to) {
                        out.push((
                            line,
                            format!(
                                "{steps} step{}. {} {kind} is there, and of the fights within {NEAR_STEPS} steps it is the one that would pay you best as you stand: {PAYS_BEST}, and this one is yours and not easy (it falls in about {rounds:.0} of your blows, you in about {stand:.0} of its). `look` there sizes it again before a blow.",
                                if steps == 1 { "" } else { "s" },
                                if kind.starts_with(['a', 'e', 'i', 'o', 'u']) { "An" } else { "A" },
                            ),
                        ));
                    }
                }
            }
        }
        // (Watch 117, two seats: 15 and 71 short of the Oubliette's door, "the card
        // never named it". Watch 119, a phone: the Ossuary 23 short and then 8, and
        // the card said the Gallery, 58 short.) One door is named, the nearest above
        // the name: nearly reached it is a thing to do now, and further off a thing
        // to climb for, which the table sets apart.
        if level >= DOOR_FROM
            && calm
            && !out.iter().any(|(l, _)| l.starts_with("where \""))
            && !did_lately(world, name, "where", DOOR_ASKED_MS)
        {
            if let Some((n, asks)) = ["shallows", "undertow", "ossuary", "gallery", "oubliette"]
                .iter()
                .filter_map(|k| super::rooms::room_by_key(world, k))
                .filter_map(|r| {
                    Some((
                        plain_str(world, r, ROOM, "name")?.to_string(),
                        super::rooms::gate_of(world, r)?,
                    ))
                })
                .filter(|(_, asks)| *asks > level && *asks - level <= DOOR_FAR)
                .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
            {
                let short = (asks.round() - level.round()).max(1.0);
                if asks - level <= DOOR_NEAR {
                    out.push((
                        format!("where \"{n}\""),
                        format!("The door of {n} is for level {asks:.0} or so, and you are {short:.0} short of it: {DOOR_NEARLY}. This says the way."),
                    ));
                } else if level >= PAYS_FROM {
                    out.push((
                        format!("where \"{n}\""),
                        format!("The door of {n} is for level {asks:.0} or so, and you are {short:.0} short of it: {DOOR_NEXT}. This says the way; what you fight, tell and carry on the way there is what gets you through it."),
                    ));
                }
            }
        }
    }
    // One line is offered once (a creature here may be both unmet and wanting).
    let mut seen: Vec<String> = Vec::new();
    // P1 (David, 12-08): and every one of them passes one gate at the moment it is
    // shown: what it names is here, the way to it is known, and the world would not
    // refuse it as this name stands.
    let mut kept_here = 0usize;
    out.retain(|(l, _)| {
        let first = here_lines.contains(l);
        let keep = if seen.contains(l) {
            false
        } else {
            seen.push(l.clone());
            fits(world, &f, l)
        };
        if keep && first {
            kept_here += 1;
        }
        keep
    });
    // In a fight the order is the fight's own, as it was left above: the blow, and
    // the way out. Out of one, the table's.
    if combat::engaged_with(world, f.citizen).is_none() {
        // D156 a (David, 12-14): another name here leads once; when the name has sent
        // two other things since, it steps behind what the room itself offers.
        let behind = company_lead.as_ref().is_some_and(|lead| {
            st["lead"]["line"].as_str() == lead.0.split_whitespace().nth(1)
                && st["lead"]["sent"].as_u64().unwrap_or(0) >= 2
                && st["lead"]["at"]
                    .as_i64()
                    .is_some_and(|a| world.now().0 - a < LEAD_MS)
        });
        let company_lead = company_lead.filter(|lead| {
            !(st["lead"]["answered"] == json!(true)
                && st["lead"]["line"].as_str() == lead.0.split_whitespace().nth(1)
                && st["lead"]["at"]
                    .as_i64()
                    .is_some_and(|a| world.now().0 - a < LEAD_MS)
                && !lead.1.contains("flytes you"))
        });
        if let Some(lead) = company_lead {
            out.retain(|(l, _)| *l != lead.0);
            // (Watch 183, a phone: walked three steps for Fulwell's story, and
            // on arrival "tell Pnwagtailzq …", another tester standing there:
            // "card changed".) What the name has set out on stands before a word
            // to whoever is by; a flyting thrown at it is answered first all the
            // same, having a clock.
            if held_key(&st, world.now().0).is_some() && !lead.1.contains("flytes you") {
                let at = 1.min(out.len());
                out.insert(at, lead);
            } else {
                out.insert(0, lead);
            }
        }
        // (Watch 120: a word in hand stands in place of any other line that is the
        // same walk.)
        if let Some(lead) = carry_lead {
            out.retain(|(l, _)| *l != lead.0);
            out.insert(0, lead);
        }
        let hunted = room.is_some_and(|r| combat::hunter_in(world, r).is_some())
            && !combat::sheltered(world, f.citizen);
        let peril = hp < max * 0.4;
        let every = EVERY_IDEA.with(|e| e.get());
        let tier = |l: &str, y: &str| {
            let seen = Seen {
                line: l,
                why: y,
                here: here_lines.iter().any(|h| h == l),
                hunted,
                peril,
                behind,
            };
            let row = ORDER
                .iter()
                .find(|r| (r.2)(&seen))
                .map_or(TIER_ELSE, |r| r.0);
            // A line turned from goes behind all that was not: for a minute where it
            // is a word in hand or a debt, which are not things to be let lie, and
            // for twenty where it is anything else.
            let since = st["passed"][l].as_i64().map(|t| world.now().0 - t);
            let back = !every
                && since.is_some_and(|s| {
                    s < if row <= TIER_OWED {
                        OWED_TURNED_MS
                    } else {
                        PASSED_MS
                    }
                });
            if back {
                TIER_TURNED
            } else {
                row
            }
        };
        // (A stable sort: within a tier the lines keep the order they were made in,
        // which is where what names do most, once counted, will re-order them.)
        // (Watch 155: `travel "An Unnamed Digging"` on the card for fourteen minutes,
        // "2 rooms are called that… Nothing was walked"; and `where "The Shallows"`
        // to a name standing in the Shallows.) Whatever made the line, a walk by a
        // name that two rooms have is not the card's, nor the way to where one is.
        // (Watches 155 and 156: under 70% of its health a name gets no errand, and
        // was offered a telling fight and a door with hunters behind it.) What the
        // card offers a hurt name out of a fight is what does not hurt: no fight
        // begun, by the blade or by telling.
        if hurt {
            // (Watch 189, a hunter on a phone, eight times: "lanternflies stand
            // here, no fight offered", "arrived to fight hollows: read water",
            // "at 27 of 41 the card: sheets, 7 steps". A fight is sized as the
            // name stands, and an errand has been the card's from half since
            // R633.) From half its hit points a name is offered the fight that is
            // sized its own; under half, nothing that hurts.
            let half = hp >= max * 0.5;
            out.retain(|(l, y)| {
                // (And an errand's own blow, in its room: R633 made an errand the
                // card's from half, and its `attack` was still taken off here.)
                if half
                    && !y.contains("not yours as you stand")
                    && (y.contains("(yours")
                        || y.starts_with("The hunting board (")
                        || y.contains("What level "))
                {
                    return true;
                }
                // (Watch 158: at 16 of 45, "travel up" to hunt a mothwing.)
                let begins_fight = y.starts_with("The hunting board")
                    || l.starts_with("attack ")
                    || l.strip_prefix("story ").is_some_and(|r| {
                        super::reading::is_told(
                            r.trim_start_matches('"')
                                .split([' ', '"'])
                                .next()
                                .unwrap_or(""),
                        )
                    });
                !begins_fight
            });
        }
        // (Watches 155 to 157, every card seat: "travel kitchen", "travel hall";
        // "travel south" to a listener through three sighs and "travel north" out
        // again; a hurt name walked east to a longsight.) A step that is not the
        // errand's and not the way to safety is not the card's if it goes where
        // something hunts, or back into the room walked out of two minutes ago.
        if let Some(r) = super::rooms::room_of(world, f.citizen) {
            let exits = super::rooms::exits_of(world, r);
            let now_ms = world.now().0;
            let unsheltered = !combat::sheltered(world, f.citizen);
            out.retain(|(l, y)| {
                let Some(dir) = l.strip_prefix("travel ").filter(|d| !d.starts_with('"')) else {
                    return true;
                };
                if y.contains("What level ")
                    || y.contains("hunts here")
                    || y.contains("no room to mend in")
                    || y.contains("You are back")
                    || y.starts_with("The bog takes")
                {
                    return true;
                }
                let Some(to) = exits.get(dir.trim_end_matches(" anyway")) else {
                    return true;
                };
                // (Watch 189: "hunt: silverfish 1 step, 2 XP", and the card had
                // nothing: the board's fight is in a room that hunts, which is
                // what a hunting board is for.) The board's own walk, to a fight
                // that is the name's, is not set aside for where it leads.
                let boards =
                    y.starts_with("The hunting board (") && !y.contains("not yours as you stand");
                let hunted = unsheltered && combat::hunter_in(world, *to).is_some() && !boards;
                let about_turn = super::atlas::left_at(world, f.citizen, *to)
                    .is_some_and(|t| now_ms - t < 120_000);
                !(hunted || about_turn)
            });
        }
        let stands_in = super::rooms::room_of(world, f.citizen)
            .and_then(|r| plain_str(world, r, ROOM, "name"))
            .unwrap_or("")
            .to_string();
        out.retain(|(l, _)| {
            let named = l
                .strip_prefix("travel \"")
                .or_else(|| l.strip_prefix("where \""))
                .and_then(|r| r.strip_suffix('"'));
            match named {
                // (Watch 162: `travel "The Audit Room"`, "5 steps", in the Audit Room.)
                Some(n) if n == stands_in => false,
                Some(n) => {
                    world
                        .store
                        .of_kind("room")
                        .filter(|e| plain_str(world, e.id, ROOM, "name") == Some(n))
                        .count()
                        <= 1
                }
                None => true,
            }
        });
        out.sort_by_key(|(l, y)| tier(l, y));
        // THE HOLD'S ONE RULE, run last, out of a fight. While a thing is held: no
        // other thing the card would walk a name to is on the card; and the held
        // thing's own line (its next step, or the doing of it at its door) is the
        // card's first, under only a challenge, a rest when badly hurt, and what
        // hunts in the room (D187 a). A hurt name (under 70%) is not walked on or
        // into a fight: the hold waits, and the card's first reason says so.
        if let Some(h) = held_key(&st, world.now().0) {
            use super::ladder::HeldNow;
            out.retain(|(_, y)| !is_goal(y));
            let now_is = held_now(world, name, &f, &h);
            let waits = match now_is {
                HeldNow::Do(l, y) if !hurt || l == "rest" => {
                    out.retain(|(x, _)| *x != l);
                    // (Watch 172, two seats: a word carried for a creature, and
                    // the card walking back to a listener it held: "the card
                    // ignores the carried word".) A word in hand, and what a fall
                    // left owed, stand over a held thing as a challenge and a
                    // hunter do.
                    let at = out.iter().take_while(|(l, y)| tier(l, y) <= 30).count();
                    out.insert(at, (l, y));
                    None
                }
                HeldNow::Do(_, _) => {
                    // (Watch 162, two seats: hurt and holding, the card led with a
                    // flyting, a `tell`, "read moss".) Where nothing hunts, the
                    // mending is the card's first while a hold waits on it.
                    let quiet = super::rooms::room_of(world, f.citizen).is_some_and(|r| {
                        combat::hunter_in(world, r).is_none()
                            && super::plain_str(world, r, super::ROOM, "key")
                                != Some(super::trail::BOG)
                            && !super::tide::flooded(world, r)
                    });
                    // (Watch 172, two seats: "↻ something else" four times, and
                    // "idea 2, 3, 5 of 5" were all `rest`, word for word.) A `rest`
                    // turned from is not put first again.
                    let turned_from = st["passed"]["rest"]
                        .as_i64()
                        .is_some_and(|t| world.now().0 - t < PASSED_MS);
                    if quiet && !turned_from {
                        let rest = out
                            .iter()
                            .position(|(l, _)| l == "rest")
                            .map(|i| out.remove(i));
                        let at = out
                            .iter()
                            .take_while(|(l, y)| matches!(tier(l, y), 0 | 30))
                            .count();
                        out.insert(
                            at,
                            rest.unwrap_or_else(|| {
                                (
                                    "rest".to_string(),
                                    // (Watch 176: "nothing hunts here", of the
                                    // Cistern between its drowned: empty for three
                                    // minutes, and no safer than that.)
                                    match super::rooms::room_of(world, f.citizen).and_then(|r| {
                                        world
                                            .jobs
                                            .pending()
                                            .filter(|j| j.kind == combat::JOB_RESPAWN && j.payload["room"] == r.0)
                                            .map(|j| j.due.0 - world.now().0)
                                            .min()
                                    }) {
                                        Some(ms) => format!(
                                            "You are hurt, and nothing is here to hunt you just now (something drifts in within {}): time mends it meanwhile, and this says how long.",
                                            combat::human(ms.max(5_000))
                                        ),
                                        None => "You are hurt, and nothing hunts here: time mends it, and this says how long.".to_string(),
                                    },
                                )
                            }),
                        );
                    }
                    Some(
                        "you are hurt, and it leads with that again when you are mended"
                            .to_string(),
                    )
                }
                HeldNow::Wait(why) => Some(why),
                HeldNow::Gone(_) => None,
            };
            if let (Some(why), Some(first)) = (waits, out.first_mut()) {
                first.1 = format!(
                    "{} (The card will go back to what it was suggesting before: {why}.)",
                    first.1
                );
            }
        } else if st["arrived"]["at"]
            .as_i64()
            .is_some_and(|at| world.now().0 - at < ARRIVED_MS)
            && st["arrived"]["room"].as_str() == Some(stands_in.as_str())
            && out.iter().any(|(_, y)| !is_goal(y))
        {
            // (Watch 162, a phone, its worst: walked to a sheet, and to a listener
            // the room offered, and on arrival the button walked out to an errand.)
            // Where a held walk has just ended, what the room offers leads.
            out.retain(|(_, y)| !is_goal(y));
        }
        TIERS
            .with(|c| *c.borrow_mut() = out.iter().map(|(l, y)| (l.clone(), tier(l, y))).collect());
    } else if let Some(creature) =
        combat::engaged_with(world, f.citizen).filter(|_| super::grid::on())
    {
        // (Watch 126, three seats: the card said `attack` at two cells off, "Nothing
        // was struck"; and `attack` while the creature had shown a heavy blow that
        // one step answered: "only the dock's buttons said so".) In a fight with
        // cells the card's first word is what the moment asks: the step in, the
        // step out of what was shown, and only then the blow.
        let kind = super::plain_str(world, creature, super::CREATURE, "name")
            .unwrap_or("creature")
            .to_string();
        let off = super::grid::off(world, f.citizen, creature);
        let next = combat::intent(world, f.citizen, creature);
        // (Watch 127, the duelist, three times: a sweep shown, and the card's first
        // word `attack` or `step closer`.)
        // (Watch 151: "attack footpad" on the card at a twofold that stood at 1,
        // "You hit the wary footpad for 0", four times, a blow taken for each.)
        let twofold_stands = super::company::is_twofold(world, creature)
            && world
                .store
                .read_field(creature, super::CREATURE, "hp", world.now())
                .ok()
                .and_then(|v| v.as_f64())
                .is_some_and(|h| h <= 1.0);
        let lead = if twofold_stands {
            Some((
                "retreat".to_string(),
                format!("The {kind} is a twofold at its last point: your blows land for nothing until another name's blow lands, and each one you send draws a blow of its own. Leave it, and come back with a name beside you; the call has gone out."),
            ))
        } else if let Some((cells, to)) = super::grid::out_of_sweep(world, f.citizen, creature) {
            Some((
                format!("step {}", super::grid::name(to)),
                format!(
                    "The {kind} has shown a sweep of {} to {}, and you stand in it: this steps out of it, and that blow takes nothing.",
                    cells[0],
                    cells[cells.len() - 1]
                ),
            ))
        // (Watch 139, a duelist, four times: open and two cells off, the card said
        // `step closer`, "which would spend the opening".) A strike at an open
        // creature carries the name in (R536), so the card's word is the strike.
        // (Watch 146, a phone at a proofreader: "attack… cannot miss and lands half
        // again", and "a quarter lands".) A kind fought by telling keeps the card's
        // story; the blade's opening is not its word.
        } else if combat::opened(world, f.citizen, creature) && !super::reading::is_told(&kind) {
            // L1c: the opening a dodge wins.
            Some((
                "attack".to_string(),
                format!("The {kind} spent its blow on air and stands open: this strike cannot miss and lands half again. The opening is gone if you do anything else first."),
            ))
        // (Watch 146, two seats at an engrosser and a longsight: "`step closer`…
        // led me out of the C2 cover into 9-damage blows; nothing on the card said
        // stay in cover".) A kind that strikes from anywhere is fought from the
        // cover: in it, the card says stay; out of it, the card is the way to it.
        } else if super::grid::reach(&kind) >= super::grid::RANGED
            && off > super::grid::my_reach(world, f.citizen)
            && super::grid::cover_of(world, f.citizen).is_some()
        {
            let (me, cov) = super::grid::cover_of(world, f.citizen).unwrap_or(((0, 0), (0, 0)));
            if me == cov {
                Some((
                    "step hold".to_string(),
                    format!("You stand in the cover at {}, and the {kind} strikes from anywhere: stay here. It cannot strike into the cover from afar and must come beside you, two cells a turn. This holds your cell for a turn and lets it come; strike when it is beside you. `step closer` would leave the cover.", super::grid::name(cov)),
                ))
            } else {
                let n = super::grid::dist(me, cov);
                Some((
                    format!("step {}", super::grid::name(super::grid::toward(me, cov))),
                    format!("The {kind} strikes from anywhere, and only the cover at {} answers it: you are {n} step{} from it, and it may strike on each step of the way. In the cover it must come beside you, where the cover takes half of each blow and you can strike it.", super::grid::name(cov), if n == 1 { "" } else { "s" }),
                ))
            }
        // (Watch 172, a phone at 4 hit points: "step closer" on the card put the
        // name in reach, and it fell for 13 XP: "attack is guarded; a step is
        // not".) Out of its reach, where its blow could fell the name, the card
        // does not walk the name in.
        } else if off > super::grid::my_reach(world, f.citizen)
            && !super::reading::is_told(&kind)
            && super::plain_num(world, creature, super::CREATURE, "attack")
                .is_some_and(|a| combat::hp(world, f.citizen) <= a + 2.0)
        {
            Some((
                "retreat".to_string(),
                format!("The {kind} is {off} cells off and cannot reach you, and its next blow could fell you (you have {:.0}): do not step in. This leaves the fight and the room, and a parting blow that cannot reach you is no blow.", combat::hp(world, f.citizen).ceil()),
            ))
        } else if off > super::grid::my_reach(world, f.citizen)
            && !super::reading::is_told(&kind)
            // (Watch 178, a phone, its worst: an hourhand three cells off had shown
            // a heavy blow, the card said "step closer", and the step met it: 11 of
            // 23.) Not into a blow that has been shown: the step away is below.
            && next.as_deref() != Some(combat::HEAVY)
        {
            // (Watch 144: spear in hand, the card said "step closer… you strike
            // what is beside you".)
            Some((
                "step closer".to_string(),
                format!("The {kind} is {off} cells off, and you strike what is beside you: this closes a cell, and it answers by closing one too or by a blow, as its reach allows."),
            ))
        // (Watch 172, three times: "step away" on the card when one blow of the
        // name's would have felled the creature.) What a single strike ends is
        // struck: the heavy blow it showed never comes.
        } else if matches!(next.as_deref(), Some(combat::HEAVY) | Some(combat::TRICK))
            && !super::reading::is_told(&kind)
            // (Watch 182: "one strike of yours that lands fells it first", of THE
            // TWOFOLD, which no one name fells: 6 hit points and a retreat.)
            && !super::company::is_twofold(world, creature)
            && off <= super::grid::my_reach(world, f.citizen)
            && world
                .store
                .read_field(creature, super::CREATURE, "hp", world.now())
                .ok()
                .and_then(|v| v.as_f64())
                .is_some_and(|left| {
                    // (Watch 177: "one strike of yours that lands fells it", with
                    // the arm asleep: a strike did half, and it bit again.)
                    let numb = super::plain_num(world, f.citizen, super::BODY, "numb_until")
                        .is_some_and(|u| u > world.now().0 as f64);
                    left <= combat::attack_for_level(super::memory::level(world, f.window))
                        * if numb { 0.5 } else { 1.0 }
                })
        {
            Some((
                "attack".to_string(),
                // (Watch 176: "fells it first", and "Even as it comes apart: the
                // picnicker's bite leaves your arm asleep": a kind with a trick
                // plays it once as it falls.)
                if super::stacks::trick_of(world, creature)
                    .is_some_and(|t| !matches!(t, super::stacks::Trick::Shove))
                {
                    format!("The {kind} has shown its next blow, and it is nearly done: one strike of yours that lands fells it. (A {kind} plays its trick once as it falls, all the same.)")
                } else {
                    format!("The {kind} has shown its next blow, and it is nearly done: one strike of yours that lands fells it first.")
                },
            ))
        } else if matches!(next.as_deref(), Some(combat::HEAVY) | Some(combat::TRICK)) {
            super::grid::dodge(world, f.citizen, creature).map(|c| {
                (
                    "step away".to_string(),
                    format!(
                        "The {kind} has shown its next blow ({}), and one step answers it: to {}, where it finds no one. Then it closes, and you strike while its next is an ordinary one.",
                        if next.as_deref() == Some(combat::HEAVY) { "a heavy one" } else { "its trick" },
                        super::grid::name(c)
                    ),
                )
            })
        } else {
            None
        };
        if let Some(lead) = lead {
            out.retain(|(l, _)| *l != lead.0);
            out.insert(0, lead);
        }
    }
    (filled(out), kept_here)
}

/// What the table is shown of a line: the line, its reason, and how the name stands.
struct Seen<'a> {
    line: &'a str,
    why: &'a str,
    /// One of what the room itself offers.
    here: bool,
    /// Something hunts where the name stands, and the name is out of its first hour.
    hunted: bool,
    /// Under two fifths of its blood.
    peril: bool,
    /// Another name here has led the card already, and two things were sent since.
    behind: bool,
}

/// A row of the card's order: its tier (lower is sooner), what it is, and whether a
/// line is one of it.
type Row = (u8, &'static str, fn(&Seen) -> bool);

/// A word in hand and a debt owed: the tiers a turn sets back for a minute only.
const TIER_OWED: u8 = 20;
/// Anything no row names: a walk, a road, a thing to do elsewhere.
const TIER_ELSE: u8 = 70;
/// What was turned from.
const TIER_TURNED: u8 = 90;
// (Watches 125 to 128, four seats: a word a name never asked for led the card for
// twenty minutes, through six rooms and three fights, back within a minute of every
// turn.) Five minutes.
const OWED_TURNED_MS: i64 = 300_000;

/// D159 a (David, 12-15): the card's order, whole. A line is of the first row that
/// knows it, top to bottom; the card is the lowest tier's first line, and "something
/// else" goes down the list. The rules that MAKE a line are above, one to a thing,
/// and none of them says where its line stands: this does, and only this.
///
/// (What every seat of six Watches wanted past level 100, in its words: a word in
/// hand, a debt, what hunts here, a door nearly reached, what pays best nearby, and
/// only then a list.)
const ORDER: &[Row] = &[
    (0, "a challenge that waits on an answer", |s| {
        s.line.starts_with("flyting ") && s.why.contains(" flytes you: ")
    }),
    (0, "badly hurt: how long until whole", |s| {
        s.line == "rest" && s.peril
    }),
    (
        5,
        "a room that takes from whoever stands: the step off it",
        |s| s.why.starts_with("The bog takes whoever lingers here"),
    ),
    (79, "a word in hand, its hearer far off", |s| {
        s.why.contains("You carry a word from ") && s.why.contains(CARRY_FAR)
    }),
    (10, "a word in hand, to its hearer", |s| {
        s.why.contains("You carry a word from ")
    }),
    (20, "what a fall left owed", |s| {
        s.why.contains("of what it took from you when you fell")
            || s.why.contains("Mend and steady first")
    }),
    (30, "what hunts here: the fight, or the quiet door", |s| {
        s.hunted
            && s.here
            && (s.line.starts_with("attack") || s.why.contains("Something hunts here"))
    }),
    // D159 a's table, and not a rule at the end of the list: R568 and R570 each
    // put the errand first by hand, and each was undone by the sort (Watches 152
    // to 154). An errand's walk stands under what hunts here and over what the
    // room and the names in it offer; a teller's listener next.
    // (Watches 187 to 189, the auditor and a writer, eleven times: "Kept House,
    // Wimble at double in the room: card `travel out… Fell a footpad`, 5
    // steps".) A listener at double where the name stands is before a walk the
    // name has not set out on. (A held walk is put over this row by the hold's
    // rule: that is D208's to change.)
    (31, "a listener at double, in the room", |s| {
        s.here && s.line.starts_with("story ") && s.why.contains("double: ")
    }),
    (32, "a door's errand: the next step of its walk", |s| {
        s.why.contains("What level ")
    }),
    (33, "a teller's listener, the audience board's first", |s| {
        s.why.starts_with("The audience board's first")
    }),
    // D192 b (David, 12-26), and what Watch 178 found of it: the board's line was
    // made at every level and stood last among what a room offers, under its
    // slip and its plaque ("no fight on the card from level 43 to 80, while `hunt`
    // listed three I could win three steps off").
    (
        34,
        "the hunting board's best fight, where none is here",
        |s| s.why.starts_with("The hunting board ("),
    ),
    (35, "another name here, said once", |s| {
        s.why.contains(LEAD_SAYS) && !s.behind
    }),
    (36, "back after a while: what waited", |s| {
        s.why.starts_with("You are back:")
    }),
    (38, "no memory held: the smallest fight", |s| {
        s.why.starts_with("You hold no memory") || s.why.contains(". You hold no memory")
    }),
    // (Watch 188, the auditor: 14 of her first 30 WORSE cards were "travel
    // Specimen Hall, 7 steps (sheets)" or `slips` while a listener at double stood
    // five steps off. A listener's walk that pays under a point a step is set
    // aside (D191 a); the walk to the hall's sheets, which pay 1 apiece, was not,
    // and so stood over it.) The hall's walk is a list like the slips': where
    // nothing but lists is left, D205 a's best walk leads them.
    (80, "a list, or a room's plaque", |s| {
        matches!(s.line, "lore" | "slips" | "recipes" | "waiting")
            || s.why.contains("(Offered once a room.)")
            || s.why.starts_with(HALL_WALK)
    }),
    // (Watches 181 to 184, four seats: "You keep no room" over open errands; a
    // hunter's card was `travel "The Mudroom"` in 97 of its 614 readings, once at
    // 16 of 47.) A room to dig or to raise is a thing for when nothing nearer
    // is: behind what pays, before a list.
    (78, "a room of your own, to dig or to raise", |s| {
        // (Watch 185: a walk's reason opens "3 steps. You keep no room".)
        s.why.contains("You keep no room") || s.why.contains(", your room, is ")
    }),
    (85, "a walk back, with nothing new", |s| {
        s.why.contains("(You left it ")
    }),
    (40, "what this room itself offers", |s| s.here),
    (45, "another name here, after", |s| {
        s.why.contains(LEAD_SAYS)
    }),
    (50, "a door nearly reached", |s| s.why.contains(DOOR_NEARLY)),
    (60, "what pays best nearby", |s| {
        s.why.contains(" is there and wants a story about ") || s.why.contains(PAYS_BEST)
    }),
    (65, "the next door down", |s| s.why.contains(DOOR_NEXT)),
];

/// The words by which a row knows its line.
const HALL_WALK: &str = "The LetterForm Archive: ";
/// A word in hand leads the card while its hearer is this near, in steps.
const CARRY_NEAR: usize = 2;
const CARRY_FAR: &str = " steps off, so the card leaves the carrying until nothing nearer is on it";
const DOOR_NEARLY: &str = "a few good fights, wanted stories or carries from here";
const DOOR_NEXT: &str = "the next door down, and a thing to climb for";
const PAYS_BEST: &str = "a win is remembered by how close the fight was";

/// How near a room is for the card to send a name there for what pays.
const NEAR_STEPS: usize = 3;
/// The level from which the card names a fight elsewhere, and a door further off.
const PAYS_FROM: f64 = 100.0;
/// A fight this far toward even is worth the walk; an easier one pays next to nothing.
const PAYS_CLOSE: f64 = 0.25;
/// From what level a door is named at all, how far short is "nearly", how far is
/// named at all, and how long after `where` was last asked it is let lie.
const DOOR_FROM: f64 = 20.0;
const DOOR_NEAR: f64 = 25.0;
const DOOR_FAR: f64 = 60.0;
const DOOR_ASKED_MS: i64 = 300_000;

/// The fight within `NEAR_STEPS` of `from` that would pay this name best: the
/// hardest that is still its own, in a room it has seen, by a way no door stops.
/// The room, the steps to it, the creature's kind, and the fight sized (its blows to
/// fall, the name's).
fn best_fight_near(
    world: &World,
    f: &super::Found,
    from: foxing_store::EntityId,
) -> Option<(foxing_store::EntityId, usize, String, f64, f64)> {
    // Rooms by steps, through rooms the name has seen.
    let mut reached: Vec<(foxing_store::EntityId, Vec<String>)> = vec![(from, Vec::new())];
    let mut i = 0usize;
    while i < reached.len() {
        let (at, path) = reached[i].clone();
        i += 1;
        if path.len() >= NEAR_STEPS {
            continue;
        }
        for (dir, to) in super::rooms::exits_of(world, at) {
            if reached.iter().any(|(r, _)| *r == to)
                || !super::atlas::has_seen(world, f.citizen, to)
            {
                continue;
            }
            let mut p = path.clone();
            p.push(dir);
            reached.push((to, p));
        }
    }
    reached
        .into_iter()
        .filter(|(_, path)| !path.is_empty())
        .filter(|(_, path)| {
            super::rooms::first_stop(world, f.citizen, f.window, from, path).is_none()
        })
        // Not a room where what hunts together is more than the name can stand.
        .filter(|(to, _)| {
            combat::sized_up_hunt(world, f.citizen, f.window, *to)
                .map_or(true, |(_, _, not_yours)| !not_yours)
        })
        .filter_map(|(to, path)| {
            combat::creatures_in(world, to)
                .into_iter()
                .filter(|c| !super::mind::shaken(world, c.0))
                .filter(|c| {
                    !super::tending::is_resident_kind(&c.1)
                        && !super::antics::is_walker(&c.1)
                        && c.1 != super::pairs::ECHO
                })
                // A creature with a name is told, not fought, unless it hunts.
                .filter(|c| {
                    super::mind::name(world, c.0).is_none() || combat::is_aggressive(world, c.0)
                })
                .filter_map(|c| {
                    let (rounds, stand) = combat::size_up(world, f.citizen, f.window, c.0);
                    let each = combat::blows_each(world, f.citizen, c.0);
                    let spare = if each.1.is_some() { 1.0 } else { 0.0 };
                    let cost = (rounds + spare) * each.0 + 1.0;
                    (cost < stand && cost / stand >= PAYS_CLOSE)
                        .then(|| (cost / stand, rounds, stand, c.1.clone()))
                })
                .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
                .map(|(close, rounds, stand, kind)| (close, to, path.len(), kind, rounds, stand))
        })
        .max_by(|a, b| {
            a.0.partial_cmp(&b.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(b.2.cmp(&a.2))
        })
        .map(|(_, to, steps, kind, rounds, stand)| (to, steps, kind, rounds, stand))
}

/// D156 a: the words by which another name's being here leads the card, and how
/// long its having led is remembered.
const LEAD_SAYS: &str = "here with you. A story told to a creature while another name stands by";
const LEAD_MS: i64 = 30 * 60_000;
/// How long a room just left is not one the card walks a name back to.
const WALKED_FROM_MS: i64 = 600_000;
/// And how long a room just left is not offered as a walk back at all.
const WALKED_BACK_MS: i64 = 180_000;

/// How long a line turned away from stays at the back of the card.
const PASSED_MS: i64 = 20 * 60_000;

thread_local! {
    /// Set by the test that walks every room: no idea is held back for having been
    /// read or left lately, so every line the card can offer is sent.
    pub static EVERY_IDEA: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// P1 (David, 12-08): the card never contradicts the room. Eleven of thirty-seven
/// reasons testers gave for a Clarity score, Watches 50 to 59, were the card
/// ("next contradicted my room more often than it helped"; "points at impossible or
/// finished things"). Each idea was written by a rule of its own and went stale in a
/// way of its own; this is the one gate all of them pass, as the name stands now:
/// the thing a line names is in the room, a walk has a way, and nothing a fight
/// forbids is offered in one. (A test walks every room of the world and sends each
/// line the card offers there: none may be refused.)
fn fits(world: &World, f: &super::Found, line: &str) -> bool {
    let room = super::rooms::room_of(world, f.citizen);
    let verb = line.split_whitespace().next().unwrap_or("");
    let rest = line[verb.len()..].trim();
    let open = rest.ends_with('"') && rest.matches('"').count() % 2 == 1;
    // What the line names: the room of a walk, the one a story is for.
    let arg = rest.trim_end_matches('"').trim().trim_matches('"').trim();
    let engaged = combat::engaged_with(world, f.citizen).is_some();
    let someone = |word: &str| {
        let word = word.to_lowercase();
        room.is_some_and(|r| {
            combat::creatures_in(world, r).iter().any(|c| {
                c.1.to_lowercase() == word
                    || super::mind::name(world, c.0).is_some_and(|n| {
                        n.to_lowercase() == word
                            || n.split(' ')
                                .next()
                                .is_some_and(|w| w.to_lowercase() == word)
                    })
            }) || super::travelers::present(world).is_some_and(|(k, at)| at == r && k.key == word)
                || (word == "morphos" && super::morphos::present(world) == Some(r))
        })
    };
    match verb {
        // A blow needs something to land on.
        // (Watch 61, the Gallery: `attack`, and "a bare `attack` never picks" an
        // officer of the house. Something must be here that a bare one would pick.)
        "attack" if arg.is_empty() => {
            engaged
                || room.is_some_and(|r| {
                    // (Watch 62, a first `next` at the Threshold: `attack`, of "a
                    // wispwor", and "Nothing unnamed is here to fight". What a bare
                    // `attack` picks, to the letter: not the named, the born, the
                    // shaken, an officer, a room's own, a walker.)
                    combat::creatures_in(world, r).iter().any(|c| {
                        super::mind::name(world, c.0).is_none()
                            && !combat::OFFICERS.contains(&c.1.as_str())
                            && super::kindle::born_at(world, c.0).is_none()
                            && !super::mind::shaken(world, c.0)
                            && !super::tending::is_resident_kind(&c.1)
                            && !super::antics::is_walker(&c.1)
                            && c.1 != super::pairs::ECHO
                    })
                })
        }
        // (Watch 62: `attack wisp`, three times, the only wisps there being named
        // or not themselves: "No such creature here.")
        "attack" => {
            engaged
                || room.is_some_and(|r| {
                    let word = arg.to_lowercase();
                    let aimed: Vec<_> = combat::creatures_in(world, r)
                        .into_iter()
                        .filter(|c| {
                            !super::mind::shaken(world, c.0)
                                && match super::mind::name(world, c.0) {
                                    Some(n) => n.to_lowercase().split(' ').next() == Some(&word),
                                    None => c.1.to_lowercase() == word,
                                }
                        })
                        .collect();
                    // (Watch 157, two seats: the card's `attack revenant`, three
                    // times, "Not yours as you stand… Nothing was struck".) The
                    // world's own test, on each it could pick.
                    !aimed.is_empty()
                        && !(combat::heavy_rolls()
                            && aimed.iter().any(|c| {
                                let (rounds, stand) =
                                    combat::size_up(world, f.citizen, f.window, c.0);
                                rounds > stand + 1.0
                            }))
                })
        }
        // Words are for someone who is here.
        "story" | "tell" => someone(arg.split_whitespace().next().unwrap_or("")),
        // A fight is left by `retreat`, and by nothing else; and nothing mends
        // where something hunts ("Not here, though: the hollow hunts this room").
        "rest" => {
            !engaged
                && (combat::sheltered(world, f.citizen)
                    || !room.is_some_and(|r| combat::hunter_in(world, r).is_some()))
        }
        "tutorial" => !engaged,
        "travel" if engaged => false,
        "travel" if rest.starts_with('"') && !open => {
            let Some(r) = room else {
                return false;
            };
            let arg = rest
                .strip_suffix(" anyway")
                .unwrap_or(rest)
                .trim_matches('"');
            let hl = super::Curves::from_env().active_half_life.0 as f64
                * super::atlas::ATLAS_HALF_LIVES;
            let anyway = rest.ends_with(" anyway");
            super::atlas::room_named(world, arg)
                .filter(|t| *t != r)
                .and_then(|t| super::atlas::best_way(world, f.citizen, r, t, hl))
                .is_some_and(|(p, _)| {
                    !p.is_empty()
                        && (anyway
                            || !super::rooms::walk_refused_at_a_door(
                                world,
                                f.citizen,
                                super::memory::level(world, f.window),
                                &p,
                            ))
                })
        }
        // (Watch 158: `travel wicket`, "The Long Afternoon's door asks for a word",
        // and the card unchanged.) Not through a door that asks a word not said.
        "travel" => room.is_some_and(|r| {
            super::rooms::exits_of(world, r)
                .get(arg.strip_suffix(" anyway").unwrap_or(arg))
                .is_some_and(|to| {
                    !super::ladder::ward_bars(
                        world,
                        plain_str(world, f.citizen, CITIZEN, "name").unwrap_or(""),
                        *to,
                    )
                })
        }),
        _ => true,
    }
}

/// A line left open for words, as it is printed for a reader with no card: the gate
/// took `story Ysolde "` as it stood and refused it (Watch 49).
fn written(line: &str) -> String {
    if line.matches('"').count() % 2 == 1 {
        // (Watch 60: `tell morphos "<your own words, a dozen or more>"`, of a riddle
        // that wants a word.)
        let what = if line.starts_with("tell morphos") {
            "<your answer, a word or two>"
        } else if line.starts_with("solve") {
            "<your answer, a word or a few>"
        } else if line.starts_with("dig ") {
            "<a name for your room>"
        } else if line.starts_with("describe") {
            "<the room, in a sentence or more of your own>"
        } else if line.starts_with("story") {
            "<a story in your own words, a dozen or more>"
        } else if line.starts_with("tell gleaner") {
            // (Watch 62: the story form, "Name a thing creatures leave".)
            "<a thing creatures leave, by its name: `look` lists what it takes>"
        } else if line.starts_with("tell ") {
            // (Watches 158 and 159: this, of `tell <another name>`, where `look`
            // says nothing of the kind.)
            "<a word for them, in your own words>"
        } else {
            "<your own words, a dozen or more>"
        };
        format!("{}{what}\"", line.trim_end())
    } else {
        line.to_string()
    }
}

/// (Watches 194 and 195, phones: "the card's reason is cut to two lines; pay and
/// blows are cut": a board fight's reason began "The hunting board (`hunt` lists
/// three): a lanternfly in Lantern Row, 4 steps (`travel out`, `travel hall`…",
/// and what it paid came after the cut.) The card that is shown says first what
/// a walk pays and how far it is; the reason follows as it was.
pub(crate) fn headed(why: &str) -> String {
    // (A danger said before the reason stays before the figure too.)
    let (danger, why) = match why.strip_prefix(DANGER) {
        Some(rest) => match rest.find(". ") {
            Some(at) => (&why[..DANGER.len() + at + 2], &rest[at + 2..]),
            None => ("", why),
        },
        None => ("", why),
    };
    format!("{danger}{}", headed_plain(why))
}

/// What a danger on a card's way begins with.
const DANGER: &str = "MIND THE WAY: ";

fn headed_plain(why: &str) -> String {
    let steps = |text: &str| -> Option<usize> {
        let at = text.find(" steps").or_else(|| text.find(" step"))?;
        text[..at]
            .rsplit(|c: char| !c.is_ascii_digit())
            .next()?
            .parse()
            .ok()
    };
    let far = |n: usize| {
        if n == 1 {
            "1 step off".to_string()
        } else {
            format!("{n} steps off")
        }
    };
    if why.starts_with("The hunting board (`hunt` lists three): ") {
        let pay = why
            .split(": about ")
            .nth(1)
            .and_then(|r| r.split(" to you").next())
            .filter(|p| p.len() <= 6);
        let more = if why.contains(" WHAT IT TAKES: ") {
            ", and it takes memory"
        } else if why.contains(" ITS TRICK: ") {
            ", and it has a trick"
        } else {
            ""
        };
        return match (pay, why.contains(" here: about "), steps(why)) {
            (Some(p), true, _) => format!("About {p} XP, here{more}. {why}"),
            (Some(p), false, Some(n)) => format!("About {p} XP, {}{more}. {why}", far(n)),
            _ => why.to_string(),
        };
    }
    if why.starts_with("What level ") {
        let pay = why
            .find(" XP, whole")
            .and_then(|at| why[..at].rsplit(' ').next())
            .filter(|p| p.parse::<f64>().is_ok());
        let way = why
            .find("The way, by doors your level opens: ")
            .map(|at| &why[at..]);
        // (Watch 197, a skimmer: "13 XP, 7 steps off", and on arrival "close:
        // an even fight", and a trick that shows a name out: "the card's two
        // lines never said".)
        let more = format!(
            "{}{}",
            if why.contains("AN EVEN FIGHT as you stand") {
                ", an even fight"
            } else {
                ""
            },
            if why.contains(" WHAT IT TAKES: ") {
                ", and it takes memory"
            } else if why.contains(" ITS TRICK: ") {
                ", and it has a trick"
            } else {
                ""
            }
        );
        return match (pay, way.and_then(steps)) {
            (Some(p), Some(n)) => format!("{p} XP, {}{more}. {why}", far(n)),
            (Some(p), None) if why.contains("You stand where it is") => {
                format!("{p} XP, here{more}. {why}")
            }
            _ => why.to_string(),
        };
    }
    // (Watch 196, a skimmer: "The audience board's first", of first words
    // wasted: "line one of every card = verb, place, pay".) A listener's card
    // begins with the story, what it pays and how far.
    if let Some(lead) = ["The audience board's first: ", AUD_OTHER]
        .iter()
        .find(|lead| why.starts_with(**lead))
    {
        let rest = &why[lead.len()..];
        let who = rest.split_whitespace().next().unwrap_or("");
        let pay = rest
            .find("[from you: ")
            .map(|at| &rest[at + "[from you: ".len()..])
            .and_then(|m| m.split(" XP").next())
            .map(|m| m.replace("double: ", "").replace("plain, once: ", ""))
            .filter(|p| {
                !p.is_empty() && p.len() <= 10 && p.starts_with(|c: char| c.is_ascii_digit())
            });
        let head = rest.split(" wants a story").next().unwrap_or("");
        let here = head.ends_with(" here");
        return match (pay, here, steps(head)) {
            (Some(p), true, _) => format!("A story for {who}: {p} XP, here. {why}"),
            (Some(p), false, Some(n)) => format!("A story for {who}: {p} XP, {}. {why}", far(n)),
            _ => why.to_string(),
        };
    }
    why.to_string()
}

/// The idea the card shows now: `{line, why, n, of}`.
fn idea(world: &World, name: &str, st: &Value) -> Value {
    let all = ideas(world, name);
    if all.is_empty() {
        // (Watches 182 and 183, four seats: "no card after a right answer (80
        // s)", "after slips (90 s until I left)", "the big button works until it
        // vanishes".) With nothing to suggest from where the name stands, the
        // card is one of the two lists that always hold something to do, each
        // once in three minutes; a list is the name's to choose from (D191 a: the
        // card itself takes up no walk that pays under a point a step).
        let fighting = find_citizen(world, name)
            .is_some_and(|f| combat::engaged_with(world, f.citizen).is_some());
        if !combat::heavy_rolls() || fighting {
            return Value::Null;
        }
        // (Watch 189, the obedient player at level 275, five times: "Nothing
        // within a walk worth its steps is on the card", then `hunt`, `ladder`,
        // `audience`, and round again, while `hunt` listed a fight four steps
        // off and `audience` a listener: "the card stops choosing".) D205 a: with
        // nothing else, the card takes the best the boards have, whatever it
        // pays a step: an errand, then a listener, then a fight; the lists only
        // where the boards are bare.
        // (D210 a: the ranking has already put every thing the boards have on
        // the card, what was put by and what was turned from last; where it is
        // empty the boards are bare, or every walk on them would be stopped.)
        // (Watch 190, the obedient player, four times, "FALSE": "Nothing within a
        // walk worth its steps is on the card just now", with a lamprey a step
        // off on the very board the card then opened.) The card says what is so:
        // it has nothing of its own to put first, and a board has the rest; and
        // under half its hit points, that it leads a name to no fight from there.
        let low = find_citizen(world, name)
            .is_some_and(|f| combat::hp(world, f.citizen) < combat::max_hp(world, f.citizen) * 0.5);
        let lead = if low {
            "Under half your hit points the card leads you to no fight, though the board still lists them."
        } else {
            "The card has nothing of its own to put first just now."
        };
        // (Watch 193, the obedient player, ten minutes: `ladder`, "A walk on any
        // of them is yours to choose", to a name under half its hit points and
        // bleeding, which the card walks to nothing.) What there is to do there
        // is mend, and the card says so.
        if low {
            let f = find_citizen(world, name);
            let (hp, max) = f.as_ref().map_or((0.0, 0.0), |f| {
                (
                    combat::hp(world, f.citizen),
                    combat::max_hp(world, f.citizen),
                )
            });
            let bleeding = f.is_some_and(|f| combat::bleeding(world, f.citizen));
            return json!({"line": "rest", "why": format!(
                "You have {hp:.0} of {max:.0} hit points, and under half the card walks you to no fight and no errand: mending is what there is to do. Time mends you wherever nothing hunts and you are not fighting{}. `rest` says how long; the boards still list what is near.",
                if bleeding { ", once the bite closes: a bandage closes it, and so does the Watch-fire" } else { "" }
            ), "n": 1, "of": 1});
        }
        for (line, why) in [
            // (Watch 195: "three fights that are your size… and the way to
            // each", and all three "does not set out as you stand".)
            ("hunt", "This is the hunting board: the fights near you, what each pays, how each sizes against you, and the way to each."),
            ("ladder", "This lists the errands open to you: each pays once a day, and says where."),
            // (Watch 184, a first-timer: no card for two minutes after a sheet,
            // the two lists above both read inside three.)
            ("audience", "This is the audience board: the listeners near you that would pay for a story, what each wants, and the walk."),
        ] {
            if !did_lately(world, name, line, 180_000) {
                return json!({"line": line, "why": format!("{lead} {why}"), "n": 1, "of": 1});
            }
        }
        // (Watch 188, the obedient player, twice: "no card at all" for ninety
        // seconds after the audience board, all three read inside three
        // minutes: "game over?") There is always a card.
        return json!({"line": "ladder", "why": "Nothing new is on the card since you read the boards: what pays is on those three, the errands here, `hunt` (the fights) and `audience` (the listeners). A walk on any of them is yours to choose.", "n": 1, "of": 1});
    }
    // (Watch 62, the gate: "the `idea N of M` counter starts at 2 or 3". It counted
    // every line turned from in twenty minutes, in whatever room. It counts the
    // turns taken where the name stands, since it came or its state changed.)
    let turned = st["turns"].as_u64().unwrap_or(0) as usize;
    // (Watch 182, two seats: "Something HUNTS there (a hourhand)", "a axolotl", on
    // the card: its reason went out as it was written, past the mending every
    // reply gets.)
    // (Watch 196, a skimmer: "travel south", a story's card, "ended my newcomer
    // grace now and for good".) A walk that ends the world's leave says so first.
    let ends_leave = all[0].0.starts_with("travel")
        && find_citizen(world, name).is_some_and(|f| {
            combat::spared(world, f.citizen) && !combat::spared_walking(world, f.citizen)
        });
    let why = if ends_leave {
        format!("LEAVING THIS ROOM ENDS THE WORLD'S LEAVE: from the next room on, what hunts strikes you first, for good. {}", headed(&all[0].1))
    } else {
        headed(&all[0].1)
    };
    json!({"line": all[0].0, "why": super::called::an_said(&why), "n": turned % all.len() + 1, "of": all.len()})
}

/// D205 a, where no walk of the card's own making is left: the best the three
/// boards have for this name, whatever it pays a step: an errand as the ladder
/// picks it, then the audience board's first that would pay at all, then the
/// hunting board's first that is the name's to win; nothing turned from or just
/// tried, and no errand or fight under half the name's hit points.
fn boards_best(world: &World, name: &str, st: &Value) -> Option<(String, String)> {
    let f = find_citizen(world, name)?;
    let (hp, max) = (
        combat::hp(world, f.citizen),
        combat::max_hp(world, f.citizen),
    );
    let now_ms = world.now().0;
    let turned = |l: &str| {
        st["passed"][l]
            .as_i64()
            .is_some_and(|t| now_ms - t < PASSED_MS)
            || st["tried"][card_key(l).as_str()]["at"]
                .as_i64()
                .is_some_and(|t| now_ms - t < TRIED_MS)
    };
    let until = st["heldoff"].clone();
    let off = move |k: &str| until[k].as_i64().is_some_and(|t| t > now_ms);
    let errand = (hp >= max * 0.5)
        .then(|| super::ladder::card(world, name, None, &off))
        .flatten();
    let listener = super::audience::card_any(world, name);
    // (Watch 190, the obedient player at 47 of 70 and 38 of 69: the lists, with
    // a fight a step off that the board sized its own. R649 gave a name the
    // fight that is sized its own from half its hit points; the boards' best
    // still asked seven tenths.)
    let fight = (hp >= max * 0.5)
        .then(|| {
            super::hunter::board(world, name)
                .into_iter()
                .find(|l| !l.way.is_empty() && l.sure)
                .map(|l| {
                    (
                        format!("travel {}", l.way[0]),
                        format!(
                            "The hunting board (`hunt` lists three): {}.",
                            super::hunter::lead_said(&l)
                        ),
                    )
                })
        })
        .flatten();
    [errand, listener, fight]
        .into_iter()
        .flatten()
        .find(|(l, _)| !turned(l))
        .map(|(l, why)| {
            (
                l,
                super::called::an_said(&format!(
                    "{why} (Nothing nearer is on the card, so it offers this from the boards.)"
                )),
            )
        })
}

/// How long the errands of a hunted room a name left hurt are put by.
const FLED_MS: i64 = 5 * 60_000;

/// The keys of the errands that are fought in a room.
fn errands_at(room_key: &str) -> Vec<String> {
    super::ladder::all()
        .into_iter()
        .filter(|e| e.at == room_key)
        .map(super::ladder::key)
        .collect()
}

#[cfg(test)]
#[test]
fn a_rooms_errands_are_known_by_its_key() {
    assert_eq!(errands_at("cistern"), vec!["cistern".to_string()]);
    assert!(errands_at("proof-room").contains(&"mezzanine".to_string()));
    assert!(errands_at("threshold").is_empty());
}

/// How long a thing shown and not taken stays put by before it may come back to
/// a card that has nothing better.
const PUT_BY_MS: i64 = 60_000;

/// Housekeeping: what the card says when it has nothing to do with the world
/// about the name (a list, a plaque, its own room's standing, a room to dig).
fn housekeeping(line: &str, why: &str) -> bool {
    matches!(
        line,
        "lore" | "slips" | "recipes" | "waiting" | "look" | "mine"
    ) || why.contains("(Offered once a room.)")
        || why.contains("You keep no room")
        || why.contains("(You left it ")
        || why.contains(", your room, is ")
        || why.contains(CARRY_FAR)
        || why.starts_with(HALL_WALK)
}

/// Where the card would say nothing or only housekeeping: the errands, listeners
/// and fights shown and not taken ([`PUT_BY_MS`] ago or more) are no longer put
/// by. Whether anything came back.
fn put_by_back(st: &mut Value, now: &Value, another: bool, t: i64) -> bool {
    // (And the same Watch: `next another` at a slip, "the same card again, with 9
    // errands open in ladder. Only walking away changes it".) Asked for another
    // where the card has one idea, it is bare too.
    let bare = match (now["line"].as_str(), now["why"].as_str()) {
        (Some(l), Some(y)) => housekeeping(l, y) || (another && now["of"].as_u64() == Some(1)),
        _ => true,
    };
    if !bare {
        return false;
    }
    let back: Vec<(String, String)> = st["untaken"]
        .as_object()
        .map(|m| {
            m.iter()
                .filter(|(_, v)| v["at"].as_i64().is_some_and(|a| t - a >= PUT_BY_MS))
                .map(|(k, v)| (k.clone(), v["line"].as_str().unwrap_or("").to_string()))
                .collect()
        })
        .unwrap_or_default();
    for (k, line) in &back {
        for map in ["heldoff", "untaken"] {
            if let Some(m) = st[map].as_object_mut() {
                m.remove(k);
            }
        }
        for map in ["passed", "downed"] {
            if let Some(m) = st[map].as_object_mut() {
                m.remove(line);
            }
        }
    }
    !back.is_empty()
}

#[cfg(test)]
#[test]
fn what_was_shown_and_not_taken_comes_back_to_a_bare_card() {
    let t = 10_000_000;
    let put = |at: i64| {
        json!({
            "heldoff": {"wrack/k": at + PASSED_MS},
            "untaken": {"wrack/k": {"at": at, "line": "travel north"}},
            "passed": {"travel north": at, "lore": at},
            "downed": {"travel north": at},
        })
    };
    // Something worth doing is on the card: nothing comes back.
    let mut st = put(t - 5 * 60_000);
    assert!(!put_by_back(
        &mut st,
        &json!({"line": "attack wisp", "why": "Sized up: a wisp.", "of": 1}),
        false,
        t
    ));
    assert!(st["heldoff"]["wrack/k"].is_i64());
    // Asked for another where that is the one idea: it comes back.
    assert!(put_by_back(
        &mut st,
        &json!({"line": "solve \"", "why": "A slip.", "of": 1}),
        true,
        t
    ));
    assert!(st["heldoff"]["wrack/k"].is_null());
    // Put by a moment ago: not yet.
    let mut st = put(t - 10_000);
    assert!(!put_by_back(&mut st, &Value::Null, false, t));
    // A bare card, or housekeeping, a minute on: it is back, and its line is not held against it.
    for now in [
        Value::Null,
        json!({"line": "travel \"The Mudroom\"", "why": "You keep no room. In the Mudroom one memory digs you one."}),
    ] {
        let mut st = put(t - 61_000);
        assert!(put_by_back(&mut st, &now, false, t));
        assert!(
            st["heldoff"]["wrack/k"].is_null() && st["untaken"]["wrack/k"].is_null(),
            "{st}"
        );
        assert!(
            st["passed"]["travel north"].is_null() && st["passed"]["lore"].is_i64(),
            "{st}"
        );
    }
}

/// The card's count, said after its line. (Watch 63, the gate: "(idea 1 of 1;
/// `next another` turns to the next.)", asked twice, was the same line twice.)
fn counted(now: &Value) -> String {
    if now["of"].as_u64() == Some(1) {
        "(The one idea from where you stand just now: the lists you have read lately are left out, and `look` has the room.)".to_string()
    } else {
        format!(
            "(idea {} of {}; `next another` shows the next one.)",
            now["n"], now["of"]
        )
    }
}

#[cfg(test)]
#[test]
fn a_blow_by_name_is_the_cards_bare_blow() {
    assert!(same_line("attack hollow", "attack"));
    assert!(same_line("attack", "attack bright hollow"));
    assert!(!same_line("attack hollow", "attack wisp"));
    assert!(!same_line("attackers", "attack"));
}

#[cfg(test)]
pub fn counted_for_test(n: u64, of: u64) -> String {
    counted(&json!({"n": n, "of": of}))
}

/// One sensible thing to do, out of a path: what the road this name last walked
/// asks next, and only after that a road it has not walked.
fn suggestion(world: &World, name: &str) -> String {
    let st = state(world, name);
    let done = done_paths(&st);
    let Some(f) = find_citizen(world, name) else {
        return "`look`.".to_string();
    };
    let hp = combat::hp(world, f.citizen);
    let hp_up = hp.ceil();
    let max = combat::max_hp(world, f.citizen);
    if hp < max / 2.0 {
        return format!(
            "You are hurt ({hp_up:.0} of {max:.0}). `rest` where nothing hunts; the Watch-fire, east of the Shallows, mends four times as fast."
        );
    }
    let unwalked = PATHS
        .iter()
        .find(|p| !done.contains(&p.key.to_string()))
        .map(|p| p.key);
    let last = st["last"]
        .as_str()
        .map(str::to_string)
        .or_else(|| done.last().cloned());
    // A road set down part-way comes first: it is the nearest thing to hand.
    let set_down = PATHS.iter().find_map(|p| {
        st["at"][p.key]
            .as_u64()
            .filter(|n| *n > 0)
            .map(|n| (p.key, n))
    });
    // Watch 33: a road finished since names the next thing first; the road set down
    // earlier (asked after twice, it was the whole answer twice) comes after it.
    if let Some(said) = last.as_deref().and_then(|k| onward(world, name, k)) {
        return match (set_down, unwalked) {
            (Some((k, n)), _) => format!("{said} (You set the {k} road down at step {} of 5: `tutorial {k}` takes it up there.)", n + 1),
            (None, Some(k)) => format!("{said} (A road you have not walked: `tutorial {k}`.)"),
            (None, None) => said,
        };
    }
    if let Some((k, n)) = set_down {
        return format!(
            "You set the {k} road down at step {} of 5: `tutorial {k}` takes it up there.",
            n + 1
        );
    }
    // A name that has taken no road is offered one before anything else: the
    // roads are how a first memory is come by.
    if st["skipped"] == json!(true) && chunks_held(world, name) == 0 {
        return "You hold no memory, so you have no level. `wants` lists creatures that pay for a story, and `story bench \"...\"` at the Postern takes one from anyone.".to_string();
    }
    "Nothing here is required. To be walked through a first hour, pick a road: `tutorial hunt`, `tutorial tell`, `tutorial keep` or `tutorial read`. Otherwise `look` says what is here, and `wants` who would pay for a story.".to_string()
}

pub fn register(world: &mut World) {
    world.register(
        CommandSpec::new(
            "disremembered.tutorial",
            "The first hour, led by the Docent. Bare: where you are in it (the step you are on, or the question of which road to take). `tutorial hunt`, `tutorial tell`, `tutorial keep` or `tutorial read`: take that road, five steps through the real world, each ticked when the world sees it done; the last pays a small memory, once. `tutorial skip` sets it down; `tutorial` takes it up again. All four roads can be walked, one after another.",
        )
        .param("road", ParamType::String, false, "hunt, tell, keep, read, or skip")
        .allowed(&[ActorKind::Citizen]),
        Box::new(|w: &mut World, ctx, args: &Args| {
            super::me(w, ctx)?;
            let name = ctx.actor.clone();
            let road = args.str("road").unwrap_or("").trim().to_lowercase();
            let mut st = state(w, &name);
            st["asked"] = json!(true);
            if road.is_empty() {
                let said = match st["path"].as_str().and_then(path) {
                    Some(p) => {
                        let i = (st["step"].as_u64().unwrap_or(0) as usize).min(p.steps.len() - 1);
                        format!("{} (`tutorial skip` sets it down.)", step_said(w, &name, p, i))
                    }
                    None => {
                        st["skipped"] = json!(false);
                        let q = question(&st);
                        match PATHS.iter().find_map(|p| {
                            st["at"][p.key].as_u64().filter(|n| *n > 0).map(|n| (p.key, n))
                        }) {
                            Some((k, n)) => format!(
                                "You set the {k} road down at step {} of 5: `tutorial {k}` takes it up there. {q}",
                                n + 1
                            ),
                            None => q,
                        }
                    }
                };
                write(w, &name, st)?;
                return Ok(Outcome::new(said, json!({"tutorial": state(w, &name)})));
            }
            if road == "skip" || road == "stop" || road == "off" {
                // The place is kept: the road can be taken up where it was left.
                if let Some(k) = st["path"].as_str().map(str::to_string) {
                    st["at"][k.as_str()] = st["step"].clone();
                    st["last"] = json!(k);
                }
                st["path"] = Value::Null;
                st["step"] = json!(0);
                st["skipped"] = json!(true);
                write(w, &name, st)?;
                let _ = w.note(Actor::Citizen(name.clone()), TUTORED, json!({"by": name, "path": Value::Null, "what": "skipped"}));
                // The leave was held past level 100 for the road; off it, it is not.
                if let Some(f) = find_citizen(w, &name) {
                    combat::leave_by_level(w, &name, f.citizen);
                }
                return Ok(Outcome::new(
                    "Set down. Nothing here is required. `tutorial` takes it up again whenever you like, and `next` names one thing worth doing.",
                    json!({"tutorial": state(w, &name)}),
                ));
            }
            let Some(p) = path(&road) else {
                return Err(CommandError::precondition(format!(
                    "There is no road called {road}. The four: hunt, tell, keep, read. Or `tutorial skip`."
                )));
            };
            // Leaving one road for another keeps the place on the first.
            if let Some(k) = st["path"].as_str().map(str::to_string) {
                if k != p.key {
                    st["at"][k.as_str()] = st["step"].clone();
                }
            }
            let at = if st["path"].as_str() == Some(p.key) {
                st["step"].as_u64().unwrap_or(0) as usize
            } else {
                st["at"][p.key].as_u64().unwrap_or(0) as usize
            }
            .min(p.steps.len() - 1);
            // Watch 43 (and 41): a road's first step is `look`, and a name that had
            // looked before choosing was asked to look again before anything ticked.
            // Whoever is choosing a road has looked: the step is ticked at the start.
            let looked_already = at == 0 && p.steps.len() > 1 && p.steps[0].line == "look";
            let mut at = if looked_already { 1 } else { at };
            // Watch 49: the hunter's second step, `travel "The Fogbank"`, was given
            // to a name standing in the Fogbank, and the world refused it ("you are
            // in the Fogbank already"). A step already true where the name stands is
            // ticked at the start.
            while at + 1 < p.steps.len() && (p.steps[at].done)(w, &name, "", &Value::Null) {
                at += 1;
            }
            // (Watch 85: `tutorial keep` after digging, describing and inviting
            // gave "Step 5 of 5: describe" for a room described twice.) A road
            // whose last step is true already is walked, and is not begun again.
            if at + 1 == p.steps.len() && at > 0 && (p.steps[at].done)(w, &name, "", &Value::Null) {
                // (Watch 181, a phone: the card said "You set the read road down
                // at step 5 of 5. This takes it up there", `do it` said "walked
                // already... Nothing is begun", and the card said it again, "again
                // and again".) A road found walked is no longer one set down.
                {
                    let mut st = state(w, &name);
                    if st["at"][p.key].as_u64().is_some_and(|n| n > 0) {
                        st["at"][p.key] = json!(0);
                        write(w, &name, st)?;
                    }
                }
                return Ok(Outcome::new(
                    format!(
                        "The {}'s road is walked already: every one of its {} steps is a thing you have done. Nothing is begun. `next` says what is worth doing now, and `tutorial` lists the other roads.",
                        self::road(p),
                        p.steps.len()
                    ),
                    json!({"path": p.key, "walked": true}),
                ));
            }
            st["path"] = json!(p.key);
            st["step"] = json!(at);
            st["last"] = json!(p.key);
            st["skipped"] = json!(false);
            write(w, &name, st)?;
            let _ = w.note(Actor::Citizen(name.clone()), TUTORED, json!({"by": name, "path": p.key, "what": "chosen"}));
            // Watch 43: a passing name met `dig`, `petition`, `plead` and the Book as
            // walls, one at a time, after the walk to each.
            let passing_note = if p.key == "keep" && find_citizen(w, &name).is_some_and(|f| super::is_passing(w, f.citizen)) {
                " (Yours is a passing name, and this road is a kept name's from its third step: digging, petitions, pleading and the Visitors' Book all ask for one. `keep` makes yours kept, free the first time.)"
            } else {
                ""
            };
            Ok(Outcome::new(
                format!("{}{passing_note}", if looked_already {
                    format!(
                        "The {} road, then: {}. I tick each step when you do it, however you do it. You have looked already, so the first of five is ticked. {}",
                        p.key,
                        p.pitch,
                        step_said(w, &name, p, at)
                    )
                } else if at > 0 {
                    format!(
                        "The {} road again, where you left it. {}",
                        p.key,
                        step_said(w, &name, p, at)
                    )
                } else if done_paths(&state(w, &name)).iter().any(|k| k == p.key) {
                    // Watch 34: a finished road taken again began at step 1 and did
                    // not say it had been walked.
                    format!(
                        "You have walked the {} road to its end, and its memory was paid then, once. Here it is again from the first step, for the walking. {}",
                        p.key,
                        step_said(w, &name, p, 0)
                    )
                } else {
                    format!(
                        "The {} road, then: {}. I tick each step when you do it, however you do it. {}",
                        p.key,
                        p.pitch,
                        step_said(w, &name, p, 0)
                    )
                }),
                json!({"tutorial": state(w, &name)}),
            ))
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.next",
            "One sensible thing to do from where you stand: the step you are on, if the Docent is walking you down a road (`tutorial`), and otherwise whatever is most worth doing: mending, earning a first memory, a road not yet walked, a room that could stand higher, something not yet read. `next another` turns to something else. A read.",
        )
        .allowed(&[ActorKind::Citizen])
        .param("another", ParamType::String, false, "`another`: something else to do, turning through what there is"),
        Box::new(|w: &mut World, ctx, args: &Args| {
            super::me(w, ctx)?;
            let mut st = state(w, &ctx.actor);
            let name = ctx.actor.clone();
            // "Something else": the card turns to the next idea, and says it.
            let turn = matches!(args.str("another").unwrap_or("").trim().to_lowercase().as_str(), "another" | "else" | "other");
            // The line the card showed when "something else" was asked, and
            // what it was for.
            let before_turn = state(w, &name)["idea_last"].as_str().map(str::to_string);
            let before_key = state(w, &name)["idea_key"].clone();
            // (Watch 50: on a road, `next another` repeated the road's step. Asked for
            // something else, it is something else; the road keeps its place.)
            // (Watch 61: on a road and in a fight, plain `next` said the road's step,
            // `chunks`, and the read cost a round. In a fight it is about the fight.)
            let me_now = find_citizen(w, &name);
            let fighting = me_now.as_ref().is_some_and(|f| combat::engaged_with(w, f.citizen).is_some());
            let hurt_now = me_now.as_ref().is_some_and(|f| {
                combat::hp(w, f.citizen) < combat::max_hp(w, f.citizen) * 0.7
            });
            // (Watch 62: "a tutorial step overrode `rest` at 7/36".)
            // (Watch 181, a keyboard's eighteen dead cards and a phone's: "an old
            // card outlives room changes"; "hurt, do it, arrive at the Watch-fire,
            // card still `travel east`", and the second press went on to the
            // Ossuary. A name on a road got an idea only in a fight or badly hurt;
            // whole again, the world sent the road's step and no idea, and the page,
            // which shows ideas over a road its name has passed by, kept the last
            // one it had, for minutes and through rooms.) The page's card asks for
            // the idea whatever road is underfoot, and chooses which to show.
            let over = args.str("another").is_some_and(|a| a.trim() == "card over");
            if st["path"].as_str().and_then(path).is_none() || turn || fighting || hurt_now || over {
                // Watch 51 (the gate): every plain `next` turned the list, and the
                // place in it carried from room to room, so "from where you stand"
                // was luck: six rooms with a creature wanting a story gave `slips`.
                // In a new room the list starts at its top, which is what is here.
                let here = find_citizen(w, &name).and_then(|f| super::rooms::room_of(w, f.citizen)).map(|r| r.0);
                let card = args.str("another").is_some_and(|a| a.trim().starts_with("card"));
                let moved = st["idea_at"].as_u64() != here;
                // Watch 61: hurt at 15 of 30 the list began at "idea 4 of 11", and
                // `rest`, its first line, was never the one said. When a fight begins
                // or ends, or a name becomes hurt or whole, the list starts at its top.
                let state_now = format!("{}{}", if fighting { "f" } else { "" }, if hurt_now { "h" } else { "" });
                let changed = st["idea_state"].as_str().unwrap_or("") != state_now;
                if moved || changed {
                    st["idea_at"] = json!(here);
                    st["idea_state"] = json!(state_now);
                    st["idea_said"] = Value::Null;
                    st["turns"] = json!(0);
                    // (A fight begun or ended, hurt or whole: what was turned
                    // from in the other state is not held against this one.)
                    if changed {
                        if let Some(m) = st["passed"].as_object_mut() {
                            m.retain(|l, _| !["attack", "retreat", "rest"].contains(&l.as_str()));
                        }
                    }
                }
                st["idea"] = json!(0);
                let moved = moved || changed;
                if moved {
                    write(w, &name, st.clone())?;
                }
                // "Something else", or plain `next` asked again where it was just
                // answered and nothing sent since (the gate has no card to turn):
                // the line now first is passed by, and goes to the back.
                let listed = ideas(w, &name);
                let first = listed.first().map(|i| i.0.clone());
                // (Not in a fight, where the same word twice is the right answer
                // twice: Watch 62, "a second plain `next` in a fight gives `retreat`".)
                let again = !turn && !card && !fighting && first.is_some() && first.as_deref() == st["idea_said"].as_str();
                if turn || again {
                    let t = w.now().0;
                    // (The line the card last showed, if it is still among them:
                    // Watch 62, "a turn left the card unchanged", the card on the
                    // page being a moment older than the list it was turning.)
                    // (Watch 63, the gate: turned from `read drawers`, "offered once a
                    // room" and so already gone from the list, the turn passed by the
                    // line now first, which had never been shown, and the card came
                    // round to `attack` again with the third idea never said. A line
                    // shown and since gone needs no passing: what is first is new.)
                    let gone = turn
                        && st["idea_last"]
                            .as_str()
                            .is_some_and(|l| !listed.iter().any(|i| i.0 == l));
                    let shown = st["idea_last"]
                        .as_str()
                        .filter(|l| turn && listed.iter().any(|i| i.0 == *l))
                        .map(str::to_string)
                        .or(first.clone())
                        .filter(|_| !gone);
                    // (Watch 164, two seats: "`next` sets it down", and one `next`
                    // kept the hold, a second dropped it with no word, and twice
                    // two did not.) A turn while the held thing leads sets it down
                    // at once, and says so.
                    if turn
                        && listed.first().is_some_and(|i| {
                            i.1.contains(super::ladder::HELD_SAYS)
                                || i.1.contains(AUD_HELD_SAYS)
                                || i.1.contains(HUNT_HELD_SAYS)
                                || i.1.contains(ROOM_HELD_SAYS)
                        })
                    {
                        if let Some(k) = st["held"]["key"].as_str().map(str::to_string) {
                            st["heldoff"][k.as_str()] = json!(t + PASSED_MS);
                            st["turned_keys"][k.as_str()] = json!(t);
                            st["held"] = Value::Null;
                            // (Watch 173: "set that down for twenty minutes (it was
                            // leading with travel "The Mudroom")", and ninety
                            // seconds on the card led with it again: the hold was
                            // set down and the line was not.)
                            if let Some(l) = listed.first().map(|i| i.0.clone()) {
                                st["passed"][l.as_str()] = json!(t);
                                st["downed"][l.as_str()] = json!(t);
                            }
                            // (Watch 172: "what did I set down?")
                            let what = listed.first().map(|i| written(&i.0)).unwrap_or_default();
                            combat::narrate(w, &name, format!("The card has set that down for twenty minutes, passed by or turned from (it was leading with `{what}`). It is still open to you (`ladder`, `wants`, `board`)."));
                        }
                    }
                    if let Some(l) = &shown {
                        st["passed"][l] = json!(t);
                        // D211 a: and turned from by the name's own hand, which
                        // is what moves a thing in the ranking.
                        st["turned"][l.as_str()] = json!(t);
                        for k in ["idea_key", "idea_put_by"] {
                            if let Some(key) = st[k].as_str().map(str::to_string) {
                                st["turned_keys"][key.as_str()] = json!(t);
                            }
                        }
                        // D187 a: a held errand turned from is set down for twenty
                        // minutes, and the card takes up another.
                        if listed.iter().any(|i| &i.0 == l && (i.1.ends_with(super::ladder::HELD_SAYS) || i.1.ends_with(AUD_HELD_SAYS) || i.1.ends_with(HUNT_HELD_SAYS) || i.1.ends_with(ROOM_HELD_SAYS))) {
                            if let Some(k) = st["held"]["key"].as_str().map(str::to_string) {
                                st["heldoff"][k.as_str()] = json!(t + PASSED_MS);
                                st["held"] = Value::Null;
                                st["downed"][l.as_str()] = json!(t);
                            }
                        }
                    }
                    if let Some(m) = st["passed"].as_object_mut() {
                        m.retain(|_, v| v.as_i64().is_some_and(|a| t - a < PASSED_MS));
                    }
                    st["turns"] = json!(st["turns"].as_u64().unwrap_or(0) + 1);
                    write(w, &name, st.clone())?;
                    // Every one of them turned from: the card starts again at its top.
                    let all = ideas(w, &name);
                    if !all.is_empty() && all.iter().all(|(l, _)| st["passed"][l].is_i64()) {
                        // (Watch 176: "`next another` drops it", and a second
                        // `next another` brought the same listener back: what was
                        // set down stays passed its twenty minutes, whatever else
                        // comes round again.)
                        let mut kept = serde_json::Map::new();
                        if let Some(d) = st["downed"].as_object() {
                            for (l, at) in d {
                                if at.as_i64().is_some_and(|a| t - a < PASSED_MS) {
                                    kept.insert(l.clone(), at.clone());
                                }
                            }
                        }
                        st["downed"] = Value::Object(kept.clone());
                        st["turned"] = Value::Object(kept.clone());
                        st["passed"] = Value::Object(kept);
                        st["turns"] = json!(0);
                        // (Watch 197, two seats: the card come round again was
                        // the very card just turned from, "14 other offers
                        // followed".) Come round, the card begins with another
                        // than the one the name has this moment turned from.
                        if all.len() > 1 {
                            if let Some(l) = before_turn.as_deref() {
                                st["passed"][l] = json!(t);
                                st["turned"][l] = json!(t);
                            }
                        }
                        write(w, &name, st.clone())?;
                    }
                }
                let mut now = idea(w, &name, &st);
                // (Watch 182, a keyboard with four errands open: "no card at all on
                // screen"; "`next another`: look."; "travel The Mudroom (You keep no
                // room): I have 4 open errands". D193 a shows an errand once and
                // puts it by for twenty minutes if another line is sent; a few
                // minutes of play put every errand by, and the card was housekeeping
                // or nothing.) When the card has nothing, or only housekeeping, what
                // was shown and not taken a minute ago or more comes back.
                if put_by_back(&mut st, &now, turn, w.now().0) {
                    write(w, &name, st.clone())?;
                    now = idea(w, &name, &st);
                }
                // (Watch 195, three seats, a dozen times: "something else", and
                // the identical card, four taps: it was all the card had.) Asked
                // for something else and with nothing else to show, the card
                // says so.
                // (Watches 195 to 197, every seat that pressed the arrow: the very
                // card again, with others behind it: every thing turned from,
                // and the first of them was first once more.) Asked for
                // something else, with more than one card to show, the card is
                // another: what was turned from is forgotten, but for the card
                // just turned from, and the card begins again without it.
                if turn
                    && now["of"].as_u64().unwrap_or(1) > 1
                    && before_turn
                        .as_deref()
                        .zip(now["line"].as_str())
                        .is_some_and(|(a, b)| same_line(a, b))
                    && now["why"]
                        .as_str()
                        .and_then(|y| hold_key_of(w, &name, &st, w.now().0, y))
                        .map(Value::String)
                        .unwrap_or(Value::Null)
                        == before_key
                {
                    let t = w.now().0;
                    st["turned"] = json!({});
                    st["turned_keys"] = json!({});
                    st["passed"] = json!({});
                    if let Some(l) = before_turn.as_deref() {
                        st["turned"][l] = json!(t);
                        st["passed"][l] = json!(t);
                    }
                    if let Some(k) = before_key.as_str() {
                        st["turned_keys"][k] = json!(t);
                    }
                    write(w, &name, st.clone())?;
                    now = idea(w, &name, &st);
                    // (And where that is the same card still: by its line.)
                    if before_turn
                        .as_deref()
                        .zip(now["line"].as_str())
                        .is_some_and(|(a, b)| same_line(a, b))
                    {
                        if let Some(l) = now["line"].as_str().map(str::to_string) {
                            st["stuck"][l.as_str()] = json!(t);
                            write(w, &name, st.clone())?;
                            now = idea(w, &name, &st);
                        }
                    }
                }
                // (Watch 196, the auditor: "slips -> slips: SAME, NOT SAID": the
                // page asks for the card again after every reply, and that
                // asking had no word of it.) It is said while that card stands,
                // for two minutes.
                let same_again = turn
                    && before_turn
                        .as_deref()
                        .zip(now["line"].as_str())
                        .is_some_and(|(a, b)| same_line(a, b));
                if same_again {
                    st["only"] = json!({"line": now["line"], "at": w.now().0});
                } else if turn {
                    st["only"] = Value::Null;
                }
                let still_only = st["only"]["line"].is_string()
                    && st["only"]["line"] == now["line"]
                    && st["only"]["at"].as_i64().is_some_and(|at| w.now().0 - at < 120_000);
                // (Watch 197, two seats, their worst: "this is all the card has",
                // and "14+ other offers followed, each under it": it was said
                // whenever the same line came back, and kept for two minutes.)
                // It is said of a card that is the only one there is.
                if (same_again || still_only) && now["of"].as_u64().unwrap_or(1) <= 1 {
                    let why = now["why"].as_str().unwrap_or("").to_string();
                    if !why.contains("is all the card has") {
                        // (Watch 196, three seats: said "past the cut": first, then.)
                        now["why"] = json!(format!("You asked for something else: this is all the card has from where you stand (the boards have the rest: `hunt`, `ladder`, `audience`). {why}"));
                    }
                }
                // D156 a: the first time another name in the room leads the card is
                // kept, with nothing yet sent since.
                if now["why"].as_str().is_some_and(|y| y.contains(LEAD_SAYS)) {
                    let t = w.now().0;
                    // (Watch 116, a phone: "a passer-by hijacks the card… it flickers
                    // back every 3 s or so". The lead was kept by its line, and the
                    // line is `tell` or `flyting` by turns as a flyting stands open
                    // or not: each change was a new lead. It is kept by whose it is.)
                    let who = now["line"].as_str().and_then(|l| l.split_whitespace().nth(1)).unwrap_or("").to_string();
                    let same = st["lead"]["line"] == json!(who)
                        && st["lead"]["at"].as_i64().is_some_and(|a| t - a < LEAD_MS);
                    if !same {
                        st["lead"] = json!({"line": who, "at": t, "sent": 0});
                        write(w, &name, st.clone())?;
                    }
                }
                // D193 a: what the card would keep to, were this line taken up, is
                // noted with the line as it is shown.
                let would = now["why"]
                    .as_str()
                    .and_then(|y| hold_key_of(w, &name, &st, w.now().0, y))
                    .map(Value::String)
                    .unwrap_or(Value::Null);
                // (Watch 182, a phone: `travel "The Lamp Table"`, for Fidelle's
                // wanted story, shown three times and passed over, then taken:
                // "on arrival the card is `story lampmoth`, Fidelle forgotten". A
                // listener put by was still the card's line where nothing else
                // was, and taken up it was not held.) What the line is for is
                // noted though it is put by, so that taking it up takes it up.
                let put_by = if would.is_null() {
                    now["why"]
                        .as_str()
                        .and_then(|y| {
                            aud_of(y)
                                .map(|n| format!("aud:{n}"))
                                .or_else(|| hunt_of(y).map(|k| format!("hunt:{k}")))
                                .or_else(|| {
                                    y.contains("What level ")
                                        .then(|| super::ladder::key_in(w, y))
                                        .flatten()
                                })
                        })
                        .map(Value::String)
                        .unwrap_or(Value::Null)
                } else {
                    Value::Null
                };
                // (Watch 192, three seats, six loops: "travel west", then
                // "Something hunts here… East is The Undertow", then "travel
                // west" again.) The room a card would have the name leave,
                // noted with the line: taken, no walk leads back into it.
                let flee = now["why"]
                    .as_str()
                    .filter(|y| y.contains("Something hunts here"))
                    .filter(|_| now["line"].as_str().is_some_and(|l| l.starts_with("travel")))
                    .and_then(|_| super::find_citizen(w, &name))
                    .and_then(|f| super::rooms::room_of(w, f.citizen))
                    .and_then(|r| plain_str(w, r, ROOM, "name"))
                    .map(|r| Value::String(r.to_string()))
                    .unwrap_or(Value::Null);
                if now["line"].is_string()
                    && (now["line"] != st["idea_last"]
                        || would != st["idea_key"]
                        || put_by != st["idea_put_by"]
                        || flee != st["idea_flee"])
                {
                    st["idea_last"] = now["line"].clone();
                    st["idea_key"] = would;
                    st["idea_put_by"] = put_by;
                    st["idea_flee"] = flee;
                    write(w, &name, st.clone())?;
                }
                if !card {
                    st["idea_said"] = now["line"].clone();
                    // "(Offered once a room.)" is kept to: said by a plain `next`, a
                    // room's own thing to read is not said there again (Watch 61:
                    // `read water`, each time the list came round).
                    if now["why"].as_str().is_some_and(|y| y.contains("(Offered once a room.)")) {
                        if let Some(key) = me_now
                            .as_ref()
                            .and_then(|f| super::rooms::room_of(w, f.citizen))
                            .and_then(|r| plain_str(w, r, ROOM, "key"))
                            .map(str::to_string)
                        {
                            let mut list: Vec<Value> = st["nouns"].as_array().cloned().unwrap_or_default();
                            if !list.iter().any(|k| k.as_str() == Some(&key)) {
                                list.push(json!(key));
                                st["nouns"] = json!(list);
                            }
                        }
                    }
                }
                // Watch 60: "travel Mudroom: you keep no room" was the card's answer
                // five times to a name that did not want a room. A line said three
                // times and not taken goes to the back for an hour.
                // (Of a plain `next` only: the page's card asks after every statement,
                // and turning it is its own way of passing a line by.)
                if let Some(l) = now["line"]
                    .as_str()
                    .map(str::to_string)
                    .filter(|_| !card && !turn)
                {
                    let t = w.now().0;
                    let fresh = st["shown"][&l]["at"]
                        .as_i64()
                        .is_some_and(|a| t - a < 3_600_000);
                    let n = if fresh {
                        st["shown"][&l]["n"].as_u64().unwrap_or(0)
                    } else {
                        0
                    };
                    let at = if fresh {
                        st["shown"][&l]["at"].clone()
                    } else {
                        json!(t)
                    };
                    st["shown"][&l] = json!({"n": n + 1, "at": at});
                    // (The map is small: what has aged out is dropped.)
                    if let Some(m) = st["shown"].as_object_mut() {
                        m.retain(|_, v| v["at"].as_i64().is_some_and(|a| t - a < 3_600_000));
                    }
                }
                if moved || turn || !card {
                    write(w, &name, st.clone())?;
                }
                if turn || args.str("another").is_some_and(|a| a.trim().starts_with("card")) {
                    let said = match now["line"].as_str() {
                        Some(l) => format!("`{}`: {} {}", written(l), now["why"].as_str().unwrap_or(""), counted(&now)),
                        // (Watch 182, three seats: "`next another` answered only
                        // `look.`", a minute lost each.) With nothing on the card,
                        // the three lists that always have something are named.
                        None => "The card has nothing from where you stand just now. `ladder` lists the errands open to you, `hunt` the fights that are your size, and `wants` who would hear a story.".to_string(),
                    };
                    return Ok(Outcome::new(said, json!({"tutorial": st, "idea": now})));
                }
                // After a road (or a skip) plain `next` is the card's own line, from
                // where you stand; before one, it is the question of which road.
                let after = !done_paths(&st).is_empty() || st["skipped"] == json!(true);
                let said = match now["line"].as_str() {
                    Some(l) => format!(
                        "`{}`: {} {}{}",
                        written(l),
                        now["why"].as_str().unwrap_or(""),
                        counted(&now),
                        // Watch 49: before a road, plain `next` said "nothing here is
                        // required" five times to a name the Docent had told it would
                        // "always name one thing worth doing".
                        // (Watch 59: "a first hour", to a name at level 50 two hours old.)
                        if after { "" } else if super::find_citizen(w, &ctx.actor).is_some_and(|f| super::combat::spared(w, f.citizen)) { " Or be walked through a first hour: `tutorial hunt`, `tutorial tell`, `tutorial keep` or `tutorial read`." } else { " The four roads are still there to be walked from their first step: `tutorial hunt`, `tutorial tell`, `tutorial keep` or `tutorial read`." }
                    ),
                    None => format!("{} (`next another`: something else.)", suggestion(w, &ctx.actor)),
                };
                return Ok(Outcome::new(said, json!({"tutorial": st, "idea": now})));
            }
            let said = match st["path"].as_str().and_then(path) {
                Some(p) => {
                    let i = (st["step"].as_u64().unwrap_or(0) as usize).min(p.steps.len() - 1);
                    step_said(w, &name, p, i)
                }
                None => suggestion(w, &ctx.actor),
            };
            Ok(Outcome::new(said, json!({"tutorial": st})))
        }),
    );
}

#[cfg(test)]
mod order_tests {
    use super::*;

    fn tier_of(line: &str, why: &str, here: bool, hunted: bool, peril: bool) -> u8 {
        let seen = Seen {
            line,
            why,
            here,
            hunted,
            peril,
            behind: false,
        };
        ORDER
            .iter()
            .find(|r| (r.2)(&seen))
            .map_or(TIER_ELSE, |r| r.0)
    }

    /// D159 a: the order every seat of six Watches asked for, held in one place.
    #[test]
    fn the_cards_order_is_the_table_and_reads_as_it_was_asked_for() {
        let word = tier_of(
            "travel \"The Mudroom\"",
            "2 steps. You carry a word from Ada for Hob: \u{201c}kettle\u{201d}.",
            false,
            false,
            false,
        );
        let debt = tier_of(
            "deeds",
            "Teague holds 40. Mend and steady first (you are hurt): this says where.",
            false,
            false,
            false,
        );
        let hunt = tier_of("attack hollow", "Sized up: yours.", true, true, false);
        let room = tier_of("read slip", "A slip lies here.", true, false, false);
        let door = tier_of(
            "where \"The Ossuary\"",
            &format!("You are 8 short of it: {DOOR_NEARLY}. This says the way."),
            false,
            false,
            false,
        );
        let pays = tier_of(
            "travel \"The Gallery\"",
            &format!("2 steps. A sitter is there: {PAYS_BEST}."),
            false,
            false,
            false,
        );
        let far = tier_of(
            "where \"The Gallery\"",
            &format!("You are 58 short of it: {DOOR_NEXT}."),
            false,
            false,
            false,
        );
        let walk = tier_of("travel \"The Roost\"", "Your room.", false, false, false);
        let list = tier_of("lore", "You have read 3 of 9.", false, false, false);
        let plaque = tier_of(
            "read plaque",
            "A few lines. (Offered once a room.)",
            true,
            false,
            false,
        );
        let order = [word, debt, hunt, room, door, pays, far, walk, list];
        assert!(order.windows(2).all(|w| w[0] < w[1]), "{order:?}");
        // A room's plaque is a list, though it is in the room.
        assert_eq!(plaque, list);
        // Badly hurt, how long until whole is said before anything.
        assert!(tier_of("rest", "You are hurt.", true, false, true) < word);
        assert_eq!(tier_of("rest", "You are hurt.", true, false, false), room);
        // A fight here is the room's own thing where nothing hunts.
        assert_eq!(tier_of("attack wisp", "A wisp.", true, false, false), room);
    }
}
