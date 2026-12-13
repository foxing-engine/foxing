#!/usr/bin/env python3
"""A person at the keyboard or on a phone, for a Night's Watch: drives the real play page in a browser.

usage: watch_kb.py <YourFolder> <Name> 'line' ['line' ...]

Each plain line is typed key by key into the page's prompt and Enter is pressed, as a person would.

THE PAGE STAYS OPEN between your calls, as it does for a person: one visit, one page, until you
have been quiet for twenty minutes. The header of each call says which it is:
  "=== ..., a fresh visit"     the page was opened and logged in just now (the first call, or the
                               browser was lost): the card and the transcript start over
  "=== ..., the same visit"    the page you left, as you left it, N seconds later

Special lines:
  @phone           (first line only) use a phone-sized screen, 390x844, and touch
  @click:TEXT      tap the button, tab, card button or link that reads TEXT (a whole label before a
                   part of one; an open sheet first, then the card, the dock, the tabs, then the
                   rest). The tap is a real one at the middle of the thing: if something else lies
                   over it, you are told what the tap landed on.
  @clickxy:X,Y     tap at a point of the page (from a screenshot); says what the point holds
  @scroll:N        drag the open sheet (or, with none open, the words) N pixels: 300 is down a
                   third of a screen, -300 back up
  @write:WORDS     type into the writing sheet that is open, and send it
  @card            print the card whole: its line, its reason, its buttons
                   ('@click:the card' taps the card itself: a card that has folded to a
                   sliver opens)
  @key:ArrowUp     press one key (ArrowUp, Tab, Escape, ...)
  @wait:N          wait N seconds (40 at most), and print what came
  @shot            take a screenshot now (one is always taken at the end of a call)
  @page:/guide/    open another page of the site and print its words (the first 4000 letters)
  @reload          close the page and open it again, as a person coming back would
  @quit            end the visit and close the browser

After every tap or line the harness waits for the reply (up to 15 seconds) and for the page to go
quiet, then says in words what is on screen: the card as it reads NOW, the buttons, the tabs.

The passphrase is kept in <YourFolder>/pass.txt (made on the first call). Everything printed is
appended to <YourFolder>/kb-log.txt. Screenshots: <YourFolder>/shots/NNN.png.

The page is served from this checkout and talks to the live world; the browser runs with CORS
off for that, which is fine for a local harness and nothing else. (Rewritten 12-10: the first
one lived in a scratch folder and went with it.)
"""
import functools
import http.server
import json
import os
import secrets
import socket
import socketserver
import subprocess
import sys
import threading
import time
import urllib.request

SITE = os.environ.get("KB_SITE", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "site", "sites", "agentscanplay"))
IDLE_S = 20 * 60

STATE_JS = r"""() => {
  const vis = (e) => { if (!e) return false; const r = e.getBoundingClientRect(); const s = getComputedStyle(e); return r.width > 2 && r.height > 2 && s.visibility !== 'hidden' && s.display !== 'none' && r.bottom > 0 && r.top < innerHeight; };
  const txt = (sel) => [...document.querySelectorAll(sel)].filter(vis).map(e => e.textContent.trim().replace(/\s+/g, ' ')).filter(Boolean);
  const one = (sel) => { const e = document.querySelector(sel); return e && vis(e) ? e.textContent.trim().replace(/\s+/g, ' ') : ''; };
  const out = [];
  const code = one('#first-code'), why = one('#first-why') || (txt('#first-steps code').length ? 'pick one: ' + txt('#first-steps code').join(' | ') : '');
  const folded = (document.querySelector('#first') || { classList: { contains: () => false } }).classList.contains('stale');
  if (folded) out.push('[the card has folded itself to a sliver, six of your lines having left it unchanged: it still reads "' + (document.querySelector('#first-code') || {}).textContent + '". Its buttons cannot be tapped while it is folded; \'@click:the card\' taps the sliver, which opens it]');
  else if (code || why) out.push('[the card reads: ' + code + ' :: ' + (why.length > 230 ? why.slice(0, 230) + '… (@card has all of it)' : why) + ' || card buttons: ' + (txt('#first button').join(' | ') || 'none') + ']');
  const ask = [...document.querySelectorAll('.ask')].filter(vis)[0];
  if (ask) out.push('[a row asks: ' + ask.textContent.trim().replace(/\s+/g, ' ').slice(0, 120) + ' || its buttons: ' + [...ask.querySelectorAll('button')].map(b => b.textContent.trim()).join(' | ') + ']');
  const sheet = document.querySelector('#thumb-sheet.open');
  if (sheet && vis(sheet)) out.push('[a sheet is open: ' + (one('#thumb-sheet .ts-head') || '?') + ' :: ' + one('#thumb-sheet .ts-sub').slice(0, 200) + ' || its buttons: ' + txt('#thumb-sheet.open button').join(' | ') + ']');
  const w = document.querySelector('#thumb-write');
  if (w && vis(w)) out.push('[the writing sheet is open: ' + one('#thumb-write .tw-head') + ' :: ' + one('#thumb-write .tw-why') + ' || ' + one('#thumb-write .tw-count') + ']');
  const dock = txt('#thumb-dock button'), tabs = txt('#thumb-tabs button');
  if (dock.length || tabs.length) out.push('[dock buttons: ' + (dock.join(' | ') || 'none') + ' || tabs: ' + (tabs.join(' | ') || 'none') + (one('#now-strip') ? ' || strip: ' + one('#now-strip').slice(0, 150) : '') + ']');
  else { const chips = txt('#verbbar button'); if (chips.length) out.push('[chips: ' + chips.join(' | ') + ']'); }
  const inp = document.querySelector('#in');
  out.push(inp && vis(inp) ? '[the prompt is on screen]' : '[the prompt is NOT on screen]');
  const over = [...document.querySelectorAll('#welcome, .overlay, #grave, dialog[open]')].filter(vis).map(e => (e.id || e.className) + ': ' + e.textContent.trim().replace(/\s+/g, ' ').slice(0, 260) + ' || buttons: ' + [...e.querySelectorAll('button')].filter(vis).map(b => b.textContent.trim()).join(' | '));
  for (const o of over) out.push('[over the page: ' + o + ']');
  return out.join('\n');
}"""

FIND_JS = r"""(want) => {
  // A chip in a row that scrolls sideways counts as on screen: a thumb would
  // drag the row, and the tap below brings the chip under it first.
  const vis = (e) => { const r = e.getBoundingClientRect(); const s = getComputedStyle(e); return r.width > 2 && r.height > 2 && s.visibility !== 'hidden' && s.display !== 'none' && r.bottom > 0 && r.top < innerHeight; };
  const label = (e) => e.textContent.trim().replace(/\s+/g, ' ');
  const bare = (t) => t.replace(/^[^A-Za-z0-9"`]+/, '').trim();
  if (/^(the )?card$/i.test(want)) { const c = document.querySelector('#first'); if (c && vis(c)) { const r = c.getBoundingClientRect(); return { x: r.left + Math.min(40, r.width / 2), y: r.top + Math.min(6, r.height / 2), text: 'the card', lands: '', dragged: false }; } return null; }
  const pools = ['#thumb-write', '#thumb-sheet.open', '#welcome', '#first', '#thumb-dock', '#thumb-tabs', 'body'];
  const kinds = 'button, [role=button], a, summary, select, .tb, .cmd, code.run, label';
  for (const exact of [true, false]) for (const p of pools) {
    const root = document.querySelector(p); if (!root || (p !== 'body' && !vis(root))) continue;
    for (const e of root.querySelectorAll(kinds)) {
      // In a sheet or the dock, a button below the fold is one drag away: it counts.
      const shown = (x) => { const r = x.getBoundingClientRect(); const cs = getComputedStyle(x); return r.width > 2 && r.height > 2 && cs.visibility !== 'hidden' && cs.display !== 'none'; };
      if (!(vis(e) || ((p === '#thumb-sheet.open' || p === '#thumb-dock') && shown(e)))) continue; const t = label(e); if (!t) continue;
      const hit = exact ? (t === want || bare(t) === want || t.toLowerCase() === want.toLowerCase() || bare(t).toLowerCase() === want.toLowerCase()) : t.toLowerCase().includes(want.toLowerCase());
      if (!hit) continue;
      let r = e.getBoundingClientRect(); let dragged = false;
      // Under the edge of a row or of the dock (both drag under a thumb): bring it
      // into view first, as a thumb would, and say so.
      const mid = { x: r.left + r.width / 2, y: r.top + r.height / 2 };
      const out = ['.td-row', '#thumb-dock', '#thumb-sheet .ts-body'].some((q) => { const k = e.closest(q); if (!k) return false; const c = k.getBoundingClientRect(); return mid.y > c.bottom - 2 || mid.y < c.top + 2 || mid.x > c.right || mid.x < c.left; });
      if (mid.x < 0 || mid.x > innerWidth || out) { e.scrollIntoView({ block: 'nearest', inline: 'center', behavior: 'instant' }); r = e.getBoundingClientRect(); dragged = true; }
      const x = r.left + r.width / 2, y = r.top + r.height / 2;
      const top = document.elementFromPoint(x, y);
      const lands = top && (top === e || e.contains(top) || top.contains(e)) ? '' : (top ? (top.id ? '#' + top.id + ' ' : '') + label(top).slice(0, 80) : 'nothing');
      return { x, y, text: t.slice(0, 120), lands, dragged };
    }
  }
  return null;
}"""


def daemon(folder, name, port, phone):
    from playwright.sync_api import sync_playwright
    os.makedirs(os.path.join(folder, "shots"), exist_ok=True)
    pw = open(os.path.join(folder, "pass.txt")).read().strip()
    handler = functools.partial(http.server.SimpleHTTPRequestHandler, directory=SITE)
    socketserver.TCPServer.allow_reuse_address = True

    class Quiet(http.server.SimpleHTTPRequestHandler):
        def __init__(self, *a, **k):
            super().__init__(*a, directory=SITE, **k)

        def log_message(self, *a):
            pass

    site = socketserver.ThreadingTCPServer(("127.0.0.1", 0), Quiet)
    site_port = site.server_address[1]
    threading.Thread(target=site.serve_forever, daemon=True).start()
    del handler
    st = {"last": time.time(), "page": None, "seen": 0, "fresh": True, "left": time.time(), "shot": len(os.listdir(os.path.join(folder, "shots")))}
    p = sync_playwright().start()
    browser = p.chromium.launch(args=["--disable-web-security"])
    ctx = browser.new_context(viewport={"width": 390, "height": 844}, has_touch=True, is_mobile=True) if phone else browser.new_context(viewport={"width": 1400, "height": 900})

    def lines():
        # A word set in another face (italic, small capitals, blackletter, turned) is
        # marked as the page's own label for it says, since a transcript has no faces:
        # [italic: l]. (Watches 72 and 75: "5 of 9 sheets are unsolvable by text".)
        return st["page"].evaluate("() => [...document.querySelectorAll('#log .line')].map(l => { const c = l.cloneNode(true); for (const f of c.querySelectorAll('.lf')) { f.textContent = '[' + (f.getAttribute('aria-label') || f.textContent) + ']'; } return [l.className, c.textContent]; })")

    # (Watches 72 and 75: "the card still said solve" just after a slip was solved. The
    # page asks for the card's next line a second and a fifth after a reply, and the
    # tool had read the card at nine tenths of a second of quiet.)
    def settle(first_ms=700, quiet_ms=1800, most_s=15):
        g = st["page"]
        g.wait_for_timeout(first_ms)
        t0 = time.time(); last = None; since = time.time()
        while time.time() - t0 < most_s:
            now = g.evaluate("() => (document.querySelector('#log') || document.body).textContent.length + '|' + ((document.querySelector('#first-code') || {}).textContent || '')")
            if now != last:
                last = now; since = time.time()
            elif (time.time() - since) * 1000 >= quiet_ms:
                break
            g.wait_for_timeout(250)

    def fresh():
        g = ctx.new_page(); st["page"] = g; st["seen"] = 0; st["fresh"] = True
        g.goto("http://127.0.0.1:%d/play/" % site_port, wait_until="domcontentloaded"); g.wait_for_timeout(2500)
        try:
            g.click("#intro-skip", timeout=1500)
        except Exception:
            pass
        # (Watch 72: a reload welcomed "PngarganPngarganeyey": the page puts a name it
        # remembers into the prompt a moment after the click, in the middle of the typing.)
        g.click("#in"); g.wait_for_timeout(700); g.fill("#in", ""); g.keyboard.type(name, delay=25)
        if g.input_value("#in") != name:
            g.fill("#in", name)
        g.keyboard.press("Enter"); g.wait_for_timeout(2200)
        g.keyboard.type(pw, delay=8); g.keyboard.press("Enter")
        settle(3000, 1200, 20)

    def new_words():
        ls = lines(); new = ls[st["seen"]:]; st["seen"] = len(ls)
        return "\n".join(("> " if "you" in c.split() else "  ") + t.strip() for c, t in new if t.strip())

    def shot():
        st["shot"] += 1
        path = os.path.join(folder, "shots", "%03d.png" % st["shot"])
        st["page"].screenshot(path=path)
        return "[screenshot: %s]" % path

    def tap(x, y):
        g = st["page"]
        if phone:
            g.touchscreen.tap(x, y)
        else:
            g.mouse.click(x, y)

    def do(line):
        g = st["page"]
        if line == "@shot":
            return shot()
        if line == "@card":
            return g.evaluate("() => { const t = (s) => { const e = document.querySelector(s); return e ? e.textContent.trim().replace(/\\s+/g, ' ') : ''; }; return 'THE CARD: ' + t('#first-code') + '\\nWHY: ' + (t('#first-why') || t('#first-now') || t('#first') || '(the card shows no reason)') + '\\nBUTTONS: ' + [...document.querySelectorAll('#first button')].filter(b => b.getBoundingClientRect().width > 2).map(b => b.textContent.trim()).join(' | '); }")
        if line.startswith("@wait:"):
            g.wait_for_timeout(min(40, max(1, int(float(line[6:] or 1)))) * 1000)
            return new_words()
        if line.startswith("@key:"):
            g.keyboard.press(line[5:].strip()); settle()
            return new_words()
        if line.startswith("@scroll:"):
            n = int(float(line[8:] or 0))
            # (Watches 95 to 97, three phones: "the Wants sheet shows five creatures and
            # will not drag". It drags: an open tab is the scene, and this dragged only
            # a sheet or the transcript. The thing dragged is what a thumb would be on:
            # an open sheet, else an open tab, else the words. And it says what moved.)
            moved = g.evaluate("(n) => { const s = document.querySelector('#thumb-sheet.open .ts-body') || document.querySelector('#thumb-sheet.open') || (document.body.dataset.tab ? document.querySelector('#scene') : null) || document.querySelector('#log'); if (!s) return null; const was = s.scrollTop; s.scrollTop += n; return [s.id || s.className, Math.round(s.scrollTop - was)]; }", n)
            g.wait_for_timeout(500)
            if not moved:
                return "(nothing here drags)"
            return "(dragged %s by %d: it moved %d%s)" % (moved[0], n, moved[1], "" if moved[1] else ", so it is at its end or all of it is on screen")
        if line.startswith("@clickxy:"):
            x, y = [float(v) for v in line[9:].split(",")[:2]]
            what = g.evaluate("([x, y]) => { const e = document.elementFromPoint(x, y); return e ? (e.tagName.toLowerCase() + (e.id ? '#' + e.id : '') + ' \"' + e.textContent.trim().replace(/\\s+/g, ' ').slice(0, 80) + '\"') : 'nothing'; }", [x, y])
            tap(x, y); settle()
            return "(the point held: %s)\n%s" % (what, new_words())
        if line.startswith("@click:"):
            want = line[7:].strip()
            hit = g.evaluate(FIND_JS, want)
            if not hit:
                return "(nothing on screen reads \"%s\")" % want
            # Something lies over it: a person cannot see it to tap it, and a tap there
            # would be a tap on whatever is on top (a sheet over the tab bar once
            # walked a tester through a door). Say so, and tap nothing.
            if hit["lands"]:
                return "(\"%s\" is on the page, but something lies over it and it cannot be seen or tapped: %s. Nothing was tapped: close or drag what is over it first.)\n%s" % (hit["text"], hit["lands"], g.evaluate(STATE_JS))
            tap(hit["x"], hit["y"]); settle()
            note = "(tapped \"%s\"%s%s)" % (hit["text"], ", after dragging its row or the dock to reach it" if hit.get("dragged") else "", "; BUT the tap landed on: " + hit["lands"] if hit["lands"] else "")
            return note + "\n" + new_words()
        if line.startswith("@write:"):
            words = line[7:]
            ok = g.evaluate("() => { const w = document.querySelector('#thumb-write'); const ta = w && w.querySelector('textarea'); if (!ta || w.getBoundingClientRect().height < 4) return false; ta.focus(); return true; }")
            if not ok:
                return "(no writing sheet is open)"
            g.keyboard.type(words, delay=6); g.wait_for_timeout(300)
            hit = g.evaluate("() => { const b = document.querySelector('#thumb-write .tw-send'); if (!b) return null; const r = b.getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2, off: b.disabled }; }")
            if not hit or hit["off"]:
                return "(the words are in the sheet, and Send is not ready: %s)" % g.evaluate("() => (document.querySelector('#thumb-write .tw-count') || {}).textContent || ''")
            tap(hit["x"], hit["y"]); settle()
            return new_words()
        if line.startswith("@page:"):
            path = line[6:].split("|")[0].strip() or "/"
            q = ctx.new_page()
            try:
                q.goto("http://127.0.0.1:%d%s" % (site_port, path), wait_until="domcontentloaded"); q.wait_for_timeout(2500)
                text = q.evaluate("() => document.body.innerText")
            finally:
                q.close()
            return "(the page %s)\n%s" % (path, text[:4000])
        # A typed line: only where the prompt is on screen.
        ok = g.evaluate("() => { const e = document.querySelector('#in'); if (!e) return false; const r = e.getBoundingClientRect(); return r.width > 2 && r.height > 2 && r.bottom > 0 && r.top < innerHeight; }")
        if not ok:
            return "(the prompt is not on screen: nothing was typed. On a phone it is under More > \"Type a command\".)"
        # Something over the prompt (a welcome, a grave card) takes the click a
        # person would make: say what it is at once, and type nothing.
        over = g.evaluate("() => { const e = document.querySelector('#in'); const r = e.getBoundingClientRect(); const top = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2); if (!top || top === e || e.contains(top) || top.contains(e)) return ''; const box = top.closest('#welcome, #grave, .overlay, dialog, #thumb-sheet, #thumb-write') || top; return (box.id ? '#' + box.id : box.tagName.toLowerCase()) + ' \"' + box.textContent.trim().replace(/\\s+/g, ' ').slice(0, 120) + '\"'; }")
        # (R275, and every keyboard tester from Watch 30 to Watch 94: "the welcome
        # card swallowed my first typed lines". It did not: this tool refused to
        # type under it. The page skips the welcome on the first letter typed and
        # keeps the letter (its own button says "skip (Esc, or start typing)"), so
        # under a welcome a line is typed as a person would type it.)
        if over and "welcome" in over and line[:1].isalpha():
            g.keyboard.type(line, delay=12); g.keyboard.press("Enter"); settle()
            return "(the welcome card was up: typing skipped it, as its own button says it does.)\n" + new_words()
        # (Watch 95: "the grave's overlay blocks typed lines". The page wakes a
        # fallen name on the first letter typed, a second and a half after the
        # fall, so under a grave a line is typed as a person would type it.)
        if over and "grave" in over and line[:1].isalpha():
            g.wait_for_timeout(1700)
            g.keyboard.type(line, delay=12); g.keyboard.press("Enter"); settle()
            return "(the grave card was up: the first key woke you, as the card says a key does.)\n" + new_words()
        if over:
            return "(something lies over the prompt, and nothing was typed: %s. Close it with its own button first.)" % over
        try:
            g.click("#in", timeout=4000)
        except Exception:
            return "(the prompt did not take a click in four seconds: nothing was typed. @shot shows what is over it.)"
        g.keyboard.type(line, delay=12); g.keyboard.press("Enter"); settle()
        return new_words()

    def run(lines_in):
        out = []
        now = time.time()
        if st["page"] is None or st["page"].is_closed():
            fresh()
        head = "=== %s, %s (%s)" % (time.strftime("%H:%M:%S", time.gmtime()), "a fresh visit: the page was opened and logged in just now" if st["fresh"] else "the same visit: the page as you left it %d seconds ago" % (now - st["left"]), "phone" if phone else "keyboard")
        out.append(head)
        came = new_words()
        if came:
            out.append(came)
        out.append(st["page"].evaluate(STATE_JS))
        st["fresh"] = False
        for line in lines_in:
            if line == "@phone":
                continue
            out.append("--- " + line)
            if line == "@quit":
                st["page"].close(); st["page"] = None
                out.append("(the visit is ended)")
                return "\n".join(out), True
            if line == "@reload":
                st["page"].close(); fresh(); st["fresh"] = False
                out.append("(opened again: a fresh visit)\n" + new_words() + "\n" + st["page"].evaluate(STATE_JS))
                continue
            try:
                r = do(line)
            except Exception as e:  # the page's fault or the harness's: said, not hidden
                r = "(the harness could not do that: %s)" % str(e).split("\n")[0][:200]
            if r:
                out.append(r)
            if not line.startswith("@shot") and not line.startswith("@page"):
                out.append(st["page"].evaluate(STATE_JS))
        out.append("--- @shot (the end of the call)")
        out.append(shot())
        st["left"] = time.time()
        return "\n".join(out), False

    class H(http.server.BaseHTTPRequestHandler):
        def log_message(self, *a):
            pass

        def do_POST(self):
            st["last"] = time.time()
            body = json.loads(self.rfile.read(int(self.headers.get("content-length", "0"))) or b"[]")
            try:
                text, quit_ = run(body)
            except Exception as e:
                text, quit_ = "(the harness failed: %s)" % str(e)[:300], False
                st["page"] = None
            data = text.encode()
            self.send_response(200); self.send_header("content-length", str(len(data))); self.end_headers(); self.wfile.write(data)
            if quit_:
                threading.Thread(target=lambda: (time.sleep(0.5), os._exit(0)), daemon=True).start()

    srv = http.server.HTTPServer(("127.0.0.1", port), H)

    def reaper():
        while True:
            time.sleep(30)
            if time.time() - st["last"] > IDLE_S:
                os._exit(0)

    threading.Thread(target=reaper, daemon=True).start()
    srv.serve_forever()


def main():
    if len(sys.argv) >= 2 and sys.argv[1] == "--daemon":
        daemon(sys.argv[2], sys.argv[3], int(sys.argv[4]), sys.argv[5] == "1")
        return
    if len(sys.argv) < 4:
        sys.exit(__doc__)
    folder, name, lines = os.path.abspath(sys.argv[1]), sys.argv[2], sys.argv[3:]
    os.makedirs(folder, exist_ok=True)
    pf = os.path.join(folder, "pass.txt")
    if not os.path.exists(pf):
        open(pf, "w").write("watch-" + secrets.token_hex(8) + "\n")
    phone = bool(lines) and lines[0] == "@phone"
    portf = os.path.join(folder, ".kb-port")

    def post(port):
        req = urllib.request.Request("http://127.0.0.1:%d/" % port, data=json.dumps(lines).encode(), headers={"content-type": "application/json"})
        return urllib.request.urlopen(req, timeout=170).read().decode()

    port = None
    if os.path.exists(portf):
        try:
            port, was_phone = open(portf).read().split()
            port = int(port)
            if (was_phone == "1") != phone:
                # The other screen was asked for: end that browser, start this one.
                try:
                    urllib.request.urlopen(urllib.request.Request("http://127.0.0.1:%d/" % port, data=b'["@quit"]'), timeout=20).read()
                except Exception:
                    pass
                port = None
            else:
                socket.create_connection(("127.0.0.1", port), timeout=1).close()
        except Exception:
            port = None
    if port is None:
        s = socket.socket(); s.bind(("127.0.0.1", 0)); port = s.getsockname()[1]; s.close()
        open(portf, "w").write("%d %s" % (port, "1" if phone else "0"))
        subprocess.Popen([sys.executable, os.path.abspath(__file__), "--daemon", folder, name, str(port), "1" if phone else "0"], stdout=open(os.path.join(folder, "kbd.log"), "a"), stderr=subprocess.STDOUT, start_new_session=True)
        for _ in range(60):
            try:
                socket.create_connection(("127.0.0.1", port), timeout=1).close(); break
            except Exception:
                time.sleep(0.5)
    try:
        text = post(port)
    except Exception as e:
        text = "(the harness did not answer: %s. Call again: the page will be opened anew.)" % str(e)[:200]
        try:
            os.remove(portf)
        except OSError:
            pass
    print(text)
    open(os.path.join(folder, "kb-log.txt"), "a").write(text + "\n")


if __name__ == "__main__":
    main()
