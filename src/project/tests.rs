use super::*;
#[test]
fn picross_fixture() {
    let p: Value = serde_json::from_str(include_str!("../../tests/picross.json")).unwrap();
    validate(&p).unwrap();
    let cpp = code(&p).unwrap();
    assert!(cpp.contains("Picross 5x5"));
}
#[test]
fn moteur_gba_ou_refus() {
    let mut p: Value = serde_json::from_str(include_str!("../../templates/relais.json")).unwrap();
    validate(&p).unwrap();
    p["moteur"] = Value::from("gba");
    validate(&p).unwrap();
    p["moteur"] = Value::from("snes");
    assert!(validate(&p).unwrap_err().contains("snes"));
    assert!(code(&p).is_err());
}
#[test]
fn demo() {
    let mut p: Value = serde_json::from_str(include_str!("../../tests/orbite.json")).unwrap();
    assert!(code(&p).unwrap().contains("right_held"));
    assert_eq!(crate::tracker::module(&p["musique"]["orbite"]).len(), 1084 + 1024 + 3 * 32);
    assert_eq!(wav(&bytes(&p["son"]["laser"]), false).len(), 5164);
    p["script"]["depart"] = Value::from("# test\ntenir haut vide 0 1");
    assert!(code(&p).unwrap_err().contains("ligne 2"));
    assert!(!valid("../bad"));
}
