#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
if [[ ${1:-} != --isolated ]]; then
    exec xvfb-run -a -s "-screen 0 1240x780x24" env DBUS_SESSION_BUS_ADDRESS=unix:path=/tmp/no-atelier-bus GTK_A11Y=none bash "$0" --isolated
fi
export GDK_BACKEND=x11 GSK_RENDERER=cairo ATELIER_DOCK_TEST=1
python3 - <<'PY'
import os,subprocess,tempfile,json,pathlib
with tempfile.TemporaryDirectory(prefix="vue",dir="projets") as tmp:
    folder=pathlib.Path(tmp)
    data=json.loads(pathlib.Path("projets/luciole/projet.json").read_text())
    data["script"]["partie"]=data["script"]["partie"].replace("$Hero.health","$./Hero.health")
    if os.getenv("ATELIER_PATROL_TEST"):data=json.loads(pathlib.Path("templates/sommet.json" if os.getenv("ATELIER_ANIMATION_TEST") else "templates/patrouille.json").read_text())
    if os.getenv("ATELIER_DIAGNOSTIC_TEST"):
        data=json.loads(pathlib.Path("templates/patrouille.json").read_text())
        data["scene"]["jardin"]["Piece1"]["x"]=-92
    if os.getenv("ATELIER_PROPERTIES_TEST"):
        data=json.loads(pathlib.Path("templates/patrouille.json").read_text())
        data["script"]["patrouille"]=data["script"]["patrouille"].replace("extends Enemy2D","extends Enemy2D\nsignal alerte(force)")
    (folder/"projet.json").write_text(json.dumps(data))
    os.environ["ATELIER_REFS_TEST"]=tmp
    log=folder/"gtk.log"
    app=subprocess.Popen(["target/debug/atelier-gba","--project",folder.name],stderr=log.open("w"))
    try:
        subprocess.run(["python3","tests/dock-interactions.py"],check=True)
    finally:
        app.terminate()
        app.wait()
        print(log.read_text()[-400:])
    if os.getenv("ATELIER_PROPERTIES_TEST") or os.getenv("ATELIER_DIAGNOSTIC_TEST") or os.getenv("ATELIER_INSTANCE_TEST") or os.getenv("ATELIER_PATROL_TEST"):raise SystemExit
    events=log.read_text().splitlines()
    assert [s for s in events if s.startswith("validation ")]==["validation true","validation true","validation false"]
    assert any(s.startswith("diagnostic partie ") for s in events)
PY
