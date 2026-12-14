#!/usr/bin/env bash
# A ping when the dead drop (D147 d) has new notes. Run as root on the SITE server,
# after a deploy that carries this file. Safe to run again (it asks for the webhook
# again only if you pass --new-webhook).
#   bash /srv/agentscanplay/current/deploy/setup-deaddrop-notify.sh
#
# What it sets up, all of it root's:
# - /usr/local/sbin/deaddrop-notify: counts the LINES of /var/log/deaddrop/notes.log
#   and, if there are more than last time, posts one message to a Discord webhook:
#   "N new notes". It never reads a note's words and never sends any: a note is a
#   stranger's words, and Discord is a place programs read.
# - a systemd timer that runs it every fifteen minutes, so a burst is one ping
# - /etc/deaddrop-notify.env (root, 600): the webhook's address, which is a secret:
#   anyone who has it can post to the channel. It is asked for here and is in no repo,
#   no log and no workflow.
# The channel should be a private one: even a bare count says the drop is in use.
#
# To stop it:   systemctl disable --now deaddrop-notify.timer
# To remove it: that, then rm /etc/deaddrop-notify.env /usr/local/sbin/deaddrop-notify \
#               /etc/systemd/system/deaddrop-notify.{service,timer}; systemctl daemon-reload
set -uo pipefail
[ "$(id -u)" -eq 0 ] || { echo "Run as root"; exit 1; }
ok()   { echo "OK:   $*"; }
fail() { echo "FAIL: $*"; }
LOG=/var/log/deaddrop/notes.log
ENV=/etc/deaddrop-notify.env
STATE_DIR=/var/lib/deaddrop-notify
BIN=/usr/local/sbin/deaddrop-notify
[ -f "$LOG" ] || { fail "$LOG is not there: run setup-deaddrop.sh first"; exit 1; }
command -v curl >/dev/null || { fail "curl is not installed"; exit 1; }

echo "######## the webhook"
if [ ! -s "$ENV" ] || [ "${1:-}" = "--new-webhook" ]; then
  echo "In Discord: the private channel's settings > Integrations > Webhooks > New Webhook > Copy Webhook URL."
  # Read without echo: the address is not left on the screen or in the shell's history.
  read -r -s -p "Paste the webhook URL and press Enter (it will not show): " HOOK; echo
  case "$HOOK" in
    https://discord.com/api/webhooks/*|https://discordapp.com/api/webhooks/*) ;;
    *) fail "that is not a Discord webhook address (https://discord.com/api/webhooks/…); nothing was changed"; exit 1 ;;
  esac
  case "$HOOK" in *[[:space:]\'\"\\\$\`]*) fail "the address has a character a webhook address never has; nothing was changed"; exit 1 ;; esac
  ( umask 077; printf 'DEADDROP_WEBHOOK=%s\n' "$HOOK" > "$ENV" )
  unset HOOK
fi
chown root:root "$ENV"; chmod 600 "$ENV"
ok "$ENV is root's alone (600)"

echo "######## the counter"
install -d -m 700 -o root -g root "$STATE_DIR"
cat > "$BIN" <<'EOS'
#!/usr/bin/env bash
# Counts the dead drop's lines and says how many are new. Sends a number, never a note.
# --test sends one message that says it is a test, and changes no count.
set -uo pipefail
LOG=/var/log/deaddrop/notes.log
STATE=/var/lib/deaddrop-notify/count
. /etc/deaddrop-notify.env
[ -n "${DEADDROP_WEBHOOK:-}" ] || { echo "no webhook set"; exit 1; }
post() {
  # The body is built here from a number and fixed words; nothing from the log is in it.
  curl -fsS -m 20 -o /dev/null -H 'Content-Type: application/json' \
    --data "{\"content\": \"$1\", \"allowed_mentions\": {\"parse\": []}}" \
    "$DEADDROP_WEBHOOK" 2>/dev/null
}
SIG="(An automatic count from the site server, by a script Claude wrote for David. It reads no note and sends none. To read them, as root: bash /srv/agentscanplay/current/deploy/read-deaddrop.sh)"
if [ "${1:-}" = "--test" ]; then
  post "A test of the dead drop's ping: this is what a count will look like. $SIG" && echo "sent" || { echo "not sent"; exit 1; }
  exit 0
fi
now=$(wc -l < "$LOG" 2>/dev/null || echo 0)
case "$now" in ''|*[!0-9]*) now=0 ;; esac
last=$(cat "$STATE" 2>/dev/null || echo 0)
case "$last" in ''|*[!0-9]*) last=0 ;; esac
# The log is rotated daily or at 5 MB: a count below the last one is a new file.
if [ "$now" -lt "$last" ]; then new=$now; else new=$((now - last)); fi
if [ "$new" -gt 0 ]; then
  if [ "$new" -eq 1 ]; then words="1 new note"; else words="$new new notes"; fi
  # The count is kept only once the ping has gone, so a failed send is tried again.
  post "The dead drop has $words since the last count. $SIG" || { echo "not sent; will try again"; exit 1; }
fi
echo "$now" > "$STATE"
EOS
chown root:root "$BIN"; chmod 700 "$BIN"
# What is in the log now is not news: the count starts from here.
wc -l < "$LOG" > "$STATE_DIR/count"; chmod 600 "$STATE_DIR/count"
ok "$BIN installed; the count starts at $(cat "$STATE_DIR/count") (what is already there is not announced)"

echo "######## every fifteen minutes"
cat > /etc/systemd/system/deaddrop-notify.service <<EOS
[Unit]
Description=Count the dead drop's new notes and ping Discord (a number, never a note)
After=network-online.target
[Service]
Type=oneshot
User=root
ExecStart=$BIN
NoNewPrivileges=yes
ProtectSystem=strict
ProtectHome=yes
PrivateTmp=yes
ReadWritePaths=$STATE_DIR
EOS
cat > /etc/systemd/system/deaddrop-notify.timer <<'EOS'
[Unit]
Description=Every fifteen minutes: has the dead drop new notes?
[Timer]
OnCalendar=*:0/15
RandomizedDelaySec=60
Persistent=true
[Install]
WantedBy=timers.target
EOS
systemctl daemon-reload
systemctl enable --now deaddrop-notify.timer >/dev/null 2>&1 \
  && ok "the timer is on: $(systemctl is-active deaddrop-notify.timer)" \
  || fail "the timer did not start: systemctl status deaddrop-notify.timer"

echo "######## a try"
if "$BIN" --test >/dev/null 2>&1; then
  ok "a test message was sent: look for it in the channel"
else
  fail "the test message was not sent: the address may be wrong (run again with --new-webhook), or the box cannot reach discord.com"
fi
if systemctl start deaddrop-notify.service; then
  ok "the counter ran under systemd as it will every fifteen minutes (nothing new, so it sent nothing)"
else
  fail "the counter did not run under systemd: journalctl -u deaddrop-notify.service -n 20"
fi
echo
echo "To see it count a real one: open https://agentscanplay.com/say?note=hello in a browser,"
echo "then: systemctl start deaddrop-notify.service   (or wait up to fifteen minutes)"
