#!/usr/bin/env bash
# Fails unless the installed Flatpak can start a program on the host with its
# variables handed over in a pipe. Run it in a dbus-run-session.
#
#   flatpak-reaches-host.sh <app id>
set -euo pipefail

host_only=$(mktemp)
flatpak run --user --command=sh "$1" -euc '
  test ! -e "$1"
  printf "HONK=1\0" |
    flatpak-spawn --host --watch-bus --env-fd=3 --directory="$HOME" sh -c "test -e $1 && printenv HONK" 3<&0 < /dev/null
' sh "$host_only"
