use super::*;

impl Studio {
    pub(crate) fn refresh(self: &Rc<Self>) {
        while let Some(c) = self.tree.first_child() {
            self.tree.remove(&c)
        }
        let query = self.search.text().to_string();
        let searching = !query.trim().is_empty();
        let unused = usages::unused(&self.data.borrow());
        if self.by_folder.get() {
            return self.refresh_folders(&query, &unused);
        }
        let mut shown = 0;
        for (k, title, _) in std::iter::once(("scene", "Scènes", "scene")).chain(GROUPS) {
            if self.hidden_kinds.borrow().contains(k) {
                continue;
            }
            let mut groups = usages::grouped(&self.data.borrow(), k, &query);
            for names in groups.values_mut() {
                self.arrange(k, names, &unused);
            }
            groups.retain(|_, v| !v.is_empty());
            let searching = searching || self.unused_only.get();
            let total: usize = groups.values().map(Vec::len).sum();
            shown += total;
            if searching && total == 0 {
                continue;
            }
            let open = searching || !self.folded.borrow().contains(k);
            let head = row(2);
            let fold = gtk::ToggleButton::with_label(&format!(
                "{}   {title}{}",
                if open { "⌄" } else { "›" },
                if searching {
                    format!("  ·  {total}")
                } else {
                    String::new()
                }
            ));
            fold.set_active(open);
            fold.set_hexpand(true);
            fold.set_halign(gtk::Align::Start);
            let add = gtk::MenuButton::builder()
                .icon_name("list-add-symbolic")
                .tooltip_text(format!("Ajouter · {title}"))
                .build();
            head.append(&fold);
            if k == "sprite" {
                let sheet = icon(
                    "insert-image-symbolic",
                    "Importer une planche PNG · découper une grille en sprites",
                );
                let st = self.clone();
                sheet.connect_clicked(move |b| resources::import_sheet(&st, b));
                head.append(&sheet);
                let packages = icon(
                    "folder-download-symbolic",
                    "Paquets de ressources · fichier local ou dépôt GitHub",
                );
                let st = self.clone();
                packages.connect_clicked(move |b| packages::choose(&st, b));
                head.append(&packages);
            }
            head.append(&add);
            self.tree.append(&head);
            {
                let st = self.clone();
                fold.connect_toggled(move |_| {
                    if !st.folded.borrow_mut().remove(k) {
                        st.folded.borrow_mut().insert(k.to_owned());
                    }
                    st.refresh_later();
                });
            }
            let pop = gtk::Popover::new();
            add.set_popover(Some(&pop));
            let entry = gtk::Entry::builder().placeholder_text("Nom puis Entrée").build();
            pop.set_child(Some(&entry));
            let pop = pop.downgrade();

            let st = self.clone();
            entry.connect_activate(move |e| {
                let name = e.text().trim().to_owned();
                if reserved(k, &name) {
                    e.set_text("");
                    e.set_placeholder_text(Some("Mot réservé du C++ · autre nom"));
                    return;
                }
                if !valid(&name)
                    || !st.data.borrow()["scene"][&name].is_null()
                    || GROUPS.iter().any(|(g, _, _)| !st.data.borrow()[*g][&name].is_null())
                {
                    e.set_text("");
                    e.set_placeholder_text(Some("Nom invalide ou utilisé"));
                    return;
                }
                st.data.borrow_mut()[k][&name] = match k {
                    "scene" => scene::empty(),
                    "script" => Value::String(
                        "extends Node2D\n\nfunc _ready():\n    pass\n\nfunc _process(delta):\n    pass\n".into(),
                    ),
                    "sprite" => sprites::value(&sprites::Image::blank(16, 16)),
                    "son" => Value::from(vec![0; 8]),
                    _ => crate::module::value(&crate::module::new_song()),
                };
                if let Some(pop) = pop.upgrade() {
                    pop.popdown();
                }
                st.dirty();
                st.refresh();
                st.open(k, &name);
            });
            if !open {
                continue;
            }
            let items = col(0);
            self.tree.append(&items);
            let all_folders = usages::folders(&self.data.borrow(), k);
            let folded = self.folded.borrow().clone();
            let hidden = |path: &str, inclusive: bool| {
                !searching && {
                    let parts: Vec<&str> = path.split('/').collect();
                    let last = if inclusive { parts.len() } else { parts.len() - 1 };
                    (1..=last).any(|d| folded.contains(&format!("{k}:{}", parts[..d].join("/"))))
                }
            };
            for f in std::iter::once(String::new()).chain(all_folders) {
                let depth = if f.is_empty() { 0 } else { f.split('/').count() };
                if !f.is_empty() {
                    let count: usize = groups
                        .iter()
                        .filter(|(g, _)| *g == &f || g.starts_with(&format!("{f}/")))
                        .map(|(_, v)| v.len())
                        .sum();
                    if count == 0 || hidden(&f, false) {
                        continue;
                    }
                    items.append(&self.folder_row(k, &f, depth, count, hidden(&f, true)));
                }
                if !f.is_empty() && hidden(&f, true) {
                    continue;
                }
                for n in groups.get(&f).into_iter().flatten() {
                    items.append(&self.file_row(k, n, depth, unused.contains(&(k.to_owned(), n.clone()))));
                }
            }
        }
        if searching && shown == 0 {
            self.tree.append(&label("   Aucune ressource ne correspond", "muted"));
        }
    }
    /// Reconstruit le panneau Projet après le signal en cours.
    /// Filtre « inutilisées » et tri choisi, appliqués aux noms d’un dossier.
    pub(crate) fn arrange(
        &self,
        k: &str,
        names: &mut Vec<String>,
        unused: &std::collections::BTreeSet<(String, String)>,
    ) {
        if self.unused_only.get() {
            names.retain(|n| unused.contains(&(k.to_owned(), n.clone())));
        }
        match self.order.get() {
            1 => names.sort(),
            2 => {
                names.sort();
                names.reverse()
            }
            _ => (),
        }
    }
    /// Vue par dossier, comme le Système de fichiers de Godot : chaque dossier
    /// montre ses sous-dossiers puis ses fichiers, tous genres mêlés.
    pub(crate) fn refresh_folders(
        self: &Rc<Self>,
        query: &str,
        unused: &std::collections::BTreeSet<(String, String)>,
    ) {
        let searching = !query.trim().is_empty() || self.unused_only.get();
        // dossier → [(genre, nom)]
        let mut files: std::collections::BTreeMap<String, Vec<(&'static str, String)>> = Default::default();
        for (k, _, _) in std::iter::once(("scene", "Scènes", "scene")).chain(GROUPS) {
            if self.hidden_kinds.borrow().contains(k) {
                continue;
            }
            for (f, mut names) in usages::grouped(&self.data.borrow(), k, query) {
                self.arrange(k, &mut names, unused);
                files.entry(f).or_default().extend(names.into_iter().map(|n| (k, n)));
            }
        }
        files.retain(|_, v| !v.is_empty());
        if self.order.get() != 0 {
            for v in files.values_mut() {
                v.sort_by(|a, b| a.1.cmp(&b.1));
                if self.order.get() == 2 {
                    v.reverse();
                }
            }
        }
        // Tous les dossiers ancêtres d’un dossier non vide.
        let mut dirs = std::collections::BTreeSet::new();
        for f in files.keys().filter(|f| !f.is_empty()) {
            let parts: Vec<&str> = f.split('/').collect();
            for d in 1..=parts.len() {
                dirs.insert(parts[..d].join("/"));
            }
        }
        let count = |d: &str| -> usize {
            files
                .iter()
                .filter(|(f, _)| *f == d || f.starts_with(&format!("{d}/")))
                .map(|(_, v)| v.len())
                .sum()
        };
        let mut children: Vec<&String> = dirs.iter().filter(|d| !d.contains('/')).collect();
        if self.order.get() == 2 {
            children.reverse();
        }
        let mut stack: Vec<(String, usize)> = vec![];
        for d in children.into_iter().rev() {
            stack.push((d.clone(), 1));
        }
        let mut lines = 0;
        // Dossiers d’abord, en profondeur, puis les fichiers de la racine.
        while let Some((d, depth)) = stack.pop() {
            let closed = !searching && self.folded.borrow().contains(&format!("dir:{d}"));
            self.tree.append(&self.dir_row(&d, depth, count(&d), closed));
            lines += 1;
            if closed {
                continue;
            }
            let mut subs: Vec<&String> = dirs
                .iter()
                .filter(|x| x.rsplit_once('/').is_some_and(|(p, _)| p == d))
                .collect();
            if self.order.get() == 2 {
                subs.reverse();
            }
            let files_here = files.get(&d).cloned().unwrap_or_default();
            // Les fichiers passent après les sous-dossiers : on les empile en premier.
            for (k, n) in files_here.into_iter().rev() {
                stack.push((format!("\u{0}{k}\u{0}{n}"), depth));
            }
            for s in subs.into_iter().rev() {
                stack.push((s.clone(), depth + 1));
            }
            // Les entrées fichier sont dépilées et dessinées ci-dessous.
            while let Some((e, dep)) = stack.last().cloned() {
                let Some(rest) = e.strip_prefix('\u{0}') else { break };
                stack.pop();
                let (k, n) = rest.split_once('\u{0}').unwrap();
                let k = GROUPS.iter().map(|g| g.0).chain(["scene"]).find(|x| *x == k).unwrap();
                self.tree
                    .append(&self.file_row(k, n, dep, unused.contains(&(k.to_owned(), n.to_owned()))));
                lines += 1;
            }
        }
        for (k, n) in files.get("").cloned().unwrap_or_default() {
            self.tree
                .append(&self.file_row(k, &n, 0, unused.contains(&(k.to_owned(), n.clone()))));
            lines += 1;
        }
        if lines == 0 {
            self.tree.append(&label("   Aucune ressource ne correspond", "muted"));
        }
    }
}
