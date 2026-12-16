use super::*;
/// Lit un module MOD, S3M, XM ou IT ; renvoie le morceau et les pertes éventuelles.
pub fn import(b: &[u8]) -> Result<(Song, Vec<String>), String> {
    let mut notes = vec![];
    let mut s = if b.starts_with(b"Extended Module: ") {
        import_xm(b, &mut notes)?
    } else if b.starts_with(b"IMPM") {
        import_it(b, &mut notes)?
    } else if b.get(0x2c..0x30) == Some(b"SCRM") {
        import_s3m(b, &mut notes)?
    } else {
        import_mod(b, &mut notes)?
    };
    // Butano joue 16 pistes au plus : les pistes vides en trop disparaissent,
    // les autres sont coupées avec un avertissement.
    let used: Vec<usize> = (0..s.channels)
        .filter(|&c| s.patterns.iter().any(|p| p.steps.iter().any(|st| st.1 as usize == c)))
        .collect();
    if used.len() < s.channels {
        let map: Vec<Option<usize>> = (0..s.channels).map(|c| used.iter().position(|&u| u == c)).collect();
        for p in &mut s.patterns {
            p.steps.retain_mut(|st| match map[st.1 as usize] {
                Some(n) => {
                    st.1 = n as u8;
                    true
                }
                None => false,
            });
        }
        s.channels = used.len().max(1);
    }
    if s.channels > MAX_CHANNELS {
        notes.push(format!(
            "{} pistes : seules les {MAX_CHANNELS} premières sont gardées",
            s.channels
        ));
        for p in &mut s.patterns {
            p.steps.retain(|st| (st.1 as usize) < MAX_CHANNELS);
        }
        s.channels = MAX_CHANNELS;
    }
    if s.patterns.len() > 128 {
        return Err("Plus de 128 motifs".into());
    }
    s.order.retain(|&p| p < s.patterns.len());
    if s.order.is_empty() {
        s.order.push(0);
    }
    s.order.truncate(256);
    s.restart = s.restart.min(s.order.len() - 1);
    s.speed = s.speed.clamp(1, 31);
    s.bpm = s.bpm.max(32);
    for i in &mut s.instruments {
        let mut data = i.samples();
        if data.len() > MAX_SAMPLE {
            notes.push(format!("{} raccourci à {MAX_SAMPLE} échantillons", i.name));
            data.truncate(MAX_SAMPLE);
            i.set_samples(&data);
        }
        i.volume = i.volume.min(64);
    }
    check(&s)?;
    notes.sort();
    notes.dedup();
    Ok((s, notes))
}
pub(super) fn song(channels: usize, speed: u8, bpm: u8) -> Song {
    Song {
        module: 1,
        title: String::new(),
        channels,
        speed,
        bpm,
        order: vec![],
        restart: 0,
        patterns: vec![],
        instruments: vec![],
    }
}
pub(super) fn blank(name: String) -> Instrument {
    Instrument {
        name,
        pcm: String::new(),
        volume: 64,
        relative: 0,
        finetune: 0,
        loop_start: 0,
        loop_len: 0,
        pan: 128,
    }
}
/// Échantillon 8 ou 16 bits, signé ou non, ramené en 8 bits signé.
pub(super) fn pcm(r: &Reader, at: usize, frames: usize, sixteen: bool, signed: bool, delta: bool) -> Vec<i8> {
    let mut out = Vec::with_capacity(frames);
    let raw = r.bytes(at, frames * if sixteen { 2 } else { 1 });
    let mut last: i32 = 0;
    if sixteen {
        for c in raw.chunks_exact(2) {
            let mut v = i16::from_le_bytes([c[0], c[1]]) as i32;
            if !signed {
                v -= 32768;
            }
            if delta {
                v = (last + v) as i16 as i32;
                last = v;
            }
            out.push((v >> 8) as i8);
        }
    } else {
        for &c in raw {
            let mut v = if signed { c as i8 as i32 } else { c as i32 - 128 };
            if delta {
                v = (last + v) as i8 as i32;
                last = v;
            }
            out.push(v as i8);
        }
    }
    out
}
pub(super) fn import_xm(b: &[u8], notes: &mut Vec<String>) -> Result<Song, String> {
    let r = Reader(b);
    let hsize = r.u32(60)?;
    let mut s = song(r.u16(68)?, r.u16(76)?.min(31) as u8, r.u16(78)?.min(255) as u8);
    s.title = r.text(17, 20);
    if r.u16(74)? & 1 == 0 {
        notes.push("Fréquences Amiga converties en fréquences linéaires".into());
    }
    let len = r.u16(64)?.min(256);
    s.order = (0..len)
        .map(|i| r.u8(80 + i).map(|x| x as usize))
        .collect::<Result<_, _>>()?;
    s.restart = r.u16(66)?;
    let mut at = 60 + hsize;
    for _ in 0..r.u16(70)? {
        let hlen = r.u32(at)?;
        let rows = r.u16(at + 5)?;
        let size = r.u16(at + 7)?;
        let mut p = Pattern::empty(rows.clamp(1, 256));
        let data = r.bytes(at + hlen, size);
        let mut i = 0;
        'rows: for row in 0..rows {
            for ch in 0..s.channels {
                if size == 0 || i >= data.len() {
                    break 'rows;
                }
                let mut c = [0u8; 5];
                if data[i] & 0x80 != 0 {
                    let flag = data[i];
                    i += 1;
                    for (k, v) in c.iter_mut().enumerate() {
                        if flag & (1 << k) != 0 {
                            *v = *data.get(i).unwrap_or(&0);
                            i += 1;
                        }
                    }
                } else {
                    for v in c.iter_mut() {
                        *v = *data.get(i).unwrap_or(&0);
                        i += 1;
                    }
                }
                if c[0] > KEY_OFF {
                    c[0] = 0;
                }
                if c[3] > 35 {
                    c[3] = 0;
                    c[4] = 0;
                }
                if row < p.rows && c != [0; 5] {
                    p.steps.push(Step(row as u16, ch as u8, c[0], c[1], c[2], c[3], c[4]));
                }
            }
        }
        s.patterns.push(p);
        at += hlen + size;
    }
    let count = r.u16(72)?;
    for _ in 0..count {
        let isize = r.u32(at)?;
        let mut inst = blank(r.text(at + 4, 22));
        let n = r.u16(at + 27)?;
        if n == 0 {
            s.instruments.push(inst);
            at += isize;
            continue;
        }
        let shsize = r.u32(at + 29)?;
        let pick = (r.u8(at + 33 + 48)? as usize).min(n - 1);
        if n > 1 {
            notes.push("Instruments à plusieurs échantillons : seul celui du Do 4 est gardé".into());
        }
        if r.u8(at + 233)? & 1 != 0 {
            notes.push("Enveloppes de volume non conservées".into());
        }
        let mut data_at = at + isize + n * shsize;
        for k in 0..n {
            let h = at + isize + k * shsize;
            let len = r.u32(h)?;
            if k == pick {
                let kind = r.u8(h + 14)?;
                let sixteen = kind & 16 != 0;
                let unit = if sixteen { 2 } else { 1 };
                let data = pcm(&r, data_at, len / unit, sixteen, true, true);
                inst.volume = r.u8(h + 12)?;
                inst.finetune = r.u8(h + 13)? as i8;
                inst.pan = r.u8(h + 15)?;
                inst.relative = r.u8(h + 16)? as i8;
                if kind & 3 == 2 {
                    notes.push("Boucles aller-retour jouées en boucle simple".into());
                }
                if kind & 3 != 0 {
                    inst.loop_start = (r.u32(h + 4)? / unit) as u32;
                    inst.loop_len = (r.u32(h + 8)? / unit) as u32;
                }
                if inst.name.is_empty() {
                    inst.name = r.text(h + 18, 22);
                }
                inst.set_samples(&data);
            }
            data_at += len;
        }
        s.instruments.push(inst);
        at = data_at;
    }
    Ok(s)
}
pub(super) fn import_mod(b: &[u8], notes: &mut Vec<String>) -> Result<Song, String> {
    let r = Reader(b);
    let tag = r.bytes(1080, 4);
    let channels = match tag {
        b"M.K." | b"M!K!" | b"FLT4" | b"4CHN" => 4,
        b"6CHN" => 6,
        b"8CHN" | b"FLT8" | b"OCTA" | b"CD81" => 8,
        [a, b'C', b'H', b'N'] if a.is_ascii_digit() => (a - b'0') as usize,
        [a, c, b'C', b'H'] if a.is_ascii_digit() && c.is_ascii_digit() => ((a - b'0') * 10 + c - b'0') as usize,
        _ => return Err("Format inconnu · MOD, S3M, XM ou IT attendus".into()),
    };
    let mut s = song(channels, 6, 125);
    s.title = r.text(0, 20);
    let len = (r.u8(950)? as usize).clamp(1, 128);
    let table = r.bytes(952, 128);
    s.order = table[..len].iter().map(|&x| x as usize).collect();
    let count = table.iter().copied().max().unwrap_or(0) as usize + 1;
    let mut at = 1084;
    for _ in 0..count {
        let mut p = Pattern::empty(64);
        for row in 0..64 {
            for ch in 0..channels {
                let i = at + (row * channels + ch) * 4;
                let c = r.bytes(i, 4);
                if c.len() < 4 {
                    return Err(short());
                }
                let inst = (c[0] & 0xf0) | (c[2] >> 4);
                let period = ((c[0] as usize & 15) << 8) | c[1] as usize;
                let note = if period == 0 {
                    0
                } else {
                    (49. + 12. * (428. / period as f64).log2()).round().clamp(1., 96.) as u8
                };
                let (fx, param) = (c[2] & 15, c[3]);
                p.set(row, ch, [note, inst, 0, fx, param]);
            }
        }
        s.patterns.push(p);
        at += 64 * channels * 4;
    }
    for k in 0..31 {
        let h = 20 + k * 30;
        let mut inst = blank(r.text(h, 22));
        let len = r.be16(h + 22)? * 2;
        inst.finetune = (((r.u8(h + 24)? & 15) as i8) << 4) >> 4 << 4;
        inst.volume = r.u8(h + 25)?.min(64);
        let (ls, ll) = (r.be16(h + 26)? * 2, r.be16(h + 28)? * 2);
        let data = pcm(&r, at, len, false, true, false);
        at += len;
        if ll > 2 && ls + ll <= data.len() {
            inst.loop_start = ls as u32;
            inst.loop_len = ll as u32;
        }
        inst.set_samples(&data);
        s.instruments.push(inst);
    }
    while s.instruments.last().is_some_and(|i| i.pcm.is_empty())
        && !s
            .patterns
            .iter()
            .any(|p| p.steps.iter().any(|st| st.3 as usize == s.instruments.len()))
    {
        s.instruments.pop();
    }
    if b.len() < at {
        notes.push("Échantillons tronqués".into());
    }
    Ok(s)
}
