use crate::sprites::*;
use serde_json::Value;
use std::collections::BTreeSet;
/// Contrôles d’un nœud : toutes ses images ont la même taille, une
/// particule tient dans un sprite matériel, une tuile mesure 16 × 16.
pub fn check_node(p: &Value, n: &str, v: &Value) -> Result<(), String> {
    let kind = v["type"].as_str().unwrap_or("");
    if kind == "TileMap" {
        for (_, a, _) in crate::layers::tiles(v) {
            if let Some(img) = image(&p["sprite"][a]) {
                if (img.w, img.h) != (16, 16) {
                    return Err(format!(
                        "{n} · la tuile {a} doit mesurer 16 × 16 ({} × {})",
                        img.w, img.h
                    ));
                }
            }
        }
        return Ok(());
    }
    if crate::scene::asset(kind) != Some("sprite") {
        return Ok(());
    }
    let mut size = None;
    for a in node_images(v) {
        let Some(img) = image(&p["sprite"][a]) else { continue };
        match size {
            None => size = Some((a, img.w, img.h)),
            Some((first, w, h)) if (w, h) != (img.w, img.h) => {
                return Err(format!(
                    "{n} · {a} mesure {} × {} mais {first} mesure {w} × {h} : toutes les images d’un nœud ont la même taille",
                    img.w, img.h
                ))
            }
            _ => (),
        }
        if kind == "Particles2D" && layout(img.w, img.h).count() > 1 {
            return Err(format!(
                "{n} · une particule tient dans un seul sprite matériel, au plus 64 × 64 ({a} mesure {} × {})",
                img.w, img.h
            ));
        }
    }
    Ok(())
}
/// Morceaux matériels d’un nœud affiché par un sprite (hors particules).
pub fn pieces(p: &Value, v: &Value) -> usize {
    let a = v["asset"].as_str().unwrap_or("");
    image(&p["sprite"][a]).map_or(1, |img| layout(img.w, img.h).count())
}

impl Budget {
    pub fn text(&self) -> String {
        format!(
            "Sprites matériels {} / {HARDWARE}  ·  VRAM des sprites {:.1} / {} Ko",
            self.hardware,
            self.vram as f64 / 1024.,
            VRAM / 1024
        )
    }
    pub fn over(&self) -> bool {
        self.hardware > HARDWARE || self.vram > VRAM
    }
}
/// Même décompte que l’export : un sprite par particule, dix par texte,
/// les morceaux de chaque nœud affiché par un sprite. La VRAM compte une
/// fois chaque sprite utilisé, comme Butano qui partage les images.
pub fn budget(p: &Value, nodes: &Value) -> Budget {
    let mut b = Budget::default();
    let mut used = BTreeSet::new();
    for v in nodes.as_object().into_iter().flat_map(|m| m.values()) {
        let kind = v["type"].as_str().unwrap_or("");
        match kind {
            "Particles2D" => b.hardware += v["count"].as_i64().unwrap_or(6).max(0) as usize,
            "Label" | "DialogBox" | "HealthBar" | "ChoiceMenu" => b.hardware += 10,
            _ if crate::scene::asset(kind) == Some("sprite") => b.hardware += pieces(p, v),
            _ => (),
        }
        if crate::scene::asset(kind) == Some("sprite") {
            used.extend(node_images(v));
        }
    }
    b.vram = used
        .into_iter()
        .filter_map(|a| image(&p["sprite"][a]))
        .map(|img| vram(&img))
        .sum();
    b
}
#[test]
fn center_rectangular_sprite() {
    let mut img = Image::blank(24, 16);
    img.px[22] = 2;
    img.px[47] = 4;
    let centered = transform(&img, 3);
    assert_eq!((centered.w, centered.h), (24, 16));
    assert_eq!((centered.at(11, 7), centered.at(12, 8)), (2, 4));
    assert_eq!(centered.px.iter().filter(|&&p| p != 0).count(), 2);
}
