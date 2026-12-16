//! Aimantation, graduations et guides de la vue 2D, sans interface.
use crate::scene::order;
use serde_json::Value;
use std::cell::Cell;

/// Épaisseur des règles, en pixels d’écran.
pub(crate) const RULER: f64 = 18.;

pub(crate) const SELECT: u8 = 0;
pub(crate) const MOVE: u8 = 1;
pub(crate) const ROTATE: u8 = 2;
pub(crate) const SCALE: u8 = 3;

/// Réglages de la barre « Aimantation » de la vue.
pub(crate) struct Snap {
    pub rotation: Cell<i64>,
    pub scale: Cell<i64>,
    pub guides: Cell<bool>,
    pub rulers: Cell<bool>,
}
impl Default for Snap {
    fn default() -> Self {
        Self {
            rotation: Cell::new(15),
            scale: Cell::new(10),
            guides: Cell::new(true),
            rulers: Cell::new(true),
        }
    }
}

pub(crate) fn snap_to(value: f64, step: i64) -> i64 {
    if step <= 1 {
        value.round() as i64
    } else {
        (value / step as f64).round() as i64 * step
    }
}

/// Angle ramené dans [-180, 180[ : 270° devient -90°.
pub(crate) fn wrap(deg: i64) -> i64 {
    (deg + 180).rem_euclid(360) - 180
}

/// Pas des graduations : au moins 50 pixels d’écran entre deux nombres.
pub(crate) fn ruler_step(scale: f64) -> f64 {
    let mut step = 8.;
    while step * scale < 50. {
        step *= 2.;
    }
    step
}

/// Guides de la scène, rangés sur la racine comme `editor_locked` sur un nœud :
/// `editor_guides: {"x": [...], "y": [...]}` (x : guides verticaux).
pub(crate) fn guides(nodes: &Value) -> (Vec<i64>, Vec<i64>) {
    let Some(root) = order(nodes).ok().and_then(|n| n.into_iter().next()) else {
        return (vec![], vec![]);
    };
    let read = |axis: &str| {
        nodes[&root]["editor_guides"][axis]
            .as_array()
            .map(|a| a.iter().filter_map(Value::as_i64).collect())
            .unwrap_or_default()
    };
    (read("x"), read("y"))
}
