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
        Some(_) => first
            .split_once(".gbs · ligne ")
            .map(|(_, r)| r)
            .and_then(|r| r.split_once(" · "))
            .map(|(_, m)| m),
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
                    place: Place::Script {
                        name: name.clone(),
                        line,
                    },
                    message: format!("{message} · {place}"),
                }),
                crate::assist::Diagnosis::Unattached => found.push(Problem {
                    severity: Severity::Warning,
                    origin: Origin::Gbs,
                    place: Place::Script {
                        name: name.clone(),
                        line: None,
                    },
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
        || format!(
            "{} {} {}",
            problem.message,
            problem.place.caption(),
            problem.origin.label()
        )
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

#[cfg(test)]
mod tests;

mod panel;
