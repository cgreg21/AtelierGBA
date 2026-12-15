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
    "Projet",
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
                    && ids
                        .iter()
                        .all(|&i| i < NUM && !std::mem::replace(&mut seen[i], true))
            }
            Self::Panel(i) => *i < NUM && !std::mem::replace(&mut seen[*i], true),
            Self::Split { ratio, a, b, .. } => {
                (0.03..=0.97).contains(ratio) && a.valid(seen) && b.valid(seen)
            }
        }
    }
    fn remove(self, id: usize) -> Option<Self> {
        match self {
            Self::Tabs {
                mut ids,
                mut active,
            } => {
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
            .unwrap_or_default()
    }
    // Layouts saved before the Animation panel hold six entries: add it as a tab beside the inspector.
    fn parse(bytes: &[u8]) -> Option<Self> {
        let mut v: serde_json::Value = serde_json::from_slice(bytes).ok()?;
        if v["size"].as_array().is_some_and(|a| a.len() == ANIM) {
            for (key, extra) in [
                ("hidden", serde_json::json!(false)),
                ("floating", serde_json::json!(false)),
                ("size", serde_json::json!([570, 320])),
            ] {
                v[key].as_array_mut()?.push(extra);
            }
            let mut layout: Self = serde_json::from_value(v).ok()?;
            layout.tree.insert(ANIM, Some(INSPECT), Side::Tab);
            layout.tree.select(INSPECT);
            return Some(layout);
        }
        serde_json::from_value(v).ok()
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
impl Panel {
    fn new(i: usize, child: &gtk::Widget) -> Self {
        let frame = gtk::Overlay::builder().hexpand(true).vexpand(true).build();
        let column = col(0);
        column.add_css_class("dock");
        frame.set_child(Some(&column));
        let bar = row(1);
        bar.add_css_class("dock-head");
        column.append(&bar);
        let handle = row(6);
        handle.set_hexpand(true);
        handle.set_cursor_from_name(Some("grab"));
        handle.set_tooltip_text(Some(
            "Glisser vers le bord d’un panneau pour l’ancrer ou au centre pour ajouter un onglet",
        ));
        let grip = gtk::Image::from_icon_name("list-drag-handle-symbolic");
        grip.add_css_class("muted");
        handle.append(&grip);
        let title = label(TITLES[i], "strong");
        title.set_ellipsize(gtk::pango::EllipsizeMode::End);
        handle.append(&title);
        bar.append(&handle);
        let detach = icon("window-new-symbolic", "Détacher dans une fenêtre");
        bar.append(&detach);
        let menu = gtk::MenuButton::builder()
            .icon_name("view-more-symbolic")
            .tooltip_text("Ancrer ou masquer")
            .build();
        bar.append(&menu);
        let scroller = gtk::ScrolledWindow::builder()
            .child(child)
            .vexpand(true)
            .hexpand(true)
            .build();
        column.append(&scroller);
        let hint = label("", "drop-zone");
        hint.set_xalign(0.5);
        hint.set_can_target(false);
        hint.set_visible(false);
        frame.add_overlay(&hint);
        let side = icon(ICONS[i], TITLES[i]);
        Self {
            local: gtk::GestureDrag::new(),
            external: gtk::DragSource::builder()
                .actions(gdk::DragAction::MOVE)
                .build(),
            frame,
            bar,
            handle,
            hint,
            side,
            menu,
            detach,
        }
    }
    fn preview(&self, side: Side) {
        use gtk::Align::*;
        self.hint.set_halign(match side {
            Side::Left => Start,
            Side::Right => End,
            _ => Fill,
        });
        self.hint.set_valign(match side {
            Side::Top => Start,
            Side::Bottom => End,
            _ => Fill,
        });
        self.hint.set_size_request(
            if matches!(side, Side::Left | Side::Right) {
                self.frame.width() / 2
            } else {
                -1
            },
            if matches!(side, Side::Top | Side::Bottom) {
                self.frame.height() / 2
            } else {
                -1
            },
        );
        self.hint.set_text(side.caption());
        self.hint.set_visible(true)
    }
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
impl Dock {
    pub fn install(
        window: &gtk::ApplicationWindow,
        rail: &gtk::Box,
        body: &gtk::Box,
        widgets: [gtk::Widget; NUM],
        status: &gtk::Label,
    ) -> Rc<Self> {
        let root = col(0);
        root.set_hexpand(true);
        root.set_vexpand(true);
        body.append(&root);
        let dock = Rc::new(Self {
            layout: RefCell::new(Layout::read()),
            root,
            panels: std::array::from_fn(|i| Panel::new(i, &widgets[i])),
            floats: RefCell::new(std::array::from_fn(|_| None)),
            window: window.downgrade(),
            scene: Cell::new(false),
            compact: Cell::new(false),
            active: Cell::new(EDIT),
            focus: Cell::new(false),
            drag: Cell::new(None),
            books: RefCell::new(vec![]),
            dividers: RefCell::new(vec![]),
            status: status.clone(),
        });
        for i in 0..NUM {
            dock.wire(i, rail)
        }
        let space = col(0);
        space.set_vexpand(true);
        rail.append(&space);
        let focus = icon("view-fullscreen-symbolic", "Concentrer sur l’éditeur · F11");
        let d = dock.clone();
        focus.connect_clicked(move |_| d.focus_mode());
        rail.append(&focus);
        let reset = icon("view-restore-symbolic", "Rétablir la disposition initiale");
        let d = dock.clone();
        reset.connect_clicked(move |_| d.reset());
        rail.append(&reset);
        dock.render();
        let d = dock.clone();
        dock.root.add_tick_callback(move |_, _| {
            if let Some(win) = d.window.upgrade() {
                let small = win.width() < 990 || win.height() < 620;
                if win.width() > 0 && d.compact.replace(small) != small {
                    d.capture();
                    d.active.set(EDIT);
                    d.render();
                }
            }
            glib::ControlFlow::Continue
        });
        dock
    }
    fn wire(self: &Rc<Self>, i: usize, rail: &gtk::Box) {
        let pane = &self.panels[i];
        rail.append(&pane.side);
        let d = self.clone();
        pane.side.connect_clicked(move |_| d.toggle(i));
        let d = self.clone();
        pane.detach.connect_clicked(move |_| d.float(i));
        let pop = gtk::Popover::new();
        let actions = col(2);
        pop.set_child(Some(&actions));
        pane.menu.set_popover(Some(&pop));
        for (caption, side) in [
            ("Ancrer à gauche", Side::Left),
            ("Ancrer à droite", Side::Right),
            ("Ancrer en haut", Side::Top),
            ("Ancrer en bas", Side::Bottom),
        ] {
            let b = gtk::Button::with_label(caption);
            let d = self.clone();
            let popup = pop.downgrade();
            b.connect_clicked(move |_| {
                if let Some(p) = popup.upgrade() {
                    p.popdown()
                }
                d.relocate(i, None, side)
            });
            actions.append(&b);
        }
        let tabs = gtk::MenuButton::builder()
            .label("Ajouter comme onglet…")
            .build();
        let list = col(2);
        let choices = gtk::Popover::new();
        choices.set_child(Some(&list));
        tabs.set_popover(Some(&choices));
        for j in 0..NUM {
            if j == i {
                continue;
            }
            let b = gtk::Button::with_label(TITLES[j]);
            let d = self.clone();
            let popup = pop.downgrade();
            let sub = choices.downgrade();
            b.connect_clicked(move |_| {
                if let Some(p) = sub.upgrade() {
                    p.popdown()
                }
                if let Some(p) = popup.upgrade() {
                    p.popdown()
                }
                d.relocate(i, Some(j), Side::Tab);
            });
            let d = self.clone();
            let button = b.clone();
            choices.connect_show(move |_| {
                let l = d.layout.borrow();
                button.set_sensitive(
                    !l.floating[j] && !l.hidden[j] && d.panels[j].side.is_sensitive(),
                );
            });
            list.append(&b);
        }
        actions.append(&tabs);
        let hide = gtk::Button::with_label("Masquer");
        let d = self.clone();
        let popup = pop.downgrade();
        hide.connect_clicked(move |_| {
            if let Some(p) = popup.upgrade() {
                p.popdown()
            }
            d.hide(i)
        });
        actions.append(&hide);
        let local = &pane.local;
        let origin = Rc::new(Cell::new((0., 0.)));
        let anchor = origin.clone();
        local.connect_drag_begin(move |g, x, y| {
            anchor.set((x, y));
            g.set_state(gtk::EventSequenceState::Claimed);
        });
        let anchor = origin.clone();
        let d = self.clone();
        let destination = Rc::new(Cell::new(None));
        let preview = destination.clone();
        local.connect_drag_update(move |_, x, y| {
            if x.abs() + y.abs() < 6. && d.drag.get().is_none() {
                return;
            }
            d.drag.set(Some(i));
            d.panels[i].bar.add_css_class("dragging");
            let dest = d.local_hit(i, anchor.get(), x, y);
            preview.set(dest);
            for (j, p) in d.panels.iter().enumerate() {
                if let Some((_, side)) = dest.filter(|(target, _)| *target == j) {
                    p.preview(side)
                } else {
                    p.hint.set_visible(false)
                }
            }
        });
        let d = self.clone();
        local.connect_drag_end(move |_, _, _| {
            let active = d.drag.take() == Some(i);
            d.panels[i].bar.remove_css_class("dragging");
            for p in &d.panels {
                p.hint.set_visible(false)
            }
            if active {
                if let Some((target, side)) = destination.take() {
                    let dock = d.clone();
                    glib::timeout_add_local_once(std::time::Duration::from_millis(1), move || {
                        dock.relocate(i, Some(target), side)
                    });
                }
            }
        });
        pane.handle.add_controller(local.clone());
        let drag = pane.external.clone();
        drag.set_content(Some(&gdk::ContentProvider::for_value(
            &(i as u32).to_value(),
        )));
        let d = self.clone();
        drag.connect_drag_begin(move |_, _| {
            d.drag.set(Some(i));
            d.panels[i].bar.add_css_class("dragging");
        });
        let d = self.clone();
        drag.connect_drag_end(move |_, _, _| {
            d.drag.set(None);
            d.panels[i].bar.remove_css_class("dragging");
            for p in &d.panels {
                p.hint.set_visible(false)
            }
        });
        pane.handle.add_controller(drag);
        let target = gtk::DropTarget::new(u32::static_type(), gdk::DragAction::MOVE);
        let d = self.clone();
        target.connect_motion(move |_, x, y| {
            if d.drag.get().is_none_or(|src| src == i) || d.layout.borrow().floating[i] {
                return gdk::DragAction::empty();
            }
            d.panels[i].preview(d.hit(i, x, y));
            gdk::DragAction::MOVE
        });
        let h = pane.hint.clone();
        target.connect_leave(move |_| h.set_visible(false));
        let d = self.clone();
        target.connect_drop(move |_, value, x, y| {
            let Ok(src) = value.get::<u32>() else {
                return false;
            };
            let src = src as usize;
            if src == i || d.drag.get() != Some(src) || d.layout.borrow().floating[i] {
                return false;
            }
            let side = d.hit(i, x, y);
            let dock = d.clone();
            glib::timeout_add_local_once(std::time::Duration::from_millis(1), move || {
                dock.relocate(src, Some(i), side)
            });
            true
        });
        pane.frame.add_controller(target);
    }
    fn local_hit(&self, id: usize, origin: (f64, f64), x: f64, y: f64) -> Option<(usize, Side)> {
        let (sx, sy) = origin;
        let cursor = gtk::graphene::Point::new((sx + x) as f32, (sy + y) as f32);
        for (i, p) in self.panels.iter().enumerate() {
            if i == id || !p.frame.is_mapped() || self.layout.borrow().floating[i] {
                continue;
            }
            if let Some(point) = self.panels[id].handle.compute_point(&p.frame, &cursor) {
                let (x, y) = (point.x() as f64, point.y() as f64);
                if x >= 0. && y >= 0. && x < p.frame.width() as f64 && y < p.frame.height() as f64 {
                    return Some((i, self.hit(i, x, y)));
                }
            }
        }
        None
    }
    fn hit(&self, i: usize, x: f64, y: f64) -> Side {
        let p = &self.panels[i].frame;
        Side::at(
            x / f64::from(p.width().max(1)),
            y / f64::from(p.height().max(1)),
        )
    }
    fn capture(&self) {
        let mut layout = self.layout.borrow_mut();
        for (path, p) in self.dividers.borrow().iter() {
            let size = if p.orientation() == Horizontal {
                p.width()
            } else {
                p.height()
            };
            if size > 0 && p.is_mapped() {
                layout
                    .tree
                    .set_ratio(path, p.position() as f64 / size as f64)
            }
        }
        for (i, w) in self.floats.borrow().iter().enumerate() {
            if let Some(w) = w {
                if w.width() >= 140 && w.height() >= 100 && !w.is_maximized() {
                    layout.size[i] = (w.width(), w.height());
                }
            }
        }
    }
    pub fn save(&self) {
        self.capture();
        if testing() {
            return;
        }
        let tmp = format!("{FILE}.tmp");
        if let Err(e) = fs::write(
            &tmp,
            serde_json::to_string_pretty(&*self.layout.borrow()).unwrap(),
        )
        .and_then(|_| fs::rename(&tmp, FILE))
        {
            self.status
                .set_text(&format!("Disposition non enregistrée · {e}"))
        }
    }
    pub fn shutdown(&self) {
        self.save();
        for w in self.floats.borrow_mut().iter_mut().filter_map(Option::take) {
            w.destroy()
        }
    }
    fn relocate(self: &Rc<Self>, i: usize, dest: Option<usize>, side: Side) {
        if std::env::var_os("ATELIER_DOCK_TEST").is_some() {
            eprintln!("dock {i} {dest:?} {side:?}")
        }
        self.capture();
        self.layout.borrow_mut().relocate(i, dest, side);
        self.active.set(i);
        self.focus.set(false);
        self.render();
        self.save()
    }
    fn float(self: &Rc<Self>, i: usize) {
        self.capture();
        let mut l = self.layout.borrow_mut();
        l.floating[i] = !l.floating[i];
        if !l.floating[i] {
            l.tree.select(i);
        }
        l.hidden[i] = false;
        drop(l);
        self.active.set(i);
        self.render();
        self.save()
    }
    fn hide(self: &Rc<Self>, i: usize) {
        self.capture();
        self.layout.borrow_mut().hidden[i] = true;
        self.render();
        self.save()
    }
    pub fn show(self: &Rc<Self>, i: usize) {
        let change = !self.panels[i].frame.is_mapped()
            || self.layout.borrow().hidden[i]
            || (self.single() && self.active.get() != i);
        if change {
            self.capture();
            self.layout.borrow_mut().hidden[i] = false;
            self.layout.borrow_mut().tree.select(i);
            self.active.set(i);
            self.render()
        }
        if let Some(w) = &self.floats.borrow()[i] {
            w.present()
        }
    }
    fn toggle(self: &Rc<Self>, i: usize) {
        if self.panels[i].frame.is_mapped() && !self.single() {
            self.hide(i)
        } else {
            self.show(i)
        }
    }
    pub fn scene(self: &Rc<Self>, active: bool) {
        if self.scene.replace(active) != active {
            self.capture();
            self.render()
        }
    }
    fn single(&self) -> bool {
        self.focus.get() || self.compact.get()
    }
    pub fn focus_mode(self: &Rc<Self>) {
        self.capture();
        self.focus.set(!self.focus.get());
        self.active.set(EDIT);
        self.layout.borrow_mut().hidden[EDIT] = false;
        self.render()
    }
    fn reset(self: &Rc<Self>) {
        self.dividers.borrow_mut().clear();
        self.layout.replace(Layout::default());
        self.focus.set(false);
        self.active.set(EDIT);
        self.render();
        self.save();
        self.status.set_text("Disposition initiale rétablie")
    }
    fn render(self: &Rc<Self>) {
        let layout = self.layout.borrow().clone();
        let books = self.books.take();
        for book in books {
            while book.n_pages() > 0 {
                book.remove_page(Some(0));
            }
        }
        self.dividers.borrow_mut().clear();
        let mut visible = [false; NUM];
        for i in 0..NUM {
            let p = &self.panels[i];
            let allowed = self.scene.get() || !matches!(i, NODES | INSPECT | ANIM);
            p.side.set_sensitive(allowed);
            let show = allowed && !layout.hidden[i];
            visible[i] = show && !layout.floating[i];
            let detached = show && layout.floating[i];
            p.local.set_propagation_phase(if detached {
                gtk::PropagationPhase::None
            } else {
                gtk::PropagationPhase::Capture
            });
            p.external.set_propagation_phase(if detached {
                gtk::PropagationPhase::Bubble
            } else {
                gtk::PropagationPhase::None
            });
            p.detach.set_icon_name(if detached {
                "window-restore-symbolic"
            } else {
                "window-new-symbolic"
            });
            p.detach.set_tooltip_text(Some(if detached {
                "Réintégrer le panneau"
            } else {
                "Détacher dans une fenêtre"
            }));
            if self.floats.borrow()[i].is_some() {
                if detached {
                    continue;
                }
                let f = self.floats.borrow_mut()[i].take().unwrap();
                f.set_child(None::<&gtk::Widget>);
                f.destroy();
            }
            if let Some(parent) = p.frame.parent() {
                if let Some(split) = parent.downcast_ref::<gtk::Paned>() {
                    if split.start_child().as_ref() == Some(p.frame.upcast_ref()) {
                        split.set_start_child(None::<&gtk::Widget>);
                    } else {
                        split.set_end_child(None::<&gtk::Widget>);
                    }
                } else if let Some(container) = parent.downcast_ref::<gtk::Box>() {
                    container.remove(&p.frame);
                }
            }
            if detached {
                let Some(main) = self.window.upgrade() else {
                    return;
                };
                let (w, h) = layout.size[i];
                let window = gtk::Window::builder()
                    .title(format!("{} — Atelier GBA", TITLES[i]))
                    .transient_for(&main)
                    .destroy_with_parent(true)
                    .default_width(w)
                    .default_height(h)
                    .child(&p.frame)
                    .build();
                window.add_css_class("atelier-glass");
                let title = gtk::HeaderBar::new();
                title.set_show_title_buttons(true);
                title.set_title_widget(Some(&label(TITLES[i], "strong")));
                let dock = icon(
                    "window-restore-symbolic",
                    "Réintégrer dans la fenêtre principale",
                );
                let win = window.downgrade();
                dock.connect_clicked(move |_| {
                    if let Some(w) = win.upgrade() {
                        w.close()
                    }
                });
                title.pack_end(&dock);
                window.set_titlebar(Some(&title));
                let d = Rc::downgrade(self);
                window.connect_close_request(move |_| {
                    if let Some(d) = d.upgrade() {
                        d.float(i)
                    }
                    glib::Propagation::Stop
                });
                self.floats.borrow_mut()[i] = Some(window.clone());
                window.present();
            }
        }
        while let Some(w) = self.root.first_child() {
            self.root.remove(&w)
        }
        if self.single() {
            if !visible[self.active.get()] {
                if let Some(i) = [EDIT, PROJECT, NODES, INSPECT, ANIM, GAME, LOG]
                    .into_iter()
                    .find(|&i| visible[i])
                {
                    self.active.set(i)
                }
            }
            for (i, on) in visible.iter_mut().enumerate() {
                *on &= i == self.active.get();
            }
        }
        for (i, p) in self.panels.iter().enumerate() {
            if visible[i] || self.floats.borrow()[i].is_some() {
                p.side.add_css_class("lit")
            } else {
                p.side.remove_css_class("lit")
            }
        }
        if let Some(w) = self.build(&layout.tree, &visible, vec![]) {
            self.root.append(&w)
        } else {
            let b = gtk::Button::with_label("Rétablir la disposition initiale");
            b.set_valign(gtk::Align::Center);
            b.set_halign(gtk::Align::Center);
            b.set_vexpand(true);
            let d = self.clone();
            b.connect_clicked(move |_| d.reset());
            self.root.append(&b);
        }
    }
    fn build(self: &Rc<Self>, t: &Tree, on: &[bool; NUM], path: Vec<bool>) -> Option<gtk::Widget> {
        match t {
            Tree::Tabs { ids, active } => {
                let shown: Vec<_> = ids.iter().copied().filter(|&i| on[i]).collect();
                if shown.len() < 2 {
                    return shown
                        .first()
                        .map(|&i| self.panels[i].frame.clone().upcast());
                }
                let book = gtk::Notebook::builder()
                    .scrollable(true)
                    .hexpand(true)
                    .vexpand(true)
                    .build();
                book.add_css_class("dock-tabs");
                for &i in &shown {
                    let tab = row(4);
                    tab.append(&gtk::Label::new(Some(TITLES[i])));
                    let close = icon("window-close-symbolic", "Masquer cet onglet");
                    let d = Rc::downgrade(self);
                    close.connect_clicked(move |_| {
                        if let Some(d) = d.upgrade() {
                            d.hide(i)
                        }
                    });
                    tab.append(&close);
                    let frame = &self.panels[i].frame;
                    book.append_page(frame, Some(&tab));
                    book.set_tab_reorderable(frame, true);
                }
                let selected = shown.iter().position(|i| i == active).unwrap_or(0) as u32;
                let d = Rc::downgrade(self);
                book.connect_switch_page(move |book, page, _| {
                    let Some(d) = d.upgrade() else { return };
                    if !d.books.borrow().contains(book) {
                        return;
                    }
                    if let Some(i) = d
                        .panels
                        .iter()
                        .position(|p| p.frame.upcast_ref::<gtk::Widget>() == page)
                    {
                        d.layout.borrow_mut().tree.select(i);
                        if testing() {
                            eprintln!("tab {i}");
                        }
                    }
                });
                let d = Rc::downgrade(self);
                book.connect_page_reordered(move |book, _, _| {
                    let Some(d) = d.upgrade() else { return };
                    let order: Vec<_> = (0..book.n_pages())
                        .filter_map(|n| {
                            let page = book.nth_page(Some(n))?;
                            d.panels
                                .iter()
                                .position(|p| p.frame.upcast_ref::<gtk::Widget>() == &page)
                        })
                        .collect();
                    if order.len() != shown.len() {
                        return;
                    }
                    let mut layout = d.layout.borrow_mut();
                    if let Some((ids, _)) = layout.tree.group(order[0]) {
                        for (slot, id) in ids.iter_mut().filter(|id| shown.contains(id)).zip(order)
                        {
                            *slot = id;
                        }
                    }
                });
                self.books.borrow_mut().push(book.clone());
                let initial = Cell::new(true);
                book.connect_map(move |book| {
                    if initial.replace(false) {
                        book.set_current_page(Some(selected))
                    }
                });
                Some(book.upcast())
            }
            Tree::Panel(i) => on[*i].then(|| self.panels[*i].frame.clone().upcast()),
            Tree::Split {
                horizontal,
                ratio,
                a,
                b,
            } => {
                let mut left = path.clone();
                left.push(false);
                let mut right = path.clone();
                right.push(true);
                let a = self.build(a, on, left);
                let b = self.build(b, on, right);
                match (a, b) {
                    (Some(a), Some(b)) => {
                        let p = gtk::Paned::builder()
                            .orientation(if *horizontal { Horizontal } else { Vertical })
                            .start_child(&a)
                            .end_child(&b)
                            .resize_start_child(true)
                            .resize_end_child(true)
                            .shrink_start_child(false)
                            .shrink_end_child(false)
                            .wide_handle(true)
                            .build();
                        let r = *ratio;
                        p.add_tick_callback(move |p, _| {
                            let size = if p.orientation() == Horizontal {
                                p.width()
                            } else {
                                p.height()
                            };
                            if size == 0 {
                                return glib::ControlFlow::Continue;
                            }
                            p.set_position((size as f64 * r).round() as i32);
                            glib::ControlFlow::Break
                        });
                        self.dividers.borrow_mut().push((path, p.clone()));
                        Some(p.upcast())
                    }
                    (a, b) => a.or(b),
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn relocate_all() {
        let mut state = Layout::default();
        for id in 0..NUM {
            for dest in (0..NUM).map(Some).chain([None]) {
                for side in [
                    Side::Left,
                    Side::Right,
                    Side::Top,
                    Side::Bottom,
                    Side::Tab,
                    Side::Swap,
                ] {
                    if side == Side::Swap && dest.is_none() {
                        continue;
                    }
                    state.relocate(id, dest, side);
                    let mut seen = [false; NUM];
                    assert!(state.tree.valid(&mut seen) && seen.iter().all(|v| *v));
                }
            }
        }
        let bytes = serde_json::to_vec(&state).unwrap();
        let restored: Layout = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(serde_json::to_vec(&restored).unwrap(), bytes);
    }
    #[test]
    fn grouped_tabs_roundtrip_and_split() {
        let mut layout = Layout::default();
        layout.relocate(PROJECT, Some(GAME), Side::Tab);
        layout.relocate(LOG, Some(PROJECT), Side::Tab);
        layout.tree.select(GAME);
        let mut restored: Layout =
            serde_json::from_slice(&serde_json::to_vec(&layout).unwrap()).unwrap();
        let (ids, active) = restored.tree.group(GAME).unwrap();
        assert_eq!(*ids, [GAME, PROJECT, LOG]);
        assert_eq!(*active, GAME);
        restored.relocate(GAME, Some(PROJECT), Side::Right);
        assert!(restored.tree.group(GAME).is_none());
        let (ids, active) = restored.tree.group(LOG).unwrap();
        assert_eq!(*ids, [PROJECT, LOG]);
        assert_eq!(*active, PROJECT);
        restored.relocate(LOG, None, Side::Bottom);
        assert!(restored.tree.group(PROJECT).is_none());
    }
    #[test]
    fn legacy_layout_gains_animation_tab() {
        let mut old: serde_json::Value = serde_json::to_value(Layout::default()).unwrap();
        old["tree"] = serde_json::to_value(Tree::split(
            true,
            0.5,
            Tree::split(false, 0.5, Tree::Panel(PROJECT), Tree::Panel(NODES)),
            Tree::split(
                false,
                0.5,
                Tree::split(true, 0.5, Tree::Panel(EDIT), Tree::Panel(INSPECT)),
                Tree::split(true, 0.5, Tree::Panel(GAME), Tree::Panel(LOG)),
            ),
        ))
        .unwrap();
        for key in ["hidden", "floating", "size"] {
            old[key].as_array_mut().unwrap().pop();
        }
        let layout = Layout::parse(&serde_json::to_vec(&old).unwrap()).unwrap();
        let mut seen = [false; NUM];
        assert!(layout.tree.valid(&mut seen) && seen.iter().all(|v| *v));
        let mut tree = layout.tree.clone();
        let (ids, active) = tree.group(ANIM).unwrap();
        assert_eq!((ids.clone(), *active), (vec![INSPECT, ANIM], INSPECT));
    }
    #[test]
    fn zones() {
        assert_eq!(Side::at(0.5, 0.5), Side::Tab);
        assert_eq!(Side::at(0.1, 0.4), Side::Left);
        assert_eq!(Side::at(0.95, 0.4), Side::Right);
        assert_eq!(Side::at(0.7, 0.92), Side::Bottom);
        assert_eq!(Side::at(0.3, 0.02), Side::Top);
    }
}
