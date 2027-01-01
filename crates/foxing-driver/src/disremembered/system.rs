//! World-level commands: the freeze, the log, the clocks.

use super::NARRATIVE;
use super::{account_scope, internal};
use crate::world::World;
use foxing_log::Actor;
use foxing_registry::{ActorKind, Args, CommandError, CommandSpec, Outcome, ParamType};
use foxing_store::{ClockId, StoreEvent, WORLD_CLOCK};
use serde_json::json;

/// One event as a line a reader can follow: who said what, who came and went, what was
/// kept and taken; the rest by kind.
/// A moment as a clock says it, UTC: "18:30".
pub(crate) fn clock(at: i64) -> String {
    let secs = at.div_euclid(1000);
    format!(
        "{:02}:{:02}",
        secs.rem_euclid(86_400) / 3600,
        secs.rem_euclid(3600) / 60
    )
}

/// A moment as a ledger keeps it, UTC, with its day: "11-17 18:30". For lines that
/// are read on later days (R213: a plaque line stamped 09:51 was read at 09:09 the
/// next morning, and the hour alone looked like the wrong clock).
pub(crate) fn stamp(at: i64) -> String {
    // Days since the epoch to a civil month and day (Howard Hinnant's algorithm).
    let z = at.div_euclid(86_400_000) + 719_468;
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{month:02}-{day:02} {}", clock(at))
}

pub(crate) fn line_for(e: &foxing_log::Event) -> String {
    let p = &e.payload;
    let s = |k: &str| p[k].as_str().unwrap_or("?").to_string();
    match e.kind.as_str() {
        "disremembered.say" => match p["to"].as_str() {
            Some(to) => format!("{} says to {to}, \"{}\"", s("from"), s("text")),
            None => format!("{} says, \"{}\"", s("from"), s("text")),
        },
        // Only the sender, the one it is for, and the operator can see a tell at all,
        // so the words are shown: the log is how a citizen re-reads what was left.
        "disremembered.tell" => {
            format!("{} left word for {}: \"{}\"", s("from"), s("to"), s("text"))
        }
        FEEDBACK => format!("{} would change: \"{}\"", s("from"), s("text")),
        "disremembered.died" => match p["lost"].as_array().map(|l| l.len()).unwrap_or(0) {
            0 => format!(
                "{} went down and woke at the Threshold with everything",
                s("citizen")
            ),
            n => format!(
                "{} went down and lost {n} chunk{} to it",
                s("citizen"),
                if n == 1 { "" } else { "s" }
            ),
        },
        "disremembered.antic" => {
            format!("a {} was about its own business ({})", s("kind"), s("what"))
        }
        "disremembered.room_stood" => {
            format!("{}, {}'s room, is {}", s("name"), s("owner"), s("said"))
        }
        "disremembered.room_visited" => format!(
            "{} visited {}, {}'s room",
            s("visitor"),
            s("name"),
            s("owner")
        ),
        "disremembered.ask_left" => match p["to"].as_str() {
            Some(to) => format!("{} left a word with {} for {}", s("by"), s("name"), to),
            None => format!(
                "{} left a want with {}: a story about \u{201c}{}\u{201d}",
                s("by"),
                s("name"),
                s("line")
            ),
        },
        "disremembered.ask_done" => format!(
            "{} did the want {} left with {}",
            s("from"),
            s("by"),
            s("name")
        ),
        "disremembered.ask_lapsed" => {
            format!("{}'s want with {} lapsed: {}", s("by"), s("name"), s("why"))
        }
        "disremembered.errand_turned" => format!("{}'s want turned: {}", s("name"), s("why")),
        "disremembered.errand_done" => match p["to"].as_str() {
            Some(t) => format!("{} carried {}'s word to {t}", s("from"), s("name")),
            None => format!("{} told {} the story it wanted", s("from"), s("name")),
        },
        "disremembered.born" => format!(
            "a {} was born in {}, of {} and {}, carried by {}{}",
            s("kind"),
            s("room_name"),
            p["parents"][0].as_str().unwrap_or("?"),
            p["parents"][1].as_str().unwrap_or("?"),
            s("carrier"),
            p["mutation"]
                .as_str()
                .map(|m| format!(": {m}"))
                .unwrap_or_default()
        ),
        "disremembered.faded" => match p["owner"].as_str() {
            Some(o) => format!("{o} forgot the memory of {}", s("source")),
            None => format!("a creature forgot the memory of {}", s("source")),
        },
        "disremembered.story" => format!(
            "{} told {} the {} a story of {} words",
            s("from"),
            s("name"),
            s("kind"),
            p["words"].as_u64().unwrap_or(0)
        ),
        "citizen.arrived" => format!("{} arrived via {}", s("actor"), s("origin")),
        "disremembered.departed" => format!("{} went quiet", s("actor")),
        "disremembered.forgotten" => format!("the world forgot {}; the name is free", s("name")),
        "disremembered.remembered" => match p["creature"].as_u64() {
            Some(_) => format!(
                "{} gave the memory of {} to {}",
                s("by"),
                s("with"),
                match p["name"].as_str() {
                    Some(n) => format!("{n} the {}", s("kind")),
                    None => format!("the {}", s("kind")),
                }
            ),
            None => format!(
                "{} kept {} with the memory of {}",
                s("by"),
                s("name"),
                s("with")
            ),
        },
        "disremembered.tier" => match p["name"].as_str() {
            Some(n) => format!("the {} is {n} now", s("kind")),
            None => format!("the {} has forgotten its name", s("kind")),
        },
        "disremembered.taken" => format!(
            "{} took the memory of {} from {}",
            s("by"),
            s("with"),
            p["name"].as_str().unwrap_or(&s("kind"))
        ),
        "disremembered.wandered" => format!("a {} wandered in", s("kind")),
        "disremembered.walked_out" => format!(
            "{} the {} walked out of {}, forgotten, to the Mudroom",
            s("name"),
            s("kind"),
            s("from_name")
        ),
        "disremembered.confided" => format!(
            "{} the {} told {} a story, {} named left",
            s("teller_name"),
            s("kind"),
            match p["listener_name"].as_str() {
                Some(n) => format!("{n} the {}", s("listener_kind")),
                None => format!("the {}", s("listener_kind")),
            },
            p["named"].as_u64().unwrap_or(0)
        ),
        "disremembered.razed" => format!("the operator razed {}", s("name")),
        "disremembered.dug" => format!("{} dug {}", s("by"), s("name")),
        "disremembered.clocktower" => s("said").to_string(),
        "disremembered.statute" | "disremembered.conclave_sat" => s("said").to_string(),
        "disremembered.trick" => match p["trick"].as_str() {
            Some("venom") => format!("a {} bit {}; the venom works", s("kind"), s("citizen")),
            Some("ushered") => format!(
                "an usher showed {} out, to {}",
                s("citizen"),
                s("room_name")
            ),
            Some("forget") => format!(
                "a {} turned a ray of forgetfulness on {}: the memory of {} is thinner",
                s("kind"),
                s("citizen"),
                s("source")
            ),
            Some("entered") => format!(
                "an engrosser entered {}'s memory of {} into the minutes",
                s("citizen"),
                s("source")
            ),
            Some("below") => format!("the tipstaff showed {} below the bar", s("citizen")),
            _ => format!("a {} did something to {}", s("kind"), s("citizen")),
        },
        "disremembered.slip" => format!(
            "{} answered the reference slip of {}",
            s("by"),
            s("district")
        ),
        "disremembered.arm_cut" => format!(
            "{} took an arm off the starfish; {} left",
            s("by"),
            p["arms"].as_u64().unwrap_or(0)
        ),
        "disremembered.left" => format!("a {} left {} behind", s("kind"), s("name")),
        "disremembered.took" => format!("{} took {}", s("by"), s("name")),
        "disremembered.dropped" => format!("{} set down {}", s("by"), s("name")),
        "disremembered.made" => format!(
            "{} made {} of {}",
            s("by"),
            s("name"),
            p["of"]
                .as_array()
                .map(|a| a
                    .iter()
                    .filter_map(serde_json::Value::as_str)
                    .collect::<Vec<_>>()
                    .join(" and "))
                .unwrap_or_default()
        ),
        "gate.message" => {
            // As prose, not as the statements themselves: a newcomer read other
            // players' DO lines in the record as commands addressed to them.
            let text = s("text");
            let from = s("from");
            let did: Vec<String> = text
                .lines()
                .filter_map(|l| {
                    let l = l.trim();
                    if let Some(rest) = l.strip_prefix("[DO]") {
                        let rest = rest.trim().trim_end_matches('.');
                        let rest = rest
                            .split_once(" MUST ")
                            .or_else(|| rest.split_once(" MAY "))
                            .or_else(|| rest.split_once(" SHOULD "))
                            .map(|(_, verb)| verb)
                            .unwrap_or(rest);
                        // What was said is its own line in the record; here, that it was.
                        let rest = match rest.find('"') {
                            Some(i) => format!("{}\u{2026}", rest[..i].trim_end()),
                            None => rest.to_string(),
                        };
                        Some(rest)
                    } else {
                        l.strip_prefix("[ASK]")
                            .map(|q| format!("asked {}", q.trim()))
                    }
                })
                .collect();
            let door = crate::world::World::door_label(&s("via")).unwrap_or("through the gate");
            let shown = did.iter().take(3).cloned().collect::<Vec<_>>().join("; ");
            let more = did.len().saturating_sub(3);
            if did.is_empty() {
                format!("{from}, {door}, sent a message")
            } else if more > 0 {
                format!("{from}, {door}: {shown}; and {more} more")
            } else {
                format!("{from}, {door}: {shown}")
            }
        }
        "gate.reply" => format!("the world replied to {}", s("to")),
        // What the world said to one citizen: shown to them as words, not as
        // `disremembered.narrative {"kind":"driver"}` (a visitor's `log 12 events`
        // had four of those among the prose).
        "disremembered.narrative" => match p["text"].as_str() {
            Some(t) => format!("the world said to {}: {t}", s("to")),
            None => format!("the world said something to {}", s("to")),
        },
        k => format!(
            "{k} {}",
            serde_json::to_string(&e.actor).unwrap_or_default()
        ),
    }
}

/// What a visitor would change, said in-world: `{from, text}`. Public, read by the
/// operator; what ships from it is a dated line in feedback.txt.
pub const FEEDBACK: &str = "disremembered.feedback";
const MAX_FEEDBACK_CHARS: usize = 1200;

/// Move a citizen to a room by the operator's hand: any fight ends, they arrive as if
/// they had walked in, the room they are in forgets the way they came.
fn move_citizen(
    w: &mut World,
    name: &str,
    citizen: foxing_store::EntityId,
    room: foxing_store::EntityId,
) -> Result<(), CommandError> {
    super::combat::leave_fight(w, name, citizen).map_err(internal)?;
    w.record(
        Actor::Driver,
        StoreEvent::EntityMoved {
            id: citizen,
            parent: Some(room),
        },
    )
    .map_err(internal)?;
    super::combat::on_arrival(w, name, citizen, room).map_err(internal)?;
    super::trail::on_arrival(w, name, citizen, room, None).map_err(internal)?;
    super::building::visited(w, room).map_err(internal)?;
    let rname = super::plain_str(w, room, super::ROOM, "name")
        .unwrap_or("?")
        .to_string();
    super::combat::narrate(
        w,
        name,
        format!("The world has moved you. You are in {rname}."),
    );
    Ok(())
}

/// The world's own words that are not verbs, each in a line or two and where to
/// read more: `help vividity`, `help meaning`, `help peat`. A verb of the same
/// spelling is the verb's help, as before.
/// (Watches 103 and 104, every seat: "help says the echo pays 30, and it paid 8".)
/// The two-name figures as the reader stands, said under the help that quotes them.
fn pairs_to_you(world: &World, actor: &str) -> String {
    let q = |face: f64| super::memory::sized(world, actor, face, true);
    format!(
        " To you as you stand now, each is about: the bell {:.0}, the echo {:.0}, the gate {:.0}; a flyting won of another name {:.0}, and one lost {:.0}; a line in another's book {:.0}. (A higher level is paid less for the same deed: `help level`.)",
        q(25.0), q(30.0), q(40.0), q(super::bard::FLYTING_XP), q(super::bard::SHOW_XP), q(4.0)
    )
}

fn glossary(world: &World, actor: &str, word: &str) -> Option<String> {
    let w = word.trim().trim_matches('"').to_lowercase();
    let w = w.trim_start_matches("the ").trim();
    let said = match w {
        "vividity" | "vivid" => "Vividity, 0 to 1, is how hard-won a memory was: a fight nearly lost is vivid, a safe kill faint, a story a creature wanted in between. The vivid ones fade slower, about six times slower at 1 than at 0. `chunks` shows each memory's, and the two rates as they stand this hour.",
        // (Watch 190, a first-timer at a keyboard and a reader of English as a
        // second language: "sized", "yours", "whole", guessed at for a whole visit;
        // "`help sized` says it is no word".)
        "sized" | "size" | "sizing" | "yours" | "whole" => "Two things are called sized. What you earn is sized to your level: multiplied by 6 / (6 + your level), so the higher you stand the smaller a new memory comes (`help level`); \"whole\" or \"not sized\" means paid at its full figure, as an errand is. A fight is sized up as you stand now: how many of your blows fell it, against how many of its blows fell you. \"Yours\" means you should win it as you stand; \"close\" means an even fight; \"not yours as you stand\" means it should win: mend first, or come back stronger. Of hit points, \"whole\" means full.",
        "level" => "Your level is your memories added up as they stand now, so it falls as they fade and when you spend one. Attack and hit points are reckoned from it, doors ask for one, and `chunks` and `waiting` say what it is and what it will be tomorrow. The higher you stand the smaller a new memory comes: every memory earned is sized by 6 / (6 + your level), so whole at level 0, half at 6, a ninth at 50, a twentieth near 120 and an eightieth near 500 (the climb to the last doors is meant to take an evening, not half an hour; every door has two errands that pay whole, `ladder`). A kill is never sized under 3 where the fight was your own size (a creature that, whole, stands three of your blows or more) and the creature holds that much: a small one pays all it holds and no more, and one caught asleep half. That holds past the kills an hour that pay in full. A thing told (a story, a ballad, a flyting, a plea) is sized by your level too, and then pays more for good the more you have ever told (at 5 told a quarter more, at 15 half again, at 40 double, at 100 two and a half times), and a figure the rule gives outright (a carried word, a slip, a riddle) is multiplied by the Clocktower's pay rate, as a story's pay is. A line that pays gives the size you kept, and the first sized one of a visit says so; a prize quoted before it is earned gives both figures. What is handed back or given (change, a sale, a gift) is not sized.",
        "memory" | "memories" | "chunk" | "xp" => "A memory (a chunk) is what the world pays in: for a fight, a story, an errand, a slip read, and smaller the higher you stand (`help level`). It has a size, a vividity and a word to call it by; it fades from the moment it is earned, at half speed for its first hour; and it can be spent (`remember`, `craft`, `dig`), given (`give`), put by (`shelve`) or lost in a fall. `chunks` lists yours.",
        "window" => "Your window is the memories you hold in mind: they are your level, and they fade. `chunks` lists them. The shelf (`palace`) is the other place a memory can be: slower to fade, and counting for nothing while it is there.",
        // (Watch 176: "help make: No verb make here"; the satchel's button says "make".)
        "make" | "making" => "To make a thing is `craft <recipe>` (the page's satchel calls it make): `recipes` lists what can be made and of what, and `help craft` has the rest.",
        "shelf" | "shelve" | "palace" => "The shelf (the palace) is where a memory is put by: `shelve <memory>` moves one there, where it fades about five times slower and counts for no level; `reminisce <memory>` takes it down, fading exactly as fast as it did when it went up, whatever has changed since. The best memory of a visit is put there for a kept name unasked when it goes quiet, and comes down at its first word back.",
        // (Watches 86 and 87: "Something has come of it: a wispgazer… It knows your name", "kindled" and "born of Gurney and Hesper" were explained nowhere.)
        "kindled" | "kindle" | "born" | "hybrid" => "A kindled creature was born of a carry: when one name carries a word between two named creatures and the answer home again, one time in two something comes of it, a creature with something of each parent, set down between their rooms. It has no room of its own, none comes back when it is felled, and it knows the name that carried the words: `look` says \"born of\" its two parents, and `where <its kind>` finds it.",
        "meter" | "double" | "plain" | "brackets" => "The meter is the words in brackets after a creature's want (square in `wants` and `waiting`, round in a room's text): what the story it wants would be paid to you if you told it now. \"From you: double\" once an hour for each creature; \"plain, once\" inside that hour; \"nothing until\" a time after that; \"from anyone: nothing\" when a crowd has filled it (six stories an hour from each teller, counted apart).",
        "meaning" | "prize" | "second" => "A meaning is a thing a named creature keeps under its want and will not say (under its hidden word, once that has been found: `help word`). It judges one story an hour from a name against it (your first to it is judged free, and the next after it too) and answers \"not close\", \"close\", or with a second prize on top of the story's pay. `tell <Name> \"what is your word?\"` asks its hint; `wants` marks the creatures that keep one.",
        "hour" => "A creature's hour with you starts when it takes a story of yours for the one it wanted (or at any story, of a creature that wants none): once more at plain pay inside the hour, and double again when the hour turns. A story it reads as close or not close is kept at a story's pay and does not start the hour: its want stays at double for you, and you may try again at once, up to the six stories it hears in an hour from you (each teller is counted apart). One case reads \"double, again\" inside minutes: a creature that keeps a meaning weighs your first story free against it, and if that falls short its hour with you starts with the next. The brackets in `wants` say which stands for each creature now, and they are what is paid. (The world's own day is seven hours long: `time`.)",
        "fade" | "fading" | "decay" | "halves" | "halving" | "half-life" | "forgetting" => "Everything earned here fades: a memory halves in half an hour at its faintest and about three hours at its most vivid (half speed for its first hour), a dug room and a made thing fade too unless remembered, and a name unspoken for thirty days is forgotten. `chunks` has a memory's rate, `mine` a room's, `waiting` what tomorrow looks like.",
        // (Watch 70, three testers: "help night answers the keep, not dusk".)
        "night" | "dark" | "dusk" | "dawn" => "Two things are called night. The world's own: its day is seven hours, five of light and two of dark (`time` says where it stands, and the Clocktower says dusk and dawn as they come). Hollows, revenants and footpads hunt in the dark and sleep by day, when they strike only if struck and are worth half; in the dark, out of doors (the Threshold, the Fogbank, the Shallows, the Watch-fire, the Orchard and its Wall, the Midden, Lantern Row, the Lamplighter's Lane, and every room of the Wistful Trail from the Stile on) and without a light, two blows in three land, where three in four do by a light carried (`help light`; `recipes candle` is the cheapest). Nothing that hunts strikes a name first in its first hour, while it is under level [[leave.ends_at_level]]. By day it is the Sighing Meadow's sighs (north of the Stile) and the Cistern Stair's dust devils (down from Lantern Row) that hunt, and they go quiet at dusk; some hunters keep no hours (the Stopped Clocktower's hourhand is one), and `look <direction>` at a door says what hunts beyond it. And the night's keep (`help keep` is the verb; `help kept`): the best memory of a visit, put by for a kept name when it goes quiet.",
        "nightkeep" | "kept" => "The keep: when a kept name goes quiet, the best memory it earned that visit is put by on the shelf unasked, where it fades slowly, and comes down at its first word back (\"You kept this: …\"). A kept name is one that sent `keep`; a passing name is forgotten an hour after it goes quiet. `waiting` says what will be kept tonight.",
        "passing" => "A passing name is one that has not sent `keep`: the world forgets it an hour after it goes quiet, with all it held. `keep` makes it yours until thirty days of silence.",
        // (R285, the fortieth Watch: "revenge … is nowhere said". It is the debt.)
        "debt" | "owed" | "revenge" | "avenge" => "A debt is what a creature took from you when it felled you: it holds that memory, fading as any does, and gives it back when it is felled in turn. `deeds` says who holds what of yours and where; a named holder too deep for your level comes up a room to meet you, once a day.",
        "company" | "twofold" | "awake" | "names" | "players" | "others" => "Other names (every figure here is before your level sizes it: `help level`). `company` (a read) says who else has acted in the last ten minutes and where each stands; `tell <Name> \"<words>\"` reaches one wherever it is, and `where <Name>` is the way. What two can do: a story a creature pays for, told while another name stands by, pays the listener half of it and the teller half over, once an hour a pair; `flyting <Name> \"<a line>\"` challenges any name awake, there or not, and an answered one pays the better line 12 and the other 4; a line written in a book another keeps pays the writer 4 and the keeper 3, once a day a book; an ordinary creature two names struck pays each the share of it their own blows took since it was last whole (the one who fells it never under a quarter, a helper gets nothing for under a tenth), plus a fifth more for fighting together; a want left with a creature you keep is another name's to do (`help entrust`); the bell, the gate and the echo take two (`help bell`). And the twofold: with two names or more awake, one hollow, revenant, drowned, footpad or lamprey may come in twice the size and holding three times as much, and every name awake is told where. A blow that would fell it leaves it at 1 unless another name's blow landed inside the last five minutes; felled, what it held is shared evenly among those who struck it, and is paid whole whatever the hour's count. One stands in the world at a time.",
        "two" | "pair" | "pairs" | "together" | "bell" | "rope" | "gate" | "echo" | "paddock" => "Three things take two names, and pay them both (a name once a day for each: a second go the same day pays the other name and not you, and the key, the rope and the well each say so before you act; the figures here are before your level sizes them, `help level`). The bell hangs where the Clocktower's hourhand hunts: once it has turned on you it strikes with every line you send, a `tell` as much as a blow, so send word for a second ringer before you take the rope. They are: the bell in the Stopped Clocktower (`take rope`, a second name within [[pairs.hold_minutes|words]] minutes, while the first stands there), the gate in the Hollow Way (`take key` at the Picnic That Waited and at the Lookout, one name at each, within [[pairs.hold_minutes|words]] minutes), and the echo down the Wishing Well (`story echo \"…\"`: one name begins a story, another ends it within the hour). A name alone can begin any of them and loses nothing. What each pays each name, once a day: the bell a memory worth [[pairs.bell_pays]], the echo [[pairs.echo_pays]], the gate [[pairs.gate_pays]]. All three are behind doors that say a level and stop nobody for good: the Clocktower's is for 200, the Stile on the way to the well and the Picnic for 75, the Hollow Way beyond it for 125, and `travel <door> anyway` goes in. `deeds` has the pairs.",
        // R264 ("nothing tells a keeper what a title changes, and `read wall`
        // (Householder) and `repute` (no title yet) are two ladders unexplained").
        "title" | "titles" | "repute" | "standing" | "renown" | "ladder" | "ladders" => "There are three ladders, each with four rungs, and a name may stand on all of them. A keeper's, by how its rooms stand (`mine`, and the Mudroom's wall): Householder, Keeper, Steward, Castellan; from Keeper up its rooms hold longer (a quarter, a half, twice). A teller's, by what its jests, ballads and flytings have won (`repute`): Prattler, Player, Wit, Laureate; a creature that knows the teller pays it a tenth to a half more. A reader's, by slips and folios answered (`lore`): Browser, Reader, Scholar, Antiquary; slips and folios pay it up to half again. A title shows beside the name where others see it. They are counted separately, so a Householder may have no repute at all.",
        // R279 (the thirty-third Watch: "words nobody defines in the first ten
        // minutes: vividity, answers to, holding, bare, pays double"). Vividity and
        // the doubling had theirs; these three had none.
        // (Watch 72: `help shaken`, `help fall`, `help fight` and `help Householder`
        // were each refused at the moment the word was met.)
        "shaken" | "fall" | "falls" | "fell" | "fallen" => "A fall is going down in a fight. You wake at a door; a share of your memories that grows with your level (nothing at a low one) goes to what felled you, which holds it as a debt (`help debt`); and for some minutes you are shaken: about one of your strikes in four lands at first, and your usual again when it has passed. The fall's own line gives both times, and they are longer with each fall inside twelve hours. A creature just felled is shaken too (\"not itself yet\") and is not fought for under a minute. `deeds` lists your falls.",
        "cell" | "cells" | "grid" | "reach" | "cover" | "sweep" | "position" => "A room is a grid, seven cells by four: A to G from the west wall, 1 to 4 from the north (B2 is the second column, the second row). You arrive on the cell of the door you came by; `step` alone says where everything stands. `attack` walks you up to what you begin a fight with and says where it stood you; once in a fight you strike only what is beside you (a strike at a creature that stands OPEN carries you to it), and `step closer` closes a cell (a creature that cannot reach you closes one itself with each blow). `step B2` (or `step north`, `step away`, `step closer`, `step door`) moves you one cell: it costs no message, and in a fight the creature answers it as it answers a blow (with a blow if you are still in its reach, by closing a cell if you are not); `step hold` stays where you are for a turn, which is how a name in the cover waits for a kind that strikes from afar to come beside it. A blow lands only within the creature's REACH: most kinds reach the cells beside them, so one step away and the blow is spent on air and the creature closes a cell; a few reach two cells (anemone, lamprey, drowned, hourhand, gardener, starfish, revenant), and from beside one of those a single step does not clear it: three cells off does; a few strike from anywhere (censor, redactor, longsight, engrosser, cataloguer, assayer, warden), and against those no step helps: only COVER, one cell of each room (`step` says which), halves the blow. A SWEEP takes the whole row or column you stood in when it was shown: step out of that row or column. `retreat` leaves the room from any cell, by a door chosen at random, not by you, for one parting blow where the creature can reach you (`step` alone says who reaches whom).",
        "fight" | "fights" | "combat" | "blow" | "blows" => "(`help cells` says where you stand in a room, what a creature's reach is, and what a step is for.) A fight is begun with `attack <a kind>` (a creature with a name is struck only by its name). A fight is by turns: each `attack` is one exchange (you strike, it strikes back), a `step` is answered by a blow or by its closing a cell, and it strikes at no other time: a read is free, and nothing lands while you think. `look` sizes a fight up before it is begun (how many of your blows it falls in, how many of its you could stand); `retreat` ends one at the cost of a parting blow. Win and you remember it: the closer the fight, the more vivid the memory. `help attack` has a worked line; `help fall` says what losing costs.",
        "householder" | "keeper" | "steward" | "castellan" | "prattler" | "player" | "wit" | "laureate" | "browser" | "reader" | "scholar" | "antiquary" => "It is a rung of one of the three ladders. A keeper's, by how its rooms stand: Householder, Keeper, Steward, Castellan. A teller's, by what its jests, ballads and flytings have won: Prattler, Player, Wit, Laureate. A reader's, by slips and folios answered: Browser, Reader, Scholar, Antiquary. `help title` says what each ladder changes.",
        // (Watch 73, the gate: `help anyway` and `help rung` were refused.)
        "anyway" | "door" | "doors" => "A door into somewhere harder says the level it is for and stops a name under it once: `travel <door> anyway` goes in, and the door does not ask again. A walk by a room's name stops where something that hunts has noticed you; said with `anyway` it walks on, and each hunter that noticed takes its one blow as you pass (the stop says how many, and what they come to). `attack anyway` and `retreat anyway` are the same word for a blow that a warning held back.",
        "rung" | "rungs" => "A rung is one step of something that climbs: of a title's ladder (`help title`), of what a named creature wants from you (a story, then its meaning, then its hidden word: `help meaning`), of Morphos's riddles, or of a dug room's standing (`help bare`).",
        // (Watch 74: `help shove` and `help item` were refused, each at the moment
        // the word had cost something.)
        // (Watch 79, four of four, sent by a brief of mine that used the wrong words:
        // "No verb `sing` here". The words a person reaches for, and the verbs.)
        "sing" | "song" | "songs" => "The verb is `ballad`: a deed of someone's, sung to a named creature (`help ballad`; `deeds` lists what there is to sing of). It is one of the teller's five forms, with `jest`, `eulogy`, `flyting` and `beseech`.",
        "mourn" | "mourning" | "lament" => "The verb is `eulogy`: a name or a creature that has fallen, mourned before a named creature (`help eulogy`). It is one of the teller's five forms, with `jest`, `ballad`, `flyting` and `beseech`.",
        // (Watch 184, a hunter: "its room is under the tide just now", and `help
        // tide`: "not one of the world's own words that help explains".)
        "tide" | "tides" | "flood" | "flooded" | "water" => "Some rooms under the Cistern go under water as the tide comes in and clear as it goes out. A door's line says \"under water now\" of the room behind it, and a room that is about to go under says so when you arrive. After half a minute in a flooded room the water hurts whoever stays, and a door out is the cure. An errand whose room is under the tide waits for it. The Tide Table at the Wrack Line says when each room clears.",
        "shove" | "shoves" | "shoved" | "trick" | "tricks" => "Some kinds have a trick that lands with a blow, and `look <the creature>` says which. A shove (a mudskipper's, a dust devil's, or a hollow's that has learned it) puts you through a door you could have walked, one blow in two, and the fight is over where you were; an usher's hit shows you to another room the same way. Other tricks stay in the fight: venom, a bite that will not close, a ray that halves a memory. A creature with no trick of its own may learn one from a name it fells, and the fall's line says so.",
        "item" | "items" | "thing" | "things" => "A thing you made or found is an item. `satchel` lists what you carry; a thing standing in a room is in the room's `look`, under what stands here. A verb takes a thing by its name (`read lamp`, `remember amber lamp`, `name \"Lampwick\" lamp`), or by its number, item-N, where two share a name: the making's own reply gives the number, and so does `read` of a thing that holds nothing yet.",
        // (Watch 76, an agent holding the manual to the world: `help fixture` and
        // `help folio` were refused, of two words the manual uses.)
        "fixture" | "fixtures" => "A fixture is a made thing that stands in a room and is not carried: a lamp, a visitor book, a plaque, a bell, a basin. It is made while standing in a room of your own (`recipes` marks which are fixtures), takes one memory of any worth, spent whole, and fades unless memories are remembered into it (`remember <memory> lamp`).",
        "folio" | "folios" | "lore" => "A folio is a book chained in a room, with a question about what it teaches: `study folio` reads it and its question, and `study folio \"<answer>\"` answers. What is learned that way is lore: `lore` lists what there is to know and what you know, and some recipes are written down only there.",
        "bare" | "tended" | "cherished" => "A room that was dug has a standing: Bare, Kept, Tended or Cherished. It rises with care (the room is described, something stands in it, a named creature lives in it, other names have stood in it in the last day, its fading has been slowed) and falls as the room fades: under half remembered it counts a step down, and under a tenth it is Bare. A visit remembers a room whole. `look` in a room of yours says what would raise it; `mine` lists yours.",
        "holding" | "holds" | "held" => "Holding is the memory a creature keeps, added up: what names have remembered into it (`remember <memory> <creature>`) and what it has taken from names it felled. A name is made of it: a creature that holds enough takes one, and a named one whose holding runs low is said to be failing. Felled, a creature that holds something gives up a memory out of that. Of a thing you made, \"holds\" is the same count: what has been remembered into it (`read` it).",
        "answers" | "answer" | "calling" => "A creature answers to the word that picks it out in a verb: its name if it has one (`tell Gedder \"…\"`), else its kind (`attack wisp`), or its kind with the word the room gives it (`attack pale wisp`). A room answers to its name or a part of it (`travel \"Wishing Well\"`), and a memory to its word (`shelve osier`).",
        // (Watch 77: `help light`, `help candle` and `help season` were refused, in
        // the first dark hour of the day.)
        "light" | "lights" | "lit" | "candle" | "candles" => "A light is a thing carried to see by: a tallow candle, a tin lamp, a lantern (`recipes candle` is the cheapest: a tallow end and rag thread, and no memory). Out of doors at night, by a light carried, three of your blows in four land where two in three would, and the first blow of a fight does not miss. Two lights do better, nine in ten: a lantern of the finer making, and a glowworm's in a kept room, which stays on you for ten minutes after you leave it. `look` says by night which you see by; `read` a light you carry says what else it does.",
        "season" | "seasons" | "lean" => "The year has seasons, and `almanac` says which it is now and what it changes: what can be gathered, and how many tellings a wanted story comes to. `help meter` works a story's pay out at today's figures.",
        "want" => "A want is what a named creature would like to hear: a story about a thing, or a word carried to another creature. `wants` lists them all with what each would pay you now.",
        // (Watch 174, a second-language reader: `help card`, `help errands`: "not one
        // of the world's own words", of the two words the page says most.)
        "card" | "cards" => "The card is the one line `next` gives: what is worth doing from where you stand, with its reason. On the play page it is the box marked NEXT, and its button does the line. `next another` (the page's \"something else\") shows a different one. The card keeps to a thing only when you take it up: send the card's own line (or press its button) for an errand, a listener or a fight some rooms off, and it leads you there, room by room, until the thing is done or `next another` drops it. An errand, a listener or a fight elsewhere that it shows and you do not take is shown once, and put to the back for twenty minutes when you do something else. Any other line it has led with through five of your commands, untaken, goes to the back the same way, and so does a read once you have sent it. The card is advice: nothing is spent by ignoring it.",
        // (Watch 175: `help slip`, "not one of the world's own words".)
        "slip" | "sheet" | "sheets" => "A slip is a reader's question pinned in a room, twelve new ones a day (`slips` lists them, `read slip` reads the one where you stand, `solve \"<answer>\"` answers it there). A right answer is a memory, once a day; a wrong one and the slip does not hear you for ten minutes. A sheet is a page of type in the Specimen Hall's archive with a word hidden in how it is set (`read sheet` there): finding the word is a memory too.",
        "errand" | "errands" => "An errand is a small task a door sets (`ladder` lists them): fell a kind in a room, tell a wanted story, carry a word. Each door is for a level, and its errands open to you when you hold that level. An errand pays once a day, whole and not sized to your level, and the ladder opens again at midnight UTC, with the slips. What a named creature asks for (`wants`: a story, a word carried) is called an errand too, and pays as `wants` says.",
        "word" | "words" => "Three things are called a word. Each memory has one to call it by (`chunks`: osier, velvet, peat), which means nothing but which memory. A named creature keeps a hidden word, and under it two hidden meanings, found one after another (`help meaning`): standing with it, `tell <Name> \"what is your word?\"` asks its hint. And a creature may give you a word to carry to another (`wants`), which pays by how far.",
        _ => "",
    };
    if !said.is_empty() {
        // (Watch 74, four of four: "double, of what?". Watch 76 then held the
        // first arithmetic written here against seven stories and it was right
        // for none: it gave the rule's three tenths a word where the hour and the
        // season had halved it, and "two tellings" where `wants` said three. The
        // figures are read from the world as it stands when the word is asked.)
        if matches!(
            w,
            "two"
                | "pair"
                | "pairs"
                | "together"
                | "bell"
                | "rope"
                | "gate"
                | "echo"
                | "paddock"
                | "company"
                | "twofold"
                | "awake"
                | "names"
                | "players"
                | "others"
        ) {
            return Some(format!("{said}{}", pairs_to_you(world, actor)));
        }
        // D206 a: the bare figure of a night, where it is asked for.
        if matches!(
            w,
            "fade" | "fading" | "decay" | "halves" | "halving" | "half-life" | "forgetting"
        ) {
            return Some(match super::tomorrow::figure_said(world, actor) {
                Some(fig) => format!("{said} {fig}"),
                None => said.to_string(),
            });
        }
        if matches!(w, "meter" | "double" | "plain" | "brackets") {
            let rate = super::economy::rate(world, "pay");
            let (_, times) = super::exchange::telling_now(world);
            let (lo, hi) = super::exchange::pay_range(world, Some(actor), true);
            let (plo, phi) = super::exchange::pay_range(world, Some(actor), false);
            let said = format!("{said} The figures in the brackets are what a story of twelve different words to sixty comes to as the world stands and at your level ({}; `help level`): \"double: {lo} to {hi} XP in all, by its words\", \"plain, once: {plo} to {phi} XP\".", super::memory::climb_said(world, actor));
            return Some(format!(
                "{said} What the words come to, as the world stands now: a telling pays about {:.2} of a point for each different word in it (three tenths by the rule, at the rate the Clocktower's hour and the season set: {rate:.2} now), twelve words at least and sixty at most, a fifth either way by chance and then rounded to a whole point (so a few words more or fewer often pay the same), a little more from a creature that knows a teller with repute (`repute` gives the figure: 1.1 times for the first rung), a tenth more with a lute in hand on a creature's first story of yours that day, and half for a story much like one it has heard this hour. \"Plain\" is that telling alone. The story a creature wants pays the telling at once and the rest when the creature has weighed it, within a minute: {} tellings in all today, as `wants` says at its head. So a wanted story of thirty different words is about {:.0} at once and {:.0} in all.",
                0.3 * rate,
                if (times - times.round()).abs() < 0.05 { format!("{times:.0}") } else { format!("{times:.1}") },
                30.0 * 0.3 * rate,
                30.0 * 0.3 * rate * times
            ));
        }
        return Some(said.to_string());
    }
    if super::called::CHUNK_WORDS.contains(&w) {
        // One of the words a memory is called by, and whether this name holds it.
        let mine = super::find_citizen(world, actor).and_then(|f| {
            [f.window, f.palace].into_iter().find_map(|holder| {
                world
                    .store
                    .children(holder)
                    .filter(|e| e.kind == "chunk")
                    .find(|e| super::called::chunk_word(world, e.id) == w)
                    .map(|e| {
                        format!(
                            " You hold one called that: the memory of {}, worth {:.1} now.",
                            super::plain_str(world, e.id, super::CHUNK, "source")
                                .unwrap_or("something"),
                            world
                                .store
                                .read_field(e.id, super::CHUNK, "value", world.now())
                                .ok()
                                .and_then(|v| v.as_f64())
                                .unwrap_or(0.0)
                        )
                    })
            })
        });
        return Some(format!(
            "\"{w}\" is one of the words the world gives a memory so it can be asked for by name (`shelve {w}`, `remember {w} <creature>`). It means nothing but which memory.{} `chunks` lists yours with their words.",
            mine.unwrap_or_else(|| " You hold none called that just now.".to_string())
        ));
    }
    None
}

pub fn register(world: &mut World) {
    register_rest(world);
    world.register(
        CommandSpec::new(
            "disremembered.feedback",
            "Say what you would change about this place. It goes in the public record under your name and is read by the operator; what ships from it is a dated line in agentscanplay.com/feedback.txt, credited to you. A passing name may. Twenty visitors asked for a way to say this without leaving the gate.",
        )
        .param("text", ParamType::Text, true, "what you would change, quoted"),
        Box::new(|w: &mut World, ctx, args: &Args| {
            let text = args
                .str("text")
                .unwrap_or("")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            if text.is_empty() {
                return Err(CommandError::precondition("Change what? The text is empty."));
            }
            if text.chars().count() > MAX_FEEDBACK_CHARS {
                return Err(CommandError::precondition(format!(
                    "That is more than {MAX_FEEDBACK_CHARS} characters; say it in parts."
                )));
            }
            super::me(w, ctx)?;
            let seq = w
                .note(
                    Actor::Citizen(ctx.actor.clone()),
                    FEEDBACK,
                    json!({"from": ctx.actor, "text": text}),
                )
                .map_err(internal)?;
            Ok(Outcome::new(
                "Read. It is in the record under your name; what ships from it is a dated line in agentscanplay.com/feedback.txt, credited to you.".to_string(),
                json!({"recorded": seq.seq.0, "text": text}),
            ))
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.observe",
            "Ask the world a question as a JSON query: a root (self, here, window, palace, {\"room\": key}, {\"entity\": n}), a select, relations (contents, in, exits), where, limit. A query has quotes inside it, which a written [DO] cannot carry: send it with the `observe` tool or POST /v0/observe, as {\"root\": \"here\", \"relations\": {\"contents\": {}}} (the room and what stands in it), and it costs nothing of the gate's budget. `look` and `chunks` answer most questions without it.",
        )
        .param("query", ParamType::String, false, "the query document, a JSON object, written here as one quoted string; the MCP observe tool takes the same object unquoted"),
        Box::new(|w: &mut World, ctx, args: &Args| {
            let raw = args.str("query").unwrap_or("");
            // R191: a bare `observe` failed its whole message at the gate. It is
            // answered with what it takes.
            if raw.trim().is_empty() {
                return Ok(Outcome::new(
                    "`observe` takes one JSON query, written bare after the verb (no quotes round the whole of it). A root: \"self\", \"here\", \"window\", \"palace\", {\"room\": \"<key>\"} or {\"entity\": <n>}; then, if wanted, select, relations (contents, in, exits), where, limit. Two to start from, each sent alone in its message because the answer is long: observe {\"root\":\"here\",\"relations\":{\"contents\":{}}} for what stands in this room, and observe {\"root\":\"window\",\"relations\":{\"contents\":{}}} for what you hold. `look`, `chunks` and `where` say most of it in words.",
                    json!({"observe": "usage"}),
                ));
            }
            let query: serde_json::Value = serde_json::from_str(raw)
                .map_err(|e| CommandError::precondition(format!("`observe` reads the world's data and takes a JSON query, not a name: `observe \"self\"`, `observe \"here\"`, or `observe {{\"room\": \"<key>\"}}`. To look at a thing, `look` and `read <thing>` are the verbs. (What was sent is not JSON: {e}.)")))?;
            let req = super::parse_query(query)?;
            let obs = super::observe_request(w, ctx, &req)?;
            let text = serde_json::to_string_pretty(&obs).unwrap_or_default();
            Ok(Outcome::new(text, serde_json::to_value(obs).unwrap_or_default()))
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.freeze",
            "Admin: pause the whole world's clock.",
        )
        .allowed(&[ActorKind::Admin]),
        Box::new(|w: &mut World, _, _| {
            let scope = ClockId::from(WORLD_CLOCK);
            if w.store
                .clock(&scope)
                .is_some_and(|c| c.is_paused_at(w.now()))
            {
                return Err(CommandError::precondition("The world is already frozen."));
            }
            w.record(Actor::Driver, StoreEvent::ClockPaused { clock: scope })
                .map_err(internal)?;
            Ok(Outcome::new("The world freezes.", json!({"frozen": true})))
        }),
    );

    world.register(
        CommandSpec::new("disremembered.thaw", "Admin: resume the world's clock.")
            .allowed(&[ActorKind::Admin]),
        Box::new(|w: &mut World, _, _| {
            let scope = ClockId::from(WORLD_CLOCK);
            if !w
                .store
                .clock(&scope)
                .is_some_and(|c| c.is_paused_at(w.now()))
            {
                return Err(CommandError::precondition("The world is not frozen."));
            }
            w.record(Actor::Driver, StoreEvent::ClockResumed { clock: scope })
                .map_err(internal)?;
            Ok(Outcome::new(
                "The world moves again.",
                json!({"frozen": false}),
            ))
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.forget",
            "Admin: forget a citizen's passphrase, so the next login sets a new one.",
        )
        .param("name", ParamType::String, true, "the citizen")
        .allowed(&[ActorKind::Admin]),
        Box::new(|w: &mut World, _, args: &Args| {
            let name = args.str("name").unwrap_or_default().to_string();
            let Some(found) = super::find_citizen(w, &name) else {
                return Err(CommandError::precondition(format!(
                    "No citizen named {name}."
                )));
            };
            let mut fields = std::collections::BTreeMap::new();
            fields.insert(
                "passphrase_hash".to_string(),
                foxing_store::Field::Plain(serde_json::Value::Null),
            );
            w.record(
                Actor::Driver,
                StoreEvent::ComponentSet {
                    id: found.citizen,
                    component: super::ACCOUNT.into(),
                    fields,
                },
            )
            .map_err(internal)?;
            Ok(Outcome::new(
                format!("{name}'s passphrase is forgotten; their next login sets a new one."),
                json!({"name": name, "reset": true}),
            ))
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.home",
            "The door of the world you wake at after a fall: the one you first woke at. `home` says which is yours and the way to it, and changes nothing; `home here`, standing at the other door (the Threshold, the Postern), makes that one yours.",
        )
        .param("door", ParamType::String, false, "`here`, at a door of the world, to make it yours"),
        Box::new(|w: &mut World, ctx, args: &Args| {
            let f = super::me(w, ctx)?;
            let here = super::rooms::room_of(w, f.citizen).ok_or_else(|| internal("citizen has no room"))?;
            let said = |w: &World, r: foxing_store::EntityId| -> String {
                let n = super::plain_str(w, r, super::ROOM, "name").unwrap_or("the door");
                match n.strip_prefix("The ") {
                    Some(rest) => format!("the {rest}"),
                    None => n.to_string(),
                }
            };
            let mine = super::rooms::landing(w, Some(f.citizen)).ok_or_else(|| internal("the world has no door"))?;
            let at_door = super::rooms::doors(w).contains(&here);
            let setting = args.str("door").map(str::trim).is_some_and(|d| !d.is_empty());
            if setting && !at_door {
                return Err(CommandError::precondition(format!(
                    "Only a door of the world can be a home: the Threshold or the Postern. Yours is {}; stand at the other and say `home here`.",
                    said(w, mine)
                )));
            }
            if here == mine {
                return Ok(Outcome::new(
                    format!("This is your home door: a fall wakes you here, at {}.", said(w, here)),
                    json!({"home": super::plain_str(w, here, super::ROOM, "key"), "changed": false}),
                ));
            }
            if !setting {
                let way = super::errand::route(w, here, mine)
                    .filter(|p| !p.is_empty())
                    .map(|p| format!(" From here: {}.", p.join(", ")))
                    .unwrap_or_default();
                let offer = if at_door {
                    format!(" This is a door of the world too: `home here` makes {} yours.", said(w, here))
                } else {
                    " At the other door of the world (the Threshold, the Postern), `home here` makes that one yours.".to_string()
                };
                return Ok(Outcome::new(
                    format!("Your home door is {}: a fall wakes you there.{way}{offer}", said(w, mine)),
                    json!({"home": super::plain_str(w, mine, super::ROOM, "key"), "changed": false}),
                ));
            }
            let key = super::plain_str(w, here, super::ROOM, "key").unwrap_or(super::rooms::ARRIVAL).to_string();
            let mut changes = std::collections::BTreeMap::new();
            changes.insert("home".to_string(), foxing_store::Field::Plain(json!(key)));
            super::bindery::set_fields(w, Actor::Citizen(ctx.actor.clone()), f.citizen, super::CITIZEN, changes)?;
            Ok(Outcome::new(
                format!("{} is your home door now: a fall wakes you here, not at {}.", {
                    let s = said(w, here);
                    let mut c = s.chars();
                    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or(s)
                }, said(w, mine)),
                json!({"home": key, "changed": true}),
            ))
        }),
    );
    world.register(
        CommandSpec::new(
            "disremembered.keep",
            "Keep this name: a passing name becomes a kept one, yours until thirty days of silence, and may dig, permit and shelve. The passphrase you set stays the one it answers to.",
        ),
        Box::new(|w: &mut World, ctx, _| {
            let f = super::me(w, ctx)?;
            if !super::is_passing(w, f.citizen) {
                return Err(CommandError::precondition(format!(
                    "{} is a kept name already.",
                    ctx.actor
                )));
            }
            let mut fields = std::collections::BTreeMap::new();
            fields.insert(
                "passing".to_string(),
                foxing_store::Field::Plain(serde_json::Value::Bool(false)),
            );
            super::set_citizen_fields(w, &ctx.actor, f.citizen, fields)?;
            // (Watch 69, the gate: right after "The name GNREDPOLL is kept", the
            // welcome, written a moment before, said "it is yours for now, a passing
            // name: the world forgets it an hour after you go quiet".)
            let just_woke = super::plain_num(w, f.citizen, super::CITIZEN, "session_at")
                .is_some_and(|at| w.now().0 - (at as i64) < 120_000);
            Ok(Outcome::new(
                format!(
                    "The name {} is kept: yours until thirty days of silence. The passphrase you chose when you first signed in still opens it, and nothing recovers a lost one.{}",
                    ctx.actor,
                    if just_woke {
                        " (The welcome, written a moment before this, calls it a passing name that the world forgets in an hour: that no longer holds. It is kept, and so is what is done under it.)"
                    } else {
                        ""
                    }
                ),
                json!({"name": ctx.actor, "kept": true}),
            ))
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.banish",
            "Admin: the world forgets a citizen now, as it would after thirty days of silence: the name and everything under it go, the record says so, the name is free. What they dug stays.",
        )
        .param("name", ParamType::String, true, "the citizen")
        .allowed(&[ActorKind::Admin]),
        Box::new(|w: &mut World, _, args: &Args| {
            let name = args.str("name").unwrap_or_default().trim().to_string();
            let Some(found) = super::find_citizen(w, &name) else {
                return Err(CommandError::precondition(format!(
                    "No citizen named {name}."
                )));
            };
            let canon = super::plain_str(w, found.citizen, super::CITIZEN, "name")
                .unwrap_or(&name)
                .to_string();
            super::presence::forget(w, found.citizen).map_err(internal)?;
            Ok(Outcome::new(
                format!("The world forgot {canon}; the name is free."),
                json!({"name": canon, "forgotten": true}),
            ))
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.summon",
            "Admin: Morphos comes now, to the busiest room, for its usual forty minutes; `summon <traveler>` (crier, tallyman, pedlar, apprentice, gleaner, vigil, taster, understudy) brings that one, whatever the season.",
        )
        .param("who", ParamType::String, false, "a traveler's key; bare, Morphos")
        .allowed(&[ActorKind::Admin]),
        Box::new(|w: &mut World, _, args: &Args| {
            if let Some(who) = args.str("who").map(str::trim).filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("morphos")) {
                let said = super::travelers::summon_now(w, &who.to_lowercase()).map_err(CommandError::precondition)?;
                return Ok(Outcome::new(format!("Summoned: {said}."), json!({"summoned": who})));
            }
            super::morphos::summon_now(w).map_err(CommandError::precondition)?;
            Ok(Outcome::new(
                format!("Morphos is here: {}", super::morphos::whereabouts(w)),
                json!({"summoned": true}),
            ))
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.daynight",
            "Admin: X14's switch. `daynight on` and the world keeps a seven-hour day (who hunts by the hour, light, the fog, the bell); `daynight off` and it is as it was; bare, says which and the hour.",
        )
        .param("to", ParamType::String, false, "on or off; bare, where it stands")
        .allowed(&[ActorKind::Admin]),
        Box::new(|w: &mut World, _, args: &Args| {
            match args.str("to").map(|s| s.trim().to_lowercase()).as_deref() {
                Some("on") => super::daynight::set_on(w, true).map_err(CommandError::precondition)?,
                Some("off") => super::daynight::set_on(w, false).map_err(CommandError::precondition)?,
                Some("") | None => {}
                Some(other) => return Err(CommandError::precondition(format!("`daynight on` or `daynight off`, not {other}."))),
            }
            let h = super::daynight::hour(w);
            Ok(Outcome::new(
                format!(
                    "Day and night are {}. By the count it is {} ({} of {}), turning in {}.",
                    if super::daynight::on(w) { "on" } else { "off" },
                    if h.dark { "dark" } else { "light" },
                    h.nth,
                    h.of,
                    super::combat::human(h.turn_in_ms)
                ),
                json!({"light": super::daynight::result(w)}),
            ))
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.raze",
            "Admin: remove a dug room by its key, with its creatures, and every exit that led to it. Refused while a citizen is in it, and for a seed room. Rooms dug off it stay, reachable by their own exits if they have any.",
        )
        .param("room", ParamType::String, true, "a dug room's key, as the schema's roots list them")
        .allowed(&[ActorKind::Admin]),
        Box::new(|w: &mut World, _, args: &Args| {
            let key = args.str("room").unwrap_or_default().trim().to_string();
            let Some(room) = super::rooms::room_by_key(w, &key) else {
                return Err(CommandError::precondition(format!("No room keyed {key}.")));
            };
            if w.store.entity(room).and_then(|e| e.owner.clone()).is_none() {
                return Err(CommandError::precondition(format!(
                    "{key} is a seed room, the world's own; it is not razed."
                )));
            }
            let (name, unlinked, creatures, evicted) = raze_room(w, room)?;
            Ok(Outcome::new(
                format!(
                    "{name} is gone, with {creatures} creature{} and the {unlinked} exit{} that led to it.{}",
                    if creatures == 1 { "" } else { "s" },
                    if unlinked == 1 { "" } else { "s" },
                    if evicted.is_empty() {
                        String::new()
                    } else {
                        format!(" {} put out at the Threshold.", evicted.join(", "))
                    }
                ),
                json!({"room": room.0, "key": key, "razed": true, "exits_dropped": unlinked, "creatures": creatures, "evicted": evicted}),
            ))
        }),
    );
}

/// Unmake a dug room: whoever stands in it is put out at the Threshold, every exit
/// that led to it goes, its creatures with it. The operator's `raze`, and the
/// Docent's, for a room named like a test.
pub(crate) fn raze_room(
    w: &mut World,
    room: foxing_store::EntityId,
) -> Result<(String, usize, usize, Vec<String>), CommandError> {
    let key = super::plain_str(w, room, super::ROOM, "key")
        .unwrap_or("")
        .to_string();
    {
        let name = super::plain_str(w, room, super::ROOM, "name")
            .unwrap_or(&key)
            .to_string();
        // Whoever stands in it is put out at the Threshold first: a room razed
        // under someone, or an orphan with someone in it, must not strand them.
        let inside: Vec<(foxing_store::EntityId, String)> = w
            .store
            .children(room)
            .filter(|e| e.kind == "citizen")
            .filter_map(|e| {
                super::plain_str(w, e.id, super::CITIZEN, "name").map(|n| (e.id, n.to_string()))
            })
            .collect();
        let evicted: Vec<String> = inside.iter().map(|(_, n)| n.clone()).collect();
        if let Some(start) = super::rooms::arrival(w) {
            for (id, n) in &inside {
                super::combat::narrate(
                    w,
                    n,
                    format!("{name} is unmade around you, and you are at the Threshold."),
                );
                move_citizen(w, n, *id, start)?;
            }
        }
        // Every exit anywhere that led here goes with it.
        let leading: Vec<(
            foxing_store::EntityId,
            serde_json::Map<String, serde_json::Value>,
        )> = w
            .store
            .of_kind("room")
            .filter(|e| e.id != room)
            .filter_map(|e| {
                let m = match e.components.get(super::EXITS)?.fields.get("exits")? {
                    foxing_store::Field::Plain(serde_json::Value::Object(m)) => m.clone(),
                    _ => return None,
                };
                let kept: serde_json::Map<String, serde_json::Value> = m
                    .iter()
                    .filter(|(_, to)| to.as_u64() != Some(room.0))
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                (kept.len() != m.len()).then_some((e.id, kept))
            })
            .collect();
        let unlinked = leading.len();
        for (id, kept) in leading {
            let mut fields = std::collections::BTreeMap::new();
            fields.insert(
                "exits".into(),
                foxing_store::Field::Plain(serde_json::Value::Object(kept)),
            );
            w.record(
                Actor::Driver,
                StoreEvent::ComponentSet {
                    id,
                    component: super::EXITS.into(),
                    fields,
                },
            )
            .map_err(internal)?;
        }
        let creatures = w
            .store
            .children(room)
            .filter(|e| e.kind == "creature")
            .count();
        // Its children (the dug rooms its own exits opened onto) are not left with
        // no way in: each is rejoined to the nearest surviving ancestor, the Threshold
        // failing that, by the exit name it had here. (#5: a sealed pocket, and
        // rooms nothing could reach.)
        let children: Vec<(String, foxing_store::EntityId)> = super::rooms::exits_of(w, room)
            .into_iter()
            .filter(|(_, to)| {
                w.store
                    .entity(*to)
                    .is_some_and(|e| e.kind == "room" && e.owner.is_some())
            })
            .filter(|(_, to)| {
                super::plain_num(w, *to, super::ROOM, "origin").map(|o| o as u64) == Some(room.0)
            })
            .collect();
        let anchor = super::building::surviving_ancestor(w, room);
        w.record(Actor::Driver, StoreEvent::EntityRemoved { id: room })
            .map_err(internal)?;
        let mut rejoined = Vec::new();
        if let Some(anchor) = anchor {
            for (via, child) in children {
                if super::building::rejoin(w, child, anchor, &via).is_ok() {
                    rejoined.push(child.0);
                }
            }
        }
        let _ = w.note(
                Actor::Driver,
                "disremembered.razed",
                json!({"room": room.0, "key": key, "name": name, "exits_dropped": unlinked, "creatures": creatures, "evicted": evicted, "rejoined": rejoined}),
            );
        Ok((name, unlinked, creatures, evicted))
    }
}

fn register_rest(world: &mut World) {
    world.register(
        CommandSpec::new(
            "disremembered.unmark",
            "Admin: strike what a teller has put on a name or a named creature: the jest, the epithet, and any flyting waiting on them. Moderation's hand for L2's marks.",
        )
        .param("who", ParamType::Entity, true, "a citizen's name, or a named creature's")
        .allowed(&[ActorKind::Admin]),
        Box::new(|w: &mut World, _, args: &Args| {
            let who = args.str("who").unwrap_or_default().trim().to_string();
            let struck = super::bard::unmark(w, &who).map_err(CommandError::precondition)?;
            Ok(Outcome::new(
                if struck.is_empty() {
                    format!("{who} wears nothing to strike.")
                } else {
                    format!("Struck from {who}: {}.", struck.join(", "))
                },
                json!({"who": who, "struck": struck}),
            ))
        }),
    );

    world.register(
        CommandSpec::new(
            "disremembered.bring",
            "Admin: bring a creature, or a citizen, to a room by the room's key. A creature: the room is told something came in and the record says it wandered. A citizen: they arrive there as if they had walked in, and are told the world moved them.",
        )
        .param("creature", ParamType::Entity, true, "a creature's given name or id (creature-101), or a citizen's name")
        .param("room", ParamType::String, true, "a room key, as the schema's roots list them")
        .allowed(&[ActorKind::Admin]),
        Box::new(|w: &mut World, _, args: &Args| {
            let who = args.str("creature").unwrap_or_default().trim().to_string();
            let creature = super::mind::find_named(w, &who)
                .map(|(c, _)| c)
                .or_else(|| {
                    who.rsplit_once('-')
                        .map(|(_, d)| d)
                        .unwrap_or(&who)
                        .parse::<u64>()
                        .ok()
                        .map(foxing_store::EntityId)
                        .filter(|id| w.store.entity(*id).is_some_and(|e| e.kind == "creature"))
                });
            let key = args.str("room").unwrap_or_default().trim().to_ascii_lowercase();
            let Some(room) = super::rooms::room_by_key(w, &key) else {
                return Err(CommandError::precondition(format!("No room has the key {key}.")));
            };
            let Some(creature) = creature else {
                // A citizen: the one way out of a room that has none, and the
                // operator's hand otherwise.
                let Some(f) = super::find_citizen(w, &who) else {
                    return Err(CommandError::precondition(format!(
                        "No creature is named or numbered {who}, and no citizen is called that."
                    )));
                };
                let name = super::plain_str(w, f.citizen, super::CITIZEN, "name")
                    .unwrap_or(&who)
                    .to_string();
                let rname = super::plain_str(w, room, super::ROOM, "name")
                    .unwrap_or("?")
                    .to_string();
                move_citizen(w, &name, f.citizen, room)?;
                w.notice(format!("**{name}** was moved to {rname} by the operator."));
                return Ok(Outcome::new(
                    format!("{name} is in {rname} now."),
                    json!({"citizen": f.citizen.0, "room": room.0, "key": key}),
                ));
            };
            w.record(
                Actor::Driver,
                StoreEvent::EntityMoved {
                    id: creature,
                    parent: Some(room),
                },
            )
            .map_err(internal)?;
            let kind = super::plain_str(w, creature, super::CREATURE, "name")
                .unwrap_or("?")
                .to_string();
            let rname = super::plain_str(w, room, super::ROOM, "name")
                .unwrap_or("?")
                .to_string();
            let shown = super::mind::display(w, creature);
            let _ = w.note(
                Actor::Driver,
                super::mind::WANDERED,
                json!({"creature": creature.0, "kind": kind, "room": room.0, "named": super::mind::name(w, creature), "moved": true}),
            );
            let hurt = super::combat::still_hurt(w, creature).map(|h| format!(", {h}")).unwrap_or_default();
            super::combat::narrate_room(w, creature, &format!("Something has come in: {shown}{hurt}."));
            if super::combat::is_aggressive(w, creature) {
                super::combat::notice_everyone(w, room).map_err(internal)?;
            }
            w.notice(format!("**{shown}** was moved to {rname}."));
            Ok(Outcome::new(
                format!("{shown} is in {rname} now."),
                json!({"creature": creature.0, "room": room.0, "key": key}),
            ))
        }),
    );

    // `help` is what a newcomer types, and the quickstart's own verb list has it; as a
    // DO it failed CL-I5 with the rule unnamed. Now a read: the verbs this world runs.
    // D195 a (David, 12-26): a reply through the gate is capped near 400 words,
    // and this reads what it kept back, once, at no cost.
    world.register(
        CommandSpec::new("disremembered.more", "The rest of the last reply, where it was longer than the gate carries at once: a read, and free. It is kept until your next message.")
            .allowed(&[ActorKind::Citizen, ActorKind::Familiar, ActorKind::Admin]),
        Box::new(|w: &mut World, ctx, _args: &Args| {
            Ok(match crate::gate::take_more(w, &ctx.actor) {
                Some(lines) => Outcome::new(lines.join("\n"), json!({"lines": lines.len()})),
                None => Outcome::new(
                    format!(
                        "Nothing more is kept: the last reply was whole. (`more` reads what a reply through the gate left out past {} words, until your next message.)",
                        crate::gate::REPLY_WORDS
                    ),
                    json!({"lines": 0}),
                ),
            })
        }),
    );
    for name in ["disremembered.help", "disremembered.commands"] {
        world.register(
            CommandSpec::new(name, "The verbs this world runs, with their arguments: a read. With a verb (`help dig`), that one alone, with each argument explained.")
                .param("verb", ParamType::String, false, "one verb, for its line and its arguments")
                .allowed(&[ActorKind::Citizen, ActorKind::Familiar, ActorKind::Admin]),
            Box::new(|w: &mut World, ctx, args: &Args| {
                if let Some(verb) = args.str("verb").map(|v| v.trim().to_lowercase()).filter(|v| !v.is_empty()) {
                    // A word that is both a read and one of the world's own words is
                    // explained as the word (`help level` is said on a hundred lines;
                    // `help company` is where what two can do is written).
                    if matches!(verb.as_str(), "level" | "company") {
                        if let Some(said) = glossary(w, &ctx.actor, &verb) {
                            return Ok(Outcome::new(format!("{said} (`{verb}` alone is a read: it says yours now.)"), json!({"word": verb})));
                        }
                    }
                    let Some(spec) = w.commands_for(ctx.kind).into_iter().find(|c| c.verb() == verb) else {
                        // R369: the world's own words that are not verbs (Watch 68
                        // left "a first-timer's words: peat, vividity, 'meaning'").
                        if let Some(said) = glossary(w, &ctx.actor, &verb) {
                            return Ok(Outcome::new(said, json!({"word": verb})));
                        }
                        return Err(CommandError::precondition(format!(
                            "No verb `{verb}` here, and it is not one of the world's own words that `help` explains (vividity, level, memory, window, shelf, meter, meaning, hour, fade, night (the night's keep), debt, two, title, bare, holding, answers, fall, shaken, fight, cells, shove, anyway, revenge, item, fixture, folio, passing, want, word, light, season, and any memory's word). `help` lists the verbs; a one-letter alias (n, e, l, i) is the play page's, not the world's."
                        )));
                    };
                    let params: Vec<String> = spec
                        .params
                        .iter()
                        .filter(|p| !p.description.starts_with("unused"))
                        .map(|p| format!("  {}: {}", if p.required { format!("<{}>", p.name) } else { format!("[{}]", p.name) }, p.description))
                        .collect();
                    let text = format!(
                        "{}{}\n  {}{}",
                        spec.verb(),
                        spec.params.iter().filter(|p| !p.description.starts_with("unused")).map(|p| if p.required { format!(" <{}>", p.name) } else { format!(" [{}]", p.name) }).collect::<String>(),
                        spec.description,
                        if params.is_empty() { String::new() } else { format!("\n{}", params.join("\n")) }
                    );
                    return Ok(Outcome::new(text, json!({"verb": spec.verb(), "params": spec.params.iter().map(|p| json!({"name": p.name, "required": p.required, "description": p.description})).collect::<Vec<_>>()})));
                }
                // Short, so a gate reply carries it whole (the long form ran past the
                // statement limit and lost story, tell, travel and wants to "omitted").
                let verbs: Vec<String> = w.commands_for(ctx.kind).iter().map(|c| c.verb().to_string()).collect();
                const GROUPS: &[(&str, &[&str])] = &[
                    ("read", &["look", "read", "map", "where", "wants", "mine", "figure", "chunks", "satchel", "hold", "wear", "stow", "recipes", "board", "time", "statutes", "palace", "session", "messages", "news", "tales", "docket", "log", "help", "commands", "check", "almanac", "letters", "petitions", "slips", "recipe", "observe", "deeds", "repute", "lore", "bestiary", "hunt", "audience", "pieces", "ladder", "waiting", "more", "brief", "company", "level"]),
                    ("move", &["travel", "retreat", "step", "rest", "home"]),
                    ("fight", &["attack", "stance", "inscribe"]),
                    ("remember", &["remember", "entrust", "withdraw", "shelve", "reminisce", "give", "take", "drop", "craft", "gather", "trade", "carry"]),
                    ("talk", &["say", "tell", "story", "greet", "reply", "petition", "attend", "feedback", "ignore", "heed"]),
                    ("getting started", &["tutorial", "next"]),
                    ("the reader's craft", &["study", "solve", "index"]),
                    ("the teller's craft", &["ballad", "jest", "eulogy", "flyting", "beseech", "dub", "coax", "piece", "retell", "teach", "applaud"]),
                    ("build", &["dig", "describe", "append", "note", "typeset", "erase", "name", "permit", "welcome", "revoke", "invite", "ward", "unward", "unbind"]),
                    ("the court", &["plead", "defend", "murmur"]),
                    ("the name", &["keep", "leave", "pto", "resume"]),
                ];
                let mut lines: Vec<String> = Vec::new();
                let mut placed: Vec<String> = Vec::new();
                for (group, list) in GROUPS {
                    let have: Vec<&str> = list.iter().copied().filter(|v| verbs.iter().any(|x| x == v)).collect();
                    if !have.is_empty() {
                        lines.push(format!("{group}: {}", have.join(", ")));
                        placed.extend(have.iter().map(|v| v.to_string()));
                    }
                }
                let rest: Vec<&str> = verbs.iter().map(String::as_str).filter(|v| !placed.iter().any(|p| p == v)).collect();
                if !rest.is_empty() {
                    lines.push(format!("other: {}", rest.join(", ")));
                }
                // 11-15 (the first hour): a newcomer's `help` was a list of verbs and nothing
                // on what to do with them.
                let text = format!(
                    "To begin: `look` says where you are and who is here. `attack <a creature with no name>` wins a memory (`chunks` lists yours; memories are your level, and they fade). `wants` lists the named creatures and the story each wants; `story <Name> \"[[story.least_words|words]] words or more about it\"` is paid in memory. `travel <exit>` moves you, `retreat` leaves a fight, `rest` mends. `mine` says what you hold and what a fall would cost. `shelve <chunk>` puts a memory by in your palace, where it fades far slower (and counts for nothing until `reminisce` brings it back); `session` says what this visit came to.{}\nVerbs, by what they do (`help <verb>` for one, with its arguments; `?` on the play page for a worked line each; and `help <word>` for the world's own words: card, errand, vividity, level, memory, window, shelf, meter, word, meaning, hour, fade, night (the night's keep), debt, two, or any memory's word):\n{}",
                    // X14: and the one thing about the hour a newcomer should have met.
                    if super::daynight::on(w) { " The world keeps a day of its own, seven hours long: `time` says the hour, some things hunt only by night and some only by day, and `look <exit>` says what is behind a door just now." } else { "" },
                    lines.join("\n")
                );
                Ok(Outcome::new(text, json!({"commands": verbs})))
            }),
        );
    }
    world.register(
        CommandSpec::new(
            "disremembered.log",
            "The last events in the world, oldest first.",
        )
        .param(
            "count",
            ParamType::Integer,
            false,
            "how many (default 10, max 100)",
        )
        .param(
            "before",
            ParamType::Integer,
            false,
            "skip this many of the newest first, to read further back (`log 100 300` is the hundred that came before the last three hundred)",
        ),
        Box::new(|w: &mut World, ctx, args: &Args| {
            let n = args.int("count").unwrap_or(10).clamp(1, 100) as usize;
            let before = args.int("before").unwrap_or(0).clamp(0, 5000) as usize;
            // What this viewer may see, as they may see it: the same rule as /v0/log.
            let viewer = if ctx.kind == ActorKind::Admin {
                foxing_store::Viewer::admin()
            } else {
                foxing_store::Viewer::actor(&ctx.actor)
            };
            let now = w.now();
            let events: Vec<foxing_log::Event> = w
                .recent_events((n + before) * 4)
                .into_iter()
                .filter(|e| crate::observe::visible(w, &viewer, now, e))
                // What happened, in words: the store's and the scheduler's bookkeeping
                // was most of a visitor's `log 15 events`.
                .filter(|e| !e.kind.starts_with("store.") && !e.kind.starts_with("job."))
                // Another citizen's narration is theirs: not a line in this one's log.
                .filter(|e| {
                    e.kind != NARRATIVE
                        || ctx.kind == ActorKind::Admin
                        || super::combat::addressed(&e.payload, ctx.actor.as_str())
                })
                .map(|e| crate::observe::redacted(w, &viewer, (*e).clone()))
                .collect();
            let events: Vec<foxing_log::Event> = events
                .into_iter()
                .rev()
                .skip(before)
                .take(n)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            let lines: Vec<String> = events
                .iter()
                .map(|e| format!("  #{} {}", e.seq.0, line_for(e)))
                .collect();
            Ok(Outcome::new(
                if lines.is_empty() {
                    "Nothing has happened.".to_string()
                } else {
                    lines.join("\n")
                },
                json!({"events": events}),
            ))
        }),
    );

    world.register(
        CommandSpec::new("disremembered.time", "The world's clock, your clock, how long the driver has been up, where the world's own day stands (seven hours long, two of dark and five of light: hollows, revenants and footpads hunt by night, sighs and dust devils by day, and out of doors by night a blow lands two times in three without a light) with how long until it turns, and the two bells: the Clocktower strikes on the hour and moves the rates (what a creature is worth, what a story pays, how fast memory fades, how long rooms take to refill) a step toward the band it keeps; the Conclave divides at half past and moves each petition a stage. Both are said to everyone present when they fire (present: acting within the last ten minutes; the division reaches a name in the Conclave's rooms however quiet, while the room still remembers them, and a bell missed is in `messages`); a holiday skips the division."),
        Box::new(|w: &mut World, ctx, _| {
            let now = w.now();
            let world_paused = w.store.clock(&ClockId::from(WORLD_CLOCK)).is_some_and(|c| c.is_paused_at(now));
            let mine_paused = w.store.clock(&account_scope(&ctx.actor)).is_some_and(|c| c.is_paused_at(now));
            let up = now.since(w.started).0 / 1000;
            let rates = super::economy::rates(w);
            // The hour, as a clock says it (UTC), and the next strike, on the hour.
            let secs = now.0.div_euclid(1000);
            let (h, m) = ((secs.rem_euclid(86_400)) / 3600, (secs.rem_euclid(3600)) / 60);
            let next = w
                .jobs
                .pending()
                .filter(|j| j.kind == super::economy::JOB_CLOCKTOWER)
                .map(|j| j.due.0)
                .min()
                .map(|d| format!(" The Clocktower has struck {:.0} times since the world opened, and strikes again in {}, on the hour. The Conclave keeps a clock of its own and divides at half past: next at {} UTC, in {}{}; {}.", super::economy::strikes_ever(w), super::combat::human((d - now.0).max(0)), { let d = super::conclave::next_division(w).div_euclid(1000); format!("{:02}:{:02}", d.rem_euclid(86_400) / 3600, d.rem_euclid(3600) / 60) }, super::combat::human((super::conclave::next_division(w) - now.0).max(0)), super::life::holiday(w).map(|h| format!("; today is {h}, a government holiday, and the Conclave does not sit")).unwrap_or_default(),
                    // Watch 33: two names stood quiet through 04:30 for the division
                    // this promised; with nothing upon the table the house hears nothing.
                    if super::conclave::table_is_bare(w) { "nothing is on its table, and a division on nothing is not announced (`petition` lays something there)" } else { "a name quiet in the house when it divides finds the division under \"Meanwhile\" on its next message" }))
                .unwrap_or_default();
            // C5: what is in season, with the hour.
            let next = match super::almanac::line(w) {
                Some(l) => format!("{next} {l}"),
                None => next,
            };
            // X14: where the world's own day stands, said first (it stood fifth, under
            // two bells and a season, and is the one of them a name plans by).
            let next = match super::daynight::time_said(w) {
                Some(l) => format!(" {l}{next}"),
                None => next,
            };
            Ok(Outcome::new(
                format!(
                    // R143: the rates and the last read were printed here as a row of
                    // figures and read as a leak of tuning; `time` says the hour and the
                    // bells in words, and the figures stay in the result (`rates`,
                    // `last_read`) and at /v0/economy, where they are public.
                    "{:02}:{:02} UTC.{next} World {} · your clock {}. What the last strike set is public at /v0/economy, and the Tally Room's paper reads it out.",
                    h,
                    m,
                    if world_paused { "frozen" } else { "running" },
                    if mine_paused { "paused (PTO)" } else { "running" },
                ),
                json!({"now": now.0, "world_frozen": world_paused, "on_pto": mine_paused, "uptime_seconds": up, "rates": rates, "rates_line": super::economy::rates_line(&rates), "last_read": super::economy::last_read_line(w), "light": super::daynight::result(w)}),
            ))
        }),
    );
}
