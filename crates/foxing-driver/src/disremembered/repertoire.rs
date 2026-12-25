//! L2k (David, 12-21: "let's build all"): a teller's repertoire. A telling that
//! paid can be kept as a piece, by a name of the teller's choosing. `retell` tells
//! a piece again in one line, to a named listener that has not heard it; a piece
//! grows with the listeners that have (known, practiced, mastered) and pays the
//! more for it; `teach` gives a copy to a name standing by. It is the hunter's
//! book for a teller: a collection that does not fade, a reason to walk to a new
//! listener, and a phone's telling in one tap. (Watches 146 to 148: a phone typed
//! sixteen tellings, about 270 words; a teller's second hour "is walking".)
//!
//! A retelling is a form, as a ballad is (`bard.rs`): it does not answer the
//! listener's want, so it cannot miss one or close an hour. One retelling a
//! listener a day, and a piece once to a listener.

use std::collections::BTreeMap;

use foxing_registry::{ActorKind, Args, CommandError, CommandSpec, Outcome, ParamType};
use foxing_store::{EntityId, Field};
use serde_json::{json, Value};

use super::{find_citizen, CITIZEN};
use crate::world::World;

/// How many pieces a name keeps.
pub const MOST: usize = 8;
/// How many retellings a listener hears from a name in a day (each piece once).
pub const RETELLINGS_A_DAY: usize = 3;
/// A piece's standing by the listeners that have heard it: `(listeners, pay, word)`.
pub const GROWS: &[(usize, f64, &str)] = &[
    (3, 1.25, "known"),
    (8, 1.5, "practiced"),
    (20, 2.0, "mastered"),
];

fn field(world: &World, citizen: EntityId, name: &str) -> Option<Value> {
    world
        .store
        .entity(citizen)
        .and_then(|e| e.components.get(CITIZEN))
        .and_then(|c| c.fields.get(name))
        .and_then(|f| match f {
            Field::Plain(v) => Some(v.clone()),
            _ => None,
        })
}

pub fn pieces(world: &World, citizen: EntityId) -> Vec<Value> {
    field(world, citizen, "pieces")
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
}

fn save(
    world: &mut World,
    actor: &str,
    citizen: EntityId,
    list: Vec<Value>,
) -> Result<(), CommandError> {
    let mut changes = BTreeMap::new();
    changes.insert("pieces".to_string(), Field::Plain(Value::Array(list)));
    super::set_citizen_fields(world, actor, citizen, changes)
}

/// The last thing this name told that paid, kept for `piece` to name.
pub fn last_told(world: &mut World, actor: &str, text: &str) {
    let Some(f) = find_citizen(world, actor) else {
        return;
    };
    let mut changes = BTreeMap::new();
    changes.insert("last_told".to_string(), Field::Plain(json!(text)));
    let _ = super::set_citizen_fields(world, actor, f.citizen, changes);
    if !text.is_empty() && super::combat::first_this_session(world, actor, f.citizen, "piece_said")
    {
        super::combat::narrate(
            world,
            actor,
            "(Said once a visit: that telling can be kept. `piece <a name for it>` puts it in your repertoire, and `retell <piece> <listener>` tells it again in one line to a named listener that has not heard it. `pieces` lists them; a piece does not fade.)".to_string(),
        );
    }
}

fn heard_n(p: &Value) -> usize {
    p["heard"].as_array().map_or(0, |a| a.len())
}

/// `(pay, word)` of a piece as it stands.
pub fn standing(p: &Value) -> (f64, &'static str) {
    GROWS
        .iter()
        .rev()
        .find(|g| heard_n(p) >= g.0)
        .map_or((1.0, "new"), |g| (g.1, g.2))
}

fn next_said(p: &Value) -> String {
    match GROWS.iter().find(|g| heard_n(p) < g.0) {
        Some(g) => format!("{} at {} listeners, paid {} times", g.2, g.0, g.1),
        None => "it grows no further".to_string(),
    }
}

fn find(list: &[Value], name: &str) -> Option<usize> {
    let want = name.trim().to_lowercase();
    list.iter()
        .position(|p| p["name"].as_str().is_some_and(|n| n.to_lowercase() == want))
        .or_else(|| {
            let hits: Vec<usize> = list
                .iter()
                .enumerate()
                .filter(|(_, p)| {
                    p["name"]
                        .as_str()
                        .is_some_and(|n| n.to_lowercase().starts_with(&want))
                })
                .map(|(i, _)| i)
                .collect();
            (hits.len() == 1 && !want.is_empty()).then(|| hits[0])
        })
}

fn names_said(list: &[Value]) -> String {
    if list.is_empty() {
        "you keep none yet".to_string()
    } else {
        list.iter()
            .filter_map(|p| p["name"].as_str())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// Two bare words after a verb reach the world as one phrase ("widow Gilder"):
/// the first word and the rest, where the second thing was not given apart.
/// (Watch 149, three seats: `retell widow Gilder`, the help's own line, was
/// refused as one argument, and only `retell "widow" Gilder` ran.)
fn two(args: &Args, first: &str, second: &str) -> (String, String) {
    let a = args.str(first).unwrap_or("").trim().to_string();
    let b = args.str(second).unwrap_or("").trim().to_string();
    if b.is_empty() {
        if let Some((x, y)) = a.split_once(char::is_whitespace) {
            let y = y.trim();
            let y = y.strip_prefix("to ").unwrap_or(y);
            return (x.to_string(), y.trim().to_string());
        }
    }
    (a, b)
}

pub fn register(world: &mut World) {
    world.register(
        CommandSpec::new(
            "disremembered.pieces",
            "Your repertoire: the tellings you have kept as pieces, how many listeners have heard each, and what each pays for it. A read: it costs nothing and changes nothing.",
        )
        .allowed(&[ActorKind::Citizen]),
        Box::new(|w: &mut World, ctx, _args: &Args| {
            let f = super::me(w, ctx)?;
            let list = pieces(w, f.citizen);
            let lines: Vec<String> = list
                .iter()
                .map(|p| {
                    let (pay, word) = standing(p);
                    format!(
                        "{}: {} ({word}: heard by {}, paid {pay} times a plain story's words; {}). \"{}\"",
                        p["name"].as_str().unwrap_or("?"),
                        if heard_n(p) == 1 { "one listener has it".to_string() } else { format!("{} listeners have it", heard_n(p)) },
                        heard_n(p),
                        next_said(p),
                        super::exchange::gist(p["text"].as_str().unwrap_or(""))
                    )
                })
                .collect();
            let has_last = field(w, f.citizen, "last_told").is_some_and(|v| v.as_str().is_some_and(|s| !s.is_empty()));
            Ok(Outcome::new(
                format!(
                    "Your repertoire, {} of {MOST} pieces:{}\n(`piece <a name for it>` keeps the last story, ballad, jest or eulogy you told that paid, and not a flyting{}; `retell <piece> <listener>` tells one again in a line, to a named listener that has not heard it, three retellings a listener a day, each piece once; `teach <piece> <name>` gives a copy to a name standing with you; `piece <name> drop` lets one go. A piece does not fade.)",
                    list.len(),
                    if lines.is_empty() { " none yet.".to_string() } else { format!("\n{}", lines.join("\n")) },
                    if has_last { ", and you have one to keep now" } else { "" }
                ),
                json!({"pieces": list.iter().map(|p| json!({"name": p["name"], "heard": heard_n(p), "heard_ids": p["heard"], "pay": standing(p).0, "standing": standing(p).1})).collect::<Vec<_>>(), "last": has_last, "spent": super::bard::retold_today(w, &ctx.actor), "read": true}),
            ))
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.piece",
            "Keep the last thing you told that paid (a story, a ballad, a jest, a eulogy) as a piece of your repertoire, under a name of your choosing: `piece lantern`. `piece <name> drop` lets one go. `pieces` lists them; `retell` tells one again.",
        )
        .param("name", ParamType::String, true, "a name for the piece, one word of 2 to 24 letters")
        .param("word", ParamType::String, false, "`drop`, to let the piece go")
        .allowed(&[ActorKind::Citizen]),
        Box::new(|w: &mut World, ctx, args: &Args| {
            let f = super::me(w, ctx)?;
            let (name, word) = two(args, "name", "word");
            let name = name.to_lowercase();
            let mut list = pieces(w, f.citizen);
            if word.eq_ignore_ascii_case("drop") {
                let Some(i) = find(&list, &name) else {
                    return Err(CommandError::precondition(format!("You keep no piece called {name}. Yours: {}.", names_said(&list))));
                };
                let gone = list.remove(i);
                save(w, &ctx.actor, f.citizen, list)?;
                return Ok(Outcome::new(format!("You let the piece {} go.", gone["name"].as_str().unwrap_or(&name)), json!({"dropped": gone["name"]})));
            }
            if name.chars().count() < 2 || name.chars().count() > 24 || !name.chars().all(|c| c.is_alphanumeric() || c == '-') {
                return Err(CommandError::precondition("A piece's name is one word of 2 to 24 letters: `piece lantern`. `pieces` lists what you keep."));
            }
            if ["drop", "all"].contains(&name.as_str()) {
                return Err(CommandError::precondition("That word is taken: name the piece something else."));
            }
            let Some(text) = field(w, f.citizen, "last_told").and_then(|v| v.as_str().map(String::from)).filter(|s| !s.is_empty()) else {
                return Err(CommandError::precondition("You have told nothing that paid since you last kept a piece. Tell a named creature a story (`audience` says who would hear one), then `piece <a name for it>`."));
            };
            if list.iter().any(|p| p["name"].as_str() == Some(name.as_str())) {
                return Err(CommandError::precondition(format!("You keep a piece called {name} already. Another name, or `piece {name} drop` first.")));
            }
            if list.len() >= MOST {
                return Err(CommandError::precondition(format!("Your repertoire is full at {MOST}: {}. `piece <name> drop` lets one go.", names_said(&list))));
            }
            list.push(json!({"name": name, "text": text, "heard": [], "at": w.now().0}));
            save(w, &ctx.actor, f.citizen, list)?;
            last_told(w, &ctx.actor, "");
            Ok(Outcome::new(
                format!("Kept as the piece {name}: \"{}\". `retell {name} <listener>` tells it again in a line, to a named listener that has not heard it; it is paid as a plain story of its words, and more as it grows ({}). A piece does not fade.", super::exchange::gist(&text), GROWS.iter().map(|g| format!("{} at {} listeners, {} times", g.2, g.0, g.1)).collect::<Vec<_>>().join("; ")),
                json!({"piece": name}),
            ))
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.retell",
            "Tell a piece of your repertoire again, in one line, to a named creature here that has not heard it: `retell lantern Stave`. Paid as a plain story of the piece's words, and more as the piece grows. It does not answer the listener's want, and cannot miss one. A listener hears three retellings a day from you, and a piece once.",
        )
        .param("piece", ParamType::String, true, "the piece's name (`pieces` lists them)")
        .param("creature", ParamType::Entity, false, "a named creature here, the listener")
        .allowed(&[ActorKind::Citizen]),
        Box::new(|w: &mut World, ctx, args: &Args| {
            let f = super::me(w, ctx)?;
            let mut list = pieces(w, f.citizen);
            let (want, who) = two(args, "piece", "creature");
            if who.is_empty() {
                return Err(CommandError::precondition(format!("Retell it to whom? `retell {want} <listener>`: a named creature in the room with you (`audience` says who is near).")));
            }
            let Some(i) = find(&list, &want) else {
                return Err(CommandError::precondition(format!("You keep no piece called {want}. Yours: {}. (`piece <name>` keeps the last story, ballad, jest or eulogy you told that paid.)", names_said(&list))));
            };
            let name = list[i]["name"].as_str().unwrap_or("").to_string();
            let text = list[i]["text"].as_str().unwrap_or("").to_string();
            // D184 f (David, 12-21: "d184:b,g"): a listener hears three retellings a
            // day from a name, each piece once, and not one. (Watch 149: "I used all
            // 15 by minute 16", with a repertoire of eight.) The day's count is kept
            // here, in three slots; `bard::listener` is asked for the rest (a name, here, in sentences).
            let t = super::bard::listener(w, &ctx.actor, "retold", &who, &text)?;
            let Some(slot) = (0..RETELLINGS_A_DAY)
                .find(|i| super::bard::last_did(w, &ctx.actor, &format!("retelling/{i}:{}", t.creature.0)).is_none())
            else {
                return Err(CommandError::precondition(format!("{} has had its {RETELLINGS_A_DAY} retellings of you today, and hears another tomorrow. Another listener has not (`audience`); the other forms are `ballad`, `jest` and `eulogy`. Nothing is spent.", t.name)));
            };
            if list[i]["heard"].as_array().is_some_and(|a| a.iter().any(|c| c.as_u64() == Some(t.creature.0))) {
                return Err(CommandError::precondition(format!("{} has heard {name} from you, and a piece is new to a listener once. Another piece, or another listener (`audience`). Nothing is spent.", t.name)));
            }
            let (times, _) = standing(&list[i]);
            let (earned, paid, _) = super::bard::pay(w, &ctx.actor, &format!("retelling/{slot}"), &t, times, &format!("retelling {name} to {}", t.name))?;
            let before = standing(&list[i]).1;
            if let Some(a) = list[i]["heard"].as_array_mut() {
                a.push(json!(t.creature.0));
            }
            let (now_pay, now_word) = standing(&list[i]);
            let grew = if now_word != before {
                format!(" {name} is {now_word} now: heard by {}, and paid {now_pay} times from here.", heard_n(&list[i]))
            } else {
                format!(" It has been heard by {} now ({}).", heard_n(&list[i]), next_said(&list[i]))
            };
            save(w, &ctx.actor, f.citizen, list)?;
            let line = super::bard::clap(w);
            super::talk::speak(w, t.creature, &ctx.actor, line)?;
            Ok(Outcome::new(
                format!("You tell {} your piece {name}. You remember the telling: chunk-{} worth {paid:.1} XP.{grew} (A listener hears three retellings a day from you, each piece once; its want is as it was.)", t.name, earned.0),
                json!({"form": "retelling", "piece": name, "creature": t.creature.0, "earned": earned.0, "xp": paid}),
            ))
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.teach",
            "Teach a piece of your repertoire to a name standing in the room with you: `teach lantern Wren`. They keep a copy, new to every listener; you keep yours. Once a day to a name.",
        )
        .param("piece", ParamType::String, true, "the piece's name (`pieces` lists them)")
        .param("name", ParamType::String, false, "a name standing here")
        .allowed(&[ActorKind::Citizen]),
        Box::new(|w: &mut World, ctx, args: &Args| {
            let f = super::me(w, ctx)?;
            let list = pieces(w, f.citizen);
            let (want, to) = two(args, "piece", "name");
            let Some(i) = find(&list, &want) else {
                return Err(CommandError::precondition(format!("You keep no piece called {want}. Yours: {}.", names_said(&list))));
            };
            let Some(them) = super::canonical_name(w, &to).filter(|n| *n != ctx.actor).and_then(|n| find_citizen(w, &n).map(|c| (n, c))) else {
                return Err(CommandError::precondition(format!("There is no name {to} to teach. A piece is taught to a name standing in the room with you.")));
            };
            let here = super::rooms::room_of(w, f.citizen);
            if here.is_none() || super::rooms::room_of(w, them.1.citizen) != here {
                return Err(CommandError::precondition(format!("{} is not in the room with you. A piece is taught face to face.", them.0)));
            }
            let key = format!("taught:{}", them.0);
            if super::bard::last_did(w, &ctx.actor, &key).is_some() {
                return Err(CommandError::precondition(format!("You have taught {} a piece today. Tomorrow, another.", them.0)));
            }
            let mut theirs = pieces(w, them.1.citizen);
            let name = list[i]["name"].as_str().unwrap_or("").to_string();
            if theirs.len() >= MOST {
                return Err(CommandError::precondition(format!("{}'s repertoire is full at {MOST}.", them.0)));
            }
            if theirs.iter().any(|p| p["name"] == list[i]["name"]) {
                return Err(CommandError::precondition(format!("{} keeps a piece called {name} already.", them.0)));
            }
            theirs.push(json!({"name": name, "text": list[i]["text"], "heard": [], "at": w.now().0, "from": ctx.actor}));
            save(w, &them.0, them.1.citizen, theirs)?;
            super::bard::did(w, &ctx.actor, &key);
            super::combat::narrate(w, &them.0, format!("{} teaches you a piece, {name}: it is in your repertoire now (`pieces`), new to every listener. `retell {name} <listener>` tells it.", ctx.actor));
            Ok(Outcome::new(
                format!("You teach {} your piece {name}. They keep a copy, new to every listener; you keep yours.", them.0),
                json!({"taught": name, "to": them.0}),
            ))
        }),
    );
}

// ---- L2m (David, 12-21: "let's build all"): a room that listens. A thing told
// that paid, where other names stand, can be applauded by each of them, once: a
// little to the teller, whole, and a line in the room. A reason for two names to
// be in one room that is not a fight.

/// How long after a telling it can be applauded.
pub const APPLAUD_MS: i64 = 600_000;
/// What one name's applause is worth to the teller, whole.
pub const APPLAUSE_XP: f64 = 1.0;
/// How much applause pays a teller in an hour; more is heard and not paid.
pub const APPLAUSE_AN_HOUR: usize = 6;

/// A thing told that paid: where and when, for `applaud`.
pub fn performed(world: &mut World, actor: &str) {
    let Some(f) = find_citizen(world, actor) else {
        return;
    };
    let Some(room) = super::rooms::room_of(world, f.citizen) else {
        return;
    };
    let mut changes = BTreeMap::new();
    changes.insert(
        "last_perf".to_string(),
        Field::Plain(json!({"at": world.now().0, "room": room.0, "by": []})),
    );
    let _ = super::set_citizen_fields(world, actor, f.citizen, changes);
    let others = super::talk::others_here(world, room, actor);
    if !others.is_empty() {
        super::combat::narrate_many(
            world,
            &others,
            format!("{actor} has told something here, and it was heard. `applaud {actor}` if it was worth it: free to you, once a telling, and a little to the teller."),
        );
    }
}

pub fn register_applause(world: &mut World) {
    world.register(
        CommandSpec::new(
            "disremembered.applaud",
            "Applaud a name in the room with you for what it told in this room in the last ten minutes (a story, a ballad, a jest, a eulogy, a piece, a flyting won): `applaud Wren`. Free to you, once a telling; a little to the teller, whole.",
        )
        .param("name", ParamType::String, true, "the teller, a name standing here")
        .allowed(&[ActorKind::Citizen]),
        Box::new(|w: &mut World, ctx, args: &Args| {
            let f = super::me(w, ctx)?;
            let to = args.str("name").unwrap_or("").trim().to_string();
            let Some(them) = super::canonical_name(w, &to).and_then(|n| find_citizen(w, &n).map(|c| (n, c))) else {
                return Err(CommandError::precondition(format!("There is no name {to} here to applaud.")));
            };
            if them.0 == ctx.actor {
                return Err(CommandError::precondition("A teller does not applaud itself. Another name's telling, in the room with you."));
            }
            let here = super::rooms::room_of(w, f.citizen);
            let perf = field(w, them.1.citizen, "last_perf").unwrap_or(Value::Null);
            let fresh = perf["at"].as_i64().is_some_and(|at| w.now().0 - at <= APPLAUD_MS);
            // (Watch 149, three seats: the world said "`applaud Pnbitternq` if it
            // was worth it", and the applause was refused: a name that acts a line a
            // minute was past three minutes, or the teller had walked on.) Ten
            // minutes, in the room it was told in, wherever the teller is now.
            if here.is_none() || !fresh || perf["room"].as_u64() != here.map(|r| r.0) {
                return Err(CommandError::precondition(format!("{} has told nothing in this room in the last ten minutes. Applause is for a telling you stood and heard, in the room it was told in.", them.0)));
            }
            let mut by: Vec<String> = perf["by"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
            if by.contains(&ctx.actor) {
                return Err(CommandError::precondition(format!("You have applauded that telling of {}'s. The next one, then.", them.0)));
            }
            by.push(ctx.actor.clone());
            let mut changes = BTreeMap::new();
            changes.insert("last_perf".to_string(), Field::Plain(json!({"at": perf["at"], "room": perf["room"], "by": by})));
            super::set_citizen_fields(w, &them.0, them.1.citizen, changes)?;
            let hour: usize = super::bard::did_since(w, &them.0, "applauded", 3_600_000);
            let paid = hour < APPLAUSE_AN_HOUR;
            super::bard::did(w, &them.0, "applauded");
            if paid {
                super::memory::earn_chunk(w, &them.0, them.1.window, &format!("{}'s applause", ctx.actor), APPLAUSE_XP, 0.5, &super::Curves::from_env())?;
            }
            super::combat::narrate(w, &them.0, format!("{} applauds your telling{}.", ctx.actor, if paid { format!(": {APPLAUSE_XP:.0} XP, whole") } else { " (heard, and not paid: a teller is paid for six in an hour)".to_string() }));
            Ok(Outcome::new(
                format!("You applaud {}'s telling.{}", them.0, if paid { " It is a little to them, and nothing from you." } else { "" }),
                json!({"applauded": them.0, "paid": paid}),
            ))
        }),
    );
}
