use crate::services::node_catalog::*;
use super::*;
use crate::classes;

const CATEGORIES: [&str; 7] = [
    "Tous",
    "Organisation",
    "Affichage",
    "Personnages",
    "Interactions",
    "Interface",
    "Audio",
];







pub(super) struct Dialog {
    window: glib::WeakRef<gtk::Window>,
    world: std::rc::Weak<World>,
    parent: String,
    search: gtk::SearchEntry,
    category: gtk::ComboBoxText,
    list: gtk::ListBox,
    name: gtk::Entry,
    title: gtk::Label,
    detail: gtk::Label,
    message: gtk::Label,
    count: gtk::Label,
    create: gtk::Button,
    types: RefCell<Vec<&'static str>>,
    /// Lignes affichées : les types trouvés et leurs classes parentes, en arbre.
    rows: RefCell<Vec<&'static str>>,
    suggestion: RefCell<String>,
    /// Nœud dont on change le type, au lieu d’en créer un.
    change: Option<String>,
}

#[cfg(test)]
mod tests;

mod actions;
mod dialog;
