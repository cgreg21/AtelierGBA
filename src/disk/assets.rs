use super::*;
/// Lit un BMP non compressé 8 bits indexé, 24 ou 32 bits. Chaque couleur va à
/// l’entrée la plus proche de la palette de l’atelier.
pub fn read_bmp(b: &[u8]) -> Result<sprites::Image, String> {
    let u32_at = |o: usize| -> Result<u32, String> {
        b.get(o..o + 4)
            .map(|s| u32::from_le_bytes(s.try_into().unwrap()))
            .ok_or_else(|| "BMP tronqué".to_string())
    };
    let u16_at = |o: usize| -> Result<u16, String> {
        b.get(o..o + 2)
            .map(|s| u16::from_le_bytes(s.try_into().unwrap()))
            .ok_or_else(|| "BMP tronqué".to_string())
    };
    if b.get(..2) != Some(b"BM") {
        return Err("fichier BMP attendu".into());
    }
    let data = u32_at(10)? as usize;
    let header = u32_at(14)? as usize;
    let w = u32_at(18)? as i32;
    let h = u32_at(22)? as i32;
    let bpp = u16_at(28)?;
    let compression = u32_at(30)?;
    if compression != 0 && !(compression == 3 && bpp == 32) {
        return Err("BMP compressé non pris en charge".into());
    }
    let (w, top_down, h) = (w as usize, h < 0, h.unsigned_abs() as usize);
    if !(sprites::MIN..=sprites::MAX).contains(&w)
        || !(sprites::MIN..=sprites::MAX).contains(&h)
        || w % 8 != 0
        || h % 8 != 0
    {
        return Err(format!("{w} × {h} : côtés multiples de 8, de 8 à 256"));
    }
    let nearest = |r: u8, g: u8, bl: u8| -> u8 {
        let mut best = (u32::MAX, 0u8);
        for (i, c) in project::COLORS.iter().enumerate() {
            let (cr, cg, cb) = ((c >> 16) as u8, (c >> 8) as u8, *c as u8);
            let d = (r as i32 - cr as i32).pow(2) as u32
                + (g as i32 - cg as i32).pow(2) as u32
                + (bl as i32 - cb as i32).pow(2) as u32;
            if d < best.0 {
                best = (d, i as u8);
            }
        }
        best.1
    };
    let palette: Vec<u8> = if bpp == 8 {
        let count = match u32_at(46)? {
            0 => 256,
            n => n as usize,
        };
        (0..count.min(256))
            .map(|i| {
                let o = 14 + header + i * 4;
                b.get(o..o + 3).map_or(0, |c| {
                    // Palette de l’atelier : l’index est gardé tel quel s’il correspond.
                    let exact = project::COLORS.get(i).is_some_and(|k| {
                        (*k & 0xffffff) == (c[2] as u32) << 16 | (c[1] as u32) << 8 | c[0] as u32
                    });
                    if exact {
                        i as u8
                    } else {
                        nearest(c[2], c[1], c[0])
                    }
                })
            })
            .collect()
    } else {
        vec![]
    };
    let bytes = match bpp {
        8 => 1,
        24 => 3,
        32 => 4,
        _ => return Err(format!("BMP {bpp} bits non pris en charge · 8, 24 ou 32 bits")),
    };
    let stride = (w * bytes + 3) / 4 * 4;
    let mut px = vec![0u8; w * h];
    for y in 0..h {
        let row = if top_down { y } else { h - 1 - y };
        let start = data + row * stride;
        let line = b.get(start..start + w * bytes).ok_or("BMP tronqué")?;
        for x in 0..w {
            px[y * w + x] = match bytes {
                1 => *palette.get(line[x] as usize).unwrap_or(&0),
                _ => {
                    let c = &line[x * bytes..x * bytes + bytes];
                    if bytes == 4 && c[3] == 0 {
                        0
                    } else {
                        nearest(c[2], c[1], c[0])
                    }
                }
            };
        }
    }
    Ok(sprites::Image { w, h, px })
}
