//! Panneau Problèmes : erreurs et avertissements de GBS, de F4 et de la
//! compilation réunis dans une liste filtrable. Chaque entrée ouvre la ligne,
//! le nœud ou la ressource en cause.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Gbs,
    Check,
    Build,
}
impl Origin {
    fn label(self) -> &'static str {
        match self {
            Self::Gbs => "GBS",
            Self::Check => "F4",
            Self::Build => "Compilation",
        }
    }
}

/// Endroit à ouvrir. Les lignes de script partent de 0.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    Script { name: String, line: Option<usize> },
    Node { scene: String, node: String },
    Scene(String),
    Resource { kind: &'static str, name: String },
    Nowhere,
}
impl Place {
    pub fn caption(&self) -> String {
        match self {
            Self::Script { name, line: Some(l) } => format!("{name}.gbs:{}", l + 1),
            Self::Script { name, line: None } => format!("{name}.gbs"),
            Self::Node { scene, node } => format!("{scene}/{node}"),
            Self::Scene(s) => format!("scène {s}"),
            Self::Resource { kind, name } => format!("{kind} {name}"),
            Self::Nowhere => String::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub severity: Severity,
    pub origin: Origin,
    pub place: Place,
    pub message: String,
}

/// Endroit cité au début d’un message de F4 : `nom.gbs · ligne N`,
/// `scène/nœud · …`, `scène/nœud : …` ou `scène · …`.
pub fn place_of(p: &Value, message: &str) -> Place {
    if let Some((name, line)) = refs::diagnostic(message) {
        return Place::Script {
            name: name.to_owned(),
            line: Some(line as usize - 1),
        };
    }
    let first = message.lines().next().unwrap_or("");
    let head = first
        .split(" · ")
        .next()
        .and_then(|h| h.split(" : ").next())
        .unwrap_or("")
        .trim();
    if let Some((scene, node)) = head.split_once('/') {
        if !p["scene"][scene][node].is_null() {
            return Place::Node {
                scene: scene.to_owned(),
                node: node.to_owned(),
            };
        }
    }
    if !head.is_empty() && !p["scene"][head].is_null() {
        return Place::Scene(head.to_owned());
    }
    Place::Nowhere
}

/// Message sans l’endroit déjà affiché à côté, ni le code recopié dessous.
fn tidy(message: &str) -> String {
    let first = message.lines().next().unwrap_or(message).trim();
    let rest = match refs::diagnostic(first) {
        Some(_) => first.split_once(".gbs · ligne ").map(|(_, r)| r).and_then(|r| r.split_once(" · ")).map(|(_, m)| m),
        None => None,
    };
    rest.unwrap_or(first).to_owned()
}

/// Erreurs du journal de compilation Butano, sans doublons.
pub fn build_errors(log: &str) -> Vec<Problem> {
    let mut seen = std::collections::HashSet::new();
    log.lines()
        .map(str::trim)
        .filter(|l| l.contains("error:") || l.contains("Error:") || l.contains("Error processing"))
        .filter(|l| seen.insert(l.to_string()))
        .take(50)
        .map(|l| {
            let place = ["graphics/", "audio/"]
                .iter()
                .find_map(|dir| {
                    let at = l.find(dir)? + dir.len();
                    let file: String = l[at..]
                        .chars()
                        .take_while(|c| c.is_alphanumeric() || *c == '_')
                        .collect();
                    (!file.is_empty()).then(|| (dir, file))
                })
                .map_or(Place::Nowhere, |(dir, file)| Place::Resource {
                    kind: if *dir == "graphics/" { "sprite" } else { "son" },
                    name: file,
                });
            Problem {
                severity: Severity::Error,
                origin: Origin::Build,
                place,
                message: l.to_owned(),
            }
        })
        .collect()
}

/// Tous les problèmes connus du projet. `log` : journal de la dernière
/// compilation ratée, s’il y en a une.
pub fn collect(p: &Value, log: Option<&str>) -> Vec<Problem> {
    let mut found = vec![];
    let mut budgets = vec![];
    let has_scenes = p["scene"].is_object();
    // GBS : une erreur par script, ou un avertissement s’il ne sert à rien.
    if has_scenes {
        for name in p["script"].as_object().into_iter().flat_map(|m| m.keys()) {
            match crate::assist::diagnose(p, name) {
                crate::assist::Diagnosis::Error { line, message, place } => found.push(Problem {
                    severity: Severity::Error,
                    origin: Origin::Gbs,
                    place: Place::Script { name: name.clone(), line },
                    message: format!("{message} · {place}"),
                }),
                crate::assist::Diagnosis::Unattached => found.push(Problem {
                    severity: Severity::Warning,
                    origin: Origin::Gbs,
                    place: Place::Script { name: name.clone(), line: None },
                    message: "Script attaché à aucun nœud · il n’est pas compilé".into(),
                }),
                crate::assist::Diagnosis::Valid { .. } => (),
            }
        }
        // F4 scène par scène, pour ne pas s’arrêter à la première.
        let mut check = |r: Result<(), String>, fallback: Place| {
            if let Err(e) = r {
                let place = match place_of(p, &e) {
                    Place::Nowhere => fallback,
                    other => other,
                };
                found.push(Problem {
                    severity: Severity::Error,
                    origin: Origin::Check,
                    place,
                    message: tidy(&e),
                });
            }
        };
        check(crate::scene::validate(p), Place::Nowhere);
        for scene in p["scene"].as_object().into_iter().flat_map(|m| m.keys()) {
            let here = Place::Scene(scene.clone());
            match crate::instances::expand(p, scene, true) {
                Err(e) => check(Err(e), here),
                Ok(flat) => {
                    check(crate::layers::validate(p, &flat.nodes), here.clone());
                    check(crate::script::event_names(p, &flat.nodes).map(|_| ()), here);
                    budgets.push((scene.clone(), crate::sprites::budget(p, &flat.nodes)));
                }
            }
        }
    }
    // VRAM : avertissement seulement, les images d’une animation ne sont
    // pas toutes chargées en même temps.
    for (scene, b) in budgets {
        if b.vram > crate::sprites::VRAM {
            found.push(Problem {
                severity: Severity::Warning,
                origin: Origin::Check,
                place: Place::Scene(scene.clone()),
                message: format!(
                    "{scene} · images de sprites {:.1} Ko pour 32 Ko de VRAM · réduire ou partager des sprites",
                    b.vram as f64 / 1024.
                ),
            });
        }
    }
    // Validation complète de F4 : son erreur, si elle n’est pas déjà listée.
    if let Err(e) = crate::project::code(p) {
        let place = place_of(p, &e);
        let known = found.iter().any(|f| {
            f.severity == Severity::Error
                && (f.place == place
                    || matches!((&f.place, &place), (Place::Script { name: a, .. }, Place::Script { name: b, .. }) if a == b))
        });
        if !known {
            found.push(Problem {
                severity: Severity::Error,
                origin: Origin::Check,
                place,
                message: tidy(&e),
            });
        }
    }
    if let Some(log) = log {
        found.extend(build_errors(log));
    }
    found.sort_by(|a, b| a.severity.cmp(&b.severity));
    found
}

/// Garde un problème selon le filtre de texte et le choix « erreurs seulement ».
pub fn shown(problem: &Problem, query: &str, errors_only: bool) -> bool {
    if errors_only && problem.severity != Severity::Error {
        return false;
    }
    let query = query.trim().to_lowercase();
    query.is_empty()
        || format!("{} {} {}", problem.message, problem.place.caption(), problem.origin.label())
            .to_lowercase()
            .contains(&query)
}

/// Panneau Problèmes, à côté du journal dans le panneau Compilation.
pub struct Panel {
    stack: gtk::Stack,
    list: gtk::ListBox,
    filter: gtk::SearchEntry,
    errors_only: gtk::ToggleButton,
    summary: gtk::Label,
    items: RefCell<Vec<Problem>>,
    /// Journal de la dernière compilation ratée, oublié à la suivante réussie.
    log: RefCell<Option<String>>,
    generation: Cell<u64>,
    studio: std::rc::Weak<Studio>,
    open: Box<dyn Fn(&Problem)>,
}

impl Panel {
    /// Remplace le contenu de `bottom` par « Problèmes · Journal » ;
    /// `journal` reçoit l’ancien contenu.
    pub fn install(
        st: &Rc<Studio>,
        bottom: &gtk::Box,
        journal: &gtk::Widget,
        open: impl Fn(&Problem) + 'static,
    ) -> Rc<Self> {
        let stack = gtk::Stack::new();
        stack.set_vexpand(true);
        let switcher = gtk::StackSwitcher::builder().stack(&stack).build();
        let filter = gtk::SearchEntry::builder()
            .placeholder_text("Filtrer les problèmes…")
            .hexpand(true)
            .build();
        let errors_only = gtk::ToggleButton::with_label("Erreurs seulement");
        let summary = label("", "muted");
        let head = row(8);
        head.append(&switcher);
        head.append(&summary);
        head.append(&grow());
        bottom.append(&head);
        let list = gtk::ListBox::new();
        list.add_css_class("problems");
        list.set_selection_mode(gtk::SelectionMode::Single);
        let empty = label("Aucun problème   ·   F4 vérifie tout le projet", "muted");
        empty.set_margin_top(18);
        list.set_placeholder(Some(&empty));
        let page = col(6);
        let tools = row(6);
        tools.append(&filter);
        tools.append(&errors_only);
        page.append(&tools);
        page.append(
            &gtk::ScrolledWindow::builder()
                .child(&list)
                .vexpand(true)
                .build(),
        );
        stack.add_titled(journal, Some("journal"), "Journal");
        stack.add_titled(&page, Some("problemes"), "Problèmes");
        bottom.append(&stack);
        let panel = Rc::new(Self {
            stack,
            list,
            filter,
            errors_only,
            summary,
            items: RefCell::default(),
            log: RefCell::default(),
            generation: Cell::new(0),
            studio: Rc::downgrade(st),
            open: Box::new(open),
        });
        let p = Rc::downgrade(&panel);
        panel.filter.connect_search_changed(move |_| {
            if let Some(p) = p.upgrade() {
                p.render()
            }
        });
        let p = Rc::downgrade(&panel);
        panel.errors_only.connect_toggled(move |_| {
            if let Some(p) = p.upgrade() {
                p.render()
            }
        });
        let p = Rc::downgrade(&panel);
        panel.list.connect_row_activated(move |_, r| {
            let Some(p) = p.upgrade() else { return };
            let problem = r
                .widget_name()
                .parse::<usize>()
                .ok()
                .and_then(|i| p.items.borrow().get(i).cloned());
            if let Some(problem) = problem {
                (p.open)(&problem)
            }
        });
        panel
    }

    pub fn show_problems(&self) {
        self.stack.set_visible_child_name("problemes");
    }

    pub fn show_log(&self) {
        self.stack.set_visible_child_name("journal");
    }

    /// Relit le projet ; `log` remplace le journal retenu s’il est donné.
    pub fn update(&self, p: &Value, log: Option<Option<String>>) {
        if let Some(log) = log {
            *self.log.borrow_mut() = log;
        }
        let found = collect(p, self.log.borrow().as_deref());
        *self.items.borrow_mut() = found;
        self.render();
    }

    /// Mise à jour une fois la saisie posée, pas à chaque modification.
    pub fn later(self: &Rc<Self>) {
        let turn = self.generation.get().wrapping_add(1);
        self.generation.set(turn);
        let (panel, st) = (Rc::downgrade(self), self.studio.clone());
        glib::timeout_add_local_once(Duration::from_millis(800), move || {
            let (Some(panel), Some(st)) = (panel.upgrade(), st.upgrade()) else { return };
            if panel.generation.get() != turn {
                return;
            }
            let Ok(p) = st.data.try_borrow() else { return };
            panel.update(&p, None);
        });
    }

    pub fn errors(&self) -> usize {
        self.items.borrow().iter().filter(|p| p.severity == Severity::Error).count()
    }

    fn render(&self) {
        while let Some(child) = self.list.first_child() {
            self.list.remove(&child);
        }
        let items = self.items.borrow();
        let query = self.filter.text();
        let errors_only = self.errors_only.is_active();
        for (i, problem) in items.iter().enumerate() {
            if !shown(problem, &query, errors_only) {
                continue;
            }
            let line = row(10);
            line.set_margin_top(3);
            line.set_margin_bottom(3);
            line.set_margin_start(6);
            line.set_margin_end(6);
            let icon = gtk::Image::from_icon_name(match problem.severity {
                Severity::Error => "dialog-error-symbolic",
                Severity::Warning => "dialog-warning-symbolic",
            });
            icon.add_css_class(match problem.severity {
                Severity::Error => "error",
                Severity::Warning => "warning",
            });
            let origin = label(problem.origin.label(), "muted");
            origin.set_width_chars(11);
            origin.set_xalign(0.);
            let message = label(&problem.message, "problem-text");
            message.set_hexpand(true);
            message.set_xalign(0.);
            message.set_wrap(true);
            message.set_selectable(false);
            let place = label(&problem.place.caption(), "muted");
            place.set_xalign(1.);
            line.append(&icon);
            line.append(&origin);
            line.append(&message);
            line.append(&place);
            let entry = gtk::ListBoxRow::new();
            entry.set_child(Some(&line));
            entry.set_widget_name(&i.to_string());
            entry.set_tooltip_text(Some(match problem.place {
                Place::Nowhere => "Clic ou Entrée : voir le journal",
                _ => "Clic ou Entrée : ouvrir l’endroit en cause",
            }));
            self.list.append(&entry);
        }
        let errors = items.iter().filter(|p| p.severity == Severity::Error).count();
        let warnings = items.len() - errors;
        let plural = |n: usize, word: &str| format!("{n} {word}{}", if n > 1 { "s" } else { "" });
        self.summary.set_text(&match (errors, warnings) {
            (0, 0) => "✓ Aucun problème".to_owned(),
            (e, 0) => plural(e, "erreur"),
            (0, w) => plural(w, "avertissement"),
            (e, w) => format!("{} · {}", plural(e, "erreur"), plural(w, "avertissement")),
        });
        if let Some(page) = self.stack.child_by_name("problemes") {
            self.stack.page(&page).set_title(&if items.is_empty() {
                "Problèmes".to_owned()
            } else {
                format!("Problèmes ({})", items.len())
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn patrouille() -> Value {
        serde_json::from_str(include_str!("../templates/patrouille.json")).unwrap()
    }

    #[test]
    fn places() {
        let p = patrouille();
        assert_eq!(
            place_of(&p, "jardin/World · partie.gbs · ligne 5 · variable inconnue\n    b = 1"),
            Place::Script { name: "partie".into(), line: Some(4) }
        );
        assert_eq!(
            place_of(&p, "jardin/World : vérifier speed"),
            Place::Node { scene: "jardin".into(), node: "World".into() }
        );
        assert_eq!(place_of(&p, "jardin · Parent absent"), Place::Scene("jardin".into()));
        assert_eq!(place_of(&p, "jardin/Absent : nœud incorrect"), Place::Nowhere);
        assert_eq!(place_of(&p, "Scène initiale inconnue"), Place::Nowhere);
        assert_eq!(tidy("jardin/World · partie.gbs · ligne 5 · variable inconnue\n    b = 1"), "variable inconnue");
        assert_eq!(tidy("jardin/World : vérifier speed"), "jardin/World : vérifier speed");
    }

    #[test]
    fn clean_project_has_no_error() {
        let p = patrouille();
        assert!(collect(&p, None).iter().all(|f| f.severity == Severity::Warning));
    }

    #[test]
    fn every_broken_script_is_listed() {
        let mut p = patrouille();
        p["script"]["partie"] = "extends Node2D\nvar a = 0\n\nfunc _ready():\n    b = 1\n".into();
        p["script"]["libre"] = "func _ready():\n    pass\n".into();
        let found = collect(&p, None);
        let gbs: Vec<_> = found.iter().filter(|f| f.origin == Origin::Gbs).collect();
        assert!(gbs.iter().any(|f| f.severity == Severity::Error
            && f.place == Place::Script { name: "partie".into(), line: Some(4) }
            && f.message.ends_with("jardin/World")));
        assert!(gbs.iter().any(|f| f.severity == Severity::Warning
            && f.place == Place::Script { name: "libre".into(), line: None }));
        // L’erreur de F4 sur le même script n’est pas répétée.
        assert_eq!(
            found.iter().filter(|f| matches!(&f.place, Place::Script { name, .. } if name == "partie")).count(),
            1
        );
        // Les erreurs passent avant les avertissements.
        assert_eq!(found[0].severity, Severity::Error);
    }

    #[test]
    fn invalid_node_points_to_it() {
        let mut p = patrouille();
        let node = p["scene"]["jardin"].as_object().unwrap().keys().next().unwrap().clone();
        p["scene"]["jardin"][&node]["speed"] = 99.into();
        let found = collect(&p, None);
        assert!(found.iter().any(|f| f.origin == Origin::Check
            && f.place == Place::Node { scene: "jardin".into(), node: node.clone() }));
    }

    #[test]
    fn compilation_log() {
        let log = "make: building\nsrc/main.cpp:12:3: error: 'x' was not declared\nsrc/main.cpp:12:3: error: 'x' was not declared\nError processing graphics/heros.bmp: bad palette\n";
        let found = build_errors(log);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].place, Place::Nowhere);
        assert_eq!(found[1].place, Place::Resource { kind: "sprite", name: "heros".into() });
        let p = patrouille();
        assert_eq!(collect(&p, Some(log)).iter().filter(|f| f.origin == Origin::Build).count(), 2);
    }

    #[test]
    fn filtering() {
        let problem = Problem {
            severity: Severity::Warning,
            origin: Origin::Gbs,
            place: Place::Script { name: "libre".into(), line: None },
            message: "Script attaché à aucun nœud".into(),
        };
        assert!(shown(&problem, "", false));
        assert!(shown(&problem, "LIBRE", false));
        assert!(shown(&problem, "gbs", false));
        assert!(!shown(&problem, "jardin", false));
        assert!(!shown(&problem, "", true));
    }
}
