use super::*;

impl Manager {
    pub(super) fn fill(&self) {
        while let Some(c) = self.list.first_child() {
            self.list.remove(&c);
        }
        let query = self.search.text().trim().to_lowercase();
        let mut items: Vec<Item> = recents().into_iter().map(|(p, t)| Item::Source(p, t)).collect();
        items.retain(|it| {
            query.is_empty()
                || it.title().to_lowercase().contains(&query)
                || matches!(it, Item::Source(p, _) if p.display().to_string().to_lowercase().contains(&query))
        });
        match self.sort.selected() {
            1 => items.sort_by_key(|it| it.title().to_lowercase()),
            2 => {
                items.sort_by_key(|it| it.title().to_lowercase());
                items.reverse()
            }
            // Récents : dossiers sources par date.
            _ => items.sort_by_key(|it| match it {
                Item::Source(_, t) => u64::MAX - t,
            }),
        }
        for (i, it) in items.iter().enumerate() {
            let line = row(10);
            line.set_margin_top(6);
            line.set_margin_bottom(6);
            line.set_margin_start(8);
            line.set_margin_end(8);
            let text = col(2);
            text.set_hexpand(true);
            let title = label(&it.title(), "strong");
            text.append(&title);
            let (path, badge, when) = match it {
                Item::Source(p, t) => (
                    p.display().to_string(),
                    if disk::is_source(p) {
                        "Dossier source"
                    } else {
                        "Introuvable"
                    },
                    ago(*t),
                ),
            };
            let path = label(&path, "muted");
            path.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
            text.append(&path);
            line.append(&text);
            let meta = col(2);
            meta.append(&label(badge, if badge == "Introuvable" { "error" } else { "scene" }));
            meta.append(&label(&when, "muted"));
            line.append(&meta);
            let r = gtk::ListBoxRow::new();
            r.set_child(Some(&line));
            r.set_widget_name(&i.to_string());
            self.list.append(&r);
        }
        if items.is_empty() {
            let r = gtk::ListBoxRow::new();
            r.set_selectable(false);
            r.set_activatable(false);
            let empty = label(
                if query.is_empty() {
                    "Aucun projet · créez-en un ou importez un dossier"
                } else {
                    "Aucun résultat"
                },
                "muted",
            );
            empty.set_margin_top(18);
            empty.set_margin_bottom(18);
            empty.set_xalign(0.5);
            r.set_child(Some(&empty));
            self.list.append(&r);
        }
        self.items.replace(items);
        if let Some(first) = self.list.row_at_index(0).filter(|r| r.is_selectable()) {
            self.list.select_row(Some(&first));
        }
        self.sync();
    }
    pub(super) fn open_selected(&self) {
        let result = match self.selected() {
            None => return,
            Some(Item::Source(p, _)) if !disk::is_source(&p) => {
                self.status
                    .set_text(&format!("{} : {} introuvable", p.display(), disk::MANIFEST));
                return;
            }
            Some(Item::Source(p, _)) => launch(&p.display().to_string()),
        };
        match result {
            Ok(()) => self.app.quit(),
            Err(e) => self.status.set_text(&e.to_string()),
        }
    }
    pub(super) fn choose_folder(self: &Rc<Self>, title: &str, then: impl Fn(&Rc<Self>, PathBuf) + 'static) {
        let dialog = gtk::FileChooserNative::new(
            Some(title),
            Some(&self.window),
            gtk::FileChooserAction::SelectFolder,
            Some("Choisir"),
            Some("Annuler"),
        );
        let m = self.clone();
        dialog.connect_response(move |d, r| {
            if r == gtk::ResponseType::Accept {
                if let Some(path) = d.file().and_then(|f| f.path()) {
                    then(&m, path)
                }
            }
            d.destroy();
        });
        dialog.show();
    }
    pub(super) fn import(self: &Rc<Self>) {
        self.choose_folder("Importer un dossier de projet", |m, path| {
            if disk::is_source(&path) {
                remember(&path);
                m.fill();
                m.status.set_text(&format!("{} ajouté", path.display()));
            } else {
                m.status
                    .set_text(&format!("Aucun {} dans {}", disk::MANIFEST, path.display()));
            }
        });
    }
    pub(super) fn create_dialog(self: &Rc<Self>) {
        let dialog = gtk::Window::builder()
            .transient_for(&self.window)
            .modal(true)
            .title("Nouveau projet")
            .default_width(460)
            .build();
        let body = col(8);
        body.set_margin_top(14);
        body.set_margin_bottom(14);
        body.set_margin_start(14);
        body.set_margin_end(14);
        body.append(&label("Nom du projet", "strong"));
        let name = gtk::Entry::builder().placeholder_text("mon_jeu").build();
        body.append(&name);
        body.append(&label("Emplacement", "strong"));
        let place = row(6);
        let location = Rc::new(RefCell::new(default_location()));
        let shown = label(&location.borrow().display().to_string(), "muted");
        shown.set_hexpand(true);
        shown.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
        place.append(&shown);
        let browse = gtk::Button::with_label("Choisir…");
        place.append(&browse);
        body.append(&place);
        let target = label("", "muted");
        target.set_wrap(true);
        body.append(&target);
        body.append(&label("Modèle", "strong"));
        let model = gtk::DropDown::from_strings(&library::TEMPLATES);
        body.append(&model);
        let error = label("", "error");
        error.set_wrap(true);
        body.append(&error);
        let actions = row(6);
        actions.append(&grow());
        let cancel = gtk::Button::with_label("Annuler");
        let ok = gtk::Button::with_label("Créer et ouvrir");
        ok.add_css_class("suggested-action");
        actions.append(&cancel);
        actions.append(&ok);
        body.append(&actions);
        dialog.set_child(Some(&body));

        let update = {
            let (name, location, target, ok) = (name.clone(), location.clone(), target.clone(), ok.clone());
            move || {
                let n = name.text().trim().to_owned();
                let valid = !n.is_empty() && !n.contains('/') && !n.starts_with('.');
                ok.set_sensitive(valid);
                target.set_text(&if valid {
                    format!("Dossier du projet · {}", location.borrow().join(&n).display())
                } else {
                    "Donnez un nom de dossier, sans « / »".into()
                });
            }
        };
        update();
        let u = update.clone();
        name.connect_changed(move |_| u());
        let (m, loc, shown2, u) = (self.clone(), location.clone(), shown.clone(), update.clone());
        browse.connect_clicked(move |_| {
            let (loc, shown2, u) = (loc.clone(), shown2.clone(), u.clone());
            m.choose_folder("Emplacement du nouveau projet", move |_, path| {
                shown2.set_text(&path.display().to_string());
                loc.replace(path);
                u();
            });
        });
        let d = dialog.clone();
        cancel.connect_clicked(move |_| d.close());
        let (m, d, field) = (self.clone(), dialog.clone(), name.clone());
        let go = move || {
            let n = field.text().trim().to_owned();
            let dest = location.borrow().join(&n);
            let title = library::TEMPLATES[model.selected() as usize % library::TEMPLATES.len()];
            let result = library::template_named(title)
                .and_then(|p| disk::create(&dest, &p))
                .and_then(|_| {
                    remember(&dest);
                    launch(&dest.display().to_string())
                });
            match result {
                Ok(()) => {
                    d.close();
                    m.app.quit();
                }
                Err(e) => error.set_text(&e.to_string()),
            }
        };
        let g = go.clone();
        ok.connect_clicked(move |_| g());
        let ok2 = ok.clone();
        name.connect_activate(move |_| {
            if ok2.is_sensitive() {
                go()
            }
        });
        dialog.present();
        name.grab_focus();
    }
}
