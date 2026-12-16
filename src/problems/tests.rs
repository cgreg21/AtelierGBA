use super::*;

fn patrouille() -> Value {
    serde_json::from_str(include_str!("../../templates/patrouille.json")).unwrap()
}

#[test]
fn places() {
    let p = patrouille();
    assert_eq!(
        place_of(&p, "jardin/World · partie.gbs · ligne 5 · variable inconnue\n    b = 1"),
        Place::Script {
            name: "partie".into(),
            line: Some(4)
        }
    );
    assert_eq!(
        place_of(&p, "jardin/World : vérifier speed"),
        Place::Node {
            scene: "jardin".into(),
            node: "World".into()
        }
    );
    assert_eq!(place_of(&p, "jardin · Parent absent"), Place::Scene("jardin".into()));
    assert_eq!(place_of(&p, "jardin/Absent : nœud incorrect"), Place::Nowhere);
    assert_eq!(place_of(&p, "Scène initiale inconnue"), Place::Nowhere);
    assert_eq!(
        tidy("jardin/World · partie.gbs · ligne 5 · variable inconnue\n    b = 1"),
        "variable inconnue"
    );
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
        && f.place
            == Place::Script {
                name: "partie".into(),
                line: Some(4)
            }
        && f.message.ends_with("jardin/World")));
    assert!(gbs.iter().any(|f| f.severity == Severity::Warning
        && f.place
            == Place::Script {
                name: "libre".into(),
                line: None
            }));
    // L’erreur de F4 sur le même script n’est pas répétée.
    assert_eq!(
        found
            .iter()
            .filter(|f| matches!(&f.place, Place::Script { name, .. } if name == "partie"))
            .count(),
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
        && f.place
            == Place::Node {
                scene: "jardin".into(),
                node: node.clone()
            }));
}

#[test]
fn compilation_log() {
    let log = "make: building\nsrc/main.cpp:12:3: error: 'x' was not declared\nsrc/main.cpp:12:3: error: 'x' was not declared\nError processing graphics/heros.bmp: bad palette\n";
    let found = build_errors(log);
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].place, Place::Nowhere);
    assert_eq!(
        found[1].place,
        Place::Resource {
            kind: "sprite",
            name: "heros".into()
        }
    );
    let p = patrouille();
    assert_eq!(
        collect(&p, Some(log))
            .iter()
            .filter(|f| f.origin == Origin::Build)
            .count(),
        2
    );
}

#[test]
fn filtering() {
    let problem = Problem {
        severity: Severity::Warning,
        origin: Origin::Gbs,
        place: Place::Script {
            name: "libre".into(),
            line: None,
        },
        message: "Script attaché à aucun nœud".into(),
    };
    assert!(shown(&problem, "", false));
    assert!(shown(&problem, "LIBRE", false));
    assert!(shown(&problem, "gbs", false));
    assert!(!shown(&problem, "jardin", false));
    assert!(!shown(&problem, "", true));
}
