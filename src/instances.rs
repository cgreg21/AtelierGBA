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
}

struct Builder<'a> {
    p: &'a Value,
    flat: Flat,
    taken: HashSet<String>,
    stack: Vec<String>,
    compile: bool,
}
impl Builder<'_> {
    fn visit(
        &mut self,
        source: &str,
        link: Option<(&str, &Value, &str, &str)>,
    ) -> Result<(), String> {
        if self.stack.iter().any(|s| s == source) {
            return Err(format!(
                "Cycle de scènes · {} → {source}",
                self.stack.join(" → ")
            ));
        }
        let nodes = &self.p["scene"][source];
        if !nodes.is_object() {
            return Err(format!("Scène liée introuvable · {source}"));
        }
        let names = order(nodes)?;
        let root = &names[0];
        if nodes[root]["instance"].is_string() {
            return Err(format!("{source} · la racine doit être un nœud local"));
        }
        self.stack.push(source.to_string());
        let mut ids = HashMap::new();
        for n in &names {
            let id = match link {
                None => n.clone(),
                Some((id, _, _, _)) if n == root => id.to_string(),
                _ => {
                    if self.taken.len() >= 64 {
                        return Err(format!(
                            "Plus de 64 nœuds après expansion · {}",
                            self.stack.join(" → ")
                        ));
                    }
                    let id = (1..)
                        .map(|i| format!("Inst{i}"))
                        .find(|s| !self.taken.contains(s))
                        .unwrap();
                    self.taken.insert(id.clone());
                    id
                }
            };
            ids.insert(n.clone(), id);
        }
        for n in &names {
            let id = &ids[n];
            let mut v = nodes[n].clone();
            let parent = ids.get(text(&v, "parent")).cloned().unwrap_or_default();
            if let Some(child) = v["instance"].as_str() {
                let owner = link.map(|l| l.3).unwrap_or(id);
                self.visit(child, Some((id, &v, &parent, owner)))?;
                continue;
            }
            v["parent"] = parent.into();
            if let Some((_, local, host, owner)) = link {
                self.flat.owners.insert(id.clone(), owner.into());
                if n == root {
                    v["parent"] = host.into();
                    if let Some(values) = local["exports"].as_object() {
                        for (key, value) in values {
                            v["exports"][key] = value.clone();
                        }
                    }
                    for key in ["x", "y"] {
                        v[key] = local[key].clone();
                    }
                    v["visible"] = (local["visible"] == true && v["visible"] == true).into();
                    for (key, min, max) in scene::FIELDS.into_iter().skip(2).chain(
                        crate::gameplay::settings(text(&v, "type"))
                            .into_iter()
                            .map(|(k, _, lo, hi, _)| (k, lo, hi)),
                    ) {
                        let val = &local["overrides"][key];
                        if !val.is_null() {
                            if !val.as_i64().is_some_and(|x| (min..=max).contains(&x)) {
                                return Err(format!("{owner} · {key} hors limites"));
                            }
                            v[key] = val.clone();
                        }
                    }
                }
                let script = text(&v, "script");
                if self.compile && !script.is_empty() {
                    let src = self.p["script"][script]
                        .as_str()
                        .ok_or_else(|| format!("Script {script} absent"))?;
                    let mapped = refs::scoped(self.p, nodes, n, src, &ids)
                        .map_err(|e| format!("{source}/{n} · {script}.gbs · {e}"))?;
                    self.flat.scripts.insert(id.clone(), mapped);
                }
            }
            self.flat.nodes[id] = v;
        }
        self.stack.pop();
        Ok(())
    }
}
pub fn expand(p: &Value, name: &str, compile: bool) -> Result<Flat, String> {
    let mut b = Builder {
        p,
        compile,
        stack: vec![],
        taken: order(&p["scene"][name])?.into_iter().collect(),
        flat: Flat {
            nodes: serde_json::json!({}),
            owners: HashMap::new(),
            scripts: HashMap::new(),
        },
    };
    b.visit(name, None)?;
    order(&b.flat.nodes)?;
    Ok(b.flat)
}
fn proxy(source: &str, parent: &str) -> Value {
    let mut v = scene::node("Node2D", parent);
    v["instance"] = source.into();
    v["overrides"] = serde_json::json!({});
    v
}
pub fn check(p: &Value, scene: &str) -> Result<(), String> {
    let flat = expand(p, scene, true)?;
    crate::layers::validate(p, &flat.nodes)
}
pub fn insert(
    p: &Value,
    host: &str,
    parent: &str,
    source: &str,
    name: &str,
) -> Result<Value, String> {
    let mut next = p.clone();
    if !scene::id(name) || !next["scene"][host][name].is_null() {
        return Err("Nom de nœud invalide ou utilisé".into());
    }
    next["scene"][host][name] = proxy(source, parent);
    check(&next, host)?;
    Ok(next["scene"][host].take())
}
pub fn extract(p: &Value, host: &str, root: &str, source: &str) -> Result<(Value, Value), String> {
    if !project::valid(source)
        || !p["scene"][source].is_null()
        || project::GROUPS
            .iter()
            .any(|(k, _, _)| !p[*k][source].is_null())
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
                next["scene"][host]
                    .as_object_mut()
                    .unwrap()
                    .shift_remove(&n);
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

#[cfg(test)]
mod tests {
    use super::*;
    fn demo() -> Value {
        let mut p: Value = serde_json::from_str(include_str!("../templates/luciole.json")).unwrap();
        p["script"]["patrouille"]="extends Enemy2D\nvar ticks = 0\nfunc _ready():\n    $./Clock.restart()\nfunc _on_Clock_timeout():\n    ticks += 1\n    self.x += 1\n".into();
        p["scene"]["jardin"]["Garde"]["script"] = "patrouille".into();
        p["scene"]["jardin"]["Clock"] = scene::node("Timer", "Garde");
        p
    }
    #[test]
    fn three_enemies() {
        let mut p = demo();
        let (host, source) = extract(&p, "jardin", "Garde", "ennemi").unwrap();
        let original = &p["scene"]["jardin"]["Garde"];
        assert_eq!(host["Garde"]["x"], original["x"]);
        assert_eq!(source["Garde"]["x"], 0);
        p["scene"]["jardin"] = host;
        p["scene"]["ennemi"] = source;
        for id in ["Alpha", "Beta"] {
            p["scene"]["jardin"] = insert(&p, "jardin", "World", "ennemi", id).unwrap();
        }
        p["scene"]["jardin"]["Beta"]["overrides"]["speed"] = 4.into();
        p["scene"]["jardin"]["Alpha"]["overrides"]["damage"] = 3.into();
        p["scene"]["ennemi"]["Garde"]["speed"] = 2.into();
        p["scene"]["ennemi"]["Garde"]["asset"] = "pilote".into();
        let flat = expand(&p, "jardin", true).unwrap();
        assert_eq!(flat.nodes["Beta"]["speed"], 4);
        assert_eq!(flat.nodes["Alpha"]["speed"], 2);
        assert_eq!(flat.nodes["Alpha"]["damage"], 3);
        let cpp = scene::code(&p).unwrap();
        for id in ["Garde", "Alpha", "Beta"] {
            assert_eq!(flat.nodes[id]["asset"], "pilote");
            let clock = flat
                .nodes
                .as_object()
                .unwrap()
                .iter()
                .find(|(_, v)| v["parent"] == id && v["type"] == "Timer")
                .unwrap()
                .0;
            assert!(flat.scripts[id].contains(&format!("${clock}.restart()")));
            assert!(flat.scripts[id].contains(&format!("_on_{clock}_timeout")));
            assert!(cpp.contains(&format!("v_{id}_ticks")));
        }
    }
    #[test]
    fn invalid_links() {
        let mut p = demo();
        assert!(insert(&p, "jardin", "World", "jardin", "Loop").is_err());
        assert!(insert(&p, "jardin", "World", "absent", "Missing").is_err());
        p["scene"]["small"] = scene::empty();
        p["scene"]["small"]["A"] = proxy("jardin", "World");
        assert!(insert(&p, "jardin", "World", "small", "Loop")
            .unwrap_err()
            .contains("Cycle"));
        p["scene"]["small"] = scene::empty();
        for i in 1..64 {
            p["scene"]["small"][format!("Child{i}")] = scene::node("Node2D", "World");
        }
        assert!(insert(&p, "jardin", "World", "small", "Large")
            .unwrap_err()
            .contains("64"));
    }
    #[test]
    fn nested() {
        let mut p = demo();
        p["scene"]["base"] = scene::empty();
        p["scene"]["base"]["Sprite"] = scene::node("Sprite2D", "World");
        p["scene"]["outer"] = scene::empty();
        p["scene"]["outer"]["A"] = proxy("base", "World");
        p["scene"]["outer"]["A"]["x"] = 19.into();
        p["scene"]["jardin"]["B"] = proxy("outer", "World");
        let flat = expand(&p, "jardin", false).unwrap();
        let id = flat
            .nodes
            .as_object()
            .unwrap()
            .iter()
            .find(|(_, v)| v["type"] == "Sprite2D" && v["asset"] == "")
            .unwrap()
            .0;
        assert_eq!(flat.owners[id], "B");
        assert_eq!(flat.nodes[text(&flat.nodes[id], "parent")]["x"], 19);
    }
}
#[test]
fn patrol_template() {
    let p: Value = serde_json::from_str(include_str!("../templates/patrouille.json")).unwrap();
    let cpp = project::code(&p).unwrap();
    assert!(cpp.contains("v_Sentinelle_cycles"));
}
