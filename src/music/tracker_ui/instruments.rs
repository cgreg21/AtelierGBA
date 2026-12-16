use super::*;

impl Ui {
    pub(super) fn instrument_buttons(self: &Rc<Self>) -> gtk::Box {
        let bar = row(2);
        let add = gtk::MenuButton::builder().label("Nouveau").build();
        add.set_tooltip_text(Some("Instrument synthétique, juste en Do 4"));
        let pop = gtk::Popover::new();
        let list = col(2);
        for (wave, title) in module::WAVES {
            let b = gtk::Button::with_label(title);
            b.set_has_frame(false);
            let ui = self.clone();
            let p = pop.downgrade();
            b.connect_clicked(move |_| {
                if let Some(p) = p.upgrade() {
                    p.popdown();
                }
                if ui.song.borrow().instruments.len() >= 128 {
                    return;
                }
                ui.edit_all(|s| s.instruments.push(module::synth(wave)));
                ui.inst.set(ui.song.borrow().instruments.len());
                ui.fill_instruments();
                ui.fill_props();
            });
            list.append(&b);
        }
        pop.set_child(Some(&list));
        add.set_popover(Some(&pop));
        bar.append(&add);
        let wav = gtk::Button::with_label("WAV…");
        wav.set_tooltip_text(Some(
            "Remplacer l’échantillon de l’instrument par un WAV, converti en 8 bits 16 kHz",
        ));
        let ui = self.clone();
        wav.connect_clicked(move |b| ui.import_wav(b));
        bar.append(&wav);
        let clone = gtk::Button::with_label("Cloner");
        let ui = self.clone();
        clone.connect_clicked(move |_| {
            let i = ui.inst.get();
            if ui.song.borrow().instruments.len() >= 128 || i == 0 {
                return;
            }
            ui.edit_all(|s| {
                if let Some(x) = s.instruments.get(i - 1).cloned() {
                    s.instruments.push(x);
                }
            });
            ui.inst.set(ui.song.borrow().instruments.len());
            ui.fill_instruments();
            ui.fill_props();
        });
        bar.append(&clone);
        let remove = gtk::Button::with_label("−");
        remove.set_tooltip_text(Some("Supprimer l’instrument ; ses notes perdent leur instrument"));
        let ui = self.clone();
        remove.connect_clicked(move |_| {
            let i = ui.inst.get();
            if i == 0 || i > ui.song.borrow().instruments.len() {
                return;
            }
            ui.edit_all(|s| {
                s.instruments.remove(i - 1);
                for p in &mut s.patterns {
                    for st in &mut p.steps {
                        if st.3 as usize == i {
                            st.3 = 0;
                        } else if st.3 as usize > i {
                            st.3 -= 1;
                        }
                    }
                    p.steps.retain(|st| [st.2, st.3, st.4, st.5, st.6] != [0; 5]);
                }
            });
        });
        bar.append(&remove);
        bar
    }
    pub(super) fn fill_props(self: &Rc<Self>) {
        clear(&self.props);
        let i = self.inst.get();
        let Some(inst) = self.song.borrow().instruments.get(i.wrapping_sub(1)).cloned() else {
            self.props
                .append(&label("Aucun instrument · Nouveau pour en créer un", "hint"));
            return;
        };
        let name = gtk::Entry::builder().text(inst.name.as_str()).max_length(22).build();
        let ui = self.clone();
        name.connect_changed(move |e| {
            let text = e.text().to_string();
            let i = ui.inst.get();
            if ui.song.borrow().instruments.get(i - 1).is_some_and(|x| x.name != text) {
                ui.edit(|s| s.instruments[i - 1].name = text);
                ui.fill_instruments();
            }
        });
        self.props.append(&name);
        let wave = gtk::DrawingArea::builder().content_height(56).hexpand(true).build();
        let data = inst.samples();
        let (ls, ll) = (inst.loop_start as usize, inst.loop_len as usize);
        let area = self.area.clone();
        wave.set_draw_func(move |_, c, w, h| {
            let palette = theme::Palette::from(&area);
            crate::editor::color(c, palette.shade(0.06));
            c.paint().ok();
            if data.is_empty() {
                return;
            }
            let (w, h) = (w as f64, h as f64);
            if ll > 0 {
                let a = palette.success;
                c.set_source_rgba(a.red() as f64, a.green() as f64, a.blue() as f64, 0.2);
                c.rectangle(
                    ls as f64 * w / data.len() as f64,
                    0.,
                    ll as f64 * w / data.len() as f64,
                    h,
                );
                c.fill().ok();
            }
            crate::editor::color(c, theme::rgb(palette.accent));
            for x in 0..w as usize {
                let a = x * data.len() / w as usize;
                let b = ((x + 1) * data.len() / w as usize).max(a + 1).min(data.len());
                let slice = &data[a.min(data.len() - 1)..b];
                let (lo, hi) = (*slice.iter().min().unwrap() as f64, *slice.iter().max().unwrap() as f64);
                c.rectangle(x as f64, h / 2. - hi * h / 256., 1., ((hi - lo) * h / 256.).max(1.));
            }
            c.fill().ok();
        });
        self.props.append(&wave);
        type Set = fn(&mut module::Instrument, i64);
        let len = inst.samples().len() as f64;
        let fields: [(&str, &str, f64, f64, f64, Set); 5] = [
            ("Volume", "0 à 64", 0., 64., inst.volume as f64, |x, v| {
                x.volume = v as u8
            }),
            (
                "Demi-tons",
                "Transposition : 0 joue l’échantillon à 8363 Hz pour un Do 4",
                -96.,
                95.,
                inst.relative as f64,
                |x, v| x.relative = v as i8,
            ),
            (
                "Accord fin",
                "1/128 de demi-ton",
                -128.,
                127.,
                inst.finetune as f64,
                |x, v| x.finetune = v as i8,
            ),
            (
                "Boucle · début",
                "Premier échantillon de la boucle",
                0.,
                (len - 1.).max(0.),
                inst.loop_start as f64,
                |x, v| {
                    x.loop_start = v as u32;
                    let n = x.samples().len() as u32;
                    x.loop_len = x.loop_len.min(n.saturating_sub(x.loop_start));
                },
            ),
            (
                "Boucle · longueur",
                "0 : pas de boucle",
                0.,
                len,
                inst.loop_len as f64,
                |x, v| {
                    let n = x.samples().len() as u32;
                    x.loop_len = (v as u32).min(n.saturating_sub(x.loop_start));
                },
            ),
        ];
        for (caption, tip, min, max, value, set) in fields {
            let line = row(6);
            let l = label(caption, "muted");
            l.set_hexpand(true);
            l.set_xalign(0.);
            line.append(&l);
            let spin = gtk::SpinButton::with_range(min, max.max(min), 1.);
            spin.set_value(value);
            spin.set_tooltip_text(Some(tip));
            spin.set_width_chars(6);
            let ui = self.clone();
            spin.connect_value_changed(move |b| {
                let i = ui.inst.get();
                let v = b.value_as_int() as i64;
                ui.edit(|s| set(&mut s.instruments[i - 1], v));
                if caption.starts_with("Boucle") {
                    let w = ui.clone();
                    glib::idle_add_local_once(move || w.fill_props());
                }
            });
            line.append(&spin);
            self.props.append(&line);
        }
        let hear = gtk::Button::with_label("▶ Écouter en Do");
        let ui = self.clone();
        hear.connect_clicked(move |_| ui.hear(ui.octave.get() * 12 + 1, ui.inst.get()));
        self.props.append(&hear);
    }
    pub(super) fn import_wav(self: &Rc<Self>, b: &gtk::Button) {
        let d = gtk::FileChooserNative::new(
            Some("Échantillon WAV"),
            b.root().and_downcast::<gtk::Window>().as_ref(),
            gtk::FileChooserAction::Open,
            None,
            None,
        );
        let filter = gtk::FileFilter::new();
        filter.add_pattern("*.wav");
        filter.add_pattern("*.WAV");
        d.add_filter(&filter);
        let ui = self.clone();
        d.connect_response(move |d, r| {
            if r != gtk::ResponseType::Accept {
                return;
            }
            let v = d.file().and_then(|f| f.path()).and_then(|path| {
                let meta = std::fs::metadata(&path).ok()?;
                (meta.is_file() && meta.len() <= 8 * 1024 * 1024).then_some(())?;
                Some((tracker::convert(&std::fs::read(&path).ok()?)?, path))
            });
            let Some((v, path)) = v else {
                ui.st
                    .status
                    .set_text("WAV PCM mono ou stéréo, 8 ou 16 bits, 10 s et 8 Mio au plus");
                return;
            };
            let data: Vec<i8> = bytes(&v["pcm"]).into_iter().map(|x| (x as i16 - 128) as i8).collect();
            let i = ui.inst.get();
            let name = path
                .file_stem()
                .map(|s| s.to_string_lossy().chars().take(22).collect::<String>());
            ui.edit_all(|s| {
                if i == 0 || i > s.instruments.len() {
                    s.instruments.push(module::synth(module::Wave::Square));
                }
                let n = i.clamp(1, s.instruments.len());
                let x = &mut s.instruments[n - 1];
                x.loop_start = 0;
                x.loop_len = 0;
                x.set_samples(&data);
                x.tune(module::RATE);
                if let Some(name) = name {
                    x.name = name;
                }
            });
            ui.st
                .status
                .set_text("Échantillon importé · 16 kHz, joué juste en Do 4 · Ctrl+Z pour revenir");
        });
        d.show();
    }
    pub(super) fn import_module(self: &Rc<Self>, b: &gtk::Button) {
        let d = gtk::FileChooserNative::new(
            Some("Importer un module"),
            b.root().and_downcast::<gtk::Window>().as_ref(),
            gtk::FileChooserAction::Open,
            None,
            None,
        );
        let filter = gtk::FileFilter::new();
        filter.set_name(Some("Modules MOD, S3M, XM, IT"));
        for ext in ["mod", "s3m", "xm", "it", "MOD", "S3M", "XM", "IT"] {
            filter.add_pattern(&format!("*.{ext}"));
        }
        d.add_filter(&filter);
        let ui = self.clone();
        d.connect_response(move |d, r| {
            if r != gtk::ResponseType::Accept {
                return;
            }
            let Some(path) = d.file().and_then(|f| f.path()) else {
                return;
            };
            let result = std::fs::metadata(&path)
                .map_err(|e| e.to_string())
                .and_then(|m| {
                    if m.len() > 16 * 1024 * 1024 {
                        Err("Fichier de plus de 16 Mio".into())
                    } else {
                        std::fs::read(&path).map_err(|e| e.to_string())
                    }
                })
                .and_then(|b| module::import(&b));
            match result {
                Err(e) => ui.st.status.set_text(&format!("Import impossible · {e}")),
                Ok((song, notes)) => {
                    ui.stop();
                    ui.pos.set(0);
                    ui.row.set(0);
                    ui.inst.set(1);
                    ui.edit_all(|s| *s = song);
                    ui.st.status.set_text(&if notes.is_empty() {
                        "Module importé · Ctrl+Z pour revenir".to_owned()
                    } else {
                        format!("Module importé · {}", notes.join(" · "))
                    });
                }
            }
        });
        d.show();
    }
    pub(super) fn export_xm(self: &Rc<Self>, b: &gtk::Button, name: &str) {
        let d = gtk::FileChooserNative::new(
            Some("Exporter en XM"),
            b.root().and_downcast::<gtk::Window>().as_ref(),
            gtk::FileChooserAction::Save,
            None,
            None,
        );
        d.set_current_name(&format!("{name}.xm"));
        let data = module::xm(&self.song.borrow());
        let st = self.st.clone();
        d.connect_response(move |d, r| {
            if r != gtk::ResponseType::Accept {
                return;
            }
            if let Some(path) = d.file().and_then(|f| f.path()) {
                match std::fs::write(&path, &data) {
                    Ok(()) => st.status.set_text(&format!(
                        "Exporté · {} octets · lisible par OpenMPT ou MilkyTracker",
                        data.len()
                    )),
                    Err(e) => st.status.set_text(&e.to_string()),
                }
            }
        });
        d.show();
    }
    pub(super) fn spin(
        self: &Rc<Self>,
        bar: &gtk::Box,
        caption: &str,
        tip: &str,
        key: &'static str,
        min: f64,
        max: f64,
        value: f64,
    ) {
        bar.append(&label(caption, "muted"));
        let spin = gtk::SpinButton::with_range(min, max, 1.);
        spin.set_value(value);
        spin.set_width_chars(3);
        spin.set_tooltip_text(Some(tip));
        let ui = self.clone();
        spin.connect_value_changed(move |b| {
            if ui.lock.get() {
                return;
            }
            let v = b.value_as_int();
            match key {
                "octave" => ui.octave.set(v as u8),
                "step" => ui.step.set(v as usize),
                "speed" => ui.edit(|s| s.speed = v as u8),
                "bpm" => ui.edit(|s| s.bpm = v as u8),
                _ => ui.edit(|s| {
                    s.channels = v as usize;
                    for p in &mut s.patterns {
                        p.steps.retain(|st| (st.1 as usize) < s.channels);
                    }
                }),
            }
        });
        bar.append(&spin);
        self.spins.borrow_mut().push((spin, key));
    }
}
