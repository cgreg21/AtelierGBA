//! Scripts de `tests/*.gbs` exécutés dans mGBA : résultats rangés par `Save.set`,
//! puis traces de `print()` dans le journal F7.
use super::essai::*;
use serde_json::Value;
#[test]
#[ignore = "mGBA"]
fn await_functions_in_mgba() {
    let p = partie(include_str!("../../tests/attente.gbs"));
    check(&p, &[], &[26, 13, 17, 111], &["partie.gbs:28 print double  ·  26"]);
}
#[test]
#[ignore = "mGBA"]
fn await_receivers_in_mgba() {
    // Les émissions pendant l’attente ne modifient ni les paramètres ni le nombre d’appels.
    let p = partie(include_str!("../../tests/reception.gbs"));
    check(&p, &[], &[1, 2, 111], &["partie.gbs:24 print fin  ·  111"]);
}
#[test]
#[ignore = "mGBA"]
fn await_receiver_parameters_in_mgba() {
    let p = partie(include_str!("../../tests/reception-parametres.gbs"));
    let slots = [12, 12, 14, 16, 16, 20, 34, 0, 2, 2];
    check(&p, &[], &slots, &["partie.gbs:37 print parametre  ·  7"]);
}
#[test]
#[ignore = "mGBA"]
fn cross_recursion_in_mgba() {
    let p = partie(include_str!("../../tests/croisee.gbs"));
    check(&p, &[], &[1, 0, 66, 6, 0, 1, 15], &[]);
}
#[test]
#[ignore = "mGBA"]
fn words_in_mgba() {
    let p = partie(include_str!("../../tests/mots.gbs"));
    let traces = [
        "partie.gbs:26 print Bonjour pomme n=4",
        "partie.gbs:27 print pos(1, 2)",
        "partie.gbs:28 print vies  ·  3",
    ];
    check(&p, &[], &[4, 1, 3, 1, 7, 1, 11, 12], &traces);
}
#[test]
#[ignore = "mGBA"]
fn texts_in_mgba() {
    let p = partie(include_str!("../../tests/textes.gbs"));
    let slots = [1, 1, 1, 1, 6, 1, 1, 80, 1, 1, 1, 1, 36, 5, 1, 1, 1, 1, 1];
    check(&p, &[], &slots, &[]);
}
#[test]
#[ignore = "mGBA"]
fn vectors_in_mgba() {
    // Droite et bas tenus : une diagonale pour Input.get_vector.
    let p = partie(include_str!("../../tests/vecteurs.gbs"));
    let slots = [5, 61, 500, 46, 28, 1, 175, 25, 15, 9, 1, 7, 15, 18, 19, 9, 3, 71, 2];
    check(&p, &[RIGHT, DOWN], &slots, &["partie.gbs:51 print vitesse  ·  21"]);
}
#[test]
#[ignore = "mGBA"]
fn functions_in_mgba() {
    let p = partie(include_str!("../../tests/fonctions.gbs"));
    let slots = [720, 55, 64, 5, 7, 14, 8, 29, 40];
    check(&p, &[], &slots, &["partie.gbs:41 print etape  ·  29"]);
}
#[test]
#[ignore = "mGBA"]
fn nodes_in_mgba() {
    let mut p = partie(include_str!("../../tests/noeuds.gbs"));
    let mut root = p["scene"]["victoire"]["World"].clone();
    root["script"] = "projectile".into();
    p["scene"]["balle"] = serde_json::json!({ "Balle": root });
    p["script"]["projectile"] = include_str!("../../tests/projectile.gbs").into();
    let slots = [3, 2, 1, 2, 1, 1, 3, 3, 1, 24];
    check(&p, &[], &slots, &["partie.gbs:65 print fin  ·  1"]);
}
#[test]
#[ignore = "mGBA"]
fn gdscript_in_mgba() {
    let p = partie(include_str!("../../tests/gdscript.gbs"));
    let slots = [5, 10, 23, 90, 9, 1, 7, 2, 1];
    check(&p, &[], &slots, &["partie.gbs:49 print compte  ·  5"]);
}
#[test]
#[ignore = "mGBA"]
fn data_in_mgba() {
    let p = partie(include_str!("../../tests/donnees.gbs"));
    let slots = [5, 24, 60, 42, 73, 11, 8, 1, 32, 0, 15, 1, 7, 1, 44, 40, 2, 12];
    check(&p, &[], &slots, &["partie.gbs:58 print sac  ·  2"]);
}
/// Une scène hérite d’une autre sur deux niveaux ; chaque instance garde ses réglages.
#[test]
#[ignore = "mGBA"]
fn inherited_scenes_in_mgba() {
    use serde_json::json;
    let mut p = partie(include_str!("../../tests/heritage.gbs"));
    p["script"]["patrouille"] = "extends Enemy2D\n@export var bonus = 1\nfunc _ready():\n    self.x = bonus\n    \
        $./Horloge.restart()\nfunc _on_Horloge_timeout():\n    self.x += 10\n    $./Horloge.restart()\n"
        .into();
    p["script"]["horloge"] = "extends Timer\n@export var attente = 3\nfunc _ready():\n    self.x = attente\n".into();
    let node = |kind: &str| {
        json!({"type": kind, "parent": "Garde", "asset": "", "script": "", "x": 0, "y": 0, "speed": 2, "radius": 8,
               "tiles": [], "sequence": "", "text": "BASE", "counter": false, "frames": 60, "visible": true})
    };
    let base = &mut p["scene"]["ennemi"];
    base["Garde"]["exports"] = json!({"bonus": 1});
    base["Garde"]["travel"] = 0.into();
    base["Horloge"]["script"] = "horloge".into();
    base["Insigne"] = node("Sprite2D");
    base["Insigne"]["asset"] = base["Garde"]["asset"].clone();
    base["Message"] = node("Label");
    // Racine d’une scène qui instancie `scene`, puis ses réglages.
    let heir = |scene: &str, changes: Value| {
        let mut n = node("Node2D");
        n["parent"] = "".into();
        n["instance"] = scene.into();
        n["editable"] = true.into();
        n.as_object_mut().unwrap().extend(changes.as_object().unwrap().clone());
        n
    };
    p["scene"]["chef"] = json!({
        "Garde": heir("ennemi", json!({"overrides": {"travel": 0}, "exports": {"bonus": 3},
                                       "inner": {"Horloge": {"frames": 12}, "Message": {"text": "CHEF"}}})),
        "Aura": node("Node2D"),
    });
    p["scene"]["elite"] = json!({
        "Garde": heir("chef", json!({"overrides": {}, "exports": {"bonus": 5},
                                     "inner": {"Horloge": {"frames": 8}, "Insigne": {"rotation": 30}}})),
    });
    let jardin = p["scene"]["jardin"].as_object_mut().unwrap();
    for n in jardin.values_mut().filter(|n| n["instance"] == "ennemi") {
        n["exports"] = json!({});
    }
    jardin["Garde"]["instance"] = "elite".into();
    jardin["Garde"]["editable"] = true.into();
    jardin["Garde"]["exports"] = json!({"bonus": 7});
    jardin["Garde"]["inner"] =
        json!({"Horloge": {"frames": 6, "exports": {"attente": 7}}, "Message": {"text": "LOCAL"}});
    jardin["Veilleur"]["instance"] = "elite".into();
    check(&p, &[], &[77, 55, 30, 1, 7], &["partie.gbs:12 print heritage  ·  77"]);
}
