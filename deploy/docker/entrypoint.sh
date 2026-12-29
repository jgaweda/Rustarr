#!/bin/sh
# Runs the host as PUID:PGID (Unraid default 99:100, nobody:users).
set -e
PUID="${PUID:-99}"; PGID="${PGID:-100}"
mkdir -p "${PF_DATA_DIR:-/config}"
if [ "$(id -u)" = "0" ]; then
  if [ "$(stat -c %u:%g "${PF_DATA_DIR:-/config}")" != "$PUID:$PGID" ]; then
    chown -R "$PUID:$PGID" "${PF_DATA_DIR:-/config}"
  fi
  umask 0002
  exec setpriv --reuid="$PUID" --regid="$PGID" --clear-groups /usr/local/bin/platform "$@"
fi
exec /usr/local/bin/platform "$@"
