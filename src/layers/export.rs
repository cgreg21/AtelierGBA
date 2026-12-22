use super::*;
/// Ajoute la police et les cartes des scènes aux fichiers à compiler.
pub fn export(p: &Value, files: &mut crate::project::Files) -> io::Result<()> {
    use crate::project::add;
    let Some(scenes) = p["scene"].as_object() else {
        return Ok(());
    };
    let common = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("vendor/butano/common");
    let font = "common_variable_8x8_font";
    for f in [
        format!("graphics/{font}.bmp"),
        format!("graphics/{font}.json"),
        "include/common_variable_8x8_sprite_font.h".into(),
    ] {
        let data = fs::read(common.join(&f))?;
        add(files, f, data)?;
    }
    for scene in scenes.keys() {
        let flat = crate::instances::expand(p, scene, false).map_err(io::Error::other)?;
        let nodes = &flat.nodes;
        for v in nodes.as_object().unwrap().values().filter(|v| v["type"] == "TileMap") {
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
                let origin = (height / 2 - size.1 * 8 + row * 16) * width + width / 2 - size.0 * 8 + col * 16;
                for y in 0..16 {
                    let start = origin + y * width;
                    pixels[start..start + 16].copy_from_slice(&a[y * 16..y * 16 + 16]);
                }
            }
            let bmp = bmp_rect(&pixels, width as u32, height as u32);
            add(files, format!("graphics/{item}.bmp"), bmp)?;
            let info = r#"{"type":"regular_bg","bpp_mode":"bpp_4"}"#;
            add(files, format!("graphics/{item}.json"), info)?;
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
            *init += &format!("static constexpr int path_{n}[][2]={{{coords}}};int waypoint_{n}=0;\n");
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
                *tick += &format!(
                    "n_{n}.update(); if(n_{n}.timeout){{index_{n}=(index_{n}+1)%{};switch(index_{n}){{",
                    list.len()
                );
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
            *init += &format!("Caption cap_{n}; static constexpr const char* pages_{n}[]={{{pages}}};\n");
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
            let rows = mask.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
            data += &format!("static constexpr unsigned walls_{n}[]={{{rows}}};\n");
            let bits = ledges.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
            data += &format!("static constexpr unsigned ledges_{n}[]={{{bits}}};\n");
            test += &format!("||n_{n}.blocked(n_{name},walls_{n},{cols},{height},ledges_{n},falling)");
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
#[test]
fn four_screens() {
    let mut p: Value = serde_json::from_str(include_str!("../../templates/ascension.json")).unwrap();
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
    let mut p: Value = serde_json::from_str(include_str!("../../templates/balises.json")).unwrap();
    let code = crate::project::code(&p).unwrap();
    assert!(code.contains("view_x>1808") && code.contains("view_y>864"));
    assert!(code.contains("walls_Hero,128,64"));
    p = crate::usages::rename(&p, "scene", "foret", "bois").unwrap().project;
    assert_eq!(p["scene"]["village"]["Bois"]["destination"], "bois");
    crate::project::code(&p).unwrap();
    p["scene"]["village"]["Bois"]["marker"] = "Absent".into();
    assert!(crate::project::code(&p).unwrap_err().contains("Marker2D"));
}
