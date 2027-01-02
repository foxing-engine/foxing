//! What the world says to a phone (David, 12-14).
//!
//! "On the phone, we should opt for clickable interfaces when possible, and be very
//! concise in most descriptions"; and of the world sending a phone shorter replies:
//! "that is exactly where I'm going, it's just a richer experience on a big monitor
//! and we might as well lean into that."
//!
//! A phone's page says so when it logs in (`lean` on the login frame), and the reply
//! to each thing it sends is passed through [`trim`] before it leaves. Watch 114's
//! phone read 17,000 words in thirty-four minutes, 190 to an arrival. What goes:
//!
//! - a long aside in parentheses (a rule read aloud beside the figure it explains),
//!   but never one that says what a fall would take, that names `anyway`, that warns
//!   of a last blow, that is a rule said once, or that is a creature's price to you;
//! - what the dock already shows as buttons: who and what is here, that nobody else
//!   is, the way back, and where the rest of the page is;
//! - the doors of a walk, one by one: a walk says how many steps and where to;
//! - the sizing's small print (that misses are counted, the clock of a fight).
//!
//! Nothing here changes what happens, what is paid or what is owed: only the words.
//! A keyboard's page, the gate and the tool door are sent every word as before.

/// An aside at least this long is an explanation, not a figure.
const ASIDE: usize = 60;

/// An aside that carries any of these stays, whatever its length.
const KEPT: &[&str] = &[
    "a fall would",
    "a fall here would",
    "anyway",
    "fell you",
    "your last",
    "Said once",
    // (Watch 135, a phone: three first kills of a kind and no line of it.)
    "first of each kind",
    "from you:",
    "From you:",
    "tap",
];

/// Sentences a phone's dock or tabs already say with a button.
const DROPPED: &[&str] = &[
    " No other citizen is here.",
    " You are alone.",
    " (`look` has the rest of the page.)",
    " The way back is `out`.",
    " It will keep your words, and may tell them to another named creature: `tales here` says what it holds.",
    " It weighs the story against the meaning it keeps too, and says so only if the story is close to it or finds it.",
];

thread_local! {
    /// Set while a phone's own line is run: a rule of the rulebook is said to a
    /// phone in full once a visit, where a keyboard has some of them twice
    /// (`short::hush`).
    pub static PHONE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Set beside it while the phone's line is `look`: the room's own page.
    pub static PAGE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A phone's second cut (David, 12-27: "we need to continue to reduce the word count
/// on the phone version"). Three phones' transcripts, 826 replies and 93,000 words:
/// an arrival was 138 words and a blow 80. What was said over and over is said
/// short: the buckler's rule at every blow (a tenth of a fight's words), the sizing's
/// small print, and what a button already offers. A figure, a price and a fall keep
/// their place; only the words about them go.
const SWAPPED: &[(&str, &str)] = &[
    (
        "your small buckler, square to it, turned a quarter of that and a point more, as it does of a fight's first blow (from a diagonal it turns only the point)",
        "your buckler turned a quarter and a point",
    ),
    (
        "your small buckler, square to it, turned a quarter of that (from a diagonal it turns nothing)",
        "your buckler turned a quarter",
    ),
    (
        "your small buckler turned a point of that one, as it does of a fight's first blow",
        "your buckler turned a point",
    ),
    ("your small buckler turned a quarter of that", "your buckler turned a quarter"),
    // The dock has Retreat, and a read is a button.
    (" A read is free. `retreat` ends it.", ""),
    (" Take the time the words want; `retreat` ends the fight.", ""),
    (" (your short sword lands one more in twenty)", ""),
    (
        "yours, unless something joins in; if it went wrong, a fall would take",
        "yours; a fall would take",
    ),
    ("yours, unless something joins in", "yours"),
    (" A reference slip is pinned here (`read slip`).", " A slip is pinned here."),
    (" (`look` lists them)", ""),
    (": `rest` mends it, where nothing hunts you.", "."),
    (" Struck, one fights like any other.", ""),
    (
        " One felled off its hours was caught asleep, and its memory is worth half.",
        " Off its hours a kill pays half.",
    ),
    (", whole and not sized to your level, once a day", ""),
    (
        " And one thing is kept for you without your asking: when you go quiet, ",
        // (Watch 187, three phones: "Kept for you when you go quiet", and after
        // a break "Your palace is empty": what is put by comes back to a name's
        // memories with its first word, which the short line had cut.)
        " Kept while you are away, and back among your memories at your first word: ",
    ),
    (
        " And one thing is kept for you without your asking: ",
        " Kept for you as you go: ",
    ),
    (", the best memory of this visit, is stored on your shelf as you go, worth ", ", worth "),
    (", the best memory of this visit, will be put on your shelf, worth ", ", worth "),
    (
        ", still the best memory of this visit, will be put on your shelf again, as it was the last time, worth ",
        ", again, worth ",
    ),
    ("; it comes back to your memories with your first command on return.", "."),
    (
        ", and keeps to itself unless struck; struck, it would take about ",
        // (Watch 180, an editor, twice: "159 of your blows and fells you in about
        // 6": a sentence with its verb cut out.)
        ", and strikes only if struck: it would take about ",
    ),
    // A room walked back into and found as it was: its name. Look is a button.
    // (One that changed keeps its words: the page marks what came and went by them.)
    (", as you left it (`look` has the page).", "."),
    (
        " `travel` leaves by the door you name; `retreat` leaves by a door the dice pick. Once the first blow lands, only `retreat` leaves, and a read is free.",
        " After a blow lands only `retreat` leaves, by a door the dice pick.",
    ),
    // A fight's first line says it, where there is a fight.
    (
        " Once one has seen you, every move you make in the room is answered by one of theirs (a read is free).",
        "",
    ),
    // The hunter's book: a reach is said where it is not the common one.
    (" It reaches the cells beside it.", ""),
    ("It reaches the cells beside it; it ", "It "),
];

/// Stretches a phone is not sent: `(from, to, what stands there instead)`. Each is
/// what a button offers, or a rule's colour.
const SPANS: &[(&str, &str, &str)] = &[
    // The dock's "Step away, to D3: its blow finds no one".
    (
        ". It reaches only the cells beside it: `step away` (to ",
        ") and it finds no one",
        "",
    ),
    (
        " Won out of doors by night, it is the more vivid for it (",
        ").",
        "",
    ),
    // The dock's Take.
    // ("behind: `take …`", "behind (pale): `take …`", "behind (item-4): `take …`".)
    (": `take ", " picks it up.", "."),
    (
        " The Conclave's statute pays you ",
        " more kills an hour in full.",
        "",
    ),
    (" (left out it would be about ", ")", ""),
    ("; it is your ", " kind)", ")"),
    ("You close with it, from ", " to ", "You close in, to "),
];

/// A sentence with one of these in it is not sent to a phone: the hunter's book
/// (`bestiary`) keeps what a kind known to you gives.
const UNSAID: &[&str] = &[": your strikes land surer"];

/// The most rows of a long list a phone is sent (`chunks`).
const ROWS: usize = 12;

/// The reply to `verb` as a phone is sent it: [`trim`], and what is the verb's own.
pub fn trim_for(verb: &str, text: &str) -> String {
    let s = trim(text);
    match verb {
        "ladder" => ladder(&s, text).unwrap_or(s),
        "chunks" | "level" => rows(&s),
        // The room's own page keeps its doors, who was here and what was said.
        "look" => s,
        _ => {
            let s = arrival(&s, text);
            let s = span(&s, " Remembered here: ", ".", "");
            match s.find(" Said here lately: ") {
                Some(a) => {
                    let end = s[a..].find('\n').map(|e| a + e).unwrap_or(s.len());
                    format!("{}{}", &s[..a], &s[end..])
                }
                None => s,
            }
        }
    }
}

/// A door's word, and what the door warned of.
pub type DoorNotes = Vec<(String, String)>;

/// D200 b (David, 12-28: "drop it and put those warnings on the buttons"). The
/// Exits sentence of a reply: where it stands in `text`, and what each door
/// warned of, by the door's word. A door's button says where it leads; this is
/// the rest ("fight", "quiet until dusk", "level 120, yours 60: short of it").
pub fn exits(text: &str) -> Option<(std::ops::Range<usize>, DoorNotes)> {
    let start = text
        .match_indices("Exits: ")
        .map(|(i, _)| i)
        .find(|i| *i == 0 || text[..*i].ends_with(['\n', ' ']))?;
    let inner_at = start + "Exits: ".len();
    let mut depth = 0i32;
    let mut end = None;
    let mut it = text[inner_at..].char_indices().peekable();
    while let Some((i, c)) = it.next() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            '\n' => break,
            '.' if depth <= 0 && it.peek().map(|(_, n)| n.is_whitespace()).unwrap_or(true) => {
                end = Some(inner_at + i);
                break;
            }
            _ => {}
        }
    }
    let end = end?;
    let mut notes = Vec::new();
    let mut depth = 0i32;
    let mut from = inner_at;
    let inner = &text[..end];
    let mut items: Vec<&str> = Vec::new();
    for (i, c) in text[inner_at..end].char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth <= 0 => {
                items.push(&inner[from..inner_at + i]);
                from = inner_at + i + 1;
            }
            _ => {}
        }
    }
    items.push(&inner[from..]);
    for item in items {
        let item = item.trim();
        let Some((via, gloss)) = item.split_once(" (") else {
            continue;
        };
        let gloss = gloss.strip_suffix(')').unwrap_or(gloss);
        // After the room's name: what kind of room, a level it asks, its hours.
        let Some(at) = [gloss.find(": "), gloss.find("; ")]
            .into_iter()
            .flatten()
            .min()
        else {
            continue;
        };
        let note: Vec<String> = gloss[at + 2..]
            .split("; ")
            .filter(|p| !p.starts_with("dug by "))
            .map(|p| {
                // A button is not a clock: "quiet until dusk", without "3h 11m".
                let p = if p.starts_with("hunts until ") || p.starts_with("quiet until ") {
                    p.split(", ").next().unwrap_or(p)
                } else {
                    p
                };
                // (Watch 179, two phones: "level 120, yours 59" at 71; "yours 0"
                // beside "yours is 6": a button stands for a quarter of an hour
                // and a level does not.) What the door asks, and what hunts behind.
                match p
                    .strip_prefix("for level ")
                    .and_then(|r| r.split_once(" or so, and yours is "))
                {
                    Some((need, rest)) => {
                        let tail = rest
                            .split_once(": ")
                            .and_then(|(_, v)| v.split_once(", "))
                            .map(|(_, t)| {
                                t.trim_start_matches("though ").trim_start_matches("and ")
                            });
                        match tail {
                            Some(t) => format!("asks level {need}; {t}"),
                            None => format!("asks level {need}"),
                        }
                    }
                    None => p.to_string(),
                }
            })
            .collect();
        // (Watch 185, a phone: "a dust devil hunts there; hunts until dusk" on one
        // door's button.) One hunting, said once.
        let mut note = note;
        if let (Some(i), Some(j)) = (
            note.iter().position(|p| p.ends_with(" hunts there")),
            note.iter().position(|p| p.starts_with("hunts until ")),
        ) {
            let until = note[j].trim_start_matches("hunts ").to_string();
            note[i] = format!("{} {until}", note[i]);
            note.remove(j);
        }
        if !note.is_empty() {
            notes.push((via.to_string(), note.join("; ")));
        }
    }
    // The sentence, its full stop, and the space that set it off.
    let mut to = end + 1;
    let mut at = start;
    if text[to..].starts_with(' ') {
        to += 1;
    } else if text[..at].ends_with(' ') {
        at -= 1;
    }
    Some((at..to, notes))
}

/// What a phone is sent beside a reply that had the room's doors in it: the room,
/// and what each door warned of.
pub fn doors(world: &crate::world::World, actor: &str, text: &str) -> Option<serde_json::Value> {
    let (_, notes) = exits(text)?;
    let f = super::find_citizen(world, actor)?;
    let room = super::rooms::room_of(world, f.citizen)?;
    let notes: serde_json::Map<String, serde_json::Value> = notes
        .into_iter()
        .map(|(via, note)| (via, serde_json::Value::String(note)))
        .collect();
    Some(serde_json::json!({ "room": super::door::room_name(world, room), "notes": notes }))
}

/// What of a room's page stays on a phone's arrival: the water, a fall, a cost, a
/// wound. (David's rule: "a price or a fall is never folded".)
const STAYS: &[&str] = &[
    "The water is ",
    "a fall",
    "fell you",
    "fells you",
    "costs you",
    "cost you",
    "You are hurt",
];

/// D203 a (David, 12-28): "on a phone an arrival is the room's name, 'For you,
/// now' and what changed, with everything else of the room on Look". Watch 179,
/// three phones: an arrival in a full room was seven and eight pages of a phone's
/// reading window. The room's page runs from its Exits sentence to the end of
/// that line: the doors are on their buttons (D200 b), and the rest is on `look`,
/// but for what [`STAYS`]. A room not seen this visit says that `look` has more.
fn arrival(s: &str, whole: &str) -> String {
    let Some((r, _)) = exits(s) else {
        return now_first(s);
    };
    let line_end = s[r.end..].find('\n').map(|i| r.end + i).unwrap_or(s.len());
    let page = &s[r.end..line_end];
    let mut kept: Vec<String> = super::short::sentences(page)
        .into_iter()
        .filter(|x| STAYS.iter().any(|k| x.contains(k)))
        .map(|x| {
            x.trim()
                .replace([super::called::FOLD, super::called::UNFOLD], "")
        })
        .collect();
    let dropped = super::short::sentences(page).len() > kept.len();
    if dropped && !whole.contains("as you left it") {
        kept.push("(`look` has the rest of the room.)".to_string());
    }
    let head = &s[..r.start];
    let tail = &s[line_end..];
    let out = if kept.is_empty() {
        // The line is gone, and the blank line that set it off.
        format!("{}{}", head.trim_end_matches(['\n', ' ']), tail)
    } else {
        format!("{head}{}{tail}", kept.join(" "))
    };
    now_first(&out)
}

/// D204 c (David, 12-28): "put 'For you, now' first in an arrival, above the
/// room's name". Watch 180, a phone: three lines to read in under the picture, a
/// new room's own sentence filling them, and whether the room was safe a page
/// down: "safe without scrolling: 9 rooms of 18". A reply that opens IN SHORT
/// keeps that line first (the page folds the rest under it, and keeps a fall in
/// view).
fn now_first(s: &str) -> String {
    if s.starts_with("IN SHORT: ") {
        return s.to_string();
    }
    let lines: Vec<&str> = s.split('\n').collect();
    let Some(i) = lines.iter().position(|l| l.starts_with("For you, now: ")) else {
        return s.to_string();
    };
    if i == 0 {
        return s.to_string();
    }
    let mut out: Vec<&str> = Vec::with_capacity(lines.len());
    out.push(lines[i]);
    out.extend(
        lines
            .iter()
            .enumerate()
            .filter(|(k, _)| *k != i)
            .map(|(_, l)| *l),
    );
    out.join("\n")
}

/// `ladder` on a phone: the count, the errands open now, and when it opens again.
/// (It was 860 words: every door of the world, done, open and ahead.)
fn ladder(text: &str, whole: &str) -> Option<String> {
    let head = text.lines().next()?;
    let head = &head[..head.find(" ahead.").map(|i| i + 7)?];
    let open: Vec<String> = text
        .lines()
        .filter(|l| l.contains("(OPEN to you"))
        .map(|l| {
            let l = l
                .trim()
                .replace(" (OPEN to you)", "")
                .replace("(OPEN to you: ", "(");
            l.split_whitespace().collect::<Vec<_>>().join(" ")
        })
        .collect();
    // (The clock is in an aside a phone is not sent.)
    let again = whole
        .find("opens again at midnight UTC, with the slips: in ")
        .and_then(|i| {
            let t = &whole[i + 48..];
            t.find(".)")
                .map(|e| format!(" It opens again at midnight UTC, in {}.", &t[..e]))
        })
        .unwrap_or_default();
    // (Watch 179, a first-timer and an editor: "0 done today, 0 open to you, 49
    // ahead... It opens again at midnight" meant nothing to a name with nothing
    // done.) When it opens again is said once something has been done.
    let again = if head.contains(": 0 done today") {
        String::new()
    } else {
        again
    };
    // (Watch 197, an errand-runner: "4 to fell", "none listed"; and at level
    // 227 with 22 done, "None is open to you yet".) The errands open to a name
    // that it is no match for as it stands are listed too, as what they are.
    let waits: Vec<String> = text
        .lines()
        .filter(|l| l.contains("(open to you, but "))
        .map(|l| {
            l.trim()
                .replace("(open to you, but ", "(")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    let waits = if waits.is_empty() {
        String::new()
    } else {
        format!(
            "\nOpen, and not for you as you stand:\n{}",
            waits.join("\n")
        )
    };
    if open.is_empty() && !head.contains(": 0 done today") {
        return Some(format!(
            "{head} None is yours to do just now.{waits}\n(A teller's are on `ladder tell`.{again})"
        ));
    }
    Some(if open.is_empty() {
        let next = text
            .lines()
            .find(|l| l.trim_end().ends_with("(ahead)"))
            .map(|l| {
                let l = l.trim().trim_end_matches(" (ahead)");
                let l = l.split_whitespace().collect::<Vec<_>>().join(" ");
                match l.split_once(' ') {
                    Some((level, errand)) => {
                        format!(" The nearest opens at level {level}: {errand}.")
                    }
                    None => String::new(),
                }
            })
            .unwrap_or_default();
        let at = head.split(':').next().unwrap_or("The ladder");
        // (Watch 188, a writer on a phone: "None is open to you yet. The nearest
        // opens at level 50: fell a hollow", "a teller has no errands"; she typed
        // `ladder tell` "from outside knowledge".)
        let (tl, tw) = super::ladder::first_tell();
        format!("{at}: errands that pay, each once a day, by the level a door asks. None is open to you yet.{next} A teller's first opens at level {tl:.0}: {tw} (`ladder tell` lists a teller's fourteen).{again}")
    } else {
        format!(
            "{head} Open to you (the door's level, then the errand):\n{}{waits}\n(`where <kind>` gives the way.{again})",
            open.join("\n")
        )
    })
}

/// A list of memories on a phone: its first [`ROWS`] rows, and how many more.
fn rows(text: &str) -> String {
    let is_row = |l: &str| l.starts_with("  ") && l.contains(" vividity ");
    let n = text.lines().filter(|l| is_row(l)).count();
    if n <= ROWS + 2 {
        return text.to_string();
    }
    let mut seen = 0;
    let mut out: Vec<String> = Vec::new();
    for l in text.lines() {
        if is_row(l) {
            seen += 1;
            if seen == ROWS + 1 {
                out.push(format!("({} more, smaller each.)", n - ROWS));
            }
            if seen > ROWS {
                continue;
            }
        }
        out.push(l.to_string());
    }
    out.join("\n")
}

/// `text` with each stretch from `from` to the next `to` (on the same line, and
/// not far off) replaced by `with`.
fn span(text: &str, from: &str, to: &str, with: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(a) = rest.find(from) {
        let after = &rest[a + from.len()..];
        let Some(z) = after
            .find(to)
            .filter(|z| *z < 400 && !after[..*z].contains('\n'))
        else {
            out.push_str(&rest[..a + from.len()]);
            rest = after;
            continue;
        };
        out.push_str(&rest[..a]);
        out.push_str(with);
        rest = &after[z + to.len()..];
    }
    out.push_str(rest);
    out
}

/// `text` without each ", vividity 0.29" (a kill's line; a list's rows keep theirs).
fn without_vividity(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(a) = rest.find(", vividity ") {
        out.push_str(&rest[..a]);
        let t = &rest[a + 11..];
        let bytes = t.as_bytes();
        let mut n = 0;
        while n < bytes.len()
            && (bytes[n].is_ascii_digit()
                || (bytes[n] == b'.' && bytes.get(n + 1).is_some_and(|b| b.is_ascii_digit())))
        {
            n += 1;
        }
        if n == 0 {
            out.push_str(", vividity ");
        }
        rest = &t[n..];
    }
    out.push_str(rest);
    out
}

/// The reply as a phone is sent it.
pub fn trim(text: &str) -> String {
    let mut s = asides(text);
    for d in DROPPED {
        s = s.replace(d, "");
    }
    s = between(&s, " The way back is `", "` (`out` goes back too).");
    s = between(&s, " Here: ", "everyone's.)");
    s = between(
        &s,
        ", and once a fight is on it lands one when struck and one every ",
        " besides",
    );
    s = s.replace("Sized up, as you stand now: ", "Sized up: ");
    s = s.replace("Sized up, as the fight stands: ", "Sized up: ");
    s = s.replace(", misses counted", "");
    for (from, to) in SWAPPED {
        s = s.replace(from, to);
    }
    for (from, to, with) in SPANS {
        s = span(&s, from, to, with);
    }
    s = without_vividity(&s);
    if UNSAID.iter().any(|u| s.contains(u)) {
        s = super::short::sentences(&s)
            .into_iter()
            .filter(|x| !UNSAID.iter().any(|u| x.contains(u)))
            .collect();
    }
    walk(&s)
}

/// `text` without each stretch that begins with `from` and ends with `to`.
fn between(text: &str, from: &str, to: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(a) = rest.find(from) {
        let Some(z) = rest[a + from.len()..].find(to) else {
            break;
        };
        out.push_str(&rest[..a]);
        rest = &rest[a + from.len() + z + to.len()..];
    }
    out.push_str(rest);
    out
}

/// "You walk by out (Mudroom), then east (Threshold), to the Undertow." as
/// "You walk 2 steps to the Undertow."
fn walk(text: &str) -> String {
    let Some(rest) = text.strip_prefix("You walk by ") else {
        return text.to_string();
    };
    let Some(to) = rest.find(", to ") else {
        return text.to_string();
    };
    let Some(end) = rest[to..].find(". ").map(|e| to + e) else {
        return text.to_string();
    };
    let doors = rest[..to].matches(", then ").count() + 1;
    if doors < 2 {
        return text.to_string();
    }
    format!(
        "You walk {doors} steps to {}.{}",
        &rest[to + 5..end],
        &rest[end + 1..]
    )
}

/// `text` without its long asides: each stretch in parentheses, counted from the
/// outermost, of [`ASIDE`] letters or more and carrying none of [`KEPT`].
fn asides(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut i = 0;
    while i < chars.len() {
        let (at, c) = chars[i];
        if c != '(' {
            out.push(c);
            i += 1;
            continue;
        }
        // Its matching close, by depth; a line's end or an unclosed one ends the hunt.
        let mut depth = 0usize;
        let mut close = None;
        for (j, &(_, d)) in chars.iter().enumerate().skip(i) {
            match d {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        close = Some(j);
                        break;
                    }
                }
                '\n' => break,
                _ => {}
            }
        }
        let Some(j) = close else {
            out.push(c);
            i += 1;
            continue;
        };
        let end = chars[j].0 + 1;
        let whole = &text[at..end];
        if whole.chars().count() >= ASIDE && !KEPT.iter().any(|k| whole.contains(k)) {
            // The space before it goes with it; a line that was only the aside is
            // left empty and falls away below.
            if out.ends_with(' ') {
                out.pop();
            }
        } else {
            out.push_str(whole);
        }
        i = j + 1;
    }
    out.lines()
        .filter(|l| !l.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_aside_goes_and_a_price_stays() {
        let kill = "You remember it: a memory, flint, worth 15.0 XP (by the Conclave's statute on kills (`statutes`) a name is paid in full for 20 kills an hour, and half for any past that), vividity 0.20.";
        assert_eq!(
            trim(kill),
            "You remember it: a memory, flint, worth 15.0 XP."
        );
        let sized = "Sized up, as you stand now: a hollow falls in about 3 of your blows, misses counted; you fall in about 10 of its, and once a fight is on it lands one when struck and one every 10 seconds besides (yours, unless something joins in; if it went wrong, a fall would take about 35 XP).";
        assert_eq!(
            trim(sized),
            "Sized up: a hollow falls in about 3 of your blows; you fall in about 10 of its (yours; a fall would take about 35 XP)."
        );
        let once = "(Said once: you hold level 36. Until level 100 a new name is not struck first; at 100 that ends, for good.)";
        assert_eq!(trim(once), once);
        let short = "worth 10 to you (15 before the rate sizes it)";
        assert_eq!(trim(short), short);
    }

    #[test]
    fn an_arrival_is_its_room_and_what_it_means() {
        let arrive = "You walk by out (Mudroom), then east (Threshold), then dive, to the Undertow. The Undertow. A current.\nExits: west (Cistern). Here: sly hollow, wary hollow. (`look hollow` has one's figures; `look them`, everyone's.) No other citizen is here. The way back is `surface` (`out` goes back too). (`look` has the rest of the page.)";
        assert_eq!(
            trim(arrive),
            "You walk 3 steps to the Undertow. The Undertow. A current.\nExits: west (Cistern)."
        );
        let one = "You go east. The Reading Pool.";
        assert_eq!(trim(one), one);
    }

    /// (David, 12-27: "we need to continue to reduce the word count on the phone
    /// version".) What three phones were sent most often, said short; and every
    /// figure, price and fall still there.
    #[test]
    fn a_blow_and_a_kill_are_said_short_and_keep_their_figures() {
        let blow = "You close with it, from C3 to D2. The hollow is known to you (4 in your book): your strikes land surer. You hit the bright hollow for 12. The bright hollow (7 left) hits you for 2: 37 → 35 of 44; your small buckler, square to it, turned a quarter of that and a point more, as it does of a fight's first blow (from a diagonal it turns only the point); it draws back: its next blow is a heavy one (up to 10), and the one after it light. It reaches only the cells beside it: `step away` (to B3) and it finds no one.";
        assert_eq!(
            trim(blow),
            "You close in, to D2. You hit the bright hollow for 12. The bright hollow (7 left) hits you for 2: 37 → 35 of 44; your buckler turned a quarter and a point; it draws back: its next blow is a heavy one (up to 10), and the one after it light."
        );
        let opens = "The sly wisp answers each move you make with one of its own, and waits while you think. A read is free. `retreat` ends it.";
        assert_eq!(
            trim(opens),
            "The sly wisp answers each move you make with one of its own, and waits while you think."
        );
        let kill = "The hermit comes apart. You remember it: a memory, cowslip, worth 6.0 XP (the first hermit you have felled: the first of each kind is paid twice over, once: 6.0, where your level sizes it to 3.0; it is your 20th kind), vividity 0.73, halves every 2h 17m. Won out of doors by night, it is the more vivid for it (0.50 to 0.73). The Conclave's statute pays you 10 more kills an hour in full. That was an errand of the Wrack Line (a door for level 150): 8 XP more, whole and not sized to your level, once a day. It leaves a hermit's shell behind (item-412): `take hermit's shell` picks it up.";
        assert_eq!(
            trim(kill),
            "The hermit comes apart. You remember it: a memory, cowslip, worth 6.0 XP (the first hermit you have felled: the first of each kind is paid twice over, once: 6.0, where your level sizes it to 3.0), halves every 2h 17m. That was an errand of the Wrack Line (a door for level 150): 8 XP more. It leaves a hermit's shell behind (item-412)."
        );
        assert_eq!(
            trim("The wisp comes apart. It leaves a wisp ember behind: `take wisp ember` picks it up."),
            "The wisp comes apart. It leaves a wisp ember behind."
        );
        assert_eq!(
            trim("It leaves rag thread behind (pale): `take rag thread` picks it up."),
            "It leaves rag thread behind (pale)."
        );
    }

    #[test]
    fn an_arrival_is_said_short_and_a_fall_is_never_folded() {
        let arrive = "You go west. 2 drowned have seen you. Their first blows are 12 seconds off or more: attack first, or leave before it lands. `travel` leaves by the door you name; `retreat` leaves by a door the dice pick. Once the first blow lands, only `retreat` leaves, and a read is free. The Cistern, not as you left it: a silverfish is here now (`look` has the page).\nFor you, now: Sized up: 2 hunt here (2 drowned), and come one after another. Together they fall in about 8 of your blows; you fall in about 7 of theirs (not yours as you stand: felling them all costs you about 48 hit points, and you have 39; a fall here would take about 21 XP of the 134 you hold, and wake you at your door shaken). Once one has seen you, every move you make in the room is answered by one of theirs (a read is free).\nExits: east (Undertow), up (Cistern Stair). On the ground: 6 things (`look` lists them). You are hurt (17 of 36): `rest` mends it, where nothing hunts you. A reference slip is pinned here (`read slip`). Remembered here: Pnverify, Gnredpollz (passing). Said here lately: Gnredpollz: \"one more\".";
        let short = trim_for("travel", arrive);
        assert_eq!(
            short,
            "For you, now: Sized up: 2 hunt here (2 drowned), and come one after another. Together they fall in about 8 of your blows; you fall in about 7 of theirs (not yours as you stand: felling them all costs you about 48 hit points, and you have 39; a fall here would take about 21 XP of the 134 you hold, and wake you at your door shaken).\nYou go west. 2 drowned have seen you. Their first blows are 12 seconds off or more: attack first, or leave before it lands. After a blow lands only `retreat` leaves, by a door the dice pick. The Cistern, not as you left it: a silverfish is here now (`look` has the page).\nYou are hurt (17 of 36)."
        );
        // The room's own page keeps who was here and what was said.
        assert!(trim_for("look", arrive).contains("Said here lately"));
        let known = "You go east. The Mudroom, as you left it (`look` has the page).\nFor you, now: Nothing hunts here. Sized up: a wisp falls in about 1 of your blows (your short sword lands one more in twenty); you fall in about 17 of its (yours, unless something joins in; if it went wrong, a fall would take about 56 XP).";
        assert_eq!(
            trim_for("travel", known),
            "For you, now: Nothing hunts here. Sized up: a wisp falls in about 1 of your blows; you fall in about 17 of its (yours; a fall would take about 56 XP).\nYou go east. The Mudroom."
        );
    }

    /// D200 b (David, 12-28): the Exits sentence is not sent to a phone; what
    /// each door warned of goes beside the reply, for the door's button.
    #[test]
    fn the_exits_sentence_goes_and_its_warnings_are_kept_for_the_buttons() {
        let arrive = "You go east. The Threshold.\nFor you, now: Nothing hunts here.\nExits: north (Lantern Row: read and tell), east (Fogbank: fight; hunts until dawn, 1h 59m), west (Mudroom: dig), up (Stair; for level 120 or so, and yours is 60: short of it), keep (Ruffs Nook; dug by Pnruffzz, 40% left), down. On the ground: 2 things (`look` lists them).";
        let (_, notes) = exits(arrive).expect("an Exits sentence");
        assert_eq!(
            notes,
            vec![
                ("north".to_string(), "read and tell".to_string()),
                ("east".to_string(), "fight; hunts until dawn".to_string()),
                ("west".to_string(), "dig".to_string()),
                ("up".to_string(), "asks level 120".to_string()),
            ]
        );
        assert_eq!(
            trim_for("travel", arrive),
            "For you, now: Nothing hunts here.\nYou go east. The Threshold.\n(`look` has the rest of the room.)"
        );
        // The room's own page keeps them, and a refusal that names the doors.
        assert!(trim_for("look", arrive).contains("Exits: north (Lantern Row: read and tell)"));
        // The sentence last in its line, and one with nothing after a door's word.
        assert_eq!(
            trim_for("travel", "You go up. The Stair. Exits: down.\nA slip."),
            "You go up. The Stair.\nA slip."
        );
        // (Watch 179: a level on a button went stale.) What the door asks, and
        // what hunts behind it; and water.
        let (_, notes) = exits("Exits: dive (Undertow; for level 120 or so, and yours is 130: enough, and a drowned hunts there; under water now), keep (Cellar; for level 50 or so, and yours is 60: enough, though what hunts there is not yours as you stand).").unwrap();
        assert_eq!(
            notes,
            vec![
                (
                    "dive".to_string(),
                    "asks level 120; a drowned hunts there; under water now".to_string()
                ),
                (
                    "keep".to_string(),
                    "asks level 50; what hunts there is not yours as you stand".to_string()
                ),
            ]
        );
        assert!(exits("There are no exits here").is_none());
    }

    /// D203 a (David, 12-28): a phone's arrival is the room's name, "For you,
    /// now" and what changed; the room's page is on `look`, but for the water, a
    /// fall, a cost and a wound.
    #[test]
    fn a_phones_arrival_is_its_name_what_it_means_and_what_changed() {
        let full = "You go north. Lantern Row. A row of lamps, lit by nobody.\n\nFor you, now: Nothing hunts here.\n\nExits: south (Threshold), east (Stacks: read and tell). On the ground: 3 things (`look` lists them). Here: Lorrin the mothwing, tinker. The Docent, Hollis Quire, is here: a stooped figure with ink to the elbows. A bell hangs in the works on two ropes, hung for two ringers. The water is at the sill, and coming in. Lorrin wants a story about \"a key\" (From you: double: 3).\nAn errand of Lantern Row is open to you.";
        assert_eq!(
            trim_for("travel", full),
            "For you, now: Nothing hunts here.\nYou go north. Lantern Row. A row of lamps, lit by nobody.\nThe water is at the sill, and coming in. (`look` has the rest of the room.)\nAn errand of Lantern Row is open to you."
        );
        // A room found as it was: its name, and what it means.
        let known = "You go south. The Threshold, as you left it (`look` has the page).\n\nFor you, now: Nothing hunts here.\n\nExits: north (Lantern Row). Here: tinker. A slip is pinned here (`read slip`).";
        assert_eq!(
            trim_for("travel", known),
            "For you, now: Nothing hunts here.\nYou go south. The Threshold."
        );
        // One that changed says what, and that `look` has the page.
        let changed = "You go south. The Threshold, not as you left it: a census taker is here now (`look` has the page).\n\nExits: north (Lantern Row). Here: tinker, census taker.";
        assert_eq!(
            trim_for("travel", changed),
            "You go south. The Threshold, not as you left it: a census taker is here now (`look` has the page)."
        );
        // D204 c: "For you, now" is first, above the way in and the room's name;
        // a reply that opens IN SHORT keeps that line first.
        assert!(trim_for("travel", full)
            .starts_with("For you, now: Nothing hunts here.\nYou go north. Lantern Row."));
        let fled = "IN SHORT: Out of the fight, by the north door, to the Shallows.\nYou retreat.\nFor you, now: Nothing hunts here.";
        assert_eq!(trim_for("retreat", fled), fled);
        // `look` is the page, whole.
        assert!(trim_for("look", full).contains("A bell hangs in the works"));
    }

    #[test]
    fn a_long_list_is_what_is_open_and_what_is_largest() {
        let ladder = "The ladder, at level 171: 6 done today, 2 open to you, 27 ahead. Each door has two errands, a teller has fourteen more (`ladder tell` is those alone), and each pays once a day, whole and not sized to your level; `where <kind>` gives the way.\n  50  The Shallows: fell a hollow in the Shallows, 4 XP (OPEN to you)\n  50  The Cistern Stair: fell a dust devil in the Cistern Stair, 4 XP (done today)\n 250  The Ossuary: fell a revenant in the Ossuary, 12 XP (ahead)\n(A memory earned comes smaller the higher you stand, `help level`: the errands are what a level is for. A level fades overnight, and the ladder opens again at midnight UTC, with the slips: in 6h 37m.)\nThe teller's errands, to any listener:\n  75  The Stile: tell five things that pay, 4 XP (OPEN to you: 2 of 5 so far)\n 125  The Hollow Way: win a flyting, 6 XP (ahead)\nThe teller's ladder, which does not fade: you have told 3 things that paid.";
        assert_eq!(
            trim_for("ladder", ladder),
            "The ladder, at level 171: 6 done today, 2 open to you, 27 ahead. Open to you (the door's level, then the errand):\n50 The Shallows: fell a hollow in the Shallows, 4 XP\n75 The Stile: tell five things that pay, 4 XP (2 of 5 so far)\n(`where <kind>` gives the way. It opens again at midnight UTC, in 6h 37m.)"
        );
        let new = "The ladder, at level 21: 0 done today, 0 open to you, 49 ahead. Each door has two errands.\n  50  The Shallows: fell a hollow in the Shallows, 4 XP (ahead)\n  75  The Stile: fell a sigh in the Sighing Meadow, 4 XP (ahead)\n(A level fades overnight, and the ladder opens again at midnight UTC, with the slips: in 18h 35m.)";
        assert_eq!(
            trim_for("ladder", new),
            format!(
                "The ladder, at level 21: errands that pay, each once a day, by the level a door asks. None is open to you yet. The nearest opens at level 50: The Shallows: fell a hollow in the Shallows, 4 XP. A teller's first opens at level {:.0}: {} (`ladder tell` lists a teller's fourteen).",
                crate::disremembered::ladder::first_tell().0,
                crate::disremembered::ladder::first_tell().1
            )
        );
        let mut chunks = String::from("Level 167.87, attack 9\n");
        for i in 0..20 {
            chunks.push_str(&format!(
                "  word-{i} hollow  5.{i:02} of 6.00  vividity 0.35 halves every 1h 21m\n"
            ));
        }
        chunks.push_str("Sum: 100.");
        let short = trim_for("chunks", &chunks);
        assert_eq!(
            short.lines().filter(|l| l.contains(" vividity ")).count(),
            12
        );
        assert!(short.contains("(8 more, smaller each.)"));
        assert!(short.ends_with("Sum: 100."));
        let kept = "What does fade: your level. And one thing is kept for you without your asking: when you go quiet, parsley, the best memory of this visit, will be put on your shelf, worth 12 now and about 3 at this hour tomorrow (left out it would be about 0); it comes back to your memories with your first command on return.";
        assert_eq!(
            trim_for("waiting", kept),
            "What does fade: your level. Kept while you are away, and back among your memories at your first word: parsley, worth 12 now and about 3 at this hour tomorrow."
        );
        // A short list is left alone.
        let few = "Level 3\n  peat wisp  1.00 of 1.00  vividity 0.35 halves every 1h";
        assert_eq!(trim_for("chunks", few), few);
    }
}
