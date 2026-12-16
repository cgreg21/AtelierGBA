use super::*;
use crate::services::import;
pub(super) fn sheet_window(st: &Rc<Studio>, parent: Option<&gtk::Window>, img: sheet::Rgba, base: &str) {
    let window = gtk::Window::builder()
        .title(format!("Importer une planche · {} × {} px", img.w, img.h))
        .modal(true)
        .default_width(820)
        .default_height(620)
        .build();
    window.set_transient_for(parent);
    let body = col(8);
    body.set_margin_top(12);
    body.set_margin_bottom(12);
    body.set_margin_start(12);
    body.set_margin_end(12);

    let grid = sheet::Grid::guess(&img);
    let spin = |min: f64, max: f64, step: f64, value: usize, tip: &str| {
        let b = gtk::SpinButton::with_range(min, max, step);
        b.set_value(value as f64);
        b.set_width_chars(3);
        b.set_tooltip_text(Some(tip));
        b
    };
    let cw = spin(8., 256., 8., grid.w, "Largeur d’une case, multiple de 8");
    let ch = spin(8., 256., 8., grid.h, "Hauteur d’une case, multiple de 8");
    let mx = spin(0., 512., 1., 0, "Marge à gauche avant la première colonne");
    let my = spin(0., 512., 1., 0, "Marge en haut avant la première ligne");
    let gx = spin(0., 64., 1., 0, "Espacement entre deux colonnes");
    let gy = spin(0., 64., 1., 0, "Espacement entre deux lignes");
    let controls = row(6);
    for (caption, a, b) in [("Case", &cw, &ch), ("Marge", &mx, &my), ("Espacement", &gx, &gy)] {
        controls.append(&label(caption, "muted"));
        controls.append(a);
        controls.append(&label("×", "muted"));
        controls.append(b);
        controls.append(&label("   ", "muted"));
    }
    body.append(&controls);
    body.append(&label(
        "Clic pour basculer une case · Maj+clic pour isoler une ligne · Ctrl+clic pour isoler une colonne",
        "muted",
    ));

    let area = gtk::DrawingArea::builder().hexpand(true).vexpand(true).build();
    area.set_cursor_from_name(Some("pointer"));
    body.append(&area);
    let info = label("", "body");
    info.set_xalign(0.);
    info.set_wrap(true);
    body.append(&info);
    let colors = label("", "muted");
    colors.set_xalign(0.);
    colors.set_wrap(true);
    body.append(&colors);

    let naming = row(6);
    naming.append(&label("Nom de base", "muted"));
    let name = gtk::Entry::builder().text(base).hexpand(true).build();
    naming.append(&name);
    let tidy = gtk::CheckButton::with_label("Ranger dans le dossier Planches/<nom>");
    tidy.set_active(true);
    naming.append(&tidy);
    body.append(&naming);
    let target = st.focus.borrow().clone();
    let output = gtk::ComboBoxText::new();
    for caption in [
        "Sprites seuls",
        "Animation du nœud sélectionné",
        "Tileset",
        "Tileset + terrain à 16 ou 47 raccords",
    ] {
        output.append_text(caption);
    }
    output.set_active(Some(0));
    let settings = row(6);
    settings.append(&label("Créer", "muted"));
    settings.append(&output);
    body.append(&settings);
    let animation_settings = row(6);
    let clip = gtk::Entry::builder()
        .text("marche")
        .placeholder_text("Nom d’animation")
        .build();
    let fps = gtk::SpinButton::with_range(1., 60., 1.);
    fps.set_value(10.);
    let repeat = gtk::CheckButton::with_label("Boucle");
    repeat.set_active(true);
    animation_settings.append(&clip);
    animation_settings.append(&label("images/s", "muted"));
    animation_settings.append(&fps);
    animation_settings.append(&repeat);
    let reverse = gtk::CheckButton::with_label("Sens inverse");
    animation_settings.append(&reverse);
    let backwards = reverse.clone();
    let cadence = label("GBA · 10 i/s", "muted");
    animation_settings.append(&cadence);
    let c = cadence.clone();
    fps.connect_value_changed(move |f| {
        let duration = (60 + f.value_as_int() / 2) / f.value_as_int();
        c.set_text(&format!("GBA : {:.1} i/s", 60. / duration as f64));
    });
    animation_settings.set_visible(false);
    body.append(&animation_settings);
    let help = label(
        &format!(
            "Cible : {}/{} · images ordonnées de gauche à droite, puis de haut en bas",
            target.0, target.1
        ),
        "hint",
    );
    help.set_wrap(true);
    body.append(&help);
    let h = help.clone();
    let a = animation_settings.clone();
    let t = target.clone();
    output.connect_changed(move |b| {
        let mode = b.active().unwrap_or(0);
        a.set_visible(mode == 1);
        h.set_text(&match mode {
            1 => format!(
                "Animation sur {}/{} · 1 à 16 images · Sprite2D converti en AnimatedSprite2D",
                t.0, t.1
            ),
            2 => "Tuiles de 16 × 16 · palette disponible dans les TileMap".into(),
            3 => {
                "16 ou 47 tuiles de 16 × 16 · les 16 côtés puis les coins. Ordre modifiable dans Terrains…".into()
            }
            _ => "Images ordonnées de gauche à droite, puis de haut en bas".into(),
        });
    });
    let buttons = row(6);
    buttons.set_halign(gtk::Align::End);
    let cancel = gtk::Button::with_label("Annuler");
    let confirm = gtk::Button::with_label("Importer");
    confirm.add_css_class("suggested-action");
    buttons.append(&cancel);
    buttons.append(&confirm);
    body.append(&buttons);
    window.set_child(Some(&body));

    let img = Rc::new(img);
    let state = Rc::new(RefCell::new(Cutting {
        grid,
        cells: vec![],
        excluded: Default::default(),
        error: None,
    }));
    animation_preview::install(
        &animation_settings,
        state.clone(),
        fps.clone(),
        repeat.clone(),
        backwards,
    );
    let fit = sheet_preview::install(&area, state.clone(), img.clone());
    let update = {
        let (state, img, area, info, colors, name, tidy, confirm) = (
            state.clone(),
            img.clone(),
            area.clone(),
            info.clone(),
            colors.clone(),
            name.clone(),
            tidy.clone(),
            confirm.clone(),
        );
        let (cw, ch, mx, my, gx, gy) = (cw.clone(), ch.clone(), mx.clone(), my.clone(), gx.clone(), gy.clone());
        let st = st.clone();
        move |regrid: bool| {
            let mut s = state.borrow_mut();
            if regrid {
                let v = |b: &gtk::SpinButton| b.value() as usize;
                s.grid = sheet::Grid {
                    w: v(&cw),
                    h: v(&ch),
                    x: v(&mx),
                    y: v(&my),
                    gap_x: v(&gx),
                    gap_y: v(&gy),
                };
                s.excluded.clear();
                match sheet::cut(&img, &s.grid) {
                    Ok(cells) => {
                        s.cells = cells;
                        s.error = None;
                    }
                    Err(e) => {
                        s.cells.clear();
                        s.error = Some(e);
                    }
                }
            }
            let kept = s.kept();
            let base = name.text().trim().to_owned();
            let names = sheet::names(&st.data.borrow(), &base, kept.len().max(1));
            let (cols, rows) = s.grid.count(&img);
            let empty = s.cells.iter().filter(|c| c.empty).count();
            let text = match (&s.error, &names) {
                (Some(e), _) => e.clone(),
                (None, Err(e)) => e.clone(),
                (None, Ok(_)) if kept.is_empty() => format!("{cols} × {rows} cases, aucune retenue"),
                (None, Ok(list)) => format!(
                    "{cols} × {rows} cases · {} retenue(s), {empty} vide(s) · sprites {} × {} : {}{}",
                    kept.len(),
                    s.grid.w,
                    s.grid.h,
                    list.first().cloned().unwrap_or_default(),
                    if list.len() > 1 {
                        format!(" … {}", list[list.len() - 1])
                    } else {
                        String::new()
                    },
                ),
            };
            info.remove_css_class("error");
            info.set_text(&text);
            let l = sheet::loss(&img, &s.grid, &kept);
            colors.set_text(&format!("Couleurs : {}", l.text()));
            colors.set_css_classes(&[if l.noticeable() { "error" } else { "muted" }]);
            tidy.set_label(Some(&format!("Ranger dans le dossier Planches/{base}")));
            confirm.set_sensitive(s.error.is_none() && names.is_ok() && !kept.is_empty());
            drop(s);
            area.queue_draw();
        }
    };
    let update = Rc::new(update);
    let selection = selection::buttons(state.clone(), update.clone());
    body.insert_child_after(&selection, Some(&controls));
    update(true);
    for b in [&cw, &ch, &mx, &my, &gx, &gy] {
        let u = update.clone();
        b.connect_value_changed(move |_| u(true));
    }
    let u = update.clone();
    name.connect_changed(move |_| u(false));
    {
        let (state, fit, update) = (state.clone(), fit.clone(), update.clone());
        let click = gtk::GestureClick::new();
        let a = area.clone();
        click.connect_pressed(move |gesture, _, px, py| {
            let (s, ox, oy) = fit(a.width(), a.height());
            let (sx, sy) = ((px - ox) / s, (py - oy) / s);
            let mut st = state.borrow_mut();
            let g = st.grid;
            let hit = st.cells.iter().find(|c| {
                let (x, y) = g.origin(c.col, c.row);
                !c.empty && sx >= x as f64 && sy >= y as f64 && sx < (x + g.w) as f64 && sy < (y + g.h) as f64
            });
            if let Some(key) = hit.map(|c| (c.col, c.row)) {
                let modifiers = gesture.current_event_state();
                let row = modifiers.contains(gdk::ModifierType::SHIFT_MASK);
                let col = modifiers.contains(gdk::ModifierType::CONTROL_MASK);
                if row || col {
                    st.excluded = st
                        .cells
                        .iter()
                        .filter(|c| !c.empty && if row { c.row != key.1 } else { c.col != key.0 })
                        .map(|c| (c.col, c.row))
                        .collect();
                } else if !st.excluded.remove(&key) {
                    st.excluded.insert(key);
                }
                drop(st);
                update(false);
            }
        });
        area.add_controller(click);
    }
    if std::env::var_os("ATELIER_SHEET_TEST").is_some()
        && std::env::var_os("ATELIER_DOCK_TEST").is_some()
        && base == "rivage"
    {
        cw.set_value(16.);
        ch.set_value(16.);
        output.set_active(Some(1));
        let mode = output.clone();
        let button = confirm.clone();
        let studio = st.clone();
        glib::timeout_add_local_once(std::time::Duration::from_millis(400), move || {
            mode.set_active(Some(3));
            button.emit_clicked();
            assert_eq!(studio.data.borrow()["scene"]["crete"]["Terrain"]["tileset"], "rivage");
            assert!(restore(&studio, false));
            assert!(studio.data.borrow()["sprite"]["rivage_1"].is_null());
            assert!(restore(&studio, true));
            assert!(world::select("crete", "Terrain"));
            world::test_terrain();
            assert!(studio.save());
            eprintln!("planche · import, terrain, annulation et rétablissement conformes");
        });
    }
    let w = window.clone();
    cancel.connect_clicked(move |_| w.close());
    {
        let (st, state, window, name, tidy) =
            (st.clone(), state.clone(), window.clone(), name.clone(), tidy.clone());
        confirm.connect_clicked(move |_| {
            let base = name.text().trim().to_owned();
            let folder = if tidy.is_active() {
                format!("Planches/{base}")
            } else {
                String::new()
            };
            let cutting = state.borrow();
            let mode = output.active().unwrap_or(0);
            let clip_name = clip.text();
            let tile_target = {
                let p = st.data.borrow();
                (p["scene"][&target.0][&target.1]["type"] == "TileMap")
                    .then_some((target.0.as_str(), target.1.as_str()))
            };
            let out = match mode {
                1 => import::Output::Animation {
                    scene: &target.0,
                    node: &target.1,
                    clip: clip_name.trim(),
                    fps: fps.value_as_int() as u32,
                    repeat: repeat.is_active(),
                },
                2 | 3 => import::Output::Tileset {
                    target: tile_target,
                    terrain: mode == 3,
                },
                _ => import::Output::Sprites,
            };
            let mut frames = cutting.kept();
            if mode == 1 && reverse.is_active() {
                frames.reverse();
            }
            let result = import::prepare(&st.data.borrow(), &base, &frames, &folder, out);
            match result {
                Ok((project, list)) => {
                    window.close();
                    let touched = if mode == 1 || (mode >= 2 && tile_target.is_some()) {
                        vec![target.0.clone()]
                    } else {
                        vec![]
                    };
                    imported(&st, project, list.clone(), touched);
                    st.status.set_text(&format!(
                        "{} sprite(s) importé(s) · {} … {} · Ctrl+Alt+Z pour annuler",
                        list.len(),
                        list[0],
                        list[list.len() - 1]
                    ));
                    if mode == 1 || (mode >= 2 && tile_target.is_some()) {
                        st.open("scene", &target.0);
                        world::select(&target.0, &target.1);
                        if mode == 1 {
                            st.show_panel(dock::ANIM);
                        }
                    } else {
                        st.open("sprite", &list[0]);
                    }
                }
                Err(e) => {
                    info.set_text(&e);
                    info.add_css_class("error");
                }
            }
        });
    }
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
}
