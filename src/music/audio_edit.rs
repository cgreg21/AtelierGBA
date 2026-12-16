use super::*;
use serde_json::json;
use std::{
    io::Write,
    ops::Range,
    process::{Child, Command, Stdio},
};

pub fn export(v: &Value, music: bool) -> Vec<u8> {
    match (music, v.is_object()) {
        (true, _) => tracker::module(v),
        (false, true) => tracker::sample(v),
        (false, false) => wav(&bytes(v), false),
    }
}

// Accept only modules we can reproduce.
fn decode_mod(b: &[u8]) -> Option<Value> {
    let count = *b.get(950)? as usize;
    if !(1..=16).contains(&count) || b.len() < 1084 + count * 1024 {
        return None;
    }
    let mut tracks = vec![vec![]; 3];
    let mut instruments = [0, 1, 2];
    let mut volumes = [32; 3];
    for pat in 0..count {
        for row in 0..16 {
            for ch in 0..3 {
                let i = 1084 + pat * 1024 + row * 16 + ch * 4;
                let period = u16::from_be_bytes([b[i], b[i + 1]]);
                let mut note = 0;
                if period != 0 {
                    note = project::PERIOD.iter().position(|&x| x == period)?;
                    let inst = b[i + 2] >> 4;
                    if !(1..=3).contains(&inst) {
                        return None;
                    }
                    instruments[ch] = inst - 1;
                    if b[i + 2] & 15 == 12 {
                        volumes[ch] = b[i + 3];
                    }
                }
                tracks[ch].push(note);
            }
        }
    }
    let v = json!({"bpm":b[1099],"tracks":tracks,"instruments":instruments,"volumes":volumes});
    if !tracker::valid(&v) {
        return None;
    }
    (export(&v, true) == b).then_some(v)
}
pub fn import_mod(b: &gtk::Button, h: Rc<tools::History>, update: Rc<dyn Fn()>, status: gtk::Label) {
    let d = gtk::FileChooserNative::new(
        Some("Ouvrir un MOD Atelier GBA"),
        b.root().and_downcast::<gtk::Window>().as_ref(),
        gtk::FileChooserAction::Open,
        None,
        None,
    );
    let filter = gtk::FileFilter::new();
    filter.add_pattern("*.mod");
    filter.add_pattern("*.MOD");
    d.add_filter(&filter);
    d.connect_response(move |d, r| {
        if r != gtk::ResponseType::Accept {
            return;
        }
        let data = d.file().and_then(|f| f.path()).and_then(|p| {
            let meta = std::fs::metadata(&p).ok()?;
            if !meta.is_file() || meta.len() > 18000 {
                return None;
            }
            decode_mod(&std::fs::read(p).ok()?)
        });
        if let Some(v) = data {
            h.checkpoint();
            h.replace(v);
            update();
            status.set_text("MOD importé · Annuler pour revenir");
        } else {
            status.set_text("MOD non compatible · seuls les modules exportés par Atelier GBA sont pris en charge");
        }
    });
    d.show();
}

#[derive(Clone, Copy)]
pub enum Effect {
    Trim,
    Reverse,
    FadeIn,
    FadeOut,
    Normalize,
    Silence,
}
pub fn process(v: &Value, range: Range<usize>, fx: Effect) -> Option<Value> {
    let mut data = bytes(&v["pcm"]);
    let selected = data.get_mut(range.clone())?;
    if selected.is_empty() {
        return None;
    }
    let last = selected.len().saturating_sub(1).max(1);
    match fx {
        Effect::Trim => data = selected.to_vec(),
        Effect::Reverse => selected.reverse(),
        Effect::Silence => selected.fill(128),
        Effect::FadeIn | Effect::FadeOut => {
            for (i, s) in selected.iter_mut().enumerate() {
                let weight = if matches!(fx, Effect::FadeIn) { i } else { last - i };
                *s = (128 + (*s as i32 - 128) * weight as i32 / last as i32) as u8;
            }
        }
        Effect::Normalize => {
            let peak = selected.iter().map(|&x| x.abs_diff(128)).max()?.max(1);
            for s in selected {
                *s = (128 + (*s as i32 - 128) * 127 / peak as i32) as u8;
            }
        }
    }
    Some(json!({"pcm":data,"gain":v["gain"]}))
}
pub type Selection = Rc<Cell<Option<(usize, usize)>>>;
pub fn range(sel: &Selection, len: usize) -> Range<usize> {
    match sel.get() {
        Some((a, b)) if a != b && a.max(b) <= len => a.min(b)..a.max(b),
        _ => 0..len,
    }
}
pub fn wave_tools(
    panel: &gtk::Box,
    area: &gtk::DrawingArea,
    h: Rc<tools::History>,
    sel: Selection,
    refresh: Rc<dyn Fn()>,
    line: &gtk::Box,
) {
    let info = label("Glisser sur l’onde pour sélectionner", "hint");
    let clear = gtk::Button::with_label("Tout");
    let (a, s, l) = (area.downgrade(), sel.clone(), info.clone());
    clear.connect_clicked(move |_| {
        s.set(None);
        l.set_text("Onde entière");
        if let Some(a) = a.upgrade() {
            a.queue_draw();
        }
    });
    line.append(&clear);
    for (caption, fx) in [
        ("Rogner", Effect::Trim),
        ("Fondu +", Effect::FadeIn),
        ("Fondu −", Effect::FadeOut),
        ("Normaliser", Effect::Normalize),
        ("Inverser", Effect::Reverse),
        ("Silence", Effect::Silence),
    ] {
        let button = gtk::Button::with_label(caption);
        let (hist, s, update, l) = (h.clone(), sel.clone(), refresh.clone(), info.clone());
        button.connect_clicked(move |_| {
            let v = hist.value();
            let Some(pcm) = v["pcm"].as_array() else { return };
            let Some(next) = process(&v, range(&s, pcm.len()), fx) else {
                return;
            };
            if next != v {
                hist.checkpoint();
                hist.replace(next);
                update();
                l.set_text("Onde entière");
            }
        });
        line.append(&button);
    }
    panel.append(line);
    line.append(&info);
    let drag = gtk::GestureDrag::new();
    let start = Rc::new(Cell::new(0.));
    let (x, s, l, a) = (start.clone(), sel.clone(), info.clone(), area.downgrade());
    drag.connect_drag_begin(move |_, px, _| {
        x.set(px);
        s.set(None);
        l.set_text("Onde entière");
        if let Some(a) = a.upgrade() {
            a.queue_draw();
        }
    });
    let a = area.downgrade();
    drag.connect_drag_update(move |_, dx, _| {
        let Some(a) = a.upgrade() else { return };
        let Some(len) = h.value()["pcm"].as_array().map(Vec::len) else {
            return;
        };
        let pos = |x: f64| ((x / a.width().max(1) as f64).clamp(0., 1.) * len as f64).round() as usize;
        sel.set(Some((pos(start.get()), pos(start.get() + dx))));
        let r = range(&sel, len);
        info.set_text(&format!("{:.1} – {:.1} ms", r.start as f64 / 16., r.end as f64 / 16.));
        a.queue_draw();
    });
    area.add_controller(drag);
}

#[derive(Default)]
pub struct Player(RefCell<Option<Child>>);
impl Player {
    pub fn stop(&self) {
        if let Some(mut child) = self.0.borrow_mut().take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
    pub fn play(&self, data: Vec<u8>) -> std::io::Result<()> {
        self.stop();
        let mut child = Command::new("aplay").arg("-q").stdin(Stdio::piped()).spawn()?;
        let mut pipe = child.stdin.take().unwrap();
        std::thread::spawn(move || {
            let _ = pipe.write_all(&data);
        });
        self.0.replace(Some(child));
        Ok(())
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        self.stop();
    }
}
pub fn transport(
    bar: &gtk::Box,
    h: Rc<tools::History>,
    name: &str,
    music: bool,
    voice: Rc<Cell<usize>>,
    pat: Rc<Cell<usize>>,
    sel: Selection,
    status: gtk::Label,
) {
    let play = gtk::Button::with_label("▶ Écouter");
    let stop = gtk::Button::with_label("■ Arrêter");
    let scope = gtk::ComboBoxText::new();
    if music {
        for t in ["Morceau", "Motif", "Piste solo", "Motif solo"] {
            scope.append_text(t);
        }
        scope.set_active(Some(0));
        bar.append(&scope);
    }
    let player = Rc::new(Player::default());
    let (p, hist, msg) = (player.clone(), h.clone(), status.clone());
    play.connect_clicked(move |_| {
        let v = hist.value();
        let data = if music {
            let mut song = v.clone();
            let mode = scope.active().unwrap_or(0);
            for i in 0..3 {
                let track = &mut song["tracks"][i];
                if mode % 2 == 1 {
                    let j = pat.get() * 16;
                    *track = json!(&track.as_array().unwrap()[j..j + 16]);
                }
                if mode >= 2 && i != voice.get() {
                    track.as_array_mut().unwrap().fill(0.into());
                }
            }
            tracker::preview(&song)
        } else if v.is_object() {
            let b = tracker::sample(&v);
            let samples = &b[44..];
            tracker::pcm(&samples[range(&sel, samples.len())])
        } else {
            wav(&bytes(&v), false)
        };
        if let Err(e) = p.play(data) {
            msg.set_text(&format!("Lecture impossible · {e}"));
        }
    });
    let p = player.clone();
    stop.connect_clicked(move |_| p.stop());
    bar.connect_unmap(move |_| player.stop());
    bar.append(&play);
    bar.append(&stop);
    let ext = if music { "mod" } else { "wav" };
    let save = gtk::Button::with_label(&format!("Exporter .{ext}…"));
    let filename = format!("{name}.{ext}");
    save.connect_clicked(move |b| {
        let d = gtk::FileChooserNative::new(
            Some("Exporter la ressource entière"),
            b.root().and_downcast::<gtk::Window>().as_ref(),
            gtk::FileChooserAction::Save,
            None,
            None,
        );
        d.set_current_name(&filename);
        let data = export(&h.value(), music);
        let msg = status.clone();
        d.connect_response(move |d, r| {
            if r == gtk::ResponseType::Accept {
                if let Some(path) = d.file().and_then(|f| f.path()) {
                    match std::fs::write(&path, &data) {
                        Ok(()) => msg.set_text(&format!("Exporté · {} octets", data.len())),
                        Err(e) => msg.set_text(&e.to_string()),
                    }
                }
            }
        });
        d.show();
    });
    bar.append(&save);
}
