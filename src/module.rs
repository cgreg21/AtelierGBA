//! Tracker multipiste : morceaux au format des modules que Butano joue avec Maxmod.
//! Le morceau est enregistré dans le projet, exporté en XM pour le jeu, et peut
//! importer des MOD, S3M, XM et IT.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;

/// Butano mixe 16 canaux de musique au plus (`BN_CFG_AUDIO_MAX_MUSIC_CHANNELS`).
pub const MAX_CHANNELS: usize = 16;
pub const KEY_OFF: u8 = 97;
pub const RATE: f64 = 16000.;
const NAMES: [&str; 12] = ["C-", "C#", "D-", "D#", "E-", "F-", "F#", "G-", "G#", "A-", "A#", "B-"];
const MAX_SAMPLE: usize = 262_144;
const MAX_SAMPLES: usize = 2 * 1024 * 1024;

/// Une case : ligne, piste, note, instrument, colonne volume (octet XM), effet, paramètre.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Step(pub u16, pub u8, pub u8, pub u8, pub u8, pub u8, pub u8);

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Pattern {
    pub rows: usize,
    #[serde(default)]
    pub steps: Vec<Step>,
}
impl Pattern {
    pub fn empty(rows: usize) -> Self {
        Pattern { rows, steps: vec![] }
    }
    pub fn get(&self, row: usize, ch: usize) -> [u8; 5] {
        self.steps
            .iter()
            .find(|s| s.0 as usize == row && s.1 as usize == ch)
            .map_or([0; 5], |s| [s.2, s.3, s.4, s.5, s.6])
    }
    pub fn set(&mut self, row: usize, ch: usize, v: [u8; 5]) {
        self.steps.retain(|s| !(s.0 as usize == row && s.1 as usize == ch));
        if v != [0; 5] {
            self.steps
                .push(Step(row as u16, ch as u8, v[0], v[1], v[2], v[3], v[4]));
            self.steps.sort_by_key(|s| (s.0, s.1));
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Instrument {
    pub name: String,
    /// Échantillon 8 bits signé, en base64.
    #[serde(default)]
    pub pcm: String,
    #[serde(default = "full")]
    pub volume: u8,
    /// Demi-tons ajoutés : 0 joue l’échantillon à 8363 Hz pour un Do 4.
    #[serde(default)]
    pub relative: i8,
    #[serde(default)]
    pub finetune: i8,
    #[serde(default)]
    pub loop_start: u32,
    #[serde(default)]
    pub loop_len: u32,
    #[serde(default = "center")]
    pub pan: u8,
}
fn full() -> u8 {
    64
}
fn center() -> u8 {
    128
}
impl Instrument {
    pub fn samples(&self) -> Vec<i8> {
        decode64(&self.pcm).into_iter().map(|b| b as i8).collect()
    }
    pub fn set_samples(&mut self, s: &[i8]) {
        self.pcm = encode64(&s.iter().map(|&x| x as u8).collect::<Vec<_>>());
        let len = s.len() as u32;
        if self.loop_start >= len || self.loop_start + self.loop_len > len {
            self.loop_start = 0;
            self.loop_len = 0;
        }
    }
    /// Règle hauteur et accord fin pour qu’un échantillon à `rate` Hz sonne juste en Do 4.
    pub fn tune(&mut self, rate: f64) {
        let semis = 12. * (rate / 8363.).log2();
        let rel = semis.floor();
        self.relative = rel.clamp(-96., 95.) as i8;
        self.finetune = ((semis - rel) * 128.).round().clamp(-128., 127.) as i8;
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Song {
    pub module: u8,
    #[serde(default)]
    pub title: String,
    pub channels: usize,
    pub speed: u8,
    pub bpm: u8,
    pub order: Vec<usize>,
    #[serde(default)]
    pub restart: usize,
    pub patterns: Vec<Pattern>,
    pub instruments: Vec<Instrument>,
}

pub fn is_song(v: &Value) -> bool {
    v["module"].as_u64() == Some(1)
}
pub fn parse(v: &Value) -> Option<Song> {
    let s: Song = serde_json::from_value(v.clone()).ok()?;
    check(&s).ok()?;
    Some(s)
}
pub fn value(s: &Song) -> Value {
    serde_json::to_value(s).unwrap()
}
pub fn check(s: &Song) -> Result<(), String> {
    if s.module != 1 {
        return Err("Version de morceau inconnue".into());
    }
    if !(1..=MAX_CHANNELS).contains(&s.channels) {
        return Err(format!("De 1 à {MAX_CHANNELS} pistes"));
    }
    if !(1..=31).contains(&s.speed) || s.bpm < 32 {
        return Err("Vitesse de 1 à 31, tempo de 32 à 255".into());
    }
    if !(1..=128).contains(&s.patterns.len()) || !(1..=256).contains(&s.order.len()) {
        return Err("De 1 à 128 motifs, de 1 à 256 positions".into());
    }
    if s.order.iter().any(|&p| p >= s.patterns.len()) || s.restart >= s.order.len() {
        return Err("Ordre des motifs incorrect".into());
    }
    if s.instruments.len() > 128 {
        return Err("128 instruments au plus".into());
    }
    let mut total = 0;
    for i in &s.instruments {
        let len = i.samples().len();
        total += len;
        if len > MAX_SAMPLE || i.volume > 64 || i.name.chars().count() > 22 {
            return Err(format!("Instrument {} incorrect ou trop long", i.name));
        }
        if i.loop_len > 0 && (i.loop_start + i.loop_len) as usize > len {
            return Err(format!("Boucle de {} hors de l’échantillon", i.name));
        }
    }
    if total > MAX_SAMPLES {
        return Err("Échantillons trop lourds · 2 Mio au plus".into());
    }
    for p in &s.patterns {
        if !(1..=256).contains(&p.rows) {
            return Err("Un motif compte de 1 à 256 lignes".into());
        }
        for st in &p.steps {
            if st.0 as usize >= p.rows
                || st.1 as usize >= s.channels
                || st.2 > KEY_OFF
                || st.3 as usize > s.instruments.len()
                || st.5 > 35
            {
                return Err("Case de motif incorrecte".into());
            }
        }
    }
    Ok(())
}
pub fn check_value(v: &Value) -> bool {
    parse(v).is_some()
}

pub fn note_name(n: u8) -> String {
    match n {
        0 => "···".into(),
        KEY_OFF => "===".into(),
        n => format!("{}{}", NAMES[(n as usize - 1) % 12], (n - 1) / 12),
    }
}
pub fn effect_char(fx: u8) -> char {
    std::char::from_digit(fx as u32, 36).unwrap_or('?').to_ascii_uppercase()
}

// ---------------------------------------------------------------- instruments

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Wave {
    Square,
    Pulse,
    Triangle,
    Saw,
    Sine,
    Noise,
}
pub const WAVES: [(Wave, &str); 6] = [
    (Wave::Square, "Carré"),
    (Wave::Pulse, "Impulsion 25 %"),
    (Wave::Triangle, "Triangle"),
    (Wave::Saw, "Dent de scie"),
    (Wave::Sine, "Sinus"),
    (Wave::Noise, "Bruit"),
];
/// Instrument synthétique : un cycle de 64 échantillons en boucle, juste en Do 4.
pub fn synth(w: Wave) -> Instrument {
    let name = WAVES.iter().find(|x| x.0 == w).unwrap().1.to_owned();
    let data: Vec<i8> = if w == Wave::Noise {
        let mut x: u32 = 0x1234_5678;
        (0..4096)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                (x >> 24) as u8 as i8 / 2
            })
            .collect()
    } else {
        (0..64)
            .map(|i| {
                let t = i as f64 / 64.;
                let v = match w {
                    Wave::Square => {
                        if t < 0.5 {
                            1.
                        } else {
                            -1.
                        }
                    }
                    Wave::Pulse => {
                        if t < 0.25 {
                            1.
                        } else {
                            -1.
                        }
                    }
                    Wave::Triangle => 1. - 4. * (t - 0.5).abs(),
                    Wave::Saw => 2. * t - 1.,
                    _ => (t * std::f64::consts::TAU).sin(),
                };
                (v * 90.).round() as i8
            })
            .collect()
    };
    let mut i = Instrument {
        name,
        pcm: String::new(),
        volume: 48,
        relative: if w == Wave::Noise { 0 } else { 12 },
        finetune: 0,
        loop_start: 0,
        loop_len: data.len() as u32,
        pan: 128,
    };
    i.set_samples(&data);
    i
}
/// Morceau neuf : quatre pistes, un motif de 64 lignes, quatre instruments.
pub fn new_song() -> Song {
    Song {
        module: 1,
        title: String::new(),
        channels: 4,
        speed: 6,
        bpm: 125,
        order: vec![0],
        restart: 0,
        patterns: vec![Pattern::empty(64)],
        instruments: [Wave::Square, Wave::Triangle, Wave::Saw, Wave::Noise]
            .into_iter()
            .map(synth)
            .collect(),
    }
}

// ---------------------------------------------------------------- base64

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

// ---------------------------------------------------------------- export XM

// ---------------------------------------------------------------- import

struct Reader<'a>(&'a [u8]);

// ---------------------------------------------------------------- rendu

pub struct Options {
    pub start: usize,
    /// Le motif de la position de départ seulement.
    pub single: bool,
    /// Pistes coupées, un bit par piste.
    pub mute: u32,
    pub seconds: usize,
}
pub struct Rendered {
    pub wav: Vec<u8>,
    /// Position, ligne et premier échantillon de chaque ligne jouée.
    pub rows: Vec<(usize, usize, usize)>,
}
#[derive(Default, Clone)]
struct Voice {
    inst: usize,
    on: bool,
    pos: f64,
    pitch: f64,
    vol: i32,
    target: f64,
    porta: u8,
    slide: u8,
    up: u8,
    down: u8,
    fx: u8,
    param: u8,
    volcol: u8,
    cut: Option<usize>,
}

#[cfg(test)]
mod export_for_rom;
#[cfg(test)]
mod mix_levels;
#[cfg(test)]
mod tests;

mod encoding;
mod formats;
mod import;
mod render;
pub(crate) use self::encoding::{decode64, encode64};

use self::encoding::short;
pub(crate) use self::encoding::xm;
pub(crate) use self::import::import;
use self::import::{blank, pcm, song};

use self::formats::{import_it, import_s3m, semis};
pub(crate) use self::render::{duration, preview_note, render, sample_bytes};
