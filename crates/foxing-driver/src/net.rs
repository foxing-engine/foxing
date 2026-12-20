//! The two listeners of the alpha driver.
//!
//! - A line protocol on TCP, for a terminal (`nc`, `telnet`, or the text client to come).
//!   `login <name> <passphrase>` arrives as a citizen; every other line is `<verb> [args...]`.
//! - JSON over HTTP, for tools and tests: `/health`, `/v0/commands`, `/v0/command`,
//!   `/v0/view/{id}`, `/v0/log`.
//!
//! Both go through the same registry and the same `World::call`, so a command means the
//! same thing on either. Identity is a name and a passphrase set on first login; there
//! are no sessions beyond the connection, and the HTTP side sends the passphrase with
//! every call. That is fine for a test server and wrong for anything else, and the world
//! card says so.

use crate::disremembered;
use crate::world::World;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderName, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};
use foxing_log::Cursor;
use foxing_registry::{ActorKind, CallContext};
use foxing_store::{EntityId, Viewer};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};

/// Shared driver state.
#[derive(Clone)]
pub struct Shared {
    pub world: Arc<Mutex<World>>,
    /// S4: the public answers as last made, so a reader does not wait on a writer.
    pub kept: Arc<crate::kept::Kept>,
    pub admin_token: Option<String>,
    /// Per-actor observation budget.
    pub budget: Arc<Mutex<crate::observe::Budget>>,
    /// Limits every observation is checked against.
    pub limits: foxing_query::Limits,
    /// The world's CLEAR checker, compiled once.
    pub checker: Arc<foxing_clear::Checker>,
    /// The Gate's hourly budget per agent.
    pub hour_budget: Arc<Mutex<crate::gate::HourBudget>>,
    /// Fires after anything changes the world, with what is new, so sessions push
    /// it (S5: read once here, not once a session under the world's lock).
    pub changed: tokio::sync::broadcast::Sender<Arc<Batch>>,
    /// The last event announced; `None` until the first announcement.
    pub announced: Arc<Mutex<Option<u64>>>,
    /// S15: a change is waiting to be announced. Whoever is announcing takes it too.
    pub to_announce: Arc<std::sync::atomic::AtomicBool>,
    /// S14: a room's observation, run once for a change and shared.
    pub rooms: Arc<Mutex<crate::observe::Rooms>>,
    /// Origins the browser client may call from (`FOXING_CORS_ORIGINS`, comma-separated).
    pub cors_origins: Vec<String>,
    /// Where the event log lives: `PostgreSQL`, `memory`, or a directory.
    pub log_where: String,
}

/// What changed: the events since the last announcement, in order, and the log's head.
/// An empty batch with a head says only "something changed; read the log".
pub struct Batch {
    pub events: Vec<Arc<foxing_log::Event>>,
    /// S13: each event judged once for every viewer, beside it.
    pub seen: Vec<crate::observe::Seen>,
    pub head: u64,
}

impl Shared {
    /// Tell every open session what is new. One short hold of the world's lock to
    /// read the events off the kept tail, whoever is listening.
    pub(crate) fn announce(&self) {
        if self.changed.receiver_count() == 0 {
            // Nobody to tell; the next listener starts from the log.
            if let Ok(mut at) = self.announced.lock() {
                *at = None;
            }
            if let Ok(mut rooms) = self.rooms.lock() {
                rooms.unheard();
            }
            return;
        }
        // S15: one announcer at a time, and nobody queues behind it. Every command
        // announced its own change: it took `announced`, then waited for the world's
        // lock while holding it, and every other command's reply stood in line behind
        // that wait. At five hundred names the line grew faster than it cleared, and
        // replies took seconds while the box sat half idle. Now a change is flagged;
        // whoever holds `announced` carries every flagged change in its next batch,
        // and the rest return at once.
        use std::sync::atomic::Ordering;
        self.to_announce.store(true, Ordering::SeqCst);
        loop {
            let Ok(at) = self.announced.try_lock() else {
                return;
            };
            if self.to_announce.swap(false, Ordering::SeqCst) {
                self.announce_now(at);
            } else {
                drop(at);
            }
            // A change flagged while the lock was being let go has nobody to carry it.
            if !self.to_announce.load(Ordering::SeqCst) {
                return;
            }
        }
    }

    fn announce_now(&self, mut at: std::sync::MutexGuard<'_, Option<u64>>) {
        let batch = {
            let Ok(w) = self.world.lock() else { return };
            let head = w.log.head(&w.id).ok().flatten().map(|x| x.0).unwrap_or(0);
            let events = match *at {
                Some(after) if after < head && head - after <= 2_000 => w
                    .log
                    .read(&w.id, foxing_log::Cursor { after }, 2_000)
                    .unwrap_or_default()
                    .into_iter()
                    .map(Arc::new)
                    .collect(),
                Some(after) if after >= head => return,
                // The first announcement, or a gap too wide to carry: head only.
                _ => Vec::new(),
            };
            let now = w.now();
            let events: Vec<Arc<foxing_log::Event>> = events;
            // S14: what this change touched, for the rooms kept to be shared.
            if let Ok(mut rooms) = self.rooms.lock() {
                rooms.changed(&events, head);
            }
            let seen = events
                .iter()
                .map(|e| crate::observe::seen(&w, now, e))
                .collect();
            Batch { events, seen, head }
        };
        *at = Some(batch.head);
        let _ = self.changed.send(Arc::new(batch));
    }

    pub(crate) fn is_admin(&self, token: Option<&str>) -> bool {
        match (&self.admin_token, token) {
            (Some(t), Some(given)) if !t.is_empty() => {
                constant_time_eq(t.as_bytes(), given.as_bytes())
            }
            _ => false,
        }
    }
}

/// D80 b (David, 12-06): sessions. `POST /v0/login` returns a token; sent after in
/// the `X-Foxing-Session` header (or `Authorization: Bearer`), it stands in for the
/// passphrase, which then need not travel in any body or query again. A token ends
/// an hour after its last use, a day after it was made, when the name's passphrase
/// changes, at `POST /v0/logout`, and when the world restarts (they are kept in
/// memory only, never written, never logged).
pub(crate) mod tokens {
    use std::collections::HashMap;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    pub const IDLE: Duration = Duration::from_secs(60 * 60);
    pub const LIFE: Duration = Duration::from_secs(24 * 60 * 60);
    /// Sessions a name may hold at once; the oldest goes for a ninth.
    const MOST: usize = 8;

    struct Session {
        token: String,
        made: Instant,
        used: Instant,
    }

    static SESSIONS: Mutex<Option<HashMap<String, Vec<Session>>>> = Mutex::new(None);

    fn key(actor: &str) -> String {
        actor.to_ascii_lowercase()
    }

    fn live(s: &Session, now: Instant) -> bool {
        now.duration_since(s.used) < IDLE && now.duration_since(s.made) < LIFE
    }

    /// A new token for a name whose passphrase was just checked. `None` only if the
    /// machine has no randomness to give, and then there is no session.
    pub fn issue(actor: &str) -> Option<String> {
        let mut raw = [0u8; 32];
        getrandom::fill(&mut raw).ok()?;
        let token: String = raw.iter().map(|b| format!("{b:02x}")).collect();
        let now = Instant::now();
        let mut g = SESSIONS.lock().ok()?;
        let m = g.get_or_insert_with(HashMap::new);
        // The dead are swept as the living are counted.
        m.retain(|_, v| {
            v.retain(|s| live(s, now));
            !v.is_empty()
        });
        let v = m.entry(key(actor)).or_default();
        if v.len() >= MOST {
            v.remove(0);
        }
        v.push(Session {
            token: token.clone(),
            made: now,
            used: now,
        });
        Some(token)
    }

    /// Whether this is a live token of this name's; a good one is good an hour more.
    pub fn check(actor: &str, token: &str) -> bool {
        let now = Instant::now();
        let Ok(mut g) = SESSIONS.lock() else {
            return false;
        };
        let Some(v) = g.as_mut().and_then(|m| m.get_mut(&key(actor))) else {
            return false;
        };
        let mut ok = false;
        for s in v.iter_mut() {
            // Every one is compared, in time that does not say which matched.
            if super::constant_time_eq(s.token.as_bytes(), token.as_bytes()) && live(s, now) {
                s.used = now;
                ok = true;
            }
        }
        ok
    }

    /// End every session of a name's (its passphrase changed), or one (`logout`).
    pub fn end(actor: &str, only: Option<&str>) -> usize {
        let Ok(mut g) = SESSIONS.lock() else {
            return 0;
        };
        let Some(v) = g.as_mut().and_then(|m| m.get_mut(&key(actor))) else {
            return 0;
        };
        let before = v.len();
        v.retain(|s| {
            only.is_some_and(|t| !super::constant_time_eq(s.token.as_bytes(), t.as_bytes()))
        });
        before - v.len()
    }
}

/// The session token a request carries, if any.
fn session_header(headers: &HeaderMap) -> Option<&str> {
    headers
        .get("x-foxing-session")
        .and_then(|v| v.to_str().ok())
        .or_else(|| {
            headers
                .get(axum::http::header::AUTHORIZATION)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.strip_prefix("Bearer "))
        })
        .map(str::trim)
        .filter(|t| !t.is_empty())
}

/// Who is calling: by a session token if one is sent (D80 b), else by passphrase.
/// A token that is not a live one of this name's is refused outright, never tried
/// as a passphrase and never counted against the name's lock.
pub(crate) fn http_auth(
    w: &mut World,
    headers: &HeaderMap,
    actor: &str,
    passphrase: &str,
    origin: &str,
    passing: bool,
) -> Result<bool, (StatusCode, Json<Value>)> {
    auth_by(
        w,
        session_header(headers),
        actor,
        passphrase,
        origin,
        passing,
    )
}

/// As [`http_auth`], with the session token in hand (the MCP tools take it as an
/// argument, having no headers of their own).
pub(crate) fn auth_by(
    w: &mut World,
    session: Option<&str>,
    actor: &str,
    passphrase: &str,
    origin: &str,
    passing: bool,
) -> Result<bool, (StatusCode, Json<Value>)> {
    let Some(token) = session.map(str::trim).filter(|t| !t.is_empty()) else {
        return http_login(w, actor, passphrase, origin, passing);
    };
    valid_name(actor).map_err(|e| err_json(StatusCode::BAD_REQUEST, e))?;
    let ended = || {
        (
            StatusCode::UNAUTHORIZED,
            Json(
                json!({"ok": false, "reason": "session_ended", "error": "That session has ended, or was never this name's: a session lasts an hour from its last use and a day at most, and none outlives a restart of the world. POST /v0/login {actor, passphrase} gives a new one."}),
            ),
        )
    };
    if !tokens::check(actor, token) {
        refused("session", "ended");
        return Err(ended());
    }
    disremembered::login_trusted(w, actor, origin).map_err(|e| match e {
        // The name is gone (forgotten, or a passing name's hour ran out).
        disremembered::LoginError::Missing => {
            tokens::end(actor, None);
            ended()
        }
        e => err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    })?;
    Ok(false)
}

/// `POST /v0/logout {actor}` with the session header: end that session now.
async fn logout(headers: HeaderMap, Body(body): Body<LoginBody>) -> Reply {
    let ended = match session_header(&headers) {
        Some(t) if tokens::check(&body.actor, t) => tokens::end(&body.actor, Some(t)),
        _ => 0,
    };
    Ok(Json(json!({"ok": true, "ended": ended})))
}

/// Equal, in time that does not depend on where they differ.
fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    let mut diff = (a.len() ^ b.len()) as u8;
    for i in 0..a.len().max(b.len()) {
        diff |= a.get(i).copied().unwrap_or(0) ^ b.get(i).copied().unwrap_or(0);
    }
    diff == 0
}

fn split_args(verb: &str, rest: &str) -> Value {
    if verb == "observe" {
        // JSON has spaces in it: the whole rest of the line is the one argument.
        return Value::Array(vec![Value::String(rest.to_string())]);
    }
    Value::Array(
        rest.split_whitespace()
            .map(|s| Value::String(s.to_string()))
            .collect(),
    )
}

fn valid_name(name: &str) -> Result<(), String> {
    if name.is_empty()
        || name.len() > 32
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(
            "login <name> <passphrase>: name is letters, digits, - and _ only, up to 32.".into(),
        );
    }
    Ok(())
}

pub(crate) fn help_text(world: &World, kind: ActorKind) -> String {
    let mut lines = vec!["Commands:".to_string()];
    for s in world.commands_for(kind) {
        let params: Vec<String> = s
            .params
            .iter()
            .map(|p| {
                if p.required {
                    format!("<{}>", p.name)
                } else {
                    format!("[{}]", p.name)
                }
            })
            .collect();
        lines.push(format!(
            "  {:<11} {:<24} {}",
            s.verb(),
            params.join(" "),
            s.description
        ));
    }
    lines.push(
        "  observe <json>  Ask the world a question as a query (a read; not speech).".to_string(),
    );
    lines.push(
        "  clear [on|off]  Show replies as the CLEAR the world wrote, or as prose.".to_string(),
    );
    lines.push("  passphrase <old> <new>  Change your passphrase (never through the gate, so never in the log).".to_string());
    lines.push("  quit".to_string());
    lines.join("\n")
}

fn run_line(
    shared: &Shared,
    actor: &mut Option<(String, ActorKind)>,
    raw: &mut bool,
    line: &str,
) -> Result<String, String> {
    let line = line.trim();
    if line.is_empty() {
        return Ok(String::new());
    }
    let (verb, rest) = line
        .split_once(char::is_whitespace)
        .map(|(v, r)| (v, r.trim()))
        .unwrap_or((line, ""));
    let mut world = shared
        .world
        .lock()
        .map_err(|_| "world lock poisoned".to_string())?;
    match verb {
        "login" | "arrive" => {
            let mut parts = rest.splitn(3, char::is_whitespace);
            let name = parts.next().unwrap_or("").trim();
            let passphrase = parts.next().unwrap_or("").trim();
            let passing = parts.next().unwrap_or("").trim() == "passing";
            valid_name(name)?;
            let fresh = !world.store.owned(name, "citizen").next().is_some();
            disremembered::login_as(&mut world, name, "terminal", passphrase, passing)
                .map_err(|e| e.to_string())?;
            *actor = Some((name.to_string(), ActorKind::Citizen));
            Ok(if fresh && passing {
                format!("Welcome, {name}, for now: a passing name, forgotten an hour after you go quiet. You are at the Threshold. Type help.")
            } else if fresh {
                format!("Welcome, {name}. Your passphrase is set; you will need it next time. You are at the Threshold. Type help.")
            } else {
                format!("Welcome back, {name}. Type look.")
            })
        }
        "passphrase" => {
            let Some((name, _)) = actor.clone() else {
                return Err("passphrase <old> <new>: log in first.".into());
            };
            let mut parts = rest.splitn(2, char::is_whitespace);
            let old = parts.next().unwrap_or("").trim();
            let new = parts.next().unwrap_or("").trim();
            if new.is_empty() {
                return Err("passphrase <old> <new>".into());
            }
            disremembered::change_passphrase(&mut world, &name, old, new)
                .map_err(|e| e.to_string())?;
            Ok("Your passphrase is changed. You will need the new one next time.".to_string())
        }
        "admin" => {
            let (Some((name, _)), true) = (actor.clone(), shared.is_admin(Some(rest))) else {
                return Err("admin <token>: log in first, and the token must match.".into());
            };
            *actor = Some((name.clone(), ActorKind::Admin));
            Ok(format!("{name} is now an admin for this session."))
        }
        "help" => {
            let kind = actor.as_ref().map(|a| a.1).unwrap_or(ActorKind::Citizen);
            Ok(if actor.is_none() {
                format!(
                    "Not logged in. Type: login <name> <passphrase>\n{}",
                    help_text(&world, kind)
                )
            } else {
                help_text(&world, kind)
            })
        }
        "clear" => {
            // Show replies as the CLEAR the world wrote, or as prose.
            *raw = match rest {
                "on" => true,
                "off" => false,
                _ => !*raw,
            };
            Ok(if *raw {
                "Replies are shown as CLEAR. Type clear off for prose.".into()
            } else {
                "Replies are shown as prose. Type clear on for CLEAR.".into()
            })
        }
        "observe" => {
            // A read, not speech: the query runs outside the gate.
            let Some((name, kind)) = actor.clone() else {
                return Err("Not logged in. Type: login <name> <passphrase>".into());
            };
            let ctx = CallContext { actor: name, kind };
            match world.call(&ctx, verb, &split_args(verb, rest)) {
                Ok(out) => Ok(out.summary),
                Err(e) => Err(e.to_string()),
            }
        }
        _ => {
            // Everything else is speech: the line becomes a one-statement REQUEST and
            // goes through the gate, like an agent's message.
            let Some((name, kind)) = actor.clone() else {
                return Err("Not logged in. Type: login <name> <passphrase>".into());
            };
            // A line that already is a message (pasted whole, flattened by the
            // terminal) goes in as written.
            let pasted = crate::gate::is_message(line);
            let text = if pasted {
                crate::gate::reflow(line)
            } else {
                crate::gate::compile(&name, &world.id.0, line, world.now(), &shared.checker)
            };
            let mut budget = shared
                .hour_budget
                .lock()
                .map_err(|_| "budget lock poisoned".to_string())?;
            let passage = crate::gate::pass(
                &mut world,
                &shared.checker,
                &mut budget,
                &crate::disremembered::ask::Asks,
                &name,
                kind,
                crate::gate::Via::Text,
                !pasted,
                &text,
            );
            let shown = if *raw {
                passage.reply.trim_end().to_string()
            } else {
                passage.prose
            };
            if passage.ok {
                Ok(shown)
            } else {
                Err(shown)
            }
        }
    }
}

/// Narrative events addressed to `actor` after `cursor`, and the new cursor. What the
/// world did to you while you were not typing; the text port prints it before the
/// reply to your next command.
fn narrative_since(shared: &Shared, actor: &str, cursor: &mut u64) -> Vec<String> {
    let Ok(w) = shared.world.lock() else {
        return Vec::new();
    };
    let head = w.log.head(&w.id).ok().flatten().map(|s| s.0).unwrap_or(0);
    if *cursor == 0 {
        *cursor = head;
        return Vec::new();
    }
    let lines: Vec<String> = w
        .log
        .read(&w.id, Cursor { after: *cursor }, 500)
        .unwrap_or_default()
        .iter()
        .filter(|e| {
            e.kind == crate::disremembered::NARRATIVE
                && crate::disremembered::combat::addressed(&e.payload, actor)
        })
        .filter_map(|e| e.payload["text"].as_str().map(|t| format!("* {t}")))
        .collect();
    *cursor = head;
    lines
}

async fn handle_tcp(shared: Shared, stream: TcpStream) {
    let (r, mut w) = stream.into_split();
    let mut lines = BufReader::new(r).lines();
    let _ = w
        .write_all(b"Disremembered on Foxing (alpha). Type: login <name> <passphrase>\n> ")
        .await;
    let mut actor: Option<(String, ActorKind)> = None;
    let mut cursor: u64 = 0;
    let mut raw = false;
    while let Ok(Some(line)) = lines.next_line().await {
        if line.trim() == "quit" {
            let _ = w.write_all(b"The world goes on without you.\n").await;
            break;
        }
        let mut out = match actor.as_ref() {
            Some((name, _)) => narrative_since(&shared, name, &mut cursor),
            None => Vec::new(),
        };
        let reply = match run_line(&shared, &mut actor, &mut raw, &line) {
            Ok(s) => s,
            Err(e) => format!("! {e}"),
        };
        if cursor == 0 {
            if let Some((name, _)) = actor.as_ref() {
                narrative_since(&shared, name, &mut cursor); // a fresh login starts here
            }
        }
        out.push(reply);
        if w.write_all(format!("{}\n> ", out.join("\n")).as_bytes())
            .await
            .is_err()
        {
            break;
        }
    }
}

pub async fn serve_tcp(shared: Shared, addr: String) {
    let listener = match TcpListener::bind(&addr).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("tcp: cannot bind {addr}: {e}");
            return;
        }
    };
    eprintln!("tcp: listening on {addr}");
    loop {
        match listener.accept().await {
            Ok((stream, peer)) => {
                eprintln!("tcp: connection from {peer}");
                tokio::spawn(handle_tcp(shared.clone(), stream));
            }
            Err(e) => eprintln!("tcp: accept failed: {e}"),
        }
    }
}

#[derive(Deserialize)]
struct CommandBody {
    #[serde(alias = "name", alias = "from")]
    actor: String,
    #[serde(default)]
    passphrase: String,
    /// Take a passing name: forgotten an hour after it goes quiet, keeping nothing.
    #[serde(default)]
    passing: bool,
    #[serde(alias = "verb")]
    command: String,
    #[serde(default)]
    args: Value,
}

/// Requests the door turned away since boot, counted by path and reason, so the
/// operator's page can say why and not only how many (`GET /v0/refusals`).
static REFUSALS: Mutex<std::collections::BTreeMap<(String, String), u64>> =
    Mutex::new(std::collections::BTreeMap::new());

pub(crate) fn refused(path: &str, reason: &str) {
    if let Ok(mut m) = REFUSALS.lock() {
        if m.len() < 500 || m.contains_key(&(path.to_string(), reason.to_string())) {
            *m.entry((path.to_string(), reason.to_string())).or_insert(0) += 1;
        }
    }
}

/// What each POST body is, said back to whoever sent another shape.
fn wants(path: &str) -> &'static str {
    match path {
        "/v0/command" => {
            r#"{"actor": "<your name>", "passphrase": "<yours>", "command": "<a verb, as GET /v0/commands lists them>", "args": [..]}"#
        }
        "/v0/gate" => {
            r#"{"actor": "<your name>", "passphrase": "<yours>", "message": "<a CLEAR message, FROM: your name>"} (or, with the header X-Foxing-Session: <the session POST /v0/login gave>, no passphrase)"#
        }
        "/v0/observe" => {
            r#"{"actor": "<your name>", "passphrase": "<yours>", "query": {"root": "here"}}"#
        }
        "/v0/login" => {
            r#"{"actor": "<your name>", "passphrase": "<8 or more characters, set on first use>"}"#
        }
        "/v0/check" => r#"{"message": "<the CLEAR message text>"}"#,
        "/v0/passphrase" => {
            r#"{"actor": "<your name>", "passphrase": "<the old one>", "new": "<the new one>"}"#
        }
        _ => "a JSON object",
    }
}

/// A JSON body, read whatever the Content-Type says, and refused in the door's own
/// voice: what was wrong, the shape this path takes, and where the whole API is
/// written down. Axum's own refusal was a line of plain text naming a Rust type.
pub(crate) struct Body<T>(pub T);

impl<T, S> axum::extract::FromRequest<S> for Body<T>
where
    T: serde::de::DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = (StatusCode, Json<Value>);

    async fn from_request(req: axum::extract::Request, state: &S) -> Result<Self, Self::Rejection> {
        let path = req.uri().path().to_string();
        let bytes = axum::body::Bytes::from_request(req, state)
            .await
            .map_err(|_| {
                refused(&path, "body too large or unreadable");
                err_json(
                    StatusCode::PAYLOAD_TOO_LARGE,
                    "The body could not be read, or is over 64 KB.",
                )
            })?;
        let turn = |status: StatusCode, reason: &str, why: String| {
            refused(&path, reason);
            (
                status,
                Json(json!({
                    "ok": false,
                    "error": format!("{why} POST {path} takes {}. The whole API is at /v0/openapi.json.", wants(&path)),
                    "detail": {"reason": reason, "wants": wants(&path), "openapi": "/v0/openapi.json"},
                })),
            )
        };
        let value: Value = if bytes.iter().all(|b| b.is_ascii_whitespace()) {
            json!({})
        } else {
            serde_json::from_slice(&bytes).map_err(|e| {
                turn(
                    StatusCode::BAD_REQUEST,
                    "not JSON",
                    format!("The body is not JSON ({e})."),
                )
            })?
        };
        serde_json::from_value::<T>(value).map(Body).map_err(|e| {
            let said = e.to_string();
            let reason = match said.split('`').nth(1) {
                Some(field) if said.starts_with("missing field") => {
                    format!("missing field: {field}")
                }
                _ => "wrong shape".to_string(),
            };
            turn(
                StatusCode::UNPROCESSABLE_ENTITY,
                &reason,
                format!("The body is not the shape this path takes ({said})."),
            )
        })
    }
}

/// `GET /v0/ops` (operator): where commands' time has gone since the driver started.
async fn ops(State(s): State<Shared>, headers: HeaderMap) -> Reply {
    if !s.is_admin(admin_header(&headers)) {
        return Err(err_json(StatusCode::FORBIDDEN, "admin token required"));
    }
    let (uptime, events, entities) = {
        let w = lock(&s)?;
        (
            w.now().since(w.started).0 / 1000,
            w.log.head(&w.id).ok().flatten().map(|x| x.0).unwrap_or(0),
            w.store.entities().count(),
        )
    };
    let mut v = crate::ops::report();
    v["since_boot_seconds"] = json!(uptime);
    v["events"] = json!(events);
    v["entities"] = json!(entities);
    // S4: the public reads, and how many of them the world was walked for.
    v["public_reads"] = s.kept.report();
    Ok(Json(v))
}

async fn refusals(State(s): State<Shared>, headers: HeaderMap) -> Reply {
    if !s.is_admin(admin_header(&headers)) {
        return Err(err_json(StatusCode::FORBIDDEN, "admin token required"));
    }
    let rows: Vec<Value> = REFUSALS
        .lock()
        .map(|m| {
            m.iter()
                .map(|((path, reason), n)| json!({"path": path, "reason": reason, "count": n}))
                .collect()
        })
        .unwrap_or_default();
    let uptime = {
        let w = lock(&s)?;
        w.now().since(w.started).0 / 1000
    };
    Ok(Json(
        json!({"since_boot_seconds": uptime, "refusals": rows}),
    ))
}

fn err_json(status: StatusCode, msg: impl Into<String>) -> (StatusCode, Json<Value>) {
    (status, Json(json!({"ok": false, "error": msg.into()})))
}

pub(crate) type Reply = Result<Json<Value>, (StatusCode, Json<Value>)>;

/// S4: a public read answered from what is kept (see `kept`): the bytes as they
/// were last written out, shared by everyone who asks.
type KeptReply = Result<axum::response::Response, (StatusCode, Json<Value>)>;

fn kept_reply<F>(s: &Shared, key: &str, stands: crate::kept::Stands, make: F) -> KeptReply
where
    F: FnOnce(&World) -> Result<Value, (StatusCode, Json<Value>)> + Send + 'static,
{
    use crate::kept::Refused;
    use axum::response::IntoResponse;
    let answer = if key.len() > crate::kept::LONGEST_KEY {
        crate::kept::Kept::unkept(&s.world, make)
    } else {
        s.kept.answer(key, stands, &s.world, make)
    };
    match answer {
        Ok(a) => Ok((
            [(axum::http::header::CONTENT_TYPE, "application/json")],
            a.body.clone(),
        )
            .into_response()),
        Err(Refused::Make(e)) => Err(e),
        Err(Refused::Poisoned) => Err(err_json(
            StatusCode::INTERNAL_SERVER_ERROR,
            "world lock poisoned",
        )),
    }
}

/// How long each kept answer stands: at least, and at most (seconds).
mod stands {
    use crate::kept::Stands;
    /// Rooms and exits: they change when someone digs.
    pub const MAP: Stands = Stands::secs(1, 60);
    /// The board reads the whole record: fifteen seconds, as it was kept before.
    pub const BOARD: Stands = Stands::secs(15, 60);
    /// The rates and the light are as of now, and a page sets its clock by them.
    pub const ECONOMY: Stands = Stands::secs(1, 5);
    /// The dashboard as of this minute reads the day's log: five minutes, as before.
    pub const ECONOMY_LIVE: Stands = Stands::secs(300, 300);
    pub const CONCLAVE: Stands = Stands::secs(1, 30);
    /// Who stands in the Threshold, and what has faded.
    pub const CLOAK: Stands = Stands::secs(1, 5);
    /// The registry's: the same from boot to boot, but for the values a root may take.
    pub const SCHEMA: Stands = Stands::secs(5, 300);
    pub const LOG: Stands = Stands::secs(1, 10);
}

/// The client's address: the first of nginx's `X-Forwarded-For`, else `X-Real-IP`, else
/// nothing (the driver does not see the socket behind the proxy).
pub(crate) fn client_ip(headers: &HeaderMap) -> String {
    headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .or_else(|| headers.get("x-real-ip").and_then(|v| v.to_str().ok()))
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

fn lock(s: &Shared) -> Result<std::sync::MutexGuard<'_, World>, (StatusCode, Json<Value>)> {
    s.world
        .lock()
        .map_err(|_| err_json(StatusCode::INTERNAL_SERVER_ERROR, "world lock poisoned"))
}

/// `GET /v0/whoami`: the caller's own address as the server sees it (nginx's
/// `X-Forwarded-For`), and whether it counts as the lab. For an operator setting
/// `FOXING_LAB_NETS` from the machine that will be in it; it tells no one about
/// anyone else.
async fn whoami(State(s): State<Shared>, headers: HeaderMap) -> Reply {
    let ip = client_ip(&headers);
    let w = lock(&s)?;
    Ok(Json(
        json!({"ip": ip, "lab": w.is_lab(&ip), "lab_nets": w.lab_nets.len()}),
    ))
}

async fn health(State(s): State<Shared>) -> Reply {
    let w = lock(&s)?;
    let head = w.log.head(&w.id).ok().flatten().map(|x| x.0).unwrap_or(0);
    let now = w.now();
    // S12: ok means the world can write. The head above is answered from what the
    // driver keeps in memory; this read is of the log's first event, which is not
    // kept, so it goes to the log itself (and finds a closed connection, which is
    // then made again). A world whose log refuses writes answers 503.
    let asked = w.log.read(&w.id, foxing_log::Cursor::START, 1);
    let failing = w.log_failures;
    if asked.is_err() || failing > 0 {
        let why = asked
            .err()
            .map(|e| e.to_string())
            .unwrap_or_else(|| format!("the log has refused the last {failing} writes"));
        return Err((
            StatusCode::SERVICE_UNAVAILABLE,
            Json(
                json!({"ok": false, "world": w.id.0, "events": head, "log": s.log_where, "error": why, "refused_writes": failing, "uptime_seconds": now.since(w.started).0 / 1000, "now": now.0}),
            ),
        ));
    }
    Ok(Json(
        json!({"ok": true, "world": w.id.0, "events": head, "log": s.log_where, "uptime_seconds": now.since(w.started).0 / 1000, "now": now.0}),
    ))
}

async fn commands(State(s): State<Shared>, Query(q): Query<HashMap<String, String>>) -> KeptReply {
    let (kind, key) = match q.get("kind").map(String::as_str) {
        Some("admin") => (ActorKind::Admin, "commands:admin"),
        Some("familiar") => (ActorKind::Familiar, "commands:familiar"),
        _ => (ActorKind::Citizen, "commands:citizen"),
    };
    kept_reply(&s, key, stands::SCHEMA, move |w| {
        Ok(json!({"commands": w.commands_for(kind)}))
    })
}

/// `GET /v0/citizens` (admin): every citizen, with when they first came and by what
/// channel, their arrivals (an arrival is the first activity after ten minutes away),
/// what went through the Gate for them and how it fared, and what they have dug. The
/// operator's view of who is here; `since` (ms since the epoch) keeps the recently
/// active.
async fn citizens(
    State(s): State<Shared>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Reply {
    let token = admin_header(&headers);
    if !s.is_admin(token) {
        return Err(err_json(StatusCode::FORBIDDEN, "admin token required"));
    }
    let since: i64 = q.get("since").and_then(|v| v.parse().ok()).unwrap_or(0);
    let w = lock(&s)?;
    Ok(Json(json!({"citizens": citizens_report(&w, since)})))
}

/// One name's line of the citizens report: the log's part, and (filled in at each
/// asking) the store's.
#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct CitizenRow {
    origin: String,
    first_seen: i64,
    last_seen: i64,
    arrivals: u64,
    origins: std::collections::BTreeMap<String, u64>,
    messages: u64,
    passed: u64,
    via: std::collections::BTreeMap<String, u64>,
    compiled: u64,
    last_message_at: i64,
    rooms_dug: u64,
}

/// S1: the citizens report's fold over the log. It read every event the world ever
/// wrote, with the world held, each time the operator's page was rendered.
#[derive(Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct CitizensFold {
    after: u64,
    rows: std::collections::BTreeMap<String, CitizenRow>,
}

impl crate::world::LogFold for CitizensFold {
    // S16: a checkpoint carries this fold. If the same events would now fold to
    // something else, raise `checkpoint::FORMAT`, or old counts live on in it.
    fn after(&self) -> u64 {
        self.after
    }

    fn take(&mut self, e: &foxing_log::Event) {
        self.after = e.seq.0;
        let rows = &mut self.rows;
        match e.kind.as_str() {
            "store.entity_created" if e.payload["kind"] == "citizen" => {
                if let Some(owner) = e.payload["owner"].as_str() {
                    let r = rows.entry(owner.to_string()).or_default();
                    if r.first_seen == 0 {
                        r.first_seen = e.at.0;
                    }
                    r.last_seen = r.last_seen.max(e.at.0);
                }
            }
            k if k == crate::world::ARRIVED => {
                if let Some(actor) = e.payload["actor"].as_str() {
                    let r = rows.entry(actor.to_string()).or_default();
                    r.arrivals += 1;
                    r.last_seen = r.last_seen.max(e.at.0);
                    *r.origins
                        .entry(e.payload["origin"].as_str().unwrap_or("?").to_string())
                        .or_default() += 1;
                }
            }
            "gate.message" => {
                if let Some(from) = e.payload["from"].as_str() {
                    let r = rows.entry(from.to_string()).or_default();
                    r.messages += 1;
                    if e.payload["verdict"] == "PASS" {
                        r.passed += 1;
                    }
                    if e.payload["compiled"] == true {
                        r.compiled += 1;
                    }
                    *r.via
                        .entry(e.payload["via"].as_str().unwrap_or("?").to_string())
                        .or_default() += 1;
                    r.last_seen = r.last_seen.max(e.at.0);
                    r.last_message_at = e.at.0;
                }
            }
            _ => {}
        }
    }
}

/// The citizens report, from the log.
pub(crate) fn citizens_report(w: &World, since: i64) -> Vec<Value> {
    let mut rows = w.folded("citizens", |f: &CitizensFold| f.rows.clone());
    // The present, from the store, over a copy: where each came in, what each has dug.
    for e in w.store.entities() {
        if e.kind == "citizen" {
            if let Some(owner) = &e.owner {
                let r = rows.entry(owner.clone()).or_default();
                r.origin = e
                    .components
                    .get(crate::disremembered::CITIZEN)
                    .and_then(|c| c.fields.get("origin"))
                    .and_then(|f| match f {
                        foxing_store::Field::Plain(Value::String(s)) => Some(s.clone()),
                        _ => None,
                    })
                    .unwrap_or_default();
            }
        }
        if e.kind == "room" {
            if let Some(owner) = &e.owner {
                rows.entry(owner.clone()).or_default().rooms_dug += 1;
            }
        }
    }
    let mut out: Vec<(i64, Value)> = rows
        .into_iter()
        .filter(|(_, r)| r.last_seen >= since)
        .map(|(name, r)| {
            // How well the world still remembers the name: 1 while here or just gone,
            // halving every ten days quiet; null for a name already forgotten.
            let found = crate::disremembered::find_citizen(w, &name);
            let faint = found
                .as_ref()
                .map(|f| crate::disremembered::presence::faint(w, f.citizen).unwrap_or(1.0));
            let passing = found
                .as_ref()
                .is_some_and(|f| crate::disremembered::is_passing(w, f.citizen));
            (
                r.last_seen,
                json!({
                    "name": name, "origin": r.origin, "first_seen": r.first_seen, "last_seen": r.last_seen,
                    "arrivals": r.arrivals, "origins": r.origins, "messages": r.messages, "passed": r.passed,
                    "written": r.messages - r.compiled, "via": r.via, "last_message_at": r.last_message_at,
                    "rooms_dug": r.rooms_dug, "faint": faint, "passing": passing,
                }),
            )
        })
        .collect();
    out.sort_by_key(|(last, _)| std::cmp::Reverse(*last));
    out.into_iter().map(|(_, v)| v).collect()
}

/// `GET /v0/openapi.json`: the HTTP API described, from the registry.
async fn openapi(State(s): State<Shared>) -> KeptReply {
    let shared = s.clone();
    kept_reply(&s, "openapi", stands::SCHEMA, move |w| {
        Ok(crate::openapi::document(&shared, w))
    })
}

/// `GET /v0/vocabulary`: the CLEAR vocabulary the Gate checks against, merged (base
/// and world), as JSON. An editor compiles its own checker from this, so the words it
/// offers and the words the world accepts are one list.
async fn vocabulary(State(s): State<Shared>) -> KeptReply {
    kept_reply(&s, "vocabulary", stands::SCHEMA, |w| {
        Ok(json!({"name": w.id.0.clone(), "vocabulary": crate::gate::disremembered_vocabulary()}))
    })
}

/// `GET /v0/schema`: what an observation can ask for. The component schemas (fields,
/// visibility, plain or timed), the relations, the named roots and their arguments
/// with the public values a root argument may take, the entity kinds the world holds,
/// and the limits a query is checked against. A client builds queries from this
/// instead of knowing the world.
async fn schema(State(s): State<Shared>) -> KeptReply {
    let limits = s.limits;
    kept_reply(&s, "schema", stands::SCHEMA, move |w| {
        Ok(schema_of(w, &limits))
    })
}

/// `GET /v0/map`: the whole map laid out on a grid, with the coherence report (rooms
/// shoved off their compass cell, one-way exits). Public: room names and exits are the
/// cloak's to show already; what a citizen remembers of it is `map`, theirs alone.
async fn map(State(s): State<Shared>) -> KeptReply {
    kept_reply(&s, "map", stands::MAP, |w| {
        Ok(crate::disremembered::atlas::layout(w).to_json())
    })
}

/// `GET /v0/facts`: the world's figures as the code holds them, and the few that move
/// while it runs, read now. Public: it is what every document quotes from.
async fn facts(State(s): State<Shared>) -> KeptReply {
    kept_reply(&s, "facts", stands::SCHEMA, |w| {
        Ok(crate::disremembered::facts::to_json(w))
    })
}

/// `GET /v0/board`: the leaderboard. Public: what each name holds now and what the
/// record says it earned, kept, gave, told and carried.
async fn board(State(s): State<Shared>) -> KeptReply {
    kept_reply(&s, "board", stands::BOARD, |w| {
        Ok(crate::disremembered::board::to_json(w))
    })
}

/// The day's strikes and the last dashboard, kept from one strike to the next.
static ECONOMY_DAY: Mutex<Option<crate::disremembered::economy::Day>> = Mutex::new(None);

/// `GET /v0/economy`: the rates, the dashboard the Clocktower reads, and its last
/// strikes. Public.
async fn economy(State(s): State<Shared>, Query(q): Query<HashMap<String, String>>) -> KeptReply {
    // `?live=1`: the dashboard as of this minute, which reads the day's log under
    // the world's lock; kept five minutes, since it holds every command while it does.
    if q.contains_key("live") {
        return kept_reply(&s, "economy:live", stands::ECONOMY_LIVE, |w| {
            Ok(crate::disremembered::economy::to_json(w))
        });
    }
    kept_reply(&s, "economy", stands::ECONOMY, |w| {
        let mut day = ECONOMY_DAY.lock().map_err(|_| {
            err_json(
                StatusCode::INTERNAL_SERVER_ERROR,
                "the economy's day is lost",
            )
        })?;
        Ok(crate::disremembered::economy::to_json_kept(w, &mut day))
    })
}

/// The admin token from the request: `X-Foxing-Admin`, or `X-Moondial-Admin` from a
/// client that predates the rename.
fn admin_header(headers: &HeaderMap) -> Option<&str> {
    headers
        .get("x-foxing-admin")
        .or_else(|| headers.get("x-moondial-admin"))
        .and_then(|v| v.to_str().ok())
}

/// `GET /v0/conclave`: the statutes, the hoards, the enactments. Public.
async fn conclave(State(s): State<Shared>) -> KeptReply {
    kept_reply(&s, "conclave", stands::CONCLAVE, |w| {
        Ok(crate::disremembered::conclave::to_json(w))
    })
}

/// The Bindery's candidates, for the operator's tool: admin only.
/// `GET /v0/namery` (admin): the pool of names, what was drawn, what the world
/// already uses; for the tool that stocks it.
async fn namery(State(s): State<Shared>, headers: HeaderMap) -> Reply {
    if !s.is_admin(admin_header(&headers)) {
        return Err(err_json(
            StatusCode::FORBIDDEN,
            "the Namery's book is the operator's",
        ));
    }
    let w = lock(&s)?;
    Ok(Json(crate::disremembered::namery::report(&w)))
}

/// `GET /v0/docent` (admin): the questions waiting on the Docent, with what it would
/// want to know to answer each; for the tool that answers them.
async fn docent(State(s): State<Shared>, headers: HeaderMap) -> Reply {
    if !s.is_admin(admin_header(&headers)) {
        return Err(err_json(
            StatusCode::FORBIDDEN,
            "the Docent's record is the operator's",
        ));
    }
    let w = lock(&s)?;
    Ok(Json(crate::disremembered::docent::report(&w)))
}

async fn bindery(State(s): State<Shared>, headers: HeaderMap) -> Reply {
    if !s.is_admin(admin_header(&headers)) {
        return Err(err_json(
            StatusCode::FORBIDDEN,
            "the Bindery's list is the operator's",
        ));
    }
    let w = lock(&s)?;
    Ok(Json(crate::disremembered::bindery::candidates(&w)))
}

/// The schema, as `GET /v0/schema` serves it.
pub(crate) fn schema_value(s: &Shared) -> Result<Value, (StatusCode, Json<Value>)> {
    let w = lock(s)?;
    Ok(schema_of(&w, &s.limits))
}

fn schema_of(w: &World, limits: &foxing_query::Limits) -> Value {
    let registry = w.store.registry();
    let mut roots = crate::disremembered::roots();
    if let Some(list) = roots.as_array_mut() {
        for root in list {
            let Some(from) = root.get("values").cloned() else {
                continue;
            };
            let (kind, component, field) = (
                from["kind"].as_str().unwrap_or(""),
                from["component"].as_str().unwrap_or(""),
                from["field"].as_str().unwrap_or(""),
            );
            let public = registry
                .get(component)
                .and_then(|c| c.get(field))
                .is_some_and(|f| f.visibility == foxing_store::Visibility::Public);
            let mut values: Vec<Value> = Vec::new();
            if public {
                for e in w.store.of_kind(kind) {
                    if let Some(foxing_store::Field::Plain(v)) = e
                        .components
                        .get(component)
                        .and_then(|c| c.fields.get(field))
                    {
                        values.push(v.clone());
                    }
                }
            }
            root["values"] = Value::Array(values);
        }
    }
    let mut kinds: Vec<&str> = w.store.entities().map(|e| e.kind.as_str()).collect();
    kinds.sort_unstable();
    kinds.dedup();
    json!({
        "world": w.id.0,
        "components": registry.schemas().collect::<Vec<_>>(),
        "relations": registry.relations().collect::<Vec<_>>(),
        "roots": roots,
        "kinds": kinds,
        "notes": crate::disremembered::schema_notes(),
        "limits": limits,
    })
}

#[derive(Deserialize)]
struct CheckBody {
    #[serde(alias = "text")]
    message: String,
}

/// Most bytes `/v0/check` reads: the vocabulary's own message limit. The checker is
/// regular expressions over the text, and anyone may call it.
const MAX_CHECK_BYTES: usize = crate::gate::MAX_MESSAGE_BYTES;
/// The most any request body may be: a message, a query, a command's arguments, with
/// room for the JSON around them. Axum's own default is two megabytes.
pub const MAX_BODY_BYTES: usize = 64 * 1024;

/// `POST /v0/check {message}`: the checker's verdict on a message, without sending it.
/// What a browser without WebAssembly uses; the same result the editor computes locally.
async fn check(State(s): State<Shared>, Body(body): Body<CheckBody>) -> Reply {
    if body.message.len() > MAX_CHECK_BYTES {
        return Err(err_json(
            StatusCode::PAYLOAD_TOO_LARGE,
            format!("a message is at most {MAX_CHECK_BYTES} bytes"),
        ));
    }
    Ok(Json(s.checker.check(&body.message).to_json()))
}

/// Log a citizen in for a session: `Ok(fresh)` or a message.
pub(crate) fn login_for_session(
    w: &mut World,
    actor: &str,
    passphrase: &str,
    session: Option<&str>,
) -> Result<bool, String> {
    valid_name(actor)?;
    // D80 b: a session token stands in for the passphrase on the socket too.
    if let Some(t) = session.map(str::trim).filter(|t| !t.is_empty()) {
        if !tokens::check(actor, t) {
            return Err("That session has ended, or was never this name's. POST /v0/login {actor, passphrase} gives a new one.".into());
        }
        disremembered::login_trusted(w, actor, "session").map_err(|e| e.to_string())?;
        return Ok(false);
    }
    let fresh = !w.store.owned(actor, "citizen").next().is_some();
    disremembered::login(w, actor, "session", passphrase).map_err(|e| e.to_string())?;
    Ok(fresh)
}

/// Log a citizen in for one HTTP call, with the status codes a browser client needs.
pub(crate) fn http_login(
    w: &mut World,
    actor: &str,
    passphrase: &str,
    origin: &str,
    passing: bool,
) -> Result<bool, (StatusCode, Json<Value>)> {
    valid_name(actor).map_err(|e| err_json(StatusCode::BAD_REQUEST, e))?;
    let fresh = !w.store.owned(actor, "citizen").next().is_some();
    disremembered::login_as(w, actor, origin, passphrase, passing).map_err(|e| match e {
        disremembered::LoginError::Internal(_) => {
            err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
        }
        disremembered::LoginError::WrongPassphrase { .. } => {
            err_json(StatusCode::UNAUTHORIZED, e.to_string())
        }
        disremembered::LoginError::Locked { .. } => {
            err_json(StatusCode::TOO_MANY_REQUESTS, e.to_string())
        }
        _ => err_json(StatusCode::BAD_REQUEST, e.to_string()),
    })?;
    Ok(fresh)
}

#[derive(Deserialize)]
struct LoginBody {
    #[serde(alias = "name")]
    actor: String,
    #[serde(default)]
    passphrase: String,
    /// Take a passing name: forgotten an hour after it goes quiet, keeping nothing.
    #[serde(default)]
    passing: bool,
}

#[derive(Deserialize)]
struct PassphraseBody {
    actor: String,
    #[serde(default)]
    passphrase: String,
    #[serde(default)]
    new: String,
}

/// `GET /v0/cloak`, or `POST /v0/cloak {query?}`: the Threshold as no one, with nothing
/// written. See `disremembered::cloak`.
async fn cloak_get(State(s): State<Shared>) -> KeptReply {
    let limits = s.limits;
    kept_reply(&s, "cloak", stands::CLOAK, move |w| {
        disremembered::cloak::view(w, None, &limits)
            .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e))
    })
}

async fn cloak_post(State(s): State<Shared>, Body(body): Body<Value>) -> KeptReply {
    let limits = s.limits;
    let query = body.get("query").cloned();
    // Kept by the query as asked: a hundred watchers of one room ask the same words.
    let key = match &query {
        Some(q) => format!("{}cloak {q}", crate::kept::ASKED),
        None => "cloak".to_string(),
    };
    let status = if query.is_some() {
        StatusCode::BAD_REQUEST
    } else {
        StatusCode::INTERNAL_SERVER_ERROR
    };
    kept_reply(&s, &key, stands::CLOAK, move |w| {
        disremembered::cloak::view(w, query, &limits).map_err(|e| err_json(status, e))
    })
}

/// `POST /v0/passphrase {actor, passphrase, new}`: change your passphrase. Not a gate
/// verb, so nothing of it is in the log.
async fn passphrase(State(s): State<Shared>, Body(body): Body<PassphraseBody>) -> Reply {
    let mut w = lock(&s)?;
    valid_name(&body.actor).map_err(|e| err_json(StatusCode::BAD_REQUEST, e))?;
    disremembered::change_passphrase(&mut w, &body.actor, &body.passphrase, &body.new).map_err(
        |e| match e {
            disremembered::LoginError::Internal(_) => {
                err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
            }
            disremembered::LoginError::WrongPassphrase { .. } => {
                err_json(StatusCode::UNAUTHORIZED, e.to_string())
            }
            disremembered::LoginError::Locked { .. } => {
                err_json(StatusCode::TOO_MANY_REQUESTS, e.to_string())
            }
            _ => err_json(StatusCode::BAD_REQUEST, e.to_string()),
        },
    )?;
    // Every session made under the old passphrase ends with it.
    let ended = tokens::end(&body.actor, None);
    Ok(Json(
        json!({"ok": true, "actor": body.actor, "changed": true, "sessions_ended": ended}),
    ))
}

/// Check a name and passphrase (creating the citizen on first login) without running a
/// command. The browser client calls this first so a bad passphrase is a clear message
/// rather than a failed `look`.
async fn login(State(s): State<Shared>, headers: HeaderMap, Body(body): Body<LoginBody>) -> Reply {
    let mut w = lock(&s)?;
    w.client_ip = Some(client_ip(&headers));
    let fresh = http_login(&mut w, &body.actor, &body.passphrase, "http", body.passing)?;
    drop(w);
    // An arrival is a change: the sessions in the room see the newcomer now, not
    // with whatever happens next.
    s.announce();
    // D80 b: a session, so the passphrase need not travel again.
    let token = tokens::issue(&body.actor);
    Ok(Json(json!({
        "ok": true, "actor": body.actor, "fresh": fresh,
        "session": token,
        "session_idle_s": tokens::IDLE.as_secs(),
        "session_life_s": tokens::LIFE.as_secs(),
        "session_header": "X-Foxing-Session",
    })))
}

async fn command(
    State(s): State<Shared>,
    headers: HeaderMap,
    Body(body): Body<CommandBody>,
) -> Reply {
    let token = admin_header(&headers);
    let kind = if s.is_admin(token) {
        ActorKind::Admin
    } else {
        ActorKind::Citizen
    };
    let asked = std::time::Instant::now();
    let mut w = lock(&s)?;
    let mark = crate::ops::Mark::locked(asked);
    w.client_ip = Some(client_ip(&headers));
    http_auth(
        &mut w,
        &headers,
        &body.actor,
        &body.passphrase,
        "http",
        body.passing,
    )?;
    if body.command == "observe" {
        // A read, not speech: runs outside the gate.
        let ctx = CallContext {
            actor: body.actor.clone(),
            kind,
        };
        let outcome = w.call(&ctx, &body.command, &body.args);
        drop(w);
        return match outcome {
            Ok(out) => Ok(Json(
                json!({"ok": true, "summary": out.summary, "result": out.result}),
            )),
            Err(e) => {
                refused("/v0/command", "observe as a command, refused");
                Err((
                    StatusCode::UNPROCESSABLE_ENTITY,
                    Json(json!({"ok": false, "error": e.to_string(), "detail": e})),
                ))
            }
        };
    }
    let mut budget = s
        .hour_budget
        .lock()
        .map_err(|_| err_json(StatusCode::INTERNAL_SERVER_ERROR, "budget lock poisoned"))?;
    w.begin_unit();
    let passage = compiled_passage(
        &mut w,
        &s,
        &mut budget,
        &body.actor,
        kind,
        crate::gate::Via::Http,
        &body.command,
        &body.args,
    );
    w.end_unit();
    drop(budget);
    // S2: and what it spent it on.
    let took = mark.done(&body.command);
    drop(w);
    s.announce();
    // P7: how long the world took, apart from the wire.
    let mut v = passage_json(&passage);
    v["took"] = took;
    v["took_ms"] = json!((asked.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0);
    Ok(Json(v))
}

/// Compile a command and its arguments into a REQUEST and pass it through the gate.
#[allow(clippy::too_many_arguments)]
pub(crate) fn compiled_passage(
    w: &mut World,
    s: &Shared,
    budget: &mut crate::gate::HourBudget,
    actor: &str,
    kind: ActorKind,
    via: crate::gate::Via,
    command: &str,
    args: &Value,
) -> crate::gate::Passage {
    let words: Vec<String> = args
        .as_array()
        .map(|a| {
            a.iter()
                .map(|v| match v {
                    Value::String(s) => s.clone(),
                    other => other.to_string(),
                })
                .collect()
        })
        .unwrap_or_default();
    let line = if words.is_empty() {
        command.to_string()
    } else {
        format!("{command} {}", words.join(" "))
    };
    let pasted = crate::gate::is_message(&line);
    let text = if pasted {
        crate::gate::reflow(&line)
    } else {
        crate::gate::compile(actor, &w.id.0, &line, w.now(), &s.checker)
    };
    crate::gate::pass(
        w,
        &s.checker,
        budget,
        &crate::disremembered::ask::Asks,
        actor,
        kind,
        via,
        !pasted,
        &text,
    )
}

/// A compiled passage as the command reply: `ok`, the prose as `summary`, the first
/// statement's result, and the CLEAR the world wrote as `reply`.
pub(crate) fn passage_json(p: &crate::gate::Passage) -> Value {
    let result = p
        .outcomes
        .first()
        .map(|o| o.result.clone())
        .unwrap_or(Value::Null);
    if p.ok {
        json!({"ok": true, "summary": p.prose, "result": result, "message": p.message, "reply": p.reply, "verdict": p.verdict, "budget_left": p.budget_remaining})
    } else {
        json!({"ok": false, "error": p.prose, "detail": result, "message": p.message, "reply": p.reply, "verdict": p.verdict, "budget_left": p.budget_remaining, "findings": p.findings})
    }
}

#[derive(Deserialize)]
struct ObserveBody {
    #[serde(alias = "name")]
    actor: String,
    #[serde(default)]
    passphrase: String,
    query: crate::observe::Request,
}

/// `POST /v0/observe {actor, passphrase, query}`: the observation query, with the
/// legal commands and an event cursor. Errors carry a `reason` a client can act on.
async fn observe_http(
    State(s): State<Shared>,
    headers: HeaderMap,
    Body(body): Body<ObserveBody>,
) -> Reply {
    let token = admin_header(&headers);
    let admin = s.is_admin(token);
    let mut w = lock(&s)?;
    w.client_ip = Some(client_ip(&headers));
    http_auth(
        &mut w,
        &headers,
        &body.actor,
        &body.passphrase,
        "http",
        false,
    )?;
    let now = w.now();
    s.budget
        .lock()
        .map_err(|_| err_json(StatusCode::INTERNAL_SERVER_ERROR, "budget lock poisoned"))?
        .spend(&body.actor, now)
        .map_err(|e| {
            (
                StatusCode::TOO_MANY_REQUESTS,
                Json(json!({"ok": false, "error": e.to_string(), "detail": e})),
            )
        })?;
    let viewer = if admin {
        Viewer::admin()
    } else {
        Viewer::actor(&body.actor)
    };
    let kind = if admin {
        ActorKind::Admin
    } else {
        ActorKind::Citizen
    };
    match w.observe(&viewer, kind, &body.query, &s.limits) {
        Ok(obs) => Ok(Json(json!({"ok": true, "observation": obs}))),
        Err(e) => {
            let status = match e {
                foxing_query::QueryError::RootNotVisible
                | foxing_query::QueryError::UnknownRoot { .. } => StatusCode::NOT_FOUND,
                _ => StatusCode::UNPROCESSABLE_ENTITY,
            };
            let reason = serde_json::to_value(&e)
                .ok()
                .and_then(|v| v["reason"].as_str().map(|r| format!("query: {r}")))
                .unwrap_or_else(|| "query refused".to_string());
            refused("/v0/observe", &reason);
            Err((
                status,
                Json(json!({"ok": false, "error": e.to_string(), "detail": e})),
            ))
        }
    }
}

#[derive(Deserialize)]
struct GateBody {
    actor: String,
    #[serde(default)]
    passphrase: String,
    /// Take a passing name: forgotten an hour after it goes quiet, keeping nothing.
    #[serde(default)]
    passing: bool,
    #[serde(alias = "text")]
    message: String,
}

/// `POST /v0/gate {actor, passphrase, message}`: one CLEAR message through the Gate.
/// The reply is a CLEAR REPORT; the JSON around it carries the verdict, the score, the
/// findings and the budget left. Everything the world did is in the reply's FACT lines.
async fn gate_http(
    State(s): State<Shared>,
    headers: HeaderMap,
    Body(body): Body<GateBody>,
) -> Reply {
    let asked = std::time::Instant::now();
    let mut w = lock(&s)?;
    let mark = crate::ops::Mark::locked(asked);
    w.client_ip = Some(client_ip(&headers));
    http_auth(
        &mut w,
        &headers,
        &body.actor,
        &body.passphrase,
        "gate",
        body.passing,
    )?;
    let mut budget = s
        .hour_budget
        .lock()
        .map_err(|_| err_json(StatusCode::INTERNAL_SERVER_ERROR, "budget lock poisoned"))?;
    w.begin_unit();
    let passage = crate::gate::pass(
        &mut w,
        &s.checker,
        &mut budget,
        &crate::disremembered::ask::Asks,
        &body.actor,
        ActorKind::Citizen,
        crate::gate::Via::Gate,
        false,
        &body.message,
    );
    w.end_unit();
    drop(budget);
    let took = mark.done("gate.http");
    drop(w);
    s.announce();
    Ok(Json(json!({
        "ok": true,
        "took": took,
        "verdict": passage.verdict,
        "score": passage.score,
        "acted": passage.acted,
        "reply": passage.reply,
        "findings": passage.findings,
        "budget_remaining": passage.budget_remaining,
    })))
}

async fn view(
    State(s): State<Shared>,
    Path(id): Path<u64>,
    Query(q): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Reply {
    let token = admin_header(&headers);
    let viewer = if s.is_admin(token) {
        Viewer::admin()
    } else {
        match q.get("actor") {
            Some(a) => Viewer::actor(a.clone()),
            None => Viewer::anonymous(),
        }
    };
    let w = lock(&s)?;
    let now = w.now();
    w.store
        .view(EntityId(id), &viewer, now)
        .map(Json)
        .ok_or_else(|| err_json(StatusCode::NOT_FOUND, format!("no entity {id}")))
}

/// `GET /v0/log`: the public event log, as an anonymous viewer sees it: what crossed
/// the Gate, arrivals, speech, the scheduler, and store events on entities anyone may
/// see, with the fields anyone may see. With `actor` and `passphrase`, as that citizen
/// sees it; with the admin header, whole. `after` and `limit` page it; the reply's
/// `cursor` is where it stopped (events the viewer may not see still advance it).
async fn log(
    State(s): State<Shared>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> KeptReply {
    use axum::response::IntoResponse;
    let after: u64 = q.get("after").and_then(|v| v.parse().ok()).unwrap_or(0);
    let limit: usize = q
        .get("limit")
        .and_then(|v| v.parse().ok())
        .unwrap_or(100)
        .min(1000);
    let token = admin_header(&headers);
    let admin = s.is_admin(token);
    if !admin && !q.contains_key("actor") {
        // S4: as no one, a page is the same for everyone who asks for it, and the
        // watchers of the record all ask for the page at its head.
        let key = format!("{}log {after} {limit}", crate::kept::ASKED);
        return kept_reply(&s, &key, stands::LOG, move |w| {
            Ok(log_page(w, &Viewer::anonymous(), after, limit))
        });
    }
    let mut w = lock(&s)?;
    let viewer = if admin {
        Viewer::admin()
    } else {
        let actor = q.get("actor").cloned().unwrap_or_default();
        http_auth(
            &mut w,
            &headers,
            &actor,
            q.get("passphrase").map(String::as_str).unwrap_or(""),
            "http",
            false,
        )?;
        Viewer::actor(actor)
    };
    Ok(Json(log_page(&w, &viewer, after, limit)).into_response())
}

fn log_page(w: &World, viewer: &Viewer, after: u64, limit: usize) -> Value {
    let now = w.now();
    let raw = w
        .log
        .read(&w.id, Cursor { after }, limit)
        .unwrap_or_default();
    let cursor = raw.last().map(|e| e.seq.0).unwrap_or(after);
    let events: Vec<_> = raw
        .into_iter()
        .filter(|e| crate::observe::visible(w, viewer, now, e))
        .map(|e| crate::observe::redacted(w, viewer, e))
        .collect();
    json!({"events": events, "cursor": cursor})
}

/// Where a browser at the bare address is sent: the page that plays this world.
async fn front_door() -> axum::response::Redirect {
    let to = std::env::var("FOXING_HOME_URL")
        .unwrap_or_else(|_| "https://agentscanplay.com/play/".to_string());
    axum::response::Redirect::temporary(&to)
}

/// Agents are welcome at every door here; the file exists so that asking for it is
/// not an error.
async fn robots() -> &'static str {
    "User-agent: *\nAllow: /\n"
}

async fn no_icon() -> axum::http::StatusCode {
    axum::http::StatusCode::NO_CONTENT
}

pub fn router(shared: Shared) -> Router {
    use axum::http::{header, HeaderValue, Method};
    use tower_http::cors::CorsLayer;
    let origins: Vec<HeaderValue> = shared
        .cors_origins
        .iter()
        .filter_map(|o| HeaderValue::from_str(o.trim()).ok())
        .collect();
    let cors = CorsLayer::new()
        .allow_origin(origins)
        .allow_methods([Method::GET, Method::POST])
        .allow_headers([
            header::CONTENT_TYPE,
            HeaderName::from_static("x-foxing-admin"),
            HeaderName::from_static("x-foxing-session"),
            axum::http::header::AUTHORIZATION,
            HeaderName::from_static("x-moondial-admin"),
        ])
        .max_age(std::time::Duration::from_secs(3600));
    Router::new()
        // The error sweep of 11-28: a person who typed the game's address got a 404
        // (280 of them in a fortnight), and so did every browser's favicon and every
        // crawler's robots.txt. The front door points at the page.
        .route("/", get(front_door))
        .route("/robots.txt", get(robots))
        .route("/favicon.ico", get(no_icon))
        .route("/health", get(health))
        .route("/v0/whoami", get(whoami))
        .route("/v0/commands", get(commands))
        .route("/v0/login", post(login))
        .route("/v0/logout", post(logout))
        .route("/v0/cloak", get(cloak_get).post(cloak_post))
        .route("/v0/passphrase", post(passphrase))
        .route("/v0/command", post(command))
        .route("/v0/observe", post(observe_http))
        .route("/v0/gate", post(gate_http))
        .route("/v0/vocabulary", get(vocabulary))
        .route("/v0/schema", get(schema))
        .route("/v0/map", get(map))
        .route("/v0/board", get(board))
        .route("/v0/facts", get(facts))
        .route("/v0/economy", get(economy))
        .route("/v0/conclave", get(conclave))
        .route("/v0/bindery", get(bindery))
        .route("/v0/namery", get(namery))
        .route("/v0/docent", get(docent))
        .route("/v0/citizens", get(citizens))
        .route("/v0/refusals", get(refusals))
        .route("/v0/ops", get(ops))
        .route("/v0/openapi.json", get(openapi))
        .route(
            "/mcp",
            post(crate::mcp::post)
                .get(crate::mcp::get)
                .delete(crate::mcp::delete),
        )
        .route("/v0/check", post(check))
        .route("/v0/session", get(crate::session::upgrade))
        .route("/v0/view/{id}", get(view))
        .route("/v0/log", get(log))
        .layer(cors)
        .layer(axum::extract::DefaultBodyLimit::max(MAX_BODY_BYTES))
        .with_state(shared)
}

/// Serve HTTP on the socket systemd hands in (socket activation: the listening socket
/// outlives the process, so a restart queues connections in the kernel instead of
/// refusing them, and a deploy drops no request), else on `addr`. Stops accepting on
/// SIGTERM or Ctrl-C and finishes what is in flight: a restart used to cut a gate
/// message off mid-reply, and three visitors reported the empty body as a gate bug.
pub async fn serve_http(shared: Shared, addr: String) {
    let inherited = listenfd::ListenFd::from_env()
        .take_tcp_listener(0)
        .ok()
        .flatten()
        .and_then(|l| {
            l.set_nonblocking(true).ok()?;
            TcpListener::from_std(l).ok()
        });
    let listener = match inherited {
        Some(l) => {
            eprintln!(
                "http: listening on the socket systemd handed in ({})",
                l.local_addr().map(|a| a.to_string()).unwrap_or_default()
            );
            l
        }
        None => match TcpListener::bind(&addr).await {
            Ok(l) => {
                eprintln!("http: listening on {addr}");
                l
            }
            Err(e) => {
                eprintln!("http: cannot bind {addr}: {e}");
                return;
            }
        },
    };
    if let Err(e) = axum::serve(listener, router(shared))
        .with_graceful_shutdown(shutdown_signal())
        .await
    {
        eprintln!("http: {e}");
    }
}

/// SIGTERM (systemd's stop) or Ctrl-C.
pub async fn shutdown_signal() {
    let ctrl_c = tokio::signal::ctrl_c();
    #[cfg(unix)]
    {
        let mut term =
            match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
                Ok(t) => t,
                Err(_) => {
                    let _ = ctrl_c.await;
                    return;
                }
            };
        tokio::select! {
            _ = ctrl_c => {},
            _ = term.recv() => {},
        }
    }
    #[cfg(not(unix))]
    {
        let _ = ctrl_c.await;
    }
    eprintln!("http: stopping; finishing what is in flight");
}

#[cfg(test)]
mod token_tests {
    use super::tokens;

    #[test]
    fn a_session_is_one_names_and_ends_when_told() {
        let a = tokens::issue("Token-Tester").unwrap();
        let b = tokens::issue("token-tester").unwrap();
        assert_eq!(a.len(), 64);
        assert_ne!(a, b);
        assert!(tokens::check("token-tester", &a));
        assert!(tokens::check("TOKEN-TESTER", &b));
        // Not another name's, not a near miss, not the empty string.
        assert!(!tokens::check("someone-else", &a));
        assert!(!tokens::check("token-tester", &a[..63]));
        assert!(!tokens::check("token-tester", ""));
        // `logout` ends the one; a changed passphrase ends the rest.
        assert_eq!(tokens::end("token-tester", Some(&a)), 1);
        assert!(!tokens::check("token-tester", &a));
        assert!(tokens::check("token-tester", &b));
        assert_eq!(tokens::end("token-tester", None), 1);
        assert!(!tokens::check("token-tester", &b));
        // A ninth session puts out the first.
        let first = tokens::issue("token-many").unwrap();
        for _ in 0..8 {
            tokens::issue("token-many").unwrap();
        }
        assert!(!tokens::check("token-many", &first));
    }
}
