use super::*;
use crate::{scene, script};
use serde_json::json;
#[test]
fn log_locations() {
    assert_eq!(
        location("#00042   partie.gbs:12 butin.emit  ·  0"),
        Some(("partie", 12))
    );
    assert_eq!(
        location("jardin/World · partie.gbs · ligne 4 · erreur"),
        Some(("partie", 4))
    );
    assert_eq!(location("#00042   World_butin  ·  30"), None);
    assert_eq!(location("x.gbs:0"), None);
}
fn fixture() -> Value {
    let mut nodes = scene::empty();
    nodes["Hero"] = scene::node("Player2D", "World");
    nodes["Bip"] = scene::node("AudioPlayer", "Hero");
    nodes["Other"] = scene::node("Node2D", "World");
    nodes["World"]["script"] = "logic".into();
    json!({"scene":{"level":nodes},"script":{"logic":"extends Node2D\nfunc _ready():\n    $Hero.x = $./Hero.x # $Hero\n    $Hero/Bip.play()\nfunc _on_Hero_hurt():\n    pass\n"}})
}
#[test]
fn paths() {
    let p = fixture();
    let t = &p["scene"]["level"];
    assert_eq!(expand(t, "Other", "$../Hero/Bip.play()").unwrap(), "$Bip.play()");
    assert!(expand(t, "World", "$../Hero.x").is_err());
    assert_eq!(
        expand(t, "Hero", "$./Bip.play() # $Gone").unwrap(),
        "$Bip.play() # $Gone"
    );
    assert_eq!(expand(t, "World", r#""$Gone""#).unwrap(), r#""$Gone""#);
    assert!(script::compile(&p, t, "World", p["script"]["logic"].as_str().unwrap()).is_ok());
}
#[test]
fn rename_and_conflict() {
    let mut p = fixture();
    let next = rename(&p["scene"]["level"], "Hero", "Alex").unwrap();
    assert_eq!(next["Bip"]["parent"], "Alex");
    let edits = plan(&p, "level", &next, Some(("Hero", "Alex"))).unwrap();
    let src = &edits[0].after;
    assert!(
        src.contains("$Alex.x = $./Alex.x # $Hero")
            && src.contains("_on_Alex_hurt")
            && src.contains("$./Alex/Bip.play()")
    );
    assert!(script::compile(&p, &next, "World", src).is_ok());
    p["scene"]["second"] = p["scene"]["level"].clone();
    assert!(plan(&p, "level", &next, Some(("Hero", "Alex")))
        .unwrap_err()
        .contains("partagé"));
}
#[test]
fn move_delete() {
    let p = fixture();
    let mut next = p["scene"]["level"].clone();
    next["Bip"]["parent"] = "Other".into();
    assert!(plan(&p, "level", &next, None).unwrap()[0]
        .after
        .contains("$./Other/Bip"));
    next.as_object_mut().unwrap().shift_remove("Bip");
    assert!(plan(&p, "level", &next, None).is_err());
}
#[test]
fn error_location() {
    assert_eq!(
        diagnostic("Erreur · jardin/Hero · test.gbs · ligne 12 · erreur\n    pass"),
        Some(("test", 12))
    );
}
