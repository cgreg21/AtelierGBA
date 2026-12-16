use crate::{project::bmp_rect, scene::text};
use serde_json::Value;
use std::{fs, io};
pub fn camera(nodes: &Value) -> Option<&str> {
    nodes
        .as_object()?
        .iter()
        .find(|(_, v)| v["type"] == "Camera2D")
        .map(|(n, _)| n.as_str())
}
pub type Size = (usize, usize);
pub fn custom(v: &Value) -> Option<Size> {
    let w = v["columns"].as_u64()?;
    let h = v["rows"].as_u64()?;
    ((15..=1024).contains(&w) && (10..=1024).contains(&h)).then_some((w as usize, h as usize))
}
pub fn dimensions(nodes: &Value) -> Size {
    if let Some(size) = nodes
        .as_object()
        .into_iter()
        .flat_map(|m| m.values())
        .filter(|v| v["type"] == "TileMap")
        .find_map(custom)
    {
        return size;
    }
    match camera(nodes) {
        Some(c) => (30, if nodes[c]["vertical"] == true { 20 } else { 10 }),
        None => (15, 10),
    }
}
pub fn tall(nodes: &Value) -> bool {
    dimensions(nodes).1 > 10
}
pub fn index(size: Size, x: usize, y: usize) -> usize {
    if matches!(size, (15, 10) | (30, 10) | (30, 20)) {
        tile_index(x, y)
    } else {
        y * size.0 + x
    }
}
pub fn xy(size: Size, i: usize) -> Size {
    if matches!(size, (15, 10) | (30, 10) | (30, 20)) {
        tile_xy(i)
    } else {
        (i % size.0, i / size.0)
    }
}
pub fn resize(v: &mut Value, size: Size) -> Result<(), String> {
    let (w, h) = size;
    if !(15..=1024).contains(&w) || !(10..=1024).contains(&h) {
        return Err("Dimensions de carte hors limites".into());
    }
    let old = custom(v).unwrap_or((30, 20));
    let mut next = vec![Value::from(""); w * h];
    for (i, t) in v["tiles"].as_array().ok_or("Carte illisible")?.iter().enumerate() {
        if t == "" {
            continue;
        }
        let (x, y) = xy(old, i);
        if x >= w || y >= h {
            return Err(format!(
                "Tuile en ({x}, {y}) hors de la nouvelle carte · effacez-la avant de réduire"
            ));
        }
        next[index(size, x, y)] = t.clone();
    }
    v["tiles"] = Value::Array(next);
    v["columns"] = w.into();
    v["rows"] = h.into();
    Ok(())
}
pub fn tile_index(x: usize, y: usize) -> usize {
    (y / 10 * 2 + x / 15) * 150 + y % 10 * 15 + x % 15
}
pub fn tile_xy(i: usize) -> (usize, usize) {
    (i % 15 + i / 150 % 2 * 15, (i % 150) / 15 + i / 300 * 10)
}
pub fn tiles(v: &Value) -> impl Iterator<Item = (usize, &str, bool)> {
    v["tiles"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .filter_map(|(i, t)| {
            let name = t.as_str()?;
            (!name.is_empty()).then_some((i, name.trim_start_matches(['!', '^']), name.starts_with('!')))
        })
}
pub fn frames(v: &Value) -> Vec<&str> {
    std::iter::once(text(v, "asset"))
        .chain(text(v, "sequence").split_whitespace())
        .collect()
}
pub fn map_name(scene: &str, v: &Value) -> String {
    let prefix = match text(v, "layer") {
        "fond" => "back",
        "avant" => "front",
        _ => "map",
    };
    format!("{prefix}_{scene}")
}
pub fn path(v: &Value) -> Result<Vec<(i32, i32)>, String> {
    let points = text(v, "path")
        .split_whitespace()
        .map(|pair| {
            let (x, y) = pair.split_once(',')?;
            let (x, y) = (x.parse::<i32>().ok()?, y.parse::<i32>().ok()?);
            ((-16384..=16384).contains(&x) && (-16384..=16384).contains(&y)).then_some((x, y))
        })
        .collect::<Option<Vec<_>>>();
    points
        .filter(|p| (2..=32).contains(&p.len()))
        .ok_or_else(|| "Path2D · 2 à 32 points relatifs, exemple 0,0 64,0 64,32".into())
}
pub fn validate(p: &Value, nodes: &Value) -> Result<(), String> {
    let mut maps = std::collections::HashSet::new();
    let mut dialogs = 0;
    if nodes
        .as_object()
        .unwrap()
        .values()
        .filter(|v| v["type"] == "Camera2D")
        .count()
        > 1
    {
        return Err("Une seule Camera2D par scène".into());
    }

    for (n, v) in nodes.as_object().unwrap() {
        crate::animation::validate(p, v).map_err(|e| format!("{n} · {e}"))?;
        crate::sprites::check_node(p, n, v)?;
        match text(v, "type") {
            "TileMap" => {
                let layer = match text(v, "layer") {
                    "" | "terrain" => "terrain",
                    "fond" => "fond",
                    "avant" => "avant",
                    _ => return Err(format!("{n} · couche inconnue")),
                };
                if !maps.insert(layer) {
                    return Err(format!("{n} · une seule TileMap par couche ({layer})"));
                }
                if layer != "terrain"
                    && tiles(v).any(|(i, _, _)| v["tiles"][i].as_str().unwrap().starts_with(['!', '^']))
                {
                    return Err(format!("{n} · les collisions appartiennent à la couche terrain"));
                }
                if nodes
                    .as_object()
                    .unwrap()
                    .values()
                    .filter(|v| v["type"] == "TileMap")
                    .any(|other| custom(other) != custom(v))
                {
                    return Err(format!("{n} · redimensionner ensemble les couches de la carte"));
                }
                let size = custom(v);
                if (size.is_none() && (!v["columns"].is_null() || !v["rows"].is_null()))
                    || !v["tiles"].as_array().is_some_and(|t| {
                        size.map_or(matches!(t.len(), 150 | 300 | 600), |(w, h)| w * h == t.len())
                            && t.iter().all(Value::is_string)
                    })
                {
                    return Err(format!("{n} · carte incorrecte"));
                }
                if size.is_some_and(|s| s != (15, 10)) && camera(nodes).is_none() {
                    return Err(format!("{n} · ajouter une Camera2D pour parcourir la carte"));
                }
                if camera(nodes).is_none() && tiles(v).any(|(i, _, _)| i >= 150) {
                    return Err("Ajouter une Camera2D pour utiliser le deuxième écran".into());
                }
                if size.is_none() && !tall(nodes) && tiles(v).any(|(i, _, _)| i >= 300) {
                    return Err("Activer le suivi vertical de Camera2D pour les cases du bas".into());
                }
                for (_, a, _) in tiles(v) {
                    if p["sprite"][a].is_null() {
                        return Err(format!("{n} · tuile inconnue {a}"));
                    }
                }
            }
            "Path2D" => {
                path(v).map_err(|e| format!("{n} · {e}"))?;
            }
            "ChoiceMenu" | "DialogBox" => {
                dialogs += 1;
                if dialogs > 1 {
                    return Err("Un seul dialogue ou menu modal par scène".into());
                }
                let pages = text(v, "text").split('|').collect::<Vec<_>>();
                if pages.len() > 8
                    || pages.iter().any(|t| {
                        t.trim().is_empty() || t.len() > 26 || !t.bytes().all(|b| (32..=126).contains(&b))
                    })
                {
                    return Err(format!("{n} · 1 à 8 pages ASCII de 1 à 26 caractères séparées par |"));
                }
            }
            "Label" => {
                let t = text(v, "text");
                if t.is_empty() || t.len() > 26 || !t.bytes().all(|b| (32..=126).contains(&b)) {
                    return Err(format!("{n} · saisir 1 à 26 caractères ASCII"));
                }
            }
            "AnimatedSprite2D" | "Player2D" | "ActionHero2D" | "RpgParty" | "Platformer2D" => {
                if v["animation"].is_object() {
                    continue;
                }
                let sequence = frames(v);
                if sequence.len() > 16 {
                    return Err(format!("{n} · maximum 16 images"));
                }
                for a in sequence {
                    if p["sprite"][a].is_null() {
                        return Err(format!("{n} · image absente : {a}"));
                    }
                }
            }
            _ => (),
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests;

mod export;
pub(crate) use self::export::{emit, export, movement};
