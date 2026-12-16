//! Signaux intégrés, récepteurs et règles partagées, sans interface.
use crate::scene::{order, text};
use serde_json::Value;

/// Signaux intégrés d’un type, avec la classe qui les déclare.
pub(crate) fn builtin(v: &Value) -> Vec<(&'static str, &'static str)> {
    let kind = text(v, "type");
    let mut out = vec![];
    match kind {
        "Timer" => out.push(("timeout", "Timer")),
        "Area2D" => out.push(("body_entered", "Area2D")),
        "Pickup2D" => out.push(("collected", "Pickup2D")),
        "DialogBox" => out.push(("finished", "DialogBox")),
        "ChoiceMenu" => out.push(("finished", "ChoiceMenu")),
        _ => {}
    }
    if crate::gameplay::player(v) {
        out.push(("picked", "CharacterBody2D"));
        out.push(("hurt", "CharacterBody2D"));
    }
    out
}

/// Scripts qui reçoivent `signal` de `n`, avec la ligne de la fonction.
pub(crate) fn receivers(p: &Value, nodes: &Value, n: &str, signal: &str) -> Vec<(String, String, usize)> {
    let prefix = format!("func _on_{n}_{signal}(");
    let mut out = vec![];
    for target in order(nodes).unwrap_or_default() {
        let file = text(&nodes[&target], "script");
        let Some(code) = p["script"][file].as_str() else {
            continue;
        };
        if let Some(line) = code.lines().position(|l| l.trim().starts_with(&prefix)) {
            out.push((target, file.to_owned(), line));
        }
    }
    out
}

/// Un script partagé par plusieurs nœuds ne reçoit pas de fonction automatique :
/// elle s’appliquerait à tous.
pub(crate) fn shared(p: &Value, file: &str) -> bool {
    p["scene"]
        .as_object()
        .unwrap()
        .values()
        .flat_map(|s| s.as_object().unwrap().values())
        .filter(|v| v["script"] == file)
        .count()
        > 1
}

pub(crate) fn plural(count: usize) -> String {
    format!("{count} nœud{}", if count > 1 { "s" } else { "" })
}
