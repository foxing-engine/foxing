//! D145 (David, 12-13: "d145:a,b,c,d"): other names. Six Watches of the sprint
//! ocho held Fun at seven, and what the seats said an eight wanted was "a way to
//! engage other players". The world had the verbs (a flyting to a face, a want
//! entrusted, the bell, the gate, the echo); nothing said who else was awake or
//! where, and nothing done beside another name paid for the standing by.
//!
//! - **Who is awake** (`company`, and the card in a lull): the names that have
//!   acted in the last ten minutes, where each stands, and what two can do.
//! - **Told in company**: a story a creature pays for, told with another name
//!   standing by, pays the listener half of it and the teller half
//!   over, once an hour a pair.
//! - **A line in another's book** pays the one who wrote it and the one who keeps
//!   it, once a day a book and hand.

use super::{find_citizen, plain_str, ROOM};
use crate::world::World;
use foxing_registry::{ActorKind, Args, CommandError, CommandSpec, Outcome};
use foxing_store::EntityId;
use serde_json::json;

/// A name is awake that has acted this lately.
pub const AWAKE_MS: i64 = 10 * 60_000;
/// A name stands by a telling that has acted this lately.
const BY_MS: i64 = 5 * 60_000;
const HOUR_MS: i64 = 3_600_000;
const DAY_MS: i64 = 86_400_000;
/// A story worth less than this is not shared.
const LEAST_SHARED: f64 = 4.0;
/// What a line in another's book is to the one who wrote it, and to its keeper.
const LINE_WRITER: f64 = 4.0;
const LINE_KEEPER: f64 = 3.0;

/// A name the house runs its own errands under (the Bindery's, which the Docent's
/// answers and the nightly binding are sent as): a tool at work, not somebody
/// about. `FOXING_SERVICE_ACTORS` names them, commas between; unset, it is Bindery.
/// (R287, from 12-05: "the Bindery's citizen is not left remembered at the Threshold
/// after its run"; and Watches 103 to 105: Bindery in `company` as awake, sent a
/// twofold's call, and flyted off the card, three seats.) Such a name is not listed
/// as here or awake, is not counted toward a twofold's coming or told of one, and
/// is not a hearer a story in company pays.
pub fn is_service(name: &str) -> bool {
    let list = std::env::var("FOXING_SERVICE_ACTORS").unwrap_or_else(|_| "Bindery".into());
    list.split(',')
        .any(|n| !n.trim().is_empty() && n.trim().eq_ignore_ascii_case(name))
}

pub struct Awake {
    pub name: String,
    pub room: Option<EntityId>,
    pub room_name: String,
}

/// The other names awake: here, acted in the last ten minutes, and not deaf to `me`.
pub fn awake(world: &World, me: &str) -> Vec<Awake> {
    let mut out: Vec<Awake> = world
        .active_within(AWAKE_MS)
        .into_iter()
        .filter(|n| n != me && !is_service(n))
        .filter_map(|n| {
            let f = find_citizen(world, &n)?;
            if !super::presence::is_here(world, f.citizen)
                || super::moderation::ignores(world, &n, me)
                || super::moderation::ignores(world, me, &n)
            {
                return None;
            }
            let room = super::rooms::room_of(world, f.citizen);
            let room_name = room
                .and_then(|r| plain_str(world, r, ROOM, "name"))
                .unwrap_or("somewhere")
                .to_string();
            Some(Awake {
                name: n,
                room,
                room_name,
            })
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Whether `name` is awake to `me` (a flyting from afar asks this).
pub fn is_awake(world: &World, me: &str, name: &str) -> bool {
    awake(world, me).iter().any(|a| a.name == name)
}

/// "Pnwrens in the Midden, and Gnnuthatchs here with you": the awake, by where.
pub fn where_said(world: &World, me: &str) -> Option<String> {
    let here = find_citizen(world, me).and_then(|f| super::rooms::room_of(world, f.citizen));
    let all = awake(world, me);
    if all.is_empty() {
        return None;
    }
    let parts: Vec<String> = all
        .iter()
        .take(6)
        .map(|a| {
            // (Watch 104, the phone: a dense paragraph, "no per-name buttons", and
            // twelve lines typed.) A line in backticks is a tap on the page.
            if a.room.is_some() && a.room == here {
                format!("{} here with you (`tell {} \"`)", a.name, a.name)
            } else {
                format!(
                    "{} in {} (`where {}` says the way)",
                    a.name, a.room_name, a.name
                )
            }
        })
        .collect();
    let more = match all.len().saturating_sub(6) {
        0 => String::new(),
        n => format!(", and {n} more"),
    };
    Some(format!("{}{more}", parts.join(", ")))
}

/// What two names can do, in a line; the whole of it is `help company`.
pub const TWO_SHORT: &str = "Together: a story told to a creature while one of them stands by pays you both; `flyting <Name> \"<a line>\"` reaches any of them, there or not; a twofold falls only to two. `tell <Name> \"<words>\"` reaches one anywhere and `where <Name>` is the way. `help company` has the rest, with what each pays you as you stand.";

/// What two names can do, at length.
#[allow(dead_code)]
pub const TWO_CAN: &str = "With another name: a story told to a creature while the other stands by pays you both (the listener half of it, the teller half over, once an hour a pair); `flyting <Name> \"<a line of 3 to [[flyting.most_characters]] characters>\"` challenges any name awake, there or not, and both are paid for an answered one; a line in a book another keeps pays writer and keeper once a day (`append \"<a line>\" <the book>`); a creature two names struck pays each the share its own blows took and a fifth over; a want left with a creature you keep is another name's to do (`help entrust`); the Clocktower's bell, the Hollow Way's gate and the Wishing Well's echo each take two (`help bell`); and a twofold, where one stands, falls only to two names whose blows land inside [[twofold.window_minutes|words]] minutes of each other (`help twofold`). `tell <Name> \"<words>\"` reaches a name wherever it stands, and `where <Name>` is the way to it. Every figure a help line gives is before your level sizes it (`help level`).";

/// A story `teller` was paid `face` for was told in `room`: whoever stands by has a
/// half of it, and the teller half over, once an hour a pair (it was a quarter
/// until Watch 103: "a 1 XP stand-by means nothing"). Returns what
/// to say to the teller.
pub fn told(
    world: &mut World,
    teller: &str,
    room: EntityId,
    to: &str,
    face: f64,
) -> Result<Option<String>, CommandError> {
    if face < LEAST_SHARED {
        return Ok(None);
    }
    let now = world.now().0;
    let near: Vec<String> = super::talk::others_here(world, room, teller)
        .into_iter()
        .filter(|n| {
            world.last_active(n).is_some_and(|t| now - t.0 < BY_MS)
                && !super::moderation::ignores(world, n, teller)
        })
        .collect();
    // (Watch 103: a second story with the same names by said nothing, and two
    // seats took it for a fault.) A pair already paid this hour is said.
    let spent: Vec<String> = near
        .iter()
        .filter_map(|n| {
            let at = super::bard::last_did(world, teller, &format!("company:{n}"))?;
            (now - at < HOUR_MS).then(|| {
                format!(
                    "{n} (again in {})",
                    super::combat::human(HOUR_MS - (now - at))
                )
            })
        })
        .collect();
    let spent_said = if spent.is_empty() {
        String::new()
    } else {
        format!(
            " {} stood by too, but a pair is paid for company once an hour: {}.",
            if spent.len() == 1 {
                "One more"
            } else {
                "Others"
            },
            spent.join(", ")
        )
    };
    let by: Vec<String> = near
        .into_iter()
        .filter(|n| {
            !super::bard::last_did(world, teller, &format!("company:{n}"))
                .is_some_and(|at| now - at < HOUR_MS)
        })
        .take(3)
        .collect();
    if by.is_empty() {
        return Ok((!spent_said.is_empty()).then_some(spent_said));
    }
    let curves = super::Curves::from_env();
    let share = (face / 2.0).round().max(1.0);
    let mut said = Vec::new();
    for n in &by {
        let Some(lf) = find_citizen(world, n) else {
            continue;
        };
        let theirs = super::memory::sized_told(world, n, share, false);
        let c = super::memory::earn_chunk(
            world,
            n,
            lf.window,
            &format!("hearing {teller} tell {to} a story"),
            theirs,
            0.5,
            &curves,
        )?;
        super::combat::narrate(
            world,
            n,
            format!(
                "You stood by while {teller} told {to} a story, and you remember the hearing: chunk-{} worth {theirs:.1} XP (a story told in company pays the listener half of it and the teller half over, once an hour a pair; yours told while {teller} stands by does the same)."
            , c.0),
        );
        let Some(tf) = find_citizen(world, teller) else {
            continue;
        };
        let mine = super::memory::sized_told(world, teller, share, false);
        let c = super::memory::earn_chunk(
            world,
            teller,
            tf.window,
            &format!("telling {to} a story with {n} standing by"),
            mine,
            0.5,
            &curves,
        )?;
        super::bard::did(world, teller, &format!("company:{n}"));
        said.push(format!(
            "{n} stood by and has a memory worth {theirs:.1} of the hearing, and you chunk-{} worth {mine:.1} XP over",
            c.0
        ));
    }
    if said.is_empty() {
        return Ok(None);
    }
    Ok(Some(format!(
        " Told in company: {} (once an hour a pair).{spent_said}",
        said.join("; ")
    )))
}

/// `writer` wrote a line in a book `keeper` made or keeps: both remember it, once a
/// day a book and hand. Returns what to say to the writer.
pub fn line_written(
    world: &mut World,
    writer: &str,
    keeper: &str,
    book: EntityId,
    called: &str,
) -> Result<Option<String>, CommandError> {
    if writer == keeper || find_citizen(world, keeper).is_none() {
        return Ok(None);
    }
    let key = format!("line:{}", book.0);
    let now = world.now().0;
    if super::bard::last_did(world, writer, &key).is_some_and(|at| now - at < DAY_MS) {
        return Ok(None);
    }
    let curves = super::Curves::from_env();
    let Some(wf) = find_citizen(world, writer) else {
        return Ok(None);
    };
    let mine = super::memory::sized(world, writer, LINE_WRITER, true);
    let c = super::memory::earn_chunk(
        world,
        writer,
        wf.window,
        &format!("a line written in {keeper}'s {called}"),
        mine,
        0.5,
        &curves,
    )?;
    super::bard::did(world, writer, &key);
    let mut theirs_said = String::new();
    if let Some(kf) = find_citizen(world, keeper) {
        let theirs = super::memory::sized(world, keeper, LINE_KEEPER, true);
        super::memory::earn_chunk(
            world,
            keeper,
            kf.window,
            &format!("a line {writer} wrote in {called}"),
            theirs,
            0.5,
            &curves,
        )?;
        super::combat::narrate(
            world,
            keeper,
            format!("{writer} wrote a line in {called}, which is yours, and you remember it: a memory worth {theirs:.1} XP (once a day a book and hand; `read` the book for the line)."),
        );
        theirs_said = format!(", and {keeper}, whose it is, one worth {theirs:.1}");
    }
    Ok(Some(format!(
        " You remember writing in another's book: chunk-{} worth {mine:.1} XP{theirs_said} (once a day a book).",
        c.0
    )))
}

pub fn register(world: &mut World) {
    // (Watch 104, the gate: "`level` is not a verb, though `help level` is
    // everywhere", and a batch of statements ran nothing for it.)
    world.register(
        CommandSpec::new(
            "disremembered.level",
            "Your level now, and what a memory earned at it comes to: a read.",
        )
        .allowed(&[ActorKind::Citizen]),
        Box::new(|w: &mut World, ctx, _args: &Args| {
            let f = super::me(w, ctx)?;
            let level = super::memory::level(w, f.window);
            let parts = super::memory::sized(w, &ctx.actor, 100.0, false);
            Ok(Outcome::new(
                format!("Your level is {level:.0}: your memories added up as they stand now, so it falls as they fade. A memory earned at this level comes at {parts:.0} parts in 100 of what a line quotes before sizing (`help level` says why; `chunks` lists what you hold)."),
                json!({"level": level, "parts": parts}),
            ))
        }),
    );
    world.register(
        CommandSpec::new(
            "disremembered.company",
            "Who else is awake: the names that have acted in the last ten minutes and where each stands, and what two names can do together. A read.",
        )
        .allowed(&[ActorKind::Citizen]),
        Box::new(|w: &mut World, ctx, _args: &Args| {
            super::me(w, ctx)?;
            let all = awake(w, &ctx.actor);
            let names: Vec<_> = all
                .iter()
                .map(|a| json!({"name": a.name, "room": a.room.map(|r| r.0), "room_name": a.room_name}))
                .collect();
            let said = match where_said(w, &ctx.actor) {
                // (Watch 104, three seats: the same 190 words of rules after the
                // names, every time.) The names, and the rules a line long.
                Some(s) => format!("Awake besides you: {s}. {TWO_SHORT}"),
                None => "No other name has acted in the last ten minutes. A word left with `tell <Name> \"<words>\"` waits for one, and a want left with a creature you keep, or a line in your book, is there when they come. `help company` says what two can do.".to_string(),
            };
            Ok(Outcome::new(said, json!({"awake": names})))
        }),
    );
}

// ---- D145 b: the twofold ------------------------------------------------------
//
// A foe for two. When two names or more are awake and none stands in the world,
// one of the middle kinds comes in from the next room twice the size and holding
// three times as much, and every name awake is told where. It has two hearts: a
// blow that would fell it leaves it at one unless another name's blow landed
// inside the last five minutes. Felled, what it held is shared evenly among the
// names that struck it, as a boss's is.

use super::CREATURE;
use foxing_log::Actor;
use foxing_store::Field;
use std::collections::BTreeMap;

/// The kinds one of which may come in twofold.
const TWOFOLD_KINDS: &[&str] = &["hollow", "revenant", "drowned", "footpad", "lamprey"];
/// How long one name's blow waits for another's.
pub const BLADE_MS: i64 = 5 * 60_000;
/// A call for a second blade goes out this often at most, a creature.
const CALL_MS: i64 = 5 * 60_000;

fn twofold_field(world: &World, creature: EntityId) -> Option<serde_json::Value> {
    match world
        .store
        .entity(creature)?
        .components
        .get(CREATURE)?
        .fields
        .get("twofold")?
    {
        Field::Plain(v) if v.is_object() => Some(v.clone()),
        _ => None,
    }
}

pub fn is_twofold(world: &World, creature: EntityId) -> bool {
    twofold_field(world, creature).is_some()
}

fn set_twofold(world: &mut World, creature: EntityId, v: serde_json::Value) -> Result<(), String> {
    let mut changes = BTreeMap::new();
    changes.insert("twofold".to_string(), Field::Plain(v));
    super::bindery::set_fields(world, Actor::Driver, creature, CREATURE, changes)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// A creature of `kind` has just come into `room`: it may be the world's twofold.
pub fn arrived(
    world: &mut World,
    room: EntityId,
    creature: EntityId,
    kind: &str,
) -> Result<(), String> {
    if !TWOFOLD_KINDS.contains(&kind) {
        return Ok(());
    }
    let awake: Vec<String> = world
        .active_within(AWAKE_MS)
        .into_iter()
        .filter(|n| {
            !is_service(n)
                && find_citizen(world, n)
                    .is_some_and(|f| super::presence::is_here(world, f.citizen))
        })
        .collect();
    if awake.len() < 2 {
        return Ok(());
    }
    let stands = world
        .store
        .of_kind("creature")
        .any(|e| is_twofold(world, e.id));
    if stands || world.roll(2) != 0 {
        return Ok(());
    }
    let num =
        |world: &World, k: &str| super::plain_num(world, creature, CREATURE, k).unwrap_or(0.0);
    let hp = (num(world, "hp") * 2.0).round();
    let xp = (num(world, "xp") * 3.0).round();
    let mut changes = BTreeMap::new();
    changes.insert("hp".to_string(), Field::Plain(json!(hp)));
    changes.insert("max_hp".to_string(), Field::Plain(json!(hp)));
    changes.insert("base_hp".to_string(), Field::Plain(json!(hp)));
    changes.insert("xp".to_string(), Field::Plain(json!(xp)));
    changes.insert(
        "twofold".to_string(),
        Field::Plain(json!({"since": world.now().0, "blades": {}})),
    );
    super::bindery::set_fields(world, Actor::Driver, creature, CREATURE, changes)
        .map_err(|e| e.to_string())?;
    let at = plain_str(world, room, ROOM, "name")
        .unwrap_or("a room")
        .to_string();
    for n in &awake {
        let mine = share_said(world, n, xp, 2);
        super::combat::narrate(
            world,
            n,
            format!(
                "Word goes round: a twofold {kind} has come into {at}. It has two hearts, and falls only to two names whose blows land inside [[twofold.window_minutes|words]] minutes of each other; what it holds, {xp:.0}, is shared evenly among those who struck it ({mine}), and is paid whole whatever the hour's count. It stands until it is felled, and word goes round again when it is. `company` says who else is awake, and `where \"{at}\"` is the way."
            ),
        );
    }
    Ok(())
}

/// What an even share of `held` among `n` comes to for `name`: at most its level plus
/// sixty, and sized by its level (Watch 103: "what it holds, 102, is shared evenly"
/// paid 35, and `look` gave the whole as "to you").
pub fn share_said(world: &World, name: &str, held: f64, n: usize) -> String {
    let Some(f) = find_citizen(world, name) else {
        return "a share is at most a name's level plus sixty, and sized by its level".into();
    };
    let share = (held / n.max(1) as f64).min(super::memory::level(world, f.window) + 60.0);
    let mine = super::memory::sized(world, name, share, false);
    // (Watch 106, all four seats: "about 41 to you" paid 28, a third name having
    // struck; and a share that carried a new name past level 100 unwarned.)
    let level = super::memory::level(world, f.window);
    let third = super::memory::sized(
        world,
        name,
        (held / (n.max(1) + 1) as f64).min(level + 60.0),
        false,
    );
    let leave = if super::combat::sheltered(world, f.citizen)
        && level < 100.0
        && level + mine >= 100.0
    {
        "; and it would carry you past level 100, where a new name's leave ends and what hunts strikes first"
    } else {
        ""
    };
    format!(
        "between two that comes to about {mine:.0} to you as you stand, and about {third:.0} if a third name strikes it too: a share is at most your level plus sixty, and sized by your level{leave}"
    )
}

/// `actor`'s blow has landed on a twofold. It is written down, and the answer is
/// whether another name's blow is fresh enough for this one to fell it.
pub fn blade(world: &mut World, creature: EntityId, actor: &str) -> Result<bool, String> {
    let Some(mut v) = twofold_field(world, creature) else {
        return Ok(true);
    };
    let now = world.now().0;
    let second = v["blades"].as_object().is_some_and(|m| {
        m.iter()
            .any(|(n, at)| n != actor && at.as_i64().is_some_and(|t| now - t < BLADE_MS))
    });
    v["blades"][actor] = json!(now);
    set_twofold(world, creature, v)?;
    Ok(second)
}

/// A lone blow was held at the twofold's last point: what its striker is told, and
/// the call that goes to everyone else awake (once in five minutes a creature).
pub fn held_line(
    world: &mut World,
    creature: EntityId,
    actor: &str,
    kind: &str,
    room: EntityId,
) -> String {
    let now = world.now().0;
    let others = awake(world, actor);
    let mut v = twofold_field(world, creature).unwrap_or_else(|| json!({}));
    let called = v["called_at"].as_i64().is_some_and(|t| now - t < CALL_MS);
    let at = plain_str(world, room, ROOM, "name")
        .unwrap_or("a room")
        .to_string();
    let held = super::plain_num(world, creature, CREATURE, "xp").unwrap_or(0.0);
    let call = if others.is_empty() {
        " No other name has acted in the last ten minutes; it will keep, and it mends as anything does.".to_string()
    } else if called {
        format!(" The call has gone out already ({} awake).", others.len())
    } else {
        let to: Vec<String> = others.iter().map(|a| a.name.clone()).collect();
        super::combat::narrate_many(
            world,
            &to,
            format!("{actor} calls from {at}: a twofold {kind} stands at its last point there and one name cannot fell it. A blow of yours inside five minutes of theirs does, and the {held:.0} it holds is shared evenly between those who struck it. `where {actor}` is the way."),
        );
        v["called_at"] = json!(now);
        let _ = set_twofold(world, creature, v);
        format!(" The call has gone to {}.", to.join(" and "))
    };
    let mine = share_said(world, actor, held, 2);
    format!("It is a twofold, and has two hearts: your blow stills one, and it stands at 1 until another name's blow lands inside five minutes of yours (then the next blow from either fells it, and the {held:.0} it holds is shared evenly: {mine}).{call} `retreat` costs you what any retreat does, the one blow it lands as you turn, and it mends while you wait.")
}

/// (Watch 105, three seats: a name that struck a twofold, or walked to one, heard
/// nothing when it fell; "the twofold vanishing without a word".) Everyone awake
/// who has no share of it is told it fell, to whom, and whether a blow of theirs
/// had gone stale.
pub fn fell(world: &mut World, creature: EntityId, kind: &str, room: EntityId, sharers: &[String]) {
    let blades: Vec<String> = twofold_field(world, creature)
        .and_then(|v| v["blades"].as_object().map(|m| m.keys().cloned().collect()))
        .unwrap_or_default();
    let at = plain_str(world, room, ROOM, "name")
        .unwrap_or("a room")
        .to_string();
    let by = match sharers {
        [one] => one.clone(),
        [a, b] => format!("{a} and {b}"),
        many if many.len() <= 5 => format!(
            "{} and {}",
            many[..many.len() - 1].join(", "),
            many[many.len() - 1]
        ),
        many => format!("{} names", many.len()),
    };
    let told: Vec<String> = world
        .active_within(AWAKE_MS)
        .into_iter()
        .filter(|n| !sharers.contains(n) && !is_service(n) && find_citizen(world, n).is_some())
        .collect();
    for n in told {
        let mine = if blades.contains(&n) {
            " A blow of yours was on it, but it had mended whole since, or you fell: a share is for the blows landed since it was last whole."
        } else {
            ""
        };
        super::combat::narrate(
            world,
            &n,
            format!("Word from {at}: the twofold {kind} has fallen, to {by}.{mine} Another may come when a room of its kind next fills (one stands in the world at a time)."),
        );
    }
}

/// `look`'s line for a twofold standing here.
pub fn look_line(world: &World, room: EntityId) -> Option<String> {
    let c = world
        .store
        .children(room)
        .find(|e| e.kind == "creature" && is_twofold(world, e.id))?;
    let kind = plain_str(world, c.id, CREATURE, "name").unwrap_or("creature");
    let held = super::plain_num(world, c.id, CREATURE, "xp").unwrap_or(0.0);
    Some(format!(
        "One {kind} here is a twofold ({}; its row in `look {kind}` is marked THE TWOFOLD), twice the size of its kind: it falls only to two names whose blows land inside [[twofold.window_minutes|words]] minutes of each other, and the {held:.0} it holds is shared evenly among them (`company` says who is awake).",
        super::mind::as_listed(world, c.id)
    ))
}
