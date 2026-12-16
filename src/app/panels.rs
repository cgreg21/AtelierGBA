use super::*;
pub(crate) fn install_panels(st: Rc<Studio>, project_name: &str) -> (gtk::Box, String) {
    let project = col(0);
    project.add_css_class("panel");
    project.set_size_request(155, -1);
    project.append(&label(&format!("   ⌄   {project_name}"), "root"));
    st.search.set_margin_start(6);
    st.search.set_margin_end(6);
    st.search.set_margin_bottom(4);
    st.search.set_tooltip_text(Some(
        "Filtrer les ressources par nom ou par dossier · plusieurs mots s’ajoutent · Échap efface",
    ));
    project.append(&st.search);
    project.append(&files_toolbar(&st));
    st.search.connect_stop_search(|e| e.set_text(""));
    {
        let weak = Rc::downgrade(&st);
        st.search.connect_search_changed(move |_| {
            if let Some(st) = weak.upgrade() {
                st.refresh()
            }
        });
    }
    let files = gtk::ScrolledWindow::builder().child(&st.tree).vexpand(true).build();
    project.append(&files);
    st.refresh();
    emulator(&st);
    let s = st.clone();
    st.tabs.connect_page_removed({
        let s = st.clone();
        move |tabs, page, _| {
            for stack in [&s.node_stack, &s.inspector, &s.animation] {
                if let Some(w) = stack.child_by_name(&page.widget_name()) {
                    stack.remove(&w)
                }
            }
            if tabs.n_pages() == 0 {
                let s = s.clone();
                glib::timeout_add_local_once(Duration::from_millis(1), move || {
                    if s.tabs.n_pages() == 0 {
                        if let Some(d) = s.dock.get() {
                            d.scene(false)
                        }
                    }
                });
            }
        }
    });
    st.tabs.connect_switch_page(move |_, page, _| {
        let state = s.clone();
        glib::timeout_add_local_once(Duration::from_millis(1), move || {
            if let Some(active) = state.tabs.current_page().and_then(|i| state.tabs.nth_page(Some(i))) {
                let n = active.widget_name();
                let scene = state.node_stack.child_by_name(&n).is_some();
                if scene {
                    state.node_stack.set_visible_child_name(&n);
                    state.inspector.set_visible_child_name(&n);
                    state.animation.set_visible_child_name(&n);
                }
                // Comme dans Godot, l’écran Script garde l’arbre et l’inspecteur de la
                // scène éditée, tant que son onglet reste ouvert.
                let last = state.viewed.borrow().0.clone();
                let kept = !last.is_empty() && state.node_stack.child_by_name(&last).is_some();
                if let Some(d) = state.dock.get() {
                    d.scene(scene || kept)
                }
            }
            state.sync_screen();
        });

        let name = page.widget_name();
        let mut group = s.tree.first_child();
        while let Some(g) = group {
            let mut item = g.first_child();
            while let Some(i) = item {
                if i.widget_name() == name {
                    i.add_css_class("selected")
                } else {
                    i.remove_css_class("selected")
                }
                item = i.next_sibling();
            }
            group = g.next_sibling();
        }
        s.position.set_text(if s.data.borrow()["script"][&*name].is_string() {
            "1 : 1"
        } else {
            "Ressource"
        });
    });
    let start = scene::text(&st.data.borrow(), "start").to_string();
    if let Some(n) = st.data.borrow()["script"].as_object().unwrap().keys().next() {
        st.open("script", n)
    }
    if !start.is_empty() {
        st.open("scene", &start)
    }
    let weak = Rc::downgrade(&st);
    st.jump.connect_clicked(move |_| {
        let Some(st) = weak.upgrade() else { return };
        let b = st.output.buffer();
        let msg = b.text(&b.start_iter(), &b.end_iter(), false);
        let Some((name, line)) = refs::diagnostic(&msg) else {
            return;
        };
        reveal(&st, name, line);
    });
    // Une ligne du journal qui cite « script.gbs:12 » ouvre le script à cette ligne.
    let weak = Rc::downgrade(&st);
    let click = gtk::GestureClick::new();
    click.set_propagation_phase(gtk::PropagationPhase::Capture);
    click.connect_released(move |gesture, _, x, y| {
        let Some(st) = weak.upgrade() else { return };
        let Some(view) = gesture.widget().and_downcast::<gtk::TextView>() else {
            return;
        };
        let (bx, by) = view.window_to_buffer_coords(gtk::TextWindowType::Widget, x as i32, y as i32);
        let Some(at) = view.iter_at_location(bx, by) else {
            return;
        };
        let b = view.buffer();
        if b.has_selection() {
            return;
        }
        let mut start = at;
        start.set_line_offset(0);
        let mut end = at;
        if !end.ends_line() {
            end.forward_to_line_end();
        }
        let line = b.text(&start, &end, false);
        if let Some((name, n)) = refs::location(&line) {
            let name = name.to_owned();
            reveal(&st, &name, n);
        }
    });
    st.output.add_controller(click);
    st.jump.set_halign(gtk::Align::Start);
    // Panneau Compilation : « Journal » et « Problèmes ».
    let journal = col(0);
    launch::install_progress(&journal);
    journal.append(&st.jump);
    journal.append(&gtk::ScrolledWindow::builder().child(&st.output).vexpand(true).build());
    let weak = Rc::downgrade(&st);
    let panel = problems::Panel::install(&st, &st.bottom, journal.upcast_ref(), move |problem| {
        let Some(st) = weak.upgrade() else { return };
        if !go(&st, &problem.place) {
            if let Some(p) = st.problems.get() {
                p.show_log()
            }
        }
    });
    let _ = st.problems.set(panel.clone());
    let first = Rc::downgrade(&st);
    glib::idle_add_local_once(move || {
        if let Some(st) = first.upgrade() {
            panel.update(&st.data.borrow(), None);
        }
    });
    st.output.add_css_class("log");
    st.message("Prêt   ·   F5 pour compiler et jouer\n  Butano   /   devkitARM     ·     Sortie   jeu/jeu.gba");
    (project, start)
}
