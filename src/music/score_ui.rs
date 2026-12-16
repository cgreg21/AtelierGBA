//! Éditeur de musique façon rouleau : hauteurs en lignes, temps en colonnes, sons en bas.
//! Le morceau est une partition de notes libres (`services::score`), annulable.
use super::*;
use crate::module;
use crate::services::score::{self, Score};

mod canvas;
mod input;
mod playback;

struct Ui {
    st: Rc<Studio>,
    title: String,
    history: Rc<tools::History>,
    score: RefCell<Score>,
    /// Case active : (temps, hauteur).
    cursor: Cell<(usize, u8)>,
    /// Piste active : celle qui reçoit les notes posées.
    sel: Cell<usize>,
    area: gtk::DrawingArea,
    scroll: gtk::ScrolledWindow,
    sounds: gtk::Box,
    tempo: gtk::Scale,
    bpm_label: gtk::Label,
    info: gtk::Label,
    player: audio_edit::Player,
    generation: Cell<u32>,
    playing: Cell<Option<usize>>,
    grab: Cell<input::Grab>,
    origin: Cell<(usize, u8)>,
    /// Case survolée par la souris, pour l’aperçu de la note.
    hover: Cell<Option<(usize, u8)>>,
    grab_note: Cell<(usize, usize, usize)>,
    grab_snap: RefCell<Option<Score>>,
    grab_moved: Cell<bool>,
    /// Largeur d’un temps à l’écran, en pixels.
    zoom: Cell<f64>,
    /// Lecture en boucle.
    loop_on: Cell<bool>,
    length_spin: gtk::SpinButton,
}

pub fn page(st: &Rc<Studio>, name: &str) -> gtk::Box {
    let history = tools::History::new(st, "musique", name);
    let score = score::read(&history.value()).unwrap_or_else(|| Score::new(module::new_song().instruments));
    let area = gtk::DrawingArea::new();
    area.set_focusable(true);
    area.set_can_focus(true);
    let scroll = gtk::ScrolledWindow::builder()
        .child(&area)
        .hexpand(true)
        .vexpand(true)
        .build();
    let tempo = gtk::Scale::with_range(gtk::Orientation::Horizontal, 32., 255., 1.);
    tempo.set_draw_value(false);
    tempo.set_size_request(160, -1);
    tempo.set_value(score.bpm as f64);
    let length_spin = gtk::SpinButton::with_range(1., 512., 1.);
    length_spin.set_value(score.length as f64);
    let ui = Rc::new(Ui {
        st: st.clone(),
        title: name.trim_end_matches(".musique").to_owned(),
        history,
        score: RefCell::new(score),
        cursor: Cell::new((0, 60)),
        sel: Cell::new(0),
        area,
        scroll,
        sounds: row(10),
        tempo,
        bpm_label: label("", "section-title"),
        info: label("", "hint"),
        player: audio_edit::Player::default(),
        generation: Cell::new(0),
        playing: Cell::new(None),
        grab: Cell::new(input::Grab::None),
        origin: Cell::new((0, 60)),
        hover: Cell::new(None),
        grab_note: Cell::new((0, 0, 0)),
        grab_snap: RefCell::new(None),
        grab_moved: Cell::new(false),
        zoom: Cell::new(canvas::CW_DEFAULT),
        loop_on: Cell::new(false),
        length_spin,
    });
    ui.build()
}

impl Ui {
    fn build(self: &Rc<Self>) -> gtk::Box {
        let page = col(12);
        page.set_margin_start(18);
        page.set_margin_end(18);
        page.set_margin_top(14);
        page.set_margin_bottom(14);
        page.append(&self.header());
        page.append(&self.scroll);
        page.append(&self.sound_bar());
        page.append(&self.help_strip());
        let ui = self.clone();
        self.area.set_draw_func(move |_, c, w, _| ui.draw(c, w as f64));
        let area = self.area.clone();
        self.scroll.vadjustment().connect_value_changed(move |_| area.queue_draw());
        let keys = gtk::EventControllerKey::new();
        let ui = self.clone();
        keys.connect_key_pressed(move |_, keyval, _, state| ui.key(keyval, state));
        self.area.add_controller(keys);
        self.gestures();
        let wheel = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
        let ui = self.clone();
        wheel.connect_scroll(move |c, _, dy| {
            if c.current_event_state().contains(gdk::ModifierType::CONTROL_MASK) {
                ui.zoom_by(if dy < 0. { 1.2 } else { 1. / 1.2 });
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
        self.area.add_controller(wheel);
        let motion = gtk::EventControllerMotion::new();
        let ui = self.clone();
        motion.connect_motion(move |_, x, y| {
            let cell = Some(ui.at(x, y));
            if ui.hover.get() != cell {
                ui.hover.set(cell);
                ui.area.queue_draw();
            }
        });
        let ui = self.clone();
        motion.connect_leave(move |_| {
            ui.hover.set(None);
            ui.area.queue_draw();
        });
        self.area.add_controller(motion);
        self.resize();
        self.update_info();
        self.refresh_sidebar();
        self.area.queue_draw();
        let ui = self.clone();
        glib::idle_add_local_once(move || {
            ui.area.grab_focus();
            // Le rouleau s’ouvre autour du do central.
            let v = ui.scroll.vadjustment();
            v.set_value((ui.y(72) - 160.).max(0.));
        });
        page
    }

    fn header(self: &Rc<Self>) -> gtk::Box {
        let bar = row(10);
        bar.add_css_class("score-header");
        let names = col(0);
        names.append(&label(&self.title, "section-title"));
        names.append(&label("Le papier défile : chaque trou est une note", "hint"));
        bar.append(&names);
        bar.append(&grow());
        let play = gtk::Button::with_label("▶ Jouer");
        play.add_css_class("transport");
        play.add_css_class("suggested-action");
        play.set_tooltip_text(Some("Jouer la partition · Espace"));
        let ui = self.clone();
        play.connect_clicked(move |_| ui.play());
        bar.append(&play);
        let stop = gtk::Button::with_label("Stop");
        stop.add_css_class("transport");
        let ui = self.clone();
        stop.connect_clicked(move |_| ui.stop());
        bar.append(&stop);
        let ui = self.clone();
        self.history.buttons(&bar, move || ui.reload());
        bar.append(&label("Vitesse", "hint"));
        let ui = self.clone();
        self.tempo.connect_value_changed(move |s| {
            let v = s.value().round() as u8;
            if v == ui.score.borrow().bpm {
                return;
            }
            ui.edit(|sc| {
                sc.bpm = v;
                true
            });
        });
        bar.append(&self.tempo);
        bar.append(&self.bpm_label);
        let zoom_out = gtk::Button::with_label("−");
        zoom_out.set_tooltip_text(Some("Dézoomer (Ctrl + molette)"));
        let ui = self.clone();
        zoom_out.connect_clicked(move |_| ui.zoom_by(1. / 1.25));
        let zoom_in = gtk::Button::with_label("+");
        zoom_in.set_tooltip_text(Some("Zoomer (Ctrl + molette)"));
        let ui = self.clone();
        zoom_in.connect_clicked(move |_| ui.zoom_by(1.25));
        bar.append(&zoom_out);
        bar.append(&zoom_in);
        let looped = gtk::ToggleButton::with_label("⟳ Boucle");
        looped.set_tooltip_text(Some("Rejouer le morceau en boucle"));
        let ui = self.clone();
        looped.connect_toggled(move |b| ui.loop_on.set(b.is_active()));
        bar.append(&looped);
        bar.append(&label("Fin", "hint"));
        self.length_spin.set_tooltip_text(Some("Fin de la musique, en temps"));
        let ui = self.clone();
        self.length_spin.connect_value_changed(move |s| {
            let v = s.value_as_int() as usize;
            if v == ui.score.borrow().length {
                return;
            }
            ui.edit(|sc| {
                sc.set_length(v);
                true
            });
            let (t, p) = ui.cursor.get();
            ui.move_cursor(t as isize, p as isize);
        });
        bar.append(&self.length_spin);
        let export = gtk::Button::with_label("Exporter .xm…");
        export.set_tooltip_text(Some("Exporter la partition en module XM"));
        let ui = self.clone();
        export.connect_clicked(move |b| ui.export_xm(b));
        bar.append(&export);
        bar
    }

    fn sound_bar(&self) -> gtk::Box {
        let bar = row(16);
        bar.add_css_class("sound-bar");
        bar.append(&label("Mes sons", "section-title"));
        bar.append(&self.sounds);
        bar.append(&grow());
        bar.append(&self.info);
        bar
    }

    /// Reconstruit les boutons de pistes. Un clic choisit la piste ; un second clic change son instrument.
    pub(super) fn refresh_sidebar(self: &Rc<Self>) {
        while let Some(child) = self.sounds.first_child() {
            self.sounds.remove(&child);
        }
        let s = self.score.borrow();
        let sel = self.sel.get();
        for (i, track) in s.tracks.iter().enumerate() {
            let chip_btn = gtk::Button::new();
            chip_btn.add_css_class("sound-chip");
            if i == sel {
                chip_btn.add_css_class("selected");
            }
            let line = row(8);
            line.append(&chip(track.inst));
            line.append(&label(&track.name, "sound-name"));
            chip_btn.set_child(Some(&line));
            let ui = self.clone();
            chip_btn.connect_clicked(move |_| {
                if ui.sel.get() == i {
                    ui.edit(|s| {
                        let n = s.instruments.len().max(1) as u8;
                        let track = &mut s.tracks[i];
                        track.inst = track.inst % n + 1;
                        true
                    });
                } else {
                    ui.sel.set(i);
                }
                ui.refresh_sidebar();
                ui.area.queue_draw();
            });
            self.sounds.append(&chip_btn);
        }
    }

    fn help_strip(&self) -> gtk::Box {
        let strip = row(24);
        strip.add_css_class("help-strip");
        let keys = [
            ("Clic", "poser ou retirer un trou"),
            ("Glisser", "déplacer (temps et hauteur)"),
            ("Bord droit", "allonger ou raccourcir"),
            ("Flèches", "déplacer le curseur"),
            ("Espace", "jouer / arrêter"),
        ];
        for (key, text) in keys {
            let item = row(8);
            item.append(&label(key, "key-chip"));
            item.append(&label(text, "hint"));
            strip.append(&item);
        }
        strip
    }

    fn save(self: &Rc<Self>) {
        let v = score::write(&self.score.borrow());
        self.history.replace(v);
        self.update_info();
        self.area.queue_draw();
    }

    /// Modification annulable : une étape par action.
    fn edit(self: &Rc<Self>, f: impl FnOnce(&mut Score) -> bool) {
        let before = self.score.borrow().clone();
        self.history.checkpoint();
        if !f(&mut self.score.borrow_mut()) {
            self.score.replace(before);
            return;
        }
        self.save();
    }

    fn update_info(&self) {
        let s = self.score.borrow();
        let notes: usize = s.tracks.iter().map(|t| t.notes.len()).sum();
        self.info.set_text(&format!("{} temps · {} notes", s.length, notes));
        self.bpm_label.set_text(&format!("{} BPM", s.bpm));
        self.length_spin.set_value(s.length as f64);
    }

    /// Change le zoom horizontal, puis garde le curseur visible.
    pub(super) fn zoom_by(self: &Rc<Self>, f: f64) {
        self.zoom.set((self.zoom.get() * f).clamp(16., 96.));
        self.resize();
        let (t, p) = self.cursor.get();
        self.move_cursor(t as isize, p as isize);
        self.area.queue_draw();
    }

    fn reload(self: &Rc<Self>) {
        if let Some(s) = score::read(&self.history.value()) {
            if s.check().is_ok() {
                let bpm = s.bpm as f64;
                self.score.replace(s);
                self.tempo.set_value(bpm);
            }
        }
        let (t, p) = self.cursor.get();
        self.move_cursor(t as isize, p as isize);
        self.resize();
        self.update_info();
        self.area.queue_draw();
    }
}

/// Pastille de la couleur d’un instrument.
fn chip(inst: u8) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.set_content_width(16);
    area.set_content_height(16);
    let (r, g, b) = canvas::inst_color(inst);
    area.set_draw_func(move |_, c, w, h| {
        c.set_source_rgb(r, g, b);
        canvas::rounded_rect(c, 0., 0., w as f64, h as f64, 5.);
        c.fill().ok();
    });
    area
}
