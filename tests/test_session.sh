#!/bin/sh
# raye-desktop-session: told to end, it ends its session at once and forgets
# RAYE_DESKTOP; when the session ends by itself, its status is kept.
#   test_session.sh <path to raye-desktop-session>
set -eu
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
fail() { echo "FAIL: $1"; cat "$dir/log" 2>/dev/null || true; exit 1; }
printf '#!/bin/sh\necho "$*" >> "%s/log"\n' "$dir" > "$dir/systemctl"
printf '#!/bin/sh\necho "start $RAYE_DESKTOP" >> "%s/log"\n[ -n "${SHORT:-}" ] && exit 7\ntrap "sleep 0.3; echo ended >> \\"%s/log\\"; exit 0" TERM\nwhile :; do sleep 0.1; done\n' "$dir" "$dir" > "$dir/labwc"
chmod +x "$dir/systemctl" "$dir/labwc"
PATH="$dir:$PATH"; export PATH

sh "$1" & pid=$!
sleep 0.5
kill -TERM "$pid"
n=0
while kill -0 "$pid" 2>/dev/null; do
    n=$((n + 1)); [ "$n" -lt 30 ] || { kill -KILL "$pid"; pkill -f "$dir/labwc" || true; fail "still there 3 s after SIGTERM"; }
    sleep 0.1
done
[ "$(tr '\n' ';' < "$dir/log")" = "start 1;ended;--user stop raye-desktop-shell.service;--user unset-environment RAYE_DESKTOP WAYLAND_DISPLAY;" ] || fail "the session did not end first, or RAYE_DESKTOP is kept"

status=0; SHORT=1 sh "$1" || status=$?
[ "$status" = 7 ] || fail "status $status instead of 7"
echo ok
