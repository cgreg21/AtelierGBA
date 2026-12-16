use super::*;

impl World {
    pub(super) fn node_actions(self: &Rc<Self>, line: &gtk::Box, n: &str, v: &Value) {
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
    pub(super) fn move_branch(self: &Rc<Self>, src: &str, target: &str, place: Place) {
        let data = self.st.data.borrow();
        let old = &data["scene"][&self.name];
        let result = hierarchy::move_branch(old, src, target, place);
        if result.as_ref().is_ok_and(|new| new == old && order(new) == order(old)) {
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
    pub(super) fn clear_drop(&self) {
        let mut next = self.tree.first_child();
        while let Some(row) = next {
            for class in ["drop-before", "drop-child", "drop-after"] {
                row.remove_css_class(class);
            }
            next = row.next_sibling();
        }
    }
    pub(super) fn branch_drag(self: &Rc<Self>, button: &gtk::Button, src: &str) {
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
                b.compute_point(&w.tree, &gtk::graphene::Point::new((x + dx) as f32, (y + dy) as f32))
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
                glib::timeout_add_local_once(Duration::from_millis(1), move || a.move_branch(&n, &target, place));
            }
        });

        button.add_controller(gesture);
    }
}
