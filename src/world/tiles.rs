use super::*;
use crate::services::painting::{self, Coord};
#[derive(Default)]
pub(super) struct Tiles {
    tool: Cell<u32>,
    terrain: RefCell<String>,
    rect: Cell<Option<(Coord, Coord)>>,
    stamp: RefCell<Vec<Vec<Value>>>,
    pub collisions: Cell<bool>,
}
impl World {
    fn dimensions(&self) -> Coord {
        layers::dimensions(&self.st.data.borrow()["scene"][&self.name])
    }
    pub(super) fn dimensions_editor(self: &Rc<Self>, nodes: &Value, bar: &gtk::Box) {
        let size = layers::dimensions(nodes);
        let width = gtk::SpinButton::with_range(15., 1024., 1.);
        let height = gtk::SpinButton::with_range(10., 1024., 1.);
        width.set_value(size.0 as f64);
        height.set_value(size.1 as f64);
        for b in [&width, &height] {
            b.set_width_chars(4);
        }
        let apply = gtk::Button::with_label("Redimensionner");
        bar.append(&label("Tuiles", "muted"));
        bar.append(&width);
        bar.append(&label("×", "muted"));
        bar.append(&height);
        bar.append(&apply);
        let w = self.clone();
        apply.connect_clicked(move |_| {
            let size = (width.value_as_int() as usize, height.value_as_int() as usize);
            let mut updated = {
                let data = w.st.data.borrow();
                let nodes = &data["scene"][&w.name];
                if size != (15, 10) && layers::camera(nodes).is_none() {
                    w.st.status.set_text("Ajoutez une Camera2D pour parcourir la carte");
                    return;
                }
                nodes.clone()
            };
            for map in updated
                .as_object_mut()
                .unwrap()
                .values_mut()
                .filter(|v| v["type"] == "TileMap")
            {
                if let Err(e) = layers::resize(map, size) {
                    w.st.status.set_text(&e);
                    return;
                }
            }
            w.history.checkpoint();
            w.st.data.borrow_mut()["scene"][&w.name] = updated;
            w.tiles.rect.set(None);
            w.st.dirty();
            w.refresh();
            w.st.status
                .set_text(&format!("Carte · {} × {} px", size.0 * 16, size.1 * 16));
        });
    }
    fn cell_at(&self, x: f64, y: f64) -> Option<Coord> {
        // Coordonnées du monde : la carte se peint partout, pas seulement dans l’écran.
        let (cx, cy) = self.transform().scene((x, y));
        let data = self.st.data.borrow();
        let nodes = &data["scene"][&self.name];
        let sel = self.selected.borrow();
        let pos = |key: &str| {
            ancestors(nodes, &sel)
                .into_iter()
                .chain([sel.as_str()])
                .map(|n| nodes[n][key].as_f64().unwrap())
                .sum::<f64>()
        };
        let col = ((cx + 120. - pos("x")) / 16.).floor() as i32;
        let row = ((cy + 80. - pos("y")) / 16.).floor() as i32;
        let (w, h) = self.dimensions();
        ((0..w as i32).contains(&col) && (0..h as i32).contains(&row)).then_some((col as usize, row as usize))
    }
    pub(super) fn stroke(&self, x: f64, y: f64, erase: bool, begin: bool) {
        let Some(at) = self.cell_at(x, y) else { return };
        let tool = self.tiles.tool.get();
        if begin {
            self.tiles.rect.set(None);
        }
        let start = self.tiles.rect.get().map(|r| r.0).unwrap_or(at);
        if tool == 2 || tool == 3 {
            self.tiles.rect.set(Some((start, at)));
            return;
        }
        if !begin && tool != 0 && tool != 5 {
            return;
        }
        if tool == 4 && self.tiles.stamp.borrow().is_empty() {
            self.st.status.set_text("Sélectionnez un motif avant de le coller");
            return;
        }
        if begin {
            self.history.checkpoint();
        }
        self.apply_tile(at, at, erase);
    }
    fn apply_tile(&self, a: Coord, b: Coord, erase: bool) {
        let size = self.dimensions();
        if a.0 >= size.0 || a.1 >= size.1 || b.0 >= size.0 || b.1 >= size.1 {
            return;
        }
        let mut data = self.st.data.borrow_mut();
        let brush = painting::Brush {
            tool: self.tiles.tool.get(),
            terrain: &self.tiles.terrain.borrow(),
            sprite: &self.brush.borrow(),
            collision: self.solid.get(),
            stamp: &self.tiles.stamp.borrow(),
        };
        let node = self.selected.borrow();
        if let Err(message) = brush.paint(&mut data, &self.name, &node, size, a, b, erase) {
            self.st.status.set_text(&message);
            return;
        }
        self.st.dirty();
        self.canvas.queue_draw();
    }
    pub(super) fn finish_tile(&self, erase: bool) {
        let Some((a, b)) = self.tiles.rect.take() else {
            return;
        };
        let size = self.dimensions();
        if self.tiles.tool.get() == 3 && !erase {
            let data = self.st.data.borrow();
            let map = &data["scene"][&self.name][&*self.selected.borrow()]["tiles"];
            let stamp = (a.1.min(b.1)..=a.1.max(b.1))
                .map(|y| {
                    (a.0.min(b.0)..=a.0.max(b.0))
                        .map(|x| Value::from(map[layers::index(size, x, y)].as_str().unwrap_or("")))
                        .collect()
                })
                .collect();
            self.tiles.stamp.replace(stamp);
            self.tiles.tool.set(4);
            self.st.status.set_text(&format!(
                "Motif copié · {} × {} · cliquez pour coller",
                a.0.abs_diff(b.0) + 1,
                a.1.abs_diff(b.1) + 1
            ));
        } else {
            self.history.checkpoint();
            self.apply_tile(a, b, erase);
        }
    }
    pub(super) fn draw_selection(&self, c: &gtk::cairo::Context, x: f64, y: f64) {
        if let Some((a, b)) = self.tiles.rect.get() {
            c.rectangle(
                x - 120. + a.0.min(b.0) as f64 * 16.,
                y - 80. + a.1.min(b.1) as f64 * 16.,
                (1 + a.0.abs_diff(b.0)) as f64 * 16.,
                (1 + a.1.abs_diff(b.1)) as f64 * 16.,
            );
            c.set_source_rgba(0.25, 0.55, 1., 0.28);
            let _ = c.fill_preserve();
            editor::color(c, 0x88ccff);
            let _ = c.stroke();
        }
    }
    pub(super) fn test_terrain(self: &Rc<Self>) {
        self.terrain_window("rivage", false);
        self.tiles.tool.set(5);
        self.apply_tile((0, 0), (1, 0), false);
        let read = || self.st.data.borrow()["scene"][&self.name]["Terrain"]["tiles"][0].clone();
        assert_eq!(read(), "rivage_3");
        self.apply_tile((1, 0), (1, 0), true);
        assert_eq!(read(), "rivage_1");
    }
}

mod palette;
mod terrain_editor;
