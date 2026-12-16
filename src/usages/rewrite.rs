use super::*;
/// Fait pointer toutes les références de `old` vers `new`, sans toucher à
/// la ressource elle-même.
pub(super) fn repoint(p: &mut Value, kind: &str, old: &str, new: &str) -> (Vec<String>, BTreeSet<String>) {
    let mut lines = vec![];
    let mut touched = BTreeSet::new();
    if kind == "scene" && p["start"] == old {
        p["start"] = Value::from(new);
        lines.push(format!("Scène initiale : {old} → {new}"));
    }
    if kind == "sprite" {
        for (id, set) in p
            .get_mut("tilesets")
            .and_then(Value::as_object_mut)
            .into_iter()
            .flatten()
        {
            let mut changed = false;
            for masks in set
                .get_mut("terrains")
                .and_then(Value::as_object_mut)
                .into_iter()
                .flat_map(|m| m.values_mut())
            {
                for t in masks.as_array_mut().into_iter().flatten() {
                    if *t == old {
                        *t = new.into();
                        changed = true;
                    }
                }
            }
            {
                let key = "tiles";
                for t in set.get_mut(key).and_then(Value::as_array_mut).into_iter().flatten() {
                    if *t == old {
                        *t = new.into();
                        changed = true;
                    }
                }
            }
            if changed {
                lines.push(format!("Tileset {id} · {old} → {new}"));
            }
        }
    }
    let scenes: Vec<String> = p["scene"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.keys().cloned())
        .collect();
    for scene in scenes {
        let names: Vec<String> = p["scene"][&scene]
            .as_object()
            .into_iter()
            .flat_map(|m| m.keys().cloned())
            .collect();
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
                "scene" => {
                    swap(v, "instance", "instance");
                    swap(v, "destination", "portail");
                }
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
        let scripts: Vec<String> = p["script"]
            .as_object()
            .into_iter()
            .flat_map(|m| m.keys().cloned())
            .collect();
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
pub(super) fn taken(p: &Value, name: &str) -> bool {
    !p["scene"][name].is_null() || crate::project::GROUPS.iter().any(|(g, _, _)| !p[*g][name].is_null())
}
/// Refuse un changement qui casse un projet jusque-là valide.
pub(super) fn still_valid(before: &Value, after: &Value) -> Result<(), String> {
    if crate::project::code(before).is_ok() {
        crate::project::code(after).map_err(|e| format!("Le projet ne serait plus valide · {e}"))?;
    }
    Ok(())
}
