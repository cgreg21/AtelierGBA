use super::*;

impl Studio {
    pub(crate) fn compile(self: &Rc<Self>, run: bool) {
        self.compile_scene(run, false)
    }
    pub(crate) fn compile_scene(self: &Rc<Self>, run: bool, active: bool) {
        self.compile_mode(run, if active { Target::Scene } else { Target::Game })
    }
    pub(crate) fn compile_mode(self: &Rc<Self>, run: bool, target: Target) {
        if !self.run.is_sensitive() || !self.save() {
            return;
        }
        self.show_panel(dock::LOG);
        if let Some(panel) = self.problems.get() {
            panel.show_log();
        }
        let project = self.data.borrow().clone();
        let moteur = match crate::project::Moteur::lire(&project) {
            Ok(m) => m,
            Err(e) => {
                self.message(&e);
                return;
            }
        };
        let debug = target == Target::Debug;
        let scene = if target == Target::Scene {
            // Comme dans Godot, F6 joue la scène éditée, même depuis son script.
            let last = self.viewed.borrow().0.clone();
            let Some(name) = self
                .tabs
                .current_page()
                .and_then(|i| self.tabs.nth_page(Some(i)))
                .map(|p| p.widget_name().to_string())
                .filter(|n| !project["scene"][n].is_null())
                .or(Some(last).filter(|n| !project["scene"][n].is_null()))
            else {
                self.message("F6 · ouvrir un onglet de scène");
                return;
            };
            Some(name)
        } else {
            None
        };
        if target != Target::Release {
            if let Err(e) = export_mode(&project, target, scene.as_deref()) {
                self.message(&format!("Erreur · {e}"));
                return;
            }
        }
        if !run {
            self.message("Export terminé\n  jeu/src/main.cpp     jeu/graphics/     jeu/audio/");
            return;
        }
        self.run.set_sensitive(false);
        self.export.set_sensitive(false);
        self.message("Compilation Butano en cours…");
        launch::started(target, moteur);
        let task = std::thread::spawn(move || {
            if target == Target::Release {
                release(&project)
            } else {
                build_mode(target, moteur)
            }
        });
        let started = std::time::Instant::now();
        let mut job = Some(task);
        let st = self.clone();
        glib::timeout_add_local(Duration::from_millis(220), move || {
            let log = fs::read_to_string("compilation.log").unwrap_or_default();
            let last = log.lines().last().unwrap_or("");
            if !job.as_ref().unwrap().is_finished() {
                st.message(&format!("Compilation en cours…\n{last}"));
                launch::tick(target, started.elapsed().as_secs_f64(), last);
                return glib::ControlFlow::Continue;
            }
            st.run.set_sensitive(true);
            st.export.set_sensitive(true);
            let result = job.take().unwrap().join();
            launch::finished(target, started.elapsed().as_secs_f64(), matches!(result, Ok(Ok(true))));
            plugins::emit("compiled", serde_json::json!({ "ok": matches!(result, Ok(Ok(true))) }));
            if let Some(panel) = st.problems.get() {
                let failed = matches!(result, Ok(Ok(false)));
                panel.update(&st.data.borrow(), Some(failed.then(|| log.clone())));
            }
            match result {
                Ok(Ok(true)) => {
                    let resources = log
                        .lines()
                        .filter(|l| l.contains("Processed graphics size:") || l.contains("Processed audio size:"))
                        .map(|l| {
                            l.trim()
                                .replace("Processed graphics size:", "Graphismes traités ·")
                                .replace("Processed audio size:", "Audio traité ·")
                                .replace("bytes", "octets")
                        })
                        .collect::<Vec<_>>()
                        .join("   ");
                    let report = format!(
                        "{}\nCompilation en {:.1} s · {resources}",
                        target.report(moteur).unwrap_or_else(|e| e.to_string()),
                        started.elapsed().as_secs_f64()
                    );
                    if target == Target::Release {
                        st.message(&format!("ROM de distribution prête · {report}"));
                        return glib::ControlFlow::Break;
                    }
                    st.play_mode(target);
                    if st.playing.get() && debug {
                        st.message("Diagnostic · F7 · En attente d’événements…");
                    } else if st.playing.get() {
                        st.message(&format!(
                            "Compilation réussie · {report}\n✓ Ressources exportées · mGBA en cours"
                        ));
                    }
                }
                Ok(Ok(false)) => {
                    let problem = log
                        .lines()
                        .find(|l| l.contains("error:") || l.contains("Error:") || l.contains("Error processing"))
                        .unwrap_or("Voir compilation.log");
                    st.message(&format!("Échec de compilation · {problem}\n{log}"));
                    if let Some(panel) = st.problems.get() {
                        panel.show_problems();
                    }
                }
                Ok(Err(e)) if e.kind() == std::io::ErrorKind::Interrupted => {
                    st.message("Compilation annulée · relancer avec F5, F6, F7 ou F8")
                }
                Ok(Err(e)) => st.message(&format!("Impossible de compiler · {e}")),
                Err(_) => st.message("Compilation interrompue"),
            }
            glib::ControlFlow::Break
        });
    }
    pub(crate) fn play(&self) {
        self.play_mode(self.current_rom.get())
    }
    pub(crate) fn play_mode(&self, target: Target) {
        let moteur = match crate::project::Moteur::lire(&self.data.borrow()) {
            Ok(m) => m,
            Err(e) => {
                self.message(&e);
                return;
            }
        };
        let debug = target == Target::Debug;
        self.show_panel(dock::GAME);
        self.playing.set(false);
        let mut emu = self.emu.borrow_mut();
        if emu.is_none() {
            match console::Console::new() {
                Ok(c) => *emu = Some(c),
                Err(e) => {
                    self.message(&e.to_string());
                    return;
                }
            }
        }
        self.diagnostic
            .replace(debug.then(|| console::Diagnostics::new(&self.data.borrow())));
        let core = emu.as_mut().unwrap();
        let rom = target.rom(moteur);
        if let Err(e) = core.open_file(&rom, true) {
            self.message(&e);
            return;
        }
        self.current_rom.set(target);
        self.playing.set(true);
        self.pause.set_icon_name("media-playback-pause-symbolic");
        self.screen.grab_focus();
        self.status.set_text(&format!("mGBA · {rom}"));
    }
    pub(crate) fn toggle(&self) {
        if console::frame().is_none() {
            self.play();
            return;
        }
        let on = !self.playing.get();
        self.playing.set(on);
        self.pause.set_icon_name(if on {
            "media-playback-pause-symbolic"
        } else {
            "media-playback-start-symbolic"
        });
        self.status
            .set_text(if on { "mGBA   ·   Lecture" } else { "mGBA   ·   Pause" });
        self.screen.grab_focus();
    }
    /// Ctrl+F1 et Ctrl+F3, comme dans Godot : revient au dernier onglet de scène ou de
    /// script, sinon ouvre la scène de départ ou le script de la scène éditée.
    pub(crate) fn main_screen(self: &Rc<Self>, script: bool) {
        let (scene, code) = self.viewed.borrow().clone();
        let target = {
            let data = self.data.borrow();
            let scene = Some(scene)
                .filter(|s| data["scene"][s].is_object())
                .or_else(|| {
                    data["start"]
                        .as_str()
                        .map(str::to_owned)
                        .filter(|s| data["scene"][s].is_object())
                })
                .or_else(|| data["scene"].as_object().and_then(|m| m.keys().next().cloned()));
            if script {
                Some(code).filter(|c| data["script"][c].is_string()).or_else(|| {
                    let attached = scene.as_ref().and_then(|s| {
                        data["scene"][s]
                            .as_object()?
                            .values()
                            .find_map(|n| n["script"].as_str().map(str::to_owned))
                    });
                    attached.or_else(|| data["script"].as_object().and_then(|m| m.keys().next().cloned()))
                })
            } else {
                scene
            }
        };
        match target {
            Some(name) => self.open(if script { "script" } else { "scene" }, &name),
            None => self.message(if script {
                "Aucun script · le créer dans le panneau Projet"
            } else {
                "Aucune scène · la créer dans le panneau Projet"
            }),
        }
        self.sync_screen();
    }
}
