use super::*;
use gtk::cairo::Context;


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
    breakpoint.connect_query_tooltip_text(|_, _| {
        "Point d’arrêt F7 · cliquer ou F9 pour le retirer".into()
    });
    source_view.set_mark_attributes(BREAKPOINT, &breakpoint, 10);
    // Message de l’erreur courante, montré par l’icône de marge et au survol.
    let error = Rc::new(RefCell::new(None::<(usize, String)>));
    let fault = sourceview5::MarkAttributes::new();
    fault.set_icon_name("dialog-error-symbolic");
    let e = error.clone();
    fault.connect_query_tooltip_text(move |_, _| {
        e.borrow()
            .as_ref()
            .map(|(_, m)| m.clone())
            .unwrap_or_default()
            .into()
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
    s.scripts
        .borrow_mut()
        .insert(name.to_string(), view.downgrade());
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
                crate::assist::Diagnosis::Unattached => format!(
                    "  Script non attaché · vérifié dès qu’un nœud le porte    ·    {SHORTCUTS}"
                ),
                crate::assist::Diagnosis::Error {
                    line,
                    message,
                    place,
                } => {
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
                    let at = line
                        .map(|l| format!(" · ligne {}", l + 1))
                        .unwrap_or_default();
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
        if !c
            .current_event_state()
            .contains(gdk::ModifierType::CONTROL_MASK)
            || dy == 0.
        {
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
        let fault = e
            .borrow()
            .as_ref()
            .filter(|(l, _)| *l == line)
            .map(|(_, m)| m.clone());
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
        st.breakpoints.borrow_mut().retain(|(script, line)| {
            script != &n || crate::assist::breakable(&text, (*line - 1) as usize)
        });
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
const SHORTCUTS: &str =
    "Ctrl + Espace   Suggestions    ·    F12   Définition    ·    Ctrl + F   Rechercher    ·    F9   Point d’arrêt";
const HINT: &str = "  GBS    ·    Ctrl + Espace   Suggestions    ·    F12   Définition    ·    Maj + F12   Références    ·    F9   Point d’arrêt";
/// Catégorie des marques de point d’arrêt dans la marge.
const BREAKPOINT: &str = "atelier-breakpoint";
/// Catégorie de la marque d’erreur de compilation dans la marge.
const ERROR: &str = "atelier-error";
/// Barre Ctrl+F : recherche dans le script, `:12` pour aller à une ligne (Ctrl+G).
fn search_bar(st: &Rc<Studio>, view: &gtk::TextView) -> gtk::Revealer {
    use crate::textedit::{goto_line, occurrences, pick, Seek};
    let entry = gtk::Entry::builder()
        .placeholder_text("Rechercher   ·   :12 pour aller à la ligne 12   ·   Entrée suivant, Maj + Entrée précédent, Échap fermer")
        .hexpand(true)
        .build();
    let bar = gtk::Revealer::builder().child(&entry).build();
    bar.add_css_class("search");
    // Surligne les occurrences et sélectionne celle choisie depuis la sélection courante.
    let seek = {
        let (st, view, entry) = (st.clone(), view.downgrade(), entry.downgrade());
        Rc::new(move |mode: Seek| {
            let (Some(view), Some(entry)) = (view.upgrade(), entry.upgrade()) else {
                return;
            };
            let b = view.buffer();
            let query = entry.text().to_string();
            let (a, z) = b.bounds();
            b.remove_tag_by_name("gbs-found", &a, &z);
            if let Some(line) = goto_line(&query) {
                if mode != Seek::Here {
                    let line = line.min(b.line_count()) - 1;
                    if let Some(mut it) = b.iter_at_line(line) {
                        b.place_cursor(&it);
                        view.scroll_to_iter(&mut it, 0.2, false, 0., 0.);
                        view.grab_focus();
                    }
                }
                return;
            }
            let text = b.text(&a, &z, false);
            let found = occurrences(&text, &query);
            let width = query.chars().count() as i32;
            for &f in &found {
                b.apply_tag_by_name(
                    "gbs-found",
                    &b.iter_at_offset(f as i32),
                    &b.iter_at_offset(f as i32 + width),
                );
            }
            let from = b
                .selection_bounds()
                .map_or(b.cursor_position(), |(s, _)| s.offset()) as usize;
            match pick(&found, from, mode) {
                Some(f) => {
                    let mut s = b.iter_at_offset(f as i32);
                    let e = b.iter_at_offset(f as i32 + width);
                    b.select_range(&s, &e);
                    view.scroll_to_iter(&mut s, 0.2, false, 0., 0.);
                    st.status.set_text(&format!(
                        "{} résultat{} · {query}",
                        found.len(),
                        if found.len() > 1 { "s" } else { "" }
                    ));
                }
                None if !query.is_empty() => {
                    st.status.set_text(&format!("Aucun résultat · {query}"))
                }
                None => (),
            }
        })
    };
    let s = seek.clone();
    entry.connect_changed(move |_| s(Seek::Here));
    let s = seek.clone();
    entry.connect_activate(move |_| s(Seek::Next));
    let keys = gtk::EventControllerKey::new();
    let (s, revealer, target) = (seek.clone(), bar.downgrade(), view.downgrade());
    keys.connect_key_pressed(move |_, k, _, mods| {
        match k {
            gdk::Key::Escape => {
                if let Some(r) = revealer.upgrade() {
                    r.set_reveal_child(false);
                }
                if let Some(v) = target.upgrade() {
                    let b = v.buffer();
                    let (a, z) = b.bounds();
                    b.remove_tag_by_name("gbs-found", &a, &z);
                    v.grab_focus();
                }
            }
            gdk::Key::Return | gdk::Key::KP_Enter
                if mods.contains(gdk::ModifierType::SHIFT_MASK) =>
            {
                s(Seek::Previous)
            }
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    });
    entry.add_controller(keys);
    // Ctrl+F et Ctrl+G depuis l’éditeur.
    let open = gtk::EventControllerKey::new();
    open.set_propagation_phase(gtk::PropagationPhase::Capture);
    let (revealer, field, source) = (bar.downgrade(), entry.downgrade(), view.downgrade());
    open.connect_key_pressed(move |_, k, _, mods| {
        if !mods.contains(gdk::ModifierType::CONTROL_MASK) {
            return glib::Propagation::Proceed;
        }
        let (Some(r), Some(e), Some(v)) = (revealer.upgrade(), field.upgrade(), source.upgrade())
        else {
            return glib::Propagation::Proceed;
        };
        match k {
            gdk::Key::f | gdk::Key::F => {
                let b = v.buffer();
                if let Some((a, z)) = b.selection_bounds() {
                    if a.line() == z.line() {
                        e.set_text(&b.text(&a, &z, false));
                    }
                }
                r.set_reveal_child(true);
                e.grab_focus();
                e.select_region(0, -1);
            }
            gdk::Key::g | gdk::Key::G => {
                r.set_reveal_child(true);
                e.set_text(":");
                e.grab_focus();
                e.set_position(-1);
            }
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    });
    view.add_controller(open);
    bar
}
/// Ajoute ou retire un point d’arrêt sur `line` (à partir de 0).
fn toggle_breakpoint(st: &Studio, name: &str, src: &str, line: i32) {
    let key = (name.to_owned(), line + 1);
    let mut points = st.breakpoints.borrow_mut();
    if points.remove(&key) {
        st.status
            .set_text(&format!("Point d’arrêt retiré · {name}.gbs:{}", line + 1));
    } else if crate::assist::breakable(src, line.max(0) as usize) {
        points.insert(key);
        st.status.set_text(&format!(
            "Point d’arrêt · {name}.gbs:{} · actif pendant le diagnostic F7",
            line + 1
        ));
    } else {
        st.status.set_text(
            "Point d’arrêt possible sur func _on_…, un emit, change_scene, fade_to_scene ou Save",
        );
    }
}
/// F12 : aller à la définition du nom sous le curseur. Maj + F12 : surligner
/// toutes ses occurrences dans le script.
fn navigate(view: &gtk::TextView, st: &Studio, all: bool) {
    let b = view.buffer();
    let it = b.iter_at_offset(b.cursor_position());
    let mut start = it;
    start.set_line_offset(0);
    let mut end = it;
    if !end.ends_line() {
        end.forward_to_line_end();
    }
    let line = b.text(&start, &end, false);
    let Some((_, _, word)) = crate::assist::word_at(&line, it.line_offset() as usize) else {
        st.status.set_text("Placer le curseur sur un nom");
        return;
    };
    let src = b.text(&b.start_iter(), &b.end_iter(), false);
    if all {
        let refs = crate::assist::references(&src, &word);
        let (a, z) = b.bounds();
        b.remove_tag_by_name("gbs-reference", &a, &z);
        for (l, from, to) in &refs {
            if let (Some(x), Some(y)) = (
                b.iter_at_line_offset(*l as i32, *from as i32),
                b.iter_at_line_offset(*l as i32, *to as i32),
            ) {
                b.apply_tag_by_name("gbs-reference", &x, &y);
            }
        }
        let mut lines: Vec<usize> = refs.iter().map(|r| r.0 + 1).collect();
        lines.dedup();
        let lines = lines
            .iter()
            .map(|l| l.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        st.status.set_text(&format!(
            "{word} · {} occurrence{} · ligne{} {lines}",
            refs.len(),
            if refs.len() > 1 { "s" } else { "" },
            if lines.contains(',') { "s" } else { "" }
        ));
        return;
    }
    match crate::assist::definition(&src, &word) {
        Some(l) => {
            if let Some(mut target) = b.iter_at_line(l as i32) {
                b.place_cursor(&target);
                view.scroll_to_iter(&mut target, 0.2, false, 0., 0.);
            }
            st.status
                .set_text(&format!("{word} · défini ligne {}", l + 1));
        }
        None => st.status.set_text(&format!(
            "{word} · pas de définition dans ce script : nœud, mot-clé ou fonction intégrée"
        )),
    }
}
pub fn color(c: &Context, rgb: u32) {
    let channel = |i: u32| ((rgb >> i) & 255) as f64 / 255.;
    c.set_source_rgb(channel(16), channel(8), channel(0));
}
/// Largeur et hauteur d’un sprite, puis « Appliquer » : le dessin reste
/// centré, rogné ou entouré de transparent.
fn size_controls(
    s: &Rc<Studio>,
    name: &str,
    history: &Rc<tools::History>,
    refresh: Rc<dyn Fn()>,
) -> gtk::Box {
    let bar = row(3);
    bar.append(&label("  Taille", "hint"));
    let spin = || {
        let b = gtk::SpinButton::with_range(8., 256., 8.);
        b.set_width_chars(3);
        b
    };
    let (w, h) = (spin(), spin());
    let current = crate::sprites::image(&s.data.borrow()["sprite"][name]);
    let (cw, ch) = current.map_or((16, 16), |img| (img.w, img.h));
    w.set_value(cw as f64);
    h.set_value(ch as f64);
    w.set_tooltip_text(Some("Largeur, multiple de 8"));
    h.set_tooltip_text(Some("Hauteur, multiple de 8"));
    bar.append(&w);
    bar.append(&label("×", "hint"));
    bar.append(&h);
    let apply = gtk::Button::with_label("Appliquer");
    apply.set_tooltip_text(Some(
        "Redimensionner sans étirer · au-delà de 64 × 64 le sprite est assemblé de plusieurs sprites matériels",
    ));
    let st = s.clone();
    let n = name.to_owned();
    let hist = history.clone();
    apply.connect_clicked(move |_| {
        let snap = |b: &gtk::SpinButton| ((b.value() as usize).clamp(8, 256) / 8) * 8;
        let (nw, nh) = (snap(&w), snap(&h));
        w.set_value(nw as f64);
        h.set_value(nh as f64);
        let Some(img) = crate::sprites::image(&st.data.borrow()["sprite"][&n]) else {
            return;
        };
        if (img.w, img.h) == (nw, nh) {
            return;
        }
        hist.checkpoint();
        hist.replace(crate::sprites::value(&crate::sprites::resize(&img, nw, nh)));
        st.status.set_text(&format!("{n} · {nw} × {nh} px"));
        refresh();
    });
    bar.append(&apply);
    bar
}
fn geometry(w: i32, h: i32, cols: i32, rows: i32) -> (f64, f64, f64) {
    let d = ((w - 52) / cols).min((h - 24) / rows).max(1);
    (
        d as f64,
        ((w - cols * d) / 2) as f64,
        ((h - rows * d) / 2) as f64,
    )
}
pub fn grid(s: &Rc<Studio>, k: &'static str, name: &str) -> gtk::Box {
    let panel = col(4);
    let sprite = k == "sprite";
    let music = k == "musique";
    let cols = if k == "son" { 8 } else { 16 };
    let rows = if sprite { 16 } else { 8 };
    // Taille du sprite lue à chaque dessin : elle change avec « Taille ».
    let st = s.clone();
    let n = name.to_owned();
    let dims = move || -> (i32, i32) {
        if !sprite {
            return (cols, rows);
        }
        crate::sprites::image(&st.data.borrow()[k][&n])
            .map_or((16, 16), |img| (img.w as i32, img.h as i32))
    };
    let info = label("", "hint");
    if sprite {
        panel.append(&info);
    } else {
        panel.append(&label(
            if music {
                "  Séquenceur     /     16 pas par motif · lecture en boucle"
            } else {
                "  Effet sonore     /     Synthèse ou WAV mono 16 kHz"
            },
            "hint",
        ));
    }
    let area = gtk::DrawingArea::builder()
        .content_width(280)
        .content_height(180)
        .hexpand(true)
        .vexpand(true)
        .build();
    area.set_cursor_from_name(Some("crosshair"));
    let pattern = Rc::new(Cell::new(0usize));
    let envelope = gtk::ToggleButton::with_label("Volume");
    let volume = envelope.clone();
    let voice = Rc::new(Cell::new(0usize));
    let selection:audio_edit::Selection=Rc::default();
    let highlight=selection.clone();
    let track_id = voice.clone();
    let position = pattern.clone();
    let st = s.clone();
    let n = name.to_owned();
    area.set_draw_func(move |area, c, w, h| {
        let palette = theme::Palette::from(area);
        let data = &st.data.borrow()[k][&n];
        if data.is_null() {
            return;
        }
        if k == "son" && data.is_object() {
            let samples = tracker::sample(data);
            let audio = &samples[44..];
            let selected=audio_edit::range(&highlight,audio.len());
            if selected.len()!=audio.len(){
                c.set_source_rgba(0.25,0.6,1.,0.22);
                let scale=w as f64/audio.len() as f64;
                c.rectangle(selected.start as f64*scale,0.,selected.len() as f64*scale,h as f64);
                let _=c.fill();
            }
            color(c,palette.shade(0.3));c.set_line_width(1.);
            c.move_to(0.,h as f64/2.);c.line_to(w as f64,h as f64/2.);let _=c.stroke();
            color(c, theme::rgb(palette.accent));
            for x in 0..w as usize {
                let a = x * audio.len() / w as usize;
                let b = ((x + 1) * audio.len() / w as usize).max(a + 1);
                let slice = &audio[a..b];
                c.move_to(
                    x as f64,
                    (255.-*slice.iter().max().unwrap() as f64) * h as f64 / 256.,
                );
                c.line_to(
                    x as f64,
                    1. + (255.-*slice.iter().min().unwrap() as f64) * h as f64 / 256.,
                );
            }
            let _ = c.stroke();
            return;
        }
        let image = if sprite {
            crate::sprites::image(data)
        } else {
            None
        };
        if sprite && image.is_none() {
            return;
        }
        let notes = match &image {
            Some(img) => img.px.clone(),
            None if music => tracker::track(data, track_id.get()),
            None => bytes(data),
        };
        let (cols, rows) = image
            .as_ref()
            .map_or((cols, rows), |img| (img.w as i32, img.h as i32));
        let v = &notes[if sprite { 0 } else { position.get() * 16 }..];
        let levels = volume.is_active();
        let (d, x, y) = geometry(w, h, cols, rows);
        for j in 0..rows {
            if !sprite {
                color(c, palette.shade(0.85));
                c.move_to(x - 22., y + (j as f64 + 0.6) * d);
                let _ = c.show_text(if levels {
                    ["8", "7", "6", "5", "4", "3", "2", "1"][j as usize]
                } else {
                    ["C5", "B4", "A4", "G4", "F4", "E4", "D4", "C4"][j as usize]
                });
            }
            for i in 0..cols {
                let base = if (i + j) % 2 == 0 {
                    palette.shade(0.07)
                } else {
                    palette.shade(0.13)
                };
                let rgb = if sprite {
                    let val = v[(j * cols + i) as usize];
                    if val == 0 {
                        base
                    } else {
                        COLORS[val as usize]
                    }
                } else if levels {
                    if v.get(8 + i as usize).copied().unwrap_or(8) >= 8 - j as u8 {
                        theme::rgb(palette.success)
                    } else {
                        palette.shade(0.07)
                    }
                } else if v[i as usize] == 8 - j as u8 {
                    if music {
                        theme::rgb(palette.accent)
                    } else {
                        theme::rgb(palette.warning)
                    }
                } else if i % 4 == 0 {
                    palette.shade(0.19)
                } else {
                    palette.shade(0.07)
                };
                color(c, rgb);
                let gap = if d >= 4. { 1. } else { 0. };
                c.rectangle(x + i as f64 * d, y + j as f64 * d, d - gap, d - gap);
                let _ = c.fill();
            }
        }
        // Coupes entre sprites matériels quand l’image en compte plusieurs.
        if let Some(img) = &image {
            let l = crate::sprites::layout(img.w, img.h);
            if l.count() > 1 {
                c.set_source_rgba(1., 0.35, 0.55, 0.8);
                c.set_line_width(1.5);
                for i in 1..l.cols {
                    let px = x + (i * l.pw) as f64 * d - 0.5;
                    c.move_to(px, y);
                    c.line_to(px, y + rows as f64 * d);
                }
                for j in 1..l.rows {
                    let py = y + (j * l.ph) as f64 * d - 0.5;
                    c.move_to(x, py);
                    c.line_to(x + cols as f64 * d, py);
                }
                let _ = c.stroke();
            }
        }
    });
    let history = tools::History::new(s, k, name);
    let toolbar = row(2);
    let canvas = area.clone();
    let counter = label("", "hint");
    let n = name.to_owned();
    let st = s.clone();
    let cursor = pattern.clone();
    let count = counter.clone();
    let caption = info.clone();
    let channel = gtk::ComboBoxText::new();
    let instrument = gtk::ComboBoxText::new();
    let tempo = gtk::SpinButton::with_range(60., 240., 1.);
    for item in ["Piste 1", "Piste 2", "Piste 3"] {
        channel.append_text(item);
    }
    for item in ["Carré", "Triangle", "Dent de scie"] {
        instrument.append_text(item);
    }
    channel.set_active(Some(0));
    let sync = Rc::new(Cell::new(false));
    let (active, lock, bpm, sound) = (
        voice.clone(),
        sync.clone(),
        tempo.clone(),
        instrument.clone(),
    );
    let gain = gtk::SpinButton::with_range(0., 200., 5.);
    let size_hint = label("", "hint");
    let (level, size_info, sync_gain, env_button) = (
        gain.clone(),
        size_hint.clone(),
        sync.clone(),
        envelope.clone(),
    );
    let mixer=gtk::SpinButton::with_range(0.,64.,1.);
    let fx=row(4);
    let (volume,fx_row,reset)=(mixer.clone(),fx.clone(),selection.clone());
    let refresh = Rc::new(move || {
        if k == "son" {
            reset.set(None);
            let data = &st.data.borrow()[k][&n];
            fx_row.set_visible(data.is_object());
            level.set_sensitive(data.is_object());
            env_button.set_sensitive(!data.is_object());
            sync_gain.set(true);
            level.set_value(data["gain"].as_f64().unwrap_or(100.));
            sync_gain.set(false);
            if let Some(a) = data["pcm"].as_array() {
                size_info.set_text(&format!(
                    "{:.2} s · {} octets WAV",
                    a.len() as f64 / 16000.,
                    a.len() + 44
                ));
            } else {
                size_info.set_text("8 pas · 320 ms");
            }
        }
        if sprite {
            if let Some(img) = crate::sprites::image(&st.data.borrow()[k][&n]) {
                caption.set_text(&format!(
                    "  {}      |      Clic droit pour effacer",
                    crate::sprites::summary(&img)
                ));
            }
        }
        if music {
            let song = tracker::song(&st.data.borrow()[k][&n]);
            lock.set(true);
            volume.set_value(tracker::volume(&song,active.get()) as f64);
            bpm.set_value(song["bpm"].as_f64().unwrap());
            sound.set_active(Some(
                song["instruments"][active.get()].as_u64().unwrap() as u32
            ));
            lock.set(false);
            let size = song["tracks"][0].as_array().unwrap().len() / 16;
            cursor.set(cursor.get().min(size - 1));
            count.set_text(&format!(" Motif {} / {size} ", cursor.get() + 1));
        }
        canvas.queue_draw()
    });
    refresh();
    let update = refresh.clone();
    history.buttons(&toolbar, move || update());
    if music {
        let line = row(6);
        line.append(&channel);
        line.append(&instrument);
        line.append(&label("BPM", "muted"));
        line.append(&tempo);
        line.append(&label("Volume","muted"));
        mixer.set_tooltip_text(Some("Volume MOD de cette piste · 0 à 64"));
        line.append(&mixer);
        let (h,active,lock)=(history.clone(),voice.clone(),sync.clone());
        mixer.connect_value_changed(move|b|{
            if lock.get(){return;}
            let mut song=tracker::song(&h.value());
            if song["volumes"].is_null(){song["volumes"]=serde_json::json!([32,32,32]);}
            song["volumes"][active.get()]=b.value_as_int().into();
            h.checkpoint();h.replace(song);
        });
        let import=gtk::Button::with_label("Importer MOD…");
        let (h,update,status)=(history.clone(),refresh.clone(),s.status.clone());
        import.connect_clicked(move|b|audio_edit::import_mod(b,h.clone(),update.clone(),status.clone()));
        line.append(&import);
        panel.append(&line);
        let (active, update) = (voice.clone(), refresh.clone());
        channel.connect_changed(move |c| {
            active.set(c.active().unwrap_or(0) as usize);
            update();
        });
        let (h, lock) = (history.clone(), sync.clone());
        tempo.connect_value_changed(move |b| {
            if lock.get() {
                return;
            }
            let mut song = tracker::song(&h.value());
            song["bpm"] = b.value_as_int().into();
            h.checkpoint();
            h.replace(song);
        });
        let (h, active) = (history.clone(), voice.clone());
        instrument.connect_changed(move |b| {
            if sync.get() {
                return;
            }
            let mut song = tracker::song(&h.value());
            song["instruments"][active.get()] = b.active().unwrap_or(0).into();
            h.checkpoint();
            h.replace(song);
        });
        toolbar.append(&counter);
        for (caption, tip) in [
            ("‹", "Motif précédent"),
            ("›", "Motif suivant"),
            ("+", "Insérer un motif vide"),
            ("Copier", "Dupliquer le motif"),
            ("←", "Déplacer avant"),
            ("→", "Déplacer après"),
            ("−", "Supprimer le motif"),
        ] {
            let button = gtk::Button::with_label(caption);
            button.set_tooltip_text(Some(tip));
            let pos = pattern.clone();
            let update = refresh.clone();
            let h = history.clone();
            let st = s.clone();
            let n = name.to_owned();
            button.connect_clicked(move |_| {
                let i = pos.get();
                let original = h.value();
                let size = tracker::track(&original, 0).len() / 16;
                let start = i * 16;
                match caption {
                    "‹" if i > 0 => pos.set(i - 1),
                    "›" if i + 1 < size => pos.set(i + 1),
                    "+" | "Copier" if size == 16 => {
                        st.status.set_text("Limite de 16 motifs");
                        return;
                    }
                    "←" if i == 0 => return,
                    "→" if i + 1 == size => return,
                    "−" if size == 1 => return,
                    "‹" | "›" => return,
                    _ => {
                        h.checkpoint();
                        let mut result = original.clone();
                        for ch in 0..if original.is_object() { 3 } else { 1 } {
                            let mut notes = tracker::track(&original, ch);
                            match caption {
                                "+" | "Copier" => {
                                    let insert = if caption == "+" {
                                        vec![0; 16]
                                    } else {
                                        notes[start..start + 16].to_vec()
                                    };
                                    notes.splice(start + 16..start + 16, insert);
                                    pos.set(i + 1);
                                }
                                "−" => {
                                    notes.drain(start..start + 16);
                                }
                                _ => {
                                    let dest = if caption == "←" { i - 1 } else { i + 1 };
                                    for j in 0..16 {
                                        notes.swap(start + j, dest * 16 + j);
                                    }
                                    pos.set(dest);
                                }
                            }
                            *tracker::edit(&mut result, ch) = Value::from(notes);
                        }
                        st.data.borrow_mut()[k][&n] = result;
                        st.dirty();
                    }
                }
                update();
            });
            toolbar.append(&button);
        }
    } else if !sprite {
        toolbar.append(&envelope);
        let update = refresh.clone();
        envelope.connect_toggled(move |_| update());
        let import = gtk::Button::with_label("Importer WAV…");
        let (h, update, status) = (history.clone(), refresh.clone(), s.status.clone());
        import.connect_clicked(move |b| {
            tracker::import(h.clone(), b, update.clone(), status.clone())
        });
        let h = history.clone();
        gain.connect_value_changed(move |b| {
            if sync.get() {
                return;
            }
            let mut data = h.value();
            if data.is_object() {
                data["gain"] = b.value_as_int().into();
                h.checkpoint();
                h.replace(data);
            }
        });
        let canvas = area.clone();
        gain.connect_value_changed(move |_| canvas.queue_draw());
        toolbar.append(&import);
        toolbar.append(&label("Gain %", "muted"));
        toolbar.append(&gain);
        toolbar.append(&size_hint);
        audio_edit::wave_tools(&panel,&area,history.clone(),selection.clone(),refresh.clone(),&fx);
    }
    let bucket = gtk::ToggleButton::with_label("Remplir");
    if sprite {
        toolbar.append(&bucket);
        history.transform(&toolbar, refresh.clone());
        toolbar.append(&size_controls(s, name, &history, refresh.clone()));
    }
    panel.append(&toolbar);
    let selected = Rc::new(Cell::new(5usize));
    let st = s.clone();
    let n = name.to_owned();
    let a = area.clone();
    let ink = selected.clone();
    let chosen=voice.clone();
    let selected_pattern=pattern.clone();
    let sound_history=history.clone();
    let paint = Rc::new(move |px: f64, py: f64, erase: bool| {
        let (cols, rows) = dims();
        let (d, x, y) = geometry(a.width(), a.height(), cols, rows);
        let i = ((px - x) / d).floor() as i32;
        let j = ((py - y) / d).floor() as i32;
        if !(0..cols).contains(&i) || !(0..rows).contains(&j) {
            return;
        }
        let mut data = st.data.borrow_mut();
        let v = &mut data[k][&n];
        if sprite {
            let point = (j * cols + i) as usize;
            let col = if erase { 0 } else { ink.get() };
            if bucket.is_active() {
                tools::fill(v, point, col)
            } else if let Some(mut img) = crate::sprites::image(v) {
                img.px[point] = col as u8;
                *v = crate::sprites::value(&img);
            }
        } else {
            if !music && v.is_object() {
                return;
            }
            let v = if music {
                tracker::edit(v, voice.get())
            } else {
                v
            };
            let i = i as usize + pattern.get() * 16;
            let val = 8 - j;
            if envelope.is_active() {
                let a = v.as_array_mut().unwrap();
                a.resize(16, Value::from(8));
                a[i + 8] = Value::from(if erase { 0 } else { val });
            } else {
                v[i] = Value::from(if erase || v[i] == val { 0 } else { val });
            }
        }
        a.queue_draw();
        st.dirty();
    });
    let gesture = gtk::GestureDrag::builder().button(0).build();
    let p = paint.clone();
    gesture.connect_drag_begin(move |g, x, y| {
        if k=="son" && history.value().is_object(){g.set_state(gtk::EventSequenceState::Denied);return;}
        history.checkpoint();
        p(x, y, g.current_button() == 3)
    });
    if sprite {
        gesture.connect_drag_update(move |g, dx, dy| {
            if let Some((x, y)) = g.start_point() {
                paint(x + dx, y + dy, g.current_button() == 3)
            }
        });
    }
    area.add_controller(gesture);
    panel.append(&area);
    let controls = row(3);
    controls.set_halign(gtk::Align::Center);
    controls.set_margin_bottom(12);
    if sprite {
        let palette = gtk::Grid::builder()
            .row_spacing(3)
            .column_spacing(3)
            .build();
        let mut first = None;
        for (i, c) in COLORS.iter().enumerate() {
            let b = gtk::ToggleButton::new();
            b.add_css_class("swatch");
            let chip = gtk::Label::new(None);
            chip.set_markup(&if i == 0 {
                "×".into()
            } else {
                format!("<span foreground='#{c:06x}' size='large'>■</span>")
            });
            b.set_child(Some(&chip));
            b.set_tooltip_text(Some(&format!("{i}   #{c:06X}")));
            if let Some(ref other) = first {
                b.set_group(Some(other))
            } else {
                first = Some(b.clone())
            }
            let sel = selected.clone();
            b.connect_toggled(move |b| {
                if b.is_active() {
                    sel.set(i)
                }
            });
            b.set_active(i == 5);
            palette.attach(&b, i as i32 % 8, i as i32 / 8, 1, 1);
        }
        controls.append(&palette);
    } else {
        audio_edit::transport(&controls,sound_history,name,music,chosen,selected_pattern,selection,s.status.clone());
    }
    panel.append(&controls);
    panel
}
