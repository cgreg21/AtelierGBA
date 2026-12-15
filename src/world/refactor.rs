use super::*;

fn preview(changes: &refs::Changes) -> String {
    let mut lines = vec![];
    for c in changes {
        for (i, (a, b)) in c.before.lines().zip(c.after.lines()).enumerate() {
            if a != b {
                lines.push(format!(
                    "{}.gbs · ligne {}\n− {}\n+ {}",
                    c.name,
                    i + 1,
                    a.trim(),
                    b.trim()
                ));
            }
        }
    }
    if lines.is_empty() {
        "Aucune référence à modifier dans les scripts attachés.".into()
    } else {
        lines.join("\n\n")
    }
}
impl World {
    pub(super) fn revise(self: &Rc<Self>, name: &str, replacement: Option<Value>, delete: bool) {
        let Some(window) = self.tree.root().and_downcast::<gtk::Window>() else {
            return;
        };
        let dialog = gtk::Dialog::builder()
            .transient_for(&window)
            .modal(true)
            .destroy_with_parent(true)
            .default_width(510)
            .default_height(300)
            .build();
        let rename = replacement.is_none();
        let verb = if rename {
            "Renommer"
        } else if delete {
            "Supprimer"
        } else {
            "Déplacer"
        };
        dialog.set_title(Some(&format!("{verb} · {name}")));
        dialog.add_button("Annuler", gtk::ResponseType::Cancel);
        let apply = dialog.add_button(verb, gtk::ResponseType::Accept);
        let area = dialog.content_area();
        area.set_spacing(10);
        area.set_margin_start(16);
        area.set_margin_end(16);
        area.set_margin_top(12);
        area.set_margin_bottom(12);
        let entry = gtk::Entry::builder().text(name).max_length(24).build();
        if rename {
            area.append(&entry);
        }
        let report = label("", "filename");
        report.set_wrap(true);
        report.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        report.set_selectable(true);
        report.set_yalign(0.);
        area.append(
            &gtk::ScrolledWindow::builder()
                .hscrollbar_policy(gtk::PolicyType::Never)
                .vexpand(true)
                .child(&report)
                .build(),
        );
        let w = self.clone();
        let old = name.to_owned();
        let calculate = Rc::new(
            move |new: &str| -> Result<(Value, refs::Changes, String), String> {
                let data = w.st.data.borrow();
                let nodes = &data["scene"][&w.name];
                let next = match &replacement {
                    Some(v) => v.clone(),
                    None => refs::rename(nodes, &old, new)?,
                };
                let edits =
                    refs::plan(&data, &w.name, &next, rename.then_some((old.as_str(), new)))?;
                let active = if delete {
                    text(&nodes[&old], "parent")
                } else if rename {
                    new
                } else {
                    &old
                };
                Ok((next, edits, active.to_string()))
            },
        );
        let check = calculate.clone();
        let update = move |e: &gtk::Entry| match check(e.text().as_str()) {
            Ok((_, changes, _)) => {
                report.set_text(&preview(&changes));
                apply.set_sensitive(true);
            }
            Err(err) => {
                report.set_text(&err);
                apply.set_sensitive(false);
            }
        };
        update(&entry);
        entry.connect_changed(update);
        let w = self.clone();
        dialog.connect_response(move |d, r| {
            if r == gtk::ResponseType::Accept {
                match calculate(entry.text().as_str()) {
                    Ok((next, edits, active)) => {
                        w.history.transaction(next, edits);
                        w.filter.set_text("");
                        w.others.borrow_mut().clear();
                        for p in ancestors(&w.st.data.borrow()["scene"][&w.name], &active) {
                            w.folded.borrow_mut().remove(p);
                        }
                        w.selected.replace(active.clone());
                        w.st.status
                            .set_text(&format!("{verb} · {active} · modifications en mémoire"));
                    }
                    Err(e) => w.st.status.set_text(&e),
                }
            }
            d.close();
            w.refresh();
        });
        dialog.present();
    }
}
