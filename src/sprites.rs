//! Sprites de taille libre.
//!
//! Un sprite 16 × 16 reste un tableau de 256 index de palette, comme au
//! format 1. Une autre taille est un objet `{"width", "height", "pixels"}`,
//! largeur et hauteur multiples de 8, de 8 à 256. À l’export, un sprite est
//! découpé en morceaux d’une seule forme matérielle de la GBA (8 × 8 à
//! 64 × 64), exportés comme les images d’un même `sprite_item` Butano.
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub const MIN: usize = 8;
pub const MAX: usize = 256;
/// Sprites matériels de la GBA.
pub const HARDWARE: usize = 128;
/// Mémoire vidéo des sprites, en octets.
pub const VRAM: usize = 32 * 1024;

#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

impl Image {
    pub fn blank(w: usize, h: usize) -> Self {
        Self { w, h, px: vec![0; w * h] }
    }
    pub fn at(&self, x: usize, y: usize) -> u8 {
        self.px[y * self.w + x]
    }
}

fn side(n: usize) -> bool {
    (MIN..=MAX).contains(&n) && n % 8 == 0
}

fn index(v: &Value) -> Option<u8> {
    v.as_u64().filter(|x| *x <= 15).map(|x| x as u8)
}

/// Lit un sprite, ancien tableau 16 × 16 ou objet de taille libre.
pub fn image(v: &Value) -> Option<Image> {
    let (w, h, pixels) = match v {
        Value::Array(a) => (16, 16, a),
        Value::Object(_) => (
            v["width"].as_u64()? as usize,
            v["height"].as_u64()? as usize,
            v["pixels"].as_array()?,
        ),
        _ => return None,
    };
    if !side(w) || !side(h) || pixels.len() != w * h {
        return None;
    }
    let px = pixels.iter().map(index).collect::<Option<Vec<_>>>()?;
    Some(Image { w, h, px })
}

pub fn valid(v: &Value) -> bool {
    image(v).is_some()
}

/// Écrit un sprite : tableau pour 16 × 16, objet sinon.
pub fn value(img: &Image) -> Value {
    if img.w == 16 && img.h == 16 {
        Value::from(img.px.clone())
    } else {
        json!({"width": img.w, "height": img.h, "pixels": img.px})
    }
}

/// Formes matérielles de la GBA.
fn shape(w: usize, h: usize) -> bool {
    matches!(
        (w, h),
        (8, 8) | (16, 16) | (32, 32) | (64, 64)
            | (16, 8) | (32, 8) | (32, 16) | (64, 32)
            | (8, 16) | (8, 32) | (16, 32) | (32, 64)
    )
}

/// Découpage d’un sprite en morceaux matériels identiques.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub pw: usize,
    pub ph: usize,
    pub cols: usize,
    pub rows: usize,
}

impl Layout {
    pub fn count(&self) -> usize {
        self.cols * self.rows
    }
}

/// Plus grands morceaux d’une seule forme qui couvrent exactement le sprite.
pub fn layout(w: usize, h: usize) -> Layout {
    let largest = |n: usize| [64, 32, 16, 8].into_iter().find(|p| n % p == 0).unwrap_or(8);
    let (mut pw, mut ph) = (largest(w), largest(h));
    while !shape(pw, ph) {
        if pw > ph {
            pw /= 2
        } else {
            ph /= 2
        }
    }
    Layout { pw, ph, cols: w / pw, rows: h / ph }
}

/// Morceaux empilés verticalement, dans l’ordre de lecture : l’image que
/// Butano découpe en `count` images de `pw × ph`.
pub fn strip(img: &Image) -> (Layout, Vec<u8>) {
    let l = layout(img.w, img.h);
    let mut out = Vec::with_capacity(img.w * img.h);
    for k in 0..l.count() {
        let (ox, oy) = ((k % l.cols) * l.pw, (k / l.cols) * l.ph);
        for y in 0..l.ph {
            for x in 0..l.pw {
                out.push(img.at(ox + x, oy + y));
            }
        }
    }
    (l, out)
}

/// Mémoire vidéo d’un sprite en 4 bits par pixel.
pub fn vram(img: &Image) -> usize {
    img.w * img.h / 2
}

/// Miroir horizontal (0), vertical (1) ou rotation d’un quart à droite (2).
pub fn transform(img: &Image, mode: u8) -> Image {
    let (w, h) = (img.w, img.h);
    match mode {
        2 => {
            let mut out = Image::blank(h, w);
            for y in 0..h {
                for x in 0..w {
                    out.px[x * h + (h - 1 - y)] = img.at(x, y);
                }
            }
            out
        }
        _ => {
            let mut out = Image::blank(w, h);
            for y in 0..h {
                for x in 0..w {
                    let (sx, sy) = if mode == 0 { (w - 1 - x, y) } else { (x, h - 1 - y) };
                    out.px[y * w + x] = img.at(sx, sy);
                }
            }
            out
        }
    }
}

/// Nouvelle taille, contenu centré : rogné ou entouré de transparent.
pub fn resize(img: &Image, w: usize, h: usize) -> Image {
    let mut out = Image::blank(w, h);
    let dx = (w as i64 - img.w as i64) / 2;
    let dy = (h as i64 - img.h as i64) / 2;
    for y in 0..img.h {
        for x in 0..img.w {
            let (nx, ny) = (x as i64 + dx, y as i64 + dy);
            if (0..w as i64).contains(&nx) && (0..h as i64).contains(&ny) {
                out.px[ny as usize * w + nx as usize] = img.at(x, y);
            }
        }
    }
    out
}

/// Pot de peinture à quatre voisins.
pub fn fill(img: &mut Image, at: usize, ink: u8) {
    let Some(&source) = img.px.get(at) else { return };
    if source == ink {
        return;
    }
    let mut stack = vec![at];
    while let Some(i) = stack.pop() {
        if img.px[i] != source {
            continue;
        }
        img.px[i] = ink;
        let (x, y) = (i % img.w, i / img.w);
        if x > 0 {
            stack.push(i - 1)
        }
        if x + 1 < img.w {
            stack.push(i + 1)
        }
        if y > 0 {
            stack.push(i - img.w)
        }
        if y + 1 < img.h {
            stack.push(i + img.w)
        }
    }
}

/// Description affichée dans l’éditeur.
pub fn summary(img: &Image) -> String {
    let l = layout(img.w, img.h);
    let parts = if l.count() == 1 {
        "1 sprite matériel".to_owned()
    } else {
        format!("{} sprites matériels de {} × {}", l.count(), l.pw, l.ph)
    };
    format!("{} × {} px  ·  4 bpp  ·  {parts}  ·  {} octets de VRAM", img.w, img.h, vram(img))
}

/// Sprites d’un nœud : image de base, séquence et images des animations.
pub fn node_images<'a>(v: &'a Value) -> Vec<&'a str> {
    let mut names: Vec<&str> = crate::layers::frames(v).into_iter().filter(|a| !a.is_empty()).collect();
    for clip in v["animation"]["clips"].as_object().into_iter().flat_map(|c| c.values()) {
        for f in clip["frames"].as_array().into_iter().flatten() {
            if let Some(a) = f[0].as_str() {
                names.push(a);
            }
        }
    }
    names
}

/// Contrôles d’un nœud : toutes ses images ont la même taille, une
/// particule tient dans un sprite matériel, une tuile mesure 16 × 16.
pub fn check_node(p: &Value, n: &str, v: &Value) -> Result<(), String> {
    let kind = v["type"].as_str().unwrap_or("");
    if kind == "TileMap" {
        for (_, a, _) in crate::layers::tiles(v) {
            if let Some(img) = image(&p["sprite"][a]) {
                if (img.w, img.h) != (16, 16) {
                    return Err(format!("{n} · la tuile {a} doit mesurer 16 × 16 ({} × {})", img.w, img.h));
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

/// Estimation d’une scène : sprites matériels et VRAM des sprites utilisés.
#[derive(Debug, Default, PartialEq)]
pub struct Budget {
    pub hardware: usize,
    pub vram: usize,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn numbered(w: usize, h: usize) -> Image {
        Image { w, h, px: (0..w * h).map(|i| (i % 16) as u8).collect() }
    }

    #[test]
    fn legacy_and_free_sizes() {
        let old = Value::from(vec![3u8; 256]);
        let img = image(&old).unwrap();
        assert_eq!((img.w, img.h), (16, 16));
        assert_eq!(value(&img), old, "un 16 × 16 reste un tableau");
        let big = Image::blank(32, 24);
        let v = value(&big);
        assert_eq!(v["width"], 32);
        assert_eq!(image(&v), Some(big));
        assert!(!valid(&json!({"width": 12, "height": 16, "pixels": vec![0; 192]})));
        assert!(!valid(&json!({"width": 264, "height": 8, "pixels": vec![0; 264 * 8]})));
        assert!(!valid(&json!({"width": 8, "height": 8, "pixels": vec![0; 63]})));
        assert!(!valid(&json!({"width": 8, "height": 8, "pixels": vec![16; 64]})));
        assert!(!valid(&Value::from(vec![0u8; 255])));
    }

    #[test]
    fn hardware_layouts() {
        let l = |w, h| {
            let l = layout(w, h);
            (l.pw, l.ph, l.count())
        };
        assert_eq!(l(16, 16), (16, 16, 1));
        assert_eq!(l(64, 64), (64, 64, 1));
        assert_eq!(l(32, 16), (32, 16, 1));
        assert_eq!(l(128, 64), (64, 64, 2));
        assert_eq!(l(24, 16), (8, 16, 3));
        assert_eq!(l(96, 32), (32, 32, 3));
        assert_eq!(l(64, 8), (32, 8, 2));
        assert_eq!(l(8, 64), (8, 32, 2));
        assert_eq!(l(40, 8), (8, 8, 5));
        assert_eq!(l(256, 256), (64, 64, 16));
        for w in (8..=256).step_by(8) {
            for h in (8..=256).step_by(8) {
                let x = layout(w, h);
                assert!(shape(x.pw, x.ph), "{w} × {h}");
                assert_eq!((x.cols * x.pw, x.rows * x.ph), (w, h));
            }
        }
    }

    #[test]
    fn strips_follow_reading_order() {
        let img = numbered(32, 16); // une seule forme 32 × 16
        assert_eq!(strip(&img).1, img.px);
        let img = numbered(24, 8); // trois morceaux 8 × 8
        let (l, s) = strip(&img);
        assert_eq!((l.pw, l.ph, l.count()), (8, 8, 3));
        assert_eq!(s.len(), 24 * 8);
        // Première ligne du deuxième morceau = pixels 8..16 de l’image.
        assert_eq!(&s[64..72], &img.px[8..16]);
        assert_eq!(vram(&img), 96);
    }

    #[test]
    fn transforms_and_resize() {
        let img = numbered(16, 8);
        let r = transform(&img, 2);
        assert_eq!((r.w, r.h), (8, 16));
        assert_eq!(r.at(7, 0), img.at(0, 0));
        assert_eq!(transform(&transform(&transform(&r, 2), 2), 2), img);
        assert_eq!(transform(&transform(&img, 0), 0), img);
        assert_eq!(transform(&img, 1).at(0, 0), img.at(0, 7));
        let grown = resize(&img, 32, 16);
        assert_eq!(grown.at(8, 4), img.at(0, 0));
        assert_eq!(grown.at(0, 0), 0);
        assert_eq!(resize(&grown, 16, 8), img);
    }

    #[test]
    fn filling() {
        let mut img = Image::blank(24, 8);
        for y in 0..8 {
            img.px[y * 24 + 10] = 3;
        }
        fill(&mut img, 0, 2);
        assert_eq!(img.at(9, 7), 2);
        assert_eq!(img.at(11, 0), 0);
        assert_eq!(img.at(10, 3), 3);
    }

    #[test]
    fn node_checks_and_budget() {
        let mut p: Value = serde_json::from_str(include_str!("../templates/sommet.json")).unwrap();
        let scene = p["start"].as_str().unwrap().to_owned();
        let hero = p["scene"][&scene]["Hero"].clone();
        let asset = hero["asset"].as_str().unwrap().to_owned();
        let before = budget(&p, &p["scene"][&scene]);
        // Un héros de 32 × 48 devient trois morceaux 32 × 16.
        p["sprite"][&asset] = value(&Image::blank(32, 48));
        let after = budget(&p, &p["scene"][&scene]);
        assert_eq!(layout(32, 48), Layout { pw: 32, ph: 16, cols: 1, rows: 3 });
        assert_eq!(after.hardware, before.hardware + 2);
        assert_eq!(after.vram, before.vram - 128 + 32 * 48 / 2);
        assert!(after.text().contains("/ 128"));
        // Les autres images du héros mesurent encore 16 × 16 : refusé.
        assert!(node_images(&hero).len() > 1);
        assert!(check_node(&p, "Hero", &hero).unwrap_err().contains("même taille"));
        // Une tuile doit rester en 16 × 16.
        let map = json!({"type": "TileMap", "tiles": ["", format!("!{asset}")]});
        assert!(check_node(&p, "Carte", &map).unwrap_err().contains("16 × 16"));
        // Une particule ne peut pas dépasser un sprite matériel.
        p["sprite"]["boss"] = value(&Image::blank(128, 64));
        let fx = json!({"type": "Particles2D", "asset": "boss", "count": 4});
        assert!(check_node(&p, "Fx", &fx).unwrap_err().contains("un seul sprite"));
    }

    #[test]
    fn generated_code_assembles_pieces() {
        let mut p: Value = serde_json::from_str(include_str!("../templates/sommet.json")).unwrap();
        let scene = p["start"].as_str().unwrap().to_owned();
        let hero = p["scene"][&scene]["Hero"].clone();
        let mut tall = Image::blank(32, 48);
        tall.px[0] = 5;
        for a in node_images(&hero) {
            p["sprite"][a] = value(&tall);
        }
        crate::project::validate(&p).unwrap();
        let cpp = crate::project::code(&p).unwrap();
        let asset = hero["asset"].as_str().unwrap();
        assert!(cpp.contains(&format!("Pieces<3> spr_Hero(bn::sprite_items::{asset},1,32,16);")), "{cpp}");
        assert!(cpp.contains("spr_Hero.place(n_Hero.wx()-view_x,n_Hero.wy()-view_y,n_Hero.shown());"));
        // Le BMP exporté empile les trois morceaux 32 × 16.
        let (l, pixels) = strip(&tall);
        let b = crate::project::bmp_rect(&pixels, l.pw as u32, (l.ph * l.count()) as u32);
        assert_eq!(&b[18..22], &32u32.to_le_bytes());
        assert_eq!(&b[22..26], &48u32.to_le_bytes());
        assert_eq!(b.len(), 1078 + 32 * 48);
        // Le pixel (0, 0) est en haut à gauche, donc sur la dernière ligne du BMP.
        assert_eq!(b[1078 + 47 * 32], 5);
        // Trop de morceaux : le budget de 128 sprites matériels refuse.
        p["sprite"]["immense"] = value(&Image::blank(256, 256));
        for i in 0..9 {
            let mut node = crate::scene::node("Sprite2D", "World");
            node["asset"] = Value::from("immense");
            p["scene"][&scene][format!("Mur{i}")] = node;
        }
        assert!(crate::project::code(&p).unwrap_err().contains("sprites matériels"));
    }
}
