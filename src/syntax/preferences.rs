use super::*;

impl Style {
    /// Couleurs des catégories et schéma GtkSourceView d’une vue.
    pub fn apply(&self, view: &gtk::TextView) {
        let chosen = self.current();
        let palette = theme::Palette::from(view);
        let system = |tag: &str| -> Option<RGBA> {
            let p = &palette;
            let tint = |c| theme::mix(c, p.fg, 0.38);
            Some(match tag {
                "keyword" | "control" | "declaration" => tint(p.warning),
                "function" | "definition" => tint(p.accent),
                "node" | "builtin" => theme::mix(p.accent, p.fg, 0.58),
                "number" | "constant" => tint(p.success),
                "string" => theme::mix(p.success, p.fg, 0.55),
                "type" => theme::mix(p.warning, p.fg, 0.55),
                "comment" => theme::mix(p.base, p.fg, 0.55),
                _ => return None,
            })
        };
        let table = view.buffer().tag_table();
        for name in TAGS {
            let Some(tag) = table.lookup(name) else { continue };
            let color = match &chosen {
                Some(t) => t.color(name),
                None => system(name),
            };
            tag.set_foreground_rgba(color.as_ref());
            let italic = name == "comment" && chosen.as_ref().is_some_and(|t| t.italic_comments);
            tag.set_style(gtk::pango::Style::Italic);
            tag.set_property("style-set", italic);
            let bold = matches!(name, "keyword" | "control" | "declaration")
                && chosen.as_ref().is_some_and(|t| t.bold_keywords);
            tag.set_weight(700);
            tag.set_property("weight-set", bold);
        }
        if let Ok(source) = view.buffer().downcast::<sourceview5::Buffer>() {
            let id = match &chosen {
                Some(t) => t.scheme_id(),
                None if luminance(&palette.base) < 0.5 => "Adwaita-dark".into(),
                None => "Adwaita".into(),
            };
            if let Some(scheme) = sourceview5::StyleSchemeManager::default().scheme(&id) {
                source.set_style_scheme(Some(&scheme));
            }
        }
    }
}
pub fn preferences(st: &Rc<Studio>, parent: &gtk::ApplicationWindow) {
    let win = gtk::Window::builder()
        .transient_for(parent)
        .modal(true)
        .destroy_with_parent(true)
        .title("Options de l’EDI")
        .default_width(560)
        .default_height(620)
        .build();
    let panel = col(12);
    panel.set_margin_top(18);
    panel.set_margin_bottom(18);
    panel.set_margin_start(18);
    panel.set_margin_end(18);
    win.set_child(Some(&panel));
    panel.append(&label("Éditeur de scripts GBS", "strong"));
    let choices = gtk::DropDown::from_strings(&st.style.names().iter().map(String::as_str).collect::<Vec<_>>());
    choices.set_enable_search(true);
    let initial = st.style.options.borrow().clone();
    let select_current = {
        let (st, choices) = (st.clone(), choices.clone());
        move || {
            let name = st.style.options.borrow().palette.clone();
            let at = st.style.names().iter().position(|n| *n == name).unwrap_or(0);
            choices.set_selected(at as u32);
        }
    };
    select_current();
    let sizes = gtk::StringList::new(&["Système"]);
    for i in 10..=30 {
        sizes.append(&format!("{i} px"));
    }
    let size = gtk::DropDown::new(Some(sizes), gtk::Expression::NONE);
    size.set_selected(initial.size.saturating_sub(9) as u32);
    for (title, choice) in [("Thème de coloration", &choices), ("Taille du texte", &size)] {
        let line = row(8);
        line.append(&label(title, "option-label"));
        line.append(&grow());
        line.append(choice);
        panel.append(&line);
    }
    let preview_view = sourceview5::View::builder()
        .monospace(true)
        .editable(false)
        .left_margin(12)
        .right_margin(12)
        .top_margin(12)
        .bottom_margin(12)
        .pixels_below_lines(4)
        .show_line_numbers(true)
        .highlight_current_line(true)
        .build();
    let preview: gtk::TextView = preview_view.clone().upcast();
    if let Ok(source) = preview.buffer().downcast::<sourceview5::Buffer>() {
        source.set_highlight_syntax(false);
        source.set_highlight_matching_brackets(true);
    }
    st.style.attach(&preview);
    preview.buffer().set_text(SAMPLE);
    highlight(&preview.buffer());
    if let Some(at) = preview.buffer().iter_at_line(8) {
        preview.buffer().place_cursor(&at);
    }
    panel.append(
        &gtk::ScrolledWindow::builder()
            .child(&preview)
            .min_content_height(300)
            .vexpand(true)
            .build(),
    );
    let note = label(
        "Appliqué à tous les scripts. Thèmes personnels : fichiers .json dans le dossier des thèmes, au format de l’exemple qui s’y trouve.",
        "muted",
    );
    note.set_wrap(true);
    note.set_xalign(0.);
    note.set_max_width_chars(60);
    panel.append(&note);
    let actions = row(6);
    let folder = gtk::Button::with_label("Dossier des thèmes");
    let reload = gtk::Button::with_label("Recharger");
    let reset = gtk::Button::with_label("Réglages système");
    let done = gtk::Button::with_label("Fermer");
    actions.append(&folder);
    actions.append(&reload);
    actions.append(&grow());
    actions.append(&reset);
    actions.append(&done);
    panel.append(&actions);
    let weak = win.downgrade();
    done.connect_clicked(move |_| {
        if let Some(w) = weak.upgrade() {
            w.close()
        }
    });
    let a = choices.clone();
    let b = size.clone();
    reset.connect_clicked(move |_| {
        a.set_selected(0);
        b.set_selected(0);
    });
    // Dossier des thèmes, avec un exemple à copier.
    let n = note.clone();
    folder.connect_clicked(move |_| {
        let dir = themes_dir();
        let example = dir.join("exemple.json.txt");
        let written = fs::create_dir_all(&dir).and_then(|_| {
            if example.exists() {
                return Ok(());
            }
            let mut sample: Vec<Theme> = serde_json::from_str(BUILTIN).unwrap_or_default();
            let mut t = sample.remove(0);
            t.name = "Mon thème".into();
            fs::write(&example, serde_json::to_vec_pretty(&t)?)
        });
        let uri = gtk::gio::File::for_path(&dir).uri();
        match written.map_err(|e| e.to_string()).and_then(|_| {
            gtk::gio::AppInfo::launch_default_for_uri(&uri, None::<&gtk::gio::AppLaunchContext>)
                .map_err(|e| e.to_string())
        }) {
            Ok(()) => n.set_text(&format!(
                "Copier exemple.json.txt en un fichier .json, le modifier, puis Recharger · {}",
                dir.display()
            )),
            Err(e) => n.set_text(&format!("Dossier des thèmes inaccessible · {e}")),
        }
    });
    let weak = Rc::downgrade(st);
    let restyle = {
        let preview = preview.clone();
        move |st: &Rc<Studio>| {
            st.style.css();
            st.style.apply(&preview);
            for view in st.scripts.borrow().values().filter_map(|v| v.upgrade()) {
                st.style.apply(&view);
            }
        }
    };
    let (r, choice, n, select) = (restyle.clone(), choices.clone(), note.clone(), select_current.clone());
    reload.connect_clicked(move |_| {
        let Some(st) = weak.upgrade() else { return };
        st.style.reload();
        let names = st.style.names();
        choice.set_model(Some(&gtk::StringList::new(
            &names.iter().map(String::as_str).collect::<Vec<_>>(),
        )));
        select();
        r(&st);
        n.set_text(&format!("{} thèmes disponibles.", names.len() - 1));
    });
    let weak = Rc::downgrade(st);
    let update = move |choice: &gtk::DropDown, is_size: bool| {
        let Some(st) = weak.upgrade() else { return };
        let index = choice.selected() as usize;
        let names = st.style.names();
        let mut o = st.style.options.borrow_mut();
        if is_size {
            o.size = if index == 0 { 0 } else { (index + 9) as u8 };
        } else if let Some(name) = names.get(index) {
            o.palette = name.clone();
        }
        match o.save() {
            Ok(()) => note.set_text("Préférences enregistrées pour tous les projets."),
            Err(e) => note.set_text(&format!("Enregistrement impossible · {e}")),
        }
        drop(o);
        restyle(&st);
    };
    let change = update.clone();
    choices.connect_selected_notify(move |c| change(c, false));
    size.connect_selected_notify(move |c| update(c, true));
    win.present();
}
