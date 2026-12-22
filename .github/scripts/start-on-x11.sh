#!/usr/bin/env bash
# Starts the desktop app on a virtual X screen and fails unless its page comes
# up and the app is still alive ten seconds later, bound to X11.
#
#   start-on-x11.sh <command>...
set -euo pipefail

log=$(mktemp)
setsid xvfb-run -a -s '-screen 0 1280x800x24' "$@" > "$log" 2>&1 &
run=$!
trap 'kill -- "-$run" 2>/dev/null || true; wait "$run" || true' EXIT

where_it_waits() {
  ps -eo pid,ppid,etimes,stat,wchan:24,args --forest | grep -v '\]$'
  for pid in $(pgrep -x desktop-goose-u); do
    sudo gdb -p "$pid" -batch -ex 'thread apply all bt 25' 2>/dev/null || true
  done
}

# A D-Bus call nobody answers gives up after 25 seconds, so a slow start is
# told apart from one that hangs.
page=""
for ((i = 0; i < 90; i++)); do
  page=$(pgrep -f WebKitWebProcess | head -n 1) && break
  kill -0 "$run" 2>/dev/null || break
  if ((i == 10)); then where_it_waits; fi
  sleep 1
done

if [ -z "$page" ]; then
  cat "$log"
  where_it_waits
  echo "::error::no page is running after $i seconds"
  exit 1
fi
echo "the page was there after $i seconds"

# An AppImage starts the program under a name of its own, but the page is
# always the program's child.
app=$(ps -o ppid= -p "$page" | tr -d ' ')
tr '\0' '\n' < "/proc/$app/environ" | grep -x GDK_BACKEND=x11

sleep 10
cat "$log"
if grep -q panicked "$log" || ! kill -0 "$app" || ! kill -0 "$page"; then
  echo "::error::the app did not survive its start"
  exit 1
fi
