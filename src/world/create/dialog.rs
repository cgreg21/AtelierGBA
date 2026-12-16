use super::*;

impl Dialog {
    pub(super) fn class(&self) -> Option<&'static str> {
        self.list
            .selected_row()
            .and_then(|r| self.rows.borrow().get(r.index() as usize).copied())
    }
    pub(super) fn kind(&self) -> Option<&'static str> {
        self.class().filter(|c| !classes::is_abstract(c))
    }
    pub(super) fn validate(&self) {
        let Some(world) = self.world.upgrade() else { return };
        let result = match (self.class(), &self.change) {
            (None, _) => Err("Aucun type sélectionné.".to_owned()),
            (Some(c), _) if classes::is_abstract(c) => {
                Err(format!("{c} est une classe abstraite : choisissez une classe dérivée."))
            }
            (Some(kind), Some(n)) => {
                let p = world.st.data.borrow();
                let old = text(&p["scene"][&world.name][n], "type");
                if kind == old {
                    Err(format!("{n} est déjà un {kind}."))
                } else {
                    Ok(())
                }
            }
            (Some(kind), None) => prepare(
                &world.st.data.borrow(),
                &world.name,
                &self.parent,
                kind,
                self.name.text().trim(),
            )
            .map(|_| ()),
        };
        self.create.set_sensitive(result.is_ok());
        self.message.set_text(result.err().as_deref().unwrap_or(""));
    }
    pub(super) fn selected(&self) {
        let Some(class) = self.class() else {
            self.title.set_text("Aucun résultat");
            self.detail.set_text("Essayez un autre mot ou la catégorie Tous.");
            self.validate();
            return;
        };
        let parents = classes::chain(class)[1..].join(" ‹ ");
        let inherits = if parents.is_empty() {
            String::new()
        } else {
            format!("Hérite de {parents}\n\n")
        };
        self.title.set_text(class);
        let Some(kind) = self.kind() else {
            self.detail.set_text(&format!(
                "Classe abstraite\n\n{inherits}{}",
                classes::abstract_description(class)
            ));
            self.validate();
            return;
        };
        let Some(world) = self.world.upgrade() else { return };
        let (category, detail) = description(kind);
        self.detail.set_text(&format!("{category}\n\n{inherits}{detail}"));
        if self.change.is_some() {
            self.validate();
            return;
        }
        let name = available_name(&world.st.data.borrow()["scene"][&world.name], kind);
        let automatic = self.name.text().is_empty() || self.name.text().as_str() == *self.suggestion.borrow();
        self.suggestion.replace(name.clone());
        if automatic {
            self.name.set_text(&name);
        }
        self.validate();
        self.list.add_tick_callback(|list, _| {
            if let (Some(row), Some(scroll)) = (
                list.selected_row(),
                list.ancestor(gtk::ScrolledWindow::static_type())
                    .and_downcast::<gtk::ScrolledWindow>(),
            ) {
                let rect = row.allocation();
                scroll
                    .vadjustment()
                    .clamp_page(rect.y() as f64, (rect.y() + rect.height()) as f64);
            }
            glib::ControlFlow::Break
        });
    }
    pub(super) fn refresh(&self) {
        let previous = self.kind();
        while let Some(child) = self.list.first_child() {
            self.list.remove(&child);
        }
        let types = results(
            &self.search.text(),
            self.category.active_id().as_deref().unwrap_or("Tous"),
        );
        self.count.set_text(&format!("{} types", types.len()));
        // Comme Godot : les types trouvés sous leurs classes parentes, en arbre.
        let rows: Vec<_> = classes::tree(&types)
            .into_iter()
            .map(|(c, depth)| {
                let item = row(10);
                item.add_css_class("node-type");
                // Retrait de l’arbre : un espace fixe, que le style des lignes n’écrase pas.
                let indent = gtk::Box::new(gtk::Orientation::Horizontal, 0);
                indent.set_size_request(depth as i32 * 18, -1);
                item.append(&indent);
                let found = types.contains(&c);
                let category = if classes::is_abstract(c) { "" } else { description(c).0 };
                let glyph = match category {
                    "Audio" => "♫",
                    "Personnages" => "◆",
                    "Interface" => "T",
                    "Affichage" => "▧",
                    "" => "○",
                    _ => "◇",
                };
                item.append(&label(glyph, "scene"));
                let title = label(c, if found { "strong" } else { "muted" });
                title.set_hexpand(true);
                item.append(&title);
                item.append(&label(
                    if classes::is_abstract(c) { "abstraite" } else { category },
                    "muted",
                ));
                if !found {
                    item.set_opacity(0.6);
                }
                self.list.append(&item);
                c
            })
            .collect();
        let first = previous.filter(|k| types.contains(k)).or(types.first().copied());
        let index = first.and_then(|k| rows.iter().position(|t| *t == k)).unwrap_or(0);
        self.rows.replace(rows);
        self.types.replace(types);
        self.list.select_row(self.list.row_at_index(index as i32).as_ref());
        self.selected();
    }
    pub(super) fn submit(&self) {
        let (Some(world), Some(kind)) = (self.world.upgrade(), self.kind()) else {
            return;
        };
        if let Some(n) = &self.change {
            let result = retype(&world.st.data.borrow(), &world.name, n, kind);
            match result {
                Err(error) => {
                    self.message.set_text(&error);
                    self.create.set_sensitive(false);
                }
                Ok(next) => {
                    let old = text(&world.st.data.borrow()["scene"][&world.name][n], "type").to_owned();
                    world.history.checkpoint();
                    world.st.data.borrow_mut()["scene"][&world.name] = next;
                    world.st.dirty();
                    world.choose(n);
                    world.st.status.set_text(&format!("{n} · {old} → {kind}"));
                    if let Some(window) = self.window.upgrade() {
                        window.close();
                    }
                }
            }
            return;
        }
        let name = self.name.text().trim().to_owned();
        let result = prepare(&world.st.data.borrow(), &world.name, &self.parent, kind, &name);
        match result {
            Err(error) => {
                self.message.set_text(&error);
                self.create.set_sensitive(false);
            }
            Ok(next) => {
                world.history.checkpoint();
                world.st.data.borrow_mut()["scene"][&world.name] = next;
                world.st.dirty();
                world.folded.borrow_mut().remove(&self.parent);
                world.filter.set_text("");
                world.inspector.search.set_text("");
                world.choose(&name);
                world.st.show_panel(dock::INSPECT);
                world
                    .st
                    .status
                    .set_text(&format!("{name} · {kind} ajouté sous {}", self.parent));
                if let Some(window) = self.window.upgrade() {
                    window.close();
                }
            }
        }
    }
}
