//! Menu contextuel de l’arbre des nœuds, comme dans Godot : clic droit sur un nœud.
use super::*;

impl World {
    /// Raccourcis de l’arbre de Godot, dans l’arbre et la vue 2D : F2 renomme, Ctrl+D
    /// duplique, Suppr supprime, Ctrl+Maj+C copie `$Nom`, Ctrl+↑/↓ réordonne.
    pub(super) fn tree_key(self: &Rc<Self>, widget: &gtk::Widget, k: gdk::Key, m: gdk::ModifierType) -> bool {
        use gdk::ModifierType as Mod;
        // Jamais pendant une saisie, dans le filtre ou un champ.
        if widget
            .root()
            .and_then(|r| r.focus())
            .is_some_and(|f| f.is::<gtk::Text>() || f.is::<gtk::Editable>())
        {
            return false;
        }
        let ctrl = m.contains(Mod::CONTROL_MASK);
        let shift = m.contains(Mod::SHIFT_MASK);
        if m.contains(Mod::ALT_MASK) {
            return false;
        }
        let n = self.selected.borrow().clone();
        match k {
            gdk::Key::F2 if !ctrl => self.revise(&n, None, false),
            gdk::Key::d | gdk::Key::D if ctrl && !shift => self.duplicate.emit_clicked(),
            gdk::Key::Delete | gdk::Key::KP_Delete if !ctrl => self.delete_node(&n),
            gdk::Key::c | gdk::Key::C if ctrl && shift => self.copy_path(&n),
            gdk::Key::Up | gdk::Key::Down if ctrl && !shift => self.move_sibling(&n, k == gdk::Key::Up),
            _ => return false,
        }
        true
    }
    fn delete_node(self: &Rc<Self>, n: &str) {
        let (root, parent_of) = {
            let p = self.st.data.borrow();
            let nodes = &p["scene"][&self.name];
            (
                text(&nodes[n], "parent").is_empty(),
                nodes.as_object().unwrap().values().any(|c| c["parent"] == n),
            )
        };
        if !self.others.borrow().is_empty() {
            self.st
                .status
                .set_text("Suppr agit sur un seul nœud : sélectionnez-le seul");
        } else if root {
            self.st.status.set_text("La racine de la scène ne se supprime pas");
        } else if parent_of {
            self.st
                .status
                .set_text(&format!("{n} a des enfants : supprimez-les ou déplacez-les d’abord"));
        } else {
            let mut next = self.st.data.borrow()["scene"][&self.name].clone();
            next.as_object_mut().unwrap().shift_remove(n);
            self.revise(n, Some(next), true)
        }
    }
    fn copy_path(&self, n: &str) {
        self.tree.clipboard().set_text(&format!("${n}"));
        self.st.status.set_text(&format!("${n} copié"));
    }
    /// Ctrl+↑/↓ : passe avant le frère précédent ou après le suivant.
    fn move_sibling(self: &Rc<Self>, n: &str, up: bool) {
        let target = {
            let p = self.st.data.borrow();
            let nodes = &p["scene"][&self.name];
            let parent = text(&nodes[n], "parent");
            if parent.is_empty() {
                return;
            }
            let siblings: Vec<String> = order(nodes)
                .unwrap_or_default()
                .into_iter()
                .filter(|c| text(&nodes[c.as_str()], "parent") == parent)
                .collect();
            let Some(i) = siblings.iter().position(|c| c == n) else {
                return;
            };
            if up {
                i.checked_sub(1).map(|j| siblings[j].clone())
            } else {
                siblings.get(i + 1).cloned()
            }
        };
        match target {
            Some(t) => self.move_branch(n, &t, if up { Place::Before } else { Place::After }),
            None => self.st.status.set_text(if up {
                "Déjà premier parmi ses frères"
            } else {
                "Déjà dernier parmi ses frères"
            }),
        }
    }
    /// Branche le clic droit sur la ligne du nœud `n` : le sélectionne puis ouvre le menu.
    pub(super) fn node_menu(self: &Rc<Self>, button: &gtk::Button, n: &str) {
        let click = gtk::GestureClick::builder().button(3).build();
        let w = self.clone();
        let node = n.to_owned();
        let weak = button.downgrade();
        click.connect_pressed(move |g, _, x, y| {
            g.set_state(gtk::EventSequenceState::Claimed);
            let Some(b) = weak.upgrade() else { return };
            // La ligne disparaît au rafraîchissement : le menu se rattache à l’arbre.
            let at = b
                .compute_point(&w.tree, &gtk::graphene::Point::new(x as f32, y as f32))
                .map_or((0, 0), |p| (p.x() as i32, p.y() as i32));
            if *w.selected.borrow() != node || !w.others.borrow().is_empty() {
                w.choose(&node);
            }
            w.open_node_menu(&node, at);
        });
        button.add_controller(click);
    }
    fn open_node_menu(self: &Rc<Self>, n: &str, (x, y): (i32, i32)) {
        let (kind, script, visible, root, parent_of, instance) = {
            let p = self.st.data.borrow();
            let nodes = &p["scene"][&self.name];
            let v = &nodes[n];
            (
                text(v, "type").to_owned(),
                text(v, "script").to_owned(),
                v["visible"] == true,
                text(v, "parent").is_empty(),
                nodes.as_object().unwrap().values().any(|c| c["parent"] == n),
                v["instance"].is_string(),
            )
        };
        let pop = gtk::Popover::new();
        pop.set_parent(&self.tree);
        pop.set_has_arrow(false);
        pop.set_position(gtk::PositionType::Bottom);
        pop.set_halign(gtk::Align::Start);
        pop.set_pointing_to(Some(&gdk::Rectangle::new(x, y, 1, 1)));
        pop.add_css_class("menu");
        pop.connect_closed(|p| {
            let p = p.clone();
            glib::idle_add_local_once(move || p.unparent());
        });
        let body = col(0);
        let title = label(&format!("{n} · {}", if instance { "Instance" } else { &kind }), "muted");
        title.set_xalign(0.);
        title.set_margin_start(8);
        title.set_margin_bottom(4);
        body.append(&title);
        let item = |caption: &str, keys: &str, enabled: bool, act: Box<dyn Fn(&Rc<World>)>| {
            let line = row(12);
            let text = gtk::Label::new(Some(caption));
            text.set_hexpand(true);
            text.set_xalign(0.);
            line.append(&text);
            if !keys.is_empty() {
                line.append(&label(keys, "muted"));
            }
            let b = gtk::Button::builder().child(&line).has_frame(false).build();
            b.set_sensitive(enabled);
            let w = self.clone();
            let p = pop.downgrade();
            b.connect_clicked(move |_| {
                if let Some(p) = p.upgrade() {
                    p.popdown();
                }
                act(&w)
            });
            body.append(&b);
        };
        let sep = || {
            let s = gtk::Separator::new(Horizontal);
            s.set_margin_top(3);
            s.set_margin_bottom(3);
            s
        };
        item(
            "Ajouter un nœud enfant…",
            "Ctrl+Maj+A",
            true,
            Box::new(|w| {
                w.create_dialog();
            }),
        );
        item(
            "Instancier une scène enfant…",
            "",
            true,
            Box::new(|w| {
                if let Some(m) = w.link_menu.borrow().as_ref() {
                    m.popup();
                }
            }),
        );
        body.append(&sep());
        let name = n.to_owned();
        item("Renommer…", "F2", true, Box::new(move |w| w.revise(&name, None, false)));
        let name = n.to_owned();
        item(
            "Changer le type…",
            "",
            !instance && kind != "TileMap",
            Box::new(move |w| {
                w.change_type_dialog(&name);
            }),
        );
        if instance {
            let name = n.to_owned();
            let on = w_editable(self, n);
            item(
                if on {
                    "✓ Enfants modifiables"
                } else {
                    "Enfants modifiables"
                },
                "",
                true,
                Box::new(move |w| w.toggle_editable(&name)),
            );
            let name = n.to_owned();
            item("Rendre local", "", true, Box::new(move |w| w.make_local(&name)));
        }
        item(
            "Dupliquer la branche",
            "Ctrl+D",
            !root,
            Box::new(|w| w.duplicate.emit_clicked()),
        );
        let name = n.to_owned();
        item(
            "Copier le chemin · $",
            "Ctrl+Maj+C",
            true,
            Box::new(move |w| w.copy_path(&name)),
        );
        let name = n.to_owned();
        item(
            "Monter",
            "Ctrl+↑",
            !root,
            Box::new(move |w| w.move_sibling(&name, true)),
        );
        let name = n.to_owned();
        item(
            "Descendre",
            "Ctrl+↓",
            !root,
            Box::new(move |w| w.move_sibling(&name, false)),
        );
        body.append(&sep());
        item(
            if script.is_empty() {
                "Attacher un script"
            } else {
                "Détacher le script"
            },
            "",
            !instance,
            Box::new(|w| w.attach_script()),
        );
        if !script.is_empty() {
            item(
                "Ouvrir le script",
                "",
                true,
                Box::new(move |w| w.st.open("script", &script)),
            );
        }
        item(
            if visible { "Masquer" } else { "Afficher" },
            "",
            true,
            Box::new(move |w| {
                w.set("visible", Value::from(!visible));
                w.refresh()
            }),
        );
        body.append(&sep());
        let name = n.to_owned();
        item(
            "Supprimer le nœud",
            "Suppr",
            !root && !parent_of,
            Box::new(move |w| w.delete_node(&name)),
        );
        pop.set_child(Some(&body));
        pop.popup();
    }
}

fn w_editable(w: &World, n: &str) -> bool {
    w.st.data.borrow()["scene"][&w.name][n]["editable"] == true
}
