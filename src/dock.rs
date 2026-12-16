use super::*;
use serde::{Deserialize, Serialize};

pub const PROJECT: usize = 0;
pub const NODES: usize = 1;
pub const EDIT: usize = 2;
pub const INSPECT: usize = 3;
pub const GAME: usize = 4;
pub const LOG: usize = 5;
pub const ANIM: usize = 6;
const NUM: usize = 7;
pub const TITLES: [&str; NUM] = [
    "Système de fichiers",
    "Nœuds",
    "Éditeur",
    "Inspecteur",
    "mGBA",
    "Compilation",
    "Animation",
];
const ICONS: [&str; NUM] = [
    "folder-symbolic",
    "view-list-symbolic",
    "document-edit-symbolic",
    "preferences-system-symbolic",
    "input-gaming-symbolic",
    "utilities-terminal-symbolic",
    "media-playlist-repeat-symbolic",
];
const FILE: &str = ".atelier-disposition.json";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Side {
    Left,
    Right,
    Top,
    Bottom,
    Tab,
    Swap,
}
impl Side {
    fn at(x: f64, y: f64) -> Self {
        if (0.25..0.75).contains(&x) && (0.25..0.75).contains(&y) {
            return if (0.32..0.68).contains(&x) {
                Self::Tab
            } else {
                Self::Swap
            };
        }
        if x.min(1. - x) < y.min(1. - y) {
            if x < 0.5 {
                Self::Left
            } else {
                Self::Right
            }
        } else if y < 0.5 {
            Self::Top
        } else {
            Self::Bottom
        }
    }
    fn caption(self) -> &'static str {
        match self {
            Self::Left => "← Gauche",
            Self::Right => "Droite →",
            Self::Top => "↑ Haut",
            Self::Bottom => "↓ Bas",
            Self::Tab => "＋ Ajouter un onglet",
            Self::Swap => "⇄ Échanger",
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
enum Tree {
    Panel(usize),
    Tabs {
        ids: Vec<usize>,
        active: usize,
    },
    Split {
        horizontal: bool,
        ratio: f64,
        a: Box<Tree>,
        b: Box<Tree>,
    },
}
impl Tree {
    fn split(horizontal: bool, ratio: f64, a: Self, b: Self) -> Self {
        Self::Split {
            horizontal,
            ratio,
            a: Box::new(a),
            b: Box::new(b),
        }
    }
    fn group(&mut self, id: usize) -> Option<(&mut Vec<usize>, &mut usize)> {
        match self {
            Self::Tabs { ids, active } if ids.contains(&id) => Some((ids, active)),
            Self::Split { a, b, .. } => a.group(id).or_else(|| b.group(id)),
            _ => None,
        }
    }
    fn select(&mut self, id: usize) {
        if let Some((_, active)) = self.group(id) {
            *active = id;
        }
    }
    fn valid(&self, seen: &mut [bool; NUM]) -> bool {
        match self {
            Self::Tabs { ids, active } => {
                ids.len() >= 2
                    && ids.contains(active)
                    && ids.iter().all(|&i| i < NUM && !std::mem::replace(&mut seen[i], true))
            }
            Self::Panel(i) => *i < NUM && !std::mem::replace(&mut seen[*i], true),
            Self::Split { ratio, a, b, .. } => (0.03..=0.97).contains(ratio) && a.valid(seen) && b.valid(seen),
        }
    }
    fn remove(self, id: usize) -> Option<Self> {
        match self {
            Self::Tabs { mut ids, mut active } => {
                ids.retain(|&i| i != id);
                if active == id {
                    active = ids[0];
                }
                Some(if ids.len() == 1 {
                    Self::Panel(ids[0])
                } else {
                    Self::Tabs { ids, active }
                })
            }
            Self::Panel(i) => (i != id).then_some(Self::Panel(i)),
            Self::Split {
                horizontal,
                ratio,
                a,
                b,
            } => match (a.remove(id), b.remove(id)) {
                (Some(a), Some(b)) => Some(Self::split(horizontal, ratio, a, b)),
                (a, b) => a.or(b),
            },
        }
    }
    fn swap(&mut self, src: usize, dest: usize) {
        match self {
            Self::Tabs { ids, active } => {
                for v in ids.iter_mut().chain(std::iter::once(active)) {
                    if *v == src {
                        *v = dest
                    } else if *v == dest {
                        *v = src
                    }
                }
            }
            Self::Panel(i) => {
                if *i == src {
                    *i = dest
                } else if *i == dest {
                    *i = src
                }
            }
            Self::Split { a, b, .. } => {
                a.swap(src, dest);
                b.swap(src, dest)
            }
        }
    }
    fn insert(&mut self, id: usize, dest: Option<usize>, side: Side) {
        if dest.is_none()
            || matches!(self,Self::Panel(i) if Some(*i)==dest)
            || matches!(self,Self::Tabs{ids,..} if dest.is_some_and(|d|ids.contains(&d)))
        {
            if side == Side::Tab {
                match self {
                    Self::Panel(old) => {
                        *self = Self::Tabs {
                            ids: vec![*old, id],
                            active: id,
                        }
                    }
                    Self::Tabs { ids, active } => {
                        ids.push(id);
                        *active = id;
                    }
                    _ => unreachable!(),
                }
                return;
            }
            let horizontal = matches!(side, Side::Left | Side::Right);
            let first = matches!(side, Side::Left | Side::Top);
            let fraction = if dest.is_some() {
                0.5
            } else if horizontal {
                0.24
            } else {
                0.30
            };
            let old = std::mem::replace(self, Self::Panel(id));
            *self = if first {
                Self::split(horizontal, fraction, Self::Panel(id), old)
            } else {
                Self::split(horizontal, 1. - fraction, old, Self::Panel(id))
            };
        } else if let Self::Split { a, b, .. } = self {
            a.insert(id, dest, side);
            b.insert(id, dest, side)
        }
    }
    fn set_ratio(&mut self, path: &[bool], value: f64) {
        if let Self::Split { ratio, a, b, .. } = self {
            if let Some((right, rest)) = path.split_first() {
                if *right { b } else { a }.set_ratio(rest, value)
            } else {
                *ratio = value.clamp(0.03, 0.97)
            }
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Layout {
    tree: Tree,
    hidden: [bool; NUM],
    floating: [bool; NUM],
    size: [(i32, i32); NUM],
}
impl Default for Layout {
    fn default() -> Self {
        use Tree::Panel as P;
        let left = Tree::split(false, 0.51, P(PROJECT), P(NODES));
        let tools = Tree::Tabs {
            ids: vec![INSPECT, ANIM],
            active: INSPECT,
        };
        let center = Tree::split(false, 0.69, P(EDIT), tools);
        let work = Tree::split(true, 0.67, center, P(GAME));
        let main = Tree::split(true, 0.20, left, work);
        Self {
            tree: Tree::split(false, 0.81, main, P(LOG)),
            hidden: [false; NUM],
            floating: [false; NUM],
            size: [
                (320, 530),
                (320, 440),
                (830, 610),
                (570, 320),
                (570, 530),
                (740, 360),
                (570, 320),
            ],
        }
    }
}
impl Layout {
    fn editing() -> Self {
        use Tree::Panel as P;
        let left = Tree::split(false, 0.55, P(NODES), P(PROJECT));
        let bottom = Tree::Tabs {
            ids: vec![LOG, ANIM, GAME],
            active: LOG,
        };
        let center = Tree::split(false, 0.74, P(EDIT), bottom);
        let work = Tree::split(true, 0.65, center, P(INSPECT));
        Self {
            tree: Tree::split(true, 0.20, left, work),
            ..Self::default()
        }
    }

    fn read() -> Self {
        if testing() {
            return Self::default();
        }
        fs::read(FILE)
            .ok()
            .and_then(|b| Self::parse(&b))
            .filter(|layout| {
                let mut seen = [false; NUM];
                layout.tree.valid(&mut seen)
                    && seen.iter().all(|v| *v)
                    && layout
                        .size
                        .iter()
                        .all(|&(w, h)| (140..=16384).contains(&w) && (100..=16384).contains(&h))
            })
            // Sans disposition enregistrée : celle de Godot.
            .unwrap_or_else(Self::editing)
    }
    fn parse(bytes: &[u8]) -> Option<Self> {
        serde_json::from_slice(bytes).ok()
    }
    fn relocate(&mut self, id: usize, dest: Option<usize>, side: Side) {
        if dest == Some(id) || (side == Side::Tab && dest.is_none()) {
            return;
        }
        self.hidden[id] = false;
        self.floating[id] = false;
        if let (Some(other), Side::Swap) = (dest, side) {
            self.tree.swap(id, other)
        } else if let Some(mut t) = self.tree.clone().remove(id) {
            t.insert(id, dest, side);
            self.tree = t;
        }
    }
}
fn testing() -> bool {
    std::env::var_os("ATELIER_TEST").is_some() || std::env::var_os("ATELIER_DOCK_TEST").is_some()
}
struct Panel {
    local: gtk::GestureDrag,
    external: gtk::DragSource,
    frame: gtk::Overlay,
    bar: gtk::Box,
    handle: gtk::Box,
    hint: gtk::Label,
    side: gtk::Button,
    menu: gtk::MenuButton,
    detach: gtk::Button,
}
pub struct Dock {
    layout: RefCell<Layout>,
    root: gtk::Box,
    panels: [Panel; NUM],
    floats: RefCell<[Option<gtk::Window>; NUM]>,
    window: glib::WeakRef<gtk::ApplicationWindow>,
    scene: Cell<bool>,
    compact: Cell<bool>,
    active: Cell<usize>,
    focus: Cell<bool>,
    drag: Cell<Option<usize>>,
    books: RefCell<Vec<gtk::Notebook>>,
    dividers: RefCell<Vec<(Vec<bool>, gtk::Paned)>>,
    status: gtk::Label,
}
#[cfg(test)]
mod tests;

mod events;
mod layout;
mod panels;
