//! Génération Game Boy monochrome pour GBDK-2020 : une scène de départ faite de
//! sprites 8 × 8 posés. Les scripts, les scènes liées, les fonds et les sprites
//! d’une autre taille sont refusés avec un message.
use super::*;
use crate::sprites::Image;
use std::path::Path;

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

/// Nombre maximal de sprites matériels de la Game Boy.
const OAM: usize = 40;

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
fn absolute(nodes: &serde_json::Map<String, Value>, name: &str) -> Result<(i64, i64, bool), String> {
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

/// Code C de GBDK pour la scène de départ de `p`.
pub fn code(p: &Value) -> Result<String, String> {
    validate(p)?;
    let start = p["start"].as_str().ok_or("Scène de départ absente")?;
    let flat = crate::instances::expand(p, start, true)?;
    let nodes = flat.nodes.as_object().ok_or("Scène invalide")?;
    // Sprites distincts dans l’ordre de première apparition : une tuile chacun.
    let mut sprites: Vec<&str> = vec![];
    // Sprites affichés : indice de tuile, x, y à l’écran.
    let mut shown: Vec<(usize, i64, i64)> = vec![];
    for (name, v) in nodes {
        let kind = v["type"].as_str().unwrap_or("");
        let script = v["script"].as_str().unwrap_or("");
        if !script.is_empty() {
            return Err(format!("{name} · les scripts ne sont pas encore pris en charge par la Game Boy"));
        }
        match kind {
            "Node2D" if v["asset"].as_str().unwrap_or("").is_empty() => continue,
            "Sprite2D" => {}
            _ => return Err(format!("{name} · type {kind} non pris en charge par la Game Boy")),
        }
        let (abs_x, abs_y, visible) = absolute(nodes, name)?;
        if !visible {
            continue;
        }
        let asset = v["asset"].as_str().unwrap_or("");
        let img = crate::sprites::image(&p["sprite"][asset])
            .ok_or_else(|| format!("{name} · choisir un sprite"))?;
        if (img.w, img.h) != (8, 8) {
            return Err(format!("{name} · la Game Boy n’accepte que les sprites de 8 × 8 pour l’instant"));
        }
        let (x, y) = (abs_x, abs_y);
        if !(0..160).contains(&x) || !(0..144).contains(&y) {
            return Err(format!("{name} · position {x}, {y} hors de l’écran de 160 × 144"));
        }
        let index = match sprites.iter().position(|s| *s == asset) {
            Some(i) => i,
            None => {
                sprites.push(asset);
                sprites.len() - 1
            }
        };
        shown.push((index, x, y));
    }
    if shown.len() > OAM {
        return Err(format!("{} sprites affichés · la Game Boy en accepte {OAM} au plus", shown.len()));
    }
    let mut data = vec![];
    for s in &sprites {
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
    let mut c = String::from(
        "#include <gb/gb.h>\n\n// Généré par Atelier GBA. Les modifications manuelles sont écrasées à l’export.\n",
    );
    c += &format!("const unsigned char atelier_tiles[] = {{\n    {bytes}\n}};\n\n");
    c += "void main(void) {\n";
    c += &format!("    set_sprite_data(0, {}, atelier_tiles);\n", sprites.len());
    for (k, (tile, x, y)) in shown.iter().enumerate() {
        // La Game Boy place le coin d’un sprite à (8, 16) de l’écran.
        c += &format!("    set_sprite_tile({k}, {tile});\n    move_sprite({k}, {}, {});\n", x + 8, y + 16);
    }
    c += "    SHOW_SPRITES;\n    DISPLAY_ON;\n    while (1) {\n        wait_vbl_done();\n    }\n}\n";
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
        assert!(c.contains("move_sprite(0, 18, 36)"), "{c}");
    }

    #[test]
    fn partage_une_tuile_entre_sprites() {
        let p = projet(json!({"pion": noeud("Sprite2D", "pion", 10, 20), "pion2": noeud("Sprite2D", "pion", 40, 50)}));
        let c = code(&p).unwrap();
        assert!(c.contains("set_sprite_data(0, 1, atelier_tiles)"), "{c}");
        assert!(c.contains("move_sprite(1, 48, 66)"), "{c}");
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
    fn refuse_scripts_et_types_inconnus() {
        let mut n = noeud("Sprite2D", "pion", 0, 0);
        n["script"] = json!("course");
        assert!(code(&projet(json!({"pion": n}))).unwrap_err().contains("scripts"));
        let p = projet(json!({"zone": noeud("TileMap", "", 0, 0)}));
        assert!(code(&p).unwrap_err().contains("TileMap"));
    }

    #[test]
    fn refuse_hors_ecran_et_mauvaise_taille() {
        let p = projet(json!({"pion": noeud("Sprite2D", "pion", 200, 0)}));
        assert!(code(&p).unwrap_err().contains("hors"));
        let mut p = projet(json!({"pion": noeud("Sprite2D", "pion", 0, 0)}));
        p["sprite"]["pion"] = json!({"width": 16, "height": 16, "pixels": vec![1; 256]});
        assert!(code(&p).unwrap_err().contains("8 × 8"));
    }
}
