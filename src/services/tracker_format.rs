//! Format des morceaux du tracker et conversions, sans interface.
use crate::project::{self, bytes, wav};
use serde_json::{json, Value};

pub(crate) fn valid_song(v: &Value) -> bool {
    (v["volumes"].is_null()
        || v["volumes"]
            .as_array()
            .is_some_and(|a| a.len() == 3 && a.iter().all(|n| n.as_u64().is_some_and(|x| x <= 64))))
        && v["bpm"].as_u64().is_some_and(|x| (60..=240).contains(&x))
        && v["tracks"].as_array().is_some_and(|tracks| {
            tracks.len() == 3
                && tracks.iter().all(|t| {
                    t.as_array().is_some_and(|a| {
                        (16..=256).contains(&a.len())
                            && a.len() % 16 == 0
                            && a.len() == tracks[0].as_array().unwrap().len()
                            && a.iter().all(|n| n.as_u64().is_some_and(|n| n <= 8))
                    })
                })
        })
        && v["instruments"]
            .as_array()
            .is_some_and(|a| a.len() == 3 && a.iter().all(|x| x.as_u64().is_some_and(|i| i < 3)))
}

pub(crate) fn track(v: &Value, i: usize) -> Vec<u8> {
    bytes(&v["tracks"][i])
}

pub(crate) fn edit(v: &mut Value, i: usize) -> &mut Value {
    &mut v["tracks"][i]
}

pub(crate) fn wave(instrument: usize, i: usize) -> i8 {
    match instrument {
        0 => {
            if i < 16 {
                60
            } else {
                -60
            }
        }
        1 => 60 - (i as i8 - 16).abs() * 7,
        _ => i as i8 * 4 - 62,
    }
}

pub(crate) fn volume(v: &Value, ch: usize) -> u8 {
    v["volumes"][ch].as_u64().unwrap_or(32) as u8
}

pub(crate) fn module(v: &Value) -> Vec<u8> {
    let count = v["tracks"][0].as_array().unwrap().len() / 16;
    let mut b = vec![0; 1084 + 1024 * count];
    b[950] = count as u8;
    b[951] = 0;
    b[1080..1084].copy_from_slice(b"M.K.");
    for i in 0..3 {
        let off = 30 * i;
        b[43 + off] = 16;
        b[45 + off] = 32;
        b[49 + off] = 16;
        b.extend((0..32).map(|j| wave(i, j) as u8));
    }
    for pattern in 0..count {
        b[952 + pattern] = pattern as u8;
        let base = 1084 + pattern * 1024;
        for row in 0..16 {
            for ch in 0..3 {
                let n = v["tracks"][ch][pattern * 16 + row].as_u64().unwrap() as usize;
                let sample = v["instruments"][ch].as_u64().unwrap() as u32 + 1;
                let data = if n == 0 {
                    0xc00
                } else {
                    (project::PERIOD[n] as u32) << 16
                        | sample << 12
                        | match volume(v, ch) {
                            32 => 0,
                            x => 0xc00 | x as u32,
                        }
                };
                let offset = base + row * 16 + ch * 4;
                b[offset..offset + 4].copy_from_slice(&data.to_be_bytes());
            }
        }
        b[base + 14] = 0xf;
        b[base + 15] = v["bpm"].as_u64().unwrap() as u8;
        b[base + 15 * 16 + 14] = 0xd;
    }
    b
}

pub(crate) fn preview(v: &Value) -> Vec<u8> {
    let len = 240000 / v["bpm"].as_u64().unwrap() as usize;
    let mut samples = vec![128i16; len * v["tracks"][0].as_array().unwrap().len()];
    for ch in 0..3 {
        let instrument = v["instruments"][ch].as_u64().unwrap() as usize;
        for (row, n) in track(v, ch).into_iter().enumerate() {
            if n == 0 {
                continue;
            }
            let rate = 3546895.0 / project::PERIOD[n as usize] as f64 / 16000.;
            for i in 0..len {
                let s = &mut samples[row * len + i];
                *s += wave(instrument, (i as f64 * rate) as usize % 32) as i16 * volume(v, ch) as i16 / 64;
            }
        }
    }
    pcm(&samples.into_iter().map(|x| x.clamp(0, 255) as u8).collect::<Vec<_>>())
}

pub(crate) fn pcm(samples: &[u8]) -> Vec<u8> {
    let mut out = wav(&[], false);
    out[4..8].copy_from_slice(&(36 + samples.len() as u32).to_le_bytes());
    out[40..44].copy_from_slice(&(samples.len() as u32).to_le_bytes());
    out.extend(samples);
    out
}

pub(crate) fn sample_valid(v: &Value) -> bool {
    v["gain"].as_u64().is_some_and(|g| g <= 200)
        && v["pcm"].as_array().is_some_and(|a| {
            (1..=160000).contains(&a.len()) && a.iter().all(|n| n.as_u64().is_some_and(|x| x <= 255))
        })
}

pub(crate) fn sample(v: &Value) -> Vec<u8> {
    let gain = v["gain"].as_i64().unwrap();
    pcm(&bytes(&v["pcm"])
        .into_iter()
        .map(|n| (128 + (n as i64 - 128) * gain / 100).clamp(0, 255) as u8)
        .collect::<Vec<_>>())
}

pub(crate) fn convert(b: &[u8]) -> Option<Value> {
    let u16at = |i: usize| Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?) as usize);
    let u32at = |i: usize| Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?) as usize);
    if b.get(..4)? != b"RIFF" || b.get(8..12)? != b"WAVE" {
        return None;
    }
    let mut i = 12;
    let mut fmt = None;
    let mut pcm = None;
    while i + 8 <= b.len() {
        let len = u32at(i + 4)?;
        let body = b.get(i + 8..i + 8 + len)?;
        match &b[i..i + 4] {
            b"fmt " if len >= 16 && u16at(i + 8)? == 1 => {
                fmt = Some((u16at(i + 10)?, u32at(i + 12)?, u16at(i + 22)?))
            }
            b"data" => pcm = Some(body),
            _ => (),
        }
        i += 8 + len + len % 2;
    }
    let (channels, rate, bits) = fmt?;
    if !matches!(channels, 1 | 2) || !(8000..=192000).contains(&rate) || !matches!(bits, 8 | 16) {
        return None;
    }
    let data = pcm?;
    let stride = channels * bits / 8;
    let frames = data.len() / stride;
    if frames == 0 || frames > rate * 10 || data.len() % stride != 0 {
        return None;
    }
    let mono = |frame: usize| {
        let mut sum = 0;
        for ch in 0..channels {
            let j = frame * stride + ch * bits / 8;
            sum += if bits == 8 {
                data[j] as i32 * 256 - 32768
            } else {
                i16::from_le_bytes([data[j], data[j + 1]]) as i32
            };
        }
        sum / channels as i32
    };
    let samples = (0..(frames * 16000 / rate).max(1))
        .map(|n| {
            let first = n * rate / 16000;
            let end = ((n + 1) * rate / 16000).max(first + 1).min(frames);
            let x = (first..end).map(mono).sum::<i32>() / (end - first) as i32;
            ((x + 32768) / 256) as u8
        })
        .collect::<Vec<_>>();
    Some(json!({"pcm":samples,"gain":100}))
}
