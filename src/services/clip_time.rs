//! Durée lisible d’une animation, sans interface.

pub(crate) const GBA_HZ: f64 = 16_777_216. / 280_896.;

pub(crate) fn seconds(frames: usize) -> String {
    format!("{:.2} s", frames as f64 / GBA_HZ).replace('.', ",")
}
