//! Un manifeste local contient uniquement des données, sans archive à extraire.
use super::*;
use serde_json::json;
use std::path::Path;
const KINDS: [&str; 3] = ["sprite", "musique", "son"];
const LIMIT: usize = 8 * 1024 * 1024;

fn metadata(v: &Value, key: &str) -> Result<String, String> {
    v[key]
        .as_str()
        .filter(|s| !s.trim().is_empty() && s.len() <= 128 && !s.chars().any(char::is_control))
        .map(str::to_owned)
        .ok_or_else(|| format!("Champ incorrect · {key}"))
}
struct Plan {
    id: String,
    project: Value,
    preview: String,
}
fn prepare(p: &Value, bytes: &[u8]) -> Result<Plan, String> {
    if bytes.len() > LIMIT {
        return Err("Paquet trop volumineux · maximum 8 Mio".into());
    }
    let v: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    if v["format"] != 1
        || v.as_object().is_none_or(|m| {
            m.keys().any(|k| {
                !["format", "nom", "version", "auteur", "licence", "contenu"].contains(&k.as_str())
            })
        })
    {
        return Err("Manifeste inconnu".into());
    }
    let id = metadata(&v, "nom")?;
    let version = metadata(&v, "version")?;
    let author = metadata(&v, "auteur")?;
    let licence = metadata(&v, "licence")?;
    if !project::valid(&id) || !p["paquets"][&id].is_null() {
        return Err("Nom de paquet invalide ou déjà installé".into());
    }
    let contents = v["contenu"].as_object().ok_or("Contenu manquant")?;
    if contents.keys().any(|k| !KINDS.contains(&k.as_str())) {
        return Err("Seuls les sprites, musiques et sons sont admis".into());
    }
    let mut next = p.clone();
    if next["paquets"].is_null() {
        next["paquets"] = json!({});
    }
    if !next["paquets"].is_object() {
        return Err("Registre des paquets illisible".into());
    }
    let mut names = vec![];
    for (kind, items) in contents {
        for (name, data) in items.as_object().ok_or("Liste de ressources invalide")? {
            if !project::valid(name) {
                return Err(format!("Nom de ressource invalide · {name}"));
            }
            let used = |n: &str| {
                ["script", "scene", "sprite", "son", "musique"]
                    .iter()
                    .any(|k| next[*k].get(n).is_some())
            };
            let mut dest = name.clone();
            if used(name) {
                dest = (1..=999)
                    .map(|i| format!("{}_{i}", &name[..name.len().min(20)]))
                    .find(|n| !used(n))
                    .ok_or("Trop de doublons")?;
            }
            if names.len() >= 256 {
                return Err("Maximum de 256 ressources par paquet".into());
            }
            next[kind][&dest] = data.clone();
            usages::set_folder(&mut next, kind, &dest, &format!("Paquets/{id}"))?;
            names.push(format!("{kind} · {name} → {dest}"));
        }
    }
    if names.is_empty() {
        return Err("Paquet vide".into());
    }
    project::validate(&next)?;
    let hash = glib::compute_checksum_for_data(glib::ChecksumType::Sha256, bytes)
        .ok_or("SHA-256 indisponible")?;
    next["paquets"][&id] =
        json!({"version":version,"auteur":author,"licence":licence,"sha256":hash.as_str()});
    Ok(Plan {
        id: id.clone(),
        project: next,
        preview: format!(
            "{id} {version} · {author}\nLicence · {licence}\nSHA-256 · {hash}\n\n{}",
            names.join("\n")
        ),
    })
}
pub fn credits(p: &Value) -> String {
    p["paquets"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(id, v)| {
            format!(
                "{id} {} · {} · {}\nSHA-256 {}\n",
                scene::text(v, "version"),
                scene::text(v, "auteur"),
                scene::text(v, "licence"),
                scene::text(v, "sha256")
            )
        })
        .collect()
}
fn read(p: &Value, path: &Path) -> Result<Plan, String> {
    let meta = path.metadata().map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.len() > LIMIT as u64 {
        return Err("Fichier JSON de 8 Mio maximum".into());
    }
    prepare(p, &std::fs::read(path).map_err(|e| e.to_string())?)
}
pub fn export(p: &Value, mut args: impl Iterator<Item = String>) -> Result<(), String> {
    let mut v = json!({"format":1,"contenu":{}});
    for key in ["nom", "version", "auteur", "licence"] {
        v[key] = args.next().ok_or(format!("Champ manquant · {key}"))?.into();
    }
    for name in args {
        let k = KINDS
            .into_iter()
            .find(|k| !p[*k][&name].is_null())
            .ok_or(format!("Ressource inconnue · {name}"))?;
        v["contenu"][k][&name] = p[k][&name].clone();
    }
    let bytes = serde_json::to_vec(&v).map_err(|e| e.to_string())?;
    prepare(p, &bytes)?;
    use std::io::Write;
    std::fs::File::create_new("atelier-paquet.json")
        .and_then(|mut f| f.write_all(&bytes))
        .map_err(|e| e.to_string())
}
fn github_url(repo: &str, commit: &str, digest: &str) -> Result<String, String> {
    let part = |s: &str| {
        !s.is_empty()
            && s.len() <= 100
            && !s.starts_with('.')
            && s.bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
    };
    if !repo
        .split_once('/')
        .is_some_and(|(owner, name)| part(owner) && part(name))
    {
        return Err("Saisir propriétaire/dépôt".into());
    }
    let hex = |s: &str, n| s.len() == n && s.bytes().all(|c| c.is_ascii_hexdigit());
    if !hex(commit, 40) || !hex(digest, 64) {
        return Err(
            "Commit de 40 caractères et SHA-256 du manifeste de 64 caractères requis".into(),
        );
    }
    Ok(format!(
        "https://raw.githubusercontent.com/{repo}/{commit}/atelier-paquet.json"
    ))
}
fn fetch(url: &str, digest: &str) -> Result<Vec<u8>, String> {
    let output = std::process::Command::new("curl")
        .args([
            "-q",
            "--proto",
            "=https",
            "--fail",
            "--silent",
            "--show-error",
            "--max-time",
            "25",
            "--max-filesize",
            "8388608",
            url,
        ])
        .output()
        .map_err(|e| format!("curl · {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).to_string());
    }
    verify(&output.stdout, digest)?;
    Ok(output.stdout)
}
fn verify(data: &[u8], digest: &str) -> Result<(), String> {
    let got = glib::compute_checksum_for_data(glib::ChecksumType::Sha256, data)
        .ok_or("SHA-256 indisponible")?;
    if !got.eq_ignore_ascii_case(digest) {
        return Err("Empreinte incorrecte · paquet refusé".into());
    }
    Ok(())
}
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
    body.append(&label(
        "Dépôt GitHub public · téléchargement avec curl",
        "strong",
    ));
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
        let (button, status, window, st, owner) = (
            btn.clone(),
            status.clone(),
            d.clone(),
            s.clone(),
            parent.clone(),
        );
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
fn choose_local(st: &Rc<Studio>, parent: Option<gtk::Window>) {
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
fn confirm(st: &Rc<Studio>, parent: Option<gtk::Window>, plan: Plan) {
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
    preview.content_area().append(
        &gtk::ScrolledWindow::builder()
            .child(&details)
            .vexpand(true)
            .build(),
    );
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
    let p: Value = serde_json::from_str(include_str!("../templates/balises.json")).unwrap();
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
