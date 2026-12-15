use crate::scene::{order, text, fields};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    Before,
    Child,
    After,
}

pub fn move_branch(nodes: &Value, src: &str, target: &str, place: Place) -> Result<Value, String> {
    let names = order(nodes)?;
    if nodes[src].is_null() || nodes[target].is_null() {
        return Err("Nœud introuvable".into());
    }
    if text(&nodes[src], "parent").is_empty() {
        return Err("La racine ne peut pas être déplacée".into());
    }
    if nodes[src]["editor_locked"] == true {
        return Err("Déverrouiller la position avant de déplacer le nœud".into());
    }
    if src == target {
        return Err("Choisir un autre nœud".into());
    }
    let parent = if place == Place::Child {
        target
    } else {
        text(&nodes[target], "parent")
    };
    if parent.is_empty() {
        return Err("La racine doit rester unique".into());
    }
    let path = |start: &str| {
        let mut current = start.to_owned();
        let mut path = vec![];
        while !current.is_empty() {
            let next = text(&nodes[&current], "parent").to_owned();
            path.push(current);
            current = next;
        }
        path
    };
    let dest = path(parent);
    if dest.iter().any(|n| n == src) {
        return Err("Impossible de déplacer une branche dans ses descendants".into());
    }
    let old = path(src);
    let mut node = nodes[src].clone();
    node["parent"] = Value::from(parent);
    for (axis, min, max) in fields(nodes).into_iter().take(2) {
        let sum = |chain: &[String]| {
            chain
                .iter()
                .map(|n| nodes[n][axis].as_i64().unwrap())
                .sum::<i64>()
        };
        let local = sum(&old) - sum(&dest);
        if !(min..=max).contains(&local) {
            return Err(format!(
                "Position conservée impossible · {axis} = {local} hors limites [{min}, {max}]"
            ));
        }
        node[axis] = local.into();
    }
    // Only the order among siblings matters to scene::order.
    let mut out = serde_json::Map::new();
    for n in names {
        if n == src {
            continue;
        }
        if n == target && place == Place::Before {
            out.insert(src.into(), node.clone());
        }
        out.insert(n.clone(), nodes[&n].clone());
        if n == target && place == Place::After {
            out.insert(src.into(), node.clone());
        }
    }
    if place == Place::Child {
        out.insert(src.into(), node);
    }
    let result = Value::Object(out);
    order(&result)?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene;
    fn tree() -> Value {
        let mut t = scene::empty();
        for (n, p, x, y) in [
            ("A", "World", 20, 5),
            ("B", "A", 2, -8),
            ("C", "World", -10, 12),
            ("D", "C", 8, 5),
        ] {
            t[n] = scene::node("Node2D", p);
            t[n]["x"] = x.into();
            t[n]["y"] = y.into();
        }
        t
    }
    #[test]
    fn reparent() {
        let t = move_branch(&tree(), "A", "D", Place::Child).unwrap();
        assert_eq!(t["A"]["x"], 22);
        assert_eq!(t["A"]["y"], -12);
        assert_eq!(t["B"], tree()["B"]);
        assert_eq!(order(&t).unwrap(), ["World", "C", "D", "A", "B"]);
    }
    #[test]
    fn siblings() {
        let t = move_branch(&tree(), "C", "A", Place::Before).unwrap();
        assert_eq!(order(&t).unwrap(), ["World", "C", "D", "A", "B"]);
        let t = move_branch(&t, "D", "A", Place::After).unwrap();
        assert_eq!(order(&t).unwrap(), ["World", "C", "A", "B", "D"]);
        assert_eq!(t["D"]["x"], -2);
    }
    #[test]
    fn invalid() {
        let mut t = tree();
        for (s, d, p) in [
            ("World", "A", Place::Child),
            ("A", "B", Place::Child),
            ("A", "B", Place::After),
            ("D", "World", Place::Before),
            ("D", "D", Place::Child),
        ] {
            assert!(move_branch(&t, s, d, p).is_err());
        }
        t["A"]["editor_locked"] = true.into();
        assert!(move_branch(&t, "A", "C", Place::Child).is_err());
        t["A"]["editor_locked"] = false.into();
        t["C"]["x"] = (-240).into();
        t["A"]["x"] = 360.into();
        assert!(move_branch(&t, "A", "C", Place::Child).is_err());
    }
}
