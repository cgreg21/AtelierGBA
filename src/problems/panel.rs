use super::*;

impl Panel {
    /// Remplace le contenu de `bottom` par « Problèmes · Journal » ;
    /// `journal` reçoit l’ancien contenu.
    pub fn install(
        st: &Rc<Studio>,
        bottom: &gtk::Box,
        journal: &gtk::Widget,
        open: impl Fn(&Problem) + 'static,
    ) -> Rc<Self> {
        let stack = gtk::Stack::new();
        stack.set_vexpand(true);
        let switcher = gtk::StackSwitcher::builder().stack(&stack).build();
        let filter = gtk::SearchEntry::builder()
            .placeholder_text("Filtrer les problèmes…")
            .hexpand(true)
            .build();
        let errors_only = gtk::ToggleButton::with_label("Erreurs seulement");
        let summary = label("", "muted");
        let head = row(8);
        head.append(&switcher);
        head.append(&summary);
        head.append(&grow());
        bottom.append(&head);
        let list = gtk::ListBox::new();
        list.add_css_class("problems");
        list.set_selection_mode(gtk::SelectionMode::Single);
        let empty = label("Aucun problème   ·   F4 vérifie tout le projet", "muted");
        empty.set_margin_top(18);
        list.set_placeholder(Some(&empty));
        let page = col(6);
        let tools = row(6);
        tools.append(&filter);
        tools.append(&errors_only);
        page.append(&tools);
        page.append(&gtk::ScrolledWindow::builder().child(&list).vexpand(true).build());
        stack.add_titled(journal, Some("journal"), "Journal");
        stack.add_titled(&page, Some("problemes"), "Problèmes");
        bottom.append(&stack);
        let panel = Rc::new(Self {
            stack,
            list,
            filter,
            errors_only,
            summary,
            items: RefCell::default(),
            log: RefCell::default(),
            generation: Cell::new(0),
            studio: Rc::downgrade(st),
            open: Box::new(open),
        });
        let p = Rc::downgrade(&panel);
        panel.filter.connect_search_changed(move |_| {
            if let Some(p) = p.upgrade() {
                p.render()
            }
        });
        let p = Rc::downgrade(&panel);
        panel.errors_only.connect_toggled(move |_| {
            if let Some(p) = p.upgrade() {
                p.render()
            }
        });
        let p = Rc::downgrade(&panel);
        panel.list.connect_row_activated(move |_, r| {
            let Some(p) = p.upgrade() else { return };
            let problem = r
                .widget_name()
                .parse::<usize>()
                .ok()
                .and_then(|i| p.items.borrow().get(i).cloned());
            if let Some(problem) = problem {
                (p.open)(&problem)
            }
        });
        panel
    }
    pub fn show_problems(&self) {
        self.stack.set_visible_child_name("problemes");
    }
    pub fn show_log(&self) {
        self.stack.set_visible_child_name("journal");
    }
    /// Relit le projet ; `log` remplace le journal retenu s’il est donné.
    pub fn update(&self, p: &Value, log: Option<Option<String>>) {
        if let Some(log) = log {
            *self.log.borrow_mut() = log;
        }
        let found = collect(p, self.log.borrow().as_deref());
        *self.items.borrow_mut() = found;
        self.render();
    }
    /// Mise à jour une fois la saisie posée, pas à chaque modification.
    pub fn later(self: &Rc<Self>) {
        let turn = self.generation.get().wrapping_add(1);
        self.generation.set(turn);
        let (panel, st) = (Rc::downgrade(self), self.studio.clone());
        glib::timeout_add_local_once(Duration::from_millis(800), move || {
            let (Some(panel), Some(st)) = (panel.upgrade(), st.upgrade()) else {
                return;
            };
            if panel.generation.get() != turn {
                return;
            }
            let Ok(p) = st.data.try_borrow() else { return };
            panel.update(&p, None);
        });
    }
    pub fn errors(&self) -> usize {
        self.items
            .borrow()
            .iter()
            .filter(|p| p.severity == Severity::Error)
            .count()
    }
    pub(super) fn render(&self) {
        while let Some(child) = self.list.first_child() {
            self.list.remove(&child);
        }
        let items = self.items.borrow();
        let query = self.filter.text();
        let errors_only = self.errors_only.is_active();
        for (i, problem) in items.iter().enumerate() {
            if !shown(problem, &query, errors_only) {
                continue;
            }
            let line = row(10);
            line.set_margin_top(3);
            line.set_margin_bottom(3);
            line.set_margin_start(6);
            line.set_margin_end(6);
            let icon = gtk::Image::from_icon_name(match problem.severity {
                Severity::Error => "dialog-error-symbolic",
                Severity::Warning => "dialog-warning-symbolic",
            });
            icon.add_css_class(match problem.severity {
                Severity::Error => "error",
                Severity::Warning => "warning",
            });
            let origin = label(problem.origin.label(), "muted");
            origin.set_width_chars(11);
            origin.set_xalign(0.);
            let message = label(&problem.message, "problem-text");
            message.set_hexpand(true);
            message.set_xalign(0.);
            message.set_wrap(true);
            message.set_selectable(false);
            let place = label(&problem.place.caption(), "muted");
            place.set_xalign(1.);
            line.append(&icon);
            line.append(&origin);
            line.append(&message);
            line.append(&place);
            let entry = gtk::ListBoxRow::new();
            entry.set_child(Some(&line));
            entry.set_widget_name(&i.to_string());
            entry.set_tooltip_text(Some(match problem.place {
                Place::Nowhere => "Clic ou Entrée : voir le journal",
                _ => "Clic ou Entrée : ouvrir l’endroit en cause",
            }));
            self.list.append(&entry);
        }
        let errors = items.iter().filter(|p| p.severity == Severity::Error).count();
        let warnings = items.len() - errors;
        let plural = |n: usize, word: &str| format!("{n} {word}{}", if n > 1 { "s" } else { "" });
        self.summary.set_text(&match (errors, warnings) {
            (0, 0) => "✓ Aucun problème".to_owned(),
            (e, 0) => plural(e, "erreur"),
            (0, w) => plural(w, "avertissement"),
            (e, w) => format!("{} · {}", plural(e, "erreur"), plural(w, "avertissement")),
        });
        if let Some(page) = self.stack.child_by_name("problemes") {
            self.stack.page(&page).set_title(&if items.is_empty() {
                "Problèmes".to_owned()
            } else {
                format!("Problèmes ({})", items.len())
            });
        }
    }
}
