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
        (
            (x - self.origin.0) / self.scale,
            (y - self.origin.1) / self.scale,
        )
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
        let zoom = (self.zoom * factor).clamp(0.5, 8.);
        let adjust = self.zoom / zoom - 1.;
        self.pan.0 += (point.0 + self.pan.0) * adjust;
        self.pan.1 += (point.1 + self.pan.1) * adjust;
        self.zoom = zoom;
    }
}
fn inside((x, y): Point) -> bool {
    x.abs() <= 120. && y.abs() <= 80.
}
fn region(hits: &[Hit], (x, y): Point, (a, b): Point) -> Vec<String> {
    hits.iter()
        .filter(|h| {
            h.x + h.w >= x.min(a).max(-120.)
                && h.x - h.w <= x.max(a).min(120.)
                && h.y + h.h >= y.min(b).max(-80.)
                && h.y - h.h <= y.max(b).min(80.)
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
fn delta(items: &[Item], (dx, dy): Point, step: i64, size:layers::Size) -> (i64, i64) {
    let pivot = &items[0];
    let (mut x, mut y) = (
        snap(pivot.x as f64 + dx, step) - pivot.x,
        snap(pivot.y as f64 + dy, step) - pivot.y,
    );
    for i in items {
        x = x.clamp(-240 - i.x, (size.0 as i64*16-120).max(360) - i.x);
        y = y.clamp(-160 - i.y, (size.1 as i64*16-80).max(240) - i.y);
    }
    (x, y)
}
enum Action {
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
    fn select_group(self: &Rc<Self>, mut names: Vec<String>) {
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
    fn selection(&self) -> Vec<String> {
        let mut ids = vec![self.selected.borrow().clone()];
        ids.extend(self.others.borrow().iter().cloned());
        ids
    }
    pub(super) fn wire_view(self: &Rc<Self>) {
        let a = self.clone();
        self.fit.set_tooltip_text(Some(
            "Cadrer l’écran GBA · Molette pour zoomer · Bouton central pour déplacer la vue",
        ));
        self.fit
            .connect_clicked(move |_| a.view_to(View::default()));
        let pointer = Rc::new(Cell::new((0., 0.)));
        let motion = gtk::EventControllerMotion::new();
        let pos = pointer.clone();
        motion.connect_motion(move |_, x, y| pos.set((x, y)));
        self.canvas.add_controller(motion);
        let scroll = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
        let a = self.clone();
        let action = Rc::new(RefCell::new(None));
        let current = action.clone();
        scroll.connect_scroll(move |_, _, dy| {
            if current.borrow().is_none() {
                let mut v = a.view.get();
                v.zoom_at(a.transform().scene(pointer.get()), 1.25f64.powf(-dy));
                a.view_to(v);
            }
            glib::Propagation::Stop
        });
        self.canvas.add_controller(scroll);
        let drag = gtk::GestureDrag::builder().button(0).build();
        let start = Rc::new(Cell::new((0., 0.)));
        let anchor = start.clone();
        let state = action.clone();
        let a = self.clone();
        drag.connect_drag_begin(move |g, x, y| {
            state.take();
            anchor.set((x, y));
            let btn = g.current_button();
            if btn == 2 {
                state.replace(Some(Action::Pan(a.view.get().pan)));
                return;
            }
            let point = a.transform().scene((x, y));
            if !inside(point) {
                return;
            }
            if a.st.data.borrow()["scene"][&a.name][&*a.selected.borrow()]["type"] == "TileMap" {
                if btn == 1 || btn == 3 {
                    a.stroke(x, y, btn == 3, true);
                    state.replace(Some(Action::Paint(btn == 3)));
                }
                return;
            }
            if btn != 1 {
                return;
            }
            let shift = g
                .current_event_state()
                .contains(gdk::ModifierType::SHIFT_MASK);
            let hit = pick(&a.hits.borrow(), point.0, point.1).map(str::to_owned);
            if !shift {
                let Some(n) = &hit else {
                    state.replace(Some(Action::Box));
                    return;
                };
                if !a.selection().contains(n) {
                    a.select_group(vec![n.clone()]);
                }
            }
            let items = movable(&a.st.data.borrow()["scene"][&a.name], &a.selection());
            state.replace(Some(Action::Move {
                items,
                shift,
                hit,
                changed: false,
            }));
        });
        let state = action.clone();
        let a = self.clone();
        drag.connect_drag_update(move |_, dx, dy| {
            let t = a.transform();
            let (x, y) = start.get();
            let end = (x + dx, y + dy);
            let mut state = state.borrow_mut();
            let Some(op) = state.as_mut() else { return };
            match op {
                Action::Pan((px, py)) => {
                    let mut v = a.view.get();
                    v.pan = (*px + dx / t.scale, *py + dy / t.scale);
                    a.view_to(v);
                }
                Action::Paint(erase) => {
                    a.stroke(end.0, end.1, *erase, false);
                }
                Action::Box => {
                    a.marquee.set(Some((t.scene((x, y)), t.scene(end))));
                    a.canvas.queue_draw();
                }
                Action::Move { items, changed, .. } => {
                    if items.is_empty() {
                        a.st.status.set_text("Position verrouillée");
                        return;
                    }
                    if !*changed && dx.hypot(dy) < 3. {
                        return;
                    }
                    let (mx, my) = delta(items, (dx / t.scale, dy / t.scale), a.grid.get(),layers::dimensions(&a.st.data.borrow()["scene"][&a.name]));
                    if !*changed {
                        if (mx, my) == (0, 0) {
                            return;
                        }
                        a.history.checkpoint();
                        *changed = true;
                    }
                    let mut data = a.st.data.borrow_mut();
                    let nodes = &mut data["scene"][&a.name];
                    for i in items.iter() {
                        nodes[&i.n]["x"] = (i.x + mx).into();
                        nodes[&i.n]["y"] = (i.y + my).into();
                    }
                    a.st.dirty();
                    a.canvas.queue_draw();
                }
            }
        });
        let a = self.clone();
        drag.connect_drag_end(move |_, dx, dy| {
            let op = action.take();
            match op {
                Some(Action::Paint(erase)) => a.finish_tile(erase),
                Some(Action::Box) => {
                    if let Some((p, q)) = a.marquee.take() {
                        let ids = region(&a.hits.borrow(), p, q);
                        if !ids.is_empty() {
                            a.select_group(ids);
                            return;
                        }
                    }
                    a.others.borrow_mut().clear();
                }
                Some(Action::Move {
                    shift,
                    hit: Some(n),
                    changed: false,
                    ..
                }) if dx.hypot(dy) < 3. => {
                    let mut ids = a.selection();
                    if !shift {
                        ids = vec![n];
                    } else if ids.len() == 1
                        && text(&a.st.data.borrow()["scene"][&a.name][&ids[0]], "parent").is_empty()
                    {
                        ids = vec![n];
                    } else if ids.contains(&n) {
                        if ids.len() > 1 {
                            ids.retain(|i| *i != n);
                        }
                    } else {
                        ids.insert(0, n);
                    }
                    a.select_group(ids);
                    return;
                }
                Some(Action::Pan(_)) | None => return,
                _ => {}
            }
            a.refresh();
        });
        self.canvas.add_controller(drag);
        self.canvas.set_cursor_from_name(Some("crosshair"));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zoom_anchor() {
        let mut v = View {
            zoom: 1.,
            pan: (20., -13.),
        };
        let pointer = (350., 115.);
        let original = v.transform(840., 410.).scene(pointer);
        for f in [1.25, 1.25, 100., 0.001, 2.] {
            v.zoom_at(v.transform(840., 410.).scene(pointer), f);
            let p = v.transform(840., 410.).scene(pointer);
            assert!((original.0 - p.0).abs() < 1e-8 && (original.1 - p.1).abs() < 1e-8);
        }
    }
    #[test]
    fn group() {
        let mut nodes = scene::empty();
        for (n, parent, x) in [
            ("Parent", "World", 9),
            ("Child", "Parent", 4),
            ("Other", "World", 35),
            ("Locked", "World", 360),
        ] {
            nodes[n] = scene::node("Sprite2D", parent);
            nodes[n]["x"] = x.into();
        }
        nodes["Locked"]["editor_locked"] = true.into();
        let items = movable(
            &nodes,
            &["Child", "Parent", "Other", "Locked"].map(str::to_string),
        );
        assert_eq!(
            items.iter().map(|i| i.n.as_str()).collect::<Vec<_>>(),
            ["Parent", "Other"]
        );
        assert_eq!(delta(&items, (7., -13.), 8,(30,20)), (7, -16));
        assert_eq!(delta(&items, (600., -800.), 1,(30,20)), (325, -160));
    }
    #[test]
    fn reverse_rectangle() {
        let hits = [
            Hit {
                name: "A".into(),
                x: 10.,
                y: 10.,
                w: 8.,
                h: 8.,
            },
            Hit {
                name: "B".into(),
                x: 100.,
                y: 10.,
                w: 8.,
                h: 8.,
            },
        ];
        assert_eq!(region(&hits, (18., 18.), (3., 4.)), ["A"]);
        assert_eq!(region(&hits, (0., 0.), (103., 30.)), ["A", "B"]);
    }
}
