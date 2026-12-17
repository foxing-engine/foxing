//! The driver's side of the observation query: named roots, the per-actor budget, the
//! legal commands at the root, and the event cursor. The engine itself is
//! `foxing-query`; everything here is what a world or a transport adds.

use crate::world::World;
use foxing_log::{Actor, Cursor, Event};
use foxing_query::{observe, Limits, Observation, Query, QueryError, RootResolver};
use foxing_registry::ActorKind;
use foxing_store::{EntityId, Viewer};
use foxing_time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

/// An observation as the driver returns it: the engine's reply plus the commands this
/// actor may call and where the log stands.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Observed {
    /// The engine's reply.
    #[serde(flatten)]
    pub observation: Observation,
    /// Commands this actor may call now, by verb.
    pub commands: Vec<String>,
    /// The log's head; pass it back as `after` to get what happened since.
    pub cursor: u64,
    /// Events since `after` this actor may see, oldest first.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub events: Vec<Event>,
}

/// A query with the driver's extras.
#[derive(Debug, Clone, Deserialize)]
pub struct Request {
    /// The query.
    #[serde(flatten)]
    pub query: Query,
    /// Include the legal commands (default true).
    #[serde(default = "yes")]
    pub commands: bool,
    /// Return events after this log position, as far as this actor may see them.
    #[serde(default)]
    pub after: Option<u64>,
}

fn yes() -> bool {
    true
}

/// Per-actor query budget: a fixed window of `per_window` queries every `window_ms`.
pub struct Budget {
    pub per_window: u32,
    pub window_ms: i64,
    used: HashMap<String, (Timestamp, u32)>,
}

impl Budget {
    pub fn new(per_window: u32, window_ms: i64) -> Self {
        Budget {
            per_window,
            window_ms,
            used: HashMap::new(),
        }
    }

    /// Spend one query for `actor` at `now`, or say when the window opens again.
    pub fn spend(&mut self, actor: &str, now: Timestamp) -> Result<(), QueryError> {
        let entry = self.used.entry(actor.to_string()).or_insert((now, 0));
        if now.since(entry.0).0 >= self.window_ms {
            *entry = (now, 0);
        }
        if entry.1 >= self.per_window {
            return Err(QueryError::OverBudget {
                retry_after_ms: self.window_ms - now.since(entry.0).0,
            });
        }
        entry.1 += 1;
        if self.used.len() > 10_000 {
            self.used
                .retain(|_, (t, _)| now.since(*t).0 < self.window_ms);
        }
        Ok(())
    }
}

/// Disremembered's named roots. `self` is the citizen, `here` the room the citizen stands
/// in, `window` and `palace` the citizen's (or, with an argument, another's: the engine
/// still shows only what the viewer may see), `room` a room by key.
pub struct Roots<'a>(pub &'a World);

impl RootResolver for Roots<'_> {
    fn resolve(&self, name: &str, arg: Option<&str>, viewer: &Viewer) -> Option<EntityId> {
        let w = self.0;
        let whose = arg.or(viewer.actor.as_deref())?;
        let citizen = || w.store.owned(whose, "citizen").next().map(|e| e.id);
        let child = |kind: &str| {
            let c = citizen()?;
            w.store.children(c).find(|e| e.kind == kind).map(|e| e.id)
        };
        match name {
            "self" => citizen(),
            "here" => w.store.entity(citizen()?).and_then(|e| e.parent),
            "window" => child("window"),
            "palace" => child("palace"),
            // F10: a dug room by its key (salt-stair-12), or any room by its name
            // ("The Salt Stair"), as `where` reads it.
            "room" => {
                let a = arg?;
                crate::disremembered::rooms::room_by_key(w, a)
                    .or_else(|| crate::disremembered::atlas::room_named(w, a))
            }
            _ => None,
        }
    }

    /// D36: a room past the breadth still has a room to show. Of the names in it,
    /// the viewer and then the fifty the world remembers best (what each holds, in
    /// the window and on the shelf; a kept name before a passing one at a tie);
    /// then everything that is not a name, oldest first, as far as the breadth goes.
    fn narrow(
        &self,
        relation: &str,
        _from: EntityId,
        matches: &[EntityId],
        limit: usize,
        viewer: &Viewer,
    ) -> Option<Vec<EntityId>> {
        if relation != "contents" {
            return None;
        }
        let w = self.0;
        let me = viewer.actor.as_deref();
        let mut names: Vec<(bool, f64, bool, EntityId)> = Vec::new();
        let mut things: Vec<EntityId> = Vec::new();
        for &id in matches {
            match w.store.entity(id) {
                Some(e) if e.kind == "citizen" => {
                    let owner = e.owner.as_deref().unwrap_or("");
                    let held = crate::disremembered::holding_of(w, owner);
                    names.push((
                        Some(owner) == me,
                        held,
                        !crate::disremembered::is_passing(w, id),
                        id,
                    ));
                }
                Some(_) => things.push(id),
                None => {}
            }
        }
        names.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then(b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal))
                .then(b.2.cmp(&a.2))
                .then(a.3.cmp(&b.3))
        });
        let mut keep: Vec<EntityId> = names
            .iter()
            .take(crate::disremembered::NAMES_SHOWN.min(limit))
            .map(|n| n.3)
            .collect();
        let room = limit - keep.len();
        // (Watch 141: a teller with 158 memories read "level 423.1" in the page's
        // row beside the world's "Level 643.82": the page sums the window it is
        // sent, and past the breadth it was sent the OLDEST hundred, so the
        // newest and largest were the ones left out.) Of a window's memories the
        // largest now are kept, as `chunks` lists them.
        if things.len() > room
            && things
                .iter()
                .all(|&id| w.store.entity(id).is_some_and(|e| e.kind == "chunk"))
        {
            let now = w.now();
            let worth = |id: EntityId| -> f64 {
                w.store
                    .read_field(id, crate::disremembered::CHUNK, "value", now)
                    .ok()
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0)
            };
            let mut by: Vec<(f64, EntityId)> = things.iter().map(|&id| (worth(id), id)).collect();
            by.sort_by(|a, b| {
                b.0.partial_cmp(&a.0)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then(a.1.cmp(&b.1))
            });
            things = by.into_iter().map(|x| x.1).collect();
        }
        keep.extend(things.into_iter().take(room));
        Some(keep)
    }

    /// D155 a: a citizen is here while its presence says so (a trace is not); the
    /// Morphos and a traveler while their own `present` says so; all else is here.
    fn present(&self, id: EntityId) -> bool {
        use crate::disremembered as d;
        let w = self.0;
        let plain = |component: &str, field: &str| -> Option<serde_json::Value> {
            match w
                .store
                .entity(id)?
                .components
                .get(component)?
                .fields
                .get(field)?
            {
                foxing_store::Field::Plain(v) => Some(v.clone()),
                _ => None,
            }
        };
        let Some(e) = w.store.entity(id) else {
            return false;
        };
        match e.kind.as_str() {
            "citizen" => plain(d::presence::PRESENCE, "here") != Some(serde_json::json!(false)),
            "morphos" | "traveler" => !e
                .components
                .keys()
                .any(|c| plain(c, "present") == Some(serde_json::json!(false))),
            _ => true,
        }
    }
}

/// Public by nature: what crossed the Gate (the invitation promises it), who arrived,
/// what was said in a room, who kept a room in memory, and the scheduler's bookkeeping.
pub(crate) fn public_kind(kind: &str) -> bool {
    kind.starts_with("gate.")
        || kind.starts_with("job.")
        || kind == crate::world::ARRIVED
        || kind == crate::disremembered::speech::SAY
        || kind == crate::disremembered::building::REMEMBERED
        || kind == crate::disremembered::presence::DEPARTED
        || kind == crate::disremembered::presence::FORGOTTEN_NAME
        || kind == crate::disremembered::mind::TIER
        || kind == crate::disremembered::mind::TAKEN
        || kind == crate::disremembered::mind::WANDERED
        || kind == crate::disremembered::mind::CONFIDED
        || kind == crate::disremembered::exchange::GIVEN
        || kind == crate::disremembered::exchange::STORY
        || kind == crate::disremembered::system::FEEDBACK
        || kind == crate::disremembered::errand::DONE
        || kind == crate::disremembered::errand::TURNED
        || kind == crate::disremembered::DIED
        || kind == crate::disremembered::memory::FADED
        || kind == crate::disremembered::kindle::BORN
        || kind == "disremembered.razed"
        || kind == crate::disremembered::building::DUG
        || kind == crate::disremembered::craft::LEFT
        || kind == crate::disremembered::craft::TOOK
        || kind == crate::disremembered::craft::DROPPED
        || kind == crate::disremembered::craft::MADE
        || kind == crate::disremembered::economy::CLOCKTOWER
        || kind == crate::disremembered::conclave::STATUTE
        || kind == crate::disremembered::conclave::SAT
        || kind == crate::disremembered::board::CENSUS
        || kind == crate::disremembered::stacks::TRICK
        // A season's turn is the world's news (and the bell of 30 November could not
        // be found in the public record to check it had rung).
        || kind == crate::disremembered::almanac::TURNED
}

/// The world's news: what is public by nature and worth sending to a session that did
/// not ask for everything (S5). Another agent's messages through the Gate and the
/// scheduler's bookkeeping are public and on the record, and no renderer draws them.
pub(crate) fn news_kind(kind: &str) -> bool {
    public_kind(kind) && !kind.starts_with("gate.") && !kind.starts_with("job.")
}

/// S13: what [`visible`] and [`redacted`] would ask the world about one event, asked
/// once when the change is announced, so that every session answers for its own
/// viewer without the world's lock. `there` is whether the entity the event names
/// can be observed; `owner` is that entity's; `fields` is who may see each field a
/// `store.component_set` carries (a field the schema does not know is nobody's).
#[derive(Debug, Clone, Default)]
pub struct Seen {
    pub there: bool,
    pub owner: Option<String>,
    pub fields: Vec<(String, foxing_store::Visibility)>,
}

/// S13: judge an event once, under the lock the announcer already holds.
pub(crate) fn seen(world: &World, now: Timestamp, e: &Event) -> Seen {
    let id = e.payload.get("id").and_then(Value::as_u64).map(EntityId);
    let there = id.is_some_and(|id| world.store.view(id, &Viewer::anonymous(), now).is_some());
    if e.kind != "store.component_set" {
        return Seen {
            there,
            ..Seen::default()
        };
    }
    let owner = id
        .and_then(|id| world.store.entity(id))
        .and_then(|en| en.owner.clone());
    let schema = world
        .store
        .registry()
        .get(e.payload["component"].as_str().unwrap_or(""));
    let fields = e
        .payload
        .get("fields")
        .and_then(Value::as_object)
        .map(|f| {
            f.keys()
                .map(|k| {
                    let v = schema
                        .and_then(|c| c.get(k))
                        .map_or(foxing_store::Visibility::Admin, |f| f.visibility);
                    (k.clone(), v)
                })
                .collect()
        })
        .unwrap_or_default();
    Seen {
        there,
        owner,
        fields,
    }
}

/// S13: [`visible`] from what was [`seen`]. The two are held together by a test.
pub(crate) fn visible_as(viewer: &Viewer, e: &Event, seen: &Seen) -> bool {
    if viewer.admin || public_kind(&e.kind) || e.kind.starts_with("store.clock_") {
        return true;
    }
    if let Some(me) = viewer.actor.as_deref() {
        if matches!(&e.actor, Actor::Citizen(a) if a == me)
            || e.payload.get("to").and_then(Value::as_str) == Some(me)
            || crate::disremembered::combat::addressed(&e.payload, me)
        {
            return true;
        }
    }
    seen.there
}

/// S13: [`redacted`] from what was [`seen`].
pub(crate) fn redacted_as(viewer: &Viewer, mut e: Event, seen: &Seen) -> Event {
    if e.kind != "store.component_set" || viewer.admin {
        return e;
    }
    let is_owner = seen.owner.is_some() && seen.owner.as_deref() == viewer.actor.as_deref();
    let in_party = seen
        .owner
        .as_deref()
        .is_some_and(|o| viewer.party.contains(o));
    if let Some(fields) = e.payload.get_mut("fields").and_then(Value::as_object_mut) {
        fields.retain(
            |k, _| match seen.fields.iter().find(|(f, _)| f == k).map(|(_, v)| *v) {
                Some(foxing_store::Visibility::Public) => true,
                Some(foxing_store::Visibility::Party) => is_owner || in_party,
                Some(foxing_store::Visibility::Owner) => is_owner,
                Some(foxing_store::Visibility::Admin) | None => false,
            },
        );
    }
    e
}

/// Which events in a slice of the log this viewer may see: their own, the driver's
/// clock events, and events on entities they can currently observe. Removed entities
/// cannot be observed, so their removal is not shown; a later pass will carry visibility
/// on the event itself.
pub(crate) fn visible(world: &World, viewer: &Viewer, now: Timestamp, e: &Event) -> bool {
    if viewer.admin {
        return true;
    }
    // Public by nature: what crossed the Gate (the invitation promises it), who arrived,
    // what was said in a room, who kept a room in memory, and the scheduler's bookkeeping.
    if public_kind(&e.kind) {
        return true;
    }
    if let (Actor::Citizen(a), Some(me)) = (&e.actor, viewer.actor.as_deref()) {
        if a == me {
            return true;
        }
    }
    if e.kind.starts_with("store.clock_") {
        return true;
    }
    // Addressed to the viewer: narrative, a reply through the Gate.
    if let (Some(to), Some(me)) = (
        e.payload.get("to").and_then(Value::as_str),
        viewer.actor.as_deref(),
    ) {
        if to == me {
            return true;
        }
    }
    // Or to the viewer among several (a line said to a room).
    if viewer
        .actor
        .as_deref()
        .is_some_and(|me| crate::disremembered::combat::addressed(&e.payload, me))
    {
        return true;
    }
    match e.payload.get("id").and_then(Value::as_u64) {
        Some(id) => world.store.view(EntityId(id), viewer, now).is_some(),
        None => false,
    }
}

/// S14: the observations kept to be shared, by query and root: the log's head each
/// was run at, the reply, whom it serves and the entities it covers; and what has
/// changed since, so that a kept run is used for as long as nothing in it has.
#[derive(Default)]
pub struct Rooms {
    kept: std::collections::HashMap<(String, u64), Kept>,
    /// The entities each announced event touched, by its place in the log.
    changes: std::collections::VecDeque<(u64, Vec<u64>)>,
    /// Nothing run before this place in the log is trusted: the changes between
    /// were not all told (the first announcement, a gap too wide to carry).
    floor: u64,
}

struct Kept {
    at: u64,
    reply: Value,
    sharing: foxing_query::Sharing,
    ids: std::collections::HashSet<u64>,
}

/// How many announced changes are remembered; a run older than these is run again.
const CHANGES_KEPT: usize = 50_000;

impl Rooms {
    /// A change was announced: the events it carried, or none when it carried only
    /// the head (then every kept run is too old to trust).
    pub(crate) fn changed(&mut self, events: &[std::sync::Arc<Event>], head: u64) {
        if events.is_empty() || self.floor == u64::MAX {
            self.floor = head;
            self.changes.clear();
        }
        for e in events {
            let ids = touched(e);
            if !ids.is_empty() {
                self.changes.push_back((e.seq.0, ids));
            }
        }
        while self.changes.len() > CHANGES_KEPT {
            if let Some((seq, _)) = self.changes.pop_front() {
                self.floor = self.floor.max(seq);
            }
        }
    }

    /// Nobody was listening, so nothing was read: what is kept cannot be trusted
    /// until the next announcement says where the log stands.
    pub(crate) fn unheard(&mut self) {
        self.floor = u64::MAX;
        self.changes.clear();
        self.kept.clear();
    }

    /// Whether a run at `at` covering `ids` still stands: nothing announced since
    /// has touched anything in it.
    fn stands(&self, at: u64, ids: &std::collections::HashSet<u64>) -> bool {
        at >= self.floor
            && self
                .changes
                .iter()
                .rev()
                .take_while(|(seq, _)| *seq > at)
                .all(|(_, touched)| touched.iter().all(|id| !ids.contains(id)))
    }
}

/// The entities an event concerns: the one it names, its parent, where it came from.
pub(crate) fn touched(e: &Event) -> Vec<u64> {
    let mut out = Vec::new();
    for key in ["id", "parent", "from"] {
        if let Some(v) = e.payload.get(key).and_then(Value::as_u64) {
            out.push(v);
        }
    }
    out
}

/// The entities an observation covers: every node in it, and each one's parent.
pub(crate) fn ids_of(node: &Value, out: &mut std::collections::HashSet<u64>) {
    if let Some(id) = node["id"].as_u64() {
        out.insert(id);
    }
    if let Some(p) = node["parent"].as_u64() {
        out.insert(p);
    }
    if let Some(rels) = node["relations"].as_object() {
        for v in rels.values() {
            match v {
                Value::Array(items) => items.iter().for_each(|n| ids_of(n, out)),
                Value::Object(_) => ids_of(v, out),
                _ => {}
            }
        }
    }
}

impl World {
    /// S14: the observation `viewer` would get from [`World::observe`], from one run
    /// shared by everyone it serves: a room is run once for each change to it, not
    /// once for each session standing in it. `None` when this viewer must be
    /// answered on their own (an administrator, a query for events, something of
    /// theirs in view that a stranger is not shown, a room past its breadth), or
    /// when the query fails and the ordinary run should say why.
    pub fn observe_shared(
        &self,
        viewer: &Viewer,
        kind: ActorKind,
        req: &Request,
        limits: &Limits,
        rooms: &std::sync::Mutex<Rooms>,
    ) -> Option<Value> {
        if viewer.admin || req.after.is_some() {
            return None;
        }
        let root = match &req.query.root {
            foxing_query::Root::Entity(id) => *id,
            foxing_query::Root::Named { name, arg } => {
                foxing_query::RootResolver::resolve(&Roots(self), name, arg.as_deref(), viewer)?
            }
        };
        let head = self
            .log
            .head(&self.id)
            .ok()
            .flatten()
            .map(|s| s.0)
            .unwrap_or(0);
        let key = (
            format!(
                "{}{}",
                serde_json::to_string(&req.query).ok()?,
                req.commands
            ),
            root.0,
        );
        let mut rooms = rooms.lock().ok()?;
        if let Some(k) = rooms.kept.get(&key) {
            if k.at == head || rooms.stands(k.at, &k.ids) {
                return k.sharing.serves(viewer).then(|| {
                    let mut reply = k.reply.clone();
                    reply["cursor"] = Value::from(head);
                    reply
                });
            }
        }
        // A signed-in viewer who owns nothing and is in no party.
        let stranger = Viewer::actor("\u{1}");
        let (observation, sharing) = foxing_query::observe_shared(
            &self.store,
            &stranger,
            self.now(),
            &req.query,
            root,
            &Roots(self),
            limits,
        )
        .ok()?;
        let commands = if req.commands {
            self.commands_for(kind)
                .iter()
                .map(|s| s.verb().to_string())
                .collect()
        } else {
            Vec::new()
        };
        let reply = serde_json::to_value(Observed {
            observation,
            commands,
            cursor: head,
            events: Vec::new(),
        })
        .ok()?;
        let serves = sharing.serves(viewer);
        if rooms.kept.len() > 4_000 {
            let floor = head.saturating_sub(5_000);
            rooms.kept.retain(|_, k| k.at >= floor);
        }
        let mut ids = std::collections::HashSet::new();
        ids_of(&reply["root"], &mut ids);
        rooms.kept.insert(
            key,
            Kept {
                at: head,
                reply: reply.clone(),
                sharing,
                ids,
            },
        );
        serves.then_some(reply)
    }

    /// Run an observation for `viewer`, who acts as `kind`.
    pub fn observe(
        &self,
        viewer: &Viewer,
        kind: ActorKind,
        req: &Request,
        limits: &Limits,
    ) -> Result<Observed, QueryError> {
        let now = self.now();
        let observation = observe(&self.store, viewer, now, &req.query, &Roots(self), limits)?;
        let commands = if req.commands {
            self.commands_for(kind)
                .iter()
                .map(|s| s.verb().to_string())
                .collect()
        } else {
            Vec::new()
        };
        let cursor = self
            .log
            .head(&self.id)
            .ok()
            .flatten()
            .map(|s| s.0)
            .unwrap_or(0);
        let events = match req.after {
            Some(after) if after < cursor => self
                .log
                .read(&self.id, Cursor { after }, 200)
                .unwrap_or_default()
                .into_iter()
                .filter(|e| visible(self, viewer, now, e))
                .map(|e| redacted(self, viewer, e))
                .collect(),
            _ => Vec::new(),
        };
        Ok(Observed {
            observation,
            commands,
            cursor,
            events,
        })
    }
}

/// An event with the fields this viewer may not see removed. A `store.component_set`
/// carries every field it set, and some are the owner's or the operator's (a
/// passphrase hash is the operator's: no one else, the owner included, needs it). The
/// schema says who sees what; the entity says who owns it; what is left is what the
/// viewer would get from `view`. Other event kinds carry no component fields and pass
/// through.
pub(crate) fn redacted(world: &World, viewer: &Viewer, mut e: Event) -> Event {
    if e.kind != "store.component_set" {
        return e;
    }
    let component = e.payload["component"].as_str().unwrap_or("").to_string();
    let owner = e.payload["id"]
        .as_u64()
        .and_then(|id| world.store.entity(EntityId(id)))
        .and_then(|en| en.owner.clone());
    let is_owner = owner.is_some() && owner.as_deref() == viewer.actor.as_deref();
    let in_party = owner.as_deref().is_some_and(|o| viewer.party.contains(o));
    let schema = world.store.registry().get(&component);
    let keep = |field: &str| -> bool {
        if viewer.admin {
            return true;
        }
        let Some(f) = schema.and_then(|c| c.get(field)) else {
            return false;
        };
        match f.visibility {
            foxing_store::Visibility::Public => true,
            foxing_store::Visibility::Party => is_owner || in_party,
            foxing_store::Visibility::Owner => is_owner,
            foxing_store::Visibility::Admin => false,
        }
    };
    if let Some(fields) = e.payload.get_mut("fields").and_then(Value::as_object_mut) {
        fields.retain(|k, _| keep(k));
    }
    e
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_budget_is_a_window_per_actor() {
        let mut b = Budget::new(3, 1000);
        let t = Timestamp(0);
        for _ in 0..3 {
            b.spend("dave", t).unwrap();
        }
        assert_eq!(
            b.spend("dave", Timestamp(400)),
            Err(QueryError::OverBudget {
                retry_after_ms: 600
            })
        );
        b.spend("tyler", Timestamp(400)).unwrap();
        b.spend("dave", Timestamp(1000)).unwrap();
    }
}
