#!/bin/bash
# 1.1 · Modifier la marche de Hero dans une copie de Relais, annuler, rétablir, enregistrer et rouvrir.
set -eu
cd "$(dirname "$0")/.."
if [[ ${1:-} != --isolated ]]; then
    exec xvfb-run -a -s "-screen 0 1240x780x24" env DBUS_SESSION_BUS_ADDRESS=unix:path=/tmp/no-atelier-bus GTK_A11Y=none bash "$0" --isolated
fi
export GDK_BACKEND=x11 GSK_RENDERER=cairo ATELIER_DOCK_TEST=1 ATELIER_ANIM_TEST=Hero
name="anim$$"
trap 'rm -rf "projets/$name"' EXIT
target/debug/atelier-gba --project "$name" --new "$name" relais
log="projets/$name/animation.log"
ATELIER_ANIM_EDIT=crete target/debug/atelier-gba --project "$name" 2>"$log" &
pid=$!
sleep 6
kill "$pid"
wait "$pid" 2>/dev/null || true
grep -Fx 'animation avant [["robot",6],["pas",6]]' "$log"
grep -Fx 'animation modifiee [["robot",9],["pas",6],["pas",6]]' "$log"
grep -Fx 'animation annulee [["robot",9],["pas",6]]' "$log"
grep -Fx 'animation retablie [["robot",9],["pas",6],["pas",6]]' "$log"
grep -Fx 'enregistre true' "$log"
target/debug/atelier-gba --project "$name" 2>/dev/null &
pid=$!
sleep 4
kill "$pid"
wait "$pid" 2>/dev/null || true
python3 - "projets/$name/projet.json" <<'PY'
import json,sys
p=json.load(open(sys.argv[1]))
assert p["scene"]["crete"]["Hero"]["animation"]["clips"]["marche"]["frames"]==[["robot",9],["pas",6],["pas",6]]
assert p["scene"]["vallee"]["Hero"]["animation"]["clips"]["marche"]["frames"]==[["robot",6],["pas",6]]
print("animation · réouverture conforme")
PY
