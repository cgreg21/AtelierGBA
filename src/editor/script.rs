use super::*;
pub fn script(s: &Rc<Studio>, name: &str) -> gtk::Box {
    let panel = col(0);
    let source_view = sourceview5::View::builder()
        .monospace(true)
        .left_margin(12)
        .top_margin(14)
        .right_margin(12)
        .pixels_above_lines(4)
        .pixels_below_lines(4)
        .hexpand(true)
        .vexpand(true)
        .show_line_numbers(true)
        .show_line_marks(true)
        .highlight_current_line(true)
        .auto_indent(true)
        .indent_on_tab(true)
        .insert_spaces_instead_of_tabs(true)
        .tab_width(4)
        .indent_width(4)
        .smart_backspace(true)
        .build();
    let source = source_view
        .buffer()
        .downcast::<sourceview5::Buffer>()
        .expect("tampon GtkSourceView");
    // La coloration GBS reste celle de syntax.rs, réglable dans les préférences.
    source.set_highlight_syntax(false);
    source.set_highlight_matching_brackets(true);
    // Les espaces de début de ligne sont pointillés : les niveaux restent lisibles.
    let spaces = source_view.space_drawer();
    spaces.set_types_for_locations(
        sourceview5::SpaceLocationFlags::LEADING,
        sourceview5::SpaceTypeFlags::SPACE,
    );
    spaces.set_enable_matrix(true);
    let breakpoint = sourceview5::MarkAttributes::new();
    breakpoint.set_icon_name("media-record-symbolic");
    breakpoint.connect_query_tooltip_text(|_, _| "Point d’arrêt F7 · cliquer ou F9 pour le retirer".into());
    source_view.set_mark_attributes(BREAKPOINT, &breakpoint, 10);
    // Message de l’erreur courante, montré par l’icône de marge et au survol.
    let error = Rc::new(RefCell::new(None::<(usize, String)>));
    let fault = sourceview5::MarkAttributes::new();
    fault.set_icon_name("dialog-error-symbolic");
    let e = error.clone();
    fault.connect_query_tooltip_text(move |_, _| {
        e.borrow().as_ref().map(|(_, m)| m.clone()).unwrap_or_default().into()
    });
    source_view.set_mark_attributes(ERROR, &fault, 20);
    // Complétion des mots du script pendant la saisie ; Ctrl + Espace garde
    // les suggestions selon le contexte.
    let completion = source_view.completion();
    let words = sourceview5::CompletionWords::new(Some("Mots du script"));
    words.set_minimum_word_size(3);
    words.register(&source);
    completion.add_provider(&words);
    completion.set_show_icons(false);
    let popup = Rc::new(Cell::new(false));
    let p = popup.clone();
    completion.connect_show(move |_| p.set(true));
    let p = popup.clone();
    completion.connect_hide(move |_| p.set(false));
    let view_ref: gtk::TextView = source_view.clone().upcast();
    let completer = completion::Completer::new(&view_ref, s, name, Some(completion.clone()));
    let view: gtk::TextView = source_view.clone().upcast();
    s.scripts.borrow_mut().insert(name.to_string(), view.downgrade());
    let buf = view.buffer();
    s.style.attach(&view);
    let tags = buf.tag_table();
    let _ = tags.add(
        &gtk::TextTag::builder()
            .name("gbs-error")
            .underline(gtk::pango::Underline::Error)
            .build(),
    );
    let _ = tags.add(
        &gtk::TextTag::builder()
            .name("gbs-reference")
            .background_rgba(&gdk::RGBA::new(0.95, 0.75, 0.2, 0.28))
            .build(),
    );
    let _ = tags.add(
        &gtk::TextTag::builder()
            .name("gbs-found")
            .background_rgba(&gdk::RGBA::new(0.95, 0.55, 0.2, 0.35))
            .build(),
    );
    buf.set_text(s.data.borrow()["script"][name].as_str().unwrap());
    buf.set_enable_undo(true);
    let hint = label(HINT, "hint");
    hint.set_ellipsize(gtk::pango::EllipsizeMode::End);
    // Texte de l’état du script, remplacé par la signature quand le curseur est dans un appel.
    let status = Rc::new(RefCell::new(HINT.to_owned()));
    let show_hint = {
        let (hint, status, weak) = (hint.clone(), status.clone(), buf.downgrade());
        Rc::new(move || {
            let Some(b) = weak.upgrade() else { return };
            let it = b.iter_at_offset(b.cursor_position());
            let mut start = it;
            start.set_line_offset(0);
            let before = b.text(&start, &it, false);
            let src = b.text(&b.start_iter(), &b.end_iter(), false);
            match crate::assist::signature(&src, &before) {
                Some(sig) => hint.set_markup(&sig.markup()),
                None => hint.set_text(&status.borrow()),
            }
        })
    };
    let check = {
        let (st, n, status, show_hint, weak) = (
            s.clone(),
            name.to_owned(),
            status.clone(),
            show_hint.clone(),
            buf.downgrade(),
        );
        let (error, source) = (error.clone(), source.downgrade());
        Rc::new(move || {
            let Some(b) = weak.upgrade() else { return };
            let diagnosis = match st.data.try_borrow() {
                Ok(p) => crate::assist::diagnose(&p, &n),
                Err(_) => return,
            };
            let (a, z) = b.bounds();
            b.remove_tag_by_name("gbs-error", &a, &z);
            if let Some(source) = source.upgrade() {
                source.remove_source_marks(&a, &z, Some(ERROR));
            }
            *error.borrow_mut() = None;
            *status.borrow_mut() = match diagnosis {
                crate::assist::Diagnosis::Valid { nodes } => format!(
                    "  ✓ GBS vérifié pour {nodes} nœud{}    ·    {SHORTCUTS}",
                    if nodes > 1 { "s" } else { "" }
                ),
                crate::assist::Diagnosis::Unattached => {
                    format!("  Script non attaché · vérifié dès qu’un nœud le porte    ·    {SHORTCUTS}")
                }
                crate::assist::Diagnosis::Error { line, message, place } => {
                    if let Some(start) = line.and_then(|l| b.iter_at_line(l as i32)) {
                        let mut end = start;
                        if !end.ends_line() {
                            end.forward_to_line_end();
                        }
                        b.apply_tag_by_name("gbs-error", &start, &end);
                        if let Some(source) = source.upgrade() {
                            source.create_source_mark(None, ERROR, &start);
                        }
                    }
                    if let Some(l) = line {
                        *error.borrow_mut() = Some((l, format!("✗ {place} · {message}")));
                    }
                    let at = line.map(|l| format!(" · ligne {}", l + 1)).unwrap_or_default();
                    format!("  ✗ {place}{at} · {message}")
                }
            };
            show_hint();
        })
    };
    let generation = Rc::new(Cell::new(0u64));
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let weak = view.downgrade();
    let studio = s.clone();
    let style = s.style.clone();
    keys.connect_key_pressed(move |_, k, _, mods| {
        // La liste contextuelle ouverte garde ses touches.
        if !mods.contains(gdk::ModifierType::CONTROL_MASK) && completer.key(k) {
            return glib::Propagation::Stop;
        }
        // La liste des mots de GtkSourceView aussi.
        if popup.get()
            && matches!(
                k,
                gdk::Key::Return
                    | gdk::Key::KP_Enter
                    | gdk::Key::Tab
                    | gdk::Key::Escape
                    | gdk::Key::Up
                    | gdk::Key::Down
                    | gdk::Key::Page_Up
                    | gdk::Key::Page_Down
            )
        {
            return glib::Propagation::Proceed;
        }
        if mods.contains(gdk::ModifierType::CONTROL_MASK) {
            let step = match k {
                gdk::Key::plus | gdk::Key::equal | gdk::Key::KP_Add => Some(1),
                gdk::Key::minus | gdk::Key::KP_Subtract => Some(-1),
                gdk::Key::_0 | gdk::Key::KP_0 => Some(0),
                _ => None,
            };
            if let Some(step) = step {
                style.zoom(step);
                return glib::Propagation::Stop;
            }
        }
        if k == gdk::Key::space && mods.contains(gdk::ModifierType::CONTROL_MASK) {
            completer.show(true);
            return glib::Propagation::Stop;
        }
        if k == gdk::Key::F12 {
            if let Some(v) = weak.upgrade() {
                navigate(&v, &studio, mods.contains(gdk::ModifierType::SHIFT_MASK));
            }
            return glib::Propagation::Stop;
        }
        if let Some(v) = weak.upgrade() {
            if crate::textedit::handle(&v, k, mods) {
                return glib::Propagation::Stop;
            }
        }
        glib::Propagation::Proceed
    });
    view.add_controller(keys);
    // Ctrl + molette : taille du texte.
    let wheel = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
    wheel.set_propagation_phase(gtk::PropagationPhase::Capture);
    let style = s.style.clone();
    wheel.connect_scroll(move |c, _, dy| {
        if !c.current_event_state().contains(gdk::ModifierType::CONTROL_MASK) || dy == 0. {
            return glib::Propagation::Proceed;
        }
        style.zoom(if dy < 0. { 1 } else { -1 });
        glib::Propagation::Stop
    });
    view.add_controller(wheel);
    // Survol : erreur de la ligne, déclaration ou aide du mot.
    view.set_has_tooltip(true);
    let e = error.clone();
    view.connect_query_tooltip(move |v, x, y, keyboard, tip| {
        let b = v.buffer();
        let at = if keyboard {
            Some(b.iter_at_offset(b.cursor_position()))
        } else {
            let (bx, by) = v.window_to_buffer_coords(gtk::TextWindowType::Widget, x, y);
            v.iter_at_location(bx, by)
        };
        let Some(at) = at else { return false };
        let line = at.line() as usize;
        let src = b.text(&b.start_iter(), &b.end_iter(), false);
        let help = crate::assist::hover(&src, line, at.line_offset() as usize);
        let fault = e.borrow().as_ref().filter(|(l, _)| *l == line).map(|(_, m)| m.clone());
        let text = match (fault, help) {
            (Some(f), Some(h)) => format!("{f}\n{h}"),
            (Some(f), None) => f,
            (None, Some(h)) => h,
            (None, None) => return false,
        };
        tip.set_text(Some(&text));
        true
    });
    // Points d’arrêt : marques GtkSourceView dans la marge.
    let marks = {
        let (st, n, weak) = (s.clone(), name.to_owned(), source.downgrade());
        Rc::new(move |_count: i32| {
            let Some(source) = weak.upgrade() else { return };
            let (a, z) = source.bounds();
            source.remove_source_marks(&a, &z, Some(BREAKPOINT));
            for (script, line) in st.breakpoints.borrow().iter() {
                if script == &n {
                    if let Some(at) = source.iter_at_line(line - 1) {
                        source.create_source_mark(None, BREAKPOINT, &at);
                    }
                }
            }
        })
    };
    let lines = marks.clone();
    let update = move |b: &gtk::TextBuffer| {
        syntax::highlight(b);
        lines(b.line_count());
    };
    // F9 sur la ligne du curseur, ou clic dans la marge : point d’arrêt F7.
    let toggle = {
        let (st, n, marks, weak) = (s.clone(), name.to_owned(), marks.clone(), buf.downgrade());
        Rc::new(move |line: i32| {
            let Some(b) = weak.upgrade() else { return };
            let src = b.text(&b.start_iter(), &b.end_iter(), false);
            toggle_breakpoint(&st, &n, &src, line);
            marks(b.line_count());
        })
    };
    let f9 = gtk::EventControllerKey::new();
    let (t, weak) = (toggle.clone(), buf.downgrade());
    f9.connect_key_pressed(move |_, k, _, _| {
        if k != gdk::Key::F9 {
            return glib::Propagation::Proceed;
        }
        if let Some(b) = weak.upgrade() {
            t(b.iter_at_offset(b.cursor_position()).line());
        }
        glib::Propagation::Stop
    });
    view.add_controller(f9);
    let t = toggle.clone();
    source_view.connect_line_mark_activated(move |_, at, _, _, _| t(at.line()));
    update(&buf);
    let st = s.clone();
    let n = name.to_owned();
    let delayed = check.clone();
    buf.connect_changed(move |b| {
        st.data.borrow_mut()["script"][&n] =
            Value::String(b.text(&b.start_iter(), &b.end_iter(), false).to_string());
        st.dirty();
        // Un point d’arrêt qui ne tombe plus sur une ligne traçable est retiré.
        let text = b.text(&b.start_iter(), &b.end_iter(), false);
        st.breakpoints
            .borrow_mut()
            .retain(|(script, line)| script != &n || crate::assist::breakable(&text, (*line - 1) as usize));
        update(b);
        // Vérifier une fois la saisie posée, pas à chaque touche.
        let turn = generation.get().wrapping_add(1);
        generation.set(turn);
        let (generation, delayed) = (generation.clone(), delayed.clone());
        glib::timeout_add_local_once(Duration::from_millis(450), move || {
            if generation.get() == turn {
                delayed()
            }
        });
    });
    check();
    let pos = s.position.clone();
    buf.connect_cursor_position_notify(move |b| {
        let i = b.iter_at_offset(b.cursor_position());
        pos.set_text(&format!("{} : {}", i.line() + 1, i.line_offset() + 1));
        show_hint();
    });
    let bar = search_bar(s, &view);
    let scroll = gtk::ScrolledWindow::builder()
        .child(&view)
        .vexpand(true)
        .hexpand(true)
        .build();
    // Mini-carte du script, à droite ; un clic y fait défiler l’éditeur.
    let map = sourceview5::Map::new();
    map.set_view(&source_view);
    map.set_vexpand(true);
    let body = row(0);
    body.append(&scroll);
    body.append(&gtk::Separator::new(gtk::Orientation::Vertical));
    body.append(&map);
    panel.append(&bar);
    panel.append(&body);
    panel.append(&hint);
    panel
}
