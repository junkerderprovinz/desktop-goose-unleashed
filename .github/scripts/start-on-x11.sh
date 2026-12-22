#!/usr/bin/env bash
# Starts the desktop app on a virtual X screen and fails unless it is still
# there after a while, with its page loaded and bound to X11.
#
#   start-on-x11.sh <command>...
set -euo pipefail

log=$(mktemp)
xvfb-run -a -s '-screen 0 1280x800x24' "$@" > "$log" 2>&1 &
sleep 20
cat "$log"

page=$(pgrep -f WebKitWebProcess | head -n 1) || { echo "::error::no page is running after 20 seconds"; exit 1; }
# An AppImage starts the program under a name of its own, but the page is
# always the program's child.
app=$(ps -o ppid= -p "$page" | tr -d ' ')
tr '\0' '\n' < "/proc/$app/environ" | grep -x GDK_BACKEND=x11
kill "$app"
wait || true
