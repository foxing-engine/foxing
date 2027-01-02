//! L2i (David, 12-21: "let's build all"): the audience board. `audience` is the
//! hunting board for a name that tells: the listeners within five doors that
//! would pay this name most for a story now, each with what it wants, what the
//! meter says of it as the name stands, and the walk; then the first of the rest
//! to open, and the teller's errands open to the name.
//!
//! It is read off `wants` (one list, one meter), so the board cannot say other
//! than `wants` does. (Watches 146 to 148: a teller's hour "runs out of
//! listeners", and three lists sent it to listeners whose hour was spent.)

use foxing_registry::{ActorKind, Args, CommandSpec, Outcome};
use serde_json::{json, Value};

use crate::world::World;

/// How far the board looks, in doors, and how many it names.
pub const STEPS: usize = 5;
pub const NAMED: usize = 3;

pub struct Seat {
    pub name: String,
    pub room: String,
    pub want: String,
    pub way: Vec<String>,
    /// "double", "plain", "nothing", "full".
    pub state: String,
    /// The most the meter says it pays this name now; nothing where it is shut.
    pub pay: f64,
    pub said: String,
    /// When it reads otherwise, in the world's milliseconds.
    pub until: Option<i64>,
}

/// Every listener with a want within `STEPS` doors by a way this name can walk,
/// what pays most first, then the nearer.
pub fn board(world: &World, actor: &str) -> Vec<Seat> {
    board_within(world, actor, STEPS)
}

/// How far the card looks for a listener: further than the board, which names
/// the near ones. (Watch 195, at level 440: "waiting said Hesper paid double",
/// eight doors off, the board "bare", and the card walked five rooms for a
/// pigeon at a point.)
pub const CARD_STEPS: usize = 12;

/// The same, within `steps` doors.
pub fn board_within(world: &World, actor: &str, steps: usize) -> Vec<Seat> {
    let hl = super::Curves::from_env().active_half_life.0 as f64 * super::atlas::ATLAS_HALF_LIVES;
    let Ok(v) = super::footprint::wants(world, actor, hl) else {
        return Vec::new();
    };
    let mut out: Vec<Seat> = v["wants"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        // (Watch 150, three seats: the board's first was Gilder, twice, "does not
        // stop for you: it has somewhere to be", and Lorrin, not where the card
        // said.) A listener away from its home is not on the board.
        .filter(|w| w["story"].is_string() && w["door"].is_null())
        .filter_map(|w| {
            let way: Vec<String> = w["way"]
                .as_array()?
                .iter()
                .filter_map(|s| s.as_str().map(String::from))
                .collect();
            if way.len() > steps {
                return None;
            }
            // (Watch 197, the auditor, three times: "nothing in this room", with
            // Sallow there, whose story paid 2.5; the board "bare".) A listener
            // away from its home is no walk (it has somewhere to be); standing
            // in the room with the name, it is a listener.
            if !w["home_name"].is_null() && !way.is_empty() {
                return None;
            }
            let m = &w["meter"];
            let state = m["state"].as_str().unwrap_or("nothing").to_string();
            let open = state == "double" || state == "plain";
            Some(Seat {
                name: w["name"].as_str()?.to_string(),
                room: w["room_name"].as_str().unwrap_or("somewhere").to_string(),
                want: w["story"].as_str()?.to_string(),
                way,
                pay: if open {
                    m["hi"].as_f64().unwrap_or(0.0)
                } else {
                    0.0
                },
                said: m["said"].as_str().unwrap_or("").to_string(),
                until: m["until"].as_i64(),
                state,
            })
        })
        .collect();
    out.sort_by(|a, b| {
        b.pay
            .partial_cmp(&a.pay)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.way.len().cmp(&b.way.len()))
            .then(a.name.cmp(&b.name))
    });
    out
}

fn walk(s: &Seat) -> String {
    if s.way.is_empty() {
        "here".to_string()
    } else {
        format!(
            "in {}, {} step{} ({})",
            s.room,
            s.way.len(),
            if s.way.len() == 1 { "" } else { "s" },
            s.way
                .iter()
                .map(|e| format!("`travel {e}`"))
                .collect::<Vec<_>>()
                .join(", ")
        )
    }
}

/// The card's line for a name that is telling: the board's first open listener,
/// as the next step of the walk, or the story where the name stands with it.
/// (Watch 149, four tellers: "the card was a fight card from level 0 to 167";
/// "never right for a teller"; the honest line was "idea 5 of 8".)
pub fn card(world: &World, actor: &str) -> Option<(String, String)> {
    let seats = board(world, actor);
    // (Watches 183 and 184, three seats: told, and paid, and "the card re-offers
    // the same listener at plain", five times on one phone; a plain telling
    // wants the want's own words, and one without them was refused.) The card's
    // listener is one whose hour is open at double; the board lists the rest.
    let s = seats.iter().find(|s| s.pay > 0.0 && s.state == "double")?;
    let why = format!(
        "The audience board's first: {} {} wants a story about {} [{}]. (`audience` is the board; `pieces` your repertoire, and a piece is retold in one line.)",
        s.name,
        walk(s),
        s.want,
        s.said
    );
    Some(if s.way.is_empty() {
        (format!("story {} \"", s.name), why)
    } else {
        (format!("travel {}", s.way[0]), why)
    })
}

/// The card's line and reason for one seat of the board, as `card_any` words
/// them (D210 a: the ranking in `tutorial` weighs every seat).
pub fn card_of(s: &Seat) -> (String, String) {
    let why = format!(
        "The audience board's first: {} {} wants a story about {} [{}]. (`audience` is the board.)",
        s.name,
        walk(s),
        s.want,
        s.said
    );
    if s.way.is_empty() {
        (format!("story {} \"", s.name), why)
    } else {
        (format!("travel {}", s.way[0]), why)
    }
}

/// The board's first listener that would pay at all, double or plain: for a
/// card that has nothing else (see `tutorial::idea`).
pub fn card_any(world: &World, actor: &str) -> Option<(String, String)> {
    let seats = board(world, actor);
    let s = seats.iter().find(|s| s.pay > 0.0)?;
    let why = format!(
        "The audience board's first: {} {} wants a story about {} [{}]. (`audience` is the board.)",
        s.name,
        walk(s),
        s.want,
        s.said
    );
    Some(if s.way.is_empty() {
        (format!("story {} \"", s.name), why)
    } else {
        (format!("travel {}", s.way[0]), why)
    })
}

pub fn register(world: &mut World) {
    world.register(
        CommandSpec::new(
            "disremembered.audience",
            "The audience board: the three named listeners within five doors of you that would pay you most for a story now, each with what it wants, what its meter says as you stand, and the walk; then the first of the rest to open, and the teller's errands open to you. A read: it costs nothing and changes nothing.",
        )
        .allowed(&[ActorKind::Citizen]),
        Box::new(move |w: &mut World, ctx, _args: &Args| {
            let seats = board(w, &ctx.actor);
            let open: Vec<&Seat> = seats.iter().filter(|s| s.pay > 0.0).collect();
            let mut lines: Vec<String> = open
                .iter()
                .take(NAMED)
                .enumerate()
                .map(|(i, s)| {
                    // (Watches 183 and 184, three phones: the board's `story
                    // Gilder "…"` tapped five rooms from Gilder: a sheet, twenty
                    // words, "There is no Gilder here".) The line that tells is
                    // said of a listener that stands here; of one that does not,
                    // the line that walks there (a room whose name is its own).
                    let line = if s.way.is_empty() {
                        format!("`story {} \"…\"`", s.name)
                    } else if w
                        .store
                        .of_kind("room")
                        .filter(|r| super::plain_str(w, r.id, super::ROOM, "name") == Some(s.room.as_str()))
                        .count()
                        == 1
                    {
                        format!("`travel \"{}\"` walks there, and it is told where it stands", s.room)
                    } else {
                        "It is told where it stands".to_string()
                    };
                    format!(
                        "{}. {} {}: wants a story about {} [{}]. {line}.",
                        i + 1,
                        s.name,
                        walk(s),
                        s.want,
                        s.said
                    )
                })
                .collect();
            let head = if open.is_empty() {
                format!("The audience board is bare: no named listener within {STEPS} doors of you would pay you for a story just now.")
            } else {
                format!("The audience board, within {STEPS} doors of you, by what each would pay you now:")
            };
            if let Some(next) = seats
                .iter()
                .filter(|s| s.pay <= 0.0 && s.until.is_some())
                .min_by_key(|s| s.until.unwrap_or(i64::MAX))
            {
                lines.push(format!(
                    "The first of the rest to open: {} {} [{}].",
                    next.name,
                    walk(next),
                    next.said
                ));
            }
            let tells = super::ladder::tells_open(w, &ctx.actor);
            if !tells.is_empty() {
                lines.push(format!(
                    "The teller's errands open to you, each paid whole once a day: {}.",
                    tells
                        .iter()
                        .map(|(what, p)| format!("{what} ({p:.0} XP)"))
                        .collect::<Vec<_>>()
                        .join("; ")
                ));
            }
            lines.push("(A listener hears one wanted story an hour from a name at double pay and one more at plain, but a listener that keeps a meaning weighs your first against it, free, and hears the next at double too; a ballad, a jest and a eulogy are each heard once a day; `wants all` is every listener in the world, and `help meter` the brackets.)".to_string());
            let rows: Vec<Value> = seats
                .iter()
                .map(|s| json!({"name": s.name, "room": s.room, "want": s.want, "way": s.way, "state": s.state, "pay": s.pay, "until": s.until}))
                .collect();
            Ok(Outcome::new(
                format!("{head}\n{}", lines.join("\n")),
                json!({"seats": rows, "read": true}),
            ))
        }),
    );
}
