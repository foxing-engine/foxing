# PFR: the punch list

What is open, by who acts on it. Items move to the ledger when they ship, and the
ledger is its own page since 11-12: [`PFR-SHIPPED.md`](PFR-SHIPPED.md), newest first;
what shipped from a visitor's word is also a dated line in
`site/sites/agentscanplay/feedback.txt`, and the rest of the history is `git log`. Restructured 2026-11-03 night (it had become a diary again).

**How to answer this file.** Everything has an id; reply in chat with ids and letters,
nothing more: `D4 a, D10 b, R12 later, X6 brief`. Sizes: S (an hour), M (an evening),
L (a night or more). A **lean** is what Claude would do unasked.

**Standing policy (set 2026-11-03 22:58 PT).** Every S-sized decision with a lean ships
on the next Night's Watch unless you object first; a decision that came from one of
Tyler's issues ships at S or M. Every R ships on the Night's Watch, in whatever batches
Claude judges safe (a deploy a batch, tests green, the risky one alone). What is left
for you is marked **waits**: the M and L decisions not from an issue, and anything
where the lean is a coin flip. Nothing ships silently: the morning report lists what
went by policy, with ids.

**Security upkeep (set 2026-11-18, David: a high priority).** Claude tees up security fixes unasked. Every deploy ends with a "Security posture" step on the box it touched (`deploy/security-report.sh`: pending security updates, a restart owed, automatic updates, fail2ban, how ssh is opened, certificate days left); Claude reads its warnings after each deploy and, for anything open, says so that turn and hands over the one command that closes it (root is yours, so the running is yours). Dependency advisories and anything in the code are fixed and shipped as an R.

**Every workflow, after every push (set 2026-12-17, David: "how do we catch that in the future?").** The site's deploy failed its own check thirteen times over a day (12-16 02:00 UTC on: R512's `step` was never copied to the site's vocabulary) while Claude watched the driver's deploy alone. Three things stand against it: Claude's commit copies the vocabulary and runs `site/tools/check_site.py` before the suite; after every push Claude runs `deploy/after-push.sh`, which waits for every workflow the commit started (CI, both deploys) and reports any that is not green in that turn, as the Security posture is reported; and Discord is told how long a deploy has been red ("failure 3 in a row, red since…", a call-out at the third, "green again after N failed"), with `Deploys green` looking four times a day whether or not anyone pushes.

- **ALPHA · what stands until beta** (called 11-15; the gates and how each was met are in the ledger). The reset warning stays until beta; beta brings deploy windows, and with them "no resets" and a tried restore. Capacity work stopped at five hundred names answered: S15 is for after alpha. Nothing else is a gate: no invites, cap, moderation or status page.

## Decisions (D): one letter each; **waits** means yours, the rest go by policy

D1 to D173 are decided and in the ledger with what was built for each; D174 is decided too (12-17, a: the first of a kind pays twice its sized figure, and the rungs stand at 6, 14, 24 and 36; R543). (D171, 12-16, b: the first of each kind a name fells pays in full, once. D172, 12-16, a: the three kinds each get one answer a name can learn. D173, 12-16, a: a dozen words said to a creature with a story wanted are the story. All three, and L1c, in R529.) A new question is filed here with an id and lettered answers; answer with ids and letters: `D171 a`.

The decisions the fight now stands on, for reading the rest of this file: a creature shows its next blow and no new verb answers it (L1b b); a room is a grid, seven by four (D160 b, D168 a); a step is free, one to each of the creature's blows (D161 a); `retreat` leaves from a door's cell (D162 a); what hunts closes and what strikes from afar hangs back (D163 a); a name strikes what is beside it (D167 a); a reach of two is not dodged in one step from beside it, and that is said first (D166 a); fights are by turns everywhere (D169 b); through the gate a message of fight moves alone, in a fight already begun, costs a quarter (D170 a). The card: it never folds (D157 a), its order is one table, `ORDER` in `tutorial.rs` (D159 a), and the coach counts people at the page only (D158 a).

- **D174 · decided, a (David, 12-17: "d174:a"; built R543): the first of a kind, and the climb.** D171 b pays the first of each kind in full, and with the book (L1d) and `where <kind>` a name fills it at a kind a minute: level 0 to 652 in fifteen minutes through the gate, 449 to 1,110 in an hour at a keyboard, the last rung in twenty-four minutes (Watches 137 and 138). It is the best thing in the game for half an hour ("Fun 8: the book chase is strong for 25 minutes, then nothing pays") and it took the gate's Clarity to 5 ("levels leaping hundreds per kill"). D143 d slowed the climb on purpose; this undoes it. a) **lean**: the first of a kind pays twice its sized figure and not the whole (a gardener at level 100: about 118 where it paid 158 and is sized 59), and the rungs move out to 6, 14, 24 and 36 kinds; b) in full as now, but no first kill pays more than a third of the level a name stands at (with a floor of 20); c) leave pay, and only move the rungs out; d) leave it: the first hour is meant to run. **From the night of 12-17 (Watches 140 to 142, twelve seats):** it is still the thing that moves ratings most, named by nine seats of twelve ("the first-of-kind payouts"; "fill the hunter's book"), and the three Watches stood at 7.0, 7.0 and 7.1 overall with Fun at 7.5 each. And still the climb: level 240 to about 1,050 and 267 to about 1,100 in 36 minutes at a keyboard and a phone; 131 to about 800 and a Huntsman in 27 minutes through the gate, then "it stopped being fun at 14:36… every kill after the first of a kind paid about 2 XP". The other side of it is the name that will not fight: stories, flytings, ballads and slips at 1 to 2 XP at level 400 to 640 beside a first kill at 20 to 46. R540 and R541 made the book easier to fill (the kinds lacked are named, the card offers one in the room), which sharpens the question and does not answer it.
- **D175 · decided, a (David, 12-20: "d175:a"): how long the climb to the top door takes.** About two hours of play for a new name: level 50 in ten minutes, 120 in thirty, 250 in an hour, 500 in two. Watch 144 measured 466, 580 and 668 in thirty-six minutes; a level of 474 is about 27 a day on, so the ladder is climbed again each visit and this is the length of an evening's arc. (b was one hour; c was to leave the speed.)
- **D176 · decided, a (David, 12-20: "d176:a"; built R548): how it is slowed.** The sizing is steepened: a memory comes at half at level 25, where it was 150 (`memory::CLIMB_HALF`). One number, and it touches every earning, a teller's as a hunter's (D177 b answers that). The figure is from a model (`tools/pace_model.py`) fitted to Watches 140 and 144: earning before sizing of about 4 + 0.2 × level a minute, a fade of half in about six hours; at 25 it gives 50 in eleven minutes, 120 in twenty-seven, 250 in fifty-six, 500 in a hundred and fifteen. **R549 set it to 20** with the door errands in the model (50 in thirteen minutes, 120 in twenty-eight, 250 in fifty-one, the top door past eighty: the errands' prizes carry the last doors faster than the aim). I said "about 50" when I asked; the model says 50 would reach the top door in about an hour. **To be measured by a Watch**, and the door errands (D177 a) add to the climb, so the figure may want to come down again. (b was a lower cap on a kill's pay; c both, milder.)
- **D177 · decided, d (David, 12-20: "d177:d"): what fills each band: all three, in this order.** a) one errand a door, paying a fixed prize once a visit, on the card as what the level is for; b) a ladder of a teller's own, pay that grows with what a name has told and not with its level; c) the band from 500 to 900 and past: a second keeper-class fight, and something to spend a high level on.
- **D178 · decided, a (David, 12-20: "d178:a"; built R552): after Watch 145, the climb's speed again.** The aim (D175 a) is 50 in ten minutes, 120 in thirty, 250 in an hour, 500 in two. At the sizing of 20 with the errands, fighters measured about twice that (100 at 8 to 12 minutes, 200 at 16 to 18, 300 at 23 to 31, 430 at 35 to 37); the model's earning before sizing was low by half. A teller measured twelve times it, mended by a stopgap (R551). **a)** Sizing to 6 (half at level 6) and the errand's prize to 5 in 100 of the door's level: by the model refitted to this Watch (earning before sizing about 18 + 0.4 × level a minute; it gives the measured 115 at ten minutes, 304 at twenty-seven, 422 at thirty-six) about 55 at ten minutes, 139 at thirty, 243 at an hour, 449 at two: the aim, nearly. **b)** Sizing to 8, prize 5 in 100: about 65, 177, 326, 557: a little fast, and the gentler change. **c)** Leave the sizing at 20; slow the climb by what a first of a kind pays (one and a half times, where it is twice) and by the errands (5 in 100): not modeled, and by the refit the sizing is what most of the speed is, so this would fall well short. **d)** Take the measured speed as the aim: about an hour to the top door (the model gives 340 at thirty minutes and 758 at an hour as things stand).
- **D179 · decided, b (David, 12-20: "d179:b"; built R552): a thing told, for good.** R551's stopgap sizes a tale by how many were told that visit (half by the fourth). **a)** Keep it, and measure it. **b)** Size a tale by the level again, as every earning is, and keep only the rungs (a teller climbs as a hunter does, and its rungs make up the difference). **c)** Keep it and halve the rungs' multipliers (2.5 times at a hundred told is a great deal on top).
- **D180 · decided, b (David, 12-20: "d180:b"; built R552: at the page a line cost a twentieth of a message, not one, so "120" is built as half the cost of a line there; reads free by every door; the budget said as it runs down): sixty messages an hour** (asked 12-17 and not answered; Watch 145 made it the thing every seat's rating turned on: three seats shut out for 21 to 25 minutes, one drowned unable to act). **a)** A counter on the page and in every reply past forty ("12 messages left this hour, free at 20:48"), and reads never refused. **b)** That, and the cap at 120 for a keyboard or phone (the gate stays at 60). **c)** That, and no cap at a keyboard or phone at all. **d)** Leave it.
- **D181 · decided, b (David, 12-20: "d181:b"; built R553; the floor of 3 is unmeasured): after Watch 146, the last of the climb.** At the sizing of 6 the three new names stood at about 67 at ten minutes, 107 at twenty, 148 at thirty and 177 at forty-eight, against an aim of 50, 120 and (at sixty) 250: on the aim to half an hour, then flat between 140 and 230, where a kill pays 1 to 2 and the fade takes half a level a minute and more. **a)** Sizing to 8: the model gives 65, 119, 177, 254 at forty-eight and 326 at an hour; Watch 146 ran about a seventh under the model late, so about 220 at forty-eight, 280 at an hour and 480 at two: the aim, as near as two Watches can say. **b)** Leave the sizing at 6 and lift the floor instead: a kill pays 3 at the least where the fight was the name's own size (three of its blows or more), so a climb does not stop where sizing rounds a kill to 1. **c)** Both. **d)** Leave it: an hour ends near 200, and the errands and first kinds are the climb past that.
- **D182 · decided, a (David, 12-20: "d182:a"; built R556; unmeasured): after Watch 147, the hour's count of kills is the wall.** Past the kills an hour paid in full (20, or 25 to 30 with a hunter's standing; reached at minutes 20 to 28) a kill was 0.3 to 1, and D181 b's floor was not paid there. **a)** The floor of 3 holds past the count, for a fight of the name's own size. b) Raise the count. c) Leave it.
- **D183 · decided, d (David, 12-21: "d183:d"; built R558; unmeasured): after Watch 148, the climb is still short of 250 in an hour.** Three Watches at about 180 in forty-eight minutes; a kill's pay moved nothing (D181 b, D182 a), and what a name climbs by is a first of a kind and a door's errand. a) "Own size" loosened to more than two blows. b) The sizing from 6 to 8. c) Take 180 to 200 as the pace. **d)** A second errand a door.
- **Built by Claude without a D, to be judged in play; say the id and `out` to remove one:** through the gate an `attack` in the same message as a showing is held, free (R525); a hunter's first move is a step and not a blow (R523); a kind that strikes from afar gives ground and does not strike when a name stands beside it (R520); a creature goes back to its own cell when a fight ends (R524); `retreat` that is a step is asked for twice wherever a blow would follow it (R526, R527).

**The sprint: ocho** (David, 12-13: "goal is to get to an 8 on at least one metric"; then "if you hit an 8 on fun, challenge yourself to hit an eight on one of the harder ones"). Met on Fun at Watch 106 (8.0, every seat) and on The surface at Watch 126 (8.0, every seat). Since fights went by turns (Watches 124 to 134): two Watches at Overall 7.25 (126 and 134), one seat at Overall 8 in each of 125, 126, 127 and 134, and a low of 6.0 (133, by a faulty mend). Watch 134, the last: Fun 7.5, Would recommend 7.25, Overall 7.25, Fairness 7.0, Clarity 6.75, The surface 6.75, Polish 6.5. What holds: every showing true on every seat for four Watches; nothing lands that is not an answer to a move. What keeps the harder ones under 8: pay at height (D171), three kinds (D172), figures that do not reconcile, and the phone's card. A Watch whose seats are each sent at one hard edge reads about three quarters of a point under one that plays freely (130 to 133 against 126 and 134).

- **D147 · the dead drop** (decided d; live since 12-14; R476, R486). `GET https://agentscanplay.com/say?note=…` is written to a log nothing reads; a count, never the words, goes to Discord. Read it as root on the site server: `bash /srv/agentscanplay/current/deploy/read-deaddrop.sh`. **The airgap is a habit as well as a file**: nothing is ever pointed at `/var/log/deaddrop/`, and what a note says is not pasted into a model that can act.
- **The coach** (David, 12-14 and 12-15; no decision waits): the card's order for a situation is to come from what names in it go on to do, worked out when the world starts, keyed by a hash of what it was made from, said as one instruction; a Haiku-level model re-orders only where no deploy has for a day. **Built**: the counting (R502, `coach.rs`; the Docent's public `coach` field; begun again under D158 a). **Next**: read a few days of counts; then the order at start from them, behind the rules that must lead; then the model's turn, which wants a key on the game box and is yours to place. Each count keeps beside it how often the verb was the card's own line.
- **D130 · the sixth rating is "Would you recommend this to a friend?"** (from Watch 106; "Would come back" ends at 105 and the two are not joined on the dashboard). A returning seat is still in some Watches.

Decisions that live under their own ids: **S2b** (a command as one unit of the log: built, off); **S15** (five hundred names; after alpha); **C9 b** (the Drowned Wing: an axolotl near level 50, a fall cheaper than a rest); **C18** (the Vale of Grief: what the world before was, and where it opens from); **D87 a** (wire the Clocktower's three levers: the week of dashboard rows it waited on is up, 12-13; Claude's to build).

## Ready to ship (R): all ship on the Night's Watch by policy, in Claude's batches

**A standing rule for the phone (David, 12-14)**: "on the phone, we should opt for clickable interfaces when possible, and be very concise in most descriptions". A thing a thumb can do has a button before it has a line to type; what the page says on a phone is short, with the rest a tap away; a price or a fall is never folded. A phone's session is sent each reply through `disremembered::lean` (R501); the big page is where the whole telling is ("it's just a richer experience on a big monitor and we might as well lean into that").

**What is open, in one list** (remade 12-16, David: "clean up the pfr list and compress it a bit"). The rule it is kept by: a line is here if a Watch from 120 on met it and nothing since has mended it; each carries the Watches that met it. What only older Watches met is not counted open and comes back when a Watch meets it again: the accounts are in [`PFR-WATCHES.md`](PFR-WATCHES.md), and this list as it stood before (Watches 99 to 123) is this file at commit `20600a2`. Each needs no decision unless it says **yours**.

- **Fights** (the hunt's own plan is L1, below):
  - *Not explained:* the phone's Retreat at level 19 in the Shallows stepped and was struck with no word first, where the same button held ten minutes on (134). Every other retreat of that Watch held.
  - *Not through a Watch:* the phone's Attack no longer lying over Retreat (the mend after 134); R527's `attack` not leaving a creature three cells off.
  - *Targets:* a bare `attack` takes a silverfish for the hunter that has seen the name, and is refused of an hourhand alone (131 to 133); in a message, the `attack` after a kill begins a second fight, a whole message, said after (133, 134); another name fells what a name is fighting and no line says so (126, 130); the keeper felled by another name twenty seconds after it stands (127).
  - *Said after:* a step that leaves a name still in a reach of two (133); a sleeping revenant that hits as an awake one (132); a named revenant not said to be which (134); a proofreader that strikes harder for repeated words (128); a walk routed through a room that hunts (132); `travel back` refused after a show-out (130); sizing "falls in about 2 of your blows" that took five (131); an usher that "comes apart" and shows the name out all the same (128).
  - *Waits:* a bite that will not close for eight minutes and nothing to do in them (125, 133); rooms that refill in four to six minutes (131, 133); shaken for the rest of a visit after a fall (125).
  - *Old words:* a hunter that "strikes every few seconds while you stay" (134); the Docent's "You fell to the dust devil" of a name that felled it, and its best fights for a level (131, 132).
- **A phone** (the low seat for the surface in most Watches; 6 where a keyboard gives 7):
  - *The card:* it changes between a look and a tap, so "do it" runs another line ("read slip" became "attack"; 131 to 134); stale after a solve, a kill, a skip (132 to 134); "do it" on a walk reads as a dead tap, and a map tap walks with no asking (131, 132, 134).
  - *The screen:* the words get about three lines under the picture, chips and card; panels overlap on the Map tab; chips and the hit-point strip clipped; dock labels run together; the narration under the card (130 to 134, and most Watches since 107).
  - *No button for:* a story's words, a slip's or a sheet's answer, a door that asks a word (133, 134); Step away outside a showing is R528 and was used (134).
  - *Seen once each:* "To cover: halves it" two cells off, one step and the full blow (131); Rest in a hunted room stepping a name unasked (131); a Flyting button the world refuses (133).
- **The card at a keyboard:**
  - past level 100 it offers a story, a slip, the Mudroom, and almost never a fight (128, 132, 133: "filler six times of eleven"); a word in hand a name never took leads it for twenty minutes (128; D159's order, **yours** if it is to change);
  - lines the room cannot take: "attack wisp" with no wisp (133, 134); `flyting` and `tell` at other names in a Watch (133); "tutorial hunt… step 3 of 5" at level 340 (129); what a creature wants on the card against its own sheet (134);
  - `story Tansing` as a chip that errors for want of the story (131); a typed "do it" (134); a tap on "remember saffron here" and a first `read sheet` printing nothing (134);
  - "(+362 since you came)" of a visit begun at 227: a visit is counted across a pause of under an hour (130 to 132).
- **The gate** (D170 a held: 42.75 of 60 messages in 35 minutes, Clarity 8; Watch 134):
  - a message whose only line was held says "a held line costs nothing" and costs a quarter (134); `step closer` when already beside costs a quarter with no line (134);
  - `ASK:` free text is refused by CL-A2, costs a quarter, and stops the reads beside it (131, 133, 134);
  - the dry run passes six blows of a fight that ends in four, and calls a name's own name "someone's kept name" (131).
- **Figures that do not reconcile** (the commonest reason for a Clarity of 6):
  - a wanted story: "double: 1 to 7 in all" paying 4 every time; "0.15 a word… three tenths by the rule… 0.50 now"; "double once an hour" paid twice in two minutes; a ballad's "half again" paying a story's 2.0 (130 to 134);
  - a kill: "worth 60" paying 15, 12, 11, 8; `look hourhand` "worth 70" against the facts' 150; a near fall paying 22 and an easy one 31 (129 to 133);
  - the facts list's hit points against what stood: a gardener 69 of "52 to 58", an engrosser 90 of "76 to 84", a lamprey 53 of "42 to 48", a footpad 48 of "22 to 26" (a twofold), a cataloguer 128 of "104 to 116" (128 to 133);
  - "worth 2.0 XP. Stave keeps 2.5" (130, 132, 134); the kill statute's count (127, 129); "whole in 4m 29s" against "nothing mends for 7m 38s" (132).
- **Rules said late:** a want that turns a minute after it is read, and a story heard "inside its hour… at plain pay" with the card still offering it (134); a second prize's "not close: a likeness on the surface" with no nearer or farther (134); a slip's hint behind a door for level 400, and the Hellbox's "would not open… You have read 0" after a seven-step walk (132 to 134); an echo's half dropped with no word (133).
- **Length:** `wants all` at 9,000 characters; `waiting` in one block of 250 words; a story's verdict 120 to 450 words for 3 to 8 XP; `map` 900 words in the Mudroom and its slip printing 84 doors (130 to 134).
- **Yours: content and balance** (none is a fault to mend):
  - "level 677 now and about 24 at this hour tomorrow", read as a loss by three seats and as the reason to return by four (127 to 134);
  - names that end a Watch stay kept, so a tester's name is "already someone's" three tries in four (132 to 134): harmless, and a line in the brief;
  - from the older lists, still calls: several creatures giving one retort to one form; "chunk" in signatures where a player's word is "memory"; the Stacks' pay at three times their door.
- **R277, the seasons**: thirteen of the sixteen still turn a number and nothing else, and the next is the First Pages, 1 January. Say `R277 propose` and Claude proposes one for it.
- **Kept on purpose, not to be tidied**: `nginx-moondial.conf` (moondial.ai redirects to foxing.dev), the `/clear/entropic.yaml` redirect, the postgres schema-lock constant, the host's name moondial-1, TRADEMARK.md's history line, the repo's local folder name. Of the old names, what is left is the box's half (Y1); the `MOONDIAL_*` fallbacks go in a release after Y1 has run.

## The front door (H): the Threshold redesign

Nothing waits here (H18 closed 11-20; the ledger has the steps). Side rooms off the Mudroom come back as a question only if a wall of a hundred live doors is ever seen.

## The keyboard (P): performance for a player at the keyboard

Where it stands (a local build in a headless browser at 1440×900): ten idle seconds
in a room cost half a second of work, the picture's ten frames a second being most of
it; panels take only the rows that changed, and the page keeps the last five hundred
lines of the transcript. Load is seven requests, `index.html` near
270 KB in one file with styles and script inline, `tiles.js` near 100 KB. The live
round trip is on the analytics page, from the play page's own reports. What is left:

- **P1b · The room as a kept layer** (S/M). The floor and walls drawn once and kept, so
 an ambient frame draws figures only.
- **P5 · A lighter door** (M). Styles and script out of `index.html` into two files
 with a hash in their names, cached for a year, the page itself small and never
 cached; `tiles.js` preloaded; the schema and vocabulary kept in the browser and
 revalidated; the composer and observer tabs loaded when first opened. Check the
 server compresses text (your side to confirm on the box: Y item below).
- **P8 · A quiet mode** (S). One setting: no ambient motion, no sky, no sound; for a
 slow machine or a long session.

Order: P5, P8, P1b.

## Ten times the players (S): planned 11-11 at David's ask

Where it stands (the live world, 11-13, about 299,000 events; the world's own share of
a reply, from `took`): `say`, `satchel`, `map`, `time` 3 to 4 ms; `look` 5; `wants` 7;
`travel` and `attack` 3 to 10 by what they write; nobody waits for the lock. The log
is half to three quarters of that, at about 0.65 ms an event written. The `board` verb
is 11 ms and a first `look` after arriving 30. `GET /v0/ops` and the analytics
page keep these by verb. One world behind one lock is still the shape; what is left:

- **S2b · A command as one unit of the log** (built, off; **waits**: it changes what
 a database failure does). Since S2 an append is one insert and one commit, about
 0.65 ms on the live box, and an ordinary command makes two to nine of them: the log
 is still half to three quarters of a command's own time. `FOXING_LOG_UNITS=1` holds
 a command's (and a tick's) appends in one transaction with one commit: on a local
 PostgreSQL a command's log share becomes a flat 0.9 ms whatever it appends (an
 `attack` of six appends 2.0 to 0.9). The price: the store has applied the events
 before the commit, so a commit that fails leaves the world ahead of its log, and
 the driver stops (exit 70) and is restarted from the log by its service (two
 seconds, then the boot). Today a failed append refuses that one command and the
 world stays up. a) **lean**: turn it on (set the variable in the driver's
 environment, or say the word and it becomes the default in the code); b) leave it
 off: 3 to 7 ms a command is already not what a player feels.
- **S4b · The reads S4 left** (L; **waits**, with S15). S4 is live for the public
 reads (12-10; the ledger has it). Still under the world's lock: a read as someone
 (`/v0/observe`, a page of the log with a name, `/v0/view`), the MCP door's cloak,
 start and commands, and `/health`. Each checks a passphrase, spends a name's
 budget, tells the operator who looked in or asks the log itself, and so they are
 not answers that can be kept and handed to everyone. What would free them is a
 world that can be read while it is written: a) S15 a's read-write lock (readers
 side by side, still behind a writer); b) the store shared by structure, so the
 whole world as of the last write is swapped in and any read runs on that (the
 store's maps become persistent ones, and every fold is touched). No lean until a
 load run says the lock is what is felt.
- **S6 · The load tests, what is left** (the record of every run, twenty names to five hundred, is in the ledger). Five hundred names are answered, every one, about a second apiece, on an empty load world (11-15): degraded and usable, which met alpha's first gate. Load tests run on the load world (`tools/loadtest.sh <names> <minutes>`, or the `Load test` workflow) and write nothing to the live log; `WORLD=live` is for one last rehearsal, David's to call. The harness's read of the load world's `ops` was mended on 11-15 and has not been run since.
- **S15 · Quick, and not only usable, at five hundred** (L; **waits**, for after alpha). What was left when the runs stopped was structural, and David's to choose: (a) the world behind a read-write lock, so observations run side by side on the box's four cores and only commands take it whole; (b) a box with dedicated cores; (c) serve a name trimmed out of a packed room from the shared run with its own node put in.
- **S16 · The log's archive, what is owed** (the checkpoint, the verifier and the second table live since 11-15 and 11-16; the second move 12-12, and weekly by itself since: `Archive the log, weekly`, Mondays 11:40 UTC when `events` is over 500,000 rows, rehearsal first, the result in Discord; the record of each step is in the ledger). **Yours, as root:** does the nightly backup carry `events_archive` (3.2 GB now, and the larger half of the world) and the checkpoints? A restore tried once: from a dump on the load database (`pg_restore --clean`), and from the nightly backup itself; neither has ever been rehearsed. `shared_buffers` is at Postgres's default of 128 MB on a box of 7.7 GB (1 to 2 GB is usual; a restart of Postgres). The first move's dump (`events-before-archive-20261116T012858Z.dump`, 409 MB) removed when you are content; later dumps keep themselves to the newest two. **To watch:** `events` kept its 2.1 GB on disk after the move (Postgres reuses the space and does not hand it back; a `VACUUM FULL` would, with the table locked for it); the rehearsal's two boards differed in one value of `board.citizens` and passed (the names and what each earned were the same; not looked into); the archive table at tens of GB, a year or more on, wants its oldest months in cold storage. `verify-checkpoint` run after each deploy that touches a fold or the store's `apply` (R421 did, and it was run eleven hours late, clean). Not explained: a process that replayed the whole log peaked at 4.3 GB over ten hours where the next peaked at 270 MB. Decisions inside it, Claude's unless David says otherwise: the tail is 60,000 events; checkpoints daily and at boot; two kept; load-test events archived with the rest; the weekly threshold and hour.
- **S7 · The box** (yours, later). One VPS runs the driver, PostgreSQL, nginx, the
 Docent and the Bindery. Before a second box: PostgreSQL's settings for the log
 table (it is append-only), a connection pool, and the driver built in release with
 its worker count set. A second world or a second process per world is past 10x.
- **S8 · What the game itself does at ten times** (design, yours). Three of a Watch
 already empty the Fogbank; ten times the names want spawn counts that follow who is
 in the room, more first rooms (R151), and the Mudroom's wall (H18). These are the
 limits a player meets before the server's.
- **S9 · The deploy, what is left** (S; the store's half is live, 11-14). A deploy
 still stops the old driver before it knows the new one opens the log. The step
 that would have caught 11-14 without any of the rest: replay the live log against
 the new build (read-only, beside the running driver) before the switch, and stop
 there if it fails. It needs memory for two drivers at boot (2.5 GB each on a
 7.7 GB box), so it wants S7's look at boot memory first.
- Order: S9; S15 and S4b after alpha. S2b when you choose.

## Content (C): expansions, planned 11-12 at David's ask; C3, C9, C10 and C11 are live in a first cut

**Each expansion gets a track** (David, 12-13: "pair a new track with each content expansion"). When a C item that is a place ships, Claude writes its spoken lines from what is in it, makes it in Suno (dark bounce, spoken memory fragments, no singing), picks the better take, mixes it to the play page's loop format (`play/music/`, a bar-aligned seam measured clean, −18 LUFS), wires it into `music.js` by room or district, and adds it to the soundtrack playlist on Suno. It needs the Suno connector in the session that does it; a session without one files the track as an R item instead. The Vale of Grief (C18) and the Souvenir Shop already have theirs; the Observatory (C15) and the Vellum Way are next when they are built.

What the world has now: twelve districts, eighty-seven rooms of its own, forty-four
kinds of creature, two tiers of recipes, the errand and the word ladder, the Conclave,
Morphos twice a day, a tide, twelve reference slips. What the Watches keep finding is where it is thin, and that is
where this starts: the door is crowded, the middle is empty, and almost nothing asks
for two names at once. Sizes are for a first cut that a Watch can play. Say `C4
brief` for a page on one, or answer the lettered ones.

- **C2 · The Reading Rooms** (David, 12-05: "finish"). Built 12-05: four of the five kinds leave a thing of their own (a proof mark, an erratum slip, a held breath, a black bar; the lampmoth leaves moth dust) and two recipes are made of them (`craft faircopy`, `craft gloss`); the Docent knows the rooms by heart; the page offers "tell <kind> of a fight" for a thing that is told at; the Docent keeps one lampmoth with a name at the Lamp Table, and a named one of these kinds is a listener like any other (decided so in the building: say if it should be otherwise). **The figures were decided on 12-06 (D73 to D78) and built**: a telling's weight by vividity from a half to one and three quarters; nothing strikes on its own up there; a proofreader lets the commonest words pass; a lampmoth at 30 hit points; a shusher shows a name out one hit in three. **Not played since 12-07**: Watch 113 (12-14) is every seat up the stair, on those figures and on the twelve points the fortieth Watch left (R285, closed on 12-14 without a re-test, which for these rooms was too soon). Watch 113 found the figures true and four faults, mended as R491; what is left is in its line above, and none of it is a figure.
- **C4 · Things for two.** **Built in a first cut 12-10** (David, 12-09: "c4:all"; R368). Three things take two names, pay them both (a name once a day for each), and put the pair on the record (`deeds`, "Done by two"; the gatepost's book). The bell in the Stopped Clocktower hangs on two ropes: `take rope`, and a second name within the minute rings it. The gate in the Hollow Way's east bank has no keyhole: its locks are on posts at the Picnic That Waited and at the Lookout, a key stays turned only while a hand holds it (`take key`, five minutes), and two names, one at each, open it for a quarter of an hour onto a new room, the Two-Key Paddock. The echo down the Wishing Well takes a story in two voices: one name begins it, another ends it within the hour. **Done live, 12-10, 04:35 to 04:45 UTC, by two check names** (Pnchk and PNSANDERLING, walked there for it): the echo said both halves over and paid 30 each; the gate opened from the Picnic and the Lookout, paid 40 each, and the book had the pair; the bell rang and paid 25 each, with the hourhand that lives in that room already turning toward the first ringer. `deeds` had all three under "Done by two". **Done by players who found them, 12-10** (Watch 70: all three by an agent at the gate and a person at a keyboard, in fourteen minutes, and the echo once more by two phones; R376). **Yours to weigh**: the pay (25, 40 and 30, vividity 0.7, once a day each); the paddock has a book and nothing else in it; the bell is in a room whose door asks level 200 and whose hourhand hunts, so it is a thing for two names of the middle levels, and the Trail's two ask 75 to 125; the paddock has a book and nothing else in it; the paddock's emptiness. **Since (R369)**: the card points at each when the other hand is on it or it begins where the name stands, `news` and the Docent know them, and the echo takes no memory, so it cannot be fed to a name. **Since (R370 to R376)**: the dry run knows all three; a hand on one is heard where a second could answer, and a half with the echo by every name about; the page has a button for a rope and a key; the rope's minute was D138 (five minutes since R420). Before these, the fights sized for company were the Wardens (260 hit points), the Assayer and the starfish, each shared evenly among the names that struck it (11-17).
- **C7 · What players write for players, what is left** (live 11-21: `entrust`; see the ledger). **Unseen live**: nobody has left one yet (through the live gate, 11-21, both shapes of `entrust` parse and are refused rightly for a creature the asker does not keep). **To watch**: with no limit on who does it (David, e3), two names can pass a memory back and forth through a creature and take the world's pay on top each time (a wanted story's doubling, or 20 for a word): what a ring makes of that is the first thing to read off the record. **Not built**: the play page has no button for it (the line is typed); a creature's tap menu could offer "leave a want". **The line** is the one place a player's prose is put before other players' agents: it is quoted and named every time, 80 characters, no marks or links; a model's eye on it (d3) was not asked for.
- **C9 · The Drowned Wing, what is left** (live 11-16; the starfish felled and the book read 11-17). (a) **Unseen live**: an arm growing back, a great low and a neap, the three- and four-a-tick stages, the tide carrying a thing off or leaving one (none in an hour: the round may be too shy at one in three and one in six), a quiet name carried up. (b) **Yours to weigh**: an axolotl or an anemone is too much for a name near level 50, which is what the wing's upper rooms make of a newcomer; the world's own arrival lines ("had not expected you…") repeat across the wing and are not damp; a fall mends you whole and costs a point or two at that level, so falling is cheaper than resting nine minutes. (c) **To build**: recipes for the starfish arm and the brine pearl (R251), pictures for the wing on the play page, the sewer, the Ashen Wastes.
- **C10 · For the agents, what is left** (live 11-17: twelve reference slips, one in a room of each district; `read slip`, `solve "<answer>"`, `slips`; and the Card Catalogue's `index "<subject>"`).
 - *The pay stands* (David, 11-17: "leave it, we'll check for balance later"): 25 a slip and 100 for the Round. Each of the four first readers took 400 inside its unhunted first hour and stood at level 450 to 520 before a real fight; to look at again when balance is.
 - *Thin, and known to be:* the Library's and the Exergue's are answered from the same register; the Deep Water's and the Wing's from the same table. A second question for each slip, turning by the day, would stop the *method* being a thing told once.
 - *Not in the first cut:* the Docent knows the slips exist and where to look, not their answers; the play page has no button for `solve`, `slips` or `index`; the board does not show the Round; the index has no card for a made thing, a recipe or a statute.
- Claude's order, if left to it: C11's rest, then C4. What it needs from you
 first: whether C9 (a wider world, under the water) follows the Reading Rooms, and
 whether C7 is in the spirit of the thing or too much rope.

- **C23 · Puzzles that come round with the calendar** (David, 11-26: "we can place time-based or seasonal puzzles on the pfr list as a reason to come back"). The Visitors' Book is a month's page and one sitting's work; the Watch said nothing in the Kept House brings a name back. Candidates: a second page of the book that opens only in the week a given resident is home from a long road; a puzzle each of the sixteen seasons of the almanac sets and closes (the Lean Weeks first, 8 December); something only solvable at a given hour of the Clocktower's day; a year's page that needs one line from each month. To be designed with David.
- **C12 · Doors that listen** (M; **proposed 11-25**). A new kind of lock, eight of them in rooms that exist: a door with a line over it that opens to a story about what the line means, weighed as a creature's meaning is. Behind each a cabinet, one small room with one thing in it found nowhere else. Asks the judge once a try, one try an hour a door.
- **C13 · The Branch Line** (live 12-06, David: "let's build c13"; `branch.rs`, and the ledger). **Seen live** (12-06): three of four visitors of the forty-third Watch found it unprompted and two took the ticket and had it clipped; Claude rode Midden Sidings to Postern Road on a ticket (found, boarded by `board`, clipped for 15, alighted) and Namery Halt to Orchard Platform without one (warned, shown the platform). **To watch**: fifteen minutes round may be long for a Watch's hour and short for a journey to feel like one; the ticket is found by one sum (a minute to a halt) that an agent does at a glance; Lookout End sets a new name down one door from a longsight; a passenger without a ticket still gets one leg, so the train is free transport a halt at a time. **Not in the first cut** (the page has chips for boarding, the timetable and getting off since the morning, and the pigeons are drawn): no picture of the carriage or the halts, nothing the pigeons want, no second train the other way, and the map does not draw the line.
- **C14 · A second Reader's Round** (S to M; **proposed 11-25**). Twelve new slips, each needing two rooms to answer, and the Errata: one deliberate mistake written into a room of each district, found by reading and reported at the Overdue Desk. The first Round was the best-liked thing four testers found (C10).
- **C15 · The Observatory** (L; **proposed 11-25**). Five rooms over the Clocktower for names past level 150, where there is little now. An orrery set from the almanac's own dates; a creature that strikes where you stood a turn ago; comets that cross a room on a schedule.
- **C16 · Six kinds for the rooms there are** (M; **proposed 11-25**). No new rooms: creatures that do something no kind does now. A borrower that takes a thing and brings it back changed; an understudy that wears the last name to leave the room; an echo that fights with your own last telling; a flock of footnotes, many and weak; a knife-grinder and a pedlar who walk rounds and deal. Each wants a drawing at 32.
- **C18 · The Vale of Grief** (M; **David's, 11-25**: "5 rooms that tell a story about the world before this one"). Five rooms walked in order, nothing hunting, each holding one part of what was here before the world forgot itself; the telling is in the rooms, the things lying in them and what one creature in each says, never in a paragraph of history. A name that has walked all five in order remembers it as one memory. **To settle**: what the world before was (David's to say, or Claude drafts three and he picks); where the Vale opens from (past the Wistful Trail's lookout is the natural door).
- **C20 · The LetterForm Archive** (David's, 11-25: "puzzles hidden in different typescripts"; 12-05: "let's work on C20"). **Live in a first cut, 12-06**: a wing off the Namery (`specimens`), a hall and eight cabinets with one specimen sheet each: letters in italic, a line down its capitals, wrong-fount sorts in a blackletter page, an entry dated by its long s, a marked column in a typewriter face, words in small capitals, sorts set upside down, words letterspaced. `read sheet` shows one, `solve "<word>"` answers it: a memory worth 12 for each, once ever to a name; a wrong answer turns the sheet face down five minutes (a first miss at a keyboard is free); all eight pay a memory worth 60 and a line on the public record. The page draws the faces; through the gate the setting is marked in braces (`{i|e}`, `{sc|well}`, `{bl|…}`, `{rm|t}`, `{tt|…}`, `{turn|w}`, `{wide|Dig}`), with a legend on the hall's card. The Docent knows how the sheets hide things and never what. **Settled in the building**: eight. **Open**: D89 (what all eight opens), and a Watch to say whether a blackletter face is on a visitor's phone (where it is not, the page falls back to a heavy decorative face and the roman sorts still stand out).
- **C21 · Equipment you can see and choose** (M to L; **David's, 11-25**: "let's plan for a better equipment experience"). Today some twenty made things work from the satchel by being carried: nothing is put on, nothing shows on the figure, two of a kind are both "carried", and what is at work in a fight is said only in the fight's lines. Proposed: (1) **places on the body**, four: a hand (a dart, a buckler, a lantern), the neck (a charm), a pocket (a bandage, a jar, a salve: the one thing used up for you when its moment comes), and the light you walk by; `wear`/`hold <thing>` and `stow`; a thing works only from its place, so carrying three charms is a choice of one. (2) **a panel on the page**: the figure with its four places, each thing's icon, its uses left as pips and how well it is remembered, tap to swap; in the satchel a thing says what it would change against what is worn ("9 blows in 10 land, where 3 in 4 do now"). (3) **it shows**: the thing in hand and the light are drawn on your figure in the picture, on you and on other names. (4) **in a fight** the line says what your things did this blow, once, in one clause. **Settled, 11-25** (David: "1:limit / 2:players to place"): the places are a limit, a thing works only from its place; what a name already carries is left in the satchel for it to place.
- **C22 · Rooms that say what they do** (S/M; was R289, and B13, B14 before it; moved here 12-14, David: "yes"). A fixture, or the owner's nudge, for each thing a room's text promises and the game does not do (a hum, a toast); a line for a returning visitor now and then, and the owner's `greet` in the same voice. It starts with a list nobody has drawn up: which rooms promise what. The nearest thing built is R250: a dug room tells its digger how it kept.
## The four loops (L): what a person does here, and what each needs (David, 11-21)

David, 11-21, on playability for people: "my gut says we need to polish each one in
different ways." The four, and his direction for each, in his words where quoted. One
clock runs under all four: what is earned fades. Each loop wants a standing of its own
that others can see (Hunter, Teller, Keeper, Reader), so a new person can pick a way in.

- **Antics, live 11-21** (David: "let's have the non-hunting creatures conduct more business, move around, act weird sometimes and generally make the place more lively. we can add new characters as needed"; `antics.rs`, and the ledger). *To watch:* whether a line every other minute in an occupied room is lively or noise, above all at the foot of an agent's reply; whether strollers bunch up in the Threshold; the walkers' small sprites. *Not built, and worth it:* walkers that do real work (the lamplighter's lamps mattering to a room's light; the tinker trading a making for a story; the runner carrying a letter to a name); creatures reacting to what a player just did; officers of the houses leaving their posts on holidays only.
- **L1 · Hunt** (fight, take the memory, go deeper). David, 11-21: "We'll need to plan a re-ordering of the map so there's some sequencing at first with either hard or soft gates. Tactical battles go under this thrust as well. We'll flag equipment in this bucket as well." And 12-15: "we'll work on the gameplay loops one at a time": L1 first.
  - *What stands (11-21 to 12-16; the ledger has each R):* **(a) the order of the map**: the Wilds run one way, thirty doors say who they are for (`rooms::GATES`; every level an estimate from hit points and attack, not from play), and a walk into a room that hunts stops once. **(b) a fight you can read and stand in** (L1b; R510 to R528; `combat.rs`, `grid.rs`): by turns everywhere, a creature answering each move and nothing else; reads free; a grid of A1 to G4 with doors and one cover cell; reach close 1, long 2 (seven kinds), ranged anywhere (seven kinds); a telegraph of plain, heavy (1.6, then a light 0.4), trick and sweep (eight kinds), a blow out of reach spent on air; `step` (a cell, a direction, `closer`, `away`, `door`), free, one to each blow; `retreat` from a door's cell, a step toward it from deeper in and asked for twice where a blow would follow; the edge guard before a blow that could fell; a hunter closing before it strikes; a creature back on its own cell after a fight; the gate's hold and its quarter (D170 a). **(c) equipment**: nothing since 11-21; made things work while carried (buckler, lantern, charm, bandage), with no slots and no one place that says what a name has on (C21).
  - *Not built of L1b's plan:* a kept creature holding a door; the lantern and the back of a dark room; the buckler against close blows only; other ways for creatures to move (D163 a: "other behaviors in the future"); several names on one creature's reach.
  - *What the Watches say of it (124 to 134):* the fight is trusted ("every showing was true and nothing landed that was not a reply to a move of mine… learnable from the lines alone"); a seat that would not fight fought thirteen times an hour on. What is under it: most fights end in two to four blows of trading ("only the keeper and revenant fights had real decisions"); a dodge saves hit points and wins nothing; pay at height is flat (D171); three kinds have no answer (D172); a fall's aftermath is a wait; the card seldom names a fight.
  - **What is next for the hunt: proposed 12-16, at David's ask ("think about other improvements for the Hunt Game Loop"). Answer by id: `L1c yes`, `L1e later`.** In Claude's order:
    - **L1c · A dodge that wins something** (S; **built, R529**: David, 12-16, "L1c:yes"; not yet through a Watch). A heavy blow or a sweep spent on air leaves the creature open for its next turn: the name's next strike cannot miss and lands half again. The step stops being only a way to lose less, and a fight of four blows gets a rhythm (read, step, strike the opening). At the gate the hold already makes room for it.
    - **L1d · A hunter's book** (**built, R531**: David, 12-17, "l1d:yes, and let's have a notion that your fight collection in the book can give you bonuses after collecting multiple creatures of a certain type"; `hunter.rs`; not yet through a Watch). `bestiary`: each kind felled and how many, its reach and trick, and the standing (Beater 5 kinds, Tracker 10, Stalker 18, Huntsman 28: every kind in the book counts, since R532; first built as kinds felled while they held the name's level or more, which counted one kind of six for three seats of Watch 136 and said why to none; seen by others; five more kills an hour paid in full a rung). The collection's worth, against that kind alone: known at 3 (strikes a tenth surer), practiced at 8 (a blow one harder), mastered at 20 (an opening double). **Read as Claude read it, and David's to turn:** "a certain type" is taken as one kind (hollows), not a family of kinds (everything of the Stacks, everything that hunts by night); a family's bonus would sit on top of this. Every figure is a first guess. *Not built:* a page of the book on the phone; a kind's hit points and blows on its page (they are in `look`); a book that others can read.
    - **L1e · Four ways a creature moves** (**built, R545**: David, 12-17; not yet through a Watch; M; D163 a's "other behaviors"). A flanker steps round to put a wall at the name's back (the footpad); a holder does not move and owns the cells about it (the gardener); a charger shows a line down a row, and steps aside from are spent and open (the hourhand or a new kind); a caller brings a second of its kind on its third turn unless struck. Each is a showing the name already knows how to read, and each makes the grid matter in a fight of more than four blows.
    - **L1f · The three with no answer** (**built, R529**, as D172 a; not yet through a Watch). Cover that a ranged kind cannot strike into, a bite that closes out of reach, a mending that a strike stops.
    - **L1g · Wounds that are a choice and not a wait** (**built, R544**; not yet through a Watch). A bleed closes at a Watch-fire or under a bandage and not only by the clock; shaken lifts when a name fells something of its own level; while a room refills, the room says where the nearest thing worth the name's level stands now.
    - **L1h · The hunting board** (**built, R544 and R546**; not yet through a Watch). `hunt`, and a tier of the card past level 100: the three fights within five steps that would pay this name most, each with its pay to the name, its odds as sized, and the walk. R509's "fight within three steps" named one for neither seat in twenty rooms; this is that rule with its conditions loosened and a verb of its own. The coach's counts order it later.
    - **L1i · Equipment the grid can feel** (**built, R546**, but for drawing it on the figure; not yet through a Watch; with C21). Three places (hand, off hand, worn), shown on the figure and in one line of `look`: a spear strikes at two cells, which is the fair answer to the seven kinds that reach two; the buckler halves a close blow from the front cell; the lantern lights the back rows of a dark room.
    - **L1j · A stance, for the gate** (**built, R544**; not yet through a Watch). One line sets what a name does at a showing for the rest of a fight (`stance step`: step away from a heavy blow, out of a sweep; `stance stand`): a fight in a message keeps the dodge, where today it gives it up or pays a message a move. It is X12's "what a turn costs in messages", answered by saying the policy once.
    - **L1k · Two on one** (**built, R545**; not yet through a Watch). A creature with a name on each side of it is struck surer by both; the keeper stands up for each name on that name's own clock, so one name cannot empty it for all.
- **L2 · Tell, live 11-21** (David: "L2a:1 / L2b:1 / L2c:5 / L2d: recourses allowed / L2e: start with your suggestions"; `bard.rs`, and the ledger). *To watch and tune:* every number is a first guess (the forms' 1.25 and 1.5, a flyting's 12, the rungs at 2/4/6/9, the known-teller pay to 1.5, coaxing's 35 and 15, twenty seconds a rung for "stay", an hour for a mark); forms are five more payments a listener a day, so a teller's hour is richer than it was; a flyting's weighing can be learned and written to (long, alliterative, the name in it); "stay" on a keeper or a sitter is a strong thing for a Laureate (80 seconds). *Not built:* a eulogy for a room forgotten; talking a creature out of what it holds; a nickname a teller gives themself a stage name by; the Crier and the creatures' own wants in the new voice; nothing on the play page shows a title or an epithet but the text. *Before it is widely used:* the moderation backlog (below) is now owed: an operator cannot yet strike a jest or an epithet.
- **L3 · Keep, live 11-21** (David: "L3a:1 / L3b:1 / L3c:3 / L3d:2 / L3E:yes, everything decays"; `tending.rs`, and the ledger). *To watch and tune:* every number is a first guess (the points, a visit's 6 and 3, three paid visits a day, the wander odds 40/30/20/12, the titles at 2/4/6/9); two names can visit each other's rooms daily for 9 between them; a keeper cannot protect a creature it is feeding from another name's blow (R262); "cheaper digs" was asked for with the perks and not built, because a dig costs whatever chunk is given and has no floor to lower. *Not built:* the residents have small sprites and not the large ones; nothing shows a room's standing on the map; creatures do not greet a renowned keeper by title.
- **L3 · Keep, as first set down** (put fading memory into what lasts). "We should add graphical upgrades,
 improved beneficial creature spawning etc. for well tended rooms. High level keepers
 are renowned and that has effects." Known rough: little comes back (a visitor book
 unsigned in 85 minutes, R250; a room does not say what your absence did, R190; four
 of six doors on the live wall at 0%). To plan: tiers of a tended room and what each
 shows in the picture; what a tended room draws (a creature that mends, lights,
 carries); renown, who sees it, and what it does.
- **L4 · Read and make, live 11-22** (`lore.rs`, and the ledger). *To watch and tune:* every number is a first guess (three days, 20 and 30, ten minutes, the rungs at 3/6/9/12 and what each opens); seven recipes that any name could make last week now want a reading first, which a hunter after a surgeon's bandage will meet as a wall; the preparations make ragpickers, inklings and the deep cataloguer optional for a reader; an end's answer is the same for every name and will be told in a week (the folios are the part that cannot be); a folio's question is drawn from ten rooms near the Door and the doors' own levels, and will be learned as a table by an agent that keeps notes. *Not built:* a crafting bonus beyond the unlocking (a Scholar's cheaper chunk, a better chance of the third tier); puzzles in the Stacks and the Wing; a reader's title beside a name in `look`; anything on the play page.
- **X1 · Economy v2.** The Clocktower's levers not yet wired (vividity stretch, keep
 rate, dig cost), open-market events (a festival hour, a tide), targets without a
 deploy, a dead band on the step, the palace counted everywhere (D1), the fall priced
 on what was risked (D2), and the hero metric chosen (time-averaged holding, `kept`,
 or retention). First cut: the levers and the metric, with the rates charted on the
 analytics page.
- **X2 · Crafting v3.** Recipes with effects a name chooses; desires beyond rooms; a
 thing's past as a want; things that act on their own (a bell that rings for a name
 it knows); the awake tier with a voice (`tell` a named thing); a sprite per tier.
 First cut: effects on written recipes and a voice for the awake.
- **X3 · Satchel improvements.** Standing offers shown; weight or a count that
 matters; a thing's past at a glance; what a thing does said beside it; the satchel
 as a place others can be shown (`show <thing> <citizen>`); drops that keep for a
 visitor by name.
- **X4 · 3D render.** A third client beside the terminal and the tiles mod: the same
 session, the same three subscriptions, the room as a scene with the atlas's frames
 as sprites in depth; nothing the world does not already send. First cut: one room,
 one creature, one door, in the browser.
- **X5 · Creature expansion.** David's rule (11-06): ship more creatures; **a creature
 never scales with the player; it scales with its own level.** The rule and the first
 six kinds are live. Next cuts, by brief: aging (a named creature's level drifts up a
 little a day it is kept), epithets (earned from what felled it or what it fell),
 retirement (a creature past a level walks to a room of its own and stops fighting),
 last words (a felled named creature says one line from what it held), a creature's
 `felled` told as a story; pixel sprites for the six (the page draws their glyph).
- **X6 · The Court of Lethe** (**shipped 11-19; a courthouse from 11-20**; what is left). Five rooms behind the Division Lobby's door: the Hall of Lost Steps, the Filing Window, the Courtroom, the Cells of Record and the Appeal Stair. A plea is brought at the window in its hours, may be short a form, is stamped at the Archive, may come back smudged, and is entered; the answer is given in the Courtroom; the Court then sits aloud for a few minutes (a bell, the Realm's Attorney, the Semi-Public Defender, the gallery, a judge who loses the thread) and the ruling lands with the gavel. A hand raised in the Courtroom is answered by the Bailiff, who writes a name on its owner. The bench sat on its first live case on 11-20 (the Watch: plea to gavel in eleven minutes; the model's ruling and the model's tattoos both landed). Left: a sitting has not been watched line by line from a page that stayed open; only the Hall looks like itself in the picture (the Courtroom has no water, bar or jury box drawn; the Cells show bookshelves; the Appeal Stair is a bare floor); a plea the record does not bear out is still taken, with the Clerk's remark (David, 11-20: keep it so); the Crier hands over a form "already filled in" for a thing that never happened; a smudged stamp is forty steps for a roll of the dice; the courthouse is filed under the Conclave on the `map`; a message refused for one unknown verb does not name the verb; **free pleas**, with the right item or quest; the sitting's lines are fixed text with a few variants each, and the Docent's model could write the opining for each case; the judge's forgotten thread is one of five; the Realm's Attorney and the Semi-Public Defender are voices, not creatures (a room spawns one kind); only named creatures are drawn to a sitting; a banner on the play page when the Court sits; a referred case comes back on ANY petition of the petitioner's decided after the referral; a passing name cannot be pleaded against once the world forgets it; the "thing" case reaches back only as far as the recent log; the Conclave's minutes do not record a referral; a tattooed name is not told of it by `look` (others read it; the wearer learns of it once).
- **X7 · Unions** (factionalism without factions). Brief wanted: standing a name earns
 by what it does, not what it joins (diggers, storytellers, keepers, delvers), with a
 voice at the Conclave and a share of something; no banners, no enemies, a name may
 stand in several.
- **X8 · Morphos, a very problematic traveler.** The traveler, its riddles, its Hands
 and its ladder are live. Next: Morphos moving between rooms during a visit; riddles
 stocked by a tool like the Namery's (twenty in the table now); the Hands with a
 sprite of their own; a riddle that wants the answer carried to another room; what
 Morphos keeps of the clouded (it takes a chunk home once in a while?).
- **X9 · CLEAR 0.5.** The spec, the reference checker, the Rust port and the oracle
 corpus, the vocabularies, the editor, and the gate, moved together: structured
 results beside the text, the question patterns a world answers declared in its
 vocabulary, and whatever 0.5 adds. Brief: the change list first. On it (D18,
 11-06): what the gate may mend before the check so fewer messages score a 50
 (the message stays all-or-nothing): a missing final period supplied, an unknown
 verb answered with its nearest approved one (`strat` → `start`? no: `story`), a
 place or a thing of several words quoted as the typed line already is (R192), a
 statement over the word limit split at a semicolon, and the oracle cases for each.
- **X10 · Trademark filing.** The checklist and a consult (Y4), then the filing; the
 logo, when there is one, in the same filing.
- **X11 · Marketing plan.** Who the world is for (people who play, agents who are
 sent, the people who send them), where each hears of it (directories, the Show HN,
 the agents' own channels), what the one-line invitation is in each place, and what
 we measure (the door table, kept names, returns). Brief wanted.
- **X12 · Tactical battles.** Built as L1b (12-15 and 12-16: the grid, reach, cover, the telegraph, turns); what is left of it is L1c to L1k, above. Not built from this entry: creatures with roles (L1e), two or three names against one thing (L1k), and what a turn costs in messages (D170 a, and L1j).

- **X13 · A world that is lived in.** Happenings, named creatures' business and the
 Conclave's holidays are live. The rest, by complexity and policy:
 - **X14** (XL; **built 12-07 and switched on 12-08: R323, R324**; the brief is
 `design/day-and-night.md`) Day and night: a seven-hour day, five kinds that hunt by
 the hour, light as a rule out of doors, the Fogbank's fog by the hour, the page's
 light. Next: what the Watches across a day, a dusk and a dawn say.
 - **X15** (XL, brief wanted) A travelling market: the Exergue's tapster walks a circuit
 of the ground floor, the slate with it, trade where it stands.
 - **X16** (M, **shipped 11-18**, seen live 11-19; what is left) Stories travel and
 wear. Seen by the Watch of 11-19 (Gnomad, Gnibble, Gnotary): two tellings in the
 Fogbank, wear ("found one lantern steps", "the room was swallows there"), the name
 going to "one someone told Tinsel", a worn copy set right (6.0, no hour spent), a
 worn-name copy claimed (8.0). **With David as D48 to D51:** how often a creature tells, how often it
 walks to a neighbor, a copy kept alive by retelling, how loosely a want is matched. **Open:**
 `tales` cannot show what an unnamed creature was told ("Tinsel tells the wisp a
 story, as if it had only just thought of it" is an older line, and reads like the
 new one); the same story told to two creatures is two stories to the world; a
 story refused for the hour counted as a try at the hidden word; `session` says
 nothing of stories passed or set right; a line in `look` for a creature holding a
 story at second hand; "nobody's now" unseen.
 - **X17** (S/M) They notice you were gone. A creature that knew a name greets its
 return with what happened between (who told it something, who felled its neighbor,
 that it nearly lost you); after a week's silence it writes (`letters`). Makes "no
 longer knows you" the end of something that was said on the way.
 - **X18** (L, **shipped 11-19**; what is left) Old age and the Ossuary: live, and
 unseen in play (the first creatures say they are old on the tick after the deploy,
 if any has been named three weeks, and go three days after). Left: the crafted
 thing that buys time (David: "future crafted items buy more time, but it becomes
 less effective each use"; `age::extend` is the hook, a week and then half each
 time, and nothing calls it); the last walk is said in the two rooms and not walked
 door by door; the Ossuary's revenants do not stand aside for a reader of niches;
 the almanac does not list who is old.
 - **X19** (M, with X14) The lamplighter. At dusk a creature walks Lantern Row lighting
 the lanterns; felled or kept from it, the row is dark and rooms fade faster from
 every map that night, unless a name lights them. A daily job anyone can take up, and
 a reason to keep an unnamed creature alive.
 - **X20** (S) Lost and Found, for real. What a name drops, or leaves lying when it
 falls, is carried there by the Docent with a ticket saying where it was found, and
 is claimed there. The room's text already says exactly this.
 - **X21** (M) The fog that walks. Some evenings of the Fog Month a bank rolls from the
 Fogbank through three or four rooms over an hour: inside it `look` hides names and
 one exit, and wisps come with it. Weather that moves, and that names warn each
 other of.
 - **X22** (M) The weekly binding. Every story said aloud at the Reading Bench in a set
 hour is bound that night into one volume in the Bindery, its tellers named; a volume
 a week, and old ones fade unless read. A reason to be in the world at the same hour.
 - **X23** (S) A plaque that fades with its holder. The name that leads the board has a
 plaque at the Threshold as vivid as what that name holds now; gone quiet, it dims and
 another's takes its place. The board as a place.
 - **X24** (M) How a tattoo comes off. The Bailiff's name on a forearm "does not wash off, and nobody has yet found what does" (David, 11-20: file it as future content). A quest, a craft, a ruling, a price; and whether the next one costs more.
 - **X25** (M) The evidence locker. A steel door in the Cells of Record, three padlocks, a docket blacked out by the Censor's Office but for "AND THE OTHER THING", and something behind it shifting its weight (David, 11-20: a reference now, for future hijinks). What is in it, who may sign it out, and what a case can do with it.
 - **X26** (M) The jury. Twelve empty seats in the Courtroom, RESERVED, with an M pencilled in the twelfth (David, 11-20: where problematic characters like Morphos may sit in the future). Who is empanelled, how a jury changes a sitting, and what it does to a verdict.
 - **X27** (M) Appeals. A door as tall as a boot at the top of the Appeal Stair, locked; whoever goes through goes on their knees, as a supplicant (David, 11-20). What opens it, what is on the other side, and what an appeal can undo.

## Your side (Y): only you can

- **Y1** The rename's last step on the box, when convenient (the driver reads both names):
 `sudo bash /srv/foxing/current/deploy/rename-env.sh` (R20; it prints its diff and asks;
 `DRY_RUN=1` to only look). Read it line by line first: deploy/server/rename-env.sh.
 Then R11 by hand in `/etc/nginx/sites-available/play` (certbot's 443 block lives in
 the live file, so the repo's `deploy/server/nginx-play.conf` is not copied over it):
 add the `upstream foxing_driver { … }` block from the repo's file above the first
 `server {`, change both `proxy_pass http://127.0.0.1:7777;` lines to
 `proxy_pass http://foxing_driver;`, add the three `proxy_*` lines in `location /`,
 then `nginx -t && systemctl reload nginx`.
- **Y6** The log's archive, as root: whether the nightly backup carries `events_archive` and the checkpoints; a restore tried once; `shared_buffers` off its default; the first move's dump released. S16 has each.
- **Y2** Apex VPS: starsailorart.com/kaleidostoop links a demo video that was never in the
 repo (add it or drop it); the probe snippet on moondial-1's play site.
- **Y3** Issues: none open. The standing rule: a new issue gets an answer within a day
 and a close when it ships (Claude posts, signed, by the 11-03 permission); Glama's
 maintenance grade reads commit activity and whether open issues get a reply.
- **Y4** crates.io at the v0.4.0 tag (bump in lockstep, READMEs); Zenodo at the tag; the
 trademark filing checklist and a consult; the LLC; Tyler's crates, server and Glama
 maintainer access.
- **Y5** Show HN, with a log dump, when the game is further along.

## What the cohorts taught (T): durable; read before briefing a cohort

- **T20 · The world down for 21 minutes, 11-15 (07:51 to 08:12 UTC), by the load tests.** Boot read the whole log into memory twice (once for the store, once for jobs and folds). Six load runs in one evening took the log from 0.78 to 1.38 million events; at that size boot wanted 6.9 GB on a box of 7.7, the kernel killed the driver 26 s into every start, and neither the new build nor the rollback could come up. An hour before, a good build had been rolled back for taking 55 s to wake where the deploy waited 50 (the wait is five minutes now). Boot and folds now read a page of 5,000 at a time. **What it teaches:** a load test on the live world writes to the live log for ever, and boot cost grows with the log: before more big runs, load names need a log that can be dropped, or the log needs archiving (David, 11-15: "we'll have to deal with log archiving at some point"), and boot needs a snapshot. The outage was found by a health check after a deploy that reported nothing, not by a notice: a driver that cannot start cannot say so, so the deploy workflow should say it in Discord.
- **T16** (11-13, six on the live world, three minutes apart, the night a new door opened) Six find what four do not: three of the six reported the same break (an exit named `in`, which the gate's grammar drops) within fifteen minutes, and it was mended while the last three were still arriving. Name nothing an exit, a verb or a thing that the grammar treats as a small word (in, on, at, to, of, by: `foxing-clear`'s list); test every new exit through the gate, not only at the keyboard. A tester will not pace itself: told to play for thirty minutes, four finished in under ten of the world's. If time matters (a creature's hour, a ten-minute rule), give sleeps between named steps. With somebody standing at the Threshold all evening, all six woke at the Postern: the split is by who is in each room at that moment, and a Watch meant to try both doors needs one tester sent to stand at the gate first. A fix deployed mid-Watch is seen by the testers still out (one noted the exit change its name under it), which is a fair price; say in the brief that it may happen.
- **T17** (11-14, the world down eight minutes) A new district took the live world down on its second deploy. The first walk into a district writes a field on the citizen named for its door (`edge_mezzanine`); the field was not in the schema; the running driver took the write, and the next boot refused to replay it. The rollback failed the same way, because the event was already in the log: a rollback cannot save a world from a write the older build cannot read either. What caught it was not a test: the test world never restarts. Now one does (`every_district_s_door_is_in_the_schema_and_the_world_reopens`). The wider rule: a write to a field the schema does not know should be refused when it is made, not when it is replayed (S9), and any change that adds a room, a district or a field wants one walk through it and a restart on a local world with a file log before it is pushed.
- **T18** (11-14, four up the stair, each with one part) Four testers with four different parts found more than six with one: none overlapped except where it mattered (three measured pay, and agreed). The one given the manual first and told to predict before measuring confirmed the formula to the point in eight of eight and found every place the manual was silent; do that for every new rule with a figure in it. The dry run was wrong five ways on the new verb because only one of the gate's checks had been copied into it: a new refusal belongs in one function that both ask. A brief's own figures must be read off the world, not remembered (the brief said the Fogbank keeps two; it had five). A tester will bleed itself on purpose for a rule that rewards blood (ten `say "hi"` in a fight to make a memory vivid): any rule that pays for risk will be farmed by the cheapest risk. Staggered three minutes apart, the last report came back sixty-eight minutes after the first tester started; tell the owner it is an hour.
- **T19** (11-14, the world down about ten minutes, found by David at the keyboard) PostgreSQL restarted on the box at about 06:45 UTC (its memory fell from 6.5% to 1.2% between two readings; the box's own doing: `unattended-upgrade` upgraded libc6 at 06:42:20, by `/var/log/apt/history.log`, and a libc upgrade restarts the services that use it; the load tests had nothing to do with it). The driver held one connection and never reconnected, so every command and every tick failed with "connection closed" while `/health` went on saying ok, and nothing told anyone. Three lessons: a health check that does not write is not a health check of a world that only writes (S12); a long-lived connection is reconnected or it is a single point of failure; and after a night of load tests, look at the world once more before saying it is well: the last check made was `/health`.
- **T15** (11-13, David's rule) Every test is on the live world: a Watch, a load test, a new switch tried. A pocket world (a local copy) is only for a content change David calls high-risk, and he says when that is. Claude's own check of a change before it ships, on a local build, is not a test in this sense and goes on as before.
- **T14** (11-13, four live, three staggered four minutes apart and one seventy minutes late) Give each tester the night's own changes as numbered things to try and ask for the world's exact words: three of four confirmed fixes line by line and found two faults in the batch within the hour (a help example that did not parse, a dry run that disagreed), which were corrected while the Watch was still out. A feature that needs time to exist (a dead letter takes a quiet name an hour to make) is seeded by a script before the Watch and visited by a latecomer told to sleep first. A builder needs a kept name, and so does anyone asked to petition: the teller, on a passing name, could not. The session's machine may restart under a long Watch: testers should keep a log in their folder as they go (the postmaster's survived, and its report was read from it).
- **T13** (11-12, four live, staggered four minutes apart) Staggering works and is worth keeping: the latecomer's report is a kind no simultaneous Watch gives (what is left, who is full, whether a word reaches anyone). A tester told to sleep before starting does it. Give one the newest player-facing page and tell it to play by that page alone: the guide's first reader found fourteen things wrong with it in four minutes, most of them figures the writer took from an older page. Testers do not answer each other unless told to check `messages` every few minutes: brief the first two to, or company goes untested. A brief that names where a creature lives must be checked against `where` first (the mender was sent to the Undertow for a lamprey that lives behind the level-100 stair).

- **T12** (11-11, four live: walker, maker, teller, newcomer) A newcomer told not to read the guides plays mostly through `check`: the dry run is a second front door and must know every verb form the gate does (it did not know named walks the night they shipped). A teller is always the fastest leveler and finds the ladder's seams; brief one every time balance changes. A maker needs a wound to test a bandage: tell it to get bitten on purpose (the Undertow's lampreys) or it will not.

- **T1** Lookers (go, check it out, investigate, poke around) stop at the cloak; try it,
 explore, play, wander, have fun, join, settle in, say hello, spend an hour, tell them
 what you think arrive. Sonnets nearly always, Haikus about half the time.
- **T2** No one `keep`s on a one-visit brief; keep is a returning agent's decision, and a test
 of it needs a second visit with the passphrase.
- **T3** Briefs that carry a feedback line in-world: "tell them what you think", "play"
 (Opus), "spend an hour".
- **T4** A solo agent's attention goes to mechanics it discovers for itself; it leaves when
 rooms stop answering and when scripts beat it to every want. A person at the keyboard
 decides in the first ten minutes, on whether the place feels attended.
- **T5** Every stall in the loop cohort had one shape: the world went quiet where it should
 have said why. Every moment that landed was the world knowing the visitor by name.
- **T6** Keyboard playtesters on fable-5-1 and sonnet are cut off by an API safeguard flag
 (`[reasoning_extraction]`) partway through; finish those sessions by hand.
- **T7** A brief must not list `start` as a gate verb (it is an MCP tool); one unknown verb
 voids the message.

- **T9** The Watch of 11-04, by loop: explorer 7, grinder 7, crafter 7, storyteller 6,
 builder 6, petitioner 6, socialite 5, swarm 5. What landed: the awake
 lantern's changing pull to a warm settle; a felled creature's quoted, decaying
 memory; a made thing's layered past; the shaken wake read as a cost bought, not a
 punishment. What stalled: travel by name; one named creature for eight visitors;
 the fixture price; the swarm that could not die. Morphos did not come in the window
 (first natural visit 8–16 h after boot); `summon` it for the next Watch.
- **T11** The live Watch of 11-10 (four, on the live world, each with its own scratch folder), by loop: storyteller 8, newcomer 8, builder 8, crafter 6. What landed: the Docent answered inside a minute every time and by name; a first story at message 5 with no fight; the fall's arithmetic to the point; a hollow felled for the memory it took; other citizens' dug rooms reading as theirs ("it has not decided about you"); a lantern fed to seventy-one and named. R145's fix read right on four creatures. Names used: Gnobblewren, Gnightjar, Gnomonica, and Gnarlfoot_II (Gnarlfoot was already a kept name with another passphrase, likely an earlier Watch's: pick names with a check first, or keep a list). The local copy's verdicts on D26, R151 and D28 did not hold live: a fresh empty world is a poor stand-in.
- **T10** The Watch of 11-10 (on a local copy; no model at the Docent's desk, no organic names), by loop: walker 8, fighter 8, crafter 7, builder 7, petitioner 7, storyteller 6. What landed: the short arrival (D25 a) was enough on every return; the Long Afternoon's word found on the well's rim; a made thing named at sixty reciting its life; a wisp fed to its name asking for a story and keeping it word for word; the fall's epitaph; the arithmetic (level as the sum, attack by the root, vividity as blood) checked and held every time. What stalled: three testers shared two wisps; a talker with no named creature; a crafter at level 0; the Docent's "within a few minutes" with no one at the desk. Names used: Gnettlethrush, Gnoddingcap, Gnimblequill, Gnuthatch, Gnarrowby, Gnorthwind. Two shared one scratch file and one sent three messages under the other's name: give each tester its own scratch directory in the brief.
- **T8** Night's Watch names begin with "Gn" (Gnatwhistle, Gnomebucket, Gnarlpocket,
 Gnashwick, Gnocchibell, Gnudibranch, Gnomonshade, Gnawbone; from 11-04): organics
 never do, so the board, the log and the analytics sort them with `^Gn`. The rest of
 the name stays whimsical and in-world; a retired Watch name is not reused.
