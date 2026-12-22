//! Génération Game Boy monochrome pour GBDK-2020 : les sprites 8 × 8 de la scène
//! de départ et des scripts simples. Un script ne peut écrire que la position et
//! la visibilité des nœuds, avec des entiers. Le reste est refusé.
use super::*;
use crate::scene::{order, text, transform_of};
use crate::sprites::Image;
use std::collections::HashMap;
use std::{ops::Range, path::Path};

/// Place de chaque nœud dans les tableaux C : lui-même, puis ses descendants.
type Slots<'a> = HashMap<&'a str, Range<usize>>;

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

/// Une instruction de script en C : `$Nom.x += 2` devient `atelier_move(atelier_x, 3, 4, 2);`.
fn statement(stmt: &str, owner: &str, slots: &Slots) -> Result<String, String> {
    let unsupported = || format!("« {stmt} » n’est pas pris en charge par la Game Boy");
    let (target, rest) = stmt.split_once('.').ok_or_else(unsupported)?;
    let name = match target {
        "self" => owner,
        t => t.strip_prefix('$').filter(|n| !n.is_empty()).ok_or_else(unsupported)?,
    };
    let Range { start, end } = slots.get(name).ok_or_else(|| format!("nœud {name} introuvable"))?;
    let words: Vec<&str> = rest.split_whitespace().collect();
    match words.as_slice() {
        [axis @ ("x" | "y"), op @ ("=" | "+=" | "-="), v] => {
            let n: i16 = v.parse().map_err(|_| format!("entier attendu : {v}"))?;
            let (call, n) = match *op {
                "=" => ("place", n as i32),
                "+=" => ("move", n as i32),
                _ => ("move", -(n as i32)),
            };
            Ok(format!("atelier_{call}(atelier_{axis}, {start}, {end}, {n});"))
        }
        ["visible", "=", "true"] => Ok(format!("atelier_show({start}, {end}, 1);")),
        ["visible", "=", "false"] => Ok(format!("atelier_show({start}, {end}, 0);")),
        [_, _, _] => Err(unsupported()),
        _ => Err("affectation attendue avec espaces, par exemple $Nom.x = 10".into()),
    }
}

/// Ajoute à `ready` et à `process` les instructions du script `src` du nœud `owner`.
fn script(
    src: &str,
    owner: &str,
    slots: &Slots,
    ready: &mut String,
    process: &mut String,
) -> Result<(), String> {
    // Fonction en cours de lecture ; None avant la première.
    let mut body: Option<&mut String> = None;
    for (no, raw) in src.lines().enumerate() {
        let line = raw.split('#').next().unwrap_or("").trim_end();
        if line.is_empty() {
            continue;
        }
        let at = |e: String| format!("ligne {} · {e}", no + 1);
        if line.starts_with([' ', '\t']) {
            let out = body.as_mut().ok_or_else(|| at("instruction hors fonction".into()))?;
            let c = statement(line.trim(), owner, slots).map_err(at)?;
            **out += &format!("    {c}\n");
            continue;
        }
        let name = line
            .strip_prefix("func ")
            .filter(|h| h.ends_with(':'))
            .and_then(|h| h.split('(').next());
        body = match name.map(str::trim) {
            Some("_ready") => Some(&mut *ready),
            Some("_process") => Some(&mut *process),
            _ => return Err(at("seules les fonctions _ready et _process sont prises en charge".into())),
        };
    }
    Ok(())
}

/// Image du sprite d’un nœud ; None pour un Node2D, qui ne fait que porter ses enfants.
fn sprite(p: &Value, v: &Value) -> Result<Option<Image>, String> {
    match text(v, "type") {
        "Node2D" => return Ok(None),
        "Sprite2D" => {}
        kind => return Err(format!("type {kind} non pris en charge par la Game Boy")),
    }
    if transform_of(v) != transform_of(&Value::Null) {
        return Err("rotation, échelle et miroir ne sont pas pris en charge par la Game Boy".into());
    }
    let img = crate::sprites::image(&p["sprite"][text(v, "asset")]).ok_or("choisir un sprite")?;
    if (img.w, img.h) != (8, 8) {
        return Err("la Game Boy n’accepte que les sprites de 8 × 8 pour l’instant".into());
    }
    Ok(Some(img))
}

/// Éléments d’un tableau C.
fn list<T: ToString>(items: impl IntoIterator<Item = T>) -> String {
    items.into_iter().map(|i| i.to_string()).collect::<Vec<_>>().join(", ")
}

/// Code C de GBDK pour la scène de départ de `p`.
pub fn code(p: &Value) -> Result<String, String> {
    validate(p)?;
    crate::scene::validate(p)?;
    let flat = crate::instances::expand(p, text(p, "start"), true)?;
    // En profondeur d’abord : racine en 0, chaque nœud suivi de ses descendants.
    let names = order(&flat.nodes)?;
    let mut slots = Slots::new();
    let (mut xs, mut ys, mut shown, mut parents) = (vec![], vec![], vec![], vec![]);
    for (i, name) in names.iter().enumerate() {
        let v = &flat.nodes[name];
        let parent = slots.get(text(v, "parent")).map(|s| s.start);
        let (x, y, visible) = parent.map_or((0, 0, true), |k| (xs[k], ys[k], shown[k]));
        xs.push(x + v["x"].as_i64().ok_or_else(|| format!("{name} · position X invalide"))?);
        ys.push(y + v["y"].as_i64().ok_or_else(|| format!("{name} · position Y invalide"))?);
        shown.push(visible && v["visible"] == true);
        parents.push(parent.unwrap_or(0));
        slots.insert(name, i..i + 1);
        // Les ancêtres englobent ce nœud.
        let mut up = text(v, "parent");
        while let Some(slot) = slots.get_mut(up) {
            slot.end = i + 1;
            up = text(&flat.nodes[up], "parent");
        }
    }
    // La tuile 0 est vide : elle désigne un nœud sans sprite.
    let mut data = vec![0u8; 16];
    let mut assets: Vec<&str> = vec![""];
    let mut tiles = vec![];
    let (mut ready, mut process) = (String::new(), String::new());
    for name in &names {
        let v = &flat.nodes[name];
        let asset = text(v, "asset");
        tiles.push(match sprite(p, v).map_err(|e| format!("{name} · {e}"))? {
            None => 0,
            Some(img) => assets.iter().position(|a| *a == asset).unwrap_or_else(|| {
                assets.push(asset);
                data.extend(tile(&img));
                assets.len() - 1
            }),
        });
        let source = text(v, "script");
        if !source.is_empty() {
            let src = flat
                .source(p, name)
                .ok_or_else(|| format!("{name} · script {source} introuvable"))?;
            script(src, name, &slots, &mut ready, &mut process).map_err(|e| format!("{name} · {source} {e}"))?;
        }
    }
    if tiles.iter().filter(|t| **t != 0).count() > OAM {
        return Err(format!("plus de {OAM} sprites · la Game Boy en accepte {OAM} au plus"));
    }
    let visible = names.iter().map(|n| (flat.nodes[n]["visible"] == true) as u8);
    Ok(include_str!("gb.c")
        .replace("@NODES@", &names.len().to_string())
        .replace("@TILES@", &assets.len().to_string())
        .replace("@DATA@", &list(data))
        .replace("@X@", &list(xs))
        .replace("@Y@", &list(ys))
        .replace("@VISIBLE@", &list(visible))
        .replace("@SHOWN@", &list(shown.iter().map(|s| *s as u8)))
        .replace("@PARENT@", &list(parents))
        .replace("@TILE@", &list(tiles))
        .replace("@READY@", &ready)
        .replace("@PROCESS@", &process))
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
               "speed": 2, "radius": 8, "tiles": [], "sequence": "", "text": "",
               "counter": false, "frames": 8, "visible": true})
    }

    #[test]
    fn genere_tuile_et_position() {
        let p = projet(json!({"pion": noeud("Sprite2D", "pion", 10, 20)}));
        let c = code(&p).unwrap();
        assert!(c.contains("#define TILES 2"), "{c}");
        assert!(c.contains("atelier_x[NODES] = {0, 10};"), "{c}");
        assert!(c.contains("atelier_y[NODES] = {0, 20};"), "{c}");
        assert!(!c.contains('@'), "{c}");
    }

    #[test]
    fn partage_une_tuile_entre_sprites() {
        let p = projet(json!({"pion": noeud("Sprite2D", "pion", 10, 20), "pion2": noeud("Sprite2D", "pion", 40, 50)}));
        let c = code(&p).unwrap();
        assert!(c.contains("#define TILES 2"), "{c}");
        assert!(c.contains("atelier_x[NODES] = {0, 10, 40};"), "{c}");
        assert!(c.contains("atelier_tile[NODES] = {0, 1, 1};"), "{c}");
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
        assert!(c.contains("atelier_show(1, 2, 0);"), "{c}");
        assert!(c.contains("atelier_move(atelier_x, 1, 2, 2);"), "{c}");
        assert!(c.contains("atelier_move(atelier_y, 1, 2, -1);"), "{c}");
    }

    #[test]
    fn refuse_ce_qui_n_est_pas_pris_en_charge() {
        let mut p = projet(json!({"pion": noeud("Sprite2D", "pion", 0, 0)}));
        p["scene"]["ecran"]["pion"]["script"] = json!("test");
        p["script"]["test"] = json!("func _ready():\n    if $pion.x > 3:\n        $pion.x = 0\n");
        assert!(code(&p).unwrap_err().contains("if $pion.x > 3:"));
        p["script"]["test"] = json!("func compter():\n    $pion.x = 1\n");
        assert!(code(&p).unwrap_err().contains("seules les fonctions"));
        p["script"]["test"] = json!("func _ready():\n    $fantome.x = 3\n");
        assert!(code(&p).unwrap_err().contains("fantome introuvable"));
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
    fn refuse_les_transformations_et_trop_de_sprites() {
        let mut p = projet(json!({"pion": noeud("Sprite2D", "pion", 0, 0)}));
        p["scene"]["ecran"]["pion"]["flip_h"] = json!(true);
        assert!(code(&p).unwrap_err().contains("miroir"));
        let pions = |n: usize| -> Value {
            let nodes = (0..n).map(|i| (format!("pion{i}"), noeud("Sprite2D", "pion", 0, 0)));
            projet(Value::Object(nodes.collect()))
        };
        assert!(code(&pions(OAM)).is_ok());
        assert!(code(&pions(OAM + 1)).unwrap_err().contains("40 sprites"));
    }

    #[test]
    fn enfant_suit_son_parent_declare_apres_lui() {
        let mut p = projet(json!({"enfant": noeud("Sprite2D", "pion", 5, 0), "pere": noeud("Node2D", "", 30, 0)}));
        p["scene"]["ecran"]["enfant"]["parent"] = json!("pere");
        p["scene"]["ecran"]["pere"]["visible"] = json!(false);
        p["scene"]["ecran"]["pere"]["script"] = json!("test");
        p["script"]["test"] = json!("func _process(delta):\n    self.x = 3\n");
        let c = code(&p).unwrap();
        assert!(c.contains("atelier_shown[NODES] = {1, 0, 0};"), "{c}");
        assert!(c.contains("atelier_place(atelier_x, 1, 3, 3);"), "{c}");
        assert!(c.contains("atelier_x[NODES] = {0, 30, 35};"), "{c}");
        assert!(c.contains("atelier_parent[NODES] = {0, 0, 1};"), "{c}");
    }

    #[test]
    fn script_d_une_instance_vise_ses_propres_noeuds() {
        let mut p = projet(json!({"fils": noeud("Sprite2D", "pion", 1, 0), "bloc": noeud("Node2D", "", 50, 0)}));
        p["scene"]["ecran"]["bloc"]["instance"] = json!("piece");
        p["script"]["test"] = json!("func _ready():\n    $fils.x = 7\n");
        let mut base = noeud("Node2D", "", 0, 0);
        base["script"] = json!("test");
        let mut fils = noeud("Sprite2D", "pion", 2, 0);
        fils["parent"] = json!("base");
        p["scene"]["piece"] = json!({"base": base, "fils": fils});
        let c = code(&p).unwrap();
        // Racine, fils de l’écran, instance, puis fils de l’instance.
        assert!(c.contains("atelier_x[NODES] = {0, 1, 50, 52};"), "{c}");
        assert!(c.contains("atelier_place(atelier_x, 3, 4, 7);"), "{c}");
    }
}
