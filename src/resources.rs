//! Renommer ou supprimer une ressource depuis le panneau Projet, après un
//! aperçu des références modifiées.
use super::*;

fn extension(k: &str) -> &'static str {
    GROUPS.iter().find(|g| g.0 == k).map_or("scene", |g| g.2)
}

/// Ferme l’onglet `name` s’il est ouvert.
fn close_tab(st: &Studio, name: &str) -> bool {
    for i in 0..st.tabs.n_pages() {
        if st.tabs.nth_page(Some(i)).is_some_and(|p| p.widget_name() == name) {
            st.tabs.remove_page(Some(i));
            return true;
        }
    }
    false
}

/// Applique un plan : les onglets concernés sont fermés puis rouverts, pour
/// qu’aucun éditeur ne réécrive l’ancien nom. Leur historique repart de zéro.
fn apply(st: &Rc<Studio>, k: &'static str, old: &str, new: Option<&str>, plan: usages::Plan) {
    let current = st
        .tabs
        .current_page()
        .and_then(|i| st.tabs.nth_page(Some(i)))
        .map(|p| p.widget_name().to_string());
    let own = close_tab(st, old);
    let reopen: Vec<String> = plan.touched.iter().filter(|t| close_tab(st, t)).cloned().collect();
    let count = plan.lines.len();
    *st.data.borrow_mut() = plan.project;
    if k == "script" {
        let mut points = st.breakpoints.borrow_mut();
        let moved: Vec<_> = points.iter().filter(|(s, _)| s == old).cloned().collect();
        for (s, line) in moved {
            points.remove(&(s.clone(), line));
            if let Some(new) = new {
                points.insert((new.to_owned(), line));
            }
        }
    }
    st.dirty();
    st.refresh();
    for t in &reopen {
        let kind = if st.data.borrow()["scene"][t.as_str()].is_null() { "script" } else { "scene" };
        st.open(kind, t);
    }
    if let (true, Some(new)) = (own, new) {
        st.open(k, new);
    }
    // Revenir à l’onglet qui était devant, sous son nouveau nom au besoin.
    let front = current.map(|c| if c == old { new.unwrap_or("").to_owned() } else { c });
    if let Some(front) = front {
        for i in 0..st.tabs.n_pages() {
            if st.tabs.nth_page(Some(i)).is_some_and(|p| p.widget_name() == front.as_str()) {
                st.tabs.set_current_page(Some(i));
            }
        }
    }
    let refs = match count {
        0 => "aucune référence".to_owned(),
        1 => "1 référence mise à jour".to_owned(),
        n => format!("{n} références mises à jour"),
    };
    st.status.set_text(&match new {
        Some(new) => format!("{old} renommé en {new} · {refs} · Ctrl+S pour enregistrer"),
        None => format!("{old} supprimé · {refs} · Ctrl+S pour enregistrer"),
    });
}

/// Fenêtre de renommage (`delete` faux) ou de suppression d’une ressource.
pub fn dialog(st: &Rc<Studio>, from: &impl IsA<gtk::Widget>, k: &'static str, name: &str, delete: bool) {
    let file = format!("{name}.{}", extension(k));
    let window = gtk::Window::builder()
        .title(if delete { format!("Supprimer {file}") } else { format!("Renommer {file}") })
        .modal(true)
        .default_width(520)
        .build();
    if let Some(root) = from.root().and_downcast::<gtk::Window>() {
        window.set_transient_for(Some(&root));
    }
    let body = col(8);
    body.set_margin_top(14);
    body.set_margin_bottom(14);
    body.set_margin_start(14);
    body.set_margin_end(14);
    let used = usages::of(&st.data.borrow(), k, name).len();
    let input = row(6);
    let entry = gtk::Entry::builder().text(name).hexpand(true).build();
    let choices = usages::replacements(&st.data.borrow(), k, name);
    let strings: Vec<&str> = choices.iter().map(String::as_str).collect();
    let pick = gtk::DropDown::from_strings(&strings);
    pick.set_hexpand(true);
    if delete {
        if used == 0 {
            body.append(&label("Aucun usage : la ressource peut partir sans rien casser.", "muted"));
        } else if choices.is_empty() {
            body.append(&label(
                &format!(
                    "{name} sert {used} fois et aucune autre ressource de ce type{} ne peut la remplacer.",
                    if k == "sprite" { " et de cette taille" } else { "" }
                ),
                "error",
            ));
        } else {
            body.append(&label(&format!("{name} sert {used} fois. Remplacer chaque usage par :"), "body"));
            input.append(&pick);
            body.append(&input);
        }
    } else {
        body.append(&label("Nouveau nom · minuscules, chiffres et _, 24 caractères au plus", "muted"));
        input.append(&entry);
        body.append(&input);
    }
    let error = label("", "error");
    error.set_wrap(true);
    error.set_xalign(0.);
    body.append(&error);
    let preview = label("", "body");
    preview.set_wrap(true);
    preview.set_xalign(0.);
    preview.set_yalign(0.);
    preview.set_selectable(true);
    body.append(
        &gtk::ScrolledWindow::builder()
            .child(&preview)
            .min_content_height(140)
            .max_content_height(300)
            .propagate_natural_height(true)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .build(),
    );
    let buttons = row(6);
    buttons.set_halign(gtk::Align::End);
    let cancel = gtk::Button::with_label("Annuler");
    let confirm = gtk::Button::with_label(if delete { "Supprimer" } else { "Renommer" });
    confirm.add_css_class(if delete { "destructive-action" } else { "suggested-action" });
    buttons.append(&cancel);
    buttons.append(&confirm);
    body.append(&buttons);
    window.set_child(Some(&body));

    let plan: Rc<RefCell<Option<usages::Plan>>> = Rc::default();
    let compute = {
        let st = st.clone();
        let name = name.to_owned();
        let (entry, pick, error, preview, confirm, plan) =
            (entry.clone(), pick.clone(), error.clone(), preview.clone(), confirm.clone(), plan.clone());
        move || {
            let p = st.data.borrow();
            let result = if delete {
                let by = (used > 0)
                    .then(|| pick.selected_item().and_downcast::<gtk::StringObject>())
                    .flatten()
                    .map(|o| o.string().to_string());
                usages::remove(&p, k, &name, by.as_deref())
            } else {
                usages::rename(&p, k, &name, entry.text().trim())
            };
            match &result {
                Ok(next) => {
                    error.set_text("");
                    preview.set_text(&if next.lines.is_empty() {
                        "Aucune référence à modifier.".to_owned()
                    } else {
                        let reopen = if next.touched.is_empty() {
                            String::new()
                        } else {
                            format!(
                                "\n\nOnglets rouverts, historique d’annulation remis à zéro : {}",
                                next.touched.iter().cloned().collect::<Vec<_>>().join(", ")
                            )
                        };
                        format!("{} référence(s) :\n• {}{reopen}", next.lines.len(), next.lines.join("\n• "))
                    });
                }
                Err(e) => {
                    error.set_text(if !delete && entry.text().trim() == name { "" } else { e.as_str() });
                    preview.set_text("");
                }
            }
            confirm.set_sensitive(result.is_ok());
            *plan.borrow_mut() = result.ok();
        }
    };
    let compute = Rc::new(compute);
    compute();
    let c = compute.clone();
    entry.connect_changed(move |_| c());
    let c = compute.clone();
    pick.connect_selected_notify(move |_| c());
    let w = window.clone();
    cancel.connect_clicked(move |_| w.close());
    let go = {
        let st = st.clone();
        let name = name.to_owned();
        let (entry, window) = (entry.clone(), window.clone());
        move || {
            let Some(next) = plan.borrow_mut().take() else { return };
            window.close();
            let new = entry.text().trim().to_owned();
            apply(&st, k, &name, (!delete).then_some(new.as_str()), next);
        }
    };
    let go = Rc::new(go);
    let g = go.clone();
    confirm.connect_clicked(move |_| g());
    entry.connect_activate(move |_| go());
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
    if !delete {
        entry.grab_focus();
        entry.select_region(0, -1);
    }
}

/// Choisir une planche PNG puis ouvrir la fenêtre de découpage.
pub fn import_sheet(st: &Rc<Studio>, from: &impl IsA<gtk::Widget>) {
    let parent = from.root().and_downcast::<gtk::Window>();
    let dialog = gtk::FileChooserNative::new(
        Some("Importer une planche PNG"),
        parent.as_ref(),
        gtk::FileChooserAction::Open,
        None,
        None,
    );
    let filter = gtk::FileFilter::new();
    filter.set_name(Some("Images PNG"));
    filter.add_mime_type("image/png");
    filter.add_pattern("*.png");
    filter.add_pattern("*.PNG");
    dialog.add_filter(&filter);
    let st = st.clone();
    dialog.connect_response(move |d, r| {
        if r == gtk::ResponseType::Accept {
            if let Some(path) = d.file().and_then(|f| f.path()) {
                match sheet::read(&path) {
                    Ok(img) => {
                        let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                        sheet_window(&st, parent.as_ref(), img, &sheet::base_name(&stem));
                    }
                    Err(e) => st.status.set_text(&e),
                }
            }
        }
        d.destroy();
    });
    dialog.show();
}

struct Cutting {
    grid: sheet::Grid,
    cells: Vec<sheet::Cell>,
    excluded: std::collections::HashSet<(usize, usize)>,
    error: Option<String>,
}

impl Cutting {
    fn kept(&self) -> Vec<&sheet::Cell> {
        self.cells
            .iter()
            .filter(|c| !c.empty && !self.excluded.contains(&(c.col, c.row)))
            .collect()
    }
}

/// Planche en surface Cairo, alpha prémultiplié.
fn surface(img: &sheet::Rgba) -> Option<gtk::cairo::ImageSurface> {
    let mut s = gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, img.w as i32, img.h as i32).ok()?;
    let stride = s.stride() as usize;
    {
        let mut data = s.data().ok()?;
        for y in 0..img.h {
            for x in 0..img.w {
                let [r, g, b, a] = img.at(x, y);
                let m = |c: u8| (c as u32 * a as u32 / 255) as u32;
                let argb = (a as u32) << 24 | m(r) << 16 | m(g) << 8 | m(b);
                data[y * stride + x * 4..y * stride + x * 4 + 4].copy_from_slice(&argb.to_ne_bytes());
            }
        }
    }
    s.mark_dirty();
    Some(s)
}

fn sheet_window(st: &Rc<Studio>, parent: Option<&gtk::Window>, img: sheet::Rgba, base: &str) {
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
        "Cliquer une case pour l’exclure ou la reprendre · les cases vides sont ignorées",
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
    let picture = surface(&img);
    let state = Rc::new(RefCell::new(Cutting { grid, cells: vec![], excluded: Default::default(), error: None }));
    // Échelle et décalage de l’aperçu, partagés entre dessin et clic.
    let fit = {
        let img = img.clone();
        move |w: i32, h: i32| {
            let s = (w as f64 / img.w as f64).min(h as f64 / img.h as f64).min(8.);
            let s = if s >= 1. { s.floor() } else { s };
            (s, (w as f64 - img.w as f64 * s) / 2., (h as f64 - img.h as f64 * s) / 2.)
        }
    };
    let fit = Rc::new(fit);
    {
        let (state, fit, img) = (state.clone(), fit.clone(), img.clone());
        area.set_draw_func(move |area, c, w, h| {
            let palette = theme::Palette::from(area);
            let (s, ox, oy) = fit(w, h);
            c.save().ok();
            c.translate(ox, oy);
            c.scale(s, s);
            // Damier sous la transparence.
            for y in (0..img.h).step_by(8) {
                for x in (0..img.w).step_by(8) {
                    editor::color(c, if (x / 8 + y / 8) % 2 == 0 { 0x2a2d3a } else { 0x343849 });
                    c.rectangle(x as f64, y as f64, 8., 8.);
                    let _ = c.fill();
                }
            }
            if let Some(p) = &picture {
                let _ = c.set_source_surface(p, 0., 0.);
                c.source().set_filter(gtk::cairo::Filter::Nearest);
                let _ = c.paint();
            }
            c.restore().ok();
            let st = state.borrow();
            let g = st.grid;
            let mut index = 0;
            c.set_font_size(11.);
            for cell in &st.cells {
                let (x, y) = g.origin(cell.col, cell.row);
                let (x, y) = (ox + x as f64 * s, oy + y as f64 * s);
                let (w, h) = (g.w as f64 * s, g.h as f64 * s);
                if cell.empty {
                    c.set_source_rgba(0., 0., 0., 0.45);
                    c.rectangle(x, y, w, h);
                    let _ = c.fill();
                    continue;
                }
                if st.excluded.contains(&(cell.col, cell.row)) {
                    c.set_source_rgba(0.9, 0.2, 0.3, 0.35);
                    c.rectangle(x, y, w, h);
                    let _ = c.fill();
                    c.set_source_rgba(0.95, 0.3, 0.4, 0.9);
                    c.move_to(x, y);
                    c.line_to(x + w, y + h);
                    c.move_to(x + w, y);
                    c.line_to(x, y + h);
                    let _ = c.stroke();
                    continue;
                }
                index += 1;
                editor::color(c, theme::rgb(palette.accent));
                c.set_line_width(1.5);
                c.rectangle(x + 0.75, y + 0.75, w - 1.5, h - 1.5);
                let _ = c.stroke();
                if w >= 18. {
                    c.move_to(x + 3., y + 12.);
                    let _ = c.show_text(&index.to_string());
                }
            }
        });
    }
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
                s.grid = sheet::Grid { w: v(&cw), h: v(&ch), x: v(&mx), y: v(&my), gap_x: v(&gx), gap_y: v(&gy) };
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
                    if list.len() > 1 { format!(" … {}", list[list.len() - 1]) } else { String::new() },
                ),
            };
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
        click.connect_pressed(move |_, _, px, py| {
            let (s, ox, oy) = fit(a.width(), a.height());
            let (sx, sy) = ((px - ox) / s, (py - oy) / s);
            let mut st = state.borrow_mut();
            let g = st.grid;
            let hit = st.cells.iter().find(|c| {
                let (x, y) = g.origin(c.col, c.row);
                !c.empty && sx >= x as f64 && sy >= y as f64 && sx < (x + g.w) as f64 && sy < (y + g.h) as f64
            });
            if let Some(key) = hit.map(|c| (c.col, c.row)) {
                if !st.excluded.remove(&key) {
                    st.excluded.insert(key);
                }
                drop(st);
                update(false);
            }
        });
        area.add_controller(click);
    }
    let w = window.clone();
    cancel.connect_clicked(move |_| w.close());
    {
        let (st, state, window, name, tidy) = (st.clone(), state.clone(), window.clone(), name.clone(), tidy.clone());
        confirm.connect_clicked(move |_| {
            let base = name.text().trim().to_owned();
            let folder = if tidy.is_active() { format!("Planches/{base}") } else { String::new() };
            let cutting = state.borrow();
            let result = sheet::import(&mut st.data.borrow_mut(), &base, &cutting.kept(), &folder);
            match result {
                Ok(list) => {
                    window.close();
                    st.dirty();
                    st.refresh();
                    st.status.set_text(&format!(
                        "{} sprite(s) importé(s) · {} … {} · Ctrl+S pour enregistrer",
                        list.len(),
                        list[0],
                        list[list.len() - 1]
                    ));
                    st.open("sprite", &list[0]);
                }
                Err(e) => st.status.set_text(&e),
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
