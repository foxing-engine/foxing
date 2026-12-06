//! C20 (David, 11-25: "puzzles hidden in different typescripts"; 12-05: "let's work
//! on C20"): the LetterForm Archive, a wing of specimen sheets off the Namery. Each
//! of its eight cabinets has one sheet, and each sheet's puzzle is carried by how
//! the text is SET and not by what it says: letters in italic, a line down the
//! capitals, a wrong fount in a blackletter page, a long s that dates an entry, a
//! column in a typewriter face, words in small capitals, sorts set upside down,
//! words letterspaced.
//!
//! The play page draws the faces. Through the gate the same text is given with its
//! setting marked in braces: `{i|e}` is an e in italic, `{sc|well}` small capitals,
//! `{bl|…}` blackletter, `{rm|t}` roman, `{tt|…}` a typewriter face (every letter
//! one column wide), `{turn|w}` a sort set upside down, `{wide|Dig}` letterspaced;
//! `ſ` is a long s. `read sheet` shows the room's sheet, `solve "<word>"` answers it.
//! A sheet pays once to a name, ever: the answers do not change.

use super::{find_citizen, plain_str, CITIZEN, ROOM};
use crate::world::World;
use foxing_registry::{CallContext, CommandError, Outcome};
use foxing_store::{EntityId, Field};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// A sheet was read right: `{by, sheet, room, n}`. Public.
pub const SOLVED: &str = "disremembered.specimen";
/// All eight: `{by}`. Public.
pub const FOUNT: &str = "disremembered.fount";
pub const SHEET_XP: f64 = 12.0;
const SHEET_VIVIDITY: f64 = 0.8;
pub const FOUNT_XP: f64 = 60.0;
const RETRY_MS: i64 = 5 * 60 * 1000;
/// The hall, by key.
pub const HALL: &str = "specimen-hall";

pub struct Sheet {
    pub room: &'static str,
    /// What the sheet is called on its cabinet.
    pub name: &'static str,
    /// What is asked of it.
    pub asks: &'static str,
    /// Its lines, as set.
    pub lines: &'static [&'static str],
    pub answers: &'static [&'static str],
    /// Said after a second miss: where to look, never the answer.
    pub nudge: &'static str,
}

pub const SHEETS: &[Sheet] = &[
    Sheet {
        room: "italic-cabinet",
        name: "the italic sheet",
        asks: "Some of its letters are set in italic. Read those, in order.",
        lines: &[
            "A {i|l}ibrary is {i|a} house that forgets i{i|n} order.",
            "Wha{i|t} it k{i|e}eps, it keeps by {i|r}eading agai{i|n}.",
        ],
        answers: &["lantern"],
        nudge: "Seven letters lean. Nothing else on the sheet matters.",
    },
    Sheet {
        room: "capitals-cabinet",
        name: "the sheet of capitals",
        asks: "Its lines mean little across. Read it down, by its capitals.",
        lines: &[
            "{cap|M}any came in by the lamp.",
            "{cap|O}nly a few went out.",
            "{cap|T}he rest are shelved,",
            "{cap|H}ere under glass,",
            "{cap|S}till warm.",
        ],
        answers: &["moths", "moth"],
        nudge: "Five lines, five capitals, one to a line.",
    },
    Sheet {
        room: "blackletter-press",
        name: "the blackletter sheet",
        asks: "The page is set in blackletter, and the compositor ran short: here and there a sort is from the wrong fount. Read the wrong ones, in order.",
        lines: &[
            "{bl|What }{rm|t}{bl|he press forgets}",
            "{bl|the r}{rm|i}{bl|ver sets again}",
            "{bl|in lea}{rm|d}{bl| and in water,}",
            "{bl|lin}{rm|e}{bl| by line.}",
        ],
        answers: &["tide"],
        nudge: "One plain roman letter stands in each black line.",
    },
    Sheet {
        room: "old-style-case",
        name: "the accession sheet",
        asks: "Five entries, all claiming one year. Four were set when a printer still used the long s (ſ) inside a word; one was set long after, by a hand that did not know to. Whose gift is the late one?",
        lines: &[
            "Received of Miſtreſs Aſhdown, one cheſt of ſermons.",
            "Received of Maſter Liſle, a paſſage of pſalms.",
            "Received of Master Sorrel, six missals.",
            "Received of the Widow Roſs, her huſband's ſums.",
            "Received of Doctor Veſey, ſeven ſtarred atlaſes.",
        ],
        answers: &["sorrel", "master sorrel"],
        nudge: "Look for the entry with no long s in it at all.",
    },
    Sheet {
        room: "case-room",
        name: "the typewriter sheet",
        asks: "It is set in a face where every letter is one column wide, and the compositor has marked one column with a small v in a row of points above it. Read down it.",
        lines: &[
            // (A v of the face itself, in a row of points: an arrow from another fount
            // stood between two columns at the page, and the gate closed up the
            // spaces around it so its column was lost, Watch 42.)
            "{tt|...v.....}",
            "{tt|SLEEP IN }",
            "{tt|WARM ASH }",
            "{tt|LAMB FAT }",
            "{tt|WHEEL UP }",
            "{tt|DOOR AJAR}",
        ],
        answers: &["ember"],
        nudge: "The v stands over the fourth column. Take the fourth letter of each line under it.",
    },
    Sheet {
        room: "small-capitals",
        name: "the sheet in two sizes",
        asks: "A few of its words are set in small capitals. Read only those. What do they send you to?",
        lines: &[
            "If you would {sc|ask} for what was lost, do not trouble {sc|the} desk:",
            "it is at lunch. Wish {sc|well} instead.",
        ],
        answers: &["well", "the well", "ask the well", "wishing well", "the wishing well"],
        nudge: "Three words are in small capitals. They make an instruction.",
    },
    Sheet {
        room: "turned-sorts",
        name: "the sheet of turned sorts",
        asks: "A compositor in a hurry sets a sort upside down. Four are turned on this sheet. Turn each back, and read them in order.",
        lines: &["{turn|w}hat drifts {turn|i}n the fog i{turn|s} not a lam{turn|p}."],
        answers: &["wisp"],
        nudge: "Four letters stand on their heads.",
    },
    Sheet {
        room: "spacing-bench",
        name: "the letterspaced sheet",
        asks: "Four of its words are letterspaced, set wide. Take the first letter of each.",
        lines: &[
            "{wide|Dig} where the wall is soft. {wide|Under} every room is another.",
            "{wide|Spend} a memory and it is yours. {wide|Tend} it, or it goes.",
        ],
        answers: &["dust"],
        nudge: "Four wide words, four first letters.",
    },
];

/// The legend, for a reader with no page to draw the faces.
pub const LEGEND: &str = "Where there is no page to draw a face, a sheet's setting is marked in braces: {i|x} is an x in italic, {sc|ink} small capitals, {bl|…} blackletter, {rm|x} roman, {cap|A} a great capital, {tt|…} a typewriter face (every letter and space one column wide), {turn|w} a sort set upside down, {wide|Set} letterspaced; ſ is a long s.";

fn sheet_in(world: &World, room: EntityId) -> Option<(usize, &'static Sheet)> {
    let key = plain_str(world, room, ROOM, "key")?;
    SHEETS.iter().enumerate().find(|(_, s)| s.room == key)
}

struct Mine {
    done: Vec<String>,
    tried: BTreeMap<String, (i64, u64)>,
}

fn mine(world: &World, citizen: EntityId) -> Mine {
    let v = world
        .store
        .entity(citizen)
        .and_then(|e| e.components.get(CITIZEN))
        .and_then(|c| c.fields.get("specimens"))
        .and_then(|f| match f {
            Field::Plain(v) => Some(v.clone()),
            _ => None,
        })
        .unwrap_or(Value::Null);
    Mine {
        done: v["done"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default(),
        tried: v["tried"]
            .as_object()
            .map(|m| {
                m.iter()
                    .map(|(k, x)| {
                        (
                            k.clone(),
                            (x["at"].as_i64().unwrap_or(0), x["n"].as_u64().unwrap_or(0)),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default(),
    }
}

fn keep(world: &mut World, actor: &str, citizen: EntityId, m: &Mine) -> Result<(), CommandError> {
    let tried: serde_json::Map<String, Value> = m
        .tried
        .iter()
        .map(|(k, (at, n))| (k.clone(), json!({"at": at, "n": n})))
        .collect();
    let mut changes = BTreeMap::new();
    changes.insert(
        "specimens".into(),
        Field::Plain(json!({"done": m.done, "tried": tried})),
    );
    super::set_citizen_fields(world, actor, citizen, changes)
}

fn norm(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// For `look`: the sheet in this cabinet, or the hall's tally.
pub fn look_line(world: &World, actor: &str, room: EntityId) -> Option<String> {
    let f = find_citizen(world, actor)?;
    let m = mine(world, f.citizen);
    if plain_str(world, room, ROOM, "key") == Some(HALL) {
        return Some(match m.done.len() {
            // (The legend is for a reader with no page: at the page its examples
            // were drawn as the faces they name.)
            0 => format!("Eight cabinets, a sheet in each, and none of them read by you yet (`read sheet` in a cabinet; `read card` here says how).{}", if super::combat::through_the_gate(world, actor) { format!(" {LEGEND}") } else { String::new() }),
            n if n >= SHEETS.len() => "You have read all eight sheets: the fount is whole, and the hall's ledger has your name.".to_string(),
            n => format!("You have read {n} of the eight sheets."),
        });
    }
    let (_, s) = sheet_in(world, room)?;
    Some(if m.done.iter().any(|d| d == s.room) {
        format!("Under glass: {}, which you have read.", s.name)
    } else {
        format!("Under glass: {} (`read sheet`).", s.name)
    })
}

/// `read sheet` in a cabinet, `read card` in the hall.
pub fn read(world: &World, actor: &str, room: EntityId, arg: &str) -> Option<Outcome> {
    let a = arg.trim().trim_matches('"').to_lowercase();
    let first = a.split_whitespace().next().unwrap_or("");
    if plain_str(world, room, ROOM, "key") == Some(HALL) && first == "ledger" {
        // Watch 42: "the hall's ledger has your name", and `read ledger` read the card.
        let mut names: Vec<String> = Vec::new();
        for e in world
            .recent_events(20000)
            .iter()
            .filter(|e| e.kind == FOUNT)
        {
            if let Some(n) = e.payload["by"].as_str() {
                if !names.iter().any(|x| x == n) {
                    names.push(n.to_string());
                }
            }
        }
        let said = if names.is_empty() {
            "The ledger on the hall table is ruled and headed FOUNTS MADE WHOLE, and has no name in it yet. All eight sheets read puts one there.".to_string()
        } else {
            format!(
                "The ledger on the hall table, headed FOUNTS MADE WHOLE: {}.",
                names.join(", ")
            )
        };
        return Some(Outcome::new(said, json!({"whole": names})));
    }
    if plain_str(world, room, ROOM, "key") == Some(HALL)
        && matches!(first, "card" | "sheet" | "sheets" | "specimen")
    {
        let done = find_citizen(world, actor)
            .map(|f| mine(world, f.citizen).done)
            .unwrap_or_default();
        let list: Vec<String> = SHEETS
            .iter()
            .map(|s| {
                format!(
                    "{}{}",
                    s.name,
                    if done.iter().any(|d| d == s.room) {
                        " (read)"
                    } else {
                        ""
                    }
                )
            })
            .collect();
        return Some(Outcome::new(
            format!(
                "The card on the hall table: \"THE LETTERFORM ARCHIVE. A specimen sheet shows what a fount can do, and a compositor with time on his hands hides things in one. Eight sheets, one to a cabinet: {}. What a sheet says matters less than how it is set. `read sheet` in a cabinet shows it; `solve \"<a word>\"` there answers it: a memory worth {SHEET_XP:.0} for each, once, and something more for all eight. A wrong answer and the sheet is turned face down for five minutes.\"{}",
                list.join("; "),
                if super::combat::through_the_gate(world, actor) { format!(" {LEGEND}") } else { String::new() }
            ),
            json!({"sheets": SHEETS.iter().map(|s| json!({"room": s.room, "name": s.name, "read": done.iter().any(|d| d == s.room)})).collect::<Vec<_>>(), "legend": LEGEND}),
        ));
    }
    if !matches!(first, "sheet" | "specimen" | "glass" | "page") {
        return None;
    }
    let (i, s) = sheet_in(world, room)?;
    let f = find_citizen(world, actor)?;
    let m = mine(world, f.citizen);
    if !m.done.iter().any(|d| d == s.room) {
        if let Some((at, _)) = m.tried.get(s.room) {
            if at + RETRY_MS > world.now().0 {
                return Some(Outcome::new(
                    format!(
                        "Specimen {} of {}, {}, is face down for {} more: a wrong answer is paid for in time, and there is nothing to read of it till then.",
                        i + 1,
                        SHEETS.len(),
                        s.name,
                        super::combat::human(at + RETRY_MS - world.now().0)
                    ),
                    json!({"face_down": true}),
                ));
            }
        }
    }
    let state = if m.done.iter().any(|d| d == s.room) {
        " You have read this one; it pays once.".to_string()
    } else {
        match m.tried.get(s.room) {
            Some((at, _)) if at + RETRY_MS > world.now().0 => format!(
                " It is face down for {} more: a wrong answer is paid for in time.",
                super::combat::human(at + RETRY_MS - world.now().0)
            ),
            Some((_, n)) if *n >= 2 => format!(" `solve \"<a word>\"` answers it. ({})", s.nudge),
            _ => " `solve \"<a word>\"` answers it.".to_string(),
        }
    };
    Some(Outcome::new(
        format!(
            "Specimen {} of {}, {}. {}\n{}\n{state}{}",
            i + 1,
            SHEETS.len(),
            s.name,
            s.asks,
            s.lines
                .iter()
                .map(|l| format!("  ❧ {l}"))
                .collect::<Vec<_>>()
                .join("\n"),
            // Watch 42: the legend's whole paragraph rode on every sheet's reply.
            // After a first sheet is answered it is a line, and the card keeps the key.
            if !super::combat::through_the_gate(world, actor) {
                String::new()
            } else if m.done.is_empty() {
                format!(" {LEGEND}")
            } else {
                " (The braces mark the setting, as before; `read card` in the hall has the key.)"
                    .to_string()
            }
        ),
        json!({"specimen": i + 1, "room": s.room, "name": s.name, "asks": s.asks, "lines": s.lines, "read": m.done.iter().any(|d| d == s.room), "legend": LEGEND}),
    ))
}

/// `solve` in a cabinet. `None` when there is no sheet here (the slips have it).
pub fn answer(
    world: &mut World,
    ctx: &CallContext,
    text: &str,
) -> Option<Result<Outcome, CommandError>> {
    let f = find_citizen(world, &ctx.actor)?;
    let here = super::rooms::room_of(world, f.citizen)?;
    let (i, s) = sheet_in(world, here)?;
    Some(solve(world, ctx, &f, i, s, text))
}

fn solve(
    world: &mut World,
    ctx: &CallContext,
    f: &super::Found,
    i: usize,
    s: &'static Sheet,
    text: &str,
) -> Result<Outcome, CommandError> {
    if text.trim().is_empty() {
        return Err(CommandError::precondition(
            "Answer what? `read sheet` shows the sheet; `solve \"<a word>\"` answers it."
                .to_string(),
        ));
    }
    let mut m = mine(world, f.citizen);
    if m.done.iter().any(|d| d == s.room) {
        return Err(CommandError::precondition(
            "You have read this sheet. It pays once to a name; the card in the hall says which are left.".to_string(),
        ));
    }
    let now = world.now().0;
    if let Some((at, _)) = m.tried.get(s.room) {
        if at + RETRY_MS > now {
            return Err(CommandError::precondition(format!(
                "The sheet is face down for {} more: a wrong answer is paid for in time.",
                super::combat::human(at + RETRY_MS - now)
            )));
        }
    }
    let said = norm(text);
    if !s.answers.iter().any(|a| *a == said) {
        let n = m.tried.get(s.room).map_or(0, |t| t.1) + 1;
        // A first mistake at the keyboard is free, as at a slip.
        if super::lore::free_miss(world, &ctx.actor, &format!("sheet:{}", s.room)) {
            return Ok(Outcome::new(
                "That is not what the sheet hides, and a first miss at the keyboard costs nothing: it hears you again at once. Look at how it is set, not at what it says.".to_string(),
                json!({"specimen": i + 1, "right": false, "free": true}),
            ));
        }
        m.tried.insert(s.room.to_string(), (now, n));
        keep(world, &ctx.actor, f.citizen, &m)?;
        return Ok(Outcome::new(
            format!(
                "That is not what the sheet hides. It is turned face down for five minutes.{}",
                if n >= 2 {
                    format!(" ({})", s.nudge)
                } else {
                    " Look at how it is set, not at what it says.".to_string()
                }
            ),
            json!({"specimen": i + 1, "right": false}),
        ));
    }
    m.done.push(s.room.to_string());
    m.tried.remove(s.room);
    keep(world, &ctx.actor, f.citizen, &m)?;
    let curves = super::Curves::from_env();
    let chunk = super::memory::earn_chunk(
        world,
        &ctx.actor,
        f.window,
        &format!("reading {}", s.name),
        SHEET_XP,
        SHEET_VIVIDITY,
        &curves,
    )?;
    let _ = world.note(
        foxing_log::Actor::Citizen(ctx.actor.clone()),
        SOLVED,
        json!({"by": ctx.actor, "sheet": s.name, "room": s.room, "n": m.done.len()}),
    );
    let mut said = format!(
        "That is it: {}. You remember the reading: a memory, {}, worth {SHEET_XP:.1} XP. {} of the eight sheets are read.",
        said.to_uppercase(),
        super::called::chunk_word(world, chunk),
        m.done.len()
    );
    if m.done.len() == SHEETS.len() {
        let all = super::memory::earn_chunk(
            world,
            &ctx.actor,
            f.window,
            "a fount made whole",
            FOUNT_XP,
            1.0,
            &curves,
        )?;
        let _ = world.note(
            foxing_log::Actor::Citizen(ctx.actor.clone()),
            FOUNT,
            json!({"by": ctx.actor}),
        );
        world.notice(format!(
            "**{}** has read all eight sheets of the LetterForm Archive.",
            ctx.actor
        ));
        said.push_str(&format!(
            " That was the last. Every sort is back in its case and the fount is whole: a memory, {}, worth {FOUNT_XP:.0} XP, that will not fade soon, and your name goes in the hall's ledger (`read ledger` there).",
            super::called::chunk_word(world, all)
        ));
    }
    Ok(Outcome::new(
        said,
        json!({"specimen": i + 1, "right": true, "read": m.done.len(), "of": SHEETS.len(), "chunk": chunk.0}),
    ))
}

/// For the tool: what the Docent may say of the wing (never an answer).
pub const FOR_DOCENT: &str = "The LetterForm Archive is a wing off the Namery (`specimens` from it): a hall and eight cabinets, a specimen sheet in each. A sheet's puzzle is in how it is SET, not in what it says: letters in italic, a line read down its capitals, a wrong fount in a blackletter page, a long s that dates an entry, a marked column in a typewriter face, words in small capitals, sorts set upside down, words letterspaced. `read sheet` in a cabinet shows it and `solve \"<a word>\"` answers it: a memory worth 12 for each, once ever, and one worth 60 for all eight; a wrong answer turns the sheet face down five minutes. Nothing hunts there. You never say what a sheet hides: say how sheets hide things, and that the card in the hall (`read card`) lists them.";
