use super::*;

impl World {
    pub(super) fn terrain_window(self: &Rc<Self>, name: &str, new: bool) {
        let original = self.st.data.borrow()["tilesets"][name].clone();
        let Some(tiles) = original["tiles"].as_array() else {
            return;
        };
        let window = gtk::Window::builder()
            .title(format!("Terrain · {name}"))
            .modal(true)
            .default_width(620)
            .build();
        if let Some(parent) = self.canvas.root().and_then(|r| r.downcast::<gtk::Window>().ok()) {
            window.set_transient_for(Some(&parent));
        }
        let body = col(8);
        body.set_margin_top(12);
        body.set_margin_bottom(12);
        body.set_margin_start(12);
        body.set_margin_end(12);
        let id = self.tiles.terrain.borrow().clone();
        let existing = crate::tileset::terrains(&original)
            .find(|(key, _)| *key == id)
            .or_else(|| crate::tileset::terrains(&original).next());
        let (key, current) = if new {
            ("", &Value::Null)
        } else {
            existing.unwrap_or(("Principal", &Value::Null))
        };
        let title = gtk::Entry::builder()
            .text(key)
            .editable(new)
            .placeholder_text("Nom du nouveau terrain")
            .max_length(32)
            .build();
        body.append(&title);
        let diagonal = gtk::CheckButton::with_label("Côtés et coins · 47 formes au lieu de 16");
        diagonal.set_active(current.as_array().is_some_and(|a| a.len() == 47));
        body.append(&diagonal);
        let available = tiles
            .iter()
            .filter(|t| {
                !crate::tileset::terrains(&original)
                    .any(|(k, m)| k != key && m.as_array().is_some_and(|a| a.contains(t)))
            })
            .collect::<Vec<_>>();
        let grid = gtk::Grid::builder().column_spacing(12).row_spacing(4).build();
        let mut choices = vec![];
        for (index, &mask) in crate::tileset::patterns().iter().enumerate() {
            let line = row(6);
            let diagram = gtk::DrawingArea::builder().content_width(36).content_height(36).build();
            diagram.set_tooltip_text(Some(&crate::tileset::mask_label(mask)));
            diagram.set_draw_func(move |_, c, _, _| {
                for (i, bit) in [128, 1, 16, 8, 256, 2, 64, 4, 32].into_iter().enumerate() {
                    editor::color(
                        c,
                        if bit == 256 {
                            0xffcc66
                        } else if mask & bit != 0 {
                            0x61b8ed
                        } else {
                            0x353c49
                        },
                    );
                    c.rectangle((i % 3 * 12) as f64, (i / 3 * 12) as f64, 10., 10.);
                    let _ = c.fill();
                }
            });
            line.append(&label(&format!("{index:02}"), "muted"));
            line.append(&diagram);
            if index >= 16 {
                diagonal.bind_property("active", &line, "visible").sync_create().build();
            }
            let choice = gtk::ComboBoxText::new();
            for tile in available.iter().filter_map(|v| v.as_str()) {
                choice.append(Some(tile), tile);
            }
            let initial = current[index]
                .as_str()
                .or_else(|| available.get(index).and_then(|v| v.as_str()))
                .or_else(|| available.first().and_then(|v| v.as_str()));
            choice.set_active_id(initial);
            let preview = gtk::DrawingArea::builder().content_width(40).content_height(40).build();
            let st = self.st.clone();
            let combo = choice.clone();
            preview.set_draw_func(move |_, c, w, h| {
                let Some(id) = combo.active_id() else { return };
                let p = st.data.borrow();
                let Some(img) = crate::sprites::image(&p["sprite"][id.as_str()]) else {
                    return;
                };
                let scale = (w as f64 / img.w as f64).min(h as f64 / img.h as f64);
                c.scale(scale, scale);
                for (i, pixel) in img.px.iter().enumerate() {
                    if *pixel != 0 {
                        editor::color(c, COLORS[*pixel as usize]);
                        c.rectangle((i % img.w) as f64, (i / img.w) as f64, 1., 1.);
                        let _ = c.fill();
                    }
                }
            });
            let a = preview.clone();
            choice.connect_changed(move |_| a.queue_draw());
            line.append(&preview);
            line.append(&choice);
            grid.attach(&line, (index % 2) as i32, (index / 2) as i32, 1, 1);
            choices.push(choice);
        }
        body.append(
            &gtk::ScrolledWindow::builder()
                .child(&grid)
                .min_content_height(380)
                .vexpand(true)
                .propagate_natural_width(true)
                .build(),
        );
        let error = label("", "error");
        error.set_wrap(true);
        body.append(&error);
        let save = gtk::Button::with_label("Enregistrer le terrain");
        save.add_css_class("suggested-action");
        body.append(&save);
        let w = self.clone();
        let name = name.to_owned();
        let win = window.clone();
        let diagonal_setting = diagonal.clone();
        save.connect_clicked(move |_| {
            let mut p = w.st.data.borrow().clone();
            if p["tilesets"][&name] != original {
                error.set_text("Le tileset a changé · rouvrir cette fenêtre");
                return;
            }
            let id = title.text().trim().to_owned();
            let set = &mut p["tilesets"][&name];
            if id.is_empty() || (new && (id == "Principal" || !set["terrains"][&id].is_null())) {
                error.set_text("Choisissez un nom de terrain libre");
                return;
            }
            let count = if diagonal_setting.is_active() { 47 } else { 16 };
            let masks = serde_json::json!(choices
                .iter()
                .take(count)
                .map(|b| b.active_id().unwrap_or_default().to_string())
                .collect::<Vec<_>>());
            set["terrains"][&id] = masks;
            if let Err(e) = crate::tileset::validate(&p, &p["tilesets"][&name]) {
                error.set_text(&e);
                return;
            }
            // La configuration appartient au projet, et non à une seule scène.
            let touched = vec![];
            w.tiles.terrain.replace(id);
            w.tiles.tool.set(5);
            if *w.st.data.borrow() != p {
                resources::imported(&w.st, p, vec![], touched);
            } else {
                w.refresh_props();
            }
            win.close();
            w.st.status
                .set_text("Terrain configuré · choisir Raccord pour peindre · Ctrl+Alt+Z pour annuler");
        });
        window.set_child(Some(&body));
        window.present();
        if std::env::var_os("ATELIER_SHEET_TEST").is_some() && std::env::var_os("ATELIER_DOCK_TEST").is_some() {
            diagonal.set_active(true);
            diagonal.set_active(false);
            save.emit_clicked();
        }
    }
}
