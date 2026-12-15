//! # atelier-plugin
//!
//! Bibliothèque pour écrire des plugins Rust natifs pour Atelier GBA.
//!
//! Un plugin est une bibliothèque dynamique (`crate-type = ["cdylib"]`) que
//! l’EDI charge au démarrage depuis `~/.local/share/atelier-gba/plugins/`. Il
//! peut ajouter des panneaux GTK4, lire et modifier le projet, et réagir aux
//! événements de l’EDI.
//!
//! ```ignore
//! use atelier_plugin::{gtk, gtk::prelude::*, Host, Panel};
//!
//! struct Bonjour;
//! impl Panel for Bonjour {
//!     const ID: &'static str = "bonjour";
//!     const TITLE: &'static str = "Bonjour";
//!     fn build(host: Host) -> gtk::Widget {
//!         let n = host.project()["sprite"].as_object().map_or(0, |s| s.len());
//!         gtk::Label::new(Some(&format!("{n} sprites"))).upcast()
//!     }
//! }
//!
//! atelier_plugin::plugin! {
//!     name: "bonjour",
//!     version: env!("CARGO_PKG_VERSION"),
//!     description: "Compte les sprites",
//!     panels: [Bonjour],
//! }
//! ```
//!
//! Un plugin natif s’exécute avec les mêmes droits que l’EDI, sans bac à sable.
//! Les paniques sont interceptées à la frontière avec l’EDI. Dans les rappels
//! GTK (clic sur un bouton…), entourer le code de [`Host::guard`] pour qu’une
//! panique désactive l’action au lieu de fermer l’EDI.

pub mod abi;

pub use gtk;
pub use serde_json;

use abi::{HostApi, PanelDesc, PluginDesc, Str};
use serde_json::Value;
use std::{
    cell::{Cell, RefCell},
    ffi::c_void,
    panic::{catch_unwind, AssertUnwindSafe},
    rc::Rc,
};

/// Accès à l’EDI depuis un plugin. Copiable, à utiliser uniquement sur le fil
/// principal GTK.
#[derive(Clone, Copy)]
pub struct Host {
    api: &'static HostApi,
}

extern "C" fn collect(ctx: *mut c_void, text: Str) {
    // SAFETY: `ctx` est le `&mut String` passé par `Host` juste avant l’appel.
    let out = unsafe { &mut *(ctx as *mut String) };
    out.push_str(unsafe { text.as_str() });
}

impl Host {
    /// # Safety
    /// `api` doit désigner une [`HostApi`] valide pendant toute la vie du plugin.
    unsafe fn from_raw(api: *const HostApi) -> Option<Self> {
        let api = api.as_ref()?;
        (api.abi == abi::ABI_VERSION).then_some(Host { api })
    }

    /// Projet courant, en JSON.
    pub fn project_text(&self) -> String {
        let mut out = String::new();
        (self.api.project)(self.api.ctx, collect, &mut out as *mut String as *mut c_void);
        out
    }

    /// Projet courant. Renvoie `Value::Null` si l’EDI n’a pas pu le fournir.
    pub fn project(&self) -> Value {
        serde_json::from_str(&self.project_text()).unwrap_or(Value::Null)
    }

    /// Remplace le projet. L’EDI valide le projet complet avant de l’accepter :
    /// en cas de refus, le projet en mémoire reste inchangé et le message
    /// d’erreur est renvoyé. `label` décrit la modification, par exemple
    /// « Supprimer 3 sprites ».
    pub fn apply(&self, label: &str, project: &Value) -> Result<(), String> {
        let text = project.to_string();
        let mut error = String::new();
        let ok = (self.api.apply)(
            self.api.ctx,
            Str::new(label),
            Str::new(&text),
            collect,
            &mut error as *mut String as *mut c_void,
        );
        if ok {
            Ok(())
        } else if error.is_empty() {
            Err("Modification refusée par l’EDI".into())
        } else {
            Err(error)
        }
    }

    /// Message dans la barre d’état.
    pub fn info(&self, text: &str) {
        (self.api.report)(self.api.ctx, abi::LEVEL_INFO, Str::new(text))
    }

    /// Avertissement dans le panneau Compilation.
    pub fn warn(&self, text: &str) {
        (self.api.report)(self.api.ctx, abi::LEVEL_WARNING, Str::new(text))
    }

    /// Erreur dans le panneau Compilation.
    pub fn error(&self, text: &str) {
        (self.api.report)(self.api.ctx, abi::LEVEL_ERROR, Str::new(text))
    }

    /// Ouvre une ressource dans l’éditeur. `kind` vaut `scene`, `script`,
    /// `sprite`, `musique` ou `son`.
    pub fn open(&self, kind: &str, name: &str) {
        (self.api.open)(self.api.ctx, Str::new(kind), Str::new(name))
    }

    /// Exécute `f` en interceptant une éventuelle panique, qui est alors
    /// signalée comme erreur dans l’EDI. À utiliser dans les rappels GTK : une
    /// panique qui remonte jusqu’à GTK fermerait l’EDI.
    pub fn guard<R>(&self, f: impl FnOnce() -> R) -> Option<R> {
        match catch_unwind(AssertUnwindSafe(f)) {
            Ok(r) => Some(r),
            Err(payload) => {
                self.error(&format!("Panique dans le plugin · {}", panic_text(&*payload)));
                None
            }
        }
    }
}

fn panic_text(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "cause inconnue".into())
}

/// Événements envoyés par l’EDI.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Event {
    /// Le projet en mémoire a changé. `revision` augmente à chaque modification.
    Modified { revision: u64 },
    /// Le projet a été enregistré sur disque.
    Saved,
    /// Une compilation s’est terminée.
    Compiled { ok: bool },
    /// Une ressource a été ouverte dans l’éditeur.
    Opened { kind: String, name: String },
    /// Événement apparu dans une version plus récente de l’EDI.
    Other { kind: String, data: Value },
}

impl Event {
    /// Décode un événement reçu de l’EDI.
    pub fn parse(kind: &str, data: &str) -> Self {
        let data: Value = serde_json::from_str(data).unwrap_or(Value::Null);
        let text = |k: &str| data[k].as_str().unwrap_or("").to_owned();
        match kind {
            "modified" => Event::Modified {
                revision: data["revision"].as_u64().unwrap_or(0),
            },
            "saved" => Event::Saved,
            "compiled" => Event::Compiled {
                ok: data["ok"].as_bool().unwrap_or(false),
            },
            "opened" => Event::Opened {
                kind: text("kind"),
                name: text("name"),
            },
            _ => Event::Other {
                kind: kind.to_owned(),
                data,
            },
        }
    }
}

type Handler = Rc<dyn Fn(&Event)>;

thread_local! {
    static HANDLERS: RefCell<Vec<Handler>> = const { RefCell::new(Vec::new()) };
    static HOST: Cell<Option<Host>> = const { Cell::new(None) };
}

/// Appelle `f` à chaque événement de l’EDI. Une panique dans `f` est
/// interceptée et signalée.
pub fn on_event(f: impl Fn(&Event) + 'static) {
    HANDLERS.with(|h| h.borrow_mut().push(Rc::new(f)));
}

/// Panneau ancrable fourni par un plugin.
pub trait Panel: 'static {
    /// Identifiant stable, en minuscules, unique dans le plugin.
    const ID: &'static str;
    /// Titre de l’onglet.
    const TITLE: &'static str;
    /// Icône symbolique GTK.
    const ICON: &'static str = "application-x-addon-symbolic";
    /// Construit le panneau. Appelé une fois, sur le fil principal GTK.
    fn build(host: Host) -> gtk::Widget;
}

fn report_panic(what: &str, payload: &(dyn std::any::Any + Send)) {
    let text = format!("{what} · {}", panic_text(payload));
    match HOST.with(Cell::get) {
        Some(host) => host.error(&text),
        None => eprintln!("{text}"),
    }
}

#[doc(hidden)]
pub extern "C" fn __build<P: Panel>(api: *const HostApi) -> *mut c_void {
    let result = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: l’EDI garantit que `api` reste valide pendant toute sa vie.
        let host = unsafe { Host::from_raw(api) }?;
        HOST.with(|h| h.set(Some(host)));
        // La copie de gtk-rs propre au plugin doit savoir que GTK est déjà
        // initialisé par l’EDI : gtk_init_check ne fait rien de plus.
        gtk::init().ok()?;
        let widget = P::build(host);
        use gtk::glib::translate::IntoGlibPtr;
        // La référence est transférée à l’EDI, qui la reprend avec `from_glib_full`.
        let ptr: *mut gtk::ffi::GtkWidget = widget.into_glib_ptr();
        Some(ptr as *mut c_void)
    }));
    match result {
        Ok(Some(ptr)) => ptr,
        Ok(None) => std::ptr::null_mut(),
        Err(payload) => {
            report_panic(&format!("Panneau {}", P::TITLE), &*payload);
            std::ptr::null_mut()
        }
    }
}

#[doc(hidden)]
pub extern "C" fn __event(kind: Str, data: Str) {
    // SAFETY: les chaînes sont valides pendant l’appel.
    let event = Event::parse(unsafe { kind.as_str() }, unsafe { data.as_str() });
    let handlers = HANDLERS.with(|h| h.borrow().clone());
    for handler in handlers {
        if let Err(payload) = catch_unwind(AssertUnwindSafe(|| handler(&event))) {
            report_panic("Événement", &*payload);
        }
    }
}

#[doc(hidden)]
pub fn __panel<P: Panel>() -> PanelDesc {
    PanelDesc {
        id: Str::new(P::ID),
        title: Str::new(P::TITLE),
        icon: Str::new(P::ICON),
        build: __build::<P>,
    }
}

#[doc(hidden)]
pub fn __describe(
    name: &'static str,
    version: &'static str,
    description: &'static str,
    panels: Vec<PanelDesc>,
) -> *const PluginDesc {
    let panels: &'static [PanelDesc] = Box::leak(panels.into_boxed_slice());
    Box::leak(Box::new(PluginDesc {
        abi: abi::ABI_VERSION,
        name: Str::new(name),
        version: Str::new(version),
        description: Str::new(description),
        panels: panels.as_ptr(),
        panel_count: panels.len(),
        event: __event,
    }))
}

/// Déclare le plugin et exporte son point d’entrée. À appeler une seule fois,
/// à la racine de la crate.
///
/// ```ignore
/// atelier_plugin::plugin! {
///     name: "inutilises",
///     version: env!("CARGO_PKG_VERSION"),
///     description: "Liste les sprites inutilisés",
///     panels: [Inutilises],
/// }
/// ```
#[macro_export]
macro_rules! plugin {
    (
        name: $name:expr,
        version: $version:expr,
        description: $description:expr,
        panels: [$($panel:ty),* $(,)?] $(,)?
    ) => {
        #[unsafe(no_mangle)]
        pub extern "C" fn atelier_plugin_v1() -> *const $crate::abi::PluginDesc {
            $crate::__describe(
                $name,
                $version,
                $description,
                ::std::vec![$($crate::__panel::<$panel>()),*],
            )
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_are_decoded() {
        assert_eq!(
            Event::parse("modified", r#"{"revision":7}"#),
            Event::Modified { revision: 7 }
        );
        assert_eq!(Event::parse("saved", "{}"), Event::Saved);
        assert_eq!(
            Event::parse("compiled", r#"{"ok":true}"#),
            Event::Compiled { ok: true }
        );
        assert_eq!(
            Event::parse("opened", r#"{"kind":"sprite","name":"fusee"}"#),
            Event::Opened {
                kind: "sprite".into(),
                name: "fusee".into()
            }
        );
        assert!(matches!(Event::parse("futur", "pas du json"), Event::Other { .. }));
    }

    #[test]
    fn strings_round_trip() {
        let s = "Éditeur ✓";
        assert_eq!(unsafe { Str::new(s).as_str() }, s);
        assert_eq!(unsafe { Str::EMPTY.as_str() }, "");
    }

    struct Vide;
    impl Panel for Vide {
        const ID: &'static str = "vide";
        const TITLE: &'static str = "Vide";
        fn build(_: Host) -> gtk::Widget {
            unreachable!()
        }
    }

    #[test]
    fn description_is_complete() {
        let desc = __describe("essai", "1.0", "Essai", vec![__panel::<Vide>()]);
        let desc = unsafe { &*desc };
        assert_eq!(desc.abi, abi::ABI_VERSION);
        assert_eq!(unsafe { desc.name.as_str() }, "essai");
        assert_eq!(desc.panel_count, 1);
        let panel = unsafe { &*desc.panels };
        assert_eq!(unsafe { panel.icon.as_str() }, "application-x-addon-symbolic");
        // Un HostApi absent ou d’une autre version est refusé sans appeler le panneau.
        assert!((panel.build)(std::ptr::null()).is_null());
    }

    #[test]
    fn handler_panics_are_contained() {
        on_event(|_| panic!("essai"));
        let reached = Rc::new(Cell::new(false));
        let r = reached.clone();
        on_event(move |_| r.set(true));
        __event(Str::new("saved"), Str::new("{}"));
        assert!(reached.get());
    }
}
