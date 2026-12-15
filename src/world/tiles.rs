use super::*;
type Coord = (usize, usize);
#[derive(Default)]
pub(super) struct Tiles {
    tool: Cell<u32>,
    rect: Cell<Option<(Coord, Coord)>>,
    stamp: RefCell<Vec<Vec<Value>>>,
    pub collisions: Cell<bool>,
}
fn connect_tiles(map: &mut [Value], size: Coord, at: Coord, family: &str) {
    let belongs = |s: &str| {
        s.trim_start_matches(['!', '^'])
            .strip_prefix(family)
            .and_then(|n| n.parse::<u8>().ok())
            .is_some_and(|n| n < 16)
    };
    let at_index = |(x, y): Coord| layers::index(size, x, y);
    let neighbours = |(x, y): Coord| {
        [
            (x, y.wrapping_sub(1)),
            (x + 1, y),
            (x, y + 1),
            (x.wrapping_sub(1), y),
        ]
    };
    let inside = |(x, y): Coord| x < size.0 && y < size.1;
    for cell in std::iter::once(at)
        .chain(neighbours(at))
        .filter(|&c| inside(c))
    {
        let Some(s) = map[at_index(cell)].as_str().filter(|s| belongs(s)) else {
            continue;
        };
        let prefix = &s[..s.len() - s.trim_start_matches(['!', '^']).len()];
        let mut mask = 0;
        for (i, c) in neighbours(cell).into_iter().enumerate() {
            if inside(c) && map[at_index(c)].as_str().is_some_and(belongs) {
                mask |= 1 << i;
            }
        }
        map[at_index(cell)] = format!("{prefix}{family}{mask}").into();
    }
}
fn cells(a: Coord, b: Coord) -> impl Iterator<Item = Coord> {
    (a.1.min(b.1)..=a.1.max(b.1))
        .flat_map(move |y| (a.0.min(b.0)..=a.0.max(b.0)).map(move |x| (x, y)))
}
fn flood(map: &mut [Value], size: Coord, at: Coord, tile: Value) {
    let old = map[layers::index(size, at.0, at.1)].clone();
    if old == tile {
        return;
    }
    let mut stack = vec![at];
    while let Some((x, y)) = stack.pop() {
        if x >= size.0 || y >= size.1 {
            continue;
        }
        let i = layers::index(size, x, y);
        if map[i] != old {
            continue;
        }
        map[i] = tile.clone();
        stack.extend([
            (x.wrapping_sub(1), y),
            (x + 1, y),
            (x, y.wrapping_sub(1)),
            (x, y + 1),
        ]);
    }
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
            let size = (
                width.value_as_int() as usize,
                height.value_as_int() as usize,
            );
            let mut updated = {
                let data = w.st.data.borrow();
                let nodes = &data["scene"][&w.name];
                if size != (15, 10) && layers::camera(nodes).is_none() {
                    w.st.status
                        .set_text("Ajoutez une Camera2D pour parcourir la carte");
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
        let (cx, cy) = self.transform().scene((x, y));
        if cx.abs() > 120. || cy.abs() > 80. {
            return None;
        }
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
        let col = ((cx + self.scroll.value() + 120. - pos("x")) / 16.).floor() as i32;
        let row = ((cy + self.vertical.value() + 80. - pos("y")) / 16.).floor() as i32;
        let (w, h) = self.dimensions();
        ((0..w as i32).contains(&col) && (0..h as i32).contains(&row))
            .then_some((col as usize, row as usize))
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
            self.st
                .status
                .set_text("Sélectionnez un motif avant de le coller");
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
        let family = if self.tiles.tool.get() == 5 {
            let brush = self.brush.borrow();
            let Some((base, _)) = brush
                .rsplit_once('_')
                .filter(|(_, i)| i.parse::<u8>().is_ok_and(|n| n < 16))
            else {
                self.st
                    .message("Raccord · sélectionner une série de tuiles nom_0 à nom_15");
                return;
            };
            if !(0..16).all(|i| {
                crate::sprites::image(&data["sprite"][format!("{base}_{i}")])
                    .is_some_and(|img| (img.w, img.h) == (16, 16))
            }) {
                self.st
                    .message("Raccord · il faut 16 tuiles de 16 × 16, nom_0 à nom_15");
                return;
            }
            Some(format!("{base}_"))
        } else {
            None
        };
        let node = &mut data["scene"][&self.name][&*self.selected.borrow()];
        let terrain = !matches!(text(node, "layer"), "fond" | "avant");
        let Some(map) = node["tiles"].as_array_mut() else {
            return;
        };
        let mut tile = self.brush.borrow().clone();
        if erase {
            tile.clear()
        } else if terrain && !tile.is_empty() && self.solid.get() != 0 {
            tile.insert(0, if self.solid.get() == 1 { '!' } else { '^' });
        }
        if map.len() < size.0 * size.1 {
            map.resize(size.0 * size.1, Value::from(""))
        }
        match self.tiles.tool.get() {
            1 => flood(map, size, a, tile.into()),
            4 => {
                for (dy, line) in self.tiles.stamp.borrow().iter().enumerate() {
                    for (dx, value) in line.iter().enumerate() {
                        if a.0 + dx < size.0 && a.1 + dy < size.1 {
                            map[layers::index(size, a.0 + dx, a.1 + dy)] = if erase {
                                Value::from("")
                            } else {
                                value.clone()
                            };
                        }
                    }
                }
            }
            _ => {
                for (x, y) in cells(a, b) {
                    map[layers::index(size, x, y)] = tile.clone().into();
                }
            }
        }
        if let Some(prefix) = family {
            for cell in cells(a, b) {
                connect_tiles(map, size, cell, &prefix);
            }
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
    pub(super) fn palette(self: &Rc<Self>, p: &Value, bar: &gtk::Box) {
        let menu = gtk::MenuButton::builder()
            .label(&format!("▦  {}", self.brush.borrow()))
            .tooltip_text("Palette de tuiles")
            .build();
        let pop = gtk::Popover::new();
        let grid = gtk::Grid::builder()
            .column_spacing(3)
            .row_spacing(3)
            .build();
        // Seuls les sprites de 16 × 16 servent de tuiles.
        let tiles = p["sprite"].as_object().unwrap().iter().filter(|(_, v)| {
            crate::sprites::image(v).is_some_and(|img| (img.w, img.h) == (16, 16))
        });
        for (i, (name, v)) in tiles.enumerate() {
            let preview = gtk::DrawingArea::builder()
                .content_width(40)
                .content_height(40)
                .build();
            let pixels = crate::sprites::image(v).unwrap().px;
            preview.set_draw_func(move |_, c, _, _| {
                c.scale(2.5, 2.5);
                for (i, pixel) in pixels.iter().enumerate() {
                    if *pixel != 0 {
                        editor::color(c, COLORS[*pixel as usize]);
                        c.rectangle((i % 16) as f64, (i / 16) as f64, 1.05, 1.05);
                        let _ = c.fill();
                    }
                }
            });
            let button = gtk::Button::builder()
                .child(&preview)
                .tooltip_text(name)
                .build();
            if name == &*self.brush.borrow() {
                button.add_css_class("selected")
            }
            let n = name.clone();
            let a = self.clone();
            let popup = pop.downgrade();
            button.connect_clicked(move |_| {
                if let Some(p) = popup.upgrade() {
                    p.popdown();
                }
                a.brush.replace(n.clone());
                if matches!(a.tiles.tool.get(), 3 | 4) {
                    a.tiles.tool.set(0);
                }
                a.refresh();
            });
            grid.attach(&button, i as i32 % 5, i as i32 / 5, 1, 1);
        }
        pop.set_child(Some(
            &gtk::ScrolledWindow::builder()
                .child(&grid)
                .propagate_natural_width(true)
                .propagate_natural_height(true)
                .max_content_height(260)
                .build(),
        ));
        menu.set_popover(Some(&pop));
        bar.append(&menu);
        let mode = gtk::ComboBoxText::new();
        for n in [
            "Pinceau",
            "Remplir",
            "Rectangle",
            "Copier",
            "Coller",
            "Raccord",
        ] {
            mode.append_text(n);
        }
        mode.set_active(Some(self.tiles.tool.get()));
        let w = self.clone();
        mode.connect_changed(move |b| w.tiles.tool.set(b.active().unwrap_or(0)));
        bar.append(&mode);
        let solid = gtk::ComboBoxText::new();
        for n in ["Décor", "Solide", "Traversable"] {
            solid.append_text(n);
        }
        solid.set_active(Some(self.solid.get()));
        let w = self.clone();
        solid.connect_changed(move |b| w.solid.set(b.active().unwrap_or(0)));
        bar.append(&solid);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn raccord() {
        let mut map = vec![Value::from(""); 150];
        map[0] = "!lac_0".into();
        map[1] = "lac_0".into();
        map[15] = "lac_0".into();
        connect_tiles(&mut map, (15, 10), (0, 0), "lac_");
        assert_eq!(map[0], "!lac_6");
        assert_eq!(map[1], "lac_8");
        assert_eq!(map[15], "lac_1");
        map[0] = "".into();
        connect_tiles(&mut map, (15, 10), (0, 0), "lac_");
        assert_eq!(map[1], "lac_0");
    }
    #[test]
    fn flood_across_pages() {
        let mut map = vec![Value::from("a"); 600];
        for y in 0..20 {
            map[layers::tile_index(16, y)] = "!a".into();
        }
        flood(&mut map, (30, 20), (14, 9), "b".into());
        assert_eq!(map[layers::tile_index(15, 10)], "b");
        assert_eq!(map[layers::tile_index(16, 3)], "!a");
        assert_eq!(map[layers::tile_index(17, 10)], "a");
        assert_eq!(map.iter().filter(|v| **v == "b").count(), 320);
        assert_eq!(cells((17, 11), (14, 9)).count(), 12);
    }
}
