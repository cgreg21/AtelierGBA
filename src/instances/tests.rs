use super::*;
fn demo() -> Value {
    let mut p: Value = serde_json::from_str(include_str!("../../templates/luciole.json")).unwrap();
    p["script"]["patrouille"]="extends Enemy2D\nvar ticks = 0\nfunc _ready():\n    $./Clock.restart()\nfunc _on_Clock_timeout():\n    ticks += 1\n    self.x += 1\n".into();
    p["scene"]["jardin"]["Garde"]["script"] = "patrouille".into();
    p["scene"]["jardin"]["Clock"] = scene::node("Timer", "Garde");
    p
}
#[test]
fn editable_children_make_local_and_inherit() {
    let mut p = demo();
    let (host, source) = extract(&p, "jardin", "Garde", "ennemi").unwrap();
    p["scene"]["jardin"] = host;
    p["scene"]["ennemi"] = source;
    // Sans « Enfants modifiables », l’enfant interne est anonyme.
    let flat = expand(&p, "jardin", false).unwrap();
    assert!(flat.nodes["Clock"].is_null());
    p["scene"]["jardin"]["Garde"]["editable"] = true.into();
    p["scene"]["jardin"]["Garde"]["inner"] = serde_json::json!({"Clock": {"x": 12, "visible": false}});
    let flat = expand(&p, "jardin", false).unwrap();
    assert_eq!(flat.nodes["Clock"]["x"], 12);
    assert_eq!(flat.nodes["Clock"]["visible"], false);
    assert_eq!(flat.sources["Clock"], ("Garde".to_owned(), "Clock".to_owned()));
    p["scene"]["jardin"]["Garde"]["inner"]["Clock"]["x"] = "loin".into();
    assert!(expand(&p, "jardin", false).is_err());
    p["scene"]["jardin"]["Garde"]["inner"]["Clock"]["x"] = 12.into();
    // Rendre local : la branche revient dans la scène, surcharges comprises.
    let local = make_local(&p, "jardin", "Garde").unwrap();
    assert!(local["Garde"]["instance"].is_null());
    assert_eq!(local["Garde"]["type"], "Enemy2D");
    assert_eq!(local["Clock"]["parent"], "Garde");
    assert_eq!(local["Clock"]["x"], 12);
    let names = order(&local).unwrap();
    assert_eq!(
        names.iter().position(|n| n == "Clock"),
        names.iter().position(|n| n == "Garde").map(|i| i + 1)
    );
    // Scène héritée : racine instance, enfants modifiables, nœuds ajoutés.
    let mut nodes = inherit(&p, "ennemi", "chef").unwrap();
    assert_eq!(nodes["Garde"]["instance"], "ennemi");
    nodes["Aura"] = scene::node("Sprite2D", "Garde");
    nodes["Aura"]["asset"] = p["sprite"].as_object().unwrap().keys().next().unwrap().clone().into();
    p["scene"]["chef"] = nodes;
    let flat = expand(&p, "chef", true).unwrap();
    assert_eq!(flat.nodes["Garde"]["type"], "Enemy2D");
    assert_eq!(flat.nodes["Clock"]["parent"], "Garde");
    assert_eq!(flat.nodes["Aura"]["parent"], "Garde");
    let cpp = crate::scene::code(&p).unwrap();
    assert!(cpp.contains("n_Aura"), "scène héritée compilée");
    assert!(inherit(&p, "chef", "souschef").is_ok());
    assert!(insert(&p, "jardin", "World", "chef", "Chef").is_ok());
    assert!(inherit(&p, "ennemi", "jardin").is_err());
}
#[test]
fn inheritance_chain_keeps_overrides_sources_and_scripts() {
    let mut p = demo();
    let (host, source) = extract(&p, "jardin", "Garde", "ennemi").unwrap();
    p["scene"]["jardin"] = host;
    p["scene"]["ennemi"] = source;
    p["scene"]["ennemi"]["Badge"] = scene::node("Label", "Garde");
    p["script"]["clock"] = "extends Timer\n@export var attente = 3\nfunc _ready():\n    self.x = attente\n".into();
    p["scene"]["ennemi"]["Clock"]["script"] = "clock".into();
    p["scene"]["chef"] = inherit(&p, "ennemi", "chef").unwrap();
    p["scene"]["chef"]["Garde"]["overrides"]["damage"] = 4.into();
    p["scene"]["chef"]["Garde"]["inner"] =
        serde_json::json!({"Clock":{"frames":20,"exports":{"attente":5}},"Badge":{"text":"CHEF"}});
    p["scene"]["chef"]["Aura"] = scene::node("Node2D", "Garde");
    p["scene"]["elite"] = inherit(&p, "chef", "elite").unwrap();
    p["scene"]["elite"]["Garde"]["inner"]["Clock"]["frames"] = 30.into();
    p["scene"]["jardin"]["Garde"]["instance"] = "elite".into();
    p["scene"]["jardin"]["Garde"]["editable"] = true.into();
    p["scene"]["jardin"] = with_inner(&p, "jardin", "Garde", "Clock", "frames", Some(40.into())).unwrap();
    let flat = expand(&p, "jardin", true).unwrap();
    assert_eq!(flat.nodes["Clock"]["frames"], 40);
    assert_eq!(flat.nodes["Clock"]["exports"]["attente"], 5);
    assert_eq!(flat.nodes["Badge"]["text"], "CHEF");
    assert_eq!(flat.nodes["Garde"]["damage"], 4);
    assert_eq!(flat.sources["Clock"], ("Garde".into(), "Clock".into()));
    assert_eq!(flat.nodes["Aura"]["parent"], "Garde");
    p["scene"]["jardin"] = with_inner(&p, "jardin", "Garde", "Clock", "frames", None).unwrap();
    assert_eq!(expand(&p, "jardin", false).unwrap().nodes["Clock"]["frames"], 30);
    p["scene"]["elite"]["Garde"]["inner"]["Clock"]
        .as_object_mut()
        .unwrap()
        .shift_remove("frames");
    assert_eq!(expand(&p, "jardin", false).unwrap().nodes["Clock"]["frames"], 20);
    p["scene"]["chef"]["Garde"]["inner"]["Clock"]
        .as_object_mut()
        .unwrap()
        .shift_remove("frames");
    p["scene"]["ennemi"]["Clock"]["frames"] = 17.into();
    assert_eq!(expand(&p, "jardin", false).unwrap().nodes["Clock"]["frames"], 17);
    p["scene"]["jardin"] = insert(&p, "jardin", "World", "elite", "Second").unwrap();
    let flat = expand(&p, "jardin", true).unwrap();
    let second_clock = flat
        .nodes
        .as_object()
        .unwrap()
        .iter()
        .find(|(_, v)| v["parent"] == "Second" && v["type"] == "Timer")
        .unwrap()
        .0;
    assert!(flat.scripts["Second"].contains(&format!("${second_clock}.restart()")));
    assert!(flat.scripts["Second"].contains(&format!("_on_{second_clock}_timeout")));
    assert!(scene::code(&p).is_ok());
    let local = make_local(&p, "elite", "Garde").unwrap();
    assert!(local["Garde"]["instance"].is_null());
    assert_eq!(local["Clock"]["frames"], 17);
    assert_eq!(local["Clock"]["exports"]["attente"], 5);
    assert_eq!(local["Badge"]["text"], "CHEF");
    assert_eq!(local["Aura"]["parent"], "Garde");
}
#[test]
fn inherited_cycles_conflicts_and_invalid_overrides_are_rejected() {
    let mut p = demo();
    p["scene"]["base"] = scene::empty();
    p["scene"]["base"]["Clock"] = scene::node("Timer", "World");
    p["scene"]["child"] = inherit(&p, "base", "child").unwrap();
    let before = p.clone();
    for (key, value) in [
        ("frames", 0.into()),
        ("script", "absent".into()),
        ("type", "Enemy2D".into()),
        ("exports", serde_json::json!({"unknown":3})),
        ("groups", serde_json::json!(["bad group"])),
    ] {
        assert!(
            with_inner(&p, "child", "World", "Clock", key, Some(value)).is_err(),
            "{key}"
        );
        assert_eq!(p, before);
    }
    p["scene"]["child"]["Clock"] = scene::node("Timer", "World");
    assert!(inherited_nodes(&p, "child").unwrap_err().contains("existe déjà"));
    p["scene"]["child"].as_object_mut().unwrap().shift_remove("Clock");
    p["scene"]["base"]["World"] = proxy("child", "");
    assert!(expand(&p, "child", false).err().unwrap().contains("Cycle"));
}
#[test]
fn nested_instances_keep_child_overrides_even_without_editor_visibility() {
    let mut p = demo();
    p["scene"]["base"] = scene::empty();
    p["scene"]["base"]["Clock"] = scene::node("Timer", "World");
    p["scene"]["middle"] = scene::empty();
    p["scene"]["middle"]["A"] = proxy("base", "World");
    p["scene"]["middle"]["A"]["inner"]["Clock"]["frames"] = 9.into();
    p["scene"]["jardin"]["B"] = proxy("middle", "World");
    let flat = expand(&p, "jardin", false).unwrap();
    assert!(flat
        .nodes
        .as_object()
        .unwrap()
        .values()
        .any(|v| v["type"] == "Timer" && v["frames"] == 9));
}
#[test]
fn three_enemies() {
    let mut p = demo();
    let (host, source) = extract(&p, "jardin", "Garde", "ennemi").unwrap();
    let original = &p["scene"]["jardin"]["Garde"];
    assert_eq!(host["Garde"]["x"], original["x"]);
    assert_eq!(source["Garde"]["x"], 0);
    p["scene"]["jardin"] = host;
    p["scene"]["ennemi"] = source;
    for id in ["Alpha", "Beta"] {
        p["scene"]["jardin"] = insert(&p, "jardin", "World", "ennemi", id).unwrap();
    }
    p["scene"]["jardin"]["Beta"]["overrides"]["speed"] = 4.into();
    p["scene"]["jardin"]["Alpha"]["overrides"]["damage"] = 3.into();
    p["scene"]["ennemi"]["Garde"]["speed"] = 2.into();
    p["scene"]["ennemi"]["Garde"]["asset"] = "pilote".into();
    let flat = expand(&p, "jardin", true).unwrap();
    assert_eq!(flat.nodes["Beta"]["speed"], 4);
    assert_eq!(flat.nodes["Alpha"]["speed"], 2);
    assert_eq!(flat.nodes["Alpha"]["damage"], 3);
    let cpp = scene::code(&p).unwrap();
    for id in ["Garde", "Alpha", "Beta"] {
        assert_eq!(flat.nodes[id]["asset"], "pilote");
        let clock = flat
            .nodes
            .as_object()
            .unwrap()
            .iter()
            .find(|(_, v)| v["parent"] == id && v["type"] == "Timer")
            .unwrap()
            .0;
        assert!(flat.scripts[id].contains(&format!("${clock}.restart()")));
        assert!(flat.scripts[id].contains(&format!("_on_{clock}_timeout")));
        assert!(cpp.contains(&format!("v_{id}_ticks")));
    }
}
#[test]
fn invalid_links() {
    let mut p = demo();
    assert!(insert(&p, "jardin", "World", "jardin", "Loop").is_err());
    assert!(insert(&p, "jardin", "World", "absent", "Missing").is_err());
    p["scene"]["small"] = scene::empty();
    p["scene"]["small"]["A"] = proxy("jardin", "World");
    assert!(insert(&p, "jardin", "World", "small", "Loop")
        .unwrap_err()
        .contains("Cycle"));
    p["scene"]["small"] = scene::empty();
    for i in 1..64 {
        p["scene"]["small"][format!("Child{i}")] = scene::node("Node2D", "World");
    }
    assert!(insert(&p, "jardin", "World", "small", "Large")
        .unwrap_err()
        .contains("64"));
}
#[test]
fn nested() {
    let mut p = demo();
    p["scene"]["base"] = scene::empty();
    p["scene"]["base"]["Sprite"] = scene::node("Sprite2D", "World");
    p["scene"]["outer"] = scene::empty();
    p["scene"]["outer"]["A"] = proxy("base", "World");
    p["scene"]["outer"]["A"]["x"] = 19.into();
    p["scene"]["jardin"]["B"] = proxy("outer", "World");
    let flat = expand(&p, "jardin", false).unwrap();
    let id = flat
        .nodes
        .as_object()
        .unwrap()
        .iter()
        .find(|(_, v)| v["type"] == "Sprite2D" && v["asset"] == "")
        .unwrap()
        .0;
    assert_eq!(flat.owners[id], "B");
    assert_eq!(flat.nodes[text(&flat.nodes[id], "parent")]["x"], 19);
}
