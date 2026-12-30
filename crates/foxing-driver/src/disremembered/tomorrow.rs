//! D127 a (David, 12-08, on coming back): what is waiting for a name, each thing with
//! its hour. The world said "You go." to a name leaving and what had faded to one
//! returning, and the testers who would not come back said "nothing pulls hard" and
//! "the game would not say what was waiting". `waiting` is a read (the gate's grammar refuses a bare "tomorrow" as a relative time: found on the live world the hour it shipped); the same lines
//! close `leave` and `session`, are the card's word when it has nothing new, and a
//! return is told first what changed while the name was away.

use foxing_registry::{ActorKind, Args, CommandSpec, Outcome};
use foxing_store::EntityId;
use serde_json::json;

use super::{combat, find_citizen, mind, plain_str, World, CHUNK, ROOM};

const DAY_MS: i64 = 86_400_000;

/// What is held in a window or on a shelf now, and at this hour tomorrow, by each
/// memory's own curve; and the memory there worth most now.
fn fade(world: &World, holder: EntityId) -> (f64, f64, Option<(EntityId, f64)>) {
    let now = world.now();
    let at = |id: EntityId, when| {
        world
            .store
            .read_field(id, CHUNK, "value", when)
            .ok()
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0)
    };
    let (mut has, mut then) = (0.0f64, 0.0f64);
    let mut best: Option<(EntityId, f64)> = None;
    for e in world.store.children(holder).filter(|e| e.kind == "chunk") {
        let v = at(e.id, now);
        has += v;
        // (D135 b: one in its slow first hour is forecast by the curve it takes
        // when the hour is up, not by an hour's leniency carried through a day.)
        then += super::memory::worth_in(world, e.id, DAY_MS);
        if best.map_or(true, |(_, b)| v > b) {
            best = Some((e.id, v));
        }
    }
    (has, then, best)
}

/// How a dug room stands now, when it falls a rung left as it is, and what it wants
/// next: "is Kept, with 35% of itself left; left as it is, it stands a rung lower
/// in 3h. Next it wants …". `waiting` says it of a name's room, and so does the
/// room itself when its digger comes home (R250).
pub fn room_stands(world: &World, room: EntityId) -> Option<String> {
    let t = super::tending::assess(world, room)?;
    let m = super::building::memory(world, room)?;
    let rung = super::tending::STANDINGS[t.standing.min(3)];
    let hl = super::building::half_life_of(world, room)
        .map(|d| d.0 as f64)
        .filter(|h| *h > 0.0);
    // A room half forgotten stands a rung lower; one nearly gone is bare.
    let until = |below: f64| {
        hl.filter(|_| m > below)
            .map(|h| (h * (m / below).log2()) as i64)
    };
    let falls = if t.standing == 0 {
        String::new()
    } else {
        match (until(0.5), until(0.1)) {
            (Some(a), _) => format!(
                "; left as it is, it stands a rung lower in {}",
                combat::human(a)
            ),
            (None, Some(b)) => {
                format!("; left as it is, it is bare in {}", combat::human(b))
            }
            _ => String::new(),
        }
    };
    let want = t
        .wants
        .first()
        .map(|w| format!(". Next it wants {w}"))
        .unwrap_or_default();
    Some(format!(
        "is {rung}, with {:.0}% of itself left{falls}{want}",
        (m * 100.0).round()
    ))
}

/// Up to five things that are this name's, each with its hour.
pub fn waiting(world: &World, actor: &str) -> Vec<String> {
    let Some(f) = find_citizen(world, actor) else {
        return Vec::new();
    };
    let now = world.now().0;
    let level = super::memory::level(world, f.window);
    let mut out: Vec<String> = Vec::new();
    // D129 a: a letter, first of all.
    if let Some(l) = super::post::waiting_said(world, actor) {
        out.push(l);
    }
    // R375: a story being weighed, and what is held on it.
    if let Some(l) = super::wanted::held_said(world, actor) {
        out.push(l);
    }
    // R371: a half left with the echo, which waits on another name and an hour.
    if let Some(l) = super::pairs::waiting_said(world, actor) {
        out.push(l);
    }
    // (Watch 81: a petitioner came back to "Welcome back" and no word of the
    // petition.) What this name has before the Conclave, and where it stands.
    if let Some(l) = super::conclave::table_said(world, Some(actor)) {
        out.push(l);
    }
    // The room: how it stands, when it falls a rung, what it wants.
    if let Some(room) = world
        .store
        .of_kind("room")
        .find(|e| e.owner.as_deref() == Some(actor))
        .map(|e| e.id)
    {
        let name = plain_str(world, room, ROOM, "name").unwrap_or("Your room");
        if let Some(stands) = room_stands(world, room) {
            out.push(format!("{name}, your room, {stands}"));
        }
        // (Watch 68, a phone: a room dug and a lamp stood in it in twelve minutes,
        // and "the lamp is never named in waiting or in leave. The make-reply said
        // it fades after 6h 37m unless remembered": "what changed my ratings most:
        // the lamp's silence". What stands in the room, and when it is swept.)
        let stands: Vec<foxing_store::EntityId> = world
            .store
            .children(room)
            .filter(|e| e.kind == "item" && super::craft::is_fixed(world, e.id))
            .map(|e| e.id)
            .collect();
        if let Some(&thing) = stands.first() {
            // When what is remembered of it falls under what the sweep leaves.
            let quarter = 15 * 60_000;
            let swept = (1..=4 * 24 * 7).map(|k| k * quarter).find(|ms| {
                world
                    .store
                    .read_field(
                        thing,
                        super::craft::ITEM,
                        "memory",
                        foxing_time::Timestamp(now + ms),
                    )
                    .ok()
                    .and_then(|v| v.as_f64())
                    .is_some_and(|m| m < super::memory::FORGET_BELOW)
            });
            let what = super::craft::display(world, thing);
            let mut what_said = what.clone();
            if let Some(c) = what_said.get_mut(0..1) {
                c.make_ascii_uppercase();
            }
            let word = what
                .trim_start_matches("a ")
                .trim_start_matches("an ")
                .trim_start_matches("the ")
                .to_string();
            out.push(match swept {
                Some(ms) => format!(
                    "{what_said}, standing in it, is swept in {}, left as it is: a memory left in it holds it longer (standing by it, `remember <a memory's word> {word}`)",
                    combat::human(ms)
                ),
                None => format!("{what_said} stands in it, and will for a week and more"),
            });
        }
    }
    // What felled this name, and holds what it took.
    if let Some(d) = super::death::debt_said(world, actor) {
        out.push(
            d.strip_prefix("the ")
                .map(|r| format!("The {r}"))
                .unwrap_or(d),
        );
    }
    // A creature that knows this name: when its hour turns, or what it wants now.
    let mut known: Vec<(i64, String, String)> = world
        .store
        .of_kind("creature")
        .filter_map(|c| {
            let n = mind::name(world, c.id)?;
            let knows = mind::regard(world, c.id, actor).is_some_and(|r| {
                !r.contains("does not know you") && !r.contains("holds nothing of yours now")
            });
            if !knows {
                return None;
            }
            let at = c
                .parent
                .and_then(|r| plain_str(world, r, ROOM, "name"))
                .unwrap_or("a room no sign points to");
            let story = super::errand::of(world, c.id).and_then(|e| e.story);
            // D132 a (David, 12-09): the one meter. (This line said "pays double
            // now" by a count of its own, eight minutes after the creature's reply
            // had said otherwise.)
            let s = story?;
            let m = super::exchange::meter(world, actor, c.id);
            let rank = match m {
                super::exchange::Meter::Double => 0,
                super::exchange::Meter::Plain(ms)
                | super::exchange::Meter::Nothing(ms)
                | super::exchange::Meter::Full(ms) => ms.max(1),
            };
            // (Watch 88: "Sallow (now)" and "Sallow (12:06 UTC)" were two creatures
            // of one name. Where two share a first name, each is said with its kind.)
            let first = n.split(' ').next().unwrap_or(&n).to_string();
            let twins = world
                .store
                .of_kind("creature")
                .filter(|o| {
                    mind::name(world, o.id)
                        .is_some_and(|m| m.split(' ').next() == Some(first.as_str()))
                })
                .count()
                > 1;
            let short = if twins {
                format!(
                    "{first} the {}",
                    plain_str(world, c.id, super::CREATURE, "name").unwrap_or("creature")
                )
            } else {
                first
            };
            Some((
                rank,
                format!(
                    "{n}, in {at}, knows you, and wants a story about {s} ({})",
                    m.said(world, actor)
                ),
                match m.turns_in() {
                    // (Watch 92, the returner: "Fenn (double now)", and not what
                    // Fenn wants; two stories were told for wants an older list
                    // had named.)
                    None => {
                        let about: String = s.trim_matches('"').chars().take(44).collect();
                        format!(
                            "{short} (double now, for {}{})",
                            about.trim_end(),
                            if s.chars().count() > 44 {
                                "\u{2026}"
                            } else {
                                ""
                            }
                        )
                    }
                    Some(ms) => format!("{short} ({})", super::exchange::clock_in(world, ms)),
                },
            ))
        })
        .collect();
    known.sort_by_key(|k| k.0);
    // (Watch 69, three of four: "`leave` and `waiting` list only Wimble as waiting
    // for you… 11 other creatures are not listed." The first in full; the others
    // by name, each with when its meter next turns.)
    if let Some((_, k, _)) = known.first() {
        let rest: Vec<&str> = known.iter().skip(1).take(8).map(|k| k.2.as_str()).collect();
        let more = known.len().saturating_sub(9);
        out.push(if rest.is_empty() {
            k.clone()
        } else {
            format!(
                "{k}; and of the others that know you and want one, each with when its wanted story next pays you double: {}{}",
                rest.join(", "),
                if more > 0 { format!(", and {more} more (`wants`)") } else { String::new() }
            )
        });
    }
    // Midnight, by the world's clock: the slips and the Hellbox's sheet are set new.
    let to_midnight = DAY_MS - now.rem_euclid(DAY_MS);
    let left = super::slips::left_today(world, actor);
    let unread = super::letterform::unread(world, actor);
    out.push(format!(
        "At midnight UTC, in {}, twelve new slips are pinned and a new sheet is set in the Hellbox{}{}",
        combat::human(to_midnight),
        match left {
            0 => " (today's twelve you have answered)".to_string(),
            n => format!(" ({n} of today's you have not answered)"),
        },
        match unread {
            0 => String::new(),
            n => format!(
                "; {n} sheet{} of the Archive's eight you have not read, and they keep",
                if n == 1 { "" } else { "s" }
            ),
        }
    ));
    // The light.
    if super::daynight::on(world) {
        let h = super::daynight::hour(world);
        out.push(if h.dark {
            format!(
                "Dawn in {}: what hunts by night sleeps then, safer and worth half; the sighs and dust devils wake",
                combat::human(h.turn_in_ms)
            )
        } else {
            format!(
                "Dusk in {}: the hollows, revenants and footpads wake then, and are worth whole again; out of doors a light matters",
                combat::human(h.turn_in_ms)
            )
        });
    }
    // The door this name is nearest to being enough for.
    if let Some((n, asks)) = ["shallows", "undertow", "ossuary", "gallery", "oubliette"]
        .iter()
        .filter_map(|k| super::rooms::room_by_key(world, k))
        .filter_map(|r| {
            Some((
                plain_str(world, r, ROOM, "name")?.to_string(),
                super::rooms::gate_of(world, r)?,
            ))
        })
        .filter(|(_, asks)| *asks > level)
        .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
    {
        out.push(format!(
            "The door of {n} is for level {asks:.0} or so, and you are {:.0} short of it",
            // (Watch 68, three of four: "67 now… 54 short of 120". The gap is from
            // the level as it is said.)
            (asks.round() - level.round()).max(1.0)
        ));
    }
    // Ocho (Watch 98, the gate: "one line would do: 'Scholar at 9: you stand at
    // 7'"). What reading is for next.
    if let Some(next) = super::lore::next_said(world, actor) {
        out.push(next);
    }
    out.truncate(6);
    out
}

/// The same, as it is said: the lines, and what the name's level will be tomorrow.
pub fn said(world: &World, actor: &str) -> Option<String> {
    said_with(world, actor, true)
}

/// Whether the overnight fade has been said to `actor` already this visit (D194 a:
/// "say it once a visit"); `waiting`, which is asked for it, says it always.
pub fn fade_said(world: &World, actor: &str) -> bool {
    let visit = find_citizen(world, actor)
        .and_then(|f| super::plain_num(world, f.citizen, super::CITIZEN, "session_at"))
        .unwrap_or(0.0) as i64;
    super::tutorial::note(world, actor, "fade_said").as_i64() == Some(visit)
}

/// D206 a: the bare figure of the overnight fade, for `help fade` and under
/// `chunks`: what a level of five or more comes to by this hour tomorrow, left
/// alone, with what a night's keep puts by counted in.
pub fn figure_said(world: &World, actor: &str) -> Option<String> {
    let f = find_citizen(world, actor)?;
    let (has, then, _) = fade(world, f.window);
    if has < 5.0 {
        return None;
    }
    let then = match super::nightkeep::forecast(world, actor) {
        Some((_, _, kept, left)) if kept - left >= 0.5 => (then - left + kept).max(0.0),
        _ => then,
    };
    Some(format!(
        "Left alone, your level of {has:.0} would be about {then:.0} by this hour tomorrow."
    ))
}

/// Marks the overnight fade as said for this visit.
pub fn mark_fade_said(world: &mut World, actor: &str) {
    let visit = find_citizen(world, actor)
        .and_then(|f| super::plain_num(world, f.citizen, super::CITIZEN, "session_at"))
        .unwrap_or(0.0) as i64;
    super::tutorial::set_note(world, actor, "fade_said", json!(visit));
}

/// What waits, said unasked (at `session`, at the door): the overnight fade is in
/// it once a visit, and marked as said.
pub fn said_once(world: &mut World, actor: &str) -> Option<String> {
    let first = !fade_said(world, actor);
    let out = said_with(world, actor, first);
    if first && out.is_some() {
        mark_fade_said(world, actor);
    }
    out
}

pub fn said_with(world: &World, actor: &str, with_fade: bool) -> Option<String> {
    let f = find_citizen(world, actor)?;
    let lines = waiting(world, actor);
    if lines.is_empty() {
        return None;
    }
    let (has, then, best) = fade(world, f.window);
    // (Watch 64, the gate: four memories shelved to keep them overnight, and "left
    // alone it will be about 0": "it ignores the shelf, and no line says what the
    // shelf is worth tomorrow". The shelf is counted, and to a name with nothing on
    // it the line says what shelving its best would keep.)
    let (shelf, shelf_then, _) = fade(world, f.palace);
    let put_by = super::nightkeep::put_by_now(world, actor);
    let forecast = super::nightkeep::forecast(world, actor);
    let on_shelf = if put_by.as_ref().is_some_and(|p| shelf - p.1 < 0.5) {
        // Only what was just put by is on it: the line below names that.
        String::new()
    } else if shelf >= 0.5 {
        format!(
            " On your shelf: {shelf:.0} now, about {shelf_then:.0} then (a shelved memory counts for no level while it is there; `reminisce <memory>` takes one down)."
        )
    } else {
        String::new()
    };
    // D133 b (David, 12-09): a night's keep. What a kept name will find put by for
    // it, said before it goes; and to a name with nothing of this visit to keep and
    // nothing shelved, what shelving its best would cost and keep, as before.
    let kept_by = match (&put_by, &forecast) {
        (Some((word, v, kept, left)), _) => format!(
            " And one thing is kept for you without your asking: {word}, the best memory of this visit, is stored on your shelf as you go, worth {v:.0} now and about {kept:.0} at this hour tomorrow (left out it would be about {left:.0}); it comes back to your memories with your first command on return."
        ),
        (None, Some((word, v, kept, left))) => format!(
            " And one thing is kept for you without your asking: when you go quiet, {word}, {}, worth {v:.0} now and about {kept:.0} at this hour tomorrow (left out it would be about {left:.0}); it comes back to your memories with your first command on return.",
            if super::nightkeep::again(world, actor) {
                "still the best memory of this visit, will be put on your shelf again, as it was the last time"
            } else {
                "the best memory of this visit, will be put on your shelf"
            }
        ),
        (None, None) if shelf < 0.5 => {
            match best.filter(|(_, v)| *v >= 5.0 && !super::is_passing(world, f.citizen)) {
                Some((id, v)) => {
                    // (Watch 66, two phones: the line was tapped and a quarter of a
                    // level went. The price is the first thing said. Watch 68, the
                    // auditor: "keep about 4… left out about 1" against a level of
                    // "about 0": both figures are now the curves' own.)
                    let vividity = super::plain_num(world, id, CHUNK, "vividity").unwrap_or(0.0);
                    let kept = super::nightkeep::on_shelf(v, vividity, DAY_MS);
                    let left = super::memory::worth_in(world, id, DAY_MS);
                    format!(
                        " `shelve {}` would take your best off your level now, {v:.0} of your {has:.0}, and keep about {kept:.0} of it for this hour tomorrow, where left out it would be about {left:.0}; `reminisce` takes it down again when you are back.",
                        super::called::chunk_word(world, id)
                    )
                }
                None => String::new(),
            }
        }
        (None, None) => String::new(),
    };
    let shelved = format!("{on_shelf}{kept_by}");
    // (Watch 64 and 65: "clear and honest but showed me nothing worth returning for:
    // my level falls to about 1 overnight". A level is what fades. What does not is
    // said beside it: the name, the room, the creatures that hold its stories, what
    // it has learned to make.)
    let mut keeps: Vec<String> = Vec::new();
    if !super::is_passing(world, f.citizen) {
        keeps.push("your name".to_string());
    }
    if let Some(r) = world
        .store
        .of_kind("room")
        .find(|e| e.owner.as_deref() == Some(actor))
    {
        keeps.push(format!(
            // (Watch 67: "dig says the room is half forgotten every 37 minutes;
            // `waiting` says it does not fade overnight". The room stays; how it
            // stands is what slips.)
            "{}, your room (the room stays; how high it stands is what slips, left alone)",
            plain_str(world, r.id, ROOM, "name").unwrap_or("a room")
        ));
    }
    let tellers = world
        .store
        .of_kind("creature")
        .filter(|c| mind::name(world, c.id).is_some() && super::tales::holds_of(world, c.id, actor))
        .count();
    if tellers > 0 {
        // (Watch 88: "the story 1 creature holds of yours, and may tell and the 1
        // making you have learned" read as garbled.)
        keeps.push(if tellers == 1 {
            "a story of yours that one creature holds (and may tell)".to_string()
        } else {
            format!("the stories of yours that {tellers} creatures hold (and may tell)")
        });
    }
    let known = super::lore::known(world, actor).len();
    if known > 0 {
        keeps.push(if known == 1 {
            "the one making you have learned (`lore`)".to_string()
        } else {
            format!("the {known} makings you have learned (`lore`)")
        });
    }
    // (Watch 67, a first text game on a phone: "'What does not fade overnight'
    // comes after four other topics in one wall of text". It is the first thing
    // said, and what fades the last.)
    let kept_said = if keeps.is_empty() || has < 5.0 {
        String::new()
    } else {
        format!(
            "What does not fade overnight: {}. ",
            super::called::listed(&keeps.iter().map(String::as_str).collect::<Vec<_>>())
        )
    };
    // D194 a (David, 12-26): what is KEPT is said first, and once a visit. D206 a
    // (David, 12-29): "keep the rule and say it from the other end". Every seat
    // of nine Watches read "Of your level, 229 now, you keep about 4 by this hour
    // tomorrow" as the reason not to come back ("what is the point of level"),
    // and it was the first line of a phone's `waiting`. What stays is said first
    // (the name, the room, the stories creatures hold, the makings), then that
    // the level is what fades and what an evening does about it, in this visit's
    // own figures; the bare figure is in `help fade` and under `chunks`.
    let more = if super::is_passing(world, f.citizen) {
        "A kept name's shelf keeps more of it: `keep` is free"
    } else {
        "A shelf keeps more of it: `shelve <memory>`"
    };
    let fades = if !with_fade {
        shelved
    } else if has >= 5.0 {
        let then = match &forecast {
            Some((_, _, kept, left)) if kept - left >= 0.5 => (then - left + kept).max(0.0),
            _ => then,
        };
        let how = if then < has * 0.25 {
            "most of it is gone"
        } else if then < has * 0.6 {
            "it is well down"
        } else {
            "it is a little down"
        };
        // What this visit did, where it did enough to be worth the saying.
        let at = super::plain_num(world, f.citizen, super::CITIZEN, "session_at")
            .unwrap_or(world.now().0 as f64) as i64;
        let level0 =
            super::plain_num(world, f.citizen, super::CITIZEN, "session_level").unwrap_or(0.0);
        let here = (world.now().0 - at).max(0);
        let won = if has - level0 >= 5.0 && here >= 5 * 60_000 {
            format!(
                ": this visit took you from {level0:.0} to {has:.0} in {}",
                super::combat::human(here)
            )
        } else {
            String::new()
        };
        format!(
            " Your level is what fades: left alone, {how} by this hour tomorrow, and an evening wins it back{won}. {more} (`help fade` has the figure).{shelved}"
        )
    } else {
        shelved
    };
    let passing = if super::is_passing(world, f.citizen) {
        " (Yours is a passing name: none of this waits for it past an hour of quiet. `keep` makes it yours.)"
    } else {
        ""
    };
    // (Watch 179 and 180, an editor on a phone, twice: "`waiting`: one blob, not
    // clear; want 'Tomorrow: …' first". On a phone: what is kept of the level
    // first (D194 a), then what does not fade, then what waits, a line each and
    // the first three; a wider screen has them all.)
    if super::lean::PHONE.with(|p| p.get()) {
        let mut out: Vec<String> = Vec::new();
        // D206 a: what stays, then what fades.
        if !kept_said.trim().is_empty() {
            out.push(kept_said.trim().to_string());
        }
        if !fades.trim().is_empty() {
            out.push(fades.trim().to_string());
        }
        out.push("Waiting for you:".to_string());
        for l in lines.iter().take(3) {
            out.push(format!("\u{b7} {l}."));
        }
        // (Watch 181, a phone: "'(2 more: a wider screen lists them.)' I have no
        // wider screen.") The rest are behind the page's "more".
        if lines.len() > 3 {
            let rest: Vec<String> = lines
                .iter()
                .skip(3)
                .map(|l| format!("\u{b7} {l}."))
                .collect();
            out.push(format!(
                "{}{}{}",
                super::called::FOLD,
                rest.join("\n"),
                super::called::UNFOLD
            ));
        }
        if !passing.is_empty() {
            out.push(passing.trim().to_string());
        }
        return Some(out.join("\n"));
    }
    Some(format!(
        "{kept_said}What is waiting for you: {}.{fades}{passing}",
        lines.join(". ")
    ))
}

/// What changed while a name was away `away_ms`: said first on its return.
pub fn since(world: &World, actor: &str, away_ms: i64) -> Option<String> {
    let now = world.now();
    let mut out: Vec<String> = Vec::new();
    // A creature whose hour with this name turned while it was gone.
    let mut turned: Vec<String> = Vec::new();
    for e in super::exchange::stories(world).iter().filter(|e| {
        e.kind == super::exchange::STORY
            && e.payload["from"] == json!(actor)
            && e.payload["struck"] != true
            && e.payload["early"] != true
            && e.payload["missed"] != true
    }) {
        let ago = now.since(e.at).0;
        let over = ago - super::exchange::STORY_COOLDOWN_MS;
        if over >= 0 && over < away_ms {
            if let Some(n) = e.payload["creature"]
                .as_u64()
                .and_then(|id| mind::name(world, EntityId(id)))
            {
                if !turned.contains(&n) {
                    turned.push(n);
                }
            }
        }
    }
    if !turned.is_empty() {
        turned.truncate(3);
        out.push(format!(
            "{} hour with you has turned, and a story {} wants pays double again",
            match turned.len() {
                1 => format!("{}'s", turned[0]),
                _ => format!(
                    "{}: each one's",
                    super::called::listed(&turned.iter().map(String::as_str).collect::<Vec<_>>())
                ),
            },
            if turned.len() == 1 { "it" } else { "one" }
        ));
    }
    if now.0.div_euclid(DAY_MS) != (now.0 - away_ms).div_euclid(DAY_MS) {
        out.push("twelve new slips are pinned, and a new sheet is set in the Hellbox".to_string());
    }
    if super::daynight::on(world) {
        let h = super::daynight::hour(world);
        if h.since_ms < away_ms {
            out.push(if h.dark {
                format!(
                    "it is night now, until dawn in {}",
                    combat::human(h.turn_in_ms)
                )
            } else {
                format!(
                    "it is day now, until dusk in {}",
                    combat::human(h.turn_in_ms)
                )
            });
        }
    }
    // R277: a season that began while the name was gone (its bells rang for whoever
    // was in the world that half hour).
    if let Some(s) = super::almanac::began_since(world, away_ms) {
        out.push(s);
    }
    (!out.is_empty()).then(|| format!("Since you left: {}.", out.join("; ")))
}

pub fn register(world: &mut World) {
    world.register(
        CommandSpec::new(
            "disremembered.waiting",
            "What is waiting for you, each thing with its hour: how your room will stand and what it wants, a creature that knows you and when its hour turns, what felled you and holds what it took, when the slips and the day's sheet are set new, the next dusk or dawn, the door you are nearest to being enough for; and what your level will be at this hour tomorrow, left alone. A read. `leave` and `session` close with the same.",
        )
        .allowed(&[ActorKind::Citizen]),
        Box::new(|w: &mut World, ctx, _args: &Args| {
            super::me(w, ctx)?;
            let lines = waiting(w, &ctx.actor);
            Ok(Outcome::new(
                said(w, &ctx.actor).unwrap_or_else(|| "Nothing is waiting yet: a memory won, a story told or a room dug is what waits.".to_string()),
                json!({"waiting": lines}),
            ))
        }),
    );
}
