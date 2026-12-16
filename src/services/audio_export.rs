//! Export et lecture des modules audio, sans interface.
use crate::music::{audio_edit::{Effect, Selection}, tracker};
use crate::project;
use crate::project::{bytes, wav};
use serde_json::{json, Value};
use std::ops::Range;

pub(crate) fn export(v: &Value, music: bool) -> Vec<u8> {
    match (music, v.is_object()) {
        (true, _) => tracker::module(v),
        (false, true) => tracker::sample(v),
        (false, false) => wav(&bytes(v), false),
    }
}

pub(crate) fn decode_mod(b: &[u8]) -> Option<Value> {
    let count = *b.get(950)? as usize;
    if !(1..=16).contains(&count) || b.len() < 1084 + count * 1024 {
        return None;
    }
    let mut tracks = vec![vec![]; 3];
    let mut instruments = [0, 1, 2];
    let mut volumes = [32; 3];
    for pat in 0..count {
        for row in 0..16 {
            for ch in 0..3 {
                let i = 1084 + pat * 1024 + row * 16 + ch * 4;
                let period = u16::from_be_bytes([b[i], b[i + 1]]);
                let mut note = 0;
                if period != 0 {
                    note = project::PERIOD.iter().position(|&x| x == period)?;
                    let inst = b[i + 2] >> 4;
                    if !(1..=3).contains(&inst) {
                        return None;
                    }
                    instruments[ch] = inst - 1;
                    if b[i + 2] & 15 == 12 {
                        volumes[ch] = b[i + 3];
                    }
                }
                tracks[ch].push(note);
            }
        }
    }
    let v = json!({"bpm":b[1099],"tracks":tracks,"instruments":instruments,"volumes":volumes});
    if !tracker::valid_song(&v) {
        return None;
    }
    (export(&v, true) == b).then_some(v)
}

pub(crate) fn process(v: &Value, range: Range<usize>, fx: Effect) -> Option<Value> {
    let mut data = bytes(&v["pcm"]);
    let selected = data.get_mut(range.clone())?;
    if selected.is_empty() {
        return None;
    }
    let last = selected.len().saturating_sub(1).max(1);
    match fx {
        Effect::Trim => data = selected.to_vec(),
        Effect::Reverse => selected.reverse(),
        Effect::Silence => selected.fill(128),
        Effect::FadeIn | Effect::FadeOut => {
            for (i, s) in selected.iter_mut().enumerate() {
                let weight = if matches!(fx, Effect::FadeIn) { i } else { last - i };
                *s = (128 + (*s as i32 - 128) * weight as i32 / last as i32) as u8;
            }
        }
        Effect::Normalize => {
            let peak = selected.iter().map(|&x| x.abs_diff(128)).max()?.max(1);
            for s in selected {
                *s = (128 + (*s as i32 - 128) * 127 / peak as i32) as u8;
            }
        }
    }
    Some(json!({"pcm":data,"gain":v["gain"]}))
}

pub(crate) fn range(sel: &Selection, len: usize) -> Range<usize> {
    match sel.get() {
        Some((a, b)) if a != b && a.max(b) <= len => a.min(b)..a.max(b),
        _ => 0..len,
    }
}
