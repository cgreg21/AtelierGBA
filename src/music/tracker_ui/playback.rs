use super::*;

impl Ui {
    pub(super) fn play(self: &Rc<Self>, single: bool) {
        self.stop();
        let song = self.song.borrow().clone();
        let options = module::Options {
            start: self.pos.get(),
            single,
            mute: self.mute.get(),
            seconds: 600,
        };
        let generation = self.generation.get();
        self.st.status.set_text("Préparation de l’écoute…");
        let ui = self.clone();
        glib::spawn_future_local(async move {
            let Ok(r) = gtk::gio::spawn_blocking(move || module::render(&song, &options)).await else {
                return;
            };
            if ui.generation.get() != generation {
                return;
            }
            let total = r.wav.len() - 44;
            if let Err(e) = ui.player.play(r.wav) {
                ui.st.status.set_text(&format!("Lecture impossible · {e}"));
                return;
            }
            ui.st.status.set_text("Lecture · Espace ou Échap pour arrêter");
            let start = Instant::now();
            let rows = r.rows;
            let w = ui.clone();
            glib::timeout_add_local(std::time::Duration::from_millis(30), move || {
                if w.generation.get() != generation {
                    return glib::ControlFlow::Break;
                }
                let at = (start.elapsed().as_secs_f64() * module::RATE) as usize;
                if at >= total {
                    w.playing.set(None);
                    w.area.queue_draw();
                    return glib::ControlFlow::Break;
                }
                let i = rows.partition_point(|r| r.2 <= at).saturating_sub(1);
                if let Some(&(ord, row, _)) = rows.get(i) {
                    if w.playing.get() != Some((ord, row)) {
                        w.playing.set(Some((ord, row)));
                        if w.follow.get() {
                            if ord != w.pos.get() {
                                w.select_pos(ord);
                            }
                            let h = w.scroll.hadjustment();
                            let x = w.cell_x(row);
                            if x < h.value() + w.x0() || x + w.chw() > h.value() + h.page_size() {
                                h.set_value(x - h.page_size() / 3.);
                            }
                        }
                        w.area.queue_draw();
                    }
                }
                glib::ControlFlow::Continue
            });
        });
    }
    pub(super) fn stop(&self) {
        self.generation.set(self.generation.get() + 1);
        self.player.stop();
        self.notes.stop();
        if self.playing.take().is_some() {
            self.st.status.set_text("Lecture arrêtée");
        }
        self.area.queue_draw();
    }
    pub(super) fn fill_orders(self: &Rc<Self>) {
        self.lock.set(true);
        clear(&self.orders);
        let s = self.song.borrow();
        for (i, &p) in s.order.iter().enumerate() {
            let l = label(
                &format!("{i:02}   motif {p:02}   {} lignes", s.patterns[p].rows),
                "body",
            );
            l.set_xalign(0.);
            self.orders.append(&l);
            if i == self.pos.get() {
                if let Some(r) = self.orders.row_at_index(i as i32) {
                    self.orders.select_row(Some(&r));
                }
            }
        }
        self.lock.set(false);
    }
    pub(super) fn fill_pattern(self: &Rc<Self>) {
        clear(&self.pattern_box);
        let (count, current, rows) = {
            let s = self.song.borrow();
            (s.patterns.len(), self.pattern(), self.rows())
        };
        let line = row(6);
        line.append(&label("Motif", "muted"));
        let pick = gtk::SpinButton::with_range(0., (count - 1) as f64, 1.);
        pick.set_value(current as f64);
        pick.set_tooltip_text(Some("Motif joué à cette position"));
        let ui = self.clone();
        pick.connect_value_changed(move |b| {
            let (pos, v) = (ui.pos.get(), b.value_as_int() as usize);
            if v != ui.pattern() {
                ui.edit(|s| s.order[pos] = v);
                ui.fill_orders();
            }
        });
        line.append(&pick);
        line.append(&label("Lignes", "muted"));
        let len = gtk::SpinButton::with_range(1., 256., 1.);
        len.set_value(rows as f64);
        let ui = self.clone();
        len.connect_value_changed(move |b| {
            let (p, v) = (ui.pattern(), b.value_as_int() as usize);
            if v != ui.rows() {
                ui.edit(|s| {
                    s.patterns[p].rows = v;
                    s.patterns[p].steps.retain(|st| (st.0 as usize) < v);
                });
                ui.fill_orders();
            }
        });
        line.append(&len);
        self.pattern_box.append(&line);
    }
    pub(super) fn order_buttons(self: &Rc<Self>) -> gtk::Box {
        let bar = row(2);
        type Act = fn(&mut Song, usize) -> usize;
        let acts: [(&str, &str, Act); 6] = [
            ("+", "Répéter le motif à la position suivante", |s, p| {
                s.order.insert(p + 1, s.order[p]);
                p + 1
            }),
            ("Nouveau", "Nouveau motif vide après cette position", |s, p| {
                let rows = s.patterns[s.order[p]].rows;
                s.patterns.push(module::Pattern::empty(rows));
                s.order.insert(p + 1, s.patterns.len() - 1);
                p + 1
            }),
            ("Cloner", "Copie de ce motif, modifiable à part", |s, p| {
                let copy = s.patterns[s.order[p]].clone();
                s.patterns.push(copy);
                s.order.insert(p + 1, s.patterns.len() - 1);
                p + 1
            }),
            ("−", "Retirer cette position de l’ordre", |s, p| {
                if s.order.len() > 1 {
                    s.order.remove(p);
                }
                p.min(s.order.len() - 1)
            }),
            ("↑", "Monter la position", |s, p| {
                if p > 0 {
                    s.order.swap(p, p - 1);
                    p - 1
                } else {
                    p
                }
            }),
            ("↓", "Descendre la position", |s, p| {
                if p + 1 < s.order.len() {
                    s.order.swap(p, p + 1);
                    p + 1
                } else {
                    p
                }
            }),
        ];
        for (caption, tip, act) in acts {
            let b = gtk::Button::with_label(caption);
            b.set_tooltip_text(Some(tip));
            let ui = self.clone();
            b.connect_clicked(move |_| {
                let full = ui.song.borrow().patterns.len() >= 128;
                if full && matches!(caption, "Nouveau" | "Cloner") {
                    ui.st.status.set_text("128 motifs au plus");
                    return;
                }
                if ui.song.borrow().order.len() >= 256 && matches!(caption, "+" | "Nouveau" | "Cloner") {
                    ui.st.status.set_text("256 positions au plus");
                    return;
                }
                let pos = ui.pos.get();
                let mut next = pos;
                ui.edit(|s| next = act(s, pos));
                ui.pos.set(next);
                ui.clamp();
                ui.fill_orders();
                ui.fill_pattern();
                ui.resize();
                ui.area.queue_draw();
            });
            bar.append(&b);
        }
        bar
    }
    pub(super) fn fill_instruments(self: &Rc<Self>) {
        self.lock.set(true);
        clear(&self.instruments);
        let s = self.song.borrow();
        for (i, inst) in s.instruments.iter().enumerate() {
            let len = inst.samples().len();
            let l = label(
                &format!(
                    "{:02X}  {}  ·  {}",
                    i + 1,
                    if inst.name.is_empty() { "—" } else { &inst.name },
                    if len == 0 {
                        "vide".into()
                    } else if len < 1024 {
                        format!("{len} o")
                    } else {
                        format!("{:.1} Kio", len as f64 / 1024.)
                    }
                ),
                "body",
            );
            l.set_xalign(0.);
            l.set_ellipsize(gtk::pango::EllipsizeMode::End);
            self.instruments.append(&l);
        }
        if let Some(r) = self.instruments.row_at_index(self.inst.get() as i32 - 1) {
            self.instruments.select_row(Some(&r));
        }
        self.lock.set(false);
    }
}
