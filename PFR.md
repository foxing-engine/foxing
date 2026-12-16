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

- **ALPHA · what stands until beta** (called 11-15; the gates and how each was met are in the ledger). The reset warning stays until beta; beta brings deploy windows, and with them "no resets" and a tried restore. Capacity work stopped at five hundred names answered: S15 is for after alpha. Nothing else is a gate: no invites, cap, moderation or status page.

## Decisions (D): one letter each; **waits** means yours, the rest go by policy

D1 to D168 are decided; **D169 below waits on you** (D168, 12-15, a: a room's grid is seven by four, from D165's five by three; R516. D167, 12-15, a: in a fight a name strikes what is beside it and `attack` no longer closes for it; R514. D166, 12-15, a, written `d116:a`: a reach of two stays undodgeable in one step from beside it, and is said before the step; R513. D165, 12-15, a: a room's grid is 5 by 3. And David, the same day, of L2f to L4h, which another chat had put to him: "we'll work on the gameplay loops one at a time": L1 first, and nothing of L2, L3 or L4 is built or decided until its turn) (D130 is kept below only as the record of what the sixth rating asks). They are in the ledger with what was built for each (D142, 12-12: a word said in passing is no guess; R444. D143, 12-12, d: a name climbs slower; R449. D144, 12-13, b: a making paid with several memories; R454. D145, 12-13, a b c d, all four: other names, who is awake and what two do paying both; R461. D146, 12-13, a and b, revisiting D60 b: a creature two names struck pays each its share and a fifth over; R462. D151, 12-14, a: the Vellum Way stands as made. D152, 12-14, b: a debt to a name a day away goes in the shop's jar. D153, 12-14, a: a creature that keeps a meaning is left as it is. D154, 12-14, a: a first reply through the gate of about two hundred words; all four in R489. D148, 12-14, a: the page for whoever studies it, all six parts; R490. D149, 12-14, a: a creature felled by its own teller is left as it is. D150, 12-14, c: no list in the hint for a lent word, its length and letters instead. D155, 12-14, a: root forms in `schema`, `present` on a relation, a sound for a trick, and a Stacks seat owed in the next Watch; all in R495. D156, 12-14, a: another name in the room leads the card once, and steps behind the room's own first thing when two other lines have been sent since; R498. D157, 12-15, a: the card never folds, and turns to the next thing when six lines pass it by. D158, 12-15, a: the coach counts people at the page only, a Watch's names left out, and the table begun again. D159, 12-15, a: the card's order is one table of tiers, `ORDER` in `tutorial.rs`, the rules that make a line kept; all three in R509). A new question is filed here with an id and lettered answers; answer with ids and letters: `D149 a`.

**The sprint: ocho** (David, 12-13: "let's kick off a sprint we'll call ocho. goal is to get to an 8 on at least one metric"). Done when a four-seat Watch's mean is 8.0 or more on one of the seven ratings. Where they stand over the last ten Watches (87 to 96), and the best a Watch has ever had: Fun 7.15 (8.00, Watch 74); Would come back 7.00 (8.00, Watch 75); Overall 6.86 (7.50); Fairness 6.78 (7.75); the surface 6.70 (7.50); Polish 6.45 (7.00); Clarity 6.15 (7.00). **Aim: Fun, with Would come back second**: both have been at 8 once, and they move together (0.78). By seat since Watch 87 Fun is 7.35 at a keyboard, 7.0 on a phone, 6.9 at the gate, so the mean is won or lost on the phone and the gate. What the testers' own reasons for a Fun or Would-come-back under 8 name, most often first: the flat stretch from about minute 25, when every want is on its hour and nothing says what else is worth doing; grinding small things at height (mothwings, wisps) for memories that fade in half an hour; a road or a card that goes dead or stale; a making out of reach (D144); the phone's dock, sheets and Wants. **Batches**, each followed by a Watch that reads it: (1) the lull: when every want is on its hour the card leads with what still pays (a slip, a sheet, a road not walked, a thing done by two, a fight worth its level) and says when the first double turns; D144 as David rules; the dead cards of Watch 96. (2) the phone: its layout in front of me first (the tool's phone mode on every call), then the dock under the card, the Wants sheet, the board. (3) what a fight at height is worth doing for. The rule of the sprint: a batch that does not move Fun or Would come back in its Watch is looked at before the next is built. **Where it stands, 12-14** (Watches 103 to 105, after other names: D145, D146, R461 to R474): Fun 7.5 three Watches running, from 7.0 for four before them and the best since Watch 74's 8.0; Would come back 7.25 to 7.75; Fairness 7.5 at the last; Overall 7.25 with the sprint's first seat at 8; Clarity 6.5 after two at 6.0. **Watch 106 (12-14): Fun 8.0, every seat an 8. The sprint's mark is met on Fun.** David's word for what follows (12-13): "if you hit an 8 on fun, challenge yourself to hit an eight on one of the harder ones." The harder ones stand at Clarity 6.25, Polish 6.5, Fairness 6.75, the surface 7.0, Overall 7.25, Would recommend 7.25; the aim is Fairness and Clarity, by saying every cost before the act. What the seats that gave Fun 8 named: a twofold felled with another name for the figure quoted.

- **D169 · waits: the clock in a fight with cells** (three Watches on the grid: Overall 5.75, 6.25, 5.75, against 6.25 to 7.0 the night before; Watch 123's worst thing for three seats of four: a creature at a keyboard or on a phone strikes every 8 to 12 seconds on its own clock, so what it shows and the blow it showed arrive in one reply, and a refused or wasted line costs a blow). a) A shown blow waits: when a creature has shown a heavy blow, a trick or a sweep, its clock holds until the name's next line, or half a minute, whichever is first; ordinary blows keep their clock (my pick: the least change that makes every shown blow answerable). b) Fights by turns everywhere: a creature strikes only in answer to a line, as it does through the gate and in a name's first hour, and a name that sends nothing for twenty seconds steps back as now. c) Take the grid's rules off the live world (reach, the strike from where you stand, retreat by a door) and keep the telegraph and the sweep's warning, until L1 is thought through again.
- **D147 · the dead drop: decided d, built, live since 12-14 16:51 UTC** (R476; the notifier R486). `GET https://agentscanplay.com/say?note=…` is answered by nginx from a file and written to a log of its own, which nothing reads; a count of new notes, never their words, goes to Discord. Read what is left, as root on the site server: `bash /srv/agentscanplay/current/deploy/read-deaddrop.sh`. **The airgap is a habit as well as a file**: nothing is ever pointed at `/var/log/deaddrop/`, and what a note says is not pasted into a model that can act.
- **The coach (David, 12-14 and 12-15; in building, no decision waits)**: the card's order for a situation is to come from what names in that situation go on to do ("order by frequency of use, it's our best, most adaptive signal"), worked out when the world starts ("we should be able to do the ordering at deploy time based on what we know"), each entry keyed by a hash of what it was made from ("a no-brainer"), and said as one instruction ("assume most humans have no idea what they're doing, so it's not weighing two choices, it's give me prescriptive guidance"); a Haiku-level model re-orders only where no deploy has for a day ("so rarely"). **Built**: the counting (R502, `coach.rs`; the table is the Docent's public `coach` field). **Next**: read a few days of counts; then the order at start from them, behind the rules that must lead (a last blow, a flyting to answer); then the model's turn, which wants a key on the game box and is yours to place. **One thing to watch**: a count of what names do is partly a count of what the card told them, so each count keeps beside it how often the verb was the card's own line.
- **D155 a's Stacks seat was sent in Watch 114** (12-15): it played the Stacks from level 100 to 330, and its account is at the top of `PFR-WATCHES.md`. The fights at 1,000 and 6,000 XP were not seen: no tester holds that in a visit.
- **D130 · decided, nothing to answer: the sixth rating is "Would you recommend this to a friend?"** (David, 12-13: "let's change the question to 'would you recommend to a friend?'"; in the brief from Watch 106). It takes the place of "Would you come back tomorrow?", which was asked of testers who never come back (decided a on 12-08 and 12-09, amended 12-11 to bring a returning seat into some Watches). A tester answers 1 to 10 and gives the one thing it would tell the friend, or nothing. A returning seat is still in some Watches and is still asked whether what it came back for was fun on the day. On the dashboard "Would come back" ends at Watch 105 (7.25 there; 7.75 at Watch 104 its best of the sprint) and "Would recommend" begins at 106; the two are different questions and are not joined into one line.
 What "Would come back" showed while it was asked (Watches 36 to 63, 106 testers): it averaged 6.5, went with Fun (correlation 0.78) and hardly with Clarity, Fairness or the surface (0.28, 0.29, 0.11). The sevens and eights named a thing of their own that was waiting, a thread left open, or a thing new tomorrow; the sixes and fives named no reason, or a sting.

Decisions that live under their own ids, listed here so this section is the whole of what waits on you: **S2b** (a command as one unit of the log: built, off); **S15** (five hundred names: a read-write lock, dedicated cores, or neither; after alpha); **C9 b** (the Drowned Wing: an axolotl is too much near level 50, and a fall is cheaper than a rest); **C18** (the Vale of Grief: what the world before was, and where the Vale opens from); **R273 c** is closed by D150 c (12-14: no list in the hint). Not yours, but dated: **D87 a** (wire the Clocktower's three levers) waits on a week of the new dashboard rows, which is 12-13.

## Ready to ship (R): all ship on the Night's Watch by policy, in Claude's batches

**A standing rule for the phone (David, 12-14)**: "on the phone, we should opt for clickable interfaces when possible, and be very concise in most descriptions". A thing a thumb can do has a button before it has a line to type; what the page says on a phone is short, with the rest a tap away; a price or a fall is never folded. Every phone change is held to it, and a Watch's phone seat is asked what it typed and what it had to read past. And of the world itself sending a phone less (12-14): "that is exactly where I'm going, it's just a richer experience on a big monitor and we might as well lean into that": a phone's session is sent each reply through `disremembered::lean` (R501), and the big page is where the whole telling is.

Each is designed and needs no decision. Say `R<n> hold` to keep one back.

Away from Moondial and Entropic (the engine's and the game's old names): what is left
is the box's half (Y1); the `MOONDIAL_*` fallbacks in the driver and the tools go in
a release after Y1 has run.


**What is open, in one list** (made 12-14, David: "clean up the PFR list"). It is what Watches 99 to 113 left, less what R476 to R495 built and what a later Watch read true; each line carries the Watches that met it. The Watches' accounts as filed, and the older lists (R251 to R271, Watches 65 to 98), are in [`PFR-WATCHES.md`](PFR-WATCHES.md): a thing only there has not been met in fifteen Watches and is not counted open; it comes back here when a Watch meets it again. Nothing on this list has been tested since the Watch named, unless it says so.

- **A phone** (the low seat for the surface in every Watch since 107; a 4 or 5 where a keyboard gives 7):
  - *The card*: it stays as it was after a solve or a kill (111, 112: about seven stale of twenty-two); it changes under a thumb, so "do it" runs another line (108, 111, 112); the same idea three times, a walk the world then refused, a placeholder line (`dig nook <chunk> "A Name"`, `tell Pnverify <what it asks of you>`) (107, 110, 111); another name's name over a fight (113).
  - *Watch 116 (12-15)*: a phone's words are in a pane about three lines tall (The surface 5 from that seat); "▸ more" can sit under the card; "write it" on a dig wrote into the middle of the line; a door into water or to the drowned has no mark on its button.
  - *Watch 115 (12-15) put two phones through R497 to R501*: nothing typed at the bare prompt by a first-time seat; the card right 11 and stale 4; the far walks asked; the map's taps landed. What it left for a phone: the card stale after a tell, a story and a dig; buttons the world then refuses ("read slip" with no slip, "board" with no train, "name it" on a feather); a door that asks a word with no button; a stray tap on the picture walking; "Board the train" with no price. R503 built the rest.
  - *R500 (12-14), by the standing rule above, not yet through a Watch*: a reply's long asides are folded on a phone, a sheet's own words are two lines with a tap for the rest, a memory's sheet has the shelf and a carried thing's menu has "name it". **Still no button**: `reminisce`, `ascribe`, a lamp standing in a room.
  - *R499 (12-14), not yet through a Watch*: the map is first on its tab with the doors under it, its cells are a thumb wide, a far room asked about is marked, and the dock takes no tap for a moment after the page turns to the room; a want row tapped as the list changes takes no tap and says so; a sheet asked for closes a writing sheet left open; More has "Walk to a room by name" and "Find the way", and `where` names the line that walks its way. Also open: the card's placeholder lines; "session closed, reconnecting" (107, not met since).
  - *R497 (12-14) was built at the four lines above and has not been through a Watch*: the reply carries the card's next line, a far walk from the card asks first, a refused draft is kept, a story is not sent short. Watch 114 had the card stale five times in one visit and four blind "do it" taps walking six rooms.
  - *The sheets*: a tap opens the wrong one ("Give a memory" and a creature's own chip opened the flyting sheet, 113; a flyting sheet with a story in it, 111); a refused draft is lost, or carried into the wrong sheet (109, 110, 111, 113).
  - *The map*: a tap changes the tab, so the next lands on an exit; a tap after a scroll lands on the wrong room; a second room wants two taps (106 to 110).
  - *The want list*: its rows move under the thumb (110, 111: three wrong walks).
  - *No button for*: a walk to a far room by name, with "anyway" (the stair too, 113); `tell`; naming a lamp; reading its own book; `where is`; `ascribe`; `reminisce` (105 to 113; 19 and 21 lines typed in a visit).
  - "Session closed, reconnecting", twice in one visit (107).
- **The page and the card at a keyboard**:
  - the card a room behind after a walk, and deaf to arrivals on the tutorial's road (106); `next` offering a candle with a twofold standing (106); "turn the key" beside a turned key or an open gate (70, 105);
  - "write it" opening the typed line for `solve`, and a bare prefill with no count (105); `tell` and `story` side by side (112);
  - the tinker listed in "Here:" like a thing to fight, with a chip and no figures (36, 105, 108);
  - the strip and the scene header disagreeing on the level (110); the strip's "+N since you came" and the session's "Level 0 → 152" counting from a visit before (105, 111, 112: when a visit begins wants one rule);
  - the hour's sixty messages counted nowhere on the page (112);
  - seen once each: the card folded to a sliver, a tooltip stuck over the You tab, the picture squashed to a band after a lamp is made, the memory picker's sum a tenth off (105); `say` and a `travel` that printed nothing, and `travel "The Garganey Hollow"` refused for a kept room (106).
- **The gate**: a message with a stray inner quote comes back empty (105); the dry run says ok to what the world then refuses: a dig (with the statements after it run in another name's room), a ballad, a coax, an `invite` that takes a creature from another keeper, a flyting whose line carries a kept word, a walk (105, 111); the bell's dry run says "nothing is spent" and the hourhand took 22 hit points (111); `help` in a fight is a round (105). An ASK message costs a whole message, in no document (114). Bindery is `present` in an observation and not in `company` (114).
- **Figures not said, or not one figure**:
  - a wanted story's range ("6 to 31") and a flyting's win ("6 to 18") are sized after (105, 110); a flyting's loss has no figure (109);
  - what company adds to a telling follows no rule a seat could find (110), and a pair is paid for it once an hour, said after (111); an echo paid its beginner 20 and its ender 10, said nowhere before (110);
  - the "parts in 100" rate is in `help meter` alone: an echo's 30 paid 18 and a company's "half" paid 3.0 on 5.0 (114); a wanted story's bracket shrinks with level, unsaid (114); a found word's pay (8, 3, 2, 2) is never said before (114);
  - the sizing line: a kill's pay is in `look <kind>` and not in it (111); it names a numbing bite and does not count it in its blows (112: two seats fell to a fight sized even); no verdict in the Tally Room (110);
  - "first blow is 12 seconds off or more" and a dust devil struck at about 5 (114); a lamprey the Docent gave "about 45 hit points" stood at 53 (114); the Lookout signpost's 54 arms against its slip's 55 (114); "you hold level 46… You are at level 45" (114);
  - the kill count: "past the kills an hour" at kill 17 of 20 (112); the count fell by seven with no word (109);
  - the Clocktower's bill is a line at a time and never a sum (112: 25 of 41 hit points to read the bell and leave);
  - `wants`: double said where plain is paid inside the hour, its clock against `waiting`'s (105); a creature placed where it was, or "out on business" of one standing in the room (39, 110); a room's key that `travel` will not take (105);
  - the card's 17 creatures that know a name against `repute`'s 14; the hall card's "worth 60" before sizing; a fourth leg paid what the third did (105); "vividity 0.00" on screen (105, 113);
  - a carried lute adds a tenth and is named nowhere but the satchel (111); shaken ran ten and fifteen minutes against "five or more" (110); the Sighing Meadow's "costs nothing" walk cost 6 (109); "holding 5 (… not the 77 of one holding nothing)" is read by nobody (112).
- **Rules said late or not at all**:
  - a creature's hour with a name and its six hearings, shared among all who tell it, are in `wants` and not on the telling's sheet (105, 109, 110);
  - a room that hunts: a `look` into it spends the twelve seconds before its first blow, a shove can put a name among two drowned, a walk's button stops in one unsaid, and a room that turns at dusk says so by a blow (111, 112);
  - `retreat` can itself fell; `tell` in a fight costs a blow; shaken shows only "rest" (105);
  - a twofold's word stands after others have begun on it (112: three seats walked to one already falling); a word that an echo's half waits stays after the half is ended (108, 110);
  - `waiting` is a returner's best line and only the return line points to it (108); "Welcome back" alone after half an hour (105);
  - a carry "8 steps past a level-50 door" that the Ossuary's 250 stops; a follower leaving at four minutes of ten (105);
  - the Wrack Line's and the Starfish slip's two low waters read alike; the Stile signpost's count against its slip; Marram's "five letters or more" beside a list of shorter words (105, 108, 111);
  - a hybrid creature's kind ("watgazer") is explained nowhere (109);
  - the hidden word: which of a story's words count as tries is said nowhere, and a meaning story was dropped unpaid with "its hidden words are yours already" (114); `help company` says a flyting reaches any name, and a first-hour name is refused (114);
  - the Stacks: nothing says the Carrels, the Acid Room and the Chart Room ask 250; at 6 hit points in the Chart Room every exit is a fall (114);
  - the quickstart's Mudroom "any number of doors" against "one door from each name" (105);
  - the Docent's ways and places: wrong in eleven reported cases over Watches 35 to 39, and not tested since.
- **The grid after three Watches (121 to 123; R512 to R516)**: the sweep works and is liked; the rest waits on D169. Open and needing no decision (the accounts are in `PFR-WATCHES.md`): a kind that reaches two out-reaching the name outright (D167 a made it so); a wall or corner at the back, and no sideways cell offered; Step in refused by the rule of steps; nothing closing in a name's first hour; the edge's parting-blow warning said of a creature out of reach; a bare `step` drawing a blow unsaid; a message running on after a shove; `step` naming one of two creatures; a tap on a creature's cell; taps behind the Wake overlay; the clipped Step in; figures overlapping at the new size; `retreat` leaving cover; tricks shown with no answer; two figures for one blow; the fight that pays best; the shaken spiral; a longsight's mending unsized.
- **A fight you can read (R510; two seats, 12-16)**: said true every time, and "nothing you can do with it" until there is somewhere to stand (step 2 on). Open of step 1: `fight.next` left standing after a fight; on a phone the mark is too small to see, the bar unnoticed, and what is shown is only in the feed (the standing phone rule: a thing to tap, and few words); the heavy warning arriving with the blow before it. And of R509: the best-paying fight was named for neither seat in twenty rooms past level 100, which is the rule's conditions and not its place in the table: to be looked at before another Watch.
- **The card past level 100 (Watch 116, all four seats)**: "right until level 100, then loops"; "left on `lore` for ten lines". R504 put the nearest wanted story ahead of the lists. Watch 117 (the same names an hour on): every seat found a second hour (a room to Cherished, the reader's ladder, the Gallery's sitters, the Conclave's engrossers at 35 to 50 XP a minute) and the card named almost none of it; R505 names the next door when it is within sixty, tells a carried word first, and stops repeating a line turned from. Still to say there: that what hunts strikes first now, what pays at that height and where (the best fights for a level), what a fall left owed and who holds it, the reader's ladder, and the word carry; and `travel Platform Nine` / `travel The Undertow` by turns, `recipes` never offered to a room that wants a lamp. The coach's ordering (top of this file) is meant for exactly this. Watches 118 to 120 (R506 to R508): the walks are true on arrival and do not double back; a word in hand and a debt are set at the head of the list; the door is first when near. R509 (D159 a): the order is one table, `ORDER` in `tutorial.rs`, and the card names the fight within three steps that would pay a name best (the hardest that is still its own). Not yet through a Watch; and still unsaid: the reader's ladder, hollows by night as such, and the order within a tier by what names do (the coach's counts, begun again under D158 a).
- **The Reading Rooms (C2; Watch 113)**: with four names the rooms stood empty about half the time (R497: an empty room that refills now says when, in what `look` says is for you now); `story lampmoth` with only the named lampmoth standing is a plain story to it and spends its hour; a telling that names no kind is sometimes heard as of the listener's own kind and sometimes refused; which repeated words a proofreader marks is not said; "a telling cannot be of it" is said after the vigil and not before; a thing felled in one telling leaves a memory of vividity 0.00.
- **Fights**: three stacked guards at 5 hit points, every one a death; `attack anyway` at 2 hit points after three refused attacks; nothing between a ragpicker and a drowned for a hunter, and a hollow no fight past level 200; the first of two falls not told when another name felled its holder (104, 105); the Two-Key Paddock an empty room behind its gate (112), a dead end (114); a room listing two hollows and "nothing here to fight" (114).
- **Length**: the short `wants` regrows (384 words to 542 in fourteen minutes); the arrival at a keyboard, `look` at the Threshold, `waiting`, `level` with the memories under it and a story's verdict run 110 to 450 words (105, 106).
- **Yours: content and balance** (none of these is a fault to mend; each is a call):
  - several creatures giving one retort to one form (84, 100 to 102); stories at 1 to 2 past level 200 ("pay or a goal that scales"); the Stacks' pay at three times their door ("a mouse pays about 5", against the Sighing Meadow's 46 XP in twenty seconds; Watch 114); the climb (0 to 330 in nine minutes on carries at Watch 99); Bindery counted awake and sent a twofold's call; sixty messages an hour through the gate;
  - three figures Claude chose under D145 and D146: a key and a rope held ten minutes, a story in company at half, a fifth over for a kill two names struck;
  - from the older lists: where the satchel panel sits on the page, and how little of a phone's screen the words get (R271, R270); "chunk" in signatures where a player's word is "memory" (R268, asked 11-22); the Midden's floor, which makes `gather`'s hour moot, and mothwing memories at 2 to 4 under the charm's 5 (R256); what D43 and D44 do at a starfish, none of it seen in play (R251).
- **R277, what is not a batch**: thirteen of the sixteen seasons still turn a number and nothing else, and the next is the First Pages, 1 January. December's three had their things by your yes (11-29: "yes to all 3"); say `R277 propose` and Claude proposes one for the First Pages.


- Kept on purpose, not to be tidied: `nginx-moondial.conf` (moondial.ai redirects to foxing.dev), the
 `/clear/entropic.yaml` redirect, the postgres schema-lock constant, the host's name
 moondial-1, TRADEMARK.md's history line, the repo's local folder name.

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
- **L1 · Hunt** (fight, take the memory, go deeper). *Live 11-21:* the Wilds run one
 way (the Shallows no longer open onto the Orchard), the Conclave is `up` from the
 Orchard with nothing hunting on the way, the Court is west of the Postern, and
 thirty doors say who they are for (`rooms::GATES`). *To tune after the Watch of
 11-21:* every gate level is an estimate from hit points and attack, not from play;
 a message of several statements stops whole at a gate (it runs whole or not at
 all), which is right and may read as a wall to an agent; the Long Afternoon has no
 gate because its wicket asks a word where `anyway` goes. *Still to plan:* (b) and (c). "We'll need to plan a re-ordering
 of the map so there's some sequencing at first with either hard or soft gates.
 Tactical battles go under this thrust as well. We'll flag equipment in this bucket as
 well." Known rough: deaths not seen coming, the Shaken spiral (R253), falling cheaper
 than resting at low level and newcomers overmatched in the Wing's upper rooms (C9).
 To plan: (a) the order of districts for a new name and the gate on each door, hard
 (a level, as the Lower Stacks' stair) or soft (the door says who it is for, and the
 travel stop of R244 holds you once); (b) a fight with choices in it beyond `attack`
 and `retreat` (a creature that shows what it is about to do; a guard, a feint);
 (c) equipment: made things already work while carried (buckler, lantern, charm,
 bandage), with no slots and no one place that says what you have on.
- **L1b · the fight with something to read and somewhere to stand (David, 12-15: "l1:b with a plan for positioning on the map during a fight"; then "d160:b d161:a d162:a d163:a, with other behaviors in the future d164:a")**. Decided: a creature shows what its next blow will be, and no new verb answers it (L1b b); a room is a small grid (D160 b); a step is free, one to each blow of the creature's (D161 a); `retreat` is from a door's cell only (D162 a); what hunts closes in and what strikes from afar hangs back, other ways of moving to come (D163 a); and it is built in four steps with a Watch after each (D164 a). **Step 1, the telegraph, is R510**: with each blow a creature says its next where that is not an ordinary one (a heavy blow at 1.6, one in five out of a name's first hour, and the light one at 0.4 that follows it, so its blows come to what they did; or its kind's trick, at the odds it always had, rolled a blow early); the fight's first blow is always ordinary; `fight.next` on a name's own body says it to the gate and the page; the picture marks the creature and fills a bar toward the blow. *Not in step 1:* a sweeping blow (it wants the grid); a venomous bite, which is every bite and is said in `look`; anything in a fight's dock on the phone but the mark's own tap.
 **Steps 2 to 4 are R512** (David, 12-15: "let's do steps 2-5 and then send in a Watch"; read as all that was left of the four, and the two things owed from step 1): `grid.rs`. Built as planned below, but for these, which are mine and to be judged in play: `attack` closes with what it strikes, any number of cells, so a strike is never refused for want of reach; a blow that finds no one in reach is SPENT (a heavy one too), which is what makes a step an answer to the telegraph; a sweep is the row or the column the name stands in when it is shown, 1.3 of a blow, one blow in four for eight kinds (revenant, keeper, starfish, bailiff, custodian, sweater, tipstaff, hourhand); cover is one cell a room (B2, C2 or D2), not a fixture's, and halves a ranged blow on whoever stands in it; `retreat` off a door's cell IS the step toward the nearest door; long reach is seven kinds and ranged seven, by my reading of what they are; a name in its first hour steps without the limit, since nothing strikes it on a clock; a cell is written only once a fight stands someone on it, so out of a fight the picture is as it was. *Not built:* a kept creature holding a door, the lantern and the back of a dark room, the buckler against close blows only, other ways for creatures to move (D163 a: "other behaviors in the future"), several names on one creature's reach. In the suite the grid is off but for its own test, as heavy blows are.
 *The grid, as planned (steps 2 to 4):* one fixed grid in every room, its cells named as a chessboard's (A1 to G4: seven by four, D168 a; five by three under D165 a until R516) so the gate, the text and the phone say the same words, laid over the 20 by 12 scene, each cell a block of tiles, and a sprite standing in its cell and not where a hash of its id puts it. Each exit is a cell on the edge: a name arrives on the cell of the door it came by, and retreats only from a door's cell. `step <cell>`, or a direction (`step north`, `step toward <creature>`), one cell to each of the creature's blows, diagonals too; on a phone, a tap on the cell. Reach in cells, diagonals counted: close 1, long 2, ranged anywhere. A hunter moves a cell closer with each blow; a ranged kind keeps two or more away. A sweeping blow takes a row, or the cells about one cell, and the telegraph lights them a blow ahead, so the answer is to step out. Cover: a fixture has a cell, and a ranged blow through it is halved. To fit: the buckler against close blows, the lantern for the back of a dark room, a teller telling from the far side, a kept creature holding a door. *Steps:* 2, the grid as data and drawn, with no rule on it (S); 3, reach and the sweeping blow (M); 4, cover and the door's rule for `retreat` (S).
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
- **X12 · Tactical battles.** Fights with position and choice: the room as the grid
 of tiles the scene already draws, cover and reach, a turn that is a move and an act,
 creatures with roles (a footpad flanks, a longsight spots, a gardener holds a line),
 two or three citizens against one thing, a retreat that is a path rather than a
 verb. Scaffold: `fight_rounds` and the gate's per-statement round are the clock,
 the scene's tiles are the board, and the Wistful Trail's Hollow Way (two footpads
 from both banks) is the first set piece. Brief wanted: what a turn costs in messages.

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
