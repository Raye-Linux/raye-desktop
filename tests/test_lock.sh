#!/bin/sh
# raye-desktop-lock --run without 3D goes to swaylock, also when the graphics
# answer slowly; a lock screen that was killed is no unlock.
#   test_lock.sh <path to raye-desktop-lock>
set -eu
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
fail() { echo "FAIL: $1"; cat "$dir/log" 2>/dev/null || true; exit 1; }
made=$dir/run/raye-desktop
mkdir -p "$dir/bin" "$dir/run"
printf '#!/bin/sh\n[ -z "${SLOW:-}" ] || sleep 2\necho "OpenGL core profile renderer: llvmpipe"\n' > "$dir/bin/eglinfo"
printf '#!/bin/sh\n' > "$dir/bin/systemd-notify"
printf '#!/bin/sh\necho hyprlock >> "$LOG"\nexit 1\n' > "$dir/bin/hyprlock"
printf '#!/bin/sh\nsleep 2.5\n' > "$dir/bin/swayidle"
printf '#!/bin/sh\necho swaylock >> "$LOG"\necho\nsleep 0.3\n[ "$DOES" != killed ] || kill -KILL $$\n' > "$dir/bin/swaylock"
chmod +x "$dir/bin/"*
data=${RAYE_LOCK_DATA:-$(dirname "$1")/lock}
export PATH="$dir/bin:$PATH" XDG_RUNTIME_DIR="$dir/run" HOME="$dir" RAYE_LOCK_DATA="$data" LOG="$dir/log" DOES=
script=$1

# run DOES STATUS LOG LOCKED: how it went
run() {
    : > "$LOG"; status=0
    DOES=$1 sh "$script" --run 2>/dev/null || status=$?
    [ "$status" = "$2" ] || fail "$1: status $status instead of $2"
    [ "$(tr '\n' ' ' < "$LOG")" = "$3" ] || fail "$1: not $3"
    [ "$(ls "$made" | grep -c '^locked$')" = "$4" ] || fail "$1: the locked mark is wrong"
}
run opened 0 "swaylock " 0
run killed 1 "swaylock " 1

# a slow answer: asked at the start of the session, it is there for the lock
rm -f "$made/graphics"
SLOW=1 run opened 0 "hyprlock swaylock " 0
[ ! -e "$made/graphics" ] || fail "half an answer is kept"
SLOW=1 sh "$script" --idle
SLOW=1 run opened 0 "swaylock " 0
[ "$(ls "$made" | grep -c graphics)" = 1 ] || fail "files are left"
echo ok
