use super::*;

impl World {
    pub(super) fn node_properties(self: &Rc<Self>, p: &Value, nodes: &Value, sel: String, names: &[String]) {
        let inner = self.inner.borrow().clone();
        if let Some((inst, src)) = inner.filter(|(i, _)| *i == sel && nodes[i]["editable"] == true) {
            self.inner_inspector(&p, nodes, &inst, &src);
            self.inspector.filter();
            self.canvas.queue_draw();
            return;
        }
        let v = &nodes[&sel];
        let kind = text(v, "type");
        let heading = row(6);
        let title = label(&sel, "strong");
        title.set_hexpand(true);
        title.set_ellipsize(gtk::pango::EllipsizeMode::End);
        heading.append(&title);
        let rename = icon("document-edit-symbolic", "Renommer le nœud et vérifier les références");
        let a = self.clone();
        let current = sel.clone();
        rename.connect_clicked(move |_| a.revise(&current, None, false));
        heading.append(&rename);
        if !self.others.borrow().is_empty() {
            heading.append(&label(&format!("+{}", self.others.borrow().len()), "scene"));
        }
        heading.append(&label(
            if v["instance"].is_string() { "Instance" } else { kind },
            "scene",
        ));
        self.props.append(&heading);
        // Chaîne d’héritage, comme l’en-tête de l’inspecteur de Godot.
        if !v["instance"].is_string() {
            let chain = label(&crate::classes::chain(kind).join(" ‹ "), "muted");
            chain.set_xalign(0.);
            chain.set_ellipsize(gtk::pango::EllipsizeMode::End);
            chain.set_tooltip_text(Some("Classe du nœud et classes dont elle hérite"));
            self.props.append(&chain);
        }
        let head = col(6);
        let actions = row(6);
        if matches!(
            kind,
            "Player2D" | "ActionHero2D" | "RpgParty" | "Platformer2D" | "AnimatedSprite2D"
        ) {
            self.clip_editor(v, &actions);
        }
        if kind == "Sprite2D" && !v["instance"].is_string() {
            self.composer(&actions);
        }
        // Les signaux et les groupes ont leur dock, comme dans Godot.
        let signals = gtk::Button::with_label("Signaux et groupes");
        signals.set_tooltip_text(Some(
            "Ouvrir le dock Nœud : connecter un signal, ranger le nœud dans des groupes",
        ));
        let w = self.clone();
        signals.connect_clicked(move |_| w.show_node_dock());
        actions.append(&signals);
        if actions.first_child().is_some() {
            head.append(&actions);
        }
        let visible = gtk::CheckButton::with_label("Visible");
        visible.set_active(v["visible"] == true);
        let w = self.clone();
        visible.connect_toggled(move |b| {
            w.set("visible", Value::from(b.is_active()));
            w.refresh()
        });
        let canvas = crate::classes::inherits(kind, "CanvasItem");
        let shown = col(4);
        if canvas {
            shown.append(&visible)
        } else {
            head.append(&visible)
        }
        if !text(v, "parent").is_empty() {
            let allowed = names
                .iter()
                .filter(|n| **n != sel && !ancestors(nodes, n).contains(&sel.as_str()))
                .cloned()
                .collect();
            let parent = row(6);
            self.picker(&parent, "Parent", "parent", allowed, text(v, "parent"));
            let del = icon("user-trash-symbolic", "Supprimer ce nœud sans enfant");
            del.set_sensitive(!names.iter().any(|n| nodes[n]["parent"] == sel));
            let w = self.clone();
            let name = sel.clone();
            del.connect_clicked(move |_| {
                let mut next = w.st.data.borrow()["scene"][&w.name].clone();
                next.as_object_mut().unwrap().shift_remove(&name);
                w.revise(&name, Some(next), true)
            });
            parent.append(&del);
            head.append(&parent);
        }
        self.inspector.section("Visibilité", &shown);
        self.inspector.section("Nœud", &head);
        self.script_properties(&p, v);
        let pos = col(4);
        let behavior = col(4);
        for (f, min, max) in scene::fields(nodes) {
            let title = match f {
                "x" => "X",
                "y" => "Y",
                "speed"
                    if matches!(
                        kind,
                        "Path2D"
                            | "Player2D"
                            | "ActionHero2D"
                            | "RpgParty"
                            | "Platformer2D"
                            | "Enemy2D"
                            | "ActionEnemy2D"
                            | "Particles2D"
                    ) =>
                {
                    "Vitesse"
                }
                "frames" if kind == "Timer" => "Images",
                "frames" if kind == "AnimatedSprite2D" && v["animation"].is_null() => "Durée",
                "radius" if kind == "StaticBody2D" => "Rayon",
                "radius"
                    if matches!(
                        kind,
                        "Portal2D"
                            | "Area2D"
                            | "Sprite2D"
                            | "Player2D"
                            | "ActionHero2D"
                            | "RpgParty"
                            | "Enemy2D"
                            | "ActionEnemy2D"
                            | "Pickup2D"
                    ) =>
                {
                    "Rayon"
                }
                _ => continue,
            };
            // Une instance règle son comportement dans les valeurs héritées.
            if v["instance"].is_string() && !matches!(f, "x" | "y") {
                continue;
            }
            let default = scene::node(kind, "")[f].as_i64().unwrap_or(min);
            self.number_property(
                if matches!(f, "x" | "y") { &pos } else { &behavior },
                v,
                f,
                title,
                min,
                max,
                default,
            );
        }
        if kind == "Platformer2D" && !v["instance"].is_string() {
            self.number_property(&behavior, v, "jump", "Saut", 2, 8, 5);
        }
        // Rotation, échelle et miroirs des sprites, comme Node2D et Sprite2D de Godot.
        if scene::transformable(kind) {
            self.number_property(&pos, v, "rotation", "Rotation °", -360, 360, 0);
            self.number_property(&pos, v, "scale_x", "Échelle X %", 10, 790, 100);
            self.number_property(&pos, v, "scale_y", "Échelle Y %", 10, 790, 100);
            let flips = row(10);
            for (key, title) in [("flip_h", "Miroir H"), ("flip_v", "Miroir V")] {
                let b = gtk::CheckButton::with_label(title);
                b.set_tooltip_text(Some(key));
                b.set_active(v[key] == true);
                let w = self.clone();
                b.connect_toggled(move |b| w.set(key, Value::from(b.is_active())));
                flips.append(&b);
            }
            pos.append(&flips);
        }
        // Un Timer ou un lecteur audio n’a pas de position, comme dans Godot,
        // sauf s’il en a reçu une auparavant.
        if canvas || v["x"] != 0 || v["y"] != 0 {
            self.inspector.section("Transformation", &pos);
        }
        if v["instance"].is_string() {
            self.instance_props(&p, v);
            self.group_sections(kind);
            self.inspector.filter();
            self.canvas.queue_draw();
            return;
        }
        if kind == "ActionEnemy2D" {
            let choice = row(6);
            self.picker(
                &choice,
                "Comportement",
                "behavior",
                vec!["patrouille".into(), "poursuite".into()],
                if text(v, "behavior") == "poursuite" {
                    "poursuite"
                } else {
                    "patrouille"
                },
            );
            behavior.append(&choice);
        }
        let settings = crate::gameplay::settings(kind);
        if !settings.is_empty() {
            for (field, title, min, max, default) in settings {
                self.number_property(&behavior, v, field, title, min, max, default);
            }
            if kind == "Enemy2D" {
                let b = gtk::CheckButton::with_label("Vertical");
                b.set_active(v["along_y"] == true);
                let w = self.clone();
                b.connect_toggled(move |b| w.set("along_y", Value::from(b.is_active())));
                behavior.append(&b);
            }
        }
        self.inspector.section("Comportement", &behavior);
        let links = col(6);
        for (key, group, title) in [
            ("script", Some("script"), "Script"),
            ("asset", scene::asset(kind), "Ressource"),
        ] {
            if let Some(g) = group {
                let items = std::iter::once(String::new())
                    .chain(p[g].as_object().unwrap().keys().cloned())
                    .collect();
                let resource = row(6);
                self.picker(&resource, title, key, items, text(v, key));
                let st = self.st.clone();
                let w = self.clone();
                let open = icon("document-edit-symbolic", "Éditer");
                open.connect_clicked(move |_| {
                    let n = text(&st.data.borrow()["scene"][&w.name][&*w.selected.borrow()], key).to_owned();
                    if !n.is_empty() {
                        st.open(g, &n)
                    }
                });
                resource.append(&open);
                links.append(&resource);
            }
        }
        self.inspector.section("Ressources", &links);
        let extra = col(6);
        if kind == "Camera2D" && !nodes.as_object().unwrap().values().any(|v| layers::custom(v).is_some()) {
            let check = gtk::CheckButton::with_label("Suivi vertical · 480 × 320");
            check.set_active(v["vertical"] == true);
            let w = self.clone();
            check.connect_toggled(move |b| {
                w.set("vertical", Value::from(b.is_active()));
                w.refresh()
            });
            extra.append(&check);
        }
        if kind == "Path2D" {
            let points = col(3);
            points.append(&label("Points x,y", "muted"));
            let e = gtk::Entry::builder().text(text(v, "path")).hexpand(true).build();
            e.set_tooltip_text(Some("Points relatifs séparés par des espaces · 0,0 64,0 64,32"));
            let w = self.clone();
            e.connect_changed(move |e| w.set("path", Value::from(e.text().as_str())));
            points.append(&e);
            extra.append(&points);
        }
        if kind == "Portal2D" {
            let dest = text(v, "destination");
            self.picker(
                &extra,
                "Vers",
                "destination",
                p["scene"].as_object().unwrap().keys().cloned().collect(),
                dest,
            );
            let points = p["scene"][dest]
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(_, v)| v["type"] == "Marker2D")
                .map(|(n, _)| n.clone())
                .collect();
            self.picker(&extra, "Arrivée", "marker", points, text(v, "marker"));
            let fade = gtk::CheckButton::with_label("Fondu");
            fade.set_active(v["fade"] == true);
            let w = self.clone();
            fade.connect_toggled(move |b| w.set("fade", b.is_active().into()));
            extra.append(&fade);
        }
        if kind == "TileMap" {
            let palette = col(4);
            let dimensions = row(4);
            self.dimensions_editor(nodes, &dimensions);
            extra.append(&dimensions);
            let layer = text(v, "layer");
            self.picker(
                &palette,
                "Couche",
                "layer",
                vec!["fond".into(), "terrain".into(), "avant".into()],
                if layer.is_empty() { "terrain" } else { layer },
            );
            let brushes = col(4);
            self.palette(&p, &brushes);
            palette.append(&brushes);
            self.inspector.section("Tuiles", &palette);
        }
        if matches!(kind, "Label" | "DialogBox" | "ChoiceMenu") {
            let entry = gtk::Entry::builder()
                .text(text(v, "text"))
                .max_length(if kind == "Label" { 26 } else { 215 })
                .hexpand(true)
                .build();
            let w = self.clone();
            entry.connect_changed(move |e| w.set("text", Value::from(e.text().as_str())));
            let text = col(3);
            text.append(&label("Texte", "muted"));
            text.append(&entry);
            extra.append(&text);
            let count = gtk::CheckButton::with_label("Compteur");
            count.set_active(v["counter"] == true);
            let w = self.clone();
            count.connect_toggled(move |b| w.set("counter", Value::from(b.is_active())));
            if kind == "Label" {
                extra.append(&count);
            } else if kind == "ChoiceMenu" {
                entry.set_tooltip_text(Some("Séparer les choix par | · flèches pour choisir, A pour confirmer"));
            } else {
                entry.set_tooltip_text(Some("Séparer les pages par | · 26 caractères par page"));
            }
        }
        if v["animation"].is_null()
            && matches!(
                kind,
                "Player2D" | "ActionHero2D" | "RpgParty" | "Platformer2D" | "AnimatedSprite2D"
            )
        {
            let sequence = col(3);
            sequence.set_tooltip_text(Some("sequence"));
            sequence.append(&label("Suite", "muted"));
            let entry = gtk::Entry::builder()
                .text(text(v, "sequence"))
                .placeholder_text("sprites séparés par un espace")
                .hexpand(true)
                .build();
            let w = self.clone();
            entry.connect_changed(move |e| w.set("sequence", Value::from(e.text().as_str())));
            sequence.append(&entry);
            extra.append(&sequence);
            if matches!(kind, "Player2D" | "ActionHero2D" | "RpgParty" | "Platformer2D") {
                self.number_property(&extra, v, "frames", "Durée", 1, 3600, 60);
            }
        }
        self.inspector.section("Options", &extra);
        self.group_sections(kind);
        self.inspector.filter();
        self.canvas.queue_draw();
    }
}
