use super::*;
type Point = (f64, f64);
#[derive(Clone, Copy)]
pub(super) struct View {
    zoom: f64,
    pan: Point,
}
impl Default for View {
    fn default() -> Self {
        Self {
            zoom: 1.,
            pan: (0., 0.),
        }
    }
}
#[derive(Clone, Copy)]
pub(super) struct Transform {
    pub scale: f64,
    pub origin: Point,
}
impl Transform {
    pub fn scene(self, (x, y): Point) -> Point {
        ((x - self.origin.0) / self.scale, (y - self.origin.1) / self.scale)
    }
}
impl View {
    pub fn transform(self, w: f64, h: f64) -> Transform {
        let scale = (w / 240.).min(h / 160.).max(0.001) * self.zoom;
        Transform {
            scale,
            origin: (w / 2. + self.pan.0 * scale, h / 2. + self.pan.1 * scale),
        }
    }
    fn zoom_at(&mut self, point: Point, factor: f64) {
        let zoom = (self.zoom * factor).clamp(0.1, 16.);
        let adjust = self.zoom / zoom - 1.;
        self.pan.0 += (point.0 + self.pan.0) * adjust;
        self.pan.1 += (point.1 + self.pan.1) * adjust;
        self.zoom = zoom;
    }
}
fn region(hits: &[Hit], (x, y): Point, (a, b): Point) -> Vec<String> {
    hits.iter()
        .filter(|h| {
            // Vue infinie : le rectangle de sélection n’est plus limité à l’écran GBA.
            h.x + h.w >= x.min(a) && h.x - h.w <= x.max(a) && h.y + h.h >= y.min(b) && h.y - h.h <= y.max(b)
        })
        .map(|h| h.name.clone())
        .collect()
}
struct Item {
    n: String,
    x: i64,
    y: i64,
}
fn movable(nodes: &Value, ids: &[String]) -> Vec<Item> {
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
fn delta(items: &[Item], (dx, dy): Point, step: i64, size: layers::Size) -> (i64, i64) {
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
enum Action {
    Grab(gizmo::Grab),
    Pan(Point),
    Paint(bool),
    Box,
    Move {
        items: Vec<Item>,
        shift: bool,
        hit: Option<String>,
        changed: bool,
    },
}
impl World {
    pub(super) fn transform(&self) -> Transform {
        self.view
            .get()
            .transform(self.canvas.width() as f64, self.canvas.height() as f64)
    }
    pub(super) fn view_to(&self, v: View) {
        self.view.set(v);
        self.fit.set_label(&format!("{:.0} %", 100. * v.zoom));
        self.canvas.queue_draw();
    }
    /// Écran GBA à 100 %, centré sur le rectangle de caméra.
    pub(super) fn frame_camera(&self) {
        let (x, y) = self.camera();
        self.view_to(View {
            zoom: 1.,
            pan: (-x, -y),
        });
    }
    /// Touche F de Godot : centre la vue sur le nœud sélectionné, sans changer le zoom.
    pub(super) fn focus_selected(&self) -> bool {
        let sel = self.selected.borrow().clone();
        let Some(h) = self.hits.borrow().iter().find(|h| h.name == sel).map(|h| (h.x, h.y)) else {
            return false;
        };
        let mut v = self.view.get();
        v.pan = (-h.0, -h.1);
        self.view_to(v);
        true
    }
    /// Boutons − et + : zoome autour du centre de la vue.
    pub(super) fn zoom_by(&self, factor: f64) {
        let mut v = self.view.get();
        let (w, h) = (self.canvas.width() as f64, self.canvas.height() as f64);
        v.zoom_at(self.transform().scene((w / 2., h / 2.)), factor);
        self.view_to(v);
    }
    pub(super) fn select_group(self: &Rc<Self>, mut names: Vec<String>) {
        if names.is_empty() {
            return;
        }
        let mut seen = HashSet::new();
        names.retain(|n| seen.insert(n.clone()));
        let first = names.remove(0);
        let data = self.st.data.borrow();
        let nodes = &data["scene"][&self.name];
        for id in names.iter().chain([&first]) {
            for p in ancestors(nodes, id) {
                self.folded.borrow_mut().remove(p);
            }
        }
        self.selected.replace(first);
        self.others.replace(names);
        self.refresh();
    }
    pub(super) fn selection(&self) -> Vec<String> {
        let mut ids = vec![self.selected.borrow().clone()];
        ids.extend(self.others.borrow().iter().cloned());
        ids
    }
}
#[cfg(test)]
mod tests;

mod input;
