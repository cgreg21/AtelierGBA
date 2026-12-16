use super::*;
/// Renomme une ressource et toutes ses références, dossier compris.
pub fn rename(p: &Value, kind: &str, old: &str, new: &str) -> Result<Plan, String> {
    if p[kind][old].is_null() {
        return Err(format!("{old} introuvable"));
    }
    if !crate::project::valid(new) {
        return Err(
            "Nom invalide · 24 caractères au plus : minuscules, chiffres, _, en commençant par une lettre".into(),
        );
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
    if kind == "scene" {
        for v in q[kind][new].as_object_mut().unwrap().values_mut() {
            if v["parent"] == "" && v["save_scene"].is_null() {
                v["save_scene"] = old.into();
            }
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
    if kind == "sprite" {
        for set in q["tilesets"].as_object().into_iter().flat_map(|m| m.values()) {
            crate::tileset::validate(&q, set)?;
        }
    }
    still_valid(p, &q)?;
    Ok(Plan {
        project: q,
        lines,
        touched,
    })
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
        Some(by) if by == name || p[kind][by].is_null() => return Err(format!("Remplacement invalide : {by}")),
        Some(by) => repoint(&mut q, kind, name, by),
    };
    q[kind].as_object_mut().unwrap().shift_remove(name);
    tidy(&mut q);
    if kind == "scene" && q["scene"].as_object().is_some_and(|m| m.is_empty()) {
        return Err("Un projet garde au moins une scène".into());
    }
    if kind == "sprite" {
        for set in q["tilesets"].as_object().into_iter().flat_map(|m| m.values()) {
            crate::tileset::validate(&q, set)?;
        }
    }
    still_valid(p, &q)?;
    Ok(Plan {
        project: q,
        lines,
        touched,
    })
}
