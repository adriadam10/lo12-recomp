#!/usr/bin/env bash
# Makes again crates/code/game.profdata.xz: which functions of the game run, for the player's compiler to put them together.
# Why: the game has 66,000 functions and an event runs a few thousand, spread over 190 MB. With the profile its code takes fewer cycles a picture:
#      18 % in badminton, 4 % in Dream Discus (neither was played to make it) and 10 % in the 100 m (28/12/2026, two pairs of runs).
# Usage: tools/train.sh build    makes the library that counts (ten minutes) in scratchpad/train; then the game is played with it,
#                                DATA=scratchpad/train tools/live.sh start: as many events as can be, for what never runs is made small, not fast
#        tools/train.sh finish   closes the game and writes the profile
# After a change of the recompiler, a function that is another loses its counts and nothing else: train again now and then.
# It needs llvm-profdata, of the LLVM of the Rust compiler or newer. CARGO: another cargo command (with --config, say). Linux only.
set -euo pipefail
cd "$(dirname "$0")/.."
export DATA=scratchpad/train
case ${1:-} in
build)
    mkdir -p "$DATA"; rm -f "$DATA"/*.profraw
    read -ra cargo <<< "${CARGO:-cargo}"
    "${cargo[@]}" run --release -p lo12 -- build game "$DATA/code" count
    "${cargo[@]}" build --release -p lo12-game ;;
finish)
    tools/live.sh stop
    llvm-profdata merge --sparse -o "$DATA/game.profdata" "$DATA"/*.profraw
    xz -9 -c "$DATA/game.profdata" > crates/code/game.profdata.xz
    llvm-profdata show "$DATA/game.profdata"; ls -l crates/code/game.profdata.xz ;;
*) sed -n '2,9p' "$0"; exit 2 ;;
esac
