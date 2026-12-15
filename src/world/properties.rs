use super::*;
impl World {
    fn exported_value(&self, k: &str, value: Option<Value>) {
        let mut fields = self.st.data.borrow()["scene"][&self.name][&*self.selected.borrow()]
            ["exports"]
            .as_object()
            .cloned()
            .unwrap_or_default();
        if let Some(v) = value {
            fields.insert(k.to_owned(), v);
        } else {
            fields.shift_remove(k);
        }
        self.set("exports", Value::Object(fields));
    }
    pub(super) fn script_properties(self: &Rc<Self>, p: &Value, v: &Value) {
        let source = if let Some(scene) = v["instance"].as_str() {
            let Ok(names) = order(&p["scene"][scene]) else {
                return;
            };
            &p["scene"][scene][&names[0]]
        } else {
            v
        };
        let script = text(source, "script");
        let Some(src) = p["script"][script].as_str() else {
            return;
        };
        let line = row(5);
        for (field, default) in script::exports(src) {
            let base = source["exports"]
                .get(field)
                .filter(|_| v["instance"].is_string())
                .unwrap_or(&default);
            let current = v["exports"].get(field).unwrap_or(base);
            line.append(&label(field, "script"));
            let reset = icon("edit-undo-symbolic", &format!("Valeur héritée · {base}"));
            reset.set_sensitive(v["exports"].get(field).is_some());
            let name = field.to_string();
            let a = self.clone();
            let b = reset.clone();
            if default.is_boolean() {
                let check = gtk::CheckButton::new();
                check.set_active(current.as_bool().unwrap_or(false));
                check.connect_toggled(move |c| {
                    a.exported_value(&name, Some(c.is_active().into()));
                    b.set_sensitive(true)
                });
                line.append(&check);
            } else {
                let spin = gtk::SpinButton::with_range(-32000., 32000., 1.);
                spin.set_width_chars(4);
                spin.set_value(current.as_f64().unwrap_or(0.));
                spin.connect_value_changed(move |c| {
                    a.exported_value(&name, Some(c.value_as_int().into()));
                    b.set_sensitive(true)
                });
                line.append(&spin);
            }
            let name = field.to_string();
            let a = self.clone();
            reset.connect_clicked(move |_| {
                a.exported_value(&name, None);
                a.refresh()
            });
            line.append(&reset);
        }
        if line.first_child().is_some() {
            self.props.append(&line);
        }
    }
    pub(super) fn signal_menu(
        self: &Rc<Self>,
        p: &Value,
        nodes: &Value,
        sel: &str,
        head: &gtk::Box,
    ) {
        let v = &nodes[sel];
        let source = if let Some(scene) = v["instance"].as_str() {
            let Ok(names) = order(&p["scene"][scene]) else {
                return;
            };
            &p["scene"][scene][&names[0]]
        } else {
            v
        };
        let src = p["script"][text(source, "script")].as_str().unwrap_or("");
        let signals = script::signatures(src).collect::<Vec<_>>();
        if signals.is_empty() {
            return;
        }
        let button = gtk::MenuButton::builder().label("Signaux").build();
        let popup = gtk::Popover::new();
        let items = col(6);
        for (signal, args) in signals {
            let prefix = format!("func _on_{sel}_{signal}(");
            let handler = format!("{prefix}{}):", args.join(", "));
            let title = label(&handler, "strong");
            title.set_selectable(true);
            items.append(&title);
            let mut candidates = vec![];
            for target in order(nodes).unwrap() {
                let file = text(&nodes[&target], "script");
                let Some(code) = p["script"][file].as_str() else {
                    continue;
                };
                let connected = code.lines().any(|l| l.trim().starts_with(&prefix));
                let shared = p["scene"]
                    .as_object()
                    .unwrap()
                    .values()
                    .flat_map(|s| s.as_object().unwrap().values())
                    .filter(|v| v["script"] == file)
                    .count()
                    > 1;
                if !connected && !shared {
                    candidates.push((file.to_owned(), target));
                    continue;
                }
                if connected {
                    let open = gtk::Button::with_label(&format!("↗ {target} · {file}.gbs"));
                    let st = self.st.clone();
                    let file = file.to_string();
                    let pop = popup.downgrade();
                    open.connect_clicked(move |_| {
                        if let Some(p) = pop.upgrade() {
                            p.popdown()
                        }
                        st.open("script", &file)
                    });
                    items.append(&open);
                }
            }
            if !candidates.is_empty() {
                let actions = row(4);
                let targets = gtk::ComboBoxText::new();
                for (file, n) in &candidates {
                    targets.append(Some(file), &format!("{n} · {file}"));
                }
                targets.set_active(Some(0));
                actions.append(&targets);
                let connect = gtk::Button::with_label("Créer la méthode");
                let w = self.clone();
                let pop = popup.downgrade();
                connect.connect_clicked(move |_| {
                    let Some(id) = targets.active_id() else {
                        return;
                    };
                    let file = id.to_string();
                    let data = w.st.data.borrow();
                    let before = data["script"][&file].as_str().unwrap().to_string();
                    let after = format!("{}\n\n{handler}\n    pass\n", before.trim_end());
                    let nodes = data["scene"][&w.name].clone();
                    drop(data);
                    w.history.transaction(
                        nodes,
                        vec![refs::Edit {
                            name: file.clone(),
                            before,
                            after,
                        }],
                    );
                    if let Some(p) = pop.upgrade() {
                        p.popdown()
                    }
                    w.st.open("script", &file);
                    if let Some(view) = w.st.scripts.borrow().get(&file).and_then(|v| v.upgrade()) {
                        let b = view.buffer();
                        let mut end = b.end_iter();
                        end.backward_char();
                        let mut start = end;
                        start.backward_chars(4);
                        b.select_range(&start, &end);
                        view.grab_focus();
                        view.scroll_to_iter(&mut start, 0.1, true, 0., 0.5);
                    };
                });
                actions.append(&connect);
                items.append(&actions);
            } else {
                items.append(&label("Aucun autre script non partagé disponible", "muted"));
            }
        }
        popup.set_child(Some(
            &gtk::ScrolledWindow::builder()
                .child(&items)
                .propagate_natural_width(true)
                .propagate_natural_height(true)
                .max_content_height(260)
                .build(),
        ));
        button.set_popover(Some(&popup));
        head.append(&button);
    }
}
