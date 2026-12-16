use super::*;

impl World {
    pub(super) fn links(self: &Rc<Self>, bar: &gtk::Box, tools: &gtk::Box) {
        let graph = gtk::MenuButton::builder()
            .icon_name("view-list-tree-symbolic")
            .tooltip_text("Graphe des scènes et points d’arrivée")
            .build();
        tools.prepend(&graph);
        let popup = gtk::Popover::new();
        graph.set_popover(Some(&popup));
        let state = self.st.clone();
        popup.connect_show(move |pop| {
            let p = state.data.borrow();
            let list = col(4);
            for (scene, nodes) in p["scene"].as_object().unwrap() {
                let row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
                let link = |name: &str, caption: &str| {
                    let b = gtk::Button::with_label(caption);
                    let dest = name.to_string();
                    let st = state.clone();
                    let menu = pop.downgrade();
                    b.set_sensitive(p["scene"][name].is_object());
                    b.connect_clicked(move |_| {
                        if let Some(menu) = menu.upgrade() {
                            menu.popdown();
                        }
                        st.open("scene", &dest)
                    });
                    b
                };
                row.append(&link(scene, scene));
                let mut local = serde_json::json!({"scene":{"source":nodes},"script":{}});
                for node in nodes.as_object().unwrap().values() {
                    let script = text(node, "script");
                    if !script.is_empty() {
                        local["script"][script] = p["script"][script].clone();
                    }
                }
                let targets = col(2);
                for (dest, marker, _) in crate::script::scene_changes(&local) {
                    let bad = p["scene"][&dest].is_null()
                        || marker.as_ref().is_some_and(|m| p["scene"][&dest][m].is_null());
                    let caption = format!(
                        "{} {dest}{}",
                        if bad { "⚠" } else { "→" },
                        marker.map_or(String::new(), |m| format!(" / {m}"))
                    );
                    targets.append(&link(&dest, &caption));
                }
                row.append(&targets);
                list.append(&row);
            }
            pop.set_child(Some(
                &gtk::ScrolledWindow::builder()
                    .child(&list)
                    .max_content_height(380)
                    .propagate_natural_height(true)
                    .propagate_natural_width(true)
                    .build(),
            ));
        });
        let menu = gtk::MenuButton::builder()
            .icon_name("insert-link-symbolic")
            .tooltip_text("Instancier une scène ou extraire une branche")
            .build();
        bar.append(&menu);
        self.link_menu.replace(Some(menu.clone()));
        let pop = gtk::Popover::new();
        menu.set_popover(Some(&pop));
        let form = col(7);
        pop.set_child(Some(&form));
        let w = self.clone();
        let popup = pop.downgrade();
        pop.connect_show(move |_| {
            clear(&form);
            let p = w.st.data.borrow();
            let sel = w.selected.borrow().clone();
            let v = &p["scene"][&w.name][&sel];
            let message = label("", "muted");
            message.set_wrap(true);
            message.set_max_width_chars(38);
            form.append(&label(&format!("Ajouter sous {sel}"), "strong"));
            let sources = p["scene"]
                .as_object()
                .unwrap()
                .keys()
                .filter(|n| **n != w.name)
                .cloned()
                .collect::<Vec<_>>();
            if !sources.is_empty() {
                let choose = combo(sources.clone(), &sources[0]);
                form.append(&choose);
                let name = gtk::Entry::builder()
                    .placeholder_text("Nom de l’instance")
                    .max_length(24)
                    .build();
                form.append(&name);
                let add = gtk::Button::with_label("Instancier la scène");
                let a = w.clone();
                let err = message.clone();
                let pop = popup.clone();
                let parent = sel.clone();
                add.connect_clicked(move |_| {
                    let Some(src) = choose.active_id() else {
                        return;
                    };
                    let id = name.text().trim().to_owned();
                    let result = instances::insert(&a.st.data.borrow(), &a.name, &parent, &src, &id);
                    match result {
                        Err(e) => err.set_text(&e),
                        Ok(next) => {
                            a.history.checkpoint();
                            a.st.data.borrow_mut()["scene"][&a.name] = next;
                            a.folded.borrow_mut().remove(&parent);
                            a.st.dirty();
                            if let Some(p) = pop.upgrade() {
                                p.popdown();
                            }
                            a.filter.set_text("");
                            a.choose(&id);
                            a.st.status.set_text(&format!("Instance {id} · {src}.scene"));
                        }
                    }
                });
                form.append(&add);
            } else {
                form.append(&label("Aucune autre scène disponible", "muted"));
            }
            if !text(v, "parent").is_empty() && !v["instance"].is_string() {
                form.append(&gtk::Separator::new(Horizontal));
                form.append(&label(&format!("Extraire la branche {sel}"), "strong"));
                let field = gtk::Entry::builder()
                    .placeholder_text("Nouvelle scène · nom en minuscules")
                    .max_length(24)
                    .build();
                form.append(&field);
                let save = gtk::Button::with_label("Extraire et lier la scène");
                let a = w.clone();
                let err = message.clone();
                let pop = popup.clone();
                save.connect_clicked(move |_| {
                    let source = field.text().trim().to_owned();
                    let result = instances::extract(&a.st.data.borrow(), &a.name, &sel, &source);
                    match result {
                        Err(e) => err.set_text(&e),
                        Ok((host, branch)) => {
                            a.history.checkpoint();
                            {
                                let mut data = a.st.data.borrow_mut();
                                data["scene"][&source] = branch;
                                data["scene"][&a.name] = host;
                            }
                            a.st.dirty();
                            if let Some(p) = pop.upgrade() {
                                p.popdown();
                            }
                            a.st.refresh();
                            a.choose(&sel);
                            a.st.status
                                .set_text(&format!("{source}.scene créée · Annuler conserve la source"));
                        }
                    }
                });
                form.append(&save);
            }
            form.append(&message);
        });
    }
    pub(super) fn instance_props(self: &Rc<Self>, p: &Value, v: &Value) {
        let content = col(6);
        let name = text(v, "instance").to_string();
        let resolved = match instances::inherited_nodes(p, &name) {
            Ok(nodes) => nodes,
            Err(error) => {
                self.props.append(&label(&error, "son"));
                return;
            }
        };
        let root = order(&resolved).unwrap()[0].clone();
        let source = &resolved[&root];
        let kind = text(source, "type");
        let line = col(6);
        let open = gtk::Button::with_label(&format!("↗ {name}.scene"));
        let st = self.st.clone();
        open.connect_clicked(move |_| st.open("scene", &name));
        line.append(&open);
        line.append(&label(kind, "scene"));
        let reset = gtk::Button::with_label("Rétablir les valeurs héritées");
        reset.set_sensitive(v["overrides"].as_object().is_some_and(|m| !m.is_empty()));
        let w = self.clone();
        reset.connect_clicked(move |_| {
            w.set("overrides", serde_json::json!({}));
            w.refresh()
        });
        line.append(&reset);
        content.append(&line);
        self.instance_tools(v, &content);
        let mut fields = gameplay::settings(kind);
        if matches!(
            kind,
            "Player2D" | "ActionHero2D" | "RpgParty" | "Platformer2D" | "Enemy2D" | "Particles2D"
        ) {
            fields.insert(0, ("speed", "Vitesse", 1, 16, 2));
        }
        if matches!(
            kind,
            "Player2D"
                | "ActionHero2D"
                | "RpgParty"
                | "Platformer2D"
                | "Area2D"
                | "StaticBody2D"
                | "Pickup2D"
                | "Enemy2D"
        ) {
            fields.push(("radius", "Rayon", 1, 120, 8));
        }
        if source["animation"].is_null()
            && matches!(kind, "AnimatedSprite2D" | "Timer" | "Platformer2D" | "Player2D")
        {
            fields.push(("frames", "Durée", 1, 3600, 60));
        }
        for (f, title, min, max, default) in fields {
            let line = row(6);
            let base = source[f].as_i64().unwrap_or(default);
            let spin = gtk::SpinButton::with_range(min as f64, max as f64, 1.);
            spin.set_value(v["overrides"][f].as_i64().unwrap_or(base) as f64);
            let a = self.clone();
            let b = reset.clone();
            spin.connect_value_changed(move |spin| {
                let mut values = a.st.data.borrow()["scene"][&a.name][&*a.selected.borrow()]["overrides"].clone();
                values[f] = spin.value_as_int().into();
                a.set("overrides", values);
                b.set_sensitive(true);
            });
            line.append(&label(title, "strong"));
            line.append(&spin);
            line.append(&label(&format!("Source · {base}"), "muted"));
            content.append(&line);
        }
        self.inspector.section("Instance · valeurs héritées", &content);
    }
}
