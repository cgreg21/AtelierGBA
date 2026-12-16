use super::*;
/// Barre du Système de fichiers : vue par genre ou par dossier, tri et filtre.
pub(crate) fn files_toolbar(st: &Rc<Studio>) -> gtk::Box {
    let bar = row(4);
    bar.set_margin_start(6);
    bar.set_margin_end(6);
    bar.set_margin_bottom(4);
    let views = row(0);
    views.add_css_class("linked");
    let by_kind = gtk::ToggleButton::builder()
        .icon_name("view-list-symbolic")
        .tooltip_text("Vue par genre : scènes, scripts, sprites, musiques, sons")
        .active(true)
        .build();
    let by_folder = gtk::ToggleButton::builder()
        .icon_name("folder-symbolic")
        .tooltip_text("Vue par dossier, comme sur le disque : dossiers puis fichiers")
        .group(&by_kind)
        .build();
    views.append(&by_kind);
    views.append(&by_folder);
    bar.append(&views);
    let s = st.clone();
    by_folder.connect_toggled(move |b| {
        s.by_folder.set(b.is_active());
        s.refresh();
    });
    bar.append(&grow());
    let menu = gtk::MenuButton::builder()
        .icon_name("view-sort-ascending-symbolic")
        .tooltip_text("Trier et filtrer les ressources")
        .build();
    let pop = gtk::Popover::new();
    let body = col(4);
    body.set_margin_top(6);
    body.set_margin_bottom(6);
    body.set_margin_start(6);
    body.set_margin_end(6);
    body.append(&label("Trier", "strong"));
    let mut first: Option<gtk::CheckButton> = None;
    for (i, caption) in ["Ordre du projet", "Nom A → Z", "Nom Z → A"].into_iter().enumerate() {
        let b = gtk::CheckButton::with_label(caption);
        if let Some(f) = &first {
            b.set_group(Some(f));
        } else {
            first = Some(b.clone());
        }
        b.set_active(i == 0);
        let s = st.clone();
        b.connect_toggled(move |b| {
            if b.is_active() {
                s.order.set(i as u8);
                s.refresh();
            }
        });
        body.append(&b);
    }
    body.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    body.append(&label("Afficher", "strong"));
    for (k, title, _) in std::iter::once(("scene", "Scènes", "scene")).chain(GROUPS) {
        let b = gtk::CheckButton::with_label(title);
        b.set_active(true);
        let s = st.clone();
        b.connect_toggled(move |b| {
            if b.is_active() {
                s.hidden_kinds.borrow_mut().remove(k);
            } else {
                s.hidden_kinds.borrow_mut().insert(k);
            }
            s.refresh();
        });
        body.append(&b);
    }
    body.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    let unused = gtk::CheckButton::with_label("Inutilisées seulement");
    unused.set_tooltip_text(Some("Ressources qu’aucune scène ni aucun script n’utilise"));
    let s = st.clone();
    unused.connect_toggled(move |b| {
        s.unused_only.set(b.is_active());
        s.refresh();
    });
    body.append(&unused);
    pop.set_child(Some(&body));
    menu.set_popover(Some(&pop));
    bar.append(&menu);
    bar
}
/// Popover attaché à `widget`, détaché à sa fermeture pour que le panneau
/// puisse être reconstruit.
pub(crate) fn transient_popover(widget: &impl IsA<gtk::Widget>) -> gtk::Popover {
    let pop = gtk::Popover::new();
    pop.set_parent(widget);
    pop.set_has_arrow(true);
    pop.connect_closed(|p| {
        let p = p.clone();
        glib::idle_add_local_once(move || p.unparent());
    });
    pop
}
/// Clic droit sur un bouton du panneau Projet.
pub(crate) fn secondary_click(b: &gtk::Button, action: impl Fn(&gtk::Button) + 'static) {
    let click = gtk::GestureClick::builder().button(3).build();
    let button = b.downgrade();
    click.connect_pressed(move |g, _, _, _| {
        g.set_state(gtk::EventSequenceState::Claimed);
        if let Some(button) = button.upgrade() {
            action(&button)
        }
    });
    b.add_controller(click);
}
/// Ouvre l’endroit désigné : script à la ligne, nœud d’une scène, scène ou
/// ressource. Faux si l’endroit n’existe pas ou ne s’ouvre pas.
pub(crate) fn go(st: &Rc<Studio>, place: &problems::Place) -> bool {
    let exists = |kind: &str, name: &str| !st.data.borrow()[kind][name].is_null();
    match place {
        problems::Place::Script { name, line: Some(l) } => reveal(st, name, *l as i32 + 1),
        problems::Place::Script { name, line: None } if exists("script", name) => st.open("script", name),
        problems::Place::Node { scene, node } if exists("scene", scene) => {
            st.open("scene", scene);
            if !world::select(scene, node) {
                st.status.set_text(&format!("Nœud introuvable · {scene}/{node}"));
            }
        }
        problems::Place::Scene(scene) if exists("scene", scene) => st.open("scene", scene),
        problems::Place::Resource { kind, name } => {
            // Un fichier audio est une musique ou un effet sonore.
            let kind = [*kind, "musique"].into_iter().find(|k| exists(k, name));
            match kind {
                Some(k) => st.open(k, name),
                None => st.status.set_text(&format!("Ressource introuvable · {name}")),
            }
        }
        _ => return false,
    }
    true
}
pub(crate) fn file_label(k: &str, n: &str) -> gtk::Box {
    let l = row(7);
    // Dossier source : le vrai nom du fichier sur le disque.
    let ext = if disk::source().is_some() {
        disk::KINDS.iter().find(|x| x.0 == k).map_or("scene", |x| x.1)
    } else {
        GROUPS.iter().find(|x| x.0 == k).map(|x| x.2).unwrap_or("scene")
    };
    let mark = match k {
        "scene" => "⊞",
        "script" => "S",
        "sprite" => "▧",
        "musique" => "♫",
        _ => "∿",
    };
    l.append(&label(mark, k));
    l.append(&label(&format!("{n}.{ext}"), "filename"));
    l
}
