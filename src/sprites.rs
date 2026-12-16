//! Sprites de taille libre.
//!
//! Un sprite contient width, height et pixels.
//! largeur et hauteur multiples de 8, de 8 à 256. À l’export, un sprite est
//! découpé en morceaux d’une seule forme matérielle de la GBA (8 × 8 à
//! 64 × 64), exportés comme les images d’un même `sprite_item` Butano.

pub mod animation;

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
        Self {
            w,
            h,
            px: vec![0; w * h],
        }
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

pub fn image(v: &Value) -> Option<Image> {
    let w = v["width"].as_u64()? as usize;
    let h = v["height"].as_u64()? as usize;
    let pixels = v["pixels"].as_array()?;
    if !side(w) || !side(h) || pixels.len() != w * h {
        return None;
    }
    let px = pixels.iter().map(index).collect::<Option<Vec<_>>>()?;
    Some(Image { w, h, px })
}

pub fn valid(v: &Value) -> bool {
    image(v).is_some()
}

pub fn value(img: &Image) -> Value {
    json!({"width": img.w, "height": img.h, "pixels": img.px})
}

/// Formes matérielles de la GBA.
fn shape(w: usize, h: usize) -> bool {
    matches!(
        (w, h),
        (8, 8)
            | (16, 16)
            | (32, 32)
            | (64, 64)
            | (16, 8)
            | (32, 8)
            | (32, 16)
            | (64, 32)
            | (8, 16)
            | (8, 32)
            | (16, 32)
            | (32, 64)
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
    Layout {
        pw,
        ph,
        cols: w / pw,
        rows: h / ph,
    }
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

/// Miroir horizontal (0), vertical (1) rotation à droite (2) ou centrage (3).
pub fn transform(img: &Image, mode: u8) -> Image {
    let (w, h) = (img.w, img.h);
    match mode {
        3 => {
            let (mut left, mut top, mut right, mut bottom) = (w, h, 0, 0);
            for (i, &pixel) in img.px.iter().enumerate() {
                if pixel == 0 {
                    continue;
                }
                left = left.min(i % w);
                right = right.max(i % w);
                top = top.min(i / w);
                bottom = bottom.max(i / w);
            }
            let mut out = Image::blank(w, h);
            if left == w {
                return out;
            }
            let dx = (w - (right - left + 1)) / 2;
            let dy = (h - (bottom - top + 1)) / 2;
            for y in top..=bottom {
                for x in left..=right {
                    out.px[(dy + y - top) * w + dx + x - left] = img.at(x, y);
                }
            }
            out
        }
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
    format!(
        "{} × {} px  ·  4 bpp  ·  {parts}  ·  {} octets de VRAM",
        img.w,
        img.h,
        vram(img)
    )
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

/// Estimation d’une scène : sprites matériels et VRAM des sprites utilisés.
#[derive(Debug, Default, PartialEq)]
pub struct Budget {
    pub hardware: usize,
    pub vram: usize,
}

#[cfg(test)]
mod tests;

mod validation;
pub(crate) use self::validation::{budget, check_node, pieces};
