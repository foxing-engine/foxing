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
f=/etc/nginx/sites-available/$SITE
[ -f "$f" ] || { fail "$f missing"; exit 1; }
if grep -q "snippets/deaddrop.conf" "$f"; then
  ok "$SITE already includes the dead drop"
else
  cp -p "$f" "$f.before-deaddrop"
  sed -i -E "/^\s*server_name ${HOST//./\\.};/a\    include snippets/deaddrop.conf;" "$f"
  n=$(grep -c 'snippets/deaddrop.conf' "$f")
  [ "$n" -eq 1 ] && ok "added the include to $SITE (a copy of the file as it was is $f.before-deaddrop)" || { fail "expected one include, found $n: restoring"; cp -p "$f.before-deaddrop" "$f"; exit 1; }
fi
if nginx -t; then systemctl reload nginx && ok "nginx reloaded"; else
  fail "nginx config test failed: taking the dead drop back out"
  [ -f "$f.before-deaddrop" ] && cp -p "$f.before-deaddrop" "$f"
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
echo; echo "Read what is left with: bash $REL/deploy/read-deaddrop.sh"
