//! Menu Lancer et progression de la compilation : ce que font F4 à F8, la
//! ROM produite par chacun, et un bouton d’annulation.
use super::*;
use std::collections::HashMap;

/// Une commande du menu : touche, titre, effet et cible compilée.
pub struct Entry {
    pub key: &'static str,
    pub title: &'static str,
    pub effect: &'static str,
    pub target: Option<Target>,
}

pub const ENTRIES: [Entry; 5] = [
    Entry {
        key: "F5",
        title: "Jouer",
        effect: "Compile tout le jeu et le lance depuis la scène initiale, avec sa sauvegarde.",
        target: Some(Target::Game),
    },
    Entry {
        key: "F6",
        title: "Essayer la scène ouverte",
        effect: "Compile seulement l’onglet de scène sélectionné, avec une sauvegarde à part.",
        target: Some(Target::Scene),
    },
    Entry {
        key: "F7",
        title: "Diagnostic",
        effect: "ROM instrumentée : événements reliés aux lignes GBS, variables, points d’arrêt et pas à pas.",
        target: Some(Target::Debug),
    },
    Entry {
        key: "F8",
        title: "ROM de distribution",
        effect: "Compilation propre, sans outil de diagnostic, avec contrôle de taille. Ne lance pas mGBA.",
        target: Some(Target::Release),
    },
    Entry {
        key: "F4",
        title: "Valider sans compiler",
        effect: "Vérifie scènes et scripts, puis ouvre Problèmes s’il y a des erreurs.",
        target: None,
    },
];

/// Part estimée d’une compilation d’après la précédente du même type,
/// plafonnée tant qu’elle n’est pas finie.
pub fn estimate(elapsed: f64, previous: Option<f64>) -> Option<f64> {
    let previous = previous.filter(|p| *p > 0.5)?;
    Some((elapsed / previous).min(0.97))
}

/// Texte sous la barre : durée écoulée et estimation.
pub fn caption(elapsed: f64, previous: Option<f64>) -> String {
    match estimate(elapsed, previous) {
        Some(f) if elapsed <= previous.unwrap_or(0.) => format!(
            "{:.0} %   ·   {:.0} s sur environ {:.0} s",
            f * 100.,
            elapsed,
            previous.unwrap_or(0.)
        ),
        Some(_) => format!("{elapsed:.0} s   ·   plus long que la dernière fois"),
        None => format!("{elapsed:.0} s   ·   première compilation de ce type, durée inconnue"),
    }
}

/// Barre de progression affichée au-dessus du journal pendant une compilation.
struct Strip {
    revealer: gtk::Revealer,
    bar: gtk::ProgressBar,
    title: gtk::Label,
    detail: gtk::Label,
    cancel: gtk::Button,
}

thread_local! {
    static STRIP: RefCell<Option<Strip>> = const { RefCell::new(None) };
    /// Durée de la dernière compilation réussie, par dossier de cible.
    static LAST: RefCell<HashMap<&'static str, f64>> = RefCell::default();
    static MENU_CANCEL: RefCell<Option<gtk::Button>> = const { RefCell::new(None) };
}

/// Ajoute la barre de progression en tête du journal.
pub fn install_progress(journal: &gtk::Box) {
    let bar = gtk::ProgressBar::new();
    bar.set_hexpand(true);
    bar.set_valign(gtk::Align::Center);
    let title = label("", "strong");
    let detail = label("", "muted");
    detail.set_ellipsize(gtk::pango::EllipsizeMode::End);
    let cancel = gtk::Button::with_label("Annuler");
    cancel.add_css_class("destructive-action");
    cancel.set_tooltip_text(Some("Arrêter la compilation · Ctrl+Échap"));
    cancel.connect_clicked(|b| {
        b.set_sensitive(false);
        b.set_label("Annulation…");
        crate::project::cancel_build();
    });
    let top = row(10);
    top.append(&title);
    top.append(&bar);
    top.append(&cancel);
    let body = col(4);
    body.set_margin_top(6);
    body.set_margin_bottom(6);
    body.set_margin_start(8);
    body.set_margin_end(8);
    body.append(&top);
    body.append(&detail);
    let revealer = gtk::Revealer::builder().child(&body).build();
    journal.prepend(&revealer);
    STRIP.with(|s| {
        *s.borrow_mut() = Some(Strip {
            revealer,
            bar,
            title,
            detail,
            cancel,
        });
    });
}

fn entry(target: Target) -> &'static Entry {
    ENTRIES
        .iter()
        .find(|e| e.target == Some(target))
        .unwrap_or(&ENTRIES[0])
}

/// Début d’une compilation.
pub fn started(target: Target) {
    crate::project::reset_cancel();
    STRIP.with(|s| {
        if let Some(s) = s.borrow().as_ref() {
            let e = entry(target);
            s.title.set_text(&format!("{} · {}", e.key, e.title));
            s.bar.set_fraction(0.);
            s.detail
                .set_text(&format!("Compilation vers {}", target.rom()));
            s.cancel.set_sensitive(true);
            s.cancel.set_label("Annuler");
            s.revealer.set_reveal_child(true);
        }
    });
    MENU_CANCEL.with(|c| {
        if let Some(b) = c.borrow().as_ref() {
            b.set_sensitive(true)
        }
    });
}

/// Avancement : appelé régulièrement avec la dernière ligne du journal.
pub fn tick(target: Target, elapsed: f64, last_line: &str) {
    let previous = LAST.with(|l| l.borrow().get(target.dir()).copied());
    STRIP.with(|s| {
        let Some(s) = s
            .borrow()
            .as_ref()
            .map(|s| (s.bar.clone(), s.detail.clone()))
        else {
            return;
        };
        match estimate(elapsed, previous) {
            Some(f) => s.0.set_fraction(f),
            None => s.0.pulse(),
        }
        let line = last_line.trim();
        let text = caption(elapsed, previous);
        s.1.set_text(&if line.is_empty() {
            text
        } else {
            format!("{text}   ·   {line}")
        });
    });
}

/// Fin d’une compilation ; la durée d’une compilation réussie sert d’estimation.
pub fn finished(target: Target, elapsed: f64, ok: bool) {
    if ok {
        LAST.with(|l| l.borrow_mut().insert(target.dir(), elapsed));
    }
    STRIP.with(|s| {
        if let Some(s) = s.borrow().as_ref() {
            s.revealer.set_reveal_child(false);
        }
    });
    MENU_CANCEL.with(|c| {
        if let Some(b) = c.borrow().as_ref() {
            b.set_sensitive(false)
        }
    });
}

/// Une compilation est-elle en cours ?
pub fn running() -> bool {
    STRIP.with(|s| {
        s.borrow()
            .as_ref()
            .is_some_and(|s| s.revealer.reveals_child())
    })
}

/// Bouton « Lancer » : chaque commande avec sa touche, son effet et sa ROM.
pub fn menu(st: &Rc<Studio>) -> gtk::MenuButton {
    let button = gtk::MenuButton::builder()
        .icon_name("pan-down-symbolic")
        .tooltip_text("Lancer : F5, F6, F7, F8 et leur ROM")
        .build();
    let pop = gtk::Popover::new();
    let body = col(2);
    body.set_margin_top(6);
    body.set_margin_bottom(6);
    body.set_margin_start(6);
    body.set_margin_end(6);
    body.set_size_request(400, -1);
    body.append(&label("Lancer", "strong"));
    let mut rows = vec![];
    for (i, e) in ENTRIES.iter().enumerate() {
        if e.target.is_none() {
            body.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        }
        let title = label(e.title, "strong");
        title.set_hexpand(true);
        let key = label(e.key, "muted");
        let top = row(8);
        top.append(&title);
        top.append(&key);
        let effect = label(e.effect, "hint");
        effect.set_wrap(true);
        effect.set_max_width_chars(52);
        let rom = label("", "muted");
        let inner = col(2);
        inner.append(&top);
        inner.append(&effect);
        inner.append(&rom);
        let b = gtk::Button::builder()
            .child(&inner)
            .has_frame(false)
            .build();
        let (st, popup) = (st.clone(), pop.downgrade());
        b.connect_clicked(move |_| {
            if let Some(p) = popup.upgrade() {
                p.popdown()
            }
            match ENTRIES[i].target {
                Some(Target::Game) => st.compile(true),
                Some(Target::Scene) => st.compile_scene(true, true),
                Some(t) => st.compile_mode(true, t),
                None => st.lint(),
            }
        });
        body.append(&b);
        rows.push((e.target, rom, b));
    }
    body.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    let sources = gtk::Button::with_label("Exporter les sources Butano sans compiler");
    sources.set_has_frame(false);
    let (s, popup) = (st.clone(), pop.downgrade());
    sources.connect_clicked(move |_| {
        if let Some(p) = popup.upgrade() {
            p.popdown()
        }
        s.compile(false)
    });
    body.append(&sources);
    let profile = gtk::Button::with_label("Profil de distribution et budgets…");
    profile.set_has_frame(false);
    let (state, popup) = (st.clone(), pop.downgrade());
    profile.connect_clicked(move|b|{
        let dialog=gtk::Window::builder().title("Distribution · F8").modal(true).default_width(510).default_height(420).build();
        if let Some(win)=b.root().and_then(|r|r.downcast::<gtk::Window>().ok()){dialog.set_transient_for(Some(&win));}
        if let Some(pop)=popup.upgrade(){pop.popdown();}
        let form=col(10);
        form.set_margin_top(16);form.set_margin_bottom(16);form.set_margin_start(16);form.set_margin_end(16);
        let p=state.data.borrow();
        let (base,ver)=crate::project::profile(&p).unwrap_or(("distribution","1.0.0"));
        let name=gtk::Entry::builder().text(base).max_length(24).hexpand(true).build();
        let version=gtk::Entry::builder().text(ver).max_length(32).build();
        for (caption,entry) in [("Nom sans .gba",&name),("Version du jeu",&version)]{
            let row=gtk::Box::new(gtk::Orientation::Horizontal,12);
            row.append(&label(caption,"muted"));row.append(entry);form.append(&row);
        }
        form.append(&label("F8 écrit la ROM et rapport.json avec son SHA-256.","muted"));
        form.append(&label(&Target::Release.report().unwrap_or_else(|_|"Aucune ROM de distribution".into()),"strong"));
        let budgets=col(6);
        for scene in p["scene"].as_object().into_iter().flat_map(|s|s.keys()){
            if let Ok(flat)=crate::instances::expand(&p,scene,true){
                let budget=crate::sprites::budget(&p,&flat.nodes);
                let b=gtk::Button::with_label(&format!("{scene} · {}",budget.text()));
                if budget.over(){b.add_css_class("destructive-action");}
                let (s,scene,d)=(state.clone(),scene.clone(),dialog.downgrade());
                b.connect_clicked(move |_|{if let Some(d)=d.upgrade(){d.close();}s.open("scene",&scene);});
                budgets.append(&b);
            }
        }
        form.append(&label("Estimations par scène · ouvrir pour inspecter","strong"));
        form.append(&gtk::ScrolledWindow::builder().child(&budgets).vexpand(true).build());
        let error=label("","muted");error.set_wrap(true);form.append(&error);
        let apply=gtk::Button::with_label("Appliquer au projet");
        form.append(&apply);
        let (s,d)=(state.clone(),dialog.downgrade());
        apply.connect_clicked(move |_|{
            let data=serde_json::json!({"distribution":{"name":name.text().as_str(),"version":version.text().as_str()}});
            if let Err(e)=crate::project::profile(&data){error.set_text(&e.to_string());return;}
            s.data.borrow_mut()["distribution"]=data["distribution"].clone();
            s.dirty();
            if let Some(d)=d.upgrade(){d.close();}
        });
        dialog.set_child(Some(&form));dialog.present();
    });
    body.append(&profile);
    let cancel = gtk::Button::with_label("Annuler la compilation en cours   Ctrl+Échap");
    cancel.set_has_frame(false);
    cancel.set_sensitive(false);
    let popup = pop.downgrade();
    cancel.connect_clicked(move |_| {
        if let Some(p) = popup.upgrade() {
            p.popdown()
        }
        crate::project::cancel_build();
    });
    body.append(&cancel);
    MENU_CANCEL.with(|c| *c.borrow_mut() = Some(cancel));
    pop.set_child(Some(&body));
    // À l’ouverture : ROM de chaque cible, sa taille si elle existe, et
    // commandes grisées pendant une compilation.
    pop.connect_show(move |_| {
        let busy = running();
        for (target, rom, b) in &rows {
            b.set_sensitive(!busy);
            match target {
                Some(t) => rom.set_text(&match t.report() {
                    Ok(r) => format!("Dernière ROM · {r}"),
                    Err(_) => format!("{} · pas encore compilée", t.rom()),
                }),
                None => rom.set_visible(false),
            }
        }
    });
    button.set_popover(Some(&pop));
    button
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn estimates() {
        assert_eq!(estimate(5., None), None);
        assert_eq!(estimate(5., Some(0.1)), None);
        assert_eq!(estimate(5., Some(10.)), Some(0.5));
        assert_eq!(estimate(30., Some(10.)), Some(0.97));
        assert_eq!(caption(5., Some(10.)), "50 %   ·   5 s sur environ 10 s");
        assert!(caption(12., Some(10.)).contains("plus long"));
        assert!(caption(3., None).contains("durée inconnue"));
    }

    #[test]
    fn every_target_is_described() {
        for t in [Target::Game, Target::Scene, Target::Debug, Target::Release] {
            assert_eq!(entry(t).target, Some(t));
        }
        let keys: Vec<_> = ENTRIES.iter().map(|e| e.key).collect();
        assert_eq!(keys, ["F5", "F6", "F7", "F8", "F4"]);
    }
}
