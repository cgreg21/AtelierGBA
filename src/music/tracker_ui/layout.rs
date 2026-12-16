use super::*;

impl Ui {
    pub(super) fn build(self: &Rc<Self>, name: &str) -> gtk::Box {
        let page = col(4);
        let (speed, bpm, channels) = {
            let s = self.song.borrow();
            (s.speed as f64, s.bpm as f64, s.channels as f64)
        };
        let bar = row(4);
        let ui = self.clone();
        self.history.buttons(&bar, move || ui.reload());
        for (caption, tip, single) in [
            ("▶ Morceau", "Jouer depuis la position courante · Espace", false),
            ("▶ Motif", "Jouer le motif courant · Entrée", true),
        ] {
            let b = gtk::Button::with_label(caption);
            b.set_tooltip_text(Some(tip));
            let ui = self.clone();
            b.connect_clicked(move |_| ui.play(single));
            bar.append(&b);
        }
        let stop = gtk::Button::with_label("■");
        stop.set_tooltip_text(Some("Arrêter · Échap"));
        let ui = self.clone();
        stop.connect_clicked(move |_| ui.stop());
        bar.append(&stop);
        let follow = gtk::CheckButton::with_label("Suivre");
        follow.set_active(true);
        follow.set_tooltip_text(Some("La vue suit la lecture"));
        let ui = self.clone();
        follow.connect_toggled(move |b| ui.follow.set(b.is_active()));
        bar.append(&follow);
        bar.append(&grow());
        let first = bar.clone();
        let bar = row(4);
        self.spin(
            &bar,
            "Octave",
            "Octave de saisie · * et / du pavé numérique",
            "octave",
            0.,
            7.,
            4.,
        );
        self.spin(&bar, "Pas", "Lignes sautées après chaque saisie", "step", 0., 16., 1.);
        bar.append(&gtk::Separator::new(gtk::Orientation::Vertical));
        self.spin(
            &bar,
            "Vitesse",
            "Ticks par ligne, 6 par défaut",
            "speed",
            1.,
            31.,
            speed,
        );
        self.spin(
            &bar,
            "BPM",
            "Tempo : un tick dure 2,5 / BPM secondes",
            "bpm",
            32.,
            255.,
            bpm,
        );
        self.spin(
            &bar,
            "Pistes",
            &format!("Butano en mixe {MAX_CHANNELS} au plus ; chacune coûte du temps processeur"),
            "channels",
            1.,
            MAX_CHANNELS as f64,
            channels,
        );
        let second = bar;
        let bar = first;
        let import = gtk::Button::with_label("Importer…");
        import.set_tooltip_text(Some("Remplacer le morceau par un module MOD, S3M, XM ou IT"));
        let ui = self.clone();
        import.connect_clicked(move |b| ui.import_module(b));
        bar.append(&import);
        let export = gtk::Button::with_label("Exporter .xm…");
        let ui = self.clone();
        let n = name.to_owned();
        export.connect_clicked(move |b| ui.export_xm(b, &n));
        bar.append(&export);
        page.append(&bar);
        page.append(&second);
        let help = label(
            "Clavier piano : rangées Z–M et Q–U (une octave chacune) · ² relâche · Suppr efface · Inser / Retour arrière décalent · Maj+flèches sélectionnent · Ctrl+C/X/V · Ctrl+↑/↓ transposent · Espace joue",
            "hint",
        );
        help.set_wrap(true);
        help.set_xalign(0.);
        page.append(&help);

        let side = col(6);
        side.set_margin_start(6);
        side.set_margin_end(6);
        side.append(&label("Ordre des motifs", "strong"));
        self.orders.set_selection_mode(gtk::SelectionMode::Single);
        let ui = self.clone();
        self.orders.connect_row_selected(move |_, r| {
            if ui.lock.get() {
                return;
            }
            if let Some(r) = r {
                ui.select_pos(r.index() as usize);
                ui.area.grab_focus();
            }
        });
        side.append(
            &gtk::ScrolledWindow::builder()
                .child(&self.orders)
                .min_content_height(120)
                .max_content_height(220)
                .propagate_natural_height(true)
                .build(),
        );
        side.append(&self.order_buttons());
        side.append(&self.pattern_box);
        side.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        side.append(&label("Instruments", "strong"));
        let ui = self.clone();
        self.instruments.connect_row_selected(move |_, r| {
            if ui.lock.get() {
                return;
            }
            if let Some(r) = r {
                ui.inst.set(r.index() as usize + 1);
                ui.fill_props();
            }
        });
        side.append(
            &gtk::ScrolledWindow::builder()
                .child(&self.instruments)
                .min_content_height(120)
                .max_content_height(260)
                .propagate_natural_height(true)
                .build(),
        );
        side.append(&self.instrument_buttons());
        side.append(&self.props);
        let side_scroll = gtk::ScrolledWindow::builder()
            .child(&side)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .width_request(270)
            .build();

        let ui = self.clone();
        self.area.set_draw_func(move |_, c, w, _| ui.draw(c, w as f64));
        let area = self.area.clone();
        self.scroll
            .vadjustment()
            .connect_value_changed(move |_| area.queue_draw());
        let keys = gtk::EventControllerKey::new();
        let ui = self.clone();
        keys.connect_key_pressed(move |_, keyval, code, state| ui.key(keyval, code, state));
        self.area.add_controller(keys);
        let drag = gtk::GestureDrag::new();
        let ui = self.clone();
        drag.connect_drag_begin(move |g, x, y| {
            ui.area.grab_focus();
            if y < ui.scroll.vadjustment().value() + LH + 2. {
                let (_, ch, _) = ui.at(x, LH * 2.);
                ui.mute.set(ui.mute.get() ^ 1 << ch);
                ui.area.queue_draw();
                g.set_state(gtk::EventSequenceState::Denied);
                return;
            }
            let (row, ch, field) = ui.at(x, y);
            let shift = g.current_event_state().contains(gdk::ModifierType::SHIFT_MASK);
            if shift {
                if ui.anchor.get().is_none() {
                    ui.anchor.set(Some((ui.row.get(), ui.ch.get())));
                }
            } else {
                ui.anchor.set(None);
            }
            ui.row.set(row);
            ui.ch.set(ch);
            ui.field.set(field);
            ui.area.queue_draw();
        });
        let ui = self.clone();
        drag.connect_drag_update(move |g, dx, dy| {
            if dx.abs() + dy.abs() < 4. {
                return;
            }
            let Some((x, y)) = g.start_point() else { return };
            let (row, ch, _) = ui.at(x + dx, y + dy);
            if ui.anchor.get().is_none() {
                ui.anchor.set(Some((ui.row.get(), ui.ch.get())));
            }
            ui.row.set(row);
            ui.ch.set(ch);
            ui.area.queue_draw();
        });
        self.area.add_controller(drag);

        let paned = gtk::Paned::new(gtk::Orientation::Horizontal);
        paned.set_start_child(Some(&side_scroll));
        paned.set_end_child(Some(&self.scroll));
        paned.set_resize_start_child(false);
        paned.set_shrink_start_child(false);
        paned.set_vexpand(true);
        page.append(&paned);
        page.append(&self.info);
        let ui = self.clone();
        page.connect_unmap(move |_| ui.stop());
        self.rebuild();
        self.update_info();
        self.resize();
        let area = self.area.clone();
        glib::idle_add_local_once(move || {
            area.grab_focus();
        });
        page
    }
}
pub(super) fn volume_text(v: u8) -> String {
    match v {
        0 => "··".into(),
        0x10..=0x50 => format!("{:02X}", v - 0x10),
        _ => format!(
            "{}{:X}",
            ['-', '+', 'd', 'u', 'S', 'V', 'P', 'L', 'R', 'M']
                .get((v >> 4) as usize - 6)
                .copied()
                .unwrap_or('?'),
            v & 15
        ),
    }
}
pub(super) fn clear(w: &impl IsA<gtk::Widget>) {
    let w = w.as_ref();
    while let Some(c) = w.first_child() {
        if let Some(lb) = w.downcast_ref::<gtk::ListBox>() {
            lb.remove(&c);
        } else if let Some(b) = w.downcast_ref::<gtk::Box>() {
            b.remove(&c);
        } else {
            c.unparent();
        }
    }
}
