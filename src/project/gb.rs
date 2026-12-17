//! Génération Game Boy monochrome pour GBDK-2020 : les sprites 8 × 8 de la scène
//! de départ et des scripts simples. Un script ne peut lire ni écrire que les
//! positions et la visibilité des sprites, avec des entiers. Le reste est refusé.
use super::*;
use crate::sprites::Image;
use serde_json::Map;
use std::collections::HashMap;
use std::path::Path;

/// Nombre maximal de sprites matériels de la Game Boy.
const OAM: usize = 40;

/// Écrit `main.c` et le Makefile GBDK dans `dir`. La ROM porte le nom du dossier.
pub fn ecrire(dir: &str, cpp: &str) -> io::Result<()> {
    let name = Path::new(dir)
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| io::Error::other("Dossier de compilation invalide"))?;
    fs::create_dir_all(dir)?;
    fs::write(format!("{dir}/main.c"), cpp)?;
    let make = format!(
        "NAME := {name}\n\nall: $(NAME).gb\n\n$(NAME).gb: main.c\n\tlcc -o $@ main.c\n\nclean:\n\trm -f $(NAME).gb\n"
    );
    fs::write(format!("{dir}/Makefile"), make)?;
    Ok(())
}

/// Teinte 1 à 3 d’un indice de palette, par luminance. L’indice 0 est transparent.
fn shade(index: u8) -> u8 {
    let rgb = COLORS[index as usize];
    let (r, g, b) = ((rgb >> 16) & 255, (rgb >> 8) & 255, rgb & 255);
    match (r * 299 + g * 587 + b * 114) / 1000 {
        0..=84 => 3,
        85..=169 => 2,
        _ => 1,
    }
}

/// Une tuile 8 × 8 au format 2 bpp : deux octets par ligne, bit de poids faible d’abord.
fn tile(img: &Image) -> Vec<u8> {
    let mut out = Vec::with_capacity(16);
    for y in 0..8 {
        let (mut lo, mut hi) = (0u8, 0u8);
        for x in 0..8 {
            let i = img.at(x, y);
            let c = if i == 0 { 0 } else { shade(i) };
            lo |= (c & 1) << (7 - x);
            hi |= (c >> 1) << (7 - x);
        }
        out.push(lo);
        out.push(hi);
    }
    out
}

/// Position absolue et visibilité d’un nœud : somme des positions des ancêtres.
fn absolute(nodes: &Map<String, Value>, name: &str) -> Result<(i64, i64, bool), String> {
    let (mut x, mut y, mut visible) = (0, 0, true);
    let mut current = name.to_string();
    for _ in 0..nodes.len() {
        let v = nodes.get(&current).ok_or_else(|| format!("{current} · parent absent"))?;
        x += v["x"].as_i64().ok_or_else(|| format!("{current} · position X invalide"))?;
        y += v["y"].as_i64().ok_or_else(|| format!("{current} · position Y invalide"))?;
        visible &= v["visible"] != false;
        match v["parent"].as_str().filter(|p| !p.is_empty()) {
            Some(parent) => current = parent.to_string(),
            None => return Ok((x, y, visible)),
        }
    }
    Err(format!("{name} · cycle dans la hiérarchie"))
}

/// Une instruction de script en C : `$Nom.x += 2` devient `atelier_x[3] += 2;`.
fn statement(stmt: &str, owner: &str, slots: &HashMap<&str, usize>, nodes: &Map<String, Value>) -> Result<String, String> {
    let unsupported = || format!("« {stmt} » n’est pas pris en charge par la Game Boy");
    let (target, rest) = stmt.split_once('.').ok_or_else(unsupported)?;
    let name = match target {
        "self" => owner,
        t => t.strip_prefix('$').filter(|n| !n.is_empty()).ok_or_else(unsupported)?,
    };
    let slot = match slots.get(name) {
        Some(i) => *i,
        None if nodes.contains_key(name) => return Err(format!("{name} n’est pas un sprite : seuls les sprites bougent")),
        None => return Err(format!("nœud {name} introuvable")),
    };
    let words: Vec<&str> = rest.split_whitespace().collect();
    let (prop, op, value) = match words.as_slice() {
        [p, o, v] => (*p, *o, *v),
        _ => return Err("affectation attendue avec espaces, par exemple $Nom.x = 10".into()),
    };
    match (prop, op, value) {
        ("x" | "y", "=" | "+=" | "-=", v) => {
            let n: i16 = v.parse().map_err(|_| format!("entier attendu : {v}"))?;
            let var = if prop == "x" { "atelier_x" } else { "atelier_y" };
            Ok(format!("{var}[{slot}] {op} {n};"))
        }
        ("visible", "=", "true") => Ok(format!("atelier_v[{slot}] = 1;")),
        ("visible", "=", "false") => Ok(format!("atelier_v[{slot}] = 0;")),
        _ => Err(format!("« {prop} {op} {value} » n’est pas pris en charge par la Game Boy")),
    }
}

/// Corps de `_ready` et de `_process`, assemblés depuis les scripts des nœuds.
fn bodies(p: &Value, nodes: &Map<String, Value>, slots: &HashMap<&str, usize>) -> Result<(String, String), String> {
    let (mut ready, mut process) = (String::new(), String::new());
    for (name, v) in nodes {
        let script = v["script"].as_str().unwrap_or("");
        if script.is_empty() {
            continue;
        }
        let text = p["script"][script]
            .as_str()
            .ok_or_else(|| format!("{name} · script {script} introuvable"))?;
        // None : hors fonction ; Some(true) : _ready ; Some(false) : _process.
        let mut func: Option<bool> = None;
        for (no, raw) in text.lines().enumerate() {
            let line = raw.split('#').next().unwrap_or("").trim_end();
            if line.trim().is_empty() {
                continue;
            }
            let at = format!("{name} · {script} ligne {}", no + 1);
            if !line.starts_with(|c: char| c == ' ' || c == '\t') {
                let head = line.trim();
                let fname = head.strip_prefix("func ").and_then(|h| h.split('(').next()).map(str::trim);
                func = match fname {
                    Some("_ready") if head.ends_with(':') => Some(true),
                    Some("_process") if head.ends_with(':') => Some(false),
                    _ => return Err(format!("{at} · seules les fonctions _ready et _process sont prises en charge")),
                };
                continue;
            }
            let in_ready = func.ok_or_else(|| format!("{at} · instruction hors fonction"))?;
            let c = statement(line.trim(), name, slots, nodes).map_err(|e| format!("{at} · {e}"))?;
            let out = if in_ready { &mut ready } else { &mut process };
            out.push_str("    ");
            out.push_str(&c);
            out.push('\n');
        }
    }
    Ok((ready, process))
}

/// Liste d’initialisation C ; « 0 » si vide, pour que le tableau existe.
fn list(items: Vec<String>) -> String {
    if items.is_empty() {
        "0".to_string()
    } else {
        items.join(", ")
    }
}

/// Code C de GBDK pour la scène de départ de `p`.
pub fn code(p: &Value) -> Result<String, String> {
    validate(p)?;
    let start = p["start"].as_str().ok_or("Scène de départ absente")?;
    let flat = crate::instances::expand(p, start, true)?;
    let nodes = flat.nodes.as_object().ok_or("Scène invalide")?;
    // Un emplacement OAM par sprite : tuile, position de départ et visibilité.
    let mut tiles: Vec<&str> = vec![];
    let mut slots: HashMap<&str, usize> = HashMap::new();
    let mut init: Vec<(usize, i64, i64, bool)> = vec![];
    for (name, v) in nodes {
        match v["type"].as_str().unwrap_or("") {
            "Node2D" if v["asset"].as_str().unwrap_or("").is_empty() => continue,
            "Sprite2D" => {}
            kind => return Err(format!("{name} · type {kind} non pris en charge par la Game Boy")),
        }
        let asset = v["asset"].as_str().unwrap_or("");
        let img = crate::sprites::image(&p["sprite"][asset]).ok_or_else(|| format!("{name} · choisir un sprite"))?;
        if (img.w, img.h) != (8, 8) {
            return Err(format!("{name} · la Game Boy n’accepte que les sprites de 8 × 8 pour l’instant"));
        }
        let (x, y, visible) = absolute(nodes, name)?;
        if !(-256..=256).contains(&x) || !(-256..=256).contains(&y) {
            return Err(format!("{name} · position {x}, {y} hors de la zone prise en charge"));
        }
        if init.len() == OAM {
            return Err(format!("plus de {OAM} sprites · la Game Boy en accepte {OAM} au plus"));
        }
        let index = match tiles.iter().position(|s| *s == asset) {
            Some(i) => i,
            None => {
                tiles.push(asset);
                tiles.len() - 1
            }
        };
        slots.insert(name.as_str(), init.len());
        init.push((index, x, y, visible));
    }
    let (ready, process) = bodies(p, nodes, &slots)?;
    let mut data = vec![];
    for s in &tiles {
        let img = crate::sprites::image(&p["sprite"][*s]).ok_or_else(|| format!("{s} · sprite invalide"))?;
        data.extend(tile(&img));
    }
    let bytes = if data.is_empty() {
        "0".to_string()
    } else {
        data.chunks(16)
            .map(|row| row.iter().map(|b| format!("0x{b:02x}")).collect::<Vec<_>>().join(", "))
            .collect::<Vec<_>>()
            .join(",\n    ")
    };
    let n = init.len();
    // Au moins un élément : un tableau vide n’est pas du C valide.
    let size = n.max(1);
    let xs = list(init.iter().map(|s| s.1.to_string()).collect());
    let ys = list(init.iter().map(|s| s.2.to_string()).collect());
    let vs = list(init.iter().map(|s| (s.3 as u8).to_string()).collect());
    let ts = list(init.iter().map(|s| s.0.to_string()).collect());
    let mut c = String::from(
        "#include <gb/gb.h>\n\n// Généré par Atelier GBA. Les modifications manuelles sont écrasées à l’export.\n",
    );
    c += &format!("const unsigned char atelier_tiles[] = {{\n    {bytes}\n}};\n\n");
    c += &format!("static INT16 atelier_x[{size}] = {{{xs}}};\n");
    c += &format!("static INT16 atelier_y[{size}] = {{{ys}}};\n");
    c += &format!("static UINT8 atelier_v[{size}] = {{{vs}}};\n");
    c += &format!("static UINT8 atelier_tile[{size}] = {{{ts}}};\n\n");
    c += &format!("static void atelier_ready(void) {{\n{ready}}}\n\n");
    c += &format!("static void atelier_process(void) {{\n{process}}}\n\n");
    c += &format!(
        "// Sprites hors de l’écran ou cachés : emplacement masqué.\n\
         static void atelier_draw(void) {{\n\
         \x20   UINT8 i;\n\
         \x20   for (i = 0; i != {n}; i++) {{\n\
         \x20       if (atelier_v[i] && atelier_x[i] > -8 && atelier_x[i] < 160 && atelier_y[i] > -16 && atelier_y[i] < 144) {{\n\
         \x20           set_sprite_tile(i, atelier_tile[i]);\n\
         \x20           move_sprite(i, (UINT8)(atelier_x[i] + 8), (UINT8)(atelier_y[i] + 16));\n\
         \x20       }} else {{\n\
         \x20           hide_sprite(i);\n\
         \x20       }}\n\
         \x20   }}\n\
         }}\n\n"
    );
    c += &format!(
        "void main(void) {{\n    set_sprite_data(0, {}, atelier_tiles);\n    atelier_ready();\n    SHOW_SPRITES;\n    DISPLAY_ON;\n    while (1) {{\n        wait_vbl_done();\n        atelier_process();\n        atelier_draw();\n    }}\n}}\n",
        tiles.len()
    );
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Projet minimal : une scène `ecran` dont la racine `racine` porte `nodes`,
    /// et un sprite 8 × 8 uni.
    fn projet(mut nodes: Value) -> Value {
        let pixels: Vec<u8> = vec![1; 64];
        for v in nodes.as_object_mut().unwrap().values_mut() {
            v["parent"] = json!("racine");
        }
        nodes["racine"] = noeud("Node2D", "", 0, 0);
        json!({
            "format": 4,
            "moteur": "gb",
            "start": "ecran",
            "sprite": {"pion": {"width": 8, "height": 8, "pixels": pixels}},
            "musique": {}, "son": {}, "script": {},
            "scene": {"ecran": nodes},
        })
    }

    fn noeud(kind: &str, asset: &str, x: i64, y: i64) -> Value {
        json!({"type": kind, "parent": "", "asset": asset, "script": "", "x": x, "y": y,
               "speed": 0, "radius": 8, "tiles": [], "sequence": "", "text": "",
               "counter": false, "frames": 8, "visible": true})
    }

    #[test]
    fn genere_tuile_et_position() {
        let p = projet(json!({"pion": noeud("Sprite2D", "pion", 10, 20)}));
        let c = code(&p).unwrap();
        assert!(c.contains("set_sprite_data(0, 1, atelier_tiles)"), "{c}");
        assert!(c.contains("atelier_x[1] = {10};"), "{c}");
        assert!(c.contains("atelier_y[1] = {20};"), "{c}");
        assert!(c.contains("move_sprite(i, (UINT8)(atelier_x[i] + 8)"), "{c}");
    }

    #[test]
    fn partage_une_tuile_entre_sprites() {
        let p = projet(json!({"pion": noeud("Sprite2D", "pion", 10, 20), "pion2": noeud("Sprite2D", "pion", 40, 50)}));
        let c = code(&p).unwrap();
        assert!(c.contains("set_sprite_data(0, 1, atelier_tiles)"), "{c}");
        assert!(c.contains("atelier_x[2] = {10, 40};"), "{c}");
        assert!(c.contains("atelier_tile[2] = {0, 0};"), "{c}");
    }

    #[test]
    fn tuile_uni_en_2bpp() {
        // Couleur 1 de la palette : luminance élevée, teinte 1 (bit de poids faible seul).
        let img = Image { w: 8, h: 8, px: vec![1; 64] };
        let t = tile(&img);
        assert_eq!(t.len(), 16);
        assert!(t.chunks(2).all(|l| l == [0xff, 0x00]), "{t:02x?}");
    }

    #[test]
    fn script_deplace_le_sprite_chaque_image() {
        let mut p = projet(json!({"pion": noeud("Sprite2D", "pion", 10, 20)}));
        p["scene"]["ecran"]["pion"]["script"] = json!("bouge");
        p["script"]["bouge"] = json!("func _ready():\n    $pion.visible = false\n\nfunc _process(delta):\n    self.x += 2\n    $pion.y -= 1\n");
        let c = code(&p).unwrap();
        assert!(c.contains("atelier_v[0] = 0;"), "{c}");
        assert!(c.contains("atelier_x[0] += 2;"), "{c}");
        assert!(c.contains("atelier_y[0] -= 1;"), "{c}");
    }

    #[test]
    fn refuse_ce_qui_n_est_pas_pris_en_charge() {
        let mut p = projet(json!({"pion": noeud("Sprite2D", "pion", 0, 0)}));
        p["scene"]["ecran"]["pion"]["script"] = json!("test");
        p["script"]["test"] = json!("func _ready():\n    if $pion.x > 3:\n        $pion.x = 0\n");
        assert!(code(&p).unwrap_err().contains("if $pion.x > 3:"));
        p["script"]["test"] = json!("func compter():\n    $pion.x = 1\n");
        assert!(code(&p).unwrap_err().contains("seules les fonctions"));
        p["script"]["test"] = json!("func _ready():\n    $racine.x = 3\n");
        assert!(code(&p).unwrap_err().contains("seuls les sprites"));
        p["scene"]["ecran"]["pion"]["script"] = json!("absent");
        assert!(code(&p).unwrap_err().contains("introuvable"));
    }

    #[test]
    fn refuse_types_et_mauvaise_taille() {
        let p = projet(json!({"zone": noeud("TileMap", "", 0, 0)}));
        assert!(code(&p).unwrap_err().contains("TileMap"));
        let mut p = projet(json!({"pion": noeud("Sprite2D", "pion", 0, 0)}));
        p["sprite"]["pion"] = json!({"width": 16, "height": 16, "pixels": vec![1; 256]});
        assert!(code(&p).unwrap_err().contains("8 × 8"));
    }

    #[test]
    fn hors_ecran_est_cache_au_dessus_de_la_zone() {
        let p = projet(json!({"pion": noeud("Sprite2D", "pion", 200, 0)}));
        let c = code(&p).unwrap();
        assert!(c.contains("atelier_x[1] = {200};"), "{c}");
        assert!(c.contains("hide_sprite(i);"), "{c}");
    }
}
