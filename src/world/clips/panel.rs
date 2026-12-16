use super::*;

impl World {
    pub(in crate::world) fn animation_panel(self: &Rc<Self>) {
        clear(&self.anim);
        let p = self.st.data.borrow();
        let sel = self.selected.borrow().clone();
        let v = &p["scene"][&self.name][&sel];
        let head = row(5);
        head.add_css_class("bar");
        head.append(&label(&sel, "strong"));
        self.anim.append(&head);
        if v["type"] == "Sprite2D" && !v["instance"].is_string() {
            self.composer(&head);
            self.anim.append(&label(
                "Créer une séquence convertit ce sprite en AnimatedSprite2D.",
                "hint",
            ));
            return;
        }
        if !ANIMATED.contains(&text(v, "type")) || v["instance"].is_string() {
            let hint = label(
                "Sélectionner un nœud Player2D, Platformer2D ou AnimatedSprite2D pour éditer ses animations.",
                "hint",
            );
            hint.set_wrap(true);
            hint.set_margin_top(12);
            self.anim.append(&hint);
            return;
        }
        let a = self.clone();
        self.history.buttons(&head, move || a.refresh());
        let anim = &v["animation"];
        let clips = anim["clips"].as_object();
        {
            let mut current = self.timeline.clip.borrow_mut();
            if clips.is_none_or(|c| !c.contains_key(current.as_str())) {
                *current = text(anim, "default").to_owned();
                self.timeline.cursor.set(0);
                self.timeline.at.set(0.);
            }
        }
        let choose = gtk::ComboBoxText::new();
        for name in clips.into_iter().flat_map(|c| c.keys()) {
            choose.append(Some(name), name);
        }
        choose.set_active_id(Some(&self.timeline.clip.borrow()));
        choose.set_tooltip_text(Some("Animation affichée"));
        let a = self.clone();
        choose.connect_changed(move |c| {
            if let Some(id) = c.active_id() {
                if *a.timeline.clip.borrow() != id.as_str() {
                    a.timeline.clip.replace(id.to_string());
                    a.timeline.cursor.set(0);
                    a.timeline.at.set(0.);
                    a.animation_panel();
                }
            }
        });
        head.append(&choose);
        self.new_clip_menu(&p, v, &head);
        self.composer(&head);
        let Some(clip) = clips.and_then(|c| c.get(&*self.timeline.clip.borrow())) else {
            let hint = label("Aucune animation · créer la première avec ＋", "hint");
            hint.set_margin_top(12);
            self.anim.append(&hint);
            return;
        };
        let clip_name = self.timeline.clip.borrow().clone();
        let remove = icon("user-trash-symbolic", "Supprimer cette animation");
        let a = self.clone();
        let name = clip_name.clone();
        remove.connect_clicked(move |_| {
            let mut anim = a.st.data.borrow()["scene"][&a.name][&*a.selected.borrow()]["animation"].clone();
            let clips = anim["clips"].as_object_mut().unwrap();
            clips.shift_remove(&name);
            let next = clips.keys().next().cloned();
            if anim["default"] == name.as_str() {
                anim = match next {
                    Some(n) => {
                        anim["default"] = n.into();
                        anim
                    }
                    None => Value::Null,
                };
            }
            a.store_animation(anim)
        });
        head.append(&remove);
        head.append(&grow());
        let repeat = gtk::CheckButton::with_label("Boucle");
        repeat.set_active(clip["loop"] == true);
        let a = self.clone();
        let name = clip_name.clone();
        repeat.connect_toggled(move |b| {
            let mut anim = a.st.data.borrow()["scene"][&a.name][&*a.selected.borrow()]["animation"].clone();
            anim["clips"][&name]["loop"] = b.is_active().into();
            a.store_animation(anim)
        });
        head.append(&repeat);
        let initial = gtk::CheckButton::with_label("Au démarrage");
        initial.set_active(anim["default"] == clip_name.as_str());
        initial.set_sensitive(!initial.is_active());
        let a = self.clone();
        let name = clip_name.clone();
        initial.connect_toggled(move |b| {
            if b.is_active() {
                let mut anim = a.st.data.borrow()["scene"][&a.name][&*a.selected.borrow()]["animation"].clone();
                anim["default"] = name.clone().into();
                a.store_animation(anim)
            }
        });
        head.append(&initial);
        self.transport(&p, clip);
    }
    pub(super) fn new_clip_menu(self: &Rc<Self>, p: &Value, v: &Value, bar: &gtk::Box) {
        let menu = gtk::MenuButton::builder()
            .icon_name("list-add-symbolic")
            .tooltip_text("Nouvelle animation")
            .build();
        let popup = gtk::Popover::new();
        menu.set_popover(Some(&popup));
        let form = col(6);
        popup.set_child(Some(&form));
        let name = gtk::Entry::builder()
            .placeholder_text("Nom · ex. marche")
            .max_length(24)
            .build();
        form.append(&name);
        let copy = gtk::CheckButton::with_label("Copier l’animation affichée");
        copy.set_active(v["animation"]["clips"][&*self.timeline.clip.borrow()].is_object());
        copy.set_sensitive(copy.is_active());
        form.append(&copy);
        let create = gtk::Button::with_label("Créer");
        form.append(&create);
        let message = label("", "muted");
        form.append(&message);
        // A node without clips starts from its frames, or from its sprite.
        let mut seed: Vec<_> = layers::frames(v)
            .iter()
            .filter(|n| !n.is_empty() && crate::sprites::valid(&p["sprite"][*n]))
            .map(|n| json!([n, v["frames"]]))
            .take(16)
            .collect();
        if seed.is_empty() {
            let asset = Some(text(v, "asset"))
                .filter(|a| crate::sprites::valid(&p["sprite"][*a]))
                .map(str::to_owned)
                .or_else(|| p["sprite"].as_object()?.keys().next().cloned());
            seed.extend(asset.map(|a| json!([a, v["frames"]])));
        }
        let a = self.clone();
        let pop = popup.downgrade();
        let submit = move || {
            let id = name.text().trim().to_owned();
            if !scene::id(&id) {
                message.set_text("Choisir un nom commençant par une lettre");
                return;
            }
            let mut anim = a.st.data.borrow()["scene"][&a.name][&*a.selected.borrow()]["animation"].clone();
            if !anim["clips"][&id].is_null() {
                message.set_text("Nom déjà utilisé");
                return;
            }
            let clip = if copy.is_active() {
                a.clip_value()
            } else if seed.is_empty() {
                message.set_text("Créer d’abord un sprite");
                return;
            } else {
                json!({"frames":seed.clone(),"loop":true})
            };
            if anim.is_null() {
                anim = json!({"default":id.clone(),"clips":{}});
            }
            anim["clips"][&id] = clip;
            a.timeline.clip.replace(id);
            a.timeline.cursor.set(0);
            a.timeline.at.set(0.);
            if let Some(p) = pop.upgrade() {
                p.popdown()
            }
            a.store_animation(anim)
        };
        let submit = Rc::new(submit);
        let s = submit.clone();
        create.connect_clicked(move |_| s());
        let entry = form.first_child().and_downcast::<gtk::Entry>().unwrap();
        entry.connect_activate(move |_| submit());
        bar.append(&menu);
    }
}
