//! D88 b (David, 12-06): tier 2, voiced and familiar, for the six of the Kept House.
//!
//! A word said to one of the six is answered at once, as any named creature answers
//! (talk.rs), and is also put before the desk's model, which writes the rest of the
//! answer in that resident's manner. It finds the speaker within a few minutes, if
//! they are still in the world. The house's own are familiar too: each keeps how
//! often a name has spoken to it and the last few things said, and the model is
//! given those, so the fifth word to Wimble is answered as to someone Wimble knows.
//!
//! What the model is given: the resident's name, trade, room and manner (its lines
//! in the Visitors' Book), the speaker's name, what was said, and what was said
//! before. It is never given a creature's word, meaning or want, so it cannot let
//! one slip. What it writes comes back through an admin verb and is checked for form
//! here.

use super::mind::MIND;
use super::{plain_str, CREATURE};
use crate::world::World;
use foxing_log::Actor;
use foxing_registry::{ActorKind, Args, CommandError, CommandSpec, Outcome, ParamType};
use foxing_store::{EntityId, Field};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

/// A resident's voiced answer was said: `{creature, resident, to, text}`. Public.
pub const VOICED: &str = "disremembered.voiced";
/// A word waits this long for its answer and is then dropped.
pub const WAITS_MS: i64 = 15 * 60 * 1000;
/// The most words waiting on one resident.
const PENDING_MOST: usize = 16;
/// The exchanges a resident keeps with one name.
const KEEPS: usize = 3;
/// The names a resident keeps at all; the longest unseen goes first.
const KNOWS_MOST: usize = 40;
pub const VOICE_MIN: usize = 12;
pub const VOICE_MAX: usize = 320;

fn state(world: &World, creature: EntityId) -> Map<String, Value> {
    match world
        .store
        .entity(creature)
        .and_then(|e| e.components.get(MIND))
        .and_then(|c| c.fields.get("voiced"))
    {
        Some(Field::Plain(Value::Object(o))) => o.clone(),
        _ => Map::new(),
    }
}

fn keep(world: &mut World, creature: EntityId, st: Map<String, Value>) -> Result<(), CommandError> {
    let mut changes = BTreeMap::new();
    changes.insert("voiced".into(), Field::Plain(Value::Object(st)));
    super::mind::set_mind_pub(world, Actor::Driver, creature, changes)
}

/// How many times `actor` has spoken to this resident.
pub fn familiarity(world: &World, creature: EntityId, actor: &str) -> u64 {
    // (`Map`'s index panics on a key that is not there; a `Value`'s does not.)
    Value::Object(state(world, creature))["familiar"][actor]["n"]
        .as_u64()
        .unwrap_or(0)
}

/// What a resident says on the spot when it has nothing by heart for what was said
/// and the desk will answer: the stock line ("I hold what I am given. Ask me what I
/// remember...") read as a refusal until the later answer landed (Watch 44).
pub fn holding_line(world: &World, creature: EntityId) -> Option<&'static str> {
    let res = super::kept::resident_of(world, creature)?;
    if !super::docent::catalog_open(world) {
        return None;
    }
    Some(match res.name {
        "Wimble" => "A moment. I will count it up and tell you.",
        "Sallow" => "Hm. Give me until the clocks disagree again.",
        "Pettifer" => "Let it stand a minute. I will taste it and say.",
        "Quillon" => "I will have an answer for you at the semicolon.",
        "Dunnock" => "Let me turn it over and see where the seam is.",
        _ => "I will look into it. The sky is slow, and so am I.",
    })
}

/// How a resident stands toward a name, in a word, for the tool and for `look`.
pub fn standing(n: u64) -> &'static str {
    match n {
        0 => "a stranger",
        1..=3 => "someone it has met",
        4..=11 => "a familiar face",
        _ => "one of the house's own regulars",
    }
}

/// A word was said to a creature. If it is one of the six, it is counted and put
/// before the desk; what comes back is what to add to the reply, if anything.
pub fn heard(
    world: &mut World,
    creature: EntityId,
    actor: &str,
    text: &str,
    canned: &str,
) -> Result<Option<String>, CommandError> {
    let Some(res) = super::kept::resident_of(world, creature) else {
        return Ok(None);
    };
    let now = world.now().0;
    let mut st = state(world, creature);
    let mut familiar = st
        .get("familiar")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let mut mine = familiar
        .get(actor)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let n = mine.get("n").and_then(Value::as_u64).unwrap_or(0) + 1;
    mine.insert("n".into(), json!(n));
    mine.insert("last_at".into(), json!(now));
    familiar.insert(actor.to_string(), Value::Object(mine));
    while familiar.len() > KNOWS_MOST {
        let Some(oldest) = familiar
            .iter()
            .min_by_key(|(_, v)| v["last_at"].as_i64().unwrap_or(0))
            .map(|(k, _)| k.clone())
        else {
            break;
        };
        familiar.remove(&oldest);
    }
    st.insert("familiar".into(), Value::Object(familiar));
    let mut pending: Vec<Value> = st
        .get("pending")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|p| now - p["at"].as_i64().unwrap_or(0) < WAITS_MS)
        .collect();
    // Two words of a name's may wait (Watch 44: of two tells in one message only the
    // newer was answered, and nothing said so); a third takes the oldest's place.
    let mut let_go = false;
    while pending.iter().filter(|p| p["by"] == actor).count() >= 2 {
        if let Some(i) = pending.iter().position(|p| p["by"] == actor) {
            pending.remove(i);
            let_go = true;
        }
    }
    let seq = st.get("seq").and_then(Value::as_u64).unwrap_or(0) + 1;
    st.insert("seq".into(), json!(seq));
    let queued = pending.len() < PENDING_MOST && super::docent::catalog_open(world);
    if queued {
        let short: String = text.chars().take(300).collect();
        pending.push(json!({"id": creature.0 * 1000 + seq % 1000, "by": actor, "text": short, "canned": canned, "at": now}));
    }
    st.insert("pending".into(), Value::Array(pending));
    keep(world, creature, st)?;
    let knows = match n {
        4 => format!(" {} has started to know your step.", res.name),
        12 => format!(
            " {} does not look up to see who it is any more; it knows.",
            res.name
        ),
        _ => String::new(),
    };
    // Watch 45: of three words in one message the first was promised an answer and
    // got none. It is said when one is let go.
    let knows = if let_go && queued {
        format!("{knows} ({} turns over two of your words at a time; the oldest of them has been let go for this one.)", res.name)
    } else {
        knows
    };
    Ok(Some(if queued {
        format!("{knows} ({} is one of the six who board here, and goes on thinking about what is said to it: the rest of its answer finds you within a minute or so, wherever you are, and `messages` keeps it.)", res.name)
    } else {
        knows
    }))
}

/// The words waiting, for the tool: each with the resident's manner and what it
/// knows of the speaker. Nothing of any creature's word, meaning or want.
pub fn pending(world: &World) -> Vec<Value> {
    let now = world.now().0;
    let mut out = Vec::new();
    for e in world.store.of_kind("creature") {
        let Some(res) = super::kept::resident_of(world, e.id) else {
            continue;
        };
        let st = state(world, e.id);
        let whole = Value::Object(st.clone());
        for p in st
            .get("pending")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if now - p["at"].as_i64().unwrap_or(0) >= WAITS_MS {
                continue;
            }
            let by = p["by"].as_str().unwrap_or("");
            let n = whole["familiar"][by]["n"].as_u64().unwrap_or(1);
            out.push(json!({
                "id": p["id"], "resident": res.name, "trade": res.kind,
                "room": e.parent.and_then(|r| plain_str(world, r, super::ROOM, "name")),
                "manner": res.book,
                "by": by, "said": p["text"], "already_answered": p["canned"],
                "times_spoken": n, "standing": standing(n),
                "earlier": whole["familiar"][by]["last"],
            }));
        }
    }
    out
}

/// The tool's answer for a waiting word: checked for form, said to the speaker, kept.
pub fn voice(world: &mut World, id: u64, text: &str) -> Result<String, CommandError> {
    let text = text.trim().to_string();
    let n = text.chars().count();
    if !(VOICE_MIN..=VOICE_MAX).contains(&n) {
        return Err(CommandError::precondition(format!(
            "A voiced answer is {VOICE_MIN} to {VOICE_MAX} characters; that was {n}."
        )));
    }
    if text.contains(['[', ']', '`', '<', '>', '{', '}', '|', '\\', '"'])
        || text.chars().any(char::is_control)
        || text.to_lowercase().contains("http")
    {
        return Err(CommandError::precondition(
            "A voiced answer is plain speech: no brackets, marks, quotes, links or lines.",
        ));
    }
    let creature = EntityId(id / 1000);
    let Some(res) = super::kept::resident_of(world, creature) else {
        return Err(CommandError::precondition(format!(
            "No word waits under {id}: that is none of the six."
        )));
    };
    let mut st = state(world, creature);
    let mut pending: Vec<Value> = st
        .get("pending")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let Some(at) = pending.iter().position(|p| p["id"].as_u64() == Some(id)) else {
        return Err(CommandError::precondition(format!(
            "No word waits under {id}; it was answered, or it waited too long."
        )));
    };
    let p = pending.remove(at);
    let by = p["by"].as_str().unwrap_or("").to_string();
    st.insert("pending".into(), Value::Array(pending));
    if let Some(mine) = st
        .get_mut("familiar")
        .and_then(Value::as_object_mut)
        .and_then(|f| f.get_mut(&by))
        .and_then(Value::as_object_mut)
    {
        let mut last: Vec<Value> = mine
            .get("last")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        last.push(json!({"said": p["text"], "answered": text}));
        while last.len() > KEEPS {
            last.remove(0);
        }
        mine.insert("last".into(), Value::Array(last));
    }
    keep(world, creature, st)?;
    let kind = plain_str(world, creature, CREATURE, "name")
        .unwrap_or(res.kind)
        .to_string();
    let Some(f) = super::find_citizen(world, &by) else {
        return Ok(format!("{by} is forgotten; kept, and said to nobody"));
    };
    // (Said to one who has gone, too: `messages` keeps it for their return.)
    let same_room = super::rooms::room_of(world, f.citizen)
        == world.store.entity(creature).and_then(|e| e.parent);
    super::combat::narrate(
        world,
        &by,
        if same_room {
            format!("{} the {kind} has been thinking about what you said, and says: \u{201c}{text}\u{201d}", res.name)
        } else {
            format!("Word from the Kept House finds you: {} the {kind} thought about what you said, and sends this after you: \u{201c}{text}\u{201d}", res.name)
        },
    );
    let _ = world.note(
        Actor::Driver,
        VOICED,
        json!({"creature": creature.0, "resident": res.name, "to": by, "text": text}),
    );
    Ok(format!("said to {by}"))
}

pub fn register(world: &mut World) {
    world.register(
        CommandSpec::new(
            "disremembered.voice",
            "Operator. One of the six of the Kept House answers a word said to it (GET /v0/docent lists them under voiced): voice <id> \"<what it says>\". 12 to 320 characters of plain speech in that resident's manner. Once to a word; the speaker is told wherever they are in the world.",
        )
        .param("id", ParamType::Integer, true, "the waiting word's id")
        .param("text", ParamType::Text, true, "what the resident says, quoted")
        .allowed(&[ActorKind::Admin]),
        Box::new(|w: &mut World, _, args: &Args| {
            let id = args.int("id").unwrap_or(0).max(0) as u64;
            let said = voice(w, id, args.str("text").unwrap_or(""))?;
            Ok(Outcome::new(format!("Voiced: {id}, {said}."), json!({"id": id, "said": said})))
        }),
    );
}
