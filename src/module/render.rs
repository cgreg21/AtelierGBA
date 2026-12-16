use super::*;
/// Rendu 16 kHz 8 bits, comme le mixeur de Butano : sert à l’écoute dans l’atelier.
pub fn render(s: &Song, o: &Options) -> Rendered {
    let pcm: Vec<Vec<i8>> = s.instruments.iter().map(Instrument::samples).collect();
    let mut voices = vec![Voice::default(); s.channels];
    let mut out: Vec<u8> = vec![];
    let mut rows = vec![];
    let (mut ord, mut row) = (o.start.min(s.order.len() - 1), 0);
    let (mut speed, mut bpm) = (s.speed as usize, s.bpm as f64);
    let mut seen = HashSet::new();
    let gain = 1.1 / (s.channels as f32).sqrt().max(1.);
    let limit = o.seconds * RATE as usize;
    while ord < s.order.len() && out.len() < limit {
        let pat = &s.patterns[s.order[ord]];
        if row >= pat.rows {
            if o.single {
                break;
            }
            ord += 1;
            row = 0;
            continue;
        }
        if !seen.insert((ord, row)) {
            break;
        }
        rows.push((ord, row, out.len()));
        let (mut jump, mut brk) = (None, None);
        for (ch, v) in voices.iter_mut().enumerate() {
            let [note, inst, vol, fx, param] = pat.get(row, ch);
            v.fx = fx;
            v.param = param;
            v.volcol = vol;
            v.cut = None;
            if inst > 0 && (inst as usize) <= s.instruments.len() {
                v.inst = inst as usize;
                v.vol = s.instruments[v.inst - 1].volume as i32;
            }
            let instrument = v.inst.checked_sub(1).and_then(|i| s.instruments.get(i));
            match note {
                KEY_OFF => v.on = false,
                1..=96 => {
                    if let Some(i) = instrument {
                        if fx == 3 || vol >> 4 == 0xf {
                            v.target = semis(i, note);
                        } else {
                            v.pitch = semis(i, note);
                            v.target = v.pitch;
                            v.pos = if fx == 9 { param as f64 * 256. } else { 0. };
                            v.on = true;
                        }
                    }
                }
                _ => (),
            }
            match vol {
                0x10..=0x50 => v.vol = vol as i32 - 0x10,
                0x80..=0x8f => v.vol -= (vol & 15) as i32,
                0x90..=0x9f => v.vol += (vol & 15) as i32,
                _ => (),
            }
            match fx {
                0xb => jump = Some(param as usize),
                0xd => brk = Some((param >> 4) as usize * 10 + (param & 15) as usize),
                0xf if param > 0 && param < 32 => speed = param as usize,
                0xf if param >= 32 => bpm = param as f64,
                0xc => v.vol = param.min(64) as i32,
                1 if param > 0 => v.up = param,
                2 if param > 0 => v.down = param,
                3 if param > 0 => v.porta = param,
                0xa if param > 0 => v.slide = param,
                0xe => match param >> 4 {
                    1 => v.pitch += (param & 15) as f64 / 16.,
                    2 => v.pitch -= (param & 15) as f64 / 16.,
                    0xa => v.vol += (param & 15) as i32,
                    0xb => v.vol -= (param & 15) as i32,
                    0xc => v.cut = Some((param & 15) as usize),
                    _ => (),
                },
                _ => (),
            }
            v.vol = v.vol.clamp(0, 64);
        }
        let tick_len = (RATE * 2.5 / bpm) as usize;
        for tick in 0..speed {
            for v in voices.iter_mut() {
                if tick > 0 {
                    match v.fx {
                        1 => v.pitch += v.up as f64 / 16.,
                        2 => v.pitch -= v.down as f64 / 16.,
                        3 => {
                            let d = v.porta as f64 / 16.;
                            v.pitch = if v.pitch < v.target {
                                (v.pitch + d).min(v.target)
                            } else {
                                (v.pitch - d).max(v.target)
                            };
                        }
                        5 | 6 | 0xa => {
                            let (up, down) = ((v.slide >> 4) as i32, (v.slide & 15) as i32);
                            v.vol += if up > 0 { up } else { -down };
                        }
                        _ => (),
                    }
                    match v.volcol >> 4 {
                        6 => v.vol -= (v.volcol & 15) as i32,
                        7 => v.vol += (v.volcol & 15) as i32,
                        _ => (),
                    }
                    v.vol = v.vol.clamp(0, 64);
                }
                if v.cut == Some(tick) {
                    v.vol = 0;
                }
            }
            let arp: Vec<f64> = voices
                .iter()
                .map(|v| {
                    if v.fx == 0 && v.param != 0 {
                        [0, v.param >> 4, v.param & 15][tick % 3] as f64
                    } else {
                        0.
                    }
                })
                .collect();
            let steps: Vec<f64> = voices
                .iter()
                .zip(&arp)
                .map(|(v, a)| 8363. * 2f64.powf((v.pitch + a) / 12.) / RATE)
                .collect();
            for _ in 0..tick_len {
                let mut mix = 0f32;
                for (ch, v) in voices.iter_mut().enumerate() {
                    if !v.on || v.inst == 0 || o.mute >> ch & 1 == 1 {
                        continue;
                    }
                    let (data, inst) = (&pcm[v.inst - 1], &s.instruments[v.inst - 1]);
                    let mut i = v.pos as usize;
                    if inst.loop_len > 0 {
                        let end = (inst.loop_start + inst.loop_len) as usize;
                        if i >= end {
                            v.pos = inst.loop_start as f64 + (v.pos - end as f64) % inst.loop_len as f64;
                            i = v.pos as usize;
                        }
                    }
                    let Some(&x) = data.get(i) else {
                        v.on = false;
                        continue;
                    };
                    mix += x as f32 * v.vol as f32 / 64.;
                    v.pos += steps[ch];
                }
                out.push((128. + mix * gain).clamp(0., 255.) as u8);
            }
        }
        if jump.is_some() || brk.is_some() {
            let next = jump.unwrap_or(ord + 1);
            if o.single && next != ord {
                break;
            }
            ord = next;
            row = brk.unwrap_or(0);
        } else {
            row += 1;
        }
    }
    Rendered {
        wav: crate::tracker::pcm(&out),
        rows,
    }
}
/// Une note seule de l’instrument, pour l’entendre en la saisissant.
pub fn preview_note(s: &Song, inst: usize, note: u8) -> Vec<u8> {
    let mut one = s.clone();
    one.channels = 1;
    one.speed = 6;
    one.bpm = 125;
    let mut p = Pattern::empty(8);
    p.set(0, 0, [note, inst as u8, 0, 0, 0]);
    one.patterns = vec![p];
    one.order = vec![0];
    one.restart = 0;
    render(
        &one,
        &Options {
            start: 0,
            single: true,
            mute: 0,
            seconds: 2,
        },
    )
    .wav
}
/// Durée du morceau en secondes, jusqu’à la fin de l’ordre ou au premier retour en arrière.
pub fn duration(s: &Song) -> f64 {
    let (mut ord, mut row, mut speed, mut bpm, mut t) = (0, 0, s.speed as f64, s.bpm as f64, 0.);
    let mut seen = HashSet::new();
    while ord < s.order.len() && seen.insert((ord, row)) {
        let pat = &s.patterns[s.order[ord]];
        if row >= pat.rows {
            ord += 1;
            row = 0;
            continue;
        }
        let (mut jump, mut brk) = (None, None);
        for ch in 0..s.channels {
            let [_, _, _, fx, p] = pat.get(row, ch);
            match fx {
                0xb => jump = Some(p as usize),
                0xd => brk = Some((p >> 4) as usize * 10 + (p & 15) as usize),
                0xf if (1..32).contains(&p) => speed = p as f64,
                0xf if p >= 32 => bpm = p as f64,
                _ => (),
            }
        }
        // Même arrondi que le rendu : un tick dure un nombre entier d’échantillons.
        t += speed * (RATE * 2.5 / bpm).floor() / RATE;
        if jump.is_some() || brk.is_some() {
            ord = jump.unwrap_or(ord + 1);
            row = brk.unwrap_or(0);
        } else {
            row += 1;
        }
    }
    t
}
pub fn sample_bytes(s: &Song) -> usize {
    s.instruments.iter().map(|i| i.samples().len()).sum()
}

fn semis(inst: &Instrument, note: u8) -> f64 {
    note as f64 - 49. + inst.relative as f64 + inst.finetune as f64 / 128.
}
