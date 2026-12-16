use super::*;
/// « Rendre local » de Godot : l’instance est remplacée par une copie de ses nœuds,
/// avec ses valeurs locales. Les noms pris dans la scène hôte reçoivent un suffixe,
/// sauf s’ils sont cités par un script de la branche.
pub fn make_local(p: &Value, host: &str, inst: &str) -> Result<Value, String> {
    let nodes = &p["scene"][host];
    let local = &nodes[inst];
    let source = local["instance"].as_str().ok_or("Ce nœud n’est pas une instance")?;
    let resolved = resolve(p, source, true, &mut vec![])?;
    let base = &resolved.nodes;
    let names = order(base)?;
    let root = &names[0];
    let mut map: HashMap<String, String> = HashMap::new();
    let mut taken: HashSet<String> = nodes.as_object().unwrap().keys().cloned().collect();
    taken.remove(inst);
    map.insert(root.clone(), inst.to_owned());
    taken.insert(inst.to_owned());
    for n in &names[1..] {
        let id = if taken.contains(n) {
            (2..)
                .map(|i| {
                    let suffix = i.to_string();
                    format!("{}{}", &n[..n.len().min(24 - suffix.len())], suffix)
                })
                .find(|c| !taken.contains(c))
                .unwrap()
        } else {
            n.clone()
        };
        taken.insert(id.clone());
        map.insert(n.clone(), id);
    }
    for (n, id) in &map {
        if n == id || n == root {
            continue;
        }
        for m in &names {
            let script = text(&base[m], "script");
            let src = p["script"][script].as_str().unwrap_or("");
            if src.contains(&format!("${n}"))
                || src.contains(&format!("/{n}"))
                || src.contains(&format!("\"{n}\""))
            {
                return Err(format!("{n} existe déjà dans {host} et le script {script}.gbs le cite : renommez d’abord le nœud {n} de {host}"));
            }
        }
    }
    let mut branch = vec![];
    for n in &names {
        let mut v = base[n].clone();
        let id = map[n].clone();
        if n == root {
            apply_root(p, &mut v, local, text(local, "parent"), inst)?;
        } else {
            v["parent"] = map.get(text(&v, "parent")).cloned().unwrap_or_default().into();
            apply_values(p, &mut v, &local["inner"][n], &format!("{inst}/{n}"))?;
        }
        branch.push((id, v));
    }
    let mut out = serde_json::Map::new();
    for (n, v) in nodes.as_object().unwrap() {
        if n == inst {
            for (id, v) in branch.drain(..) {
                out.insert(id, v);
            }
        } else {
            out.insert(n.clone(), v.clone());
        }
    }
    let mut next = p.clone();
    next["scene"][host] = Value::Object(out);
    scene::validate(&next)?;
    check(&next, host)?;
    if scene::code(p).is_ok() {
        scene::code(&next)?;
    }
    Ok(next["scene"][host].take())
}
/// « Nouvelle scène héritée » de Godot : la racine est une instance de `base`,
/// avec ses enfants modifiables ; on y ajoute ses propres nœuds.
pub fn inherit(p: &Value, base: &str, name: &str) -> Result<Value, String> {
    if !project::valid(name)
        || !p["scene"][name].is_null()
        || project::GROUPS.iter().any(|(k, _, _)| !p[*k][name].is_null())
    {
        return Err("Nom de scène invalide ou utilisé · lettres minuscules, chiffres et _".into());
    }
    let names = order(&p["scene"][base]).map_err(|_| format!("Scène {base} introuvable"))?;
    let root = &names[0];
    let mut v = proxy(base, "");
    v["editable"] = true.into();
    let mut next = p.clone();
    next["scene"][name] = serde_json::json!({ root.clone(): v });
    check(&next, name)?;
    Ok(next["scene"][name].take())
}
pub fn extract(p: &Value, host: &str, root: &str, source: &str) -> Result<(Value, Value), String> {
    if !project::valid(source)
        || !p["scene"][source].is_null()
        || project::GROUPS.iter().any(|(k, _, _)| !p[*k][source].is_null())
    {
        return Err("Nom de scène invalide ou utilisé · lettres minuscules, chiffres et _".into());
    }
    let old = &p["scene"][host];
    let parent = text(&old[root], "parent");
    if parent.is_empty() || old[root]["instance"].is_string() {
        return Err("Choisir une branche locale sous la racine".into());
    }
    let mut branch = serde_json::json!({});
    let mut next = p.clone();
    for n in order(old)? {
        if n == root || branch.get(text(&old[&n], "parent")).is_some() {
            branch[&n] = old[&n].clone();
            if n != root {
                next["scene"][host].as_object_mut().unwrap().shift_remove(&n);
            }
        }
    }
    let mut link = proxy(source, parent);
    for key in ["x", "y"] {
        link[key] = old[root][key].clone();
        branch[root][key] = 0.into();
    }
    if old[root]["editor_locked"] == true {
        link["editor_locked"] = true.into();
    }
    branch[root]["parent"] = "".into();
    next["scene"][host][root] = link;
    next["scene"][source] = branch;
    let edits = refs::plan(p, host, &next["scene"][host], None)?;
    if !edits.is_empty() {
        return Err("Des chemins externes doivent être adaptés avant l’extraction".into());
    }
    scene::code(&next)?;
    Ok((next["scene"][host].take(), next["scene"][source].take()))
}
#[test]
fn patrol_template() {
    let p: Value = serde_json::from_str(include_str!("../../templates/patrouille.json")).unwrap();
    let cpp = project::code(&p).unwrap();
    assert!(cpp.contains("v_Sentinelle_cycles"));
}
