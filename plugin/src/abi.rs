//! Frontière binaire entre l’EDI et les plugins.
//!
//! Rust n’a pas d’interface binaire stable : un plugin et l’EDI peuvent être
//! compilés avec des versions différentes du compilateur. Tout ce qui traverse
//! la frontière est donc `#[repr(C)]` et passe par des fonctions `extern "C"`.
//! Les widgets GTK traversent sous forme de pointeur `GtkWidget*` : GTK est une
//! bibliothèque C partagée par tout le processus, ce qui rend l’échange sûr.
//!
//! Toute modification incompatible de ce fichier doit augmenter [`ABI_VERSION`]
//! et changer le nom du symbole [`ENTRY`].

use std::ffi::c_void;

/// Version de l’interface. L’EDI refuse un plugin qui annonce une autre version.
pub const ABI_VERSION: u32 = 1;

/// Symbole exporté par chaque plugin, généré par la macro [`crate::plugin!`].
pub const ENTRY: &[u8] = b"atelier_plugin_v1\0";

/// Signature du symbole [`ENTRY`].
pub type Entry = unsafe extern "C" fn() -> *const PluginDesc;

/// Chaîne UTF-8 empruntée, valable pendant l’appel uniquement, sauf mention contraire.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Str {
    pub ptr: *const u8,
    pub len: usize,
}

impl Str {
    pub const EMPTY: Str = Str {
        ptr: std::ptr::null(),
        len: 0,
    };

    pub fn new(s: &str) -> Self {
        Str {
            ptr: s.as_ptr(),
            len: s.len(),
        }
    }

    /// # Safety
    /// `self` doit désigner une zone valide pendant toute la durée de `'a`.
    /// Une chaîne nulle ou qui n’est pas en UTF-8 donne une chaîne vide.
    pub unsafe fn as_str<'a>(self) -> &'a str {
        if self.ptr.is_null() {
            return "";
        }
        std::str::from_utf8(std::slice::from_raw_parts(self.ptr, self.len)).unwrap_or("")
    }
}

/// Fonction de rappel qui reçoit une chaîne empruntée. Le destinataire la copie
/// s’il veut la garder.
pub type Sink = extern "C" fn(ctx: *mut c_void, text: Str);

/// Niveaux acceptés par [`HostApi::report`].
pub const LEVEL_INFO: u32 = 0;
pub const LEVEL_WARNING: u32 = 1;
pub const LEVEL_ERROR: u32 = 2;

/// Fonctions que l’EDI fournit à un plugin. La structure reste valide tant que
/// l’EDI tourne. Toutes les fonctions doivent être appelées depuis le fil
/// principal GTK.
#[repr(C)]
pub struct HostApi {
    /// Toujours [`ABI_VERSION`]. À lire avant tout autre champ.
    pub abi: u32,
    /// Contexte opaque à repasser à chaque fonction.
    pub ctx: *mut c_void,
    /// Envoie le projet courant, en JSON, à `sink`.
    pub project: extern "C" fn(ctx: *mut c_void, sink: Sink, sink_ctx: *mut c_void),
    /// Remplace le projet par `project` (JSON) après validation. `label` décrit
    /// la modification pour l’historique. En cas de refus, le message d’erreur
    /// est envoyé à `sink` et la fonction renvoie `false`.
    pub apply: extern "C" fn(
        ctx: *mut c_void,
        label: Str,
        project: Str,
        sink: Sink,
        sink_ctx: *mut c_void,
    ) -> bool,
    /// Affiche un message dans la barre d’état (info) ou dans le panneau
    /// Compilation (avertissement, erreur).
    pub report: extern "C" fn(ctx: *mut c_void, level: u32, text: Str),
    /// Ouvre une ressource dans l’éditeur : `kind` vaut `scene`, `script`,
    /// `sprite`, `musique` ou `son`.
    pub open: extern "C" fn(ctx: *mut c_void, kind: Str, name: Str),
}

/// Description d’un panneau fourni par un plugin.
#[repr(C)]
pub struct PanelDesc {
    /// Identifiant stable, en minuscules.
    pub id: Str,
    /// Titre affiché dans l’onglet.
    pub title: Str,
    /// Nom d’icône symbolique GTK.
    pub icon: Str,
    /// Construit le panneau. Renvoie un `GtkWidget*` dont la référence est
    /// transférée à l’EDI, ou un pointeur nul en cas d’échec.
    pub build: extern "C" fn(host: *const HostApi) -> *mut c_void,
}

/// Description complète d’un plugin. Les chaînes et le tableau de panneaux
/// restent valides tant que la bibliothèque est chargée.
#[repr(C)]
pub struct PluginDesc {
    /// Toujours [`ABI_VERSION`]. L’EDI le lit avant tout autre champ.
    pub abi: u32,
    pub name: Str,
    pub version: Str,
    pub description: Str,
    pub panels: *const PanelDesc,
    pub panel_count: usize,
    /// Reçoit les événements de l’EDI : `kind` est le nom de l’événement et
    /// `data` un objet JSON.
    pub event: extern "C" fn(kind: Str, data: Str),
}
