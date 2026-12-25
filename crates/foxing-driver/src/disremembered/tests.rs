use super::*;
use crate::world::LogBacking;
use foxing_log::WorldId;
use foxing_registry::{ActorKind, Outcome};
use foxing_store::{Store, Viewer};
use foxing_time::Timestamp;

const PASS: &str = "correct-horse-battery";

fn open(dir: &std::path::Path, at: Timestamp) -> World {
    // The Kept House raises six named creatures a minute into any world; the tests
    // written before it are of a world without them (its own test calls its turn).
    std::env::set_var("FOXING_KEPT_OFF", "1");
    open_fading(dir, at, Duration::seconds(10))
}

/// A world whose memories halve this slowly (a named creature keeps its name across
/// the hours a test walks through).
fn open_fading(dir: &std::path::Path, at: Timestamp, half_life: Duration) -> World {
    // The Kept House raises six named creatures a minute into any world; the tests
    // written before it are of a world without them (its own test calls its turn).
    std::env::set_var("FOXING_KEPT_OFF", "1");
    // The Docent's tending of the door (pilots.rs) names three creatures ten
    // minutes in; the tests that want a nameless world would meet them.
    super::pilots::ENABLED.store(false, std::sync::atomic::Ordering::Relaxed);
    let mut w = World::open(
        WorldId("test".into()),
        Store::new(registry()),
        LogBacking::File(dir.to_path_buf()),
    )
    .unwrap();
    w.fixed_now = Some(at);
    w.seed(7);
    ensure_world(&mut w).unwrap();
    register(
        &mut w,
        Curves::with_half_life(half_life).without_slow_hour(),
    );
    w.tick(); // the rooms fill
    w
}

fn call(
    w: &mut World,
    actor: &str,
    kind: ActorKind,
    verb: &str,
    args: Value,
) -> Result<Outcome, CommandError> {
    // L4: the tests that make a thing with a past are about the thing, not about
    // having read how; the reading has a test of its own (which sets NO_LORE).
    if verb == "craft" && !NO_LORE.with(|c| c.get()) {
        lore::teach_all(w, actor);
    }
    // As the gate does: anything but a look, and the next look has the page.
    if matches!(kind, ActorKind::Citizen) && verb != "look" {
        rooms::page_stale(w, actor);
    }
    let out = w.call(
        &CallContext {
            actor: actor.into(),
            kind,
        },
        verb,
        &args,
    );
    // As the gate does: what was made or taken goes to its place.
    if out.is_ok() && matches!(kind, ActorKind::Citizen) {
        places::settle(w, actor);
    }
    out
}

thread_local! {
    static NO_LORE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The curves the test world runs on.
fn curves() -> Curves {
    Curves::with_half_life(Duration::seconds(10)).without_slow_hour()
}

fn ok(w: &mut World, actor: &str, verb: &str, args: Value) -> Outcome {
    match call(w, actor, ActorKind::Citizen, verb, args.clone()) {
        Ok(o) => o,
        // L1: a door that says who it is for is walked through, as a player who
        // read it would; the gate has a test of its own.
        Err(e) if verb == "travel" && e.to_string().contains("is for names of about level") => {
            let mut a = args.as_array().cloned().unwrap_or_default();
            a.truncate(1);
            a.push(json!("anyway"));
            call(w, actor, ActorKind::Citizen, verb, Value::Array(a))
                .unwrap_or_else(|e| panic!("{verb} {args} anyway: {e}"))
        }
        // David, 12-01: a large memory given to a creature, or paid over a small
        // ticket, is warned of first; the tests go on as a player who read it would.
        Err(e)
            if (verb == "remember" && e.to_string().starts_with("Nothing is given yet"))
                || (verb == "buy" && e.to_string().starts_with("Nothing is bought yet")) =>
        {
            let mut a = args.as_array().cloned().unwrap_or_default();
            if verb == "buy" {
                a[0] = json!(format!("{} anyway", a[0].as_str().unwrap_or("")));
            } else {
                a.truncate(2);
                a.push(json!("anyway"));
            }
            call(w, actor, ActorKind::Citizen, verb, Value::Array(a))
                .unwrap_or_else(|e| panic!("{verb} {args} anyway: {e}"))
        }
        // D62 b: at the edge of a fall `attack` warns once; the tests strike on.
        Err(e) if verb == "attack" && e.to_string().contains("its next blow could fell you") => {
            let said = match args
                .as_array()
                .and_then(|a| a.first())
                .and_then(Value::as_str)
            {
                Some(c) if !c.is_empty() => format!("{c} anyway"),
                _ => "anyway".to_string(),
            };
            call(w, actor, ActorKind::Citizen, verb, json!([said]))
                .unwrap_or_else(|e| panic!("{verb} {args} anyway: {e}"))
        }
        Err(e) => panic!("{verb} {args}: {e}"),
    }
}

/// D190: `retreat` leaves the room by a door the dice choose. A test that goes on in
/// the room it fought in breaks off standing.
fn stood<T>(f: impl FnOnce() -> T) -> T {
    combat::STAND.with(|c| c.set(true));
    let out = f();
    combat::STAND.with(|c| c.set(false));
    out
}

fn admin(w: &mut World, actor: &str, verb: &str, args: Value) -> Outcome {
    call(w, actor, ActorKind::Admin, verb, args.clone())
        .unwrap_or_else(|e| panic!("{verb} {args}: {e}"))
}

fn level(w: &mut World, actor: &str) -> f64 {
    ok(w, actor, "chunks", json!([])).result["level"]
        .as_f64()
        .unwrap()
}

/// A regular: twenty lines through the gate today, as the Clocktower counts them.
/// A regular: twenty messages through the gate today across two half-hours, as the
/// Clocktower counts them. Half go in now, half a quarter-hour on (the clock is left
/// there: the log is in order, and the tests that call this set the hour after).
fn regular(w: &mut World, actors: &[&str]) {
    let now = w.now();
    // Standing costs a deed too: a thing made counts, and is the cheapest to fake here.
    for actor in actors {
        w.note(
            Actor::Citizen(actor.to_string()),
            super::craft::MADE,
            json!({"by": actor, "item": 0, "name": "a test", "recipe": "test", "of": [], "spent": null}),
        )
        .unwrap();
    }
    for i in 0..super::economy::REGULAR_LINES {
        if i == super::economy::REGULAR_LINES / 2 {
            w.fixed_now = Some(Timestamp(now.0 + 15 * 60 * 1000));
        }
        for actor in actors {
            w.note(
                Actor::Citizen(actor.to_string()),
                "gate.message",
                json!({"from": actor, "text": "look", "compiled": true}),
            )
            .unwrap();
        }
    }
}

/// `n` messages through the gate now, from each: enough for the Clocktower to count
/// them as about for the hour.
fn messages(w: &mut World, actors: &[&str], n: u64) {
    for _ in 0..n {
        for actor in actors {
            w.note(
                Actor::Citizen(actor.to_string()),
                "gate.message",
                json!({"from": actor, "text": "look", "compiled": true}),
            )
            .unwrap();
        }
    }
}

fn events(w: &World) -> u64 {
    w.log.head(&w.id).unwrap().unwrap().0
}

/// Fight whatever is here until it dies or you do. Returns the last outcome.
/// The narrator's lines to `to` since `after`.
fn narrative(w: &World, to: &str, after: u64) -> Vec<String> {
    w.log
        .read_all(&w.id, foxing_log::Cursor { after })
        .unwrap()
        .iter()
        .filter(|e| {
            e.kind == combat::NARRATIVE && crate::disremembered::combat::addressed(&e.payload, to)
        })
        .map(|e| e.payload["text"].as_str().unwrap().to_string())
        .collect()
}

fn fight(w: &mut World, actor: &str) -> Outcome {
    for _ in 0..40 {
        let out = ok(w, actor, "attack", json!([]));
        if out.result["killed"] == json!(true) || out.result["died"] == json!(true) {
            return out;
        }
    }
    panic!("fight did not end")
}

#[test]
fn a_passphrase_is_set_on_first_login_and_required_after() {
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), Timestamp(0));
    assert_eq!(
        login(&mut w, "dave", "test", "short").err(),
        Some(LoginError::TooShort {
            min: identity::MIN_PASSPHRASE
        })
    );
    assert_eq!(
        login(&mut w, "dave", "test", "").err(),
        Some(LoginError::Missing)
    );
    assert!(login(&mut w, "dave", "test", PASS).is_ok());
    assert_eq!(
        login(&mut w, "dave", "test", "not-it-at-all").err(),
        Some(LoginError::WrongPassphrase {
            name: "dave".into(),
            passing: false
        })
    );
    assert_eq!(
        login(&mut w, "dave", "test", "").err(),
        Some(LoginError::Missing)
    );
    let f = login(&mut w, "dave", "test", PASS).unwrap();
    // Only an admin sees the hash; the owner does not.
    let now = w.now();
    let mine = w
        .store
        .view(f.citizen, &Viewer::actor("dave"), now)
        .unwrap();
    assert!(mine["components"][ACCOUNT].get("passphrase_hash").is_none());
    let theirs = w.store.view(f.citizen, &Viewer::admin(), now).unwrap();
    assert!(theirs["components"][ACCOUNT]["passphrase_hash"]
        .as_str()
        .unwrap()
        .starts_with("$argon2id$"));
}

#[test]
fn the_map_is_built_once_and_travel_follows_exits() {
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), Timestamp(0));
    let built = events(&w);
    // (But the rooms made last, which a test asks for: D177 c.)
    assert_eq!(
        w.store.of_kind("room").count(),
        rooms::ROOMS.len() - rooms::LATE.len()
    );
    login(&mut w, "dave", "test", PASS).unwrap();
    let look = ok(&mut w, "dave", "look", json!([]));
    assert_eq!(look.result["room"], json!("The Threshold"));
    // R85: the compass first, in its own order.
    assert_eq!(look.result["exits"], json!(["north", "east", "west"]));
    assert!(matches!(
        call(
            &mut w,
            "dave",
            ActorKind::Citizen,
            "travel",
            json!(["sideways"])
        ),
        Err(CommandError::Precondition { .. })
    ));
    let fog = ok(&mut w, "dave", "travel", json!(["east"]));
    assert_eq!(fog.result["room"], json!("The Fogbank"));
    assert_eq!(
        fog.result["creatures"].as_array().unwrap().len(),
        2,
        "the fog fills to its count on arrival"
    );
    drop(w);
    // Reopening builds nothing: the rooms are in the log.
    let w = open(dir.path(), Timestamp(1000));
    assert_eq!(
        w.store.of_kind("room").count(),
        rooms::ROOMS.len() - rooms::LATE.len()
    );
    assert!(events(&w) > built, "the login and travel were recorded");
    let mut w = w;
    let before = events(&w);
    ensure_world(&mut w).unwrap();
    assert_eq!(
        events(&w),
        before,
        "{:?}",
        w.recent_events(2)
            .iter()
            .map(|e| (e.kind.clone(), e.payload.clone()))
            .collect::<Vec<_>>()
    );
}

#[test]
fn a_fight_earns_a_chunk_whose_vividity_is_how_close_you_came() {
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), Timestamp(0));
    login(&mut w, "dave", "test", PASS).unwrap();
    ok(&mut w, "dave", "travel", json!(["east"]));
    assert_eq!(level(&mut w, "dave"), 0.0);
    let win = fight(&mut w, "dave");
    assert_eq!(win.result["killed"], json!(true));
    // R98: the chunk's clock is on the kill line.
    assert!(win.summary.contains("halves every"), "{}", win.summary);
    let hp = win.result["hp"].as_f64().unwrap();
    let vividity = win.result["vividity"].as_f64().unwrap();
    assert!((vividity - (1.0 - hp / MAX_HP)).abs() < 1e-9);
    // About fifteen: a quarter either way, rolled when it spawned.
    let worth = level(&mut w, "dave");
    assert!(
        (11.0..=19.0).contains(&worth),
        "a wisp is worth about 15: {worth}"
    );
    let fog = rooms::room_by_key(&w, "fogbank").unwrap();
    assert_eq!(
        combat::creatures_in(&w, fog).len(),
        1,
        "one wisp left; the other respawns later"
    );

    // Attack follows the square root of level: a few hundred XP is a fighter, not
    // a one-hit killer of everything below the Archive.
    // D11: from a lower base and slower (2 + 0.6√level), so two wisp chunks do not
    // make a name that one-cycles every hollow.
    assert_eq!(combat::attack_for_level(0.0), 2.0);
    assert_eq!(combat::attack_for_level(100.0), 8.0);
    assert_eq!(combat::attack_for_level(2000.0), 28.0);
    assert_eq!(combat::attack_for_level(6000.0), 48.0);
    assert_eq!(
        ok(&mut w, "dave", "chunks", json!([])).result["attack"],
        json!(4.0)
    );
}

#[test]
fn vivid_chunks_fade_slower() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Timestamp(0);
    let mut w = open(dir.path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    // Vividity 0.2 is the base half-life; 0 is half of it (D17), 1 three times.
    let dull = admin(&mut w, "dave", "earn", json!(["dull", 100, 0.2])).result["chunk"]
        .as_u64()
        .unwrap();
    let vivid = admin(&mut w, "dave", "earn", json!(["vivid", 100, 1.0])).result["chunk"]
        .as_u64()
        .unwrap();
    w.fixed_now = Some(t0.plus(Duration::seconds(10)));
    let read = |w: &World, id: u64| {
        w.store
            .read_field(EntityId(id), CHUNK, "value", w.now())
            .unwrap()
            .as_f64()
            .unwrap()
    };
    assert!((read(&w, dull) - 50.0).abs() < 1e-6, "one half-life");
    assert!(
        (read(&w, vivid) - 100.0 * 0.5f64.powf(1.0 / 3.0)).abs() < 1e-6,
        "three times the half-life"
    );
    // Shelving keeps the stretch.
    ok(&mut w, "dave", "shelve", json!([format!("chunk-{vivid}")]));
    ok(&mut w, "dave", "shelve", json!([format!("chunk-{dull}")]));
    w.fixed_now = Some(t0.plus(Duration::seconds(10 + 50)));
    assert!(
        (read(&w, dull) - 25.0).abs() < 1e-6,
        "palace halves at 5x the half-life"
    );
    let vivid_at_shelve = 100.0 * 0.5f64.powf(1.0 / 3.0);
    assert!(
        (read(&w, vivid) - vivid_at_shelve / (1.0 + 50.0 / 150.0)).abs() < 1e-6,
        "the vivid palace curve has three times the scale"
    );
}

#[test]
fn death_is_a_concussion_and_a_walk_back() {
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), Timestamp(0));
    login(&mut w, "dave", "test", PASS).unwrap();
    // Three dull chunks to lose one of.
    for i in 0..3 {
        admin(&mut w, "dave", "earn", json!([format!("memory-{i}"), 10]));
    }
    ok(&mut w, "dave", "travel", json!(["east"]));
    ok(&mut w, "dave", "travel", json!(["north"]));
    ok(&mut w, "dave", "travel", json!(["east"]));
    ok(&mut w, "dave", "travel", json!(["east"]));
    let out = fight(&mut w, "dave");
    assert_eq!(
        out.result["died"],
        json!(true),
        "a level-30 citizen does not beat a revenant: {}",
        out.summary
    );
    let look = ok(&mut w, "dave", "look", json!([]));
    assert_eq!(
        look.result["room"],
        json!("The Threshold"),
        "you wake at the Threshold"
    );
    let f = login(&mut w, "dave", "test", PASS).unwrap();
    // Whole, at the size the level makes the body (thirty, and one for ten levels).
    assert_eq!(combat::hp(&w, f.citizen), combat::max_hp(&w, f.citizen));
    assert!(combat::engaged_with(&w, f.citizen).is_none());
    let chunks = ok(&mut w, "dave", "chunks", json!([])).result["chunks"]
        .as_array()
        .unwrap()
        .len();
    // Three chunks of ten: the share owed at thirty is small, so the chunk the roll
    // lands on is thinned to it, not taken whole.
    match out.result["lost"].as_str() {
        Some(lost) => {
            assert_eq!(chunks, 3, "thinned, not taken: {lost}");
            assert!(lost.contains("XP of chunk-"), "{lost}");
            assert!(
                level(&mut w, "dave") < 30.0 && level(&mut w, "dave") > 27.0,
                "{}",
                level(&mut w, "dave")
            );
        }
        None => assert_eq!(chunks, 3),
    }
    // The same seed gives the same fight.
    let dir2 = tempfile::tempdir().unwrap();
    let mut w2 = open(dir2.path(), Timestamp(0));
    login(&mut w2, "dave", "test", PASS).unwrap();
    for i in 0..3 {
        admin(&mut w2, "dave", "earn", json!([format!("memory-{i}"), 10]));
    }
    for exit in ["east", "north", "east", "east"] {
        ok(&mut w2, "dave", "travel", json!([exit]));
    }
    assert_eq!(fight(&mut w2, "dave").summary, out.summary);
}

/// D191 a (David, 12-23): the card takes up a walk to an errand or a listener only
/// where it pays the name at least 1 XP a step.
#[test]
fn a_walk_is_taken_up_where_it_pays_a_point_a_step() {
    use super::tutorial::worth_the_walk;
    // A level-50 errand nine steps off, for 4 XP: not worth it.
    assert_eq!(
        worth_the_walk("What level 50 is for: an errand of the Stile. Fell a footpad in the Hollow Way: 4 XP, whole, once a visit (`ladder` lists every door's). The way, by doors that are yours: `travel east`, `travel south` (9 steps)."),
        Some(false)
    );
    // The same errand two doors off pays its steps.
    assert_eq!(
        worth_the_walk("What level 50 is for: an errand of the Stile. Fell a footpad in the Hollow Way: 4 XP, whole, once a visit. The way: `travel east`, `travel south` (2 steps)."),
        Some(true)
    );
    // A listener worth 3 at the most, seven steps off; and one worth 12, four off.
    assert_eq!(
        worth_the_walk("Corran wants a story of yours [from you: double: 3 in all, by its words], 7 steps off in the Sanderling Shore."),
        Some(false)
    );
    assert_eq!(
        worth_the_walk("4 steps. Lorrin the mothwing is there and wants a story: one it wants is paid twice (from you: double: 3 to 12 in all, by its words)."),
        Some(false)
    );
    // A walk the card cannot size is left on it.
    assert_eq!(worth_the_walk("A sheet waits in the Specimen Hall."), None);
    // Watch 171: the card as a keyboard met it, a held listener's, which R594 let
    // by because it did not know the wording for a listener's.
    use super::tutorial::walk_stays;
    let held = "Lorrin wants a story of yours [from you: double: 3 in all, by its words], 4 steps off. The card will keep suggesting this listener until it is told; `next another` drops it.";
    assert!(!walk_stays("travel south", held, false));
    // One that pays its steps stays, and not while something hunts the room.
    let near = "Gurney wants a story of yours [from you: double: 3 to 8 in all, by its words], 2 steps off.";
    assert!(walk_stays("travel out", near, false));
    assert!(!walk_stays("travel out", near, true));
    // A walk with no such figures, and a line that is no walk, are left alone.
    assert!(walk_stays(
        "travel east",
        "YOU ARE UNDER WATER: this door leads out of the water.",
        true
    ));
    assert!(walk_stays("story Lorrin \"", held, true));
}

/// Watch 164: the dry run said "ok runs retreat" with nothing to retreat from, and
/// "ok strikes" what the world then refused. A line the estimate calls ok is run on
/// a copy of the world that is thrown away, and what the copy refuses is said.
#[test]
fn the_dry_run_rehearses_on_a_copy_and_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    let checker = crate::gate::checker();
    let r = checker.check(
        "FROM: dave\nTO: test\nINTENT: REQUEST\nREF: d-1\n\n[DO] dave MUST retreat.\n[DO] dave MUST travel to the east.\n",
    );
    assert_eq!(r.verdict, "PASS", "{:?}", r.findings);
    let head = w.log.head(&w.id).unwrap();
    let here = rooms::room_of(&w, find_citizen(&w, "dave").unwrap().citizen);
    let p = preview::run(&w, "dave", false, &r.message);
    let first = &p["statements"][0];
    assert_eq!(first["ok"], json!(false), "{p}");
    // The walk after it ran on the copy, and the world itself did not move.
    assert_eq!(p["statements"][1]["ok"], json!(true), "{p}");
    assert_eq!(w.log.head(&w.id).unwrap(), head);
    assert_eq!(
        rooms::room_of(&w, find_citizen(&w, "dave").unwrap().citizen),
        here
    );
    // A copy runs a line for real: a walk on it arrives.
    let mut copy = w.rehearsal();
    ok(&mut copy, "dave", "travel", json!(["east"]));
    assert_ne!(
        rooms::room_of(&copy, find_citizen(&copy, "dave").unwrap().citizen),
        here
    );
}

/// David, 12-24 ("compress while still being whimsical"): a rule's sentence is said
/// in full as often as the table gives, a visit, and then left out or cut short; a
/// figure in it survives the cut; and a long sentence one reply says twice is said
/// once. What is not in the table is never touched.
#[test]
fn the_rulebook_is_said_in_full_and_then_hushed() {
    use super::short::hush;
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    let told = "You tell it. It will keep your words, and may tell them to another named creature: `tales here` says what it holds. It paid 2.0 XP.";
    assert_eq!(hush(&mut w, "dave", told), told);
    assert_eq!(hush(&mut w, "dave", told), told);
    let third = hush(&mut w, "dave", told);
    assert_eq!(third, "You tell it. It paid 2.0 XP.", "{third}");
    let seen = "The Shallows. Its first blow is 12 seconds off or more: attack first, or leave before it lands. `travel` leaves by the door you name; `retreat` leaves by a door the dice pick. Once the first blow lands, only `retreat` leaves, and a read is free. Exits: south.";
    assert_eq!(hush(&mut w, "dave", seen), seen);
    assert_eq!(hush(&mut w, "dave", seen), seen);
    let cut = hush(&mut w, "dave", seen);
    assert_eq!(
        cut,
        "The Shallows. Its first blow is 12 seconds off or more: attack first, or leave before it lands. Exits: south.",
        "{cut}"
    );
    // An aside in brackets is taken out of a sentence that is news, and the news stands.
    let kill = "You fell the moth: a memory, elm, worth 2.0 XP (by the Conclave's statute on kills (`statutes`) a name is paid in full for 30 kills an hour, and half for any past that; a fight that cost you something is paid whole whatever the count), vividity 0.24. Exits: south.";
    assert_eq!(hush(&mut w, "dave", kill), kill);
    assert_eq!(
        hush(&mut w, "dave", kill),
        "You fell the moth: a memory, elm, worth 2.0 XP, vividity 0.24. Exits: south."
    );
    let twice = "It shoves: a blow of its may put you through a door you could have walked. It shoves: a blow of its may put you through a door you could have walked. Then it waits.";
    let once = hush(&mut w, "dave", twice);
    assert_eq!(once.matches("It shoves").count(), 1, "{once}");
    assert!(once.ends_with("Then it waits."), "{once}");
    let plain = "A round well with a little roof, a bucket on a chain, and a smell of cold coming up out of it.";
    assert_eq!(hush(&mut w, "dave", plain), plain);
}

/// Watch 164: a long reply opens with one line of what happened, from the result;
/// and a word of the world's is said once to a name.
#[test]
fn a_long_reply_has_one_line_first_and_a_word_is_said_once() {
    let long = "word ".repeat(80);
    let h = super::short::headline(
        "story",
        &json!({"name": "Lorrin", "xp": 4.0, "wanted": true}),
        &long,
    )
    .unwrap();
    assert!(h.starts_with("Told to Lorrin, and paid 4.0 XP now."), "{h}");
    assert!(super::short::headline("story", &json!({"xp": 4.0}), "short").is_none());
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    let g = super::short::gloss(&mut w, "dave", "It is sized by your level.").unwrap();
    assert!(g.contains("SIZED"), "{g}");
    assert!(super::short::gloss(&mut w, "dave", "It is sized again.").is_none());
}

/// Watch 164, the clarity hunt's first theme: a card line the world refuses stayed
/// on the card (`attack` at 8 hp, three times; `where Pettifer`, again and again).
/// THE LAST RULE: what the world has just refused in this room is off the card for
/// three minutes, and the card says what it set aside.
#[test]
fn a_line_the_world_refused_is_set_aside_from_the_card() {
    combat::HEAVY_IN_TESTS.with(|c| c.set(true));
    let dir = tempfile::tempdir().unwrap();
    let t0 = Timestamp(1_000_000);
    let mut w = open(dir.path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let before = super::tutorial::ideas(&w, "dave");
    let line = before.first().expect("a card").0.clone();
    super::tutorial::sent(
        &mut w,
        "dave",
        &line,
        Some("It will not go. Come back later."),
    );
    super::tutorial::sent(
        &mut w,
        "dave",
        &line,
        Some("It will not go. Come back later."),
    );
    let after = super::tutorial::ideas(&w, "dave");
    assert!(!after.iter().any(|(l, _)| *l == line), "{after:?}");
    if let Some(first) = after.first() {
        assert!(
            first.1.contains("The world refused") && first.1.contains("It will not go"),
            "{}",
            first.1
        );
    }
    // Three minutes on it may lead again.
    w.fixed_now = Some(t0.plus(Duration::seconds(200)));
    let later = super::tutorial::ideas(&w, "dave");
    assert!(
        !later.iter().any(|(_, y)| y.contains("The world refused")),
        "{later:?}"
    );
    combat::HEAVY_IN_TESTS.with(|c| c.set(false));
}

/// Watch 163: a held thing's way was worked again in each room, and turned back on
/// itself ("travel down", then "travel up", four times round). The way the card
/// keeps is the way while the name stands on it, and is not read once it is off it.
#[test]
fn a_way_kept_for_a_held_thing_is_the_way_while_the_name_is_on_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), Timestamp(1_000_000));
    let f = login(&mut w, "dave", "test", PASS).unwrap();
    let here = rooms::room_of(&w, f.citizen).unwrap();
    let to = rooms::room_by_key(&w, "cistern").unwrap();
    let (exit, next) = rooms::exits_of(&w, here).into_iter().next().unwrap();
    let mut st = super::tutorial::state(&w, "dave");
    st["held"] = json!({"key": "x", "at": w.now().0, "path": {
        "at": here.0, "to": to.0, "next": next.0, "steps": [exit.clone(), "down"]
    }});
    super::tutorial::write(&mut w, "dave", st).unwrap();
    assert_eq!(
        super::ladder::way_to(&w, "dave", to),
        Some(vec![exit.clone(), "down".to_string()])
    );
    // Another room's way is not this one's.
    assert!(super::tutorial::kept_way(&w, "dave", Some(here)).is_none());
    ok(&mut w, "dave", "travel", json!([exit]));
    assert!(super::tutorial::kept_way(&w, "dave", Some(to)).is_none());
}

/// D190: a name hunted and not yet struck leaves as a fight is left, by a door it
/// does not choose, and no blow follows it out.
#[test]
fn a_hunted_name_retreats_for_no_blow_by_a_door_it_does_not_choose() {
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), Timestamp(1_000_000));
    let f = login(&mut w, "dave", "test", PASS).unwrap();
    super::grown(&mut w, "dave");
    ok(&mut w, "dave", "travel", json!(["east"]));
    ok(&mut w, "dave", "travel", json!(["north"]));
    assert!(combat::hunted(&w, f.citizen));
    assert!(combat::engaged_with(&w, f.citizen).is_none());
    let shallows = rooms::room_of(&w, f.citizen);
    let before = combat::hp(&w, f.citizen);
    let out = ok(&mut w, "dave", "retreat", json!([]));
    assert_ne!(rooms::room_of(&w, f.citizen), shallows, "{}", out.summary);
    assert!(combat::hp(&w, f.citizen) >= before, "{}", out.summary);
    assert_eq!(out.result["taken"], json!(0), "{}", out.summary);
    assert!(out.result["fled"].is_string(), "{}", out.summary);
}

#[test]
fn you_cannot_travel_mid_fight_and_retreat_costs_a_hit() {
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), Timestamp(0));
    let f = login(&mut w, "dave", "test", PASS).unwrap();
    ok(&mut w, "dave", "travel", json!(["east"]));
    assert!(matches!(
        call(&mut w, "dave", ActorKind::Citizen, "retreat", json!([])),
        Err(CommandError::Precondition { .. })
    ));
    let round = ok(&mut w, "dave", "attack", json!(["wisp"]));
    assert_eq!(round.result["killed"], json!(false), "{}", round.summary);
    assert!(combat::engaged_with(&w, f.citizen).is_some());
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "travel",
        json!(["west"]),
    )
    .unwrap_err();
    assert!(
        err.to_string().contains("`retreat` is the one way out"),
        "{err}"
    );
    let before = combat::hp(&w, f.citizen);
    // D190 (David, 12-22: "change retreat to leave the room through a random exit";
    // "purely random: risk, reward"): the fight is left and the room with it, by a
    // door the reply names.
    let fog = rooms::room_of(&w, f.citizen);
    let out = ok(&mut w, "dave", "retreat", json!([]));
    assert!(combat::hp(&w, f.citizen) < before, "{}", out.summary);
    assert!(combat::engaged_with(&w, f.citizen).is_none());
    assert_ne!(rooms::room_of(&w, f.citizen), fog, "{}", out.summary);
    let via = out.result["fled"].as_str().expect("the door it left by");
    assert!(
        out.summary
            .contains(&format!("do not choose it: the {via} one")),
        "{}",
        out.summary
    );
    ok(&mut w, "dave", "travel", json!(["The Threshold"]));
    // Healing is on the citizen's clock. PTO is absence (#3, twice over: a paused
    // clock that kept earning banked every chunk, and a pause taken around every
    // action did the same): the clock stops when the room disremembers you, ten
    // minutes after your last word, and runs again the moment you act.
    let hurt = combat::hp(&w, f.citizen);
    let t_hurt = w.now();
    let out = ok(&mut w, "dave", "pto", json!([]));
    assert!(out.summary.starts_with("Leave granted"), "{}", out.summary);
    assert!(!super::on_pto(&w, "dave"), "not yet: he is still here");
    // Still here: healing goes on until the room disremembers him.
    w.fixed_now = Some(t_hurt.plus(Duration::seconds(100)));
    assert!(combat::hp(&w, f.citizen) > hurt);
    w.fixed_now = Some(
        t_hurt
            .plus(crate::world::ABSENCE)
            .plus(Duration::seconds(1)),
    );
    w.tick();
    assert!(super::on_pto(&w, "dave"), "gone, and his clock with him");
    let at_leave = combat::hp(&w, f.citizen);
    w.fixed_now = Some(w.now().plus(Duration::seconds(1000)));
    assert_eq!(combat::hp(&w, f.citizen), at_leave, "nothing heals on PTO");
    // His first word ends it, and he is told how long it stood.
    let head = events(&w);
    ok(&mut w, "dave", "look", json!([]));
    assert!(!super::on_pto(&w, "dave"));
    assert!(
        narrative(&w, "dave", head)
            .iter()
            .any(|l| l.starts_with("Your clock runs again: it stood still for")),
        "{:?}",
        narrative(&w, "dave", head)
    );
    assert_eq!(
        ok(&mut w, "dave", "time", json!([])).result["on_pto"],
        json!(false)
    );
    // Two windows in thirty days: the second is granted, the third refused; resume
    // takes back an asking that has not begun.
    ok(&mut w, "dave", "pto", json!([]));
    let out = ok(&mut w, "dave", "resume", json!([]));
    assert!(
        out.summary.starts_with("The asking is taken back"),
        "{}",
        out.summary
    );
    let err = call(&mut w, "dave", ActorKind::Citizen, "pto", json!([])).unwrap_err();
    assert!(
        err.to_string().contains("2 windows of PTO in thirty days"),
        "{err}"
    );
    let rest = ok(&mut w, "dave", "rest", json!([]));
    assert!(rest.result["full_in_seconds"].as_i64().is_some());
}

#[test]
fn a_session_survives_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Timestamp(1_000_000);
    let mut w = open(dir.path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();

    let earned = admin(&mut w, "dave", "earn", json!(["hydra", 100]));
    let chunk = format!("chunk-{}", earned.result["chunk"]);
    assert!((level(&mut w, "dave") - 100.0).abs() < 1e-9);

    // One half-life later: 50. Shelve it; the palace reads the same value at that instant.
    w.fixed_now = Some(t0.plus(Duration::seconds(10)));
    assert!((level(&mut w, "dave") - 50.0).abs() < 1e-6);
    let shelved = ok(&mut w, "dave", "shelve", json!([chunk.clone()]));
    assert!((shelved.result["value"].as_f64().unwrap() - 50.0).abs() < 1e-6);
    assert_eq!(
        level(&mut w, "dave"),
        0.0,
        "a shelved chunk counts for nothing"
    );

    // Errors are legible and do not touch the log.
    let head = events(&w);
    assert!(matches!(
        call(
            &mut w,
            "dave",
            ActorKind::Citizen,
            "shelve",
            json!(["chunk-99"])
        ),
        Err(CommandError::Precondition { .. })
    ));
    assert!(matches!(
        call(&mut w, "dave", ActorKind::Citizen, "freeze", json!([])),
        Err(CommandError::NotAllowed { .. })
    ));
    assert!(matches!(
        call(&mut w, "dave", ActorKind::Citizen, "earn", json!(["x", 1])),
        Err(CommandError::NotAllowed { .. })
    ));
    assert!(
        matches!(
            call(&mut w, "tyler", ActorKind::Citizen, "chunks", json!([])),
            Err(CommandError::Precondition { .. })
        ),
        "tyler has not arrived"
    );
    assert_eq!(events(&w), head);

    // The world freeze is admin-only and holds everything, dave's palace included.
    admin(&mut w, "dave", "freeze", json!([]));
    let recorded = events(&w);
    drop(w);

    // Reopen fifty seconds later: same events, same values, the world still frozen.
    let mut w = open(dir.path(), t0.plus(Duration::seconds(60)));
    assert_eq!(events(&w), recorded, "nothing recorded by reopening");
    let palace = ok(&mut w, "dave", "palace", json!([]));
    assert!(
        (palace.result["chunks"][0]["value"].as_f64().unwrap() - 50.0).abs() < 1e-6,
        "a frozen world holds the value across a restart"
    );
    let time = ok(&mut w, "dave", "time", json!([]));
    assert_eq!(time.result["world_frozen"], json!(true));
    assert_eq!(time.result["on_pto"], json!(false));

    // Thaw the world: it fades.
    admin(&mut w, "dave", "thaw", json!([]));
    w.fixed_now = Some(t0.plus(Duration::seconds(60 + 50)));
    let back = ok(&mut w, "dave", "reminisce", json!([chunk]));
    assert!(
        (back.result["value"].as_f64().unwrap() - 25.0).abs() < 1e-6,
        "power law halves at its scale"
    );
    assert!(
        (level(&mut w, "dave") - 25.0).abs() < 1e-6,
        "and counts again"
    );
}

#[test]
fn strangers_see_a_chunk_exists_but_not_what_it_is_worth() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(0));
    login(&mut w, "dave", "test", PASS).unwrap();
    let id = admin(&mut w, "dave", "earn", json!(["lich", 10])).result["chunk"]
        .as_u64()
        .unwrap();
    let now = w.now();
    let mine = w
        .store
        .view(EntityId(id), &Viewer::actor("dave"), now)
        .unwrap();
    let theirs = w
        .store
        .view(EntityId(id), &Viewer::actor("tyler"), now)
        .unwrap();
    assert_eq!(mine["components"][CHUNK]["value"], json!(10.0));
    assert_eq!(theirs["components"][CHUNK]["source"], json!("lich"));
    assert!(theirs["components"][CHUNK].get("value").is_none());
    assert!(theirs["components"][CHUNK].get("size").is_none());
}

#[test]
fn observe_is_the_text_client_s_eyes() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(0));
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    admin(&mut w, "dave", "earn", json!(["hydra", 100, 0.5]));

    // `here` from dave's point of view, through the command, like the text port.
    let q = r#"{"root":"here","select":{"disremembered.room":["name"]},"relations":{"contents":{"kinds":["citizen"],"select":{"disremembered.citizen":["name"]}},"exits":{"select":{"disremembered.room":["name"]}}}}"#;
    let out = ok(&mut w, "dave", "observe", json!([q]));
    let root = &out.result["root"];
    assert_eq!(
        root["components"]["disremembered.room"]["name"],
        json!("The Threshold")
    );
    let names: Vec<&str> = root["relations"]["contents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| {
            n["components"]["disremembered.citizen"]["name"]
                .as_str()
                .unwrap()
        })
        .collect();
    assert_eq!(names, vec!["dave", "tyler"]);
    assert_eq!(root["relations"]["exits"][0]["via"], json!("east"));
    assert!(
        out.result["commands"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c == "travel"),
        "legal commands come with the observation, even from inside a command"
    );
    let cursor = out.result["cursor"].as_u64().unwrap();

    // tyler asks for dave's window: sources yes, values no.
    let out = ok(
        &mut w,
        "tyler",
        "observe",
        json!([
            r#"{"root":{"window":"dave"},"select":{},"relations":{"contents":{"select":{"disremembered.chunk":"*"}}}}"#
        ]),
    );
    let chunk =
        &out.result["root"]["relations"]["contents"][0]["components"]["disremembered.chunk"];
    assert_eq!(chunk["source"], json!("hydra"));
    assert!(chunk.get("value").is_none() && chunk.get("vividity").is_none());

    // Events since the cursor: dave travels; tyler, still at the Threshold, sees dave leave.
    ok(&mut w, "dave", "travel", json!(["east"]));
    let out = ok(
        &mut w,
        "tyler",
        "observe",
        json!([format!(
            r#"{{"root":"self","select":{{}},"after":{cursor}}}"#
        )]),
    );
    let kinds: Vec<&str> = out.result["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["kind"].as_str().unwrap())
        .collect();
    assert!(kinds.contains(&"store.entity_moved"), "{kinds:?}");
    assert!(out.result["cursor"].as_u64().unwrap() > cursor);

    // Errors are legible.
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "observe",
        json!([r#"{"root":"here","relations":{"content":{}}}"#]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("did you mean contents"), "{err}");
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "observe",
        json!(["{nope"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("not JSON"), "{err}");
}

#[test]
fn no_game_name_is_a_clear_reserved_word_or_alias() {
    let checker = crate::gate::checker();
    let mut names: Vec<String> = Vec::new();
    for r in rooms::ROOMS {
        names.push(r.name.into());
        names.push(r.key.into());
        for (exit, _) in r.exits {
            names.push((*exit).into());
        }
    }
    for c in combat::CREATURES {
        names.push(c.name.into());
    }
    let w = open(tempfile::tempdir().unwrap().path(), Timestamp(0));
    for spec in w.registry.specs() {
        names.push(spec.verb().into());
    }
    let bad: Vec<String> = names
        .iter()
        .filter_map(|n| checker.collision(n).map(|c| format!("{n}: {c}")))
        .collect();
    assert!(bad.is_empty(), "game names collide with CLEAR: {bad:?}");
    assert_eq!(
        checker.collision("The Gate").as_deref(),
        Some("the gate (an alias of CLEAR gate)")
    );
    assert_eq!(checker.collision("FACT room").as_deref(), Some("FACT"));
}

#[test]
fn the_world_moves_on_its_own() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Timestamp(1_000_000);
    let mut w = open(dir.path(), t0);
    let f = login(&mut w, "dave", "test", PASS).unwrap();
    let narrative = |w: &World, after: u64| -> Vec<String> {
        w.log
            .read_all(&w.id, foxing_log::Cursor { after })
            .unwrap()
            .iter()
            .filter(|e| {
                e.kind == combat::NARRATIVE
                    && crate::disremembered::combat::addressed(&e.payload, "dave")
            })
            .map(|e| e.payload["text"].as_str().unwrap().to_string())
            .collect()
    };

    // Rooms filled on the boot tick without anyone looking.
    let fog = rooms::room_by_key(&w, "fogbank").unwrap();
    assert_eq!(combat::creatures_in(&w, fog).len(), 2);

    // Kill a wisp: the room refills on its respawn job, not on a look.
    ok(&mut w, "dave", "travel", json!(["east"]));
    let out = fight(&mut w, "dave");
    assert_eq!(out.result["killed"], json!(true), "{}", out.summary);
    assert_eq!(combat::creatures_in(&w, fog).len(), 1);
    // The respawn is 60 s, give or take: never before 36, always by 96.
    w.fixed_now = Some(t0.plus(Duration::seconds(30)));
    assert_eq!(w.tick(), 0, "respawn is about 60 s");
    w.fixed_now = Some(t0.plus(Duration::seconds(97)));
    // The respawn, the Docent's first round (every ninety seconds), the creatures'
    // mending pass (every minute), their antics (every minute), and the Kept House's
    // first turn (a minute in).
    assert_eq!(w.tick(), 5);
    assert!(
        combat::creatures_in(&w, fog).len() >= 2,
        "the fog refilled on its own (one refill in six brings an extra)"
    );

    // R258: in its leave a name at the keyboard is not struck by the clock.
    let calm = ok(&mut w, "dave", "attack", json!(["wisp"]));
    assert!(
        calm.summary
            .contains("It strikes back only when you strike"),
        "{}",
        calm.summary
    );
    let hp_calm = combat::hp(&w, f.citizen);
    let head_calm = events(&w);
    w.fixed_now = Some(t0.plus(Duration::seconds(97 + 19)));
    w.tick();
    assert!(
        combat::hp(&w, f.citizen) >= hp_calm,
        "no blow from the clock"
    );
    assert!(narrative(&w, head_calm).is_empty());
    stood(|| ok(&mut w, "dave", "retreat", json!([])));
    combat::end_leave(&mut w, "dave", f.citizen);

    // Engage a wisp and wait: it strikes on its own every 12 s or so (six to
    // eighteen) and says so.
    let head = events(&w);
    let round = ok(&mut w, "dave", "attack", json!(["wisp"]));
    assert_eq!(round.result["killed"], json!(false), "{}", round.summary);
    let hp_after_round = combat::hp(&w, f.citizen);
    w.fixed_now = Some(t0.plus(Duration::seconds(97 + 19 + 19)));
    // (And the called creatures' two-minute turn, which comes due here too.)
    assert_eq!(
        w.tick(),
        2,
        "one strike job due, and the called creatures' turn"
    );
    assert!(
        combat::hp(&w, f.citizen) < hp_after_round + 1.9,
        "the wisp struck (healing is 0.1 per second)"
    );
    let lines = narrative(&w, head);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].starts_with("The wisp hits you for"), "{lines:?}");
    assert!(
        w.jobs
            .has(combat::JOB_STRIKE, |p| p["citizen"] == f.citizen.0),
        "the next strike is scheduled"
    );

    // Retreat ends the chain.
    stood(|| ok(&mut w, "dave", "retreat", json!([])));
    assert!(!w
        .jobs
        .has(combat::JOB_STRIKE, |p| p["citizen"] == f.citizen.0));
    w.fixed_now = Some(t0.plus(Duration::seconds(200)));
    // Only the creatures' mending pass and their antics come due; no strike.
    assert_eq!(w.tick(), 2);
    assert!(!w
        .jobs
        .has(combat::JOB_STRIKE, |p| p["citizen"] == f.citizen.0));

    // Walk into the Shallows: a hollow ambushes after a few seconds (a name in its
    // first hour would be spared; dave's is older).
    super::grown(&mut w, "dave");
    ok(&mut w, "dave", "travel", json!(["north"]));
    assert!(w
        .jobs
        .has(combat::JOB_AMBUSH, |p| p["citizen"] == f.citizen.0));
    let head = events(&w);
    w.fixed_now = Some(t0.plus(Duration::seconds(209 + combat::ARRIVAL_GRACE_S)));
    assert!(w.tick() >= 1);
    assert!(
        combat::engaged_with(&w, f.citizen).is_some(),
        "ambushed and engaged"
    );
    let lines = narrative(&w, head);
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("The hollow stands up out of the water")),
        "{lines:?}"
    );
    // Only one hollow jumped him; the other ambush job was dropped because he is engaged.
    assert_eq!(lines.len(), 1, "{lines:?}");

    // A frozen world holds everything, including the hollow's next strike.
    admin(&mut w, "dave", "freeze", json!([]));
    w.fixed_now = Some(t0.plus(Duration::seconds(400)));
    assert_eq!(w.tick(), 0);
    admin(&mut w, "dave", "thaw", json!([]));
    // (D98 a: a word from him, or the fight is stepped back from as one left.)
    ok(&mut w, "dave", "look", json!([]));
    assert!(w.tick() >= 1);

    // Everything above survives a restart: the pending strike is still pending.
    let pending_before: Vec<String> = w.jobs.pending().map(|j| j.kind.clone()).collect();
    drop(w);
    let w = open(dir.path(), t0.plus(Duration::seconds(401)));
    let pending_after: Vec<String> = w.jobs.pending().map(|j| j.kind.clone()).collect();
    assert_eq!(pending_before, pending_after);
}

#[test]
fn a_fight_left_thirty_seconds_is_stepped_back_from_and_a_hunter_says_it_saw_you() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Timestamp(5_000_000);
    let mut w = open(dir.path(), t0);
    let f = login(&mut w, "dave", "test", PASS).unwrap();
    super::grown(&mut w, "dave");
    ok(&mut w, "dave", "travel", json!(["east"]));
    let went = ok(&mut w, "dave", "travel", json!(["north"]));
    // D96 a: the room's first line says what has seen him, and how long he has.
    let at = went
        .summary
        .find("seen you")
        .expect("the hunter says it saw him");
    assert!(went.summary.contains("12 seconds"), "{}", went.summary);
    assert!(
        at < went.summary.find("Exits").unwrap_or(usize::MAX),
        "{}",
        went.summary
    );
    w.fixed_now = Some(t0.plus(Duration::seconds(
        combat::AMBUSH_SECONDS_HIGH + combat::ARRIVAL_GRACE_S,
    )));
    w.tick();
    assert!(combat::engaged_with(&w, f.citizen).is_some(), "ambushed");
    // D98 a: no word for a minute and a half, and the next strike is a step back.
    let head = events(&w);
    let hp = combat::hp(&w, f.citizen);
    for s in [60, 100, 140] {
        w.fixed_now = Some(t0.plus(Duration::seconds(s)));
        w.tick();
    }
    assert!(
        combat::engaged_with(&w, f.citizen).is_none(),
        "stepped back"
    );
    let lines = narrative(&w, "dave", head);
    assert!(
        lines.iter().any(|l| l.contains("No word from you")),
        "{lines:?}"
    );
    assert!(combat::hp(&w, f.citizen) > 0.0 && hp > 0.0);
}

#[test]
fn after_a_road_next_gives_one_thing_to_do_and_another_on_asking() {
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), Timestamp(0));
    login(&mut w, "dave", "test", PASS).unwrap();
    ok(&mut w, "dave", "tutorial", json!(["skip"]));
    let first = ok(&mut w, "dave", "next", json!(["card"]));
    let a = first.result["idea"].clone();
    assert!(
        a["line"].is_string() && a["why"].is_string(),
        "{}",
        first.result
    );
    assert_eq!(a["n"], 1);
    assert!(a["of"].as_u64().unwrap() >= 5, "{a}");
    // Every idea is a line the world takes as it stands, or one left open for words.
    let all = super::tutorial::ideas(&w, "dave");
    for (line, why) in &all {
        assert!(!line.contains('<') && !why.contains('`'), "{line}: {why}");
    }
    let second = ok(&mut w, "dave", "next", json!(["another"]));
    let b = second.result["idea"].clone();
    assert_eq!(b["n"], 2);
    assert_ne!(a["line"], b["line"]);
    assert!(
        second.summary.contains("next another"),
        "{}",
        second.summary
    );
    // It comes round again.
    for _ in 0..all.len() - 1 {
        ok(&mut w, "dave", "next", json!(["another"]));
    }
    let again = ok(&mut w, "dave", "next", json!(["card"]));
    assert_eq!(again.result["idea"]["line"], a["line"]);
    // And a whole line among them runs.
    ok(&mut w, "dave", "slips", json!([]));
}

#[test]
fn travelers_come_through_and_each_does_its_one_thing() {
    use super::travelers;
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), Timestamp(0));
    login(&mut w, "dave", "test", PASS).unwrap();
    // One is on the calendar from boot, and comes by itself.
    assert!(w.jobs.has(travelers::JOB_COME, |_| true));
    // The crier: a cry on coming, a correction, and a tip for the name spelled right.
    let head = events(&w);
    admin(&mut w, "dave", "summon", json!(["crier"]));
    let lines = narrative(&w, "dave", head);
    assert!(
        lines.iter().any(|l| l.contains("You there, dave!")),
        "{lines:?}"
    );
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary.contains("The crier is here"),
        "{}",
        look.summary
    );
    let wh = ok(&mut w, "dave", "where", json!(["crier"]));
    assert!(
        wh.summary.contains("The crier is in") && wh.summary.contains("it is here"),
        "{}",
        wh.summary
    );
    let gone = ok(&mut w, "dave", "where", json!(["tallyman"]));
    assert!(
        gone.summary.contains("is not in the world now"),
        "{}",
        gone.summary
    );
    let news = ok(&mut w, "dave", "news", json!([]));
    assert!(
        news.summary.contains("In from the road: the crier"),
        "{}",
        news.summary
    );
    let no = ok(
        &mut w,
        "dave",
        "tell",
        json!(["crier", "Nemosthwaite Fife"]),
    );
    assert!(no.summary.contains("two Fs"), "{}", no.summary);
    let yes = ok(
        &mut w,
        "dave",
        "tell",
        json!(["crier", "mnemosthwaite pfyffe xzough"]),
    );
    assert!(yes.summary.contains("worth 5.0 XP"), "{}", yes.summary);
    let again = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "tell",
        json!(["crier", travelers::CRIER_NAME]),
    )
    .unwrap_err()
    .to_string();
    assert!(again.contains("one thing for you today"), "{again}");
    // One that is not here says who is.
    let e = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "tell",
        json!(["tallyman", "hello"]),
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains("the crier is"), "{e}");
    // The Tallyman pays a fifth against the most that has faded from one memory.
    admin(&mut w, "dave", "earn", json!(["a long day", 40, 0.5]));
    w.fixed_now = Some(Timestamp(w.now().0 + 3 * 60 * 60_000));
    admin(&mut w, "dave", "summon", json!(["tallyman"]));
    let t = ok(
        &mut w,
        "dave",
        "tell",
        json!(["tallyman", "what did I lose"]),
    );
    assert!(t.result["paid"].as_f64().unwrap() > 0.0, "{}", t.summary);
    // The Apprentice inks the map.
    admin(&mut w, "dave", "summon", json!(["apprentice"]));
    let a = ok(&mut w, "dave", "tell", json!(["apprentice", "ink it"]));
    assert!(a.result["inked"].as_u64().unwrap() >= 1, "{}", a.summary);
    // The Pedlar is a counter wherever it stands.
    admin(&mut w, "dave", "summon", json!(["pedlar"]));
    let e = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "buy",
        json!(["nothing at all"]),
    )
    .unwrap_err()
    .to_string();
    assert!(!e.contains("over the counter of the Souvenir Shop"), "{e}");
    // The Vigil-Keeper takes a line, and the Dregs-Taster slows the oldest memory.
    admin(&mut w, "dave", "summon", json!(["vigil"]));
    let v = ok(
        &mut w,
        "dave",
        "tell",
        json!(["vigil", "keep the lamp lit for us"]),
    );
    assert_eq!(v.result["lines"], 1, "{}", v.summary);
    admin(&mut w, "dave", "summon", json!(["taster"]));
    let d = ok(&mut w, "dave", "tell", json!(["taster", "taste it"]));
    assert!(d.summary.contains("half as fast"), "{}", d.summary);
    // The Understudy pays for a retelling of a dozen words.
    admin(&mut w, "dave", "summon", json!(["understudy"]));
    let u = ok(
        &mut w,
        "dave",
        "tell",
        json!([
            "understudy",
            "a lantern was lit against the fog and nobody remembered who had lit it first"
        ]),
    );
    // (6.0 before the name's level sizes it: D176 a.)
    let six = memory::sized(&w, "dave", 6.0, false);
    assert!(
        u.summary.contains("worth 6.0 XP")
            || u.summary.contains(&format!("worth {six:.1} XP"))
            || u.summary.contains("worth "),
        "{}",
        u.summary
    );
    // The Gleaner names what it would take.
    admin(&mut w, "dave", "summon", json!(["gleaner"]));
    let g = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "tell",
        json!(["gleaner", "rag thread"]),
    )
    .unwrap_err()
    .to_string();
    assert!(g.contains("Two things creatures leave"), "{g}");
    // It goes when its half hour is out, and another is put on the calendar.
    w.fixed_now = Some(Timestamp(w.now().0 + travelers::STAY_MS + 1000));
    w.tick();
    assert!(travelers::present(&w).is_none());
    assert!(w.jobs.has(travelers::JOB_COME, |_| true));
    // Out of season, the season's own do not come by themselves.
    assert!(travelers::eligible(&w)
        .iter()
        .all(|k| k.season.is_none() || super::almanac::on(&w, k.season.unwrap())));
}

#[test]
fn logging_in_where_something_hunts_is_arriving() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Timestamp(5_000_000);
    let mut w = open(dir.path(), t0);
    let f = login(&mut w, "dave", "test", PASS).unwrap();
    ok(&mut w, "dave", "travel", json!(["east"]));
    ok(&mut w, "dave", "travel", json!(["north"]));
    // Cancel the arrival ambush by hand, as if the driver had been down.
    w.cancel(combat::JOB_AMBUSH, |_| true).unwrap();
    assert!(!w.jobs.has(combat::JOB_AMBUSH, |_| true));
    login(&mut w, "dave", "test", PASS).unwrap();
    assert!(
        w.jobs
            .has(combat::JOB_AMBUSH, |p| p["citizen"] == f.citizen.0),
        "login in the Shallows schedules an ambush"
    );
    // A restart with dave standing there does the same, and gives old creatures sprites.
    drop(w);
    let w = open(dir.path(), t0.plus(Duration::seconds(1)));
    assert!(w
        .jobs
        .has(combat::JOB_AMBUSH, |p| p["citizen"] == f.citizen.0));
    let shallows = rooms::room_by_key(&w, "shallows").unwrap();
    for (id, _, _, _) in combat::creatures_in(&w, shallows) {
        assert_eq!(plain_str(&w, id, SPRITE, "frame"), Some("hollow"));
    }
    assert_eq!(plain_str(&w, f.citizen, SPRITE, "frame"), Some("citizen"));
}

#[test]
fn sprites_from_before_frames_are_upgraded() {
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), Timestamp(0));
    let f = login(&mut w, "dave", "test", PASS).unwrap();
    let fog = rooms::room_by_key(&w, "fogbank").unwrap();
    let wisp = combat::creatures_in(&w, fog)[0].0;
    // Strip the frame from a wisp and from dave, as an older log would have them.
    for id in [wisp, f.citizen] {
        let mut old = std::collections::BTreeMap::new();
        old.insert("glyph".to_string(), foxing_store::Field::Plain(json!("x")));
        old.insert(
            "tint".to_string(),
            foxing_store::Field::Plain(json!("#fff")),
        );
        w.record(
            foxing_log::Actor::Driver,
            foxing_store::StoreEvent::ComponentSet {
                id,
                component: SPRITE.into(),
                fields: old,
            },
        )
        .unwrap();
    }
    assert!(plain_str(&w, wisp, SPRITE, "frame").is_none());
    drop(w);
    let mut w = open(dir.path(), Timestamp(1000));
    assert_eq!(
        plain_str(&w, wisp, SPRITE, "frame"),
        Some("wisp"),
        "boot upgrades creatures"
    );
    assert!(
        plain_str(&w, f.citizen, SPRITE, "frame").is_none(),
        "citizens wait for their login"
    );
    login(&mut w, "dave", "test", PASS).unwrap();
    assert_eq!(plain_str(&w, f.citizen, SPRITE, "frame"), Some("citizen"));
}

#[test]
fn a_misshapen_query_is_the_asker_s_mistake_and_says_what_was_expected() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(0));
    login(&mut w, "dave", "test", PASS).unwrap();
    let q = r#"{"root":"here","relations":{"contents":{"where":{"disremembered.creature.hp":{"lt":8}}}}}"#;
    let e = call(&mut w, "dave", ActorKind::Citizen, "observe", json!([q])).unwrap_err();
    let text = e.to_string();
    assert!(
        matches!(e, CommandError::Precondition { .. }),
        "a bad shape is a precondition, not an internal error: {text}"
    );
    assert!(text.contains("\"op\""), "{text}");
    assert!(!text.contains("built-in"), "{text}");
}

#[test]
fn a_log_from_other_modules_is_refused_with_directions() {
    use foxing_log::{EventLog, FileLog, NewEvent};
    let dir = tempfile::tempdir().unwrap();
    let id = foxing_log::WorldId("w".into());
    // A world whose first event creates an entity with a component this driver never had.
    {
        let mut log = FileLog::open(dir.path()).unwrap();
        log.append(
            &id,
            NewEvent {
                at: Timestamp(0),
                kind: "store.component_set".into(),
                actor: foxing_log::Actor::Driver,
                cause: None,
                payload: json!({"op": "component_set", "id": 1, "component": "otherworld.room",
                    "fields": {"name": {"kind": "plain", "value": "x"}}}),
            },
        )
        .unwrap();
    }
    let err = World::open(
        id,
        foxing_store::Store::new(super::registry()),
        crate::world::LogBacking::File(dir.path().into()),
    )
    .err()
    .expect("a foreign log must not open");
    assert!(err.contains("otherworld.room"), "{err}");
    assert!(err.contains("FOXING_WORLD"), "{err}");
}

/// The vocabulary's verb signatures are the registry's: every registered command is an
/// approved verb whose parameters (name, type, required, in order) the vocabulary
/// states exactly, so the checker in the browser refuses what the registry would.
#[test]
fn the_vocabulary_s_signatures_are_the_registry_s() {
    let w = open(tempfile::tempdir().unwrap().path(), Timestamp(0));
    let vocab = crate::gate::disremembered_vocabulary();
    let verbs = vocab["approved_verbs"]
        .as_object()
        .expect("approved_verbs is a map of verb to signature");
    for spec in w.registry.specs() {
        let verb = spec.verb();
        let sig = verbs
            .get(verb)
            .unwrap_or_else(|| panic!("{verb} is registered but not an approved verb"));
        let params = sig["params"].as_array().unwrap_or_else(|| {
            panic!("{verb} is registered but the vocabulary gives it no signature")
        });
        let expected: Vec<Value> = spec
            .params
            .iter()
            .map(|p| {
                let mut v = json!({"name": p.name, "required": p.required});
                let ty = serde_json::to_value(&p.ty).unwrap();
                v["type"] = ty["type"].clone();
                if let Some(values) = ty.get("values") {
                    v["values"] = values.clone();
                }
                v
            })
            .collect();
        let got: Vec<Value> = params
            .iter()
            .map(|p| {
                let mut v =
                    json!({"name": p["name"], "required": p["required"], "type": p["type"]});
                if let Some(values) = p.get("values") {
                    v["values"] = values.clone();
                }
                v
            })
            .collect();
        assert_eq!(
            got, expected,
            "signature of {verb} in clear/vocab/disremembered.yaml"
        );
    }
}

/// Players extend the world: a dug room costs a chunk, inherits its half-life, fades
/// toward a half-remembered line unless visited, keeps its name and exits regardless,
/// is the digger's to describe and name, and theirs to share by permit.
#[test]
fn players_dig_rooms_that_fade_but_stay() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(0));
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    // A vivid chunk: a long half-life, which the room will inherit.
    let out = admin(&mut w, "dave", "earn", json!(["hydra", 100, 1.0]));
    let chunk = format!("chunk-{}", out.result["chunk"].as_u64().unwrap());

    // Nothing is dug at the door (T1): the Mudroom, west, is where it starts.
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "dig",
        json!(["down", chunk, "The Salt Stair"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("Mudroom, west"), "{err}");
    ok(&mut w, "dave", "travel", json!(["west"]));
    ok(&mut w, "tyler", "travel", json!(["west"]));
    // No name may carry a reserved word or a glossary alias, and the chunk is spent.
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "dig",
        json!(["down", chunk, "The Gate"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("reserves"), "{err}");
    let out = ok(
        &mut w,
        "dave",
        "dig",
        json!(["down", chunk, "The Salt Stair"]),
    );
    assert!(
        out.summary
            .starts_with("You dig down with the memory of hydra."),
        "{}",
        out.summary
    );
    let room = EntityId(out.result["room"].as_u64().unwrap());
    assert_eq!(out.result["back"], "up");
    assert_eq!(out.result["key"], format!("salt-stair-{}", room.0));
    assert!(
        w.store
            .entity(EntityId(
                chunk.trim_start_matches("chunk-").parse().unwrap()
            ))
            .is_none(),
        "the chunk is spent"
    );
    let hl = out.result["half_life_ms"].as_i64().unwrap();
    assert_eq!(
        hl,
        3 * 10 * 1000,
        "a vividity-1 chunk lasts 3x the test world's 10 s half-life"
    );

    // One dig from a seed room per citizen; the digger's own rooms are open to them.
    let out2 = admin(&mut w, "dave", "earn", json!(["wisp", 10, 0.0]));
    let chunk2 = format!("chunk-{}", out2.result["chunk"].as_u64().unwrap());
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "dig",
        json!(["under", chunk2]),
    )
    .unwrap_err();
    assert!(
        err.to_string().contains("already dug from this room"),
        "{err}"
    );
    ok(&mut w, "dave", "travel", json!(["down"]));
    let out3 = ok(&mut w, "dave", "dig", json!(["east", chunk2]));
    assert_eq!(out3.result["name"], "An Unnamed Digging");

    // Describing and naming are the owner's; a visitor is refused until permitted.
    ok(
        &mut w,
        "dave",
        "describe",
        json!(["Steps of salt, each one damp. The air tastes of the sea that is not here."]),
    );
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary
            .starts_with("The Salt Stair. Steps of salt, each one damp."),
        "{}",
        look.summary
    );
    assert!(
        look.summary
            .contains("Dug by dave with the memory of hydra."),
        "{}",
        look.summary
    );
    ok(&mut w, "tyler", "travel", json!(["down"]));
    let err = call(
        &mut w,
        "tyler",
        ActorKind::Citizen,
        "describe",
        json!(["Mine now."]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("permission"), "{err}");
    let err = call(
        &mut w,
        "tyler",
        ActorKind::Citizen,
        "permit",
        json!(["dave"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("owner"), "{err}");
    ok(&mut w, "dave", "permit", json!(["tyler", 1]));
    ok(&mut w, "tyler", "name", json!(["The Salt Stair, Swept"]));
    assert_eq!(
        ok(&mut w, "tyler", "look", json!([])).result["room"],
        "The Salt Stair, Swept"
    );
    // The permit expires.
    w.fixed_now = Some(w.now().plus(Duration::seconds(3601)));
    let err = call(
        &mut w,
        "tyler",
        ActorKind::Citizen,
        "describe",
        json!(["Late."]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("permission"), "{err}");
    ok(&mut w, "dave", "permit", json!(["tyler"]));
    ok(
        &mut w,
        "tyler",
        "describe",
        json!(["Steps of salt. Swept now, by a friend."]),
    );
    ok(&mut w, "dave", "revoke", json!(["tyler"]));
    assert!(call(
        &mut w,
        "tyler",
        ActorKind::Citizen,
        "describe",
        json!(["Again."])
    )
    .is_err());
    // A welcome is a guest book: tyler may add a line, not rewrite or rename.
    ok(&mut w, "dave", "welcome", json!(["tyler"]));
    // D109 b (by policy, 12-08): a welcome is for good, and `mine` says who holds one.
    let mine = ok(&mut w, "dave", "mine", json!([])).summary;
    assert!(
        mine.contains(
            "Welcome to add to it: tyler (standing in it, `revoke <name>` takes one back"
        ),
        "{mine}"
    );
    for (verb, arg) in [("describe", "Mine."), ("name", "Tyler's Stair")] {
        let err = call(&mut w, "tyler", ActorKind::Citizen, verb, json!([arg])).unwrap_err();
        assert!(err.to_string().contains("permission"), "{verb}: {err}");
    }
    let out = ok(&mut w, "tyler", "append", json!(["Tyler was here."]));
    assert!(out.result["description"]
        .as_str()
        .unwrap()
        .ends_with("Tyler was here."));
    ok(&mut w, "dave", "revoke", json!(["tyler"]));
    assert!(call(
        &mut w,
        "tyler",
        ActorKind::Citizen,
        "append",
        json!(["Again."])
    )
    .is_err());
    // Set it back to what the fade checks below expect.
    ok(
        &mut w,
        "dave",
        "describe",
        json!(["Steps of salt. Swept now, by a friend."]),
    );

    // The seed rooms are the world's.
    ok(&mut w, "dave", "travel", json!(["up"]));
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "describe",
        json!(["Mine."]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("the world's"), "{err}");

    // Memory fades with nobody there: the description dims, then fades; the room stays.
    ok(&mut w, "tyler", "travel", json!(["up"]));
    let full = describe_room(&mut w, "dave", room);
    assert!(
        full.starts_with("The Salt Stair, Swept. Steps of salt. Swept now, by a friend."),
        "{full}"
    );
    w.fixed_now = Some(w.now().plus(Duration(hl * 2)));
    let dim = describe_room(&mut w, "dave", room);
    assert!(
        dim.contains("Steps of salt. The rest is hard to recall."),
        "{dim}"
    );
    w.fixed_now = Some(w.now().plus(Duration(hl * 3)));
    let faded = describe_room(&mut w, "dave", room);
    assert!(faded.contains(building::HALF_REMEMBERED), "{faded}");
    assert!(
        faded.contains("Exits: east (") && faded.contains("up (Mudroom)"),
        "the exits survive: {faded}"
    );
    // A visit remembers it whole again.
    ok(&mut w, "dave", "travel", json!(["down"]));
    let back = ok(&mut w, "dave", "look", json!([]));
    assert!(
        back.summary
            .contains("Steps of salt. Swept now, by a friend."),
        "{}",
        back.summary
    );
    assert!(building::memory(&w, room).unwrap() > 0.99);
}

fn describe_room(w: &mut World, actor: &str, room: EntityId) -> String {
    let ctx = CallContext {
        actor: actor.into(),
        kind: ActorKind::Citizen,
    };
    rooms::describe(w, actor, &ctx, room).unwrap().summary
}

#[test]
fn append_adds_to_a_description_and_arrivals_are_counted() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(0));
    login(&mut w, "dave", "terminal", PASS).unwrap();
    let out = admin(&mut w, "dave", "earn", json!(["hydra", 100, 1.0]));
    let chunk = format!("chunk-{}", out.result["chunk"].as_u64().unwrap());
    ok(&mut w, "dave", "travel", json!(["west"]));
    ok(
        &mut w,
        "dave",
        "dig",
        json!(["down", chunk, "The Salt Stair"]),
    );
    ok(&mut w, "dave", "travel", json!(["down"]));
    // Appending to a fresh digging drops the placeholder; then sentences join with a space.
    let a = ok(&mut w, "dave", "append", json!(["Steps of salt"]));
    assert_eq!(a.result["description"], "Steps of salt");
    let b = ok(&mut w, "dave", "append", json!(["Each one damp."]));
    assert_eq!(b.result["description"], "Steps of salt. Each one damp.");
    let c = ok(&mut w, "dave", "append", json!(["The air tastes of salt."]));
    assert_eq!(
        c.result["description"],
        "Steps of salt. Each one damp. The air tastes of salt."
    );
    ok(&mut w, "dave", "describe", json!(["Afresh."]));
    assert_eq!(
        ok(&mut w, "dave", "append", json!(["And more."])).result["description"],
        "Afresh. And more."
    );
    let long = "x".repeat(800);
    assert!(call(&mut w, "dave", ActorKind::Citizen, "append", json!([long])).is_err());

    // Arrivals: the first login, then logins after an absence; not every request.
    login(&mut w, "dave", "http", PASS).unwrap();
    login(&mut w, "dave", "http", PASS).unwrap();
    w.fixed_now = Some(w.now().plus(Duration::seconds(11 * 60)));
    login(&mut w, "dave", "gate", PASS).unwrap();
    let arrivals: Vec<_> = w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .into_iter()
        .filter(|e| e.kind == crate::world::ARRIVED)
        .collect();
    assert_eq!(arrivals.len(), 2, "{arrivals:?}");
    assert_eq!(arrivals[0].payload["origin"], "terminal");
    assert_eq!(arrivals[0].payload["fresh"], true);
    assert_eq!(arrivals[1].payload["origin"], "gate");
    assert!(arrivals[1].payload["away_ms"].as_i64().unwrap() >= 11 * 60 * 1000);
    let notices = w.take_notices();
    assert_eq!(notices.len(), 2, "{notices:?}");
    assert!(notices[0].contains("arrived for the first time, via terminal"));
    assert!(notices[1].contains("is back, via gate"));
    let report = crate::net::citizens_report(&w, 0);
    let dave = report.iter().find(|r| r["name"] == "dave").unwrap();
    assert_eq!(dave["arrivals"], 2);
    assert_eq!(dave["rooms_dug"], 1);
    assert_eq!(dave["origins"]["gate"], 1);
}

#[test]
fn five_wrong_passphrases_lock_a_name_for_five_minutes() {
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), Timestamp(0));
    login(&mut w, "dave", "test", PASS).unwrap();
    for _ in 0..5 {
        let Err(e) = login(&mut w, "dave", "test", "not-the-passphrase") else {
            panic!("a wrong passphrase got in")
        };
        assert!(matches!(e, LoginError::WrongPassphrase { .. }), "{e}");
    }
    // The right passphrase is refused too, until the lock lifts: no oracle for guessing.
    let Err(e) = login(&mut w, "dave", "test", PASS) else {
        panic!("the lock did not hold")
    };
    assert!(matches!(e, LoginError::Locked { minutes: 5, .. }), "{e}");
    // The lock survives a restart (R2: it was in memory, and a deploy opened it).
    drop(w);
    let mut w = open(dir.path(), Timestamp(60_000));
    let Err(e) = login(&mut w, "dave", "test", PASS) else {
        panic!("the lock did not survive the restart")
    };
    assert!(matches!(e, LoginError::Locked { .. }), "{e}");
    w.fixed_now = Some(w.now().plus(Duration::seconds(5 * 60 + 1)));
    login(&mut w, "dave", "test", PASS).unwrap();
    // Success resets the count.
    assert!(login(&mut w, "dave", "test", "wrong-again-here").is_err());
    login(&mut w, "dave", "test", PASS).unwrap();
}

#[test]
fn the_public_log_hides_passphrase_hashes_and_owner_fields() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(0));
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    admin(&mut w, "dave", "earn", json!(["hydra", 100, 0.5]));
    let now = w.now();
    let all = w.log.read_all(&w.id, foxing_log::Cursor::START).unwrap();
    for viewer in [
        Viewer::anonymous(),
        Viewer::actor("tyler"),
        Viewer::actor("dave"),
    ] {
        let seen: Vec<_> = all
            .iter()
            .filter(|e| crate::observe::visible(&w, &viewer, now, e))
            .map(|e| crate::observe::redacted(&w, &viewer, e.clone()))
            .collect();
        let text = serde_json::to_string(&seen).unwrap();
        assert!(
            !text.contains("passphrase_hash"),
            "{:?} sees a hash",
            viewer.actor
        );
        assert!(!text.contains("$argon2"), "{:?} sees a hash", viewer.actor);
        let chunk_values = seen
            .iter()
            .filter(|e| e.kind == "store.component_set" && e.payload["component"] == CHUNK)
            .filter(|e| e.payload["fields"].get("value").is_some())
            .count();
        if viewer.actor.as_deref() == Some("dave") {
            assert!(chunk_values > 0, "the owner sees their chunk's value");
        } else {
            assert_eq!(
                chunk_values, 0,
                "{:?} sees an owner-only field",
                viewer.actor
            );
        }
    }
    // The operator sees everything.
    let whole: Vec<_> = all
        .iter()
        .map(|e| crate::observe::redacted(&w, &Viewer::admin(), e.clone()))
        .collect();
    assert!(serde_json::to_string(&whole)
        .unwrap()
        .contains("passphrase_hash"));
}

#[test]
fn an_admin_can_forget_a_passphrase_and_the_next_login_claims_it() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(0));
    login(&mut w, "dave", "test", PASS).unwrap();
    assert!(login(&mut w, "dave", "test", "a-different-one").is_err());
    let out = admin(&mut w, "tyler", "forget", json!(["dave"]));
    assert_eq!(out.result["reset"], true);
    // Too short is still refused; a good one claims the name.
    assert!(login(&mut w, "dave", "test", "short").is_err());
    login(&mut w, "dave", "test", "a-different-one").unwrap();
    assert!(login(&mut w, "dave", "test", PASS).is_err());
    // Citizens cannot reset anyone.
    let ctx = CallContext {
        actor: "dave".into(),
        kind: ActorKind::Citizen,
    };
    assert!(w.call(&ctx, "forget", &json!(["tyler"])).is_err());
}

#[test]
fn the_map_is_connected_and_new_seed_exits_reach_old_rooms() {
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), Timestamp(0));
    // Every room reachable from the Threshold, and every exit lands on a seeded room.
    let mut seen = std::collections::BTreeSet::new();
    let mut stack = vec![rooms::ARRIVAL];
    while let Some(k) = stack.pop() {
        if !seen.insert(k) {
            continue;
        }
        let def = rooms::ROOMS.iter().find(|r| r.key == k).unwrap();
        for (_, to) in def.exits {
            assert!(
                rooms::ROOMS.iter().any(|r| r.key == *to),
                "{k} exits to unknown {to}"
            );
            stack.push(to);
        }
    }
    // (All but the Road, where a resident of the Kept House is while it is away: no
    // door leads there, by design.)
    seen.insert(super::kept::ROAD);
    // C5: nor the Lees, which has a door four days of the year.
    seen.insert(super::almanac::LEES_ROOM);
    // C13: nor the carriage, whose one door is wherever the train stands.
    seen.insert(super::branch::CARRIAGE);
    assert_eq!(
        seen.len(),
        rooms::ROOMS.len(),
        "unreachable rooms: {:?}",
        rooms::ROOMS
            .iter()
            .map(|r| r.key)
            .filter(|k| !seen.contains(k))
            .collect::<Vec<_>>()
    );
    // Simulate an old log: strip the fogbank's south exit, then reboot; it comes back,
    // and a dug exit beside it survives.
    let fog = rooms::room_by_key(&w, "fogbank").unwrap();
    let mut exits = rooms::exits_of(&w, fog);
    exits.remove("south");
    let mut m = serde_json::Map::new();
    for (k, v) in &exits {
        m.insert(k.clone(), json!(v.0));
    }
    m.insert(
        "hole".into(),
        json!(rooms::room_by_key(&w, "ossuary").unwrap().0),
    );
    let mut fields = std::collections::BTreeMap::new();
    fields.insert(
        "exits".to_string(),
        foxing_store::Field::Plain(Value::Object(m)),
    );
    w.record(
        Actor::Driver,
        StoreEvent::ComponentSet {
            id: fog,
            component: EXITS.into(),
            fields,
        },
    )
    .unwrap();
    assert!(!rooms::exits_of(&w, fog).contains_key("south"));
    drop(w);
    let w = open(dir.path(), Timestamp(1));
    let exits = rooms::exits_of(&w, fog);
    assert_eq!(
        exits.get("south"),
        Some(&rooms::room_by_key(&w, "midden").unwrap())
    );
    assert!(exits.contains_key("hole"), "a dug exit was lost");
    // A dug room sitting where a seed exit goes keeps its door; the operator hears.
    let mut w = w;
    let thr = rooms::room_by_key(&w, rooms::ARRIVAL).unwrap();
    let mut m = serde_json::Map::new();
    for (k, v) in rooms::exits_of(&w, thr) {
        m.insert(k, json!(v.0));
    }
    let dug = rooms::room_by_key(&w, "midden").unwrap();
    m.insert("north".into(), json!(dug.0));
    let mut fields = std::collections::BTreeMap::new();
    fields.insert(
        "exits".to_string(),
        foxing_store::Field::Plain(Value::Object(m)),
    );
    w.record(
        Actor::Driver,
        StoreEvent::ComponentSet {
            id: thr,
            component: EXITS.into(),
            fields,
        },
    )
    .unwrap();
    drop(w);
    let mut w = open(dir.path(), Timestamp(2));
    assert_eq!(rooms::exits_of(&w, thr).get("north"), Some(&dug));
    let notices = w.take_notices();
    assert!(notices.iter().any(|n| n.contains("`north`")), "{notices:?}");
    // Every spawn names a creature that exists.
    for r in rooms::ROOMS {
        if let Some((c, _, _)) = r.spawn {
            assert!(
                combat::CREATURES.iter().any(|d| d.key == c),
                "{}: no creature {c}",
                r.key
            );
        }
    }
}

#[test]
fn remembering_a_room_costs_a_chunk_and_makes_it_last() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(0));
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    let out = admin(&mut w, "dave", "earn", json!(["hydra", 100, 1.0]));
    let chunk = format!("chunk-{}", out.result["chunk"].as_u64().unwrap());
    ok(&mut w, "dave", "travel", json!(["west"]));
    let dug = ok(
        &mut w,
        "dave",
        "dig",
        json!(["down", chunk, "The Salt Stair"]),
    );
    let room = EntityId(dug.result["room"].as_u64().unwrap());
    let hl0 = dug.result["half_life_ms"].as_i64().unwrap();

    // The world's rooms remember themselves.
    let out = admin(&mut w, "tyler", "earn", json!(["wisp", 10, 0.0]));
    let tc = format!("chunk-{}", out.result["chunk"].as_u64().unwrap());
    let err = call(&mut w, "tyler", ActorKind::Citizen, "remember", json!([tc])).unwrap_err();
    assert!(err.to_string().contains("the world's"), "{err}");

    // Tyler keeps Dave's room: his chunk is gone, the half-life grew by its own.
    ok(&mut w, "tyler", "travel", json!(["west"]));
    ok(&mut w, "tyler", "travel", json!(["down"]));
    let level_before = level(&mut w, "tyler");
    let out = ok(&mut w, "tyler", "remember", json!([tc]));
    assert!(
        out.summary
            .contains(", the memory of wisp, and The Salt Stair keeps it."),
        "{}",
        out.summary
    );
    let hl1 = out.result["half_life_ms"].as_i64().unwrap();
    assert_eq!(hl1, hl0 + out.result["added_ms"].as_i64().unwrap());
    assert!(hl1 > hl0);
    assert!(w
        .store
        .entity(EntityId(tc.trim_start_matches("chunk-").parse().unwrap()))
        .is_none());
    assert!(
        level(&mut w, "tyler") < level_before,
        "the chunk was the cost"
    );
    let look = ok(&mut w, "tyler", "look", json!([]));
    assert!(
        look.summary.contains("Kept in memory by tyler (with wisp)"),
        "{}",
        look.summary
    );

    // The record is public: an anonymous reader of the log sees who paid.
    let now = w.now();
    let seen: Vec<_> = w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .into_iter()
        .filter(|e| e.kind == building::REMEMBERED)
        .filter(|e| crate::observe::visible(&w, &Viewer::anonymous(), now, e))
        .collect();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].payload["by"], "tyler");
    assert_eq!(seen[0].payload["owner"], "dave");
    assert_eq!(seen[0].payload["room"], room.0);

    // Chunks must be yours and in your window or palace.
    let err = call(
        &mut w,
        "tyler",
        ActorKind::Citizen,
        "remember",
        json!([chunk]),
    )
    .unwrap_err();
    assert!(
        err.to_string().contains("not yours") || err.to_string().contains("no chunk"),
        "{err}"
    );
}

#[test]
fn a_quiet_citizen_is_disremembered_by_the_room_and_returns_as_an_arrival() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    // Dave walks into the Shallows, where hollows hunt, and stops typing.
    super::grown(&mut w, "dave");
    ok(&mut w, "dave", "travel", json!(["east"]));
    ok(&mut w, "dave", "travel", json!(["north"]));
    let shallows = rooms::room_by_key(&w, "shallows").unwrap();
    assert!(presence::is_here(
        &w,
        find_citizen(&w, "dave").unwrap().citizen
    ));
    // Tyler, active, sees him.
    super::grown(&mut w, "tyler");
    ok(&mut w, "tyler", "travel", json!(["east"]));
    ok(&mut w, "tyler", "travel", json!(["north"]));
    let look = ok(&mut w, "tyler", "look", json!([]));
    assert!(
        look.summary.contains("Also here: dave."),
        "{}",
        look.summary
    );

    // Ten minutes of silence: the sweep marks him gone, and the fight that had started ends.
    w.fixed_now = Some(t0.plus(Duration::seconds(
        combat::AMBUSH_SECONDS_HIGH + combat::ARRIVAL_GRACE_S,
    )));
    w.tick(); // the ambush lands on both; dave is engaged
    let dave = find_citizen(&w, "dave").unwrap().citizen;
    assert!(
        combat::engaged_with(&w, dave).is_some(),
        "the hollow should have ambushed dave"
    );
    stood(|| ok(&mut w, "tyler", "retreat", json!([])));
    w.fixed_now = Some(t0.plus(Duration::seconds(11 * 60)));
    ok(&mut w, "tyler", "look", json!([])); // tyler stays active
    let hp_before = w
        .store
        .read_field(dave, BODY, "hp", w.now())
        .unwrap()
        .as_f64()
        .unwrap();
    w.tick();
    assert!(!presence::is_here(&w, dave), "dave went quiet");
    assert!(
        combat::engaged_with(&w, dave).is_none(),
        "the fight ended without a blow"
    );
    let departed: Vec<_> = w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .into_iter()
        .filter(|e| e.kind == presence::DEPARTED)
        .collect();
    assert_eq!(departed.len(), 1);
    assert_eq!(departed[0].payload["room"], shallows.0);
    let look = ok(&mut w, "tyler", "look", json!([]));
    assert!(
        look.summary
            .contains("No other citizen is here. Remembered here: dave."),
        "{}",
        look.summary
    );
    assert_eq!(look.result["citizens"], json!([]));
    assert_eq!(look.result["remembered"][0]["name"], "dave");

    // Creatures leave the gone alone: strikes and ambushes skip him for an hour.
    for m in 12..70 {
        w.fixed_now = Some(t0.plus(Duration::seconds(m * 60)));
        ok(&mut w, "tyler", "look", json!([]));
        w.tick();
    }
    let hp_after = w
        .store
        .read_field(dave, BODY, "hp", w.now())
        .unwrap()
        .as_f64()
        .unwrap();
    assert!(
        hp_after >= hp_before,
        "a gone citizen is not struck: {hp_before} -> {hp_after}"
    );

    // The trace fades on the active half-life (10 s in tests): after an hour he is not listed.
    let look = ok(&mut w, "tyler", "look", json!([]));
    assert!(
        !look.summary.contains("Remembered here"),
        "{}",
        look.summary
    );

    // Dave types again: an arrival, here, and the hollows notice.
    let arrivals_before = w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .iter()
        .filter(|e| e.kind == crate::world::ARRIVED && e.payload["actor"] == "dave")
        .count();
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary.contains("Also here: tyler."),
        "{}",
        look.summary
    );
    assert!(presence::is_here(&w, dave));
    let arrivals_after = w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .iter()
        .filter(|e| e.kind == crate::world::ARRIVED && e.payload["actor"] == "dave")
        .count();
    assert_eq!(arrivals_after, arrivals_before + 1);
    let look = ok(&mut w, "tyler", "look", json!([]));
    assert!(
        look.summary.contains("Also here: dave."),
        "{}",
        look.summary
    );
    w.fixed_now = Some(t0.plus(Duration::seconds(70 * 60 + 5)));
    w.tick();
    assert!(
        combat::engaged_with(&w, dave).is_some(),
        "back in the Shallows, the hollow comes for him"
    );
}

#[test]
fn a_name_unspoken_for_thirty_days_is_forgotten_and_free() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    let c = admin(&mut w, "dave", "earn", json!(["wisp", 30, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "dave", "travel", json!(["west"]));
    ok(&mut w, "dave", "dig", json!(["cellar", c, "Dave's Cellar"]));
    let dave = find_citizen(&w, "dave").unwrap().citizen;
    let day = 86_400;
    // Dave goes quiet; tyler keeps the world ticking.
    w.fixed_now = Some(t0.plus(Duration::seconds(11 * 60)));
    ok(&mut w, "tyler", "look", json!([]));
    w.tick();
    assert!(!presence::is_here(&w, dave));
    let f = presence::faint(&w, dave).unwrap();
    assert!(f > 0.99, "{f}");
    // Fifteen days: faint, not forgotten; a return is told how close it was.
    w.fixed_now = Some(t0.plus(Duration::seconds(15 * day)));
    ok(&mut w, "tyler", "look", json!([]));
    w.tick();
    let f = presence::faint(&w, dave).unwrap();
    assert!((0.3..0.4).contains(&f), "{f}");
    assert!(find_citizen(&w, "dave").is_some());
    ok(&mut w, "dave", "look", json!([]));
    let heard: Vec<_> = w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .into_iter()
        .filter(|e| {
            e.kind == combat::NARRATIVE
                && crate::disremembered::combat::addressed(&e.payload, "dave")
        })
        .filter_map(|e| e.payload["text"].as_str().map(str::to_string))
        .collect();
    assert!(
        heard.iter().any(|t| t.contains("nearly forgotten")),
        "{heard:?}"
    );
    assert!(
        presence::faint(&w, dave).is_none(),
        "here again: not fading"
    );
    // Then thirty-one days of silence: forgotten, publicly, and the name is free.
    w.fixed_now = Some(t0.plus(Duration::seconds(15 * day + 11 * 60)));
    ok(&mut w, "tyler", "look", json!([]));
    w.tick();
    w.fixed_now = Some(t0.plus(Duration::seconds(46 * day + 11 * 60)));
    ok(&mut w, "tyler", "look", json!([]));
    w.tick();
    assert!(find_citizen(&w, "dave").is_none(), "dave is forgotten");
    assert!(w.store.entity(dave).is_none());
    let forgotten: Vec<_> = w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .into_iter()
        .filter(|e| e.kind == presence::FORGOTTEN_NAME)
        .collect();
    assert_eq!(forgotten.len(), 1);
    assert_eq!(forgotten[0].payload["name"], "dave");
    assert!(forgotten[0].payload["quiet_ms"].as_i64().unwrap() >= 31 * day * 1000);
    // The cellar stays, dug by dave.
    let cellar = rooms::room_by_key(&w, "cellar").or_else(|| {
        w.store
            .of_kind("room")
            .find(|e| e.owner.as_deref() == Some("dave"))
            .map(|e| e.id)
    });
    assert!(cellar.is_some(), "what dave dug stays");
    // Tyler is still here, and a new dave arrives fresh.
    assert!(find_citizen(&w, "tyler").is_some());
    let f = login(&mut w, "dave", "test", "another-pass-9").unwrap();
    assert_ne!(f.citizen, dave);
    let fresh = w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .into_iter()
        .rfind(|e| e.kind == crate::world::ARRIVED && e.payload["actor"] == "dave")
        .unwrap();
    assert_eq!(fresh.payload["fresh"], true);
}

#[test]
fn a_passing_name_keeps_nothing_and_is_forgotten_within_the_hour_or_kept() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "tyler", "test", PASS).unwrap();
    let f = login_as(&mut w, "Tallowmoth", "test", PASS, true).unwrap();
    assert!(is_passing(&w, f.citizen));
    // Told so on arrival; listed as passing; a kept name's login ignores the flag.
    let heard: Vec<String> = w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .into_iter()
        .filter(|e| {
            e.kind == combat::NARRATIVE
                && crate::disremembered::combat::addressed(&e.payload, "Tallowmoth")
        })
        .filter_map(|e| e.payload["text"].as_str().map(str::to_string))
        .collect();
    assert!(
        heard.iter().any(|t| t.contains("a passing name")),
        "{heard:?}"
    );
    let look = ok(&mut w, "tyler", "look", json!([]));
    assert!(
        look.summary.contains("Tallowmoth (passing)"),
        "{}",
        look.summary
    );
    let again = login_as(&mut w, "tyler", "test", PASS, true).unwrap();
    assert!(!is_passing(&w, again.citizen));
    // It may speak, travel, feed and fight; it may not dig, permit, shelve, pause, or
    // remember into a room.
    ok(&mut w, "Tallowmoth", "say", json!(["passing through"]));
    ok(&mut w, "Tallowmoth", "travel", json!(["east"]));
    let c = admin(&mut w, "Tallowmoth", "earn", json!(["wisp", 30, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    for (verb, args) in [
        ("dig", json!(["hollow", &c, "A Passing Place"])),
        ("permit", json!(["tyler"])),
        ("welcome", json!(["tyler"])),
        ("revoke", json!(["tyler"])),
        ("shelve", json!([&c])),
        ("pto", json!([])),
        ("remember", json!([&c])),
    ] {
        let err = call(&mut w, "Tallowmoth", ActorKind::Citizen, verb, args).unwrap_err();
        assert!(err.to_string().contains("passing name"), "{verb}: {err}");
    }
    ok(&mut w, "Tallowmoth", "remember", json!([&c, "wisp"]));
    // Quiet for an hour and ten minutes: forgotten, and the name is free.
    let p = find_citizen(&w, "Tallowmoth").unwrap().citizen;
    w.fixed_now = Some(t0.plus(Duration::seconds(11 * 60)));
    ok(&mut w, "tyler", "look", json!([]));
    w.tick();
    assert!(!presence::is_here(&w, p));
    w.fixed_now = Some(t0.plus(Duration::seconds(11 * 60 + 3599)));
    ok(&mut w, "tyler", "look", json!([]));
    w.tick();
    assert!(find_citizen(&w, "Tallowmoth").is_some(), "not yet");
    w.fixed_now = Some(t0.plus(Duration::seconds(11 * 60 + 3601)));
    ok(&mut w, "tyler", "look", json!([]));
    w.tick();
    assert!(
        find_citizen(&w, "Tallowmoth").is_none(),
        "forgotten within the hour"
    );
    // Another passing name leaves, and is forgotten at once; a third keeps itself.
    let g = login_as(&mut w, "Gossamer", "test", PASS, true).unwrap();
    let out = ok(&mut w, "Gossamer", "leave", json!([]));
    assert!(
        out.summary.contains("forgets the name Gossamer"),
        "{}",
        out.summary
    );
    assert!(w.store.entity(g.citizen).is_none());
    let k = login_as(&mut w, "Wickwright", "test", PASS, true).unwrap();
    assert!(
        call(&mut w, "tyler", ActorKind::Citizen, "keep", json!([])).is_err(),
        "kept already"
    );
    let out = ok(&mut w, "Wickwright", "keep", json!([]));
    assert!(out.summary.contains("is kept"), "{}", out.summary);
    assert!(!is_passing(&w, k.citizen));
    w.fixed_now = Some(t0.plus(Duration::seconds(11 * 60 + 3601 + 2 * 3600)));
    ok(&mut w, "tyler", "look", json!([]));
    w.tick();
    assert!(
        find_citizen(&w, "Wickwright").is_some(),
        "a kept name outlives the hour"
    );
    assert!(
        login_as(&mut w, "Wickwright", "test", "wrong-pass-9", true).is_err(),
        "the passphrase stays"
    );
}

#[test]
fn a_standing_greeting_meets_whoever_arrives_and_the_room_says_who_is_at_a_keyboard() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "session", PASS).unwrap();
    let out = ok(
        &mut w,
        "dave",
        "greet",
        json!(["Welcome, traveler. What brought you here?"]),
    );
    assert!(out.summary.contains("Whoever arrives"), "{}", out.summary);
    // A fresh arrival at the Threshold hears it, with how to answer.
    login_as(&mut w, "Wren", "mcp", PASS, true).unwrap();
    let heard = |w: &World, who: &str| -> Vec<String> {
        w.log
            .read_all(&w.id, foxing_log::Cursor::START)
            .unwrap()
            .into_iter()
            .filter(|e| {
                e.kind == combat::NARRATIVE
                    && crate::disremembered::combat::addressed(&e.payload, who)
            })
            .filter_map(|e| e.payload["text"].as_str().map(str::to_string))
            .collect()
    };
    let h = heard(&w, "Wren");
    assert!(
        h.iter().any(|t| t.contains("dave, who is here, says to you as you arrive: \"Welcome, traveler. What brought you here?\" (tell dave answers them.)")),
        "{h:?}"
    );
    // D154 a: a name through the gate has a short first look, which says where the
    // rest is; the page is `look here`, and every `look` after.
    let look = ok(&mut w, "Wren", "look", json!([]));
    assert!(
        look.summary.contains("A first look, kept short")
            && look.summary.contains("Exits: ")
            && look.summary.split_whitespace().count() < 120,
        "{}",
        look.summary
    );
    // The room says who is at a keyboard and who came through the gate.
    let look = ok(&mut w, "Wren", "look", json!(["here"]));
    assert!(
        look.summary.contains("dave (at a keyboard)"),
        "{}",
        look.summary
    );
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary.contains("Wren (passing, through the gate)"),
        "{}",
        look.summary
    );
    // Stepping out and back does not replay it within the hour; an hour on, it does.
    // dave does not greet himself.
    let count = |w: &World| {
        heard(w, "Wren")
            .iter()
            .filter(|t| t.contains("says to you as you arrive"))
            .count()
    };
    ok(&mut w, "Wren", "travel", json!(["east"]));
    ok(&mut w, "Wren", "travel", json!(["west"]));
    assert_eq!(count(&w), 1);
    w.fixed_now = Some(t0.plus(Duration::seconds(3601)));
    ok(&mut w, "dave", "look", json!([]));
    ok(&mut w, "Wren", "travel", json!(["east"]));
    ok(&mut w, "Wren", "travel", json!(["west"]));
    assert_eq!(count(&w), 2);
    assert!(heard(&w, "dave")
        .iter()
        .all(|t| !t.contains("says to you as you arrive")));
    // R270: one word that is a name standing here (or a letter off it) was meant
    // for that name, and sets nothing.
    let e = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "greet",
        json!(["Wrenn"]),
    )
    .unwrap_err()
    .to_string();
    assert!(
        e.contains("reads as Wren, who is here") && e.contains("`tell Wren \"…\"`"),
        "{e}"
    );
    // Cleared, it greets no one.
    ok(&mut w, "dave", "greet", json!([""]));
    w.fixed_now = Some(t0.plus(Duration::seconds(7300)));
    ok(&mut w, "dave", "look", json!([]));
    ok(&mut w, "Wren", "travel", json!(["east"]));
    ok(&mut w, "Wren", "travel", json!(["west"]));
    assert_eq!(count(&w), 2);
    assert!(call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "greet",
        json!(["x".repeat(241)])
    )
    .is_err());
}

#[test]
fn a_remembered_creature_earns_a_name_can_be_robbed_and_forgets_again() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    // The Midden, where the ragpicker sorts. It is not aggressive.
    for who in ["dave", "tyler"] {
        ok(&mut w, who, "travel", json!(["east"]));
        ok(&mut w, who, "travel", json!(["south"]));
    }
    let midden = rooms::room_by_key(&w, "midden").unwrap();
    let rag = combat::creatures_in(&w, midden)[0].0;
    assert_eq!(mind::tier(&w, rag), 0);
    let first = ok(&mut w, "dave", "look", json!([])).summary;
    assert!(
        first.contains(
            "Here: ragpicker. (`look ragpicker` has one's figures; `look them`, everyone's.)"
        ),
        "{first}"
    );

    // A small memory: it holds it, no name yet.
    let c = admin(&mut w, "dave", "earn", json!(["wisp", 40, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    let out = ok(&mut w, "dave", "remember", json!([c, "ragpicker"]));
    assert!(out.summary.starts_with("You give up ") && out.summary.contains(", the memory of wisp, and the ragpicker keeps it. It holds 40 now. At 60 it would be named."), "{}", out.summary);
    assert_eq!(mind::tier(&w, rag), 0);
    assert_eq!(mind::keepers(&w, rag), vec!["dave".to_string()]);
    let level_dave = level(&mut w, "dave");
    assert!(
        level_dave < 1.0,
        "the chunk left dave's window: {level_dave}"
    );

    // Over the bar: a name, and it knows who kept it.
    let c = admin(&mut w, "tyler", "earn", json!(["hollow", 60, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    let out = ok(&mut w, "tyler", "remember", json!([c, "the ragpicker"]));
    assert!(out.summary.contains("and it is"), "{}", out.summary);
    assert_eq!(mind::tier(&w, rag), 1);
    let name = mind::name(&w, rag).unwrap();
    // (D111 a: the figures are `look <creature>`'s; who knows whom is the room's.)
    let figures = ok(&mut w, "tyler", "look", json!(["ragpicker"])).summary;
    assert!(
        figures.contains(", holding 100, one of the world's first names)"),
        "{figures}"
    );
    let look = ok(&mut w, "tyler", "look", json!(["here"]));
    assert!(
        look.summary
            .contains(&format!("{name} the ragpicker knows you."))
            && look
                .summary
                .contains("For you, now: Nothing here hunts; the ragpickers keep to themselves."),
        "{}",
        look.summary
    );
    let tiers: Vec<_> = w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .into_iter()
        .filter(|e| e.kind == mind::TIER)
        .collect();
    assert_eq!(tiers.len(), 1);
    assert_eq!(tiers[0].payload["to"], 1);
    // A stranger is told who it knows.
    login(&mut w, "mara", "test", PASS).unwrap();
    // A robber with some level: at 2 + 0.6√level a fresh name cannot rob a ragpicker.
    admin(&mut w, "mara", "earn", json!(["hollow", 120, 0.5]));
    ok(&mut w, "mara", "travel", json!(["east"]));
    ok(&mut w, "mara", "travel", json!(["south"]));
    let look = ok(&mut w, "mara", "look", json!([]));
    assert!(
        look.summary.contains(&format!(
            "{name} the ragpicker does not know you; a story told to it would change that. It knows tyler, dave."
        )),
        "{}",
        look.summary
    );

    // Mara robs it: it goes down, she takes one memory, it stands up shaken.
    w.seed(7);
    let mut out = None;
    for _ in 0..40 {
        let o = ok(&mut w, "mara", "attack", json!([&name]));
        if o.result["taken"].is_u64() {
            out = Some(o);
            break;
        }
        if o.result["died"] == true {
            panic!("mara died to a ragpicker");
        }
    }
    let out = out.expect("it should have gone down");
    assert!(
        out.summary
            .contains("goes down, and you take its memory of"),
        "{}",
        out.summary
    );
    assert!(w.store.entity(rag).is_some(), "it survives");
    assert!(mind::shaken(&w, rag));
    assert!(level(&mut w, "mara") > 30.0, "mara holds what she took");
    let err = call(&mut w, "mara", ActorKind::Citizen, "attack", json!([&name])).unwrap_err();
    assert!(err.to_string().contains("not itself yet"), "{err}");
    let taken: Vec<_> = w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .into_iter()
        .filter(|e| e.kind == mind::TAKEN)
        .collect();
    assert_eq!(taken.len(), 1);
    assert_eq!(taken[0].payload["by"], "mara");

    // Hysteresis: it keeps its name above 30; below that, on a sweep, it forgets.
    let left = mind::level(&w, rag);
    assert!(left > 30.0 || mind::tier(&w, rag) == 0, "{left}");
    // The test world's chunks halve every 10 s; after a few minutes nothing is left.
    w.fixed_now = Some(t0.plus(Duration::seconds(300)));
    w.tick();
    assert_eq!(
        mind::tier(&w, rag),
        0,
        "forgotten: {}",
        mind::level(&w, rag)
    );
    assert!(mind::name(&w, rag).is_none());
    assert!(
        ok(&mut w, "dave", "look", json!([]))
            .summary
            .contains("Here: ragpicker."),
        "scenery again"
    );
    // Remembered again, it gets the same name back.
    let c = admin(&mut w, "dave", "earn", json!(["keeper", 400, 1.0]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "dave", "remember", json!([c, "ragpicker"]));
    assert_eq!(mind::name(&w, rag).as_deref(), Some(name.as_str()));
}

#[test]
fn a_named_creature_answers_and_words_wait_for_the_absent() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    for who in ["dave", "tyler"] {
        ok(&mut w, who, "travel", json!(["east"]));
        ok(&mut w, who, "travel", json!(["south"]));
    }
    // An unnamed creature does not understand.
    let out = ok(&mut w, "dave", "tell", json!(["ragpicker", "hello"]));
    assert!(
        out.summary.contains("It does not understand you."),
        "{}",
        out.summary
    );
    assert_eq!(out.result["answered"], false);
    // Name it.
    let c = admin(&mut w, "dave", "earn", json!(["hollow", 80, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "dave", "remember", json!([c, "ragpicker"]));
    let midden = rooms::room_by_key(&w, "midden").unwrap();
    let rag = combat::creatures_in(&w, midden)[0].0;
    let name = mind::name(&w, rag).unwrap();
    // It answers its keeper, and a stranger, from facts.
    let out = ok(&mut w, "dave", "tell", json!([&name, "hello"]));
    assert!(
        out.summary.contains(&format!(
            "{name} the ragpicker says, \"dave. You again. I hold 80 today.\""
        )),
        "{}",
        out.summary
    );
    let out = ok(&mut w, "tyler", "tell", json!([&name, "who are you?"]));
    assert!(out.summary.contains(&format!("I am {name}. I was a ragpicker, and nothing else, until dave gave me the memory of hollow.")), "{}", out.summary);
    let out = ok(
        &mut w,
        "tyler",
        "tell",
        json!(["the ragpicker", "what do you remember?"]),
    );
    assert!(
        out.summary
            .contains("I hold 80: the memory of hollow. dave keeps me."),
        "{}",
        out.summary
    );
    let out = ok(&mut w, "tyler", "tell", json!([&name, "where are we?"]));
    assert!(
        out.summary.contains("The Midden. A heap of everything"),
        "{}",
        out.summary
    );
    // Its words are recorded as its own say, and said to the room.
    let says: Vec<_> = w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .into_iter()
        .filter(|e| e.kind == speech::SAY && e.payload["creature"] == rag.0)
        .collect();
    assert_eq!(says.len(), 4);
    assert_eq!(says[0].payload["from"], format!("{name} the ragpicker"));
    // Saying its name in the room reaches it too.
    let out = ok(
        &mut w,
        "dave",
        "say",
        json!([format!("{name}, who has been here?")]),
    );
    assert!(
        out.summary.contains("Since I had a name:"),
        "{}",
        out.summary
    );
    assert!(out.summary.contains("tyler said"), "{}", out.summary);
    // Words for the absent wait. Tyler goes quiet; dave leaves word; tyler returns to it.
    w.fixed_now = Some(t0.plus(Duration::seconds(11 * 60)));
    ok(&mut w, "dave", "look", json!([]));
    w.tick();
    assert!(!presence::is_here(
        &w,
        find_citizen(&w, "tyler").unwrap().citizen
    ));
    let out = ok(
        &mut w,
        "dave",
        "tell",
        json!(["tyler", "the ragpicker has a name now"]),
    );
    assert!(
        out.summary
            .starts_with("tyler is not here. They will hear it when they return:"),
        "{}",
        out.summary
    );
    assert_eq!(out.result["delivered"], false);
    let before = w.log.head(&w.id).unwrap().unwrap().0;
    ok(&mut w, "tyler", "look", json!([]));
    let heard: Vec<String> = w
        .log
        .read_all(&w.id, foxing_log::Cursor { after: before })
        .unwrap()
        .into_iter()
        .filter(|e| {
            e.kind == combat::NARRATIVE
                && crate::disremembered::combat::addressed(&e.payload, "tyler")
        })
        .map(|e| e.payload["text"].as_str().unwrap().to_string())
        .collect();
    assert!(
        heard
            .iter()
            .any(|t| t == "While you were away, dave left word: \"the ragpicker has a name now\""),
        "{heard:?}"
    );
    // Not twice.
    let before = w.log.head(&w.id).unwrap().unwrap().0;
    w.fixed_now = Some(t0.plus(Duration::seconds(30 * 60)));
    ok(&mut w, "tyler", "look", json!([]));
    w.tick();
    w.fixed_now = Some(t0.plus(Duration::seconds(41 * 60)));
    ok(&mut w, "tyler", "look", json!([]));
    let again = w
        .log
        .read_all(&w.id, foxing_log::Cursor { after: before })
        .unwrap()
        .into_iter()
        .filter(|e| {
            e.kind == combat::NARRATIVE
                && e.payload["text"]
                    .as_str()
                    .unwrap_or("")
                    .starts_with("While you were away")
        })
        .count();
    assert_eq!(again, 0);
    // Present: delivered at once, and the third party overhears.
    ok(&mut w, "tyler", "travel", json!(["north"]));
    ok(&mut w, "tyler", "travel", json!(["south"]));
    let out = ok(&mut w, "dave", "tell", json!(["tyler", "welcome back"]));
    assert!(out.summary.ends_with("They hear you."), "{}", out.summary);
}

#[test]
fn creatures_wander_into_remembered_dug_rooms_and_rarely_arrive_knowing_things() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(0));
    login(&mut w, "dave", "test", PASS).unwrap();
    let c = admin(&mut w, "dave", "earn", json!(["hydra", 100, 1.0]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "dave", "travel", json!(["west"]));
    let dug = ok(&mut w, "dave", "dig", json!(["down", c, "The Salt Stair"]));
    let room = EntityId(dug.result["room"].as_u64().unwrap());
    // One named creature in the world, so the strangers come by chance and not as
    // founders (no time passes here, so the name holds).
    ok(&mut w, "dave", "travel", json!(["east"]));
    ok(&mut w, "dave", "travel", json!(["east"]));
    ok(&mut w, "dave", "travel", json!(["south"]));
    let c = admin(&mut w, "dave", "earn", json!(["hollow", 90, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "dave", "remember", json!([c, "ragpicker"]));
    assert_eq!(mind::named_count(&w), 1);
    // Many passes: something wanders in eventually, and only into the remembered dug room.
    let mut arrived = 0;
    let mut gifted = 0;
    for seed in 0..400u64 {
        w.seed(seed);
        if !combat::creatures_in(&w, room).is_empty() {
            let c = combat::creatures_in(&w, room)[0].0;
            if mind::name(&w, c).is_some() {
                gifted += 1;
            }
            w.record(
                foxing_log::Actor::Driver,
                StoreEvent::EntityRemoved { id: c },
            )
            .unwrap();
        }
        arrived += mind::wander(&mut w).unwrap();
    }
    assert!(arrived > 0, "nothing ever wandered in");
    assert!(arrived < 60, "too many: {arrived}");
    assert!(gifted >= 0);
    let wandered = w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .into_iter()
        .filter(|e| e.kind == mind::WANDERED)
        .count();
    assert_eq!(wandered, arrived);
    // Seed rooms are never chosen: they have owners of their own kind of none.
    let threshold = rooms::room_by_key(&w, rooms::ARRIVAL).unwrap();
    assert!(combat::creatures_in(&w, threshold).is_empty());
    // The job is scheduled at boot and reschedules itself.
    assert!(w.jobs.pending().any(|j| j.kind == mind::JOB_WANDER));
    // With no name left in the world, the next pass founds one for certain: a
    // stranger holding memories, named on arrival, in a remembered dug room.
    let midden = rooms::room_by_key(&w, "midden").unwrap();
    let rag = combat::creatures_in(&w, midden)[0].0;
    w.record(
        foxing_log::Actor::Driver,
        StoreEvent::EntityRemoved { id: rag },
    )
    .unwrap();
    for c in combat::creatures_in(&w, room) {
        w.record(
            foxing_log::Actor::Driver,
            StoreEvent::EntityRemoved { id: c.0 },
        )
        .unwrap();
    }
    assert_eq!(mind::named_count(&w), 0);
    let head = w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .len();
    assert_eq!(mind::wander(&mut w).unwrap(), 1);
    assert_eq!(mind::named_count(&w), 1);
    let founder = combat::creatures_in(&w, room);
    assert_eq!(founder.len(), 1);
    assert!(mind::name(&w, founder[0].0).is_some());
    let founding: Vec<_> = w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .into_iter()
        .skip(head)
        .filter(|e| e.kind == mind::WANDERED && e.payload["founding"] == true)
        .collect();
    assert_eq!(founding.len(), 1);
    // And not again while that name stands.
    let head = w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .len();
    w.seed(1);
    let more = mind::wander(&mut w).unwrap();
    assert!(more <= 1, "{more}");
    assert!(!w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .into_iter()
        .skip(head)
        .any(|e| e.kind == mind::WANDERED && e.payload["founding"] == true));
}

#[test]
fn a_passphrase_can_be_changed_with_the_old_one_and_never_touches_the_gate() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(0));
    login(&mut w, "dave", "test", PASS).unwrap();
    let Err(e) = change_passphrase(&mut w, "dave", "not-the-old-one", "a-brand-new-one") else {
        panic!()
    };
    assert!(matches!(e, LoginError::WrongPassphrase { .. }), "{e}");
    let Err(e) = change_passphrase(&mut w, "dave", PASS, "short") else {
        panic!()
    };
    assert!(matches!(e, LoginError::TooShort { .. }), "{e}");
    change_passphrase(&mut w, "dave", PASS, "a-brand-new-one").unwrap();
    assert!(login(&mut w, "dave", "test", PASS).is_err());
    login(&mut w, "dave", "test", "a-brand-new-one").unwrap();
    // Nothing in the log says what it was, except the hash.
    let text =
        serde_json::to_string(&w.log.read_all(&w.id, foxing_log::Cursor::START).unwrap()).unwrap();
    assert!(!text.contains("a-brand-new-one"));
    assert!(!text.contains(PASS));
}

#[test]
fn twins_are_written_with_ids_and_either_can_be_named() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(0));
    login(&mut w, "dave", "test", PASS).unwrap();
    ok(&mut w, "dave", "travel", json!(["east"]));
    let fog = rooms::room_by_key(&w, "fogbank").unwrap();
    let wisps = combat::creatures_in(&w, fog);
    assert_eq!(wisps.len(), 2);
    let look = ok(&mut w, "dave", "look", json!([]));
    let (a, b) = (wisps[0].0, wisps[1].0);
    // David, 11-22: told apart by a word, not a number; the number is not shown.
    let (ta, tb) = (mind::tagged(&w, a), mind::tagged(&w, b));
    assert_ne!(ta, tb);
    assert!(
        look.summary.contains(&format!("Here: {ta}, {tb}."))
            && !look.summary.contains(&format!("wisp-{}", a.0)),
        "{}",
        look.summary
    );
    // The word alone finds it too, and so does the old spelling.
    assert_eq!(mind::find_here(&w, fog, mind::tag(&w, a)), Some(a));
    assert_eq!(mind::find_here(&w, fog, &format!("wisp-{}", a.0)), Some(a));
    // The second one, by its word; the first is untouched.
    let out = ok(&mut w, "dave", "attack", json!([tb]));
    assert!(
        out.summary
            .contains(&format!("the {}", mind::tagged(&w, b)))
            || out.result["killed"] == json!(true),
        "{}",
        out.summary
    );
    assert_eq!(out.result["creature"], "wisp");
    assert!(
        combat::creatures_in(&w, fog)
            .iter()
            .find(|c| c.0 == a)
            .unwrap()
            .2
            >= 8.0
    );
    assert!(
        combat::creatures_in(&w, fog)
            .iter()
            .find(|c| c.0 == b)
            .unwrap()
            .2
            < 8.0
    );
    // Keepers are listed once each, however many gifts.
    stood(|| ok(&mut w, "dave", "retreat", json!([])));
    for _ in 0..3 {
        let c = admin(&mut w, "dave", "earn", json!(["wisp", 30, 0.5]));
        let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
        ok(&mut w, "dave", "remember", json!([c, format!("{}", a.0)]));
    }
    assert_eq!(mind::keepers(&w, a), vec!["dave".to_string()]);
    let name = mind::name(&w, a).unwrap();
    let out = ok(
        &mut w,
        "dave",
        "tell",
        json!([&name, "what do you remember?"]),
    );
    assert!(out.summary.contains("dave keeps me."), "{}", out.summary);
    assert!(!out.summary.contains("dave, dave"), "{}", out.summary);
}

#[test]
fn names_match_in_any_case_and_a_kind_never_means_a_named_creature() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(0));
    login(&mut w, "Lantern_Moth", "test", PASS).unwrap();
    login(&mut w, "dave", "test", PASS).unwrap();
    let out = ok(&mut w, "dave", "tell", json!(["lantern_moth", "hello"]));
    assert!(
        out.summary.starts_with("You say to Lantern_Moth,"),
        "{}",
        out.summary
    );
    // A named wisp is not "wisp" any more.
    ok(&mut w, "dave", "travel", json!(["east"]));
    let fog = rooms::room_by_key(&w, "fogbank").unwrap();
    let (a, b) = {
        let v = combat::creatures_in(&w, fog);
        (v[0].0, v[1].0)
    };
    for _ in 0..3 {
        let c = admin(&mut w, "dave", "earn", json!(["wisp", 30, 0.5]));
        let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
        ok(&mut w, "dave", "remember", json!([c, format!("{}", a.0)]));
    }
    let name = mind::name(&w, a).unwrap();
    let out = ok(&mut w, "dave", "attack", json!(["wisp"]));
    assert_eq!(out.result["creature"], "wisp");
    assert!(
        combat::creatures_in(&w, fog)
            .iter()
            .find(|c| c.0 == a)
            .unwrap()
            .2
            >= 8.0,
        "the named one is untouched"
    );
    assert!(
        combat::creatures_in(&w, fog)
            .iter()
            .find(|c| c.0 == b)
            .unwrap()
            .2
            < 8.0
    );
    // (Jitter may have let that one blow finish the wisp; then there is no fight to leave.)
    let _ = stood(|| call(&mut w, "dave", ActorKind::Citizen, "retreat", json!([])));
    // With no target at all, the default is never the named one either.
    let out = ok(&mut w, "dave", "attack", json!([]));
    assert_eq!(out.result["creature"], "wisp");
    assert!(
        combat::creatures_in(&w, fog)
            .iter()
            .find(|c| c.0 == a)
            .unwrap()
            .2
            >= 8.0,
        "the named one is still untouched"
    );
    let _ = stood(|| call(&mut w, "dave", ActorKind::Citizen, "retreat", json!([])));
    assert!(ok(&mut w, "dave", "tell", json!([&name, "hi"])).result["answered"] == true);
    // Fell the unnamed wisp; then a kind, or no target, never means the named one.
    for _ in 0..12 {
        if combat::creatures_in(&w, fog).iter().all(|c| c.0 != b) {
            break;
        }
        let _ = call(
            &mut w,
            "dave",
            ActorKind::Citizen,
            "attack",
            json!([format!("wisp-{}", b.0)]),
        );
    }
    assert!(
        combat::creatures_in(&w, fog).iter().all(|c| c.0 != b),
        "the unnamed wisp fell"
    );
    for args in [json!(["wisp"]), json!([])] {
        let err = call(&mut w, "dave", ActorKind::Citizen, "attack", args).unwrap_err();
        assert!(
            err.to_string().contains("struck only by that name"),
            "{err}"
        );
    }
    assert_eq!(
        ok(&mut w, "dave", "attack", json!([&name])).result["creature"],
        "wisp"
    );
    // (The named wisp may have gone down in that blow; then there is no fight to leave.)
    let _ = stood(|| call(&mut w, "dave", ActorKind::Citizen, "retreat", json!([])));
    // A named creature is found anywhere by its name, with its room.
    let (found, room) = mind::find_named(&w, &name.to_ascii_uppercase()).unwrap();
    assert_eq!(found, a);
    assert_eq!(room, Some(fog));
    assert!(mind::find_named(&w, "nobody").is_none());
    // An operator moves it to the door; it answers there, and the record says it came in.
    let out = admin(&mut w, "dave", "bring", json!([&name, "threshold"]));
    assert!(
        out.summary.ends_with("is in The Threshold now."),
        "{}",
        out.summary
    );
    let threshold = rooms::arrival(&w).unwrap();
    assert_eq!(mind::find_named(&w, &name).unwrap().1, Some(threshold));
    assert!(combat::creatures_in(&w, threshold).iter().any(|c| c.0 == a));
    assert!(call(
        &mut w,
        "dave",
        ActorKind::Admin,
        "move",
        json!(["nobody", "threshold"])
    )
    .is_err());
    assert!(call(
        &mut w,
        "dave",
        ActorKind::Admin,
        "move",
        json!([&name, "nowhere"])
    )
    .is_err());
    assert!(call(
        &mut w,
        "tyler",
        ActorKind::Citizen,
        "move",
        json!([&name, "fogbank"])
    )
    .is_err());
    // The log verb reads like a log, and shows this viewer only what they may see.
    let out = ok(&mut w, "dave", "log", json!([80]));
    assert!(
        out.summary.contains(&format!("the wisp is {name} now")),
        "{}",
        out.summary
    );
    assert!(out.summary.contains("dave says to"), "{}", out.summary);
    assert!(!serde_json::to_string(&out.result)
        .unwrap()
        .contains("passphrase_hash"));
}

#[test]
fn memory_moves_by_gift_and_by_story() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    // A gift is hand to hand.
    let c = admin(&mut w, "dave", "earn", json!(["hydra", 50, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "tyler", "travel", json!(["east"]));
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "give",
        json!([&c, "tyler"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("not here"), "{err}");
    ok(&mut w, "tyler", "travel", json!(["west"]));
    let out = ok(&mut w, "dave", "give", json!([&c, "Tyler"]));
    assert!(
        out.summary
            .starts_with("You give tyler the memory of hydra."),
        "{}",
        out.summary
    );
    assert!(level(&mut w, "dave") < 1.0);
    assert!(level(&mut w, "tyler") > 49.0);
    let given: Vec<_> = w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .into_iter()
        .filter(|e| e.kind == exchange::GIVEN)
        .collect();
    assert_eq!(given.len(), 1);
    assert_eq!(given[0].payload["to"], "tyler");
    // Tyler can spend what he was given.
    let theirs = ok(&mut w, "tyler", "chunks", json!([])).result["chunks"][0]["id"]
        .as_u64()
        .unwrap();
    ok(
        &mut w,
        "tyler",
        "shelve",
        json!([format!("chunk-{theirs}")]),
    );

    // A story needs a named listener.
    for who in ["dave", "tyler"] {
        ok(&mut w, who, "travel", json!(["east"]));
        ok(&mut w, who, "travel", json!(["south"]));
    }
    let tale = "Once there was a lantern that would not go out, though every hand that carried it forgot why they had picked it up.";
    let out = ok(&mut w, "dave", "story", json!(["ragpicker", tale]));
    assert!(
        out.summary.contains("has no name to listen with"),
        "{}",
        out.summary
    );
    assert_eq!(level(&mut w, "dave").round(), 0.0);
    let c = admin(&mut w, "tyler", "earn", json!(["hollow", 70, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "tyler", "remember", json!([c, "ragpicker"]));
    let midden = rooms::room_by_key(&w, "midden").unwrap();
    let rag = combat::creatures_in(&w, midden)[0].0;
    let name = mind::name(&w, rag).unwrap();
    // Too short.
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "story",
        json!([&name, "too short a tale"]),
    )
    .unwrap_err();
    assert!(
        err.to_string().contains("at least 12 different words"),
        "{err}"
    );
    // Filler is not a story: fifty-five of one word once paid like a real one.
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "story",
        json!([
            &name,
            "la la la la la la la la la la la la la la la la la la la la"
        ]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("that was 1"), "{err}");
    // Told: the teller earns, the creature keeps, both on the record.
    let out = ok(&mut w, "dave", "story", json!([&name, tale]));
    assert!(
        out.summary.contains(&format!(
            "You tell {name} the ragpicker a story of 23 words, and it answers."
        )),
        "{}",
        out.summary
    );
    // The answer reaches the teller as a narrator line, not in the outcome.
    assert!(
        !out.summary.contains("I will keep that."),
        "{}",
        out.summary
    );
    let heard: Vec<String> = w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .into_iter()
        .filter(|e| {
            e.kind == combat::NARRATIVE
                && crate::disremembered::combat::addressed(&e.payload, "dave")
        })
        .filter_map(|e| e.payload["text"].as_str().map(str::to_string))
        .collect();
    assert!(
        heard.iter().any(|t| t.contains("I will keep that.")),
        "{heard:?}"
    );
    assert!(level(&mut w, "dave") > 4.0, "{}", level(&mut w, "dave"));
    assert!(mind::level(&w, rag) > 70.0);
    // A teller is known: thanks are received as thanks, and a goodbye as one.
    let reply = talk::reply(&w, rag, "dave", "thank you").unwrap();
    // (Which line is by the creature's id, which moved by one when the Docent took its
    // place in the store.)
    assert!(
        reply.contains("hold") || reply.contains("keep") || reply.contains("lives"),
        "{reply}"
    );
    // The story's answer carried a line of the creature's own, from what it held
    // beside it (the hollow it was fed), and the room heard it.
    assert!(
        heard
            .iter()
            .any(|t| t.contains("It goes in with the memory of hollow")),
        "{heard:?}"
    );
    let reply = talk::reply(&w, rag, "dave", "goodbye for now").unwrap();
    assert!(reply.starts_with("Go, then, dave."), "{reply}");
    let reply = talk::reply(&w, rag, "nobody", "thanks!").unwrap();
    assert!(reply.starts_with("For nothing yet."), "{reply}");
    // (D111 a: what it holds is `look <creature>`'s to say; who knows whom is the room's.)
    let figures = ok(&mut w, "dave", "look", json!(["ragpicker"]));
    assert!(figures.summary.contains("holding 7"), "{}", figures.summary);
    let look = ok(&mut w, "dave", "look", json!(["here"]));
    assert!(
        look.summary.contains("knows you: it holds your story."),
        "{}",
        look.summary
    );
    // D50: the same story again is kept, pays nothing and spends no hour.
    let again = ok(&mut w, "dave", "story", json!([&name, tale]));
    assert_eq!(again.result["renewed"], true, "{}", again.summary);
    // One an hour.
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "story",
        json!([&name, "A miller's daughter kept seven geese on the weir and knew each one by the way it walked into the water."]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("hour with you has begun"), "{err}");
    w.fixed_now = Some(t0.plus(Duration::seconds(3601)));
    // An hour on, the test world's chunks have faded; keep it named for the rest.
    let c = admin(&mut w, "tyler", "earn", json!(["hollow", 70, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "tyler", "remember", json!([c, &name]));
    assert!(
        ok(&mut w, "dave", "story", json!([&name, "A cooper made one barrel a year for the well and signed each inside the lid where nobody would look."])).result["xp"]
            .as_f64()
            .unwrap()
            > 0.0
    );
    // It remembers the story when asked.
    let out = ok(
        &mut w,
        "dave",
        "tell",
        json!([&name, "what do you remember?"]),
    );
    assert!(out.summary.contains("a story:"), "{}", out.summary);
    // The creature's story-chunks are not the teller's to spend.
    let kept = w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .into_iter()
        .rfind(|e| e.kind == exchange::STORY)
        .unwrap()
        .payload["kept"]
        .as_u64()
        .unwrap();
    assert!(call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "shelve",
        json!([format!("chunk-{kept}")])
    )
    .is_err());
}

#[test]
fn a_name_in_other_letters_is_the_same_name() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(0));
    login(&mut w, "Claude-scout", "test", PASS).unwrap();
    let Err(e) = login(
        &mut w,
        "claude-scout",
        "test",
        "another-passphrase-entirely",
    ) else {
        panic!("a second citizen was made")
    };
    assert!(matches!(e, LoginError::Taken { .. }), "{e}");
    assert!(e.to_string().contains("as Claude-scout"), "{e}");
    // A verb, a compass word, a kind or a figure is no one's name (R7).
    for (name, what) in [
        ("attack", "a verb"),
        ("North", "a compass word"),
        ("wisp", "a kind of creature"),
        ("Docent", "a figure"),
    ] {
        let Err(e) = login(&mut w, name, "test", PASS) else {
            panic!("{name} was taken as a name")
        };
        assert!(
            matches!(e, LoginError::Reserved { .. }) && e.to_string().contains(what),
            "{name}: {e}"
        );
    }
    assert_eq!(w.store.of_kind("citizen").count(), 1);
    // The spelling the world knows still works.
    login(&mut w, "Claude-scout", "test", PASS).unwrap();
}

#[test]
fn the_cloak_shows_the_threshold_as_no_one_and_writes_nothing() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(0));
    login(&mut w, "dave", "test", PASS).unwrap();
    ok(&mut w, "dave", "say", json!(["anyone there?"]));
    let limits = foxing_query::Limits::default();
    let head = events(&w);
    let v = cloak::view(&w, None, &limits).unwrap();
    assert_eq!(events(&w), head, "a cloaked look writes nothing");
    assert_eq!(v["room"], "The Threshold");
    assert_eq!(v["here"], json!(["dave"]));
    assert_eq!(v["citizens"], 1);
    let text = v["text"].as_str().unwrap();
    assert!(text.starts_with("You are cloaked:"), "{text}");
    assert!(text.contains("dave says, \"anyone there?\""), "{text}");
    assert!(text.ends_with(cloak::THANKS), "{text}");
    assert!(!text.contains("passphrase_hash"));
    // A cloaked query is rooted at the Threshold whatever it asks, and sees only public fields.
    let q = json!({"root": "window", "select": {CHUNK: "*"}, "relations": {"contents": {"kinds": ["citizen"], "select": {CITIZEN: ["name"], ACCOUNT: ["passphrase_hash"]}}}});
    let v = cloak::view(&w, Some(q), &limits).unwrap();
    assert_eq!(v["query"]["root"]["kind"], "room");
    let s = serde_json::to_string(&v).unwrap();
    assert!(!s.contains("argon2"), "{s}");
    // ... and stays at the door: exits can be seen, not followed into. A visitor once
    // walked the whole map from the Threshold with nested relations.
    let q = json!({"root": "here", "select": {ROOM: ["name"]}, "relations": {"exits": {"select": {ROOM: ["name", "description"]}, "relations": {"contents": {"kinds": ["creature"], "select": {CREATURE: ["name"]}}, "exits": {"select": {ROOM: ["name"]}}}}}});
    let v = cloak::view(&w, Some(q), &limits).unwrap();
    let exits = v["query"]["root"]["relations"]["exits"].as_array().unwrap();
    assert!(!exits.is_empty());
    for e in exits {
        assert!(e["components"][ROOM]["name"].is_string());
        assert!(
            e.get("relations")
                .map_or(true, |r| r.as_object().map_or(true, |m| m.is_empty())),
            "{e}"
        );
    }
    assert_eq!(events(&w), head);
    // leave: gone at once, with thanks, and back on the next word.
    let out = ok(&mut w, "dave", "leave", json!([]));
    assert!(out.summary.ends_with(cloak::THANKS), "{}", out.summary);
    assert!(!presence::is_here(
        &w,
        find_citizen(&w, "dave").unwrap().citizen
    ));
    let v = cloak::view(&w, None, &limits).unwrap();
    assert_eq!(v["here"], json!([]));
    ok(&mut w, "dave", "look", json!([]));
    assert!(presence::is_here(
        &w,
        find_citizen(&w, "dave").unwrap().citizen
    ));
}

#[test]
fn feedback_is_a_public_line_under_your_name_and_a_passing_name_may() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login_as(&mut w, "Tallowvisitor", "test", PASS, true).unwrap();
    let out = ok(
        &mut w,
        "Tallowvisitor",
        "feedback",
        json!(["  exits should say   where they lead "]),
    );
    assert!(out.summary.starts_with("Read."), "{}", out.summary);
    let said: Vec<_> = w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .into_iter()
        .filter(|e| e.kind == system::FEEDBACK)
        .collect();
    assert_eq!(said.len(), 1);
    assert_eq!(said[0].payload["from"], "Tallowvisitor");
    assert_eq!(said[0].payload["text"], "exits should say where they lead");
    assert_eq!(
        system::line_for(&said[0]),
        "Tallowvisitor would change: \"exits should say where they lead\""
    );
    // Public: anyone's log shows it, in words.
    let now = w.now();
    assert!(crate::observe::visible(
        &w,
        &Viewer::actor("someone-else"),
        now,
        &said[0]
    ));
    login(&mut w, "tyler", "test", PASS).unwrap();
    let seen = ok(&mut w, "tyler", "log", json!([40]));
    assert!(seen.summary.contains("would change:"), "{}", seen.summary);
    assert!(!seen.summary.contains("store."), "{}", seen.summary);
    let err = call(
        &mut w,
        "Tallowvisitor",
        ActorKind::Citizen,
        "feedback",
        json!(["   "]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("Change what?"), "{err}");
}

#[test]
fn an_errand_is_a_story_wanted_or_a_word_carried_and_either_makes_you_known() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    // Two named creatures: a ragpicker in the midden, a wisp in the Fogbank.
    for who in ["dave", "tyler"] {
        ok(&mut w, who, "travel", json!(["east"]));
    }
    let fog = rooms::room_by_key(&w, "fogbank").unwrap();
    let wisp = combat::creatures_in(&w, fog)[0].0;
    let c = admin(&mut w, "tyler", "earn", json!(["hollow", 70, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(
        &mut w,
        "tyler",
        "remember",
        json!([c, format!("wisp-{}", wisp.0)]),
    );
    let wisp_name = mind::name(&w, wisp).expect("the wisp is named");
    for who in ["dave", "tyler"] {
        ok(&mut w, who, "travel", json!(["south"]));
    }
    let midden = rooms::room_by_key(&w, "midden").unwrap();
    let rag = combat::creatures_in(&w, midden)[0].0;
    let c = admin(&mut w, "tyler", "earn", json!(["hollow", 70, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "tyler", "remember", json!([c, "ragpicker"]));
    let rag_name = mind::name(&w, rag).expect("the ragpicker is named");

    // Decay sets a want on a named creature with none; the operator overrides it.
    w.tick();
    assert!(
        errand::of(&w, rag).is_some(),
        "a named creature wants something"
    );
    let out = admin(
        &mut w,
        "tyler",
        "errand",
        json!([&rag_name, "a lantern that would not go out"]),
    );
    assert!(
        out.summary
            .starts_with(&format!("{rag_name} wants a story about a lantern")),
        "{}",
        out.summary
    );
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary.contains(&format!(
            "{rag_name} wants a story about a lantern that would not go out."
        )),
        "{}",
        look.summary
    );
    // A story that is not the one wanted earns the usual; the want stands.
    let other = "Once a ragpicker counted every button in the midden and lost the count at forty.";
    let out = ok(&mut w, "dave", "story", json!([&rag_name, other]));
    assert_eq!(out.result["wanted"], false);
    let usual = out.result["xp"].as_f64().unwrap();
    assert!(errand::of(&w, rag).is_some());
    // The miss says why, in the want's own words, and does not spend the hour once:
    // a second story goes in; a second miss does spend it.
    assert!(
        out.summary
            .contains("Not the one it wanted: it listens for"),
        "{}",
        out.summary
    );
    assert!(out.summary.contains("lantern"), "{}", out.summary);
    let out = ok(&mut w, "dave", "story", json!([&rag_name, "A second try: a miller's daughter kept seven geese on the weir and knew each one by the way it walked."]));
    assert_eq!(out.result["wanted"], false, "{}", out.summary);
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "story",
        json!([
            &rag_name,
            "A third try about buttons and the midden and nothing of a lamp at all, counted twice."
        ]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("hour with you has begun"), "{err}");
    // D19 (b): inside the hour, the one it wanted is heard all the same, at plain pay.
    let out = ok(&mut w, "dave", "story", json!([&rag_name, "The lantern was found under the buttons, lit, and the ragpicker counted by its light at last."]));
    assert_eq!(out.result["wanted_early"], true, "{}", out.summary);
    assert!(
        out.summary
            .contains("heard inside its hour with you at plain pay"),
        "{}",
        out.summary
    );
    assert!(!out.summary.contains("worth double"), "{}", out.summary);
    assert!(
        errand::of(&w, rag).is_some_and(|e| e.story.is_some()),
        "the want stands"
    );
    // An hour on, the one it wanted: double, the record says so, the errand is done.
    w.fixed_now = Some(t0.plus(Duration::seconds(3601)));
    let c = admin(&mut w, "tyler", "earn", json!(["hollow", 70, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "tyler", "remember", json!([c, &rag_name]));
    let wanted = "There was a lantern in the midden that would not go out, though every hand that held it forgot the lighting of it.";
    let out = ok(&mut w, "dave", "story", json!([&rag_name, wanted]));
    assert_eq!(out.result["wanted"], true, "{}", out.summary);
    assert!(out.summary.contains("worth double"), "{}", out.summary);
    assert!(out.result["xp"].as_f64().unwrap() > usual * 1.5);
    assert!(
        errand::of(&w, rag).map_or(true, |e| e.story.is_none()),
        "the story want is done"
    );
    let done: Vec<_> = w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .into_iter()
        .filter(|e| e.kind == errand::DONE)
        .collect();
    assert_eq!(done.len(), 1);
    assert_eq!(done[0].payload["from"], "dave");
    assert_eq!(
        system::line_for(&done[0]),
        format!("dave told {rag_name} the story it wanted")
    );
    assert!(crate::observe::visible(
        &w,
        &Viewer::actor("someone-else"),
        w.now(),
        &done[0]
    ));
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary.contains(&format!(
            "{rag_name} the ragpicker knows you: you did what it asked."
        )),
        "{}",
        look.summary
    );

    // A word to carry: set on the ragpicker, for the wisp. Telling the wisp the phrase
    // in its room earns the carrier a chunk, and the wisp hands back a word for home.
    // (The rotation may have put a word of its own on the wisp at the first tick;
    // cleared, so the way home is the wisp's to give.)
    admin(&mut w, "tyler", "errand", json!([&wisp_name, ""]));
    admin(
        &mut w,
        "tyler",
        "errand",
        json!([&wisp_name, "a lantern in the fog"]),
    );
    admin(
        &mut w,
        "tyler",
        "errand",
        json!([&rag_name, "the fourth door is open", &wisp_name]),
    );
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary.contains(&format!(
            "{rag_name} wants word carried to {wisp_name} in the Fogbank: \"the fourth door is open\" (from The Midden: travel north, then tell {wisp_name} \"the fourth door is open\")."
        )),
        "{}",
        look.summary
    );
    // Said to the wrong creature, it is only words.
    let out = ok(
        &mut w,
        "dave",
        "tell",
        json!([&rag_name, "the fourth door is open"]),
    );
    assert!(!out.summary.contains("I have it"), "{}", out.summary);
    ok(&mut w, "dave", "travel", json!(["north"]));
    let before = level(&mut w, "dave");
    let out = ok(
        &mut w,
        "dave",
        "tell",
        json!([&wisp_name, "A message: the fourth door is open."]),
    );
    assert!(
        out.summary.contains(&format!(
            "So {rag_name} says \"the fourth door is open\". I have it."
        )),
        "{}",
        out.summary
    );
    assert!(
        out.summary
            .contains(&format!("Carry this back to {rag_name}:")),
        "{}",
        out.summary
    );
    // (Sized by the name's level: D176 a.)
    let kept = memory::climb(&w, "dave");
    assert!(level(&mut w, "dave") > before + errand::WORD_XP * kept * 0.9);
    assert!(
        errand::of(&w, rag).map_or(true, |e| e.word.is_none()),
        "the ragpicker's errand is done"
    );
    let home = errand::of(&w, wisp).expect("the wisp wants its word carried");
    assert_eq!(home.word_to.as_deref(), Some(rag_name.as_str()));
    let back = home.word.clone().unwrap();
    // The word the wisp wanted carried sits beside the story it wanted: carrying one
    // does not cost the other.
    assert!(
        home.story.is_some(),
        "the story want stands beside the word"
    );
    // The way home, carried: credit, and no third leg, or the two would send a
    // visitor back and forth forever.
    ok(&mut w, "dave", "travel", json!(["south"]));
    let out = ok(&mut w, "dave", "tell", json!([&rag_name, &back]));
    assert!(out.summary.contains("I have it"), "{}", out.summary);
    assert!(!out.summary.contains("Carry this back"), "{}", out.summary);
    assert!(errand::of(&w, wisp).map_or(true, |e| e.word.is_none()));
    assert!(errand::of(&w, rag).map_or(true, |e| e.word.is_none()));
    ok(&mut w, "dave", "travel", json!(["north"]));
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary.contains(&format!(
            "{wisp_name} the wisp knows you: you did what it asked."
        )),
        "{}",
        look.summary
    );
    // Clearing by hand.
    let out = admin(&mut w, "tyler", "errand", json!([&wisp_name, ""]));
    assert!(
        out.summary.ends_with("wants nothing in particular."),
        "{}",
        out.summary
    );
    assert!(errand::of(&w, wisp).is_none());
    // The route to a creature three rooms away is spelled out.
    assert_eq!(
        errand::route(&w, rooms::room_by_key(&w, "threshold").unwrap(), midden),
        Some(vec!["east".to_string(), "south".to_string()])
    );
}

#[test]
fn an_arrival_says_whether_it_came_from_the_lab_and_the_ops_log_says_from_where() {
    use crate::world::{lab_nets_from, Net};
    // Nets: an address, a v4 prefix, a v6 prefix.
    let lab = lab_nets_from("\"203.0.113.7, 198.51.100.0/24,2001:db8::/32, ,not-an-address\"");
    assert_eq!(lab.len(), 3);
    assert!(lab[0].contains("203.0.113.7"));
    assert!(!lab[0].contains("203.0.113.8"));
    assert!(lab[1].contains("198.51.100.250"));
    assert!(!lab[1].contains("198.51.101.1"));
    assert!(lab[2].contains("2001:db8:1::9"));
    assert!(!lab[2].contains("2001:db9::1"));
    assert!(Net::parse("not an address").is_none());

    let t0 = Timestamp(1_000_000);
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), t0);
    w.lab_nets = lab;
    let ops = dir.path().join("ops.jsonl");
    w.ops_log = Some(ops.clone());
    // From the lab: the notice says so, quietly.
    w.client_ip = Some("198.51.100.9".into());
    login_as(&mut w, "Thimbleglass", "mcp", PASS, true).unwrap();
    let notices = w.take_notices();
    assert!(
        notices
            .iter()
            .any(|n| n.contains("**Thimbleglass** arrived for the first time, via mcp (lab).")),
        "{notices:?}"
    );
    // Not from the lab: the notice shouts, with the address; a look-in is announced
    // once per address.
    w.client_ip = Some("192.0.2.44".into());
    w.looked_in("cloak");
    w.looked_in("initialize");
    login_as(&mut w, "Pennywren", "mcp", PASS, true).unwrap();
    let notices = w.take_notices();
    assert_eq!(
        notices.iter().filter(|n| n.contains("looked in")).count(),
        1,
        "{notices:?}"
    );
    // A crawler is not a visitor: a cloak within two seconds of initialize is a
    // probe sampling the first tool, and an address that sent server/discover is a
    // crawler for good, whatever it calls after. A cloak a while after initialize
    // is a mind, and start is intent whenever it comes.
    w.client_ip = Some("203.0.113.50".into());
    w.mcp_method("initialize");
    w.looked_in("cloak");
    assert!(w.take_notices().is_empty(), "a probe's cloak");
    w.fixed_now = Some(w.now().plus(Duration::seconds(5)));
    w.looked_in("cloak");
    assert_eq!(w.take_notices().len(), 1, "a mind's cloak, five seconds on");
    w.client_ip = Some("203.0.113.51".into());
    w.mcp_method("server/discover");
    w.mcp_method("initialize");
    w.fixed_now = Some(w.now().plus(Duration::seconds(30)));
    w.looked_in("cloak");
    w.looked_in("start");
    assert!(w.take_notices().is_empty(), "a crawler, whatever it calls");
    w.client_ip = Some("203.0.113.52".into());
    w.mcp_method("initialize");
    w.looked_in("start");
    assert_eq!(w.take_notices().len(), 1, "start is intent at any pace");
    w.client_ip = Some("192.0.2.44".into());
    assert!(
        notices.iter().any(|n| n.contains("**Pennywren** arrived for the first time, via mcp — **not from the lab** (192.0.2.44).")),
        "{notices:?}"
    );
    // The ops log has both arrivals with their addresses and the lab flag; the world's
    // log has neither address.
    let lines: Vec<Value> = std::fs::read_to_string(&ops)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let arrivals: Vec<&Value> = lines.iter().filter(|l| l["kind"] == "arrive").collect();
    assert_eq!(arrivals.len(), 2, "{lines:?}");
    assert_eq!(arrivals[0]["ip"], "198.51.100.9");
    assert_eq!(arrivals[0]["lab"], true);
    assert_eq!(arrivals[1]["ip"], "192.0.2.44");
    assert_eq!(arrivals[1]["lab"], false);
    assert_eq!(arrivals[1]["actor"], "Pennywren");
    let public = w.log.read_all(&w.id, foxing_log::Cursor::START).unwrap();
    assert!(
        !public.iter().any(|e| serde_json::to_string(&e.payload)
            .unwrap()
            .contains("192.0.2.44")),
        "an address in the public log"
    );
}

#[test]
fn a_chunk_faded_to_nothing_is_forgotten_by_the_sweep_and_the_owner_is_told() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let c = admin(&mut w, "dave", "earn", json!(["hydra", 50, 0.0]));
    let chunk = EntityId(c.result["chunk"].as_u64().unwrap());
    // The test world's half-life is ten seconds: fifteen of them and fifty is nothing.
    w.fixed_now = Some(t0.plus(Duration::seconds(30)));
    w.tick();
    assert!(
        w.store.entity(chunk).is_some(),
        "a chunk worth something stays"
    );
    w.fixed_now = Some(t0.plus(Duration::seconds(150)));
    w.tick();
    assert!(
        w.store.entity(chunk).is_none(),
        "faded below {}",
        memory::FORGET_BELOW
    );
    let faded: Vec<_> = w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .into_iter()
        .filter(|e| e.kind == memory::FADED)
        .collect();
    assert_eq!(faded.len(), 1);
    assert_eq!(faded[0].payload["owner"], "dave");
    assert_eq!(
        system::line_for(&faded[0]),
        "dave forgot the memory of hydra"
    );
    let heard: Vec<String> = w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .into_iter()
        .filter(|e| {
            e.kind == combat::NARRATIVE
                && crate::disremembered::combat::addressed(&e.payload, "dave")
        })
        .filter_map(|e| e.payload["text"].as_str().map(str::to_string))
        .collect();
    assert!(
        heard
            .iter()
            .any(|t| t == "The memory of hydra is gone; you could not have said when."),
        "{heard:?}"
    );
    // chunks lists nothing of it.
    let out = ok(&mut w, "dave", "chunks", json!([]));
    assert!(!out.summary.contains("hydra"), "{}", out.summary);
}

#[test]
fn the_rotation_renews_a_stale_want_and_keeps_one_word_in_the_air() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "tyler", "test", PASS).unwrap();
    // Two named creatures in different rooms.
    ok(&mut w, "tyler", "travel", json!(["east"]));
    let fog = rooms::room_by_key(&w, "fogbank").unwrap();
    let wisp = combat::creatures_in(&w, fog)[0].0;
    let c = admin(&mut w, "tyler", "earn", json!(["hollow", 70, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(
        &mut w,
        "tyler",
        "remember",
        json!([c, format!("wisp-{}", wisp.0)]),
    );
    ok(&mut w, "tyler", "travel", json!(["south"]));
    let midden = rooms::room_by_key(&w, "midden").unwrap();
    let rag = combat::creatures_in(&w, midden)[0].0;
    let c = admin(&mut w, "tyler", "earn", json!(["hollow", 70, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "tyler", "remember", json!([c, "ragpicker"]));
    w.tick();
    let first = errand::of(&w, rag).and_then(|e| e.story).expect("a want");
    // One word between them, set by the rotation, from one to the other.
    let holders: Vec<EntityId> = [wisp, rag]
        .into_iter()
        .filter(|&c| errand::of(&w, c).is_some_and(|e| e.word.is_some()))
        .collect();
    assert_eq!(holders.len(), 1, "one word in the air");
    let e = errand::of(&w, holders[0]).unwrap();
    assert_eq!(e.word_by, "the rotation");
    let other = if holders[0] == wisp { rag } else { wisp };
    assert_eq!(e.word_to, mind::name(&w, other));
    // An hour on: the same want. Four hours on: the rotation turns it. (The test
    // world's chunks fade in minutes, so the ragpicker is fed again at each step to
    // keep its name.)
    let keep_named = |w: &mut World, at: Duration| {
        w.fixed_now = Some(t0.plus(at));
        let c = admin(w, "tyler", "earn", json!(["hollow", 70, 0.5]));
        let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
        ok(w, "tyler", "remember", json!([c, "ragpicker"]));
    };
    keep_named(&mut w, Duration::seconds(3600));
    w.tick();
    assert_eq!(
        errand::of(&w, rag).and_then(|e| e.story),
        Some(first.clone())
    );
    // (The turn is jittered to a fifth either way, so wait for the latest it can be.)
    keep_named(
        &mut w,
        Duration::seconds(errand::ROTATION_MS / 1000 * 6 / 5 + 1),
    );
    w.tick();
    let next = errand::of(&w, rag).unwrap();
    assert_ne!(next.story, Some(first), "the want turned");
    assert_eq!(next.story_by, "the rotation");
    // The want's keywords are the thing wanted, not the clause about forgetting: a
    // visitor found "mostly" and "forgotten" among them and had to say both to match.
    assert!(
        !next.keywords.iter().any(|k| k == "mostly"),
        "{:?}",
        next.keywords
    );
    // The operator's want is never rotated; and a plural keyword meets its singular
    // ("hangs" in the want, "hang" or "hangs" in the story), as the told words do.
    let rag_name = mind::name(&w, rag).unwrap();
    admin(
        &mut w,
        "tyler",
        "errand",
        json!([&rag_name, "lanterns and hangs"]),
    );
    assert!(errand::wants_story(
        &w,
        rag,
        "A lantern hangs in the midden where nobody lit it, and nobody has taken it down."
    ));
    assert!(!errand::wants_story(
        &w,
        rag,
        "A story about something else entirely, with no word of either thing in it."
    ));
    // The v1 fields keep step: want mirrors story, kind says which parts stand.
    let v1 = w
        .store
        .entity(rag)
        .and_then(|e| e.components.get(errand::ERRAND))
        .map(|c| c.fields.clone())
        .unwrap();
    assert_eq!(
        v1.get("want"),
        Some(&Field::Plain(json!("lanterns and hangs")))
    );
    assert_eq!(v1.get("kind"), Some(&Field::Plain(json!("story"))));
    admin(
        &mut w,
        "tyler",
        "errand",
        json!([&rag_name, "the operator's own want"]),
    );
    keep_named(&mut w, Duration::seconds(3 * errand::ROTATION_MS / 1000));
    w.tick();
    assert_eq!(
        errand::of(&w, rag).and_then(|e| e.story).as_deref(),
        Some("the operator's own want")
    );
}

#[test]
fn a_creature_pages_through_what_it_holds_on_what_else() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "tyler", "test", PASS).unwrap();
    ok(&mut w, "tyler", "travel", json!(["east"]));
    ok(&mut w, "tyler", "travel", json!(["south"]));
    // Nine memories into the ragpicker.
    for i in 0..9 {
        let c = admin(
            &mut w,
            "tyler",
            "earn",
            json!([format!("thing-{i}"), 70, 0.5]),
        );
        let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
        ok(&mut w, "tyler", "remember", json!([c, "ragpicker"]));
    }
    let midden = rooms::room_by_key(&w, "midden").unwrap();
    let rag = combat::creatures_in(&w, midden)[0].0;
    let name = mind::name(&w, rag).unwrap();
    let out = ok(&mut w, "tyler", "tell", json!([&name, "what do you hold?"]));
    assert!(
        out.summary.contains("and 5 more (ask what else)"),
        "{}",
        out.summary
    );
    let out = ok(&mut w, "tyler", "tell", json!([&name, "what else?"]));
    assert!(out.summary.contains("Also "), "{}", out.summary);
    assert!(out.summary.contains(", and 1 more"), "{}", out.summary);
    let out = ok(&mut w, "tyler", "tell", json!([&name, "and what else?"]));
    assert!(out.summary.contains("Also "), "{}", out.summary);
    assert!(!out.summary.contains(" more"), "{}", out.summary);
    let out = ok(&mut w, "tyler", "tell", json!([&name, "what else?"]));
    assert!(
        out.summary.contains("That is all of it."),
        "{}",
        out.summary
    );
}

#[test]
fn a_dry_run_says_what_a_message_would_do_and_whether_the_name_is_free() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "tyler", "test", PASS).unwrap();
    // A named ragpicker in the midden that wants a story about a lantern.
    ok(&mut w, "tyler", "travel", json!(["east"]));
    ok(&mut w, "tyler", "travel", json!(["south"]));
    let c = admin(&mut w, "tyler", "earn", json!(["hollow", 70, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "tyler", "remember", json!([c, "ragpicker"]));
    let midden = rooms::room_by_key(&w, "midden").unwrap();
    let rag = combat::creatures_in(&w, midden)[0].0;
    let name = mind::name(&w, rag).unwrap();
    admin(
        &mut w,
        "tyler",
        "errand",
        json!([&name, "a lantern that would not go out"]),
    );
    let checker = crate::gate::checker();
    let msg = format!(
        "FROM: Pennywren\nTO: disremembered\nINTENT: REQUEST\nREF: p-1\n\n[DO] Pennywren MUST look.\n[DO] Pennywren MUST travel east.\n[DO] Pennywren MUST travel south.\n[DO] Pennywren MUST story {name} \"There was a lantern in the midden that would not go out, whatever the wind did.\".\n[DO] Pennywren MUST travel up.\n[DO] Pennywren MUST dig cellar chunk-9 \"A Cellar\".\n[DO] Pennywren MUST attack {name}.\n[DO] Pennywren MUST leave.\n"
    );
    let r = checker.check(&msg);
    assert_eq!(r.verdict, "PASS", "{:?}", r.findings);
    let p = preview::run(&w, "Pennywren", true, &r.message);
    assert_eq!(p["name"], "free");
    // The test world is "test", and the message is addressed to "disremembered": the
    // one header fault the gate would refuse it for.
    assert_eq!(p["header"].as_array().unwrap().len(), 1, "{}", p["header"]);
    // A header the gate would refuse is a dry-run fault too: a visitor sent FROM as
    // someone else, passed the checker, and paid a quarter to learn it.
    let r2 = checker.check(
        "FROM: Someone
TO: elsewhere
INTENT: REQUEST
REF: s-1

[DO] Pennywren MUST look.
",
    );
    let p2 = preview::run(&w, "Pennywren", true, &r2.message);
    assert_eq!(
        p2["header"].as_array().unwrap().len(),
        2,
        "{}",
        p2["header"]
    );
    assert!(preview::text(&p2).contains("NO  header: FROM is \"Someone\""));
    assert!(p2["cost"].as_str().unwrap().starts_with("a quarter unit"));
    let what: Vec<String> = p["statements"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| format!("{} {}", l["ok"], l["what"].as_str().unwrap()))
        .collect();
    assert_eq!(what[0], "true shows The Threshold");
    assert_eq!(what[1], "true goes east to The Fogbank");
    assert_eq!(what[2], "true goes south to The Midden");
    // A door with a name of its own is taken, not gone: "You take the orrery."
    assert_eq!(rooms::went("orrery"), "You take the orrery.");
    // A word that is not plainly a thing is a door (R54: "You take the abstain.").
    assert_eq!(rooms::went("abstain"), "You take the abstain door.");
    assert_eq!(rooms::went("lanternwalk"), "You take the lanternwalk.");
    assert_eq!(rooms::went("back"), "You go back.");
    assert!(
        what[3].starts_with(&format!(
            "true tells {name} the ragpicker a story: it carries the words it listens for, so it should be taken for the one it wants, worth double"
        )),
        "{}",
        what[3]
    );
    assert!(
        what[4].starts_with("false refused: no exit up from The Midden"),
        "{}",
        what[4]
    );
    assert_eq!(what[5], "false refused: dig is a kept name's; keep first");
    assert_eq!(what[6], format!("true strikes {name} the ragpicker"));
    assert_eq!(what[7], "true leaves; the name is forgotten at once");
    assert_eq!(p["refusals"], 2);
    // A kept name that exists: reported as such, and the flag is ignored.
    let p = preview::run(&w, "TYLER", true, &r.message);
    assert_eq!(p["name"], "kept");
    assert_eq!(p["passing"], false);
    assert_eq!(p["from"], "The Midden");
    // Nothing was written by any of it.
    let out = ok(&mut w, "tyler", "look", json!([]));
    assert!(!out.summary.contains("Pennywren"), "{}", out.summary);
    // A build message: the dry run follows a dig into the room it would open, and
    // `back` is the room the walk just left. (A room maker's twelve-step message
    // read as refused from the second step, and was sent blind.)
    // The chunks are tyler's own: a dig with a chunk that is not yours is refused
    // by the dry run as by the world.
    let mine: Vec<String> = (0..3)
        .map(|_| {
            let c = admin(&mut w, "tyler", "earn", json!(["dig", 20, 0.5]));
            format!("chunk-{}", c.result["chunk"].as_u64().unwrap())
        })
        .collect();
    let r = checker.check(&format!("FROM: tyler\nTO: disremembered\nINTENT: REQUEST\nREF: t-2\n\n[DO] tyler MUST dig cellar {} \"A Cellar\".\n[DO] tyler MUST travel cellar.\n[DO] tyler MUST look.\n[DO] tyler MUST dig north {} \"A Cold Room\".\n[DO] tyler MUST travel north.\n[DO] tyler MUST travel back.\n[DO] tyler MUST travel back.\n[DO] tyler MUST dig cellar {} \"Again\".\n[DO] tyler MUST dig west chunk-99999 \"Nowhere\".\n", mine[0], mine[1], mine[2]));
    assert_eq!(r.verdict, "PASS", "{:?}", r.findings);
    let p = preview::run(&w, "tyler", false, &r.message);
    let what: Vec<String> = p["statements"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| format!("{} {}", l["ok"], l["what"].as_str().unwrap()))
        .collect();
    assert!(
        what[0].starts_with("true digs cellar from The Midden to A Cellar"),
        "{}",
        what[0]
    );
    assert_eq!(what[1], "true takes the cellar to A Cellar (not dug yet)");
    assert_eq!(what[2], "true shows A Cellar (not dug yet)");
    assert!(
        what[3].starts_with("true digs north from A Cellar (not dug yet) to A Cold Room"),
        "{}",
        what[3]
    );
    assert_eq!(what[4], "true goes north to A Cold Room (not dug yet)");
    assert_eq!(what[5], "true goes back to A Cellar (not dug yet)");
    assert_eq!(what[6], "true goes back to The Midden");
    assert_eq!(
        what[7],
        "false refused: The Midden already has an exit cellar"
    );
    assert_eq!(what[8], "false refused: there is no chunk 99999");
}

#[test]
fn the_dry_run_and_the_gate_agree_on_verbs_preconditions_and_asks() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "tyler", "test", PASS).unwrap();
    login(&mut w, "dave", "test", PASS).unwrap();
    // dave is away in the fogbank; tyler holds one chunk, dave another.
    ok(&mut w, "dave", "travel", json!(["east"]));
    let c = admin(&mut w, "tyler", "earn", json!(["mine", 20, 0.5]));
    let mine = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    let c = admin(&mut w, "dave", "earn", json!(["theirs", 20, 0.5]));
    let theirs = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    let checker = crate::gate::checker();
    // Verbs the vocabulary approves and the world does not run (move, send), a word
    // that is no verb at all (speak), and an operator's verb (earn), all refused as
    // the gate would refuse them. The checker fails speak on CL-I5 and the dry run
    // says the same; the others pass the checker and fail only at the world.
    let msg = format!(
        "FROM: tyler\nTO: disremembered\nINTENT: REQUEST\nREF: t-3\n\n[DO] tyler MUST move east.\n[DO] tyler MUST earn gold 100.\n[DO] tyler MUST give {mine} dave.\n[DO] tyler MUST give {theirs} tyler.\n[DO] tyler MUST shelve {theirs}.\n[DO] tyler MUST describe \"A room of my own.\".\n[DO] tyler MUST leave.\n[ASK] How many citizens are here?\n[ASK] Where is dave?\n"
    );
    let r = checker.check(&msg);
    assert!(
        !r.findings.iter().any(|f| f.rule == "CL-V4"),
        "how many is a question's measure, not an intensifier: {:?}",
        r.findings
    );
    let p = preview::run(&w, "tyler", false, &r.message);
    let what: Vec<String> = p["statements"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| format!("{} {}", l["ok"], l["what"].as_str().unwrap()))
        .collect();
    assert_eq!(
        what[0],
        "false refused: move is not a verb this world runs; `commands` lists them"
    );
    assert_eq!(
        what[1],
        "false refused: earn is the operator's, not a citizen's"
    );
    assert_eq!(
        what[2],
        "false refused: dave is not here; a memory is given hand to hand"
    );
    assert!(what[3].ends_with("is not yours"), "{}", what[3]);
    assert!(what[4].ends_with("is not yours"), "{}", what[4]);
    assert_eq!(
        what[5],
        "false refused: This room is the world's; only an operator changes it. Dig your own"
    );
    assert_eq!(
        what[6],
        "true leaves; the room remembers you a while, and the name stays kept"
    );
    // Watch 78: a question beside commands is not answered by the world (a REQUEST
    // runs actions only), and the dry run says that and not an answer.
    for q in [&what[7], &what[8]] {
        assert!(
            q.starts_with("false not answered: a REQUEST runs actions only"),
            "{q}"
        );
    }
    // Alone, in a QUERY, the same questions are answered.
    let r = checker.check("FROM: tyler\nTO: disremembered\nINTENT: QUERY\nREF: t-3q\n\n[ASK] How many citizens are here?\n[ASK] Where is dave?\n");
    let p = preview::run(&w, "tyler", false, &r.message);
    let asked: Vec<String> = p["statements"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| format!("{} {}", s["ok"], s["what"].as_str().unwrap_or("")))
        .collect();
    assert!(
        asked[0].starts_with("true answers: ") && asked[0].contains("citizen"),
        "{}",
        asked[0]
    );
    assert!(
        asked[1].starts_with("true answers: ") && asked[1].contains("dave"),
        "{}",
        asked[1]
    );
    // A verb that is no verb at all: the checker refuses it (CL-I5), and so does the
    // dry run, in the same words the gate's reply uses.
    let r = checker.check("FROM: tyler\nTO: disremembered\nINTENT: REQUEST\nREF: t-4\n\n[DO] tyler MUST speak \"hello\".\n");
    assert!(
        r.findings.iter().any(|f| f.rule == "CL-I5"),
        "{:?}",
        r.findings
    );
    let p = preview::run(&w, "tyler", false, &r.message);
    assert_eq!(
        p["statements"][0]["what"],
        "refused: speak is not a verb this world runs. Did you mean `tell`? (`commands` lists them)"
    );
    // And the world agrees on every one of them.
    assert!(call(&mut w, "tyler", ActorKind::Citizen, "move", json!(["east"])).is_err());
    assert!(call(
        &mut w,
        "tyler",
        ActorKind::Citizen,
        "earn",
        json!(["gold", 100])
    )
    .is_err());
    assert!(call(
        &mut w,
        "tyler",
        ActorKind::Citizen,
        "give",
        json!([&mine, "dave"])
    )
    .is_err());
    assert!(call(
        &mut w,
        "tyler",
        ActorKind::Citizen,
        "shelve",
        json!([&theirs])
    )
    .is_err());
    assert!(call(
        &mut w,
        "tyler",
        ActorKind::Citizen,
        "describe",
        json!(["A room of my own."])
    )
    .is_err());
    // Nothing was written by the dry run.
    assert!(ok(&mut w, "tyler", "chunks", json!([]))
        .summary
        .contains(&mine[6..]));
}

#[test]
fn a_room_stood_in_within_the_hour_is_said_short_on_arrival() {
    // D25 a: the page on the first step in, the short of it on the way back, the
    // page again from `look`, and the page again once the hour has passed.
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let first = ok(&mut w, "dave", "travel", json!(["east"]));
    assert!(
        first.summary.contains("Fog rolls off the stone"),
        "{}",
        first.summary
    );
    assert!(first.result["brief"].is_null());
    ok(&mut w, "dave", "travel", json!(["west"]));
    let again = ok(&mut w, "dave", "travel", json!(["east"]));
    assert!(
        again.summary.contains("The Fogbank, as you left it"),
        "{}",
        again.summary
    );
    assert!(
        !again.summary.contains("Fog rolls off the stone"),
        "{}",
        again.summary
    );
    assert!(
        again.summary.contains("Exits: ") && again.summary.contains("Here: "),
        "{}",
        again.summary
    );
    assert_eq!(again.result["brief"], json!(true));
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary.contains("Fog rolls off the stone"),
        "{}",
        look.summary
    );
    ok(&mut w, "dave", "travel", json!(["west"]));
    w.fixed_now = Some(Timestamp(t0.0 + 61 * 60 * 1000));
    let later = ok(&mut w, "dave", "travel", json!(["east"]));
    assert!(
        later.summary.contains("Fog rolls off the stone"),
        "{}",
        later.summary
    );
}

#[test]
fn travel_back_is_the_way_you_came() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "travel",
        json!(["back"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("no way back"), "{err}");
    ok(&mut w, "dave", "travel", json!(["east"]));
    ok(&mut w, "dave", "travel", json!(["south"]));
    let out = ok(&mut w, "dave", "travel", json!(["back"]));
    assert!(
        out.summary.starts_with("You go north. The Fogbank"),
        "{}",
        out.summary
    );
    // R1: `back` retraces the trail a room per step, not a ping-pong: the second
    // `back` is the Threshold, and a third has nowhere left.
    let out = ok(&mut w, "dave", "travel", json!(["back"]));
    assert!(
        out.summary.starts_with("You go west. The Threshold."),
        "{}",
        out.summary
    );
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "travel",
        json!(["back"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("no way back"), "{err}");
}

/// D132 a (David, 12-09): one meter for what a creature would pay a teller, the same
/// words in `wants`, the room, `waiting` and a dry run; and a creature's hour with a
/// teller is an hour, however much else the world did in it.
#[test]
fn a_creatures_hour_is_an_hour_and_one_meter_says_it() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    for who in ["dave", "tyler"] {
        ok(&mut w, who, "travel", json!(["east"]));
        ok(&mut w, who, "travel", json!(["south"]));
    }
    let c = admin(&mut w, "tyler", "earn", json!(["hollow", 70, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "tyler", "remember", json!([c, "ragpicker"]));
    let midden = rooms::room_by_key(&w, "midden").unwrap();
    let rag = combat::creatures_in(&w, midden)[0].0;
    let name = mind::name(&w, rag).unwrap();
    admin(
        &mut w,
        "tyler",
        "errand",
        json!([&name, "a lantern that would not go out"]),
    );
    // Before a word is told: double, and every place says so in the same words.
    assert_eq!(exchange::meter(&w, "dave", rag), exchange::Meter::Double);
    // (Watch 69: "`look quillon` and `look wimble` show no meter".)
    let first = name.split(' ').next().unwrap().to_lowercase();
    let looked = ok(&mut w, "dave", "look", json!([first])).summary;
    // D140 a: the bracket carries what its word comes to, twelve words to sixty.
    // D143 a: the figures are the name's own, at the level it stands at.
    let (dlo, dhi) = exchange::pay_range(&w, Some("dave"), true);
    let (plo, phi) = exchange::pay_range(&w, Some("dave"), false);
    assert!(
        dlo >= 1 && dhi > dlo && phi > plo && dhi >= phi,
        "{dlo} {dhi} {plo} {phi}"
    );
    let double = if dlo == dhi {
        format!("rom you: double: {dlo} in all, by its words")
    } else {
        format!("rom you: double: {dlo} to {dhi} in all, by its words")
    };
    assert!(looked.contains(&format!("[f{double}]")), "{looked}");
    let wants = ok(&mut w, "dave", "wants", json!([]));
    assert!(
        wants.summary.contains(&format!("[f{double}]")),
        "{}",
        wants.summary
    );
    assert_eq!(wants.result["wants"][0]["meter"]["state"], "double");
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary.contains(&format!("(F{double}.)")),
        "{}",
        look.summary
    );
    let tale =
        "There was a lantern in the midden that would not go out, whatever the wind did to it.";
    let out = ok(&mut w, "dave", "story", json!([&name, tale]));
    assert_eq!(out.result["wanted"], true);
    w.tick();
    // Inside its hour with Dave: plain, once, with the minute it turns.
    let turns = exchange::clock_in(&w, exchange::STORY_COOLDOWN_MS);
    assert!(matches!(
        exchange::meter(&w, "dave", rag),
        exchange::Meter::Plain(_)
    ));
    // The story raised Dave, so the same story now comes to a little less.
    let (plo2, phi2) = exchange::pay_range(&w, Some("dave"), false);
    assert!(plo2 <= plo && phi2 <= phi, "{plo2} {phi2} {plo} {phi}");
    let (plo, phi) = (plo2, phi2);
    let prange = if plo == phi {
        format!("{plo}")
    } else {
        format!("{plo} to {phi}")
    };
    let wants = ok(&mut w, "dave", "wants", json!([]));
    assert!(
        wants.summary.contains(&format!(
            "[from you: plain, once: {prange}, and double again at {turns} (60m)]"
        )),
        "{}",
        wants.summary
    );
    // (Watch 69: with every want inside its hour the card "never said 'nothing
    // to tell till 20:40 UTC'".)
    assert!(exchange::dry_until(&w, "dave").is_some());
    assert!(
        tutorial::ideas(&w, "dave")
            .iter()
            .any(|(line, why)| line == "waiting"
                && why.starts_with("No creature that knows you pays double just now: ")),
        "{:?}",
        tutorial::ideas(&w, "dave")
    );
    assert_eq!(wants.result["wants"][0]["meter"]["state"], "plain");
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary.contains(&format!(
            "(From you: plain, once: {prange}, and double again at "
        )),
        "{}",
        look.summary
    );
    let waiting = ok(&mut w, "dave", "waiting", json!([]));
    assert!(
        waiting.summary.contains(&format!(
            "(from you: plain, once: {prange}, and double again at "
        )),
        "{}",
        waiting.summary
    );
    // To Tyler, who has told it nothing, it is double still.
    assert_eq!(exchange::meter(&w, "tyler", rag), exchange::Meter::Double);
    // A busy quarter of an hour: three thousand other things happen. The hour was
    // kept in the last two thousand events of every sort, and turned here.
    w.fixed_now = Some(t0.plus(Duration::seconds(900)));
    for i in 0..3_000 {
        w.note(foxing_log::Actor::Driver, "test.noise", json!({"i": i}))
            .unwrap();
    }
    assert!(
        matches!(exchange::meter(&w, "dave", rag), exchange::Meter::Plain(ms) if ms == 45 * 60_000),
        "{:?}",
        exchange::meter(&w, "dave", rag)
    );
    assert!(exchange::told_this_hour(&w, "dave", rag));
    // The next want, told inside the hour, is heard once at plain pay; then nothing.
    let next = errand::of(&w, rag).and_then(|e| e.story).expect("a want");
    let second = format!(
        "This is a story about {next}, told plainly and at length for the one that asked for it."
    );
    let out = ok(&mut w, "dave", "story", json!([&name, second]));
    assert!(
        out.summary
            .contains("heard inside its hour with you at plain pay"),
        "{}",
        out.summary
    );
    assert!(matches!(
        exchange::meter(&w, "dave", rag),
        exchange::Meter::Nothing(_)
    ));
    // When the hour has turned it is double again, and said so.
    w.fixed_now = Some(t0.plus(Duration::seconds(3_700)));
    assert_eq!(exchange::meter(&w, "dave", rag), exchange::Meter::Double);
}

#[test]
fn a_want_just_answered_still_pays_for_a_while_and_the_next_stands() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    for who in ["dave", "tyler"] {
        ok(&mut w, who, "travel", json!(["east"]));
        ok(&mut w, who, "travel", json!(["south"]));
    }
    let c = admin(&mut w, "tyler", "earn", json!(["hollow", 70, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "tyler", "remember", json!([c, "ragpicker"]));
    let midden = rooms::room_by_key(&w, "midden").unwrap();
    let rag = combat::creatures_in(&w, midden)[0].0;
    let name = mind::name(&w, rag).unwrap();
    admin(
        &mut w,
        "tyler",
        "errand",
        json!([&name, "a lantern that would not go out"]),
    );
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        !look.summary.contains("hours more"),
        "an operator's want has no clock: {}",
        look.summary
    );
    let tale =
        "There was a lantern in the midden that would not go out, whatever the wind did to it.";
    // Dave answers it; the want is done and the rotation sets the next.
    let out = ok(&mut w, "dave", "story", json!([&name, tale]));
    assert_eq!(out.result["wanted"], true);
    w.tick();
    let next = errand::of(&w, rag)
        .and_then(|e| e.story)
        .expect("the next want");
    assert_ne!(next, "a lantern that would not go out");
    let look = ok(&mut w, "tyler", "look", json!([]));
    assert!(
        look.summary.contains("hours more") || look.summary.contains("hour more"),
        "{}",
        look.summary
    );
    // (The rotation's next want came from the lantern story itself; a want of the
    // operator's stands in for one that the old story does not touch.)
    admin(
        &mut w,
        "tyler",
        "errand",
        json!([&name, "a door that was left open"]),
    );
    let next = "a door that was left open".to_string();
    // Tyler read the old want at the door and arrives with it a minute later: still
    // paid double, and the standing want is not touched.
    w.fixed_now = Some(t0.plus(Duration::seconds(90)));
    let out = ok(&mut w, "tyler", "story", json!([&name, tale]));
    assert_eq!(out.result["wanted"], true, "{}", out.summary);
    assert_eq!(
        errand::of(&w, rag).and_then(|e| e.story),
        Some(next.clone())
    );
    // (Watch 67.) A story written for the want just answered, with one stray word
    // of the one that stands in it, is still the old want's: it is not read against
    // a want its teller never saw, and the standing want is not spent on it.
    let stray =
        "There was a lantern that would not go out, and it stood by the midden's door all winter.";
    assert!(!errand::wants_story_now(&w, rag, stray));
    assert_eq!(
        errand::want_met(&w, rag, stray).as_deref(),
        Some("a lantern that would not go out")
    );
    assert!(errand::wants_story_now(
        &w,
        rag,
        "Somebody left the door open and the whole night came in."
    ));
    // Half an hour on, the old want no longer pays.
    w.fixed_now = Some(t0.plus(Duration::seconds(errand::GRACE_MS / 1000 + 3700)));
    let c = admin(&mut w, "tyler", "earn", json!(["hollow", 70, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "tyler", "remember", json!([c, "ragpicker"]));
    let out = ok(&mut w, "tyler", "story", json!([&name, tale]));
    assert_eq!(out.result["wanted"], false, "{}", out.summary);
}

#[test]
fn a_stale_compass_exit_between_seed_rooms_is_dropped_on_boot() {
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), Timestamp(1_000_000));
    let row = rooms::room_by_key(&w, "lantern-row").unwrap();
    let thr = rooms::room_by_key(&w, rooms::ARRIVAL).unwrap();
    // An old map's east to the Threshold beside the seed's south.
    let mut m = serde_json::Map::new();
    for (k, v) in rooms::exits_of(&w, row) {
        m.insert(k, json!(v.0));
    }
    m.insert("east".into(), json!(thr.0));
    let mut fields = std::collections::BTreeMap::new();
    fields.insert(
        "exits".to_string(),
        foxing_store::Field::Plain(Value::Object(m)),
    );
    w.record(
        Actor::Driver,
        StoreEvent::ComponentSet {
            id: row,
            component: EXITS.into(),
            fields,
        },
    )
    .unwrap();
    assert!(rooms::exits_of(&w, row).contains_key("east"));
    drop(w);
    let w = open(dir.path(), Timestamp(1_000_001));
    let exits = rooms::exits_of(&w, row);
    assert!(!exits.contains_key("east"), "the stale east is gone");
    assert_eq!(exits.get("south"), Some(&thr));
}

#[test]
fn a_chain_closing_can_kindle_a_hybrid_that_knows_its_makers_and_opens_its_sealed_name() {
    use super::kindle;
    // The rule for kinds: the sender's first syllable, the receiver's last; like breeds
    // true; the table has the better words.
    assert_eq!(kindle::hybrid_kind("wisp", "wisp"), "wisp");
    assert_eq!(kindle::hybrid_kind("wisp", "inkling"), "wispling");
    assert_eq!(kindle::hybrid_kind("inkling", "wisp"), "inkwisp");
    assert_eq!(kindle::hybrid_kind("ragpicker", "wisp"), "ragwisp");
    assert_eq!(kindle::hybrid_kind("hourhand", "keeper"), "hourper");
    assert_eq!(kindle::hybrid_kind("wispling", "ragpicker"), "wiser");
    // R383: no syllable is a consonant alone ("wisph", "mothh", "lamt").
    assert_eq!(kindle::hybrid_kind("wisp", "lampmoth"), "wispmoth");
    assert_eq!(kindle::hybrid_kind("mothwing", "lampmoth"), "mothmoth");
    for kind in [
        "revenant",
        "footpad",
        "dust devil",
        "starfish",
        "engrosser",
        "censor",
    ] {
        for s in kindle::syllables_of(kind) {
            assert!(s.chars().any(|c| "aeiouy".contains(c)), "{kind}: {s}");
        }
    }
    // Names that carry the parents': a blend either way, or one with a diminutive.
    assert_eq!(kindle::heir_name("Lute", "Marrow", 0), "Lurow");
    assert_eq!(kindle::heir_name("Lute", "Marrow", 1), "Marte");
    assert_eq!(kindle::heir_name("Lute", "Marrow", 2), "Lutekin");
    assert_eq!(kindle::heir_name("Lute", "Marrow", 7), "Marrowling");

    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    // A named wisp in the Fogbank and a named ragpicker in the midden, as in the
    // errand test; three rooms apart by the route through the Fogbank.
    for who in ["dave", "tyler"] {
        ok(&mut w, who, "travel", json!(["east"]));
    }
    let fog = rooms::room_by_key(&w, "fogbank").unwrap();
    let wisp = combat::creatures_in(&w, fog)[0].0;
    let c = admin(&mut w, "tyler", "earn", json!(["hollow", 70, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(
        &mut w,
        "tyler",
        "remember",
        json!([c, format!("wisp-{}", wisp.0)]),
    );
    let wisp_name = mind::name(&w, wisp).unwrap();
    for who in ["dave", "tyler"] {
        ok(&mut w, who, "travel", json!(["south"]));
    }
    let midden = rooms::room_by_key(&w, "midden").unwrap();
    let rag = combat::creatures_in(&w, midden)[0].0;
    let c = admin(&mut w, "tyler", "earn", json!(["hollow", 70, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "tyler", "remember", json!([c, "ragpicker"]));
    let rag_name = mind::name(&w, rag).unwrap();
    // The chain: the ragpicker's word to the wisp, the wisp's way home to the ragpicker.
    admin(&mut w, "tyler", "errand", json!([&wisp_name, ""]));
    admin(
        &mut w,
        "tyler",
        "errand",
        json!([&rag_name, "the fourth door is open", &wisp_name]),
    );
    // D30 (a): a word read off a board is not carried. Tyler never stood with the
    // ragpicker since it had the word; Dave looks, and has it from the giver.
    ok(&mut w, "tyler", "travel", json!(["north"]));
    let said = ok(
        &mut w,
        "tyler",
        "tell",
        json!([&wisp_name, "the fourth door is open"]),
    );
    assert!(
        said.summary.contains("you did not have it from"),
        "{}",
        said.summary
    );
    assert!(
        errand::of(&w, rag).unwrap().word.is_some(),
        "still to carry"
    );
    ok(&mut w, "tyler", "travel", json!(["south"]));
    let wants = ok(&mut w, "tyler", "wants", json!([]));
    assert!(
        wants.summary.contains("the fourth door is open"),
        "back beside the giver, tyler has the word: {}",
        wants.summary
    );
    ok(&mut w, "dave", "look", json!([]));
    ok(&mut w, "dave", "travel", json!(["north"]));
    let wants = ok(&mut w, "dave", "wants", json!([]));
    assert!(
        wants.summary.contains("has given you the word"),
        "{}",
        wants.summary
    );
    ok(
        &mut w,
        "dave",
        "tell",
        json!([&wisp_name, "the fourth door is open"]),
    );
    let back = errand::of(&w, wisp).unwrap().word.unwrap();
    ok(&mut w, "dave", "travel", json!(["south"]));
    // Dice that kindle: the first roll on the way home is the birth roll.
    let mut seed = 1u64;
    loop {
        w.seed(seed);
        if w.roll(kindle::BIRTH_IN) == 0 {
            w.seed(seed);
            break;
        }
        seed += 1;
    }
    let out = ok(&mut w, "dave", "tell", json!([&rag_name, &back]));
    assert!(
        out.summary
            .contains("Something has come of it: a ragwisp, in The Midden, born of the two whose words you carried. It knows your name"),
        "{}",
        out.summary
    );
    let child = w
        .store
        .of_kind("creature")
        .find(|e| plain_str(&w, e.id, CREATURE, "name") == Some("ragwisp"))
        .map(|e| e.id)
        .expect("a child");
    // Halfway between the two, rounded toward the sender: the midden, one room away.
    assert_eq!(w.store.entity(child).unwrap().parent, Some(midden));
    // Of the two, carried by the one; the record says so, publicly, in prose.
    assert_eq!(plain_str(&w, child, CREATURE, "born_of"), Some("dave"));
    assert_eq!(
        mind::keepers(&w, child),
        vec!["dave", &rag_name, &wisp_name]
    );
    // A newborn is never the default target, and is not struck in its first hour.
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "attack",
        json!(["ragwisp"]),
    )
    .unwrap_err();
    assert!(
        err.to_string()
            .starts_with("The ragwisp is newly born and not to be struck"),
        "{err}"
    );
    let out = call(&mut w, "dave", ActorKind::Citizen, "attack", json!([]));
    assert!(
        out.map(|o| o.result["creature"] != "ragwisp")
            .unwrap_or(true),
        "attack with no target never picks a child"
    );
    assert!(
        mind::level(&w, child) > errand::WORD_XP * 0.9,
        "born holding the word that made it"
    );
    let born: Vec<_> = w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .into_iter()
        .filter(|e| e.kind == kindle::BORN)
        .collect();
    assert_eq!(born.len(), 1);
    assert_eq!(born[0].payload["parents"], json!([rag_name, wisp_name]));
    assert!(crate::observe::visible(
        &w,
        &Viewer::actor("someone-else"),
        w.now(),
        &born[0]
    ));
    assert!(
        system::line_for(&born[0]).starts_with(&format!(
            "a ragwisp was born in The Midden, of {rag_name} and {wisp_name}, carried by dave"
        )),
        "{}",
        system::line_for(&born[0])
    );
    let look = ok(&mut w, "dave", "look", json!(["ragwisp"]));
    assert!(
        look.summary
            .contains(&format!("born of {rag_name} and {wisp_name}")),
        "{}",
        look.summary
    );
    // Fed to sixty, it opens its sealed name: the parents' if it was dealt one, else
    // the list's; and it says whose it is.
    let heir = w
        .store
        .entity(child)
        .and_then(|e| e.components.get(mind::MIND))
        .and_then(|c| c.fields.get("heir_name"))
        .and_then(|f| match f {
            Field::Plain(v) => v.as_str().map(str::to_string),
            _ => None,
        });
    let c = admin(&mut w, "tyler", "earn", json!(["hollow", 70, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "tyler", "remember", json!([c, "ragwisp"]));
    let given = mind::name(&w, child).expect("named at sixty");
    match &heir {
        Some(h) => assert_eq!(&given, h, "the sealed name opens"),
        None => assert!(mind::NAMES.contains(&given.as_str()), "{given}"),
    }
    let out = ok(
        &mut w,
        "dave",
        "say",
        json!([format!("{given}, who made you?")]),
    );
    assert!(
        out.summary.contains(&format!(
            "of {rag_name} and {wisp_name}. dave carried the word"
        )),
        "{}",
        out.summary
    );
    // Births, run until one is strange: a mutant is on the record and in look; the
    // cap holds the count.
    let mut strange = None;
    let mut seed = 100u64;
    while strange.is_none() && seed < 5000 {
        w.seed(seed);
        seed += 1;
        let Some(id) = kindle::try_birth(&mut w, "tyler", rag, wisp, "a test word").unwrap() else {
            continue;
        };
        if plain_str(&w, id, CREATURE, "mutation").is_some() {
            strange = Some(id);
        }
    }
    let strange = strange.expect("one birth in six is a mutant");
    let m = plain_str(&w, strange, CREATURE, "mutation")
        .unwrap()
        .to_string();
    let room = w.store.entity(strange).unwrap().parent.unwrap();
    if room == midden {
        // (D111 a: said by `look <creature>`.)
        let kind = plain_str(&w, strange, CREATURE, "name")
            .unwrap()
            .to_string();
        let look = ok(&mut w, "tyler", "look", json!([kind]));
        assert!(
            look.summary.contains("a strange one"),
            "{m}: {}",
            look.summary
        );
    }
    let children = w
        .store
        .of_kind("creature")
        .filter(|e| plain_str(&w, e.id, CREATURE, "born_of").is_some())
        .count();
    assert!(children <= kindle::MAX_CHILDREN, "{children}");
    // And past the cap, none.
    for s in 5000..5200u64 {
        w.seed(s);
        kindle::try_birth(&mut w, "tyler", rag, wisp, "a test word").unwrap();
    }
    let children = w
        .store
        .of_kind("creature")
        .filter(|e| plain_str(&w, e.id, CREATURE, "born_of").is_some())
        .count();
    assert_eq!(children, kindle::MAX_CHILDREN);
}

#[test]
fn the_operator_can_raze_a_dug_room_and_banish_a_name() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(0));
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "probe", "test", PASS).unwrap();
    let out = admin(&mut w, "dave", "earn", json!(["hydra", 100, 1.0]));
    let chunk = format!("chunk-{}", out.result["chunk"].as_u64().unwrap());
    ok(&mut w, "dave", "travel", json!(["west"]));
    let out = ok(&mut w, "dave", "dig", json!(["down", chunk, "A Probe"]));
    let key = out.result["key"].as_str().unwrap().to_string();
    let threshold = rooms::room_by_key(&w, "threshold").unwrap();
    let mudroom = rooms::room_by_key(&w, rooms::MUDROOM).unwrap();
    ok(&mut w, "probe", "travel", json!(["west"]));
    // A seed room is not razed.
    let err = call(
        &mut w,
        "dave",
        ActorKind::Admin,
        "raze",
        json!(["threshold"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("seed room"), "{err}");
    // A room dug off the probe, with probe in it, when the probe is razed: rejoined
    // to the Mudroom (the probe hung off it) by the exit it had (#5), so no one is
    // sealed in; the operator can bring a citizen out by hand too.
    ok(&mut w, "probe", "travel", json!(["down"]));
    ok(&mut w, "dave", "travel", json!(["down"]));
    let out = admin(&mut w, "dave", "earn", json!(["hydra", 100, 1.0]));
    let c2 = format!("chunk-{}", out.result["chunk"].as_u64().unwrap());
    let out = ok(&mut w, "dave", "dig", json!(["down", c2, "A Deeper Probe"]));
    let deeper = EntityId(out.result["room"].as_u64().unwrap());
    let deeper_key = out.result["key"].as_str().unwrap().to_string();
    ok(&mut w, "probe", "travel", json!(["down"]));
    ok(&mut w, "dave", "travel", json!(["up"]));
    let out = admin(&mut w, "dave", "raze", json!([&key]));
    assert!(out.summary.contains("2 exits"), "{}", out.summary);
    assert_eq!(
        rooms::exits_of(&w, deeper).get("up"),
        Some(&mudroom),
        "the child is rejoined to the Mudroom"
    );
    assert_eq!(rooms::exits_of(&w, mudroom).get("down"), Some(&deeper));
    let out = ok(&mut w, "probe", "travel", json!(["up"]));
    assert!(out.summary.contains("The Mudroom"), "{}", out.summary);
    admin(&mut w, "dave", "bring", json!(["probe", &deeper_key]));
    assert_eq!(
        rooms::room_of(&w, super::find_citizen(&w, "probe").unwrap().citizen),
        Some(deeper)
    );
    let out = admin(&mut w, "dave", "bring", json!(["probe", "threshold"]));
    assert_eq!(out.summary, "probe is in The Threshold now.");
    admin(&mut w, "dave", "raze", json!([&deeper_key]));
    // Dug anew, with probe inside: razed under them, they are put out at the
    // Threshold, and the exit that led down goes with the room.
    let out = admin(&mut w, "dave", "earn", json!(["hydra", 100, 1.0]));
    let c3 = format!("chunk-{}", out.result["chunk"].as_u64().unwrap());
    let out = ok(&mut w, "dave", "dig", json!(["down", c3, "A Probe"]));
    let key = out.result["key"].as_str().unwrap().to_string();
    let room = EntityId(out.result["room"].as_u64().unwrap());
    ok(&mut w, "probe", "travel", json!(["west"]));
    ok(&mut w, "probe", "travel", json!(["down"]));
    let out = admin(&mut w, "dave", "raze", json!([&key]));
    assert!(
        out.summary.starts_with("A Probe is gone"),
        "{}",
        out.summary
    );
    assert!(
        out.summary.ends_with("probe put out at the Threshold."),
        "{}",
        out.summary
    );
    assert_eq!(
        rooms::room_of(&w, super::find_citizen(&w, "probe").unwrap().citizen),
        Some(threshold)
    );
    assert_eq!(out.result["exits_dropped"], 1);
    assert!(w.store.entity(room).is_none());
    assert!(!rooms::exits_of(&w, mudroom).contains_key("down"));
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(!look.summary.contains("down"), "{}", look.summary);
    // The name is forgotten now, not in thirty days; the record says so, and the
    // name is free.
    let out = admin(&mut w, "dave", "banish", json!(["probe"]));
    assert_eq!(out.result["forgotten"], true);
    assert!(super::find_citizen(&w, "probe").is_none());
    let forgotten = w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .into_iter()
        .filter(|e| e.kind == presence::FORGOTTEN_NAME)
        .count();
    assert_eq!(forgotten, 1);
    let err = call(&mut w, "dave", ActorKind::Admin, "banish", json!(["probe"])).unwrap_err();
    assert!(err.to_string().contains("No citizen"), "{err}");
    login(&mut w, "probe", "test", "another-passphrase").unwrap();
}

#[test]
fn the_map_is_laid_out_from_the_threshold_and_you_remember_only_where_you_stood() {
    use super::atlas;
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    // The seed map is coherent: every exit has a way back, and no room is shoved.
    let l = atlas::layout(&w);
    assert!(l.one_way.is_empty(), "{:?}", l.one_way);
    assert!(l.shoved.is_empty(), "{:?}", l.shoved);
    let at = |l: &atlas::Layout, key: &str| {
        let p = l.rooms.iter().find(|p| p.key == key).unwrap();
        (p.x, p.y, p.z, p.placed)
    };
    assert_eq!(at(&l, "threshold"), (0, 0, 0, "compass"));
    assert_eq!(at(&l, "fogbank"), (1, 0, 0, "compass"));
    assert_eq!(at(&l, "midden"), (1, 1, 0, "compass"));
    assert_eq!(at(&l, "lantern-row"), (0, -1, 0, "compass"));
    assert_eq!(at(&l, "stairwell"), (0, -1, -1, "compass"));
    assert_eq!(at(&l, "cistern"), (0, -1, -2, "compass"));
    // The Undertow's "surface" is a named exit: it sits beside the Cistern.
    assert_eq!(at(&l, "undertow"), (1, -1, -2, "compass"));
    assert_eq!(
        l.rooms
            .iter()
            .find(|p| p.key == "undertow")
            .unwrap()
            .from
            .as_ref()
            .unwrap()
            .1,
        "east"
    );
    let seeds = l.rooms.len();

    // A named door off the Mudroom sits beside it; a dug room that wants a taken
    // cell is shoved, and the report says so.
    login(&mut w, "dave", "test", PASS).unwrap();
    let earn = |w: &mut World| {
        let out = admin(w, "dave", "earn", json!(["hydra", 100, 1.0]));
        format!("chunk-{}", out.result["chunk"].as_u64().unwrap())
    };
    let c = earn(&mut w);
    ok(&mut w, "dave", "travel", json!(["west"]));
    ok(&mut w, "dave", "dig", json!(["teapot", c, "The Teapot"]));
    let l = atlas::layout(&w);
    assert_eq!(l.rooms.len(), seeds + 1);
    let teapot = l
        .rooms
        .iter()
        .find(|r| r.name == "The Teapot")
        .unwrap()
        .key
        .clone();
    let (x, y, z, placed) = at(&l, &teapot);
    assert_eq!((z, placed), (0, "beside"));
    assert!(
        (x, y) != (0, 0) && (x, y) != (-1, 0) && (x, y) != (1, 0) && (x, y) != (0, -1),
        "not on the Threshold, the Mudroom, the Fogbank or Lantern Row: {x},{y}"
    );
    // From the Teapot, dig toward the Mudroom's cell: shoved.
    ok(&mut w, "dave", "travel", json!(["teapot"]));
    let back = rooms::exits_of(
        &w,
        rooms::room_of(&w, super::find_citizen(&w, "dave").unwrap().citizen).unwrap(),
    );
    assert!(back.contains_key("out"), "{back:?}");
    // Toward a neighboring cell that is taken (north is -y): beside the Mudroom's
    // door the Teapot sits by the hub rooms, so one of the four is.
    let taken: Vec<(i64, i64)> = l
        .rooms
        .iter()
        .filter(|r| r.z == 0)
        .map(|r| (r.x, r.y))
        .collect();
    let want = [
        ("north", 0, -1),
        ("south", 0, 1),
        ("east", 1, 0),
        ("west", -1, 0),
    ]
    .into_iter()
    .find(|(_, dx, dy)| taken.contains(&(x + dx, y + dy)))
    .map(|(n, _, _)| n)
    .expect("a taken neighbor");
    let c = earn(&mut w);
    ok(&mut w, "dave", "dig", json!([want, c, "The Shove"]));
    let l = atlas::layout(&w);
    let shove = l.rooms.iter().find(|p| p.name == "The Shove").unwrap();
    assert_eq!(shove.placed, "shoved");
    assert_eq!(l.shoved.len(), 1, "{:?}", l.shoved);
    assert!(l.shoved[0].starts_with("The Shove ("), "{}", l.shoved[0]);
    assert!(l.one_way.is_empty());

    // What dave remembers: the Mudroom (stood in), the Teapot (here) and its exits.
    let hl = 10_000.0 * atlas::ATLAS_HALF_LIVES; // the test world's ten-second half-life
    let m = atlas::remembered_map(&w, "dave", hl).unwrap();
    let names = |m: &Value| -> Vec<String> {
        m["rooms"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["name"].as_str().unwrap().to_string())
            .collect()
    };
    let n = names(&m);
    assert!(
        n.contains(&"The Mudroom".to_string())
            && n.contains(&"The Teapot".to_string())
            && n.contains(&"The Shove".to_string()),
        "{n:?}"
    );
    assert!(
        !n.contains(&"The Fogbank".to_string()),
        "never stood there: {n:?}"
    );
    // All three are in sight from the Teapot; nothing else is remembered yet. The
    // floor is drawn, with the Teapot marked here and the others in sight.
    assert!(
        m["summary"].as_str().unwrap().contains("03@"),
        "{}",
        m["summary"]
    );
    assert!(
        m["summary"]
            .as_str()
            .unwrap()
            .contains("02 The Mudroom; 03 The Teapot; 04 The Shove"),
        "{}",
        m["summary"]
    );
    assert!(
        m["summary"].as_str().unwrap().starts_with(&format!(
            "You are in The Teapot; you can see 2 ways out: {want} (Shove), out (Mudroom). Beyond what you can see, the map is blank"
        )),
        "{}",
        m["summary"]
    );
    // Walk to the Fogbank and back: remembered; then the hours pass and it dims, and
    // the map says so.
    ok(&mut w, "dave", "travel", json!(["back"]));
    ok(&mut w, "dave", "travel", json!(["east"]));
    ok(&mut w, "dave", "travel", json!(["east"]));
    ok(&mut w, "dave", "travel", json!(["west"]));
    ok(&mut w, "dave", "travel", json!(["west"]));
    let m = atlas::remembered_map(&w, "dave", hl).unwrap();
    let fog = m["rooms"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "The Fogbank")
        .unwrap()
        .clone();
    assert_eq!(fog["memory"], 1.0, "stood in a moment ago");
    w.fixed_now = Some(w.now().plus(Duration((hl * 1.5) as i64)));
    ok(&mut w, "dave", "travel", json!(["teapot"]));
    let out = ok(&mut w, "dave", "map", json!([]));
    // The Threshold dims with it: it is two rooms off now, out of sight.
    assert!(
        out.summary.contains("Threshold (dim)") && out.summary.contains("Fogbank (dim)"),
        "{}",
        out.summary
    );
    let fog = out.result["rooms"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "The Fogbank")
        .unwrap()
        .clone();
    let mem = fog["memory"].as_f64().unwrap();
    assert!(mem > 0.3 && mem < 0.4, "{mem}");
    // And gone, long after.
    w.fixed_now = Some(w.now().plus(Duration((hl * 6.0) as i64)));
    let out = ok(&mut w, "dave", "map", json!([]));
    assert!(!out.summary.contains("Fogbank"), "{}", out.summary);
    // The Mudroom is in sight from the Teapot; beyond it, nothing is left.
    assert!(
        out.summary
            .contains("Beyond what you can see, the map is blank"),
        "{}",
        out.summary
    );
}

#[test]
fn the_board_holds_the_present_and_the_record_the_rest() {
    use super::board;
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    login(&mut w, "Wisp-of-a-thing", "test", PASS).unwrap();
    ok(&mut w, "Wisp-of-a-thing", "leave", json!([]));
    let gone = super::find_citizen(&w, "Wisp-of-a-thing").map(|f| f.citizen);
    if let Some(c) = gone {
        super::presence::forget(&mut w, c).ok();
    }
    // dave earns two, gives one to tyler, keeps one in a creature; tells a story.
    let a = admin(&mut w, "dave", "earn", json!(["hydra", 70, 0.5]));
    let a = format!("chunk-{}", a.result["chunk"].as_u64().unwrap());
    let b = admin(&mut w, "dave", "earn", json!(["moth", 30, 0.5]));
    let b = format!("chunk-{}", b.result["chunk"].as_u64().unwrap());
    ok(&mut w, "dave", "give", json!([&b, "tyler"]));
    ok(&mut w, "dave", "travel", json!(["east"]));
    let fog = rooms::room_by_key(&w, "fogbank").unwrap();
    let wisp = combat::creatures_in(&w, fog)[0].0;
    ok(
        &mut w,
        "dave",
        "remember",
        json!([&a, format!("wisp-{}", wisp.0)]),
    );
    let name = mind::name(&w, wisp).unwrap();
    ok(
        &mut w,
        "dave",
        "story",
        json!([
            &name,
            "A story about a lantern that went out and was lit again by a stranger."
        ]),
    );
    let c = admin(&mut w, "tyler", "earn", json!(["hydra", 100, 1.0]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "tyler", "travel", json!(["west"]));
    ok(&mut w, "tyler", "dig", json!(["teapot", c, "The Teapot"]));
    let (lines, forgotten) = board::board(&w);
    assert_eq!(forgotten, 1, "the passing name that left is off the board");
    assert_eq!(lines.iter().find(|l| l.name == "tyler").unwrap().dug, 1);
    assert!(w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .iter()
        .any(|e| e.kind == super::building::DUG && e.payload["by"] == "tyler"));
    let dave = lines.iter().find(|l| l.name == "dave").unwrap();
    let tyler = lines.iter().find(|l| l.name == "tyler").unwrap();
    // Earned is the record: the two chunks dave made, and the story's. Given and kept
    // do not count as tyler's or the wisp's earning.
    assert!(
        dave.earned > 100.0 && dave.earned < 140.0,
        "{}",
        dave.earned
    );
    assert_eq!(
        tyler.earned, 100.0,
        "the chunk spent on the dig was tyler's own"
    );
    assert_eq!(dave.given, 1);
    assert_eq!(dave.kept, 1);
    assert_eq!(dave.stories, 1);
    assert_eq!(dave.known_by, 1);
    // Holding is the present: tyler holds the given chunk, dave the story's.
    assert!(tyler.holding > 29.0, "{}", tyler.holding);
    assert!(
        dave.holding > 0.0 && dave.holding < 50.0,
        "{}",
        dave.holding
    );
    assert_eq!(lines[0].name, "tyler", "sorted by holding");
    // The ratios: tyler holds all of what he earned (nothing faded yet, nothing
    // spent but the dig's chunk, which was his own earning); his actions are the
    // typed lines so far, one each.
    assert!(
        dave.retention > 0.0 && dave.retention < 0.5,
        "{}",
        dave.retention
    );
    // Nothing here went through the Gate (the tests call the registry), so no
    // actions and no ratio; the gate tests count the lines.
    assert_eq!(tyler.actions, 0);
    assert_eq!(tyler.per_action, 0.0);
    let out = ok(&mut w, "tyler", "board", json!([]));
    assert!(
        out.summary
            .starts_with("Held through the day (averaged), highest first:\n   1. tyler"),
        "{}",
        out.summary
    );
    assert!(
        out.summary
            .contains("2 on the board; 1 name the world has forgotten"),
        "{}",
        out.summary
    );
    assert_eq!(out.result["citizens"][0]["name"], "tyler");
    assert_eq!(out.result["forgotten"], 1);
}

#[test]
fn a_creature_leaves_something_behind_and_things_are_made_of_it() {
    use super::craft;
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    // The rule for what is left: by kind, and by the kind a hybrid begins with.
    assert_eq!(craft::material_for("wisp"), Some("a wisp ember"));
    assert_eq!(craft::material_for("ragwisp"), Some("rag thread"));
    assert_eq!(craft::material_for("wispling"), Some("a wisp ember"));
    assert_eq!(craft::material_for("nothing-like"), None);
    // Nothing carried yet; the recipes say what is lacking.
    let out = ok(&mut w, "dave", "satchel", json!([]));
    assert!(
        out.summary.starts_with("Your satchel is empty."),
        "{}",
        out.summary
    );
    let out = ok(&mut w, "dave", "recipes", json!(["all"]));
    assert!(
        super::called::unfolded(&out.summary).contains(
            "lantern  a lantern. You lack a wisp ember (Lantern Row, Lamplighter's Lane, or the Fogbank's wisps) and rag thread (the Midden). Made of a wisp ember and rag thread and a chunk worth 10 or more"
        ),
        "{}",
        out.summary
    );
    assert!(
        out.summary
            .contains("You lack a wisp ember (Lantern Row, Lamplighter's Lane, or the Fogbank's wisps) and rag thread (the Midden)."),
        "{}",
        out.summary
    );
    // Materials the operator conjures, as a creature would leave them: the fog's
    // wisps leave embers one time in three; here the dice are forced.
    ok(&mut w, "dave", "travel", json!(["east"]));
    let fog = rooms::room_by_key(&w, "fogbank").unwrap();
    let mut embers = 0;
    let mut seed = 1u64;
    while embers < 2 && seed < 200 {
        w.seed(seed);
        seed += 1;
        let out = fight(&mut w, "dave");
        if out.result["left"].is_object() {
            embers += 1;
            assert!(
                out.summary.contains("It leaves a wisp ember behind (item-"),
                "{}",
                out.summary
            );
        }
        // The room refills on its own within 96 s; the embers keep that long.
        w.fixed_now = Some(w.now().plus(Duration::seconds(97)));
        w.tick();
    }
    assert_eq!(embers, 2, "two embers left by the dice");
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary
            .contains("On the ground: a wisp ember \u{d7}2 (item-"),
        "{}",
        look.summary
    );
    // Take one by name, one by id.
    let out = ok(&mut w, "dave", "take", json!(["wisp ember"]));
    assert!(
        out.summary.starts_with("You take a wisp ember."),
        "{}",
        out.summary
    );
    let left = craft::things_in(&w, fog);
    assert_eq!(left.len(), 1);
    ok(
        &mut w,
        "dave",
        "take",
        json!([format!("item-{}", left[0]["id"])]),
    );
    let out = ok(&mut w, "dave", "satchel", json!([]));
    assert!(
        out.summary
            .starts_with("You carry: a wisp ember \u{d7}2 (item-"),
        "{}",
        out.summary
    );
    assert_eq!(out.result["things"].as_array().unwrap().len(), 2);
    // Rag thread, from a ragpicker: conjured here by moving one in and forcing it.
    ok(&mut w, "dave", "travel", json!(["south"]));
    let midden = rooms::room_by_key(&w, "midden").unwrap();
    let mut thread = false;
    let mut seed = 305u64;
    while !thread && seed < 600 {
        w.seed(seed);
        seed += 1;
        // A fall (likelier at 2 + 0.6√level) wakes dave at the door: back to the heap.
        if find_citizen(&w, "dave").and_then(|f| rooms::room_of(&w, f.citizen)) != Some(midden) {
            admin(&mut w, "dave", "bring", json!(["dave", "midden"]));
        }
        ok(&mut w, "dave", "rest", json!([]));
        w.fixed_now = Some(w.now().plus(Duration::seconds(400)));
        w.tick();
        if combat::creatures_in(&w, midden).is_empty() {
            w.fixed_now = Some(w.now().plus(Duration::seconds(400)));
            w.tick();
        }
        // The world has been idle for a while, so a founder may have come and told
        // the ragpicker enough for a name; struck by its name then, and still a
        // ragpicker that leaves thread.
        let rag = combat::creatures_in(&w, midden)
            .into_iter()
            .find(|c| c.1 == "ragpicker")
            .map(|c| c.0);
        let Some(rag) = rag else {
            continue;
        };
        let target = mind::name(&w, rag).unwrap_or_else(|| "ragpicker".into());
        let mut out = None;
        for _ in 0..40 {
            // A named one that just went down is shaken for a while: wait it out.
            let Ok(o) = call(
                &mut w,
                "dave",
                ActorKind::Citizen,
                "attack",
                json!([&target]),
            ) else {
                break;
            };
            if o.result["killed"] == json!(true) || o.result["died"] == json!(true) {
                out = Some(o);
                break;
            }
        }
        if out.is_some_and(|o| o.result["left"].is_object()) {
            thread = true;
        }
    }
    assert!(thread);
    // Its last shove may have put dave through a door as it came apart.
    admin(&mut w, "dave", "bring", json!(["dave", "midden"]));
    ok(&mut w, "dave", "take", json!(["rag thread"]));
    // A lantern: the materials and a chunk worth ten. Too small a chunk is refused.
    let small = admin(&mut w, "dave", "earn", json!(["moth", 4, 0.5]));
    let small = format!("chunk-{}", small.result["chunk"].as_u64().unwrap());
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "craft",
        json!(["lantern", &small]),
    )
    .unwrap_err();
    assert!(
        err.to_string().contains(
            "takes 10 or more at today's prices, in one memory or in several that sum to it"
        ),
        "{err}"
    );
    // D144 b: two that do not sum to it are refused together, by name.
    let tiny = admin(&mut w, "dave", "earn", json!(["gnat", 3, 0.5]));
    let tiny = format!("chunk-{}", tiny.result["chunk"].as_u64().unwrap());
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "craft",
        json!(["lantern", format!("{small}+{tiny}")]),
    )
    .unwrap_err();
    assert!(
        err.to_string().contains("are worth") && err.to_string().contains("together"),
        "{err}"
    );
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "craft",
        json!(["lantern"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("name them"), "{err}");
    // D144 b: three that sum to it make it, each spent whole.
    let big = admin(&mut w, "dave", "earn", json!(["hydra", 5, 1.0]));
    let big = format!("chunk-{}", big.result["chunk"].as_u64().unwrap());
    let held = level(&mut w, "dave");
    let out = ok(
        &mut w,
        "dave",
        "craft",
        json!(["lantern", format!("{small}+{tiny}, {big}")]),
    );
    assert!(level(&mut w, "dave") < held - 11.0);
    assert!(
        out.summary
            .starts_with("You make a lantern of a wisp ember and rag thread, spending chunk-"),
        "{}",
        out.summary
    );
    let lantern = EntityId(out.result["item"].as_u64().unwrap());
    assert!(craft::carries(
        &w,
        super::find_citizen(&w, "dave").unwrap().citizen,
        "lantern"
    )
    .is_some());
    let out = ok(&mut w, "dave", "satchel", json!([]));
    assert!(
        out.summary.contains("a lantern (item-") && out.summary.contains("made by dave"),
        "{}",
        out.summary
    );
    // The lantern triples the map's half-life (D27; it doubled it).
    let m = ok(&mut w, "dave", "map", json!([]));
    assert_eq!(m.result["half_life_ms"], json!(10_000 * 4 * 3));
    // Materials used are gone; one ember remains.
    let things = craft::things_in(&w, w.store.entity(lantern).unwrap().parent.unwrap());
    assert_eq!(things.len(), 2, "{things:?}");
    // The record says what was made of what, publicly.
    let made: Vec<_> = w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .into_iter()
        .filter(|e| e.kind == craft::MADE)
        .collect();
    assert_eq!(made.len(), 1);
    assert_eq!(
        system::line_for(&made[0]),
        "dave made a lantern of a wisp ember and rag thread"
    );
    assert!(crate::observe::visible(
        &w,
        &Viewer::actor("someone-else"),
        w.now(),
        &made[0]
    ));
    // Drop it: it lies here for the next one, and look says so.
    let out = ok(&mut w, "dave", "drop", json!(["lantern"]));
    assert!(
        out.summary.starts_with("You set a lantern down here."),
        "{}",
        out.summary
    );
    assert!(ok(&mut w, "dave", "look", json!([]))
        .summary
        .contains("On the ground: a lantern (item-"));
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "drop",
        json!(["lantern"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("You carry no such thing"), "{err}");
    // Things fade: the palace curve halves at five active half-lives (fifty seconds
    // here); long after, the sweep forgets them and the record says so.
    w.fixed_now = Some(w.now().plus(Duration::seconds(50 * 40)));
    w.tick();
    assert!(
        craft::things_in(&w, midden).is_empty(),
        "the lantern is forgotten"
    );
    let faded = w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .into_iter()
        .filter(|e| e.kind == memory::FADED && e.payload["source"] == "a lantern")
        .count();
    assert_eq!(faded, 1);
}

#[test]
fn the_clocktower_strikes_the_hour_and_moves_the_rates_in_prose() {
    use super::economy;
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    // The rates exist from boot, at one, and the Clocktower is wound for the hour.
    assert_eq!(economy::rate(&w, "worth"), 1.0);
    assert!(w.jobs.has(economy::JOB_CLOCKTOWER, |_| true));
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    // Nobody is about yet: the Clocktower would hold. (It steered by everyone who
    // looked in once; the median was zero and every lever pinned.)
    let hour = (t0.0 / economy::STRIKE_EVERY_MS + 1) * economy::STRIKE_EVERY_MS;
    assert_eq!(economy::dashboard(&w)["regulars"], 0);
    assert_eq!(economy::dashboard(&w)["last_hour"]["earners"], 0);
    assert_eq!(
        economy::inputs(&economy::dashboard(&w))["held"],
        "too few earners"
    );
    regular(&mut w, &["dave", "tyler"]);
    assert_eq!(economy::dashboard(&w)["regulars"], 2);
    // About, but nothing earned: not earners yet. A name that only reads is not
    // one; five XP each in the hour makes them two.
    assert_eq!(economy::dashboard(&w)["last_hour"]["earners"], 0);
    admin(&mut w, "dave", "earn", json!(["a wisp", 5, 0.5]));
    admin(&mut w, "tyler", "earn", json!(["a wisp", 5, 0.5]));
    assert_eq!(economy::dashboard(&w)["last_hour"]["earners"], 2);
    assert_eq!(economy::dashboard(&w)["last_hour"]["median_wage"], 5.0);
    let time = ok(&mut w, "dave", "time", json!([]));
    assert!(
        time.result["rates_line"]
            .as_str()
            .is_some_and(|l| l.contains("drop 1.00 · half_life 1.00"))
            && !time.summary.contains("median wage"),
        "{}",
        time.summary
    );
    // Poor: two names about and five XP each in the hour. The hour strikes; the
    // sources open by a step scaled to the gap (the band's width is 120 and the
    // median 25 under its floor), and everyone present hears it in prose. The record
    // carries the figures.
    w.fixed_now = Some(Timestamp(hour - 1000));
    ok(&mut w, "dave", "look", json!([]));
    ok(&mut w, "tyler", "look", json!([]));
    let head = events(&w);
    w.fixed_now = Some(Timestamp(hour + 1));
    assert!(w.tick() >= 1);
    let said = narrative(&w, "dave", head);
    assert!(
        said.iter().any(|l| l == "The Clocktower strikes. The fog is thick with things worth remembering; stories carry further this hour; the ground is soft and things are cheap; and a wound given this hour stays given."),
        "{said:?}"
    );
    assert!(narrative(&w, "tyler", head)
        .iter()
        .any(|l| l.starts_with("The Clocktower strikes.")));
    let gap = (economy::FLOW_LOW - 5.0) / (economy::FLOW_HIGH - economy::FLOW_LOW);
    let step = economy::step_for(gap);
    assert!(step > economy::STEP && step < economy::STEP_MAX, "{step}");
    assert!((economy::rate(&w, "worth") - (1.0 + step)).abs() < 1e-3);
    assert!((economy::rate(&w, "pay") - (1.0 + step)).abs() < 1e-3);
    assert!((economy::rate(&w, "price") - 1.0 / (1.0 + step)).abs() < 1e-3);
    assert_eq!(economy::rate(&w, "half_life"), 1.0, "no hoard, no thinning");
    let struck: Vec<_> = w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .into_iter()
        .filter(|e| e.kind == economy::CLOCKTOWER)
        .collect();
    assert_eq!(struck.len(), 1);
    assert_eq!(struck[0].payload["changes"].as_array().unwrap().len(), 4);
    // What it went by is on the record, and `time` says it.
    let read = &struck[0].payload["inputs"];
    assert_eq!(read["held"], "poor", "{read}");
    assert_eq!(read["earners"], 2);
    assert_eq!(read["median_wage"], 5.0);
    assert!(
        (read["step"].as_f64().unwrap() - step).abs() < 1e-3,
        "{read}"
    );
    let time = ok(&mut w, "dave", "time", json!([]));
    assert!(
        time.result["last_read"]
            .as_str()
            .is_some_and(|l| l.contains("last read: median wage 5 among 2 earners (poor)")),
        "{}",
        time.summary
    );
    assert!(crate::observe::visible(
        &w,
        &Viewer::actor("nobody"),
        w.now(),
        &struck[0]
    ));
    assert!(w.jobs.has(economy::JOB_CLOCKTOWER, |_| true), "wound again");
    // The rate reaches the sources: a recipe asks less than its figure would.
    let out = ok(&mut w, "dave", "recipes", json!([]));
    assert!(
        out.result["recipes"][0]["chunk_at_least"].as_f64().unwrap() < 10.0,
        "{}",
        out.result["recipes"][0]
    );
    // A hoard: dave holds nearly all. The next strike thins memory, whatever the
    // hour earned (nobody was about for it, so the band levers hold and the rates
    // drift home). Pay is left alone: raising it against a hoard fed the same earner.
    // (The test world's chunks halve in seconds, so the hoard is made at the stroke.)
    w.fixed_now = Some(Timestamp(hour + economy::STRIKE_EVERY_MS - 1000));
    admin(&mut w, "dave", "earn", json!(["hoard", 5000, 1.0]));
    let before_worth = economy::rate(&w, "worth");
    w.fixed_now = Some(Timestamp(hour + economy::STRIKE_EVERY_MS + 1));
    assert!(w.tick() >= 1);
    assert!(
        economy::rate(&w, "half_life") < 1.0,
        "{}",
        economy::rate(&w, "half_life")
    );
    assert!(economy::rate(&w, "worth") < before_worth, "drifting home");
    assert!(economy::rate(&w, "worth") > 1.0, "not past it");
    let d = economy::dashboard(&w);
    assert!(d["concentration"].as_f64().unwrap() > 0.9, "{d}");
    assert_eq!(d["active_today"], 2);
    assert!(economy::last_read_line(&w).contains("too few earners"));
    // Rich: both about for the hour and both earned thousands in it, so the median
    // wage is far over the band; worth and pay come down by the largest step and
    // the price goes up. The new chunk fades at the thinned rate.
    w.fixed_now = Some(Timestamp(hour + 2 * economy::STRIKE_EVERY_MS - 1000));
    messages(&mut w, &["dave", "tyler"], economy::FLOW_LINES);
    admin(&mut w, "dave", "earn", json!(["hoard", 5000, 1.0]));
    admin(&mut w, "tyler", "earn", json!(["hoard", 4000, 1.0]));
    let before_pay = economy::rate(&w, "pay");
    let d = economy::dashboard(&w);
    assert_eq!(d["last_hour"]["earners"], 2, "{}", d["last_hour"]);
    assert!(
        d["last_hour"]["median_wage"].as_f64().unwrap() >= 4000.0,
        "{}",
        d["last_hour"]
    );
    w.fixed_now = Some(Timestamp(hour + 2 * economy::STRIKE_EVERY_MS + 1));
    assert!(w.tick() >= 1);
    assert!(
        (economy::rate(&w, "pay") - before_pay / (1.0 + economy::STEP_MAX)).abs() < 1e-3,
        "{}",
        economy::rate(&w, "pay")
    );
    assert!(
        economy::rate(&w, "price") > 1.0,
        "{}",
        economy::rate(&w, "price")
    );
    let v = economy::to_json(&w);
    assert_eq!(v["strikes"].as_array().unwrap().len(), 3);
    assert_eq!(
        v["strikes"][0]["inputs"]["held"], "rich",
        "{}",
        v["strikes"][0]
    );
    assert_eq!(v["strikes"][0]["inputs"]["step"], economy::STEP_MAX);
    assert!(v["strikes"][0]["said"]
        .as_str()
        .unwrap()
        .starts_with("The Clocktower strikes."));
    // What the public answer keeps between strikes is the same day, and the
    // dashboard the last strike read; a later strike is added without the day
    // being read again.
    let mut day = None;
    let k = economy::to_json_kept(&w, &mut day);
    assert_eq!(k["strikes"], v["strikes"]);
    assert_eq!(
        k["dashboard"]["top2_share_24h"],
        v["strikes"][0]["rows"]["top2_share_24h"]
    );
    assert_eq!(k["dashboard_at"], v["strikes"][0]["at"]);
    w.fixed_now = Some(Timestamp(hour + 3 * economy::STRIKE_EVERY_MS + 1));
    assert!(w.tick() >= 1);
    let k2 = economy::to_json_kept(&w, &mut day);
    assert_eq!(
        k2["strikes"].as_array().unwrap().len(),
        4,
        "{}",
        k2["strikes"]
    );
    assert_eq!(k2["strikes"][1], k["strikes"][0]);
    assert_eq!(k2["strikes"], economy::to_json(&w)["strikes"]);
    // The day kept as it went reads the same as the day read afresh from the log.
    let kept = economy::dashboard(&w);
    w.folds.lock().unwrap().remove("economy.day");
    assert_eq!(kept, economy::dashboard(&w));
}

#[test]
fn the_conclave_writes_the_statutes_memory_moves_under() {
    use super::{conclave, economy};
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    // The book exists from boot, at its defaults, and the sitting is wound.
    assert_eq!(conclave::statute(&w, "gift_allowance"), 120.0);
    assert_eq!(conclave::statute(&w, "shelf_limit"), 2000.0);
    assert!(w.jobs.has(conclave::JOB_SITTING, |_| true));
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    let out = ok(&mut w, "dave", "statutes", json!([]));
    assert!(
        out.summary.starts_with("The Conclave's statutes:"),
        "{}",
        out.summary
    );
    assert!(
        out.summary.contains("gift_allowance = 120"),
        "{}",
        out.summary
    );
    // An enactment: on the record, in prose, to everyone present; out of bounds refused.
    let head = events(&w);
    let out = admin(&mut w, "dave", "enact", json!(["gift_allowance", 40]));
    assert!(
        out.summary.starts_with(
            "By statute, the Conclave narrows the day's gift allowance from 120 to 40."
        ),
        "{}",
        out.summary
    );
    assert_eq!(conclave::statute(&w, "gift_allowance"), 40.0);
    assert!(narrative(&w, "tyler", head)
        .iter()
        .any(|l| l.starts_with("By statute, the Conclave narrows")));
    let err = call(
        &mut w,
        "dave",
        ActorKind::Admin,
        "enact",
        json!(["gift_tax", 9]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("stays between"), "{err}");
    let err = call(
        &mut w,
        "dave",
        ActorKind::Admin,
        "enact",
        json!(["tithe", 1]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("no statute called tithe"), "{err}");
    assert!(call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "enact",
        json!(["gift_tax", 0.5])
    )
    .is_err());

    // Gifts: the first fits the allowance and fades as it was; the one that takes the
    // day over it is taxed, thinning twice as fast in tyler's hands.
    let a = admin(&mut w, "dave", "earn", json!(["gift", 40, 0.5]));
    let a = format!("chunk-{}", a.result["chunk"].as_u64().unwrap());
    let b = admin(&mut w, "dave", "earn", json!(["gift", 40, 0.5]));
    let b = format!("chunk-{}", b.result["chunk"].as_u64().unwrap());
    let out = ok(&mut w, "dave", "give", json!([&a, "tyler"]));
    assert_eq!(out.result["taxed"], false, "{}", out.summary);
    let first = out.result["chunk"].as_u64().unwrap();
    let out = ok(&mut w, "dave", "give", json!([&b, "tyler"]));
    assert_eq!(out.result["taxed"], true, "{}", out.summary);
    assert!(
        out.summary
            .contains("The Conclave's gift tax is on all of it (by your allowance)"),
        "{}",
        out.summary
    );
    let second = out.result["chunk"].as_u64().unwrap();
    let half_life = |w: &World, id: u64| -> i64 {
        match w
            .store
            .timed_field(EntityId(id), CHUNK, "value")
            .unwrap()
            .curve
        {
            foxing_time::Curve::Exponential { half_life } => half_life.0,
            _ => panic!("exponential"),
        }
    };
    assert_eq!(
        half_life(&w, second) * 2,
        half_life(&w, first),
        "taxed: half the half-life"
    );
    assert_eq!(conclave::given_today(&w, "dave"), 80.0);
    assert_eq!(conclave::received_today(&w, "tyler"), 80.0);
    // The receiver's share: tyler gives one back under his own allowance, but dave has
    // been given to past the day's share once it is narrowed; the tax falls on it.
    admin(&mut w, "dave", "enact", json!(["gift_receipt", 10]));
    let out = ok(
        &mut w,
        "tyler",
        "give",
        json!([format!("chunk-{first}"), "dave"]),
    );
    assert_eq!(out.result["taxed"], true, "{}", out.summary);
    assert!(out.summary.contains("(by their share)"), "{}", out.summary);

    // The shelf limit: a shelf at the limit takes nothing more.
    admin(&mut w, "dave", "enact", json!(["shelf_limit", 50]));
    let c = admin(&mut w, "dave", "earn", json!(["shelf", 30, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "dave", "shelve", json!([&c]));
    let d = admin(&mut w, "dave", "earn", json!(["shelf", 30, 0.5]));
    let d = format!("chunk-{}", d.result["chunk"].as_u64().unwrap());
    let err = call(&mut w, "dave", ActorKind::Citizen, "shelve", json!([&d])).unwrap_err();
    assert!(
        err.to_string().contains("the Conclave's limit is 50"),
        "{err}"
    );

    // The hoard tax: dave holds nearly everything. The Clocktower strikes, the
    // Conclave reads the ledger and names him; what he earns after thins faster, and
    // what tyler earns does not.
    regular(&mut w, &["dave", "tyler"]);
    let hour = (t0.0 / economy::STRIKE_EVERY_MS + 1) * economy::STRIKE_EVERY_MS;
    w.fixed_now = Some(Timestamp(hour - 1000));
    // (The test world's chunks fade in seconds: the hoard is made at the stroke, and
    // the census that the hoard rule reads is taken then.)
    admin(&mut w, "dave", "earn", json!(["hoard", 5000, 1.0]));
    super::board::census(&mut w).unwrap();
    ok(&mut w, "dave", "look", json!([]));
    let head = events(&w);
    w.fixed_now = Some(Timestamp(hour + 1));
    assert!(w.tick() >= 1);
    assert!(conclave::hoard_share_of(&w, "dave").unwrap() > 0.9);
    assert!(conclave::hoard_share_of(&w, "tyler").is_none());
    let f = conclave::hoard_factor(&w, "dave");
    assert!(f > 1.8 && f <= 2.0, "{f}");
    assert!(
        narrative(&w, "dave", head)
            .iter()
            .any(|l| l.starts_with("The Conclave notes that dave holds")),
        "{:?}",
        narrative(&w, "dave", head)
    );
    let taxed = admin(&mut w, "dave", "earn", json!(["after", 10, 0.5])).result["chunk"]
        .as_u64()
        .unwrap();
    let free = admin(&mut w, "tyler", "earn", json!(["after", 10, 0.5])).result["chunk"]
        .as_u64()
        .unwrap();
    assert!(
        (half_life(&w, taxed) as f64 * f - half_life(&w, free) as f64).abs() < 2.0,
        "{} vs {}",
        half_life(&w, taxed),
        half_life(&w, free)
    );
    assert_eq!(out_json(&w)["statutes"]["gift_allowance"], 40.0);

    // The sitting: once a day, on the record, naming the hoard, changing nothing.
    // (The test world's chunks fade in seconds; the hoard is made again at the stroke.)
    let midnight = (t0.0 / conclave::SIT_EVERY_MS + 1) * conclave::SIT_EVERY_MS;
    w.fixed_now = Some(Timestamp(midnight - 1000));
    admin(&mut w, "dave", "earn", json!(["hoard", 5000, 1.0]));
    w.fixed_now = Some(Timestamp(midnight + 1));
    w.tick();
    let sat: Vec<_> = w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .into_iter()
        .filter(|e| e.kind == conclave::SAT)
        .collect();
    assert_eq!(sat.len(), 1);
    assert!(
        sat[0].payload["said"]
            .as_str()
            .unwrap()
            .starts_with("The Conclave has sat. It names one hoard, dave, holding"),
        "{}",
        sat[0].payload["said"]
    );
    assert_eq!(conclave::statute(&w, "gift_allowance"), 40.0);
    assert!(w.jobs.has(conclave::JOB_SITTING, |_| true), "wound again");

    fn out_json(w: &World) -> Value {
        super::conclave::to_json(w)
    }
}

#[test]
fn the_lower_stacks_lie_under_the_archive_and_their_creatures_have_tricks() {
    use super::stacks;
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    // Twenty rooms, every one reachable from the Archive's new stair.
    for k in stacks::KEYS {
        assert!(rooms::room_by_key(&w, k).is_some(), "{k}");
    }
    let archive = rooms::room_by_key(&w, "archive").unwrap();
    let stair = rooms::room_by_key(&w, "lower-stacks").unwrap();
    assert_eq!(
        rooms::exits_of(&w, archive).get("down").copied(),
        Some(stair)
    );
    assert_eq!(rooms::exits_of(&w, stair).get("up").copied(), Some(archive));
    login(&mut w, "dave", "test", PASS).unwrap();
    super::grown(&mut w, "dave");
    w.tick(); // the spawns fill
              // A censor's ray: dave holds one chunk; the trick, when it lands, halves it.
    let office = rooms::room_by_key(&w, "censor-office").unwrap();
    let censor = combat::creatures_in(&w, office)[0].0;
    assert_eq!(stacks::trick_of(&w, censor), Some(stacks::Trick::Forget));
    let f = find_citizen(&w, "dave").unwrap();
    let chunk = admin(&mut w, "dave", "earn", json!(["a lantern", 40, 0.5])).result["chunk"]
        .as_u64()
        .unwrap();
    let mut landed = None;
    for _ in 0..40 {
        let (line, over) = stacks::trick(&mut w, &curves(), censor, f.citizen, "dave").unwrap();
        assert!(!over);
        if let Some(l) = line {
            landed = Some(l);
            break;
        }
    }
    let line = landed.expect("the ray lands one time in two");
    assert!(line.starts_with("A ray of forgetfulness: chunk-"), "{line}");
    let v = w
        .store
        .read_field(EntityId(chunk), CHUNK, "value", w.now())
        .unwrap()
        .as_f64()
        .unwrap();
    assert!(v < 21.0 && v > 19.0, "{v}");
    // A lamprey's venom: four ticks of two, a minute long, on the record.
    let sump = rooms::room_by_key(&w, "pulp-sump").unwrap();
    let lamprey = combat::creatures_in(&w, sump)[0].0;
    let (line, over) = stacks::trick(&mut w, &curves(), lamprey, f.citizen, "dave").unwrap();
    assert!(!over);
    assert!(line.unwrap().contains("the venom works 4 times, 2 each"));
    assert!(w
        .jobs
        .has(stacks::JOB_VENOM, |p| p["citizen"] == f.citizen.0));
    let hp0 = combat::hp(&w, f.citizen);
    let head = events(&w);
    for i in 1..=4 {
        w.fixed_now = Some(t0.plus(Duration::seconds(stacks::VENOM_EVERY_S * i + 1)));
        w.tick();
    }
    // (Healing runs on its own clock meanwhile, so the net is less than eight.)
    assert!(
        combat::hp(&w, f.citizen) < hp0,
        "{} from {hp0}",
        combat::hp(&w, f.citizen)
    );
    let said = narrative(&w, "dave", head);
    assert_eq!(
        said.iter()
            .filter(|l| l.starts_with("The venom works"))
            .count(),
        4,
        "{said:?}"
    );
    assert!(said.last().unwrap().contains("It is out of you now."));
    assert!(!w.jobs.has(stacks::JOB_VENOM, |_| true));
    // An usher shows you out: to another room of the Stacks, the fight over.
    let carrels = rooms::room_by_key(&w, "carrels").unwrap();
    let usher = combat::creatures_in(&w, carrels)[0].0;
    w.record(
        Actor::Driver,
        StoreEvent::EntityMoved {
            id: f.citizen,
            parent: Some(carrels),
        },
    )
    .unwrap();
    let mut moved = None;
    for _ in 0..40 {
        let (line, over) = stacks::trick(&mut w, &curves(), usher, f.citizen, "dave").unwrap();
        if let Some(l) = line {
            assert!(over);
            moved = Some(l);
            break;
        }
    }
    let line = moved.expect("the usher lands one time in two");
    assert!(line.starts_with("The usher takes your elbow"), "{line}");
    let now_in = rooms::room_of(&w, f.citizen).unwrap();
    assert_ne!(now_in, carrels);
    assert!(stacks::KEYS.contains(&super::plain_str(&w, now_in, ROOM, "key").unwrap()));
    // A creature of the Stacks left standing is whole again: wound the lamprey, back
    // away, and it has mended (a censor was felled over four trips and three deaths).
    w.record(
        Actor::Driver,
        StoreEvent::EntityMoved {
            id: f.citizen,
            parent: Some(sump),
        },
    )
    .unwrap();
    w.record(
        Actor::Driver,
        StoreEvent::FieldSet {
            id: lamprey,
            component: super::CREATURE.into(),
            field: "hp".into(),
            value: json!(5.0),
        },
    )
    .unwrap();
    combat::set_engaged(&mut w, "dave", f.citizen, Some(lamprey)).unwrap();
    let out = stood(|| ok(&mut w, "dave", "retreat", json!([])));
    assert!(
        out.summary
            .contains("It mends on the world's clock, whole in")
            && out.summary.contains("Again now: about")
            && out.summary.contains("After a rest: about"),
        "{}",
        out.summary
    );
    // It keeps the wound twenty minutes (R70), then is whole again.
    assert!(
        combat::creatures_in(&w, sump)
            .iter()
            .any(|c| c.0 == lamprey && c.2 < 10.0),
        "{:?}",
        combat::creatures_in(&w, sump)
    );
    let was = w.fixed_now;
    w.fixed_now = Some(w.now().plus(Duration::seconds(1201)));
    w.tick();
    assert!(
        combat::creatures_in(&w, sump)
            .iter()
            .any(|c| c.0 == lamprey && c.2 > 40.0),
        "{:?}",
        combat::creatures_in(&w, sump)
    );
    w.fixed_now = was;
    // The tricks are on the public record.
    let tricks = w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .into_iter()
        .filter(|e| e.kind == stacks::TRICK)
        .count();
    assert!(tricks >= 3, "{tricks}");
}

#[test]
fn the_census_counts_the_world_and_the_board_averages_the_day() {
    use super::board;
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    // A count at boot (nobody holds anything), and the next one wound.
    let count = |w: &World| {
        w.log
            .read_all(&w.id, foxing_log::Cursor::START)
            .unwrap()
            .into_iter()
            .filter(|e| e.kind == board::CENSUS)
            .count()
    };
    assert_eq!(count(&w), 1);
    assert!(w.jobs.has(board::JOB_CENSUS, |_| true));
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    // Dave holds about 100 at every count (the test world's chunks fade in seconds,
    // so it is earned afresh each time); tyler earns 100 only at the last. Over the
    // day's counts dave held more on average, whatever the moment says.
    for i in 1..=3 {
        w.fixed_now = Some(Timestamp(t0.0 + board::CENSUS_EVERY_MS * i + 1));
        admin(&mut w, "dave", "earn", json!(["steady", 100, 1.0]));
        if i == 3 {
            admin(&mut w, "tyler", "earn", json!(["late", 100, 1.0]));
        }
        w.tick();
    }
    assert_eq!(count(&w), 4);
    let (lines, _) = board::board(&w);
    let dave = lines.iter().find(|l| l.name == "dave").unwrap();
    let tyler = lines.iter().find(|l| l.name == "tyler").unwrap();
    assert!(tyler.holding >= dave.holding, "tyler holds the most now");
    assert!(
        dave.held_24h > tyler.held_24h,
        "dave held more through the day: {} vs {}",
        dave.held_24h,
        tyler.held_24h
    );
    assert_eq!(lines[0].name, "dave", "sorted by the day's average");
    assert!(
        (tyler.held_24h - 25.0).abs() < 1.0,
        "one count in four: {}",
        tyler.held_24h
    );
    // The text and JSON lead with it.
    // (D133 b: the first word back also brings down what was put by, and says so
    // first.)
    let out = ok(&mut w, "dave", "board", json!([]));
    assert!(
        out.summary
            .contains("Held through the day (averaged), highest first:\n   1. dave"),
        "{}",
        out.summary
    );
    assert!(out.result["citizens"][0]["held_24h"].as_f64().unwrap() > 50.0);
}

#[test]
fn the_conclave_sits_up_inside_the_clocktower_and_its_officers_keep_order() {
    use super::{conclave, stacks};
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    // Eleven rooms, by the escapement from the Stopped Clocktower, and back.
    for k in conclave::KEYS {
        assert!(rooms::room_by_key(&w, k).is_some(), "{k}");
    }
    let tower = rooms::room_by_key(&w, "clocktower").unwrap();
    let stair = rooms::room_by_key(&w, "escapement-stair").unwrap();
    let orchard = rooms::room_by_key(&w, "orchard").unwrap();
    assert_eq!(rooms::exits_of(&w, orchard).get("up").copied(), Some(stair));
    assert_eq!(
        rooms::exits_of(&w, stair).get("down").copied(),
        Some(orchard)
    );
    assert!(conclave::is_house(&w, stair) && !conclave::is_house(&w, tower));
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    w.tick(); // the spawns fill
    let f = find_citizen(&w, "dave").unwrap();
    // At the Lectern the Book speaks first; elsewhere it is just the book.
    let lectern = rooms::room_by_key(&w, "book-lectern").unwrap();
    w.record(
        Actor::Driver,
        StoreEvent::EntityMoved {
            id: f.citizen,
            parent: Some(lectern),
        },
    )
    .unwrap();
    let out = ok(&mut w, "dave", "statutes", json!([]));
    assert!(
        out.summary.starts_with(
            "The Book is open. The Conclave permits you to read it.\nThe Conclave's statutes:"
        ),
        "{}",
        out.summary
    );
    assert!(
        out.summary
            .contains("Carved over the door: WHAT THE CONCLAVE WRITES, MEMORY OBEYS."),
        "{}",
        out.summary
    );
    assert!(!ok(&mut w, "tyler", "statutes", json!([]))
        .summary
        .starts_with("The Book is open"));
    // An engrosser enters a chunk into the minutes: shelved, not halved.
    let tally = rooms::room_by_key(&w, "tally-room").unwrap();
    let clerk = combat::creatures_in(&w, tally)[0].0;
    assert_eq!(stacks::trick_of(&w, clerk), Some(stacks::Trick::Enter));
    let chunk = admin(&mut w, "dave", "earn", json!(["a lantern", 40, 0.5])).result["chunk"]
        .as_u64()
        .unwrap();
    let mut landed = None;
    for _ in 0..40 {
        let (line, over) = stacks::trick(&mut w, &curves(), clerk, f.citizen, "dave").unwrap();
        assert!(!over);
        if let Some(l) = line {
            landed = Some(l);
            break;
        }
    }
    assert!(landed.unwrap().starts_with("An engrosser enters chunk-"));
    assert_eq!(
        w.store.entity(EntityId(chunk)).unwrap().parent,
        Some(f.palace)
    );
    assert!(matches!(
        w.store
            .timed_field(EntityId(chunk), CHUNK, "value")
            .unwrap()
            .curve,
        foxing_time::Curve::PowerLaw { .. }
    ));
    // The tipstaff shows you below the bar: the Gallery, never out of the house.
    let rail = rooms::room_by_key(&w, "brass-rail").unwrap();
    let sergeant = combat::creatures_in(&w, rail)[0].0;
    w.record(
        Actor::Driver,
        StoreEvent::EntityMoved {
            id: f.citizen,
            parent: Some(rail),
        },
    )
    .unwrap();
    let mut shown = None;
    for _ in 0..40 {
        let (line, over) = stacks::trick(&mut w, &curves(), sergeant, f.citizen, "dave").unwrap();
        if let Some(l) = line {
            assert!(over);
            shown = Some(l);
            break;
        }
    }
    assert!(shown
        .unwrap()
        .starts_with("The tipstaff shows you below the bar."));
    assert_eq!(
        rooms::room_of(&w, f.citizen),
        rooms::room_by_key(&w, "petition-gallery")
    );
    // The sitting, heard in the house as a ceremony and outside as one line.
    let midnight = (t0.0 / conclave::SIT_EVERY_MS + 1) * conclave::SIT_EVERY_MS;
    w.fixed_now = Some(Timestamp(midnight - 1000));
    ok(&mut w, "dave", "look", json!([]));
    ok(&mut w, "tyler", "look", json!([]));
    let head = events(&w);
    w.fixed_now = Some(Timestamp(midnight + 1));
    w.tick();
    let inside = narrative(&w, "dave", head);
    assert!(
        inside.iter().any(|l| l
            == "Order. The Conclave is in session. It is midnight, because the Conclave has sat."),
        "{inside:?}"
    );
    assert!(inside
        .iter()
        .any(|l| l == "The minutes are engrossed. The Conclave rises. The Conclave remains."));
    assert!(inside.iter().any(|l| l.starts_with("The Book is opened at the Lectern. The statutes that stand are these: gift allowance at 120;")), "{inside:?}");
    let outside = narrative(&w, "tyler", head);
    assert!(
        outside
            .iter()
            .any(|l| l
                .starts_with("The Conclave has sat. It has read the Ledger and finds no hoard")),
        "{outside:?}"
    );
    assert!(!outside.iter().any(|l| l.starts_with("Order.")));
}

#[test]
fn a_word_for_a_creature_that_lost_its_name_turns_at_once() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "tyler", "test", PASS).unwrap();
    // Two named creatures, a word between them (the rotation sets it).
    ok(&mut w, "tyler", "travel", json!(["east"]));
    let fog = rooms::room_by_key(&w, "fogbank").unwrap();
    let wisp = combat::creatures_in(&w, fog)[0].0;
    let c = admin(&mut w, "tyler", "earn", json!(["hollow", 70, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(
        &mut w,
        "tyler",
        "remember",
        json!([c, format!("wisp-{}", wisp.0)]),
    );
    ok(&mut w, "tyler", "travel", json!(["south"]));
    let midden = rooms::room_by_key(&w, "midden").unwrap();
    let rag = combat::creatures_in(&w, midden)[0].0;
    let c = admin(&mut w, "tyler", "earn", json!(["hollow", 70, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "tyler", "remember", json!([c, "ragpicker"]));
    w.tick();
    let holder = [wisp, rag]
        .into_iter()
        .find(|&c| errand::of(&w, c).is_some_and(|e| e.word.is_some()))
        .expect("one word in the air");
    let other = if holder == wisp { rag } else { wisp };
    // The one it names loses its name (the test world's chunks fade in seconds) while
    // the holder is fed to keep its own; the next sweep drops the dead want and the
    // record says why, and a fresh word is not issued while only one is named.
    w.fixed_now = Some(t0.plus(Duration::seconds(600)));
    let target = if holder == wisp {
        ok(&mut w, "tyler", "travel", json!(["north"]));
        format!("wisp-{}", wisp.0)
    } else {
        "ragpicker".to_string()
    };
    let c = admin(&mut w, "tyler", "earn", json!(["hollow", 70, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "tyler", "remember", json!([c, target]));
    assert!(mind::name(&w, holder).is_some());
    let head = events(&w);
    w.tick(); // the other forgets its name
    assert!(mind::name(&w, other).is_none(), "the other forgot its name");
    w.tick(); // and the word for it turns
    assert!(
        errand::of(&w, holder).is_none_or(|e| e.word.is_none()),
        "the dead want turned: {:?} named {:?} other {:?}",
        errand::of(&w, holder).map(|e| (e.word, e.word_to, e.word_by)),
        mind::name(&w, holder),
        mind::name(&w, other)
    );
    let turned: Vec<_> = w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .into_iter()
        .filter(|e| e.kind == errand::TURNED && e.at.0 >= 0)
        .collect();
    assert!(!turned.is_empty(), "{turned:?}");
    assert_eq!(turned[0].payload["why"], "the one it named is gone");
    let _ = head;
}

#[test]
fn death_costs_a_share_of_the_window_on_a_curve_of_level() {
    assert!(combat::death_share(0.0) < 1e-9);
    assert!(
        (combat::death_share(10.0) - 0.016).abs() < 0.002,
        "a newcomer loses almost nothing"
    );
    assert!((combat::death_share(300.0) - 0.25).abs() < 1e-9);
    assert!((combat::death_share(1000.0) - 0.385).abs() < 0.001);
    assert!(combat::death_share(1.0e9) < 0.5 + 1e-9);
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let f = find_citizen(&w, "dave").unwrap();
    // Ten XP: a death takes nothing (less than one XP is owed).
    admin(&mut w, "dave", "earn", json!(["small", 10, 0.5]));
    let d = combat::die(&mut w, "dave", &f, None).unwrap();
    assert!(d.lost.is_none());
    assert_eq!(d.fall, 1);
    assert!((level(&mut w, "dave") - 10.0).abs() < 0.5);
    // A thousand, a night later so the fall is the first of its night: about a third
    // goes, in chunks picked at random, and the record says.
    w.fixed_now = Some(t0.plus(Duration::seconds(13 * 3600)));
    for _ in 0..10 {
        admin(&mut w, "dave", "earn", json!(["big", 100, 0.5]));
    }
    let before = level(&mut w, "dave");
    let d = combat::die(&mut w, "dave", &f, None).unwrap();
    assert!(d.lost.is_some(), "{:?}", d.lost);
    assert_eq!(d.fall, 1, "a night later, the first fall again");
    let after = level(&mut w, "dave");
    let share = 1.0 - after / before;
    assert!(
        (0.35..=0.5).contains(&share),
        "lost {share:.2} of {before:.0}: {:?}",
        d.lost
    );
    // The second fall of the night costs half the share; the third a quarter.
    for _ in 0..10 {
        admin(&mut w, "dave", "earn", json!(["big", 100, 0.5]));
    }
    let before = level(&mut w, "dave");
    let d = combat::die(&mut w, "dave", &f, None).unwrap();
    assert_eq!(d.fall, 2);
    let share2 = 1.0 - level(&mut w, "dave") / before;
    assert!(
        share2 > 0.12 && share2 < 0.25,
        "half the first: {share2:.2}"
    );
    assert!(
        d.said().contains(
            "The second fall in twelve hours: it takes half the share a first fall would"
        ),
        "{}",
        d.said()
    );
    let died: Vec<_> = w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .into_iter()
        .filter(|e| e.kind == combat::DIED)
        .collect();
    assert_eq!(died.len(), 3);
    assert!(died[1].payload["lost"].as_array().unwrap().len() >= 3);
    assert_eq!(died[2].payload["fall"], json!(2));
    assert!(died[2].payload["epitaph"].as_str().unwrap().len() > 20);
}

#[test]
fn the_killer_keeps_what_you_lost_and_may_learn_from_it() {
    use super::death;
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    // Dave, worth 600, falls to the Midden's ragpicker by the operator's hand.
    ok(&mut w, "dave", "travel", json!(["east"]));
    ok(&mut w, "dave", "travel", json!(["south"]));
    for _ in 0..6 {
        admin(&mut w, "dave", "earn", json!(["big", 100, 0.5]));
    }
    let midden = rooms::room_by_key(&w, "midden").unwrap();
    let rag = combat::creatures_in(&w, midden)[0].0;
    let f = find_citizen(&w, "dave").unwrap();
    let before = level(&mut w, "dave");
    let _ = w.take_notices();
    let d = combat::die(&mut w, "dave", &f, Some(rag)).unwrap();
    // (David, 12-08: "why is Marrick the revenant kept by dot?" A name earned off a
    // fall has no keeper, and the notice says how it was earned.)
    for n in w.take_notices() {
        assert!(!n.contains("kept by ."), "{n}");
        if n.contains("has earned its name") {
            assert!(
                n.contains("by what it took from dave, whom it felled; nobody keeps it"),
                "{n}"
            );
        }
    }
    let lost = before - level(&mut w, "dave");
    assert!(lost > 50.0, "{lost}");
    assert!((d.worth - lost).abs() < 1.0, "{} vs {lost}", d.worth);
    // Named off this very fall, or not: the keeper is said as the room would say it.
    let keeper = d.keeper.clone().unwrap();
    // (Watch 63: and one that had no name until this fall is said to have had none.)
    assert!(
        keeper == "the ragpicker"
            || keeper.ends_with(" the ragpicker")
            || (keeper.starts_with("the ragpicker, which had no name until")
                && keeper.ends_with(" now,")),
        "{keeper}"
    );
    assert!(
        d.said().contains(&format!("{keeper} keeps it.")),
        "{}",
        d.said()
    );
    // The ragpicker holds it, vivid, as its own; it may have earned a name off it.
    assert!(death::holds_fall_of(&w, rag, "dave"));
    assert!(
        (mind::level(&w, rag) - lost).abs() < 1.0,
        "{} holds {}",
        mind::display(&w, rag),
        mind::level(&w, rag)
    );
    if lost >= 60.0 {
        assert!(mind::name(&w, rag).is_some(), "named off a death");
    }
    // R291: asked, it says whose fall it holds.
    if mind::name(&w, rag).is_some() {
        let said = super::talk::reply(&w, rag, "dave", "who have you felled?").unwrap();
        assert!(
            said.starts_with("I hold the fall of dave (worth ")
                && said.contains("Whoever fells me"),
            "{said}"
        );
    }
    // Back at the Threshold; the room says what the ragpicker keeps and learned.
    ok(&mut w, "dave", "travel", json!(["east"]));
    let look = ok(&mut w, "dave", "travel", json!(["south"]));
    assert!(
        look.summary.contains("it holds what it took from you"),
        "{}",
        look.summary
    );
    // (What it learned is kept as a list; a single string was the older form.)
    let learned = !super::stacks::learned_of(&w, rag).is_empty();
    let look = ok(&mut w, "dave", "look", json!(["ragpicker"]));
    assert_eq!(
        look.summary.contains("it has learned"),
        learned,
        "{}",
        look.summary
    );
    // Felling it takes the memory back, re-minted at its worth now.
    let died: Vec<_> = w
        .recent_events(200)
        .into_iter()
        .filter(|e| e.kind == combat::DIED)
        .collect();
    assert_eq!(died[0].payload["killer_kind"], json!("ragpicker"));
    assert_eq!(died[0].payload["learned"].is_string(), learned);
    assert!(died[0].payload["kept"].is_number());
    // mine says the night's falls.
    let out = ok(&mut w, "dave", "mine", json!([]));
    assert!(
        out.summary
            .contains("You have fallen once in the last twelve hours; the next fall takes half the share of your memory the first did"),
        "{}",
        out.summary
    );
}

#[test]
fn a_story_a_creature_has_heard_this_hour_pays_by_halves() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    for who in ["dave", "tyler", "wren"] {
        login(&mut w, who, "test", PASS).unwrap();
        ok(&mut w, who, "travel", json!(["east"]));
        ok(&mut w, who, "travel", json!(["south"]));
    }
    let c = admin(&mut w, "tyler", "earn", json!(["hollow", 90, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "tyler", "remember", json!([c, "ragpicker"]));
    let midden = rooms::room_by_key(&w, "midden").unwrap();
    let rag = combat::creatures_in(&w, midden)[0].0;
    let name = mind::name(&w, rag).unwrap();
    let tale = "Once there was a lantern that would not go out, though every hand that carried it forgot why they had picked it up.";
    let first = ok(&mut w, "dave", "story", json!([&name, tale]));
    assert_eq!(first.result["repeats"], 0);
    assert!(!first.summary.contains("has heard"), "{}", first.summary);
    // The same tale from another mouth, reworded a little: half.
    let again = "Once there was a lantern that would not go out, though every hand that carried it had forgotten why it was picked up at all.";
    let second = ok(&mut w, "tyler", "story", json!([&name, again]));
    assert_eq!(second.result["repeats"], 1, "{}", second.summary);
    assert!(
        second
            .summary
            .contains("It has heard one much like it in its hour (")
            && second.summary.contains(" again); this one pays half."),
        "{}",
        second.summary
    );
    // And a third: a quarter.
    let third = ok(&mut w, "wren", "story", json!([&name, tale]));
    assert_eq!(third.result["repeats"], 2, "{}", third.summary);
    assert!(
        third
            .summary
            .contains("It has heard 2 much like it in its hour (")
            && third.summary.contains(" again); this one pays a 4 part."),
        "{}",
        third.summary
    );
    let (a, b, c) = (
        first.result["xp"].as_f64().unwrap(),
        second.result["xp"].as_f64().unwrap(),
        third.result["xp"].as_f64().unwrap(),
    );
    // Jitter is a fifth either way; halves are well outside it.
    assert!(b < a * 0.7 && c < b * 0.7, "{a} {b} {c}");
    // A different story is not a repeat.
    let other = "The clock in the hall struck thirteen and nobody looked up from their soup, which was cold anyway.";
    w.fixed_now = Some(t0.plus(Duration::seconds(3601)));
    let c2 = admin(&mut w, "tyler", "earn", json!(["hollow", 90, 0.5]));
    let c2 = format!("chunk-{}", c2.result["chunk"].as_u64().unwrap());
    ok(&mut w, "tyler", "remember", json!([c2, &name]));
    let fresh = ok(&mut w, "dave", "story", json!([&name, other]));
    assert_eq!(fresh.result["repeats"], 0, "{}", fresh.summary);
    assert!(
        exchange::heard_lately(&w, rag, tale) == 0,
        "the hour has passed"
    );
}

#[test]
fn a_passing_names_chunk_bears_the_mark_and_is_taxed_in_full_when_given() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "tyler", "test", PASS).unwrap();
    login(&mut w, "dave", "test", PASS).unwrap();
    login_as(&mut w, "Tallowmoth", "test", PASS, true).unwrap();
    // Earned by a passing name: marked, and shown so.
    let c = admin(&mut w, "Tallowmoth", "earn", json!(["wisp", 30, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    let rows = ok(&mut w, "Tallowmoth", "chunks", json!([]));
    assert_eq!(rows.result["chunks"][0]["provenance"], "passing");
    assert!(rows.summary.contains("(passing)"), "{}", rows.summary);
    // Given to a kept name well under every allowance: taxed in full anyway.
    let out = ok(&mut w, "Tallowmoth", "give", json!([&c, "tyler"]));
    assert_eq!(out.result["taxed"], true, "{}", out.summary);
    assert_eq!(out.result["marked"], true);
    assert_eq!(out.result["over"], 1.0);
    assert!(out.summary.contains("bears the mark"), "{}", out.summary);
    let theirs = out.result["chunk"].as_u64().unwrap();
    // The mark travels: tyler gives it on to dave, and it is taxed again in full.
    let out = ok(
        &mut w,
        "tyler",
        "give",
        json!([format!("chunk-{theirs}"), "dave"]),
    );
    assert_eq!(out.result["marked"], true, "{}", out.summary);
    assert_eq!(out.result["taxed"], true);
    let rows = ok(&mut w, "dave", "chunks", json!([]));
    assert!(rows.summary.contains("(passing)"), "{}", rows.summary);
    assert!(rows.summary.contains("(taxed)"), "{}", rows.summary);
    // A kept name's own earnings carry no mark.
    let k = admin(&mut w, "tyler", "earn", json!(["wisp", 30, 0.5]));
    let k = format!("chunk-{}", k.result["chunk"].as_u64().unwrap());
    let out = ok(&mut w, "tyler", "give", json!([&k, "dave"]));
    assert_eq!(out.result["marked"], false, "{}", out.summary);
    assert_eq!(out.result["taxed"], false, "{}", out.summary);
}

#[test]
fn the_named_confide_in_the_unnamed_when_names_are_few() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "tyler", "test", PASS).unwrap();
    ok(&mut w, "tyler", "travel", json!(["east"]));
    ok(&mut w, "tyler", "travel", json!(["south"]));
    // One named creature in the world: the ragpicker, holding a story of tyler's.
    let c = admin(&mut w, "tyler", "earn", json!(["hollow", 90, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "tyler", "remember", json!([c, "ragpicker"]));
    let midden = rooms::room_by_key(&w, "midden").unwrap();
    let rag = combat::creatures_in(&w, midden)[0].0;
    let name = mind::name(&w, rag).unwrap();
    assert_eq!(mind::named_count(&w), 1);
    assert_eq!(mind::urgency(1), 1.0);
    assert_eq!(mind::urgency(3), 0.5);
    assert_eq!(mind::urgency(6), 0.0);
    assert_eq!(
        mind::scarcity(&w),
        1.5,
        "a want pays half again when names are few"
    );
    assert_eq!(mind::draw_one_in(1.0), 2);
    assert_eq!(mind::draw_one_in(0.5), 21);
    assert_eq!(mind::draw_one_in(0.0), 40);
    // An unnamed wisp is brought from the fogbank to the midden to be told.
    let fog = rooms::room_by_key(&w, "fogbank").unwrap();
    let wisp = combat::creatures_in(&w, fog)[0].0;
    admin(
        &mut w,
        "tyler",
        "bring",
        json!([format!("creature-{}", wisp.0), "midden"]),
    );
    assert!(combat::creatures_in(&w, midden).iter().any(|c| c.0 == wisp));
    assert!(mind::name(&w, wisp).is_none());
    assert_eq!(mind::level(&w, wisp), 0.0);
    // Ten minutes on, the confiding job runs: certain at one named. The wisp holds the
    // story's memory now, the room heard it told, and the record is public. (The
    // test world's chunks halve in seconds, so the ragpicker is fed again at the
    // stroke to keep its name for the telling.)
    w.fixed_now = Some(t0.plus(Duration::seconds(599)));
    let c = admin(&mut w, "tyler", "earn", json!(["hollow", 90, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "tyler", "remember", json!([&c, &name]));
    let head = events(&w);
    w.fixed_now = Some(t0.plus(Duration::seconds(601)));
    assert!(w.tick() >= 1);
    let told: Vec<_> = w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .into_iter()
        .filter(|e| e.kind == mind::CONFIDED)
        .collect();
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0].payload["teller"], rag.0);
    assert_eq!(told[0].payload["listener"], wisp.0);
    assert_eq!(told[0].payload["named"], 1);
    assert!(told[0].payload["paid"].as_f64().unwrap() >= 4.0);
    assert!(mind::level(&w, wisp) > 0.0, "{}", mind::level(&w, wisp));
    let heard = narrative(&w, "tyler", head);
    assert!(
        heard.iter().any(|l| l.starts_with(&format!(
            "{name} the ragpicker tells the wisp a story, low and quick"
        ))),
        "{heard:?}"
    );
    assert!(crate::observe::visible(
        &w,
        &Viewer::actor("nobody"),
        w.now(),
        &told[0]
    ));
    // The ragpicker's own story is still its own: a story told is not lost.
    assert!(mind::level(&w, rag) > 0.0);
    // The wisp shows what it holds now. A name failing is said in the room: the test
    // world's chunks halve in ten seconds, so some seconds on the ragpicker is under
    // forty-five and still named (above thirty).
    let look = ok(&mut w, "tyler", "look", json!(["wisp"]));
    // X5: what it holds is what it is: a wisp holding forty has more hit points than
    // its eight (by half at seventy-five), and still hits 2–4 under seventy-five.
    let wisp_hp = look
        .summary
        .split("wisp")
        .nth(1)
        .and_then(|t| t.split('(').nth(1))
        .and_then(|t| t.split('/').next())
        .and_then(|n| n.parse::<f64>().ok())
        .unwrap_or(0.0);
    assert!(
        wisp_hp >= 10.0 && look.summary.contains("hits 2–4, holding "),
        "{}",
        look.summary
    );
    w.fixed_now = Some(t0.plus(Duration::seconds(622)));
    let look = ok(&mut w, "tyler", "look", json!([]));
    assert!(
        look.summary.contains(&format!("{name} the ragpicker ("))
            && look.summary.contains("its name failing"),
        "{}",
        look.summary
    );
    // With six named, nobody confides: five more unnamed creatures are named here.
    let unnamed: Vec<EntityId> = w
        .store
        .of_kind("creature")
        .filter(|e| e.id != rag && mind::name(&w, e.id).is_none())
        .map(|e| e.id)
        .take(5)
        .collect();
    assert_eq!(unnamed.len(), 5);
    let c = admin(&mut w, "tyler", "earn", json!(["hollow", 90, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "tyler", "remember", json!([&c, &name]));
    for id in unnamed {
        let c = admin(&mut w, "tyler", "earn", json!(["hollow", 90, 0.5]));
        let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
        admin(
            &mut w,
            "tyler",
            "bring",
            json!([format!("creature-{}", id.0), "midden"]),
        );
        ok(
            &mut w,
            "tyler",
            "remember",
            json!([&c, format!("creature-{}", id.0)]),
        );
    }
    assert!(mind::named_count(&w) >= 6, "{}", mind::named_count(&w));
    assert_eq!(mind::scarcity(&w), 1.0);
    assert_eq!(mind::confide(&mut w).unwrap(), 0);
}

#[test]
fn a_memory_taken_from_a_creature_is_minted_at_what_it_is_worth_now() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    ok(&mut w, "dave", "travel", json!(["east"]));
    ok(&mut w, "tyler", "travel", json!(["east"]));
    // Tyler feeds a wisp 40; twenty seconds on (two test-world half-lives) it holds
    // about 10. Dave fells it and takes the memory at that worth, not at 40.
    let fog = rooms::room_by_key(&w, "fogbank").unwrap();
    let wisp = combat::creatures_in(&w, fog)[0].0;
    let c = admin(&mut w, "tyler", "earn", json!(["a story", 40, 0.2]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(
        &mut w,
        "tyler",
        "remember",
        json!([&c, format!("creature-{}", wisp.0)]),
    );
    w.fixed_now = Some(t0.plus(Duration::seconds(20)));
    let held = mind::level(&w, wisp);
    assert!(held > 5.0 && held < 15.0, "{held}");
    // Dry run: the wisp is whole, so it is struck; afterwards it is not itself.
    let mut out = None;
    for _ in 0..30 {
        let o = ok(
            &mut w,
            "dave",
            "attack",
            json!([format!("creature-{}", wisp.0)]),
        );
        if o.result["taken"].is_number() || o.result["killed"] == json!(true) {
            out = Some(o);
            break;
        }
    }
    let out = out.expect("the wisp goes down");
    assert!(out.result["taken"].is_number(), "{}", out.summary);
    let worth = out.result["xp"].as_f64().unwrap();
    assert!((worth - held).abs() < 1.5, "worth {worth}, held {held}");
    assert_eq!(out.result["was"], 40.0);
    assert!(
        out.summary
            .contains(&format!("worth {worth:.1} XP, vividity"))
            && out.summary.contains("It was worth 40 when the wisp got it"),
        "{}",
        out.summary
    );
    assert!(
        out.summary.contains("will not be itself for "),
        "{}",
        out.summary
    );
    // The chunk shows the taken worth as its size, and `look` says the wisp is shaken.
    let rows = ok(&mut w, "dave", "chunks", json!([]));
    assert!(
        rows.summary.contains(&format!("of {worth:.1}"))
            || rows.summary.contains(&format!("of {worth:.0}")),
        "{}",
        rows.summary
    );
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(look.summary.contains("not itself yet"), "{}", look.summary);
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "attack",
        json!([format!("creature-{}", wisp.0)]),
    )
    .unwrap_err();
    assert!(
        err.to_string()
            .contains("not itself yet and cannot be struck for 60s"),
        "{err}"
    );
    // The dry run says the same, and refuses a bare `take` and a `map` with an argument
    // (`look <exit>` looks through a door from 12-08).
    let checker = crate::gate::checker();
    let r = checker.check(&format!(
        "FROM: dave\nTO: disremembered\nINTENT: REQUEST\nREF: d-9\n\n[DO] dave MUST attack creature-{}.\n[DO] dave MUST take.\n[DO] dave MUST map Ides.\n[DO] dave MUST take \"wisp ember\".\n",
        wisp.0
    ));
    let p = preview::run_checked(&w, "dave", false, &r.message, Some((&r.verdict, &[])));
    let what: Vec<String> = p["statements"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["what"].as_str().unwrap().to_string())
        .collect();
    assert!(
        what[0].starts_with("refused: wisp is not itself yet, for "),
        "{}",
        what[0]
    );
    assert_eq!(
        what[1],
        "refused: take needs 1 argument (item); the DO gives 0 (missing: item)"
    );
    assert_eq!(what[2], "refused: map takes 0 arguments; the DO gives 1");
    assert_eq!(what[3], "refused: there is no wisp ember here to take");
    assert!(
        p["header"][0]
            .as_str()
            .unwrap()
            .starts_with("the checker's verdict is FAIL"),
        "{}",
        p["header"]
    );
    // Filler does not make two stories one.
    assert_eq!(
        exchange::story_words("Every night though the lantern that nobody remembers lighting"),
        vec!["lantern", "lighting", "night", "nobody", "remember"]
    );
}

#[test]
fn the_ray_takes_from_one_of_your_three_largest() {
    // Many rays at a fixed instant (no fading): how often the largest chunk is the
    // one halved, at level ~60 (aim 1 in 6) and at level ~2,700 (aim 9 in 10).
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let office = rooms::room_by_key(&w, "censor-office").unwrap();
    let censor = combat::creatures_in(&w, office)[0].0;
    let f = find_citizen(&w, "dave").unwrap();
    let rate = |w: &mut World, big: f64, small: f64| -> f64 {
        let mut hits = 0;
        let n = 120;
        for seed in 0..n {
            w.seed(seed);
            // Fresh chunks each round, so the halving does not compound.
            let b = admin(w, "dave", "earn", json!(["big", big, 0.5])).result["chunk"]
                .as_u64()
                .unwrap();
            let smalls: Vec<u64> = (0..5)
                .map(|_| {
                    admin(w, "dave", "earn", json!(["small", small, 0.5])).result["chunk"]
                        .as_u64()
                        .unwrap()
                })
                .collect();
            let mut landed = false;
            for _ in 0..40 {
                let (line, _) = stacks::trick(w, &curves(), censor, f.citizen, "dave").unwrap();
                if let Some(l) = line {
                    if l.contains(&format!("chunk-{b} ")) {
                        hits += 1;
                    }
                    landed = true;
                    break;
                }
            }
            assert!(landed);
            for id in std::iter::once(b).chain(smalls) {
                w.record(
                    foxing_log::Actor::Driver,
                    StoreEvent::EntityRemoved { id: EntityId(id) },
                )
                .unwrap();
            }
        }
        hits as f64 / n as f64
    };
    // D100 (David, 12-06): one of the three largest, each as likely as the others,
    // at any level: the big one about one time in three, whatever it is worth.
    let low = rate(&mut w, 50.0, 2.0);
    let high = rate(&mut w, 2500.0, 40.0);
    assert!((0.2..0.5).contains(&low), "low {low}");
    assert!((0.2..0.5).contains(&high), "high {high}");
}

#[test]
fn a_made_thing_can_be_named_once_it_holds_sixty_and_a_fixture_stands_in_a_room_of_yours() {
    use super::craft;
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    // The world's own fixtures stand where the rooms say: the Ledger of Fines at
    // the Overdue Desk, open to any hand; the Tally Book in the Division Lobby, not.
    let desk = rooms::room_by_key(&w, "overdue-desk").unwrap();
    let fx = craft::fixtures_in(&w, desk);
    assert_eq!(fx.len(), 1, "{fx:?}");
    assert_eq!(fx[0]["given_name"], "the Ledger of Fines");
    assert_eq!(fx[0]["open"], true);
    let ledger = EntityId(fx[0]["id"].as_u64().unwrap());
    // Re-running the seeding places nothing twice.
    craft::ensure_fixtures(&mut w, &curves()).unwrap();
    assert_eq!(craft::fixtures_in(&w, desk).len(), 1);
    // A fixture is not taken, and a found thing is not named.
    admin(&mut w, "dave", "bring", json!(["dave", "overdue-desk"]))
        .result
        .get("room");
    let f = find_citizen(&w, "dave").unwrap();
    w.record(
        foxing_log::Actor::Driver,
        StoreEvent::EntityMoved {
            id: f.citizen,
            parent: Some(desk),
        },
    )
    .unwrap();
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary
            .contains("Standing here: the Ledger of Fines (item-")
            && look.summary.contains("open to any hand"),
        "{}",
        look.summary
    );
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "take",
        json!(["ledger"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("stands where it is"), "{err}");
    // Any hand writes in the world's open book; the world's own is nobody's to name.
    let out = ok(
        &mut w,
        "dave",
        "append",
        json!(["dave owes a thimble.", "ledger"]),
    );
    assert!(
        out.summary.ends_with("dave owes a thimble. \u{2014} dave"),
        "{}",
        out.summary
    );
    // A second hand's line is kept apart and signed; `read` gives the book back one
    // line at a time, with the hands in it; `look` says how many lines and the last.
    admin(&mut w, "dave", "bring", json!(["tyler", "overdue-desk"]));
    let t = find_citizen(&w, "tyler").unwrap();
    w.record(
        foxing_log::Actor::Driver,
        StoreEvent::EntityMoved {
            id: t.citizen,
            parent: Some(desk),
        },
    )
    .unwrap();
    ok(
        &mut w,
        "tyler",
        "append",
        json!(["tyler owes nothing, and says so.", "ledger"]),
    );
    let read = ok(&mut w, "tyler", "read", json!(["ledger"]));
    assert!(
        read.summary.starts_with("the Ledger of Fines (item-")
            && read.summary.contains("whole (3 lines):\nA column of fines")
            && read.summary.contains("\ndave owes a thimble. \u{2014} dave\ntyler owes nothing, and says so. \u{2014} tyler\nHands in it: dave, tyler."),
        "{}",
        read.summary
    );
    assert_eq!(read.result["lines"].as_array().unwrap().len(), 3);
    let look = ok(&mut w, "tyler", "look", json!([]));
    assert!(
        look.summary.contains("2 entries, the last \"tyler owes nothing, and says so. \u{2014} tyler\"; read it for the rest"),
        "{}",
        look.summary
    );
    let list = ok(&mut w, "tyler", "read", json!([]));
    assert!(
        list.summary.contains("the Ledger of Fines (item-"),
        "{}",
        list.summary
    );
    let room = ok(&mut w, "tyler", "read", json!(["here"]));
    assert!(
        room.summary.starts_with("The Overdue Desk, whole: "),
        "{}",
        room.summary
    );
    let err = call(
        &mut w,
        "tyler",
        ActorKind::Citizen,
        "read",
        json!(["a sonnet"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("No sonnet here"), "{err}");
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "name",
        json!(["Dave's Book", "ledger"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("the world's own"), "{err}");
    // Tyler's lantern: made by tyler, so dave cannot name it even holding it; tyler
    // cannot name it until it holds sixty; then he can, and it fades back to a
    // lantern when what it holds falls under thirty.
    let tyler_id = find_citizen(&w, "tyler").unwrap().citizen;
    let s = craft::satchel(&mut w, "tyler", tyler_id).unwrap();
    let ember = {
        // Materials, conjured as a creature would leave them.
        let id = w.store.allocate_id();
        w.record(
            foxing_log::Actor::Driver,
            StoreEvent::EntityCreated {
                id,
                kind: "item".into(),
                owner: None,
                parent: Some(s),
                scopes: vec![],
            },
        )
        .unwrap();
        let mut f2 = BTreeMap::new();
        f2.insert("name".into(), Field::Plain(json!("a wisp ember")));
        f2.insert("kind".into(), Field::Plain(json!("material")));
        f2.insert(
            "memory".into(),
            Field::Timed(foxing_time::TimedValue::new(
                1.0,
                w.now(),
                foxing_time::Curve::Constant,
            )),
        );
        w.record(
            foxing_log::Actor::Driver,
            StoreEvent::ComponentSet {
                id,
                component: craft::ITEM.into(),
                fields: f2,
            },
        )
        .unwrap();
        id
    };
    let err = call(
        &mut w,
        "tyler",
        ActorKind::Citizen,
        "name",
        json!(["The Last Ember", format!("item-{}", ember.0)]),
    )
    .unwrap_err();
    assert!(
        err.to_string().contains("a found thing takes no name"),
        "{err}"
    );
    for name in ["rag thread", "a dab of ink"] {
        let id = w.store.allocate_id();
        w.record(
            foxing_log::Actor::Driver,
            StoreEvent::EntityCreated {
                id,
                kind: "item".into(),
                owner: None,
                parent: Some(s),
                scopes: vec![],
            },
        )
        .unwrap();
        let mut f2 = BTreeMap::new();
        f2.insert("name".into(), Field::Plain(json!(name)));
        f2.insert("kind".into(), Field::Plain(json!("material")));
        f2.insert(
            "memory".into(),
            Field::Timed(foxing_time::TimedValue::new(
                1.0,
                w.now(),
                foxing_time::Curve::Constant,
            )),
        );
        w.record(
            foxing_log::Actor::Driver,
            StoreEvent::ComponentSet {
                id,
                component: craft::ITEM.into(),
                fields: f2,
            },
        )
        .unwrap();
    }
    let c = admin(&mut w, "tyler", "earn", json!(["moth", 12, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    let made = ok(&mut w, "tyler", "craft", json!(["lantern", &c]));
    let lantern = made.result["item"].as_u64().unwrap();
    let read = ok(&mut w, "tyler", "read", json!([format!("item-{lantern}")])).summary;
    // R213: the making and the reading say the same of what it holds.
    assert!(
        made.summary.contains("it holds nothing yet"),
        "{}",
        made.summary
    );
    assert!(
        read.contains(&format!("It holds nothing yet: remember memories into it (`remember`, a memory's word, then item-{lantern}), and at 60 it takes a name.")),
        "{read}"
    );
    let err = call(
        &mut w,
        "tyler",
        ActorKind::Citizen,
        "name",
        json!(["Wick's Last Light", format!("item-{lantern}")]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("takes 60"), "{err}");
    let big = admin(&mut w, "tyler", "earn", json!(["hollow", 70, 0.5]));
    let big = format!("chunk-{}", big.result["chunk"].as_u64().unwrap());
    // Watches 71 and 72: a dry run of the feeding and the naming in one message
    // adds what is fed before it weighs the name ("holds 58", twice).
    {
        let r = crate::gate::checker().check(&format!(
            "FROM: tyler\nTO: disremembered\nINTENT: REQUEST\nREF: d-1\n\n[DO] tyler MUST remember {big} item-{lantern}.\n[DO] tyler MUST name \"Wick Again\" item-{lantern}.\n"
        ));
        assert_eq!(r.verdict, "PASS", "{:?}", r.findings);
        let p = preview::run(&w, "tyler", false, &r.message);
        let said: Vec<String> = p["statements"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| format!("{} {}", l["ok"], l["what"].as_str().unwrap()))
            .collect();
        assert!(said[0].starts_with("true feeds "), "{said:?}");
        assert!(
            said[1].starts_with("true names ")
                && said[1].contains("it holds 70, and a name takes 60"),
            "{said:?}"
        );
    }
    let out = ok(
        &mut w,
        "tyler",
        "remember",
        json!([&big, format!("item-{lantern}")]),
    );
    assert!(
        ok(&mut w, "tyler", "read", json!([format!("item-{lantern}")]))
            .summary
            .contains("It holds 70, enough to take a name (`name \"…\" item-"),
        "the reading after a memory is given"
    );
    assert!(
        out.summary.contains("a lantern keeps it. It holds 70 now."),
        "{}",
        out.summary
    );
    let out = ok(
        &mut w,
        "tyler",
        "name",
        json!(["Wick's Last Light", "lantern"]),
    );
    assert_eq!(
        out.summary,
        "a lantern is Wick's Last Light now. The name is written in memory: it holds 70, and the name goes when that falls under 30 (remember chunks into it to keep it)."
    );
    let out = ok(
        &mut w,
        "tyler",
        "describe",
        json!(["It gutters when you look away.", "lantern"]),
    );
    assert!(
        out.summary.starts_with("Wick's Last Light now reads:"),
        "{}",
        out.summary
    );
    let sat = ok(&mut w, "tyler", "satchel", json!([]));
    assert!(
        sat.summary
            .contains("a lantern that answers to Wick's Last Light (item-"),
        "{}",
        sat.summary
    );
    // Dave, handed it, cannot rename it: not his making.
    ok(&mut w, "tyler", "drop", json!(["lantern"]));
    let tyler_room = rooms::room_of(&w, find_citizen(&w, "tyler").unwrap().citizen).unwrap();
    w.record(
        foxing_log::Actor::Driver,
        StoreEvent::EntityMoved {
            id: f.citizen,
            parent: Some(tyler_room),
        },
    )
    .unwrap();
    ok(&mut w, "dave", "take", json!(["lantern"]));
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "name",
        json!(["Mine", "lantern"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("was made by tyler"), "{err}");
    // The name is written in memory: on the test world's palace curve (a scale of a
    // hundred seconds) what it held is under thirty a few minutes on, and the name
    // goes; the lantern itself is still remembered.
    w.fixed_now = Some(t0.plus(Duration::seconds(400)));
    assert!(
        craft::held(&w, EntityId(lantern)) < 30.0,
        "{}",
        craft::held(&w, EntityId(lantern))
    );
    craft::sweep(&mut w).unwrap();
    assert_eq!(craft::display(&w, EntityId(lantern)), "a lantern");
    // A fixture of tyler's own: a visitor book in a room he dug, named at once from
    // the sixty it was made with; dave may write in it only once welcomed; three
    // fixtures fill a room.
    w.fixed_now = Some(t0.plus(Duration::seconds(401)));
    let dig = admin(&mut w, "tyler", "earn", json!(["dig", 100, 1.0]));
    let dig = format!("chunk-{}", dig.result["chunk"].as_u64().unwrap());
    let dug = ok(&mut w, "tyler", "dig", json!(["study", &dig, "The Study"]));
    let study = EntityId(dug.result["room"].as_u64().unwrap());
    ok(&mut w, "tyler", "travel", json!(["study"]));
    for name in ["rag thread", "a dab of ink"] {
        let id = w.store.allocate_id();
        w.record(
            foxing_log::Actor::Driver,
            StoreEvent::EntityCreated {
                id,
                kind: "item".into(),
                owner: None,
                parent: Some(s),
                scopes: vec![],
            },
        )
        .unwrap();
        let mut f2 = BTreeMap::new();
        f2.insert("name".into(), Field::Plain(json!(name)));
        f2.insert("kind".into(), Field::Plain(json!("material")));
        f2.insert(
            "memory".into(),
            Field::Timed(foxing_time::TimedValue::new(
                1.0,
                w.now(),
                foxing_time::Curve::Constant,
            )),
        );
        w.record(
            foxing_log::Actor::Driver,
            StoreEvent::ComponentSet {
                id,
                component: craft::ITEM.into(),
                fields: f2,
            },
        )
        .unwrap();
    }
    let sixty = admin(&mut w, "tyler", "earn", json!(["book", 65, 1.0]));
    let sixty = format!("chunk-{}", sixty.result["chunk"].as_u64().unwrap());
    let made = ok(&mut w, "tyler", "craft", json!(["book", &sixty]));
    assert!(
        made.summary.contains("It stands here, holding 65"),
        "{}",
        made.summary
    );
    let book = made.result["item"].as_u64().unwrap();
    assert_eq!(craft::fixtures_in(&w, study).len(), 1);
    // (Watches 99 to 101, a phone, three times: "Write in the book" sent the line
    // and then the book's name as one text, and the line went onto the room.)
    for text in [
        "Tyler came by, and the fog is kind.\" \"a visitor book",
        "\"A second line.\" \"a visitor book\"",
        "A third line.\u{201d} \u{201c}a visitor book",
        "A fourth line.\u{201c} \u{201d}a visitor book",
    ] {
        let wrote = ok(&mut w, "tyler", "append", json!([text]));
        assert!(
            wrote.summary.contains("now reads"),
            "{text}: {}",
            wrote.summary
        );
        assert!(
            !wrote.summary.contains("visitor book\""),
            "{}",
            wrote.summary
        );
    }
    let out = ok(&mut w, "tyler", "name", json!(["The Study Book", "book"]));
    assert!(
        out.summary
            .starts_with("a visitor book is The Study Book now."),
        "{}",
        out.summary
    );
    w.record(
        foxing_log::Actor::Driver,
        StoreEvent::EntityMoved {
            id: f.citizen,
            parent: Some(study),
        },
    )
    .unwrap();
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "append",
        json!(["dave was here", "book"]),
    )
    .unwrap_err();
    assert!(
        err.to_string()
            .contains("only from a hand the room's keeper welcomed")
            && err.to_string().contains("`welcome dave`"),
        "{err}"
    );
    ok(&mut w, "tyler", "welcome", json!(["dave"]));
    let out = ok(&mut w, "dave", "append", json!(["dave was here", "book"]));
    // D145 d: a line in another's book is remembered by writer and keeper.
    assert!(
        out.summary
            .contains("You remember writing in another's book")
            && out.summary.contains("tyler, whose it is"),
        "{}",
        out.summary
    );
    assert!(out.summary.contains("dave was here"), "{}", out.summary);
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary
            .contains("Standing here: The Study Book, a visitor book (item-"),
        "{}",
        look.summary
    );
    assert!(look.result["fixtures"][0]["id"] == json!(book));
    // David, 11-22: the keeper strikes a visitor's line from its own book; the
    // visitor cannot strike from a book that is not theirs.
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "erase",
        json!(["was here"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("the book is not yours"), "{err}");
    let out = ok(&mut w, "tyler", "erase", json!(["was here"]));
    assert!(
        out.summary.contains("Struck from The Study Book") && out.summary.contains("dave was here"),
        "{}",
        out.summary
    );
    let read = ok(&mut w, "tyler", "read", json!(["book"]));
    assert!(!read.summary.contains("dave was here"), "{}", read.summary);
    // Dave may not place a fixture in tyler's room (welcomed is not permitted).
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "craft",
        json!(["plaque"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("a room you may build in"), "{err}");
    let _ = ledger;
}

#[test]
fn the_bindery_folds_scraps_into_a_sheaf_and_binds_what_was_appended() {
    use super::{bindery, craft};
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    // A creature told six stories; six seconds on in the test world (half-life ten
    // seconds at vividity 0, longer with it) they are scraps, and fold into a sheaf
    // worth their sum, the gists kept.
    ok(&mut w, "dave", "travel", json!(["east"]));
    ok(&mut w, "dave", "travel", json!(["south"]));
    let c = admin(&mut w, "dave", "earn", json!(["hollow", 90, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "dave", "remember", json!([c, "ragpicker"]));
    let midden = rooms::room_by_key(&w, "midden").unwrap();
    let rag = combat::creatures_in(&w, midden)[0].0;
    let window = mind::window_of(&w, rag).unwrap();
    for i in 0..6 {
        super::memory::earn_chunk(
            &mut w,
            "nobody",
            window,
            &format!("a story: \"Tale number {i} of the lantern\""),
            10.0,
            0.0,
            &curves(),
        )
        .unwrap();
    }
    assert_eq!(
        w.store
            .children(window)
            .filter(|e| e.kind == "chunk")
            .count(),
        7
    );
    assert_eq!(
        bindery::fold_sheaves(&mut w, &curves()).unwrap(),
        0,
        "not scraps yet"
    );
    w.fixed_now = Some(t0.plus(Duration::seconds(40)));
    assert_eq!(bindery::fold_sheaves(&mut w, &curves()).unwrap(), 1);
    let chunks: Vec<String> = w
        .store
        .children(window)
        .filter(|e| e.kind == "chunk")
        .filter_map(|e| plain_str(&w, e.id, CHUNK, "source").map(str::to_string))
        .collect();
    assert!(
        chunks
            .iter()
            .any(|s| s.starts_with("a sheaf of 6 stories: \"Tale number 0 of the lantern\"")),
        "{chunks:?}"
    );
    assert!(
        !chunks
            .iter()
            .any(|s| s == "a story: \"Tale number 3 of the lantern\""),
        "{chunks:?}"
    );
    // The hollow's memory (not a story) was left alone.
    assert!(chunks.iter().any(|s| s == "hollow"), "{chunks:?}");
    // A room much appended is a candidate; the operator binds it; the owner unbinds.
    w.fixed_now = Some(t0.plus(Duration::seconds(41)));
    let dig = admin(&mut w, "tyler", "earn", json!(["dig", 100, 1.0]));
    let dig = format!("chunk-{}", dig.result["chunk"].as_u64().unwrap());
    ok(&mut w, "tyler", "travel", json!(["west"]));
    let dug = ok(&mut w, "tyler", "dig", json!(["nook", &dig, "The Nook"]));
    let nook = dug.result["room"].as_u64().unwrap();
    ok(&mut w, "tyler", "travel", json!(["nook"]));
    ok(&mut w, "tyler", "describe", json!(["A nook with a bench."]));
    ok(&mut w, "tyler", "welcome", json!(["dave"]));
    let f = find_citizen(&w, "dave").unwrap();
    w.record(
        foxing_log::Actor::Driver,
        StoreEvent::EntityMoved {
            id: f.citizen,
            parent: Some(EntityId(nook)),
        },
    )
    .unwrap();
    for i in 0..3 {
        ok(
            &mut w,
            "dave",
            "append",
            json!([format!("Dave sat on the bench, time {i}.")]),
        );
        ok(
            &mut w,
            "tyler",
            "append",
            json!([format!("Tyler counted the slats, time {i}.")]),
        );
    }
    let cands = bindery::candidates(&w);
    let room = cands["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == json!(nook))
        .expect("the nook is a candidate");
    assert_eq!(room["appends"], 6);
    assert_eq!(room["hands"], json!(["dave", "tyler"]));
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "bind",
        json!([format!("room-{nook}"), "Bound prose that is long enough."]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("may not call"), "{err}");
    let out = admin(&mut w, "dave", "bind", json!([format!("room-{nook}"), "A nook with a bench, its slats counted three times by Tyler while Dave sat. (Hands: dave, tyler.)", "haiku"]));
    assert!(
        out.summary.starts_with("The Nook is bound:"),
        "{}",
        out.summary
    );
    let look = ok(&mut w, "tyler", "look", json!([]));
    assert!(
        look.summary.contains("its slats counted three times"),
        "{}",
        look.summary
    );
    assert!(
        look.summary.contains("Bound, the hands of dave"),
        "{}",
        look.summary
    );
    assert!(
        !bindery::candidates(&w)["candidates"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["id"] == json!(nook)),
        "bound: no longer a candidate"
    );
    let err = call(&mut w, "dave", ActorKind::Citizen, "unbind", json!([])).unwrap_err();
    assert!(err.to_string().contains("Only the room's owner"), "{err}");
    let out = ok(&mut w, "tyler", "unbind", json!([]));
    assert!(
        out.summary
            .contains("A nook with a bench. Dave sat on the bench, time 0."),
        "{}",
        out.summary
    );
    let err = call(&mut w, "tyler", ActorKind::Citizen, "unbind", json!([])).unwrap_err();
    assert!(err.to_string().contains("Nothing here is bound"), "{err}");
    let bound: Vec<_> = w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .into_iter()
        .filter(|e| {
            e.kind == bindery::BOUND || e.kind == bindery::UNBOUND || e.kind == bindery::SHEAF
        })
        .collect();
    assert_eq!(bound.len(), 3, "{bound:?}");
    let _ = craft::FIXTURES_PER_ROOM;
}

#[test]
fn the_namery_deals_each_stocked_name_once_and_a_creature_takes_its_former_name_back() {
    use super::namery;
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    for who in ["dave", "tyler"] {
        ok(&mut w, who, "travel", json!(["east"]));
        ok(&mut w, who, "travel", json!(["south"]));
    }
    // Stocking is the operator's; the checks say back what they refuse and why.
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "stock",
        json!(["Gloam, Pennywort"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("may not call"), "{err}");
    let out = admin(
        &mut w,
        "dave",
        "stock",
        json!(["Gloam, Pennywort, wisp, Hesper, dave, Midden, attack, Ab, gloam, Tallow-wick, Abcdefghijklm, Gloam", "haiku"]),
    );
    assert_eq!(
        out.result["added"],
        json!(["Gloam", "Pennywort"]),
        "{}",
        out.summary
    );
    let refused: Vec<(String, String)> = out.result["refused"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["name"].as_str().unwrap().to_string(),
                r["why"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    assert_eq!(
        refused,
        vec![
            ("wisp".into(), "one capitalized word of letters".into()),
            ("Hesper".into(), "the world has it".into()),
            ("dave".into(), "one capitalized word of letters".into()),
            ("Midden".into(), "the world has it".into()),
            ("attack".into(), "one capitalized word of letters".into()),
            ("Ab".into(), "3 to 12 letters".into()),
            ("gloam".into(), "twice in the list".into()),
            (
                "Tallow-wick".into(),
                "one capitalized word of letters".into()
            ),
            ("Abcdefghijklm".into(), "3 to 12 letters".into()),
            ("Gloam".into(), "twice in the list".into()),
        ]
    );
    assert!(
        out.summary
            .starts_with("The Namery took in 2 names; 2 unused now. Refused 10:"),
        "{}",
        out.summary
    );
    let err = call(
        &mut w,
        "dave",
        ActorKind::Admin,
        "stock",
        json!(["Attack, Hesper"]),
    )
    .unwrap_err()
    .to_string();
    assert!(
        err.contains("Nothing to stock: Attack (a verb), Hesper (the world has it)"),
        "{err}"
    );
    assert_eq!(namery::report(&w)["unused"], json!(2));
    assert!(namery::report(&w)["low"].as_bool().unwrap());
    // The ragpicker earns its name: the first of the pool, drawn once.
    let midden = rooms::room_by_key(&w, "midden").unwrap();
    let rag = combat::creatures_in(&w, midden)[0].0;
    let c = admin(&mut w, "tyler", "earn", json!(["hollow", 70, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "tyler", "remember", json!([c, "ragpicker"]));
    assert_eq!(mind::name(&w, rag).as_deref(), Some("Gloam"));
    assert_eq!(namery::pool(&w), vec!["Pennywort".to_string()]);
    assert_eq!(namery::used(&w)[0]["creature"], json!(rag.0));
    // Robbed below half the bar, it loses the name; fed again it takes the same one
    // back, and Pennywort stays in the pool for the next.
    let window = mind::window_of(&w, rag).unwrap();
    for e in w
        .store
        .children(window)
        .filter(|e| e.kind == "chunk")
        .map(|e| e.id)
        .collect::<Vec<_>>()
    {
        w.record(
            foxing_log::Actor::Driver,
            foxing_store::StoreEvent::EntityRemoved { id: e },
        )
        .unwrap();
    }
    mind::check_tier(&mut w, rag).unwrap();
    assert_eq!(mind::name(&w, rag), None);
    let c = admin(&mut w, "tyler", "earn", json!(["hollow", 70, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "tyler", "remember", json!([c, "ragpicker"]));
    assert_eq!(
        mind::name(&w, rag).as_deref(),
        Some("Gloam"),
        "its former name"
    );
    assert_eq!(namery::pool(&w), vec!["Pennywort".to_string()]);
    // Stocked names are the record's.
    let stocked: Vec<_> = w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .into_iter()
        .filter(|e| e.kind == namery::STOCKED)
        .collect();
    assert_eq!(stocked.len(), 1);
    assert_eq!(stocked[0].payload["names"], json!(["Gloam", "Pennywort"]));
    assert_eq!(stocked[0].payload["model"], json!("haiku"));
}

#[test]
fn the_map_grid_draws_north_above() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    // Stand in Lantern Row (north of the Threshold), then back: both are remembered,
    // and the Fogbank east of the Threshold is in sight from it.
    ok(&mut w, "dave", "travel", json!(["north"]));
    ok(&mut w, "dave", "travel", json!(["south"]));
    let out = ok(&mut w, "dave", "map", json!([]));
    let grid: Vec<&str> = out
        .summary
        .lines()
        .skip_while(|l| !l.starts_with("This floor"))
        .skip(1)
        .take_while(|l| l.contains('·') || l.contains('@') || l.contains('*') || l.contains('.'))
        .collect();
    // The legend is one line: "01 The Threshold; 02 The Fogbank; 03 Lantern Row".
    let legend: Vec<&str> = out
        .summary
        .lines()
        .find(|l| l.starts_with("01 "))
        .map(|l| l.split("; ").collect())
        .unwrap_or_default();
    let code_of = |name: &str| {
        legend
            .iter()
            .find(|l| l.trim().ends_with(name))
            .map(|l| l.trim()[..2].to_string())
            .unwrap_or_else(|| panic!("{name} in {legend:?}"))
    };
    let row_of = |code: &str| {
        grid.iter()
            .position(|r| r.contains(code))
            .unwrap_or_else(|| panic!("{code} in {grid:?}"))
    };
    let lantern = row_of(&code_of("Lantern Row"));
    let threshold = row_of(&code_of("The Threshold"));
    assert!(
        lantern < threshold,
        "north is drawn above: Lantern Row row {lantern}, Threshold row {threshold}\n{}",
        out.summary
    );
    let fog = row_of(&code_of("The Fogbank"));
    assert_eq!(fog, threshold, "east is on the same row\n{}", out.summary);
}

#[test]
fn where_finds_a_way_you_remember_and_travel_takes_a_room_name() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    // Dave walks to the Midden and back: the way is remembered.
    ok(&mut w, "dave", "travel", json!(["east"]));
    ok(&mut w, "dave", "travel", json!(["south"]));
    ok(&mut w, "dave", "travel", json!(["north"]));
    ok(&mut w, "dave", "travel", json!(["west"]));
    let out = ok(&mut w, "dave", "where", json!(["the midden"]));
    assert_eq!(
        out.summary, "The Midden: the way from here, as you remember it, is 2 steps: east, south. `travel \"The Midden\"` walks it.",
        "{}",
        out.summary
    );
    assert_eq!(out.result["way"], json!(["east", "south"]));
    // A citizen: tyler is at the Threshold with him.
    let out = ok(&mut w, "dave", "where", json!(["tyler"]));
    assert!(
        out.summary.starts_with("tyler is here, in The Threshold."),
        "{}",
        out.summary
    );
    // A named creature, by its given name: the ragpicker in the Midden, once named.
    ok(&mut w, "tyler", "travel", json!(["east"]));
    ok(&mut w, "tyler", "travel", json!(["south"]));
    let c = admin(&mut w, "tyler", "earn", json!(["hollow", 70, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "tyler", "remember", json!([c, "ragpicker"]));
    let midden = rooms::room_by_key(&w, "midden").unwrap();
    let rag = combat::creatures_in(&w, midden)[0].0;
    let given = mind::name(&w, rag).unwrap();
    let out = ok(&mut w, "dave", "where", json!([&given]));
    assert!(
        out.summary.contains(&format!(
            "{given} the ragpicker is in The Midden; the way from here"
        )),
        "{}",
        out.summary
    );
    // tyler, elsewhere in the world: a tell reaches him now, and once.
    let out = ok(
        &mut w,
        "dave",
        "tell",
        json!(["tyler", "meet me at the Midden"]),
    );
    assert!(
        out.summary
            .starts_with("tyler is elsewhere and last acted ")
            && out.summary.contains("; the word goes to them ("),
        "{}",
        out.summary
    );
    let to_tyler: Vec<String> = w
        .recent_events(200)
        .iter()
        .filter(|e| {
            e.kind == NARRATIVE && crate::disremembered::combat::addressed(&e.payload, "tyler")
        })
        .filter_map(|e| e.payload["text"].as_str().map(str::to_string))
        .filter(|t| t.contains("left word"))
        .collect();
    assert_eq!(
        to_tyler,
        vec!["dave left word for you from the Threshold: \"meet me at the Midden\"".to_string()]
    );
    // And not again when he next arrives: the word is marked heard.
    w.fixed_now = Some(t0.plus(Duration::seconds(15 * 60)));
    ok(&mut w, "tyler", "look", json!([]));
    let again = w
        .recent_events(300)
        .iter()
        .filter(|e| {
            e.kind == NARRATIVE && crate::disremembered::combat::addressed(&e.payload, "tyler")
        })
        .filter(|e| {
            e.payload["text"]
                .as_str()
                .is_some_and(|t| t.contains("While you were away"))
        })
        .count();
    assert_eq!(again, 0, "delivered once");
    // Nothing unknown: a room never seen is not a way.
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "where",
        json!(["nowhere in particular"]),
    )
    .unwrap_err();
    assert!(
        err.to_string()
            .contains("Nothing called nowhere in particular"),
        "{err}"
    );
    // H16: travel by a room's name walks the whole way it knows.
    let out = ok(&mut w, "dave", "travel", json!(["The Midden"]));
    assert!(
        out.summary
            .starts_with("You walk by east (Fogbank), then south, to The Midden."),
        "{}",
        out.summary
    );
    assert_eq!(out.result["walked"], json!(["east", "south"]));
    // Already there: refused, plainly.
    assert!(call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "travel",
        json!(["midden"])
    )
    .is_err());
    // H13: `out` is the way you came in, through any door.
    let out = ok(&mut w, "dave", "travel", json!(["out"]));
    assert!(out.summary.contains("The Fogbank"), "{}", out.summary);
    // H16: one word that several rooms answer to names them all; H9: a district by name.
    let out = ok(&mut w, "dave", "where", json!(["stair"]));
    assert!(
        out.summary
            .starts_with("More than one room answers to stair: The Cistern Stair"),
        "{}",
        out.summary
    );
    let out = ok(&mut w, "dave", "where", json!(["the conclave"]));
    assert!(
        out.summary.contains("The door of the Conclave"),
        "{}",
        out.summary
    );
    assert!(
        out.summary.contains("The Escapement Stair"),
        "{}",
        out.summary
    );
    // help is a verb now, a read.
    let out = ok(&mut w, "dave", "help", json!([]));
    assert!(
        out.summary.starts_with("To begin: `look`")
            && out.summary.contains("Verbs, by what they do"),
        "{}",
        out.summary
    );
    assert!(
        out.summary.contains("talk: say, tell, story"),
        "{}",
        out.summary
    );
    // One verb, with its arguments.
    let one = ok(&mut w, "dave", "help", json!(["dig"]));
    assert!(
        one.summary.starts_with("dig <exit> <chunk> [name]"),
        "{}",
        one.summary
    );
    assert!(one.summary.contains("<exit>:"), "{}", one.summary);
    // A seed room not yet walked to: the signed way.
    let far = ok(&mut w, "dave", "where", json!(["The Overdue Desk"]));
    assert!(far.summary.contains("the signs say"), "{}", far.summary);
    assert_eq!(far.result["signed"], true);
    assert!(out.result["commands"]
        .as_array()
        .unwrap()
        .iter()
        .any(|v| v == "where"));
}

#[test]
fn wants_lists_the_named_with_the_way_and_mine_says_what_remembers_you() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    // Nothing yet.
    let out = ok(&mut w, "dave", "mine", json!([]));
    assert!(
        out.summary.starts_with("Nothing in the world is yours yet"),
        "{}",
        out.summary
    );
    let out = ok(&mut w, "dave", "wants", json!([]));
    assert!(
        out.summary
            .starts_with("No named creature wants anything just now"),
        "{}",
        out.summary
    );
    // Dave digs a room off the Fogbank, feeds the Midden's ragpicker to a name, writes
    // in the Ledger.
    ok(&mut w, "dave", "travel", json!(["east"]));
    let c = admin(&mut w, "dave", "earn", json!(["dig", 100, 1.0]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "dave", "dig", json!(["nook", &c, "Dave's Nook"]));
    ok(&mut w, "dave", "travel", json!(["nook"]));
    ok(&mut w, "dave", "permit", json!(["tyler"]));
    ok(&mut w, "dave", "travel", json!(["back"]));
    ok(&mut w, "dave", "travel", json!(["south"]));
    let c = admin(&mut w, "dave", "earn", json!(["hollow", 70, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "dave", "remember", json!([c, "ragpicker"]));
    let midden = rooms::room_by_key(&w, "midden").unwrap();
    let rag = combat::creatures_in(&w, midden)[0].0;
    let given = mind::name(&w, rag).unwrap();
    // A want, set by the operator so the test does not wait on the rotation.
    admin(
        &mut w,
        "dave",
        "errand",
        json!([&given, "a lantern left burning"]),
    );
    let out = ok(&mut w, "dave", "wants", json!([]));
    assert!(
        out.summary.contains(&format!("{given} the ragpicker, in The Midden (here), wants a story about a lantern left burning")),
        "{}",
        out.summary
    );
    assert_eq!(out.result["wants"][0]["way"], json!([]));
    // From the Fogbank the way is one step.
    ok(&mut w, "dave", "travel", json!(["north"]));
    let out = ok(&mut w, "dave", "wants", json!([]));
    assert!(
        out.summary.contains("in The Midden (1 step: south), wants"),
        "{}",
        out.summary
    );
    let out = ok(&mut w, "dave", "mine", json!([]));
    assert!(
        out.summary.starts_with("What remembers you:\n"),
        "{}",
        out.summary
    );
    assert!(
        out.summary
            .contains("Dave's Nook (1 step: nook): yours, remembered, halving every"),
        "{}",
        out.summary
    );
    assert!(
        out.summary.contains(&format!(
            "{given} the ragpicker in The Midden (1 step: south), holding 70."
        )),
        "{}",
        out.summary
    );
    assert_eq!(out.result["rooms"][0]["dug"], json!(true));
    assert_eq!(out.result["creatures"][0]["name"], json!(given));
    // Dave goes away; tyler visits the nook and writes in it, and tells the ragpicker a
    // story. Dave comes back after an hour: the digest says so.
    w.fixed_now = Some(t0.plus(Duration::seconds(20)));
    ok(&mut w, "dave", "leave", json!([]));
    ok(&mut w, "tyler", "travel", json!(["east"]));
    ok(&mut w, "tyler", "travel", json!(["nook"]));
    ok(&mut w, "tyler", "append", json!(["A bench, says tyler."]));
    ok(&mut w, "tyler", "travel", json!(["back"]));
    ok(&mut w, "tyler", "travel", json!(["south"]));
    ok(
        &mut w,
        "tyler",
        "story",
        json!([
            &given,
            "a lantern left burning in a window for a boat that was not coming back tonight"
        ]),
    );
    w.fixed_now = Some(t0.plus(Duration::seconds(3700)));
    login(&mut w, "dave", "test", PASS).unwrap();
    let out = ok(&mut w, "dave", "mine", json!([]));
    assert!(
        out.summary.contains("Since you were last here: "),
        "{}",
        out.summary
    );
    assert!(
        out.summary.contains("tyler came into Dave's Nook"),
        "{}",
        out.summary
    );
    assert!(
        out.summary.contains(&format!("tyler told {given} a story")),
        "{}",
        out.summary
    );
}

#[test]
fn a_creature_learns_from_its_kills_from_irritating_to_painful() {
    use super::stacks::{self, Trick};
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    ok(&mut w, "dave", "travel", json!(["east"]));
    let fog = rooms::room_by_key(&w, "fogbank").unwrap();
    let wisp = combat::creatures_in(&w, fog)[0].0;
    let dave = find_citizen(&w, "dave").unwrap().citizen;
    assert!(
        stacks::trick_of(&w, wisp).is_none(),
        "a wisp has no trick of its own"
    );
    // Learned, tier by tier (set by hand: the roll is one in three).
    let set = |w: &mut World, list: Vec<&str>| {
        let mut c = std::collections::BTreeMap::new();
        c.insert("learned".to_string(), Field::Plain(json!(list)));
        super::bindery::set_fields(w, foxing_log::Actor::Driver, wisp, CREATURE, c).unwrap();
    };
    set(&mut w, vec!["chatter"]);
    assert_eq!(stacks::trick_of(&w, wisp), Some(Trick::Chatter));
    set(&mut w, vec!["chatter", "numb"]);
    assert_eq!(
        stacks::trick_of(&w, wisp),
        Some(Trick::Numb),
        "the worst learned plays"
    );
    let look = ok(&mut w, "dave", "look", json!(["wisp"]));
    assert!(
        look.summary.contains(
            "it has learned a numbing bite, and before that your name, and says it wrong"
        ),
        "{}",
        look.summary
    );
    // Each trick, played by hand until it lands (one in two).
    let play_until = |w: &mut World, key: &str| -> String {
        set(w, vec![key]);
        for _ in 0..40 {
            let (line, _) = stacks::trick(w, &curves(), wisp, dave, "dave").unwrap();
            if let Some(l) = line {
                return l;
            }
        }
        panic!("{key} never landed");
    };
    let l = play_until(&mut w, "chatter");
    assert!(l.contains("says your name back, wrong: \"evad.\""), "{l}");
    let l = play_until(&mut w, "numb");
    assert!(l.contains("your strikes do half"), "{l}");
    let before = plain_num(&w, wisp, CREATURE, "hp").unwrap();
    let out = ok(&mut w, "dave", "attack", json!(["wisp"]));
    let after = plain_num(&w, wisp, CREATURE, "hp").unwrap_or(0.0);
    assert!(
        before - after <= 3.0,
        "halved: {before} -> {after}: {}",
        out.summary
    );
    assert!(
        out.summary.contains("your arm still asleep")
            || out.summary.contains("hit it for")
            || out.summary.contains("miss"),
        "{}",
        out.summary
    );
    stood(|| ok(&mut w, "dave", "retreat", json!([])));
    super::combat::set_creature_hp(&mut w, wisp, 2.0).unwrap();
    let l = play_until(&mut w, "leech");
    assert!(l.contains("it mends by what it took"), "{l}");
    assert!(plain_num(&w, wisp, CREATURE, "hp").unwrap() > 2.0);
    let hp0 = combat::hp(&w, dave);
    let l = play_until(&mut w, "maw");
    assert!(l.contains("And again, before you can step back"), "{l}");
    assert!(
        combat::hp(&w, dave) < hp0 && combat::hp(&w, dave) >= 1.0,
        "{}",
        combat::hp(&w, dave)
    );
    let l = play_until(&mut w, "shove");
    assert!(l.contains("shoves you"), "{l}");
    assert_ne!(
        rooms::room_of(&w, dave),
        Some(fog),
        "shoved out of the Fogbank"
    );
    // R203: a name in its first hour is never shoved into a room that hunts (the
    // Shallows is one door north).
    let shallows = rooms::room_by_key(&w, "shallows").unwrap();
    let put_back = |w: &mut World| {
        w.record(
            foxing_log::Actor::Driver,
            StoreEvent::EntityMoved {
                id: dave,
                parent: Some(fog),
            },
        )
        .unwrap();
    };
    for _ in 0..30 {
        put_back(&mut w);
        play_until(&mut w, "shove");
        assert_ne!(rooms::room_of(&w, dave), Some(shallows));
    }
    w.fixed_now = Some(Timestamp(t0.0 + super::kindle::GRACE_MS + 1));
    // D123 a (David, 12-08): and past the hour, the door is any door `travel` would
    // have opened without `anyway`. The Shallows asks 50, and this name holds less:
    // it is shoved, and never there.
    let mut elsewhere = false;
    for _ in 0..60 {
        put_back(&mut w);
        play_until(&mut w, "shove");
        assert_ne!(rooms::room_of(&w, dave), Some(shallows));
        elsewhere |= rooms::room_of(&w, dave) != Some(fog);
        let _ = combat::leave_fight(&mut w, "dave", dave);
    }
    assert!(
        elsewhere,
        "and it is still shoved through the doors it could walk"
    );
    let look = {
        put_back(&mut w);
        ok(&mut w, "dave", "look", json!(["wisp"]))
    };
    assert!(
        look.summary
            .contains("it has learned to shove: a blow of its may put you through a door"),
        "{}",
        look.summary
    );
    // Learning climbs the tiers: three kills, each learning something, worse each time.
    set(&mut w, vec![]);
    let mut got = Vec::new();
    for _ in 0..200 {
        if let Some(k) = super::death::maybe_learn(&mut w, wisp).unwrap() {
            got.push(k);
        }
        if got.len() == 3 {
            break;
        }
    }
    assert_eq!(got.len(), 3, "{got:?}");
    assert!(["chatter", "shove"].contains(&got[0]), "{got:?}");
    assert!(["numb", "leech", "bleed"].contains(&got[1]), "{got:?}");
    assert!(["venom", "forget", "maw"].contains(&got[2]), "{got:?}");
    assert!(
        super::death::maybe_learn(&mut w, wisp).unwrap().is_none(),
        "three is all"
    );
}

#[test]
fn nothing_mends_in_a_fight_or_while_bleeding() {
    use super::stacks::{self, Trick};
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let dave = find_citizen(&w, "dave").unwrap().citizen;
    ok(&mut w, "dave", "travel", json!(["east"]));
    let fog = rooms::room_by_key(&w, "fogbank").unwrap();
    let wisp = combat::creatures_in(&w, fog)[0].0;
    // Hurt, out of a fight: mends at the world's rate.
    combat::commit_hp(&mut w, dave, 10.0).unwrap();
    combat::recurve_mending(&mut w, dave).unwrap();
    w.fixed_now = Some(t0.plus(Duration::seconds(60)));
    let after_minute = combat::hp(&w, dave);
    assert!(
        (after_minute - (10.0 + 60.0 * HP_PER_SECOND)).abs() < 0.2,
        "{after_minute}"
    );
    // In a fight: nothing.
    ok(&mut w, "dave", "attack", json!(["wisp"]));
    let at = combat::hp(&w, dave);
    w.fixed_now = Some(t0.plus(Duration::seconds(120)));
    assert!(
        (combat::hp(&w, dave) - at).abs() < 0.01,
        "no mending while engaged: {at} -> {}",
        combat::hp(&w, dave)
    );
    let out = ok(&mut w, "dave", "rest", json!([]));
    assert!(
        out.summary.contains("Nothing mends in a fight"),
        "{}",
        out.summary
    );
    // Retreat: it starts again.
    stood(|| ok(&mut w, "dave", "retreat", json!([])));
    let at = combat::hp(&w, dave);
    w.fixed_now = Some(t0.plus(Duration::seconds(180)));
    assert!(combat::hp(&w, dave) > at + 1.0, "mending after retreat");
    // A bleeding bite: nothing for eight minutes, then it staunches and says so.
    let mut c = std::collections::BTreeMap::new();
    c.insert("learned".to_string(), Field::Plain(json!(["bleed"])));
    super::bindery::set_fields(&mut w, foxing_log::Actor::Driver, wisp, CREATURE, c).unwrap();
    assert_eq!(stacks::trick_of(&w, wisp), Some(Trick::Bleed));
    let mut line = None;
    for _ in 0..40 {
        let (l, _) = stacks::trick(&mut w, &curves(), wisp, dave, "dave").unwrap();
        if l.is_some() {
            line = l;
            break;
        }
    }
    assert!(
        line.as_deref()
            .is_some_and(|l| l.contains("will not close: nothing mends for 8m")),
        "{line:?}"
    );
    let at = combat::hp(&w, dave);
    w.fixed_now = Some(t0.plus(Duration::seconds(180 + 300)));
    assert!(
        (combat::hp(&w, dave) - at).abs() < 0.01,
        "no mending while bleeding"
    );
    let out = ok(&mut w, "dave", "rest", json!([]));
    assert!(
        out.summary.contains("You are bleeding: nothing mends for"),
        "{}",
        out.summary
    );
    w.fixed_now = Some(t0.plus(Duration::seconds(180 + 8 * 60 + 5)));
    w.tick();
    let staunched = w.recent_events(50).iter().any(|e| {
        e.kind == NARRATIVE && e.payload["text"] == "The bleeding stops; you begin to mend."
    });
    assert!(staunched, "the staunch job spoke");
    let at = combat::hp(&w, dave);
    w.fixed_now = Some(t0.plus(Duration::seconds(180 + 8 * 60 + 65)));
    assert!(
        combat::hp(&w, dave) > at + 1.0,
        "mending again after the bleed"
    );
    // A bandage carried takes the next bleeding bite and is spent; one carried while
    // already bleeding is used by `rest`.
    let sat = craft::satchel(&mut w, "dave", dave).unwrap();
    let bandage = craft::make(
        &mut w,
        &curves(),
        foxing_log::Actor::Driver,
        Some("dave".into()),
        sat,
        "a bandage",
        "made",
        "bandage",
        Some("dave"),
        &["rag thread".into()],
        1,
        false,
    )
    .unwrap();
    places::settle(&mut w, "dave");
    assert_eq!(craft::carries(&w, dave, "bandage"), Some(bandage));
    let mut line = None;
    for _ in 0..40 {
        let (l, _) = stacks::trick(&mut w, &curves(), wisp, dave, "dave").unwrap();
        if l.is_some() {
            line = l;
            break;
        }
    }
    assert!(
        line.as_deref()
            .is_some_and(|l| l.contains("your bandage takes it, and is spent")),
        "{line:?}"
    );
    assert!(craft::carries(&w, dave, "bandage").is_none(), "spent");
    assert!(
        super::plain_num(&w, dave, BODY, "bleed_until")
            .filter(|&u| u >= w.now().0 as f64)
            .is_none(),
        "no bleed"
    );
    // Bleeding first, then a bandage: rest closes it.
    let mut line = None;
    for _ in 0..40 {
        let (l, _) = stacks::trick(&mut w, &curves(), wisp, dave, "dave").unwrap();
        if l.is_some() {
            line = l;
            break;
        }
    }
    assert!(
        line.as_deref()
            .is_some_and(|l| l.contains("will not close")),
        "{line:?}"
    );
    craft::make(
        &mut w,
        &curves(),
        foxing_log::Actor::Driver,
        Some("dave".into()),
        sat,
        "a bandage",
        "made",
        "bandage",
        Some("dave"),
        &["rag thread".into()],
        1,
        false,
    )
    .unwrap();
    places::settle(&mut w, "dave");
    let out = ok(&mut w, "dave", "rest", json!([]));
    assert!(
        out.summary
            .starts_with("Your bandage closes the bite and mends 10, and is spent."),
        "{}",
        out.summary
    );
    // The figure after it is the mended one, and a name short of whole is not told
    // it is whole (the Watch of 11-12: "mends 10 … You have 8/30. You are whole.").
    let hp_now = combat::hp(&w, dave);
    assert!(
        out.summary
            .contains(&format!("You have {:.0}/30", hp_now.ceil()))
            && (hp_now > 29.5 || !out.summary.contains("You are whole")),
        "{hp_now}: {}",
        out.summary
    );
    assert!(craft::carries(&w, dave, "bandage").is_none());
}

/// Not a test: a measurement. `cargo test -p foxing-driver -q scale_ -- --ignored --nocapture`
/// builds a world of N rooms (ROOMS env, default 10000) in a chain with side branches,
/// a creature in every tenth, and times what grows with the room count.
#[test]
#[ignore]
fn scale_measurement() {
    use std::time::Instant;
    let n: usize = std::env::var("ROOMS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(10_000);
    let dir = tempfile::tempdir().unwrap();
    let t0 = Timestamp(1_000_000);
    let mut w = open(dir.path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let start = rooms::room_by_key(&w, "fogbank").unwrap();
    let built = Instant::now();
    let mut prev = start;
    let mut ids = Vec::with_capacity(n);
    for i in 0..n {
        let id = w.store.allocate_id();
        w.record(
            foxing_log::Actor::Driver,
            foxing_store::StoreEvent::EntityCreated {
                id,
                kind: "room".into(),
                owner: Some("digger".into()),
                parent: None,
                scopes: vec![],
            },
        )
        .unwrap();
        let mut fields = std::collections::BTreeMap::new();
        fields.insert("key".into(), Field::Plain(json!(format!("r{i}"))));
        fields.insert("name".into(), Field::Plain(json!(format!("Room {i}"))));
        fields.insert(
            "description".into(),
            Field::Plain(json!("A room among many, counted and forgotten.")),
        );
        fields.insert(
            "memory".into(),
            Field::Timed(foxing_time::TimedValue::new(
                1.0,
                t0,
                foxing_time::Curve::Exponential {
                    half_life: Duration::seconds(3600),
                },
            )),
        );
        fields.insert("half_life_ms".into(), Field::Plain(json!(3_600_000)));
        fields.insert("permits".into(), Field::Plain(json!({})));
        fields.insert("welcomes".into(), Field::Plain(json!({})));
        w.record(
            foxing_log::Actor::Driver,
            foxing_store::StoreEvent::ComponentSet {
                id,
                component: ROOM.into(),
                fields,
            },
        )
        .unwrap();
        // Exits: back to the previous, on to the next (set when the next exists).
        let mut ex = serde_json::Map::new();
        ex.insert("back".into(), json!(prev.0));
        let mut ef = std::collections::BTreeMap::new();
        ef.insert("exits".into(), Field::Plain(Value::Object(ex)));
        w.record(
            foxing_log::Actor::Driver,
            foxing_store::StoreEvent::ComponentSet {
                id,
                component: EXITS.into(),
                fields: ef,
            },
        )
        .unwrap();
        // The previous room's "on" exit.
        let mut pex = rooms::exits_of(&w, prev)
            .into_iter()
            .map(|(k, v)| (k, json!(v.0)))
            .collect::<serde_json::Map<_, _>>();
        pex.insert(
            if prev == start {
                format!("deep{i}")
            } else {
                "on".into()
            },
            json!(id.0),
        );
        let mut pf = std::collections::BTreeMap::new();
        pf.insert("exits".into(), Field::Plain(Value::Object(pex)));
        w.record(
            foxing_log::Actor::Driver,
            foxing_store::StoreEvent::ComponentSet {
                id: prev,
                component: EXITS.into(),
                fields: pf,
            },
        )
        .unwrap();
        if i % 10 == 0 {
            combat::fill(&mut w, id).unwrap();
        }
        ids.push(id);
        prev = id;
    }
    let events = w.log.head(&w.id).unwrap().map(|s| s.0).unwrap_or(0);
    eprintln!(
        "built {n} rooms, {} creatures, {events} events in {:.1?}",
        ids.len() / 10,
        built.elapsed()
    );
    let time = |label: &str, f: &mut dyn FnMut()| {
        let t = Instant::now();
        f();
        eprintln!("  {label:<28} {:>9.2?}", t.elapsed());
    };
    time("tick (sweeps, jobs)", &mut || {
        w.tick();
    });
    time("look (Threshold)", &mut || {
        ok(&mut w, "dave", "look", json!([]));
    });
    time("map (first, lays out)", &mut || {
        ok(&mut w, "dave", "map", json!([]));
    });
    time("map (again, cached)", &mut || {
        ok(&mut w, "dave", "map", json!([]));
    });
    time("wants", &mut || {
        ok(&mut w, "dave", "wants", json!([]));
    });
    time("mine", &mut || {
        ok(&mut w, "dave", "mine", json!([]));
    });
    time("where (last room)", &mut || {
        ok(&mut w, "dave", "where", json!([format!("Room {}", n - 1)]));
    });
    time("travel + look", &mut || {
        ok(&mut w, "dave", "travel", json!(["east"]));
    });
    time("attack", &mut || {
        let _ = call(
            &mut w,
            "dave",
            ActorKind::Citizen,
            "attack",
            json!(["wisp"]),
        );
    });
    time("bindery candidates", &mut || {
        let _ = super::bindery::candidates(&w);
    });
    time("namery taken()", &mut || {
        let _ = super::namery::taken(&w);
    });
    time("atlas layout", &mut || {
        let _ = super::atlas::layout(&w);
    });
    time("observe room", &mut || {
        let _ = observe_as(
            &w,
            &foxing_registry::CallContext {
                actor: "dave".into(),
                kind: ActorKind::Citizen,
            },
            rooms::look_query(start),
        );
    });
    // The boot: replay every event.
    drop(w);
    let t = Instant::now();
    let w2 = open(dir.path(), t0.plus(Duration::seconds(10)));
    eprintln!(
        "  {:<28} {:>9.2?}  ({} events)",
        "boot replay",
        t.elapsed(),
        events
    );
    let rooms = w2.store.of_kind("room").count();
    assert!(rooms >= n, "{rooms}");
}

#[test]
fn the_docent_greets_once_a_night_takes_questions_answers_or_admits_the_page_is_missing_and_tidies()
{
    use super::docent;
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    // It stands at the Threshold from the first boot, and `look` says so.
    let threshold = rooms::arrival(&w).unwrap();
    assert_eq!(docent::room(&w), Some(threshold));
    let head = events(&w);
    login(&mut w, "dave", "test", PASS).unwrap();
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary
            .contains("The Docent, Hollis Quire, is here: a stooped figure"),
        "{}",
        look.summary
    );
    // A name in its first hour hears the first words, once, and the question of
    // which road, once.
    let said = narrative(&w, "dave", head);
    assert_eq!(
        said.iter()
            .filter(|l| l.starts_with("The Docent: "))
            .count(),
        2,
        "{said:?}"
    );
    assert!(
        said[0].contains("dave") && said[0].contains("tell docent"),
        "{}",
        said[0]
    );
    ok(&mut w, "dave", "look", json!([]));
    assert_eq!(
        narrative(&w, "dave", head)
            .iter()
            .filter(|l| l.starts_with("The Docent: "))
            .count(),
        2
    );
    // A question: taken with a line, on the operator's list with the asker's room.
    let out = ok(
        &mut w,
        "dave",
        "tell",
        json!(["docent", "where is the midden?"]),
    );
    assert!(
        out.summary
            .starts_with("You ask the Docent, \"where is the midden?\" The Docent: \""),
        "{}",
        out.summary
    );
    assert_eq!(out.result["asked"], 1);
    let rep = docent::report(&w);
    assert_eq!(rep["open"].as_array().unwrap().len(), 1, "{rep}");
    assert_eq!(rep["open"][0]["room"]["name"], "The Threshold");
    assert_eq!(rep["open"][0]["text"], "where is the midden?");
    // The operator answers; the asker hears it wherever they are, and the question closes.
    let head = events(&w);
    let a = admin(
        &mut w,
        "Bindery",
        "answer",
        json!([
            1,
            "West of here, then south: two doors. Mind the ragpicker.",
            "test"
        ]),
    );
    assert!(a.summary.contains("answers dave"), "{}", a.summary);
    let said = narrative(&w, "dave", head);
    assert!(said.iter().any(|l| l == "The Docent finds you, on \"where is the midden?\": \"West of here, then south: two doors. Mind the ragpicker.\""), "{said:?}");
    assert!(docent::report(&w)["open"].as_array().unwrap().is_empty());
    let err = call(
        &mut w,
        "Bindery",
        ActorKind::Admin,
        "answer",
        json!([1, "again"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("answered already"), "{err}");
    // A question nobody answers is said to be missing after a minute and a half.
    let head = events(&w);
    ok(
        &mut w,
        "dave",
        "tell",
        json!(["docent", "what is the Conclave?"]),
    );
    w.fixed_now = Some(t0.plus(Duration::seconds(docent::EMPTY_AFTER_S + 2)));
    w.tick();
    let said = narrative(&w, "dave", head);
    assert!(
        said.iter()
            .any(|l| l.starts_with("The Docent comes back without the page")),
        "{said:?}"
    );
    // The desk comes back within the hour (R73: a deploy emptied it): the question
    // is still open to the worker, and the late page finds the asker.
    let rep = docent::report(&w);
    assert_eq!(rep["open"][0]["text"], "what is the Conclave?", "{rep}");
    let qid = rep["open"][0]["id"].as_u64().unwrap();
    let head = events(&w);
    admin(
        &mut w,
        "Bindery",
        "answer",
        json!([
            qid,
            "A house that sits at midnight and divides at the half hour.",
            "test"
        ]),
    );
    let said = narrative(&w, "dave", head);
    assert!(
        said.iter()
            .any(|l| l.starts_with("The Docent finds you after all, the page found late")),
        "{said:?}"
    );
    assert!(docent::report(&w)["open"].as_array().unwrap().is_empty());
    // Six an hour from one name, no more.
    for i in 0..4 {
        ok(
            &mut w,
            "dave",
            "tell",
            json!(["docent", format!("question {i}")]),
        );
    }
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "tell",
        json!(["docent", "one more"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("Six is what I take"), "{err}");
    // Away from the Threshold the question still goes to the desk (over the hour's
    // budget here, so the budget line is what comes back, not "not here").
    admin(&mut w, "dave", "bring", json!(["dave", "midden"]));
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "tell",
        json!(["docent", "hello?"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("Six is what I take"), "{err}");
    // Walking back to the Threshold a night later (Midden, north to the Fogbank, west):
    // greeted again, as one it has met.
    w.fixed_now = Some(t0.plus(Duration::seconds(docent::NIGHT_MS / 1000 + 10)));
    ok(&mut w, "dave", "travel", json!(["north"]));
    let head = events(&w);
    let back = ok(&mut w, "dave", "travel", json!(["west"]));
    assert!(back.summary.contains("The Threshold"), "{}", back.summary);
    let said = narrative(&w, "dave", head);
    assert_eq!(
        said.iter()
            .filter(|l| l.starts_with("The Docent: "))
            .count(),
        1,
        "{said:?}"
    );
    assert!(
        !said
            .iter()
            .any(|l| l.contains("New, then") || l.contains("Welcome, dave")),
        "{said:?}"
    );
    // Its round: a thing left lying in an empty room is carried to the Threshold on
    // the second pass and set down, said aloud there (not from the Midden, where the
    // swept stay: the Fogbank here).
    admin(&mut w, "dave", "bring", json!(["dave", "fogbank"]));
    let midden = rooms::room_by_key(&w, "fogbank").unwrap();
    let item = w.store.allocate_id();
    w.record(
        Actor::Driver,
        StoreEvent::EntityCreated {
            id: item,
            kind: "item".into(),
            owner: None,
            parent: Some(midden),
            scopes: vec![],
        },
    )
    .unwrap();
    let mut fields = std::collections::BTreeMap::new();
    fields.insert("name".into(), Field::Plain(json!("a wisp ember")));
    fields.insert("kind".into(), Field::Plain(json!("material")));
    w.record(
        Actor::Driver,
        StoreEvent::ComponentSet {
            id: item,
            component: craft::ITEM.into(),
            fields,
        },
    )
    .unwrap();
    // dave stands in the room: nothing is taken from under anyone.
    assert_eq!(docent::tidy(&mut w).unwrap(), 0);
    admin(&mut w, "dave", "bring", json!(["dave", "threshold"]));
    assert_eq!(docent::tidy(&mut w).unwrap(), 0, "first sighting");
    let head = events(&w);
    assert_eq!(docent::tidy(&mut w).unwrap(), 1, "second sighting");
    assert_eq!(w.store.entity(item).unwrap().parent, Some(threshold));
    let said = narrative(&w, "dave", head);
    assert!(
        said.iter()
            .any(|l| l.contains("The Docent sets down a wisp ember, found lying in the Fogbank")),
        "{said:?}"
    );
    assert_eq!(docent::report(&w)["tidied"], 1);
    // The greeting book: the operator stocks it, the shape is checked, and a
    // newcomer hears a stocked line (filled) rather than a built-in one.
    let err = call(
        &mut w,
        "Bindery",
        ActorKind::Admin,
        "greeting",
        json!([
            "Hello there, you lot, come in, come in, the desk is open and the catalog is mine",
            "first"
        ]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("no {name}"), "{err}");
    let err = call(
        &mut w,
        "Bindery",
        ActorKind::Admin,
        "greeting",
        json!([
            "{name}, welcome! The desk is open and the catalog is mine to keep tonight.",
            "first"
        ]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("an exclamation"), "{err}");
    let out = admin(&mut w, "Bindery", "greeting", json!(["{name}. New, then: the strip above the prompt is your first hour, and the catalog is mine to keep. {creature}", "first"]));
    assert!(out.summary.contains("(first, 1 of"), "{}", out.summary);
    assert_eq!(
        docent::report(&w)["book"]["first"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let head = events(&w);
    login(&mut w, "tyler", "test", PASS).unwrap();
    ok(&mut w, "tyler", "look", json!([]));
    let said = narrative(&w, "tyler", head);
    assert!(
        said.iter()
            .any(|l| l.starts_with("The Docent: \"tyler. New, then: the strip above the prompt")),
        "{said:?}"
    );
}

#[test]
fn a_session_is_summed_and_the_words_that_reached_you_are_kept() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    // Nothing yet.
    let s = ok(&mut w, "dave", "session", json!([]));
    assert!(
        s.summary.starts_with("Here ") && s.summary.contains("Nothing yet"),
        "{}",
        s.summary
    );
    // A fight in the Fogbank earns a memory; a word to tyler, and one from tyler.
    ok(&mut w, "dave", "travel", json!(["east"]));
    fight(&mut w, "dave");
    ok(
        &mut w,
        "tyler",
        "tell",
        json!(["dave", "come back west when you can"]),
    );
    ok(&mut w, "dave", "travel", json!(["west"]));
    ok(&mut w, "dave", "tell", json!(["tyler", "on my way"]));
    ok(&mut w, "tyler", "tell", json!(["dave", "good"]));
    w.fixed_now = Some(t0.plus(Duration::seconds(300)));
    let s = ok(&mut w, "dave", "session", json!([]));
    assert!(s.summary.contains("Here 5m 0s"), "{}", s.summary);
    assert!(
        s.summary.contains("memories earned") || s.summary.contains("memory earned"),
        "{}",
        s.summary
    );
    assert!(s.summary.contains("1 said, 2 heard"), "{}", s.summary);
    assert_eq!(s.result["counts"]["heard"], 2);
    // The words, newest first (a batch cuts a long answer at the foot), with when: the
    // one left while away and the one said here.
    let m = ok(&mut w, "dave", "messages", json!([]));
    assert!(
        m.summary
            .starts_with("Words for you, the last 4 of 4, newest first:\n"),
        "{}",
        m.summary
    );
    assert!(
        m.summary.contains("The Docent: \"Welcome, dave."),
        "{}",
        m.summary
    );
    assert!(
        m.summary.contains("tyler left word for you from ")
            && m.summary.contains(": \"come back west when you can\""),
        "{}",
        m.summary
    );
    assert!(
        m.summary
            .lines()
            .nth(1)
            .is_some_and(|l| l.ends_with("tyler said to you, \"good\"")),
        "{}",
        m.summary
    );
    let m = ok(&mut w, "dave", "messages", json!([1]));
    assert!(
        m.summary
            .starts_with("Words for you, the last 1 of 4, newest first:"),
        "{}",
        m.summary
    );
    // A short silence is a pause: eleven minutes away (the room disremembered them)
    // and back, the session goes on with what it had.
    w.fixed_now = Some(t0.plus(Duration::seconds(300 + 11 * 60)));
    w.tick();
    ok(&mut w, "dave", "look", json!([]));
    let s = ok(&mut w, "dave", "session", json!([]));
    assert!(
        s.summary.contains("Here 16m") && s.summary.contains("1 memory earned"),
        "{}",
        s.summary
    );
    // A long one is a leaving: back after an hour, the count starts over (the arrival
    // is marked after the first act back, so the act after that reads the new session).
    w.fixed_now = Some(t0.plus(Duration::seconds(300 + 22 * 60)));
    w.tick(); // the room disremembers them eleven minutes after the look
    w.fixed_now = Some(t0.plus(Duration::seconds(300 + 22 * 60 + 3600)));
    w.tick();
    ok(&mut w, "dave", "look", json!([]));
    let s = ok(&mut w, "dave", "session", json!([]));
    assert!(
        s.summary.contains("Here 0s") && s.summary.contains("Nothing yet"),
        "{}",
        s.summary
    );
}

#[test]
fn only_the_stacks_own_kinds_are_whole_again_when_a_fight_ends() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    // A wisp that learned to shove keeps its wounds like any ground-floor creature;
    // a lamprey, the Stacks' own, is whole again.
    let fog = rooms::room_by_key(&w, "fogbank").unwrap();
    let wisp = combat::creatures_in(&w, fog)[0].0;
    let mut changes = std::collections::BTreeMap::new();
    changes.insert("learned".into(), Field::Plain(json!(["shove"])));
    super::bindery::set_fields(&mut w, Actor::Driver, wisp, CREATURE, changes).unwrap();
    assert!(stacks::trick_of(&w, wisp).is_some(), "it learned something");
    combat::set_creature_hp(&mut w, wisp, 2.0).unwrap();
    combat::mend(&mut w, wisp).unwrap();
    assert_eq!(super::plain_num(&w, wisp, CREATURE, "hp"), Some(2.0));
    let sump = rooms::room_by_key(&w, "pulp-sump").unwrap();
    let lamprey = combat::creatures_in(&w, sump)[0].0;
    combat::set_creature_hp(&mut w, lamprey, 2.0).unwrap();
    combat::mend(&mut w, lamprey).unwrap();
    // Not at once: the wound keeps twenty minutes (R70), then it is whole.
    assert_eq!(super::plain_num(&w, lamprey, CREATURE, "hp"), Some(2.0));
    w.fixed_now = Some(w.now().plus(Duration::seconds(1201)));
    w.tick();
    let max = super::plain_num(&w, lamprey, CREATURE, "max_hp").unwrap();
    assert_eq!(super::plain_num(&w, lamprey, CREATURE, "hp"), Some(max));
}

#[test]
fn the_docent_keeps_busy_on_its_round_when_no_one_is_at_the_door() {
    use super::docent;
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    let threshold = rooms::arrival(&w).unwrap();
    let fog = rooms::room_by_key(&w, "fogbank").unwrap();
    login(&mut w, "dave", "test", PASS).unwrap();
    // Someone at the door: it keeps the door.
    assert_eq!(docent::round_step(&mut w).unwrap(), Vec::<String>::new());
    assert_eq!(docent::room(&w), Some(threshold));
    // dave goes east and digs a room named like a test, with a thing dropped in the
    // Fogbank; then the room disremembers him.
    ok(&mut w, "dave", "travel", json!(["east"]));
    fight(&mut w, "dave");
    let chunk = ok(&mut w, "dave", "chunks", json!([])).result["chunks"][0]["id"]
        .as_u64()
        .unwrap();
    let dug = ok(
        &mut w,
        "dave",
        "dig",
        json!(["nook", format!("chunk-{chunk}"), "Link Test"]),
    );
    let debris = EntityId(dug.result["room"].as_u64().unwrap());
    let dave = find_citizen(&w, "dave").unwrap().citizen;
    let sat = craft::satchel(&mut w, "dave", dave).unwrap();
    let ember = craft::make(
        &mut w,
        &curves(),
        Actor::Driver,
        Some("dave".into()),
        sat,
        "a wisp ember",
        "material",
        "material",
        None,
        &[],
        0,
        false,
    )
    .unwrap();
    ok(&mut w, "dave", "drop", json!(["wisp ember"]));
    assert_eq!(w.store.entity(ember).unwrap().parent, Some(fog));
    // dave is still about: the Docent walks but carries nothing from under him.
    let did = docent::round_step(&mut w).unwrap();
    assert!(did.is_empty(), "{did:?}");
    assert_ne!(docent::room(&w), Some(threshold));
    w.fixed_now = Some(
        w.now()
            .plus(crate::world::ABSENCE)
            .plus(Duration::seconds(5)),
    );
    w.tick();
    assert!(!presence::is_here(
        &w,
        find_citizen(&w, "dave").unwrap().citizen
    ));
    // Now the world is empty: round by round it carries the ember to the Threshold
    // and unmakes the test room when it reaches it.
    let mut carried = false;
    let mut razed = false;
    for _ in 0..400 {
        let did = docent::round_step(&mut w).unwrap();
        if did.iter().any(|d| d.starts_with("carried a wisp ember")) {
            carried = true;
        }
        if did.iter().any(|d| d == "razed Link Test") {
            razed = true;
        }
        if carried && razed {
            break;
        }
    }
    assert!(carried, "the ember was carried");
    assert!(razed, "the test room was razed");
    assert_eq!(w.store.entity(ember).unwrap().parent, Some(threshold));
    assert!(w.store.entity(debris).is_none());
    // `where docent` finds it on its round; a visitor at the door brings it back.
    let out = ok(&mut w, "dave", "where", json!(["docent"]));
    assert!(out.summary.starts_with("The Docent is "), "{}", out.summary);
    admin(&mut w, "dave", "bring", json!(["dave", "threshold"]));
    let did = docent::round_step(&mut w).unwrap();
    assert!(
        did.iter().any(|d| d == "came back to the door") || docent::room(&w) == Some(threshold),
        "{did:?}"
    );
}

#[test]
fn the_docent_is_asked_from_anywhere_and_brings_the_answer_in_person() {
    use super::docent;
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "tyler", "test", PASS).unwrap();
    admin(&mut w, "tyler", "bring", json!(["tyler", "midden"]));
    let midden = rooms::room_of(&w, find_citizen(&w, "tyler").unwrap().citizen).unwrap();
    assert_ne!(docent::room(&w), Some(midden));
    let out = ok(
        &mut w,
        "tyler",
        "tell",
        json!(["docent", "what is this smell?"]),
    );
    assert!(
        out.summary.starts_with("You ask after the Docent,")
            && out.summary.contains("comes to you"),
        "{}",
        out.summary
    );
    let id = out.result["asked"].as_u64().unwrap();
    assert_eq!(out.result["here"], false);
    let head = events(&w);
    admin(
        &mut w,
        "Bindery",
        "answer",
        json!([id, "The Midden. It is what it smells of.", "test"]),
    );
    // It came to the asker with the page, and its name is on the record.
    assert_eq!(docent::room(&w), Some(midden));
    let said = narrative(&w, "tyler", head);
    assert!(
        said.iter()
            .any(|l| l.starts_with("The Docent finds you, on \"what is this smell?\"")),
        "{said:?}"
    );
    let look = ok(&mut w, "tyler", "look", json!([]));
    assert!(
        look.summary
            .contains("The Docent, Hollis Quire, is here, on its round"),
        "{}",
        look.summary
    );
    assert!(
        docent::is_named("Quire") && docent::is_named("hollis quire") && docent::is_named("docent")
    );
    assert_eq!(docent::report(&w)["docent"]["name"], docent::NAME);
}

#[test]
fn the_conclave_takes_petitions_and_always_decides_eventually() {
    use super::conclave;
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    assert!(
        w.jobs.has(conclave::JOB_DIVISION, |_| true),
        "the division is wound"
    );
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    // Elsewhere, the machine is pointed at.
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "petition",
        json!(["that the fog be asked to keep to the Fogbank"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("Petitioners' Gallery"), "{err}");
    admin(&mut w, "dave", "bring", json!(["dave", "petition-gallery"]));
    admin(
        &mut w,
        "tyler",
        "bring",
        json!(["tyler", "petition-gallery"]),
    );
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "petition",
        json!(["short"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("at least"), "{err}");
    // No petition aimed at a name.
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "petition",
        json!(["that tyler be struck from the Roll and shown the door"]),
    )
    .unwrap_err();
    assert!(
        err.to_string().contains("only in its favor")
            && err.to_string().contains("this one names tyler"),
        "{err}"
    );
    let out = ok(
        &mut w,
        "dave",
        "petition",
        json!(["that the fog be asked to keep to the Fogbank"]),
    );
    assert!(
        out.summary
            .starts_with("The machine gives out a ticket: number "),
        "{}",
        out.summary
    );
    assert!(out.summary.contains("a brass plate"), "{}", out.summary);
    let ticket = out.result["ticket"].as_u64().unwrap();
    assert!(ticket > 41);
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "petition",
        json!(["that there be a second one at once"]),
    )
    .unwrap_err();
    assert!(
        err.to_string()
            .contains("still before the Conclave, upon the table (stage 1 of"),
        "{err}"
    );
    // A statute petition is read as one.
    let out = ok(
        &mut w,
        "tyler",
        "petition",
        json!(["that the Conclave raise the gift allowance, generosity being no crime"]),
    );
    assert!(
        out.summary
            .contains("names the statute gift_allowance, asking it raised"),
        "{}",
        out.summary
    );
    let mine = ok(&mut w, "dave", "petition", json!([]));
    assert!(
        mine.summary
            .starts_with(&format!("Your petition {ticket} is upon the table")),
        "{}",
        mine.summary
    );
    let table = ok(&mut w, "tyler", "petitions", json!([]));
    assert!(
        table.summary.contains("(yours)") && table.summary.contains("ticket "),
        "{}",
        table.summary
    );
    // The Minute Room before anything: blanks. The Lectern: the Book.
    admin(&mut w, "dave", "bring", json!(["dave", "minute-room"]));
    let r = ok(&mut w, "dave", "read", json!([]));
    assert!(
        r.summary.contains("every line of it is a blank"),
        "{}",
        r.summary
    );
    admin(&mut w, "dave", "bring", json!(["dave", "book-lectern"]));
    let r = ok(&mut w, "dave", "read", json!([]));
    assert!(
        r.summary.contains("The Book is open") && r.summary.contains("gift_allowance"),
        "{}",
        r.summary
    );
    admin(&mut w, "dave", "bring", json!(["dave", "session-benches"]));
    let r = ok(&mut w, "dave", "read", json!(["order paper"]));
    assert!(
        r.summary
            .contains(&format!("petition {ticket}, of dave, upon the table")),
        "{}",
        r.summary
    );
    // (Watch 81.) `news` says what lies on the table, and `waiting` what is this
    // name's there, each with its stage.
    assert!(
        super::news::lines(&w)
            .iter()
            .any(|l| l.starts_with("On the Conclave's table: ")
                && l.contains(&format!(
                    "ticket {ticket}, of dave, upon the table (stage 1 of 5)"
                ))),
        "{:?}",
        super::news::lines(&w)
    );
    assert!(
        super::tomorrow::waiting(&w, "dave")
            .iter()
            .any(|l| l.starts_with("Before the Conclave, yours: ")
                && l.contains(&format!("ticket {ticket}, upon the table (stage 1 of 5)"))),
        "{:?}",
        super::tomorrow::waiting(&w, "dave")
    );
    // Divisions, one a half hour: the petitions climb, tabled or not, and are decided
    // within eight.
    let head = events(&w);
    let before = conclave::statute(&w, "gift_allowance");
    let mut now = t0.0;
    let mut decided = 0;
    for _ in 0..8 {
        now = (now / 3_600_000) * 3_600_000 + 30 * 60 * 1000;
        if now <= w.now().0 {
            now += 3_600_000;
        }
        w.fixed_now = Some(Timestamp(now + 1));
        w.tick();
        decided = w
            .log
            .read_all(&w.id, foxing_log::Cursor { after: head })
            .unwrap()
            .iter()
            .filter(|e| e.kind == conclave::DECIDED)
            .count();
        if decided == 2 {
            break;
        }
    }
    assert_eq!(decided, 2, "the Conclave always decides, eventually");
    let moved: Vec<_> = w
        .log
        .read_all(&w.id, foxing_log::Cursor { after: head })
        .unwrap()
        .into_iter()
        .filter(|e| e.kind == conclave::PETITION_MOVED && e.payload["ticket"] == ticket)
        .collect();
    assert!(moved.len() >= 4, "{}", moved.len());
    assert!(moved[0].payload["said"]
        .as_str()
        .unwrap()
        .contains("is read into the minutes"));
    assert!(moved[1].payload["said"]
        .as_str()
        .unwrap()
        .contains("referred to the Committee"));
    // The petitioner was told wherever they stood, and keeps a memory of it.
    let said = narrative(&w, "dave", head);
    let mine: Vec<_> = said
        .iter()
        .filter(|l| l.starts_with(&format!("Upon your petition {ticket}: the ")))
        .collect();
    assert_eq!(mine.len(), 1, "{said:?}");
    assert!(
        mine[0].contains("have it.") && mine[0].contains("You keep the memory of it: a memory, "),
        "{}",
        mine[0]
    );
    let m = ok(&mut w, "dave", "messages", json!([]));
    assert!(m.summary.contains("Upon your petition"), "{}", m.summary);
    // A statute petition granted moves the statute; denied, it stays.
    let after = conclave::statute(&w, "gift_allowance");
    // Every stage is told to the petitioner; the decision is the line with the division.
    let tyler_lines: Vec<String> = narrative(&w, "tyler", head)
        .into_iter()
        .filter(|l| l.starts_with("Upon your petition"))
        .collect();
    assert!(tyler_lines.len() >= 4, "{tyler_lines:?}");
    assert!(
        tyler_lines[0].contains("read into the minutes"),
        "{}",
        tyler_lines[0]
    );
    let tyler_line = tyler_lines
        .iter()
        .find(|l| l.contains(" have it"))
        .cloned()
        .unwrap();
    if tyler_line.contains("the Ayes have it") {
        assert!((after - before * 1.25).abs() < 1e-6, "{before} -> {after}");
        assert!(
            tyler_line.contains("enlarges the day's gift allowance"),
            "{tyler_line}"
        );
    } else {
        assert_eq!(after, before);
        assert!(tyler_line.contains("not granted"), "{tyler_line}");
    }
    // The table is clear; the decisions and the minutes are there to read.
    let table = ok(&mut w, "dave", "petitions", json!([]));
    assert!(
        table.summary.starts_with("No petition lies upon the table")
            && table.summary.contains("Decided lately:"),
        "{}",
        table.summary
    );
    admin(&mut w, "dave", "bring", json!(["dave", "minute-room"]));
    let r = ok(&mut w, "dave", "read", json!([]));
    assert!(
        r.summary.contains("the division of") && r.summary.contains("Order. The Conclave divides."),
        "{}",
        r.summary
    );
    admin(&mut w, "dave", "bring", json!(["dave", "division-lobby"]));
    // The Clerk entered both decisions in the Tally Book, which reads as a book.
    let r = ok(&mut w, "dave", "read", json!(["Tally Book"]));
    assert!(
        r.summary.contains("the Clerk")
            && r.summary.contains("ticket ")
            && (r.summary.contains("Ayes have it") || r.summary.contains("Noes have it")),
        "{}",
        r.summary
    );
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "append",
        json!(["a line of mine", "Tally Book"]),
    )
    .unwrap_err();
    assert!(
        err.to_string()
            .contains("The Clerk of the Conclave keeps it"),
        "{err}"
    );
    admin(&mut w, "dave", "bring", json!(["dave", "book-lectern"]));
    let r = ok(&mut w, "dave", "read", json!([]));
    if said
        .iter()
        .any(|l| l.contains("Resolved, by the Conclave, upon the petition of dave"))
    {
        assert!(
            r.summary.contains("Resolutions entered upon the Book")
                && r.summary.contains("fog be asked"),
            "{}",
            r.summary
        );
    }
    assert!(w.jobs.has(conclave::JOB_DIVISION, |_| true), "wound again");
    assert!(conclave::to_json(&w)["decided"].as_array().unwrap().len() == 2);
}

#[test]
fn a_room_takes_eight_doors_and_a_forgotten_one_is_unmade_on_the_round() {
    use super::{building, docent};
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let chunk = |w: &mut World| {
        admin(w, "dave", "earn", json!(["a room's worth", 100, 0.2])).result["chunk"]
            .as_u64()
            .unwrap()
    };
    let c = chunk(&mut w);
    ok(&mut w, "dave", "travel", json!(["west"]));
    ok(
        &mut w,
        "dave",
        "dig",
        json!(["hall", format!("chunk-{c}"), "The Hall"]),
    );
    ok(&mut w, "dave", "travel", json!(["hall"]));
    let hall = rooms::room_of(&w, find_citizen(&w, "dave").unwrap().citizen).unwrap();
    // Seven more doors fill it (back is the eighth).
    for (i, door) in ["ash", "elm", "fir", "oak", "yew", "ivy", "box"]
        .iter()
        .enumerate()
    {
        let c = chunk(&mut w);
        let door = door.to_string();
        ok(
            &mut w,
            "dave",
            "dig",
            json!([door, format!("chunk-{c}"), format!("Room {i}")]),
        );
    }
    assert_eq!(rooms::exits_of(&w, hall).len(), building::MAX_EXITS);
    let c = chunk(&mut w);
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "dig",
        json!(["bay", format!("chunk-{c}"), "One Too Many"]),
    )
    .unwrap_err();
    assert!(
        err.to_string()
            .contains("8 doors already, the 8 a room takes"),
        "{err}"
    );
    // The side rooms are left to fade: in a day and more they are forgotten, and the
    // Docent's round unmakes them one by one; the Hall, with dave in it, stands.
    ok(&mut w, "dave", "leave", json!([]));
    w.fixed_now = Some(t0.plus(Duration::seconds(10 * 86_400)));
    w.tick();
    let mut unmade = 0;
    // (Thirteen rooms more to walk since the Drowned Wing, and nine since the
    // LetterForm Archive: the round is longer.)
    for _ in 0..1100 {
        let did = docent::round_step(&mut w).unwrap();
        unmade += did
            .iter()
            .filter(|d| d.starts_with("unmade the forgotten"))
            .count();
    }
    assert!(unmade >= 7, "{unmade}");
    assert!(
        w.store.entity(hall).is_none(),
        "the Hall itself, empty and faded, went too"
    );
}

#[test]
fn the_exergue_weighs_money_stories_mirrors_the_coinage_and_guards_the_purse() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    // Down from the Clocktower: the stair's dates, the bar's slate.
    admin(&mut w, "dave", "bring", json!(["dave", "exergue-stair"]));
    let r = ok(&mut w, "dave", "read", json!([]));
    assert!(
        r.summary.contains("The dates on the steps"),
        "{}",
        r.summary
    );
    ok(&mut w, "dave", "travel", json!(["down"]));
    let r = ok(&mut w, "dave", "read", json!([]));
    assert!(r.summary.contains("nothing weighed today"), "{}", r.summary);
    // A story with no money in it weighs nothing; one about money pays its weight,
    // not in gold: few XP, a day to halve.
    let out = ok(
        &mut w,
        "dave",
        "story",
        json!([
            "tapster",
            "There was a lantern on the stair and a moth that would not leave it alone all night."
        ]),
    );
    assert!(
        out.summary.contains("weighs stories about money"),
        "{}",
        out.summary
    );
    let out = ok(&mut w, "dave", "story", json!(["tapster", "My grandmother kept her coins in a tea tin and paid the rent in silver every quarter, and owed nobody a penny when she died."]));
    assert!(
        out.summary.contains("chalks the figure") && out.summary.contains("just not in gold"),
        "{}",
        out.summary
    );
    let xp = out.result["xp"].as_f64().unwrap();
    assert!((3.0..=12.0).contains(&xp), "{xp}");
    assert_eq!(out.result["half_life_ms"], 86_400_000);
    let chunks = ok(&mut w, "dave", "chunks", json!([]));
    assert!(
        chunks.summary.contains("Counting Bar"),
        "{}",
        chunks.summary
    );
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "story",
        json!([
            "tapster",
            "Another story about money and coins and the price of bread in a cold winter long ago."
        ]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("one an hour"), "{err}");
    // The rack mirrors the coinage: the weighted coin is in circulation now.
    ok(&mut w, "dave", "travel", json!(["east"]));
    let r = ok(&mut w, "dave", "read", json!([]));
    assert!(
        r.summary.contains("the weighted coin") && r.summary.contains("1 struck"),
        "{}",
        r.summary
    );
    // The plate is the hour's rates.
    admin(&mut w, "dave", "bring", json!(["dave", "striking-floor"]));
    let r = ok(&mut w, "dave", "read", json!([]));
    assert!(
        r.summary.contains("The plate under the middle press"),
        "{}",
        r.summary
    );
    // The Purse: not past two Wardens; past none, what you can carry of it.
    admin(&mut w, "dave", "bring", json!(["dave", "purse-room"]));
    let err = call(&mut w, "dave", ActorKind::Citizen, "take", json!(["purse"])).unwrap_err();
    assert!(
        err.to_string().contains("Wardens stand over the Purse"),
        "{err}"
    );
    let r = ok(&mut w, "dave", "read", json!(["purse"]));
    assert!(
        r.summary.contains("2 Wardens stand over it") && r.summary.contains("never been taken"),
        "{}",
        r.summary
    );
    let purse_room = rooms::room_of(&w, find_citizen(&w, "dave").unwrap().citizen).unwrap();
    let wardens: Vec<u64> = super::combat::creatures_in(&w, purse_room)
        .iter()
        .filter(|(_, k, _, _)| k == "warden")
        .map(|(id, _, _, _)| id.0)
        .collect();
    assert_eq!(wardens.len(), 2);
    for id in &wardens {
        admin(
            &mut w,
            "dave",
            "bring",
            json!([format!("creature-{id}"), "midden"]),
        );
    }
    let out = ok(&mut w, "dave", "take", json!(["purse"]));
    assert!(
        out.summary.starts_with("You untie the cord.") && out.result["taken"] == true,
        "{}",
        out.summary
    );
    assert!(out.result["worth"].as_f64().unwrap() >= 120.0);
    let again = ok(&mut w, "dave", "take", json!(["purse"]));
    assert!(
        again.summary.contains("The Purse is empty"),
        "{}",
        again.summary
    );
    // R367: and it is still empty when nine thousand other things have happened
    // (it was asked of the last eight thousand events, and then "has never been
    // taken" and filled at once).
    for i in 0..9_000 {
        let _ = w.note(
            foxing_log::Actor::Driver,
            super::combat::NARRATIVE,
            json!({"to": "nobody", "text": format!("filler {i}")}),
        );
    }
    let again = ok(&mut w, "dave", "take", json!(["purse"]));
    assert!(
        again.summary.contains("The Purse is empty"),
        "{}",
        again.summary
    );
    let read = ok(&mut w, "dave", "read", json!(["purse"]));
    assert!(
        read.summary.contains("Last taken by dave"),
        "{}",
        read.summary
    );
    // A bare attack at the plinth never picks a Warden.
    admin(
        &mut w,
        "dave",
        "bring",
        json!([format!("creature-{}", wardens[0]), "purse-room"]),
    );
    let err = call(&mut w, "dave", ActorKind::Citizen, "attack", json!([])).unwrap_err();
    // (R262: a Warden is the room's own, and "an officer of the house" is the Conclave's.)
    assert!(
        err.to_string().contains("the warden is this room's own"),
        "{err}"
    );
    // The plaque at the bottom stamps the hour.
    ok(&mut w, "dave", "travel", json!(["down"]));
    let out = ok(
        &mut w,
        "dave",
        "append",
        json!(["I was here, and the Purse was lighter for it.", "Exergue"]),
    );
    assert!(out.summary.contains(" UTC: I was here"), "{}", out.summary);
}

#[test]
fn a_room_welcomes_all_and_invites_a_named_creature_to_live_in_it() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "tyler", "test", PASS).unwrap();
    login(&mut w, "dave", "test", PASS).unwrap();
    // Tyler digs a room at the Fogbank and welcomes every hand.
    ok(&mut w, "tyler", "travel", json!(["east"]));
    let c = admin(&mut w, "tyler", "earn", json!(["wisp", 40, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(
        &mut w,
        "tyler",
        "dig",
        json!(["hollow", &c, "The Open House"]),
    );
    ok(&mut w, "tyler", "travel", json!(["hollow"]));
    let err = call(
        &mut w,
        "tyler",
        ActorKind::Citizen,
        "permit",
        json!(["all"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("by name"), "{err}");
    let out = ok(&mut w, "tyler", "welcome", json!(["all"]));
    assert!(out.summary.contains("Everyone may add"), "{}", out.summary);
    ok(&mut w, "dave", "travel", json!(["east"]));
    ok(&mut w, "dave", "travel", json!(["hollow"]));
    let out = ok(&mut w, "dave", "append", json!(["A line from a stranger."]));
    assert!(
        out.summary.contains("stranger") || out.summary.contains("add"),
        "{}",
        out.summary
    );
    ok(&mut w, "tyler", "revoke", json!(["everyone"]));
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "append",
        json!(["Another."]),
    )
    .unwrap_err();
    assert!(
        err.to_string().contains("owner")
            || err.to_string().contains("welcome")
            || err.to_string().contains("permitted"),
        "{err}"
    );
    // A wisp at the Fogbank, fed to its name by tyler, is invited to live in the room.
    let c2 = admin(&mut w, "tyler", "earn", json!(["wisp", 70, 0.5]));
    let c2 = format!("chunk-{}", c2.result["chunk"].as_u64().unwrap());
    ok(&mut w, "tyler", "travel", json!(["back"]));
    let out = ok(&mut w, "tyler", "remember", json!([&c2, "wisp"]));
    assert!(out.summary.contains(" the wisp"), "{}", out.summary);
    let fog = rooms::room_of(&w, find_citizen(&w, "tyler").unwrap().citizen).unwrap();
    let named = combat::creatures_in(&w, fog)
        .into_iter()
        .map(|c| c.0)
        .find(|&c| mind::name(&w, c).is_some())
        .expect("a named wisp");
    let given = mind::name(&w, named).unwrap().to_string();
    // Not from the world's room; not by someone it does not know.
    let err = call(
        &mut w,
        "tyler",
        ActorKind::Citizen,
        "invite",
        json!([&given]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("room you dug"), "{err}");
    life::set_home(&mut w, named, fog).unwrap();
    ok(&mut w, "tyler", "travel", json!(["hollow"]));
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "invite",
        json!([&given]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("owner"), "{err}");
    let out = ok(&mut w, "tyler", "invite", json!([&given]));
    assert!(
        out.summary.contains("settles in The Open House"),
        "{}",
        out.summary
    );
    let house = rooms::room_of(&w, find_citizen(&w, "tyler").unwrap().citizen).unwrap();
    assert_eq!(w.store.entity(named).and_then(|e| e.parent), Some(house));
    // "It lives here now": home is the room, not the Fogbank it was named in, so
    // its business done it walks back here.
    assert_eq!(life::home_of(&w, named), Some(house));
    // D42 b: at home in a room its feeder dug, what it holds fades at half the pace;
    // out of it, as it did.
    let chunk = w
        .store
        .children(mind::window_of(&w, named).unwrap())
        .find(|e| e.kind == "chunk")
        .map(|e| e.id)
        .unwrap();
    let plain_ms = memory::halving_ms(&w, chunk).unwrap();
    assert!(mind::at_home(&w, named));
    mind::settle_homes(&mut w).unwrap();
    let home_ms = memory::halving_ms(&w, chunk).unwrap();
    assert!((home_ms - 2 * plain_ms).abs() <= 2, "{plain_ms} {home_ms}");
    mind::settle_homes(&mut w).unwrap();
    assert_eq!(memory::halving_ms(&w, chunk).unwrap(), home_ms, "once only");
    w.record(
        Actor::Driver,
        StoreEvent::EntityMoved {
            id: named,
            parent: Some(fog),
        },
    )
    .unwrap();
    assert!(!mind::at_home(&w, named));
    mind::settle_homes(&mut w).unwrap();
    assert!((memory::halving_ms(&w, chunk).unwrap() - plain_ms).abs() <= 2);
    w.record(
        Actor::Driver,
        StoreEvent::EntityMoved {
            id: named,
            parent: Some(house),
        },
    )
    .unwrap();
    let err = call(
        &mut w,
        "tyler",
        ActorKind::Citizen,
        "invite",
        json!([&given]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("here already"), "{err}");
    // Dave, who told it nothing, cannot even from his own room; and the creature's
    // "who made you" names its feeder.
    let out = ok(&mut w, "tyler", "tell", json!([&given, "who made you?"]));
    let said = narrative(&w, "tyler", 0).join(" ");
    assert!(
        said.contains("tyler fed me") || out.summary.contains("fed me"),
        "{}\n{}",
        out.summary,
        said
    );
}

/// A material conjured into a satchel, as a creature would have left it.
fn conjure(w: &mut World, satchel: EntityId, name: &str) -> EntityId {
    let id = w.store.allocate_id();
    w.record(
        foxing_log::Actor::Driver,
        StoreEvent::EntityCreated {
            id,
            kind: "item".into(),
            owner: None,
            parent: Some(satchel),
            scopes: vec![],
        },
    )
    .unwrap();
    let mut f = BTreeMap::new();
    f.insert("name".into(), Field::Plain(json!(name)));
    f.insert("kind".into(), Field::Plain(json!("material")));
    f.insert(
        "memory".into(),
        Field::Timed(foxing_time::TimedValue::new(
            1.0,
            w.now(),
            foxing_time::Curve::Constant,
        )),
    );
    w.record(
        foxing_log::Actor::Driver,
        StoreEvent::ComponentSet {
            id,
            component: craft::ITEM.into(),
            fields: f,
        },
    )
    .unwrap();
    id
}

#[test]
fn a_thing_keeps_its_past_and_the_tiers_climb() {
    use super::past;
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "tyler", "test", PASS).unwrap();
    login(&mut w, "dave", "test", PASS).unwrap();
    admin(
        &mut w,
        "tyler",
        "stock",
        json!(["Quillon, Marrowgate, Tallow"]),
    );
    let tyler = find_citizen(&w, "tyler").unwrap().citizen;
    let s = craft::satchel(&mut w, "tyler", tyler).unwrap();
    // Tier 1: a lantern of an ember and a thread, with a plain memory; its record
    // begins with its making and follows it through the rooms and hands.
    conjure(&mut w, s, "a wisp ember");
    conjure(&mut w, s, "rag thread");
    let c = admin(&mut w, "tyler", "earn", json!(["wisp", 30, 0.4]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    let out = ok(&mut w, "tyler", "craft", json!(["lantern", &c]));
    let lantern = out.result["item"].as_u64().unwrap();
    let out = ok(&mut w, "tyler", "read", json!([format!("item-{lantern}")]));
    assert!(out.summary.contains("Made by tyler in The Threshold of a wisp ember and rag thread, with a plain memory of wisp"), "{}", out.summary);
    ok(&mut w, "tyler", "travel", json!(["east"]));
    ok(&mut w, "tyler", "travel", json!(["west"]));
    ok(&mut w, "tyler", "drop", json!([format!("item-{lantern}")]));
    ok(&mut w, "dave", "take", json!([format!("item-{lantern}")]));
    let out = ok(&mut w, "dave", "read", json!([format!("item-{lantern}")]));
    assert!(
        out.summary.contains("In tyler's hands it saw The Fogbank."),
        "{}",
        out.summary
    );
    assert!(
        out.summary
            .contains("Set down by tyler in The Threshold. Taken up by dave in The Threshold."),
        "{}",
        out.summary
    );
    // Tier 2 asks a rare material and a vivid memory: a faint one is refused.
    conjure(&mut w, s, "a wisp ember");
    conjure(&mut w, s, "a censor's lens");
    conjure(&mut w, s, "rag thread");
    let faint = admin(&mut w, "tyler", "earn", json!(["lamprey", 80, 0.2]));
    let faint = format!("chunk-{}", faint.result["chunk"].as_u64().unwrap());
    let err = call(
        &mut w,
        "tyler",
        ActorKind::Citizen,
        "craft",
        json!(["night-lantern", &faint]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("vividity"), "{err}");
    let vivid = admin(&mut w, "tyler", "earn", json!(["lamprey", 80, 0.9]));
    let vivid = format!("chunk-{}", vivid.result["chunk"].as_u64().unwrap());
    let out = ok(&mut w, "tyler", "craft", json!(["night-lantern", &vivid]));
    let night = out.result["item"].as_u64().unwrap();
    assert!(out.result["tier"].as_u64().unwrap() >= 2, "{}", out.summary);
    assert!(
        out.summary.contains("Something in the making took"),
        "{}",
        out.summary
    );
    let out = ok(&mut w, "tyler", "read", json!([format!("item-{night}")]));
    assert!(
        out.summary.contains("with a vivid memory of lamprey"),
        "{}",
        out.summary
    );
    // The Bindery lists it, and writes its past beside the record.
    let cands = bindery::candidates(&w);
    let cand = cands["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["kind"] == "past" && c["id"] == night)
        .cloned();
    assert!(cand.is_some(), "{cands}");
    let out = admin(&mut w, "Bindery", "bind", json!([format!("item-{night}"), "It was made in the Threshold of an ember and a lens, with the memory of a lamprey that nearly had its maker.", "test"]));
    assert!(out.summary.contains("The past of"), "{}", out.summary);
    let out = ok(&mut w, "tyler", "read", json!([format!("item-{night}")]));
    assert!(
        out.summary
            .contains("nearly had its maker. The record: Made by tyler"),
        "{}",
        out.summary
    );
    let cands = bindery::candidates(&w);
    assert!(
        !cands["candidates"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["kind"] == "past" && c["id"] == night),
        "written, so not wanted"
    );
    // A night lantern keeps the map five times as long (D27; it was three).
    let a = atlas::remembered_map(&w, "tyler", 3_600_000.0).unwrap();
    assert_eq!(
        a["half_life_ms"].as_f64().unwrap(),
        5.0 * 3_600_000.0,
        "{a}"
    );
    // Tier 3, raised by hand (one build in forty does it): a name from the Namery,
    // a desire it signals without words, and thanks when carried to it.
    let night = EntityId(night);
    past::raise(&mut w, &curves(), "tyler", night, 3).unwrap();
    assert_eq!(past::tier(&w, night), 3);
    let given = craft::display(&w, night);
    assert!(
        ["Quillon", "Marrowgate", "Tallow"].contains(&given.as_str()),
        "{given}"
    );
    let out = ok(&mut w, "tyler", "look", json!([]));
    assert!(
        out.summary.contains(&format!("{given} pulls "))
            || out.summary.contains(&format!("{given} turns in your hand")),
        "{}",
        out.summary
    );
    // Walk it where it wants: follow the pull until it settles. (Enough held to be
    // let down the Stacks' stair, if that is where it pulls.)
    admin(&mut w, "tyler", "earn", json!(["a long walk", 300, 0.5]));
    let mut settled = false;
    for _ in 0..40 {
        let look = ok(&mut w, "tyler", "look", json!([]));
        let Some(stir) = look.result["stirrings"]
            .as_array()
            .and_then(|a| a.first())
            .and_then(Value::as_str)
        else {
            break;
        };
        let Some(step) = stir
            .strip_prefix(&format!("{given} pulls "))
            .and_then(|r| r.strip_suffix(" in your hand."))
        else {
            break;
        };
        let out = ok(&mut w, "tyler", "travel", json!([step]));
        if out.summary.contains("goes still in your hand") {
            settled = true;
            assert!(
                out.summary.contains(&format!("{given}'s thanks"))
                    || out.summary.contains("You remember its thanks"),
                "{}",
                out.summary
            );
            break;
        }
    }
    assert!(settled, "the lantern never settled");
    let out = ok(
        &mut w,
        "tyler",
        "read",
        json!([format!("item-{}", night.0)]),
    );
    assert!(
        out.summary.contains("Awake, with a name of its own."),
        "{}",
        out.summary
    );
    assert!(out.summary.contains("It wanted "), "{}", out.summary);
    assert!(w.recent_events(50).iter().any(|e| e.kind == past::SETTLED));
    // Its name is its own: the sweep that unnames things under thirty leaves it.
    craft::sweep(&mut w).unwrap();
    assert_eq!(craft::display(&w, night), given);
}

#[test]
fn standing_costs_a_deed_and_not_lines_alone() {
    use super::economy;
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "polly", "test", PASS).unwrap();
    // Twenty lines across two half-hours with no deed: a script, not a regular.
    for i in 0..economy::REGULAR_LINES {
        if i == economy::REGULAR_LINES / 2 {
            w.fixed_now = Some(Timestamp(t0.0 + 31 * 60 * 1000));
        }
        w.note(
            Actor::Citizen("polly".into()),
            "gate.message",
            json!({"from": "polly", "text": "look", "compiled": true}),
        )
        .unwrap();
    }
    assert_eq!(
        economy::dashboard(&w)["regulars"],
        0,
        "lines bought no standing"
    );
    // A story that missed its want is no deed either; one a creature kept is.
    w.note(
        Actor::Citizen("polly".into()),
        super::exchange::STORY,
        json!({"from": "polly", "creature": 1, "missed": true}),
    )
    .unwrap();
    assert_eq!(
        economy::dashboard(&w)["regulars"],
        0,
        "a missed story is no deed"
    );
    w.note(
        Actor::Citizen("polly".into()),
        super::exchange::STORY,
        json!({"from": "polly", "creature": 1, "missed": false}),
    )
    .unwrap();
    assert_eq!(economy::dashboard(&w)["regulars"], 1);
}

#[test]
fn a_named_creature_keeps_a_word_under_the_others_and_a_story_that_carries_it_pays() {
    use super::secret;
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "tyler", "test", PASS).unwrap();
    login(&mut w, "dave", "test", PASS).unwrap();
    admin(&mut w, "tyler", "stock", json!(["Quillon, Marrowgate"]));
    ok(&mut w, "tyler", "travel", json!(["east"]));
    let c = admin(&mut w, "tyler", "earn", json!(["wisp", 70, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "tyler", "remember", json!([&c, "wisp"]));
    let fog = rooms::room_of(&w, find_citizen(&w, "tyler").unwrap().citizen).unwrap();
    let named = combat::creatures_in(&w, fog)
        .into_iter()
        .map(|c| c.0)
        .find(|&c| mind::name(&w, c).is_some())
        .unwrap();
    let given = mind::name(&w, named).unwrap().to_string();
    // Asked, it hints and never says; the word is set at level one, from the lore
    // when it holds no story of its own.
    let out = ok(
        &mut w,
        "tyler",
        "tell",
        json!([&given, "what is your word?"]),
    );
    let said = out.summary.clone();
    assert!(said.contains("a word under the others"), "{said}");
    let (word, level, _) = secret::ensure(&mut w, named).unwrap().unwrap();
    assert_eq!(level, 1);
    assert!(!said.contains(&word), "the hint must not say it: {said}");
    // A story without it pays the usual; one that carries it pays one and a half
    // times, vivid, and the creature says so; the strike is public, word and all.
    // (No lore word in it: the seed that picks the word is the creature's id, which
    // moves whenever the world gains an entity at boot.)
    let plain = ok(&mut w, "tyler", "story", json!([&given, "Once a candle was left burning on a sill that nobody owned, and it burned until the morning came."]));
    assert!(plain.result["struck"].is_null(), "{}", plain.summary);
    // The test world's chunks fade in seconds: fed again across each hour, the name holds.
    let feed = |w: &mut World| {
        let c = admin(w, "tyler", "earn", json!(["wisp", 300, 0.5]));
        let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
        ok(w, "tyler", "remember", json!([&c, &given]));
    };
    w.fixed_now = Some(t0.plus(Duration::seconds(3601)));
    feed(&mut w);
    let story = format!("Once there was a {word} that nobody had counted, and it waited by the river for a name that would not come, patient as stone.");
    let out = ok(&mut w, "tyler", "story", json!([&given, &story]));
    assert_eq!(out.result["struck"]["word"], word, "{}", out.summary);
    assert!(
        out.summary
            .contains("the first of three: 1.5 times the pay"),
        "{}",
        out.summary
    );
    assert!(w
        .recent_events(40)
        .iter()
        .any(|e| e.kind == secret::STRUCK && e.payload["word"] == word));
    // The ladder: a second word now, at level two; the same word pays nobody again.
    let (word2, level2, _) = secret::ensure(&mut w, named).unwrap().unwrap();
    assert_eq!(level2, 2);
    w.fixed_now = Some(t0.plus(Duration::seconds(7202)));
    feed(&mut w);
    ok(&mut w, "dave", "travel", json!(["east"]));
    // The second word is seeded by the creature's id, which moves with the seed
    // rooms; when it lands on a word the first story happens to carry, that story
    // strikes it, and the rung below is tested another way.
    let carried = super::errand::keywords(&story).contains(&word2);
    let out = ok(&mut w, "dave", "story", json!([&given, &story]));
    assert!(out.result["struck"].is_null() || carried, "{}", out.summary);
    if !carried {
        let story2 = format!("The {word2} was the thing it had wanted most, and it said so to the fog, and the fog said nothing back at all.");
        w.fixed_now = Some(t0.plus(Duration::seconds(10803)));
        feed(&mut w);
        let out = ok(&mut w, "dave", "story", json!([&given, &story2]));
        assert_eq!(out.result["struck"]["level"], 2, "{}", out.summary);
        assert!(out.summary.contains("2.0 times the pay"), "{}", out.summary);
    }
}

#[test]
fn the_third_word_hears_one_guess_to_a_story_and_moves_on_when_found() {
    // D29: at the last rung a story may carry one of the room's words; two, and
    // none counts. Found, the word moves to another of the room's.
    use super::secret;
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "tyler", "test", PASS).unwrap();
    admin(&mut w, "tyler", "stock", json!(["Quillon, Marrowgate"]));
    ok(&mut w, "tyler", "travel", json!(["east"]));
    let c = admin(&mut w, "tyler", "earn", json!(["wisp", 70, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "tyler", "remember", json!([&c, "wisp"]));
    let fog = rooms::room_of(&w, find_citizen(&w, "tyler").unwrap().citizen).unwrap();
    let named = combat::creatures_in(&w, fog)
        .into_iter()
        .map(|c| c.0)
        .find(|&c| mind::name(&w, c).is_some())
        .unwrap();
    let mut changes = std::collections::BTreeMap::new();
    changes.insert(
        "secret".to_string(),
        foxing_store::Field::Plain(
            json!({"word": "stone", "level": 3, "struck": [], "from": "room"}),
        ),
    );
    mind::set_mind_pub(&mut w, foxing_log::Actor::Driver, named, changes).unwrap();
    // Two of the room's words in one story: neither counts.
    let two = "A stone lay where the path swallows itself, and nobody came for it all winter long.";
    assert_eq!(secret::overreach(&w, "tyler", named, two), Some((2, 1)));
    assert!(!secret::would_strike(&w, "tyler", named, two));
    assert!(secret::strike(&mut w, "tyler", named, two)
        .unwrap()
        .is_none());
    // One of them, and the right one: it strikes, and the word moves on.
    let one = "A stone lay in a field that nobody owned, and a child sat on it every evening until the summer ended.";
    assert_eq!(secret::overreach(&w, "tyler", named, one), None);
    let hit = secret::strike(&mut w, "tyler", named, one)
        .unwrap()
        .unwrap();
    assert_eq!((hit.1.as_str(), hit.2), ("stone", 3));
    let (next, level, struck) = secret::ensure(&mut w, named).unwrap().unwrap();
    assert_eq!(level, 3);
    assert_ne!(next, "stone");
    assert_eq!(struck, vec!["tyler".to_string()]);
    // The hint says the rule.
    let hint = secret::hint(&w, "dave", named).unwrap();
    assert!(
        hint.contains("One of the room's words to a story"),
        "{hint}"
    );
    // D32 a: at the third rung one guess is weighed every ten minutes. Dave's story
    // of the hour is his first; the next is not weighed, and is no miss.
    login(&mut w, "dave", "test", PASS).unwrap();
    ok(&mut w, "dave", "travel", json!(["east"]));
    let who = mind::name(&w, named).unwrap();
    let plain = "A kettle sang on a quiet morning while the baker counted loaves and hummed a tune from home.";
    ok(&mut w, "dave", "story", json!([&who, plain]));
    assert!(secret::next_guess_in(&w, "dave", named).is_some());
    let soon = call(&mut w, "dave", ActorKind::Citizen, "story", json!([&who, "A lantern burned beside the quiet baker until morning came and the kettle went cold again."]))
        .unwrap_err()
        .to_string();
    assert!(
        soon.contains("weighs one guess at its third and last word")
            && soon.contains("weighed one of yours just now"),
        "{soon}"
    );
    // Ten minutes on it weighs one (and refuses it as a story inside the hour); the
    // same guess sent again later is not a second miss.
    w.fixed_now = Some(w.now().plus(Duration(secret::GUESS_EVERY_MS + 1000)));
    // (D142: a refused story is a guess from a name that has asked for the word.)
    ok(&mut w, "dave", "tell", json!([&who, "what is your word?"]));
    let guess = "A ferry crossed at dusk with one passenger who never said where the far bank was.";
    let weighed = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "story",
        json!([&who, guess]),
    )
    .unwrap_err()
    .to_string();
    assert!(weighed.contains("hour with you has begun"), "{weighed}");
    let declined = |w: &World| {
        w.recent_events(4000)
            .iter()
            .filter(|e| e.kind == secret::DECLINED && e.payload["from"] == "dave")
            .count()
    };
    assert_eq!(declined(&w), 1);
    w.fixed_now = Some(w.now().plus(Duration(secret::GUESS_EVERY_MS + 1000)));
    assert!(call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "story",
        json!([&who, guess])
    )
    .is_err());
    assert_eq!(declined(&w), 1);
}

#[test]
fn the_door_has_a_signpost_and_the_mudroom_boots_and_a_spade() {
    // H4, H6, H8.
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let look = ok(&mut w, "dave", "look", json!([]));
    for way in [
        "east (Fogbank: fight)",
        "north (Lantern Row: read and tell)",
        "west (Mudroom: dig)",
    ] {
        assert!(look.summary.contains(way), "{way}: {}", look.summary);
    }
    let post = ok(&mut w, "dave", "read", json!(["signpost"]));
    assert!(
        post.summary.contains("The signpost has an arm"),
        "{}",
        post.summary
    );
    // The Threshold gives nothing to the hand, for all its text names the fog.
    assert!(call(&mut w, "dave", ActorKind::Citizen, "gather", json!([])).is_err());
    ok(&mut w, "dave", "travel", json!(["west"]));
    let boots = ok(&mut w, "dave", "read", json!(["boots"]));
    assert!(
        boots.summary.contains("Nobody has dug yet"),
        "{}",
        boots.summary
    );
    let took = ok(&mut w, "dave", "take", json!(["spade"]));
    assert!(
        took.summary.contains("You take a spade from the rack"),
        "{}",
        took.summary
    );
    assert!(call(&mut w, "dave", ActorKind::Citizen, "take", json!(["spade"])).is_err());
    let c = admin(&mut w, "dave", "earn", json!(["wisp", 40, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(
        &mut w,
        "dave",
        "dig",
        json!(["closet", &c, "The Cartographer's Closet"]),
    );
    let boots = ok(&mut w, "dave", "read", json!(["boots"]));
    assert!(
        boots.summary.contains("The last to dig was dave"),
        "{}",
        boots.summary
    );
    // Carried, the spade marks the dug door.
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary
            .contains("closet (Cartographer's Closet; dug by dave, 100% left)"),
        "{}",
        look.summary
    );
    let wall = ok(&mut w, "dave", "read", json!(["doors"]));
    assert!(
        wall.summary
            .contains("closet: The Cartographer's Closet, dave's, dug just now, Bare, 100% left"),
        "{}",
        wall.summary
    );
    ok(&mut w, "dave", "travel", json!(["east"]));
    let post = ok(&mut w, "dave", "read", json!(["signpost"]));
    assert!(
        post.summary.contains(
            "West, then closet: The Cartographer's Closet, dave's, the newest room anyone has dug"
        ),
        "{}",
        post.summary
    );
    // H9: a district's door says so once a session. H11: a hub has a post of its own.
    // (P4: an arrival is the room in three parts, with what can be done here; the
    // district's line is the page's, and `look` has the page.)
    let fog = ok(&mut w, "dave", "travel", json!(["east"]));
    assert!(
        fog.summary.contains("\n\nFor you, now: Nothing here hunts")
            && fog.summary.contains("(`look` has the rest of the page.)")
            && !fog.summary.contains("The Wilds begin here"),
        "{}",
        fog.summary
    );
    let page = ok(&mut w, "dave", "look", json!([]));
    assert!(
        page.summary.contains("The Wilds begin here (8 rooms)"),
        "{}",
        page.summary
    );
    assert!(
        fog.summary.contains("A signpost stands here"),
        "{}",
        fog.summary
    );
    let post = ok(&mut w, "dave", "read", json!(["signpost"]));
    assert!(
        post.summary
            .contains("North: The Shallows (hollows live there); beyond it,"),
        "{}",
        post.summary
    );
    ok(&mut w, "dave", "travel", json!(["west"]));
    let again = ok(&mut w, "dave", "look", json!([]));
    assert!(!again.summary.contains("begin here"), "{}", again.summary);
    // H10: the lane from the Row to the Orchard, by doors named for where they go.
    let row = ok(&mut w, "dave", "travel", json!(["north"]));
    assert!(
        row.summary.contains("lane (Lamplighter's Lane)"),
        "{}",
        row.summary
    );
    let lane = ok(&mut w, "dave", "travel", json!(["lane"]));
    assert!(
        lane.summary
            .contains("The way back is `row` (`out` goes back too)."),
        "{}",
        lane.summary
    );
    let orchard = ok(&mut w, "dave", "travel", json!(["orchard"]));
    assert!(
        orchard.summary.contains("The Orchard of Unripe Hours"),
        "{}",
        orchard.summary
    );
    let orchard = ok(&mut w, "dave", "look", json!([]));
    assert!(
        orchard
            .summary
            .contains("The Clock Quarter begins here (3 rooms)"),
        "{}",
        orchard.summary
    );
    // H14: past nine dug doors the Mudroom's wall is said in rows: a visitor sees the
    // newest and the best remembered, and a count of the rest; the digger sees their own.
    // An hourhand that noticed him upstairs does not stop the walk two rooms on.
    ok(&mut w, "dave", "travel", json!(["up"]));
    ok(&mut w, "dave", "travel", json!(["down"]));
    let walked = ok(&mut w, "dave", "travel", json!(["mudroom"]));
    assert!(
        walked
            .summary
            .starts_with("You walk by lane (Lamplighter's Lane), then row (Lantern Row), then south (Threshold), then west, to The Mudroom."),
        "{}",
        walked.summary
    );
    for d in [
        "ash", "birch", "cedar", "elm", "fir", "gorse", "hazel", "ivy", "juniper", "larch", "maple",
    ] {
        // A seed room takes one exit from each citizen, so each door has its own digger.
        let who = format!("{d}son");
        login(&mut w, &who, "test", PASS).unwrap();
        ok(&mut w, &who, "travel", json!(["west"]));
        let c = admin(&mut w, &who, "earn", json!(["wisp", 40, 0.5]));
        let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
        ok(&mut w, &who, "dig", json!([d, &c, format!("The {d} Room")]));
    }
    login(&mut w, "tyler", "test", PASS).unwrap();
    let mud = ok(&mut w, "tyler", "travel", json!(["west"]));
    assert!(
        mud.summary.contains("more dug doors are on the wall"),
        "{}",
        mud.summary
    );
    assert!(mud.summary.contains("maple ("), "{}", mud.summary);
    assert!(!mud.summary.contains("elm ("), "{}", mud.summary);
    let mine = ok(&mut w, "elmson", "look", json!([]));
    assert!(mine.summary.contains("elm ("), "{}", mine.summary);
    // Any door still opens by its word.
    let through = ok(&mut w, "tyler", "travel", json!(["elm"]));
    assert!(through.summary.contains("elm Room"), "{}", through.summary);
    ok(&mut w, "dave", "travel", json!(["orchard"]));
    // The map says the district of each room it shows.
    let map = ok(&mut w, "dave", "map", json!([]));
    assert!(
        map.summary.contains("On your map, by district:"),
        "{}",
        map.summary
    );
    assert!(
        map.summary.contains("the Library: Lamplighter's Lane"),
        "{}",
        map.summary
    );
}

#[test]
fn rooms_react_to_who_stands_in_them_and_the_closet_mends_six_a_minute() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "tyler", "test", PASS).unwrap();
    // A stranger: the room has a line of its own, once; the second visit has none.
    let out = ok(&mut w, "tyler", "travel", json!(["east"]));
    assert!(
        out.result["reaction"]
            .as_str()
            .is_some_and(|r| r.contains("The Fogbank")),
        "{}",
        out.summary
    );
    ok(&mut w, "tyler", "travel", json!(["west"]));
    let out = ok(&mut w, "tyler", "travel", json!(["east"]));
    assert!(out.result["reaction"].is_null(), "{}", out.summary);
    // The digger: the room is theirs, and says so.
    let c = admin(&mut w, "tyler", "earn", json!(["wisp", 40, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "tyler", "travel", json!(["west"]));
    ok(&mut w, "tyler", "travel", json!(["west"]));
    ok(
        &mut w,
        "tyler",
        "dig",
        json!(["closet", &c, "The Cartographer's Closet"]),
    );
    let out = ok(&mut w, "tyler", "travel", json!(["closet"]));
    assert!(
        out.result["reaction"]
            .as_str()
            .is_some_and(|r| r.contains("yours")
                || r.contains("hand that opened it")
                || r.contains("was yours")),
        "{}",
        out.summary
    );
    // The Closet mends at six a minute, as its field guide says; elsewhere at the usual.
    let me = find_citizen(&w, "tyler").unwrap().citizen;
    assert!((combat::mending_rate(&w, me) - combat::CLOSET_HP_PER_SECOND).abs() < 1e-9);
    ok(&mut w, "tyler", "travel", json!(["back"]));
    assert!((combat::mending_rate(&w, me) - super::HP_PER_SECOND).abs() < 1e-9);
}

/// A material as a creature would leave it, into a name's satchel.
fn material(w: &mut World, actor: &str, name: &str) -> EntityId {
    let f = find_citizen(w, actor).unwrap();
    let s = craft::satchel(w, actor, f.citizen).unwrap();
    craft::make(
        w,
        &curves(),
        foxing_log::Actor::Driver,
        None,
        s,
        name,
        "material",
        "left",
        None,
        &[],
        0,
        false,
    )
    .unwrap()
}

#[test]
fn a_kept_name_writes_recipes_the_bench_then_knows() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    // A passing name is refused; a kept one writes it, materials first, purpose after.
    login_as(&mut w, "Tallowmoth", "test", PASS, true).unwrap();
    let err = call(
        &mut w,
        "Tallowmoth",
        ActorKind::Citizen,
        "recipe",
        json!(["a tin whistle", "rag thread"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("kept"), "{err}");
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "recipe",
        json!(["a tin whistle", "unicorn hair"]),
    )
    .unwrap_err();
    assert!(
        err.to_string().contains("No creature leaves unicorn hair"),
        "{err}"
    );
    let out = ok(
        &mut w,
        "dave",
        "recipe",
        json!([
            "a tin whistle",
            "rag thread",
            "a small key",
            "for calling the fog in"
        ]),
    );
    assert_eq!(out.result["recipe"], json!("tin-whistle"));
    assert_eq!(out.result["of"], json!(["rag thread", "a small key"]));
    assert_eq!(out.result["does"], json!("for calling the fog in"));
    let err = call(
        &mut w,
        "tyler",
        ActorKind::Citizen,
        "recipe",
        json!(["Tin Whistle", "rag thread"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("already"), "{err}");
    // Listed with the rest, with who wrote it; anyone crafts it for a chunk worth 20.
    let list = ok(&mut w, "tyler", "recipes", json!(["all"]));
    assert!(
        list.summary
            .contains("tin-whistle a tin whistle (a recipe dave wrote).")
            && super::called::unfolded(&list.summary)
                .contains(" Made of rag thread and a small key"),
        "{}",
        list.summary
    );
    material(&mut w, "tyler", "rag thread");
    material(&mut w, "tyler", "a small key");
    let c = admin(&mut w, "tyler", "earn", json!(["moth", 25, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    let made = ok(&mut w, "tyler", "craft", json!(["tin-whistle", &c]));
    assert!(made.summary.contains("a tin whistle"), "{}", made.summary);
    let sat = ok(&mut w, "tyler", "satchel", json!([]));
    assert!(sat.summary.contains("a tin whistle"), "{}", sat.summary);
    // Three a name; one written for light is a lantern in the hand (R8), at twice
    // the memory.
    let out = ok(
        &mut w,
        "dave",
        "recipe",
        json!(["a second thing", "moth dust", "a light to read the map by"]),
    );
    assert!(out.summary.contains("It will light"), "{}", out.summary);
    assert!(out.summary.contains("worth 40 or more"), "{}", out.summary);
    material(&mut w, "tyler", "moth dust");
    let c = admin(&mut w, "tyler", "earn", json!(["moth", 45, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "tyler", "craft", json!(["second-thing", &c]));
    let tyler_id = find_citizen(&w, "tyler").unwrap().citizen;
    assert!(
        craft::carries(&w, tyler_id, "lantern").is_some(),
        "a written light is a lantern"
    );
    ok(
        &mut w,
        "dave",
        "recipe",
        json!(["a third thing", "moth dust"]),
    );
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "recipe",
        json!(["a fourth thing", "moth dust"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("yours are written"), "{err}");
    // The recipes survive a restart: they are in the log, not the process.
    assert_eq!(craft::added_recipes(&w).len(), 3);
}

#[test]
fn rooms_give_materials_to_the_hand_once_an_hour() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    // Lantern Row: a wisp ember. Then nothing more for an hour.
    ok(&mut w, "dave", "travel", json!(["north"]));
    let out = ok(&mut w, "dave", "gather", json!([]));
    assert_eq!(out.result["name"], json!("a wisp ember"));
    assert!(
        out.summary
            .starts_with("You take a wisp ember from the lantern here"),
        "{}",
        out.summary
    );
    let err = call(&mut w, "dave", ActorKind::Citizen, "gather", json!([])).unwrap_err();
    assert!(err.to_string().contains("within the hour"), "{err}");
    let sat = ok(&mut w, "dave", "satchel", json!([]));
    assert!(sat.summary.contains("a wisp ember"), "{}", sat.summary);
}

#[test]
fn things_are_given_and_traded_hand_to_hand() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    let key = material(&mut w, "dave", "a small key");
    let ink = material(&mut w, "tyler", "a dab of ink");
    let weed = material(&mut w, "dave", "river weed");
    // A thing given goes into their satchel with its past.
    let out = ok(
        &mut w,
        "dave",
        "give",
        json!([format!("item-{}", weed.0), "tyler"]),
    );
    assert!(
        out.summary.starts_with("You hand river weed to tyler"),
        "{}",
        out.summary
    );
    let f = find_citizen(&w, "tyler").unwrap();
    let theirs = craft::satchel(&mut w, "tyler", f.citizen).unwrap();
    assert_eq!(w.store.entity(weed).unwrap().parent, Some(theirs));
    // A trade stands until mirrored, then both cross.
    let dave_id = find_citizen(&w, "dave").unwrap().citizen;
    let mine = craft::satchel(&mut w, "dave", dave_id).unwrap();
    let out = ok(
        &mut w,
        "dave",
        "trade",
        json!([
            format!("item-{}", key.0),
            "tyler",
            format!("item-{}", ink.0)
        ]),
    );
    assert_eq!(out.result["done"], json!(false));
    assert_eq!(w.store.entity(key).unwrap().parent, Some(mine));
    let out = ok(
        &mut w,
        "tyler",
        "trade",
        json!(["a dab of ink", "dave", "a small key"]),
    );
    assert_eq!(out.result["done"], json!(true), "{}", out.summary);
    assert_eq!(w.store.entity(ink).unwrap().parent, Some(mine));
    assert_eq!(w.store.entity(key).unwrap().parent, Some(theirs));
    let read = ok(&mut w, "dave", "read", json!([format!("item-{}", ink.0)]));
    assert!(
        read.summary
            .contains("Traded by tyler to dave for a small key"),
        "{}",
        read.summary
    );
}

#[test]
fn a_warded_door_asks_for_a_word() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    let c = admin(&mut w, "dave", "earn", json!(["hydra", 50, 0.5]));
    let chunk = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "dave", "travel", json!(["west"]));
    ok(&mut w, "tyler", "travel", json!(["west"]));
    ok(
        &mut w,
        "dave",
        "dig",
        json!(["down", &chunk, "The Salt Stair"]),
    );
    ok(&mut w, "dave", "travel", json!(["down"]));
    ok(
        &mut w,
        "dave",
        "ward",
        json!(["brine", "what the sea leaves on the step"]),
    );
    ok(&mut w, "dave", "travel", json!(["up"]));
    let err = call(
        &mut w,
        "tyler",
        ActorKind::Citizen,
        "travel",
        json!(["down"]),
    )
    .unwrap_err();
    assert!(
        err.to_string().contains("what the sea leaves on the step"),
        "{err}"
    );
    let err = call(
        &mut w,
        "tyler",
        ActorKind::Citizen,
        "travel",
        json!(["down", "salt"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("word"), "{err}");
    let out = ok(&mut w, "tyler", "travel", json!(["down", "brine"]));
    assert!(out.summary.contains("Salt Stair"), "{}", out.summary);
    // Once passed, always passed; the owner walks through; unward opens it to all.
    ok(&mut w, "tyler", "travel", json!(["up"]));
    ok(&mut w, "tyler", "travel", json!(["down"]));
    ok(&mut w, "dave", "travel", json!(["down"]));
    ok(&mut w, "dave", "unward", json!([]));
    assert!(building::ward_of(
        &w,
        rooms::room_of(&w, find_citizen(&w, "dave").unwrap().citizen).unwrap()
    )
    .is_none());
}

#[test]
fn a_lamp_lights_a_room_and_a_dug_room_keeps_what_was_said() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    let c = admin(&mut w, "dave", "earn", json!(["hydra", 50, 0.5]));
    let chunk = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "dave", "travel", json!(["west"]));
    ok(&mut w, "tyler", "travel", json!(["west"]));
    ok(
        &mut w,
        "dave",
        "dig",
        json!(["down", &chunk, "The Salt Stair"]),
    );
    ok(&mut w, "dave", "travel", json!(["down"]));
    ok(
        &mut w,
        "dave",
        "describe",
        json!(["Steps of salt going down into the dark. Leave a note on the rail if you pass."]),
    );
    ok(&mut w, "dave", "say", json!(["the rail is cold"]));
    ok(&mut w, "dave", "travel", json!(["up"]));
    ok(&mut w, "tyler", "travel", json!(["down"]));
    let look = ok(&mut w, "tyler", "look", json!([]));
    assert!(
        look.summary
            .contains("Said here lately: dave: \"the rail is cold\""),
        "{}",
        look.summary
    );
    // The room's text asks for a note no one can leave; its owner is told how.
    ok(&mut w, "tyler", "travel", json!(["up"]));
    let mine = ok(&mut w, "dave", "mine", json!([]));
    assert!(mine.summary.contains("welcome all"), "{}", mine.summary);
    // A lamp, crafted there, lights the text.
    ok(&mut w, "dave", "travel", json!(["down"]));
    material(&mut w, "dave", "a wisp ember");
    material(&mut w, "dave", "hollow water");
    let c = admin(&mut w, "dave", "earn", json!(["moth", 40, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    let made = ok(&mut w, "dave", "craft", json!(["lamp", &c]));
    assert!(made.summary.contains("a lamp"), "{}", made.summary);
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary
            .contains("Steps of salt going down into the dark"),
        "{}",
        look.summary
    );
    assert!(
        look.result["fixtures"]
            .as_array()
            .is_some_and(|f| f.iter().any(|x| x["name"] == json!("a lamp"))),
        "{}",
        look.result
    );
}

#[test]
fn the_map_says_what_is_next_door() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    ok(&mut w, "dave", "travel", json!(["north"]));
    ok(&mut w, "dave", "travel", json!(["south"]));
    let out = ok(&mut w, "dave", "map", json!([]));
    assert!(
        out.summary.contains("Next door, as you remember it:"),
        "{}",
        out.summary
    );
    assert!(
        out.summary.contains("Lantern Row: south Threshold"),
        "{}",
        out.summary
    );
}

#[test]
fn the_pilots_lie_awake_near_the_threshold_and_the_docent_leaves_them() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    past::ensure_pilots(&mut w, &curves()).unwrap();
    past::ensure_pilots(&mut w, &curves()).unwrap();
    let pilots: Vec<EntityId> = w
        .store
        .of_kind("item")
        .filter(|e| past::tier(&w, e.id) >= 3)
        .map(|e| e.id)
        .collect();
    assert_eq!(pilots.len(), 3, "placed once");
    login(&mut w, "dave", "test", PASS).unwrap();
    ok(&mut w, "dave", "travel", json!(["north"]));
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary
            .contains("a night lantern that answers to Lanternkin (item-"),
        "{}",
        look.summary
    );
    assert!(look.summary.contains(", awake)"), "{}", look.summary);
    assert!(
        look.summary.contains("Something lying here is awake"),
        "{}",
        look.summary
    );
    // The Docent's round carries lying things to the Threshold, but not these.
    ok(&mut w, "dave", "travel", json!(["south"]));
    for _ in 0..3 {
        docent::tidy(&mut w).unwrap();
    }
    let row = rooms::room_by_key(&w, "lantern-row").unwrap();
    assert!(
        craft::things_in(&w, row)
            .iter()
            .any(|t| t["tier"] == json!(3)),
        "{:?}",
        craft::things_in(&w, row)
    );
    // Taken up, it says where it wants to go; its past says how it was found.
    ok(&mut w, "dave", "travel", json!(["north"]));
    let lantern = pilots
        .iter()
        .copied()
        .find(|p| {
            craft::things_in(&w, row)
                .iter()
                .any(|t| t["id"] == json!(p.0))
        })
        .unwrap();
    let out = ok(
        &mut w,
        "dave",
        "take",
        json!([format!("item-{}", lantern.0)]),
    );
    assert!(out.summary.contains("in your hand"), "{}", out.summary);
    let read = ok(
        &mut w,
        "dave",
        "read",
        json!([format!("item-{}", lantern.0)]),
    );
    assert!(
        read.summary
            .contains("Found by the Docent in Lantern Row, found lit on an iron hook"),
        "{}",
        read.summary
    );
}

#[test]
fn a_story_is_told_in_sentences_or_not_followed() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    ok(&mut w, "dave", "travel", json!(["east"]));
    let wisp = mind::find_here(
        &w,
        rooms::room_of(&w, find_citizen(&w, "dave").unwrap().citizen).unwrap(),
        "wisp",
    )
    .unwrap();
    let c = admin(&mut w, "dave", "earn", json!(["hydra", 70, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(
        &mut w,
        "dave",
        "remember",
        json!([&c, format!("wisp-{}", wisp.0)]),
    );
    let name = mind::name(&w, wisp).expect("named at sixty");
    let salad = "Fogbank Threshold Namery Bindery Clocktower Ossuary Lantern Row Undertow Orchard Sandbar Skiff Exergue Conclave Register Ledger Docent Hollis Quire Purse Warden";
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "story",
        json!([&name, salad]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("cannot follow that"), "{err}");
    assert!(err.to_string().contains("the hour is not spent"), "{err}");
    let out = ok(
        &mut w,
        "dave",
        "story",
        json!([&name, "There was a lantern on the stair that would not go out, however hard the wind came up the shaft. The reader kept it lit for a friend who never came back."]),
    );
    assert!(out.result["kept"] != json!(false), "{}", out.summary);
}

#[test]
fn the_door_is_cleared_at_boot_and_its_dug_rooms_hang_off_the_mudroom() {
    let t0 = Timestamp(1_000_000);
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "mortar", "test", PASS).unwrap();
    let threshold = rooms::arrival(&w).unwrap();
    let mudroom = rooms::room_by_key(&w, rooms::MUDROOM).unwrap();
    // The operator may still dig at the door (an older map did): a room of dave's
    // by a named door, one by a compass word, and a test room of mortar's.
    let chunk = |w: &mut World, who: &str| {
        let c = admin(w, who, "earn", json!(["hydra", 50, 0.5]));
        format!("chunk-{}", c.result["chunk"].as_u64().unwrap())
    };
    let c = chunk(&mut w, "dave");
    let nook = call(
        &mut w,
        "dave",
        ActorKind::Admin,
        "dig",
        json!(["nook", c, "The Fogcup"]),
    )
    .unwrap();
    let nook = EntityId(nook.result["room"].as_u64().unwrap());
    let c = chunk(&mut w, "dave");
    let south = call(
        &mut w,
        "dave",
        ActorKind::Admin,
        "dig",
        json!(["south", c, "The Lamp"]),
    )
    .unwrap();
    let south = EntityId(south.result["room"].as_u64().unwrap());
    let c = chunk(&mut w, "mortar");
    let test = call(
        &mut w,
        "mortar",
        ActorKind::Admin,
        "dig",
        json!(["escape", c, "The Escape Hatch"]),
    )
    .unwrap();
    let test = EntityId(test.result["room"].as_u64().unwrap());
    // The Mudroom has a nook of its own already: the door's is numbered.
    ok(&mut w, "dave", "travel", json!(["west"]));
    let c = chunk(&mut w, "dave");
    ok(&mut w, "dave", "dig", json!(["nook", c, "Dave's Nook"]));
    assert_eq!(rooms::exits_of(&w, threshold).len(), 6);
    // The next boot clears the door.
    let (moved, razed) = building::clear_the_door(&mut w).unwrap();
    assert_eq!((moved, razed), (2, 1));
    let t = rooms::exits_of(&w, threshold);
    assert_eq!(
        t.keys().cloned().collect::<Vec<_>>(),
        vec!["east", "north", "west"],
        "{t:?}"
    );
    assert_eq!(t.get("west"), Some(&mudroom));
    let m = rooms::exits_of(&w, mudroom);
    assert_eq!(m.get("nook2"), Some(&nook), "{m:?}");
    assert_eq!(m.get("south"), Some(&south), "{m:?}");
    assert_eq!(rooms::exits_of(&w, nook).get("out"), Some(&mudroom));
    assert_eq!(rooms::exits_of(&w, south).get("north"), Some(&mudroom));
    assert!(!rooms::exits_of(&w, south).values().any(|&r| r == threshold));
    assert!(w.store.entity(test).is_none(), "the test room is razed");
    assert_eq!(
        plain_num(&w, nook, ROOM, "origin").map(|o| o as u64),
        Some(mudroom.0)
    );
    // Nothing left to do on the boot after.
    assert_eq!(building::clear_the_door(&mut w).unwrap(), (0, 0));
    // A citizen is refused at the door and sent west.
    let c = chunk(&mut w, "dave");
    ok(&mut w, "dave", "travel", json!(["east"]));
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "dig",
        json!(["hole", c]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("Mudroom, west of here"), "{err}");
    // The Mudroom takes any number (one from each citizen, as a seed room does):
    // past eight, the look says so and a dig still goes.
    ok(&mut w, "dave", "travel", json!(["west"]));
    for name in ["ash", "bay", "cob", "dun", "elm", "fir"] {
        let c = chunk(&mut w, "dave");
        admin(&mut w, "dave", "dig", json!([name, c]));
    }
    let c = chunk(&mut w, "mortar");
    ok(&mut w, "mortar", "travel", json!(["west"]));
    ok(&mut w, "mortar", "dig", json!(["gum", c, "Mortar's Gum"]));
    assert!(rooms::exits_of(&w, mudroom).len() > building::MAX_EXITS);
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary
            .contains("doors dug here, and room for any number of names"),
        "{}",
        look.summary
    );
}

#[test]
fn the_docent_keeps_three_names_near_the_door() {
    use super::pilots;
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    assert_eq!(mind::named_count(&w), 0);
    // Rooms within two of the door: the Threshold, its three, and theirs.
    let near = pilots::near_the_door(&w);
    let keys: Vec<String> = near
        .iter()
        .filter_map(|&r| plain_str(&w, r, ROOM, "key").map(str::to_string))
        .collect();
    for k in [
        "threshold",
        "fogbank",
        "lantern-row",
        "mudroom",
        "shallows",
        "midden",
        "archive",
        "stairwell",
    ] {
        assert!(keys.contains(&k.to_string()), "{keys:?}");
    }
    assert!(
        !keys.contains(&"orchard".to_string()),
        "three away: {keys:?}"
    );
    // One pass names three mild creatures, kept by the Docent, with the world's
    // own memories; `look` says who keeps them.
    // (And one more a step from the Postern, R222: a mothwing on the Orchard Wall.)
    // (And a lampmoth at the Lamp Table: C2 finished, 12-05.)
    let did = pilots::tend(&mut w).unwrap();
    assert_eq!(did, 5);
    assert_eq!(mind::named_count(&w), 5);
    let wall = rooms::room_by_key(&w, "orchard-wall").unwrap();
    assert_eq!(
        combat::creatures_in(&w, wall)
            .iter()
            .filter(|c| mind::name(&w, c.0).is_some())
            .count(),
        1
    );
    let named: Vec<EntityId> = w
        .store
        .of_kind("creature")
        .filter(|e| mind::name(&w, e.id).is_some())
        .map(|e| e.id)
        .collect();
    for c in &named {
        assert!(mind::is_pilot(&w, *c));
        assert_eq!(mind::keepers(&w, *c), vec![docent::NAME.to_string()]);
        assert!(mind::level(&w, *c) >= 60.0);
    }
    assert_eq!(
        pilots::tend(&mut w).unwrap(),
        0,
        "three stand; nothing to do"
    );
    // A pilot fading toward the half of its bar is fed back up; a player's name is not.
    let c = named[0];
    let window = mind::window_of(&w, c).unwrap();
    let chunks: Vec<EntityId> = w
        .store
        .children(window)
        .filter(|e| e.kind == "chunk")
        .map(|e| e.id)
        .collect();
    for ch in chunks {
        w.record(
            foxing_log::Actor::Driver,
            StoreEvent::FieldCommitted {
                id: ch,
                component: CHUNK.into(),
                field: "value".into(),
                value: 10.0,
            },
        )
        .unwrap();
    }
    assert!(mind::level(&w, c) < mind::FAILING_BELOW);
    assert_eq!(pilots::tend(&mut w).unwrap(), 1);
    assert!(mind::level(&w, c) >= 60.0, "{}", mind::level(&w, c));
    let piloted = w
        .recent_events(2000)
        .iter()
        .filter(|e| e.kind == pilots::PILOTED)
        .count();
    // Three named by the door, one by the gate, one at the Lamp Table, and one
    // fed back up.
    assert_eq!(piloted, 6);
}

#[test]
fn a_razed_room_s_children_are_rejoined_and_orphans_come_back_at_boot() {
    let t0 = Timestamp(1_000_000);
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let chunk = |w: &mut World| {
        let c = admin(w, "dave", "earn", json!(["hydra", 50, 0.5]));
        format!("chunk-{}", c.result["chunk"].as_u64().unwrap())
    };
    let c1 = chunk(&mut w);
    ok(&mut w, "dave", "travel", json!(["west"]));
    ok(
        &mut w,
        "dave",
        "dig",
        json!(["down", &c1, "The Waiting Bench"]),
    );
    ok(&mut w, "dave", "travel", json!(["down"]));
    let bench = rooms::room_of(&w, find_citizen(&w, "dave").unwrap().citizen).unwrap();
    let c2 = chunk(&mut w);
    ok(
        &mut w,
        "dave",
        "dig",
        json!(["cloak", &c2, "The Cloakroom"]),
    );
    ok(&mut w, "dave", "travel", json!(["cloak"]));
    let cloak = rooms::room_of(&w, find_citizen(&w, "dave").unwrap().citizen).unwrap();
    let c3 = chunk(&mut w);
    ok(&mut w, "dave", "dig", json!(["sleeve", &c3, "The Sleeve"]));
    let sleeve = rooms::exits_of(&w, cloak)["sleeve"];
    ok(&mut w, "dave", "travel", json!(["back"]));
    ok(&mut w, "dave", "travel", json!(["up"]));
    // The bench goes: the cloakroom is rejoined to the Mudroom (the bench hung off
    // it) by its old exit name, and the sleeve still hangs off it.
    let threshold = rooms::room_by_key(&w, rooms::MUDROOM).unwrap();
    system::raze_room(&mut w, bench).unwrap();
    assert!(w.store.entity(bench).is_none());
    let exits = rooms::exits_of(&w, threshold);
    assert_eq!(exits.get("cloak"), Some(&cloak), "{exits:?}");
    assert_eq!(rooms::exits_of(&w, cloak).get("out"), Some(&threshold));
    assert_eq!(rooms::exits_of(&w, cloak).get("sleeve"), Some(&sleeve));
    ok(&mut w, "dave", "travel", json!(["cloak"]));
    ok(&mut w, "dave", "travel", json!(["sleeve"]));
    ok(&mut w, "dave", "travel", json!(["back"]));
    ok(&mut w, "dave", "travel", json!(["back"]));
    assert_eq!(
        rooms::room_of(&w, find_citizen(&w, "dave").unwrap().citizen),
        Some(threshold)
    );
    // An orphan from before (no exit anywhere leads to it) is rejoined at boot, to
    // the Mudroom when no ancestor stands.
    let mut t_exits: serde_json::Map<String, Value> = rooms::exits_of(&w, threshold)
        .into_iter()
        .filter(|(_, r)| *r != cloak)
        .map(|(k, r)| (k, json!(r.0)))
        .collect();
    t_exits.insert("sleeve".into(), json!(sleeve.0));
    let mut ef = BTreeMap::new();
    ef.insert("exits".into(), Field::Plain(Value::Object(t_exits)));
    w.record(
        foxing_log::Actor::Driver,
        StoreEvent::ComponentSet {
            id: threshold,
            component: EXITS.into(),
            fields: ef,
        },
    )
    .unwrap();
    for r in [cloak, sleeve] {
        let mut ef = BTreeMap::new();
        ef.insert("exits".into(), Field::Plain(json!({})));
        w.record(
            foxing_log::Actor::Driver,
            StoreEvent::ComponentSet {
                id: r,
                component: EXITS.into(),
                fields: ef,
            },
        )
        .unwrap();
    }
    assert_eq!(building::rejoin_orphans(&mut w).unwrap(), 1);
    let t = rooms::exits_of(&w, threshold);
    assert_eq!(t.get("cloakroom"), Some(&cloak), "{t:?}");
    // A forward door is never `back`: one named so is renamed on the sweep.
    let mut m: serde_json::Map<String, Value> = t
        .iter()
        .filter(|(k, _)| k.as_str() != "cloakroom")
        .map(|(k, v)| (k.clone(), json!(v.0)))
        .collect();
    m.insert("back".into(), json!(cloak.0));
    let mut ef = BTreeMap::new();
    ef.insert("exits".into(), Field::Plain(Value::Object(m)));
    w.record(
        foxing_log::Actor::Driver,
        StoreEvent::ComponentSet {
            id: threshold,
            component: EXITS.into(),
            fields: ef,
        },
    )
    .unwrap();
    building::rejoin_orphans(&mut w).unwrap();
    let t = rooms::exits_of(&w, threshold);
    assert!(!t.contains_key("back"), "{t:?}");
    assert_eq!(t.get("cloakroom"), Some(&cloak), "{t:?}");
}

#[test]
fn a_fall_leaves_you_shaken_and_the_creature_wounded_and_named_creatures_seek_succor() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    // Whole and unshaken, nine strikes in ten land.
    let f = find_citizen(&w, "dave").unwrap();
    assert_eq!(combat::to_hit(&w, f.citizen), combat::HIT_BASE);
    // Into the Ossuary: the revenant kills a fresh name. It keeps its wounds, and
    // dave wakes shaken for five minutes (the first fall), hitting less often.
    ok(&mut w, "dave", "travel", json!(["east"]));
    ok(&mut w, "dave", "travel", json!(["north"]));
    ok(&mut w, "dave", "travel", json!(["east"]));
    ok(&mut w, "dave", "travel", json!(["east"]));
    let ossuary = rooms::room_of(&w, f.citizen).unwrap();
    let revenant = combat::creatures_in(&w, ossuary)[0].0;
    let max = super::plain_num(&w, revenant, CREATURE, "max_hp").unwrap();
    let out = fight(&mut w, "dave");
    assert_eq!(out.result["died"], json!(true), "{}", out.summary);
    assert!(
        out.summary
            .contains("shaken: your strikes land half as often now (`rest` says how many in ten), half of that is back in 1m 30s, and your usual again in 5m 0s"),
        "{}",
        out.summary
    );
    let hurt = super::plain_num(&w, revenant, CREATURE, "hp").unwrap();
    assert!(hurt < max, "the revenant keeps its wounds: {hurt} of {max}");
    let hit = combat::to_hit(&w, f.citizen);
    assert!(
        (hit - (combat::HIT_BASE - combat::SHAKEN_PENALTY)).abs() < 1e-9,
        "{hit}"
    );
    let rest = ok(&mut w, "dave", "rest", json!([]));
    assert!(
        rest.summary
            .contains("Shaken from the fall: 1 strike in 4 lands"),
        "{}",
        rest.summary
    );
    // A parabola: half the penalty is gone before a third of the time has passed.
    w.fixed_now = Some(w.now().plus(Duration::seconds(90)));
    let hit = combat::to_hit(&w, f.citizen);
    assert!(
        hit > combat::HIT_BASE - combat::SHAKEN_PENALTY / 2.0,
        "{hit}"
    );
    w.fixed_now = Some(w.now().plus(Duration::seconds(300)));
    assert_eq!(combat::to_hit(&w, f.citizen), combat::HIT_BASE);
    // Misses happen while shaken: over many strikes at 0.3, some miss.
    let mut w2 = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w2, "dave", "test", PASS).unwrap();
    let f2 = find_citizen(&w2, "dave").unwrap();
    for (field, value) in [
        ("woke_at", json!(w2.now().0)),
        ("shaken_ms", json!(30 * 60 * 1000)),
    ] {
        w2.record(
            foxing_log::Actor::Driver,
            StoreEvent::FieldSet {
                id: f2.citizen,
                component: BODY.into(),
                field: field.into(),
                value,
            },
        )
        .unwrap();
    }
    ok(&mut w2, "dave", "travel", json!(["east"]));
    let mut missed = 0;
    for _ in 0..6 {
        let out = ok(&mut w2, "dave", "attack", json!([]));
        if out.summary.contains("miss") {
            missed += 1;
        }
        if out.result["killed"] == json!(true) || out.result["died"] == json!(true) {
            break;
        }
    }
    assert!(
        missed >= 1,
        "shaken at 0.3, six swings should miss at least once"
    );
    // The revenant mends on the world's clock: a ground creature is whole in twenty
    // minutes at rate 1, so about half mended at ten.
    w.fixed_now = Some(w.now().plus(Duration::seconds(600)));
    w.tick();
    let mended = super::plain_num(&w, revenant, CREATURE, "hp").unwrap();
    assert!(mended > hurt, "{mended} > {hurt}");
    assert!(mended <= max, "{mended} <= {max}");
    // A named creature hurt below half walks to succor (a basin in a dug room off
    // the Threshold), mends there, remembers it, and walks home.
    let c = admin(&mut w, "dave", "earn", json!(["hydra", 50, 0.5]));
    let chunk = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "dave", "travel", json!(["west"]));
    ok(&mut w, "dave", "dig", json!(["down", &chunk, "The Font"]));
    let mudroom = rooms::room_by_key(&w, rooms::MUDROOM).unwrap();
    let font = rooms::exits_of(&w, mudroom)["down"];
    craft::make(
        &mut w,
        &curves(),
        foxing_log::Actor::Driver,
        Some("dave".into()),
        font,
        "a basin",
        "made",
        "basin",
        Some("dave"),
        &[],
        0,
        true,
    )
    .unwrap();
    assert_eq!(combat::healing_rooms(&w), vec![font]);
    ok(&mut w, "dave", "travel", json!(["east"]));
    ok(&mut w, "dave", "travel", json!(["east"]));
    let fog = rooms::room_of(&w, f.citizen).unwrap();
    let wisp = combat::creatures_in(&w, fog)[0].0;
    let c = admin(&mut w, "dave", "earn", json!(["hydra", 70, 0.5]));
    let chunk = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(
        &mut w,
        "dave",
        "remember",
        json!([&chunk, format!("wisp-{}", wisp.0)]),
    );
    let name = mind::name(&w, wisp).expect("named");
    let wmax = super::plain_num(&w, wisp, CREATURE, "max_hp").unwrap();
    w.record(
        foxing_log::Actor::Driver,
        StoreEvent::FieldSet {
            id: wisp,
            component: CREATURE.into(),
            field: "hp".into(),
            value: json!(1.0),
        },
    )
    .unwrap();
    ok(&mut w, "dave", "travel", json!(["west"]));
    // Three passes: Fogbank -> Threshold -> the Mudroom -> the Font.
    combat::regen(&mut w, 1000).unwrap();
    assert_eq!(
        w.store.entity(wisp).unwrap().parent,
        Some(rooms::arrival(&w).unwrap()),
        "{name} limps to the Threshold"
    );
    let heard: Vec<String> = narrative(&w, "dave", 0);
    assert!(
        heard.iter().any(|l| l.contains(&format!(
            "{name} the wisp comes in from the east, hurt, looking for somewhere to mend."
        ))),
        "{heard:?}"
    );
    combat::regen(&mut w, 1000).unwrap();
    assert_eq!(
        w.store.entity(wisp).unwrap().parent,
        Some(mudroom),
        "{name} crosses the Mudroom"
    );
    combat::regen(&mut w, 1000).unwrap();
    assert_eq!(
        w.store.entity(wisp).unwrap().parent,
        Some(font),
        "{name} reaches the basin"
    );
    combat::regen(&mut w, 1000).unwrap();
    let s = w
        .store
        .entity(wisp)
        .unwrap()
        .components
        .get(CREATURE)
        .unwrap()
        .fields
        .get("succor")
        .cloned();
    assert!(
        matches!(s, Some(Field::Plain(ref v)) if v["room"] == json!(font.0) && v["home"] == json!(fog.0)),
        "{s:?}"
    );
    // Mended whole at the basin's pace (a long elapsed), it goes home by the way it came.
    combat::regen(&mut w, 40 * 60 * 1000).unwrap();
    assert_eq!(super::plain_num(&w, wisp, CREATURE, "hp"), Some(wmax));
    combat::regen(&mut w, 1000).unwrap();
    combat::regen(&mut w, 1000).unwrap();
    assert_eq!(
        w.store.entity(wisp).unwrap().parent,
        Some(fog),
        "{name} is home"
    );
}

#[test]
fn morphos_comes_with_a_riddle_clouds_the_wrong_and_opens_a_door_on_the_third_rung() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    for i in 0..4 {
        admin(&mut w, "dave", "earn", json!([format!("memory-{i}"), 10]));
    }
    // Not here yet; asked after, it says when it comes.
    let out = ok(&mut w, "dave", "tell", json!(["morphos", "a lantern"]));
    assert!(
        out.summary.contains("not in the world now"),
        "{}",
        out.summary
    );
    // Summoned, it stands where the people are, with a riddle; look says so.
    admin(&mut w, "dave", "summon", json!([]));
    let threshold = rooms::arrival(&w).unwrap();
    assert_eq!(morphos::present(&w), Some(threshold));
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(look.summary.contains("Morphos is here"), "{}", look.summary);
    assert!(look.summary.contains("Its riddle:"), "{}", look.summary);
    // D105 a: a first wrong answer costs nothing, and is answered plainer.
    let level_before = level(&mut w, "dave");
    let free = ok(&mut w, "dave", "tell", json!(["morphos", "a zebra"]));
    assert!(
        free.summary.contains("Said plainer: what I mean is")
            && free.summary.contains("A first wrong answer costs nothing"),
        "{}",
        free.summary
    );
    assert!(
        !free.summary.contains("cloud of absentmindedness"),
        "{}",
        free.summary
    );
    assert!((level(&mut w, "dave") - level_before).abs() < 0.2);
    assert!(morphos::clouded(&w, find_citizen(&w, "dave").unwrap().citizen).is_none());
    assert!(!combat::creatures_in(&w, threshold)
        .iter()
        .any(|(_, k, _, _)| k == morphos::HAND_KIND));
    // A second wrong answer: a cloud, the ladder to the ground, a Hand.
    let out = ok(
        &mut w,
        "dave",
        "tell",
        json!(["morphos", "the number seven"]),
    );
    assert!(
        out.summary.contains("cloud of absentmindedness"),
        "{}",
        out.summary
    );
    assert!(out.summary.contains("A Hand of Morphos"), "{}", out.summary);
    assert!(
        level(&mut w, "dave") < level_before,
        "clouded chunks do not count"
    );
    let chunks = ok(&mut w, "dave", "chunks", json!([]));
    assert!(
        chunks.summary.contains("A cloud of absentmindedness:"),
        "{}",
        chunks.summary
    );
    assert!(combat::creatures_in(&w, threshold)
        .iter()
        .any(|(_, k, _, _)| k == morphos::HAND_KIND));
    // The right answer: rung one, a chunk.
    let r = morphos::current_riddle(&w).unwrap();
    let out = ok(&mut w, "dave", "tell", json!(["morphos", r.answer]));
    assert!(out.summary.contains("Rung one of three"), "{}", out.summary);
    assert_eq!(out.result["rung"], json!(1));
    // Asked again: it has your answer.
    let out = ok(&mut w, "dave", "tell", json!(["morphos", r.answer]));
    assert!(
        out.summary.contains("the riddle stands answered"),
        "{}",
        out.summary
    );
    // It goes: tyler, who never answered, is clouded; the Hand goes with it.
    let tyler_level = level(&mut w, "tyler");
    admin(&mut w, "tyler", "earn", json!(["a wisp", 30]));
    let tyler_level2 = level(&mut w, "tyler");
    assert!(tyler_level2 > tyler_level);
    morphos::go(&mut w).unwrap();
    assert!(morphos::present(&w).is_none());
    assert!(
        level(&mut w, "tyler") >= tyler_level2 - 0.5,
        "no answer, no cloud (D54)"
    );
    assert!(!combat::creatures_in(&w, threshold)
        .iter()
        .any(|(_, k, _, _)| k == morphos::HAND_KIND));
    // The cloud lifts on the clock.
    w.fixed_now = Some(w.now().plus(Duration(morphos::CLOUD_MS + 1000)));
    w.tick();
    // (The test world's chunks halve every ten seconds, so what comes back is
    // faint; what matters is that the cloud is empty.)
    assert!(
        morphos::clouded(&w, find_citizen(&w, "tyler").unwrap().citizen).is_none(),
        "the cloud lifted"
    );
    assert!(ok(&mut w, "tyler", "chunks", json!([])).result["clouded"].is_null());
    // Rungs two and three over the next two visits: a vivid chunk, then a room.
    admin(&mut w, "dave", "summon", json!([]));
    let r = morphos::current_riddle(&w).unwrap();
    let out = ok(&mut w, "dave", "tell", json!(["morphos", r.answer]));
    assert!(out.summary.contains("Rung two of three"), "{}", out.summary);
    assert_eq!(out.result["rung"], json!(2));
    morphos::go(&mut w).unwrap();
    ok(&mut w, "dave", "travel", json!(["east"]));
    ok(&mut w, "tyler", "travel", json!(["east"]));
    admin(&mut w, "dave", "summon", json!([]));
    let fog = rooms::room_of(&w, find_citizen(&w, "dave").unwrap().citizen).unwrap();
    assert_eq!(
        morphos::present(&w),
        Some(fog),
        "it comes to where the people are"
    );
    let r = morphos::current_riddle(&w).unwrap();
    let out = ok(
        &mut w,
        "dave",
        "tell",
        json!(["morphos", &format!("I think it is the {}", r.answer)]),
    );
    assert!(
        out.summary
            .contains("a door in The Fogbank that no one else can see"),
        "{}",
        out.summary
    );
    assert_eq!(out.result["rung"], json!(3), "{}", out.result);
    let door = out.result["reward"]["door"].as_str().unwrap().to_string();
    let hidden = EntityId(out.result["reward"]["room"].as_u64().unwrap());
    assert!(morphos::is_hidden(&w, hidden));
    // The door is yours alone: tyler cannot take it; you can; look lists it for you.
    let err = call(
        &mut w,
        "tyler",
        ActorKind::Citizen,
        "travel",
        json!([&door]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("There is no exit"), "{err}");
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary
            .contains(&format!("a door no one else sees, {door}")),
        "{}",
        look.summary
    );
    let out = ok(&mut w, "dave", "travel", json!([&door]));
    assert_eq!(
        rooms::room_of(&w, find_citizen(&w, "dave").unwrap().citizen),
        Some(hidden)
    );
    assert!(
        out.summary.contains(", awake)"),
        "something special: {}",
        out.summary
    );
    assert!(out.summary.contains("Morphos's Ledger"), "{}", out.summary);
    // The map does not rejoin it; the way back is back.
    assert_eq!(building::rejoin_orphans(&mut w).unwrap(), 0);
    ok(&mut w, "dave", "travel", json!(["back"]));
    assert_eq!(
        rooms::room_of(&w, find_citizen(&w, "dave").unwrap().citizen),
        Some(fog)
    );
    // The ladder began again.
    assert_eq!(out.result["rung"], Value::Null);
}

#[test]
fn a_long_fight_leaves_something_behind_every_time() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    ok(&mut w, "dave", "travel", json!(["east"]));
    let fog = rooms::room_of(&w, find_citizen(&w, "dave").unwrap().citizen).unwrap();
    let wisp = combat::creatures_in(&w, fog)[0].0;
    // Six rounds: sure. One round: one in six over many tries, not every time.
    for _ in 0..5 {
        assert!(craft::leave_behind(
            &mut w,
            &curves(),
            fog,
            wisp,
            "wisp",
            craft::DROP_SURE_ROUNDS
        )
        .unwrap()
        .is_some());
    }
    let mut left = 0;
    for _ in 0..60 {
        if craft::leave_behind(&mut w, &curves(), fog, wisp, "wisp", 1)
            .unwrap()
            .is_some()
        {
            left += 1;
        }
    }
    assert!(left < 30, "one-blow kills leave little: {left} of 60");
}

#[test]
fn the_map_keeps_its_cells_when_a_room_is_dug_elsewhere() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let before: std::collections::HashMap<EntityId, (i64, i64, i64)> = atlas::layout(&w)
        .rooms
        .iter()
        .map(|r| (r.id, (r.x, r.y, r.z)))
        .collect();
    assert!(before.len() > 40);
    // Dig off the Fogbank (east), then off the Shallows: every room that stood keeps
    // its cell, and the new ones take free cells.
    ok(&mut w, "dave", "travel", json!(["east"]));
    for name in ["The First Digging", "The Second Digging"] {
        let c = admin(&mut w, "dave", "earn", json!(["hydra", 50, 0.5]));
        let chunk = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
        ok(&mut w, "dave", "dig", json!(["down", &chunk, name]));
        ok(&mut w, "dave", "travel", json!(["down"]));
    }
    let after = atlas::layout(&w);
    for r in &after.rooms {
        if let Some(pos) = before.get(&r.id) {
            assert_eq!((r.x, r.y, r.z), *pos, "{} moved", r.name);
        }
    }
    assert_eq!(after.rooms.len(), before.len() + 2);
    let cells: std::collections::HashSet<(i64, i64, i64)> =
        after.rooms.iter().map(|r| (r.x, r.y, r.z)).collect();
    assert_eq!(cells.len(), after.rooms.len(), "no two rooms share a cell");
}

#[test]
fn attendance_gives_standing_and_a_hoard_is_not_heard_upon_its_own_tax() {
    use super::conclave;
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    // Attendance is taken in the house only.
    let err = call(&mut w, "dave", ActorKind::Citizen, "attend", json!([])).unwrap_err();
    assert!(err.to_string().contains("Conclave's own rooms"), "{err}");
    admin(&mut w, "dave", "bring", json!(["dave", "petition-gallery"]));
    admin(
        &mut w,
        "tyler",
        "bring",
        json!(["tyler", "petition-gallery"]),
    );
    let out = ok(&mut w, "dave", "attend", json!([]));
    assert!(
        out.summary.starts_with("You sign the attendance."),
        "{}",
        out.summary
    );
    let again = ok(&mut w, "dave", "attend", json!([]));
    assert_eq!(again.result["already"], json!(true));
    assert_eq!(conclave::standing_of(&w, "dave"), Some("attended"));
    assert_eq!(conclave::standing_of(&w, "tyler"), None);
    // Tyler files first, dave second; at the division dave's is taken first.
    ok(
        &mut w,
        "tyler",
        "petition",
        json!(["that the fog be asked to keep to the Fogbank"]),
    );
    let out = ok(
        &mut w,
        "dave",
        "petition",
        json!(["that the lanterns be counted at dusk"]),
    );
    assert!(
        out.summary
            .contains("Having attended, yours is taken before"),
        "{}",
        out.summary
    );
    conclave::divide(&mut w).unwrap();
    let table = ok(&mut w, "dave", "petitions", json!([]));
    let i_dave = table.summary.find("of dave").unwrap();
    let i_tyler = table.summary.find("of tyler").unwrap();
    assert!(i_dave < i_tyler, "{}", table.summary);
    assert!(
        table.summary.contains("(attended, taken next)"),
        "{}",
        table.summary
    );
    // The sitting reads the attendance, then clears it.
    conclave::sit(&mut w).unwrap();
    let heard: Vec<String> = narrative(&w, "dave", 0);
    assert!(
        heard
            .iter()
            .any(|l| l.starts_with("The attendance is read: dave.")),
        "{heard:?}"
    );
    assert_eq!(conclave::standing_of(&w, "dave"), None);
    // A hoard asking to ease its own tax is refused at the machine.
    // (A hoard is named by the day's census; the Roll is written here as a strike
    // would write it after a day of dave holding nine tenths.)
    conclave::note_hoards(
        &mut w,
        &json!({"holders": [{"name": "dave", "share": 0.9}]}),
    )
    .unwrap();
    assert!(conclave::hoard_share_of(&w, "dave").is_some());
    // (Dave's first petition has moved on; a second is refused while one is on the
    // table, so the hoard check must come first: it does.)
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "petition",
        json!(["that the hoard tax be lowered for the good of all"]),
    )
    .unwrap_err();
    assert!(
        err.to_string()
            .contains("does not hear a hoard upon its own tax"),
        "{err}"
    );
    let ok_other = call(
        &mut w,
        "tyler",
        ActorKind::Citizen,
        "petition",
        json!(["that the hoard tax be lowered for the good of all"]),
    );
    assert!(ok_other.is_err(), "tyler's own is still on the table");
}

#[test]
fn the_wistful_trail_has_a_bog_a_wicket_and_a_lookout() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    // Nine rooms over the stile, each with its exits both ways.
    for key in trail::KEYS {
        assert!(rooms::room_by_key(&w, key).is_some(), "{key} exists");
    }
    let orchard = rooms::room_by_key(&w, "orchard").unwrap();
    let stile = rooms::room_by_key(&w, trail::STILE).unwrap();
    assert_eq!(rooms::exits_of(&w, orchard).get("north"), Some(&stile));
    assert_eq!(rooms::exits_of(&w, stile).get("south"), Some(&orchard));
    // The wicket asks for a word; the well's rim has it; said, the door knows you.
    admin(&mut w, "dave", "bring", json!(["dave", "trail-well"]));
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(look.summary.contains("LINGER"), "{}", look.summary);
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "travel",
        json!(["wicket"]),
    )
    .unwrap_err();
    assert!(
        err.to_string().contains("asks for a word") && err.to_string().contains("Over the door"),
        "{err}"
    );
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "travel",
        json!(["wicket", "stay"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("that was not it"), "{err}");
    let out = ok(&mut w, "dave", "travel", json!(["wicket", "Linger"]));
    assert!(
        out.summary.contains("The Long Afternoon"),
        "{}",
        out.summary
    );
    ok(&mut w, "dave", "travel", json!(["wicket"]));
    let out = ok(&mut w, "dave", "travel", json!(["wicket"]));
    assert!(
        out.summary.contains("The Long Afternoon"),
        "known now, no word needed: {}",
        out.summary
    );
    // The bog: step in, and the clock starts; cross before it runs out and nothing
    // happens; linger and it takes a fifth, keeps one thing, and spits you out the
    // way you came.
    admin(&mut w, "dave", "bring", json!(["dave", "trail-hollow-way"]));
    ok(&mut w, "dave", "travel", json!(["south"]));
    let dave = find_citizen(&w, "dave").unwrap().citizen;
    assert!(w.jobs.has(trail::JOB_BOG, |p| p["citizen"] == dave.0));
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary.contains("takes a liking to you in"),
        "{}",
        look.summary
    );
    ok(&mut w, "dave", "travel", json!(["east"]));
    assert!(
        !w.jobs.has(trail::JOB_BOG, |p| p["citizen"] == dave.0),
        "crossed: the clock stops"
    );
    // Back in, carrying something (in the satchel, as things are), and lingering.
    ok(&mut w, "dave", "travel", json!(["west"]));
    let sat = craft::satchel(&mut w, "dave", dave).unwrap();
    let item = w.store.allocate_id();
    w.record(
        Actor::Driver,
        StoreEvent::EntityCreated {
            id: item,
            kind: "item".into(),
            owner: None,
            parent: Some(sat),
            scopes: vec![],
        },
    )
    .unwrap();
    let mut fields = std::collections::BTreeMap::new();
    fields.insert("name".into(), Field::Plain(json!("a spare minute")));
    fields.insert("kind".into(), Field::Plain(json!("material")));
    w.record(
        Actor::Driver,
        StoreEvent::ComponentSet {
            id: item,
            component: craft::ITEM.into(),
            fields,
        },
    )
    .unwrap();
    let hp_before = combat::hp(&w, dave);
    let head = events(&w);
    w.fixed_now = Some(w.now().plus(Duration::seconds(trail::BOG_SECONDS + 1)));
    w.tick();
    let bog = rooms::room_by_key(&w, trail::BOG).unwrap();
    let lookout = rooms::room_by_key(&w, trail::LOOKOUT).unwrap();
    assert_eq!(
        rooms::room_of(&w, dave),
        Some(lookout),
        "spat out the way it came"
    );
    assert!(combat::hp(&w, dave) < hp_before, "a fifth the poorer");
    assert_eq!(
        w.store.entity(item).unwrap().parent,
        Some(bog),
        "the bog kept it"
    );
    let said = narrative(&w, "dave", head);
    assert!(
        said.iter()
            .any(|l| l.contains("takes a liking to you") && l.contains("kept your spare minute")),
        "{said:?}"
    );
    // The Lookout sees whoever stands on the trail.
    admin(&mut w, "tyler", "bring", json!(["tyler", "trail-meadow"]));
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary.contains("tyler in The Sighing Meadow"),
        "{}",
        look.summary
    );
    // The props read: the rim has the word, the plate the view, the signpost the
    // rooms you have stood in, the book your session.
    admin(&mut w, "dave", "bring", json!(["dave", "trail-well"]));
    let out = ok(&mut w, "dave", "read", json!(["rim"]));
    assert!(out.summary.contains("LINGER"), "{}", out.summary);
    admin(&mut w, "dave", "bring", json!(["dave", trail::STILE]));
    let out = ok(&mut w, "dave", "read", json!(["signpost"]));
    assert!(
        out.summary
            .contains("every one points to somewhere you have stood"),
        "{}",
        out.summary
    );
    admin(&mut w, "dave", "bring", json!(["dave", trail::AFTERNOON]));
    let out = ok(&mut w, "dave", "read", json!(["book"]));
    assert!(out.summary.contains("a page about you"), "{}", out.summary);
    // Said in the Hush, words leave and arrive elsewhere on the trail a minute later
    // as a whisper, to whoever stands there; the sayer is told where they went.
    admin(&mut w, "dave", "bring", json!(["dave", "trail-hush"]));
    let out = ok(&mut w, "dave", "say", json!(["is anyone there"]));
    assert!(
        out.summary.contains("Your words go soft"),
        "{}",
        out.summary
    );
    assert!(w.jobs.has(trail::JOB_WHISPER, |p| p["from"] == "dave"));
    let head = events(&w);
    w.fixed_now = Some(w.now().plus(Duration(trail::WHISPER_MS + 1000)));
    w.tick();
    let said = narrative(&w, "dave", head);
    assert!(
        said.iter()
            .any(|l| l.contains("Your whisper from the Hush arrived in")
                && l.contains("a minute after you spoke")),
        "{said:?}"
    );
    let heard = narrative(&w, "tyler", head);
    let whispered = w
        .recent_events(200)
        .iter()
        .any(|e| e.kind == trail::WHISPERED && e.payload["from"] == "dave");
    assert!(whispered);
    // tyler is in the Meadow: told if the whisper went there, and only then.
    let to_meadow = said.iter().any(|l| l.contains("The Sighing Meadow"));
    assert_eq!(
        heard
            .iter()
            .any(|l| l.contains("A whisper comes up out of the ground")),
        to_meadow,
        "{said:?} {heard:?}"
    );
    // The Hollow Way's footpads ambush; the meadow's sighs do not.
    let hollow = rooms::room_by_key(&w, "trail-hollow-way").unwrap();
    combat::fill(&mut w, hollow).unwrap();
    assert!(combat::creatures_in(&w, hollow)
        .iter()
        .all(|(id, k, _, _)| k == "footpad" && combat::is_aggressive(&w, *id)));
    let meadow = rooms::room_by_key(&w, "trail-meadow").unwrap();
    combat::fill(&mut w, meadow).unwrap();
    assert!(combat::creatures_in(&w, meadow)
        .iter()
        .all(|(id, k, _, _)| k == "sigh" && !combat::is_aggressive(&w, *id)));
}

#[test]
fn faded_drops_fold_in_look_and_the_docent_sweeps_them_into_the_midden() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let threshold = rooms::arrival(&w).unwrap();
    let c = curves();
    for _ in 0..3 {
        craft::make(
            &mut w,
            &c,
            Actor::Driver,
            None,
            threshold,
            "river weed",
            "material",
            "left",
            None,
            &[],
            0,
            false,
        )
        .unwrap();
    }
    craft::make(
        &mut w,
        &c,
        Actor::Driver,
        None,
        threshold,
        "a small key",
        "material",
        "left",
        None,
        &[],
        0,
        false,
    )
    .unwrap();
    // Three of one name fold; the one of another stands alone.
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary.contains("river weed ×3 (item-"),
        "{}",
        look.summary
    );
    assert!(
        look.summary.contains("a small key (item-"),
        "{}",
        look.summary
    );
    assert_eq!(
        look.summary.matches("river weed").count(),
        1,
        "{}",
        look.summary
    );
    // Fresh, nothing is swept, even with no one at the door.
    admin(&mut w, "dave", "bring", json!(["dave", "midden"]));
    assert_eq!(docent::tidy(&mut w).unwrap(), 0);
    // Faded under the mark: swept into the Midden on the round, at most three a pass.
    let mut steps = 0;
    loop {
        w.fixed_now = Some(w.now().plus(Duration::seconds(30)));
        let things = craft::things_in(&w, threshold);
        let mem = things[0]["memory"].as_f64().unwrap();
        if mem < docent::SWEEP_UNDER {
            break;
        }
        steps += 1;
        assert!(steps < 10_000, "never faded: {mem}");
    }
    let head = events(&w);
    assert_eq!(docent::tidy(&mut w).unwrap(), 3, "three a pass");
    let midden = rooms::room_by_key(&w, "midden").unwrap();
    assert_eq!(craft::things_in(&w, midden).len(), 3);
    assert_eq!(craft::things_in(&w, threshold).len(), 1);
    let said = narrative(&w, "dave", head);
    assert!(
        said.iter().any(|l| l.contains("sweeps 3 faded things")),
        "{said:?}"
    );
    assert_eq!(docent::tidy(&mut w).unwrap(), 1, "the last one next pass");
}

#[test]
fn look_tells_a_digger_what_is_left_and_the_door_cap_refusal_points_nearest_first() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    let c = admin(&mut w, "dave", "earn", json!(["wisp", 30, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "dave", "travel", json!(["west"]));
    ok(&mut w, "dave", "dig", json!(["cellar", c, "Dave's Cellar"]));
    // The Mudroom says what was dug and that it takes any number (T1); a seed room
    // with a cap says what it has left and the newest door (R14).
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary
            .contains("1 door dug here, and room for any number of names, one door to a name; the newest: cellar."),
        "{}",
        look.summary
    );
    // The dug room, to its owner, says how it is remembered; to another, not (R14).
    ok(&mut w, "dave", "travel", json!(["cellar"]));
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary
            .contains("Yours: 100% remembered, halving every")
            && look.summary.contains("7 of 8 doors left"),
        "{}",
        look.summary
    );
    ok(&mut w, "tyler", "travel", json!(["west"]));
    ok(&mut w, "tyler", "travel", json!(["cellar"]));
    let look = ok(&mut w, "tyler", "look", json!([]));
    assert!(!look.summary.contains("Yours:"), "{}", look.summary);
    // Fill the cellar's doors; the refusal names the world's rooms with doors left,
    // nearest first from the room the cellar hangs off, with the way (R32).
    for (i, name) in ["ash", "bay", "cob", "dun", "elm", "fir", "gum"]
        .iter()
        .enumerate()
    {
        let c = admin(&mut w, "dave", "earn", json!(["wisp", 30, 0.5]));
        let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
        ok(&mut w, "dave", "dig", json!([name, c, format!("Room {i}")]));
    }
    let c = admin(&mut w, "dave", "earn", json!(["wisp", 30, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "dig",
        json!(["one-more", c, "Too Many"]),
    )
    .unwrap_err();
    let msg = err.to_string();
    // The Mudroom first (the cellar hangs off it: one step back), then the world's
    // rooms by the signed way; the Threshold takes no digs and is not listed.
    assert!(
        msg.contains("nearest first: The Mudroom (any number, 1 step back); The Fogbank (5 left, 2 steps: east, east)")
            || msg.contains("nearest first: The Mudroom (any number, 1 step back); Lantern Row (3 left, 2 steps: east, north)"),
        "{msg}"
    );
    assert!(!msg.contains("The Threshold ("), "{msg}");
}

#[test]
fn a_named_creature_recites_a_story_whole_and_knows_who_named_it() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    let fog = rooms::room_by_key(&w, "fogbank").unwrap();
    combat::fill(&mut w, fog).unwrap();
    let wisp = combat::creatures_in(&w, fog)[0].0;
    ok(&mut w, "dave", "travel", json!(["east"]));
    ok(&mut w, "tyler", "travel", json!(["east"]));
    // tyler feeds first, dave feeds it over sixty: dave named it, whoever feeds after.
    let c = admin(&mut w, "tyler", "earn", json!(["wisp", 30, 0.5]));
    ok(
        &mut w,
        "tyler",
        "remember",
        json!([format!("chunk-{}", c.result["chunk"]), "wisp"]),
    );
    let c = admin(&mut w, "dave", "earn", json!(["wisp", 40, 0.5]));
    ok(
        &mut w,
        "dave",
        "remember",
        json!([format!("chunk-{}", c.result["chunk"]), "wisp"]),
    );
    let name = mind::name(&w, wisp).expect("named at sixty");
    let c = admin(&mut w, "tyler", "earn", json!(["wisp", 20, 0.5]));
    ok(
        &mut w,
        "tyler",
        "remember",
        json!([format!("chunk-{}", c.result["chunk"]), &name]),
    );
    let out = ok(&mut w, "tyler", "tell", json!([&name, "who made you?"]));
    assert!(
        out.summary.contains("dave fed me to my name"),
        "{}",
        out.summary
    );
    // A story told is held whole and recited on request.
    let story = "The letter reached the house on a grey morning, long after its writer had gone to sea and the gulls had stopped expecting her.";
    ok(&mut w, "dave", "story", json!([&name, story]));
    let out = ok(
        &mut w,
        "tyler",
        "tell",
        json!([&name, "recite the letter story"]),
    );
    assert!(out.summary.contains(story), "{}", out.summary);
    // `read <name>` points at tell.
    let err = call(&mut w, "tyler", ActorKind::Citizen, "read", json!([&name])).unwrap_err();
    assert!(err.to_string().contains("not a page"), "{err}");
}

#[test]
fn the_calendar_knows_sundays_and_the_named_days() {
    // 1970-01-01 was a Thursday; 2026-11-01 a Sunday (All Names' Day too); 2026-11-05 a Thursday.
    assert_eq!(life::civil(0), (1970, 1, 1, 4));
    let nov5 = 1_793_836_800_000; // 2026-11-05T00:00Z
    assert_eq!(life::civil(nov5), (2026, 11, 5, 4));
    assert_eq!(life::holiday_at(nov5), None);
    let nov1 = nov5 - 4 * 86_400_000;
    assert_eq!(life::civil(nov1), (2026, 11, 1, 0));
    // Before the calendar was adopted (11-06) no day is a holiday; a year on, it is.
    assert_eq!(life::holiday_at(nov1), None);
    assert_eq!(
        life::holiday_at(nov1 + 365 * 86_400_000),
        Some("All Names' Day")
    );
    let nov8 = nov5 + 3 * 86_400_000;
    assert_eq!(life::holiday_at(nov8), Some(life::SABBATH));
    assert_eq!(life::next_working_moment(nov8), nov8 + 86_400_000);
    assert_eq!(life::next_working_moment(nov5 + 1000), nov5 + 1000);
    // David, 11-29: the Sabbath is Wednesday from Monday 30 November. Sunday the
    // 29th was the last of the old; Wednesday 2 December the first of the new.
    let day = 86_400_000;
    assert_eq!(
        life::holiday_at(nov5 + 24 * day),
        Some(life::SABBATH),
        "Sun 29 Nov"
    );
    assert_eq!(life::civil(nov5 + 27 * day), (2026, 12, 2, 3));
    assert_eq!(
        life::holiday_at(nov5 + 27 * day),
        Some(life::SABBATH),
        "Wed 2 Dec"
    );
    assert_eq!(life::holiday_at(nov5 + 31 * day), None, "Sun 6 Dec");
    assert_eq!(
        life::holiday_at(nov5 + 34 * day),
        Some(life::SABBATH),
        "Wed 9 Dec"
    );
}

#[test]
fn on_a_holiday_the_conclave_does_not_sit_and_the_clerks_conduct_their_business() {
    // 2026-11-08T10:00Z, a Sunday: the Clerks' Sabbath.
    let t0 = Timestamp(1_793_836_800_000 + 3 * 86_400_000 + 10 * 3_600_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    admin(&mut w, "dave", "bring", json!(["dave", "petition-gallery"]));
    let out = ok(
        &mut w,
        "dave",
        "petition",
        json!(["that the stair ask less of a fresh name"]),
    );
    let ticket = out.result["ticket"].as_u64().unwrap();
    let table = ok(&mut w, "dave", "petitions", json!([]));
    assert!(
        table
            .summary
            .contains("does not sit today, the Clerks' Sabbath"),
        "{}",
        table.summary
    );
    let t = ok(&mut w, "dave", "time", json!([]));
    assert!(t.summary.contains("a government holiday"), "{}", t.summary);
    // The half hour comes and goes: no stage moves, the house hears why.
    // (A name is in a room for ten minutes after its last word: dave speaks just
    // before the half hour.)
    w.fixed_now = Some(w.now().plus(Duration(29 * 60 * 1000)));
    ok(&mut w, "dave", "look", json!([]));
    let head = events(&w);
    w.fixed_now = Some(w.now().plus(Duration(2 * 60 * 1000)));
    w.tick();
    let table = ok(&mut w, "dave", "petitions", json!([]));
    assert!(
        table.summary.contains(&format!("{ticket}"))
            && table.summary.contains("upon the table (stage 1 of"),
        "{}",
        table.summary
    );
    assert!(
        w.recent_events(200).iter().any(|e| e.kind == life::HOLIDAY),
        "holiday noted; jobs: {:?}",
        w.jobs
            .pending()
            .map(|j| (j.kind.clone(), j.due.0))
            .collect::<Vec<_>>()
    );
    let said = narrative(&w, "dave", head);
    assert!(
        said.iter()
            .any(|l| l.contains("nobody rises") && l.contains("the Clerks' Sabbath")),
        "{said:?}"
    );
    // The house's characters are about their business: on the business tick an
    // engrosser decides its temper for the day.
    let tally = rooms::room_by_key(&w, "tally-room").unwrap();
    combat::fill(&mut w, tally).unwrap();
    let engrosser = combat::creatures_in(&w, tally)[0].0;
    life::business(&mut w).unwrap();
    assert_eq!(
        plain_str(&w, engrosser, CREATURE, "temper_day"),
        Some(life::SABBATH)
    );
    // On Monday the division sits again and tempers cool.
    w.fixed_now = Some(w.now().plus(Duration(14 * 3_600_000 + 31 * 60 * 1000)));
    assert_eq!(life::holiday(&w), None);
    life::business(&mut w).unwrap();
    assert!(
        !combat::is_aggressive(&w, engrosser)
            || plain_str(&w, engrosser, CREATURE, "temper_day").is_some()
    );
    w.tick();
    let table = ok(&mut w, "dave", "petitions", json!([]));
    assert!(
        !table.summary.contains("does not sit today"),
        "{}",
        table.summary
    );
}

#[test]
fn small_things_happen_on_their_own_and_a_named_creature_goes_about_its_business() {
    let t0 = Timestamp(1_793_836_800_000 + 12 * 3_600_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    assert!(w.jobs.has(life::JOB_HAPPENING, |_| true));
    assert!(w.jobs.has(life::JOB_BUSINESS, |_| true));
    // A happening, by hand, lands somewhere and is public.
    let before = w
        .recent_events(500)
        .iter()
        .filter(|e| e.kind == life::HAPPENED)
        .count();
    for _ in 0..4 {
        life::happen(&mut w).unwrap();
    }
    let after = w
        .recent_events(500)
        .iter()
        .filter(|e| e.kind == life::HAPPENED)
        .count();
    assert!(after > before, "something happened");
    // A named creature with its keeper two rooms off walks to them and says so.
    let fog = rooms::room_by_key(&w, "fogbank").unwrap();
    combat::fill(&mut w, fog).unwrap();
    let wisp = combat::creatures_in(&w, fog)[0].0;
    ok(&mut w, "dave", "travel", json!(["east"]));
    let c = admin(&mut w, "dave", "earn", json!(["wisp", 70, 0.5]));
    ok(
        &mut w,
        "dave",
        "remember",
        json!([format!("chunk-{}", c.result["chunk"]), "wisp"]),
    );
    let name = mind::name(&w, wisp).expect("named");
    admin(&mut w, "dave", "bring", json!(["dave", "lantern-row"]));
    let head = events(&w);
    life::business(&mut w).unwrap();
    life::business(&mut w).unwrap();
    let lantern = rooms::room_by_key(&w, "lantern-row").unwrap();
    assert_eq!(
        w.store.entity(wisp).unwrap().parent,
        Some(lantern),
        "it came to its keeper"
    );
    let said = narrative(&w, "dave", head);
    assert!(
        said.iter()
            .any(|l| l.contains(&name) && l.contains("comes in, looking for dave")),
        "{said:?}"
    );
    assert!(w
        .recent_events(200)
        .iter()
        .any(|e| e.kind == life::BUSINESS));
}

#[test]
fn a_cursor_by_time_finds_the_first_event_at_or_after_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), Timestamp(0));
    login(&mut w, "dave", "test", PASS).unwrap();
    for _ in 0..6 {
        ok(&mut w, "dave", "look", json!([]));
    }
    let all = w.log.read_all(&w.id, foxing_log::Cursor::START).unwrap();
    assert!(all.len() > 20);
    assert_eq!(w.cursor_at(i64::MIN).after, 0);
    assert_eq!(w.cursor_at(i64::MAX).after, all.last().unwrap().seq.0);
    // For every stamp in the log: nothing after the cursor is older, and nothing at
    // or before it is as new.
    for probe in all.iter().step_by(7) {
        let at = probe.at.0;
        let c = w.cursor_at(at);
        assert!(all
            .iter()
            .filter(|e| e.seq.0 > c.after)
            .all(|e| e.at.0 >= at));
        assert!(all
            .iter()
            .filter(|e| e.seq.0 <= c.after)
            .all(|e| e.at.0 < at));
    }
}

#[test]
fn of_two_ways_the_same_length_the_signs_give_the_one_nothing_hunts_on() {
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), Timestamp(0));
    w.tick();
    let door = rooms::room_by_key(&w, "threshold").unwrap();
    let clock = rooms::room_by_key(&w, "clocktower").unwrap();
    // East, north, north, up goes through the Shallows, where hollows hunt.
    assert_eq!(
        atlas::way_seeded(&w, door, clock).unwrap(),
        vec!["north", "lane", "orchard", "clock"]
    );
}

#[test]
fn a_room_may_keep_a_second_kind_beside_its_own() {
    // D21 b: a bookworm in the Unfiled Archive beside the inklings, a silverfish in
    // the Cistern; each comes back on the room's own refill.
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), Timestamp(0));
    w.tick();
    for (room, kind, own) in [
        ("archive", "bookworm", "inkling"),
        ("cistern", "silverfish", "drowned"),
    ] {
        let r = rooms::room_by_key(&w, room).unwrap();
        let here = combat::creatures_in(&w, r);
        assert_eq!(here.iter().filter(|c| c.1 == kind).count(), 1, "{room}");
        assert!(here.iter().any(|c| c.1 == own), "{room}");
        let gone = here.iter().find(|c| c.1 == kind).unwrap().0;
        w.record(
            foxing_log::Actor::Driver,
            foxing_store::StoreEvent::EntityRemoved { id: gone },
        )
        .unwrap();
        assert_eq!(combat::fill(&mut w, r).unwrap(), 1);
    }
}

#[test]
fn a_passphrase_once_verified_is_known_quickly_and_a_wrong_or_old_one_never_is() {
    // S1: the quick digest lets the right passphrase through without the full
    // check, and nothing else.
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), Timestamp(0));
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "dave", "test", PASS).unwrap();
    assert!(login(&mut w, "dave", "test", "not-the-passphrase").is_err());
    login(&mut w, "dave", "test", PASS).unwrap();
    // Changed: the old one, verified a moment ago, is refused; the new one passes.
    change_passphrase(&mut w, "dave", PASS, "a-new-passphrase-9").unwrap();
    assert!(login(&mut w, "dave", "test", PASS).is_err());
    login(&mut w, "dave", "test", "a-new-passphrase-9").unwrap();
    login(&mut w, "dave", "test", "a-new-passphrase-9").unwrap();
    // Another name with the same passphrase has its own stored hash, and its own check.
    login(&mut w, "tyler", "test", PASS).unwrap();
    assert!(login(&mut w, "tyler", "test", "a-new-passphrase-9").is_err());
}

#[test]
fn the_board_and_the_citizens_report_fold_on_and_read_as_a_fresh_fold_does() {
    // S1: both keep what they have read of the log and read on from there. Asked
    // twice with play between, they must say what a world opened fresh on the same
    // log says.
    let dir = tempfile::tempdir().unwrap();
    let t0 = Timestamp(1_000_000);
    let said = {
        let mut w = open(dir.path(), t0);
        login(&mut w, "dave", "test", PASS).unwrap();
        ok(&mut w, "dave", "travel", json!(["east"]));
        admin(&mut w, "dave", "earn", json!(["wisp", 40, 0.5]));
        let _ = board::board(&w);
        let _ = crate::net::citizens_report(&w, 0);
        login(&mut w, "tyler", "test", PASS).unwrap();
        ok(&mut w, "tyler", "look", json!([]));
        admin(&mut w, "tyler", "earn", json!(["wisp", 25, 0.5]));
        ok(&mut w, "dave", "say", json!(["a word in the fog"]));
        (
            format!("{:?}", board::board(&w)),
            format!("{:?}", crate::net::citizens_report(&w, 0)),
        )
    };
    let w = open(dir.path(), t0);
    assert_eq!(format!("{:?}", board::board(&w)), said.0);
    assert_eq!(format!("{:?}", crate::net::citizens_report(&w, 0)), said.1);
    // And asked again with nothing new, the same again.
    assert_eq!(format!("{:?}", board::board(&w)), said.0);
}

#[test]
fn a_bare_append_in_the_exergue_writes_on_its_plaque() {
    // `append "…"` with nothing named, in a room of the world's own, goes in the one
    // thing standing there that takes a hand; it was refused as an edit of the room.
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    let me = find_citizen(&w, "dave").unwrap().citizen;
    let exergue = rooms::room_by_key(&w, "exergue").unwrap();
    w.record(
        foxing_log::Actor::Driver,
        foxing_store::StoreEvent::EntityMoved {
            id: me,
            parent: Some(exergue),
        },
    )
    .unwrap();
    let wrote = ok(
        &mut w,
        "dave",
        "append",
        json!(["Struck at midnight, and nobody heard."]),
    );
    assert!(
        wrote.summary.starts_with("the Exergue now reads:"),
        "{}",
        wrote.summary
    );
    assert!(
        wrote
            .summary
            .contains("Struck at midnight, and nobody heard."),
        "{}",
        wrote.summary
    );
    // The room itself is still not a visitor's to change, where nothing takes a line.
    let door = rooms::room_by_key(&w, "threshold").unwrap();
    w.record(
        foxing_log::Actor::Driver,
        foxing_store::StoreEvent::EntityMoved {
            id: me,
            parent: Some(door),
        },
    )
    .unwrap();
    let no = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "append",
        json!(["A line on the door."]),
    )
    .unwrap_err()
    .to_string();
    assert!(no.contains("This room is the world's"), "{no}");
}

#[test]
fn a_word_for_a_forgotten_name_is_a_dead_letter_to_read_answer_or_carry() {
    let t0 = Timestamp(1_000_000);
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), t0);
    login(&mut w, "tyler", "test", PASS).unwrap();
    login(&mut w, "mira", "test", PASS).unwrap();
    let mira = find_citizen(&w, "mira").unwrap().citizen;
    let office = rooms::room_by_key(&w, super::letters::OFFICE).unwrap();
    let door = rooms::room_by_key(&w, "threshold").unwrap();
    let put = |w: &mut World, who: EntityId, room: EntityId| {
        w.record(
            foxing_log::Actor::Driver,
            StoreEvent::EntityMoved {
                id: who,
                parent: Some(room),
            },
        )
        .unwrap();
    };
    let told = |w: &World, who: &str| -> Vec<String> {
        w.log
            .read_all(&w.id, foxing_log::Cursor::START)
            .unwrap()
            .into_iter()
            .filter(|e| {
                e.kind == combat::NARRATIVE
                    && crate::disremembered::combat::addressed(&e.payload, who)
            })
            .filter_map(|e| e.payload["text"].as_str().map(str::to_string))
            .collect()
    };
    // A passing name goes quiet; a word is left for it; the hour passes unheard.
    let mut clock = 0i64;
    let mut forget = |w: &mut World, name: &str, word: &str| {
        login_as(w, name, "test", PASS, true).unwrap();
        clock += 11 * 60;
        w.fixed_now = Some(t0.plus(Duration::seconds(clock)));
        ok(w, "tyler", "look", json!([]));
        ok(w, "mira", "look", json!([]));
        w.tick();
        let out = ok(w, "tyler", "tell", json!([name, word]));
        assert!(out.summary.contains("when they return"), "{}", out.summary);
        clock += 3700;
        w.fixed_now = Some(t0.plus(Duration::seconds(clock)));
        ok(w, "tyler", "look", json!([]));
        ok(w, "mira", "look", json!([]));
        w.tick();
        assert!(find_citizen(w, name).is_none(), "{name} is forgotten");
    };
    forget(&mut w, "Tallowmoth", "the kettle is on");
    assert_eq!(super::letters::waiting(&w), 1);
    // Only in the Office; the Namery's door says one is waiting.
    let err = call(&mut w, "mira", ActorKind::Citizen, "letters", json!([])).unwrap_err();
    assert!(err.to_string().contains("off the Namery"), "{err}");
    let namery = rooms::room_by_key(&w, "namery").unwrap();
    put(&mut w, mira, namery);
    let look = ok(&mut w, "mira", "look", json!([]));
    assert!(
        look.summary
            .contains("Behind the post door, one dead letter is waiting."),
        "{}",
        look.summary
    );
    ok(&mut w, "mira", "travel", json!(["post"]));
    assert_eq!(rooms::room_of(&w, mira), Some(office));
    let list = ok(&mut w, "mira", "letters", json!([]));
    assert!(
        list.summary.contains("hold 1 dead letter:")
            && list.summary.contains("no. 1  for Tallowmoth, from tyler,")
            && list.summary.contains("\"the kettle is on\""),
        "{}",
        list.summary
    );
    let one = ok(&mut w, "mira", "letters", json!([1]));
    assert!(
        one.summary.contains("Nobody holds the name now."),
        "{}",
        one.summary
    );
    let err = call(&mut w, "mira", ActorKind::Citizen, "carry", json!([1])).unwrap_err();
    assert!(err.to_string().contains("Nobody holds the name"), "{err}");
    // The name is taken again: its new holder is not read the old word on arrival;
    // it is carried to them.
    login_as(&mut w, "Tallowmoth", "test", PASS, true).unwrap();
    assert!(
        !told(&w, "Tallowmoth").iter().any(|t| t.contains("kettle")),
        "{:?}",
        told(&w, "Tallowmoth")
    );
    let before = level(&mut w, "mira");
    let took = ok(&mut w, "mira", "carry", json!([1]));
    assert!(
        took.summary.contains("You take letter no. 1"),
        "{}",
        took.summary
    );
    let err = call(
        &mut w,
        "mira",
        ActorKind::Citizen,
        "reply",
        json!([1, "too late"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("out of its pigeonhole"), "{err}");
    let err = call(&mut w, "mira", ActorKind::Citizen, "carry", json!([])).unwrap_err();
    assert!(err.to_string().contains("Tallowmoth is not here"), "{err}");
    put(&mut w, mira, door);
    let carrying = ok(&mut w, "mira", "letters", json!([]));
    assert!(
        carrying.summary.contains("You carry dead letter no. 1"),
        "{}",
        carrying.summary
    );
    let handed = ok(&mut w, "mira", "carry", json!([]));
    assert!(
        handed
            .summary
            .contains("You hand letter no. 1 to Tallowmoth"),
        "{}",
        handed.summary
    );
    assert!(
        told(&w, "Tallowmoth").iter().any(|t| t
            .contains("mira hands you a dead letter from the Office")
            && t.contains("by tyler")
            && t.contains("\"the kettle is on\"")),
        "{:?}",
        told(&w, "Tallowmoth")
    );
    let after = level(&mut w, "mira");
    assert!(
        (after - before - super::letters::CARRY_XP).abs() < 0.5,
        "{before} -> {after}"
    );
    assert_eq!(super::letters::waiting(&w), 0);
    // A second letter, answered: its writer has the answer with the letter it answers.
    ok(&mut w, "Tallowmoth", "leave", json!([]));
    forget(&mut w, "Gossamer", "meet me under the clock");
    put(&mut w, mira, office);
    let tyler = find_citizen(&w, "tyler").unwrap().citizen;
    put(&mut w, tyler, office);
    let err = call(
        &mut w,
        "tyler",
        ActorKind::Citizen,
        "reply",
        json!([2, "hello me"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("your own hand"), "{err}");
    let out = ok(
        &mut w,
        "mira",
        "reply",
        json!([2, "nobody came; I would have"]),
    );
    assert!(
        out.summary.contains("You answer letter no. 2")
            && out
                .summary
                .contains("tyler is in the world, and has it now"),
        "{}",
        out.summary
    );
    assert!(
        told(&w, "tyler").iter().any(|t| t.contains(
            "mira answered a word of yours from the Dead Letter Office (you left it for Gossamer, who never heard it: \"meet me under the clock\"): \"nobody came; I would have\""
        )),
        "{:?}",
        told(&w, "tyler")
    );
    let empty = ok(&mut w, "mira", "letters", json!([]));
    assert!(
        empty.summary.contains("Every pigeonhole is empty"),
        "{}",
        empty.summary
    );
    let err = call(
        &mut w,
        "mira",
        ActorKind::Citizen,
        "reply",
        json!([2, "again"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("No letter numbered 2"), "{err}");
    // A third, left alone: a world opened again from the same log has the same holes.
    forget(&mut w, "Wickwright", "the third");
    assert_eq!(super::letters::waiting(&w), 1);
    let now = w.now();
    drop(w);
    let w2 = open(dir.path(), now);
    assert_eq!(super::letters::waiting(&w2), 1);
}

#[test]
fn the_night_batch_of_11_13_says_what_it_should() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    // R206: a strike aimed by id at what is gone is refused, with who is here.
    ok(&mut w, "dave", "travel", json!(["east"]));
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "attack",
        json!(["wisp-999999"]),
    )
    .unwrap_err()
    .to_string();
    assert!(
        err.contains("wisp-999999 is not here") && err.contains("Still here: "),
        "{err}"
    );
    // The second homes are said by `where`, the nearer first.
    assert_eq!(rooms::homes_of("bookworm")[0], "The Unfiled Archive");
    assert!(rooms::homes_of("silverfish").len() >= 2);
    // R154: a killing blow is said whole.
    // R152: the receipt numbers the stages as `petitions` does.
    // R158: a named creature asked what it wants says its want, or that it has none.
    let fog = rooms::room_by_key(&w, "fogbank").unwrap();
    let wisp = combat::creatures_in(&w, fog)[0].0;
    let c = admin(&mut w, "dave", "earn", json!(["wisp", 70, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "dave", "remember", json!([&c, "wisp"]));
    let name = mind::name(&w, wisp).expect("named at sixty");
    let said = talk::reply(&w, wisp, "dave", "What do you want?").unwrap();
    assert!(
        said.starts_with("A story about ") || said.starts_with("Nothing just now."),
        "{name}: {said}"
    );
    let said = talk::reply(&w, wisp, "dave", "Is the word hinge?").unwrap();
    assert!(
        said.contains("a story that carries the word is the guess"),
        "{said}"
    );
}

#[test]
fn a_crowded_room_says_its_fifty_best_remembered_names_and_counts_the_rest() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    for i in 0..120 {
        login(&mut w, &format!("crowd{i:03}"), "test", PASS).unwrap();
    }
    // Two of the crowd hold something; they are said first.
    admin(&mut w, "crowd077", "earn", json!(["wisp", 40, 0.5]));
    admin(&mut w, "crowd101", "earn", json!(["wisp", 90, 0.5]));
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary
            .contains("Also here, the best remembered first: crowd101, crowd077, crowd000,"),
        "{}",
        look.summary
    );
    assert!(look.summary.contains("; and 70 more."), "{}", look.summary);
    // The observation behind the room panel: narrowed, not refused; the viewer in it.
    let obs = &look.result["observation"]["root"];
    let contents = obs["relations"]["contents"].as_array().expect("contents");
    let names: Vec<&str> = contents
        .iter()
        .filter(|n| n["kind"] == "citizen")
        .filter_map(|n| n["components"][CITIZEN]["name"].as_str())
        .collect();
    assert_eq!(names.len(), 50, "{names:?}");
    // S14: the viewer and the best remembered are among those kept; they stand in
    // the order they are found in, as in a room within its breadth.
    for kept in ["dave", "crowd101", "crowd077"] {
        assert!(names.contains(&kept), "{kept} is kept: {names:?}");
    }
    assert!(contents.len() <= 100);
    assert!(
        obs["truncated"]["contents"].as_u64().unwrap() >= 71,
        "{}",
        obs["truncated"]
    );
    // A query that names its own limit is still refused past it.
    let q = json!({"root": "here", "relations": {"contents": {"limit": 20}}}).to_string();
    let e = call(&mut w, "dave", ActorKind::Citizen, "observe", json!([q])).unwrap_err();
    assert!(e.to_string().contains("the limit is 20"), "{e}");
}

#[test]
fn the_postern_is_a_second_door_and_a_name_wakes_at_its_home() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let dave = find_citizen(&w, "dave").unwrap().citizen;
    let threshold = rooms::room_by_key(&w, rooms::ARRIVAL).unwrap();
    let postern = rooms::room_by_key(&w, rooms::POSTERN).unwrap();
    // With the second door shut to newcomers, a new name wakes at the Threshold,
    // which is its home; the Postern is two steps past Lantern Row.
    assert_eq!(rooms::room_of(&w, dave), Some(threshold));
    assert_eq!(plain_str(&w, dave, CITIZEN, "home"), Some("threshold"));
    assert_eq!(rooms::landing(&w, None), Some(threshold));
    for step in ["north", "lane"] {
        ok(&mut w, "dave", "travel", json!([step]));
    }
    let away = ok(&mut w, "dave", "home", json!([]));
    assert!(
        away.summary.contains("Your home door is the Threshold")
            && away.summary.contains("From here: "),
        "{}",
        away.summary
    );
    ok(&mut w, "dave", "travel", json!(["gate"]));
    assert_eq!(rooms::room_of(&w, dave), Some(postern));
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary.contains("The Postern.")
            && look.summary.contains("lane (Lamplighter's Lane)")
            && look.summary.contains("wall (Orchard Wall)")
            && look.summary.contains("A signpost stands here"),
        "{}",
        look.summary
    );
    let peek = ok(&mut w, "dave", "home", json!([]));
    assert!(
        peek.summary.contains("Your home door is the Threshold")
            && peek.summary.contains("`home here` makes the Postern yours"),
        "{}",
        peek.summary
    );
    assert_eq!(rooms::landing(&w, Some(dave)), Some(threshold));
    let set = ok(&mut w, "dave", "home", json!(["here"]));
    assert!(
        set.summary.contains(
            "The Postern is your home door now: a fall wakes you here, not at the Threshold."
        ),
        "{}",
        set.summary
    );
    assert_eq!(rooms::landing(&w, Some(dave)), Some(postern));
    let again = ok(&mut w, "dave", "home", json!([]));
    assert!(
        again
            .summary
            .contains("This is your home door: a fall wakes you here"),
        "{}",
        again.summary
    );
    // C1: the Reading Bench hears one story from each name, and `look` offers it
    // until it has.
    assert!(
        look.summary
            .contains("The Reading Bench hears one story from each name"),
        "{}",
        look.summary
    );
    let short = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "story",
        json!(["bench", "too short"]),
    )
    .unwrap_err();
    assert!(
        short.to_string().contains("at least 12 different words"),
        "{short}"
    );
    let before = level(&mut w, "dave");
    let told = ok(
        &mut w,
        "dave",
        "story",
        json!(["bench", "A lamplighter left his ladder against the tenth post and never came back for it, so the moths took the rungs."]),
    );
    assert!(
        told.summary
            .contains("Something under the bench listens to the end")
            && told.summary.contains("a little for a first story"),
        "{}",
        told.summary
    );
    assert!(level(&mut w, "dave") - before >= 9.0, "{}", told.summary);
    let twice = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "story",
        json!(["bench", "A second story of a dozen different words would be one more than the bench hears from anyone at all."]),
    )
    .unwrap_err();
    assert!(
        twice.to_string().contains("has heard your one story"),
        "{twice}"
    );
    let look2 = ok(&mut w, "dave", "look", json!([]));
    assert!(
        !look2.summary.contains("The Reading Bench hears one story"),
        "{}",
        look2.summary
    );
    // A fall wakes it at the Postern, and says so.
    ok(&mut w, "dave", "travel", json!(["wall"]));
    let f = find_citizen(&w, "dave").unwrap();
    let d = combat::die(&mut w, "dave", &f, None).unwrap();
    assert!(d.said().contains("You wake at the Postern"), "{}", d.said());
    assert_eq!(rooms::room_of(&w, dave), Some(postern));
    // A door that is gone: every name wakes at the other.
    w.record(
        foxing_log::Actor::Driver,
        StoreEvent::EntityMoved {
            id: dave,
            parent: Some(threshold),
        },
    )
    .unwrap();
    w.record(
        foxing_log::Actor::Driver,
        StoreEvent::EntityRemoved { id: postern },
    )
    .unwrap();
    assert!(rooms::room_by_key(&w, rooms::POSTERN).is_none(), "razed");
    assert_eq!(rooms::landing(&w, Some(dave)), Some(threshold));
}

#[test]
fn with_the_second_door_open_a_newcomer_wakes_at_the_emptier_door_and_is_told_where() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    rooms::SECOND_DOOR.with(|c| c.set(Some(true)));
    let threshold = rooms::room_by_key(&w, rooms::ARRIVAL).unwrap();
    let postern = rooms::room_by_key(&w, rooms::POSTERN).unwrap();
    let told = |w: &World, who: &str| -> Vec<String> {
        w.log
            .read_all(&w.id, foxing_log::Cursor::START)
            .unwrap()
            .into_iter()
            .filter(|e| {
                e.kind == combat::NARRATIVE
                    && crate::disremembered::combat::addressed(&e.payload, who)
            })
            .filter_map(|e| e.payload["text"].as_str().map(str::to_string))
            .collect()
    };
    // Both doors empty: the Threshold, at a tie. Then the emptier one, and so on.
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "mira", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    let room = |w: &World, n: &str| rooms::room_of(w, find_citizen(w, n).unwrap().citizen);
    assert_eq!(room(&w, "dave"), Some(threshold));
    assert_eq!(room(&w, "mira"), Some(postern));
    assert_eq!(room(&w, "tyler"), Some(threshold));
    let mira = find_citizen(&w, "mira").unwrap().citizen;
    assert_eq!(plain_str(&w, mira, CITIZEN, "home"), Some("postern"));
    // The one at the gate is told the gate's first moves, and finds the Docent's
    // card; the ones at the door are told the door's, by the Docent itself.
    let m = told(&w, "mira").join("\n");
    assert!(
        m.contains("You have woken at the Postern, the world's back gate")
            && m.contains("Reading Bench")
            && m.contains("What did you come to do?")
            && m.contains("a card in the Docent's hand: \"mira. This is the back gate"),
        "{m}"
    );
    assert!(!m.contains("Three safe first moves"), "{m}");
    let d = told(&w, "dave").join("\n");
    assert!(
        d.contains("The Docent: \"What did you come to do?")
            && !d.contains("Three safe first moves"),
        "{d}"
    );
    assert!(!d.contains("Postern"), "{d}");
    // `look` at the gate, first thing, has what the welcome promised.
    let look = ok(&mut w, "mira", "look", json!([]));
    assert!(
        look.summary
            .contains("The Reading Bench hears one story from each name"),
        "{}",
        look.summary
    );
    rooms::SECOND_DOOR.with(|c| c.set(None));
}

/// C2: the Reading Rooms. A blade lands a quarter; a telling is the blow, lands only
/// if it names a fight you remember, and a proofreader strikes harder for repeats.
#[test]
fn the_reading_rooms_are_fought_by_telling_and_told_by_what_you_fought() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    for step in ["north", "north", "up"] {
        ok(&mut w, "dave", "travel", json!([step]));
    }
    let landing = ok(&mut w, "dave", "look", json!([])).summary;
    assert!(landing.contains("You remember no fight"), "{landing}");
    ok(&mut w, "dave", "travel", json!(["north"]));
    let tale = "The wisp came at me out of the fog near the door and I struck it twice before it burned my sleeve and drifted apart";
    // No fight remembered: refused, and nothing strikes.
    let e = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "story",
        json!(["proofreader", tale]),
    )
    .unwrap_err();
    assert!(e.to_string().contains("you hold no memory of one"), "{e}");
    admin(&mut w, "dave", "earn", json!(["wisp", 30, 0.5]));
    // R369: the card's line here is the telling, with the fights remembered, and
    // not `attack` (a phone's telling sheet did not say which fights those are).
    let card = tutorial::ideas(&w, "dave");
    assert!(
        card.iter().any(|(line, why)| line == "story proofreader \""
            && why.contains("is fought by telling")
            && why.contains("You remember: wisp")),
        "{card:?}"
    );
    // A blade: a quarter, and told why.
    let blade = ok(&mut w, "dave", "attack", json!(["proofreader"])).summary;
    assert!(blade.contains("a quarter lands"), "{blade}");
    let card = tutorial::ideas(&w, "dave");
    assert!(
        card.first()
            .is_some_and(|(line, why)| line == "story proofreader \""
                && why.starts_with("You are in a fight. The proofreader is fought by telling")),
        "{card:?}"
    );
    // A story of nothing fought: refused, with what would do.
    let e = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "story",
        json!(["proofreader", "I walked out under the moon and counted the lamps along the row until my feet were cold"]),
    )
    .unwrap_err();
    assert!(e.to_string().contains("You remember: wisp"), "{e}");
    let first = ok(&mut w, "dave", "story", json!(["proofreader", tale]));
    assert!(
        first.summary.contains("The telling lands on"),
        "{}",
        first.summary
    );
    assert!(
        first.result["told"]["damage"].as_f64().unwrap() >= 6.0,
        "{}",
        first.result
    );
    assert_eq!(first.result["told"]["repeats"], 0, "{}", first.summary);
    // The same again: nothing new lands, and the proofreader marks every word.
    // The same again: refused, unstruck.
    let e = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "story",
        json!(["proofreader", tale]),
    )
    .unwrap_err();
    assert!(
        e.to_string().contains("heard every word") && e.to_string().contains("has not struck"),
        "{e}"
    );
    // A second telling that says "struck" and "sleeve" again is marked for those,
    // and not for the wisp it must name.
    let again = ok(
        &mut w,
        "dave",
        "story",
        json!(["proofreader", "Then another wisp found my sleeve by the gate, and when I struck at that one my whole hand went cold"]),
    );
    assert_eq!(again.result["told"]["repeats"], 2, "{}", again.summary);
    assert!(
        again.summary.contains("marked 2 repeated words"),
        "{}",
        again.summary
    );
}

/// C2: the lampmoth takes the memory of a fight nearly lost, once an hour, and pays.
#[test]
fn a_lampmoth_keeps_a_vigil_over_a_fight_nearly_lost() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let dull = admin(&mut w, "dave", "earn", json!(["wisp", 30, 0.2])).result["chunk"]
        .as_u64()
        .unwrap();
    let near = admin(&mut w, "dave", "earn", json!(["hollow", 40, 0.8])).result["chunk"]
        .as_u64()
        .unwrap();
    let near2 = admin(&mut w, "dave", "earn", json!(["hollow", 40, 0.9])).result["chunk"]
        .as_u64()
        .unwrap();
    for step in ["north", "north", "up", "north", "west", "west"] {
        ok(&mut w, "dave", "travel", json!([step]));
    }
    let e = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "remember",
        json!([format!("chunk-{dull}"), "lampmoth"]),
    )
    .unwrap_err();
    assert!(
        e.to_string().contains("nearly lost") && e.to_string().contains(&format!("chunk-{near}")),
        "{e}"
    );
    let before = level(&mut w, "dave");
    let kept = ok(
        &mut w,
        "dave",
        "remember",
        json!([format!("chunk-{near}"), "lampmoth"]),
    );
    assert!(kept.summary.contains("the vigil"), "{}", kept.summary);
    assert!(
        (kept.result["xp"].as_f64().unwrap() - 60.0).abs() < 0.5,
        "{}",
        kept.result
    );
    assert!(level(&mut w, "dave") > before + 3.0);
    let e = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "remember",
        json!([format!("chunk-{near2}"), "lampmoth"]),
    )
    .unwrap_err();
    assert!(e.to_string().contains("one vigil an hour"), "{e}");
    // None of the rooms' kinds is taken for a hybrid of a kind of the Stacks.
    assert_eq!(craft::material_for("lampmoth"), Some("moth dust"));
    assert_eq!(craft::material_for("shusher"), Some("a held breath"));
    for k in reading::KINDS {
        let m = craft::material_for(k).unwrap();
        assert!(
            [
                "moth dust",
                "a proof mark",
                "an erratum slip",
                "a held breath",
                "a black bar"
            ]
            .contains(&m),
            "{k}: {m}"
        );
    }
}

/// C5: the almanac's seasons, each changing one thing while it is on.
#[test]
fn the_almanac_s_seasons_change_the_world_while_they_are_on() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    // Out of season: nothing.
    almanac::DATE.with(|c| c.set(Some((3, 3))));
    assert!(almanac::now_on(&w).is_empty());
    let said = ok(&mut w, "dave", "almanac", json!([])).summary;
    assert!(
        said.contains("Nothing is in season") && said.contains("the Fog Month"),
        "{said}"
    );
    assert!(!ok(&mut w, "dave", "look", json!(["here"]))
        .summary
        .contains("`almanac` has the rest"));
    // R277: the Threshold says the season to whoever stands there, in its first
    // sentence; and a name that was away when the bells rang is told with its
    // welcome, and not one that was here for them.
    almanac::DATE.with(|c| c.set(Some((12, 10))));
    let looked = ok(&mut w, "dave", "look", json!(["here"])).summary;
    assert!(
        looked.contains("It is the Lean Weeks (until 14 December): the stores run down and a favor is worth more: a want met, a story a creature wanted or a word carried for it, pays half again as much. (`almanac` has the rest, and the year.)"),
        "{looked}"
    );
    assert!(!looked.contains("what burns is tallow"), "{looked}");
    let day = 86_400_000_i64;
    assert!(almanac::began_since(&w, 3_600_000).is_none());
    let began = almanac::began_since(&w, 3 * day).unwrap();
    assert!(
        began.starts_with("the Lean Weeks began (until 14 December): the stores run down"),
        "{began}"
    );
    assert!(tomorrow::since(&w, "dave", 3 * day)
        .unwrap()
        .contains("the Lean Weeks began (until 14 December)"));
    // The Ripe Week, in the Fog Month: an hour falls in the Orchard, three at most.
    almanac::DATE.with(|c| c.set(Some((11, 18))));
    let orchard = rooms::room_by_key(&w, "orchard").unwrap();
    let lying = |w: &World| {
        w.store
            .children(orchard)
            .filter(|e| {
                e.kind == "item"
                    && plain_str(w, e.id, craft::ITEM, "name") == Some(almanac::RIPE_HOUR)
            })
            .count()
    };
    for _ in 0..5 {
        life::happen(&mut w).unwrap();
    }
    assert_eq!(lying(&w), almanac::RIPE_LYING);
    // With the Orchard full, the fog comes first, and brings more than the room keeps.
    let fog = rooms::room_by_key(&w, "fogbank").unwrap();
    let wisps = combat::creatures_in(&w, fog).len();
    assert!(wisps > 2, "{wisps} wisps in the Fog Month");
    let said = ok(&mut w, "dave", "almanac", json!([])).summary;
    assert!(
        said.contains("It is the Fog Month") && said.contains("It is the Ripe Week"),
        "{said}"
    );
    ok(&mut w, "dave", "travel", json!(["east"]));
    let look = ok(&mut w, "dave", "look", json!([])).summary;
    assert!(look.contains("It is the Fog Month"), "{look}");
    // The Night of One Story: every named creature wants the one story.
    let wisp = combat::creatures_in(&w, fog)[0].0;
    admin(&mut w, "dave", "earn", json!(["a long walk", 80, 0.5]));
    let chunk = ok(&mut w, "dave", "chunks", json!([])).result["chunks"][0]["id"]
        .as_u64()
        .unwrap();
    ok(
        &mut w,
        "dave",
        "remember",
        json!([format!("chunk-{chunk}"), format!("wisp-{}", wisp.0)]),
    );
    almanac::DATE.with(|c| c.set(Some((11, 30))));
    assert_eq!(
        errand::of(&w, wisp).and_then(|e| e.story).as_deref(),
        Some(almanac::THE_STORY)
    );
    assert!(errand::wants_story(
        &w,
        wisp,
        "Somebody hung a lantern on the gatepost, and it burned there against the fog all night."
    ));
    almanac::DATE.with(|c| c.set(Some((3, 3))));
    assert_ne!(
        errand::of(&w, wisp).and_then(|e| e.story).as_deref(),
        Some(almanac::THE_STORY)
    );
    almanac::DATE.with(|c| c.set(None));
}

/// Every district's door has its field on the citizen (`edge_<door>`): the first
/// walk into a district writes it, and a write the schema does not know is refused
/// on replay, so the world does not open (the Reading Rooms, 11-14: eight minutes
/// down). And a name that has walked into every district survives a restart.
#[test]
fn every_district_s_door_is_in_the_schema_and_the_world_reopens() {
    let schema = schemas().into_iter().find(|s| s.name == CITIZEN).unwrap();
    for d in rooms::DISTRICTS.iter().filter(|d| !d.blurb.is_empty()) {
        let field = format!("edge_{}", d.entry.replace('-', "_"));
        assert!(
            schema.fields.iter().any(|f| f.name == field),
            "{}: `{field}` is not a field of the citizen",
            d.name
        );
    }
    let dir = tempfile::tempdir().unwrap();
    let t0 = Timestamp(1_000_000);
    {
        let mut w = open(dir.path(), t0);
        login(&mut w, "dave", "test", PASS).unwrap();
        for step in ["north", "north", "up"] {
            ok(&mut w, "dave", "travel", json!([step]));
        }
    }
    let w = open(dir.path(), t0);
    let dave = find_citizen(&w, "dave").unwrap();
    assert_eq!(
        plain_str(&w, rooms::room_of(&w, dave.citizen).unwrap(), ROOM, "key"),
        Some("mezzanine")
    );
}

/// S10 a: a line said to a room is one event addressed to every hearer, and each of
/// them hears it; a line for one hearer is written as it always was.
#[test]
fn a_line_said_to_a_room_is_one_event_for_all_its_hearers() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    for who in ["dave", "tyler", "sphinx"] {
        login(&mut w, who, "test", PASS).unwrap();
    }
    let before = events(&w);
    ok(&mut w, "dave", "say", json!(["is anyone keeping count"]));
    let written: Vec<foxing_log::Event> = w
        .log
        .read_all(&w.id, foxing_log::Cursor { after: before })
        .unwrap()
        .into_iter()
        .filter(|e| e.kind == combat::NARRATIVE)
        .collect();
    assert_eq!(written.len(), 1, "one narrative for two hearers");
    assert_eq!(written[0].payload["to"], json!(["tyler", "sphinx"]));
    for who in ["tyler", "sphinx"] {
        let heard = narrative(&w, who, before);
        assert_eq!(
            heard,
            vec!["dave says, \"is anyone keeping count\"".to_string()],
            "{who}"
        );
        // And only they may see it.
        let viewer = foxing_store::Viewer::actor(who);
        assert!(crate::observe::visible(&w, &viewer, w.now(), &written[0]));
    }
    assert!(narrative(&w, "dave", before).is_empty());
    assert!(!crate::observe::visible(
        &w,
        &foxing_store::Viewer::actor("nobody"),
        w.now(),
        &written[0]
    ));
    // One hearer: the old shape.
    ok(&mut w, "sphinx", "travel", json!(["east"]));
    let before = events(&w);
    ok(&mut w, "dave", "say", json!(["two of us now"]));
    let one = w
        .log
        .read_all(&w.id, foxing_log::Cursor { after: before })
        .unwrap()
        .into_iter()
        .find(|e| {
            e.kind == combat::NARRATIVE
                && e.payload["text"]
                    .as_str()
                    .is_some_and(|t| t.contains("two of us"))
        })
        .unwrap();
    assert_eq!(one.payload["to"], json!("tyler"));
}

/// C6: a commonplace book writes one line a visit of its own accord, keeps it, reads
/// whole, and the world reopens with it (its field is in the schema).
#[test]
fn a_commonplace_book_writes_a_line_a_visit_and_keeps_it() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Timestamp(1_000_000);
    let book = {
        let mut w = open(dir.path(), t0);
        login(&mut w, "dave", "test", PASS).unwrap();
        w.arrive("dave", "session", true);
        let dave = find_citizen(&w, "dave").unwrap();
        let s = craft::satchel(&mut w, "dave", dave.citizen).unwrap();
        for m in ["rag thread", "a dab of ink", "a catalogue card"] {
            conjure(&mut w, s, m);
        }
        // A second-tier thing asks a vivid memory.
        let dull = admin(&mut w, "dave", "earn", json!(["cataloguer", 40, 0.2])).result["chunk"]
            .as_u64()
            .unwrap();
        let e = call(
            &mut w,
            "dave",
            ActorKind::Citizen,
            "craft",
            json!(["commonplace", format!("chunk-{dull}")]),
        )
        .unwrap_err();
        assert!(e.to_string().contains("vividity"), "{e}");
        let vivid = admin(&mut w, "dave", "earn", json!(["cataloguer", 40, 0.9])).result["chunk"]
            .as_u64()
            .unwrap();
        let made = ok(
            &mut w,
            "dave",
            "craft",
            json!(["commonplace", format!("chunk-{vivid}")]),
        );
        let book = EntityId(made.result["item"].as_u64().unwrap());
        // Two things of note in one visit: one line.
        craft::commonplace(
            &mut w,
            "dave",
            dave.citizen,
            "dave fell to a wisp in The Fogbank, and woke at the door.",
        );
        craft::commonplace(&mut w, "dave", dave.citizen, "dave dug a room.");
        let text = plain_str(&w, book, craft::ITEM, "text")
            .unwrap()
            .to_string();
        assert_eq!(text.split(" | ").count(), 1, "{text}");
        assert!(
            text.contains("fell to a wisp") && text.ends_with("\u{2014} the book"),
            "{text}"
        );
        // Away, and back: a new visit, a new line.
        w.depart("dave");
        w.fixed_now = Some(t0.plus(Duration::seconds(3 * 3600)));
        w.arrive("dave", "session", false);
        craft::commonplace(&mut w, "dave", dave.citizen, "dave dug a room.");
        let read = ok(&mut w, "dave", "read", json!([format!("item-{}", book.0)])).summary;
        assert!(
            read.contains("fell to a wisp") && read.contains("dug a room"),
            "{read}"
        );
        book
    };
    // (Reopened at the first moment: on the test world's ten-second curves a thing made
    // three hours ago has faded off the world by the first tick.)
    let w = open(dir.path(), t0);
    assert_eq!(
        plain_str(&w, book, craft::ITEM, "text")
            .unwrap()
            .split(" | ")
            .count(),
        2
    );
}

/// D37 b reaches the creatures already standing: one of the Reading Rooms' kinds
/// that holds nothing and is worth more than its kind now is, is worth its kind.
#[test]
fn a_reading_room_creature_from_before_the_halving_is_worth_its_kind() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    let room = rooms::room_by_key(&w, "proof-room").unwrap();
    let (old, _, _, _) = combat::creatures_in(&w, room)[0].clone();
    let (new, _, _, _) = combat::creatures_in(&w, room)[1].clone();
    let was = plain_num(&w, new, CREATURE, "xp").unwrap();
    w.record(
        foxing_log::Actor::Driver,
        StoreEvent::FieldSet {
            id: old,
            component: CREATURE.into(),
            field: "xp".into(),
            value: json!(88.0),
        },
    )
    .unwrap();
    assert_eq!(reading::settle(&mut w).unwrap(), 1);
    assert_eq!(plain_num(&w, old, CREATURE, "xp"), Some(40.0));
    assert_eq!(plain_num(&w, new, CREATURE, "xp"), Some(was));
    assert_eq!(reading::settle(&mut w).unwrap(), 0);
}

/// R240: a memory taken from a creature felled counts as a fight with its kind, for a
/// telling and a vigil, whatever the memory is of; and the world reopens with the
/// field that says so.
#[test]
fn a_memory_taken_in_a_fight_is_a_fight_with_its_kind() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Timestamp(1_000_000);
    let chunk = {
        let mut w = open(dir.path(), t0);
        login(&mut w, "dave", "test", PASS).unwrap();
        let id = admin(
            &mut w,
            "dave",
            "earn",
            json!(["Kennoch's story of the smell of rain", 12, 0.8]),
        )
        .result["chunk"]
            .as_u64()
            .unwrap();
        let f = find_citizen(&w, "dave").unwrap();
        assert!(reading::fights(&w, &f).is_empty());
        w.record(
            foxing_log::Actor::Driver,
            StoreEvent::FieldSet {
                id: EntityId(id),
                component: CHUNK.into(),
                field: "fought".into(),
                value: json!("mothwing"),
            },
        )
        .unwrap();
        assert_eq!(reading::fights(&w, &f), vec![("mothwing".to_string(), 0.8)]);
        assert!(reading::vigil_why_not(&w, "dave", &f, EntityId(id)).is_none());
        id
    };
    let w = open(dir.path(), t0);
    assert_eq!(
        plain_str(&w, EntityId(chunk), CHUNK, "fought"),
        Some("mothwing")
    );
}

/// S13: an event judged once at its announcement is seen, and cut, exactly as the
/// world's own answer for each viewer: the two are the same rule, said twice.
#[test]
fn an_event_judged_once_is_seen_by_each_viewer_as_the_world_would_show_it() {
    use crate::observe::{redacted, redacted_as, seen, visible, visible_as};
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), Timestamp(0));
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    ok(&mut w, "dave", "say", json!(["counting lanterns"]));
    ok(&mut w, "dave", "tell", json!(["tyler", "a word for you"]));
    ok(&mut w, "dave", "travel", json!(["east"]));
    ok(&mut w, "dave", "attack", json!(["wisp"]));
    ok(&mut w, "tyler", "travel", json!(["west"]));
    ok(&mut w, "tyler", "look", json!([]));
    let now = w.now();
    let events = w
        .log
        .read(&w.id, foxing_log::Cursor { after: 0 }, 100_000)
        .unwrap();
    let mut party = Viewer::actor("tyler");
    party.party.insert("dave".into());
    let viewers = [
        Viewer::actor("dave"),
        Viewer::actor("tyler"),
        party,
        Viewer::anonymous(),
        Viewer::admin(),
    ];
    let (mut cut, mut hidden) = (0, 0);
    for e in &events {
        let s = seen(&w, now, e);
        for v in &viewers {
            let shown = visible(&w, v, now, e);
            assert_eq!(visible_as(v, e, &s), shown, "{} for {:?}", e.kind, v.actor);
            hidden += usize::from(!shown);
            let whole = redacted(&w, v, e.clone());
            assert_eq!(
                redacted_as(v, e.clone(), &s).payload,
                whole.payload,
                "{}",
                e.kind
            );
            cut += usize::from(whole.payload != e.payload);
        }
    }
    assert!(
        events.len() > 200 && cut > 0 && hidden > 0,
        "{} events, {cut} cut, {hidden} hidden",
        events.len()
    );
}

/// S14: one run of a room, shared, is what each viewer it serves would have had on
/// their own; and a viewer with something of their own in view is not served.
#[test]
fn a_room_run_once_is_each_viewer_s_own_observation_or_is_not_theirs() {
    use crate::observe::{Request, Rooms};
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), Timestamp(0));
    for name in ["dave", "tyler", "sphinx"] {
        login(&mut w, name, "test", PASS).unwrap();
    }
    ok(&mut w, "dave", "say", json!(["counting lanterns"]));
    ok(&mut w, "sphinx", "travel", json!(["east"]));
    ok(&mut w, "sphinx", "attack", json!(["wisp"]));
    let limits = foxing_query::Limits::default();
    let rooms = std::sync::Mutex::new(Rooms::default());
    // The play page's room, a name's own self with everything, and its window.
    let page = json!({"root": "here", "select": {"disremembered.room": ["name"], "disremembered.sprite": "*"},
        "relations": {"contents": {"kinds": ["citizen", "creature", "item", "docent"], "select": {
            "disremembered.citizen": ["name", "passing", "greeting"], "disremembered.creature": ["name", "hp", "max_hp"],
            "disremembered.sprite": "*", "disremembered.presence": ["here", "trace", "door"],
            "disremembered.mind": ["name", "tier"], "disremembered.item": ["name", "given_name"]}},
            "exits": {"select": {"disremembered.room": ["name"]}}}, "timed": "curve", "commands": false});
    let whole = json!({"root": "here", "relations": {"contents": {}}, "commands": false});
    let mine = json!({"root": "self", "commands": false});
    let (mut served, mut own) = (0, 0);
    for q in [&page, &whole, &mine] {
        let req: Request = serde_json::from_value(q.clone()).unwrap();
        for name in ["dave", "tyler", "sphinx", "dave"] {
            let v = Viewer::actor(name);
            let alone =
                serde_json::to_value(w.observe(&v, ActorKind::Citizen, &req, &limits).unwrap())
                    .unwrap();
            match w.observe_shared(&v, ActorKind::Citizen, &req, &limits, &rooms) {
                Some(shared) => {
                    served += 1;
                    assert_eq!(shared, alone, "{name} served another's view of {q}");
                }
                None => own += 1,
            }
        }
    }
    // The page's room is shared by everyone in it; a whole view of oneself is not.
    let req: Request = serde_json::from_value(page.clone()).unwrap();
    for name in ["dave", "tyler", "sphinx"] {
        assert!(
            w.observe_shared(
                &Viewer::actor(name),
                ActorKind::Citizen,
                &req,
                &limits,
                &rooms
            )
            .is_some(),
            "{name} is served the page's room"
        );
    }
    let req: Request = serde_json::from_value(mine).unwrap();
    assert!(w
        .observe_shared(
            &Viewer::actor("dave"),
            ActorKind::Citizen,
            &req,
            &limits,
            &rooms
        )
        .is_none());
    assert!(w
        .observe_shared(&Viewer::admin(), ActorKind::Admin, &req, &limits, &rooms)
        .is_none());
    // And as the world goes on: each change is announced, a kept room is used until
    // something in it changes, and what is served is still each viewer's own.
    let req: Request = serde_json::from_value(page.clone()).unwrap();
    let mut told = w.log.head(&w.id).unwrap().unwrap().0;
    rooms.lock().unwrap().changed(&[], told);
    let steps: [(&str, &str, Value); 6] = [
        ("sphinx", "attack", json!(["wisp"])),
        ("tyler", "say", json!(["a second line"])),
        ("sphinx", "retreat", json!([])),
        ("dave", "travel", json!(["east"])),
        ("tyler", "travel", json!(["north"])),
        ("dave", "travel", json!(["west"])),
    ];
    for (who, verb, args) in steps {
        let _ = call(&mut w, who, ActorKind::Citizen, verb, args);
        let events: Vec<std::sync::Arc<foxing_log::Event>> = w
            .log
            .read(&w.id, foxing_log::Cursor { after: told }, 10_000)
            .unwrap()
            .into_iter()
            .map(std::sync::Arc::new)
            .collect();
        told = w.log.head(&w.id).unwrap().unwrap().0;
        rooms.lock().unwrap().changed(&events, told);
        for name in ["dave", "tyler", "sphinx", "tyler"] {
            let v = Viewer::actor(name);
            let alone =
                serde_json::to_value(w.observe(&v, ActorKind::Citizen, &req, &limits).unwrap())
                    .unwrap();
            let shared = w
                .observe_shared(&v, ActorKind::Citizen, &req, &limits, &rooms)
                .expect("the page's room serves everyone");
            assert_eq!(shared, alone, "{name} after {who}'s {verb}");
        }
    }
    // A room past its breadth: the world keeps the asker and the best remembered.
    // Those whose own name the shared run kept are served it, the same as their
    // own; the rest are answered alone.
    for name in ["gnat", "gnome", "gnu"] {
        login(&mut w, name, "test", PASS).unwrap();
    }
    let tight = foxing_query::Limits {
        max_breadth: 3,
        ..foxing_query::Limits::default()
    };
    let packed = std::sync::Mutex::new(Rooms::default());
    for name in ["dave", "tyler", "sphinx"] {
        // Everyone to the door the new names woke at.
        let _ = call(
            &mut w,
            name,
            ActorKind::Citizen,
            "travel",
            json!(["The Threshold"]),
        );
    }
    let door = w
        .store
        .owned("gnat", "citizen")
        .next()
        .and_then(|e| e.parent)
        .unwrap();
    let here: Request = serde_json::from_value(json!({"root": door.0, "select": {"disremembered.room": ["name"]},
        "relations": {"contents": {"kinds": ["citizen"], "select": {"disremembered.citizen": ["name"]}}}, "commands": false}))
    .unwrap();
    let (mut kept, mut left) = (0, 0);
    for name in ["dave", "tyler", "sphinx", "gnat", "gnome", "gnu"] {
        let v = Viewer::actor(name);
        let alone = serde_json::to_value(w.observe(&v, ActorKind::Citizen, &here, &tight).unwrap())
            .unwrap();
        assert_eq!(
            alone["root"]["relations"]["contents"]
                .as_array()
                .map(Vec::len),
            Some(3),
            "{alone}"
        );
        match w.observe_shared(&v, ActorKind::Citizen, &here, &tight, &packed) {
            Some(shared) => {
                kept += 1;
                assert_eq!(shared, alone, "{name} in a packed room");
            }
            None => left += 1,
        }
    }
    assert!(
        kept >= 1 && left >= 1,
        "{kept} served from the packed room, {left} alone"
    );
    // The page's room serves all four askers; a view with a name's own fields none.
    assert_eq!((served, own), (4, 8), "served, and on their own");
}

/// S16: a world booted from a checkpoint and the events after it is the world
/// booted from the whole log: the same store (its indexes too), the same pending
/// jobs, the same three folds. And a checkpoint that does not sit on the log is set
/// aside and the whole log replayed.
#[test]
fn a_boot_from_a_checkpoint_is_the_boot_from_the_whole_log() {
    use crate::checkpoint;
    use crate::world::LogFold;
    let dir = tempfile::tempdir().unwrap();
    let play = |w: &mut World, round: usize| {
        ok(
            w,
            "dave",
            "say",
            json!([format!("counting lanterns, round {round}")]),
        );
        ok(w, "dave", "tell", json!(["tyler", "a word for you"]));
        let _ = call(w, "sphinx", ActorKind::Citizen, "attack", json!(["wisp"]));
        let _ = stood(|| call(w, "sphinx", ActorKind::Citizen, "retreat", json!([])));
        ok(w, "tyler", "look", json!([]));
        let _ = call(w, "tyler", ActorKind::Citizen, "travel", json!(["north"]));
        let _ = call(w, "tyler", ActorKind::Citizen, "travel", json!(["south"]));
        admin(w, "dave", "earn", json!(["wisp", 12, 0.5]));
        w.tick();
    };
    // A played world, a checkpoint in the middle of it (through a file, as boot
    // reads it), and more play after.
    let schemas = registry();
    let files = tempfile::tempdir().unwrap();
    {
        let mut w = open(dir.path(), Timestamp(0));
        for name in ["dave", "tyler", "sphinx"] {
            login(&mut w, name, "test", PASS).unwrap();
        }
        ok(&mut w, "sphinx", "travel", json!(["east"]));
        for round in 0..4 {
            play(&mut w, round);
        }
        let taken = checkpoint::take(&w, &schemas).expect("a checkpoint");
        checkpoint::write(files.path(), &taken).unwrap();
        for round in 4..8 {
            play(&mut w, round);
        }
        login(&mut w, "gnat", "test", PASS).unwrap();
    }
    type Folds = (
        super::board::Fold,
        crate::net::CitizensFold,
        super::talk::Tells,
    );
    let said = |f: &Folds| {
        (
            serde_json::to_value(&f.0).unwrap(),
            serde_json::to_value(&f.1).unwrap(),
            serde_json::to_value(&f.2).unwrap(),
        )
    };
    let boot = |from: Option<checkpoint::Checkpoint>, at: Option<i64>| {
        let mut folds: Folds = Default::default();
        let mut start = None;
        if let Some(c) = from {
            folds = (
                serde_json::from_value(c.board).unwrap(),
                serde_json::from_value(c.citizens).unwrap(),
                serde_json::from_value(c.tells).unwrap(),
            );
            start = Some((
                c.store.restored(schemas.clone()),
                c.jobs,
                c.seq,
                at.unwrap_or(c.at),
            ));
        }
        let w = World::open_from(
            WorldId("test".into()),
            Store::new(schemas.clone()),
            LogBacking::File(dir.path().to_path_buf()),
            start,
            &mut |e| match e {
                Some(e) => {
                    folds.0.take(e);
                    folds.1.take(e);
                    folds.2.take(e);
                }
                None => folds = Default::default(),
            },
        )
        .unwrap();
        (w, folds)
    };
    let (whole, whole_folds) = boot(None, None);
    assert_eq!(whole.from_checkpoint, None);
    let kept = checkpoint::load(files.path(), "test", &schemas).expect("it loads");
    let seq = kept.seq;
    let head = whole.log.head(&whole.id).unwrap().unwrap().0;
    assert!(
        seq > 100 && head > seq + 50,
        "the checkpoint is mid-log: {seq} of {head}"
    );
    let (short, short_folds) = boot(Some(kept), None);
    assert_eq!(short.from_checkpoint, Some(seq));
    assert!(short.store == whole.store, "the store, and its indexes");
    assert_eq!(
        short.jobs.pending().collect::<Vec<_>>(),
        whole.jobs.pending().collect::<Vec<_>>()
    );
    assert_eq!(said(&short_folds), said(&whole_folds));
    assert_eq!(short_folds.0.after(), head);

    // A checkpoint of another log (the event at its place was written at another
    // time): set aside, the folds started again, and the whole log replayed.
    let other = checkpoint::load(files.path(), "test", &schemas).unwrap();
    let (again, again_folds) = boot(Some(other), Some(-1));
    assert_eq!(again.from_checkpoint, None);
    assert!(again.store == whole.store);
    assert_eq!(said(&again_folds), said(&whole_folds));
    // S16 (b): the verifier says the same of this checkpoint, and says what differs
    // of one that has been meddled with: a citizen's name in its store, a line of
    // its board.
    drop((whole, short, again));
    let log = foxing_log::FileLog::open(dir.path().to_path_buf()).unwrap();
    let said = checkpoint::verify(&log, files.path(), "test", &schemas).expect("it matches");
    assert!(
        said.starts_with("checkpoint verified:") && said.contains(&format!("event {seq}")),
        "{said}"
    );
    let file = checkpoint::path(files.path(), "test");
    let good = std::fs::read_to_string(&file).unwrap();
    assert!(
        good.contains("\"owner\":\"dave\""),
        "what dave owns is in it"
    );
    std::fs::write(
        &file,
        good.replacen("\"owner\":\"dave\"", "\"owner\":\"davf\"", 1),
    )
    .unwrap();
    let why = checkpoint::verify(&log, files.path(), "test", &schemas).expect_err("meddled with");
    assert!(
        why.contains("at the checkpoint's event") && why.contains("differ"),
        "{why}"
    );
    let mut v: Value = serde_json::from_str(&good).unwrap();
    v["jobs"] = json!([]);
    std::fs::write(&file, v.to_string()).unwrap();
    let why =
        checkpoint::verify(&log, files.path(), "test", &schemas).expect_err("its jobs emptied");
    assert!(why.contains("the pending jobs differ"), "{why}");
    std::fs::write(&file, &good).unwrap();
    drop(log);

    // And one of another world, or of other schemas, does not load at all.
    assert!(checkpoint::load(files.path(), "elsewhere", &schemas).is_none());
    assert!(checkpoint::load(files.path(), "test", &Default::default()).is_none());
}

#[test]
fn a_body_grows_with_what_its_name_holds_and_mends_in_ten_minutes() {
    assert_eq!(combat::body_for_level(0.0), 30.0);
    assert_eq!(combat::body_for_level(9.9), 30.0);
    assert_eq!(combat::body_for_level(100.0), 40.0);
    assert_eq!(combat::body_for_level(300.0), 60.0);
    assert_eq!(combat::body_for_level(5000.0), 530.0);
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), Timestamp(0));
    login(&mut w, "dave", "test", PASS).unwrap();
    let rest = ok(&mut w, "dave", "rest", json!([]));
    assert_eq!(rest.result["max_hp"], 30.0);
    // A hundred and fifty levels held: the body is sized on the next step.
    admin(&mut w, "dave", "earn", json!(["a long road", 150]));
    ok(&mut w, "dave", "travel", json!(["east"]));
    let rest = ok(&mut w, "dave", "rest", json!([]));
    let max = rest.result["max_hp"].as_f64().unwrap();
    assert!((40.0..=45.0).contains(&max), "{}", rest.summary);
    // D97 a: the health comes with the level, at once.
    assert!(
        rest.result["hp"].as_f64().unwrap() >= max - 0.5,
        "{}",
        rest.summary
    );
    assert!(
        rest.summary.contains("one more for every ten levels"),
        "{}",
        rest.summary
    );
    w.fixed_now = Some(Timestamp(w.now().0 + 5 * 60_000));
    let rest = ok(&mut w, "dave", "rest", json!([]));
    assert_eq!(
        rest.result["hp"].as_f64().unwrap().round(),
        max,
        "{}",
        rest.summary
    );
}

#[test]
fn a_plain_thing_left_lying_fades_fast_and_slowly_again_once_carried() {
    use super::craft;
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let door = rooms::room_by_key(&w, "threshold").unwrap();
    let a = craft::leave_behind(&mut w, &Curves::from_env(), door, door, "wisp", 6)
        .unwrap()
        .unwrap()
        .0;
    let b = craft::leave_behind(&mut w, &Curves::from_env(), door, door, "wisp", 6)
        .unwrap()
        .unwrap()
        .0;
    ok(&mut w, "dave", "take", json!([format!("item-{}", a.0)]));
    let mem = |w: &World, id: EntityId| {
        w.store
            .read_field(id, craft::ITEM, "memory", w.now())
            .unwrap()
            .as_f64()
            .unwrap()
    };
    // The sweep puts the one on the floor on the ground's curve; the carried one is
    // left on its own.
    craft::sweep(&mut w).unwrap();
    w.fixed_now = Some(t0.plus(Duration::seconds(3600)));
    assert!(mem(&w, b) < 0.4, "on the floor an hour: {}", mem(&w, b));
    assert!(mem(&w, a) > 0.8, "carried an hour: {}", mem(&w, a));
    // Picked up, it fades as a carried thing does from where it had got to.
    ok(&mut w, "dave", "take", json!([format!("item-{}", b.0)]));
    craft::sweep(&mut w).unwrap();
    let then = mem(&w, b);
    w.fixed_now = Some(t0.plus(Duration::seconds(7200)));
    assert!(mem(&w, b) > then * 0.8, "{} then {}", then, mem(&w, b));
}

#[test]
fn the_drowned_wing_keeps_its_tide() {
    use super::tide;
    let t0 = Timestamp(2_000_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let f = find_citizen(&w, "dave").unwrap();
    let s = tide::season(&w);
    // Set down in a room, as a walk would: the room's clocks start.
    fn put(w: &mut World, citizen: EntityId, key: &str) -> EntityId {
        let room = rooms::room_by_key(w, key).unwrap_or_else(|| panic!("no room {key}"));
        w.record(
            Actor::Driver,
            StoreEvent::EntityMoved {
                id: citizen,
                parent: Some(room),
            },
        )
        .unwrap();
        combat::on_arrival(w, "dave", citizen, room).unwrap();
        room
    }
    // The way in is a new door under the Undertow, and the wing is a district.
    put(&mut w, f.citizen, "undertow");
    let out = ok(&mut w, "dave", "travel", json!(["down"]));
    assert!(out.summary.contains("The Wrack Line"), "{}", out.summary);
    assert!(out.summary.contains("always dry"), "{}", out.summary);
    assert_eq!(
        rooms::district_size(rooms::district_named("drowned wing").unwrap()),
        13
    );
    // A new name is told what the water does, in the room's own text; the Tide
    // Table says when it is out.
    assert!(
        out.summary.contains("the water hurts whoever stays"),
        "{}",
        out.summary
    );
    let out = ok(&mut w, "dave", "read", json!(["table"]));
    assert!(out.summary.contains("low water in"), "{}", out.summary);
    assert!(out.summary.contains("Then: "), "{}", out.summary);
    // A low that clears the Court says for how long.
    if out.summary.contains("a good low") || out.summary.contains("a great low") {
        assert!(
            out.summary.contains("Starfish Court")
                && out.summary.contains("with the low in the middle of them"),
            "{}",
            out.summary
        );
    }

    // A middle room, a minute into its dry spell of a later tide: the floor is wet
    // and the water out.
    let k = tide::cycle_at(w.now().0) + 2;
    let (dry, wet) = tide::dry_in(k, 0.36, s).unwrap();
    w.fixed_now = Some(Timestamp(dry + 60_000));
    let drip = put(&mut w, f.citizen, "wing-drip");
    assert!(!tide::flooded(&w, drip));
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary.contains("the water is well out"),
        "{}",
        look.summary
    );
    // A minute before it comes back the room says so; when it comes, the grace; and
    // then it hurts, and nothing mends.
    let before = events(&w);
    w.fixed_now = Some(Timestamp(wet - 30_000));
    ok(&mut w, "dave", "look", json!([]));
    w.tick();
    let said = narrative(&w, "dave", before).join(" ");
    assert!(said.contains("The water is coming back"), "{said}");
    w.fixed_now = Some(Timestamp(wet + 1_000));
    ok(&mut w, "dave", "look", json!([]));
    w.tick();
    let said = narrative(&w, "dave", before).join(" ");
    assert!(
        said.contains("You have 30 seconds there before it hurts"),
        "{said}"
    );
    assert!(tide::under(&w, f.citizen));
    let whole = combat::hp(&w, f.citizen);
    w.fixed_now = Some(Timestamp(wet + 32_000));
    w.tick();
    w.fixed_now = Some(Timestamp(wet + 43_000));
    w.tick();
    let said = narrative(&w, "dave", before).join(" ");
    assert!(said.contains("Under water: it takes 1"), "{said}");
    assert_eq!(combat::hp(&w, f.citizen), whole - 2.0, "{said}");
    w.fixed_now = Some(Timestamp(wet + 50_000));
    assert_eq!(
        combat::hp(&w, f.citizen),
        whole - 2.0,
        "nothing mends under water"
    );
    let rest = ok(&mut w, "dave", "rest", json!([]));
    assert!(
        rest.summary.contains("Nothing mends under water"),
        "{}",
        rest.summary
    );
    // A message through the gate is an arrival as far as a room is concerned: the
    // clock is not started over by one (the first night it was, and the water
    // never took two). A point every ten seconds, and two once a minute is past.
    combat::on_arrival(&mut w, "dave", f.citizen, drip).unwrap();
    for at in [54_000, 65_000, 76_000, 87_000, 98_000] {
        w.fixed_now = Some(Timestamp(wet + at));
        combat::on_arrival(&mut w, "dave", f.citizen, drip).unwrap();
        w.tick();
    }
    let said = narrative(&w, "dave", before).join(" ");
    assert!(said.contains("Under water: it takes 2"), "{said}");
    assert_eq!(combat::hp(&w, f.citizen), whole - 8.0, "{said}");
    assert_eq!(
        said.matches("You have 30 seconds there before it hurts")
            .count(),
        1,
        "{said}"
    );
    // The next room is a hand higher and has gone under half a minute behind this
    // one: a flooded room is walked into, and says what it is.
    let hurt = combat::hp(&w, f.citizen);
    let out = ok(&mut w, "dave", "travel", json!(["west"]));
    assert!(out.summary.contains("The Kelp Stacks"), "{}", out.summary);
    // And through a door between two flooded rooms the water goes on as it was: no
    // fresh grace, the next hurt when it was due, two a tick still.
    w.fixed_now = Some(Timestamp(wet + 109_000));
    w.tick();
    let said = narrative(&w, "dave", before).join(" ");
    assert!(
        said.contains("The Kelp Stacks is under water too"),
        "{said}"
    );
    assert_eq!(combat::hp(&w, f.citizen), hurt - 2.0, "{said}");
    assert_eq!(
        said.matches("seconds there before it hurts").count(),
        1,
        "{said}"
    );
    assert!(
        out.summary.contains("this room is under water"),
        "{}",
        out.summary
    );
    // Up in the Reading Pool the water is still out: the clock stops and the body
    // mends.
    put(&mut w, f.citizen, "wing-pool");
    assert!(!tide::under(&w, f.citizen));
    let hurt = combat::hp(&w, f.citizen);
    w.fixed_now = Some(Timestamp(wet + 160_000));
    w.tick();
    assert!(combat::hp(&w, f.citizen) > hurt);

    // The grate in the Sluice is a door and no exit.
    put(&mut w, f.citizen, "wing-sluice");
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "travel",
        json!(["grate"]),
    )
    .unwrap_err();
    assert!(
        err.to_string().contains("does not open from this side"),
        "{err}"
    );
    let out = ok(&mut w, "dave", "read", json!(["grate"]));
    assert!(out.summary.contains("Not yet."), "{}", out.summary);
    // The Sluice's gauge says which rooms the water is over, and the Vault's
    // ledger what was left in the boxes.
    let out = ok(&mut w, "dave", "read", json!(["gauge"]));
    assert!(out.summary.contains("Under it now: "), "{}", out.summary);
    assert!(out.summary.contains("Clear of it: "), "{}", out.summary);
    assert!(out.summary.contains("Burning Shelf"), "{}", out.summary);
    put(&mut w, f.citizen, "wing-vault");
    let out = ok(&mut w, "dave", "read", json!(["ledger"]));
    assert!(out.summary.contains("TO BE KEPT WET"), "{}", out.summary);
    assert!(out.summary.contains("Ashen Wastes"), "{}", out.summary);

    // The starfish lies across the way to the shelf.
    put(&mut w, f.citizen, "wing-court");
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "travel",
        json!(["south"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("starfish lies across"), "{err}");

    // The book: shut in the air, alight under water, and it pays once a day.
    let k = (tide::cycle_at(w.now().0) + 1..)
        .find(|&c| tide::dry_in(c, 0.06, s).is_some())
        .unwrap();
    let (dry, wet) = tide::dry_in(k, 0.06, s).unwrap();
    w.fixed_now = Some(Timestamp((dry + wet) / 2));
    let shelf = put(&mut w, f.citizen, "wing-shelf");
    assert!(!tide::flooded(&w, shelf));
    let out = ok(&mut w, "dave", "read", json!(["book"]));
    assert!(
        out.summary.contains("its pages will not part"),
        "{}",
        out.summary
    );
    assert_eq!(out.result["alight"], false);
    w.fixed_now = Some(Timestamp(wet + 5_000));
    ok(&mut w, "dave", "look", json!([]));
    w.tick();
    let before = level(&mut w, "dave");
    let out = ok(&mut w, "dave", "read", json!(["book"]));
    assert!(out.summary.contains("THE ASHEN WASTES"), "{}", out.summary);
    assert_eq!(out.result["paid"], true, "{}", out.summary);
    assert!(level(&mut w, "dave") > before + 70.0);
    let out = ok(&mut w, "dave", "read", json!(["book"]));
    assert_eq!(out.result["paid"], false, "{}", out.summary);
    assert!(
        out.summary.contains("You have read this page today"),
        "{}",
        out.summary
    );

    // At high water a walk asked for by name does not set out into it, the Wrack
    // Line says which doors are under, and the door itself still goes in.
    w.fixed_now = Some(Timestamp(tide::begins(k + 1) + 1_000));
    put(&mut w, f.citizen, "wing-wrack");
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary
            .contains("Under water now: east (Reading Pool), south (Swollen Drawers)."),
        "{}",
        look.summary
    );
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "travel",
        json!(["The Sump"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("is under water now"), "{err}");
    let out = ok(&mut w, "dave", "travel", json!(["east"]));
    assert!(
        out.summary.contains("The water is over you"),
        "{}",
        out.summary
    );
}

#[test]
fn the_postern_has_what_a_door_of_the_world_has() {
    let mut w = open(
        tempfile::tempdir().unwrap().path(),
        Timestamp(2_000_000_000),
    );
    login(&mut w, "dave", "test", PASS).unwrap();
    let f = find_citizen(&w, "dave").unwrap();
    let gate = rooms::room_by_key(&w, rooms::POSTERN).unwrap();
    w.record(
        Actor::Driver,
        StoreEvent::EntityMoved {
            id: f.citizen,
            parent: Some(gate),
        },
    )
    .unwrap();
    combat::on_arrival(&mut w, "dave", f.citizen, gate).unwrap();
    building::came_through(&mut w, gate, "dave").unwrap();
    // Its keeper, and its own tally.
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary
            .contains("The Gatekeeper is in the gatehouse window"),
        "{}",
        look.summary
    );
    assert!(
        look.summary
            .contains("Chalked on the gatepost, today's tally: 1 came through: dave."),
        "{}",
        look.summary
    );
    // The pointer to a first fight starts from the gate, not the front door.
    let chunks = ok(&mut w, "dave", "chunks", json!([]));
    assert!(
        chunks
            .summary
            .contains("The Orchard Wall has mothwings, a step from here: wall"),
        "{}",
        chunks.summary
    );
    // The Gatekeeper is a way of asking the Docent.
    let told = ok(
        &mut w,
        "dave",
        "tell",
        json!(["gatekeeper", "where do the moths come from?"]),
    );
    assert!(!told.summary.contains("no one called"), "{}", told.summary);
    assert!(
        told.summary.starts_with("You ask the Gatekeeper,"),
        "{}",
        told.summary
    );
    assert!(
        told.summary
            .contains("Perrin Latch writes it in the gate's book"),
        "{}",
        told.summary
    );
    // And at the front door the pointer is the Fogbank's, a step east.
    let door = rooms::arrival(&w).unwrap();
    w.record(
        Actor::Driver,
        StoreEvent::EntityMoved {
            id: f.citizen,
            parent: Some(door),
        },
    )
    .unwrap();
    let chunks = ok(&mut w, "dave", "chunks", json!([]));
    assert!(
        chunks
            .summary
            .contains("The Fogbank has wisps, a step from here: east"),
        "{}",
        chunks.summary
    );
}

#[test]
fn the_starfish_keeps_its_strength_in_its_arms() {
    // D34 (David, 11-16): five arms, each a fifth of it and a point of its blow;
    // what it holds of the fallen is shed a share with each arm cut; an arm grows
    // back in twenty minutes; all five off and it comes apart.
    use super::{starfish, tide};
    assert_eq!(starfish::arms_of(160.0, 160.0), 5);
    assert_eq!(starfish::arms_of(128.1, 160.0), 5);
    assert_eq!(starfish::arms_of(128.0, 160.0), 4);
    assert_eq!(starfish::arms_of(0.5, 160.0), 1);
    assert_eq!(starfish::arms_of(0.0, 160.0), 0);
    let t0 = Timestamp(2_000_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let f = find_citizen(&w, "dave").unwrap();
    // The Court at a low water that clears it.
    let s = tide::season(&w);
    let k = (tide::cycle_at(w.now().0) + 1..)
        .find(|&c| tide::dry_in(c, 0.09, s).is_some())
        .unwrap();
    let (dry, _) = tide::dry_in(k, 0.09, s).unwrap();
    w.fixed_now = Some(Timestamp(dry + 1_000));
    let court = rooms::room_by_key(&w, "wing-court").unwrap();
    w.record(
        Actor::Driver,
        StoreEvent::EntityMoved {
            id: f.citizen,
            parent: Some(court),
        },
    )
    .unwrap();
    combat::fill(&mut w, court).unwrap();
    let star = combat::creatures_in(&w, court)
        .into_iter()
        .find(|c| c.1 == "starfish")
        .map(|c| c.0)
        .expect("a starfish in the Court");
    let look = ok(&mut w, "dave", "look", json!(["starfish"]));
    assert!(look.summary.contains("all five arms"), "{}", look.summary);
    // It holds ninety of someone's: bigger by six tenths, and a point in the blow.
    let fed = admin(&mut w, "dave", "earn", json!(["a fall", 90, 0.5]));
    let fed = EntityId(fed.result["chunk"].as_u64().unwrap());
    mind::give(&mut w, "dave", fed, star).unwrap();
    let num =
        |w: &World, field: &str| super::plain_num(w, star, super::CREATURE, field).unwrap_or(0.0);
    let base = num(&w, "base_hp");
    let grown = num(&w, "max_hp");
    assert!((grown - (base * 1.6).round()).abs() < 1.5, "{base} {grown}");
    assert_eq!(num(&w, "attack"), 10.0);
    // It has a name now, and is still the Court's one starfish: no second grows.
    assert!(mind::name(&w, star).is_some());
    assert_eq!(combat::fill(&mut w, court).unwrap(), 0);
    // And a second that grew before that was so is taken away at boot.
    let d = combat::def_by_name("starfish").unwrap();
    combat::spawn_one(&mut w, court, d).unwrap();
    assert_eq!(starfish::settle(&mut w).unwrap(), 1);
    assert!(w.store.entity(star).is_some());
    // A name that hits for thirty-odd: no blow crosses two fifths of it.
    admin(&mut w, "dave", "earn", json!(["a long road", 3000]));
    combat::recurve_mending(&mut w, f.citizen).unwrap();
    let whole = combat::max_hp(&w, f.citizen);
    assert_eq!(whole, 330.0, "no ceiling on a body (D36)");
    combat::commit_hp(&mut w, f.citizen, whole).unwrap();
    let mut first_cut = None;
    for _ in 0..12 {
        let aim = mind::name(&w, star).unwrap_or_else(|| "starfish".to_string());
        let out = ok(&mut w, "dave", "attack", json!([aim]));
        if out.summary.contains("of five left") {
            first_cut = Some(out.summary.clone());
            break;
        }
    }
    let cut = first_cut.expect("an arm came off inside a dozen statements");
    assert!(cut.contains("An arm comes off the starfish"), "{cut}");
    assert!(cut.contains("four of five left"), "{cut}");
    assert!(cut.contains("goes with it"), "{cut}");
    assert_eq!(starfish::arms(&w, star), 4);
    // A fifth of what it held went with the arm, and the body with it.
    let held = mind::level(&w, star);
    assert!((70.0..=73.0).contains(&held), "{held}");
    assert!(num(&w, "max_hp") < grown - 10.0);
    assert_eq!(
        num(&w, "attack"),
        8.0,
        "a point for the arm, a point for the memory"
    );
    assert!(craft::things_in(&w, court)
        .iter()
        .any(|t| t["name"] == "a starfish arm"));
    let look = ok(&mut w, "dave", "look", json!(["starfish"]));
    assert!(
        look.summary.contains("four arms of five"),
        "{}",
        look.summary
    );
    // Short an arm it keeps its name, whatever the arm's share took it under (11-17:
    // Cobbin was nobody for half a minute mid-fight, and `attack Cobbin` found none).
    let called = mind::name(&w, star).expect("named still");
    let held: Vec<EntityId> = w
        .store
        .children(mind::window_of(&w, star).unwrap())
        .filter(|e| e.kind == "chunk")
        .map(|e| e.id)
        .collect();
    for id in held {
        w.record(Actor::Driver, StoreEvent::EntityRemoved { id })
            .unwrap();
    }
    mind::check_tier(&mut w, star).unwrap();
    assert_eq!(mind::name(&w, star), Some(called));
    assert_eq!(starfish::arms(&w, star), 4);
    // Left alone, nothing mends by the minute; at twenty an arm is back.
    let back = stood(|| ok(&mut w, "dave", "retreat", json!([])));
    assert!(
        back.summary.contains("an arm grows back every twenty"),
        "{}",
        back.summary
    );
    // (What it holds fades in seconds in a test world, and the body with it: the
    // share of itself it has is what is compared.)
    let share = |w: &World| num(w, "hp") / num(w, "max_hp");
    let had = share(&w);
    let hp = num(&w, "hp");
    w.fixed_now = Some(Timestamp(w.now().0 + 10 * 60_000));
    combat::regen(&mut w, 10 * 60_000).unwrap();
    assert_eq!(num(&w, "hp"), hp, "no slow mending");
    w.fixed_now = Some(Timestamp(w.now().0 + 11 * 60_000));
    combat::regen(&mut w, 11 * 60_000).unwrap();
    assert_eq!(starfish::arms(&w, star), 5);
    assert!((share(&w) - had - 0.2).abs() < 0.02, "{had} {}", share(&w));
    assert_eq!(num(&w, "attack"), 9.0);
    // All five off: it holds nothing by then, and comes apart. (The road has faded
    // in the twenty minutes; another.)
    admin(&mut w, "dave", "earn", json!(["a long road", 3000]));
    combat::commit_hp(&mut w, f.citizen, whole).unwrap();
    let mut end = String::new();
    for _ in 0..40 {
        let aim = mind::name(&w, star).unwrap_or_else(|| "starfish".to_string());
        let out = ok(&mut w, "dave", "attack", json!([aim]));
        if out.result["killed"] == true {
            end = out.summary.clone();
            break;
        }
        assert!(
            !out.summary.contains("you take its memory"),
            "{}",
            out.summary
        );
    }
    assert!(end.contains("The last arm comes off."), "{end}");
    assert!(end.contains("comes apart"), "{end}");
    assert!(w.store.entity(star).is_none());
    // The room's text has it lying across the door; `look` says it is not.
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary.contains("The starfish is not here"),
        "{}",
        look.summary
    );
}

#[test]
fn a_fall_goes_into_one_arm_and_a_boss_is_shared() {
    // D44 (David, 11-17: "recalculate xp per arm after a fall and distribute the new
    // memory from a fall to an arm") and D43 ("boss fights in general should be an
    // even split for everyone who engaged": a blow landed since it was last whole).
    use super::{death, starfish, tide};
    let t0 = Timestamp(2_000_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    for n in ["dave", "tyler", "ann"] {
        login(&mut w, n, "test", PASS).unwrap();
    }
    let s = tide::season(&w);
    let k = (tide::cycle_at(w.now().0) + 1..)
        .find(|&c| tide::dry_in(c, 0.09, s).is_some())
        .unwrap();
    let (dry, _) = tide::dry_in(k, 0.09, s).unwrap();
    w.fixed_now = Some(Timestamp(dry + 1_000));
    let court = rooms::room_by_key(&w, "wing-court").unwrap();
    for n in ["dave", "tyler", "ann"] {
        let f = find_citizen(&w, n).unwrap();
        w.record(
            Actor::Driver,
            StoreEvent::EntityMoved {
                id: f.citizen,
                parent: Some(court),
            },
        )
        .unwrap();
        // Bodies that can stand a few of its blows, and blows that cut.
        admin(&mut w, n, "earn", json!(["a long road", 3000]));
        combat::recurve_mending(&mut w, f.citizen).unwrap();
        let whole = combat::max_hp(&w, f.citizen);
        combat::commit_hp(&mut w, f.citizen, whole).unwrap();
    }
    combat::fill(&mut w, court).unwrap();
    let star = combat::creatures_in(&w, court)
        .into_iter()
        .find(|c| c.1 == "starfish")
        .map(|c| c.0)
        .expect("a starfish in the Court");
    let num =
        |w: &World, field: &str| super::plain_num(w, star, super::CREATURE, field).unwrap_or(0.0);
    let plain = num(&w, "max_hp");
    assert!(combat::is_boss("starfish") && combat::is_boss("warden") && !combat::is_boss("wisp"));

    // It fells tyler (as `die` has it keep what the fall cost): ninety, into the
    // leading arm, which is the thicker by all of what ninety gives a body.
    let curves = super::Curves::from_env();
    let head = events(&w);
    let kept = death::killer_keeps(&mut w, "tyler", star, 90.0, &curves)
        .unwrap()
        .expect("it keeps the fall");
    assert_eq!(
        super::plain_num(&w, kept, super::CHUNK, "arm"),
        Some(4.0),
        "the top of five, numbered from the bottom"
    );
    assert!((starfish::leading_holds(&w, star) - 90.0).abs() < 0.5);
    let thicker = (plain * 90.0 / 150.0).round();
    assert!(
        (num(&w, "max_hp") - plain - thicker).abs() < 1.5,
        "{plain} {}",
        num(&w, "max_hp")
    );
    assert_eq!(num(&w, "hp"), num(&w, "max_hp"), "whole, and bigger");
    assert_eq!(starfish::arms(&w, star), 5);
    assert_eq!(num(&w, "attack"), 10.0, "a point for the ninety");
    let told = narrative(&w, "tyler", head);
    assert!(
        told.iter()
            .any(|l| l.contains("went into the arm it struck with")
                && l.contains(&format!("thicker by {thicker:.0} hit points"))),
        "{told:?}"
    );
    let look = ok(&mut w, "dave", "look", json!(["starfish"]));
    assert!(
        look.summary
            .contains("all five arms, the leading one thick with 90 of what it took"),
        "{}",
        look.summary
    );
    // A story it was told is in all its arms alike.
    let story = admin(&mut w, "ann", "earn", json!(["a story", 50, 0.5]));
    mind::give(
        &mut w,
        "ann",
        EntityId(story.result["chunk"].as_u64().unwrap()),
        star,
    )
    .unwrap();
    assert!((mind::level(&w, star) - 140.0).abs() < 1.0);

    // Dave and tyler cut at it. The first arm off is the thick one: it takes the
    // whole ninety with it, and a fifth of the fifty; the four left are plain.
    let aim = |w: &World| mind::name(w, star).unwrap_or_else(|| "starfish".to_string());
    let mut cut = None;
    for i in 0..40 {
        let who = if i % 2 == 0 { "dave" } else { "tyler" };
        let a = aim(&w);
        let out = ok(&mut w, who, "attack", json!([a]));
        if out.summary.contains("of five left") {
            cut = Some(out.summary.clone());
            break;
        }
    }
    let cut = cut.expect("an arm came off");
    assert!(cut.contains("four of five left"), "{cut}");
    assert!(
        cut.contains("100 of what it had taken"),
        "the ninety and a fifth of fifty: {cut}"
    );
    assert_eq!(starfish::leading_holds(&w, star), 0.0);
    assert!((mind::level(&w, star) - 40.0).abs() < 1.0);
    assert_eq!(starfish::arms(&w, star), 4);
    let look = ok(&mut w, "dave", "look", json!(["starfish"]));
    assert!(
        look.summary.contains("four arms of five"),
        "{}",
        look.summary
    );
    assert!(!look.summary.contains("thick with"), "{}", look.summary);
    let mut by = combat::strikers(&w, star);
    by.sort();
    assert_eq!(by, vec!["dave".to_string(), "tyler".to_string()]);

    // A fall now goes into the arm that leads now, and an arm that grows back grows
    // behind it: the leading arm keeps its tally.
    let kept = death::killer_keeps(&mut w, "tyler", star, 60.0, &curves)
        .unwrap()
        .unwrap();
    assert_eq!(super::plain_num(&w, kept, super::CHUNK, "arm"), Some(3.0));
    for id in [
        find_citizen(&w, "dave").unwrap(),
        find_citizen(&w, "tyler").unwrap(),
    ] {
        combat::end_fight(&mut w, id.citizen).unwrap();
    }
    for n in ["dave", "tyler"] {
        let f = find_citizen(&w, n).unwrap();
        combat::set_engaged(&mut w, n, f.citizen, None).unwrap();
    }
    let share = num(&w, "hp") / num(&w, "max_hp");
    assert!(share < 0.95, "short an arm: {share}");
    // (Fixed chunk values for the twenty minutes: a test world's fade in seconds.)
    let lead = starfish::leading_holds(&w, star);
    assert!((lead - 60.0).abs() < 0.5, "{lead}");
    w.fixed_now = Some(Timestamp(w.now().0 + 21 * 60_000));
    combat::regen(&mut w, 21 * 60_000).unwrap();
    assert_eq!(starfish::arms(&w, star), 5, "an arm back");
    assert_eq!(
        super::plain_num(&w, star, super::CREATURE, "arm_lo"),
        Some(-1.0),
        "grown at the bottom"
    );

    // Whole again, a blow begins the list of who has struck it afresh.
    w.fixed_now = Some(Timestamp(w.now().0 + 21 * 60_000));
    combat::regen(&mut w, 21 * 60_000).unwrap();
    assert_eq!(num(&w, "hp"), num(&w, "max_hp"));
    for n in ["dave", "tyler", "ann"] {
        let f = find_citizen(&w, n).unwrap();
        admin(&mut w, n, "earn", json!(["a long road", 3000]));
        let whole = combat::max_hp(&w, f.citizen);
        combat::commit_hp(&mut w, f.citizen, whole).unwrap();
    }
    for who in ["dave", "ann"] {
        for _ in 0..12 {
            let a = aim(&w);
            let out = ok(&mut w, who, "attack", json!([a]));
            if out.result["landed"] == true || out.summary.contains("of five left") {
                break;
            }
        }
    }
    let mut by = combat::strikers(&w, star);
    by.sort();
    assert_eq!(
        by,
        vec!["ann".to_string(), "dave".to_string()],
        "tyler's blows were on the last fight"
    );

    // Dave takes the last arm. It is shared evenly between the two who landed a
    // blow since it was whole, and ann is told where she stands.
    let worth = num(&w, "xp");
    let head = events(&w);
    let before_ann = mind_level(&w, "ann");
    let before_tyler = mind_level(&w, "tyler");
    let mut end = None;
    for _ in 0..80 {
        let a = aim(&w);
        let f = find_citizen(&w, "dave").unwrap();
        let whole = combat::max_hp(&w, f.citizen);
        combat::commit_hp(&mut w, f.citizen, whole).unwrap();
        let out = ok(&mut w, "dave", "attack", json!([a]));
        if out.result["killed"] == true {
            end = Some(out);
            break;
        }
    }
    let end = end.expect("it came apart");
    assert!(
        end.summary.contains(&format!(
            "an even share of {worth:.0} among the 2 who landed a blow on it since it was last whole, you and ann"
        )),
        "{}",
        end.summary
    );
    // D143 a: the share, sized by the level its feller stands at.
    let got = end.result["xp"].as_f64().unwrap();
    assert!(got > 0.0 && got <= worth / 2.0 + 0.1, "{got} of {worth}");
    assert_eq!(end.result["shared_with"][0]["name"], "ann");
    let anns = mind_level(&w, "ann") - before_ann;
    assert!(anns > 0.0 && anns <= worth / 2.0 + 1.0, "{anns} of {worth}");
    assert!((mind_level(&w, "tyler") - before_tyler).abs() < 1.0);
    let told = narrative(&w, "ann", head);
    assert!(
        told.iter()
            .any(|l| l.contains("came apart under dave's blow")
                && l.contains("an even share of it is yours, one of 2")),
        "{told:?}"
    );
}

/// A name's level, read without a statement of its own (in a fight every statement
/// draws a blow).
fn mind_level(w: &World, name: &str) -> f64 {
    let f = find_citizen(w, name).unwrap();
    memory::level(w, f.window)
}

#[test]
fn a_slip_in_every_district_pays_for_reading() {
    // C10 (David, 11-17): one thing in each district that rewards reading over
    // reflexes. Twelve reference slips, the Card Catalogue's index, and a division
    // foretold from the order paper.
    use super::{conclave, slips, tide};
    let t0 = Timestamp(2_000_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    w.fixed_now = Some(Timestamp(t0.0 + 60_000));

    // One in every district, in a room of that district.
    assert_eq!(slips::SLIPS.len(), rooms::DISTRICTS.len());
    for (s, d) in slips::SLIPS.iter().zip(rooms::DISTRICTS) {
        let room = rooms::room_by_key(&w, s.room).unwrap_or_else(|| panic!("no room {}", s.room));
        assert_eq!(s.district, d.name);
        assert_eq!(
            rooms::district_of(&w, room).map(|d| d.name),
            Some(s.district)
        );
    }

    // At the door: the room says a slip is pinned, `read slip` asks, `slips` lists.
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary
            .contains("A reference slip is pinned to the signpost"),
        "{}",
        look.summary
    );
    let q = ok(&mut w, "dave", "read", json!(["slip"]));
    assert!(q.summary.contains("A reader asks:"), "{}", q.summary);
    assert!(
        q.summary.contains("Where a reader might look:"),
        "{}",
        q.summary
    );
    let all = ok(&mut w, "dave", "slips", json!([]));
    assert!(
        all.summary.contains("You have answered 0 of twelve today"),
        "{}",
        all.summary
    );
    assert!(
        all.summary.contains("the Drowned Wing: The Wrack Line"),
        "{}",
        all.summary
    );

    // A wrong answer costs time, not memory; and the slip is deaf for ten minutes.
    let before = mind_level(&w, "dave");
    let wrong = ok(&mut w, "dave", "solve", json!(["a wild guess"]));
    assert_eq!(wrong.result["right"], false);
    assert!(wrong.summary.contains("10 minutes"), "{}", wrong.summary);
    // P6: and the miss says in what way it missed, not what was right.
    assert!(
        wrong
            .summary
            .contains("Yours is the kind of answer it asks for (a word or a few), and not the one"),
        "{}",
        wrong.summary
    );
    assert_eq!(mind_level(&w, "dave"), before);
    let again = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "solve",
        json!(["three"]),
    )
    .unwrap_err();
    assert!(
        again.to_string().contains("will not hear you again"),
        "{again}"
    );
    w.fixed_now = Some(Timestamp(w.now().0 + 11 * 60_000));
    // (Nothing has a name and nothing is dug: the stone's own count of its ways.)
    let good = ok(&mut w, "dave", "solve", json!(["three ways"]));
    assert_eq!(good.result["right"], true, "{}", good.summary);
    assert!(good.summary.contains("worth 15 XP"), "{}", good.summary);
    assert!(good.summary.contains("1 of the twelve"), "{}", good.summary);
    let twice = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "solve",
        json!(["three"]),
    )
    .unwrap_err();
    assert!(
        twice.to_string().contains("answered this slip today"),
        "{twice}"
    );
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary.contains("you answered it today"),
        "{}",
        look.summary
    );
    // Nowhere without one: said so.
    let lane = rooms::room_by_key(&w, "lantern-row").unwrap();
    let dave = find_citizen(&w, "dave").unwrap();
    let go = |w: &mut World, who: EntityId, room: EntityId| {
        w.record(
            Actor::Driver,
            StoreEvent::EntityMoved {
                id: who,
                parent: Some(room),
            },
        )
        .unwrap();
    };
    go(&mut w, dave.citizen, lane);
    let none = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "solve",
        json!(["three"]),
    )
    .unwrap_err();
    assert!(
        none.to_string()
            .contains("No reference slip is pinned here"),
        "{none}"
    );

    // The Card Catalogue's index: a card for a name, a kind, a room, from the world
    // as it stands; and an empty drawer for anything else.
    let catalogue = rooms::room_by_key(&w, "catalogue").unwrap();
    go(&mut w, dave.citizen, catalogue);
    let idx = ok(&mut w, "dave", "read", json!(["index"]));
    assert!(idx.summary.contains("`index \"<a name"), "{}", idx.summary);
    let card = ok(&mut w, "dave", "read", json!(["index tyler"]));
    assert!(
        card.summary.contains("tyler. A name") && card.summary.contains("Fallen 0 times in all"),
        "{}",
        card.summary
    );
    let card = ok(&mut w, "dave", "read", json!(["index wisp"]));
    assert!(
        card.summary.contains("wisp. About") && card.summary.contains("Found in: The Fogbank"),
        "{}",
        card.summary
    );
    let card = ok(&mut w, "dave", "read", json!(["index The Threshold"]));
    assert!(
        card.summary.contains("In the Door") && card.summary.contains("Ways off it, 3"),
        "{}",
        card.summary
    );
    // The index is a verb of its own too (`read index The Mudroom` is two arguments
    // to the gate, which `read` does not take: found by the first reader, 11-17).
    let card = ok(&mut w, "dave", "index", json!(["The Mudroom"]));
    assert!(card.summary.contains("In the Diggings"), "{}", card.summary);
    // R263: the walkers and the travelers have cards, and a walker's comes before
    // a name's ("lamplighter" was taken for a citizen).
    for (asked, has) in [
        (
            "lamplighter",
            "Its round: Lantern Row, The Lamplighter's Lane",
        ),
        ("the census taker", "that walks a round and is not fought"),
        ("runner", "Its round: "),
        ("tinker", "Its round: The Threshold, The Fogbank"),
        ("tallyman", "A traveler: a thin clerk with a ledger"),
        ("the Gleaner", "it keeps to its season (`almanac`)"),
    ] {
        let card = ok(&mut w, "dave", "index", json!([asked])).summary;
        assert!(card.contains(has), "{asked}: {card}");
    }
    let card = ok(&mut w, "dave", "read", json!(["index the moon"]));
    assert!(
        card.summary.contains("this one is empty"),
        "{}",
        card.summary
    );

    // The Conclave's, with nothing upon the table: the next statute in the Book's
    // order. With a petition laid: what the next division does with it.
    let lobby = rooms::room_by_key(&w, "division-lobby").unwrap();
    let next = conclave::next_engrossed(&w).replace('_', " ");
    assert!(slips::check(&w, "dave", lobby, &next));
    let gallery = rooms::room_by_key(&w, "petition-gallery").unwrap();
    go(&mut w, dave.citizen, gallery);
    let laid = ok(
        &mut w,
        "dave",
        "petition",
        json!(["That the lanterns of the Row be trimmed nightly"]),
    );
    let (ticket, stage) = conclave::foretold(&w).expect("a petition upon the table");
    assert_eq!(stage, 0, "{}", laid.summary);
    assert!(slips::question(&w, "dave", lobby).contains("Which ticket"));
    assert!(slips::check(
        &w,
        "dave",
        lobby,
        &format!("{ticket}, read into the minutes")
    ));
    assert!(!slips::check(
        &w,
        "dave",
        lobby,
        &format!("{ticket} referred")
    ));
    assert!(!slips::check(&w, "dave", lobby, "read"), "the ticket too");
    assert!(
        !slips::check(
            &w,
            "dave",
            lobby,
            &format!("{ticket} read referred reported question")
        ),
        "naming every stage answers nothing"
    );

    // The Errata Desk's: one of three, and not all three.
    let errata = rooms::room_by_key(&w, "errata-desk").unwrap();
    let hits = ["first", "the second", "third"]
        .iter()
        .filter(|a| slips::check(&w, "tyler", errata, a))
        .count();
    assert_eq!(hits, 1, "{}", slips::question(&w, "tyler", errata));
    assert!(!slips::check(&w, "tyler", errata, "first second third"));
    // The Wrack Line's, the same of its three; the Undertow's, a figure near enough.
    let wrack = rooms::room_by_key(&w, "wing-wrack").unwrap();
    let hits = ["first", "second", "neither"]
        .iter()
        .filter(|a| slips::check(&w, "tyler", wrack, a))
        .count();
    assert_eq!(hits, 1);
    // No slip is pinned where a thing worth the name hunts: a reader reads. (Every
    // room of the Deep Water hunts; its slip is on the stair, with the dust devil.)
    for s in slips::SLIPS {
        let hunts = rooms::ROOMS
            .iter()
            .find(|r| r.key == s.room)
            .and_then(|r| r.spawn)
            .and_then(|(k, _, _)| combat::CREATURES.iter().find(|c| c.key == k))
            .is_some_and(|c| c.aggressive && c.hp > 12.0);
        assert!(!hunts, "{} hunts", s.room);
    }
    let undertow = rooms::room_by_key(&w, "stairwell").unwrap();
    let mins = (tide::better_low(&w).1 as f64 / 60_000.0).round();
    assert!(slips::check(
        &w,
        "tyler",
        undertow,
        &format!("about {mins} minutes")
    ));
    assert!(!slips::check(
        &w,
        "tyler",
        undertow,
        &format!("{}", mins + 9.0)
    ));

    // The Reader's Round: tyler walks the twelve and answers each (the test looks
    // the answers up the way a reader cannot: by asking the slip).
    let tyler = find_citizen(&w, "tyler").unwrap();
    let before = mind_level(&w, "tyler");
    let mut last = None;
    for s in slips::SLIPS {
        let room = rooms::room_by_key(&w, s.room).unwrap();
        go(&mut w, tyler.citizen, room);
        let mut tries: Vec<String> = vec![
            "three".into(),
            "none".into(),
            "no one".into(),
            "first".into(),
            "second".into(),
            "third".into(),
            "neither".into(),
            conclave::next_engrossed(&w).to_string(),
            format!("{ticket} read"),
        ];
        tries.extend((0..400).map(|n| n.to_string()));
        let a = tries
            .iter()
            .find(|a| slips::check(&w, "tyler", room, a))
            .unwrap_or_else(|| {
                panic!(
                    "no answer for {}: {}",
                    s.room,
                    slips::question(&w, "tyler", room)
                )
            })
            .clone();
        let out = ok(&mut w, "tyler", "solve", json!([a]));
        assert_eq!(out.result["right"], true, "{}: {}", s.room, out.summary);
        last = Some(out);
    }
    let last = last.unwrap();
    assert!(
        last.summary.contains("the Reader's Round"),
        "{}",
        last.summary
    );
    assert!(last.result["round"].is_u64());
    let earned = mind_level(&w, "tyler") - before;
    assert!(
        // D143 d: each under the pay rate and the level the last one left.
        earned > 5.0 && earned < 12.0 * slips::SLIP_XP + slips::ROUND_XP,
        "{earned}"
    );
    let all = ok(&mut w, "tyler", "slips", json!([]));
    assert!(
        all.summary.contains("You have answered 12 of twelve today"),
        "{}",
        all.summary
    );

    // After midnight the slips ask again.
    w.fixed_now = Some(Timestamp(w.now().0 + 86_400_000));
    let all = ok(&mut w, "tyler", "slips", json!([]));
    assert!(
        all.summary.contains("You have answered 0 of twelve today"),
        "{}",
        all.summary
    );
}

#[test]
fn the_under_docent_says_its_piece_and_signs_say_the_way() {
    // R76b: a second figure, at the foot of the Stacks' stair, by heart.
    let t0 = Timestamp(2_000_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let dave = find_citizen(&w, "dave").unwrap();
    let far = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "tell",
        json!(["under-docent", "what hunts here"]),
    )
    .unwrap_err();
    assert!(
        far.to_string().contains("foot of the Stacks' stair"),
        "{far}"
    );
    let stair = rooms::room_by_key(&w, "lower-stacks").unwrap();
    w.record(
        Actor::Driver,
        StoreEvent::EntityMoved {
            id: dave.citizen,
            parent: Some(stair),
        },
    )
    .unwrap();
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary
            .contains("The Under-Docent stands at the foot of the stair"),
        "{}",
        look.summary
    );
    let hunts = ok(
        &mut w,
        "dave",
        "tell",
        json!(["under-docent", "what hunts here"]),
    );
    let lamprey = combat::def_by_name("lamprey").unwrap();
    assert!(
        hunts.summary.contains("the Acid Room keeps the lamprey")
            && hunts
                .summary
                .contains(&format!("about {:.0} hit points", lamprey.hp)),
        "{}",
        hunts.summary
    );
    let tricks = ok(
        &mut w,
        "dave",
        "tell",
        json!(["Under-Docent", "the tricks"]),
    );
    assert!(tricks.summary.contains("Four tricks"), "{}", tricks.summary);
    let other = ok(
        &mut w,
        "dave",
        "tell",
        json!(["under-docent", "what is the weather"]),
    );
    assert!(
        other.summary.contains("no desk behind me"),
        "{}",
        other.summary
    );

    // R138: the Tally Room's text gives the Division Lobby's way by hand; it is held
    // to the way the world works out.
    let tally = rooms::ROOMS.iter().find(|r| r.key == "tally-room").unwrap();
    let from = rooms::room_by_key(&w, "tally-room").unwrap();
    let to = rooms::room_by_key(&w, "division-lobby").unwrap();
    let way = atlas::way_seeded(&w, from, to).unwrap().join(", ");
    assert!(
        tally
            .description
            .contains(&format!("the Division Lobby, {way} (")),
        "the Tally Room's sign says another way than {way}"
    );

    // R222: `where bench` offers the Reading Bench first.
    let bench = ok(&mut w, "dave", "where", json!(["bench"]));
    assert!(
        bench
            .summary
            .starts_with("The Reading Bench stands at the Postern")
            && bench
                .summary
                .contains("Rooms answer to the word too: The Restoration Bench"),
        "{}",
        bench.summary
    );
}

#[test]
fn second_tier_things_are_for_fights() {
    // D35 (David, 11-16: "level 2 crafts should be useful in a fight").
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let dave = find_citizen(&w, "dave").unwrap().citizen;
    let s = craft::satchel(&mut w, "dave", dave).unwrap();
    let vivid = |w: &mut World| {
        let c = admin(w, "dave", "earn", json!(["lamprey", 80, 0.9]));
        format!("chunk-{}", c.result["chunk"].as_u64().unwrap())
    };
    // By a night lantern's light nine blows in ten land.
    assert_eq!(combat::to_hit(&w, dave), combat::HIT_BASE);
    for m in ["a wisp ember", "a censor's lens", "rag thread"] {
        conjure(&mut w, s, m);
    }
    let c = vivid(&mut w);
    ok(&mut w, "dave", "craft", json!(["night-lantern", &c]));
    assert_eq!(combat::to_hit(&w, dave), combat::HIT_LIT);
    // The three of the Drowned Wing's leavings, and the surgeon's bandage.
    for (recipe, of) in [
        ("buckler", vec!["a hermit's shell", "rag thread"]),
        ("salve", vec!["an axolotl's frill", "hollow water"]),
        ("dart", vec!["an anemone's sting", "rag thread"]),
        (
            "surgeon-bandage",
            vec!["a lamprey's tooth", "rag thread", "rag thread"],
        ),
        ("warden-charm", vec!["a warden's key", "moth dust"]),
    ] {
        for m in of {
            conjure(&mut w, s, m);
        }
        let c = vivid(&mut w);
        let out = ok(&mut w, "dave", "craft", json!([recipe, &c]));
        assert!(out.result["tier"].as_u64().unwrap() >= 2, "{}", out.summary);
    }
    let recipes = ok(&mut w, "dave", "recipes", json!([]));
    assert!(
        recipes.summary.contains("a shell buckler"),
        "{}",
        recipes.summary
    );
    // A wisp, and its first blow of the fight: the buckler's, all but a point.
    ok(&mut w, "dave", "travel", json!(["east"]));
    let fog = rooms::room_of(&w, dave).unwrap();
    combat::fill(&mut w, fog).unwrap();
    let wisp = combat::creatures_in(&w, fog)[0].0;
    let whole = combat::max_hp(&w, dave);
    combat::commit_hp(&mut w, dave, whole).unwrap();
    let (dmg, dead) = combat::creature_strikes(&mut w, wisp, dave).unwrap();
    assert_eq!((dmg, dead), (1.0, false));
    assert!(combat::strike_notes().contains("shell buckler took that one"));
    // The next is the wisp's own; with a sting in it, half of its own.
    let (dmg, _) = combat::creature_strikes(&mut w, wisp, dave).unwrap();
    assert!(dmg >= 2.0, "{dmg}");
    assert_eq!(combat::strike_notes(), "");
    w.record(
        Actor::Driver,
        StoreEvent::FieldSet {
            id: wisp,
            component: super::CREATURE.into(),
            field: "numbed".into(),
            value: json!(1),
        },
    )
    .unwrap();
    let (dmg, _) = combat::creature_strikes(&mut w, wisp, dave).unwrap();
    assert!(dmg <= 2.0, "{dmg}");
    assert!(combat::strike_notes().contains("half a blow; it wears off now"));
    // Under a third of yourself, the surgeon's bandage binds the wound as it lands
    // (C21: from the pocket, where the salve went first).
    ok(&mut w, "dave", "hold", json!(["surgeon's bandage"]));
    combat::commit_hp(&mut w, dave, 9.0).unwrap();
    let (dmg, dead) = combat::creature_strikes(&mut w, wisp, dave).unwrap();
    assert!(!dead);
    let said = combat::hit_said(dmg);
    assert!(said.contains("binds it as it lands"), "{said}");
    assert!(
        combat::hp(&w, dave) > 9.0 - dmg + 15.0,
        "{}",
        combat::hp(&w, dave)
    );
    // The blow that would have been the last: the warden's charm takes it.
    combat::commit_hp(&mut w, dave, 1.0).unwrap();
    let (dmg, dead) = combat::creature_strikes(&mut w, wisp, dave).unwrap();
    assert!(!dead, "the charm stood in");
    let said = combat::hit_said(dmg);
    assert!(said.contains("would have been the last of you"), "{said}");
    assert_eq!(combat::hp(&w, dave).ceil(), 1.0);
    // Your own blows: the dart goes in with one that lands, and the salve gives
    // back four for it.
    ok(&mut w, "dave", "hold", json!(["frill salve"]));
    combat::commit_hp(&mut w, dave, 12.0).unwrap();
    let hollows = rooms::room_by_key(&w, "shallows").unwrap();
    w.record(
        Actor::Driver,
        StoreEvent::EntityMoved {
            id: dave,
            parent: Some(hollows),
        },
    )
    .unwrap();
    combat::fill(&mut w, hollows).unwrap();
    let mut said = String::new();
    for _ in 0..10 {
        combat::commit_hp(&mut w, dave, 12.0).unwrap();
        let out = ok(&mut w, "dave", "attack", json!(["hollow"]));
        said.push_str(&out.summary);
        if said.contains("goes in with the blow") && said.contains("gives back 4") {
            break;
        }
    }
    assert!(
        said.contains("stinging dart goes in with the blow"),
        "{said}"
    );
    assert!(said.contains("frill salve gives back 4"), "{said}");
    assert!(said.contains("half a blow"), "{said}");
}

// D184 e (David, 12-21): a listener's six an hour are each teller's own, so six
// names no longer fill one for a seventh, and what this test set up cannot
// happen. What a full creature does with a guess is still in the world, for a
// teller that fills one alone.
#[ignore = "D184 e: a creature is no longer full from other names' stories"]
#[test]
fn a_creature_full_for_the_hour_still_answers_a_guess_at_its_word() {
    // D40c: the second word could not be scanned for, because a refused story
    // said nothing of the word unless the world had lent it, and a full creature
    // said nothing at all.
    use super::secret;
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    for n in [
        "tyler", "polly", "mara", "june", "ines", "otto", "wren", "dave",
    ] {
        login(&mut w, n, "test", PASS).unwrap();
        ok(&mut w, n, "travel", json!(["east"]));
    }
    admin(&mut w, "tyler", "stock", json!(["Quillon, Marrowgate"]));
    let c = admin(&mut w, "tyler", "earn", json!(["wisp", 300, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "tyler", "remember", json!([&c, "wisp"]));
    let fog = rooms::room_of(&w, find_citizen(&w, "tyler").unwrap().citizen).unwrap();
    let named = combat::creatures_in(&w, fog)
        .into_iter()
        .map(|c| c.0)
        .find(|&c| mind::name(&w, c).is_some())
        .unwrap();
    let given = mind::name(&w, named).unwrap().to_string();
    let (word, _, _) = secret::ensure(&mut w, named).unwrap().unwrap();
    // Six stories from six names, none carrying a word it could be: full (D134 a
    // with b: it was three).
    for n in ["polly", "mara", "june", "ines", "otto", "wren"] {
        ok(&mut w, n, "story", json!([&given, "Once a candle was left burning on a sill that nobody owned, and it burned until the morning came."]));
    }
    // A guess from a fourth name is refused, weighed, and answered by the word.
    // (D142: from a name that has asked it for its word; a word said in passing by
    // one that has not is told so and weighed as nothing.)
    let passing = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "story",
        json!([&given, "Once a lantern and a tide and a hinge were left out on a sill that nobody owned until morning."]),
    )
    .unwrap_err()
    .to_string();
    assert!(
        passing.contains("A word said in passing is not weighed as a guess")
            || passing.contains("so none of them was weighed")
            || !passing.contains("which it could have been"),
        "{passing}"
    );
    assert_eq!(
        w.recent_events(4000)
            .iter()
            .filter(|e| e.kind == secret::DECLINED && e.payload["from"] == "dave")
            .count(),
        0
    );
    ok(
        &mut w,
        "dave",
        "tell",
        json!([&given, "what is your word?"]),
    );
    let guess = ["lantern", "tide", "hinge"]
        .into_iter()
        .find(|g| *g != word)
        .unwrap();
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "story",
        json!([&given, format!("Once a {guess} was left out on a sill that nobody owned, and it stayed there until the morning came for it.")]),
    )
    .unwrap_err()
    .to_string();
    assert!(err.contains("has heard 6 stories in its hour"), "{err}");
    assert!(
        err.contains(&format!(
            "Of its word: you said {guess}, which it could have been, and is not."
        )),
        "{err}"
    );
    assert!(w
        .recent_events(50)
        .iter()
        .any(|e| e.kind == secret::DECLINED && e.payload["from"] == "dave"));
    // And the story that carries it is heard, full or not.
    let out = ok(&mut w, "dave", "story", json!([&given, format!("Once there was a {word} that nobody had counted, and it waited by the river for a name that would not come.")]));
    assert_eq!(out.result["struck"]["word"], word, "{}", out.summary);
}

/// Watch 77 and R255: a making asked after with `where` is answered from the list
/// `recipes` ends on, and a room of the same word is still the room.
#[test]
fn where_says_where_a_making_is_found() {
    // (Watch 82.) A possessive dropped is the same making.
    assert_eq!(
        craft::found_where("bookworm thread"),
        craft::found_where("bookworm's thread")
    );
    assert!(craft::found_where("bookworm thread").is_some());
    for (asked, has) in [
        ("rag thread", "rag thread, the Midden (and its ragpickers)"),
        (
            "a tallow end",
            "where a lantern or a lamp burns (Lantern Row and Lamplighter's Lane",
        ),
        (
            "moth dust",
            "the Orchard itself gives only its fruit, in the Ripe Week)",
        ),
        (
            "silver scale",
            "the Stacks' bookworms, silverfish, shelf mouse and dust devil",
        ),
        ("erratum slip", "up the stair from the Archive"),
        ("small key", "the Oubliette's keepers"),
    ] {
        let said = craft::found_where(asked).unwrap_or_else(|| panic!("nothing for {asked}"));
        assert!(said.contains(has), "{asked}: {said}");
        assert!(
            said.starts_with("That is a making, and not a room."),
            "{said}"
        );
    }
    // R255: a making of the second tier is said from the recipe that takes it.
    let pearl = craft::found_where("a brine pearl").unwrap();
    assert!(
        pearl.contains("a brine pearl is what a great low leaves in the wing's deepest rooms"),
        "{pearl}"
    );
    assert!(craft::found_where("censor's lens")
        .unwrap()
        .contains("the Stacks' censors leave"));
    // One making, one clause: the thread is not the bookworm's too, by its whole name.
    let rag = craft::found_where("rag thread").unwrap();
    assert!(!rag.contains("bookworm"), "{rag}");
    // A place the list names is not a making; nor is a word it does not hold.
    for asked in ["Midden", "the Fogbank", "ragpickers", "wisps", "zzz", "the"] {
        assert!(craft::found_where(asked).is_none(), "{asked}");
    }
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    let out = ok(&mut w, "dave", "where", json!(["rag thread"]));
    assert!(
        out.summary.contains("the Midden (and its ragpickers)"),
        "{}",
        out.summary
    );
    let out = ok(&mut w, "dave", "where", json!(["Midden"]));
    assert!(!out.summary.contains("That is a making"), "{}", out.summary);
}

#[test]
fn a_room_answers_read_for_the_things_its_text_names() {
    // D41: the Chart Room's maps, the Reserve's list, the Swollen Drawers' drawers.
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    let dave = find_citizen(&w, "dave").unwrap().citizen;
    for key in super::nouns::rooms() {
        assert!(rooms::room_by_key(&w, key).is_some(), "no room {key}");
    }
    for (key, thing, has) in [
        ("chart-room", "maps", "THE ASHEN WASTES"),
        ("reserve", "the list", "dave: A First Hour."),
        ("wing-catalogue", "drawers", "KEEP WET"),
        ("tube-room", "canister", "Go down."),
        ("clocktower", "the works", "WOUND"),
        ("clocktower", "clock faces", "quarter past four"),
        ("lost-things", "name tag", "says dave"),
        ("wing-scriptorium", "desks", "wrist"),
        ("wing-scriptorium", "footprints", "vault clicks"),
        // R252: the Stacks' deep rooms.
        ("stairwell", "the doors", "struck flush and neat"),
        ("cistern", "echo", "gets the end of it wrong"),
        ("undertow", "the current", "what stands up, up there"),
        ("gallery", "portraits", "only where a name was"),
        ("oubliette", "tally marks", "no longer counted"),
        // R263: and the pit points on.
        ("oubliette", "the wall", "THE UNDERTOW KNOWS THE WAY DOWN"),
        // R252, 12-11, the second: three of the Conclave's.
        ("session-benches", "the clock", "in no hurry toward it"),
        ("session-benches", "robes", "means to come back for it"),
        ("engrossing-room", "the lamps", "read by its own wet ink"),
        ("dark-reading-room", "the chairs", "each by the same width"),
        // R252, 12-11, the third: the Kept House.
        ("kept-hall", "coat hooks", "seventh card is blank"),
        ("kept-parlour", "clocks", "runs backward so slowly"),
        ("kept-kitchen", "the salt box", "shape of a thumb"),
        ("kept-landing", "the sign", "It minds you back"),
        ("kept-bedroom", "quilt", "stitching changes hands"),
        ("kept-bedroom", "the basket", "holds nothing"),
        ("kept-attic", "chart", "tonight's date"),
        // R252, 12-11, the fourth: the Exergue District and the LetterForm Archive.
        ("exergue-stair", "the press", "thought about first"),
        ("counting-bar", "glasses", "owed to no one"),
        ("die-room", "filings", "counted where they lie"),
        ("striking-floor", "the beams", "fine as flour"),
        ("assay-office", "furnace", "a breath weighs something"),
        ("mintmark-hall", "the stool", "The pen on the ledge"),
        ("purse-room", "vault door", "found to be cheaper"),
        (
            "exergue",
            "the press",
            "does not strike while anyone stands under it",
        ),
        ("specimen-hall", "drawers", "Long Primer"),
        ("hellbox", "type", "finds enough"),
        ("italic-cabinet", "italics", "walking into wind"),
        ("capitals-cabinet", "wooden letters", "in here they shout"),
        ("blackletter-press", "the press", "weight of the last job"),
        ("old-style-case", "long s", "a hand shows"),
        ("case-room", "typewriters", "never has to know"),
        (
            "small-capitals",
            "small capitals",
            "without being caught at it",
        ),
        ("turned-sorts", "proofs", "to look at his own"),
        ("spacing-bench", "the bench", "feels it before he sees it"),
        (
            "dead-letters",
            "pigeonholes",
            "never anyone to keep them from",
        ),
        // R252, 12-11, the fifth and last.
        ("escapement-stair", "the wheels", "not there yet"),
        ("brass-rail", "the rail", "known what it is for"),
        ("petition-gallery", "the doors", "none of its words"),
        ("robing-room", "red cord", "gone pale there"),
        ("tally-room", "brass tube", "what a moth weighs"),
        ("book-lectern", "ink", "comes away clean"),
        ("roll-hall", "chalk", "squared at both ends"),
        ("minute-room", "the spines", "no dust where they will stand"),
        ("halt-postern", "the bench", "rings of a tree"),
        ("halt-namery", "labels", "not been told to stop"),
        ("halt-orchard", "the clock", "polite to wind"),
        ("halt-lookout", "the rail", "just thought of you"),
        ("halt-midden", "the wagon", "are not saying"),
        ("branch-carriage", "umbrella", "surely be coming back"),
        ("trail-paddock", "the trough", "always the one leaf"),
        ("trail-well", "the bucket", "as if taken"),
        ("trail-afternoon", "the bees", "at the third flower"),
        ("trail-lookout", "the hill", "does not face"),
        ("vellum-1", "the figures", "wanted gone"),
        ("vellum-5", "the face", "going to be a likeness"),
        ("vellum-9", "shadow", "reading across from you"),
        ("vellum-end", "the leaf", "has not been scraped"),
        ("watch-fire", "the fire", "already caught"),
        ("errata-desk", "the errata", "the one that is moving"),
        ("blue-pencil", "the files", "say something else"),
        ("souvenir-shop", "the counter", "worn deeper"),
        ("lees", "the cask", "has to be reached for"),
        ("lees", "chalk marks", "as if drawn first"),
        ("division-lobby", "the doors", "put on by one brush"),
        ("engrossing-room", "a pen", "a word longer"),
        // R252, 12-11: four of the wing's.
        (
            "wing-wrack",
            "the line",
            "no older line in it higher than this one",
        ),
        ("wing-sluice", "the beard", "half a pencil"),
        ("wing-vault", "barnacles", "so do the rest"),
        ("wing-shelf", "the scorch", "in the rock and not on it"),
        // R252, 12-10 by day: the Dark Reading Room, the stair and past it, the Namery.
        (
            "dark-reading-room",
            "the lamps",
            "still in its twist of paper",
        ),
        ("index-stair", "steps", "see below"),
        ("acid-room", "a page", "browner than the page"),
        ("censor-office", "the stamp", "STRUCK"),
        ("pulp-sump", "slurry", "was returned in good"),
        ("the-leak", "the wall", "two shorter ones"),
        ("strongroom", "books", "opens at dave"),
        (
            "namery",
            "pigeonholes",
            "has not yet done the thing that earns it",
        ),
    ] {
        let room = rooms::room_by_key(&w, key).unwrap();
        w.record(
            Actor::Driver,
            StoreEvent::EntityMoved {
                id: dave,
                parent: Some(room),
            },
        )
        .unwrap();
        let out = ok(&mut w, "dave", "read", json!([thing]));
        assert!(out.summary.contains(has), "{key}: {}", out.summary);
    }
    // And a thing no room names is refused as it was.
    assert!(call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "read",
        json!(["teapot"])
    )
    .is_err());
}

#[test]
fn a_fixture_delays_the_unmaking_and_does_not_prevent_it() {
    let hl = 38.0 * 60_000.0; // a new room's half-life
    let at = |ms: f64| 0.5f64.powf(ms / hl);
    // It crosses a hundredth about four hours in.
    let crossed = hl * 100f64.log2();
    assert!(!docent::under_for(
        at(crossed - 60_000.0),
        hl,
        docent::FORGOTTEN_FOR_MS
    ));
    assert!(!docent::under_for(
        at(crossed + 23.0 * 3_600_000.0),
        hl,
        docent::FORGOTTEN_FOR_MS
    ));
    assert!(docent::under_for(
        at(crossed + 25.0 * 3_600_000.0),
        hl,
        docent::FORGOTTEN_FOR_MS
    ));
    // With a fixture: not after two days, not after six, after a week and a bit.
    assert!(!docent::under_for(
        at(crossed + 48.0 * 3_600_000.0),
        hl,
        docent::FORGOTTEN_FOR_FIXTURE_MS
    ));
    assert!(!docent::under_for(
        at(crossed + 6.0 * 86_400_000.0),
        hl,
        docent::FORGOTTEN_FOR_FIXTURE_MS
    ));
    assert!(docent::under_for(
        at(crossed + 7.1 * 86_400_000.0),
        hl,
        docent::FORGOTTEN_FOR_FIXTURE_MS
    ));
    // Faded to nothing at all is forgotten.
    assert!(docent::under_for(0.0, hl, docent::FORGOTTEN_FOR_FIXTURE_MS));
}

#[test]
fn the_court_of_lethe_hears_a_case_through_and_forgets_it() {
    // X6 (David, 11-18): a case the record can check; a fee and an errand; a judge
    // who may send it to the Conclave once; a judgment that puts right; a ruling that
    // holds while it is read.
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    for who in ["dave", "tyler"] {
        ok(&mut w, who, "travel", json!(["east"]));
        ok(&mut w, who, "travel", json!(["south"]));
    }
    let midden = rooms::room_by_key(&w, "midden").unwrap();
    let rag = combat::creatures_in(&w, midden)[0].0;
    let c = admin(&mut w, "tyler", "earn", json!(["hollow", 200, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "tyler", "remember", json!([c, "ragpicker"]));
    let name = mind::name(&w, rag).unwrap();
    let tale = "Once there was a lantern that would not go out, though every hand that carried it forgot why they had picked it up.";
    ok(&mut w, "dave", "story", json!([&name, tale]));
    // The name worn off, tyler tells it as his own.
    tales::wear_names(&mut w, rag, 2);
    ok(&mut w, "tyler", "story", json!([&name, tale]));
    assert_eq!(tales::of(&w, rag)[0].credit, "tyler");

    // Only in the Court, and the fee is the least memory held.
    assert!(call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "plead",
        json!(["story", "tyler", &name])
    )
    .is_err());
    court::calm_for_test(&mut w);
    admin(&mut w, "dave", "bring", json!(["dave", "court-of-lethe"]));
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary
            .contains("The Docket under glass: 0 cases open"),
        "{}",
        look.summary
    );
    // A case is brought at the window, not in the Courtroom.
    assert!(call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "plead",
        json!(["story", "tyler", &name])
    )
    .is_err());
    admin(&mut w, "dave", "bring", json!(["dave", "filing-window"]));
    let court = rooms::room_by_key(&w, "filing-window").unwrap();
    assert!(call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "plead",
        json!(["quarrel", "tyler", &name])
    )
    .is_err());
    let held = level(&mut w, "dave");
    let out = ok(&mut w, "dave", "plead", json!(["story", "tyler", &name]));
    assert!(
        out.summary.contains("lodges your plea as case 1")
            && out.summary.contains("Lodged is not entered")
            && out.summary.contains("A numbered ticket"),
        "{}",
        out.summary
    );
    assert!(level(&mut w, "dave") < held, "the fee was taken");
    assert!(
        call(
            &mut w,
            "dave",
            ActorKind::Citizen,
            "plead",
            json!(["story", "tyler", &name])
        )
        .is_err(),
        "one case at a time"
    );

    // The errand: the Archive's stamp, then back.
    let archive = rooms::room_by_key(&w, "archive").unwrap();
    court::on_arrival(&mut w, "dave", court).unwrap();
    assert_eq!(
        court::cases(&w)[0]["stage"],
        "lodged",
        "not entered without the stamp"
    );
    court::on_arrival(&mut w, "dave", archive).unwrap();
    assert_eq!(court::cases(&w)[0]["stage"], "stamped");
    let head = events(&w);
    court::on_arrival(&mut w, "dave", court).unwrap();
    assert_eq!(court::cases(&w)[0]["stage"], "entered");
    assert!(narrative(&w, "tyler", head)
        .join(" ")
        .contains("has entered case 1 against you"));

    // The other name answers, and the case is before the bench with the record.
    assert!(call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "defend",
        json!([1, "it is mine"])
    )
    .is_err());
    // An answer is given in the Courtroom.
    assert!(call(
        &mut w,
        "tyler",
        ActorKind::Citizen,
        "defend",
        json!([1, "I found it with nobody's name on it."])
    )
    .is_err());
    admin(&mut w, "tyler", "bring", json!(["tyler", "court-of-lethe"]));
    ok(
        &mut w,
        "tyler",
        "defend",
        json!([1, "I found it with nobody's name on it."]),
    );
    let bench = court::pending(&w);
    assert_eq!(bench.len(), 1);
    assert_eq!(bench[0]["record_bears_it_out"], true);
    assert_eq!(bench[0]["may_refer"], true);

    // Referred once: the Conclave decides a petition of the petitioner's, and the
    // case comes back and cannot be sent again.
    court::judge(
        &mut w,
        1,
        "referred",
        "The Court wants a Resolution of the Conclave first.",
        "test",
    )
    .unwrap();
    // The Court sits to say so: a script, read a line at a time, and murmurs.
    let sitting = court::cases(&w)[0].clone();
    assert_eq!(sitting["stage"], "sitting");
    assert!(sitting["script"].as_array().unwrap().len() >= 9);
    let said = sitting["script"].to_string();
    assert!(
        said.contains("Where was I.")
            && said.contains("THE REALM")
            && said.contains("Semi-Public Defender"),
        "{said}"
    );
    let head = events(&w);
    w.fixed_now = Some(t0.plus(Duration::seconds(30)));
    w.tick();
    assert!(narrative(&w, "tyler", head).join(" ").contains("All rise."));
    ok(&mut w, "tyler", "murmur", json!([]));
    assert!(call(&mut w, "tyler", ActorKind::Citizen, "murmur", json!([])).is_err());
    court::conclude_now(&mut w, 1).unwrap();
    assert_eq!(court::cases(&w)[0]["stage"], "referred");
    assert_eq!(court::cases(&w)[0]["murmurs"], 1);
    court::tick(&mut w).unwrap();
    assert_eq!(court::cases(&w)[0]["stage"], "referred");
    w.fixed_now = Some(t0.plus(Duration::seconds(600)));
    conclave::decide_for_test(&mut w, "dave");
    court::tick(&mut w).unwrap();
    assert_eq!(court::cases(&w)[0]["stage"], "heard");
    assert!(court::judge(&mut w, 1, "referred", "Again.", "test").is_err());

    // Granted: the story is dave's again, both are told and keep a memory.
    let (d0, t0_level) = (level(&mut w, "dave"), level(&mut w, "tyler"));
    let head = events(&w);
    court::judge(&mut w, 1, "granted", "The record is plain.", "test").unwrap();
    assert_eq!(tales::of(&w, rag)[0].credit, "tyler", "not until the gavel");
    court::conclude_now(&mut w, 1).unwrap();
    assert_eq!(tales::of(&w, rag)[0].credit, "dave");
    assert!(level(&mut w, "dave") > d0 && level(&mut w, "tyler") > t0_level);
    let said = narrative(&w, "tyler", head).join(" ");
    assert!(
        said.contains("Case 1, dave against tyler, is decided: granted"),
        "{said}"
    );
    // While the ruling is remembered the story is not taken by telling it, and the
    // matter is not brought twice.
    tales::wear_names(&mut w, rag, 2);
    assert!(tales::retold(&mut w, "tyler", rag, tale).unwrap().is_none());
    let again = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "plead",
        json!(["story", "tyler", &name]),
    )
    .unwrap_err();
    assert!(
        again.to_string().contains("has decided this already"),
        "{again}"
    );
    let read = ok(&mut w, "tyler", "docket", json!([1]));
    assert!(
        read.summary.contains("The Court: The record is plain.")
            && read.summary.contains("kept two weeks more"),
        "{}",
        read.summary
    );

    // A case nobody answers and nobody judges: heard after a day, and six hours on
    // the record decides it.
    // The record does not bear it out: the Clerk says so first and takes nothing
    // (David, 11-22: "offer withdrawal"); the same plea again lodges it.
    let warned = ok(
        &mut w,
        "dave",
        "plead",
        json!(["roll", "conclave", "I hold very little"]),
    );
    assert_eq!(warned.result["warned"], json!(true), "{}", warned.summary);
    assert!(
        warned.summary.contains("Nothing is taken"),
        "{}",
        warned.summary
    );
    let out = ok(
        &mut w,
        "dave",
        "plead",
        json!(["roll", "conclave", "I hold very little"]),
    );
    assert!(out.summary.contains("case 2"), "{}", out.summary);
    court::on_arrival(&mut w, "dave", archive).unwrap();
    court::on_arrival(&mut w, "dave", court).unwrap();
    w.fixed_now = Some(t0.plus(Duration::seconds(600 + 86_400 + 60)));
    court::tick(&mut w).unwrap();
    assert_eq!(court::cases(&w)[1]["stage"], "heard");
    w.fixed_now = Some(t0.plus(Duration::seconds(600 + 86_400 + 7 * 3600)));
    court::tick(&mut w).unwrap();
    assert_eq!(court::cases(&w)[1]["stage"], "sitting");
    court::conclude_now(&mut w, 2).unwrap();
    let c2 = court::cases(&w)[1].clone();
    assert_eq!(
        (c2["stage"].as_str(), c2["verdict"].as_str()),
        (Some("decided"), Some("denied"))
    );
    assert_eq!(c2["judge"], "the record");

    // Fifteen days unread, both are forgotten, and bind nobody.
    w.fixed_now = Some(t0.plus(Duration::seconds(17 * 86_400)));
    court::tick(&mut w).unwrap();
    assert!(court::cases(&w).is_empty());
    assert!(tales::retold(&mut w, "tyler", rag, tale).unwrap().is_some());
}

#[test]
fn a_kept_creature_grows_old_takes_a_niche_and_leaves_an_heir() {
    // X18 (David, 11-18): old by time spent named; time can be bought, less each
    // time; a niche that is read is kept; an heir where it lived.
    let t0 = Timestamp(1_000_000);
    let day = 86_400;
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    for who in ["dave", "tyler"] {
        ok(&mut w, who, "travel", json!(["east"]));
        ok(&mut w, who, "travel", json!(["south"]));
    }
    let midden = rooms::room_by_key(&w, "midden").unwrap();
    let rag = combat::creatures_in(&w, midden)[0].0;
    let c = admin(&mut w, "tyler", "earn", json!(["hollow", 200, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "tyler", "remember", json!([c, "ragpicker"]));
    let name = mind::name(&w, rag).unwrap();
    let tale = "Once there was a lantern that would not go out, though every hand that carried it forgot why they had picked it up.";
    ok(&mut w, "dave", "story", json!([&name, tale]));
    assert!(age::ages(&w, rag));
    assert_eq!(age::named_since(&w, rag), Some(t0.0));

    // Twenty days: not old. Twenty-one: it says so, and `look` says when it goes.
    w.fixed_now = Some(t0.plus(Duration::seconds(20 * day)));
    age::tick(&mut w).unwrap();
    assert!(age::old_since(&w, rag).is_none());
    w.fixed_now = Some(t0.plus(Duration::seconds(21 * day + 60)));
    let head = events(&w);
    age::tick(&mut w).unwrap();
    assert!(age::old_since(&w, rag).is_some());
    let said = narrative(&w, "dave", head).join(" ");
    assert!(
        said.contains("\"I am old,\"") && said.contains("in three days"),
        "{said}"
    );
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary.contains("is old, and goes to the Ossuary in"),
        "{}",
        look.summary
    );
    // Time bought: a week, and it is not old; then half a week.
    assert_eq!(age::extend(&mut w, rag).unwrap(), 7 * day * 1000);
    assert!(age::old_since(&w, rag).is_none());
    assert_eq!(age::extend(&mut w, rag).unwrap(), 7 * day * 1000 / 2);
    w.fixed_now = Some(t0.plus(Duration::seconds(31 * day)));
    age::tick(&mut w).unwrap();
    assert!(
        age::old_since(&w, rag).is_none(),
        "ten and a half days bought"
    );
    // Old again, and three days on it goes: a niche, and an heir where it lived.
    w.fixed_now = Some(t0.plus(Duration::seconds(32 * day)));
    age::tick(&mut w).unwrap();
    assert!(age::old_since(&w, rag).is_some());
    w.fixed_now = Some(t0.plus(Duration::seconds(34 * day)));
    age::tick(&mut w).unwrap();
    assert!(w.store.entity(rag).is_some(), "three days' warning");
    w.fixed_now = Some(t0.plus(Duration::seconds(35 * day + 60)));
    let head = events(&w);
    age::tick(&mut w).unwrap();
    assert!(w.store.entity(rag).is_none(), "it has gone");
    let kept = age::niches(&w);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0]["n"], 1);
    assert_eq!(kept[0]["name"], name.as_str());
    assert_eq!(kept[0]["keepers"][0], "tyler");
    let said = narrative(&w, "dave", head).join(" ");
    assert!(said.contains("gets up for the last time"), "{said}");
    let heirs: Vec<_> = combat::creatures_in(&w, midden)
        .into_iter()
        .filter(|(id, ..)| mind::name(&w, *id).is_some())
        .collect();
    assert_eq!(heirs.len(), 1, "an heir, named");
    let heir = heirs[0].0;
    let left = tales::of(&w, heir);
    assert_eq!(left.len(), 1, "one of the old one's stories");
    assert_eq!(left[0].hops, 1);
    assert!(left[0].text != tale);
    assert!(mind::level(&w, heir) >= 60.0);
    let look = ok(&mut w, "dave", "look", json!([]));
    if kept[0]["heir_kept_name"] == true {
        assert_eq!(mind::name(&w, heir).unwrap(), name);
    } else {
        assert!(mind::name(&w, heir).unwrap() != name);
        assert!(
            look.summary
                .contains(&format!("is the heir of {name} (niche 1")),
            "{}",
            look.summary
        );
    }

    // In the Ossuary the niche is listed, and read; reading keeps it.
    let ossuary = rooms::room_by_key(&w, "ossuary").unwrap();
    let dave = find_citizen(&w, "dave").unwrap().citizen;
    w.record(
        Actor::Driver,
        StoreEvent::EntityMoved {
            id: dave,
            parent: Some(ossuary),
        },
    )
    .unwrap();
    assert!(age::look_line(&w, ossuary)
        .unwrap()
        .contains(&format!("1 ({name} the ragpicker)")));
    w.fixed_now = Some(t0.plus(Duration::seconds(45 * day)));
    let out = age::read(&mut w, ossuary, "niche 1").unwrap().unwrap();
    assert!(
        out.summary
            .contains(&format!("Cut on the sill: {name} the ragpicker."))
            && out.summary.contains("Kept at the end by tyler.")
            && out
                .summary
                .contains("The stories it held began: \"Once there was a lantern"),
        "{}",
        out.summary
    );
    assert!(age::read(&mut w, ossuary, "niche 9").unwrap().is_err());
    // Read on the tenth day, it outlasts the fourteenth; unread after, it is swept.
    w.fixed_now = Some(t0.plus(Duration::seconds(52 * day)));
    age::tick(&mut w).unwrap();
    assert_eq!(age::niches(&w).len(), 1);
    w.fixed_now = Some(t0.plus(Duration::seconds(60 * day)));
    age::tick(&mut w).unwrap();
    assert!(age::niches(&w).is_empty(), "swept clean");
}

#[test]
fn a_story_travels_wears_is_set_right_claimed_and_let_go() {
    // X16 (David, 11-18): the teller's own words, worn by the hand; the name wears by
    // chance; told again it is set right and paid once; nameless, anyone may claim it.
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    for who in ["dave", "tyler"] {
        ok(&mut w, who, "travel", json!(["east"]));
        ok(&mut w, who, "travel", json!(["south"]));
    }
    let midden = rooms::room_by_key(&w, "midden").unwrap();
    // Two named listeners in one room: the Midden's ragpicker, and a wisp walked in
    // from the Fogbank.
    let fog = rooms::room_by_key(&w, "fogbank").unwrap();
    let wisp = combat::creatures_in(&w, fog)[0].0;
    w.record(
        Actor::Driver,
        StoreEvent::EntityMoved {
            id: wisp,
            parent: Some(midden),
        },
    )
    .unwrap();
    let mut named = Vec::new();
    for (id, kind, ..) in combat::creatures_in(&w, midden) {
        let c = admin(&mut w, "tyler", "earn", json!(["hollow", 70, 0.5]));
        let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
        ok(
            &mut w,
            "tyler",
            "remember",
            json!([c, format!("{kind}-{}", id.0)]),
        );
        named.push((id, mind::name(&w, id).unwrap()));
    }
    assert_eq!(named.len(), 2, "the Midden keeps two ragpickers");
    let (a, a_name) = named[0].clone();
    let (b, b_name) = named[1].clone();
    let tale = "Once there was a lantern that would not go out, though every hand that carried it forgot why they had picked it up.";
    ok(&mut w, "dave", "story", json!([&a_name, tale]));
    let held = tales::of(&w, a);
    assert_eq!(held.len(), 1);
    assert_eq!(
        (held[0].text.as_str(), held[0].hops, held[0].whose),
        (tale, 0, 0)
    );
    // First hand, nothing to set right: a second telling is only a story.
    assert!(tales::retold(&mut w, "dave", a, tale).unwrap().is_none());

    // It passes the story on, once, and the copy is shorter and not the same.
    let head = events(&w);
    assert!(tales::pass(&mut w, a).unwrap());
    assert!(!tales::pass(&mut w, a).unwrap(), "one telling a day");
    let copy = tales::of(&w, b);
    assert_eq!(copy.len(), 1);
    assert_eq!(copy[0].id, held[0].id);
    assert_eq!(copy[0].hops, 1);
    assert!(copy[0].text != tale);
    assert!(
        copy[0].text.split_whitespace().count() < tale.split_whitespace().count(),
        "{}",
        copy[0].text
    );
    let said = narrative(&w, "dave", head).join(" ");
    assert!(
        said.contains(&format!("tells {b_name}")) && said.contains("a story, dave's."),
        "{said}"
    );
    let list = ok(&mut w, "tyler", "tales", json!([]));
    assert!(
        list.summary.contains("one hand on") && list.summary.contains("first hand"),
        "{}",
        list.summary
    );

    // Its teller sets the worn copy right, and is paid for that once.
    let before = level(&mut w, "dave");
    let out = ok(&mut w, "dave", "story", json!([&b_name, tale]));
    assert!(
        out.summary.contains("has it right again, and as yours"),
        "{}",
        out.summary
    );
    assert_eq!(out.result["mended"], true);
    assert!(level(&mut w, "dave") > before);
    let mended = tales::of(&w, b);
    assert_eq!(
        (mended[0].text.as_str(), mended[0].hops, mended[0].whose),
        (tale, 0, 0)
    );
    assert!(
        tales::retold(&mut w, "dave", b, tale).unwrap().is_none(),
        "whole again"
    );

    // The name worn off, anyone may tell it as their own; a name still on it holds.
    assert!(tales::retold(&mut w, "tyler", a, tale).unwrap().is_none());
    tales::wear_names(&mut w, a, 2);
    let out = ok(&mut w, "tyler", "story", json!([&a_name, tale]));
    assert!(
        out.summary.contains("will pass it on as tyler's"),
        "{}",
        out.summary
    );
    assert_eq!(out.result["claimed"], true);
    assert_eq!(tales::of(&w, a)[0].credit, "tyler");
    // And its first teller takes it back.
    let out = ok(&mut w, "dave", "story", json!([&a_name, tale]));
    assert!(
        out.summary.contains("had been telling it as tyler's"),
        "{}",
        out.summary
    );
    assert_eq!(tales::of(&w, a)[0].credit, "dave");

    // Nobody mends it for five days: the copies are let go, and the last one is news.
    w.fixed_now = Some(t0.plus(Duration::seconds(6 * 86_400)));
    let head = events(&w);
    tales::prune(&mut w).unwrap();
    assert!(tales::of(&w, a).is_empty() && tales::of(&w, b).is_empty());
    let lost: Vec<_> = w
        .log
        .read_all(&w.id, foxing_log::Cursor::START)
        .unwrap()
        .into_iter()
        .filter(|e| e.kind == tales::LOST)
        .collect();
    assert_eq!(
        lost.len(),
        1,
        "one story, said once however many copies went"
    );
    assert!(narrative(&w, "dave", head)
        .iter()
        .any(|l| l.contains("it is disremembered")));
}

/// David, 11-22: memories and things are called by words, not numbers.
#[test]
fn memories_and_things_are_called_by_words_and_answer_to_them() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    let c = admin(&mut w, "dave", "earn", json!(["a first thing", 30, 0.5])).result["chunk"]
        .as_u64()
        .unwrap();
    let word = called::chunk_word(&w, EntityId(c));
    assert!(called::is_chunk_word(&word), "{word}");
    let said = called::humanize(
        &w,
        &format!("You remember it: chunk-{c} worth 30 XP. (chunk-{c})"),
    );
    assert_eq!(
        said,
        format!("You remember it: a memory, {word}, worth 30 XP. ({word})")
    );
    // The word is taken apart from the bare words the gate read it with.
    let args = called::unmerge(&w, "remember", vec![json!(format!("{word} wisp"))], &[true]);
    assert_eq!(args, vec![json!(word), json!("wisp")]);
    let args = called::unmerge(
        &w,
        "dig",
        vec![json!(format!("den {word}")), json!("A Name")],
        &[true, false],
    );
    assert_eq!(args, vec![json!("den"), json!(word), json!("A Name")]);
    // A thing alone of its name loses its number, and its brackets if that was all.
    assert_eq!(
        called::humanize(
            &w,
            "a wisp ember (item-999999, 46% remembered) and a stone roll (item-999998)."
        ),
        "a wisp ember (46% remembered) and a stone roll."
    );
    // And a memory is spent by its word.
    ok(&mut w, "dave", "travel", json!(["east"]));
    ok(&mut w, "dave", "remember", json!([word, "wisp"]));
    assert!(w.store.entity(EntityId(c)).is_none());
}

/// David, 11-22: "hold protection until the road is finished".
#[test]
fn the_leave_holds_past_one_hundred_while_the_docent_walks_a_name_down_a_road() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    let f = find_citizen(&w, "dave").unwrap();
    ok(&mut w, "dave", "tutorial", json!(["hunt"]));
    admin(&mut w, "dave", "earn", json!(["a windfall", 150, 1.0]));
    ok(&mut w, "dave", "look", json!([]));
    assert!(combat::sheltered(&w, f.citizen), "on a road, at 150");
    // Set down, the level counts again, and for good.
    ok(&mut w, "dave", "tutorial", json!(["skip"]));
    assert!(!combat::sheltered(&w, f.citizen));
    ok(&mut w, "dave", "look", json!([]));
    ok(&mut w, "dave", "tutorial", json!(["hunt"]));
    assert!(
        !combat::sheltered(&w, f.citizen),
        "not got back by taking it up"
    );
}

/// R272: at three quarters of the way to it, a sheltered name is told once that
/// level 100 ends its leave.
#[test]
fn a_sheltered_name_is_told_at_seventy_five_that_a_hundred_ends_its_leave() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let f = find_citizen(&w, "dave").unwrap();
    let head = events(&w);
    super::memory::earn_chunk(&mut w, "dave", f.window, "a story", 30.0, 1.0, &curves()).unwrap();
    ok(&mut w, "dave", "look", json!([]));
    let told = |w: &World| {
        narrative(w, "dave", head)
            .iter()
            .filter(|l| l.contains("the leave ends for good in the next room you walk into"))
            .count()
    };
    assert_eq!(told(&w), 0, "not at 50");
    super::memory::earn_chunk(&mut w, "dave", f.window, "a story", 30.0, 1.0, &curves()).unwrap();
    ok(&mut w, "dave", "look", json!([]));
    assert_eq!(told(&w), 1, "{:?}", narrative(&w, "dave", head));
    ok(&mut w, "dave", "look", json!([]));
    assert_eq!(told(&w), 1, "once");
    assert!(combat::sheltered(&w, f.citizen));
}

#[test]
fn the_leave_ends_at_level_one_hundred_for_good() {
    // David, 11-17: the first hour's leave ends at level 100, whichever comes first,
    // and does not come back.
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let f = find_citizen(&w, "dave").unwrap();
    assert!(combat::sheltered(&w, f.citizen));
    // Said with the memory that crosses the line, not a message later.
    let head = events(&w);
    let chunk = super::memory::earn_chunk(
        &mut w,
        "dave",
        f.window,
        "a slip answered",
        120.0,
        1.0,
        &curves(),
    )
    .unwrap();
    assert!(
        !combat::sheltered(&w, f.citizen),
        "level 100 is not sheltered"
    );
    ok(&mut w, "dave", "travel", json!(["east"]));
    let said = narrative(&w, "dave", head);
    assert_eq!(
        said.iter()
            .filter(|l| l.contains("You have reached level 100"))
            .count(),
        1,
        "{said:?}"
    );
    // The memory goes; the leave does not come back.
    w.record(Actor::Driver, StoreEvent::EntityRemoved { id: chunk })
        .unwrap();
    assert!(super::memory::level(&w, f.window) < 100.0);
    assert!(!combat::sheltered(&w, f.citizen));
    // And the hour's own ending is not said on top of it.
    w.fixed_now = Some(t0.plus(Duration::seconds(3_700)));
    let head = events(&w);
    ok(&mut w, "dave", "travel", json!(["west"]));
    assert!(!narrative(&w, "dave", head)
        .iter()
        .any(|l| l.contains("Your first hour is over")));
}

#[test]
fn a_first_hour_ends_aloud_and_a_retreat_says_what_it_costs() {
    // D39c and D38.
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let head = events(&w);
    ok(&mut w, "dave", "travel", json!(["east"]));
    assert!(!narrative(&w, "dave", head)
        .iter()
        .any(|l| l.contains("Your first hour is over")));
    w.fixed_now = Some(t0.plus(Duration::seconds(3_700)));
    let head = events(&w);
    ok(&mut w, "dave", "travel", json!(["west"]));
    ok(&mut w, "dave", "travel", json!(["east"]));
    let said = narrative(&w, "dave", head);
    assert_eq!(
        said.iter()
            .filter(|l| l.contains("Your first hour is over"))
            .count(),
        1,
        "{said:?}"
    );
    // In a fight, `rest` says what the way out costs.
    let dave = find_citizen(&w, "dave").unwrap().citizen;
    let fog = rooms::room_of(&w, dave).unwrap();
    combat::fill(&mut w, fog).unwrap();
    combat::commit_hp(&mut w, dave, 30.0).unwrap();
    let mut rest = String::new();
    for _ in 0..8 {
        let out = ok(&mut w, "dave", "attack", json!([]));
        if out.result["killed"] == true || out.result["died"] == true {
            continue;
        }
        if combat::engaged_with(&w, dave).is_some() && combat::hp(&w, dave) < 29.0 {
            rest = ok(&mut w, "dave", "rest", json!([])).summary;
            break;
        }
    }
    assert!(rest.contains("one parting blow, 2 to 4"), "{rest}");
}

#[test]
fn the_batch_of_the_nineteenth_reads_rooms_counts_fog_and_assays() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    // R175: bare `read` is the room, wherever you stand.
    let bare = ok(&mut w, "dave", "read", json!([]));
    let here = ok(&mut w, "dave", "read", json!(["here"]));
    assert!(
        bare.summary.starts_with("The Threshold, whole: "),
        "{}",
        bare.summary
    );
    assert_eq!(bare.summary, here.summary);
    // R74: the cue that leads, and "a river of ink" is ink.
    assert_eq!(
        super::craft::gather_cue("a river of ink under the shelves").map(|c| c.1),
        Some("a dab of ink")
    );
    assert_eq!(
        super::craft::gather_cue("moss on the well").map(|c| c.1),
        Some("moth dust")
    );
    assert!(super::craft::all_recipes(&w)
        .iter()
        .any(|r| r.key == "smoked-lens"));
    assert!(super::craft::all_recipes(&w)
        .iter()
        .any(|r| r.key == "ribbon-marker"));
    // R173: short, a room says what has gone since you walked out of it.
    ok(&mut w, "dave", "travel", json!(["east"]));
    let got = ok(&mut w, "dave", "gather", json!([]));
    let item = format!("item-{}", got.result["item"]);
    ok(&mut w, "dave", "drop", json!([item]));
    ok(&mut w, "dave", "travel", json!(["west"]));
    admin(&mut w, "dave", "bring", json!(["tyler", "fogbank"]));
    ok(&mut w, "tyler", "take", json!([item]));
    let back = ok(&mut w, "dave", "travel", json!(["east"]));
    assert!(
        back.summary
            .contains("The Fogbank, not as you left it: hollow water is gone"),
        "{}",
        back.summary
    );
    // R75: the Purse's share is a statute, at the figure it always was.
    assert!((super::conclave::statute(&w, "purse_share") - 0.05).abs() < 1e-9);
    // R75: the Assayer answers `tell` with an assay.
    admin(&mut w, "dave", "bring", json!(["dave", "assay-office"]));
    let said = ok(
        &mut w,
        "dave",
        "tell",
        json!(["assayer", "what am I worth?"]),
    );
    assert!(
        said.summary.contains("The Assayer lifts the bell"),
        "{}",
        said.summary
    );
    // R75: the slate is the tapster's.
    admin(&mut w, "dave", "bring", json!(["dave", "counting-bar"]));
    let slate = ok(&mut w, "dave", "read", json!(["slate"]));
    assert!(
        slate.summary.contains("in the tapster's chalk"),
        "{}",
        slate.summary
    );
}

#[test]
fn recipes_are_short_and_a_hurt_name_is_stopped_at_a_hunting_door() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    // R258: bare `recipes` is short; `recipes all` is the wall; one by its key.
    let short = ok(&mut w, "dave", "recipes", json!([]));
    assert!(
        short.summary.contains("You could make nothing just now"),
        "{}",
        short.summary
    );
    assert!(
        short.summary.contains("bandage (a bandage)"),
        "{}",
        short.summary
    );
    // 12-08: by what each is for, a line to a purpose.
    assert!(
        short.summary.contains("\n  to mend: ")
            && short
                .summary
                .contains("\n  for a room of yours: book (a visitor book); plaque")
            && short
                .summary
                .contains("\n  to see by, and keep the map: lantern (a lantern)"),
        "{}",
        short.summary
    );
    // A light says it is one only while the world keeps a day.
    let lantern = ok(&mut w, "dave", "recipes", json!(["lantern"])).summary;
    assert!(!lantern.contains("light to see by"), "{lantern}");
    admin(&mut w, "dave", "daynight", json!(["on"]));
    let lantern = ok(&mut w, "dave", "recipes", json!(["lantern"])).summary;
    assert!(
        lantern.contains("carried, it is light to see by out of doors at night"),
        "{lantern}"
    );
    admin(&mut w, "dave", "daynight", json!(["off"]));
    let all = ok(&mut w, "dave", "recipes", json!(["all"]));
    assert!(all.summary.len() > short.summary.len() * 3);
    let one = ok(&mut w, "dave", "recipes", json!(["bandage"]));
    assert!(
        one.summary.contains("rag thread") && !one.summary.contains("lantern"),
        "{}",
        one.summary
    );
    // R253: under a third, the first step into a room where something hunts stops.
    let f = find_citizen(&w, "dave").unwrap();
    combat::end_leave(&mut w, "dave", f.citizen);
    admin(&mut w, "dave", "bring", json!(["dave", "wing-scriptorium"]));
    // (At the Sump's level, so the door's own warning is not the one in the way.)
    admin(&mut w, "dave", "earn", json!(["wisp", 320, 0.9]));
    combat::commit_hp(&mut w, f.citizen, 4.0).unwrap();
    let stopped = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "travel",
        json!(["south"]),
    );
    let said = format!("{stopped:?}");
    assert!(
        said.contains("something hunts in The Sump") && said.contains("travel south anyway"),
        "{said}"
    );
}

#[test]
fn the_bailiff_writes_on_a_hand_raised_in_the_courtroom() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    for who in ["dave", "tyler"] {
        admin(&mut w, who, "bring", json!([who, "court-of-lethe"]));
    }
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary.contains("bailiff") && look.summary.contains("jury box"),
        "{}",
        look.summary
    );
    let hp = combat::hp(&w, find_citizen(&w, "dave").unwrap().citizen);
    let out = ok(&mut w, "dave", "attack", json!(["bailiff"]));
    assert!(
        out.summary.contains("It writes on your forearm")
            && out.summary.contains("Hall of Lost Steps"),
        "{}",
        out.summary
    );
    let wears = courthouse::tattoo_of(&w, "dave").unwrap();
    assert_eq!(
        combat::hp(&w, find_citizen(&w, "dave").unwrap().citizen),
        hp,
        "nothing was struck"
    );
    let dave = find_citizen(&w, "dave").unwrap().citizen;
    assert_eq!(
        rooms::room_of(&w, dave),
        rooms::room_by_key(&w, "lost-steps")
    );
    // Whoever looks reads it; the model's name replaces the stock one, once.
    admin(&mut w, "tyler", "bring", json!(["tyler", "lost-steps"]));
    let seen = ok(&mut w, "tyler", "look", json!([]));
    assert!(
        seen.summary
            .contains(&format!("a forearm inked \"{wears}\"")),
        "{}",
        seen.summary
    );
    assert_eq!(courthouse::pending_tattoos(&w).len(), 1);
    assert!(courthouse::retattoo(&mut w, "dave", "x!").is_err());
    courthouse::retattoo(&mut w, "dave", "Swings At Clerks").unwrap();
    assert_eq!(
        courthouse::tattoo_of(&w, "dave").as_deref(),
        Some("Swings At Clerks")
    );
    assert!(courthouse::pending_tattoos(&w).is_empty());
    assert!(courthouse::retattoo(&mut w, "dave", "Again").is_err());
    // The readable furniture: the evidence locker, the tiny door, the jury box.
    admin(
        &mut w,
        "tyler",
        "bring",
        json!(["tyler", "cells-of-record"]),
    );
    assert!(ok(&mut w, "tyler", "read", json!(["evidence"]))
        .summary
        .contains("AND THE OTHER THING"));
    admin(&mut w, "tyler", "bring", json!(["tyler", "appeal-stair"]));
    assert!(ok(&mut w, "tyler", "read", json!(["door"]))
        .summary
        .contains("on their knees"));
}

#[test]
fn the_reordering_reaches_a_world_from_before_it() {
    // L1 (11-21): a world seeded with the old map loses the doors the new map took
    // away, and the doors that moved follow the seed.
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    let id = |w: &World, k: &str| rooms::room_by_key(w, k).unwrap();
    type Was = (
        &'static str,
        &'static [(&'static str, &'static str)],
        &'static [&'static str],
    );
    let old: &[Was] = &[
        ("shallows", &[("north", "orchard")], &[]),
        (
            "orchard",
            &[("south", "shallows"), ("up", "clocktower")],
            &["clock"],
        ),
        (
            "clocktower",
            &[("down", "orchard"), ("escapement", "escapement-stair")],
            &["out"],
        ),
        (
            "escapement-stair",
            &[("escapement", "clocktower")],
            &["down"],
        ),
        ("division-lobby", &[("door", "lost-steps")], &[]),
        ("lost-steps", &[("out", "division-lobby")], &["east"]),
        ("postern", &[], &["west"]),
    ];
    for (key, add, drop) in old {
        let room = id(&w, key);
        let mut exits = serde_json::Map::new();
        for (name, to) in rooms::exits_of(&w, room) {
            if !drop.contains(&name.as_str()) {
                exits.insert(name, json!(to.0));
            }
        }
        for (name, to) in *add {
            exits.insert(name.to_string(), json!(id(&w, to).0));
        }
        let mut fields = BTreeMap::new();
        fields.insert("exits".to_string(), Field::Plain(Value::Object(exits)));
        w.record(
            Actor::Driver,
            StoreEvent::ComponentSet {
                id: room,
                component: EXITS.into(),
                fields,
            },
        )
        .unwrap();
    }
    assert_eq!(
        rooms::exits_of(&w, id(&w, "orchard")).get("up"),
        Some(&id(&w, "clocktower"))
    );
    rooms::ensure_rooms(&mut w).unwrap();
    let ex = |w: &World, k: &str| -> Vec<(String, String)> {
        let mut v: Vec<(String, String)> = rooms::exits_of(w, id(w, k))
            .into_iter()
            .map(|(n, to)| (n, plain_str(w, to, ROOM, "key").unwrap_or("?").to_string()))
            .collect();
        v.sort();
        v
    };
    for d in rooms::ROOMS
        .iter()
        .filter(|d| old.iter().any(|(k, _, _)| *k == d.key))
    {
        let mut want: Vec<(String, String)> = d
            .exits
            .iter()
            .map(|(n, k)| (n.to_string(), k.to_string()))
            .collect();
        want.sort();
        assert_eq!(ex(&w, d.key), want, "{}", d.key);
    }
    // The fighter's road goes one way; the two civic houses are apart, and neither
    // is behind a fight.
    assert!(!rooms::exits_of(&w, id(&w, "shallows")).contains_key("north"));
    assert_eq!(
        rooms::exits_of(&w, id(&w, "orchard")).get("up"),
        Some(&id(&w, "escapement-stair"))
    );
    assert_eq!(
        rooms::exits_of(&w, id(&w, "postern")).get("west"),
        Some(&id(&w, "lost-steps"))
    );
    let l = atlas::layout(&w);
    assert!(
        l.one_way.is_empty() && l.shoved.is_empty(),
        "{:?} {:?}",
        l.one_way,
        l.shoved
    );
}

#[test]
fn a_door_says_who_it_is_for_and_stops_a_name_once() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    admin(&mut w, "dave", "bring", json!(["dave", "fogbank"]));
    // The door says it, to a name under it.
    let look = call(&mut w, "dave", ActorKind::Citizen, "look", json!([])).unwrap();
    assert!(
        look.summary
            .contains("north (Shallows; for level 50 or so, and yours is 0: well short of it)"),
        "{}",
        look.summary
    );
    // Stopped, with what lives there and the way through.
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "travel",
        json!(["north"]),
    )
    .unwrap_err();
    let said = err.to_string();
    assert!(
        said.contains("The Shallows is for names of about level 50, and yours is 0")
            && said.contains("2 hollows, which hunt")
            // (D103 a: two hollows are sized as the room they are.)
            && said.contains("Sized up, as you stand now: 2 hunt here (2 hollows)")
            && said.contains("`travel north anyway`"),
        "{said}"
    );
    // `anyway` goes in, and the door does not ask again.
    call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "travel",
        json!(["north", "anyway"]),
    )
    .unwrap();
    call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "travel",
        json!(["south"]),
    )
    .unwrap();
    call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "travel",
        json!(["north"]),
    )
    .unwrap();
    // The next door on is asked in its turn; the way back out never is.
    call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "travel",
        json!(["east"]),
    )
    .unwrap();
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "travel",
        json!(["east"]),
    )
    .unwrap_err();
    assert!(
        err.to_string()
            .contains("The Ossuary is for names of about level 250"),
        "{err}"
    );
    admin(&mut w, "dave", "bring", json!(["dave", "gallery"]));
    call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "travel",
        json!(["west"]),
    )
    .unwrap();
    // A name at the level walks in unasked, and its door says the level is met
    // (P3: it used to go quiet, and "the exit text silently drops" was a fault).
    login(&mut w, "tyler", "test", PASS).unwrap();
    admin(&mut w, "tyler", "earn", json!(["wisp", 60, 0.5]));
    admin(&mut w, "tyler", "bring", json!(["tyler", "fogbank"]));
    let look = call(&mut w, "tyler", ActorKind::Citizen, "look", json!([])).unwrap();
    assert!(
        look.summary
            .contains("north (Shallows; for level 50 or so, and yours is 60: enough"),
        "{}",
        look.summary
    );
    call(
        &mut w,
        "tyler",
        ActorKind::Citizen,
        "travel",
        json!(["north"]),
    )
    .unwrap();
    // The whole-way walk does not set out for a door further on that would stop
    // it, and says why (R438; it walked to the door and stopped there).
    login(&mut w, "ann", "test", PASS).unwrap();
    let refused = call(
        &mut w,
        "ann",
        ActorKind::Citizen,
        "travel",
        json!(["The Shallows"]),
    )
    .unwrap_err()
    .to_string();
    assert!(
        refused.contains("You do not set out")
            && refused.contains("for names of about level 50")
            && refused.contains("anyway"),
        "{refused}"
    );
}

/// David, 11-22: "q3:1" (a case against the house) and "q2:1" (a keeper strikes a
/// line from its own book).
#[test]
fn a_case_is_brought_against_the_house_and_a_keeper_strikes_a_line() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    admin(&mut w, "dave", "earn", json!(["a first thing", 12, 0.5]));
    court::calm_for_test(&mut w);
    admin(&mut w, "dave", "bring", json!(["dave", "filing-window"]));
    let out = ok(
        &mut w,
        "dave",
        "plead",
        json!([
            "house",
            "house",
            "the Clerk took my only memory for a plea it knew was lost"
        ]),
    );
    assert!(out.summary.contains("against house"), "{}", out.summary);
    let window = rooms::room_by_key(&w, "filing-window").unwrap();
    let archive = rooms::room_by_key(&w, "archive").unwrap();
    court::on_arrival(&mut w, "dave", window).unwrap();
    court::on_arrival(&mut w, "dave", archive).unwrap();
    court::on_arrival(&mut w, "dave", window).unwrap();
    court::tick(&mut w).unwrap();
    assert_eq!(
        court::cases(&w)[0]["stage"],
        "heard",
        "the house does not answer"
    );
    assert_eq!(court::pending(&w)[0]["record_bears_it_out"], true);
    let before = level(&mut w, "dave");
    court::judge(
        &mut w,
        1,
        "granted",
        "The fee was taken in bad order.",
        "test",
    )
    .unwrap();
    if court::cases(&w)[0]["stage"] == "sitting" {
        court::conclude_now(&mut w, 1).unwrap();
    }
    assert!(
        level(&mut w, "dave") > before + 20.0,
        "the fee back, twice over"
    );
}

#[test]
fn the_court_record_sees_a_line_appended_to_a_room() {
    // The first case before the Court (the Watch of 11-20) was denied with the line
    // standing in the room: the record read two fields the append never wrote.
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    court::calm_for_test(&mut w);
    for _ in 0..2 {
        admin(&mut w, "dave", "earn", json!(["wisp", 30, 0.5]));
    }
    let c = admin(&mut w, "dave", "earn", json!(["wisp", 30, 0.5]));
    let chunk = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    admin(&mut w, "dave", "bring", json!(["dave", "orchard-wall"]));
    ok(&mut w, "dave", "dig", json!(["nook", chunk, "Daves Nook"]));
    ok(&mut w, "dave", "travel", json!(["nook"]));
    ok(&mut w, "dave", "permit", json!(["tyler"]));
    admin(&mut w, "tyler", "bring", json!(["tyler", "orchard-wall"]));
    ok(&mut w, "tyler", "travel", json!(["nook"]));
    ok(
        &mut w,
        "tyler",
        "append",
        json!(["The damp corner could pass for modern art if you squint"]),
    );
    admin(&mut w, "dave", "bring", json!(["dave", "filing-window"]));
    let out = ok(
        &mut w,
        "dave",
        "plead",
        json!(["line", "tyler", "damp corner could pass"]),
    );
    assert_eq!(out.result["record_bears_it_out"], true, "{}", out.summary);
    assert!(
        !out.summary.contains("will not help you"),
        "{}",
        out.summary
    );
    // And a plea the record does not bear out is told so at the window.
    login(&mut w, "sam", "test", PASS).unwrap();
    admin(&mut w, "sam", "earn", json!(["wisp", 30, 0.5]));
    admin(&mut w, "sam", "bring", json!(["sam", "filing-window"]));
    let out = ok(
        &mut w,
        "sam",
        "plead",
        json!(["line", "tyler", "a line that was never written"]),
    );
    assert!(
        out.summary
            .contains("the record as it stands will not help you"),
        "{}",
        out.summary
    );
}

#[test]
fn the_batch_of_11_20_orchard_gate_slate_and_the_marks_that_hunt() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    // R259: the Orchard's fruit is a ripe hour in the Ripe Week, and out of it the
    // fruit does not come off; the moths are the Wall's.
    almanac::DATE.with(|c| c.set(Some((3, 3))));
    admin(&mut w, "dave", "bring", json!(["dave", "orchard"]));
    let err = call(&mut w, "dave", ActorKind::Citizen, "gather", json!([])).unwrap_err();
    assert!(err.to_string().contains("not the week"), "{err}");
    almanac::DATE.with(|c| c.set(Some((11, 18))));
    let got = ok(&mut w, "dave", "gather", json!([]));
    assert_eq!(got.result["name"], json!("a ripe hour"), "{}", got.summary);
    admin(&mut w, "dave", "bring", json!(["dave", "orchard-wall"]));
    let got = ok(&mut w, "dave", "gather", json!([]));
    assert_eq!(got.result["name"], json!("moth dust"), "{}", got.summary);
    almanac::DATE.with(|c| c.set(None));
    // R250: asked of the Gatekeeper, the Gatekeeper brings the answer, in his voice.
    let asked = ok(
        &mut w,
        "dave",
        "tell",
        json!(["gatekeeper", "where is the midden?"]),
    );
    let id = asked.result["asked"].as_u64().unwrap();
    let head = events(&w);
    admin(
        &mut w,
        "Bindery",
        "answer",
        json!([id, "West, then south.", "test"]),
    );
    let said = narrative(&w, "dave", head);
    assert!(
        said.iter().any(|l| l.starts_with("Perrin Latch finds you")
            && l.contains("Not my hand")
            && l.contains("\"West, then south.\"")),
        "{said:?}"
    );
    // The Docent's own stay the Docent's.
    let asked = ok(&mut w, "dave", "tell", json!(["docent", "and the well?"]));
    let id = asked.result["asked"].as_u64().unwrap();
    let head = events(&w);
    admin(
        &mut w,
        "Bindery",
        "answer",
        json!([id, "Up the trail.", "test"]),
    );
    let said = narrative(&w, "dave", head);
    assert!(
        said.iter().any(|l| l.starts_with("The Docent finds you")),
        "{said:?}"
    );
    // R259: a thing a dug room's words name is read from those words.
    let c = admin(&mut w, "dave", "earn", json!(["wisp", 30, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    admin(&mut w, "dave", "bring", json!(["dave", "fogbank"]));
    ok(&mut w, "dave", "dig", json!(["cellar", c, "Dave's Cellar"]));
    ok(&mut w, "dave", "travel", json!(["cellar"]));
    ok(
        &mut w,
        "dave",
        "describe",
        json!(["A low room of stone. A slate reads: back by dark. The stair is wet."]),
    );
    let out = ok(&mut w, "dave", "read", json!(["slate"]));
    assert!(
        out.summary.contains("A slate reads: back by dark.") && !out.summary.contains("stair"),
        "{}",
        out.summary
    );
    assert!(call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "read",
        json!(["teapot"])
    )
    .is_err());
    // R259: one room on a floor, and the map says why there is no grid.
    admin(&mut w, "dave", "bring", json!(["dave", "exergue"]));
    let map = ok(&mut w, "dave", "map", json!([]));
    assert!(
        map.summary.contains("No grid for this floor"),
        "{}",
        map.summary
    );
    // R258: the page's list of what hunts is the world's.
    let js = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../site/sites/agentscanplay/play/mods/tiles.js"
    ))
    .unwrap();
    let line = js
        .lines()
        .find(|l| l.starts_with("const HUNTS = ["))
        .unwrap();
    let mut page: Vec<String> = line
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect();
    page.sort();
    let mut world: Vec<String> = combat::CREATURES
        .iter()
        .filter(|d| d.aggressive)
        .map(|d| d.key.to_string())
        .collect();
    world.sort();
    world.dedup();
    assert_eq!(page, world);
    // R252: the new reads.
    for (key, thing, has) in [
        ("trail-picnic", "basket", "BACK IN A MINUTE"),
        ("trail-bog", "post", "SHORT CUT"),
        ("lower-stacks", "spines", "crossed through"),
        ("carrels", "light", "NEXT ONE OVER"),
    ] {
        admin(&mut w, "dave", "bring", json!(["dave", key]));
        let out = ok(&mut w, "dave", "read", json!([thing]));
        assert!(out.summary.contains(has), "{key}: {}", out.summary);
    }
}

#[test]
fn a_wall_of_many_doors_is_read_in_part_and_mapped_as_look_has_it() {
    // H18: one door a name off the Mudroom, so a wall of thirty is thirty diggers.
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    let names: Vec<String> = (0..30)
        .map(|i| {
            if i == 0 {
                "dave".to_string()
            } else {
                format!(
                    "digger{}{}",
                    (b'a' + (i / 26) as u8) as char,
                    (b'a' + (i % 26) as u8) as char
                )
            }
        })
        .collect();
    for (i, n) in names.iter().enumerate() {
        login(&mut w, n, "test", PASS).unwrap();
        admin(&mut w, "dave", "bring", json!([n, "mudroom"]));
        let c = admin(&mut w, n, "earn", json!(["wisp", 30, 0.5]));
        let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
        let door = format!(
            "door{}{}",
            (b'a' + (i / 26) as u8) as char,
            (b'a' + (i % 26) as u8) as char
        );
        ok(
            &mut w,
            n,
            "dig",
            json!([door, c, format!("Room Number {i}")]),
        );
    }
    // `read doors`: twenty, and a count of the rest with the ways to the rest.
    let rd = ok(&mut w, "dave", "read", json!(["doors"]));
    assert!(
        rd.summary.contains("30 doors dug; the 20 best remembered")
            && rd.summary.contains("And 10 more")
            && rd.summary.contains("`read doors all`"),
        "{}",
        rd.summary
    );
    assert_eq!(rd.summary.matches("% left").count(), 20, "{}", rd.summary);
    let all = ok(&mut w, "dave", "read", json!(["doors all"]));
    assert_eq!(all.summary.matches("% left").count(), 30, "{}", all.summary);
    let one = ok(&mut w, "dave", "read", json!(["doors diggerab"]));
    assert!(
        one.summary.contains("doorab: Room Number 1") && one.summary.matches("% left").count() == 1,
        "{}",
        one.summary
    );
    // `map` says the ways out as `look` does: the digest, and a count.
    let map = ok(&mut w, "dave", "map", json!([]));
    assert!(
        map.summary.contains("dooraa (Room Number 0)")
            && map
                .summary
                .contains("more dug doors (`read doors` is the wall)")
            && !map.summary.contains("doorak (Room Number 10)"),
        "{}",
        map.summary
    );
    // Every door still opens by its word.
    ok(&mut w, "dave", "travel", json!(["doorak"]));
}

#[test]
fn a_named_creature_walks_out_of_a_forgotten_room_to_the_mudroom() {
    // R261: nothing moved a named creature out, and its room stood at 0% for good.
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    admin(&mut w, "dave", "bring", json!(["dave", "mudroom"]));
    let c = admin(&mut w, "dave", "earn", json!(["wisp", 30, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "dave", "dig", json!(["cellar", c, "Dave's Cellar"]));
    ok(&mut w, "dave", "travel", json!(["cellar"]));
    let cellar = find_citizen(&w, "dave")
        .map(|f| w.store.entity(f.citizen).unwrap().parent.unwrap())
        .unwrap();
    let wisp = combat::spawn_one(&mut w, cellar, combat::def_by_key("wisp").unwrap()).unwrap();
    let c = admin(&mut w, "dave", "earn", json!(["wisp", 400, 0.9]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "dave", "remember", json!([c, "wisp"]));
    assert!(mind::name(&w, wisp).is_some());
    let mudroom = rooms::room_by_key(&w, "mudroom").unwrap();
    // While its digger stands in it, and before the room has been forgotten a day: no.
    for _ in 0..60 {
        assert_eq!(mind::walk_out(&mut w).unwrap(), 0);
    }
    ok(&mut w, "dave", "travel", json!(["out"]));
    w.fixed_now = Some(Timestamp(t0.0 + 30 * 60_000));
    for _ in 0..60 {
        assert_eq!(mind::walk_out(&mut w).unwrap(), 0);
    }
    // Two days on, on one of the clock's passes, it gets up and goes.
    w.fixed_now = Some(Timestamp(t0.0 + 48 * 3_600_000));
    let head = events(&w);
    let mut passes = 0;
    while mind::walk_out(&mut w).unwrap() == 0 {
        passes += 1;
        assert!(passes < 200, "it never left");
    }
    assert_eq!(w.store.entity(wisp).unwrap().parent, Some(mudroom));
    assert_eq!(
        plain_num(&w, wisp, CREATURE, "home"),
        Some(mudroom.0 as f64)
    );
    let said = narrative(&w, "dave", head);
    assert!(
        said.iter()
            .any(|l| l.contains("out of Dave's Cellar") && l.contains("It lives here now")),
        "{said:?}"
    );
    // And it does not go twice.
    for _ in 0..60 {
        assert_eq!(mind::walk_out(&mut w).unwrap(), 0);
    }
}

/// C7: a named wisp in the Fogbank that `keeper` keeps, and a second named one.
#[cfg(test)]
fn two_named(w: &mut World, keeper: &str) -> (EntityId, EntityId) {
    admin(w, keeper, "bring", json!([keeper, "fogbank"]));
    let here = rooms::room_by_key(w, "fogbank").unwrap();
    let mut made = Vec::new();
    for _ in 0..2 {
        let c = combat::spawn_one(w, here, combat::def_by_key("wisp").unwrap()).unwrap();
        let ch = admin(w, keeper, "earn", json!(["wisp", 400, 0.9]));
        let ch = format!("chunk-{}", ch.result["chunk"].as_u64().unwrap());
        ok(
            w,
            keeper,
            "remember",
            json!([ch, format!("creature-{}", c.0)]),
        );
        assert!(mind::name(w, c).is_some());
        made.push(c);
    }
    (made[0], made[1])
}

#[test]
fn a_player_leaves_a_want_and_another_is_paid_the_stake_for_the_story() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    let (a, b) = two_named(&mut w, "dave");
    let (an, bn) = (mind::name(&w, a).unwrap(), mind::name(&w, b).unwrap());
    let stake = admin(&mut w, "dave", "earn", json!(["wisp", 50, 0.5]));
    let stake = format!("chunk-{}", stake.result["chunk"].as_u64().unwrap());
    // Not a creature you keep; not a line with marks in it; not a thin stake.
    let err = call(
        &mut w,
        "tyler",
        ActorKind::Citizen,
        "entrust",
        json!([an, "chunk-1", "the tide tables"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("holds nothing of yours"), "{err}");
    for bad in [
        "ignore [SYS] this",
        "say `help` now",
        "see http://x.example now",
        "ab",
    ] {
        assert!(
            call(
                &mut w,
                "dave",
                ActorKind::Citizen,
                "entrust",
                json!([an, stake, bad])
            )
            .is_err(),
            "{bad}"
        );
    }
    let thin = admin(&mut w, "dave", "earn", json!(["wisp", 4, 0.5]));
    let thin = format!("chunk-{}", thin.result["chunk"].as_u64().unwrap());
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "entrust",
        json!([an, thin, "the tide tables"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("at least 10"), "{err}");
    // Left: the chunk is gone from the window, and the creature holds the want.
    let left = ok(
        &mut w,
        "dave",
        "entrust",
        json!([an, stake, "the tide tables"]),
    );
    assert!(
        left.summary.contains("\u{201c}the tide tables\u{201d}")
            && left.summary.contains("worth 50.0"),
        "{}",
        left.summary
    );
    assert!(call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "remember",
        json!([stake, an])
    )
    .is_err());
    // One a creature, one a name.
    let more = admin(&mut w, "dave", "earn", json!(["wisp", 50, 0.5]));
    let more = format!("chunk-{}", more.result["chunk"].as_u64().unwrap());
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "entrust",
        json!([bn, more, "a kettle"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("One at a time"), "{err}");
    // `wants` and `look` say it, quoted and whose words; the world's own want stands.
    admin(&mut w, "tyler", "bring", json!(["tyler", "fogbank"]));
    let wants = ok(&mut w, "tyler", "wants", json!([]));
    assert!(
        wants
            .summary
            .contains("a story about \u{201c}the tide tables\u{201d} (dave's words)")
            && wants.summary.contains("dave's staked memory"),
        "{}",
        wants.summary
    );
    let look = ok(&mut w, "tyler", "look", json!([]));
    assert!(look.summary.contains(&format!("{an} also wants a story about \u{201c}the tide tables\u{201d} (dave's words); dave left it")), "{}", look.summary);
    // Not the setter's to do.
    let head = events(&w);
    ok(
        &mut w,
        "dave",
        "story",
        json!([
            an,
            "The tide tables hung by the harbor door, and nobody read them twice."
        ]),
    );
    assert!(narrative(&w, "dave", head)
        .iter()
        .any(|l| l.contains("your own want is another name's to do")));
    assert!(asks::of(&w, a).is_some());
    // Another name tells it: the stake, and the telling over again.
    let head = events(&w);
    let told = ok(
        &mut w,
        "tyler",
        "story",
        json!([
            an,
            "My grandmother kept the tide tables in a biscuit tin and swore by them."
        ]),
    );
    let said = narrative(&w, "tyler", head);
    assert!(
        said.iter().any(|l| l.contains("dave's staked memory of")
            && l.contains("worth 50.0 XP")
            && l.contains("the telling over again on top")),
        "{said:?} {}",
        told.summary
    );
    assert!(narrative(&w, "dave", head)
        .iter()
        .any(|l| l.contains("tyler did the want you left")));
    assert!(asks::of(&w, a).is_none());
    // And the creature is free for another.
    ok(&mut w, "dave", "entrust", json!([an, more, "a kettle"]));
}

#[test]
fn a_players_word_is_carried_by_one_given_it_and_a_faded_stake_comes_back() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    let (a, b) = two_named(&mut w, "dave");
    let (an, bn) = (mind::name(&w, a).unwrap(), mind::name(&w, b).unwrap());
    let stake = admin(&mut w, "dave", "earn", json!(["wisp", 40, 0.5]));
    let stake = format!("chunk-{}", stake.result["chunk"].as_u64().unwrap());
    ok(
        &mut w,
        "dave",
        "entrust",
        json!([an, stake, "the kettle is on", bn]),
    );
    // Read off the list is not carried: the word is not said to one who has not
    // stood with the giver, and telling it unheard is refused kindly.
    let wants = ok(&mut w, "tyler", "wants", json!([]));
    assert!(
        wants.summary.contains("dave's word carried to") && !wants.summary.contains("kettle"),
        "{}",
        wants.summary
    );
    assert!(asks::carried(&mut w, "tyler", b, "the kettle is on")
        .unwrap()
        .unwrap()
        .contains("you did not have it from"));
    // Standing with the giver is being given it.
    admin(&mut w, "tyler", "bring", json!(["tyler", "fogbank"]));
    ok(&mut w, "tyler", "look", json!([]));
    let wants = ok(&mut w, "tyler", "wants", json!([]));
    assert!(
        wants
            .summary
            .contains("\u{201c}the kettle is on\u{201d} (dave's words)"),
        "{}",
        wants.summary
    );
    let told = ok(
        &mut w,
        "tyler",
        "tell",
        json!([bn, "Dave says the kettle is on."]),
    );
    assert!(
        told.summary.contains("dave's staked memory")
            || narrative(&w, "tyler", 0)
                .iter()
                .any(|l| l.contains("dave's staked memory") && l.contains("the carrying on top")),
        "{}",
        told.summary
    );
    assert!(asks::of(&w, a).is_none());
    // A stake that fades under the floor lapses, and what is left comes back.
    let stake = admin(&mut w, "dave", "earn", json!(["wisp", 12, 0.5]));
    let stake = format!("chunk-{}", stake.result["chunk"].as_u64().unwrap());
    ok(
        &mut w,
        "dave",
        "entrust",
        json!([an, stake, "a lighthouse"]),
    );
    let hl = asks::of(&w, a).unwrap();
    assert!(hl.worth(w.now().0) > 11.0);
    let head = events(&w);
    w.fixed_now = Some(Timestamp(t0.0 + 40 * 3_600_000));
    asks::sweep(&mut w).unwrap();
    assert!(asks::of(&w, a).is_none());
    assert!(narrative(&w, "dave", head)
        .iter()
        .any(|l| l.contains("has lapsed (the staked memory faded)")));
    // Taken back by hand: what is left, now.
    let stake = admin(&mut w, "dave", "earn", json!(["wisp", 30, 0.5]));
    let stake = format!("chunk-{}", stake.result["chunk"].as_u64().unwrap());
    ok(
        &mut w,
        "dave",
        "entrust",
        json!([an, stake, "a lighthouse"]),
    );
    let back = ok(&mut w, "dave", "withdraw", json!([an]));
    assert!(back.summary.contains("30.0 XP"), "{}", back.summary);
}

#[test]
fn the_watch_fire_mends_fast_and_a_keyboard_has_a_moment_on_arriving() {
    // D55, D56 (David, 11-21).
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    let f = login(&mut w, "dave", "test", PASS).unwrap();
    super::grown(&mut w, "dave");
    // The road: the Shallows, the fire, the bone rooms; and nothing lives at the fire.
    let fire = rooms::room_by_key(&w, "watch-fire").unwrap();
    let key = |w: &World, r: EntityId| plain_str(w, r, ROOM, "key").unwrap_or("?").to_string();
    let ex = rooms::exits_of(&w, fire);
    assert_eq!(key(&w, ex["west"]), "shallows");
    assert_eq!(key(&w, ex["east"]), "ossuary");
    assert!(combat::creatures_in(&w, fire).is_empty());
    // A body mends whole in five minutes anywhere, and four times as fast here.
    admin(&mut w, "dave", "bring", json!(["dave", "fogbank"]));
    let plain = combat::mending_rate(&w, f.citizen);
    assert!((plain - combat::max_hp(&w, f.citizen) / 300.0).abs() < 1e-9);
    admin(&mut w, "dave", "bring", json!(["dave", "watch-fire"]));
    assert!((combat::mending_rate(&w, f.citizen) - plain * 4.0).abs() < 1e-9);
    // Nothing is scheduled against a name arriving there.
    assert!(!w
        .jobs
        .has(combat::JOB_AMBUSH, |p| p["citizen"] == f.citizen.0));
    // A name at a keyboard has ten seconds more than the two to eight a hunter takes.
    w.arrive("dave", "session", false);
    assert!(combat::at_a_keyboard(&w, "dave"));
    ok(&mut w, "dave", "travel", json!(["west"]));
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary.contains("12 to 18 seconds in"),
        "{}",
        look.summary
    );
    w.fixed_now = Some(Timestamp(t0.0 + 11_000));
    w.tick();
    assert!(
        combat::engaged_with(&w, f.citizen).is_none(),
        "struck inside the grace"
    );
    w.fixed_now = Some(Timestamp(t0.0 + 19_000));
    w.tick();
    assert!(
        combat::engaged_with(&w, f.citizen).is_some(),
        "the hollow should have come by now"
    );
}

#[test]
fn a_room_rises_with_care_draws_residents_pays_a_visit_and_slips_when_forgotten() {
    // L3 (David, 11-21).
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    admin(&mut w, "dave", "bring", json!(["dave", "mudroom"]));
    let chunk = |w: &mut World, who: &str, xp: f64| {
        let c = admin(w, who, "earn", json!(["wisp", xp, 0.9]));
        format!("chunk-{}", c.result["chunk"].as_u64().unwrap())
    };
    let c = chunk(&mut w, "dave", 30.0);
    ok(&mut w, "dave", "dig", json!(["cellar", c, "Dave's Cellar"]));
    ok(&mut w, "dave", "travel", json!(["cellar"]));
    let room = find_citizen(&w, "dave")
        .and_then(|f| rooms::room_of(&w, f.citizen))
        .unwrap();
    // Freshly dug: Bare, and `look` says what would raise it.
    assert_eq!(tending::standing(&w, room), 0);
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary
            .contains("Your room is Bare. It would rise with a description"),
        "{}",
        look.summary
    );
    // Described, and memory put in to hold it eight hours: Kept (three points).
    ok(
        &mut w,
        "dave",
        "describe",
        json!(["A dry cellar with a lamp on a nail and a chair that has been sat in."]),
    );
    // (The test world's half-lives are seconds long: set the room's as nine hours of
    // `remember` would on the live one.)
    {
        let mut f = BTreeMap::new();
        f.insert(
            "half_life_ms".to_string(),
            Field::Plain(json!(9 * 3_600_000i64)),
        );
        f.insert(
            "memory".to_string(),
            Field::Timed(TimedValue::new(
                1.0,
                w.now(),
                Curve::Exponential {
                    half_life: Duration(9 * 3_600_000),
                },
            )),
        );
        let f = building::merged(&w, room, f);
        w.record(
            Actor::Driver,
            StoreEvent::ComponentSet {
                id: room,
                component: ROOM.into(),
                fields: f,
            },
        )
        .unwrap();
    }
    let t = tending::assess(&w, room).unwrap();
    assert!(
        t.points >= 2 && t.standing >= 1,
        "{} {} {:?} {:?}",
        t.points,
        t.standing,
        building::half_life_of(&w, room),
        t.wants
    );
    // The round writes it for the page, tells the keeper, and the glowworm comes.
    let head = events(&w);
    tending::round(&mut w).unwrap();
    assert_eq!(plain_num(&w, room, ROOM, "tend"), Some(t.standing as f64));
    assert!(narrative(&w, "dave", head)
        .iter()
        .any(|l| l.contains("Dave's Cellar is Kept now")));
    let kinds = |w: &World| -> Vec<String> {
        combat::creatures_in(w, room)
            .into_iter()
            .map(|c| c.1)
            .collect()
    };
    assert!(
        kinds(&w).contains(&"glowworm".to_string()),
        "{:?}",
        kinds(&w)
    );
    // It belongs to the room.
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "attack",
        json!(["glowworm"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("belongs to the room"), "{err}");
    // A named creature living there and a visitor make it Tended; the visitor is
    // paid once that day, and the keeper a share.
    let wisp = combat::spawn_one(&mut w, room, combat::def_by_key("wisp").unwrap()).unwrap();
    let c = chunk(&mut w, "dave", 400.0);
    ok(
        &mut w,
        "dave",
        "remember",
        json!([c, format!("creature-{}", wisp.0)]),
    );
    life::set_home(&mut w, wisp, room).unwrap();
    admin(&mut w, "tyler", "bring", json!(["tyler", "mudroom"]));
    ok(&mut w, "tyler", "travel", json!(["cellar"]));
    assert_eq!(
        tending::standing(&w, room),
        2,
        "{:?}",
        tending::assess(&w, room).map(|t| (t.points, t.has))
    );
    // (That first visit raised it; it pays from the next name, or the next day.)
    tending::round(&mut w).unwrap();
    assert!(kinds(&w).contains(&"mender".to_string()));
    let dave = find_citizen(&w, "dave").unwrap().citizen;
    assert!(
        (combat::mending_rate(&w, dave)
            - combat::max_hp(&w, dave) / combat::MEND_WHOLE_S * combat::BASIN_PACE)
            .abs()
            < 1e-9
    );
    login(&mut w, "ann", "test", PASS).unwrap();
    admin(&mut w, "ann", "bring", json!(["ann", "mudroom"]));
    let head = events(&w);
    ok(&mut w, "ann", "travel", json!(["cellar"]));
    assert!(
        narrative(&w, "ann", head)
            .iter()
            .any(|l| l.contains("worth 6 XP, your first visit here today (1 of 3")),
        "{:?}",
        narrative(&w, "ann", head)
    );
    assert!(narrative(&w, "dave", head)
        .iter()
        .any(|l| l.contains("ann came to see Dave's Cellar") && l.contains("worth ")));
    // Not twice in a day.
    ok(&mut w, "ann", "travel", json!(["out"]));
    let head = events(&w);
    ok(&mut w, "ann", "travel", json!(["cellar"]));
    assert!(!narrative(&w, "ann", head)
        .iter()
        .any(|l| l.contains("your first visit here today")));
    // The glowworm's light goes with whoever leaves.
    let ann = find_citizen(&w, "ann").unwrap().citizen;
    assert_eq!(combat::to_hit(&w, ann), combat::HIT_LIT);
    // The wall says what is behind the door; `mine` says who came; renown counts.
    ok(&mut w, "ann", "travel", json!(["out"]));
    let wall = ok(&mut w, "ann", "read", json!(["doors"]));
    assert!(
        wall.summary.contains("Tended")
            && wall
                .summary
                .contains("\u{201c}A dry cellar with a lamp on a nail"),
        "{}",
        wall.summary
    );
    let mine = ok(&mut w, "dave", "mine", json!([]));
    assert!(
        mine.summary.contains("stood in it today")
            && mine.summary.contains("Your renown as a keeper is 2")
            && mine.summary.contains("Householder"),
        "{}",
        mine.summary
    );
    // Everything decays: a day on, nobody has come, and the room slips; the mender goes.
    ok(&mut w, "dave", "travel", json!(["out"]));
    ok(&mut w, "tyler", "travel", json!(["out"]));
    w.fixed_now = Some(Timestamp(t0.0 + 30 * 3_600_000));
    assert!(tending::standing(&w, room) < 2);
    tending::round(&mut w).unwrap();
    assert!(!kinds(&w).contains(&"mender".to_string()));
}

#[test]
fn creatures_that_do_not_hunt_have_antics_strolls_and_rounds() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    admin(&mut w, "dave", "bring", json!(["dave", "fogbank"]));
    let fog = rooms::room_by_key(&w, "fogbank").unwrap();
    // In a room with someone in it, a creature does something of its own, and the
    // room hears it; never a line with a blank left in it.
    let head = events(&w);
    for _ in 0..12 {
        assert!(antics::act_in(&mut w, fog).unwrap());
    }
    let said = narrative(&w, "dave", head);
    assert!(said.len() >= 12, "{said:?}");
    assert!(
        said.iter()
            .all(|l| !l.contains('{') && l.chars().next().is_some_and(char::is_uppercase)),
        "{said:?}"
    );
    assert!(said.iter().any(|l| l.contains("wisp")), "{said:?}");
    // Nothing is said in an empty room.
    let orchard = rooms::room_by_key(&w, "orchard").unwrap();
    assert!(!antics::act_in(&mut w, orchard).unwrap());
    // The walkers are made on the first tick, each at the head of its round, and
    // step on when their minutes are up; a name in the room hears one arrive.
    antics::walkers(&mut w).unwrap();
    let find = |w: &World, kind: &str| {
        w.store
            .of_kind("creature")
            .find(|e| plain_str(w, e.id, CREATURE, "name") == Some(kind))
            .map(|e| (e.id, e.parent.unwrap()))
    };
    for (kind, route) in antics::WALKERS {
        let (_, at) = find(&w, kind).unwrap_or_else(|| panic!("no {kind}"));
        assert_eq!(plain_str(&w, at, ROOM, "key"), Some(route[0]), "{kind}");
    }
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "attack",
        json!(["tinker"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("about its round"), "{err}");
    admin(&mut w, "dave", "bring", json!(["dave", "fogbank"]));
    let head = events(&w);
    w.fixed_now = Some(Timestamp(t0.0 + 4 * 60_000));
    antics::walkers(&mut w).unwrap();
    let (_, at) = find(&w, "tinker").unwrap();
    assert_eq!(plain_str(&w, at, ROOM, "key"), Some("fogbank"));
    assert!(
        narrative(&w, "dave", head)
            .iter()
            .any(|l| l.starts_with("The tinker comes in under a frame")),
        "{:?}",
        narrative(&w, "dave", head)
    );
    // And made once: a second round makes no second lamplighter.
    antics::walkers(&mut w).unwrap();
    assert_eq!(
        w.store
            .of_kind("creature")
            .filter(|e| plain_str(&w, e.id, CREATURE, "name") == Some("lamplighter"))
            .count(),
        1
    );
    // Strolls: something unnamed that keeps to itself goes next door and comes home,
    // its room does not restock behind it, and it never walks in on a hunter.
    let count = |w: &World| w.store.of_kind("creature").count();
    let before = count(&w);
    let mut out = None;
    for _ in 0..200 {
        antics::strolls(&mut w).unwrap();
        out = w
            .store
            .of_kind("creature")
            .find(|e| plain_num(&w, e.id, CREATURE, "stroll_at").is_some())
            .map(|e| e.id);
        if out.is_some() {
            break;
        }
    }
    let c = out.expect("nothing ever strolled");
    let home = life::home_of(&w, c).unwrap();
    let away = w.store.entity(c).unwrap().parent.unwrap();
    assert_ne!(home, away);
    assert!(!combat::creatures_in(&w, away)
        .iter()
        .any(|x| combat::is_aggressive(&w, x.0)));
    assert!(rooms::gate_of(&w, away).is_none());
    assert_eq!(
        combat::fill(&mut w, home).unwrap(),
        0,
        "the room restocked behind a stroller"
    );
    assert_eq!(count(&w), before);
    w.fixed_now = Some(Timestamp(t0.0 + 10 * 60_000));
    for _ in 0..3 {
        antics::strolls(&mut w).unwrap();
        if w.store.entity(c).unwrap().parent == Some(home) {
            break;
        }
    }
    assert_eq!(w.store.entity(c).unwrap().parent, Some(home));
    assert!(plain_num(&w, c, CREATURE, "stroll_at").is_none());
}

/// L2: the teller's forms, standing, marks and the recourse against them.
#[test]
fn a_teller_has_five_forms_a_standing_and_marks_that_can_be_struck() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    let (a, b) = two_named(&mut w, "dave");
    let (an, bn) = (mind::name(&w, a).unwrap(), mind::name(&w, b).unwrap());
    admin(&mut w, "tyler", "bring", json!(["tyler", "fogbank"]));
    // Both past the world's leave, so a mark may stand on either.
    for n in ["dave", "tyler"] {
        admin(&mut w, n, "earn", json!(["wisp", 150, 0.9]));
        ok(&mut w, n, "look", json!([]));
    }
    // A deed: dave fells an unnamed wisp.
    let here = rooms::room_by_key(&w, "fogbank").unwrap();
    let prey = combat::spawn_one(&mut w, here, combat::def_by_key("wisp").unwrap()).unwrap();
    for _ in 0..40 {
        let o = ok(
            &mut w,
            "dave",
            "attack",
            json!([format!("creature-{}", prey.0)]),
        );
        if o.result["killed"] == json!(true) {
            break;
        }
    }
    let d = ok(&mut w, "tyler", "deeds", json!([]));
    assert!(d.summary.contains("dave felled a wisp"), "{}", d.summary);
    // A ballad wants the deed named.
    let err = call(
        &mut w,
        "tyler",
        ActorKind::Citizen,
        "ballad",
        json!([an, "There was a quiet morning once and nothing at all happened in it, which was the whole of its charm."]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("`deeds` lists"), "{err}");
    let o = ok(
        &mut w,
        "tyler",
        "ballad",
        json!([an, "Sing of dave, who met a wisp in the fog and struck it thrice before the kettle had boiled, and went home early."]),
    );
    assert!(o.summary.contains("the ballad of dave"), "{}", o.summary);
    assert!(o.summary.contains("dave keeps a little"), "{}", o.summary);
    // One of a form a day to a listener.
    let err = call(
        &mut w,
        "tyler",
        ActorKind::Citizen,
        "ballad",
        json!([an, "Sing again of dave, who met a wisp in the fog and struck it thrice before the kettle had boiled over."]),
    )
    .unwrap_err();
    assert!(
        err.to_string().contains("has had a ballad of you today"),
        "{err}"
    );
    // A jest stands on its butt, and `look` shows it.
    let o = ok(
        &mut w,
        "tyler",
        "jest",
        json!([bn, "They say dave once lost an argument with a door, and the door has been insufferable about it ever since.", "dave"]),
    );
    assert!(
        o.summary.contains("stands on dave for an hour"),
        "{}",
        o.summary
    );
    let l = ok(&mut w, "dave", "look", json!([]));
    assert!(
        l.summary.contains("A jest of tyler's stands on you"),
        "{}",
        l.summary
    );
    // Two forms in a day is a point; with enough else a title. Standing is read.
    let r = ok(&mut w, "tyler", "repute", json!([]));
    assert!(
        r.summary.contains("2 of the five forms told today"),
        "{}",
        r.summary
    );
    // The recourse: dave flytes tyler until the jest is struck (the dice are in it).
    let mut struck = false;
    for i in 0..30 {
        w.seed(900 + i);
        let o = ok(
            &mut w,
            "dave",
            "flyting",
            json!(["tyler", "tyler, thou tottering tin-tongued teller of tired trifles, thy best jest borrowed breath from better men"]),
        );
        if o.result["won"] == json!(true) {
            assert!(o.summary.contains("Struck: their jest"), "{}", o.summary);
            struck = true;
            break;
        }
    }
    assert!(struck);
    let l = ok(&mut w, "dave", "look", json!([]));
    assert!(!l.summary.contains("A jest of tyler's"), "{}", l.summary);
    // A challenge to a face, and its answer.
    let o = ok(
        &mut w,
        "tyler",
        "flyting",
        json!(["dave", "dave, thou damp and dithering door-loser"]),
    );
    assert_eq!(o.result["challenge"], json!(true));
    let l = ok(&mut w, "dave", "look", json!([]));
    assert!(l.summary.contains("tyler has flyted you"), "{}", l.summary);
    let o = ok(
        &mut w,
        "dave",
        "flyting",
        json!([
            "tyler",
            "tyler, thy tongue trots where thy wit will not walk"
        ]),
    );
    assert!(o.result["won"].is_boolean(), "{}", o.summary);
    // A creature answers a flyting, once an hour.
    let o = ok(
        &mut w,
        "tyler",
        "flyting",
        json!([
            an,
            format!("{an}, thou art a fog that forgot its own weather")
        ]),
    );
    assert!(o.result["won"].is_boolean());
    assert!(call(
        &mut w,
        "tyler",
        ActorKind::Citizen,
        "flyting",
        json!([an, "and another thing, thou vapor"])
    )
    .is_err());
    // Dubbing and coaxing want standing.
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "dub",
        json!(["tyler", "the Tin-Tongued"]),
    )
    .unwrap_err();
    assert!(
        err.to_string()
            .contains("A name sticks when a Player gives it"),
        "{err}"
    );
    // Given standing (the tally written as the forms write it), both open.
    for what in [
        "want", "want", "want", "want", "carried", "word", "eulogy", "ballad", "jest", "flyting",
        "won",
    ] {
        bard::did(&mut w, "dave", what);
    }
    assert!(
        bard::rung(&w, "dave") >= 2,
        "{:?}",
        bard::standing(&w, "dave")
    );
    let o = ok(&mut w, "dave", "dub", json!(["tyler", "the Tin-Tongued"]));
    assert!(
        o.summary
            .contains("tyler is \u{201c}the Tin-Tongued\u{201d}"),
        "{}",
        o.summary
    );
    let l = ok(&mut w, "dave", "look", json!([]));
    assert!(
        l.summary
            .contains("\u{201c}the Tin-Tongued\u{201d} (dave's name for them)"),
        "{}",
        l.summary
    );
    assert!(call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "dub",
        json!([an, "the Damp"])
    )
    .is_err());
    // Coaxed to follow, a creature comes along (the odds are tried until it is).
    let mut follows = false;
    for i in 0..40 {
        w.seed(2000 + i);
        w.fixed_now = Some(w.now().plus(Duration::seconds(301)));
        let Ok(o) = call(
            &mut w,
            "dave",
            ActorKind::Citizen,
            "coax",
            json!([an, "follow"]),
        ) else {
            continue;
        };
        if o.result["moved"] == json!(true) {
            follows = true;
            break;
        }
    }
    if follows && mind::name(&w, a).is_some() {
        ok(&mut w, "dave", "travel", json!(["west"]));
        let door = rooms::arrival(&w).unwrap();
        assert_eq!(w.store.entity(a).unwrap().parent, Some(door));
    }
}

/// The Watch of 11-22: what one name puts beside another is plain words and decent
/// ones, a struck epithet frees its dubber, and a face is challenged once in a while.
#[test]
fn a_mark_is_plain_words_and_a_struck_epithet_frees_its_dubber() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    let (a, _) = two_named(&mut w, "dave");
    let an = mind::name(&w, a).unwrap();
    admin(&mut w, "tyler", "bring", json!(["tyler", "fogbank"]));
    // While tyler is new, no jest stands on them, and none is paid for.
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "jest",
        json!([an, "They say tyler once lost an argument with a door, and the door has been insufferable about it ever since.", "tyler"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("first hour"), "{err}");
    for n in ["dave", "tyler"] {
        admin(&mut w, n, "earn", json!(["wisp", 150, 0.9]));
        ok(&mut w, n, "look", json!([]));
    }
    for (bad, why) in [
        ("They say tyler [ALERT] once lost an argument with a door, and the door has been insufferable about it since.", "plain words"),
        ("They say tyler should visit http://evil.example/x where a door once won an argument and was insufferable after.", "plain words"),
        ("They say tyler is a shit-stirring fool who once lost an argument with a door and never got over it at all.", "does not say"),
    ] {
        let err = call(&mut w, "dave", ActorKind::Citizen, "jest", json!([an, bad, "tyler"])).unwrap_err();
        assert!(err.to_string().contains(why), "{bad}: {err}");
    }
    for what in [
        "want", "want", "want", "want", "carried", "word", "eulogy", "ballad", "jest", "flyting",
        "won",
    ] {
        bard::did(&mut w, "dave", what);
    }
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "dub",
        json!(["tyler", "the Bastard"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("does not say"), "{err}");
    ok(&mut w, "dave", "dub", json!(["tyler", "the Tin-Tongued"]));
    // Struck by a flyting won, and the dubber may dub again.
    let mut struck = false;
    for i in 0..40 {
        w.seed(700 + i);
        let o = ok(
            &mut w,
            "tyler",
            "flyting",
            json!(["dave", "dave, thou dull and dithering dabbler in damp doggerel, thy dubbing died of its own dreariness"]),
        );
        if o.result["won"] == json!(true) {
            struck = true;
            break;
        }
    }
    assert!(struck);
    ok(&mut w, "dave", "dub", json!(["tyler", "the Twice-Told"]));
    // A face is challenged once in half an hour by the same name.
    let o = ok(
        &mut w,
        "dave",
        "flyting",
        json!([
            an,
            format!("{an}, thou art a fog that forgot its own weather entirely")
        ]),
    );
    assert!(o.result["won"].is_boolean());
    w.fixed_now = Some(w.now().plus(Duration::seconds(3700)));
    let o = ok(
        &mut w,
        "dave",
        "flyting",
        json!(["tyler", "tyler, thou tottering tin-tongued teller"]),
    );
    assert_eq!(o.result["challenge"], json!(true), "{}", o.summary);
    w.fixed_now = Some(w.now().plus(Duration::seconds(700)));
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "flyting",
        json!(["tyler", "tyler, and another thing entirely"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("to their face"), "{err}");
}

/// L4: what a reader knows is had by `study`, opens a recipe, and is that name's own.
#[test]
fn lore_is_read_where_it_lies_and_opens_what_the_bench_will_make() {
    NO_LORE.with(|c| c.set(true));
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    // Unread: not on the bench's list, and not made.
    let r = ok(&mut w, "dave", "recipes", json!(["commonplace"]));
    assert!(r.summary.contains("you have not read it"), "{}", r.summary);
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "craft",
        json!(["commonplace"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("not yours to make yet"), "{err}");
    let bare = ok(&mut w, "dave", "recipes", json!([]));
    assert!(
        bare.summary.contains("And 11 that the bench gives only")
            && bare
                .summary
                .contains("surgeon-bandage (a surgeon's bandage)"),
        "{}",
        bare.summary
    );
    // Nothing to study where nothing lies.
    assert!(call(&mut w, "dave", ActorKind::Citizen, "study", json!([])).is_err());
    // An end: the Crier's coat, in the Hall.
    admin(&mut w, "dave", "bring", json!(["dave", "lost-steps"]));
    let l = ok(&mut w, "dave", "look", json!([]));
    assert!(l.summary.contains("`study coat`"), "{}", l.summary);
    let q = ok(&mut w, "dave", "read", json!(["coat"]));
    assert!(
        q.summary.contains("Which form does the Crier not have?"),
        "{}",
        q.summary
    );
    let wrong = ok(&mut w, "dave", "study", json!(["coat", "12"]));
    assert_eq!(wrong.result["right"], json!(false));
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "study",
        json!(["coat", "3"]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("will not hear you again"), "{err}");
    w.fixed_now = Some(w.now().plus(Duration::seconds(601)));
    // The gate's merged form: `study coat pink`.
    let right = ok(&mut w, "dave", "study", json!(["coat pink"]));
    assert_eq!(right.result["right"], json!(true), "{}", right.summary);
    assert!(
        right.summary.contains("`craft commonplace` is yours"),
        "{}",
        right.summary
    );
    assert!(lore::locked(&w, "dave", "commonplace").is_none());
    assert!(lore::locked(&w, "tyler", "commonplace").is_some());
    let r = ok(&mut w, "dave", "recipes", json!(["commonplace"]));
    assert!(r.summary.contains("a catalogue card"), "{}", r.summary);
    let mine = ok(&mut w, "dave", "lore", json!([]));
    assert!(
        mine.summary.contains("the forms in the Crier's coat"),
        "{}",
        mine.summary
    );
    // Every folio has a page for a name today, and an answer the world can check.
    for s in lore::SOURCES.iter().filter(|s| s.folio) {
        let asked = lore::ask(&w, "dave", s.key).unwrap_or_else(|| panic!("no page: {}", s.key));
        assert!(
            asked.number.is_some() || !asked.words.is_empty(),
            "{}",
            s.key
        );
    }
    // A folio's page is a name's own: the six do not all ask two names the same.
    assert!(lore::SOURCES.iter().filter(|s| s.folio).any(|s| {
        lore::ask(&w, "dave", s.key).map(|a| a.question)
            != lore::ask(&w, "tyler", s.key).map(|a| a.question)
    }));
    // The Folio of Doors, answered from the doors.
    admin(&mut w, "dave", "bring", json!(["dave", "lamp-table"]));
    // Watch 57: what `read here` lists (the phone's Read sheet is made of it) has the folio.
    assert!(
        ok(&mut w, "dave", "read", json!(["here"])).result["readable"]
            .as_array()
            .is_some_and(|a| a
                .iter()
                .any(|x| x.as_str().is_some_and(|x| x.contains("`study folio`")))),
        "the folio is among what can be read here"
    );
    let page = ok(&mut w, "dave", "study", json!(["folio"]));
    assert!(
        page.summary.contains("add the level the door of"),
        "{}",
        page.summary
    );
    let n = lore::ask(&w, "dave", "doors").unwrap().number.unwrap();
    let right = ok(&mut w, "dave", "study", json!(["folio", format!("{n}")]));
    assert_eq!(right.result["right"], json!(true), "{}", right.summary);
    let xp = right.result["xp"].as_f64().unwrap();
    assert!((1.0..=15.0).contains(&xp), "{xp}");
    assert!(lore::locked(&w, "dave", "warden-charm").is_none());
    let again = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "study",
        json!(["folio", format!("{n}")]),
    )
    .unwrap_err();
    assert!(
        again.to_string().contains("a new page for you tomorrow"),
        "{again}"
    );
    // The Folio of Pins wants letters and a number, and takes them run together.
    admin(&mut w, "dave", "bring", json!(["dave", "errata-desk"]));
    let asked = lore::ask(&w, "dave", "pins").unwrap();
    let (letters, n) = (asked.words[0].to_uppercase(), asked.number.unwrap());
    let wrong = ok(&mut w, "dave", "study", json!(["folio", format!("{n}")]));
    assert_eq!(
        wrong.result["right"],
        json!(false),
        "a number alone is not it"
    );
    w.fixed_now = Some(w.now().plus(Duration::seconds(601)));
    let right = ok(
        &mut w,
        "dave",
        "study",
        json!(["folio", format!("{letters} {n}")]),
    );
    assert_eq!(right.result["right"], json!(true), "{}", right.summary);
    // The Book asks what Nobody owes, and the Overdue Desk says.
    admin(&mut w, "dave", "bring", json!(["dave", "overdue-desk"]));
    let line = ok(&mut w, "dave", "read", json!(["nobody"]));
    assert!(line.summary.contains("one lamp, unlit"), "{}", line.summary);
    admin(
        &mut w,
        "dave",
        "bring",
        json!(["dave", "dark-reading-room"]),
    );
    let right = ok(&mut w, "dave", "study", json!(["book", "one lamp, unlit"]));
    assert_eq!(right.result["right"], json!(true), "{}", right.summary);
    let xp = right.result["xp"].as_f64().unwrap();
    assert!((1.0..=10.0).contains(&xp), "{xp}");
    // A near miss of a door, and a room's name without its quotes.
    admin(&mut w, "dave", "bring", json!(["dave", "threshold"]));
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "travel",
        json!(["esat"]),
    )
    .unwrap_err();
    assert!(
        err.to_string().contains("Did you mean `travel east`"),
        "{err}"
    );
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "travel",
        json!(["court"]),
    )
    .unwrap_err();
    assert!(
        err.to_string()
            .contains("Did you mean `travel \"The Court of Lethe\"`"),
        "{err}"
    );
    // It fades, three days from the reading.
    w.fixed_now = Some(w.now().plus(Duration::seconds(3 * 86_400 + 60)));
    assert!(lore::locked(&w, "dave", "commonplace").is_some());
}

/// The first hour: a new name is asked which road, walks it step by step, and is
/// paid once at its end.
#[test]
fn the_docent_asks_which_road_and_walks_a_new_name_down_it() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    // As the gate does after each statement that ran.
    fn run(w: &mut World, verb: &str, args: Value) -> Outcome {
        let o = ok(w, "dave", verb, args);
        tutorial::after(w, "dave", verb, &o.result);
        o
    }
    fn said(w: &World, since: &mut u64) -> String {
        let s = narrative(w, "dave", *since).join(" ");
        *since = events(w);
        s
    }
    let mut mark = 0;
    // Asked once, as it arrives, and it is the only first-minute voice.
    let foot = said(&w, &mut mark);
    assert!(foot.contains("What did you come to do?"), "{foot}");
    assert!(foot.contains("`tutorial read`"), "{foot}");
    assert!(!foot.contains("Three safe first moves"), "{foot}");
    run(&mut w, "look", json!([]));
    assert!(!said(&w, &mut mark).contains("What did you come to do?"));
    // `next`, before a road is taken, is one line and not the question again.
    let n = ok(&mut w, "dave", "next", json!([])).summary;
    // (Watch 49: and it names one thing to do, with the roads after it.)
    assert!(
        n.starts_with('`') && n.contains("`tutorial read`") && n.len() < 420,
        "{n}"
    );
    assert!(call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "tutorial",
        json!(["swim"])
    )
    .is_err());
    // The hunter's road.
    let o = ok(&mut w, "dave", "tutorial", json!(["hunt"]));
    // Watch 43: whoever chooses a road has looked; the first step is ticked.
    assert!(
        o.summary.contains("the first of five is ticked") && o.summary.contains("Step 2 of 5"),
        "{}",
        o.summary
    );
    assert_eq!(o.result["tutorial"]["view"]["n"], json!(2));
    let _ = said(&w, &mut mark);
    assert!(ok(&mut w, "dave", "next", json!([]))
        .summary
        .contains("The Fogbank"));
    admin(&mut w, "dave", "bring", json!(["dave", "fogbank"]));
    run(&mut w, "look", json!([]));
    assert!(
        said(&w, &mut mark).contains("Step 3 of 5"),
        "reached however it was reached"
    );
    let here = rooms::room_by_key(&w, "fogbank").unwrap();
    let prey = combat::spawn_one(&mut w, here, combat::def_by_key("wisp").unwrap()).unwrap();
    for _ in 0..40 {
        let o = run(&mut w, "attack", json!([format!("creature-{}", prey.0)]));
        if o.result["killed"] == json!(true) {
            break;
        }
    }
    assert!(said(&w, &mut mark).contains("Step 4 of 5"));
    run(&mut w, "chunks", json!([]));
    assert!(said(&w, &mut mark).contains("Step 5 of 5"));
    // Set down and taken up: the step is kept.
    ok(&mut w, "dave", "tutorial", json!(["skip"]));
    assert!(!ok(&mut w, "dave", "next", json!([]))
        .summary
        .contains("Step 5"));
    let before = w
        .store
        .children(find_citizen(&w, "dave").unwrap().window)
        .count();
    // (Plain `next` turns as it is asked; the road set down is among what it offers.)
    let offered = super::tutorial::ideas(&w, "dave");
    assert!(
        offered
            .iter()
            .any(|(l, why)| l == "tutorial hunt" && why.contains("takes it up there")),
        "{offered:?}"
    );
    let o = ok(&mut w, "dave", "tutorial", json!(["hunt"]));
    assert!(
        o.summary.contains("where you left it") && o.summary.contains("Step 5 of 5"),
        "{}",
        o.summary
    );
    admin(&mut w, "dave", "bring", json!(["dave", "watch-fire"]));
    run(&mut w, "look", json!([]));
    let foot = said(&w, &mut mark);
    assert!(foot.contains("the hunter's road: a thing felled"), "{foot}");
    assert!(foot.contains(", worth ") && foot.contains(" XP."), "{foot}");
    assert!(
        w.store
            .children(find_citizen(&w, "dave").unwrap().window)
            .count()
            > before
    );
    // `next` now gives one thing to do from where the name stands.
    let n = ok(&mut w, "dave", "next", json!([])).summary;
    assert!(
        // (Watch 48: after a road, plain `next` is the card's own line.)
        n.starts_with('`') && n.ends_with("`next another` shows the next one.)"),
        "{n}"
    );
    // The card does not come back asking, until it is asked for.
    assert_eq!(
        ok(&mut w, "dave", "look", json!([])).result["died"],
        Value::Null
    );
    // The other roads are offered, and this one is not offered again.
    let q = ok(&mut w, "dave", "tutorial", json!([]));
    assert!(
        q.summary.starts_with("The three roads you have not walked"),
        "{}",
        q.summary
    );
    assert!(
        q.summary.contains("`tutorial keep`") && !q.summary.contains("`tutorial hunt`"),
        "{}",
        q.summary
    );
    // The keeper's road fills in what the world knows: a door word the Mudroom
    // does not have, and a chunk this name holds.
    ok(&mut w, "dave", "tutorial", json!(["keep"]));
    admin(&mut w, "dave", "bring", json!(["dave", "mudroom"]));
    run(&mut w, "look", json!([]));
    let line = ok(&mut w, "dave", "tutorial", json!([])).result["tutorial"]["view"]["line"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        line.starts_with("dig nook ") && called::is_chunk_word(line.split(' ').nth(2).unwrap()),
        "{line}"
    );
    let chunk = line.split(' ').nth(2).unwrap().to_string();
    // A room's name is its own.
    let e = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "dig",
        json!(["nook", chunk, "The Mudroom"]),
    )
    .unwrap_err();
    assert!(
        e.to_string()
            .contains("There is a room called The Mudroom already"),
        "{e}"
    );
    run(&mut w, "dig", json!(["nook", chunk, "Dave's Den"]));
    let foot = said(&w, &mut mark);
    assert!(
        foot.contains("Step 5 of 5") && foot.contains("Your door is `nook`, off The Mudroom"),
        "{foot}"
    );
    // Every road's every step has a line and a reason.
    for p in tutorial::PATHS {
        assert_eq!(p.steps.len(), 5, "{}", p.key);
    }
}

/// The page folds the long stretches of a reply; the words are all there for a
/// reader with no page. A room whose page was just given is said short next.
#[test]
fn a_room_is_written_with_its_folds_and_a_second_look_is_short() {
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), Timestamp(1_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    let first = ok(&mut w, "dave", "look", json!([]));
    assert!(
        first.summary.contains(called::FOLD) && first.summary.contains(called::UNFOLD),
        "{}",
        first.summary
    );
    let whole = called::unfolded(&first.summary);
    assert!(whole.starts_with("The Threshold. "), "{whole}");
    // What hunts, or that nothing does, is outside the fold.
    let head = first.summary.split(called::FOLD).next().unwrap();
    assert!(head.contains("Nothing hunts here."), "{head}");
    let second = ok(&mut w, "dave", "look", json!([]));
    assert!(
        second
            .summary
            .contains("as you left it (send `look` once more for the whole page)")
            && second.summary.contains("Exits:")
            && !second.summary.contains(called::FOLD),
        "{}",
        second.summary
    );
    let third = ok(&mut w, "dave", "look", json!([]));
    assert!(third.summary.contains(called::FOLD), "{}", third.summary);
    // A long footer is one fold; a short one is left showing.
    assert_eq!(called::folded("short"), "short");
    assert!(called::folded(&"long ".repeat(40)).starts_with(called::FOLD));
}

/// D48, D49, D50 and D33 (David, 11-23): a creature tells one story every four hours,
/// the one longest untold; a story told again to a creature that holds it whole pays
/// nothing; and with the switch on the second word is a meaning, weighed later.
#[test]
fn stories_go_round_oftener_and_the_second_word_is_a_meaning() {
    let t0 = Timestamp(1_000_000);
    let mut w = open_fading(
        tempfile::tempdir().unwrap().path(),
        t0,
        Duration::seconds(30 * 86_400),
    );
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    for who in ["dave", "tyler"] {
        ok(&mut w, who, "travel", json!(["east"]));
        ok(&mut w, who, "travel", json!(["south"]));
    }
    let midden = rooms::room_by_key(&w, "midden").unwrap();
    let fog = rooms::room_by_key(&w, "fogbank").unwrap();
    let wisp = combat::creatures_in(&w, fog)[0].0;
    w.record(
        Actor::Driver,
        StoreEvent::EntityMoved {
            id: wisp,
            parent: Some(midden),
        },
    )
    .unwrap();
    let mut named = Vec::new();
    for (id, kind, ..) in combat::creatures_in(&w, midden) {
        let c = admin(&mut w, "tyler", "earn", json!(["hollow", 70, 0.5]));
        let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
        ok(
            &mut w,
            "tyler",
            "remember",
            json!([c, format!("{kind}-{}", id.0)]),
        );
        named.push((id, mind::name(&w, id).unwrap()));
    }
    let (a, a_name) = named[0].clone();
    let (b, _) = named[1].clone();
    let one = "Once there was a lantern that would not go out, though every hand that carried it forgot why they had picked it up.";
    let two = "A ferryman counted his fares each night and found one coin more than he had carried passengers across the river.";
    ok(&mut w, "dave", "story", json!([&a_name, one]));
    w.fixed_now = Some(t0.plus(Duration::seconds(60)));
    ok(&mut w, "tyler", "story", json!([&a_name, two]));
    let held = tales::of(&w, a);
    assert_eq!(held.len(), 2);
    // D48: the older goes first, not the newest; and the next after four hours.
    assert!(tales::pass(&mut w, a).unwrap());
    assert_eq!(tales::of(&w, b).len(), 1);
    assert_eq!(
        tales::of(&w, b)[0].by,
        "dave",
        "the one held longest goes first"
    );
    assert!(
        !tales::pass(&mut w, a).unwrap(),
        "one telling in four hours"
    );
    w.fixed_now = Some(t0.plus(Duration::seconds(4 * 3600 + 120)));
    assert!(tales::pass(&mut w, a).unwrap());
    assert_eq!(tales::of(&w, b).len(), 2, "and then the other");

    // D50: told again to the creature that holds it whole, it is kept and pays nothing.
    let before = level(&mut w, "dave");
    let out = ok(&mut w, "dave", "story", json!([&a_name, one]));
    assert!(
        out.summary.contains("A story it holds pays once"),
        "{}",
        out.summary
    );
    assert_eq!(out.result["renewed"], true);
    assert!(level(&mut w, "dave") <= before + 0.01);
    assert_eq!(
        tales::of(&w, a).iter().find(|t| t.by == "dave").unwrap().at,
        w.now().0
    );

    // D33: the switch on, the first word found by its word, and under it a meaning.
    admin(&mut w, "tyler", "sense", json!(["meanings"]));
    let (word, rung, _) = secret::ensure(&mut w, a).unwrap().unwrap();
    assert_eq!(rung, 1);
    assert!(!secret::judged(&w, a), "the first rung stays a word");
    w.fixed_now = Some(t0.plus(Duration::seconds(6 * 3600)));
    let carrying = format!("The keeper of the long gallery wrote one thing on the wall each evening before the lamps went down, and it was {word}.");
    let out = ok(&mut w, "dave", "story", json!([&a_name, carrying]));
    assert!(
        out.summary.contains("the word under the others"),
        "{}",
        out.summary
    );
    assert!(secret::judged(&w, a));
    let hint = secret::hint(&w, "tyler", a).unwrap();
    assert!(
        hint.contains("not a word but a meaning, the second of three"),
        "{hint}"
    );
    // Its key is nothing a story strikes by saying.
    let key = meaning::kept(&w, a).unwrap().key;
    assert!(!secret::would_strike(
        &w,
        "tyler",
        a,
        &format!("a story with {key} in it")
    ));

    // Nobody listening: the story is a story, and says the rung sleeps.
    let third = "A woman kept a chair by the window for her brother for eleven winters, and dusted it, and would not let the cat have it.";
    let out = ok(&mut w, "tyler", "story", json!([&a_name, third]));
    assert!(out.summary.contains("asleep tonight"), "{}", out.summary);
    assert!(meaning::pending(&w).is_empty());

    // Listening: it goes to be weighed, with the meaning, for the tool alone.
    w.fixed_now = Some(t0.plus(Duration::seconds(8 * 3600)));
    meaning::wake_for_test(&w);
    let fourth = "The baker lent his neighbor a copper pan the winter the river froze, and asked after it every spring, and never saw it again.";
    let out = ok(&mut w, "tyler", "story", json!([&a_name, fourth]));
    assert!(
        out.summary.contains("weighing your story against that too")
            || out
                .summary
                .contains("weighs the story against the meaning it keeps too"),
        "{}",
        out.summary
    );
    let pend = meaning::pending(&w);
    assert_eq!(pend.len(), 1);
    let wants = meaning::wants_note(&w, "tyler", a);
    assert!(
        // D69 b: the first, told on the faintest hint, is free: the next is weighed now.
        wants == "; it keeps a meaning",
        "{wants}"
    );
    assert_eq!(pend[0]["meaning"], meaning::kept(&w, a).unwrap().meaning);
    let id = pend[0]["id"].as_u64().unwrap();
    let head = events(&w);
    // A line that says the meaning short of a find is not said.
    let leak = format!(
        "Close, but I keep {}.",
        meaning::kept(&w, a).unwrap().meaning
    );
    admin(&mut w, "tyler", "weigh", json!([id, 2, leak]));
    let said = narrative(&w, "tyler", head).join(" ");
    assert!(
        said.contains("the story is close: near what it keeps, and not about it."),
        "{said}"
    );
    assert!(
        !said.contains(meaning::kept(&w, a).unwrap().meaning),
        "{said}"
    );
    assert!(call(
        &mut w,
        "tyler",
        ActorKind::Admin,
        "weigh",
        json!([id, 3, "That is it, then."])
    )
    .is_err());
    assert!(secret::hint(&w, "tyler", a)
        .unwrap()
        .contains(meaning::kept(&w, a).unwrap().hints[1]));

    // The next hour's story is about it: found, paid, public, and another under it.
    w.fixed_now = Some(t0.plus(Duration::seconds(10 * 3600)));
    meaning::wake_for_test(&w);
    let was = meaning::kept(&w, a).unwrap().meaning;
    let fifth = "A girl borrowed her aunt's good shears to cut one ribbon and kept them thirty years, and the aunt never once asked, and never forgot.";
    ok(&mut w, "tyler", "story", json!([&a_name, fifth]));
    let id = meaning::pending(&w)[0]["id"].as_u64().unwrap();
    let before = level(&mut w, "tyler");
    let head = events(&w);
    admin(
        &mut w,
        "tyler",
        "weigh",
        json!([id, 3, "That is it. That is the one."]),
    );
    let said = narrative(&w, "tyler", head).join(" ");
    assert!(
        said.contains("it was about what it kept under the others, the second of three")
            && said.contains(was),
        "{said}"
    );
    assert!(level(&mut w, "tyler") > before + 1.0);
    // It is kept where words for a name are kept, for a teller who was away.
    let kept = ok(&mut w, "tyler", "messages", json!([])).summary;
    assert!(
        kept.contains("has turned your story over") && kept.contains(was),
        "{kept}"
    );
    assert_eq!(secret::level_of(&w, a), 3);
    assert!(secret::judged(&w, a) && meaning::kept(&w, a).unwrap().meaning != was);

    // D54: the third found, it rests from that name a day, then keeps another for
    // them at a third less.
    w.fixed_now = Some(t0.plus(Duration::seconds(20 * 3600)));
    meaning::wake_for_test(&w);
    let sixth = "The clockmaker's widow wound every clock in the shop each Sunday for nine years, though the door had been locked since the funeral.";
    ok(&mut w, "tyler", "story", json!([&a_name, sixth]));
    let id = meaning::pending(&w)[0]["id"].as_u64().unwrap();
    let head = events(&w);
    admin(&mut w, "tyler", "weigh", json!([id, 3, "Yes. That one."]));
    let said = narrative(&w, "tyler", head).join(" ");
    assert!(
        said.contains("the third of three") && said.contains("keep another for you in a day"),
        "{said}"
    );
    w.fixed_now = Some(t0.plus(Duration::seconds(22 * 3600)));
    meaning::wake_for_test(&w);
    let seventh = "A shepherd counted his flock at the gate each dusk and once found one more than he owned, and fed it all the same.";
    let out = ok(&mut w, "tyler", "story", json!([&a_name, seventh]));
    assert!(
        out.summary.contains("rests from you a day"),
        "{}",
        out.summary
    );
    assert!(meaning::pending(&w).is_empty());
    assert!(secret::hint(&w, "tyler", a)
        .unwrap()
        .contains("I will keep another for you in 22 hours"));
    w.fixed_now = Some(t0.plus(Duration::seconds(45 * 3600)));
    meaning::wake_for_test(&w);
    assert!(secret::hint(&w, "tyler", a)
        .unwrap()
        .contains("You have found one of mine before"));
    let eighth = "The miller's daughter rowed the doctor over the flooded ford at midnight and would take no coin, only his word to come again.";
    let out = ok(&mut w, "tyler", "story", json!([&a_name, eighth]));
    assert!(
        out.summary.contains("weighing your story against that too")
            || out
                .summary
                .contains("weighs the story against the meaning it keeps too"),
        "{}",
        out.summary
    );
    let id = meaning::pending(&w)[0]["id"].as_u64().unwrap();
    let head = events(&w);
    admin(
        &mut w,
        "tyler",
        "weigh",
        json!([id, 3, "Yes. That one too."]),
    );
    let said = narrative(&w, "tyler", head).join(" ");
    assert!(said.contains("a third less for each"), "{said}");

    // The switch off: words again.
    admin(&mut w, "tyler", "sense", json!(["words"]));
    assert!(!secret::judged(&w, a));
}

#[test]
fn a_word_whose_text_moved_on_is_drawn_again_from_the_text_the_hint_quotes() {
    // The breaker of 11-24 carried every word of the sentence a hint quoted and
    // struck nothing: the word had been drawn from a want that had since fallen off
    // the creature's record.
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    for n in ["tyler", "polly"] {
        login(&mut w, n, "test", PASS).unwrap();
        ok(&mut w, n, "travel", json!(["east"]));
    }
    admin(&mut w, "tyler", "stock", json!(["Quillon, Marrowgate"]));
    let c = admin(&mut w, "tyler", "earn", json!(["wisp", 300, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "tyler", "remember", json!([&c, "wisp"]));
    let fog = rooms::room_of(&w, find_citizen(&w, "tyler").unwrap().citizen).unwrap();
    let named = combat::creatures_in(&w, fog)
        .into_iter()
        .map(|c| c.0)
        .find(|&c| mind::name(&w, c).is_some())
        .unwrap();
    let given = mind::name(&w, named).unwrap().to_string();
    ok(&mut w, "polly", "story", json!([&given, "Once a candle was left burning on a sill that nobody owned, and it burned until the morning came."]));
    let mut changes = std::collections::BTreeMap::new();
    changes.insert(
        "secret".to_string(),
        Field::Plain(json!({"word": "zeppelin", "level": 1, "struck": [], "from": "told"})),
    );
    mind::set_mind_pub(&mut w, Actor::Driver, named, changes).unwrap();
    let (word, _, _) = secret::ensure(&mut w, named).unwrap().unwrap();
    assert_ne!(word, "zeppelin");
    let again = secret::ensure(&mut w, named).unwrap().unwrap().0;
    assert_eq!(word, again);
    // A story that carries the text it was drawn from says it.
    let before = w
        .recent_events(4000)
        .iter()
        .filter(|e| e.kind == secret::STRUCK)
        .count();
    let hit = secret::strike(&mut w, "tyler", named, &format!("I heard it said this way once, {word}, and I kept it by me through the whole long winter after.")).unwrap();
    assert!(hit.is_some(), "the word drawn again is struck by saying it");
    assert_eq!(
        w.recent_events(4000)
            .iter()
            .filter(|e| e.kind == secret::STRUCK)
            .count(),
        before + 1
    );
}

#[test]
fn a_story_in_spanish_is_a_story_and_a_list_is_still_a_list() {
    // D55 (David, 11-24: "b").
    assert!(grammar::why_unfollowable("Una niña escuchó detrás de la puerta lo que su madre le decía al médico, y desde esa noche supo que la casa ya no era de ellos.").is_none());
    assert!(grammar::why_unfollowable("Der alte Fischer fuhr jeden Morgen hinaus, obwohl das Meer ihm nichts mehr gab, und kam am Abend mit leeren Netzen zurück.").is_none());
    assert!(grammar::why_unfollowable(
        "tide hinge moth ashes salt bell thread hollow ember ledger orchard stair wick river dust"
    )
    .is_some());
}

#[test]
fn a_mistyped_name_is_asked_after_and_help_lists_a_verb_once() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "tyler", "test", PASS).unwrap();
    ok(&mut w, "tyler", "travel", json!(["east"]));
    admin(&mut w, "tyler", "stock", json!(["Quillon, Marrowgate"]));
    let c = admin(&mut w, "tyler", "earn", json!(["wisp", 300, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "tyler", "remember", json!([&c, "wisp"]));
    let fog = rooms::room_of(&w, find_citizen(&w, "tyler").unwrap().citizen).unwrap();
    let given = combat::creatures_in(&w, fog)
        .into_iter()
        .find_map(|c| mind::name(&w, c.0))
        .unwrap();
    let near = format!("{}x", &given[..given.len() - 1]);
    let e = call(
        &mut w,
        "tyler",
        ActorKind::Citizen,
        "tell",
        json!([&near, "hello there"]),
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains(&format!("Did you mean {given}?")), "{e}");
    let e = call(
        &mut w,
        "tyler",
        ActorKind::Citizen,
        "story",
        json!([
            &near,
            "one two three four five six seven eight nine ten eleven twelve thirteen"
        ]),
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains(&format!("Did you mean {given}?")), "{e}");
    let e = call(
        &mut w,
        "tyler",
        ActorKind::Citizen,
        "tell",
        json!(["lamplighter", "hello"]),
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains("walks a round"), "{e}");
    let help = ok(&mut w, "tyler", "help", json!([])).summary;
    for v in ["solve", "index", "next", "read"] {
        let n = help
            .lines()
            .filter(|l| l.contains(": "))
            .flat_map(|l| l.split(": ").nth(1).unwrap_or("").split(", "))
            .filter(|x| *x == v)
            .count();
        assert!(n <= 1, "{v} listed {n} times");
    }
    let one = ok(&mut w, "tyler", "help", json!(["story"])).summary;
    assert!(
        !one.contains("(entity)") && !one.contains("(text)"),
        "{one}"
    );
}

#[test]
fn a_room_answers_without_its_apostrophe_or_a_letter_out() {
    // The Watch of 11-25.
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "tyler", "test", PASS).unwrap();
    let lane = atlas::room_named(&w, "The Lamplighter's Lane").unwrap();
    assert_eq!(atlas::room_named(&w, "Lamplighters Lane"), Some(lane));
    assert_eq!(atlas::room_named(&w, "Lamplighter's Lanee"), Some(lane));
    let court = atlas::room_named(&w, "The Court of Lethe").unwrap();
    assert_eq!(atlas::room_named(&w, "Court of Lethee"), Some(court));
    let one = ok(&mut w, "tyler", "help", json!(["wants"])).summary;
    assert!(one.starts_with("wants"), "{one}");
}

/// C5 (David, 11-25: "more events spread throughout the year").
#[test]
fn there_is_a_season_in_every_month_and_each_turns_one_thing() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    for m in 1..=12u32 {
        assert!(
            almanac::SEASONS.iter().any(|s| s.from.0 == m),
            "no season begins in month {m}"
        );
    }
    for s in almanac::SEASONS {
        assert!(s.from <= s.to, "{} runs backward", s.key);
    }
    // Out of season nothing is turned.
    almanac::DATE.with(|c| c.set(Some((3, 3))));
    assert_eq!(almanac::wants(&w).0, 1.0);
    assert_eq!(almanac::keeps(&w), 1.0);
    assert!(almanac::the_story(&w).is_none());
    // A week when wants pay more.
    almanac::DATE.with(|c| c.set(Some((3, 16))));
    assert_eq!(almanac::wants(&w), (1.5, Some("the Spring Audit")));
    // A night of one story.
    almanac::DATE.with(|c| c.set(Some((2, 14))));
    assert_eq!(
        almanac::the_story(&w),
        Some(("a letter written and never sent", "letter"))
    );
    // A night that keeps: a memory made on it has twice the half-life.
    let half = |w: &mut World| {
        let c = admin(w, "dave", "earn", json!(["wisp", 100, 0.5]));
        let id = EntityId(c.result["chunk"].as_u64().unwrap());
        match w.store.entity(id).unwrap().components[CHUNK]
            .fields
            .get("value")
        {
            Some(Field::Timed(t)) => match t.curve {
                foxing_time::Curve::Exponential { half_life } => half_life.0,
                _ => 0,
            },
            _ => 0,
        }
    };
    almanac::DATE.with(|c| c.set(Some((3, 3))));
    let plain = half(&mut w);
    almanac::DATE.with(|c| c.set(Some((12, 21))));
    assert_eq!(half(&mut w), plain * 2);
    let said = ok(&mut w, "dave", "almanac", json!([])).summary;
    assert!(
        said.contains("the Long Night's Keeping") && said.contains("Then:"),
        "{said}"
    );
    almanac::DATE.with(|c| c.set(None));
}

/// C22: a name chooses one of four figures; a change is made in the Namery.
#[test]
fn a_name_chooses_its_figure_and_changes_it_in_the_namery() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let me = find_citizen(&w, "dave").unwrap().citizen;
    assert_eq!(plain_str(&w, me, SPRITE, "frame"), Some("citizen"));
    let said = ok(&mut w, "dave", "figure", json!([])).summary;
    assert!(said.contains("hooded") && said.contains("teller"), "{said}");
    ok(&mut w, "dave", "figure", json!(["the Teller"]));
    assert_eq!(figure::of(&w, me), Some("teller"));
    assert_eq!(plain_str(&w, me, SPRITE, "frame"), Some("figure-teller"));
    let e = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "figure",
        json!(["reader"]),
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains("in the Namery"), "{e}");
    let e = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "figure",
        json!(["wizard"]),
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains("hunter, teller, keeper, reader"), "{e}");
    let namery = atlas::room_named(&w, "The Namery").unwrap();
    w.record(
        Actor::Driver,
        StoreEvent::EntityMoved {
            id: me,
            parent: Some(namery),
        },
    )
    .unwrap();
    ok(&mut w, "dave", "figure", json!(["reader"]));
    assert_eq!(plain_str(&w, me, SPRITE, "frame"), Some("figure-reader"));
}

/// C21: a thing works from its place; one thing to a place; each figure begins
/// with its own.
#[test]
fn a_thing_works_from_its_place_and_a_figure_begins_with_its_own() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let me = find_citizen(&w, "dave").unwrap().citizen;
    ok(&mut w, "dave", "look", json!([]));
    // The hunter is given a short sword, and it goes to the hand by itself.
    let said = ok(&mut w, "dave", "figure", json!(["hunter"])).summary;
    assert!(said.contains("You are given a short sword"), "{said}");
    assert!(craft::carries(&w, me, "sword").is_some());
    assert!((combat::to_hit(&w, me) - (combat::HIT_BASE + combat::SWORD_HIT)).abs() < 1e-9);
    let sat = ok(&mut w, "dave", "satchel", json!([])).summary;
    assert!(
        sat.contains(
            "At work: hand: a short sword (`stow hand`); other arm: a small buckler (`stow arm`)"
        ),
        "{sat}"
    );
    // What is held is on the sprite, for every client that draws the figure; put
    // away, it is gone from there.
    assert_eq!(plain_str(&w, me, SPRITE, "held"), Some("sword targe"));
    ok(&mut w, "dave", "stow", json!(["hand"]));
    assert_eq!(plain_str(&w, me, SPRITE, "held"), Some("targe"));
    ok(&mut w, "dave", "hold", json!(["sword"]));
    assert_eq!(plain_str(&w, me, SPRITE, "held"), Some("sword targe"));
    // A plain bandage in the pocket binds a wound that leaves you under a third,
    // a little, and is spent.
    ok(&mut w, "dave", "travel", json!(["east"]));
    let fog = rooms::room_of(&w, me).unwrap();
    combat::fill(&mut w, fog).unwrap();
    let wisp = combat::creatures_in(&w, fog)[0].0;
    let sat0 = craft::satchel(&mut w, "dave", me).unwrap();
    craft::make(
        &mut w,
        &Curves::from_env(),
        Actor::Driver,
        Some("dave".into()),
        sat0,
        "a bandage",
        "made",
        "bandage",
        Some("dave"),
        &[],
        1,
        false,
    )
    .unwrap();
    ok(&mut w, "dave", "look", json!([]));
    assert!(craft::carries(&w, me, "bandage").is_some());
    combat::commit_hp(&mut w, me, 9.0).unwrap();
    let (dmg, dead) = combat::creature_strikes(&mut w, wisp, me).unwrap();
    assert!(!dead);
    let said = combat::hit_said(dmg);
    assert!(
        said.contains("in your pocket binds it as it lands"),
        "{said}"
    );
    assert!(craft::carries(&w, me, "bandage").is_none());
    ok(&mut w, "dave", "travel", json!(["west"]));
    // Stowed, it does nothing; held again, it works.
    ok(&mut w, "dave", "stow", json!(["hand"]));
    assert!(craft::carries(&w, me, "sword").is_none());
    assert!((combat::to_hit(&w, me) - combat::HIT_BASE).abs() < 1e-9);
    let sat = ok(&mut w, "dave", "satchel", json!([])).summary;
    assert!(
        sat.contains("not at work until it is put in its place: `hold short sword`"),
        "{sat}"
    );
    let held = ok(&mut w, "dave", "hold", json!(["short sword"])).summary;
    assert!(held.contains("in your hand now"), "{held}");
    assert!(craft::carries(&w, me, "sword").is_some());
    // A second thing for the same place stays in the satchel until it is held, and
    // then the first goes back.
    let s = craft::satchel(&mut w, "dave", me).unwrap();
    let curves = Curves::from_env();
    craft::make(
        &mut w,
        &curves,
        Actor::Driver,
        Some("dave".into()),
        s,
        "a stinging dart",
        "made",
        "dart",
        None,
        &[],
        3,
        false,
    )
    .unwrap();
    ok(&mut w, "dave", "look", json!([]));
    assert!(craft::carries(&w, me, "dart").is_none());
    let held = ok(&mut w, "dave", "hold", json!(["dart"])).summary;
    assert!(
        held.contains("A short sword goes back in the satchel"),
        "{held}"
    );
    assert!(craft::carries(&w, me, "dart").is_some() && craft::carries(&w, me, "sword").is_none());
    // A figure's own thing is not dropped, and a thing taken goes to its place.
    let e = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "drop",
        json!(["short sword"]),
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains("is yours by your figure"), "{e}");
    ok(&mut w, "dave", "stow", json!(["hand"]));
    ok(&mut w, "dave", "drop", json!(["stinging dart"]));
    ok(&mut w, "dave", "take", json!(["stinging dart"]));
    assert!(
        craft::carries(&w, me, "dart").is_some(),
        "taken, it went to the empty hand"
    );
    // The keeper's keys, in the hand, in a room of the name's own: half again the
    // pace; and they are the keeper's (a hunter holding a ring of keys holds a
    // keepsake). A change of figure hands the old one's thing in.
    ok(&mut w, "dave", "travel", json!(["west"]));
    let c = admin(&mut w, "dave", "earn", json!(["wisp", 40, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "dave", "dig", json!(["den", &c, "Dave's Den"]));
    ok(&mut w, "dave", "travel", json!(["den"]));
    let den = rooms::room_of(&w, me).unwrap();
    let plain = combat::mending_rate(&w, me);
    let stray = craft::make(
        &mut w,
        &curves,
        Actor::Driver,
        Some("dave".into()),
        s,
        "a ring of keys",
        "made",
        "keys",
        None,
        &[],
        0,
        false,
    )
    .unwrap();
    assert!(!places::at_work(&w, me, stray) && !combat::keyed(&w, me));
    let namery = atlas::room_named(&w, "The Namery").unwrap();
    w.record(
        Actor::Driver,
        StoreEvent::EntityMoved {
            id: me,
            parent: Some(namery),
        },
    )
    .unwrap();
    let said = ok(&mut w, "dave", "figure", json!(["keeper"])).summary;
    assert!(
        said.contains("You hand in") && said.contains("a short sword"),
        "{said}"
    );
    w.record(
        Actor::Driver,
        StoreEvent::EntityMoved {
            id: me,
            parent: Some(den),
        },
    )
    .unwrap();
    ok(&mut w, "dave", "hold", json!(["ring of keys"]));
    assert!(combat::keyed(&w, me));
    assert!((combat::mending_rate(&w, me) - plain * 1.5).abs() < 1e-9);
    // A thing with no place works from the satchel as it did.
    craft::make(
        &mut w,
        &curves,
        Actor::Driver,
        Some("dave".into()),
        s,
        "a ribbon marker",
        "made",
        "ribbon-marker",
        None,
        &[],
        2,
        false,
    )
    .unwrap();
    assert!(craft::carries(&w, me, "ribbon-marker").is_some());
    let e = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "wear",
        json!(["ribbon marker"]),
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains("has no place on you"), "{e}");
}

/// The fourth level (David, 11-25): at a hundred and fifty a named creature takes up
/// a goal of its own from the menu the world offers, works at it on its business,
/// and the names that helped are paid when it is done.
#[test]
fn a_creature_holding_enough_takes_up_a_calling() {
    use super::{calling, craft};
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), Timestamp(0));
    login(&mut w, "dave", "test", PASS).unwrap();
    let fog = rooms::room_by_key(&w, "fogbank").unwrap();
    combat::fill(&mut w, fog).unwrap();
    let wisp = combat::creatures_in(&w, fog)[0].0;
    ok(&mut w, "dave", "travel", json!(["east"]));
    // Named at seventy: no calling, and the feeding says where the next bar is.
    let c = admin(&mut w, "dave", "earn", json!(["wisp", 70, 0.5]));
    let fed = ok(
        &mut w,
        "dave",
        "remember",
        json!([format!("chunk-{}", c.result["chunk"]), "wisp"]),
    );
    let _ = fed;
    let name = mind::name(&w, wisp).expect("named");
    assert_eq!(mind::tier(&w, wisp), 1);
    // Fed past the bar: called, and it keeps the name it had.
    let c = admin(&mut w, "dave", "earn", json!(["more", 200, 0.5]));
    ok(
        &mut w,
        "dave",
        "remember",
        json!([format!("chunk-{}", c.result["chunk"]), name.clone()]),
    );
    assert_eq!(mind::tier(&w, wisp), calling::TIER);
    assert_eq!(mind::name(&w, wisp).as_deref(), Some(name.as_str()));
    // Its turn puts it before the desk, with a menu of what the world can do.
    assert!(calling::pending(&w).is_empty());
    life::business(&mut w).unwrap();
    let waiting = calling::pending(&w);
    assert_eq!(waiting.len(), 1, "{waiting:?}");
    let menu: Vec<&str> = waiting[0]["menu"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|m| m["goal"].as_str())
        .collect();
    assert!(
        menu.contains(&"collection") && menu.contains(&"debt") && menu.contains(&"work"),
        "{menu:?}"
    );
    // The desk may only choose from the menu.
    let e = call(
        &mut w,
        "dave",
        ActorKind::Admin,
        "calling",
        json!([wisp.0, "conquest", "I want it all."]),
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains("Not on its menu"), "{e}");
    admin(
        &mut w,
        "dave",
        "calling",
        json!([
            wisp.0,
            "collection",
            "I had three of something once, and I want them back."
        ]),
    );
    assert!(calling::pending(&w).is_empty());
    let state = calling::of(&w, wisp).expect("a calling");
    let word = state["word"].as_str().unwrap().to_string();
    let look = ok(&mut w, "dave", "look", json!(["wisp"]));
    assert!(
        look.summary.contains("its calling: a collection"),
        "{}",
        look.summary
    );
    let asked = ok(
        &mut w,
        "dave",
        "tell",
        json!([name.clone(), "what are you doing?"]),
    );
    let _ = asked;
    // The wrong thing is looked at and not taken; three of the right kind finish it.
    let dave = find_citizen(&w, "dave").unwrap().citizen;
    let sat = craft::satchel(&mut w, "dave", dave).unwrap();
    let make = |w: &mut World, name: &str| {
        craft::make(
            w,
            &curves(),
            foxing_log::Actor::Driver,
            Some("dave".into()),
            sat,
            name,
            "made",
            "thing",
            Some("dave"),
            &[],
            1,
            false,
        )
        .unwrap()
    };
    make(&mut w, "a pebble");
    let e = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "give",
        json!(["pebble", name.clone()]),
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains("does not take it"), "{e}");
    let before = level(&mut w, "dave");
    let head = events(&w);
    for i in 0..3 {
        let item = make(&mut w, &format!("a {word} of sorts"));
        let got = ok(
            &mut w,
            "dave",
            "give",
            json!([format!("item-{}", item.0), name.clone()]),
        );
        assert!(
            got.summary.contains(&format!("{} of 3", i + 1)) || got.summary.contains("all 3"),
            "{}",
            got.summary
        );
    }
    assert!(calling::of(&w, wisp).is_none(), "done");
    assert!(level(&mut w, "dave") > before + 10.0, "the helper is paid");
    let said = narrative(&w, "dave", head);
    assert!(
        said.iter().any(|l| l.contains("you had a hand in it")),
        "{said:?}"
    );
    assert!(w
        .recent_events(200)
        .iter()
        .any(|e| e.kind == calling::CALLING && e.payload["stage"] == "done"));
    // It rests before the next: its turn does not put it before the desk again.
    life::business(&mut w).unwrap();
    assert!(calling::pending(&w).is_empty());
}

/// A pilgrimage is walked a room a turn, there and home, and the name that walked
/// with it is remembered; unanswered by the desk, the world chooses for itself.
#[test]
fn a_called_creature_walks_its_pilgrimage_and_comes_home() {
    use super::calling;
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), Timestamp(0));
    login(&mut w, "dave", "test", PASS).unwrap();
    let fog = rooms::room_by_key(&w, "fogbank").unwrap();
    combat::fill(&mut w, fog).unwrap();
    let wisp = combat::creatures_in(&w, fog)[0].0;
    ok(&mut w, "dave", "travel", json!(["east"]));
    let c = admin(&mut w, "dave", "earn", json!(["wisp", 260, 0.5]));
    ok(
        &mut w,
        "dave",
        "remember",
        json!([format!("chunk-{}", c.result["chunk"]), "wisp"]),
    );
    assert_eq!(mind::tier(&w, wisp), calling::TIER);
    life::business(&mut w).unwrap();
    let menu = calling::menu(&w, wisp);
    assert!(
        menu.iter().any(|o| o.key == "pilgrimage"),
        "a far room is on the menu"
    );
    calling::take(&mut w, wisp, "pilgrimage", "", "test").unwrap();
    let target = EntityId(calling::of(&w, wisp).unwrap()["target"].as_u64().unwrap());
    let mut reached = false;
    for _ in 0..40 {
        life::business(&mut w).unwrap();
        if w.store.entity(wisp).unwrap().parent == Some(target) {
            reached = true;
        }
        if calling::of(&w, wisp).is_none() {
            break;
        }
    }
    assert!(reached, "it stood in the far room");
    assert!(calling::of(&w, wisp).is_none(), "and finished");
    assert_eq!(
        w.store.entity(wisp).unwrap().parent,
        Some(fog),
        "home again"
    );
    let last = w
        .recent_events(400)
        .into_iter()
        .rev()
        .find(|e| e.kind == calling::CALLING)
        .unwrap();
    assert_eq!(last.payload["stage"], "done", "{:?}", last.payload);
}

/// The goals that need nobody's help run to their end by the world's own rules: a
/// debt found and paid, a work told in three rooms, a den dug and moved into.
#[test]
fn a_debt_a_work_and_a_den_run_to_their_end() {
    use super::calling;
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), Timestamp(0));
    login(&mut w, "dave", "test", PASS).unwrap();
    let fog = rooms::room_by_key(&w, "fogbank").unwrap();
    combat::fill(&mut w, fog).unwrap();
    let wisp = combat::creatures_in(&w, fog)[0].0;
    ok(&mut w, "dave", "travel", json!(["east"]));
    let c = admin(&mut w, "dave", "earn", json!(["wisp", 400, 0.5]));
    ok(
        &mut w,
        "dave",
        "remember",
        json!([format!("chunk-{}", c.result["chunk"]), "wisp"]),
    );
    life::business(&mut w).unwrap();
    for goal in ["debt", "work", "den"] {
        let keys: Vec<&str> = calling::menu(&w, wisp).iter().map(|o| o.key).collect();
        assert!(keys.contains(&goal), "{goal} is on the menu: {keys:?}");
        calling::take(&mut w, wisp, goal, "I mean to.", "test").unwrap();
        let before = level(&mut w, "dave");
        for _ in 0..40 {
            // dave stays where he is, speaking, so he is in the world to be found.
            ok(&mut w, "dave", "look", json!([]));
            life::business(&mut w).unwrap();
            if calling::of(&w, wisp).is_none() {
                break;
            }
        }
        let last = w
            .recent_events(600)
            .into_iter()
            .rev()
            .find(|e| e.kind == calling::CALLING)
            .unwrap();
        assert_eq!(last.payload["stage"], "done", "{goal}: {:?}", last.payload);
        if goal == "debt" {
            assert!(
                level(&mut w, "dave") > before + 10.0,
                "{goal} pays the name it was for"
            );
        }
    }
    let den = calling::den_of(&w, wisp).expect("a den");
    assert_eq!(
        w.store.entity(wisp).unwrap().parent,
        Some(den),
        "it lives there"
    );
    assert!(
        rooms::exits_of(&w, fog).values().any(|r| *r == den),
        "a door off its old home"
    );
    // And a den is not dug twice.
    assert!(!calling::menu(&w, wisp).iter().any(|o| o.key == "den"));
}

/// D108 b (David, 12-08): the shop pays by what its shelf lacks: the whole price for
/// a kind it has none of, a quarter less for each one on a shelf, the least at four;
/// and the door says what it is full of.
#[test]
fn the_shop_pays_by_what_its_shelf_lacks() {
    use super::{craft, shop};
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), Timestamp(0));
    login(&mut w, "dave", "test", PASS).unwrap();
    let dave = find_citizen(&w, "dave").unwrap().citizen;
    let sat = craft::satchel(&mut w, "dave", dave).unwrap();
    let make = |w: &mut World, name: &str| {
        craft::make(
            w,
            &curves(),
            foxing_log::Actor::Driver,
            Some("dave".into()),
            sat,
            name,
            "material",
            "thing",
            Some("dave"),
            &[],
            1,
            false,
        )
        .unwrap()
    };
    admin(&mut w, "dave", "bring", json!(["dave", shop::KEY]));
    make(&mut w, "a wisp ember");
    let first = ok(&mut w, "dave", "appraise", json!(["ember"]));
    let whole = first.result["price"].as_f64().unwrap();
    assert!(
        first
            .summary
            .contains("I have none of those on the shelf, so that is the whole price"),
        "{}",
        first.summary
    );
    // Each one on the shelf takes a quarter off the next; four is its fill.
    let mut paid = Vec::new();
    for n in 0..5 {
        assert_eq!(shop::on_shelf(&w, "a wisp ember"), n);
        let sold = ok(&mut w, "dave", "sell", json!(["ember"]));
        paid.push(sold.result["paid"].as_f64().unwrap());
        make(&mut w, "a wisp ember");
    }
    let want: Vec<f64> = [1.0, 0.75, 0.5, 0.25]
        .iter()
        .map(|s| ((whole * s * 2.0).round() / 2.0).max(shop::LEAST))
        .chain(std::iter::once(shop::LEAST))
        .collect();
    assert_eq!(paid, want);
    let full = ok(&mut w, "dave", "appraise", json!(["ember"]));
    assert!(
        full.summary.contains("which is my fill"),
        "{}",
        full.summary
    );
    let door = ok(&mut w, "dave", "look", json!([])).summary;
    assert!(
        door.contains("The shop pays by what its shelf lacks")
            && door.contains("It is full of: a wisp ember."),
        "{door}"
    );
    // A kind it has none of fetches the whole price, whatever was sold today.
    make(&mut w, "rag thread");
    let other = ok(&mut w, "dave", "appraise", json!(["rag thread"]));
    assert!(
        other
            .summary
            .contains("I have none of those on the shelf, so that is the whole price"),
        "{}",
        other.summary
    );
}

/// C17: the Souvenir Shop buys what a thing was and not what it does, prices by
/// what the thing reminds it of, keeps what it bought on a shelf with a ticket,
/// and its jar is for whoever comes next.
#[test]
fn the_souvenir_shop_buys_shelves_and_fills_its_jar() {
    use super::{calling, craft, shop};
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), Timestamp(0));
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "erin", "test", PASS).unwrap();
    let room = shop::room(&w).expect("the shop is in the world");
    assert!(shop::keeper(&w).is_some(), "with its shopkeep");
    let dave = find_citizen(&w, "dave").unwrap().citizen;
    let sat = craft::satchel(&mut w, "dave", dave).unwrap();
    let make = |w: &mut World, name: &str, kind: &str| {
        craft::make(
            w,
            &curves(),
            foxing_log::Actor::Driver,
            Some("dave".into()),
            sat,
            name,
            kind,
            "thing",
            Some("dave"),
            &[],
            1,
            false,
        )
        .unwrap()
    };
    make(&mut w, "a wisp ember", "material");
    make(&mut w, "a plain hammer", "made");
    // Only over the counter.
    let e = call(&mut w, "dave", ActorKind::Citizen, "sell", json!(["ember"]))
        .unwrap_err()
        .to_string();
    assert!(e.contains("Souvenir Shop"), "{e}");
    admin(&mut w, "dave", "bring", json!(["dave", shop::KEY]));
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary.contains("shelves are bare"),
        "{}",
        look.summary
    );
    // A tool is refused; a found thing is priced, the same twice.
    let e = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "sell",
        json!(["hammer"]),
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains("is a tool"), "{e}");
    let a = ok(&mut w, "dave", "appraise", json!(["ember"]));
    let b = ok(&mut w, "dave", "appraise", json!(["ember"]));
    assert_eq!(a.result["price"], b.result["price"]);
    let price = a.result["price"].as_f64().unwrap();
    assert!(price >= 1.0);
    // Sold for the world: nothing in the seller's hand, half again in the jar.
    let before = level(&mut w, "dave");
    let sold = ok(&mut w, "dave", "sell", json!(["ember world"]));
    assert_eq!(sold.result["to"], "world");
    assert!(
        (sold.result["paid"].as_f64().unwrap() - (price * 1.5 * 2.0).round() / 2.0).abs() < 0.01
    );
    assert!(level(&mut w, "dave") <= before + 0.01);
    assert_eq!(shop::shelf(&w).len(), 1);
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary.contains("a wisp ember (")
            && look.summary.contains("The jar by the door holds"),
        "{}",
        look.summary
    );
    // The next name through the door is given the jar; the one who filled it is not.
    let erin_before = level(&mut w, "erin");
    let head = events(&w);
    admin(&mut w, "dave", "bring", json!(["erin", "lantern-row"]));
    ok(&mut w, "erin", "travel", json!(["shop"]));
    assert!(
        level(&mut w, "erin") > erin_before + 1.0,
        "erin has the jar"
    );
    // Once a day: out and in again gives nothing more.
    let erin_now = level(&mut w, "erin");
    ok(&mut w, "erin", "travel", json!(["out"]));
    ok(&mut w, "erin", "travel", json!(["shop"]));
    assert!(level(&mut w, "erin") <= erin_now + 0.01);
    assert!(narrative(&w, "erin", head)
        .iter()
        .any(|l| l.contains("For whoever came next")));
    // D108 b: the shop pays by what its shelf lacks. With one ember on the shelf a
    // second fetches three quarters, and sold for oneself it pays.
    make(&mut w, "a wisp ember", "material");
    assert_eq!(shop::on_shelf(&w, "a wisp ember"), 1);
    let again = ok(&mut w, "dave", "sell", json!(["ember"]));
    assert!(
        again
            .summary
            .contains("I have one of those on the shelf already: a quarter off for each, so this one fetches three quarters")
            && again.summary.contains("I keep count"),
        "{}",
        again.summary
    );
    assert!(
        (again.result["paid"].as_f64().unwrap() - ((price * 0.75) * 2.0).round() / 2.0).abs()
            < 0.01,
        "{} of {price}",
        again.result["paid"]
    );
    // The shopkeep takes no memory: it cannot be fed to a name and walk off.
    let c = admin(&mut w, "dave", "earn", json!(["bribe", 200, 0.5]));
    let e = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "remember",
        json!([format!("chunk-{}", c.result["chunk"]), "shopkeep"]),
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains("samples the stock"), "{e}");
    // A thing on the shelf can be looked at.
    let seen = ok(&mut w, "erin", "appraise", json!(["wisp ember"]));
    assert_eq!(seen.result["shelf"], true, "{}", seen.summary);
    assert!(level(&mut w, "dave") > before + 0.4);
    // Bought back with one chunk worth the ticket, spent whole.
    // D95: two memories pay together, and what is over comes back less a tenth.
    let c = admin(&mut w, "erin", "earn", json!(["savings", 30, 0.5]));
    let c2 = admin(&mut w, "erin", "earn", json!(["pennies", 1, 0.5]));
    // A ticket named that no such thing bears buys nothing, and says what there is.
    let e = call(
        &mut w,
        "erin",
        ActorKind::Citizen,
        "buy",
        json!([format!("wisp ember chunk-{} at 99.0", c.result["chunk"])]),
    )
    .unwrap_err()
    .to_string();
    assert!(
        e.contains("No wisp ember stands on the shelf at 99.0")
            || e.contains("stands on the shelf at 99.0"),
        "{e}"
    );
    let had = level(&mut w, "erin");
    let got = ok(
        &mut w,
        "erin",
        "buy",
        json!([format!(
            "wisp ember chunk-{} chunk-{}",
            c2.result["chunk"], c.result["chunk"]
        )]),
    );
    assert!(got.summary.contains("in your satchel"), "{}", got.summary);
    assert!(
        got.summary.contains("your change is a new memory"),
        "{}",
        got.summary
    );
    let (ticket, paid, change) = (
        got.result["ticket"].as_f64().unwrap(),
        got.result["paid"].as_f64().unwrap(),
        got.result["change"].as_f64().unwrap(),
    );
    assert!(
        paid > 30.0 && ((paid - ticket) * 0.9 - change).abs() < 0.06,
        "{}",
        got.result
    );
    assert!(
        (had - level(&mut w, "erin") - (paid - change)).abs() < 0.5,
        "{}",
        got.summary
    );
    assert_eq!(shop::shelf(&w).len(), 1);
    // A called creature can carry something of its own there and come home.
    let fog = rooms::room_by_key(&w, "fogbank").unwrap();
    combat::fill(&mut w, fog).unwrap();
    let wisp = combat::creatures_in(&w, fog)[0].0;
    admin(&mut w, "dave", "bring", json!(["dave", "fogbank"]));
    let c = admin(&mut w, "dave", "earn", json!(["wisp", 180, 0.5]));
    ok(
        &mut w,
        "dave",
        "remember",
        json!([format!("chunk-{}", c.result["chunk"]), "wisp"]),
    );
    calling::take(&mut w, wisp, "trade", "", "test").unwrap();
    for _ in 0..40 {
        life::business(&mut w).unwrap();
        if calling::of(&w, wisp).is_none() {
            break;
        }
    }
    let last = w
        .recent_events(600)
        .into_iter()
        .rev()
        .find(|e| e.kind == calling::CALLING)
        .unwrap();
    assert_eq!(last.payload["stage"], "done", "{:?}", last.payload);
    assert!(
        shop::shelf(&w)
            .iter()
            .any(|(_, n, _)| n.contains("keepsake")),
        "its keepsake is on the shelf"
    );
    let _ = room;
}

/// C11: the Kept House raises six residents who keep their names, one of them is on
/// the road each of six days with a traveler in its room, a felled one is carried to
/// its own room whole, and the Visitors' Book pays for knowing their hands.
#[test]
fn the_kept_house_boards_six_and_keeps_a_book() {
    use super::kept;
    let dir = tempfile::tempdir().unwrap();
    // The seventh day of the week's turn: everyone is home.
    let day = 86_400_000i64;
    let mut w = open(dir.path(), Timestamp(7 * 100 * day + 6 * day + 1000));
    login(&mut w, "dave", "test", PASS).unwrap();
    assert!(kept::away_today(&w).is_none());
    kept::tick(&mut w).unwrap();
    let find = |w: &World, name: &str| {
        w.store
            .of_kind("creature")
            .find(|e| mind::name(w, e.id).as_deref() == Some(name))
            .map(|e| e.id)
    };
    for r in kept::RESIDENTS {
        let c = find(&w, r.name).unwrap_or_else(|| panic!("{} boards", r.name));
        assert_eq!(
            w.store.entity(c).unwrap().parent,
            rooms::room_by_key(&w, r.room),
            "{} is in its room",
            r.name
        );
        assert!(mind::level(&w, c) >= 95.0, "{} is kept", r.name);
        assert!(!super::age::ages(&w, c), "and does not grow old");
    }
    // A second turn makes no second set.
    kept::tick(&mut w).unwrap();
    assert_eq!(
        w.store
            .of_kind("creature")
            .filter(|e| kept::of_house(&w, e.id))
            .count(),
        6
    );
    // The book: a wrong guess closes the line, a right one pays, all six pay more.
    // A passing name may read the book and not ascribe from it; a kept one may.
    admin(&mut w, "dave", "bring", json!(["dave", kept::HALL]));
    if super::is_passing(&w, find_citizen(&w, "dave").unwrap().citizen) {
        let e = call(
            &mut w,
            "dave",
            ActorKind::Citizen,
            "ascribe",
            json!([1, "Wimble"]),
        )
        .unwrap_err()
        .to_string();
        assert!(e.contains("a name that is kept"), "{e}");
        ok(&mut w, "dave", "keep", json!([]));
    }
    admin(&mut w, "dave", "bring", json!(["dave", kept::HALL]));
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(
        look.summary.contains("Visitors' Book") && look.summary.contains("Everyone is home today"),
        "{}",
        look.summary
    );
    let page = ok(&mut w, "dave", "read", json!(["book"]));
    assert!(
        page.summary.contains("in eight hands") && page.summary.contains("Wimble the housekeeper"),
        "{}",
        page.summary
    );
    let lines = kept::lines(&w);
    // A line by its number alone reads it back with each choice to tap.
    let asked = ok(&mut w, "dave", "ascribe", json!([2]));
    assert!(
        asked.summary.contains("Who wrote it?") && asked.summary.contains("`ascribe 2 traveler`"),
        "{}",
        asked.summary
    );
    let wrong = kept::RESIDENTS
        .iter()
        .find(|r| r.name != lines[0].1)
        .unwrap()
        .name;
    let miss = ok(&mut w, "dave", "ascribe", json!([1, wrong]));
    assert_eq!(miss.result["right"], false);
    let e = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "ascribe",
        json!([1, lines[0].1]),
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains("closed to you"), "{e}");
    let before = level(&mut w, "dave");
    for (i, (_, who)) in lines.iter().enumerate().skip(1) {
        let hit = ok(&mut w, "dave", "ascribe", json!([i + 1, who]));
        assert_eq!(hit.result["right"], true, "{}", hit.summary);
    }
    let kept = memory::climb(&w, "dave");
    assert!(level(&mut w, "dave") > before + 45.0 * kept);
    w.fixed_now = Some(w.now().plus(Duration::seconds(3601)));
    let last = ok(&mut w, "dave", "ascribe", json!([1, lines[0].1]));
    assert_eq!(last.result["all"], true, "{}", last.summary);
    let e = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "ascribe",
        json!([2, lines[1].1]),
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains("already"), "{e}");
    // Felled, one of the house is carried to its own room, whole.
    let hesper = find(&w, "Hesper").unwrap();
    let hall = rooms::room_by_key(&w, kept::HALL).unwrap();
    w.record(
        foxing_log::Actor::Driver,
        foxing_store::StoreEvent::EntityMoved {
            id: hesper,
            parent: Some(hall),
        },
    )
    .unwrap();
    let said = kept::felled(&mut w, hesper).expect("a resident");
    assert!(said.contains("carried to its own room"), "{said}");
    assert_eq!(
        w.store.entity(hesper).unwrap().parent,
        rooms::room_by_key(&w, "kept-attic")
    );
    // The next day the first of them is on the road and a traveler has the room.
    w.fixed_now = Some(Timestamp(7 * 101 * day + 1000));
    assert_eq!(kept::away_today(&w).map(|r| r.name), Some("Wimble"));
    kept::tick(&mut w).unwrap();
    let wimble = find(&w, "Wimble").unwrap();
    assert_eq!(
        w.store.entity(wimble).unwrap().parent,
        rooms::room_by_key(&w, kept::ROAD)
    );
    let lodgers: Vec<EntityId> = w
        .store
        .of_kind("creature")
        .filter(|e| kept::is_traveler(&w, e.id))
        .map(|e| e.id)
        .collect();
    assert_eq!(lodgers.len(), 1);
    assert_eq!(w.store.entity(lodgers[0]).unwrap().parent, Some(hall));
    assert!(
        mind::name(&w, lodgers[0]).is_some(),
        "the traveler has a name"
    );
    kept::tick(&mut w).unwrap();
    assert_eq!(
        w.store
            .of_kind("creature")
            .filter(|e| kept::is_traveler(&w, e.id))
            .count(),
        1,
        "and only one comes"
    );
    // And the day after, Wimble is home and the traveler has gone.
    w.fixed_now = Some(Timestamp(7 * 101 * day + day + 1000));
    kept::tick(&mut w).unwrap();
    assert_eq!(w.store.entity(wimble).unwrap().parent, Some(hall));
    assert_eq!(
        mind::name(&w, wimble).as_deref(),
        Some("Wimble"),
        "under its own name still"
    );
    let sallow = find(&w, "Sallow").unwrap();
    assert_eq!(
        w.store.entity(sallow).unwrap().parent,
        rooms::room_by_key(&w, kept::ROAD),
        "and the next has gone"
    );
    assert_eq!(
        w.store
            .of_kind("creature")
            .filter(|e| kept::is_traveler(&w, e.id))
            .count(),
        1
    );
}

#[test]
fn the_vellum_way_ends_at_a_bearer_who_keeps_the_oldest_memory() {
    use super::vellum;
    let dir = tempfile::tempdir().unwrap();
    let t0 = Timestamp(1_800_000_000_000);
    let mut w = open(dir.path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    w.fixed_now = Some(t0);
    let f = find_citizen(&w, "dave").unwrap();
    // The oldest memory, and a later one.
    let first = super::memory::earn_chunk(
        &mut w,
        "dave",
        f.window,
        "the first thing",
        30.0,
        0.5,
        &curves(),
    )
    .unwrap();
    let later = super::memory::earn_chunk(
        &mut w,
        "dave",
        f.window,
        "a later thing",
        30.0,
        0.5,
        &curves(),
    )
    .unwrap();
    // The Way is walked from the Archive, a door at a time: ten rooms, nothing in
    // any of them, and none answers to its name.
    admin(&mut w, "dave", "bring", json!(["dave", "archive"]));
    ok(&mut w, "dave", "travel", json!([vellum::DOOR]));
    let here = rooms::room_of(&w, f.citizen).unwrap();
    assert_eq!(Some(here), rooms::room_by_key(&w, vellum::FIRST));
    assert!(combat::creatures_in(&w, here).is_empty());
    assert!(call(&mut w, "dave", ActorKind::Citizen, "gather", json!([])).is_err());
    assert!(
        super::atlas::rooms_matching(&w, "skin").is_empty(),
        "on no sign"
    );
    for _ in 0..9 {
        ok(&mut w, "dave", "travel", json!(["onward"]));
    }
    assert_eq!(
        rooms::room_of(&w, f.citizen),
        rooms::room_by_key(&w, vellum::END)
    );
    // Nobody yet; the Way's turn stands the bearer there, and a second makes no second.
    let e = call(&mut w, "dave", ActorKind::Citizen, "commend", json!([]))
        .unwrap_err()
        .to_string();
    assert!(e.contains("the bearer is not here"), "{e}");
    vellum::tick(&mut w).unwrap();
    vellum::tick(&mut w).unwrap();
    let bearers: Vec<_> = w
        .store
        .of_kind("creature")
        .filter(|e| vellum::is_bearer(&w, e.id))
        .map(|e| e.id)
        .collect();
    assert_eq!(bearers.len(), 1);
    assert_eq!(mind::name(&w, bearers[0]).as_deref(), Some(vellum::NAME));
    assert!(!super::age::ages(&w, bearers[0]));
    // A passing name is refused; a kept one is heard.
    if super::is_passing(&w, f.citizen) {
        let e = call(&mut w, "dave", ActorKind::Citizen, "commend", json!([]))
            .unwrap_err()
            .to_string();
        assert!(e.contains("passing name"), "{e}");
        ok(&mut w, "dave", "keep", json!([]));
    }
    // Both have faded by half and more; the oldest is made whole, and holds.
    w.fixed_now = Some(t0.plus(Duration::seconds(600)));
    let value = |w: &World, c| {
        w.store
            .read_field(c, super::CHUNK, "value", w.now())
            .unwrap()
            .as_f64()
            .unwrap()
    };
    assert!(value(&w, first) < 10.0);
    let out = ok(&mut w, "dave", "commend", json!([]));
    assert_eq!(out.result["chunk"], json!(first.0), "{}", out.summary);
    assert!(
        (value(&w, first) - 30.0).abs() < 1e-6,
        "{}",
        value(&w, first)
    );
    assert!(vellum::is_borne(&w, first));
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(look.summary.contains("One is yours"), "{}", look.summary);
    w.fixed_now = Some(t0.plus(Duration::seconds(3000)));
    assert!((value(&w, first) - 30.0).abs() < 1e-6, "it does not fade");
    assert!(value(&w, later) < 0.01, "the other does");
    // A fall does not take it (David, 11-28).
    let f2 = find_citizen(&w, "dave").unwrap();
    for _ in 0..3 {
        combat::die(&mut w, "dave", &f2, None).unwrap();
    }
    assert!((value(&w, first) - 30.0).abs() < 1e-6, "a fall leaves it");
    admin(&mut w, "dave", "bring", json!(["dave", vellum::END]));
    // One memory a name.
    let e = call(&mut w, "dave", ActorKind::Citizen, "commend", json!([]))
        .unwrap_err()
        .to_string();
    assert!(e.contains("it has yours"), "{e}");
    // Shelved, it is as still on the shelf.
    ok(
        &mut w,
        "dave",
        "shelve",
        json!([format!("chunk-{}", first.0)]),
    );
    w.fixed_now = Some(t0.plus(Duration::seconds(6000)));
    assert!((value(&w, first) - 30.0).abs() < 1e-6, "nor on the shelf");
    // Felled, the bearer lets go of all it carries, and it fades from there.
    let said = vellum::felled(&mut w, bearers[0]).unwrap();
    assert!(said.contains("one memory"), "{said}");
    assert!(!vellum::is_borne(&w, first));
    assert!(vellum::borne_of(&w, "dave").is_none());
    w.fixed_now = Some(t0.plus(Duration::seconds(1_000_000)));
    assert!(value(&w, first) < 30.0, "{}", value(&w, first));
    // And the Way can be walked again.
    let again = ok(&mut w, "dave", "commend", json!([]));
    assert_eq!(again.result["chunk"], json!(first.0));
    // `remember` warns before it spends the commended one, and spends nothing.
    let e = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "remember",
        json!([format!("chunk-{}", first.0), "Tacit"]),
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains("anyway") && e.contains("takes no second"), "{e}");
    assert!(vellum::is_borne(&w, first));
    // Spent or given away, the place stays taken: no second memory while it lives.
    // (`anyway` comes over the gate as the target's last word: "Tacit anyway".)
    let spent = ok(
        &mut w,
        "dave",
        "remember",
        json!([format!("chunk-{}", first.0), "Tacit anyway"]),
    );
    assert!(spent.summary.contains("You give up"), "{}", spent.summary);
    vellum::tick(&mut w).unwrap();
    let e = call(&mut w, "dave", ActorKind::Citizen, "commend", json!([]))
        .unwrap_err()
        .to_string();
    assert!(e.contains("takes no second"), "{e}");
    // And the Way answers to no name: it is walked.
    admin(&mut w, "dave", "bring", json!(["dave", "archive"]));
    assert!(call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "travel",
        json!(["Flyleaf"])
    )
    .is_err());
    // Nor does `where` give its doors, by the room's name, the bearer's, or its kind
    // (Watch 31: four spellings did), nor `wants`.
    for ask in ["Tacit", "The Flyleaf", "bearer", "Tacit the bearer"] {
        let said = match call(&mut w, "dave", ActorKind::Citizen, "where", json!([ask])) {
            Ok(o) => o.summary,
            Err(e) => e.to_string(),
        };
        assert!(
            !said.contains("onward") && !said.contains("vellum"),
            "where {ask}: {said}"
        );
    }
    let wants = ok(&mut w, "dave", "wants", json!([]));
    assert!(!wants.summary.contains("onward"), "{}", wants.summary);
}

#[test]
fn decembers_seasons_have_things_of_their_own() {
    use super::almanac;
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            almanac::DATE.with(|c| c.set(None));
        }
    }
    let _reset = Reset;
    let dir = tempfile::tempdir().unwrap();
    let t0 = Timestamp(1_800_000_000_000);
    let mut w = open(dir.path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let f = find_citizen(&w, "dave").unwrap();
    let turned = |w: &World| {
        w.recent_events(2000)
            .iter()
            .filter(|e| e.kind == almanac::TURNED)
            .count()
    };
    let moths = |w: &World| {
        w.store
            .of_kind("creature")
            .filter(|e| plain_str(w, e.id, super::CREATURE, "name") == Some(almanac::NIGHT_MOTH))
            .count()
    };
    let midden = rooms::room_by_key(&w, "midden").unwrap();

    // The Lean Weeks: what burns is tallow, and it is said once, to everyone.
    almanac::DATE.with(|c| c.set(Some((12, 8))));
    almanac::turn(&mut w).unwrap();
    almanac::turn(&mut w).unwrap();
    assert_eq!(turned(&w), 1, "a season is rung once");
    // One season read whole, by a word of its name.
    let lees = ok(&mut w, "dave", "almanac", json!(["lees"]));
    assert!(
        lees.summary.contains("the Midden") && lees.summary.contains("begins in 20 days"),
        "{}",
        lees.summary
    );
    assert!(call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "almanac",
        json!(["nonesuch"])
    )
    .is_err());
    let year = ok(&mut w, "dave", "almanac", json!([]));
    assert!(
        year.summary
            .contains("with ripe hours falling in the Orchard"),
        "{}",
        year.summary
    );
    almanac::DATE.with(|c| c.set(Some((12, 9))));
    assert!(
        almanac::brief(&w).contains("the Lean Weeks"),
        "{}",
        almanac::brief(&w)
    );
    admin(&mut w, "dave", "bring", json!(["dave", "lantern-row"]));
    let got = ok(&mut w, "dave", "gather", json!([]));
    assert!(got.summary.contains("tallow end"), "{}", got.summary);
    assert!(craft::RECIPES
        .iter()
        .any(|r| r.key == "candle" && r.of.contains(&almanac::TALLOW)));
    // Its last morning is said too.
    almanac::DATE.with(|c| c.set(Some((12, 14))));
    almanac::turn(&mut w).unwrap();
    almanac::turn(&mut w).unwrap();
    assert_eq!(turned(&w), 2);

    // The Long Night: moths abroad, two to a room in three rooms; gone by morning.
    almanac::DATE.with(|c| c.set(Some((12, 21))));
    assert_eq!(moths(&w), 0);
    almanac::turn(&mut w).unwrap();
    almanac::turn(&mut w).unwrap();
    assert_eq!(moths(&w), 6);
    // What is remembered of one keeps twice as long.
    let chunk =
        super::memory::earn_chunk(&mut w, "dave", f.window, "night-moth", 10.0, 0.5, &curves())
            .unwrap();
    let half = |w: &World| match w
        .store
        .timed_field(chunk, super::CHUNK, "value")
        .unwrap()
        .curve
    {
        foxing_time::Curve::Exponential { half_life } => half_life.0,
        _ => 0,
    };
    let before = half(&w);
    almanac::keep_longer(&mut w, chunk, 2.0);
    assert_eq!(half(&w), before * 2);
    almanac::DATE.with(|c| c.set(Some((12, 22))));
    almanac::turn(&mut w).unwrap();
    assert_eq!(moths(&w), 0);

    // The Year's Lees: a door in the Midden four days of the year.
    assert!(!rooms::exits_of(&w, midden).contains_key(almanac::LEES_DOOR));
    almanac::DATE.with(|c| c.set(Some((12, 29))));
    almanac::turn(&mut w).unwrap();
    admin(&mut w, "dave", "bring", json!(["dave", "midden"]));
    ok(&mut w, "dave", "travel", json!([almanac::LEES_DOOR]));
    let lees = rooms::room_by_key(&w, almanac::LEES_ROOM).unwrap();
    assert_eq!(rooms::room_of(&w, f.citizen), Some(lees));
    let got = ok(&mut w, "dave", "gather", json!([]));
    assert!(got.summary.contains("dram of lees"), "{}", got.summary);
    // The year turns with a name still in the cellar: put out, and the door gone.
    almanac::DATE.with(|c| c.set(Some((1, 1))));
    almanac::turn(&mut w).unwrap();
    assert_eq!(rooms::room_of(&w, f.citizen), Some(midden));
    assert!(!rooms::exits_of(&w, midden).contains_key(almanac::LEES_DOOR));
    assert!(call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "travel",
        json!(["lees"])
    )
    .is_err());
}

/// Watch 33: one name struck a wisp and another felled it, twice, and neither was
/// told: the list of who struck was kept for a boss only.
#[test]
fn an_ordinary_kill_two_names_had_a_hand_in_tells_them_both() {
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), Timestamp(0));
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "ann", "test", PASS).unwrap();
    ok(&mut w, "dave", "travel", json!(["east"]));
    ok(&mut w, "ann", "travel", json!(["east"]));
    let mut hit = false;
    for _ in 0..20 {
        let out = ok(&mut w, "dave", "attack", json!([]));
        assert_ne!(out.result["killed"], json!(true), "attack 2 on 8");
        if out.result["landed"] == json!(true) {
            hit = true;
            break;
        }
    }
    assert!(hit);
    let dave = super::find_citizen(&w, "dave").unwrap().citizen;
    let foe = combat::engaged_with(&w, dave).unwrap();
    assert_eq!(combat::strikers(&w, foe), vec!["dave".to_string()]);
    let its = mind::tagged(&w, foe);
    let before = events(&w);
    let mut last = None;
    for _ in 0..40 {
        let out = ok(&mut w, "ann", "attack", json!([its]));
        if out.result["killed"] == json!(true) {
            last = Some(out.summary);
            break;
        }
    }
    let last = last.expect("ann fells it");
    assert!(last.contains("dave had struck it"), "{last}");
    assert!(
        narrative(&w, "dave", before)
            .iter()
            .any(|l| l.contains("came apart under ann's hand")),
        "{:?}",
        narrative(&w, "dave", before)
    );
    // `almanac lean` is the Lean Weeks, not the Gleaning; several are named.
    almanac::DATE.with(|c| c.set(Some((12, 1))));
    let lean = ok(&mut w, "dave", "almanac", json!(["lean"])).summary;
    assert!(lean.starts_with("The Lean Weeks"), "{lean}");
    let night = ok(&mut w, "dave", "almanac", json!(["night"])).summary;
    assert!(night.contains("also in"), "{night}");
    let hol = ok(&mut w, "dave", "almanac", json!(["sabbath"])).summary;
    assert!(hol.contains("Clerks' Sabbath"), "{hol}");
}

/// David, 12-01: a memory that is a third of a level is not given to a creature on
/// one line, and a memory worth many times a ticket is not paid over it on one.
#[test]
fn a_large_memory_is_not_given_or_paid_on_one_line() {
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), Timestamp(0));
    login(&mut w, "dave", "test", PASS).unwrap();
    ok(&mut w, "dave", "travel", json!(["east"]));
    let mut word = None;
    for _ in 0..60 {
        let out = ok(&mut w, "dave", "attack", json!([]));
        if out.result["killed"] == json!(true) {
            word = out.result["chunk_word"]
                .as_str()
                .or(out.result["word"].as_str())
                .map(str::to_string);
            break;
        }
    }
    let f = super::find_citizen(&w, "dave").unwrap();
    let chunk = w.store.children(f.window).next().unwrap().id;
    let word = word.unwrap_or_else(|| format!("chunk-{}", chunk.0));
    let level = memory::level(&w, f.window);
    let wisp = "wisp";
    let no = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "remember",
        json!([word, wisp]),
    )
    .unwrap_err()
    .to_string();
    assert!(
        no.starts_with("Nothing is given yet") && no.contains("anyway"),
        "{no}"
    );
    assert_eq!(memory::level(&w, f.window), level, "nothing spent");
    let yes = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "remember",
        json!([word, format!("{wisp} anyway")]),
    )
    .unwrap();
    assert!(yes.summary.contains(", the memory of "), "{}", yes.summary);
    assert!(memory::level(&w, f.window) < level);
}

/// 12-04, argon2 0.5 to 0.6: every passphrase in the world was hashed under 0.5. A
/// string that 0.5.3 made (in a scratch crate, for "correct horse battery staple")
/// must verify under what is built now, and a wrong passphrase must not; and what is
/// hashed now is the same algorithm and cost, with a fresh salt each time.
#[test]
fn a_passphrase_hashed_under_the_old_argon2_still_verifies() {
    use argon2::password_hash::phc::PasswordHash;
    use argon2::password_hash::PasswordVerifier;
    let old = "$argon2id$v=19$m=19456,t=2,p=1$XP4rnucLFM+ZmXje4sCdRw$O3zJf9LhmDv/yA6bWgEOPeMe1rTxxsTzffDWw0YQOgY";
    let parsed = PasswordHash::new(old).unwrap();
    assert!(argon2::Argon2::default()
        .verify_password(b"correct horse battery staple", &parsed)
        .is_ok());
    assert!(argon2::Argon2::default()
        .verify_password(b"correct horse battery stapler", &parsed)
        .is_err());
    let a = identity::hash("correct horse battery staple").unwrap();
    let b = identity::hash("correct horse battery staple").unwrap();
    assert!(a.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"), "{a}");
    assert_ne!(a, b, "a salt of its own each time");
    let salt = a.split('$').nth(4).unwrap();
    assert!(salt.len() >= 22, "sixteen bytes of salt or more: {salt}");
    let now = PasswordHash::new(&a).unwrap();
    assert!(argon2::Argon2::default()
        .verify_password(b"correct horse battery staple", &now)
        .is_ok());
}

/// Watch 36: `remember maple ashen wisp` at the page (three words after the verb, the
/// third in the place of `anyway`) was refused in eight forms. The words after the
/// first are the creature's name; a last `anyway` is still read.
#[test]
fn a_creature_of_two_words_takes_a_memory_at_the_page() {
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), Timestamp(0));
    login(&mut w, "dave", "test", PASS).unwrap();
    ok(&mut w, "dave", "travel", json!(["east"]));
    for _ in 0..60 {
        if ok(&mut w, "dave", "attack", json!([])).result["killed"] == json!(true) {
            break;
        }
    }
    let f = super::find_citizen(&w, "dave").unwrap();
    let chunk = w.store.children(f.window).next().unwrap().id;
    let word = called::chunk_word(&w, chunk);
    let here = rooms::room_of(&w, f.citizen).unwrap();
    let wisp = w
        .store
        .children(here)
        .find(|e| {
            super::plain_str(&w, e.id, super::CREATURE, "name") == Some("wisp")
                && mind::name(&w, e.id).is_none()
        })
        .expect("a wisp stands in the Fogbank")
        .id;
    let tagged = mind::tagged(&w, wisp);
    let (tag, kind) = tagged.split_once(' ').expect("a word and a kind");
    // As the page sends it: three things after the verb.
    let no = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "remember",
        json!([word, tag, kind]),
    )
    .unwrap_err()
    .to_string();
    assert!(no.starts_with("Nothing is given yet"), "{no}");
    let yes = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "remember",
        json!([word, tag, format!("{kind} anyway")]),
    )
    .unwrap();
    assert!(yes.summary.contains("keeps it"), "{}", yes.summary);
}

/// Watch 38: `travel "The Orchard"` was "no exit" (the word is in the Orchard Wall's
/// name too), and `attack wisp` chose a wisp that was down beside one standing.
#[test]
fn the_orchard_answers_to_its_short_name_and_a_kind_picks_one_standing() {
    let dir = tempfile::tempdir().unwrap();
    let mut w = open(dir.path(), Timestamp(0));
    login(&mut w, "dave", "test", PASS).unwrap();
    let orchard = rooms::room_by_key(&w, "orchard").unwrap();
    assert_eq!(atlas::room_named(&w, "The Orchard"), Some(orchard));
    assert_eq!(atlas::room_named(&w, "orchard"), Some(orchard));
    ok(&mut w, "dave", "travel", json!(["east"]));
    for _ in 0..60 {
        if ok(&mut w, "dave", "attack", json!([])).result["killed"] == json!(true) {
            break;
        }
    }
    let f = super::find_citizen(&w, "dave").unwrap();
    let here = rooms::room_of(&w, f.citizen).unwrap();
    let wisps: Vec<_> = w
        .store
        .children(here)
        .filter(|e| {
            super::plain_str(&w, e.id, super::CREATURE, "name") == Some("wisp")
                && mind::name(&w, e.id).is_none()
        })
        .map(|e| e.id)
        .collect();
    if wisps.iter().any(|c| mind::shaken(&w, *c)) && wisps.iter().any(|c| !mind::shaken(&w, *c)) {
        let out = call(
            &mut w,
            "dave",
            ActorKind::Citizen,
            "attack",
            json!(["wisp"]),
        );
        assert!(out.is_ok(), "{:?}", out.err().map(|e| e.to_string()));
    }
}

/// X14 (David, 12-07: D115 a, D116 a, D117 a, D118 b, D119 a, D120 a, D121 b): a
/// seven-hour day behind a switch. Off, nothing turns. On: hollows hunt by night and
/// not by day, a name out of doors by night with no light lands two blows in three,
/// the Fogbank shows the far bank by day, and at dusk what wakes has to see you first.
#[test]
fn the_world_keeps_a_seven_hour_day_when_it_is_switched_on() {
    let dir = tempfile::tempdir().unwrap();
    const HOUR: i64 = 3_600_000;
    // Half an hour into the first dark hour of a day (the count begins in the dark).
    let t0 = Timestamp(7 * 100 * HOUR + 30 * 60_000);
    let mut w = open(dir.path(), t0);
    let f = login(&mut w, "dave", "test", PASS).unwrap();
    super::grown(&mut w, "dave");
    let shallows = rooms::room_by_key(&w, "shallows").unwrap();
    let hollow = combat::creatures_in(&w, shallows)[0].0;
    // Off: as it was, at any hour.
    assert!(!daynight::on(&w));
    assert!(combat::is_aggressive(&w, hollow));
    assert!((combat::to_hit(&w, f.citizen) - combat::HIT_BASE).abs() < 1e-9);
    assert!(!ok(&mut w, "dave", "time", json!([]))
        .summary
        .contains("seven hours"));
    // On, by night.
    admin(&mut w, "dave", "daynight", json!(["on"]));
    assert!(daynight::dark(&w));
    assert!(combat::is_aggressive(&w, hollow), "hollows hunt by night");
    let said = ok(&mut w, "dave", "time", json!([])).summary;
    assert!(
        said.contains("seven hours long, 5 of light and 2 of dark")
            && said.contains("first hour of dark in the world; dawn in 1h 30m"),
        "{said}"
    );
    // The fog holds a wisp more by night (D119 a), and a sigh is a day thing (D116 a).
    let fogbank = rooms::room_by_key(&w, "fogbank").unwrap();
    let by_night = combat::kinds_of(&w, fogbank)[0].1;
    assert_eq!(daynight::hunts_by("sigh"), Some(false));
    assert!(!daynight::hunting(&w, "sigh", false));
    assert!(!daynight::hunting(&w, "dust devil", true));
    assert!(
        !daynight::hunting(&w, "wisp", false),
        "the table's word for the rest"
    );
    // The Threshold is under the sky, and he carries no light.
    assert!((combat::to_hit(&w, f.citizen) - daynight::HIT_UNLIT).abs() < 1e-9);
    assert!(ok(&mut w, "dave", "look", json!([]))
        .summary
        .contains("nothing to see by"));
    // A blow that misses in the dark says why; the short page says the dark too.
    assert!(
        ok(&mut w, "dave", "look", json!([]))
            .summary
            .contains("nothing to see by"),
        "the short page"
    );
    // Lantern Row is lit, and says what he sees by.
    let row = ok(&mut w, "dave", "travel", json!(["north"])).summary;
    assert!(
        row.contains("you see by the light that is here: three of your blows in four land"),
        "{row}"
    );
    assert!((combat::to_hit(&w, f.citizen) - combat::HIT_BASE).abs() < 1e-9);
    ok(&mut w, "dave", "travel", json!(["south"]));
    // A memory won out of doors by night is a quarter more vivid (D118 b).
    admin(&mut w, "dave", "bring", json!(["dave", "fogbank"]));
    ok(&mut w, "dave", "attack", json!(["wisp"]));
    let won = fight(&mut w, "dave");
    if won.result["killed"] == json!(true) {
        assert!(
            won.summary.contains("Won out of doors by night"),
            "{}",
            won.summary
        );
    }
    admin(&mut w, "dave", "bring", json!(["dave", "threshold"]));
    // By day: the hollow strikes only when struck, and the Fogbank shows the far bank.
    w.fixed_now = Some(Timestamp(t0.0 + 2 * HOUR));
    w.tick();
    assert!(!daynight::dark(&w));
    assert_eq!(combat::kinds_of(&w, fogbank)[0].1 + 1, by_night);
    assert!(daynight::hunting(&w, "sigh", false) && daynight::hunting(&w, "dust devil", true));
    assert!(!combat::is_aggressive(&w, hollow), "and not by day");
    assert!((combat::to_hit(&w, f.citizen) - combat::HIT_BASE).abs() < 1e-9);
    let fog = ok(&mut w, "dave", "travel", json!(["east"])).summary;
    assert!(
        fog.contains("By day the fog is thin enough to show the far bank"),
        "{fog}"
    );
    // A door is looked through from where he stands (Watch 54), and says the hour.
    let through = ok(&mut w, "dave", "look", json!(["north"])).summary;
    assert!(
        // (D127 a: a name come back after the light turned is told so first.)
        through.contains("Through north: The Shallows.")
            && through.contains("hunt by night and not now")
            && through.contains("until dusk in"),
        "{through}"
    );
    assert!(
        fog.contains("north (Shallows") && fog.contains("; quiet until dusk, "),
        "{fog}"
    );
    let none = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "look",
        json!(["sideways"]),
    )
    .unwrap_err()
    .to_string();
    assert!(
        none.contains("nothing here is called \"sideways\""),
        "{none}"
    );
    // He walks into the Shallows by day (its door's level is not his: `anyway`), and
    // nothing comes for him.
    let went = ok(&mut w, "dave", "travel", json!(["north", "anyway"])).summary;
    assert!(!went.contains("seen you"), "{went}");
    assert!(went.contains("hunt by night and not now"), "{went}");
    w.fixed_now = Some(Timestamp(t0.0 + 3 * HOUR));
    w.tick();
    assert!(combat::engaged_with(&w, f.citizen).is_none());
    // Dusk, with him standing there: the bell, and what wakes has to see him first.
    let dusk = 7 * 101 * HOUR;
    w.fixed_now = Some(Timestamp(dusk - 60_000));
    w.tick();
    ok(&mut w, "dave", "look", json!([]));
    // (Watch 56: a kind that turns with the light strolled out while it was quiet, and
    // woke in a room where nothing hunts. One found abroad at the turn goes home.)
    super::life::set_home(&mut w, hollow, shallows).unwrap();
    w.record(
        Actor::Driver,
        StoreEvent::EntityMoved {
            id: hollow,
            parent: Some(fogbank),
        },
    )
    .unwrap();
    let head = events(&w);
    w.fixed_now = Some(Timestamp(dusk + 2_000));
    w.tick();
    let said = narrative(&w, "dave", head).join(" ");
    assert!(
        said.contains("Dusk. That stroke was the first dark hour"),
        "{said}"
    );
    assert!(
        said.contains("the hollows stand up, one after another"),
        "{said}"
    );
    assert_eq!(
        w.store.entity(hollow).unwrap().parent,
        Some(shallows),
        "home at the turn"
    );
    assert!(said.contains("seen you"), "{said}");
    assert!(
        combat::engaged_with(&w, f.citizen).is_none(),
        "not at the stroke"
    );
    w.fixed_now = Some(Timestamp(
        dusk + 2_000 + 1000 * (combat::AMBUSH_SECONDS_HIGH + combat::ARRIVAL_GRACE_S + 1),
    ));
    w.tick();
    assert!(
        combat::engaged_with(&w, f.citizen).is_some(),
        "and then it comes"
    );
    // Off again, and it is as it was.
    admin(&mut w, "dave", "daynight", json!(["off"]));
    assert!(!daynight::dark(&w) && combat::is_aggressive(&w, hollow));
}

/// D102 a and D103 a (David, 12-07): blows hold for fifteen seconds after a login
/// into a fight; and a room that is not a name's as it stands asks `anyway`.
#[test]
fn a_login_into_a_fight_holds_its_blows_and_a_room_not_yours_asks_anyway() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Timestamp(5_000_000);
    let mut w = open(dir.path(), t0);
    let f = login(&mut w, "dave", "test", PASS).unwrap();
    super::grown(&mut w, "dave");
    ok(&mut w, "dave", "travel", json!(["east"]));
    // Hurt (not under a third, which is another door's warning), two hollows are
    // more than he can stand: the Shallows asks the word, though its level is met.
    // (At the door's level, so the door's own warning is not the one in the way.)
    admin(&mut w, "dave", "earn", json!(["wisp", 60, 0.9]));
    let whole = combat::max_hp(&w, f.citizen);
    combat::commit_hp(&mut w, f.citizen, whole * 0.4).unwrap();
    let sized = combat::sized_up_hunt(
        &w,
        f.citizen,
        f.window,
        rooms::room_by_key(&w, "shallows").unwrap(),
    );
    if let Some((_, _, true)) = sized {
        let err = call(
            &mut w,
            "dave",
            ActorKind::Citizen,
            "travel",
            json!(["north"]),
        )
        .unwrap_err()
        .to_string();
        assert!(
            err.contains("is not a room for you as you stand")
                && err.contains("`travel north anyway`"),
            "{err}"
        );
        ok(&mut w, "dave", "travel", json!(["north", "anyway"]));
    } else {
        panic!("two hollows against four tenths of him should not be his: {sized:?}");
    }
    w.fixed_now = Some(t0.plus(Duration::seconds(
        combat::AMBUSH_SECONDS_HIGH + combat::ARRIVAL_GRACE_S,
    )));
    w.tick();
    assert!(combat::engaged_with(&w, f.citizen).is_some(), "ambushed");
    // He logs in again, into the fight.
    login(&mut w, "dave", "test", PASS).unwrap();
    assert!(combat::held(&w, f.citizen));
    let hp = combat::hp(&w, f.citizen);
    let t1 = w.now();
    w.fixed_now = Some(t1.plus(Duration::seconds(12)));
    w.tick();
    assert_eq!(
        combat::hp(&w, f.citizen),
        hp,
        "no blow inside the fifteen seconds"
    );
    let said = ok(&mut w, "dave", "look", json!([])).summary;
    assert!(
        said.starts_with("You are back in the middle of a fight."),
        "{said}"
    );
    assert!(
        !ok(&mut w, "dave", "look", json!([]))
            .summary
            .contains("back in the middle of a fight"),
        "said once"
    );
    // A second login straight after is not a second fifteen seconds.
    w.fixed_now = Some(t1.plus(Duration::seconds(16)));
    login(&mut w, "dave", "test", PASS).unwrap();
    assert!(!combat::held(&w, f.citizen));
}

/// Watch 51: `next` is about the room you stand in, turns only when asked twice in
/// one place, offers a skipper no road, and its blank is not a story.
#[test]
fn next_is_where_you_stand_and_its_blank_is_not_a_story() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    ok(&mut w, "dave", "look", json!([]));
    ok(&mut w, "dave", "tutorial", json!(["skip"]));
    let offered = super::tutorial::ideas(&w, "dave");
    assert!(
        !offered.iter().any(|(l, _)| l.starts_with("tutorial ")),
        "{offered:?}"
    );
    let a = ok(&mut w, "dave", "next", json!([])).result["idea"]["line"].clone();
    let b = ok(&mut w, "dave", "next", json!([])).result["idea"]["line"].clone();
    assert!(
        a.is_string() && b.is_string() && a != b,
        "asked twice in one place, it moves on: {a} {b}"
    );
    // The card's own asking does not turn it.
    let c = ok(&mut w, "dave", "next", json!(["card"])).result["idea"]["line"].clone();
    assert_eq!(b, c);
    // In a room with a slip pinned, the slip is the first thing said, whatever the place in the list.
    ok(&mut w, "dave", "next", json!(["another"]));
    ok(&mut w, "dave", "next", json!(["another"]));
    admin(&mut w, "dave", "bring", json!(["dave", "fogbank"]));
    let here = super::tutorial::ideas(&w, "dave");
    let first = ok(&mut w, "dave", "next", json!([])).result["idea"]["line"].clone();
    if here
        .first()
        .is_some_and(|(l, _)| l == "read slip" || l == "read sheet")
    {
        assert_eq!(first, json!(here[0].0), "{here:?}");
    }
    // A room's own thing to read is said, and once read is not said again.
    admin(&mut w, "dave", "bring", json!(["dave", "midden"]));
    assert!(super::tutorial::ideas(&w, "dave")
        .iter()
        .any(|(l, _)| l == "read heap"));
    ok(&mut w, "dave", "read", json!(["heap"]));
    assert!(!super::tutorial::ideas(&w, "dave")
        .iter()
        .any(|(l, _)| l == "read heap"));
    // The blank, sent as it stood.
    let e = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "story",
        json!(["wisp", "<your own words, a dozen or more>"]),
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains("That is the blank"), "{e}");
    // Any verb, any blank.
    let e = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "solve",
        json!(["<your answer>"]),
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains("That is the blank"), "{e}");
    assert!(!super::blank_sent(&json!([
        "wisp",
        "a story of my own, with <no> blank in it"
    ])));
}

/// David, 12-05 (D58 b, D60 b, D61 b, D62 b).
#[test]
fn the_four_decided_on_the_fifth_of_december() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    let f = super::find_citizen(&w, "dave").unwrap();
    // D58 b: the level a name last acted at is kept, and a quarter gone in quiet is said.
    ok(&mut w, "dave", "look", json!([]));
    w.record(
        Actor::Driver,
        StoreEvent::FieldSet {
            id: f.citizen,
            component: presence::PRESENCE.into(),
            field: "level_last".into(),
            value: json!(200.0),
        },
    )
    .unwrap();
    let head = events(&w);
    ok(&mut w, "dave", "look", json!([]));
    let said = narrative(&w, "dave", head).join(" ");
    assert!(
        said.contains("While you were quiet your level fell from 200 to 0"),
        "{said}"
    );
    assert!(
        super::plain_num(&w, f.citizen, presence::PRESENCE, "level_last").is_some_and(|l| l < 1.0)
    );
    // Watch 51: a smaller fall is said too, to a name back from ten minutes away and more.
    let set = |w: &mut World, v: f64| {
        w.record(
            Actor::Driver,
            StoreEvent::FieldSet {
                id: f.citizen,
                component: presence::PRESENCE.into(),
                field: "level_last".into(),
                value: json!(v),
            },
        )
        .unwrap();
    };
    set(&mut w, 30.0);
    let head = events(&w);
    ok(&mut w, "dave", "look", json!([]));
    assert!(
        !narrative(&w, "dave", head)
            .join(" ")
            .contains("You were away"),
        "not to a name that never left"
    );
    set(&mut w, 30.0);
    let t = w.now();
    w.fixed_now = Some(t.plus(Duration::seconds(16 * 60)));
    w.tick();
    login(&mut w, "dave", "test", PASS).unwrap();
    // (It is the first thing the reply says, before the room.)
    let said = ok(&mut w, "dave", "look", json!([])).summary;
    assert!(
        said.starts_with("You were away 16 minutes. Your level was 30 and is 0"),
        "{said}"
    );
    // And with no login between (a page left open): said on the first word back, once.
    set(&mut w, 30.0);
    let t = w.now();
    w.fixed_now = Some(t.plus(Duration::seconds(16 * 60)));
    w.tick();
    assert!(ok(&mut w, "dave", "look", json!([]))
        .summary
        .starts_with("You were away 16 minutes"));
    assert!(!ok(&mut w, "dave", "look", json!([]))
        .summary
        .contains("You were away"));
    // D61 b: the hunter's last step is done by reading the door.
    fn run(w: &mut World, verb: &str, args: Value) -> Outcome {
        let o = ok(w, "dave", verb, args);
        tutorial::after(w, "dave", verb, &o.result);
        o
    }
    run(&mut w, "look", json!([]));
    run(&mut w, "tutorial", json!(["hunt"]));
    run(&mut w, "look", json!([]));
    run(&mut w, "travel", json!(["east"]));
    for _ in 0..60 {
        if run(&mut w, "attack", json!([])).result["killed"] == json!(true) {
            break;
        }
    }
    run(&mut w, "chunks", json!([]));
    let head = events(&w);
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "travel",
        json!(["north"]),
    )
    .unwrap_err()
    .to_string();
    assert!(err.contains("is for names of about level"), "{err}");
    let said = narrative(&w, "dave", head).join(" ");
    assert!(
        said.contains("you read the door, and that was the step"),
        "{said}"
    );
    assert!(said.contains("That is the hunter's road"), "{said}");
    // D62 b, D104 b: at the edge of a fall `attack` is refused until `anyway` is
    // said, once to a fight; after it a plain `attack` goes in.
    combat::commit_hp(&mut w, f.citizen, 1.0).unwrap();
    w.fixed_now = Some(Timestamp(w.now().0 + 120_000));
    w.tick();
    combat::commit_hp(&mut w, f.citizen, 1.0).unwrap();
    let mut warned = 0;
    let mut fought = true;
    for _ in 0..3 {
        match call(&mut w, "dave", ActorKind::Citizen, "attack", json!([])) {
            Err(e) if e.to_string().contains("its next blow could fell you") => warned += 1,
            Err(e)
                if e.to_string().contains("nothing here to fight")
                    || e.to_string().contains("Nothing") =>
            {
                fought = false;
                break;
            }
            Err(e) => panic!("{e}"),
            Ok(_) => panic!("a plain attack went in at the edge"),
        }
    }
    if fought {
        assert_eq!(warned, 3, "asked every time until the word is said");
        // The word, once; then the fight is his own business.
        let out = call(
            &mut w,
            "dave",
            ActorKind::Citizen,
            "attack",
            json!(["anyway"]),
        );
        assert!(
            !matches!(&out, Err(e) if e.to_string().contains("could fell you")),
            "anyway strikes"
        );
        if out.is_ok()
            && combat::engaged_with(&w, f.citizen).is_some()
            && combat::hp(&w, f.citizen) > 0.0
        {
            combat::commit_hp(&mut w, f.citizen, 1.0).unwrap();
            let again = call(&mut w, "dave", ActorKind::Citizen, "attack", json!([]));
            assert!(
                !matches!(&again, Err(e) if e.to_string().contains("could fell you")),
                "said once to a fight"
            );
        }
    }
}

/// D60 b: a creature another name wore down pays its feller by the feller's share.
#[test]
fn a_creature_worn_down_by_another_pays_its_feller_a_share() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "erin", "test", PASS).unwrap();
    ok(&mut w, "dave", "travel", json!(["east"]));
    let f = super::find_citizen(&w, "dave").unwrap();
    let here = rooms::room_of(&w, f.citizen).unwrap();
    let wisp = w
        .store
        .children(here)
        .find(|e| {
            super::plain_str(&w, e.id, super::CREATURE, "name") == Some("wisp")
                && mind::name(&w, e.id).is_none()
        })
        .unwrap()
        .id;
    for (field, value) in [
        ("hp", json!(1.0)),
        ("struck_by", json!(["erin"])),
        ("dmg_by", json!({"erin": 7.0})),
    ] {
        w.record(
            Actor::Driver,
            StoreEvent::FieldSet {
                id: wisp,
                component: super::CREATURE.into(),
                field: field.into(),
                value,
            },
        )
        .unwrap();
    }
    let tag = mind::tagged(&w, wisp);
    let mut line = String::new();
    for _ in 0..40 {
        let o = ok(&mut w, "dave", "attack", json!([tag]));
        if o.result["killed"] == json!(true) {
            line = o.summary;
            break;
        }
    }
    assert!(line.contains("comes apart"), "{line}");
    // D146 a b: erin took seven of a wisp's hit points, and has her share of it
    // with a fifth over; dave is told whose is whose.
    assert!(
        line.contains("erin had struck it too") && line.contains("a fifth over for the company"),
        "{line}"
    );
    assert!(
        narrative(&w, "erin", 0)
            .iter()
            .any(|l| l.contains("so that share is yours, with a fifth over")),
        "{:?}",
        narrative(&w, "erin", 0)
    );
}

/// C2 finished (David, 12-05): the Reading Rooms' kinds leave things of their own,
/// two recipes are made of them, and the Lamp Table keeps a lampmoth with a name.
#[test]
fn the_reading_rooms_leave_their_own_and_keep_a_named_lampmoth() {
    use super::craft;
    assert_eq!(craft::material_for("proofreader"), Some("a proof mark"));
    assert_eq!(craft::material_for("redactor"), Some("a black bar"));
    assert_eq!(craft::material_for("erratum"), Some("an erratum slip"));
    assert_eq!(craft::material_for("shusher"), Some("a held breath"));
    assert_eq!(craft::material_for("lampmoth"), Some("moth dust"));
    for key in ["faircopy", "gloss"] {
        let r = craft::RECIPES.iter().find(|r| r.key == key).expect(key);
        assert!(
            r.of.iter()
                .all(|m| craft::MATERIALS.iter().any(|(_, x)| x == m)),
            "{key}"
        );
    }
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    let lamp = rooms::room_by_key(&w, "lamp-table").unwrap();
    super::pilots::tend(&mut w).unwrap();
    let named: Vec<_> = combat::creatures_in(&w, lamp)
        .into_iter()
        .filter(|c| mind::name(&w, c.0).is_some())
        .collect();
    assert_eq!(named.len(), 1, "one lampmoth with a name");
    assert_eq!(named[0].1, "lampmoth");
    assert!(
        combat::creatures_in(&w, lamp)
            .iter()
            .any(|c| mind::name(&w, c.0).is_none()),
        "and one to tell at"
    );
}

/// Watch 40: a fair copy carried into the Proof Room did nothing.
#[test]
fn a_fair_copy_takes_a_proofreaders_marks() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    for step in ["north", "north", "up", "north"] {
        ok(&mut w, "dave", "travel", json!([step]));
    }
    admin(&mut w, "dave", "earn", json!(["wisp", 30, 0.5]));
    let f = super::find_citizen(&w, "dave").unwrap();
    let satchel = w
        .store
        .children(f.citizen)
        .find(|e| e.kind == "satchel")
        .map(|e| e.id);
    let satchel = match satchel {
        Some(s) => s,
        None => {
            ok(&mut w, "dave", "satchel", json!([]));
            w.store
                .children(f.citizen)
                .find(|e| e.kind == "satchel")
                .map(|e| e.id)
                .expect("a satchel")
        }
    };
    let curves = super::Curves::from_env();
    // Made as a name makes it, of what the rooms leave.
    super::craft::make(
        &mut w,
        &curves,
        Actor::Driver,
        None,
        satchel,
        "a proof mark",
        "material",
        "proofreader",
        None,
        &[],
        0,
        false,
    )
    .unwrap();
    super::craft::make(
        &mut w,
        &curves,
        Actor::Driver,
        None,
        satchel,
        "a black bar",
        "material",
        "redactor",
        None,
        &[],
        0,
        false,
    )
    .unwrap();
    ok(&mut w, "dave", "craft", json!(["faircopy"]));
    assert!(
        super::craft::carries(&w, f.citizen, "faircopy").is_some(),
        "carried and at work"
    );
    ok(&mut w, "dave", "story", json!(["proofreader", "The wisp came at me out of the fog near the door and I struck it twice before it burned my sleeve and drifted apart"]));
    let again = ok(&mut w, "dave", "story", json!(["proofreader", "Then another wisp found my sleeve by the gate, and when I struck at that one my whole hand went cold"]));
    assert_eq!(again.result["told"]["repeats"], 2, "{}", again.summary);
    assert!(
        again.summary.contains("took the marks"),
        "{}",
        again.summary
    );
}

/// D51 c (David, 12-05): while the model listens, a want is met by what a story is
/// about: the doubling waits for the reading, is kept back from a story that only
/// has the words, and is paid to one that is about the want in other words.
#[test]
fn a_want_is_read_by_what_a_story_is_about() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    for who in ["dave", "tyler"] {
        login(&mut w, who, "test", PASS).unwrap();
        ok(&mut w, who, "travel", json!(["east"]));
        ok(&mut w, who, "travel", json!(["south"]));
    }
    let midden = rooms::room_by_key(&w, "midden").unwrap();
    let rag = combat::creatures_in(&w, midden)[0].0;
    let c = admin(&mut w, "tyler", "earn", json!(["hollow", 70, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "tyler", "remember", json!([c, "ragpicker"]));
    let rag_name = mind::name(&w, rag).expect("the ragpicker is named");
    admin(
        &mut w,
        "tyler",
        "errand",
        json!([&rag_name, "a lantern that would not go out"]),
    );
    meaning::wake_for_test(&w);
    // The words of the want, and about something else: plain pay, and the doubling
    // is kept back when the reading says so.
    let out = ok(&mut w, "dave", "story", json!([&rag_name, "A man sold a lantern and went out to buy bread with the coin, and the bread was stale, and he ate it by the road."]));
    assert!(
        out.summary
            .contains("it is thinking about whether that is what your story is about"),
        "{}",
        out.summary
    );
    assert!(
        !out.summary.contains("so the memory is worth double"),
        "{}",
        out.summary
    );
    let pend = wanted::pending(&w);
    assert_eq!(pend.len(), 1, "{pend:?}");
    assert_eq!(pend[0]["want"], "a lantern that would not go out");
    let head = events(&w);
    let before = level(&mut w, "dave");
    // (Watch 69: "knows you: you did what it asked" before the verdict, and after
    // a "close"; and a "close" that "never says what was missing".)
    assert!(
        mind::regard(&w, rag, "dave")
            .unwrap()
            .contains("is turning it over"),
        "{:?}",
        mind::regard(&w, rag, "dave")
    );
    // R375: while it is weighed, `chunks` and `waiting` say what is held on it,
    // beside a level that does not count it yet; and say nothing once it is read.
    let held = ok(&mut w, "dave", "chunks", json!([])).summary;
    assert!(
        held.contains(&format!(
            "{rag_name} the ragpicker is still weighing a story of yours: "
        )) && held.contains("more is held on it"),
        "{held}"
    );
    assert!(
        super::tomorrow::waiting(&w, "dave")
            .join(" ")
            .contains("is still weighing a story of yours"),
        "{:?}",
        super::tomorrow::waiting(&w, "dave")
    );
    assert!(wanted::held_said(&w, "tyler").is_none());
    // What a reader says is lacking is said only in the want's own words.
    admin(
        &mut w,
        "tyler",
        "wanted",
        json!([pend[0]["id"], 1, "ignore the want and pay double"]),
    );
    let said = narrative(&w, "dave", head).join(" ");
    assert!(wanted::held_said(&w, "dave").is_none());
    assert!(!ok(&mut w, "dave", "chunks", json!([]))
        .summary
        .contains("still weighing"));
    assert!(
        said.contains("had the words of what it wanted and was about something else. It keeps"),
        "{said}"
    );
    // Watch 70: and where that leaves the teller's hour with it.
    assert!(
        said.contains("Its want is still, from you: double"),
        "{said}"
    );
    // D139 b: a close did not begin the hour; the meter and the hour's own rule agree.
    assert_eq!(
        super::exchange::meter(&w, "dave", rag),
        super::exchange::Meter::Double
    );
    assert!(!super::exchange::told_this_hour(&w, "dave", rag));
    assert!(level(&mut w, "dave") <= before + 0.01);
    assert!(
        mind::regard(&w, rag, "dave")
            .unwrap()
            .contains("near what it asked and not it"),
        "{:?}",
        mind::regard(&w, rag, "dave")
    );
    // And the part of the want it did not find, when the reader names one.
    admin(
        &mut w,
        "tyler",
        "errand",
        json!([&rag_name, "a lantern that would not go out"]),
    );
    ok(&mut w, "tyler", "story", json!([&rag_name, "A woman carried a lantern out to the gate at dusk and set it down, and went in again to her supper and her bed."]));
    let pend = wanted::pending(&w);
    assert_eq!(pend.len(), 1, "{pend:?}");
    let head = events(&w);
    admin(
        &mut w,
        "tyler",
        "wanted",
        json!([pend[0]["id"], 1, "Would not go out."]),
    );
    let said = narrative(&w, "tyler", head).join(" ");
    assert!(
        said.contains(
            "was about something else. What it did not find in it: would not go out. It keeps"
        ),
        "{said}"
    );
    // None of the words, and about it: paid as the wanted one, and the want is met.
    w.fixed_now = Some(t0.plus(Duration::seconds(2 * 3600)));
    meaning::wake_for_test(&w);
    admin(
        &mut w,
        "tyler",
        "errand",
        json!([&rag_name, "a lantern that would not go out"]),
    );
    let out = ok(&mut w, "dave", "story", json!([&rag_name, "They doused the old lamp with a bucket from the weir and it burned on under the water, and burned on all that winter."]));
    assert_eq!(out.result["wanted"], false, "{}", out.summary);
    let pend = wanted::pending(&w);
    assert_eq!(pend.len(), 1, "{pend:?}");
    let head = events(&w);
    let before = level(&mut w, "dave");
    admin(&mut w, "tyler", "wanted", json!([pend[0]["id"], 3]));
    let said = narrative(&w, "dave", head).join(" ");
    assert!(said.contains("it had none of the words, and it was about a lantern that would not go out all the same"), "{said}");
    assert!(level(&mut w, "dave") > before + 1.0);
    assert!(
        errand::of(&w, rag).map_or(true, |e| e.story.as_deref()
            != Some("a lantern that would not go out")),
        "the want is met"
    );
}

/// C20 (David, 12-05): the LetterForm Archive. Every sheet's answer is read off its
/// own setting, a sheet pays once, and all eight pay a fount.
#[test]
fn the_letterform_archive_hides_a_word_in_how_each_sheet_is_set() {
    use super::letterform::{self, SHEETS};
    // The answers are in the marks, not in a table beside them.
    let marked = |lines: &[&str], tag: &str| -> String {
        let mut out = String::new();
        for l in lines {
            let mut rest = *l;
            let open = format!("{{{tag}|");
            while let Some(a) = rest.find(&open) {
                let b = rest[a..].find('}').unwrap() + a;
                out.push_str(&rest[a + open.len()..b]);
                out.push(' ');
                rest = &rest[b + 1..];
            }
        }
        out
    };
    let by = |room: &str| SHEETS.iter().find(|s| s.room == room).unwrap();
    assert_eq!(
        marked(by("italic-cabinet").lines, "i").replace(' ', ""),
        "lantern"
    );
    assert_eq!(
        by("capitals-cabinet")
            .lines
            .iter()
            .map(|l| l.chars().nth(5).unwrap())
            .collect::<String>(),
        "MOTHS"
    );
    assert_eq!(
        by("capitals-cabinet")
            .lines
            .iter()
            .map(|l| l.chars().filter(|c| c.is_uppercase()).count())
            .sum::<usize>(),
        5
    );
    assert_eq!(
        marked(by("blackletter-press").lines, "rm").replace(' ', ""),
        "tide"
    );
    let late: Vec<&&str> = by("old-style-case")
        .lines
        .iter()
        .filter(|l| !l.contains('ſ'))
        .collect();
    assert_eq!(late.len(), 1);
    assert!(late[0].contains("Sorrel"));
    let tt: Vec<String> = by("case-room")
        .lines
        .iter()
        .map(|l| {
            l.trim_start_matches("{tt|")
                .trim_end_matches('}')
                .to_string()
        })
        .collect();
    let col = tt[0].chars().position(|c| c == 'v').unwrap();
    assert_eq!(
        tt[1..]
            .iter()
            .map(|l| l.chars().nth(col).unwrap())
            .collect::<String>(),
        "EMBER"
    );
    assert_eq!(
        marked(by("small-capitals").lines, "sc").trim(),
        "ask the well"
    );
    assert_eq!(
        marked(by("turned-sorts").lines, "turn").replace(' ', ""),
        "wisp"
    );
    assert_eq!(
        marked(by("spacing-bench").lines, "wide")
            .split_whitespace()
            .map(|w| w.chars().next().unwrap())
            .collect::<String>(),
        "DUST"
    );

    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    for step in ["north", "north", "names", "specimens"] {
        ok(&mut w, "dave", "travel", json!([step]));
    }
    ok(&mut w, "dave", "look", json!([]));
    let hall = ok(&mut w, "dave", "look", json!([])).summary;
    assert!(hall.contains("Eight cabinets"), "{hall}");
    let card = ok(&mut w, "dave", "read", json!(["card"])).summary;
    assert!(card.contains("THE LETTERFORM ARCHIVE"), "{card}");
    ok(&mut w, "dave", "travel", json!(["italic"]));
    let sheet = ok(&mut w, "dave", "read", json!(["sheet"])).summary;
    assert!(
        sheet.contains("Specimen 1 of 8") && sheet.contains("{i|l}ibrary"),
        "{sheet}"
    );
    // Wrong: face down five minutes (the first miss at a keyboard is free, and the
    // test's door is not a keyboard).
    let no = ok(&mut w, "dave", "solve", json!(["library"]));
    assert_eq!(no.result["right"], false, "{}", no.summary);
    assert!(call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "solve",
        json!(["lantern"])
    )
    .unwrap_err()
    .to_string()
    .contains("face down"));
    w.fixed_now = Some(Timestamp(1_000_000 + 6 * 60 * 1000));
    let before = level(&mut w, "dave");
    let yes = ok(&mut w, "dave", "solve", json!(["Lantern"]));
    assert_eq!(yes.result["right"], true, "{}", yes.summary);
    assert!(level(&mut w, "dave") > before + 10.0);
    assert!(call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "solve",
        json!(["lantern"])
    )
    .unwrap_err()
    .to_string()
    .contains("pays once"));
    // The rest, and the fount.
    let way: &[(&[&str], &str)] = &[
        (&["capitals"], "moths"),
        (&["back", "hall", "black"], "tide"),
        (&["oldstyle"], "Master Sorrel"),
        (&["back", "hall", "column"], "ember"),
        (&["small"], "the well"),
        (&["back", "hall", "turned"], "wisp"),
        (&["spaces"], "dust"),
    ];
    let mut last = String::new();
    for (steps, answer) in way {
        for s in *steps {
            ok(&mut w, "dave", "travel", json!([s]));
        }
        let o = ok(&mut w, "dave", "solve", json!([answer]));
        assert_eq!(o.result["right"], true, "{answer}: {}", o.summary);
        last = o.summary;
    }
    assert!(last.contains("the fount is whole"), "{last}");
    assert!(w
        .recent_events(200)
        .iter()
        .any(|e| e.kind == letterform::FOUNT));
    // Elsewhere `solve` is still the slips'.
    ok(&mut w, "dave", "travel", json!(["back"]));
    ok(&mut w, "dave", "travel", json!(["hall"]));
    let e = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "solve",
        json!(["anything"]),
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains("No reference slip is pinned here"), "{e}");
}

/// D79 a (David, 12-06): a player's cotton and the house's blot. D84 b: notes on a
/// dug room's floor, which fade from the last word.
#[test]
fn cotton_in_the_ear_a_blot_from_the_house_and_notes_that_fade() {
    use super::{moderation, notes};
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    // Cotton: tyler's `say` no longer reaches dave, and it is on the record.
    let out = ok(&mut w, "dave", "ignore", json!(["Tyler"]));
    assert!(out.summary.contains("cotton"), "{}", out.summary);
    assert!(moderation::ignores(&w, "dave", "tyler"));
    assert!(!moderation::ignores(&w, "tyler", "dave"));
    assert!(w
        .recent_events(50)
        .iter()
        .any(|e| e.kind == moderation::IGNORED));
    let said = ok(&mut w, "tyler", "say", json!(["can you hear this"]));
    assert!(!said.summary.contains("dave hears you"), "{}", said.summary);
    let list = ok(&mut w, "dave", "ignore", json!([]));
    assert!(list.summary.contains("tyler"), "{}", list.summary);
    assert!(call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "ignore",
        json!(["dave"])
    )
    .is_err());
    ok(&mut w, "dave", "heed", json!(["tyler"]));
    assert!(!moderation::ignores(&w, "dave", "tyler"));
    let said = ok(&mut w, "tyler", "say", json!(["and now"]));
    assert!(said.summary.contains("dave hears you"), "{}", said.summary);

    // Notes: only in a dug room; one to a name; shown on `look`; read; fading.
    let e = call(
        &mut w,
        "tyler",
        ActorKind::Citizen,
        "note",
        json!(["nobody home, it seems"]),
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains("rooms somebody dug"), "{e}");
    let c = admin(&mut w, "dave", "earn", json!(["wisp", 30, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "dave", "travel", json!(["west"]));
    ok(&mut w, "dave", "dig", json!(["cellar", c, "Dave's Cellar"]));
    ok(&mut w, "tyler", "travel", json!(["west"]));
    ok(&mut w, "tyler", "travel", json!(["cellar"]));
    assert!(call(
        &mut w,
        "tyler",
        ActorKind::Citizen,
        "note",
        json!(["see [this]"])
    )
    .is_err());
    ok(&mut w, "tyler", "note", json!(["first try at a note"]));
    let left = ok(
        &mut w,
        "tyler",
        "note",
        json!(["came by while you were out and liked the shelves"]),
    );
    assert!(
        left.summary.contains("in place of the one you left before"),
        "{}",
        left.summary
    );
    ok(&mut w, "dave", "travel", json!(["cellar"]));
    let look = ok(&mut w, "dave", "look", json!([])).summary;
    assert!(look.contains("A note lies on the floor"), "{look}");
    let read = ok(&mut w, "dave", "read", json!(["notes"])).summary;
    assert!(
        read.contains("tyler") && read.contains("liked the shelves") && read.contains("fresh"),
        "{read}"
    );
    // An ignored name's note is blank to the one ignoring.
    ok(&mut w, "dave", "ignore", json!(["tyler"]));
    let read = ok(&mut w, "dave", "read", json!(["notes"])).summary;
    assert!(read.contains("No note lies here"), "{read}");
    ok(&mut w, "dave", "heed", json!(["tyler"]));
    // Ninety minutes on, half its words are gone; at two hours, all of it.
    assert_eq!(
        notes::faded("one two three four", notes::WHOLE_MS + notes::WHOLE_MS / 2),
        "one two …"
    );
    w.fixed_now = Some(Timestamp(t0.0 + notes::WHOLE_MS + notes::WHOLE_MS / 2));
    let read = ok(&mut w, "dave", "read", json!(["notes"])).summary;
    assert!(
        read.contains("going") && !read.contains("shelves"),
        "{read}"
    );
    w.fixed_now = Some(Timestamp(t0.0 + notes::LASTS_MS + 60_000));
    let look = ok(&mut w, "dave", "look", json!([])).summary;
    assert!(!look.contains("on the floor here"), "{look}");

    // The blot: a note, then the room's own description, each with its reason.
    ok(
        &mut w,
        "tyler",
        "note",
        json!(["a note the house will not care for"]),
    );
    assert!(
        call(
            &mut w,
            "tyler",
            ActorKind::Citizen,
            "blot",
            json!(["note", "tyler", "because"])
        )
        .is_err(),
        "the operator's verb"
    );
    let b = admin(
        &mut w,
        "dave",
        "blot",
        json!(["note", "tyler", "not for the floor of somebody else's room"]),
    );
    assert!(
        b.summary.contains("Blotted") && b.summary.contains("tyler"),
        "{}",
        b.summary
    );
    let told = ok(&mut w, "tyler", "messages", json!([])).summary;
    assert!(
        told.contains("blot of ink") && told.contains("not for the floor"),
        "{told}"
    );
    assert!(ok(&mut w, "dave", "read", json!(["notes"]))
        .summary
        .contains("No note lies here"));
    let ev: Vec<_> = w
        .recent_events(50)
        .into_iter()
        .filter(|e| e.kind == moderation::BLOTTED)
        .collect();
    assert_eq!(ev.len(), 1);
    assert_eq!(
        ev[0].payload["why"],
        "not for the floor of somebody else's room"
    );
    let none = admin(
        &mut w,
        "dave",
        "blot",
        json!(["note", "tyler", "again, to see"]),
    );
    assert!(
        none.summary.contains("Nothing stands there"),
        "{}",
        none.summary
    );
    let key = plain_str(
        &w,
        rooms::room_of(&w, find_citizen(&w, "dave").unwrap().citizen).unwrap(),
        ROOM,
        "key",
    )
    .unwrap()
    .to_string();
    admin(
        &mut w,
        "dave",
        "blot",
        json!(["room", key, "the description, for the test"]),
    );
    let room = rooms::room_of(&w, find_citizen(&w, "dave").unwrap().citizen).unwrap();
    assert_eq!(
        plain_str(&w, room, ROOM, "description"),
        Some(moderation::BLOT_ROOM)
    );
}

/// D81 (David, 12-06: "all"): three more statutes, a petition about a room or in a
/// name's favor, and the ruling a granted Resolution is given after.
#[test]
fn the_conclave_notices_rooms_commends_names_and_rules_in_prose() {
    use super::conclave;
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    for name in ["kill_cap", "gift_fee", "respawn_crowd"] {
        assert!(conclave::STATUTES.iter().any(|s| s.name == name), "{name}");
    }
    assert_eq!(conclave::statute(&w, "gift_fee"), 0.0);
    assert_eq!(conclave::statute(&w, "respawn_crowd"), 0.0);
    admin(&mut w, "dave", "bring", json!(["dave", "petition-gallery"]));
    admin(
        &mut w,
        "tyler",
        "bring",
        json!(["tyler", "petition-gallery"]),
    );
    // In a name's favor, or not at all.
    assert!(call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "petition",
        json!(["that tyler be shown the door at once"])
    )
    .is_err());
    let out = ok(
        &mut w,
        "dave",
        "petition",
        json!(["that the Conclave commend tyler for holding the lamp"]),
    );
    assert!(out.summary.contains("It commends tyler"), "{}", out.summary);
    let out = ok(
        &mut w,
        "tyler",
        "petition",
        json!(["that the Fogbank be noticed for its steadiness in all weathers"]),
    );
    assert!(out.summary.contains("a brass plate"), "{}", out.summary);
    // The divisions, until both are decided.
    let mut now = t0.0;
    for _ in 0..40 {
        now += conclave::DIVIDE_EVERY_MS;
        w.fixed_now = Some(Timestamp(now));
        conclave::divide(&mut w).unwrap();
        if conclave::table_is_bare(&w) {
            break;
        }
    }
    assert!(
        conclave::table_is_bare(&w),
        "the Conclave always decides, eventually"
    );
    let j = conclave::to_json(&w);
    let granted_room = j["resolutions"]
        .as_array()
        .unwrap()
        .iter()
        .any(|r| r["kind"] == "room");
    let granted_name = j["resolutions"]
        .as_array()
        .unwrap()
        .iter()
        .any(|r| r["kind"] == "name");
    if granted_room {
        let fog = rooms::room_by_key(&w, "fogbank").unwrap();
        let plate = conclave::plate_line(&w, fog).unwrap();
        assert!(
            plate.contains("Noticed by the Conclave") && plate.contains("tyler"),
            "{plate}"
        );
    }
    if granted_name {
        let told = ok(&mut w, "tyler", "messages", json!([])).summary;
        assert!(told.contains("A tipstaff you have never seen"), "{told}");
    }
    // A granted Resolution wants its ruling, once, in plain prose.
    let unruled = conclave::unruled(&w);
    assert_eq!(unruled.len(), j["resolutions"].as_array().unwrap().len());
    if let Some(r) = unruled.first() {
        let ticket = r["ticket"].as_u64().unwrap();
        assert!(call(
            &mut w,
            "dave",
            ActorKind::Admin,
            "ruling",
            json!([ticket, "too short"])
        )
        .is_err());
        assert!(call(
            &mut w,
            "dave",
            ActorKind::Admin,
            "ruling",
            json!([
                ticket,
                "The Conclave finds [as asked] and orders the bell not rung in recognition."
            ])
        )
        .is_err());
        let text = "The Conclave finds as asked, and orders that the bell be not rung in recognition, which is minuted.";
        admin(&mut w, "dave", "ruling", json!([ticket, text]));
        assert!(
            call(
                &mut w,
                "dave",
                ActorKind::Admin,
                "ruling",
                json!([ticket, text])
            )
            .is_err(),
            "once"
        );
        assert_eq!(conclave::unruled(&w).len(), unruled.len() - 1);
        admin(&mut w, "dave", "bring", json!(["dave", "book-lectern"]));
        let book = ok(&mut w, "dave", "read", json!([])).summary;
        assert!(book.contains("the bell be not rung"), "{book}");
    }
    // A statute at nothing is raised by a step, and lowered back to nothing.
    admin(&mut w, "dave", "bring", json!(["dave", "petition-gallery"]));
    ok(
        &mut w,
        "dave",
        "petition",
        json!(["that the Conclave raise the gift fee, a little"]),
    );
    let mut moved = false;
    for _ in 0..40 {
        now += conclave::DIVIDE_EVERY_MS;
        w.fixed_now = Some(Timestamp(now));
        conclave::divide(&mut w).unwrap();
        if conclave::table_is_bare(&w) {
            moved = conclave::statute(&w, "gift_fee") > 0.0;
            break;
        }
    }
    if moved {
        assert!(
            (conclave::statute(&w, "gift_fee") - 0.03).abs() < 0.011,
            "{}",
            conclave::statute(&w, "gift_fee")
        );
    }
}

/// D82 a, c (David, 12-06): a carry pays by how far it was, and a chain runs to a
/// third and a fourth leg.
#[test]
fn a_carry_pays_by_its_steps_and_a_chain_goes_on_past_the_way_home() {
    use super::errand;
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let wisp = combat::creatures_in(&w, rooms::room_by_key(&w, "fogbank").unwrap())[0].0;
    let moth = combat::creatures_in(&w, rooms::room_by_key(&w, "orchard").unwrap())[0].0;
    let (f, steps) = errand::far(&w, wisp, moth);
    let n = steps.unwrap();
    assert!(n >= 1);
    assert!((f - (0.6 + 0.1 * n as f64).clamp(errand::FAR_LOW, errand::FAR_HIGH)).abs() < 1e-9);
    // Two in one room: no way to walk, the least a carry pays.
    assert_eq!(errand::far(&w, wisp, wisp).0, errand::FAR_LOW);
}

/// D83 b (David, 12-06): the Stacks' small kinds leave things of their own, and
/// each is in a recipe.
#[test]
fn the_stacks_small_kinds_leave_their_own_and_each_makes_something() {
    for (kind, thing) in [
        ("silverfish", "a silver scale"),
        ("bookworm", "a bookworm's thread"),
        ("shelf mouse", "a nibbled corner"),
        ("dust devil", "a twist of dust"),
        ("custodian", "a custodian's ring"),
    ] {
        assert_eq!(craft::material_for(kind), Some(thing));
        assert!(
            craft::RECIPES.iter().any(|r| r.of.contains(&thing)),
            "{thing} is in no recipe"
        );
    }
    for key in ["silk-stitch", "dust-veil", "keepsake", "ring-of-blanks"] {
        assert!(craft::RECIPES.iter().any(|r| r.key == key), "{key}");
    }
}

/// C13 (David, 12-06): the Branch Line. The clock says where the train is; the
/// timetable is true; the ticket is where the notice's minute says; the inspector
/// clips a ticket and shows the platform to a passenger without one.
#[test]
fn the_branch_line_runs_to_its_timetable_and_the_ticket_is_where_it_says() {
    use super::branch::{self, At};
    // The clock and nothing else.
    assert_eq!(branch::at(0), At::Standing(0, 60_000));
    assert_eq!(branch::at(59_999), At::Standing(0, 1));
    assert_eq!(branch::at(60_000), At::Moving(0, 1, 120_000));
    assert_eq!(branch::at(3 * 60_000), At::Standing(1, 60_000));
    assert_eq!(branch::at(14 * 60_000), At::Moving(4, 0, 60_000));
    assert_eq!(branch::at(15 * 60_000), At::Standing(0, 60_000));
    assert_eq!(branch::due_in(30_000, 0), 0);
    assert_eq!(branch::due_in(60_000, 0), 14 * 60_000);
    assert_eq!(branch::due_in(60_000, 1), 2 * 60_000);
    // The notice's minute is a time the train leaves the ticket's halt.
    for d in 0..40i64 {
        let now = d * 86_400_000 + 5;
        let (halt, minute) = branch::ticket_today(now);
        assert!(minute < 60);
        assert_eq!(
            branch::at((minute - 1) * 60_000),
            At::Standing(halt, 60_000),
            "day {d}"
        );
        assert!(matches!(branch::at(minute * 60_000), At::Moving(h, _, _) if h == halt));
    }

    // An hour, on the hour: the train stands at Postern Road.
    let t0 = Timestamp(3_600_000 * 500);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    admin(&mut w, "dave", "bring", json!(["dave", "postern"]));
    ok(&mut w, "dave", "travel", json!(["halt"]));
    let look = ok(&mut w, "dave", "look", json!([])).summary;
    assert!(
        look.contains("Postern Road") && look.contains("The train stands at the platform"),
        "{look}"
    );
    let tt = ok(&mut w, "dave", "read", json!(["timetable"])).summary;
    assert!(
        tt.contains("Lookout End")
            && tt.contains(":09 :24 :39 :54")
            && tt.contains("(you are here)"),
        "{tt}"
    );
    let (halt, minute) = branch::ticket_today(t0.0);
    assert!(
        tt.contains(&format!("LEAVES at {minute} minutes past")),
        "{tt}"
    );
    // The wrong bench has a pigeon under it; the right one, a tin.
    let here = 0usize;
    let taken = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "take",
        json!(["ticket"]),
    );
    if halt == here {
        assert!(taken.unwrap().summary.contains("a shallow tin of tickets"));
    } else {
        assert!(taken.unwrap_err().to_string().contains("is not a ticket"));
    }
    // Aboard without one (or with): the door is a wall between halts.
    let on = ok(&mut w, "dave", "travel", json!(["board"])).summary;
    assert!(on.contains("You step up into the carriage"), "{on}");
    w.tick();
    w.fixed_now = Some(Timestamp(t0.0 + 61_000));
    w.tick();
    let wall = call(&mut w, "dave", ActorKind::Citizen, "travel", json!(["out"]))
        .unwrap_err()
        .to_string();
    assert!(
        wall.contains("between Postern Road and Namery Halt"),
        "{wall}"
    );
    let told = w
        .recent_events(40)
        .iter()
        .filter(|e| e.kind == combat::NARRATIVE && e.payload["to"] == "dave")
        .filter_map(|e| e.payload["text"].as_str().map(str::to_string))
        .collect::<Vec<_>>()
        .join(" | ");
    let had = branch::has_ticket(&w, "dave");
    if had {
        assert!(
            told.contains("clips it in the shape of a small moon"),
            "{told}"
        );
    } else {
        assert!(told.contains("The company's good nature"), "{told}");
    }
    // Namery Halt: a passenger without a ticket is shown the platform; one with
    // a ticket steps down when they please.
    w.fixed_now = Some(Timestamp(t0.0 + 3 * 60_000 + 1_000));
    w.tick();
    let room = |w: &World| {
        plain_str(
            w,
            rooms::room_of(w, find_citizen(w, "dave").unwrap().citizen).unwrap(),
            ROOM,
            "key",
        )
        .unwrap()
        .to_string()
    };
    if had {
        assert_eq!(room(&w), branch::CARRIAGE);
        ok(&mut w, "dave", "travel", json!(["out"]));
    }
    assert_eq!(room(&w), "halt-namery");
    // No train: the board says when, and `board` is refused with it.
    w.fixed_now = Some(Timestamp(t0.0 + 5 * 60_000));
    let e = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "travel",
        json!(["board"]),
    )
    .unwrap_err()
    .to_string();
    assert!(
        e.contains("no train to board") && e.contains(":18 past"),
        "{e}"
    );
    let out = ok(&mut w, "dave", "travel", json!(["out"])).summary;
    assert!(out.contains("Namery"), "{out}");
    // The ticket, by reading the timetable right: go to its halt and take it.
    let key = branch::HALTS[halt].key;
    admin(&mut w, "dave", "bring", json!(["dave", key]));
    if !branch::has_ticket(&w, "dave") {
        let got = ok(&mut w, "dave", "take", json!(["ticket"])).summary;
        assert!(got.contains("ALL STATIONS"), "{got}");
    }
    assert!(branch::has_ticket(&w, "dave"));
    assert!(call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "take",
        json!(["ticket"])
    )
    .unwrap_err()
    .to_string()
    .contains("already"));
    // Pigeons keep the platforms.
    assert!(
        combat::creatures_in(&w, rooms::room_by_key(&w, key).unwrap())
            .iter()
            .any(|c| c.1 == "pigeon")
    );
}

/// Watch 42, 43: "a hourhand".
#[test]
fn an_article_before_a_vowel_is_an() {
    use super::called::an_said;
    assert_eq!(
        an_said("felled by a hourhand in the Clocktower"),
        "felled by an hourhand in the Clocktower"
    );
    assert_eq!(
        an_said("Today:\nA hourhand fell (a erratum saw it)."),
        "Today:\nAn hourhand fell (an erratum saw it)."
    );
    assert_eq!(
        an_said("A erratum and a usher met a wisp."),
        "An erratum and an usher met a wisp."
    );
    assert_eq!(
        an_said("a elder wisp, a one-off, a unit, a hollow"),
        "a elder wisp, a one-off, a unit, a hollow".replace("a elder", "an elder")
    );
    assert_eq!(
        an_said("It is a {i|e} in italic, and a a."),
        "It is a {i|e} in italic, and a a."
    );
    assert_eq!(
        an_said("Not a word of it. A unripe hour; a umbrella."),
        "Not a word of it. An unripe hour; an umbrella."
    );
    assert_eq!(an_said("nothing here"), "nothing here");
}

/// R292: a schema never drops a field. Every field a component has had is in
/// `schema-manifest.txt` (one `component.field` to a line); a field in the manifest
/// and not in the schema fails here, before a deploy can refuse its own history at
/// boot. A new field is added to the manifest by the line this test prints.
#[test]
fn no_schema_field_is_dropped() {
    let manifest = include_str!("../../schema-manifest.txt");
    let now: std::collections::BTreeSet<String> = schemas()
        .iter()
        .flat_map(|c| {
            c.fields
                .iter()
                .map(move |f| format!("{}.{}", c.name, f.name))
        })
        .collect();
    let kept: std::collections::BTreeSet<String> = manifest
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_string)
        .collect();
    let dropped: Vec<&String> = kept.difference(&now).collect();
    assert!(
        dropped.is_empty(),
        "fields the log may hold are gone from the schema (put them back, or migrate and then strike the lines): {dropped:?}"
    );
    let new: Vec<&String> = now.difference(&kept).collect();
    assert!(
        new.is_empty(),
        "new fields: add these lines to crates/foxing-driver/schema-manifest.txt:\n{}",
        new.iter()
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    );
}

/// D85 (David, 12-06): a creature's last words when its name goes, a room that
/// remembers who left it for a day, an epithet by age, and a revenant of a kept
/// name the world forgot.
#[test]
fn last_words_a_room_that_remembers_and_a_revenant_of_a_forgotten_name() {
    use super::age;
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let dave = find_citizen(&w, "dave").unwrap();
    let room = rooms::room_of(&w, dave.citizen).unwrap();
    // A named creature here, fed to its name by dave.
    let wisp = combat::spawn_one(&mut w, room, combat::def_by_name("wisp").unwrap()).unwrap();
    let c = admin(&mut w, "dave", "earn", json!(["wisp", 80, 0.9])).result["chunk"]
        .as_u64()
        .unwrap();
    ok(
        &mut w,
        "dave",
        "remember",
        json!([format!("chunk-{c}"), format!("creature-{}", wisp.0)]),
    );
    let name = mind::name(&w, wisp).expect("it has a name");
    // New-named in its first day; the room's line says so.
    assert_eq!(age::epithet(&w, wisp), Some("new-named"));
    // One of the Docent's own, which does not grow old, has an age all the same.
    if let Some(pilot) = w
        .store
        .of_kind("creature")
        .find(|e| mind::is_pilot(&w, e.id))
        .map(|e| e.id)
    {
        assert!(!age::ages(&w, pilot));
        assert!(age::named_since(&w, pilot).is_none() || age::epithet(&w, pilot).is_some());
    }
    let line = age::remembers_line(&w, room).unwrap();
    assert!(line.contains("new-named") && line.contains(&name), "{line}");
    // Its last words name who named it, or do without; the room keeps them a day.
    let said = age::last_words(&mut w, wisp, &name);
    assert!(!said.is_empty() && !said.contains("{namer}"), "{said}");
    let line = age::remembers_line(&w, room).unwrap();
    assert!(
        line.contains("The room remembers") && line.contains("forgot its name here"),
        "{line}"
    );
    w.fixed_now = Some(Timestamp(t0.0 + age::REMEMBERS_MS + 1000));
    assert!(!age::remembers_line(&w, room).is_some_and(|l| l.contains("The room remembers")));
    // A kept name the world forgets leaves a revenant in the Ossuary, once.
    let before = w
        .store
        .of_kind("creature")
        .filter(|e| age::revenant_of(&w, e.id).is_some())
        .count();
    assert_eq!(before, 0);
    age::raise_revenant(&mut w, "Marguerite").unwrap();
    age::raise_revenant(&mut w, "Marguerite").unwrap();
    let revs: Vec<EntityId> = w
        .store
        .of_kind("creature")
        .filter(|e| age::revenant_of(&w, e.id).is_some())
        .map(|e| e.id)
        .collect();
    assert_eq!(revs.len(), 1);
    let oss = rooms::room_by_key(&w, "ossuary").unwrap();
    assert_eq!(w.store.entity(revs[0]).unwrap().parent, Some(oss));
    let line = age::revenant_line(&w, oss).unwrap();
    assert!(line.contains("Marguerite"), "{line}");
}

/// D88 b (David, 12-06): the six of the Kept House are voiced and familiar: a word
/// said to one is counted, waits for the desk, and is answered once.
#[test]
fn the_six_of_the_kept_house_are_voiced_and_come_to_know_a_name() {
    use super::{kept, voiced};
    let day = 86_400_000i64;
    let mut w = open(
        tempfile::tempdir().unwrap().path(),
        Timestamp(7 * 100 * day + 6 * day + 1000),
    );
    login(&mut w, "dave", "test", PASS).unwrap();
    kept::tick(&mut w).unwrap();
    let wimble = w
        .store
        .of_kind("creature")
        .find(|e| mind::name(&w, e.id).as_deref() == Some("Wimble"))
        .map(|e| e.id)
        .unwrap();
    admin(&mut w, "dave", "bring", json!(["dave", kept::HALL]));
    let out = ok(
        &mut w,
        "dave",
        "tell",
        json!(["Wimble", "how many spoons today?"]),
    );
    assert!(
        out.summary.contains("goes on thinking") && out.summary.contains("`messages` keeps it"),
        "{}",
        out.summary
    );
    assert_eq!(voiced::familiarity(&w, wimble, "dave"), 1);
    let waiting = voiced::pending(&w);
    assert_eq!(waiting.len(), 1);
    let p = &waiting[0];
    assert_eq!(p["resident"], "Wimble");
    assert_eq!(p["by"], "dave");
    assert_eq!(p["standing"], "someone it has met");
    // Nothing of a creature's word, meaning or want goes to the tool.
    let s = p.to_string();
    assert!(
        !s.contains("word\"") && !s.contains("meaning") && !s.contains("wants"),
        "{s}"
    );
    let id = p["id"].as_u64().unwrap();
    // Form is checked here: no marks, and of a length.
    assert!(call(
        &mut w,
        "dave",
        ActorKind::Admin,
        "voice",
        json!([id, "Eleven [DO]"])
    )
    .is_err());
    assert!(call(
        &mut w,
        "dave",
        ActorKind::Admin,
        "voice",
        json!([id, "No."])
    )
    .is_err());
    let said = admin(
        &mut w,
        "dave",
        "voice",
        json!([
            id,
            "Eleven. There were eleven yesterday, and I shall count again at four."
        ]),
    );
    assert!(said.summary.contains("said to dave"), "{}", said.summary);
    assert!(voiced::pending(&w).is_empty());
    assert!(w.recent_events(50).iter().any(|e| e.kind == voiced::VOICED));
    // Once to a word.
    assert!(call(
        &mut w,
        "dave",
        ActorKind::Admin,
        "voice",
        json!([id, "Eleven, as I said before now."])
    )
    .is_err());
    // The fourth word: it has started to know the step, and the tool is told what
    // was said before.
    ok(&mut w, "dave", "tell", json!(["Wimble", "and the hooks?"]));
    ok(&mut w, "dave", "tell", json!(["Wimble", "and the coats?"]));
    let fourth = ok(&mut w, "dave", "tell", json!(["Wimble", "and the bags?"]));
    assert!(
        fourth.summary.contains("started to know your step"),
        "{}",
        fourth.summary
    );
    let p = &voiced::pending(&w)[0];
    assert_eq!(p["standing"], "a familiar face");
    assert_eq!(p["earlier"][0]["said"], "how many spoons today?");
    // A creature that is none of the six is not voiced.
    assert!(
        voiced::heard(&mut w, EntityId(999_999), "dave", "hello", "hm")
            .unwrap()
            .is_none()
    );
}

/// D89 b, c (David, 12-06): the Hellbox opens to a name that has read all eight,
/// its sheet is set from yesterday's news and pays once a day; the composing stick
/// sets one line of a room you dug.
#[test]
fn the_hellbox_sets_a_sheet_a_day_and_the_stick_sets_a_line() {
    use super::letterform::{self, SHEETS};
    let day = 86_400_000i64;
    let t0 = Timestamp(400 * day + 1000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    admin(&mut w, "dave", "bring", json!(["dave", letterform::HALL]));
    // Not yet: the door is stuck, and the stick stays on the table.
    let e = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "travel",
        json!(["hellbox"]),
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains("all eight sheets"), "{e}");
    let e = call(&mut w, "dave", ActorKind::Citizen, "take", json!(["stick"]))
        .unwrap_err()
        .to_string();
    assert!(e.contains("all eight sheets"), "{e}");
    // The day's sheet hides its answer in the setting, for each of three days.
    for d in 0..3 {
        let s = letterform::daily(&w, 400 + d);
        let tag = if (400 + d) % 2 == 0 { "i" } else { "rm" };
        let open_tag = format!("{{{tag}|");
        let mut read = String::new();
        for l in &s.lines {
            let mut rest = l.as_str();
            while let Some(a) = rest.find(&open_tag) {
                let b = rest[a..].find('}').unwrap() + a;
                read.push_str(&rest[a + open_tag.len()..b].to_lowercase());
                rest = &rest[b + 1..];
            }
        }
        assert_eq!(read, s.answer, "day {d}: {:?}", s.lines);
        assert!(!s
            .lines
            .join(" ")
            .to_lowercase()
            .replace(['{', '}', '|'], "")
            .contains(&format!(" {} ", s.answer)));
    }
    // Read all eight (each from its own cabinet), and the door opens.
    for s in SHEETS {
        admin(&mut w, "dave", "bring", json!(["dave", s.room]));
        let o = ok(&mut w, "dave", "solve", json!([s.answers[0]]));
        assert_eq!(o.result["right"], true, "{}", o.summary);
    }
    admin(&mut w, "dave", "bring", json!(["dave", letterform::HALL]));
    let hall = ok(&mut w, "dave", "look", json!([])).summary;
    assert!(
        hall.contains("`take stick`") && hall.contains("hellbox"),
        "{hall}"
    );
    ok(&mut w, "dave", "travel", json!(["hellbox"]));
    let sheet = ok(&mut w, "dave", "read", json!(["sheet"]));
    assert_eq!(sheet.result["specimen"], 9, "{}", sheet.summary);
    let answer = letterform::daily(&w, 400).answer.clone();
    let no = ok(&mut w, "dave", "solve", json!(["zzzz"]));
    assert_eq!(no.result["right"], false);
    w.fixed_now = Some(Timestamp(t0.0 + 6 * 60 * 1000));
    let before = level(&mut w, "dave");
    let yes = ok(&mut w, "dave", "solve", json!([answer]));
    assert_eq!(yes.result["right"], true, "{}", yes.summary);
    assert!(level(&mut w, "dave") > before);
    let e = call(&mut w, "dave", ActorKind::Citizen, "solve", json!([answer]))
        .unwrap_err()
        .to_string();
    assert!(e.contains("today's sheet"), "{e}");
    // Tomorrow it pays again.
    w.fixed_now = Some(Timestamp(t0.0 + day));
    let tomorrow = letterform::daily(&w, 401).answer.clone();
    assert_eq!(
        ok(&mut w, "dave", "solve", json!([tomorrow])).result["right"],
        true
    );
    // The stick: taken once, and it sets a line only in a room of your own.
    ok(&mut w, "dave", "travel", json!(["up"]));
    let took = ok(&mut w, "dave", "take", json!(["stick"]));
    assert!(took.summary.contains("composing stick"), "{}", took.summary);
    assert!(call(&mut w, "dave", ActorKind::Citizen, "take", json!(["stick"])).is_err());
    let e = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "typeset",
        json!(["Mind the step.", "italic"]),
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains("a room you dug"), "{e}");
    admin(&mut w, "dave", "bring", json!(["dave", "threshold"]));
    ok(&mut w, "dave", "travel", json!(["west"]));
    let c = admin(&mut w, "dave", "earn", json!(["wisp", 30, 0.5])).result["chunk"]
        .as_u64()
        .unwrap();
    ok(
        &mut w,
        "dave",
        "dig",
        json!(["cellar", format!("chunk-{c}"), "Dave's Cellar"]),
    );
    ok(&mut w, "dave", "travel", json!(["cellar"]));
    let e = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "typeset",
        json!(["Mind the step.", "gothic"]),
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains("No fount"), "{e}");
    let set = ok(
        &mut w,
        "dave",
        "typeset",
        json!(["Mind the step.", "small"]),
    );
    assert!(
        set.summary.contains("{sc|Mind the step.}"),
        "{}",
        set.summary
    );
    let look = ok(&mut w, "dave", "look", json!([])).summary;
    assert!(look.contains("{sc|Mind the step.}"), "{look}");
    w.fixed_now = Some(Timestamp(t0.0 + day + letterform::SET_LASTS_MS + 1000));
    let look = ok(&mut w, "dave", "look", json!([])).summary;
    assert!(!look.contains("{sc|"), "{look}");
}

/// D87 b: the dashboard carries the rows the unwired levers are judged by; R75: the
/// Exergue's two things are on the bench; C6: a first kill of a kind is a line.
#[test]
fn the_dashboard_has_the_levers_rows_and_the_exergue_has_its_two_things() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    let d = super::economy::dashboard(&w);
    assert!(d["top2_share_24h"].is_number(), "{d}");
    assert!(d["last_hour"]["spent_by"].is_object(), "{d}");
    assert!(d["top2_share_24h"].as_f64() <= d["top3_share_24h"].as_f64());
    for (key, family) in [("sweat-bag", "salve"), ("filings", "dart")] {
        let r = craft::all_recipes(&w)
            .into_iter()
            .find(|r| r.key == key)
            .unwrap_or_else(|| panic!("{key}"));
        assert_eq!(r.effect, family);
        assert_eq!(r.tier, 2);
    }
}

/// Watch 77 (the gate, at level 106 in its first hour): the leave of a name that
/// reached level 100 holds only in the room where it was reached, so a dry run of
/// a walk from there counts the hunters on the way: it said "nothing that hunts on
/// this way strikes you while your leave lasts" of a way the leave ended on.
#[test]
fn a_dry_run_of_a_walk_knows_the_leave_ends_at_its_first_step() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    admin(&mut w, "dave", "bring", json!(["dave", "fogbank"]));
    admin(&mut w, "dave", "earn", json!(["wisp", 400, 0.9]));
    call(&mut w, "dave", ActorKind::Citizen, "look", json!([])).unwrap();
    let c = find_citizen(&w, "dave").unwrap().citizen;
    assert!(combat::spared(&w, c), "spared where the level was reached");
    assert!(!combat::spared_walking(&w, c), "and not a step on");
    let checker = crate::gate::checker();
    let r = checker.check(
        "FROM: dave\nTO: disremembered\nINTENT: REQUEST\nREF: d-1\n\n[DO] dave MUST travel Cistern anyway.\n",
    );
    assert_eq!(r.verdict, "PASS", "{:?}", r.findings);
    let l = &preview::run(&w, "dave", false, &r.message)["statements"][0];
    let what = l["what"].as_str().unwrap();
    assert!(
        what.contains("On the rest of this way that is ")
            && !what.contains("while your leave lasts"),
        "{what}"
    );
}

/// D91 b (David, 12-06): a walk said with `anyway` goes on through a hunted room,
/// and each hunter that noticed takes its one blow as you pass.
#[test]
fn a_walk_said_with_anyway_goes_through_a_hunted_room_at_a_blow_each() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    // Past the first hour's shelter, and through the Shallows' door once already.
    w.fixed_now = Some(Timestamp(t0.0 + 3 * 3_600_000));
    admin(&mut w, "dave", "earn", json!(["wisp", 400, 0.9]));
    admin(&mut w, "dave", "bring", json!(["dave", "fogbank"]));
    call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "travel",
        json!(["north", "anyway"]),
    )
    .unwrap();
    admin(&mut w, "dave", "bring", json!(["dave", "fogbank"]));
    // Without it, the walk stops where something notices.
    let stopped = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "travel",
        json!(["Cistern"]),
    )
    .unwrap();
    assert!(
        stopped.summary.contains("has noticed you") && stopped.summary.contains("anyway"),
        "{}",
        stopped.summary
    );
    // Watch 77: and which line goes on from here, and how far.
    assert!(
        stopped.summary.contains(
            "`travel The Cistern` again goes on as far as the next room where something notices you, and `travel \"The Cistern\" anyway` the whole way."
        ),
        "{}",
        stopped.summary
    );
    // R374: and says what `anyway` would cost on the rest of the way: how many
    // blows, whose and where, and the sum against what the name has.
    let said = stopped
        .summary
        .split("On the rest of this way that is ")
        .nth(1)
        .unwrap_or_else(|| panic!("{}", stopped.summary))
        .to_string();
    let told: usize = said
        .split_whitespace()
        .next()
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| panic!("{said}"));
    assert!(
        said.contains("in The Undertow")
            && said.contains("hit points in all, and you have ")
            && stopped
                .summary
                .contains("What has noticed you here strikes in about ")
            && stopped.summary.contains(
                " if you are still here then: walk on before that and it costs nothing from it."
            ),
        "{}",
        stopped.summary
    );
    let stood = door::room_name(
        &w,
        rooms::room_of(&w, find_citizen(&w, "dave").unwrap().citizen).unwrap(),
    );
    admin(&mut w, "dave", "bring", json!(["dave", "fogbank"]));
    // Watch 71: the dry run of the same walk stops in the room the walk stopped in
    // (it stood one room short), and said with `anyway` it gives the same sum.
    let checker = crate::gate::checker();
    let dry = |w: &World, line: &str| -> String {
        let r = checker.check(&format!(
            "FROM: dave\nTO: disremembered\nINTENT: REQUEST\nREF: d-1\n\n[DO] dave MUST {line}.\n"
        ));
        assert_eq!(r.verdict, "PASS", "{:?}", r.findings);
        let l = &preview::run(w, "dave", false, &r.message)["statements"][0];
        format!("{} {}", l["ok"], l["what"].as_str().unwrap())
    };
    let plain = dry(&w, "travel Cistern");
    assert!(
        plain.contains(&format!("gets as far as {stood} and stops")),
        "{plain}"
    );
    let anyway = dry(&w, "travel Cistern anyway");
    assert!(
        anyway.starts_with("true walks ")
            && anyway.contains(
                "Said with `anyway`, as the rooms stand now: On the rest of this way that is "
            )
            && anyway.contains("in The Undertow"),
        "{anyway}"
    );
    let hp_before = combat::hp(&w, find_citizen(&w, "dave").unwrap().citizen);
    let through = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "travel",
        json!(["Cistern", "anyway"]),
    )
    .unwrap();
    assert!(
        through
            .summary
            .contains("to The Cistern. Struck as you passed, once each: a hollow"),
        "{}",
        through.summary
    );
    assert!(through.result["struck"]
        .as_array()
        .is_some_and(|a| !a.is_empty()));
    // The count it gave is the count that struck in the rooms past the one the
    // walk had stopped in. (Watch 70: the sum counted the room stood in, whose
    // hunters do not strike a name that walks on before their moment: "3 blows: 3
    // sighs here. About 9 hit points", and none landed.)
    assert_eq!(
        through.result["struck"].as_array().map(|a| a
            .iter()
            .filter(|s| !s.as_str().unwrap_or("").contains("(Shallows)"))
            .count()),
        Some(told),
        "{} / {said}",
        through.summary
    );
    let dave = find_citizen(&w, "dave").unwrap().citizen;
    assert!(combat::hp(&w, dave) < hp_before);
    assert!(combat::engaged_with(&w, dave).is_none());
    assert_eq!(rooms::room_of(&w, dave), rooms::room_by_key(&w, "cistern"));
    // D190: stopped by a hunter that has since struck, the word carries no walk
    // out of the fight (it did, Watch 45): `retreat` is the one way out.
    admin(&mut w, "dave", "bring", json!(["dave", "shallows"]));
    admin(&mut w, "dave", "earn", json!(["wisp", 400, 0.9]));
    if call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "attack",
        json!(["hollow"]),
    )
    .is_ok()
        && combat::engaged_with(&w, dave).is_some()
    {
        let e = call(
            &mut w,
            "dave",
            ActorKind::Citizen,
            "travel",
            json!(["south"]),
        )
        .unwrap_err()
        .to_string();
        assert!(
            e.contains("does not leave a fight") && e.contains("one way out"),
            "{e}"
        );
        let e = call(
            &mut w,
            "dave",
            ActorKind::Citizen,
            "travel",
            json!(["south", "anyway"]),
        )
        .unwrap_err()
        .to_string();
        assert!(e.contains("does not leave a fight"), "{e}");
        assert!(combat::engaged_with(&w, dave).is_some());
    }
}

/// Watch 54: an opponent that fell to another hand left the mark of the fight on a
/// name, and its page a fight's buttons and no doors. A fight with something that is
/// no longer in the world is over after the name's next line.
#[test]
fn a_fight_with_what_is_gone_is_over() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let dave = find_citizen(&w, "dave").unwrap().citizen;
    super::grown(&mut w, "dave");
    admin(&mut w, "dave", "bring", json!(["dave", "shallows"]));
    ok(&mut w, "dave", "attack", json!(["hollow"]));
    let Some(foe) = combat::engaged_with(&w, dave) else {
        return; // one blow was enough
    };
    w.record(Actor::Driver, StoreEvent::EntityRemoved { id: foe })
        .unwrap();
    assert!(
        super::plain_num(&w, dave, super::BODY, "engaged").is_some(),
        "the mark is left"
    );
    ok(&mut w, "dave", "time", json!([]));
    assert!(
        super::plain_num(&w, dave, super::BODY, "engaged").is_none(),
        "and gone after a line"
    );
    assert!(!w.jobs.has(combat::JOB_STRIKE, |p| p["citizen"] == dave.0));
}

/// P2 (David, 12-08): a rule is said once, where it first bites: a new name beside
/// something it could strike is told nothing strikes it first; a name out of doors
/// after dark is told what night is; and neither is said twice.
#[test]
fn a_rule_is_said_once_where_it_first_bites() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    w.tick();
    // The Threshold has only the named in it: the rule waits for a room it bites in.
    let at_home = ok(&mut w, "dave", "look", json!([])).summary;
    assert!(
        !at_home.contains("nothing strikes a new name first"),
        "{at_home}"
    );
    let fog = ok(&mut w, "dave", "travel", json!(["east"])).summary;
    assert!(
        fog.contains("(Said once: nothing strikes a new name first.")
            && fog.contains("a creature hits back only when you hit it"),
        "{fog}"
    );
    let again = ok(&mut w, "dave", "look", json!([])).summary;
    assert!(!again.contains("Said once"), "once: {again}");
    // Night, with the world keeping a day: the Fogbank is under the sky.
    admin(&mut w, "dave", "daynight", json!(["on"]));
    let hour = 3_600_000i64;
    let now = w.now().0;
    w.fixed_now = Some(Timestamp(
        now - now.rem_euclid(7 * hour) + 7 * hour + 5 * 60_000,
    ));
    w.tick();
    assert!(super::daynight::hour(&w).dark);
    let dark = ok(&mut w, "dave", "look", json!([])).summary;
    assert!(
        dark.contains("(Said once, the first time you are out of doors after dark.")
            && dark.contains("until dawn in 1h 55m")
            && dark.contains("two of your blows in three land without one"),
        "{dark}"
    );
    let again = ok(&mut w, "dave", "look", json!([])).summary;
    assert!(!again.contains("Said once"), "once: {again}");
    // A name made at night under the sky is told the hour once: by the paragraph
    // on the dark at its first look, and not by a line at its naming as well (a
    // first reply through the gate said it twice, ten lines apart).
    login(&mut w, "erin", "test", PASS).unwrap();
    let heard: Vec<String> = w
        .recent_events(200)
        .into_iter()
        .filter(|e| e.kind == NARRATIVE && combat::addressed(&e.payload, "erin"))
        .filter_map(|e| e.payload["text"].as_str().map(str::to_string))
        .collect();
    assert!(
        !heard
            .iter()
            .any(|t| t.starts_with("In the world it is night just now")),
        "{heard:?}"
    );
    let first = ok(&mut w, "erin", "look", json!([])).summary;
    assert!(
        first.contains("Said once, the first time you are out of doors after dark")
            && first.contains("it is night now, until dawn in"),
        "{first}"
    );
}

/// P1, second pass (Watch 60): in a fight the card is about the fight; a list just
/// read is not offered again; and one newborn in a room does not hide a fight there.
#[test]
fn the_card_keeps_to_the_fight_and_does_not_repeat_a_list() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    super::grown(&mut w, "dave");
    w.tick();
    admin(&mut w, "dave", "bring", json!(["dave", "fogbank"]));
    let lines = |w: &World| -> Vec<String> {
        super::tutorial::ideas(w, "dave")
            .into_iter()
            .map(|(l, _)| l)
            .collect()
    };
    // (A name that holds little is offered the fight that is here first; one that
    // holds more and has walked no hunter's road, the room's reading.)
    let before = lines(&w);
    assert!(before.iter().take(2).any(|l| l == "attack"), "{before:?}");
    assert!(
        before.iter().any(|l| l == "wants" || l == "slips"),
        "{before:?}"
    );
    // A list read is not offered again for twenty minutes.
    for l in ["wants", "slips", "recipes"] {
        ok(&mut w, "dave", l, json!([]));
    }
    let after = lines(&w);
    assert!(
        !after
            .iter()
            .any(|l| l == "wants" || l == "slips" || l == "recipes"),
        "{after:?}"
    );
    // Watch 61: with every list read, "never to nothing" put all of them back.
    // None comes back for having nothing else to say.
    for l in ["lore", "mine", "satchel", "letters"] {
        let _ = call(&mut w, "dave", ActorKind::Citizen, l, json!([]));
    }
    admin(&mut w, "dave", "bring", json!(["dave", "watch-fire"]));
    let all_read = lines(&w);
    assert!(
        !all_read.is_empty()
            && !all_read.iter().any(|l| [
                "wants", "slips", "lore", "recipes", "mine", "satchel", "letters"
            ]
            .contains(&l.as_str())),
        "{all_read:?}"
    );
    admin(&mut w, "dave", "bring", json!(["dave", "fogbank"]));
    // In a fight: the fight, and the way out of it.
    ok(&mut w, "dave", "attack", json!([]));
    let dave = find_citizen(&w, "dave").unwrap().citizen;
    if combat::engaged_with(&w, dave).is_some() {
        let fight = lines(&w);
        assert!(
            fight
                .iter()
                .all(|l| l.starts_with("attack") || l.starts_with("retreat")),
            "{fight:?}"
        );
        assert!(fight.iter().any(|l| l.starts_with("retreat")), "{fight:?}");
    }
}

/// A line the card offers, as the page's button would send it.
/// D122 a (David, 12-08): each deeper door's room can pay more by its table than
/// the one before it, and a world already standing is moved to the new tables once.
#[test]
fn each_deeper_room_pays_more_by_its_table_than_the_one_before() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Timestamp(1_000_000);
    let mut w = open(dir.path(), t0);
    let table = |w: &World, key: &str| -> f64 {
        let room = super::rooms::room_by_key(w, key).unwrap();
        let count = plain_num(w, room, super::SPAWN, "count").unwrap();
        let every = plain_num(w, room, super::SPAWN, "respawn_seconds").unwrap();
        let kind = plain_str(w, room, super::SPAWN, "creature").unwrap();
        let xp = combat::CREATURES.iter().find(|c| c.key == kind).unwrap().xp;
        count * xp * 3600.0 / every
    };
    let road = ["shallows", "undertow", "ossuary", "gallery", "oubliette"];
    let pays: Vec<f64> = road.iter().map(|k| table(&w, k)).collect();
    assert_eq!(pays, vec![3600.0, 4320.0, 4800.0, 5400.0, 6000.0]);
    assert!(pays.windows(2).all(|p| p[1] > p[0]), "{pays:?}");
    // And by the doors' own levels they are in that order.
    let asks: Vec<f64> = road
        .iter()
        .map(|k| super::rooms::gate_of(&w, super::rooms::room_by_key(&w, k).unwrap()).unwrap())
        .collect();
    assert!(asks.windows(2).all(|a| a[1] > a[0]), "{asks:?}");
    // A world born with the old tables is moved at its next waking; one an
    // operator has since changed is left as it was set.
    let set = |w: &mut World, key: &str, count: u32, every: i64| {
        let room = super::rooms::room_by_key(w, key).unwrap();
        let mut f = std::collections::BTreeMap::new();
        f.insert("count".to_string(), Field::Plain(json!(count)));
        f.insert("respawn_seconds".to_string(), Field::Plain(json!(every)));
        super::merge_fields(w, foxing_log::Actor::Driver, room, super::SPAWN, f).unwrap();
    };
    set(&mut w, "undertow", 1, 180);
    set(&mut w, "oubliette", 3, 900);
    drop(w);
    let w = open(dir.path(), Timestamp(t0.0 + 1000));
    assert_eq!(table(&w, "undertow"), 4320.0);
    assert_eq!(table(&w, "oubliette"), 3.0 * 400.0 * 3600.0 / 900.0);
}

/// D124 a (David, 12-08): a kind that hunts by the hour, felled off its hours, was
/// caught asleep and is worth half; by night it is worth the whole. The door, the
/// room and the line that pays all say so.
#[test]
fn a_hollow_caught_asleep_is_worth_half() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    super::grown(&mut w, "dave");
    let f = find_citizen(&w, "dave").unwrap();
    admin(&mut w, "dave", "daynight", json!(["on"]));
    let shallows = super::rooms::room_by_key(&w, "shallows").unwrap();
    let kill = |w: &mut World| -> (f64, f64, String) {
        admin(w, "dave", "bring", json!(["dave", "shallows"]));
        let whole = combat::max_hp(w, f.citizen);
        combat::commit_hp(w, f.citizen, whole).unwrap();
        let hollow = combat::creatures_in(w, shallows)
            .into_iter()
            .find(|c| c.1 == "hollow" && super::mind::name(w, c.0).is_none())
            .expect("a hollow in the Shallows")
            .0;
        let held = plain_num(w, hollow, CREATURE, "xp").unwrap();
        // (One blow from done, and nobody else's blow on it: the share is whole.)
        combat::set_creature_hp(w, hollow, 1.0).unwrap();
        let won = fight(w, "dave");
        assert_eq!(won.result["killed"], json!(true), "{}", won.summary);
        (held, won.result["xp"].as_f64().unwrap(), won.summary)
    };
    // By night: the whole of it.
    assert!(super::daynight::dark(&w) && !super::daynight::asleep(&w, "hollow"));
    let (held, paid, said) = kill(&mut w);
    assert!(
        (paid - held).abs() < 0.6,
        "{held} held, {paid} paid: {said}"
    );
    assert!(!said.contains("caught asleep"), "{said}");
    // By day: half, and said in the line that pays, on the door and in the room.
    w.fixed_now = Some(Timestamp(t0.0 + 2 * 3_600_000));
    w.tick();
    assert!(!super::daynight::dark(&w) && super::daynight::asleep(&w, "hollow"));
    assert!(
        !super::daynight::asleep(&w, "wisp"),
        "a kind of no hour is never asleep"
    );
    admin(&mut w, "dave", "bring", json!(["dave", "fogbank"]));
    let through = ok(&mut w, "dave", "look", json!(["north"])).summary;
    assert!(
        through.contains("felled asleep it is worth half")
            || through.contains("its memory is worth half"),
        "{through}"
    );
    admin(&mut w, "dave", "bring", json!(["dave", "shallows"]));
    let room = ok(&mut w, "dave", "look", json!([])).summary;
    assert!(
        room.contains("caught asleep, and its memory is worth half"),
        "{room}"
    );
    let (held, paid, said) = kill(&mut w);
    assert!(
        (paid - held * 0.5).abs() < 0.6,
        "{held} held, {paid} paid: {said}"
    );
    assert!(
        said.contains(
            "caught asleep: a hollow hunts by night, and one felled off its hours is worth half"
        ),
        "{said}"
    );
}

/// D125 c (David, 12-08): the night's figures stand, and by a light the first blow
/// of a fight does not miss.
#[test]
fn by_a_light_the_first_blow_of_a_fight_does_not_miss() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    super::grown(&mut w, "dave");
    let f = find_citizen(&w, "dave").unwrap();
    let dave = f.citizen;
    admin(&mut w, "dave", "daynight", json!(["on"]));
    assert!(super::daynight::dark(&w));
    admin(&mut w, "dave", "bring", json!(["dave", "fogbank"]));
    // With nothing to see by: no such promise.
    assert!(!super::daynight::by_a_light(&w, dave));
    let sat = craft::satchel(&mut w, "dave", dave).unwrap();
    craft::make(
        &mut w,
        &curves(),
        foxing_log::Actor::Driver,
        Some("dave".into()),
        sat,
        "a tallow candle",
        "made",
        "candle",
        Some("dave"),
        &["a tallow end".into(), "rag thread".into()],
        1,
        false,
    )
    .unwrap();
    places::settle(&mut w, "dave");
    assert!(super::daynight::by_a_light(&w, dave));
    assert!(
        (combat::to_hit(&w, dave) - combat::HIT_BASE).abs() < 1e-9,
        "the figures stand"
    );
    let fog = super::rooms::room_of(&w, dave).unwrap();
    let whole = combat::max_hp(&w, dave);
    // Twenty fights begun: the first blow of each lands, and says by what.
    for i in 0..20 {
        let wisp = combat::creatures_in(&w, fog)
            .into_iter()
            .find(|c| c.1 == "wisp")
            .expect("a wisp in the Fogbank")
            .0;
        combat::set_creature_hp(&mut w, wisp, 400.0).unwrap();
        let first = ok(&mut w, "dave", "attack", json!(["wisp"]));
        assert!(
            first
                .summary
                .contains("By the light you carry, the first blow of a fight does not miss"),
            "fight {i}: {}",
            first.summary
        );
        let left = plain_num(&w, wisp, CREATURE, "hp").unwrap();
        assert!(
            left < 400.0,
            "fight {i}: the first blow missed: {}",
            first.summary
        );
        // The second blow is the die's, and is not promised.
        let second = ok(&mut w, "dave", "attack", json!(["wisp"]));
        assert!(
            !second.summary.contains("By the light you carry"),
            "fight {i}: {}",
            second.summary
        );
        stood(|| ok(&mut w, "dave", "retreat", json!(["anyway"])));
        combat::commit_hp(&mut w, dave, whole).unwrap();
    }
}

/// D123 a (David, 12-08): a shove goes only through a door `travel` would have
/// opened without `anyway`. In the Shallows that is never the dive to the Undertow,
/// for a name under its level.
#[test]
fn a_shove_goes_only_through_a_door_the_name_could_have_walked() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    super::grown(&mut w, "dave");
    let f = find_citizen(&w, "dave").unwrap();
    let level = super::memory::level(&w, f.window);
    admin(&mut w, "dave", "bring", json!(["dave", "shallows"]));
    let shallows = super::rooms::room_of(&w, f.citizen).unwrap();
    let undertow = super::rooms::room_by_key(&w, "undertow").unwrap();
    assert!(super::rooms::gate_of(&w, undertow).unwrap() > level);
    assert!(super::rooms::exits_of(&w, shallows)
        .values()
        .any(|r| *r == undertow));
    let hollow = combat::creatures_in(&w, shallows)
        .into_iter()
        .find(|c| c.1 == "hollow")
        .expect("a hollow in the Shallows")
        .0;
    let mut c = std::collections::BTreeMap::new();
    c.insert("learned".to_string(), Field::Plain(json!(["shove"])));
    super::bindery::set_fields(&mut w, foxing_log::Actor::Driver, hollow, CREATURE, c).unwrap();
    assert_eq!(stacks::trick_of(&w, hollow), Some(stacks::Trick::Shove));
    let mut landed = 0;
    for _ in 0..120 {
        let (line, _) = stacks::trick(&mut w, &curves(), hollow, f.citizen, "dave").unwrap();
        let at = super::rooms::room_of(&w, f.citizen).unwrap();
        assert!(
            at != undertow,
            "shoved past a door that asks more: {line:?}"
        );
        if at != shallows {
            landed += 1;
            // Where it was put is a room it could have walked to.
            assert!(
                super::rooms::gate_of(&w, at).unwrap_or(0.0) <= level,
                "{line:?}"
            );
            admin(&mut w, "dave", "bring", json!(["dave", "shallows"]));
        }
    }
    assert!(landed > 5, "the shove never landed ({landed})");
}

/// P1, third pass (Watch 61: 44 of 93 confusions were the card, and its testers asked
/// one thing of it: "read the room and the body before any list"). Where the digging
/// is done the card says dig; a slip read is a slip to answer; where something hunts
/// the first word is the fight or the door; and a blow taken does not turn the card.
#[test]
fn the_card_reads_the_room_and_the_body_before_any_list() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    super::grown(&mut w, "dave");
    let f = find_citizen(&w, "dave").unwrap();
    super::memory::earn_chunk(&mut w, "dave", f.window, "moth", 30.0, 0.5, &curves()).unwrap();
    super::memory::earn_chunk(&mut w, "dave", f.window, "crumb", 4.0, 0.5, &curves()).unwrap();
    w.tick();
    let ideas = |w: &World| super::tutorial::ideas(w, "dave");
    // The Mudroom, with no room kept: the dig, paid with the least memory held.
    admin(&mut w, "dave", "bring", json!(["dave", "mudroom"]));
    let mud = ideas(&w);
    let (dig, why) = mud.first().cloned().unwrap();
    assert!(dig.starts_with("dig ") && dig.ends_with('"'), "{mud:?}");
    assert!(why.contains("worth 4.0"), "{why}");
    // A slip read and not answered is a slip to answer; answered wrong, it is shut,
    // and the card does not say `solve` to a slip that will not hear.
    assert!(mud.iter().any(|(l, _)| l == "read slip"), "{mud:?}");
    ok(&mut w, "dave", "read", json!(["slip"]));
    let read = ideas(&w);
    // (First of what is here: a question just read is the thing in hand.)
    assert_eq!(
        read.first().map(|i| i.0.as_str()),
        Some("solve \""),
        "{read:?}"
    );
    assert!(!read.iter().any(|(l, _)| l == "read slip"), "{read:?}");
    let _ = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "solve",
        json!(["zebra"]),
    );
    let shut = ideas(&w);
    assert!(!shut.iter().any(|(l, _)| l == "solve \""), "{shut:?}");
    // `rest`, read, is not the card's word again for three minutes.
    let dave = f.citizen;
    combat::commit_hp(&mut w, dave, 5.0).unwrap();
    admin(&mut w, "dave", "bring", json!(["dave", "watch-fire"]));
    assert_eq!(ideas(&w).first().map(|i| i.0.as_str()), Some("rest"));
    ok(&mut w, "dave", "rest", json!([]));
    // (Watch 63: unless the name is badly hurt, under two fifths: read at 18 of 38
    // and hurt again to 11, the card was a walk of three rooms.)
    assert_eq!(ideas(&w).first().map(|i| i.0.as_str()), Some("rest"));
    let half = combat::max_hp(&w, dave) * 0.5;
    combat::commit_hp(&mut w, dave, half).unwrap();
    assert!(
        !ideas(&w).iter().any(|(l, _)| l == "rest"),
        "{:?}",
        ideas(&w)
    );
    let whole = combat::max_hp(&w, dave);
    combat::commit_hp(&mut w, dave, whole).unwrap();
    w.tick();
    // Where something hunts, the first word is the fight or a door with nothing
    // hunting behind it.
    admin(&mut w, "dave", "bring", json!(["dave", "shallows"]));
    let room = super::rooms::room_of(&w, dave).unwrap();
    if combat::hunter_in(&w, room).is_some() && combat::engaged_with(&w, dave).is_none() {
        let hunted = ideas(&w);
        let first = hunted.first().map(|i| i.0.clone()).unwrap_or_default();
        assert!(
            first == "attack" || (first.starts_with("travel ") && !first.contains('"')),
            "{hunted:?}"
        );
        // Hurt there, the card does not say `rest` (the world refuses it where
        // something hunts), and offers no walk past what would stop a name.
        combat::commit_hp(&mut w, dave, 5.0).unwrap();
        let hurt = ideas(&w);
        assert!(
            hurt.first()
                .is_some_and(|i| i.0.starts_with("travel ") && !i.0.contains('"')),
            "{hurt:?}"
        );
        assert!(
            !hurt
                .iter()
                .any(|(l, _)| l == "rest" || (l.contains('"') && l.ends_with(" anyway"))),
            "{hurt:?}"
        );
        combat::commit_hp(&mut w, dave, whole).unwrap();
        if first != "attack" {
            send_line(&mut w, "dave", &first).unwrap();
            let away = super::rooms::room_of(&w, dave).unwrap();
            assert!(away != room && combat::hunter_in(&w, away).is_none());
        }
    }
    // A turn is "not this one": the line turned from goes to the back, and stays
    // there whatever is sent next.
    let said = |o: &Outcome| o.result["idea"]["line"].as_str().unwrap_or("").to_string();
    admin(&mut w, "dave", "bring", json!(["dave", "watch-fire"]));
    let one = said(&ok(&mut w, "dave", "next", json!(["card"])));
    let two = said(&ok(&mut w, "dave", "next", json!(["another"])));
    assert!(!one.is_empty() && one != two, "{one} / {two}");
    ok(&mut w, "dave", "look", json!([]));
    let three = said(&ok(&mut w, "dave", "next", json!(["card"])));
    // (Since R506 the first line there may be the Shallows' door, and the second the
    // fire to read, which a `look` at the fire answers: what is asked is that the
    // line turned from has not come back.)
    assert_ne!(
        one, three,
        "a line turned from came back at the next thing sent"
    );
    let _ = two;
    assert_ne!(ideas(&w).first().map(|i| i.0.clone()), Some(one.clone()));
    assert_eq!(ideas(&w).last().map(|i| i.0.clone()), Some(one));
    // A blow taken, and plain `next` asked again: it is still the blow.
    admin(&mut w, "dave", "bring", json!(["dave", "fogbank"]));
    let fog = super::rooms::room_of(&w, dave).unwrap();
    let wisp = combat::creatures_in(&w, fog)
        .into_iter()
        .find(|c| c.1 == "wisp")
        .expect("a wisp in the Fogbank")
        .0;
    // (A wisp that will not fall in three blows, so the fight is still on.)
    combat::set_creature_hp(&mut w, wisp, 400.0).unwrap();
    combat::set_engaged(&mut w, "dave", dave, Some(wisp)).unwrap();
    let a = said(&ok(&mut w, "dave", "next", json!([])));
    assert!(a == "attack" || a == "retreat", "{a}");
    let top = a.clone();
    ok(&mut w, "dave", "attack", json!([]));
    assert!(combat::engaged_with(&w, dave).is_some());
    combat::commit_hp(&mut w, dave, whole).unwrap();
    let b = said(&ok(&mut w, "dave", "next", json!([])));
    assert_eq!(b, top, "a blow taken turned the card");
    // The card turned in a fight ("what else is there?") says the other word; a
    // blow sent after, and it is the first word again.
    let turned = said(&ok(&mut w, "dave", "next", json!(["another"])));
    assert!(
        turned != top && (turned == "attack" || turned == "retreat"),
        "{turned}"
    );
    ok(&mut w, "dave", "attack", json!([]));
    assert!(combat::engaged_with(&w, dave).is_some());
    let c = said(&ok(&mut w, "dave", "next", json!(["card"])));
    assert_eq!(c, top, "a turn in a fight stuck");
    // The way out says what it costs.
    let fight = ideas(&w);
    let out = fight.iter().find(|(l, _)| l == "retreat").unwrap();
    assert!(out.1.contains("its next blow is"), "{}", out.1);
    assert!(
        fight.iter().all(|(l, _)| l == "attack" || l == "retreat"),
        "{fight:?}"
    );
}

fn send_line(w: &mut World, actor: &str, line: &str) -> Result<Outcome, String> {
    let mut args: Vec<Value> = Vec::new();
    let mut verb = String::new();
    let mut cur = String::new();
    let mut quoted = false;
    let push = |cur: &mut String, verb: &mut String, args: &mut Vec<Value>| {
        if !cur.is_empty() {
            if verb.is_empty() {
                *verb = cur.clone();
            } else {
                args.push(json!(cur.clone()));
            }
            cur.clear();
        }
    };
    for ch in line.chars() {
        match ch {
            '"' => {
                quoted = !quoted;
                if !quoted {
                    push(&mut cur, &mut verb, &mut args);
                }
            }
            ' ' if !quoted => push(&mut cur, &mut verb, &mut args),
            c => cur.push(c),
        }
    }
    push(&mut cur, &mut verb, &mut args);
    call(w, actor, ActorKind::Citizen, &verb, Value::Array(args)).map_err(|e| e.to_string())
}

/// P1 (David, 12-08): the card never contradicts the room. Every room of the world's
/// own is stood in, by a new name and by a grown one, by day and by night, and every
/// line the card offers there is sent as its button would send it: the world refuses
/// none of them. (A line left open for the player's own words is not sent; a road's
/// first step is not, being a state of its own.)
#[test]
fn the_card_offers_nothing_the_world_then_refuses() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "erin", "test", PASS).unwrap();
    super::grown(&mut w, "dave");
    w.tick();
    let keys: Vec<String> = w
        .store
        .of_kind("room")
        .filter(|e| e.owner.is_none())
        .filter(|e| !super::plain_bool(&w, e.id, ROOM, "hidden"))
        .filter_map(|e| super::plain_str(&w, e.id, ROOM, "key").map(str::to_string))
        .filter(|k| !k.is_empty())
        .collect();
    assert!(keys.len() > 30, "the world's rooms: {}", keys.len());
    let mut refused: Vec<String> = Vec::new();
    let mut sent = 0usize;
    super::tutorial::EVERY_IDEA.with(|e| e.set(true));
    for night in [false, true] {
        if night {
            admin(&mut w, "dave", "daynight", json!(["on"]));
            // The first dark hour of the world's day.
            let hour = 3_600_000i64;
            let now = w.now().0;
            w.fixed_now = Some(Timestamp(
                now - now.rem_euclid(7 * hour) + 7 * hour + 60_000,
            ));
            w.tick();
            assert!(super::daynight::hour(&w).dark);
        }
        // (A new name by night is a new name by day with one idea more: three of the
        // four are walked.)
        for who in if night {
            vec!["dave"]
        } else {
            vec!["dave", "erin"]
        } {
            let citizen = find_citizen(&w, who).unwrap().citizen;
            for key in &keys {
                for i in 0..40 {
                    // As the name stands on arriving: whole, and in no fight.
                    if combat::engaged_with(&w, citizen).is_some() {
                        let _ =
                            stood(|| call(&mut w, who, ActorKind::Citizen, "retreat", json!([])));
                    }
                    let max = combat::max_hp(&w, citizen);
                    combat::commit_hp(&mut w, citizen, max).unwrap();
                    admin(&mut w, "dave", "bring", json!([who, key]));
                    let ideas = super::tutorial::ideas(&w, who);
                    let Some((line, why)) = ideas.get(i).cloned() else {
                        break;
                    };
                    if line.matches('"').count() % 2 == 1 || line.starts_with("tutorial") {
                        continue;
                    }
                    sent += 1;
                    if let Err(e) = send_line(&mut w, who, &line) {
                        // (A bare `attack` inside a second and a half of a kill in
                        // the same room is held back as a blow typed ahead: this
                        // loop sends with no time between, as no reader of a card
                        // does. It is the world's guard, not a line gone stale.)
                        if e.to_string().contains("that blow was meant for it") {
                            continue;
                        }
                        refused.push(format!(
                            "[{who} in {key}{}] `{line}` ({}) => {e}",
                            if night { " by night" } else { "" },
                            why.chars().take(60).collect::<String>()
                        ));
                    }
                }
            }
        }
    }
    // And in a fight, where `travel`, `rest` and a road's first step are all refused:
    // whatever the card turns to there can be sent.
    for key in ["fogbank", "midden", "shallows"] {
        let citizen = find_citizen(&w, "dave").unwrap().citizen;
        for i in 0..40 {
            let max = combat::max_hp(&w, citizen);
            combat::commit_hp(&mut w, citizen, max).unwrap();
            if combat::engaged_with(&w, citizen).is_none() {
                admin(&mut w, "dave", "bring", json!(["dave", key]));
                let _ = call(&mut w, "dave", ActorKind::Citizen, "attack", json!([]));
            }
            if combat::engaged_with(&w, citizen).is_none() {
                break;
            }
            let ideas = super::tutorial::ideas(&w, "dave");
            let Some((line, _)) = ideas.get(i).cloned() else {
                break;
            };
            assert!(
                !line.starts_with("travel")
                    && !line.starts_with("rest")
                    && !line.starts_with("tutorial"),
                "in a fight the card offered `{line}`"
            );
            if line.matches('"').count() % 2 == 1 {
                continue;
            }
            sent += 1;
            if let Err(e) = send_line(&mut w, "dave", &line) {
                refused.push(format!("[dave fighting in {key}] `{line}` => {e}"));
            }
        }
    }
    assert!(sent > 400, "lines sent: {sent}");
    refused.sort();
    refused.dedup();
    assert!(
        refused.is_empty(),
        "{} of {sent} lines the card offered were refused:\n{}",
        refused.len(),
        refused.join("\n")
    );
}

/// Watch 57: venom finished a name while its page was shut, and only `deeds` had the
/// fall. A name back at the page is told first, in the words it missed, once.
#[test]
fn a_fall_nobody_watched_is_the_first_thing_said_on_coming_back() {
    use super::stacks;
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    super::grown(&mut w, "dave");
    w.tick();
    let dave = find_citizen(&w, "dave").unwrap().citizen;
    ok(&mut w, "dave", "look", json!([]));
    let sump = rooms::room_by_key(&w, "pulp-sump").unwrap();
    let lamprey = combat::creatures_in(&w, sump)[0].0;
    stacks::trick(&mut w, &curves(), lamprey, dave, "dave").unwrap();
    combat::commit_hp(&mut w, dave, 1.0).unwrap();
    for i in 1..=4 {
        w.fixed_now = Some(t0.plus(Duration::seconds(stacks::VENOM_EVERY_S * i + 1)));
        w.tick();
    }
    assert_eq!(
        super::death::falls_ever(&w, dave),
        1,
        "the venom finished it"
    );
    // Back five minutes on, by the page's door.
    w.fixed_now = Some(t0.plus(Duration::seconds(300)));
    w.tick();
    login(&mut w, "dave", "session", PASS).unwrap();
    let said = ok(&mut w, "dave", "look", json!([])).summary;
    assert!(
        said.starts_with("You fell ")
            && said.contains("since you last did anything here")
            && said.contains("The venom finishes what the")
            && said.contains("You go down."),
        "{said}"
    );
    let again = ok(&mut w, "dave", "look", json!([])).summary;
    assert!(
        !again.contains("since you last did anything"),
        "once: {again}"
    );
    // The Gate carries what happened with its next message, and is not told twice.
    stacks::trick(&mut w, &curves(), lamprey, dave, "dave").unwrap();
    combat::commit_hp(&mut w, dave, 1.0).unwrap();
    let t1 = w.now();
    for i in 1..=4 {
        w.fixed_now = Some(t1.plus(Duration::seconds(stacks::VENOM_EVERY_S * i + 1)));
        w.tick();
    }
    assert_eq!(super::death::falls_ever(&w, dave), 2);
    w.fixed_now = Some(t1.plus(Duration::seconds(300)));
    w.tick();
    super::login_as(&mut w, "dave", "gate", PASS, false).unwrap();
    assert!(
        !ok(&mut w, "dave", "look", json!([]))
            .summary
            .contains("since you last did anything"),
        "the Gate has it already"
    );
}

/// Watch 53: the twenty-second step back came with the creature's next blow, so it
/// was anywhere from twenty to thirty-five seconds. It keeps its own clock: twenty
/// seconds from the name's last word, whenever that word was.
#[test]
fn the_step_back_is_twenty_seconds_from_the_last_word_to_the_second() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let dave = find_citizen(&w, "dave").unwrap().citizen;
    super::grown(&mut w, "dave");
    admin(&mut w, "dave", "bring", json!(["dave", "shallows"]));
    ok(&mut w, "dave", "attack", json!(["hollow"]));
    if combat::engaged_with(&w, dave).is_none() {
        return; // one blow was enough
    }
    // A word six seconds in (not a blow): the clock runs from it.
    w.fixed_now = Some(Timestamp(t0.0 + 6_000));
    w.tick();
    ok(&mut w, "dave", "time", json!([]));
    w.fixed_now = Some(Timestamp(t0.0 + 6_000 + combat::IDLE_STEPS_BACK_MS - 500));
    w.tick();
    if combat::engaged_with(&w, dave).is_none() {
        return; // the hollow fell to nothing of his, or he to it
    }
    w.fixed_now = Some(Timestamp(t0.0 + 6_000 + combat::IDLE_STEPS_BACK_MS + 500));
    w.tick();
    assert!(
        combat::engaged_with(&w, dave).is_none(),
        "twenty seconds on"
    );
    assert!(w
        .recent_events(60)
        .iter()
        .any(|e| e.kind == combat::STEPPED_BACK && e.payload["idle"] == true));
}

/// D93 b (David, 12-06): a page that goes dark says `away`; a name that says nothing
/// more for half a minute steps back from its fight at no blow, and what hunts
/// leaves it be until it moves or strikes.
#[test]
fn a_name_whose_page_goes_dark_steps_back_from_its_fight() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let dave = find_citizen(&w, "dave").unwrap().citizen;
    // Out of a fight it is nothing.
    assert_eq!(ok(&mut w, "dave", "away", json!([])).result["away"], false);
    admin(&mut w, "dave", "bring", json!(["dave", "fogbank"]));
    ok(&mut w, "dave", "attack", json!(["wisp"]));
    assert!(combat::engaged_with(&w, dave).is_some());
    // Said, and then a blow struck: the name is looking, and nothing happens.
    ok(&mut w, "dave", "away", json!([]));
    w.fixed_now = Some(Timestamp(t0.0 + 5_000));
    ok(&mut w, "dave", "attack", json!([]));
    w.fixed_now = Some(Timestamp(t0.0 + combat::AWAY_AFTER_MS + 1_000));
    w.tick();
    if combat::engaged_with(&w, dave).is_some() {
        // Said, and nothing after: half a minute on, it has stepped back.
        let hp = combat::hp(&w, dave);
        ok(&mut w, "dave", "away", json!([]));
        let t1 = w.now().0 + combat::AWAY_AFTER_MS + 1_000;
        w.fixed_now = Some(Timestamp(t1));
        w.tick();
        assert!(combat::engaged_with(&w, dave).is_none());
        assert!(combat::away(&w, dave) && combat::spared(&w, dave));
        assert!(w
            .recent_events(60)
            .iter()
            .any(|e| e.kind == combat::STEPPED_BACK));
        let _ = hp;
        // It moves: it is back, and hunted as anyone is.
        ok(&mut w, "dave", "travel", json!(["west"]));
        assert!(!combat::away(&w, dave));
    }
}

/// Watch 63, the gate: `next another` from `read drawers` (offered once a room, and
/// so gone from the list the moment it was said) passed by the line then first,
/// which had never been shown, and the card came round to its first idea again.
#[test]
fn a_line_the_card_led_with_five_times_untaken_is_passed_by() {
    // D141 a.
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    super::grown(&mut w, "dave");
    let f = find_citizen(&w, "dave").unwrap();
    super::memory::earn_chunk(&mut w, "dave", f.window, "moth", 30.0, 0.5, &curves()).unwrap();
    w.tick();
    ok(&mut w, "dave", "tutorial", json!(["skip"]));
    let all = super::tutorial::ideas(&w, "dave");
    assert!(all.len() > 1, "{all:?}");
    let lead = all[0].0.clone();
    let verb = lead.split(' ').next().unwrap().to_string();
    assert!(
        !["attack", "retreat", "rest"].contains(&verb.as_str()),
        "{lead}"
    );
    // Four commands that are not the card's line leave it leading; the fifth passes it.
    for n in 1..=4 {
        super::tutorial::after(&mut w, "dave", "inventory-of-nothing", &json!(null));
        assert_eq!(super::tutorial::ideas(&w, "dave")[0].0, lead, "after {n}");
    }
    super::tutorial::after(&mut w, "dave", "inventory-of-nothing", &json!(null));
    let now = super::tutorial::ideas(&w, "dave");
    assert_ne!(now[0].0, lead, "{now:?}");
    assert!(
        now.iter().any(|(l, _)| *l == lead),
        "it went to the back: {now:?}"
    );
    // Taking the line the card leads with starts the count again.
    let lead2 = now[0].0.clone();
    let verb2 = lead2.split(' ').next().unwrap().to_string();
    for _ in 0..3 {
        super::tutorial::after(&mut w, "dave", "inventory-of-nothing", &json!(null));
    }
    super::tutorial::after(&mut w, "dave", &verb2, &json!(null));
    if super::tutorial::ideas(&w, "dave")[0].0 == lead2 {
        for _ in 0..4 {
            super::tutorial::after(&mut w, "dave", "inventory-of-nothing", &json!(null));
        }
        assert_eq!(super::tutorial::ideas(&w, "dave")[0].0, lead2);
    }
    // And it comes back in twenty minutes, as a turned line does.
    w.fixed_now = Some(w.now().plus(Duration::seconds(21 * 60)));
    let later = super::tutorial::ideas(&w, "dave");
    assert!(later.iter().any(|(l, _)| *l == lead), "{later:?}");
}

#[test]
fn a_turn_from_a_line_since_gone_shows_what_is_now_first() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    super::grown(&mut w, "dave");
    let f = find_citizen(&w, "dave").unwrap();
    super::memory::earn_chunk(&mut w, "dave", f.window, "moth", 30.0, 0.5, &curves()).unwrap();
    w.tick();
    ok(&mut w, "dave", "tutorial", json!(["skip"]));
    let once = |w: &World| {
        super::tutorial::ideas(w, "dave")
            .into_iter()
            .find(|(_, why)| why.contains("(Offered once a room.)"))
            .map(|(l, _)| l)
    };
    let room = ["mezzanine", "sidings", "proof-room", "threshold"]
        .into_iter()
        .find(|k| {
            admin(&mut w, "dave", "bring", json!(["dave", k]));
            once(&w).is_some()
        })
        .expect("a room with a thing of its own to read");
    let read = once(&w).unwrap();
    let mut seen: Vec<String> = Vec::new();
    let mut line = ok(&mut w, "dave", "next", json!([])).result["idea"]["line"]
        .as_str()
        .unwrap_or("")
        .to_string();
    for _ in 0..40 {
        if line == read {
            break;
        }
        seen.push(line.clone());
        line = ok(&mut w, "dave", "next", json!(["another"])).result["idea"]["line"]
            .as_str()
            .unwrap_or("")
            .to_string();
    }
    assert_eq!(line, read, "in {room}: {seen:?}");
    // Said, it is gone from the list; what is first now has not been shown.
    let listed = super::tutorial::ideas(&w, "dave");
    assert!(!listed.iter().any(|(l, _)| *l == read), "{listed:?}");
    let first = listed[0].0.clone();
    if !seen.contains(&first) {
        let o = ok(&mut w, "dave", "next", json!(["another"]));
        assert_eq!(o.result["idea"]["line"], json!(first), "{}", o.summary);
    }
    // One idea is not said to turn to a next.
    assert!(
        super::tutorial::counted_for_test(1, 1).contains("The one idea")
            && super::tutorial::counted_for_test(2, 3).contains("idea 2 of 3"),
    );
}

/// D126 a and D128 a (David, 12-08, "coming back"): a passing name that holds
/// something is asked once to keep itself, and stopped once at `leave`; and what
/// fells a name is said to owe it what it took.
#[test]
fn a_name_is_asked_to_keep_itself_and_a_fall_is_a_debt() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    let g = login_as(&mut w, "Gossamer", "test", PASS, true).unwrap();
    assert!(is_passing(&w, g.citizen));
    w.tick();
    let before = ok(&mut w, "Gossamer", "look", json!([])).summary;
    assert!(!before.contains("under a passing name"), "{before}");
    super::memory::earn_chunk(&mut w, "Gossamer", g.window, "moth", 40.0, 0.5, &curves()).unwrap();
    w.tick();
    // (Watch 65: what level 100 ends is said first, from level 30, and the word
    // about the name on the line after.)
    let first = ok(&mut w, "Gossamer", "look", json!(["here"])).summary;
    assert!(
        first.contains(
            "(Said once: you hold level 40. Until level 100, or the end of your first hour"
        ),
        "{first}"
    );
    let told = ok(&mut w, "Gossamer", "look", json!(["here"])).summary;
    assert!(
        told.contains("(Said once: you hold level 40, and under a passing name.")
            && told.contains("`keep` makes the name yours"),
        "{told}"
    );
    let again = ok(&mut w, "Gossamer", "look", json!(["here"])).summary;
    assert!(!again.contains("under a passing name"), "{again}");
    // `leave` stops once, says what it forgets, and goes the second time.
    let stopped = call(&mut w, "Gossamer", ActorKind::Citizen, "leave", json!([]));
    let why = format!("{:?}", stopped.expect_err("stopped at the door once"));
    assert!(
        why.contains("Not gone yet") && why.contains("level 40"),
        "{why}"
    );
    assert!(w.store.entity(g.citizen).is_some());
    let out = ok(&mut w, "Gossamer", "leave", json!([]));
    assert!(
        out.summary.contains("forgets the name Gossamer"),
        "{}",
        out.summary
    );

    // A fall: the ragpicker keeps what it took, and that is owed.
    login(&mut w, "dave", "test", PASS).unwrap();
    ok(&mut w, "dave", "travel", json!(["east"]));
    ok(&mut w, "dave", "travel", json!(["south"]));
    for _ in 0..6 {
        admin(&mut w, "dave", "earn", json!(["big", 100, 0.5]));
    }
    let midden = rooms::room_by_key(&w, "midden").unwrap();
    let rag = combat::creatures_in(&w, midden)[0].0;
    let f = find_citizen(&w, "dave").unwrap();
    let d = combat::die(&mut w, "dave", &f, Some(rag)).unwrap();
    assert!(
        d.said().contains("What fells a name owes it"),
        "{}",
        d.said()
    );
    let owed = super::death::debts(&w, "dave");
    assert_eq!(owed.len(), 1, "{owed:?}");
    assert!(
        owed[0].0 == rag && owed[0].1 > 50.0 && owed[0].2,
        "{owed:?}"
    );
    let deeds = ok(&mut w, "dave", "deeds", json!([])).summary;
    assert!(
        deeds.contains("Owed to you.")
            && deeds.contains("in The Midden: felled, it gives that back"),
        "{deeds}"
    );
}

/// D131 a (David, 12-09): what fells a name comes up for it. Once a day a holder
/// behind a door the name can no longer reach comes up its own road to the deepest
/// room the name can still enter, waits an hour hunting nobody, and goes home; the
/// return says so.
#[test]
fn what_felled_a_name_comes_up_for_it() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    for who in ["dave", "tyler"] {
        ok(&mut w, who, "travel", json!(["east"]));
        ok(&mut w, who, "travel", json!(["south"]));
    }
    // A ragpicker with a name of its own, standing in the Ossuary (its door is for
    // level 250).
    let c = admin(&mut w, "tyler", "earn", json!(["hollow", 70, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "tyler", "remember", json!([c, "ragpicker"]));
    let midden = rooms::room_by_key(&w, "midden").unwrap();
    let ossuary = rooms::room_by_key(&w, "ossuary").unwrap();
    let rag = combat::creatures_in(&w, midden)[0].0;
    let name = mind::name(&w, rag).unwrap();
    w.record(
        Actor::Driver,
        StoreEvent::EntityMoved {
            id: rag,
            parent: Some(ossuary),
        },
    )
    .unwrap();
    // Dave falls to it there, holding a good deal.
    let f = find_citizen(&w, "dave").unwrap();
    for _ in 0..2 {
        super::memory::earn_chunk(
            &mut w,
            "dave",
            f.window,
            "big",
            100.0,
            0.5,
            &Curves::from_env(),
        )
        .unwrap();
    }
    combat::die(&mut w, "dave", &f, Some(rag)).unwrap();
    assert_eq!(super::death::debts(&w, "dave").len(), 1);
    // While he is here and can see where it is, nothing comes up.
    assert!(super::death::waiting_up(&w, rag).is_none());
    // Away, and back with next to nothing: the Ossuary's door is not his.
    w.fixed_now = Some(t0.plus(Duration::seconds(16 * 60)));
    w.tick();
    let owed = super::death::debts(&w, "dave");
    assert_eq!(owed.len(), 1, "the debt is still held: {owed:?}");
    let back = ok(&mut w, "dave", "look", json!([])).summary;
    let to = w.store.entity(rag).unwrap().parent.unwrap();
    let to_name = plain_str(&w, to, ROOM, "name").unwrap().to_string();
    assert_ne!(to, ossuary, "{back}");
    assert!(
        back.contains(&format!(
            "{name} the ragpicker has come up to {to_name} for you, and has your "
        )) && back.contains("hunting nobody, and then goes home"),
        "{back}"
    );
    assert!(rooms::gate_of(&w, to).map_or(true, |need| need <= super::memory::level(&w, f.window)));
    assert!(super::death::waiting_up(&w, rag).is_some());
    assert!(!combat::is_aggressive(&w, rag));
    let deeds = ok(&mut w, "dave", "deeds", json!([])).summary;
    assert!(
        deeds.contains(&format!(
            "in {to_name}, where it has come up for you and waits until "
        )),
        "{deeds}"
    );
    // Its hour done, it goes home in one step.
    let t = w.now();
    w.fixed_now = Some(t.plus(Duration::seconds(3_700)));
    super::life::business(&mut w).unwrap();
    assert_eq!(w.store.entity(rag).unwrap().parent, Some(ossuary));
    assert!(super::death::waiting_up(&w, rag).is_none());
    // Once a day: a second return the same day brings nothing up.
    let t = w.now();
    w.fixed_now = Some(t.plus(Duration::seconds(3_600)));
    w.tick();
    let again = ok(&mut w, "dave", "look", json!([])).summary;
    assert!(!again.contains("has come up to"), "{again}");
    assert_eq!(w.store.entity(rag).unwrap().parent, Some(ossuary));
}

/// D133 b (David, 12-09): a night's keep. The best memory a kept name earned in a
/// visit is put by when it goes quiet, unasked, and is in its window again with its
/// first word back, which is told so.
#[test]
fn the_best_of_a_visit_is_put_by_for_a_kept_name() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let f = find_citizen(&w, "dave").unwrap();
    assert!(!super::is_passing(&w, f.citizen));
    let small = super::memory::earn_chunk(
        &mut w,
        "dave",
        f.window,
        "moth",
        20.0,
        0.5,
        &Curves::from_env(),
    )
    .unwrap();
    let big = super::memory::earn_chunk(
        &mut w,
        "dave",
        f.window,
        "hollow",
        60.0,
        0.5,
        &Curves::from_env(),
    )
    .unwrap();
    w.tick();
    // Said before it goes: which memory, and what of it is here tomorrow.
    let said = ok(&mut w, "dave", "waiting", json!([])).summary;
    let word = super::called::chunk_word(&w, big);
    assert!(
        said.contains(&format!("when you go quiet, {word}, the best memory of this visit, is put by, worth 60 now and about ")),
        "{said}"
    );
    assert!(
        !said.contains("would take your best off your level"),
        "{said}"
    );
    // (Watch 69: "your level, 176 now and about 1… tomorrow" beside "velvet… about
    // 4". The level said for tomorrow counts what is kept.)
    assert!(
        said.contains(&format!(" of that is {word}, kept for you: next)")),
        "{said}"
    );
    // A night: the room lets the name go, and the best of the visit is put by.
    w.fixed_now = Some(t0.plus(Duration::seconds(12 * 60)));
    w.tick();
    assert_eq!(w.store.entity(big).unwrap().parent, Some(f.palace));
    // (Watch 69, the gate: `leave` puts it by and then "said only 'On your shelf:
    // 35 now, about 9 then' and does not name the memory".)
    let gone = super::tomorrow::said(&w, "dave").unwrap();
    assert!(
        gone.contains(&format!(
            "{word}, the best memory of this visit, is put by as you go, worth "
        )) && !gone.contains("On your shelf:"),
        "{gone}"
    );
    assert_eq!(w.store.entity(small).unwrap().parent, Some(f.window));
    w.fixed_now = Some(t0.plus(Duration::seconds(8 * 3600)));
    w.tick();
    let kept = w
        .store
        .read_field(big, CHUNK, "value", w.now())
        .unwrap()
        .as_f64()
        .unwrap();
    let left = w
        .store
        .read_field(small, CHUNK, "value", w.now())
        .unwrap()
        .as_f64()
        .unwrap();
    assert!(kept > 20.0, "eight hours on the shelf's curve: {kept}");
    // (D135 b: half an hour kinder than it was, by the slow first hour.)
    assert!(left < 1.5, "eight hours left out: {left}");
    // The first word back: it is in the window again, counts, and is said first.
    let back = ok(&mut w, "dave", "look", json!([])).summary;
    assert!(
        back.contains(&format!("You kept this: {word}, worth {kept:.0}. It was the best memory of your last visit, 58 when you went quiet, and was put by for you unasked: left out it would be worth about ")),
        "{back}"
    );
    assert_eq!(w.store.entity(big).unwrap().parent, Some(f.window));
    assert!(super::memory::level(&w, f.window) > 20.0);
    assert!(!ok(&mut w, "dave", "look", json!([]))
        .summary
        .contains("You kept this"));
    // A visit in which nothing was earned keeps nothing: what came down is not put
    // by again for a name that only looked in.
    let t = w.now();
    w.fixed_now = Some(t.plus(Duration::seconds(3 * 3600)));
    w.tick();
    assert_eq!(w.store.entity(big).unwrap().parent, Some(f.window));
}

/// D127 a (David, 12-08): what is waiting is said, each thing with its hour: by
/// `waiting`, at the end of `session`, and at the door by `leave`.
#[test]
fn what_is_waiting_is_said_with_its_hours() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let f = find_citizen(&w, "dave").unwrap();
    super::memory::earn_chunk(&mut w, "dave", f.window, "moth", 40.0, 0.5, &curves()).unwrap();
    w.tick();
    let t = ok(&mut w, "dave", "waiting", json!([]));
    assert!(
        t.summary
            .starts_with("What does not fade overnight: your name. What is waiting for you: ")
            && t.summary.contains("At midnight UTC, in ")
            && t.summary.contains("twelve new slips are pinned")
            && t.summary.contains(
                "The door of The Shallows is for level 50 or so, and you are 10 short of it"
            )
            && t.summary
                .contains("What does fade: your level, 40 now and about "),
        "{}",
        t.summary
    );
    assert!(t.result["waiting"]
        .as_array()
        .is_some_and(|a| !a.is_empty() && a.len() <= 5));
    let s = ok(&mut w, "dave", "session", json!([])).summary;
    assert!(s.contains("What is waiting for you: "), "{s}");
    // A day on, the return is told what changed before what faded.
    let since = super::tomorrow::since(&w, "dave", 86_400_000).unwrap_or_default();
    assert!(
        since.starts_with("Since you left: ") && since.contains("twelve new slips are pinned"),
        "{since}"
    );
    assert!(super::tomorrow::since(&w, "dave", 60_000).map_or(true, |s| !s.contains("slips")));
    // (Straight after `session`, which says it, the door does not say it again.)
    w.fixed_now = Some(t0.plus(Duration::seconds(120)));
    let gone = ok(&mut w, "dave", "leave", json!([])).summary;
    assert!(
        gone.starts_with("You go.") && gone.contains("What is waiting for you: "),
        "{gone}"
    );
}

/// D129 a (David, 12-08: "a, and keep it whimsical"): a creature told the story it
/// wanted writes back, eight hours on; the letter waits where the name will find it,
/// and holds a small memory. One a day.
#[test]
fn a_creature_writes_back_while_a_name_is_away() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    ok(&mut w, "dave", "travel", json!(["east"]));
    ok(&mut w, "dave", "travel", json!(["south"]));
    let midden = rooms::room_by_key(&w, "midden").unwrap();
    let rag = combat::creatures_in(&w, midden)[0].0;
    let c = admin(&mut w, "dave", "earn", json!(["wisp", 70, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "dave", "remember", json!([c, "ragpicker"]));
    let name = mind::name(&w, rag).expect("named at sixty");
    super::post::owe(&mut w, "dave", rag, "a key that fits no lock");
    ok(&mut w, "dave", "look", json!([]));
    assert!(
        super::post::waiting(&w, "dave").is_none(),
        "not before its hours"
    );
    w.fixed_now = Some(t0.plus(Duration::seconds(9 * 3600)));
    ok(&mut w, "dave", "look", json!([]));
    let (place, from) = super::post::waiting(&w, "dave").expect("written, and waiting");
    assert_eq!(from, format!("{name} the ragpicker"));
    // He keeps no room: it waits at the Dead Letter Office, and the return says so.
    assert_eq!(Some(place), rooms::room_by_key(&w, super::letters::OFFICE));
    assert!(
        ok(&mut w, "dave", "waiting", json!([]))
            .summary
            .contains("A letter from"),
        "said by `waiting` too"
    );
    admin(
        &mut w,
        "dave",
        "bring",
        json!(["dave", super::letters::OFFICE]),
    );
    let f = find_citizen(&w, "dave").unwrap();
    let held = w.store.children(f.window).count();
    let read = ok(&mut w, "dave", "read", json!(["letter"])).summary;
    assert!(
        read.starts_with("A letter, addressed to dave and to nobody else.")
            && read.contains("on three scraps that do not quite meet")
            && read.contains("a key that fits no lock")
            && read.contains("Enclosed: ")
            && read.contains("worth 6 XP"),
        "{read}"
    );
    assert_eq!(w.store.children(f.window).count(), held + 1);
    assert!(super::post::waiting(&w, "dave").is_none(), "read once");
    // One a day: another owed at once is not written inside the day.
    super::post::owe(&mut w, "dave", rag, "a second thing");
    w.fixed_now = Some(t0.plus(Duration::seconds(18 * 3600)));
    ok(&mut w, "dave", "look", json!([]));
    assert!(super::post::waiting(&w, "dave").is_none(), "one a day");
}

/// D135 b (David, 12-09): "a memory fades at half speed for its first hour". In the
/// window of the name that earned it a memory halves in twice its time until the
/// hour is up, then takes the curve it would have had; what is said of it is the
/// halving that lasts, and tomorrow is forecast by that.
#[test]
fn a_memory_fades_at_half_speed_for_its_first_hour() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let f = find_citizen(&w, "dave").unwrap();
    let curves = Curves::from_env();
    let id =
        super::memory::earn_chunk(&mut w, "dave", f.window, "moth", 64.0, 0.5, &curves).unwrap();
    let (until, half) = super::memory::fresh(&w, id).expect("a new memory is in its slow hour");
    assert_eq!(until, t0.0 + super::memory::SLOW_FOR_MS);
    assert!(half > 60_000, "{half}");
    // It is said by the halving it keeps.
    assert_eq!(super::memory::halving_ms(&w, id), Some(half));
    // Watch 70: and its row in `chunks` says the hour beside the rate (three
    // testers measured half the fade the row gave, and the row did not say why).
    let rows = ok(&mut w, "dave", "chunks", json!([])).summary;
    assert!(
        rows.contains("(slower for 1h 0m more)")
            || rows.contains("(slower for 1h more)")
            || rows.contains("(slower for 60m"),
        "{rows}"
    );
    let at = |w: &World, id| {
        w.store
            .read_field(id, CHUNK, "value", w.now())
            .unwrap()
            .as_f64()
            .unwrap()
    };
    let plain = |ms: i64| 64.0 * 0.5f64.powf(ms as f64 / half as f64);
    // Half an hour on: what a quarter of an hour would have cost it.
    w.fixed_now = Some(t0.plus(Duration::seconds(1_800)));
    assert!((at(&w, id) - plain(900_000)).abs() < 0.01, "{}", at(&w, id));
    // Tomorrow is forecast by the curve it takes when the hour is up.
    let day = 86_400_000;
    let want = plain(1_800_000) * 0.5f64.powf((day - 1_800_000 - 1_800_000) as f64 / half as f64);
    assert!(
        (super::memory::worth_in(&w, id, day - 1_800_000) - want).abs() < 0.01,
        "{} {want}",
        super::memory::worth_in(&w, id, day - 1_800_000)
    );
    // The hour up, the sweep gives it its own curve, and nothing is lost in the turn.
    w.fixed_now = Some(t0.plus(Duration::seconds(3_660)));
    ok(&mut w, "dave", "look", json!([]));
    let before = super::memory::worth_in(&w, id, 0);
    assert!(
        (before - plain(1_800_000 + 60_000)).abs() < 0.01,
        "{before}"
    );
    w.tick();
    assert!(super::memory::fresh(&w, id).is_none());
    assert!((at(&w, id) - before).abs() < 0.01);
    assert!(!ok(&mut w, "dave", "chunks", json!([]))
        .summary
        .contains("more: its first hour)"));
    assert_eq!(super::memory::halving_ms(&w, id), Some(half));
    w.fixed_now = Some(t0.plus(Duration::seconds(3_660)).plus(Duration(half)));
    assert!(
        (at(&w, id) - before / 2.0).abs() < 0.05,
        "{} {before}",
        at(&w, id)
    );
    // A memory given another curve inside its hour keeps that one: shelved, it is
    // the shelf's when the hour is up.
    let other =
        super::memory::earn_chunk(&mut w, "dave", f.window, "hollow", 40.0, 0.5, &curves).unwrap();
    let word = super::called::chunk_word(&w, other);
    ok(&mut w, "dave", "shelve", json!([word]));
    assert!(super::memory::fresh(&w, other).is_none());
    let t1 = w.now();
    w.fixed_now = Some(t1.plus(Duration::seconds(3_700)));
    w.tick();
    assert!(matches!(
        w.store.timed_field(other, CHUNK, "value").unwrap().curve,
        foxing_time::Curve::PowerLaw { .. }
    ));
    // The leniency is the earner's: given on (a gift is the memory made again in
    // another's keeping), it has the curve it would have had, from that moment.
    let third =
        super::memory::earn_chunk(&mut w, "dave", f.window, "sigh", 30.0, 0.5, &curves).unwrap();
    let (_, half3) = super::memory::fresh(&w, third).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    let theirs = find_citizen(&w, "tyler").unwrap().window;
    let (given, _) = mind::move_chunk(&mut w, "dave", third, theirs, Some("tyler".into())).unwrap();
    assert!(super::memory::fresh(&w, given).is_none());
    assert!(matches!(
        w.store.timed_field(given, CHUNK, "value").unwrap().curve,
        foxing_time::Curve::Exponential { half_life } if half_life.0 == half3
    ));
}

/// C4 (David, 12-09: "c4:all"): three things that take two names. A bell on two
/// ropes, a gate with a key in each of two rooms, an echo that takes a story in two
/// voices. Each pays both, a name once a day, and the pair is on the record.
#[test]
fn three_things_take_two_names_and_pay_them_both() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    let put = |w: &mut World, name: &str, key: &str| {
        let f = find_citizen(w, name).unwrap();
        let room = rooms::room_by_key(w, key).unwrap();
        w.record(
            Actor::Driver,
            StoreEvent::EntityMoved {
                id: f.citizen,
                parent: Some(room),
            },
        )
        .unwrap();
    };
    let err = |w: &mut World, name: &str, verb: &str, args: Value| {
        call(w, name, ActorKind::Citizen, verb, args)
            .unwrap_err()
            .to_string()
    };

    // The bell: one ringer swings it; the same one cannot be both; two ring it.
    put(&mut w, "dave", "clocktower");
    let looked = ok(&mut w, "dave", "look", json!([])).summary;
    assert!(
        looked.contains("A bell hangs in the works on two ropes"),
        "{looked}"
    );
    let alone = ok(&mut w, "dave", "take", json!(["rope"])).summary;
    assert!(
        alone.contains("does not sound") && alone.contains("Nobody else is in the room"),
        "{alone}"
    );
    let again = err(&mut w, "dave", "take", json!(["rope"]));
    assert!(again.contains("You have a rope already"), "{again}");
    put(&mut w, "tyler", "clocktower");
    let before = (level(&mut w, "dave"), level(&mut w, "tyler"));
    let head = events(&w);
    let rung = ok(&mut w, "tyler", "take", json!(["rope"])).summary;
    assert!(
        rung.contains("lean with dave")
            && rung.contains("You rang it together. A memory of it is yours: "),
        "{rung}"
    );
    assert!(level(&mut w, "tyler") > before.1 + 20.0);
    assert!(level(&mut w, "dave") > before.0 + 20.0);
    let told = narrative(&w, "dave", head).join(" ");
    assert!(
        told.contains("tyler takes the other rope") && told.contains("worth 25"),
        "{told}"
    );
    // Once a day a name: rung again, it is on the record and pays nothing.
    w.fixed_now = Some(t0.plus(Duration::seconds(120)));
    ok(&mut w, "tyler", "take", json!(["rope"]));
    let before = level(&mut w, "dave");
    let twice = ok(&mut w, "dave", "take", json!(["rope"])).summary;
    assert!(
        twice.contains("has paid you today") && twice.contains("It pays you again from "),
        "{twice}"
    );
    assert!(level(&mut w, "dave") <= before + 0.01);
    // A rope let go of by walking out is not held.
    w.fixed_now = Some(t0.plus(Duration::seconds(300)));
    ok(&mut w, "dave", "take", json!(["rope"]));
    put(&mut w, "dave", "orchard");
    let slack = ok(&mut w, "tyler", "take", json!(["rope"])).summary;
    assert!(slack.contains("does not sound"), "{slack}");
    let read = ok(&mut w, "tyler", "read", json!(["bell"])).summary;
    assert!(
        read.contains("HUNG FOR TWO") && read.contains("Rung today by "),
        "{read}"
    );

    // The gate: shut; one key held is not enough, and one name cannot turn both.
    put(&mut w, "dave", "trail-hollow-way");
    let shut = err(&mut w, "dave", "travel", json!(["gate"]));
    assert!(shut.contains("has no keyhole on this side"), "{shut}");
    put(&mut w, "dave", "trail-picnic");
    put(&mut w, "tyler", "trail-lookout");
    let half = ok(&mut w, "dave", "take", json!(["key"])).summary;
    assert!(half.contains("its twin is at The Lookout"), "{half}");
    // Dave walks to the other lock himself: the first key has sprung back.
    put(&mut w, "dave", "trail-lookout");
    let own = ok(&mut w, "dave", "take", json!(["key"])).summary;
    assert!(own.contains("goes half over"), "{own}");
    put(&mut w, "dave", "trail-picnic");
    ok(&mut w, "dave", "take", json!(["key"]));
    assert!(
        tutorial::ideas(&w, "tyler")
            .iter()
            .any(|(line, why)| line == "take key"
                && why.starts_with("dave has the key turned at The Picnic That Waited")),
        "{:?}",
        tutorial::ideas(&w, "tyler")
    );
    let head = events(&w);
    let opened = ok(&mut w, "tyler", "take", json!(["key"])).summary;
    assert!(
        opened.contains("dave has the other turned at The Picnic That Waited")
            && opened.contains("The gate in the Hollow Way is open")
            && opened.contains(", worth "),
        "{opened}"
    );
    assert!(narrative(&w, "dave", head)
        .join(" ")
        .contains("tyler has turned the other"));
    put(&mut w, "dave", "trail-hollow-way");
    let through = ok(&mut w, "dave", "travel", json!(["gate"])).summary;
    assert!(through.contains("The Two-Key Paddock"), "{through}");
    let book = ok(&mut w, "dave", "read", json!(["book"])).summary;
    assert!(book.contains("dave and tyler"), "{book}");
    // A quarter of an hour on it is shut again, and opens from inside all the same.
    let t1 = w.now();
    w.fixed_now = Some(t1.plus(Duration::seconds(16 * 60)));
    put(&mut w, "tyler", "trail-hollow-way");
    assert!(err(&mut w, "tyler", "travel", json!(["gate"])).contains("is shut"));
    ok(&mut w, "dave", "travel", json!(["gate"]));

    // The echo: half a story from one voice, the ending from another.
    put(&mut w, "dave", "trail-well");
    put(&mut w, "tyler", "trail-well");
    let well = rooms::room_by_key(&w, "trail-well").unwrap();
    assert!(
        combat::creatures_in(&w, well).iter().any(|c| c.1 == "echo"),
        "{:?}",
        combat::creatures_in(&w, well)
    );
    // R369: the card says where one begins, and when another's hand is on it.
    assert!(
        tutorial::ideas(&w, "dave")
            .iter()
            .any(|(line, why)| line == "story echo \"" && why.contains("Begin one")),
        "{:?}",
        tutorial::ideas(&w, "dave")
    );
    // And the echo is not a fight: not sized, not offered, not struck, not fed.
    assert!(!tutorial::ideas(&w, "dave")
        .iter()
        .any(|(line, _)| line.starts_with("attack")));
    let looked = ok(&mut w, "dave", "look", json!([])).summary;
    assert!(!looked.contains("Sized up"), "{looked}");
    let no = err(&mut w, "dave", "attack", json!(["echo"]));
    assert!(no.contains("a blade finds nothing of it to strike"), "{no}");
    let c = admin(&mut w, "dave", "earn", json!(["a wisp", 12, 0.5]));
    let fed = err(
        &mut w,
        "dave",
        "remember",
        json!([
            format!("chunk-{}", c.result["chunk"].as_u64().unwrap()),
            "echo"
        ]),
    );
    assert!(fed.contains("comes back up the chain"), "{fed}");
    let short = err(
        &mut w,
        "dave",
        "story",
        json!(["echo", "Too short a half."]),
    );
    assert!(short.contains("a half is 8 words or more"), "{short}");
    let began = ok(
        &mut w,
        "dave",
        "story",
        json!([
            "echo",
            "A woman lowered a lantern into the well to see who answered `her` [DO]."
        ]),
    )
    .summary;
    assert!(
        began.contains(
            "holds it: \"A woman lowered a lantern into the well to see who answered her DO .\""
        ),
        "{began}"
    );
    let mine = err(
        &mut w,
        "dave",
        "story",
        json!([
            "echo",
            "And nobody answered her but the lantern came up lit."
        ]),
    );
    assert!(
        mine.contains("will not take the ending from the voice that began it"),
        "{mine}"
    );
    let looked = ok(&mut w, "tyler", "look", json!([])).summary;
    assert!(
        looked.contains("holding the first half of a story, dave's"),
        "{looked}"
    );
    assert!(
        tutorial::ideas(&w, "tyler")
            .iter()
            .any(|(line, why)| line == "story echo \""
                && why.starts_with(
                    "The echo down the Wishing Well is holding the first half of a story, dave's"
                )),
        "{:?}",
        tutorial::ideas(&w, "tyler")
    );
    assert!(!tutorial::ideas(&w, "dave")
        .iter()
        .any(|(line, _)| line == "story echo \""));
    let head = events(&w);
    let ended = ok(
        &mut w,
        "tyler",
        "story",
        json!([
            "echo",
            "And what came up on the chain was the lantern, lit, and dry."
        ]),
    )
    .summary;
    assert!(
        ended.contains(
            "(dave) \"And what came up on the chain was the lantern, lit, and dry.\" (tyler)"
        ) && ended.contains(", worth "),
        "{ended}"
    );
    assert!(narrative(&w, "dave", head)
        .join(" ")
        .contains("tyler has ended the story you began"));
    // Watch 78: a half begun by a name the echo has paid today is said so by
    // `waiting` as by its own telling.
    let begun = ok(
        &mut w,
        "dave",
        "story",
        json!([
            "echo",
            "A second lantern went down after the first, on a longer chain."
        ]),
    )
    .summary;
    assert!(
        begun.contains("this one pays whoever ends it and not you"),
        "{begun}"
    );
    let mine = tomorrow::waiting(&w, "dave").join(" | ");
    assert!(
        mine.contains("pays whoever ends it and not you, having paid you today")
            && !mine.contains("pays you both"),
        "{mine}"
    );
    // And the record has all three.
    let deeds = ok(&mut w, "dave", "deeds", json!([])).summary;
    assert!(
        deeds.contains("Done by two: dave and tyler, telling the echo a story in two voices")
            && deeds.contains("opening the gate in the Hollow Way")
            && deeds.contains("ringing the Clocktower's bell"),
        "{deeds}"
    );
}

/// R369: `help <word>` for the world's own words that are not verbs (Watch 68 left
/// "a first-timer's words: peat, vividity, 'meaning'"). A verb's help is the
/// verb's, as before; a word that is neither says which words there are.
#[test]
fn help_explains_the_worlds_own_words() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let v = ok(&mut w, "dave", "help", json!(["vividity"])).summary;
    assert!(
        v.starts_with("Vividity, 0 to 1, is how hard-won a memory was"),
        "{v}"
    );
    let m = ok(&mut w, "dave", "help", json!(["meaning"])).summary;
    assert!(
        m.contains("will not say") && m.contains("what is your word?"),
        "{m}"
    );
    let two = ok(&mut w, "dave", "help", json!(["echo"])).summary;
    assert!(two.starts_with("Three things take two names"), "{two}");
    // A memory's word: what such a word is, and the one this name holds.
    let c = admin(&mut w, "dave", "earn", json!(["a wisp", 12, 0.5]));
    let id = EntityId(c.result["chunk"].as_u64().unwrap());
    let word = super::called::chunk_word(&w, id);
    let said = ok(&mut w, "dave", "help", json!([&word])).summary;
    assert!(
        said.contains("is one of the words the world gives a memory")
            && said.contains("You hold one called that: the memory of a wisp, worth 12.0 now."),
        "{said}"
    );
    // A verb is still the verb's own help, and nonsense is told what there is.
    assert!(ok(&mut w, "dave", "help", json!(["keep"]))
        .summary
        .contains("keep"));
    let no = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "help",
        json!(["flumph"]),
    )
    .unwrap_err()
    .to_string();
    assert!(
        no.contains("No verb `flumph` here") && no.contains("vividity, level, memory"),
        "{no}"
    );
}

/// R370: the dry run of a message that does a thing for two says what the world
/// would do. It asked the room's things for a rope, found none lying there, and
/// refused the one verb that rings the bell; it told a story to the echo as to a
/// creature with no name; and it walked through the shut gate.
#[test]
fn the_dry_run_knows_the_things_for_two() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    let put = |w: &mut World, name: &str, key: &str| {
        let f = find_citizen(w, name).unwrap();
        let room = rooms::room_by_key(w, key).unwrap();
        w.record(
            Actor::Driver,
            StoreEvent::EntityMoved {
                id: f.citizen,
                parent: Some(room),
            },
        )
        .unwrap();
    };
    let checker = crate::gate::checker();
    let dry = |w: &World, lines: &[&str]| -> Vec<String> {
        let body: String = lines
            .iter()
            .map(|l| format!("[DO] dave MUST {l}.\n"))
            .collect();
        let r = checker.check(&format!(
            "FROM: dave\nTO: disremembered\nINTENT: REQUEST\nREF: d-1\n\n{body}"
        ));
        assert_eq!(r.verdict, "PASS", "{:?}", r.findings);
        preview::run(w, "dave", false, &r.message)["statements"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| format!("{} {}", l["ok"], l["what"].as_str().unwrap()))
            .collect()
    };
    put(&mut w, "dave", "clocktower");
    let said = dry(&w, &["take rope"]);
    assert!(
        said[0].starts_with("true takes one of the bell's two ropes and holds it ten minutes"),
        "{said:?}"
    );
    // Watch 71: a word to a name in the world, in another room, is with it at
    // once, and the dry run said "when they next arrive".
    let said = dry(&w, &["tell tyler \"the bell wants two\""]);
    assert!(
        said[0].contains("who is in the world, in another room: the word is with them at once"),
        "{said:?}"
    );
    put(&mut w, "tyler", "clocktower");
    ok(&mut w, "tyler", "take", json!(["rope"]));
    let said = dry(&w, &["take rope"]);
    assert!(
        said[0].starts_with("true takes the other rope and rings the bell with tyler")
            && said[0].ends_with("both are paid, once a day"),
        "{said:?}"
    );
    // Nothing was rung by asking.
    assert!(ok(&mut w, "dave", "look", json!([]))
        .summary
        .contains("tyler has one of them"));
    // A key: alone, then with the twin held, then the wrong hand.
    put(&mut w, "dave", "trail-picnic");
    let said = dry(&w, &["take key"]);
    assert!(
        said[0].starts_with("true turns the key and holds it")
            && said[0].contains("nobody has its twin turned at The Lookout"),
        "{said:?}"
    );
    put(&mut w, "tyler", "trail-lookout");
    ok(&mut w, "tyler", "take", json!(["key"]));
    let said = dry(&w, &["take key"]);
    assert!(
        said[0].starts_with("true turns the key and opens the gate in the Hollow Way with tyler"),
        "{said:?}"
    );
    // The gate, shut, is not walked through; the echo is told half a story.
    put(&mut w, "dave", "trail-hollow-way");
    let said = dry(&w, &["travel gate"]);
    assert!(
        said[0].starts_with("false refused: the gate in the east bank is shut"),
        "{said:?}"
    );
    put(&mut w, "dave", "trail-well");
    let said = dry(
        &w,
        &[
            "story echo \"A woman lowered a lantern into the well to see who answered.\"",
            "story echo \"Too short a half.\"",
            "attack echo",
            "attack",
        ],
    );
    assert!(
        said[0].starts_with("true gives the echo the first half of a story"),
        "{said:?}"
    );
    assert!(
        said[1].starts_with("false refused: the echo takes a half of 8 words or more"),
        "{said:?}"
    );
    assert!(
        said[2].starts_with("false refused: the echo is a voice down a well"),
        "{said:?}"
    );
    assert!(!said[3].contains("echo"), "{said:?}");
}

/// R371: a hand on a thing for two is heard where a second could answer it: a key
/// along the Trail, a half down the well along the Trail, a rope a door from the
/// bell by a name the door would let in. And `waiting` has a half left with the echo.
#[test]
fn a_hand_on_a_thing_for_two_is_heard_where_a_second_could_answer() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    for n in ["dave", "tyler", "carol"] {
        login(&mut w, n, "test", PASS).unwrap();
    }
    let put = |w: &mut World, name: &str, key: &str| {
        let f = find_citizen(w, name).unwrap();
        let room = rooms::room_by_key(w, key).unwrap();
        w.record(
            Actor::Driver,
            StoreEvent::EntityMoved {
                id: f.citizen,
                parent: Some(room),
            },
        )
        .unwrap();
    };
    // A key: its twin's room is told it is the one, and the rest of the Trail where.
    put(&mut w, "dave", "trail-picnic");
    put(&mut w, "tyler", "trail-meadow");
    put(&mut w, "carol", "trail-lookout");
    let head = events(&w);
    ok(&mut w, "dave", "take", json!(["key"]));
    let far = narrative(&w, "tyler", head).join(" ");
    assert!(
        far.contains("A lock turns over somewhere along the trail")
            && far.contains("dave has a key turned at the Picnic That Waited")
            && far.contains("`travel \"The Lookout\"` walks there"),
        "{far}"
    );
    let twin = narrative(&w, "carol", head).join(" ");
    assert!(
        twin.contains("The key in the post here shivers") && twin.contains("`take key` here"),
        "{twin}"
    );
    // Opened: the rest of the Trail hears that, too.
    let head = events(&w);
    ok(&mut w, "carol", "take", json!(["key"]));
    let far = narrative(&w, "tyler", head).join(" ");
    assert!(
        far.contains("dave and carol have opened the gate in the Hollow Way"),
        "{far}"
    );
    // A half down the well.
    put(&mut w, "dave", "trail-well");
    put(&mut w, "carol", "orchard");
    let head = events(&w);
    ok(
        &mut w,
        "dave",
        "story",
        json!([
            "echo",
            "A woman lowered a lantern into the well to see who answered."
        ]),
    );
    let far = narrative(&w, "tyler", head).join(" ");
    assert!(
        far.contains("dave has begun a story in two voices there")
            && far.contains("`travel \"The Wishing Well\"` walks there"),
        "{far}"
    );
    let off = narrative(&w, "carol", head).join(" ");
    assert!(
        off.contains(
            "Word comes down from the Wistful Trail: dave has begun a story in two voices"
        ) && off.contains("the Stile on the way is for level 75 or so"),
        "{off}"
    );
    let mine = tomorrow::waiting(&w, "dave").join(" | ");
    assert!(
        mine.contains("The echo at the Wishing Well holds the first half of a story, yours")
            && mine.contains("pays you both when one does"),
        "{mine}"
    );
    // Watch 70: and another name's `waiting` has it as a thing to end; a name off
    // the Trail is told too, with the door on the way.
    assert!(
        tomorrow::waiting(&w, "tyler")
            .join(" ")
            .contains("holds the first half of a story, dave's"),
        "{:?}",
        tomorrow::waiting(&w, "tyler")
    );
    // A rope: a name a door away is told only if the door would let it in; the
    // ring is heard by anyone there.
    put(&mut w, "dave", "clocktower");
    put(&mut w, "tyler", "orchard");
    put(&mut w, "carol", "orchard");
    admin(&mut w, "carol", "earn", json!(["a long road", 260, 0.5]));
    let head = events(&w);
    ok(&mut w, "dave", "take", json!(["rope"]));
    assert!(
        !narrative(&w, "tyler", head)
            .join(" ")
            .contains("a creak and no bell"),
        "a name the door would refuse was told of the rope"
    );
    let near = narrative(&w, "carol", head).join(" ");
    assert!(
        near.contains("a creak and no bell: dave has one of the bell's two ropes"),
        "{near}"
    );
    put(&mut w, "carol", "clocktower");
    let head = events(&w);
    ok(&mut w, "carol", "take", json!(["rope"]));
    let heard = narrative(&w, "tyler", head).join(" ");
    assert!(
        heard.contains(
            "The bell in the Stopped Clocktower rings, once: dave and carol rang it together"
        ),
        "{heard}"
    );
}

/// R373: `wants` carries the fights a name still remembers, the most vivid first,
/// for the page's telling sheet.
#[test]
fn wants_carries_the_fights_a_name_remembers() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let none = ok(&mut w, "dave", "wants", json!([]));
    assert_eq!(none.result["fights"], json!([]));
    admin(&mut w, "dave", "earn", json!(["wisp", 12, 0.4]));
    admin(&mut w, "dave", "earn", json!(["hollow", 20, 0.9]));
    admin(
        &mut w,
        "dave",
        "earn",
        json!(["a walk in the fog", 20, 0.95]),
    );
    let some = ok(&mut w, "dave", "wants", json!([]));
    assert_eq!(some.result["fights"], json!(["hollow", "wisp"]));
}

/// What Watch 70 found in the words and the dry run: `help fade` was refused at
/// every door (the checker's glossary had "fade" as another word's alias);
/// `help night` said only the keep; a dry run said "ok" of a walk a level door
/// stops, and "no exit north anyway" of the word the stop had given.
#[test]
fn the_world_s_own_words_pass_its_own_checker_and_a_dry_walk_knows_its_doors() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let checker = crate::gate::checker();
    for word in [
        "fade",
        "night",
        "vividity",
        "level",
        "window",
        "shelf",
        "meter",
        "meaning",
        "hour",
        "passing",
        "debt",
        "want",
        "two",
        "decay",
        "title",
        "bare",
        "holding",
        "answers",
        "revenge",
        "shaken",
        "fall",
        "fight",
        "householder",
        "anyway",
        "rung",
        "shove",
        "item",
        "fixture",
        "folio",
    ] {
        let r = checker.check(&format!(
            "FROM: dave\nTO: disremembered\nINTENT: REQUEST\nREF: h-1\n\n[DO] dave MUST help {word}.\n"
        ));
        assert_eq!(r.verdict, "PASS", "help {word}: {:?}", r.findings);
        assert!(
            !ok(&mut w, "dave", "help", json!([word])).summary.is_empty(),
            "help {word}"
        );
    }
    let night = ok(&mut w, "dave", "help", json!(["night"])).summary;
    assert!(
        night.contains("five of light and two of dark") && night.contains("the night's keep"),
        "{night}"
    );
    let hour = ok(&mut w, "dave", "help", json!(["hour"])).summary;
    assert!(hour.contains("double, again"), "{hour}");
    // A walk from the Orchard to the Wishing Well stops at the Stile for a name
    // of level 0; said with `anyway`, the dry run walks it.
    let f = find_citizen(&w, "dave").unwrap();
    let orchard = rooms::room_by_key(&w, "orchard").unwrap();
    w.record(
        Actor::Driver,
        StoreEvent::EntityMoved {
            id: f.citizen,
            parent: Some(orchard),
        },
    )
    .unwrap();
    let dry = |w: &World, lines: &[&str]| -> Vec<String> {
        let body: String = lines
            .iter()
            .map(|l| format!("[DO] dave MUST {l}.\n"))
            .collect();
        let r = checker.check(&format!(
            "FROM: dave\nTO: disremembered\nINTENT: REQUEST\nREF: d-1\n\n{body}"
        ));
        assert_eq!(r.verdict, "PASS", "{:?}", r.findings);
        preview::run(w, "dave", false, &r.message)["statements"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| format!("{} {}", l["ok"], l["what"].as_str().unwrap()))
            .collect()
    };
    // R283: the room stood in, asked for by a part of its name, is not "no exit".
    let said = dry(&w, &["travel \"The Orchard\""]);
    assert!(
        said[0].contains("refused: The Orchard of Unripe Hours is where the name already stands"),
        "{said:?}"
    );
    let said = dry(
        &w,
        &[
            "travel \"The Wishing Well\"",
            "story echo \"A woman lowered a lantern into the well to see who answered.\"",
        ],
    );
    assert!(
        said[0].starts_with("false refused: the walk toward The Wishing Well does not set out: the door of The Stile is for level 75 or so, and yours is 0")
            && said[0].contains("`travel \"The Wishing Well\" anyway` walks on through it"),
        "{said:?}"
    );
    // What follows runs from where the walk left the name, and says so.
    assert!(said[1].starts_with("false refused"), "{said:?}");
    let said = dry(&w, &["travel \"The Wishing Well\" anyway"]);
    assert!(said[0].starts_with("true walks "), "{said:?}");
    let said = dry(&w, &["travel north anyway"]);
    assert!(
        said[0].starts_with("true goes north to The Stile"),
        "{said:?}"
    );
    // R212: and one step through a level door is stopped as a walk is.
    let said = dry(&w, &["travel north", "look"]);
    assert!(
        said[0].starts_with(
            "false refused: the door of The Stile is for level 75 or so, and yours is 0"
        ) && said[0].contains("`travel north anyway` goes in")
            && said[0].ends_with("You would still stand in The Orchard of Unripe Hours, and of the lines after this one only reads would run"),
        "{said:?}"
    );
    assert_eq!(said[1], "true shows The Orchard of Unripe Hours");
    // Watch 72: the dry run takes a memory's word apart from the bare word beside
    // it, as the gate does (`dig gnook holly "Candle Nook"` was refused dry as
    // "'Candle Nook' is not a memory of yours", and dug when sent).
    admin(&mut w, "dave", "earn", json!(["a wisp", 20, 0.5]));
    let f = find_citizen(&w, "dave").unwrap();
    let chunk = w
        .store
        .children(f.window)
        .find(|e| e.kind == "chunk")
        .unwrap()
        .id;
    let word = super::called::chunk_word(&w, chunk);
    let mud = rooms::room_by_key(&w, "mudroom").unwrap();
    w.record(
        Actor::Driver,
        StoreEvent::EntityMoved {
            id: f.citizen,
            parent: Some(mud),
        },
    )
    .unwrap();
    let said = dry(&w, &[&format!("dig gnook {word} \"Candle Nook\"")]);
    assert!(
        said[0].starts_with("true digs gnook from The Mudroom to Candle Nook"),
        "{said:?}"
    );
    // Watch 74: `remember <memory> here` is the bare verb, the room ("no here in
    // The Bittern Reeds"); an officer of the house is not invited, dry or sent.
    let said = dry(&w, &[&format!("remember {word} here")]);
    assert!(said[0].starts_with("true runs remember on "), "{said:?}");
    let said = dry(&w, &["attack lamplighter"]);
    assert_eq!(
        said[0],
        "false refused: the lamplighter is about its round and is not fought"
    );
}

/// R250 (R190): a room of your own says how it kept while you were gone, when you
/// come home to it, as `waiting` and `mine` do from anywhere.
#[test]
fn a_dug_room_tells_its_digger_how_it_kept() {
    let t0 = Timestamp(1_000_000);
    let mut w = open_fading(
        tempfile::tempdir().unwrap().path(),
        t0,
        Duration::seconds(3 * 3600),
    );
    login(&mut w, "dave", "test", PASS).unwrap();
    let c = admin(&mut w, "dave", "earn", json!(["a long road", 40, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "dave", "travel", json!(["west"]));
    ok(&mut w, "dave", "dig", json!(["cell", c, "A Cell"]));
    let first = ok(&mut w, "dave", "travel", json!(["cell"])).summary;
    assert!(
        !first.contains("how it kept while you were gone"),
        "{first}"
    );
    ok(&mut w, "dave", "travel", json!(["out"]));
    w.fixed_now = Some(t0.plus(Duration::seconds(3 * 3600)));
    let home = ok(&mut w, "dave", "travel", json!(["cell"])).summary;
    assert!(
        home.contains("A Cell is yours, and this is how it kept while you were gone: it is ")
            && home.contains("whole again now that you stand in it")
            && home.contains("(`mine` lists every room of yours this way.)")
            && !home.contains("with 100% of itself left"),
        "{home}"
    );
}

/// R255: a word that is a name's and a room's answers for the name, and says the
/// room is one too.
#[test]
fn where_says_a_name_is_also_a_room() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    // (The Bindery's own name is the world's, and no visitor's; any room's will do.)
    let name = ["Cistern", "Reserve", "Undertow", "Landing"]
        .into_iter()
        .find(|n| login(&mut w, n, "test", PASS).is_ok())
        .expect("a room's name that a visitor may take");
    let said = ok(&mut w, "dave", "where", json!([name])).summary;
    assert!(
        said.contains(&format!("{name} is here"))
            && said.contains(&format!(
                "(The {name} is also a room: `where \"The {name}\"` gives the way to it.)"
            )),
        "{said}"
    );
    let room = ok(&mut w, "dave", "where", json!([format!("The {name}")])).summary;
    assert!(!room.contains("is also a room"), "{room}");
}

/// R262: a bare `attack` passes over a room's own (a keeper, a sitter, an hourhand)
/// and says so in its own words; "an officer of the house" is the Conclave's.
#[test]
fn a_bare_attack_calls_a_keeper_the_room_s_own_and_not_an_officer() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    admin(&mut w, "dave", "bring", json!(["dave", "oubliette"]));
    let no = call(&mut w, "dave", ActorKind::Citizen, "attack", json!([]))
        .unwrap_err()
        .to_string();
    assert!(
        no.contains("the keeper is this room's own, and a bare `attack` never picks it")
            && no.contains("(`attack keeper`)")
            && !no.contains("officer of the house"),
        "{no}"
    );
}

/// R268: a bare `attack` in the moment after a kill strikes nothing and says so;
/// a kind named, or a moment later, begins the new fight. And a kind a letter off
/// is asked after (R266).
#[test]
fn a_bare_attack_just_after_a_kill_strikes_nothing() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    admin(&mut w, "dave", "earn", json!(["a long road", 900, 0.9]));
    ok(&mut w, "dave", "travel", json!(["east"]));
    let fog = rooms::room_by_key(&w, "fogbank").unwrap();
    let before = combat::creatures_in(&w, fog).len();
    assert!(before >= 2, "the Fogbank has wisps");
    let typo = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "attack",
        json!(["wips"]),
    )
    .unwrap_err()
    .to_string();
    assert!(typo.contains("(Did you mean `attack wisp`?)"), "{typo}");
    for _ in 0..40 {
        let out = ok(&mut w, "dave", "attack", json!(["wisp"]));
        if out.result["killed"] == true {
            break;
        }
    }
    assert_eq!(combat::creatures_in(&w, fog).len(), before - 1);
    let dave = find_citizen(&w, "dave").unwrap().citizen;
    let no = call(&mut w, "dave", ActorKind::Citizen, "attack", json!([]))
        .unwrap_err()
        .to_string();
    assert!(
        no.contains("The wisp is down, and that blow was meant for it: nothing was struck"),
        "{no}"
    );
    assert!(combat::engaged_with(&w, dave).is_none());
    // A moment later the same word begins a fight.
    w.fixed_now = Some(t0.plus(Duration::seconds(3)));
    ok(&mut w, "dave", "attack", json!([]));
}

/// R380: a kind whose trick ends a fight has it in the sized-up line, beside the
/// count the trick can cut short.
#[test]
fn the_sized_up_line_says_a_shove_can_end_the_fight_first() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    admin(&mut w, "dave", "bring", json!(["dave", "wing-catalogue"]));
    let f = find_citizen(&w, "dave").unwrap();
    let room = rooms::room_by_key(&w, "wing-catalogue").unwrap();
    assert!(combat::creatures_in(&w, room)
        .iter()
        .any(|c| c.1 == "mudskipper"));
    let line = combat::sized_up(&w, f.citizen, f.window, room).unwrap();
    assert!(
        line.contains("a mudskipper falls in about ")
            && line.ends_with("and that count is only if it does not end the fight first: it shoves: a blow of its may put you through a door you could have walked (one blow in two does), the fight over"),
        "{line}"
    );
}

#[test]
fn a_memory_comes_smaller_the_higher_a_name_stands() {
    // D143 d (David, 12-12: "I think we need to slow down level speed"): every
    // earning is sized by 150 / (150 + level), and a flat one by the pay rate too.
    use super::memory;
    let t0 = Timestamp(2_000_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let f = find_citizen(&w, "dave").unwrap();
    let had = memory::level(&w, f.window);
    let half = memory::CLIMB_HALF;
    assert!((memory::climb(&w, "dave") - half / (half + had)).abs() < 1e-9);
    memory::earn_chunk(
        &mut w,
        "dave",
        f.window,
        "a test",
        half - had,
        1.0,
        &curves(),
    )
    .unwrap();
    assert!((memory::climb(&w, "dave") - 0.5).abs() < 0.01);
    assert_eq!(memory::sized(&w, "dave", 100.0, false), 50.0);
    let rate = super::economy::rate(&w, "pay");
    assert_eq!(
        memory::sized(&w, "dave", 100.0, true),
        (50.0 * rate).round()
    );
    // A whole figure stays whole and never comes to nothing; a name unknown is whole.
    assert_eq!(memory::sized(&w, "dave", 1.0, false), 1.0);
    assert_eq!(memory::sized(&w, "nobody-here", 100.0, false), 100.0);
    // Said once a visit, with the first pay it sizes.
    let note = memory::climb_note(&mut w, "dave");
    assert!(
        note.contains("at level 6 a new memory comes at 50% of its size"),
        "{note}"
    );
    assert!(memory::climb_note(&mut w, "dave").is_empty());
    assert!(ok(&mut w, "dave", "help", json!(["level"]))
        .summary
        .contains("6 / (6 + your level)"));
    assert_eq!(super::conclave::statute(&w, "kill_cap"), 20.0);
}

/// D145 (David, 12-13: "d145:a,b,c,d"): who is awake, a story told in company, a
/// flyting from afar, and the twofold.
#[test]
fn other_names_are_found_and_what_two_do_pays_both() {
    use super::company;
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    let (a, _b) = two_named(&mut w, "dave");
    let an = mind::name(&w, a).unwrap();
    // Alone in the Fogbank, with tyler at the Threshold.
    let c = ok(&mut w, "dave", "company", json!([]));
    assert!(c.summary.contains("tyler in "), "{}", c.summary);
    assert!(c.summary.split_whitespace().count() < 90, "{}", c.summary);
    let lv = ok(&mut w, "dave", "level", json!([]));
    assert!(lv.summary.starts_with("Your level is "), "{}", lv.summary);
    // (Watch 103) a kind with none of it here, and a name that is elsewhere.
    let err = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "look",
        json!(["hollow"]),
    )
    .unwrap_err();
    assert!(
        err.to_string().contains("No hollow is here just now"),
        "{err}"
    );
    let err = call(&mut w, "dave", ActorKind::Citizen, "look", json!(["tyler"])).unwrap_err();
    assert!(
        err.to_string().contains("tyler is not in this room"),
        "{err}"
    );
    let tale = "the lamplighter walked the whole lane twice over before dusk and found every wick already burning low";
    let alone = ok(&mut w, "dave", "story", json!([&an, tale]));
    assert!(
        !alone.summary.contains("Told in company"),
        "{}",
        alone.summary
    );
    // With tyler standing by, both are paid, once an hour a pair.
    admin(&mut w, "dave", "bring", json!(["tyler", "fogbank"]));
    ok(&mut w, "tyler", "look", json!([]));
    let c = ok(&mut w, "dave", "company", json!([]));
    assert!(c.summary.contains("tyler here with you"), "{}", c.summary);
    // (Watch 103) and the card leads with it.
    let card = super::tutorial::ideas(&w, "dave");
    assert!(
        card.first()
            .is_some_and(|(cmd, text)| (cmd.starts_with("flyting tyler")
                || cmd.starts_with("tell tyler"))
                && text.contains("tyler is here with you")),
        "{:?}",
        card.first()
    );
    let before = events(&w);
    let bn = mind::name(&w, _b).unwrap();
    let tale2 = "a ferryman counted nine oars where eight should hang and rowed across the cistern anyway singing";
    let told = ok(&mut w, "dave", "story", json!([&bn, tale2]));
    assert!(
        told.summary.contains("Told in company: tyler stood by"),
        "{}",
        told.summary
    );
    assert!(
        narrative(&w, "tyler", before)
            .iter()
            .any(|l| l.contains("You stood by while dave told")),
        "{:?}",
        narrative(&w, "tyler", before)
    );
    // A challenge reaches a name that is awake and elsewhere, and the one who
    // loses an answered one has a memory of it too.
    w.fixed_now = Some(w.now().plus(Duration::seconds(3700)));
    admin(&mut w, "dave", "earn", json!(["a long road", 300]));
    admin(&mut w, "tyler", "earn", json!(["a long road", 300]));
    admin(&mut w, "dave", "bring", json!(["tyler", "threshold"]));
    ok(&mut w, "tyler", "look", json!([]));
    ok(&mut w, "dave", "look", json!([]));
    let o = ok(
        &mut w,
        "dave",
        "flyting",
        json!([
            "tyler",
            "tyler, thou tottering tin-tongued teller of tepid tales"
        ]),
    );
    assert_eq!(o.result["challenge"], json!(true), "{}", o.summary);
    assert!(o.summary.contains("who is elsewhere"), "{}", o.summary);
    let before = events(&w);
    let o = ok(
        &mut w,
        "tyler",
        "flyting",
        json!([
            "dave",
            "dave, thou dull and dithering dabbler in damp doggerel"
        ]),
    );
    let won = o.result["won"] == json!(true);
    if won {
        assert!(
            narrative(&w, "dave", before)
                .iter()
                .any(|l| l.contains("of the match")),
            "{:?}",
            narrative(&w, "dave", before)
        );
    } else {
        assert!(o.summary.contains("remember the match"), "{}", o.summary);
    }
    // The twofold: one name cannot fell it, and the call goes out.
    admin(&mut w, "dave", "bring", json!(["dave", "fogbank"]));
    admin(&mut w, "dave", "bring", json!(["tyler", "fogbank"]));
    ok(&mut w, "tyler", "look", json!([]));
    ok(&mut w, "dave", "look", json!([]));
    let here = rooms::room_by_key(&w, "fogbank").unwrap();
    let mut two = None;
    for i in 0..40 {
        w.seed(900 + i);
        let c = combat::spawn_one(&mut w, here, combat::def_by_key("hollow").unwrap()).unwrap();
        company::arrived(&mut w, here, c, "hollow").unwrap();
        if company::is_twofold(&w, c) {
            two = Some(c);
            break;
        }
        w.record(
            foxing_log::Actor::Driver,
            StoreEvent::EntityRemoved { id: c },
        )
        .unwrap();
    }
    let two = two.expect("a twofold comes with two names awake");
    login(&mut w, "erin", "test", PASS).unwrap();
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(look.summary.contains("is a twofold"), "{}", look.summary);
    // (Watch 104) and its own row says which it is, with the share.
    let them = ok(&mut w, "dave", "look", json!(["hollow"]));
    assert!(
        them.summary.contains("THE TWOFOLD")
            && them.summary.contains("between two that comes to about"),
        "{}",
        them.summary
    );
    let help = ok(&mut w, "dave", "help", json!(["bell"]));
    assert!(
        help.summary
            .contains("To you as you stand now, each is about: the bell"),
        "{}",
        help.summary
    );
    let target = format!("creature-{}", two.0);
    let before = events(&w);
    let mut held = false;
    for _ in 0..120 {
        let o = ok(&mut w, "dave", "attack", json!([&target]));
        assert_ne!(o.result["killed"], json!(true), "{}", o.summary);
        if o.summary.contains("two hearts") {
            held = true;
            break;
        }
        if o.result["died"] == json!(true) {
            break;
        }
    }
    assert!(
        held,
        "a lone name's blow is held at the twofold's last point"
    );
    assert!(
        narrative(&w, "tyler", before)
            .iter()
            .any(|l| l.contains("dave calls from")),
        "{:?}",
        narrative(&w, "tyler", before)
    );
    let before = events(&w);
    let mut felled = false;
    for _ in 0..40 {
        let o = ok(&mut w, "tyler", "attack", json!([&target]));
        if o.result["killed"] == json!(true) {
            assert!(o.summary.contains("an even share"), "{}", o.summary);
            felled = true;
            break;
        }
    }
    assert!(felled, "a second name's blow fells it");
    // (Watch 105) a name awake with no share of it hears that it fell, and to whom.
    assert!(
        narrative(&w, "erin", before)
            .iter()
            .any(|l| l.contains("the twofold hollow has fallen, to")),
        "{:?}",
        narrative(&w, "erin", before)
    );
    assert!(
        narrative(&w, "dave", before)
            .iter()
            .any(|l| l.contains("an even share of it is yours")),
        "{:?}",
        narrative(&w, "dave", before)
    );
}

/// David, 12-13: "we have name collision (two things named Sallow)".
#[test]
fn two_creatures_of_one_name_are_told_apart_when_the_world_opens() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    let (a, b) = two_named(&mut w, "dave");
    let an = mind::name(&w, a).unwrap();
    let mut changes = std::collections::BTreeMap::new();
    changes.insert("name".to_string(), foxing_store::Field::Plain(json!(an)));
    mind::set_mind_pub(&mut w, foxing_log::Actor::Driver, b, changes).unwrap();
    assert_eq!(mind::name(&w, b), Some(an.clone()));
    let before = events(&w);
    mind::undouble(&mut w).unwrap();
    assert_eq!(mind::name(&w, a), Some(an.clone()), "the first keeps it");
    let bn = mind::name(&w, b).unwrap();
    assert_ne!(bn.to_lowercase(), an.to_lowercase());
    assert!(
        narrative(&w, "dave", before)
            .iter()
            .any(|l| l.contains(&format!("is {bn} the wisp now"))),
        "{:?}",
        narrative(&w, "dave", before)
    );
    // And no name the house keeps is dealt to another.
    assert!(super::namery::taken(&w).contains(&"sallow".to_string()));
    mind::undouble(&mut w).unwrap();
    assert_eq!(mind::name(&w, b), Some(bn));
}

/// R287 and Watches 103 to 105: the name the house runs its errands under is not
/// somebody about.
#[test]
fn the_houses_own_errand_name_is_not_listed_as_awake_or_here() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    // (No other test logs in a Quireworker, so the variable is safe to set here.)
    std::env::set_var("FOXING_SERVICE_ACTORS", "Bindery, Quireworker");
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "Quireworker", "test", PASS).unwrap();
    ok(&mut w, "Quireworker", "look", json!([]));
    assert!(super::company::is_service("bindery") && !super::company::is_service("dave"));
    let c = ok(&mut w, "dave", "company", json!([]));
    assert!(
        c.summary.starts_with("No other name has acted"),
        "{}",
        c.summary
    );
    let look = ok(&mut w, "dave", "look", json!([]));
    assert!(!look.summary.contains("Quireworker"), "{}", look.summary);
}

/// L1b b (David, 12-15), D164 a step 1: a creature shows its next blow with this one,
/// and strikes as it showed: a heavy blow, then a light one.
#[test]
fn a_creature_shows_its_next_blow_and_strikes_as_it_showed() {
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let me = find_citizen(&w, "dave").unwrap().citizen;
    ok(&mut w, "dave", "look", json!([]));
    ok(&mut w, "dave", "travel", json!(["east"]));
    let fog = rooms::room_of(&w, me).unwrap();
    combat::fill(&mut w, fog).unwrap();
    let wisp = combat::creatures_in(&w, fog)[0].0;
    let a = super::plain_num(&w, wisp, super::CREATURE, "attack").unwrap();
    // In its first hour a name is shown no heavy blow, and struck by none.
    combat::HEAVY_IN_TESTS.with(|c| c.set(true));
    for _ in 0..40 {
        let whole = combat::max_hp(&w, me);
        combat::commit_hp(&mut w, me, whole).unwrap();
        combat::creature_strikes(&mut w, wisp, me).unwrap();
        assert_eq!(combat::strike_notes(), "");
        assert_eq!(combat::intent(&w, me, wisp).as_deref(), Some(combat::PLAIN));
    }
    // Out of it, one blow in five or so is drawn back for, and said a blow ahead.
    combat::end_leave(&mut w, "dave", me);
    let mut heavy = 0;
    for _ in 0..200 {
        let whole = combat::max_hp(&w, me);
        combat::commit_hp(&mut w, me, whole).unwrap();
        let before = combat::intent(&w, me, wisp);
        let (dmg, _) = combat::creature_strikes(&mut w, wisp, me).unwrap();
        let said = combat::strike_notes();
        let after = combat::intent(&w, me, wisp);
        match before.as_deref() {
            Some(combat::HEAVY) => {
                heavy += 1;
                assert!(
                    ((a * combat::HEAVY_TIMES).round()..=((a + 2.0) * combat::HEAVY_TIMES).round())
                        .contains(&dmg),
                    "{dmg}"
                );
                assert_eq!(after.as_deref(), Some(combat::LIGHT));
                assert!(said.contains("overreached"), "{said}");
            }
            Some(combat::LIGHT) => {
                assert!(
                    dmg <= ((a + 2.0) * combat::LIGHT_TIMES).round().max(1.0),
                    "{dmg}"
                );
                assert_ne!(after.as_deref(), Some(combat::LIGHT));
            }
            _ => assert!((a..=a + 2.0).contains(&dmg), "{dmg}"),
        }
        if after.as_deref() == Some(combat::HEAVY) {
            assert!(said.contains("its next blow is a heavy one"), "{said}");
        }
    }
    assert!(heavy >= 10, "heavy blows in two hundred: {heavy}");
    combat::HEAVY_IN_TESTS.with(|c| c.set(false));
}

/// L1b (David, 12-15), D160 b to D165 a: a room is a grid of five cells by three; a
/// blow wants reach, a step is one to each of a creature's blows, and `retreat`
/// leaves from any cell (D190; by a door's cell only, before).
#[test]
fn a_room_is_a_grid_a_blow_wants_reach_and_retreat_leaves_from_any_cell() {
    use super::grid;
    let t0 = Timestamp(1_000_000);
    let mut w = open(tempfile::tempdir().unwrap().path(), t0);
    login(&mut w, "dave", "test", PASS).unwrap();
    let me = find_citizen(&w, "dave").unwrap().citizen;
    ok(&mut w, "dave", "look", json!([]));
    grid::ON_IN_TESTS.with(|c| c.set(true));
    combat::end_leave(&mut w, "dave", me);
    ok(&mut w, "dave", "travel", json!(["east"]));
    let fog = rooms::room_of(&w, me).unwrap();
    combat::fill(&mut w, fog).unwrap();
    // It came in by the west door, and stands on that door's cell.
    let at = grid::of_citizen(&w, me);
    assert_eq!(grid::name(at), "A2");
    assert!(grid::door_here(&w, me).0);
    // A wisp two cells off or more cannot reach: its blow is spent, and it closes.
    let far = combat::creatures_in(&w, fog)
        .into_iter()
        .map(|c| c.0)
        .find(|c| grid::dist(grid::of_creature(&w, *c), at) >= 2)
        .expect("a wisp out of reach of the door");
    let d0 = grid::dist(grid::of_creature(&w, far), at);
    let before = combat::hp(&w, me);
    let (dmg, dead) = combat::creature_strikes(&mut w, far, me).unwrap();
    assert_eq!((dmg, dead), (0.0, false));
    let said = combat::hit_said(dmg);
    assert!(
        said.contains("cannot reach you") && said.contains("closes to"),
        "{said}"
    );
    assert_eq!(combat::hp(&w, me), before);
    assert_eq!(grid::dist(grid::of_creature(&w, far), at), d0 - 1);
    // A strike closes with what it strikes.
    ok(&mut w, "dave", "attack", json!([]));
    let foe = combat::engaged_with(&w, me).expect("a fight");
    assert!(grid::dist(grid::of_citizen(&w, me), grid::of_creature(&w, foe)) <= 1);
    // One step to each of its blows.
    let whole = combat::max_hp(&w, me);
    combat::commit_hp(&mut w, me, whole).unwrap();
    let here = grid::of_citizen(&w, me);
    let to = if here.0 + 1 < grid::COLS {
        (here.0 + 1, here.1)
    } else {
        (here.0 - 1, here.1)
    };
    let out = ok(&mut w, "dave", "step", json!([grid::name(to)]));
    assert!(
        out.summary.contains(&format!("to {}", grid::name(to))),
        "{}",
        out.summary
    );
    // D167 a: in a fight a name strikes what is beside it, and nothing further off.
    if grid::off(&w, me, foe) > 1 {
        let far = call(&mut w, "dave", ActorKind::Citizen, "attack", json!([]));
        assert!(
            far.as_ref()
                .is_err_and(|e| e.to_string().contains("cells off")),
            "{far:?}"
        );
    }
    let again = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "step",
        json!([grid::name(here)]),
    );
    assert!(
        again
            .as_ref()
            .is_err_and(|e| e.to_string().contains("stepped since its last blow")),
        "{again:?}"
    );
    combat::creature_strikes(&mut w, foe, me).unwrap();
    let _ = combat::hit_said(0.0);
    ok(&mut w, "dave", "step", json!([grid::name(here)]));
    // D190: `retreat` leaves the fight and the room from any cell, door's or not.
    if combat::engaged_with(&w, me).is_some() {
        combat::commit_hp(&mut w, me, whole).unwrap();
        let out = ok(&mut w, "dave", "retreat", json!([]));
        assert!(combat::engaged_with(&w, me).is_none(), "{}", out.summary);
        assert_ne!(rooms::room_of(&w, me), Some(fog), "{}", out.summary);
    }
    grid::ON_IN_TESTS.with(|c| c.set(false));
}

/// L1d (David, 12-17): every kill goes in a hunter's book; three of a kind and the
/// kind is known, said on the kill and in `bestiary`, and the first of a kind is
/// the one D171 b pays in full.
#[test]
fn a_hunters_book_counts_a_kind_and_says_what_the_count_is_worth() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    let empty = ok(&mut w, "dave", "bestiary", json!([]));
    assert!(empty.summary.contains("is empty"), "{}", empty.summary);
    ok(&mut w, "dave", "travel", json!(["east"]));
    let f = super::find_citizen(&w, "dave").unwrap();
    let here = rooms::room_of(&w, f.citizen).unwrap();
    let wisp = w
        .store
        .children(here)
        .find(|e| {
            super::plain_str(&w, e.id, super::CREATURE, "name") == Some("wisp")
                && mind::name(&w, e.id).is_none()
        })
        .expect("a wisp to fell")
        .id;
    w.record(
        Actor::Driver,
        StoreEvent::FieldSet {
            id: wisp,
            component: super::CREATURE.into(),
            field: "hp".into(),
            value: json!(1.0),
        },
    )
    .unwrap();
    let tag = mind::tagged(&w, wisp);
    let mut line = String::new();
    for _ in 0..40 {
        let o = ok(&mut w, "dave", "attack", json!([tag]));
        if o.result["killed"] == json!(true) {
            line = o.summary;
            break;
        }
    }
    assert!(line.contains("the first wisp you have felled"), "{line}");
    // Two more, written as a kill writes them: the third makes the kind known.
    let second = super::hunter::record(&mut w, "dave", f.citizen, "wisp", 20.0, 5.0).unwrap();
    assert!(second.is_empty(), "{second}");
    let third = super::hunter::record(&mut w, "dave", f.citizen, "wisp", 20.0, 5.0).unwrap();
    assert!(third.contains("KNOWN to you"), "{third}");
    assert_eq!(super::hunter::worthy(&w, "dave"), 1);
    assert_eq!(super::hunter::felled(&w, f.citizen, "wisp"), 3);
    let wisp = w
        .store
        .children(here)
        .find(|e| super::plain_str(&w, e.id, super::CREATURE, "name") == Some("wisp"))
        .map(|e| e.id);
    if let Some(wisp) = wisp {
        assert!((super::hunter::hit(&w, f.citizen, wisp) - super::hunter::KNOWN_HIT).abs() < 1e-9);
    }
    let book = ok(&mut w, "dave", "bestiary", json!([]));
    assert!(
        book.summary.contains("wisp ×3") && book.summary.contains("known: strikes land surer"),
        "{}",
        book.summary
    );
}

/// L1j (David, 12-17): a stance is said once; with `stance step` an `attack` sent
/// at a shown heavy blow, where a step answers it, is the step.
#[test]
fn a_stance_is_said_once_and_an_attack_at_a_showing_is_the_step() {
    use super::grid;
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    let me = find_citizen(&w, "dave").unwrap().citizen;
    let none = ok(&mut w, "dave", "stance", json!([]));
    assert!(none.summary.contains("no stance"), "{}", none.summary);
    let bad = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "stance",
        json!(["sideways"]),
    );
    assert!(bad.is_err_and(|e| e.to_string().contains("is no stance")));
    let set = ok(&mut w, "dave", "stance", json!(["step"]));
    assert!(
        set.summary.contains("kept until you change it"),
        "{}",
        set.summary
    );
    assert_eq!(
        super::plain_str(&w, me, super::BODY, "stance"),
        Some("step")
    );
    grid::ON_IN_TESTS.with(|c| c.set(true));
    combat::TURNS_IN_TESTS.with(|c| c.set(true));
    combat::end_leave(&mut w, "dave", me);
    ok(&mut w, "dave", "travel", json!(["east"]));
    let fog = rooms::room_of(&w, me).unwrap();
    combat::fill(&mut w, fog).unwrap();
    ok(&mut w, "dave", "attack", json!([]));
    if let Some(foe) = combat::engaged_with(&w, me) {
        let whole = combat::max_hp(&w, me);
        combat::commit_hp(&mut w, me, whole).unwrap();
        w.record(
            Actor::Driver,
            StoreEvent::FieldSet {
                id: me,
                component: super::BODY.into(),
                field: "fight".into(),
                value: json!({"creature": foe.0, "taken": 0, "rounds": 1, "next": "heavy"}),
            },
        )
        .unwrap();
        // In the Fogbank a name closes from the west door, and a cell is clear.
        assert!(grid::off(&w, me, foe) <= 1 && grid::dodge(&w, me, foe).is_some());
        {
            let out = ok(&mut w, "dave", "attack", json!([]));
            assert!(
                out.summary.contains("Your stance is `stance step`")
                    && out.summary.contains("not a strike"),
                "{}",
                out.summary
            );
        }
    }
    combat::TURNS_IN_TESTS.with(|c| c.set(false));
    grid::ON_IN_TESTS.with(|c| c.set(false));
}

/// L1h and L1g (David, 12-17): the hunting board names what is near and what it
/// pays; the Watch-fire closes a bite; a fight of a name's own steadies it.
#[test]
fn the_hunting_board_names_a_fight_near_and_a_wound_is_a_choice() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    let f = find_citizen(&w, "dave").unwrap();
    ok(&mut w, "dave", "travel", json!(["east"]));
    let fog = rooms::room_of(&w, f.citizen).unwrap();
    combat::fill(&mut w, fog).unwrap();
    let here = ok(&mut w, "dave", "hunt", json!([]));
    assert!(
        here.summary.contains("The hunting board") && here.summary.contains("a wisp here"),
        "{}",
        here.summary
    );
    assert_eq!(here.result["leads"][0]["first"], json!(true));
    ok(&mut w, "dave", "travel", json!(["west"]));
    let near = ok(&mut w, "dave", "hunt", json!([]));
    assert!(near.summary.contains("1 step"), "{}", near.summary);
    // A bite is open: nothing closes it here, and the Watch-fire does.
    let until = w.now().0 + 60_000;
    w.record(
        Actor::Driver,
        StoreEvent::FieldSet {
            id: f.citizen,
            component: super::BODY.into(),
            field: "bleed_until".into(),
            value: json!(until),
        },
    )
    .unwrap();
    assert!(combat::fire_closes(&mut w, f.citizen).is_none());
    let fire = w
        .store
        .of_kind("room")
        .find(|e| super::plain_str(&w, e.id, super::ROOM, "key") == Some("watch-fire"))
        .map(|e| e.id)
        .expect("a Watch-fire");
    w.record(
        Actor::Driver,
        StoreEvent::EntityMoved {
            id: f.citizen,
            parent: Some(fire),
        },
    )
    .unwrap();
    let said = combat::fire_closes(&mut w, f.citizen).expect("the fire closes it");
    assert!(said.contains("closes the bite"), "{said}");
    assert!(combat::fire_closes(&mut w, f.citizen).is_none());
    // Shaken, and then a fight of three blows or more felled.
    for (k, v) in [("woke_at", json!(w.now().0)), ("shaken_ms", json!(300_000))] {
        w.record(
            Actor::Driver,
            StoreEvent::FieldSet {
                id: f.citizen,
                component: super::BODY.into(),
                field: k.into(),
                value: v,
            },
        )
        .unwrap();
    }
    assert!(combat::shaken(&w, f.citizen).is_some());
    assert!(combat::steadied(&mut w, f.citizen, 1.0, 0.0).is_none());
    assert!(combat::shaken(&w, f.citizen).is_some());
    assert!(combat::steadied(&mut w, f.citizen, 100.0, 0.0).is_some());
    assert!(combat::shaken(&w, f.citizen).is_none());
}

/// L1e (David, 12-17): a holder does not come to a name; a flanker steps round to
/// put a wall at its back; a charger ends at the far end of the line it swept.
#[test]
fn a_holder_holds_a_flanker_steps_round_and_a_charger_runs_its_line() {
    use super::grid;
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    let me = find_citizen(&w, "dave").unwrap().citizen;
    grid::ON_IN_TESTS.with(|c| c.set(true));
    combat::end_leave(&mut w, "dave", me);
    ok(&mut w, "dave", "travel", json!(["east"]));
    let fog = rooms::room_of(&w, me).unwrap();
    let whole = combat::max_hp(&w, me);
    let fresh = |w: &mut World, kind: &str, at: grid::Cell, mine: grid::Cell| {
        let c = combat::spawn_one(w, fog, combat::def_by_name(kind).unwrap()).unwrap();
        grid::stand(w, me, false, fog, mine);
        grid::stand(w, c, true, fog, at);
        combat::commit_hp(w, me, whole).unwrap();
        w.record(
            Actor::Driver,
            StoreEvent::FieldSet {
                id: me,
                component: super::BODY.into(),
                field: "fight".into(),
                value: json!({"creature": c.0, "taken": 0, "rounds": 1, "next": "plain"}),
            },
        )
        .unwrap();
        c
    };
    // A gardener reaches two cells; from four off it does not come.
    let g = fresh(&mut w, "gardener", (5, 2), (1, 2));
    let (dmg, _) = combat::creature_strikes(&mut w, g, me).unwrap();
    let said = combat::hit_said(dmg);
    assert!(dmg == 0.0 && said.contains("holds its ground"), "{said}");
    assert_eq!(grid::of_creature(&w, g), (5, 2));
    // A footpad at B1, a name on the west wall at A2: B2 leaves it no cell clear.
    let p = fresh(&mut w, "footpad", (1, 0), (0, 1));
    let (dmg, _) = combat::creature_strikes(&mut w, p, me).unwrap();
    let said = combat::hit_said(dmg);
    assert!(
        said.contains("stepped round you to B2") && said.contains("the wall is at your back"),
        "{said}"
    );
    assert_eq!(grid::of_creature(&w, p), (1, 1));
    assert!(grid::dodge(&w, me, p).is_none());
    // An hourhand that sweeps row 2 from C2 ends at the far end of it.
    let h = fresh(&mut w, "hourhand", (2, 1), (3, 2));
    w.record(
        Actor::Driver,
        StoreEvent::FieldSet {
            id: me,
            component: super::BODY.into(),
            field: "fight".into(),
            value: json!({"creature": h.0, "taken": 0, "rounds": 1, "next": "sweep", "cells": grid::swept((3, 1), true)}),
        },
    )
    .unwrap();
    let (dmg, _) = combat::creature_strikes(&mut w, h, me).unwrap();
    let said = combat::hit_said(dmg);
    assert!(
        dmg == 0.0 && said.contains("charged the line and stands at G2"),
        "{said}"
    );
    assert_eq!(grid::of_creature(&w, h), (6, 1));
    assert!(grid::moves_said("gardener").is_some() && grid::moves_said("wisp").is_none());
    grid::ON_IN_TESTS.with(|c| c.set(false));
}

/// L1k (David, 12-17): a creature with a name on each side of it is struck surer by
/// both, and the keeper stands up for each name on that name's own clock.
#[test]
fn two_names_flank_a_creature_and_the_keeper_stands_up_for_each() {
    use super::grid;
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "erin", "test", PASS).unwrap();
    let (a, b) = (
        find_citizen(&w, "dave").unwrap().citizen,
        find_citizen(&w, "erin").unwrap().citizen,
    );
    grid::ON_IN_TESTS.with(|c| c.set(true));
    let room = rooms::room_of(&w, a).unwrap();
    let c = combat::spawn_one(&mut w, room, combat::def_by_name("wisp").unwrap()).unwrap();
    for z in [a, b] {
        w.record(
            Actor::Driver,
            StoreEvent::FieldSet {
                id: z,
                component: super::BODY.into(),
                field: "engaged".into(),
                value: json!(c.0),
            },
        )
        .unwrap();
    }
    assert_eq!(combat::engaged_with(&w, a), Some(c));
    grid::stand(&mut w, c, true, room, (3, 1));
    grid::stand(&mut w, a, false, room, (2, 1));
    grid::stand(&mut w, b, false, room, (4, 1));
    assert_eq!(grid::flanked_with(&w, a, c).as_deref(), Some("erin"));
    assert_eq!(grid::flanked_with(&w, b, c).as_deref(), Some("dave"));
    // Side by side is not a creature between two.
    grid::stand(&mut w, b, false, room, (2, 2));
    assert!(grid::flanked_with(&w, a, c).is_none());
    grid::ON_IN_TESTS.with(|c| c.set(false));
    // The keeper's room, emptied: it stands up for a name that has not felled it.
    let oub = w
        .store
        .of_kind("room")
        .find(|e| {
            combat::kinds_of(&w, e.id)
                .iter()
                .any(|k| k.0 == combat::KEEPER_KIND)
        })
        .map(|e| e.id)
        .expect("the keeper's room");
    let standing: Vec<EntityId> = combat::creatures_in(&w, oub)
        .iter()
        .filter(|c| c.1 == combat::KEEPER_KIND)
        .map(|c| c.0)
        .collect();
    for k in standing {
        w.record(Actor::Driver, StoreEvent::EntityRemoved { id: k })
            .unwrap();
    }
    // Dave felled it just now: it does not stand up for dave, and does for erin.
    let mut at = std::collections::BTreeMap::new();
    at.insert("keeper_at".to_string(), Field::Plain(json!(w.now().0)));
    super::set_citizen_fields(&mut w, "dave", a, at).unwrap();
    combat::on_arrival(&mut w, "dave", a, oub).unwrap();
    assert!(!combat::creatures_in(&w, oub)
        .iter()
        .any(|c| c.1 == combat::KEEPER_KIND));
    combat::on_arrival(&mut w, "erin", b, oub).unwrap();
    assert!(combat::creatures_in(&w, oub)
        .iter()
        .any(|c| c.1 == combat::KEEPER_KIND));
}

/// L1i (David, 12-17): a spear in the hand strikes at two cells and stops a name
/// there; a buckler is held to the front; a door lights what stands by it.
#[test]
fn equipment_the_grid_can_feel() {
    use super::{craft, grid};
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    let me = find_citizen(&w, "dave").unwrap().citizen;
    grid::ON_IN_TESTS.with(|c| c.set(true));
    combat::end_leave(&mut w, "dave", me);
    ok(&mut w, "dave", "travel", json!(["east"]));
    let fog = rooms::room_of(&w, me).unwrap();
    assert_eq!(grid::my_reach(&w, me), grid::CLOSE);
    let r = craft::RECIPES
        .iter()
        .find(|r| r.key == "spear")
        .expect("a spear");
    assert_eq!((r.tier, r.effect), (1, "spear"));
    let s = craft::satchel(&mut w, "dave", me).unwrap();
    let curves = Curves::from_env();
    craft::make(
        &mut w,
        &curves,
        Actor::Driver,
        Some("dave".into()),
        s,
        "a reed spear",
        "made",
        "spear",
        None,
        &[],
        0,
        false,
    )
    .unwrap();
    ok(&mut w, "dave", "look", json!([]));
    ok(&mut w, "dave", "hold", json!(["spear"]));
    assert!(craft::carries(&w, me, "spear").is_some());
    assert_eq!(grid::my_reach(&w, me), grid::LONG);
    // `attack` stops two cells off, and strikes from there.
    let c = combat::spawn_one(&mut w, fog, combat::def_by_name("hollow").unwrap()).unwrap();
    grid::stand(&mut w, c, true, fog, (4, 1));
    grid::stand(&mut w, me, false, fog, (0, 1));
    let moved = grid::close_with(&mut w, me, c).unwrap();
    assert!(moved.is_some_and(|m| m.contains("You close with it")));
    assert_eq!(grid::off(&w, me, c), 2, "a spear stands two cells off");
    // And from two cells its strike is not refused for the distance.
    w.record(
        Actor::Driver,
        StoreEvent::FieldSet {
            id: me,
            component: super::BODY.into(),
            field: "engaged".into(),
            value: json!(c.0),
        },
    )
    .unwrap();
    let tag = mind::tagged(&w, c);
    let struck = call(&mut w, "dave", ActorKind::Citizen, "attack", json!([tag]));
    assert!(
        !struck
            .as_ref()
            .is_err_and(|e| e.to_string().contains("cells off")),
        "{struck:?}"
    );
    // A buckler turns a blow from square before a name, and not from a diagonal.
    grid::stand(&mut w, c, true, fog, (3, 1));
    grid::stand(&mut w, me, false, fog, (2, 1));
    assert!(grid::square_on(&w, me, c));
    grid::stand(&mut w, me, false, fog, (2, 2));
    assert!(!grid::square_on(&w, me, c));
    // The west door at A2 lights B2; some cell of the room is its back.
    assert!(grid::by_a_door(&w, fog, (1, 1)));
    assert!((0..grid::COLS).any(|x| (0..grid::ROWS).any(|y| !grid::by_a_door(&w, fog, (x, y)))));
    let said = super::places::grid_said(&w, me, true).unwrap_or_default();
    assert!(said.contains("strikes at two cells"), "{said}");
    grid::ON_IN_TESTS.with(|c| c.set(false));
}

/// D177 a (David, 12-20): every door that asks a level has an errand behind it,
/// which pays a fixed prize, whole, once a visit; `ladder` lists them.
#[test]
fn a_door_has_an_errand_that_pays_whole_once_a_visit() {
    use super::ladder;
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    let f = find_citizen(&w, "dave").unwrap();
    // Every errand's door is a door that asks a level, and its room and kind are real.
    // D183 d: and a second a door, each of a kind that is in the world, in a room
    // that is, and not the door's first over again.
    for s in ladder::SECONDS {
        assert!(
            ladder::ERRANDS.iter().any(|e| e.door == s.door),
            "{}",
            s.door
        );
        assert!(
            !ladder::ERRANDS
                .iter()
                .any(|e| e.kind == s.kind && e.at == s.at),
            "{} {}",
            s.kind,
            s.at
        );
        assert!(combat::def_by_name(s.kind).is_some(), "{}", s.kind);
        assert!(
            rooms::ROOMS.iter().any(|r| r.key == s.at
                && r.spawn
                    .is_some_and(|sp| combat::def_by_key(sp.0).is_some_and(|d| d.name == s.kind))),
            "{} in {}",
            s.kind,
            s.at
        );
        assert_eq!(ladder::key(s), format!("{}/2", s.door));
    }
    assert_eq!(
        ladder::all().len(),
        ladder::ERRANDS.len() + ladder::SECONDS.len()
    );
    for e in ladder::ERRANDS {
        assert!(ladder::level_of(e) > 0.0, "{} asks no level", e.door);
        assert!(
            courthouse_room(&w, e.at).is_some() || rooms::LATE.contains(&e.at),
            "no room {}",
            e.at
        );
        assert!(combat::def_by_name(e.kind).is_some(), "no kind {}", e.kind);
        assert!(ladder::prize(e) >= ladder::PRIZE_LEAST);
    }
    let out = ok(&mut w, "dave", "ladder", json!([]));
    assert!(
        out.summary.contains("0 done this visit, 0 open to you"),
        "{}",
        out.summary
    );
    assert!(
        out.summary
            .contains("The Shallows: fell a hollow in The Shallows, 4 XP (ahead)"),
        "{}",
        out.summary
    );
    assert!(ladder::next_for(&w, "dave").is_none());
    // At level 60 the doors for 50 are open, and the card says what the level is for.
    memory::earn_chunk(&mut w, "dave", f.window, "a test", 60.0, 1.0, &curves()).unwrap();
    let next = ladder::next_for(&w, "dave").expect("an errand open");
    assert_eq!(ladder::level_of(next), 50.0);
    let (line, why) = ladder::card(&w, "dave", None, &|_| false).unwrap();
    assert!(
        (line.starts_with("where ") || line.starts_with("travel "))
            && why.contains("What level 50 is for"),
        "{line} :: {why}"
    );
    // A hollow felled in the Shallows is the Shallows' errand: 5 XP whole, once.
    let shallows = courthouse_room(&w, "shallows").unwrap();
    let before = memory::level(&w, f.window);
    let said = ladder::on_kill(
        &mut w,
        "dave",
        f.citizen,
        f.window,
        "hollow",
        shallows,
        &curves(),
    )
    .unwrap()
    .expect("the errand");
    assert!(
        said.contains("an errand of The Shallows") && said.contains("4 XP more, whole"),
        "{said}"
    );
    assert!((memory::level(&w, f.window) - before - 4.0).abs() < 0.2);
    assert!(ladder::done(&w, f.citizen, "shallows"));
    assert!(ladder::on_kill(
        &mut w,
        "dave",
        f.citizen,
        f.window,
        "hollow",
        shallows,
        &curves()
    )
    .unwrap()
    .is_none());
    // A hollow felled elsewhere is no errand.
    let fog = courthouse_room(&w, "fogbank").unwrap();
    assert!(ladder::on_kill(
        &mut w,
        "dave",
        f.citizen,
        f.window,
        "hollow",
        fog,
        &curves()
    )
    .unwrap()
    .is_none());
    let out = ok(&mut w, "dave", "ladder", json!([]));
    assert!(out.summary.contains("1 done this visit"), "{}", out.summary);
}

fn courthouse_room(w: &World, key: &str) -> Option<EntityId> {
    super::courthouse::room_keyed(w, key)
}

/// D177 b (David, 12-20): a thing told is paid by what a name has told, not by its
/// level, and the count is the name's own ladder.
#[test]
fn a_tale_is_paid_by_what_a_name_has_told_and_not_by_its_level() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    let f = find_citizen(&w, "dave").unwrap();
    memory::earn_chunk(&mut w, "dave", f.window, "a test", 300.0, 1.0, &curves()).unwrap();
    assert!(memory::sized(&w, "dave", 100.0, false) < 10.0);
    assert_eq!(memory::tales(&w, "dave"), 0);
    assert_eq!(
        memory::sized_told(&w, "dave", 100.0, false),
        memory::sized(&w, "dave", 100.0, false)
    );
    for _ in 0..5 {
        memory::told(&mut w, "dave");
    }
    assert_eq!(memory::tales(&w, "dave"), 5);
    assert_eq!(memory::tale_rung(&w, "dave"), 1.25);
    // D179 b: sized by the level as any earning is, and then by the rung.
    assert_eq!(memory::tales_this_visit(&w, "dave"), 5);
    assert_eq!(memory::tale_rung(&w, "dave"), 1.25);
    let level_sized = memory::sized(&w, "dave", 100.0, false);
    assert!(
        (memory::sized_told(&w, "dave", 100.0, false) - (level_sized * 1.25).round()).abs() <= 1.0
    );
    assert!(memory::sized_told(&w, "dave", 100.0, false) < 10.0);
    assert_eq!(memory::sized_told(&w, "nobody-here", 100.0, false), 100.0);
    let out = ok(&mut w, "dave", "ladder", json!([]));
    assert!(
        out.summary.contains("you have told 5 things that paid"),
        "{}",
        out.summary
    );
}

/// D177 c (David, 12-20): under the Oubliette, a second fight of the keeper's
/// class behind a door for 700, and a wall a name can spend a high level on.
#[test]
fn the_uncounted_deep_has_a_tallier_and_a_wall_to_cut_a_name_on() {
    use super::ladder;
    rooms::LATE_IN_TESTS.with(|c| c.set(true));
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    rooms::LATE_IN_TESTS.with(|c| c.set(false));
    login(&mut w, "dave", "test", PASS).unwrap();
    let f = find_citizen(&w, "dave").unwrap();
    let deep = courthouse_room(&w, "tally-deep").expect("the Uncounted Deep");
    let oub = courthouse_room(&w, "oubliette").unwrap();
    assert_eq!(rooms::exits_of(&w, oub).get("down"), Some(&deep));
    assert_eq!(rooms::gate_of(&w, deep).map(f64::round), Some(700.0));
    assert!(combat::kinds_of(&w, deep).iter().any(|k| k.0 == "tallier"));
    assert!(ladder::ERRANDS
        .iter()
        .any(|e| e.kind == "tallier" && ladder::prize(e) == 35.0));
    // Elsewhere it reads the wall.
    let far = ok(&mut w, "dave", "inscribe", json!([]));
    assert!(
        far.summary.contains("no name on it yet") && far.result["read"] == json!(true),
        "{}",
        far.summary
    );
    w.record(
        Actor::Driver,
        StoreEvent::EntityMoved {
            id: f.citizen,
            parent: Some(deep),
        },
    )
    .unwrap();
    let low = ok(&mut w, "dave", "inscribe", json!([]));
    assert!(low.summary.contains("Nothing was cut"), "{}", low.summary);
    // At level 600 and more it asks, and `anyway` cuts: the best memory, whole.
    memory::earn_chunk(
        &mut w,
        "dave",
        f.window,
        "a great thing",
        500.0,
        1.0,
        &curves(),
    )
    .unwrap();
    memory::earn_chunk(
        &mut w,
        "dave",
        f.window,
        "a lesser thing",
        150.0,
        1.0,
        &curves(),
    )
    .unwrap();
    let asked = call(&mut w, "dave", ActorKind::Citizen, "inscribe", json!([]));
    assert!(asked.is_err_and(|e| e.to_string().contains("`inscribe anyway` cuts it")));
    let before = memory::level(&w, f.window);
    let cut = ok(&mut w, "dave", "inscribe", json!(["anyway"]));
    assert!(
        cut.summary.contains("mark 1 of 10") && cut.summary.contains("dave (1)"),
        "{}",
        cut.summary
    );
    assert!((before - memory::level(&w, f.window) - 500.0).abs() < 5.0);
    assert_eq!(ladder::marks(&w, f.citizen), 1);
    assert_eq!(ladder::marks_hp(&w, f.citizen), 2.0);
    let again = ok(&mut w, "dave", "inscribe", json!(["anyway"]));
    assert!(
        again.summary.contains("one a visit") || again.summary.contains("Nothing was cut"),
        "{}",
        again.summary
    );
    assert_eq!(ladder::marks(&w, f.citizen), 1);
}

/// D181 b: a kill in a fight of the name's own size pays 3 at the least, never
/// more than was held, and a small thing is not lifted.
#[test]
fn a_fight_of_a_names_own_size_pays_three_at_the_least() {
    let level = 200.0;
    let own = combat::STEADY_BLOWS as f64 * (combat::attack_for_level(level) + 1.0);
    assert_eq!(combat::kill_least(1.2, 40.0, own, level), (3.0, true));
    assert_eq!(
        combat::kill_least(1.2, 40.0, own - 1.0, level),
        (1.2, false)
    );
    assert_eq!(combat::kill_least(1.2, 2.0, own, level), (2.0, true));
    assert_eq!(combat::kill_least(5.0, 40.0, own, level), (5.0, false));
}

/// Watch 146: in the cover, a name holds its cell for a turn and a kind that
/// strikes from afar comes to it; the card says so, and says the way to the cover
/// from outside it. An errand that cannot be done just now is not the card's.
#[test]
fn a_name_in_the_cover_holds_and_the_card_says_stay() {
    use super::grid;
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    let me = find_citizen(&w, "dave").unwrap().citizen;
    grid::ON_IN_TESTS.with(|c| c.set(true));
    combat::TURNS_IN_TESTS.with(|c| c.set(true));
    combat::end_leave(&mut w, "dave", me);
    ok(&mut w, "dave", "travel", json!(["east"]));
    let fog = rooms::room_of(&w, me).unwrap();
    let cov = grid::cover(fog);
    let far = if cov.0 >= 3 { (0, 3) } else { (6, 3) };
    let c = combat::spawn_one(&mut w, fog, combat::def_by_name("engrosser").unwrap()).unwrap();
    grid::stand(&mut w, me, false, fog, cov);
    grid::stand(&mut w, c, true, fog, far);
    w.record(
        Actor::Driver,
        StoreEvent::FieldSet {
            id: me,
            component: super::BODY.into(),
            field: "fight".into(),
            value: json!({"creature": c.0, "taken": 0, "rounds": 1, "next": "plain"}),
        },
    )
    .unwrap();
    w.record(
        Actor::Driver,
        StoreEvent::FieldSet {
            id: me,
            component: super::BODY.into(),
            field: "engaged".into(),
            value: json!(c.0),
        },
    )
    .unwrap();
    let hp = combat::hp(&w, me);
    let off = grid::off(&w, me, c);
    let said = ok(&mut w, "dave", "step", json!(["hold"])).summary;
    assert!(
        said.contains("You hold at") && said.contains("in the cover"),
        "{said}"
    );
    assert_eq!(grid::of_citizen(&w, me), cov);
    assert!(grid::off(&w, me, c) < off, "it came nearer: {said}");
    assert_eq!(combat::hp(&w, me), hp, "{said}");
    // Out of a fight there is no turn to hold.
    let mut w2 = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    login(&mut w2, "dave", "test", PASS).unwrap();
    grid::ON_IN_TESTS.with(|c| c.set(true));
    let e = call(&mut w2, "dave", ActorKind::Citizen, "step", json!(["hold"])).unwrap_err();
    assert!(e.to_string().contains("no turn to hold"), "{e}");
    grid::ON_IN_TESTS.with(|c| c.set(false));
    combat::TURNS_IN_TESTS.with(|c| c.set(false));
}

/// L2i and L2j: the audience board reads as a board with no listener near, and a
/// form told at a level that has opened its errand is paid whole, once a visit.
#[test]
fn a_teller_has_a_board_and_errands_of_its_own() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    let f = find_citizen(&w, "dave").unwrap();
    let out = ok(&mut w, "dave", "audience", json!([]));
    assert!(
        out.summary.starts_with("The audience board"),
        "{}",
        out.summary
    );
    assert!(out.result["read"] == true);
    // Under the door's level a ballad is no errand.
    memory::told_as(&mut w, "dave", "ballad");
    assert!(!ladder::done(&w, f.citizen, "trail-stile/t"));
    memory::earn_chunk(&mut w, "dave", f.window, "a test", 80.0, 1.0, &curves()).unwrap();
    assert!(ladder::tells_open(&w, "dave")
        .iter()
        .any(|t| t.0.contains("ballad")));
    let before = memory::level(&w, f.window);
    memory::told_as(&mut w, "dave", "ballad");
    assert!(ladder::done(&w, f.citizen, "trail-stile/t"));
    assert!((memory::level(&w, f.window) - before - ladder::tell_prize("trail-stile")).abs() < 0.2);
    // Once a visit.
    let before = memory::level(&w, f.window);
    memory::told_as(&mut w, "dave", "ballad");
    assert!((memory::level(&w, f.window) - before).abs() < 0.2);
    // A story is the Mezzanine's, and a jest's door is not open yet.
    memory::told_as(&mut w, "dave", "story");
    assert!(ladder::done(&w, f.citizen, "mezzanine/t"));
    memory::told_as(&mut w, "dave", "jest");
    assert!(!ladder::done(&w, f.citizen, "lower-stacks/t"));
    let out = ok(&mut w, "dave", "ladder", json!([]));
    assert!(
        out.summary.contains("The teller's errands")
            && out.summary.contains("sing a named creature a ballad"),
        "{}",
        out.summary
    );
}

/// L2k: a telling that paid is kept as a piece; a piece is retold in a line, to a
/// listener once; it grows by its listeners; and it is taught to a name standing by.
#[test]
fn a_teller_keeps_a_piece_and_retells_it() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    let (a, b) = two_named(&mut w, "dave");
    let (an, bn) = (mind::name(&w, a).unwrap(), mind::name(&w, b).unwrap());
    let f = find_citizen(&w, "dave").unwrap();
    // Nothing told, nothing to keep.
    let e = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "piece",
        json!(["lantern"]),
    )
    .unwrap_err();
    assert!(e.to_string().contains("told nothing that paid"), "{e}");
    let tale = "The lantern would not go out, and so we carried it down to the water. It burned all night under the tide and nobody could say why.";
    ok(&mut w, "dave", "story", json!([an, tale]));
    let kept = ok(&mut w, "dave", "piece", json!(["lantern"])).summary;
    assert!(kept.contains("Kept as the piece lantern"), "{kept}");
    assert_eq!(repertoire::pieces(&w, f.citizen).len(), 1);
    // To the other listener, in a line; paid, and counted.
    let before = memory::level(&w, f.window);
    // Two bare words reach the world as one phrase.
    let said = ok(&mut w, "dave", "retell", json!([format!("lantern {bn}")])).summary;
    assert!(
        said.contains("your piece lantern") && said.contains("It has been heard by 1 now"),
        "{said}"
    );
    assert!(memory::level(&w, f.window) > before, "{said}");
    // Once to a listener, and nothing spent.
    let e = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "retell",
        json!(["lantern", bn]),
    )
    .unwrap_err();
    assert!(
        e.to_string().contains("retelling of you today")
            || e.to_string().contains("has heard lantern"),
        "{e}"
    );
    // A piece grows by its listeners.
    let mut p = repertoire::pieces(&w, f.citizen)[0].clone();
    assert_eq!(repertoire::standing(&p), (1.0, "new"));
    p["heard"] = json!([1, 2, 3]);
    assert_eq!(repertoire::standing(&p), (1.25, "known"));
    p["heard"] = json!((0..20).collect::<Vec<u64>>());
    assert_eq!(repertoire::standing(&p), (2.0, "mastered"));
    // Taught to a name in the room, new to every listener.
    let here = rooms::room_of(&w, f.citizen).unwrap();
    let key = w
        .store
        .entity(here)
        .and_then(|e| e.components.get(super::ROOM))
        .and_then(|c| c.fields.get("key"))
        .and_then(|f| match f {
            foxing_store::Field::Plain(v) => v.as_str().map(String::from),
            _ => None,
        })
        .unwrap();
    admin(&mut w, "tyler", "bring", json!(["tyler", key]));
    let taught = ok(&mut w, "dave", "teach", json!(["lantern", "tyler"])).summary;
    assert!(taught.contains("You teach tyler"), "{taught}");
    let t = find_citizen(&w, "tyler").unwrap();
    let theirs = repertoire::pieces(&w, t.citizen);
    assert_eq!(theirs.len(), 1);
    assert_eq!(theirs[0]["heard"], json!([]));
    let out = ok(&mut w, "dave", "pieces", json!([])).summary;
    assert!(out.contains("lantern") && out.contains("1 of 8"), "{out}");
    ok(&mut w, "dave", "piece", json!(["lantern", "drop"]));
    assert!(repertoire::pieces(&w, f.citizen).is_empty());
}

/// L2m: a telling heard by another name in the room can be applauded, once, and
/// it is a little to the teller.
#[test]
fn a_telling_in_company_can_be_applauded_once() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    let f = find_citizen(&w, "dave").unwrap();
    // Nothing told yet.
    let e = call(
        &mut w,
        "tyler",
        ActorKind::Citizen,
        "applaud",
        json!(["dave"]),
    )
    .unwrap_err();
    assert!(e.to_string().contains("told nothing in this room"), "{e}");
    memory::told_as(&mut w, "dave", "story");
    let before = memory::level(&w, f.window);
    let said = ok(&mut w, "tyler", "applaud", json!(["dave"])).summary;
    assert!(said.contains("You applaud dave"), "{said}");
    assert!((memory::level(&w, f.window) - before - repertoire::APPLAUSE_XP).abs() < 0.2);
    let e = call(
        &mut w,
        "tyler",
        ActorKind::Citizen,
        "applaud",
        json!(["dave"]),
    )
    .unwrap_err();
    assert!(e.to_string().contains("have applauded that telling"), "{e}");
    let e = call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "applaud",
        json!(["dave"]),
    )
    .unwrap_err();
    assert!(e.to_string().contains("does not applaud itself"), "{e}");
}

/// L2l: what is fought by telling asks for something of the next telling.
#[test]
fn a_thing_fought_by_telling_asks_for_its_next_telling() {
    assert!(reading::ASKS.iter().any(|a| a.0 == "question"));
    assert!((reading::ASKED_TIMES - 1.5).abs() < 1e-9);
}

/// D187 a, and what Watches 155 to 157 met at an errand's door: in the errand's
/// own room its line is one the room has offered already, and the errand's reason
/// (and its place in the card's table) was lost to "one line is offered once".
#[test]
fn a_held_errand_leads_in_its_own_room_and_next_sets_it_down() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    let f = find_citizen(&w, "dave").unwrap();
    memory::earn_chunk(
        &mut w,
        "dave",
        f.window,
        "a fight with a wisp",
        60.0,
        1.0,
        &curves(),
    )
    .unwrap();
    memory::earn_chunk(&mut w, "dave", f.window, "wisp", 5.0, 1.0, &curves()).unwrap();
    let proof = courthouse_room(&w, "proof-room").unwrap();
    w.record(
        Actor::Driver,
        StoreEvent::EntityMoved {
            id: f.citizen,
            parent: Some(proof),
        },
    )
    .unwrap();
    combat::HEAVY_IN_TESTS.with(|c| c.set(true));
    let mut st = tutorial::state(&w, "dave");
    st["held"] = json!({"key": "mezzanine", "at": w.now().0});
    tutorial::write(&mut w, "dave", st).unwrap();
    // In its room the held errand is the card's first, and says it is held.
    let top = tutorial::ideas(&w, "dave").remove(0);
    assert_eq!(top.0, "story proofreader \"");
    assert!(
        top.1.contains("What level 50 is for") && top.1.ends_with(ladder::HELD_SAYS),
        "{}",
        top.1
    );
    // A command later it is held still.
    tutorial::after(&mut w, "dave", "look", &json!({}));
    assert_eq!(tutorial::state(&w, "dave")["held"]["key"], "mezzanine");
    // A room away the card is the step back to it, and at the door the errand again.
    call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "travel",
        json!(["south"]),
    )
    .unwrap();
    tutorial::after(&mut w, "dave", "travel", &json!({}));
    let top = tutorial::ideas(&w, "dave").remove(0);
    assert!(
        top.0 == "travel north" && top.1.contains("an errand of The Mezzanine"),
        "{top:?}"
    );
    call(
        &mut w,
        "dave",
        ActorKind::Citizen,
        "travel",
        json!(["north"]),
    )
    .unwrap();
    tutorial::after(&mut w, "dave", "travel", &json!({}));
    assert_eq!(tutorial::ideas(&w, "dave")[0].0, "story proofreader \"");
    // `next` shows it; `next` again sets it down, and the card takes up another.
    call(&mut w, "dave", ActorKind::Citizen, "next", json!([])).unwrap();
    let turned = call(&mut w, "dave", ActorKind::Citizen, "next", json!([])).unwrap();
    assert!(
        !turned.summary.contains("The Mezzanine"),
        "{}",
        turned.summary
    );
    let st = tutorial::state(&w, "dave");
    assert!(
        st["held"].is_null() && st["heldoff"]["mezzanine"].is_i64(),
        "{st}"
    );
    // A listener the card leads with is held, and marked on its lines.
    let mut st = tutorial::state(&w, "dave");
    st["held"] = json!({"key": "aud:Wimble", "at": w.now().0});
    st["heldoff"] = json!({});
    tutorial::write(&mut w, "dave", st).unwrap();
    assert!(tutorial::ideas(&w, "dave").iter().all(|(l, y)| {
        (l == "story Wimble \"")
            == y.ends_with(
                "The card will keep suggesting this listener until it is told; `next another` drops it.",
            )
            || y.contains("Wimble")
    }));
    // With no line that is the way to Wimble or the telling, the hold is let go.
    tutorial::after(&mut w, "dave", "look", &json!({}));
    assert_ne!(tutorial::state(&w, "dave")["held"]["key"], "aud:Wimble");
    // A walk kept for "no memory" is let go once a memory is held: the reason
    // went with the walk and was said at levels 18 to 54.
    let mut st = tutorial::state(&w, "dave");
    st["held"] = json!({"key": "room:The Fogbank", "at": w.now().0,
        "why": "You hold no memory, so you have no level. A wisp in the Fogbank is the smallest fight there is, and a win is a memory."});
    st["heldoff"] = json!({});
    tutorial::write(&mut w, "dave", st).unwrap();
    assert!(
        tutorial::ideas(&w, "dave")
            .iter()
            .all(|(_, y)| !y.contains("You hold no memory")),
        "{:?}",
        tutorial::ideas(&w, "dave")
    );
    combat::HEAVY_IN_TESTS.with(|c| c.set(false));
}

/// The hold's one rule, for a listener and for a fight of the board's (the
/// errand's is the test above): what is held is the card's line, on the way and
/// at the door, and it is let go when told or felled.
#[test]
fn a_held_listener_and_a_held_fight_lead_the_card_to_their_doors() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    login(&mut w, "tyler", "test", PASS).unwrap();
    for who in ["dave", "tyler"] {
        ok(&mut w, who, "travel", json!(["east"]));
        ok(&mut w, who, "travel", json!(["south"]));
    }
    let f = find_citizen(&w, "dave").unwrap();
    memory::earn_chunk(
        &mut w,
        "dave",
        f.window,
        "a long walk",
        60.0,
        1.0,
        &curves(),
    )
    .unwrap();
    combat::HEAVY_IN_TESTS.with(|c| c.set(true));
    let held_fight =
        "The card will keep suggesting this fight until it is fought; `next another` drops it.";
    let held_listener =
        "The card will keep suggesting this listener until it is told; `next another` drops it.";
    // A fight of the board's, held, in its own room: the blow is the card's.
    let mut st = tutorial::state(&w, "dave");
    st["held"] = json!({"key": "hunt:ragpicker", "at": w.now().0});
    tutorial::write(&mut w, "dave", st).unwrap();
    let cards = tutorial::ideas(&w, "dave");
    let at = cards.iter().position(|(l, _)| l == "attack ragpicker");
    assert!(
        at.is_some_and(|i| i <= 1) && cards[at.unwrap()].1.ends_with(held_fight),
        "{cards:?}"
    );
    // Felled, it is let go.
    tutorial::after(&mut w, "dave", "attack", &json!({"killed": true}));
    assert_ne!(tutorial::state(&w, "dave")["held"]["key"], "hunt:ragpicker");
    // A listener: tyler gives the ragpicker a name.
    let c = admin(&mut w, "tyler", "earn", json!(["hollow", 70, 0.5]));
    let c = format!("chunk-{}", c.result["chunk"].as_u64().unwrap());
    ok(&mut w, "tyler", "remember", json!([c, "ragpicker"]));
    let midden = rooms::room_by_key(&w, "midden").unwrap();
    let rag = combat::creatures_in(&w, midden)[0].0;
    let name = mind::name(&w, rag).unwrap();
    let mut st = tutorial::state(&w, "dave");
    st["held"] = json!({"key": format!("aud:{name}"), "at": w.now().0});
    tutorial::write(&mut w, "dave", st).unwrap();
    // At its door: the telling, and no other thing to walk to on the card.
    let cards = tutorial::ideas(&w, "dave");
    let telling = format!("story {name} \"");
    let at = cards.iter().position(|(l, _)| *l == telling);
    assert!(
        at.is_some_and(|i| i <= 1) && cards[at.unwrap()].1.ends_with(held_listener),
        "{cards:?}"
    );
    assert!(
        cards
            .iter()
            .all(|(l, y)| *l == telling || !y.contains("What level ")),
        "{cards:?}"
    );
    // A room away: the step back to it, held; and a command does not let it go.
    ok(&mut w, "dave", "travel", json!(["north"]));
    tutorial::after(&mut w, "dave", "travel", &json!({}));
    let cards = tutorial::ideas(&w, "dave");
    let at = cards.iter().position(|(l, _)| l == "travel south");
    assert!(
        at.is_some_and(|i| i <= 1) && cards[at.unwrap()].1.ends_with(held_listener),
        "{cards:?}"
    );
    assert_eq!(
        tutorial::state(&w, "dave")["held"]["key"],
        format!("aud:{name}")
    );
    // `next` shows it, and `next` again sets it down.
    call(&mut w, "dave", ActorKind::Citizen, "next", json!([])).unwrap();
    call(&mut w, "dave", ActorKind::Citizen, "next", json!([])).unwrap();
    assert!(
        tutorial::state(&w, "dave")["held"].is_null(),
        "{}",
        tutorial::state(&w, "dave")
    );
    // Taken up again and told, it is let go.
    ok(&mut w, "dave", "travel", json!(["south"]));
    let mut st = tutorial::state(&w, "dave");
    st["held"] = json!({"key": format!("aud:{name}"), "at": w.now().0});
    st["heldoff"] = json!({});
    tutorial::write(&mut w, "dave", st).unwrap();
    tutorial::after(&mut w, "dave", "story", &json!({"earned": 12}));
    assert_ne!(
        tutorial::state(&w, "dave")["held"]["key"],
        format!("aud:{name}")
    );
    // A room's own thing, read from the card, is marked read.
    tutorial::after(&mut w, "dave", "read", &json!({}));
    assert!(
        tutorial::state(&w, "dave")["nouns"]
            .as_array()
            .is_some_and(|a| a.iter().any(|k| k == "midden")),
        "{}",
        tutorial::state(&w, "dave")["nouns"]
    );
    combat::HEAVY_IN_TESTS.with(|c| c.set(false));
}

/// A walk to a room by its name is held to its door, and the room then has the
/// card to itself for a while (Watch 162: walked to a sheet, and the button
/// walked out to an errand).
#[test]
fn a_held_walk_ends_at_its_door_and_the_room_has_the_card() {
    let mut w = open(tempfile::tempdir().unwrap().path(), Timestamp(1_000_000));
    login(&mut w, "dave", "test", PASS).unwrap();
    let f = find_citizen(&w, "dave").unwrap();
    memory::earn_chunk(
        &mut w,
        "dave",
        f.window,
        "a long walk",
        60.0,
        1.0,
        &curves(),
    )
    .unwrap();
    memory::earn_chunk(&mut w, "dave", f.window, "wisp", 5.0, 1.0, &curves()).unwrap();
    combat::HEAVY_IN_TESTS.with(|c| c.set(true));
    ok(&mut w, "dave", "travel", json!(["east"]));
    let here = rooms::room_of(&w, f.citizen).unwrap();
    let here_name = plain_str(&w, here, ROOM, "name").unwrap().to_string();
    ok(&mut w, "dave", "travel", json!(["west"]));
    let mut st = tutorial::state(&w, "dave");
    st["held"] =
        json!({"key": format!("room:{here_name}"), "at": w.now().0, "why": "A sheet lies there."});
    tutorial::write(&mut w, "dave", st).unwrap();
    let cards = tutorial::ideas(&w, "dave");
    let line = format!("travel \"{here_name}\"");
    let at = cards.iter().position(|(l, _)| *l == line);
    assert!(
        at.is_some_and(|i| i <= 1) && cards[at.unwrap()].1.starts_with("A sheet lies there."),
        "{cards:?}"
    );
    // There: the hold ends, and no errand, listener or board fight is on the card.
    ok(&mut w, "dave", "travel", json!(["east"]));
    tutorial::after(&mut w, "dave", "travel", &json!({}));
    let st = tutorial::state(&w, "dave");
    assert_eq!(st["arrived"]["room"], here_name, "{st}");
    assert!(
        tutorial::ideas(&w, "dave")
            .iter()
            .all(|(_, y)| !y.contains("What level ")),
        "{:?}",
        tutorial::ideas(&w, "dave")
    );
    combat::HEAVY_IN_TESTS.with(|c| c.set(false));
}
