use super::*;
pub(crate) fn key_id(k: gdk::Key) -> Option<u32> {
    use gdk::Key as K;
    Some(match k.to_lower() {
        K::x => 8,
        K::z => 0,
        K::Left => 6,
        K::Right => 7,
        K::Up => 4,
        K::Down => 5,
        K::Return => 3,
        K::Shift_L => 2,
        K::q => 10,
        K::s => 11,
        _ => return None,
    })
}
pub(crate) fn fresh_probe(probe: &gtk::Label, text: &str) -> bool {
    let changed = probe.text() != text;
    if changed {
        probe.set_text(text);
    }
    changed
}
/// Read this frame's F7 snapshot: event log, collision boxes and the selected node.
pub(crate) fn observe(s: &Rc<Studio>, m: &console::Console, probe: &gtk::Label) {
    let mut diagnostic = s.diagnostic.borrow_mut();
    let Some(d) = diagnostic.as_mut() else {
        if !probe.text().is_empty() {
            probe.set_text("");
        }
        return;
    };
    let fresh = m.diagnostic_frame(d);
    // Premier événement de la trame qui correspond à un point d’arrêt.
    let hit = if fresh {
        let points = s.breakpoints.borrow();
        d.latest.iter().find_map(|event| {
            let (script, line) = refs::location(event)?;
            points
                .contains(&(script.to_owned(), line))
                .then(|| (event.clone(), script.to_owned(), line))
        })
    } else {
        None
    };
    let frame = d.frame;
    let focus = s.focus.borrow().1.clone();
    if let Some(text) = d.describe(&focus) {
        if fresh_probe(probe, &text) && std::env::var_os("ATELIER_DIAGNOSTIC_TEST").is_some() {
            eprintln!("probe {text}");
        }
    }
    if fresh && s.run.is_sensitive() && !s.jump.is_visible() {
        let log = d.events.iter().cloned().collect::<Vec<_>>().join("\n");
        if std::env::var_os("ATELIER_DIAGNOSTIC_TEST").is_some() {
            eprintln!("trace {log}");
        }
        s.message(&format!(
            "Diagnostic · F7 · {} événements · cliquer sur une ligne script.gbs:N pour l’ouvrir\n{log}",
            d.events.len()
        ));
        s.output
            .scroll_to_iter(&mut s.output.buffer().start_iter(), 0., true, 0., 0.);
    }
    drop(diagnostic);
    if let Some((event, script, line)) = hit {
        if s.playing.get() {
            s.toggle();
        }
        if std::env::var_os("ATELIER_DIAGNOSTIC_TEST").is_some() {
            eprintln!("breakpoint {event}");
        }
        s.status.set_text(&format!(
            "Point d’arrêt · {event} · trame {frame}   ·   › avance d’une trame, ▶ reprend"
        ));
        let st = s.clone();
        glib::idle_add_local_once(move || reveal(&st, &script, line));
    }
}
/// Taille de l’écran de la console en cours ; celle de la GBA sans image.
fn screen_size() -> (i32, i32) {
    console::frame().map_or((240, 160), |f| (f.width(), f.height()))
}
pub(crate) fn emulator(st: &Rc<Studio>) {
    let bar = row(3);
    bar.add_css_class("bar");
    let meter = label("240 × 160", "muted");
    meter.set_tooltip_text(Some(
        "Cadence mesurée de mGBA sur cet ordinateur, en images par seconde",
    ));
    bar.append(&meter);
    bar.append(&grow());
    let probe = label("", "muted");
    probe.set_tooltip_text(Some(
        "Diagnostic F7 · scène en cours et position du nœud sélectionné dans l’éditeur",
    ));
    probe.set_ellipsize(gtk::pango::EllipsizeMode::End);
    probe.set_xalign(0.);
    probe.set_margin_start(12);
    probe.set_margin_top(4);
    let step = icon("go-next-symbolic", "Avancer d’une trame · en pause");
    let reload = icon("view-refresh-symbolic", "Redémarrer la dernière ROM");
    let stop = icon("media-playback-stop-symbolic", "Arrêter");
    let trace = gtk::Button::builder()
        .label("F7")
        .tooltip_text("Compiler et diagnostiquer le projet · F7")
        .build();
    let a = st.clone();
    trace.connect_clicked(move |_| a.compile_mode(true, Target::Debug));
    bar.append(&trace);
    bar.append(&reload);
    bar.append(&st.pause);
    bar.append(&step);
    bar.append(&stop);
    st.right.append(&bar);
    st.right.append(&probe);
    let s = st.clone();
    reload.connect_clicked(move |_| s.play());
    let s = st.clone();
    st.pause.connect_clicked(move |_| s.toggle());
    let s = st.clone();
    stop.connect_clicked(move |_| s.halt());
    let screen = &st.screen;
    screen.set_focusable(true);
    screen.set_hexpand(true);
    screen.set_vexpand(true);
    let ratio = gtk::AspectFrame::builder()
        .ratio(1.5)
        .obey_child(false)
        .child(screen)
        .build();
    ratio.set_margin_top(12);
    ratio.set_margin_start(10);
    ratio.set_margin_end(10);
    ratio.set_size_request(180, 120);
    st.right.append(&ratio);
    let weak = Rc::downgrade(st);
    screen.set_draw_func(move |screen, c, w, h| {
        if let Some(frame) = console::frame() {
            c.scale(w as f64 / frame.width() as f64, h as f64 / frame.height() as f64);
            let _ = c.set_source_surface(frame, 0., 0.);
            c.source().set_filter(gtk::cairo::Filter::Nearest);
            let _ = c.paint();
            if let Some(st) = weak.upgrade() {
                if let Some(debug) = st.diagnostic.borrow().as_ref() {
                    c.set_source_rgba(0.35, 1., 0.78, 0.9);
                    c.set_line_width(0.8);
                    for &(x, y, r) in &debug.boxes {
                        let r = r as f64;
                        c.rectangle(x as f64 - r, y as f64 - r, r * 2., r * 2.);
                    }
                    let _ = c.stroke();
                }
            }
        } else {
            let palette = theme::Palette::from(screen);
            editor::color(c, palette.shade(0.));
            let _ = c.paint();
            editor::color(c, palette.shade(0.8));
            c.move_to(w as f64 / 2. - 67., h as f64 / 2.);
            let _ = c.show_text("▶   Lire la ROM compilée");
        }
    });
    let tap = gtk::GestureClick::new();
    let s = st.clone();
    tap.connect_pressed(move |_, _, _, _| {
        if console::frame().is_none() {
            s.play()
        } else {
            s.screen.grab_focus();
        }
    });
    screen.add_controller(tap);
    let keys = gtk::EventControllerKey::new();
    keys.connect_key_pressed(|_, k, _, _| {
        if let Some(id) = key_id(k) {
            console::key(id, true);
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    keys.connect_key_released(|_, k, _, _| {
        if let Some(id) = key_id(k) {
            console::key(id, false)
        }
    });
    screen.add_controller(keys);
    screen.connect_has_focus_notify(|a| {
        if !a.has_focus() {
            console::clear()
        }
    });
    let keys = gtk::Expander::builder().label("Commandes").expanded(false).build();
    keys.set_margin_start(10);
    keys.set_margin_bottom(10);
    keys.set_margin_top(8);
    let links = col(0);
    keys.set_child(Some(&links));
    st.right.append(&keys);
    for (action, key) in [
        ("Direction", "←  ↑  ↓  →"),
        ("A  /  B", "X  /  Z"),
        ("Start", "Entrée"),
        ("Select", "Maj gauche"),
    ] {
        let r = row(4);
        r.add_css_class("mapping");
        r.append(&label(action, "muted"));
        r.append(&grow());
        r.append(&label(key, "keycap"));
        links.append(&r);
    }
    let s = st.clone();
    let info = probe.clone();
    step.connect_clicked(move |_| {
        if s.playing.get() {
            s.toggle();
        }
        if let Some(m) = s.emu.borrow().as_ref() {
            if console::frame().is_some() {
                m.step();
                observe(&s, m, &info);
                s.screen.queue_draw();
            }
        }
    });
    let s = st.clone();
    let mut since = std::time::Instant::now();
    let mut frames = 0;
    let period = Duration::from_nanos(16_742_706);
    let mut deadline = std::time::Instant::now();
    glib::timeout_add_local(Duration::from_millis(5), move || {
        let (w, h) = screen_size();
        if ratio.ratio() != w as f32 / h as f32 {
            ratio.set_ratio(w as f32 / h as f32);
        }
        if !s.playing.get() {
            since = std::time::Instant::now();
            deadline = since;
            let size = format!("{w} × {h}");
            if meter.text() != size {
                meter.set_text(&size);
            }
            frames = 0;
        }
        if s.playing.get() {
            if let Some(m) = s.emu.borrow().as_ref() {
                let now = std::time::Instant::now();
                if now < deadline {
                    return glib::ControlFlow::Continue;
                }
                if now.duration_since(deadline) > period * 3 {
                    deadline = now;
                }
                while deadline <= now && s.playing.get() {
                    m.step();
                    observe(&s, m, &probe);
                    frames += 1;
                    deadline += period;
                }
                let seconds = since.elapsed().as_secs_f64();
                if seconds >= 1.0 {
                    meter.set_text(&format!("{:.1} i/s", frames as f64 / seconds));
                    since = std::time::Instant::now();
                    frames = 0;
                }
                if let Some(msg) = m.warning() {
                    s.status.set_text(&msg)
                }
                s.screen.queue_draw()
            }
        }
        glib::ControlFlow::Continue
    });
}
/// Ouvre le script `name` et sélectionne la ligne `line` (à partir de 1).
pub(crate) fn reveal(st: &Rc<Studio>, name: &str, line: i32) {
    if !st.data.borrow()["script"][name].is_string() {
        return;
    }
    st.open("script", name);
    if let Some(view) = st.scripts.borrow().get(name).and_then(|v| v.upgrade()) {
        let buf = view.buffer();
        if let Some(mut pos) = buf.iter_at_line(line - 1) {
            view.grab_focus();
            let mut end = pos;
            if !end.ends_line() {
                end.forward_to_line_end();
            }
            buf.select_range(&pos, &end);
            view.scroll_to_iter(&mut pos, 0.1, true, 0., 0.4);
            if std::env::var_os("ATELIER_REFS_TEST").is_some() {
                eprintln!("diagnostic {name} {line}");
            }
            view.add_tick_callback(move |v, _| {
                if let Some(scroll) = v
                    .ancestor(gtk::ScrolledWindow::static_type())
                    .and_downcast::<gtk::ScrolledWindow>()
                {
                    if let Some(it) = v.buffer().iter_at_line(line - 1) {
                        let rect = v.iter_location(&it);
                        let adj = scroll.vadjustment();
                        adj.set_value(rect.y() as f64 - adj.page_size() * 0.4);
                    }
                }
                glib::ControlFlow::Break
            });
        }
    };
}
