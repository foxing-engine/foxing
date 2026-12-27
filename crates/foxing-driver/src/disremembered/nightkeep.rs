//! D133 b (David, 12-09): a night's keep.
//!
//! `waiting` says what a day does to a level, and it is true: "Your level is 312;
//! left alone it will be about 1 at this hour tomorrow." Three testers of four gave
//! that as why they would not come back. The fade is the game; what was missing was
//! anything of a visit that is there the next day without having been told to be.
//!
//! When a kept name goes quiet, the best memory it earned in that visit is put by
//! for it, unasked: it goes on the shelf's slow curve while the name is away, and
//! comes down again into its window with the name's first word back, which is told
//! "you kept this" and what it would have been worth left out. Only what was earned
//! in the visit: a name that looks in for a breath each day keeps nothing by it.
//! What a name shelves for itself is its own affair, as before.

use foxing_log::Actor;
use foxing_store::{EntityId, StoreEvent};
use serde_json::json;

use super::{plain_num, Curves, CHUNK, CITIZEN};
use crate::World;

/// A memory worth less than this is not worth the telling.
pub const LEAST: f64 = 3.0;
const DAY_MS: i64 = 86_400_000;

/// What `v` of this vividity is worth after `ms` on the shelf: the palace's curve,
/// which is the base hour's five times, stretched by vividity, whatever the
/// Clocktower has done to a window's pace.
pub fn on_shelf(v: f64, vividity: f64, ms: i64) -> f64 {
    let scale = Curves::from_env().active_half_life.0 as f64 * 5.0 * Curves::stretch(vividity);
    v / (1.0 + ms.max(0) as f64 / scale.max(1.0))
}

/// What `v` halving every `half_ms` is worth after `ms` left out in a window.
pub fn left_out(v: f64, half_ms: i64, ms: i64) -> f64 {
    v * 0.5f64.powf(ms.max(0) as f64 / (half_ms.max(1) as f64))
}

/// A memory was earned into this name's window: the first of a visit is marked, so
/// the keep knows which memories are the visit's (their ids only rise).
pub fn earned(world: &mut World, actor: &str, citizen: EntityId, chunk: EntityId) {
    let session = plain_num(world, citizen, CITIZEN, "session_at").unwrap_or(0.0) as i64;
    let visit = super::tutorial::note(world, actor, "visit");
    if visit["at"].as_i64() == Some(session) && visit["first"].is_u64() {
        return;
    }
    super::tutorial::set_note(
        world,
        actor,
        "visit",
        json!({"at": session, "first": chunk.0}),
    );
}

/// The best memory of this visit still in the window: the one the keep would take.
pub fn best(world: &World, actor: &str) -> Option<(EntityId, f64)> {
    let f = super::find_citizen(world, actor)?;
    if super::is_passing(world, f.citizen) {
        return None;
    }
    let session = plain_num(world, f.citizen, CITIZEN, "session_at").unwrap_or(0.0) as i64;
    let visit = super::tutorial::note(world, actor, "visit");
    if visit["at"].as_i64() != Some(session) {
        return None;
    }
    let first = visit["first"].as_u64()?;
    let now = world.now();
    world
        .store
        .children(f.window)
        .filter(|e| e.kind == "chunk" && e.id.0 >= first)
        .filter_map(|e| {
            let v = world
                .store
                .read_field(e.id, CHUNK, "value", now)
                .ok()?
                .as_f64()?;
            Some((e.id, v))
        })
        .filter(|(_, v)| *v >= LEAST)
        .max_by(|a, b| a.1.total_cmp(&b.1))
}

/// A kept name has gone quiet: its best of the visit is put by.
pub fn put_by(world: &mut World, actor: &str) -> Result<(), String> {
    if super::on_pto(world, actor) || !super::tutorial::note(world, actor, "keep").is_null() {
        return Ok(());
    }
    let Some(f) = super::find_citizen(world, actor) else {
        return Ok(());
    };
    let Some((id, v)) = best(world, actor) else {
        return Ok(());
    };
    let vividity = plain_num(world, id, CHUNK, "vividity").unwrap_or(0.0);
    let half = super::memory::halving_ms(world, id).unwrap_or(0);
    // What is left of its slow first hour, to give back with it.
    let slow = super::memory::fresh(world, id).map(|f| f.0);
    let who = Actor::Citizen(actor.to_string());
    let curves = Curves::from_env();
    world
        .record(
            who.clone(),
            StoreEvent::FieldRecurved {
                id,
                component: CHUNK.into(),
                field: "value".into(),
                curve: curves.palace(vividity),
            },
        )
        .map_err(|e| e.to_string())?;
    world
        .record(
            who.clone(),
            StoreEvent::FieldSet {
                id,
                component: CHUNK.into(),
                field: "tier".into(),
                value: json!("palace"),
            },
        )
        .map_err(|e| e.to_string())?;
    world
        .record(
            who,
            StoreEvent::EntityMoved {
                id,
                parent: Some(f.palace),
            },
        )
        .map_err(|e| e.to_string())?;
    super::vellum::hold(world, id);
    super::tutorial::set_note(
        world,
        actor,
        "keep",
        json!({"chunk": id.0, "v": v, "at": world.now().0, "half": half, "slow_until": slow}),
    );
    Ok(())
}

/// The name is back: what was put by comes down into its window, and is said.
pub fn back(world: &mut World, actor: &str) -> Option<String> {
    let keep = super::tutorial::note(world, actor, "keep");
    if keep.is_null() {
        return None;
    }
    super::tutorial::set_note(world, actor, "keep", serde_json::Value::Null);
    let f = super::find_citizen(world, actor)?;
    let id = EntityId(keep["chunk"].as_u64()?);
    super::tutorial::set_note(world, actor, "kept_was", json!(id.0));
    // Still on the shelf, where it was put (it may have been taken down, given or
    // lost to a fall's share since).
    if world.store.entity(id).and_then(|e| e.parent) != Some(f.palace) {
        return None;
    }
    let now = world.now();
    let v = world
        .store
        .read_field(id, CHUNK, "value", now)
        .ok()?
        .as_f64()?;
    let vividity = plain_num(world, id, CHUNK, "vividity").unwrap_or(0.0);
    let who = Actor::Citizen(actor.to_string());
    // (Watch 176, a keyboard in three sittings: "lavender alone had lost '(slower for
    // 54m)'": what was put by inside its slow first hour comes down still inside it.)
    let slow = keep["slow_until"]
        .as_i64()
        .zip(keep["half"].as_i64())
        .filter(|(until, half)| *until > now.0 && *half > 0);
    let curve = match slow {
        Some((_, half)) => foxing_time::Curve::Exponential {
            half_life: foxing_time::Duration(half * 2),
        },
        // D198 b (David, 12-26): what was put by comes down exactly as it went up.
        None => match keep["half"].as_i64().filter(|h| *h > 0) {
            Some(half) => foxing_time::Curve::Exponential {
                half_life: foxing_time::Duration(half),
            },
            None => super::memory::fade_curve(world, actor, vividity, &Curves::from_env()),
        },
    };
    world
        .record(
            who.clone(),
            StoreEvent::FieldRecurved {
                id,
                component: CHUNK.into(),
                field: "value".into(),
                curve,
            },
        )
        .ok()?;
    super::vellum::hold(world, id);
    world
        .record(
            who.clone(),
            StoreEvent::FieldSet {
                id,
                component: CHUNK.into(),
                field: "tier".into(),
                value: json!("active"),
            },
        )
        .ok()?;
    if let Some((until, half)) = slow {
        for (field, value) in [("slow_until", json!(until)), ("half_ms", json!(half))] {
            world
                .record(
                    who.clone(),
                    StoreEvent::FieldSet {
                        id,
                        component: CHUNK.into(),
                        field: field.into(),
                        value,
                    },
                )
                .ok()?;
        }
    }
    world
        .record(
            who,
            StoreEvent::EntityMoved {
                id,
                parent: Some(f.window),
            },
        )
        .ok()?;
    let was = keep["v"].as_f64().unwrap_or(v);
    let away = now.0 - keep["at"].as_i64().unwrap_or(now.0);
    let out = left_out(was, keep["half"].as_i64().unwrap_or(0), away);
    let word = super::called::chunk_word(world, id);
    // (Back within minutes the shelf has saved nothing to speak of, and the line
    // does not pretend it has.)
    Some(if v - out >= 1.0 {
        format!(
            "You kept this: {word}, worth {v:.0}. It was the best memory of your last visit, {was:.0} when you went quiet, and was stored on your shelf for you, unasked: left out it would be worth about {out:.0} now. It is back among your memories and counts."
        )
    } else {
        format!(
            "You kept this: {word}, worth {v:.0}, the best memory of your last visit: it was stored on your shelf while you were away, and is back among your memories."
        )
    })
}

/// Whether the memory the keep would put by is the one it put by before, in this
/// same visit. (Watch 69, a phone back after a quarter hour: "waiting says 'when you
/// go quiet, velvet… is put by', after it was already put by and returned".)
pub fn again(world: &World, actor: &str) -> bool {
    best(world, actor).is_some_and(|(id, _)| {
        super::tutorial::note(world, actor, "kept_was").as_u64() == Some(id.0)
    })
}

/// What was put by as the name went, while it is still on the shelf: the memory's
/// word, what it is worth now, what of it is here at this hour tomorrow, and what
/// would be left of it had it stayed out. (Watch 69, the gate: "`leave` said only
/// 'On your shelf: 35 now, about 9 then' and does not name the memory".)
pub fn put_by_now(world: &World, actor: &str) -> Option<(String, f64, f64, f64)> {
    let keep = super::tutorial::note(world, actor, "keep");
    let id = EntityId(keep["chunk"].as_u64()?);
    let f = super::find_citizen(world, actor)?;
    if world.store.entity(id)?.parent != Some(f.palace) {
        return None;
    }
    let v = world
        .store
        .read_field(id, CHUNK, "value", world.now())
        .ok()?
        .as_f64()?;
    let vividity = plain_num(world, id, CHUNK, "vividity").unwrap_or(0.0);
    let half = keep["half"].as_i64().unwrap_or(0);
    Some((
        super::called::chunk_word(world, id),
        v,
        on_shelf(v, vividity, DAY_MS),
        left_out(v, half, DAY_MS),
    ))
}

/// What the keep would do tonight, for `waiting` and the farewell: the memory's
/// word, what it is worth now, what of it is here at this hour tomorrow put by, and
/// what would be left out.
pub fn forecast(world: &World, actor: &str) -> Option<(String, f64, f64, f64)> {
    let (id, v) = best(world, actor)?;
    let vividity = plain_num(world, id, CHUNK, "vividity").unwrap_or(0.0);
    Some((
        super::called::chunk_word(world, id),
        v,
        on_shelf(v, vividity, DAY_MS),
        super::memory::worth_in(world, id, DAY_MS),
    ))
}
