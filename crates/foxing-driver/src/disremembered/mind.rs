//! Creatures that are remembered become someone.
//!
//! A creature's awareness is its level: the sum of the unfaded chunks in its window, the
//! same sum a citizen has. `remember <chunk> <creature>` moves one of your chunks into
//! it, and your name is kept on it. Tiers are bars on that level, each held with
//! hysteresis so a creature at the edge does not flicker; the first, *named*, gives it a
//! name and the sense to know who keeps it. Everything it holds fades on the chunks'
//! own curves, so a creature nobody feeds is scenery again by the weekend.
//!
//! What is held can be taken: a creature with chunks does not die when it goes down.
//! The one who felled it takes one of its memories, it is shaken for a while, and it
//! stands up with the rest.

use super::{internal, plain_num, plain_str, CHUNK, CREATURE};
use crate::world::World;
use foxing_log::Actor;
use foxing_registry::CommandError;
use foxing_store::{EntityId, Field, StoreEvent};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub const MIND: &str = "disremembered.mind";
/// A tier changed: `{creature, kind, name, from, to, level}`.
pub const TIER: &str = "disremembered.tier";
/// A memory was taken from a creature: `{creature, kind, name, by, chunk, with}`.
pub const TAKEN: &str = "disremembered.taken";

/// The bars, in level, and where each tier is lost again (half the bar).
pub const TIERS: &[(u32, f64, &str)] = &[(1, 60.0, "named"), (2, super::calling::BAR, "called")];

/// How long a creature stays shaken after a memory is taken, if its room says nothing.
const SHAKEN_SECONDS: i64 = 300;

/// The world's first names, dealt by the hash of a creature's id when the Namery's
/// pool is empty; reserved (the Namery refuses them for citizens and stockings).
pub(crate) const NAMES: &[&str] = &[
    "Ossian",
    "Wren",
    "Tallow",
    "Mote",
    "Hesper",
    "Fennick",
    "Lute",
    "Sorrel",
    "Quill",
    "Brindle",
    "Nim",
    "Vesper",
    "Ashby",
    "Loam",
    "Pell",
    "Thimble",
    "Marrow",
    "Ides",
    "Cinder",
    // (R368: this was "Hollis", which is the Docent's own first name: a creature
    // dealt it could not be told from the Docent by `attack Hollis` or `tell
    // Hollis`. Two tests met it when a new room moved the dice.)
    "Hallam",
    "Tansy",
    "Grist",
    "Orrin",
    "Moth",
    "Sable",
    "Dunmore",
    "Isk",
    "Pyre",
    "Lantern",
    "Rook",
    "Wick",
    "Fathom",
    // 11-21: sixty-four more (David: "increase the pool").
    "Abner",
    "Alder",
    "Barrow",
    "Bistre",
    "Calloway",
    "Carrow",
    "Corrie",
    "Corbin",
    "Dapple",
    "Darrow",
    "Dovey",
    "Edda",
    "Ebbet",
    "Farrow",
    "Fenna",
    "Finial",
    "Gorse",
    "Gossamer",
    "Hallow",
    "Harrow",
    "Hobb",
    "Ilex",
    "Jessop",
    "Kestrel",
    "Kerrow",
    "Larkin",
    "Linnet",
    "Lorimer",
    "Madder",
    "Morrow",
    "Merrow",
    "Mirren",
    "Nesh",
    "Oakum",
    "Odell",
    "Osier",
    "Paget",
    "Pargeter",
    "Plover",
    "Quoin",
    "Rennet",
    "Rushlight",
    "Sedge",
    "Selby",
    "Skerry",
    "Spindle",
    "Tamsin",
    "Teasel",
    "Tibb",
    "Tolliver",
    "Umber",
    "Vane",
    "Wicker",
    "Winnow",
    "Wisket",
    "Yarrow",
    "Yewan",
    "Zennor",
    "Bracken",
    "Cawley",
    "Fettle",
    "Gantry",
    "Hask",
    "Jorrick",
];

fn name_for(creature: EntityId) -> &'static str {
    let mut h: u64 = 1469598103934665603;
    for b in creature.0.to_le_bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(1099511628211);
    }
    NAMES[(h % NAMES.len() as u64) as usize]
}

/// With the Namery's pool empty: the creature's name by hash from the world's first
/// ninety-six, or the next in the list that no other named creature has; all of those
/// taken, one the Namery mints from the kind's syllables. A creature keeps its own
/// name if it forgets and is remembered again, so its own name is never "taken".
fn free_name_for(world: &World, creature: EntityId, kind: &str) -> (String, &'static str) {
    let mut taken: Vec<String> = world
        .store
        .of_kind("creature")
        .filter(|e| e.id != creature)
        .filter_map(|e| name(world, e.id))
        .collect();
    // And no name a citizen goes by, or a name ever drawn from the pool (the list
    // grew on 11-21, after names had been taken that it now holds).
    taken.extend(
        world
            .store
            .of_kind("citizen")
            .filter_map(|e| e.owner.clone()),
    );
    taken.extend(
        super::namery::used(world)
            .iter()
            .filter_map(|u| u["name"].as_str().map(str::to_string)),
    );
    taken.extend(super::kept::house_names());
    let start = NAMES
        .iter()
        .position(|n| *n == name_for(creature))
        .unwrap_or(0);
    for i in 0..NAMES.len() {
        let n = NAMES[(start + i) % NAMES.len()];
        if !taken.iter().any(|t| t.eq_ignore_ascii_case(n)) {
            return (n.to_string(), "reserved");
        }
    }
    let all_taken = super::namery::taken(world);
    (super::namery::mint(world, kind, &all_taken), "minted")
}

/// (David, 12-13: "we have name collision (two things named Sallow)": a mothwing
/// was dealt the name of the Kept House's watchman.) Where two living creatures bear
/// one name, the house's own keeps it, or else the one named first; the other is
/// dealt a new name, and its keepers and the room are told. Run when the world opens.
pub fn undouble(world: &mut World) -> Result<(), String> {
    let mut named: Vec<(EntityId, String)> = world
        .store
        .of_kind("creature")
        .filter_map(|e| name(world, e.id).map(|n| (e.id, n)))
        .collect();
    named.sort_by_key(|(id, _)| id.0);
    let is_house = |world: &World, c: EntityId, n: &str| {
        mind_field(world, c, "resident").is_some_and(|v| !v.is_null())
            || mind_field(world, c, "heir_name").and_then(Value::as_str) == Some(n)
    };
    let mut seen: BTreeMap<String, EntityId> = BTreeMap::new();
    let mut again: Vec<(EntityId, String, EntityId)> = Vec::new();
    for (id, n) in &named {
        let key = n.to_lowercase();
        match seen.get(&key).copied() {
            None => {
                seen.insert(key, *id);
            }
            Some(first) => {
                // The house's own keeps the name over one named before it.
                if is_house(world, *id, n) && !is_house(world, first, n) {
                    seen.insert(key, *id);
                    again.push((first, n.clone(), *id));
                } else {
                    again.push((*id, n.clone(), first));
                }
            }
        }
    }
    for (c, old, kept_by) in again {
        let kind = plain_str(world, c, CREATURE, "name")
            .unwrap_or("creature")
            .to_string();
        let keepers_now = keepers(world, c);
        let new = match super::namery::draw(world, c).map_err(|e| e.to_string())? {
            Some(n) => n,
            None => {
                let (n, how) = free_name_for(world, c, &kind);
                super::namery::record_dealt(world, c, &kind, &keepers_now, &n, how)
                    .map_err(|e| e.to_string())?;
                n
            }
        };
        let mut changes = BTreeMap::new();
        changes.insert("name".to_string(), Field::Plain(json!(new)));
        set_mind(world, Actor::Driver, c, changes).map_err(|e| e.to_string())?;
        let other = display(world, kept_by);
        let room = world
            .store
            .entity(c)
            .and_then(|e| e.parent)
            .and_then(|r| plain_str(world, r, super::ROOM, "name"))
            .unwrap_or("its room")
            .to_string();
        for k in &keepers_now {
            super::combat::narrate(world, k, format!("{old} the {kind}, which you keep, is {new} the {kind} now. Two bore the name {old}, and {other} had the better claim to it; yours keeps everything else it had (what it holds, what it wants, that it knows you). It is in {room}."));
        }
        world.notice(format!("**{old} the {kind}** in {room} is **{new} the {kind}** now: two bore the name {old}, and it stays with {other}."));
    }
    Ok(())
}

/// The window a creature keeps its memories in, if it has one.
pub fn window_of(world: &World, creature: EntityId) -> Option<EntityId> {
    world
        .store
        .children(creature)
        .find(|e| e.kind == "window")
        .map(|e| e.id)
}

/// The window, made if it is not there; for a birth.
pub(crate) fn ensure_window_pub(
    world: &mut World,
    creature: EntityId,
) -> Result<EntityId, CommandError> {
    ensure_window(world, creature)
}

/// A creature born knowing who made it: each of `knowers` is a keeper from the start
/// (the carrier with the word, the parents with themselves), and the sealed name, if
/// any, waits in `heir_name` until it earns a name.
pub(crate) fn born_knowing(
    world: &mut World,
    creature: EntityId,
    knowers: &[&str],
    heir: Option<&str>,
) -> Result<(), CommandError> {
    let kept: Vec<Value> = knowers
        .iter()
        .enumerate()
        .map(|(i, k)| {
            json!({"by": k, "with": if i == 0 { "the word that made it" } else { "being its parent" }})
        })
        .collect();
    let mut changes = BTreeMap::new();
    changes.insert("kept".into(), Field::Plain(Value::Array(kept)));
    changes.insert("heir_name".into(), Field::Plain(json!(heir)));
    set_mind(world, Actor::Driver, creature, changes)
}

fn ensure_window(world: &mut World, creature: EntityId) -> Result<EntityId, CommandError> {
    if let Some(w) = window_of(world, creature) {
        return Ok(w);
    }
    let id = world.store.allocate_id();
    world
        .record(
            Actor::Driver,
            StoreEvent::EntityCreated {
                id,
                kind: "window".into(),
                owner: None,
                parent: Some(creature),
                scopes: vec![],
            },
        )
        .map_err(internal)?;
    Ok(id)
}

/// A creature's awareness: its level.
pub fn level(world: &World, creature: EntityId) -> f64 {
    window_of(world, creature)
        .map(|w| super::memory::level(world, w))
        .unwrap_or(0.0)
}

trait NoneOrNull {
    fn is_none_or_null(&self) -> bool;
}
impl NoneOrNull for Option<&Value> {
    fn is_none_or_null(&self) -> bool {
        self.map_or(true, |v| v.is_null())
    }
}

/// The name a creature had and has lost, while it bears none.
pub fn former(world: &World, creature: EntityId) -> Option<String> {
    if name(world, creature).is_some() {
        return None;
    }
    mind_field(world, creature, "former_name")
        .and_then(Value::as_str)
        .map(str::to_string)
}

fn mind_field<'a>(world: &'a World, creature: EntityId, field: &str) -> Option<&'a Value> {
    match world
        .store
        .entity(creature)?
        .components
        .get(MIND)?
        .fields
        .get(field)?
    {
        Field::Plain(v) => Some(v),
        _ => None,
    }
}

pub fn tier(world: &World, creature: EntityId) -> u32 {
    mind_field(world, creature, "tier")
        .and_then(Value::as_u64)
        .unwrap_or(0) as u32
}

/// The given name, once it has one.
pub fn name(world: &World, creature: EntityId) -> Option<String> {
    mind_field(world, creature, "name")
        .and_then(Value::as_str)
        .map(str::to_string)
}

/// A named creature anywhere in the world, by its given name in any case: the creature
/// and the room it stands in.
pub fn find_named(world: &World, given: &str) -> Option<(EntityId, Option<EntityId>)> {
    let want = given.trim().to_ascii_lowercase();
    world
        .store
        .of_kind("creature")
        .find(|e| name(world, e.id).is_some_and(|n| n.to_ascii_lowercase() == want))
        .map(|e| (e.id, e.parent))
}

/// The named creature whose name is nearest a mistyped one (a letter or two out), for
/// "did you mean" (R266: `tell Kenoch` and `story Lorin` were told there was no such
/// creature, with Kennoch and Lorrin in the room).
pub fn near_named(world: &World, typed: &str) -> Option<String> {
    let want = typed.trim().to_ascii_lowercase();
    if want.len() < 3 {
        return None;
    }
    fn distance(a: &str, b: &str) -> usize {
        let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
        let mut row: Vec<usize> = (0..=b.len()).collect();
        for i in 1..=a.len() {
            let mut last = row[0];
            row[0] = i;
            for j in 1..=b.len() {
                let keep = row[j];
                row[j] = (row[j] + 1)
                    .min(row[j - 1] + 1)
                    .min(last + usize::from(a[i - 1] != b[j - 1]));
                last = keep;
            }
        }
        row[b.len()]
    }
    world
        .store
        .of_kind("creature")
        .filter_map(|e| name(world, e.id))
        .map(|n| (distance(&want, &n.to_ascii_lowercase()), n))
        // (Watch 74: `attack wisp`, in a room with no wisp, was asked "Did you
        // mean Isk?": two letters off is most of a name of three. A short name is
        // near only at one letter.)
        .filter(|(d, n)| {
            let near = if n.len() >= 5 { 2 } else { 1 };
            *d > 0 && (*d <= near || n.to_ascii_lowercase().starts_with(&want))
        })
        .min_by_key(|(d, _)| *d)
        .map(|(_, n)| n)
}

/// David, 11-22: "we should hide the creature identifier from the player (give each
/// an adjective to distinguish them)". Where two unnamed creatures of a kind stood
/// together they were wisp-31833 and wisp-32564. Now each has a word of its own:
/// the pale wisp, the ragged wisp. The word comes from the creature's id, so it
/// keeps it from room to room; two in one room that would share a word take the
/// next free one, the older first. The play page draws the same words by the same
/// rule (`TAGS` there must match these, in order). An id is still understood
/// wherever one is typed.
pub const TAGS: &[&str] = &[
    "pale", "lean", "squat", "ragged", "quick", "slow", "dim", "bright", "grey", "thin", "stout",
    "crooked", "quiet", "restless", "dusty", "damp", "bent", "small", "tall", "sly", "wary",
    "bold", "drab", "frayed", "mottled", "scarred", "sleek", "gaunt", "hunched", "limping",
    "nervous", "patient", "sullen", "twitchy", "watchful", "weary", "young", "lopsided", "narrow",
    "broad", "sharp", "blunt", "faint", "dark", "ashen", "sooty", "rusty", "mossy", "chalky",
    "smoky", "glassy", "shy", "stiff", "loud", "meek", "proud", "sour", "mild",
];

/// The word that tells this unnamed creature from the others of its kind here.
pub fn tag(world: &World, creature: EntityId) -> &'static str {
    let n = TAGS.len() as u64;
    let kind = plain_str(world, creature, CREATURE, "name").unwrap_or("");
    let mut twins: Vec<u64> = world
        .store
        .entity(creature)
        .and_then(|e| e.parent)
        .map(|room| {
            world
                .store
                .children(room)
                .filter(|e| e.kind == "creature")
                .filter(|e| plain_str(world, e.id, CREATURE, "name") == Some(kind))
                .filter(|e| name(world, e.id).is_none())
                .map(|e| e.id.0)
                .collect()
        })
        .unwrap_or_default();
    twins.sort_unstable();
    let mut taken: Vec<u64> = Vec::new();
    for t in twins {
        let mut i = t % n;
        while taken.contains(&i) && (taken.len() as u64) < n {
            i = (i + 1) % n;
        }
        taken.push(i);
        if t == creature.0 {
            return TAGS[i as usize];
        }
    }
    TAGS[(creature.0 % n) as usize]
}

/// "pale wisp": an unnamed creature as it is told apart and aimed at.
pub fn tagged(world: &World, creature: EntityId) -> String {
    format!(
        "{} {}",
        tag(world, creature),
        plain_str(world, creature, CREATURE, "name").unwrap_or("?")
    )
}

/// "Ossian the ragpicker", or "ragpicker".
pub fn display(world: &World, creature: EntityId) -> String {
    let kind = plain_str(world, creature, CREATURE, "name").unwrap_or("?");
    match name(world, creature) {
        Some(n) => format!("{n} the {kind}"),
        None => kind.to_string(),
    }
}

/// Who has given it a memory, in order of first gift, each once.
pub fn keepers(world: &World, creature: EntityId) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for k in mind_field(world, creature, "kept")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if let Some(by) = k["by"].as_str() {
            if !out.iter().any(|o| o == by) {
                out.push(by.to_string());
            }
        }
    }
    out
}

/// The `kept` list as it stands: `[{by, with}]`.
pub fn kept(world: &World, creature: EntityId) -> Vec<Value> {
    mind_field(world, creature, "kept")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

/// Whether the Docent keeps it near the door (pilots.rs).
pub fn is_pilot(world: &World, creature: EntityId) -> bool {
    mind_field(world, creature, "pilot").and_then(Value::as_bool) == Some(true)
}

/// Who fed it last: the hand on the latest feed, counted again even if it fed before
/// (`keepers` lists each name once, first appearance, so its last was the wrong
/// one: "since Pindle fed me to it", of a parent). Births and confidings are not feeds.
/// Who fed it to its name, as kept at the moment; the last feeder when nothing was kept.
pub fn namer(world: &World, creature: EntityId) -> Option<String> {
    mind_field(world, creature, "namer")
        .and_then(|v| v.as_str().map(str::to_string))
        .or_else(|| last_feeder(world, creature))
}

pub fn last_feeder(world: &World, creature: EntityId) -> Option<String> {
    mind_field(world, creature, "kept")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .rev()
        .filter(|k| k.get("creature").is_none())
        .filter(|k| {
            !k["with"].as_str().is_some_and(|w| {
                w == "the word that made it"
                    || w == "being its parent"
                    || w.starts_with("its story of")
            })
        })
        .find_map(|k| k["by"].as_str().map(str::to_string))
}

/// Still reeling from a memory taken.
pub fn shaken(world: &World, creature: EntityId) -> bool {
    shaken_for(world, creature).is_some()
}

/// How much longer it is shaken, in ms, if it is.
pub fn shaken_for(world: &World, creature: EntityId) -> Option<i64> {
    mind_field(world, creature, "shaken_until")
        .and_then(Value::as_i64)
        .map(|t| t - world.now().0)
        .filter(|ms| *ms > 0)
}

/// How many names a creature is remembered to have known.
const KNEW_MAX: usize = 40;

/// Whether this creature ever kept something of `actor`'s, or a story of theirs.
pub fn knew(world: &World, creature: EntityId, actor: &str) -> bool {
    mind_field(world, creature, "knew")
        .and_then(Value::as_array)
        .is_some_and(|a| a.iter().any(|n| n == actor))
}

/// A story told is a name known: marked, so a later "does not know you" can say it
/// once did.
pub(crate) fn met(world: &mut World, creature: EntityId, actor: &str) -> Result<(), CommandError> {
    if knew(world, creature, actor) {
        return Ok(());
    }
    let mut knew_now = mind_field(world, creature, "knew")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    knew_now.push(json!(actor));
    let mut changes = BTreeMap::new();
    changes.insert("knew".into(), Field::Plain(Value::Array(knew_now)));
    set_mind(world, Actor::Driver, creature, changes)
}

/// `set_mind`, for the modules beside this one (the hidden word).
pub(crate) fn set_mind_pub(
    world: &mut World,
    actor: Actor,
    creature: EntityId,
    changes: BTreeMap<String, Field>,
) -> Result<(), CommandError> {
    set_mind(world, actor, creature, changes)
}

fn set_mind(
    world: &mut World,
    actor: Actor,
    creature: EntityId,
    changes: BTreeMap<String, Field>,
) -> Result<(), CommandError> {
    let mut fields = world
        .store
        .entity(creature)
        .and_then(|e| e.components.get(MIND))
        .map(|c| c.fields.clone())
        .unwrap_or_default();
    if !fields.contains_key("tier") {
        fields.insert("tier".into(), Field::Plain(json!(0)));
    }
    if !fields.contains_key("kept") {
        fields.insert("kept".into(), Field::Plain(json!([])));
    }
    fields.extend(changes);
    // R250: who it has ever kept, so that forgetting can be said as forgetting.
    let mut knew: Vec<Value> = match fields.get("knew") {
        Some(Field::Plain(Value::Array(a))) => a.clone(),
        _ => Vec::new(),
    };
    if let Some(Field::Plain(Value::Array(kept))) = fields.get("kept") {
        for k in kept {
            if let Some(by) = k["by"].as_str() {
                if !knew.iter().any(|n| n == by) {
                    knew.push(json!(by));
                }
            }
        }
    }
    if knew.len() > KNEW_MAX {
        let cut = knew.len() - KNEW_MAX;
        knew.drain(..cut);
    }
    fields.insert("knew".into(), Field::Plain(Value::Array(knew)));
    world
        .record(
            actor,
            StoreEvent::ComponentSet {
                id: creature,
                component: MIND.into(),
                fields,
            },
        )
        .map(|_| ())
        .map_err(internal)
}

/// Copy a chunk into another window under another owner; the original is spent.
pub(crate) fn move_chunk(
    world: &mut World,
    actor: &str,
    chunk: EntityId,
    to: EntityId,
    owner: Option<String>,
) -> Result<(EntityId, String), CommandError> {
    let fields = world
        .store
        .entity(chunk)
        .and_then(|e| e.components.get(CHUNK))
        .map(|c| c.fields.clone())
        .ok_or_else(|| CommandError::precondition("That chunk is gone."))?;
    let source = plain_str(world, chunk, CHUNK, "source")
        .unwrap_or("something")
        .to_string();
    let me = Actor::Citizen(actor.to_string());
    world
        .record(me.clone(), StoreEvent::EntityRemoved { id: chunk })
        .map_err(internal)?;
    let id = world.store.allocate_id();
    world
        .record(
            me.clone(),
            StoreEvent::EntityCreated {
                id,
                kind: "chunk".into(),
                owner,
                parent: Some(to),
                scopes: vec![],
            },
        )
        .map_err(internal)?;
    world
        .record(
            me,
            StoreEvent::ComponentSet {
                id,
                component: CHUNK.into(),
                fields,
            },
        )
        .map_err(internal)?;
    // D135 b: the slow first hour is the earner's; given on, a memory takes the
    // curve it would have had.
    super::memory::leave_window(world, id).map_err(internal)?;
    Ok((id, source))
}

/// A chunk just minted into a creature's window belongs to no one: re-created without
/// an owner, so it is the creature's, not resolvable by the citizen who caused it.
pub(crate) fn disown(world: &mut World, chunk: EntityId) -> Result<EntityId, CommandError> {
    let window = world
        .store
        .entity(chunk)
        .and_then(|e| e.parent)
        .ok_or_else(|| internal("chunk has no window"))?;
    let (id, _) = move_chunk(world, "nobody", chunk, window, None)?;
    Ok(id)
}

/// `actor` gives a creature one of their chunks. Returns what the memory was of and the
/// creature's level after.
pub fn give(
    world: &mut World,
    actor: &str,
    chunk: EntityId,
    creature: EntityId,
) -> Result<(String, f64), CommandError> {
    let window = ensure_window(world, creature)?;
    let (_, source) = move_chunk(world, actor, chunk, window, None)?;
    let mut kept = mind_field(world, creature, "kept")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    kept.push(json!({"by": actor, "with": source}));
    let mut changes = BTreeMap::new();
    changes.insert("kept".into(), Field::Plain(Value::Array(kept)));
    set_mind(world, Actor::Citizen(actor.to_string()), creature, changes)?;
    let kind = plain_str(world, creature, CREATURE, "name")
        .unwrap_or("?")
        .to_string();
    let lvl = level(world, creature);
    let _ = world.note(
        Actor::Citizen(actor.to_string()),
        super::building::REMEMBERED,
        json!({"creature": creature.0, "kind": kind, "name": name(world, creature), "by": actor, "with": source, "spent": chunk.0, "level": lvl}),
    );
    check_tier(world, creature)?;
    Ok((source, lvl))
}

/// One of a creature's memories goes to the one who felled it. The creature is shaken
/// and stands back up whole. `None` when it had nothing to take.
/// Returns the new chunk, what it was of, what it is worth now, and what it was worth
/// when the creature got it. The memory is minted afresh at its *current* value, on
/// the killer's own curve: a memory that had faded to a tenth in the creature's keeping
/// once arrived showing "0.07 of 38.0", a kill line said nothing of its worth, and the
/// ledger counted the 38.
pub fn take(
    world: &mut World,
    killer: &str,
    killer_window: EntityId,
    creature: EntityId,
    vividity: f64,
    curves: &super::Curves,
) -> Result<Option<(EntityId, String, f64, f64)>, CommandError> {
    let Some(window) = window_of(world, creature) else {
        return Ok(None);
    };
    let chunks: Vec<EntityId> = world
        .store
        .children(window)
        .filter(|e| e.kind == "chunk")
        .map(|e| e.id)
        .collect();
    if chunks.is_empty() {
        return Ok(None);
    }
    let now = world.now();
    let value_of = |id: EntityId| {
        world
            .store
            .read_field(id, CHUNK, "value", now)
            .ok()
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0)
    };
    // The memory worth most. A creature whose memories have all faded to chaff is
    // not worth taking from: it comes apart like any other, so its kind's worth is
    // paid and it may leave something behind (a wisp holding a tenth of an XP once
    // paid "worth 0" and never dropped an ember).
    let pick = chunks
        .iter()
        .copied()
        .max_by(|a, b| {
            value_of(*a)
                .partial_cmp(&value_of(*b))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .unwrap_or(chunks[0]);
    let worth = (value_of(pick) * 100.0).round() / 100.0;
    if worth < 1.0 {
        for id in chunks {
            world
                .record(Actor::Driver, StoreEvent::EntityRemoved { id })
                .map_err(internal)?;
        }
        return Ok(None);
    }
    let was = plain_num(world, pick, CHUNK, "size").unwrap_or(worth);
    let source = plain_str(world, pick, CHUNK, "source")
        .unwrap_or("something")
        .to_string();
    world
        .record(
            Actor::Citizen(killer.to_string()),
            StoreEvent::EntityRemoved { id: pick },
        )
        .map_err(internal)?;
    // R247: a story a creature held, won in a fight, read in `chunks` as a story
    // told to its winner. The name says where it came from.
    let kept_as = if source.contains("'s story of ") && !source.contains(" (taken from ") {
        let k = plain_str(world, creature, CREATURE, "name").unwrap_or("creature");
        format!("{source} (taken from {})", an(k))
    } else {
        source.clone()
    };
    let id = super::memory::earn_chunk(
        world,
        killer,
        killer_window,
        &kept_as,
        worth,
        vividity,
        curves,
    )?;
    let room = world.store.entity(creature).and_then(|e| e.parent);
    let secs = room
        .and_then(|r| plain_num(world, r, super::SPAWN, "respawn_seconds"))
        .map(|s| s as i64)
        .unwrap_or(SHAKEN_SECONDS);
    let until = world.now().0 + secs * 1000;
    let mut changes = BTreeMap::new();
    changes.insert("shaken_until".into(), Field::Plain(json!(until)));
    set_mind(world, Actor::Citizen(killer.to_string()), creature, changes)?;
    // R263: whoever keeps it hears of it (a keeper learned from `session` that a
    // creature of theirs had been felled twice).
    if let Some(n) = name(world, creature) {
        let where_ = room
            .and_then(|r| plain_str(world, r, super::ROOM, "name"))
            .unwrap_or("somewhere")
            .to_string();
        for k in keepers(world, creature) {
            if k != killer {
                super::combat::narrate(
                    world,
                    &k,
                    format!(
                        "{killer} has felled {n}, whom you keep, in {where_}. It lies shaken for {}, and has lost a memory to them; a `eulogy` that names it, spoken to any named creature, rouses it in half the time.",
                        super::combat::human(secs * 1000)
                    ),
                );
            }
        }
    }
    let max = plain_num(world, creature, CREATURE, "max_hp").unwrap_or(1.0);
    world
        .record(
            Actor::Driver,
            StoreEvent::FieldSet {
                id: creature,
                component: CREATURE.into(),
                field: "hp".into(),
                value: json!(max),
            },
        )
        .map_err(internal)?;
    let kind = plain_str(world, creature, CREATURE, "name")
        .unwrap_or("?")
        .to_string();
    // R240: it was won in a fight with this kind, whatever the memory is of.
    let _ = world.record(
        Actor::Driver,
        StoreEvent::FieldSet {
            id,
            component: super::CHUNK.into(),
            field: "fought".into(),
            value: json!(kind),
        },
    );
    let _ = world.note(
        Actor::Citizen(killer.to_string()),
        TAKEN,
        json!({"creature": creature.0, "kind": kind, "name": name(world, creature), "by": killer, "chunk": id.0, "with": source, "worth": worth, "was": was}),
    );
    check_tier(world, creature)?;
    Ok(Some((id, source, worth, was)))
}

/// Gain a tier at its bar, lose it at half the bar.
pub fn check_tier(world: &mut World, creature: EntityId) -> Result<(), CommandError> {
    // X5: what it holds is what it is: hit points and attack follow its level.
    super::combat::rescale(world, creature)?;
    let lvl = level(world, creature);
    let have = tier(world, creature);
    let mut want = have;
    // R82: on All Names' Day the Namery deals at forty.
    let discount = super::life::naming_discount(world);
    for &(t, bar, _) in TIERS {
        let bar = bar * discount;
        if lvl >= bar {
            want = want.max(t);
        } else if lvl < bar / 2.0 && have >= t {
            want = want.min(t - 1);
        }
    }
    // A starfish that has lost an arm keeps what it is called until it is whole or
    // gone: the arm's share shed took Cobbin under the line mid-fight (11-17), and
    // `attack Cobbin` found no such creature until a fall fed it its name back.
    if super::starfish::is(world, creature)
        && super::starfish::arms(world, creature) < super::starfish::ARMS
    {
        want = want.max(have);
    }
    // C11: who boards at the Kept House, and a traveler lodging there, keep a name
    // whatever they hold.
    if super::kept::of_house(world, creature) {
        want = want.max(1);
    }
    // A traveler is gone tomorrow: it takes up nothing of its own.
    if super::kept::is_traveler(world, creature) {
        want = want.min(1);
    }
    // C19: the bearer keeps its name and its place, and takes up nothing else.
    if super::vellum::is_bearer(world, creature) {
        want = 1;
    }
    // The shopkeep keeps a shop, and is never more or less than that (Watch 28: fed
    // to a name and then past the bar, it walked out and the shop was shut).
    if plain_str(world, creature, CREATURE, "name") == Some(super::shop::KEEPER) {
        return Ok(());
    }
    if want == have {
        return Ok(());
    }
    // A calling goes with the level that carried it.
    if have >= super::calling::TIER && want < super::calling::TIER {
        super::calling::lost(world, creature).map_err(CommandError::internal)?;
    }
    let kind = plain_str(world, creature, CREATURE, "name")
        .unwrap_or("?")
        .to_string();
    let mut changes = BTreeMap::new();
    changes.insert("tier".into(), Field::Plain(json!(want)));
    // The fourth level (calling.rs): between named and called the name stays as it
    // is; what changes is that it wants something, or stops wanting it.
    if have >= 1 && want >= 1 {
        set_mind(world, Actor::Driver, creature, changes)?;
        let given = name(world, creature);
        let _ = world.note(
            Actor::Driver,
            TIER,
            json!({"creature": creature.0, "kind": kind, "name": given, "from": have, "to": want, "level": lvl}),
        );
        let who = display(world, creature);
        if want > have {
            world.notice(format!(
                "**{who}** holds enough now to want something of its own."
            ));
            super::combat::narrate_room(
                world,
                creature,
                &format!("{who} has gone still, the way a thing does when it has just thought of something it means to do. It holds enough now to want something of its own."),
            );
        } else {
            super::combat::narrate_room(
                world,
                creature,
                &format!(
                    "{who} loses the thread of whatever it was about. It still knows its name."
                ),
            );
        }
        return Ok(());
    }
    // A child born with a sealed name opens it now; a creature that had a name takes
    // it back; anyone else is dealt one from the Namery's pool, or, that empty, from
    // the fixed list.
    let free = |world: &World, candidate: &str| {
        !world
            .store
            .of_kind("creature")
            .filter(|e| e.id != creature)
            .filter_map(|e| name(world, e.id))
            .any(|t| t.eq_ignore_ascii_case(candidate))
    };
    let heir = mind_field(world, creature, "heir_name")
        .and_then(Value::as_str)
        .map(str::to_string)
        .filter(|h| free(world, h));
    let former = mind_field(world, creature, "former_name")
        .and_then(Value::as_str)
        .map(str::to_string)
        .filter(|f| free(world, f));
    // Every name dealt is on the Register: an heir's, a former name taken back, the
    // pool's, or one minted from the kind when the pool is empty.
    let given: Option<String> = if want >= 1 {
        let keepers_now = keepers(world, creature);
        Some(match (heir, former) {
            (Some(n), _) => {
                super::namery::record_dealt(world, creature, &kind, &keepers_now, &n, "heir")?;
                n
            }
            (None, Some(n)) => {
                super::namery::record_dealt(world, creature, &kind, &keepers_now, &n, "former")?;
                n
            }
            (None, None) => match super::namery::draw(world, creature)? {
                Some(n) => n,
                None => {
                    let (n, how) = free_name_for(world, creature, &kind);
                    super::namery::record_dealt(world, creature, &kind, &keepers_now, &n, how)?;
                    n
                }
            },
        })
    } else {
        None
    };
    // D85 b: its last words, said while it still has the name to say them with.
    let mut last_words: Option<(String, String)> = None;
    if given.is_none() {
        if let Some(had) = name(world, creature) {
            changes.insert("former_name".into(), Field::Plain(json!(had)));
            let line = super::age::last_words(world, creature, &had);
            last_words = Some((had, line));
        }
    }
    changes.insert("name".into(), Field::Plain(json!(given)));
    // X18: the day it was first named, kept through a name lost and taken back.
    if given.is_some() && mind_field(world, creature, "named_since").is_none_or_null() {
        changes.insert("named_since".into(), Field::Plain(json!(world.now().0)));
    }
    // Who fed it to its name: the last feeder at the moment it crossed, kept so the
    // answer does not drift to whoever fed it last (it told two keepers each had).
    if want > have && given.is_some() && name(world, creature).is_none() {
        if let Some(namer) = last_feeder(world, creature) {
            changes.insert("namer".into(), Field::Plain(json!(namer)));
        }
    }
    set_mind(world, Actor::Driver, creature, changes)?;
    // D148 a (David, 12-14): the Register of Names takes a line when a name fails, as
    // it does when one is dealt, so the book says where a name went.
    if let Some((had, _)) = &last_words {
        let _ = super::craft::world_writes(
            world,
            "namery",
            "the Register of Names",
            "the Namery",
            &format!(
                "{} UTC: {had} has failed: {} that bore it holds too little to keep a name, and answers to its kind. Fed to a name again, it takes this one back.",
                super::system::stamp(world.now().0),
                an(&kind)
            ),
        );
    }
    let _ = world.note(
        Actor::Driver,
        TIER,
        json!({"creature": creature.0, "kind": kind, "name": given, "from": have, "to": want, "level": lvl}),
    );
    let keepers = keepers(world, creature);
    let room = world
        .store
        .entity(creature)
        .and_then(|e| e.parent)
        .map(|r| {
            plain_str(world, r, super::ROOM, "name")
                .unwrap_or("?")
                .to_string()
        })
        .unwrap_or_default();
    if want > have {
        // (David, 12-08: "why is Marrick the revenant kept by dot?" A revenant felled
        // a name, held past sixty by what it took, and was named with no keeper at
        // all: the notice read "kept by ." A name earned off a fall says so.)
        let by = if keepers.is_empty() {
            match world
                .store
                .entity(creature)
                .and_then(|e| e.components.get(CREATURE))
                .and_then(|c| c.fields.get("felled"))
                .and_then(|f| match f {
                    Field::Plain(Value::Array(a)) => a.last().and_then(Value::as_str),
                    _ => None,
                })
                .map(str::to_string)
            {
                Some(fell) => {
                    format!("by what it took from {fell}, whom it felled; nobody keeps it")
                }
                None => "and nobody keeps it".to_string(),
            }
        } else {
            format!("kept by {}", keepers.join(", "))
        };
        world.notice(format!(
            "**{} the {kind}** in {room} has earned its name, {by}.",
            given.as_deref().unwrap_or("?"),
        ));
        super::combat::narrate_room(
            world,
            creature,
            &format!(
                "The {kind} straightens, as if it had just remembered something. It is {} now.",
                given.as_deref().unwrap_or("?")
            ),
        );
    } else {
        world.notice(format!("**The {kind}** in {room} has forgotten its name."));
        super::combat::narrate_room(
            world,
            creature,
            &match &last_words {
                Some((had, line)) => format!(
                    "{had} the {kind} stops, and says, carefully, as if reading it off something: \"{line}\" Then the {kind} looks at nothing in particular. Whatever it was called, it is not now."
                ),
                None => format!(
                    "The {kind} looks at nothing in particular. Whatever it was called, it is not now."
                ),
            },
        );
    }
    Ok(())
}

/// D42 b (David, 11-16): what a named creature holds fades at half the pace while it
/// is at home in a room dug by someone it knows. The resident of 11-16 fed 140 XP to
/// three creatures in an hour and could not hold them on stories alone; a room is
/// now worth inviting into.
pub const HOME_SLOWS: f64 = 2.0;

/// Whether a named creature stands in its home, and its home is a room dug by a
/// name it knows (one who fed it, told it a story, or did what it asked): where
/// `invite` puts it.
pub fn at_home(world: &World, creature: EntityId) -> bool {
    let Some(room) = world.store.entity(creature).and_then(|e| e.parent) else {
        return false;
    };
    if name(world, creature).is_none() || super::life::home_of(world, creature) != Some(room) {
        return false;
    }
    let Some(owner) = world.store.entity(room).and_then(|e| e.owner.clone()) else {
        return false;
    };
    keepers(world, creature).contains(&owner)
        || told_by(world, creature, &owner)
        || super::errand::did_for(world, creature, &owner)
}

/// Once a minute: every memory in the window of a creature at home is put on a curve
/// twice as long, and marked; a marked memory anywhere else (the creature walked out,
/// or the memory was taken from it) goes back on the curve it had.
pub fn settle_homes(world: &mut World) -> Result<(), String> {
    use foxing_time::{Curve, Duration};
    let windows: std::collections::BTreeSet<EntityId> = world
        .store
        .of_kind("creature")
        .filter(|e| e.components.contains_key(MIND) && at_home(world, e.id))
        .filter_map(|e| window_of(world, e.id))
        .collect();
    let moves: Vec<(EntityId, bool, Curve)> = world
        .store
        .of_kind("chunk")
        .filter_map(|e| {
            let slow = matches!(
                e.components.get(CHUNK).and_then(|c| c.fields.get("slow")),
                Some(Field::Plain(Value::Bool(true)))
            );
            let want = e.parent.is_some_and(|p| windows.contains(&p));
            if slow == want {
                return None;
            }
            let t = world.store.timed_field(e.id, CHUNK, "value").ok()?;
            let Curve::Exponential { half_life } = t.curve else {
                return None;
            };
            let hl = if want {
                half_life.0 as f64 * HOME_SLOWS
            } else {
                half_life.0 as f64 / HOME_SLOWS
            };
            Some((
                e.id,
                want,
                Curve::Exponential {
                    half_life: Duration(hl as i64),
                },
            ))
        })
        .collect();
    for (id, slow, curve) in moves {
        world
            .record(
                Actor::Driver,
                StoreEvent::FieldRecurved {
                    id,
                    component: CHUNK.into(),
                    field: "value".into(),
                    curve,
                },
            )
            .map_err(|e| e.to_string())?;
        world
            .record(
                Actor::Driver,
                StoreEvent::FieldSet {
                    id,
                    component: CHUNK.into(),
                    field: "slow".into(),
                    value: json!(slow),
                },
            )
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Fading loses tiers without anyone acting: every tick, check every creature with a mind.
pub fn sweep(world: &mut World) -> Result<(), String> {
    let minded: Vec<EntityId> = world
        .store
        .of_kind("creature")
        .filter(|e| e.components.contains_key(MIND))
        .map(|e| e.id)
        .collect();
    for c in minded {
        check_tier(world, c).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// The creature here that `what` names: an id (`101`, `creature-101`, `wisp-101`), a
/// given name, or a kind (the first of that kind that is not shaken, else the first).
pub fn find_here(world: &World, room: EntityId, what: &str) -> Option<EntityId> {
    let what = what.trim().trim_start_matches("the ").to_lowercase();
    let here: Vec<EntityId> = world
        .store
        .children(room)
        .filter(|e| e.kind == "creature")
        .map(|e| e.id)
        .collect();
    let by_id = what
        .rsplit_once('-')
        .map(|(_, d)| d)
        .unwrap_or(&what)
        .parse::<u64>()
        .ok()
        .map(EntityId);
    if let Some(id) = by_id {
        if here.contains(&id) {
            return Some(id);
        }
    }
    if let Some(id) = here.iter().find(|&&c| {
        name(world, c).is_some_and(|n| n.to_lowercase() == what)
            || display(world, c).to_lowercase() == what
    }) {
        return Some(*id);
    }
    // By the word that tells it from its twins: "pale wisp", or "pale" alone when
    // only one thing here is pale.
    let unnamed_here: Vec<EntityId> = here
        .iter()
        .copied()
        .filter(|&c| name(world, c).is_none())
        .collect();
    if let Some(&c) = unnamed_here.iter().find(|&&c| tagged(world, c) == what) {
        return Some(c);
    }
    let by_tag: Vec<EntityId> = unnamed_here
        .iter()
        .copied()
        .filter(|&c| tag(world, c) == what)
        .collect();
    if by_tag.len() == 1 {
        return Some(by_tag[0]);
    }
    // A kind names the unnamed first: beside an unnamed wisp, Lute the wisp is Lute or
    // the pale wisp, never "wisp". Alone of its kind, it still answers to its kind.
    // (And where no kind is called that, a kind the word is part of: `attack worm`
    // found no bookworm.)
    let exact = here
        .iter()
        .any(|&c| plain_str(world, c, CREATURE, "name").is_some_and(|n| n == what));
    let kind: Vec<EntityId> = here
        .into_iter()
        .filter(|&c| {
            plain_str(world, c, CREATURE, "name").is_some_and(|n| {
                n == what || (!exact && what.len() >= 3 && n.contains(what.as_str()))
            })
        })
        .collect();
    let unnamed: Vec<EntityId> = kind
        .iter()
        .copied()
        .filter(|&c| name(world, c).is_none())
        .collect();
    let same = if unnamed.is_empty() && kind.len() == 1 {
        kind
    } else {
        unnamed
    };
    // The one that can be struck first: not shaken, not newly born (a typed "attack
    // wisp" once picked the newborn beside the ripe one and was refused).
    let strikable = |c: EntityId| {
        !shaken(world, c)
            && !super::kindle::born_at(world, c)
                .is_some_and(|b| world.now().0 - b < super::kindle::GRACE_MS)
    };
    same.iter()
        .copied()
        .find(|&c| strikable(c))
        .or_else(|| same.iter().copied().find(|&c| !shaken(world, c)))
        .or_else(|| same.first().copied())
}

/// Whether `actor` has told this creature a story, under this name, within what the
/// log keeps near.
pub fn told_by(world: &World, creature: EntityId, actor: &str) -> bool {
    super::exchange::stories(world).iter().any(|e| {
        e.kind == super::exchange::STORY
            && e.payload["from"] == actor
            && e.payload["creature"] == creature.0
    })
}

/// What a named creature thinks of the one looking at it.
pub fn regard(world: &World, creature: EntityId, actor: &str) -> Option<String> {
    let n = name(world, creature)?;
    let kind = plain_str(world, creature, CREATURE, "name").unwrap_or("?");
    let keepers = keepers(world, creature);
    Some(if keepers.iter().any(|k| k == actor) {
        format!("{n} the {kind} knows you.")
    } else if super::errand::did_for(world, creature, actor) {
        // (Watch 69, the gate: "'knows you: you did what it asked' appeared before
        // the verdict, and for Fidelle after a 'close'". A story told for its want
        // is known by; whether it was the one is the reading's to say.)
        match super::wanted::short_of(world, creature, actor) {
            Some(false) => format!("{n} the {kind} knows you: it has your story for what it asked, and is turning it over."),
            Some(true) => format!("{n} the {kind} knows you: it holds your story, which was near what it asked and not it."),
            None => format!("{n} the {kind} knows you: you did what it asked."),
        }
    } else if told_by(world, creature, actor) {
        // A story is enough to be known, under any kind of name; a passing visitor
        // read "does not know you" right after its story was kept.
        format!("{n} the {kind} knows you: it holds your story.")
    } else if super::tales::holds_of(world, creature, actor) {
        // It holds a story under this name: that is knowing (a creature holding a
        // name's story told it "no longer knows you", the Watch of 11-19).
        format!("{n} the {kind} knows you: it holds a story of yours, and may tell it.")
    } else if knew(world, creature, actor) {
        // (Watch 84, the teller: `repute` said "9 named creatures know you" and one
        // of the nine said "no longer knows you: what it held of yours has gone",
        // of a creature that had heard a eulogy and held nothing. `repute` counts
        // who has heard a name; this line is about what is held. Both are said.)
        format!("{n} the {kind} knows your name, and holds nothing of yours now (`repute` counts it among those who know you). A story told to it would give it one.")
    } else if super::voiced::familiarity(world, creature, actor) >= 4 {
        // Watch 44: "has started to know your step" in one line and "does not know
        // you" in the next. Two kinds of knowing, said as two.
        format!("{n} the {kind} knows your step by now, from talk; it holds nothing of yours yet, and a story told to it would change that.")
    } else if keepers.is_empty() {
        format!("{n} the {kind} does not know you; a story told to it would change that.")
    } else {
        format!(
            "{n} the {kind} does not know you; a story told to it would change that. It knows {}.",
            keepers
                .iter()
                .rev()
                .take(3)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        )
    })
}

/// Everything the registry needs to know about a creature's mind, for `look`'s JSON.
pub fn summary(world: &World, creature: EntityId) -> Value {
    let n = name(world, creature);
    json!({
        "named": n.as_deref().and_then(|n| super::namery::provenance(world, n)),
        "name": n,
        "tier": tier(world, creature),
        "level": level(world, creature),
        "kept_by": keepers(world, creature),
        "shaken": shaken(world, creature),
        // The fourth level: what it has taken up, as `look` says it.
        "calling": super::calling::said(world, creature),
    })
}

/// Now and then a creature wanders into a dug room that is still remembered.
pub const JOB_WANDER: &str = "disremembered.wander";
/// A creature arrived somewhere it was not spawned: `{creature, kind, room, named}`.
pub const WANDERED: &str = "disremembered.wandered";
const WANDER_EVERY_SECONDS: i64 = 600;
/// Each empty, remembered dug room has one chance in this many, each time.
const WANDER_ONE_IN: u32 = 40;
/// A wanderer has one chance in this many of arriving already holding memories.
const GIFTED_ONE_IN: u32 = 30;
/// Mostly the mild kinds; the last is the one that hunts.
const WANDERERS: &[&str] = &[
    "ragpicker",
    "inkling",
    "mothwing",
    "wisp",
    "ragpicker",
    "mothwing",
    "inkling",
    "wisp",
    "ragpicker",
    "hollow",
];
/// What a gifted stranger holds: things people here have forgotten.
const FORGOTTEN: &[&str] = &[
    "the way home",
    "a second verse",
    "a door that was bricked up",
    "someone's name",
    "the smell of rain",
    "a key to nothing",
    "the last line of a story",
    "a face in a window",
    "a birthday in the wrong month",
    "the color of a front door",
    "how the tune went after the first line",
    "a coat that was lent and not returned",
    "the sound of a particular gate",
    "which pocket the letter was in",
    "a street that had a different name once",
    "the taste of something burnt and eaten anyway",
    "a dog's name, called across a field",
    "the number on a house",
    "what was promised at the station",
    "a window seat on a wet afternoon",
    "the weight of a hand on a shoulder",
    "where the spare key was kept",
    "a joke that needed the other person",
    "the first line of a letter never sent",
];

/// The chance a room holding only named creatures draws a stranger, as one in this
/// many: two at full urgency, forty at none, straight between.
pub fn draw_one_in(urgency: f64) -> u32 {
    (WANDER_ONE_IN as f64 - (WANDER_ONE_IN as f64 - 2.0) * urgency.clamp(0.0, 1.0)).round() as u32
}

fn schedule_wander(world: &mut World) -> Result<(), String> {
    let due = world
        .now()
        .plus(foxing_time::Duration::seconds(WANDER_EVERY_SECONDS));
    world
        .schedule_once(JOB_WANDER, due, json!({}), |_| true)
        .map(|_| ())
}

/// One pass: for each dug room still remembered and empty of unnamed creatures, a
/// small chance.
/// When the world has no named creature left, one stranger comes for certain, holding
/// memories, into one of those rooms: the confiding needs a teller, and the ground
/// floor once fell to none.
pub fn wander(world: &mut World) -> Result<usize, String> {
    let rooms: Vec<EntityId> = world
        .store
        .of_kind("room")
        .filter(|e| e.owner.is_some())
        .map(|e| e.id)
        .filter(|&r| super::building::memory(world, r).is_some_and(|m| m >= super::building::DIM))
        // Empty of the unnamed: a room where only named creatures sit is one a
        // stranger may still wander into, and the one the named can confide in.
        .filter(|&r| {
            super::combat::creatures_in(world, r)
                .iter()
                .all(|c| name(world, c.0).is_some())
        })
        .collect();
    let orphaned = named_count(world) == 0;
    let mut arrived = 0;
    let mut founded = false;
    // The founder's room: a remembered dug room at random. A world nobody has dug in
    // yet gets no founder; its first names are its first players' to give.
    let founder_room = if rooms.is_empty() {
        None
    } else {
        Some(rooms[world.roll(rooms.len() as u32) as usize])
    };
    let urgency_now = urgency(named_count(world));
    for room in rooms {
        let founding = orphaned && !founded && Some(room) == founder_room;
        // A room where a named creature sits alone draws strangers the more the names
        // are few: one chance in two each pass at two or fewer named, the usual one
        // in forty at six or more. A founder waited hours for company at one in forty.
        let drawn = !super::combat::creatures_in(world, room).is_empty();
        // L3: a tended room draws strangers more often.
        let tended = super::tending::WANDER_ONE_IN[super::tending::standing(world, room)];
        let one_in = if drawn {
            draw_one_in(urgency_now).min(tended)
        } else {
            WANDER_ONE_IN.min(tended)
        };
        if !founding && world.roll(one_in) != 0 {
            continue;
        }
        let key = WANDERERS[world.roll(WANDERERS.len() as u32) as usize];
        let Some(d) = super::combat::def_by_key(key) else {
            continue;
        };
        let creature = super::combat::spawn_one(world, room, d).map_err(|e| e.to_string())?;
        let gifted = founding || world.roll(GIFTED_ONE_IN) == 0;
        founded |= founding;
        if gifted {
            let window = ensure_window(world, creature).map_err(|e| e.to_string())?;
            let n = 1 + world.roll(2) as usize;
            for _ in 0..n {
                let what = FORGOTTEN[world.roll(FORGOTTEN.len() as u32) as usize];
                let size = 70.0 + world.roll(80) as f64;
                let curves = super::Curves::from_env();
                super::memory::earn_chunk(world, "nobody", window, what, size, 0.9, &curves)
                    .map_err(|e| e.to_string())?;
            }
            // Minded from the start, so the sweep follows what it holds.
            set_mind(world, Actor::Driver, creature, BTreeMap::new()).map_err(|e| e.to_string())?;
            check_tier(world, creature).map_err(|e| e.to_string())?;
        }
        let rname = plain_str(world, room, super::ROOM, "name")
            .unwrap_or("?")
            .to_string();
        let who = display(world, creature);
        let _ = world.note(
            Actor::Driver,
            WANDERED,
            json!({"creature": creature.0, "kind": d.key, "room": room.0, "named": name(world, creature), "founding": founding}),
        );
        world.notice(format!(
            "**{who}** wandered into {rname}{}.",
            if founding {
                ", already holding memories: the world had no names left"
            } else if gifted {
                ", already holding memories"
            } else {
                ""
            }
        ));
        let hurt = super::combat::still_hurt(world, creature)
            .map(|h| format!(", {h}"))
            .unwrap_or_default();
        super::combat::narrate_room(
            world,
            creature,
            &format!("Something has come in: {who}{hurt}."),
        );
        if d.aggressive {
            super::combat::notice_everyone(world, room)?;
        }
        arrived += 1;
    }
    Ok(arrived)
}

pub const JOB_CONFIDE: &str = "disremembered.confide";
/// A named creature told another creature a story: `{teller, teller_name, kind,
/// listener, listener_kind, listener_name, room, story, paid, named, chance}`. Public.
pub const CONFIDED: &str = "disremembered.confided";
const CONFIDE_EVERY_SECONDS: i64 = 600;
/// Below this level a name is failing: `look` says so. Between the bar a name is
/// earned at (sixty) and the half of it where it goes: at seventy a creature named
/// a minute ago at sixty-one already read as failing, which undercut the moment.
pub const FAILING_BELOW: f64 = 45.0;

/// The urgency the named feel, by how many of them are left: certain at two or
/// fewer, nothing at six or more. A dying population starts feeding the unnamed
/// around it toward a name; a full one keeps its stories for whoever asks.
pub fn urgency(named: usize) -> f64 {
    match named {
        0..=2 => 1.0,
        3 => 0.5,
        4 => 0.25,
        5 => 0.1,
        _ => 0.0,
    }
}

/// How many creatures hold a name now.
pub fn named_count(world: &World) -> usize {
    world
        .store
        .of_kind("creature")
        .filter(|e| name(world, e.id).is_some())
        .count()
}

/// What a want pays when names are few: one and a half times at two or fewer named,
/// scaling down to the plain figure at six or more.
pub fn scarcity(world: &World) -> f64 {
    1.0 + 0.5 * urgency(named_count(world))
}

fn schedule_confide(world: &mut World) -> Result<(), String> {
    let due = world
        .now()
        .plus(foxing_time::Duration::seconds(CONFIDE_EVERY_SECONDS));
    world
        .schedule_once(JOB_CONFIDE, due, json!({}), |_| true)
        .map(|_| ())
}

/// One pass: each named creature, with the urgency's chance, tells an unnamed
/// creature in its room a story it holds, and the listener keeps a memory of it worth
/// half the story, at least four, until it has a name of its own. The teller keeps
/// its story: a story told is not lost. Returns how many were told.
pub fn confide(world: &mut World) -> Result<usize, String> {
    let named: Vec<EntityId> = world
        .store
        .of_kind("creature")
        .filter(|e| name(world, e.id).is_some())
        .map(|e| e.id)
        .collect();
    let count = named.len();
    let chance = urgency(count);
    if chance <= 0.0 {
        return Ok(0);
    }
    let mut told = 0;
    for teller in named {
        if (world.roll(1000) as f64) >= chance * 1000.0 {
            continue;
        }
        let Some(room) = world.store.entity(teller).and_then(|e| e.parent) else {
            continue;
        };
        let others: Vec<EntityId> = super::combat::creatures_in(world, room)
            .into_iter()
            .map(|c| c.0)
            .filter(|&c| c != teller)
            .collect();
        // The unnamed only: the point is a new name, and two named creatures telling
        // each other stories every ten minutes would be a spring of memory for
        // whoever fells them. It stops when the listener has its name.
        let Some(listener) = others.iter().copied().find(|&c| name(world, c).is_none()) else {
            continue;
        };
        if confide_to(world, teller, listener, count)? {
            told += 1;
        }
    }
    Ok(told)
}

/// One telling: a named creature tells an unnamed one the story it holds best, and
/// the listener keeps half of it. `count` is how many named there are, for how it is
/// told. Whether anything was told.
pub fn confide_to(
    world: &mut World,
    teller: EntityId,
    listener: EntityId,
    count: usize,
) -> Result<bool, String> {
    let Some(room) = world.store.entity(teller).and_then(|e| e.parent) else {
        return Ok(false);
    };
    // The story it holds best.
    let Some(window) = window_of(world, teller) else {
        return Ok(false);
    };
    let now = world.now();
    let best = world
        .store
        .children(window)
        .filter(|e| e.kind == "chunk")
        .filter_map(|e| {
            let v = world
                .store
                .read_field(e.id, CHUNK, "value", now)
                .ok()?
                .as_f64()?;
            Some((e.id, v))
        })
        .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    let Some((chunk, value)) = best else {
        return Ok(false);
    };
    let story = plain_str(world, chunk, CHUNK, "source")
        .unwrap_or("something")
        .to_string();
    let teller_name = name(world, teller).unwrap_or_default();
    let teller_kind = plain_str(world, teller, CREATURE, "name")
        .unwrap_or("?")
        .to_string();
    let listener_kind = plain_str(world, listener, CREATURE, "name")
        .unwrap_or("?")
        .to_string();
    let listener_name = name(world, listener);
    let paid = (value / 2.0).clamp(4.0, 40.0).round();
    let to = ensure_window(world, listener).map_err(|e| e.to_string())?;
    let curves = super::Curves::from_env();
    let kept = super::memory::earn_chunk(
        world,
        "nobody",
        to,
        // Of the story itself, not of the telling of the telling: a chunk once
        // read "Pell's story of Ossian's story of the smell of rain".
        &format!(
            "{teller_name}'s story of {}",
            story.rsplit("'s story of ").next().unwrap_or(&story)
        ),
        paid,
        0.6,
        &curves,
    )
    .map_err(|e| e.to_string())?;
    // The listener has a mind now, kept by the teller: the sweep minds it, and
    // `look` shows what it holds.
    let mut kept_by = mind_field(world, listener, "kept")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    kept_by.push(
        json!({"by": teller_name, "with": format!("its story of {story}"), "creature": teller.0}),
    );
    let mut changes = BTreeMap::new();
    changes.insert("kept".into(), Field::Plain(Value::Array(kept_by)));
    set_mind(world, Actor::Driver, listener, changes).map_err(|e| e.to_string())?;
    let _ = world.note(
        Actor::Driver,
        CONFIDED,
        json!({"teller": teller.0, "teller_name": teller_name, "kind": teller_kind, "listener": listener.0, "listener_kind": listener_kind, "listener_name": listener_name, "room": room.0, "story": story, "chunk": kept.0, "paid": paid, "named": count, "chance": urgency(count)}),
    );
    let whom = match &listener_name {
        Some(n) => format!("{n} the {listener_kind}"),
        None => format!("the {listener_kind}"),
    };
    let how = match count {
        0..=2 => {
            "low and quick, the way a thing is told when there may be no one else to tell it to"
        }
        3..=4 => "low, as if there were not many left who could carry it",
        _ => "as if it had only just thought of it",
    };
    super::combat::narrate_room(
        world,
        teller,
        &format!("{teller_name} the {teller_kind} tells {whom} a story, {how}: {story}."),
    );
    check_tier(world, listener).map_err(|e| e.to_string())?;
    Ok(true)
}

/// A named creature walked out of a room the world has forgotten:
/// `{creature, name, kind, from, from_name, room}`.
pub const WALKED_OUT: &str = "disremembered.walked_out";
/// One chance in this many, each pass of the wander clock (ten minutes): about an
/// hour, on average, once its room has been forgotten a day.
const WALK_OUT_ONE_IN: u32 = 6;

/// R261 (David, 11-20: "eventually the creature will wander out"): a named creature
/// alone in a dug room that has been under a hundredth remembered for a day gets up
/// and walks to the Mudroom, and lives there. Its room, empty, is then unmade by
/// the Docent's round in its own time. (Nothing moved a named creature out before,
/// and a forgotten room with one in it stood on the wall at 0% for good.)
pub fn walk_out(world: &mut World) -> Result<usize, String> {
    let Some(mudroom) = super::rooms::room_by_key(world, super::rooms::MUDROOM) else {
        return Ok(0);
    };
    let leaving: Vec<(EntityId, EntityId)> = world
        .store
        .of_kind("room")
        .filter(|e| e.owner.is_some())
        .map(|e| e.id)
        .filter(|&r| {
            let hl = super::building::half_life_of(world, r)
                .map(|d| d.0 as f64)
                .unwrap_or(3_600_000.0)
                .max(60_000.0);
            super::building::memory(world, r)
                .is_some_and(|m| super::docent::under_for(m, hl, super::docent::FORGOTTEN_FOR_MS))
        })
        // Nobody standing in it: a visitor is the room being remembered.
        .filter(|&r| {
            !world
                .store
                .children(r)
                .any(|c| c.kind == "citizen" && super::presence::is_here(world, c.id))
        })
        .flat_map(|r| {
            world
                .store
                .children(r)
                .filter(|c| c.kind == "creature" && name(world, c.id).is_some())
                .map(|c| (c.id, r))
                .collect::<Vec<_>>()
        })
        .collect();
    let mut walked = 0;
    for (creature, from) in leaving {
        if super::combat::fought_by(world, creature).is_some() || world.roll(WALK_OUT_ONE_IN) != 0 {
            continue;
        }
        let from_name = plain_str(world, from, super::ROOM, "name")
            .unwrap_or("a room")
            .to_string();
        let kind = plain_str(world, creature, super::CREATURE, "name")
            .unwrap_or("?")
            .to_string();
        let who = display(world, creature);
        world
            .record(
                Actor::Driver,
                StoreEvent::EntityMoved {
                    id: creature,
                    parent: Some(mudroom),
                },
            )
            .map_err(|e| e.to_string())?;
        super::life::set_home(world, creature, mudroom)?;
        let _ = world.note(
            Actor::Driver,
            WALKED_OUT,
            json!({"creature": creature.0, "name": name(world, creature), "kind": kind, "from": from.0, "from_name": from_name, "room": mudroom.0}),
        );
        super::combat::narrate_room(
            world,
            creature,
            &format!("{who} comes in through a door that is hardly there any more, mud to the knee, out of {from_name}: nobody came, and it has stopped waiting. It lives here now."),
        );
        world.notice(format!(
            "**{who}** walked out of {from_name}, which nobody remembers, and lives in the Mudroom now."
        ));
        walked += 1;
    }
    Ok(walked)
}

pub fn register(world: &mut World) {
    world.on_tick(Box::new(sweep));
    world.on_job(
        JOB_WANDER,
        Box::new(|w: &mut World, _| {
            wander(w)?;
            walk_out(w)?;
            super::tending::round(w)?;
            // The Bindery folds a creature's scraps into a sheaf on the same clock.
            super::bindery::fold_sheaves(w, &super::Curves::from_env())?;
            // The Docent's round: what was left lying goes to the Threshold.
            super::docent::tidy(w)?;
            schedule_wander(w)
        }),
    );
    world.on_job(
        JOB_CONFIDE,
        Box::new(|w: &mut World, _| {
            confide(w)?;
            schedule_confide(w)
        }),
    );
}

/// Make sure the wandering and the confiding are scheduled; called at boot after
/// the jobs are replayed.
pub fn ensure_wander(world: &mut World) -> Result<(), String> {
    schedule_wander(world)?;
    schedule_confide(world)
}

/// "a wisp", "an engrosser": the article a kind takes.
pub fn an(kind: &str) -> String {
    let vowel = kind
        .chars()
        .next()
        .is_some_and(|c| "aeiou".contains(c.to_ascii_lowercase()));
    format!("{} {kind}", if vowel { "an" } else { "a" })
}

/// What an unnamed creature goes on doing when spoken to: it has no name to listen
/// with, and each kind has its own way of not listening. (The ragpicker's "goes on
/// sorting" was every kind's line once, clerks and tipstaff included.)
pub fn goes_on(kind: &str) -> &'static str {
    match kind {
        "wisp" => "goes on drifting",
        "hollow" => "stands where it stands",
        "revenant" => "goes on waiting",
        "inkling" => "goes on fluttering",
        "mothwing" => "works the branches",
        "ragpicker" => "goes on sorting",
        "drowned" => "sinks a little",
        "sitter" => "faces the wall",
        "hourhand" => "goes on turning",
        "keeper" => "goes on keeping",
        "lamprey" => "stays fastened to the shelf",
        "usher" => "waits at your elbow",
        "censor" => "goes on stamping",
        "cataloguer" => "turns a page",
        "engrosser" => "writes down that you spoke, and nothing of what you said",
        "tipstaff" => "keeps the rail",
        _ => "goes on with what it was doing",
    }
}

/// An unnamed creature as `look` lists it: its kind, with the word that tells it from
/// a twin only when a twin stands in the room with it.
pub fn as_listed(world: &World, creature: EntityId) -> String {
    let kind = super::plain_str(world, creature, super::CREATURE, "name")
        .unwrap_or("?")
        .to_string();
    let twins = world
        .store
        .entity(creature)
        .and_then(|e| e.parent)
        .map(|room| {
            world
                .store
                .children(room)
                .filter(|e| {
                    e.id != creature
                        && name(world, e.id).is_none()
                        && super::plain_str(world, e.id, super::CREATURE, "name")
                            == Some(kind.as_str())
                })
                .count()
        })
        .unwrap_or(0);
    if twins > 0 {
        tagged(world, creature)
    } else {
        kind
    }
}
