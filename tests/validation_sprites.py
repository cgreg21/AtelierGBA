"""Crée une scène de mesure isolée depuis une copie du modèle Relais."""
import json, os, pathlib, shutil, subprocess, tempfile
from contextlib import ExitStack
os.chdir(pathlib.Path(__file__).resolve().parents[1])
subprocess.run(["cargo","build","--locked"],check=True)
with ExitStack() as cleanup:
    project = pathlib.Path(tempfile.mkdtemp(prefix="mesure",dir="projets"))
    cleanup.callback(shutil.rmtree, project)
    source=pathlib.Path("templates/relais.json").read_bytes()
    (project/"projet.json").write_bytes(source)
    folder=project.with_name(project.name+"_f3")
    if folder.exists(): raise FileExistsError(folder)
    subprocess.run(["./atelier-gba","--project",project.name,"--migrer"],check=True)
    assert (project/"projet.json").read_bytes()==source
    cleanup.callback(shutil.rmtree, folder)
    p=json.loads((folder/"projet.json").read_bytes())
    s=p["scene"]["crete"]
    world=dict(s["World"],script="")
    def actor(name,x):
        return dict(s["Hero"],type="Sprite2D",asset=name,x=x,y=0,sequence="",animation=None)
    hero=dict(actor("robot",0),type="AnimatedSprite2D",animation=dict(s["Hero"]["animation"],default="marche"))
    p["scene"]={"crete":{"World":world,"Hero":hero,"Grand":actor("grand",-75),"Boss":actor("boss",64)}}
    for name,w,h,col in [("grand",32,48,2),("boss",96,96,5)]:
        p["sprite"][name]=dict(width=w,height=h,pixels=[col]*(w*h))
    (folder/"projet.json").write_text(json.dumps(p))
    subprocess.run(["./atelier-gba","--project",folder.name,"--build"],check=True)
    subprocess.run(["cargo","test","--locked","timeline_and_pieces","--","--ignored"],env=dict(os.environ,MESURE_ROM=str(folder/"jeu/jeu.gba")),check=True)
