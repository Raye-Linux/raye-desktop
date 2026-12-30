#!/bin/sh
# raye-desktop-session: told to end, it ends its session at once and forgets
# RAYE_DESKTOP; when the session ends by itself, its status is kept. labwc gets
# the account's keyboard, language and look, and an account's own files win.
#   test_session.sh <path to raye-desktop-session>
set -eu
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
fail() { echo "FAIL: $1"; cat "$dir/log" 2>/dev/null || true; exit 1; }
here=$(dirname "$1")
printf '#!/bin/sh\necho "$*" >> "%s/log"\n' "$dir" > "$dir/systemctl"
printf '#!/bin/sh\n' > "$dir/loginctl"
printf '#!/bin/sh\necho "start $RAYE_DESKTOP" >> "%s/log"\necho "$2|$XKB_DEFAULT_LAYOUT|$XKB_DEFAULT_VARIANT|${LC_TIME:-}|$XDG_MENU_PREFIX" > "%s/seen"\n[ -n "${SHORT:-}" ] && exit 7\ntrap "sleep 0.3; echo ended >> \\"%s/log\\"; exit 0" TERM\nwhile :; do sleep 0.1; done\n' "$dir" "$dir" "$dir" > "$dir/labwc"
chmod +x "$dir/systemctl" "$dir/loginctl" "$dir/labwc"
mkdir -p "$dir/run" "$dir/config"
PATH="$dir:$PATH" HOME=$dir XDG_CONFIG_HOME=$dir/config XDG_RUNTIME_DIR=$dir/run RAYE_LABWC_DATA=$here/labwc RAYE_KEYBOARD_FILE=$dir/keyboard
export PATH HOME XDG_CONFIG_HOME XDG_RUNTIME_DIR RAYE_LABWC_DATA RAYE_KEYBOARD_FILE
unset LC_TIME XDG_SESSION_ID LABWC_PID 2>/dev/null || true
printf 'XKBLAYOUT="fr"\nXKBVARIANT="oss"\nXKBOPTIONS="$(touch %s/bad)"\n' "$dir" > "$dir/keyboard"
printf '[Formats]\nLC_TIME=fr_FR.UTF-8\nLC_PAPER=$(touch %s/bad)\n' "$dir" > "$dir/config/plasma-localerc"

sh "$1" & pid=$!
sleep 0.7
kill -TERM "$pid"
n=0
while kill -0 "$pid" 2>/dev/null; do
    n=$((n + 1)); [ "$n" -lt 30 ] || { kill -KILL "$pid"; pkill -f "$dir/labwc" || true; fail "still there 3 s after SIGTERM"; }
    sleep 0.1
done
case "$(tr '\n' ';' < "$dir/log")" in
*"start 1;ended;--user kill --kill-whom=all raye-desktop-shell.service;--user stop raye-desktop-session.target raye-desktop-shell.service;--user unset-environment RAYE_DESKTOP "*) ;;
*) fail "the session did not end first, or RAYE_DESKTOP is kept" ;;
esac
made=$dir/run/raye-desktop/labwc
[ "$(cat "$dir/seen")" = "$made|fr|oss|fr_FR.UTF-8|raye-" ] || fail "labwc got: $(cat "$dir/seen")"
[ ! -e "$dir/bad" ] || fail "a settings file was run as a script"
grep -q '<name>RayeNight</name>' "$made/rc.xml" || fail "not the night look"

printf '[General]\nColorScheme=RayeDay\n' > "$dir/config/kdeglobals"
sh "$1" --refresh || fail "the look cannot be changed"
grep -q '<name>RayeDay</name>' "$made/rc.xml" || fail "not the day look"

printf '[Layout]\nLayoutList=de,us\nUse=true\nVariantList=nodeadkeys,\n' > "$dir/config/kxkbrc"
mkdir -p "$dir/config/raye-labwc"
cp "$here/labwc/rc.xml" "$dir/config/raye-labwc/"
status=0; SHORT=1 sh "$1" || status=$?
[ "$status" = 7 ] || fail "status $status instead of 7"
[ "$(cat "$dir/seen")" = "$dir/config/raye-labwc|de,us|nodeadkeys,|fr_FR.UTF-8|raye-" ] || fail "labwc got: $(cat "$dir/seen")"
echo ok
