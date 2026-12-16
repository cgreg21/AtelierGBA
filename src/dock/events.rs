use super::*;

impl Dock {
    pub fn install(
        window: &gtk::ApplicationWindow,
        rail: &gtk::Box,
        body: &gtk::Box,
        widgets: [gtk::Widget; NUM],
        status: &gtk::Label,
    ) -> Rc<Self> {
        let root = col(0);
        root.set_hexpand(true);
        root.set_vexpand(true);
        body.append(&root);
        let dock = Rc::new(Self {
            layout: RefCell::new(Layout::read()),
            root,
            panels: std::array::from_fn(|i| Panel::new(i, &widgets[i])),
            floats: RefCell::new(std::array::from_fn(|_| None)),
            window: window.downgrade(),
            scene: Cell::new(false),
            compact: Cell::new(false),
            active: Cell::new(EDIT),
            focus: Cell::new(false),
            drag: Cell::new(None),
            books: RefCell::new(vec![]),
            dividers: RefCell::new(vec![]),
            status: status.clone(),
        });
        for i in 0..NUM {
            dock.wire(i, rail)
        }
        let space = col(0);
        space.set_vexpand(true);
        rail.append(&space);
        let focus = icon("view-fullscreen-symbolic", "Concentrer sur l’éditeur · F11");
        let d = dock.clone();
        focus.connect_clicked(move |_| d.focus_mode());
        rail.append(&focus);
        let reset = icon("view-restore-symbolic", "Rétablir la disposition initiale");
        let d = dock.clone();
        reset.connect_clicked(move |_| d.reset());
        rail.append(&reset);
        dock.render();
        let d = dock.clone();
        dock.root.add_tick_callback(move |_, _| {
            if let Some(win) = d.window.upgrade() {
                let small = win.width() < 990 || win.height() < 620;
                if win.width() > 0 && d.compact.replace(small) != small {
                    d.capture();
                    d.active.set(EDIT);
                    d.render();
                }
            }
            glib::ControlFlow::Continue
        });
        dock
    }
    pub(super) fn wire(self: &Rc<Self>, i: usize, rail: &gtk::Box) {
        let pane = &self.panels[i];
        rail.append(&pane.side);
        let d = self.clone();
        pane.side.connect_clicked(move |_| d.toggle(i));
        let d = self.clone();
        pane.detach.connect_clicked(move |_| d.float(i));
        let pop = gtk::Popover::new();
        let actions = col(2);
        pop.set_child(Some(&actions));
        pane.menu.set_popover(Some(&pop));
        for (caption, side) in [
            ("Ancrer à gauche", Side::Left),
            ("Ancrer à droite", Side::Right),
            ("Ancrer en haut", Side::Top),
            ("Ancrer en bas", Side::Bottom),
        ] {
            let b = gtk::Button::with_label(caption);
            let d = self.clone();
            let popup = pop.downgrade();
            b.connect_clicked(move |_| {
                if let Some(p) = popup.upgrade() {
                    p.popdown()
                }
                d.relocate(i, None, side)
            });
            actions.append(&b);
        }
        let tabs = gtk::MenuButton::builder().label("Ajouter comme onglet…").build();
        let list = col(2);
        let choices = gtk::Popover::new();
        choices.set_child(Some(&list));
        tabs.set_popover(Some(&choices));
        for j in 0..NUM {
            if j == i {
                continue;
            }
            let b = gtk::Button::with_label(TITLES[j]);
            let d = self.clone();
            let popup = pop.downgrade();
            let sub = choices.downgrade();
            b.connect_clicked(move |_| {
                if let Some(p) = sub.upgrade() {
                    p.popdown()
                }
                if let Some(p) = popup.upgrade() {
                    p.popdown()
                }
                d.relocate(i, Some(j), Side::Tab);
            });
            let d = self.clone();
            let button = b.clone();
            choices.connect_show(move |_| {
                let l = d.layout.borrow();
                button.set_sensitive(!l.floating[j] && !l.hidden[j] && d.panels[j].side.is_sensitive());
            });
            list.append(&b);
        }
        actions.append(&tabs);
        let hide = gtk::Button::with_label("Masquer");
        let d = self.clone();
        let popup = pop.downgrade();
        hide.connect_clicked(move |_| {
            if let Some(p) = popup.upgrade() {
                p.popdown()
            }
            d.hide(i)
        });
        actions.append(&hide);
        actions.append(&gtk::Separator::new(Horizontal));
        let editing = gtk::Button::with_label("Disposition Édition 2D");
        editing.set_tooltip_text(Some("Nœuds à gauche, inspecteur à droite, outils en bas"));
        let d = self.clone();
        let popup = pop.downgrade();
        editing.connect_clicked(move |_| {
            if let Some(p) = popup.upgrade() {
                p.popdown();
            }
            d.editing_layout();
        });
        actions.append(&editing);
        let local = &pane.local;
        let origin = Rc::new(Cell::new((0., 0.)));
        let anchor = origin.clone();
        local.connect_drag_begin(move |g, x, y| {
            anchor.set((x, y));
            g.set_state(gtk::EventSequenceState::Claimed);
        });
        let anchor = origin.clone();
        let d = self.clone();
        let destination = Rc::new(Cell::new(None));
        let preview = destination.clone();
        local.connect_drag_update(move |_, x, y| {
            if x.abs() + y.abs() < 6. && d.drag.get().is_none() {
                return;
            }
            d.drag.set(Some(i));
            d.panels[i].bar.add_css_class("dragging");
            let dest = d.local_hit(i, anchor.get(), x, y);
            preview.set(dest);
            for (j, p) in d.panels.iter().enumerate() {
                if let Some((_, side)) = dest.filter(|(target, _)| *target == j) {
                    p.preview(side)
                } else {
                    p.hint.set_visible(false)
                }
            }
        });
        let d = self.clone();
        local.connect_drag_end(move |_, _, _| {
            let active = d.drag.take() == Some(i);
            d.panels[i].bar.remove_css_class("dragging");
            for p in &d.panels {
                p.hint.set_visible(false)
            }
            if active {
                if let Some((target, side)) = destination.take() {
                    let dock = d.clone();
                    glib::timeout_add_local_once(std::time::Duration::from_millis(1), move || {
                        dock.relocate(i, Some(target), side)
                    });
                }
            }
        });
        pane.handle.add_controller(local.clone());
        let drag = pane.external.clone();
        drag.set_content(Some(&gdk::ContentProvider::for_value(&(i as u32).to_value())));
        let d = self.clone();
        drag.connect_drag_begin(move |_, _| {
            d.drag.set(Some(i));
            d.panels[i].bar.add_css_class("dragging");
        });
        let d = self.clone();
        drag.connect_drag_end(move |_, _, _| {
            d.drag.set(None);
            d.panels[i].bar.remove_css_class("dragging");
            for p in &d.panels {
                p.hint.set_visible(false)
            }
        });
        pane.handle.add_controller(drag);
        let target = gtk::DropTarget::new(u32::static_type(), gdk::DragAction::MOVE);
        let d = self.clone();
        target.connect_motion(move |_, x, y| {
            if d.drag.get().is_none_or(|src| src == i) || d.layout.borrow().floating[i] {
                return gdk::DragAction::empty();
            }
            d.panels[i].preview(d.hit(i, x, y));
            gdk::DragAction::MOVE
        });
        let h = pane.hint.clone();
        target.connect_leave(move |_| h.set_visible(false));
        let d = self.clone();
        target.connect_drop(move |_, value, x, y| {
            let Ok(src) = value.get::<u32>() else {
                return false;
            };
            let src = src as usize;
            if src == i || d.drag.get() != Some(src) || d.layout.borrow().floating[i] {
                return false;
            }
            let side = d.hit(i, x, y);
            let dock = d.clone();
            glib::timeout_add_local_once(std::time::Duration::from_millis(1), move || {
                dock.relocate(src, Some(i), side)
            });
            true
        });
        pane.frame.add_controller(target);
    }
    pub(super) fn local_hit(&self, id: usize, origin: (f64, f64), x: f64, y: f64) -> Option<(usize, Side)> {
        let (sx, sy) = origin;
        let cursor = gtk::graphene::Point::new((sx + x) as f32, (sy + y) as f32);
        for (i, p) in self.panels.iter().enumerate() {
            if i == id || !p.frame.is_mapped() || self.layout.borrow().floating[i] {
                continue;
            }
            if let Some(point) = self.panels[id].handle.compute_point(&p.frame, &cursor) {
                let (x, y) = (point.x() as f64, point.y() as f64);
                if x >= 0. && y >= 0. && x < p.frame.width() as f64 && y < p.frame.height() as f64 {
                    return Some((i, self.hit(i, x, y)));
                }
            }
        }
        None
    }
    pub(super) fn hit(&self, i: usize, x: f64, y: f64) -> Side {
        let p = &self.panels[i].frame;
        Side::at(x / f64::from(p.width().max(1)), y / f64::from(p.height().max(1)))
    }
    pub(super) fn capture(&self) {
        let mut layout = self.layout.borrow_mut();
        for (path, p) in self.dividers.borrow().iter() {
            let size = if p.orientation() == Horizontal {
                p.width()
            } else {
                p.height()
            };
            if size > 0 && p.is_mapped() {
                layout.tree.set_ratio(path, p.position() as f64 / size as f64)
            }
        }
        for (i, w) in self.floats.borrow().iter().enumerate() {
            if let Some(w) = w {
                if w.width() >= 140 && w.height() >= 100 && !w.is_maximized() {
                    layout.size[i] = (w.width(), w.height());
                }
            }
        }
    }
    pub fn save(&self) {
        self.capture();
        if testing() {
            return;
        }
        let tmp = format!("{FILE}.tmp");
        if let Err(e) = fs::write(&tmp, serde_json::to_string_pretty(&*self.layout.borrow()).unwrap())
            .and_then(|_| fs::rename(&tmp, FILE))
        {
            self.status.set_text(&format!("Disposition non enregistrée · {e}"))
        }
    }
    pub fn shutdown(&self) {
        self.save();
        for w in self.floats.borrow_mut().iter_mut().filter_map(Option::take) {
            w.destroy()
        }
    }
    pub(super) fn relocate(self: &Rc<Self>, i: usize, dest: Option<usize>, side: Side) {
        if std::env::var_os("ATELIER_DOCK_TEST").is_some() {
            eprintln!("dock {i} {dest:?} {side:?}")
        }
        self.capture();
        self.layout.borrow_mut().relocate(i, dest, side);
        self.active.set(i);
        self.focus.set(false);
        self.render();
        self.save()
    }
    pub(super) fn float(self: &Rc<Self>, i: usize) {
        self.capture();
        let mut l = self.layout.borrow_mut();
        l.floating[i] = !l.floating[i];
        if !l.floating[i] {
            l.tree.select(i);
        }
        l.hidden[i] = false;
        drop(l);
        self.active.set(i);
        self.render();
        self.save()
    }
    pub(super) fn hide(self: &Rc<Self>, i: usize) {
        self.capture();
        self.layout.borrow_mut().hidden[i] = true;
        self.render();
        self.save()
    }
    pub fn show(self: &Rc<Self>, i: usize) {
        let change = !self.panels[i].frame.is_mapped()
            || self.layout.borrow().hidden[i]
            || (self.single() && self.active.get() != i);
        if change {
            self.capture();
            self.layout.borrow_mut().hidden[i] = false;
            self.layout.borrow_mut().tree.select(i);
            self.active.set(i);
            self.render()
        }
        if let Some(w) = &self.floats.borrow()[i] {
            w.present()
        }
    }
    pub(super) fn toggle(self: &Rc<Self>, i: usize) {
        if self.panels[i].frame.is_mapped() && !self.single() {
            self.hide(i)
        } else {
            self.show(i)
        }
    }
    pub fn scene(self: &Rc<Self>, active: bool) {
        if self.scene.replace(active) != active {
            self.capture();
            self.render()
        }
    }
    pub(super) fn single(&self) -> bool {
        self.focus.get() || self.compact.get()
    }
    pub fn focus_mode(self: &Rc<Self>) {
        self.capture();
        self.focus.set(!self.focus.get());
        self.active.set(EDIT);
        self.layout.borrow_mut().hidden[EDIT] = false;
        self.render()
    }
}
