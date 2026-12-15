//! Chargement des plugins Rust natifs (voir la crate `atelier-plugin`).
//!
//! Les plugins sont lus uniquement dans le dossier de l’utilisateur
//! (`~/.local/share/atelier-gba/plugins/`), jamais dans le dossier d’un projet :
//! ouvrir un projet reçu d’un tiers ne doit pas exécuter de code. Une
//! bibliothèque chargée n’est jamais déchargée, car ses widgets et ses rappels
//! restent référencés par GTK.

use super::*;
use atelier_plugin::abi::{self, HostApi, PluginDesc, Sink, Str};
use gtk::glib::translate::FromGlibPtrFull;
use std::{
    ffi::c_void,
    io,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicBool, Ordering},
};

/// Positionné par `--sans-plugins`.
pub static DISABLED: AtomicBool = AtomicBool::new(false);

struct Loaded {
    name: String,
    version: String,
    description: String,
    path: PathBuf,
    panels: usize,
    event: extern "C" fn(Str, Str),
}

thread_local! {
    static STUDIO: RefCell<std::rc::Weak<Studio>> = RefCell::new(std::rc::Weak::new());
    static LOADED: RefCell<Vec<Loaded>> = const { RefCell::new(Vec::new()) };
    static EMITTING: Cell<bool> = const { Cell::new(false) };
    static PENDING: Cell<bool> = const { Cell::new(false) };
}

/// Dossier des plugins installés. `ATELIER_PLUGINS` permet d’en changer.
pub fn folder() -> PathBuf {
    if let Some(dir) = std::env::var_os("ATELIER_PLUGINS") {
        return dir.into();
    }
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_default()
        .join("atelier-gba/plugins")
}

fn enabled() -> bool {
    !DISABLED.load(Ordering::Relaxed)
        && std::env::var_os("ATELIER_TEST").is_none()
        && std::env::var_os("ATELIER_DOCK_TEST").is_none()
}

fn studio() -> Option<Rc<Studio>> {
    STUDIO.with(|s| s.borrow().upgrade())
}

fn plugin_name(ctx: *mut c_void) -> &'static str {
    // SAFETY: `ctx` est le nom du plugin, alloué et laissé en mémoire par `load`.
    unsafe { (ctx as *const String).as_ref() }.map_or("plugin", |s| s.as_str())
}

// Les fonctions suivantes sont appelées par les plugins. Une panique y
// fermerait l’EDI : elles n’utilisent que des emprunts non bloquants.

extern "C" fn host_project(_ctx: *mut c_void, sink: Sink, sink_ctx: *mut c_void) {
    let Some(st) = studio() else { return };
    let Ok(data) = st.data.try_borrow() else {
        return;
    };
    let text = data.to_string();
    drop(data);
    sink(sink_ctx, Str::new(&text));
}

extern "C" fn host_apply(
    ctx: *mut c_void,
    label: Str,
    project: Str,
    sink: Sink,
    sink_ctx: *mut c_void,
) -> bool {
    let fail = |text: &str| {
        sink(sink_ctx, Str::new(text));
        false
    };
    let Some(st) = studio() else {
        return fail("EDI indisponible");
    };
    // SAFETY: chaînes valides pendant l’appel.
    let (label, text) = unsafe { (label.as_str(), project.as_str()) };
    // Même validation qu’à l’ouverture d’un projet.
    let value = match recovery::parse(text.as_bytes()) {
        Ok(v) => v,
        Err(e) => return fail(&format!("Projet refusé · {e}")),
    };
    let Ok(mut data) = st.data.try_borrow_mut() else {
        return fail("Projet en cours d’utilisation, réessayer");
    };
    *data = value;
    drop(data);
    st.dirty();
    st.status
        .set_text(&format!("{} · {label}", plugin_name(ctx)));
    glib::idle_add_local_once(move || st.refresh());
    true
}

extern "C" fn host_report(ctx: *mut c_void, level: u32, text: Str) {
    let Some(st) = studio() else { return };
    // SAFETY: chaîne valide pendant l’appel.
    let text = unsafe { text.as_str() };
    let name = plugin_name(ctx);
    match level {
        abi::LEVEL_INFO => st.status.set_text(&format!("{name} · {text}")),
        abi::LEVEL_WARNING => st.message(&format!("Avertissement · {name} · {text}")),
        _ => {
            st.show_panel(dock::LOG);
            st.message(&format!("Erreur · {name} · {text}"))
        }
    }
}

extern "C" fn host_open(_ctx: *mut c_void, kind: Str, name: Str) {
    let Some(st) = studio() else { return };
    // SAFETY: chaînes valides pendant l’appel.
    let (kind, name) = unsafe { (kind.as_str(), name.as_str().to_owned()) };
    let Some(k) = std::iter::once("scene")
        .chain(GROUPS.iter().map(|g| g.0))
        .find(|k| *k == kind)
    else {
        return;
    };
    if st.data.try_borrow().map_or(true, |d| d[k][&name].is_null()) {
        return;
    }
    glib::idle_add_local_once(move || st.open(k, &name));
}

/// Signale une modification du projet. Les modifications d’un même passage de
/// la boucle GTK sont regroupées en un seul événement, envoyé une fois les
/// emprunts du projet relâchés.
pub fn modified() {
    if LOADED.with(|l| l.borrow().is_empty()) || PENDING.with(|p| p.replace(true)) {
        return;
    }
    glib::idle_add_local_once(|| {
        PENDING.with(|p| p.set(false));
        if let Some(st) = studio() {
            emit(
                "modified",
                serde_json::json!({ "revision": st.revision.get() }),
            );
        }
    });
}

/// Transmet un événement à tous les plugins. Un événement émis pendant la
/// diffusion d’un autre est ignoré, pour éviter les boucles.
pub fn emit(kind: &str, data: Value) {
    let handlers: Vec<_> = LOADED.with(|l| l.borrow().iter().map(|p| p.event).collect());
    if handlers.is_empty() || EMITTING.with(|e| e.replace(true)) {
        return;
    }
    let text = data.to_string();
    for handler in handlers {
        handler(Str::new(kind), Str::new(&text));
    }
    EMITTING.with(|e| e.set(false));
}

/// # Safety
/// Charger une bibliothèque exécute son code d’initialisation : le fichier doit
/// provenir d’une source de confiance.
unsafe fn open_library(path: &Path) -> Result<&'static PluginDesc, String> {
    let lib = libloading::Library::new(path).map_err(|e| e.to_string())?;
    let entry: abi::Entry = *lib.get::<abi::Entry>(abi::ENTRY).map_err(|_| {
        "symbole atelier_plugin_v1 absent · ce fichier n’est pas un plugin Atelier GBA ou vise une autre version de l’API".to_string()
    })?;
    // Jamais déchargée : les widgets du plugin restent référencés.
    std::mem::forget(lib);
    let desc = entry().as_ref().ok_or("description absente")?;
    if desc.abi != abi::ABI_VERSION {
        return Err(format!(
            "API {} attendue, le plugin vise l’API {} · le recompiler avec atelier-plugin à jour",
            abi::ABI_VERSION,
            desc.abi
        ));
    }
    Ok(desc)
}

type Built = (String, String, String, gtk::Widget);

fn load(path: &Path, panels: &mut Vec<Built>) -> Result<(), String> {
    // SAFETY: le dossier des plugins appartient à l’utilisateur, qui y place
    // lui-même les plugins auxquels il fait confiance.
    let desc = unsafe { open_library(path) }?;
    // SAFETY: chaînes valides tant que la bibliothèque est chargée, c’est-à-dire toujours.
    let name = unsafe { desc.name.as_str() }.to_owned();
    if name.is_empty() {
        return Err("plugin sans nom".into());
    }
    if LOADED.with(|l| l.borrow().iter().any(|p| p.name == name)) {
        return Err(format!("un plugin nommé {name} est déjà chargé"));
    }
    let ctx = Box::leak(Box::new(name.clone())) as *const String as *mut c_void;
    let api: &'static HostApi = Box::leak(Box::new(HostApi {
        abi: abi::ABI_VERSION,
        ctx,
        project: host_project,
        apply: host_apply,
        report: host_report,
        open: host_open,
    }));
    let descs = if desc.panels.is_null() || desc.panel_count == 0 {
        &[][..]
    } else {
        // SAFETY: tableau décrit par le plugin, valide tant qu’il est chargé.
        unsafe { std::slice::from_raw_parts(desc.panels, desc.panel_count) }
    };
    let mut count = 0;
    for panel in descs {
        // SAFETY: chaînes valides tant que la bibliothèque est chargée.
        let (title, icon) = unsafe { (panel.title.as_str(), panel.icon.as_str()) };
        let ptr = (panel.build)(api);
        if ptr.is_null() {
            return Err(format!("le panneau {title} n’a pas pu être construit"));
        }
        // SAFETY: le plugin transfère une référence pleine vers un GtkWidget.
        let widget = unsafe { gtk::Widget::from_glib_full(ptr as *mut gtk::ffi::GtkWidget) };
        panels.push((name.clone(), title.to_owned(), icon.to_owned(), widget));
        count += 1;
    }
    LOADED.with(|l| {
        l.borrow_mut().push(Loaded {
            name,
            // SAFETY: chaînes valides tant que la bibliothèque est chargée.
            version: unsafe { desc.version.as_str() }.to_owned(),
            description: unsafe { desc.description.as_str() }.to_owned(),
            path: path.to_owned(),
            panels: count,
            event: desc.event,
        })
    });
    Ok(())
}

/// Charge les plugins et ajoute le bouton Extensions au rail.
pub fn install(st: &Rc<Studio>, rail: &gtk::Box, window: &gtk::ApplicationWindow) {
    if !enabled() {
        return;
    }
    STUDIO.with(|s| *s.borrow_mut() = Rc::downgrade(st));
    let dir = folder();
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .map(|d| {
            d.flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|e| e == "so"))
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    let mut panels = vec![];
    let mut errors = vec![];
    for path in &files {
        if inactive(path) {
            continue;
        }
        if let Err(e) = load(path, &mut panels) {
            errors.push(format!("{} · {e}", path.display()));
        }
    }
    if !errors.is_empty() {
        st.message(&format!("Plugins non chargés\n{}", errors.join("\n")));
    }
    let book = gtk::Notebook::builder().scrollable(true).build();
    for (_, title, icon, widget) in panels {
        let tab = row(6);
        tab.append(&gtk::Image::from_icon_name(&icon));
        tab.append(&gtk::Label::new(Some(&title)));
        book.append_page(&widget, Some(&tab));
    }
    book.append_page(
        &summary(&dir, &errors),
        Some(&gtk::Label::new(Some("Plugins"))),
    );
    let extensions = gtk::Window::builder()
        .title("Extensions")
        .transient_for(window)
        .default_width(460)
        .default_height(560)
        .hide_on_close(true)
        .child(&book)
        .build();
    let count = LOADED.with(|l| l.borrow().len());
    let button = icon(
        "application-x-addon-symbolic",
        &format!(
            "Extensions · {count} plugin{}",
            if count > 1 { "s" } else { "" }
        ),
    );
    button.connect_clicked(move |_| extensions.present());
    rail.append(&button);
}

fn inactive(path: &Path) -> bool {
    path.with_extension("so.disabled")
        .try_exists()
        .unwrap_or(true)
}
fn set_active(path: &Path, active: bool) -> io::Result<()> {
    if path.extension().is_none_or(|ext| ext != "so") || !path.is_file() {
        return Err(io::Error::other("Bibliothèque .so absente"));
    }
    let flag = path.with_extension("so.disabled");
    if active {
        if inactive(path) {
            if fs::read(&flag)? != b"atelier-gba disabled" {
                return Err(io::Error::other("Fichier de désactivation inconnu"));
            }
            fs::remove_file(flag)?;
        }
    } else if !inactive(path) {
        use std::io::Write;
        fs::File::create_new(flag)?.write_all(b"atelier-gba disabled")?;
    }
    Ok(())
}
pub fn activate_file(name: &str, active: bool) -> io::Result<()> {
    if Path::new(name).file_name() != Some(std::ffi::OsStr::new(name)) {
        return Err(io::Error::other("Nom de bibliothèque attendu"));
    }
    set_active(&folder().join(name), active)
}
#[test]
fn plugin_switch() {
    let dir = std::env::temp_dir().join(format!("atelier-switch-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("atelier.so");
    fs::write(&path, b"stub").unwrap();
    set_active(&path, false).unwrap();
    assert!(inactive(&path));
    set_active(&path, true).unwrap();
    assert!(!inactive(&path));
    assert_eq!(fs::read(&path).unwrap(), b"stub");
    assert!(activate_file("../atelier.so", true).is_err());
    fs::remove_dir_all(dir).unwrap();
}
fn summary(dir: &Path, errors: &[String]) -> gtk::Widget {
    let page = col(10);
    page.set_margin_top(14);
    page.set_margin_bottom(14);
    page.set_margin_start(14);
    page.set_margin_end(14);
    LOADED.with(|l| {
        for p in l.borrow().iter() {
            page.append(&label(&format!("{} {}", p.name, p.version), "heading"));
            if !p.description.is_empty() {
                page.append(&label(&p.description, "muted"));
            }
            page.append(&label(
                &format!("{} panneau(x) · {}", p.panels, p.path.display()),
                "muted",
            ));
        }
        if l.borrow().is_empty() {
            page.append(&label("Aucun plugin chargé.", "heading"));
        }
    });
    let status = label("Appliqué au prochain lancement de l’EDI", "muted");
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "so") || !path.is_file() {
            continue;
        }
        let button = gtk::CheckButton::with_label(&entry.file_name().to_string_lossy());
        button.set_active(!inactive(&path));
        let info = status.clone();
        let syncing = Cell::new(false);
        button.connect_toggled(move |b| {
            if syncing.get() {
                return;
            }
            if let Err(e) = set_active(&path, b.is_active()) {
                info.set_text(&e.to_string());
                syncing.set(true);
                b.set_active(!inactive(&path));
                syncing.set(false);
            } else {
                info.set_text("Modification enregistrée · relancer l’EDI");
            }
        });
        page.append(&button);
    }
    page.append(&status);
    for e in errors {
        let l = label(e, "error");
        l.set_wrap(true);
        page.append(&l);
    }
    let help = label(
        &format!(
            "Les plugins sont lus au démarrage dans {}.\n\
             Créer un plugin : ./atelier-gba --plugin new nom\n\
             Le compiler et l’installer : ./atelier-gba --plugin install nom\n\
             Démarrer sans plugins : ./atelier-gba --sans-plugins\n\n\
             Un plugin s’exécute avec les mêmes droits que l’EDI. N’installer que des plugins de confiance.",
            dir.display()
        ),
        "muted",
    );
    help.set_wrap(true);
    help.set_selectable(true);
    page.append(&help);
    gtk::ScrolledWindow::builder()
        .child(&page)
        .vexpand(true)
        .build()
        .upcast()
}

const TEMPLATE_TOML: &str = r#"[package]
name = "{name}"
version = "0.1.0"
edition = "2021"

[lib]
crate-type = ["cdylib"]

[dependencies]
atelier-plugin = { path = '{sdk}' }

# Plugin indépendant de l’espace de travail de l’EDI.
[workspace]
"#;

const TEMPLATE_LIB: &str = r#"use atelier_plugin::{gtk, gtk::prelude::*, on_event, Event, Host, Panel};

struct Resume;

impl Panel for Resume {
    const ID: &'static str = "{name}";
    const TITLE: &'static str = "{name}";
    const ICON: &'static str = "view-list-symbolic";

    fn build(host: Host) -> gtk::Widget {
        let text = gtk::Label::new(None);
        text.set_margin_top(12);
        let update = {
            let text = text.clone();
            move || {
                let p = host.project();
                let count = |k: &str| p[k].as_object().map_or(0, |o| o.len());
                text.set_text(&format!(
                    "{} scènes · {} sprites · {} scripts",
                    count("scene"),
                    count("sprite"),
                    count("script")
                ));
            }
        };
        update();
        on_event(move |event| {
            if matches!(event, Event::Modified { .. }) {
                update()
            }
        });
        text.upcast()
    }
}

atelier_plugin::plugin! {
    name: "{name}",
    version: env!("CARGO_PKG_VERSION"),
    description: "Résumé du projet",
    panels: [Resume],
}
"#;

fn source_folder(name: &str) -> PathBuf {
    library::root().join("plugins").join(name)
}

/// `--plugin new <nom>` : crée un plugin prêt à compiler dans `plugins/<nom>`.
pub fn create(name: &str) -> io::Result<PathBuf> {
    if name.is_empty()
        || name.len() > 32
        || !name.starts_with(|c: char| c.is_ascii_lowercase())
        || !name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
    {
        return Err(io::Error::other(
            "Nom de plugin invalide · minuscules, chiffres, - et _",
        ));
    }
    let dir = source_folder(name);
    fs::create_dir_all(dir.parent().unwrap())?;
    fs::create_dir(&dir)?;
    fs::create_dir(dir.join("src"))?;
    let sdk = library::root().join("plugin");
    fs::write(
        dir.join("Cargo.toml"),
        TEMPLATE_TOML
            .replace("{name}", name)
            .replace("{sdk}", &sdk.to_string_lossy()),
    )?;
    fs::write(dir.join("src/lib.rs"), TEMPLATE_LIB.replace("{name}", name))?;
    Ok(dir)
}

/// `--plugin install <nom ou dossier>` : compile le plugin avec Cargo et copie
/// la bibliothèque dans le dossier des plugins.
pub fn install_from(target: &str) -> Result<PathBuf, String> {
    let dir = if Path::new(target).join("Cargo.toml").is_file() {
        PathBuf::from(target)
    } else {
        source_folder(target)
    };
    let manifest = dir.join("Cargo.toml");
    if !manifest.is_file() {
        return Err(format!("{} introuvable", manifest.display()));
    }
    let out = Command::new("cargo")
        .args([
            "build",
            "--release",
            "--message-format=json-render-diagnostics",
            "--manifest-path",
        ])
        .arg(&manifest)
        .stderr(std::process::Stdio::inherit())
        .output()
        .map_err(|e| format!("cargo · {e}"))?;
    if !out.status.success() {
        return Err("Échec de compilation du plugin".into());
    }
    let library = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|m| {
            m["reason"] == "compiler-artifact"
                && m["target"]["kind"]
                    .as_array()
                    .is_some_and(|k| k.iter().any(|k| k == "cdylib"))
        })
        .filter_map(|m| {
            m["filenames"]
                .as_array()?
                .iter()
                .find_map(|f| f.as_str().filter(|f| f.ends_with(".so")).map(PathBuf::from))
        })
        .last()
        .ok_or("Aucune bibliothèque cdylib produite · vérifier crate-type dans Cargo.toml")?;
    let dest_dir = folder();
    fs::create_dir_all(&dest_dir).map_err(|e| e.to_string())?;
    let dest = dest_dir.join(library.file_name().unwrap());
    // Remplacer par renommage : un EDI ouvert garde l’ancienne version chargée.
    let temp = dest.with_extension("so.tmp");
    fs::copy(&library, &temp).map_err(|e| e.to_string())?;
    fs::rename(&temp, &dest).map_err(|e| e.to_string())?;
    Ok(dest)
}

/// `--plugin list`
pub fn list() -> String {
    let dir = folder();
    let mut names: Vec<String> = fs::read_dir(&dir)
        .map(|d| {
            d.flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|e| e == "so"))
                .map(|p| {
                    format!(
                        "{} · {}",
                        p.display(),
                        if inactive(&p) {
                            "désactivé"
                        } else {
                            "activé"
                        }
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    if names.is_empty() {
        format!("Aucun plugin dans {}", dir.display())
    } else {
        names.join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn template_has_no_placeholder_left() {
        let toml = TEMPLATE_TOML
            .replace("{name}", "essai")
            .replace("{sdk}", "/x");
        let lib = TEMPLATE_LIB.replace("{name}", "essai");
        assert!(!toml.contains("{name}") && !toml.contains("{sdk}"));
        assert!(!lib.contains("{name}"));
        assert!(lib.contains("const ID: &'static str = \"essai\""));
    }

    #[test]
    fn invalid_names_are_refused() {
        for name in ["", "Majuscule", "1chiffre", "a b", "../evasion"] {
            assert!(create(name).is_err(), "{name}");
        }
    }

    #[test]
    fn non_plugin_library_is_refused() {
        match unsafe { open_library(Path::new("/chemin/absent.so")) } {
            Ok(_) => panic!("une bibliothèque absente ne doit pas se charger"),
            Err(err) => assert!(!err.is_empty()),
        }
    }
}
