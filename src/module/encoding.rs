use super::*;
pub fn encode64(b: &[u8]) -> String {
    let mut out = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            out.push(if i <= c.len() {
                B64[(n >> (18 - 6 * i) & 63) as usize] as char
            } else {
                '='
            });
        }
    }
    out
}
pub fn decode64(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    let (mut acc, mut bits) = (0u32, 0);
    for c in s.bytes() {
        let Some(v) = B64.iter().position(|&x| x == c) else {
            continue;
        };
        acc = acc << 6 | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    out
}
pub(super) fn put_str(b: &mut Vec<u8>, s: &str, len: usize) {
    let mut bytes: Vec<u8> = s
        .chars()
        .map(|c| if (c as u32) < 256 { c as u32 as u8 } else { b'?' })
        .take(len)
        .collect();
    bytes.resize(len, 0);
    b.extend(bytes);
}
/// Module FastTracker 2 (XM), fréquences linéaires, lu par Maxmod.
pub fn xm(s: &Song) -> Vec<u8> {
    let mut b = b"Extended Module: ".to_vec();
    put_str(&mut b, &s.title, 20);
    b.push(0x1a);
    put_str(&mut b, "Atelier GBA", 20);
    b.extend(0x0104u16.to_le_bytes());
    b.extend(276u32.to_le_bytes());
    for v in [
        s.order.len(),
        s.restart,
        s.channels,
        s.patterns.len(),
        s.instruments.len(),
        1,
        s.speed as usize,
        s.bpm as usize,
    ] {
        b.extend((v as u16).to_le_bytes());
    }
    let mut order = [0u8; 256];
    for (i, &p) in s.order.iter().enumerate() {
        order[i] = p as u8;
    }
    b.extend(order);
    for p in &s.patterns {
        let mut data = vec![];
        for row in 0..p.rows {
            for ch in 0..s.channels {
                let c = p.get(row, ch);
                let mut flag = 0x80u8;
                for (i, v) in c.iter().enumerate() {
                    if *v != 0 {
                        flag |= 1 << i;
                    }
                }
                data.push(flag);
                data.extend(c.iter().filter(|v| **v != 0));
            }
        }
        b.extend(9u32.to_le_bytes());
        b.push(0);
        b.extend((p.rows as u16).to_le_bytes());
        b.extend((data.len() as u16).to_le_bytes());
        b.extend(data);
    }
    for i in &s.instruments {
        let data = i.samples();
        if data.is_empty() {
            b.extend(29u32.to_le_bytes());
            put_str(&mut b, &i.name, 22);
            b.push(0);
            b.extend(0u16.to_le_bytes());
            continue;
        }
        b.extend(263u32.to_le_bytes());
        put_str(&mut b, &i.name, 22);
        b.push(0);
        b.extend(1u16.to_le_bytes());
        b.extend(40u32.to_le_bytes());
        b.extend([0u8; 96]);
        b.extend([0u8; 96]);
        b.extend([0u8; 14]);
        b.extend(0u16.to_le_bytes());
        b.extend([0u8; 22]);
        let looped = i.loop_len > 0;
        b.extend((data.len() as u32).to_le_bytes());
        b.extend((if looped { i.loop_start } else { 0 }).to_le_bytes());
        b.extend((if looped { i.loop_len } else { 0 }).to_le_bytes());
        b.push(i.volume);
        b.push(i.finetune as u8);
        b.push(looped as u8);
        b.push(i.pan);
        b.push(i.relative as u8);
        b.push(0);
        put_str(&mut b, &i.name, 22);
        let mut last = 0i8;
        for &x in &data {
            b.push(x.wrapping_sub(last) as u8);
            last = x;
        }
    }
    b
}

impl Reader<'_> {
    pub(super) fn u8(&self, i: usize) -> Result<u8, String> {
        self.0.get(i).copied().ok_or_else(short)
    }
    pub(super) fn u16(&self, i: usize) -> Result<usize, String> {
        Ok(u16::from_le_bytes(self.0.get(i..i + 2).ok_or_else(short)?.try_into().unwrap()) as usize)
    }
    pub(super) fn u32(&self, i: usize) -> Result<usize, String> {
        Ok(u32::from_le_bytes(self.0.get(i..i + 4).ok_or_else(short)?.try_into().unwrap()) as usize)
    }
    pub(super) fn be16(&self, i: usize) -> Result<usize, String> {
        Ok(u16::from_be_bytes(self.0.get(i..i + 2).ok_or_else(short)?.try_into().unwrap()) as usize)
    }
    pub(super) fn text(&self, i: usize, len: usize) -> String {
        let raw = self.0.get(i..(i + len).min(self.0.len())).unwrap_or(&[]);
        raw.iter()
            .take_while(|&&c| c != 0)
            .map(|&c| {
                if (32..127).contains(&c) || c >= 160 {
                    c as char
                } else {
                    ' '
                }
            })
            .collect::<String>()
            .trim()
            .chars()
            .take(22)
            .collect()
    }
    pub(super) fn bytes(&self, i: usize, len: usize) -> &[u8] {
        let end = (i + len).min(self.0.len());
        self.0.get(i.min(end)..end).unwrap_or(&[])
    }
}
pub(super) fn short() -> String {
    "Fichier tronqué".into()
}
