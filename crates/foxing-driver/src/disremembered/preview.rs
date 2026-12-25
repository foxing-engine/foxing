//! A dry run for effect. `check` says whether a message is well-formed; four visitors
//! asked what it would *do*: which room, which creature, what it would cost, and
//! whether the name is free. This walks the statements against the world as it is,
//! without touching it: the room moves with each `travel`, a creature is resolved as
//! the verb would resolve it, a kept name's verb is refused for a passing one, and
//! the name itself is reported as free, kept or passing. An estimate, not a promise:
//! the world may change before the message arrives.
//!
//! The verb table is the registry's, the same one the gate runs: a word the world has
//! no verb for is refused here as it would be there (a dry run once said "ok, runs
//! speak" for a verb the verdict then failed). The cheap preconditions are read too:
//! whether a chunk is yours, whether a room is yours to change, whether the citizen
//! you give to is here. And an ASK is answered as the gate would answer it, since an
//! answer is only a read.

use super::{errand, mind, plain_str, presence, rooms, ROOM};
use crate::gate::AskBinding;
use crate::world::World;
use foxing_registry::{ActorKind, CallContext};
use foxing_store::EntityId;
use serde_json::{json, Value};

/// Verbs a passing name may not use.
const KEPT_ONLY: &[&str] = &[
    "dig", "permit", "welcome", "revoke", "shelve", "pto", "petition", "ward", "unward", "invite",
];

/// What the name is, before any statement: free, kept, or passing.
pub fn name_status(world: &World, actor: &str) -> (String, String) {
    match super::canonical_name(world, actor) {
        None => ("free".into(), format!("{actor} is no one's: the first message under it takes it, and sets its passphrase.")),
        Some(canon) => {
            let f = super::find_citizen(world, &canon);
            let passing = f.is_some_and(|f| super::is_passing(world, f.citizen));
            if passing {
                ("passing".into(), format!("{canon} is someone's passing name, forgotten an hour after it goes quiet; with its passphrase it is yours, else choose another."))
            } else {
                ("kept".into(), format!("{canon} is someone's kept name; with its passphrase it is yours, else choose another."))
            }
        }
    }
}

/// One line per DO: what it would do, or why it would be refused; and the header
/// faults the gate would refuse the whole message for (FROM not the actor, TO not this
/// world), which the checker alone does not see.
#[cfg(test)]
pub fn run(world: &World, actor: &str, passing: bool, msg: &foxing_clear::Message) -> Value {
    run_checked(world, actor, passing, msg, None)
}

/// The dry run, with the checker's verdict and rule ids on top: a message the checker
/// fails is refused whole, whatever the statements would have done. (`run`, without
/// them, is the tests' shorthand.)
pub fn run_checked(
    world: &World,
    actor: &str,
    passing: bool,
    msg: &foxing_clear::Message,
    checked: Option<(&str, &[String])>,
) -> Value {
    let statements = &msg.statements;
    let mut header: Vec<String> = Vec::new();
    if let Some((verdict, rules)) = checked {
        // (As the gate: a QUERY whose only fault is a question with no pattern is
        // answered for the rest.)
        let asks_fault_only = msg.field("INTENT") == Some("QUERY")
            && rules.iter().all(|r| r.starts_with("CL-A2"))
            && statements
                .iter()
                .any(|s| s.r#type.as_deref() == Some("ASK") && s.pattern.is_some());
        if verdict != "PASS" && !asks_fault_only {
            header.push(format!(
                "the checker's verdict is {verdict} ({}): the gate refuses the whole message and charges a quarter",
                rules.join(", ")
            ));
        }
    }
    let from = msg.field("FROM").unwrap_or("");
    if from != actor {
        header.push(format!(
            "FROM is {from:?} and the actor is {actor:?}: the gate acts only on messages whose FROM is the authenticated sender"
        ));
    }
    let to = msg.field("TO").unwrap_or("");
    if to != world.id.0 {
        header.push(format!(
            "TO is {to:?} and this world is {:?}: the gate refuses a message addressed elsewhere",
            world.id.0
        ));
    }
    let (status, status_line) = name_status(world, actor);
    let existing = super::canonical_name(world, actor).and_then(|c| super::find_citizen(world, &c));
    // A passing name that exists stays passing; a kept one ignores the flag.
    let passing = match &existing {
        Some(f) => super::is_passing(world, f.citizen),
        None => passing,
    };
    let mut room = existing
        .as_ref()
        .and_then(|f| rooms::room_of(world, f.citizen))
        .or_else(|| rooms::landing(world, None));
    let mut lines: Vec<Value> = Vec::new();
    let mut refused = 0usize;
    // The walk this message makes: a dig opens an exit the world does not have yet
    // (to a room that is not there yet, numbered from the top), and `back` is the
    // room the walk just left. A room maker's build message of a dozen steps read
    // as refused from the second step, and was sent blind.
    let mut dug: std::collections::BTreeMap<
        EntityId,
        std::collections::BTreeMap<String, EntityId>,
    > = Default::default();
    let mut dug_names: std::collections::BTreeMap<EntityId, String> = Default::default();
    // The trail as the world keeps it (R1): a stack, popped by `back`, pushed by a
    // step forward; a dug room's way out is a door like any other (R84).
    let mut trail: Vec<EntityId> = world.came_from(actor).into_iter().collect();
    let mut next_virtual = u64::MAX - 1;
    let mut fed: std::collections::BTreeMap<u64, f64> = Default::default();
    let ctx = CallContext {
        actor: actor.to_string(),
        kind: ActorKind::Citizen,
    };
    // A chunk of the actor's, by id, wherever it sits: what the verbs that take one
    // would find.
    let my_chunk = |arg: &str| -> Result<EntityId, String> {
        // (Watch 66, the gate: the dry run said "'madder' is not a chunk id" and
        // the real `shelve madder` worked. A memory is named by its word here too.)
        let id: u64 = match arg.trim().trim_start_matches("chunk-").parse::<u64>() {
            Ok(id) => id,
            Err(_) => super::find_citizen(world, actor)
                .and_then(|f| super::called::find_chunk(world, arg.trim(), &[f.window, f.palace]))
                .map(|c| c.0)
                .ok_or_else(|| {
                    format!("'{arg}' is not a memory of yours, by its word or its number; chunks shows yours")
                })?,
        };
        let e = world
            .store
            .entity(EntityId(id))
            .ok_or_else(|| format!("there is no chunk {id}"))?;
        if e.kind != "chunk" || e.owner.as_deref() != Some(actor) {
            return Err(format!("chunk {id} is not yours"));
        }
        Ok(EntityId(id))
    };
    for st in statements
        .iter()
        .filter(|s| matches!(s.r#type.as_deref(), Some("DO") | Some("ASK")))
    {
        if st.r#type.as_deref() == Some("ASK") {
            // (Watch 78, the gate: the dry run said "answers: the way to the Wishing
            // Well is 9 steps" of a question beside commands, and the world then
            // said it "was not answered, because a REQUEST runs actions only". The
            // dry run says what the world will.)
            let request = msg.header.iter().any(|(k, v)| {
                k.eq_ignore_ascii_case("INTENT") && v.trim().eq_ignore_ascii_case("REQUEST")
            });
            // Answered as the gate would answer it: an answer is only a read.
            let (ok, what) = if request {
                (
                    false,
                    "not answered: a REQUEST runs actions only. Ask it in a message of its own whose INTENT is QUERY".to_string(),
                )
            } else if st.pattern.is_none() {
                (
                    false,
                    "refused: matches no question pattern, so the gate cannot compile it"
                        .to_string(),
                )
            } else {
                let mut report = crate::gate::Report::new(&world.id.0, actor, None);
                if super::ask::Asks.answer(world, actor, st, &mut report) {
                    let answers: Vec<String> = report
                        .lines
                        .iter()
                        .filter_map(|l| match l {
                            crate::gate::Line::Fact { text, .. } => Some(text.clone()),
                            _ => None,
                        })
                        .collect();
                    (true, format!("answers: {}", answers.join("; ")))
                } else {
                    (
                        false,
                        "refused: matches a pattern this world does not answer yet".to_string(),
                    )
                }
            };
            if !ok {
                refused += 1;
            }
            lines.push(json!({"statement": st.index, "verb": "ASK", "ok": ok, "what": what}));
            continue;
        }
        let verb = st.verb.clone().unwrap_or_default();
        // The arguments as the gate itself hands them on: bare words that stand
        // together come as one, and where a verb takes a memory its word is taken
        // apart from its neighbor. (Watch 72, the gate: `dig gnook holly \"Candle
        // Nook\"` was refused dry as "'Candle Nook' is not a memory of yours" and
        // dug when sent; Watch 71: "'maple tallow candle' is not a memory".)
        let bare: Vec<bool> = st
            .args
            .iter()
            .map(|a| a.get("kind").and_then(Value::as_str) == Some("ref"))
            .collect();
        let args: Vec<String> = super::called::unmerge(
            world,
            &verb,
            crate::gate::compile_arguments(&st.args),
            &bare,
        )
        .into_iter()
        .map(|v| match v {
            Value::String(s) => s,
            Value::Null => String::new(),
            v => v.to_string(),
        })
        .collect();
        // `remember <memory> here` is the bare verb: the room (Watch 74: "no here in
        // The Bittern Reeds", three times, of the line the card had offered).
        let args: Vec<String> = if verb.eq_ignore_ascii_case("remember")
            && args.get(1).is_some_and(|a| {
                matches!(
                    a.trim().to_lowercase().as_str(),
                    "here" | "room" | "this room" | "the room"
                )
            }) {
            args.into_iter().take(1).collect()
        } else {
            args
        };
        let arg = |i: usize| args.get(i).cloned().unwrap_or_default();
        let room_name_in = |dn: &std::collections::BTreeMap<EntityId, String>,
                            r: Option<EntityId>| {
            r.and_then(|r| {
                dn.get(&r)
                    .map(|n| format!("{n} (not dug yet)"))
                    .or_else(|| plain_str(world, r, ROOM, "name").map(str::to_string))
            })
            .unwrap_or_else(|| "nowhere".to_string())
        };
        // The room's exits as the walk sees them: the world's, and this message's digs.
        let exits_now_in = |dg: &std::collections::BTreeMap<
            EntityId,
            std::collections::BTreeMap<String, EntityId>,
        >,
                            dn: &std::collections::BTreeMap<EntityId, String>,
                            r: EntityId| {
            let mut e = if dn.contains_key(&r) {
                Default::default()
            } else {
                rooms::exits_of(world, r)
            };
            if let Some(d) = dg.get(&r) {
                e.extend(d.iter().map(|(k, v)| (k.clone(), *v)));
            }
            e
        };
        let spec = world.registry.resolve(&verb);
        let (ok, what) = if spec.is_none() {
            (
                false,
                // (Watch 79, the gate: the dry run said only this of `make`, and
                // the world's own refusal went on to "Did you mean `craft`?".)
                match crate::gate::MEANT.iter().find(|(said, _)| *said == verb) {
                    Some((_, m)) => format!("refused: {verb} is not a verb this world runs. Did you mean `{m}`? (`commands` lists them)"),
                    None => format!("refused: {verb} is not a verb this world runs; `commands` lists them"),
                },
            )
        } else if spec.is_some_and(|s| !s.allowed.contains(&ActorKind::Citizen)) {
            (
                false,
                format!("refused: {verb} is the operator's, not a citizen's"),
            )
        } else if spec.is_some_and(|s| args.len() > s.params.len()) {
            (
                false,
                format!(
                    "refused: {verb} takes {} argument{}; the DO gives {}",
                    spec.map(|s| s.params.len()).unwrap_or(0),
                    if spec.map(|s| s.params.len()) == Some(1) {
                        ""
                    } else {
                        "s"
                    },
                    args.len()
                ),
            )
        } else if let Some(missing) = spec.and_then(|s| {
            let need = s.params.iter().filter(|p| p.required).count();
            (args.len() < need).then(|| {
                s.params
                    .iter()
                    .filter(|p| p.required)
                    .skip(args.len())
                    .map(|p| p.name.clone())
                    .collect::<Vec<_>>()
            })
        }) {
            // The checker fails this on CL-I6; the dry run once said "ok, runs take"
            // for a bare `take` the verdict then refused.
            // R201: in the gate's words and count (`tell` with a name and no text
            // read "needs an argument (text)" here and "needs 2" at the gate).
            let all: Vec<String> = spec
                .map(|s| {
                    s.params
                        .iter()
                        .filter(|p| p.required)
                        .map(|p| p.name.clone())
                        .collect()
                })
                .unwrap_or_default();
            (
                false,
                format!(
                    "refused: {verb} needs {} argument{} ({}); the DO gives {} (missing: {})",
                    all.len(),
                    if all.len() == 1 { "" } else { "s" },
                    all.join(", "),
                    args.len(),
                    missing.join(", ")
                ),
            )
        } else if passing && KEPT_ONLY.contains(&verb.as_str()) {
            (
                false,
                format!("refused: {verb} is a kept name's; keep first"),
            )
        } else {
            match verb.as_str() {
                "look" => (true, format!("shows {}", room_name_in(&dug_names, room))),
                "dig" if room.is_some() => {
                    let here = room.unwrap_or(EntityId(0));
                    let exit = arg(0).to_ascii_lowercase();
                    let here_name = room_name_in(&dug_names, room);
                    let taken =
                        exit.is_empty() || exits_now_in(&dug, &dug_names, here).contains_key(&exit);
                    if taken {
                        (
                            false,
                            format!("refused: {here_name} already has an exit {exit}"),
                        )
                    } else {
                        let id = EntityId(next_virtual);
                        next_virtual -= 1;
                        let name = if arg(2).is_empty() {
                            "An Unnamed Digging".to_string()
                        } else {
                            arg(2)
                        };
                        dug.entry(here).or_default().insert(exit.clone(), id);
                        dug.entry(id)
                            .or_default()
                            .insert(super::building::opposite_of(&exit).to_string(), here);
                        dug_names.insert(id, name.clone());
                        match my_chunk(&arg(1)) {
                            Err(why) if !dug_names.contains_key(&here) => {
                                (false, format!("refused: {why}"))
                            }
                            _ => (
                                true,
                                format!(
                                    "digs {exit} from {here_name} to {name}, if the room allows it"
                                ),
                            ),
                        }
                    }
                }
                "travel" => match room.map(|r| exits_now_in(&dug, &dug_names, r)) {
                    Some(exits) => {
                        // (Watch 70, the gate: the stop said "`travel north anyway`
                        // goes in", and the dry run of it, "no exit north anyway".)
                        let typed = arg(0);
                        let anyway = arg(1).trim() == "anyway" || typed.trim().ends_with(" anyway");
                        let dest = typed
                            .trim()
                            .trim_end_matches("anyway")
                            .trim()
                            .trim_matches('"')
                            .to_string();
                        let dest = if dest.is_empty() { typed.clone() } else { dest };
                        let retrace = dest == "back"
                            && trail
                                .last()
                                .is_some_and(|from| exits.values().any(|to| to == from));
                        match if retrace {
                            trail.last().copied()
                        } else {
                            exits.get(&dest).copied()
                        } {
                            // R370: the gate for two, shut, as `travel` finds it.
                            Some(to)
                                if room
                                    .and_then(|r| super::pairs::bars(world, r, to))
                                    .is_some() =>
                            {
                                (
                                    false,
                                    "refused: the gate in the east bank is shut; two names open it, one at each of its locks (`take key` at the Picnic That Waited and at the Lookout)".to_string(),
                                )
                            }
                            // R212, what was left of the dry run against the gate: a
                            // nineteen-statement message was tried against it 12-10, and
                            // "goes up to The Mezzanine" was said of a door for level 50
                            // to a name of level 12, where the world stops the step and
                            // gives the word that goes on. One step is asked as a walk is.
                            Some(_)
                                if !anyway
                                    && !retrace
                                    && existing
                                        .as_ref()
                                        .and_then(|f| {
                                            rooms::first_stop(
                                                world,
                                                f.citizen,
                                                f.window,
                                                room?,
                                                std::slice::from_ref(&dest),
                                            )
                                        })
                                        .is_some() =>
                            {
                                let stop = existing.as_ref().and_then(|f| {
                                    rooms::first_stop(
                                        world,
                                        f.citizen,
                                        f.window,
                                        room?,
                                        std::slice::from_ref(&dest),
                                    )
                                });
                                let (at_name, need) = stop.unwrap_or_default();
                                let level = existing
                                    .as_ref()
                                    .map(|f| super::memory::level(world, f.window))
                                    .unwrap_or(0.0);
                                (
                                    false,
                                    if need > 0.0 {
                                        format!("refused: the door of {at_name} is for level {need:.0} or so, and yours is {level:.0}; it stops a first step and says so, and `travel {dest} anyway` goes in. You would still stand in {}, and of the lines after this one only reads would run", room_name_in(&dug_names, room))
                                    } else {
                                        format!("refused: {at_name} is hunted, and is not a room for you as you stand; the step is stopped once, and `travel {dest} anyway` goes in. You would still stand in {}, and of the lines after this one only reads would run", room_name_in(&dug_names, room))
                                    },
                                )
                            }
                            Some(to) => {
                                match trail.iter().rposition(|r| *r == to) {
                                    Some(i) => trail.truncate(i),
                                    None => {
                                        if let Some(r) = room {
                                            trail.push(r);
                                        }
                                    }
                                }
                                room = Some(to);
                                (
                                    true,
                                    format!(
                                        "{} to {}",
                                        rooms::went(&dest)
                                            .trim_end_matches('.')
                                            .replacen("You go", "goes", 1)
                                            .replacen("You take", "takes", 1),
                                        room_name_in(&dug_names, Some(to))
                                    ),
                                )
                            }
                            // R283 (the thirty-eighth Watch: "`travel \"The
                            // Orchard\"` is not found"): the room stood in, by its
                            // name or a part of it, is refused as the walk itself
                            // refuses it, and not as an exit that is missing.
                            None if room.is_some()
                                && super::atlas::room_named(world, &dest) == room =>
                            {
                                (
                                    false,
                                    format!(
                                        "refused: {} is where the name already stands",
                                        room_name_in(&dug_names, room)
                                    ),
                                )
                            }
                            // H16: a room's name walks the way to it. The dry run
                            // said "no exit Shallows" of a walk the gate would take.
                            None if room.is_some()
                                && super::atlas::room_named(world, &dest)
                                    .filter(|t| Some(*t) != room)
                                    .and_then(|t| {
                                        // The way the gate would walk it: the least
                                        // hunted of the shortest (the dry run said
                                        // "east, north, north, up" of a walk that
                                        // went by the Lane).
                                        gate_way(
                                            world,
                                            existing.as_ref().map(|f| f.citizen),
                                            room?,
                                            t,
                                        )
                                    })
                                    .is_some_and(|p| !p.is_empty()) =>
                            {
                                let target = super::atlas::room_named(world, &dest);
                                let path = target
                                    .and_then(|t| {
                                        // The way the gate would walk it: the least
                                        // hunted of the shortest (the dry run said
                                        // "east, north, north, up" of a walk that
                                        // went by the Lane).
                                        gate_way(
                                            world,
                                            existing.as_ref().map(|f| f.citizen),
                                            room?,
                                            t,
                                        )
                                    })
                                    .unwrap_or_default();
                                // (Watch 70, the gate: "dry run said ok for the walk
                                // and the echo, but the walk stopped: The Stile is for
                                // names of about level 75, and yours is 27"; three
                                // testers had been told by then that the echo was
                                // begun.) The first door or hunted room that would
                                // stop this name, as the card's walk is told it.
                                let stop = existing.as_ref().filter(|_| !anyway).and_then(|f| {
                                    rooms::first_stop(world, f.citizen, f.window, room?, &path)
                                });
                                if let Some((at_name, need)) = stop {
                                    // Where the walk would leave the name standing.
                                    let mut at = room;
                                    for step in &path {
                                        let next = at.and_then(|r| rooms::exits_of(world, r).get(step).copied());
                                        if next.is_some_and(|n| plain_str(world, n, super::ROOM, "name") == Some(at_name.as_str())) {
                                            // A door and a room not for this name stop
                                            // the step before them; a hunter's notice
                                            // stops the walk in its own room. (Watch
                                            // 71: the dry run stood one room short.)
                                            if need < 0.0 {
                                                at = next;
                                            }
                                            break;
                                        }
                                        at = next;
                                    }
                                    let stood = room_name_in(&dug_names, at);
                                    let from_here = if at == room {
                                        "does not set out".to_string()
                                    } else {
                                        format!("gets as far as {stood} and stops")
                                    };
                                    let room_before = room;
                                    if let (Some(r), true) = (room, at != room) {
                                        trail.push(r);
                                    }
                                    room = at;
                                    let level = existing
                                        .as_ref()
                                        .map(|f| super::memory::level(world, f.window))
                                        .unwrap_or(0.0);
                                    // (Watch 80, the gate: "a dry run of a walk
                                    // that does set out part way is marked
                                    // refused".)
                                    let short = if at == room_before { "refused" } else { "stops short" };
                                    (
                                        false,
                                        if need > 0.0 {
                                            format!("{short}: the walk toward {} {from_here}: the door of {at_name} is for level {need:.0} or so, and yours is {level:.0}. `travel \"{dest}\" anyway` walks on through it; you would still stand in {stood}, and of the lines after this one only reads would run", room_name_in(&dug_names, target))
                                        } else {
                                            format!("{short}: the walk toward {} {from_here}: {at_name} is hunted{}. `travel \"{dest}\" anyway` walks on through, at a blow from each hunter in a room passed; you would still stand in {stood}, and of the lines after this one only reads would run", room_name_in(&dug_names, target), if need < 0.0 { ", and a walk stops where something notices" } else { ", and is not a room for you as you stand" })
                                        },
                                    )
                                } else {
                                // Said with `anyway`: what the rooms ahead would
                                // cost, as the stop of a walk sums it. (Watch 71,
                                // the gate: "the dry run of `travel X anyway` says
                                // it walks on, and names no blow".)
                                // (Watch 79, the gate, in the Drowned Wing: the dry
                                // run said "ok walks east (Reading Pool), east" of a
                                // walk the world refused at the water.) Where the
                                // walk would meet a room under water from a dry one.
                                let wet = {
                                    let mut at = room;
                                    let mut found = None;
                                    for step in &path {
                                        let next = at.and_then(|r| rooms::exits_of(world, r).get(step).copied());
                                        if let (Some(h), Some(n)) = (at, next) {
                                            if super::tide::flooded(world, n) && !super::tide::flooded(world, h) {
                                                found = Some((at, step.clone(), room_name_in(&dug_names, Some(n))));
                                                break;
                                            }
                                        }
                                        at = next;
                                    }
                                    found
                                };
                                let start = room;
                                let cost = match (&existing, room) {
                                    (Some(f), Some(r)) if anyway => {
                                        let (n, sum) = rooms::anyway_sum(world, actor, f.citizen, r, &path);
                                        if n == 0 && sum.starts_with("Nothing that hunts on this way strikes you") {
                                            format!(". Said with `anyway`: {}", sum.replacen("Nothing", "nothing", 1))
                                        } else if n == 0 {
                                            ". Said with `anyway`: nothing hunts in a room on this way now".to_string()
                                        } else {
                                            format!(". Said with `anyway`, as the rooms stand now: {sum}")
                                        }
                                    }
                                    _ => String::new(),
                                };
                                // The rooms passed, as the walk itself says them.
                                let mut at = room;
                                let path: Vec<String> = path
                                    .iter()
                                    .enumerate()
                                    .map(|(i, step)| {
                                        at = at.and_then(|r| {
                                            rooms::exits_of(world, r).get(step).copied()
                                        });
                                        match at {
                                            Some(r) if i + 1 < path.len() => format!(
                                                "{step} ({})",
                                                room_name_in(&dug_names, Some(r))
                                                    .trim_start_matches("The ")
                                            ),
                                            _ => step.clone(),
                                        }
                                    })
                                    .collect();
                                if let Some(r) = room {
                                    trail.push(r);
                                }
                                room = target;
                                if let Some((stood, step, name)) = wet {
                                    room = stood;
                                    (
                                        false,
                                        format!(
                                            "{}: the walk toward {} {}: the next room ({step}: {}) is under water now. `travel {step}` goes in all the same, and the Tide Table at the Wrack Line says when it clears. Of the lines after this one only reads would run, from where it stops",
                                            if stood == start { "refused" } else { "stops short" },
                                            room_name_in(&dug_names, target),
                                            if stood == start { "does not set out".to_string() } else { format!("gets as far as {} and stops", room_name_in(&dug_names, stood)) },
                                            name.trim_start_matches("The "),
                                        ),
                                    )
                                } else {
                                (
                                    true,
                                    format!(
                                        "walks {} to {}, if the way is one you remember or the signs give, and nothing stops it ({}a fight, a door that asks a word{}){cost}",
                                        path.join(", "),
                                        room_name_in(&dug_names, target),
                                        if anyway { "" } else { "a hunter in a room on the way, " },
                                        if anyway { "" } else { " or a level" }
                                    ),
                                )
                                }
                                }
                            }
                            None => (
                                false,
                                format!(
                                    "refused: no exit {} from {}; exits: {}",
                                    dest,
                                    room_name_in(&dug_names, room),
                                    exits
                                        .iter()
                                        .map(|(via, to)| format!(
                                            "{via} ({})",
                                            room_name_in(&dug_names, Some(*to))
                                        ))
                                        .collect::<Vec<_>>()
                                        .join(", ")
                                ),
                            ),
                        }
                    }
                    None => (false, "refused: no room to leave".into()),
                },
                "story" | "tell" | "attack" | "remember"
                    if !arg(if verb == "remember" { 1 } else { 0 }).is_empty()
                        || verb == "attack" =>
                {
                    let who = if verb == "remember" { arg(1) } else { arg(0) };
                    // (Watch 173, the gate: `attack crooked hourhand anyway`, "refused:
                    // no crooked hourhand anyway in The Stopped Clocktower", and it ran.)
                    let who = if verb == "attack" {
                        // (Watch 175: `attack anyway`, "refused: no anyway in The Ossuary".)
                        if who.trim() == "anyway" {
                            String::new()
                        } else {
                            who.strip_suffix(" anyway").unwrap_or(&who).trim().to_string()
                        }
                    } else {
                        who
                    };
                    let found = room.and_then(|r| mind::find_here(world, r, &who));
                    // C1: the Reading Bench at the Postern, once a name.
                    let at_bench = verb == "story"
                        && super::exchange::is_bench(&who)
                        && room.is_some_and(|r| {
                            super::plain_str(world, r, super::ROOM, "key") == Some(rooms::POSTERN)
                        });
                    match (verb.as_str(), found) {
                        _ if at_bench => {
                            // (Watch 155: five `story bench` lines, "1..5. ok", and
                            // four refused.) The bench told earlier in this message
                            // has heard its one.
                            if existing
                                .as_ref()
                                .is_some_and(|f| super::exchange::bench_heard(world, f.citizen))
                                || lines.iter().any(|l| {
                                    l["ok"] == true
                                        && l["what"]
                                            .as_str()
                                            .is_some_and(|w| w.starts_with("tells the Reading Bench"))
                                })
                            {
                                (
                                    false,
                                    "refused: the bench has heard your one story".to_string(),
                                )
                            } else {
                                (true, "tells the Reading Bench a first story, if it is [[story.least_words|words]] different words".to_string())
                            }
                        }
                        // R370: the echo takes half a story, and no blow or memory.
                        ("story", Some(c)) if super::pairs::is_echo(world, c) => {
                            super::pairs::would_voice(world, actor, &arg(1))
                        }
                        // (Watch 74: "no lamplighter in the Keeper's Loft", of a
                        // blow the world refuses for what a lamplighter is, wherever
                        // it is.)
                        ("attack", _)
                            if super::antics::is_walker(
                                who.trim().trim_start_matches("the ").to_lowercase().as_str(),
                            ) =>
                        {
                            (
                                false,
                                format!("refused: the {} is about its round and is not fought", who.trim().trim_start_matches("the ")),
                            )
                        }
                        ("attack", _)
                            if super::tending::is_resident_kind(
                                who.trim().trim_start_matches("the ").to_lowercase().as_str(),
                            ) =>
                        {
                            (
                                false,
                                format!("refused: the {} belongs to the room, and is not fought", who.trim().trim_start_matches("the ")),
                            )
                        }
                        ("attack", Some(c)) if super::pairs::is_echo(world, c) => (
                            false,
                            "refused: the echo is a voice down a well, and is not fought; it takes a story in two voices (`story echo \"…\"`)".to_string(),
                        ),
                        ("remember", Some(c)) if super::pairs::is_echo(world, c) => (
                            false,
                            "refused: the echo keeps no memory; what is given it comes back up the chain".to_string(),
                        ),
                        // (Watch 114, the gate: a story of nine words was "ok… worth
                        // double" in the dry run and refused at a quarter when sent.)
                        ("story", Some(c))
                            if mind::name(world, c).is_some()
                                && super::exchange::distinct_words(&arg(1)) < super::exchange::MIN_WORDS =>
                        {
                            (
                                false,
                                format!(
                                    "refused: a story is at least [[story.least_words|words]] different words, and that was {}",
                                    super::exchange::distinct_words(&arg(1))
                                ),
                            )
                        }
                        ("story", Some(c)) => match mind::name(world, c) {
                            // R212: inside its hour with the teller the gate still hears
                            // the story it wants (once, at plain pay) and one that
                            // carries its word. The dry run says the first, and of the
                            // second only that it cannot say: a free yes would be a
                            // free guess.
                            // D132 a: by the one meter (a first story weighed free
                            // opens the next, and this had not heard of it).
                            // (Watch 110, the gate: the dry run of a near-copy said
                            // "heard once, at plain pay" and the telling paid nothing.)
                            // A story it holds whole of this name's is said so first.
                            Some(_) if super::tales::holds_whole(world, c, actor, &arg(1)) => (
                                true,
                                format!(
                                    "tells {} a story it already holds whole of yours (this one, or one sharing two words in three with it): it keeps the telling five days more and pays nothing, and no hour of its listening is spent (unless it carries its hidden word, which a dry run does not say)",
                                    mind::display(world, c)
                                ),
                            ),
                            Some(_)
                                if matches!(
                                    super::exchange::meter(world, actor, c),
                                    super::exchange::Meter::Plain(_) | super::exchange::Meter::Nothing(_)
                                ) =>
                            {
                                let who = mind::display(world, c);
                                if errand::wants_story(world, c, &arg(1)) {
                                    if super::exchange::heard_early_this_hour(world, actor, c) {
                                        (false, format!("refused: {who} has heard the story it wants from you inside this hour already; another waits for the hour to turn"))
                                    } else {
                                        (true, format!("tells {who} the story it wants, inside its hour with you: heard once, at plain pay"))
                                    }
                                } else {
                                    if !super::secret::would_strike_any(world, actor, c) {
                                    // (Watch 175, the gate: "heard if it has the word";
                                    // the world: "its hidden words are yours already".)
                                    (false, format!("refused: inside {who}'s hour with you only a story with its want's own words is heard (`wants` has them), and its hidden words are yours already"))
                                } else {
                                    (true, format!("inside {who}'s hour with you: heard only if it carries its word, which a dry run does not say; if not, refused at a quarter; it is weighed as a try at the word only when three minutes have passed since your last weighed one"))
                                }
                                }
                            }
                            // (Watch 69, the gate: "the dry run for Gedder said 'the
                            // one it wants, worth double'. `wants` and the room said
                            // 'from anyone: nothing until 20:41 UTC'. The real story
                            // was refused": the dry run reads the meter too.)
                            Some(_)
                                if matches!(
                                    super::exchange::meter(world, actor, c),
                                    super::exchange::Meter::Full(_)
                                ) =>
                            {
                                let who = mind::display(world, c);
                                (
                                    false,
                                    format!(
                                        "refused unless it carries {who}'s word, which a dry run does not say: {}",
                                        super::exchange::meter(world, actor, c).said(world, actor)
                                    ),
                                )
                            }
                            Some(_) => {
                                let wanted = errand::wants_story(world, c, &arg(1));
                                let heard = super::exchange::heard_lately(world, c, &arg(1));
                                // Not the one wanted: say what it listens for, so the
                                // next draft can be.
                                let listens = errand::of(world, c)
                                    .filter(|e| e.story.is_some())
                                    .map(|e| e.keywords.join(", "));
                                (
                                    true,
                                    format!(
                                        "tells {} a story{}{}",
                                        mind::display(world, c),
                                        if wanted {
                                            ": it carries the words it listens for, so it should be taken for the one it wants, worth double".to_string()
                                        } else if let Some(k) = listens {
                                            format!(", not the one it wants (it listens for {k})")
                                        } else {
                                            String::new()
                                        },
                                        if heard > 0 {
                                            format!("; it has heard {heard} much like it this hour, so this one pays {}", if heard == 1 { "half" } else { "less than half" })
                                        } else {
                                            String::new()
                                        }
                                    ),
                                )
                            }
                            // C2: a thing of the Reading Rooms is fought by a telling.
                            None if super::plain_str(world, c, super::CREATURE, "name")
                                .is_some_and(super::reading::is_told) =>
                            {
                                match super::find_citizen(world, actor) {
                                    None => (false, "refused: log in first".to_string()),
                                    Some(f) => match super::reading::weigh(world, &f, c, &arg(1)) {
                                        Ok(t) => (
                                            true,
                                            format!(
                                                "a telling of the {}: lands for {:.0} as the world stands ({} word{} it has not heard); it strikes back{}",
                                                t.of,
                                                t.damage,
                                                t.new_words,
                                                if t.new_words == 1 { "" } else { "s" },
                                                if t.back > 0.0 {
                                                    format!(", {:.0} harder for repeated words ({})", t.back, t.marked.join(", "))
                                                } else {
                                                    String::new()
                                                }
                                            ),
                                        ),
                                        Err(why) => (false, format!("refused: {why}")),
                                    },
                                }
                            }
                            None => (
                                false,
                                format!(
                                    "refused: the {} has no name to listen with",
                                    mind::display(world, c)
                                ),
                            ),
                        },
                        ("tell", Some(c)) => {
                            let word = world
                                .store
                                .of_kind("creature")
                                .filter(|e| errand::heard(world, e.id, actor))
                                .filter_map(|e| errand::of(world, e.id))
                                .any(|e| {
                                    e.word_to.as_deref().is_some_and(|t| {
                                        Some(t.to_lowercase())
                                            == mind::name(world, c).map(|n| n.to_lowercase())
                                    }) && e.word.as_deref().is_some_and(|w| {
                                        arg(1).to_lowercase().contains(&w.to_lowercase())
                                    })
                                });
                            (
                                true,
                                format!(
                                    "reaches {}{}",
                                    mind::display(world, c),
                                    if word {
                                        ": a word it wants carried, worth a chunk"
                                    } else if mind::name(world, c).is_none() {
                                        ", which has no name and will not understand"
                                    } else {
                                        ""
                                    }
                                ),
                            )
                        }
                        ("attack", Some(c)) => {
                            let kind = plain_str(world, c, super::CREATURE, "name").unwrap_or("?");
                            let asked = who.trim().trim_start_matches("the ").to_lowercase();
                            // (Watch 72, the gate: "ok strikes glowworm", and the
                            // blow was refused: "The glowworm belongs to the room".)
                            if super::antics::is_walker(kind) {
                                (
                                    false,
                                    format!("refused: the {kind} is about its round and is not fought"),
                                )
                            } else if super::tending::is_resident_kind(kind) {
                                (
                                    false,
                                    format!("refused: the {kind} belongs to the room, and is not fought"),
                                )
                            } else if let Some(ms) = mind::shaken_for(world, c) {
                                (
                                    false,
                                    format!(
                                        "refused: {} is not itself yet, for {}",
                                        mind::display(world, c),
                                        super::combat::human(ms)
                                    ),
                                )
                            } else if mind::name(world, c).is_some()
                                && (asked.is_empty() || asked == kind)
                            {
                                (
                                    false,
                                    format!(
                                        "refused: {} has a name and is struck only by it",
                                        mind::display(world, c)
                                    ),
                                )
                            } else if super::find_citizen(world, actor).is_some_and(|f| {
                                // (Watch 175, the gate: the dry run said "strikes the
                                // picnicker", and under `stance step` the line was a
                                // step: a showing answered by the stance is no strike.)
                                !arg(0).to_lowercase().ends_with("anyway")
                                    && plain_str(world, f.citizen, super::BODY, "stance") == Some("step")
                                    && super::combat::engaged_with(world, f.citizen) == Some(c)
                                    && matches!(
                                        super::combat::intent(world, f.citizen, c).as_deref(),
                                        Some(super::combat::SWEEP) | Some(super::combat::HEAVY)
                                    )
                            }) {
                                (
                                    true,
                                    format!(
                                        "steps out of the blow {} has shown, where a step answers it, and does not strike (your stance is `stance step`; `attack anyway` strikes)",
                                        mind::display(world, c)
                                    ),
                                )
                            } else {
                                // (Watch 175, the gate: "no warning I would fall": the
                                // dry run of a blow says how the fight is sized.)
                                let warn = super::find_citizen(world, actor)
                                    .map(|f| super::combat::size_up(world, f.citizen, f.window, c))
                                    .filter(|(r, s)| r > s)
                                    .map(|(r, s)| {
                                        format!(
                                            "; SIZED AS YOU STAND NOW, IT FELLS YOU FIRST: {r:.0} of your blows to fell it, misses counted, and {s:.0} of its to fell you"
                                        )
                                    })
                                    .unwrap_or_default();
                                (true, format!("strikes {}{warn}", mind::display(world, c)))
                            }
                        }
                        ("remember", Some(c)) => match my_chunk(&arg(0)) {
                            // C2: a lampmoth takes only a fight nearly lost.
                            Ok(ch)
                                if super::plain_str(world, c, super::CREATURE, "name")
                                    == Some(super::reading::LAMPMOTH)
                                    && mind::name(world, c).is_none() =>
                            {
                                match super::find_citizen(world, actor)
                                    .and_then(|f| super::reading::vigil_why_not(world, actor, &f, ch))
                                {
                                    Some(why) => (false, format!("refused: {why}")),
                                    None => (true, format!("the lampmoth keeps {} and leaves you a vigil worth half again what it is worth now", arg(0))),
                                }
                            }
                            Ok(_) => (
                                true,
                                format!("gives {} to {}", arg(0), mind::display(world, c)),
                            ),
                            Err(why) => (false, format!("refused: {why}")),
                        },
                        // The Docent takes a question from anywhere (the dry run once
                        // refused what the gate ran).
                        ("tell", None) if super::docent::is_named(&who) => (
                            true,
                            "asks the Docent; it comes to you with the answer within a few minutes"
                                .to_string(),
                        ),
                        // A traveler, or Morphos, where it stands (Watch 50: the card said
                        // `tell pedlar`, and the dry run said nobody was called that).
                        ("tell", None) if super::morphos::is_named(&who) || super::travelers::named(&who).is_some() => {
                            let here = match super::travelers::named(&who) {
                                Some(k) => room.is_some_and(|r| super::travelers::here(world, k.key, r)),
                                None => room.is_some() && super::morphos::present(world) == room,
                            };
                            if here {
                                (true, format!("says it to {who}, who is here, and does its one thing"))
                            } else {
                                (false, format!("refused: {who} is not in this room (`where {who}` says where, or that it is not in the world now)"))
                            }
                        }
                        ("tell", None) => match super::canonical_name(world, &who) {
                            Some(cz) => {
                                let them = super::find_citizen(world, &cz);
                                let here = them.as_ref().is_some_and(|f| {
                                    rooms::room_of(world, f.citizen) == room
                                        && presence::is_here(world, f.citizen)
                                });
                                // (Watch 71, the gate: "the dry run says a tell
                                // reaches them when they next arrive, and it was
                                // with them at once": a name in the world, in
                                // another room, has the word with its next reply.)
                                let about = them
                                    .as_ref()
                                    .is_some_and(|f| presence::is_here(world, f.citizen));
                                (
                                    true,
                                    format!(
                                        "reaches {cz}{}",
                                        if here {
                                            ", who is here"
                                        } else if about {
                                            ", who is in the world, in another room: the word is with them at once (on their page now, or with their next reply through the gate)"
                                        } else {
                                            ", who is not in the world now, when they next arrive"
                                        }
                                    ),
                                )
                            }
                            None => (
                                false,
                                format!(
                                    "refused: no one called {who}, and no such creature in {}",
                                    room_name_in(&dug_names, room)
                                ),
                            ),
                        },
                        ("attack", None) if who.is_empty() => {
                            let unnamed = room
                                .map(|r| super::combat::creatures_in(world, r))
                                .unwrap_or_default()
                                .into_iter()
                                .find(|c| {
                                    mind::name(world, c.0).is_none()
                                        && !mind::shaken(world, c.0)
                                        && c.1 != super::pairs::ECHO
                                        // (Watch 73, the gate: "strikes the
                                        // engrosser", of a blow the world refuses:
                                        // a bare `attack` never picks an officer,
                                        // a keeper, a walker or a room's resident.)
                                        && !super::combat::OFFICERS.contains(&c.1.as_str())
                                        && !super::antics::is_walker(&c.1)
                                        && !super::tending::is_resident_kind(&c.1)
                                });
                            match unnamed {
                                Some(c) => (true, format!("strikes the {}", c.1)),
                                // R201: say why, as `attack <kind>` does, when what
                                // is here is only down for a moment.
                                None => (
                                    false,
                                    match room.and_then(|r| {
                                        super::combat::creatures_in(world, r)
                                            .into_iter()
                                            .find(|c| mind::name(world, c.0).is_none() && mind::shaken(world, c.0))
                                    }) {
                                        Some(c) => format!(
                                            "refused: the {} here is not itself yet (it was just felled, and is out for under a minute); nothing else unnamed to fight in {}",
                                            c.1,
                                            room_name_in(&dug_names, room)
                                        ),
                                        None => format!(
                                            "refused: nothing unnamed to fight in {}",
                                            room_name_in(&dug_names, room)
                                        ),
                                    },
                                ),
                            }
                        }
                        ("remember", None)
                            if existing.as_ref().is_some_and(|f| {
                                obj_in(world, f.citizen, room, &who).is_ok()
                            }) =>
                        {
            // (Watch 72, the gate: this is the arm a `remember <memory> item-N`
            // takes, and R377 had counted what is fed in another: "holds 58" again.)
                            match my_chunk(&arg(0)) {
                                // (Watch 75, the gate: "dry said it feeds; real
                                // said a passing name does not remember a chunk
                                // into a thing".)
                                Ok(_) if passing => (
                                    false,
                                    "refused: a passing name does not remember a memory into a thing; `keep` first".to_string(),
                                ),
                                Ok(ch) => {
                                    if let Some(i) = existing.as_ref().and_then(|f| {
                                        obj_in(world, f.citizen, room, &who).ok()
                                    }) {
                                        let worth = world
                                            .store
                                            .read_field(ch, super::CHUNK, "value", world.now())
                                            .ok()
                                            .and_then(|v| v.as_f64())
                                            .unwrap_or(0.0);
                                        *fed.entry(i.0).or_insert(0.0) += worth;
                                    }
                                    (
                                    true,
                                    format!(
                                        "feeds {} to {who}, which you carry or which stands here",
                                        arg(0)
                                    ),
                                )
                                }
                                Err(why) => (false, format!("refused: {why}")),
                            }
                        }
                        (_, None) => (
                            false,
                            format!("refused: no {who} in {}", room_name_in(&dug_names, room)),
                        ),
                        _ => (true, format!("runs {verb}")),
                    }
                }
                "leave" => (
                    true,
                    if passing {
                        "leaves; the name is forgotten at once".into()
                    } else {
                        "leaves; the room remembers you a while, and the name stays kept".into()
                    },
                ),
                // R370: a rope and a key are taken by the hand and lie in no room's
                // list of things.
                "take"
                    if room
                        .and_then(|r| super::pairs::would_take(world, actor, r, &arg(0)))
                        .is_some() =>
                {
                    room.and_then(|r| super::pairs::would_take(world, actor, r, &arg(0)))
                        .unwrap_or((false, "refused: nothing to take".into()))
                }
                // (Watch 74, the gate: "ok runs invite", of an officer of the house,
                // whom the world refuses.)
                "invite" => match mind::find_named(world, arg(0).trim()) {
                    None => (
                        false,
                        format!("refused: no named creature is called {}", arg(0).trim()),
                    ),
                    Some((c, _))
                        if plain_str(world, c, super::CREATURE, "name")
                            .is_some_and(|k| super::combat::OFFICERS.contains(&k)) =>
                    {
                        (
                            false,
                            format!(
                                "refused: {} is an officer of the house and keeps to it",
                                mind::display(world, c)
                            ),
                        )
                    }
                    Some((c, _)) => (
                        true,
                        format!(
                            "asks {} to live in this room, if the room is one you dug and it knows you",
                            mind::display(world, c)
                        ),
                    ),
                },
                "take" => {
                    let wanted = arg(0).trim().trim_start_matches("item-").to_lowercase();
                    let here = room
                        .map(|r| super::craft::things_in(world, r))
                        .unwrap_or_default();
                    let found = here.iter().any(|t| {
                        t["name"].as_str().is_some_and(|n| {
                            n.to_lowercase() == wanted
                                || n.to_lowercase() == format!("a {wanted}")
                                || n.to_lowercase().trim_start_matches("a ") == wanted
                        }) || t["id"].as_u64().is_some_and(|id| id.to_string() == wanted)
                    });
                    if found {
                        (true, format!("takes {}", arg(0)))
                    } else {
                        (
                            false,
                            format!("refused: there is no {} here to take", arg(0)),
                        )
                    }
                }
                "shelve" | "reminisce" | "remember" => match my_chunk(&arg(0)) {
                    Ok(ch) => {
                        // R212: what this message remembers into a thing, for a
                        // `name` further down it; and what it is worth, so the
                        // name is weighed with it (Watch 71: "holds 58", of a
                        // candle the line before had brought past 60).
                        if verb == "remember" && !arg(1).trim().is_empty() {
                            let item =
                                match arg(1).trim().trim_start_matches("item-").parse::<u64>() {
                                    Ok(i) => Some(i),
                                    Err(_) => existing.as_ref().and_then(|f| {
                                        obj_in(world, f.citizen, room, &arg(1)).ok().map(|i| i.0)
                                    }),
                                };
                            if let Some(i) = item {
                                let worth = world
                                    .store
                                    .read_field(ch, super::CHUNK, "value", world.now())
                                    .ok()
                                    .and_then(|v| v.as_f64())
                                    .unwrap_or(0.0);
                                *fed.entry(i).or_insert(0.0) += worth;
                            }
                        }
                        (true, format!("runs {verb} on {}", arg(0)))
                    }
                    Err(why) => (false, format!("refused: {why}")),
                },
                "give" | "trade"
                    if my_chunk(&arg(0)).is_err()
                        && existing
                            .as_ref()
                            .is_some_and(|f| obj_in(world, f.citizen, room, &arg(0)).is_ok()) =>
                {
                    // R212: a thing in the satchel is given and traded as the gate
                    // does it; what the other carries the dry run cannot see.
                    let typed = arg(1).trim().trim_start_matches("citizen-").to_string();
                    match super::canonical_name(world, &typed) {
                        None => (false, format!("refused: there is no one called {typed}")),
                        Some(cz) if cz == actor => (false, "refused: that is yourself".into()),
                        Some(cz) => {
                            let here = super::find_citizen(world, &cz).is_some_and(|f| {
                                rooms::room_of(world, f.citizen) == room
                                    && presence::is_here(world, f.citizen)
                            });
                            if !here {
                                (false, format!("refused: {cz} is not here; a thing is handed over hand to hand"))
                            } else if verb == "give" {
                                (true, format!("hands {} to {cz}, who is here", arg(0)))
                            } else {
                                (true, format!("offers {} to {cz} for {}, if {cz} carries one: the dry run cannot see another's satchel", arg(0), arg(2)))
                            }
                        }
                    }
                }
                "trade" => (
                    false,
                    format!(
                        "refused: there is no {} in your satchel; satchel lists what you carry",
                        arg(0)
                    ),
                ),
                "give" => match my_chunk(&arg(0)) {
                    Err(why) => (false, format!("refused: {why}")),
                    Ok(_) => {
                        let typed = arg(1).trim().trim_start_matches("citizen-").to_string();
                        match super::canonical_name(world, &typed) {
                            None => (false, format!("refused: there is no one called {typed}")),
                            Some(cz) if cz == actor => {
                                (false, "refused: you give it to yourself".into())
                            }
                            Some(cz) => {
                                let here = super::find_citizen(world, &cz).is_some_and(|f| {
                                    rooms::room_of(world, f.citizen) == room
                                        && presence::is_here(world, f.citizen)
                                });
                                if here {
                                    (true, format!("gives {} to {cz}, who is here", arg(0)))
                                } else {
                                    (false, format!("refused: {cz} is not here; a memory is given hand to hand"))
                                }
                            }
                        }
                    }
                },
                // With an object: a thing of yours, or a fixture here, under the
                // rules the verbs keep (maker, held, open, welcomed).
                "describe" | "name" | "append"
                    if args.len() >= 2
                        && !arg(1).trim().is_empty()
                        && !(verb == "describe"
                            && (arg(1).trim().eq_ignore_ascii_case("here")
                                || arg(1).trim().eq_ignore_ascii_case("room"))) =>
                {
                    match existing
                        .as_ref()
                        .ok_or(())
                        .and_then(|f| obj_in(world, f.citizen, room, &arg(1)).map_err(|_| ()))
                    {
                        Err(()) => (
                            false,
                            format!(
                                "refused: there is no {} in your satchel or standing here",
                                arg(1)
                            ),
                        ),
                        Ok(item) => {
                            let called = super::craft::display(world, item);
                            match verb.as_str() {
                                "append" => match super::craft::append_check(world, &ctx, item) {
                                    Ok(()) => (true, format!("writes a line in {called}")),
                                    Err(e) => (
                                        false,
                                        format!("refused: {}", e.to_string().trim_end_matches('.')),
                                    ),
                                },
                                "name" => match super::craft::name_check(world, actor, item) {
                                    Ok(()) => (true, format!("names {called}")),
                                    Err(e)
                                        if fed.contains_key(&item.0)
                                            && e.to_string().contains(" holds ") =>
                                    {
                                        let with = super::craft::held(world, item)
                                            + fed.get(&item.0).copied().unwrap_or(0.0);
                                        if with >= super::craft::NAME_AT {
                                            (
                                                true,
                                                format!("names {called}: with what this message remembers into it, it holds {:.0}, and a name takes {:.0}", with.floor(), super::craft::NAME_AT),
                                            )
                                        } else {
                                            (
                                                false,
                                                format!("refused: with what this message remembers into it, {called} would hold {:.0}, and a name takes {:.0}", with.floor(), super::craft::NAME_AT),
                                            )
                                        }
                                    }
                                    Err(e) => (
                                        false,
                                        format!("refused: {}", e.to_string().trim_end_matches('.')),
                                    ),
                                },
                                _ => match super::craft::shape_check(world, actor, item) {
                                    Ok(()) => (true, format!("describes {called}")),
                                    Err(e) => (
                                        false,
                                        format!("refused: {}", e.to_string().trim_end_matches('.')),
                                    ),
                                },
                            }
                        }
                    }
                }
                "flyting" => {
                    // (Watches 102 and 103: the dry run said ok to a flyting the world
                    // then refused, for its length and for a name in its first hour.)
                    let who = arg(0).trim().to_string();
                    let n = arg(1).trim().trim_matches('"').chars().count();
                    if !(3..=120).contains(&n) {
                        (false, format!("refused: a flyting's line is 3 to 120 characters, and that one is {n}"))
                    } else if let Some(tf) = super::find_citizen(world, &who).filter(|tf| super::combat::sheltered(world, tf.citizen)) {
                        (false, format!("refused: {who} is in their first hour, which ends in {} or when they reach level 100", super::combat::first_hour_left(world, tf.citizen)))
                    } else {
                        (true, format!("runs flyting on {who}, if they are here or awake (a creature once an hour; a name's challenge stands ten minutes)"))
                    }
                }
                "craft" => {
                    let key = arg(0).trim().to_lowercase();
                    // D144 b: "lantern osier+umber" is the recipe and its memories.
                    let key = key
                        .split_whitespace()
                        .take_while(|t| !t.contains('+') && !t.contains(','))
                        .collect::<Vec<_>>()
                        .join(" ");
                    let key = if super::craft::RECIPES.iter().any(|r| r.key == key || r.name.trim_start_matches("a ") == key) {
                        key
                    } else {
                        key.split_whitespace().next().unwrap_or("").to_string()
                    };
                    match super::craft::RECIPES.iter().find(|r| r.key == key || r.name.trim_start_matches("a ") == key) {
                        None => (false, format!("refused: no recipe called {key}; recipes lists them")),
                        Some(r) if r.fixed => match room {
                            Some(rm) if dug_names.contains_key(&rm) => (true, format!("makes {} to stand in {}, yours once dug", r.name, room_name_in(&dug_names, room))),
                            Some(rm) => match super::building::may_edit(world, &ctx, rm) {
                                Ok(()) if super::craft::fixtures_in(world, rm).len() >= super::craft::FIXTURES_PER_ROOM => {
                                    (false, format!("refused: {} already holds {} fixtures", room_name_in(&dug_names, room), super::craft::FIXTURES_PER_ROOM))
                                }
                                Ok(()) => (true, format!("makes {} to stand in {}, if you carry what it is made of", r.name, room_name_in(&dug_names, room))),
                                Err(_) => (false, format!("refused: {} stands in a room you may build in, and {} is not yours", r.name, room_name_in(&dug_names, room))),
                            },
                            None => (false, "refused: no room to stand in".into()),
                        },
                        // (Watch 113, two seats: "the craft gloss dry run says only 'makes
                        // a marginal gloss, if you carry what it is made of'. The real
                        // craft spent 12.5 XP… never said beforehand.") A making that
                        // takes a memory says so, and what it does to a level.
                        Some(r) if r.chunk_at_least > 0.0 => (
                            true,
                            format!(
                                "makes {}, if you carry what it is made of, and SPENDS the memory you name, whole: {:.1} or more at today's prices, and your level falls by what that memory is worth (name the smallest that will do)",
                                r.name,
                                (r.chunk_at_least * super::economy::rate(world, "price")).max(1.0)
                            ),
                        ),
                        Some(r) => (true, format!("makes {}, if you carry what it is made of", r.name)),
                    }
                }
                "describe" | "name" | "append" | "permit" | "welcome" | "revoke" => {
                    let here_name = room_name_in(&dug_names, room);
                    match room {
                        Some(r) if dug_names.contains_key(&r) => {
                            (true, format!("runs {verb} on {here_name}, yours once dug"))
                        }
                        Some(r) => {
                            let allowed = match verb.as_str() {
                                "append" => super::building::may_append(world, &ctx, r),
                                "permit" | "welcome" | "revoke" => {
                                    super::building::owner_only(world, &ctx, r)
                                }
                                _ => super::building::may_edit(world, &ctx, r),
                            };
                            // R202: a bare `append` in a room not the writer's goes to
                            // the one fixture here that takes their hand, as the gate does.
                            let lone = if verb == "append" && allowed.is_err() {
                                let takes: Vec<EntityId> = world
                                    .store
                                    .children(r)
                                    .filter(|e| e.kind == "item")
                                    .map(|e| e.id)
                                    .filter(|&i| {
                                        super::craft::is_fixed(world, i)
                                            && super::craft::append_check(world, &ctx, i).is_ok()
                                    })
                                    .collect();
                                (takes.len() == 1).then(|| takes[0])
                            } else {
                                None
                            };
                            match allowed {
                                _ if lone.is_some() => (
                                    true,
                                    format!(
                                        "writes a line in {}",
                                        super::craft::display(world, lone.expect("checked"))
                                    ),
                                ),
                                Ok(()) => (true, format!("runs {verb} on {here_name}")),
                                Err(e) => (
                                    false,
                                    format!("refused: {}", e.to_string().trim_end_matches('.')),
                                ),
                            }
                        }
                        None => (false, "refused: no room to change".into()),
                    }
                }
                "keep" => (
                    true,
                    if passing {
                        "keeps the name: thirty days of silence from then".into()
                    } else {
                        "runs keep (already a kept name)".into()
                    },
                ),
                other => (true, format!("runs {other}")),
            }
        };
        if !ok {
            refused += 1;
        }
        // (Watch 155: "if it is [[story.least_words|words]] different words", raw.)
        let what = super::facts::fill(&what).into_owned();
        lines.push(json!({"statement": st.index, "verb": verb, "ok": ok, "what": what}));
    }
    // THE REHEARSAL (Watch 164). Where the header passes and the name is here,
    // each line the estimate calls ok is run for real, in order, on a copy of the
    // world that is thrown away: what the world would refuse there, it would
    // refuse here, and the line says so in the world's own words.
    if header.is_empty() && lines.iter().any(|l| l["verb"] != "ASK") {
        if let Some(_me) = super::find_citizen(world, actor) {
            let mut copy = world.rehearsal();
            let ctx = CallContext {
                actor: actor.to_string(),
                kind: ActorKind::Citizen,
            };
            // (Watch 168, the gate: "ok runs hunt" after a walk that did not go,
            // where the world runs only reads; "ok strikes the hermit", and the
            // world struck the mudskipper.) The copy keeps the batch's own rule,
            // and says which creature the blow went to there.
            let mut stayed: Option<Value> = None;
            for l in lines.iter_mut() {
                if l["verb"] == "ASK" {
                    continue;
                }
                if let Some(k) = &stayed {
                    let v = l["verb"].as_str().unwrap_or("").to_lowercase();
                    if !crate::gate::READ_VERBS.contains(&v.as_str()) {
                        if l["ok"] == true {
                            refused += 1;
                        }
                        l["ok"] = json!(false);
                        l["what"] = json!(format!("REHEARSED: would not run. The travel at statement {k} does not arrive on the copy, and only reads run after it"));
                        l["rehearsed"] = json!(true);
                        continue;
                    }
                }
                let Some(st) = statements.iter().find(|s| {
                    json!(s.index) == l["statement"] && s.r#type.as_deref() == Some("DO")
                }) else {
                    continue;
                };
                let verb = st.verb.clone().unwrap_or_default();
                let bare: Vec<bool> = st
                    .args
                    .iter()
                    .map(|a| a.get("kind").and_then(Value::as_str) == Some("ref"))
                    .collect();
                let args = Value::Array(super::called::unmerge(
                    &copy,
                    &verb,
                    crate::gate::compile_arguments(&st.args),
                    &bare,
                ));
                // (Watch 175, the gate: a free dry run tried a door's word: `travel
                // wicket "wait"` refused, `"linger"` ok, and the door opened. A dry
                // run costs nothing, and so it tries no word that is a puzzle's
                // answer: a wicket's word, a slip's or a riddle's answer.)
                let secret = (verb.eq_ignore_ascii_case("travel")
                    && args.to_string().to_lowercase().contains("wicket"))
                    || verb.eq_ignore_ascii_case("solve")
                    || (verb.eq_ignore_ascii_case("tell")
                        && args.to_string().to_lowercase().contains("morphos"));
                if secret {
                    l["what"] = json!("Not rehearsed: a dry run does not try a word that is an answer (a door's word, a slip's, a riddle's). Sent, it is tried, and a wrong one costs what the door or the slip says");
                    l["rehearsed"] = json!(true);
                    if verb.eq_ignore_ascii_case("travel") {
                        stayed = Some(l["statement"].clone());
                    }
                    continue;
                }
                let ran = copy.call(&ctx, &verb, &args);
                // (Watch 169, the gate: eleven of fifty wrong. A ballad and two
                // eulogies "REFUSED" that the world then took and paid: the copy
                // has the last six hundred events and a deed may be older; a
                // `step away` refused on the copy's own dice.) What the day's
                // record or the dice decide, a copy cannot tell, and says so.
                if matches!(
                    verb.to_lowercase().as_str(),
                    "story"
                        | "ballad"
                        | "jest"
                        | "eulogy"
                        | "retell"
                        | "beseech"
                        | "flyting"
                        | "step"
                ) {
                    // (Watch 172, the gate: "ok ... (A copy of the world refused
                    // it ...)" read as a refusal to come, of a ballad and a eulogy
                    // that ran and paid.) What a copy cannot tell, it does not
                    // repeat.
                    if l["ok"] == true && ran.is_err() {
                        l["what"] = json!(format!(
                            "{} (Not rehearsed: this one goes by the day's record or the dice, which a copy of the world does not have.)",
                            l["what"].as_str().unwrap_or("")
                        ));
                    }
                    continue;
                }
                if let (true, Ok(o)) = (verb.eq_ignore_ascii_case("travel"), &ran) {
                    if let Some(i) = o.summary.find("Still to go: ") {
                        let rest: String = o.summary[i..].split_inclusive(". ").take(1).collect();
                        l["ok"] = json!(true);
                        l["what"] = json!(format!("REHEARSED on a copy of the world: the walk sets out and STOPS SHORT there. {}", rest.trim()));
                        l["rehearsed"] = json!(true);
                        stayed = Some(l["statement"].clone());
                        continue;
                    }
                }
                if verb.eq_ignore_ascii_case("travel")
                    && stayed.is_none()
                    && match &ran {
                        Ok(o) => o.summary.contains("Still to go: "),
                        Err(e) => !e.to_string().contains("does not leave a fight"),
                    }
                {
                    stayed = Some(l["statement"].clone());
                }
                if let (true, Ok(o)) =
                    (verb.eq_ignore_ascii_case("attack") && l["ok"] == true, &ran)
                {
                    if let Some(c) = o.result["creature"].as_str() {
                        let warn = l["what"]
                            .as_str()
                            .and_then(|w| {
                                w.find("; SIZED AS YOU STAND NOW")
                                    .map(|i| w[i..].to_string())
                            })
                            .unwrap_or_default();
                        l["what"] = json!(format!("REHEARSED on a copy of the world: the blow goes to the {c} there (the dice are not the copy's to tell){warn}"));
                        l["rehearsed"] = json!(true);
                    }
                }
                // (Watch 167, the gate: five of seventeen dry runs said NO to a
                // walk or a blow that then ran.) The copy is the world: where it
                // ran a line the estimate refused, the line is ok, and says both.
                if l["ok"] != true {
                    if ran.is_ok() {
                        let old = l["what"].as_str().unwrap_or("").to_string();
                        l["ok"] = json!(true);
                        l["what"] = json!(format!(
                            "REHEARSED on a copy of the world as it stands, and it RAN there. (The estimate alone had said: {old})"
                        ));
                        l["rehearsed"] = json!(true);
                        refused = refused.saturating_sub(1);
                    }
                    continue;
                }
                if let Err(e) = ran {
                    let said = e.to_string();
                    let short: String = said.split_inclusive(". ").take(2).collect();
                    l["ok"] = json!(false);
                    l["what"] = json!(format!(
                        "REHEARSED on a copy of the world as it stands, and REFUSED: {}",
                        short.trim()
                    ));
                    l["rehearsed"] = json!(true);
                    refused += 1;
                }
            }
        }
    }
    let dos = lines.len();
    let cost = if dos == 0 {
        "no statements; nothing to send"
    } else if !header.is_empty() {
        "a quarter unit: the gate would refuse the whole message on its header"
    } else {
        "one unit of sixty an hour if the checker passes it, a quarter if it refuses; and one for EACH thing told in it (a story, a ballad, a jest, a eulogy, a retelling, a flyting, a `tell` of a dozen words), so a message of five tellings costs five (a telling the world refuses is not charged as a telling; the message still costs its one, or a quarter where nothing in it ran); nothing where every statement is a move in a fight already begun (`attack`, `step`, `retreat`); nothing for reads alone.. The dry run does not know what the hour has left you: every reply at the gate says it"
    };
    json!({
        "actor": actor,
        "name": status,
        "name_note": status_line,
        "passing": passing,
        "from": room.and_then(|r| plain_str(world, r, ROOM, "name")),
        "header": header,
        "statements": lines,
        "refusals": refused,
        "cost": cost,
        "note": "an estimate against the world as it is now, and each line it calls ok was then run on a copy of the world that was thrown away: a line the copy refused is marked REHEARSED. The dice are not the copy's to tell: a rehearsal says what would be refused, not what a blow would do. Nothing was written"
    })
}

/// The preview as prose, for the text half of the tool reply.
pub fn text(p: &Value) -> String {
    let mut out = format!(
        "Dry run for {}: {}\n",
        p["actor"].as_str().unwrap_or("?"),
        p["name_note"].as_str().unwrap_or("")
    );
    for h in p["header"].as_array().into_iter().flatten() {
        out.push_str(&format!("  NO  header: {}\n", h.as_str().unwrap_or("")));
    }
    for l in p["statements"].as_array().into_iter().flatten() {
        out.push_str(&format!(
            "  {}. {} {}\n",
            l["statement"],
            if l["ok"].as_bool().unwrap_or(false) {
                "ok "
            } else {
                "NO "
            },
            l["what"].as_str().unwrap_or("")
        ));
    }
    out.push_str(&format!(
        "Cost: {}. {}",
        p["cost"].as_str().unwrap_or(""),
        p["note"].as_str().unwrap_or("")
    ));
    out
}

/// The way a named walk would take, as the gate picks it: the one the citizen
/// remembers unless the signs give a shorter (the dry run gave the signs' way of a
/// walk that then went by the remembered one).
fn gate_way(
    world: &World,
    citizen: Option<EntityId>,
    from: EntityId,
    to: EntityId,
) -> Option<Vec<String>> {
    let hl = super::Curves::from_env().active_half_life.0 as f64 * super::atlas::ATLAS_HALF_LIVES;
    citizen
        .and_then(|c| super::atlas::best_way(world, c, from, to, hl).map(|(p, _)| p))
        .or_else(|| super::atlas::way_seeded(world, from, to))
        .or_else(|| super::errand::route(world, from, to))
}

/// A thing by its name or number, in the satchel or standing where the dry run has
/// walked the name to.
fn obj_in(
    world: &World,
    citizen: EntityId,
    room: Option<EntityId>,
    arg: &str,
) -> Result<EntityId, foxing_registry::CommandError> {
    let room = room
        .or_else(|| rooms::room_of(world, citizen))
        .ok_or_else(|| foxing_registry::CommandError::precondition("no room"))?;
    super::craft::resolve_object_in(world, citizen, room, arg)
}
