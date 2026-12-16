use super::*;
pub(super) fn buttons(state: Rc<RefCell<Cutting>>, update: Rc<dyn Fn(bool)>) -> gtk::Box {
    let selection = row(6);
    for caption in ["Tout sélectionner", "Tout désélectionner", "Inverser"] {
        let button = gtk::Button::with_label(caption);
        let (state, u) = (state.clone(), update.clone());
        button.connect_clicked(move |_| {
            let mut s = state.borrow_mut();
            let keys = s
                .cells
                .iter()
                .filter(|c| !c.empty)
                .map(|c| (c.col, c.row))
                .collect::<Vec<_>>();
            for key in keys {
                match caption {
                    "Tout sélectionner" => {
                        s.excluded.remove(&key);
                    }
                    "Tout désélectionner" => {
                        s.excluded.insert(key);
                    }
                    _ => {
                        if !s.excluded.remove(&key) {
                            s.excluded.insert(key);
                        }
                    }
                }
            }
            drop(s);
            u(false);
        });
        selection.append(&button);
    }
    selection
}
