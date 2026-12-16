use super::*;

impl World {
    pub(in crate::world) fn palette(self: &Rc<Self>, p: &Value, bar: &gtk::Box) {
        let selected = self.selected.borrow().clone();
        let set_name = p["scene"][&self.name][&selected]["tileset"]
            .as_str()
            .unwrap_or("")
            .to_owned();
        let sets = gtk::ComboBoxText::new();
        sets.append(Some(""), "Tous les sprites");
        for name in p["tilesets"].as_object().into_iter().flat_map(|m| m.keys()) {
            sets.append(Some(name), name);
        }
        sets.set_active_id(Some(&set_name));
        let w = self.clone();
        sets.connect_changed(move |b| {
            let id = b.active_id().unwrap_or_default();
            w.history.checkpoint();
            w.st.data.borrow_mut()["scene"][&w.name][&*w.selected.borrow()]["tileset"] = id.as_str().into();
            let first = w.st.data.borrow()["tilesets"][id.as_str()]["tiles"][0]
                .as_str()
                .map(str::to_owned);
            if let Some(first) = first {
                w.brush.replace(first);
            }
            w.st.dirty();
            w.refresh();
        });
        let set_row = row(4);
        set_row.append(&sets);
        bar.append(&set_row);
        let actions = row(4);
        bar.append(&actions);
        let configure = gtk::Button::with_label("Terrains…");
        configure.set_sensitive(!set_name.is_empty());
        let w = self.clone();
        let name = set_name.clone();
        configure.connect_clicked(move |_| w.terrain_window(&name, false));
        actions.append(&configure);
        let set = &p["tilesets"][&set_name];
        if crate::tileset::terrains(set).next().is_some() {
            let selector = gtk::ComboBoxText::new();
            for (id, _) in crate::tileset::terrains(set) {
                selector.append(Some(id), id);
            }
            if !selector.set_active_id(Some(&self.tiles.terrain.borrow())) {
                selector.set_active(Some(0));
            }
            self.tiles
                .terrain
                .replace(selector.active_id().unwrap_or_default().to_string());
            let w = self.clone();
            selector.connect_changed(move |b| {
                w.tiles.terrain.replace(b.active_id().unwrap_or_default().to_string());
                w.tiles.tool.set(5);
                w.refresh_props();
            });
            let add = gtk::Button::with_label("+ Terrain");
            let w = self.clone();
            let name = set_name.clone();
            add.connect_clicked(move |_| w.terrain_window(&name, true));
            let line = row(4);
            line.append(&selector);
            line.append(&add);
            bar.append(&line);
        }
        let import = gtk::Button::with_label("Importer…");
        let w = self.clone();
        import.connect_clicked(move |b| resources::import_sheet(&w.st, b));
        actions.append(&import);
        if let Some(tiles) = p["tilesets"][&set_name]["tiles"].as_array() {
            if !tiles.iter().any(|v| v.as_str() == Some(self.brush.borrow().as_str())) {
                if let Some(first) = tiles.first().and_then(Value::as_str) {
                    self.brush.replace(first.to_owned());
                }
            }
        }
        let menu = gtk::MenuButton::builder()
            .label(&format!("▦  {}", self.brush.borrow()))
            .tooltip_text("Palette de tuiles")
            .build();
        let pop = gtk::Popover::new();
        let grid = gtk::Grid::builder().column_spacing(3).row_spacing(3).build();
        // Seuls les sprites de 16 × 16 servent de tuiles.
        let tiles = p["sprite"].as_object().unwrap().iter().filter(|(name, v)| {
            (set_name.is_empty()
                || p["tilesets"][&set_name]["tiles"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|v| v.as_str() == Some(name.as_str()))))
                && crate::sprites::image(v).is_some_and(|img| (img.w, img.h) == (16, 16))
        });
        for (i, (name, v)) in tiles.enumerate() {
            let preview = gtk::DrawingArea::builder().content_width(40).content_height(40).build();
            let pixels = crate::sprites::image(v).unwrap().px;
            preview.set_draw_func(move |_, c, _, _| {
                c.scale(2.5, 2.5);
                for (i, pixel) in pixels.iter().enumerate() {
                    if *pixel != 0 {
                        editor::color(c, COLORS[*pixel as usize]);
                        c.rectangle((i % 16) as f64, (i / 16) as f64, 1.05, 1.05);
                        let _ = c.fill();
                    }
                }
            });
            let button = gtk::Button::builder().child(&preview).tooltip_text(name).build();
            if name == &*self.brush.borrow() {
                button.add_css_class("selected")
            }
            let n = name.clone();
            let a = self.clone();
            let popup = pop.downgrade();
            button.connect_clicked(move |_| {
                if let Some(p) = popup.upgrade() {
                    p.popdown();
                }
                a.brush.replace(n.clone());
                if matches!(a.tiles.tool.get(), 3 | 4) {
                    a.tiles.tool.set(0);
                }
                a.refresh();
            });
            grid.attach(&button, i as i32 % 5, i as i32 / 5, 1, 1);
        }
        pop.set_child(Some(
            &gtk::ScrolledWindow::builder()
                .child(&grid)
                .propagate_natural_width(true)
                .propagate_natural_height(true)
                .max_content_height(260)
                .build(),
        ));
        menu.set_popover(Some(&pop));
        set_row.append(&menu);
        let tools = row(4);
        bar.append(&tools);
        let mode = gtk::ComboBoxText::new();
        for n in ["Pinceau", "Remplir", "Rectangle", "Copier", "Coller", "Raccord"] {
            mode.append_text(n);
        }
        mode.set_active(Some(self.tiles.tool.get()));
        let w = self.clone();
        mode.connect_changed(move |b| w.tiles.tool.set(b.active().unwrap_or(0)));
        tools.append(&mode);
        let solid = gtk::ComboBoxText::new();
        for n in ["Décor", "Solide", "Traversable"] {
            solid.append_text(n);
        }
        solid.set_active(Some(self.solid.get()));
        let w = self.clone();
        solid.connect_changed(move |b| w.solid.set(b.active().unwrap_or(0)));
        tools.append(&solid);
    }
}
