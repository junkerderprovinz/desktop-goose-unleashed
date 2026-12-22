#!/usr/bin/env bash
# Starts the desktop app on a virtual X screen and fails unless its page comes
# up, stays up and is bound to X11.
#
#   start-on-x11.sh <command>...
set -euo pipefail

log=$(mktemp)
setsid xvfb-run -a -s '-screen 0 1280x800x24' "$@" > "$log" 2>&1 &
run=$!
trap 'kill -- "-$run" 2>/dev/null || true; wait "$run" || true' EXIT

# A D-Bus call nobody answers gives up after 25 seconds, so a slow start is
# told apart from one that hangs.
page=""
for ((i = 0; i < 90; i++)); do
  page=$(pgrep -f WebKitWebProcess | head -n 1) && break
  kill -0 "$run" 2>/dev/null || break
  sleep 1
done

if [ -z "$page" ]; then
  cat "$log"
  ps -eo pid,ppid,etimes,stat,wchan:24,args --forest | grep -v '\]$' || true
  for pid in $(pgrep -x desktop-goose-u); do
    sudo gdb -p "$pid" -batch -ex 'thread apply all bt 25' 2>/dev/null || true
  done
  echo "::error::no page is running after $i seconds"
  exit 1
fi

echo "the page was there after $i seconds"
sleep 10
cat "$log"
# An AppImage starts the program under a name of its own, but the page is
# always the program's child.
app=$(ps -o ppid= -p "$page" | tr -d ' ')
tr '\0' '\n' < "/proc/$app/environ" | grep -x GDK_BACKEND=x11
