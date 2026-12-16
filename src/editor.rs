use super::*;
use gtk::cairo::Context;

const SHORTCUTS: &str =
    "Ctrl + Espace   Suggestions    ·    F12   Définition    ·    Ctrl + F   Rechercher    ·    F9   Point d’arrêt";
const HINT: &str = "  GBS    ·    Ctrl + Espace   Suggestions    ·    F12   Définition    ·    Maj + F12   Références    ·    F9   Point d’arrêt";
/// Catégorie des marques de point d’arrêt dans la marge.
const BREAKPOINT: &str = "atelier-breakpoint";
/// Catégorie de la marque d’erreur de compilation dans la marge.
const ERROR: &str = "atelier-error";

mod grid;
mod render;
mod script;
mod search;
pub(crate) use self::grid::grid;
use self::render::install_grid_renderer;
pub(crate) use self::script::script;
pub(crate) use self::search::color;
use self::search::{geometry, navigate, search_bar, size_controls, toggle_breakpoint};

mod swatches;
