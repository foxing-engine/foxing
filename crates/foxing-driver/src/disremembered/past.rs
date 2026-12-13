//! A thing with a past.
//!
//! Anyone can craft a useful thing (tier 1: the recipes as they were). It takes
//! someone special to craft a thing with a past (tier 2): a recipe that asks a rare
//! material and a vivid memory, or luck, one build in forty. A thing of the third
//! tier is lightly sentient: it has a name dealt by the Namery, a past, and desires
//! it communicates by other means than speech (it pulls in the hand toward what it
//! wants; it goes still and warm when it has it). Tier 3 comes only by chance, one
//! build in forty of a tier-2 thing; the vocabulary says nothing of it.
//!
//! Every made thing keeps a record of its life (`past`): made of what and with which
//! memory, who remembered into it, whose hands it passed through and where, what it
//! did (a bite closed, a memory made vivid), what it was named, what it wanted and
//! got. `read <thing>` recites it. A thing of tier 2 or 3 also carries `past_text`,
//! a passage in the world's voice the Bindery writes from the record (`past_wanted`
//! marks one whose record has grown since it was last written; `GET /v0/bindery`
//! lists them, and `bind item-N "…"` applies the passage under the same mechanical
//! checks a binding gets).

use super::craft::{self, ITEM};
use super::{internal, plain_num, plain_str, Curves, ROOM};
use crate::world::World;
use foxing_log::Actor;
use foxing_registry::CommandError;
use foxing_store::{EntityId, Field};
use foxing_time::TimedValue;
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// One build in this many comes out a tier higher than its recipe.
pub const TIER_UP_ONE_IN: u32 = 40;
/// The record keeps this many entries; the oldest fold into a count.
pub const PAST_MAX: usize = 60;
/// What a tier-3 thing's thanks are worth, as a memory, when its desire is met.
pub const THANKS_XP: f64 = 20.0;
/// A tier-3 thing wants nothing for this long after a desire is met.
pub const DESIRE_REST_MS: i64 = 60 * 60 * 1000;
/// A tier-3 thing was carried to what it wanted: `{item, name, by, room}`. Public.
pub const SETTLED: &str = "disremembered.settled";
/// A thing came out of the bench a tier above its recipe: `{item, name, by, tier}`. Public.
pub const RAISED: &str = "disremembered.raised";

/// A thing's tier: 1 for a made thing with none recorded, 0 for a material.
pub fn tier(world: &World, item: EntityId) -> u8 {
    match plain_num(world, item, ITEM, "tier") {
        Some(t) => t as u8,
        None if plain_str(world, item, ITEM, "kind") == Some("made") => 1,
        None => 0,
    }
}

fn past_of(world: &World, item: EntityId) -> Vec<Value> {
    world
        .store
        .entity(item)
        .and_then(|e| e.components.get(ITEM))
        .and_then(|c| c.fields.get("past"))
        .and_then(|f| match f {
            Field::Plain(Value::Array(a)) => Some(a.clone()),
            _ => None,
        })
        .unwrap_or_default()
}

fn set(
    world: &mut World,
    actor: &str,
    item: EntityId,
    changes: BTreeMap<String, Field>,
) -> Result<(), CommandError> {
    craft::set_item_fields(world, Actor::Citizen(actor.to_string()), item, changes)
}

fn room_name(world: &World, room: Option<EntityId>) -> String {
    room.and_then(|r| plain_str(world, r, ROOM, "name"))
        .unwrap_or("nowhere")
        .to_string()
}

/// Append one entry to a thing's record. A notable one (anything past being carried
/// about) marks a tier-2 thing as wanting its passage written again.
pub fn push(
    world: &mut World,
    actor: &str,
    item: EntityId,
    mut event: Value,
) -> Result<(), CommandError> {
    if world.store.entity(item).map_or(true, |e| e.kind != "item") {
        return Ok(());
    }
    event["at"] = json!(world.now().0);
    let mut past = past_of(world, item);
    past.push(event.clone());
    let mut folded = plain_num(world, item, ITEM, "past_folded").unwrap_or(0.0) as u64;
    while past.len() > PAST_MAX {
        past.remove(0);
        folded += 1;
    }
    let mut changes = BTreeMap::new();
    changes.insert("past".into(), Field::Plain(Value::Array(past)));
    if folded > 0 {
        changes.insert("past_folded".into(), Field::Plain(json!(folded)));
    }
    let notable = !matches!(
        event["what"].as_str(),
        Some("carried") | Some("took") | Some("dropped")
    );
    if notable && tier(world, item) >= 2 {
        changes.insert("past_wanted".into(), Field::Plain(json!(true)));
    }
    set(world, actor, item, changes)
}

/// The record as prose: what happened to the thing, not a courier's log. Runs of
/// carrying fold into one sentence of rooms; a setting-down and a taking-up in the
/// same room by the same hand fold into "set down and taken up again"; feeds say
/// what the memory was and how vivid.
/// R75: the hour a thing's record begins (the Mintmark Hall stamps it).
pub fn first_at(world: &World, item: EntityId) -> Option<i64> {
    past_of(world, item).first().and_then(|v| v["at"].as_i64())
}

pub fn recital(world: &World, item: EntityId) -> String {
    let past = past_of(world, item);
    let folded = plain_num(world, item, ITEM, "past_folded").unwrap_or(0.0) as u64;
    let mut out: Vec<String> = Vec::new();
    if folded > 0 {
        out.push(format!(
            "Before what is written here, {folded} thing{} the record no longer holds.",
            if folded == 1 { "" } else { "s" }
        ));
    }
    let s = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_string();
    let list = |items: &[String]| match items.len() {
        0 => String::new(),
        1 => items[0].clone(),
        n => format!("{} and {}", items[..n - 1].join(", "), items[n - 1]),
    };
    let mut i = 0;
    while i < past.len() {
        let e = &past[i];
        let by = s(e, "by");
        let room = s(e, "room");
        match e["what"].as_str().unwrap_or("") {
            "made" => {
                let of = e["of"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_string)
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                let with = s(e, "with");
                let vivid = s(e, "vivid");
                out.push(format!(
                    "Made by {by} in {room}{}{}.",
                    if of.is_empty() {
                        String::new()
                    } else {
                        format!(" of {}", list(&of))
                    },
                    if with.is_empty() {
                        String::new()
                    } else {
                        format!(
                            ", with {} memory of {with}",
                            if vivid.is_empty() {
                                "the".to_string()
                            } else {
                                format!("a {vivid}")
                            }
                        )
                    }
                ));
            }
            "left" => out.push(format!(
                "Left by a {} that came apart in {room}.",
                s(e, "kind")
            )),
            "raised" => out.push(match e["tier"].as_u64() {
                Some(3) => format!(
                    "Something in the making took, and it woke: it is {}, and it wants things.",
                    s(e, "name")
                ),
                _ => "Something in the making took, and it came out with a past.".to_string(),
            }),
            "dropped" => {
                // Set down and taken up again by the same hand in the same room.
                if i + 1 < past.len()
                    && past[i + 1]["what"] == "took"
                    && s(&past[i + 1], "by") == by
                    && s(&past[i + 1], "room") == room
                {
                    i += 1;
                    out.push(format!("Set down and taken up again by {by} in {room}."));
                } else {
                    out.push(format!("Set down by {by} in {room}."));
                }
            }
            "took" => out.push(format!("Taken up by {by} in {room}.")),
            "found" => out.push(format!("Found by {by} in {room}, {}.", s(e, "how"))),
            "given" => out.push(format!("Given by {by} to {} in {room}.", s(e, "to"))),
            "traded" => out.push(format!(
                "Traded by {by} to {} for {} in {room}.",
                s(e, "to"),
                s(e, "for")
            )),
            "carried" => {
                let mut rooms = vec![room.clone()];
                while i + 1 < past.len()
                    && past[i + 1]["what"] == "carried"
                    && s(&past[i + 1], "by") == by
                {
                    i += 1;
                    rooms.push(s(&past[i], "room"));
                }
                out.push(format!("In {by}'s hands it saw {}.", list(&rooms)));
            }
            "kept" => {
                let with = s(e, "with");
                let vivid = s(e, "vivid");
                let worth = e["worth"].as_f64();
                out.push(match (vivid.is_empty(), worth) {
                    (false, Some(w)) => format!("It took from {by} {} ({vivid}, {w:.0}).", with),
                    _ => format!("It took from {by} {with}."),
                });
            }
            "did" => out.push(format!("{} for {by} in {room}.", s(e, "deed"))),
            "named" => out.push(format!("{by} named it {}.", s(e, "name"))),
            "described" => out.push(format!("{by} wrote on it.")),
            // R74: a want that was not a room is said as what it was.
            "settled" if !s(e, "got").is_empty() => {
                out.push(format!("It wanted {}, and {by} gave it that.", s(e, "got")))
            }
            "settled" => out.push(format!(
                "It wanted {}, and {by} carried it there.",
                s(e, "room")
            )),
            _ => {}
        }
        i += 1;
    }
    if out.is_empty() {
        "Nothing is recorded of it yet.".to_string()
    } else {
        out.join(" ")
    }
}

/// The record's facts for the Bindery: the hands in it and the rooms, so the checks
/// can hold the passage to them.
pub fn hands(world: &World, item: EntityId) -> Vec<String> {
    let mut h: Vec<String> = Vec::new();
    for e in past_of(world, item) {
        if let Some(by) = e["by"].as_str() {
            if !by.is_empty() && !h.iter().any(|x| x == by) {
                h.push(by.to_string());
            }
        }
    }
    h
}

/// Made: the first entry, and a roll for a tier above the recipe's.
#[allow(clippy::too_many_arguments)]
pub fn made(
    world: &mut World,
    curves: &Curves,
    actor: &str,
    item: EntityId,
    room: Option<EntityId>,
    of: &[String],
    with: Option<&str>,
    vividity: Option<f64>,
    recipe_tier: u8,
) -> Result<Option<String>, CommandError> {
    let vivid = vividity.map(|v| {
        if v >= 0.6 {
            "vivid"
        } else if v >= 0.3 {
            "plain"
        } else {
            "faint"
        }
    });
    push(
        world,
        actor,
        item,
        json!({"what": "made", "by": actor, "room": room_name(world, room), "of": of, "with": with, "vivid": vivid}),
    )?;
    let mut t = recipe_tier.max(1);
    if t < 3 && world.roll(TIER_UP_ONE_IN) == 0 {
        t += 1;
    }
    if t >= 2 {
        let line = raise(world, curves, actor, item, t)?;
        return Ok(Some(line));
    }
    Ok(None)
}

/// Raise a thing to a tier: 2 fades on the palace curve at full vividity (three
/// times slower) and wants its passage written; 3 takes a name from the Namery and
/// its first desire. The line that says so.
pub fn raise(
    world: &mut World,
    curves: &Curves,
    actor: &str,
    item: EntityId,
    to: u8,
) -> Result<String, CommandError> {
    let now = world.now();
    let mut changes = BTreeMap::new();
    changes.insert("tier".into(), Field::Plain(json!(to)));
    changes.insert(
        "memory".into(),
        Field::Timed(TimedValue::new(1.0, now, curves.palace(1.0))),
    );
    changes.insert("past_wanted".into(), Field::Plain(json!(true)));
    let kind = plain_str(world, item, ITEM, "name")
        .unwrap_or("a thing")
        .to_string();
    let mut name: Option<String> = None;
    if to >= 3 {
        let kind_word = kind
            .trim_start_matches("a ")
            .trim_start_matches("an ")
            .to_string();
        let keepers = [actor.to_string()];
        name = super::namery::draw_for(world, item, &kind_word, &keepers)?;
        // The pool empty, the Namery mints one from the thing's own name.
        if name.is_none() {
            let taken = super::namery::taken(world);
            let last = kind_word
                .split_whitespace()
                .last()
                .unwrap_or("thing")
                .to_string();
            let n = super::namery::mint(world, &last, &taken);
            super::namery::record_dealt(world, item, &kind_word, &keepers, &n, "minted")?;
            name = Some(n);
        }
        if let Some(n) = &name {
            changes.insert("given_name".into(), Field::Plain(json!(n)));
        }
    }
    set(world, actor, item, changes)?;
    push(
        world,
        actor,
        item,
        json!({"what": "raised", "by": actor, "tier": to, "name": name}),
    )?;
    if to >= 3 {
        new_desire(world, actor, item)?;
    }
    let _ = world.note(
        Actor::Citizen(actor.to_string()),
        RAISED,
        json!({"item": item.0, "name": craft::display(world, item), "by": actor, "tier": to}),
    );
    Ok(match (to, &name) {
        (3, Some(n)) => format!(" Something in the making took: {kind} came out awake. It is {n}; it has a past, and it will want things, and say so in its own way."),
        (3, None) => format!(" Something in the making took: {kind} came out awake, and the Namery had no name left for it. It has a past, and it will want things."),
        // 11-17: a plain bandage raised at the bench bound a blow for twenty, as a
        // surgeon's does, and nothing had said it would.
        _ => " Something in the making took: it came out with a past, which `read` will tell as it grows. That makes it a thing of the second tier, and what a second-tier thing of its kind does in a fight (`recipes`), it does.".to_string(),
    })
}

/// The pilots: three awake things the world set down near the Threshold, so the
/// third tier is met before anyone's fortieth build. Found, not made; the Docent
/// is written as the hand that found them. Placed once; re-running places only
/// what is missing (a pilot carried off or faded is not replaced).
pub const PILOTS: &[(&str, &str, &str)] = &[
    (
        "lantern-row",
        "night-lantern",
        "found lit on an iron hook no lantern of the row hangs from, burning without oil",
    ),
    (
        "ossuary",
        "warden-charm",
        "found in a niche among the bones, the dust around it undisturbed",
    ),
    (
        "fogbank",
        "jar",
        "found standing upright in the fog with the fog inside it moving against the wind",
    ),
];

pub fn ensure_pilots(world: &mut World, curves: &Curves) -> Result<(), String> {
    let placed = world.store.of_kind("item").any(|e| item_pilot(world, e.id));
    if placed {
        return Ok(());
    }
    for (room_key, recipe, found) in PILOTS {
        let Some(room) = super::rooms::room_by_key(world, room_key) else {
            continue;
        };
        let Some(r) = craft::RECIPES.iter().find(|r| r.key == *recipe) else {
            continue;
        };
        let item = craft::make(
            world,
            curves,
            Actor::Driver,
            None,
            room,
            r.name,
            "made",
            r.key,
            None,
            &[],
            r.uses,
            false,
        )
        .map_err(|e| e.to_string())?;
        let mut changes = BTreeMap::new();
        changes.insert("pilot".into(), Field::Plain(json!(true)));
        set(world, "the Docent", item, changes).map_err(|e| e.to_string())?;
        push(
            world,
            "the Docent",
            item,
            json!({"what": "found", "by": "the Docent", "room": room_name(world, Some(room)), "how": found}),
        )
        .map_err(|e| e.to_string())?;
        raise(world, curves, "the Docent", item, 3).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn item_pilot(world: &World, item: EntityId) -> bool {
    world
        .store
        .entity(item)
        .and_then(|e| e.components.get(ITEM))
        .and_then(|c| c.fields.get("pilot"))
        .is_some_and(|f| matches!(f, Field::Plain(Value::Bool(true))))
}

/// R74: what a want that is not a room is called.
pub const HAND_WANT: &str = "a hand it has not been in";
pub const STORY_WANT: &str = "a story told near it";

/// R74: a want that is not a room: `("hand" | "story", what it is called)`.
pub fn other_want(world: &World, item: EntityId) -> Option<(String, String)> {
    world
        .store
        .entity(item)
        .and_then(|e| e.components.get(ITEM))
        .and_then(|c| c.fields.get("desire"))
        .and_then(|f| match f {
            Field::Plain(v) if v["room"].is_null() => Some((
                v["kind"].as_str()?.to_string(),
                v["name"].as_str()?.to_string(),
            )),
            _ => None,
        })
}

/// R74: a want that was not a room is met: the thing is still, its carrier is
/// thanked, and it rests. The line to say.
fn settle_other(
    world: &mut World,
    curves: &Curves,
    actor: &str,
    item: EntityId,
    how: &str,
) -> Result<Option<String>, CommandError> {
    let Some(f) = super::find_citizen(world, actor) else {
        return Ok(None);
    };
    let called = craft::display(world, item);
    push(
        world,
        actor,
        item,
        json!({"what": "settled", "by": actor, "got": how}),
    )?;
    let thanks_xp = super::memory::sized(world, actor, THANKS_XP, true);
    let chunk = super::memory::earn_chunk(
        world,
        actor,
        f.window,
        &format!("{called}'s thanks"),
        thanks_xp,
        0.8,
        curves,
    )?;
    let mut changes = BTreeMap::new();
    changes.insert("desire".into(), Field::Plain(Value::Null));
    changes.insert("desire_met_at".into(), Field::Plain(json!(world.now().0)));
    set(world, actor, item, changes)?;
    let _ = world.note(
        Actor::Citizen(actor.to_string()),
        SETTLED,
        json!({"item": item.0, "name": called, "by": actor, "how": how}),
    );
    Ok(Some(format!(
        "{called} goes still, and warm: {how} is what it wanted. You remember its thanks: chunk-{} worth {thanks_xp:.0} XP.",
        chunk.0
    )))
}

/// R74: a thing changed hands. If it wanted a hand it had not been in and `to` is
/// one, the giver is thanked. Call before the gift is written into its past.
pub fn handed(
    world: &mut World,
    curves: &Curves,
    giver: &str,
    item: EntityId,
    to: &str,
) -> Result<Option<String>, CommandError> {
    if tier(world, item) < 3
        || other_want(world, item).map_or(true, |(k, _)| k != "hand")
        || hands(world, item).iter().any(|h| h == to)
    {
        return Ok(None);
    }
    settle_other(world, curves, giver, item, &format!("{to}'s hand"))
}

/// R74: `actor` told a story that was heard. Each thing they carry that wanted a
/// story told near it is met; the lines are said to the teller.
pub fn story_near(world: &mut World, curves: &Curves, actor: &str) -> Result<(), CommandError> {
    let Some(f) = super::find_citizen(world, actor) else {
        return Ok(());
    };
    for item in carried(world, f.citizen) {
        if tier(world, item) >= 3 && other_want(world, item).is_some_and(|(k, _)| k == "story") {
            if let Some(line) = settle_other(world, curves, actor, item, "a story told near it")? {
                super::combat::narrate(world, actor, line);
            }
        }
    }
    Ok(())
}

/// A tier-3 thing's desire: a room of the world's own it has never been in.
fn new_desire(world: &mut World, actor: &str, item: EntityId) -> Result<(), CommandError> {
    let seen: Vec<String> = past_of(world, item)
        .iter()
        .filter_map(|e| e["room"].as_str().map(str::to_string))
        .collect();
    let rooms: Vec<(EntityId, String)> = world
        .store
        .of_kind("room")
        .filter(|e| e.owner.is_none())
        // C13: not the carriage, which no door leads to (a thing that wanted it
        // pulled toward nothing).
        .filter(|e| plain_str(world, e.id, ROOM, "key") != Some(super::branch::CARRIAGE))
        // R297: nor the Road and the Lees, which have no door most days, nor the
        // Drowned Wing, which the tide covers and the starfish bars: its pull led
        // to a door that would not open.
        .filter(|e| {
            plain_str(world, e.id, ROOM, "key").map_or(true, |k| {
                k != super::kept::ROAD
                    && k != super::almanac::LEES_ROOM
                    && !k.starts_with("wing-")
                    && k != super::letterform::HELLBOX
            })
        })
        .filter_map(|e| plain_str(world, e.id, ROOM, "name").map(|n| (e.id, n.to_string())))
        .filter(|(_, n)| !seen.contains(n))
        .collect();
    // R74: not every want is a room. One time in five it is a hand it has not been
    // in; one in five a story told near it; one in ten the room it was made in, once
    // it has been carried well away from it.
    let now = world.now().0;
    let roll = world.roll(10);
    let made_in = past_of(world, item)
        .iter()
        .find(|e| e["what"] == "made")
        .and_then(|e| e["room"].as_str().map(str::to_string));
    let here = world
        .store
        .entity(item)
        .and_then(|e| e.parent)
        .and_then(|s| world.store.entity(s))
        .and_then(|s| s.parent)
        .and_then(|c| super::rooms::room_of(world, c));
    let back = made_in.and_then(|n| {
        world
            .store
            .of_kind("room")
            .find(|e| plain_str(world, e.id, ROOM, "name") == Some(n.as_str()))
            .map(|e| (e.id, n))
    });
    // Its first want is always a room: what a thing wants is learned by walking it
    // somewhere once, and the other wants come after.
    let first = !past_of(world, item).iter().any(|e| e["what"] == "settled");
    let roll = if first { 9 } else { roll };
    let want = match (roll, back) {
        (0 | 1, _) => json!({"kind": "hand", "name": HAND_WANT, "since": now}),
        (2 | 3, _) => json!({"kind": "story", "name": STORY_WANT, "since": now}),
        (4, Some((room, name))) if Some(room) != here && seen.len() >= 4 => {
            json!({"kind": "back", "room": room.0, "name": name, "since": now})
        }
        _ => {
            if rooms.is_empty() {
                return Ok(());
            }
            let (room, name) = rooms[world.roll(rooms.len() as u32) as usize].clone();
            json!({"room": room.0, "name": name, "since": now})
        }
    };
    let mut changes = BTreeMap::new();
    changes.insert("desire".into(), Field::Plain(want));
    changes.insert("desire_met_at".into(), Field::Plain(Value::Null));
    set(world, actor, item, changes)
}

/// Every awake thing in the world with where it is and what it wants, for `wants`
/// (R28): `{item, name, room, room_name, carried_by, wants, wants_name, settled}`.
pub fn awake_things(world: &World) -> Vec<serde_json::Value> {
    world
        .store
        .of_kind("item")
        .filter(|e| tier(world, e.id) >= 3)
        .map(|e| {
            // Lying in a room, or in a satchel under a citizen.
            let (room, carried_by) = match e.parent.and_then(|p| world.store.entity(p)) {
                Some(p) if p.kind == "room" => (Some(p.id), None),
                Some(p) if p.kind == "satchel" => (
                    p.parent.and_then(|c| super::rooms::room_of(world, c)),
                    p.parent
                        .and_then(|c| world.store.entity(c))
                        .and_then(|c| c.owner.clone()),
                ),
                _ => (None, None),
            };
            let want = desire(world, e.id);
            serde_json::json!({
                "item": e.id.0,
                "name": craft::display(world, e.id),
                "room": room.map(|r| r.0),
                "room_name": room.and_then(|r| plain_str(world, r, super::ROOM, "name")),
                "carried_by": carried_by,
                "wants": want.as_ref().map(|(r, _)| r.0),
                "wants_name": want.as_ref().map(|(_, n)| n.clone()).or_else(|| other_want(world, e.id).map(|(_, n)| n)),
                "settled": other_want(world, e.id).is_none() && (want.is_none() || want.as_ref().is_some_and(|(r, _)| Some(*r) == room)),
            })
        })
        .collect()
}

fn desire(world: &World, item: EntityId) -> Option<(EntityId, String)> {
    world
        .store
        .entity(item)
        .and_then(|e| e.components.get(ITEM))
        .and_then(|c| c.fields.get("desire"))
        .and_then(|f| match f {
            Field::Plain(v) if v.is_object() => Some((
                EntityId(v["room"].as_u64()?),
                v["name"].as_str()?.to_string(),
            )),
            _ => None,
        })
}

fn satchel_of(world: &World, citizen: EntityId) -> Option<EntityId> {
    world
        .store
        .children(citizen)
        .find(|e| e.kind == "satchel")
        .map(|e| e.id)
}

fn carried(world: &World, citizen: EntityId) -> Vec<EntityId> {
    satchel_of(world, citizen)
        .map(|s| {
            world
                .store
                .children(s)
                .filter(|e| e.kind == "item")
                .map(|e| e.id)
                .collect()
        })
        .unwrap_or_default()
}

/// After a step: each carried thing of tier 1 or more records a room it has not been
/// in; a tier-3 thing carried to what it wanted settles, thanks its carrier with a
/// memory, and rests before wanting again. The lines to say, if any.
pub fn after_travel(
    world: &mut World,
    curves: &Curves,
    actor: &str,
    citizen: EntityId,
    window: EntityId,
    room: EntityId,
) -> Result<Vec<String>, CommandError> {
    let here = room_name(world, Some(room));
    let mut lines = Vec::new();
    for item in carried(world, citizen) {
        if tier(world, item) < 1 {
            continue;
        }
        let been = past_of(world, item)
            .iter()
            .any(|e| e["room"].as_str() == Some(here.as_str()));
        if !been {
            push(
                world,
                actor,
                item,
                json!({"what": "carried", "by": actor, "room": here}),
            )?;
        }
        if tier(world, item) >= 3 {
            let called = craft::display(world, item);
            match desire(world, item) {
                Some((want, name)) if want == room => {
                    push(
                        world,
                        actor,
                        item,
                        json!({"what": "settled", "by": actor, "room": name}),
                    )?;
                    let thanks_xp = super::memory::sized(world, actor, THANKS_XP, true);
                    let chunk = super::memory::earn_chunk(
                        world,
                        actor,
                        window,
                        &format!("{called}'s thanks"),
                        thanks_xp,
                        0.8,
                        curves,
                    )?;
                    let mut changes = BTreeMap::new();
                    changes.insert("desire".into(), Field::Plain(Value::Null));
                    changes.insert("desire_met_at".into(), Field::Plain(json!(world.now().0)));
                    set(world, actor, item, changes)?;
                    let _ = world.note(
                        Actor::Citizen(actor.to_string()),
                        SETTLED,
                        json!({"item": item.0, "name": called, "by": actor, "room": room.0}),
                    );
                    world.notice(format!(
                        "**{called}** was carried to {here} by **{actor}**, and went still."
                    ));
                    lines.push(format!(
                        "{called} goes still in your hand, and warm: this is what it wanted. You remember its thanks: chunk-{} worth {thanks_xp:.0} XP.",
                        chunk.0
                    ));
                }
                None if other_want(world, item).is_some() => {}
                None => {
                    let met = plain_num(world, item, ITEM, "desire_met_at").unwrap_or(0.0) as i64;
                    if world.now().0 - met >= DESIRE_REST_MS {
                        new_desire(world, actor, item)?;
                    }
                }
                _ => {}
            }
        }
    }
    Ok(lines)
}

/// What a carried tier-3 thing says without words: a pull toward what it wants, by
/// the first step of the way; said with `look` and on arrival.
pub fn stirrings(world: &World, citizen: EntityId) -> Vec<String> {
    let Some(here) = super::rooms::room_of(world, citizen) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in carried(world, citizen) {
        if tier(world, item) < 3 {
            continue;
        }
        let called = craft::display(world, item);
        match desire(world, item) {
            Some((want, _)) if want == here => {}
            Some((want, _)) => match super::errand::route(world, here, want) {
                Some(p) if !p.is_empty() => {
                    out.push(format!("{called} pulls {} in your hand.", p[0]))
                }
                _ => out.push(format!(
                    "{called} turns in your hand and settles on nothing you can see from here."
                )),
            },
            None => match other_want(world, item) {
                Some((k, _)) if k == "hand" => out.push(format!(
                    "{called} is restless in your hand, and turns toward whoever else is near: it wants a hand it has not been in (`give` it to a name that has never held it)."
                )),
                Some(_) => out.push(format!(
                    "{called} leans toward your mouth when you speak: it wants a story told near it (`story` a named creature while you carry it)."
                )),
                None => out.push(format!("{called} lies quiet in your hand.")),
            },
        }
    }
    out
}

/// A thing's passage and record, for `read`: the passage first when the Bindery has
/// written one, then the record.
pub fn read(world: &World, item: EntityId) -> Option<String> {
    if tier(world, item) < 1 && past_of(world, item).is_empty() {
        return None;
    }
    let text = plain_str(world, item, ITEM, "past_text")
        .unwrap_or("")
        .to_string();
    let rec = recital(world, item);
    let t = tier(world, item);
    let head = match t {
        3 => "Awake, with a name of its own.",
        2 => "A thing with a past.",
        _ => "",
    };
    Some(match (text.is_empty(), head.is_empty()) {
        (true, true) => rec,
        (true, false) => format!("{head} {rec}"),
        (false, _) => format!("{head} {text} The record: {rec}"),
    })
}

/// What the Bindery is handed for a thing wanting its passage: the record as the
/// source text, the hands, the name and kind.
pub fn candidate(world: &World, item: EntityId) -> Option<Value> {
    let wanted = world
        .store
        .entity(item)
        .and_then(|e| e.components.get(ITEM))
        .and_then(|c| c.fields.get("past_wanted"))
        .is_some_and(|f| matches!(f, Field::Plain(Value::Bool(true))));
    if tier(world, item) < 2 || !wanted {
        return None;
    }
    let text = recital(world, item);
    let e = world.store.entity(item)?;
    Some(json!({
        "kind": "past",
        "target": format!("item-{}", item.0),
        "id": item.0,
        "name": craft::display(world, item),
        "of": plain_str(world, item, ITEM, "name"),
        "maker": plain_str(world, item, ITEM, "made_by"),
        "tier": tier(world, item),
        "room": e.parent.and_then(|r| plain_str(world, r, ROOM, "name")),
        "text": text,
        "chars": text.chars().count(),
        "hands": hands(world, item),
        "written": plain_str(world, item, ITEM, "past_text").map(|t| t.chars().count()).unwrap_or(0),
    }))
}

/// The Bindery's passage, applied: `past_text` set, the want cleared.
pub fn inscribe(
    world: &mut World,
    actor: &str,
    item: EntityId,
    text: &str,
    model: &str,
) -> Result<(), CommandError> {
    let mut changes = BTreeMap::new();
    changes.insert("past_text".into(), Field::Plain(json!(text)));
    changes.insert("past_wanted".into(), Field::Plain(json!(false)));
    changes.insert(
        "past_written".into(),
        Field::Plain(json!({"at": world.now().0, "by": actor, "model": model})),
    );
    set(world, actor, item, changes).map_err(|e| internal(e.to_string()))
}
