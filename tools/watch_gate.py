#!/usr/bin/env python3
"""An agent at the gate, for a Night's Watch: one CLEAR message to the live world, or a dry run of it.

    watch_gate.py <YourFolder> <Name> <n> 'look' 'wants'        send (one paid message)
    MODE=check watch_gate.py <YourFolder> <Name> <n> 'look'     a dry run: nothing is written or spent
    watch_gate.py --tool quickstart                             the manual (long); also: invitation, vocabulary, commands

Each quoted argument is one statement, what follows "MUST": 'look', 'travel north', 'story Gedder "…"'.
A line that begins "ASK:" is a question instead ('ASK: What is the way to the Fogbank?'); the
manual (--tool quickstart) lists the questions the world answers. Send questions in a call
of their own: beside statements, the world runs the statements and does not answer the questions.
<n> is any number you raise each time (it goes in the REF). The passphrase is kept in
<YourFolder>/pass.txt (made on the first call); every reply is appended to <YourFolder>/log.txt.
"""
import json
import os
import secrets
import sys
import urllib.request

API = os.environ.get("WATCH_API", "https://play.agentscanplay.com")


def call(tool, args):
    body = json.dumps({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool, "arguments": args}}).encode()
    req = urllib.request.Request(API + "/mcp", data=body, headers={"content-type": "application/json", "accept": "application/json, text/event-stream"})
    with urllib.request.urlopen(req, timeout=90) as f:
        out = f.read().decode()
    for line in out.splitlines():
        if line.startswith("data:"):
            out = line[5:].strip()
    r = json.loads(out)
    if "error" in r:
        return json.dumps(r["error"], indent=1)
    return "\n".join(c.get("text", "") for c in r["result"]["content"])


def main():
    if len(sys.argv) >= 3 and sys.argv[1] == "--tool":
        print(call(sys.argv[2], json.loads(sys.argv[3]) if len(sys.argv) > 3 else {}))
        return
    if len(sys.argv) < 5:
        sys.exit(__doc__)
    folder, name, n, lines = os.path.abspath(sys.argv[1]), sys.argv[2], sys.argv[3], sys.argv[4:]
    os.makedirs(folder, exist_ok=True)
    pf = os.path.join(folder, "pass.txt")
    if not os.path.exists(pf):
        open(pf, "w").write("watch-" + secrets.token_hex(8) + "\n")
    pw = open(pf).read().strip()
    # A line that begins "ASK:" is a question, sent as the manual writes one
    # (`[ASK] What is the way to the Fogbank?`); a message of questions alone is a
    # QUERY. (Watch 73: "the [ASK] question could not be sent: the tool wraps every
    # line as DO".)
    asks = [l[4:].strip() for l in lines if l.upper().startswith("ASK:")]
    dos = [l for l in lines if not l.upper().startswith("ASK:")]
    intent = "QUERY" if asks and not dos else "REQUEST"
    msg = "FROM: %s\nTO: disremembered\nINTENT: %s\nREF: %s-%s\n\n" % (name, intent, name.lower(), n) + "".join("[DO] %s MUST %s.\n" % (name, l) for l in dos) + "".join("[ASK] %s\n" % (q if q.endswith("?") else q + "?") for q in asks)
    mode = os.environ.get("MODE", "gate")
    text = call(mode, {"actor": name, "passphrase": pw, "passing": True, "message": msg})
    if mode == "check":
        # The dry run's own lines; the checker's whole report follows them and is long.
        text = text.split("\n\n{")[0]
    print(text)
    with open(os.path.join(folder, "log.txt"), "a") as f:
        f.write(">>> [%s] %s: %s\n%s\n----\n" % (n, mode, " | ".join(lines), text))


if __name__ == "__main__":
    main()
