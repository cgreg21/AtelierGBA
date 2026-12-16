//! Souris et clavier : poser, déplacer (temps et hauteur) et allonger les notes ; jouer, annuler.
use super::canvas::{EDGE, KEYS_W, RH, RULER_H};
use super::*;
use crate::services::score::{PITCH_MAX, PITCH_MIN};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Grab {
    None,
    Move,
    Resize,
}

impl Ui {
    pub(super) fn gestures(self: &Rc<Self>) {
        let drag = gtk::GestureDrag::new();
        let ui = self.clone();
        drag.connect_drag_begin(move |_, x, y| {
            ui.area.grab_focus();
            let (t, p) = ui.at(x, y);
            ui.cursor.set((t, p));
            ui.grab.set(Grab::None);
            // Le clavier collé à gauche ne pose rien : il sert seulement à repérer une hauteur.
            if x < ui.scroll.hadjustment().value() + KEYS_W {
                ui.preview(ui.sel.get(), p);
                ui.area.queue_draw();
                return;
            }
            ui.origin.set((t, p));
            ui.grab_moved.set(false);
            let track = ui.sel.get();
            let note = {
                let s = ui.score.borrow();
                s.hit(track, t, p).map(|i| {
                    let n = &s.tracks[track].notes[i];
                    (n.start, n.len)
                })
            };
            if let Some((start, len)) = note {
                let mode = if x > ui.x(start + len) - EDGE { Grab::Resize } else { Grab::Move };
                ui.grab.set(mode);
                ui.grab_note.set((track, start, len));
            }
            *ui.grab_snap.borrow_mut() = Some(ui.score.borrow().clone());
            ui.refresh_sidebar();
            ui.area.queue_draw();
        });
        let ui = self.clone();
        drag.connect_drag_update(move |g, dx, dy| {
            let mode = ui.grab.get();
            if mode == Grab::None || dx.abs() + dy.abs() < 4. {
                return;
            }
            let Some((x, y)) = g.start_point() else { return };
            let (t, p) = ui.at(x + dx, y + dy);
            let (t0, p0) = ui.origin.get();
            let (dt, dp) = (t as isize - t0 as isize, p as isize - p0 as isize);
            let (track, start, len) = ui.grab_note.get();
            let Some(snap) = ui.grab_snap.borrow().clone() else { return };
            let mut next = snap;
            let ok = match mode {
                Grab::Move => next.move_note(track, start, dt, dp),
                Grab::Resize => next.resize_note(track, start, (len as isize + dt).max(1) as usize),
                Grab::None => false,
            };
            if ok && next != *ui.score.borrow() {
                if !ui.grab_moved.get() {
                    ui.history.checkpoint();
                    ui.grab_moved.set(true);
                }
                ui.score.replace(next);
                ui.save();
            }
        });
        let ui = self.clone();
        drag.connect_drag_end(move |_, dx, dy| {
            let moved = dx.abs() + dy.abs() >= 4.;
            ui.grab.set(Grab::None);
            *ui.grab_snap.borrow_mut() = None;
            if moved {
                return;
            }
            // Simple clic : retire la note sous le curseur, ou en pose une sur la piste active.
            let (t, p) = ui.cursor.get();
            let track = ui.sel.get();
            let exists = ui.score.borrow().hit(track, t, p).is_some();
            let placed = !exists
                && ui.score.borrow().is_free(track, t, 1, None);
            ui.edit(|s| {
                if exists {
                    s.remove_at(track, t, p).is_some()
                } else {
                    s.put(track, t, 1, p).is_some()
                }
            });
            if placed {
                ui.preview(track, p);
            }
        });
        self.area.add_controller(drag);
    }

    pub(super) fn key(self: &Rc<Self>, keyval: gdk::Key, state: gdk::ModifierType) -> glib::Propagation {
        use gdk::Key;
        let (t, p) = self.cursor.get();
        let (t, p) = (t as isize, p as isize);
        let track = self.sel.get();
        let ctrl = state.contains(gdk::ModifierType::CONTROL_MASK);
        match keyval {
            Key::Left => self.move_cursor(t - 1, p),
            Key::Right => self.move_cursor(t + 1, p),
            Key::Up => self.move_cursor(t, p + 1),
            Key::Down => self.move_cursor(t, p - 1),
            Key::space => {
                if self.playing.get().is_some() {
                    self.stop()
                } else {
                    self.play()
                }
            }
            Key::Escape => self.stop(),
            Key::Delete | Key::BackSpace => {
                let (t, p) = (t as usize, p as u8);
                self.edit(|s| s.remove_at(track, t, p).is_some())
            }
            _ if ctrl => match keyval.to_unicode().map(|ch| ch.to_ascii_lowercase()) {
                Some('z') => {
                    if self.history.restore(false) {
                        self.reload();
                    }
                }
                Some('y') => {
                    if self.history.restore(true) {
                        self.reload();
                    }
                }
                _ => return glib::Propagation::Proceed,
            },
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    }

    /// Déplace le curseur, borné à la partition, et le garde visible.
    pub(super) fn move_cursor(self: &Rc<Self>, t: isize, p: isize) {
        let length = self.score.borrow().length as isize;
        let t = t.clamp(0, length - 1) as usize;
        let p = p.clamp(PITCH_MIN as isize, PITCH_MAX as isize) as u8;
        self.cursor.set((t, p));
        let h = self.scroll.hadjustment();
        let x = self.x(t);
        if x < h.value() + KEYS_W {
            h.set_value((x - KEYS_W).max(0.));
        } else if x + self.cw() > h.value() + h.page_size() {
            h.set_value(x + self.cw() - h.page_size());
        }
        let v = self.scroll.vadjustment();
        let y = self.y(p);
        if y < v.value() + RULER_H {
            v.set_value((y - RULER_H).max(0.));
        } else if y + RH > v.value() + v.page_size() {
            v.set_value(y + RH - v.page_size());
        }
        self.refresh_sidebar();
        self.area.queue_draw();
    }
}
