#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
cargo build --locked
python3 - <<'PY'
import os, pathlib, shutil, subprocess, tempfile
with tempfile.TemporaryDirectory(prefix="rom",dir="projets") as tmp:
    folder=pathlib.Path(tmp)
    source=pathlib.Path("templates/aventure.json")
    shutil.copy(source,folder/"projet.json")
    cli=["target/debug/atelier-gba","--project",folder.name]
    subprocess.run(cli+["--scene","bosquet"],check=True)
    test=(folder/"essai/essai.gba").read_bytes()
    subprocess.run(cli+["--release"],check=True)
    assert (folder/"essai/essai.gba").read_bytes()==test
    assert (folder/"projet.json").read_bytes()==source.read_bytes()
    assert not (folder/"jeu").exists()
    env=dict(os.environ,AVENTURE_PROJECT=tmp,AVENTURE_ROM=str(folder/"distribution/distribution.gba"))
    for name in ["separate_roms","adventure_resume"]:
        subprocess.run(["cargo","test","--locked",name,"--","--ignored"],env=env,check=True)
PY
