use super::*;
#[derive(Clone)]
enum Action {
    Open(&'static str, String),
    Launch(Option<Target>),
    Panel(usize),
    Focus,
    EditingLayout,
    CreateNode,
    Preferences,
    Save,
    Export,
    Cancel,
    Restore(bool),
}
fn matches_query(text: &str, query: &str) -> bool {
    let key = text.to_lowercase();
    query.split_whitespace().all(|word| key.contains(&word.to_lowercase()))
}
pub fn show(st: &Rc<Studio>, parent: &gtk::ApplicationWindow, commands: bool) {
    let win = gtk::Window::builder()
        .transient_for(parent)
        .modal(true)
        .title(if commands {
            "Palette de commandes"
        } else {
            "Ouvrir une ressource"
        })
        .default_height(420)
        .default_width(510)
        .build();
    let body = col(6);
    body.set_margin_start(10);
    body.set_margin_end(10);
    body.set_margin_top(10);
    body.set_margin_bottom(10);
    let search = gtk::Entry::builder()
        .placeholder_text("Rechercher…   ↑ ↓   Entrée   Échap")
        .build();
    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::Single);
    list.set_activate_on_single_click(true);
    let mut entries: Vec<(String, Action)> = vec![];
    if commands {
        for command in &launch::ENTRIES {
            entries.push((
                format!("{}    {}", command.title, command.key),
                Action::Launch(command.target),
            ));
        }
        for (text, action) in [
            ("Enregistrer le projet    Ctrl+S", Action::Save),
            ("Options de l’EDI    Ctrl+,", Action::Preferences),
            ("Mode concentration    F11", Action::Focus),
            ("Créer un nœud enfant    Ctrl+Maj+A", Action::CreateNode),
            ("Disposition Édition 2D · inspecteur à droite", Action::EditingLayout),
            ("Exporter les sources Butano", Action::Export),
            ("Annuler la compilation    Ctrl+Échap", Action::Cancel),
        ] {
            entries.push((text.to_string(), action));
        }
        for (redo, verb, keys) in [(false, "Annuler", "Ctrl+Alt+Z"), (true, "Rétablir", "Ctrl+Alt+Maj+Z")] {
            if let Some(what) = crate::resources::pending(st, redo) {
                entries.push((format!("{verb} {what}    {keys}"), Action::Restore(redo)));
            }
        }
        for (i, name) in dock::TITLES.iter().enumerate() {
            entries.push((format!("Panneau · {name}"), Action::Panel(i)));
        }
    }
    let p = st.data.borrow();
    for (kind, _, ext) in std::iter::once(("scene", "Scènes", "scene")).chain(GROUPS) {
        for name in p[kind].as_object().into_iter().flat_map(|m| m.keys()) {
            let folder = usages::folder(&p, kind, name);
            entries.push((
                format!("{name}.{ext}    {folder}"),
                Action::Open(kind, name.to_string()),
            ));
        }
    }
    drop(p);
    let actions = Rc::new(RefCell::new(Vec::new()));
    let (active, results) = (actions.clone(), list.clone());
    let refresh = move |query: &str| {
        while let Some(child) = results.first_child() {
            results.remove(&child);
        }
        let mut visible = active.borrow_mut();
        visible.clear();
        for (title, action) in entries.iter().filter(|(t, _)| matches_query(t, query)).take(80) {
            let text = label(title, "palette-entry");
            text.set_margin_top(6);
            text.set_margin_bottom(6);
            text.set_margin_start(10);
            text.set_xalign(0.);
            text.set_ellipsize(gtk::pango::EllipsizeMode::End);
            results.append(&text);
            visible.push(action.clone());
        }
        results.select_row(results.row_at_index(0).as_ref());
    };
    refresh("");
    search.connect_changed(move |entry| refresh(&entry.text()));
    let (dialog, s, owner) = (win.downgrade(), st.clone(), parent.downgrade());
    list.connect_row_activated(move |_, row| {
        let Some(action) = actions.borrow().get(row.index() as usize).cloned() else {
            return;
        };
        if let Some(win) = dialog.upgrade() {
            win.close();
        }
        match action {
            Action::Open(kind, name) => s.open(kind, &name),
            Action::Launch(Some(Target::Scene)) => s.compile_scene(true, true),
            Action::Launch(Some(t)) => s.compile_mode(true, t),
            Action::Launch(None) => s.lint(),
            Action::Panel(i) => s.show_panel(i),
            Action::Focus => {
                if let Some(d) = s.dock.get() {
                    d.focus_mode();
                }
            }
            Action::CreateNode => world::create_node(&s),
            Action::EditingLayout => {
                if let Some(d) = s.dock.get() {
                    d.editing_layout();
                }
            }
            Action::Preferences => {
                if let Some(p) = owner.upgrade() {
                    syntax::preferences(&s, &p);
                }
            }
            Action::Save => {
                s.save();
            }
            Action::Export => s.compile(false),
            Action::Cancel => {
                if launch::running() {
                    project::cancel_build();
                }
            }
            Action::Restore(redo) => {
                crate::resources::restore(&s, redo);
            }
        }
    });
    let results = list.clone();
    search.connect_activate(move |_| {
        if let Some(row) = results.selected_row() {
            results.emit_by_name::<()>("row-activated", &[&row]);
        }
    });
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let (results, dialog) = (list.clone(), win.downgrade());
    keys.connect_key_pressed(move |_, key, _, _| {
        if key == gdk::Key::Escape {
            if let Some(win) = dialog.upgrade() {
                win.close();
            }
        } else if matches!(key, gdk::Key::Down | gdk::Key::Up) {
            let i = results.selected_row().map_or(0, |r| r.index()) + if key == gdk::Key::Down { 1 } else { -1 };
            if let Some(row) = results.row_at_index(i.max(0)) {
                results.select_row(Some(&row));
                if let Some(scroll) = results
                    .ancestor(gtk::ScrolledWindow::static_type())
                    .and_downcast::<gtk::ScrolledWindow>()
                {
                    let rect = row.allocation();
                    scroll
                        .vadjustment()
                        .clamp_page(rect.y() as f64, (rect.y() + rect.height()) as f64);
                }
            }
        } else {
            return glib::Propagation::Proceed;
        }
        glib::Propagation::Stop
    });
    win.add_controller(keys);
    body.append(&search);
    body.append(&gtk::ScrolledWindow::builder().child(&list).vexpand(true).build());
    win.set_child(Some(&body));
    win.present();
    search.grab_focus();
}
#[test]
fn filter_palette() {
    assert!(matches_query("village.scene    Carte", "carte VIL"));
    assert!(!matches_query("village.scene", "vil gbs"));
}
