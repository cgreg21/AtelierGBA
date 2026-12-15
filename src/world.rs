mod clips;
mod links;
mod properties;
mod refactor;
mod tiles;
mod viewport;
use super::*;
use crate::hierarchy::{self, Place};
use scene::{order, text};
use std::collections::{HashMap, HashSet};
struct Hit {
    name: String,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}
fn pick(hits: &[Hit], x: f64, y: f64) -> Option<&str> {
    hits.iter()
        .rev()
        .find(|h| (x - h.x).abs() <= h.w && (y - h.y).abs() <= h.h)
        .map(|h| h.name.as_str())
}
fn snap(v: f64, step: i64) -> i64 {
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
    view: Cell<viewport::View>,
    fit: gtk::Button,
    marquee: Cell<Option<((f64, f64), (f64, f64))>>,
    others: RefCell<Vec<String>>,
    hits: RefCell<Vec<Hit>>,
    grid: Cell<i64>,
    filter: gtk::SearchEntry,
    folded: RefCell<HashSet<String>>,
    duplicate: gtk::Button,
    history: Rc<tools::History>,
    st: Rc<Studio>,
    name: String,
    selected: RefCell<String>,
    tree: gtk::Box,
    props: gtk::Box,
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
fn ancestors<'a>(nodes: &'a Value, n: &'a str) -> Vec<&'a str> {
    let mut list = vec![];
    let mut next = text(&nodes[n], "parent");
    while !next.is_empty() {
        list.push(next);
        next = text(&nodes[next], "parent");
    }
    list
}
impl World {
    fn node_actions(self: &Rc<Self>, line: &gtk::Box, n: &str, v: &Value) {
        let visible = v["visible"] == true;
        let locked = v["editor_locked"] == true;
        let eye = if visible {
            icon("view-reveal-symbolic", "Masquer dans la scène et le jeu")
        } else {
            icon("view-conceal-symbolic", "Afficher dans la scène et le jeu")
        };
        let lock = icon(
            "system-lock-screen-symbolic",
            if locked {
                "Déverrouiller la position"
            } else {
                "Verrouiller la position dans l’éditeur"
            },
        );
        if locked {
            lock.add_css_class("position-locked")
        } else {
            lock.add_css_class("position-free")
        }
        for (button, key, value) in [(eye, "visible", !visible), (lock, "editor_locked", !locked)] {
            button.add_css_class("branch");
            let w = self.clone();
            let id = n.to_owned();
            button.connect_clicked(move |_| {
                w.history.checkpoint();
                w.st.data.borrow_mut()["scene"][&w.name][&id][key] = Value::from(value);
                w.st.dirty();
                if std::env::var_os("ATELIER_SCENE_TEST").is_some() {
                    eprintln!("node {id} {key} {value}");
                }
                w.refresh();
            });
            line.append(&button);
        }
    }
    fn move_branch(self: &Rc<Self>, src: &str, target: &str, place: Place) {
        let data = self.st.data.borrow();
        let old = &data["scene"][&self.name];
        let result = hierarchy::move_branch(old, src, target, place);
        if result
            .as_ref()
            .is_ok_and(|new| new == old && order(new) == order(old))
        {
            drop(data);
            self.refresh();
            return;
        }
        drop(data);
        match result {
            Ok(nodes) => {
                let plan = refs::plan(&self.st.data.borrow(), &self.name, &nodes, None);
                match plan {
                    Ok(edits) if edits.is_empty() => {}
                    _ => {
                        self.revise(src, Some(nodes), false);
                        return;
                    }
                }
                self.history.checkpoint();
                for parent in ancestors(&nodes, src) {
                    self.folded.borrow_mut().remove(parent);
                }
                let parent = text(&nodes[src], "parent").to_owned();
                self.st.data.borrow_mut()["scene"][&self.name] = nodes;
                self.others.borrow_mut().clear();
                self.selected.replace(src.into());
                self.st.dirty();
                self.st
                    .status
                    .set_text(&format!("{src} · Parent {parent} · Position conservée"));
                if std::env::var_os("ATELIER_SCENE_TEST").is_some() {
                    eprintln!("arbre {src} {parent} {place:?}");
                }
            }
            Err(e) => self.st.status.set_text(&e),
        }
        self.refresh()
    }
    fn clear_drop(&self) {
        let mut next = self.tree.first_child();
        while let Some(row) = next {
            for class in ["drop-before", "drop-child", "drop-after"] {
                row.remove_css_class(class);
            }
            next = row.next_sibling();
        }
    }
    fn branch_drag(self: &Rc<Self>, button: &gtk::Button, src: &str) {
        let gesture = gtk::GestureDrag::builder()
            .button(1)
            .propagation_phase(gtk::PropagationPhase::Capture)
            .build();
        let destination = Rc::new(RefCell::new(None));
        let cancel = destination.clone();
        let a = self.clone();
        gesture.connect_cancel(move |_, _| {
            cancel.take();
            a.clear_drop();
        });
        let preview = destination.clone();
        let w = self.clone();
        let name = src.to_owned();
        gesture.connect_drag_update(move |g, dx, dy| {
            if dx.hypot(dy) < 6. && preview.borrow().is_none() {
                return;
            }
            g.set_state(gtk::EventSequenceState::Claimed);
            w.clear_drop();
            preview.take();
            let Some((x, y)) = g.start_point() else {
                return;
            };
            let Some(point) = g.widget().and_then(|b| {
                b.compute_point(
                    &w.tree,
                    &gtk::graphene::Point::new((x + dx) as f32, (y + dy) as f32),
                )
            }) else {
                return;
            };
            let mut next = w.tree.first_child();
            while let Some(line) = next {
                next = line.next_sibling();
                let Some(bounds) = line.compute_bounds(&w.tree) else {
                    continue;
                };
                if !bounds.contains_point(&point) {
                    continue;
                }
                let target = line.widget_name().to_string();
                if name == target {
                    return;
                }
                let fraction = (point.y() - bounds.y()) / bounds.height();
                let (place, class) = if fraction < 0.24 {
                    (Place::Before, "drop-before")
                } else if fraction > 0.76 {
                    (Place::After, "drop-after")
                } else {
                    (Place::Child, "drop-child")
                };
                line.add_css_class(class);
                preview.replace(Some((target, place)));
                break;
            }
        });
        let name = src.to_owned();
        let w = self.clone();
        gesture.connect_drag_end(move |_, _, _| {
            w.clear_drop();
            if let Some((target, place)) = destination.take() {
                let a = w.clone();
                let n = name.clone();
                glib::timeout_add_local_once(Duration::from_millis(1), move || {
                    a.move_branch(&n, &target, place)
                });
            }
        });

        button.add_controller(gesture);
    }

    fn set(&self, key: &str, v: Value) {
        self.history.checkpoint();
        self.set_raw(key, v);
    }
    fn set_raw(&self, key: &str, v: Value) {
        self.st.data.borrow_mut()["scene"][&self.name][&*self.selected.borrow()][key] = v;
        self.st.dirty();
        self.canvas.queue_draw();
    }
    fn cache_links(&self, p: &Value) {
        let nodes = &p["scene"][&self.name];
        if self.revision.replace(self.st.revision.get()) != self.st.revision.get() {
            let flat = if nodes
                .as_object()
                .unwrap()
                .values()
                .any(|v| v["instance"].is_string())
            {
                instances::expand(&p, &self.name, false).ok()
            } else {
                None
            };
            self.linked.replace(flat);
        }
    }
    fn center(&self, selected: Option<&str>) {
        let data = self.st.data.borrow();
        let nodes = &data["scene"][&self.name];
        self.cache_links(&data);
        let linked = self.linked.borrow();
        let nodes = linked.as_ref().map(|f| &f.nodes).unwrap_or(nodes);
        let Some(camera) = layers::camera(nodes) else {
            return;
        };
        let n = selected.unwrap_or(camera);
        if matches!(
            text(&nodes[n], "type"),
            "TileMap" | "Label" | "DialogBox" | "ChoiceMenu" | "HealthBar" | "Node2D"
        ) {
            return;
        }
        let pos = |axis: &str| {
            ancestors(nodes, n)
                .into_iter()
                .chain([n])
                .map(|node| nodes[node][axis].as_f64().unwrap())
                .sum::<f64>()
        };
        self.scroll.set_value(pos("x"));
        if layers::tall(nodes) {
            self.vertical.set_value(pos("y"));
        }
    }
    fn choose(self: &Rc<Self>, n: &str) {
        self.others.borrow_mut().clear();
        self.center(Some(n));
        self.selected.replace(n.to_owned());
        self.refresh();
    }
    fn picker(
        self: &Rc<Self>,
        bar: &gtk::Box,
        title: &str,
        key: &'static str,
        items: Vec<String>,
        value: &str,
    ) {
        bar.append(&label(title, "muted"));
        let pick = combo(items, value);
        if key == "parent"
            && self.st.data.borrow()["scene"][&self.name][&*self.selected.borrow()]["editor_locked"]
                == true
        {
            pick.set_sensitive(false);
        }
        let w = self.clone();
        pick.connect_changed(move |b| {
            if let Some(v) = b.active_id() {
                if key == "parent" {
                    let n = w.selected.borrow().clone();
                    w.move_branch(&n, v.as_str(), Place::Child);
                    return;
                }
                w.set(key, Value::from(v.as_str()));
                if matches!(key, "script" | "destination") {
                    w.refresh()
                }
            }
        });
        bar.append(&pick);
    }
    fn refresh(self: &Rc<Self>) {
        self.refresh_props();
        self.st
            .focus
            .replace((self.name.clone(), self.selected.borrow().clone()));
        self.animation_panel();
    }
    fn refresh_props(self: &Rc<Self>) {
        clear(&self.tree);
        clear(&self.props);
        let p = self.st.data.borrow();
        let nodes = &p["scene"][&self.name];
        let sel = self.selected.borrow().clone();
        self.others
            .borrow_mut()
            .retain(|n| n != &sel && !nodes[n].is_null());
        let names = order(nodes).unwrap();
        self.cache_links(&p);
        let (cols, rows) = {
            let flat = self.linked.borrow();
            let expanded = flat.as_ref().map(|f| &f.nodes).unwrap_or(nodes);
            layers::dimensions(expanded)
        };
        let (wide, tall) = (cols > 15, rows > 10);
        self.scroll.set_range(0., (cols * 16 - 240).max(1) as f64);
        self.vertical.set_range(0., (rows * 16 - 160).max(1) as f64);
        self.vertical.set_visible(tall);
        if !tall {
            self.vertical.set_value(0.)
        }
        self.scroll.set_visible(wide);
        if !wide {
            self.scroll.set_value(0.)
        }
        self.duplicate
            .set_sensitive(!text(&nodes[&sel], "parent").is_empty());
        // Sprites matériels et VRAM de la scène, instances comprises.
        let budget = {
            let flat = self.linked.borrow();
            crate::sprites::budget(&p, flat.as_ref().map(|f| &f.nodes).unwrap_or(nodes))
        };
        let meter = label(
            &budget.text(),
            if budget.over() { "error" } else { "muted" },
        );
        meter.set_tooltip_text(Some(
            "La GBA affiche 128 sprites matériels et garde 32 Ko de VRAM pour leurs images. Un sprite plus grand que 64 × 64 en assemble plusieurs.",
        ));
        meter.set_wrap(true);
        meter.set_xalign(0.);
        self.tree.append(&meter);
        let query = self.filter.text().trim().to_lowercase();
        let mut found = HashSet::new();
        if !query.is_empty() {
            for n in &names {
                if [
                    n.as_str(),
                    text(&nodes[n], "type"),
                    text(&nodes[n], "script"),
                ]
                .iter()
                .any(|s| s.to_lowercase().contains(&query))
                {
                    found.insert(n.as_str());
                    found.extend(ancestors(nodes, n));
                }
            }
            if found.is_empty() {
                self.tree.append(&label("Aucun résultat", "muted"));
            }
        }
        for n in &names {
            if if query.is_empty() {
                ancestors(nodes, n)
                    .iter()
                    .any(|a| self.folded.borrow().contains(*a))
            } else {
                !found.contains(n.as_str())
            } {
                continue;
            }
            let depth = ancestors(nodes, n).len();
            let b = gtk::Button::new();
            b.set_has_frame(false);
            let r = row(6);
            let (glyph, class) = match text(&nodes[n], "type") {
                "Player2D" | "ActionHero2D" | "RpgParty" | "Platformer2D" => ("◆", "sprite"),
                "Camera2D" => ("◉", "scene"),
                "Enemy2D" | "ActionEnemy2D" => ("◆", "son"),
                "Pickup2D" => ("●", "script"),
                "Particles2D" => ("✦", "musique"),
                "Sprite2D" => ("▧", "sprite"),
                "Timer" => ("◷", "script"),
                "AudioPlayer" | "MusicPlayer" => ("♫", "musique"),
                "Area2D" => ("◇", "son"),
                _ => ("⊞", "scene"),
            };
            if nodes[n]["instance"].is_string() {
                r.append(&label("↗", "scene"));
            } else {
                r.append(&label(glyph, class));
            }
            let title = label(n, "filename");
            title.set_ellipsize(gtk::pango::EllipsizeMode::End);
            title.set_width_chars(4);
            r.append(&title);
            if !text(&nodes[n], "script").is_empty() {
                r.append(&grow());
                r.append(&label("S", "script"))
            }
            b.set_child(Some(&r));
            let line = row(0);
            line.set_margin_start(2 + depth as i32 * 12);
            if query.is_empty() && names.iter().any(|c| nodes[c]["parent"] == *n) {
                let fold = icon(
                    if self.folded.borrow().contains(n) {
                        "pan-end-symbolic"
                    } else {
                        "pan-down-symbolic"
                    },
                    "Replier ou déplier la branche",
                );
                fold.add_css_class("branch");
                let w = self.clone();
                let key = n.clone();
                fold.connect_clicked(move |_| {
                    let mut set = w.folded.borrow_mut();
                    if !set.remove(&key) {
                        set.insert(key.clone());
                    }
                    drop(set);
                    w.refresh()
                });
                line.append(&fold);
            } else {
                b.set_margin_start(20);
            }
            b.set_hexpand(true);
            line.set_widget_name(n);
            if depth > 0 {
                self.branch_drag(&b, n);
            }
            b.set_tooltip_text(Some(&format!(
                "{n} · {} · Glisser au centre pour rattacher, au bord pour réordonner",
                text(&nodes[n], "type")
            )));
            if self.others.borrow().contains(n) {
                b.add_css_class("selected");
            }
            if *n == sel {
                b.add_css_class("selected");
                b.add_tick_callback(|b, _| {
                    if let Some(scroll) = b
                        .ancestor(gtk::ScrolledWindow::static_type())
                        .and_downcast::<gtk::ScrolledWindow>()
                    {
                        if let Some(bounds) = b.compute_bounds(&scroll) {
                            let adj = scroll.vadjustment();
                            let top = adj.value() + bounds.y() as f64;
                            adj.clamp_page(top, top + bounds.height() as f64);
                        }
                    }
                    glib::ControlFlow::Break
                });
            }
            let w = self.clone();
            let node = n.clone();
            b.connect_clicked(move |_| w.choose(&node));
            if nodes[n]["visible"] != true
                || ancestors(nodes, n)
                    .iter()
                    .any(|a| nodes[*a]["visible"] != true)
            {
                b.set_opacity(0.55);
            }
            line.append(&b);
            self.node_actions(&line, n, &nodes[n]);
            self.tree.append(&line);
        }
        let v = &nodes[&sel];
        let kind = text(v, "type");
        let head = row(8);
        head.append(&label(&sel, "strong"));
        let rename = icon(
            "document-edit-symbolic",
            "Renommer le nœud et vérifier les références",
        );
        let a = self.clone();
        let current = sel.clone();
        rename.connect_clicked(move |_| a.revise(&current, None, false));
        head.append(&rename);
        if !self.others.borrow().is_empty() {
            head.append(&label(&format!("+{}", self.others.borrow().len()), "scene"));
        }
        head.append(&label(
            if v["instance"].is_string() {
                "Instance"
            } else {
                kind
            },
            "scene",
        ));
        if matches!(
            kind,
            "Player2D" | "ActionHero2D" | "RpgParty" | "Platformer2D" | "AnimatedSprite2D"
        ) {
            self.clip_editor(v, &head);
        }
        if kind=="Sprite2D" && !v["instance"].is_string(){self.composer(&head);}
        self.signal_menu(&p, nodes, &sel, &head);
        head.append(&grow());
        let visible = gtk::CheckButton::with_label("Visible");
        visible.set_active(v["visible"] == true);
        let w = self.clone();
        visible.connect_toggled(move |b| {
            w.set("visible", Value::from(b.is_active()));
            w.refresh()
        });
        head.append(&visible);
        if !text(v, "parent").is_empty() {
            let allowed = names
                .iter()
                .filter(|n| **n != sel && !ancestors(nodes, n).contains(&sel.as_str()))
                .cloned()
                .collect();
            self.picker(&head, "Parent", "parent", allowed, text(v, "parent"));
            let del = icon("user-trash-symbolic", "Supprimer ce nœud sans enfant");
            del.set_sensitive(!names.iter().any(|n| nodes[n]["parent"] == sel));
            let w = self.clone();
            let name = sel.clone();
            del.connect_clicked(move |_| {
                let mut next = w.st.data.borrow()["scene"][&w.name].clone();
                next.as_object_mut().unwrap().shift_remove(&name);
                w.revise(&name, Some(next), true)
            });
            head.append(&del);
        }
        self.props.append(&head);
        self.script_properties(&p, v);
        let pos = row(6);
        for (f, min, max) in scene::fields(nodes) {
            let title = match f {
                "x" => "X",
                "y" => "Y",
                "speed"
                    if matches!(
                        kind,
                        "Path2D"
                            | "Player2D"
                            | "ActionHero2D"
                            | "RpgParty"
                            | "Platformer2D"
                            | "Enemy2D"
                            | "ActionEnemy2D"
                            | "Particles2D"
                    ) =>
                {
                    "Vitesse"
                }
                "frames" if kind == "Timer" => "Images",
                "frames" if kind == "AnimatedSprite2D" && v["animation"].is_null() => "Durée",
                "radius" if kind == "StaticBody2D" => "Rayon",
                "radius"
                    if matches!(
                        kind,
                        "Portal2D"
                            | "Area2D"
                            | "Sprite2D"
                            | "Player2D"
                            | "ActionHero2D"
                            | "RpgParty"
                            | "Enemy2D"
                            | "ActionEnemy2D"
                            | "Pickup2D"
                    ) =>
                {
                    "Rayon"
                }
                _ => continue,
            };
            let spin = gtk::SpinButton::with_range(min as f64, max as f64, 1.);
            if matches!(f, "x" | "y") && v["editor_locked"] == true {
                spin.set_sensitive(false);
            }
            spin.set_value(v[f].as_f64().unwrap());
            spin.set_width_chars(3);
            let w = self.clone();
            spin.connect_value_changed(move |b| w.set(f, Value::from(b.value_as_int())));
            pos.append(&label(title, "muted"));
            pos.append(&spin);
        }
        if kind == "Platformer2D" {
            pos.append(&label("Saut", "muted"));
            let spin = gtk::SpinButton::with_range(2., 8., 1.);
            spin.set_value(v["jump"].as_f64().unwrap_or(5.));
            spin.set_width_chars(1);
            let w = self.clone();
            spin.connect_value_changed(move |b| w.set("jump", Value::from(b.value_as_int())));
            pos.append(&spin);
        }
        self.props.append(&pos);
        if v["instance"].is_string() {
            self.instance_props(&p, v);
            self.canvas.queue_draw();
            return;
        }
        if kind == "ActionEnemy2D" {
            self.picker(
                &self.props,
                "Comportement",
                "behavior",
                vec!["patrouille".into(), "poursuite".into()],
                if text(v, "behavior") == "poursuite" {
                    "poursuite"
                } else {
                    "patrouille"
                },
            );
        }
        let settings = crate::gameplay::settings(kind);
        if !settings.is_empty() {
            let line = row(6);
            for (field, title, min, max, default) in settings {
                line.append(&label(title, "muted"));
                let spin = gtk::SpinButton::with_range(min as f64, max as f64, 1.);
                spin.set_width_chars(2);
                spin.set_value(v[field].as_i64().unwrap_or(default) as f64);
                let w = self.clone();
                spin.connect_value_changed(move |b| w.set(field, Value::from(b.value_as_int())));
                line.append(&spin);
            }
            if kind == "Enemy2D" {
                let b = gtk::CheckButton::with_label("Vertical");
                b.set_active(v["along_y"] == true);
                let w = self.clone();
                b.connect_toggled(move |b| w.set("along_y", Value::from(b.is_active())));
                line.append(&b);
            }
            self.props.append(&line);
        }
        let links = row(7);
        for (key, group, title) in [
            ("script", Some("script"), "Script"),
            ("asset", scene::asset(kind), "Ressource"),
        ] {
            if let Some(g) = group {
                let items = std::iter::once(String::new())
                    .chain(p[g].as_object().unwrap().keys().cloned())
                    .collect();
                self.picker(&links, title, key, items, text(v, key));
                let st = self.st.clone();
                let w = self.clone();
                let open = icon("document-edit-symbolic", "Éditer");
                open.connect_clicked(move |_| {
                    let n = text(
                        &st.data.borrow()["scene"][&w.name][&*w.selected.borrow()],
                        key,
                    )
                    .to_owned();
                    if !n.is_empty() {
                        st.open(g, &n)
                    }
                });
                links.append(&open);
            }
        }
        self.props.append(&links);
        let extra = row(6);
        if kind == "Camera2D"
            && !nodes
                .as_object()
                .unwrap()
                .values()
                .any(|v| layers::custom(v).is_some())
        {
            let check = gtk::CheckButton::with_label("Suivi vertical · 480 × 320");
            check.set_active(v["vertical"] == true);
            let w = self.clone();
            check.connect_toggled(move |b| {
                w.set("vertical", Value::from(b.is_active()));
                w.refresh()
            });
            extra.append(&check);
        }
        if kind == "Path2D" {
            extra.append(&label("Points x,y", "muted"));
            let e = gtk::Entry::builder()
                .text(text(v, "path"))
                .hexpand(true)
                .build();
            e.set_tooltip_text(Some(
                "Points relatifs séparés par des espaces · 0,0 64,0 64,32",
            ));
            let w = self.clone();
            e.connect_changed(move |e| w.set("path", Value::from(e.text().as_str())));
            extra.append(&e);
        }
        if kind == "Portal2D" {
            let dest = text(v, "destination");
            self.picker(
                &extra,
                "Vers",
                "destination",
                p["scene"].as_object().unwrap().keys().cloned().collect(),
                dest,
            );
            let points = p["scene"][dest]
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(_, v)| v["type"] == "Marker2D")
                .map(|(n, _)| n.clone())
                .collect();
            self.picker(&extra, "Arrivée", "marker", points, text(v, "marker"));
            let fade = gtk::CheckButton::with_label("Fondu");
            fade.set_active(v["fade"] == true);
            let w = self.clone();
            fade.connect_toggled(move |b| w.set("fade", b.is_active().into()));
            extra.append(&fade);
        }
        if kind == "TileMap" {
            let palette = row(4);
            self.dimensions_editor(nodes, &extra);
            let layer = text(v, "layer");
            self.picker(
                &palette,
                "Couche",
                "layer",
                vec!["fond".into(), "terrain".into(), "avant".into()],
                if layer.is_empty() { "terrain" } else { layer },
            );
            self.palette(&p, &palette);
            self.props.prepend(&palette);
        }
        if matches!(kind, "Label" | "DialogBox" | "ChoiceMenu") {
            let entry = gtk::Entry::builder()
                .text(text(v, "text"))
                .max_length(if kind == "Label" { 26 } else { 215 })
                .hexpand(true)
                .build();
            let w = self.clone();
            entry.connect_changed(move |e| w.set("text", Value::from(e.text().as_str())));
            extra.append(&entry);
            let count = gtk::CheckButton::with_label("Compteur");
            count.set_active(v["counter"] == true);
            let w = self.clone();
            count.connect_toggled(move |b| w.set("counter", Value::from(b.is_active())));
            if kind == "Label" {
                extra.append(&count);
            } else if kind == "ChoiceMenu" {
                entry.set_tooltip_text(Some(
                    "Séparer les choix par | · flèches pour choisir, A pour confirmer",
                ));
            } else {
                entry.set_tooltip_text(Some("Séparer les pages par | · 26 caractères par page"));
            }
        }
        if v["animation"].is_null()
            && matches!(
                kind,
                "Player2D" | "ActionHero2D" | "RpgParty" | "Platformer2D" | "AnimatedSprite2D"
            )
        {
            extra.append(&label("Suite", "muted"));
            let entry = gtk::Entry::builder()
                .text(text(v, "sequence"))
                .placeholder_text("sprites séparés par un espace")
                .hexpand(true)
                .build();
            let w = self.clone();
            entry.connect_changed(move |e| w.set("sequence", Value::from(e.text().as_str())));
            extra.append(&entry);
            if matches!(
                kind,
                "Player2D" | "ActionHero2D" | "RpgParty" | "Platformer2D"
            ) {
                extra.append(&label("Durée", "muted"));
                let speed = gtk::SpinButton::with_range(1., 3600., 1.);
                speed.set_value(v["frames"].as_f64().unwrap());
                let w = self.clone();
                speed
                    .connect_value_changed(move |b| w.set("frames", Value::from(b.value_as_int())));
                extra.append(&speed);
            }
        }
        if extra.first_child().is_some() {
            self.props.append(&extra)
        }
        self.canvas.queue_draw();
    }
    fn draw(&self, c: &gtk::cairo::Context, width: i32, height: i32) {
        let t = self.view.get().transform(width as f64, height as f64);
        let s = t.scale;
        c.translate(t.origin.0 - 120. * s, t.origin.1 - 80. * s);
        c.scale(s, s);
        c.rectangle(0., 0., 240., 160.);
        c.clip();
        // Preserve the dark game backdrop and the native sprite palette.
        let palette = theme::Palette::from(&self.canvas);
        let accent = theme::mix(palette.accent, gdk::RGBA::WHITE, 0.28);
        editor::color(c, 0x15181f);
        let _ = c.paint();
        c.translate(120., 80.);
        c.set_line_width(0.5);
        editor::color(c, 0x272d38);
        let mut hits = self.hits.borrow_mut();
        hits.clear();
        let grid = if self.grid.get() == 1 {
            16
        } else {
            self.grid.get()
        };
        let p = self.st.data.borrow();
        let nodes = &p["scene"][&self.name];
        let sel = self.selected.borrow();
        self.cache_links(&p);
        let linked = self.linked.borrow();
        let nodes = linked.as_ref().map(|f| &f.nodes).unwrap_or(nodes);
        let fixed = matches!(
            text(&nodes[&*sel], "type"),
            "Label" | "DialogBox" | "ChoiceMenu" | "HealthBar"
        );
        let offset = |axis: &str, scroll: f64| {
            let base = ancestors(nodes, &sel)
                .iter()
                .map(|n| nodes[*n][axis].as_f64().unwrap())
                .sum::<f64>();
            (base - if fixed { 0. } else { scroll }).rem_euclid(grid as f64)
        };
        let (ox, oy) = (
            offset("x", self.scroll.value()),
            offset("y", self.vertical.value()),
        );
        for i in -(120 / grid + 1)..=120 / grid {
            let a = i as f64 * grid as f64;
            c.move_to(a + ox, -80.);
            c.line_to(a + ox, 80.);
            c.move_to(-120., a + oy);
            c.line_to(120., a + oy);
        }
        let _ = c.stroke();
        let mut names = order(nodes).unwrap();
        names.sort_by_key(|n| {
            if nodes[n]["type"] == "TileMap" {
                match text(&nodes[n], "layer") {
                    "fond" => 0,
                    "avant" => 3,
                    _ => 1,
                }
            } else {
                2
            }
        });
        for n in names {
            let v = &nodes[&n];
            let parents = ancestors(nodes, &n);
            if v["visible"] != true || parents.iter().any(|a| nodes[*a]["visible"] != true) {
                continue;
            }
            let coord = |f: &str| {
                v[f].as_f64().unwrap()
                    + parents
                        .iter()
                        .map(|a| nodes[*a][f].as_f64().unwrap())
                        .sum::<f64>()
            };
            let (x, y) = (
                coord("x")
                    - if matches!(
                        text(v, "type"),
                        "Label" | "DialogBox" | "ChoiceMenu" | "HealthBar"
                    ) {
                        0.
                    } else {
                        self.scroll.value()
                    },
                coord("y")
                    - if matches!(
                        text(v, "type"),
                        "Label" | "DialogBox" | "ChoiceMenu" | "HealthBar"
                    ) {
                        0.
                    } else {
                        self.vertical.value()
                    },
            );
            let mut bounds = None;
            if v["type"] == "Path2D" {
                bounds = Some((x, y, 6., 6.));
                if let Ok(path) = layers::path(v) {
                    editor::color(c, theme::rgb(accent));
                    c.move_to(x, y);
                    for (dx, dy) in path {
                        c.line_to(x + dx as f64, y + dy as f64);
                    }
                    c.close_path();
                    let _ = c.stroke();
                }
            }
            if matches!(
                text(v, "type"),
                "Portal2D" | "Marker2D" | "Area2D" | "StaticBody2D"
            ) {
                let r = v["radius"].as_f64().unwrap();
                bounds = Some((x, y, r, r));
            }
            let sprite = |name: &str, cx: f64, cy: f64| {
                if let Some(img) = crate::sprites::image(&p["sprite"][name]) {
                    let (hw, hh) = (img.w as f64 / 2., img.h as f64 / 2.);
                    for (i, &index) in img.px.iter().enumerate() {
                        if index != 0 {
                            editor::color(c, COLORS[index as usize]);
                            c.rectangle(
                                cx - hw + (i % img.w) as f64,
                                cy - hh + (i / img.w) as f64,
                                1.02,
                                1.02,
                            );
                            let _ = c.fill();
                        }
                    }
                }
            };
            if v["type"] == "TileMap" {
                let size = layers::dimensions(nodes);
                let visible = |offset: f64, limit: usize, span: usize| {
                    let first = (-offset / 16.).floor().max(0.) as usize;
                    first..(first + span + 1).min(limit)
                };
                let cols = visible(x, size.0, 15);
                let rows = visible(y, size.1, 10);
                for (tx, ty) in rows
                    .clone()
                    .flat_map(|ty| cols.clone().map(move |tx| (tx, ty)))
                {
                    let i = layers::index(size, tx, ty);
                    let Some(tile) = v["tiles"][i].as_str().filter(|s| !s.is_empty()) else {
                        continue;
                    };
                    let asset = tile.trim_start_matches(['!', '^']);
                    let solid = tile.starts_with('!');
                    let cx = x + tx as f64 * 16. - 112.;
                    let cy = y + ty as f64 * 16. - 72.;
                    sprite(asset, cx, cy);
                    if (*self.selected.borrow() == n || self.tiles.collisions.get())
                        && v["tiles"][i].as_str().unwrap().starts_with('^')
                    {
                        editor::color(c, 0x68f7ae);
                        c.rectangle(cx - 8., cy - 8., 16., 1.5);
                        let _ = c.fill();
                    }
                    if solid && (*self.selected.borrow() == n || self.tiles.collisions.get()) {
                        editor::color(c, 0xf79a6f);
                        c.rectangle(cx - 8., cy - 8., 16., 16.);
                        let _ = c.stroke();
                    }
                }
                if *self.selected.borrow() == n {
                    self.draw_selection(c, x, y);
                    editor::color(c, 0x414863);
                    for i in cols {
                        for j in rows.clone() {
                            c.rectangle(
                                x - 120. + i as f64 * 16.,
                                y - 80. + j as f64 * 16.,
                                16.,
                                16.,
                            );
                        }
                    }
                    let _ = c.stroke();
                }
            } else if matches!(
                text(v, "type"),
                "Label" | "DialogBox" | "ChoiceMenu" | "HealthBar"
            ) {
                let t = format!(
                    "{}{}",
                    text(v, "text").split('|').next().unwrap_or(""),
                    if v["counter"] == true { " 0" } else { "" }
                );
                c.set_font_size(8.);
                editor::color(c, 0xffffff);
                if let Ok(ext) = c.text_extents(&t) {
                    bounds = Some((x, y, (ext.width() / 2.).max(5.), 5.));
                    c.move_to(x - ext.width() / 2., y + 3.);
                    let _ = c.show_text(&t);
                }
            } else if scene::asset(text(v, "type")) == Some("sprite") {
                let seq = layers::frames(v);
                let index = self.frame.get() / v["frames"].as_u64().unwrap() as usize % seq.len();
                let mut px = x;
                let mut py = y;
                if v["type"] == "Enemy2D" {
                    let travel = v["travel"].as_f64().unwrap_or(40.);
                    if travel > 0. {
                        let distance = (self.frame.get() as f64 * v["speed"].as_f64().unwrap()
                            + travel)
                            % (4. * travel);
                        let d = travel - (distance - 2. * travel).abs();
                        if v["along_y"] == true {
                            py += d;
                            c.move_to(x, y - travel);
                            c.line_to(x, y + travel);
                        } else {
                            px += d;
                            c.move_to(x - travel, y);
                            c.line_to(x + travel, y);
                        }
                        if *self.selected.borrow() == n {
                            editor::color(c, 0xf580a3);
                            let _ = c.stroke();
                        } else {
                            c.new_path()
                        }
                    }
                }
                if v["type"] == "Particles2D" {
                    if *self.selected.borrow() == n {
                        let count = v["count"].as_i64().unwrap_or(6).clamp(2, 12);
                        let life = v["life"].as_u64().unwrap_or(18).clamp(4, 90);
                        let age = (self.frame.get() as u64 % (life + 15)) as f64;
                        if age < life as f64 {
                            for j in 0..count {
                                let angle = (j * 12 / count) as f64 * std::f64::consts::PI / 6.;
                                let dist = age * v["speed"].as_f64().unwrap();
                                sprite(
                                    seq[index],
                                    x + angle.cos() * dist,
                                    y + angle.sin() * dist + age * age / 24. - age,
                                );
                            }
                        }
                    }
                } else {
                    let anim = &v["animation"];
                    let current =
                        animation::frame(&anim["clips"][text(anim, "default")], self.frame.get())
                            .unwrap_or(seq[index]);
                    let (hw, hh) = crate::sprites::image(&p["sprite"][current])
                        .map_or((8., 8.), |img| (img.w as f64 / 2., img.h as f64 / 2.));
                    bounds = Some((px, py, hw, hh));
                    sprite(current, px, py)
                }
            }
            if let Some((cx, cy, w, h)) = bounds {
                let owner = linked.as_ref().and_then(|f| f.owners.get(&n)).unwrap_or(&n);
                hits.push(Hit {
                    name: owner.clone(),
                    x: cx,
                    y: cy,
                    w,
                    h,
                });
                if *self.selected.borrow() == *owner || self.others.borrow().contains(owner) {
                    editor::color(c, theme::rgb(accent));
                    c.rectangle(cx - w, cy - h, 2. * w, 2. * h);
                    let _ = c.stroke();
                    for dx in [-w, w] {
                        for dy in [-h, h] {
                            c.rectangle(cx + dx - 1., cy + dy - 1., 2., 2.);
                        }
                    }
                    let _ = c.fill();
                }
            }
            if matches!(text(v, "type"), "Marker2D" | "Portal2D" | "Area2D")
                || v["type"] == "StaticBody2D"
                || ((*self.selected.borrow() == n || self.tiles.collisions.get())
                    && matches!(
                        text(v, "type"),
                        "Player2D"
                            | "ActionHero2D"
                            | "RpgParty"
                            | "Platformer2D"
                            | "Sprite2D"
                            | "Node2D"
                            | "Enemy2D"
                            | "ActionEnemy2D"
                            | "Pickup2D"
                    ))
            {
                let r = v["radius"].as_f64().unwrap();
                editor::color(
                    c,
                    if *self.selected.borrow() == n {
                        theme::rgb(accent)
                    } else {
                        0xd780ce
                    },
                );
                c.rectangle(x - r, y - r, 2. * r, 2. * r);
                let _ = c.stroke();
            }
        }
        if let Some(((x, y), (a, b))) = self.marquee.get() {
            c.rectangle(x, y, a - x, b - y);
            c.set_source_rgba(
                accent.red().into(),
                accent.green().into(),
                accent.blue().into(),
                0.20,
            );
            let _ = c.fill_preserve();
            c.set_line_width(1. / s);
            editor::color(c, theme::rgb(accent));
            let _ = c.stroke();
        }
    }
}
pub fn page(st: &Rc<Studio>, name: &str) -> gtk::Box {
    let panel = col(5);
    let main = row(8);
    panel.append(&main);
    let sidebar = col(3);
    sidebar.set_size_request(155, -1);
    st.node_stack.add_named(&sidebar, Some(name));
    let bar = row(4);

    bar.append(&grow());
    let add = gtk::MenuButton::builder()
        .icon_name("list-add-symbolic")
        .tooltip_text("Ajouter un enfant au nœud sélectionné")
        .build();
    bar.append(&add);
    sidebar.append(&bar);
    let pop = gtk::Popover::new();
    let form = col(6);
    let kind = combo(scene::TYPES.iter().map(|s| s.to_string()), "Sprite2D");
    let entry = gtk::Entry::builder()
        .placeholder_text("Nom du nœud")
        .build();
    let create = gtk::Button::with_label("Ajouter un enfant");
    form.append(&kind);
    form.append(&entry);
    form.append(&create);
    pop.set_child(Some(&form));
    add.set_popover(Some(&pop));
    let root = scene::order(&st.data.borrow()["scene"][name]).unwrap()[0].clone();
    let w = Rc::new(World {
        tiles: tiles::Tiles::default(),
        linked: RefCell::new(None),
        revision: Cell::new(u64::MAX),
        view: Cell::default(),
        fit: gtk::Button::with_label("100 %"),
        marquee: Cell::new(None),
        others: RefCell::new(vec![]),
        hits: RefCell::new(vec![]),
        grid: Cell::new(1),
        filter: gtk::SearchEntry::builder()
            .placeholder_text("Filtrer les nœuds…")
            .build(),
        folded: RefCell::new(HashSet::new()),
        duplicate: icon("edit-copy-symbolic", "Dupliquer la branche"),
        history: tools::History::new(st, "scene", name),
        st: st.clone(),
        name: name.into(),
        selected: RefCell::new(root),
        tree: col(1),
        props: col(4),
        brush: RefCell::new(
            st.data.borrow()["sprite"]
                .as_object()
                .unwrap()
                .keys()
                .next()
                .cloned()
                .unwrap_or_default(),
        ),
        solid: Cell::new(0),
        frame: Cell::new(0),
        anim: col(2),
        timeline: Default::default(),
        vertical: gtk::Scale::with_range(Vertical, 0., 160., 1.),
        scroll: gtk::Scale::with_range(Horizontal, 0., 240., 1.),
        canvas: gtk::DrawingArea::builder()
            .content_width(240)
            .content_height(150)
            .vexpand(true)
            .hexpand(true)
            .build(),
    });
    OPEN.with(|o| o.borrow_mut().insert(name.to_owned(), Rc::downgrade(&w)));
    let a = w.clone();
    w.links(&bar);
    sidebar.append(&w.filter);
    w.filter.connect_search_changed(move |_| a.refresh());
    bar.append(&w.duplicate);
    let a = w.clone();
    w.duplicate.connect_clicked(move |_| {
        let result = duplicate(&a.st.data.borrow()["scene"][&a.name], &a.selected.borrow());
        match result {
            Err(e) => a.st.status.set_text(&e),
            Ok((nodes, id)) => {
                let mut candidate = a.st.data.borrow().clone();
                candidate["scene"][&a.name] = nodes.clone();
                if let Err(e) = instances::check(&candidate, &a.name) {
                    a.st.status.set_text(&e);
                    return;
                }
                a.history.checkpoint();
                a.st.data.borrow_mut()["scene"][&a.name] = nodes;
                a.filter.set_text("");
                a.st.dirty();
                a.choose(&id);
                a.st.status.set_text(&format!("Branche dupliquée · {id}"));
                if std::env::var_os("ATELIER_SCENE_TEST").is_some() {
                    eprintln!("copie {id}");
                }
            }
        }
    });
    let a = w.clone();
    w.history.buttons(&bar, move || {
        let p = a.st.data.borrow();
        let nodes = &p["scene"][&a.name];
        if nodes[&*a.selected.borrow()].is_null() {
            a.selected.replace(order(nodes).unwrap()[0].clone());
        }
        a.refresh()
    });
    w.tree.set_margin_end(16);
    sidebar.append(
        &gtk::ScrolledWindow::builder()
            .vexpand(true)
            .child(&w.tree)
            .build(),
    );
    let preview = col(5);
    preview.set_hexpand(true);
    main.append(&preview);
    let top = row(6);
    top.append(&label("2D", "muted"));
    top.append(&w.fit);
    top.append(&grow());
    let grid = gtk::ComboBoxText::new();
    for (id, name) in [
        ("1", "Libre"),
        ("4", "4 px"),
        ("8", "8 px"),
        ("16", "16 px"),
    ] {
        grid.append(Some(id), name);
    }
    grid.set_active(Some(0));
    grid.set_tooltip_text(Some("Aimantation de la position locale à la grille"));
    let a = w.clone();
    grid.connect_changed(move |b| {
        if let Some(id) = b.active_id() {
            a.grid.set(id.parse().unwrap());
            a.canvas.queue_draw();
        }
    });
    let collisions = gtk::ToggleButton::builder()
        .label("◇")
        .tooltip_text("Afficher les collisions")
        .build();
    let a = w.clone();
    collisions.connect_toggled(move |b| a.tiles.collisions.set(b.is_active()));
    top.append(&collisions);
    top.append(&grid);
    let locate = icon("find-location-symbolic", "Recentrer sur la caméra");
    let a = w.clone();
    locate.connect_clicked(move |_| {
        a.view_to(viewport::View::default());
        a.center(None)
    });
    top.append(&locate);
    let test = icon("media-playback-start-symbolic", "Tester cette scène · F6");
    let studio = st.clone();
    test.connect_clicked(move |_| studio.compile_scene(true, true));
    top.append(&test);
    let start = gtk::Button::with_label("Scène initiale");
    top.append(&start);
    preview.append(&top);
    let a = w.clone();
    start.connect_clicked(move |_| {
        a.st.data.borrow_mut()["start"] = Value::from(a.name.clone());
        a.st.dirty();
        a.st.status
            .set_text(&format!("Scène initiale · {}", a.name));
    });
    let a = w.clone();
    w.canvas.set_draw_func(move |_, c, x, y| a.draw(c, x, y));
    let viewport = row(2);
    viewport.append(&w.canvas);
    w.vertical.set_draw_value(false);
    viewport.append(&w.vertical);
    preview.append(&viewport);
    let canvas = w.canvas.clone();
    w.vertical
        .connect_value_changed(move |_| canvas.queue_draw());
    w.scroll.set_draw_value(false);
    w.scroll
        .set_tooltip_text(Some("Déplacer la vue dans le niveau"));
    let canvas = w.canvas.clone();
    w.scroll.connect_value_changed(move |_| canvas.queue_draw());
    preview.append(&w.scroll);
    st.inspector.add_named(&w.props, Some(name));
    st.animation.add_named(
        &gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&w.anim)
            .build(),
        Some(name),
    );
    w.props.set_margin_start(9);
    w.props.set_margin_bottom(8);
    let a = w.clone();
    let popup = pop.downgrade();
    create.connect_clicked(move |_| {
        let n = entry.text().trim().to_owned();
        let ty = kind.active_id().unwrap();
        a.history.checkpoint();
        {
            let mut p = a.st.data.borrow_mut();
            if !scene::id(&n)
                || !p["scene"][&a.name][&n].is_null()
                || p["scene"][&a.name].as_object().unwrap().len() >= 64
            {
                entry.set_text("");
                entry.set_placeholder_text(Some("Nom invalide ou limite atteinte"));
                return;
            }
            let mut v = scene::node(&ty, &a.selected.borrow());
            if ty == "ChoiceMenu" {
                v["text"] = "Oui|Non".into();
            }
            if ty == "HealthBar" {
                v["text"] = "##########".into();
            }
            if ty == "Path2D" {
                v["path"] = "0,0 64,0".into();
            }
            if ty == "TileMap" {
                let nodes = &p["scene"][&a.name];
                let layers = nodes
                    .as_object()
                    .unwrap()
                    .values()
                    .filter(|n| n["type"] == "TileMap")
                    .collect::<Vec<_>>();
                let Some(layer) = ["terrain", "fond", "avant"].into_iter().find(|&layer| {
                    !layers.iter().any(|m| {
                        m["layer"] == layer || (layer == "terrain" && text(m, "layer").is_empty())
                    })
                }) else {
                    a.st.status.set_text("Trois couches déjà présentes");
                    return;
                };
                v["layer"] = layer.into();
                if let Some(size) = layers.iter().find_map(|m| layers::custom(m)) {
                    let _ = layers::resize(&mut v, size);
                }
            }
            if let Some(k) = scene::asset(&ty) {
                if let Some(first) = p[k].as_object().unwrap().keys().next() {
                    v["asset"] = Value::from(first.clone())
                }
            }
            p["scene"][&a.name][&n] = v;
        }
        entry.set_text("");
        if let Some(p) = popup.upgrade() {
            p.popdown()
        }
        a.st.dirty();
        a.folded.borrow_mut().remove(&*a.selected.borrow());
        a.filter.set_text("");
        a.choose(&n);
    });
    w.wire_view();
    let a = w.clone();
    panel.connect_map(move |_| a.refresh());
    let weak = Rc::downgrade(&w);
    w.canvas.add_tick_callback(move |area, _| {
        if let Some(a) = weak.upgrade() {
            a.frame.set(a.frame.get().wrapping_add(1));
            area.queue_draw();
            glib::ControlFlow::Continue
        } else {
            glib::ControlFlow::Break
        }
    });
    if std::env::var_os("ATELIER_TEST").is_some() {
        let names = order(&st.data.borrow()["scene"][name]).unwrap();
        for n in names.iter().rev() {
            w.choose(n);
        }
    }
    w.refresh();
    w.center(None);
    if let Some(n) = std::env::var("ATELIER_ANIM_TEST")
        .ok()
        .filter(|n| !st.data.borrow()["scene"][name][n].is_null())
    {
        w.choose(&n);
        let a = w.clone();
        glib::timeout_add_local_once(Duration::from_millis(1500), move || {
            a.st.show_panel(dock::ANIM);
            if std::env::var("ATELIER_ANIM_EDIT").is_ok_and(|s| s == a.name) {
                a.animation_scenario();
            }
        });
    }
    panel
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn duplicate_branch() {
        let mut nodes = scene::empty();
        nodes["Hero"] = scene::node("Player2D", "World");
        nodes["Hero2"] = scene::node("Sprite2D", "World");
        nodes["Sound"] = scene::node("AudioPlayer", "Hero");
        nodes["Sound"]["asset"] = Value::from("pop");
        nodes["Hero"]["x"] = Value::from(360);
        let (copy, name) = duplicate(&nodes, "Hero").unwrap();
        assert_eq!(name, "Hero3");
        assert_eq!(copy["Hero3"]["x"], 344);
        assert_eq!(copy["Sound2"]["parent"], "Hero3");
        assert_eq!(copy["Sound2"]["asset"], "pop");
        assert_eq!(copy["Sound"]["parent"], "Hero");
        assert!(order(&copy).is_ok());
        assert!(duplicate(&nodes, "World").is_err());
        for ty in ["Camera2D", "TileMap", "DialogBox"] {
            nodes["Unique"] = scene::node(ty, "Hero");
            assert!(duplicate(&nodes, "Hero").is_err());
        }
    }
    #[test]
    fn capacity() {
        let mut nodes = scene::empty();
        for n in 1..64 {
            nodes[format!("N{n}")] = scene::node("Sprite2D", "World");
        }
        assert!(duplicate(&nodes, "N1").is_err());
    }
    #[test]
    fn viewport() {
        let hits = ["back", "front"].map(|s| Hit {
            name: s.into(),
            x: -5.,
            y: 10.,
            w: 8.,
            h: 8.,
        });
        assert_eq!(pick(&hits, -5., 12.), Some("front"));
        assert_eq!(pick(&hits, 7., 12.), None);
        assert_eq!(snap(-12., 8), -16);
        assert_eq!(snap(15., 16), 16);
    }
}
