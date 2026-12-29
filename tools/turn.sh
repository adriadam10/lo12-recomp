#!/usr/bin/env bash
# turn: takes the turn of the game in DATA (scratchpad/live), held until the script that called it ends, what it starts included.
# With it taken by another script, it says which and ends this one.
# Why: two scripts drove the same game at once (29/12/2026): a recording had to be made again, and a picture was of another scene.
turn() {
    local of who; of=$(realpath -m "${DATA:-scratchpad/live}")
    [ "${GAME_TURN:-}" != "$of" ] || return 0
    mkdir -p "$(dirname "$of")"
    exec 9>> "$of.turn"
    if ! flock -n 9; then who=$(cat "$of.turn"); echo "another script is playing $of: ${who:-it does not say which}" >&2; exit 1; fi
    echo "$$ $0" > "$of.turn"
    export GAME_TURN=$of
}
