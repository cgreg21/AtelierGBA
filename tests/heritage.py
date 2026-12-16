"""Projet commun aux essais GTK et mGBA des scènes héritées."""
import copy
import json
from pathlib import Path


def node(kind, parent):
    return dict(type=kind, parent=parent, asset="", script="", x=0, y=0,
                speed=2, radius=8, tiles=[], sequence="", text="Score",
                counter=False, frames=60, visible=True)


def project():
    p = json.loads(Path("templates/patrouille.json").read_text())
    p["script"]["patrouille"] = """extends Enemy2D
@export var bonus = 1
func _ready():
    self.x = bonus
    $./Horloge.restart()
func _on_Horloge_timeout():
    self.x += 10
    $./Horloge.restart()
"""
    p["script"]["horloge"] = """extends Timer
@export var attente = 3
func _ready():
    self.x = attente
"""
    base = p["scene"]["ennemi"]
    base["Garde"]["exports"] = {"bonus": 1}
    base["Garde"]["travel"] = 0
    base["Horloge"]["script"] = "horloge"
    base["Insigne"] = node("Sprite2D", "Garde")
    base["Insigne"]["asset"] = base["Garde"]["asset"]
    base["Message"] = node("Label", "Garde")
    base["Message"]["text"] = "BASE"
    chief = node("Node2D", "")
    chief.update(instance="ennemi", editable=True, overrides={"travel": 0},
                 exports={"bonus": 3}, inner={"Horloge": {"frames": 12},
                                            "Message": {"text": "CHEF"}})
    p["scene"]["chef"] = {"Garde": chief, "Aura": node("Node2D", "Garde")}
    elite = node("Node2D", "")
    elite.update(instance="chef", editable=True, overrides={}, exports={"bonus": 5},
                 inner={"Horloge": {"frames": 8}, "Insigne": {"rotation": 30}})
    p["scene"]["elite"] = {"Garde": elite}
    for v in p["scene"]["jardin"].values():
        if v.get("instance") == "ennemi":
            v["exports"] = {}
    first = p["scene"]["jardin"]["Garde"]
    first.update(instance="elite", editable=True, exports={"bonus": 7},
                 inner={"Horloge": {"frames": 6, "exports": {"attente": 7}},
                        "Message": {"text": "LOCAL"}})
    p["scene"]["jardin"]["Veilleur"]["instance"] = "elite"
    p["script"]["partie"] = """extends Node2D
var image = 0
func _process(delta):
    image += 1
    if image == 45:
        Save.set(0, $Garde.x)
        Save.set(1, $Veilleur.x)
        Save.set(2, $Garde/Insigne.rotation_degrees)
        if $Garde/Message.text == "LOCAL":
            Save.set(3, 1)
        Save.set(4, $Garde/Horloge.x)
        print("heritage", $Garde.x)
        Save.checkpoint()
"""
    return copy.deepcopy(p)
