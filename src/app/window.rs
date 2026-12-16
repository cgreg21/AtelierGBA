use super::*;
pub(crate) fn ui(app: &gtk::Application, p: Value, project_name: &str) {
    sourceview5::init();
    let provider = gtk::CssProvider::new();
    provider.load_from_data(include_str!("../theme.css"));
    gtk::style_context_add_provider_for_display(
        &gdk::Display::default().unwrap(),
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title(format!("Atelier GBA — {project_name}"))
        .default_width(1230)
        .default_height(770)
        .build();
    let st = Rc::new(Studio {
        style: syntax::Style::new(),
        dock: std::cell::OnceCell::new(),
        problems: std::cell::OnceCell::new(),
        node_stack: gtk::Stack::builder().hhomogeneous(false).vhomogeneous(false).build(),
        inspector: gtk::Stack::builder().hhomogeneous(false).vhomogeneous(false).build(),
        animation: gtk::Stack::builder().hhomogeneous(false).vhomogeneous(false).build(),
        focus: RefCell::new(Default::default()),
        saved: RefCell::new(p.clone()),
        data: RefCell::new(p),
        tabs: gtk::Notebook::builder()
            .scrollable(true)
            .hexpand(true)
            .vexpand(true)
            .build(),
        tree: col(1),
        search: gtk::SearchEntry::builder()
            .placeholder_text("Rechercher · nom ou dossier")
            .build(),
        folded: RefCell::default(),
        by_folder: Cell::new(false),
        order: Cell::new(0),
        hidden_kinds: RefCell::default(),
        unused_only: Cell::new(false),
        status: label("Prêt", "muted"),
        position: label("1 : 1", "muted"),
        scripts: RefCell::default(),
        jump: gtk::Button::new(),
        output: gtk::TextView::builder()
            .editable(false)
            .monospace(true)
            .cursor_visible(false)
            .left_margin(16)
            .top_margin(8)
            .build(),
        screen: gtk::DrawingArea::new(),
        diagnostic: RefCell::new(None),
        breakpoints: RefCell::default(),
        emu: RefCell::new(None),
        playing: Cell::new(false),
        current_rom: Cell::new(Target::Game),
        run: icon("media-playback-start-symbolic", "Compiler et jouer  ·  F5"),
        export: icon("document-save-as-symbolic", "Exporter les sources Butano"),
        pause: icon("media-playback-start-symbolic", "Lire / Pause"),
        bottom: col(0),
        right: col(0),
        revision: Cell::new(0),
        modified: Cell::new(false),
        badge: label("", "muted"),
        viewed: RefCell::default(),
        project_undo: RefCell::default(),
        project_redo: RefCell::default(),
    });
    let weak = Rc::downgrade(&st);
    let refresh = move |_: &gtk::Settings| {
        let weak = weak.clone();
        glib::idle_add_local_once(move || {
            if let Some(st) = weak.upgrade() {
                for view in st.scripts.borrow().values().filter_map(|v| v.upgrade()) {
                    st.style.apply(&view);
                }
            }
        });
    };
    window.settings().connect_gtk_theme_name_notify(refresh.clone());
    window
        .settings()
        .connect_gtk_application_prefer_dark_theme_notify(refresh);
    window.add_css_class("atelier-glass");
    let head = gtk::HeaderBar::new();
    head.set_show_title_buttons(true);
    let logo = label(" AG ", "logo");
    head.pack_start(&logo);
    let brand = label("Atelier GBA", "strong");
    head.pack_start(&brand);
    head.pack_start(&library::menu(&st, project_name));
    let quick = icon(
        "system-search-symbolic",
        "Commandes · Ctrl+Maj+P     Ressources · Ctrl+P",
    );
    let (studio, owner) = (st.clone(), window.downgrade());
    quick.connect_clicked(move |_| {
        if let Some(win) = owner.upgrade() {
            palette::show(&studio, &win, true)
        }
    });
    head.pack_start(&quick);
    head.pack_start(&st.badge);
    head.set_title_widget(Some(&row(0)));
    let save = icon("document-save-symbolic", "Enregistrer  ·  Ctrl+S");
    st.run.add_css_class("run");
    // Lecture à la manière de Godot : projet, scène éditée, arrêt, puis le menu Lancer.
    let play_scene = icon("video-x-generic-symbolic", "Essayer la scène éditée · F6");
    play_scene.add_css_class("run-scene");
    let s = st.clone();
    play_scene.connect_clicked(move |_| s.compile_scene(true, true));
    let halt = icon("media-playback-stop-symbolic", "Arrêter le jeu");
    let s = st.clone();
    halt.connect_clicked(move |_| s.halt());
    head.pack_end(&launch::menu(&st));
    head.pack_end(&halt);
    head.pack_end(&play_scene);
    head.pack_end(&st.run);
    let config = gtk::MenuButton::builder().label("Outils…").build();
    let popover = gtk::Popover::new();
    let detail = label("Vérification en cours…", "hint");
    let preferences = col(8);
    preferences.append(&detail);
    preferences.append(&theme::glass_switch());
    let options = gtk::Button::with_label("Options de l’EDI…   Ctrl+,");
    let parent = window.downgrade();
    let studio = Rc::downgrade(&st);
    let menu = popover.downgrade();
    options.connect_clicked(move |_| {
        if let Some(p) = menu.upgrade() {
            p.popdown();
        }
        if let (Some(st), Some(win)) = (studio.upgrade(), parent.upgrade()) {
            syntax::preferences(&st, &win);
        }
    });
    preferences.append(&options);
    popover.set_child(Some(&preferences));
    config.set_popover(Some(&popover));
    let button = config.clone();
    let mut check = Some(std::thread::spawn(environment::check));
    glib::timeout_add_local(Duration::from_millis(150), move || {
        if !check.as_ref().unwrap().is_finished() {
            return glib::ControlFlow::Continue;
        }
        let (ok, text) = check
            .take()
            .unwrap()
            .join()
            .unwrap_or_else(|_| (false, "Vérification interrompue".into()));
        button.set_label(if ok { "Outils ✓" } else { "Outils ⚠" });
        detail.set_text(&text);
        glib::ControlFlow::Break
    });
    head.pack_end(&config);
    let lint = icon("object-select-symbolic", "Valider les scènes et scripts · F4");
    let l = st.clone();
    lint.connect_clicked(move |_| l.lint());
    head.pack_end(&lint);
    let publish = icon("package-x-generic-symbolic", "Exporter la ROM de distribution · F8");
    let s = st.clone();
    publish.connect_clicked(move |_| s.compile_mode(true, Target::Release));
    head.pack_end(&publish);
    head.pack_end(&st.export);
    head.pack_end(&save);
    window.set_titlebar(Some(&head));
    let s = st.clone();
    save.connect_clicked(move |_| {
        s.save();
    });
    let s = st.clone();
    st.run.connect_clicked(move |_| s.compile(true));
    let s = st.clone();
    st.export.connect_clicked(move |_| s.compile(false));
    let root = col(0);
    window.set_child(Some(&root));
    let body = row(0);
    body.set_vexpand(true);
    root.append(&body);
    let rail = col(7);
    rail.add_css_class("rail");
    body.append(
        &gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&rail)
            .build(),
    );
    let (project, start) = install_panels(st.clone(), project_name);
    let docks = dock::Dock::install(
        &window,
        &rail,
        &body,
        [
            project.upcast(),
            st.node_stack.clone().upcast(),
            st.tabs.clone().upcast(),
            st.inspector.clone().upcast(),
            st.right.clone().upcast(),
            st.bottom.clone().upcast(),
            st.animation.clone().upcast(),
        ],
        &st.status,
    );
    let _ = st.dock.set(docks.clone());
    plugins::install(&st, &rail, &window);
    docks.scene(!start.is_empty());
    let badge = st.badge.clone();
    window.add_tick_callback(move |w, _| {
        let wide = w.width() > 890;
        brand.set_visible(wide);
        config.set_visible(wide);
        play_scene.set_visible(wide);
        halt.set_visible(wide);
        badge.set_visible(wide);
        glib::ControlFlow::Continue
    });
    let footer = row(18);
    footer.add_css_class("footer");
    root.append(&footer);
    st.status.set_ellipsize(gtk::pango::EllipsizeMode::End);
    st.status.set_hexpand(true);
    footer.append(&st.status);
    footer.append(&st.position);
    footer.append(&label("LF      UTF-8      Rust  /  GTK4", "muted"));
    let keys = gtk::EventControllerKey::new();
    let s = st.clone();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let parent = window.downgrade();
    keys.connect_key_pressed(move |_, k, _, mods| {
        if matches!(k, gdk::Key::P | gdk::Key::p) && mods.contains(gdk::ModifierType::CONTROL_MASK) {
            if let Some(win) = parent.upgrade() {
                palette::show(&s, &win, mods.contains(gdk::ModifierType::SHIFT_MASK));
            }
        } else if matches!(k, gdk::Key::a | gdk::Key::A)
            && mods.contains(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK)
        {
            world::create_node(&s);
        } else if k == gdk::Key::comma && mods.contains(gdk::ModifierType::CONTROL_MASK) {
            if let Some(win) = parent.upgrade() {
                syntax::preferences(&s, &win);
            }
        } else if k == gdk::Key::Escape && mods.contains(gdk::ModifierType::CONTROL_MASK) && launch::running() {
            project::cancel_build();
            s.status.set_text("Annulation de la compilation…");
        } else if k == gdk::Key::F1 && mods.contains(gdk::ModifierType::CONTROL_MASK) {
            s.main_screen(false)
        } else if k == gdk::Key::F3 && mods.contains(gdk::ModifierType::CONTROL_MASK) {
            s.main_screen(true)
        } else if k == gdk::Key::F11 {
            docks.focus_mode()
        } else if k == gdk::Key::F4 {
            s.lint()
        } else if k == gdk::Key::F8 {
            s.compile_mode(true, Target::Release)
        } else if k == gdk::Key::F7 {
            s.compile_mode(true, Target::Debug)
        } else if k == gdk::Key::F6 {
            s.compile_scene(true, true)
        } else if k == gdk::Key::F5 {
            s.compile(true)
        } else if matches!(k, gdk::Key::z | gdk::Key::Z)
            && mods.contains(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK)
        {
            resources::restore(&s, mods.contains(gdk::ModifierType::SHIFT_MASK));
        } else if mods.contains(gdk::ModifierType::CONTROL_MASK) && k == gdk::Key::s {
            s.save();
        } else {
            return glib::Propagation::Proceed;
        }
        glib::Propagation::Stop
    });
    window.add_controller(keys);
    let s = st.clone();
    window.connect_close_request(move |_| {
        if s.modified.get() && !s.save() {
            return glib::Propagation::Stop;
        }
        if let Some(d) = s.dock.get() {
            d.shutdown()
        }
        s.emu.borrow_mut().take();
        glib::Propagation::Proceed
    });
    window.present();
    let weak = Rc::downgrade(&st);
    let mut last = None;
    glib::timeout_add_local(Duration::from_secs(30), move || {
        let Some(s) = weak.upgrade() else {
            return glib::ControlFlow::Break;
        };
        let revision = s.revision.get();
        if s.modified.get() && last != Some(revision) {
            match recovery::snapshot(std::path::Path::new("."), &s.data.borrow()) {
                Ok(()) => last = Some(revision),
                Err(e) => s.status.set_text(&format!("Copie de secours impossible · {e}")),
            }
        }
        glib::ControlFlow::Continue
    });
    if recovery::latest(std::path::Path::new(".")).is_ok() {
        let prompt = gtk::MessageDialog::builder()
            .transient_for(&window)
            .modal(true)
            .text("Une copie automatique a été retrouvée")
            .secondary_text("Ouvrir cette copie dans un nouveau projet ? Le projet courant reste intact.")
            .build();
        prompt.add_button("Plus tard", gtk::ResponseType::Cancel);
        prompt.add_button("Ouvrir une copie", gtk::ResponseType::Accept);
        let s = st.clone();
        prompt.connect_response(move |dialog, response| {
            if response == gtk::ResponseType::Accept {
                if let Err(e) = library::rescue() {
                    s.message(&e.to_string());
                }
            }
            dialog.close();
        });
        prompt.present();
    }
    if std::env::var_os("ATELIER_TEST").is_some() {
        for index in 0..st.tabs.n_pages() {
            st.tabs.set_current_page(Some(index));
        }
        let initial = st.tabs.current_page();
        for (k, _, _) in GROUPS {
            let n = st.data.borrow()[k].as_object().unwrap().keys().next().cloned();
            if let Some(n) = n {
                st.open(k, &n)
            }
        }
        st.tabs.set_current_page(initial);
        st.play();
        let app = app.clone();
        glib::timeout_add_local_once(Duration::from_secs(5), move || {
            st.emu.borrow_mut().take();
            app.quit()
        });
    }
}
