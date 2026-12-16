use super::*;

impl World {
    pub(super) fn inner_resources(self: &Rc<Self>, p: &Value, base: &Value, local: &Value, inst: &str, src: &str) {
        let effective = instances::override_values(p, base, local).unwrap_or_else(|_| base.clone());
        let resources = col(4);
        for (key, title, group) in std::iter::once(("script", "Script", "script"))
            .chain(scene::asset(text(base, "type")).map(|group| ("asset", "Ressource", group)))
        {
            let line = row(6);
            line.append(&mark(title, !local[key].is_null()));
            let names = std::iter::once(String::new())
                .chain(p[group].as_object().into_iter().flat_map(|m| m.keys().cloned()));
            let pick = combo(names, text(&effective, key));
            let (w, i, s, inherited) = (self.clone(), inst.to_owned(), src.to_owned(), base[key].clone());
            pick.connect_changed(move |pick| {
                if let Some(id) = pick.active_id() {
                    let value = Value::from(id.as_str());
                    w.set_inner(&i, &s, key, (value != inherited).then_some(value));
                }
            });
            line.append(&pick);
            line.append(&self.inner_reset(inst, src, key, !local[key].is_null()));
            resources.append(&line);
        }
        self.inspector.section("Ressources héritées", &resources);
        let text_fields = col(4);
        let mut fields = instances::inner_texts(&effective);
        fields.push(("groups", "Groupes (séparés par des espaces)"));
        for (key, title) in fields {
            let line = col(3);
            line.append(&mark(title, !local[key].is_null()));
            let controls = row(6);
            let value = if key == "groups" {
                crate::groups::of(&effective).join(" ")
            } else {
                text(&effective, key).to_owned()
            };
            let entry = gtk::Entry::builder()
                .text(value)
                .hexpand(true)
                .width_chars(8)
                .max_length(512)
                .build();
            entry.set_tooltip_text(Some("Entrée ou quitter le champ pour appliquer"));
            let (w, i, s, inherited) = (self.clone(), inst.to_owned(), src.to_owned(), base[key].clone());
            let input = entry.downgrade();
            let commit = Rc::new(move || {
                let Some(entry) = input.upgrade() else { return };
                let value = if key == "groups" {
                    Value::Array(
                        entry
                            .text()
                            .split_whitespace()
                            .map(|g| Value::from(g.to_owned()))
                            .collect(),
                    )
                } else {
                    Value::from(entry.text().as_str())
                };
                w.set_inner(&i, &s, key, (value != inherited).then_some(value));
            });
            let save = commit.clone();
            entry.connect_activate(move |_| save());
            let focus = gtk::EventControllerFocus::new();
            focus.connect_leave(move |_| commit());
            entry.add_controller(focus);
            controls.append(&entry);
            controls.append(&self.inner_reset(inst, src, key, !local[key].is_null()));
            line.append(&controls);
            text_fields.append(&line);
        }
        self.inspector.section("Propriétés héritées", &text_fields);
        let fields = col(4);
        let script = p["script"][text(&effective, "script")].as_str().unwrap_or("");
        for (field, default) in script::exports(script) {
            let line = row(6);
            let inherited = base["exports"].get(field).unwrap_or(&default).clone();
            let value = local["exports"].get(field).unwrap_or(&inherited);
            let overridden = !local["exports"][field].is_null();
            line.append(&mark(field, overridden));
            let (w, i, s, f, inherited) = (
                self.clone(),
                inst.to_owned(),
                src.to_owned(),
                field.to_owned(),
                inherited.clone(),
            );
            if default.is_boolean() {
                let check = gtk::CheckButton::new();
                check.set_active(value.as_bool().unwrap_or(false));
                check.connect_toggled(move |check| {
                    let v = Value::from(check.is_active());
                    w.inner_export(&i, &s, &f, (v != inherited).then_some(v));
                });
                line.append(&check);
            } else {
                let spin = gtk::SpinButton::with_range(-32000., 32000., 1.);
                spin.set_width_chars(4);
                spin.set_value(value.as_i64().unwrap_or(0) as f64);
                spin.connect_value_changed(move |spin| {
                    let v = Value::from(spin.value_as_int());
                    w.inner_export(&i, &s, &f, (v != inherited).then_some(v));
                });
                line.append(&spin);
            }
            let reset = icon("edit-undo-symbolic", "Rétablir la variable héritée");
            reset.set_sensitive(overridden);
            let (w, i, s, f) = (self.clone(), inst.to_owned(), src.to_owned(), field.to_owned());
            reset.connect_clicked(move |_| w.inner_export(&i, &s, &f, None));
            line.append(&reset);
            fields.append(&line);
        }
        self.inspector.section("Variables du script héritées", &fields);
    }
    /// « Enfants modifiables » du menu de l’arbre et de l’inspecteur.
    pub(in crate::world) fn toggle_editable(self: &Rc<Self>, inst: &str) {
        let on = self.st.data.borrow()["scene"][&self.name][inst]["editable"] == true;
        self.history.checkpoint();
        {
            let mut data = self.st.data.borrow_mut();
            let node = data["scene"][&self.name][inst].as_object_mut().unwrap();
            if on {
                // Les surcharges restent enregistrées : rallumer l’option les retrouve.
                node.shift_remove("editable");
            } else {
                node.insert("editable".into(), true.into());
            }
        }
        self.inner.replace(None);
        self.st.dirty();
        // Les noms des enfants changent : l’expansion en cache est recalculée.
        self.revision.set(u64::MAX);
        self.refresh();
        self.st.status.set_text(&if on {
            format!("{inst} · enfants masqués")
        } else {
            format!("{inst} · enfants modifiables : sélectionnez-les dans l’arbre")
        });
    }
    /// « Rendre local » : l’instance devient une copie modifiable de ses nœuds.
    pub(in crate::world) fn make_local(self: &Rc<Self>, inst: &str) {
        let result = instances::make_local(&self.st.data.borrow(), &self.name, inst);
        match result {
            Err(e) => self.st.status.set_text(&e),
            Ok(next) => {
                self.history.checkpoint();
                self.st.data.borrow_mut()["scene"][&self.name] = next;
                self.st.dirty();
                self.revision.set(u64::MAX);
                self.inner.replace(None);
                self.choose(inst);
                self.st.status.set_text(&format!(
                    "{inst} · instance rendue locale · Ctrl+Z pour revenir à l’instance"
                ));
            }
        }
    }
}
