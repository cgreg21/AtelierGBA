use super::*;

impl Completer {
    pub fn new(
        view: &gtk::TextView,
        studio: &Rc<Studio>,
        name: &str,
        words: Option<sourceview5::Completion>,
    ) -> Rc<Self> {
        let c = Rc::new(Self {
            view: view.downgrade(),
            studio: studio.clone(),
            name: name.to_owned(),
            words,
            open: RefCell::new(None),
            busy: Cell::new(false),
        });
        let buf = view.buffer();
        // Ouverture automatique après `.`, `$` ou `"` tapés.
        let weak = Rc::downgrade(&c);
        buf.connect_insert_text(move |_, _, text| {
            let Some(c) = weak.upgrade() else { return };
            if c.busy.get() || !matches!(text, "." | "$" | "\"") {
                return;
            }
            let weak = Rc::downgrade(&c);
            glib::idle_add_local_once(move || {
                if let Some(c) = weak.upgrade() {
                    c.show(false)
                }
            });
        });
        // Filtrer pendant la saisie, fermer si le curseur part ailleurs.
        let weak = Rc::downgrade(&c);
        buf.connect_changed(move |_| {
            let Some(c) = weak.upgrade() else { return };
            if c.open.borrow().is_some() && !c.busy.get() {
                let weak = Rc::downgrade(&c);
                glib::idle_add_local_once(move || {
                    if let Some(c) = weak.upgrade() {
                        c.refresh()
                    }
                });
            }
        });
        let weak = Rc::downgrade(&c);
        buf.connect_mark_set(move |b, _, mark| {
            let Some(c) = weak.upgrade() else { return };
            if mark == &b.get_insert() && !c.busy.get() {
                let start = c.open.borrow().as_ref().map(|o| o.start);
                if start.is_some_and(|s| b.cursor_position() < s) {
                    c.close();
                }
            }
        });
        let focus = gtk::EventControllerFocus::new();
        let weak = Rc::downgrade(&c);
        focus.connect_leave(move |_| {
            if let Some(c) = weak.upgrade() {
                c.close()
            }
        });
        view.add_controller(focus);
        c
    }
    pub fn is_open(&self) -> bool {
        self.open.borrow().is_some()
    }
    pub(super) fn refresh(self: &Rc<Self>) {
        if self.is_open() {
            self.show(false)
        }
    }
    /// Ouvre ou met à jour la liste. `explicit` : demandé par Ctrl + Espace.
    pub fn show(self: &Rc<Self>, explicit: bool) {
        let Some(view) = self.view.upgrade() else {
            return;
        };
        let b = view.buffer();
        if b.has_selection() {
            return self.close();
        }
        let cursor = b.iter_at_offset(b.cursor_position());
        let mut start = cursor;
        start.set_line_offset(0);
        let line = b.text(&start, &cursor, false).to_string();
        let found = {
            let Ok(p) = self.studio.data.try_borrow() else {
                return;
            };
            RECENT.with(|r| suggestions(&p, &self.name, cursor.line() as usize, &line, &r.borrow()))
        };
        if found.items.is_empty() || (!explicit && found.token.is_empty() && !found.quoted) {
            if explicit {
                self.studio.status.set_text("Aucune suggestion ici");
            }
            return self.close();
        }
        let from = cursor.offset() - found.token.chars().count() as i32;
        let Some(open) = self.open.borrow_mut().take().or_else(|| self.build(&view)) else {
            return;
        };
        // Les mots de GtkSourceView se taisent tant que cette liste est ouverte.
        if let Some(words) = &self.words {
            words.hide();
        }
        // La liste s’aligne sur le début du texte remplacé.
        let anchor = b.iter_at_offset(from);
        let rect = view.iter_location(&anchor);
        let (x, y) = view.buffer_to_window_coords(gtk::TextWindowType::Widget, rect.x(), rect.y());
        open.pop
            .set_pointing_to(Some(&gdk::Rectangle::new(x, y, 1, rect.height())));
        while let Some(child) = open.list.first_child() {
            open.list.remove(&child);
        }
        for item in found.items.iter().take(200) {
            let r = row(12);
            let text = label(&item.text, "suggestion");
            text.set_hexpand(true);
            text.set_xalign(0.);
            let kind = label(item.kind, "dim-label");
            kind.set_xalign(1.);
            r.append(&text);
            r.append(&kind);
            open.list.append(&r);
        }
        *open.items.borrow_mut() = found.items;
        if let Some(first) = open.list.row_at_index(0) {
            open.list.select_row(Some(&first));
        }
        let shown = open.pop.is_visible();
        let pop = open.pop.clone();
        *self.open.borrow_mut() = Some(Open { start: from, ..open });
        if !shown {
            pop.popup();
        }
    }
    pub(super) fn build(self: &Rc<Self>, view: &gtk::TextView) -> Option<Open> {
        let pop = gtk::Popover::new();
        pop.set_parent(view);
        pop.set_position(gtk::PositionType::Bottom);
        pop.set_has_arrow(false);
        // Sans saisie du clavier : la frappe continue dans l’éditeur.
        pop.set_autohide(false);
        pop.set_can_focus(false);
        let list = gtk::ListBox::new();
        list.set_can_focus(false);
        let scroll = gtk::ScrolledWindow::builder()
            .child(&list)
            .min_content_width(380)
            .min_content_height(7 * 30)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .build();
        list.set_adjustment(Some(&scroll.vadjustment()));
        let detail = label("", "hint");
        detail.set_wrap(true);
        detail.set_xalign(0.);
        detail.set_max_width_chars(48);
        let body = col(4);
        body.append(&scroll);
        body.append(&detail);
        pop.set_child(Some(&body));
        let items: Rc<RefCell<Vec<Item>>> = Rc::default();
        let (st, name, shown, info) = (self.studio.clone(), self.name.clone(), items.clone(), detail.clone());
        list.connect_row_selected(move |_, r| {
            let text = r
                .and_then(|r| shown.borrow().get(r.index() as usize).cloned())
                .and_then(|item| {
                    let p = st.data.try_borrow().ok()?;
                    describe(p["script"][&name].as_str().unwrap_or(""), &item)
                });
            info.set_visible(text.is_some());
            info.set_text(&text.unwrap_or_default());
        });
        let weak = Rc::downgrade(self);
        list.connect_row_activated(move |_, r| {
            if let Some(c) = weak.upgrade() {
                c.accept(r.index())
            }
        });
        pop.connect_closed(|p| p.unparent());
        Some(Open {
            pop,
            list,
            items,
            start: 0,
        })
    }
    pub fn close(&self) {
        if let Some(open) = self.open.borrow_mut().take() {
            open.pop.popdown();
        }
    }
    /// Insère la proposition `index` à la place du texte tapé.
    pub(super) fn accept(&self, index: i32) {
        let Some(open) = self.open.borrow_mut().take() else {
            return;
        };
        open.pop.popdown();
        let Some(item) = open.items.borrow().get(index as usize).cloned() else {
            return;
        };
        let Some(view) = self.view.upgrade() else {
            return;
        };
        let b = view.buffer();
        let (text, (from, to)) = expand(&item.text);
        self.busy.set(true);
        b.begin_user_action();
        let mut a = b.iter_at_offset(open.start);
        let mut z = b.iter_at_offset(b.cursor_position());
        b.delete(&mut a, &mut z);
        let mut at = b.iter_at_offset(open.start);
        b.insert(&mut at, &text);
        b.end_user_action();
        let sel_a = b.iter_at_offset(open.start + from as i32);
        let sel_z = b.iter_at_offset(open.start + to as i32);
        b.select_range(&sel_z, &sel_a);
        self.busy.set(false);
        view.scroll_mark_onscreen(&b.get_insert());
        RECENT.with(|r| {
            let mut r = r.borrow_mut();
            r.retain(|t| t != &item.text);
            r.insert(0, item.text.clone());
            r.truncate(30);
        });
    }
    /// Touches de la liste ouverte. Renvoie vrai si la touche est consommée.
    pub fn key(&self, k: gdk::Key) -> bool {
        let (list, count) = match self.open.borrow().as_ref() {
            Some(o) => (o.list.clone(), o.items.borrow().len().min(200) as i32),
            None => return false,
        };
        let current = list.selected_row().map_or(0, |r| r.index());
        let go = |i: i32| {
            if let Some(r) = list.row_at_index(i.rem_euclid(count.max(1))) {
                list.select_row(Some(&r));
                // Faire défiler jusqu’à la ligne choisie.
                if let Some(adj) = list.adjustment() {
                    let (_, y) = r.translate_coordinates(&list, 0., 0.).unwrap_or((0., 0.));
                    let h = r.height() as f64;
                    if y < adj.value() {
                        adj.set_value(y);
                    } else if y + h > adj.value() + adj.page_size() {
                        adj.set_value(y + h - adj.page_size());
                    }
                }
            }
        };
        match k {
            gdk::Key::Down => go(current + 1),
            gdk::Key::Up => go(current - 1),
            gdk::Key::Page_Down => go((current + 7).min(count - 1)),
            gdk::Key::Page_Up => go((current - 7).max(0)),
            gdk::Key::Return | gdk::Key::KP_Enter | gdk::Key::Tab => self.accept(current),
            gdk::Key::Escape => self.close(),
            _ => return false,
        }
        true
    }
}
