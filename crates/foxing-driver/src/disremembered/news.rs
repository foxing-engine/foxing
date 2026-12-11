//! `news` (R81): the world's own gossip in the Docent's voice, so a returning name
//! can tell the world lived while they were away: the last division's decisions,
//! who fell, who was named, what was dug, Morphos sighted, what happened on its own.

use super::{plain_str, ROOM};
use crate::world::World;
use foxing_registry::{ActorKind, Args, CommandError, CommandSpec, Outcome};
use serde_json::json;

/// How far back the news reaches.
const DAY_MS: i64 = 24 * 60 * 60 * 1000;
/// How many events are read back for it.
const WINDOW: usize = 6000;
/// At most this many lines of each kind.
const EACH: usize = 3;

fn ago(world: &World, at: i64) -> String {
    super::combat::human((world.now().0 - at).max(0))
}

/// The gossip, as lines; empty when nothing happened.
pub fn lines(world: &World) -> Vec<String> {
    let since = world.now().0 - DAY_MS;
    let events: Vec<_> = world
        .recent_events(WINDOW)
        .into_iter()
        .filter(|e| e.at.0 >= since)
        .collect();
    let latest = |kind: &str| -> Vec<&foxing_log::Event> {
        let mut v: Vec<&foxing_log::Event> = events
            .iter()
            .map(|e| &**e)
            .filter(|e| e.kind == kind)
            .collect();
        v.reverse();
        v.truncate(EACH);
        v
    };
    let mut out: Vec<String> = Vec::new();
    // The division's decisions.
    let decided: Vec<String> = latest(super::conclave::DECIDED)
        .into_iter()
        .filter(|e| e.payload["ticket"].is_number())
        .map(|e| {
            format!(
                "the {} had it on ticket {}, {}'s (\"{}\"), {} ago",
                if e.payload["granted"] == true {
                    "Ayes"
                } else {
                    "Noes"
                },
                e.payload["ticket"],
                e.payload["by"].as_str().unwrap_or("someone"),
                super::exchange::gist(e.payload["text"].as_str().unwrap_or("")),
                ago(world, e.at.0)
            )
        })
        .collect();
    if !decided.is_empty() {
        out.push(format!("The Conclave: {}.", decided.join("; ")));
    }
    if let Some(l) = super::conclave::table_said(world, None) {
        out.push(l);
    }
    // Who fell. (Watch 73, a phone: the Fogbank's slip asks which name fell last and
    // points here, "if it lists none, no one has fallen"; `news` listed none, "no
    // one" was refused, and `deeds` had a fall 39 minutes old. The news read the
    // last six thousand events, which four names at play fill in half an hour; the
    // slip reads the day. The falls are now read from the day, as the slip's are.)
    let day_falls = super::lately::events(world, super::combat::DIED);
    let fell: Vec<String> = day_falls
        .iter()
        .rev()
        .filter(|e| e.at.0 >= since)
        .take(EACH)
        .map(|e| {
            format!(
                "{} fell in {}, {} ago",
                e.payload["citizen"].as_str().unwrap_or("someone"),
                e.payload["room_name"].as_str().unwrap_or("the dark"),
                ago(world, e.at.0)
            )
        })
        .collect();
    if !fell.is_empty() {
        // (Watch 75: "news lists 3 falls, deeds lists 5, and news does not say
        // it is capped".)
        out.push(format!(
            "Fallen{}: {}.",
            if fell.len() == EACH {
                " (the newest three; `deeds` has five)"
            } else {
                ""
            },
            fell.join("; ")
        ));
    }
    // C4: what two names did together, and what waits for a second.
    let pairs = super::pairs::deeds(world, EACH);
    if !pairs.is_empty() {
        out.push(format!("Done by two: {}.", pairs.join("; ")));
    }
    if let Some(half) = super::pairs::echo_line(world) {
        out.push(format!(
            "Waiting for a second voice, at the Wishing Well: {half}"
        ));
    }
    // Who was named (a creature fed to its name), and born.
    let named: Vec<String> = latest(super::mind::TIER)
        .into_iter()
        .filter(|e| {
            e.payload["from"].as_u64().unwrap_or(0) == 0
                && e.payload["to"].as_u64().unwrap_or(0) >= 1
        })
        .filter_map(|e| {
            Some(format!(
                "{} the {}, {} ago",
                e.payload["name"].as_str()?,
                e.payload["kind"].as_str().unwrap_or("creature"),
                ago(world, e.at.0)
            ))
        })
        .collect();
    if !named.is_empty() {
        out.push(format!("Named: {}.", named.join("; ")));
    }
    let born: Vec<String> = latest(super::kindle::BORN)
        .into_iter()
        .map(|e| {
            format!(
                "a {} in {}, {} ago",
                e.payload["kind"].as_str().unwrap_or("creature"),
                e.payload["room_name"].as_str().unwrap_or("?"),
                ago(world, e.at.0)
            )
        })
        .collect();
    if !born.is_empty() {
        out.push(format!("Born: {}.", born.join("; ")));
    }
    // What was dug.
    let dug: Vec<String> = latest(super::building::DUG)
        .into_iter()
        .map(|e| {
            format!(
                "{} by {}, {} ago",
                // By the name it has now (Watch 38: "An Unnamed Digging" an hour
                // after it was named).
                e.payload["room"]
                    .as_u64()
                    .and_then(|r| plain_str(world, foxing_store::EntityId(r), ROOM, "name"))
                    .or(e.payload["name"].as_str())
                    .unwrap_or("a room"),
                e.payload["by"].as_str().unwrap_or("someone"),
                ago(world, e.at.0)
            )
        })
        .collect();
    if !dug.is_empty() {
        out.push(format!("Dug: {}.", dug.join("; ")));
    }
    // Morphos.
    if let Some(e) = latest(super::morphos::CAME).first() {
        let here = super::morphos::present(world)
            .and_then(|r| plain_str(world, r, ROOM, "name"))
            .map(|n| format!(", and stands in {n} now"))
            .unwrap_or_default();
        out.push(format!(
            "The traveler was seen in {}, {} ago{here}.",
            e.payload["room_name"].as_str().unwrap_or("?"),
            ago(world, e.at.0)
        ));
    }
    // The travelers (12-07): who is in from the road, and where; or who was, lately.
    if let Some(now) = super::travelers::whereabouts(world) {
        out.push(format!(
            "In from the road: {now} (`look` there says what it does)."
        ));
    } else if let Some(e) = latest(super::travelers::CAME).first() {
        out.push(format!(
            "{} came through {}, {} ago, and has gone on.",
            {
                let n = e.payload["name"].as_str().unwrap_or("A traveler");
                let mut c = n.to_string();
                if let Some(f) = c.get(..1) {
                    c = format!("{}{}", f.to_uppercase(), &c[1..]);
                }
                c
            },
            e.payload["room_name"].as_str().unwrap_or("?"),
            ago(world, e.at.0)
        ));
    }
    // Happenings.
    let happened: Vec<String> = latest(super::life::HAPPENED)
        .into_iter()
        .map(|e| {
            let what = match e.payload["kind"].as_str().unwrap_or("") {
                "picnic" => "the picnic set another place",
                "well" => "the well handed something back",
                "fog" => "the fog gave up more shapes",
                "sighs" => "the meadow nearly said a name",
                "bell" => "a bell was found",
                "festival" => "the day's thing was left at the door",
                // (R320: these four came out as their keys, "season in Lantern Row",
                // "midden in the Midden", "signpost in the Stile".)
                "season" => "the season showed itself",
                "midden" => "the heap gave something up",
                "signpost" => "the signpost grew an arm",
                "windfall" => "an hour ripened and fell",
                _ => "something stirred",
            };
            format!(
                "{what} in {}, {} ago",
                e.payload["room_name"].as_str().unwrap_or("?"),
                ago(world, e.at.0)
            )
        })
        .collect();
    // X14: the light's last turn.
    if let Some(l) = super::daynight::news_said(world) {
        out.push(l);
    }
    if !happened.is_empty() {
        out.push(format!("On its own: {}.", happened.join("; ")));
    }
    // X6: what the Court of Lethe decided.
    let ruled: Vec<String> = latest(super::court::RULED)
        .into_iter()
        .map(|e| {
            format!(
                "case {}, {} against {}, {}, {} ago",
                e.payload["case"],
                e.payload["by"].as_str().unwrap_or("a name"),
                e.payload["against"].as_str().unwrap_or("another"),
                e.payload["verdict"].as_str().unwrap_or("decided"),
                ago(world, e.at.0)
            )
        })
        .collect();
    if !ruled.is_empty() {
        out.push(format!(
            "The Court of Lethe decided (`docket <n>` reads one): {}.",
            ruled.join("; ")
        ));
    }
    // X18: who is old, and who has gone.
    let old: Vec<String> = latest(super::age::OLD)
        .into_iter()
        .filter(|e| {
            e.payload["goes_at"]
                .as_i64()
                .is_some_and(|t| t > world.now().0)
        })
        .map(|e| {
            format!(
                "{} the {} in {}, who goes in {}",
                e.payload["name"].as_str().unwrap_or("one"),
                e.payload["kind"].as_str().unwrap_or("creature"),
                e.payload["room_name"].as_str().unwrap_or("?"),
                super::combat::human(e.payload["goes_at"].as_i64().unwrap_or(0) - world.now().0)
            )
        })
        .collect();
    if !old.is_empty() {
        out.push(format!("Old, and saying so: {}.", old.join("; ")));
    }
    let passed: Vec<String> = latest(super::age::PASSED)
        .into_iter()
        .map(|e| {
            let heir = match (
                e.payload["heir"].as_str(),
                e.payload["heir_kept_name"].as_bool(),
            ) {
                (Some(_), Some(true)) => "; a younger one has its name".to_string(),
                (Some(h), _) => format!("; its heir is {h}"),
                _ => String::new(),
            };
            format!(
                "{} the {}, niche {}, {} ago{heir}",
                e.payload["name"].as_str().unwrap_or("one"),
                e.payload["kind"].as_str().unwrap_or("creature"),
                e.payload["niche"],
                ago(world, e.at.0)
            )
        })
        .collect();
    if !passed.is_empty() {
        out.push(format!(
            "Gone to the Ossuary (`read niche` there): {}.",
            passed.join("; ")
        ));
    }
    // X16: stories on the move, and stories gone.
    let passed: Vec<String> = latest(super::tales::PASSED)
        .into_iter()
        .map(|e| {
            // Whose it was said to be and how it begins, so a teller knows their own.
            let which = match (e.payload["said"].as_str(), e.payload["first"].as_str()) {
                (Some(said), Some(first)) => format!("{said}, \"{first}…\""),
                _ => "one".to_string(),
            };
            format!(
                "{} told {} {which} in {}, {} ago",
                e.payload["from"].as_str().unwrap_or("a creature"),
                e.payload["to"].as_str().unwrap_or("another"),
                e.payload["room_name"].as_str().unwrap_or("?"),
                ago(world, e.at.0)
            )
        })
        .collect();
    if !passed.is_empty() {
        out.push(format!(
            "Stories passed on (`tales` in the room says the words): {}.",
            passed.join("; ")
        ));
    }
    let lost: Vec<String> = latest(super::tales::LOST)
        .into_iter()
        .map(|e| {
            format!(
                "\"{}…\", last held by {}, {} ago",
                e.payload["first"].as_str().unwrap_or(""),
                e.payload["held_by"].as_str().unwrap_or("a creature"),
                ago(world, e.at.0)
            )
        })
        .collect();
    if !lost.is_empty() {
        out.push(format!(
            "Disremembered, the last copy let go: {}.",
            lost.join("; ")
        ));
    }
    out
}

pub fn register(world: &mut World) {
    world.register(
        CommandSpec::new(
            "disremembered.news",
            "The world's own news of the last day, in the Docent's voice: what the Conclave decided, who fell, who was named, what was born and dug, the traveler, what happened on its own. A read.",
        )
        .allowed(&[ActorKind::Citizen, ActorKind::Admin]),
        Box::new(|w: &mut World, _ctx, _args: &Args| -> Result<Outcome, CommandError> {
            let lines = lines(w);
            let text = if lines.is_empty() {
                "The Docent turns a page: \"Nothing to tell. The world has been quiet a day, which it is not often.\"".to_string()
            } else {
                format!("The Docent, without looking up: \"{}\"", lines.join(" "))
            };
            Ok(Outcome::new(text, json!({"lines": lines})))
        }),
    );
}
