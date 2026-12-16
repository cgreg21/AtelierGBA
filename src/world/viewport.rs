use super::*;
pub(super) use crate::services::view_math::{Transform, View};
use crate::services::view_select::*;
type Point = (f64, f64);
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
