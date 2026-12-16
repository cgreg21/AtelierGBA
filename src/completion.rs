//! Complétion contextuelle de l’éditeur GBS : une liste qui reste ouverte
//! pendant la saisie, filtrée de façon approximative (`hof` trouve
//! `$Hero.is_on_floor()`), ouverte d’elle-même après `.`, `$` ou `"`.
use super::*;
use std::cell::Cell;

/// Une proposition et sa nature, affichée à droite dans la liste.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub text: String,
    pub kind: &'static str,
}

/// Ce que la liste remplace et propose.
#[derive(Debug, Default)]
pub struct Found {
    /// Texte tapé que la proposition remplace.
    pub token: String,
    /// Curseur dans une chaîne : scène, touche ou animation.
    pub quoted: bool,
    pub items: Vec<Item>,
}

fn boundary(prev: Option<char>, c: char) -> bool {
    match prev {
        None => true,
        Some(p) => matches!(p, '_' | '.' | '$' | '/' | ' ') || (p.is_lowercase() && c.is_uppercase()),
    }
}

/// Liste ouverte : la fenêtre, ses lignes et l’endroit du texte remplacé.
struct Open {
    pop: gtk::Popover,
    list: gtk::ListBox,
    items: Rc<RefCell<Vec<Item>>>,
    start: i32,
}

/// Complétion d’un éditeur de script. Le clavier reste dans l’éditeur ;
/// ↑ ↓ choisissent, Entrée ou Tab insèrent, Échap ferme.
pub struct Completer {
    view: glib::WeakRef<gtk::TextView>,
    studio: Rc<Studio>,
    name: String,
    /// Complétion des mots de GtkSourceView, suspendue pendant celle-ci.
    words: Option<sourceview5::Completion>,
    open: RefCell<Option<Open>>,
    /// Garde contre la réouverture pendant une insertion.
    busy: Cell<bool>,
}

thread_local! {
    static RECENT: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

#[cfg(test)]
mod tests;

mod popup;
mod ranking;
mod suggestions;
use self::ranking::quoted;
pub(crate) use self::ranking::{expand, locals, score, string_context};
pub(crate) use self::suggestions::{describe, suggestions};
