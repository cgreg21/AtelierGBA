use super::*;

/// Largeur d’un temps (une ligne du morceau) et hauteur d’une piste, en pixels.
const CW: f64 = 44.;
const RH: f64 = 44.;
/// Colonne des noms de piste à gauche, règle des temps en haut.
const LABEL_W: f64 = 96.;
const RULER_H: f64 = 24.;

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

/// Rectangle aux coins arrondis, chemin prêt à remplir.
fn rounded_rect(c: &cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    use std::f64::consts::{FRAC_PI_2, PI};
    c.new_sub_path();
    c.arc(x + w - r, y + r, r, -FRAC_PI_2, 0.);
    c.arc(x + w - r, y + h - r, r, 0., FRAC_PI_2);
    c.arc(x + r, y + h - r, r, FRAC_PI_2, PI);
    c.arc(x + r, y + r, r, PI, PI + FRAC_PI_2);
    c.close_path();
}

impl Ui {
    pub(super) fn pattern(&self) -> usize {
        let s = self.song.borrow();
        s.order[self.pos.get().min(s.order.len() - 1)]
    }
    pub(super) fn rows(&self) -> usize {
        self.song.borrow().patterns[self.pattern()].rows
    }
    /// Abscisse du bord gauche de la grille des temps.
    pub(super) fn x0(&self) -> f64 {
        LABEL_W
    }
    /// Largeur d’une case (un temps).
    pub(super) fn chw(&self) -> f64 {
        CW
    }
    /// Ordonnée du haut de la première piste.
    pub(super) fn y0(&self) -> f64 {
        RULER_H
    }
    pub(super) fn cell_x(&self, row: usize) -> f64 {
        self.x0() + row as f64 * CW
    }
    pub(super) fn lane_y(&self, ch: usize) -> f64 {
        self.y0() + ch as f64 * RH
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
        let rows = self.rows();
        let channels = self.song.borrow().channels;
        self.area
            .set_content_width((self.cell_x(rows) + 8.) as i32);
        self.area
            .set_content_height((self.lane_y(channels) + 6.) as i32);
    }
    pub(super) fn draw(&self, c: &cairo::Context, w: f64) {
        let palette = theme::Palette::from(&self.area);
        c.select_font_face("monospace", cairo::FontSlant::Normal, cairo::FontWeight::Normal);
        c.set_font_size(13.);
        if let Ok(e) = c.text_extents("0") {
            self.cw.set(e.x_advance());
        }
        let s = self.song.borrow();
        let pat = &s.patterns[s.order[self.pos.get().min(s.order.len() - 1)]];
        let hadj = self.scroll.hadjustment();
        let vadj = self.scroll.vadjustment();
        let (left, top) = (hadj.value(), vadj.value());
        let (page_w, page_h) = (hadj.page_size().max(CW * 4.), vadj.page_size().max(RH * 2.));
        let first = ((left - LABEL_W).max(0.) / CW) as usize;
        let last = (((left + page_w) / CW) as usize + 1).min(pat.rows);
        let width = self.cell_x(pat.rows).max(w);
        let height = self.lane_y(s.channels).max(top + page_h);
        crate::editor::color(c, palette.shade(0.04));
        c.rectangle(0., 0., width, height);
        c.fill().ok();
        let (r0, r1, c0, c1) = self.selection();
        let playing = self.playing.get().filter(|p| p.0 == self.pos.get()).map(|p| p.1);
        let accent = palette.accent;
        let fill = |c: &cairo::Context, x: f64, y: f64, w: f64, h: f64, rgba: (f64, f64, f64, f64)| {
            c.set_source_rgba(rgba.0, rgba.1, rgba.2, rgba.3);
            c.rectangle(x, y, w, h);
            c.fill().ok();
        };
        let text = |c: &cairo::Context, x: f64, y: f64, t: &str| {
            c.move_to(x, y + LH * 0.72);
            c.show_text(t).ok();
        };
        // Colonnes de temps : ombrage par mesure, lecture, sélection.
        for row in first..last {
            let x = self.cell_x(row);
            let shade = if row % 16 == 0 {
                0.15
            } else if row % 4 == 0 {
                0.09
            } else {
                0.04
            };
            if shade > 0.05 {
                let rgb = palette.shade(shade);
                fill(c, x, RULER_H, CW, height, (
                    (rgb >> 16 & 255) as f64 / 255.,
                    (rgb >> 8 & 255) as f64 / 255.,
                    (rgb & 255) as f64 / 255.,
                    1.,
                ));
            }
            if playing == Some(row) {
                let g = palette.success;
                fill(c, x, RULER_H, CW, height, (g.red() as f64, g.green() as f64, g.blue() as f64, 0.35));
            }
            if row == self.row.get() {
                fill(c, x, RULER_H, CW, height, (accent.red() as f64, accent.green() as f64, accent.blue() as f64, 0.22));
            }
        }
        // Pistes : cases, notes, durées, curseur.
        for ch in 0..s.channels {
            let y = self.lane_y(ch);
            let muted = self.mute.get() >> ch & 1 == 1;
            let dim = if muted { 0.35 } else { 1. };
            for row in first..last {
                let x = self.cell_x(row);
                let [note, inst, ..] = pat.get(row, ch);
                if self.anchor.get().is_some() && (r0..=r1).contains(&row) && (c0..=c1).contains(&ch) {
                    fill(c, x, y, CW, RH, (accent.red() as f64, accent.green() as f64, accent.blue() as f64, 0.4));
                }
                // Une note tient jusqu’à la note suivante ou une fin (KEY_OFF) : la barre montre sa durée.
                if let Some(held) = self.held(self.pattern(), row, ch) {
                    let (r, g, b) = inst_color(held);
                    if note != 0 {
                        // Début de note : bloc plein et arrondi.
                        c.set_source_rgba(r, g, b, 0.95 * dim);
                        rounded_rect(c, x + 3., y + 4., CW - 6., RH - 8., 8.);
                        c.fill().ok();
                    } else {
                        // Suite de la note : bande plus claire.
                        fill(c, x, y + 8., CW, RH - 16., (r, g, b, 0.35 * dim));
                    }
                }
                if row == self.row.get() && ch == self.ch.get() {
                    let top_half = self.field.get() == 0;
                    let fy = if top_half { y } else { y + RH / 2. };
                    crate::editor::color(c, theme::rgb(palette.accent));
                    c.rectangle(x, fy + 1., CW - 2., RH / 2. - 2.);
                    c.fill().ok();
                }
                // Texte seulement sur les débuts de note : nom et instrument, sur le bloc coloré.
                if note != 0 && note != KEY_OFF {
                    c.set_source_rgba(0.1, 0.08, 0.1, 0.9 * dim);
                    text(c, x + 9., y + RH / 2. - LH / 2., &module::note_name(note));
                    if inst != 0 {
                        c.set_source_rgba(0.1, 0.08, 0.1, 0.6 * dim);
                        text(c, x + CW - 24., y + RH / 2. - LH / 2., &format!("{inst:02X}"));
                    }
                }
                crate::editor::color(c, palette.shade(0.1));
                c.rectangle(x + CW - 1., y, 1., RH);
                c.fill().ok();
            }
            crate::editor::color(c, palette.shade(0.2));
            c.rectangle(0., y + RH - 1., width, 1.);
            c.fill().ok();
        }
        // Règle des temps : collée en haut de la vue.
        crate::editor::color(c, palette.shade(0.12));
        c.rectangle(left, top, width.min(page_w + CW), RULER_H);
        c.fill().ok();
        for row in first..last {
            if row % 4 == 0 {
                crate::editor::color(c, palette.shade(0.8));
                text(c, self.cell_x(row) + 4., top + 1., &format!("{}", row / 4 + 1));
            }
        }
        // Noms des pistes : collés à gauche ; un clic coupe ou rétablit la piste.
        crate::editor::color(c, palette.shade(0.12));
        c.rectangle(left, 0., LABEL_W, height);
        c.fill().ok();
        for ch in 0..s.channels {
            let y = self.lane_y(ch);
            let muted = self.mute.get() >> ch & 1 == 1;
            crate::editor::color(c, if muted { palette.shade(0.4) } else { palette.shade(0.9) });
            text(
                c,
                left + 6.,
                y + RH / 2. - LH / 2.,
                &format!("Piste {}{}", ch + 1, if muted { " · muette" } else { "" }),
            );
        }
    }
    pub(super) fn moved(&self) {
        let h = self.scroll.hadjustment();
        let x = self.cell_x(self.row.get());
        if x < h.value() + self.x0() {
            h.set_value((x - self.x0()).max(0.));
        } else if x + CW > h.value() + h.page_size() {
            h.set_value(x + CW - h.page_size());
        }
        let adj = self.scroll.vadjustment();
        let y = self.lane_y(self.ch.get());
        if y < adj.value() + RULER_H {
            adj.set_value((y - RULER_H).max(0.));
        } else if y + RH > adj.value() + adj.page_size() {
            adj.set_value(y + RH - adj.page_size());
        }
        self.area.queue_draw();
    }
    /// Déplace le curseur de `dr` temps et de `dc` pistes ; Maj étend la sélection.
    pub(super) fn go(&self, dr: isize, dc: isize, shift: bool) {
        if shift && self.anchor.get().is_none() {
            self.anchor.set(Some((self.row.get(), self.ch.get())));
        } else if !shift {
            self.anchor.set(None);
        }
        let rows = self.rows() as isize;
        let channels = self.song.borrow().channels as isize;
        self.row
            .set((self.row.get() as isize + dr).clamp(0, rows - 1) as usize);
        self.ch
            .set((self.ch.get() as isize + dc).clamp(0, channels - 1) as usize);
        self.moved();
    }
    pub(super) fn advance(&self) {
        let rows = self.rows();
        self.row.set((self.row.get() + self.step.get()).min(rows - 1));
        self.moved();
    }
    /// Case visée par un point : (temps, piste, champ). Champ 0 = note (moitié haute), 1 = instrument.
    pub(super) fn at(&self, x: f64, y: f64) -> (usize, usize, usize) {
        let s = self.song.borrow();
        let row = ((x - self.x0()) / CW).floor().clamp(0., self.rows() as f64 - 1.) as usize;
        let ch = ((y - self.y0()) / RH).floor().clamp(0., s.channels as f64 - 1.) as usize;
        let field = if y - self.lane_y(ch) < RH / 2. { 0 } else { 1 };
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
