//! Glisser une ressource du panneau Système de fichiers sur un nœud, comme dans Godot :
//! une scène s’instancie dessous, un script s’attache, un sprite ou un son devient sa ressource.
use super::*;

/// Contenu glissé depuis le panneau : `genre:nom`, par exemple `scene:victoire`.
pub fn payload(kind: &str, name: &str) -> String {
    format!("atelier:{kind}:{name}")
}
fn parse(s: &str) -> Option<(&str, &str)> {
    s.strip_prefix("atelier:")?.split_once(':')
}

impl World {
    /// Ligne `n` de l’arbre : surlignée au survol, reçoit la ressource déposée.
    pub(super) fn resource_drop(self: &Rc<Self>, line: &gtk::Box, n: &str) {
        let target = gtk::DropTarget::new(glib::types::Type::STRING, gdk::DragAction::COPY);
        let l = line.downgrade();
        target.connect_enter(move |_, _, _| {
            if let Some(l) = l.upgrade() {
                l.add_css_class("drop-child");
            }
            gdk::DragAction::COPY
        });
        let l = line.downgrade();
        target.connect_leave(move |_| {
            if let Some(l) = l.upgrade() {
                l.remove_css_class("drop-child");
            }
        });
        let w = self.clone();
        let node = n.to_owned();
        target.connect_drop(move |_, value, _, _| {
            let Ok(s) = value.get::<String>() else { return false };
            let Some((kind, name)) = parse(&s) else { return false };
            let (w, node, kind, name) = (w.clone(), node.clone(), kind.to_owned(), name.to_owned());
            // Après la fin du glisser, car l’arbre est reconstruit. Un délai plutôt qu’un
            // rappel au repos, que le redessin continu de la vue 2D peut affamer.
            glib::timeout_add_local_once(Duration::from_millis(1), move || w.drop_resource(&node, &kind, &name));
            true
        });
        line.add_controller(target);
    }
    pub(super) fn drop_resource(self: &Rc<Self>, node: &str, kind: &str, name: &str) {
        let (v, nodes) = {
            let p = self.st.data.borrow();
            let nodes = p["scene"][&self.name].clone();
            (nodes[node].clone(), nodes)
        };
        if v.is_null() {
            return;
        }
        let ty = text(&v, "type").to_owned();
        let instance = v["instance"].is_string();
        let fail = |m: String| self.st.status.set_text(&m);
        match kind {
            "scene" => {
                if name == self.name {
                    return fail("Une scène ne s’instancie pas dans elle-même".into());
                }
                let mut base: String = name
                    .split('_')
                    .map(|w| {
                        let mut c = w.chars();
                        c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
                    })
                    .collect();
                base.truncate(21);
                let id = (1..100)
                    .map(|i| if i == 1 { base.clone() } else { format!("{base}{i}") })
                    .find(|id| nodes[id.as_str()].is_null())
                    .unwrap_or_default();
                let result = instances::insert(&self.st.data.borrow(), &self.name, node, name, &id);
                match result {
                    Err(e) => fail(e),
                    Ok(next) => {
                        self.history.checkpoint();
                        self.st.data.borrow_mut()["scene"][&self.name] = next;
                        self.folded.borrow_mut().remove(node);
                        self.st.dirty();
                        self.filter.set_text("");
                        self.choose(&id);
                        fail(format!("Instance {id} · {name}.scene sous {node}"));
                    }
                }
            }
            "script" => {
                if instance {
                    return fail("Le script d’une instance se change dans sa scène source".into());
                }
                self.history.checkpoint();
                self.st.data.borrow_mut()["scene"][&self.name][node]["script"] = Value::from(name);
                self.st.dirty();
                self.choose(node);
                fail(format!("Script {name}.gbs attaché à {node}"));
            }
            _ => {
                if instance {
                    return fail("La ressource d’une instance se change dans sa scène source".into());
                }
                if scene::asset(&ty) != Some(kind) {
                    let what = match kind {
                        "sprite" => "de sprite",
                        "son" => "d’effet sonore",
                        "musique" => "de musique",
                        _ => "de ressource de ce genre",
                    };
                    return fail(format!("{node} ({ty}) n’utilise pas {what}"));
                }
                self.history.checkpoint();
                self.st.data.borrow_mut()["scene"][&self.name][node]["asset"] = Value::from(name);
                self.st.dirty();
                self.choose(node);
                fail(format!("{name} devient la ressource de {node}"));
            }
        }
    }
}
