//! Glisser-déposer des notes : déplacer une note, ou étirer sa fin (la case KEY_OFF).
//! Pendant le geste, le morceau est reconstruit depuis un instantané ; l’annulation ne garde qu’une étape.
use super::*;

/// Ce que fait le geste en cours.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Grab {
    None,
    Move,
    Resize,
}

/// Largeur de la zone sensible au bord droit d’une case, en pixels.
pub(super) const EDGE: f64 = 14.;

impl Ui {
    /// Début du geste sur une case. `edge` : le clic est près du bord droit de la case.
    pub(super) fn grab_begin(&self, row: usize, ch: usize, edge: bool) {
        let p = self.pattern();
        let note_start = {
            let s = self.song.borrow();
            let cell = s.patterns[p].get(row, ch);
            cell[0] != 0 && cell[0] != KEY_OFF
        };
        let mode = if self.held(p, row, ch).is_none() {
            Grab::None
        } else if edge && self.is_end(p, row, ch) {
            Grab::Resize
        } else if note_start {
            Grab::Move
        } else {
            Grab::None
        };
        self.grab.set(mode);
        self.grab_start.set((row, ch));
        self.grab_moved.set(false);
        *self.grab_snap.borrow_mut() = (mode != Grab::None).then(|| self.song.borrow().clone());
    }
    /// Vrai si la case est la dernière d’une note qui sonne.
    fn is_end(&self, p: usize, row: usize, ch: usize) -> bool {
        let rows = self.song.borrow().patterns[p].rows;
        row + 1 >= rows || self.held(p, row + 1, ch).is_none()
    }
    /// Pointeur déplacé : applique le geste sur l’instantané de départ.
    pub(super) fn grab_update(self: &Rc<Self>, row: usize, ch: usize) {
        let mode = self.grab.get();
        if mode == Grab::None {
            return;
        }
        let (r0, c0) = self.grab_start.get();
        let dr = row as isize - r0 as isize;
        let dc = ch as isize - c0 as isize;
        if dr == 0 && dc == 0 {
            return;
        }
        let Some(snap) = self.grab_snap.borrow().clone() else { return };
        if !self.grab_moved.get() {
            // La première vraie modification enregistre l’état d’avant le geste.
            self.history.checkpoint();
            self.grab_moved.set(true);
        }
        self.song.replace(snap);
        let p = self.pattern();
        match mode {
            Grab::Move => self.move_note(p, r0, c0, dr, dc),
            Grab::Resize => self.resize_note(p, r0, c0, dr),
            Grab::None => (),
        }
        self.clamp();
        self.save();
    }
    /// Fin du geste. Un clic sans glissement bascule la case (sauf avec Maj).
    pub(super) fn grab_end(self: &Rc<Self>, moved: bool, shift: bool) {
        self.grab.set(Grab::None);
        *self.grab_snap.borrow_mut() = None;
        if !moved && !shift {
            self.toggle();
        }
        self.area.queue_draw();
    }
    /// Déplace la note de (r0, c0) de (dr, dc), avec sa fin si elle en a une.
    fn move_note(&self, p: usize, r0: usize, c0: usize, dr: isize, dc: isize) {
        let mut s = self.song.borrow_mut();
        let chans = s.channels as isize;
        let pat = &mut s.patterns[p];
        let rows = pat.rows;
        let cell = pat.get(r0, c0);
        if cell[0] == 0 || cell[0] == KEY_OFF {
            return;
        }
        let mut end = r0 + 1;
        while end < rows && pat.get(end, c0)[0] == 0 {
            end += 1;
        }
        let has_end = end < rows && pat.get(end, c0)[0] == KEY_OFF;
        let (nr, nc) = (r0 as isize + dr, c0 as isize + dc);
        if nr < 0 || nr >= rows as isize || nc < 0 || nc >= chans {
            return;
        }
        let (nr, nc) = (nr as usize, nc as usize);
        if pat.get(nr, nc)[0] != 0 {
            return;
        }
        pat.set(r0, c0, [0; 5]);
        if has_end {
            pat.set(end, c0, [0; 5]);
        }
        pat.set(nr, nc, cell);
        if has_end {
            let ne = nr + (end - r0);
            if ne < rows && pat.get(ne, nc)[0] == 0 {
                pat.set(ne, nc, [KEY_OFF, 0, 0, 0, 0]);
            }
        }
    }
    /// Étire ou raccourcit la note qui se termine en `r0`, de `dr` lignes.
    fn resize_note(&self, p: usize, r0: usize, c0: usize, dr: isize) {
        let mut s = self.song.borrow_mut();
        let pat = &mut s.patterns[p];
        let rows = pat.rows;
        let mut st = r0;
        while st > 0 && pat.get(st, c0)[0] == 0 {
            st -= 1;
        }
        if pat.get(st, c0)[0] == 0 || pat.get(st, c0)[0] == KEY_OFF {
            return;
        }
        let old_end = r0 + 1;
        if old_end < rows && pat.get(old_end, c0)[0] == KEY_OFF {
            pat.set(old_end, c0, [0; 5]);
        }
        // La note ne peut pas dépasser la donnée suivante de la voie.
        let mut limit = st + 1;
        while limit < rows && pat.get(limit, c0)[0] == 0 {
            limit += 1;
        }
        let want = (old_end as isize + dr).clamp(st as isize + 1, limit as isize) as usize;
        if want < rows && pat.get(want, c0)[0] == 0 {
            pat.set(want, c0, [KEY_OFF, 0, 0, 0, 0]);
        }
    }
}
