#!/bin/sh
# A real server, by hand (not in CI): connect with Ctrl+K in a private
# Xvfb and a private D-Bus session (its own gvfs), list the server's top
# folder read-only, screenshot it, disconnect. SSH uses your own config
# and keys. Usage: tests/server.sh PATH/TO/nirufm sftp://HOST [SHOT.png]
set -eu
BIN=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
URI=$2
SHOT=${3:-}
SB=$(mktemp -d)
export XDG_RUNTIME_DIR=$SB/run XDG_STATE_HOME=$SB/state XDG_CACHE_HOME=$SB/cache
mkdir -m 700 "$XDG_RUNTIME_DIR"
D=:$((90 + $$ % 9))
Xvfb "$D" -screen 0 1280x800x24 -nolisten tcp >/dev/null 2>&1 &
XP=$!
export DISPLAY=$D BIN URI SB SHOT
sleep 1
dbus-run-session -- sh -c '
  NIRUFM_PLACES=1 "$BIN" "$SB" 2>"$SB/err" &
  P=$!
  sleep 1.5
  xdotool key ctrl+k; sleep 0.5
  xdotool key ctrl+a; xdotool type --delay 30 "$URI"; xdotool key Return
  n=0
  until grep -q "^state .* dir $XDG_RUNTIME_DIR/gvfs/" "$SB/err" || [ $n -ge 60 ]; do sleep 0.5; n=$((n+1)); done
  sleep 2
  grep "^state " "$SB/err" | tail -1
  grep "^message " "$SB/err" | tail -1 || true
  [ -n "$SHOT" ] && import -window root "$SHOT"
  gio mount -u "$URI" || true
  kill $P 2>/dev/null || true
'
kill $XP 2>/dev/null || true
grep -q "^state .* dir $SB/run/gvfs/" "$SB/err" && echo "PASS: listed $URI" || { echo "FAIL"; tail -5 "$SB/err"; }
rm -rf "$SB"
