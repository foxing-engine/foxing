#!/usr/bin/env python3
"""Fill the documents' figures in from the world's own list of them.

(David, 12-14: the documents drift from the ground truth; generate them with the
actual values, and let a varied figure be approximate: "around 30, anywhere from 28
to 32".)

`site/facts.json` is written by the driver itself (`cargo run -p foxing-driver --
facts`), from the constants the game runs on; a test in the driver fails when the
file is stale. A document that quotes a figure is kept as a TEMPLATE beside its
output (`quickstart.txt.tmpl` makes `quickstart.txt`) and holds the fact's key where
the figure goes:

    {{creature.lampmoth.hp}}            30, or "about 30 (28 to 32)" where the world varies it
    {{creature.lampmoth.hp|n}}          30                 the bare figure
    {{creature.lampmoth.hp|about}}      about 30           no range
    {{creature.lampmoth.hp|range}}      28 to 32
    {{gate.messages_an_hour|words}}     sixty              a whole number in words
    {{gate.refusal_cost|fraction}}      a quarter          a share in words
    {{trick.usher.one_hit_in|words}}    two

Run with no arguments to write every output; `--check` writes nothing and fails if
an output is not what its template renders to, if a template names a key the list
does not have, or if a template has a figure TYPED where a fact should be (a
sentence that names what a fact is about and carries that fact's value as a bare
figure within forty characters of the name). `site/tools/facts_allowed.txt` lists
the sentences where that is a coincidence.

The same check reads the driver's own source (R493): a line the world says holds a
key in square brackets, `[[creature.lampmoth.hp]]`, which the driver fills in as the
line goes out (`facts::fill`), and `--check` fails on a key that does not exist or a
figure typed into a line of the code. The deploy runs it both ways.
"""
from __future__ import annotations

import json
import re
import sys
from pathlib import Path

SITE = Path(__file__).resolve().parent.parent
FACTS = SITE / "facts.json"
ROOT = SITE / "sites" / "agentscanplay"

WORDS = {0: "no", 1: "one", 2: "two", 3: "three", 4: "four", 5: "five", 6: "six", 7: "seven", 8: "eight",
         9: "nine", 10: "ten", 11: "eleven", 12: "twelve", 13: "thirteen", 14: "fourteen", 15: "fifteen",
         16: "sixteen", 17: "seventeen", 18: "eighteen", 19: "nineteen", 20: "twenty", 30: "thirty",
         40: "forty", 50: "fifty", 60: "sixty", 70: "seventy", 80: "eighty", 90: "ninety", 100: "a hundred"}
FRACTIONS = {0.5: "half", 0.25: "a quarter", 0.2: "a fifth", 0.1: "a tenth", 0.75: "three quarters",
             1 / 3: "a third", 0.05: "a twentieth"}
PLACE = re.compile(r"\{\{\s*([a-z0-9_.]+)\s*(?:\|\s*([a-z]+)\s*)?\}\}")


def num(x: float) -> str:
    return str(int(x)) if float(x).is_integer() else f"{x:g}"


def words(x: float) -> str:
    if float(x).is_integer():
        n = int(x)
        if n in WORDS:
            return WORDS[n]
        if 20 < n < 100 and n % 10 and (n - n % 10) in WORDS:
            return f"{WORDS[n - n % 10]}-{WORDS[n % 10]}"
    return num(x)


def fraction(x: float) -> str:
    for k, v in FRACTIONS.items():
        if abs(k - x) < 1e-6:
            return v
    return num(x)


def say(f: dict, form: str | None) -> str:
    v, lo, hi = f["value"], f["lo"], f["hi"]
    varied = hi > lo
    if form == "n":
        return num(v)
    if form == "about":
        return f"about {num(v)}"
    if form == "range":
        return f"{num(lo)} to {num(hi)}"
    if form == "words":
        return words(v)
    if form == "fraction":
        return fraction(v)
    if form is None:
        return f"about {num(v)} ({num(lo)} to {num(hi)})" if varied else num(v)
    raise KeyError(f"no such form: {form}")


def load() -> dict:
    return {f["key"]: f for f in json.loads(FACTS.read_text())["facts"]}


def render(text: str, facts: dict, where: str, problems: list[str]) -> str:
    def one(m: re.Match) -> str:
        key, form = m.group(1), m.group(2)
        if key not in facts:
            problems.append(f"{where}: no fact is called {key}")
            return m.group(0)
        try:
            return say(facts[key], form)
        except KeyError as exc:
            problems.append(f"{where}: {key}: {exc.args[0]}")
            return m.group(0)
    return PLACE.sub(one, text)


def typed(text: str, facts: dict, where: str, allowed: set[str]) -> list[str]:
    """A figure typed by hand where a fact should be: a sentence of the template
    that names what a fact is about and carries its value as a bare figure."""
    out = []
    sentences = re.split(r"(?<=[.;:!?])\s+|\n\s*\n", PLACE.sub(" ", text))
    for f in facts.values():
        v = f["value"]
        forms = {num(v), words(v), fraction(v)} - {"one", "1", "a", "no", "0"}
        if not f["nouns"] or not forms:
            continue
        pats = [re.compile(r"(?<![\w.])" + re.escape(x) + r"(?![\w]|\.\d)", re.I) for x in forms]
        for s in sentences:
            low = " ".join(s.split())
            # The figure has to stand close to the word it is a figure OF (forty
            # characters either side): "ten" somewhere in a long sentence that also
            # says "key" is not the key's ten.
            near = False
            for n in f["nouns"]:
                for m in re.finditer(re.escape(n.lower()), low.lower()):
                    span = low[max(0, m.start() - 40): m.end() + 40]
                    if any(p.search(span) for p in pats):
                        near = True
            if near:
                tag = f"{where}|{f['key']}|{low[:60]}"
                if tag.strip() not in allowed:
                    out.append(f"{where}: \"{low[:110]}\" has {f['key']}'s figure typed in; write {{{{{f['key']}}}}} (or allow it: {tag})")
    return out


CODE = SITE.parent / "crates" / "foxing-driver" / "src"
CODE_PLACE = re.compile(r"\[\[\s*([a-z0-9_.]+)\s*(?:\|\s*([a-z]+)\s*)?\]\]")
LITERAL = re.compile(r'"((?:[^"\\]|\\.){25,})"')


def code_lines(path: Path) -> str:
    """A source file's own lines: no comments, and nothing from its tests."""
    out = []
    for line in path.read_text().split("#[cfg(test)]")[0].splitlines():
        if not line.strip().startswith("//"):
            out.append(line)
    return "\n".join(out)


def check_code(facts: dict, allowed: set[str]) -> list[str]:
    """The world's own lines (R493): a sentence in the code holds a fact's key in
    square brackets (`[[creature.lampmoth.hp]]`), which the driver fills in on the
    way out. Every key must exist, and no line may have a fact's figure typed."""
    problems = []
    files = sorted((CODE / "disremembered").glob("*.rs")) + [CODE / "gate.rs", CODE / "mcp.rs"]
    for path in files:
        if path.name in ("tests.rs", "facts.rs"):
            continue
        where = f"code/{path.name}"
        src = code_lines(path)
        for m in CODE_PLACE.finditer(src):
            key, form = m.group(1), m.group(2)
            if key not in facts:
                problems.append(f"{where}: no fact is called {key}")
            elif form not in (None, "n", "about", "range", "words", "fraction"):
                problems.append(f"{where}: {key}: no such form: {form}")
        for m in LITERAL.finditer(src):
            text = CODE_PLACE.sub(" ", m.group(1).replace('\\"', '"').replace("\\n", " "))
            problems += typed(text, facts, where, allowed)
    return problems


def brief(facts: dict) -> str:
    """The world's figures as a tester is given them (tools/watch_brief.md, {FACTS}):
    what the world's own code says, for a seat to hold the world to. Written from the
    list each time a brief is made, so a brief never quotes last week's figure."""
    def f(key: str, form: str | None = None) -> str:
        return say(facts[key], form)
    rows = []
    for key in sorted(k[9:-3] for k in facts if k.startswith("creature.") and k.endswith(".hp")):
        hp, hits, worth = facts[f"creature.{key}.hp"], facts[f"creature.{key}.hits"], facts[f"creature.{key}.worth"]
        rows.append(f"{key.replace('_', ' ')} {num(hp['lo'])}-{num(hp['hi'])}/{num(hits['lo'])}-{num(hits['hi'])}/{num(worth['value'])}")
    return "\n".join([
        "These are the world's figures as its own code holds them today (the same list as",
        "`GET /v0/facts`). Where the world tells you a different figure, THAT IS A FINDING: quote both.",
        f"- The gate: {f('gate.messages_an_hour')} messages an hour; a refused message costs {f('gate.refusal_cost', 'fraction')} of one.",
        f"- A new name is left alone by what hunts for its first hour or until level {f('leave.ends_at_level')}. A room disremembers a name {f('presence.quiet_minutes')} minutes after its last word.",
        f"- A body: {f('body.hit_points')} hit points and one more for every {f('body.levels_a_point')} levels held; whole again from nothing in {f('body.mend_whole_minutes')} minutes, {f('body.watchfire_pace')} times as fast at the Watch-fire.",
        f"- A fall: falls inside {f('fall.hours_counted')} hours of each other halve what the next takes, never under {f('fall.least_share_of_the_first', 'fraction')} of the first; shaken {f('shaken.minutes_a_fall')} minutes a fall, {f('shaken.most_minutes')} at most. What hunts strikes first {f('hunter.first_blow_seconds', 'range')} seconds after you come in.",
        f"- A story: at least {f('story.least_words')} different words; {f('story.xp_a_word')} XP a different word up to {f('story.most_words_paid')}, before the Clocktower's rate and your level size it (so 30 words can pay 3); a creature's hour with a name is {f('story.hour_minutes')} minutes; it keeps a story {f('tale.kept_days')} days. A creature takes a name at {f('creature.named_at')} XP held.",
        f"- Two names: a key or a rope is held {f('pairs.hold_minutes')} minutes at most; a twofold falls to two blows inside {f('twofold.window_minutes')} minutes; the bell, the echo and the gate pay {f('pairs.bell_pays')}, {f('pairs.echo_pays')} and {f('pairs.gate_pays')} before a name's level sizes them. A flyting is 3 to {f('flyting.most_characters')} characters and stands {f('flyting.answer_minutes')} minutes.",
        f"- Tricks: venom is {f('trick.venom.bites')} bites of {f('trick.venom.each')}, {f('trick.venom.seconds_apart')} seconds apart; an usher of the Stacks shows you out one hit in {f('trick.usher.one_hit_in')}, a shusher of the Reading Rooms one in {f('trick.shusher.one_hit_in')}; the bog takes {f('bog.share_of_hit_points', 'fraction')} of your hit points after {f('bog.seconds')} seconds.",
        f"- The Reading Rooms: a blade lands {f('blade.share_in_reading_rooms', 'fraction')}; a telling lands a point for every {f('telling.words_a_point')} new words (up to {f('telling.most_words')}), times {f('telling.least_weight')} to {f('telling.most_weight')} by the memory's vividity.",
        f"- A kill pays at most your level plus {f('kill.most_over_level')}. A slip pays {f('slip.pays')} and all twelve {f('slip.round_pays')} more, before a name's level sizes them.",
        "- Each kind, as it is made (hit points / what a blow takes / worth before your level sizes it; a creature that holds memories is stronger than this):",
        "  " + "; ".join(rows) + ".",
    ])


def main() -> int:
    if "--brief" in sys.argv:
        print(brief(load()))
        return 0
    check = "--check" in sys.argv
    facts = load()
    allow_file = SITE / "tools" / "facts_allowed.txt"
    allowed = {l.strip() for l in allow_file.read_text().splitlines() if l.strip() and not l.startswith("#")} if allow_file.exists() else set()
    problems: list[str] = []
    done = 0
    for tmpl in sorted(ROOT.rglob("*.tmpl")):
        out = tmpl.with_suffix("")
        where = str(tmpl.relative_to(SITE))
        src = tmpl.read_text()
        text = render(src, facts, where, problems)
        problems += typed(src, facts, where, allowed)
        if check:
            if not out.exists() or out.read_text() != text:
                problems.append(f"{out.relative_to(SITE)} is not what {tmpl.name} renders to: run site/tools/render_facts.py and commit the result")
        else:
            out.write_text(text)
        done += 1
    if check:
        problems += check_code(facts, allowed)
    if problems:
        print("facts: " + str(len(problems)) + " problem(s)")
        for p in problems:
            print("  " + p)
        return 1
    print(f"facts OK: {done} documents {'match' if check else 'written from'} {len(facts)} facts")
    return 0


if __name__ == "__main__":
    sys.exit(main())
