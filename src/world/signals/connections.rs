use super::*;

impl World {
    /// Dialogue « Connecter un signal à une méthode » de Godot : choisir le nœud
    /// récepteur ; la fonction suit la convention _on_Émetteur_signal.
    pub(in crate::world) fn connect_dialog(self: &Rc<Self>, emitter: &str, signal: &str, args: &[String]) {
        let Some(parent) = self.canvas.root().and_downcast::<gtk::Window>() else {
            return;
        };
        let window = gtk::Window::builder()
            .title("Connecter un signal")
            .modal(true)
            .transient_for(&parent)
            .default_width(460)
            .default_height(480)
            .build();
        let body = col(10);
        body.set_margin_start(16);
        body.set_margin_end(16);
        body.set_margin_top(16);
        body.set_margin_bottom(16);
        let handler = format!("_on_{emitter}_{signal}");
        let header = format!("func {handler}({}):", args.join(", "));
        body.append(&label(&format!("{emitter} · {signal}({})", args.join(", ")), "strong"));
        body.append(&label("Nœud récepteur", "muted"));
        let list = gtk::ListBox::new();
        let mut files = vec![];
        {
            let p = self.st.data.borrow();
            let nodes = &p["scene"][&self.name];
            for n in order(nodes).unwrap_or_default() {
                let v = &nodes[&n];
                let file = text(v, "script").to_owned();
                let connected = p["script"][&file]
                    .as_str()
                    .is_some_and(|c| c.lines().any(|l| l.trim().starts_with(&format!("func {handler}("))));
                let why = if v["instance"].is_string() {
                    Some("instance".to_owned())
                } else if file.is_empty() {
                    Some("sans script".to_owned())
                } else if connected {
                    Some("déjà connecté".to_owned())
                } else if shared(&p, &file) {
                    Some("script partagé".to_owned())
                } else {
                    None
                };
                let item = row(8);
                let indent = gtk::Box::new(gtk::Orientation::Horizontal, 0);
                indent.set_size_request(ancestors(nodes, &n).len() as i32 * 16, -1);
                item.append(&indent);
                let name = label(&n, if why.is_none() { "strong" } else { "muted" });
                name.set_hexpand(true);
                name.set_xalign(0.);
                item.append(&name);
                item.append(&label(&why.clone().unwrap_or(format!("{file}.gbs")), "muted"));
                let r = gtk::ListBoxRow::new();
                r.set_child(Some(&item));
                r.set_selectable(why.is_none());
                r.set_activatable(why.is_none());
                if why.is_some() {
                    r.set_opacity(0.6);
                }
                list.append(&r);
                files.push((file, why.is_none()));
            }
        }
        body.append(
            &gtk::ScrolledWindow::builder()
                .child(&list)
                .vexpand(true)
                .hscrollbar_policy(gtk::PolicyType::Never)
                .build(),
        );
        let method = label(&format!("Fonction : {header}"), "filename");
        method.set_xalign(0.);
        method.set_wrap(true);
        body.append(&method);
        body.append(&hint(
            "Le nom de la fonction relie le signal à son émetteur : il ne se choisit pas.",
        ));
        let buttons = row(8);
        buttons.append(&grow());
        let cancel = gtk::Button::with_label("Annuler");
        let ok = gtk::Button::with_label("Connecter");
        ok.add_css_class("suggested-action");
        buttons.append(&cancel);
        buttons.append(&ok);
        body.append(&buttons);
        window.set_child(Some(&body));
        // Premier récepteur possible présélectionné, souvent le script de la racine.
        let first = files.iter().position(|f| f.1);
        list.select_row(first.and_then(|i| list.row_at_index(i as i32)).as_ref());
        ok.set_sensitive(first.is_some());
        if first.is_none() {
            body.insert_child_after(
                &hint("Aucun récepteur possible : attachez d’abord un script à un nœud."),
                Some(&method),
            );
        }
        let b = ok.clone();
        list.connect_row_selected(move |_, r| b.set_sensitive(r.is_some()));
        let win = window.downgrade();
        cancel.connect_clicked(move |_| {
            if let Some(w) = win.upgrade() {
                w.close()
            }
        });
        let w = self.clone();
        let win = window.downgrade();
        let l = list.clone();
        let go = Rc::new(move || {
            let Some(r) = l.selected_row() else { return };
            let (file, ok) = files[r.index() as usize].clone();
            if !ok {
                return;
            }
            if let Some(win) = win.upgrade() {
                win.close();
            }
            w.add_handler(&file, &header);
        });
        let g = go.clone();
        ok.connect_clicked(move |_| g());
        list.connect_row_activated(move |_, _| go());
        window.present();
    }
    /// Ajoute la fonction de réception à la fin du script et l’ouvre sur `pass`.
    pub(in crate::world) fn add_handler(self: &Rc<Self>, file: &str, header: &str) {
        let data = self.st.data.borrow();
        let Some(before) = data["script"][file].as_str().map(str::to_owned) else {
            return;
        };
        let after = format!("{}\n\n{header}\n    pass\n", before.trim_end());
        let nodes = data["scene"][&self.name].clone();
        drop(data);
        self.history.transaction(
            nodes,
            vec![refs::Edit {
                name: file.to_owned(),
                before,
                after,
            }],
        );
        self.st.status.set_text(&format!("{file}.gbs · {header} ajoutée"));
        self.refresh_node_dock();
        self.st.open("script", file);
        if let Some(view) = self.st.scripts.borrow().get(file).and_then(|v| v.upgrade()) {
            let b = view.buffer();
            let mut end = b.end_iter();
            end.backward_char();
            let mut start = end;
            start.backward_chars(4);
            b.select_range(&start, &end);
            view.grab_focus();
            view.scroll_to_iter(&mut start, 0.1, true, 0., 0.5);
        }
    }
    pub(super) fn set_groups(self: &Rc<Self>, list: Vec<String>) {
        self.history.checkpoint();
        {
            let mut data = self.st.data.borrow_mut();
            let node = &mut data["scene"][&self.name][&*self.selected.borrow()];
            if let Some(m) = node.as_object_mut() {
                // Sans groupe, la clé disparaît : le fichier de scène reste inchangé.
                if list.is_empty() {
                    m.shift_remove("groups");
                } else {
                    m.insert("groups".into(), Value::from(list));
                }
            }
        }
        self.st.dirty();
        self.refresh_node_dock();
    }
    pub(super) fn groups_ui(self: &Rc<Self>, nodes: &Value, sel: &str, body: &gtk::Box) {
        let mine = crate::groups::of(&nodes[sel]);
        let add = row(4);
        let entry = gtk::Entry::builder()
            .placeholder_text("Nom du groupe")
            .max_length(24)
            .hexpand(true)
            .build();
        let button = gtk::Button::with_label("Ajouter");
        add.append(&entry);
        add.append(&button);
        body.append(&add);
        let message = label("", "error");
        message.set_xalign(0.);
        message.set_wrap(true);
        body.append(&message);
        let w = self.clone();
        let current = mine.clone();
        let submit = Rc::new(move |e: &gtk::Entry| {
            let g = e.text().trim().to_owned();
            let err = if !crate::groups::valid(&g) {
                Some(
                    "Lettres ASCII, chiffres et _, 24 caractères au plus, en commençant par une lettre."
                        .to_owned(),
                )
            } else if current.contains(&g) {
                Some(format!("Le nœud est déjà dans {g}."))
            } else if current.len() >= crate::groups::MAX_PER_NODE {
                Some(format!("{} groupes au plus par nœud.", crate::groups::MAX_PER_NODE))
            } else {
                None
            };
            match err {
                Some(m) => message.set_text(&m),
                None => {
                    let mut list = current.clone();
                    list.push(g);
                    w.set_groups(list);
                }
            }
        });
        let s = submit.clone();
        entry.connect_activate(move |e| s(e));
        let e = entry.clone();
        button.connect_clicked(move |_| submit(&e));
        body.append(&banner("Groupes du nœud"));
        if mine.is_empty() {
            body.append(&label("Aucun groupe", "muted"));
        }
        for g in &mine {
            let line = row(6);
            let name = label(g, "filename");
            name.set_hexpand(true);
            name.set_xalign(0.);
            line.append(&name);
            line.append(&label(&plural(crate::groups::members(nodes, g).len()), "muted"));
            let remove = icon("window-close-symbolic", "Retirer le nœud de ce groupe");
            let w = self.clone();
            let (list, g) = (mine.clone(), g.clone());
            remove.connect_clicked(move |_| w.set_groups(list.iter().filter(|h| **h != g).cloned().collect()));
            line.append(&remove);
            body.append(&line);
        }
        let others: Vec<_> = crate::groups::all(nodes)
            .into_iter()
            .filter(|(g, _)| !mine.contains(g))
            .collect();
        if !others.is_empty() {
            body.append(&banner("Autres groupes de la scène"));
            for (g, count) in others {
                let b = gtk::Button::builder().has_frame(false).build();
                let line = row(6);
                let name = label(&format!("+ {g}"), "filename");
                name.set_hexpand(true);
                name.set_xalign(0.);
                line.append(&name);
                line.append(&label(&plural(count), "muted"));
                b.set_child(Some(&line));
                b.set_tooltip_text(Some(&format!("Ajouter {sel} au groupe {g}")));
                b.set_sensitive(mine.len() < crate::groups::MAX_PER_NODE);
                let w = self.clone();
                let list = mine.clone();
                b.connect_clicked(move |_| {
                    let mut l = list.clone();
                    l.push(g.clone());
                    w.set_groups(l);
                });
                body.append(&b);
            }
        }
        body.append(&hint(
            "Dans un script : if $Garde.is_in_group(\"ennemis\"): … ou, seul sur sa ligne, get_tree().call_group(\"ennemis\", \"hide\"). Les groupes sont résolus à la compilation.",
        ));
    }
}
