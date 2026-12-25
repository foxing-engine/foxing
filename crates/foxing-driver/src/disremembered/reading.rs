//! C2: the Reading Rooms, a mezzanine over the Unfiled Archive: six rooms for a name
//! between the Trail and the Stacks' stair. Their creatures are fought by what you
//! tell them and told by what you fought. A blade goes through them like a hand
//! through a paragraph; `story <creature> "…"` is the blow, and it lands only if it
//! tells of a fight you still remember (it names a kind you hold a memory of), as
//! hard as that memory is vivid, by the words the creature has not heard this fight.
//!
//! Each room has one rule of its own. The proofreader strikes back harder for every
//! word you repeat. The lampmoth takes the memory of a fight you nearly lost
//! (`remember <chunk> lampmoth`) and pays for it with one that lasts. The erratum,
//! the shusher and the redactor each carry one trick of the Stacks (venom, being
//! shown out, a chunk halved), met here one at a time before they come three to a
//! room below. The rooms are in rooms.rs, the creatures in combat.rs, the tricks in
//! stacks.rs; this is the telling and the vigil.

use super::{internal, plain_num, plain_str, Found, BODY, CHUNK, CREATURE};
use crate::world::World;
use foxing_log::Actor;
use foxing_registry::{CallContext, CommandError, Outcome};
use foxing_store::{EntityId, StoreEvent};
use serde_json::json;
use std::collections::BTreeSet;

/// The rooms, by key; the first is the landing over the Archive.
pub const KEYS: &[&str] = &[
    "mezzanine",
    "proof-room",
    "errata-desk",
    "returns-cage",
    "lamp-table",
    "blue-pencil",
];
/// The kinds that are fought by telling.
pub const KINDS: &[&str] = &["proofreader", "lampmoth", "erratum", "shusher", "redactor"];
pub const PROOFREADER: &str = "proofreader";
pub const LAMPMOTH: &str = "lampmoth";

/// A blade's share of its blow against a thing of the Reading Rooms.
pub const BLADE_SHARE: f64 = 0.25;
/// New words to a point of damage, before the memory's vividity; and the most words
/// one telling is counted for.
pub const WORDS_A_POINT: f64 = 2.5;
pub const MOST_WORDS: usize = 60;
/// D39 a: what the memory's vividity is worth to a telling: a quarter of the words'
/// weight at vividity 0, one and three quarters at 1, so a dull memory lands a
/// seventh of a vivid one and the way to hit hard is a fight nearly lost. (It ran
/// from three quarters to one and a half, and word count swamped it.)
/// D73 b (David, 12-05): the floor is a half, not a quarter: a dull memory lands
/// twice what it did, and the gap to a vivid one is three and a half to one.
pub const VIVIDITY_FLOOR: f64 = 0.5;
pub const VIVIDITY_SPAN: f64 = 1.25;
/// D76 b: the commonest words are not marked by a proofreader (plain prose was).
const COMMON: &[&str] = &[
    "that",
    "with",
    "have",
    "this",
    "from",
    "they",
    "were",
    "been",
    "their",
    "what",
    "when",
    "which",
    "them",
    "then",
    "than",
    "into",
    "over",
    "more",
    "would",
    "there",
    "could",
    "other",
    "about",
    "some",
    "these",
    "will",
    "only",
    "also",
    "after",
    "where",
    "while",
    "before",
    "until",
    "though",
    "through",
    "every",
    "each",
    "much",
    "many",
    "most",
    "such",
    "very",
    "just",
    "even",
    "still",
    "back",
    "down",
    "away",
    "again",
    "once",
    "upon",
    "under",
    "between",
    "because",
    "against",
    "among",
    "around",
    "without",
    "within",
    "across",
    "behind",
    "beside",
    "toward",
    "towards",
    "above",
    "below",
    "along",
    "itself",
    "himself",
    "herself",
    "myself",
    "those",
    "your",
    "mine",
    "ours",
    "hers",
    "been",
    "being",
    "having",
    "does",
    "done",
    "went",
    "gone",
    "came",
    "come",
    "made",
    "make",
    "took",
    "take",
    "said",
    "says",
    "like",
    "long",
    "last",
    "first",
    "next",
    "never",
    "always",
    "here",
    "both",
    "another",
    "nothing",
    "something",
    "anything",
    "everything",
    "should",
    "might",
    "must",
    "shall",
    "till",
];
/// The most a proofreader adds to its blow for repeats.
const MOST_BACK: usize = 10;
/// A fight this vivid or more was nearly lost: what the lampmoth takes.
pub const NEARLY_LOST: f64 = 0.6;
/// The lampmoth pays the memory's worth and half again, as vivid as this.
const VIGIL_PAYS: f64 = 1.5;
const VIGIL_VIVIDITY: f64 = 0.9;
/// One vigil a name an hour.
const VIGIL_EVERY_MS: i64 = 60 * 60 * 1000;
/// The lampmoth kept a fight: `{by, creature, chunk, with, vividity, paid}`. Public.
pub const VIGIL: &str = "disremembered.vigil";
/// A telling landed: `{by, creature, kind, of, new_words, repeats, damage}`. Public.
pub const TOLD: &str = "disremembered.told";

pub fn is_told(kind: &str) -> bool {
    KINDS.contains(&kind)
}

/// Whether a room is one of the Reading Rooms.
pub fn is_room(world: &World, room: EntityId) -> bool {
    plain_str(world, room, super::ROOM, "key").is_some_and(|k| KEYS.contains(&k))
}

/// The line `attack` adds when a blade meets one of these.
pub fn blade_said(kind: &str) -> String {
    format!(
        "Your blow goes through it like a hand through a paragraph (a quarter lands): the Reading Rooms' things are fought by what you tell them. `story {kind} \"\u{2026}\"`, [[story.least_words|words]] words or more on a fight you still remember, naming what you fought."
    )
}

/// The fights a name remembers: `(kind, vividity)`, the most vivid of each kind.
pub fn fights(world: &World, f: &Found) -> Vec<(String, f64)> {
    let mut out: Vec<(String, f64)> = Vec::new();
    for holder in [f.window, f.palace] {
        for e in world.store.children(holder).filter(|e| e.kind == "chunk") {
            let Some(source) = plain_str(world, e.id, CHUNK, "source") else {
                continue;
            };
            let Some(source) = fight_kind(world, e.id, source) else {
                continue;
            };
            let source = source.as_str();
            let v = plain_num(world, e.id, CHUNK, "vividity").unwrap_or(0.0);
            match out.iter_mut().find(|(k, _)| k == source) {
                Some((_, best)) => *best = best.max(v),
                None => out.push((source.to_string(), v)),
            }
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// What the card says where a thing fought by telling stands (or is being fought):
/// the line that tells it, and the fights this name still remembers. (Watch 69, a
/// phone: the telling sheet says "a fight you still remember, naming what
/// you fought" and not which those are; the card had `attack` for these rooms, and a
/// blade lands a quarter.) `(the line, why, whether a fight is on)`.
pub fn told_idea(world: &World, f: &Found) -> Option<(String, String, bool)> {
    let room = super::rooms::room_of(world, f.citizen)?;
    let told = |c: EntityId| {
        super::mind::name(world, c).is_none()
            && plain_str(world, c, super::CREATURE, "name").is_some_and(is_told)
    };
    let fighting = super::combat::engaged_with(world, f.citizen).filter(|c| told(*c));
    let c = fighting.or_else(|| {
        super::combat::creatures_in(world, room)
            .into_iter()
            .map(|c| c.0)
            .find(|c| told(*c) && !super::mind::shaken(world, *c))
    })?;
    let kind = plain_str(world, c, super::CREATURE, "name")?.to_string();
    let mut fights = fights(world, f);
    fights.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    if fights.is_empty() {
        return fighting.map(|_| {
            (
                "retreat".to_string(),
                format!("The {kind} is fought by telling, and a telling is of a fight you still remember: you remember none just now, and a blade lands a quarter on it. Fell something below the stair and come back with the memory."),
                true,
            )
        });
    }
    let names: Vec<String> = fights.iter().take(6).map(|(k, _)| k.clone()).collect();
    Some((
        format!("story {kind} \""),
        format!(
            "The {kind} is fought by telling, not by the blade, which lands a quarter on it. Tell it of a fight you still remember, naming what you fought, [[story.least_words|words]] words or more. You remember: {} (the most vivid first, and a vivid memory lands harder; new words land, repeated ones do not).{}",
            names.join(", "),
            // (Watch 172, two seats: the rule was said after it had cost them.)
            if kind == PROOFREADER {
                " A proofreader strikes a point harder for each longer word you repeat, in one telling or across the whole fight."
            } else {
                ""
            }
        ),
        fighting.is_some(),
    ))
    .map(|(l, y, f2): (String, String, bool)| {
        (
            l,
            format!(
                "{y} It wants {} now: a telling that gives it lands half again.",
                ask_said(asked(world, f.citizen, c))
            ),
            f2,
        )
    })
}

/// R240: the kind a chunk is a fight with: its source when that is a kind's name,
/// or the kind it was taken from when the memory itself is the creature's own.
pub fn fight_kind(world: &World, chunk: EntityId, source: &str) -> Option<String> {
    if super::combat::def_by_name(source).is_some() {
        return Some(source.to_string());
    }
    plain_str(world, chunk, CHUNK, "fought")
        .filter(|k| super::combat::def_by_name(k).is_some())
        .map(str::to_string)
}

fn words_of(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|w| {
            w.trim_matches(|c: char| !c.is_alphanumeric())
                .to_lowercase()
        })
        .filter(|w| !w.is_empty())
        .collect()
}

/// L2l (David, 12-21: "let's build all"): a fight by telling with a shape. What
/// is fought by telling asks for something of the next telling, as what is fought
/// by the blade shows its next blow; a telling that gives it lands half again.
/// (Watches 146 to 148: "the same story, sent until it falls".) `(id, as it is
/// said)`; which a kind asks for is `asks_of`.
pub const ASKS: &[(&str, &str)] = &[
    ("short", "a short one, twelve to twenty words"),
    ("long", "a long one, thirty different words or more"),
    ("number", "a number in it (three, forty, 7)"),
    ("question", "a question in it"),
    ("light", "a light in it (a lamp, a flame, the moon)"),
    (
        "name",
        "a name in it (a creature's or a traveler's, with its capital)",
    ),
];
/// What a telling that gives what was asked lands, of its blow.
pub const ASKED_TIMES: f64 = 1.5;

fn asks_of(kind: &str) -> &'static [&'static str] {
    match kind {
        "proofreader" => &["question", "number", "short"],
        "erratum" => &["number", "question", "long"],
        "shusher" => &["short", "question"],
        "lampmoth" => &["light", "long", "name"],
        "redactor" => &["name", "short", "number"],
        _ => &["long"],
    }
}

fn ask_said(id: &str) -> &'static str {
    ASKS.iter().find(|a| a.0 == id).map_or("a telling", |a| a.1)
}

/// What this creature asks of this name's next telling: what the last telling
/// left it asking, or its first, which goes by the creature.
/// What each thing fought by telling in the name's room asks of its next telling,
/// by kind, in words: for the page's writing sheet. (Watches 152 to 155, a phone,
/// five times: the sheet did not say it. The page read it off its own cards; the
/// world says it now, with the wants the sheet asks for as it opens.)
pub fn asks_here(world: &World, actor: &str) -> serde_json::Map<String, serde_json::Value> {
    let mut out = serde_json::Map::new();
    let Some(f) = super::find_citizen(world, actor) else {
        return out;
    };
    let Some(room) = super::rooms::room_of(world, f.citizen) else {
        return out;
    };
    // (Watch 156, a phone: two proofreaders, the sheet "IT WANTS a light in it" and
    // the reply "a long one".) Each by its own word ("meek proofreader"); and by
    // the kind alone, the one the name is in a fight with, or else only where all
    // of the kind here ask the same.
    let fought = super::combat::engaged_with(world, f.citizen);
    let mut by_kind: std::collections::BTreeMap<String, Vec<(EntityId, &'static str)>> =
        std::collections::BTreeMap::new();
    for c in super::combat::creatures_in(world, room) {
        if is_told(&c.1) {
            let said = ask_said(asked(world, f.citizen, c.0));
            out.insert(super::mind::tagged(world, c.0), said.into());
            by_kind.entry(c.1.clone()).or_default().push((c.0, said));
        }
    }
    for (kind, list) in by_kind {
        let one = list
            .iter()
            .find(|(id, _)| Some(*id) == fought)
            .or_else(|| list.iter().all(|x| x.1 == list[0].1).then(|| &list[0]));
        match one {
            Some((_, said)) => {
                out.insert(kind, (*said).into());
            }
            // (Watch 157, a phone: the card's own sheet, `story proofreader "`,
            // with two there that ask differently, said nothing.) Each, by its word.
            None => {
                let each = list
                    .iter()
                    .map(|(id, said)| format!("{}: {said}", super::mind::tag(world, *id)))
                    .collect::<Vec<_>>()
                    .join("; the ");
                out.insert(kind, format!("by which you tell: the {each}").into());
            }
        }
    }
    out
}

pub fn asked(world: &World, citizen: EntityId, creature: EntityId) -> &'static str {
    let kind = plain_str(world, creature, CREATURE, "name").unwrap_or("");
    let list = asks_of(kind);
    world
        .store
        .entity(citizen)
        .and_then(|e| e.components.get(BODY))
        .and_then(|c| c.fields.get("told"))
        .and_then(|f| match f {
            foxing_store::Field::Plain(v) => Some(v.clone()),
            _ => None,
        })
        .filter(|v| v["creature"] == creature.0)
        .and_then(|v| v["asks"].as_str().map(String::from))
        .and_then(|a| list.iter().find(|x| **x == a).copied())
        .unwrap_or(list[creature.0 as usize % list.len()])
}

const NUMBERS: &[&str] = &[
    "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
    "twelve", "twenty", "thirty", "forty", "fifty", "sixty", "hundred", "thousand", "dozen",
    "once", "twice", "thrice", "first", "second", "third", "half",
];
const LIGHTS: &[&str] = &[
    "light", "lamp", "lamps", "lantern", "lanterns", "flame", "flames", "candle", "candles",
    "fire", "fires", "glow", "moon", "sun", "star", "stars", "ember", "embers", "torch", "dawn",
    "spark", "sparks", "lit", "shone", "bright",
];

fn gives(id: &str, text: &str, words: &[String], distinct: usize) -> bool {
    match id {
        "short" => words.len() <= 20,
        "long" => distinct >= 30,
        "number" => {
            text.chars().any(|c| c.is_ascii_digit())
                || words.iter().any(|w| NUMBERS.contains(&w.as_str()))
        }
        "question" => text.contains('?'),
        "light" => words.iter().any(|w| LIGHTS.contains(&w.as_str())),
        "name" => text.split(['.', '!', '?', ';']).any(|s| {
            s.split_whitespace()
                .skip(1)
                .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
                .any(|w| {
                    w.chars().count() > 1
                        && w != "I"
                        && w.chars().next().is_some_and(|c| c.is_uppercase())
                })
        }),
        _ => false,
    }
}

/// The words this name has told this creature this fight.
fn told_so_far(world: &World, citizen: EntityId, creature: EntityId) -> BTreeSet<String> {
    world
        .store
        .entity(citizen)
        .and_then(|e| e.components.get(BODY))
        .and_then(|c| c.fields.get("told"))
        .and_then(|f| match f {
            foxing_store::Field::Plain(v) => Some(v.clone()),
            _ => None,
        })
        .filter(|v| v["creature"] == creature.0)
        .and_then(|v| v["words"].as_array().cloned())
        .map(|a| {
            a.iter()
                .filter_map(|w| w.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// Which remembered fight a telling is of: the most vivid kind it names.
fn fight_named(text_words: &[String], fights: &[(String, f64)]) -> Option<(String, f64)> {
    // (Watch 113: a kind written as a possessive, with the apostrophe a phone types,
    // did not count as naming the fight.) A possessive names its kind.
    let joined = format!(" {} ", text_words.join(" "))
        .replace('\u{2019}', "'")
        .replace("'s ", " ")
        // (Watch 161: a story of a footpad "in the Hollow Way" was "of the hollow".)
        .replace(" hollow way ", " ");
    fights
        .iter()
        .filter(|(kind, _)| {
            let plural = super::combat::plural(kind);
            joined.contains(&format!(" {kind} ")) || joined.contains(&format!(" {plural} "))
        })
        .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
        .cloned()
}

/// A telling, weighed: what it is of, what it would do.
pub struct Weighed {
    pub kind: String,
    pub of: String,
    pub vividity: f64,
    pub new_words: usize,
    pub repeats: usize,
    /// The words marked, for the reply: a count alone taught nothing.
    pub marked: Vec<String>,
    /// What a proofreader adds to its blow.
    pub back: f64,
    pub damage: f64,
    /// L2l: what it asked of this telling, and whether the telling gave it.
    pub asked: &'static str,
    pub gave: bool,
    words: BTreeSet<String>,
}

/// Weigh a telling without telling it: why it would be refused (nothing spent, no
/// blow), or what it would land for. The gate and the dry run both ask here, so
/// they agree (the dry run passed five tellings the gate refused, the Watch of
/// 11-14).
pub fn weigh(w: &World, f: &Found, creature: EntityId, text: &str) -> Result<Weighed, String> {
    let kind = plain_str(w, creature, CREATURE, "name")
        .unwrap_or("?")
        .to_string();
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let words = words_of(&text);
    let distinct: BTreeSet<String> = words.iter().cloned().collect();
    if distinct.len() < super::exchange::MIN_WORDS {
        return Err(format!(
            "A telling is at least {} different words; that was {}. Nothing is spent and the {kind} has not struck.",
            super::exchange::MIN_WORDS,
            distinct.len()
        ));
    }
    if let Some(why) = super::grammar::why_unfollowable(&text) {
        return Err(format!(
            "The {kind} cannot follow that: {why}. Tell it again, in sentences (small words between the others, a stop now and then); it has not struck."
        ));
    }
    let mine = fights(w, f);
    if mine.is_empty() {
        return Err(format!(
            "The {kind} does not look up. In the Reading Rooms a telling lands only if it is of a fight you still remember, and you hold no memory of one: win a fight (the Orchard's mothwings, the Fogbank's wisps), keep the memory, and come back."
        ));
    }
    let Some((of, vividity)) = fight_named(&words, &mine) else {
        return Err(format!(
            "The {kind} does not look up: a telling lands only if it is of a fight you still remember, and names what you fought. You remember: {}. Tell it one of those; it has not struck.",
            mine.iter()
                .map(|(k, v)| format!("{k} (vividity {v:.2})"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    };
    let before = told_so_far(w, f.citizen, creature);
    let new_words = distinct.iter().filter(|x| !before.contains(*x)).count();
    // R229: a telling it has heard every word of is not a blow thrown away and a
    // blow taken; it is refused, unstruck (a word-for-word retelling was a fall).
    if new_words == 0 {
        return Err(format!(
            "The {kind} has heard every word of that from you this fight. Tell it something new; nothing is spent and it has not struck."
        ));
    }
    // The words that count against you with a proofreader: any of four letters or
    // more said twice in this telling, or said already this fight. R228: not the
    // names of what you fought, which a telling must say, nor the listener's own.
    let mut exempt: BTreeSet<String> = BTreeSet::new();
    for k in mine.iter().map(|(k, _)| k.as_str()).chain([kind.as_str()]) {
        exempt.extend(words_of(k));
        exempt.extend(words_of(&super::combat::plural(k)));
    }
    let counts =
        |x: &String| x.chars().count() >= 4 && !exempt.contains(x) && !COMMON.contains(&x.as_str());
    // (A word said twice here and also earlier in the fight is marked for each.)
    let twice: Vec<&String> = distinct
        .iter()
        .filter(|x| counts(x) && words.iter().filter(|y| y == x).count() > 1)
        .collect();
    let again: Vec<&String> = distinct
        .iter()
        .filter(|x| counts(x) && before.contains(*x))
        .collect();
    let repeats = twice.len() + again.len();
    let mut marked: Vec<String> = twice
        .iter()
        .chain(again.iter())
        .map(|x| x.to_string())
        .collect();
    marked.dedup();
    let back = if kind == PROOFREADER {
        repeats.min(MOST_BACK) as f64
    } else {
        0.0
    };
    let counted = new_words.min(MOST_WORDS) as f64;
    let asked = asked(w, f.citizen, creature);
    let gave = gives(asked, &text, &words, distinct.len());
    let damage = ((counted / WORDS_A_POINT)
        * (VIVIDITY_FLOOR + VIVIDITY_SPAN * vividity)
        * if gave { ASKED_TIMES } else { 1.0 })
    .round()
    .max(1.0);
    let mut all = before;
    all.extend(distinct);
    Ok(Weighed {
        kind,
        of,
        vividity,
        new_words,
        repeats,
        marked,
        back,
        damage,
        asked,
        gave,
        words: all,
    })
}

/// `story` at an unnamed thing of the Reading Rooms: the telling is the blow.
pub fn tell(
    w: &mut World,
    ctx: &CallContext,
    f: &Found,
    creature: EntityId,
    text: &str,
) -> Result<Outcome, CommandError> {
    // A telling is a blow: a name that had stepped back is back.
    super::combat::back(w, f.citizen);
    let Weighed {
        kind,
        of,
        vividity,
        new_words,
        repeats,
        marked,
        back,
        damage: dmg,
        asked: was_asked,
        gave,
        words,
    } = weigh(w, f, creature, text).map_err(CommandError::precondition)?;
    // What it asks next: another of its kind's, where it has another.
    let list = asks_of(&kind);
    let at = list.iter().position(|x| *x == was_asked).unwrap_or(0);
    let next_ask = if list.len() > 1 {
        list[(at + 1 + w.roll(list.len() as u32 - 1) as usize) % list.len()]
    } else {
        list[0]
    };
    // C2 finished: a fair copy carried takes a proofreader's marks on itself. It is
    // spent only by a telling that was heard (Watch 40: three tellings refused at the
    // blow, of a proofreader that was down, used up all three of its uses).
    let copy = if kind == PROOFREADER && repeats > 0 {
        super::craft::carries(w, f.citizen, "faircopy")
    } else {
        None
    };
    let back = if copy.is_some() { 0.0 } else { back };
    w.record(
        Actor::Driver,
        StoreEvent::FieldSet {
            id: f.citizen,
            component: BODY.into(),
            field: "told".into(),
            value: json!({"creature": creature.0, "words": words.into_iter().collect::<Vec<_>>(), "asks": next_ask}),
        },
    )
    .map_err(internal)?;
    let _ = w.note(
        Actor::Citizen(ctx.actor.clone()),
        TOLD,
        json!({"by": ctx.actor, "creature": creature.0, "kind": kind, "of": of, "new_words": new_words, "repeats": repeats, "damage": dmg}),
    );
    let out = super::combat::with_telling(dmg, back, || {
        w.call(
            ctx,
            "disremembered.attack",
            &json!({"creature": format!("{kind}-{}", creature.0)}),
        )
    })?;
    let copied = match copy {
        Some(copy) => {
            let name = super::craft::spend(
                w,
                &ctx.actor,
                copy,
                "Took a proofreader's marks in its holder's place",
            )?;
            format!(
                " Your {} took the marks: nothing is added to its blow for them.",
                name.trim_start_matches("a ").trim_start_matches("an ")
            )
        }
        None => String::new(),
    };
    let mut said = format!(
        "You tell it of the {of} (your memory of that fight: vividity {vividity:.2}; {new_words} word{} it had not heard). {}",
        if new_words == 1 { "" } else { "s" },
        out.summary
    );
    if gave {
        said.push_str(&format!(
            " It had asked for {}, and that is what you gave it: the telling landed half again.",
            ask_said(was_asked)
        ));
    }
    if super::combat::engaged_with(w, f.citizen) == Some(creature) {
        said.push_str(&format!(
            " The {kind} wants {} next: a telling that gives it lands half again.",
            ask_said(next_ask)
        ));
    }
    if kind == PROOFREADER && repeats > 0 && !copied.is_empty() {
        said.push_str(&format!(
            " The proofreader marked {repeats} repeated word{} ({}).{copied}",
            if repeats == 1 { "" } else { "s" },
            marked.join(", ")
        ));
    } else if kind == PROOFREADER && repeats > 0 {
        said.push_str(&format!(
            " The proofreader marked {repeats} repeated word{} ({}) and struck {} harder for {}.",
            if repeats == 1 { "" } else { "s" },
            marked.join(", "),
            back as i64,
            if repeats == 1 { "it" } else { "them" }
        ));
    }
    // A proofreader's blow is its own and a point a repeat: said while it could
    // still be the last (a tester at 13 took 14 unwarned).
    if kind == PROOFREADER && super::combat::engaged_with(w, f.citizen) == Some(creature) {
        let base = plain_num(w, creature, CREATURE, "attack").unwrap_or(4.0);
        let hp = super::combat::hp(w, f.citizen);
        let hp_up = hp.ceil();
        if hp <= base + 2.0 + MOST_BACK as f64 {
            said.push_str(&format!(
                " You have {hp_up:.0}: a proofreader hits {base:.0}\u{2013}{:.0} and a point more for each word of four letters or more that you repeat, in a telling or across the fight, ten at most (the names of what you fought do not count).",
                base + 2.0
            ));
        }
    }
    let mut data = out.result;
    data["told"] = json!({"of": of, "vividity": vividity, "new_words": new_words, "repeats": repeats, "damage": dmg, "asked": was_asked, "gave": gave, "asks": next_ask});
    Ok(Outcome::new(said, data))
}

/// Why a lampmoth would not take this chunk, or nothing: asked by the gate and by
/// the dry run.
pub fn vigil_why_not(w: &World, actor: &str, f: &Found, chunk: EntityId) -> Option<String> {
    let source = plain_str(w, chunk, CHUNK, "source")
        .unwrap_or("?")
        .to_string();
    let vividity = plain_num(w, chunk, CHUNK, "vividity").unwrap_or(0.0);
    let fought = fight_kind(w, chunk, &source);
    let fight = fought.is_some();
    let source = fought.unwrap_or(source);
    if !fight || vividity < NEARLY_LOST {
        let have: Vec<String> = [f.window, f.palace]
            .iter()
            .flat_map(|h| w.store.children(*h).filter(|e| e.kind == "chunk"))
            .filter(|e| {
                plain_str(w, e.id, CHUNK, "source")
                    .is_some_and(|s| fight_kind(w, e.id, s).is_some())
                    && plain_num(w, e.id, CHUNK, "vividity").unwrap_or(0.0) >= NEARLY_LOST
            })
            .map(|e| format!("chunk-{}", e.id.0))
            .collect();
        return Some(format!(
            "The lampmoth turns from it. It takes only the memory of a fight you nearly lost: a fight's chunk of vividity {NEARLY_LOST:.1} or more (`chunks` shows each; a memory is that vivid when the fight had most of your blood). {} {}",
            if fight {
                format!("That one, of the {source}, is {vividity:.2}.")
            } else {
                format!("That one, of {source}, is not a fight.")
            },
            if have.is_empty() {
                "You hold none that would do; nothing is spent.".to_string()
            } else {
                format!("It would take: {}. Nothing is spent.", have.join(", "))
            }
        ));
    }
    let now = w.now();
    let last = super::lately::events(w, VIGIL)
        .iter()
        .rev()
        .find(|e| e.kind == VIGIL && e.payload["by"] == actor)
        .map(|e| now.since(e.at).0);
    if let Some(ago) = last.filter(|a| *a < VIGIL_EVERY_MS) {
        return Some(format!(
            "A lampmoth keeps one vigil an hour for a name, and kept one of yours {} ago; it will take another in {}. Nothing is spent.",
            super::combat::human(ago),
            super::combat::human(VIGIL_EVERY_MS - ago)
        ));
    }
    None
}

/// `remember <chunk> lampmoth`: it takes the memory of a fight you nearly lost, and
/// pays with one that lasts.
pub fn vigil(
    w: &mut World,
    ctx: &CallContext,
    f: &Found,
    creature: EntityId,
    chunk: EntityId,
    curves: &super::Curves,
) -> Result<Outcome, CommandError> {
    if let Some(why) = vigil_why_not(w, ctx.actor.as_str(), f, chunk) {
        return Err(CommandError::precondition(why));
    }
    let source = plain_str(w, chunk, CHUNK, "source")
        .unwrap_or("?")
        .to_string();
    // What it was a fight with (a taken memory is named for the creature's own).
    let source = fight_kind(w, chunk, &source).unwrap_or(source);
    let vividity = plain_num(w, chunk, CHUNK, "vividity").unwrap_or(0.0);
    let now = w.now();
    let worth = w
        .store
        .read_field(chunk, CHUNK, "value", now)
        .map_err(internal)?
        .as_f64()
        .unwrap_or(0.0);
    let cap = super::memory::level(w, f.window) + super::combat::KILL_PAY_OVER_LEVEL;
    let paid = (worth * VIGIL_PAYS).min(cap).max(1.0);
    super::mind::give(w, ctx.actor.as_str(), chunk, creature)?;
    let earned = super::memory::earn_chunk(
        w,
        &ctx.actor,
        f.window,
        "a lampmoth's vigil",
        paid,
        VIGIL_VIVIDITY,
        curves,
    )?;
    let _ = w.note(
        Actor::Citizen(ctx.actor.clone()),
        VIGIL,
        json!({"by": ctx.actor, "creature": creature.0, "chunk": chunk.0, "with": source, "vividity": vividity, "worth": worth, "paid": paid, "earned": earned.0}),
    );
    // C6: the book remembers the vigil.
    super::craft::commonplace(
        w,
        &ctx.actor,
        f.citizen,
        &format!(
            "A lampmoth kept a vigil over {}'s fight with the {source}.",
            ctx.actor
        ),
    );
    let halves = super::memory::halving_ms(w, earned)
        .map(|ms| format!(", halves every {}", super::combat::human(ms)))
        .unwrap_or_default();
    Ok(Outcome::new(
        format!(
            "The lampmoth settles on the memory of your fight with the {source}, a fight nearly lost (vividity {vividity:.2}, worth {worth:.1}) and keeps it, wings shut, as long as a lamp burns. What it leaves you is the vigil: chunk-{} worth {paid:.1} XP, vividity {VIGIL_VIVIDITY:.2}{halves}. It keeps one an hour for a name. (The vigil is not a fight: a telling cannot be of it, and the fight it took is no longer yours to tell.)",
            earned.0
        ),
        json!({"vigil": true, "spent": chunk.0, "with": source, "chunk": earned.0, "xp": paid, "vividity": VIGIL_VIVIDITY}),
    ))
}

/// The sign on the landing, in `look`.
pub fn landing_said(world: &World, f: &Found) -> String {
    let mine = fights(world, f);
    format!(
        "A card on the newel post: \"READING ROOMS. Nothing here is struck to any purpose; it is told. `story <creature> \"\u{2026}\"` of a fight you still remember, naming what you fought, [[story.least_words|words]] words or more: the more words it has not heard this fight and the more vivid that memory, the harder the telling lands (your most vivid memory of the kind you name is the one told). Every telling draws a blow back; a proofreader's blow back is a point harder for each word of four letters or more that you repeat (the commonest words, \"that\", \"with\", \"then\", are let pass). A telling is sentences and not a list (small words between the others), and it is of a FIGHT: a memory of a story told, or of a vigil, is not one. The lampmoth takes the memory of a fight you nearly lost, vividity 0.6 or more (`remember <chunk> lampmoth`). In pencil under it: the door at the foot of the stair warns a name under fifty once, and lets it by; these rooms are sized for a name of about level fifty, and a name far past that earns little here. Tell the lampmoths first; they are kindest.\" {}",
        if mine.is_empty() {
            "You remember no fight just now; win one below first.".to_string()
        } else {
            // D73 (David, 12-05): vividity is the whole of it up here, and nothing
            // said so before the first telling: what the best of yours would land.
            let best = mine.iter().map(|(_, v)| *v).fold(0.0_f64, f64::max);
            let lands = |v: f64| ((40.0 / WORDS_A_POINT) * (VIVIDITY_FLOOR + VIVIDITY_SPAN * v)).round();
            format!(
                "You remember: {}. Forty new words of your most vivid would land about {:.0}; of a fight nearly lost (vividity 0.9), about {:.0}. The things up here hold 28 to 36.{}",
                mine.iter()
                    .map(|(k, v)| format!("{k} ({v:.2})"))
                    .collect::<Vec<_>>()
                    .join(", "),
                lands(best),
                lands(0.9),
                if best < NEARLY_LOST { " A fight that nearly felled you is the one to bring: win one below that costs you most of your hit points, and come back with it." } else { "" }
            )
        }
    )
}

/// D37 b, for those already standing: a creature of these rooms that holds nothing
/// of its own and is worth more than its kind now is (it stood before the kinds
/// were halved, and two of the Watch of 11-14 were paid 88 and 48 by such) is worth
/// what its kind is. On boot; returns how many.
pub fn settle(world: &mut World) -> Result<usize, String> {
    // What a stock creature of these rooms carries that its kind no longer does: the
    // pay (D37 b), and what it can take and how hard it hits (D40 a; a spawn's hit
    // points are within a twentieth of the kind's).
    let mut sets: Vec<(EntityId, &str, f64)> = Vec::new();
    for e in world.store.of_kind("creature") {
        let Some(kind) = plain_str(world, e.id, CREATURE, "name") else {
            continue;
        };
        // (C9: and the Drowned Wing's kinds, softened the night they opened.)
        if !(is_told(kind) || super::tide::KINDS.contains(&kind))
            || super::mind::name(world, e.id).is_some()
            || super::mind::level(world, e.id) >= 0.5
        {
            continue;
        }
        let Some(def) = super::combat::def_by_name(kind) else {
            continue;
        };
        if plain_num(world, e.id, CREATURE, "xp").is_some_and(|xp| xp > def.xp * 1.25) {
            sets.push((e.id, "xp", def.xp));
        }
        if plain_num(world, e.id, CREATURE, "max_hp").is_some_and(|m| m > def.hp * 1.06) {
            sets.push((e.id, "max_hp", def.hp));
            if plain_num(world, e.id, CREATURE, "hp").is_some_and(|h| h > def.hp) {
                sets.push((e.id, "hp", def.hp));
            }
        }
        if plain_num(world, e.id, CREATURE, "attack").is_some_and(|a| a > def.attack) {
            sets.push((e.id, "attack", def.attack));
        }
    }
    // D37c: the Wardens that stood before they were taken down a little. Their
    // figures grow from `base_hp`, so that is what is set, and `rescale` does the rest
    // (a Warden holding what a fall gave it keeps the share that memory adds).
    let wardens: Vec<EntityId> = world
        .store
        .of_kind("creature")
        .filter(|e| plain_str(world, e.id, CREATURE, "name") == Some("warden"))
        .map(|e| e.id)
        .collect();
    let mut rescaled = 0;
    for id in wardens {
        let Some(def) = super::combat::def_by_name("warden") else {
            break;
        };
        // One that stood before `base_hp` was kept has none: its whole is its base.
        let base = plain_num(world, id, CREATURE, "base_hp")
            .or_else(|| plain_num(world, id, CREATURE, "max_hp"))
            .unwrap_or(def.hp);
        let heavy = base > def.hp * 1.06;
        let hard = plain_num(world, id, CREATURE, "attack")
            .is_some_and(|a| a > def.attack + (super::mind::level(world, id) / 75.0).floor() + 0.5);
        if heavy {
            world
                .record(
                    Actor::Driver,
                    StoreEvent::FieldSet {
                        id,
                        component: CREATURE.into(),
                        field: "base_hp".into(),
                        value: json!(def.hp),
                    },
                )
                .map_err(|e| e.to_string())?;
        }
        if heavy || hard {
            super::combat::rescale(world, id).map_err(|e| e.to_string())?;
            rescaled += 1;
        }
    }
    for (id, field, value) in &sets {
        world
            .record(
                Actor::Driver,
                StoreEvent::FieldSet {
                    id: *id,
                    component: CREATURE.into(),
                    field: (*field).into(),
                    value: json!(value),
                },
            )
            .map_err(|e| e.to_string())?;
    }
    Ok(sets.len() + rescaled)
}
