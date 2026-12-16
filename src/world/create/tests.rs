use super::*;
fn project() -> Value {
    serde_json::json!({"scene":{"test":scene::empty()},"sprite":{"robot":[]},"son":{},"musique":{}})
}
#[test]
fn catalog_and_search() {
    for kind in scene::TYPES {
        let (category, text) = description(kind);
        assert!(CATEGORIES.contains(&category) && !text.is_empty(), "{kind}");
        assert_eq!(results(kind, "Tous")[0], kind);
    }
    assert_eq!(results("", "Audio"), ["AudioPlayer", "MusicPlayer"]);
    assert!(results("gravite saut", "Tous").contains(&"Platformer2D"));
    assert!(results("Camera", "Audio").is_empty());
    assert!(results("introuvable", "Tous").is_empty());
}
#[test]
fn names_and_creation_are_validated_without_mutation() {
    let mut p = project();
    let old = p.clone();
    for name in [
        "",
        "World",
        "9Hero",
        "étoile",
        "Nœud",
        "un_nom_beaucoup_trop_long_pour_la_gba",
    ] {
        assert!(prepare(&p, "test", "World", "Sprite2D", name).is_err());
    }
    assert!(prepare(&p, "test", "Absent", "Sprite2D", "Hero").is_err());
    assert!(prepare(&p, "test", "World", "Absent", "Hero").is_err());
    let nodes = prepare(&p, "test", "World", "Sprite2D", "Sprite2D").unwrap();
    assert_eq!(p, old);
    assert_eq!(nodes["Sprite2D"]["asset"], "robot");
    assert_eq!(available_name(&nodes, "Sprite2D"), "Sprite2D2");
    p["scene"]["test"] = nodes;
    for i in 2..64 {
        p["scene"]["test"][format!("N{i}")] = scene::node("Node2D", "World");
    }
    assert!(prepare(&p, "test", "World", "Timer", "Horloge")
        .unwrap_err()
        .contains("64"));
}
#[test]
fn change_type_keeps_the_node_and_checks_scripts() {
    let mut p = project();
    p["start"] = "test".into();
    p["scene"]["test"] = prepare(&p, "test", "World", "Sprite2D", "Hero").unwrap();
    p["scene"]["test"]["Hero"]["x"] = 40.into();
    let next = retype(&p, "test", "Hero", "AnimatedSprite2D").unwrap();
    assert_eq!(next["Hero"]["type"], "AnimatedSprite2D");
    assert_eq!(next["Hero"]["x"], 40);
    assert_eq!(next["Hero"]["asset"], "robot");
    let next = retype(&p, "test", "Hero", "Timer").unwrap();
    assert_eq!(next["Hero"]["asset"], "");
    assert!(retype(&p, "test", "Hero", "Sprite2D").is_err());
    assert!(retype(&p, "test", "Hero", "Node").is_err());
    assert!(retype(&p, "test", "Hero", "TileMap").is_err());
    p["script"] = serde_json::json!({"hero": "extends Sprite2D\n"});
    p["scene"]["test"]["Hero"]["script"] = "hero".into();
    scene::code(&p).unwrap();
    {
        assert!(retype(&p, "test", "Hero", "AnimatedSprite2D").is_ok());
        assert!(retype(&p, "test", "Hero", "Label").unwrap_err().contains("extends"));
    }
}
#[test]
fn tile_layers_and_special_defaults_are_preserved() {
    let mut p = project();
    for (i, layer) in ["terrain", "fond", "avant"].into_iter().enumerate() {
        let name = format!("Carte{i}");
        p["scene"]["test"] = prepare(&p, "test", "World", "TileMap", &name).unwrap();
        assert_eq!(p["scene"]["test"][&name]["layer"], layer);
    }
    assert!(prepare(&p, "test", "World", "TileMap", "Carte4").is_err());
    for (kind, field, value) in [
        ("Path2D", "path", "0,0 64,0"),
        ("ChoiceMenu", "text", "Oui|Non"),
        ("HealthBar", "text", "##########"),
    ] {
        assert_eq!(
            prepare(&p, "test", "World", kind, "Nouveau").unwrap()["Nouveau"][field],
            value
        );
    }
}
