use super::*;
pub fn grid(s: &Rc<Studio>, k: &'static str, name: &str) -> gtk::Box {
    let panel = col(4);
    let sprite = k == "sprite";
    let music = k == "musique";
    let cols = if k == "son" { 8 } else { 16 };
    let rows = if sprite { 16 } else { 8 };
    // Taille du sprite lue à chaque dessin : elle change avec « Taille ».
    let st = s.clone();
    let n = name.to_owned();
    let dims = move || -> (i32, i32) {
        if !sprite {
            return (cols, rows);
        }
        crate::sprites::image(&st.data.borrow()[k][&n]).map_or((16, 16), |img| (img.w as i32, img.h as i32))
    };
    let info = label("", "hint");
    if sprite {
        panel.append(&info);
    } else {
        panel.append(&label(
            if music {
                "  Séquenceur     /     16 pas par motif · lecture en boucle"
            } else {
                "  Effet sonore     /     Synthèse ou WAV mono 16 kHz"
            },
            "hint",
        ));
    }
    let area = gtk::DrawingArea::builder()
        .content_width(280)
        .content_height(180)
        .hexpand(true)
        .vexpand(true)
        .build();
    area.set_cursor_from_name(Some("crosshair"));
    let pattern = Rc::new(Cell::new(0usize));
    let envelope = gtk::ToggleButton::with_label("Volume");
    let volume = envelope.clone();
    let voice = Rc::new(Cell::new(0usize));
    let selection: audio_edit::Selection = Rc::default();
    install_grid_renderer(
        s,
        k,
        name,
        &area,
        volume,
        voice.clone(),
        pattern.clone(),
        selection.clone(),
    );
    let history = tools::History::new(s, k, name);
    let toolbar = row(2);
    let canvas = area.clone();
    let counter = label("", "hint");
    let n = name.to_owned();
    let st = s.clone();
    let cursor = pattern.clone();
    let count = counter.clone();
    let caption = info.clone();
    let channel = gtk::ComboBoxText::new();
    let instrument = gtk::ComboBoxText::new();
    let tempo = gtk::SpinButton::with_range(60., 240., 1.);
    for item in ["Piste 1", "Piste 2", "Piste 3"] {
        channel.append_text(item);
    }
    for item in ["Carré", "Triangle", "Dent de scie"] {
        instrument.append_text(item);
    }
    channel.set_active(Some(0));
    let sync = Rc::new(Cell::new(false));
    let (active, lock, bpm, sound) = (voice.clone(), sync.clone(), tempo.clone(), instrument.clone());
    let gain = gtk::SpinButton::with_range(0., 200., 5.);
    let size_hint = label("", "hint");
    let (level, size_info, sync_gain, env_button) =
        (gain.clone(), size_hint.clone(), sync.clone(), envelope.clone());
    let mixer = gtk::SpinButton::with_range(0., 64., 1.);
    let fx = row(4);
    let (volume, fx_row, reset) = (mixer.clone(), fx.clone(), selection.clone());
    let refresh = Rc::new(move || {
        if k == "son" {
            reset.set(None);
            let data = &st.data.borrow()[k][&n];
            fx_row.set_visible(data.is_object());
            level.set_sensitive(data.is_object());
            env_button.set_sensitive(!data.is_object());
            sync_gain.set(true);
            level.set_value(data["gain"].as_f64().unwrap_or(100.));
            sync_gain.set(false);
            if let Some(a) = data["pcm"].as_array() {
                size_info.set_text(&format!(
                    "{:.2} s · {} octets WAV",
                    a.len() as f64 / 16000.,
                    a.len() + 44
                ));
            } else {
                size_info.set_text("8 pas · 320 ms");
            }
        }
        if sprite {
            if let Some(img) = crate::sprites::image(&st.data.borrow()[k][&n]) {
                caption.set_text(&format!(
                    "  {}      |      Clic droit pour effacer",
                    crate::sprites::summary(&img)
                ));
            }
        }
        if music {
            let song = st.data.borrow()[k][&n].clone();
            lock.set(true);
            volume.set_value(tracker::volume(&song, active.get()) as f64);
            bpm.set_value(song["bpm"].as_f64().unwrap());
            sound.set_active(Some(song["instruments"][active.get()].as_u64().unwrap() as u32));
            lock.set(false);
            let size = song["tracks"][0].as_array().unwrap().len() / 16;
            cursor.set(cursor.get().min(size - 1));
            count.set_text(&format!(" Motif {} / {size} ", cursor.get() + 1));
        }
        canvas.queue_draw()
    });
    refresh();
    let update = refresh.clone();
    history.buttons(&toolbar, move || update());
    if music {
        let line = row(6);
        line.append(&channel);
        line.append(&instrument);
        line.append(&label("BPM", "muted"));
        line.append(&tempo);
        line.append(&label("Volume", "muted"));
        mixer.set_tooltip_text(Some("Volume MOD de cette piste · 0 à 64"));
        line.append(&mixer);
        let (h, active, lock) = (history.clone(), voice.clone(), sync.clone());
        mixer.connect_value_changed(move |b| {
            if lock.get() {
                return;
            }
            let mut song = h.value();
            if song["volumes"].is_null() {
                song["volumes"] = serde_json::json!([32, 32, 32]);
            }
            song["volumes"][active.get()] = b.value_as_int().into();
            h.checkpoint();
            h.replace(song);
        });
        let import = gtk::Button::with_label("Importer MOD…");
        let (h, update, status) = (history.clone(), refresh.clone(), s.status.clone());
        import.connect_clicked(move |b| audio_edit::import_mod(b, h.clone(), update.clone(), status.clone()));
        line.append(&import);
        panel.append(&line);
        let (active, update) = (voice.clone(), refresh.clone());
        channel.connect_changed(move |c| {
            active.set(c.active().unwrap_or(0) as usize);
            update();
        });
        let (h, lock) = (history.clone(), sync.clone());
        tempo.connect_value_changed(move |b| {
            if lock.get() {
                return;
            }
            let mut song = h.value();
            song["bpm"] = b.value_as_int().into();
            h.checkpoint();
            h.replace(song);
        });
        let (h, active) = (history.clone(), voice.clone());
        instrument.connect_changed(move |b| {
            if sync.get() {
                return;
            }
            let mut song = h.value();
            song["instruments"][active.get()] = b.active().unwrap_or(0).into();
            h.checkpoint();
            h.replace(song);
        });
        toolbar.append(&counter);
        for (caption, tip) in [
            ("‹", "Motif précédent"),
            ("›", "Motif suivant"),
            ("+", "Insérer un motif vide"),
            ("Copier", "Dupliquer le motif"),
            ("←", "Déplacer avant"),
            ("→", "Déplacer après"),
            ("−", "Supprimer le motif"),
        ] {
            let button = gtk::Button::with_label(caption);
            button.set_tooltip_text(Some(tip));
            let pos = pattern.clone();
            let update = refresh.clone();
            let h = history.clone();
            let st = s.clone();
            let n = name.to_owned();
            button.connect_clicked(move |_| {
                let i = pos.get();
                let original = h.value();
                let size = tracker::track(&original, 0).len() / 16;
                let start = i * 16;
                match caption {
                    "‹" if i > 0 => pos.set(i - 1),
                    "›" if i + 1 < size => pos.set(i + 1),
                    "+" | "Copier" if size == 16 => {
                        st.status.set_text("Limite de 16 motifs");
                        return;
                    }
                    "←" if i == 0 => return,
                    "→" if i + 1 == size => return,
                    "−" if size == 1 => return,
                    "‹" | "›" => return,
                    _ => {
                        h.checkpoint();
                        let mut result = original.clone();
                        for ch in 0..3 {
                            let mut notes = tracker::track(&original, ch);
                            match caption {
                                "+" | "Copier" => {
                                    let insert = if caption == "+" {
                                        vec![0; 16]
                                    } else {
                                        notes[start..start + 16].to_vec()
                                    };
                                    notes.splice(start + 16..start + 16, insert);
                                    pos.set(i + 1);
                                }
                                "−" => {
                                    notes.drain(start..start + 16);
                                }
                                _ => {
                                    let dest = if caption == "←" { i - 1 } else { i + 1 };
                                    for j in 0..16 {
                                        notes.swap(start + j, dest * 16 + j);
                                    }
                                    pos.set(dest);
                                }
                            }
                            *tracker::edit(&mut result, ch) = Value::from(notes);
                        }
                        st.data.borrow_mut()[k][&n] = result;
                        st.dirty();
                    }
                }
                update();
            });
            toolbar.append(&button);
        }
    } else if !sprite {
        toolbar.append(&envelope);
        let update = refresh.clone();
        envelope.connect_toggled(move |_| update());
        let import = gtk::Button::with_label("Importer WAV…");
        let (h, update, status) = (history.clone(), refresh.clone(), s.status.clone());
        import.connect_clicked(move |b| tracker::import(h.clone(), b, update.clone(), status.clone()));
        let h = history.clone();
        gain.connect_value_changed(move |b| {
            if sync.get() {
                return;
            }
            let mut data = h.value();
            if data.is_object() {
                data["gain"] = b.value_as_int().into();
                h.checkpoint();
                h.replace(data);
            }
        });
        let canvas = area.clone();
        gain.connect_value_changed(move |_| canvas.queue_draw());
        toolbar.append(&import);
        toolbar.append(&label("Gain %", "muted"));
        toolbar.append(&gain);
        toolbar.append(&size_hint);
        audio_edit::wave_tools(&panel, &area, history.clone(), selection.clone(), refresh.clone(), &fx);
    }
    let bucket = gtk::ToggleButton::with_label("Remplir");
    if sprite {
        toolbar.append(&bucket);
        history.transform(&toolbar, refresh.clone());
        toolbar.append(&size_controls(s, name, &history, refresh.clone()));
    }
    panel.append(&toolbar);
    let selected = Rc::new(Cell::new(5usize));
    let st = s.clone();
    let n = name.to_owned();
    let a = area.clone();
    let ink = selected.clone();
    let chosen = voice.clone();
    let selected_pattern = pattern.clone();
    let sound_history = history.clone();
    let paint = Rc::new(move |px: f64, py: f64, erase: bool| {
        let (cols, rows) = dims();
        let (d, x, y) = geometry(a.width(), a.height(), cols, rows);
        let i = ((px - x) / d).floor() as i32;
        let j = ((py - y) / d).floor() as i32;
        if !(0..cols).contains(&i) || !(0..rows).contains(&j) {
            return;
        }
        let mut data = st.data.borrow_mut();
        let v = &mut data[k][&n];
        if sprite {
            let point = (j * cols + i) as usize;
            let col = if erase { 0 } else { ink.get() };
            if bucket.is_active() {
                tools::fill(v, point, col)
            } else if let Some(mut img) = crate::sprites::image(v) {
                img.px[point] = col as u8;
                *v = crate::sprites::value(&img);
            }
        } else {
            if !music && v.is_object() {
                return;
            }
            let v = if music { tracker::edit(v, voice.get()) } else { v };
            let i = i as usize + pattern.get() * 16;
            let val = 8 - j;
            if envelope.is_active() {
                let a = v.as_array_mut().unwrap();
                a.resize(16, Value::from(8));
                a[i + 8] = Value::from(if erase { 0 } else { val });
            } else {
                v[i] = Value::from(if erase || v[i] == val { 0 } else { val });
            }
        }
        a.queue_draw();
        st.dirty();
    });
    let gesture = gtk::GestureDrag::builder().button(0).build();
    let p = paint.clone();
    gesture.connect_drag_begin(move |g, x, y| {
        if k == "son" && history.value().is_object() {
            g.set_state(gtk::EventSequenceState::Denied);
            return;
        }
        history.checkpoint();
        p(x, y, g.current_button() == 3)
    });
    if sprite {
        gesture.connect_drag_update(move |g, dx, dy| {
            if let Some((x, y)) = g.start_point() {
                paint(x + dx, y + dy, g.current_button() == 3)
            }
        });
    }
    area.add_controller(gesture);
    panel.append(&area);
    let controls = row(3);
    controls.set_halign(gtk::Align::Center);
    controls.set_margin_bottom(12);
    if sprite {
        let palette = swatches::palette(selected);
        controls.append(&palette);
    } else {
        audio_edit::transport(
            &controls,
            sound_history,
            name,
            music,
            chosen,
            selected_pattern,
            selection,
            s.status.clone(),
        );
    }
    panel.append(&controls);
    panel
}
