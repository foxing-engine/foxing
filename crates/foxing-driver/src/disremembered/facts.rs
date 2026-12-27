//! The world's figures, as the code holds them, for every document that quotes one.
//!
//! (David, 12-14: "we have a recurring issue of our various forms of documentation…
//! becoming out of date with the actual ground truth. Can we come up with the system
//! that generates the various documentation on the fly at deploy time with the actual
//! values, and this can be approximate too, so in your case of the lampmoth it can say
//! around 30 and that could be anywhere from 28 to 32.")
//!
//! Every fact here is read from the constant the game itself runs on, so the list
//! cannot disagree with the game. A document holds a fact's KEY (`{{creature.
//! lampmoth.hp}}`) and never its figure; `site/tools/render_facts.py` fills the keys
//! in from `site/facts.json`, which is this list written out, and a test fails the
//! build when that file is not what this module says. A fact the world varies (a
//! creature's hit points, a little either way each time one is made) carries its
//! range, and is said "about 30 (28 to 32)".
//!
//! What is NOT here, by design: a figure that moves while the world runs (a statute
//! the Conclave may change, today's prices, anything sized to the reader's level).
//! A static page cannot be right about those. `/v0/facts` serves them live beside
//! these, and a document points at the verb that says them (`statutes`, `look`).

use serde_json::{json, Value};

/// How far a creature's hit points and worth are varied when one is made
/// (combat::spawn): the same four numbers the spawn uses.
pub const HP_LOW: f64 = 0.95;
pub const HP_HIGH: f64 = 1.05;
pub const XP_LOW: f64 = 0.75;
pub const XP_HIGH: f64 = 1.25;

/// One figure: its key, its value, the range the world varies it over (the value
/// twice when it does not), its unit in words, and the nouns a sentence about it
/// would use (for the check that no document types the figure by hand).
fn fact(key: &str, value: f64, lo: f64, hi: f64, unit: &str, nouns: &[&str]) -> Value {
    let r = |x: f64| (x * 100.0).round() / 100.0;
    json!({"key": key, "value": r(value), "lo": r(lo), "hi": r(hi), "unit": unit, "nouns": nouns})
}

fn flat(key: &str, value: f64, unit: &str, nouns: &[&str]) -> Value {
    fact(key, value, value, value, unit, nouns)
}

/// Every static figure, in a fixed order.
pub fn list() -> Vec<Value> {
    let mut out = vec![
        // The gate.
        flat(
            "gate.messages_an_hour",
            crate::gate::BUDGET_AN_HOUR,
            "messages",
            &["budget", "messages"],
        ),
        // D195 a: what a reply through the gate carries before `more`.
        flat(
            "gate.reply_words",
            crate::gate::REPLY_WORDS as f64,
            "words",
            &["reply", "more"],
        ),
        flat(
            "gate.refusal_cost",
            crate::gate::REFUSAL_COST,
            "of a message",
            &["refusal", "refused"],
        ),
        flat(
            "gate.compiled_line_cost",
            crate::gate::COMPILED_HTTP_COST,
            "of a message",
            &["compiled"],
        ),
        // Presence and the record.
        flat(
            "presence.quiet_minutes",
            crate::world::ABSENCE.0 as f64 / 60_000.0,
            "minutes",
            &["disremember", "quiet", "gone"],
        ),
        flat(
            "census.every_minutes",
            super::board::CENSUS_EVERY_MS as f64 / 60_000.0,
            "minutes",
            &["census", "counts itself"],
        ),
        // Stories and words.
        flat(
            "story.least_words",
            super::exchange::MIN_WORDS as f64,
            "different words",
            &["story", "telling"],
        ),
        flat(
            "story.hour_minutes",
            super::exchange::STORY_COOLDOWN_MS as f64 / 60_000.0,
            "minutes",
            &["hour with", "meter"],
        ),
        flat(
            "flyting.most_characters",
            super::bard::LINE_MAX as f64,
            "characters",
            &["flyting"],
        ),
        flat(
            "flyting.answer_minutes",
            super::bard::CHALLENGE_MS as f64 / 60_000.0,
            "minutes",
            &["flyting", "challenge"],
        ),
        flat(
            "trade.offer_minutes",
            super::craft::OFFER_MS as f64 / 60_000.0,
            "minutes",
            &["trade", "offer"],
        ),
        // A new name.
        flat(
            "leave.ends_at_level",
            super::combat::LEAVE_ENDS_AT,
            "level",
            &["leave", "new name", "first hour"],
        ),
        // What two names do.
        flat(
            "pairs.hold_minutes",
            super::pairs::KEY_HOLD_MINUTES as f64,
            "minutes",
            &["key", "rope"],
        ),
        flat(
            "twofold.window_minutes",
            super::company::BLADE_MS as f64 / 60_000.0,
            "minutes",
            &["twofold"],
        ),
        flat(
            "pairs.bell_pays",
            super::pairs::BELL_PAY,
            "XP before your level sizes it",
            &["bell"],
        ),
        flat(
            "pairs.echo_pays",
            super::pairs::ECHO_PAY,
            "XP before your level sizes it",
            &["echo"],
        ),
        flat(
            "pairs.gate_pays",
            super::pairs::GATE_PAY,
            "XP before your level sizes it",
            &["gate pays"],
        ),
        // A body.
        flat(
            "body.hit_points",
            super::MAX_HP,
            "hit points",
            &["hit points are", "You have"],
        ),
        flat(
            "body.levels_a_point",
            super::combat::HP_LEVELS_A_POINT,
            "levels",
            &["one more for every"],
        ),
        flat(
            "body.mend_whole_minutes",
            super::combat::MEND_WHOLE_S / 60.0,
            "minutes",
            &["whole from nothing", "mend"],
        ),
        flat(
            "body.watchfire_pace",
            super::combat::WATCHFIRE_PACE,
            "times as fast",
            &["Watch-fire"],
        ),
        // A fall.
        flat(
            "fall.most_share",
            super::combat::DEATH_SHARE_MAX,
            "of what you hold",
            &["fall takes"],
        ),
        flat(
            "fall.scale_level",
            super::combat::DEATH_SCALE,
            "level",
            &["a quarter at"],
        ),
        flat(
            "fall.hours_counted",
            super::death::NIGHT_MS as f64 / 3_600_000.0,
            "hours",
            &["every fall within", "falls of the same"],
        ),
        flat(
            "fall.least_share_of_the_first",
            super::combat::FALL_FLOOR,
            "of the first",
            &["no fall less than"],
        ),
        flat(
            "shaken.minutes_a_fall",
            super::combat::SHAKEN_PER_FALL_MS as f64 / 60_000.0,
            "minutes",
            &["shaken", "steadying"],
        ),
        flat(
            "shaken.most_minutes",
            super::combat::SHAKEN_MAX_MS as f64 / 60_000.0,
            "minutes",
            &["shaken"],
        ),
        // What hunts.
        fact(
            "hunter.first_blow_seconds",
            (super::combat::ARRIVAL_GRACE_S
                + (super::combat::AMBUSH_SECONDS_LOW + super::combat::AMBUSH_SECONDS_HIGH) / 2)
                as f64,
            (super::combat::ARRIVAL_GRACE_S + super::combat::AMBUSH_SECONDS_LOW) as f64,
            (super::combat::ARRIVAL_GRACE_S + super::combat::AMBUSH_SECONDS_HIGH) as f64,
            "seconds",
            &["first blow", "finds you"],
        ),
        flat(
            "kill.most_over_level",
            super::combat::KILL_PAY_OVER_LEVEL,
            "XP over your level",
            &["level plus"],
        ),
        // What a creature becomes.
        flat(
            "creature.named_at",
            super::mind::TIERS[0].1,
            "XP held",
            &["takes a name", "fed to"],
        ),
        flat(
            "creature.called_at",
            super::mind::TIERS[1].1,
            "XP held",
            &["calling"],
        ),
        flat(
            "tale.kept_days",
            super::tales::TALE_LIFE_MS as f64 / 86_400_000.0,
            "days",
            &["kept", "holds this one"],
        ),
        // A story's pay and a slip's.
        flat(
            "story.xp_a_word",
            super::exchange::XP_PER_WORD,
            "XP a different word",
            &["a different word", "different* word"],
        ),
        flat(
            "story.most_words_paid",
            super::exchange::MAX_WORDS_PAID as f64,
            "words",
            &["different word"],
        ),
        flat(
            "slip.pays",
            super::slips::SLIP_XP,
            "XP before your level sizes it",
            &["slip", "right answer"],
        ),
        flat(
            "slip.round_pays",
            super::slips::ROUND_XP,
            "XP before your level sizes it",
            &["all twelve", "Round"],
        ),
        flat(
            "telling.most_words",
            super::reading::MOST_WORDS as f64,
            "words",
            &["counted at most"],
        ),
        // The Wistful Trail's bog.
        flat(
            "bog.seconds",
            super::trail::BOG_SECONDS as f64,
            "seconds",
            &["bog", "tussock"],
        ),
        flat(
            "bog.share_of_hit_points",
            super::trail::BOG_SHARE,
            "of your hit points",
            &["bog"],
        ),
        // The shop's jar.
        flat("jar.most_a_day", super::shop::JAR_TAKE, "XP", &["jar"]),
        // Tricks.
        flat(
            "trick.venom.bites",
            super::stacks::VENOM_TICKS as f64,
            "bites",
            &["venom", "bite"],
        ),
        flat(
            "trick.venom.each",
            super::stacks::VENOM_DAMAGE,
            "hit points",
            &["venom", "bite"],
        ),
        flat(
            "trick.venom.seconds_apart",
            super::stacks::VENOM_EVERY_S as f64,
            "seconds",
            &["venom", "bite"],
        ),
        flat(
            "trick.usher.one_hit_in",
            super::stacks::ONE_IN as f64,
            "hits",
            &["usher"],
        ),
        flat(
            "trick.shusher.one_hit_in",
            super::stacks::SHUSHER_ONE_IN as f64,
            "hits",
            &["shusher"],
        ),
        flat(
            "trick.venom.total",
            super::stacks::VENOM_TICKS as f64 * super::stacks::VENOM_DAMAGE,
            "hit points",
            &["venom"],
        ),
        // The Reading Rooms.
        flat(
            "telling.words_a_point",
            super::reading::WORDS_A_POINT,
            "new words",
            &["telling"],
        ),
        flat(
            "telling.least_weight",
            super::reading::VIVIDITY_FLOOR,
            "times",
            &["telling", "vividity"],
        ),
        flat(
            "telling.most_weight",
            super::reading::VIVIDITY_FLOOR + super::reading::VIVIDITY_SPAN,
            "times",
            &["telling", "vividity"],
        ),
        flat(
            "telling.most_over_least",
            (super::reading::VIVIDITY_FLOOR + super::reading::VIVIDITY_SPAN)
                / super::reading::VIVIDITY_FLOOR,
            "times",
            &["walkover"],
        ),
        flat(
            "blade.share_in_reading_rooms",
            super::reading::BLADE_SHARE,
            "of a blow",
            &["blade", "Reading Rooms"],
        ),
    ];
    // Every kind of creature: what one holds when made, what a blow of its takes, what
    // felling one that holds nothing is worth before the reader's level sizes it.
    for d in super::combat::CREATURES {
        let k = d.key.replace(' ', "_");
        out.push(fact(
            &format!("creature.{k}.hp"),
            d.hp,
            (d.hp * HP_LOW).floor(),
            (d.hp * HP_HIGH).ceil(),
            "hit points",
            &[d.name],
        ));
        out.push(fact(
            &format!("creature.{k}.hits"),
            d.attack + 1.0,
            d.attack,
            d.attack + 2.0,
            "a blow",
            &[d.name],
        ));
        out.push(fact(
            &format!("creature.{k}.worth"),
            d.xp,
            (d.xp * XP_LOW).floor(),
            (d.xp * XP_HIGH).ceil(),
            "XP",
            &[d.name],
        ));
    }
    out
}

/// The list as the file `site/facts.json` holds it: one fact a line, so a change to
/// one figure is one line in a diff.
pub fn file() -> String {
    let rows: Vec<String> = list().iter().map(|f| format!("  {f}")).collect();
    format!("{{\n\"facts\": [\n{}\n]\n}}\n", rows.join(",\n"))
}

/// A whole number in words, as a sentence would say it ("sixty"); a figure otherwise.
fn words(x: f64) -> String {
    const SMALL: &[&str] = &[
        "no",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    const TENS: &[&str] = &[
        "", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
    ];
    if x.fract() != 0.0 || !(0.0..=100.0).contains(&x) {
        return num(x);
    }
    let n = x as usize;
    match n {
        0..=19 => SMALL[n].to_string(),
        100 => "a hundred".to_string(),
        _ if n % 10 == 0 => TENS[n / 10].to_string(),
        _ => format!("{}-{}", TENS[n / 10], SMALL[n % 10]),
    }
}

/// A share in words ("a quarter"); a figure otherwise.
fn fraction(x: f64) -> String {
    for (v, said) in [
        (0.5, "half"),
        (0.25, "a quarter"),
        (0.2, "a fifth"),
        (0.1, "a tenth"),
        (0.75, "three quarters"),
        (1.0 / 3.0, "a third"),
        (0.05, "a twentieth"),
    ] {
        if (x - v).abs() < 1e-6 {
            return said.to_string();
        }
    }
    num(x)
}

fn num(x: f64) -> String {
    if x.fract() == 0.0 {
        format!("{x:.0}")
    } else {
        format!("{x}")
    }
}

/// One fact said in one form: the same forms `site/tools/render_facts.py` gives a
/// document (none: "30", or "about 30 (28 to 32)" where the world varies it; `n`,
/// `about`, `range`, `words`, `fraction`).
pub fn say(key: &str, form: Option<&str>) -> Option<String> {
    static LIST: std::sync::OnceLock<Vec<Value>> = std::sync::OnceLock::new();
    let f = LIST.get_or_init(list).iter().find(|f| f["key"] == key)?;
    let (v, lo, hi) = (f["value"].as_f64()?, f["lo"].as_f64()?, f["hi"].as_f64()?);
    Some(match form {
        Some("n") => num(v),
        Some("about") => format!("about {}", num(v)),
        Some("range") => format!("{} to {}", num(lo), num(hi)),
        Some("words") => words(v),
        Some("fraction") => fraction(v),
        None if hi > lo => format!("about {} ({} to {})", num(v), num(lo), num(hi)),
        None => num(v),
        Some(_) => return None,
    })
}

/// A line of the world's own, with its facts filled in: `[[creature.lampmoth.hp]]`,
/// `[[gate.messages_an_hour|words]]`. (Square brackets, because a doubled brace in a
/// Rust format string is a brace.) Every line the world says passes through here on
/// its way out, and every command's description when it is registered, so a sentence
/// in the code holds a fact's key and never its figure. A key the list does not have
/// is left as written, and a test fails on it.
pub fn fill(text: &str) -> std::borrow::Cow<'_, str> {
    if !text.contains("[[") {
        return std::borrow::Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find("[[") {
        out.push_str(&rest[..i]);
        let after = &rest[i + 2..];
        let Some(j) = after.find("]]") else {
            out.push_str(&rest[i..]);
            rest = "";
            break;
        };
        let inner = &after[..j];
        let (key, form) = match inner.split_once('|') {
            Some((k, f)) => (k.trim(), Some(f.trim())),
            None => (inner.trim(), None),
        };
        match say(key, form) {
            Some(said) => out.push_str(&said),
            None => {
                out.push_str("[[");
                out.push_str(inner);
                out.push_str("]]");
            }
        }
        rest = &after[j + 2..];
    }
    out.push_str(rest);
    std::borrow::Cow::Owned(out)
}

/// The same over every string in a JSON value (a reply's result, which the page's
/// card reads its line and its reason from; the tools an agent is listed).
pub fn fill_json(v: &mut Value) {
    match v {
        Value::String(s) => {
            if let std::borrow::Cow::Owned(t) = fill(s) {
                *s = t;
            }
        }
        Value::Array(a) => a.iter_mut().for_each(fill_json),
        Value::Object(o) => o.values_mut().for_each(fill_json),
        _ => {}
    }
}

/// `/v0/facts`: the static list, and the figures that move while the world runs, read
/// now. A static page never quotes the second kind.
pub fn to_json(world: &crate::world::World) -> Value {
    json!({
        "world": world.id.0,
        "facts": list(),
        "live": [
            {"key": "statute.kill_cap", "value": super::conclave::statute(world, "kill_cap"), "unit": "kills an hour paid in full", "said_by": "statutes"},
            {"key": "economy.price", "value": super::economy::rate(world, "price"), "unit": "times, on what a making asks", "said_by": "recipes"},
            {"key": "economy.worth", "value": super::economy::rate(world, "worth"), "unit": "times, on what a creature is worth", "said_by": "look"},
        ],
        "note": "facts are read from the constants the world runs on; a fact with lo below hi is varied a little each time, and is said as about value (lo to hi). live figures move while the world runs and are not in any static page.",
    })
}

#[cfg(test)]
mod tests {
    /// The committed file is what this module says. If this fails, a figure changed:
    /// run `cargo run -p foxing-driver -- facts > site/facts.json` and then
    /// `python3 site/tools/render_facts.py`, and commit both.
    #[test]
    fn the_facts_file_is_current() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../site/facts.json");
        let have = std::fs::read_to_string(path).unwrap_or_default();
        assert!(
            have == super::file(),
            "site/facts.json is stale: regenerate it (see this test's comment) and re-render the documents"
        );
    }

    #[test]
    fn a_line_is_filled_in_from_the_list() {
        assert_eq!(super::fill("no keys here"), "no keys here");
        assert_eq!(
            super::fill(
                "a lampmoth holds [[creature.lampmoth.hp]], [[creature.lampmoth.hp|n]] for short"
            ),
            "a lampmoth holds about 30 (28 to 32), 30 for short"
        );
        assert_eq!(
            super::fill("the hour's [[gate.messages_an_hour|words]]"),
            "the hour's sixty"
        );
        assert_eq!(
            super::fill("costs [[gate.refusal_cost|fraction]]"),
            "costs a quarter"
        );
        // A key the list does not have is left as written, to be seen.
        assert_eq!(
            super::fill("[[no.such.fact]] and [[open"),
            "[[no.such.fact]] and [[open"
        );
    }

    #[test]
    fn every_key_is_said_once() {
        let mut keys: Vec<String> = super::list()
            .iter()
            .map(|f| f["key"].as_str().unwrap().to_string())
            .collect();
        let n = keys.len();
        keys.sort();
        keys.dedup();
        assert_eq!(n, keys.len());
    }
}
