use super::*;

impl Dock {
    pub(super) fn reset(self: &Rc<Self>) {
        self.dividers.borrow_mut().clear();
        self.layout.replace(Layout::editing());
        self.focus.set(false);
        self.active.set(EDIT);
        self.render();
        self.save();
        self.status.set_text("Disposition initiale rétablie · celle de Godot")
    }
    pub fn editing_layout(self: &Rc<Self>) {
        self.dividers.borrow_mut().clear();
        self.layout.replace(Layout::editing());
        self.focus.set(false);
        self.active.set(EDIT);
        self.render();
        self.save();
        self.status.set_text("Disposition Édition 2D · inspecteur à droite");
    }
    pub(super) fn render(self: &Rc<Self>) {
        let layout = self.layout.borrow().clone();
        let books = self.books.take();
        for book in books {
            while book.n_pages() > 0 {
                book.remove_page(Some(0));
            }
        }
        self.dividers.borrow_mut().clear();
        let mut visible = [false; NUM];
        for i in 0..NUM {
            let p = &self.panels[i];
            let allowed = self.scene.get() || !matches!(i, NODES | INSPECT | ANIM);
            p.side.set_sensitive(allowed);
            let show = allowed && !layout.hidden[i];
            visible[i] = show && !layout.floating[i];
            let detached = show && layout.floating[i];
            p.local.set_propagation_phase(if detached {
                gtk::PropagationPhase::None
            } else {
                gtk::PropagationPhase::Capture
            });
            p.external.set_propagation_phase(if detached {
                gtk::PropagationPhase::Bubble
            } else {
                gtk::PropagationPhase::None
            });
            p.detach.set_icon_name(if detached {
                "window-restore-symbolic"
            } else {
                "window-new-symbolic"
            });
            p.detach.set_tooltip_text(Some(if detached {
                "Réintégrer le panneau"
            } else {
                "Détacher dans une fenêtre"
            }));
            if self.floats.borrow()[i].is_some() {
                if detached {
                    continue;
                }
                let f = self.floats.borrow_mut()[i].take().unwrap();
                f.set_child(None::<&gtk::Widget>);
                f.destroy();
            }
            if let Some(parent) = p.frame.parent() {
                if let Some(split) = parent.downcast_ref::<gtk::Paned>() {
                    if split.start_child().as_ref() == Some(p.frame.upcast_ref()) {
                        split.set_start_child(None::<&gtk::Widget>);
                    } else {
                        split.set_end_child(None::<&gtk::Widget>);
                    }
                } else if let Some(container) = parent.downcast_ref::<gtk::Box>() {
                    container.remove(&p.frame);
                }
            }
            if detached {
                let Some(main) = self.window.upgrade() else {
                    return;
                };
                let (w, h) = layout.size[i];
                let window = gtk::Window::builder()
                    .title(format!("{} — Atelier GBA", TITLES[i]))
                    .transient_for(&main)
                    .destroy_with_parent(true)
                    .default_width(w)
                    .default_height(h)
                    .child(&p.frame)
                    .build();
                window.add_css_class("atelier-glass");
                let title = gtk::HeaderBar::new();
                title.set_show_title_buttons(true);
                title.set_title_widget(Some(&label(TITLES[i], "strong")));
                let dock = icon("window-restore-symbolic", "Réintégrer dans la fenêtre principale");
                let win = window.downgrade();
                dock.connect_clicked(move |_| {
                    if let Some(w) = win.upgrade() {
                        w.close()
                    }
                });
                title.pack_end(&dock);
                window.set_titlebar(Some(&title));
                let d = Rc::downgrade(self);
                window.connect_close_request(move |_| {
                    if let Some(d) = d.upgrade() {
                        d.float(i)
                    }
                    glib::Propagation::Stop
                });
                self.floats.borrow_mut()[i] = Some(window.clone());
                window.present();
            }
        }
        while let Some(w) = self.root.first_child() {
            self.root.remove(&w)
        }
        if self.single() {
            if !visible[self.active.get()] {
                if let Some(i) = [EDIT, PROJECT, NODES, INSPECT, ANIM, GAME, LOG]
                    .into_iter()
                    .find(|&i| visible[i])
                {
                    self.active.set(i)
                }
            }
            for (i, on) in visible.iter_mut().enumerate() {
                *on &= i == self.active.get();
            }
        }
        for (i, p) in self.panels.iter().enumerate() {
            if visible[i] || self.floats.borrow()[i].is_some() {
                p.side.add_css_class("lit")
            } else {
                p.side.remove_css_class("lit")
            }
        }
        if let Some(w) = self.build(&layout.tree, &visible, vec![]) {
            self.root.append(&w)
        } else {
            let b = gtk::Button::with_label("Rétablir la disposition initiale");
            b.set_valign(gtk::Align::Center);
            b.set_halign(gtk::Align::Center);
            b.set_vexpand(true);
            let d = self.clone();
            b.connect_clicked(move |_| d.reset());
            self.root.append(&b);
        }
    }
    pub(super) fn build(self: &Rc<Self>, t: &Tree, on: &[bool; NUM], path: Vec<bool>) -> Option<gtk::Widget> {
        match t {
            Tree::Tabs { ids, active } => {
                let shown: Vec<_> = ids.iter().copied().filter(|&i| on[i]).collect();
                if shown.len() < 2 {
                    return shown.first().map(|&i| self.panels[i].frame.clone().upcast());
                }
                let book = gtk::Notebook::builder()
                    .scrollable(true)
                    .hexpand(true)
                    .vexpand(true)
                    .build();
                book.add_css_class("dock-tabs");
                for &i in &shown {
                    let tab = row(4);
                    tab.append(&gtk::Label::new(Some(TITLES[i])));
                    let close = icon("window-close-symbolic", "Masquer cet onglet");
                    let d = Rc::downgrade(self);
                    close.connect_clicked(move |_| {
                        if let Some(d) = d.upgrade() {
                            d.hide(i)
                        }
                    });
                    tab.append(&close);
                    let frame = &self.panels[i].frame;
                    book.append_page(frame, Some(&tab));
                    book.set_tab_reorderable(frame, true);
                }
                let selected = shown.iter().position(|i| i == active).unwrap_or(0) as u32;
                let d = Rc::downgrade(self);
                book.connect_switch_page(move |book, page, _| {
                    let Some(d) = d.upgrade() else { return };
                    if !d.books.borrow().contains(book) {
                        return;
                    }
                    if let Some(i) = d
                        .panels
                        .iter()
                        .position(|p| p.frame.upcast_ref::<gtk::Widget>() == page)
                    {
                        d.layout.borrow_mut().tree.select(i);
                        if testing() {
                            eprintln!("tab {i}");
                        }
                    }
                });
                let d = Rc::downgrade(self);
                book.connect_page_reordered(move |book, _, _| {
                    let Some(d) = d.upgrade() else { return };
                    let order: Vec<_> = (0..book.n_pages())
                        .filter_map(|n| {
                            let page = book.nth_page(Some(n))?;
                            d.panels
                                .iter()
                                .position(|p| p.frame.upcast_ref::<gtk::Widget>() == &page)
                        })
                        .collect();
                    if order.len() != shown.len() {
                        return;
                    }
                    let mut layout = d.layout.borrow_mut();
                    if let Some((ids, _)) = layout.tree.group(order[0]) {
                        for (slot, id) in ids.iter_mut().filter(|id| shown.contains(id)).zip(order) {
                            *slot = id;
                        }
                    }
                });
                self.books.borrow_mut().push(book.clone());
                let initial = Cell::new(true);
                book.connect_map(move |book| {
                    if initial.replace(false) {
                        book.set_current_page(Some(selected))
                    }
                });
                Some(book.upcast())
            }
            Tree::Panel(i) => on[*i].then(|| self.panels[*i].frame.clone().upcast()),
            Tree::Split {
                horizontal,
                ratio,
                a,
                b,
            } => {
                let mut left = path.clone();
                left.push(false);
                let mut right = path.clone();
                right.push(true);
                let a = self.build(a, on, left);
                let b = self.build(b, on, right);
                match (a, b) {
                    (Some(a), Some(b)) => {
                        let p = gtk::Paned::builder()
                            .orientation(if *horizontal { Horizontal } else { Vertical })
                            .start_child(&a)
                            .end_child(&b)
                            .resize_start_child(true)
                            .resize_end_child(true)
                            .shrink_start_child(false)
                            .shrink_end_child(false)
                            .wide_handle(true)
                            .build();
                        let r = *ratio;
                        p.add_tick_callback(move |p, _| {
                            let size = if p.orientation() == Horizontal {
                                p.width()
                            } else {
                                p.height()
                            };
                            if size == 0 {
                                return glib::ControlFlow::Continue;
                            }
                            p.set_position((size as f64 * r).round() as i32);
                            glib::ControlFlow::Break
                        });
                        self.dividers.borrow_mut().push((path, p.clone()));
                        Some(p.upcast())
                    }
                    (a, b) => a.or(b),
                }
            }
        }
    }
}
