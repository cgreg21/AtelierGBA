use super::*;

impl Studio {
    pub(crate) fn file_row(self: &Rc<Self>, k: &'static str, n: &str, depth: usize, unused: bool) -> gtk::Button {
        let b = gtk::Button::new();
        b.set_child(Some(&file_label(k, n)));
        b.set_widget_name(n);
        b.add_css_class("file");
        b.set_has_frame(false);
        b.set_margin_start(14 * depth as i32);
        if unused {
            b.add_css_class("unused");
        }
        let folder = usages::folder(&self.data.borrow(), k, n).to_owned();
        b.set_tooltip_text(Some(&format!(
            "{}{}Clic droit · usages et dossier",
            if folder.is_empty() {
                String::new()
            } else {
                format!("Dossier {folder}\n")
            },
            if unused { "Aucun usage\n" } else { "" }
        )));
        let st = self.clone();
        let name = n.to_owned();
        b.connect_clicked(move |_| st.open(k, &name));
        let st = self.clone();
        let name = n.to_owned();
        secondary_click(&b, move |button| st.resource_menu(button, k, &name));
        // Comme dans Godot : glisser la ressource sur un nœud de l’arbre.
        let drag = gtk::DragSource::new();
        drag.set_actions(gdk::DragAction::COPY);
        drag.set_content(Some(&gdk::ContentProvider::for_value(&world::payload(k, n).to_value())));
        b.add_controller(drag);
        b
    }
    /// Menu d’une ressource : liste de ses usages, puis son dossier.
    pub(crate) fn resource_menu(self: &Rc<Self>, button: &gtk::Button, k: &'static str, name: &str) {
        let pop = transient_popover(button);
        let body = col(3);
        body.set_margin_top(6);
        body.set_margin_bottom(6);
        body.set_margin_start(6);
        body.set_margin_end(6);
        let found = usages::of(&self.data.borrow(), k, name);
        let ext = GROUPS.iter().find(|g| g.0 == k).map_or("scene", |g| g.2);
        body.append(&label(&format!("Usages de {name}.{ext} · {}", found.len()), "strong"));
        if found.is_empty() {
            body.append(&label(
                "Aucun usage · supprimer cette ressource ne casserait rien",
                "muted",
            ));
        }
        let list = col(0);
        for u in found {
            let line = gtk::Button::with_label(&u.text);
            line.set_has_frame(false);
            line.set_halign(gtk::Align::Start);
            line.set_tooltip_text(Some("Ouvrir cet endroit"));
            let st = self.clone();
            let p = pop.clone();
            line.connect_clicked(move |_| {
                p.popdown();
                go(&st, &u.place);
            });
            list.append(&line);
        }
        body.append(
            &gtk::ScrolledWindow::builder()
                .child(&list)
                .propagate_natural_height(true)
                .max_content_height(320)
                .hscrollbar_policy(gtk::PolicyType::Never)
                .build(),
        );
        let actions = row(4);
        for (caption, delete) in [("Renommer…", false), ("Supprimer…", true)] {
            let b = gtk::Button::with_label(caption);
            b.set_tooltip_text(Some(if delete {
                "Supprimer après avoir choisi un remplacement pour chaque usage"
            } else {
                "Renommer et mettre à jour toutes les références, avec aperçu"
            }));
            let st = self.clone();
            let p = pop.clone();
            let n = name.to_owned();
            let from = button.clone();
            b.connect_clicked(move |_| {
                p.popdown();
                resources::dialog(&st, &from, k, &n, delete);
            });
            actions.append(&b);
        }
        body.append(&actions);
        if k == "scene" {
            let b = gtk::Button::with_label("Nouvelle scène héritée…");
            b.set_tooltip_text(Some(
                "Créer une scène dont la racine est une instance de celle-ci, comme dans Godot",
            ));
            let st = self.clone();
            let p = pop.clone();
            let n = name.to_owned();
            let from = button.clone();
            b.connect_clicked(move |_| {
                p.popdown();
                world::new_inherited(&st, &n, from.upcast_ref());
            });
            body.append(&b);
        }
        body.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        body.append(&label(
            "Dossier · vide pour la racine, « / » pour un sous-dossier",
            "muted",
        ));
        let current = usages::folder(&self.data.borrow(), k, name).to_owned();
        let entry = gtk::Entry::builder()
            .text(current.as_str())
            .placeholder_text("Racine")
            .build();
        body.append(&entry);
        let place = {
            let st = self.clone();
            let p = pop.clone();
            let n = name.to_owned();
            Rc::new(move |path: &str| {
                let result = usages::set_folder(&mut st.data.borrow_mut(), k, &n, path);
                match result {
                    Ok(()) => {
                        st.status.set_text(&format!(
                            "{n} · {}",
                            if path.trim().is_empty() { "racine" } else { path.trim() }
                        ));
                        st.dirty();
                        p.popdown();
                        st.refresh_later();
                    }
                    Err(e) => st.status.set_text(&e),
                }
            })
        };
        let set = place.clone();
        entry.connect_activate(move |e| set(e.text().as_str()));
        let existing = usages::folders(&self.data.borrow(), k);
        if !existing.is_empty() {
            let chips = gtk::FlowBox::builder()
                .selection_mode(gtk::SelectionMode::None)
                .max_children_per_line(3)
                .build();
            for f in std::iter::once(String::new())
                .chain(existing)
                .filter(|f| f != &current)
                .take(12)
            {
                let chip = gtk::Button::with_label(if f.is_empty() { "Racine" } else { &f });
                chip.add_css_class("flat");
                let set = place.clone();
                chip.connect_clicked(move |_| set(&f));
                chips.insert(&chip, -1);
            }
            body.append(&chips);
        }
        pop.set_child(Some(&body));
        pop.popup();
    }
}
