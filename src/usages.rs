//! Usages des ressources et dossiers virtuels du panneau Projet.
//!
//! Les dossiers sont rangés dans la clé facultative `dossiers` du projet :
//! `{"sprite": {"robot": "Personnages/Héros"}}`. Ils ne changent rien au
//! jeu produit. Une ancienne version de l’EDI ignore la clé et la conserve.
use crate::problems::Place;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub const KEY: &str = "dossiers";

/// Une ligne de la liste des usages : où aller, et ce qu’on y trouve.
#[derive(Clone, Debug, PartialEq)]
pub struct Usage {
    pub place: Place,
    pub text: String,
}

fn node_usage(scene: &str, node: &str, what: String) -> Usage {
    Usage {
        place: Place::Node {
            scene: scene.into(),
            node: node.into(),
        },
        text: format!("{scene}/{node} · {what}"),
    }
}

/// Premier argument entre guillemets de `word(` sur une ligne de script.
fn first_quoted<'a>(line: &'a str, word: &str) -> Vec<&'a str> {
    line.match_indices(word)
        .filter_map(|(at, _)| {
            let rest = line[at + word.len()..].trim_start().strip_prefix('"')?;
            rest.split('"').next()
        })
        .collect()
}

/// Tous les endroits du projet qui utilisent la ressource `name` de type
/// `kind` : "scene", "script", "sprite", "son" ou "musique".
pub fn of(p: &Value, kind: &str, name: &str) -> Vec<Usage> {
    let mut found = vec![];
    if kind == "sprite" {
        for (id, set) in p["tilesets"].as_object().into_iter().flatten() {
            if set["tiles"]
                .as_array()
                .is_some_and(|tiles| tiles.iter().any(|t| t == name))
            {
                found.push(Usage {
                    place: Place::Resource {
                        kind: "sprite",
                        name: name.into(),
                    },
                    text: format!("Tileset · {id}"),
                });
            }
        }
    }
    if kind == "scene" && p["start"] == name {
        found.push(Usage {
            place: Place::Scene(name.into()),
            text: "Scène initiale du projet".into(),
        });
    }
    for (scene, nodes) in p["scene"].as_object().into_iter().flatten() {
        for (n, v) in nodes.as_object().into_iter().flatten() {
            let field = |key: &str| v[key].as_str().unwrap_or("");
            let node_kind = field("type");
            match kind {
                "scene" => {
                    if field("destination") == name {
                        found.push(node_usage(scene, n, "destination du portail".into()));
                    }
                    if field("instance") == name {
                        found.push(node_usage(scene, n, "instance de la scène".into()));
                    }
                }
                "script" => {
                    if field("script") == name {
                        found.push(node_usage(scene, n, format!("script de {node_kind}")));
                    }
                }
                _ => {
                    if crate::scene::asset(node_kind) == Some(kind) && field("asset") == name {
                        found.push(node_usage(scene, n, format!("ressource de {node_kind}")));
                    }
                    if kind != "sprite" {
                        continue;
                    }
                    if node_kind == "TileMap" {
                        let count = crate::layers::tiles(v).filter(|(_, a, _)| *a == name).count();
                        if count > 0 {
                            let s = if count > 1 { "s" } else { "" };
                            found.push(node_usage(scene, n, format!("{count} tuile{s}")));
                        }
                        continue;
                    }
                    if field("sequence").split_whitespace().any(|a| a == name) {
                        found.push(node_usage(scene, n, "suite d’images".into()));
                    }
                    for (clip, c) in v["animation"]["clips"].as_object().into_iter().flatten() {
                        let frames = c["frames"].as_array().into_iter().flatten();
                        let count = frames.filter(|f| f[0] == name).count();
                        if count > 0 {
                            let s = if count > 1 { "s" } else { "" };
                            found.push(node_usage(scene, n, format!("animation {clip} · {count} image{s}")));
                        }
                    }
                }
            }
        }
    }
    if kind == "scene" {
        for (script, src) in p["script"].as_object().into_iter().flatten() {
            for (i, line) in src.as_str().unwrap_or("").lines().enumerate() {
                if line.trim_start().starts_with('#') {
                    continue;
                }
                for word in ["change_scene(", "fade_to_scene("] {
                    if first_quoted(line, word).contains(&name) {
                        found.push(Usage {
                            place: Place::Script {
                                name: script.clone(),
                                line: Some(i),
                            },
                            text: format!("{script}.gbs:{} · {}", i + 1, line.trim()),
                        });
                    }
                }
            }
        }
    }
    found
}

/// Ressources sans aucun usage, par type.
pub fn unused(p: &Value) -> BTreeSet<(String, String)> {
    let mut out = BTreeSet::new();
    for kind in ["scene", "script", "sprite", "son", "musique"] {
        for name in p[kind].as_object().into_iter().flat_map(|m| m.keys()) {
            if of(p, kind, name).is_empty() {
                out.insert((kind.to_owned(), name.clone()));
            }
        }
    }
    out
}

/// Chemin de dossier propre : segments séparés par « / », sans vide,
/// 32 caractères et 4 niveaux au plus. La chaîne vide est la racine.
pub fn normalize(path: &str) -> Result<String, String> {
    let parts: Vec<&str> = path.split('/').map(str::trim).filter(|s| !s.is_empty()).collect();
    if parts.len() > 4 {
        return Err("4 niveaux de dossiers au plus".into());
    }
    if let Some(bad) = parts
        .iter()
        .find(|s| s.chars().count() > 32 || s.chars().any(char::is_control))
    {
        return Err(format!("Nom de dossier trop long ou invalide : {bad}"));
    }
    Ok(parts.join("/"))
}

pub fn folder<'a>(p: &'a Value, kind: &str, name: &str) -> &'a str {
    p[KEY][kind][name].as_str().unwrap_or("")
}

/// Range une ressource ; un chemin vide la remet à la racine.
pub fn set_folder(p: &mut Value, kind: &str, name: &str, path: &str) -> Result<(), String> {
    let path = normalize(path)?;
    if !p[KEY].is_object() {
        p[KEY] = json!({});
    }
    if path.is_empty() {
        if let Some(m) = p[KEY][kind].as_object_mut() {
            m.shift_remove(name);
        }
    } else {
        if !p[KEY][kind].is_object() {
            p[KEY][kind] = json!({});
        }
        p[KEY][kind][name] = Value::from(path);
    }
    tidy(p);
    Ok(())
}

/// Renomme un dossier et ses sous-dossiers. `to` vide les vide dans le
/// dossier parent de `from`.
pub fn rename_folder(p: &mut Value, kind: &str, from: &str, to: &str) -> Result<usize, String> {
    let to = if to.trim().is_empty() {
        from.rsplit_once('/').map_or("", |(parent, _)| parent).to_owned()
    } else {
        normalize(to)?
    };
    let moved: Vec<(String, String)> = p[KEY][kind]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(n, f)| {
            let f = f.as_str()?;
            let rest = if f == from {
                ""
            } else {
                f.strip_prefix(from)?.strip_prefix('/')?
            };
            let target = [to.as_str(), rest]
                .iter()
                .filter(|s| !s.is_empty())
                .copied()
                .collect::<Vec<_>>()
                .join("/");
            Some((n.clone(), target))
        })
        .collect();
    for (n, target) in &moved {
        set_folder(p, kind, n, target)?;
    }
    Ok(moved.len())
}

/// Retire les entrées de ressources disparues et les groupes vides.
pub fn tidy(p: &mut Value) {
    let Some(map) = p[KEY].as_object().cloned() else { return };
    let mut clean = serde_json::Map::new();
    for (kind, names) in map {
        let kept: serde_json::Map<String, Value> = names
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(n, f)| !p[&kind][n.as_str()].is_null() && f.as_str().is_some_and(|f| !f.is_empty()))
            .map(|(n, f)| (n.clone(), f.clone()))
            .collect();
        if !kept.is_empty() {
            clean.insert(kind, Value::Object(kept));
        }
    }
    if clean.is_empty() {
        if let Some(o) = p.as_object_mut() {
            o.shift_remove(KEY);
        }
    } else {
        p[KEY] = Value::Object(clean);
    }
}

/// Tous les dossiers d’un type, ancêtres compris, dans l’ordre d’affichage.
pub fn folders(p: &Value, kind: &str) -> Vec<String> {
    let mut all = BTreeSet::new();
    for f in p[KEY][kind]
        .as_object()
        .into_iter()
        .flat_map(|m| m.values())
        .filter_map(Value::as_str)
    {
        let parts: Vec<&str> = f.split('/').collect();
        for depth in 1..=parts.len() {
            all.insert(parts[..depth].iter().map(|s| s.to_string()).collect::<Vec<_>>());
        }
    }
    all.into_iter().map(|parts| parts.join("/")).collect()
}

/// La recherche porte sur le nom et sur le dossier, sans casse.
pub fn matches(query: &str, name: &str, folder: &str) -> bool {
    let q = query.trim().to_lowercase();
    q.is_empty()
        || q.split_whitespace()
            .all(|w| name.to_lowercase().contains(w) || folder.to_lowercase().contains(w))
}

/// Ressources d’un type rangées par dossier ("" pour la racine), filtrées.
pub fn grouped(p: &Value, kind: &str, query: &str) -> BTreeMap<String, Vec<String>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for name in p[kind].as_object().into_iter().flat_map(|m| m.keys()) {
        let f = folder(p, kind, name);
        if matches(query, name, f) {
            out.entry(f.to_owned()).or_default().push(name.clone());
        }
    }
    out
}

/// Résultat d’un renommage ou d’une suppression, avant application.
#[derive(Debug)]
pub struct Plan {
    pub project: Value,
    /// Une ligne par référence modifiée, pour l’aperçu.
    pub lines: Vec<String>,
    /// Scènes et scripts modifiés : leurs onglets doivent être rouverts.
    pub touched: BTreeSet<String>,
}

/// Réécrit `"old"` en `"new"` comme premier argument de change_scene et
/// fade_to_scene, hors commentaires.
fn rewrite_scene_calls(line: &str, old: &str, new: &str) -> String {
    if line.trim_start().starts_with('#') {
        return line.to_owned();
    }
    let mut out = String::new();
    let mut rest = line;
    let quoted = format!("\"{old}\"");
    loop {
        let next = ["change_scene(", "fade_to_scene("]
            .iter()
            .filter_map(|w| rest.find(w).map(|at| (at, w.len())))
            .min();
        let Some((at, len)) = next else { break };
        let (head, tail) = rest.split_at(at + len);
        out += head;
        let spaces = tail.len() - tail.trim_start().len();
        if tail[spaces..].starts_with(&quoted) {
            out += &tail[..spaces];
            out += &format!("\"{new}\"");
            rest = &tail[spaces + quoted.len()..];
        } else {
            rest = tail;
        }
    }
    out + rest
}

#[cfg(test)]
mod tests;

mod operations;
mod rewrite;
pub(crate) use self::operations::{remove, rename, replacements};
use self::rewrite::{repoint, still_valid, taken};
