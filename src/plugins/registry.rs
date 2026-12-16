use super::*;
pub(super) fn summary(dir: &Path, errors: &[String]) -> gtk::Widget {
    let page = col(10);
    page.set_margin_top(14);
    page.set_margin_bottom(14);
    page.set_margin_start(14);
    page.set_margin_end(14);
    LOADED.with(|l| {
        for p in l.borrow().iter() {
            page.append(&label(&format!("{} {}", p.name, p.version), "heading"));
            if !p.description.is_empty() {
                page.append(&label(&p.description, "muted"));
            }
            page.append(&label(
                &format!("{} panneau(x) · {}", p.panels, p.path.display()),
                "muted",
            ));
        }
        if l.borrow().is_empty() {
            page.append(&label("Aucun plugin chargé.", "heading"));
        }
    });
    let status = label("Appliqué au prochain lancement de l’EDI", "muted");
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "so") || !path.is_file() {
            continue;
        }
        let button = gtk::CheckButton::with_label(&entry.file_name().to_string_lossy());
        button.set_active(!inactive(&path));
        let info = status.clone();
        let syncing = Cell::new(false);
        button.connect_toggled(move |b| {
            if syncing.get() {
                return;
            }
            if let Err(e) = set_active(&path, b.is_active()) {
                info.set_text(&e.to_string());
                syncing.set(true);
                b.set_active(!inactive(&path));
                syncing.set(false);
            } else {
                info.set_text("Modification enregistrée · relancer l’EDI");
            }
        });
        page.append(&button);
    }
    page.append(&status);
    for e in errors {
        let l = label(e, "error");
        l.set_wrap(true);
        page.append(&l);
    }
    let help = label(
        &format!(
            "Les plugins sont lus au démarrage dans {}.\n\
             Créer un plugin : ./atelier-gba --plugin new nom\n\
             Le compiler et l’installer : ./atelier-gba --plugin install nom\n\
             Démarrer sans plugins : ./atelier-gba --sans-plugins\n\n\
             Un plugin s’exécute avec les mêmes droits que l’EDI. N’installer que des plugins de confiance.",
            dir.display()
        ),
        "muted",
    );
    help.set_wrap(true);
    help.set_selectable(true);
    page.append(&help);
    gtk::ScrolledWindow::builder()
        .child(&page)
        .vexpand(true)
        .build()
        .upcast()
}
pub(super) fn source_folder(name: &str) -> PathBuf {
    library::root().join("plugins").join(name)
}
/// `--plugin new <nom>` : crée un plugin prêt à compiler dans `plugins/<nom>`.
pub fn create(name: &str) -> io::Result<PathBuf> {
    if name.is_empty()
        || name.len() > 32
        || !name.starts_with(|c: char| c.is_ascii_lowercase())
        || !name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
    {
        return Err(io::Error::other(
            "Nom de plugin invalide · minuscules, chiffres, - et _",
        ));
    }
    let dir = source_folder(name);
    fs::create_dir_all(dir.parent().unwrap())?;
    fs::create_dir(&dir)?;
    fs::create_dir(dir.join("src"))?;
    let sdk = library::root().join("plugin");
    fs::write(
        dir.join("Cargo.toml"),
        TEMPLATE_TOML
            .replace("{name}", name)
            .replace("{sdk}", &sdk.to_string_lossy()),
    )?;
    fs::write(dir.join("src/lib.rs"), TEMPLATE_LIB.replace("{name}", name))?;
    Ok(dir)
}
/// `--plugin install <nom ou dossier>` : compile le plugin avec Cargo et copie
/// la bibliothèque dans le dossier des plugins.
pub fn install_from(target: &str) -> Result<PathBuf, String> {
    let dir = if Path::new(target).join("Cargo.toml").is_file() {
        PathBuf::from(target)
    } else {
        source_folder(target)
    };
    let manifest = dir.join("Cargo.toml");
    if !manifest.is_file() {
        return Err(format!("{} introuvable", manifest.display()));
    }
    let out = Command::new("cargo")
        .args([
            "build",
            "--release",
            "--message-format=json-render-diagnostics",
            "--manifest-path",
        ])
        .arg(&manifest)
        .stderr(std::process::Stdio::inherit())
        .output()
        .map_err(|e| format!("cargo · {e}"))?;
    if !out.status.success() {
        return Err("Échec de compilation du plugin".into());
    }
    let library = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|m| {
            m["reason"] == "compiler-artifact"
                && m["target"]["kind"]
                    .as_array()
                    .is_some_and(|k| k.iter().any(|k| k == "cdylib"))
        })
        .filter_map(|m| {
            m["filenames"]
                .as_array()?
                .iter()
                .find_map(|f| f.as_str().filter(|f| f.ends_with(".so")).map(PathBuf::from))
        })
        .last()
        .ok_or("Aucune bibliothèque cdylib produite · vérifier crate-type dans Cargo.toml")?;
    let dest_dir = folder();
    fs::create_dir_all(&dest_dir).map_err(|e| e.to_string())?;
    let dest = dest_dir.join(library.file_name().unwrap());
    // Remplacer par renommage : un EDI ouvert garde l’ancienne version chargée.
    let temp = dest.with_extension("so.tmp");
    fs::copy(&library, &temp).map_err(|e| e.to_string())?;
    fs::rename(&temp, &dest).map_err(|e| e.to_string())?;
    Ok(dest)
}
/// `--plugin list`
pub fn list() -> String {
    let dir = folder();
    let mut names: Vec<String> = fs::read_dir(&dir)
        .map(|d| {
            d.flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|e| e == "so"))
                .map(|p| {
                    format!(
                        "{} · {}",
                        p.display(),
                        if inactive(&p) { "désactivé" } else { "activé" }
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    if names.is_empty() {
        format!("Aucun plugin dans {}", dir.display())
    } else {
        names.join("\n")
    }
}
