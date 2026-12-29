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

/// How many of the eight sheets this name has not read (ocho: the card's count).
pub fn left(world: &World, citizen: EntityId) -> usize {
    SHEETS.len().saturating_sub(mine(world, citizen).done.len())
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

/// How many of the eight sheets this name has still to read.
pub fn unread(world: &World, actor: &str) -> usize {
    find_citizen(world, actor).map_or(SHEETS.len(), |f| {
        SHEETS
            .len()
            .saturating_sub(mine(world, f.citizen).done.len())
    })
}

/// Every sheet this name has not solved, in the archive's order.
pub fn unread_sheets(world: &World, actor: &str) -> Vec<&'static Sheet> {
    let Some(f) = find_citizen(world, actor) else {
        return Vec::new();
    };
    let done = mine(world, f.citizen).done;
    SHEETS
        .iter()
        .filter(|s| !done.iter().any(|d| d == s.room))
        .collect()
}

/// For `look`: the sheet in this cabinet, or the hall's tally.
pub fn look_line(world: &World, actor: &str, room: EntityId) -> Option<String> {
    let f = find_citizen(world, actor)?;
    let m = mine(world, f.citizen);
    if plain_str(world, room, ROOM, "key") == Some(HALL) {
        return Some(match m.done.len() {
            // (The legend is for a reader with no page: at the page its examples
            // were drawn as the faces they name.)
            // (Watch 63, the gate: "only five cabinet doors listed; unsure where the other three are".)
            0 => format!("Eight cabinets, a sheet in each, and none of them read by you yet (`read sheet` in a cabinet; `read card` here says how). A sheet solved (its hidden word found and said) is a memory, {}; the eighth, with the fount whole, {} more. Not all eight open off this hall: some are behind another, through its far door.{}", super::memory::quoted(world, actor, SHEET_XP, true), super::memory::quoted(world, actor, FOUNT_XP, true), if super::combat::through_the_gate(world, actor) { format!(" {LEGEND}") } else { String::new() }),
            n if n >= SHEETS.len() => "You have read all eight sheets: the fount is whole, and the hall's ledger has your name.".to_string(),
            n => format!("You have read {n} of the eight sheets (some cabinets are behind another, through its far door). A sheet solved (its hidden word found and said) is a memory, {}; the eighth, with the fount whole, {} more.", super::memory::quoted(world, actor, SHEET_XP, true), super::memory::quoted(world, actor, FOUNT_XP, true)),
        });
    }
    let (_, s) = sheet_in(world, room)?;
    Some(if m.done.iter().any(|d| d == s.room) {
        format!("Under glass: {}, which you have read.", s.name)
    } else {
        format!("Under glass: {} (`read sheet`).", s.name)
    })
}

/// Whether the sheet under glass in `room` would hear this name's answer now: not
/// read to its end by this name, and not face down after a wrong one.
pub fn open_to(world: &World, actor: &str, room: EntityId) -> bool {
    let (Some((_, s)), Some(f)) = (sheet_in(world, room), find_citizen(world, actor)) else {
        return false;
    };
    let m = mine(world, f.citizen);
    !m.done.iter().any(|d| d == s.room)
        && !m
            .tried
            .get(s.room)
            .is_some_and(|(at, _)| at + RETRY_MS > world.now().0)
}

/// The names in the hall's ledger, the first to finish first. (R367: the ledger was
/// read off the last twenty thousand events, two hours of a busy evening, and then
/// "has no name in it yet". It is written down, and what the near memory still has
/// from before it was is read in with it.)
fn founts(world: &World) -> Vec<String> {
    let mut names: Vec<String> = super::docent::field(world, "founts")
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|n| n.as_str().map(str::to_string))
        .collect();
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
    names
}

/// `read sheet` in a cabinet, `read card` in the hall.
pub fn read(world: &World, actor: &str, room: EntityId, arg: &str) -> Option<Outcome> {
    let a = arg.trim().trim_matches('"').to_lowercase();
    let first = a.split_whitespace().next().unwrap_or("");
    if plain_str(world, room, ROOM, "key") == Some(HALL) && first == "ledger" {
        // Watch 42: "the hall's ledger has your name", and `read ledger` read the card.
        let names = founts(world);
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
        let sheet_said = super::memory::quoted(world, actor, SHEET_XP, true);
        return Some(Outcome::new(
            format!(
                "The card on the hall table: \"THE LETTERFORM ARCHIVE. A specimen sheet shows what a fount can do, and a compositor with time on his hands hides things in one. Eight sheets, one to a cabinet: {}. What a sheet says matters less than how it is set. `read sheet` in a cabinet shows it; `solve \"<a word>\"` there answers it: a memory worth {sheet_said} for each, once, and something more for all eight. A wrong answer and the sheet is turned face down for five minutes.\"{}",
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
                "That is not what the sheet hides, and a first miss costs nothing: it hears you again at once. Look at how it is set, not at what it says.".to_string(),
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
    let sheet_xp = super::memory::sized(world, &ctx.actor, SHEET_XP, true);
    let chunk = super::memory::earn_chunk(
        world,
        &ctx.actor,
        f.window,
        &format!("reading {}", s.name),
        sheet_xp,
        SHEET_VIVIDITY,
        &curves,
    )?;
    let _ = world.note(
        foxing_log::Actor::Citizen(ctx.actor.clone()),
        SOLVED,
        json!({"by": ctx.actor, "sheet": s.name, "room": s.room, "n": m.done.len()}),
    );
    let mut said = format!(
        "That is it: {}. You remember the reading: a memory, {}, worth {sheet_xp:.1} XP. {}",
        said.to_uppercase(),
        super::called::chunk_word(world, chunk),
        match m.done.len() {
            1 => "One of the eight sheets is read.".to_string(),
            n => format!("{n} of the eight sheets are read."),
        }
    );
    if m.done.len() == SHEETS.len() {
        let fount_xp = super::memory::sized(world, &ctx.actor, FOUNT_XP, true);
        let all = super::memory::earn_chunk(
            world,
            &ctx.actor,
            f.window,
            "a fount made whole",
            fount_xp,
            1.0,
            &curves,
        )?;
        let _ = world.note(
            foxing_log::Actor::Citizen(ctx.actor.clone()),
            FOUNT,
            json!({"by": ctx.actor}),
        );
        {
            let names = founts(world);
            let mut changes = std::collections::BTreeMap::new();
            changes.insert("founts".to_string(), json!(names));
            let _ = super::docent::write(world, changes);
        }
        world.notice(format!(
            "**{}** has read all eight sheets of the LetterForm Archive.",
            ctx.actor
        ));
        said.push_str(&format!(
            " That was the last. Every sort is back in its case and the fount is whole: a memory, {}, worth {fount_xp:.0} XP and as vivid as a memory comes (`chunks` says how long yours hold), and your name goes in the hall's ledger (`read ledger` there).",
            super::called::chunk_word(world, all)
        ));
    }
    Ok(Outcome::new(
        said,
        json!({"specimen": i + 1, "right": true, "read": m.done.len(), "of": SHEETS.len(), "chunk": chunk.0}),
    ))
}

/// For the tool: what the Docent may say of the wing (never an answer).
pub const FOR_DOCENT: &str = "The LetterForm Archive is a wing off the Namery (`specimens` from it): a hall and eight cabinets, a specimen sheet in each. A sheet's puzzle is in how it is SET, not in what it says: letters in italic, a line read down its capitals, a wrong fount in a blackletter page, a long s that dates an entry, a marked column in a typewriter face, words in small capitals, sorts set upside down, words letterspaced. `read sheet` in a cabinet shows it and `solve \"<a word>\"` answers it: a memory worth 12 for each, once ever, and one worth 60 for all eight; a wrong answer turns the sheet face down five minutes. Nothing hunts there. You never say what a sheet hides: say how sheets hide things, and that the card in the hall (`read card`) lists them. A name that has read all eight may go down the low door under the hall table (`hellbox`) to the Hellbox, where a ninth sheet is set every night from yesterday's news (its hidden word is a name out of yesterday's news, or a printer's word) and pays 18 once a day; and may `take stick` in the hall: a composing stick, with which `typeset \"<a line>\" italic` (or small, black, wide) sets one line of a room they dug, standing a week.";

// ---------------------------------------------------------------------------------
// D89 b, c (David, 12-06): the Hellbox, a ninth room off the hall for a name that
// has read all eight, with a ninth sheet set fresh each day from yesterday's news;
// and the composing stick on the hall table, which such a name may take up and set
// one line of a room's text with.

/// The ninth room, by key.
pub const HELLBOX: &str = "hellbox";
/// The day's sheet was read right: `{by, day}`. Public.
pub const HELL_SOLVED: &str = "disremembered.hellbox";
/// What the day's sheet pays, once a day to a name.
pub const HELL_XP: f64 = 18.0;
/// A line was set in a room: `{by, room, text, face}`. Public.
pub const SET: &str = "disremembered.typeset";
/// The stick, as a thing's origin.
pub const STICK: &str = "composing-stick";
pub const SET_MIN: usize = 4;
pub const SET_MAX: usize = 90;
/// A set line stands this long, and then the type is distributed.
pub const SET_LASTS_MS: i64 = 7 * 86_400_000;

/// Printing words, for a day with no news fit to set.
const HELL_WORDS: &[&str] = &[
    "quoin",
    "galley",
    "platen",
    "tympan",
    "frisket",
    "brayer",
    "ligature",
    "colophon",
    "kerning",
    "imprint",
    "signature",
    "matrix",
];
/// What fills a short sheet: every letter is in it somewhere.
const HELL_FILLER: &[&str] = &[
    "The hellbox takes worn sorts, bent rules and quads; a job of size keeps few back, and what goes in is melted by Friday.",
    "Whatever is thrown here was set once, and proofed, and judged: a damaged z is still a z, quite, for a week.",
    "Nothing in this box is spoiled past knowing: pick up any one, and by its jaw, its feet, its nick, you have the fount.",
];

fn all_read(world: &World, citizen: EntityId) -> bool {
    mine(world, citizen).done.len() >= SHEETS.len()
}

fn hell_day(now: i64) -> i64 {
    now.div_euclid(86_400_000)
}

/// The day's sheet: `(lines as set, answer, what is asked)`.
pub struct Daily {
    pub lines: Vec<String>,
    pub answer: String,
    pub asks: &'static str,
}

/// The day's sheet as the world keeps it (12-09: it was kept a thread at a time,
/// so each of the server's threads read yesterday's log for itself, once a day,
/// with the world held still while it did).
struct DailyKept(i64, std::sync::Arc<Daily>);

/// Yesterday's news as the hellbox has it: `(headline, a name in it)`.
fn news(world: &World, day: i64) -> Vec<(String, Option<String>)> {
    let from = (day - 1) * 86_400_000;
    let to = day * 86_400_000;
    let mut out: Vec<(String, Option<String>)> = Vec::new();
    // (12-09: this read on from yesterday's first event to the log's head, all of
    // today with it, under the world's lock. It stops where yesterday does.)
    let mut after = world.cursor_at(from).after;
    let mut day: Vec<foxing_log::Event> = Vec::new();
    loop {
        let page = world
            .log
            .read(&world.id, foxing_log::Cursor { after }, 5_000)
            .unwrap_or_default();
        let Some(last) = page.last() else {
            break;
        };
        let (n, head, past) = (page.len(), last.seq.0, last.at.0 >= to);
        if head <= after {
            break;
        }
        after = head;
        day.extend(page.into_iter().filter(|e| {
            e.at.0 >= from
                && e.at.0 < to
                && (e.kind == super::mind::TIER
                    || e.kind == super::building::DUG
                    || e.kind == super::age::PASSED
                    || e.kind == FOUNT)
        }));
        if past || n < 5_000 {
            break;
        }
    }
    for e in day {
        let p = &e.payload;
        let s = |k: &str| p[k].as_str().unwrap_or("").to_string();
        let item = match e.kind.as_str() {
            k if k == super::mind::TIER
                && p["from"].as_u64() == Some(0)
                && p["to"].as_u64().is_some_and(|t| t >= 1)
                && p["name"].is_string() =>
            {
                Some((
                    format!("A {} earned a name, and the Register has it.", s("kind")),
                    Some(s("name")),
                ))
            }
            k if k == super::building::DUG => Some((
                format!(
                    "A room was dug behind a door called {}, and given a name.",
                    s("exit")
                ),
                p["name"].as_str().and_then(|n| {
                    n.split_whitespace()
                        .filter(|w| w.chars().all(char::is_alphabetic))
                        .max_by_key(|w| w.len())
                        .map(str::to_string)
                }),
            )),
            k if k == super::age::PASSED => Some((
                format!("An old {} went to the Ossuary and took a niche.", s("kind")),
                Some(s("name")),
            )),
            k if k == FOUNT => Some((
                "A fount was made whole in the hall above.".to_string(),
                None,
            )),
            _ => None,
        };
        if let Some((h, n)) = item {
            if !out.iter().any(|(x, _)| *x == h) || n.is_some() {
                out.push((h.replace(['{', '}', '|', '`'], ""), n));
            }
        }
    }
    out
}

/// The sheet for `day`: made once and kept, since yesterday does not change.
pub fn daily(world: &World, day: i64) -> std::sync::Arc<Daily> {
    if let Some(d) = world
        .folds
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get("hellbox.daily")
        .and_then(|b| b.downcast_ref::<DailyKept>())
        .filter(|k| k.0 == day)
        .map(|k| k.1.clone())
    {
        return d;
    }
    let all = news(world, day);
    // The answer: a name out of yesterday's news, by the day; else a printing word.
    let names: Vec<(usize, String)> = all
        .iter()
        .enumerate()
        .filter_map(|(i, (_, n))| n.clone().map(|n| (i, n)))
        .filter(|(_, n)| {
            (4..=10).contains(&n.chars().count()) && n.chars().all(|c| c.is_ascii_alphabetic())
        })
        .collect();
    let pick = (day.unsigned_abs() as usize).wrapping_mul(7);
    let (skip, answer) = match names.len() {
        0 => (None, HELL_WORDS[pick % HELL_WORDS.len()].to_string()),
        n => {
            let (i, name) = &names[pick % n];
            (Some(*i), name.to_lowercase())
        }
    };
    // The text: yesterday's headlines without the one the answer came from (the
    // answer is hidden in the setting, never said), six at most, then filler.
    let mut text: Vec<String> = all
        .iter()
        .enumerate()
        .filter(|(i, (h, _))| Some(*i) != skip && !h.to_lowercase().contains(&answer))
        .map(|(_, (h, _))| h.clone())
        .collect();
    // (Every line once: two rooms dug behind the same word, or three wisps named,
    // set the same line three times, and a reader asked what the copies were for.)
    let mut seen = std::collections::BTreeSet::new();
    text.retain(|l| seen.insert(l.clone()));
    let start = if text.len() > 5 {
        pick % (text.len() - 4)
    } else {
        0
    };
    let mut text: Vec<String> = text.into_iter().skip(start).take(5).collect();
    if text.is_empty() {
        text.push(
            "Nothing happened yesterday that the hellbox thought worth the lead.".to_string(),
        );
    }
    // Mark the answer's letters, in order, down the text; filler until they all fit.
    let want: Vec<char> = answer.chars().collect();
    let mut marks: Vec<Vec<bool>>;
    let mut filler = 0;
    loop {
        let mut at = 0;
        marks = text
            .iter()
            .map(|l| {
                let mut gap = 0;
                l.chars()
                    .map(|c| {
                        gap += 1;
                        // (Never two marked sorts side by side: a pair reads as a word.)
                        if at < want.len() && gap > 2 && c.to_ascii_lowercase() == want[at] {
                            at += 1;
                            gap = 0;
                            true
                        } else {
                            false
                        }
                    })
                    .collect()
            })
            .collect();
        if at >= want.len() || filler >= HELL_FILLER.len() * 3 {
            break;
        }
        text.push(HELL_FILLER[(pick + filler) % HELL_FILLER.len()].to_string());
        filler += 1;
    }
    // (No turned sorts here: a turned s is an s, a turned n a u, and the word is
    // not one the reader can check against a fixed sheet.)
    let (face, asks): (&str, &'static str) = match day.rem_euclid(2) {
        0 => ("i", "Yesterday's news, set from what was thrown in. Some of its letters are italic. Read those, in order: they are a name out of yesterday, or a word of the trade."),
        _ => ("rm", "Yesterday's news, set in blackletter from what was thrown in, and a few roman sorts got among it. Read those, in order: they are a name out of yesterday, or a word of the trade."),
    };
    let lines: Vec<String> = text
        .iter()
        .zip(&marks)
        .map(|(l, m)| {
            let mut out = String::new();
            let mut run = String::new();
            let flush = |out: &mut String, run: &mut String| {
                if !run.is_empty() {
                    if face == "rm" {
                        out.push_str(&format!("{{bl|{run}}}"));
                    } else {
                        out.push_str(run);
                    }
                    run.clear();
                }
            };
            for (c, marked) in l.chars().zip(m) {
                if *marked {
                    flush(&mut out, &mut run);
                    out.push_str(&format!("{{{face}|{c}}}"));
                } else {
                    run.push(c);
                }
            }
            flush(&mut out, &mut run);
            out
        })
        .collect();
    let d = std::sync::Arc::new(Daily {
        lines,
        answer,
        asks,
    });
    world
        .folds
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert("hellbox.daily", Box::new(DailyKept(day, d.clone())));
    d
}

fn hell_done(world: &World, citizen: EntityId) -> bool {
    world
        .store
        .entity(citizen)
        .and_then(|e| e.components.get(CITIZEN))
        .and_then(|c| c.fields.get("hellbox"))
        .and_then(|f| match f {
            Field::Plain(v) => v["day"].as_i64(),
            _ => None,
        })
        == Some(hell_day(world.now().0))
}

/// D89 b: the door from the hall opens to a name that has read all eight.
pub fn bars(world: &World, actor: &str, to: EntityId) -> Option<String> {
    if plain_str(world, to, ROOM, "key") != Some(HELLBOX) {
        return None;
    }
    let f = find_citizen(world, actor)?;
    let n = mine(world, f.citizen).done.len();
    (n < SHEETS.len()).then(|| {
        format!(
            "The low door under the hall table is the hellbox's, and it is stuck the way a drawer is stuck: it opens to a name that has read all eight sheets. You have read {n}. (`read card` in the hall lists them.)"
        )
    })
}

/// For `look` in the Hellbox and, to a name that may take it, the stick in the hall.
pub fn hell_line(world: &World, actor: &str, room: EntityId) -> Option<String> {
    let f = find_citizen(world, actor)?;
    match plain_str(world, room, ROOM, "key")? {
        HELLBOX => Some(if hell_done(world, f.citizen) {
            "Today's sheet is on the stone, and you have read it; another is set overnight."
                .to_string()
        } else {
            "Today's sheet is on the stone, still damp (`read sheet`): it is set fresh each day from yesterday's news, and pays once a day.".to_string()
        }),
        HALL if all_read(world, f.citizen) => Some(
            if super::craft::carries(world, f.citizen, STICK).is_some() {
                "The low door under the table, `hellbox`, opens to you now.".to_string()
            } else {
                "The low door under the table, `hellbox`, opens to you now; and the composing stick on the table is yours to take up, having read the fount (`take stick`).".to_string()
            },
        ),
        _ => None,
    }
}

/// `read sheet` in the Hellbox.
pub fn hell_read(world: &World, actor: &str, room: EntityId, arg: &str) -> Option<Outcome> {
    if plain_str(world, room, ROOM, "key") != Some(HELLBOX) {
        return None;
    }
    let a = arg.trim().trim_matches('"').to_lowercase();
    if !matches!(
        a.split_whitespace().next().unwrap_or(""),
        "sheet" | "specimen" | "stone" | "page" | "news"
    ) {
        return None;
    }
    let f = find_citizen(world, actor)?;
    let m = mine(world, f.citizen);
    if let Some((at, _)) = m.tried.get(HELLBOX) {
        if at + RETRY_MS > world.now().0 && !hell_done(world, f.citizen) {
            return Some(Outcome::new(
                format!(
                    "The ninth sheet is face down on the stone for {} more: a wrong answer is paid for in time.",
                    super::combat::human(at + RETRY_MS - world.now().0)
                ),
                json!({"face_down": true}),
            ));
        }
    }
    let d = daily(world, hell_day(world.now().0));
    let state = if hell_done(world, f.citizen) {
        " You have read today's; it pays once a day."
    } else {
        " `solve \"<a word>\"` answers it."
    };
    Some(Outcome::new(
        format!(
            "The ninth sheet, the hellbox's own. {}\n{}\n{state}{}",
            d.asks,
            d.lines
                .iter()
                .map(|l| format!("  ❧ {l}"))
                .collect::<Vec<_>>()
                .join("\n"),
            if super::combat::through_the_gate(world, actor) {
                " (The braces mark the setting, as on the eight; `read card` in the hall has the key.)"
            } else {
                ""
            }
        ),
        json!({"specimen": 9, "room": HELLBOX, "asks": d.asks, "lines": d.lines, "read": hell_done(world, f.citizen)}),
    ))
}

/// `solve` in the Hellbox.
pub fn hell_answer(
    world: &mut World,
    ctx: &CallContext,
    text: &str,
) -> Option<Result<Outcome, CommandError>> {
    let f = find_citizen(world, &ctx.actor)?;
    let here = super::rooms::room_of(world, f.citizen)?;
    if plain_str(world, here, ROOM, "key") != Some(HELLBOX) {
        return None;
    }
    Some(hell_solve(world, ctx, &f, text))
}

fn hell_solve(
    world: &mut World,
    ctx: &CallContext,
    f: &super::Found,
    text: &str,
) -> Result<Outcome, CommandError> {
    if text.trim().is_empty() {
        return Err(CommandError::precondition(
            "Answer what? `read sheet` shows the sheet; `solve \"<a word>\"` answers it.",
        ));
    }
    let now = world.now().0;
    let day = hell_day(now);
    if hell_done(world, f.citizen) {
        return Err(CommandError::precondition(
            "You have read today's sheet. Another is set overnight, from today's news.",
        ));
    }
    let mut m = mine(world, f.citizen);
    if let Some((at, _)) = m.tried.get(HELLBOX) {
        if at + RETRY_MS > now {
            return Err(CommandError::precondition(format!(
                "The sheet is face down for {} more: a wrong answer is paid for in time.",
                super::combat::human(at + RETRY_MS - now)
            )));
        }
    }
    let d = daily(world, day);
    if norm(text) != d.answer {
        if super::lore::free_miss(world, &ctx.actor, &format!("sheet:hellbox:{day}")) {
            return Ok(Outcome::new(
                "That is not what the sheet hides, and a first miss costs nothing. Look at how it is set, not at what it says.".to_string(),
                json!({"specimen": 9, "right": false, "free": true}),
            ));
        }
        let n = m.tried.get(HELLBOX).map_or(0, |t| t.1) + 1;
        m.tried.insert(HELLBOX.to_string(), (now, n));
        keep(world, &ctx.actor, f.citizen, &m)?;
        return Ok(Outcome::new(
            "That is not what the sheet hides. It is turned face down for five minutes. Look at how it is set, not at what it says.".to_string(),
            json!({"specimen": 9, "right": false}),
        ));
    }
    m.tried.remove(HELLBOX);
    keep(world, &ctx.actor, f.citizen, &m)?;
    let mut changes = BTreeMap::new();
    changes.insert("hellbox".into(), Field::Plain(json!({"day": day})));
    super::set_citizen_fields(world, &ctx.actor, f.citizen, changes)?;
    let curves = super::Curves::from_env();
    let hell_xp = super::memory::sized(world, &ctx.actor, HELL_XP, true);
    let chunk = super::memory::earn_chunk(
        world,
        &ctx.actor,
        f.window,
        "reading the hellbox's sheet",
        hell_xp,
        SHEET_VIVIDITY,
        &curves,
    )?;
    let _ = world.note(
        foxing_log::Actor::Citizen(ctx.actor.clone()),
        HELL_SOLVED,
        json!({"by": ctx.actor, "day": day}),
    );
    Ok(Outcome::new(
        format!(
            "That is it: {}. You remember the reading: a memory, {}, worth {hell_xp:.0} XP. The sheet goes back in the box tonight, and another is set from today's news.",
            d.answer.to_uppercase(),
            super::called::chunk_word(world, chunk)
        ),
        json!({"specimen": 9, "right": true, "chunk": chunk.0}),
    ))
}

/// D89 c: `take stick` in the hall, for a name that has read all eight.
pub fn take_stick(
    world: &mut World,
    actor: &str,
    room: EntityId,
    arg: &str,
) -> Option<Result<Outcome, CommandError>> {
    if plain_str(world, room, ROOM, "key") != Some(HALL) {
        return None;
    }
    let a = arg.trim().trim_matches('"').to_lowercase();
    if !a.contains("stick") {
        return None;
    }
    let f = find_citizen(world, actor)?;
    if !all_read(world, f.citizen) {
        return Some(Err(CommandError::precondition(format!(
            "The composing stick was set down mid-line, and it stays where it is for anyone who has not read the fount: all eight sheets. You have read {}.",
            mine(world, f.citizen).done.len()
        ))));
    }
    if super::craft::carries(world, f.citizen, STICK).is_some() {
        return Some(Err(CommandError::precondition(
            "You carry a composing stick already; the table keeps its own.",
        )));
    }
    let made = (|| {
        let satchel = super::craft::satchel(world, actor, f.citizen)?;
        super::craft::make(
            world,
            &super::Curves::from_env(),
            foxing_log::Actor::Citizen(actor.to_string()),
            Some(actor.to_string()),
            satchel,
            "a composing stick",
            "tool",
            STICK,
            None,
            &[],
            0,
            false,
        )
    })();
    let passing = super::is_passing(world, f.citizen);
    Some(made.map(|id| {
        Outcome::new(
            format!("You take up a composing stick; there is another under it, as there always is. It is in your satchel (item-{}).{} In a room you dug, `typeset \"<a line>\" italic` sets one line of the room's text in a face (italic, small, black or wide): it stands a week, and a new line takes the old one's place.", id.0, if passing { " (A passing name digs nothing: `keep` first, and the name and what it holds are kept.)" } else { "" }),
            json!({"item": id.0, "name": "a composing stick"}),
        )
    }))
}

fn face_of(word: &str) -> Option<(&'static str, &'static str)> {
    match word.trim().to_lowercase().as_str() {
        "" | "italic" | "italics" | "i" => Some(("i", "italic")),
        "small" | "small capitals" | "small caps" | "sc" | "capitals" => {
            Some(("sc", "small capitals"))
        }
        "black" | "blackletter" | "bl" => Some(("bl", "blackletter")),
        "wide" | "letterspaced" | "spaced" => Some(("wide", "letterspaced")),
        _ => None,
    }
}

/// D89 c: the line set in this room, while it stands: `(by, text, face key)`.
fn set_line(world: &World, room: EntityId) -> Option<(String, String, String)> {
    let v = match world
        .store
        .entity(room)?
        .components
        .get(ROOM)?
        .fields
        .get("typeset")?
    {
        Field::Plain(v) => v.clone(),
        _ => return None,
    };
    if world.now().0 - v["at"].as_i64()? >= SET_LASTS_MS {
        return None;
    }
    Some((
        v["by"].as_str()?.to_string(),
        v["text"].as_str()?.to_string(),
        v["face"].as_str()?.to_string(),
    ))
}

/// For `look`: the line set in the room's text.
pub fn set_look(world: &World, room: EntityId) -> Option<String> {
    let (by, text, face) = set_line(world, room)?;
    let stop = if text.ends_with(['.', '!', '?']) {
        ""
    } else {
        "."
    };
    Some(format!(
        "Set into the wall, in {by}'s hand and a borrowed fount: {{{face}|{text}}}{stop}"
    ))
}

/// `typeset "<line>" [face]`.
pub fn typeset(
    world: &mut World,
    ctx: &CallContext,
    text: &str,
    face: &str,
) -> Result<Outcome, CommandError> {
    let f = find_citizen(world, &ctx.actor)
        .ok_or_else(|| CommandError::precondition("You are nowhere; log in again."))?;
    if super::craft::carries(world, f.citizen, STICK).is_none() {
        return Err(CommandError::precondition(
            "Type is set with a composing stick, and you carry none. One lies on the table of the Specimen Hall, off the Namery, for a name that has read all eight sheets there.",
        ));
    }
    let room = super::rooms::room_of(world, f.citizen)
        .ok_or_else(|| CommandError::precondition("You are nowhere; log in again."))?;
    if world
        .store
        .entity(room)
        .and_then(|e| e.owner.clone())
        .as_deref()
        != Some(ctx.actor.as_str())
    {
        return Err(CommandError::precondition(
            "A line is set in a room you dug yourself: the world's rooms, and other names' rooms, keep their own text.",
        ));
    }
    let Some((key, said)) = face_of(face) else {
        return Err(CommandError::precondition(format!(
            "No fount called '{}' is in the stick's case: italic, small (capitals), black (letter) or wide.",
            face.trim()
        )));
    };
    let text = text.trim().to_string();
    let n = text.chars().count();
    if !(SET_MIN..=SET_MAX).contains(&n) {
        return Err(CommandError::precondition(format!(
            "A line of type is {SET_MIN} to {SET_MAX} characters; that was {n}."
        )));
    }
    if let Some(why) = super::bard::why_not_plain(&text) {
        return Err(CommandError::precondition(format!("A set line {why}.")));
    }
    if let Some(word) = super::bard::unsaid(&text) {
        return Err(CommandError::precondition(format!(
            "A line set where others read it does not say '{word}'."
        )));
    }
    let replaced = set_line(world, room).is_some();
    let mut fields = BTreeMap::new();
    fields.insert(
        "typeset".into(),
        Field::Plain(json!({"by": ctx.actor, "text": text, "face": key, "at": world.now().0})),
    );
    super::merge_fields(
        world,
        foxing_log::Actor::Citizen(ctx.actor.clone()),
        room,
        ROOM,
        fields,
    )?;
    let _ = world.note(
        foxing_log::Actor::Citizen(ctx.actor.clone()),
        SET,
        json!({"by": ctx.actor, "room": room.0, "text": text, "face": key}),
    );
    Ok(Outcome::new(
        format!(
            "You set it in {said}, letter by letter, and lock it into the wall{}: {{{key}|{text}}} It stands a week, and `look` here shows it to anyone.",
            if replaced { ", in place of the line that was there" } else { "" }
        ),
        json!({"room": room.0, "text": text, "face": key, "lasts_ms": SET_LASTS_MS}),
    ))
}

pub fn register(world: &mut World) {
    use foxing_registry::{ActorKind, Args, CommandSpec, ParamType};
    world.register(
        CommandSpec::new(
            "disremembered.typeset",
            "Set one line of a room's text in a face, with a composing stick, in a room you dug: typeset \"<a line>\" [italic|small|black|wide]. 4 to 90 characters of plain words. It stands a week and shows in `look`; a new line replaces the old. The stick is on the table of the Specimen Hall, for a name that has read all eight sheets.",
        )
        .param("text", ParamType::Text, true, "the line, quoted")
        .param("face", ParamType::String, false, "italic (the default), small, black or wide")
        .allowed(&[ActorKind::Citizen]),
        Box::new(|w: &mut World, ctx, args: &Args| {
            typeset(w, ctx, args.str("text").unwrap_or(""), args.str("face").unwrap_or(""))
        }),
    );
}
