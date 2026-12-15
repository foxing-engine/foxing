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
