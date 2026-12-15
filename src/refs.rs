use crate::scene::{id, order, text};
use serde_json::Value;

fn resolve<'a>(nodes: &'a Value, owner: &'a str, path: &'a str) -> Option<&'a str> {
    if !path.contains('/') {
        return nodes.get(path).map(|_| path);
    }
    let mut at = owner;
    for part in path.split('/') {
        match part {
            "." => {}
            ".." => {
                at = text(&nodes[at], "parent");
                if at.is_empty() {
                    return None;
                }
            }
            name if id(name) && nodes[name]["parent"] == at => at = name,
            _ => return None,
        }
    }
    Some(at)
}
pub fn relative(nodes: &Value, from: &str, to: &str) -> String {
    let chain = |name: &str| {
        let mut s = name.to_owned();
        let mut result = vec![];
        while !s.is_empty() {
            result.push(s.clone());
            s = text(&nodes[&s], "parent").to_owned();
        }
        result.reverse();
        result
    };
    let a = chain(from);
    let b = chain(to);
    let common = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    if common == b.len() {
        return to.into();
    }
    let mut path = "../".repeat(a.len() - common);
    if path.is_empty() {
        path.push_str("./");
    }
    path + &b[common..].join("/")
}
// GBS names are ASCII. Only substitute tokens outside strings and comments.
fn tokens(
    line: &str,
    mut change: impl FnMut(&str) -> Result<String, String>,
) -> Result<String, String> {
    let b = line.as_bytes();
    let mut i = 0;
    let mut prev = 0;
    let mut result = String::new();
    while i < b.len() {
        match b[i] {
            b'#' => break,
            b'"' => {
                i += 1;
                while i < b.len() && b[i] != b'"' {
                    i += 1;
                }
                i += 1;
            }
            b'$' => {
                result.push_str(&line[prev..=i]);
                i += 1;
                let start = i;
                while i < b.len() {
                    if b[i].is_ascii_alphanumeric() || matches!(b[i], b'_' | b'/') {
                        i += 1;
                    } else if b[i..].starts_with(b"../") {
                        i += 3;
                    } else if b[i..].starts_with(b"./") {
                        i += 2;
                    } else {
                        break;
                    }
                }
                result.push_str(&change(&line[start..i])?);
                prev = i;
            }
            _ => i += 1,
        }
    }
    result.push_str(&line[prev..]);
    Ok(result)
}
pub fn expand(nodes: &Value, owner: &str, line: &str) -> Result<String, String> {
    tokens(line, |path| {
        resolve(nodes, owner, path)
            .map(str::to_owned)
            .ok_or_else(|| format!("Référence introuvable : ${path} depuis {owner}"))
    })
}
pub fn rename(nodes: &Value, old: &str, new: &str) -> Result<Value, String> {
    if !id(new) {
        return Err("Nom invalide · 1 à 24 caractères, commencer par une lettre ASCII".into());
    }
    if old == new {
        return Err("Saisir un nouveau nom pour afficher les modifications.".into());
    }
    if nodes.get(new).is_some() {
        return Err("Nom déjà utilisé dans cette scène".into());
    }
    let mut out = serde_json::Map::new();
    for (n, v) in nodes.as_object().unwrap() {
        let mut v = v.clone();
        if n == old && v["save_id"].is_null() {
            v["save_id"] = old.into();
        }
        if v["parent"] == old {
            v["parent"] = new.into();
        }
        out.insert(if n == old { new.into() } else { n.clone() }, v);
    }
    let v = Value::Object(out);
    order(&v)?;
    Ok(v)
}
#[derive(Clone, Debug)]
pub struct Edit {
    pub name: String,
    pub before: String,
    pub after: String,
}
pub type Changes = Vec<Edit>;
fn callback(p: &Value, nodes: &Value, token: &str) -> Option<(String, String)> {
    let event = token.strip_prefix("_on_")?;
    for (n, v) in nodes.as_object()? {
        let Some(suffix) = event.strip_prefix(n).and_then(|s| s.strip_prefix('_')) else {
            continue;
        };
        let linked;
        let script_node = if let Some(source) = v["instance"].as_str() {
            linked = order(&p["scene"][source]).ok()?;
            &p["scene"][source][&linked[0]]
        } else {
            v
        };
        let source = p["script"][text(script_node, "script")]
            .as_str()
            .unwrap_or("");
        if matches!(
            suffix,
            "timeout" | "finished" | "body_entered" | "collected" | "hurt" | "picked"
        ) || crate::script::declared(source).any(|s| s == suffix)
        {
            return Some((n.clone(), suffix.into()));
        }
    }
    None
}
pub fn plan(
    p: &Value,
    scene: &str,
    next: &Value,
    renamed: Option<(&str, &str)>,
) -> Result<Changes, String> {
    let old = &p["scene"][scene];
    let mapped = |n: &str| {
        renamed
            .filter(|(a, _)| *a == n)
            .map(|(_, b)| b.to_owned())
            .unwrap_or_else(|| n.into())
    };
    let mut changes = vec![];
    let mut conflicts = vec![];
    for (destination, marker, _) in crate::script::scene_changes(p) {
        if destination == scene {
            if let Some(id) = marker {
                if old[&id].is_object() && !next[&id].is_object() {
                    return Err(format!("{scene}/{id} est un point d’arrivée. Modifier les destinations avant de le renommer ou de le supprimer."));
                }
            }
        }
    }
    for (owner, v) in old.as_object().unwrap() {
        let name = text(v, "script");
        let Some(src) = p["script"][name].as_str() else {
            continue;
        };
        let new_owner = mapped(owner);
        if next.get(&new_owner).is_none() || next[&new_owner]["instance"].is_string() {
            continue;
        }
        let mut out = String::new();
        for (i, line) in src.split_inclusive('\n').enumerate() {
            let err = |n: &str| {
                format!(
                    "Suppression impossible · {name}.gbs · ligne {} · référence à {n}",
                    i + 1
                )
            };
            let mut updated = tokens(line, |path| {
                let Some(n) = resolve(old, owner, path) else {
                    return Ok(path.into());
                };
                let dest = mapped(n);
                if next.get(&dest).is_none() {
                    conflicts.push(err(n));
                    return Ok(path.into());
                }
                if resolve(next, &new_owner, path) == Some(dest.as_str()) {
                    return Ok(path.into());
                }
                Ok(if path.contains('/') {
                    relative(next, &new_owner, &dest)
                } else {
                    dest
                })
            })?;
            let code = line.split('#').next().unwrap().trim();
            let func = code
                .strip_prefix("func ")
                .unwrap_or(code)
                .trim_end_matches(':')
                .strip_suffix(')')
                .and_then(|s| s.split_once('(').map(|a| a.0));
            if let Some((n, sig)) = func.and_then(|f| callback(p, old, f)) {
                let dest = mapped(&n);
                if next.get(&dest).is_none() {
                    conflicts.push(err(&n));
                }
                if dest != n {
                    updated = updated.replacen(
                        &format!("_on_{n}_{sig}"),
                        &format!("_on_{dest}_{sig}"),
                        1,
                    );
                }
            }
            out.push_str(&updated);
        }
        if out == src {
            continue;
        }
        let users = p["scene"]
            .as_object()
            .unwrap()
            .values()
            .flat_map(|s| s.as_object().unwrap().values())
            .filter(|v| v["script"] == name)
            .count();
        if users > 1 {
            let lines = src
                .lines()
                .zip(out.lines())
                .enumerate()
                .filter(|(_, (a, b))| a != b)
                .map(|(i, _)| (i + 1).to_string())
                .collect::<Vec<_>>()
                .join(", ");
            conflicts.push(format!("{name}.gbs est partagé par {users} nœuds · lignes {lines}. Créez une copie du script avant cette modification."));
        }
        changes.push(Edit {
            name: name.into(),
            before: src.into(),
            after: out,
        });
    }
    conflicts.dedup();
    if conflicts.is_empty() {
        Ok(changes)
    } else {
        Err(conflicts.join("\n"))
    }
}
pub fn diagnostic(msg: &str) -> Option<(&str, i32)> {
    let (head, rest) = msg.lines().next()?.split_once(".gbs · ligne ")?;
    let name = head.rsplit(" · ").next()?;
    let line = rest.split_whitespace().next()?.parse().ok()?;
    (line > 0).then_some((name, line))
}

/// Emplacement cité dans une ligne de journal : « nom.gbs · ligne 12 » ou
/// « nom.gbs:12 » (traces de F7).
pub fn location(line: &str) -> Option<(&str, i32)> {
    if let Some(found) = diagnostic(line) {
        return Some(found);
    }
    let at = line.find(".gbs:")?;
    let start = line[..at]
        .rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .map_or(0, |i| i + 1);
    let name = &line[start..at];
    let digits: String = line[at + 5..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    let n: i32 = digits.parse().ok()?;
    (n > 0 && !name.is_empty()).then_some((name, n))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{scene, script};
    use serde_json::json;
    #[test]
    fn log_locations() {
        assert_eq!(
            location("#00042   partie.gbs:12 butin.emit  ·  0"),
            Some(("partie", 12))
        );
        assert_eq!(
            location("jardin/World · partie.gbs · ligne 4 · erreur"),
            Some(("partie", 4))
        );
        assert_eq!(location("#00042   World_butin  ·  30"), None);
        assert_eq!(location("x.gbs:0"), None);
    }
    fn fixture() -> Value {
        let mut nodes = scene::empty();
        nodes["Hero"] = scene::node("Player2D", "World");
        nodes["Bip"] = scene::node("AudioPlayer", "Hero");
        nodes["Other"] = scene::node("Node2D", "World");
        nodes["World"]["script"] = "logic".into();
        json!({"scene":{"level":nodes},"script":{"logic":"extends Node2D\nfunc _ready():\n    $Hero.x = $./Hero.x # $Hero\n    $Hero/Bip.play()\nfunc _on_Hero_hurt():\n    pass\n"}})
    }
    #[test]
    fn paths() {
        let p = fixture();
        let t = &p["scene"]["level"];
        assert_eq!(
            expand(t, "Other", "$../Hero/Bip.play()").unwrap(),
            "$Bip.play()"
        );
        assert!(expand(t, "World", "$../Hero.x").is_err());
        assert_eq!(
            expand(t, "Hero", "$./Bip.play() # $Gone").unwrap(),
            "$Bip.play() # $Gone"
        );
        assert_eq!(expand(t, "World", r#""$Gone""#).unwrap(), r#""$Gone""#);
        assert!(script::compile(&p, t, "World", p["script"]["logic"].as_str().unwrap()).is_ok());
    }
    #[test]
    fn rename_and_conflict() {
        let mut p = fixture();
        let next = rename(&p["scene"]["level"], "Hero", "Alex").unwrap();
        assert_eq!(next["Bip"]["parent"], "Alex");
        let edits = plan(&p, "level", &next, Some(("Hero", "Alex"))).unwrap();
        let src = &edits[0].after;
        assert!(
            src.contains("$Alex.x = $./Alex.x # $Hero")
                && src.contains("_on_Alex_hurt")
                && src.contains("$./Alex/Bip.play()")
        );
        assert!(script::compile(&p, &next, "World", src).is_ok());
        p["scene"]["second"] = p["scene"]["level"].clone();
        assert!(plan(&p, "level", &next, Some(("Hero", "Alex")))
            .unwrap_err()
            .contains("partagé"));
    }
    #[test]
    fn move_delete() {
        let p = fixture();
        let mut next = p["scene"]["level"].clone();
        next["Bip"]["parent"] = "Other".into();
        assert!(plan(&p, "level", &next, None).unwrap()[0]
            .after
            .contains("$./Other/Bip"));
        next.as_object_mut().unwrap().shift_remove("Bip");
        assert!(plan(&p, "level", &next, None).is_err());
    }
    #[test]
    fn error_location() {
        assert_eq!(
            diagnostic("Erreur · jardin/Hero · test.gbs · ligne 12 · erreur\n    pass"),
            Some(("test", 12))
        );
    }
}

// Translate names inside a linked scene, without changing its script resource.
pub fn scoped(
    p: &Value,
    nodes: &Value,
    owner: &str,
    src: &str,
    ids: &std::collections::HashMap<String, String>,
) -> Result<String, String> {
    let mut out = String::new();
    for (i, line) in src.split_inclusive('\n').enumerate() {
        let mut next = tokens(line, |path| {
            let n = resolve(nodes, owner, path)
                .ok_or_else(|| format!("ligne {} · Référence introuvable : ${path}", i + 1))?;
            Ok(ids[n].clone())
        })?;
        let code = line.split('#').next().unwrap().trim();
        if let Some((source, signal)) = code
            .strip_prefix("func ")
            .unwrap_or(code)
            .trim_end_matches(':')
            .strip_suffix(')')
            .and_then(|s| s.split_once('(').map(|a| a.0))
            .and_then(|f| callback(p, nodes, f))
        {
            next = next.replacen(
                &format!("_on_{source}_{signal}"),
                &format!("_on_{}_{signal}", ids[&source]),
                1,
            );
        }
        out.push_str(&next);
    }
    Ok(out)
}
