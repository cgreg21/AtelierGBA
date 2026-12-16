use super::*;
use serde_json::{json, Value};
fn demo() -> Value {
    serde_json::from_str(include_str!("../../tests/scenes.json")).unwrap()
}
#[test]
fn hierarchy() {
    let mut p = demo();
    assert!(code(&p).unwrap().contains("&n_Bonus"));
    p["scene"]["niveau"]["Bonus"]["parent"] = json!("Etoile");
    assert!(validate(&p).is_err());
}
#[test]
fn diagnostics() {
    let mut p = demo();
    for bad in [
        "$Absent.hide()",
        "change_scene(\"absent\")",
        "$Joueur.visible = 2",
        "$Joueur.play()",
    ] {
        p["script"]["depart"] = json!(format!("func _ready():\n    {bad}"));
        assert!(code(&p).unwrap_err().contains("ligne 2"));
    }
}
#[test]
fn arrivals_and_fades() {
    for template in [
        include_str!("../../templates/relais.json"),
        include_str!("../../templates/sommet.json"),
        include_str!("../../templates/aventure.json"),
    ] {
        let p: Value = serde_json::from_str(template).unwrap();
        let cpp = code(&p).unwrap();
        assert!(!cpp.contains("scene_arrival") && !cpp.contains("atelier_fade"));
    }
    let mut p: Value = serde_json::from_str(include_str!("../../templates/relais.json")).unwrap();
    let course = p["script"]["course"]
        .as_str()
        .unwrap()
        .replace("change_scene(\"vallee\")", "fade_to_scene(\"vallee\", \"Drapeau\")");
    p["script"]["course"] = json!(course);
    let cpp = code(&p).unwrap();
    let k = crate::script::arrival_index(&p, "vallee", "Drapeau").unwrap();
    assert!(cpp.contains(&format!("next=2;scene_arrival={k};scene_fade=true;")));
    assert!(cpp.contains(&format!("case {k}:n_Hero.x+=n_Drapeau.wx()-n_Hero.wx();")));
    assert!(cpp.contains("atelier_fade_step();bn::core::update();\n}atelier_fade_out();return next;"));
    assert_eq!(cpp.matches("scene_arrival=-1;}").count(), 1);
    for (bad, message) in [
        (
            "change_scene(\"vallee\", \"Absent\")",
            "point d’arrivée absent · vallee/Absent",
        ),
        ("change_scene(\"bravo\", \"Robot\")", "bravo · aucun Player2D"),
        ("fade_to_scene(\"nulle\")", "scène absente · nulle"),
        ("change_scene(vallee)", "entre guillemets"),
    ] {
        p["script"]["course"] = json!(course.replace("fade_to_scene(\"vallee\", \"Drapeau\")", bad));
        let e = code(&p).unwrap_err();
        assert!(e.contains(message) && e.contains("ligne"), "{bad} · {e}");
    }
}
#[test]
fn movement() {
    let mut p = demo();
    p["script"]["depart"]=json!("extends Node2D\nvar speed = 42\nfunc _process(delta):\n    if Input.is_action_pressed(\"droite\") and $Joueur.visible:\n        $Joueur.position.x += speed * delta\n    else:\n        $Joueur.hide()");
    assert!(code(&p).unwrap().contains("v_World_speed *"));
}
