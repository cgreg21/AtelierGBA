use super::*;

/// Couleur stable par instrument : même instrument, même teinte ; sans instrument, gris.
fn inst_color(inst: u8) -> (f64, f64, f64) {
    if inst == 0 {
        return (0.6, 0.6, 0.6);
    }
    let h = (inst as f64 * 137.508) % 360.;
    let (s, l): (f64, f64) = (0.6, 0.6);
    let c = (1. - (2. * l - 1.).abs()) * s;
    let x = c * (1. - ((h / 60.) % 2. - 1.).abs());
    let m = l - c / 2.;
    let (r, g, b) = match (h / 60.) as u32 {
        0 => (c, x, 0.),
        1 => (x, c, 0.),
        2 => (0., c, x),
        3 => (0., x, c),
        4 => (x, 0., c),
        _ => (c, 0., x),
    };
    (r + m, g + m, b + m)
}

impl Ui {
    pub(super) fn pattern(&self) -> usize {
        let s = self.song.borrow();
        s.order[self.pos.get().min(s.order.len() - 1)]
    }
    pub(super) fn rows(&self) -> usize {
        self.song.borrow().patterns[self.pattern()].rows
    }
    pub(super) fn x0(&self) -> f64 {
        10. + 4. * self.cw.get()
    }
    pub(super) fn chw(&self) -> f64 {
        CHARS * self.cw.get() + 14.
    }
    pub(super) fn y(&self, row: usize) -> f64 {
        LH * (row as f64 + 1.) + 2.
    }
    /// Lignes et pistes sélectionnées, bornes comprises.
    pub(super) fn selection(&self) -> (usize, usize, usize, usize) {
        let (r, c) = (self.row.get(), self.ch.get());
        let (ar, ac) = self.anchor.get().unwrap_or((r, c));
        (r.min(ar), r.max(ar), c.min(ac), c.max(ac))
    }
    pub(super) fn save(self: &Rc<Self>) {
        self.history.replace(module::value(&self.song.borrow()));
        self.update_info();
        self.resize();
        self.area.queue_draw();
    }
    pub(super) fn edit(self: &Rc<Self>, f: impl FnOnce(&mut Song)) {
        self.history.checkpoint();
        f(&mut self.song.borrow_mut());
        self.clamp();
        self.save();
    }
    /// Après un changement de structure : listes et réglages reconstruits.
    pub(super) fn edit_all(self: &Rc<Self>, f: impl FnOnce(&mut Song)) {
        self.edit(f);
        self.rebuild();
    }
    pub(super) fn clamp(&self) {
        let s = self.song.borrow();
        self.pos.set(self.pos.get().min(s.order.len() - 1));
        let rows = s.patterns[s.order[self.pos.get()]].rows;
        self.row.set(self.row.get().min(rows - 1));
        self.ch.set(self.ch.get().min(s.channels - 1));
        self.inst.set(self.inst.get().clamp(1, s.instruments.len().max(1)));
        if let Some((r, c)) = self.anchor.get() {
            self.anchor.set(Some((r.min(rows - 1), c.min(s.channels - 1))));
        }
    }
    /// Relit le morceau (annuler, rétablir).
    pub(super) fn reload(self: &Rc<Self>) {
        if let Some(s) = module::parse(&self.history.value()) {
            self.song.replace(s);
        }
        self.clamp();
        self.rebuild();
        self.update_info();
        self.resize();
        self.area.queue_draw();
    }
    pub(super) fn rebuild(self: &Rc<Self>) {
        self.lock.set(true);
        {
            let s = self.song.borrow();
            for (spin, key) in self.spins.borrow().iter() {
                match *key {
                    "speed" => spin.set_value(s.speed as f64),
                    "bpm" => spin.set_value(s.bpm as f64),
                    "channels" => spin.set_value(s.channels as f64),
                    _ => (),
                }
            }
        }
        self.lock.set(false);
        self.fill_orders();
        self.fill_pattern();
        self.fill_instruments();
        self.fill_props();
    }
    pub(super) fn update_info(&self) {
        let s = self.song.borrow();
        let t = module::duration(&s);
        self.info.set_text(&format!(
            "{} pistes · {} motifs · {} instruments · {:.0} Kio d’échantillons · {}:{:02}",
            s.channels,
            s.patterns.len(),
            s.instruments.len(),
            module::sample_bytes(&s) as f64 / 1024.,
            t as u64 / 60,
            t as u64 % 60
        ));
    }
    pub(super) fn resize(&self) {
        let s = self.song.borrow();
        let rows = s.patterns[s.order[self.pos.get().min(s.order.len() - 1)]].rows;
        self.area
            .set_content_width((self.x0() + s.channels as f64 * self.chw() + 8.) as i32);
        self.area.set_content_height((self.y(rows) + 6.) as i32);
    }
    pub(super) fn draw(&self, c: &cairo::Context, w: f64) {
        let palette = theme::Palette::from(&self.area);
        c.select_font_face("monospace", cairo::FontSlant::Normal, cairo::FontWeight::Normal);
        c.set_font_size(13.);
        if let Ok(e) = c.text_extents("0") {
            if (e.x_advance() - self.cw.get()).abs() > 0.01 {
                self.cw.set(e.x_advance());
                self.resize();
            }
        }
        let cw = self.cw.get();
        let s = self.song.borrow();
        let pat = &s.patterns[s.order[self.pos.get().min(s.order.len() - 1)]];
        let adj = self.scroll.vadjustment();
        let (top, page) = (adj.value(), adj.page_size().max(LH * 4.));
        let first = ((top / LH) as usize).saturating_sub(1);
        let last = (((top + page) / LH) as usize + 1).min(pat.rows);
        let (x0, chw) = (self.x0(), self.chw());
        let width = (x0 + s.channels as f64 * chw).max(w);
        crate::editor::color(c, palette.shade(0.04));
        c.paint().ok();
        let (r0, r1, c0, c1) = self.selection();
        let playing = self.playing.get().filter(|p| p.0 == self.pos.get()).map(|p| p.1);
        let text = |c: &cairo::Context, x: f64, y: f64, t: &str| {
            c.move_to(x, y + LH * 0.72);
            c.show_text(t).ok();
        };
        for row in first..last {
            let y = self.y(row);
            let shade = if row % 16 == 0 {
                0.15
            } else if row % 4 == 0 {
                0.09
            } else {
                0.04
            };
            if shade > 0.05 {
                crate::editor::color(c, palette.shade(shade));
                c.rectangle(0., y, width, LH);
                c.fill().ok();
            }
            if playing == Some(row) {
                let g = palette.success;
                c.set_source_rgba(g.red() as f64, g.green() as f64, g.blue() as f64, 0.35);
                c.rectangle(0., y, width, LH);
                c.fill().ok();
            }
            if row == self.row.get() {
                let a = palette.accent;
                c.set_source_rgba(a.red() as f64, a.green() as f64, a.blue() as f64, 0.22);
                c.rectangle(0., y, width, LH);
                c.fill().ok();
            }
            if self.anchor.get().is_some() && (r0..=r1).contains(&row) {
                let a = palette.accent;
                c.set_source_rgba(a.red() as f64, a.green() as f64, a.blue() as f64, 0.4);
                c.rectangle(x0 + c0 as f64 * chw - 4., y, (c1 - c0 + 1) as f64 * chw, LH);
                c.fill().ok();
            }
            crate::editor::color(c, palette.shade(if row % 4 == 0 { 0.8 } else { 0.45 }));
            text(c, 6., y, &format!("{row:03}"));
            for ch in 0..s.channels {
                let x = x0 + ch as f64 * chw;
                let muted = self.mute.get() >> ch & 1 == 1;
                let [note, inst, ..] = pat.get(row, ch);
                // Une note tient jusqu’à la note suivante ou une fin (KEY_OFF) : la barre montre sa durée.
                if let Some(held) = self.held(self.pattern(), row, ch) {
                    let (r, g, b) = inst_color(held);
                    let (alpha, height) = if note != 0 { (0.7, LH - 2.) } else { (0.3, LH) };
                    c.set_source_rgba(r, g, b, alpha * if muted { 0.4 } else { 1. });
                    c.rectangle(x, y + if note != 0 { 1. } else { 0. }, chw - 8., height);
                    c.fill().ok();
                }
                if row == self.row.get() && ch == self.ch.get() {
                    let (off, len) = FIELDS[self.field.get()];
                    crate::editor::color(c, theme::rgb(palette.accent));
                    c.rectangle(x + off * cw - 1., y + 1., len * cw + 2., LH - 2.);
                    c.fill().ok();
                }
                let dim = if muted { 0.35 } else { 1. };
                let paint = |c: &cairo::Context, rgb: u32, empty: bool| {
                    let f = |v: u32| (v & 255) as f64 / 255.;
                    let a = if empty { 0.3 * dim } else { dim };
                    c.set_source_rgba(f(rgb >> 16), f(rgb >> 8), f(rgb), a);
                };
                paint(c, theme::rgb(palette.fg), note == 0);
                text(c, x, y, &module::note_name(note));
                paint(c, 0x6fa8f0, inst == 0);
                text(
                    c,
                    x + 4. * cw,
                    y,
                    &if inst == 0 {
                        "··".into()
                    } else {
                        format!("{inst:02X}")
                    },
                );
                crate::editor::color(c, palette.shade(0.2));
                c.rectangle(x + chw - 8., y, 1., LH);
                c.fill().ok();
            }
        }
        // En-tête fixe en haut de la vue : un clic coupe ou rétablit la piste.
        crate::editor::color(c, palette.shade(0.12));
        c.rectangle(0., top, width, LH + 2.);
        c.fill().ok();
        for ch in 0..s.channels {
            let x = x0 + ch as f64 * chw;
            let muted = self.mute.get() >> ch & 1 == 1;
            crate::editor::color(c, if muted { palette.shade(0.4) } else { palette.shade(0.9) });
            text(
                c,
                x,
                top + 1.,
                &format!("Piste {}{}", ch + 1, if muted { " · muette" } else { "" }),
            );
        }
        crate::editor::color(c, palette.shade(0.6));
        text(c, 6., top + 1., "Lig");
    }
    pub(super) fn moved(&self) {
        let adj = self.scroll.vadjustment();
        let y = self.y(self.row.get());
        if y - LH < adj.value() {
            adj.set_value(y - LH - 2.);
        } else if y + LH > adj.value() + adj.page_size() {
            adj.set_value(y + LH - adj.page_size() + 4.);
        }
        let h = self.scroll.hadjustment();
        let x = self.x0() + self.ch.get() as f64 * self.chw();
        if x < h.value() + self.x0() {
            h.set_value((x - self.x0()).max(0.));
        } else if x + self.chw() > h.value() + h.page_size() {
            h.set_value(x + self.chw() - h.page_size());
        }
        self.area.queue_draw();
    }
    pub(super) fn go(&self, row: isize, field: isize, shift: bool) {
        if shift && self.anchor.get().is_none() {
            self.anchor.set(Some((self.row.get(), self.ch.get())));
        } else if !shift {
            self.anchor.set(None);
        }
        let rows = self.rows() as isize;
        self.row
            .set((self.row.get() as isize + row).clamp(0, rows - 1) as usize);
        if field != 0 {
            let channels = self.song.borrow().channels as isize;
            let n = FIELDS.len() as isize;
            let pos = (self.ch.get() as isize * n + self.field.get() as isize + field).clamp(0, channels * n - 1);
            self.ch.set(pos as usize / n as usize);
            self.field.set(pos as usize % n as usize);
        }
        self.moved();
    }
    pub(super) fn advance(&self) {
        let rows = self.rows();
        self.row.set((self.row.get() + self.step.get()).min(rows - 1));
        self.moved();
    }
    pub(super) fn at(&self, x: f64, y: f64) -> (usize, usize, usize) {
        let s = self.song.borrow();
        let row = (((y - 2.) / LH) as isize - 1).clamp(0, self.rows() as isize - 1) as usize;
        let rel = x - self.x0();
        let ch = (rel / self.chw()).floor().clamp(0., s.channels as f64 - 1.) as usize;
        let chars = (rel - ch as f64 * self.chw()) / self.cw.get();
        let field = FIELDS.iter().rposition(|(off, _)| chars >= *off - 0.5).unwrap_or(0);
        (row, ch, field)
    }
    /// Instrument de la note qui sonne sur cette case, ou None si la voie est silencieuse.
    pub(super) fn held(&self, p: usize, row: usize, ch: usize) -> Option<u8> {
        let s = self.song.borrow();
        let pat = &s.patterns[p];
        for r in (0..=row).rev() {
            let c = pat.get(r, ch);
            if c[0] == KEY_OFF {
                return None;
            }
            if c[0] != 0 {
                return Some(c[1]);
            }
        }
        None
    }
    /// Clic sur une case : vide → nouvelle note ; note ou fin → effacée ;
    /// case d’une note qui sonne → la note s’arrête ici.
    pub(super) fn toggle(self: &Rc<Self>) {
        let (p, row, ch) = (self.pattern(), self.row.get(), self.ch.get());
        let cell = self.song.borrow().patterns[p].get(row, ch);
        let ends_here = cell[0] == 0 && self.held(p, row, ch).is_some();
        let note = self.octave.get() * 12 + 1;
        let inst = self.inst.get() as u8;
        let has = self.song.borrow().instruments.len() > 0;
        let mut placed = false;
        self.edit(|s| {
            let mut c = s.patterns[p].get(row, ch);
            if c[0] != 0 {
                c[0] = 0;
                c[1] = 0;
            } else if ends_here {
                c[0] = KEY_OFF;
                c[1] = 0;
            } else {
                c[0] = note;
                if has {
                    c[1] = inst;
                }
                placed = true;
            }
            s.patterns[p].set(row, ch, c);
        });
        if placed {
            self.hear(note, inst as usize);
        }
    }
    pub(super) fn set_cell(self: &Rc<Self>, f: impl FnOnce(&mut [u8; 5], &Song)) {
        let (p, row, ch) = (self.pattern(), self.row.get(), self.ch.get());
        self.edit(|s| {
            let mut c = s.patterns[p].get(row, ch);
            f(&mut c, s);
            s.patterns[p].set(row, ch, c);
        });
    }
    pub(super) fn hear(&self, note: u8, inst: usize) {
        if note == 0 || note == KEY_OFF {
            return;
        }
        let s = self.song.borrow();
        if inst == 0 || inst > s.instruments.len() || self.playing.get().is_some() {
            return;
        }
        let _ = self.notes.play(module::preview_note(&s, inst, note));
    }
}
