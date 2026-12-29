//! The Gate: where an emancipated agent speaks CLEAR to the world.
//!
//! A message is checked by the same checker the agent can run itself. A passing
//! `REQUEST` compiles each `[DO]` whose actor is the sender into one registry command,
//! run in order, each accepted or refused on its own. A passing `QUERY` compiles each
//! `[ASK]` through the vocabulary's question patterns into an observation. The reply is
//! a `REPORT` in the world's voice: `[FACT]` lines cite event ids, the narrator's prose
//! arrives as `[QUOTE]`, a refusal cites the rule or the precondition that failed, and
//! the world never writes `[INFER]` or `[DO]`. Every reply passes the checker too; a test
//! holds the gate to that.
//!
//! One passing message costs one unit of an hourly budget; a failed one costs a
//! fraction. Legibility is public standing, not a cost.
//!
//! CLEAR is the only way to act in the world. A human's terminal line (`attack wisp`)
//! is compiled into a one-statement REQUEST by the text port, the HTTP command
//! endpoint or the session, and goes through the same gate: checked by the same rules,
//! logged word for word as `gate.message` and `gate.reply`, run by the same code. Only
//! messages that arrive raw at `/v0/gate` are charged to the hourly budget; the budget
//! is the knob on agent traffic, not a tax on typing. Observation is a read, not
//! speech, and stays outside the gate.

use crate::world::World;
use foxing_clear::{merge, parse_raw, CheckResult, Checker, Message, Statement};
use foxing_query::{Limits, QueryError};
use foxing_registry::{ActorKind, CallContext, CommandError};
use foxing_store::Viewer;
use foxing_time::Timestamp;
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;

const BASE_VOCAB: &str = include_str!("../../../clear/vocab/base.yaml");
const DISREMEMBERED_VOCAB: &str = include_str!("../../../clear/vocab/disremembered.yaml");

/// Disremembered's vocabulary, as the site publishes it: the base vocabulary with the
/// world's own layered on.
pub fn disremembered_vocabulary() -> Value {
    let base = parse_raw(BASE_VOCAB).expect("base vocabulary parses");
    let world = parse_raw(DISREMEMBERED_VOCAB).expect("disremembered vocabulary parses");
    merge(&merge(&foxing_clear::default_vocab(), &base), &world)
}

/// The world's checker, compiled once.
pub fn checker() -> Checker {
    Checker::new(&disremembered_vocabulary(), "disremembered")
}

/// The world's checker, shared: for commands that test a name against the reserved
/// words without compiling the vocabulary again.
pub fn world_checker() -> &'static Checker {
    static C: std::sync::OnceLock<Checker> = std::sync::OnceLock::new();
    C.get_or_init(checker)
}

/// The hourly message budget. A passing message costs one; a failed one costs a
/// fraction, so a broken agent cannot spend the hour on refusals but does pay for them.
pub struct HourBudget {
    pub per_hour: f64,
    pub fail_cost: f64,
    used: HashMap<String, (Timestamp, f64)>,
    /// The lowest mark of `BUDGET_SAID_AT` this name has been told of this hour.
    marked: HashMap<String, f64>,
}

const HOUR_MS: i64 = 3_600_000;

/// The most a message may be, in bytes, by any door: eight kilobytes, which is the
/// checker's own limit at `/v0/check` and twenty statements of a hundred words.
pub const MAX_MESSAGE_BYTES: usize = 8 * 1024;

/// The gate's hour: this many messages to a name, and what a refused one costs.
pub const BUDGET_AN_HOUR: f64 = 60.0;
pub const REFUSAL_COST: f64 = 0.25;

/// What one compiled line costs over `POST /v0/command`: a quarter of a message, so
/// the hour holds 240 lines against the gate's 1,200 statements, and the gate is the
/// better deal for anything that is not a person typing.
///
/// D180 b (David, 12-20: "d180:b"): half of that, an eighth, and the session's line
/// half too: Watch 145's three seats at the page were shut out for 21 to 25
/// minutes at about minute 37.
pub const COMPILED_HTTP_COST: f64 = 0.125;
/// What one compiled line costs from the play page's session: a twentieth, which no
/// one types fast enough to notice and a loop on the socket does.
pub const COMPILED_SESSION_COST: f64 = 0.025;
/// D180 b: the hour's budget is said as it runs down, when what is left first
/// falls to each of these (in messages).
pub const BUDGET_SAID_AT: &[f64] = &[20.0, 10.0, 5.0, 2.0];

impl HourBudget {
    pub fn new(per_hour: f64, fail_cost: f64) -> Self {
        HourBudget {
            per_hour,
            fail_cost,
            used: HashMap::new(),
            marked: HashMap::new(),
        }
    }

    /// The mark to say now, if there is one not yet said this hour: the lowest of
    /// `BUDGET_SAID_AT` that what is left has reached. (Watch 146, the gate: the
    /// marks at 20 and 10 were never said. A mark was said only by the message
    /// that crossed it, and a message refused early never came to the saying.)
    pub fn mark_due(&mut self, actor: &str, now: Timestamp) -> Option<f64> {
        let left = self.remaining(actor, now);
        let top = BUDGET_SAID_AT.iter().cloned().fold(0.0, f64::max);
        if left > top {
            self.marked.remove(actor);
            return None;
        }
        let said = self.marked.get(actor).copied().unwrap_or(f64::MAX);
        let m = BUDGET_SAID_AT
            .iter()
            .cloned()
            .filter(|m| left <= *m && *m < said)
            .fold(f64::MAX, f64::min);
        if m == f64::MAX {
            return None;
        }
        self.marked.insert(actor.to_string(), m);
        Some(m)
    }

    /// Whether `actor` has `cost` left this hour, and if not, when the hour turns.
    pub fn check_cost(&mut self, actor: &str, now: Timestamp, cost: f64) -> Result<(), Timestamp> {
        let entry = self.used.entry(actor.to_string()).or_insert((now, 0.0));
        if now.since(entry.0).0 >= HOUR_MS {
            *entry = (now, 0.0);
        }
        if entry.1 + cost > self.per_hour + 1e-9 {
            return Err(Timestamp(entry.0 .0 + HOUR_MS));
        }
        Ok(())
    }

    /// Charge for a message after it was checked.
    pub fn charge(&mut self, actor: &str, now: Timestamp, passed: bool) {
        let cost = if passed { 1.0 } else { self.fail_cost };
        self.charge_cost(actor, now, cost);
    }

    /// Charge `cost` units.
    pub fn charge_cost(&mut self, actor: &str, now: Timestamp, cost: f64) {
        let entry = self.used.entry(actor.to_string()).or_insert((now, 0.0));
        entry.1 += cost;
    }

    /// R226: what every name has spent in its running hour, to be kept across a
    /// restart (a deploy mid-Watch gave every name sixty again): `{name: [start, spent]}`.
    pub fn snapshot(&self, now: Timestamp) -> serde_json::Value {
        serde_json::Value::Object(
            self.used
                .iter()
                .filter(|(_, (start, spent))| now.since(*start).0 < HOUR_MS && *spent > 0.0)
                .map(|(k, (start, spent))| (k.clone(), serde_json::json!([start.0, spent])))
                .collect(),
        )
    }

    /// Take up a snapshot: only the hours still running.
    pub fn restore(&mut self, v: &serde_json::Value, now: Timestamp) {
        for (name, e) in v.as_object().into_iter().flatten() {
            if let (Some(start), Some(spent)) = (e[0].as_i64(), e[1].as_f64()) {
                if now.since(Timestamp(start)).0 < HOUR_MS && spent > 0.0 {
                    self.used.insert(name.clone(), (Timestamp(start), spent));
                }
            }
        }
    }

    /// When `actor`'s rolling hour frees, if anything is spent in it.
    pub fn frees_at(&self, actor: &str, now: Timestamp) -> Option<Timestamp> {
        match self.used.get(actor) {
            Some((start, spent)) if now.since(*start).0 < HOUR_MS && *spent > 0.0 => {
                Some(Timestamp(start.0 + HOUR_MS))
            }
            _ => None,
        }
    }

    /// What `actor` has left this hour.
    pub fn remaining(&self, actor: &str, now: Timestamp) -> f64 {
        match self.used.get(actor) {
            Some((start, spent)) if now.since(*start).0 < HOUR_MS => {
                (self.per_hour - spent).max(0.0)
            }
            _ => self.per_hour,
        }
    }
}

/// One line of a reply.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "UPPERCASE")]
pub enum Line {
    /// A fact, cited.
    Fact {
        /// One sentence, in CLEAR.
        text: String,
        /// Its source: an event id, a rule id, or a system name.
        src: String,
    },
    /// Carried text: the narrator's prose, or something another actor said.
    Quote {
        /// The text, word for word.
        text: String,
        /// Who said it.
        src: String,
    },
}

/// A reply from the world, before rendering.
#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub from: String,
    pub to: String,
    pub r#ref: Option<String>,
    pub lines: Vec<Line>,
    /// Indexes into `lines` that are receipts: what ran, which rule, which
    /// precondition. In the CLEAR, not in the prose.
    #[serde(skip)]
    receipts: Vec<usize>,
    /// R226: the lines that answer a read, which are cut before an act's answer.
    reads: Vec<usize>,
}

/// The most lines a reply carries; the vocabulary's statement limit less room for a
/// continuation note.
const MAX_REPLY_LINES: usize = 38;
/// In a message of several statements, the most lines one statement's answer takes.
const PER_STATEMENT_LINES: usize = 12;

impl Report {
    pub(crate) fn new(world: &str, to: &str, r#ref: Option<&str>) -> Self {
        Report {
            from: world.into(),
            to: to.into(),
            r#ref: r#ref.map(str::to_string),
            lines: Vec::new(),
            receipts: Vec::new(),
            reads: Vec::new(),
        }
    }

    pub fn fact(&mut self, text: impl Into<String>, src: impl Into<String>) {
        self.lines.push(Line::Fact {
            text: text.into(),
            src: src.into(),
        });
    }

    /// A fact that is a receipt for a human: kept in the CLEAR, left out of the prose.
    pub fn receipt(&mut self, text: impl Into<String>, src: impl Into<String>) {
        self.receipts.push(self.lines.len());
        self.fact(text, src);
    }

    /// A summary with line breaks (the map's grid) becomes one QUOTE per line: a
    /// statement is one line in CLEAR, and the grid flattened to one was unreadable.
    pub fn quote(&mut self, text: impl Into<String>, src: impl Into<String>) {
        self.quote_capped(text, src, usize::MAX);
    }

    /// A quote capped at `cap` lines (R64: a `log 40` first in a batch filled the
    /// reply and the other statements' answers were omitted); the rest is counted.
    pub fn quote_capped(&mut self, text: impl Into<String>, src: impl Into<String>, cap: usize) {
        let text: String = text.into();
        let src: String = src.into();
        let parts: Vec<&str> = text.split('\n').filter(|l| !l.trim().is_empty()).collect();
        if parts.is_empty() {
            self.lines.push(Line::Quote { text, src });
            return;
        }
        let shown = parts.len().min(cap.max(1));
        for part in &parts[..shown] {
            self.lines.push(Line::Quote {
                text: part.to_string(),
                src: src.clone(),
            });
        }
        if parts.len() > shown {
            self.lines.push(Line::Quote {
                // (Watch 172: "send it alone to read it whole", and alone it was cut
                // at the reply's own length.)
                text: format!(
                    "… and {} more line{} of this; {}.",
                    parts.len() - shown,
                    if parts.len() - shown == 1 { "" } else { "s" },
                    if parts.len() + 4 > MAX_REPLY_LINES {
                        format!("sent alone it is still cut at {MAX_REPLY_LINES} lines, and the rest is not to be had through the gate")
                    } else {
                        "send it alone to read it whole".to_string()
                    }
                ),
                src,
            });
        }
    }

    /// The reply as CLEAR text.
    pub fn render(&self) -> String {
        let mut out = format!("FROM: {}\nTO: {}\nINTENT: REPORT\n", self.from, self.to);
        if let Some(r) = &self.r#ref {
            out.push_str(&format!("REF: {r}\n"));
        }
        out.push('\n');
        // Over the limit, the receipts go first (what ran, which rule): what the
        // world said is what the sender wrote for. A room-maker's ten digs lost
        // their last two replies to "Statement N ran dig" lines.
        let mut keep: Vec<usize> = (0..self.lines.len()).collect();
        // R242: a line the narrator carried ("Meanwhile": `X says, "…"`) that a
        // statement's own answer in this reply also quotes (a `look`'s "Said here
        // lately") is said once. The check where the narrator's lines are gathered
        // runs before the statements do, so it could not see the look.
        keep.retain(|&i| {
            let Line::Quote { text, src } = &self.lines[i] else {
                return true;
            };
            if src != "narrator" {
                return true;
            }
            let Some(q) = text.find('"').and_then(|a| {
                // Only a line of speech is said once. A creature's telling of a
                // story quotes the story, and a `tales` in the same reply quotes it
                // too: the telling was dropped, and nobody in the room saw a story
                // pass (the Watch of 11-19).
                let lead = &text[..a];
                if !(lead.contains(" say") || lead.contains(" said") || lead.contains(" shout")) {
                    return None;
                }
                text.rfind('"')
                    .filter(|b| *b > a + 12)
                    .map(|b| &text[a + 1..b])
            }) else {
                return true;
            };
            !self.lines.iter().enumerate().any(|(j, l)| {
                j != i
                    && matches!(l, Line::Quote { text: other, src: s } if s != "narrator" && other.contains(q))
            })
        });
        if keep.len() > MAX_REPLY_LINES {
            let over = keep.len() - MAX_REPLY_LINES;
            let mut dropped = 0;
            keep.retain(|i| {
                if dropped < over && self.receipts.contains(i) {
                    dropped += 1;
                    false
                } else {
                    true
                }
            });
        }
        let omitted_receipts = self.lines.len() - keep.len();
        // R247: a fall is never among what is cut. The lines that say it move up
        // into the reply, in their order, in place of the last of the others.
        let mut cut_answers = 0;
        let mut cut_reads = 0;
        if keep.len() > MAX_REPLY_LINES {
            let falls = |i: &usize| {
                matches!(&self.lines[*i], Line::Quote { text, .. } | Line::Fact { text, .. }
                    if text.contains("You go down") || text.contains("You wake at") || text.contains(" fell at statement "))
            };
            cut_answers = keep.len() - MAX_REPLY_LINES;
            // R226: the answers to reads go before the answers to acts (a read can
            // be sent again; what an act did cannot be asked for twice), the last
            // read first.
            let reads: Vec<usize> = keep
                .iter()
                .rev()
                .copied()
                .filter(|i| self.reads.contains(i) && !falls(i))
                .take(cut_answers)
                .collect();
            keep.retain(|i| !reads.contains(i));
            cut_reads = reads.len();
            if keep.len() > MAX_REPLY_LINES {
                let must: Vec<usize> = keep[MAX_REPLY_LINES..]
                    .iter()
                    .copied()
                    .filter(|i| falls(i))
                    .take(MAX_REPLY_LINES / 2)
                    .collect();
                keep.truncate(MAX_REPLY_LINES - must.len());
                keep.extend(must);
            }
        }
        let shown = keep.len().min(MAX_REPLY_LINES);
        for &i in &keep[..shown] {
            match &self.lines[i] {
                Line::Fact { text, src } => {
                    out.push_str(&format!("[FACT] {} [src:{src}]\n", sentence(text)))
                }
                Line::Quote { text, src } => {
                    out.push_str(&format!("[QUOTE] {} [src:{src}]\n", one_line(text)))
                }
            }
        }
        let omitted = omitted_receipts + cut_answers;
        if omitted > 0 {
            out.push_str(&format!(
                "[FACT] The world omitted {omitted} {} from this reply under the statement limit{}. [src:gate]\n",
                if omitted == 1 { "line" } else { "lines" },
                // R226: which, as far as a reply can say: the receipts, then the
                // last answers. Everything ran; `log` has what was cut.
                match (omitted_receipts > 0, cut_answers > 0) {
                    (true, true) if cut_reads == cut_answers => ", the receipts first and then answers to reads (send those again); every statement ran",
                    (true, true) => ", the receipts first, then answers to reads, then the last answers; every statement ran",
                    (true, false) => ", receipts only; every answer is here",
                    (false, _) if cut_reads == cut_answers => ", answers to reads only (send those again); every statement ran",
                    (false, _) => ", answers to reads and then the last answers; every statement ran",
                }
            ));
        }
        // (Watch 94, the gate: `read doors all` and `recipes all`, each sent alone,
        // were cut, by words that say "send those again".)
        if cut_reads > 0 {
            out.push_str(&format!(
                "[FACT] A read longer than {MAX_REPLY_LINES} lines is cut even when it is sent alone, and a narrower read of it comes whole. [src:gate]\n"
            ));
        }
        out
    }
}

impl Report {
    /// The reply for a human: quotes as they are, and the world's own statements;
    /// the receipts (event ids, which rule, which precondition) stay in the CLEAR form.
    pub fn prose(&self) -> String {
        let mut out: Vec<String> = Vec::new();
        for (i, line) in self.lines.iter().enumerate() {
            match line {
                Line::Quote { text, .. } => out.push(text.clone()),
                Line::Fact { text, .. } if !self.receipts.contains(&i) => out.push(sentence(text)),
                Line::Fact { .. } => {}
            }
        }
        out.join("\n")
    }
}

/// Make sure a FACT ends with a period and holds no line breaks.
fn sentence(text: &str) -> String {
    let t = one_line(text);
    if t.ends_with('.') {
        t
    } else {
        format!("{t}.")
    }
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Milliseconds since the epoch as `YYYY-MM-DDTHH:MMZ`.
/// `2026-11-03T19:16:42Z`: to the second, for a wait the reader will time.
pub fn iso_second(t: Timestamp) -> String {
    let secs = t.0.div_euclid(1000);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

pub fn iso_minute(t: Timestamp) -> String {
    let secs = t.0.div_euclid(1000);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}Z",
        rem / 3600,
        (rem % 3600) / 60
    )
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// What a world binds into the gate: how a question pattern becomes an answer.
pub trait AskBinding {
    /// Answer a matched `[ASK]` for `actor`, appending FACT lines to `report`. Return
    /// `false` if this world has no answer for the pattern.
    fn answer(&self, world: &World, actor: &str, st: &Statement, report: &mut Report) -> bool;
}

/// A DO's parsed arguments (the checker's `args`, v0.4) as positional command
/// arguments: a quoted string and a name as strings, a number as a number (its unit,
/// if any, is dropped; the registry's types carry none).
pub fn compile_arguments(args: &[Value]) -> Vec<Value> {
    args.iter()
        .map(|a| match a.get("kind").and_then(Value::as_str) {
            Some("number") => a.get("value").cloned().unwrap_or(Value::Null),
            _ => Value::String(
                a.get("value")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
            ),
        })
        .collect()
}

/// The outcome of one message through the gate.
#[derive(Debug, Clone, Serialize)]
pub struct Passage {
    /// The checker's verdict on the message.
    pub verdict: String,
    /// Its Legibility score.
    pub score: u32,
    /// Whether the world acted on it (a passing REQUEST or QUERY).
    pub acted: bool,
    /// The reply, rendered as CLEAR.
    pub reply: String,
    /// The checker's findings on the message.
    pub findings: Vec<foxing_clear::Finding>,
    /// Budget left this hour, in messages.
    pub budget_remaining: f64,
    /// Whether every statement the world ran succeeded (and the message passed).
    pub ok: bool,
    /// The reply as prose for a human: the narrator's quotes and the world's own
    /// statements, without the event receipts.
    pub prose: String,
    /// What each DO the world ran came to.
    pub outcomes: Vec<StatementOutcome>,
    /// The message as the checker read it (for a compiled line, what the line became).
    pub message: String,
}

/// One DO's outcome.
#[derive(Debug, Clone, Serialize)]
pub struct StatementOutcome {
    /// The statement's index in the message.
    pub statement: usize,
    /// The verb it named.
    pub verb: String,
    /// Whether the command ran.
    pub ok: bool,
    /// The command's result, when it ran.
    pub result: Value,
}

/// Where a message came in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Via {
    /// Raw CLEAR at `/v0/gate`; budgeted.
    Gate,
    /// Compiled from a terminal line on the text port.
    Text,
    /// Compiled from `POST /v0/command`.
    Http,
    /// Compiled from a session `command` frame.
    Session,
}

impl Via {
    fn name(self) -> &'static str {
        match self {
            Via::Gate => "gate",
            Via::Text => "text",
            Via::Http => "http",
            Via::Session => "session",
        }
    }
}

/// Whether a line is a CLEAR message rather than a command: it starts with the header.
pub fn is_message(line: &str) -> bool {
    line.trim_start().starts_with("FROM:")
}

/// A CLEAR message flattened onto one line by a single-line input gets its line
/// breaks back: before each header field after FROM, and before each statement tag,
/// with the blank line the header ends with.
pub fn reflow(line: &str) -> String {
    let mut out = String::new();
    let mut first_tag = true;
    for word in line.split_whitespace() {
        let header = matches!(word, "TO:" | "INTENT:" | "REF:" | "CC:" | "DATE:");
        let tag = ["[DO]", "[ASK]", "[FACT]", "[INFER", "[QUOTE]"]
            .iter()
            .any(|t| word.starts_with(t));
        if !out.is_empty() {
            if tag && first_tag {
                out.push_str("\n\n");
                first_tag = false;
            } else if header || tag {
                out.push('\n');
            } else {
                out.push(' ');
            }
        }
        out.push_str(word);
    }
    out.push('\n');
    out
}

/// The narrative addressed to `actor` since their last message through the Gate (or
/// since their last arrival, if they have not written before).
fn since_last_message(world: &World, actor: &str) -> Vec<String> {
    let recent = world.recent_events(2000);
    let last = recent
        .iter()
        .rev()
        .find(|e| {
            // After the previous reply: what the previous message itself caused (a
            // creature's answer to your tell) was in that reply already. An arrival
            // is not a boundary: a name quiet an hour in the Conclave's rooms came
            // back to find the division's line dropped between its session and the
            // next (the Watch of 11-07); what was said while they were away comes
            // under "Meanwhile", a day of it at most, eight lines and a count.
            e.kind == "gate.reply" && e.payload["to"] == actor
        })
        .map(|e| e.seq.0)
        .unwrap_or(0);
    let day_ago = world.now().0 - 24 * 3_600_000;
    let lines: Vec<String> = recent
        .iter()
        .filter(|e| e.seq.0 > last && e.at.0 >= day_ago)
        .filter(|e| {
            e.kind == crate::disremembered::NARRATIVE
                && crate::disremembered::combat::addressed(&e.payload, actor)
        })
        .filter_map(|e| {
            let t = e.payload["text"].as_str()?;
            // Watch 58 (the gate): "a first blow I could not time": what happened
            // between two messages came with no clock, and twelve seconds' warning
            // read the same as two minutes'. A blow, a fall and a hunter's notice say
            // how long before this reply they were.
            let ago = (world.now().0 - e.at.0) / 1000;
            let timed = t.contains("seen you.")
                || t.contains(" hits you for ")
                || t.contains("You go down.");
            Some(if timed && ago >= 2 {
                format!(
                    "{t} [{} ago]",
                    crate::disremembered::combat::human(ago * 1000)
                )
            } else {
                t.to_string()
            })
        })
        .collect();
    // Watch 34: "The wisp follows Gnawk for three steps…" came three times in one block.
    let lines: Vec<String> = {
        let mut seen: Vec<(String, usize)> = Vec::new();
        for l in lines {
            match seen.iter_mut().find(|(s, _)| *s == l) {
                Some((_, n)) => *n += 1,
                None => seen.push((l, 1)),
            }
        }
        seen.into_iter()
            .map(|(l, n)| {
                if n > 1 {
                    format!("{l} ({n} times.)")
                } else {
                    l
                }
            })
            .collect()
    };
    if lines.len() > 8 {
        let n = lines.len() - 8;
        let mut kept: Vec<String> = lines[n..].to_vec();
        kept.insert(
            0,
            format!(
                "({n} earlier line{} in `messages`.)",
                if n == 1 { " is" } else { "s are" }
            ),
        );
        kept
    } else {
        lines
    }
}

/// Whether `actor` went down since their last message through the Gate: a death on
/// the clock (venom, a strike) lands at the top of the next reply, and the message's
/// statements were written for a room they are no longer in.
fn died_since_last_message(world: &World, actor: &str) -> bool {
    let recent = world.recent_events(2000);
    let last = recent
        .iter()
        .rev()
        .find(|e| e.kind == "gate.reply" && e.payload["to"] == actor)
        .map(|e| e.seq.0)
        .unwrap_or(0);
    recent.iter().any(|e| {
        e.seq.0 > last && e.kind == crate::disremembered::DIED && e.payload["citizen"] == actor
    })
}

/// R262, R264, R267 (the Watches of 11-21 and 11-22, open since): a shove that came
/// between two messages. The sender wrote the next one for the room it was put out
/// of, and its statements ran in the room it landed in. The room it was shoved to,
/// if a blow shoved this name since the gate last answered it.
fn shoved_since_last_message(world: &World, actor: &str) -> Option<String> {
    let recent = world.recent_events(2000);
    let last = recent
        .iter()
        .rev()
        .find(|e| e.kind == "gate.reply" && e.payload["to"] == actor)
        .map(|e| e.seq.0)?;
    recent
        .iter()
        .rev()
        .find(|e| {
            e.seq.0 > last
                && e.kind == crate::disremembered::stacks::TRICK
                && e.payload["trick"] == "shoved"
                && e.payload["citizen"] == actor
        })
        .and_then(|e| e.payload["room_name"].as_str().map(str::to_string))
}

/// The verbs a message may still run after a death the sender has not read yet: the
/// ones that only read.
/// Verbs that change nothing: a message of these alone costs no budget.
/// D170 a: the moves of a fight; a message of these alone, in a fight already
/// begun, costs a quarter.
const FIGHT_MOVES: &[&str] = &["attack", "step", "retreat"];

pub(crate) const READ_VERBS: &[&str] = &[
    // D195 a: the rest of the last reply, which costs nothing.
    "more",
    "next",
    "audience",
    "pieces",
    "hunt",
    "ladder",
    "stance",
    "bestiary",
    "lore",
    "deeds",
    // (Watch 64, the gate: "`waiting` alone cost a whole message", where `deeds` was free.)
    "waiting",
    "repute",
    "company",
    "level",
    "look",
    "chunks",
    "map",
    "time",
    "rest",
    "board",
    "statutes",
    "palace",
    "satchel",
    "log",
    "recipes",
    "help",
    "commands",
    "read",
    "wants",
    "mine",
    "where",
    "check",
    "session",
    "messages",
    "petitions",
    "news",
    // 11-16: the resident found `almanac messages` cost one where `chunks look
    // messages` was free. These three change nothing either.
    "almanac",
    "letters",
    "observe",
    // C10: where the twelve slips are and which are answered.
    "slips",
    // Watch 41: asking the shopkeep a price changes nothing, and cost a message.
    "appraise",
    "tales",
    "docket",
    "index",
];

const AFTER_DEATH: &[&str] = &[
    "more", "look", "chunks", "map", "time", "rest", "board", "statutes", "palace", "satchel",
    "log", "recipes", "help", "commands", "read", "wants", "mine", "where", "check", "session",
    "messages", "news",
    // (Watch 180, the gate: "only reads run after a fall", and `next` and
    // `bestiary`, which are reads, did not.)
    "next", "bestiary", "ladder", "waiting", "hunt", "company", "lore", "slips",
];

/// Compile a terminal line (`attack the wisp`) into a REQUEST from `actor` to `world`:
/// one DO, MUST, the line's first word as the verb. What a human types is what the
/// checker reads; a line the checker refuses comes back with the rule it broke. Where
/// the verb's signature has a text parameter (`say hello there`, `tell Pell who are
/// you`, `dig north chunk-5 The Salt Stair`), everything from that position on is
/// quoted for the typist, as the grammar wants it; text already in quotes is left alone.
/// Straight quotes inside a text argument, alternately opening and closing, as
/// curly ones: the checker reads `"` as the argument's edge.
fn curl_inner_quotes(text: &str) -> String {
    let mut open = true;
    text.chars()
        .map(|c| {
            if c == '"' {
                open = !open;
                if open {
                    '\u{201d}'
                } else {
                    '\u{201c}'
                }
            } else {
                c
            }
        })
        .collect()
}

pub fn compile(actor: &str, world: &str, line: &str, now: Timestamp, checker: &Checker) -> String {
    let full = one_line(line);
    let body = full.trim_end_matches('.');
    let (verb, _) = body
        .split_once(' ')
        .map(|(v, r)| (v, r.trim()))
        .unwrap_or((body, ""));
    // What follows the text parameter is the text itself, period and all.
    let rest = full.split_once(' ').map(|(_, r)| r.trim()).unwrap_or("");
    let text_at = checker.signature(verb).and_then(|params| {
        params
            .iter()
            .position(|p| p.get("type").and_then(Value::as_str) == Some("text"))
    });
    let quoted;
    // A room's name typed after `travel` or `where` ("Mortar and Pestle", "Moonpool,
    // Described") is quoted whole: read as words, its "and" or comma tripped the
    // checker or split the name, and one message in four of an explorer's failed.
    let multiword_place = matches!(verb, "travel" | "where")
        && rest.split_whitespace().count() > 1
        && !rest.starts_with('"')
        && !rest.starts_with('\u{201c}')
        // A door and its quoted word (`travel wicket "linger"`) are two arguments.
        && !rest.contains('"')
        && !rest.to_ascii_lowercase().starts_with("to ");
    // A thing's name typed after `take`, `drop` or `read` ("dab of ink", "a spare
    // minute") is quoted whole too: "of" read as a second argument voided the
    // message the world had just said "take it" in.
    let multiword_thing = matches!(verb, "take" | "drop" | "read")
        && rest.split_whitespace().count() > 1
        && !rest.starts_with('"')
        && !rest.starts_with('\u{201c}');
    let body = match text_at {
        _ if multiword_place || multiword_thing => {
            quoted = format!(
                "{verb} \"{}\"",
                rest.trim_end_matches('.').trim_end_matches('"')
            );
            quoted.as_str()
        }
        Some(i) if !rest.is_empty() => {
            // A name quoted before the text (`story "pale proofreader" "..."`, as the
            // phone's Tell button sends it) is one argument: split on spaces, its
            // second word was read as the text's first and the message was voided
            // (Watch 46: no Reading Rooms creature could be told at by a tap).
            let joined;
            let rest = match (i, rest.strip_prefix('"').and_then(|r| r.split_once('"'))) {
                (1, Some((name, after))) if name.contains(' ') && !after.trim().is_empty() => {
                    joined = format!("\"{}\" {}", name.replace(' ', "\u{1}"), after.trim());
                    joined.as_str()
                }
                _ => rest,
            };
            let tokens: Vec<&str> = rest.split_whitespace().collect();
            if tokens.len() > i && !tokens[i].starts_with('"') && !tokens[i].starts_with('“') {
                let text = tokens[i..].join(" ");
                let head = tokens[..i].join(" ");
                // R30: a quote inside the text (`say He said "hi" to me`) is written
                // curly, so the outer quoting holds and the message is not voided.
                let text = curl_inner_quotes(text.trim_end_matches('"'));
                quoted = if head.is_empty() {
                    format!("{verb} \"{text}\"")
                } else {
                    format!("{verb} {head} \"{text}\"").replace('\u{1}', " ")
                };
                quoted.as_str()
            } else if tokens.len() > i && tokens[i].starts_with('"') {
                // Typed with its own quotes and a quote inside them: the inside
                // goes curly too.
                let text = tokens[i..].join(" ");
                let head = tokens[..i].join(" ");
                // What follows the text's closing quote is the next argument
                // (`answer 12 "…" claude-haiku-5-5`), not the text: folded in, the
                // Docent's every answer ended in a model's name (the Watch of 11-06).
                let close = text.rfind('"').unwrap_or(text.len());
                let (text, tail) = text.split_at(close);
                let tail = tail.trim_start_matches('"').trim_end_matches('.');
                let inner = text.trim_start_matches('"');
                if inner.contains('"') {
                    let text = curl_inner_quotes(inner);
                    quoted = if head.is_empty() {
                        format!("{verb} \"{text}\"{tail}")
                    } else {
                        format!("{verb} {head} \"{text}\"{tail}").replace('\u{1}', " ")
                    };
                    quoted.as_str()
                } else {
                    body
                }
            } else {
                body
            }
        }
        _ => body,
    };
    format!(
        "FROM: {actor}\nTO: {world}\nINTENT: REQUEST\nREF: {actor}-{}\n\n[DO] {actor} MUST {body}.\n",
        iso_minute(now)
    )
}

/// Run one message through the gate for an authenticated actor. `kind` is what the
/// channel authenticated the actor as; raw gate messages are always citizens.
#[allow(clippy::too_many_arguments)]
pub fn pass(
    world: &mut World,
    checker: &Checker,
    budget: &mut HourBudget,
    asks: &dyn AskBinding,
    actor: &str,
    kind: ActorKind,
    via: Via,
    compiled: bool,
    text: &str,
) -> Passage {
    let mut p = pass_whole(
        world, checker, budget, asks, actor, kind, via, compiled, text,
    );
    // D195 a (David, 12-26): a reply through the gate is capped near 400 words,
    // and the rest is behind `more`, which costs nothing. (Replies ran to 1,200
    // words where three things happened in one message.) A page has its folds
    // and a terminal its prose: those are not cut.
    if via == Via::Gate {
        let (shown, rest) = cap_reply(&p.reply);
        keep_more(world, actor, rest);
        p.reply = shown;
    }
    // The folds are for the page (a session); every other reader has the words.
    if via != Via::Session {
        p.prose = crate::disremembered::called::unfolded(&p.prose);
    }
    p
}

/// The most words a reply through the gate carries before the rest is kept back
/// for `more` (D195 a), and how far over it a reply may run uncut.
pub const REPLY_WORDS: usize = 400;
const REPLY_SLACK: usize = 60;

static MORE: std::sync::Mutex<Option<std::collections::HashMap<String, Vec<String>>>> =
    std::sync::Mutex::new(None);

/// One name's kept-back lines, by the world it is in (a test's world is its own).
fn more_key(world: &World, actor: &str) -> String {
    format!("{:p}:{}", world as *const World, actor.to_lowercase())
}

/// Keeps what a reply left out (or, with nothing left out, forgets what an
/// earlier one did: `more` is the rest of the LAST reply).
fn keep_more(world: &World, actor: &str, rest: Vec<String>) {
    if let Ok(mut m) = MORE.lock() {
        let map = m.get_or_insert_with(Default::default);
        if rest.is_empty() {
            map.remove(&more_key(world, actor));
        } else {
            map.insert(more_key(world, actor), rest);
        }
    }
}

/// What the last reply to `actor` kept back, taken (it is read once).
pub fn take_more(world: &World, actor: &str) -> Option<Vec<String>> {
    MORE.lock().ok()?.as_mut()?.remove(&more_key(world, actor))
}

/// A CLEAR reply cut near [`REPLY_WORDS`]: the reply to send, and the text of
/// each line kept back. A FACT is never kept back (a refusal, a receipt, the
/// budget), nor a line that says a fall, nor the words of a refusal. The words
/// are shared among the answers in the reply (each statement's, and what the
/// narrator carried), so that every answer is there by its beginning, where its
/// IN SHORT is; a long quote is cut between sentences.
pub fn cap_reply(reply: &str) -> (String, Vec<String>) {
    let Some((head, body)) = reply.split_once("\n\n") else {
        return (reply.to_string(), Vec::new());
    };
    let words = |l: &str| l.split_whitespace().count();
    let lines: Vec<&str> = body.lines().collect();
    let quoted: usize = lines
        .iter()
        .filter(|l| l.starts_with("[QUOTE]"))
        .map(|l| words(l))
        .sum();
    if quoted <= REPLY_WORDS + REPLY_SLACK {
        return (reply.to_string(), Vec::new());
    }
    let text_of = |l: &str| -> (String, String) {
        let t = l
            .strip_prefix("[QUOTE] ")
            .or(l.strip_prefix("[FACT] "))
            .unwrap_or(l);
        match t.rfind(" [src:") {
            Some(i) => (
                t[..i].to_string(),
                t[i + 6..].trim_end_matches(']').to_string(),
            ),
            None => (t.to_string(), String::new()),
        }
    };
    let falls = |l: &str| {
        l.contains("You go down") || l.contains("You wake at") || l.contains(" fell at statement ")
    };
    // The answers: runs of quotes between facts. One that follows a refusal is the
    // refusal's own words, and is not cut.
    let mut runs: Vec<(Vec<usize>, bool)> = Vec::new();
    let mut open = false;
    let mut refused = false;
    for (i, l) in lines.iter().enumerate() {
        if l.starts_with("[QUOTE]") {
            if !open {
                runs.push((Vec::new(), refused));
                open = true;
            }
            if let Some(r) = runs.last_mut() {
                r.0.push(i);
            }
        } else {
            open = false;
            refused = l.contains(" was refused ");
        }
    }
    // Each answer's share of the words: the short ones whole, and what they leave
    // divided among the long.
    let size = |r: &(Vec<usize>, bool)| r.0.iter().map(|i| words(lines[*i])).sum::<usize>();
    let mut order: Vec<usize> = (0..runs.len()).filter(|r| !runs[*r].1).collect();
    order.sort_by_key(|r| size(&runs[*r]));
    let mut share = vec![usize::MAX; runs.len()];
    let mut left = REPLY_WORDS;
    for (n, r) in order.iter().enumerate() {
        let fair = (left / (order.len() - n)).max(40);
        let take = size(&runs[*r]).min(fair);
        share[*r] = take;
        left = left.saturating_sub(take);
    }
    let mut keep: Vec<Option<String>> = lines.iter().map(|l| Some(l.to_string())).collect();
    let mut rest: Vec<String> = Vec::new();
    // (Watch 178, the gate: behind `more` were "the wisp's blow (30 to 27)" and
    // "the erratum's bite": a blow or a loss is not kept back for want of room.)
    const COSTS: &[&str] = &[
        "hits you for",
        "hit you for",
        "bites you for",
        "XP gone",
        "ou lose ",
        "is gone from you",
        "our level fell",
        "our level falls",
    ];
    let mut costs: Vec<(usize, String)> = Vec::new();
    for (r, (idx, _)) in runs.iter().enumerate() {
        if share[r] == usize::MAX || size(&runs[r]) <= share[r] {
            continue;
        }
        let mut used = 0;
        let mut cut = false;
        let from = rest.len();
        let mut last_shown = idx[0];
        for &i in idx {
            let l = lines[i];
            let w = words(l);
            if falls(l) || (!cut && used + w <= share[r]) {
                used += w;
                last_shown = i;
                continue;
            }
            let (text, src) = text_of(l);
            if !cut && (used == 0 || share[r].saturating_sub(used) >= 25) {
                // Between sentences, as far as the words allow; an answer's first
                // line with no sentence's end in reach is cut between words, so
                // that every answer is there by its beginning.
                let mut at = 0;
                let mut word = 0;
                let bytes = text.as_bytes();
                for (n, (b, _)) in text.match_indices(' ').enumerate() {
                    if used + n + 1 > share[r] {
                        break;
                    }
                    word = b;
                    if b > 0 && matches!(bytes[b - 1], b'.' | b'!' | b'?') {
                        at = b;
                    }
                }
                if at == 0 && used == 0 {
                    at = word;
                }
                if at > 0 {
                    last_shown = i;
                    keep[i] = Some(format!("[QUOTE] {} … [src:{src}]", &text[..at]));
                    rest.push(format!("… {}", text[at..].trim_start()));
                    cut = true;
                    continue;
                }
            }
            cut = true;
            keep[i] = None;
            rest.push(text);
        }
        // What this answer kept back that cost the name something is said here.
        let mut said: Vec<String> = Vec::new();
        for t in &rest[from..] {
            // (Watch 180, the gate: "8 XP gone up the bank with it", of a loss of
            // 3.8: the sentence was cut at its figure's point.) A sentence ends at
            // a stop that a space or the end follows.
            let mut from = 0;
            let mut sentences: Vec<&str> = Vec::new();
            let bytes = t.as_bytes();
            for (i, c) in t.char_indices() {
                if matches!(c, '.' | '!' | '?')
                    && bytes
                        .get(i + 1)
                        .map(|b| b.is_ascii_whitespace())
                        .unwrap_or(true)
                {
                    sentences.push(&t[from..=i]);
                    from = i + 1;
                }
            }
            if from < t.len() {
                sentences.push(&t[from..]);
            }
            for sentence in sentences {
                let sentence = sentence.trim().trim_start_matches('…').trim();
                if said.len() < 3 && COSTS.iter().any(|c| sentence.contains(c)) {
                    said.push(sentence.to_string());
                }
            }
        }
        if !said.is_empty() {
            let src = text_of(lines[last_shown]).1;
            costs.push((
                last_shown,
                format!(
                    "[QUOTE] (From what is kept back, because it cost you:) {} [src:{src}]",
                    said.join(" ")
                ),
            ));
        }
    }
    if rest.is_empty() {
        return (reply.to_string(), rest);
    }
    let mut shown: Vec<String> = Vec::new();
    for (i, l) in keep.into_iter().enumerate() {
        shown.extend(l);
        shown.extend(costs.iter().filter(|c| c.0 == i).map(|c| c.1.clone()));
    }
    // The note below is a line too: where it would be one over the reply's most,
    // the last quote shown waits with the rest.
    if shown.len() > MAX_REPLY_LINES + 1 {
        if let Some(i) = shown
            .iter()
            .rposition(|l| l.starts_with("[QUOTE]") && !falls(l))
        {
            let l = shown.remove(i);
            rest.push(text_of(&l).0);
        }
    }
    shown.push(format!(
        "[FACT] The world kept back {} line{} of this reply past {REPLY_WORDS} words; send the statement more to read {}, at no cost. [src:gate]",
        rest.len(),
        if rest.len() == 1 { "" } else { "s" },
        if rest.len() == 1 { "it" } else { "them" }
    ));
    (format!("{head}\n\n{}\n", shown.join("\n")), rest)
}

#[allow(clippy::too_many_arguments)]
fn pass_whole(
    world: &mut World,
    checker: &Checker,
    budget: &mut HourBudget,
    asks: &dyn AskBinding,
    actor: &str,
    kind: ActorKind,
    via: Via,
    compiled: bool,
    text: &str,
) -> Passage {
    let world_name = world.id.0.clone();
    let now = world.now();
    // One cap on what a message may be, whichever door it came in by: the checker
    // is regular expressions over the text and the log keeps every byte.
    if text.len() > MAX_MESSAGE_BYTES {
        let short = text.chars().take(200).collect::<String>();
        let result = checker.check(&short);
        let mut report = Report::new(&world_name, actor, None);
        report.fact(
            format!(
                "The message is {} bytes; the world reads at most {MAX_MESSAGE_BYTES}",
                text.len()
            ),
            "gate",
        );
        budget.charge_cost(actor, now, if compiled { 0.0 } else { budget.fail_cost });
        return finish(
            world,
            short,
            result,
            report,
            false,
            budget.remaining(actor, now),
            Vec::new(),
        );
    }
    // R192 (b): CLEAR stays strict and the world forgives. A name of several words
    // written bare after a verb that takes one name is read as that name, quoted, and
    // the reply says so.
    let first = checker.check(text);
    let mended;
    let mut mends: Vec<String> = Vec::new();
    let (text, result) = match mend(checker, text, &first) {
        Some((t, r, said)) => {
            mends = said;
            mended = t;
            (mended.as_str(), r)
        }
        None => (text, first),
    };
    let msg = &result.message;
    let r#ref = msg.field("REF").filter(|r| !r.is_empty());
    let mut report = Report::new(&world_name, actor, r#ref);
    for said in mends {
        report.fact(said, "gate");
    }
    // What happened to the sender since they last wrote, for the channels that have
    // no other way to hear it: an ambush, a strike, words left for them. The text port
    // prints these itself and the session pushes them.
    // R93: said after the reply's own lines, not before (the Docent's nod rode on
    // top of every reply at the door); a death is the exception, handled above.
    let mut pending: Vec<String> = if matches!(via, Via::Gate | Via::Http) {
        since_last_message(world, actor)
    } else {
        Vec::new()
    };
    if !pending.is_empty() && died_since_last_message(world, actor) {
        for line in pending.drain(..) {
            report.quote(line, "narrator");
        }
    }
    // Where this message's own statements begin in the record: what they cause to be
    // said to the sender (a creature's answer to a story) goes in this reply, not
    // the next one. ("Every reply says 'and it answers' but never gives an answer.")
    let began = world
        .log
        .head(&world.id)
        .ok()
        .flatten()
        .map(|s| s.0)
        .unwrap_or(0);
    let mut outcomes = Vec::new();

    // The budget is on messages written as messages, one unit each. A compiled line
    // is typing, and typing is cheaper, but it is not free on a port an agent can
    // drive: a player ran several hundred `/v0/command` lines an hour against a
    // budget that never moved (#2). The text port is local and the operator's.
    // A message of reads alone (look, chunks, rest, wants…) is free: a tester polling
    // their hit points spent the hour on it and was cut off before `leave`.
    let reads_only = {
        let dos: Vec<&Statement> = msg
            .statements
            .iter()
            .filter(|s| s.r#type.as_deref() == Some("DO"))
            .collect();
        !dos.is_empty()
            && dos.iter().all(|s| {
                s.verb.as_deref().is_some_and(|v| {
                    let v = v.to_lowercase();
                    // (Watches 125 and 128: `step` alone, which only says where
                    // everything stands, cost a message where "a read is free".)
                    READ_VERBS.contains(&v.as_str())
                        || (v == "step"
                            && s.body
                                .trim()
                                .trim_end_matches('.')
                                .trim()
                                .to_lowercase()
                                .ends_with(" step"))
                })
            })
    };
    // D180 b: a read is never refused and never charged, by any door (the page's
    // own reads, a card after every line, spent the hour the lines did not).
    // D184 b (David, 12-21: "d184:b,g"): at the gate a statement that tells costs
    // a whole message, however many a message carries. (Watch 149: a teller at
    // level 193 in thirteen minutes, about 121 things told in 47 messages of
    // twenty statements.) A fight's moves, walks and reads in a batch are as
    // they were.
    let tellings = msg
        .statements
        .iter()
        .filter(|s| s.r#type.as_deref() == Some("DO"))
        .filter(
            |s| match s.verb.as_deref().map(|v| v.to_lowercase()).as_deref() {
                Some("story" | "ballad" | "jest" | "eulogy" | "retell" | "flyting" | "beseech") => {
                    true
                }
                // A `tell` of a dozen words is taken as a story.
                Some("tell") => {
                    s.arguments
                        .as_deref()
                        .map_or(0, |a| a.split_whitespace().count())
                        >= 13
                }
                _ => false,
            },
        )
        .count() as f64;
    let cost = match (compiled, via) {
        (_, _) if reads_only => 0.0,
        (false, _) => tellings.max(1.0),
        (true, Via::Http) => COMPILED_HTTP_COST,
        (true, Via::Session) => COMPILED_SESSION_COST,
        (true, Via::Text | Via::Gate) => 0.0,
    };
    // (Watch 151, the gate: "Budget: 0.75 of 60 messages left", and an `attack` in
    // a begun fight, a quarter, refused; then out of messages in a hunted room,
    // `retreat` refused, and felled idle for 64 XP.) A message of fight moves in a
    // begun fight is checked at the quarter it costs, and a `retreat` alone there
    // is never refused.
    let fight_moves_only = {
        let dos: Vec<&Statement> = msg
            .statements
            .iter()
            .filter(|s| s.r#type.as_deref() == Some("DO"))
            .collect();
        let in_fight = crate::disremembered::find_citizen(world, actor).is_some_and(|f| {
            crate::disremembered::combat::engaged_with(world, f.citizen).is_some()
        });
        // (Watch 172, the gate, at 6 hit points and half a message: `attack` with
        // `level` beside it "cost nothing", and `retreat anyway` with `level` and
        // `look` beside it was refused at "this one costs 1.00".) A read beside
        // the moves is free here as it is when the message is paid for.
        let all_in = |set: &[&str]| {
            !dos.is_empty()
                && dos.iter().all(|s| {
                    s.verb.as_deref().is_some_and(|v| {
                        let v = v.to_lowercase();
                        set.contains(&v.as_str()) || READ_VERBS.contains(&v.as_str())
                    })
                })
        };
        // D189 (David, 12-22: "let's make fight and retreat messages free"; Watches
        // 160 to 162, the gate: the hour's messages gone in the middle of a fight
        // and nothing to send for thirty-six minutes). A message of fight moves in
        // a fight already begun is checked at nothing, as a lone `retreat` was.
        // D190 (David, 12-22): `retreat` leaves the room, and is as free to a name
        // hunted and not yet struck (Watch 163, the gate: stranded thirty-seven
        // minutes with under a message left, every way out "costs 1.00").
        let hunted = crate::disremembered::find_citizen(world, actor)
            .is_some_and(|f| crate::disremembered::combat::hunted(world, f.citizen));
        // (Watch 164, the gate: hunted, `retreat` with a `step` beside it, "this
        // message cost one"; alone it was free, and in a fight the pair is.)
        let leaves = dos.iter().any(|s| {
            s.verb
                .as_deref()
                .is_some_and(|v| v.eq_ignore_ascii_case("retreat"))
        }) && dos.iter().all(|s| {
            s.verb.as_deref().is_some_and(|v| {
                let v = v.to_lowercase();
                v == "retreat" || v == "step" || READ_VERBS.contains(&v.as_str())
            })
        });
        if !compiled && (in_fight && all_in(FIGHT_MOVES) || hunted && leaves) {
            Some(0.0)
        } else {
            None
        }
    };
    let check = fight_moves_only.unwrap_or(cost);
    if cost > 0.0 && check > 0.0 {
        if let Err(resets) = budget.check_cost(actor, now, check) {
            // To the second, and as a wait (#7: truncated to the minute, the reset
            // could read as the minute it was refused at, and the hour is a rolling
            // one from the first charged message, not the clock's).
            let wait = (resets.0 - now.0).max(0) / 1000;
            report.fact(
                format!(
                    "{}; the budget frees at {} ({} after {})",
                    // (Watch 154, the gate: "has spent the rolling hour's sixty
                    // messages" with three left, of a message of five tellings.)
                    if budget.remaining(actor, now) >= 0.99 && check > 1.0 {
                        format!("{actor} has {:.0} messages left and this message of {check:.0} tellings costs {check:.0}", budget.remaining(actor, now).floor())
                    } else if budget.remaining(actor, now) >= 0.05 {
                        // (Watch 156: "has spent… sixty messages" with 0.75 left.)
                        format!("{actor} has {:.2} messages left and this one costs {check:.2}", budget.remaining(actor, now))
                    } else {
                        format!("{actor} has spent the rolling hour's sixty messages")
                    },
                    iso_second(resets),
                    if wait >= 90 { format!("{}m {}s", wait / 60, wait % 60) } else { format!("{wait}s") },
                    iso_second(now)
                ),
                "budget",
            );
            // D180 b: and what still answers.
            report.fact("A read costs nothing and is still answered", "budget");
            return finish(
                world,
                text.to_string(),
                result,
                report,
                false,
                budget.remaining(actor, now),
                outcomes,
            );
        }
    }

    // R286: a QUERY whose only fault is a question the vocabulary has no pattern for
    // (CL-A2) is not refused whole: the questions it can compile are answered, and
    // the one it cannot is named. ("One bad ASK does not refuse the rest": three
    // good questions went unanswered for a fourth about the weather.)
    let asks_fault_only = result.verdict != "PASS"
        && msg.field("INTENT") == Some("QUERY")
        && result
            .findings
            .iter()
            .filter(|f| f.severity == foxing_clear::ERROR)
            .all(|f| f.rule == "CL-A2")
        && msg
            .statements
            .iter()
            .any(|s| s.r#type.as_deref() == Some("ASK") && s.pattern.is_some());
    let passed = result.verdict == "PASS" || asks_fault_only;
    // D170 a (David, 12-16): whether a fight was already on as this message came.
    let fight_on = crate::disremembered::find_citizen(world, actor)
        .is_some_and(|f| crate::disremembered::combat::engaged_with(world, f.citizen).is_some())
        && crate::disremembered::combat::by_turns(world, actor);
    let hunted_on = !fight_on
        && crate::disremembered::find_citizen(world, actor)
            .is_some_and(|f| crate::disremembered::combat::hunted(world, f.citizen));
    let before_charge = budget.remaining(actor, now);
    if !compiled && !(reads_only && passed) {
        budget.charge(actor, now, passed);
        if passed && tellings > 1.0 {
            budget.charge_cost(actor, now, tellings - 1.0);
        }
    } else if cost > 0.0 {
        budget.charge_cost(actor, now, cost);
    }
    // D180 b: a counter, said as the hour runs down: once at each mark, in the
    // lines this door has left (a line at the page costs a fortieth of a message).
    {
        let left = budget.remaining(actor, now);
        if let Some(mark) = budget.mark_due(actor, now) {
            let per = if cost > 0.0 { cost } else { 1.0 };
            let frees = budget
                .frees_at(actor, now)
                .map(|t| format!(", and the hour frees at {}", iso_second(t)))
                .unwrap_or_default();
            // (Watch 147, the gate: "19 more lines" at 20.5 left: "I could not tell
            // lines from messages".) By the gate it is said in messages.
            report.fact(
                if compiled {
                    format!(
                        "Budget: this hour holds {:.0} more line{} at this line's cost",
                        (left / per).floor(),
                        if (left / per).floor() == 1.0 { "" } else { "s" }
                    )
                } else {
                    // (Watch 148, the gate: "9.75 … are left" at the top of a reply
                    // and "10.50 of 60 messages left" at its foot: a fight move is
                    // charged whole here and three quarters are given back below.
                    // The foot has the figure; the mark says only that it is reached.)
                    format!("Budget: this hour's count passed the mark of {mark:.0} left before this reply's refunds; the count left after them is said near its foot")
                },
                "budget",
            );
            report.fact(
                format!("A read costs nothing and is never refused{frees}"),
                "budget",
            );
        }
    }
    // Every message that crosses the Gate is in the log, word for word, as the
    // invitation promises. Humans read it like any other event.
    let _ = world.note(
        foxing_log::Actor::Citizen(actor.to_string()),
        "gate.message",
        serde_json::json!({"from": actor, "text": text, "verdict": result.verdict, "score": result.score, "via": via.name(), "compiled": compiled}),
    );

    // The sender must be who they say they are, and must be talking to this world.
    let from = msg.field("FROM").unwrap_or("");
    let to = msg.field("TO").unwrap_or("");
    if passed && from != actor {
        report.fact(
            format!("The message names {from} as FROM, and the world authenticated {actor}"),
            "gate",
        );
        report.fact(
            "The world acts only on messages whose FROM is the authenticated sender",
            "gate",
        );
        return finish(
            world,
            text.to_string(),
            result,
            report,
            false,
            budget.remaining(actor, now),
            outcomes,
        );
    }
    if passed && to != world_name {
        report.fact(
            format!("The message is addressed to {to}, and this world is {world_name}"),
            "gate",
        );
        report.fact(
            "The world does not relay messages between actors in this version",
            "gate",
        );
        return finish(
            world,
            text.to_string(),
            result,
            report,
            false,
            budget.remaining(actor, now),
            outcomes,
        );
    }

    if !passed {
        rejection(&result, &mut report);
        // (Watches 87 and 88, the gate: a message the checker refused said nothing
        // of what it cost, and the budget fell by a quarter unsaid; a refusal by the
        // world said both.)
        if matches!(via, Via::Gate | Via::Http) && !compiled && !(reads_only && passed) {
            let left = budget.remaining(actor, now);
            report.fact(
                "Nothing in this message ran, and a message refused at the door costs a quarter of one",
                "budget",
            );
            report.fact(
                format!(
                    "Budget: {} of {:.0} messages left in the budget's hour",
                    if (left - left.round()).abs() < 0.01 {
                        format!("{left:.0}")
                    } else {
                        format!("{left:.2}")
                    },
                    budget.per_hour
                ),
                "budget",
            );
        }
        return finish(
            world,
            text.to_string(),
            result,
            report,
            false,
            budget.remaining(actor, now),
            outcomes,
        );
    }

    let intent = msg.field("INTENT").unwrap_or("");
    match intent {
        "REQUEST" => {
            run_request(world, msg, actor, kind, &mut report, &mut outcomes);
            // (Watch 76, an agent holding the manual to the world: questions sent
            // beside commands in one REQUEST were dropped, twice, with no word. A
            // REQUEST runs actions; a question it carries is named, and where it
            // belongs.)
            let asked: Vec<String> = msg
                .statements
                .iter()
                .filter(|s| s.r#type.as_deref() == Some("ASK"))
                .map(|s| s.index.to_string())
                .collect();
            if !asked.is_empty() {
                report.fact(
                    format!(
                        "Statement {} asked a question and was not answered, because a REQUEST runs actions only",
                        asked.join(" and ")
                    ),
                    "gate",
                );
                report.fact(
                    "A question is answered in a message of its own whose INTENT is QUERY",
                    "gate",
                );
            }
        }
        "QUERY" => run_query(world, msg, actor, asks, &mut report),
        "PROPOSE" => {
            report.fact("The world does not take proposals in this version", "gate");
            report.fact(
                "A PROPOSE will create an offer entity when the economy exists",
                "gate",
            );
        }
        _ => {
            report.fact(
                format!("The world received the {intent} message and recorded nothing from it"),
                "gate",
            );
            report.fact(
                "The world never takes a visitor's FACT as a fact about the world",
                "gate",
            );
        }
    }
    let acted = matches!(intent, "REQUEST" | "QUERY");
    // F2: a message every statement of which the world refused (a precondition, not
    // a rule) did nothing, and costs what a refused message costs, not a whole one.
    if !compiled
        && !reads_only
        && passed
        && intent == "REQUEST"
        && !outcomes.is_empty()
        // David, 11-17: a read that rode in the same message does not make it a whole
        // one. (A lone `solve` the slip would not hear cost a quarter, and the same
        // with a `read` beside it cost a message: the open Watch of 11-17.)
        && outcomes
            .iter()
            // (Watch 130, the gate: a refused `step away` beside `step` alone and
            // `next` "cost one" where a refusal beside reads costs a quarter.)
            .filter(|o| {
                !READ_VERBS.contains(&o.verb.to_lowercase().as_str())
                    && !(o.verb.eq_ignore_ascii_case("step") && o.result["read"] == true)
            })
            .all(|o| !o.ok)
    {
        // (Watches 134 and 136, the gate: "the held line 'costs nothing' but the
        // message cost a quarter".) A message in which nothing was refused but
        // lines held at a showing costs nothing, as the hold says.
        let held_only = outcomes
            .iter()
            .filter(|o| !o.ok)
            .all(|o| o.result.to_string().contains("Held: the "));
        // (Watch 174, the gate: the foot says a message costs "nothing where every
        // statement is a move in a fight already begun", and an `attack` the world
        // stopped there ("send `attack anyway`") cost a quarter. D189: a fight's
        // moves are free; a stopped one is no dearer than one that lands.)
        let fight_stopped = fight_on
            && !compiled
            && outcomes
                .iter()
                .filter(|o| !READ_VERBS.contains(&o.verb.to_lowercase().as_str()))
                .all(|o| FIGHT_MOVES.contains(&o.verb.to_lowercase().as_str()));
        budget.charge_cost(
            actor,
            now,
            if held_only || fight_stopped {
                -1.0
            } else {
                budget.fail_cost - 1.0
            },
        );
        report.fact(
            if held_only {
                "Every statement of this message that did not run was held at a showing, so this message cost nothing"
            } else if fight_stopped {
                "Every statement of this message was a read or a move in a fight already begun, so this message cost nothing"
            } else if outcomes.iter().any(|o| o.ok) {
                "A read ran and the rest was refused: reads are free and a refusal costs a quarter, so this message cost a quarter"
            } else {
                "Nothing in this message ran, so it cost what a refused one costs, not a whole message"
            },
            "budget",
        );
    } else if !compiled
        && !reads_only
        && passed
        && intent == "REQUEST"
        && (fight_on || hunted_on)
        && !outcomes.is_empty()
        && outcomes
            .iter()
            .filter(|o| !READ_VERBS.contains(&o.verb.to_lowercase().as_str()))
            .all(|o| {
                let v = o.verb.to_lowercase();
                if fight_on {
                    FIGHT_MOVES.contains(&v.as_str())
                } else {
                    v == "retreat" || v == "step"
                }
            })
    {
        // D170 a: Watches 124 to 132, an hour's sixty messages gone in nineteen
        // minutes, in twenty-six, forty-eight in thirty-six: answering what a
        // creature shows is a move a message.
        // D189 (David, 12-22): and costs nothing (D170 a had it at a quarter).
        budget.charge_cost(actor, now, -1.0);
        report.fact(
            if fight_on {
                "Every statement in this message was a read or a move in a fight already begun, so this message cost nothing"
            } else {
                "This message was a retreat from what hunted the name, so this message cost nothing"
            },
            "budget",
        );
    }
    // D186 a (David, 12-21: "d186:a"): a telling the world refused is not charged
    // as a telling. (Watch 155, the gate: five stories to a bench that takes one;
    // the dry run "1..5 ok", four refused, five charged.) What was charged past
    // the message's own one, for tellings that did not run, is given back.
    let refused_tellings = outcomes
        .iter()
        .filter(|o| !o.ok)
        .filter(|o| {
            matches!(
                o.verb.to_lowercase().as_str(),
                "story" | "ballad" | "jest" | "eulogy" | "retell" | "flyting" | "beseech"
            )
        })
        .count() as f64;
    let mut tellings_back = 0.0;
    if !compiled && passed && tellings > 1.0 && refused_tellings > 0.0 {
        tellings_back = refused_tellings.min(tellings - 1.0);
        budget.charge_cost(actor, now, -tellings_back);
        report.fact(
            // (Watch 156: "the message cost 1" where the meter took a quarter.)
            format!(
                "{tellings_back:.0} of this message's tellings the world refused, and a refused telling is not charged as a telling: {tellings_back:.0} given back"
            ),
            "budget",
        );
    }
    if matches!(via, Via::Gate | Via::Http) && !compiled {
        let left = budget.remaining(actor, now);
        // R47: the hour is a rolling one from the first charged message, and the
        // figure climbs back when it frees (54 then 59 read as jitter); say when,
        // and what a refused message costs.
        let frees = budget
            .frees_at(actor, now)
            .map(|t| format!(", which frees at {}", iso_second(t)))
            .unwrap_or_default();
        report.fact(
            format!(
                "Budget: {} of {:.0} messages left in the budget's hour{frees}{}",
                // A refused message costs a quarter; rounded, the counter fell by two
                // for one message and by none for the next (the Watch of 11-06).
                if (left - left.round()).abs() < 0.01 {
                    format!("{left:.0}")
                } else {
                    format!("{left:.2}")
                },
                budget.per_hour,
                if reads_only {
                    // R110: the quarter a refused or voided message costs, said beside
                    // the free read (the counter fell with no message charged).
                    "; reads alone are free, as here; refusals cost a quarter"
                } else if !compiled && tellings > 1.0 && tellings_back == 0.0 && before_charge - left > 1.01 {
                    "; this message cost one for each thing told in it (a story, a ballad, a jest, a eulogy, a retelling, a flyting)"
                } else if (before_charge - left - 1.0).abs() < 0.01 {
                    // R176: a read beside a refused action still cost one, unsaid.
                    "; this message cost one (reads alone are free)"
                } else {
                    "; a message of reads alone (look, chunks, rest, wants) is free"
                },
            ),
            "budget",
        );
        // (Watches 158 and 159, the gate: sixty messages gone in fourteen minutes at
        // a line a message, and forty-one when told: "no in-world reply said a
        // message holds twenty lines".) Said of a message of one line that cost one.
        if (before_charge - left - 1.0).abs() < 0.01 && outcomes.len() == 1 && !compiled {
            report.fact(
                "A message holds up to twenty lines and costs one however many it holds; each telling after its first costs one more."
                    .to_string(),
                "budget",
            );
        }
        if result.verdict != "PASS" && !asks_fault_only {
            report.fact(
                format!(
                    "A message refused at the door costs {} of one, not one",
                    match budget.fail_cost {
                        c if (c - 0.25).abs() < 1e-9 => "a quarter".to_string(),
                        c if (c - 0.5).abs() < 1e-9 => "a half".to_string(),
                        c => format!("{c}"),
                    }
                ),
                "budget",
            );
        }
    }
    if matches!(via, Via::Gate | Via::Http) {
        let said: Vec<String> = world
            .recent_events(500)
            .iter()
            .filter(|e| e.seq.0 > began)
            .filter(|e| {
                e.kind == crate::disremembered::NARRATIVE
                    && crate::disremembered::combat::addressed(&e.payload, actor)
            })
            .filter_map(|e| e.payload["text"].as_str().map(str::to_string))
            .collect();
        for line in said {
            // Not a second time: a creature's answer to a story is the statement's
            // own summary and also narrated to the teller, and a visitor read every
            // reply twice.
            // The same words in a different frame count too: the statement's own
            // line says `Vellic says, "…"` and the narrator `Vellic says to you, "…"`.
            let quoted: Option<&str> = line.find('"').and_then(|a| {
                line.rfind('"')
                    .filter(|b| *b > a + 12)
                    .map(|b| &line[a + 1..b])
            });
            // (Watch 85, the gate: a fall's whole paragraph, "The drowned hits you
            // for 6: 6 → 0 of 37. You go down…", twice in one reply: once in the
            // statement's own words and once as the narrator's, which ran on a
            // little differently at its end. A long line that opens as something
            // already said opens the same thing.)
            let head: String = line.trim().chars().take(90).collect();
            let already = report.lines.iter().any(|l| match l {
                Line::Quote { text, .. } => {
                    text.contains(line.trim())
                        || line.contains(text.trim())
                        || (head.chars().count() >= 90 && text.contains(&head))
                        || quoted.is_some_and(|q| text.contains(q))
                }
                Line::Fact { text, .. } => quoted.is_some_and(|q| text.contains(q)),
            });
            if !already {
                report.quote(line, "narrator");
            }
        }
    }
    // R136: the header only over lines (a new name's first message carried the
    // header and nothing under it).
    let pending: Vec<String> = pending
        .into_iter()
        .filter(|l| !l.trim().is_empty())
        .filter(|l| {
            !report.lines.iter().any(|r| match r {
                // (Watches 48 and 52: `messages`, sent in the same message, listed
                // the verdicts that "Meanwhile" then said again under it.)
                Line::Quote { text, .. } => {
                    let head: String = l.trim().chars().take(90).collect();
                    text.trim() == l.trim()
                        || (l.trim().len() >= 24 && text.contains(l.trim()))
                        || (head.chars().count() >= 90 && text.contains(&head))
                }
                Line::Fact { .. } => false,
            })
        })
        .collect();
    if !pending.is_empty() {
        report.quote(
            "Meanwhile, since your last message:".to_string(),
            "narrator",
        );
        for line in pending {
            report.quote(line, "narrator");
        }
    }
    finish(
        world,
        text.to_string(),
        result,
        report,
        acted,
        budget.remaining(actor, now),
        outcomes,
    )
}

fn finish(
    world: &mut World,
    message: String,
    result: CheckResult,
    report: Report,
    acted: bool,
    budget_remaining: f64,
    outcomes: Vec<StatementOutcome>,
) -> Passage {
    // Memories and things by what they are called, not their numbers.
    let mut report = report;
    for l in report.lines.iter_mut() {
        match l {
            Line::Quote { text, .. } | Line::Fact { text, .. } => {
                *text = crate::disremembered::called::humanize(world, text);
            }
        }
    }
    // The CLEAR reply is the words alone; the folds a page draws ride in the prose.
    let reply = crate::disremembered::called::unfolded(&report.render());
    let _ = world.note(
        foxing_log::Actor::Driver,
        "gate.reply",
        serde_json::json!({"to": report.to, "text": reply, "acted": acted}),
    );
    let ok = acted && outcomes.iter().all(|o| o.ok);
    Passage {
        message,
        verdict: result.verdict,
        score: result.score,
        acted,
        prose: report.prose(),
        reply,
        findings: result.findings,
        budget_remaining,
        ok,
        outcomes,
    }
}

/// A rejection cites every error by rule.
/// The verbs whose argument is one name, which a writer may leave unquoted.
const ONE_NAME: [&str; 5] = ["travel", "where", "take", "read", "drop"];

/// R192 (b): when every error in a message is the argument count of a one-name verb
/// written with a bare name of several words, the same message with those names
/// quoted, its check, and a line for each saying how it was read. `None` when that
/// does not make the message pass.
fn mend(
    checker: &Checker,
    text: &str,
    result: &CheckResult,
) -> Option<(String, CheckResult, Vec<String>)> {
    let errors: Vec<&foxing_clear::Finding> = result
        .findings
        .iter()
        .filter(|f| f.severity == foxing_clear::ERROR)
        .collect();
    if errors.is_empty() || errors.iter().any(|f| f.rule != "CL-I6") {
        return None;
    }
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let mut said = Vec::new();
    for f in errors {
        let n: usize = f.r#where.rsplit(' ').next()?.parse().ok()?;
        let st = result.message.statements.iter().find(|s| s.index == n)?;
        let verb = st.verb.as_deref()?;
        let args = st.arguments.as_deref()?.trim();
        // D68 b (David, 12-05): and a verb whose one argument is text takes its bare
        // words run together, as the page does (`almanac lees`, `buy moth dust
        // copper` were refused for their quotes and cost a message).
        let one_text = checker.signature(verb).is_some_and(|sig| {
            sig.len() == 1 && sig[0].get("type").and_then(Value::as_str) == Some("text")
        });
        let words = args.split_whitespace().count();
        if args.contains(['"', '\u{201c}', '\u{201d}'])
            || !((ONE_NAME.contains(&verb) && (2..=8).contains(&words))
                || (one_text && (1..=24).contains(&words)))
        {
            return None;
        }
        let line = lines.get_mut(st.line.checked_sub(1)?)?;
        let at = line.rfind(args)?;
        line.replace_range(at..at + args.len(), &format!("\"{args}\""));
        said.push(format!(
            "Statement {n} was read as `{verb}` with the one {} {}; write such a name in quotes",
            if one_text { "text" } else { "name" },
            curl_inner_quotes(&format!("\"{args}\""))
        ));
    }
    let mut mended = lines.join("\n");
    if text.ends_with('\n') {
        mended.push('\n');
    }
    let again = checker.check(&mended);
    if again
        .findings
        .iter()
        .any(|f| f.severity == foxing_clear::ERROR)
    {
        return None;
    }
    Some((mended, again, said))
}

fn rejection(result: &CheckResult, report: &mut Report) {
    let r#ref = result
        .message
        .field("REF")
        .filter(|r| !r.is_empty())
        .unwrap_or("without REF")
        .to_string();
    for f in result
        .findings
        .iter()
        .filter(|f| f.severity == foxing_clear::ERROR)
    {
        // Watch 35: `look and wants` failed CL-I2 and then, of the same statement, a
        // CL-I6 that took "and wants" for arguments. The first is the fault.
        if f.rule == "CL-I6"
            && result
                .findings
                .iter()
                .any(|g| g.rule == "CL-I2" && g.r#where == f.r#where)
        {
            continue;
        }
        let place = match f.r#where.as_str() {
            "header" => "The header".to_string(),
            "message" => "The message".to_string(),
            w => {
                let n = w.rsplit(' ').next().unwrap_or("0");
                format!("Statement {n}")
            }
        };
        // The rule by number and by what it says: a visitor met "failed rule CL-I5"
        // and had no way to know the verb was the problem.
        // The reason for the verb rule only, first clause, since a visitor met
        // "failed rule CL-I5" with no way to know the verb was the problem. Not for
        // the others: quoting the hedge or the relative time re-offends in the
        // world's own FACT, and the reply obeys the same checker.
        // And the two a hurried writer meets with no words at all (the Watch of
        // 11-14): too many statements, whose reason is a pair of numbers, and two
        // actions in one statement, said in the world's own words.
        // R246: no refusal is a bare code. The rest are said in the world's own
        // words, which quote nothing from the statement and so cannot re-offend.
        let own = match f.rule.as_str() {
            "CL-I2" => "a statement carries one action and one object: two things to do are two statements, each on its own line",
            "CL-R1" => "a clause opens with the name of its subject, written out",
            "CL-R2" => "a time is written as a date or as a numbered turn",
            "CL-R3" => "a number carries its unit",
            "CL-S1" => "each statement opens with a type tag",
            "CL-S2" => "one sentence to a statement",
            "CL-S3" => "the statement is over the word limit",
            "CL-S4" => "the statement repeats one before",
            "CL-S5" => "a statement ends with a period, after any closing quote",
            "CL-I3" => "the actor of the verb is named before the verb",
            "CL-I4" => "an obligation is written as a DO statement",
            "CL-C2" => "a fact the writer doubts is written as an INFER with its level",
            _ => "",
        };
        // R247: a bare name with "and" in it (`where Reading Rooms and Beyond`).
        let named = f.rule == "CL-I2"
            && f.r#where
                .rsplit(' ')
                .next()
                .and_then(|n| n.parse::<usize>().ok())
                .and_then(|n| result.message.statements.iter().find(|s| s.index == n))
                .and_then(|s| s.verb.as_deref())
                .is_some_and(|v| ONE_NAME.contains(&v));
        let why: String = if named {
            "one action to a statement; a name with `and` in it is written in quotes".to_string()
        } else if !own.is_empty() {
            own.to_string()
        } else if !matches!(f.rule.as_str(), "CL-I5" | "CL-I6" | "CL-I1" | "CL-M1") {
            String::new()
        } else {
            f.message
                .split(['.', ';'])
                .next()
                .unwrap_or("")
                .split_whitespace()
                .take(12)
                .collect::<Vec<_>>()
                .join(" ")
        };
        report.fact(
            if why.is_empty() {
                format!("{place} of message {ref} failed rule {}", f.rule)
            } else {
                format!("{place} of message {ref} failed rule {} ({why})", f.rule)
            },
            "clear_check",
        );
    }
    // D18 (a): a message runs whole or not at all; a score between is a count of
    // statements that passed, not partial credit, and the line says so.
    // R246: "scored 100 Legibility" beside "ran none of it" read as a contradiction:
    // the score counts sentences that read well, and a rule of form can fail apart
    // from that.
    report.fact(
        if result.score >= 100 {
            "Every statement read well (100 Legibility) and the message still broke the rule named above, so the world ran none of it: a message runs whole or not at all".to_string()
        } else {
            format!(
                "The message scored {} Legibility and the world ran none of it: a message runs whole or not at all",
                result.score
            )
        },
        "clear_check",
    );
    // (Watch 78, the gate: a question alone in free words, "Which creature is full
    // of stories now?", was refused at "0 Legibility" with no word on what can be
    // asked.) A refused message that carried a question is told what the world
    // answers, as an unanswered one is.
    if result
        .message
        .statements
        .iter()
        .any(|s| s.r#type.as_deref() == Some("ASK"))
    {
        report.fact(ANSWERS, "gate");
        for f in ANSWERS_ALSO {
            report.fact(*f, "gate");
        }
    }
    // Watches 27, 29 and 33: `almanac lees` and `buy "moth dust" copper` were refused
    // with a rule's number, and help shows the page's unquoted form.
    // Watch 37: `dig loft trefoil` was refused as "needs 2 arguments" with two words in it.
    if result.findings.iter().any(|f| {
        f.rule == "CL-I6"
            && f.message.contains("needs 2 arguments")
            && f.message.contains("gives 1")
    }) {
        report.fact(
            "Words written bare after a verb run together as one thing: where a verb wants two, put the second in quotes, as in `dig loft \"trefoil\"` and `story Kennoch \"...\"`",
            "gate",
        );
    }
    // (Watch 84, and R266 before it: `story "<text>" Wimble` and `give Wimble moth
    // dust` got a count of arguments and a word about quotes, and nothing of the
    // order.)
    if result.findings.iter().any(|f| {
        f.rule == "CL-I6"
            && (f.message.contains("quoted text for") || f.message.contains("arguments ("))
    }) {
        report.fact(
            "A verb's things go in the order `help <verb>` shows: for most a name first and quoted text last, as in `story Wimble \"a story\"`",
            "gate",
        );
    }
    // (Watch 89, the gate: a `tell` whose words held quotes of their own was refused
    // as "takes at most 2 arguments", with nothing of the quotes.)
    if result
        .findings
        .iter()
        .any(|f| f.rule == "CL-I6" && f.message.contains("takes at most"))
        && result
            .message
            .statements
            .iter()
            .any(|s| s.raw.matches('"').count() > 2)
    {
        report.fact(
            "A quoted text ends at its next quote mark: write the words inside a quoted text bare, or in single marks",
            "gate",
        );
    }
    // Watch 35: a DO with no MUST was refused with the rule's grammar and no line to copy.
    if result.findings.iter().any(|f| f.rule == "CL-I1") {
        report.fact(
            "A thing to do is written with its tag, a name and MUST, as in `[DO] you MUST look.`",
            "gate",
        );
    }
    if result
        .findings
        .iter()
        // (and `buy "stone roll" umber`, refused as two arguments with no word of how)
        .any(|f| {
            f.rule == "CL-I6"
                && (f.message.contains("quoted text") || f.message.contains("at most 1 argument"))
        })
    {
        report.fact(
            "Through the gate the words after such a verb go in one pair of quotes, whole, as in `almanac \"lees\"` and `buy \"moth dust copper\"`; `help` shows the page's unquoted form",
            "gate",
        );
    }
    if result.findings.iter().any(|f| f.rule == "CL-I5") {
        // R246: a way written as a verb (`go north`, `east`) is pointed at `travel`.
        const WAYS: [&str; 16] = [
            "go",
            "walk",
            "move",
            "head",
            "enter",
            "north",
            "south",
            "east",
            "west",
            "up",
            "down",
            "out",
            "back",
            "northeast",
            "northwest",
            "climb",
        ];
        let way = result
            .message
            .statements
            .iter()
            .filter_map(|s| s.verb.as_deref())
            .any(|v| WAYS.contains(&v));
        // David, 11-22: "we should work to determine intent of mistyped commands and
        // offer the player a 'did you mean...'". The words people reach for first.
        let meant = result
            .message
            .statements
            .iter()
            .filter_map(|s| s.verb.as_deref())
            .find_map(|v| {
                MEANT
                    .iter()
                    .find(|(said, _)| *said == v)
                    .map(|(said, m)| (*said, *m))
            });
        // (R285, Watch 40: "`use` is not a verb and nothing says a bandage works from
        // the pocket".) What a name reaches for `use` to do is done by carrying.
        if let Some(("use", _)) = meant {
            report.fact(
                "The world does not run `use`: nothing carried is used by a verb. A bandage, a salve or a charm works from your pocket by itself when its moment comes, a lantern does its work while it is carried, and `satchel` says what each thing you carry does",
                "gate",
            );
            return;
        }
        if let Some((said, m)) = meant {
            report.fact(
                format!("The world does not run `{said}`. Did you mean `{m}`? (`help {}` says how it is written; the `commands` tool lists every verb)", m.split(' ').next().unwrap_or(m)),
                "gate",
            );
            return;
        }
        report.fact(
            if way {
                "The verb for moving is `travel`, as in `travel north`; the `commands` tool lists every verb"
            } else {
                // Watch 30: a bare `vellum` and a bare `onward` were refused with this
                // and no word that a door's name goes after `travel`.
                "The `commands` tool lists the verbs this world runs; a door's name goes after `travel`, as in `travel north`"
            },
            "gate",
        );
    }
}

fn run_request(
    world: &mut World,
    msg: &Message,
    actor: &str,
    kind: ActorKind,
    report: &mut Report,
    outcomes: &mut Vec<StatementOutcome>,
) {
    let dos: Vec<&Statement> = msg
        .statements
        .iter()
        .filter(|s| s.r#type.as_deref() == Some("DO"))
        .collect();
    if dos.is_empty() {
        report.fact(
            "The REQUEST carried no DO statement for the world to run",
            "gate",
        );
        return;
    }
    // A death the sender has not read yet: the statements were written for another
    // room (a delver's "You go down… You go west" walked from the Threshold into a
    // digging), so only the reads run; the rest wait for a message written after.
    // The same holds for the statements after a death inside one message: they too
    // were written for the room the sender was in (an `attack` written for the
    // Stacks once hit a Threshold wisp, where nothing hunts).
    let mut woke = died_since_last_message(world, actor);
    // Which statement of this message the fall was at, when it was in this one.
    let mut fell_at: Option<usize> = None;
    let mut round_said = false;
    // R184: a refusal said once, and R162: a turn from a gone creature said once.
    let mut refused: Vec<(String, usize)> = Vec::new();
    let mut turned: Vec<String> = Vec::new();
    // The last statement that was a travel and arrived: a look right after is carried.
    let mut last_travel_ok: Option<usize> = None;
    // 11-14 (2 a): a travel that did not go. What follows was written for the room
    // beyond it, so only the reads run, as after a fall.
    let mut stayed_at: Option<usize> = None;
    // David, 11-17: a blow left this name where the next could fell it. The attacks
    // written after it in the same message were written before that was known (a
    // captain at ten hit points sent three, and the third was the fall): they are
    // held, and anything else (a `retreat`, a `rest`, a read) runs.
    let mut brink_at: Option<usize> = None;
    // The Watch of 11-21: a blow shoved a name through a door, and the statements
    // written after it ran in the room it landed in ("No such creature here.
    // Here: keeper."). They were written for the room it left: only reads run.
    let mut shoved_at: Option<usize> = None;
    let shoved_before = shoved_since_last_message(world, actor);
    let batch = dos.len() > 1;
    for st in dos {
        if let (Some(room), false, None) = (&shoved_before, woke, shoved_at) {
            let verb = st.verb.clone().unwrap_or_default();
            if !AFTER_DEATH.contains(&verb.as_str()) {
                report.fact(
                    format!("Statement {} did not run: a blow shoved you into {room} since your last message, and this was written for the room you left; only reads run in this message", st.index),
                    "gate",
                );
                continue;
            }
        }
        if let (Some(k), false) = (shoved_at, woke) {
            let verb = st.verb.clone().unwrap_or_default();
            if !AFTER_DEATH.contains(&verb.as_str()) {
                report.fact(
                    format!("Statement {} did not run: the blow at statement {k} shoved you into another room, and what was written before it was written for the room you left; only reads run after it", st.index),
                    "gate",
                );
                continue;
            }
        }
        if let Some(k) = brink_at {
            if st
                .verb
                .as_deref()
                .is_some_and(|v| v.eq_ignore_ascii_case("attack"))
            {
                report.fact(
                    format!("Statement {} was held: the blow at statement {k} left you where the next could be your last, and an attack written before that blow is not sent after that blow. Send the attack again to strike. Whatever else you wrote after it still runs, and each statement that runs here draws a blow, a read (`look`, `chunks`) as much as any", st.index),
                    "gate",
                );
                continue;
            }
        }
        if let (Some(k), false) = (stayed_at, woke) {
            let verb = st.verb.clone().unwrap_or_default();
            if !AFTER_DEATH.contains(&verb.as_str()) {
                report.fact(
                    format!("Statement {} did not run: the travel at statement {k} did not arrive (refused, or stopped short), and only reads run after it", st.index),
                    "gate",
                );
                continue;
            }
        }
        if woke {
            let verb = st.verb.clone().unwrap_or_default();
            if !AFTER_DEATH.contains(&verb.as_str()) {
                // The door this name woke at: "the Threshold" was said of names
                // whose door is the Postern.
                let door = crate::disremembered::find_citizen(world, actor)
                    .and_then(|f| crate::disremembered::rooms::room_of(world, f.citizen))
                    .and_then(|r| {
                        crate::disremembered::plain_str(
                            world,
                            r,
                            crate::disremembered::ROOM,
                            "name",
                        )
                        .map(str::to_string)
                    })
                    .map(|n| match n.strip_prefix("The ") {
                        Some(rest) => format!("the {rest}"),
                        None => n,
                    })
                    .unwrap_or_else(|| "your door".to_string());
                report.fact(
                    match fell_at {
                        Some(k) => format!("Statement {} did not run: {actor} fell at statement {k} and woke at {door}; only reads run after a fall", st.index),
                        None => format!("Statement {} did not run: {actor} fell since the last message and woke at {door}; only reads run after a fall", st.index),
                    },
                    "gate",
                );
                continue;
            }
        }
        let n = st.index;
        let is_sender =
            matches!(st.actor.as_deref(), Some(a) if a == actor || a == "I" || a == "i");
        if !is_sender {
            report.fact(
                format!("Statement {n} names {} as its actor and the world runs only the sender's own actions", st.actor.as_deref().unwrap_or("nobody")),
                "gate",
            );
            continue;
        }
        if matches!(st.modal.as_deref(), Some("MUST NOT") | Some("SHOULD NOT")) {
            report.fact(
                format!("Statement {n} is a prohibition and the world recorded nothing from it"),
                "gate",
            );
            continue;
        }
        let verb = st.verb.clone().unwrap_or_default();
        // `remember amber wisp`: a memory's word, taken apart from the bare words
        // the checker read it together with.
        let bare: Vec<bool> = st
            .args
            .iter()
            .map(|a| a.get("kind").and_then(Value::as_str) == Some("ref"))
            .collect();
        let args = Value::Array(crate::disremembered::called::unmerge(
            world,
            &verb,
            compile_arguments(&st.args),
            &bare,
        ));
        // The line as the card would write it: the verb and what follows it.
        let line_sent = format!(
            "{} {}",
            verb.to_lowercase(),
            args.as_array()
                .map(|a| a
                    .iter()
                    .map(|v| v
                        .as_str()
                        .map(str::to_string)
                        .unwrap_or_else(|| v.to_string()))
                    .collect::<Vec<_>>()
                    .join(" "))
                .unwrap_or_default()
        );
        // `travel` says the room it arrives in; a `look` right after it in the same
        // message is carried by it (the reply once quoted the room twice and the
        // checker warned on the pair).
        if verb.eq_ignore_ascii_case("look")
            && args.as_array().map_or(true, |a| {
                a.is_empty()
                    || a.iter()
                        .all(|v| v.as_str().is_some_and(|s| s.trim().is_empty()))
            })
            && last_travel_ok == Some(n.saturating_sub(1))
        {
            report.fact(
                format!("Statement {n} (look) is carried by statement {}: travel says the room it reaches", n - 1),
                "gate",
            );
            outcomes.push(StatementOutcome {
                statement: n,
                verb: verb.clone(),
                ok: true,
                result: serde_json::json!({"carried_by": n - 1}),
            });
            continue;
        }
        let before = world
            .log
            .head(&world.id)
            .ok()
            .flatten()
            .map(|s| s.0)
            .unwrap_or(0);
        let ctx = CallContext {
            actor: actor.to_string(),
            kind,
        };
        let mut refused_now = false;
        // A `look` is short only as the very next thing after a room's page.
        if matches!(kind, ActorKind::Citizen)
            && !verb.eq_ignore_ascii_case("look")
            && !crate::disremembered::tutorial::UNSENT.with(|u| u.get())
        {
            crate::disremembered::rooms::page_stale(world, actor);
        }
        match world.call(&ctx, &verb, &args) {
            Ok(out) => {
                // C21: what was just made or taken goes to its place; what was
                // spent or given has left it.
                if matches!(kind, ActorKind::Citizen) {
                    crate::disremembered::places::settle(world, actor);
                }
                if out.result["died"] == Value::Bool(true) {
                    woke = true;
                    fell_at = Some(n);
                }
                if verb.eq_ignore_ascii_case("travel") && out.result["died"] != Value::Bool(true) {
                    last_travel_ok = Some(n);
                }
                // The first hour: the Docent ticks the step this statement did, and
                // asks a new name which road it came for.
                if matches!(kind, ActorKind::Citizen) {
                    crate::disremembered::tutorial::after(
                        world,
                        actor,
                        &verb.to_lowercase(),
                        &out.result,
                    );
                    crate::disremembered::tutorial::sent(world, actor, &line_sent, None);
                }
                outcomes.push(StatementOutcome {
                    statement: n,
                    verb: verb.clone(),
                    ok: true,
                    result: out.result.clone(),
                });
                let after = world
                    .log
                    .head(&world.id)
                    .ok()
                    .flatten()
                    .map(|s| s.0)
                    .unwrap_or(0);
                let src = format!("ev-{after}");
                let at = iso_minute(world.now());
                if after > before {
                    report.receipt(format!("Statement {n} ran {verb} for {actor} at {at} and recorded events ev-{} to ev-{after}", before + 1), &src);
                } else {
                    report.receipt(
                        format!("Statement {n} ran {verb} for {actor} at {at} and changed nothing"),
                        &src,
                    );
                }
                // R64: in a batch, one statement's answer is capped so the others fit.
                let cap = if batch {
                    PER_STATEMENT_LINES
                } else {
                    usize::MAX
                };
                // R162: "X is gone; you turn on Y." once a message.
                let mut summary = out.summary;
                if let Some(end) = summary
                    .find("; you turn on ")
                    .and_then(|i| summary[i..].find(". ").map(|j| i + j + 2))
                {
                    let lead = summary[..end].to_string();
                    if turned.contains(&lead) {
                        summary = summary[end..].to_string();
                    } else {
                        turned.push(lead);
                    }
                }
                // (Watch 166, the gate: a walk in a batch stopped short, and the
                // `attack` lines after it struck what stood in the wrong room,
                // twice; one such message walked into a fall of 72 XP.) A walk that
                // stops short of where it was sent is a travel that did not arrive:
                // what follows was written for another room, and only reads run.
                if verb.eq_ignore_ascii_case("travel")
                    && stayed_at.is_none()
                    && summary.contains("Still to go: ")
                {
                    stayed_at = Some(n);
                }
                if verb.eq_ignore_ascii_case("attack")
                    && summary.contains("Its next blow could be your last")
                {
                    brink_at = Some(n);
                }
                if summary.contains(" shoves you ") && summary.contains("the door does the rest") {
                    shoved_at = Some(n);
                }
                if READ_VERBS.contains(&verb.to_lowercase().as_str()) {
                    report.reads.push(report.lines.len());
                }
                // IN SHORT, and a word met for the first time (short.rs).
                // (Not `more`: what it reads was shortened once, when it was said.)
                if matches!(kind, ActorKind::Citizen) && !verb.eq_ignore_ascii_case("more") {
                    // The headline is made from the whole reply; then the rulebook's
                    // sentences this name has already had in full are hushed.
                    let h = crate::disremembered::short::headline(&verb, &out.result, &summary);
                    summary = crate::disremembered::short::hush(world, actor, &summary);
                    if let Some(h) = h {
                        summary = format!("IN SHORT: {h}\n{summary}");
                    }
                    if let Some(g) = crate::disremembered::short::gloss(world, actor, &summary) {
                        summary = format!("{summary}\n{g}");
                    }
                }
                report.quote_capped(summary, &world.id.0, cap);
            }
            Err(e) => {
                // David, 11-21: "refused is free". A statement the world refused
                // did nothing, and draws no blow (two fell partly to these).
                refused_now = true;
                if matches!(kind, ActorKind::Citizen) {
                    crate::disremembered::tutorial::sent(
                        world,
                        actor,
                        &line_sent,
                        Some(&e.to_string()),
                    );
                }
                // Not the fight's own refusal: `retreat` may be the next statement.
                if verb.eq_ignore_ascii_case("travel")
                    && stayed_at.is_none()
                    && !e.to_string().contains("does not leave a fight")
                {
                    stayed_at = Some(n);
                }
                outcomes.push(StatementOutcome {
                    statement: n,
                    verb: verb.clone(),
                    ok: false,
                    result: serde_json::to_value(&e).unwrap_or(Value::Null),
                });
                let (reason, src) = match &e {
                    CommandError::Unknown { .. } => ("names no command this world has", "registry"),
                    CommandError::NotAllowed { .. } => {
                        ("names a command the sender may not call", "registry")
                    }
                    CommandError::MissingParam { .. } | CommandError::BadParam { .. } => {
                        ("gives arguments the command does not take", "registry")
                    }
                    CommandError::Precondition { .. } => {
                        ("was refused by the world as a precondition", "precondition")
                    }
                    CommandError::Internal { .. } => ("failed inside the world", "driver"),
                };
                report.receipt(format!("Statement {n} {reason}"), src);
                // R184: the same refusal again in one message is said once.
                let words = e.to_string();
                match refused.iter().find(|(w, _)| *w == words) {
                    Some((_, first)) => report.quote(
                        format!("The same answer as statement {first}."),
                        &world.id.0,
                    ),
                    None => {
                        refused.push((words.clone(), n));
                        report.quote(words, &world.id.0);
                    }
                }
            }
        }
        // A name through the gate is struck once a statement while something fights
        // it (its clock is the message), narrated into this reply with the rest.
        let round = if refused_now {
            Ok(None)
        } else {
            crate::disremembered::gate_round(
                world,
                &crate::disremembered::Curves::from_env(),
                actor,
                &verb,
            )
        };
        match round {
            Ok(Some(said)) => {
                // R238/R196: the rule, said the first time a statement that is not
                // a blow draws one (two testers lost half their blood to `look`s).
                if round_said {
                    report.quote(said, "narrator");
                } else {
                    round_said = true;
                    report.quote(
                        format!("{said} (That blow was for `{verb}`: while something fights you, every move you make that the world runs is answered by one of its own; a read, or a line it refuses, draws nothing. `retreat` first, or `attack`.)"),
                        "narrator",
                    );
                }
            }
            Ok(None) => {}
            Err(e) => report.fact(
                format!("The round after statement {n} failed inside the world: {e}"),
                "driver",
            ),
        }
        if !woke
            && world.recent_events(30).iter().any(|e| {
                e.kind == crate::disremembered::DIED
                    && e.payload["citizen"] == actor
                    && e.seq.0 > before
            })
        {
            woke = true;
            fell_at = Some(n);
        }
    }
}

fn run_query(
    world: &World,
    msg: &Message,
    actor: &str,
    asks: &dyn AskBinding,
    report: &mut Report,
) {
    let questions: Vec<&Statement> = msg
        .statements
        .iter()
        .filter(|s| s.r#type.as_deref() == Some("ASK"))
        .collect();
    if questions.is_empty() {
        report.fact(
            "The QUERY carried no ASK statement for the world to answer",
            "gate",
        );
        return;
    }
    // (Watch 63, the gate: "Where am I?" was told it "matched no question pattern",
    // and not what a question here may be. Said once a message, after the answers.)
    let mut unanswered = false;
    for st in questions {
        if st.pattern.is_none() {
            report.fact(
                format!(
                    "Question {} matched no question pattern and the world cannot compile it",
                    st.index
                ),
                "clear_check",
            );
            unanswered = true;
            continue;
        }
        if !asks.answer(world, actor, st, report) {
            report.fact(
                format!(
                    "Question {} matched a pattern this world does not answer yet",
                    st.index
                ),
                "gate",
            );
            unanswered = true;
        }
    }
    if unanswered {
        report.fact(ANSWERS, "gate");
        for f in ANSWERS_ALSO {
            report.fact(*f, "gate");
        }
    }
}

/// Observe as `actor`, for ask bindings.
pub fn observe(
    world: &World,
    actor: &str,
    query: Value,
) -> Result<crate::observe::Observed, QueryError> {
    let req: crate::observe::Request =
        serde_json::from_value(query).map_err(|e| QueryError::BadFilter {
            message: e.to_string(),
        })?;
    world.observe(
        &Viewer::actor(actor),
        ActorKind::Citizen,
        &req,
        &Limits::default(),
    )
}

/// The words people reach for first, and the verb each means ("did you mean").
/// What can be asked, said to a message whose question was refused or went
/// unanswered. (Watch 81, the gate: "failed rule CL-A2" was "never explained", a
/// creature's level was asked and "The world knows no citizen named Gedder the
/// wisp", and "Which creature is full of stories?" got no word that no question
/// asks it.)
const ANSWERS: &str = "The world answers: where is X; what is the level, hit points, attack or room of X; a count of creatures, citizens or chunks";
/// (Each fact is a statement of the reply, and the reply passes its own checker:
/// one sentence, twenty-five words.)
const ANSWERS_ALSO: &[&str] = &[
    "The world also answers what is the way to X",
    "The level, hit points, attack and room are of a name and not of a creature",
    "Rule CL-A2 means a question in none of these shapes; `wants` and `look` say what a creature wants or holds and who is near",
];

pub(crate) const MEANT: &[(&str, &str)] = &[
    // (Watch 40: `use bandage`. A made thing works from the satchel or its
    // place, with nothing to send; `satchel` says what each does.)
    ("use", "satchel"),
    ("wield", "satchel"),
    // (Watch 65: `shelf`, to see the shelf, refused a whole message.)
    ("shelf", "palace"),
    // (Watch 67: `ask picnicker what do you hold`. A creature is asked by
    // telling it the question.)
    ("ask", "tell"),
    ("equip", "satchel"),
    ("up", "travel up"),
    ("down", "travel down"),
    ("inventory", "satchel"),
    ("inv", "satchel"),
    ("bag", "satchel"),
    ("items", "satchel"),
    ("make", "craft"),
    ("build", "craft"),
    ("forge", "craft"),
    ("learn", "lore"),
    ("unlock", "lore"),
    ("knowledge", "lore"),
    ("kills", "bestiary"),
    ("answer", "study"),
    ("open", "study"),
    ("examine", "read"),
    ("inspect", "read"),
    ("talk", "tell"),
    ("speak", "tell"),
    ("ask", "tell"),
    ("whisper", "tell"),
    ("fight", "attack"),
    ("hit", "attack"),
    ("kill", "attack"),
    ("strike", "attack"),
    ("flee", "retreat"),
    ("run", "retreat"),
    ("escape", "retreat"),
    ("heal", "rest"),
    ("sleep", "rest"),
    ("stats", "chunks"),
    ("status", "chunks"),
    ("level", "chunks"),
    ("score", "chunks"),
    ("quests", "wants"),
    ("quest", "wants"),
    ("pick", "take"),
    ("get", "take"),
    ("grab", "take"),
    ("who", "look"),
    ("exits", "look"),
    ("l", "look"),
    ("i", "satchel"),
    ("sing", "ballad"),
    ("insult", "flyting"),
    ("nickname", "dub"),
    ("persuade", "coax"),
    ("mourn", "eulogy"),
    ("joke", "jest"),
    ("start", "tutorial"),
    ("play", "tutorial"),
    ("begin", "tutorial"),
    ("guide", "tutorial"),
    ("tutor", "tutorial"),
    ("hunt", "tutorial hunt"),
    ("hint", "next"),
    ("todo", "next"),
    ("what", "next"),
    ("now", "next"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::disremembered::{self, ask::Asks};
    use crate::world::LogBacking;
    use foxing_log::WorldId;
    use foxing_store::Store;
    use foxing_time::Duration;

    const PASS: &str = "a-passphrase-of-eight";

    fn world() -> World {
        let mut w = World::open(
            WorldId("disremembered".into()),
            Store::new(disremembered::registry()),
            LogBacking::Memory,
        )
        .unwrap();
        w.fixed_now = Some(Timestamp(1_793_100_000_000));
        w.seed(3);
        disremembered::ensure_world(&mut w).unwrap();
        disremembered::register(
            &mut w,
            disremembered::Curves::with_half_life(Duration::seconds(600)),
        );
        w.tick();
        disremembered::login(&mut w, "lantern-7", "test", PASS).unwrap();
        disremembered::login(&mut w, "spacepants", "test", PASS).unwrap();
        w
    }

    fn send(
        w: &mut World,
        checker: &Checker,
        budget: &mut HourBudget,
        actor: &str,
        text: &str,
    ) -> Passage {
        send_via(w, checker, budget, actor, Via::Gate, text)
    }

    fn send_via(
        w: &mut World,
        checker: &Checker,
        budget: &mut HourBudget,
        actor: &str,
        via: Via,
        text: &str,
    ) -> Passage {
        let p = pass(
            w,
            checker,
            budget,
            &Asks,
            actor,
            ActorKind::Citizen,
            via,
            via != Via::Gate,
            text,
        );
        // The world's own replies pass the same checker, always.
        let verdict = checker.check(&p.reply);
        assert_eq!(
            verdict.errors,
            0,
            "the world's reply fails its own checker:\n{}\n{}",
            p.reply,
            verdict.format_report()
        );
        p
    }

    fn msg(from: &str, intent: &str, body: &str) -> String {
        format!("FROM: {from}\nTO: disremembered\nINTENT: {intent}\nREF: {from}-test-1\n\n{body}\n")
    }

    /// D190 (David, 12-22): `retreat` leaves the room, and a name hunted and not
    /// yet struck sends it for nothing with under a message left. (Watch 163, the
    /// gate: stranded thirty-seven minutes, every way out "costs 1.00".)
    #[test]
    fn a_hunted_name_with_under_a_message_left_retreats_for_nothing() {
        let mut w = world();
        let checker = checker();
        let mut budget = HourBudget::new(60.0, 0.25);
        disremembered::grown(&mut w, "lantern-7");
        let text = msg(
            "lantern-7",
            "REQUEST",
            "[DO] lantern-7 MUST travel to the east.\n[DO] lantern-7 MUST travel north anyway.",
        );
        let p = send(&mut w, &checker, &mut budget, "lantern-7", &text);
        assert!(p.acted, "{}", p.reply);
        let me = disremembered::find_citizen(&w, "lantern-7")
            .unwrap()
            .citizen;
        assert!(disremembered::combat::hunted(&w, me), "{}", p.reply);
        let room = disremembered::rooms::room_of(&w, me);
        let now = w.now();
        let left = budget.remaining("lantern-7", now);
        budget.charge_cost("lantern-7", now, left - 0.5);
        let text = msg("lantern-7", "REQUEST", "[DO] lantern-7 MUST retreat.");
        let p = send(&mut w, &checker, &mut budget, "lantern-7", &text);
        assert!(p.acted, "{}", p.reply);
        assert_ne!(disremembered::rooms::room_of(&w, me), room, "{}", p.reply);
        assert!(
            p.reply.contains("so this message cost nothing"),
            "{}",
            p.reply
        );
        assert!(
            (budget.remaining("lantern-7", w.now()) - 0.5).abs() < 1e-9,
            "{}",
            p.reply
        );
    }

    #[test]
    fn a_message_written_before_a_death_runs_only_its_reads() {
        let mut w = world();
        let checker = checker();
        let mut budget = HourBudget::new(60.0, 0.25);
        let text = msg("lantern-7", "REQUEST", "[DO] lantern-7 MUST look.");
        let p = send(&mut w, &checker, &mut budget, "lantern-7", &text);
        assert!(p.ok, "{}", p.prose);
        // Something took them down between messages (the record says so).
        w.note(
            foxing_log::Actor::Driver,
            crate::disremembered::DIED,
            serde_json::json!({"citizen": "lantern-7", "level": 0.0, "share": 0.0, "lost": []}),
        )
        .unwrap();
        let text = msg(
            "lantern-7",
            "REQUEST",
            "[DO] lantern-7 MUST travel to the east.\n[DO] lantern-7 MUST look.",
        );
        let p = send(&mut w, &checker, &mut budget, "lantern-7", &text);
        assert!(
            p.reply
                .contains("Statement 1 did not run: lantern-7 fell since the last message and woke at the Threshold; only reads run after a fall"),
            "{}",
            p.reply
        );
        assert!(p.reply.contains("Statement 2 ran look"), "{}", p.reply);
        // The next message runs as written.
        let text = msg(
            "lantern-7",
            "REQUEST",
            "[DO] lantern-7 MUST travel to the east.",
        );
        let p = send(&mut w, &checker, &mut budget, "lantern-7", &text);
        assert!(p.reply.contains("Statement 1 ran travel"), "{}", p.reply);
    }

    #[test]
    fn a_name_through_the_gate_is_struck_once_a_statement_not_on_the_clock() {
        let mut w = world();
        let checker = checker();
        let mut budget = HourBudget::new(60.0, 0.25);
        disremembered::login_as(&mut w, "lantern-7", "gate", PASS, false).unwrap();
        assert!(disremembered::combat::through_the_gate(&w, "lantern-7"));
        let text = msg(
            "lantern-7",
            "REQUEST",
            "[DO] lantern-7 MUST travel to the east.\n[DO] lantern-7 MUST travel north anyway.",
        );
        send(&mut w, &checker, &mut budget, "lantern-7", &text);
        disremembered::grown(&mut w, "lantern-7");
        // The ambush is the first round, on the clock.
        w.fixed_now = Some(w.now().plus(Duration::seconds(19)));
        w.tick();
        let f = disremembered::find_citizen(&w, "lantern-7").unwrap();
        let after_ambush = disremembered::combat::hp(&w, f.citizen);
        assert!(after_ambush < 30.0, "{after_ambush}");
        // A minute of ticks: no strike comes on the clock for a gate name.
        for i in 1..=6 {
            w.fixed_now = Some(w.now().plus(Duration::seconds(10 * i)));
            w.tick();
        }
        let quiet = disremembered::combat::hp(&w, f.citizen);
        assert!(
            quiet >= after_ambush - 0.01,
            "struck on the clock: {after_ambush} -> {quiet}"
        );
        // D169 b: a read is answered by nothing: three looks, and only the ambush's
        // own line is in the reply.
        let text = msg(
            "lantern-7",
            "REQUEST",
            "[DO] lantern-7 MUST look.\n[DO] lantern-7 MUST look.\n[DO] lantern-7 MUST look.",
        );
        let p = send(&mut w, &checker, &mut budget, "lantern-7", &text);
        assert_eq!(p.reply.matches("hits you for").count(), 1, "{}", p.reply);
        assert!(disremembered::combat::hp(&w, f.citizen) >= quiet - 0.01);
        // Each move is a round: a step, and a strike after it, in the reply.
        let text = msg(
            "lantern-7",
            "REQUEST",
            "[DO] lantern-7 MUST step B2.\n[DO] lantern-7 MUST step C2.\n[DO] lantern-7 MUST step B2.",
        );
        let p = send(&mut w, &checker, &mut budget, "lantern-7", &text);
        let hits = p.reply.matches("hits you for").count();
        // (Two at the least: a step onto the cell it stands on is refused, and a
        // line refused is answered by nothing.)
        assert!(hits >= 2, "{}", p.reply);
        let first = p.reply.find("Statement 1 ran step").unwrap();
        let second = p.reply.find("Statement 2 ran step").unwrap();
        let round_one = p.reply[first..].find("The hollow hits you for").unwrap() + first;
        assert!(round_one < second, "{}", p.reply);
        assert!(disremembered::combat::hp(&w, f.citizen) < quiet);
    }

    #[test]
    fn a_reply_through_the_gate_carries_what_happened_since_you_last_wrote() {
        let mut w = world();
        let checker = checker();
        let mut budget = HourBudget::new(60.0, 0.25);
        // Into the Shallows, where hollows ambush a few seconds after you arrive.
        let text = msg(
            "lantern-7",
            "REQUEST",
            "[DO] lantern-7 MUST travel to the east.\n[DO] lantern-7 MUST travel north anyway.",
        );
        let p = send(&mut w, &checker, &mut budget, "lantern-7", &text);
        assert!(p.ok, "{}", p.prose);
        assert!(
            !p.reply.contains("stands up out of the water"),
            "nothing has happened yet"
        );
        crate::disremembered::grown(&mut w, "lantern-7");
        w.fixed_now = Some(w.now().plus(Duration::seconds(19)));
        w.tick();
        // The next message's reply says what the hollow did, as the narrator's quote.
        let text = msg("lantern-7", "REQUEST", "[DO] lantern-7 MUST look.");
        let p = send(&mut w, &checker, &mut budget, "lantern-7", &text);
        assert!(
            p.reply
                .contains("[QUOTE] The hollow stands up out of the water and comes at you.")
                && p.reply.contains("[src:narrator]"),
            "{}",
            p.reply
        );
        assert!(
            p.prose.contains("stands up out of the water"),
            "{}",
            p.prose
        );
        // And not twice.
        let text = msg("lantern-7", "REQUEST", "[DO] lantern-7 MUST retreat.");
        let p = send(&mut w, &checker, &mut budget, "lantern-7", &text);
        assert!(
            !p.reply.contains("stands up out of the water"),
            "{}",
            p.reply
        );
        // A session or the text port hears these another way: not repeated there.
        w.fixed_now = Some(w.now().plus(Duration::seconds(15)));
        w.tick();
        let p = send_via(
            &mut w,
            &checker,
            &mut budget,
            "lantern-7",
            Via::Session,
            "look",
        );
        assert!(
            !p.reply.contains("[src:narrator]") || !p.reply.contains("hits you"),
            "{}",
            p.reply
        );
    }

    /// D195 a (David, 12-26): a reply through the gate is capped near 400 words,
    /// the rest is behind `more`, and `more` costs nothing.
    #[test]
    fn a_long_reply_is_capped_and_more_reads_the_rest_free() {
        let mut w = world();
        let checker = checker();
        let mut budget = HourBudget::new(60.0, 0.25);
        let text = msg(
            "lantern-7",
            "REQUEST",
            "[DO] lantern-7 MUST help card.\n[DO] lantern-7 MUST help errand.\n[DO] lantern-7 MUST help shelve.\n[DO] lantern-7 MUST help level.\n[DO] lantern-7 MUST help meter.\n[DO] lantern-7 MUST help word.\n[DO] lantern-7 MUST help meaning.",
        );
        let p = send(&mut w, &checker, &mut budget, "lantern-7", &text);
        assert_eq!(p.verdict, "PASS", "{:?}", p.findings);
        let body = p.reply.split_once("\n\n").unwrap().1;
        let quoted: usize = body
            .lines()
            .filter(|l| l.starts_with("[QUOTE]"))
            .map(|l| l.split_whitespace().count())
            .sum();
        assert!(
            quoted <= REPLY_WORDS + 40,
            "{quoted} words of quote:\n{}",
            p.reply
        );
        assert!(
            p.reply.contains("The world kept back ") && p.reply.contains("send the statement more"),
            "{}",
            p.reply
        );
        // Every statement's refusal or receipt is a FACT, and no FACT is kept back.
        let left = budget.remaining("lantern-7", w.now());
        let more = send(
            &mut w,
            &checker,
            &mut budget,
            "lantern-7",
            &msg("lantern-7", "REQUEST", "[DO] lantern-7 MUST more."),
        );
        assert_eq!(more.verdict, "PASS", "{:?}", more.findings);
        assert!(more.reply.contains("[QUOTE] "), "{}", more.reply);
        assert!(
            !more.reply.contains("Nothing more is kept"),
            "{}",
            more.reply
        );
        assert_eq!(
            budget.remaining("lantern-7", w.now()),
            left,
            "`more` is free"
        );
        // Read once: a reply that was whole keeps nothing.
        let mut last = more;
        for _ in 0..6 {
            if last.reply.contains("Nothing more is kept") {
                break;
            }
            last = send(
                &mut w,
                &checker,
                &mut budget,
                "lantern-7",
                &msg("lantern-7", "REQUEST", "[DO] lantern-7 MUST more."),
            );
        }
        assert!(
            last.reply.contains("Nothing more is kept"),
            "{}",
            last.reply
        );
    }

    /// The cut itself: a FACT and a fall are never kept back, a long quote is cut
    /// between sentences, and a reply a little over the cap is left whole.
    #[test]
    fn the_cap_keeps_facts_and_falls_and_cuts_between_sentences() {
        let head = "FROM: w\nTO: a\nINTENT: REPORT";
        let long = (0..90)
            .map(|i| format!("Sentence {i} has six words here."))
            .collect::<Vec<_>>()
            .join(" ");
        let reply = format!(
            "{head}\n\n[QUOTE] {long} [src:w]\n[QUOTE] A tail line that waits. [src:w]\n[QUOTE] You go down in the Shallows. [src:w]\n[FACT] Statement 2 did not run. [src:gate]\n"
        );
        let (shown, rest) = cap_reply(&reply);
        assert!(
            shown.contains("You go down in the Shallows")
                && shown.contains("Statement 2 did not run"),
            "{shown}"
        );
        assert!(
            shown.contains(" … [src:w]") && shown.contains("The world kept back 2 lines"),
            "{shown}"
        );
        assert!(
            rest[0].starts_with("… Sentence ") && rest[1] == "A tail line that waits.",
            "{rest:?}"
        );
        // Two answers share the words: the short one whole, the long one by its start;
        // and a refusal's own words are never kept back.
        let two = format!(
            "{head}\n\n[FACT] Statement 1 ran look. [src:e]\n[QUOTE] {long} [src:w]\n[FACT] Statement 2 ran attack. [src:e]\n[QUOTE] IN SHORT: You hit it for 4. [src:w]\n[FACT] Statement 3 was refused by the world as a precondition. [src:precondition]\n[QUOTE] {long} [src:w]\n"
        );
        let (shown, rest) = cap_reply(&two);
        assert!(
            shown.contains("IN SHORT: You hit it for 4.")
                && shown.contains("Sentence 89 has six words here. [src:w]"),
            "{shown}"
        );
        assert_eq!(rest.len(), 1, "{rest:?}");
        // A blow in what is kept back is said in what is shown (Watch 178), and an
        // answer with no sentence's end in reach is there by its first words.
        let blow = format!(
            "{head}\n\n[FACT] Statement 1 ran look. [src:e]\n[QUOTE] {long} The wisp hits you for 3. And more. [src:w]\n[FACT] Statement 2 ran chunks. [src:e]\n[QUOTE] {} [src:w]\n",
            (0..300).map(|i| format!("word{i}")).collect::<Vec<_>>().join(" ")
        );
        let (shown, rest) = cap_reply(&blow);
        assert!(
            shown.contains(
                "(From what is kept back, because it cost you:) The wisp hits you for 3."
            ),
            "{shown}"
        );
        assert!(
            shown.contains("[QUOTE] word0 word1 ") && rest.iter().any(|r| r.contains("word299")),
            "{shown}"
        );
        let small = format!(
            "{head}\n\n[QUOTE] {} [src:w]\n",
            (0..70)
                .map(|i| format!("Sentence {i} has six words here."))
                .collect::<Vec<_>>()
                .join(" ")
        );
        assert!(cap_reply(&small).1.is_empty());
    }

    #[test]
    fn a_request_runs_each_do_in_order_and_reports_each_on_its_own() {
        let mut w = world();
        let checker = checker();
        let mut budget = HourBudget::new(60.0, 0.25);
        let text = msg(
            "lantern-7",
            "REQUEST",
            "[FACT] lantern-7 stands at the Threshold as of 2026-10-27T02:00Z. [src:ev-1]\n[DO] lantern-7 MUST travel to the east.\n[DO] lantern-7 MUST attack the wisp.\n[DO] lantern-7 MUST NOT retreat.\n[DO] spacepants SHOULD rest.\n[DO] lantern-7 MAY shelve chunk-999.",
        );
        let p = send(&mut w, &checker, &mut budget, "lantern-7", &text);
        assert_eq!(p.verdict, "PASS", "{:?}", p.findings);
        assert!(p.acted);
        let reply = &p.reply;
        assert!(
            reply.starts_with(
                "FROM: disremembered\nTO: lantern-7\nINTENT: REPORT\nREF: lantern-7-test-1\n\n"
            ),
            "{reply}"
        );
        assert!(
            reply.contains("[FACT] Statement 2 ran travel for lantern-7 at 2026-10-27T11:20Z"),
            "{reply}"
        );
        assert!(
            reply.contains("[QUOTE] You go east. The Fogbank."),
            "{reply}"
        );
        assert!(
            reply.contains("[FACT] Statement 3 ran attack for lantern-7"),
            "{reply}"
        );
        assert!(
            (reply.contains("[QUOTE] You hit the ") || reply.contains("[QUOTE] You swing at the "))
                && reply.contains(" wisp"),
            "{reply}"
        );
        assert!(reply.contains("[FACT] Statement 4 is a prohibition and the world recorded nothing from it. [src:gate]"), "{reply}");
        assert!(reply.contains("[FACT] Statement 5 names spacepants as its actor and the world runs only the sender's own actions. [src:gate]"), "{reply}");
        assert!(
            reply.contains(
                "[FACT] Statement 6 was refused by the world as a precondition. [src:precondition]"
            ),
            "{reply}"
        );
        // (Mid-fight, the shelf is refused before the chunk is looked for.)
        assert!(
            reply.contains("[QUOTE] You are in a fight; nothing goes on the shelf until it is over. [src:disremembered]"),
            "{reply}"
        );
        assert!((p.budget_remaining - 59.0).abs() < 1e-9);
        // The world moved: lantern-7 is in the Fogbank, in a fight.
        let look = w
            .call(
                &CallContext {
                    actor: "lantern-7".into(),
                    kind: ActorKind::Citizen,
                },
                "look",
                &Value::Array(vec![]),
            )
            .unwrap();
        assert_eq!(look.result["room"], "The Fogbank");
    }

    #[test]
    fn a_query_is_answered_from_observations_with_event_citations() {
        let mut w = world();
        let checker = checker();
        let mut budget = HourBudget::new(60.0, 0.25);
        w.call(
            &CallContext {
                actor: "spacepants".into(),
                kind: ActorKind::Admin,
            },
            "earn",
            &serde_json::json!(["hydra", 100]),
        )
        .unwrap();
        let text = msg(
            "lantern-7",
            "QUERY",
            "[ASK] Where is spacepants?\n[ASK] What is the level of spacepants?\n[ASK] What is the level of me?\n[ASK] How many chunks does spacepants hold?\n[ASK] How many creatures are in the fogbank?\n[ASK] What is the hit points of spacepants?\n[ASK] Where is nobody-here?\n[ASK] Who governs the fogbank?",
        );
        let p = send(&mut w, &checker, &mut budget, "lantern-7", &text);
        assert_eq!(p.verdict, "PASS", "{:?}", p.findings);
        let r = &p.reply;
        assert!(
            r.contains("[FACT] spacepants is in the Threshold as of 2026-10-27T"),
            "{r}"
        );
        assert!(
            r.contains("[FACT] The level of spacepants is not visible to lantern-7. [src:ev-"),
            "{r}"
        );
        assert!(
            r.contains("[FACT] The level of lantern-7 is 0.00 XP as of"),
            "{r}"
        );
        assert!(
            r.contains("[FACT] spacepants holds 1 chunks in the active window as of"),
            "{r}"
        );
        assert!(
            r.contains(" creatures are in the Fogbank as of")
                || r.contains(" creature is in the Fogbank as of")
                || r.contains("0 creatures are in the Fogbank"),
            "{r}"
        );
        assert!(
            r.contains("[FACT] spacepants has 40 HP of 40 HP as of"),
            "{r}"
        );
        // A window past the engine's breadth (a hundred) still answers the level
        // question and the chunks readout: both come from the store. (#1)
        for _ in 0..120 {
            w.call(
                &CallContext {
                    actor: "lantern-7".into(),
                    kind: ActorKind::Admin,
                },
                "earn",
                &serde_json::json!(["moth", 2]),
            )
            .unwrap();
        }
        let text = msg("lantern-7", "QUERY", "[ASK] What is the level of me?");
        let p = send(&mut w, &checker, &mut budget, "lantern-7", &text);
        assert!(
            p.reply
                .contains("[FACT] The level of lantern-7 is 240.00 XP as of"),
            "{}",
            p.reply
        );
        let out = w
            .call(
                &CallContext {
                    actor: "lantern-7".into(),
                    kind: ActorKind::Citizen,
                },
                "chunks",
                &Value::Array(vec![]),
            )
            .unwrap();
        assert!(out.summary.starts_with("Level 240.00"), "{}", out.summary);
        assert!(
            out.summary
                .contains("… and 20 smaller, worth 40.00 together"),
            "{}",
            out.summary
        );
        assert_eq!(out.result["chunks"].as_array().unwrap().len(), 120);
        // The board counts lantern-7's lines through the Gate: two written
        // messages of eight and one ASK lines (an ASK counts one) and the one DO.
        let (lines, _) = crate::disremembered::board::board(&w);
        let l = lines.iter().find(|l| l.name == "lantern-7").unwrap();
        assert!(l.actions >= 2, "{}", l.actions);
        assert!((l.per_action - l.holding / l.actions as f64).abs() < 1e-9);
        assert!(
            r.contains("[FACT] The world knows no citizen or named creature called nobody-here"),
            "{r}"
        );
        assert!(
            r.contains(
                "[FACT] Question 8 matched a pattern this world does not answer yet. [src:gate]"
            ) && r.contains("[FACT] The world answers: where is X;"),
            "{r}"
        );
    }

    /// R286: one question the vocabulary has no pattern for does not refuse the
    /// others, and the way to a room is a question the world answers.
    #[test]
    fn a_question_with_no_pattern_does_not_refuse_the_rest() {
        let mut w = world();
        let checker = checker();
        let mut budget = HourBudget::new(60.0, 0.25);
        let p = send(
            &mut w,
            &checker,
            &mut budget,
            "lantern-7",
            &msg("lantern-7", "REQUEST", "[DO] lantern-7 MUST look."),
        );
        assert!(p.ok, "{}", p.prose);
        // Watch 76: a question beside a command in a REQUEST is not dropped unsaid.
        let p = send(
            &mut w,
            &checker,
            &mut budget,
            "lantern-7",
            &msg(
                "lantern-7",
                "REQUEST",
                "[DO] lantern-7 MUST look.\n[ASK] Where is me?",
            ),
        );
        assert!(
            p.reply.contains("Statement 2 asked a question and was not answered, because a REQUEST runs actions only"),
            "{}",
            p.reply
        );
        let text = msg(
            "lantern-7",
            "QUERY",
            "[ASK] Whence cometh the moon?\n[ASK] Where is me?\n[ASK] What is the way to the fogbank?",
        );
        let p = send(&mut w, &checker, &mut budget, "lantern-7", &text);
        assert_eq!(p.verdict, "FAIL");
        assert!(
            p.reply.contains("Question 1 matched no question pattern"),
            "{}",
            p.reply
        );
        assert!(p.reply.contains("lantern-7 is in "), "{}", p.reply);
        assert!(!p.reply.contains("refused at the door"), "{}", p.reply);
        assert!(
            p.reply.contains("The way to the Fogbank is 1 step")
                && p.reply.contains("The steps of that way, in order: east."),
            "{}",
            p.reply
        );
        // Every question unmatched is still a refusal.
        let p = send(
            &mut w,
            &checker,
            &mut budget,
            "lantern-7",
            &msg("lantern-7", "QUERY", "[ASK] Whence cometh the moon?"),
        );
        assert!(p.reply.contains("the world ran none of it"), "{}", p.reply);
    }

    #[test]
    fn a_failing_message_is_refused_by_rule_and_costs_a_fraction() {
        let mut w = world();
        let checker = checker();
        let mut budget = HourBudget::new(60.0, 0.25);
        let text = msg(
            "lantern-7",
            "REQUEST",
            "[FACT] It probably rained yesterday.\n[DO] lantern-7 MUST nuke the hydra.",
        );
        let before = w.log.head(&w.id).unwrap().unwrap().0;
        let p = send(&mut w, &checker, &mut budget, "lantern-7", &text);
        assert_eq!(p.verdict, "FAIL");
        assert!(!p.acted);
        assert!(p.reply.contains("[FACT] Statement 1 of message lantern-7-test-1 failed rule CL-C2 (a fact the writer doubts is written as an INFER with its level). [src:clear_check]"), "{}", p.reply);
        assert!(
            p.reply.contains("failed rule CL-R1 (a clause opens"),
            "{}",
            p.reply
        );
        assert!(
            p.reply
                .contains("failed rule CL-R2 (a time is written as a date"),
            "{}",
            p.reply
        );
        // The verb rule says why; a visitor met "failed rule CL-I5" and nothing more.
        assert!(p.reply.contains("[FACT] Statement 2 of message lantern-7-test-1 failed rule CL-I5 (Verb 'nuke' is not an approved action verb for the sender). [src:clear_check]"), "{}", p.reply);
        assert!(
            p.reply.contains("Legibility and the world ran none of it"),
            "{}",
            p.reply
        );
        assert!((p.budget_remaining - 59.75).abs() < 1e-9);
        // Nothing happened in the world beyond the record of the exchange itself.
        let events = w
            .log
            .read_all(&w.id, foxing_log::Cursor { after: before })
            .unwrap();
        let kinds: Vec<&str> = events.iter().map(|e| e.kind.as_str()).collect();
        assert_eq!(kinds, vec!["gate.message", "gate.reply"]);
        assert_eq!(events[0].payload["text"], text);
        assert_eq!(events[1].payload["text"], p.reply);
    }

    #[test]
    fn the_gate_acts_only_for_the_authenticated_sender_addressing_this_world() {
        let mut w = world();
        let checker = checker();
        let mut budget = HourBudget::new(60.0, 0.25);
        let p = send(
            &mut w,
            &checker,
            &mut budget,
            "lantern-7",
            &msg("spacepants", "REQUEST", "[DO] spacepants MUST travel east."),
        );
        assert!(!p.acted);
        assert!(
            p.reply
                .contains("names spacepants as FROM, and the world authenticated lantern-7"),
            "{}",
            p.reply
        );
        let elsewhere = "FROM: lantern-7\nTO: spacepants\nINTENT: INFORM\n\n[FACT] The fog is thick as of 2026-10-27T02:00Z. [src:ev-1]\n";
        let p = send(&mut w, &checker, &mut budget, "lantern-7", elsewhere);
        assert!(!p.acted);
        assert!(
            p.reply
                .contains("addressed to spacepants, and this world is disremembered"),
            "{}",
            p.reply
        );
        let inform = msg(
            "lantern-7",
            "INFORM",
            "[FACT] The fog is thick as of 2026-10-27T02:00Z. [src:ev-1]",
        );
        let p = send(&mut w, &checker, &mut budget, "lantern-7", &inform);
        assert!(!p.acted);
        assert!(p.reply.contains("recorded nothing from it"), "{}", p.reply);
    }

    #[test]
    fn a_budget_mark_is_said_once_and_a_missed_one_is_said_late() {
        let mut b = HourBudget::new(60.0, 0.25);
        let now = Timestamp(1_000);
        assert_eq!(b.mark_due("a", now), None);
        b.charge_cost("a", now, 41.0);
        assert_eq!(b.mark_due("a", now), Some(20.0));
        assert_eq!(b.mark_due("a", now), None);
        // Two marks crossed between sayings: the lower is the one said.
        b.charge_cost("a", now, 15.0);
        assert_eq!(b.mark_due("a", now), Some(5.0));
        b.charge_cost("a", now, 2.5);
        assert_eq!(b.mark_due("a", now), Some(2.0));
        assert_eq!(b.mark_due("a", now), None);
        // A new hour, and the marks are to say again.
        let later = Timestamp(1_000 + 3_600_001);
        assert_eq!(b.mark_due("a", later), None);
        b.check_cost("a", later, 45.0).unwrap();
        b.charge_cost("a", later, 45.0);
        assert_eq!(b.mark_due("a", later), Some(20.0));
    }

    #[test]
    fn the_hourly_budget_runs_out_and_comes_back() {
        let mut w = world();
        let checker = checker();
        let mut budget = HourBudget::new(2.0, 0.25);
        let q = msg("lantern-7", "QUERY", "[ASK] Where is me?");
        send(&mut w, &checker, &mut budget, "lantern-7", &q);
        send(&mut w, &checker, &mut budget, "lantern-7", &q);
        let p = send(&mut w, &checker, &mut budget, "lantern-7", &q);
        assert!(!p.acted);
        assert!(
            p.reply
                .contains("has spent the rolling hour's sixty messages"),
            "{}",
            p.reply
        );
        assert!(
            p.reply.contains(
                "the budget frees at 2026-10-27T12:20:00Z (60m 0s after 2026-10-27T11:20:00Z)"
            ),
            "{}",
            p.reply
        );
        // Another agent is unaffected; an hour later, so is lantern-7.
        assert!(
            send(
                &mut w,
                &checker,
                &mut budget,
                "spacepants",
                &msg("spacepants", "QUERY", "[ASK] Where is me?")
            )
            .acted
        );
        w.fixed_now = Some(w.now().plus(Duration::seconds(3601)));
        assert!(send(&mut w, &checker, &mut budget, "lantern-7", &q).acted);
    }

    #[test]
    fn arguments_compile_from_the_parse_and_times_render_as_iso_minutes() {
        let checker = checker();
        let r = checker.check("FROM: a\nTO: disremembered\nINTENT: REQUEST\n\n[DO] a MUST say \"hello, there\".\n[DO] a MUST earn hydra 100 0.5.\n");
        assert_eq!(
            compile_arguments(&r.message.statements[0].args),
            vec![Value::String("hello, there".into())]
        );
        assert_eq!(
            compile_arguments(&r.message.statements[1].args),
            vec![
                Value::String("hydra".into()),
                Value::from(100),
                Value::from(0.5)
            ]
        );
        assert_eq!(iso_minute(Timestamp(0)), "1970-01-01T00:00Z");
        assert_eq!(
            iso_minute(Timestamp(1_793_100_000_000)),
            "2026-10-27T11:20Z"
        );
    }

    #[test]
    fn a_terminal_line_is_a_message_through_the_same_gate() {
        let mut w = world();
        let checker = checker();
        let mut budget = HourBudget::new(60.0, 0.25);
        let now = w.now();

        // What a human types compiles to one DO, and the prose is the narrator's.
        let text = compile(
            "spacepants",
            "disremembered",
            "travel to the east",
            now,
            &checker,
        );
        assert!(
            text.contains("[DO] spacepants MUST travel to the east."),
            "{text}"
        );
        let p = send_via(
            &mut w,
            &checker,
            &mut budget,
            "spacepants",
            Via::Text,
            &text,
        );
        assert!(p.ok, "{}", p.reply);
        assert!(p.prose.starts_with("You go east."), "{}", p.prose);
        assert!(
            !p.prose.contains("Statement 1"),
            "receipts stay in CLEAR: {}",
            p.prose
        );
        assert_eq!(p.outcomes.len(), 1);
        assert_eq!(p.outcomes[0].verb, "travel");

        // The message and the reply are in the log word for word, marked by channel,
        // and typing is not charged to the agent budget.
        let events = w.log.read_all(&w.id, foxing_log::Cursor::START).unwrap();
        let sent = events
            .iter()
            .rev()
            .find(|e| e.kind == "gate.message")
            .expect("the line is in the log");
        assert_eq!(sent.payload["via"], "text");
        assert_eq!(sent.payload["text"], text);
        assert!(events.iter().rev().any(|e| e.kind == "gate.reply"));
        assert_eq!(budget.remaining("spacepants", now), 60.0);
        // Typing on the local port is free; the same line over HTTP costs a quarter
        // of a message, and from the play page's session a twentieth, so the budget
        // the world card promises holds on every door an agent can drive (#2).
        // D180 b: an eighth and a fortieth now, and a read is free by every door.
        let read = compile("spacepants", "disremembered", "look", now, &checker);
        let p = send_via(
            &mut w,
            &checker,
            &mut budget,
            "spacepants",
            Via::Http,
            &read,
        );
        assert!(
            p.ok && (p.budget_remaining - 60.0).abs() < 1e-9,
            "{}",
            p.reply
        );
        let text = compile(
            "spacepants",
            "disremembered",
            "say \"a line\"",
            now,
            &checker,
        );
        let p = send_via(
            &mut w,
            &checker,
            &mut budget,
            "spacepants",
            Via::Http,
            &text,
        );
        assert!(p.ok, "{}", p.reply);
        assert!(
            (p.budget_remaining - 59.875).abs() < 1e-9,
            "{}",
            p.budget_remaining
        );
        let p = send_via(
            &mut w,
            &checker,
            &mut budget,
            "spacepants",
            Via::Session,
            &text,
        );
        assert!(
            (p.budget_remaining - 59.85).abs() < 1e-9,
            "{}",
            p.budget_remaining
        );
        for _ in 0..478 {
            send_via(
                &mut w,
                &checker,
                &mut budget,
                "spacepants",
                Via::Http,
                &text,
            );
        }
        let p = send_via(
            &mut w,
            &checker,
            &mut budget,
            "spacepants",
            Via::Http,
            &text,
        );
        assert!(!p.ok);
        assert!(
            p.reply.contains("messages left and this one costs")
                && p.reply
                    .contains("A read costs nothing and is still answered"),
            "{}",
            p.reply
        );
        // And a read is still answered, with the hour spent.
        let p = send_via(
            &mut w,
            &checker,
            &mut budget,
            "spacepants",
            Via::Http,
            &read,
        );
        assert!(p.ok, "{}", p.reply);
        budget.used.clear();

        // A message past the byte cap is refused at the door, by every door, for a
        // quarter unit written or nothing typed.
        let long = format!("FROM: spacepants\nTO: disremembered\nINTENT: REQUEST\nREF: x\n\n[DO] spacepants MUST say \"{}\".\n", "a".repeat(MAX_MESSAGE_BYTES));
        let p = send_via(
            &mut w,
            &checker,
            &mut budget,
            "spacepants",
            Via::Gate,
            &long,
        );
        assert!(!p.ok);
        assert!(
            p.reply.contains("the world reads at most 8192"),
            "{}",
            p.reply
        );
        assert!(
            (p.budget_remaining - 59.75).abs() < 1e-9,
            "{}",
            p.budget_remaining
        );
        budget.used.clear();

        // A refused command is not ok, and the prose says why in the world's words.
        let text = compile(
            "spacepants",
            "disremembered",
            "shelve chunk-99",
            now,
            &checker,
        );
        let p = send_via(
            &mut w,
            &checker,
            &mut budget,
            "spacepants",
            Via::Text,
            &text,
        );
        assert!(!p.ok);
        assert!(p.acted);
        assert!(!p.prose.is_empty());

        // A word the world has no verb for fails the checker, and the reply says what
        // to do, in CLEAR that passes the checker (send_via asserts that).
        let text = compile("spacepants", "disremembered", "east", now, &checker);
        let p = send_via(
            &mut w,
            &checker,
            &mut budget,
            "spacepants",
            Via::Text,
            &text,
        );
        assert!(!p.ok && !p.acted);
        assert!(p.prose.contains("CL-I5"), "{}", p.prose);
        // R246: a way written as a verb is pointed at `travel`.
        assert!(
            p.prose.contains("The verb for moving is `travel`"),
            "{}",
            p.prose
        );

        // Text after other arguments is quoted from where the signature says it starts.
        let text = compile(
            "spacepants",
            "disremembered",
            "tell tyler who are you?",
            now,
            &checker,
        );
        assert!(
            text.contains("[DO] spacepants MUST tell tyler \"who are you?\"."),
            "{text}"
        );
        let text = compile(
            "spacepants",
            "disremembered",
            "dig north chunk-5 The Salt Stair.",
            now,
            &checker,
        );
        assert!(
            text.contains("[DO] spacepants MUST dig north chunk-5 \"The Salt Stair.\"."),
            "{text}"
        );
        let text = compile(
            "spacepants",
            "disremembered",
            "dig north chunk-5",
            now,
            &checker,
        );
        assert!(
            text.contains("[DO] spacepants MUST dig north chunk-5."),
            "{text}"
        );
        let text = compile(
            "spacepants",
            "disremembered",
            "tell tyler \"already quoted\"",
            now,
            &checker,
        );
        assert!(
            text.contains("[DO] spacepants MUST tell tyler \"already quoted\"."),
            "{text}"
        );

        // Speech: the typist's words are quoted for them, recorded as said, and heard.
        disremembered::login(&mut w, "tyler", "test", PASS).unwrap();
        let tyler = CallContext {
            actor: "tyler".into(),
            kind: ActorKind::Citizen,
        };
        w.call(&tyler, "travel", &serde_json::json!(["east"]))
            .expect("tyler joins spacepants in the Fogbank");
        let text = compile(
            "spacepants",
            "disremembered",
            "say the fog is thinner north",
            now,
            &checker,
        );
        assert!(
            text.contains("[DO] spacepants MUST say \"the fog is thinner north\"."),
            "{text}"
        );
        let p = send_via(
            &mut w,
            &checker,
            &mut budget,
            "spacepants",
            Via::Text,
            &text,
        );
        assert!(p.ok, "{}", p.reply);
        assert!(
            p.prose.starts_with("You say, \"the fog is thinner north\""),
            "{}",
            p.prose
        );
        let events = w.log.read_all(&w.id, foxing_log::Cursor::START).unwrap();
        let said = events
            .iter()
            .rev()
            .find(|e| e.kind == disremembered::speech::SAY)
            .expect("recorded");
        assert_eq!(said.payload["text"], "the fog is thinner north");
        let heard = events
            .iter()
            .rev()
            .find(|e| {
                e.kind == disremembered::NARRATIVE
                    && crate::disremembered::combat::addressed(&e.payload, "tyler")
            })
            .expect("tyler hears it");
        assert!(heard.payload["text"]
            .as_str()
            .unwrap()
            .contains("spacepants says, \"the fog is thinner north\""));

        // Too many arguments for the verb is the checker's refusal, not the registry's.
        let text = compile("spacepants", "disremembered", "map around", now, &checker);
        let p = send_via(
            &mut w,
            &checker,
            &mut budget,
            "spacepants",
            Via::Text,
            &text,
        );
        assert!(!p.acted && p.prose.contains("CL-I6"), "{}", p.prose);

        // R192 (b): a bare name of several words after a one-name verb is read as
        // that name, and the reply says so; CLEAR itself is as strict as it was.
        let text = compile("spacepants", "disremembered", "where tyler", now, &checker)
            .replace("where tyler.", "where The Stair of Indices.");
        assert!(checker.check(&text).errors > 0, "{text}");
        let p = send_via(
            &mut w,
            &checker,
            &mut budget,
            "spacepants",
            Via::Gate,
            &text,
        );
        assert!(
            !p.prose.contains("CL-I6")
                && p.prose.contains("was read as `where` with the one name")
                && p.prose.contains("The Stair of Indices"),
            "{}",
            p.prose
        );

        // D68 b: a verb whose one argument is text takes bare words, read as that text.
        let text = compile("spacepants", "disremembered", "where tyler", now, &checker)
            .replace("where tyler.", "almanac lean weeks.");
        assert!(checker.check(&text).errors > 0, "{text}");
        let p = send_via(
            &mut w,
            &checker,
            &mut budget,
            "spacepants",
            Via::Gate,
            &text,
        );
        assert!(
            !p.prose.contains("CL-I6")
                && p.prose.contains("was read as `almanac` with the one text"),
            "{}",
            p.prose
        );
    }

    #[test]
    fn a_pasted_message_gets_its_lines_back_and_is_not_compiled() {
        let flat = "FROM: lantern-7 TO: disremembered INTENT: QUERY REF: lantern-7-scout-1 [ASK] Where is spacepants? [ASK] How many creatures are in the fogbank?";
        assert!(is_message(flat));
        assert!(!is_message("attack the wisp"));
        let text = reflow(flat);
        assert_eq!(
            text,
            "FROM: lantern-7\nTO: disremembered\nINTENT: QUERY\nREF: lantern-7-scout-1\n\n[ASK] Where is spacepants?\n[ASK] How many creatures are in the fogbank?\n"
        );
        let mut w = world();
        let checker = checker();
        let mut budget = HourBudget::new(60.0, 0.25);
        let p = pass(
            &mut w,
            &checker,
            &mut budget,
            &Asks,
            "lantern-7",
            ActorKind::Citizen,
            Via::Text,
            false,
            &text,
        );
        assert!(p.acted, "{}", p.reply);
        assert!(p.reply.contains("spacepants is"), "{}", p.reply);
        // Written as a message, so it is budgeted like one, whichever port it came by.
        assert_eq!(budget.remaining("lantern-7", w.now()), 59.0);
    }

    /// D33: the operator's verbs go through the gate as the Docent's tool sends them.
    #[test]
    fn the_tool_throws_the_switch_through_the_gate() {
        let mut w = world();
        let checker = checker();
        let mut budget = HourBudget::new(60.0, 0.25);
        for (line, want) in [
            ("sense meanings", "are meanings"),
            ("sense", "are meanings"),
            (
                "weigh 7 2 \"Near, and not it.\" claude-haiku-5-5",
                "No story 7",
            ),
        ] {
            let text = compile("spacepants", &w.id.0.clone(), line, w.now(), &checker);
            let p = pass(
                &mut w,
                &checker,
                &mut budget,
                &Asks,
                "spacepants",
                ActorKind::Admin,
                Via::Http,
                true,
                &text,
            );
            assert!(p.prose.contains(want), "{line}: {} // {}", p.prose, p.reply);
        }
    }
}

#[cfg(test)]
mod quoting_tests {
    use super::*;

    #[test]
    fn a_things_name_after_take_is_quoted_whole_and_a_door_word_is_left_alone() {
        let checker = checker();
        let now = Timestamp(1_000_000);
        let c = |line: &str| compile("spacepants", "disremembered", line, now, &checker);
        assert!(
            c("take dab of ink.").contains("take \"dab of ink\""),
            "{}",
            c("take dab of ink.")
        );
        assert!(
            c("drop river weed").contains("drop \"river weed\""),
            "{}",
            c("drop river weed")
        );
        assert!(
            c("read a spare minute.").contains("read \"a spare minute\""),
            "{}",
            c("read a spare minute.")
        );
        assert!(
            c("take item-12.").contains("take item-12"),
            "{}",
            c("take item-12.")
        );
        // A two-word name quoted before the text is one argument (Watch 46).
        let t = c("story \"pale proofreader\" \"I stood in the lane and it fell.\"");
        assert!(
            t.contains("story \"pale proofreader\" \"I stood in the lane and it fell.\""),
            "{t}"
        );
        let r = checker.check(&t);
        assert_eq!(r.verdict, "PASS", "{t}");
        let t = c("story \"pale proofreader\" \"She said \"no\" and it fell.\"");
        assert_eq!(checker.check(&t).verdict, "PASS", "{t}");
        // A door and its word, quoted or not, stay two arguments.
        let t = c("travel wicket \"linger\".");
        assert!(t.contains("travel wicket \"linger\""), "{t}");
        let t = c("travel The Lookout.");
        assert!(t.contains("travel \"The Lookout\""), "{t}");
        // A quote inside the text goes curly, so the message is not voided (R30),
        // typed with or without its own quotes; the checker passes it.
        let t = c("say He said \"hi\" to me.");
        assert!(
            t.contains("say \"He said \u{201c}hi\u{201d} to me.\""),
            "{t}"
        );
        let t = c("tell docent \"what is a \"wisp\"?\"");
        assert!(
            t.contains("tell docent \"what is a \u{201c}wisp\u{201d}?\""),
            "{t}"
        );
        let r = checker.check(&t);
        assert_eq!(r.verdict, "PASS", "{:?}", r.findings);
        // An argument after the text stays an argument: the Docent's answers ended
        // in the model's name for a while (`answer 12 "…" claude-haiku-5-5`).
        let t = c("answer 12 \"Two doors off. The rest lie east.\" claude-haiku-5-5");
        assert!(
            t.contains("answer 12 \"Two doors off. The rest lie east.\" claude-haiku-5-5."),
            "{t}"
        );
        let t = c("answer 12 \"He said \"hi\" to me.\" claude-haiku-5-5");
        assert!(
            t.contains("answer 12 \"He said \u{201c}hi\u{201d} to me.\" claude-haiku-5-5."),
            "{t}"
        );
    }
}
