#!/usr/bin/env bash
# One-time setup of the dead drop (D147 d) on the SITE server. Run as root, after a
# deploy that carries these files. Safe to run again.
#   ssh root@<the site server>  then:  bash /srv/agentscanplay/current/deploy/setup-deaddrop.sh
#
# - installs the http-context half (log format, the size check, the two limits) and the
#   location, and includes the location in the agentscanplay.com server block
# - makes /var/log/deaddrop, which root and nginx's worker can reach and nobody else:
#   not the deploy user, who can read /var/log/nginx, and so not a deploy or a workflow
# - rotates the log daily or at 5 MB, keeps thirty, and deletes the rest
# - tries it: a note goes in, lands in the log, and is NOT in the analytics log
set -uo pipefail
exec 2>&1
APP_DIR=${APP_DIR:-/srv/agentscanplay}
SITE=${SITE:-agentscanplay}
HOST=${HOST:-agentscanplay.com}
WORKER=${WORKER:-www-data}
REL=$APP_DIR/current
LOG_DIR=/var/log/deaddrop
ok()   { echo "OK:   $*"; }
fail() { echo "FAIL: $*"; }
[ "$(id -u)" -eq 0 ] || { echo "Run as root"; exit 1; }
[ -f "$REL/deploy/nginx-snippets/deaddrop.conf" ] || { fail "$REL/deploy/nginx-snippets/deaddrop.conf not found: deploy first"; exit 1; }
[ -f "$REL/sites/agentscanplay/say-taken.txt" ] || { fail "say-taken.txt is not in the release: deploy first"; exit 1; }

echo "######## the log's own place"
install -d -m 710 -o root -g "$WORKER" "$LOG_DIR"
[ -f "$LOG_DIR/notes.log" ] || install -m 600 -o "$WORKER" -g root /dev/null "$LOG_DIR/notes.log"
chmod 600 "$LOG_DIR/notes.log"; chown "$WORKER":root "$LOG_DIR/notes.log"
ok "$LOG_DIR is root's and the worker's; the deploy user cannot enter it"

echo; echo "######## nginx"
install -m 644 "$REL/deploy/nginx-snippets/deaddrop-http.conf" /etc/nginx/conf.d/deaddrop-http.conf
install -d /etc/nginx/snippets
sed "s|/srv/agentscanplay|$APP_DIR|g" "$REL/deploy/nginx-snippets/deaddrop.conf" > /etc/nginx/snippets/deaddrop.conf
chmod 644 /etc/nginx/snippets/deaddrop.conf
# The file nginx reads is the one in sites-enabled. On this box that is a file of its own
# and not a link to sites-available (found 12-14: two runs edited sites-available, the
# test passed, the reload was clean, and `nginx -T` had no /say in it). So the live file
# is found through sites-enabled, whatever it turns out to be.
avail=/etc/nginx/sites-available/$SITE
f=$(readlink -f "/etc/nginx/sites-enabled/$SITE" 2>/dev/null || true)
[ -n "$f" ] && [ -f "$f" ] || { fail "/etc/nginx/sites-enabled/$SITE is not a file nginx can be reading"; ls -l /etc/nginx/sites-enabled/ | awk '{print $9,$10,$11}'; exit 1; }
if [ "$f" != "$avail" ]; then
  echo "NOTE: the live file is $f, which is not $avail: the two are separate files on this box, and only the first is read."
  # What an earlier run left in the file that is not read is taken back out.
  [ -f "$avail" ] && sed -i '/snippets\/deaddrop\.conf/d' "$avail"
fi
# Where it goes: beside the analytics include, which is in the block (or blocks) that
# serve the site. (The first run, 12-14, put it after the one line that read exactly
# "server_name agentscanplay.com;", which on the box is not the block that answers
# https: every try was a 404.) An include from an earlier run is taken out first.
# The copy of the file as it first was is kept OUTSIDE nginx's folders. (12-14: it was
# kept beside the live file, in sites-enabled, where nginx reads every file: the copy
# was loaded as a second site of the same name, and nginx warned "conflicting server
# name … ignored" for each of its blocks.) A copy an earlier run left there is moved.
bak="/root/agentscanplay-nginx.before-deaddrop"
if [ -f "$f.before-deaddrop" ]; then
  [ -f "$bak" ] || mv "$f.before-deaddrop" "$bak"
  rm -f "$f.before-deaddrop"
fi
[ -f "$bak" ] || cp -p "$f" "$bak"
sed -i '/snippets\/deaddrop\.conf/d' "$f"
if grep -q "include snippets/analytics.conf;" "$f"; then
  sed -i '/include snippets\/analytics\.conf;/a\    include snippets/deaddrop.conf;' "$f"
  ok "the dead drop is included beside the analytics include ($(grep -c 'snippets/deaddrop.conf' "$f") block(s)); the file as it first was is $bak"
else
  fail "no 'include snippets/analytics.conf;' in $f to stand beside. Its blocks are:"
  grep -n "server {\|listen \|server_name\|include snippets\|return 30" "$f"
  echo "Add 'include snippets/deaddrop.conf;' inside the block that listens on 443 for $HOST, then run this again."
  exit 1
fi
if nginx -t; then systemctl reload nginx && ok "nginx reloaded"; else
  fail "nginx config test failed: taking the dead drop back out"
  [ -f "$bak" ] && cp -p "$bak" "$f"
  rm -f /etc/nginx/conf.d/deaddrop-http.conf /etc/nginx/snippets/deaddrop.conf
  nginx -t && systemctl reload nginx
  exit 1
fi

echo; echo "######## rotation: daily or at 5 MB, thirty kept"
cat > /etc/logrotate.d/deaddrop <<ROT
$LOG_DIR/notes.log {
    daily
    maxsize 5M
    rotate 30
    missingok
    notifempty
    compress
    delaycompress
    create 600 $WORKER root
    su root root
    sharedscripts
    postrotate
        [ -s /run/nginx.pid ] && kill -USR1 "\$(cat /run/nginx.pid)"
    endscript
}
ROT
ok "logrotate.d/deaddrop written"

echo; echo "######## a try"
mark="setup-check-$(date +%s)"
code=$(curl -s -o /tmp/deaddrop.try -w '%{http_code}' --resolve "$HOST:443:127.0.0.1" "https://$HOST/say?note=$mark")
[ "$code" = 200 ] && grep -q "^Taken" /tmp/deaddrop.try && ok "a note is answered: Taken" || fail "a note was answered $code"
sleep 1
grep -q "$mark" "$LOG_DIR/notes.log" && ok "and it is in $LOG_DIR/notes.log" || fail "the note is not in the log"
if [ -f /var/log/nginx/analytics.jsonl ]; then
  grep -q "$mark" /var/log/nginx/analytics.jsonl && fail "THE NOTE IS IN THE ANALYTICS LOG: the airgap is not whole" || ok "and it is not in the analytics log"
fi
grep -q "$mark" /var/log/nginx/*.access.log 2>/dev/null && fail "THE NOTE IS IN AN ACCESS LOG" || ok "and it is in no access log"
code=$(curl -s -o /dev/null -w '%{http_code}' --resolve "$HOST:443:127.0.0.1" "https://$HOST/say")
[ "$code" = 400 ] && ok "a request with no note is refused (400) and not written" || fail "an empty request answered $code"
code=$(curl -s -o /dev/null -w '%{http_code}' -X POST --resolve "$HOST:443:127.0.0.1" "https://$HOST/say?note=x")
[ "$code" = 403 ] && ok "a POST is refused (403)" || fail "a POST answered $code"
sudo -u "${RUN_USER:-starsailor}" test -r "$LOG_DIR/notes.log" 2>/dev/null && fail "THE DEPLOY USER CAN READ THE LOG" || ok "the deploy user cannot read the log"
rm -f /tmp/deaddrop.try
echo "nginx's whole configuration has the drop $(nginx -T 2>/dev/null | grep -c 'location = /say') time(s) (1 is right)"
if ! grep -q "$mark" "$LOG_DIR/notes.log"; then
  echo; echo "It did not take. The blocks of $f, for whoever reads this:"
  grep -n "server {\|listen \|server_name\|include snippets\|return 30" "$f"
fi
echo; echo "Read what is left with: bash $REL/deploy/read-deaddrop.sh"
