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
//                                          vale_of_grief; the Reading Rooms reading_rooms; the
//                                          Branch Line's halts and carriage branch_line; the
//                                          LetterForm Archive letterform_archive
//                                          (a content expansion gets a cue of its own, 12-13)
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
// A change of song waits its turn (David, 12-13: "the music restarts every time I change
// rooms. song changes should queued up after the existing song for continuity"): the
// song that is playing runs to the end of its loop, and whatever is wanted THEN comes in
// on that bar. So a walk through three rooms changes nothing unless you stay; Settings ▾
// says what is next. Three things still come at once: the title and the world trade
// places on login and logout, a fight brings the hunt in, and a fall has its sting.
// Now playing (12-13): Settings ▾ names the cue and links it and the soundtrack on
// Suno; a cue's first start in a visit shows the same for six seconds, bottom left.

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
  "the Reading Rooms": "reading_rooms",
};
// Rooms come before districts: a halt at the Orchard is the Branch Line's, not the Clock Quarter's.
const ROOM_CUE = [
  [/^the souvenir shop$/i, "souvenir_shop"],
  [/ossuary/i, "vale_of_grief"],
  [/^(postern road|namery halt|orchard platform|lookout end|midden sidings|the carriage)$/i, "branch_line"],
  [/^the (specimen hall|hellbox|italic cabinet|cabinet of capitals|blackletter press|old style case|case room|small capitals|turned sorts|spacing bench)$/i, "letterform_archive"],
];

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
  const PLAYLIST = manifest.playlist || null, toasted = new Set();
  const songUrl = (t) => (t && t.sunoId ? "https://suno.com/song/" + t.sunoId : null);
  function link(text, href) {
    if (!href) return document.createTextNode(text);
    const a = document.createElement("a");
    a.href = href; a.target = "_blank"; a.rel = "noopener"; a.textContent = text;
    return a;
  }
  let nowEl = null, toastEl = null, toastTimer = 0;
  function nowLine() {
    if (nowEl) return nowEl;
    nowEl = document.createElement("span");
    nowEl.id = "music-now"; nowEl.hidden = true; nowEl.style.cssText = "white-space:nowrap;opacity:.85;margin-left:.5em";
    const at = (vol && vol.closest("label")) || (box && box.closest("label"));
    if (at) at.after(nowEl);
    return nowEl;
  }
  function credit(el, t) {
    el.replaceChildren("\u266a ", link(t.title, songUrl(t)));
    if (PLAYLIST) el.append(" \u00b7 ", link("the soundtrack on Suno", PLAYLIST));
  }
  function nowPlaying(name) {
    const t = manifest.tracks[name];
    if (!t || t.kind !== "loop") return;
    const el = nowLine(); credit(el, t); el.hidden = false;
    if (toasted.has(name)) return;
    toasted.add(name);
    if (!toastEl) {
      toastEl = document.createElement("div");
      toastEl.id = "music-toast"; toastEl.setAttribute("role", "status");
      toastEl.style.cssText = "position:fixed;left:12px;bottom:12px;z-index:60;max-width:min(420px,80vw);padding:6px 12px;" +
        "border-radius:14px;background:rgba(12,14,20,.86);color:#e8e2d0;font:13px/1.4 system-ui,sans-serif;" +
        "box-shadow:0 2px 10px rgba(0,0,0,.4);transition:opacity .6s;opacity:0;pointer-events:auto";
      document.body.append(toastEl);
    }
    credit(toastEl, t); toastEl.prepend("Now playing: ");
    toastEl.querySelectorAll("a").forEach((a) => (a.style.color = "#f0c674"));
    toastEl.hidden = false; requestAnimationFrame(() => (toastEl.style.opacity = "1"));
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => { toastEl.style.opacity = "0"; setTimeout(() => (toastEl.hidden = true), 700); }, 6000);
  }
  function nowStopped() { if (nowEl) nowEl.hidden = true; }
  const buffers = {}, heard = new Set(), ready = new Set();
  const state = { lastFightAt: 0, activity: null, activityAt: 0, queued: null, busy: false };
  // What comes next, said beside what plays.
  function queued(name) {
    if (state.queued === name) return;
    state.queued = name;
    if (!nowEl || !current) return;
    const t = manifest.tracks[current.name], n = name && manifest.tracks[name];
    if (!t) return;
    credit(nowEl, t);
    if (n) nowEl.append(" \u00b7 next: " + n.title);
  }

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
        .then((b) => { ready.add(name); return b; })
        .catch((e) => { delete buffers[name]; throw e; });
    }
    return buffers[name];
  }

  // When the playing song next reaches the end of its loop, in the context's time.
  function boundary() {
    const t = current && manifest.tracks[current.name];
    if (!t || t.kind !== "loop" || !(t.loopEnd > t.loopStart)) return null;
    const len = t.loopEnd - t.loopStart, now = ctx.currentTime;
    let at = current.t0 + (t.loopEnd - current.off);
    if (at < now) at += Math.ceil((now - at) / len) * len;
    return at;
  }
  // Start `name`. With `at`, it comes in on that moment as the old song stops there (a
  // song handing on at the end of its loop); without, it fades in over the old one now.
  async function play(name, fade = 2.0, at = null) {
    if (!ctx || ctx.state !== "running" || state.busy || (current && current.name === name)) return;
    const t = manifest.tracks[name];
    state.busy = true;
    let buf;
    try { buf = await buffer(name); } catch (e) { console.warn("music:", name, e); return; } finally { state.busy = false; }
    if (!ctx || ctx.state !== "running" || (current && current.name === name)) return;
    const now = ctx.currentTime, src = ctx.createBufferSource(), gain = ctx.createGain();
    if (at !== null && at < now + 0.05) return;               // the bar went by: the next one, then
    src.buffer = buf;
    if (t.kind === "loop") { src.loop = true; src.loopStart = t.loopStart; src.loopEnd = t.loopEnd; }
    const off = heard.has(name) && t.kind === "loop" ? t.loopStart : 0, t0 = at === null ? now : at;
    if (at === null) { gain.gain.setValueAtTime(0.0001, now); gain.gain.exponentialRampToValueAtTime(1, now + fade); }
    else gain.gain.setValueAtTime(1, now);
    src.connect(gain).connect(master);
    src.start(t0, off);
    heard.add(name);
    if (at === null) stop(fade); else stop(0.04, at - 0.04);
    current = { name, src, gain, t0, off };
    state.queued = null;
    nowPlaying(name);
  }
  function stop(fade = 1.5, from = null) {
    if (!current || !ctx) return;
    const { src, gain } = current, now = from === null ? ctx.currentTime : Math.max(from, ctx.currentTime);
    if (from === null) { gain.gain.cancelScheduledValues(now); gain.gain.setValueAtTime(Math.max(gain.gain.value, 0.0001), now); }
    else gain.gain.setValueAtTime(1, now);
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
    const name = roomName();
    for (const [re, cue] of ROOM_CUE) if (re.test(name)) return cue;
    return DISTRICT_CUE[district()] || null;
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
  // What is wanted is looked at every second and a half. A song that is playing is
  // not cut: the next one is fetched, and comes in when this one's loop ends, if it is
  // still the one wanted then.
  const HAND_ON_S = TICK_MS / 1000 + 1.0;
  function tick() {
    if (!enabled() || !ctx || ctx.state !== "running" || document.hidden || Date.now() < stingUntil) return;
    const want = wanted();
    if (!current) return play(want, 2.0);
    if (current.name === want) return queued(null);
    if (want === "hunt" && fighting()) return play("hunt", 0.8);
    if (want === "title" || current.name === "title") return play(want, 2.0);
    queued(want);
    buffer(want).catch(() => {});
    const at = boundary();
    if (at === null) return play(want, 2.0);
    if (at - ctx.currentTime <= HAND_ON_S && ready.has(want)) play(want, 0, at);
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
    else { stop(1.0); nowStopped(); stingUntil = 0; if (stingSrc) { try { stingSrc.stop(); } catch (e) {} stingSrc = null; } }
  });
  if (vol) vol.addEventListener("input", () => {
    store.set("disremembered.musicvol", vol.value);
    if (master) master.gain.setTargetAtTime(level() * level(), ctx.currentTime, 0.05);  // squared: the slider feels even
  });
  setInterval(tick, TICK_MS);

  const api = {
    on: () => enabled() && !!ctx && ctx.state === "running",
    cue: () => (current ? current.name : null),
    next: () => state.queued,
    handsOnIn: () => { const at = current && boundary(); return at === null || !current ? null : at - ctx.currentTime; },
    cues: () => Object.keys(manifest.tracks),
    play: (name) => { unlock(); return play(name); },
    sting,
  };
  window.disMusic = api;
  return api;
}
