//! Lecture et export : le morceau est rendu en arrière-plan, la tête de lecture suit le son.
use super::*;
use crate::module;
use crate::services::score;
use super::canvas::KEYS_W;
use std::time::Instant;

impl Ui {
    /// Fait entendre une note seule de la piste, si rien ne joue.
    pub(super) fn preview(&self, track: usize, pitch: u8) {
        if self.playing.get().is_some() {
            return;
        }
        let song = score::to_song(&self.score.borrow());
        let inst = self.score.borrow().tracks[track].inst as usize;
        let wav = module::preview_note(&song, inst, pitch);
        let _ = self.player.play(wav);
    }

    /// Fait défiler la vue pour garder la tête de lecture visible.
    fn follow(&self, t: usize) {
        let h = self.scroll.hadjustment();
        let x = self.x(t);
        if x < h.value() + KEYS_W || x + self.cw() > h.value() + h.page_size() {
            h.set_value((x - KEYS_W - 80.).max(0.));
        }
    }

    pub(super) fn play(self: &Rc<Self>) {
        self.stop();
        let song = score::to_song(&self.score.borrow());
        let options = module::Options {
            start: 0,
            single: false,
            mute: 0,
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
            let loop_wav = r.wav.clone();
            if let Err(e) = ui.player.play(r.wav) {
                ui.st.status.set_text(&format!("Lecture impossible · {e}"));
                return;
            }
            ui.st.status.set_text("Lecture · Espace ou Échap pour arrêter");
            let started = Cell::new(Instant::now());
            let rows = r.rows;
            let w = ui.clone();
            glib::timeout_add_local(std::time::Duration::from_millis(30), move || {
                if w.generation.get() != generation {
                    return glib::ControlFlow::Break;
                }
                let at = (started.get().elapsed().as_secs_f64() * module::RATE) as usize;
                if at >= total && w.loop_on.get() {
                    // En boucle : on relance le même rendu depuis le début.
                    let _ = w.player.play(loop_wav.clone());
                    started.set(Instant::now());
                    return glib::ControlFlow::Continue;
                }
                if at >= total {
                    w.playing.set(None);
                    w.area.queue_draw();
                    return glib::ControlFlow::Break;
                }
                let i = rows.partition_point(|r| r.2 <= at).saturating_sub(1);
                if let Some(&(_, row, _)) = rows.get(i) {
                    if w.playing.get() != Some(row) {
                        w.playing.set(Some(row));
                        w.follow(row);
                        w.area.queue_draw();
                    }
                }
                glib::ControlFlow::Continue
            });
        });
    }

    pub(super) fn stop(self: &Rc<Self>) {
        self.generation.set(self.generation.get() + 1);
        self.player.stop();
        if self.playing.take().is_some() {
            self.st.status.set_text("Lecture arrêtée");
        }
        self.area.queue_draw();
    }

    pub(super) fn export_xm(self: &Rc<Self>, b: &gtk::Button) {
        let song = score::to_song(&self.score.borrow());
        let bytes = module::xm(&song);
        let parent = b.root().and_downcast::<gtk::Window>();
        let dialog = gtk::FileChooserNative::new(
            Some("Exporter le morceau en XM"),
            parent.as_ref(),
            gtk::FileChooserAction::Save,
            Some("Enregistrer"),
            Some("Annuler"),
        );
        dialog.set_current_name(&format!("{}.xm", self.title));
        let st = self.st.clone();
        dialog.connect_response(move |d, r| {
            if r != gtk::ResponseType::Accept {
                return;
            }
            if let Some(path) = d.file().and_then(|f| f.path()) {
                match std::fs::write(&path, &bytes) {
                    Ok(()) => st.status.set_text("Module XM exporté"),
                    Err(e) => st.status.set_text(&format!("Export impossible · {e}")),
                }
            }
        });
        dialog.show();
    }
}
