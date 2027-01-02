//! What is yours in the world, and what the named creatures want: two reads for a
//! person at a keyboard, who otherwise learns both by walking.
//!
//! `wants`: every named creature, where it stands, what it wants (a story, a word to
//! carry) and the way there over the rooms you remember. The errand system is the
//! world's quest board; this is the board.
//!
//! `mine`: your footprint (rooms dug, creatures kept, things made or named, lines in
//! books), each with what keeps it alive, and what happened to any of it since you
//! were last here: who visited your room, who wrote in your book, what became of a
//! creature you keep. The reason to come back, said plainly.

use super::craft::{self, ITEM};
use super::{internal, me, mind, plain_str, rooms, Curves, CREATURE, ROOM};
use crate::world::World;
use foxing_registry::{ActorKind, Args, CommandError, CommandSpec, Outcome, ParamType};
use foxing_store::EntityId;
use serde_json::{json, Value};

/// How many digest lines `mine` says at most; the rest are counted.
const DIGEST_LINES: usize = 12;

fn room_name(world: &World, room: Option<EntityId>) -> String {
    room.and_then(|r| plain_str(world, r, ROOM, "name"))
        .unwrap_or("nowhere")
        .to_string()
}

/// The first door on a way that asks more level than this name holds: what it asks,
/// and the room behind it.
pub fn door_on_way(
    world: &World,
    window: EntityId,
    here: EntityId,
    path: &[String],
) -> Option<(f64, String)> {
    let level = super::memory::level(world, window);
    let mut at = here;
    for step in path {
        let to = *super::rooms::exits_of(world, at).get(step)?;
        if let Some(need) = super::rooms::gate_of(world, to).filter(|n| *n > level) {
            return Some((
                need,
                plain_str(world, to, ROOM, "name")
                    .unwrap_or("a room")
                    .to_string(),
            ));
        }
        at = to;
    }
    None
}

fn way_said(
    world: &World,
    citizen: EntityId,
    here: EntityId,
    to: Option<EntityId>,
    hl: f64,
) -> (Option<Vec<String>>, String) {
    let Some(to) = to else {
        return (None, String::new());
    };
    match super::atlas::way(world, citizen, here, to, hl) {
        Some(p) if p.is_empty() => (Some(p), " (here)".to_string()),
        Some(p) => {
            let said = format!(
                " ({} step{}: {})",
                p.len(),
                if p.len() == 1 { "" } else { "s" },
                p.join(", ")
            );
            (Some(p), said)
        }
        // The world's own rooms are signed: a want in one you have not walked still
        // gets a way, as `where` gives one (the first errand a newcomer sees was the
        // one without a route).
        // R104: a dug room off the Mudroom is signed too: the way to the Mudroom by
        // the signs, then its door (the Mudroom's exits are on its wall).
        // Watch 31: `wants` gave the whole Vellum Way ("vellum, onward x9") to a name
        // that had never walked it. A room on no sign has no way by the signs.
        None => match if super::plain_bool(world, to, super::ROOM, "hidden") && to != here {
            None
        } else if world.store.entity(to).is_some_and(|e| e.owner.is_none()) {
            super::atlas::way_seeded(world, here, to)
        } else {
            super::rooms::room_by_key(world, super::rooms::MUDROOM).and_then(|mud| {
                let door = super::rooms::exits_of(world, mud)
                    .into_iter()
                    .find(|(_, t)| *t == to)
                    .map(|(d, _)| d)?;
                let mut p = if mud == here {
                    Vec::new()
                } else {
                    super::atlas::way_seeded(world, here, mud)?
                };
                p.push(door);
                Some(p)
            })
        } {
            Some(p) if !p.is_empty() => {
                let said = format!(
                    " ({} step{}, by the signs: {})",
                    p.len(),
                    if p.len() == 1 { "" } else { "s" },
                    p.join(", ")
                );
                (Some(p), said)
            }
            _ => (None, " (no way you remember)".to_string()),
        },
    }
}

/// The named creatures and their wants, as `wants` lists them.
pub fn wants(world: &World, actor: &str, hl: f64) -> Result<Value, CommandError> {
    let f = super::find_citizen(world, actor).ok_or_else(|| {
        CommandError::precondition(format!("{actor} has not arrived; log in first."))
    })?;
    let here = rooms::room_of(world, f.citizen).ok_or_else(|| internal("citizen has no room"))?;
    let mut rows: Vec<Value> = Vec::new();
    let mut lines: Vec<String> = Vec::new();
    let scarcity = mind::scarcity(world);
    for e in world.store.of_kind("creature") {
        let Some(name) = mind::name(world, e.id) else {
            continue;
        };
        let kind = plain_str(world, e.id, CREATURE, "name")
            .unwrap_or("?")
            .to_string();
        let room = e.parent;
        let (way, way_said) = way_said(world, f.citizen, here, room, hl);
        // Watch 56: "tap to walk there, 8 steps" stopped at the Mezzanine's door, which
        // asks level 50, and the list had not said a door stood on the way.
        let door = way
            .as_deref()
            .and_then(|p| door_on_way(world, f.window, here, p));
        let way_said = match door.clone() {
            Some((need, name)) => way_said.replacen(
                ')',
                &format!("; past {name}'s door, which is for level {need:.0} or so)"),
                1,
            ),
            None => way_said,
        };
        // (A room on no sign is not named to one who has no way to it: `wants` put
        // Tacit "in the Flyleaf" for a name that had never heard of the Flyleaf.)
        let unsigned = room
            .is_some_and(|r| r != here && super::plain_bool(world, r, ROOM, "hidden"))
            && way.is_none();
        let where_ = if unsigned {
            "a room no sign points to".to_string()
        } else {
            room_name(world, room)
        };
        let way_said = if unsigned { String::new() } else { way_said };
        // Watch 57: `wants` twice had a creature where it had been: the named go out
        // on business a door or two and come back a room at a time. One met away from
        // its room is said to be, with where it lives.
        let abroad = super::life::home_of(world, e.id)
            .filter(|h| Some(*h) != room && world.store.entity(*h).is_some())
            .filter(|h| !super::plain_bool(world, *h, ROOM, "hidden"))
            .map(|h| room_name(world, Some(h)));
        let abroad = abroad.filter(|_| !unsigned);
        let where_said = match &abroad {
            Some(home) => format!(
                "{where_} just now, out on business (it lives in {home} and goes back a room at a time)"
            ),
            None => where_.clone(),
        };
        let errand = super::errand::of(world, e.id);
        let story = errand.as_ref().and_then(|x| x.story.clone());
        let word = errand.as_ref().and_then(|x| x.word.clone());
        let word_to = errand.as_ref().and_then(|x| x.word_to.clone());
        let knows_you = mind::regard(world, e.id, actor).is_some_and(|r| {
            !r.contains("does not know you") && !r.contains("holds nothing of yours now")
        });
        let mut want_said: Vec<String> = Vec::new();
        // (Watch 47: "pays double again in 53m" of a creature that then paid double:
        // after a first story weighed free, the next is heard though the hour stands.)
        let told = story.is_some()
            && super::exchange::told_this_hour(world, actor, e.id)
            && !super::meaning::free_follow_up(world, actor, e.id);
        // A want that turned since this session began is said to have: a visitor
        // drafted to the first prompt and arrived to a moved target.
        let session_at =
            super::plain_num(world, f.citizen, super::CITIZEN, "session_at").map(|t| t as i64);
        let turned = errand
            .as_ref()
            .zip(session_at)
            .filter(|(x, at)| x.story_at > *at && x.story.is_some())
            .map(|(x, _)| {
                format!(
                    " (a new want: the last one was met or passed {} ago)",
                    super::combat::human(world.now().0 - x.story_at)
                )
            })
            .unwrap_or_default();
        // D99 a (David, 12-06): and what that means for a story already on its way.
        let turned_plain = turned.clone();
        let turned = match super::errand::still_counts(world, e.id) {
            Some((was, m)) if story.as_deref() != Some(was.as_str()) => format!(
                "{}(its want before this one, a story about {was}, is still taken for {m} more minute{})",
                if turned.is_empty() { " ".to_string() } else { format!("{turned} ") },
                if m == 1 { "" } else { "s" }
            ),
            _ => turned,
        };
        // (Watch 64: full for the hour is said whoever asks, the teller that has told
        // it this hour too: it was said only to one that had not.)
        let full = super::exchange::heard_from_this_hour(world, e.id, actor)
            >= super::exchange::STORIES_AN_HOUR;
        // D132 a (David, 12-09): one meter. What the wanted story would be paid to
        // this teller now, and until when, in the words the room, the card and
        // `waiting` use; the three sentences that stood here said it three ways.
        let meter = super::exchange::meter(world, actor, e.id);
        let _ = (told, full);
        if let Some(s) = &story {
            use super::exchange::Meter;
            // The want that turned is said, to a name inside its hour, only while a
            // story about it still counts (Watch 61: three parentheses to a row).
            let still = match super::errand::still_counts(world, e.id) {
                Some((was, m)) if s != &was => format!(
                    " (one about {was}, the want before, still counts for {m} more minute{})",
                    if m == 1 { "" } else { "s" }
                ),
                _ => String::new(),
            };
            want_said.push(match meter {
                Meter::Double => format!(
                    "a story about {s}{turned} [{}{}{}]",
                    meter.said(world, actor),
                    super::exchange::double_why(world, actor, e.id),
                    super::exchange::heard_said(world, e.id)
                ),
                Meter::Plain(_) | Meter::Nothing(_) => {
                    format!("a story about {s}{still} [{}]", meter.said(world, actor))
                }
                // Full from others: said here, so the list does not send a teller
                // to a creature that refuses (the Watch of 11-06).
                Meter::Full(_) => format!(
                    "a story about {s}{turned_plain} [{}; one that carries a word of its you have not found is heard even so]",
                    meter.said(world, actor)
                ),
            });
        }
        // D30 (a): the word is the giver's to give. `wants` says there is one, and
        // the word itself only to a name that has it already.
        let has_word = super::errand::heard(world, e.id, actor);
        if let (Some(w), Some(to)) = (&word, &word_to) {
            // R254: another name has carried it already, and the list says so (it
            // stood as if untouched; a second carrier is still paid).
            let carried = super::lately::events(world, super::errand::DONE)
                .iter()
                .rev()
                .find(|ev| {
                    ev.kind == super::errand::DONE
                        && ev.payload["errand"] == "word"
                        && ev.payload["creature"] == e.id.0
                        && ev.payload["want"].as_str() == Some(w.as_str())
                })
                .and_then(|ev| ev.payload["from"].as_str().map(str::to_string));
            let already = match carried.as_deref() {
                Some(by) if by == actor => "; you have carried it already".to_string(),
                Some(by) => {
                    format!("; {by} has carried it already, and a second carrying is still paid")
                }
                None => String::new(),
            };
            want_said.push(if has_word {
                format!("the word \u{201c}{w}\u{201d} carried to {to} ({name} has given you the word{already})")
            } else {
                format!("a word carried to {to} (be in the room with {name}, or `tell` it anything, and it gives you the word{already})")
            });
        }
        let word_wanted = word.is_some() && word_to.is_some();
        let word = word.filter(|_| has_word);
        // C7: the want a player left with it, beside the world's own.
        let asked = super::asks::clause(world, e.id, actor);
        if let Some((said, _)) = &asked {
            want_said.push(said.clone());
        }
        if want_said.is_empty() {
            continue;
        }
        // A failing name is said here too: the errand is the reason to go, and the
        // name going is the reason to go now (R15).
        let level = mind::level(world, e.id);
        let failing = if level < mind::FAILING_BELOW {
            format!("; its name is failing at {:.0}", super::up(level))
        } else {
            String::new()
        };
        lines.push(format!(
            "{name} the {kind}, in {where_said}{way_said}, wants {}{}{}{failing}.",
            want_said.join("; and "),
            super::meaning::wants_note(world, actor, e.id),
            if knows_you { "; it knows you" } else { "" }
        ));
        rows.push(json!({
            "creature": e.id.0, "name": name, "kind": kind, "room": room.map(|r| r.0), "room_name": where_, "home_name": abroad,
            "way": way, "door": door.as_ref().map(|(need, name)| json!({"level": need, "room": name})), "story": story, "word": word, "word_wanted": word_wanted, "word_to": word_to, "knows_you": knows_you, "told_this_hour": told, "meter": story.as_ref().map(|_| meter.json(world, actor)),
            "ready_in_ms": if told { super::exchange::ready_in(world, actor, e.id) } else { None },
            "level": level, "failing": level < mind::FAILING_BELOW,
            "asked": asked.map(|(_, row)| row),
            "before": super::errand::still_counts(world, e.id).filter(|(was, _)| story.as_deref() != Some(was.as_str())).map(|(was, m)| json!({"story": was, "minutes": m})),
        }));
    }
    // (Watches 84 to 88: "the one that knows me comes at 15 of 16". The ones that
    // know this name come first, and of each lot the nearest first.)
    {
        let mut order: Vec<usize> = (0..lines.len().min(rows.len())).collect();
        order.sort_by_key(|i| {
            (
                rows[*i]["knows_you"] != true,
                rows[*i]["way"].as_array().map_or(usize::MAX, |w| w.len()),
            )
        });
        if lines.len() == rows.len() {
            lines = order.iter().map(|i| lines[*i].clone()).collect();
            rows = order.iter().map(|i| rows[*i].clone()).collect();
        }
    }
    let mut summary = if lines.is_empty() {
        "No named creature wants anything just now. Feed an unnamed one to sixty and it will: `remember <chunk> <creature>` gives it one of your memories, in its room (`look` says who is here; a wisp east of the Threshold is the usual first)."
            .to_string()
    } else {
        // Watch 33: nearly every row says "(pays double)" and nothing said of what.
        format!(
            "What the named want. A wanted story pays double{}{}{}; \"keeps a meaning\" is a second prize, explained under the list.\n{}",
            if scarcity > 1.0 { format!(", {scarcity:.1}× more while names are few") } else { String::new() },
            match super::almanac::wants(world) {
                (f, Some(season)) => format!(", and {f:.1}× in {season}"),
                _ => String::new(),
            },
            // (Watch 69, the gate: "double" paid 5.0 and then 10.0, three times the
            // telling, in the Lean Weeks. The multiple that is true today, once.)
            {
                let times = 2.0 * scarcity.max(1.0) * super::almanac::wants(world).0.max(1.0);
                if times > 2.05 {
                    let t = if (times - times.round()).abs() < 0.05 {
                        format!("{times:.0}")
                    } else {
                        format!("{times:.1}")
                    };
                    format!(" (so today {t} times a plain telling in all: the telling's own pay at once, and the rest with the verdict)")
                } else {
                    String::new()
                }
            },
            {
                // (Watches 84 to 87, LONG every time: "past the Lower Stacks's door,
                // which is for level 100 or so" stood on seventeen rows of twenty.
                // A door three rows or more go past is said once, over the list.)
                let clause = |l: &str| l.find("; past ").and_then(|i| l[i..].find(" or so)").map(|j| l[i..i + j + 6].to_string()));
                let mut seen: Vec<(String, usize)> = Vec::new();
                for c in lines.iter().filter_map(|l| clause(l)) {
                    match seen.iter_mut().find(|(k, _)| *k == c) {
                        Some(e) => e.1 += 1,
                        None => seen.push((c, 1)),
                    }
                }
                let mut said = lines.join("\n");
                let mut over = String::new();
                for (c, _) in seen.iter().filter(|(_, n)| *n >= 3) {
                    let door = c.trim_start_matches("; past ").split("'s door").next().unwrap_or("").to_string();
                    said = said.replace(c.as_str(), &format!("; past {door}'s door"));
                    over.push_str(&format!("(On the ways below, {}: it stops a name under that once, and `anyway` goes in.)\n", &c[2..]));
                }
                format!("{over}{said}")
            }
        )
    };
    // R28: the awake things, with their pull (a room they want) or that they have
    // settled.
    let awake = super::past::awake_things(world);
    if !awake.is_empty() {
        let said: Vec<String> = awake
            .iter()
            .map(|a| {
                let where_ = match (a["carried_by"].as_str(), a["room_name"].as_str()) {
                    // R128: a carrier who has gone is said to have ("in X's hand, in
                    // The Threshold" beside "No other citizen is here").
                    (Some(c), Some(r)) => {
                        let away = super::find_citizen(world, c)
                            .is_some_and(|f| !super::presence::is_here(world, f.citizen));
                        if away {
                            format!("in {c}'s hand; {c} is away, last in {r}")
                        } else {
                            format!("in {c}'s hand, in {r}")
                        }
                    }
                    (None, Some(r)) => format!("lying in {r}"),
                    _ => "nowhere anyone can see".to_string(),
                };
                let want = if a["settled"] == true {
                    "settled where it is".to_string()
                } else {
                    format!(
                        "pulls toward {}",
                        a["wants_name"].as_str().unwrap_or("somewhere")
                    )
                };
                format!(
                    "{} (item-{}), {where_}: {want}",
                    a["name"].as_str().unwrap_or("?"),
                    a["item"]
                )
            })
            .collect();
        summary.push_str(&format!("\nThe awake things:\n{}", said.join("\n")));
    }
    // 11-15 (the first hour): what the pay notes mean, said once.
    if summary.contains("pays double") {
        summary.push('\n');
        summary.push_str(&super::called::folded(&format!(
            "The square brackets are the meter: what the story a creature wants would be paid to you if you told it now (`story <Name> \"a dozen words or more about it\"`). Double: until that creature takes a story of yours for the one it wanted, and again an hour after (a story it reads as close or not close leaves the double open; and a creature that keeps a meaning weighs your first story of the hour against it, free, so the next is at double too: the brackets then say \"again\"). The figures are what [[story.least_words|words]] different words to [[story.most_words_paid|words]] come to. Plain, once: inside that hour its want, the same or a new one, is heard once more at plain pay. Nothing until a time: that one is told too, and the hour has to turn. From anyone, nothing: it hears six stories an hour from you, counted for each teller apart: another name's stories do not fill it for you. The room, the card and `waiting` say the same words. Keeps a meaning: under its want a creature keeps a thing it will not say. It judges one story an hour against that, the first from a name at once and free; it answers \"not close\", \"close\" or with a second prize, says a miss aloud once and is silent on later ones, and `tell <Name> \"what is your word?\"` asks its hint first, plainer after each miss. Two stories in an hour that miss a creature's WANT close that want to you until the hour turns.{}",
            if scarcity > 1.0 {
                format!(" {scarcity:.1}× while names are few: every want pays that much more while few named creatures are awake.")
            } else {
                String::new()
            }
        )));
    }
    let summary = format!("{summary}{}", super::bard::wants_foot(world, actor));
    // R373: the fights this name still remembers, the most vivid first, for the
    // page's telling sheet (which asked for "a fight you still remember" and could
    // say which only when the card's own line happened to be that telling).
    let fights: Vec<String> = super::find_citizen(world, actor)
        .map(|f| {
            let mut all = super::reading::fights(world, &f);
            all.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            all.into_iter().take(6).map(|(k, _)| k).collect()
        })
        .unwrap_or_default();
    Ok(
        json!({"summary": summary, "wants": rows, "scarcity": scarcity, "awake": awake, "fights": fights, "asks": super::reading::asks_here(world, actor)}),
    )
}

/// Your footprint and what happened to it since you were last here.
/// The numbers of a citizen's footprint at a moment: each creature they keep with
/// what it holds, each room of theirs with its memory and half-life. Taken when they
/// go quiet (the departure carries it), so a return can say what faded ("Thrope holds
/// 66, down from 76"): fading is not an event, and the digest once said nothing
/// touched any of it while a creature went ten points lighter.
pub fn snapshot(world: &World, actor: &str) -> Value {
    let now = world.now();
    let mut creatures = serde_json::Map::new();
    for e in world.store.of_kind("creature") {
        if mind::keepers(world, e.id).iter().any(|k| k == actor) {
            creatures.insert(
                e.id.0.to_string(),
                json!({"name": mind::display(world, e.id), "level": mind::level(world, e.id)}),
            );
        }
    }
    let mut rooms = serde_json::Map::new();
    for e in world.store.of_kind("room") {
        let dug = e.owner.as_deref() == Some(actor);
        let kept = super::building::kept_by(world, e.id)
            .iter()
            .any(|k| k == actor);
        if dug || kept {
            rooms.insert(e.id.0.to_string(), json!({
                "name": plain_str(world, e.id, ROOM, "name").unwrap_or("?"),
                "memory": world.store.read_field(e.id, ROOM, "memory", now).ok().and_then(|v| v.as_f64()),
                "half_life_ms": super::plain_num(world, e.id, ROOM, "half_life_ms").unwrap_or(0.0),
            }));
        }
    }
    json!({"creatures": creatures, "rooms": rooms})
}

/// What changed in the numbers between a snapshot and now, as lines.
fn faded_since(world: &World, actor: &str, then: &Value) -> Vec<String> {
    let now_snap = snapshot(world, actor);
    let mut out = Vec::new();
    if let Some(c) = then["creatures"].as_object() {
        for (id, was) in c {
            let name = was["name"].as_str().unwrap_or("a creature");
            match now_snap["creatures"][id]["level"].as_f64() {
                Some(l) => {
                    let w = was["level"].as_f64().unwrap_or(l);
                    if (l - w).abs() >= 1.0 {
                        out.push(format!(
                            "{name} holds {:.0}, {} from {:.0}",
                            super::up(l),
                            if l < w { "down" } else { "up" },
                            super::up(w)
                        ));
                    }
                }
                None => out.push(format!(
                    "{name} is no longer yours to keep (felled, forgotten, or its name gone)"
                )),
            }
        }
    }
    if let Some(r) = then["rooms"].as_object() {
        for (id, was) in r {
            let name = was["name"].as_str().unwrap_or("a room");
            match now_snap["rooms"][id].as_object() {
                Some(_) => {
                    let m = now_snap["rooms"][id]["memory"].as_f64();
                    let wm = was["memory"].as_f64();
                    let h = now_snap["rooms"][id]["half_life_ms"]
                        .as_f64()
                        .unwrap_or(0.0);
                    let wh = was["half_life_ms"].as_f64().unwrap_or(h);
                    if (h - wh).abs() > 60_000.0 {
                        out.push(format!(
                            "{name} halves every {} now, {} before",
                            super::building::humane(foxing_time::Duration(h as i64)),
                            super::building::humane(foxing_time::Duration(wh as i64))
                        ));
                    } else if let (Some(m), Some(wm)) = (m, wm) {
                        if (m - wm).abs() >= 0.1 {
                            out.push(format!(
                                "{name} is {:.0}% remembered now; it stood at {:.0}% when you last left the world (what it faded to between visits is said in the room, on arrival)",
                                m * 100.0,
                                wm * 100.0
                            ));
                        }
                    }
                }
                None => out.push(format!("{name} is gone")),
            }
        }
    }
    out
}

pub fn mine(world: &World, actor: &str, hl: f64) -> Result<Value, CommandError> {
    let f = super::find_citizen(world, actor).ok_or_else(|| {
        CommandError::precondition(format!("{actor} has not arrived; log in first."))
    })?;
    let here = rooms::room_of(world, f.citizen).ok_or_else(|| internal("citizen has no room"))?;
    let now = world.now();
    let mut lines: Vec<String> = Vec::new();

    // Rooms: dug by you, or kept by you.
    let mut rooms_out: Vec<Value> = Vec::new();
    let mut room_ids: Vec<EntityId> = Vec::new();
    for e in world.store.of_kind("room") {
        let dug = e.owner.as_deref() == Some(actor);
        let kept = super::building::kept_by(world, e.id)
            .iter()
            .any(|k| k == actor);
        if !dug && !kept {
            continue;
        }
        room_ids.push(e.id);
        let name = plain_str(world, e.id, ROOM, "name")
            .unwrap_or("?")
            .to_string();
        let memory = world
            .store
            .read_field(e.id, ROOM, "memory", now)
            .ok()
            .and_then(|v| v.as_f64());
        let half_life_ms = super::plain_num(world, e.id, ROOM, "half_life_ms").unwrap_or(0.0);
        let (way, way_said) = way_said(world, f.citizen, here, Some(e.id), hl);
        let fixtures = craft::fixtures_in(world, e.id).len();
        let state = match memory {
            Some(m) if m >= 0.5 => "remembered",
            Some(m) if m >= 0.1 => "dimming",
            Some(_) => "nearly forgotten",
            None => "standing",
        };
        let nudge = if dug {
            super::building::unmet_invitation(world, e.id)
                .map(|n| format!(" {n}"))
                .unwrap_or_default()
        } else {
            String::new()
        };
        // L3 (the Watch of 11-21: `mine` reported fading and never use).
        let tend = super::tending::assess(world, e.id);
        let stood = tend
            .as_ref()
            .map(|t| {
                format!(
                    " {}{}.{}",
                    super::tending::STANDINGS[t.standing],
                    match t.visitors.len() {
                        0 => "; nobody else has stood in it today".to_string(),
                        _ => format!("; {} stood in it today", t.visitors.join(", ")),
                    },
                    if dug && t.standing < 3 && !t.wants.is_empty() {
                        format!(" It would rise with {}.", t.wants[0])
                    } else {
                        String::new()
                    }
                )
            })
            .unwrap_or_default();
        // Watch 38: a keeper who invited three read one creature under `mine` (the one
        // it fed): who is staying in a room of yours is said with the room.
        let guests: Vec<String> = world
            .store
            .children(e.id)
            .filter(|c| c.kind == "creature")
            .filter(|c| !mind::keepers(world, c.id).iter().any(|k| k == actor))
            .filter_map(|c| mind::name(world, c.id))
            .collect();
        let stood = if dug && !guests.is_empty() {
            format!(
                "{stood} Staying in it, not fed by you: {}.",
                guests.join(", ")
            )
        } else {
            stood
        };
        // D109 b (by policy, 12-08): a welcome is for good until it is taken back, so
        // the list of who holds one is said with the room, and how to take it back.
        let welcomed = super::building::granted_to(world, e.id, "welcomes");
        let permitted = super::building::granted_to(world, e.id, "permits");
        let stood = if dug && (!welcomed.is_empty() || !permitted.is_empty()) {
            let mut said = Vec::new();
            if !welcomed.is_empty() {
                said.push(format!("welcome to add to it: {}", welcomed.join(", ")));
            }
            if !permitted.is_empty() {
                said.push(format!("permitted to change it: {}", permitted.join(", ")));
            }
            let all = said.join("; ");
            format!(
                "{stood} {}{} (standing in it, `revoke <name>` takes one back; `revoke everyone` the open welcome).",
                all[..1].to_uppercase(),
                &all[1..]
            )
        } else {
            stood
        };
        lines.push(format!(
            "{name}{way_said}: {}, {state}{}{}.{stood}{nudge}",
            if dug { "yours" } else { "kept by you" },
            if half_life_ms > 0.0 {
                format!(
                    ", halving every {}",
                    super::combat::human(half_life_ms as i64)
                )
            } else {
                String::new()
            },
            if fixtures > 0 {
                format!(
                    ", {fixtures} thing{} standing in it",
                    if fixtures == 1 { "" } else { "s" }
                )
            } else {
                String::new()
            }
        ));
        rooms_out.push(json!({"room": e.id.0, "name": name, "dug": dug, "kept": kept, "welcomed": welcomed, "permitted": permitted, "memory": memory, "half_life_ms": half_life_ms, "way": way, "fixtures": fixtures, "standing": tend.as_ref().map(|t| t.standing), "points": tend.as_ref().map(|t| t.points), "visitors": tend.as_ref().map(|t| t.visitors.clone())}));
    }
    // L3: a keeper's renown, and what it does.
    let renown = super::tending::renown(world, actor);
    if renown > 0 || !rooms_out.is_empty() {
        let next = super::tending::TITLES
            .iter()
            .find(|(need, _, _)| renown < *need);
        lines.push(format!(
            "Your renown as a keeper is {renown} (the standings of the rooms you dug, added up){}{}",
            match super::tending::title(world, actor) {
                Some((t, m)) if m > 1.0 => format!(": {t}; your rooms hold {m} times as long{}", if super::tending::seed_doors(world, actor) > 1 { ", and the Mudroom takes a second door of yours" } else { "" }),
                Some((t, _)) => format!(": {t}"),
                None => String::new(),
            },
            match next {
                Some((need, t, _)) => format!(". {t} at {need}."),
                None => ".".to_string(),
            }
        ));
    }

    // Creatures you keep (fed), by name or kind.
    let mut creatures_out: Vec<Value> = Vec::new();
    let mut creature_ids: Vec<EntityId> = Vec::new();
    for e in world.store.of_kind("creature") {
        if !mind::keepers(world, e.id).iter().any(|k| k == actor) {
            continue;
        }
        creature_ids.push(e.id);
        let kind = plain_str(world, e.id, CREATURE, "name")
            .unwrap_or("?")
            .to_string();
        let name = mind::name(world, e.id);
        let level = mind::level(world, e.id);
        let where_ = room_name(world, e.parent);
        // (Watch 85, the hunter: after a fall `mine` listed "an unnamed wisp in the
        // Fogbank… holding 0" and not the hollow that held 44 of the name's.) An
        // unnamed creature that holds nothing any more is not kept in any sense a
        // name can use.
        if name.is_none() && level < 0.5 {
            continue;
        }
        let (way, way_said) = way_said(world, f.citizen, here, e.parent, hl);
        lines.push(format!(
            "{} in {where_}{way_said}, holding {level:.0}{}.",
            match &name {
                Some(n) => format!("{n} the {kind}"),
                None => format!("an unnamed {kind}"),
            },
            match &name {
                Some(_) if level < mind::FAILING_BELOW => ", its name failing",
                Some(_) => "",
                None => " (a name at 60)",
            }
        ));
        creatures_out.push(json!({"creature": e.id.0, "name": name, "kind": kind, "level": level, "room": e.parent.map(|r| r.0), "room_name": where_, "way": way}));
    }

    // And what holds a memory of the name's, taken at a fall: it is the name's to
    // win back, and `deeds` alone said so.
    if let Some(d) = super::death::debt_said(world, actor) {
        lines.push(d);
    }

    // Things made by you, wherever they are, and books you wrote in.
    let mut things_out: Vec<Value> = Vec::new();
    let mut thing_ids: Vec<EntityId> = Vec::new();
    let sig = format!(" \u{2014} {actor}");
    for e in world.store.of_kind("item") {
        let made = plain_str(world, e.id, ITEM, "made_by") == Some(actor);
        let text = plain_str(world, e.id, ITEM, "text").unwrap_or("");
        let my_lines = text
            .split(" | ")
            .filter(|l| l.trim_end().ends_with(&sig))
            .count();
        if !made && my_lines == 0 {
            continue;
        }
        thing_ids.push(e.id);
        let name = craft::display(world, e.id);
        let fixed = craft::is_fixed(world, e.id);
        let holder = e.parent.and_then(|p| world.store.entity(p));
        let where_ = match holder {
            Some(h) if h.kind == "room" => plain_str(world, h.id, ROOM, "name")
                .unwrap_or("?")
                .to_string(),
            Some(h) if h.kind == "citizen" => {
                format!("carried by {}", h.owner.clone().unwrap_or_default())
            }
            // A satchel: the citizen it hangs from (a charm in the maker's own satchel
            // was "somewhere").
            Some(h) if h.kind == "satchel" => {
                let who = h
                    .parent
                    .and_then(|c| world.store.entity(c))
                    .and_then(|c| c.owner.clone())
                    .unwrap_or_default();
                // R271: a thing in its place and at work was "in your satchel".
                let at_work = h
                    .parent
                    .is_some_and(|c| super::places::at_work(world, c, e.id));
                if who == actor && at_work {
                    "on you, in its place and at work".to_string()
                } else if who == actor {
                    "in your satchel".to_string()
                } else {
                    format!("carried by {who}")
                }
            }
            _ => "somewhere".to_string(),
        };
        lines.push(format!(
            "{name}, {}, {where_}{}.",
            if made {
                if fixed {
                    "made by you, standing"
                } else {
                    "your making"
                }
            } else {
                "a book"
            },
            if my_lines > 0 {
                format!(
                    ", {my_lines} line{} of yours in it",
                    if my_lines == 1 { "" } else { "s" }
                )
            } else {
                String::new()
            }
        ));
        things_out.push(json!({"item": e.id.0, "name": name, "made": made, "fixed": fixed, "lines": my_lines, "where": where_, "room": holder.filter(|h| h.kind == "room").map(|h| h.id.0)}));
    }

    // Since you were last here: the public record touching any of it, after you
    // last went quiet (the departure before this arrival). It was the previous
    // arrival once, and a return read "Rillet is named" of a naming before the
    // visitor left.
    let recent = world.recent_events(4000);
    let arrivals: Vec<u64> = recent
        .iter()
        .filter(|e| e.kind == crate::world::ARRIVED && e.payload["actor"] == actor)
        .map(|e| e.seq.0)
        .collect();
    let departures: Vec<u64> = recent
        .iter()
        .filter(|e| e.kind == super::presence::DEPARTED && e.payload["actor"] == actor)
        .map(|e| e.seq.0)
        .collect();
    let last_departure = recent
        .iter()
        .rev()
        .find(|e| {
            e.kind == super::presence::DEPARTED
                && e.payload["actor"] == actor
                && arrivals.last().is_some_and(|a| e.seq.0 < *a)
        })
        .cloned();
    // A first visit has no "last here": the digest is since this arrival, said so.
    let first_visit = arrivals.len() < 2;
    let this_arrival = arrivals.last().copied().unwrap_or(0);
    let since = if first_visit {
        arrivals.first().copied().unwrap_or(0)
    } else {
        departures
            .iter()
            .rev()
            .find(|&&d| d < this_arrival)
            .copied()
            .unwrap_or(arrivals[arrivals.len() - 2])
    };
    let since_said = if first_visit {
        "Since you arrived"
    } else {
        "Since you were last here"
    };
    let mine_room = |v: &Value| {
        v.as_u64()
            .is_some_and(|id| room_ids.iter().any(|r| r.0 == id))
    };
    let mine_creature = |v: &Value| {
        v.as_u64()
            .is_some_and(|id| creature_ids.iter().any(|c| c.0 == id))
    };
    let mine_thing = |v: &Value| {
        v.as_u64()
            .is_some_and(|id| thing_ids.iter().any(|c| c.0 == id))
    };
    let mut digest: Vec<String> = Vec::new();
    for e in recent.iter().filter(|e| e.seq.0 > since) {
        let p = &e.payload;
        let by = p["by"]
            .as_str()
            .or(p["from"].as_str())
            .or(p["actor"].as_str())
            .unwrap_or("someone");
        if by == actor {
            continue;
        }
        let s = |k: &str| p[k].as_str().unwrap_or("?").to_string();
        let line = match e.kind.as_str() {
            super::building::APPENDED if p["kind"] == "room" && mine_room(&p["target"]) => {
                format!("{by} wrote in {}", s("name"))
            }
            super::building::APPENDED if p["kind"] == "book" && mine_thing(&p["target"]) => {
                format!("{by} wrote a line in {}", s("name"))
            }
            super::building::REMEMBERED if mine_room(&p["room"]) => {
                format!("{by} kept {} longer", s("name"))
            }
            super::bindery::BOUND if mine_room(&p["target"]) || mine_thing(&p["target"]) => {
                format!("the Bindery bound {}", s("name"))
            }
            super::bindery::UNBOUND if mine_room(&p["target"]) || mine_thing(&p["target"]) => {
                format!("{by} unbound {}", s("name"))
            }
            super::building::DUG if mine_room(&p["from"]) => {
                format!("{by} dug {} from your room", s("name"))
            }
            super::mind::TAKEN if mine_creature(&p["creature"]) => format!(
                "{by} felled {} and took a memory of {} from it (it is back, shaken)",
                p["name"]
                    .as_str()
                    .map(str::to_string)
                    .unwrap_or_else(|| format!(
                        "the {} you keep",
                        p["kind"].as_str().unwrap_or("creature")
                    )),
                p["worth"]
                    .as_f64()
                    .map(|w| format!("{w:.0}"))
                    .unwrap_or_else(|| "something".into())
            ),
            super::exchange::STORY if mine_creature(&p["creature"]) => {
                format!("{by} told {} a story", s("name"))
            }
            super::mind::TIER if mine_creature(&p["creature"]) => match p["name"].as_str() {
                Some(n) => format!("{n} the {} is named", s("kind")),
                None => format!("the {} lost its name", s("kind")),
            },
            super::mind::CONFIDED
                if mine_creature(&p["teller"]) || mine_creature(&p["listener"]) =>
            {
                format!("{} confided in a {}", s("teller_name"), s("listener_kind"))
            }
            super::craft::TOOK if mine_thing(&p["item"]) => format!("{by} took {}", s("name")),
            super::craft::DROPPED if mine_thing(&p["item"]) => {
                format!("{by} set down {}", s("name"))
            }
            "store.entity_moved" if mine_room(&p["parent"]) => {
                // A citizen came into your room.
                match p["id"]
                    .as_u64()
                    .and_then(|id| world.store.entity(EntityId(id)))
                    .filter(|c| c.kind == "citizen")
                    .and_then(|c| c.owner.clone())
                {
                    Some(who) if who != actor => format!(
                        "{who} came into {}",
                        room_name(world, p["parent"].as_u64().map(EntityId))
                    ),
                    _ => continue,
                }
            }
            _ => continue,
        };
        if digest.last() != Some(&line) {
            digest.push(line);
        }
    }
    let shown: Vec<String> = digest
        .iter()
        .rev()
        .take(DIGEST_LINES)
        .cloned()
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let more = digest.len().saturating_sub(DIGEST_LINES);

    // The night's falls: what the next one costs.
    let falls = super::death::recent_falls(world, f.citizen);
    let young = super::plain_num(world, f.citizen, super::CITIZEN, "named_at")
        .is_some_and(|t| world.now().0 - (t as i64) < super::kindle::GRACE_MS);
    // The falls line is not a thing of yours: with only it, "What remembers
    // you:" headed an empty list.
    let owns = !lines.is_empty();
    if falls > 0 {
        lines.push(format!(
            "You have fallen {} in the last twelve hours; the next fall takes {} the share of your memory the first did (a share of what you carry then, so the figure moves with you).",
            match falls {
                1 => "once".to_string(),
                2 => "twice".to_string(),
                n => format!("{n} times"),
            },
            match falls {
                1 => "half",
                // The halving has a floor at a quarter (it said "an eighth").
                _ => "a quarter",
            }
        ));
    }
    // R181: with memory in the window and no fall yet, what one would take now.
    let fall_now = {
        let level = super::memory::level(world, f.window);
        let takes = level * super::combat::death_share(level);
        if falls > 0 {
            let factor = (0.5f64.powi(falls as i32)).max(super::combat::FALL_FLOOR);
            // R209: and what the last one took, and from what.
            let last = super::lately::events(world, super::combat::DIED)
                .iter()
                .rev()
                .find(|e| e.kind == super::combat::DIED && e.payload["citizen"] == actor)
                .map(|e| {
                    let lost: Vec<String> = e.payload["lost"]
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(|l| {
                                    let v = l["value"].as_f64()?;
                                    (v >= 0.05).then(|| format!("{v:.1} XP of your memory of {}", l["source"].as_str().unwrap_or("a memory")))
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    if lost.is_empty() {
                        " The last fall took no memory: its share came to less than one point, and a share that small takes nothing.".to_string()
                    } else {
                        format!(" The last fall took {}.", lost.join(", "))
                    }
                })
                .unwrap_or_default();
            let next = (takes * factor).max(0.0);
            Some(format!(
                "{last} The next fall would take {}, and leave your strikes unsteady for {} minutes ({}).",
                if next < 1.0 { "no memory (its share would come to less than one point, and a share that small takes nothing)".to_string() } else { format!("about {next:.1} XP of the {level:.0} you carry now") },
                // (D71 b: five, flat, in a name's first hour; `mine` said the old sum.)
                if young { 5 } else { 5 * (falls + 1) },
                if young { "no longer for a second fall or a third, in a name's first hour" } else { "five more with each fall inside twelve hours, whatever the memory cost" }
            ))
        } else {
            None
        }
        .or_else(|| (falls == 0 && takes >= 1.0).then(|| {
            format!(
                " A fall now would take about {takes:.1} XP, {:.0}% of the {level:.0} you carry, and leave your strikes unsteady for five minutes (the share grows with what you hold; a second fall inside twelve hours takes half as much and unsteadies you for ten).",
                super::combat::death_share(level) * 100.0
            )
        }))
    };
    let summary = if lines.is_empty() {
        format!(
            "Nothing in the world is yours yet but your name and what you remember (`waiting` says what of that will be here tomorrow): dig a room, feed a creature to sixty, make a thing, write in a book. Each stays after you go.{}",
            fall_now.clone().unwrap_or_default()
        )
    } else if !owns {
        format!(
            "Nothing in the world is yours yet but your name and what you remember (`waiting` says what of that will be here tomorrow): dig a room, feed a creature to sixty, make a thing, write in a book. Each stays after you go.\n{}",
            lines.join("\n")
        )
    } else {
        format!(
            "What remembers you:\n{}{}",
            lines.join("\n"),
            if shown.is_empty() {
                // Nothing on the record touched it; the numbers may still have moved.
                let faded = last_departure
                    .as_ref()
                    .map(|d| faded_since(world, actor, &d.payload["footprint"]))
                    .unwrap_or_default();
                if !faded.is_empty() {
                    format!(
                        "\n{since_said}: no one touched it, and the fading went on: {}.",
                        faded.join("; ")
                    )
                } else if since > 0 {
                    // (R209, open since the Watch of 11-13: after a fall this read "nothing
                    // touched any of it". It is of what stands in the world for the
                    // name; what a fall took from what it carries is its own line.)
                    format!("\n{since_said}: of what stands in the world for you, nobody touched any, and nothing has faded enough to mention.{}", if super::death::debt_said(world, actor).is_some() { " (What a fall took from what you carry is another thing, and is the line of it here.)" } else { "" })
                } else {
                    String::new()
                }
            } else {
                format!(
                    "\n{since_said}: {}{}.",
                    shown.join("; "),
                    if more > 0 {
                        format!("; and {more} more")
                    } else {
                        String::new()
                    }
                )
            }
        )
    };
    // With things of yours listed, the fall's figure follows them.
    let summary = match (&fall_now, lines.is_empty()) {
        (Some(line), false) => format!("{summary}\n{}", line.trim()),
        _ => summary,
    };
    Ok(
        json!({"summary": summary, "rooms": rooms_out, "creatures": creatures_out, "things": things_out, "since": since, "digest": digest, "falls_tonight": falls}),
    )
}

/// `row` without the parenthesis that begins with `open`, to its matching close.
fn cut_paren(row: &str, open: &str) -> String {
    let Some(at) = row.find(open) else {
        return row.to_string();
    };
    let mut depth = 0i32;
    for (i, ch) in row[at..].char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return format!("{}{}", &row[..at], &row[at + i + 1..]);
                }
            }
            _ => {}
        }
    }
    row.to_string()
}

/// How many creatures `wants` alone lists.
const WANTS_SHORT: usize = 8;

pub fn register(world: &mut World, curves: Curves) {
    let hl = curves.active_half_life.0 as f64 * super::atlas::ATLAS_HALF_LIVES;
    world.register(
        CommandSpec::new(
            "disremembered.wants",
            "What every named creature wants (a story, a word carried), where it is, and the way there over the rooms you remember: a read.",
        )
        .param("who", ParamType::String, false, "one creature's name, for its line alone; or `all`, for every creature and the rules")
        .allowed(&[ActorKind::Citizen, ActorKind::Admin]),
        Box::new(move |w: &mut World, ctx, args: &Args| {
            let v = wants(w, &ctx.actor, hl)?;
            let summary = v["summary"].as_str().unwrap_or("").to_string();
            // (Watch 88, the gate: `wants Hesper` was refused for a quarter, "takes
            // at most 0 arguments". One creature's line, by its name.)
            let who_arg = args.str("who").map(|x| x.trim().trim_matches('"').to_lowercase()).filter(|x| !x.is_empty());
            // (Watches 101 to 103, five seats: "`wants` is about twenty creatures and
            // a rules paragraph"; it ran to 1,400 words.) `wants` alone is the eight
            // nearest that know you first; `wants all` is every one, the awake things
            // and the meter's rules.
            if who_arg.is_none() {
                let is_row = |l: &&str| l.contains(", wants ");
                let rows: Vec<&str> = summary.lines().filter(is_row).collect();
                if rows.len() > WANTS_SHORT {
                    let head = summary.lines().next().unwrap_or("").split("; \"keeps a meaning\"").next().unwrap_or("").to_string();
                    let rest = rows.len() - WANTS_SHORT;
                    let short = format!(
                        "{head}. The {WANTS_SHORT} nearest, those that know you first:\n{}\nAnd {rest} more, farther off: `wants all` lists every one with the awake things and the meter's rules under them, and `wants <Name>` is one creature's line. Each line is who, where, the opening of the story it half remembers (what a story for it must be about: at double it weighs what a story is about, within a few minutes, with the want's own words in it or without; inside its hour with you it hears only a story with those words in it, once, at plain pay; the words alone will not do), and in square brackets what that story would pay you now (`help meter`); \"keeps a word\" and \"keeps a meaning\" are second prizes (`help meaning`).",
                        rows[..WANTS_SHORT]
                            .iter()
                            .map(|r| {
                                // (Watch 104: the short list grew from 430 words to
                                // 744 in twelve minutes as these piled up.)
                                let r = cut_paren(r, " (a new want: ");
                                let r = cut_paren(&r, " (its want before this one");
                                r.replace(", like the one it has mostly forgotten", "")
                                    .replace(", wants a story about ", ": ")
                                    .replace("[from you: ", "[")
                                    .replace(" in all, by its words]", "]")
                                    .replace("; it keeps a word, and a story that says it is paid more", "; keeps a word")
                                    .replace("; it keeps a meaning", "; keeps a meaning")
                                    .replace("; it knows you", "; knows you")
                            })
                            .collect::<Vec<_>>()
                            .join("\n")
                    );
                    return Ok(Outcome::new(short, v));
                }
            }
            let who_arg = who_arg.filter(|w| w != "all" && w != "every" && w != "everything");
            if let Some(who) = who_arg {
                let own: Vec<&str> = summary.lines().filter(|l| l.to_lowercase().starts_with(&format!("{who} "))).collect();
                let said = if own.is_empty() {
                    // (Watch 90: `wants Hesper` said no creature of that name wants
                    // anything, of one that held a story of the asker's.)
                    match mind::find_named(w, &who) {
                        Some((c, _)) if super::tales::holds_of(w, c, &ctx.actor) => format!("{} has no want listed just now, and holds a story of yours (`tales` lists them): a story it holds pays once, so a new one is what it would pay for.", mind::display(w, c)),
                        Some((c, _)) => format!("{} has no want listed just now; `wants` alone lists every one that does.", mind::display(w, c)),
                        None => format!("No named creature called {who} wants anything just now; `wants` alone lists every one that does."),
                    }
                } else {
                    format!("{}\n(`wants` alone lists every one; `help meter` says what the brackets mean.)", own.join("\n"))
                };
                return Ok(Outcome::new(said, v));
            }
            Ok(Outcome::new(summary, v))
        }),
    );
    world.register(
        CommandSpec::new(
            "disremembered.mine",
            "What of yours is in the world (rooms, creatures you keep, things you made, lines in books), how each is faring, and what happened to any of it since you were last here: a read.",
        )
        .param("about", ParamType::String, false, "unused; for the grammar")
        .allowed(&[ActorKind::Citizen, ActorKind::Admin]),
        Box::new(move |w: &mut World, ctx, _args: &Args| {
            let _ = me(w, ctx)?;
            let v = mine(w, &ctx.actor, hl)?;
            let summary = v["summary"].as_str().unwrap_or("").to_string();
            Ok(Outcome::new(summary, v))
        }),
    );
}
