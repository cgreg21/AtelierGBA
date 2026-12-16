use super::*;
impl World {
    fn exported_value(&self, k: &str, value: Option<Value>) {
        let mut fields = self.st.data.borrow()["scene"][&self.name][&*self.selected.borrow()]["exports"]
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
        let resolved;
        let source = if let Some(scene) = v["instance"].as_str() {
            resolved = match instances::inherited_nodes(p, scene) {
                Ok(nodes) => nodes,
                Err(_) => return,
            };
            let Ok(names) = order(&resolved) else { return };
            &resolved[&names[0]]
        } else {
            v
        };
        let script = text(source, "script");
        let Some(src) = p["script"][script].as_str() else {
            return;
        };
        let fields = col(4);
        for (field, default) in script::exports(src) {
            let line = row(5);
            line.add_css_class("property-row");
            let base = source["exports"]
                .get(field)
                .filter(|_| v["instance"].is_string())
                .unwrap_or(&default);
            let current = v["exports"].get(field).unwrap_or(base);
            let title = label(field, "script");
            title.set_hexpand(true);
            line.append(&title);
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
            fields.append(&line);
        }
        self.inspector.section("Variables du script", &fields);
    }
}
