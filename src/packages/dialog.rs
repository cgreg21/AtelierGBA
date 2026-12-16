use super::*;
pub fn choose(st: &Rc<Studio>, b: &gtk::Button) {
    let parent = b.root().and_downcast::<gtk::Window>();
    let win = gtk::Window::builder()
        .title("Paquets de ressources")
        .default_width(480)
        .modal(true)
        .build();
    if let Some(w) = &parent {
        win.set_transient_for(Some(w));
    }
    let body = col(10);
    body.set_margin_start(16);
    body.set_margin_end(16);
    body.set_margin_top(16);
    body.set_margin_bottom(16);
    let local = gtk::Button::with_label("Choisir un fichier atelier-paquet.json…");
    let (s, d) = (st.clone(), win.downgrade());
    let owner = parent.clone();
    local.connect_clicked(move |_| {
        if let Some(d) = d.upgrade() {
            d.close();
        }
        choose_local(&s, owner.clone());
    });
    body.append(&local);
    body.append(&label("Dépôt GitHub public · téléchargement avec curl", "strong"));
    let entry = |hint: &str| {
        let e = gtk::Entry::builder().placeholder_text(hint).build();
        body.append(&e);
        e
    };
    let repo = entry("propriétaire/dépôt");
    let commit = entry("Commit complet");
    let sha = entry("SHA-256 fourni par l’auteur du paquet");
    let load = gtk::Button::with_label("Vérifier et prévisualiser");
    let status = label("", "muted");
    status.set_wrap(true);
    status.set_max_width_chars(55);
    body.append(&load);
    body.append(&status);
    let installed = credits(&st.data.borrow());
    if !installed.is_empty() {
        let text = gtk::Label::builder()
            .label(&installed)
            .selectable(true)
            .xalign(0.)
            .build();
        body.append(&label("Paquets installés", "strong"));
        body.append(
            &gtk::ScrolledWindow::builder()
                .child(&text)
                .min_content_height(90)
                .build(),
        );
    }
    let (s, d) = (st.clone(), win.downgrade());
    load.connect_clicked(move |btn| {
        let (repo, commit, sha) = (
            repo.text().trim().to_owned(),
            commit.text().trim().to_owned(),
            sha.text().trim().to_owned(),
        );
        let url = match github_url(&repo, &commit, &sha) {
            Ok(url) => url,
            Err(e) => {
                status.set_text(&e);
                return;
            }
        };
        let task = std::thread::spawn(move || fetch(&url, &sha));
        status.set_text("Téléchargement et vérification…");
        btn.set_sensitive(false);
        let (button, status, window, st, owner) =
            (btn.clone(), status.clone(), d.clone(), s.clone(), parent.clone());
        let mut task = Some(task);
        glib::timeout_add_local(Duration::from_millis(100), move || {
            let Some(win) = window.upgrade() else {
                return glib::ControlFlow::Break;
            };
            if !task.as_ref().unwrap().is_finished() {
                return glib::ControlFlow::Continue;
            }
            button.set_sensitive(true);
            let result = task
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err("Téléchargement interrompu".into()))
                .and_then(|bytes| prepare(&st.data.borrow(), &bytes));
            match result {
                Err(e) => status.set_text(&e),
                Ok(mut plan) => {
                    plan.project["paquets"][&plan.id]["depot"] = repo.clone().into();
                    plan.project["paquets"][&plan.id]["commit"] = commit.clone().into();
                    plan.preview = format!("{repo} · {commit}\n{}", plan.preview);
                    win.close();
                    confirm(&st, owner.clone(), plan);
                }
            }
            glib::ControlFlow::Break
        });
    });
    win.set_child(Some(&body));
    win.present();
}
#[test]
fn pin() {
    let commit = "b".repeat(40);
    let hash = "a".repeat(64);
    assert!(github_url("greg/art", &commit, &hash).is_ok());
    for name in ["greg/../x", "https://github.com/x/y", "a/b?query", "/repo"] {
        assert!(github_url(name, &commit, &hash).is_err());
    }
    assert!(verify(
        b"abc",
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    )
    .is_ok());
    assert!(verify(b"abc", &hash).is_err());
}
pub(super) fn choose_local(st: &Rc<Studio>, parent: Option<gtk::Window>) {
    let dialog = gtk::FileChooserNative::new(
        Some("Ouvrir atelier-paquet.json"),
        parent.as_ref(),
        gtk::FileChooserAction::Open,
        None,
        None,
    );
    let st = st.clone();
    dialog.connect_response(move |d, r| {
        if r != gtk::ResponseType::Accept {
            return;
        }
        let Some(path) = d.file().and_then(|f| f.path()) else {
            return;
        };

        let result = read(&st.data.borrow(), &path);
        let plan = match result {
            Ok(plan) => plan,
            Err(e) => {
                st.message(&e);
                return;
            }
        };
        confirm(&st, parent.clone(), plan);
    });
    dialog.show();
}
pub(super) fn confirm(st: &Rc<Studio>, parent: Option<gtk::Window>, plan: Plan) {
    let revision = st.revision.get();
    let preview = gtk::Dialog::builder()
        .title("Installer un paquet")
        .modal(true)
        .default_width(510)
        .default_height(360)
        .build();
    if let Some(win) = &parent {
        preview.set_transient_for(Some(win));
    }
    let details = gtk::Label::builder()
        .label(&plan.preview)
        .wrap(true)
        .selectable(true)
        .xalign(0.)
        .yalign(0.)
        .build();
    preview
        .content_area()
        .append(&gtk::ScrolledWindow::builder().child(&details).vexpand(true).build());
    preview.add_button("Annuler", gtk::ResponseType::Cancel);
    preview.add_button("Installer", gtk::ResponseType::Accept);
    let s = st.clone();
    preview.connect_response(move |dialog, r| {
        if r == gtk::ResponseType::Accept {
            if s.revision.get() != revision {
                s.message("Projet modifié · rouvrir le paquet pour actualiser les noms");
            } else {
                s.data.replace(plan.project.clone());
                s.dirty();
                s.refresh_later();
                s.status
                    .set_text("Paquet ajouté · enregistrer le projet pour le conserver");
            }
        }
        dialog.close();
    });
    preview.present();
}
#[test]
fn local_pack() {
    let p: Value = serde_json::from_str(include_str!("../../templates/balises.json")).unwrap();
    let mut v = json!({"format":1,"nom":"nature","version":"1","auteur":"Atelier","licence":"CC0","contenu":{"sprite":{"pin":p["sprite"]["pin"]}}});
    let install = |v: &Value| prepare(&p, &serde_json::to_vec(v).unwrap());
    let q = install(&v).unwrap().project;
    assert_eq!(q["sprite"]["pin_1"], p["sprite"]["pin"]);
    assert_eq!(usages::folder(&q, "sprite", "pin_1"), "Paquets/nature");
    assert!(credits(&q).contains("CC0"));
    assert!(project::code(&q).is_ok());
    v["contenu"]["script"] = json!({});
    assert!(install(&v).is_err());
}
