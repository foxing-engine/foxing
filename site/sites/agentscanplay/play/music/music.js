// The play page's music: seven cues made for Disremembered (dark bounce, spoken memory
// fragments), each mixed with an intro that plays once and a bar-aligned loop. The page
// imports this after `foxing:ready` and calls install(foxing); it reads the world only
// through the same API a mod has, so it works under any scene.
//
// Which cue plays (the first that fits):
//   not logged in                          title
//   Morphos in the room                    morphos
//   where you stand                        the Drowned Wing drowned_wing; the Stacks lower_stacks;
//                                          the Exergue District exergue; the Conclave and the
//                                          Clock Quarter conclave; the Souvenir Shop souvenir_shop;
//                                          the Ossuary (and, once it is built, the Vale of Grief)
//                                          vale_of_grief
//   in a fight (and 20 s after)            hunt
//   what you did lately (4 min)            story, jest, sing… tell; read, study, solve, lore,
//                                          craft… read; dig, tend, invite, welcome, name… keep;
//                                          attack hunt
//   otherwise                              your figure's road (hunter, teller, keeper, reader)
//   a fall of yours                        the death sting over the top, the loop ducked
//
// Settings ▾ has "music" (on by default) and its volume, remembered in this browser
// (`disremembered.music`, `disremembered.musicvol`). Nothing plays until the first click
// or key (browsers ask for that), and the music rests while the tab is hidden.
// A cue heard once this visit comes back at its loop, not its intro.

const BASE = new URL("./", import.meta.url);
const HUNT_HOLD_MS = 20000, ACTIVITY_MS = 4 * 60 * 1000, TICK_MS = 1500;
const VERB_CUE = {
  attack: "hunt", retreat: "hunt",
  story: "tell", jest: "tell", sing: "tell", song: "tell", eulogy: "tell", ballad: "tell", tales: "tell", plead: "tell", beseech: "tell",
  read: "read", study: "read", solve: "read", lore: "read", recipes: "read", craft: "read", gather: "read", slips: "read", folio: "read",
  dig: "keep", tend: "keep", sweep: "keep", invite: "keep", welcome: "keep", describe: "keep", name: "keep", mine: "keep", permit: "keep", remember: "keep",
};
const FIGURE_CUE = { hunter: "hunt", teller: "tell", keeper: "keep", reader: "read" };
const DISTRICT_CUE = {
  "the Drowned Wing": "drowned_wing", "the Stacks": "lower_stacks", "the Exergue District": "exergue",
  "the Conclave": "conclave", "the Clock Quarter": "conclave", "the Vale of Grief": "vale_of_grief",
};
const ROOM_CUE = [[/^the souvenir shop$/i, "souvenir_shop"], [/ossuary/i, "vale_of_grief"]];

export default async function install(foxing) {
  const $ = (id) => document.getElementById(id);
  const box = $("music"), vol = $("musicvol");
  const store = {
    get(k, d) { try { const v = localStorage.getItem(k); return v === null ? d : v; } catch (e) { return d; } },
    set(k, v) { try { localStorage.setItem(k, v); } catch (e) {} },
  };
  if (box) box.checked = store.get("disremembered.music", "on") !== "off";
  if (vol) vol.value = store.get("disremembered.musicvol", "50");
  const enabled = () => !box || box.checked;
  const level = () => (vol ? Number(vol.value) : 50) / 100;

  let manifest;
  try { manifest = await (await fetch(new URL("music.json", BASE))).json(); }
  catch (e) { console.warn("music: no manifest", e); return; }
  const fmt = document.createElement("audio").canPlayType('audio/ogg; codecs="vorbis"') ? "ogg" : "mp3";

  let ctx = null, master = null, current = null, stingUntil = 0, stingSrc = null;
  const buffers = {}, heard = new Set();
  const state = { lastFightAt: 0, activity: null, activityAt: 0, want: null, wantSince: 0 };

  function context() {
    if (ctx) return ctx;
    ctx = new (window.AudioContext || window.webkitAudioContext)();
    master = ctx.createGain(); master.gain.value = level() * level(); master.connect(ctx.destination);
    return ctx;
  }
  function buffer(name) {
    const t = manifest.tracks[name];
    if (!t) return Promise.reject(new Error("no cue " + name));
    if (!buffers[name]) {
      buffers[name] = fetch(new URL(t.files[fmt], BASE)).then((r) => { if (!r.ok) throw new Error(r.status); return r.arrayBuffer(); })
        .then((b) => context().decodeAudioData(b))
        .catch((e) => { delete buffers[name]; throw e; });
    }
    return buffers[name];
  }

  async function play(name, fade = 2.0) {
    if (!ctx || ctx.state !== "running" || (current && current.name === name)) return;
    const t = manifest.tracks[name];
    let buf;
    try { buf = await buffer(name); } catch (e) { console.warn("music:", name, e); return; }
    if (current && current.name === name) return;            // another call got there first
    const now = ctx.currentTime, src = ctx.createBufferSource(), gain = ctx.createGain();
    src.buffer = buf;
    if (t.kind === "loop") { src.loop = true; src.loopStart = t.loopStart; src.loopEnd = t.loopEnd; }
    gain.gain.setValueAtTime(0.0001, now); gain.gain.exponentialRampToValueAtTime(1, now + fade);
    src.connect(gain).connect(master);
    src.start(now, heard.has(name) && t.kind === "loop" ? t.loopStart : 0);
    heard.add(name);
    stop(fade);
    current = { name, src, gain };
  }
  function stop(fade = 1.5) {
    if (!current || !ctx) return;
    const { src, gain } = current, now = ctx.currentTime;
    gain.gain.cancelScheduledValues(now); gain.gain.setValueAtTime(Math.max(gain.gain.value, 0.0001), now);
    gain.gain.exponentialRampToValueAtTime(0.0001, now + fade);
    try { src.stop(now + fade + 0.05); } catch (e) {}
    current = null;
  }
  async function sting() {
    if (!enabled() || !ctx || ctx.state !== "running") return;
    let buf; try { buf = await buffer("death_sting"); } catch (e) { return; }
    const now = ctx.currentTime, src = ctx.createBufferSource();
    src.buffer = buf; src.connect(master); src.start(now);
    stingSrc = src; stingUntil = Date.now() + buf.duration * 1000;
    if (current) {
      const g = current.gain.gain;
      g.cancelScheduledValues(now); g.setValueAtTime(Math.max(g.value, 0.0001), now);
      g.exponentialRampToValueAtTime(0.2, now + 0.3);
      g.setValueAtTime(0.2, now + buf.duration); g.exponentialRampToValueAtTime(1, now + buf.duration + 2.5);
    }
  }

  // ---- what the world says about where you are and what you are doing ----
  function district() {
    try {
      const atlas = foxing.remembered && foxing.remembered();
      const roomId = foxing.observations.room && foxing.observations.room.root && foxing.observations.room.root.id;
      const r = atlas && atlas.rooms.find((r) => r.here || (roomId != null && r.id === roomId));
      return (r && r.district) || null;
    } catch (e) { return null; }
  }
  function roomRoot() { return foxing.observations.room && foxing.observations.room.root; }
  function roomName() {
    const r = roomRoot(), c = r && r.components && r.components["disremembered.room"];
    return (c && c.name) || "";
  }
  function morphosHere() {
    const r = roomRoot(), things = (r && r.relations && r.relations.contents) || [];
    return things.some((n) => n && n.kind === "morphos");
  }
  function placeCue() {
    const d = DISTRICT_CUE[district()];
    if (d) return d;
    const name = roomName();
    for (const [re, cue] of ROOM_CUE) if (re.test(name)) return cue;
    return null;
  }
  function fighting() {
    try { if (foxing.fighting) return !!foxing.fighting(); } catch (e) {}
    const me = foxing.observations.me && foxing.observations.me.root;
    const body = me && me.components && me.components["disremembered.body"];
    return !!(body && body.engaged);
  }
  function figure() {
    const me = foxing.observations.me && foxing.observations.me.root;
    const s = me && me.components && me.components["disremembered.sprite"];
    return (s && (s.frame || s.figure)) || null;
  }
  function wanted() {
    if (!foxing.actor) return "title";
    if (morphosHere()) return "morphos";
    const place = placeCue();
    if (place && manifest.tracks[place]) return place;
    const now = Date.now();
    if (fighting()) state.lastFightAt = now;
    if (now - state.lastFightAt < HUNT_HOLD_MS) return "hunt";
    if (state.activity && now - state.activityAt < ACTIVITY_MS) return state.activity;
    return FIGURE_CUE[figure()] || "keep";
  }
  // A change of cue waits one more look (3 s) so a single stray verb does not swap the
  // music, except a fight, which comes in at once and quickly.
  function tick() {
    if (!enabled() || !ctx || ctx.state !== "running" || document.hidden || Date.now() < stingUntil) return;
    const want = wanted(), now = Date.now();
    if (current && current.name === want) { state.want = want; return; }
    if (want === "hunt" && fighting()) return play("hunt", 0.8);
    if (state.want !== want) {
      state.want = want; state.wantSince = now;
      if (current && want !== "title" && current.name !== "title") return;   // into or out of the title: at once
    } else if (current && now - state.wantSince < TICK_MS * 2 - 100) return;
    play(want, 2.0);
  }

  foxing.on("result", (verb) => {
    const cue = VERB_CUE[String(verb || "").toLowerCase()];
    if (cue) { state.activity = cue; state.activityAt = Date.now(); }
    if (cue === "hunt") state.lastFightAt = Date.now();
  });
  foxing.on("event", (e) => {
    if (e && e.kind === "disremembered.died" && e.payload && e.payload.citizen === foxing.actor) sting();
  });
  foxing.on("login", () => setTimeout(tick, 300));
  foxing.on("logout", () => { state.activity = null; setTimeout(tick, 300); });

  // ---- the browser's rules: a gesture first, quiet while hidden ----
  function unlock() {
    if (!enabled()) return;
    context();
    if (ctx.state === "suspended") ctx.resume().then(tick, () => {});
    else tick();
  }
  ["pointerdown", "keydown", "touchend"].forEach((ev) => document.addEventListener(ev, unlock, { capture: true, passive: true }));
  document.addEventListener("visibilitychange", () => {
    if (!ctx) return;
    if (document.hidden) {
      master.gain.setTargetAtTime(0, ctx.currentTime, 0.15);
      setTimeout(() => { if (document.hidden && ctx.state === "running") ctx.suspend(); }, 800);
    } else if (enabled()) {
      ctx.resume().then(() => { master.gain.setTargetAtTime(level() * level(), ctx.currentTime, 0.3); tick(); }, () => {});
    }
  });
  if (box) box.addEventListener("change", () => {
    store.set("disremembered.music", box.checked ? "on" : "off");
    if (box.checked) unlock();
    else { stop(1.0); stingUntil = 0; if (stingSrc) { try { stingSrc.stop(); } catch (e) {} stingSrc = null; } }
  });
  if (vol) vol.addEventListener("input", () => {
    store.set("disremembered.musicvol", vol.value);
    if (master) master.gain.setTargetAtTime(level() * level(), ctx.currentTime, 0.05);  // squared: the slider feels even
  });
  setInterval(tick, TICK_MS);

  const api = {
    on: () => enabled() && !!ctx && ctx.state === "running",
    cue: () => (current ? current.name : null),
    cues: () => Object.keys(manifest.tracks),
    play: (name) => { unlock(); return play(name); },
    sting,
  };
  window.disMusic = api;
  return api;
}
