//! C13 (David, 12-06: "let's build c13"): the Branch Line.
//!
//! One train, five halts, one carriage. The halts are a room each at the edge of
//! five districts (`halt` from the Postern, the Namery, the Orchard, the Lookout
//! and the Midden); the carriage is a room while it moves. The train goes round
//! every fifteen minutes by the world's clock: a minute standing at each halt, two
//! minutes to the next. Where it is depends on the clock and nothing else, so the
//! timetable on every platform is true. `travel board` at a halt while it stands;
//! `travel out` in the carriage while it stands. Miss it and wait, or walk.
//!
//! The booking office is closed. The day's tickets are left under the bench at one
//! halt, and the notice says which only as a time: the halt the train leaves at so
//! many minutes past. Reading the timetable right finds it (`take ticket` there).
//! An inspector walks the train as it pulls out: a ticket is clipped (a small
//! memory, once a day); a passenger without one rides to the next halt on the
//! company's good nature and is shown the platform. Pigeons keep the platforms.

use super::{find_citizen, plain_str, CITIZEN, ROOM};
use crate::world::World;
use foxing_log::Actor;
use foxing_registry::{CommandError, Outcome};
use foxing_store::{EntityId, Field, StoreEvent};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// The carriage's key.
pub const CARRIAGE: &str = "branch-carriage";
/// A halt: its key, the name on its board, the room it is off, and what goes by
/// the window on the way to the next.
pub struct Halt {
    pub key: &'static str,
    pub name: &'static str,
    pub off: &'static str,
    pub window: &'static str,
}

/// In the order the train calls.
pub const HALTS: &[Halt] = &[
    Halt { key: "halt-postern", name: "Postern Road", off: "postern", window: "the back of the Library goes by, all drainpipes, and then a wall with one lit window that is never the same window twice" },
    Halt { key: "halt-namery", name: "Namery Halt", off: "namery", window: "the line runs between two hedges that someone has labelled, and then the first of the unripe trees" },
    Halt { key: "halt-orchard", name: "Orchard Platform", off: "orchard", window: "the Stopped Clocktower turns slowly in the window, showing its one hour from every side, and then there is only meadow, sighing" },
    Halt { key: "halt-lookout", name: "Lookout End", off: "trail-lookout", window: "the train comes down off the high ground backwards, as far as anyone can tell, into fog that has things forgotten in it" },
    Halt { key: "halt-midden", name: "Midden Sidings", off: "midden", window: "a long heap goes by, and goes by, and a rag on a stick that may be a signal; then the back of the Library again, drainpipes first" },
];

const MINUTE: i64 = 60_000;
/// A minute standing, two moving: three to a halt, fifteen round.
pub const STANDS_MS: i64 = MINUTE;
pub const LEG_MS: i64 = 3 * MINUTE;
pub const ROUND_MS: i64 = LEG_MS * HALTS.len() as i64;
/// What a clipped ticket is worth, once a day.
pub const CLIPPED_XP: f64 = 15.0;
/// The train called or pulled out: `{halt, standing}`. Public.
pub const TRAIN: &str = "disremembered.branch_train";
/// A ticket was found, or clipped: `{by, what, halt}`. Public.
pub const TICKET: &str = "disremembered.branch_ticket";

/// Where the train is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum At {
    /// Standing at a halt, for this long yet.
    Standing(usize, i64),
    /// Between two halts, arriving in this long.
    Moving(usize, usize, i64),
}

/// Where the train is at `now` (ms): the clock decides, and nothing else.
pub fn at(now: i64) -> At {
    let q = now.rem_euclid(ROUND_MS);
    let i = (q / LEG_MS) as usize;
    let r = q % LEG_MS;
    if r < STANDS_MS {
        At::Standing(i, STANDS_MS - r)
    } else {
        At::Moving(i, (i + 1) % HALTS.len(), LEG_MS - r)
    }
}

/// A count of the train's stirrings: it changes when the train calls or pulls out.
fn phase(now: i64) -> i64 {
    now.div_euclid(LEG_MS) * 2 + i64::from(now.rem_euclid(LEG_MS) >= STANDS_MS)
}

/// How long until the train next stands at halt `i`, from `now` (0 while it stands).
pub fn due_in(now: i64, i: usize) -> i64 {
    let q = now.rem_euclid(ROUND_MS);
    let arrives = i as i64 * LEG_MS;
    if q >= arrives && q < arrives + STANDS_MS {
        0
    } else {
        (arrives - q).rem_euclid(ROUND_MS)
    }
}

fn past_hour(ms: i64) -> String {
    format!(":{:02}", ms.rem_euclid(3_600_000) / MINUTE)
}

fn halt_of(world: &World, room: EntityId) -> Option<usize> {
    let key = plain_str(world, room, ROOM, "key")?;
    HALTS.iter().position(|h| h.key == key)
}

/// Whether a room is one of the line's platforms.
pub fn is_platform(world: &World, room: EntityId) -> bool {
    halt_of(world, room).is_some()
}

fn is_carriage(world: &World, room: EntityId) -> bool {
    plain_str(world, room, ROOM, "key") == Some(CARRIAGE)
}

fn day(now: i64) -> i64 {
    now.div_euclid(86_400_000)
}

/// Where the day's tickets lie, and the minute past the hour the notice gives for
/// it: a time the train LEAVES that halt.
pub fn ticket_today(now: i64) -> (usize, i64) {
    let d = day(now);
    let halt = (d * 7 + 3).rem_euclid(HALTS.len() as i64) as usize;
    let quarter = (d * 5 + 1).rem_euclid(4);
    (halt, halt as i64 * 3 + 1 + quarter * 15)
}

fn mine(world: &World, actor: &str) -> Value {
    find_citizen(world, actor)
        .and_then(|f| world.store.entity(f.citizen))
        .and_then(|e| e.components.get(CITIZEN))
        .and_then(|c| c.fields.get("branch"))
        .and_then(|f| match f {
            Field::Plain(v) => Some(v.clone()),
            _ => None,
        })
        .unwrap_or_else(|| json!({}))
}

fn set_mine(world: &mut World, actor: &str, v: Value) -> Result<(), CommandError> {
    let f = find_citizen(world, actor)
        .ok_or_else(|| CommandError::precondition("You are nowhere; log in again."))?;
    let mut changes = BTreeMap::new();
    changes.insert("branch".into(), Field::Plain(v));
    super::set_citizen_fields(world, actor, f.citizen, changes)
}

/// Whether a name holds today's ticket.
pub fn has_ticket(world: &World, actor: &str) -> bool {
    mine(world, actor)["ticket"].as_i64() == Some(day(world.now().0))
}

fn names_in(world: &World, room: EntityId) -> Vec<(EntityId, String)> {
    world
        .store
        .children(room)
        .filter(|e| e.kind == "citizen")
        .filter_map(|e| e.owner.clone().map(|o| (e.id, o)))
        .collect()
}

fn tell_room(world: &mut World, room: EntityId, text: &str) {
    let to: Vec<String> = names_in(world, room)
        .into_iter()
        .filter(|(c, _)| super::presence::is_here(world, *c))
        .map(|(_, n)| n)
        .collect();
    super::combat::narrate_many(world, &to, text.to_string());
}

fn put(world: &mut World, actor: &str, citizen: EntityId, to: EntityId) -> Result<(), String> {
    super::combat::leave_fight(world, actor, citizen)?;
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
    Ok(())
}

/// What `look` adds on a platform or in the carriage.
pub fn look_line(world: &World, room: EntityId, actor: &str) -> Option<String> {
    let now = world.now().0;
    if let Some(i) = halt_of(world, room) {
        let board = match at(now) {
            At::Standing(h, left) if h == i => format!(
                "The train stands at the platform with its one door open; it leaves in {} (`travel board`).",
                super::combat::human(left)
            ),
            _ => {
                let due = due_in(now, i);
                format!(
                    "No train. The board, which is chalk, says the next is due at {} past ({}); it stands a minute, and `travel board` (or `board`) gets on while it does. Miss it and wait, or walk.",
                    past_hour(now + due),
                    super::combat::human(due)
                )
            }
        };
        return Some(format!(
            "{board} A timetable is pasted inside a glass case, and under it a notice about tickets (`read timetable`).{}",
            if has_ticket(world, actor) { " You have today's ticket." } else { "" }
        ));
    }
    if is_carriage(world, room) {
        let ticket = if has_ticket(world, actor) {
            " Your ticket is in your hand, where a ticket goes when an inspector is about."
        } else {
            " You have no ticket. The inspector is at the far end, working this way with great thoroughness."
        };
        return Some(match at(now) {
            At::Standing(h, left) => format!(
                "The train stands at {}; the door is open for {} more (`travel out`).{ticket}",
                HALTS[h].name,
                super::combat::human(left)
            ),
            At::Moving(a, b, left) => format!(
                "Between {} and {}: {}. {} in {}.{ticket}",
                HALTS[a].name,
                HALTS[b].name,
                HALTS[a].window,
                HALTS[b].name,
                super::combat::human(left)
            ),
        });
    }
    None
}

/// The timetable as it is pasted up, and the notice under it.
pub fn timetable(world: &World, here: Option<usize>) -> String {
    let now = world.now().0;
    let mut lines = vec![
        "THE BRANCH LINE. One train, all stations, round and round. Minutes past each hour, by the world's clock.".to_string(),
        format!("{:<18} {:<20} {}", "", "arrives", "leaves"),
    ];
    for (i, h) in HALTS.iter().enumerate() {
        let times = |off: i64| -> String {
            (0..4)
                .map(|k| format!(":{:02}", i as i64 * 3 + off + k * 15))
                .collect::<Vec<_>>()
                .join(" ")
        };
        lines.push(format!(
            "{:<18} {:<20} {}{}",
            h.name,
            times(0),
            times(1),
            if here == Some(i) {
                "   (you are here)"
            } else {
                ""
            }
        ));
    }
    lines.push(format!(
        "Each halt is off a room of the world: {}.",
        HALTS
            .iter()
            .map(|h| format!(
                "{} off {}",
                h.name,
                super::rooms::room_by_key(world, h.off)
                    .and_then(|r| plain_str(world, r, ROOM, "name"))
                    .unwrap_or(h.off)
            ))
            .collect::<Vec<_>>()
            .join("; ")
    ));
    let (_, minute) = ticket_today(now);
    lines.push(format!(
        "NOTICE. The booking office is closed, and has been since before it opened. Today's tickets have been left for collection under the bench at the halt the train LEAVES at {} minutes past the hour. (`take ticket` there. A passenger without one is carried to the next halt on the company's good nature, which extends exactly that far.) The pigeons are not staff.",
        minute
    ));
    lines.join("\n")
}

/// `read timetable` (or the notice, the board, a ticket) on a platform or aboard.
pub fn read(world: &World, room: EntityId, actor: &str, arg: &str) -> Option<Outcome> {
    let here = halt_of(world, room);
    if here.is_none() && !is_carriage(world, room) {
        return None;
    }
    let a = arg.trim().trim_matches('"').to_lowercase();
    let first = a.split_whitespace().next().unwrap_or("");
    match first {
        "timetable" | "notice" | "board" | "times" | "table" | "case" | "" => Some(Outcome::new(
            timetable(world, here),
            json!({"halts": HALTS.iter().map(|h| h.name).collect::<Vec<_>>(), "round_ms": ROUND_MS, "stands_ms": STANDS_MS}),
        )),
        "ticket" => Some(Outcome::new(
            if has_ticket(world, actor) {
                "Your ticket: BRANCH LINE. ALL STATIONS. ONE DAY. NOT TRANSFERABLE TO PIGEONS. On the back, in pencil, a sum somebody did not finish."
            } else {
                "You have no ticket to read. The notice under the timetable says where today's were left."
            },
            json!({"ticket": has_ticket(world, actor)}),
        )),
        _ => None,
    }
}

/// `take ticket` on a platform: there, if the timetable was read right.
pub fn take(
    world: &mut World,
    actor: &str,
    room: EntityId,
    arg: &str,
) -> Option<Result<Outcome, CommandError>> {
    let a = arg.trim().trim_matches('"').to_lowercase();
    if !a.contains("ticket") {
        return None;
    }
    if is_carriage(world, room) {
        return Some(Err(CommandError::precondition("There are no tickets on the train; that is rather the inspector's point. They are under a bench, at a halt (`read timetable`).")));
    }
    let i = halt_of(world, room)?;
    if has_ticket(world, actor) {
        return Some(Err(CommandError::precondition(
            "You have today's ticket already. One is all the bench will part with.",
        )));
    }
    let (halt, minute) = ticket_today(world.now().0);
    if i != halt {
        return Some(Err(CommandError::precondition(format!(
            "You look under the bench at {}. A pigeon looks back, and is not a ticket. The notice says the halt the train LEAVES at {minute} minutes past; the timetable says which that is.",
            HALTS[i].name
        ))));
    }
    let mut m = mine(world, actor);
    m["ticket"] = json!(day(world.now().0));
    if let Err(e) = set_mine(world, actor, m) {
        return Some(Err(e));
    }
    let _ = world.note(
        Actor::Citizen(actor.to_string()),
        TICKET,
        json!({"by": actor, "what": "found", "halt": HALTS[i].name}),
    );
    Some(Ok(Outcome::new(
        format!(
            "Under the bench at {}, held down with half a brick: a shallow tin of tickets. You take one. BRANCH LINE. ALL STATIONS. ONE DAY. It is good on every leg until the world's midnight, and the inspector will want to see it once.",
            HALTS[i].name
        ),
        json!({"ticket": true, "halt": HALTS[i].name}),
    )))
}

/// `travel` on a platform or in the carriage, where the train is the door.
pub fn travel(
    world: &mut World,
    actor: &str,
    citizen: EntityId,
    room: EntityId,
    exit: &str,
) -> Option<Result<Outcome, CommandError>> {
    let now = world.now().0;
    let exit = exit.trim().to_lowercase();
    if let Some(i) = halt_of(world, room) {
        if !matches!(
            exit.as_str(),
            "board" | "train" | "aboard" | "carriage" | "on"
        ) {
            return None;
        }
        return Some(match at(now) {
            At::Standing(h, left) if h == i => {
                let Some(car) = super::rooms::room_by_key(world, CARRIAGE) else {
                    return Some(Err(CommandError::precondition(
                        "The train is not in this world.",
                    )));
                };
                if let Err(e) = put(world, actor, citizen, car) {
                    return Some(Err(CommandError::internal(e)));
                }
                tell_others(
                    world,
                    car,
                    actor,
                    &format!("{actor} gets on at {}.", HALTS[i].name),
                );
                Ok(Outcome::new(
                    format!(
                        "You step up into the carriage. The door will close in {}, and the next halt is {}, two minutes on. {}",
                        super::combat::human(left),
                        HALTS[(i + 1) % HALTS.len()].name,
                        if has_ticket(world, actor) { "You have your ticket." } else { "You have no ticket; the inspector will have a view on that as the train pulls out." }
                    ),
                    json!({"aboard": true, "at": HALTS[i].name, "leaves_in_ms": left}),
                ))
            }
            _ => {
                let due = due_in(now, i);
                Err(CommandError::precondition(format!(
                    "There is no train to board: the platform is all platform. The next is due at {} past, in {}, and stands a minute. Miss it and wait, or walk (`travel out`).",
                    past_hour(now + due),
                    super::combat::human(due)
                )))
            }
        });
    }
    if !is_carriage(world, room) {
        return None;
    }
    Some(match at(now) {
        At::Standing(h, _) => {
            let Some(platform) = super::rooms::room_by_key(world, HALTS[h].key) else {
                return Some(Err(CommandError::precondition("The halt is not in this world.")));
            };
            if let Err(e) = put(world, actor, citizen, platform) {
                return Some(Err(CommandError::internal(e)));
            }
            Ok(Outcome::new(
                format!(
                    "You step down onto the platform at {}. {} `travel out` leaves the halt; `look` has the page.",
                    HALTS[h].name,
                    plain_str(world, platform, ROOM, "description").unwrap_or("").split(". ").next().map(|s| format!("{}.", s.trim_end_matches('.'))).unwrap_or_default()
                ),
                json!({"aboard": false, "at": HALTS[h].name}),
            ))
        }
        At::Moving(a, b, left) => Err(CommandError::precondition(format!(
            "The train is between {} and {}, and the door is a wall until it stops: {} in {}. (`{exit}` will do then; any word does, there being one door.)",
            HALTS[a].name,
            HALTS[b].name,
            HALTS[b].name,
            super::combat::human(left)
        ))),
    })
}

fn tell_others(world: &mut World, room: EntityId, except: &str, text: &str) {
    let to: Vec<String> = names_in(world, room)
        .into_iter()
        .filter(|(c, n)| n != except && super::presence::is_here(world, *c))
        .map(|(_, n)| n)
        .collect();
    super::combat::narrate_many(world, &to, text.to_string());
}

/// Every tick: when the train calls or pulls out, and anyone is there to know.
pub fn sweep(world: &mut World) -> Result<(), String> {
    let Some(car) = super::rooms::room_by_key(world, CARRIAGE) else {
        return Ok(());
    };
    let now = world.now().0;
    let ph = phase(now);
    let last = super::plain_num(world, car, ROOM, "train").map(|v| v as i64);
    if last == Some(ph) {
        return Ok(());
    }
    let aboard = names_in(world, car);
    let platforms: Vec<(usize, EntityId)> = HALTS
        .iter()
        .enumerate()
        .filter_map(|(i, h)| super::rooms::room_by_key(world, h.key).map(|r| (i, r)))
        .collect();
    let anyone = !aboard.is_empty()
        || platforms
            .iter()
            .any(|(_, r)| !names_in(world, *r).is_empty());
    // With nobody aboard and nobody waiting the train runs unrecorded: it is where
    // the clock says whether or not it is written down.
    if !anyone {
        return Ok(());
    }
    let mut fields = world
        .store
        .entity(car)
        .and_then(|e| e.components.get(ROOM))
        .map(|c| c.fields.clone())
        .unwrap_or_default();
    fields.insert("train".into(), Field::Plain(json!(ph)));
    world
        .record(
            Actor::Driver,
            StoreEvent::ComponentSet {
                id: car,
                component: ROOM.into(),
                fields,
            },
        )
        .map_err(|e| e.to_string())?;
    match at(now) {
        At::Standing(h, _) => {
            let platform = platforms.iter().find(|(i, _)| *i == h).map(|(_, r)| *r);
            // Shown the platform: whoever the inspector found without a ticket.
            for (citizen, name) in &aboard {
                let mut m = mine(world, name);
                if m["warned"] == true {
                    m["warned"] = json!(false);
                    let _ = set_mine(world, name, m);
                    if has_ticket(world, name) {
                        continue;
                    }
                    if let Some(p) = platform {
                        put(world, name, *citizen, p)?;
                        super::combat::narrate(
                            world,
                            name,
                            format!(
                                "{}. The inspector opens the door for you with great courtesy and then stands in it. You are on the platform. (Today's tickets are under a bench; `read timetable` says which.)",
                                HALTS[h].name
                            ),
                        );
                    }
                }
            }
            tell_room(world, car, &format!("The train draws into {} and stops with a sigh it has been saving. The door is open for a minute (`travel out`).", HALTS[h].name));
            if let Some(p) = platform {
                tell_room(world, p, "The train comes in, on time by its own account. The pigeons go up all at once and come down exactly where they were. The door is open for a minute (`travel board`).");
            }
            let _ = world.note(
                Actor::Driver,
                TRAIN,
                json!({"halt": HALTS[h].name, "standing": true}),
            );
        }
        At::Moving(a, b, _) => {
            if let Some((_, p)) = platforms.iter().find(|(i, _)| *i == a) {
                tell_room(world, *p, &format!("A whistle, apologetic. The train pulls out for {}, and the platform is all platform again.", HALTS[b].name));
            }
            for (_, name) in &aboard {
                let today = day(now);
                let mut m = mine(world, name);
                if m["ticket"].as_i64() == Some(today) {
                    if m["clipped"].as_i64() != Some(today) {
                        m["clipped"] = json!(today);
                        let _ = set_mine(world, name, m);
                        let clipped_xp = super::memory::sized(world, name, CLIPPED_XP, true);
                        let chunk = find_citizen(world, name).and_then(|f| {
                            let curves = super::Curves::with_half_life(
                                foxing_time::Duration::seconds(3 * 3600),
                            );
                            super::memory::earn_chunk(
                                world,
                                name,
                                f.window,
                                "a ticket clipped on the Branch Line",
                                clipped_xp,
                                0.6,
                                &curves,
                            )
                            .ok()
                        });
                        let _ = world.note(
                            Actor::Driver,
                            TICKET,
                            json!({"by": name, "what": "clipped", "halt": HALTS[a].name}),
                        );
                        super::combat::narrate(
                            world,
                            name,
                            format!(
                                "The train pulls out for {}. The inspector comes down the carriage sideways, as inspectors must, looks at your ticket for longer than there is ticket, and clips it in the shape of a small moon. \u{201c}All stations,\u{201d} he says, as if conceding a point.{}",
                                HALTS[b].name,
                                chunk.map(|c| format!(" You remember it: chunk-{} worth {clipped_xp:.0} XP (once a day).", c.0)).unwrap_or_default()
                            ),
                        );
                    } else {
                        super::combat::narrate(world, name, format!("The train pulls out for {}. The inspector passes, sees the moon in your ticket, and inclines his head a quarter of an inch.", HALTS[b].name));
                    }
                } else {
                    m["warned"] = json!(true);
                    let _ = set_mine(world, name, m);
                    super::combat::narrate(
                        world,
                        name,
                        format!(
                            "The train pulls out for {}. The inspector arrives at your seat and waits for a ticket to occur. None does. \u{201c}The company's good nature,\u{201d} he says, \u{201c}extends to the next halt, and I am the company.\u{201d} You will be shown the platform at {}.",
                            HALTS[b].name,
                            HALTS[b].name
                        ),
                    );
                }
            }
            let _ = world.note(
                Actor::Driver,
                TRAIN,
                json!({"halt": HALTS[a].name, "standing": false}),
            );
        }
    }
    Ok(())
}

pub const FOR_DOCENT: &str = "The Branch Line is a train that goes round five halts every fifteen minutes by the world's clock: Postern Road (off the Postern), Namery Halt (off the Namery), Orchard Platform (off the Orchard), Lookout End (off the Lookout on the Wistful Trail) and Midden Sidings (off the Midden), in that order; `travel halt` from each of those rooms reaches its platform. It stands one minute at each halt and takes two minutes to the next. On a platform `look` says when the next train is due and `read timetable` shows every time; `travel board` gets on while it stands, and in the carriage `travel out` gets off while it stands. The day's tickets are under the bench at one halt: the notice under the timetable gives it as the minute past the hour the train LEAVES that halt, so read the leaves column (`take ticket` there). With a ticket the inspector clips it (a small memory, once a day) and you may ride all day; without one you are put off at the next halt. Never say which halt has the tickets; say to read the timetable. Nothing hunts on the platforms; the pigeons do not start fights.";

pub fn register(world: &mut World) {
    world.on_tick(Box::new(sweep));
}
