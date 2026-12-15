#!/bin/bash
set -eu
if [[ ${1:-} == --grid ]]; then export ATELIER_GRID_TEST=1 ATELIER_SCENE_TEST=1; fi
if [[ ${1:-} == --scene ]]; then export ATELIER_SCENE_TEST=1; fi
if [[ ${1:-} != --isolated ]]; then
    exec xvfb-run -a -s "-screen 0 1240x780x24" env DBUS_SESSION_BUS_ADDRESS=unix:path=/tmp/no-atelier-bus GTK_A11Y=none bash "$0" --isolated
fi
cd "$(dirname "$0")/.."
export GDK_BACKEND=x11 GSK_RENDERER=cairo ATELIER_DOCK_TEST=1
target/debug/atelier-gba --project luciole 2>/tmp/atelier-dock-run.log &
pid=$!
trap 'kill "$pid" 2>/dev/null || true' EXIT
python3 tests/dock-interactions.py
if [[ ${ATELIER_GRID_TEST:-} == 1 ]]; then exit 0; fi
if [[ ${ATELIER_SCENE_TEST:-} == 1 ]]; then
    for event in "arbre Garde Hero Child" "node Hero editor_locked true" "node Hero editor_locked false" "node Hero visible false" "node Hero visible true" "copie Hero2"; do
        grep -Fx "$event" /tmp/atelier-dock-run.log
    done
    exit 0
fi
grep -F 'dock 0 Some(4) Swap' /tmp/atelier-dock-run.log
grep -F 'dock 0 Some(2) Top' /tmp/atelier-dock-run.log
grep -F 'dock 0 Some(4) Tab' /tmp/atelier-dock-run.log
grep -F 'tab 4' /tmp/atelier-dock-run.log
