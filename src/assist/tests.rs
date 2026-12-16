use super::*;

const SRC: &str = "extends Node2D\nsignal butin(total, vies)\nvar points = 0 # points du joueur\n@export var vitesse = 2\n\nfunc gain(pieces, double: bool):\n    if double:\n        return pieces * 2\n    return pieces\n\nfunc _process(delta):\n    points += gain(points, true)\n    butin.emit(points, 3)\n    $Hero.x += vitesse # \"points\" en commentaire\n";

#[test]
fn words_under_cursor() {
    assert_eq!(word_at("    points += 1", 6), Some((4, 10, "points".into())));
    assert_eq!(word_at("    points += 1", 10), Some((4, 10, "points".into())));
    assert_eq!(word_at("    points += 1", 11), None);
    assert_eq!(word_at("$Hero.x", 2), Some((1, 5, "Hero".into())));
    assert_eq!(word_at("é points", 3), Some((2, 8, "points".into())));
    assert_eq!(word_at("x = 12", 5), None);
}

#[test]
fn definitions_and_references() {
    assert_eq!(definition(SRC, "points"), Some(2));
    assert_eq!(definition(SRC, "vitesse"), Some(3));
    assert_eq!(definition(SRC, "gain"), Some(5));
    assert_eq!(definition(SRC, "butin"), Some(1));
    assert_eq!(definition(SRC, "absent"), None);
    let refs = references(SRC, "points");
    assert_eq!(refs.iter().map(|r| r.0).collect::<Vec<_>>(), vec![2, 11, 11, 12]);
    assert_eq!(refs[1], (11, 4, 10));
    assert!(references(SRC, "pieces").iter().all(|r| (5..=8).contains(&r.0)));
    assert_eq!(references(SRC, "Hero"), vec![(13, 5, 9)]);
}

#[test]
fn signatures_follow_the_cursor() {
    let s = signature(SRC, "    points += gain(points, ").unwrap();
    assert_eq!(s.name, "gain");
    assert_eq!(s.params, vec!["pieces", "double: bool"]);
    assert_eq!(s.active, 1);
    assert_eq!(s.returns, Some("valeur"));
    assert!(s.markup().contains("<b>double: bool</b>"));
    let s = signature(SRC, "    butin.emit(").unwrap();
    assert_eq!((s.params.len(), s.active), (2, 0));
    let s = signature(SRC, "    if $Zone.overlaps(").unwrap();
    assert_eq!(s.returns, Some("booléen"));
    let s = signature(SRC, "    change_scene(\"a,b\", ").unwrap();
    assert_eq!(s.active, 1);
    assert!(signature(SRC, "    gain(1, 2)").is_none());
    assert!(signature(SRC, "    x = (1 + ").is_none());
    let s = signature(SRC, "    gain(f(1, 2), ").unwrap();
    assert_eq!(s.active, 1);
}

#[test]
fn hover_help() {
    assert_eq!(
        hover(SRC, 11, 15).unwrap(),
        "func gain(pieces, double: bool) → valeur   ·   ligne 6"
    );
    assert_eq!(hover(SRC, 11, 5).unwrap(), "var points = 0   ·   ligne 3");
    assert_eq!(hover(SRC, 12, 6).unwrap(), "signal butin(total, vies)   ·   ligne 2");
    assert_eq!(hover(SRC, 13, 6).unwrap(), "$Hero · nœud de la scène");
    assert!(hover(SRC, 10, 16).unwrap().starts_with("delta"));
    assert!(hover(SRC, 12, 12).unwrap().starts_with("signal.emit"));
    assert_eq!(hover(SRC, 2, 20), None);
    assert_eq!(hover(SRC, 13, 30), None);
    assert_eq!(hover(SRC, 4, 0), None);
}

#[test]
fn breakpoints_only_on_traced_lines() {
    let src = "signal fin\nfunc _on_Hero_picked():\n    fin.emit()\n    $Bip.play()\n    change_scene(\"victoire\") # bravo\n    Save.checkpoint()\n    $Record.value = Save.best()\n";
    let lines: Vec<usize> = (0..8).filter(|l| breakable(src, *l)).collect();
    assert_eq!(lines, vec![1, 2, 4, 5]);
}

#[test]
fn diagnosis_points_to_the_line() {
    let mut p: Value = serde_json::from_str(include_str!("../../templates/patrouille.json")).unwrap();
    assert!(matches!(diagnose(&p, "partie"), Diagnosis::Valid { nodes: 1 }));
    p["script"]["partie"] = "extends Node2D\nvar a = 0\n\nfunc _ready():\n    b = 1\n".into();
    match diagnose(&p, "partie") {
        Diagnosis::Error { line, place, .. } => {
            assert_eq!(line, Some(4));
            assert_eq!(place, "jardin/World");
        }
        other => panic!("{other:?}"),
    }
    p["script"]["libre"] = "func _ready():\n    pass\n".into();
    assert_eq!(diagnose(&p, "libre"), Diagnosis::Unattached);
}
