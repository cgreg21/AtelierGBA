use super::*;
#[test]
fn duplicate_branch() {
    let mut nodes = scene::empty();
    nodes["Hero"] = scene::node("Player2D", "World");
    nodes["Hero2"] = scene::node("Sprite2D", "World");
    nodes["Sound"] = scene::node("AudioPlayer", "Hero");
    nodes["Sound"]["asset"] = Value::from("pop");
    nodes["Hero"]["x"] = Value::from(360);
    let (copy, name) = duplicate(&nodes, "Hero").unwrap();
    assert_eq!(name, "Hero3");
    assert_eq!(copy["Hero3"]["x"], 344);
    assert_eq!(copy["Sound2"]["parent"], "Hero3");
    assert_eq!(copy["Sound2"]["asset"], "pop");
    assert_eq!(copy["Sound"]["parent"], "Hero");
    assert!(order(&copy).is_ok());
    assert!(duplicate(&nodes, "World").is_err());
    for ty in ["Camera2D", "TileMap", "DialogBox"] {
        nodes["Unique"] = scene::node(ty, "Hero");
        assert!(duplicate(&nodes, "Hero").is_err());
    }
}
#[test]
fn capacity() {
    let mut nodes = scene::empty();
    for n in 1..64 {
        nodes[format!("N{n}")] = scene::node("Sprite2D", "World");
    }
    assert!(duplicate(&nodes, "N1").is_err());
}
#[test]
fn viewport() {
    let hits = ["back", "front"].map(|s| Hit {
        name: s.into(),
        x: -5.,
        y: 10.,
        w: 8.,
        h: 8.,
    });
    assert_eq!(pick(&hits, -5., 12.), Some("front"));
    assert_eq!(pick(&hits, 7., 12.), None);
    assert_eq!(snap(-12., 8), -16);
    assert_eq!(snap(15., 16), 16);
}
