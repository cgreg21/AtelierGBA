pub(crate) use crate::services::plugin_registry::*;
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
