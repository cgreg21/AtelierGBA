use super::*;

impl Studio {
    pub(crate) fn dirty(&self) {
        self.revision.set(self.revision.get().wrapping_add(1));
        let back = matches!(
            (self.data.try_borrow(), self.saved.try_borrow()),
            (Ok(d), Ok(s)) if *d == *s
        );
        if back && self.modified.get() {
            // Revenu à l’état enregistré : la copie de secours n’a plus d’objet.
            recovery::saved(std::path::Path::new("."));
        }
        if back == self.modified.get() && std::env::var_os("ATELIER_REFS_TEST").is_some() {
            eprintln!("modifié {}", !back);
        }
        self.modified.set(!back);
        self.badge.set_text(if back { "" } else { "●  Modifié" });
        plugins::modified();
        if let Some(p) = self.problems.get() {
            p.later();
        }
    }
    pub(crate) fn update_scripts(&self, changes: &refs::Changes) {
        for edit in changes {
            self.data.borrow_mut()["script"][&edit.name] = Value::from(edit.after.clone());
            if let Some(view) = self.scripts.borrow().get(&edit.name).and_then(|v| v.upgrade()) {
                let buf = view.buffer();
                let offset = buf.cursor_position();
                buf.set_text(&edit.after);
                buf.place_cursor(&buf.iter_at_offset(offset.min(buf.char_count())));
            }
        }
    }
    pub(crate) fn message(&self, text: &str) {
        self.jump.set_visible(false);
        if let Some((name, line)) = refs::diagnostic(text) {
            self.jump.set_label(&format!("Ouvrir {name}.gbs · ligne {line} ↗"));
            self.jump.set_visible(true);
        }
        self.output.buffer().set_text(text);
        self.status.set_text(text.lines().next().unwrap_or(""));
    }
    pub(crate) fn save(&self) -> bool {
        usages::tidy(&mut self.data.borrow_mut());
        match save(&self.data.borrow()) {
            Ok(()) => {
                *self.saved.borrow_mut() = self.data.borrow().clone();
                recovery::saved(std::path::Path::new("."));
                self.modified.set(false);
                self.badge.set_text("");
                self.status.set_text("Projet enregistré");
                plugins::emit("saved", serde_json::json!({}));
                true
            }
            Err(e) => {
                self.show_panel(dock::LOG);
                self.message(&e.to_string());
                false
            }
        }
    }
    pub(crate) fn lint(&self) {
        self.show_panel(dock::LOG);
        let result = code(&self.data.borrow());
        if std::env::var_os("ATELIER_REFS_TEST").is_some() {
            eprintln!("validation {}", result.is_ok());
        }
        match result {
            Ok(_) => self.message(&match script::save_usage(&self.data.borrow()) {
                Some(usage) => format!("Validation réussie · scènes et scripts attachés · sauvegarde {usage}"),
                None => "Validation réussie · scènes et scripts attachés".into(),
            }),
            Err(e) => self.message(&format!("Erreur · {e}")),
        }
        if let Some(panel) = self.problems.get() {
            panel.update(&self.data.borrow(), None);
            if panel.errors() > 0 {
                panel.show_problems();
            }
        }
    }
}
