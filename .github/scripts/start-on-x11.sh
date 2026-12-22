#!/usr/bin/env bash
# Starts the desktop app on a virtual X screen and fails unless its page comes
# up and the app is still alive ten seconds later, bound to X11. Run it in a
# dbus-run-session, because a runner's own session answers slowly.
#
#   start-on-x11.sh <command>...
set -euo pipefail

log=$(mktemp)
setsid xvfb-run -a -s '-screen 0 1280x800x24' "$@" > "$log" 2>&1 &
run=$!
trap 'cat "$log"; kill -- "-$run" 2>/dev/null || true; wait "$run" || true' EXIT

page=""
for ((i = 0; i < 40; i++)); do
  page=$(pgrep -f WebKitWebProcess | head -n 1) && break
  kill -0 "$run" 2>/dev/null || break
  sleep 1
done

if [ -z "$page" ]; then
  ps -eo pid,ppid,etimes,stat,wchan:24,args --forest | grep -v '\]$'
  for pid in $(pgrep -x desktop-goose-u); do
    sudo gdb -p "$pid" -batch -ex 'thread apply all bt 25' 2>/dev/null || true
  done
  echo "::error::no page is running after $i seconds"
  exit 1
fi
echo "the page was there after $i seconds"

# The page inherits what the app set for itself, which does not show in the
# app's own environment.
tr '\0' '\n' < "/proc/$page/environ" | grep -E '^GDK_BACKEND=x11(,|$)' ||
  { echo "::error::GDK_BACKEND is not x11, so the app would run on Wayland"; exit 1; }

sleep 10
if grep -q panicked "$log" || ! kill -0 "$page"; then
  echo "::error::the app did not survive its start"
  exit 1
fi
