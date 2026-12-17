mod app;
mod services;
use app::*;
mod assist;
mod completion;
mod console;
mod disk;
mod dock;
mod editor;
mod instances;
mod launch;
mod layers;
mod manager;
mod module;
mod packages;
mod plugins;
mod problems;
mod project;
mod refs;
mod resources;
mod scene;
mod script;
mod sheet;
mod sprites;
mod syntax;
mod music;
use music::{audio_edit, score_ui, tracker};
use project::{environment, recovery};
mod ui;
use ui::{palette, textedit, theme, tools};
use scene::{classes, gameplay, groups, hierarchy};
use project::library;
use sprites::animation;
use world::tileset;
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
    /// Panneau Système de fichiers : vue par dossier plutôt que par genre.
    by_folder: Cell<bool>,
    /// Tri : 0 ordre du projet, 1 nom A → Z, 2 nom Z → A.
    order: Cell<u8>,
    /// Genres masqués par le filtre, et filtre « inutilisées seulement ».
    hidden_kinds: RefCell<std::collections::HashSet<&'static str>>,
    unused_only: Cell<bool>,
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
    /// Dernière scène et dernier script affichés, pour F6, Ctrl+F1 et Ctrl+F3.
    viewed: RefCell<(String, String)>,
    /// Projet tel qu’enregistré : y revenir efface l’indicateur de modification.
    saved: RefCell<Value>,
    /// Renommages et suppressions de ressources, annulables à l’échelle du projet.
    project_undo: RefCell<Vec<resources::Step>>,
    project_redo: RefCell<Vec<resources::Step>>,
}
impl Studio {
    fn show_panel(&self, i: usize) {
        if let Some(d) = self.dock.get() {
            d.show(i)
        }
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
        if !build(project::Moteur::Gba)? {
            return Err("Échec de compilation de la référence".into());
        }
        return Ok(());
    }
    let name = if args.peek().is_some_and(|s| s == "--project") {
        args.next();
        args.next().ok_or("Nom du projet manquant")?
    } else {
        // Comme Godot : sans projet désigné, le gestionnaire de projets s’ouvre.
        manager::run();
        return Ok(());
    };
    // Un chemin désigne un dossier source ; un nom seul désigne un projet de `projets/`.
    let path = std::path::Path::new(&name);
    let by_path = name.contains('/') || path.join(disk::MANIFEST).is_file();
    let dir = if by_path {
        fs::canonicalize(path).map_err(|e| format!("{name} : {e}"))?
    } else {
        library::folder(&name)?
    };
    if !disk::is_source(&dir) {
        return Err(format!("{} : {} introuvable", dir.display(), disk::MANIFEST).into());
    }
    let (name, app_key) = if by_path {
        (
            dir.file_name()
                .map_or("projet".into(), |n| n.to_string_lossy().to_string()),
            disk::app_key(&dir),
        )
    } else {
        (name.clone(), name)
    };
    let command = args.next();
    if command.as_deref() == Some("--new") {
        library::new_project(&args.next().ok_or("Nom requis")?, args.next().as_deref())?;
        return Ok(());
    }
    // Compilations, journaux, disposition et copies de secours : hors du projet.
    let work = disk::work_dir(&dir);
    fs::create_dir_all(&work)?;
    std::env::set_current_dir(&work)?;
    disk::set_source(&dir);
    manager::remember(&dir);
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
    let p = disk::load(&dir).map_err(|e| format!("{} · {e}", dir.display()))?;
    let moteur = project::Moteur::lire(&p)?;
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
                build_mode(target, moteur)?
            };
            if !ok {
                return Err("Échec de compilation · compilation.log".into());
            }
            println!("{}", target.report(moteur)?);
            return Ok(());
        }
        Some("--paquet") => return Ok(packages::export_package(&p, args)?),
        Some("--export") => return Ok(export(&p)?),
        Some("--build") => {
            export(&p)?;
            if !build(moteur)? {
                return Err("Échec de compilation · compilation.log".into());
            }
            return Ok(());
        }
        _ => (),
    }
    let app = gtk::Application::builder()
        .application_id(format!("fr.ateliergba.Studio.{app_key}"))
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
