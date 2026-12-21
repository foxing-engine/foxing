#!/usr/bin/env bash
# S16 (c), the rehearsal: the archive move, on a copy of the live log.
#
# Run on the game box as the deploy user (no root): the `rehearse-archive` server
# check does. It reads the live log once (one COPY) and writes nothing to it.
#
#   1. a fresh load database (sudo foxing-load start), and in it a schema of its
#      own, `rehearsal`, beside the load world's;
#   2. every event of the live world copied into it, and the live checkpoint beside;
#   3. `foxing-driver archive`: a dry run, then the move, the checkpoint verified
#      against the whole log before and after;
#   4. a driver booted on the archived copy from the checkpoint (ports 7797/7798,
#      no webhook, no Docent), its verbs that read back asked, then a boot from the
#      whole log (both tables) and the two boards held together;
#   5. everything dropped (sudo foxing-load stop).
set -euo pipefail
APP=${APP:-/srv/foxing}
BIN=$APP/current/foxing-driver
LIVE_ENV=/etc/foxing/driver.env
LOAD_ENV=/etc/foxing/load.env
WORK=$(mktemp -d /tmp/foxing-rehearsal.XXXXXX)
PORT=7797
say() { echo; echo "######## $*"; }
val() { sed -n -E "s/^(FOXING|MOONDIAL)_$2=//p" "$1" | tail -1; }
LIVE_URL=$(val $LIVE_ENV LOG_URL)
WORLD=$(val $LIVE_ENV WORLD); WORLD=${WORLD:-disremembered}
[ -n "$LIVE_URL" ] || { echo "no live log URL"; exit 1; }
[ -f "$LOAD_ENV" ] || { echo "no load world on this box (setup-load-world.sh)"; exit 1; }
LOAD_URL=$(val $LOAD_ENV LOG_URL)
case "$LOAD_URL" in *\?*) REH_URL="$LOAD_URL&options=-c%20search_path%3Drehearsal";; *) REH_URL="$LOAD_URL?options=-c%20search_path%3Drehearsal";; esac
driver_pid=""
cleanup() {
  [ -n "$driver_pid" ] && kill "$driver_pid" 2>/dev/null || true
  sudo /usr/local/sbin/foxing-load stop >/dev/null 2>&1 || true
  rm -rf "$WORK"
}
trap cleanup EXIT

say "Room for it"
size=$(psql "$LIVE_URL" -Atc "select pg_total_relation_size('events')")
free=$(df --output=avail -B1 /var/lib/postgresql 2>/dev/null | tail -1 || df --output=avail -B1 / | tail -1)
echo "the live events table is $((size / 1048576)) MB; $((free / 1048576)) MB free"
[ "$free" -gt $((size * 3)) ] || { echo "not three times the table free: not rehearsing"; exit 1; }
psql "$LIVE_URL" -Atc "select 'live: '||count(*)||' events, '||min(seq)||' to '||max(seq) from events where world='$WORLD'"

say "A fresh load database, and a schema of its own in it"
sudo /usr/local/sbin/foxing-load start | tail -1
psql "$LOAD_URL" -qc "CREATE SCHEMA rehearsal"
mkdir -p "$WORK/data"
# The driver makes its own tables: it opens the log and stops for want of a checkpoint.
FOXING_LOG_URL="$REH_URL" FOXING_WORLD="$WORLD" FOXING_DATA="$WORK/data" "$BIN" archive >/dev/null 2>&1 || true
psql "$REH_URL" -Atc "select 'tables in rehearsal: '||string_agg(tablename, ', ') from pg_tables where schemaname='rehearsal'"

say "The live log copied (one COPY out of the live database, read only)"
t=$(date +%s)
cp "$APP/shared/data/checkpoint-$WORLD.json" "$WORK/data/"
psql "$LIVE_URL" -qc "\copy (SELECT world, seq, at, kind, actor, cause, payload FROM events WHERE world='$WORLD' ORDER BY seq) TO STDOUT" \
  | psql "$REH_URL" -qc "\copy events FROM STDIN"
psql "$REH_URL" -Atc "select 'copy: '||count(*)||' events, '||min(seq)||' to '||max(seq) from events where world='$WORLD'"
# (12-12, the second move: the live log has an archive already, and a copy of
# `events` alone starts at an event whose world is in the other table: "the
# checkpoint does not match the log… UnknownEntity". The archive is copied too.)
psql "$LIVE_URL" -qc "\copy (SELECT world, seq, at, kind, actor, cause, payload FROM events_archive WHERE world='$WORLD' ORDER BY seq) TO STDOUT" \
  | psql "$REH_URL" -qc "\copy events_archive FROM STDIN"
psql "$REH_URL" -Atc "select 'copy of the archive: '||count(*)||' events, '||coalesce(min(seq),0)||' to '||coalesce(max(seq),0) from events_archive where world='$WORLD'"
echo "copied in $(( $(date +%s) - t )) s"

run() { FOXING_LOG_URL="$REH_URL" FOXING_WORLD="$WORLD" FOXING_DATA="$WORK/data" "$@"; }
say "The dry run"
run "$BIN" archive 2>&1 | grep -v "holds the world" | cut -c1-500
say "The move"
run "$BIN" archive --yes 2>&1 | grep -v "holds the world" | cut -c1-500
psql "$REH_URL" -Atc "select 'archive: '||count(*)||' events, '||min(seq)||' to '||max(seq) from events_archive where world='$WORLD' union all select 'events: '||count(*)||' events, '||min(seq)||' to '||max(seq) from events where world='$WORLD'"

boot() { # $1: FOXING_CHECKPOINT
  FOXING_CHECKPOINT=$1 FOXING_LOG_URL="$REH_URL" FOXING_WORLD="$WORLD" FOXING_DATA="$WORK/data" FOXING_OPS_LOG=none \
    FOXING_ADMIN_TOKEN=rehearsal FOXING_HTTP=127.0.0.1:$PORT FOXING_TCP=127.0.0.1:$((PORT + 1)) \
    nohup "$BIN" > "$WORK/driver-$1.log" 2>&1 &
  driver_pid=$!
  t=$(date +%s)
  # (The run of 12-21: the boot from the whole log, 4.9 million events, was given
  # five minutes, took longer, and the step after it read an empty answer as JSON.)
  # Twenty minutes, and a boot that never answers says so and fails here.
  up=""
  for _ in $(seq 1 2400); do
    curl -fsS --max-time 2 http://127.0.0.1:$PORT/health 2>/dev/null | grep -q '"ok":true' && { up=1; break; }
    kill -0 "$driver_pid" 2>/dev/null || { echo "the driver died:"; tail -20 "$WORK/driver-$1.log"; exit 1; }
    sleep 0.5
  done
  [ -n "$up" ] || { echo "the driver did not answer in $(( $(date +%s) - t )) s (checkpoint: $1); it was still replaying"; exit 1; }
  echo "answering after $(( $(date +%s) - t )) s: $(grep -m1 'events in' "$WORK/driver-$1.log" | cut -c1-200)"
  [ $(( $(date +%s) - t )) -lt 10 ] || [ "$1" = 0 ] || { echo "a slow boot from a checkpoint; its journal:"; head -8 "$WORK/driver-$1.log" | cut -c1-200; }
}
stop() { kill "$driver_pid" 2>/dev/null || true; wait "$driver_pid" 2>/dev/null || true; driver_pid=""; sleep 1; }
ask() { # verb, args-json
  curl -s -m 60 -X POST http://127.0.0.1:$PORT/v0/command -H 'content-type: application/json' \
    -d "{\"actor\":\"Gnarchivist\",\"passphrase\":\"pw-gnarchivist-7c1k\",\"passing\":true,\"command\":\"$1\",\"args\":$2}" \
    | python3 -c "import json,sys; j=json.load(sys.stdin); print('  $1:', j.get('ok'), '|', (j.get('summary') or str(j.get('error')) or '')[:150].replace(chr(10),' '))"
}
board() { curl -s -m 120 http://127.0.0.1:$PORT/v0/board | python3 -c "
import json,sys
def strip(o):
    if isinstance(o,dict): return {k:strip(v) for k,v in sorted(o.items()) if k not in ('now','as_of','at','here','holding','held_24h','shelf','quiet_ms','last_seen')}
    if isinstance(o,list): return [strip(x) for x in o]
    return o
print(json.dumps(strip(json.load(sys.stdin)), sort_keys=True))" > "$1"; }

say "A driver on the archived copy, booted from the checkpoint"
boot 1
board "$WORK/board-checkpoint.json"
for v in look messages session log news board wants mine chunks; do ask $v '[]'; done
ask where '["Reading Rooms"]'
stop

say "The checkpoint against the whole log (both tables), after that play"
run "$BIN" verify-checkpoint 2>&1 | tail -1 | cut -c1-500

say "A driver booted from the whole log, archive and all (no checkpoint)"
boot 0
board "$WORK/board-whole.json"
stop
# The two boots are minutes apart and a board is full of figures that move with the
# clock (what is held decays; a day's average slides). So: who is on it and what each
# has ever earned must be the same; what moved is counted and shown, not failed on.
# The exact comparison of state is the verifier's, above.
python3 - "$WORK/board-checkpoint.json" "$WORK/board-whole.json" <<'PY'
import json, sys
a, b = (json.load(open(f)) for f in sys.argv[1:3])
def walk(x, y, path, out):
    if isinstance(x, dict) and isinstance(y, dict):
        for k in sorted(set(x) | set(y)):
            walk(x.get(k), y.get(k), f"{path}.{k}", out)
    elif isinstance(x, list) and isinstance(y, list) and len(x) == len(y):
        for i, (p, q) in enumerate(zip(x, y)):
            walk(p, q, f"{path}[{i}]", out)
    elif x != y:
        out.append((path, x, y))
out = []
walk(a, b, "board", out)
import re
keys = {}
for p, x, y in out:
    k = re.sub(r"\[\d+\]", "[]", p)
    keys.setdefault(k, []).append((p, x, y))
print(f"{len(out)} values differ between the two boards, in {len(keys)} kinds of place:")
for k, v in sorted(keys.items()):
    p, x, y = v[0]
    print(f"  {k}: {len(v)} (e.g. {p}: {str(x)[:40]} / {str(y)[:40]})")
def names(j):
    # Less the rehearsal's own name, who arrived between the two boards.
    rows = [r for r in j.get("citizens") or [] if isinstance(r, dict) and r.get("name") != "Gnarchivist"]
    return sorted((str(r.get("name")), round(float(r.get("earned") or 0), 1), r.get("stories"), r.get("falls"), r.get("felled"), r.get("dug")) for r in rows)
na, nb = names(a), names(b)
print(f"names, and what each has earned, told, fallen, felled and dug: {len(na)} and {len(nb)}; the same: {na == nb}")
sys.exit(0 if na == nb and len(na) > 0 else 1)
PY
grep -i "panic" "$WORK"/driver-*.log | head -3 || true
say "Done: the rehearsal passed; the copy is being dropped"
