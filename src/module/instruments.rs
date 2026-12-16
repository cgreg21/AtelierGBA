//! Bibliothèque d’instruments : des sons calculés à la hauteur de Do 4 (8363 Hz), avec attaque
//! et extinction. Les sons tenus bouclent une période de 32 échantillons ; les autres sont
//! joués une seule fois et s’éteignent seuls.
use super::Instrument;
use std::f64::consts::TAU;

const RATE: f64 = 8363.;
/// Période bouclée : à 8363 Hz, 32 échantillons donnent un Do 4 (261 Hz).
const CYCLE: usize = 32;
const DO4: f64 = 261.63;

/// Instruments de la bibliothèque. Les quatre premiers sont les sons par défaut des pistes.
pub fn library() -> Vec<Instrument> {
    vec![
        one_shot("Piano", &piano()),
        one_shot("Basse", &bass()),
        one_shot("Batterie", &drum()),
        sustained("Cordes", &saw_parts(10), 0.35),
        one_shot("Guitare", &guitar()),
        sustained("Flûte", &[(1., 1.), (2., 0.2), (3., 0.05)], 0.12),
        sustained("Orgue", &[(1., 1.), (2., 0.5), (3., 0.3), (4., 0.2)], 0.01),
        one_shot("Cloche", &bell()),
    ]
}

fn len(secs: f64) -> usize {
    (secs * RATE) as usize
}

/// Partiels d’une dent de scie : 1/h pour chaque harmonique h.
fn saw_parts(n: usize) -> Vec<(f64, f64)> {
    (1..=n).map(|h| (h as f64, (h as f64).powf(-1.6))).collect()
}

/// Une période de 32 échantillons, faite des partiels donnés (harmonique, amplitude).
fn cycle(parts: &[(f64, f64)]) -> Vec<f64> {
    (0..CYCLE)
        .map(|i| {
            let t = i as f64 / CYCLE as f64;
            parts.iter().map(|&(h, a)| a * (TAU * h * t).sin()).sum()
        })
        .collect()
}

/// Ramène les valeurs sur 8 bits signés, avec une marge contre l’écrêtage.
fn to_i8(data: &[f64]) -> Vec<i8> {
    let peak = data.iter().fold(0f64, |m, v| m.max(v.abs())).max(1e-9);
    data.iter().map(|v| (v / peak * 100.).round() as i8).collect()
}

fn instrument(name: &str, data: &[f64], loop_start: usize, loop_len: usize) -> Instrument {
    let mut i = Instrument {
        name: name.to_owned(),
        pcm: String::new(),
        volume: 48,
        relative: 0,
        finetune: 0,
        loop_start: loop_start as u32,
        loop_len: loop_len as u32,
        pan: 128,
    };
    i.set_samples(&to_i8(data));
    i
}

/// Son joué une fois jusqu’au bout : il s’éteint de lui-même.
fn one_shot(name: &str, data: &[f64]) -> Instrument {
    instrument(name, data, 0, 0)
}

/// Son tenu : une attaque en fondu, puis une période bouclée tant que la note dure.
fn sustained(name: &str, parts: &[(f64, f64)], attack_secs: f64) -> Instrument {
    let body = cycle(parts);
    let k = ((attack_secs * RATE) as usize / CYCLE).max(1) * CYCLE;
    let mut data: Vec<f64> = (0..k).map(|i| body[i % CYCLE] * i as f64 / k as f64).collect();
    data.extend(&body);
    instrument(name, &data, k, CYCLE)
}

/// Piano : partiels qui s’éteignent à des vitesses différentes, attaque très courte.
fn piano() -> Vec<f64> {
    (0..len(1.8))
        .map(|i| {
            let t = i as f64 / RATE;
            let tone: f64 = (1..=8)
                .map(|h| {
                    let h = h as f64;
                    h.powf(-1.2) * (TAU * DO4 * h * t).sin() * (-t * (1.2 + 0.6 * h)).exp()
                })
                .sum();
            tone * (1. - (-t * 400.).exp())
        })
        .collect()
}

/// Basse : une octave sous le Do 4, son rond qui s’assombrit en s’éteignant.
fn bass() -> Vec<f64> {
    (0..len(1.4))
        .map(|i| {
            let t = i as f64 / RATE;
            let tone: f64 = (1..=6)
                .map(|h| {
                    let h = h as f64;
                    h.powf(-0.8) * (TAU * DO4 / 2. * h * t).sin() * (-t * (2. + 0.6 * h * h)).exp()
                })
                .sum();
            tone * (1. - (-t * 300.).exp())
        })
        .collect()
}

/// Batterie : un coup de caisse, bruit et grave qui tombe.
fn drum() -> Vec<f64> {
    let mut x: u32 = 0x9E37_79B9;
    let mut lp = 0.;
    (0..len(0.5))
        .map(|i| {
            let t = i as f64 / RATE;
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            // Bruit filtré : moins de souffle que le bruit blanc brut.
            let white = (x >> 8) as f64 / (1u32 << 23) as f64 - 1.;
            lp += 0.25 * (white - lp);
            0.45 * lp * (-t * 12.).exp() + (TAU * 150. * t).sin() * (-t * 18.).exp()
        })
        .collect()
}

/// Guitare pincée : attaque rapide, aigus qui disparaissent vite.
fn guitar() -> Vec<f64> {
    (0..len(1.6))
        .map(|i| {
            let t = i as f64 / RATE;
            let tone: f64 = (1..=10)
                .map(|h| {
                    let h = h as f64;
                    h.powf(-1.8) * (TAU * DO4 * h * t).sin() * (-t * (3. + 0.8 * h)).exp()
                })
                .sum();
            tone * (1. - (-t * 800.).exp())
        })
        .collect()
}

/// Cloche : partiels non harmoniques, qui sonnent longtemps.
fn bell() -> Vec<f64> {
    const PARTIALS: [(f64, f64, f64); 4] = [(1., 1., 3.), (2.76, 0.6, 2.), (5.4, 0.35, 3.5), (8.93, 0.2, 5.)];
    (0..len(2.2))
        .map(|i| {
            let t = i as f64 / RATE;
            PARTIALS
                .iter()
                .map(|&(r, a, d)| a * (TAU * DO4 * r * t).sin() * (-t * d).exp())
                .sum()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_loops_fit_their_samples() {
        let all = library();
        assert_eq!(all.len(), 8);
        for i in all {
            let n = i.samples().len() as u32;
            assert!(n > 0, "{}", i.name);
            assert!(i.loop_start + i.loop_len <= n, "{}", i.name);
        }
    }
}
