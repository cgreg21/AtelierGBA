//! Modèles de projet proposés à la création, sans interface.
use crate::scene;
use serde_json::Value;
use std::io;

/// Modèles proposés à la création d’un projet, au format courant, dans l’ordre des menus.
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

fn starter() -> Value {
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

/// Projet neuf tiré du modèle `title` de [`TEMPLATES`].
pub(crate) fn template_named(title: &str) -> io::Result<Value> {
    let source = match title {
        "Vide" => return Ok(starter()),
        "Plateforme" => include_str!("../../templates/sommet.json"),
        "Ascension" => include_str!("../../templates/ascension.json"),
        "Luciole" => include_str!("../../templates/luciole.json"),
        "Patrouille" => include_str!("../../templates/patrouille.json"),
        "Aventure" => include_str!("../../templates/aventure.json"),
        "Relais" => include_str!("../../templates/relais.json"),
        "Trois Balises" => include_str!("../../templates/balises.json"),
        "RPG" => include_str!("../../templates/rpg.json"),
        "Action-aventure" => include_str!("../../templates/action.json"),
        _ => return Err(io::Error::other("Modèle inconnu")),
    };
    Ok(serde_json::from_str(source)?)
}

#[test]
fn every_template_compiles() {
    for title in TEMPLATES {
        let p = template_named(title).unwrap();
        crate::project::code(&p).unwrap_or_else(|e| panic!("{title} · {e}"));
    }
    assert!(template_named("Inconnu").is_err());
}
