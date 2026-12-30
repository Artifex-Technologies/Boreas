# shellcheck shell=bash disable=SC2034,SC2154 # read by Yggdrasil's scripts/screenshots.sh, never run by itself
# Boreas' pictures in docs/screenshots, made again from an Yggdrasil checkout, on its headless compositor in a sandbox without a
# network:
#
#   scripts/screenshots.sh --from ../Boreas
#
# A debug build shows what the services said of Winnipeg on 2026-12-30 (app/src/load.rs, `recorded`), with made-up clouds that open
# after midnight, and others on the map.
shots() {
    shot weather                        desktop app boreas
    shot weather-light                  desktop app boreas
    shot aurora                         desktop app boreas aurora
    shot map                            desktop app boreas map
}

WINDOW="window 480 110 960 860; wait 3"
ACTIONS=(
    [weather]="$WINDOW"
    [weather-light]="$WINDOW"
    [aurora]="$WINDOW"
    [map]="$WINDOW; tap 1060 876; wait 2; pointer 960 1060"
)

before_app() {
    export BOREAS_RECORDED=clear
}
