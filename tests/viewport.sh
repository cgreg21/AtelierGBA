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
    data=json.loads(pathlib.Path("projets/ascension/projet.json").read_text())
    data["scene"]["tour"]["World"].update(x=0,y=0)
    (folder/"projet.json").write_text(json.dumps(data))
    os.environ["ATELIER_VIEW_TEST"]=tmp
    app=subprocess.Popen(["target/debug/atelier-gba","--project",folder.name])
    try:
        subprocess.run(["python3","tests/dock-interactions.py"],check=True)
    finally:
        app.terminate()
        app.wait()
        log=folder/"compilation.log"
        if log.exists(): print(log.read_text()[-400:])
PY
