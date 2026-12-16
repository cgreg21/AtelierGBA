//! Dock Nœud de Godot, à côté de l’inspecteur : les signaux du nœud sélectionné
//! et leurs connexions, puis ses groupes.
use super::*;

/// Signaux intégrés d’un type, avec la classe qui les déclare.
pub(super) fn builtin(v: &Value) -> Vec<(&'static str, &'static str)> {
    let kind = text(v, "type");
    let mut out = vec![];
    match kind {
        "Timer" => out.push(("timeout", "Timer")),
        "Area2D" => out.push(("body_entered", "Area2D")),
        "Pickup2D" => out.push(("collected", "Pickup2D")),
        "DialogBox" => out.push(("finished", "DialogBox")),
        "ChoiceMenu" => out.push(("finished", "ChoiceMenu")),
        _ => {}
    }
    if crate::gameplay::player(v) {
        out.push(("picked", "CharacterBody2D"));
        out.push(("hurt", "CharacterBody2D"));
    }
    out
}

/// Scripts qui reçoivent `signal` de `n`, avec la ligne de la fonction.
fn receivers(p: &Value, nodes: &Value, n: &str, signal: &str) -> Vec<(String, String, usize)> {
    let prefix = format!("func _on_{n}_{signal}(");
    let mut out = vec![];
    for target in order(nodes).unwrap_or_default() {
        let file = text(&nodes[&target], "script");
        let Some(code) = p["script"][file].as_str() else {
            continue;
        };
        if let Some(line) = code.lines().position(|l| l.trim().starts_with(&prefix)) {
            out.push((target, file.to_owned(), line));
        }
    }
    out
}

/// Un script partagé par plusieurs nœuds ne reçoit pas de fonction automatique :
/// elle s’appliquerait à tous.
fn shared(p: &Value, file: &str) -> bool {
    p["scene"]
        .as_object()
        .unwrap()
        .values()
        .flat_map(|s| s.as_object().unwrap().values())
        .filter(|v| v["script"] == file)
        .count()
        > 1
}

fn hint(text: &str) -> gtk::Label {
    let l = label(text, "hint");
    l.set_wrap(true);
    l.set_xalign(0.);
    l
}

fn banner(title: &str) -> gtk::Box {
    let b = row(6);
    b.add_css_class("inspector-class");
    b.append(&label(title, "strong"));
    b
}

fn plural(count: usize) -> String {
    format!("{count} nœud{}", if count > 1 { "s" } else { "" })
}

impl World {
    /// Onglets « Inspecteur | Nœud » en haut du panneau, comme les docks de Godot.
    pub(super) fn node_tabs(self: &Rc<Self>) -> gtk::Box {
        let outer = col(6);
        outer.set_margin_start(8);
        outer.set_margin_end(8);
        outer.set_margin_bottom(8);
        let tabs = row(0);
        tabs.add_css_class("linked");
        let inspect = gtk::ToggleButton::with_label("Inspecteur");
        let node = gtk::ToggleButton::with_label("Nœud");
        node.set_group(Some(&inspect));
        node.set_tooltip_text(Some("Signaux et groupes du nœud sélectionné"));
        inspect.set_active(true);
        inspect.set_hexpand(true);
        node.set_hexpand(true);
        tabs.append(&inspect);
        tabs.append(&node);
        outer.append(&tabs);
        let stack = gtk::Stack::new();
        stack.set_vexpand(true);
        stack.add_named(&self.inspector.root, Some("inspecteur"));
        stack.add_named(
            &gtk::ScrolledWindow::builder()
                .hscrollbar_policy(gtk::PolicyType::Never)
                .vexpand(true)
                .child(&self.node_dock)
                .build(),
            Some("noeud"),
        );
        outer.append(&stack);
        let s = stack.clone();
        inspect.connect_toggled(move |b| {
            if b.is_active() {
                s.set_visible_child_name("inspecteur")
            }
        });
        let s = stack.clone();
        let w = self.clone();
        node.connect_toggled(move |b| {
            if b.is_active() {
                s.set_visible_child_name("noeud");
                w.refresh_node_dock();
            }
        });
        self.node_tab.replace(Some(node));
        outer
    }

    /// Bouton « Signaux » de l’inspecteur : ouvre le dock Nœud.
    pub(super) fn show_node_dock(&self) {
        self.groups_page.set(false);
        if let Some(b) = self.node_tab.borrow().as_ref() {
            b.set_active(true);
        }
        self.st.show_panel(dock::INSPECT);
    }

    pub(super) fn refresh_node_dock(self: &Rc<Self>) {
        clear(&self.node_dock);
        let p = self.st.data.borrow();
        let nodes = &p["scene"][&self.name];
        let sel = self.selected.borrow().clone();
        let v = &nodes[&sel];
        if v.is_null() {
            return;
        }
        let heading = row(6);
        let title = label(&sel, "strong");
        title.set_hexpand(true);
        title.set_xalign(0.);
        heading.append(&title);
        heading.append(&label(text(v, "type"), "scene"));
        self.node_dock.append(&heading);
        let pages = row(0);
        pages.add_css_class("linked");
        let signals = gtk::ToggleButton::with_label("Signaux");
        let groups = gtk::ToggleButton::with_label("Groupes");
        groups.set_group(Some(&signals));
        signals.set_hexpand(true);
        groups.set_hexpand(true);
        pages.append(&signals);
        pages.append(&groups);
        self.node_dock.append(&pages);
        let body = col(6);
        self.node_dock.append(&body);
        if self.groups_page.get() {
            groups.set_active(true);
            self.groups_ui(nodes, &sel, &body);
        } else {
            signals.set_active(true);
            self.signals_ui(&p, nodes, &sel, &body);
        }
        drop(p);
        let w = self.clone();
        groups.connect_toggled(move |b| {
            if w.groups_page.replace(b.is_active()) != b.is_active() {
                let w = w.clone();
                glib::timeout_add_local_once(std::time::Duration::from_millis(1), move || w.refresh_node_dock());
            }
        });
    }

    fn signals_ui(self: &Rc<Self>, p: &Value, nodes: &Value, sel: &str, body: &gtk::Box) {
        let v = &nodes[sel];
        // L’émetteur d’une instance est la racine de sa scène.
        let source = match v["instance"].as_str() {
            Some(scene) => instances::inherited_nodes(p, scene)
                .ok()
                .and_then(|nodes| order(&nodes).ok().map(|names| nodes[&names[0]].clone()))
                .unwrap_or(Value::Null),
            None => v.clone(),
        };
        let script = text(&source, "script").to_owned();
        let mut sections: Vec<(String, Vec<(String, Vec<String>)>)> = vec![];
        let declared: Vec<_> = crate::script::signatures(p["script"][&script].as_str().unwrap_or(""))
            .map(|(s, a)| (s.to_owned(), a.into_iter().map(str::to_owned).collect::<Vec<_>>()))
            .collect();
        if !declared.is_empty() {
            sections.push((format!("{script}.gbs"), declared));
        }
        for (signal, class) in builtin(&source) {
            match sections.iter_mut().find(|s| s.0 == class) {
                Some(e) => e.1.push((signal.to_owned(), vec![])),
                None => sections.push((class.to_owned(), vec![(signal.to_owned(), vec![])])),
            }
        }
        if sections.is_empty() {
            body.append(&hint(
                "Ce nœud n’émet aucun signal. Déclarez-en un dans son script, par exemple : signal trouve(valeur)",
            ));
            return;
        }
        for (class, list) in sections {
            body.append(&banner(&class));
            for (signal, args) in list {
                let line = row(6);
                let name = label(&format!("⚡ {signal}({})", args.join(", ")), "filename");
                name.set_hexpand(true);
                name.set_xalign(0.);
                line.append(&name);
                let connect = gtk::Button::with_label("Connecter…");
                connect.set_tooltip_text(Some("Créer la fonction de réception dans le script d’un nœud"));
                let w = self.clone();
                let (n, s, a) = (sel.to_owned(), signal.clone(), args.clone());
                connect.connect_clicked(move |_| w.connect_dialog(&n, &s, &a));
                line.append(&connect);
                body.append(&line);
                for (target, file, at) in receivers(p, nodes, sel, &signal) {
                    let open = gtk::Button::builder().has_frame(false).build();
                    let caption = label(&format!("→ {target} · _on_{sel}_{signal}()"), "muted");
                    caption.set_xalign(0.);
                    caption.set_margin_start(18);
                    open.set_child(Some(&caption));
                    open.set_tooltip_text(Some(&format!("Ouvrir {file}.gbs à la ligne {}", at + 1)));
                    let st = self.st.clone();
                    open.connect_clicked(move |_| {
                        st.open("script", &file);
                        if let Some(view) = st.scripts.borrow().get(&file).and_then(|v| v.upgrade()) {
                            if let Some(mut it) = view.buffer().iter_at_line(at as i32) {
                                view.buffer().place_cursor(&it);
                                view.scroll_to_iter(&mut it, 0.1, true, 0., 0.3);
                                view.grab_focus();
                            }
                        }
                    });
                    body.append(&open);
                }
            }
        }
        body.append(&hint(
            "Une connexion est une fonction _on_Émetteur_signal() dans le script du récepteur. La supprimer du script la déconnecte.",
        ));
    }
}

mod connections;
