//! Groupes de nœuds, comme dans Godot. Une scène GBA ne change pas de nœuds en
//! cours de jeu : les groupes sont donc résolus à la compilation.
//! - `is_in_group("ennemis")` devient `true` ou `false` ;
//! - `get_tree().call_group("ennemis", "hide")` devient un appel par membre,
//!   dans l’ordre de l’arbre, sur la même ligne du script.
use crate::scene::order;
use serde_json::Value;

pub const MAX_PER_NODE: usize = 8;

pub fn valid(g: &str) -> bool {
    !g.is_empty()
        && g.len() <= 24
        && g.starts_with(|c: char| c.is_ascii_alphabetic())
        && g.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Groupes d’un nœud ; la clé `groups` est facultative.
pub fn of(v: &Value) -> Vec<String> {
    v["groups"]
        .as_array()
        .map(|a| a.iter().filter_map(|g| g.as_str().map(str::to_owned)).collect())
        .unwrap_or_default()
}

pub fn check(v: &Value) -> Result<(), String> {
    if v["groups"].is_null() {
        return Ok(());
    }
    let list = v["groups"].as_array().ok_or("groupes : liste attendue")?;
    if list.len() > MAX_PER_NODE {
        return Err(format!("{MAX_PER_NODE} groupes au plus par nœud"));
    }
    for (i, g) in list.iter().enumerate() {
        let g = g.as_str().filter(|g| valid(g)).ok_or("nom de groupe invalide")?;
        if list[..i].iter().any(|h| h == g) {
            return Err(format!("groupe {g} en double"));
        }
    }
    Ok(())
}

/// Membres d’un groupe, dans l’ordre de l’arbre.
pub fn members(nodes: &Value, g: &str) -> Vec<String> {
    order(nodes)
        .unwrap_or_default()
        .into_iter()
        .filter(|n| of(&nodes[n]).iter().any(|h| h == g))
        .collect()
}

/// Tous les groupes de la scène, avec leur nombre de membres.
pub fn all(nodes: &Value) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = vec![];
    for n in order(nodes).unwrap_or_default() {
        for g in of(&nodes[&n]) {
            match out.iter_mut().find(|(h, _)| *h == g) {
                Some(e) => e.1 += 1,
                None => out.push((g, 1)),
            }
        }
    }
    out.sort();
    out
}

/// Arguments séparés par des virgules hors guillemets et parenthèses.
fn split_args(s: &str) -> Vec<&str> {
    let (mut depth, mut quoted, mut start, mut out) = (0i32, false, 0, vec![]);
    for (i, c) in s.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '(' | '[' | '{' if !quoted => depth += 1,
            ')' | ']' | '}' if !quoted => depth -= 1,
            ',' if !quoted && depth == 0 => {
                out.push(s[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    if !s[start..].trim().is_empty() {
        out.push(s[start..].trim());
    }
    out
}

fn literal(s: &str) -> Option<&str> {
    s.trim().strip_prefix('"')?.strip_suffix('"')
}

/// Remplace `…is_in_group("g")` par une constante.
fn in_group(nodes: &Value, owner: &str, line: &str) -> Result<String, String> {
    let mut out = String::new();
    let mut rest = line;
    while let Some(at) = rest.find("is_in_group(") {
        let before = &rest[..at];
        let close = rest[at..].find(')').ok_or("is_in_group : parenthèse manquante")? + at;
        let g = literal(&rest[at + 12..close]).ok_or("is_in_group attend un nom de groupe entre guillemets")?;
        // Receveur : `$Nom.`, `self.` ou rien (le nœud du script).
        let (keep, target) = match before.strip_suffix('.') {
            Some(b) => {
                let start = b
                    .rfind(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '$' | '/' | '"')))
                    .map_or(0, |i| i + 1);
                let token = &b[start..];
                let name = if token == "self" {
                    owner.to_owned()
                } else {
                    let path = token
                        .strip_prefix('$')
                        .ok_or_else(|| format!("is_in_group : nœud attendu avant le point, trouvé {token}"))?;
                    path.trim_matches('"').rsplit('/').next().unwrap_or("").to_owned()
                };
                (&b[..start], name)
            }
            None => (before, owner.to_owned()),
        };
        if nodes[&target].is_null() {
            return Err(format!("is_in_group : nœud {target} introuvable"));
        }
        out.push_str(keep);
        out.push_str(if of(&nodes[&target]).iter().any(|h| h == g) {
            "true"
        } else {
            "false"
        });
        rest = &rest[close + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

/// Résout les groupes dans les lignes d’un script, numéros de ligne conservés.
pub fn expand(nodes: &Value, owner: &str, lines: Vec<(usize, String)>) -> Result<Vec<(usize, String)>, String> {
    let mut out = vec![];
    for (i, line) in lines {
        let err = |m: &str| format!("ligne {} · {m}\n{line}", i + 1);
        let code = line.split('#').next().unwrap_or("");
        if !code.contains("is_in_group(") && !code.contains("call_group(") {
            out.push((i, line));
            continue;
        }
        let indent = &line[..line.len() - line.trim_start().len()];
        let t = code.trim();
        if let Some(args) = t
            .strip_prefix("get_tree().call_group(")
            .and_then(|a| a.strip_suffix(')'))
        {
            let args = split_args(args);
            let (Some(g), Some(method)) = (
                args.first().and_then(|a| literal(a)),
                args.get(1).and_then(|a| literal(a)),
            ) else {
                return Err(err("call_group(\"groupe\", \"méthode\", arguments…)"));
            };
            if !crate::scene::id(method) {
                return Err(err("call_group : nom de méthode invalide"));
            }
            let rest = args[2..].join(", ");
            let members = members(nodes, g);
            if members.is_empty() {
                out.push((i, format!("{indent}pass")));
            }
            for m in members {
                out.push((i, format!("{indent}${m}.{method}({rest})")));
            }
            continue;
        }
        if code.contains("call_group(") {
            return Err(err(
                "call_group s’écrit seul sur sa ligne : get_tree().call_group(\"groupe\", \"méthode\")",
            ));
        }
        let comment = &line[code.len()..];
        out.push((i, in_group(nodes, owner, code).map_err(|m| err(&m))? + comment));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn nodes() -> Value {
        json!({
            "World": {"type":"Node2D","parent":""},
            "A": {"type":"Sprite2D","parent":"World","groups":["ennemis"]},
            "B": {"type":"Sprite2D","parent":"World","groups":["ennemis","boss"]},
            "C": {"type":"Sprite2D","parent":"World"}
        })
    }
    fn run(owner: &str, src: &str) -> Result<Vec<String>, String> {
        let lines = src.lines().enumerate().map(|(i, l)| (i, l.to_owned())).collect();
        Ok(expand(&nodes(), owner, lines)?.into_iter().map(|l| l.1).collect())
    }
    #[test]
    fn validation_and_lists() {
        assert!(check(&json!({})).is_ok());
        assert!(check(&json!({"groups":["a","b_2"]})).is_ok());
        assert!(check(&json!({"groups":["a","a"]})).is_err());
        assert!(check(&json!({"groups":["2a"]})).is_err());
        assert!(check(&json!({"groups":"a"})).is_err());
        assert_eq!(members(&nodes(), "ennemis"), ["A", "B"]);
        assert_eq!(all(&nodes()), [("boss".to_owned(), 1), ("ennemis".to_owned(), 2)]);
    }
    #[test]
    fn call_group_and_is_in_group_are_resolved() {
        assert_eq!(
            run("World", "    get_tree().call_group(\"ennemis\", \"hide\")").unwrap(),
            ["    $A.hide()", "    $B.hide()"]
        );
        assert_eq!(
            run("World", "  get_tree().call_group(\"vide\", \"hide\")").unwrap(),
            ["  pass"]
        );
        assert_eq!(
            run(
                "A",
                "if is_in_group(\"ennemis\") and $B.is_in_group(\"boss\") and not $C.is_in_group(\"boss\"): # x"
            )
            .unwrap(),
            ["if true and true and not false: # x"]
        );
        assert_eq!(run("A", "if self.is_in_group(\"boss\"):").unwrap(), ["if false:"]);
        assert!(run("A", "if $Z.is_in_group(\"boss\"):")
            .unwrap_err()
            .contains("ligne 1"));
        assert!(run("A", "x = get_tree().call_group(\"a\", \"b\")").is_err());
        assert!(run("A", "if is_in_group(nom):").is_err());
    }
}
