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
        place: Place::Node { scene: scene.into(), node: node.into() },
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
    if kind == "scene" && p["start"] == name {
        found.push(Usage { place: Place::Scene(name.into()), text: "Scène initiale du projet".into() });
    }
    for (scene, nodes) in p["scene"].as_object().into_iter().flatten() {
        for (n, v) in nodes.as_object().into_iter().flatten() {
            let field = |key: &str| v[key].as_str().unwrap_or("");
            let node_kind = field("type");
            match kind {
                "scene" => {
                    if field("destination")==name {found.push(node_usage(scene,n,"destination du portail".into()));}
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
                            place: Place::Script { name: script.clone(), line: Some(i) },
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
    if let Some(bad) = parts.iter().find(|s| s.chars().count() > 32 || s.chars().any(char::is_control)) {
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
            let rest = if f == from { "" } else { f.strip_prefix(from)?.strip_prefix('/')? };
            let target = [to.as_str(), rest].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join("/");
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
    for f in p[KEY][kind].as_object().into_iter().flat_map(|m| m.values()).filter_map(Value::as_str) {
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
        || q.split_whitespace().all(|w| name.to_lowercase().contains(w) || folder.to_lowercase().contains(w))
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

/// Fait pointer toutes les références de `old` vers `new`, sans toucher à
/// la ressource elle-même.
fn repoint(p: &mut Value, kind: &str, old: &str, new: &str) -> (Vec<String>, BTreeSet<String>) {
    let mut lines = vec![];
    let mut touched = BTreeSet::new();
    if kind == "scene" && p["start"] == old {
        p["start"] = Value::from(new);
        lines.push(format!("Scène initiale : {old} → {new}"));
    }
    let scenes: Vec<String> = p["scene"].as_object().into_iter().flat_map(|m| m.keys().cloned()).collect();
    for scene in scenes {
        let names: Vec<String> = p["scene"][&scene].as_object().into_iter().flat_map(|m| m.keys().cloned()).collect();
        for n in names {
            let v = &mut p["scene"][&scene][&n];
            let node_kind = v["type"].as_str().unwrap_or("").to_owned();
            let mut what = vec![];
            // get_mut : ne jamais ajouter de clé absente au nœud.
            let mut swap = |v: &mut Value, key: &str, label: &str| {
                if let Some(x) = v.get_mut(key).filter(|x| **x == old) {
                    *x = Value::from(new);
                    what.push(label.to_owned());
                }
            };
            match kind {
                "scene" => {swap(v, "instance", "instance");swap(v,"destination","portail");},
                "script" => swap(v, "script", "script"),
                _ => {
                    if crate::scene::asset(&node_kind) == Some(kind) {
                        swap(v, "asset", "ressource");
                    }
                    if kind == "sprite" {
                        if let Some(tiles) = v.get_mut("tiles").and_then(Value::as_array_mut) {
                            let mut count = 0;
                            for t in tiles.iter_mut() {
                                let Some(s) = t.as_str() else { continue };
                                let prefix = &s[..s.len() - s.trim_start_matches(['!', '^']).len()];
                                if &s[prefix.len()..] == old {
                                    *t = Value::from(format!("{prefix}{new}"));
                                    count += 1;
                                }
                            }
                            if count > 0 {
                                what.push(format!("{count} tuile(s)"));
                            }
                        }
                        if let Some(seq) = v["sequence"].as_str() {
                            if seq.split_whitespace().any(|a| a == old) {
                                let next = seq
                                    .split_whitespace()
                                    .map(|a| if a == old { new } else { a })
                                    .collect::<Vec<_>>()
                                    .join(" ");
                                v["sequence"] = Value::from(next);
                                what.push("suite d’images".into());
                            }
                        }
                        let clips = v
                            .get_mut("animation")
                            .and_then(|a| a.get_mut("clips"))
                            .and_then(Value::as_object_mut);
                        if let Some(clips) = clips {
                            for (clip, c) in clips.iter_mut() {
                                let mut count = 0;
                                let frames = c.get_mut("frames").and_then(Value::as_array_mut);
                                for f in frames.into_iter().flatten() {
                                    if let Some(first) = f.get_mut(0).filter(|x| **x == old) {
                                        *first = Value::from(new);
                                        count += 1;
                                    }
                                }
                                if count > 0 {
                                    what.push(format!("animation {clip}"));
                                }
                            }
                        }
                    }
                }
            }
            if !what.is_empty() {
                lines.push(format!("{scene}/{n} · {} : {old} → {new}", what.join(", ")));
                touched.insert(scene.clone());
            }
        }
    }
    if kind == "scene" {
        let scripts: Vec<String> = p["script"].as_object().into_iter().flat_map(|m| m.keys().cloned()).collect();
        for script in scripts {
            let src = p["script"][&script].as_str().unwrap_or("").to_owned();
            let mut changed = false;
            let mut out = vec![];
            for (i, line) in src.split('\n').enumerate() {
                let next = rewrite_scene_calls(line, old, new);
                if next != line {
                    lines.push(format!("{script}.gbs:{} · {} → {}", i + 1, line.trim(), next.trim()));
                    changed = true;
                }
                out.push(next);
            }
            if changed {
                p["script"][&script] = Value::from(out.join("\n"));
                touched.insert(script);
            }
        }
    }
    (lines, touched)
}

fn taken(p: &Value, name: &str) -> bool {
    !p["scene"][name].is_null() || crate::project::GROUPS.iter().any(|(g, _, _)| !p[*g][name].is_null())
}

/// Refuse un changement qui casse un projet jusque-là valide.
fn still_valid(before: &Value, after: &Value) -> Result<(), String> {
    if crate::project::code(before).is_ok() {
        crate::project::code(after).map_err(|e| format!("Le projet ne serait plus valide · {e}"))?;
    }
    Ok(())
}

/// Renomme une ressource et toutes ses références, dossier compris.
pub fn rename(p: &Value, kind: &str, old: &str, new: &str) -> Result<Plan, String> {
    if p[kind][old].is_null() {
        return Err(format!("{old} introuvable"));
    }
    if !crate::project::valid(new) {
        return Err("Nom invalide · 24 caractères au plus : minuscules, chiffres, _, en commençant par une lettre".into());
    }
    if new == old {
        return Err("Même nom".into());
    }
    if taken(p, new) {
        return Err(format!("{new} est déjà utilisé"));
    }
    let mut q = p.clone();
    let (lines, mut touched) = repoint(&mut q, kind, old, new);
    let map = q[kind].as_object_mut().unwrap();
    let renamed: serde_json::Map<String, Value> = std::mem::take(map)
        .into_iter()
        .map(|(n, v)| (if n == old { new.to_owned() } else { n }, v))
        .collect();
    *map = renamed;
    if kind=="scene"{
        for v in q[kind][new].as_object_mut().unwrap().values_mut(){
            if v["parent"]=="" && v["save_scene"].is_null(){v["save_scene"]=old.into();}
        }
    }
    let path = folder(&q, kind, old).to_owned();
    if !path.is_empty() {
        set_folder(&mut q, kind, old, "")?;
        set_folder(&mut q, kind, new, &path)?;
    }
    if kind == "scene" || kind == "script" {
        touched.remove(old);
    }
    still_valid(p, &q)?;
    Ok(Plan { project: q, lines, touched })
}

/// Ressources de même type qui peuvent remplacer `name` : même taille pour
/// un sprite.
pub fn replacements(p: &Value, kind: &str, name: &str) -> Vec<String> {
    let size = |n: &str| crate::sprites::image(&p["sprite"][n]).map(|i| (i.w, i.h));
    p[kind]
        .as_object()
        .into_iter()
        .flat_map(|m| m.keys())
        .filter(|n| n.as_str() != name && (kind != "sprite" || size(n) == size(name)))
        .cloned()
        .collect()
}

/// Supprime une ressource. Si elle sert encore, ses usages passent d’abord
/// à `by`, obligatoire dans ce cas.
pub fn remove(p: &Value, kind: &str, name: &str, by: Option<&str>) -> Result<Plan, String> {
    if p[kind][name].is_null() {
        return Err(format!("{name} introuvable"));
    }
    let used = of(p, kind, name).len();
    let mut q = p.clone();
    let (lines, touched) = match by {
        _ if used == 0 => (vec![], BTreeSet::new()),
        None => return Err(format!("{name} sert {used} fois · choisir un remplacement")),
        Some(by) if by == name || p[kind][by].is_null() => {
            return Err(format!("Remplacement invalide : {by}"))
        }
        Some(by) => repoint(&mut q, kind, name, by),
    };
    q[kind].as_object_mut().unwrap().shift_remove(name);
    tidy(&mut q);
    if kind == "scene" && q["scene"].as_object().is_some_and(|m| m.is_empty()) {
        return Err("Un projet garde au moins une scène".into());
    }
    still_valid(p, &q)?;
    Ok(Plan { project: q, lines, touched })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sommet() -> Value {
        serde_json::from_str(include_str!("../templates/sommet.json")).unwrap()
    }

    #[test]
    fn sprite_usages() {
        let p = sommet();
        let scene = p["start"].as_str().unwrap().to_owned();
        let robot = of(&p, "sprite", "robot");
        let texts: Vec<_> = robot.iter().map(|u| u.text.as_str()).collect();
        assert!(texts.iter().any(|t| t.starts_with(&format!("{scene}/Hero · ressource"))), "{texts:?}");
        assert!(texts.iter().any(|t| t.contains("animation repos")), "{texts:?}");
        assert_eq!(robot[0].place, Place::Node { scene: scene.clone(), node: "Hero".into() });
        let sol = of(&p, "sprite", "sol");
        assert!(sol.iter().any(|u| u.text.contains("Terrain") && u.text.contains("tuiles")), "{sol:?}");
        assert!(of(&p, "son", "laser").iter().any(|u| u.text.contains("AudioPlayer")));
        assert!(of(&p, "sprite", "inconnu").is_empty());
    }

    #[test]
    fn scene_and_script_usages() {
        let mut p = sommet();
        let scene = p["start"].as_str().unwrap().to_owned();
        assert_eq!(of(&p, "scene", &scene)[0].text, "Scène initiale du projet");
        let script = p["scene"][&scene]["World"]["script"].as_str().unwrap_or("").to_owned();
        if !script.is_empty() {
            assert!(of(&p, "script", &script).iter().any(|u| u.text.contains("World")));
        }
        p["script"]["porte"] = Value::from(
            "func _ready():\n    # change_scene(\"cible\")\n    change_scene( \"cible\", \"Arrivee\")\n    fade_to_scene(\"cible\")\n",
        );
        let lines: Vec<_> = of(&p, "scene", "cible").into_iter().map(|u| u.place).collect();
        assert_eq!(
            lines,
            [2, 3].map(|l| Place::Script { name: "porte".into(), line: Some(l) })
        );
        assert!(unused(&p).contains(&("script".to_owned(), "porte".to_owned())));
        assert!(!unused(&p).contains(&("sprite".to_owned(), "robot".to_owned())));
    }

    #[test]
    fn folders_and_search() {
        let mut p = sommet();
        let before = crate::project::code(&p);
        assert_eq!(normalize(" Personnages / Héros /"), Ok("Personnages/Héros".to_string()));
        assert!(normalize("a/b/c/d/e").is_err());
        set_folder(&mut p, "sprite", "robot", "Personnages/Héros").unwrap();
        set_folder(&mut p, "sprite", "pas", "Personnages/Héros").unwrap();
        set_folder(&mut p, "sprite", "sol", "Décor").unwrap();
        assert_eq!(folders(&p, "sprite"), ["Décor", "Personnages", "Personnages/Héros"]);
        assert_eq!(crate::project::code(&p), before, "les dossiers ne changent pas le jeu");
        crate::project::validate(&p).unwrap();
        let g = grouped(&p, "sprite", "héros");
        assert_eq!(g.keys().collect::<Vec<_>>(), ["Personnages/Héros"]);
        assert_eq!(grouped(&p, "sprite", "rob pers")["Personnages/Héros"], ["robot"]);
        assert!(grouped(&p, "sprite", "").contains_key(""));
        // Renommer un dossier déplace son contenu et ses sous-dossiers.
        assert_eq!(rename_folder(&mut p, "sprite", "Personnages", "Acteurs").unwrap(), 2);
        assert_eq!(folder(&p, "sprite", "robot"), "Acteurs/Héros");
        // Dissoudre : le contenu remonte au parent.
        rename_folder(&mut p, "sprite", "Acteurs/Héros", "").unwrap();
        assert_eq!(folder(&p, "sprite", "pas"), "Acteurs");
        // Retour à la racine et ressource supprimée : la clé disparaît.
        set_folder(&mut p, "sprite", "robot", "").unwrap();
        set_folder(&mut p, "sprite", "pas", "/").unwrap();
        p["sprite"].as_object_mut().unwrap().shift_remove("sol");
        tidy(&mut p);
        assert!(p.get(KEY).is_none());
    }

    #[test]
    fn renaming_updates_every_reference() {
        let mut p = sommet();
        let scene = p["start"].as_str().unwrap().to_owned();
        set_folder(&mut p, "sprite", "robot", "Héros").unwrap();
        let plan = rename(&p, "sprite", "robot", "pilote").unwrap();
        let q = &plan.project;
        assert!(q["sprite"]["robot"].is_null() && !q["sprite"]["pilote"].is_null());
        assert_eq!(
            q["sprite"].as_object().unwrap().keys().position(|k| k == "pilote"),
            p["sprite"].as_object().unwrap().keys().position(|k| k == "robot"),
            "l’ordre des ressources est conservé"
        );
        assert_eq!(q["scene"][&scene]["Hero"]["asset"], "pilote");
        assert_eq!(folder(q, "sprite", "pilote"), "Héros");
        assert_eq!(of(q, "sprite", "pilote").len(), of(&p, "sprite", "robot").len());
        assert!(of(q, "sprite", "robot").is_empty());
        assert!(plan.lines.iter().any(|l| l.contains("animation marche")), "{:?}", plan.lines);
        // Toutes les scènes qui utilisent robot, et elles seules.
        let scenes: BTreeSet<String> = of(&p, "sprite", "robot")
            .into_iter()
            .filter_map(|u| match u.place {
                Place::Node { scene, .. } => Some(scene),
                _ => None,
            })
            .collect();
        assert!(scenes.contains(&scene));
        assert_eq!(plan.touched, scenes);
        // Tuiles : les préfixes ! et ^ sont gardés.
        let tiles = rename(&p, "sprite", "sol", "terre").unwrap();
        let before = &p["scene"][&scene]["Terrain"]["tiles"];
        let after = &tiles.project["scene"][&scene]["Terrain"]["tiles"];
        for (a, b) in before.as_array().unwrap().iter().zip(after.as_array().unwrap()) {
            assert_eq!(a.as_str().unwrap().replace("sol", "terre"), b.as_str().unwrap());
        }
        assert!(rename(&p, "sprite", "robot", "pas").unwrap_err().contains("déjà"));
        assert!(rename(&p, "sprite", "robot", "Pilote").is_err());
        assert!(rename(&p, "sprite", "robot", &scene).is_err());
    }

    #[test]
    fn renaming_a_scene_rewrites_scripts() {
        let mut p = sommet();
        let scene = p["start"].as_str().unwrap().to_owned();
        p["script"]["porte"] = Value::from(format!(
            "func _ready():\n    # change_scene(\"{scene}\")\n    change_scene( \"{scene}\", \"Hero\")\n    fade_to_scene(\"{scene}x\")\n"
        ));
        let plan = rename(&p, "scene", &scene, "sommet2").unwrap();
        assert_eq!(plan.project["start"], "sommet2");
        let src = plan.project["script"]["porte"].as_str().unwrap();
        assert!(src.contains(&format!("# change_scene(\"{scene}\")")), "commentaire intact");
        assert!(src.contains("change_scene( \"sommet2\", \"Hero\")"));
        assert!(src.contains(&format!("fade_to_scene(\"{scene}x\")")), "autre scène intacte");
        assert!(plan.touched.contains("porte") && !plan.touched.contains(&scene));
        assert_eq!(rewrite_scene_calls("a change_scene(\"x\") b fade_to_scene(\"x\")", "x", "y"),
            "a change_scene(\"y\") b fade_to_scene(\"y\")");
    }

    #[test]
    fn removing_asks_for_a_replacement() {
        let mut p = sommet();
        let scene = p["start"].as_str().unwrap().to_owned();
        assert!(remove(&p, "sprite", "robot", None).unwrap_err().contains("remplacement"));
        let choices = replacements(&p, "sprite", "robot");
        assert!(choices.contains(&"pas".to_owned()) && !choices.contains(&"robot".to_owned()));
        let plan = remove(&p, "sprite", "robot", Some("pas")).unwrap();
        assert!(plan.project["sprite"]["robot"].is_null());
        assert_eq!(plan.project["scene"][&scene]["Hero"]["asset"], "pas");
        assert!(remove(&p, "sprite", "robot", Some("robot")).is_err());
        // Une ressource inutilisée part sans remplacement.
        p["sprite"]["chute"] = Value::from(vec![0u8; 256]);
        set_folder(&mut p, "sprite", "chute", "Brouillons").unwrap();
        let plan = remove(&p, "sprite", "chute", None).unwrap();
        assert!(plan.lines.is_empty() && plan.project.get(KEY).is_none());
        // Une taille différente casserait l’animation : refusé.
        p["sprite"]["grand"] = crate::sprites::value(&crate::sprites::Image::blank(32, 32));
        assert!(!replacements(&p, "sprite", "robot").contains(&"grand".to_owned()));
        assert!(remove(&p, "sprite", "robot", Some("grand")).unwrap_err().contains("plus valide"));
    }
}
