#!/bin/sh
# Starts the goose's server as PUID:PGID with UMASK, the way Unraid containers
# do it. PUID=0 keeps it running as root.
set -eu

PUID="${PUID:-99}"
PGID="${PGID:-100}"
UMASK="${UMASK:-000}"

case "$PUID$PGID" in
  *[!0-9]*) echo "PUID and PGID must be numbers" >&2; exit 1 ;;
esac
case "$UMASK" in
  [0-7][0-7][0-7] | [0-7][0-7][0-7][0-7]) ;;
  *) echo "UMASK must be three or four octal digits, such as 000 or 022" >&2; exit 1 ;;
esac
if [ -z "${GOOSE_PASSWORD:-}" ]; then
  echo "Set GOOSE_PASSWORD. Whoever opens the goose can give the agent tasks, so she does not start without one." >&2
  exit 1
fi
umask "$UMASK"
# Unraid hands over an empty field as an empty variable, which is no address.
[ -n "${GOOSE_URL:-}" ] || unset GOOSE_URL

as_user=""
if [ "$PUID" != 0 ]; then
  # Node looks up the name of the user it runs as and fails without one.
  if ! cut -d: -f3 /etc/passwd | grep -qx "$PUID"; then
    echo "goose:x:$PUID:$PGID::/config:/bin/bash" >> /etc/passwd
  fi
  groups="$PGID"
  # The socket belongs to root and the host's docker group, so the agent
  # reaches it only as a member of that group.
  if [ -S /var/run/docker.sock ]; then
    groups="$groups,$(stat -c %g /var/run/docker.sock)"
  fi
  find /config -path /config/lost+found -prune -o \( ! -user "$PUID" -o ! -group "$PGID" \) -exec chown -h "$PUID:$PGID" {} +
  as_user="setpriv --reuid=$PUID --regid=$PGID --groups=$groups"
fi

# The agent's work folder is goose-work/ below the folder the server runs in.
cd /config

for package in ${GOOSE_PACKAGES:-}; do
  $as_user npm ls -g "$package" > /dev/null 2>&1 && continue
  echo "Installing $package"
  $as_user npm install -g --no-audit --no-fund "$package" \
    || echo "$package could not be installed. The goose starts without it and tries again next time." >&2
done

# The server runs as a child rather than in place of this script, so the
# banner can be the last block of the startup log, printed once the server
# answers. tini hands a stop to this script and the trap passes it on.
$as_user node /app/web/serve.mjs --agent &
pid=$!
trap 'kill -TERM "$pid" 2>/dev/null' TERM INT

until curl -fsS -o /dev/null "http://localhost:$PORT/" 2>/dev/null; do
  kill -0 "$pid" 2>/dev/null || break
  sleep 1
done

if kill -0 "$pid" 2>/dev/null; then
  /app/print-banner.sh "Desktop Goose Unleashed" "a goose with an agent on your server"
  printf '  \033[0;32m✓ DESKTOP GOOSE UNLEASHED IS READY\033[0m - Open the WebUI now (port %s)\n\n' "$PORT"
fi

status=0
wait "$pid" || status=$?
# A signal ends the wait before the server is done, so wait again for its own
# exit status.
while kill -0 "$pid" 2>/dev/null; do
  status=0
  wait "$pid" || status=$?
done
exit "$status"
