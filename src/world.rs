pub use crate::services::tileset;

mod clips;
mod create;
mod drop;
mod gizmo;
mod inherit;
pub(crate) use crate::services::drop_payload::payload;
pub use inherit::new_inherited;
mod inspector;
mod links;
mod menu;
mod properties;
mod refactor;
mod signals;
mod tiles;
mod viewport;
use super::*;
use crate::hierarchy::{self, Place};
use scene::{order, text};
use std::collections::{HashMap, HashSet};
pub(crate) struct Hit {
    pub(crate) name: String,
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) w: f64,
    pub(crate) h: f64,
}
fn pick(hits: &[Hit], x: f64, y: f64) -> Option<&str> {
    hits.iter()
        .rev()
        .find(|h| (x - h.x).abs() <= h.w && (y - h.y).abs() <= h.h)
        .map(|h| h.name.as_str())
}
pub(crate) fn snap(v: f64, step: i64) -> i64 {
    (v / step as f64).round() as i64 * step
}
fn duplicate(nodes: &Value, root: &str) -> Result<(Value, String), String> {
    let names = order(nodes)?;
    if text(&nodes[root], "parent").is_empty() {
        return Err("Choisir un nœud sous la racine".into());
    }
    let branch: Vec<_> = names
        .iter()
        .filter(|n| n.as_str() == root || ancestors(nodes, n).contains(&root))
        .collect();
    if names.len() + branch.len() > 64 {
        return Err("Limite de 64 nœuds par scène".into());
    }
    let mut copy = nodes.clone();
    let mut ids: HashMap<&str, String> = HashMap::new();
    for n in branch {
        let mut v = nodes[n].clone();
        let kind = text(&v, "type");
        if matches!(kind, "TileMap" | "Camera2D" | "DialogBox") {
            return Err(format!("Un seul nœud {kind} par scène"));
        }
        let id = (2..)
            .map(|i| {
                let suffix = i.to_string();
                format!("{}{}", &n[..n.len().min(24 - suffix.len())], suffix)
            })
            .find(|id| copy[id].is_null())
            .unwrap();
        if n == root {
            let x = v["x"].as_i64().unwrap();
            v["x"] = Value::from(if x <= 344 { x + 16 } else { x - 16 });
        } else {
            v["parent"] = Value::from(ids[text(&v, "parent")].clone());
        }
        copy[&id] = v;
        ids.insert(n.as_str(), id);
    }
    Ok((copy, ids[root].clone()))
}
struct World {
    tiles: tiles::Tiles,
    linked: RefCell<Option<instances::Flat>>,
    revision: Cell<u64>,
    /// Enfant d’instance sélectionné (« Enfants modifiables ») : instance, nom source.
    inner: RefCell<Option<(String, String)>>,
    view: Cell<viewport::View>,
    fit: gtk::Button,
    /// Mode Vue de Godot (G) : le bouton gauche déplace la vue au lieu de sélectionner.
    pan_mode: Cell<bool>,
    marquee: Cell<Option<((f64, f64), (f64, f64))>>,
    others: RefCell<Vec<String>>,
    hits: RefCell<Vec<Hit>>,
    grid: Cell<i64>,
    filter: gtk::SearchEntry,
    folded: RefCell<HashSet<String>>,
    duplicate: gtk::Button,
    /// Bouton de Godot à droite du filtre : attache un script, ou détache celui du nœud.
    attach: gtk::Button,
    /// Menu « Instancier une scène ou extraire une branche », rouvert par le clic droit.
    link_menu: RefCell<Option<gtk::MenuButton>>,
    history: Rc<tools::History>,
    st: Rc<Studio>,
    name: String,
    selected: RefCell<String>,
    tree: gtk::Box,
    props: gtk::Box,
    inspector: Rc<inspector::Inspector>,
    /// Dock Nœud : signaux et groupes du nœud sélectionné.
    node_dock: gtk::Box,
    /// Outil de la vue : gizmo::SELECT, MOVE, ROTATE ou SCALE.
    tool: Cell<u8>,
    snap: gizmo::Snap,
    node_tab: RefCell<Option<gtk::ToggleButton>>,
    groups_page: Cell<bool>,
    canvas: gtk::DrawingArea,
    scroll: gtk::Scale,
    vertical: gtk::Scale,
    brush: RefCell<String>,
    solid: Cell<u32>,
    frame: Cell<usize>,
    anim: gtk::Box,
    timeline: clips::Timeline,
}
thread_local! {
    /// Éditeurs de scène ouverts, pour sélectionner un nœud depuis ailleurs.
    static OPEN: RefCell<HashMap<String, std::rc::Weak<World>>> = RefCell::default();
}
/// Sélectionne un nœud dans l’éditeur de sa scène, s’il est ouvert.
pub fn test_terrain() {
    let w = OPEN
        .with(|o| o.borrow().get("crete").and_then(|w| w.upgrade()))
        .unwrap();
    w.test_terrain();
}

pub fn refresh_palettes() {
    let worlds = OPEN.with(|o| o.borrow().values().filter_map(|v| v.upgrade()).collect::<Vec<_>>());
    for w in worlds {
        if w.st.data.borrow()["scene"][&w.name][&*w.selected.borrow()]["type"] == "TileMap" {
            w.refresh_props();
        }
    }
}

pub fn select(scene: &str, node: &str) -> bool {
    let Some(w) = OPEN.with(|o| o.borrow().get(scene).and_then(|w| w.upgrade())) else {
        return false;
    };
    let exists = !w.st.data.borrow()["scene"][scene][node].is_null();
    if exists {
        w.choose(node);
    }
    exists
}
/// Ouvre la création dans la scène de l’onglet actif.
pub fn create_node(st: &Rc<Studio>) {
    let world = st
        .tabs
        .current_page()
        .and_then(|i| st.tabs.nth_page(Some(i)))
        .and_then(|page| OPEN.with(|o| o.borrow().get(page.widget_name().as_str()).and_then(|w| w.upgrade())));
    if let Some(world) = world {
        world.create_dialog();
    } else {
        st.status.set_text("Ouvrez une scène pour créer un nœud.");
    }
}
fn clear(b: &gtk::Box) {
    while let Some(w) = b.first_child() {
        b.remove(&w)
    }
}
fn combo(names: impl IntoIterator<Item = String>, current: &str) -> gtk::ComboBoxText {
    let b = gtk::ComboBoxText::new();
    for n in names {
        b.append(Some(&n), if n.is_empty() { "—" } else { &n });
    }
    b.set_active_id(Some(current));
    b
}
pub(crate) fn ancestors<'a>(nodes: &'a Value, n: &'a str) -> Vec<&'a str> {
    let mut list = vec![];
    let mut next = text(&nodes[n], "parent");
    while !next.is_empty() {
        list.push(next);
        next = text(&nodes[next], "parent");
    }
    list
}

#[cfg(test)]
mod tests;

mod canvas;
mod hierarchy_view;
mod node_properties;
mod page;
mod selection;
mod tree;
pub(crate) use self::page::page;
