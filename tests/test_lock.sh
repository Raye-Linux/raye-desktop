#!/bin/sh
# raye-desktop-lock --run: hyprlock with 3D, swaylock without it or when nobody
# knows; a lock screen that was killed is no unlock.
#   test_lock.sh <path to raye-desktop-lock>
set -eu
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
fail() { echo "FAIL: $1"; cat "$dir/log" 2>/dev/null || true; exit 1; }
made=$dir/run/raye-desktop
mkdir -p "$dir/bin" "$dir/run"
printf '#!/bin/sh\n[ -z "${SLOW:-}" ] || sleep 2\necho "OpenGL core profile renderer: ${CARD:-llvmpipe}"\n' > "$dir/bin/eglinfo"
printf '#!/bin/sh\n' > "$dir/bin/systemd-notify"
printf '#!/bin/sh\necho hyprlock >> "$LOG"\n[ "$DOES" != broken ] || exit 1\necho onLockLocked\nsleep 0.3\n' > "$dir/bin/hyprlock"
printf '#!/bin/sh\nsleep 2.5\n' > "$dir/bin/swayidle"
printf '#!/bin/sh\necho swaylock >> "$LOG"\necho "$*" > "$LOG.words"\necho\nsleep 0.3\n[ "$DOES" != killed ] || kill -KILL $$\n' > "$dir/bin/swaylock"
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

# no answer in time: swaylock, which is seen everywhere, and nothing is kept
rm -f "$made/graphics"
SLOW=1 run opened 0 "swaylock " 0
[ "$(ls "$made" | grep -c graphics)" = 0 ] || fail "half an answer is kept"
# asked at the start of the session, a slow answer is there for the lock, and
# what an earlier session left does not count
echo 'OpenGL core profile renderer: llvmpipe' > "$made/graphics"
CARD='AMD Radeon' SLOW=1 sh "$script" --graphics
SLOW=1 run opened 0 "hyprlock " 0
SLOW=1 run broken 0 "hyprlock swaylock " 0
[ "$(ls "$made" | grep -c graphics)" = 1 ] || fail "files are left"
rm -f "$made/graphics"
SLOW=1 sh "$script" --idle
grep -q llvmpipe "$made/graphics" || fail "not asked again without an answer"
rm -f "$made/graphics"

# the picture speaks the session's language, or English; never a ring at rest
unset LANGUAGE LC_ALL LC_MESSAGES
for language in en de es fr hu it pt ru uk; do
    LANG=$language.UTF-8 run opened 0 "swaylock " 0
    grep -q "/plain-$language.png" "$LOG.words" || fail "$language: another picture"
    [ -s "$data/plain-$language.png" ] || fail "$language: no picture"
done
LANG=sv_SE.UTF-8 run opened 0 "swaylock " 0
grep -q '/plain-en.png' "$LOG.words" || fail "a language we do not have is not English"
LANG=../x run opened 0 "swaylock " 0
grep -q '^-R 1 -C /dev/null ' "$LOG.words" || fail "the account's own settings count"
! grep -q idle-visible "$LOG.words" || fail "the ring shows at rest"
echo ok
