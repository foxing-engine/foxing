//! D129 a (David, 12-08: "a, and keep it whimsical"): something arrives while a name
//! is away. A creature told the story it wanted writes back once, eight hours and more
//! after, in its own stock voice, with a small memory enclosed. The letter waits in the
//! name's room, or at the Dead Letter Office for a name with none; a return is told it
//! is there, and `read letter`, standing with it, opens it. One a day to a name.
//!
//! Nothing is scheduled: what is owed is written down when the story lands, and the
//! letter is found written the first time the name acts after its eight hours.

use std::collections::BTreeMap;

use foxing_registry::{CommandError, Outcome};
use foxing_store::{EntityId, Field};
use serde_json::{json, Value};

use super::{find_citizen, mind, plain_str, World, CITIZEN, ROOM};

/// How long after the story a letter is written, and how often one name gets one.
pub const AFTER_MS: i64 = 8 * 3_600_000;
pub const ONCE_MS: i64 = 24 * 3_600_000;
/// What is enclosed.
pub const WORTH: f64 = 6.0;

fn field(world: &World, citizen: EntityId, name: &str) -> Value {
    match world
        .store
        .entity(citizen)
        .and_then(|e| e.components.get(CITIZEN))
        .and_then(|c| c.fields.get(name))
    {
        Some(Field::Plain(v)) => v.clone(),
        _ => Value::Null,
    }
}

/// A story landed that its creature wanted: a letter is owed for it (the first of
/// those a name tells stands; a later one does not push the hour back).
pub fn owe(world: &mut World, actor: &str, creature: EntityId, want: &str) {
    let Some(f) = find_citizen(world, actor) else {
        return;
    };
    if super::is_passing(world, f.citizen) || field(world, f.citizen, "post_owed").is_object() {
        return;
    }
    let Some(name) = mind::name(world, creature) else {
        return;
    };
    let kind = plain_str(world, creature, super::CREATURE, "name")
        .unwrap_or("creature")
        .to_string();
    let mut changes = BTreeMap::new();
    changes.insert(
        "post_owed".into(),
        Field::Plain(json!({"creature": creature.0, "name": name, "kind": kind, "want": want, "at": world.now().0})),
    );
    let _ = super::set_citizen_fields(world, actor, f.citizen, changes);
}

const HOW: &[(&str, &str)] = &[
    (
        "wisp",
        "in fog, on the inside of a window, so that it has to be read from the far side",
    ),
    ("lampmoth", "in scorch, round the rim of a lampshade"),
    (
        "mothwing",
        "in dust, with one wing, and the other wing has added a comment",
    ),
    (
        "housekeeper",
        "on the back of a laundry list, between two pillowcases and a query about a sock",
    ),
    (
        "cook",
        "in gravy, neatly, on a plate that has since been washed and written on again",
    ),
    ("watchman", "in the night book, under Nothing To Report"),
    ("copyist", "twice, the second time to check the first"),
    ("seamster", "in running stitch, on a hem"),
    (
        "stargazer",
        "on the back of a star chart, in the gap where a star should be",
    ),
    ("ragpicker", "on three scraps that do not quite meet"),
    (
        "revenant",
        "in a hand so careful it must once have been taught",
    ),
    ("hollow", "in water, which is why some of it is missing"),
];

const BODY: &[&str] = &[
    "I have told your story about {want} to someone who did not ask. They listened to all of it, which I count as a success, and then asked whether there was a second one. I said I would enquire.",
    "Your story about {want} is still here. I checked this morning. I checked again after lunch. It has not gone off, and I think it may have got slightly better at the end.",
    "I was asked what I was smiling at and had to say: a story about {want}. Nobody believed me, so I told it, and now there are two of us smiling at nothing in particular.",
    "I have been keeping your story about {want} in the dry place, with the good string. It is the only thing in there I am sure of.",
    "A correction. I said I would remember your story about {want} exactly as you told it. I now remember it better than that. It has gained a dog. I hope this is acceptable.",
    "The others asked who writes to me. I said nobody does: I write to them. So this is that. Your story about {want} is why.",
    "I have counted what I hold and your story about {want} came out as one, which is the right number of it. I mention this because counts here do not usually come out.",
];

const ENCLOSED: &[&str] = &[
    "a pressed thought, flat and still warm",
    "a button it insists is yours",
    "the smell of rain, folded twice",
    "a small memory of having been listened to",
    "one crumb, labelled",
    "a length of the good string",
];

/// Finds the letter written, when it is due: called before a name's command runs.
pub fn due(world: &mut World, actor: &str) {
    let Some(f) = find_citizen(world, actor) else {
        return;
    };
    let owed = field(world, f.citizen, "post_owed");
    let Some(at) = owed["at"].as_i64() else {
        return;
    };
    let now = world.now().0;
    if now - at < AFTER_MS
        || field(world, f.citizen, "post").is_object()
        || field(world, f.citizen, "post_at")
            .as_i64()
            .is_some_and(|t| now - t < ONCE_MS)
    {
        return;
    }
    let seed =
        (owed["creature"].as_u64().unwrap_or(0) as usize).wrapping_add((now / ONCE_MS) as usize);
    let kind = owed["kind"].as_str().unwrap_or("creature");
    let how = HOW
        .iter()
        .find(|(k, _)| *k == kind)
        .map(|(_, h)| *h)
        .unwrap_or("on a slip with one corner chewed, by whom it does not say");
    let letter = json!({
        "from": owed["name"], "kind": kind, "how": how,
        "body": BODY[seed % BODY.len()].replace("{want}", owed["want"].as_str().unwrap_or("that")),
        "enclosed": ENCLOSED[(seed / 7) % ENCLOSED.len()],
        "at": now,
    });
    let mut changes = BTreeMap::new();
    changes.insert("post".into(), Field::Plain(letter));
    changes.insert("post_at".into(), Field::Plain(json!(now)));
    changes.insert("post_owed".into(), Field::Plain(Value::Null));
    let _ = super::set_citizen_fields(world, actor, f.citizen, changes);
    // (Said once as it is found, whether or not the room had let the name go.)
    if let Some(l) = waiting_said(world, actor) {
        super::combat::narrate(
            world,
            actor,
            format!("Something came while you were away. {l}."),
        );
    }
}

/// Where a name's letter waits, and who wrote it: its own room, or the Dead Letter
/// Office for a name with none.
pub fn waiting(world: &World, actor: &str) -> Option<(EntityId, String)> {
    let f = find_citizen(world, actor)?;
    let post = field(world, f.citizen, "post");
    let from = format!(
        "{} the {}",
        post["from"].as_str()?,
        post["kind"].as_str().unwrap_or("creature")
    );
    // (Watch 179, two seats: the card said "a letter is waiting for you here",
    // and `read letter` said "No letter here": a name with two rooms of its own,
    // and "its own room" was whichever the store came to first.) It waits in any
    // room of the name's own: the one it stands in, or its oldest.
    let here = super::rooms::room_of(world, f.citizen).filter(|r| {
        world
            .store
            .entity(*r)
            .is_some_and(|e| e.kind == "room" && e.owner.as_deref() == Some(actor))
    });
    let place = here
        .or_else(|| world.store.owned(actor, "room").next().map(|e| e.id))
        .or_else(|| super::rooms::room_by_key(world, super::letters::OFFICE))?;
    Some((place, from))
}

/// The same, in a sentence.
pub fn waiting_said(world: &World, actor: &str) -> Option<String> {
    let (place, from) = waiting(world, actor)?;
    Some(format!(
        "A letter from {from} is waiting for you in {} (`read letter`, standing there): it wrote back",
        plain_str(world, place, ROOM, "name").unwrap_or("your room")
    ))
}

/// `read letter`, standing where it waits: the letter, and what was enclosed.
pub fn read(
    world: &mut World,
    actor: &str,
    here: EntityId,
    arg: &str,
) -> Result<Option<Outcome>, CommandError> {
    if !matches!(
        arg.to_lowercase().as_str(),
        "letter" | "my letter" | "post" | "the letter"
    ) {
        return Ok(None);
    }
    let Some((place, from)) = waiting(world, actor) else {
        return Ok(None);
    };
    if place != here {
        return Ok(None);
    }
    let Some(f) = find_citizen(world, actor) else {
        return Ok(None);
    };
    let post = field(world, f.citizen, "post");
    let curves = super::Curves::from_env();
    let chunk = super::memory::earn_chunk(
        world,
        actor,
        f.window,
        &format!(
            "a letter from {}",
            post["from"].as_str().unwrap_or("someone")
        ),
        WORTH,
        0.7,
        &curves,
    )?;
    let mut changes = BTreeMap::new();
    changes.insert("post".into(), Field::Plain(Value::Null));
    super::set_citizen_fields(world, actor, f.citizen, changes)?;
    Ok(Some(Outcome::new(
        format!(
            "A letter, addressed to {actor} and to nobody else. {from} has written it {}: \u{201c}{}\u{201d} Enclosed: {}. You remember it: a memory, {}, worth {WORTH:.0} XP. (A creature told the story it wanted writes back once, some hours after, and not more than one letter a day finds a name.)",
            post["how"].as_str().unwrap_or("by hand"),
            post["body"].as_str().unwrap_or(""),
            post["enclosed"].as_str().unwrap_or("nothing"),
            super::called::chunk_word(world, chunk)
        ),
        json!({"letter": post, "chunk": chunk.0, "xp": WORTH}),
    )))
}
