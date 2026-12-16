use super::*;
#[test]
fn zoom_anchor() {
    let mut v = View {
        zoom: 1.,
        pan: (20., -13.),
    };
    let pointer = (350., 115.);
    let original = v.transform(840., 410.).scene(pointer);
    for f in [1.25, 1.25, 100., 0.001, 2.] {
        v.zoom_at(v.transform(840., 410.).scene(pointer), f);
        let p = v.transform(840., 410.).scene(pointer);
        assert!((original.0 - p.0).abs() < 1e-8 && (original.1 - p.1).abs() < 1e-8);
    }
}
#[test]
fn group() {
    let mut nodes = scene::empty();
    for (n, parent, x) in [
        ("Parent", "World", 9),
        ("Child", "Parent", 4),
        ("Other", "World", 35),
        ("Locked", "World", 360),
    ] {
        nodes[n] = scene::node("Sprite2D", parent);
        nodes[n]["x"] = x.into();
    }
    nodes["Locked"]["editor_locked"] = true.into();
    let items = movable(&nodes, &["Child", "Parent", "Other", "Locked"].map(str::to_string));
    assert_eq!(
        items.iter().map(|i| i.n.as_str()).collect::<Vec<_>>(),
        ["Parent", "Other"]
    );
    assert_eq!(delta(&items, (7., -13.), 8, (30, 20)), (7, -16));
    assert_eq!(delta(&items, (600., -800.), 1, (30, 20)), (325, -160));
}
#[test]
fn reverse_rectangle() {
    let hits = [
        Hit {
            name: "A".into(),
            x: 10.,
            y: 10.,
            w: 8.,
            h: 8.,
        },
        Hit {
            name: "B".into(),
            x: 100.,
            y: 10.,
            w: 8.,
            h: 8.,
        },
    ];
    assert_eq!(region(&hits, (18., 18.), (3., 4.)), ["A"]);
    assert_eq!(region(&hits, (0., 0.), (103., 30.)), ["A", "B"]);
}
