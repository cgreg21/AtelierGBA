//! Dessin du rouleau : hauteurs en lignes avec un clavier à gauche, temps en colonnes,
//! notes en barres colorées par instrument, ligne de lecture rouge.
use super::*;
use crate::module;
use crate::services::score::{PITCH_MAX, PITCH_MIN};
use gtk::cairo;
use std::f64::consts::{FRAC_PI_2, PI};

/// Largeur d’un temps, hauteur d’une hauteur, colonne du clavier, règle (pixels).
/// Largeur d’un temps par défaut ; le zoom la fait varier entre 16 et 96 pixels.
pub(super) const CW_DEFAULT: f64 = 40.;
pub(super) const RH: f64 = 44.;
pub(super) const KEYS_W: f64 = 170.;
pub(super) const RULER_H: f64 = 30.;
/// Hauteur d’une barre de note, centrée dans sa ligne.
const BAR_H: f64 = 26.;
/// Zone sensible au bord droit d’une note, en pixels.
pub(super) const EDGE: f64 = 12.;

const PAPER: (f64, f64, f64) = (0.95, 0.91, 0.80);
const PAPER_LINE: (f64, f64, f64) = (0.87, 0.82, 0.71);
const BEAT_LINE: (f64, f64, f64) = (0.76, 0.68, 0.52);
const INK: (f64, f64, f64) = (0.22, 0.15, 0.10);
const PLAYHEAD: (f64, f64, f64) = (0.80, 0.22, 0.22);
const KEYS_BG: (f64, f64, f64) = (0.16, 0.11, 0.09);
const KEY_WHITE: (f64, f64, f64) = (0.99, 0.98, 0.95);
const KEY_C: (f64, f64, f64) = (0.95, 0.80, 0.52);
/// Couleurs des instruments 1 à 4 : piano, basse, batterie, cordes.
const COLORS: [(f64, f64, f64); 4] = [(0.80, 0.31, 0.31), (0.24, 0.45, 0.66), (0.93, 0.65, 0.25), (0.32, 0.56, 0.36)];

pub(super) fn inst_color(inst: u8) -> (f64, f64, f64) {
    COLORS[(inst as usize).saturating_sub(1) % COLORS.len()]
}

pub(super) fn rounded_rect(c: &cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    c.new_sub_path();
    c.arc(x + w - r, y + r, r, -FRAC_PI_2, 0.);
    c.arc(x + w - r, y + h - r, r, 0., FRAC_PI_2);
    c.arc(x + r, y + h - r, r, FRAC_PI_2, PI);
    c.arc(x + r, y + r, r, PI, PI + FRAC_PI_2);
    c.close_path();
}

fn set(c: &cairo::Context, rgb: (f64, f64, f64)) {
    c.set_source_rgb(rgb.0, rgb.1, rgb.2);
}

impl Ui {
    /// Largeur d’un temps à l’écran, selon le zoom.
    pub(super) fn cw(&self) -> f64 {
        self.zoom.get()
    }

    pub(super) fn x(&self, t: usize) -> f64 {
        KEYS_W + t as f64 * self.cw()
    }

    /// Haut de la ligne de la hauteur `pitch` : les hautes notes sont en haut.
    pub(super) fn y(&self, pitch: u8) -> f64 {
        RULER_H + (PITCH_MAX - pitch) as f64 * RH
    }

    pub(super) fn total_h() -> f64 {
        RULER_H + (PITCH_MAX - PITCH_MIN + 1) as f64 * RH + 6.
    }

    /// Case visée par un point : (temps, hauteur), bornées à la partition.
    pub(super) fn at(&self, x: f64, y: f64) -> (usize, u8) {
        let s = self.score.borrow();
        let t = ((x - KEYS_W) / self.cw()).floor().clamp(0., s.length as f64 - 1.) as usize;
        let row = ((y - RULER_H) / RH).floor().clamp(0., (PITCH_MAX - PITCH_MIN) as f64) as u8;
        (t, PITCH_MAX - row)
    }

    pub(super) fn resize(&self) {
        let s = self.score.borrow();
        self.area.set_content_width((self.x(s.length) + 8.) as i32);
        self.area.set_content_height(Ui::total_h() as i32);
    }

    pub(super) fn draw(&self, c: &cairo::Context, w: f64) {
        c.select_font_face("sans-serif", cairo::FontSlant::Normal, cairo::FontWeight::Normal);
        c.set_font_size(12.);
        let s = self.score.borrow();
        let hadj = self.scroll.hadjustment();
        let vadj = self.scroll.vadjustment();
        let (left, top) = (hadj.value(), vadj.value());
        let width = self.x(s.length).max(w);
        let height = Ui::total_h().max(top + vadj.page_size());
        // Papier, lignes de hauteur, lignes de temps.
        set(c, PAPER);
        c.rectangle(0., 0., width, height);
        c.fill().ok();
        set(c, PAPER_LINE);
        for p in PITCH_MIN..=PITCH_MAX {
            c.rectangle(KEYS_W, self.y(p) + RH - 1., width, 1.);
            c.fill().ok();
        }
        for t in 0..s.length {
            if t % 4 == 0 {
                set(c, BEAT_LINE);
                c.rectangle(self.x(t) - 1., RULER_H, 2., height);
            } else {
                set(c, PAPER_LINE);
                c.rectangle(self.x(t), RULER_H, 1., height);
            }
            c.fill().ok();
        }
        // Notes : barres arrondies colorées par instrument.
        for track in &s.tracks {
            for n in &track.notes {
                let x0 = self.x(n.start) + 3.;
                let bw = n.len as f64 * self.cw() - 6.;
                let y0 = self.y(n.pitch) + (RH - BAR_H) / 2.;
                set(c, inst_color(track.inst));
                rounded_rect(c, x0, y0, bw, BAR_H, 8.);
                c.fill_preserve().ok();
                c.set_source_rgba(INK.0, INK.1, INK.2, 0.7);
                c.set_line_width(1.);
                c.stroke().ok();
            }
        }
        // Fin de la musique : la zone après la fin est grisée, avec un trait.
        let end_x = self.x(s.length);
        if end_x < width {
            c.set_source_rgba(0., 0., 0., 0.12);
            c.rectangle(end_x, RULER_H, width - end_x, height);
            c.fill().ok();
        }
        set(c, INK);
        c.rectangle(end_x - 1.5, 0., 3., height);
        c.fill().ok();
        // Aperçu : la case survolée montre en pâle où la note serait posée.
        let sel = self.sel.get();
        if let (Some((ht, hp)), Some(track)) = (self.hover.get(), s.tracks.get(sel)) {
            if s.hit(sel, ht, hp).is_none() {
                let (r, g, b) = inst_color(track.inst);
                c.set_source_rgba(r, g, b, 0.35);
                rounded_rect(c, self.x(ht) + 3., self.y(hp) + (RH - BAR_H) / 2., self.cw() - 6., BAR_H, 8.);
                c.fill().ok();
            }
        }
        // Curseur : contour sombre sur la case active.
        let (ct, cp) = self.cursor.get();
        set(c, INK);
        c.set_line_width(2.);
        rounded_rect(c, self.x(ct) + 1., self.y(cp) + 3., self.cw() - 2., RH - 6., 6.);
        c.stroke().ok();
        // Partition vide : une aide à la première note, au centre de la vue.
        if s.tracks.iter().all(|t| t.notes.is_empty()) {
            set(c, INK);
            c.set_font_size(16.);
            c.move_to(left + KEYS_W + 28., top + RULER_H + 90.);
            c.show_text("Clique dans le rouleau pour poser la première note").ok();
            c.set_font_size(13.);
            c.move_to(left + KEYS_W + 28., top + RULER_H + 116.);
            c.show_text("Un clic sur le clavier à gauche fait entendre la hauteur").ok();
        }
        // Tête de lecture : une ligne rouge sur toute la hauteur.
        let playing = self.playing.get();
        if let Some(p) = playing {
            let px = self.x(p) + self.cw() / 2.;
            set(c, PLAYHEAD);
            c.rectangle(px - 1.5, 0., 3., height);
            c.fill().ok();
        }
        // Clavier, collé à gauche pendant le défilement.
        set(c, KEYS_BG);
        c.rectangle(left, top, KEYS_W, height);
        c.fill().ok();
        for p in PITCH_MIN..=PITCH_MAX {
            let y = self.y(p);
            set(c, if p % 12 == 0 { KEY_C } else { KEY_WHITE });
            rounded_rect(c, left + 10., y + 2., KEYS_W - 20., RH - 4., 4.);
            c.fill().ok();
            set(c, (0.5, 0.42, 0.36));
            let name = module::note_name(p);
            let ext = c.text_extents(&name).map(|e| e.x_advance()).unwrap_or(24.);
            c.move_to(left + KEYS_W - 22. - ext, y + RH / 2. + 4.);
            c.show_text(&name).ok();
        }
        // Règle : numéros de mesure, collée en haut pendant le défilement.
        set(c, PAPER);
        c.rectangle(left, top, width, RULER_H);
        c.fill().ok();
        set(c, (0.75, 0.6, 0.4));
        for i in 0..(width / 18.) as usize {
            c.rectangle(i as f64 * 18. + 2., top + 3., 6., 6.);
            c.fill().ok();
        }
        set(c, INK);
        for t in (0..s.length).step_by(4) {
            c.move_to(self.x(t) + 4., top + RULER_H - 9.);
            c.show_text(&format!("{}", t / 4 + 1)).ok();
        }
        if let Some(p) = playing {
            let px = self.x(p) + self.cw() / 2.;
            set(c, PLAYHEAD);
            rounded_rect(c, px - 26., top + 3., 52., 20., 6.);
            c.fill().ok();
            c.set_source_rgb(1., 1., 1.);
            c.move_to(px - 20., top + 17.);
            c.show_text("lecture").ok();
        }
    }
}
