use super::*;

impl Ui {
    pub(super) fn key(
        self: &Rc<Self>,
        keyval: gdk::Key,
        code: u32,
        state: gdk::ModifierType,
    ) -> glib::Propagation {
        use gdk::Key;
        let ctrl = state.contains(gdk::ModifierType::CONTROL_MASK);
        let shift = state.contains(gdk::ModifierType::SHIFT_MASK);
        let rows = self.rows() as isize;
        match keyval {
            Key::Up | Key::Down if ctrl => {
                let d = if keyval == Key::Up { 1 } else { -1 } * if shift { 12 } else { 1 };
                self.transpose(d);
            }
            Key::Up => self.go(-1, 0, shift),
            Key::Down => self.go(1, 0, shift),
            Key::Page_Up if ctrl => self.select_pos(self.pos.get().saturating_sub(1)),
            Key::Page_Down if ctrl => self.select_pos(self.pos.get() + 1),
            Key::Page_Up => self.go(-16, 0, shift),
            Key::Page_Down => self.go(16, 0, shift),
            Key::Home => self.go(-rows, 0, shift),
            Key::End => self.go(rows, 0, shift),
            Key::Left => self.go(0, -1, shift),
            Key::Right => self.go(0, 1, shift),
            Key::Tab => self.go(0, FIELDS.len() as isize - self.field.get() as isize, false),
            Key::ISO_Left_Tab => self.go(
                0,
                -(self.field.get() as isize) - if self.field.get() == 0 { FIELDS.len() as isize } else { 0 },
                false,
            ),
            Key::Escape => {
                self.anchor.set(None);
                self.stop();
                self.area.queue_draw();
            }
            Key::space => {
                if self.playing.get().is_some() {
                    self.stop()
                } else {
                    self.play(false)
                }
            }
            Key::Return | Key::KP_Enter => self.play(true),
            Key::Delete | Key::KP_Delete => self.clear(),
            Key::BackSpace => self.shift_rows(false),
            Key::Insert => self.shift_rows(true),
            Key::KP_Multiply => self.set_octave(self.octave.get() + 1),
            Key::KP_Divide => self.set_octave(self.octave.get().saturating_sub(1)),
            _ if ctrl => match keyval.to_unicode().map(|c| c.to_ascii_lowercase()) {
                Some('c') => self.copy(false),
                Some('x') => self.copy(true),
                Some('v') => self.paste(),
                Some('a') => {
                    self.anchor.set(Some((0, 0)));
                    self.row.set(rows as usize - 1);
                    self.ch.set(self.song.borrow().channels - 1);
                    self.area.queue_draw();
                }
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
            _ => return self.type_key(code),
        }
        glib::Propagation::Stop
    }
    pub(super) fn type_key(self: &Rc<Self>, code: u32) -> glib::Propagation {
        let field = self.field.get();
        if field == 0 {
            let note = if code == KEY_OFF_CODE {
                Some(KEY_OFF)
            } else {
                PIANO
                    .iter()
                    .find(|p| p.0 == code)
                    .map(|p| self.octave.get() * 12 + p.1 + 1)
                    .filter(|&n| n <= 96)
            };
            let Some(note) = note else {
                return glib::Propagation::Proceed;
            };
            let inst = self.inst.get();
            let has = !self.song.borrow().instruments.is_empty();
            self.set_cell(|c, _| {
                c[0] = note;
                if note != KEY_OFF && has {
                    c[1] = inst as u8;
                }
            });
            self.hear(note, inst);
            self.advance();
            return glib::Propagation::Stop;
        }
        // Champ instrument : un chiffre de 0 à 9 choisit l’instrument de la case, puis on descend.
        let digit = match code {
            10..=18 => Some(code as usize - 9),
            19 => Some(0),
            _ => None,
        };
        let Some(d) = digit else {
            return glib::Propagation::Proceed;
        };
        let count = self.song.borrow().instruments.len();
        if d > count {
            return glib::Propagation::Proceed;
        }
        self.set_cell(|c, _| c[1] = d as u8);
        self.advance();
        self.area.queue_draw();
        glib::Propagation::Stop
    }
    pub(super) fn clear(self: &Rc<Self>) {
        let (r0, r1, c0, c1) = self.selection();
        let (p, field, whole) = (self.pattern(), self.field.get(), self.anchor.get().is_some());
        self.edit(|s| {
            for row in r0..=r1 {
                for ch in c0..=c1 {
                    let mut c = s.patterns[p].get(row, ch);
                    if whole {
                        c = [0; 5];
                    } else {
                        match field {
                            0 => (c[0], c[1]) = (0, 0),
                            1 | 2 => c[1] = 0,
                            3 | 4 => c[2] = 0,
                            _ => (c[3], c[4]) = (0, 0),
                        }
                    }
                    s.patterns[p].set(row, ch, c);
                }
            }
        });
        if !whole {
            self.advance();
        }
    }
    /// Inser : pousse la piste vers le bas ; Retour arrière : la remonte.
    pub(super) fn shift_rows(self: &Rc<Self>, insert: bool) {
        let (p, row, ch) = (self.pattern(), self.row.get(), self.ch.get());
        self.edit(|s| {
            let pat = &mut s.patterns[p];
            let rows = pat.rows;
            let col: Vec<[u8; 5]> = (0..rows).map(|r| pat.get(r, ch)).collect();
            for r in row..rows {
                let v = if insert {
                    if r == row {
                        [0; 5]
                    } else {
                        col[r - 1]
                    }
                } else {
                    col.get(r + 1).copied().unwrap_or([0; 5])
                };
                pat.set(r, ch, v);
            }
        });
        if !insert {
            self.go(-1, 0, false);
        }
    }
    pub(super) fn copy(self: &Rc<Self>, cut: bool) {
        let (r0, r1, c0, c1) = self.selection();
        let p = self.pattern();
        let data = {
            let s = self.song.borrow();
            (r0..=r1)
                .flat_map(|r| (c0..=c1).map(move |c| (r, c)))
                .map(|(r, c)| s.patterns[p].get(r, c))
                .collect()
        };
        self.clip.replace(Some((r1 - r0 + 1, c1 - c0 + 1, data)));
        self.st
            .status
            .set_text(&format!("{} lignes × {} pistes copiées", r1 - r0 + 1, c1 - c0 + 1));
        if cut {
            let field = self.field.get();
            if self.anchor.get().is_none() {
                self.anchor.set(Some((r0, c0)));
            }
            self.clear();
            self.anchor.set(None);
            self.field.set(field);
        }
    }
    pub(super) fn paste(self: &Rc<Self>) {
        let Some((rows, chans, data)) = self.clip.borrow().clone() else {
            return;
        };
        let (p, row, ch) = (self.pattern(), self.row.get(), self.ch.get());
        let inst_count = self.song.borrow().instruments.len() as u8;
        self.edit(|s| {
            let (maxr, maxc) = (s.patterns[p].rows, s.channels);
            for r in 0..rows {
                for c in 0..chans {
                    if row + r < maxr && ch + c < maxc {
                        let mut v = data[r * chans + c];
                        if v[1] > inst_count {
                            v[1] = 0;
                        }
                        s.patterns[p].set(row + r, ch + c, v);
                    }
                }
            }
        });
    }
    pub(super) fn transpose(self: &Rc<Self>, d: i32) {
        let (r0, r1, c0, c1) = self.selection();
        let p = self.pattern();
        self.edit(|s| {
            for row in r0..=r1 {
                for ch in c0..=c1 {
                    let mut c = s.patterns[p].get(row, ch);
                    if (1..=96).contains(&c[0]) {
                        c[0] = (c[0] as i32 + d).clamp(1, 96) as u8;
                        s.patterns[p].set(row, ch, c);
                    }
                }
            }
        });
    }
    pub(super) fn set_octave(&self, o: u8) {
        self.octave.set(o.min(7));
        for (spin, key) in self.spins.borrow().iter() {
            if *key == "octave" {
                spin.set_value(self.octave.get() as f64);
            }
        }
    }
    pub(super) fn select_pos(self: &Rc<Self>, pos: usize) {
        let len = self.song.borrow().order.len();
        self.pos.set(pos.min(len - 1));
        self.clamp();
        self.fill_orders();
        self.fill_pattern();
        self.resize();
        self.area.queue_draw();
    }
}
