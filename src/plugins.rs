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

extern "C" fn host_apply(ctx: *mut c_void, label: Str, project: Str, sink: Sink, sink_ctx: *mut c_void) -> bool {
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
    st.status.set_text(&format!("{} · {label}", plugin_name(ctx)));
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
            emit("modified", serde_json::json!({ "revision": st.revision.get() }));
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

#[cfg(test)]
mod tests;

mod loader;
mod registry;

pub(crate) use self::loader::{activate_file, install};
use self::loader::{inactive, set_active};
use self::registry::summary;

pub(crate) use self::registry::{create, install_from, list};
