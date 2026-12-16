use super::*;
/// Barre Ctrl+F : recherche dans le script, `:12` pour aller à une ligne (Ctrl+G).
pub(super) fn search_bar(st: &Rc<Studio>, view: &gtk::TextView) -> gtk::Revealer {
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
            let from = b.selection_bounds().map_or(b.cursor_position(), |(s, _)| s.offset()) as usize;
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
                None if !query.is_empty() => st.status.set_text(&format!("Aucun résultat · {query}")),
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
            gdk::Key::Return | gdk::Key::KP_Enter if mods.contains(gdk::ModifierType::SHIFT_MASK) => {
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
        let (Some(r), Some(e), Some(v)) = (revealer.upgrade(), field.upgrade(), source.upgrade()) else {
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
pub(super) fn toggle_breakpoint(st: &Studio, name: &str, src: &str, line: i32) {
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
        st.status
            .set_text("Point d’arrêt possible sur func _on_…, un emit, change_scene, fade_to_scene ou Save");
    }
}
/// F12 : aller à la définition du nom sous le curseur. Maj + F12 : surligner
/// toutes ses occurrences dans le script.
pub(super) fn navigate(view: &gtk::TextView, st: &Studio, all: bool) {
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
        let lines = lines.iter().map(|l| l.to_string()).collect::<Vec<_>>().join(", ");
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
            st.status.set_text(&format!("{word} · défini ligne {}", l + 1));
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
pub(super) fn size_controls(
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
pub(super) fn geometry(w: i32, h: i32, cols: i32, rows: i32) -> (f64, f64, f64) {
    let d = ((w - 52) / cols).min((h - 24) / rows).max(1);
    (d as f64, ((w - cols * d) / 2) as f64, ((h - rows * d) / 2) as f64)
}
