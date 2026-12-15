use crate::project::{valid, GROUPS};
use serde_json::{json, Value};
pub const TYPES: [&str; 26] = [
    "Node2D",
    "ActionHero2D",
    "ActionEnemy2D",
    "RpgParty",
    "RpgBattle",
    "Player2D",
    "Platformer2D",
    "Camera2D",
    "Marker2D",
    "Portal2D",
    "Path2D",
    "Sprite2D",
    "Area2D",
    "Timer",
    "AudioPlayer",
    "MusicPlayer",
    "AnimatedSprite2D",
    "TileMap",
    "StaticBody2D",
    "Label",
    "DialogBox",
    "ChoiceMenu",
    "HealthBar",
    "Enemy2D",
    "Pickup2D",
    "Particles2D",
];
pub fn asset(kind: &str) -> Option<&'static str> {
    match kind {
        "Sprite2D" | "AnimatedSprite2D" | "Player2D" | "ActionHero2D" | "RpgParty"
        | "Platformer2D" | "Enemy2D" | "ActionEnemy2D" | "Pickup2D" | "Particles2D" => {
            Some("sprite")
        }
        "AudioPlayer" => Some("son"),
        "MusicPlayer" => Some("musique"),
        _ => None,
    }
}
pub fn node(kind: &str, parent: &str) -> Value {
    json!({"type":kind,"parent":parent,"asset":"","script":"","x":0,"y":0,"speed":2,"radius":8,"tiles":if kind=="TileMap"{vec!["";150]}else{vec![]},"sequence":"","text":"Score","counter":false,"frames":60,"visible":true})
}
pub fn empty() -> Value {
    json!({"World":node("Node2D","")})
}
pub fn id(n: &str) -> bool {
    n.len() <= 24
        && n.starts_with(|c: char| c.is_ascii_alphabetic())
        && n.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}
pub fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
pub fn order(nodes: &Value) -> Result<Vec<String>, String> {
    let map = nodes.as_object().ok_or("Arbre invalide")?;
    if map.is_empty() || map.len() > 64 {
        return Err("Une scène doit contenir de 1 à 64 nœuds".into());
    }
    let mut list = Vec::new();
    fn visit(parent: &str, map: &serde_json::Map<String, Value>, list: &mut Vec<String>) {
        for (n, v) in map {
            if text(v, "parent") == parent {
                list.push(n.clone());
                visit(n, map, list)
            }
        }
    }
    if map.keys().any(|n| !id(n)) {
        return Err("Nom de nœud invalide".into());
    }
    visit("", map, &mut list);
    if list.len() != map.len() || map.values().filter(|v| text(v, "parent") == "").count() != 1 {
        return Err("Parent absent, cycle ou plusieurs racines".into());
    }
    Ok(list)
}
pub fn validate(p: &Value) -> Result<(), String> {
    let scenes = p["scene"].as_object().ok_or("Scènes absentes")?;
    if !scenes.contains_key(text(p, "start")) {
        return Err("Scène initiale inconnue".into());
    }
    for (name, nodes) in scenes {
        if !valid(name) || GROUPS.iter().any(|(k, _, _)| !p[*k][name].is_null()) {
            return Err(format!("Nom de scène invalide : {name}"));
        }
        for n in order(nodes)? {
            let v = &nodes[&n];
            if !TYPES.contains(&text(v, "type"))
                || !v["visible"].is_boolean()
                || !v["parent"].is_string()
                || !v["asset"].is_string()
                || !v["script"].is_string()
            {
                return Err(format!("{name}/{n} : nœud incorrect"));
            }
            for (field, min, max) in fields(nodes) {
                if !v[field].as_i64().is_some_and(|x| (min..=max).contains(&x)) {
                    return Err(format!("{name}/{n} : vérifier {field}"));
                }
            }
        }
    }
    Ok(())
}
pub const FIELDS: [(&str, i64, i64); 5] = [
    ("x", -240, 360),
    ("y", -160, 240),
    ("speed", 1, 16),
    ("radius", 1, 120),
    ("frames", 1, 3600),
];
pub fn fields(nodes: &Value) -> [(&'static str, i64, i64); 5] {
    let mut ranges = FIELDS;
    let (w, h) = crate::layers::dimensions(nodes);
    ranges[0].2 = ranges[0].2.max(w as i64 * 16 - 120);
    ranges[1].2 = ranges[1].2.max(h as i64 * 16 - 80);
    ranges
}
/// Nombre de variables GBS copiées par F7 à chaque image, toutes scènes confondues.
pub const WATCHED: usize = 128;
/// Variables GBS suivies par F7 dans une scène : (nœud, variable), dans l’ordre
/// de la table du diagnostic. Partagé par le générateur et la lecture dans l’EDI.
pub fn watched(
    p: &Value,
    flat: &crate::instances::Flat,
    names: &[String],
) -> Vec<(String, String)> {
    let mut out = vec![];
    for n in names {
        let script = text(&flat.nodes[n], "script");
        if script.is_empty() {
            continue;
        }
        let src = flat
            .scripts
            .get(n)
            .map(String::as_str)
            .or_else(|| p["script"][script].as_str())
            .unwrap_or("");
        for v in crate::script::variable_names(src) {
            out.push((n.clone(), v));
        }
    }
    out.truncate(WATCHED);
    out
}
pub fn code(p: &Value) -> Result<String, String> {
    generate(p, false)
}
pub fn generate(p: &Value, debug: bool) -> Result<String, String> {
    validate(p)?;
    let mut cpp = include_str!("runtime.hpp").to_string();
    let mixer = if p["script"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.values())
        .any(|s| s.as_str().is_some_and(|s| s.contains("Audio.")))
    {
        cpp.push_str(include_str!("mixer.hpp"));
        "atelier_mixer.update();"
    } else {
        ""
    };
    if debug {
        cpp.push_str(include_str!("diagnostic.hpp"));
    }
    for n in p["sprite"].as_object().unwrap().keys() {
        cpp += &format!("#include \"bn_sprite_items_{n}.h\"\n");
    }
    // Arrival points and fades cost nothing in projects that do not use them.
    let changes = crate::script::scene_changes(p);
    let fades = changes.iter().any(|c| c.2);
    if changes.iter().any(|c| c.1.is_some()) {
        cpp += "int scene_arrival=-1;\n";
    }
    if fades {
        cpp += include_str!("fade.hpp");
    }
    let scenes = p["scene"].as_object().unwrap();
    let mut checkpoints = false;
    let mut layout = 2166136261u32;
    let mut cases = String::new();
    for (index, (scene, _)) in scenes.iter().enumerate() {
        let flat =
            crate::instances::expand(p, scene, true).map_err(|e| format!("{scene} · {e}"))?;
        let nodes = &flat.nodes;
        crate::layers::validate(p, nodes).map_err(|e| format!("{scene} · {e}"))?;
        for map in nodes
            .as_object()
            .unwrap()
            .values()
            .filter(|v| v["type"] == "TileMap")
        {
            cpp += &format!(
                "#include \"bn_regular_bg_items_{}.h\"\n",
                crate::layers::map_name(scene, map)
            );
        }
        let mut init = String::new();
        let mut ready = String::new();
        let mut tick = String::new();

        for event in crate::script::event_names(p, nodes).map_err(|e| format!("{scene} · {e}"))? {
            init += &format!(
                "bool pending_{event}=false; [[maybe_unused]] bool event_{event}=false;\n"
            );
            for i in 0..crate::script::event_args(p, nodes, &event).len() {
                init+=&format!("bn::fixed next_arg{i}_{event}=0; [[maybe_unused]] bn::fixed arg{i}_{event}=0;\n");
                tick += &format!("arg{i}_{event}=next_arg{i}_{event};\n");
            }
            tick += &format!("event_{event}=pending_{event};pending_{event}=false;\n");
            if debug {
                let value = if crate::script::event_args(p, nodes, &event).is_empty() {
                    "0".into()
                } else {
                    format!("arg0_{event}.integer()")
                };
                tick += &format!("if(event_{event})atelier_debug.trace(\"{event}\",{value});\n");
            }
        }
        let size = crate::layers::dimensions(nodes);
        let max_x = size.0 * 16 - 240;
        let max_y = size.1 * 16 - 160;
        let mut render = if let Some(camera) = crate::layers::camera(nodes) {
            format!("[[maybe_unused]] bn::fixed view_x=n_{camera}.wx(); if(view_x<0)view_x=0;if(view_x>{max_x})view_x={max_x};\n")
        } else {
            "[[maybe_unused]] bn::fixed view_x=0;\n".to_string()
        };
        let vertical = crate::layers::tall(nodes);
        if vertical {
            let c = crate::layers::camera(nodes).unwrap();
            render += &format!(
                "bn::fixed view_y=n_{c}.wy();if(view_y<0)view_y=0;if(view_y>{max_y})view_y={max_y};\n"
            );
        } else {
            render += "[[maybe_unused]] bn::fixed view_y=0;\n";
        }
        let names = order(nodes)?;
        for n in &names {
            let v = &nodes[n];
            let kind = text(v, "type");
            let a = text(v, "asset");
            let parent = text(v, "parent");
            if let Some(k) = asset(kind) {
                if p[k][a].is_null() {
                    return Err(format!("{scene}/{n} · choisir une ressource {k}"));
                }
            }
            let ptr = if parent.is_empty() {
                "nullptr".into()
            } else {
                format!("&n_{parent}")
            };
            init += &format!(
                "[[maybe_unused]] Node n_{n}{{{ptr},{},{},{},{},{}}};\n",
                v["x"], v["y"], v["visible"], v["radius"], v["frames"]
            );
            if matches!(
                kind,
                "Player2D" | "ActionHero2D" | "RpgParty" | "Platformer2D"
            ) {
                tick += &crate::layers::movement(nodes, n);
            }
            if kind == "Timer" {
                tick += &format!("n_{n}.update();\n");
            }
            crate::layers::emit(scene, n, v, size, &mut init, &mut tick, &mut render);
            if matches!(
                kind,
                "Platformer2D"
                    | "Player2D"
                    | "ActionHero2D"
                    | "RpgParty"
                    | "Sprite2D"
                    | "AnimatedSprite2D"
                    | "Enemy2D"
                    | "ActionEnemy2D"
                    | "Pickup2D"
            ) {
                let l = crate::sprites::image(&p["sprite"][a])
                    .map_or(crate::sprites::layout(16, 16), |img| {
                        crate::sprites::layout(img.w, img.h)
                    });
                init += &format!(
                    "Pieces<{}> spr_{n}(bn::sprite_items::{a},{},{},{});\n",
                    l.count(),
                    l.cols,
                    l.pw,
                    l.ph
                );
                render +=
                    &format!("spr_{n}.place(n_{n}.wx()-view_x,n_{n}.wy()-view_y,n_{n}.shown());\n");
            }
        }
        crate::gameplay::emit(p, nodes, &mut init, &mut tick, &mut render)
            .map_err(|e| format!("{scene} · {e}"))?;
        for n in &names {
            let script = text(&nodes[n], "script");
            if script.is_empty() {
                continue;
            }
            let src = p["script"][script]
                .as_str()
                .ok_or(format!("{scene}/{n} · script {script} introuvable"))?;
            let src = flat.scripts.get(n).map(String::as_str).unwrap_or(src);
            let (decl, start, step) = crate::script::compile_mode(p, nodes, n, src, debug)
                .map_err(|e| format!("{scene}/{n} · {script}.gbs · {e}"))?;
            checkpoints |= [&decl, &start, &step]
                .iter()
                .any(|part| part.contains("save_request="));
            init += &decl;
            ready += &start;
            tick += &step;
        }
        for n in names.iter().filter(|n| nodes[*n]["type"] == "Portal2D") {
            let v = &nodes[n];
            let hero = names
                .iter()
                .find(|h| crate::gameplay::player(&nodes[*h]))
                .ok_or_else(|| format!("{scene}/{n} · joueur absent"))?;
            let dest = text(v, "destination");
            let marker = text(v, "marker");
            let target = scenes
                .keys()
                .position(|k| k == dest)
                .ok_or_else(|| format!("{scene}/{n} · scène de destination absente"))?;
            if p["scene"][dest][marker]["type"] != "Marker2D" {
                return Err(format!("{scene}/{n} · Marker2D absent dans {dest}"));
            }
            let point = crate::script::arrival_index(p, dest, marker)
                .map_err(|e| format!("{scene}/{n} · {e}"))?;
            let fade = if v["fade"] == true {
                "scene_fade=true;"
            } else {
                ""
            };
            // Re-arm only after leaving the portal, including on arrival.
            init += &format!("bool armed_{n}=false;\n");
            tick+=&format!("if(!n_{hero}.overlaps(n_{n})){{armed_{n}=true;}}else if(armed_{n} && next<0){{next={target};scene_arrival={point};{fade}}}\n");
        }
        if debug {
            for (i, (n, v)) in watched(p, &flat, &names).iter().enumerate() {
                render += &format!("atelier_debug.watch({i},v_{n}_{v});\n");
            }
            for n in &names {
                let v = &nodes[n];
                if matches!(
                    text(v, "type"),
                    "Player2D"
                        | "ActionHero2D"
                        | "RpgParty"
                        | "Platformer2D"
                        | "Enemy2D"
                        | "ActionEnemy2D"
                        | "Pickup2D"
                        | "Area2D"
                        | "Portal2D"
                        | "StaticBody2D"
                ) {
                    render += &format!("atelier_debug.bounds(n_{n},view_x,view_y);\n");
                }
                render += &format!("atelier_debug.place(n_{n});\n");
                if crate::gameplay::player(v) {
                    tick+=&format!("if(n_{n}.picked)atelier_debug.trace(\"{n}.score\",n_{n}.score);\nif(n_{n}.hurt)atelier_debug.trace(\"{n}.vie\",n_{n}.health);\n");
                }
                if v["type"] == "Pickup2D" {
                    tick += &format!(
                        "if(n_{n}.collected)atelier_debug.trace(\"{n}.collecte\",{});\n",
                        v["points"].as_i64().unwrap_or(1)
                    );
                }
            }
        }
        if let Some(menu) = names.iter().find(|n| nodes[*n]["type"] == "ChoiceMenu") {
            let count = text(&nodes[menu], "text").split('|').count();
            tick=format!("if(n_{menu}.shown()){{auto& m=n_{menu};if(bn::keypad::up_pressed()||bn::keypad::left_pressed())m.page=(m.page+{count}-1)%{count};if(bn::keypad::down_pressed()||bn::keypad::right_pressed())m.page=(m.page+1)%{count};m.value=m.page;if(bn::keypad::a_pressed()){{m.visible=false;m.finished=true;}}}}else{{{tick}n_{menu}.finished=false;}}\n");
        }
        if let Some(dialog) = names.iter().find(|n| nodes[*n]["type"] == "DialogBox") {
            let count = text(&nodes[dialog], "text").split('|').count();
            tick=format!("if(n_{dialog}.shown()){{if(bn::keypad::a_pressed()){{cap_{dialog}.letters.clear();if(++n_{dialog}.page>={count}){{n_{dialog}.page=0;n_{dialog}.visible=false;n_{dialog}.finished=true;}}}}}}else{{{tick}n_{dialog}.finished=false;}}\n");
        }
        if debug {
            tick.insert_str(0, &format!("atelier_debug.begin({index});\n"));
        }
        let mut save = String::new();
        let mut restore = String::new();
        let mut score = "0".to_string();
        let mut bits = ["0u".to_string(), "0u".to_string()];
        let stable_scene = nodes[&names[0]]["save_scene"].as_str().unwrap_or(scene);
        for byte in format!("/{stable_scene}/").bytes() {
            layout = (layout ^ byte as u32).wrapping_mul(16777619);
        }
        for (i, n) in names.iter().enumerate() {
            let kind = text(&nodes[n], "type");
            let stable_name = nodes[n]["save_id"].as_str().unwrap_or(n);
            for byte in format!("{stable_name}:{kind};").bytes() {
                layout = (layout ^ byte as u32).wrapping_mul(16777619);
            }
            if kind == "Pickup2D" {
                let bank = i / 32;
                let mask = 1u32 << (i % 32);
                restore += &format!(
                    "if(progress.levels[{index}][{bank}] & {mask}u)n_{n}.visible=false;\n"
                );
                bits[bank] += &format!("|(n_{n}.taken?{mask}u:0u)");
            }
            if crate::gameplay::player(&nodes[n]) && score == "0" {
                score = format!("n_{n}.score");
                restore += &format!("{score}=int(progress.levels[{index}][2]);\n");
            }
        }
        let raw = &p["scene"][scene];
        let player = order(raw)?
            .into_iter()
            .find(|n| crate::gameplay::player(&raw[n]));
        let mut arrivals = String::new();
        let mut placed = vec![];
        for (_, marker, _) in changes.iter().filter(|c| c.0 == *scene) {
            let (Some(marker), Some(hero)) = (marker, &player) else {
                continue;
            };
            let Ok(k) = crate::script::arrival_index(p, scene, marker) else {
                continue;
            };
            if !placed.contains(&k) && !nodes[marker].is_null() {
                placed.push(k);
                arrivals += &format!("case {k}:n_{hero}.x+=n_{marker}.wx()-n_{hero}.wx();n_{hero}.y+=n_{marker}.wy()-n_{hero}.wy();break;");
            }
        }
        if !arrivals.is_empty() {
            init += &format!("if(scene_arrival>=0){{switch(scene_arrival){{{arrivals}default:break;}}scene_arrival=-1;}}\n");
        }
        let (fade_in, fade_out) = if fades {
            ("atelier_fade_step();", "atelier_fade_out();")
        } else {
            ("", "")
        };
        if index < 32 {
            init += &restore;
            save=format!("if(save_request)checkpoint({index},progress.levels[{index}][0]|{},progress.levels[{index}][1]|{},{score});\n",bits[0],bits[1]);
        }
        cpp+=&format!("int scene_{scene}(){{\nint next=-1;\n{init}{ready}while(next<0){{\n{tick}{save}{render}{mixer}{fade_in}bn::core::update();\n}}{fade_out}return next;\n}}\n");
        cases += &format!("case {index}: current=scene_{scene}();break;\n");
    }
    let start = scenes.keys().position(|k| k == text(p, "start")).unwrap();
    if scenes.len() > 32 && checkpoints {
        return Err("Sauvegarde limitée à 32 scènes".into());
    }
    let boot = if checkpoints && p["_isolated_scene"] != true {
        format!("resume_game({layout}u,{start})")
    } else {
        format!("(writable=false,{start})")
    };
    Ok(format!("{cpp}int main(){{bn::core::init();int current={boot};while(true){{switch(current){{{cases}default: current={start};break;}}bn::music::stop();}}}}"))
}
#[cfg(test)]
mod tests {
    use super::*;
    fn demo() -> Value {
        serde_json::from_str(include_str!("../tests/scenes.json")).unwrap()
    }
    #[test]
    fn hierarchy() {
        let mut p = demo();
        assert!(code(&p).unwrap().contains("&n_Bonus"));
        p["scene"]["niveau"]["Bonus"]["parent"] = json!("Etoile");
        assert!(validate(&p).is_err());
    }
    #[test]
    fn diagnostics() {
        let mut p = demo();
        for bad in [
            "$Absent.hide()",
            "change_scene(\"absent\")",
            "$Joueur.visible = 2",
            "$Joueur.play()",
        ] {
            p["script"]["depart"] = json!(format!("func _ready():\n    {bad}"));
            assert!(code(&p).unwrap_err().contains("ligne 2"));
        }
    }
    #[test]
    fn arrivals_and_fades() {
        for template in [
            include_str!("../templates/relais.json"),
            include_str!("../templates/sommet.json"),
            include_str!("../templates/aventure.json"),
        ] {
            let p: Value = serde_json::from_str(template).unwrap();
            let cpp = code(&p).unwrap();
            assert!(!cpp.contains("scene_arrival") && !cpp.contains("atelier_fade"));
        }
        let mut p: Value = serde_json::from_str(include_str!("../templates/relais.json")).unwrap();
        let course = p["script"]["course"].as_str().unwrap().replace(
            "change_scene(\"vallee\")",
            "fade_to_scene(\"vallee\", \"Drapeau\")",
        );
        p["script"]["course"] = json!(course);
        let cpp = code(&p).unwrap();
        let k = crate::script::arrival_index(&p, "vallee", "Drapeau").unwrap();
        assert!(cpp.contains(&format!("next=2;scene_arrival={k};scene_fade=true;")));
        assert!(cpp.contains(&format!("case {k}:n_Hero.x+=n_Drapeau.wx()-n_Hero.wx();")));
        assert!(cpp
            .contains("atelier_fade_step();bn::core::update();\n}atelier_fade_out();return next;"));
        assert_eq!(cpp.matches("scene_arrival=-1;}").count(), 1);
        for (bad, message) in [
            (
                "change_scene(\"vallee\", \"Absent\")",
                "point d’arrivée absent · vallee/Absent",
            ),
            (
                "change_scene(\"bravo\", \"Robot\")",
                "bravo · aucun Player2D",
            ),
            ("fade_to_scene(\"nulle\")", "scène absente · nulle"),
            ("change_scene(vallee)", "entre guillemets"),
        ] {
            p["script"]["course"] =
                json!(course.replace("fade_to_scene(\"vallee\", \"Drapeau\")", bad));
            let e = code(&p).unwrap_err();
            assert!(e.contains(message) && e.contains("ligne"), "{bad} · {e}");
        }
    }
    #[test]
    fn movement() {
        let mut p = demo();
        p["script"]["depart"]=json!("extends Node2D\nvar speed = 42\nfunc _process(delta):\n    if Input.is_action_pressed(\"droite\") and $Joueur.visible:\n        $Joueur.position.x += speed * delta\n    else:\n        $Joueur.hide()");
        assert!(code(&p).unwrap().contains("v_World_speed *"));
    }
}
