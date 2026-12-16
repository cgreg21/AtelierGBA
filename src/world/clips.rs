// Animation panel: a timeline of the selected node's clips, docked beside the inspector.
use super::*;
use animation::Edit;
use serde_json::json;

/// Playback and selection survive panel rebuilds, one per scene tab.
#[derive(Default)]
pub(super) struct Timeline {
    clip: RefCell<String>,
    cursor: Cell<usize>,
    /// Playhead in GBA frames, as counted by the ROM.
    at: Cell<f64>,
    playing: Cell<bool>,
    onion: Cell<bool>,
    last: Cell<i64>,
}
/// GBA refresh rate: 16.78 MHz / 280 896 cycles per frame.
const GBA_HZ: f64 = 16_777_216. / 280_896.;
const ANIMATED: [&str; 5] = [
    "Player2D",
    "ActionHero2D",
    "RpgParty",
    "Platformer2D",
    "AnimatedSprite2D",
];

fn paint(c: &gtk::cairo::Context, p: &Value, asset: &str, x: f64, y: f64, scale: f64, alpha: f64) {
    let Some(img) = crate::sprites::image(&p["sprite"][asset]) else {
        return;
    };
    // Les grands sprites gardent leurs proportions dans une case de 16.
    let extent = scale * 16.;
    let scale = extent / img.w.max(img.h) as f64;
    let x = x + (extent - img.w as f64 * scale) / 2.;
    let y = y + (extent - img.h as f64 * scale) / 2.;
    for (i, pixel) in img.px.iter().enumerate() {
        let index = *pixel as usize;
        if index == 0 || index >= COLORS.len() {
            continue;
        }
        let rgb = COLORS[index];
        let channel = |s: u32| ((rgb >> s) & 255) as f64 / 255.;
        c.set_source_rgba(channel(16), channel(8), channel(0), alpha);
        c.rectangle(
            x + (i % img.w) as f64 * scale,
            y + (i / img.w) as f64 * scale,
            scale,
            scale,
        );
        let _ = c.fill();
    }
}
fn seconds(frames: usize) -> String {
    format!("{:.2} s", frames as f64 / GBA_HZ).replace('.', ",")
}

mod composer;
mod frames;
mod panel;
mod transport;
