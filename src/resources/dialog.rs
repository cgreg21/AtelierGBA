use super::*;
/// Fenêtre de renommage (`delete` faux) ou de suppression d’une ressource.
pub fn dialog(st: &Rc<Studio>, from: &impl IsA<gtk::Widget>, k: &'static str, name: &str, delete: bool) {
    let file = format!("{name}.{}", extension(k));
    let window = gtk::Window::builder()
        .title(if delete {
            format!("Supprimer {file}")
        } else {
            format!("Renommer {file}")
        })
        .modal(true)
        .default_width(520)
        .build();
    if let Some(root) = from.root().and_downcast::<gtk::Window>() {
        window.set_transient_for(Some(&root));
    }
    let body = col(8);
    body.set_margin_top(14);
    body.set_margin_bottom(14);
    body.set_margin_start(14);
    body.set_margin_end(14);
    let used = usages::of(&st.data.borrow(), k, name).len();
    let input = row(6);
    let entry = gtk::Entry::builder().text(name).hexpand(true).build();
    let choices = usages::replacements(&st.data.borrow(), k, name);
    let strings: Vec<&str> = choices.iter().map(String::as_str).collect();
    let pick = gtk::DropDown::from_strings(&strings);
    pick.set_hexpand(true);
    if delete {
        if used == 0 {
            body.append(&label(
                "Aucun usage : la ressource peut partir sans rien casser.",
                "muted",
            ));
        } else if choices.is_empty() {
            body.append(&label(
                &format!(
                    "{name} sert {used} fois et aucune autre ressource de ce type{} ne peut la remplacer.",
                    if k == "sprite" { " et de cette taille" } else { "" }
                ),
                "error",
            ));
        } else {
            body.append(&label(
                &format!("{name} sert {used} fois. Remplacer chaque usage par :"),
                "body",
            ));
            input.append(&pick);
            body.append(&input);
        }
    } else {
        body.append(&label(
            "Nouveau nom · minuscules, chiffres et _, 24 caractères au plus",
            "muted",
        ));
        input.append(&entry);
        body.append(&input);
    }
    let error = label("", "error");
    error.set_wrap(true);
    error.set_xalign(0.);
    body.append(&error);
    let preview = label("", "body");
    preview.set_wrap(true);
    preview.set_xalign(0.);
    preview.set_yalign(0.);
    preview.set_selectable(true);
    body.append(
        &gtk::ScrolledWindow::builder()
            .child(&preview)
            .min_content_height(140)
            .max_content_height(300)
            .propagate_natural_height(true)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .build(),
    );
    let buttons = row(6);
    buttons.set_halign(gtk::Align::End);
    let cancel = gtk::Button::with_label("Annuler");
    let confirm = gtk::Button::with_label(if delete { "Supprimer" } else { "Renommer" });
    confirm.add_css_class(if delete {
        "destructive-action"
    } else {
        "suggested-action"
    });
    buttons.append(&cancel);
    buttons.append(&confirm);
    body.append(&buttons);
    window.set_child(Some(&body));

    let plan: Rc<RefCell<Option<usages::Plan>>> = Rc::default();
    let compute = {
        let st = st.clone();
        let name = name.to_owned();
        let (entry, pick, error, preview, confirm, plan) = (
            entry.clone(),
            pick.clone(),
            error.clone(),
            preview.clone(),
            confirm.clone(),
            plan.clone(),
        );
        move || {
            let p = st.data.borrow();
            let result = if delete {
                let by = (used > 0)
                    .then(|| pick.selected_item().and_downcast::<gtk::StringObject>())
                    .flatten()
                    .map(|o| o.string().to_string());
                usages::remove(&p, k, &name, by.as_deref())
            } else {
                usages::rename(&p, k, &name, entry.text().trim())
            };
            match &result {
                Ok(next) => {
                    error.set_text("");
                    preview.set_text(&if next.lines.is_empty() {
                        "Aucune référence à modifier.".to_owned()
                    } else {
                        let reopen = if next.touched.is_empty() {
                            String::new()
                        } else {
                            format!(
                                "\n\nOnglets rouverts, historique local remis à zéro (Ctrl+Alt+Z annule l’ensemble) : {}",
                                next.touched.iter().cloned().collect::<Vec<_>>().join(", ")
                            )
                        };
                        format!("{} référence(s) :\n• {}{reopen}", next.lines.len(), next.lines.join("\n• "))
                    });
                }
                Err(e) => {
                    error.set_text(if !delete && entry.text().trim() == name {
                        ""
                    } else {
                        e.as_str()
                    });
                    preview.set_text("");
                }
            }
            confirm.set_sensitive(result.is_ok());
            *plan.borrow_mut() = result.ok();
        }
    };
    let compute = Rc::new(compute);
    compute();
    let c = compute.clone();
    entry.connect_changed(move |_| c());
    let c = compute.clone();
    pick.connect_selected_notify(move |_| c());
    let w = window.clone();
    cancel.connect_clicked(move |_| w.close());
    let go = {
        let st = st.clone();
        let name = name.to_owned();
        let (entry, window) = (entry.clone(), window.clone());
        move || {
            let Some(next) = plan.borrow_mut().take() else { return };
            window.close();
            let new = entry.text().trim().to_owned();
            apply(&st, k, &name, (!delete).then_some(new.as_str()), next);
        }
    };
    let go = Rc::new(go);
    let g = go.clone();
    confirm.connect_clicked(move |_| g());
    entry.connect_activate(move |_| go());
    let keys = gtk::EventControllerKey::new();
    let w = window.clone();
    keys.connect_key_pressed(move |_, key, _, _| {
        if key == gdk::Key::Escape {
            w.close();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    window.add_controller(keys);
    window.present();
    if !delete {
        entry.grab_focus();
        entry.select_region(0, -1);
    }
}
