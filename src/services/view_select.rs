//! Sélection par rectangle et déplacement des nœuds dans la vue, sans interface.
use crate::world::{ancestors, snap, Hit};
use crate::layers;
use serde_json::Value;

type Point = (f64, f64);

pub(crate) struct Item {
    pub(crate) n: String,
    pub(crate) x: i64,
    pub(crate) y: i64,
}

pub(crate) fn region(hits: &[Hit], (x, y): Point, (a, b): Point) -> Vec<String> {
    hits.iter()
        .filter(|h| {
            // Vue infinie : le rectangle de sélection n’est plus limité à l’écran GBA.
            h.x + h.w >= x.min(a) && h.x - h.w <= x.max(a) && h.y + h.h >= y.min(b) && h.y - h.h <= y.max(b)
        })
        .map(|h| h.name.clone())
        .collect()
}

pub(crate) fn movable(nodes: &Value, ids: &[String]) -> Vec<Item> {
    ids.iter()
        .filter(|n| {
            !nodes[*n].is_null()
                && nodes[*n]["editor_locked"] != true
                && !ancestors(nodes, n)
                    .iter()
                    .any(|a| ids.iter().any(|s| s == a) && nodes[*a]["editor_locked"] != true)
        })
        .map(|n| Item {
            n: n.clone(),
            x: nodes[n]["x"].as_i64().unwrap(),
            y: nodes[n]["y"].as_i64().unwrap(),
        })
        .collect()
}

pub(crate) fn delta(items: &[Item], (dx, dy): Point, step: i64, size: layers::Size) -> (i64, i64) {
    let pivot = &items[0];
    let (mut x, mut y) = (
        snap(pivot.x as f64 + dx, step) - pivot.x,
        snap(pivot.y as f64 + dy, step) - pivot.y,
    );
    for i in items {
        x = x.clamp(-240 - i.x, (size.0 as i64 * 16 - 120).max(360) - i.x);
        y = y.clamp(-160 - i.y, (size.1 as i64 * 16 - 80).max(240) - i.y);
    }
    (x, y)
}
