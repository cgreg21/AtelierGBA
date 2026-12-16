//! Outils de la vue 2D de Godot : modes Déplacer (W), Tourner (E) et Échelle (S),
//! aimantation de la rotation et de l’échelle, règles et guides.
use super::*;

/// Épaisseur des règles, en pixels d’écran.
pub(super) const RULER: f64 = 18.;

pub(super) const SELECT: u8 = 0;
pub(super) const MOVE: u8 = 1;
pub(super) const ROTATE: u8 = 2;
pub(super) const SCALE: u8 = 3;

/// Réglages de la barre « Aimantation » de la vue.
pub(super) struct Snap {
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

pub(super) fn snap_to(value: f64, step: i64) -> i64 {
    if step <= 1 {
        value.round() as i64
    } else {
        (value / step as f64).round() as i64 * step
    }
}

/// Angle ramené dans [-180, 180[ : 270° devient -90°.
pub(super) fn wrap(deg: i64) -> i64 {
    (deg + 180).rem_euclid(360) - 180
}

/// Pas des graduations : au moins 50 pixels d’écran entre deux nombres.
pub(super) fn ruler_step(scale: f64) -> f64 {
    let mut step = 8.;
    while step * scale < 50. {
        step *= 2.;
    }
    step
}

/// Guides de la scène, rangés sur la racine comme `editor_locked` sur un nœud :
/// `editor_guides: {"x": [...], "y": [...]}` (x : guides verticaux).
pub(super) fn guides(nodes: &Value) -> (Vec<i64>, Vec<i64>) {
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

pub(super) enum Grab {
    Rotate {
        items: Vec<(String, i64)>,
        center: (f64, f64),
        start: (f64, f64),
        changed: bool,
    },
    Scale {
        items: Vec<(String, i64, i64)>,
        center: (f64, f64),
        start: (f64, f64),
        changed: bool,
    },
    /// `vertical` : guide vertical (une abscisse). `index` dans sa liste.
    Guide { vertical: bool, index: usize },
}

impl World {
    pub(super) fn root_name(&self) -> String {
        order(&self.st.data.borrow()["scene"][&self.name])
            .ok()
            .and_then(|n| n.into_iter().next())
            .unwrap_or_default()
    }

    pub(super) fn write_guides(&self, xs: &[i64], ys: &[i64]) {
        let root = self.root_name();
        let mut data = self.st.data.borrow_mut();
        let node = &mut data["scene"][&self.name][&root];
        if let Some(m) = node.as_object_mut() {
            if xs.is_empty() && ys.is_empty() {
                m.shift_remove("editor_guides");
            } else {
                m.insert("editor_guides".into(), serde_json::json!({"x": xs, "y": ys}));
            }
        }
        drop(data);
        self.st.dirty();
        self.canvas.queue_draw();
    }

    /// Centre affiché d’un nœud (dernière image dessinée).
    fn center_of(&self, n: &str) -> Option<(f64, f64)> {
        self.hits.borrow().iter().find(|h| h.name == n).map(|h| (h.x, h.y))
    }

    /// Début d’un geste propre aux outils : règle, guide, rotation, échelle.
    /// `screen` en pixels de la vue, `point` dans le monde.
    pub(super) fn grab(self: &Rc<Self>, screen: (f64, f64), point: (f64, f64), hit: Option<&str>) -> Option<Grab> {
        let t = self.transform();
        if self.snap.rulers.get() {
            let (top, left) = (screen.1 < RULER, screen.0 < RULER);
            if top != left {
                // Comme Godot : tirer depuis la règle du haut crée un guide horizontal.
                self.history.checkpoint();
                let (mut xs, mut ys) = guides(&self.st.data.borrow()["scene"][&self.name]);
                let vertical = left;
                let list = if vertical { &mut xs } else { &mut ys };
                list.push(if vertical { point.0 } else { point.1 }.round() as i64);
                let index = list.len() - 1;
                self.write_guides(&xs, &ys);
                return Some(Grab::Guide { vertical, index });
            }
            if hit.is_none() {
                let (xs, ys) = guides(&self.st.data.borrow()["scene"][&self.name]);
                let near = |g: i64, p: f64| ((g as f64 - p) * t.scale).abs() < 5.;
                if let Some(i) = xs.iter().position(|g| near(*g, point.0)) {
                    self.history.checkpoint();
                    return Some(Grab::Guide {
                        vertical: true,
                        index: i,
                    });
                }
                if let Some(i) = ys.iter().position(|g| near(*g, point.1)) {
                    self.history.checkpoint();
                    return Some(Grab::Guide {
                        vertical: false,
                        index: i,
                    });
                }
            }
        }
        let tool = self.tool.get();
        if tool != ROTATE && tool != SCALE {
            return None;
        }
        if let Some(n) = hit {
            if !self.selection().iter().any(|s| s == n) {
                self.select_group(vec![n.to_owned()]);
            }
        }
        let data = self.st.data.borrow();
        let nodes = &data["scene"][&self.name];
        let ids: Vec<String> = self
            .selection()
            .into_iter()
            .filter(|n| scene::transformable(text(&nodes[n], "type")) && !nodes[n]["instance"].is_string())
            .collect();
        let Some(first) = ids.first() else {
            self.st
                .status
                .set_text("Rotation et échelle : sélectionner un sprite (Sprite2D, personnage, ennemi, objet)");
            return Some(Grab::Rotate {
                items: vec![],
                center: point,
                start: point,
                changed: false,
            });
        };
        let center = self.center_of(first).unwrap_or(point);
        Some(if tool == ROTATE {
            Grab::Rotate {
                items: ids
                    .iter()
                    .map(|n| (n.clone(), scene::transform_of(&nodes[n]).rotation))
                    .collect(),
                center,
                start: point,
                changed: false,
            }
        } else {
            Grab::Scale {
                items: ids
                    .iter()
                    .map(|n| {
                        let tr = scene::transform_of(&nodes[n]);
                        (n.clone(), tr.scale_x, tr.scale_y)
                    })
                    .collect(),
                center,
                start: point,
                changed: false,
            }
        })
    }

    /// Suite du geste. `free` : Maj, sans aimantation ; `axes` : Ctrl, échelle par axe.
    pub(super) fn drag_grab(&self, g: &mut Grab, point: (f64, f64), screen: (f64, f64), free: bool, axes: bool) {
        match g {
            Grab::Guide { vertical, index } => {
                let (mut xs, mut ys) = guides(&self.st.data.borrow()["scene"][&self.name]);
                let list = if *vertical { &mut xs } else { &mut ys };
                if let Some(v) = list.get_mut(*index) {
                    let raw = if *vertical { point.0 } else { point.1 };
                    *v = snap_to(raw, if free { 1 } else { self.grid.get() as i64 });
                }
                self.write_guides(&xs, &ys);
                let _ = screen;
            }
            Grab::Rotate {
                items,
                center,
                start,
                changed,
            } => {
                if items.is_empty() {
                    return;
                }
                let angle = |p: (f64, f64)| (p.1 - center.1).atan2(p.0 - center.0).to_degrees();
                let delta = angle(point) - angle(*start);
                let step = if free { 1 } else { self.snap.rotation.get() };
                if !*changed {
                    if delta.abs() < 1. {
                        return;
                    }
                    self.history.checkpoint();
                    *changed = true;
                }
                let mut data = self.st.data.borrow_mut();
                let nodes = &mut data["scene"][&self.name];
                for (n, r0) in items.iter() {
                    nodes[n]["rotation"] = wrap(snap_to(*r0 as f64 + delta, step)).into();
                }
                drop(data);
                self.st.status.set_text(&format!(
                    "Rotation {} °",
                    wrap(snap_to(items[0].1 as f64 + delta, step))
                ));
                self.st.dirty();
                self.canvas.queue_draw();
            }
            Grab::Scale {
                items,
                center,
                start,
                changed,
            } => {
                if items.is_empty() {
                    return;
                }
                let ratio = |a: f64, b: f64| if b.abs() < 2. { 1. } else { (a / b).abs() };
                let (fx, fy) = if axes {
                    (
                        ratio(point.0 - center.0, start.0 - center.0),
                        ratio(point.1 - center.1, start.1 - center.1),
                    )
                } else {
                    let d = |p: (f64, f64)| (p.0 - center.0).hypot(p.1 - center.1);
                    let f = ratio(d(point), d(*start));
                    (f, f)
                };
                let step = if free { 1 } else { self.snap.scale.get() };
                if !*changed {
                    if (fx - 1.).abs() < 0.02 && (fy - 1.).abs() < 0.02 {
                        return;
                    }
                    self.history.checkpoint();
                    *changed = true;
                }
                let mut data = self.st.data.borrow_mut();
                let nodes = &mut data["scene"][&self.name];
                let mut shown = (100, 100);
                for (i, (n, sx, sy)) in items.iter().enumerate() {
                    let x = snap_to(*sx as f64 * fx, step).clamp(10, 790);
                    let y = snap_to(*sy as f64 * fy, step).clamp(10, 790);
                    nodes[n]["scale_x"] = x.into();
                    nodes[n]["scale_y"] = y.into();
                    if i == 0 {
                        shown = (x, y);
                    }
                }
                drop(data);
                self.st
                    .status
                    .set_text(&format!("Échelle {} % × {} %", shown.0, shown.1));
                self.st.dirty();
                self.canvas.queue_draw();
            }
        }
    }

    /// Fin du geste : un guide relâché sur sa règle disparaît.
    pub(super) fn end_grab(&self, g: Grab, screen: (f64, f64)) {
        if let Grab::Guide { vertical, index } = g {
            let on_ruler = if vertical { screen.0 < RULER } else { screen.1 < RULER };
            if on_ruler {
                let (mut xs, mut ys) = guides(&self.st.data.borrow()["scene"][&self.name]);
                let list = if vertical { &mut xs } else { &mut ys };
                if index < list.len() {
                    list.remove(index);
                }
                self.write_guides(&xs, &ys);
                self.st.status.set_text("Guide supprimé");
            }
        }
    }

    /// Aimante la position d’un nœud déplacé aux guides proches (6 pixels d’écran).
    pub(super) fn snap_to_guides(&self, world: (f64, f64)) -> (Option<f64>, Option<f64>) {
        if !self.snap.rulers.get() || !self.snap.guides.get() {
            return (None, None);
        }
        let (xs, ys) = guides(&self.st.data.borrow()["scene"][&self.name]);
        let limit = 6. / self.transform().scale;
        let near = |list: &[i64], v: f64| {
            list.iter()
                .map(|g| *g as f64)
                .filter(|g| (g - v).abs() < limit)
                .min_by(|a, b| (a - v).abs().total_cmp(&(b - v).abs()))
        };
        (near(&xs, world.0), near(&ys, world.1))
    }
}

#[cfg(test)]
mod tests;

mod overlay;
