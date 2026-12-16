//! Palettes de tuiles et terrains à quatre ou huit voisins. Les cartes restent des
//! sprites ordinaires : le résultat peint est directement compilable sur GBA.
use serde_json::{json, Value};

pub fn validate(p: &Value, set: &Value) -> Result<(), String> {
    if !set["terrains"].is_object() || set.get("terrain").is_some() {
        return Err("Format de terrain incorrect".into());
    }
    let tiles = set["tiles"].as_array().ok_or("Tileset sans tuiles")?;
    if tiles.is_empty() {
        return Err("Tileset vide".into());
    }
    for t in tiles {
        if !t
            .as_str()
            .is_some_and(|s| crate::sprites::image(&p["sprite"][s]).is_some_and(|i| (i.w, i.h) == (16, 16)))
        {
            return Err(format!("Tuile absente ou différente de 16 × 16 : {t}"));
        }
    }
    let mut used = std::collections::HashSet::new();
    for (_, terrain) in terrains(set) {
        let masks = terrain.as_array().ok_or("Terrain invalide")?;
        if !matches!(masks.len(), 16 | 47) || masks.iter().any(|t| !tiles.contains(t)) {
            return Err("Associer les 16 ou 47 raccords aux tuiles de ce tileset".into());
        }
        if masks.iter().any(|t| used.contains(t.as_str().unwrap())) {
            return Err("Une tuile ne peut appartenir à deux terrains différents".into());
        }
        used.extend(masks.iter().filter_map(Value::as_str));
    }
    Ok(())
}

pub fn create(p: &mut Value, name: &str, tiles: &[String], terrain: bool) -> Result<(), String> {
    if !p["tilesets"][name].is_null() {
        return Err("Ce tileset existe déjà".into());
    }
    let mut set = json!({"tiles":tiles,"terrains":{}});
    if terrain {
        set["terrains"]["Principal"] = json!(tiles);
    }
    validate(p, &set)?;
    p["tilesets"][name] = set;
    Ok(())
}

pub fn terrains(set: &Value) -> impl Iterator<Item = (&str, &Value)> {
    set["terrains"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(k, v)| (k.as_str(), v))
}

// Un coin ne compte que lorsque les deux côtés adjacents sont reliés.
fn canonical(mut bits: usize) -> usize {
    for (i, sides) in [3, 6, 12, 9].into_iter().enumerate() {
        if bits & sides != sides {
            bits &= !(16 << i);
        }
    }
    bits
}

pub fn patterns() -> &'static [usize] {
    static TABLE: std::sync::OnceLock<Vec<usize>> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| (0..256).filter(|&m| canonical(m) == m).collect())
}

pub fn connect(map: &mut [Value], size: (usize, usize), at: (usize, usize), masks: &[Value]) {
    if !matches!(masks.len(), 16 | 47) {
        return;
    }
    let belongs = |s: &str| {
        masks
            .iter()
            .any(|t| t.as_str() == Some(s.trim_start_matches(['!', '^'])))
    };
    let neighbours = |(x, y): (usize, usize)| {
        [
            (x, y.wrapping_sub(1)),
            (x + 1, y),
            (x, y + 1),
            (x.wrapping_sub(1), y),
            (x + 1, y.wrapping_sub(1)),
            (x + 1, y + 1),
            (x.wrapping_sub(1), y + 1),
            (x.wrapping_sub(1), y.wrapping_sub(1)),
        ]
    };
    let count = if masks.len() == 47 { 8 } else { 4 };
    let inside = |(x, y): (usize, usize)| x < size.0 && y < size.1;
    for cell in std::iter::once(at)
        .chain(neighbours(at).into_iter().take(count))
        .filter(|&c| inside(c))
    {
        let index = crate::layers::index(size, cell.0, cell.1);
        let Some(s) = map.get(index).and_then(Value::as_str).filter(|s| belongs(s)) else {
            continue;
        };
        let prefix = &s[..s.len() - s.trim_start_matches(['!', '^']).len()];
        let mut mask = 0;
        for (i, c) in neighbours(cell).into_iter().take(count).enumerate() {
            if inside(c)
                && map
                    .get(crate::layers::index(size, c.0, c.1))
                    .and_then(Value::as_str)
                    .is_some_and(belongs)
            {
                mask |= 1 << i;
            }
        }
        let mask = patterns().binary_search(&canonical(mask)).unwrap();
        map[index] = format!("{prefix}{}", masks[mask].as_str().unwrap_or("")).into();
    }
}

pub fn mask_label(mask: usize) -> String {
    let directions = ["N", "E", "S", "O", "NE", "SE", "SO", "NO"]
        .into_iter()
        .enumerate()
        .filter_map(|(i, s)| (mask & (1 << i) != 0).then_some(s))
        .collect::<Vec<_>>();
    format!(
        "{mask:02} · {}",
        if directions.is_empty() {
            "Isolé".into()
        } else {
            directions.join(" + ")
        }
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::import::{prepare, Output};
    use crate::sheet::{cut, Grid, Rgba};

    #[test]
    fn corners_require_both_sides() {
        assert_eq!(patterns().len(), 47);
        let masks = (0..47).map(|i| Value::from(format!("t{i}"))).collect::<Vec<_>>();
        let mut map = vec![Value::from(""); 150];
        map[16] = "!t0".into();
        map[2] = "t0".into();
        connect(&mut map, (15, 10), (2, 0), &masks);
        assert_eq!(map[16], "!t0");
        map[1] = "t0".into();
        map[17] = "t0".into();
        connect(&mut map, (15, 10), (2, 0), &masks);
        assert_eq!(map[16], "!t16");
        map[2] = "".into();
        connect(&mut map, (15, 10), (2, 0), &masks);
        assert_eq!(map[16], "!t3");
    }

    #[test]
    fn sheet_animation_terrain_roundtrip() {
        let mut p: Value = serde_json::from_str(include_str!("../../templates/relais.json")).unwrap();
        let scene = p["start"].as_str().unwrap().to_owned();
        let root = p["scene"][&scene].as_object().unwrap().keys().next().unwrap().clone();
        p["scene"][&scene]["Acteur"] = crate::scene::node("Sprite2D", &root);
        let img = Rgba {
            w: 64,
            h: 64,
            px: vec![[255, 0, 0, 255]; 4096],
        };
        let cells = cut(
            &img,
            &Grid {
                w: 16,
                h: 16,
                x: 0,
                y: 0,
                gap_x: 0,
                gap_y: 0,
            },
        )
        .unwrap();
        let refs = cells.iter().collect::<Vec<_>>();
        let (p, _) = prepare(
            &p,
            "course",
            &refs[..3],
            "Planches/course",
            Output::Animation {
                scene: &scene,
                node: "Acteur",
                clip: "run",
                fps: 12,
                repeat: true,
            },
        )
        .unwrap();
        let clip = &p["scene"][&scene]["Acteur"]["animation"]["clips"]["run"];
        assert_eq!(crate::animation::frame(clip, 15), Some("course_1"));
        assert_eq!(crate::animation::frame(clip, 6), Some("course_2"));
        assert!(prepare(
            &p,
            "route",
            &refs[..15],
            "",
            Output::Tileset {
                target: None,
                terrain: true
            }
        )
        .is_err());
        assert!(p["sprite"]["route_1"].is_null());
        let (p, _) = prepare(
            &p,
            "route",
            &refs,
            "",
            Output::Tileset {
                target: None,
                terrain: true,
            },
        )
        .unwrap();
        assert!(crate::usages::remove(&p, "sprite", "route_1", None).is_err());
        let p = crate::usages::rename(&p, "sprite", "route_1", "isole").unwrap().project;
        let mut p = p;
        p["tilesets"]["route"]["tiles"]
            .as_array_mut()
            .unwrap()
            .push(json!("course_1"));
        p["tilesets"]["route"]["terrains"]["Sable"] = json!(vec!["course_1"; 47]);
        validate(&p, &p["tilesets"]["route"]).unwrap();
        assert!(crate::usages::remove(&p, "sprite", "course_1", Some("isole")).is_err());
        let p = crate::usages::rename(&p, "sprite", "course_1", "sable")
            .unwrap()
            .project;
        assert_eq!(p["tilesets"]["route"]["terrains"]["Sable"][46], "sable");
        let dir = std::env::temp_dir().join(format!("atelier-terrain-{}", std::process::id()));
        crate::disk::create(&dir, &p).unwrap();
        let back = crate::disk::load(&dir).unwrap();
        std::fs::remove_dir_all(dir).unwrap();
        assert_eq!(back, p);
        let masks = back["tilesets"]["route"]["terrains"]["Principal"].as_array().unwrap();
        assert_eq!(masks[0], "isole");
        let mut map = vec![Value::from(""); 300];
        let left = crate::layers::index((30, 10), 14, 1);
        let right = crate::layers::index((30, 10), 15, 1);
        map[left] = "^isole".into();
        map[right] = "!isole".into();
        connect(&mut map, (30, 10), (15, 1), masks);
        assert_eq!(map[left], "^route_3");
        assert_eq!(map[right], "!route_9");
        map[left] = "".into();
        connect(&mut map, (30, 10), (14, 1), masks);
        assert_eq!(map[right], "!isole");
    }
}
