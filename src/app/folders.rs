use super::*;

impl Studio {
    /// Dossier de la vue par dossier : clic pour replier, clic droit pour renommer
    /// ou dissoudre, pour tous les genres à la fois.
    pub(crate) fn dir_row(self: &Rc<Self>, path: &str, depth: usize, count: usize, closed: bool) -> gtk::Button {
        let leaf = path.rsplit('/').next().unwrap_or(path);
        let b = gtk::Button::with_label(&format!("{}  ▤  {leaf}  ·  {count}", if closed { "›" } else { "⌄" }));
        b.set_has_frame(false);
        b.set_halign(gtk::Align::Start);
        b.add_css_class("folder");
        b.set_margin_start(6 + 14 * (depth as i32 - 1));
        b.set_tooltip_text(Some(&format!(
            "Dossier {path} · clic droit pour le renommer ou le dissoudre"
        )));
        let key = format!("dir:{path}");
        let st = self.clone();
        b.connect_clicked(move |_| {
            if !st.folded.borrow_mut().remove(&key) {
                st.folded.borrow_mut().insert(key.clone());
            }
            st.refresh_later();
        });
        let st = self.clone();
        let from = path.to_owned();
        secondary_click(&b, move |button| {
            let pop = transient_popover(button);
            let body = col(4);
            for m in [&body] {
                m.set_margin_top(6);
                m.set_margin_bottom(6);
                m.set_margin_start(6);
                m.set_margin_end(6);
            }
            body.append(&label(&format!("Dossier {from}"), "strong"));
            let entry = gtk::Entry::builder().text(from.as_str()).build();
            entry.set_tooltip_text(Some("Nouveau chemin puis Entrée · « / » sépare les sous-dossiers"));
            body.append(&entry);
            let dissolve = gtk::Button::with_label("Dissoudre · contenu vers le dossier parent");
            body.append(&dissolve);
            pop.set_child(Some(&body));
            let apply = {
                let (st, from, pop) = (st.clone(), from.clone(), pop.clone());
                move |to: &str| {
                    let mut moved = 0;
                    let mut data = st.data.borrow().clone();
                    for (k, _, _) in std::iter::once(("scene", "", "")).chain(GROUPS) {
                        match usages::rename_folder(&mut data, k, &from, to) {
                            Ok(n) => moved += n,
                            Err(e) => return st.status.set_text(&e),
                        }
                    }
                    *st.data.borrow_mut() = data;
                    st.status.set_text(&format!("{moved} ressource(s) déplacée(s)"));
                    st.dirty();
                    pop.popdown();
                    st.refresh_later();
                }
            };
            let a = apply.clone();
            entry.connect_activate(move |e| {
                let to = e.text();
                if to.trim().is_empty() {
                    e.set_placeholder_text(Some("Nom requis · ou Dissoudre"));
                } else {
                    a(to.as_str())
                }
            });
            dissolve.connect_clicked(move |_| apply(""));
            pop.popup();
        });
        b
    }
    pub(crate) fn refresh_later(self: &Rc<Self>) {
        let st = self.clone();
        glib::idle_add_local_once(move || st.refresh());
    }
    pub(crate) fn folder_row(
        self: &Rc<Self>,
        k: &'static str,
        path: &str,
        depth: usize,
        count: usize,
        closed: bool,
    ) -> gtk::Button {
        let leaf = path.rsplit('/').next().unwrap_or(path);
        let b = gtk::Button::with_label(&format!("{}  ▤  {leaf}  ·  {count}", if closed { "›" } else { "⌄" }));
        b.set_has_frame(false);
        b.set_halign(gtk::Align::Start);
        b.add_css_class("folder");
        b.set_margin_start(6 + 14 * (depth as i32 - 1));
        b.set_tooltip_text(Some(&format!(
            "Dossier {path} · clic droit pour le renommer ou le dissoudre"
        )));
        let key = format!("{k}:{path}");
        let st = self.clone();
        b.connect_clicked(move |_| {
            if !st.folded.borrow_mut().remove(&key) {
                st.folded.borrow_mut().insert(key.clone());
            }
            st.refresh_later();
        });
        let st = self.clone();
        let from = path.to_owned();
        let menu = move |button: &gtk::Button| {
            let pop = transient_popover(button);
            let body = col(4);
            body.set_margin_top(6);
            body.set_margin_bottom(6);
            body.set_margin_start(6);
            body.set_margin_end(6);
            body.append(&label(&format!("Dossier {from}"), "strong"));
            let entry = gtk::Entry::builder().text(from.as_str()).build();
            entry.set_tooltip_text(Some("Nouveau chemin puis Entrée · « / » sépare les sous-dossiers"));
            body.append(&entry);
            let dissolve = gtk::Button::with_label("Dissoudre · contenu vers le dossier parent");
            body.append(&dissolve);
            pop.set_child(Some(&body));
            let apply = {
                let st = st.clone();
                let from = from.clone();
                let pop = pop.clone();
                move |to: &str| {
                    let result = usages::rename_folder(&mut st.data.borrow_mut(), k, &from, to);
                    match result {
                        Ok(n) => {
                            st.status.set_text(&format!("{n} ressource(s) déplacée(s)"));
                            st.dirty();
                            pop.popdown();
                            st.refresh_later();
                        }
                        Err(e) => st.status.set_text(&e),
                    }
                }
            };
            let a = apply.clone();
            entry.connect_activate(move |e| {
                let to = e.text();
                if to.trim().is_empty() {
                    e.set_placeholder_text(Some("Nom requis · ou Dissoudre"));
                } else {
                    a(to.as_str())
                }
            });
            dissolve.connect_clicked(move |_| apply(""));
            pop.popup();
        };
        secondary_click(&b, menu);
        b
    }
}
