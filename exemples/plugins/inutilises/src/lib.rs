//! Plugin d’exemple pour Atelier GBA : liste les sprites qu’aucune scène ni
//! aucun script n’utilise, et permet de les ouvrir ou de les supprimer.
//!
//! Compiler et installer : `./atelier-gba --plugin install exemples/plugins/inutilises`

use atelier_plugin::{
    gtk::{self, prelude::*},
    on_event,
    serde_json::Value,
    Event, Host, Panel,
};
use std::{collections::BTreeSet, rc::Rc};

/// Ajoute chaque chaîne de `v` et chacun de ses identifiants à `out`.
fn collect(v: &Value, out: &mut BTreeSet<String>) {
    match v {
        Value::String(s) => {
            out.insert(s.clone());
            for word in s.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
                if !word.is_empty() {
                    out.insert(word.to_owned());
                }
            }
        }
        Value::Array(a) => a.iter().for_each(|x| collect(x, out)),
        Value::Object(o) => o.values().for_each(|x| collect(x, out)),
        _ => (),
    }
}

/// Sprites dont le nom n’apparaît dans aucune autre ressource du projet.
/// Les noms des clés (nœuds, ressources) ne comptent pas comme des usages.
pub fn unused_sprites(p: &Value) -> Vec<String> {
    let mut used = BTreeSet::new();
    if let Some(groups) = p.as_object() {
        for (group, content) in groups {
            if group != "sprite" {
                collect(content, &mut used);
            }
        }
    }
    p["sprite"]
        .as_object()
        .map(|s| s.keys().filter(|n| !used.contains(*n)).cloned().collect())
        .unwrap_or_default()
}

struct Inutilises;

impl Panel for Inutilises {
    const ID: &'static str = "inutilises";
    const TITLE: &'static str = "Sprites inutilisés";
    const ICON: &'static str = "edit-clear-all-symbolic";

    fn build(host: Host) -> gtk::Widget {
        let page = gtk::Box::new(gtk::Orientation::Vertical, 8);
        page.set_margin_top(12);
        page.set_margin_bottom(12);
        page.set_margin_start(12);
        page.set_margin_end(12);
        let summary = gtk::Label::new(None);
        summary.set_xalign(0.);
        let list = gtk::ListBox::new();
        list.set_selection_mode(gtk::SelectionMode::None);
        let remove = gtk::Button::with_label("Supprimer la sélection");
        remove.add_css_class("destructive-action");
        page.append(&summary);
        page.append(
            &gtk::ScrolledWindow::builder()
                .child(&list)
                .vexpand(true)
                .build(),
        );
        page.append(&remove);

        let checks: Rc<std::cell::RefCell<Vec<(String, gtk::CheckButton)>>> = Rc::default();
        let refresh = {
            let (list, summary, checks, remove) =
                (list.clone(), summary.clone(), checks.clone(), remove.clone());
            Rc::new(move || {
                while let Some(child) = list.first_child() {
                    list.remove(&child);
                }
                checks.borrow_mut().clear();
                let names = unused_sprites(&host.project());
                summary.set_text(&match names.len() {
                    0 => "Tous les sprites sont utilisés.".to_owned(),
                    1 => "1 sprite inutilisé".to_owned(),
                    n => format!("{n} sprites inutilisés"),
                });
                remove.set_sensitive(!names.is_empty());
                for name in names {
                    let line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                    let check = gtk::CheckButton::with_label(&name);
                    check.set_hexpand(true);
                    let open = gtk::Button::from_icon_name("document-open-symbolic");
                    open.set_tooltip_text(Some("Ouvrir le sprite"));
                    open.set_has_frame(false);
                    let n = name.clone();
                    open.connect_clicked(move |_| {
                        host.guard(|| host.open("sprite", &n));
                    });
                    line.append(&check);
                    line.append(&open);
                    list.append(&line);
                    checks.borrow_mut().push((name, check));
                }
            })
        };
        refresh();

        let selected = checks.clone();
        remove.connect_clicked(move |_| {
            host.guard(|| {
                let names: Vec<String> = selected
                    .borrow()
                    .iter()
                    .filter(|(_, c)| c.is_active())
                    .map(|(n, _)| n.clone())
                    .collect();
                if names.is_empty() {
                    host.info("Cocher les sprites à supprimer");
                    return;
                }
                let mut p = host.project();
                if let Some(sprites) = p["sprite"].as_object_mut() {
                    for n in &names {
                        sprites.remove(n);
                    }
                }
                let label = format!("Supprimer {} sprite(s) inutilisé(s)", names.len());
                if let Err(e) = host.apply(&label, &p) {
                    host.error(&e);
                }
            });
        });

        on_event(move |event| {
            if matches!(event, Event::Modified { .. } | Event::Saved) {
                refresh()
            }
        });
        page.upcast()
    }
}

atelier_plugin::plugin! {
    name: "inutilises",
    version: env!("CARGO_PKG_VERSION"),
    description: "Liste les sprites inutilisés et permet de les supprimer",
    panels: [Inutilises],
}

#[cfg(test)]
mod tests {
    use super::*;
    use atelier_plugin::serde_json::json;

    #[test]
    fn finds_sprites_used_nowhere() {
        let p = json!({
            "sprite": { "hero": [0], "coin": [0], "rock": [0], "orphan": [0] },
            "scene": { "main": { "Hero": { "type": "Player2D", "asset": "hero", "tiles": ["rock", ""] } } },
            "script": { "jeu": "func _ready():\n    spawn(coin, 3)\n" },
            "son": {}
        });
        assert_eq!(unused_sprites(&p), vec!["orphan".to_owned()]);
    }

    #[test]
    fn node_names_are_not_usages() {
        let p = json!({ "sprite": { "hero": [0] }, "scene": { "main": { "hero": { "asset": "" } } } });
        assert_eq!(unused_sprites(&p), vec!["hero".to_owned()]);
    }
}
