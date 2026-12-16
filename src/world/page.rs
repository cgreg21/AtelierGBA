use super::*;
pub fn page(st: &Rc<Studio>, name: &str) -> gtk::Box {
    let panel = col(5);
    let main = row(8);
    panel.append(&main);
    let sidebar = col(3);
    sidebar.set_size_request(155, -1);
    st.node_stack.add_named(&sidebar, Some(name));
    // Barre de Godot : créer, instancier, filtrer, attacher un script ; en dessous,
    // le graphe des scènes, la duplication et l’historique.
    let bar = row(4);
    let add = icon("list-add-symbolic", "Créer un nœud enfant · Ctrl+Maj+A");
    bar.append(&add);
    sidebar.append(&bar);
    let tools = row(4);
    let tree_keys = gtk::EventControllerKey::new();
    // Capture : le défilement de l’arbre garde sinon Ctrl+↑/↓ pour lui.
    tree_keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    sidebar.add_controller(tree_keys.clone());
    sidebar.append(&tools);
    let root = scene::order(&st.data.borrow()["scene"][name]).unwrap()[0].clone();
    let inspector = inspector::Inspector::new();
    let w = Rc::new(World {
        tiles: tiles::Tiles::default(),
        linked: RefCell::new(None),
        revision: Cell::new(u64::MAX),
        inner: RefCell::new(None),
        view: Cell::default(),
        fit: gtk::Button::with_label("100 %"),
        pan_mode: Cell::new(false),
        marquee: Cell::new(None),
        others: RefCell::new(vec![]),
        hits: RefCell::new(vec![]),
        grid: Cell::new(1),
        filter: gtk::SearchEntry::builder().placeholder_text("Filtrer…").build(),
        folded: RefCell::new(HashSet::new()),
        duplicate: icon("edit-copy-symbolic", "Dupliquer la branche"),
        attach: icon("document-new-symbolic", "Attacher un nouveau script au nœud"),
        link_menu: RefCell::new(None),
        history: tools::History::new(st, "scene", name),
        st: st.clone(),
        name: name.into(),
        selected: RefCell::new(root),
        tree: col(1),
        props: inspector.body.clone(),
        inspector,
        node_dock: col(6),
        tool: Cell::new(gizmo::SELECT),
        snap: gizmo::Snap::default(),
        node_tab: RefCell::new(None),
        groups_page: Cell::new(false),
        brush: RefCell::new(
            st.data.borrow()["sprite"]
                .as_object()
                .unwrap()
                .keys()
                .next()
                .cloned()
                .unwrap_or_default(),
        ),
        solid: Cell::new(0),
        frame: Cell::new(0),
        anim: col(2),
        timeline: Default::default(),
        vertical: gtk::Scale::with_range(Vertical, 0., 160., 1.),
        scroll: gtk::Scale::with_range(Horizontal, 0., 240., 1.),
        canvas: gtk::DrawingArea::builder()
            .content_width(240)
            .content_height(150)
            .vexpand(true)
            .hexpand(true)
            .build(),
    });
    OPEN.with(|o| o.borrow_mut().insert(name.to_owned(), Rc::downgrade(&w)));
    let a = w.clone();
    let t = w.clone();
    tree_keys.connect_key_pressed(move |c, k, _, m| {
        if t.tree_key(&c.widget().unwrap(), k, m) {
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    w.links(&bar, &tools);
    w.filter.set_hexpand(true);
    bar.append(&w.filter);
    bar.append(&w.attach);
    let b = w.clone();
    w.attach.connect_clicked(move |_| b.attach_script());
    tools.append(&grow());
    w.filter.connect_search_changed(move |_| a.refresh());
    tools.append(&w.duplicate);
    let a = w.clone();
    w.duplicate.connect_clicked(move |_| {
        let result = duplicate(&a.st.data.borrow()["scene"][&a.name], &a.selected.borrow());
        match result {
            Err(e) => a.st.status.set_text(&e),
            Ok((nodes, id)) => {
                let mut candidate = a.st.data.borrow().clone();
                candidate["scene"][&a.name] = nodes.clone();
                if let Err(e) = instances::check(&candidate, &a.name) {
                    a.st.status.set_text(&e);
                    return;
                }
                a.history.checkpoint();
                a.st.data.borrow_mut()["scene"][&a.name] = nodes;
                a.filter.set_text("");
                a.st.dirty();
                a.choose(&id);
                a.st.status.set_text(&format!("Branche dupliquée · {id}"));
                if std::env::var_os("ATELIER_SCENE_TEST").is_some() {
                    eprintln!("copie {id}");
                }
            }
        }
    });
    let a = w.clone();
    w.history.buttons(&tools, move || {
        let p = a.st.data.borrow();
        let nodes = &p["scene"][&a.name];
        if nodes[&*a.selected.borrow()].is_null() {
            a.selected.replace(order(nodes).unwrap()[0].clone());
        }
        a.refresh()
    });
    w.tree.set_margin_end(16);
    sidebar.append(&gtk::ScrolledWindow::builder().vexpand(true).child(&w.tree).build());
    let preview = col(5);
    preview.set_hexpand(true);
    main.append(&preview);
    let top = row(6);
    // Barre de la vue 2D de Godot : Sélection, Déplacer, Tourner, Échelle et Vue,
    // puis zoom − 100 % +.
    let select = gtk::ToggleButton::builder()
        .label("↖")
        .tooltip_text("Mode sélection · Q · cliquer pour choisir, glisser pour déplacer ou encadrer")
        .active(true)
        .build();
    let mover = gtk::ToggleButton::builder()
        .label("✥")
        .tooltip_text("Mode déplacement · W · glisser n’importe où déplace la sélection")
        .group(&select)
        .build();
    let rotate = gtk::ToggleButton::builder()
        .label("⟳")
        .tooltip_text("Mode rotation · E · glisser autour du sprite · Maj sans aimantation")
        .group(&select)
        .build();
    let scaler = gtk::ToggleButton::builder()
        .label("⤡")
        .tooltip_text("Mode échelle · S · glisser pour agrandir ou réduire · Ctrl par axe · Maj sans aimantation")
        .group(&select)
        .build();
    let hand = gtk::ToggleButton::builder()
        .label("✋")
        .tooltip_text("Mode vue · G · glisser pour déplacer la vue")
        .group(&select)
        .build();
    let modes = row(0);
    modes.add_css_class("linked");
    for (b, tool) in [
        (&select, gizmo::SELECT),
        (&mover, gizmo::MOVE),
        (&rotate, gizmo::ROTATE),
        (&scaler, gizmo::SCALE),
    ] {
        modes.append(b);
        let a = w.clone();
        b.connect_toggled(move |b| {
            if b.is_active() {
                a.tool.set(tool);
                a.canvas.queue_draw();
            }
        });
    }
    modes.append(&hand);
    top.append(&modes);
    let a = w.clone();
    hand.connect_toggled(move |b| {
        a.pan_mode.set(b.is_active());
        a.canvas.set_cursor_from_name(b.is_active().then_some("grab"));
    });
    let zoom = row(0);
    zoom.add_css_class("linked");
    let out = icon("zoom-out-symbolic", "Dézoomer · molette");
    let into = icon("zoom-in-symbolic", "Zoomer · molette");
    zoom.append(&out);
    zoom.append(&w.fit);
    zoom.append(&into);
    top.append(&zoom);
    let a = w.clone();
    out.connect_clicked(move |_| a.zoom_by(0.8));
    let a = w.clone();
    into.connect_clicked(move |_| a.zoom_by(1.25));
    w.canvas.set_focusable(true);
    let keys = gtk::EventControllerKey::new();
    let (s, h) = (select.clone(), hand.clone());
    let (mv, ro, sc) = (mover.clone(), rotate.clone(), scaler.clone());
    let a = w.clone();
    keys.connect_key_pressed(move |c, k, _, m| {
        if a.tree_key(&c.widget().unwrap(), k, m) {
            return glib::Propagation::Stop;
        }
        if m.intersects(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK) {
            return glib::Propagation::Proceed;
        }
        match k.to_lower() {
            gdk::Key::q => s.set_active(true),
            gdk::Key::w => mv.set_active(true),
            gdk::Key::e => ro.set_active(true),
            gdk::Key::s => sc.set_active(true),
            gdk::Key::g => h.set_active(true),
            gdk::Key::f => {
                a.focus_selected();
            }
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    });
    w.canvas.add_controller(keys);
    top.append(&grow());
    let grid = gtk::ComboBoxText::new();
    for (id, name) in [("1", "Libre"), ("4", "4 px"), ("8", "8 px"), ("16", "16 px")] {
        grid.append(Some(id), name);
    }
    grid.set_active(Some(0));
    grid.set_tooltip_text(Some("Aimantation de la position locale à la grille"));
    let a = w.clone();
    grid.connect_changed(move |b| {
        if let Some(id) = b.active_id() {
            a.grid.set(id.parse().unwrap());
            a.canvas.queue_draw();
        }
    });
    let collisions = gtk::ToggleButton::builder()
        .label("◇")
        .tooltip_text("Afficher les collisions")
        .build();
    let a = w.clone();
    collisions.connect_toggled(move |b| a.tiles.collisions.set(b.is_active()));
    top.append(&collisions);
    top.append(&grid);
    top.append(&w.snap_menu());
    let locate = icon("find-location-symbolic", "Cadrer la caméra · écran GBA à 100 %");
    let a = w.clone();
    locate.connect_clicked(move |_| {
        a.center(None);
        a.frame_camera();
    });
    top.append(&locate);
    let start = gtk::Button::with_label("Scène initiale");
    top.append(&start);
    preview.append(&top);
    let a = w.clone();
    start.connect_clicked(move |_| {
        a.st.data.borrow_mut()["start"] = Value::from(a.name.clone());
        a.st.dirty();
        a.st.status.set_text(&format!("Scène initiale · {}", a.name));
    });
    let a = w.clone();
    w.canvas.set_draw_func(move |_, c, x, y| a.draw(c, x, y));
    let viewport = row(2);
    viewport.append(&w.canvas);
    w.vertical.set_draw_value(false);
    viewport.append(&w.vertical);
    preview.append(&viewport);
    let canvas = w.canvas.clone();
    w.vertical.connect_value_changed(move |_| canvas.queue_draw());
    w.scroll.set_draw_value(false);
    w.scroll.set_tooltip_text(Some("Déplacer la vue dans le niveau"));
    let canvas = w.canvas.clone();
    w.scroll.connect_value_changed(move |_| canvas.queue_draw());
    preview.append(&w.scroll);
    st.inspector.add_named(&w.node_tabs(), Some(name));
    st.animation.add_named(
        &gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&w.anim)
            .build(),
        Some(name),
    );
    let a = w.clone();
    add.connect_clicked(move |_| {
        a.create_dialog();
    });
    w.wire_view();
    let a = w.clone();
    panel.connect_map(move |_| a.refresh());
    let weak = Rc::downgrade(&w);
    w.canvas.add_tick_callback(move |area, _| {
        if let Some(a) = weak.upgrade() {
            a.frame.set(a.frame.get().wrapping_add(1));
            area.queue_draw();
            glib::ControlFlow::Continue
        } else {
            glib::ControlFlow::Break
        }
    });
    if std::env::var_os("ATELIER_TEST").is_some() {
        let names = order(&st.data.borrow()["scene"][name]).unwrap();
        for n in names.iter().rev() {
            w.choose(n);
        }
    }
    w.refresh();
    w.center(None);
    if std::env::var("ATELIER_SHEET_TEST").is_ok_and(|s| s == name)
        && std::env::var_os("ATELIER_DOCK_TEST").is_some()
        && w.st.data.borrow()["tilesets"]["rivage"].is_null()
    {
        let a = w.clone();
        glib::timeout_add_local_once(Duration::from_millis(900), move || {
            if !a.st.data.borrow()["tilesets"]["rivage"].is_null() {
                return;
            }
            a.choose("Terrain");
            resources::sheet_scenario(&a.st);
        });
    }
    if std::env::var("ATELIER_INHERIT_TEST").is_ok_and(|s| s == name)
        && std::env::var_os("ATELIER_DOCK_TEST").is_some()
    {
        let a = w.clone();
        glib::timeout_add_local_once(Duration::from_millis(1200), move || a.inheritance_scenario());
    }
    w.frame_camera();
    if std::env::var("ATELIER_CREATION_TEST").is_ok_and(|s| s == name)
        && std::env::var_os("ATELIER_DOCK_TEST").is_some()
    {
        let a = w.clone();
        glib::timeout_add_local_once(Duration::from_millis(1200), move || a.creation_scenario());
    }
    if std::env::var("ATELIER_INSPECTOR_TEST").is_ok_and(|s| s == name)
        && std::env::var_os("ATELIER_DOCK_TEST").is_some()
    {
        let a = w.clone();
        glib::timeout_add_local_once(Duration::from_millis(1200), move || a.inspector_scenario());
    }
    if let Some(n) = std::env::var("ATELIER_ANIM_TEST")
        .ok()
        .filter(|n| !st.data.borrow()["scene"][name][n].is_null())
    {
        w.choose(&n);
        let a = w.clone();
        glib::timeout_add_local_once(Duration::from_millis(1500), move || {
            a.st.show_panel(dock::ANIM);
            if std::env::var("ATELIER_ANIM_EDIT").is_ok_and(|s| s == a.name) {
                a.animation_scenario();
            }
        });
    }
    panel
}
