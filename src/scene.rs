pub mod gameplay;

pub mod classes;
pub mod groups;
pub mod hierarchy;

use crate::project::{valid, GROUPS};
use serde_json::{json, Value};
pub const TYPES: [&str; 26] = [
    "Node2D",
    "ActionHero2D",
    "ActionEnemy2D",
    "RpgParty",
    "RpgBattle",
    "Player2D",
    "Platformer2D",
    "Camera2D",
    "Marker2D",
    "Portal2D",
    "Path2D",
    "Sprite2D",
    "Area2D",
    "Timer",
    "AudioPlayer",
    "MusicPlayer",
    "AnimatedSprite2D",
    "TileMap",
    "StaticBody2D",
    "Label",
    "DialogBox",
    "ChoiceMenu",
    "HealthBar",
    "Enemy2D",
    "Pickup2D",
    "Particles2D",
];
pub fn asset(kind: &str) -> Option<&'static str> {
    match kind {
        "Sprite2D" | "AnimatedSprite2D" | "Player2D" | "ActionHero2D" | "RpgParty" | "Platformer2D"
        | "Enemy2D" | "ActionEnemy2D" | "Pickup2D" | "Particles2D" => Some("sprite"),
        "AudioPlayer" => Some("son"),
        "MusicPlayer" => Some("musique"),
        _ => None,
    }
}
/// Nœuds dessinés par un sprite : ils acceptent rotation, échelle et miroir.
pub fn transformable(kind: &str) -> bool {
    matches!(
        kind,
        "Platformer2D"
            | "Player2D"
            | "ActionHero2D"
            | "RpgParty"
            | "Sprite2D"
            | "AnimatedSprite2D"
            | "Enemy2D"
            | "ActionEnemy2D"
            | "Pickup2D"
    )
}
/// Transformation d’un nœud : rotation en degrés (sens horaire), échelles en
/// pourcentage, miroirs. Les clés sont facultatives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform2 {
    pub rotation: i64,
    pub scale_x: i64,
    pub scale_y: i64,
    pub flip_h: bool,
    pub flip_v: bool,
}
pub fn transform_of(v: &Value) -> Transform2 {
    Transform2 {
        rotation: v["rotation"].as_i64().unwrap_or(0),
        scale_x: v["scale_x"].as_i64().unwrap_or(100),
        scale_y: v["scale_y"].as_i64().unwrap_or(100),
        flip_h: v["flip_h"] == true,
        flip_v: v["flip_v"] == true,
    }
}
fn check_transform(v: &Value) -> Result<(), String> {
    for (k, lo, hi) in [("rotation", -360, 360), ("scale_x", 10, 790), ("scale_y", 10, 790)] {
        if !v[k].is_null() && !v[k].as_i64().is_some_and(|x| (lo..=hi).contains(&x)) {
            return Err(format!("vérifier {k} · {lo} à {hi}"));
        }
    }
    for k in ["flip_h", "flip_v"] {
        if !v[k].is_null() && !v[k].is_boolean() {
            return Err(format!("vérifier {k}"));
        }
    }
    Ok(())
}
pub fn node(kind: &str, parent: &str) -> Value {
    json!({"type":kind,"parent":parent,"asset":"","script":"","x":0,"y":0,"speed":2,"radius":8,"tiles":if kind=="TileMap"{vec!["";150]}else{vec![]},"sequence":"","text":"Score","counter":false,"frames":60,"visible":true})
}
pub fn empty() -> Value {
    json!({"World":node("Node2D","")})
}
pub fn id(n: &str) -> bool {
    n.len() <= 24
        && n.starts_with(|c: char| c.is_ascii_alphabetic())
        && n.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}
pub fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
pub fn order(nodes: &Value) -> Result<Vec<String>, String> {
    let map = nodes.as_object().ok_or("Arbre invalide")?;
    if map.is_empty() || map.len() > 64 {
        return Err("Une scène doit contenir de 1 à 64 nœuds".into());
    }
    let mut list = Vec::new();
    fn visit(parent: &str, map: &serde_json::Map<String, Value>, list: &mut Vec<String>) {
        for (n, v) in map {
            if text(v, "parent") == parent {
                list.push(n.clone());
                visit(n, map, list)
            }
        }
    }
    if map.keys().any(|n| !id(n)) {
        return Err("Nom de nœud invalide".into());
    }
    visit("", map, &mut list);
    if list.len() != map.len() || map.values().filter(|v| text(v, "parent") == "").count() != 1 {
        return Err("Parent absent, cycle ou plusieurs racines".into());
    }
    Ok(list)
}
pub fn validate(p: &Value) -> Result<(), String> {
    let scenes = p["scene"].as_object().ok_or("Scènes absentes")?;
    if !scenes.contains_key(text(p, "start")) {
        return Err("Scène initiale inconnue".into());
    }
    for (name, nodes) in scenes {
        if !valid(name) || GROUPS.iter().any(|(k, _, _)| !p[*k][name].is_null()) {
            return Err(format!("Nom de scène invalide : {name}"));
        }
        for n in order(nodes)? {
            let v = &nodes[&n];
            if !TYPES.contains(&text(v, "type"))
                || !v["visible"].is_boolean()
                || !v["parent"].is_string()
                || !v["asset"].is_string()
                || !v["script"].is_string()
            {
                return Err(format!("{name}/{n} : nœud incorrect"));
            }
            crate::groups::check(v).map_err(|e| format!("{name}/{n} : {e}"))?;
            check_transform(v).map_err(|e| format!("{name}/{n} : {e}"))?;
            for (field, min, max) in fields(nodes) {
                if !v[field].as_i64().is_some_and(|x| (min..=max).contains(&x)) {
                    return Err(format!("{name}/{n} : vérifier {field}"));
                }
            }
        }
    }
    Ok(())
}
pub const FIELDS: [(&str, i64, i64); 5] = [
    ("x", -240, 360),
    ("y", -160, 240),
    ("speed", 1, 16),
    ("radius", 1, 120),
    ("frames", 1, 3600),
];
pub fn fields(nodes: &Value) -> [(&'static str, i64, i64); 5] {
    let mut ranges = FIELDS;
    let (w, h) = crate::layers::dimensions(nodes);
    ranges[0].2 = ranges[0].2.max(w as i64 * 16 - 120);
    ranges[1].2 = ranges[1].2.max(h as i64 * 16 - 80);
    ranges
}
/// Nombre de variables GBS copiées par F7 à chaque image, toutes scènes confondues.
pub const WATCHED: usize = 128;
/// Variables GBS suivies par F7 dans une scène : (nœud, variable), dans l’ordre
/// de la table du diagnostic. Partagé par le générateur et la lecture dans l’EDI.
pub fn watched(p: &Value, flat: &crate::instances::Flat, names: &[String]) -> Vec<(String, String)> {
    let mut out = vec![];
    for n in names {
        let script = text(&flat.nodes[n], "script");
        if script.is_empty() {
            continue;
        }
        let src = flat
            .scripts
            .get(n)
            .map(String::as_str)
            .or_else(|| p["script"][script].as_str())
            .unwrap_or("");
        for v in crate::script::variable_names(src) {
            out.push((n.clone(), v));
        }
    }
    out.truncate(WATCHED);
    out
}
pub fn code(p: &Value) -> Result<String, String> {
    generate(p, false)
}
const DATA: &str = "\n@ATELIER_DATA@\n";
/// Fonctions C++ des chaînes et des tableaux de taille variable.
const DATA_HELPERS: [&str; 16] = [
    "atelier_none(",
    "atelier_spawn(",
    "atelier_depth ",
    "atelier_vec",
    "atelier_ref<",
    "atelier_text",
    "atelier_at(",
    "atelier_size(",
    "atelier_has(",
    "atelier_find(",
    "atelier_append(",
    "atelier_push_front(",
    "atelier_pop_",
    "atelier_remove_at(",
    "atelier_insert(",
    "atelier_erase(",
];
/// Remet les variables d’un script à leur valeur de départ, pour un exemplaire réutilisé.
fn reset(decl: &str) -> String {
    let mut out = String::new();
    for line in decl.lines() {
        let line = line.strip_prefix("[[maybe_unused]] ").unwrap_or(line);
        if line.starts_with("auto fn_") {
            break;
        }
        if let Some(rest) = line.strip_prefix("bn::vector<") {
            if let Some((_, rest)) = rest.split_once("> ") {
                if let Some((name, tail)) = rest.split_once(';') {
                    out += &format!("{name}.clear();{tail}\n");
                }
            }
            continue;
        }
        let Some((ty, rest)) = line.split_once(' ') else {
            continue;
        };
        let Some((name, _)) = rest.split_once('=') else {
            continue;
        };
        if matches!(ty, "auto" | "bn::fixed" | "bool" | "atelier_text" | "Node*")
            && !name.contains('[')
            && !name.starts_with("at_")
            && !name.contains(',')
        {
            out += rest;
            out += "\n";
        }
    }
    out
}
pub fn generate(p: &Value, debug: bool) -> Result<String, String> {
    let cpp = generate_parts(p, debug)?;
    let (head, body) = cpp.split_once(DATA).unwrap();
    let data = if DATA_HELPERS.iter().any(|h| body.contains(h)) {
        include_str!("data.hpp")
    } else {
        ""
    };
    Ok(format!("{head}{data}{body}"))
}
#[cfg(test)]
mod tests;

mod generate;
use self::generate::generate_parts;
