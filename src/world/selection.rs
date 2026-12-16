use super::*;

impl World {
    pub(super) fn set(&self, key: &str, v: Value) {
        self.history.checkpoint();
        self.set_raw(key, v);
    }
    pub(super) fn set_raw(&self, key: &str, v: Value) {
        self.st.data.borrow_mut()["scene"][&self.name][&*self.selected.borrow()][key] = v;
        self.st.dirty();
        self.canvas.queue_draw();
    }
    pub(super) fn cache_links(&self, p: &Value) {
        let nodes = &p["scene"][&self.name];
        if self.revision.replace(self.st.revision.get()) != self.st.revision.get() {
            let flat = if nodes.as_object().unwrap().values().any(|v| v["instance"].is_string()) {
                instances::expand(&p, &self.name, false).ok()
            } else {
                None
            };
            self.linked.replace(flat);
        }
    }
    pub(super) fn center(&self, selected: Option<&str>) {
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
    /// Comme le bouton de Godot : crée `nom_du_nœud.gbs` (extends du type du nœud),
    /// l’attache et l’ouvre ; sur un nœud qui a déjà un script, l’en détache.
    pub(super) fn attach_script(self: &Rc<Self>) {
        let sel = self.selected.borrow().clone();
        let (kind, old, instance) = {
            let p = self.st.data.borrow();
            let v = &p["scene"][&self.name][&sel];
            (
                text(v, "type").to_owned(),
                text(v, "script").to_owned(),
                v["instance"].is_string(),
            )
        };
        if instance {
            self.st
                .status
                .set_text("Le script d’une instance se change dans sa scène source");
            return;
        }
        self.history.checkpoint();
        if !old.is_empty() {
            self.st.data.borrow_mut()["scene"][&self.name][&sel]["script"] = Value::from("");
            self.st.dirty();
            self.refresh();
            self.st.status.set_text(&format!("Script {old}.gbs détaché de {sel}"));
            return;
        }
        let base: String = sel
            .chars()
            .flat_map(char::to_lowercase)
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        let base = if base.starts_with(|c: char| c.is_ascii_lowercase()) {
            base
        } else {
            format!("n_{base}")
        };
        let name = {
            let p = self.st.data.borrow();
            let free = |n: &str| {
                crate::project::valid(n)
                    && p["scene"][n].is_null()
                    && crate::project::GROUPS.iter().all(|(g, _, _)| p[*g][n].is_null())
            };
            (1..100)
                .map(|i| {
                    if i == 1 {
                        base.chars().take(24).collect()
                    } else {
                        format!("{}{i}", base.chars().take(21).collect::<String>())
                    }
                })
                .find(|n: &String| free(n))
        };
        let Some(name) = name else {
            self.st.status.set_text("Aucun nom de script libre pour ce nœud");
            return;
        };
        {
            let mut p = self.st.data.borrow_mut();
            p["script"][&name] = Value::String(format!(
                "extends {kind}\n\nfunc _ready():\n    pass\n\nfunc _process(delta):\n    pass\n"
            ));
            p["scene"][&self.name][&sel]["script"] = Value::from(name.clone());
        }
        self.st.dirty();
        self.st.refresh();
        self.refresh();
        self.st.open("script", &name);
        self.st.status.set_text(&format!("Script {name}.gbs attaché à {sel}"));
    }
    /// Bandeaux de classe de l’inspecteur : chaque section sous la classe qui la
    /// définit, de la classe du nœud jusqu’à Node.
    pub(super) fn group_sections(&self, kind: &str) {
        let chain = crate::classes::chain(kind);
        let own = chain.first().copied().unwrap_or("Node");
        let transform = if crate::classes::inherits(kind, "Node2D") {
            "Node2D"
        } else if crate::classes::inherits(kind, "Control") {
            "Control"
        } else {
            "Node"
        };
        self.inspector.group(&chain, |title| match title {
            "Nœud" => "Node",
            "Visibilité" => "CanvasItem",
            "Transformation" => transform,
            _ => own,
        });
    }
    /// Centre du rectangle de caméra : la position de départ de l’écran GBA.
    pub(crate) fn camera(&self) -> (f64, f64) {
        (self.scroll.value(), self.vertical.value())
    }
    pub(super) fn choose(self: &Rc<Self>, n: &str) {
        self.others.borrow_mut().clear();
        self.inner.replace(None);
        self.selected.replace(n.to_owned());
        self.refresh();
    }
    pub(super) fn picker(
        self: &Rc<Self>,
        bar: &gtk::Box,
        title: &str,
        key: &'static str,
        items: Vec<String>,
        value: &str,
    ) {
        let line = row(6);
        let target = if bar.orientation() == Vertical {
            bar.append(&line);
            &line
        } else {
            bar
        };
        let caption = label(title, "muted");
        caption.set_hexpand(true);
        target.append(&caption);
        let pick = combo(items, value);
        pick.set_tooltip_text(Some(key));
        if key == "parent"
            && self.st.data.borrow()["scene"][&self.name][&*self.selected.borrow()]["editor_locked"] == true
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
        target.append(&pick);
    }
    pub(super) fn refresh(self: &Rc<Self>) {
        self.refresh_props();
        self.refresh_node_dock();
        let script = {
            let p = self.st.data.borrow();
            text(&p["scene"][&self.name][&*self.selected.borrow()], "script").to_owned()
        };
        self.attach.set_tooltip_text(Some(&if script.is_empty() {
            "Attacher un nouveau script au nœud".to_owned()
        } else {
            format!("Détacher le script {script}.gbs · le fichier reste dans le projet")
        }));
        self.attach.set_icon_name(if script.is_empty() {
            "document-new-symbolic"
        } else {
            "edit-clear-symbolic"
        });
        self.st
            .focus
            .replace((self.name.clone(), self.selected.borrow().clone()));
        self.animation_panel();
    }
}
