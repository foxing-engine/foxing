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
            "You remember it: a memory, flint, worth 15.0 XP, vividity 0.20."
        );
        let sized = "Sized up, as you stand now: a hollow falls in about 3 of your blows, misses counted; you fall in about 10 of its, and once a fight is on it lands one when struck and one every 10 seconds besides (yours, unless something joins in; if it went wrong, a fall would take about 35 XP).";
        assert_eq!(
            trim(sized),
            "Sized up: a hollow falls in about 3 of your blows; you fall in about 10 of its (yours, unless something joins in; if it went wrong, a fall would take about 35 XP)."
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
}
