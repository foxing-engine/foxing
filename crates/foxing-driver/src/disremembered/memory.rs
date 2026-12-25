//! Chunks, the active window, the Memory Palace, and PTO.

use super::{internal, me, plain_num, Curves, CHUNK};
use crate::world::World;
use foxing_log::Actor;
use foxing_registry::{
    ActorKind, Args, CallContext, CommandError, CommandSpec, Outcome, ParamType,
};
use foxing_store::{EntityId, Field, StoreEvent};
use foxing_time::TimedValue;
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Create a chunk in a window at `size`, fading on the active curve for its vividity.
pub fn earn_chunk(
    world: &mut World,
    actor: &str,
    window: EntityId,
    source: &str,
    size: f64,
    vividity: f64,
    curves: &Curves,
) -> Result<EntityId, CommandError> {
    let id = world.store.allocate_id();
    let me = Actor::Citizen(actor.to_string());
    world
        .record(
            me.clone(),
            StoreEvent::EntityCreated {
                id,
                kind: "chunk".into(),
                owner: Some(actor.into()),
                parent: Some(window),
                scopes: vec![],
            },
        )
        .map_err(internal)?;
    let now = world.now();
    // New memory fades at the world's rate: the Clocktower's one lever on time. A
    // hoard's fades faster still, by the Conclave's statute, on the hoard alone.
    // C5: and slower in a season that keeps (the First Pages, the Long Night).
    let curve = fade_curve(world, actor, vividity, curves);
    // D135 b (David, 12-09): "a memory fades at half speed for its first hour".
    // Watch 69: "178 to 159 in 15 minutes… I was not reset, but I was shrunk". In
    // the window of the name that earned it, it halves in twice its time until the
    // hour is up, and the sweep then gives it the curve it would have had.
    let mine = super::find_citizen(world, actor).is_some_and(|f| f.window == window);
    let (curve, slow) = match curve {
        foxing_time::Curve::Exponential { half_life } if mine && curves.slow_first.0 > 0 => (
            foxing_time::Curve::Exponential {
                half_life: foxing_time::Duration(half_life.0 * 2),
            },
            Some(half_life.0),
        ),
        c => (c, None),
    };
    let mut fields = BTreeMap::new();
    if let Some(half) = slow {
        fields.insert(
            "slow_until".into(),
            Field::Plain(json!(now.0 + curves.slow_first.0)),
        );
        fields.insert("half_ms".into(), Field::Plain(json!(half)));
    }
    fields.insert(
        "value".into(),
        Field::Timed(TimedValue::new(size, now, curve)),
    );
    fields.insert("size".into(), Field::Plain(json!(size)));
    fields.insert("vividity".into(), Field::Plain(json!(vividity)));
    fields.insert("source".into(), Field::Plain(json!(source)));
    fields.insert("tier".into(), Field::Plain(json!("active")));
    // A passing name's earnings are marked at the minting, and the mark goes with
    // the chunk wherever it is given: a kept name cannot launder a ring of fresh
    // names' stories through its own allowance.
    if super::find_citizen(world, actor)
        .map(|f| super::is_passing(world, f.citizen))
        .unwrap_or(false)
    {
        fields.insert("provenance".into(), Field::Plain(json!("passing")));
    }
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
    // The world's leave ends at level 100: said with the memory that crossed it, not
    // a message later (Gnash walked into the Shallows in between, 11-18).
    if let Some(f) = super::find_citizen(world, actor) {
        if f.window == window {
            super::combat::leave_by_level(world, actor, f.citizen);
            // D97 a: the body is sized to the level with the memory that raised it
            // (Watch 47: it was sized on the next step, one gain behind).
            let _ = super::combat::recurve_mending(world, f.citizen);
            // D133 b: the first memory of a visit marks where the visit's begin.
            super::nightkeep::earned(world, actor, f.citizen, id);
        }
    }
    Ok(id)
}

/// D143 d (David, 12-12: "I think we need to slow down level speed"): the level at
/// which a memory earned comes at half its size. Watch 95 measured level 100 in
/// three and a half minutes and 800 in twenty-two.
///
/// D175 a and D176 a (David, 12-20: "d175:a d176:a"): 25, where it was 150. The
/// climb to the top door (500) is to take a new name about two hours: 50 in ten
/// minutes, 120 in thirty, 250 in an hour. At 150, Watch 144 measured 466, 580 and
/// 668 in thirty-six minutes. A model fitted to that Watch and Watch 140 puts 25 at
/// 50 in eleven minutes, 120 in twenty-seven, 250 in fifty-six, 500 in a hundred
/// and fifteen (`PFR.md`, D176).
///
/// With D177 a's errands (a fixed prize a door, which the model adds), 20: by the
/// model 50 in thirteen minutes, 120 in twenty-eight, 250 in fifty-one, and the
/// top door somewhere past eighty. A Watch is to measure it.
///
/// D178 a (David, 12-20: "d178:a"): 6. Watch 145 measured the sizing of 20 at
/// about twice the aim (100 at ten minutes, 300 at twenty-seven, 430 at
/// thirty-six); the model refitted to it puts 6, with an errand's prize at 5 in
/// 100, at 55 in ten minutes, 139 in thirty, 243 in an hour, 449 in two.
pub const CLIMB_HALF: f64 = 6.0;

/// D143 a: what part of a memory a name keeps at the level it stands at: whole at
/// 0, half at 150, a fifth at 600.
pub fn climb(world: &World, actor: &str) -> f64 {
    super::find_citizen(world, actor)
        .map(|f| CLIMB_HALF / (CLIMB_HALF + level(world, f.window)))
        .unwrap_or(1.0)
}

/// D143 d: what a memory of this face size comes to for this name. Every earning
/// is sized by the name's level (`climb`); a `flat` one, a figure the rule gives
/// outright (a carried word, a slip, a riddle), goes under the Clocktower's `pay`
/// rate as well, as a story's words always have. A whole figure stays whole. What
/// a name is handed back or given (change, a sale, a gift) is not an earning and
/// does not come here.
pub fn sized(world: &World, actor: &str, face: f64, flat: bool) -> f64 {
    let by = climb(world, actor)
        * if flat {
            super::economy::rate(world, "pay")
        } else {
            1.0
        };
    if face <= 0.0 || (by - 1.0).abs() < 0.001 {
        return face;
    }
    if face.fract() == 0.0 && face >= 1.0 {
        (face * by).round().max(1.0)
    } else {
        ((face * by * 10.0).round() / 10.0).max(0.1)
    }
}

/// D177 b (David, 12-20: "d177:d"): a ladder of a teller's own. What a name is
/// paid for a thing told (a story, a ballad, a flyting, a plea) grows with how
/// many it has told and is not sized by its level: a tale's rungs, the tales it
/// takes to stand on each, what a tale then pays of its face, and the name of
/// the rung. The count is kept on the name and does not fade.
pub const TALE_RUNGS: &[(u64, f64, &str)] = &[
    (5, 1.25, "a Talebearer"),
    (15, 1.5, "a Teller"),
    (40, 2.0, "a Chronicler"),
    (100, 2.5, "a Loremaster"),
];

/// How many things this name has told that paid.
pub fn tales(world: &World, actor: &str) -> u64 {
    super::find_citizen(world, actor)
        .and_then(|f| plain_num(world, f.citizen, super::CITIZEN, "tales"))
        .unwrap_or(0.0) as u64
}

/// How many things this name has told that paid, this visit.
pub fn tales_this_visit(world: &World, actor: &str) -> u64 {
    let Some(f) = super::find_citizen(world, actor) else {
        return 0;
    };
    let session = plain_num(world, f.citizen, super::CITIZEN, "session_at").unwrap_or(0.0);
    if plain_num(world, f.citizen, super::CITIZEN, "tales_visit_at") != Some(session) {
        return 0;
    }
    plain_num(world, f.citizen, super::CITIZEN, "tales_visit").unwrap_or(0.0) as u64
}

/// The rung's part alone: one at first, more a rung, for good.
pub fn tale_rung(world: &World, actor: &str) -> f64 {
    let n = tales(world, actor);
    TALE_RUNGS
        .iter()
        .rev()
        .find(|r| n >= r.0)
        .map(|r| r.1)
        .unwrap_or(1.0)
}

// D179 b (David, 12-20: "d179:b"): a thing told is sized by the name's level again,
// as every earning is, and the rungs are what a teller has over it. (The visit's
// count, R551's stopgap, is still kept and sizes nothing.)

/// A thing told, at the size this name is paid for it: its face, sized by the
/// name's level, times the teller's rung (and the Clocktower's rate where `flat`).
pub fn sized_told(world: &World, actor: &str, face: f64, flat: bool) -> f64 {
    sized_told_times(world, actor, face, flat, 1.0)
}

/// D188 c (David, 12-22: "d188:c"): what multiplies a telling (the teller's rung,
/// a ballad's half again, a piece that is practiced) multiplies it AFTER its face
/// is sized to the name's level. (Watches 149 to 161: past level 100 a face sized
/// came to under 1 and was paid as 1, and a multiple of the face made no
/// difference: a ballad "half again" paid 1, a Chronicler's "2 times" paid 1.)
/// The sized face is a whole point at the least, as it was; the multiples are
/// then of that, to a tenth.
pub fn sized_told_times(world: &World, actor: &str, face: f64, flat: bool, times: f64) -> f64 {
    if super::find_citizen(world, actor).is_none() {
        return face * times;
    }
    if face <= 0.0 {
        return face;
    }
    let base = sized(world, actor, face, flat);
    let by = tale_rung(world, actor) * times;
    if (by - 1.0).abs() < 0.001 {
        return base;
    }
    ((base * by * 10.0).round() / 10.0).max(0.1)
}

/// Counts a thing told that paid, and says so where it puts the name on a rung
/// (as a narration to the name), and once a visit how a tale is paid.
pub fn told(world: &mut World, actor: &str) {
    told_as(world, actor, "");
}

/// As [`told`], and with the form of the thing told (a story, a ballad, a jest, a
/// eulogy, a flyting, a plea), which the teller's errands go by (L2j).
pub fn told_as(world: &mut World, actor: &str, form: &str) {
    told_counted(world, actor);
    super::ladder::on_told(world, actor, form);
    super::repertoire::performed(world, actor);
}

fn told_counted(world: &mut World, actor: &str) {
    let Some(f) = super::find_citizen(world, actor) else {
        return;
    };
    let n = tales(world, actor) + 1;
    let mut changes = std::collections::BTreeMap::new();
    changes.insert(
        "tales".to_string(),
        foxing_store::Field::Plain(serde_json::json!(n)),
    );
    let visit = tales_this_visit(world, actor) + 1;
    let session = plain_num(world, f.citizen, super::CITIZEN, "session_at").unwrap_or(0.0);
    changes.insert(
        "tales_visit".to_string(),
        foxing_store::Field::Plain(serde_json::json!(visit)),
    );
    changes.insert(
        "tales_visit_at".to_string(),
        foxing_store::Field::Plain(serde_json::json!(session)),
    );
    let _ = super::set_citizen_fields(world, actor, f.citizen, changes);
    if let Some(r) = TALE_RUNGS.iter().find(|r| r.0 == n) {
        super::combat::narrate(
            world,
            actor,
            format!(
                "That is {n} things told that paid: you are {} now, and what you tell pays {} times what it did, for good (a thing told is sized by your level as any earning is, and your rung is what you have over that: `ladder`).",
                r.2, r.1
            ),
        );
    } else if super::combat::first_this_session(world, actor, f.citizen, "tale_said") {
        let next = TALE_RUNGS.iter().find(|r| r.0 > n);
        super::combat::narrate(
            world,
            actor,
            format!(
                "(A thing told is sized by your level, as any earning is, and then by your rung as a teller, which does not fade: that was your {} told in all, and your rung pays {} times{}.)",
                super::namery::ordinal(n as usize),
                tale_rung(world, actor),
                next.map(|r| format!("; at {} told you are {}, and it is {}", r.0, r.2, r.1)).unwrap_or_default()
            ),
        );
    }
}

/// A prize quoted ahead of its earning, at the size this name would keep now:
/// "4 to you as you stand (15 before the Clocktower's rate and your level size it:
/// `help level`)", or the bare figure where nothing sizes it. (Watch 96, four
/// seats of four: a slip "worth 15" paid 3 to 8, a sheet "worth 12" paid 3.)
pub fn quoted(world: &World, actor: &str, face: f64, flat: bool) -> String {
    let kept = sized(world, actor, face, flat);
    if (kept - face).abs() < 0.05 {
        format!("{face:.0}")
    } else {
        format!(
            "{kept:.0} to you at your level now ({face:.0} before {}sizing)",
            if flat { "the hour's rate and " } else { "" }
        )
    }
}

/// Said with a name's first sized pay of a visit: the rule, and where it is whole.
pub fn climb_note(world: &mut World, actor: &str) -> String {
    let Some(f) = super::find_citizen(world, actor) else {
        return String::new();
    };
    if climb(world, actor) > 0.95
        || !super::combat::first_this_session(world, actor, f.citizen, "climb_said")
    {
        return String::new();
    }
    format!(
        " (sized by where you stand: {}, and smaller the higher you go; `help level`)",
        climb_said(world, actor)
    )
}

/// "at level 212 a memory comes at 41 parts in 100", for a line that pays.
pub fn climb_said(world: &World, actor: &str) -> String {
    let lv = super::find_citizen(world, actor)
        .map(|f| level(world, f.window))
        .unwrap_or(0.0);
    format!(
        "at level {:.0} a new memory comes at {:.0}% of its size",
        lv.floor(),
        climb(world, actor) * 100.0
    )
}

/// How long a new memory fades at half speed (D135 b).
pub const SLOW_FOR_MS: i64 = 3_600_000;

/// A memory still in its slow first hour: when that ends, and the halving it has
/// after. Nothing once the hour is up, or once the memory has been given another
/// curve (shelved, given away, taken in a fall).
pub fn fresh(world: &World, chunk: EntityId) -> Option<(i64, i64)> {
    let until = super::plain_num(world, chunk, CHUNK, "slow_until")? as i64;
    let half = super::plain_num(world, chunk, CHUNK, "half_ms")? as i64;
    match world.store.timed_field(chunk, CHUNK, "value").ok()?.curve {
        foxing_time::Curve::Exponential { half_life }
            if (half_life.0 - half * 2).abs() <= 2 && half > 0 =>
        {
            Some((until, half))
        }
        _ => None,
    }
}

/// What a memory will be worth `ms` from now, left where it is: by its own curve,
/// and for one in its slow first hour, by the curve it takes when the hour is up.
pub fn worth_in(world: &World, chunk: EntityId, ms: i64) -> f64 {
    let now = world.now();
    let at = |t: i64| {
        world
            .store
            .read_field(chunk, CHUNK, "value", foxing_time::Timestamp(t))
            .ok()
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0)
    };
    let when = now.0 + ms.max(0);
    match fresh(world, chunk) {
        // Past the hour the slow curve has given back half of what was due: the
        // other half is taken here.
        Some((until, half)) if when > until => {
            at(when) * 0.5f64.powf((when - until) as f64 / (2 * half) as f64)
        }
        _ => at(when),
    }
}

/// A memory in its slow hour was put somewhere that is not its earner's window: a
/// creature fed, a gift, a room's floor. The leniency is the earner's, and what it
/// is given to takes it on the curve it would have had (a gift's tax, a creature's
/// keeping and a dug room's half-life are all reckoned from that).
fn moved(world: &mut World, id: EntityId, to: Option<EntityId>) -> Result<(), String> {
    if super::plain_num(world, id, CHUNK, "slow_until").is_none() {
        return Ok(());
    }
    let home = world
        .store
        .entity(id)
        .and_then(|e| e.owner.clone())
        .and_then(|o| super::find_citizen(world, &o))
        .map(|f| f.window);
    if to.is_some() && to == home {
        return Ok(());
    }
    let half = fresh(world, id).map(|f| f.1);
    settle_one(world, id, half)
}

/// The same for a memory made again in another's keeping (a gift is the old one
/// removed and a new one made with its fields).
pub fn leave_window(world: &mut World, id: EntityId) -> Result<(), String> {
    if super::plain_num(world, id, CHUNK, "slow_until").is_none() {
        return Ok(());
    }
    let half = fresh(world, id).map(|f| f.1);
    settle_one(world, id, half)
}

/// The hour is up for these: each takes the curve it would have had.
fn settle_fresh(world: &mut World) -> Result<(), String> {
    let now = world.now().0;
    let due: Vec<(EntityId, Option<i64>)> = world
        .store
        .of_kind("chunk")
        .filter_map(|e| {
            let until = super::plain_num(world, e.id, CHUNK, "slow_until")? as i64;
            // (And one that has left its earner's window by a road the move hook
            // does not see: made again somewhere with its fields.)
            let away = e.parent
                != e.owner
                    .as_deref()
                    .and_then(|o| super::find_citizen(world, o))
                    .map(|f| f.window);
            (until <= now || away).then(|| (e.id, fresh(world, e.id).map(|f| f.1)))
        })
        .collect();
    for (id, half) in due {
        settle_one(world, id, half)?;
    }
    Ok(())
}

/// One memory out of its slow hour: its own curve (when it still has the slow one),
/// and the mark off.
fn settle_one(world: &mut World, id: EntityId, half: Option<i64>) -> Result<(), String> {
    {
        if let Some(half) = half {
            // (What it is worth now by the curve it should have had since the hour
            // was up: the sweep is a minute's work in the world and may be a day's
            // late in a test, or after the world was down.)
            let owed = worth_in(world, id, 0);
            world
                .record(
                    Actor::Driver,
                    StoreEvent::FieldRecurved {
                        id,
                        component: CHUNK.into(),
                        field: "value".into(),
                        curve: foxing_time::Curve::Exponential {
                            half_life: foxing_time::Duration(half),
                        },
                    },
                )
                .map_err(|e| e.to_string())?;
            world
                .record(
                    Actor::Driver,
                    StoreEvent::FieldCommitted {
                        id,
                        component: CHUNK.into(),
                        field: "value".into(),
                        value: owed,
                    },
                )
                .map_err(|e| e.to_string())?;
        }
        world
            .record(
                Actor::Driver,
                StoreEvent::FieldSet {
                    id,
                    component: CHUNK.into(),
                    field: "slow_until".into(),
                    value: Value::Null,
                },
            )
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// The plain half-life of a memory in its slow hour, for whatever reckons from a
/// memory's curve as it is spent (a room dug with it inherits the half-life).
pub fn plain_half(world: &World, chunk: EntityId) -> Option<foxing_time::Duration> {
    fresh(world, chunk).map(|f| foxing_time::Duration(f.1))
}

/// How a memory of this vividity fades in a name's window, made now.
pub fn fade_curve(
    world: &World,
    actor: &str,
    vividity: f64,
    curves: &Curves,
) -> foxing_time::Curve {
    let pace = super::economy::rate(world, "half_life") * super::almanac::keeps(world)
        / super::conclave::hoard_factor(world, actor);
    match curves.active(vividity) {
        foxing_time::Curve::Exponential { half_life } => foxing_time::Curve::Exponential {
            half_life: foxing_time::Duration((half_life.0 as f64 * pace) as i64),
        },
        c => c,
    }
}

/// Whether a chunk was earned by a passing name, wherever it is now.
pub fn is_passing_chunk(world: &World, chunk: EntityId) -> bool {
    super::plain_str(world, chunk, CHUNK, "provenance") == Some("passing")
}

/// The sum of a window's chunk values now.
pub fn level(world: &World, window: EntityId) -> f64 {
    let now = world.now();
    world
        .store
        .children(window)
        .filter(|e| e.kind == "chunk")
        .filter_map(|e| world.store.read_field(e.id, CHUNK, "value", now).ok())
        .filter_map(|v| v.as_f64())
        .sum::<f64>()
        .max(0.0)
}

/// What a window's most valuable single chunk is worth now (a making spends one
/// memory whole, so the sum of many small ones pays for nothing).
pub fn best(world: &World, window: EntityId) -> f64 {
    let now = world.now();
    world
        .store
        .children(window)
        .filter(|e| e.kind == "chunk")
        .filter_map(|e| world.store.read_field(e.id, CHUNK, "value", now).ok())
        .filter_map(|v| v.as_f64())
        .fold(0.0, f64::max)
}

/// A window's least valuable chunk and what it is worth now (what a dig is best
/// paid with).
pub fn least(world: &World, window: EntityId) -> Option<(EntityId, f64)> {
    let now = world.now();
    world
        .store
        .children(window)
        .filter(|e| e.kind == "chunk")
        .filter_map(|e| {
            let v = world
                .store
                .read_field(e.id, CHUNK, "value", now)
                .ok()?
                .as_f64()?;
            (v > 0.0).then_some((e.id, v))
        })
        .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
}

/// The query behind `chunks` and `palace`: every chunk in a container, every field.
pub fn chunks_query(container: EntityId) -> Value {
    json!({
        "root": {"entity": container.0},
        "select": {},
        "relations": {"contents": {"kinds": ["chunk"], "select": {CHUNK: "*"}}}
    })
}

/// How many chunk rows a readout lists; the rest are summed in one line. The
/// observation engine refuses a relation past its breadth (a hundred), and a window
/// holds more than that after an afternoon on pto, so the driver's own readout is
/// built from the store, largest first, and never fails for a legal state.
pub const ROWS_SHOWN: usize = 100;

/// Chunk rows of a window or palace, largest value first, with an observation of the
/// same rows when the engine can give one (it cites the moment; past the breadth it
/// is null and the rows stand on their own).
fn chunk_rows(
    world: &World,
    ctx: &CallContext,
    container: EntityId,
) -> Result<(Vec<Value>, Value), CommandError> {
    let now = world.now();
    let mut rows: Vec<Value> = world
        .store
        .children(container)
        .filter(|e| e.kind == "chunk")
        .map(|e| {
            let f = |name: &str| world.store.read_field(e.id, CHUNK, name, now).ok();
            // Its own clock: the half-life (or the power law's scale) as it stands, so
            // a taxed gift shows its faster fade here and not only to observe.
            // R10: an exponential halves every half-life from any moment; a power law
            // (the shelf) halves from *now* in its scale plus the time it has already
            // faded, which is the long tail ("halves in 1h 2m" was its first halving,
            // read on a chunk hours old).
            let shelved = world
                .store
                .timed_field(e.id, CHUNK, "value")
                .ok()
                .is_some_and(|t| matches!(t.curve, foxing_time::Curve::PowerLaw { .. }));
            let halves = halving_ms(world, e.id);
            json!({"id": e.id.0, "source": f("source"), "tier": f("tier"), "size": f("size"), "vividity": f("vividity"), "value": f("value"), "halves_ms": halves, "slow_until": fresh(world, e.id).map(|f| f.0), "slow_ms": fresh(world, e.id).map(|f| (f.0 - world.now().0).max(0)), "shelved": shelved, "taxed": f("taxed"), "provenance": f("provenance"), "borne": super::vellum::is_borne(world, e.id)})
        })
        .collect();
    rows.sort_by(|a, b| {
        b["value"]
            .as_f64()
            .unwrap_or(0.0)
            .partial_cmp(&a["value"].as_f64().unwrap_or(0.0))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let observation = if rows.len() <= ROWS_SHOWN {
        super::observe_as(world, ctx, chunks_query(container))
            .ok()
            .and_then(|o| serde_json::to_value(o).ok())
            .unwrap_or(Value::Null)
    } else {
        Value::Null
    };
    Ok((rows, observation))
}

/// The rows past `ROWS_SHOWN`, as one line: how many, and what they are worth.
fn rest_line(rows: &[Value]) -> Option<String> {
    if rows.len() <= ROWS_SHOWN {
        return None;
    }
    let rest = &rows[ROWS_SHOWN..];
    let worth: f64 = rest.iter().filter_map(|r| r["value"].as_f64()).sum();
    Some(format!(
        "  … and {} smaller, worth {worth:.2} together (the {ROWS_SHOWN} largest are listed; observe the window with a where on value for the rest)",
        rest.len()
    ))
}

/// The one line that says how fast the window fades, so nobody has to measure it.
fn fade_rate(active_hl_ms: i64) -> String {
    format!(
        "Vividity, 0 to 1, is how hard-won a memory was (a close fight, a wanted story): the vivid ones fade slower. How fast a memory fades: the faintest halves every {}, the most vivid every {}, and a new one at half that speed for its first hour. Shelved in the palace it takes about five times as long at first, and longer each time (\"halves in\" counts from now). The Clocktower nudges both figures on the hour (`time`).",
        super::combat::human((active_hl_ms as f64 * super::Curves::stretch(0.0)) as i64),
        super::combat::human((active_hl_ms as f64 * super::Curves::stretch(1.0)) as i64)
    )
}

/// The half-life of a chunk's own curve, as it is written (no slow hour read into it).
fn halving_ms_raw(world: &World, chunk: EntityId) -> Option<i64> {
    match world.store.timed_field(chunk, CHUNK, "value").ok()?.curve {
        foxing_time::Curve::Exponential { half_life } => Some(half_life.0),
        _ => None,
    }
}

/// How long a chunk takes to halve, from now: a half-life for an exponential (the
/// same from any moment), the next halving for the shelf's power law.
pub fn halving_ms(world: &World, chunk: EntityId) -> Option<i64> {
    // D135 b: one in its slow first hour is said by the halving it keeps after,
    // which is the figure that lasts; the hour is said beside it.
    if let Some((_, half)) = fresh(world, chunk) {
        return Some(half);
    }
    let now = world.now();
    world
        .store
        .timed_field(chunk, CHUNK, "value")
        .ok()
        .and_then(|t| match t.curve {
            foxing_time::Curve::Exponential { half_life } => Some(half_life.0),
            foxing_time::Curve::PowerLaw { scale, exponent } => {
                let elapsed = (now.0 - t.waterline.at.0).max(0);
                // v(t) = v0/(1+t/s)^k: from t1, half at (1+t2/s) = 2^(1/k)(1+t1/s).
                let f = 2f64.powf(1.0 / exponent.max(1e-9));
                Some(
                    ((scale.0 as f64 + elapsed as f64) * f - scale.0 as f64 - elapsed as f64)
                        as i64,
                )
            }
            _ => None,
        })
}

fn rows_text(rows: &[Value]) -> Vec<String> {
    let mut out: Vec<String> = rows
        .iter()
        .take(ROWS_SHOWN)
        .map(|r| {
            format!(
                "  chunk-{} {:<10} {:>9.2} of {:<7.2} vividity {:.2}{}{}{}",
                r["id"],
                r["source"].as_str().unwrap_or("?"),
                r["value"].as_f64().unwrap_or(0.0),
                r["size"].as_f64().unwrap_or(0.0),
                r["vividity"].as_f64().unwrap_or(0.0),
                // An unshelved chunk halves every half-life from any moment, so the
                // figure does not count down (a visitor read "halves in 1h 20m"
                // twenty minutes apart and called it stuck); the shelf's does.
                r["halves_ms"]
                    .as_i64()
                    .map(|ms| format!(
                        "  halves {} {}{}",
                        if r["shelved"] == true { "in" } else { "every" },
                        super::combat::human(ms),
                        // (Watch 70, three testers: the row printed the plain rate
                        // through the slow first hour, a memory lost half what the
                        // row said, and only the paragraph under the rows knew why.
                        // The page's row has said it since R368.)
                        match r["slow_ms"]
                            .as_i64()
                            .filter(|left| *left > 0 && r["shelved"] != true)
                        {
                            Some(left) =>
                                format!(" (slower for {} more)", super::combat::human(left)),
                            None => String::new(),
                        }
                    ))
                    .unwrap_or_else(|| if r["borne"] == true {
                        "  does not fade (the bearer keeps it)".to_string()
                    } else {
                        String::new()
                    }),
                if r["taxed"].is_number() {
                    "  (taxed)"
                } else {
                    ""
                },
                if r["provenance"].as_str() == Some("passing") {
                    "  (passing)"
                } else {
                    ""
                }
            )
        })
        .collect();
    out.extend(rest_line(rows));
    // R208: the marks a row may carry, said once under the rows that carry them.
    let marked = |what: &str| {
        rows.iter().take(ROWS_SHOWN).any(|r| match what {
            "passing" => r["provenance"].as_str() == Some("passing"),
            _ => r["taxed"].is_number(),
        })
    };
    if marked("passing") {
        out.push("(passing): earned while this name was a passing one. It is a memory like any other to you; the mark stays on it if it is given away, and a marked memory given is taxed whole: it thins faster in the hands that take it.".into());
    }
    if marked("taxed") {
        out.push("(taxed): a gift taken past what a name may be given in a day; it fades faster than its kind (its row says how fast).".into());
    }
    out
}

pub(crate) fn resolve_chunk(
    world: &World,
    ctx: &CallContext,
    arg: &str,
    within: &[EntityId],
) -> Result<EntityId, CommandError> {
    // By its word (amber), as `chunks` lists it; a number is still understood.
    let id = match arg.trim().trim_start_matches("chunk-").parse::<u64>() {
        Ok(id) => EntityId(id),
        Err(_) => super::called::find_chunk(world, arg, within)
            .filter(|c| {
                world
                    .store
                    .entity(*c)
                    .is_some_and(|e| e.owner.as_deref() == Some(ctx.actor.as_str()))
            })
            .ok_or_else(|| {
                CommandError::precondition(format!(
                    "You hold no memory called '{}'; `chunks` lists yours by their words.",
                    arg.trim()
                ))
            })?,
    };
    let e = world
        .store
        .entity(id)
        .ok_or_else(|| CommandError::precondition(format!("There is no chunk {}.", id.0)))?;
    if e.kind != "chunk" || e.owner.as_deref() != Some(ctx.actor.as_str()) {
        return Err(CommandError::precondition(format!(
            "You hold no memory called 'chunk-{}'; `chunks` lists yours by their words.",
            id.0
        )));
    }
    if !within.contains(&e.parent.unwrap_or(EntityId(0))) {
        return Err(CommandError::precondition(format!(
            "Chunk {} is not where that command expects it.",
            id.0
        )));
    }
    Ok(id)
}

/// A chunk worth less than this is forgotten outright: a halving never reaches zero,
/// and a window full of ten-thousandths is a list nobody wants to read.
pub const FORGET_BELOW: f64 = 0.05;
/// A chunk faded to nothing and was removed: `{owner, chunk, source, container}`.
pub const FADED: &str = "disremembered.faded";

/// Forget the chunks that have faded to nothing, wherever they lie: a citizen's
/// window or palace, a creature's window. Once a minute is plenty; the value is read
/// at the world's clock, so a paused owner's chunks are never touched.
pub fn sweep(world: &mut World) -> Result<(), String> {
    let now = world.now();
    if now.0 / 60_000 == world.last_forget_minute() {
        return Ok(());
    }
    world.set_last_forget_minute(now.0 / 60_000);
    settle_fresh(world)?;
    let gone: Vec<(EntityId, Option<String>, Option<EntityId>, String)> = world
        .store
        .of_kind("chunk")
        .filter_map(|e| {
            let v = world
                .store
                .read_field(e.id, CHUNK, "value", now)
                .ok()?
                .as_f64()?;
            (v < FORGET_BELOW).then(|| {
                (
                    e.id,
                    e.owner.clone(),
                    e.parent,
                    super::plain_str(world, e.id, CHUNK, "source")
                        .unwrap_or("something")
                        .to_string(),
                )
            })
        })
        .collect();
    for (id, owner, container, source) in gone {
        world
            .record(Actor::Driver, StoreEvent::EntityRemoved { id })
            .map_err(|e| e.to_string())?;
        let _ = world.note(
            Actor::Driver,
            FADED,
            json!({"owner": owner, "chunk": id.0, "source": source, "container": container.map(|c| c.0)}),
        );
        if let Some(who) = owner {
            super::combat::narrate(
                world,
                &who,
                format!("The memory of {source} is gone; you could not have said when."),
            );
        }
    }
    super::mind::settle_homes(world)?;
    super::craft::sweep(world)
}

pub fn register(world: &mut World, curves: Curves) {
    world.on_tick(Box::new(sweep));
    world.on_move(Box::new(moved));
    let active_hl_ms = curves.active_half_life.0;
    world.register(
        CommandSpec::new(
            "disremembered.chunks",
            "Your active window: every chunk, its current value, and your level. The reply states the rate at which chunks fade.",
        ),
        Box::new(move |w: &mut World, ctx, _| {
            let f = me(w, ctx)?;
            let (rows, observation) = chunk_rows(w, ctx, f.window)?;
            let level = level(w, f.window);
            let attack = super::combat::attack_for_level(level);
            // At the Clocktower's rate this hour, not the base figure.
            let rate = fade_rate(
                (active_hl_ms as f64 * super::economy::rate(w, "half_life")) as i64,
            );
            // C11: the nearest mild fight from where the name stands (it said "the
            // Fogbank east of the Threshold" to a name at the Postern, five steps off
            // and a step from the Orchard Wall's moths).
            let mild = super::rooms::mild_fight(w, f.citizen);
            let text = if rows.is_empty() {
                // Name a creature that would take a story, and where it is, rather
                // than telling an empty-handed newcomer to go and ask.
                let listener = w
                    .store
                    .of_kind("creature")
                    .find_map(|e| {
                        let given = super::mind::name(w, e.id)?;
                        let room = e.parent.and_then(|r| super::plain_str(w, r, super::ROOM, "name"))?;
                        Some(format!("{given} the {}, in {room}, would take one", super::plain_str(w, e.id, super::CREATURE, "name").unwrap_or("?")))
                    })
                    .unwrap_or_else(|| "none has a name just now".to_string());
                format!("Your window is empty: you remember nothing, which makes you level 0, attack {attack:.0}. A memory is earned by felling a creature (attack; {mild}) or by telling a named one a story of [[story.least_words|words]] words (story; {listener}). {rate}")
            } else {
                format!(
                    "Level {level:.2}, attack {attack:.0}{}{}\n{}\n{}",
                    super::called::folded(" (your level is these memories added up as they stand, so it falls as they fade and when you spend one; attack is two, plus six tenths of the square root of level, rounded down)"),
                    // R375: what a story being weighed holds, beside the level
                    // that does not count it yet.
                    super::wanted::held_said(w, &ctx.actor)
                        .map(|h| format!(" {h}."))
                        .unwrap_or_default(),
                    rows_text(&rows).join("\n"),
                    super::called::folded(&rate)
                )
            };
            // Watch 27: nothing said which word of a row is the one to type. Once a session.
            // (A read keeps no mark of having said it: said while the rows are few.)
            let text = if !rows.is_empty() && rows.len() <= 3 {
                format!("{text}\nA row's first word is the memory's name, the word a verb takes: `shelve <it>`, `remember <it> <creature>`.")
            } else {
                text
            };
            // The shelf as its own line (D1): it counts toward holding on the board
            // and the census, and for nothing toward attack until you reminisce.
            let on_shelf = super::conclave::shelved(w, f.palace);
            let text = if on_shelf > 0.005 {
                format!("{text}\nOn the shelf: {on_shelf:.2} (counts toward holding on the board and the Conclave's census; not toward attack until you reminisce).")
            } else {
                text
            };
            // D42 a: nothing a newcomer read said a memory can be put by (the resident
            // of 11-16 learned it from the Docent at minute seventy). Said once a
            // session, when the window first holds eight and the shelf nothing.
            let text = if rows.len() >= 8 && on_shelf <= 0.005 && super::combat::first_this_session(w, &ctx.actor, f.citizen, "shelve_said") {
                format!(
                    "{text}\nEight memories or more, and every one of them fading: `shelve <chunk>` puts one by in your palace, where it fades far slower and counts for nothing until `reminisce <chunk>` brings it back. A vivid one is the one worth putting by{}.",
                    if super::is_passing(w, f.citizen) { " (a kept name's verb: `keep` first)" } else { "" }
                )
            } else {
                text
            };
            // A cloud of absentmindedness (Morphos): chunks set aside, not counted.
            let clouded = super::morphos::clouded(w, f.citizen);
            let text = match clouded {
                Some((n, left)) => format!(
                    "{text}\nA cloud of absentmindedness: {} of yours {} out of reach and not counted, fading meanwhile; it lifts in {}.",
                    if n == 1 { "one chunk".to_string() } else { format!("{n} chunks") },
                    if n == 1 { "is" } else { "are" },
                    super::combat::human(left)
                ),
                None => text,
            };
            Ok(Outcome::new(
                text,
                json!({"level": level, "attack": attack, "chunks": rows, "active_half_life_ms": active_hl_ms, "observation": observation,
                       "clouded": clouded.map(|(n, left)| json!({"chunks": n, "lifts_in_ms": left}))}),
            ))
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.palace",
            "Your Memory Palace: shelved chunks, fading slowly, counting for nothing.",
        ),
        Box::new(|w: &mut World, ctx, _| {
            let f = me(w, ctx)?;
            let (rows, observation) = chunk_rows(w, ctx, f.palace)?;
            let on_shelf: f64 = rows.iter().filter_map(|r| r["value"].as_f64()).sum();
            let limit = super::conclave::statute(w, "shelf_limit");
            let text = if rows.is_empty() {
                format!("Your palace is empty. The shelf holds {limit:.0} at most, by the Conclave's statute.")
            } else {
                format!("Palace, {on_shelf:.2} on the shelf of {limit:.0} the statute allows\n{}", rows_text(&rows).join("\n"))
            };
            Ok(Outcome::new(
                text,
                json!({"chunks": rows, "on_shelf": on_shelf, "shelf_limit": limit, "observation": observation}),
            ))
        }),
    );

    let c = curves.clone();
    world.register(
        CommandSpec::new("disremembered.earn", "Admin: conjure a chunk by hand.")
            .param("source", ParamType::String, true, "what it is a memory of")
            .param(
                "size",
                ParamType::Number,
                true,
                "its XP value at the moment of earning",
            )
            .param(
                "vividity",
                ParamType::Number,
                false,
                "0 to 1; default 0.2 (the base half-life, neither stretched nor shortened)",
            )
            .allowed(&[ActorKind::Admin]),
        Box::new(move |w: &mut World, ctx, args: &Args| {
            let f = me(w, ctx)?;
            let source = args.str("source").unwrap_or("unknown").to_string();
            let size = args.num("size").unwrap_or(0.0);
            // 0.2 is one base half-life under D17's stretch (half at 0, three at 1).
            let vividity = args.num("vividity").unwrap_or(0.2).clamp(0.0, 1.0);
            if size <= 0.0 || size > 100_000.0 {
                return Err(CommandError::precondition(
                    "size must be between 0 and 100000 XP.",
                ));
            }
            let id = earn_chunk(w, &ctx.actor, f.window, &source, size, vividity, &c)?;
            Ok(Outcome::new(
                format!(
                    "You remember the {source}: chunk-{} worth {size:.0} XP, already fading.",
                    id.0
                ),
                json!({"chunk": id.0, "size": size, "vividity": vividity}),
            ))
        }),
    );

    let c = curves.clone();
    world.register(
        CommandSpec::new("disremembered.shelve", "Move a chunk from your window into your palace, where it fades slower and counts for nothing. Not a safe: a fall takes its share from the palace as from the window. Taken down again (`reminisce`), it fades at the pace of a new memory of yours that day, and a longer life it had before is not kept: where that would cost it, the shelf says so first and asks for `anyway`. A kept name's verb.")
            .param("chunk", ParamType::Entity, true, "a chunk in your window"),
        Box::new(move |w: &mut World, ctx, args: &Args| {
            super::kept_only(w, ctx, "shelve")?;
            let f = me(w, ctx)?;
            // Not mid-fight: a delver shelved the big chunks, retreated into a death
            // that cost nothing, and took them down again for a twentieth of an XP.
            if super::combat::engaged_with(w, f.citizen).is_some() {
                return Err(CommandError::precondition(
                    "You are in a fight; nothing goes on the shelf until it is over.",
                ));
            }
            let asked = args.str("chunk").unwrap_or("").trim().to_string();
            let sure = asked.to_lowercase().ends_with(" anyway");
            let asked = if sure { asked[..asked.len() - " anyway".len()].trim().to_string() } else { asked };
            let id = resolve_chunk(w, ctx, &asked, &[f.window])?;
            let vividity = plain_num(w, id, CHUNK, "vividity").unwrap_or(0.0);
            // (Watch 175, a keyboard: "after `reminisce`, cowslip and ivy halve every
            // 1h43m, were 5h10m": a memory comes off the shelf at the pace of a new
            // one, and a long life it had is not kept. A price is said before it is
            // paid: where the life to be lost is a fifth or more, the shelf asks.)
            let had = halving_ms(w, id);
            let back = match fade_curve(w, &ctx.actor, vividity, &c) {
                foxing_time::Curve::Exponential { half_life } => Some(half_life.0),
                _ => None,
            };
            if let (false, Some(had), Some(back)) = (sure, had, back) {
                if (back as f64) < had as f64 * 0.8 {
                    return Err(CommandError::precondition(format!(
                        "Not shelved, and nothing spent: this memory halves every {} where it is, and the shelf does not keep that. Taken down again with `reminisce`, it halves at the pace of a new memory of yours, which is every {} today. On the shelf it fades slowly and counts for no level. `shelve {asked} anyway` shelves it all the same.",
                        super::combat::human(had),
                        super::combat::human(back),
                    )));
                }
            }
            // The Conclave's shelf limit: a shelf at the limit takes nothing more.
            let limit = super::conclave::statute(w, "shelf_limit");
            let on_shelf = super::conclave::shelved(w, f.palace);
            let this = w.store.read_field(id, CHUNK, "value", w.now()).map_err(internal)?.as_f64().unwrap_or(0.0);
            if on_shelf + this > limit {
                return Err(CommandError::precondition(format!(
                    "Your shelf holds {on_shelf:.0} and the Conclave's limit is {limit:.0}; chunk-{} at {this:.0} will not fit.", id.0
                )));
            }
            let actor = Actor::Citizen(ctx.actor.clone());
            if let Some(had) = had {
                // The life it went up with, kept on the name's own notes: it comes
                // down no slower than this.
                let mut lives = super::tutorial::note(w, &ctx.actor, "shelf_life");
                if !lives.is_object() {
                    lives = json!({});
                }
                // (Watch 177, three seats: a memory shelved inside its slow first
                // hour came down without it, unwarned.) What is left of the hour
                // goes up with it, and comes down with it.
                lives[id.0.to_string()] = json!({"had": had, "slow": fresh(w, id).map(|f| f.0)});
                super::tutorial::set_note(w, &ctx.actor, "shelf_life", lives);
            }
            w.record(actor.clone(), StoreEvent::FieldRecurved { id, component: CHUNK.into(), field: "value".into(), curve: c.palace(vividity) }).map_err(internal)?;
            w.record(actor.clone(), StoreEvent::FieldSet { id, component: CHUNK.into(), field: "tier".into(), value: json!("palace") }).map_err(internal)?;
            w.record(actor, StoreEvent::EntityMoved { id, parent: Some(f.palace) }).map_err(internal)?;
            // C19: what the bearer keeps does not fade on the shelf either.
            super::vellum::hold(w, id);
            let v = w.store.read_field(id, CHUNK, "value", w.now()).map_err(internal)?;
            Ok(Outcome::new(
                format!("You shelve chunk-{} at {:.2}. It will fade slowly now, and count for nothing until you reminisce.", id.0, v.as_f64().unwrap_or(0.0)),
                json!({"chunk": id.0, "value": v}),
            ))
        }),
    );

    let c = curves;
    world.register(
        CommandSpec::new(
            "disremembered.reminisce",
            "Bring a chunk back from your palace into your window, at its current value.",
        )
        .param("chunk", ParamType::Entity, true, "a chunk in your palace"),
        Box::new(move |w: &mut World, ctx, args: &Args| {
            let f = me(w, ctx)?;
            if super::combat::engaged_with(w, f.citizen).is_some() {
                return Err(CommandError::precondition(
                    "You are in a fight; the shelf waits until it is over.",
                ));
            }
            // (Watch 177: `reminisce tallow`, "You hold no memory called 'tallow'",
            // of a memory in the window: it is held, and not on the shelf.)
            let asked = args.str("chunk").unwrap_or("");
            if super::called::find_chunk(w, asked.trim(), &[f.palace]).is_none()
                && super::called::find_chunk(w, asked.trim(), &[f.window]).is_some()
            {
                return Err(CommandError::precondition(format!(
                    "{} is in your window already, counting toward your level, and not on your shelf: there is nothing to take down. (`chunks` lists both; `shelve {}` would put it by.)",
                    asked.trim(),
                    asked.trim()
                )));
            }
            let id = resolve_chunk(w, ctx, asked, &[f.palace])?;
            // A chunk an engrosser entered into the minutes stays there a while: the
            // shelving was undone by a free reminisce (the owner's call: a short delay).
            if let Some(left) = super::stacks::minuted_for(w, id) {
                return Err(CommandError::precondition(format!(
                    "chunk-{} is in the Conclave's minutes; the engrosser's hand is still on the page for {}. Reminisce it after.",
                    id.0,
                    super::combat::human(left)
                )));
            }
            let vividity = plain_num(w, id, CHUNK, "vividity").unwrap_or(0.0);
            let actor = Actor::Citizen(ctx.actor.clone());
            let went_up = super::tutorial::note(w, &ctx.actor, "shelf_life")[id.0.to_string()].clone();
            let slow = went_up["slow"].as_i64().filter(|until| *until > w.now().0);
            w.record(
                actor.clone(),
                StoreEvent::FieldRecurved {
                    id,
                    component: CHUNK.into(),
                    field: "value".into(),
                    // On the Clocktower's pace, as a fresh chunk would be: a shelve
                    // and reminisce once came back at the base rate, fading slower
                    // than its neighbors. (Watch 175: and by the almanac's keeping
                    // too, as a fresh one is and as a night's keep comes back: "were
                    // 5h10m, halve every 1h43m" was the day's keeping left out.)
                    // No gain by it: never slower than the life it went up with
                    // (a memory shelved before `shelf_life` was kept comes back as it
                    // always did, by the Clocktower and the hoard alone).
                    curve: match (
                        fade_curve(w, &ctx.actor, vividity, &c),
                        went_up["had"].as_f64().or(went_up.as_f64()),
                    ) {
                        (foxing_time::Curve::Exponential { half_life }, Some(had)) if slow.is_some() => {
                            foxing_time::Curve::Exponential {
                                half_life: foxing_time::Duration(half_life.0.min(had as i64) * 2),
                            }
                        }
                        (foxing_time::Curve::Exponential { half_life }, Some(had)) => {
                            foxing_time::Curve::Exponential {
                                half_life: foxing_time::Duration(half_life.0.min(had as i64)),
                            }
                        }
                        (foxing_time::Curve::Exponential { half_life }, None) => {
                            foxing_time::Curve::Exponential {
                                half_life: foxing_time::Duration(
                                    (half_life.0 as f64 / super::almanac::keeps(w)) as i64,
                                ),
                            }
                        }
                        (other, _) => other,
                    },
                },
            )
            .map_err(internal)?;
            if let Some(until) = slow {
                // Its half as it will be after the hour, and the hour's end, as a
                // fresh memory carries them: the sweep gives it its own curve then.
                let half = halving_ms_raw(w, id).map(|h| h / 2);
                if let Some(half) = half {
                    for (field, value) in [("slow_until", json!(until)), ("half_ms", json!(half))] {
                        w.record(actor.clone(), StoreEvent::FieldSet { id, component: CHUNK.into(), field: field.into(), value }).map_err(internal)?;
                    }
                }
            }
            let mut lives = super::tutorial::note(w, &ctx.actor, "shelf_life");
            if lives.as_object_mut().is_some_and(|o| o.remove(&id.0.to_string()).is_some()) {
                super::tutorial::set_note(w, &ctx.actor, "shelf_life", lives);
            }
            // C19: what the bearer keeps comes back as still as it went.
            super::vellum::hold(w, id);
            w.record(
                actor.clone(),
                StoreEvent::FieldSet {
                    id,
                    component: CHUNK.into(),
                    field: "tier".into(),
                    value: json!("active"),
                },
            )
            .map_err(internal)?;
            w.record(
                actor,
                StoreEvent::EntityMoved {
                    id,
                    parent: Some(f.window),
                },
            )
            .map_err(internal)?;
            let v = w
                .store
                .read_field(id, CHUNK, "value", w.now())
                .map_err(internal)?;
            Ok(Outcome::new(
                format!(
                    "You reminisce: chunk-{} returns at {:.2}, and counts again.{}",
                    id.0,
                    v.as_f64().unwrap_or(0.0),
                    halving_ms(w, id)
                        .map(|ms| format!(
                            " It halves every {} now.",
                            super::combat::human(ms)
                        ))
                        .unwrap_or_default()
                ),
                json!({"chunk": id.0, "value": v}),
            ))
        }),
    );

    world.register(
        CommandSpec::new("disremembered.pto", "Ask for leave: your clock stops when the room disremembers you ([[presence.quiet_minutes|words]] minutes after your last word), so nothing of yours fades or heals while you are gone, and it runs again the moment you act. Two windows in thirty days, each seven days at most. A kept name's verb."),
        Box::new(|w: &mut World, ctx, _| {
            super::kept_only(w, ctx, "pause its clock")?;
            let f = me(w, ctx)?;
            if super::on_pto(w, &ctx.actor) {
                return Err(CommandError::precondition("You are already on PTO."));
            }
            let taken = super::pto_taken(w, f.citizen);
            if taken.len() >= super::PTO_WINDOWS {
                let next = taken.iter().min().copied().unwrap_or(0) + super::PTO_QUOTA_MS;
                return Err(CommandError::precondition(format!(
                    "You have taken {} windows of PTO in thirty days, which is what the rules allow; the next is yours in {}.",
                    super::PTO_WINDOWS,
                    super::combat::human((next - w.now().0).max(0))
                )));
            }
            let mut fields = BTreeMap::new();
            let mut all: Vec<Value> = taken.iter().map(|t| json!(t)).collect();
            all.push(json!(w.now().0));
            fields.insert("pto".into(), Field::Plain(json!(true)));
            fields.insert("pto_taken".into(), Field::Plain(Value::Array(all)));
            super::set_citizen_fields(w, &ctx.actor, f.citizen, fields)?;
            Ok(Outcome::new(
                format!("Leave granted: your clock stops when the room disremembers you, [[presence.quiet_minutes|words]] minutes after your last word, and runs again the moment you act. Window {} of {} this month; seven days at most.", taken.len() + 1, super::PTO_WINDOWS),
                json!({"pto": true, "begins_after_ms": crate::world::ABSENCE.0, "windows_used": taken.len() + 1, "windows": super::PTO_WINDOWS}),
            ))
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.resume",
            "End your PTO, or take back the asking. Your clock runs; acting does the same.",
        ),
        Box::new(|w: &mut World, ctx, _| {
            let f = me(w, ctx)?;
            let asked = matches!(
                w.store
                    .entity(f.citizen)
                    .and_then(|e| e.components.get(super::CITIZEN))
                    .and_then(|c| c.fields.get("pto")),
                Some(Field::Plain(Value::Bool(true)))
            );
            if !asked && !super::on_pto(w, &ctx.actor) {
                return Err(CommandError::precondition("You are not on PTO."));
            }
            match super::end_pto(w, &ctx.actor, f.citizen, "you asked")? {
                Some(ms) => Ok(Outcome::new(
                    format!(
                        "Your clock runs again; it stood still for {}.",
                        super::combat::human(ms)
                    ),
                    json!({"paused": false, "for_ms": ms}),
                )),
                None => Ok(Outcome::new(
                    "The asking is taken back; your clock never stopped.",
                    json!({"paused": false, "cancelled": true}),
                )),
            }
        }),
    );
}
