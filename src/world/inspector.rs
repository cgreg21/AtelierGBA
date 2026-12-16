use super::*;

pub(super) struct Inspector {
    pub root: gtk::Box,
    pub body: gtk::Box,
    pub search: gtk::SearchEntry,
    empty: gtk::Label,
    sections: RefCell<Vec<(String, gtk::Expander, gtk::Box)>>,
    /// Bandeaux de classe, comme Godot, avec les sections qu’ils regroupent.
    headers: RefCell<Vec<(gtk::Widget, Vec<gtk::Expander>)>>,
    folded: RefCell<HashSet<String>>,
    filtering: Cell<bool>,
}

fn search_text(widget: &gtk::Widget) -> String {
    let mut text = widget.tooltip_text().map_or(String::new(), |s| s.to_string());
    if let Some(label) = widget.downcast_ref::<gtk::Label>() {
        text.push_str(&label.text());
    }
    let mut child = widget.first_child();
    while let Some(w) = child {
        text.push(' ');
        text.push_str(&search_text(&w));
        child = w.next_sibling();
    }
    text.to_lowercase()
}

impl Inspector {
    pub fn new() -> Rc<Self> {
        let root = col(6);
        root.add_css_class("inspector");
        let search = gtk::SearchEntry::builder()
            .placeholder_text("Filtrer les propriétés…")
            .tooltip_text("Rechercher une propriété, son nom GBS ou une section")
            .build();
        let body = col(6);
        let empty = label("Aucune propriété trouvée", "hint");
        empty.set_visible(false);
        root.append(&search);
        root.append(&empty);
        root.append(&body);
        let panel = Rc::new(Self {
            root,
            body,
            search,
            empty,
            sections: RefCell::new(vec![]),
            headers: RefCell::new(vec![]),
            folded: RefCell::new(HashSet::new()),
            filtering: Cell::new(false),
        });
        let weak = Rc::downgrade(&panel);
        panel.search.connect_search_changed(move |_| {
            if let Some(panel) = weak.upgrade() {
                panel.filter();
            }
        });
        panel
    }

    pub fn clear(&self) {
        self.sections.borrow_mut().clear();
        self.headers.borrow_mut().clear();
        clear(&self.body);
    }

    pub fn section(self: &Rc<Self>, title: &str, content: &gtk::Box) {
        if content.first_child().is_none() {
            return;
        }
        let section = gtk::Expander::builder()
            .label(title)
            .expanded(!self.folded.borrow().contains(title))
            .child(content)
            .build();
        section.add_css_class("inspector-section");
        let weak = Rc::downgrade(self);
        let key = title.to_owned();
        section.connect_expanded_notify(move |s| {
            if let Some(panel) = weak.upgrade() {
                if !panel.filtering.get() && panel.search.text().trim().is_empty() {
                    if s.is_expanded() {
                        panel.folded.borrow_mut().remove(&key);
                    } else {
                        panel.folded.borrow_mut().insert(key.clone());
                    }
                }
            }
        });
        self.body.append(&section);
        self.sections
            .borrow_mut()
            .push((title.to_owned(), section, content.clone()));
    }

    /// Range les sections sous un bandeau par classe, de la classe du nœud jusqu’à
    /// Node, comme l’inspecteur de Godot. `class_of` donne la classe d’une section.
    pub fn group(&self, chain: &[&str], class_of: impl Fn(&str) -> &'static str) {
        let sections = self.sections.borrow();
        for (_, s, _) in sections.iter() {
            self.body.remove(s);
        }
        let mut headers = vec![];
        let mut order = vec![];
        for class in chain {
            let members: Vec<_> = sections.iter().filter(|(t, _, _)| class_of(t) == *class).collect();
            if members.is_empty() {
                continue;
            }
            let banner = row(6);
            banner.add_css_class("inspector-class");
            banner.append(&label(class, "strong"));
            self.body.append(&banner);
            for (_, s, _) in &members {
                self.body.append(s);
            }
            headers.push((banner.upcast(), members.iter().map(|m| m.1.clone()).collect()));
            order.extend(members.into_iter().cloned());
        }
        // Une section sans classe connue reste à la fin.
        for (t, s, c) in sections.iter() {
            if !order.iter().any(|o| o.0 == *t) {
                self.body.append(s);
                order.push((t.clone(), s.clone(), c.clone()));
            }
        }
        drop(sections);
        self.sections.replace(order);
        self.headers.replace(headers);
    }

    pub fn filter(&self) {
        self.filtering.set(true);
        let query = self.search.text().trim().to_lowercase();
        let mut found = false;
        for (title, section, content) in self.sections.borrow().iter() {
            let mut shown = false;
            let mut child = content.first_child();
            while let Some(w) = child {
                let haystack = format!("{} {}", title.to_lowercase(), search_text(&w));
                let visible = query.split_whitespace().all(|word| haystack.contains(word));
                w.set_visible(visible);
                shown |= visible;
                child = w.next_sibling();
            }
            section.set_visible(shown);
            section.set_expanded(if query.is_empty() {
                !self.folded.borrow().contains(title)
            } else {
                shown
            });
            found |= shown;
        }
        for (banner, members) in self.headers.borrow().iter() {
            banner.set_visible(members.iter().any(|s| s.is_visible()));
        }
        self.empty.set_visible(!found && !query.is_empty());
        self.filtering.set(false);
    }
}

impl World {
    pub(super) fn inspector_scenario(self: &Rc<Self>) {
        self.choose("Hero");
        let panel = &self.inspector;
        let section = |name: &str| {
            panel
                .sections
                .borrow()
                .iter()
                .find(|(n, _, _)| n == name)
                .map(|(_, e, b)| (e.clone(), b.clone()))
                .unwrap()
        };
        let numeric = |field: &str| {
            let (_, body) = section("Comportement");
            let mut child = body.first_child();
            while let Some(w) = child {
                if w.widget_name() == field {
                    let spin = w
                        .first_child()
                        .unwrap()
                        .next_sibling()
                        .unwrap()
                        .downcast::<gtk::SpinButton>()
                        .unwrap();
                    let reset = w.last_child().unwrap().downcast::<gtk::Button>().unwrap();
                    return (spin, reset);
                }
                child = w.next_sibling();
            }
            panic!("Propriété absente : {field}");
        };
        let original = self.st.data.borrow()["scene"][&self.name]["Hero"]["speed"].clone();
        let (spin, reset) = numeric("speed");
        spin.set_value(7.);
        assert_eq!(self.st.data.borrow()["scene"][&self.name]["Hero"]["speed"], 7);
        assert!(reset.is_sensitive());
        reset.emit_clicked();
        assert_eq!(self.st.data.borrow()["scene"][&self.name]["Hero"]["speed"], 2);
        assert!(!reset.is_sensitive());
        assert!(self.history.restore(false));
        assert_eq!(self.st.data.borrow()["scene"][&self.name]["Hero"]["speed"], 7);
        assert!(self.history.restore(false));
        assert_eq!(self.st.data.borrow()["scene"][&self.name]["Hero"]["speed"], original);
        self.refresh();
        section("Comportement").0.set_expanded(false);
        panel.search.set_text("SPEED");
        panel.filter();
        assert!(section("Comportement").0.is_expanded());
        assert!(!section("Transformation").0.is_visible());
        panel.search.set_text("introuvable");
        panel.filter();
        assert!(panel.empty.is_visible());
        panel.search.set_text("");
        panel.filter();
        assert!(!section("Comportement").0.is_expanded());
        self.refresh();
        assert!(!section("Comportement").0.is_expanded());
        self.choose("Garde");
        assert!(section("Instance · valeurs héritées").0.is_visible());
        self.choose("Hero");
        section("Comportement").0.set_expanded(true);
        self.st.show_panel(dock::INSPECT);
        if let Some(dock) = self.st.dock.get() {
            dock.editing_layout();
        }
        eprintln!(
            "inspecteur · modification, réinitialisation, annulation, recherche, repli et instance conformes"
        );
    }

    pub(super) fn number_property(
        self: &Rc<Self>,
        content: &gtk::Box,
        v: &Value,
        field: &'static str,
        title: &str,
        min: i64,
        max: i64,
        default: i64,
    ) {
        let line = row(6);
        line.add_css_class("property-row");
        line.set_widget_name(field);
        line.set_tooltip_text(Some(&format!("{title} · {field} · {min} à {max}")));
        let caption = label(title, "muted");
        caption.set_hexpand(true);
        line.append(&caption);
        let spin = gtk::SpinButton::with_range(min as f64, max as f64, 1.);
        spin.set_width_chars(4);
        spin.set_value(v[field].as_i64().unwrap_or(default) as f64);
        let locked = matches!(field, "x" | "y") && v["editor_locked"] == true;
        spin.set_sensitive(!locked);
        let reset = icon("edit-undo-symbolic", &format!("Rétablir {title} · {default}"));
        reset.set_sensitive(!locked && spin.value_as_int() as i64 != default);
        let w = self.clone();
        let button = reset.clone();
        spin.connect_value_changed(move |spin| {
            w.set(field, spin.value_as_int().into());
            button.set_sensitive(!locked && spin.value_as_int() as i64 != default);
        });
        let input = spin.clone();
        reset.connect_clicked(move |_| input.set_value(default as f64));
        line.append(&spin);
        line.append(&reset);
        content.append(&line);
    }
}
