//! Modèles de projet proposés à la création, sans interface.
use crate::{project, scene};
use serde_json::Value;
use std::io;

/// Modèles proposés à la création d’un projet, au format courant.
pub(crate) const TEMPLATES: [&str; 10] = [
    "Vide",
    "Plateforme",
    "Ascension",
    "Luciole",
    "Patrouille",
    "Aventure",
    "Relais",
    "Trois Balises",
    "RPG",
    "Action-aventure",
];

pub(crate) fn starter() -> Value {
    let mut p: Value = serde_json::from_str(include_str!("../../tests/orbite.json")).unwrap();
    p["script"]["depart"]=Value::from("extends Node2D\n\nfunc _ready():\n    pass\n\nfunc _process(delta):\n    if Input.is_action_just_pressed(\"a\"):\n        $Son.play()\n");
    let mut world = scene::empty();
    world["World"]["script"] = Value::from("depart");
    world["Hero"] = scene::node("Player2D", "World");
    world["Hero"]["asset"] = Value::from("fusee");
    world["Son"] = scene::node("AudioPlayer", "Hero");
    world["Son"]["asset"] = Value::from("laser");
    p["scene"] = serde_json::json!({"niveau":world});
    p["start"] = Value::from("niveau");
    p
}

pub(crate) fn rpg() -> Value {
    serde_json::from_str(include_str!("../../templates/rpg.json")).unwrap()
}

pub(crate) fn action() -> Value {
    serde_json::from_str(include_str!("../../templates/action.json")).unwrap()
}

pub(crate) fn beacons() -> Value {
    serde_json::from_str(include_str!("../../templates/balises.json")).unwrap()
}

pub(crate) fn relay() -> Value {
    serde_json::from_str(include_str!("../../templates/relais.json")).unwrap()
}

pub(crate) fn platform() -> Value {
    serde_json::from_str(include_str!("../../templates/sommet.json")).unwrap()
}

pub(crate) fn template_named(title: &str) -> io::Result<Value> {
    let p = match title {
        "Plateforme" => platform(),
        "Ascension" => serde_json::from_str(include_str!("../../templates/ascension.json")).unwrap(),
        "Luciole" => serde_json::from_str(include_str!("../../templates/luciole.json")).unwrap(),
        "Patrouille" => serde_json::from_str(include_str!("../../templates/patrouille.json")).unwrap(),
        "Aventure" => serde_json::from_str(include_str!("../../templates/aventure.json")).unwrap(),
        "Relais" => relay(),
        "Trois Balises" => beacons(),
        "RPG" => rpg(),
        "Action-aventure" => action(),
        _ => starter(),
    };
    project::validate(&p).map_err(io::Error::other)?;
    Ok(p)
}
