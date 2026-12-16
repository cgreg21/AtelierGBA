use super::*;
impl World {
    pub(in crate::world) fn inheritance_scenario(self: &Rc<Self>) {
        fn find(w: &gtk::Widget, name: &str) -> Option<gtk::Widget> {
            if w.widget_name() == name {
                return Some(w.clone());
            }
            let mut child = w.first_child();
            while let Some(w) = child {
                if let Some(found) = find(&w, name) {
                    return Some(found);
                }
                child = w.next_sibling();
            }
            None
        }
        self.choose("Garde");
        self.inner.replace(Some(("Garde".into(), "Horloge".into())));
        self.refresh();
        let line = find(self.props.upcast_ref(), "frames").unwrap();
        let spin = line
            .first_child()
            .unwrap()
            .next_sibling()
            .unwrap()
            .downcast::<gtk::SpinButton>()
            .unwrap();
        assert_eq!(spin.value_as_int(), 6);
        spin.set_value(9.);
        assert_eq!(
            self.st.data.borrow()["scene"][&self.name]["Garde"]["inner"]["Horloge"]["frames"],
            9
        );
        let line = find(self.props.upcast_ref(), "frames").unwrap();
        line.last_child()
            .unwrap()
            .downcast::<gtk::Button>()
            .unwrap()
            .emit_clicked();
        let line = find(self.props.upcast_ref(), "frames").unwrap();
        assert_eq!(
            line.first_child()
                .unwrap()
                .next_sibling()
                .unwrap()
                .downcast::<gtk::SpinButton>()
                .unwrap()
                .value_as_int(),
            8
        );
        assert!(self.history.restore(false));
        assert!(self.history.restore(false));
        self.refresh();
        self.inner_export("Garde", "Horloge", "attente", Some(9.into()));
        assert_eq!(
            self.st.data.borrow()["scene"][&self.name]["Garde"]["inner"]["Horloge"]["exports"]["attente"],
            9
        );
        assert!(self.history.restore(false));
        self.set_inner("Garde", "Message", "text", Some("ESSAI".into()));
        let local = instances::make_local(&self.st.data.borrow(), &self.name, "Garde").unwrap();
        assert_eq!(local["Message"]["text"], "ESSAI");
        assert!(local["Garde"]["instance"].is_null());
        assert!(self.history.restore(false));
        self.refresh();
        assert!(self.st.save());
        if let Some(dock) = self.st.dock.get() {
            dock.editing_layout();
        }
        eprintln!("héritage · inspecteur, surcharge, retour à la base, annulation et copie locale conformes");
    }
}
