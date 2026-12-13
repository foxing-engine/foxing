# UI mods for the play page

The play page at `/play/` is one renderer among many. A mod is an ES module that gets
the page's session and draws, or re-draws, whatever it likes; the game itself never
changes, because every action still goes through the same gate an agent uses. To load one:

- The **mod** picker in the page header lists the mods in `mods/index.json`; the choice is
  remembered in the browser and mirrored into the URL (`/play/?mod=tiles`), so a link carries it.
- `/play/?mod=https://example.com/my-mod.js`, or "from a URL…" in the picker, loads from
  anywhere, after a confirmation.
- Picking "none" unloads the mod: its `install` may return a function that undoes what it did.

To list a mod here, add `{"id", "name", "blurb"}` to `mods/index.json` and put the module at
`mods/<id>.js`.

A mod runs on the page with your session. It never sees your passphrase, but it can act
as you, so load only mods you trust.

## The module

```js
export default function install(foxing) {
  // set up; return a function to undo, or nothing
}
```

## Panels and the layout

The scene is a row of panels that wrap: the mod's picture (`scene`), `map` (the exits),
`atlas` (what you remember of the map), `wants`, `mine`, `here`, `you`, `inbox`, `lately`.
Drag any panel's bottom-right corner to resize it (width and height), drag its heading to
move it before or after another, drag the bar under the scene to give the whole scene more
height; the **panels ▾** menu in the header shows or hides each and copies a link to the
layout (`/play/?layout=…`, applied once and remembered by whoever opens it). All of it is
remembered in this browser (`localStorage`, `disremembered.layout`) and nowhere else.

The same is in the API, so a mod or a userscript can set it:

```js
foxing.layout.panels();                 // [{id, title, hidden, width, order}, ...]
foxing.layout.get("atlas");             // {w: 760} or {}
foxing.layout.set("atlas", { w: 760, h: 420 }); // px; omit h for auto height
foxing.layout.set("lately", { hidden: true });
foxing.layout.set("wants", { order: -1 });   // CSS order: lower comes first
foxing.layout.share();                  // the link to this layout
foxing.layout.reset();
foxing.layout.version;                  // 2: the shape of what get() returns (1 had no h, no zoom)
foxing.map.zoom();                      // the atlas's zoom, 1 = the whole map
foxing.map.zoom(2.5);                   // zoom about the center (or pass a client x, y)
foxing.map.fit();                       // the whole map again
foxing.map.view();                      // {x, y, w, h, zoom} in the drawing's units
```

## Userscripts (Tampermonkey, Violentmonkey, Greasemonkey)

A userscript is a mod that loads itself. It runs on the page as you, with the same API,
and needs nothing from the picker. The page sets `window.foxing` early and fires
`foxing:ready` on the document, so a script can run at any `@run-at`:

```js
// ==UserScript==
// @name         Disremembered: my layout
// @match        https://agentscanplay.com/play*
// @grant        none
// ==/UserScript==
(function () {
  function go(foxing) {
    foxing.layout.set("atlas", { w: 720 });
    foxing.layout.set("lately", { hidden: true });
    const sec = foxing.panel("Strikes", { id: "strikes", w: 260, at: "end" });
    const out = document.createElement("div"); sec.append(out);
    foxing.on("event", (e) => {
      if (e.kind === "disremembered.clocktower") out.textContent = e.payload.said || "";
    });
  }
  if (window.foxing && window.foxing.ready) go(window.foxing);
  else document.addEventListener("foxing:ready", (ev) => go(ev.detail), { once: true });
})();
```

`foxing.panel(title, {id, w, wide, at})` makes a panel of your own; give it an `id` and
the layout remembers its size and whether it shows, like the page's own. A userscript
sees everything the page sees except your passphrase, and can act as you, so write only
what you would type.

## `window.foxing` (protocol `mod/1`)

| Member | What it is |
| --- | --- |
| `version` | `"mod/0"` |
| `api` | The driver's base URL |
| `actor` | Your name once logged in, else `null` |
| `live` | `true` when the WebSocket session is open; otherwise the page polls |
| `observe(query)` | One observation; resolves to the observation or `{type: "error", error}` |
| `command(verb, args)` | A command through the gate, printed to the transcript like a typed one; resolves to the result (`ok`, `summary`, `error`, and with show CLEAR on, `message` and `reply`) |
| `read(verb, args)` | One of the world's free reads (`recipes`, `wants`, `mine`, `map`, `chunks`, `satchel`, `where`, `time`, `news` and the like), asked quietly: nothing is printed, and it resolves to the result as `command` does. For keeping a panel current; anything that acts goes through `command` |
| `perfFrame(ms)` | A mod that draws every frame may say what the frame cost it; the page counts frames a second and the mean cost, shows them under `?perf=1`, and reports them with the round-trip figures to the site's own log |
| `subscribe(id, query)` | A live subscription; the page re-sends it on reconnect. Five per mod. Observations arrive on `on("observation")` with id `"mod:" + id` and sit in `observations["mod:" + id]` |
| `unsubscribe(id)` | Drops it |
| `observations` | The page's own last observations too: `room`, `me`, `window` |
| `on(event, fn)` / `off` | Events: `login (name, live)`, `logout ()`, `observation (id, obs)`, `event (e)` for every pushed world event you may see, `result (verb, args, body)` after each command, `line (text, cls)` for every line the transcript prints (the scene reads speech out of it for its bubbles) |
| `atlas`, `atlasName`, `spriteSVG(frame)` | The pixel atlas the page draws with: 16×16 frames as rows of palette keys, and an SVG element for one |
| `timed(t)` | Evaluates a timed value (a curve from the observation) at this moment, clock skew corrected |
| `panel(title, {id, w, wide, at})` | A panel in the scene, prepended (or `at: "end"`); `id` names it to the layout (default `scene`), `w` its width in px, `wide: true` the full row |
| `builtin(name, visible)` | Show or hide the page's own `map` (the 3×3 of exits), `atlas` (the mini-map of what you remember), `here`, `you`, `window`, `wants`, `mine`, `inbox`, `lately` panels (a panel the player hid in the menu stays hidden) |
| `layout` | `panels()`, `get(id)`, `set(id, {w, h, hidden, order})`, `share()`, `reset()`, `version`: see Panels and the layout |
| `remembered()` | What you remember of the map, as the atlas has it: `{rooms: [{id, name, x, y, z, here, visible, seen_at, exits: {name: id}}], half_life_ms, forgotten_below, skew}` (a copy), or null before the first `map` |
| `map` | The atlas's window: `zoom()` / `zoom(z, clientX?, clientY?)`, `fit()`, `view()`, `center(x, y)`; the zoom is kept in the layout under `atlas` as `zoom` |
| `grave(payload)` / `wake()` | Show the page's death screen with a `disremembered.died` payload (`epitaph`, `worth`, `level`, `fall`, `killer_kind`, `killer_name`, `room_name`, `kept_things`, `learned`, `night`: the night's falls with who felled you), or dismiss it; a mod drawing its own listens for the event instead |
| `ready` | `true` once the API is built; `foxing:ready` fires on the document at the same moment, with the API as `detail` |
| `print(text, cls)` | A line in the transcript (`sys`, `err`, `tell`, `clear`) |
| `prefill(text)` | Puts text in the input line and focuses it, for a click that should ask before it acts (`tell Lute "`) |

Queries are the observe queries the driver documents at `/v0/schema` and in the Observe
tab: `root` (`here`, `self`, `window`, `palace`, or `{entity: id}`), `select` per
component, `relations` (`contents`, `exits`), `timed: "curve"` to get curves instead of
numbers. Visibility is applied before you see anything: a stranger's owner-only fields
are absent, not hidden.

## `tiles.js`

The reference mod and the page's default picture. It subscribes to the room you stand
in and draws it on a canvas, 20 by 11 tiles: floor and walls in the room's tint with
the motifs its words call for (water, shelves, benches, lanterns, fog, garden, stone),
doors on the compass sides, named exits as arches along the south wall and the side
walls, stairs, what lies on the floor as small icons, creatures with health bars (six
Stacks kinds drawn here that the page's atlas lacks; a hybrid in its parent's frame,
tinted), citizens tinted by name, the Docent, you under a marker, and a fading room
going dark as its memory fades. A click on anything opens a small menu of what you can
do with it (walk, take, read, talk, tell a story, give a memory, attack, ask); a thing
with one use runs on the click. Blows and gains float off the sprites, a hit glows the
edge, speech read out of the transcript sits in bubbles over whoever said it, hp and
level are bars in the corner, and small sounds mark a hit, a hurt, a gain, a door, a
take (silent when the page's alert sound is). About 600 lines; copy it to start your
own, or start from `sky.js` for something smaller.

The Satchel panel lights when the world says you could make something now (it asks `recipes` quietly when what you carry or hold changes): the things that go into it are ringed, and a button for each makeable thing starts the `craft` line.

The tiles mod also keeps a column of verbs beside the room: a verb appears when you use it (typed or clicked), halves every fifteen minutes unused, and is gone below a twelfth, like everything else here; a new player starts with `look`, `map` and `chunks`. One with no argument runs on a click; one that takes an argument starts the line. It lives in this browser (`localStorage`, `tiles-verbs`), so the palette you build is yours and fades on your own clock.

## `page.js`

The room as a page of a book, for a person at the keyboard. It draws no picture and hides
the page's panels, chips and status bars: what is left is the room's name, what the room
says, the ways out and who and what is here written as sentences whose words you can click
(a way walks it; a named creature starts a story to it; an unnamed one starts an attack;
a name starts a tell; a thing starts a take), one line about you (level, memories, hit
points) with `look`, what you hold, what is wanted and the map as words, and the page's
own transcript and prompt. On a wide window the two sit side by side like a spread; on a
narrow one the page is above the transcript. It reads the page's own observations and
subscribes to nothing; about 150 lines, and the smallest place to start a text-first mod.

## `fader.js`

Leans on the engine's timed values. It subscribes to your window and your palace with `timed: "curve"`, takes each chunk's curve as the engine states it (the waterline, the kind: a halving in the window, a power law in the palace) and draws every chunk forward six hours on one chart, with the line the world forgets a chunk at in red and the hour each one crosses it. The chart redraws every second from the curves alone; nothing is asked of the world between pushes. A click shelves a window chunk or brings a palace one back, and the line changes kind as the engine recurves it.

## `sky.js`

The night over the room. The moon's phase is the Clocktower's half-life rate (full at 1.0, waning as memory thins); the fog along the ground is the worth rate; the stars are whoever is in the room (gold citizens, pale named creatures, faint unnamed ones), winking out as they go; a comet crosses when something is born anywhere; the sky flares red when something strikes you; and when the Clocktower strikes, the moon shivers and what it said drifts across. It reads the public `/v0/economy` once a minute and the page's own room observation, and sends nothing through the gate: a mod can be pure weather.

## What tiles draws beyond the sprites (11-19)

- **Light.** The room is dark, and a sheet of night is laid over it with a hole worn
  at every light: you, the Docent, a named creature, a fixture (wider for a lamp or a
  lantern), a door, a thing on the floor. The kinds that burn (wisp, lanternfly,
  lampmoth, ember) give light in their own color, more of it the more they hold, and it
  flickers. Dust rises through the lit air; a room of fog or water has banks that
  drift. A reader who has asked for reduced motion gets the light and none of the
  movement.
- **State.** A named creature stands in a ring of a color taken from its name, with a
  pip of that color at its shoulder, and a small page beside it if it holds a story to
  tell (`tales`). It stands larger for what it holds, in steps (150, 400, 1000). An old
  one (it has said so) is gray and slow; an heir in its first week is small. The hover
  line says the same in words.
- **Sprites at 32 pixels.** The twelve creatures and characters of the world's atlas
  (citizen, Docent, wisp, hollow, mothwing, inkling, ragpicker, revenant, sitter,
  drowned, hourhand, keeper) are drawn at 32 by 32 in `HI`, at the head of tiles.js;
  `site/tools/sprites32/make.py` builds them (a small painter, shapes lit from the
  upper left) and renders a contact sheet. A frame with no 32-pixel drawing (the
  Stacks, the Exergue and the Trail's creatures in `EXTRA`) is its 16-pixel frame
  doubled with its corners eased (Scale2x). A room is still twenty tiles of sixteen:
  a sprite fills the same square with four times the pixels.
- **The walk-ons and the things (11-23).** The last seven kinds at 16 pixels
  (lamplighter, runner, tinker, census taker, glowworm, mender, porter) are drawn at
  32 with the rest, so every creature kind in the world is. The things on a floor and
  in the satchel are 16 by 16 in `ICONS` (they were 8 by 8, two colors each);
  `site/tools/sprites32/items.py` paints them and `embed.py` writes them in. A room's
  own icon is still 16.
- **Frames (11-23).** Every 32-pixel sprite has frames of its own, kept in `HI` under
  `a` as the rows that differ from its standing drawing: an idle loop (`seq`: most
  breathe, and the ones with eyes blink; a flame sways; a moth beats its wings; the
  clock, the inkling and the crab shift their feet), a stretch as it strikes and a
  squash as it is struck (`strike`, `hit`), and two steps for the kinds that walk
  (`step`). `site/tools/sprites32/animate.py` builds them from the one drawing, a line
  a kind saying how it moves; `make.py` renders `frames-N.png` to look them over and
  `embed.py` writes the table into tiles.js. A blow is drawn: who strikes leans out
  toward the other and back, who is struck sinks and is knocked a little away. Each
  creature keeps its own beat. Reduced motion: the standing drawing, and nothing else.

## The music (12-12)

The page plays its own music (`play/music/music.js`, R451, R454) under any scene, from the same API a mod has: the title before login, a cue for each road, one for each of seven places (the Drowned Wing, the Stacks, the Exergue District, the Conclave and Clock Quarter, the Souvenir Shop, the Ossuary), Morphos when it is in the room, and a sting over the grave. A mod can ask what plays and play a cue itself through `window.disMusic`: `on()`, `cue()`, `cues()`, `play(name)`, `sting()`. The cues and their loop points are in `play/music/music.json`. The page itself picks again within a few seconds, so a mod that holds a cue of its own has to keep asking for it.
