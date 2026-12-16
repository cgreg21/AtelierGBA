use super::*;
/// Effets S3M et IT (A = 1 …) traduits en effets XM ; `None` s’il n’a pas d’équivalent.
pub(super) fn letter(cmd: u8, p: u8, it: bool) -> Option<(u8, u8)> {
    let (hi, lo) = (p >> 4, p & 15);
    Some(match (cmd + b'A' - 1) as char {
        'A' if p > 0 => (0xf, p.min(31)),
        'B' => (0xb, p),
        'C' => (0xd, if it { (p / 10) << 4 | p % 10 } else { p }),
        'D' if lo == 0xf && hi > 0 => (0xe, 0xa0 | hi),
        'D' if hi == 0xf && lo > 0 => (0xe, 0xb0 | lo),
        'D' => (0xa, p),
        'E' if hi >= 0xe => (0xe, 0x20 | if hi == 0xf { lo } else { lo.div_ceil(4) }),
        'E' => (2, p),
        'F' if hi >= 0xe => (0xe, 0x10 | if hi == 0xf { lo } else { lo.div_ceil(4) }),
        'F' => (1, p),
        'G' => (3, p),
        'H' | 'U' => (4, p),
        'I' => (29, p),
        'J' => (0, p),
        'K' => (6, p),
        'L' => (5, p),
        'O' => (9, p),
        'Q' => (27, p),
        'R' => (7, p),
        'S' => match hi {
            1 => (0xe, 0x30 | lo),
            3 => (0xe, 0x40 | lo),
            4 => (0xe, 0x70 | lo),
            8 => (8, lo * 17),
            0xb => (0xe, 0x60 | lo),
            0xc => (0xe, 0xc0 | lo),
            0xd => (0xe, 0xd0 | lo),
            0xe => (0xe, 0xe0 | lo),
            _ => return None,
        },
        'T' if p >= 32 => (0xf, p),
        'V' => (16, if it { p / 2 } else { p }.min(64)),
        'X' => (8, if it { p } else { p.saturating_mul(2) }),
        _ => return None,
    })
}
pub(super) fn import_s3m(b: &[u8], notes: &mut Vec<String>) -> Result<Song, String> {
    let r = Reader(b);
    let (ordnum, insnum, patnum) = (r.u16(0x20)?, r.u16(0x22)?, r.u16(0x24)?);
    let signed = r.u16(0x2a)? == 1;
    let mut map = [None; 32];
    let mut channels = 0;
    for (c, slot) in map.iter_mut().enumerate() {
        if r.u8(0x40 + c)? < 16 {
            *slot = Some(channels);
            channels += 1;
        }
    }
    let mut s = song(channels.max(1), r.u8(0x31)?.max(1), r.u8(0x32)?.max(32));
    s.title = r.text(0, 28);
    let orders = r.bytes(0x60, ordnum);
    s.order = orders.iter().filter(|&&o| o < 254).map(|&o| o as usize).collect();
    let paras = 0x60 + ordnum;
    for k in 0..insnum {
        let h = r.u16(paras + k * 2)? * 16;
        let mut inst = blank(r.text(h + 0x30, 28));
        if r.u8(h)? == 1 {
            let offset = ((r.u8(h + 0x0d)? as usize) << 16 | r.u16(h + 0x0e)?) * 16;
            let len = r.u32(h + 0x10)?;
            let flags = r.u8(h + 0x1f)?;
            if flags & 2 != 0 {
                notes.push("Échantillons stéréo : seule la voie gauche est gardée".into());
            }
            let data = pcm(&r, offset, len, flags & 4 != 0, signed, false);
            inst.volume = r.u8(h + 0x1c)?.min(64);
            if flags & 1 != 0 {
                let (ls, le) = (r.u32(h + 0x14)?, r.u32(h + 0x18)?);
                if le > ls && le <= data.len() {
                    inst.loop_start = ls as u32;
                    inst.loop_len = (le - ls) as u32;
                }
            }
            inst.tune(r.u32(h + 0x20)?.max(1) as f64);
            inst.set_samples(&data);
        }
        s.instruments.push(inst);
    }
    let mut lost = false;
    for k in 0..patnum {
        let at = r.u16(paras + insnum * 2 + k * 2)? * 16;
        let mut p = Pattern::empty(64);
        if at > 0 {
            let data = r.bytes(at + 2, r.u16(at).unwrap_or(0));
            let (mut i, mut row) = (0, 0);
            while i < data.len() && row < 64 {
                let what = data[i];
                i += 1;
                if what == 0 {
                    row += 1;
                    continue;
                }
                let mut c = [0u8; 5];
                if what & 32 != 0 {
                    let n = *data.get(i).unwrap_or(&255);
                    c[0] = match n {
                        255 => 0,
                        254 => KEY_OFF,
                        n => ((n >> 4) * 12 + (n & 15) + 1).min(96),
                    };
                    c[1] = *data.get(i + 1).unwrap_or(&0);
                    i += 2;
                }
                if what & 64 != 0 {
                    c[2] = 0x10 + data.get(i).copied().unwrap_or(0).min(64);
                    i += 1;
                }
                if what & 128 != 0 {
                    let (cmd, param) = (*data.get(i).unwrap_or(&0), *data.get(i + 1).unwrap_or(&0));
                    i += 2;
                    if cmd > 0 {
                        match letter(cmd, param, false) {
                            Some((f, v)) => (c[3], c[4]) = (f, v),
                            None => lost = true,
                        }
                    }
                }
                if let Some(ch) = map[(what & 31) as usize] {
                    if c != [0; 5] {
                        p.set(row, ch, c);
                    }
                }
            }
        }
        s.patterns.push(p);
    }
    if lost {
        notes.push("Certains effets sans équivalent XM ont été retirés".into());
    }
    Ok(s)
}
pub(super) fn import_it(b: &[u8], notes: &mut Vec<String>) -> Result<Song, String> {
    let r = Reader(b);
    let (ordnum, insnum, smpnum, patnum) = (r.u16(0x20)?, r.u16(0x22)?, r.u16(0x24)?, r.u16(0x26)?);
    let instrument_mode = r.u16(0x2c)? & 4 != 0;
    let mut s = song(64, r.u8(0x32)?.max(1), r.u8(0x33)?.max(32));
    s.title = r.text(4, 26);
    s.order = r
        .bytes(0xc0, ordnum)
        .iter()
        .take_while(|&&o| o != 255)
        .filter(|&&o| o < 254)
        .map(|&o| o as usize)
        .collect();
    let ins_at = 0xc0 + ordnum;
    let smp_at = ins_at + insnum * 4;
    let pat_at = smp_at + smpnum * 4;
    let mut samples = vec![];
    for k in 0..smpnum {
        let h = r.u32(smp_at + k * 4)?;
        let mut inst = blank(r.text(h + 0x14, 26));
        let flags = r.u8(h + 0x12)?;
        if flags & 1 != 0 {
            if flags & 8 != 0 {
                notes.push("Échantillons IT compressés remplacés par du silence".into());
            } else {
                let len = r.u32(h + 0x30)?;
                let data = pcm(
                    &r,
                    r.u32(h + 0x48)?,
                    len,
                    flags & 2 != 0,
                    r.u8(h + 0x2e)? & 1 != 0,
                    false,
                );
                if flags & 4 != 0 {
                    notes.push("Échantillons stéréo : seule la voie gauche est gardée".into());
                }
                if flags & 16 != 0 {
                    let (ls, le) = (r.u32(h + 0x34)?, r.u32(h + 0x38)?);
                    if le > ls && le <= data.len() {
                        inst.loop_start = ls as u32;
                        inst.loop_len = (le - ls) as u32;
                    }
                    if flags & 64 != 0 {
                        notes.push("Boucles aller-retour jouées en boucle simple".into());
                    }
                }
                inst.set_samples(&data);
            }
            inst.volume = r.u8(h + 0x13)?.min(64);
            inst.tune(r.u32(h + 0x3c)?.max(1) as f64);
        }
        samples.push(inst);
    }
    if instrument_mode {
        notes.push("Instruments IT : l’échantillon du Do 5 est gardé, sans enveloppes".into());
        for k in 0..insnum {
            let h = r.u32(ins_at + k * 4)?;
            let smp = r.u8(h + 0x40 + 60 * 2 + 1)? as usize;
            let mut inst = samples
                .get(smp.wrapping_sub(1))
                .cloned()
                .unwrap_or_else(|| blank(String::new()));
            let name = r.text(h + 0x20, 26);
            if !name.is_empty() {
                inst.name = name;
            }
            s.instruments.push(inst);
        }
    } else {
        s.instruments = samples;
    }
    let mut lost = false;
    for k in 0..patnum {
        let at = r.u32(pat_at + k * 4)?;
        if at == 0 {
            s.patterns.push(Pattern::empty(64));
            continue;
        }
        let rows = r.u16(at + 2)?.clamp(1, 256);
        let data = r.bytes(at + 8, r.u16(at)?);
        let mut p = Pattern::empty(rows);
        let mut mask = [0u8; 64];
        let mut last = [[0u8; 5]; 64];
        let (mut i, mut row) = (0, 0);
        let next = |i: &mut usize| {
            let v = *data.get(*i).unwrap_or(&0);
            *i += 1;
            v
        };
        while i < data.len() && row < rows {
            let cv = next(&mut i);
            if cv == 0 {
                row += 1;
                continue;
            }
            let ch = ((cv - 1) & 63) as usize;
            if cv & 128 != 0 {
                mask[ch] = next(&mut i);
            }
            let m = mask[ch];
            let mut c = [0u8; 5];
            let (mut note, mut inst, mut vp, mut cmd) = (None, None, None, None);
            if m & 1 != 0 {
                let n = next(&mut i);
                last[ch][0] = n;
                note = Some(n);
            }
            if m & 2 != 0 {
                let n = next(&mut i);
                last[ch][1] = n;
                inst = Some(n);
            }
            if m & 4 != 0 {
                let n = next(&mut i);
                last[ch][2] = n;
                vp = Some(n);
            }
            if m & 8 != 0 {
                let (a, b) = (next(&mut i), next(&mut i));
                last[ch][3] = a;
                last[ch][4] = b;
                cmd = Some((a, b));
            }
            if m & 16 != 0 {
                note = Some(last[ch][0]);
            }
            if m & 32 != 0 {
                inst = Some(last[ch][1]);
            }
            if m & 64 != 0 {
                vp = Some(last[ch][2]);
            }
            if m & 128 != 0 {
                cmd = Some((last[ch][3], last[ch][4]));
            }
            if let Some(n) = note {
                c[0] = match n {
                    0..=119 => (n as i32 - 11).clamp(1, 96) as u8,
                    _ => KEY_OFF,
                };
            }
            c[1] = inst.unwrap_or(0);
            if let Some(v) = vp {
                c[2] = match v {
                    0..=64 => 0x10 + v,
                    65..=74 => 0x90 + (v - 65),
                    75..=84 => 0x80 + (v - 75),
                    85..=94 => 0x70 + (v - 85),
                    95..=104 => 0x60 + (v - 95),
                    128..=192 => 0xc0 + ((v - 128) as u16 * 15 / 64) as u8,
                    _ => 0,
                };
            }
            if let Some((a, b)) = cmd.filter(|c| c.0 > 0) {
                match letter(a, b, true) {
                    Some((f, v)) => (c[3], c[4]) = (f, v),
                    None => lost = true,
                }
            }
            if c != [0; 5] {
                p.set(row, ch, c);
            }
        }
        s.patterns.push(p);
    }
    if lost {
        notes.push("Certains effets sans équivalent XM ont été retirés".into());
    }
    Ok(s)
}
pub(super) fn semis(inst: &Instrument, note: u8) -> f64 {
    note as f64 - 49. + inst.relative as f64 + inst.finetune as f64 / 128.
}
