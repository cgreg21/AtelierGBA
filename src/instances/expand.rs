use super::*;

impl Builder<'_> {
    pub(super) fn visit(&mut self, source: &str, link: Option<(&str, &Value, &str, &str)>) -> Result<(), String> {
        if self.stack.iter().any(|s| s == source) {
            return Err(format!("Cycle de scènes · {} → {source}", self.stack.join(" → ")));
        }
        let resolved = if link.is_some() {
            Some(resolve(self.p, source, self.compile, &mut vec![])?)
        } else {
            None
        };
        let nodes = resolved.as_ref().map(|r| &r.nodes).unwrap_or(&self.p["scene"][source]);
        if !nodes.is_object() {
            return Err(format!("Scène liée introuvable · {source}"));
        }
        let names = order(nodes)?;
        let root = &names[0];
        // Enfants modifiables : les enfants directs gardent leur nom quand il est libre,
        // pour `$Nom` dans les scripts de la scène et les surcharges par nœud.
        let direct = link.is_some() && self.stack.len() == 1;
        let editable = direct && link.is_some_and(|l| l.1["editable"] == true);
        self.stack.push(source.to_string());
        let mut ids = HashMap::new();
        for n in &names {
            let id = match link {
                None => n.clone(),
                Some((id, _, _, _)) if n == root => id.to_string(),
                _ if editable && !self.taken.contains(n) && self.taken.len() < 64 => {
                    self.taken.insert(n.clone());
                    n.clone()
                }
                _ => {
                    if self.taken.len() >= 64 {
                        return Err(format!("Plus de 64 nœuds après expansion · {}", self.stack.join(" → ")));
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
                if direct && n != root {
                    self.flat.sources.insert(id.clone(), (owner.to_owned(), n.clone()));
                }
                if n != root {
                    apply_values(self.p, &mut v, &local["inner"][n], &format!("{owner}/{n}"))?;
                } else {
                    apply_root(self.p, &mut v, local, host, owner)?;
                }
                let script = text(&v, "script");
                if self.compile && !script.is_empty() {
                    let src = resolved
                        .as_ref()
                        .filter(|_| v["script"] == nodes[n]["script"])
                        .and_then(|r| r.scripts.get(n))
                        .map(String::as_str)
                        .or_else(|| self.p["script"][script].as_str())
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
/// Ajoute à la scène les exemplaires des scènes préchargées par ses scripts :
/// `World_Balle1`… sous la racine, cachés.
pub(super) fn with_pools(p: &Value, name: &str) -> Result<Option<(Value, Vec<String>)>, String> {
    let nodes = &p["scene"][name];
    let names = order(nodes)?;
    let mut q: Option<Value> = None;
    let mut pools = vec![];
    for n in &names {
        let script = text(&nodes[n], "script");
        if script.is_empty() || nodes[n]["instance"].is_string() {
            continue;
        }
        let src = p["script"][script].as_str().unwrap_or("");
        for (constant, source, count) in crate::script::preloads(src) {
            if !p["scene"][&source].is_object() || source == name {
                return Err(format!("{n} · preload · scène absente ou scène courante · {source}"));
            }
            let q = q.get_or_insert_with(|| p.clone());
            for i in 1..=count.min(16) {
                let id = format!("{n}_{constant}{i}");
                if !q["scene"][name][&id].is_null() {
                    return Err(format!("{n} · preload · nom de nœud déjà pris · {id}"));
                }
                let mut v = proxy(&source, &names[0]);
                v["visible"] = false.into();
                q["scene"][name][&id] = v;
                pools.push(id);
            }
        }
    }
    Ok(q.map(|q| (q, pools)))
}
pub fn expand(p: &Value, name: &str, compile: bool) -> Result<Flat, String> {
    let pooled = if compile { with_pools(p, name)? } else { None };
    let (p, pools) = match &pooled {
        Some((q, pools)) => (q, pools.clone()),
        None => (p, vec![]),
    };
    let mut b = Builder {
        p,
        compile,
        stack: vec![],
        taken: order(&p["scene"][name])?.into_iter().collect(),
        flat: Flat {
            nodes: serde_json::json!({}),
            owners: HashMap::new(),
            scripts: HashMap::new(),
            pools,
            sources: HashMap::new(),
        },
    };
    b.visit(name, None)?;
    order(&b.flat.nodes)?;
    Ok(b.flat)
}
pub(super) fn proxy(source: &str, parent: &str) -> Value {
    let mut v = scene::node("Node2D", parent);
    v["instance"] = source.into();
    v["overrides"] = serde_json::json!({});
    v
}
pub fn check(p: &Value, scene: &str) -> Result<(), String> {
    let flat = expand(p, scene, true)?;
    crate::layers::validate(p, &flat.nodes)
}
pub fn insert(p: &Value, host: &str, parent: &str, source: &str, name: &str) -> Result<Value, String> {
    let mut next = p.clone();
    if !scene::id(name) || !next["scene"][host][name].is_null() {
        return Err("Nom de nœud invalide ou utilisé".into());
    }
    next["scene"][host][name] = proxy(source, parent);
    check(&next, host)?;
    Ok(next["scene"][host].take())
}
