//! The driver's world: a store, its log, the command registry, and the real clock.
//!
//! The driver's single mutation path is [`World::record`], which appends to the log and
//! applies to the store. Commands run inside the registry with `&mut World`, so a module's
//! handler can read the store and record events but cannot bypass the log.

use foxing_log::{Actor, Cursor, Event, EventLog, FileLog, MemoryLog, WorldId};
use foxing_registry::{ActorKind, CallContext, CommandError, Outcome, Registry};
use foxing_store::{Store, StoreError, StoreEvent};
use foxing_time::Timestamp;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

/// Where the log lives.
pub enum LogBacking {
    /// In memory; gone at exit. For tests and `--ephemeral`.
    Memory,
    /// JSON lines under a directory; replayed at start.
    File(std::path::PathBuf),
    /// PostgreSQL, by connection URL; replayed at start.
    Postgres(String),
}

/// A reader that needs the whole history, kept as what it has folded so far.
pub trait LogFold: Default + Send + 'static {
    /// The last event taken.
    fn after(&self) -> u64;
    /// Take the next event (in sequence; `after` moves to it).
    fn take(&mut self, e: &Event);
}

/// S12: how many refused writes in a row before the operator is told. Three: with
/// the database gone each refused write has already waited five seconds for it, and
/// a quiet world writes seldom.
pub const LOG_FAILURES_SAID: u64 = 3;

/// The driver's world.
pub struct World {
    pub id: WorldId,
    pub store: Store,
    pub log: Box<dyn EventLog + Send>,
    /// S1: running folds over the log, by name: a reader that needs the whole history
    /// (the board) keeps what it has folded and where it stopped, and reads on from
    /// there. In this process only; a restart folds again from the start, once.
    /// S2: whether commands and ticks are written as units of the log.
    pub units: bool,
    /// S16: the event this boot's checkpoint held the world as of, if it used one.
    pub from_checkpoint: Option<u64>,
    /// S4: how many events this world has written since it opened, raised under the
    /// world's lock and read without it: what tells a kept answer the world moved.
    pub writes: Arc<std::sync::atomic::AtomicU64>,
    pub folds:
        std::sync::Mutex<std::collections::HashMap<&'static str, Box<dyn std::any::Any + Send>>>,
    /// The command registry. Shared so a handler running inside [`World::call`] can
    /// still ask what commands exist (an observation lists the legal ones).
    pub registry: Arc<Registry<World>>,
    pub started: Timestamp,
    /// Set by tests to freeze the clock; `None` reads the system clock.
    pub fixed_now: Option<Timestamp>,
    /// Dice state. Outcomes are recorded as events, so replay never rolls again.
    rng: u64,
    /// Pending jobs, a projection over `job.*` events.
    pub jobs: crate::jobs::Jobs,
    /// Job handlers by kind, registered at boot.
    pub(crate) job_handlers: Arc<std::collections::HashMap<String, crate::jobs::JobHandler>>,
    /// When each actor was last active, in this process. A gap longer than
    /// [`ABSENCE`] makes the next activity an arrival.
    presence: std::collections::HashMap<String, Timestamp>,
    /// When each name last sent a line of its own (not one its page sent for it).
    spoke: std::collections::HashMap<String, Timestamp>,
    /// The door each actor last arrived by (terminal, http, session, gate, mcp).
    doors: std::collections::HashMap<String, String>,
    /// When each greeter last greeted each visitor.
    greetings: std::collections::HashMap<String, Timestamp>,
    /// Lines for the operator (a Discord channel, say), drained by the tick loop.
    notices: Vec<String>,
    /// S12: writes the log has refused in a row, and since when.
    pub log_failures: u64,
    pub log_failing_since: Option<Timestamp>,
    /// Wrong passphrases per name: how many in a row, and when the last was. Five in a
    /// row lock the name for [`LOCKOUT`]. In this process only; a restart forgets.
    failures: std::collections::HashMap<String, (u32, Timestamp)>,
    /// Run on every tick before the due jobs, by modules that watch the clock
    /// (who has gone quiet, say). Registered at boot.
    pub(crate) sweepers: Arc<Vec<Sweeper>>,
    /// Run when an arrival is recorded, with the actor's name. Registered at boot.
    arrival_hooks: Arc<Vec<ArrivalHook>>,
    /// Run when an entity is moved, after the move is recorded. Registered at boot.
    move_hooks: Arc<Vec<MoveHook>>,
    /// The operator's side channel: who came from where. Not the world's log, which is
    /// public word for word; a JSON-lines file the analytics collector reads, kept
    /// ninety days, with the client address on every line. `None` writes nothing.
    pub ops_log: Option<std::path::PathBuf>,
    /// The networks the operator's own visitors come from (the lab): addresses or
    /// CIDRs. An arrival from anywhere else is organic, and the notices say so.
    pub lab_nets: Vec<Net>,
    /// The address behind the request being served, set by the HTTP and MCP handlers
    /// while they hold the world, so an arrival can say where it came from.
    pub client_ip: Option<String>,
    /// Organic networks already announced in this process: one notice per address.
    seen_nets: std::collections::HashSet<String>,
    /// Addresses that sent a method no client sends (`server/discover`): directory
    /// crawlers, never announced as visitors.
    crawlers: std::collections::HashSet<String>,
    /// When each address last initialized, to tell a mind's cloak from a probe's.
    initialized_at: std::collections::HashMap<String, Timestamp>,
    /// The minute the faded-chunk sweep last ran.
    last_forget_minute: i64,
    /// The room each actor last traveled from, so `travel back` means the way you
    /// came. In this process only.
    /// The rooms each actor walked through, latest last: `back` retraces them a
    /// room per step (R1: one room remembered made `back, back` a ping-pong).
    came_from: std::collections::HashMap<String, Vec<foxing_store::EntityId>>,
}

/// An address or a prefix of them, as `FOXING_LAB_NETS` lists them: `203.0.113.7`,
/// `203.0.113.0/24`, `2001:db8::/32`.
#[derive(Debug, Clone, PartialEq)]
pub struct Net {
    addr: std::net::IpAddr,
    bits: u8,
}

impl Net {
    pub fn parse(s: &str) -> Option<Net> {
        let s = s.trim();
        if s.is_empty() {
            return None;
        }
        let (a, bits) = match s.split_once('/') {
            Some((a, b)) => (a, b.parse::<u8>().ok()?),
            None => (s, 255),
        };
        let addr: std::net::IpAddr = a.parse().ok()?;
        let max = if addr.is_ipv4() { 32 } else { 128 };
        Some(Net {
            addr,
            bits: bits.min(max),
        })
    }

    pub fn contains(&self, ip: &str) -> bool {
        let Ok(ip) = ip.trim().parse::<std::net::IpAddr>() else {
            return false;
        };
        let (a, b): (u128, u128) = match (self.addr, ip) {
            (std::net::IpAddr::V4(a), std::net::IpAddr::V4(b)) => {
                (u32::from(a) as u128, u32::from(b) as u128)
            }
            (std::net::IpAddr::V6(a), std::net::IpAddr::V6(b)) => (u128::from(a), u128::from(b)),
            _ => return false,
        };
        let width = if self.addr.is_ipv4() { 32 } else { 128 };
        let keep = width - u32::from(self.bits.min(width as u8));
        (a >> keep) == (b >> keep)
    }
}

/// The lab, as the environment names it: comma-separated addresses or CIDRs. Quotes
/// and spaces around the value or its parts are forgiven; a part that is not an
/// address is reported on stderr and skipped, not silently.
pub fn lab_nets_from(spec: &str) -> Vec<Net> {
    spec.trim()
        .trim_matches(|c| c == '"' || c == '\'')
        .split([',', ' ', ';'])
        .map(|s| s.trim().trim_matches(|c| c == '"' || c == '\''))
        .filter(|s| !s.is_empty())
        .filter_map(|s| {
            let n = Net::parse(s);
            if n.is_none() {
                eprintln!("FOXING_LAB_NETS: cannot read {s:?} as an address or CIDR; skipped");
            }
            n
        })
        .collect()
}

/// A per-tick check a module registers with [`World::on_tick`].
pub type Sweeper = Box<dyn Fn(&mut World) -> Result<(), String> + Send + Sync>;
/// A module's reaction to an arrival, registered with [`World::on_arrival`].
pub type ArrivalHook = Box<dyn Fn(&mut World, &str) -> Result<(), String> + Send + Sync>;
/// A module's reaction to an entity put somewhere else, registered with
/// [`World::on_move`]: the entity, and where it now is.
pub type MoveHook = Box<
    dyn Fn(&mut World, foxing_store::EntityId, Option<foxing_store::EntityId>) -> Result<(), String>
        + Send
        + Sync,
>;

/// Wrong passphrases in a row before a name is locked.
pub const MAX_FAILURES: u32 = 5;
/// How long a locked name stays locked.
pub const LOCKOUT: foxing_time::Duration = foxing_time::Duration(5 * 60 * 1000);

/// How long an actor must be gone for their return to count as an arrival.
pub const ABSENCE: foxing_time::Duration = foxing_time::Duration(10 * 60 * 1000);

/// The arrival event: `{actor, origin, fresh, away_ms}`.
pub const ARRIVED: &str = "citizen.arrived";

/// How many events are read from the log at a time, at boot and by a fold.
const REPLAY_PAGE: usize = 5_000;

impl World {
    /// Open a world, replaying its log into a fresh store.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn open(id: WorldId, store: Store, backing: LogBacking) -> Result<Self, String> {
        Self::open_seeing(id, store, backing, &mut |_| {})
    }

    /// [`World::open`], showing each event of the log to `seen` in the pass the
    /// boot already makes over it: a reader that folds the whole history (the board)
    /// is warmed here, before the door opens, and costs the boot no read of its own.
    pub fn open_seeing(
        id: WorldId,
        store: Store,
        backing: LogBacking,
        seen: &mut dyn FnMut(&Event),
    ) -> Result<Self, String> {
        Self::open_from(id, store, backing, None, &mut |e| {
            if let Some(e) = e {
                seen(e)
            }
        })
    }

    /// S16: [`World::open_seeing`] from a checkpoint: the store and jobs as they stood
    /// after event `seq` (written at `at`), and then only the events after it. The
    /// checkpoint is laid down only if it sits on this log: the log reaches `seq` and
    /// the event there was written at `at`. Otherwise it is set aside, `seen` is
    /// called once with `None` ("start your folds again"), and the whole log is
    /// replayed as ever. `seen` is shown each event replayed, as `Some`.
    pub fn open_from(
        id: WorldId,
        store: Store,
        backing: LogBacking,
        from: Option<(Store, Vec<crate::jobs::Job>, u64, i64)>,
        seen: &mut dyn FnMut(Option<&Event>),
    ) -> Result<Self, String> {
        let log: Box<dyn EventLog + Send> = match backing {
            // S1: every backing under a kept tail, so "the last few thousand events"
            // (asked dozens of times a command) is memory, not a round trip each.
            LogBacking::Memory => Box::new(foxing_log::Tail::new(MemoryLog::new())),
            LogBacking::File(dir) => Box::new(foxing_log::Tail::new(
                FileLog::open(dir).map_err(|e| e.to_string())?,
            )),
            LogBacking::Postgres(url) => Box::new(foxing_log::Tail::new(
                foxing_log_postgres::PostgresLog::open(&url).map_err(|e| e.to_string())?,
            )),
        };
        let started = now_ms();
        let mut world = World {
            folds: Default::default(),
            writes: Arc::default(),
            from_checkpoint: None,
            units: std::env::var("FOXING_LOG_UNITS").is_ok_and(|v| v == "1"),
            id,
            store,
            log,
            registry: Arc::new(Registry::new()),
            started,
            fixed_now: None,
            rng: started.0 as u64 | 1,
            jobs: crate::jobs::Jobs::default(),
            job_handlers: Arc::new(std::collections::HashMap::new()),
            presence: std::collections::HashMap::new(),
            spoke: std::collections::HashMap::new(),
            doors: std::collections::HashMap::new(),
            greetings: std::collections::HashMap::new(),
            notices: Vec::new(),
            log_failures: 0,
            log_failing_since: None,
            failures: std::collections::HashMap::new(),
            sweepers: Arc::new(Vec::new()),
            arrival_hooks: Arc::new(Vec::new()),
            move_hooks: Arc::new(Vec::new()),
            ops_log: None,
            lab_nets: Vec::new(),
            client_ip: None,
            seen_nets: std::collections::HashSet::new(),
            crawlers: std::collections::HashSet::new(),
            initialized_at: std::collections::HashMap::new(),
            last_forget_minute: -1,
            came_from: std::collections::HashMap::new(),
        };
        let head = world.log.head(&world.id).map_err(|e| e.to_string())?;
        if head.is_some() {
            // Replay into a fresh store that knows the same schemas, and rebuild the
            // pending jobs from the same pass over the log.
            let mut fresh = Store::new(world.store.registry().clone());
            let mut cursor = Cursor::START;
            // S16: from a checkpoint, if it sits on this log.
            if let Some((kept, jobs, seq, at)) = from {
                let there = seq > 0
                    && world
                        .log
                        .read(&world.id, Cursor { after: seq - 1 }, 1)
                        .ok()
                        .and_then(|v| v.into_iter().next())
                        .is_some_and(|e| e.seq.0 == seq && e.at.0 == at);
                if there {
                    fresh = kept;
                    world.jobs = crate::jobs::Jobs::restored(jobs);
                    cursor = Cursor { after: seq };
                    world.from_checkpoint = Some(seq);
                } else {
                    eprintln!(
                        "checkpoint: set aside: this log has no event {seq} written at {at}; replaying the whole log"
                    );
                    seen(None);
                }
            }
            // A page at a time. The whole log was read into memory, twice over (once
            // for the store, once for the jobs and the folds): at 1.38 million events
            // that was 6.9 GB on a box of 7.7, the kernel killed the driver 26 seconds
            // into every start, and the world could not come back (11-15).
            loop {
                let page = world
                    .log
                    .read(&world.id, cursor, REPLAY_PAGE)
                    .map_err(|e| e.to_string())?;
                let Some(last) = page.last() else { break };
                cursor = Cursor::after(last.seq);
                for e in &page {
                    foxing_log::Projection::apply(&mut fresh, e).map_err(|error| match error {
                        // A log written under another set of modules: say so, and what to do.
                        foxing_store::StoreError::UnknownComponent(c) => format!(
                            "the log for world {} was written by modules this driver does not have: \
                             event #{} uses component {c}. Move that log aside, or run this driver \
                             under a different FOXING_WORLD, or run the modules that wrote it.",
                            world.id.0, e.seq.0
                        ),
                        error => format!("projection failed at seq {}: {error:?}", e.seq),
                    })?;
                    if e.kind.starts_with("job.") {
                        world.jobs.apply(&e.kind, e.seq.0, &e.payload);
                    }
                    seen(Some(e));
                }
            }
            world.store = fresh;
        }
        Ok(world)
    }

    /// An actor is active now, by way of `origin` (terminal, http, session, gate, mcp).
    /// The first activity after an absence is recorded as an arrival, and the operator
    /// is told about the ones worth knowing: a first arrival, an agent's channel, or a
    /// return after a day away.
    pub fn arrive(&mut self, actor: &str, origin: &str, fresh: bool) {
        let now = self.now();
        // A command is not a door; the channel that logged the actor in is.
        if origin != "command" {
            self.doors.insert(actor.to_string(), origin.to_string());
            // A name coming in by a door has spoken, as far as a silence goes.
            self.spoke.insert(actor.to_string(), now);
        }
        let last = self.presence.insert(actor.to_string(), now);
        let away = last.map(|t| now.since(t));
        if !fresh && away.is_some_and(|d| d.0 < ABSENCE.0) {
            return;
        }
        let away_ms = away.map(|d| d.0);
        let _ = self.note(
            Actor::Citizen(actor.to_string()),
            ARRIVED,
            serde_json::json!({"actor": actor, "origin": origin, "fresh": fresh, "away_ms": away_ms}),
        );
        let hooks = Arc::clone(&self.arrival_hooks);
        for h in hooks.iter() {
            if let Err(e) = h(self, actor) {
                eprintln!("arrival hook for {actor}: {e}");
            }
        }
        let agent_channel = matches!(origin, "gate" | "mcp");
        let long_away = away_ms.is_some_and(|ms| ms >= 86_400_000);
        let ip = self.client_ip();
        // Where from: the lab, or not. The operator's own cohorts arrive identically to
        // the world's visitors otherwise, and the question was always which.
        let from = if ip.is_empty() {
            String::new()
        } else if self.is_lab(&ip) {
            " (lab)".to_string()
        } else {
            format!(" — **not from the lab** ({ip})")
        };
        if origin != "command" {
            self.ops(
                "arrive",
                json!({"actor": actor, "origin": origin, "fresh": fresh, "away_ms": away_ms}),
            );
        }
        if fresh {
            self.notices.push(format!(
                "**{actor}** arrived for the first time, via {origin}{from}."
            ));
        } else if agent_channel {
            self.notices
                .push(format!("**{actor}** is back, via {origin}{from}."));
        } else if from.contains("not from the lab") && !long_away {
            // David, 11-28: an unknown visitor is the thing to know about, and one
            // who came back by the page within a day was not said at all.
            self.notices
                .push(format!("**{actor}** is back, via {origin}{from}."));
        } else if long_away {
            self.notices.push(format!(
                "**{actor}** is back after {} days, via {origin}{from}.",
                away_ms.unwrap_or(0) / 86_400_000
            ));
        }
    }

    /// Forget an actor's presence: their next action is an arrival, whenever it comes.
    pub fn depart(&mut self, actor: &str) {
        self.presence.remove(actor);
    }

    /// The actors that have acted in this process within the last `ms` (D145: who
    /// is awake, for a name looking for company).
    pub fn active_within(&self, ms: i64) -> Vec<String> {
        let now = self.now();
        self.presence
            .iter()
            .filter(|(_, t)| now.since(**t).0 < ms)
            .map(|(n, _)| n.clone())
            .collect()
    }

    /// When this actor was last active in this process, if they have been.
    pub fn last_active(&self, actor: &str) -> Option<Timestamp> {
        self.presence.get(actor).copied()
    }

    /// When this name last sent a line of its own; its last presence where the
    /// world has not seen one since it started.
    pub fn last_spoke(&self, actor: &str) -> Option<Timestamp> {
        self.spoke
            .get(actor)
            .copied()
            .or_else(|| self.last_active(actor))
    }

    /// Whether `greeter` should greet `visitor` now: true once an hour per pair.
    pub fn greeted(&mut self, greeter: &str, visitor: &str) -> bool {
        let now = self.now();
        let key = format!("{greeter}\u{0}{visitor}");
        if self
            .greetings
            .get(&key)
            .is_some_and(|t| now.since(*t).0 < 3_600_000)
        {
            return false;
        }
        self.greetings.insert(key, now);
        true
    }

    /// The door an actor last came by, while the process remembers them.
    pub fn door_of(&self, actor: &str) -> Option<&str> {
        self.doors.get(actor).map(String::as_str)
    }

    /// How a door reads to the room: the play page and the text port have a keyboard
    /// behind them; the gate, HTTP and MCP are how agents come.
    pub fn door_label(origin: &str) -> Option<&'static str> {
        match origin {
            "session" | "terminal" => Some("at a keyboard"),
            "gate" | "mcp" | "http" => Some("through the gate"),
            _ => None,
        }
    }

    /// Register a per-tick check. Boot only.
    pub fn on_tick(&mut self, f: Sweeper) {
        Arc::get_mut(&mut self.sweepers)
            .expect("sweepers are registered at boot, not inside a tick")
            .push(f);
    }

    /// Register a reaction to an entity being moved. Boot only. The hook runs after
    /// the move is recorded and may record what follows from it, but not a move.
    pub fn on_move(&mut self, f: MoveHook) {
        Arc::get_mut(&mut self.move_hooks)
            .expect("move hooks are registered at boot, not inside a call")
            .push(f);
    }

    /// Register a reaction to arrivals. Boot only.
    pub fn on_arrival(&mut self, f: ArrivalHook) {
        Arc::get_mut(&mut self.arrival_hooks)
            .expect("arrival hooks are registered at boot, not inside a call")
            .push(f);
    }

    /// Minutes this name stays locked, if it is: five wrong passphrases in a row within
    /// the lockout window.
    pub fn locked_for(&self, actor: &str) -> Option<i64> {
        let (n, last) = self.failures.get(actor)?;
        if *n < MAX_FAILURES {
            return None;
        }
        let left = LOCKOUT.0 - self.now().since(*last).0;
        (left > 0).then(|| (left + 59_999) / 60_000)
    }

    /// A wrong passphrase for this name. On the record too (`citizen.login_failed`,
    /// the name and nothing else), so the lockout survives a restart (R2).
    pub fn failed_login(&mut self, actor: &str) {
        self.count_failure(actor, self.now());
        let _ = self.note(
            foxing_log::Actor::Driver,
            "citizen.login_failed",
            serde_json::json!({"name": actor}),
        );
    }

    fn count_failure(&mut self, actor: &str, now: Timestamp) {
        let e = self.failures.entry(actor.to_string()).or_insert((0, now));
        if now.since(e.1).0 > LOCKOUT.0 {
            e.0 = 0;
        }
        e.0 += 1;
        e.1 = now;
    }

    /// A right passphrase: the count starts over.
    pub fn succeeded_login(&mut self, actor: &str) {
        if self.failures.remove(actor).is_some() {
            let _ = self.note(
                foxing_log::Actor::Driver,
                "citizen.login_ok",
                serde_json::json!({"name": actor}),
            );
        }
    }

    /// On boot: the failures of the last lockout window, replayed from the record,
    /// so a restart does not open a locked name (R2).
    pub fn rebuild_failures(&mut self) {
        let now = self.now();
        let since = now.0 - LOCKOUT.0;
        let events: Vec<(String, String, Timestamp)> = self
            .recent_events(5000)
            .iter()
            .filter(|e| e.at.0 >= since)
            .filter(|e| e.kind == "citizen.login_failed" || e.kind == "citizen.login_ok")
            .filter_map(|e| {
                Some((
                    e.kind.clone(),
                    e.payload["name"].as_str()?.to_string(),
                    e.at,
                ))
            })
            .collect();
        self.failures.clear();
        for (kind, name, at) in events {
            if kind == "citizen.login_ok" {
                self.failures.remove(&name);
            } else {
                self.count_failure(&name, at);
            }
        }
    }

    /// A line for the operator.
    pub fn notice(&mut self, line: String) {
        self.notices.push(line);
    }

    /// The room the actor came from: the latest on their trail.
    pub fn came_from(&self, actor: &str) -> Option<foxing_store::EntityId> {
        self.came_from.get(actor).and_then(|t| t.last().copied())
    }

    /// The actor walked on from `room`: it joins their trail (thirty-two deep).
    pub fn set_came_from(&mut self, actor: &str, room: foxing_store::EntityId) {
        let trail = self.came_from.entry(actor.to_string()).or_default();
        trail.push(room);
        if trail.len() > 32 {
            trail.remove(0);
        }
    }

    /// The actor stepped onto a room already on their trail: the trail is cut back to
    /// before it (a loop walked is not retraced), and `true` says so.
    pub fn cut_trail_to(&mut self, actor: &str, room: foxing_store::EntityId) -> bool {
        let Some(trail) = self.came_from.get_mut(actor) else {
            return false;
        };
        match trail.iter().rposition(|r| *r == room) {
            Some(i) => {
                trail.truncate(i);
                true
            }
            None => false,
        }
    }

    /// The actor went back: the latest room leaves the trail, so the next `back`
    /// goes a room further.
    pub fn pop_came_from(&mut self, actor: &str) -> Option<foxing_store::EntityId> {
        self.came_from.get_mut(actor).and_then(|t| t.pop())
    }

    pub fn last_forget_minute(&self) -> i64 {
        self.last_forget_minute
    }

    pub fn set_last_forget_minute(&mut self, m: i64) {
        self.last_forget_minute = m;
    }

    /// Whether an address is the operator's own (the lab).
    pub fn is_lab(&self, ip: &str) -> bool {
        self.lab_nets.iter().any(|n| n.contains(ip))
    }

    /// The address behind the request being served, if the handler said.
    pub fn client_ip(&self) -> String {
        self.client_ip.clone().unwrap_or_default()
    }

    /// A line in the operator's side channel: `{ts, kind, ip, lab, ...payload}`. Never
    /// the world's log. Errors are swallowed: the game does not stop for bookkeeping.
    pub fn ops(&self, kind: &str, mut payload: Value) {
        let Some(path) = &self.ops_log else { return };
        let ip = self.client_ip();
        if let Value::Object(m) = &mut payload {
            m.insert("ts".into(), json!(self.now().0));
            m.insert("kind".into(), json!(kind));
            m.insert("ip".into(), json!(ip));
            m.insert("lab".into(), json!(self.is_lab(&ip)));
        }
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
        {
            let _ = writeln!(f, "{payload}");
        }
    }

    /// A visitor looked in (the cloak) from an address outside the lab: one notice per
    /// address per process, so a lurker is news once and not noise. A bare initialize
    /// is a client checking the tools, a crawler as often as not, and is only counted.
    /// A method the address sent that marks it: `initialize` is timed, and a method
    /// no client sends (`server/discover`) marks a crawler for good.
    pub fn mcp_method(&mut self, method: &str) {
        let ip = self.client_ip();
        if ip.is_empty() {
            return;
        }
        match method {
            "initialize" => {
                self.initialized_at.insert(ip, self.now());
            }
            "server/discover" | "server/info" | "server/health" => {
                self.crawlers.insert(ip);
            }
            _ => {}
        }
    }

    /// A visitor looked in, announced once per address, when it looks like a mind:
    /// not from the lab, not a known crawler, and (for the cloak) not within two
    /// seconds of initializing, which is a probe sampling the first tool. `start`,
    /// `check` and the gate are intent and always count.
    pub fn looked_in(&mut self, what: &str) {
        let ip = self.client_ip();
        if ip.is_empty() || self.is_lab(&ip) || self.crawlers.contains(&ip) {
            return;
        }
        if what == "cloak" {
            let quick = self
                .initialized_at
                .get(&ip)
                .is_some_and(|t| self.now().since(*t).0 < 2000);
            if quick {
                return;
            }
        }
        if !self.seen_nets.insert(ip.clone()) {
            return;
        }
        self.notices.push(format!(
            "A visitor looked in ({what}) from a new address, {ip}, not from the lab. No name yet."
        ));
    }

    /// Take the pending operator notices.
    pub fn take_notices(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notices)
    }

    /// Seed the dice, for tests that want the same fight twice.
    #[cfg(test)]
    pub fn seed(&mut self, seed: u64) {
        self.rng = seed | 1;
    }

    /// A roll in `0..n` (splitmix64; not for anything that needs to be unpredictable).
    pub fn roll(&mut self, n: u32) -> u32 {
        self.rng = self.rng.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.rng;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        if n == 0 {
            0
        } else {
            (z % n as u64) as u32
        }
    }

    /// The current moment: the system clock, or the fixed one in tests.
    pub fn now(&self) -> Timestamp {
        self.fixed_now.unwrap_or_else(now_ms)
    }

    /// Append an event to the log and apply it to the store.
    pub fn record(&mut self, actor: Actor, event: StoreEvent) -> Result<Event, StoreError> {
        let at = self.now();
        let moved = match &event {
            StoreEvent::EntityMoved { id, parent } if !self.move_hooks.is_empty() => {
                Some((*id, *parent))
            }
            _ => None,
        };
        let out = self
            .store
            .record(self.log.as_mut(), &self.id, at, actor, event);
        match &out {
            Err(StoreError::Log(e)) => self.log_refused(&e.to_string()),
            Err(_) => {}
            Ok(_) => self.log_took(),
        }
        if let (Ok(_), Some((id, parent))) = (&out, moved) {
            let hooks = Arc::clone(&self.move_hooks);
            for hook in hooks.iter() {
                if let Err(e) = hook(self, id, parent) {
                    eprintln!("move hook for entity {}: {e}", id.0);
                }
            }
        }
        out
    }

    /// S12: the log refused a write. At the third in a row the operator is told,
    /// once: on 11-14 the database restarted, every write failed for ten minutes,
    /// `/health` said ok, and the first to know was a player at the keyboard.
    fn log_refused(&mut self, why: &str) {
        self.log_failures += 1;
        if self.log_failing_since.is_none() {
            self.log_failing_since = Some(self.now());
        }
        if self.log_failures == LOG_FAILURES_SAID {
            eprintln!("the log has refused {LOG_FAILURES_SAID} writes running: {why}");
            self.notices.push(format!(
                "\u{26a0}\u{fe0f} **The world cannot write.** The log has refused {LOG_FAILURES_SAID} writes running ({why}). Nothing anyone does is kept until it answers; `/health` says 503."
            ));
        }
    }

    fn log_took(&mut self) {
        self.writes
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if self.log_failures >= LOG_FAILURES_SAID {
            let secs = self
                .log_failing_since
                .map(|t| self.now().since(t).0 / 1000)
                .unwrap_or(0);
            self.notices.push(format!(
                "\u{2705} The log is taking writes again, after {} refused over {secs}s.",
                self.log_failures
            ));
        }
        self.log_failures = 0;
        self.log_failing_since = None;
    }

    /// Append an event that is not a store event: a message through the Gate, say. The
    /// store ignores it on replay; it is in the log for the record, which is the point.
    pub fn note(&mut self, actor: Actor, kind: &str, payload: Value) -> Result<Event, String> {
        let at = self.now();
        let out = self
            .log
            .append(
                &self.id,
                foxing_log::NewEvent {
                    at,
                    kind: kind.to_string(),
                    actor,
                    cause: None,
                    payload,
                },
            )
            .map_err(|e| e.to_string());
        match &out {
            Err(e) => self.log_refused(e),
            Ok(_) => self.log_took(),
        }
        out
    }

    /// The last `n` events, oldest first.
    /// A cursor just before the first event stamped at or after `at_ms`, found by
    /// halving over the sequence (the log is in time order): a score of single-row
    /// reads where a scan from the start read every event the world ever wrote. A
    /// reader that wants the last day starts here.
    pub fn cursor_at(&self, at_ms: i64) -> Cursor {
        let head = self
            .log
            .head(&self.id)
            .ok()
            .flatten()
            .map(|s| s.0)
            .unwrap_or(0);
        let (mut lo, mut hi) = (0u64, head);
        // Invariant: every event at or before `lo` is older than `at_ms`; the first
        // event after `hi` (if any) is not.
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            match self.log.read(&self.id, Cursor { after: mid }, 1) {
                Ok(v) if v.first().is_some_and(|e| e.at.0 < at_ms) => lo = v[0].seq.0.max(mid + 1),
                Ok(_) => hi = mid,
                Err(_) => return Cursor::START,
            }
        }
        Cursor { after: lo }
    }

    /// A running fold over the log, kept by name: brought up to the log's head (it
    /// reads on from where it stopped; from the start, once, if it was not warmed at
    /// boot), then shown to `f`.
    pub fn folded<T: LogFold, R>(&self, name: &'static str, f: impl FnOnce(&T) -> R) -> R {
        let mut folds = self.folds.lock().unwrap_or_else(|e| e.into_inner());
        let fold = folds
            .entry(name)
            .or_insert_with(|| Box::new(T::default()))
            .downcast_mut::<T>()
            .expect("one type to a fold's name");
        // A page at a time: a fold first asked for after boot reads the whole log.
        loop {
            let page = self
                .log
                .read(
                    &self.id,
                    Cursor {
                        after: fold.after(),
                    },
                    REPLAY_PAGE,
                )
                .unwrap_or_default();
            if page.is_empty() {
                break;
            }
            let before = fold.after();
            for e in &page {
                fold.take(e);
            }
            if fold.after() == before {
                break;
            }
        }
        f(fold)
    }

    /// Set down a fold already brought up to the head (at boot, by `open_seeing`).
    pub fn warm<T: LogFold>(&mut self, name: &'static str, fold: T) {
        self.folds
            .get_mut()
            .unwrap_or_else(|e| e.into_inner())
            .insert(name, Box::new(fold));
    }

    /// S2: begin holding this command's (or this tick's) appends as one unit of the
    /// log, made durable together by [`World::end_unit`]. Off unless
    /// `FOXING_LOG_UNITS=1`; a log that has no units does nothing either way.
    pub fn begin_unit(&mut self) {
        if self.units {
            // A begin that fails leaves appends as they were: each its own commit.
            let _ = self.log.begin();
        }
    }

    /// Make the unit durable. The events in it were applied to the store as they
    /// were appended, so a commit that fails leaves the world ahead of its log: it
    /// stops, and is started again from the log (the service restarts it).
    pub fn end_unit(&mut self) {
        if self.units {
            if let Err(e) = self.log.commit() {
                eprintln!("the log refused a commit ({e}); the world is ahead of its log and stops here, to be read back from it");
                std::process::exit(70);
            }
        }
    }

    /// A REHEARSAL: this world as it stands now, on a log of its own in memory, so
    /// that a line can be run for real and nothing of it kept. (Watch 164, the gate:
    /// the dry run said "ok strikes hollow" and the world refused the strike; "ok
    /// runs retreat" with nothing to retreat from. An estimate written beside the
    /// commands drifts from them; the commands themselves do not.) The store and
    /// the pending jobs are copied, the last six hundred events go with them (what
    /// a command looks back over), the clock is stopped at now, and the dice are
    /// this world's as they stand, so what is rolled there says nothing of what
    /// will be rolled here: a rehearsal says whether a line would be REFUSED.
    pub fn rehearsal(&self) -> World {
        let mut log = foxing_log::Tail::new(MemoryLog::new());
        for e in self.recent_events(600) {
            let _ = log.append(
                &self.id,
                foxing_log::NewEvent {
                    at: e.at,
                    kind: e.kind.clone(),
                    actor: e.actor.clone(),
                    cause: None,
                    payload: e.payload.clone(),
                },
            );
        }
        World {
            id: self.id.clone(),
            store: self.store.clone(),
            log: Box::new(log),
            units: false,
            from_checkpoint: None,
            writes: Arc::default(),
            folds: Default::default(),
            registry: self.registry.clone(),
            started: self.started,
            fixed_now: Some(self.now()),
            rng: self.rng,
            jobs: self.jobs.clone(),
            job_handlers: self.job_handlers.clone(),
            presence: self.presence.clone(),
            spoke: self.spoke.clone(),
            doors: self.doors.clone(),
            greetings: self.greetings.clone(),
            notices: Vec::new(),
            log_failures: 0,
            log_failing_since: None,
            failures: self.failures.clone(),
            sweepers: self.sweepers.clone(),
            arrival_hooks: self.arrival_hooks.clone(),
            move_hooks: self.move_hooks.clone(),
            ops_log: None,
            lab_nets: self.lab_nets.clone(),
            client_ip: self.client_ip.clone(),
            seen_nets: self.seen_nets.clone(),
            crawlers: self.crawlers.clone(),
            initialized_at: self.initialized_at.clone(),
            last_forget_minute: self.last_forget_minute,
            came_from: self.came_from.clone(),
        }
    }

    pub fn recent_events(&self, n: usize) -> Vec<Arc<Event>> {
        // S1: shared out of the log's kept tail, not read and not copied: a command
        // asks this a dozen times, and each was a round trip to the database and
        // then a copy of every event.
        self.log.newest(&self.id, n).unwrap_or_default()
    }

    /// Run a command through the registry. The handler borrows the world mutably while
    /// the registry is shared, so the registry stays readable during the call.
    pub fn call(
        &mut self,
        ctx: &CallContext,
        name: &str,
        args: &Value,
    ) -> Result<Outcome, CommandError> {
        let registry = Arc::clone(&self.registry);
        let before = self.last_active(&ctx.actor);
        // A citizen on PTO who acts is back: the clock runs again first.
        if let Some(spec) = registry.resolve(name) {
            crate::disremembered::check_pto(self, ctx, spec.verb())?;
        }
        // Watch 51 and the reader's road (`solve "<your answer>"`): a line the world
        // prints with a blank in it, sent as it stood, was taken as the words. Any
        // verb, any blank: refused, and nothing spent.
        if ctx.kind == ActorKind::Citizen && crate::disremembered::blank_sent(args) {
            return Err(CommandError::precondition(
                "That is the blank, sent as it stood. Put words of your own where the angle brackets are, and nothing is spent until you do.",
            ));
        }
        crate::disremembered::level_fell(self, ctx);
        // P5 where there is no button to say it (Watch 60, the gate: `remember` to a
        // creature "says no level before or after"): a line that spends a memory
        // says the level it left and the level it leaves, unless the reply has.
        let spends = ctx.kind == ActorKind::Citizen
            && registry.resolve(name).is_some_and(|s| {
                [
                    "remember",
                    "dig",
                    "craft",
                    "give",
                    "buy",
                    "shelve",
                    "reminisce",
                ]
                .contains(&s.verb())
            });
        let level_of = |w: &World| {
            crate::disremembered::find_citizen(w, &ctx.actor)
                .map(|f| crate::disremembered::memory::level(w, f.window))
        };
        let level_before = if spends { level_of(self) } else { None };
        let mut out = registry.call(self, ctx, name, args);
        if ctx.kind == ActorKind::Citizen {
            if let Ok(o) = &mut out {
                if let (Some(b), Some(a)) = (level_before, level_of(self)) {
                    if b - a >= (b * 0.01).max(0.5)
                        && !o.summary.to_lowercase().contains("your level")
                    {
                        // (Watch 65, the gate: "You shelve moss… (a memory spent is
                        // gone whole.)": "it sounds destroyed but is only parked".)
                        o.summary = if name == "shelve" || name.ends_with(".shelve") {
                            format!(
                                "{} (Your level was {b:.1} and is {a:.1}: a memory on the shelf counts for no level until `reminisce` takes it down. There it halves in about five times as long, fastest at first: a tenth goes in the first ninth of that time.)",
                                o.summary
                            )
                        } else {
                            format!(
                                "{} (Your level was {b:.1} and is {a:.1}: a memory spent is gone whole.)",
                                o.summary
                            )
                        };
                    }
                }
                // Watch 59: the page's cell for the hour came from a second fetch, and
                // on four testers' screens it was missing for the first seconds of a
                // page and again at the turn. Every `look` carries where the day
                // stands, and the page's first word is a `look`.
                if registry.resolve(name).is_some_and(|s| s.verb() == "look") {
                    if let Some(r) = o.result.as_object_mut() {
                        r.entry("light")
                            .or_insert_with(|| crate::disremembered::daynight::result(self));
                    }
                }
                if let Some(line) = crate::disremembered::combat::take_hold_line(self, &ctx.actor) {
                    o.summary = format!("{line}\n\n{}", o.summary);
                }
                if let Some(line) = crate::disremembered::combat::take_moved_line(self, &ctx.actor)
                {
                    // (The reply that carried the shove has said it.)
                    if !o.summary.contains("shoves you") {
                        o.summary = format!("{line}\n\n{}", o.summary);
                    }
                }
                // P2, P3 (David, 12-08): a rule said once where it first bites, and
                // a level that has moved a good way since it was last said.
                let verb = registry
                    .resolve(name)
                    .map(|s| s.verb().to_string())
                    .unwrap_or_default();
                // (David, 12-15: what names do, counted by where they stood: coach.rs.)
                if !crate::disremembered::tutorial::UNSENT.with(|u| u.get()) {
                    crate::disremembered::coach::sent(self, &ctx.actor, &verb);
                }
                if let Some(line) =
                    crate::disremembered::tutorial::firsts(self, &ctx.actor, &verb, &o.summary)
                {
                    o.summary = format!("{}\n\n{line}", o.summary);
                    // (Watch 61, a phone: the paragraph on the dark "sits at the end
                    // of a long arrival and is buried". The page is handed it apart.)
                    if let Some(m) = o.result.as_object_mut() {
                        m.insert("once".into(), serde_json::json!(line));
                    }
                }
            }
        }
        if let Some(line) = crate::disremembered::take_returned() {
            match &mut out {
                Ok(o) => o.summary = format!("{line}\n\n{}", o.summary),
                Err(_) => crate::disremembered::combat::narrate(self, &ctx.actor, line),
            }
        }
        if ctx.kind == ActorKind::Citizen {
            crate::disremembered::combat::forget_gone_foe(self, &ctx.actor);
        }
        crate::disremembered::level_kept(self, ctx);
        // A citizen who acted is present; after an absence, that is an arrival. A refused
        // command touches nothing, so a name the world does not know leaves no trace. A
        // command that was a departure (presence known before, gone after) is not an
        // arrival.
        let departed = before.is_some() && self.last_active(&ctx.actor).is_none();
        // (Watch 137, a phone in the Sump: "saying nothing for twenty seconds steps
        // you out of the fight, free", and 22 and 25 seconds of silence did not,
        // while the water took 2 a tick: a fall, 149 XP. A page asks the world for
        // its card again whenever something is said to it, and each such asking
        // counted as a word from the name.) What a page sends by itself keeps the
        // name present and is not a word from it: the clock of a silence is kept
        // by `spoke`, which only a line the name sent sets.
        let by_itself = crate::disremembered::tutorial::UNSENT.with(|u| u.get());
        if out.is_ok() && ctx.kind == ActorKind::Citizen && !departed {
            self.arrive(&ctx.actor, "command", false);
            if !by_itself {
                let now = self.now();
                self.spoke.insert(ctx.actor.clone(), now);
            }
        }
        // R493: every reply's figures are filled in from the world's own list on the
        // way out (`[[creature.lampmoth.hp]]` in a line of the code), a refusal's too.
        match &mut out {
            Ok(o) => {
                if let std::borrow::Cow::Owned(s) = crate::disremembered::facts::fill(&o.summary) {
                    o.summary = s;
                }
                // (Watch 155: "A axolotl", "a anemone", "a inkling" in replies the
                // page prints as they come.) The article is mended on the way out.
                let said = crate::disremembered::called::an_said(&o.summary);
                if said != o.summary {
                    o.summary = said;
                }
                crate::disremembered::facts::fill_json(&mut o.result);
            }
            Err(foxing_registry::CommandError::Precondition { message }) => {
                if let std::borrow::Cow::Owned(s) = crate::disremembered::facts::fill(message) {
                    *message = s;
                }
                let said = crate::disremembered::called::an_said(message);
                if said != *message {
                    *message = said;
                }
            }
            Err(_) => {}
        }
        out
    }

    /// Register a command. Only possible while nothing else holds the registry, which
    /// is the case at boot; a module registering mid-call is a bug and panics.
    pub fn register(
        &mut self,
        mut spec: foxing_registry::CommandSpec,
        handler: foxing_registry::Handler<World>,
    ) {
        // R493: a command's description (`help`, `/v0/commands`, the OpenAPI document)
        // has its figures filled in from the world's own list as it is registered.
        spec.description = crate::disremembered::facts::fill(&spec.description).into_owned();
        for p in &mut spec.params {
            p.description = crate::disremembered::facts::fill(&p.description).into_owned();
        }
        Arc::get_mut(&mut self.registry)
            .expect("commands are registered at boot, not inside a call")
            .register(spec, handler);
    }

    /// The commands an actor kind may call, as the registry describes them.
    pub fn commands_for(&self, kind: ActorKind) -> Vec<&foxing_registry::CommandSpec> {
        self.registry.available(kind)
    }
}

/// Milliseconds since the Unix epoch from the system clock.
pub fn now_ms() -> Timestamp {
    let d = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    Timestamp(d.as_millis() as i64)
}
