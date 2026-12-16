use super::*;

fn texts(f: &Found) -> Vec<&str> {
    f.items.iter().map(|i| i.text.as_str()).collect()
}

#[test]
fn contextual() {
    let p: Value = serde_json::from_str(include_str!("../../templates/sommet.json")).unwrap();
    let f = suggestions(&p, "course", 0, "    if $Hero.is", &[]);
    assert_eq!(f.token, "$Hero.is");
    assert_eq!(texts(&f)[0], "$Hero.is_on_floor()");
    assert_eq!(
        texts(&suggestions(&p, "course", 0, "if $./Hero.is", &[]))[0],
        "$./Hero.is_on_floor()"
    );
    let f = suggestions(&p, "course", 0, "func _on_", &[]);
    let mut first: Vec<&str> = texts(&f).into_iter().take(4).collect();
    first.sort();
    assert_eq!(
        first,
        [
            "func _on_Arrivee_body_entered():",
            "func _on_Guide_finished():",
            "func _on_Hero_hurt():",
            "func _on_Hero_picked():"
        ]
    );
    assert!(f
        .items
        .iter()
        .all(|i| i.kind == "récepteur" || !i.text.starts_with("func _on_")));
    assert!(suggestions(&p, "rejouer", 0, "$Hero.", &[]).items.is_empty());
    // Approximatif : les initiales suffisent.
    assert_eq!(
        texts(&suggestions(&p, "course", 0, "    $Hero.iof", &[]))[0],
        "$Hero.is_on_floor()"
    );
    // Un choix récent passe devant.
    assert_eq!(
        texts(&suggestions(&p, "course", 0, "    $Hero.h", &[]))[0],
        "$Hero.hurt"
    );
    let recent = ["$Hero.health".to_owned()];
    assert_eq!(
        texts(&suggestions(&p, "course", 0, "    $Hero.h", &recent))[0],
        "$Hero.health"
    );
}

#[test]
fn inside_strings() {
    let p: Value = serde_json::from_str(include_str!("../../templates/sommet.json")).unwrap();
    let f = suggestions(&p, "course", 0, "    if Input.is_action_pressed(\"ga", &[]);
    assert!(f.quoted);
    assert_eq!(f.token, "ga");
    assert_eq!(texts(&f), ["gauche"]);
    let f = suggestions(&p, "course", 0, "    change_scene(\"", &[]);
    assert!(!f.items.is_empty() && f.items.iter().all(|i| i.kind == "scène"));
    assert_eq!(string_context("x = \"a\" + f(\"b"), Some(("f".into(), "b".into())));
    assert_eq!(
        string_context("$Hero.play(\"co"),
        Some(("$Hero.play".into(), "co".into()))
    );
    assert_eq!(string_context("x = \"a\""), None);
}

#[test]
fn scoring() {
    assert!(score("points", "po").unwrap() > score("position.x", "po").unwrap() - 100);
    assert!(score("points", "Po").is_some());
    assert!(score("points", "points").is_none());
    assert!(score("is_on_floor()", "iof").is_some());
    assert!(score("is_on_floor()", "sof").is_none());
    assert!(score("isOnFloor", "iof").is_some());
    assert!(score("$Hero.health", "$Hero.h").unwrap() > score("$Hero.health", "$Hero.lth").unwrap_or(-1000));
    assert!(score("$Hero.health", "$Zone.h").is_none());
    assert!(score("abc", "abc").is_none());
    assert!(score("abcdef", "abc").unwrap() > score("a_b_c", "abc").unwrap());
}

#[test]
fn snippets() {
    assert_eq!(expand("gain("), ("gain()".into(), (5, 5)));
    assert_eq!(expand("for i in range(3):"), ("for i in range(3):".into(), (15, 16)));
    assert_eq!(
        expand("butin.emit(total, vies)"),
        ("butin.emit(total, vies)".into(), (11, 22))
    );
    assert_eq!(expand("fin.emit()"), ("fin.emit()".into(), (10, 10)));
    assert_eq!(expand("Save.best()"), ("Save.best()".into(), (11, 11)));
}

#[test]
fn scope() {
    let src = "var a = 1\nfunc f(x, n: int):\n    for i in range(n):\n        pass\nfunc g():\n    pass\n";
    assert_eq!(locals(src, 3), ["i", "x", "n"]);
    assert!(locals(src, 5).is_empty());
    assert!(locals(src, 0).is_empty());
    let item = Item {
        text: "f(".into(),
        kind: "fonction",
    };
    assert_eq!(describe(src, &item).unwrap(), "func f(x, n: int):   ·   ligne 2");
    let item = Item {
        text: "change_scene(\"fin\")".into(),
        kind: "scène",
    };
    assert!(describe(src, &item).unwrap().starts_with("change_scene"));
}
