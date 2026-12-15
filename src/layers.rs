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
    for (i, t) in v["tiles"]
        .as_array()
        .ok_or("Carte illisible")?
        .iter()
        .enumerate()
    {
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
            (!name.is_empty()).then_some((
                i,
                name.trim_start_matches(['!', '^']),
                name.starts_with('!'),
            ))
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
                    && tiles(v)
                        .any(|(i, _, _)| v["tiles"][i].as_str().unwrap().starts_with(['!', '^']))
                {
                    return Err(format!(
                        "{n} · les collisions appartiennent à la couche terrain"
                    ));
                }
                if nodes
                    .as_object()
                    .unwrap()
                    .values()
                    .filter(|v| v["type"] == "TileMap")
                    .any(|other| custom(other) != custom(v))
                {
                    return Err(format!(
                        "{n} · redimensionner ensemble les couches de la carte"
                    ));
                }
                let size = custom(v);
                if (size.is_none() && (!v["columns"].is_null() || !v["rows"].is_null()))
                    || !v["tiles"].as_array().is_some_and(|t| {
                        size.map_or(matches!(t.len(), 150 | 300 | 600), |(w, h)| {
                            w * h == t.len()
                        }) && t.iter().all(Value::is_string)
                    })
                {
                    return Err(format!("{n} · carte incorrecte"));
                }
                if size.is_some_and(|s| s != (15, 10)) && camera(nodes).is_none() {
                    return Err(format!(
                        "{n} · ajouter une Camera2D pour parcourir la carte"
                    ));
                }
                if camera(nodes).is_none() && tiles(v).any(|(i, _, _)| i >= 150) {
                    return Err("Ajouter une Camera2D pour utiliser le deuxième écran".into());
                }
                if size.is_none() && !tall(nodes) && tiles(v).any(|(i, _, _)| i >= 300) {
                    return Err(
                        "Activer le suivi vertical de Camera2D pour les cases du bas".into(),
                    );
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
                        t.trim().is_empty()
                            || t.len() > 26
                            || !t.bytes().all(|b| (32..=126).contains(&b))
                    })
                {
                    return Err(format!(
                        "{n} · 1 à 8 pages ASCII de 1 à 26 caractères séparées par |"
                    ));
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
pub fn export(p: &Value, dir: &str) -> io::Result<()> {
    let Some(scenes) = p["scene"].as_object() else {
        return Ok(());
    };
    let common = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("vendor/butano/common");
    let font = "common_variable_8x8_font";
    for ext in ["bmp", "json"] {
        let f = format!("graphics/{font}.{ext}");
        fs::copy(common.join(&f), format!("{dir}/{f}"))?;
    }
    let h = "include/common_variable_8x8_sprite_font.h";
    fs::copy(common.join(h), format!("{dir}/{h}"))?;
    for scene in scenes.keys() {
        let flat = crate::instances::expand(p, scene, false).map_err(io::Error::other)?;
        let nodes = &flat.nodes;
        for v in nodes
            .as_object()
            .unwrap()
            .values()
            .filter(|v| v["type"] == "TileMap")
        {
            let item = map_name(scene, v);
            let size = dimensions(nodes);
            let width = (size.0 * 16).next_multiple_of(256);
            let height = (size.1 * 16).next_multiple_of(256);
            let mut pixels = vec![0; width * height];
            let mut images = std::collections::HashMap::new();
            for (i, name, _) in tiles(v) {
                let a = images
                    .entry(name)
                    .or_insert_with(|| crate::sprites::image(&p["sprite"][name]));
                let a = &a
                    .as_ref()
                    .filter(|img| (img.w, img.h) == (16, 16))
                    .ok_or_else(|| io::Error::other(format!("Tuile de 16 × 16 requise · {name}")))?
                    .px;
                let (col, row) = xy(size, i);
                let origin = (height / 2 - size.1 * 8 + row * 16) * width + width / 2 - size.0 * 8
                    + col * 16;
                for y in 0..16 {
                    let start = origin + y * width;
                    pixels[start..start + 16].copy_from_slice(&a[y * 16..y * 16 + 16]);
                }
            }
            fs::write(
                format!("{dir}/graphics/{item}.bmp"),
                bmp_rect(&pixels, width as u32, height as u32),
            )?;
            fs::write(
                format!("{dir}/graphics/{item}.json"),
                r#"{"type":"regular_bg","bpp_mode":"bpp_4"}"#,
            )?;
        }
    }
    Ok(())
}
pub fn emit(
    scene: &str,
    n: &str,
    v: &Value,
    size: Size,
    init: &mut String,
    tick: &mut String,
    render: &mut String,
) {
    match text(v, "type") {
        "TileMap" => {
            let item = map_name(scene, v);
            *init += &format!("auto bg_{n}=bn::regular_bg_items::{item}.create_bg(0,0);\n");
            match text(v, "layer") {
                "fond" => *init += &format!("bg_{n}.set_priority(3);bg_{n}.set_z_order(10);\n"),
                "avant" => *init += &format!("bg_{n}.set_priority(2);\n"),
                _ => *init += &format!("bg_{n}.set_priority(3);\n"),
            }
            let cy = size.1 * 8 - 80;
            let center = size.0 * 8 - 120;
            *render += &format!(
                "bg_{n}.set_position(n_{n}.wx()+{center}-view_x,n_{n}.wy()+{cy}-view_y);bg_{n}.set_visible(n_{n}.shown());\n"
            );
        }
        "Path2D" => {
            let points = path(v).unwrap();
            let count = points.len();
            let coords = points
                .iter()
                .map(|(x, y)| format!("{{{x},{y}}}"))
                .collect::<Vec<_>>()
                .join(",");
            *init +=
                &format!("static constexpr int path_{n}[][2]={{{coords}}};int waypoint_{n}=0;\n");
            *tick+=&format!("if(n_{n}.running){{auto& pt=path_{n}[waypoint_{n}];if(n_{n}.approach(pt[0]+{},pt[1]+{},{}))waypoint_{n}=(waypoint_{n}+1)%{count};}}\n",v["x"],v["y"],v["speed"]);
        }
        "Platformer2D" | "Player2D" | "ActionHero2D" | "RpgParty" | "AnimatedSprite2D" => {
            if v["animation"].is_object() {
                crate::animation::emit(n, v, init, render);
                return;
            }
            let list = frames(v);
            if list.len() > 1 {
                *init += &format!("int index_{n}=0;\n");
                *tick+=&format!("n_{n}.update(); if(n_{n}.timeout){{index_{n}=(index_{n}+1)%{};switch(index_{n}){{",list.len());
                for (i, a) in list.iter().enumerate() {
                    *tick += &format!("case {i}:spr_{n}.set_item(bn::sprite_items::{a});break;")
                }
                *tick += "default:break;}}\n";
            }
        }
        "HealthBar" => {
            let max = v["hp"].as_i64().unwrap_or(3);
            *init += &format!("Caption cap_{n};n_{n}.value={max};\n");
            *render+=&format!("{{bn::string<16> meter;for(int i=0;i<10;++i)meter+=(n_{n}.value.integer()*10>i*{max})?'#':'-';cap_{n}.draw(n_{n},meter,false);}}\n");
        }
        "ChoiceMenu" | "DialogBox" => {
            let pages = text(v, "text")
                .split('|')
                .map(|s| serde_json::to_string(s).unwrap())
                .collect::<Vec<_>>()
                .join(",");
            *init += &format!(
                "Caption cap_{n}; static constexpr const char* pages_{n}[]={{{pages}}};\n"
            );
            *render += &format!("cap_{n}.draw(n_{n},pages_{n}[n_{n}.page],false);\n");
        }
        "Label" => {
            let t = serde_json::to_string(text(v, "text")).unwrap();
            *init += &format!("Caption cap_{n};\n");
            *render += &format!("cap_{n}.draw(n_{n},{t},{});\n", v["counter"] == true);
        }
        _ => (),
    }
}
pub fn movement(nodes: &Value, n: &str) -> String {
    let mut test = String::from("false");
    let mut data = String::new();
    let size = dimensions(nodes);
    let (cols, height) = size;
    let end = cols * 16 - 128;
    let stride = cols.div_ceil(32);
    for (name, v) in nodes.as_object().unwrap() {
        if v["type"] == "StaticBody2D" {
            test += &format!("||n_{n}.overlaps(n_{name})")
        }
        if v["type"] == "TileMap" && !matches!(text(v, "layer"), "fond" | "avant") {
            let mut mask = vec![0u32; height * stride];
            let mut ledges = vec![0u32; height * stride];
            for (i, _, solid) in tiles(v) {
                if v["tiles"][i].as_str().unwrap().starts_with('^') {
                    let (x, y) = xy(size, i);
                    ledges[y * stride + x / 32] |= 1 << (x % 32);
                }
                if solid {
                    let (x, y) = xy(size, i);
                    mask[y * stride + x / 32] |= 1 << (x % 32);
                }
            }
            let rows = mask
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(",");
            data += &format!("static constexpr unsigned walls_{n}[]={{{rows}}};\n");
            let bits = ledges
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(",");
            data += &format!("static constexpr unsigned ledges_{n}[]={{{bits}}};\n");
            test +=
                &format!("||n_{n}.blocked(n_{name},walls_{n},{cols},{height},ledges_{n},falling)");
        }
    }
    let platform = nodes[n]["type"] == "Platformer2D";
    let bottom = height * 16 - 88;
    let jump = nodes[n]["jump"].as_i64().unwrap_or(5).clamp(2, 8);
    if nodes[n]["type"] == "RpgParty" {
        let steps = nodes[n]["steps"].as_i64().unwrap_or(96);
        return format!("{data}{{auto x=n_{n}.x;auto y=n_{n}.y;n_{n}.control({},{end},false,{jump},{bottom},[&]([[maybe_unused]] bool falling){{return {test};}});if(x!=n_{n}.x||y!=n_{n}.y){{if(++n_{n}.elapsed>={steps}){{n_{n}.value=1;n_{n}.elapsed=0;}}}}}}\n",nodes[n]["speed"]);
    }
    format!(
        "{data}n_{n}.control({},{end},{platform},{jump},{bottom},[&]([[maybe_unused]] bool falling){{return {test};}});\n",
        nodes[n]["speed"]
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    fn demo() -> Value {
        serde_json::from_str(include_str!("../tests/atelier04.json")).unwrap()
    }
    #[test]
    fn map_and_animation() {
        let mut p = demo();
        let cpp = crate::project::code(&p).unwrap();
        for expected in [
            "blocked(n_Carte",
            "spr_Joueur.set_item",
            "cap_Score.draw",
            "fn_World_collecter()",
        ] {
            assert!(cpp.contains(expected))
        }
        p["scene"]["niveau"]["Carte"]["tiles"][0] = Value::from("!inconnu");
        assert!(crate::project::code(&p)
            .unwrap_err()
            .contains("tuile inconnue"));
    }
    #[test]
    fn functions() {
        let mut p = demo();
        p["script"]["depart"]=Value::from("extends Node2D\nvar somme = 0\nfunc compter():\n    for i in range(5):\n        somme += i\nfunc _ready():\n    compter()\n    if somme == 0:\n        pass\n    elif somme == 10:\n        $Score.value = somme\n    else:\n        $Score.hide()");
        let cpp = crate::project::code(&p).unwrap();
        assert!(cpp.contains("else if"));
        assert!(cpp.contains("loop_i<5"));
        p["script"]["depart"] =
            Value::from("func _ready():\n    for i in range(129):\n        pass");
        assert!(crate::project::code(&p).unwrap_err().contains("128"));
    }
}
#[test]
fn four_screens() {
    let mut p: Value = serde_json::from_str(include_str!("../templates/ascension.json")).unwrap();
    for i in 0..600 {
        let (x, y) = tile_xy(i);
        assert!(x < 30 && y < 20);
        assert_eq!(tile_index(x, y), i)
    }
    let code = crate::project::code(&p).unwrap();
    assert!(code.contains("pending_Cle_trouvee=true"));
    assert!(code.contains("if(event_Cle_trouvee)"));
    p["scene"]["tour"]["Camera"]["vertical"] = Value::from(false);
    assert!(crate::project::code(&p).unwrap_err().contains("vertical"));
    p["scene"]["tour"]["Camera"]["vertical"] = Value::from(true);
    p["script"]["cle"] = Value::from("func _ready():\n    invisible.emit()");
    assert!(crate::project::code(&p).is_err());
}

#[test]
fn resize_preserves_pages() {
    let mut v = crate::scene::node("TileMap", "World");
    v["tiles"] = serde_json::json!(vec![""; 600]);
    v["tiles"][tile_index(29, 19)] = "!bloc".into();
    resize(&mut v, (128, 64)).unwrap();
    assert_eq!(v["tiles"][19 * 128 + 29], "!bloc");
    let original = v.clone();
    assert!(resize(&mut v, (15, 10)).is_err());
    assert_eq!(original, v);
    resize(&mut v, (30, 20)).unwrap();
    assert_eq!(v["tiles"][tile_index(29, 19)], "!bloc");
}
#[test]
fn large_dimensions_and_links() {
    let mut p: Value = serde_json::from_str(include_str!("../templates/balises.json")).unwrap();
    let code = crate::project::code(&p).unwrap();
    assert!(code.contains("view_x>1808") && code.contains("view_y>864"));
    assert!(code.contains("walls_Hero,128,64"));
    p = crate::usages::rename(&p, "scene", "foret", "bois")
        .unwrap()
        .project;
    assert_eq!(p["scene"]["village"]["Bois"]["destination"], "bois");
    crate::project::code(&p).unwrap();
    p["scene"]["village"]["Bois"]["marker"] = "Absent".into();
    assert!(crate::project::code(&p).unwrap_err().contains("Marker2D"));
}
