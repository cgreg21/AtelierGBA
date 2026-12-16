use super::*;
fn demo() -> Value {
    serde_json::from_str(include_str!("../../tests/atelier04.json")).unwrap()
}
#[test]
fn map_and_animation() {
    let mut p = demo();
    let cpp = crate::project::code(&p).unwrap();
    for expected in [
        "blocked(n_Carte",
        "spr_Joueur.set_item",
        "cap_Score.draw",
        "fn_World_collecter()",
    ] {
        assert!(cpp.contains(expected))
    }
    p["scene"]["niveau"]["Carte"]["tiles"][0] = Value::from("!inconnu");
    assert!(crate::project::code(&p).unwrap_err().contains("tuile inconnue"));
}
#[test]
fn functions() {
    let mut p = demo();
    p["script"]["depart"]=Value::from("extends Node2D\nvar somme = 0\nfunc compter():\n    for i in range(5):\n        somme += i\nfunc _ready():\n    compter()\n    if somme == 0:\n        pass\n    elif somme == 10:\n        $Score.value = somme\n    else:\n        $Score.hide()");
    let cpp = crate::project::code(&p).unwrap();
    assert!(cpp.contains("else if"));
    assert!(cpp.contains("loop_i<5"));
    p["script"]["depart"] = Value::from("func _ready():\n    for i in range(129):\n        pass");
    assert!(crate::project::code(&p).unwrap().contains("loop_i<129"));
}
