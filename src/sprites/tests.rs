use super::*;
use serde_json::{json, Value};

fn numbered(w: usize, h: usize) -> Image {
    Image {
        w,
        h,
        px: (0..w * h).map(|i| (i % 16) as u8).collect(),
    }
}

#[test]
fn explicit_dimensions() {
    assert!(!valid(&Value::from(vec![3u8; 256])));
    let small = Image::blank(16, 16);
    assert_eq!(image(&value(&small)), Some(small));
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
    let mut p: Value = serde_json::from_str(include_str!("../../templates/sommet.json")).unwrap();
    let scene = p["start"].as_str().unwrap().to_owned();
    let hero = p["scene"][&scene]["Hero"].clone();
    let asset = hero["asset"].as_str().unwrap().to_owned();
    let before = budget(&p, &p["scene"][&scene]);
    // Un héros de 32 × 48 devient trois morceaux 32 × 16.
    p["sprite"][&asset] = value(&Image::blank(32, 48));
    let after = budget(&p, &p["scene"][&scene]);
    assert_eq!(
        layout(32, 48),
        Layout {
            pw: 32,
            ph: 16,
            cols: 1,
            rows: 3
        }
    );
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
    let mut p: Value = serde_json::from_str(include_str!("../../templates/sommet.json")).unwrap();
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
    assert!(
        cpp.contains(&format!("Pieces<3> spr_Hero(bn::sprite_items::{asset},1,32,16);")),
        "{cpp}"
    );
    assert!(cpp.contains("spr_Hero.place(n_Hero.wx()-view_x,n_Hero.wy()-view_y,n_Hero);"));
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
