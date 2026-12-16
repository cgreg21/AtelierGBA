use super::*;
/// Actions de jeu du projet : un nom et ses touches GBA, testés en GBS par
/// `Input.is_action_pressed("nom")`.
pub(super) fn actions_dialog(st: &Rc<Studio>, from: &gtk::Button) {
    let dialog = gtk::Window::builder()
        .title("Actions de jeu")
        .modal(true)
        .default_width(640)
        .default_height(360)
        .build();
    if let Some(win) = from.root().and_then(|r| r.downcast::<gtk::Window>().ok()) {
        dialog.set_transient_for(Some(&win));
    }
    let form = col(10);
    form.set_margin_top(16);
    form.set_margin_bottom(16);
    form.set_margin_start(16);
    form.set_margin_end(16);
    form.append(&label(
        "Une action regroupe une à quatre touches. Input.is_action_pressed(\"sauter\") teste l’une d’elles. Les noms de touches restent utilisables.",
        "muted",
    ));
    let list = col(6);
    type Row = (gtk::Box, gtk::Entry, Vec<(&'static str, gtk::ToggleButton)>);
    let rows: Rc<RefCell<Vec<Row>>> = Rc::default();
    let add = {
        let (list, rows) = (list.clone(), rows.clone());
        move |name: &str, keys: &[&str]| {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
            let entry = gtk::Entry::builder()
                .text(name)
                .max_length(24)
                .width_chars(10)
                .placeholder_text("nom")
                .build();
            row.append(&entry);
            let toggles: Vec<_> = crate::project::KEYS
                .iter()
                .map(|k| {
                    let t = gtk::ToggleButton::with_label(k);
                    t.set_active(keys.contains(k));
                    row.append(&t);
                    (*k, t)
                })
                .collect();
            let remove = gtk::Button::from_icon_name("user-trash-symbolic");
            remove.set_tooltip_text(Some("Retirer l’action"));
            let (list_w, rows_w, row_w) = (list.downgrade(), rows.clone(), row.downgrade());
            remove.connect_clicked(move |_| {
                if let (Some(list), Some(row)) = (list_w.upgrade(), row_w.upgrade()) {
                    list.remove(&row);
                    rows_w.borrow_mut().retain(|(r, _, _)| r != &row);
                }
            });
            row.append(&remove);
            list.append(&row);
            rows.borrow_mut().push((row, entry, toggles));
        }
    };
    let current = st.data.borrow()["actions"].clone();
    for (name, keys) in current.as_object().into_iter().flatten() {
        let keys: Vec<&str> = keys
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|k| k.as_str())
            .collect();
        add(name, &keys);
    }
    form.append(&gtk::ScrolledWindow::builder().child(&list).vexpand(true).build());
    let more = gtk::Button::with_label("Ajouter une action");
    let add = Rc::new(add);
    let a = add.clone();
    more.connect_clicked(move |_| a("", &[]));
    form.append(&more);
    let error = label("", "muted");
    error.set_wrap(true);
    form.append(&error);
    let apply = gtk::Button::with_label("Appliquer au projet");
    form.append(&apply);
    let (s, d) = (st.clone(), dialog.downgrade());
    apply.connect_clicked(move |_| {
        let mut map = serde_json::Map::new();
        for (_, entry, toggles) in rows.borrow().iter() {
            let name = entry.text().trim().to_owned();
            let keys: Vec<Value> = toggles
                .iter()
                .filter(|(_, t)| t.is_active())
                .map(|(k, _)| Value::from(*k))
                .collect();
            if map.insert(name.clone(), keys.into()).is_some() {
                error.set_text(&format!("Action en double : {name}"));
                return;
            }
        }
        let data = serde_json::json!({ "actions": map });
        if let Err(e) = crate::project::actions(&data) {
            error.set_text(&e);
            return;
        }
        {
            let mut p = s.data.borrow_mut();
            if map.is_empty() {
                if let Some(o) = p.as_object_mut() {
                    o.remove("actions");
                }
            } else {
                p["actions"] = data["actions"].clone();
            }
        }
        s.dirty();
        if let Some(d) = d.upgrade() {
            d.close();
        }
    });
    dialog.set_child(Some(&form));
    dialog.present();
}
