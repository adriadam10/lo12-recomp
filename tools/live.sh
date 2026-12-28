#!/usr/bin/env bash
# The game open and taking orders: look at a scene, decide what to press, press it, look again.
# Why: a run with its presses written beforehand is blind, and each try starts from the title again.
# Usage: tools/live.sh start [GAME ARGUMENTS]    in a gamescope session nobody sees or hears (WINDOW=1: in its window)
#        tools/live.sh do "ORDER;ORDER..."       waits until they are done, and writes and names a picture
#        tools/live.sh log                       the end of the log
#        tools/live.sh stop
# Orders: game-build/app/src/ctl.rs. DATA: the folder with its saves and settings (scratchpad/live). GAME: the copy (game).
# With a library that counts (tools/train.sh), its counts are left there too. PROGRAM: another build of the program, to compare; a package's writes in its data folder's logs/, and LOG says where. The game's code is the one `lo12 build` left in data/code.
set -euo pipefail
cd "$(dirname "$0")/.."
data=$(realpath -m "${DATA:-scratchpad/live}")
pipe=$data/ctl log=$data/live.log picture=$data/live.png
[ -z "${LOG:-}" ] || log=$data/$LOG

running() { [ -s "$data/pid" ] && kill -0 "$(cat "$data/pid")" 2> /dev/null; }

case ${1:-} in
start)
    if running; then echo "already open: tools/live.sh stop"; exit 1; fi
    shift
    { pgrep -ax lo12-game || true; } | sed -n 's/^\([0-9]*\) .*--data \([^ ]*\).*/also open, and measured with this one: \2 (pid \1)/p'
    mkdir -p "$data"; rm -f "$pipe" "$picture"; mkfifo "$pipe"
    [ -e "$data/code" ] || ln -s "$PWD/data/code" "$data/code"
    around=()
    [ -n "${WINDOW:-}" ] || around=(env SDL_AUDIO_DRIVER=dummy gamescope --backend headless -W 1280 -H 720 --)
    LLVM_PROFILE_FILE=$data/%p.profraw LO12_CTL=$pipe setsid nohup "${around[@]}" "${PROGRAM:-target/release/lo12-game}" --play --data "$data" --disc "${GAME:-game}" "$@" > "$log" 2>&1 < /dev/null &
    echo $! > "$data/pid"
    for _ in {1..100}; do rg -q '^ctl: reading' "$log" && { echo "open; log in $log"; exit 0; }; running || break; sleep 0.1; done
    echo "it did not open:"; tail -n 15 "$log"; exit 1 ;;
do)
    running || { echo "not open: tools/live.sh start"; exit 1; }
    before=$(wc -l < "$log"); rm -f "$picture"
    { tr ';' '\n' <<< "$2"; echo "shot $picture"; } > "$pipe"
    until tail -n +$((before + 1)) "$log" | rg -q "^ctl: shot .*written"; do
        running || { echo "the game ended:"; tail -n 20 "$log"; exit 1; }
        sleep 0.1
    done
    tail -n +$((before + 1)) "$log" | rg '^ctl: failed|^\[(module|name)\]|panicked|error' || true
    echo "$picture" ;;
log) tail -n "${2:-30}" "$log" ;;
stop)
    running || exit 0
    echo exit > "$pipe"
    for _ in {1..50}; do running || exit 0; sleep 0.1; done
    kill "$(cat "$data/pid")" ;;
*) sed -n '2,9p' "$0"; exit 2 ;;
esac
