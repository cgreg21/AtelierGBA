//! Scènes héritées de Godot : enfants modifiables d’une instance, « Rendre local »,
//! nouvelle scène héritée, et surcharges marquées dans l’inspecteur.
use super::*;

fn mark(caption: &str, overridden: bool) -> gtk::Label {
    // Comme Godot : une valeur surchargée est signalée et peut être rétablie.
    let l = label(
        &if overridden {
            format!("● {caption}")
        } else {
            caption.to_owned()
        },
        if overridden { "strong" } else { "muted" },
    );
    if overridden {
        l.set_tooltip_text(Some("Valeur surchargée dans cette scène"));
    }
    l.set_hexpand(true);
    l.set_xalign(0.);
    l
}

impl World {
    /// Lignes de l’arbre pour les enfants d’une instance aux enfants modifiables.
    pub(super) fn inner_rows(self: &Rc<Self>, nodes: &Value, inst: &str, depth: usize) {
        if nodes[inst]["editable"] != true || self.folded.borrow().contains(inst) {
            return;
        }
        let linked = self.linked.borrow();
        let Some(flat) = linked.as_ref() else { return };
        let current = self.inner.borrow().clone();
        for id in order(&flat.nodes).unwrap_or_default() {
            let Some((owner, src)) = flat.sources.get(&id) else {
                continue;
            };
            if owner != inst {
                continue;
            }
            let v = &flat.nodes[&id];
            let extra = ancestors(&flat.nodes, &id)
                .len()
                .saturating_sub(ancestors(&flat.nodes, inst).len() + 1);
            let b = gtk::Button::new();
            b.set_has_frame(false);
            let r = row(6);
            r.append(&label("◦", "scene"));
            let title = label(src, "filename");
            title.set_ellipsize(gtk::pango::EllipsizeMode::End);
            r.append(&title);
            r.append(&grow());
            let overrides = nodes[inst]["inner"][src].as_object().map_or(0, |m| m.len());
            if overrides > 0 {
                r.append(&label("●", "strong"));
            }
            b.set_child(Some(&r));
            b.set_opacity(if v["visible"] == true { 0.8 } else { 0.45 });
            b.set_tooltip_text(Some(&format!(
                "{src} · {} · enfant de l’instance {inst}{}",
                text(v, "type"),
                if overrides > 0 {
                    format!(" · {overrides} valeur(s) surchargée(s)")
                } else {
                    String::new()
                }
            )));
            b.set_hexpand(true);
            if current.as_ref().is_some_and(|(i, s)| i == inst && s == src) {
                b.add_css_class("selected");
            }
            let line = row(0);
            line.set_margin_start(2 + (depth + 1 + extra) as i32 * 12);
            b.set_margin_start(20);
            let w = self.clone();
            let (i, s) = (inst.to_owned(), src.clone());
            b.connect_clicked(move |_| {
                w.choose(&i);
                w.inner.replace(Some((i.clone(), s.clone())));
                w.refresh();
            });
            line.append(&b);
            self.tree.append(&line);
        }
    }

    fn set_inner(self: &Rc<Self>, inst: &str, src: &str, key: &str, value: Option<Value>) {
        let result = instances::with_inner(&self.st.data.borrow(), &self.name, inst, src, key, value);
        match result {
            Ok(next) => {
                if next == self.st.data.borrow()["scene"][&self.name] {
                    return;
                }
                self.history.checkpoint();
                self.st.data.borrow_mut()["scene"][&self.name] = next;
                self.st.dirty();
                self.refresh();
            }
            Err(error) => self.st.status.set_text(&error),
        }
    }

    /// Inspecteur d’un enfant d’instance : ses valeurs, surchargeables ici.
    pub(super) fn inner_inspector(self: &Rc<Self>, p: &Value, nodes: &Value, inst: &str, src: &str) {
        let source = text(&nodes[inst], "instance").to_owned();
        let resolved = match instances::inherited_nodes(p, &source) {
            Ok(nodes) => nodes,
            Err(error) => {
                self.props.append(&hint_label(&error));
                return;
            }
        };
        let base = resolved[src].clone();
        if base.is_null() {
            self.props
                .append(&hint_label("Cet enfant n’existe plus dans la scène source."));
            return;
        }
        let local = nodes[inst]["inner"][src].clone();
        let kind = text(&base, "type").to_owned();
        let heading = row(6);
        let title = label(src, "strong");
        title.set_hexpand(true);
        heading.append(&title);
        heading.append(&label(&kind, "scene"));
        self.props.append(&heading);
        let note = label(&format!("Enfant de l’instance {inst} · scène {source}"), "muted");
        note.set_xalign(0.);
        self.props.append(&note);
        let open = gtk::Button::with_label(&format!("↗ Modifier {src} dans {source}.scene"));
        let st = self.st.clone();
        let s = source.clone();
        open.connect_clicked(move |_| st.open("scene", &s));
        self.props.append(&open);
        let content = col(4);
        let keys = instances::inner_numbers(&base);
        for (key, caption, min, max, default) in keys {
            let line = row(6);
            line.set_widget_name(key);
            line.add_css_class("property-row");
            let overridden = !local[key].is_null();
            line.append(&mark(caption, overridden));
            let inherited = base[key].as_i64().unwrap_or(default);
            let spin = gtk::SpinButton::with_range(min as f64, max as f64, 1.);
            spin.set_width_chars(4);
            spin.set_value(local[key].as_i64().unwrap_or(inherited) as f64);
            let w = self.clone();
            let (i, s) = (inst.to_owned(), src.to_owned());
            spin.connect_value_changed(move |spin| {
                let v = spin.value_as_int() as i64;
                w.set_inner(&i, &s, key, (v != inherited).then(|| v.into()));
            });
            line.append(&spin);
            let reset = icon(
                "edit-undo-symbolic",
                &format!("Rétablir la valeur de {source} · {inherited}"),
            );
            reset.set_sensitive(overridden);
            let w = self.clone();
            let (i, s) = (inst.to_owned(), src.to_owned());
            reset.connect_clicked(move |_| w.set_inner(&i, &s, key, None));
            line.append(&reset);
            content.append(&line);
        }
        let flags = instances::inner_flags(&base);
        for (key, caption) in flags {
            let line = row(6);
            let inherited = base[key] == true;
            let overridden = !local[key].is_null();
            let check = gtk::CheckButton::with_label(&if overridden {
                format!("● {caption}")
            } else {
                caption.to_owned()
            });
            check.set_active(local[key].as_bool().unwrap_or(inherited));
            check.set_hexpand(true);
            let w = self.clone();
            let (i, s) = (inst.to_owned(), src.to_owned());
            check.connect_toggled(move |b| {
                let v = b.is_active();
                w.set_inner(&i, &s, key, (v != inherited).then(|| v.into()));
            });
            line.append(&check);
            let reset = icon("edit-undo-symbolic", &format!("Rétablir la valeur de {source}"));
            reset.set_sensitive(overridden);
            let w = self.clone();
            let (i, s) = (inst.to_owned(), src.to_owned());
            reset.connect_clicked(move |_| w.set_inner(&i, &s, key, None));
            line.append(&reset);
            content.append(&line);
        }
        self.inspector.section("Enfant d’instance · valeurs héritées", &content);
        self.inner_resources(p, &base, &local, inst, src);
        let rest = hint_label("Les surcharges suivent la scène de base jusqu’à ce que vous les modifiiez ici. La flèche retire uniquement la surcharge locale. La structure et les animations se modifient dans la source ou après « Rendre local ».");
        let other = col(4);
        other.append(&rest);
        self.inspector.section("Nœud", &other);
    }

    fn inner_reset(self: &Rc<Self>, inst: &str, src: &str, key: &str, overridden: bool) -> gtk::Button {
        let reset = icon("edit-undo-symbolic", "Rétablir la valeur de la scène source");
        reset.set_sensitive(overridden);
        let (w, i, s, k) = (self.clone(), inst.to_owned(), src.to_owned(), key.to_owned());
        reset.connect_clicked(move |_| w.set_inner(&i, &s, &k, None));
        reset
    }

    fn inner_export(self: &Rc<Self>, inst: &str, src: &str, field: &str, value: Option<Value>) {
        let mut values = self.st.data.borrow()["scene"][&self.name][inst]["inner"][src]["exports"]
            .as_object()
            .cloned()
            .unwrap_or_default();
        match value {
            Some(v) => {
                values.insert(field.to_owned(), v);
            }
            None => {
                values.shift_remove(field);
            }
        }
        self.set_inner(
            inst,
            src,
            "exports",
            (!values.is_empty()).then_some(Value::Object(values)),
        );
    }

    /// Ligne « Enfants modifiables · Rendre local » et surcharges marquées.
    pub(super) fn instance_tools(self: &Rc<Self>, v: &Value, content: &gtk::Box) {
        let inst = self.selected.borrow().clone();
        let editable = gtk::CheckButton::with_label("Enfants modifiables");
        editable.set_active(v["editable"] == true);
        editable.set_tooltip_text(Some("Montrer les enfants de l’instance dans l’arbre et surcharger leurs propriétés, ressources et variables de script"));
        let w = self.clone();
        let i = inst.clone();
        editable.connect_toggled(move |_| w.toggle_editable(&i));
        content.append(&editable);
        let count: usize = v["inner"]
            .as_object()
            .map_or(0, |m| m.values().map(|o| o.as_object().map_or(0, |o| o.len())).sum());
        let line = row(6);
        let local = gtk::Button::with_label("Rendre local");
        local.set_tooltip_text(Some(
            "Remplacer l’instance par une copie de ses nœuds, modifiable dans cette scène",
        ));
        let w = self.clone();
        let i = inst.clone();
        local.connect_clicked(move |_| w.make_local(&i));
        line.append(&local);
        if count > 0 {
            let reset = gtk::Button::with_label(&format!("Rétablir les enfants · {count}"));
            reset.set_tooltip_text(Some("Retirer toutes les surcharges des enfants de l’instance"));
            let w = self.clone();
            reset.connect_clicked(move |_| {
                w.history.checkpoint();
                if let Some(m) = w.st.data.borrow_mut()["scene"][&w.name][&*w.selected.borrow()].as_object_mut() {
                    m.shift_remove("inner");
                }
                w.st.dirty();
                w.refresh();
            });
            line.append(&reset);
        }
        content.append(&line);
    }
}

fn hint_label(text: &str) -> gtk::Label {
    let l = label(text, "muted");
    l.set_wrap(true);
    l.set_xalign(0.);
    l
}

/// « Nouvelle scène héritée… » du menu d’une scène dans le Système de fichiers.
pub fn new_inherited(st: &Rc<crate::Studio>, base: &str, from: &gtk::Widget) {
    let Some(parent) = from.root().and_downcast::<gtk::Window>() else {
        return;
    };
    let window = gtk::Window::builder()
        .title("Nouvelle scène héritée")
        .modal(true)
        .transient_for(&parent)
        .default_width(380)
        .build();
    let body = col(10);
    body.set_margin_start(16);
    body.set_margin_end(16);
    body.set_margin_top(16);
    body.set_margin_bottom(16);
    body.append(&label(&format!("Hériter de {base}.scene"), "strong"));
    body.append(&hint_label("La racine de la nouvelle scène est une instance de la base, enfants modifiables : ajoutez des nœuds, surchargez leurs propriétés, ressources et variables de script. Les changements de la base s’y retrouvent."));
    let entry = gtk::Entry::builder().text(format!("{base}_2")).max_length(24).build();
    body.append(&entry);
    let message = label("", "error");
    message.set_wrap(true);
    message.set_xalign(0.);
    body.append(&message);
    let buttons = row(8);
    buttons.append(&grow());
    let cancel = gtk::Button::with_label("Annuler");
    let ok = gtk::Button::with_label("Créer et ouvrir");
    ok.add_css_class("suggested-action");
    buttons.append(&cancel);
    buttons.append(&ok);
    body.append(&buttons);
    window.set_child(Some(&body));
    let win = window.downgrade();
    cancel.connect_clicked(move |_| {
        if let Some(w) = win.upgrade() {
            w.close()
        }
    });
    let st = st.clone();
    let base = base.to_owned();
    let win = window.downgrade();
    let e = entry.clone();
    let go = Rc::new(move || {
        let name = e.text().trim().to_owned();
        let result = instances::inherit(&st.data.borrow(), &base, &name);
        match result {
            Err(err) => message.set_text(&err),
            Ok(nodes) => {
                st.data.borrow_mut()["scene"][&name] = nodes;
                st.dirty();
                st.refresh();
                st.open("scene", &name);
                st.status.set_text(&format!("{name}.scene hérite de {base}.scene"));
                if let Some(w) = win.upgrade() {
                    w.close();
                }
            }
        }
    });
    let g = go.clone();
    ok.connect_clicked(move |_| g());
    entry.connect_activate(move |_| go());
    window.present();
    entry.grab_focus();
}

mod properties;

mod scenario;
