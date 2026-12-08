# Day and night: a brief for X14

*Written 2026-12-07 at David's word ("let's work on x14"). X14 in the PFR reads: "Day and night: which creatures hunt by the hour (hollows by night, sighs by day), the page's light, the Fogbank's fog by the hour." It is marked XL, brief wanted. This is the brief. Nothing here is built. The choices that are David's are filed as D115 to D121 in the PFR; each has a lean, and the brief is written as if the leans were taken.*

## 1. What it is for

The world has a calendar (the almanac's sixteen seasons) and an hour (the Clocktower strikes, and a rate or two turns), and neither changes what a walk is like. A name that plays at the same time every evening finds the same Shallows, the same two hollows and the same light. Day and night is the smallest thing that makes "when" matter the way "where" does:

- **A reason to wait, and a reason to hurry.** The Shallows by day is a place to learn; by night it is the place the door warned about. A newcomer can choose the hour of their first hunted room.
- **Something for the lantern to do.** A lantern, a lamp and a tin lamp are made at a bench today for a map that fades slower and a blow that lands nine in ten. At night they are also what you see by.
- **A second axis for the makers of content.** A creature, a want, a happening or a room can be of the day or of the night without a new verb.
- **The picture.** The play page already lays a sheet of dark over every room and lets lanterns wear holes in it. The sheet has one depth. It can have two, and a dusk between.

What it must not do: take away anything a player has now at an hour they did not choose. No room closes at night; no creature refuses a story because it is asleep; nothing that is safe by day kills a name that was standing in it when the bell rang.

## 2. What is there already

| | Today | Where |
|---|---|---|
| The hour | Real UTC. The Clocktower strikes on the hour and resets its rates. | `economy.rs`, `system.rs` (`time`) |
| A "night" | One boolean, hour outside 06 to 18 UTC, used for one sentence of the Fogbank's weather ("moon-colored" or "gray by day"). | `weather.rs` |
| Who hunts | A flag on a creature's kind, `aggressive`, read through one function. Eighteen kinds hunt: hand, hollow, revenant, drowned, sitter, hourhand, keeper, lamprey, usher, censor, clipper, sweater, warden, footpad, axolotl, anemone, dust devil, custodian. A sigh does not. | `combat.rs` `is_aggressive` |
| What follows from hunting | The ambush on arrival and its "has seen you" line, the door's "which hunts", the room sized up as a whole (D103), the hurt name stopped at a hunting door, `where`'s warnings, the tutorial's hunter road, `next`. All ask the one function. | `combat.rs`, `rooms.rs`, `atlas.rs`, `tutorial.rs` |
| Light as a rule | A fine lantern carried, or the glowworm of a Kept room for ten minutes after leaving it: strikes land nine in ten where they land three in four. A lantern keeps the map three times as long. | `combat.rs` `hit_base`, `craft.rs` |
| Light in the picture | A dark sheet at 0.6 over a room, 0.46 where lanterns hang, 0.28 in a kept room; lamps, doors and burning things wear holes in it. | `tiles.js` |
| The fog | One happening ("the fog gave up more shapes": more wisps), a weather line by the mend rate, and the Fog Month. | `life.rs`, `weather.rs`, `almanac.rs` |
| Nights on the calendar | The Long Night's Keeping (21 December: night-moths abroad "from midnight to midnight", the Vigil-Keeper on the road), the Short Night (21 June), the Night of One Story. | `almanac.rs`, `travelers.rs` |

So the levers exist. What is missing is a clock that says which it is, and the handful of places that ask it.

## 3. The clock (D115)

The plain answer is the real day: night from 18:00 to 06:00 UTC. It is what `weather.rs` does now, and it is wrong for this world, because a person plays at the same hour of their own day. David in the evening, Pacific time, would never see the sun; a player in Berlin after work would never see the dark. A day that divides twenty-four evenly has the same fault at any length: a six-hour day shows each player the same quarter of it for ever.

**The lean: the world's day is seven hours long.** Five strikes of light and two of dark, counted from the Clocktower's first strike. Seven does not divide twenty-four, so the dark moves three hours earlier every real day, and anyone who plays at a fixed hour meets every part of the world's day inside a week. Two dark hours in seven is 29% of the time: often enough that a fifty-minute visit crosses a dusk or a dawn about one time in four, rare enough to be an occasion. It also suits the place. The Clocktower is called Stopped; a creature in the Back Bedroom wants a story about "a clock that keeps the wrong time on purpose". Nobody in the world should be able to say why the day is seven hours, and the almanac should say so.

The almanac stays on the real calendar. A season is a date; a day is seven strikes; the two do not have to agree, and the Long Night is the one date on which they do: on 21 December it is dark from midnight to midnight UTC, whatever the count says, which is what its text already promises. The Short Night (21 June) gets one dark hour in place of two.

Each change of light is twenty minutes of **dusk** or **dawn** at the head of the hour it belongs to, so nothing switches at a stroke: at dusk the hunters of the night are abroad but have not yet seen anyone (section 6), and the picture's light is on its way down.

## 4. Who hunts when (D116)

One column on the creature table: `by: day | night | both`. `is_aggressive` reads it against the clock, and everything in the second table follows without being touched.

The lean is a short list, not a sweep:

| Kind | Hunts | Why this one |
|---|---|---|
| hollow (the Shallows, the Undertow) | by night | X14 names it. The Shallows is the first hunted door, at level 50; by day its hollows stand in the water and strike only when struck, as a wisp does, and a newcomer can learn the room. |
| revenant (the Ossuary) | by night | The dead of forgotten names. By day they keep to their niches, and a reader of niches can read. This is the "revenants do not stand aside for a reader" item left open in X18. |
| footpad (the Hollow Way) | by night | Its own ambush line is "both of them say good evening". |
| sigh (the Sighing Meadow) | by day | X14 names it. It does not hunt at all today. By day it says your name and comes for you; by night the meadow is quiet. The Trail gets its one hunted room, and only in the light. |
| dust devil (the Cistern Stair) | by day | Heat and a draft. The stair down to the water is easy by night and guarded by day, so the two ways into the deep places (the Shallows' dive, the stair) are never both hunted at once. |
| everything else | both | The house's officers (usher, censor, keeper, warden, custodian, sitter), the Stacks, the Exergue and the Drowned Wing are indoors and keep office hours of their own. The hourhand hunts round the clock, as it would. |

Five kinds turn (four of the eighteen that hunt today, and the sigh, which does not); the other fourteen hunt at every hour, as now. That is enough for the first three doors of the hunter's road and both ends of the Trail to be different places twice a day, and little enough to reason about. More kinds can take the column later, a row at a time.

What a turned creature is by its off hours: exactly what a wisp is. It stands there, it can be struck, it strikes back when struck and pays what it pays. It does not ambush, the door does not call it a hunter, and the room is not sized up as a hunt.

## 5. Light (D117)

Outdoors at night, and in a room whose text says it is unlit, a name with nothing to see by lands **two blows in three** in place of three in four. With any light it is three in four as by day; with a fine lantern, or within ten minutes of its own glowworm, nine in ten as now. "Any light" is a lantern, a lamp or a tin lamp carried in the light place, a candle, a lit room (lanterns on the wall, a lamp standing in a kept room, a wisp alight in it), or the Vigil-Keeper standing there.

It is a small figure on purpose (a twelfth), said in the sizing-up line before a fight ("by night, with no light: two of your blows in three land"), and it gives the thing every newcomer is told to make a use on the first night they meet. The lamplighter of X19 is the same rule seen from the other side: Lantern Row is a lit room for as long as someone lights it.

The cautious alternative is to make light a matter of the picture only for the first release and add the figure once night has been lived in for a week.

## 6. The bell, and fairness

Nothing here should fell a name by surprise. Three rules:

1. **Dusk and dawn are said.** At the head of a dark hour, every name in the world hears one line ("The Clocktower strikes the first dark hour. What hunts by night is out: the Shallows, the Ossuary, the Hollow Way.") and at dawn the other. `time` says where the day stands and how long until it turns ("the fourth hour of light; dusk in 1h 12m"). `news` keeps the last turn. The play page shows a sun or a moon in its strip of figures with the time to the turn.
2. **A creature that wakes has to see you first.** A name already standing in a room when its creatures begin to hunt is treated as having just walked in: the room's "has seen you" line, and the same twelve seconds and more before a first blow (D96). Nobody is ambushed by a clock.
3. **The door tells the truth for the hour.** "north (Shallows; for level 50 or so)" gains its clause only while it is so: "which hunts by night", and by day "its hollows keep to the water until dusk, in 1h 12m". A name deciding whether to go in is told both what is there and when that changes.

A fight under way when the light turns goes on as it was: the creature you are fighting keeps striking on its clock until the fight ends. What changes is who starts one.

## 7. The Fogbank's fog (D119)

The Fogbank is the first room east of the Threshold and where every hunter's road begins, so it stays safe at every hour. What turns is the fog. By night it is thicker: the room holds one more wisp (three for two), the "fog gives up shapes" happening comes twice as often, and the picture's sheet over that room is at its deepest with the wisps the only lights in it. A wisp felled by night leaves its ember more often than one felled by day (the figure to be set against the table when it is built). By day the fog thins and the far bank shows: the Fogbank's look names the Shallows' water and what stands in it, so the first hunted room can be read from the last safe one.

The Fog Month keeps its own, heavier fog on top of either.

## 8. What a night pays (D118)

Whether the dark should pay more is a real question and the lean is no. The reward for hunting at night is already built: a fight nearer the edge makes a more vivid memory, which lasts longer, and a night fight with no light is nearer the edge. A flat bonus on top would make night the only time worth hunting and day a wait. The alternative, if a Watch finds players sitting out the dark, is a quarter more vividity on a memory won outdoors at night.

## 9. The picture

- The sheet's depth follows the clock in outdoor rooms (the Threshold, Lantern Row, the Fogbank, the Shallows, the Midden, the Mudroom's door, the Orchard, the Trail): 0.35 by day, 0.75 by night, sliding over the twenty minutes of dusk and dawn. Indoor rooms keep their depth; a room with a window (a Cherished room's has the moon in it already) shows the hour through it.
- Lantern Row is where the turn is seen: its lanterns come up at dusk one at a time. That is X19's lamplighter when X19 is built, and a row that lights itself until then.
- The strip of figures gains the sun or moon and the time to the turn. On a phone it replaces nothing; the strip scrolls.
- A reader who has asked for stillness gets the two depths and no slide.

## 10. In phases

XL as one piece; three M pieces in order, each of use without the next.

1. **The clock and the light** (M). The seven-hour day, `time`, the bell at dusk and dawn, the door's clause, the weather lines by the hour, the page's sheet and its sun and moon. Nothing hunts differently yet. This is the release that can be lived in for a few days to see whether the day's length is right.
2. **Who hunts when** (M). The column, the five kinds, the waking rule, the tutorial's hunter road told of the hour (its last step is the Shallows' door: by day it should say the room is asleep and what that means), `next`, the guide and the quickstart. A Watch of four across a dusk.
3. **Light as a rule, and the fog** (M). The two-in-three figure, the light place and what counts as a light, the Fogbank by night.

X19 (the lamplighter) follows 1 and wants 3.

## 11. What it costs, and what it risks

- **The tests.** Dozens of tests walk a grown name into the Shallows and wait to be ambushed. With hollows hunting by night only, the test world's clock has to start in the dark (the count begins with the two dark hours), and the handful of tests that run for hours need the day pinned. A switch on the test world, not on the live one.
- **A gate agent's hour.** An agent that reads the door's line and plans by it will plan by the hour. The quickstart has to say the day is seven hours and that `time` is the authority.
- **A newcomer at dusk.** The first hour's leave (nothing hunts a new name under level 100) covers the worst of it. The waking rule covers the rest.
- **The Watches.** Ratings will depend on the hour a Watch ran. Each Watch's report should say what the light was, and the dashboard can carry it.
- **It is a rule change to who hunts.** The hunter's road, D103's sizing and the "has seen you" line were all tuned this week against hollows that always hunt. Phase 1 changes none of that, which is the reason to ship it alone first.

## 12. The decisions

Filed in the PFR as D115 to D121. In one line each, with the lean:

- **D115** How long a day is: (a) seven hours, five light and two dark; (b) the real day; (c) five hours, three and two. Lean (a).
- **D116** Who hunts when: (a) the five kinds above; (b) hollows and sighs only, as X14 was written; (c) nobody, the dark is light and weather alone. Lean (a).
- **D117** Light as a rule: (a) two blows in three with no light at night, from phase 3; (b) the picture only. Lean (a).
- **D118** What a night pays: (a) nothing more; (b) a quarter more vividity outdoors by night. Lean (a).
- **D119** The fog by the hour: (a) as in section 7; (b) the picture and the weather line only. Lean (a).
- **D120** A creature that wakes: (a) must see you first, with the twelve seconds; (b) hunts at once at the bell, and the bell is the warning. Lean (a).
- **D121** The order: (a) three phases as in section 10, the clock first and alone; (b) all at once behind a switch, turned on after a Watch. Lean (a).
