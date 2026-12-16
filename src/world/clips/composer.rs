use super::*;

impl World {
    pub(in crate::world) fn composer(self: &Rc<Self>, bar: &gtk::Box) {
        let import = gtk::Button::with_label("Importer une planche…");
        let w = self.clone();
        import.connect_clicked(move |b| resources::import_sheet(&w.st, b));
        bar.append(&import);

        let button = gtk::Button::with_label("Animer…");
        button.set_tooltip_text(Some("Créer une animation à partir des sprites du projet"));
        let w = self.clone();
        button.connect_clicked(move |b| {
            let node = w.selected.borrow().clone();
            let project = w.st.data.borrow();
            let original = project["scene"][&w.name][&node].clone();
            let win = gtk::Window::builder()
                .title(format!("Animation · {node}"))
                .modal(true)
                .default_width(620)
                .default_height(490)
                .build();
            if let Some(parent) = b.root().and_downcast::<gtk::Window>() {
                win.set_transient_for(Some(&parent));
            }
            let body = col(10);
            body.set_margin_start(14);
            body.set_margin_end(14);
            body.set_margin_top(14);
            body.set_margin_bottom(14);
            let name = gtk::Entry::builder()
                .placeholder_text("Nom de l’animation")
                .max_length(24)
                .hexpand(true)
                .build();
            let duration = gtk::SpinButton::with_range(1., 3600., 1.);
            duration.set_value(6.);
            let looping = gtk::CheckButton::with_label("Boucle");
            looping.set_active(true);
            let top = row(8);
            top.append(&name);
            top.append(&duration);
            top.append(&label("trames / image", "muted"));
            top.append(&looping);
            body.append(&top);
            let search = gtk::SearchEntry::builder()
                .placeholder_text("Filtrer les sprites")
                .build();
            body.append(&search);
            let grid = gtk::FlowBox::builder()
                .selection_mode(gtk::SelectionMode::None)
                .max_children_per_line(6)
                .min_children_per_line(1)
                .valign(gtk::Align::Start)
                .build();
            let selected = Rc::new(RefCell::new(Vec::<String>::new()));
            let list = label("Cliquez sur les sprites dans l’ordre de lecture.", "hint");
            list.set_wrap(true);
            list.set_max_width_chars(66);
            let update: Rc<dyn Fn()> = {
                let (s, l) = (selected.clone(), list.clone());
                Rc::new(move || {
                    let items = s.borrow();
                    l.set_text(&format!("{} / 16    {}", items.len(), items.join(" → ")));
                })
            };
            let size = crate::sprites::image(&project["sprite"][text(&original, "asset")]).map(|im| (im.w, im.h));
            for (asset, data) in project["sprite"].as_object().unwrap() {
                let Some(im) = crate::sprites::image(data) else {
                    continue;
                };
                if size.is_some_and(|s| s != (im.w, im.h)) {
                    continue;
                }
                let thumb = gtk::DrawingArea::builder().content_width(64).content_height(64).build();
                let pixels = json!({"sprite":{"cell":data}});
                thumb.set_draw_func(move |_, c, w, h| {
                    paint(c, &pixels, "cell", (w - 64) as f64 / 2., (h - 64) as f64 / 2., 4., 1.)
                });
                let item = col(3);
                let caption = label(asset, "hint");
                caption.set_max_width_chars(11);
                caption.set_ellipsize(gtk::pango::EllipsizeMode::End);
                item.append(&thumb);
                item.append(&caption);
                let add = gtk::Button::builder().child(&item).tooltip_text(asset).build();
                add.set_widget_name(asset);
                let (s, id, refresh) = (selected.clone(), asset.clone(), update.clone());
                add.connect_clicked(move |_| {
                    if s.borrow().len() < 16 {
                        s.borrow_mut().push(id.clone());
                        refresh();
                    }
                });
                grid.insert(&add, -1);
            }
            let filter = search.clone();
            grid.set_filter_func(move |cell| {
                cell.child()
                    .is_some_and(|c| c.widget_name().to_lowercase().contains(&filter.text().to_lowercase()))
            });
            let weak = grid.downgrade();
            search.connect_search_changed(move |_| {
                if let Some(g) = weak.upgrade() {
                    g.invalidate_filter();
                }
            });
            body.append(&gtk::ScrolledWindow::builder().child(&grid).vexpand(true).build());
            body.append(&list);
            let bottom = row(6);
            let undo = gtk::Button::with_label("Retirer la dernière");
            let (s, refresh) = (selected.clone(), update.clone());
            undo.connect_clicked(move |_| {
                s.borrow_mut().pop();
                refresh();
            });
            bottom.append(&undo);
            let clear = gtk::Button::with_label("Vider");
            let s = selected.clone();
            clear.connect_clicked(move |_| {
                s.borrow_mut().clear();
                update();
            });
            bottom.append(&clear);
            bottom.append(&grow());
            let create = gtk::Button::with_label(if original["type"] == "Sprite2D" {
                "Convertir et animer"
            } else {
                "Créer l’animation"
            });
            create.add_css_class("suggested-action");
            bottom.append(&create);
            let message = label("", "muted");
            message.set_wrap(true);
            body.append(&message);
            body.append(&bottom);
            let (a, dialog) = (w.clone(), win.downgrade());
            let field = name.clone();
            create.connect_clicked(move |_| {
                if *a.selected.borrow() != node || a.st.data.borrow()["scene"][&a.name][&node] != original {
                    message.set_text("Sélection modifiée · rouvrir l’éditeur");
                    return;
                }
                let id = field.text().trim().to_owned();
                let result = animation::compose(
                    &a.st.data.borrow(),
                    &original,
                    &id,
                    &selected.borrow(),
                    duration.value_as_int() as u32,
                    looping.is_active(),
                );
                match result {
                    Err(e) => message.set_text(&e),
                    Ok(next) => {
                        a.history.checkpoint();
                        a.st.data.borrow_mut()["scene"][&a.name][&node] = next;
                        a.timeline.clip.replace(id);
                        a.timeline.cursor.set(0);
                        a.timeline.at.set(0.);
                        a.timeline.playing.set(false);
                        a.st.dirty();
                        if let Some(d) = dialog.upgrade() {
                            d.close();
                        }
                        a.refresh();
                        a.st.show_panel(dock::ANIM);
                    }
                }
            });
            win.set_child(Some(&body));
            win.present();
            name.grab_focus();
        });
        bar.append(&button);
    }
    pub(super) fn clip_value(&self) -> Value {
        let p = self.st.data.borrow();
        let v = &p["scene"][&self.name][&*self.selected.borrow()];
        v["animation"]["clips"][&*self.timeline.clip.borrow()].clone()
    }
    /// Store a new animation value as one undoable step, then rebuild the views.
    pub(super) fn store_animation(self: &Rc<Self>, anim: Value) {
        self.set("animation", anim);
        self.refresh();
    }
    pub(super) fn edit_clip(self: &Rc<Self>, edit: Edit) {
        let name = self.timeline.clip.borrow().clone();
        let mut anim = self.st.data.borrow()["scene"][&self.name][&*self.selected.borrow()]["animation"].clone();
        match animation::apply(&mut anim["clips"][&name], edit) {
            Ok(i) => {
                self.timeline.cursor.set(i);
                self.timeline.playing.set(false);
                self.timeline.at.set(animation::start(&anim["clips"][&name], i) as f64);
                self.store_animation(anim)
            }
            Err(e) => self.st.status.set_text(&e),
        }
    }
    /// Inspector shortcut: shows the clip in use and opens the Animation panel.
    pub(in crate::world) fn clip_editor(self: &Rc<Self>, v: &Value, bar: &gtk::Box) {
        let default = text(&v["animation"], "default");
        let open = gtk::Button::builder()
            .label(if default.is_empty() {
                "Animation…".to_string()
            } else {
                format!("{default} ▸")
            })
            .tooltip_text("Ouvrir le panneau Animation")
            .build();
        let st = self.st.clone();
        open.connect_clicked(move |_| st.show_panel(dock::ANIM));
        bar.append(&open);
    }
}
