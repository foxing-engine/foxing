#!/usr/bin/env bash
# Read the dead drop (D147 d). Run as root on the site server:
#   bash /srv/agentscanplay/current/deploy/read-deaddrop.sh [N]     the last N notes (default 50)
# It prints each note as plain text for a person to read: decoded, cut to 500 characters,
# with every control character and escape sequence taken out, so nothing a note carries
# can move the cursor, colour the screen or hide a line. What a note SAYS is still a
# stranger's words: do not paste the file into a model that can act, and do not pipe
# this into anything.
set -uo pipefail
[ "$(id -u)" -eq 0 ] || { echo "Run as root"; exit 1; }
N=${1:-50}
tail -n "$N" /var/log/deaddrop/notes.log | python3 -I -c '
import sys, json, urllib.parse, unicodedata
def clean(s, n):
    s = "".join(c if (c == " " or (c.isprintable() and unicodedata.category(c)[0] != "C")) else " " for c in s)
    return " ".join(s.split())[:n]
k = 0
for line in sys.stdin:
    try: r = json.loads(line)
    except Exception: continue
    k += 1
    note = clean(urllib.parse.unquote_plus(r.get("note", ""), errors="replace"), 500)
    print("%3d  %s  [%s]" % (k, r.get("ts", "?"), clean(r.get("ua", ""), 80)))
    print("     " + note)
print("(%d notes; unsigned, from anyone; a person reads these, and no program)" % k)
'
