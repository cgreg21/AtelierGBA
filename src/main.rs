mod animation;
mod audio_edit;
mod assist;
mod completion;
mod console;
mod dock;
mod editor;
mod environment;
mod format;
mod gameplay;
mod hierarchy;
mod instances;
mod launch;
mod layers;
mod library;
mod packages;
mod palette;
mod plugins;
mod problems;
mod project;
mod recovery;
mod refs;
mod resources;
mod scene;
mod script;
mod sheet;
mod sprites;
mod syntax;
mod textedit;
mod theme;
mod tools;
mod tracker;
mod usages;
mod world;
use gtk::{
    gdk, glib,
    prelude::*,
    Orientation::{Horizontal, Vertical},
};
use project::*;
use serde_json::Value;
use sourceview5::prelude::*;
use std::{
    cell::{Cell, RefCell},
    fs,
    rc::Rc,
    time::Duration,
};
fn row(g: i32) -> gtk::Box {
    gtk::Box::new(Horizontal, g)
}
fn col(g: i32) -> gtk::Box {
    gtk::Box::new(Vertical, g)
}
fn label(text: &str, class: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.add_css_class(class);
    l.set_xalign(0.);
    l
}
fn icon(name: &str, tip: &str) -> gtk::Button {
    let b = gtk::Button::from_icon_name(name);
    b.set_has_frame(false);
    b.set_tooltip_text(Some(tip));
    b
}
fn grow() -> gtk::Box {
    let b = row(0);
    b.set_hexpand(true);
    b
}
struct Studio {
    style: Rc<syntax::Style>,
    dock: std::cell::OnceCell<Rc<dock::Dock>>,
    problems: std::cell::OnceCell<Rc<problems::Panel>>,
    node_stack: gtk::Stack,
    inspector: gtk::Stack,
    animation: gtk::Stack,
    focus: RefCell<(String, String)>,
    data: RefCell<Value>,
    tabs: gtk::Notebook,
    tree: gtk::Box,
    /// Recherche du panneau Projet, et groupes ou dossiers repliés.
    search: gtk::SearchEntry,
    folded: RefCell<std::collections::HashSet<String>>,
    status: gtk::Label,
    position: gtk::Label,
    scripts: RefCell<std::collections::HashMap<String, glib::WeakRef<gtk::TextView>>>,
    jump: gtk::Button,
    output: gtk::TextView,
    screen: gtk::DrawingArea,
    diagnostic: RefCell<Option<console::Diagnostics>>,
    /// Points d’arrêt F7 : (script, ligne à partir de 1).
    breakpoints: RefCell<std::collections::BTreeSet<(String, i32)>>,
    emu: RefCell<Option<console::Console>>,
    playing: Cell<bool>,
    current_rom: Cell<Target>,
    run: gtk::Button,
    export: gtk::Button,
    pause: gtk::Button,
    bottom: gtk::Box,
    right: gtk::Box,
    revision: Cell<u64>,
    modified: Cell<bool>,
    badge: gtk::Label,
}
impl Studio {
    fn show_panel(&self, i: usize) {
        if let Some(d) = self.dock.get() {
            d.show(i)
        }
    }
    fn dirty(&self) {
        self.revision.set(self.revision.get().wrapping_add(1));
        self.modified.set(true);
        self.badge.set_text("●  Modifié");
        plugins::modified();
        if let Some(p) = self.problems.get() {
            p.later();
        }
    }
    fn update_scripts(&self, changes: &refs::Changes) {
        for edit in changes {
            self.data.borrow_mut()["script"][&edit.name] = Value::from(edit.after.clone());
            if let Some(view) = self
                .scripts
                .borrow()
                .get(&edit.name)
                .and_then(|v| v.upgrade())
            {
                let buf = view.buffer();
                let offset = buf.cursor_position();
                buf.set_text(&edit.after);
                buf.place_cursor(&buf.iter_at_offset(offset.min(buf.char_count())));
            }
        }
    }
    fn message(&self, text: &str) {
        self.jump.set_visible(false);
        if let Some((name, line)) = refs::diagnostic(text) {
            self.jump
                .set_label(&format!("Ouvrir {name}.gbs · ligne {line} ↗"));
            self.jump.set_visible(true);
        }
        self.output.buffer().set_text(text);
        self.status.set_text(text.lines().next().unwrap_or(""));
    }
    fn save(&self) -> bool {
        usages::tidy(&mut self.data.borrow_mut());
        match save(&self.data.borrow()) {
            Ok(()) => {
                recovery::saved(std::path::Path::new("."));
                self.modified.set(false);
                self.badge.set_text("");
                self.status.set_text("Projet enregistré");
                plugins::emit("saved", serde_json::json!({}));
                true
            }
            Err(e) => {
                self.show_panel(dock::LOG);
                self.message(&e.to_string());
                false
            }
        }
    }
    fn lint(&self) {
        self.show_panel(dock::LOG);
        let result = code(&self.data.borrow());
        if std::env::var_os("ATELIER_REFS_TEST").is_some() {
            eprintln!("validation {}", result.is_ok());
        }
        match result {
            Ok(_) => self.message("Validation réussie · scènes et scripts attachés"),
            Err(e) => self.message(&format!("Erreur · {e}")),
        }
        if let Some(panel) = self.problems.get() {
            panel.update(&self.data.borrow(), None);
            if panel.errors() > 0 {
                panel.show_problems();
            }
        }
    }
    fn compile(self: &Rc<Self>, run: bool) {
        self.compile_scene(run, false)
    }
    fn compile_scene(self: &Rc<Self>, run: bool, active: bool) {
        self.compile_mode(run, if active { Target::Scene } else { Target::Game })
    }
    fn compile_mode(self: &Rc<Self>, run: bool, target: Target) {
        if !self.run.is_sensitive() || !self.save() {
            return;
        }
        self.show_panel(dock::LOG);
        if let Some(panel) = self.problems.get() {
            panel.show_log();
        }
        let project = self.data.borrow().clone();
        let debug = target == Target::Debug;
        let scene = if target == Target::Scene {
            let Some(name) = self
                .tabs
                .current_page()
                .and_then(|i| self.tabs.nth_page(Some(i)))
                .map(|p| p.widget_name().to_string())
                .filter(|n| !project["scene"][n].is_null())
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
        launch::started(target);
        let task = std::thread::spawn(move || {
            if target == Target::Release {
                release(&project)
            } else {
                build_mode(target)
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
            launch::finished(
                target,
                started.elapsed().as_secs_f64(),
                matches!(result, Ok(Ok(true))),
            );
            plugins::emit(
                "compiled",
                serde_json::json!({ "ok": matches!(result, Ok(Ok(true))) }),
            );
            if let Some(panel) = st.problems.get() {
                let failed = matches!(result, Ok(Ok(false)));
                panel.update(&st.data.borrow(), Some(failed.then(|| log.clone())));
            }
            match result {
                Ok(Ok(true)) => {
                    let resources = log
                        .lines()
                        .filter(|l| {
                            l.contains("Processed graphics size:")
                                || l.contains("Processed audio size:")
                        })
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
                        target.report().unwrap_or_else(|e| e.to_string()),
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
                        st.message(&format!("Compilation réussie · {report}\n✓ Ressources exportées · mGBA en cours"));
                    }
                }
                Ok(Ok(false)) => {
                    let problem = log
                        .lines()
                        .find(|l| {
                            l.contains("error:")
                                || l.contains("Error:")
                                || l.contains("Error processing")
                        })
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
    fn play(&self) {
        self.play_mode(self.current_rom.get())
    }
    fn play_mode(&self, target: Target) {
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
        if let Err(e) = core.open_file(&target.rom(), true) {
            self.message(&e);
            return;
        }
        self.current_rom.set(target);
        self.playing.set(true);
        self.pause.set_icon_name("media-playback-pause-symbolic");
        self.screen.grab_focus();
        self.status.set_text(&format!("mGBA · {}", target.rom()));
    }
    fn toggle(&self) {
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
        self.status.set_text(if on {
            "mGBA   ·   Lecture"
        } else {
            "mGBA   ·   Pause"
        });
        self.screen.grab_focus();
    }
    fn open(self: &Rc<Self>, k: &'static str, name: &str) {
        plugins::emit("opened", serde_json::json!({ "kind": k, "name": name }));
        self.show_panel(dock::EDIT);
        for i in 0..self.tabs.n_pages() {
            if self.tabs.nth_page(Some(i)).unwrap().widget_name() == name {
                self.tabs.set_current_page(Some(i));
                return;
            }
        }
        let page = if k == "scene" {
            world::page(self, name)
        } else if k == "script" {
            editor::script(self, name)
        } else {
            let container = col(0);
            let page = editor::grid(self, k, name);
            let scroll = gtk::ScrolledWindow::builder()
                .child(&page)
                .vexpand(true)
                .hexpand(true)
                .build();
            container.append(&scroll);
            container
        };
        page.set_widget_name(name);
        page.add_css_class("editor");
        let tab = row(6);
        tab.append(&file_label(k, name));
        let close = icon("window-close-symbolic", "Fermer l’onglet");
        close.add_css_class("tab-close");
        let tabs = self.tabs.clone();
        let weak = page.downgrade();
        close.connect_clicked(move |_| {
            if let Some(page) = weak.upgrade() {
                if let Some(i) = tabs.page_num(&page) {
                    tabs.remove_page(Some(i))
                }
            }
        });
        tab.append(&close);
        let i = self.tabs.append_page(&page, Some(&tab));
        self.tabs.set_tab_reorderable(&page, true);
        self.tabs.set_current_page(Some(i));
    }
    fn refresh(self: &Rc<Self>) {
        while let Some(c) = self.tree.first_child() {
            self.tree.remove(&c)
        }
        let query = self.search.text().to_string();
        let searching = !query.trim().is_empty();
        let unused = usages::unused(&self.data.borrow());
        let mut shown = 0;
        for (k, title, _) in std::iter::once(("scene", "Scènes", "scene")).chain(GROUPS) {
            let groups = usages::grouped(&self.data.borrow(), k, &query);
            let total: usize = groups.values().map(Vec::len).sum();
            shown += total;
            if searching && total == 0 {
                continue;
            }
            let open = searching || !self.folded.borrow().contains(k);
            let head = row(2);
            let fold = gtk::ToggleButton::with_label(&format!(
                "{}   {title}{}",
                if open { "⌄" } else { "›" },
                if searching {
                    format!("  ·  {total}")
                } else {
                    String::new()
                }
            ));
            fold.set_active(open);
            fold.set_hexpand(true);
            fold.set_halign(gtk::Align::Start);
            let add = gtk::MenuButton::builder()
                .icon_name("list-add-symbolic")
                .tooltip_text(format!("Ajouter · {title}"))
                .build();
            head.append(&fold);
            if k == "sprite" {
                let sheet = icon(
                    "insert-image-symbolic",
                    "Importer une planche PNG · découper une grille en sprites",
                );
                let st = self.clone();
                sheet.connect_clicked(move |b| resources::import_sheet(&st, b));
                head.append(&sheet);
                let packages = icon(
                    "folder-download-symbolic",
                    "Paquets de ressources · fichier local ou dépôt GitHub",
                );
                let st = self.clone();
                packages.connect_clicked(move |b| packages::choose(&st, b));
                head.append(&packages);
            }
            head.append(&add);
            self.tree.append(&head);
            {
                let st = self.clone();
                fold.connect_toggled(move |_| {
                    if !st.folded.borrow_mut().remove(k) {
                        st.folded.borrow_mut().insert(k.to_owned());
                    }
                    st.refresh_later();
                });
            }
            let pop = gtk::Popover::new();
            add.set_popover(Some(&pop));
            let entry = gtk::Entry::builder()
                .placeholder_text("Nom puis Entrée")
                .build();
            pop.set_child(Some(&entry));
            let pop = pop.downgrade();

            let st = self.clone();
            entry.connect_activate(move |e| {
                let name = e.text().trim().to_owned();
                if !valid(&name)
                    || !st.data.borrow()["scene"][&name].is_null() || GROUPS
                        .iter()
                        .any(|(g, _, _)| !st.data.borrow()[*g][&name].is_null())
                {
                    e.set_text("");
                    e.set_placeholder_text(Some("Nom invalide ou utilisé"));
                    return;
                }
                st.data.borrow_mut()[k][&name] = match k {
                    "scene"=>scene::empty(),
                    "script" => Value::String("extends Node2D\n\nfunc _ready():\n    pass\n\nfunc _process(delta):\n    pass\n".into()),
                    "sprite" => Value::from(vec![0; 256]),
                    "son" => Value::from(vec![0; 8]),
                    _ => Value::from(vec![0; 16]),
                };
                if let Some(pop) = pop.upgrade() {
                    pop.popdown();
                }
                st.dirty();
                st.refresh();
                st.open(k, &name);
            });
            if !open {
                continue;
            }
            let items = col(0);
            self.tree.append(&items);
            let all_folders = usages::folders(&self.data.borrow(), k);
            let folded = self.folded.borrow().clone();
            let hidden = |path: &str, inclusive: bool| {
                !searching && {
                    let parts: Vec<&str> = path.split('/').collect();
                    let last = if inclusive {
                        parts.len()
                    } else {
                        parts.len() - 1
                    };
                    (1..=last).any(|d| folded.contains(&format!("{k}:{}", parts[..d].join("/"))))
                }
            };
            for f in std::iter::once(String::new()).chain(all_folders) {
                let depth = if f.is_empty() {
                    0
                } else {
                    f.split('/').count()
                };
                if !f.is_empty() {
                    let count: usize = groups
                        .iter()
                        .filter(|(g, _)| *g == &f || g.starts_with(&format!("{f}/")))
                        .map(|(_, v)| v.len())
                        .sum();
                    if count == 0 || hidden(&f, false) {
                        continue;
                    }
                    items.append(&self.folder_row(k, &f, depth, count, hidden(&f, true)));
                }
                if !f.is_empty() && hidden(&f, true) {
                    continue;
                }
                for n in groups.get(&f).into_iter().flatten() {
                    items.append(&self.file_row(
                        k,
                        n,
                        depth,
                        unused.contains(&(k.to_owned(), n.clone())),
                    ));
                }
            }
        }
        if searching && shown == 0 {
            self.tree
                .append(&label("   Aucune ressource ne correspond", "muted"));
        }
    }
    /// Reconstruit le panneau Projet après le signal en cours.
    fn refresh_later(self: &Rc<Self>) {
        let st = self.clone();
        glib::idle_add_local_once(move || st.refresh());
    }
    fn folder_row(
        self: &Rc<Self>,
        k: &'static str,
        path: &str,
        depth: usize,
        count: usize,
        closed: bool,
    ) -> gtk::Button {
        let leaf = path.rsplit('/').next().unwrap_or(path);
        let b = gtk::Button::with_label(&format!(
            "{}  ▤  {leaf}  ·  {count}",
            if closed { "›" } else { "⌄" }
        ));
        b.set_has_frame(false);
        b.set_halign(gtk::Align::Start);
        b.add_css_class("folder");
        b.set_margin_start(6 + 14 * (depth as i32 - 1));
        b.set_tooltip_text(Some(&format!(
            "Dossier {path} · clic droit pour le renommer ou le dissoudre"
        )));
        let key = format!("{k}:{path}");
        let st = self.clone();
        b.connect_clicked(move |_| {
            if !st.folded.borrow_mut().remove(&key) {
                st.folded.borrow_mut().insert(key.clone());
            }
            st.refresh_later();
        });
        let st = self.clone();
        let from = path.to_owned();
        let menu = move |button: &gtk::Button| {
            let pop = transient_popover(button);
            let body = col(4);
            body.set_margin_top(6);
            body.set_margin_bottom(6);
            body.set_margin_start(6);
            body.set_margin_end(6);
            body.append(&label(&format!("Dossier {from}"), "strong"));
            let entry = gtk::Entry::builder().text(from.as_str()).build();
            entry.set_tooltip_text(Some(
                "Nouveau chemin puis Entrée · « / » sépare les sous-dossiers",
            ));
            body.append(&entry);
            let dissolve = gtk::Button::with_label("Dissoudre · contenu vers le dossier parent");
            body.append(&dissolve);
            pop.set_child(Some(&body));
            let apply = {
                let st = st.clone();
                let from = from.clone();
                let pop = pop.clone();
                move |to: &str| {
                    let result = usages::rename_folder(&mut st.data.borrow_mut(), k, &from, to);
                    match result {
                        Ok(n) => {
                            st.status.set_text(&format!("{n} ressource(s) déplacée(s)"));
                            st.dirty();
                            pop.popdown();
                            st.refresh_later();
                        }
                        Err(e) => st.status.set_text(&e),
                    }
                }
            };
            let a = apply.clone();
            entry.connect_activate(move |e| {
                let to = e.text();
                if to.trim().is_empty() {
                    e.set_placeholder_text(Some("Nom requis · ou Dissoudre"));
                } else {
                    a(to.as_str())
                }
            });
            dissolve.connect_clicked(move |_| apply(""));
            pop.popup();
        };
        secondary_click(&b, menu);
        b
    }
    fn file_row(
        self: &Rc<Self>,
        k: &'static str,
        n: &str,
        depth: usize,
        unused: bool,
    ) -> gtk::Button {
        let b = gtk::Button::new();
        b.set_child(Some(&file_label(k, n)));
        b.set_widget_name(n);
        b.add_css_class("file");
        b.set_has_frame(false);
        b.set_margin_start(14 * depth as i32);
        if unused {
            b.add_css_class("unused");
        }
        let folder = usages::folder(&self.data.borrow(), k, n).to_owned();
        b.set_tooltip_text(Some(&format!(
            "{}{}Clic droit · usages et dossier",
            if folder.is_empty() {
                String::new()
            } else {
                format!("Dossier {folder}\n")
            },
            if unused { "Aucun usage\n" } else { "" }
        )));
        let st = self.clone();
        let name = n.to_owned();
        b.connect_clicked(move |_| st.open(k, &name));
        let st = self.clone();
        let name = n.to_owned();
        secondary_click(&b, move |button| st.resource_menu(button, k, &name));
        b
    }
    /// Menu d’une ressource : liste de ses usages, puis son dossier.
    fn resource_menu(self: &Rc<Self>, button: &gtk::Button, k: &'static str, name: &str) {
        let pop = transient_popover(button);
        let body = col(3);
        body.set_margin_top(6);
        body.set_margin_bottom(6);
        body.set_margin_start(6);
        body.set_margin_end(6);
        let found = usages::of(&self.data.borrow(), k, name);
        let ext = GROUPS.iter().find(|g| g.0 == k).map_or("scene", |g| g.2);
        body.append(&label(
            &format!("Usages de {name}.{ext} · {}", found.len()),
            "strong",
        ));
        if found.is_empty() {
            body.append(&label(
                "Aucun usage · supprimer cette ressource ne casserait rien",
                "muted",
            ));
        }
        let list = col(0);
        for u in found {
            let line = gtk::Button::with_label(&u.text);
            line.set_has_frame(false);
            line.set_halign(gtk::Align::Start);
            line.set_tooltip_text(Some("Ouvrir cet endroit"));
            let st = self.clone();
            let p = pop.clone();
            line.connect_clicked(move |_| {
                p.popdown();
                go(&st, &u.place);
            });
            list.append(&line);
        }
        body.append(
            &gtk::ScrolledWindow::builder()
                .child(&list)
                .propagate_natural_height(true)
                .max_content_height(320)
                .hscrollbar_policy(gtk::PolicyType::Never)
                .build(),
        );
        let actions = row(4);
        for (caption, delete) in [("Renommer…", false), ("Supprimer…", true)] {
            let b = gtk::Button::with_label(caption);
            b.set_tooltip_text(Some(if delete {
                "Supprimer après avoir choisi un remplacement pour chaque usage"
            } else {
                "Renommer et mettre à jour toutes les références, avec aperçu"
            }));
            let st = self.clone();
            let p = pop.clone();
            let n = name.to_owned();
            let from = button.clone();
            b.connect_clicked(move |_| {
                p.popdown();
                resources::dialog(&st, &from, k, &n, delete);
            });
            actions.append(&b);
        }
        body.append(&actions);
        body.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        body.append(&label(
            "Dossier · vide pour la racine, « / » pour un sous-dossier",
            "muted",
        ));
        let current = usages::folder(&self.data.borrow(), k, name).to_owned();
        let entry = gtk::Entry::builder()
            .text(current.as_str())
            .placeholder_text("Racine")
            .build();
        body.append(&entry);
        let place = {
            let st = self.clone();
            let p = pop.clone();
            let n = name.to_owned();
            Rc::new(move |path: &str| {
                let result = usages::set_folder(&mut st.data.borrow_mut(), k, &n, path);
                match result {
                    Ok(()) => {
                        st.status.set_text(&format!(
                            "{n} · {}",
                            if path.trim().is_empty() {
                                "racine"
                            } else {
                                path.trim()
                            }
                        ));
                        st.dirty();
                        p.popdown();
                        st.refresh_later();
                    }
                    Err(e) => st.status.set_text(&e),
                }
            })
        };
        let set = place.clone();
        entry.connect_activate(move |e| set(e.text().as_str()));
        let existing = usages::folders(&self.data.borrow(), k);
        if !existing.is_empty() {
            let chips = gtk::FlowBox::builder()
                .selection_mode(gtk::SelectionMode::None)
                .max_children_per_line(3)
                .build();
            for f in std::iter::once(String::new())
                .chain(existing)
                .filter(|f| f != &current)
                .take(12)
            {
                let chip = gtk::Button::with_label(if f.is_empty() { "Racine" } else { &f });
                chip.add_css_class("flat");
                let set = place.clone();
                chip.connect_clicked(move |_| set(&f));
                chips.insert(&chip, -1);
            }
            body.append(&chips);
        }
        pop.set_child(Some(&body));
        pop.popup();
    }
}
/// Popover attaché à `widget`, détaché à sa fermeture pour que le panneau
/// puisse être reconstruit.
fn transient_popover(widget: &impl IsA<gtk::Widget>) -> gtk::Popover {
    let pop = gtk::Popover::new();
    pop.set_parent(widget);
    pop.set_has_arrow(true);
    pop.connect_closed(|p| {
        let p = p.clone();
        glib::idle_add_local_once(move || p.unparent());
    });
    pop
}
/// Clic droit sur un bouton du panneau Projet.
fn secondary_click(b: &gtk::Button, action: impl Fn(&gtk::Button) + 'static) {
    let click = gtk::GestureClick::builder().button(3).build();
    let button = b.downgrade();
    click.connect_pressed(move |g, _, _, _| {
        g.set_state(gtk::EventSequenceState::Claimed);
        if let Some(button) = button.upgrade() {
            action(&button)
        }
    });
    b.add_controller(click);
}
/// Ouvre l’endroit désigné : script à la ligne, nœud d’une scène, scène ou
/// ressource. Faux si l’endroit n’existe pas ou ne s’ouvre pas.
fn go(st: &Rc<Studio>, place: &problems::Place) -> bool {
    let exists = |kind: &str, name: &str| !st.data.borrow()[kind][name].is_null();
    match place {
        problems::Place::Script {
            name,
            line: Some(l),
        } => reveal(st, name, *l as i32 + 1),
        problems::Place::Script { name, line: None } if exists("script", name) => {
            st.open("script", name)
        }
        problems::Place::Node { scene, node } if exists("scene", scene) => {
            st.open("scene", scene);
            if !world::select(scene, node) {
                st.status
                    .set_text(&format!("Nœud introuvable · {scene}/{node}"));
            }
        }
        problems::Place::Scene(scene) if exists("scene", scene) => st.open("scene", scene),
        problems::Place::Resource { kind, name } => {
            // Un fichier audio est une musique ou un effet sonore.
            let kind = [*kind, "musique"].into_iter().find(|k| exists(k, name));
            match kind {
                Some(k) => st.open(k, name),
                None => st
                    .status
                    .set_text(&format!("Ressource introuvable · {name}")),
            }
        }
        _ => return false,
    }
    true
}
fn file_label(k: &str, n: &str) -> gtk::Box {
    let l = row(7);
    let ext = GROUPS
        .iter()
        .find(|x| x.0 == k)
        .map(|x| x.2)
        .unwrap_or("scene");
    let mark = match k {
        "scene" => "⊞",
        "script" => "S",
        "sprite" => "▧",
        "musique" => "♫",
        _ => "∿",
    };
    l.append(&label(mark, k));
    l.append(&label(&format!("{n}.{ext}"), "filename"));
    l
}
fn key_id(k: gdk::Key) -> Option<u32> {
    use gdk::Key as K;
    Some(match k.to_lower() {
        K::x => 8,
        K::z => 0,
        K::Left => 6,
        K::Right => 7,
        K::Up => 4,
        K::Down => 5,
        K::Return => 3,
        K::Shift_L => 2,
        _ => return None,
    })
}
fn fresh_probe(probe: &gtk::Label, text: &str) -> bool {
    let changed = probe.text() != text;
    if changed {
        probe.set_text(text);
    }
    changed
}
/// Read this frame's F7 snapshot: event log, collision boxes and the selected node.
fn observe(s: &Rc<Studio>, m: &console::Console, probe: &gtk::Label) {
    let mut diagnostic = s.diagnostic.borrow_mut();
    let Some(d) = diagnostic.as_mut() else {
        if !probe.text().is_empty() {
            probe.set_text("");
        }
        return;
    };
    let fresh = m.diagnostic_frame(d);
    // Premier événement de la trame qui correspond à un point d’arrêt.
    let hit = if fresh {
        let points = s.breakpoints.borrow();
        d.latest.iter().find_map(|event| {
            let (script, line) = refs::location(event)?;
            points
                .contains(&(script.to_owned(), line))
                .then(|| (event.clone(), script.to_owned(), line))
        })
    } else {
        None
    };
    let frame = d.frame;
    let focus = s.focus.borrow().1.clone();
    if let Some(text) = d.describe(&focus) {
        if fresh_probe(probe, &text) && std::env::var_os("ATELIER_DIAGNOSTIC_TEST").is_some() {
            eprintln!("probe {text}");
        }
    }
    if fresh && s.run.is_sensitive() && !s.jump.is_visible() {
        let log = d.events.iter().cloned().collect::<Vec<_>>().join("\n");
        if std::env::var_os("ATELIER_DIAGNOSTIC_TEST").is_some() {
            eprintln!("trace {log}");
        }
        s.message(&format!(
            "Diagnostic · F7 · {} événements · cliquer sur une ligne script.gbs:N pour l’ouvrir\n{log}",
            d.events.len()
        ));
        s.output
            .scroll_to_iter(&mut s.output.buffer().start_iter(), 0., true, 0., 0.);
    }
    drop(diagnostic);
    if let Some((event, script, line)) = hit {
        if s.playing.get() {
            s.toggle();
        }
        if std::env::var_os("ATELIER_DIAGNOSTIC_TEST").is_some() {
            eprintln!("breakpoint {event}");
        }
        s.status.set_text(&format!(
            "Point d’arrêt · {event} · trame {frame}   ·   › avance d’une trame, ▶ reprend"
        ));
        let st = s.clone();
        glib::idle_add_local_once(move || reveal(&st, &script, line));
    }
}
fn emulator(st: &Rc<Studio>) {
    let bar = row(3);
    bar.add_css_class("bar");
    let meter = label("240 × 160", "muted");
    meter.set_tooltip_text(Some(
        "Cadence mesurée de mGBA sur cet ordinateur, en images par seconde",
    ));
    bar.append(&meter);
    bar.append(&grow());
    let probe = label("", "muted");
    probe.set_tooltip_text(Some(
        "Diagnostic F7 · scène en cours et position du nœud sélectionné dans l’éditeur",
    ));
    probe.set_ellipsize(gtk::pango::EllipsizeMode::End);
    probe.set_xalign(0.);
    probe.set_margin_start(12);
    probe.set_margin_top(4);
    let step = icon("go-next-symbolic", "Avancer d’une trame · en pause");
    let reload = icon("view-refresh-symbolic", "Redémarrer la dernière ROM");
    let stop = icon("media-playback-stop-symbolic", "Arrêter");
    let trace = gtk::Button::builder()
        .label("F7")
        .tooltip_text("Compiler et diagnostiquer le projet · F7")
        .build();
    let a = st.clone();
    trace.connect_clicked(move |_| a.compile_mode(true, Target::Debug));
    bar.append(&trace);
    bar.append(&reload);
    bar.append(&st.pause);
    bar.append(&step);
    bar.append(&stop);
    st.right.append(&bar);
    st.right.append(&probe);
    let s = st.clone();
    reload.connect_clicked(move |_| s.play());
    let s = st.clone();
    st.pause.connect_clicked(move |_| s.toggle());
    let s = st.clone();
    stop.connect_clicked(move |_| {
        s.playing.set(false);
        if let Some(m) = s.emu.borrow_mut().as_mut() {
            m.stop()
        }
        s.pause.set_icon_name("media-playback-start-symbolic");
        s.screen.queue_draw();
        s.status.set_text("mGBA arrêté");
    });
    let screen = &st.screen;
    screen.set_focusable(true);
    screen.set_hexpand(true);
    screen.set_vexpand(true);
    let ratio = gtk::AspectFrame::builder()
        .ratio(1.5)
        .obey_child(false)
        .child(screen)
        .build();
    ratio.set_margin_top(12);
    ratio.set_margin_start(10);
    ratio.set_margin_end(10);
    ratio.set_size_request(180, 120);
    st.right.append(&ratio);
    let weak = Rc::downgrade(st);
    screen.set_draw_func(move |screen, c, w, h| {
        if let Some(frame) = console::frame() {
            c.scale(
                w as f64 / frame.width() as f64,
                h as f64 / frame.height() as f64,
            );
            let _ = c.set_source_surface(frame, 0., 0.);
            c.source().set_filter(gtk::cairo::Filter::Nearest);
            let _ = c.paint();
            if let Some(st) = weak.upgrade() {
                if let Some(debug) = st.diagnostic.borrow().as_ref() {
                    c.set_source_rgba(0.35, 1., 0.78, 0.9);
                    c.set_line_width(0.8);
                    for &(x, y, r) in &debug.boxes {
                        let r = r as f64;
                        c.rectangle(x as f64 - r, y as f64 - r, r * 2., r * 2.);
                    }
                    let _ = c.stroke();
                }
            }
        } else {
            let palette = theme::Palette::from(screen);
            editor::color(c, palette.shade(0.));
            let _ = c.paint();
            editor::color(c, palette.shade(0.8));
            c.move_to(w as f64 / 2. - 67., h as f64 / 2.);
            let _ = c.show_text("▶   Lire la ROM compilée");
        }
    });
    let tap = gtk::GestureClick::new();
    let s = st.clone();
    tap.connect_pressed(move |_, _, _, _| {
        if console::frame().is_none() {
            s.play()
        } else {
            s.screen.grab_focus();
        }
    });
    screen.add_controller(tap);
    let keys = gtk::EventControllerKey::new();
    keys.connect_key_pressed(|_, k, _, _| {
        if let Some(id) = key_id(k) {
            console::key(id, true);
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    keys.connect_key_released(|_, k, _, _| {
        if let Some(id) = key_id(k) {
            console::key(id, false)
        }
    });
    screen.add_controller(keys);
    screen.connect_has_focus_notify(|a| {
        if !a.has_focus() {
            console::clear()
        }
    });
    let keys = gtk::Expander::builder()
        .label("Commandes")
        .expanded(false)
        .build();
    keys.set_margin_start(10);
    keys.set_margin_bottom(10);
    keys.set_margin_top(8);
    let links = col(0);
    keys.set_child(Some(&links));
    st.right.append(&keys);
    for (action, key) in [
        ("Direction", "←  ↑  ↓  →"),
        ("A  /  B", "X  /  Z"),
        ("Start", "Entrée"),
        ("Select", "Maj gauche"),
    ] {
        let r = row(4);
        r.add_css_class("mapping");
        r.append(&label(action, "muted"));
        r.append(&grow());
        r.append(&label(key, "keycap"));
        links.append(&r);
    }
    let s = st.clone();
    let info = probe.clone();
    step.connect_clicked(move |_| {
        if s.playing.get() {
            s.toggle();
        }
        if let Some(m) = s.emu.borrow().as_ref() {
            if console::frame().is_some() {
                m.step();
                observe(&s, m, &info);
                s.screen.queue_draw();
            }
        }
    });
    let s = st.clone();
    let mut since = std::time::Instant::now();
    let mut frames = 0;
    let period = Duration::from_nanos(16_742_706);
    let mut deadline = std::time::Instant::now();
    glib::timeout_add_local(Duration::from_millis(5), move || {
        if !s.playing.get() {
            since = std::time::Instant::now();
            deadline = since;
            if meter.text().as_str() != "240 × 160" {
                meter.set_text("240 × 160");
            }
            frames = 0;
        }
        if s.playing.get() {
            if let Some(m) = s.emu.borrow().as_ref() {
                let now = std::time::Instant::now();
                if now < deadline {
                    return glib::ControlFlow::Continue;
                }
                if now.duration_since(deadline) > period * 3 {
                    deadline = now;
                }
                while deadline <= now && s.playing.get() {
                    m.step();
                    observe(&s, m, &probe);
                    frames += 1;
                    deadline += period;
                }
                let seconds = since.elapsed().as_secs_f64();
                if seconds >= 1.0 {
                    meter.set_text(&format!("{:.1} i/s", frames as f64 / seconds));
                    since = std::time::Instant::now();
                    frames = 0;
                }
                if let Some(msg) = m.warning() {
                    s.status.set_text(&msg)
                }
                s.screen.queue_draw()
            }
        }
        glib::ControlFlow::Continue
    });
}
/// Ouvre le script `name` et sélectionne la ligne `line` (à partir de 1).
fn reveal(st: &Rc<Studio>, name: &str, line: i32) {
    if !st.data.borrow()["script"][name].is_string() {
        return;
    }
    st.open("script", name);
    if let Some(view) = st.scripts.borrow().get(name).and_then(|v| v.upgrade()) {
        let buf = view.buffer();
        if let Some(mut pos) = buf.iter_at_line(line - 1) {
            view.grab_focus();
            let mut end = pos;
            if !end.ends_line() {
                end.forward_to_line_end();
            }
            buf.select_range(&pos, &end);
            view.scroll_to_iter(&mut pos, 0.1, true, 0., 0.4);
            if std::env::var_os("ATELIER_REFS_TEST").is_some() {
                eprintln!("diagnostic {name} {line}");
            }
            view.add_tick_callback(move |v, _| {
                if let Some(scroll) = v
                    .ancestor(gtk::ScrolledWindow::static_type())
                    .and_downcast::<gtk::ScrolledWindow>()
                {
                    if let Some(it) = v.buffer().iter_at_line(line - 1) {
                        let rect = v.iter_location(&it);
                        let adj = scroll.vadjustment();
                        adj.set_value(rect.y() as f64 - adj.page_size() * 0.4);
                    }
                }
                glib::ControlFlow::Break
            });
        }
    };
}
fn ui(app: &gtk::Application, p: Value, project_name: &str) {
    sourceview5::init();
    let provider = gtk::CssProvider::new();
    provider.load_from_data(include_str!("theme.css"));
    gtk::style_context_add_provider_for_display(
        &gdk::Display::default().unwrap(),
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
    // Une évolution incompatible du format passe par une copie migrée ;
    // une évolution compatible s’applique ici et s’écrit au prochain enregistrement.
    if format::needs_copy(&p) {
        library::migration_window(app, &p, project_name);
        return;
    }
    let p = if format::outdated(&p) {
        format::migrate(&p).map(|r| r.0).unwrap_or(p)
    } else {
        p
    };
    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title(format!("Atelier GBA — {project_name}"))
        .default_width(1230)
        .default_height(770)
        .build();
    let st = Rc::new(Studio {
        style: syntax::Style::new(),
        dock: std::cell::OnceCell::new(),
        problems: std::cell::OnceCell::new(),
        node_stack: gtk::Stack::builder()
            .hhomogeneous(false)
            .vhomogeneous(false)
            .build(),
        inspector: gtk::Stack::builder()
            .hhomogeneous(false)
            .vhomogeneous(false)
            .build(),
        animation: gtk::Stack::builder()
            .hhomogeneous(false)
            .vhomogeneous(false)
            .build(),
        focus: RefCell::new(Default::default()),
        data: RefCell::new(p),
        tabs: gtk::Notebook::builder()
            .scrollable(true)
            .hexpand(true)
            .vexpand(true)
            .build(),
        tree: col(1),
        search: gtk::SearchEntry::builder()
            .placeholder_text("Rechercher · nom ou dossier")
            .build(),
        folded: RefCell::default(),
        status: label("Prêt", "muted"),
        position: label("1 : 1", "muted"),
        scripts: RefCell::default(),
        jump: gtk::Button::new(),
        output: gtk::TextView::builder()
            .editable(false)
            .monospace(true)
            .cursor_visible(false)
            .left_margin(16)
            .top_margin(8)
            .build(),
        screen: gtk::DrawingArea::new(),
        diagnostic: RefCell::new(None),
        breakpoints: RefCell::default(),
        emu: RefCell::new(None),
        playing: Cell::new(false),
        current_rom: Cell::new(Target::Game),
        run: icon("media-playback-start-symbolic", "Compiler et jouer  ·  F5"),
        export: icon("document-save-as-symbolic", "Exporter les sources Butano"),
        pause: icon("media-playback-start-symbolic", "Lire / Pause"),
        bottom: col(0),
        right: col(0),
        revision: Cell::new(0),
        modified: Cell::new(false),
        badge: label("", "muted"),
    });
    let weak = Rc::downgrade(&st);
    let refresh = move |_: &gtk::Settings| {
        let weak = weak.clone();
        glib::idle_add_local_once(move || {
            if let Some(st) = weak.upgrade() {
                for view in st.scripts.borrow().values().filter_map(|v| v.upgrade()) {
                    st.style.apply(&view);
                }
            }
        });
    };
    window
        .settings()
        .connect_gtk_theme_name_notify(refresh.clone());
    window
        .settings()
        .connect_gtk_application_prefer_dark_theme_notify(refresh);
    window.add_css_class("atelier-glass");
    let head = gtk::HeaderBar::new();
    head.set_show_title_buttons(true);
    let logo = label(" AG ", "logo");
    head.pack_start(&logo);
    let brand = label("Atelier GBA", "strong");
    head.pack_start(&brand);
    head.pack_start(&library::menu(&st, project_name));
    let quick = icon(
        "system-search-symbolic",
        "Commandes · Ctrl+Maj+P     Ressources · Ctrl+P",
    );
    let (studio, owner) = (st.clone(), window.downgrade());
    quick.connect_clicked(move |_| {
        if let Some(win) = owner.upgrade() {
            palette::show(&studio, &win, true)
        }
    });
    head.pack_start(&quick);
    head.pack_start(&st.badge);
    head.set_title_widget(Some(&row(0)));
    let save = icon("document-save-symbolic", "Enregistrer  ·  Ctrl+S");
    st.run.add_css_class("run");
    head.pack_end(&st.run);
    head.pack_end(&launch::menu(&st));
    let config = gtk::MenuButton::builder().label("Outils…").build();
    let popover = gtk::Popover::new();
    let detail = label("Vérification en cours…", "hint");
    let preferences = col(8);
    preferences.append(&detail);
    preferences.append(&theme::glass_switch());
    let options = gtk::Button::with_label("Options de l’EDI…   Ctrl+,");
    let parent = window.downgrade();
    let studio = Rc::downgrade(&st);
    let menu = popover.downgrade();
    options.connect_clicked(move |_| {
        if let Some(p) = menu.upgrade() {
            p.popdown();
        }
        if let (Some(st), Some(win)) = (studio.upgrade(), parent.upgrade()) {
            syntax::preferences(&st, &win);
        }
    });
    preferences.append(&options);
    popover.set_child(Some(&preferences));
    config.set_popover(Some(&popover));
    let button = config.clone();
    let mut check = Some(std::thread::spawn(environment::check));
    glib::timeout_add_local(Duration::from_millis(150), move || {
        if !check.as_ref().unwrap().is_finished() {
            return glib::ControlFlow::Continue;
        }
        let (ok, text) = check
            .take()
            .unwrap()
            .join()
            .unwrap_or_else(|_| (false, "Vérification interrompue".into()));
        button.set_label(if ok { "Outils ✓" } else { "Outils ⚠" });
        detail.set_text(&text);
        glib::ControlFlow::Break
    });
    head.pack_end(&config);
    let lint = icon(
        "object-select-symbolic",
        "Valider les scènes et scripts · F4",
    );
    let l = st.clone();
    lint.connect_clicked(move |_| l.lint());
    head.pack_end(&lint);
    let publish = icon(
        "package-x-generic-symbolic",
        "Exporter la ROM de distribution · F8",
    );
    let s = st.clone();
    publish.connect_clicked(move |_| s.compile_mode(true, Target::Release));
    head.pack_end(&publish);
    head.pack_end(&st.export);
    head.pack_end(&save);
    window.set_titlebar(Some(&head));
    let s = st.clone();
    save.connect_clicked(move |_| {
        s.save();
    });
    let s = st.clone();
    st.run.connect_clicked(move |_| s.compile(true));
    let s = st.clone();
    st.export.connect_clicked(move |_| s.compile(false));
    let root = col(0);
    window.set_child(Some(&root));
    let body = row(0);
    body.set_vexpand(true);
    root.append(&body);
    let rail = col(7);
    rail.add_css_class("rail");
    body.append(
        &gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&rail)
            .build(),
    );
    let project = col(0);
    project.add_css_class("panel");
    project.set_size_request(155, -1);
    project.append(&label(&format!("   ⌄   {project_name}"), "root"));
    st.search.set_margin_start(6);
    st.search.set_margin_end(6);
    st.search.set_margin_bottom(4);
    st.search.set_tooltip_text(Some(
        "Filtrer les ressources par nom ou par dossier · plusieurs mots s’ajoutent · Échap efface",
    ));
    project.append(&st.search);
    st.search.connect_stop_search(|e| e.set_text(""));
    {
        let weak = Rc::downgrade(&st);
        st.search.connect_search_changed(move |_| {
            if let Some(st) = weak.upgrade() {
                st.refresh()
            }
        });
    }
    let files = gtk::ScrolledWindow::builder()
        .child(&st.tree)
        .vexpand(true)
        .build();
    project.append(&files);
    st.refresh();
    emulator(&st);
    let s = st.clone();
    st.tabs.connect_page_removed({
        let s = st.clone();
        move |tabs, page, _| {
            for stack in [&s.node_stack, &s.inspector, &s.animation] {
                if let Some(w) = stack.child_by_name(&page.widget_name()) {
                    stack.remove(&w)
                }
            }
            if tabs.n_pages() == 0 {
                let s = s.clone();
                glib::timeout_add_local_once(Duration::from_millis(1), move || {
                    if s.tabs.n_pages() == 0 {
                        if let Some(d) = s.dock.get() {
                            d.scene(false)
                        }
                    }
                });
            }
        }
    });
    st.tabs.connect_switch_page(move |_, page, _| {
        let state = s.clone();
        glib::timeout_add_local_once(Duration::from_millis(1), move || {
            if let Some(active) = state
                .tabs
                .current_page()
                .and_then(|i| state.tabs.nth_page(Some(i)))
            {
                let n = active.widget_name();
                let scene = state.node_stack.child_by_name(&n).is_some();
                if scene {
                    state.node_stack.set_visible_child_name(&n);
                    state.inspector.set_visible_child_name(&n);
                    state.animation.set_visible_child_name(&n);
                }
                if let Some(d) = state.dock.get() {
                    d.scene(scene)
                }
            }
        });

        let name = page.widget_name();
        let mut group = s.tree.first_child();
        while let Some(g) = group {
            let mut item = g.first_child();
            while let Some(i) = item {
                if i.widget_name() == name {
                    i.add_css_class("selected")
                } else {
                    i.remove_css_class("selected")
                }
                item = i.next_sibling();
            }
            group = g.next_sibling();
        }
        s.position
            .set_text(if s.data.borrow()["script"][&*name].is_string() {
                "1 : 1"
            } else {
                "Ressource"
            });
    });
    let start = scene::text(&st.data.borrow(), "start").to_string();
    if let Some(n) = st.data.borrow()["script"]
        .as_object()
        .unwrap()
        .keys()
        .next()
    {
        st.open("script", n)
    }
    if !start.is_empty() {
        st.open("scene", &start)
    }
    let weak = Rc::downgrade(&st);
    st.jump.connect_clicked(move |_| {
        let Some(st) = weak.upgrade() else { return };
        let b = st.output.buffer();
        let msg = b.text(&b.start_iter(), &b.end_iter(), false);
        let Some((name, line)) = refs::diagnostic(&msg) else {
            return;
        };
        reveal(&st, name, line);
    });
    // Une ligne du journal qui cite « script.gbs:12 » ouvre le script à cette ligne.
    let weak = Rc::downgrade(&st);
    let click = gtk::GestureClick::new();
    click.set_propagation_phase(gtk::PropagationPhase::Capture);
    click.connect_released(move |gesture, _, x, y| {
        let Some(st) = weak.upgrade() else { return };
        let Some(view) = gesture.widget().and_downcast::<gtk::TextView>() else {
            return;
        };
        let (bx, by) =
            view.window_to_buffer_coords(gtk::TextWindowType::Widget, x as i32, y as i32);
        let Some(at) = view.iter_at_location(bx, by) else {
            return;
        };
        let b = view.buffer();
        if b.has_selection() {
            return;
        }
        let mut start = at;
        start.set_line_offset(0);
        let mut end = at;
        if !end.ends_line() {
            end.forward_to_line_end();
        }
        let line = b.text(&start, &end, false);
        if let Some((name, n)) = refs::location(&line) {
            let name = name.to_owned();
            reveal(&st, &name, n);
        }
    });
    st.output.add_controller(click);
    st.jump.set_halign(gtk::Align::Start);
    // Panneau Compilation : « Journal » et « Problèmes ».
    let journal = col(0);
    launch::install_progress(&journal);
    journal.append(&st.jump);
    journal.append(
        &gtk::ScrolledWindow::builder()
            .child(&st.output)
            .vexpand(true)
            .build(),
    );
    let weak = Rc::downgrade(&st);
    let panel = problems::Panel::install(&st, &st.bottom, journal.upcast_ref(), move |problem| {
        let Some(st) = weak.upgrade() else { return };
        if !go(&st, &problem.place) {
            if let Some(p) = st.problems.get() {
                p.show_log()
            }
        }
    });
    let _ = st.problems.set(panel.clone());
    let first = Rc::downgrade(&st);
    glib::idle_add_local_once(move || {
        if let Some(st) = first.upgrade() {
            panel.update(&st.data.borrow(), None);
        }
    });
    st.output.add_css_class("log");
    st.message("Prêt   ·   F5 pour compiler et jouer\n  Butano   /   devkitARM     ·     Sortie   jeu/jeu.gba");
    let docks = dock::Dock::install(
        &window,
        &rail,
        &body,
        [
            project.upcast(),
            st.node_stack.clone().upcast(),
            st.tabs.clone().upcast(),
            st.inspector.clone().upcast(),
            st.right.clone().upcast(),
            st.bottom.clone().upcast(),
            st.animation.clone().upcast(),
        ],
        &st.status,
    );
    let _ = st.dock.set(docks.clone());
    plugins::install(&st, &rail, &window);
    docks.scene(!start.is_empty());
    let badge = st.badge.clone();
    window.add_tick_callback(move |w, _| {
        let wide = w.width() > 890;
        brand.set_visible(wide);
        config.set_visible(wide);
        badge.set_visible(wide);
        glib::ControlFlow::Continue
    });
    let footer = row(18);
    footer.add_css_class("footer");
    root.append(&footer);
    st.status.set_ellipsize(gtk::pango::EllipsizeMode::End);
    st.status.set_hexpand(true);
    footer.append(&st.status);
    footer.append(&st.position);
    footer.append(&label("LF      UTF-8      Rust  /  GTK4", "muted"));
    let keys = gtk::EventControllerKey::new();
    let s = st.clone();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let parent = window.downgrade();
    keys.connect_key_pressed(move |_, k, _, mods| {
        if matches!(k, gdk::Key::P | gdk::Key::p) && mods.contains(gdk::ModifierType::CONTROL_MASK)
        {
            if let Some(win) = parent.upgrade() {
                palette::show(&s, &win, mods.contains(gdk::ModifierType::SHIFT_MASK));
            }
        } else if k == gdk::Key::comma && mods.contains(gdk::ModifierType::CONTROL_MASK) {
            if let Some(win) = parent.upgrade() {
                syntax::preferences(&s, &win);
            }
        } else if k == gdk::Key::Escape
            && mods.contains(gdk::ModifierType::CONTROL_MASK)
            && launch::running()
        {
            project::cancel_build();
            s.status.set_text("Annulation de la compilation…");
        } else if k == gdk::Key::F11 {
            docks.focus_mode()
        } else if k == gdk::Key::F4 {
            s.lint()
        } else if k == gdk::Key::F8 {
            s.compile_mode(true, Target::Release)
        } else if k == gdk::Key::F7 {
            s.compile_mode(true, Target::Debug)
        } else if k == gdk::Key::F6 {
            s.compile_scene(true, true)
        } else if k == gdk::Key::F5 {
            s.compile(true)
        } else if mods.contains(gdk::ModifierType::CONTROL_MASK) && k == gdk::Key::s {
            s.save();
        } else {
            return glib::Propagation::Proceed;
        }
        glib::Propagation::Stop
    });
    window.add_controller(keys);
    let s = st.clone();
    window.connect_close_request(move |_| {
        if s.modified.get() && !s.save() {
            return glib::Propagation::Stop;
        }
        if let Some(d) = s.dock.get() {
            d.shutdown()
        }
        s.emu.borrow_mut().take();
        glib::Propagation::Proceed
    });
    window.present();
    let weak = Rc::downgrade(&st);
    let mut last = None;
    glib::timeout_add_local(Duration::from_secs(30), move || {
        let Some(s) = weak.upgrade() else {
            return glib::ControlFlow::Break;
        };
        let revision = s.revision.get();
        if s.modified.get() && last != Some(revision) {
            match recovery::snapshot(std::path::Path::new("."), &s.data.borrow()) {
                Ok(()) => last = Some(revision),
                Err(e) => s
                    .status
                    .set_text(&format!("Copie de secours impossible · {e}")),
            }
        }
        glib::ControlFlow::Continue
    });
    if recovery::latest(std::path::Path::new(".")).is_ok() {
        let prompt = gtk::MessageDialog::builder()
            .transient_for(&window)
            .modal(true)
            .text("Une copie automatique a été retrouvée")
            .secondary_text(
                "Ouvrir cette copie dans un nouveau projet ? Le projet courant reste intact.",
            )
            .build();
        prompt.add_button("Plus tard", gtk::ResponseType::Cancel);
        prompt.add_button("Ouvrir une copie", gtk::ResponseType::Accept);
        let s = st.clone();
        prompt.connect_response(move |dialog, response| {
            if response == gtk::ResponseType::Accept {
                if let Err(e) = library::rescue() {
                    s.message(&e.to_string());
                }
            }
            dialog.close();
        });
        prompt.present();
    }
    if std::env::var_os("ATELIER_TEST").is_some() {
        for index in 0..st.tabs.n_pages() {
            st.tabs.set_current_page(Some(index));
        }
        let initial = st.tabs.current_page();
        for (k, _, _) in GROUPS {
            let n = st.data.borrow()[k]
                .as_object()
                .unwrap()
                .keys()
                .next()
                .cloned();
            if let Some(n) = n {
                st.open(k, &n)
            }
        }
        st.tabs.set_current_page(initial);
        st.play();
        let app = app.clone();
        glib::timeout_add_local_once(Duration::from_secs(5), move || {
            st.emu.borrow_mut().take();
            app.quit()
        });
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args()
        .skip(1)
        .filter(|a| {
            let off = a == "--sans-plugins";
            if off {
                plugins::DISABLED.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            !off
        })
        .collect::<Vec<_>>()
        .into_iter()
        .peekable();
    if args.peek().is_some_and(|s| s == "--plugin") {
        args.next();
        let action = args.next();
        let target = args.next();
        return match (action.as_deref(), target) {
            (Some("new"), Some(name)) => {
                let dir = plugins::create(&name)?;
                println!(
                    "Plugin créé · {}\nLe compiler et l’installer : ./atelier-gba --plugin install {name}",
                    dir.display()
                );
                Ok(())
            }
            (Some("install"), Some(target)) => {
                let path = plugins::install_from(&target)?;
                println!(
                    "Plugin installé · {}\nRelancer l’EDI pour le charger.",
                    path.display()
                );
                Ok(())
            }
            (Some(op @ ("enable"|"disable")), Some(file))=>{
                plugins::activate_file(&file,op=="enable")?;
                println!("Modification enregistrée · relancer l’EDI");
                Ok(())
            }
            (Some("list"), None) => {
                println!("{}", plugins::list());
                Ok(())
            }
            _ => Err(
                "Utiliser --plugin new <nom>, --plugin install <nom ou dossier> ou --plugin list, --plugin enable/disable <lib.so>"
                    .into(),
            ),
        };
    }
    if args.peek().is_some_and(|s| s == "--doctor") {
        let (ok, report) = environment::check();
        println!("{report}");
        return if ok {
            Ok(())
        } else {
            Err("Vérifier les outils signalés".into())
        };
    }
    if args.peek().is_some_and(|s| s == "--build-reference") {
        let folder = library::root().join("tests/orbite-reference");
        fs::create_dir_all(&folder)?;
        std::env::set_current_dir(folder)?;
        let p: Value = serde_json::from_str(include_str!("../tests/atelier04.json"))?;
        export(&p)?;
        if !build()? {
            return Err("Échec de compilation de la référence".into());
        }
        return Ok(());
    }
    let name = if args.peek().is_some_and(|s| s == "--project") {
        args.next();
        args.next().ok_or("Nom du projet manquant")?
    } else {
        "Orbite".to_owned()
    };
    let command = args.next();
    if command.as_deref() == Some("--new") {
        library::new_project(&args.next().ok_or("Nom requis")?, args.next().as_deref())?;
        return Ok(());
    }
    std::env::set_current_dir(library::folder(&name)?)?;
    if command.as_deref() == Some("--secours") {
        library::restore_snapshot(&args.next().ok_or("Donner un nouveau nom de projet")?)?;
        return Ok(());
    }
    if command.as_deref() == Some("--recover") {
        let destination = args.next().ok_or("Donner un nouveau nom de projet")?;
        library::recover(&destination)?;
        println!("Projet récupéré · {destination}");
        return Ok(());
    }
    let p = fs::read("projet.json")
        .and_then(|b| recovery::parse(&b))
        .map_err(|e| {
            format!(
                "{e} · Si une copie précédente existe, utiliser --project {name} --recover secours"
            )
        })?;
    format::version(&p)?;
    if command.as_deref() == Some("--migrer") {
        if !format::outdated(&p) {
            println!("Projet déjà au format {}", format::VERSION);
            return Ok(());
        }
        let (copy, report) = library::migrate_copy(&name, &p)?;
        println!("{report}");
        println!("Ouvrir la copie · ./atelier-gba --project {copy}");
        return Ok(());
    }
    // Les commandes sans fenêtre travaillent sur une migration en mémoire.
    let p = if format::outdated(&p) && command.is_some() {
        format::migrate(&p)?.0
    } else {
        p
    };
    match command.as_deref() {
        Some("--release") | Some("--diagnostic") | Some("--scene") => {
            let target = if command.as_deref() == Some("--diagnostic") {
                Target::Debug
            } else if command.as_deref() == Some("--scene") {
                Target::Scene
            } else {
                Target::Release
            };
            let ok = if target == Target::Release {
                release(&p)?
            } else {
                export_mode(&p, target, args.next().as_deref())?;
                build_mode(target)?
            };
            if !ok {
                return Err("Échec de compilation · compilation.log".into());
            }
            println!("{}", target.report()?);
            return Ok(());
        }
        Some("--paquet") => return Ok(packages::export(&p, args)?),
        Some("--export") => return Ok(export(&p)?),
        Some("--build") => {
            export(&p)?;
            if !build()? {
                return Err("Échec de compilation · compilation.log".into());
            }
            return Ok(());
        }
        _ => (),
    }
    let app = gtk::Application::builder()
        .application_id(format!("fr.ateliergba.Studio.{name}"))
        .build();
    app.connect_activate(move |a| {
        if let Some(w) = a.active_window() {
            w.present()
        } else {
            ui(a, p.clone(), &name)
        }
    });
    app.run_with_args(&["atelier-gba"]);
    Ok(())
}
