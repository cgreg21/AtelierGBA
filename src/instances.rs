use crate::{
    project, refs,
    scene::{self, order, text},
};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

pub struct Flat {
    pub nodes: Value,
    pub scripts: HashMap<String, String>,
    pub owners: HashMap<String, String>,
    /// Racines des exemplaires créés pour `preload`, cachés et libres au départ.
    pub pools: Vec<String>,
    /// Enfants directs d’une instance de la scène : id → (instance, nom dans la source).
    pub sources: HashMap<String, (String, String)>,
}

impl Flat {
    /// Script du nœud `name`, avec les noms adaptés à la scène si le nœud vient d’une instance.
    pub fn source<'a>(&'a self, p: &'a Value, name: &str) -> Option<&'a str> {
        self.scripts
            .get(name)
            .map(String::as_str)
            .or_else(|| p["script"][text(&self.nodes[name], "script")].as_str())
    }
}

/// Champs numériques surchargeables, partagés par le compilateur et l’inspecteur.
pub fn inner_numbers(node: &Value) -> Vec<(&'static str, &'static str, i64, i64, i64)> {
    let kind = text(node, "type");
    let mut fields = vec![("x", "X", -4096, 4096, 0), ("y", "Y", -4096, 4096, 0)];
    if scene::transformable(kind) {
        fields.extend([
            ("rotation", "Rotation °", -360, 360, 0),
            ("scale_x", "Échelle X %", 10, 790, 100),
            ("scale_y", "Échelle Y %", 10, 790, 100),
        ]);
    }
    if crate::gameplay::player(node) || matches!(kind, "Enemy2D" | "ActionEnemy2D" | "Path2D" | "Particles2D") {
        fields.push(("speed", "Vitesse", 1, 16, 2));
    }
    if crate::gameplay::player(node)
        || matches!(
            kind,
            "Enemy2D" | "ActionEnemy2D" | "Area2D" | "StaticBody2D" | "Portal2D" | "Pickup2D" | "Sprite2D"
        )
    {
        fields.push(("radius", "Rayon", 1, 120, 8));
    }
    if kind == "Timer"
        || (node["animation"].is_null() && (crate::gameplay::player(node) || kind == "AnimatedSprite2D"))
    {
        fields.push(("frames", "Durée (images)", 1, 3600, 60));
    }
    if kind == "Platformer2D" {
        fields.push(("jump", "Saut", 2, 8, 5));
    }
    fields.extend(crate::gameplay::settings(kind));
    fields
}
pub fn inner_flags(node: &Value) -> Vec<(&'static str, &'static str)> {
    let kind = text(node, "type");
    let mut fields = vec![("visible", "Visible")];
    if scene::transformable(kind) {
        fields.extend([("flip_h", "Miroir H"), ("flip_v", "Miroir V")]);
    }
    fields.extend(match kind {
        "Label" => vec![("counter", "Compteur")],
        "Enemy2D" => vec![("along_y", "Patrouille verticale")],
        "Camera2D" => vec![("vertical", "Suivi vertical")],
        "Portal2D" => vec![("fade", "Fondu")],
        _ => vec![],
    });
    fields
}
pub fn inner_texts(node: &Value) -> Vec<(&'static str, &'static str)> {
    let mut fields = vec![];
    match text(node, "type") {
        "Label" | "DialogBox" | "ChoiceMenu" => fields.push(("text", "Texte")),
        "Path2D" => fields.push(("path", "Points x,y")),
        "Portal2D" => fields.extend([("destination", "Scène de destination"), ("marker", "Point d’arrivée")]),
        "ActionEnemy2D" => fields.push(("behavior", "Comportement : patrouille ou poursuite")),
        _ => {}
    }
    if node["animation"].is_null() && (crate::gameplay::player(node) || node["type"] == "AnimatedSprite2D") {
        fields.push(("sequence", "Suite de sprites"));
    }
    fields
}

fn apply_values(p: &Value, node: &mut Value, values: &Value, context: &str) -> Result<(), String> {
    if values.is_null() {
        return Ok(());
    }
    let values = values
        .as_object()
        .ok_or_else(|| format!("{context} · surcharges : objet attendu"))?;
    let mut next = node.clone();
    for (key, value) in values {
        if key == "exports" {
            let exports = value
                .as_object()
                .ok_or_else(|| format!("{context} · exports : objet attendu"))?;
            for (name, value) in exports {
                next["exports"][name] = value.clone();
            }
        } else {
            next[key] = value.clone();
        }
    }
    for (key, value) in values {
        let valid = if let Some((_, _, lo, hi, _)) = inner_numbers(&next).iter().find(|f| f.0 == key) {
            value.as_i64().is_some_and(|v| (*lo..=*hi).contains(&v))
        } else if inner_flags(&next).iter().any(|f| f.0 == key) {
            value.is_boolean()
        } else if key == "script" {
            value
                .as_str()
                .is_some_and(|s| s.is_empty() || p["script"][s].is_string())
        } else if key == "asset" {
            scene::asset(text(&next, "type"))
                .is_some_and(|group| value.as_str().is_some_and(|s| s.is_empty() || !p[group][s].is_null()))
        } else if key == "exports" {
            let src = p["script"][text(&next, "script")].as_str().unwrap_or("");
            value.as_object().unwrap().iter().all(|(name, val)| {
                crate::script::exports(src).any(|(n, default)| {
                    n == name
                        && if default.is_boolean() {
                            val.is_boolean()
                        } else {
                            val.as_i64().is_some_and(|n| (-32000..=32000).contains(&n))
                        }
                })
            })
        } else if key == "groups" {
            crate::groups::check(&next).is_ok()
        } else if inner_texts(&next).iter().any(|f| f.0 == key) {
            value.as_str().is_some_and(|s| {
                s.len() <= 512
                    && !s.contains('\n')
                    && (key != "behavior" || matches!(s, "patrouille" | "poursuite"))
            })
        } else {
            false
        };
        if !valid {
            return Err(format!("{context} · {key} : valeur surchargée incorrecte"));
        }
    }
    *node = next;
    Ok(())
}

fn apply_root(p: &Value, node: &mut Value, local: &Value, parent: &str, context: &str) -> Result<(), String> {
    apply_values(p, node, &local["overrides"], context)?;
    if let Some(values) = local["exports"].as_object() {
        for (key, value) in values {
            node["exports"][key] = value.clone();
        }
    }
    node["parent"] = parent.into();
    for key in [
        "x",
        "y",
        "rotation",
        "scale_x",
        "scale_y",
        "flip_h",
        "flip_v",
        "editor_locked",
        "groups",
    ] {
        if !local[key].is_null() {
            node[key] = local[key].clone();
        }
    }
    node["visible"] = (local["visible"] == true && node["visible"] == true).into();
    Ok(())
}

struct Resolved {
    nodes: Value,
    scripts: HashMap<String, String>,
}
/// Résout uniquement les racines héritées ; les instances ordinaires restent liées.
fn resolve(p: &Value, name: &str, compile: bool, stack: &mut Vec<String>) -> Result<Resolved, String> {
    if stack.iter().any(|s| s == name) {
        return Err(format!("Cycle de scènes héritées · {} → {name}", stack.join(" → ")));
    }
    if stack.len() >= 64 {
        return Err("Plus de 64 niveaux d’héritage".into());
    }
    let nodes = &p["scene"][name];
    let names = order(nodes).map_err(|e| format!("{name} · {e}"))?;
    let root = &names[0];
    let Some(source) = nodes[root]["instance"].as_str() else {
        return Ok(Resolved {
            nodes: nodes.clone(),
            scripts: HashMap::new(),
        });
    };
    stack.push(name.to_owned());
    let base = resolve(p, source, compile, stack)?;
    stack.pop();
    let inherited = order(&base.nodes)?;
    let base_root = &inherited[0];
    let ids: HashMap<String, String> = inherited
        .iter()
        .map(|n| (n.clone(), if n == base_root { root.clone() } else { n.clone() }))
        .collect();
    let mut result = Resolved {
        nodes: serde_json::json!({}),
        scripts: HashMap::new(),
    };
    for n in &inherited {
        if n != base_root && (n == root || !nodes[n].is_null()) {
            return Err(format!("{name} · {n} existe déjà dans la scène de base {source}"));
        }
        let mut v = base.nodes[n].clone();
        let id = &ids[n];
        if n == base_root {
            apply_root(p, &mut v, &nodes[root], "", name)?;
        } else {
            apply_values(p, &mut v, &nodes[root]["inner"][n], &format!("{name}/{n}"))?;
            v["parent"] = ids.get(text(&v, "parent")).cloned().unwrap_or_default().into();
        }
        if compile && !text(&v, "script").is_empty() && !v["instance"].is_string() {
            let src = if v["script"] == base.nodes[n]["script"] {
                base.scripts.get(n).map(String::as_str)
            } else {
                None
            }
            .or_else(|| p["script"][text(&v, "script")].as_str())
            .ok_or("Script hérité absent")?;
            let mapped = refs::scoped(p, &base.nodes, n, src, &ids)?;
            result.scripts.insert(id.clone(), mapped);
        }
        result.nodes[id] = v;
    }
    for n in &names[1..] {
        result.nodes[n] = nodes[n].clone();
    }
    order(&result.nodes)?;
    Ok(result)
}
/// Valeurs de la scène de base, avant les surcharges de l’instance éditée.
pub fn inherited_nodes(p: &Value, source: &str) -> Result<Value, String> {
    Ok(resolve(p, source, false, &mut vec![])?.nodes)
}
pub fn override_values(p: &Value, base: &Value, values: &Value) -> Result<Value, String> {
    let mut node = base.clone();
    apply_values(p, &mut node, values, "Enfant d’instance")?;
    Ok(node)
}
/// Une modification d’inspecteur ne touche au projet qu’après validation.
pub fn with_inner(
    p: &Value,
    host: &str,
    inst: &str,
    child: &str,
    key: &str,
    value: Option<Value>,
) -> Result<Value, String> {
    let source = p["scene"][host][inst]["instance"].as_str().ok_or("Instance absente")?;
    let base = inherited_nodes(p, source)?;
    if base[child].is_null() {
        return Err(format!("{child} absent de la scène {source}"));
    }
    let mut next = p.clone();
    let node = &mut next["scene"][host][inst];
    match value {
        Some(v) => node["inner"][child][key] = v,
        None => {
            if let Some(fields) = node["inner"][child].as_object_mut() {
                fields.shift_remove(key);
            }
        }
    }
    if node["inner"][child].as_object().is_some_and(|m| m.is_empty()) {
        node["inner"].as_object_mut().unwrap().shift_remove(child);
    }
    if node["inner"].as_object().is_some_and(|m| m.is_empty()) {
        node.as_object_mut().unwrap().shift_remove("inner");
    }
    expand(&next, host, false)?;
    Ok(next["scene"][host].take())
}

struct Builder<'a> {
    p: &'a Value,
    flat: Flat,
    taken: HashSet<String>,
    stack: Vec<String>,
    compile: bool,
}

#[cfg(test)]
mod tests;

mod expand;
mod local;

use self::expand::proxy;
pub(crate) use self::expand::{check, expand, insert};
pub(crate) use self::local::{extract, inherit, make_local};
