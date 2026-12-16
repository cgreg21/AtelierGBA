use super::*;

impl World {
    pub(in crate::world) fn create_dialog(self: &Rc<Self>) -> Rc<Dialog> {
        self.class_dialog(None)
    }
    /// « Changer le type… » du menu de l’arbre : le même dialogue de classes.
    pub(in crate::world) fn change_type_dialog(self: &Rc<Self>, n: &str) -> Rc<Dialog> {
        self.class_dialog(Some(n.to_owned()))
    }
    pub(super) fn class_dialog(self: &Rc<Self>, change: Option<String>) -> Rc<Dialog> {
        let caption = if change.is_some() {
            "Changer le type"
        } else {
            "Créer un nœud"
        };
        let window = gtk::Window::builder()
            .title(caption)
            .modal(true)
            .default_width(680)
            .default_height(560)
            .build();
        let header = gtk::HeaderBar::new();
        header.set_title_widget(Some(&label(caption, "strong")));
        window.set_titlebar(Some(&header));
        if let Some(parent) = self.canvas.root().and_downcast::<gtk::Window>() {
            window.set_transient_for(Some(&parent));
        }
        let body = col(10);
        body.add_css_class("node-dialog");
        body.set_margin_start(16);
        body.set_margin_end(16);
        body.set_margin_top(16);
        body.set_margin_bottom(16);
        let parent = change.clone().unwrap_or_else(|| self.selected.borrow().clone());
        let current = text(&self.st.data.borrow()["scene"][&self.name][&parent], "type").to_owned();
        body.append(&label(
            &match &change {
                Some(n) => format!("Changer le type de {} / {n} · {current} pour l’instant", self.name),
                None => format!("Ajouter sous {} / {parent}", self.name),
            },
            "strong",
        ));
        let search = gtk::SearchEntry::builder()
            .placeholder_text("Rechercher un type ou un usage…")
            .hexpand(true)
            .build();
        let category = combo(CATEGORIES.iter().map(|s| s.to_string()), "Tous");
        let filters = row(8);
        filters.append(&search);
        filters.append(&category);
        body.append(&filters);
        let list = gtk::ListBox::new();
        list.set_selection_mode(gtk::SelectionMode::Single);
        list.set_activate_on_single_click(false);
        let columns = row(14);
        let scroll = gtk::ScrolledWindow::builder()
            .child(&list)
            .hexpand(true)
            .vexpand(true)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .min_content_height(220)
            .build();
        columns.append(&scroll);
        let info = col(10);
        info.set_size_request(215, -1);
        let title = label("", "strong");
        let detail = label("", "node-description");
        detail.set_wrap(true);
        detail.set_max_width_chars(28);
        info.append(&title);
        info.append(&detail);
        columns.append(&info);
        body.append(&columns);
        let count = label("", "muted");
        body.append(&count);
        let name = gtk::Entry::builder()
            .placeholder_text("Nom du nœud")
            .max_length(24)
            .hexpand(true)
            .build();
        let naming = row(8);
        naming.append(&label("Nom", "strong"));
        naming.append(&name);
        body.append(&naming);
        let message = label("", "error");
        message.set_wrap(true);
        message.set_max_width_chars(70);
        body.append(&message);
        let buttons = row(8);
        buttons.append(&grow());
        let cancel = gtk::Button::with_label("Annuler");
        let create = gtk::Button::with_label(if change.is_some() { "Changer" } else { "Créer" });
        if change.is_some() {
            naming.set_visible(false);
        }
        create.add_css_class("suggested-action");
        buttons.append(&cancel);
        buttons.append(&create);
        body.append(&buttons);
        window.set_child(Some(&body));
        let dialog = Rc::new(Dialog {
            window: window.downgrade(),
            world: Rc::downgrade(self),
            parent,
            search,
            category,
            list,
            name,
            title,
            detail,
            message,
            count,
            create,
            types: RefCell::new(vec![]),
            rows: RefCell::new(vec![]),
            suggestion: RefCell::new(String::new()),
            change,
        });
        let weak = Rc::downgrade(&dialog);
        dialog.search.connect_changed(move |_| {
            if let Some(d) = weak.upgrade() {
                d.refresh();
            }
        });
        let weak = Rc::downgrade(&dialog);
        dialog.category.connect_changed(move |_| {
            if let Some(d) = weak.upgrade() {
                d.refresh();
            }
        });
        let weak = Rc::downgrade(&dialog);
        dialog.list.connect_row_selected(move |_, _| {
            if let Some(d) = weak.upgrade() {
                d.selected();
            }
        });
        let weak = Rc::downgrade(&dialog);
        dialog.list.connect_row_activated(move |_, _| {
            if let Some(d) = weak.upgrade() {
                d.submit();
            }
        });
        let weak = Rc::downgrade(&dialog);
        dialog.name.connect_changed(move |_| {
            if let Some(d) = weak.upgrade() {
                d.validate();
            }
        });
        let weak = Rc::downgrade(&dialog);
        dialog.name.connect_activate(move |_| {
            if let Some(d) = weak.upgrade() {
                d.submit();
            }
        });
        let weak = Rc::downgrade(&dialog);
        dialog.create.connect_clicked(move |_| {
            if let Some(d) = weak.upgrade() {
                d.submit();
            }
        });
        let owner = window.downgrade();
        cancel.connect_clicked(move |_| {
            if let Some(w) = owner.upgrade() {
                w.close();
            }
        });
        let keys = gtk::EventControllerKey::new();
        let weak = Rc::downgrade(&dialog);
        keys.connect_key_pressed(move |_, key, _, _| {
            let Some(d) = weak.upgrade() else {
                return glib::Propagation::Proceed;
            };
            match key {
                gdk::Key::Escape => {
                    if let Some(w) = d.window.upgrade() {
                        w.close();
                    }
                }
                _ => return glib::Propagation::Proceed,
            }
            glib::Propagation::Stop
        });
        window.add_controller(keys);
        let navigation = gtk::EventControllerKey::new();
        navigation.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak = Rc::downgrade(&dialog);
        navigation.connect_key_pressed(move |_, key, _, _| {
            if !matches!(key, gdk::Key::Up | gdk::Key::Down) {
                return glib::Propagation::Proceed;
            }
            let Some(d) = weak.upgrade() else {
                return glib::Propagation::Proceed;
            };
            let index = d.list.selected_row().map_or(0, |r| r.index());
            let next = if key == gdk::Key::Down {
                index + 1
            } else {
                (index - 1).max(0)
            };
            if let Some(row) = d.list.row_at_index(next) {
                d.list.select_row(Some(&row));
                if let Some(scroll) = d
                    .list
                    .ancestor(gtk::ScrolledWindow::static_type())
                    .and_downcast::<gtk::ScrolledWindow>()
                {
                    let rect = row.allocation();
                    scroll
                        .vadjustment()
                        .clamp_page(rect.y() as f64, (rect.y() + rect.height()) as f64);
                }
            }
            glib::Propagation::Stop
        });
        dialog.search.add_controller(navigation);
        // Le champ de recherche garde Échap pour lui : il ferme donc le dialogue.
        let owner = window.downgrade();
        dialog.search.connect_stop_search(move |_| {
            if let Some(w) = owner.upgrade() {
                w.close();
            }
        });
        let weak = Rc::downgrade(&dialog);
        dialog.search.connect_activate(move |_| {
            if let Some(d) = weak.upgrade() {
                d.submit();
            }
        });
        let keep = dialog.clone();
        window.connect_destroy(move |_| {
            let _ = &keep;
        });
        dialog.refresh();
        let start = if dialog.change.is_some() {
            current.as_str()
        } else {
            "Sprite2D"
        };
        if let Some(index) = dialog.rows.borrow().iter().position(|t| *t == start) {
            dialog.list.select_row(dialog.list.row_at_index(index as i32).as_ref());
        }
        window.present();
        dialog.search.grab_focus();
        // La liste n’a sa taille qu’une fois affichée : montrer alors le type choisi.
        let weak = Rc::downgrade(&dialog);
        glib::timeout_add_local_once(std::time::Duration::from_millis(80), move || {
            if let Some(d) = weak.upgrade() {
                d.selected();
            }
        });
        dialog
    }
    pub(in crate::world) fn creation_scenario(self: &Rc<Self>) {
        self.choose("World");
        let original = self.st.data.borrow()["scene"][&self.name].clone();
        let dialog = self.create_dialog();
        dialog.category.set_active_id(Some("Audio"));
        assert_eq!(dialog.types.borrow().len(), 2);
        dialog.name.set_text("SonDuHeros");
        dialog.search.set_text("Music");
        assert_eq!(dialog.kind(), Some("MusicPlayer"));
        assert_eq!(dialog.name.text(), "SonDuHeros");
        dialog.search.set_text("introuvable");
        assert!(!dialog.create.is_sensitive());
        assert_eq!(dialog.title.text(), "Aucun résultat");
        dialog.category.set_active_id(Some("Tous"));
        dialog.search.set_text("Timer");
        assert_eq!(dialog.kind(), Some("Timer"));
        dialog.name.set_text("World");
        assert!(!dialog.create.is_sensitive());
        dialog.submit();
        assert_eq!(dialog.name.text(), "World");
        assert_eq!(self.st.data.borrow()["scene"][&self.name], original);
        dialog.name.set_text("HorlogeTest");
        assert!(dialog.create.is_sensitive());
        dialog.create.emit_clicked();
        assert_eq!(
            self.st.data.borrow()["scene"][&self.name]["HorlogeTest"]["parent"],
            "World"
        );
        assert_eq!(
            self.st.data.borrow()["scene"][&self.name]["HorlogeTest"]["type"],
            "Timer"
        );
        assert_eq!(*self.selected.borrow(), "HorlogeTest");
        self.choose("World");
        assert!(self.history.restore(false));
        assert_eq!(self.st.data.borrow()["scene"][&self.name], original);
        assert!(self.history.restore(true));
        assert_eq!(
            self.st.data.borrow()["scene"][&self.name]["HorlogeTest"]["type"],
            "Timer"
        );
        assert!(self.history.restore(false));
        self.refresh();
        let canceled = self.create_dialog();
        canceled.name.set_text("Abandon");
        canceled.window.upgrade().unwrap().close();
        assert_eq!(self.st.data.borrow()["scene"][&self.name], original);
        if let Some(dock) = self.st.dock.get() {
            dock.editing_layout();
        }
        self.create_dialog();
        eprintln!("création · catégories, recherche, nom conservé, validation, ajout, annulation et rétablissement conformes");
    }
}
