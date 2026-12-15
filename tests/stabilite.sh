#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
if [[ ${1:-} != --isolated ]]; then
    cargo build --locked
    exec xvfb-run -a -s "-screen 0 1240x780x24" env DBUS_SESSION_BUS_ADDRESS=unix:path=/tmp/no-atelier-bus GTK_A11Y=none bash tests/stabilite.sh --isolated
fi
export GDK_BACKEND=x11 GSK_RENDERER=cairo
python3 -u - <<'PY'
from pathlib import Path
import tempfile, subprocess, shutil, os, json, secrets
from contextlib import ExitStack
cli="target/debug/atelier-gba"
def play(d):
    subprocess.run([cli,"--project",d.name],env=dict(os.environ,ATELIER_TEST="1"),check=True,timeout=40)
with ExitStack() as stack:
    def fresh(*args):
        d=Path("projets")/("test"+secrets.token_hex(5))
        subprocess.run([cli,*args,d.name],check=True)
        stack.callback(shutil.rmtree,d)
        return d
    d=fresh("--new")
    source=d/"projet.json"
    initial=source.read_bytes()
    print("Projet neuf",d)
    subprocess.run([cli,"--project",d.name,"--build"],check=True)
    assert (d/"jeu/jeu.gba").stat().st_size>192
    play(d)
    source.rename(d/"projet.precedent.json")
    source.write_bytes(b"{")
    restored=fresh("--project",d.name,"--recover")
    assert source.read_bytes()==b"{" and json.loads((restored/"projet.json").read_bytes())==json.loads(initial)
    subprocess.run([cli,"--project",restored.name,"--export"],check=True)
    for folder in [Path("."),*(Path("projets")/n for n in ("luciole","ascension","sommet","initiation"))]:
        copy=Path(stack.enter_context(tempfile.TemporaryDirectory(prefix="ancien",dir="projets")))
        print("Réouverture",folder)
        shutil.copy(folder/"projet.json",copy)
        subprocess.run([cli,"--project",copy.name,"--export"],check=True)
        shutil.copy(folder/"jeu/jeu.gba",copy/"jeu")
        play(copy)
        assert (copy/"projet.json").read_bytes()==(folder/"projet.json").read_bytes()
PY
