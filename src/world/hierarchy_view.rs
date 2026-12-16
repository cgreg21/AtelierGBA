use super::*;

impl World {
    pub(super) fn refresh_props(self: &Rc<Self>) {
        // Le focus clavier reste dans l’arbre quand ses lignes sont reconstruites,
        // pour enchaîner F2, Ctrl+D, Suppr ou Ctrl+↑/↓ après un clic.
        let had_focus = self
            .tree
            .root()
            .and_then(|r| r.focus())
            .is_some_and(|f| f.is_ancestor(&self.tree));
        clear(&self.tree);
        self.inspector.clear();
        let p = self.st.data.borrow();
        let nodes = &p["scene"][&self.name];
        let sel = self.selected.borrow().clone();
        self.others.borrow_mut().retain(|n| n != &sel && !nodes[n].is_null());
        let names = order(nodes).unwrap();
        self.cache_links(&p);
        let (cols, rows) = {
            let flat = self.linked.borrow();
            let expanded = flat.as_ref().map(|f| &f.nodes).unwrap_or(nodes);
            layers::dimensions(expanded)
        };
        let (wide, tall) = (cols > 15, rows > 10);
        self.scroll.set_range(0., (cols * 16 - 240).max(1) as f64);
        self.vertical.set_range(0., (rows * 16 - 160).max(1) as f64);
        // La vue est infinie : les curseurs ne servent plus qu’à placer la caméra.
        self.vertical.set_visible(false);
        if !tall {
            self.vertical.set_value(0.)
        }
        self.scroll.set_visible(false);
        if !wide {
            self.scroll.set_value(0.)
        }
        self.duplicate.set_sensitive(!text(&nodes[&sel], "parent").is_empty());
        // Sprites matériels et VRAM de la scène, instances comprises.
        let budget = {
            let flat = self.linked.borrow();
            crate::sprites::budget(&p, flat.as_ref().map(|f| &f.nodes).unwrap_or(nodes))
        };
        let meter = label(&budget.text(), if budget.over() { "error" } else { "muted" });
        meter.set_tooltip_text(Some(
            "La GBA affiche 128 sprites matériels et garde 32 Ko de VRAM pour leurs images. Un sprite plus grand que 64 × 64 en assemble plusieurs.",
        ));
        meter.set_wrap(true);
        meter.set_xalign(0.);
        self.tree.append(&meter);
        let query = self.filter.text().trim().to_lowercase();
        let mut found = HashSet::new();
        if !query.is_empty() {
            for n in &names {
                if [n.as_str(), text(&nodes[n], "type"), text(&nodes[n], "script")]
                    .iter()
                    .any(|s| s.to_lowercase().contains(&query))
                {
                    found.insert(n.as_str());
                    found.extend(ancestors(nodes, n));
                }
            }
            if found.is_empty() {
                self.tree.append(&label("Aucun résultat", "muted"));
            }
        }
        for n in &names {
            if if query.is_empty() {
                ancestors(nodes, n).iter().any(|a| self.folded.borrow().contains(*a))
            } else {
                !found.contains(n.as_str())
            } {
                continue;
            }
            let depth = ancestors(nodes, n).len();
            let b = gtk::Button::new();
            b.set_has_frame(false);
            let r = row(6);
            let (glyph, class) = match text(&nodes[n], "type") {
                "Player2D" | "ActionHero2D" | "RpgParty" | "Platformer2D" => ("◆", "sprite"),
                "Camera2D" => ("◉", "scene"),
                "Enemy2D" | "ActionEnemy2D" => ("◆", "son"),
                "Pickup2D" => ("●", "script"),
                "Particles2D" => ("✦", "musique"),
                "Sprite2D" => ("▧", "sprite"),
                "Timer" => ("◷", "script"),
                "AudioPlayer" | "MusicPlayer" => ("♫", "musique"),
                "Area2D" => ("◇", "son"),
                _ => ("⊞", "scene"),
            };
            if nodes[n]["instance"].is_string() {
                r.append(&label("↗", "scene"));
            } else {
                r.append(&label(glyph, class));
            }
            let title = label(n, "filename");
            title.set_ellipsize(gtk::pango::EllipsizeMode::End);
            title.set_width_chars(4);
            r.append(&title);
            if !text(&nodes[n], "script").is_empty() {
                r.append(&grow());
                r.append(&label("S", "script"))
            }
            b.set_child(Some(&r));
            let line = row(0);
            line.set_margin_start(2 + depth as i32 * 12);
            if query.is_empty() && names.iter().any(|c| nodes[c]["parent"] == *n) {
                let fold = icon(
                    if self.folded.borrow().contains(n) {
                        "pan-end-symbolic"
                    } else {
                        "pan-down-symbolic"
                    },
                    "Replier ou déplier la branche",
                );
                fold.add_css_class("branch");
                let w = self.clone();
                let key = n.clone();
                fold.connect_clicked(move |_| {
                    let mut set = w.folded.borrow_mut();
                    if !set.remove(&key) {
                        set.insert(key.clone());
                    }
                    drop(set);
                    w.refresh()
                });
                line.append(&fold);
            } else {
                b.set_margin_start(20);
            }
            b.set_hexpand(true);
            line.set_widget_name(n);
            self.resource_drop(&line, n);
            if depth > 0 {
                self.branch_drag(&b, n);
            }
            b.set_tooltip_text(Some(&format!(
                "{n} · {} · Glisser au centre pour rattacher, au bord pour réordonner",
                text(&nodes[n], "type")
            )));
            if self.others.borrow().contains(n) {
                b.add_css_class("selected");
            }
            if *n == sel && self.inner.borrow().is_none() {
                b.add_css_class("selected");
                if had_focus {
                    let target = b.clone();
                    glib::idle_add_local_once(move || {
                        target.grab_focus();
                    });
                }
                b.add_tick_callback(|b, _| {
                    if let Some(scroll) = b
                        .ancestor(gtk::ScrolledWindow::static_type())
                        .and_downcast::<gtk::ScrolledWindow>()
                    {
                        if let Some(bounds) = b.compute_bounds(&scroll) {
                            let adj = scroll.vadjustment();
                            let top = adj.value() + bounds.y() as f64;
                            adj.clamp_page(top, top + bounds.height() as f64);
                        }
                    }
                    glib::ControlFlow::Break
                });
            }
            let w = self.clone();
            let node = n.clone();
            b.connect_clicked(move |_| w.choose(&node));
            self.node_menu(&b, n);
            if nodes[n]["visible"] != true || ancestors(nodes, n).iter().any(|a| nodes[*a]["visible"] != true) {
                b.set_opacity(0.55);
            }
            line.append(&b);
            self.node_actions(&line, n, &nodes[n]);
            self.tree.append(&line);
            if query.is_empty() && nodes[n]["instance"].is_string() {
                self.inner_rows(nodes, n, depth);
            }
        }
        self.node_properties(&p, nodes, sel, &names);
    }
}
