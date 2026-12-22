use super::essai::*;
use super::*;
/// Cadence d’une animation et sprites plus grands que ceux du matériel.
#[test]
#[ignore = "mGBA"]
fn timeline_and_pieces() {
    let mut p = template(include_str!("../../templates/relais.json"));
    let crete = p["scene"]["crete"].clone();
    let actor = |asset: &str, x: i32| {
        let mut n = crete["Hero"].clone();
        n["type"] = "Sprite2D".into();
        n["asset"] = asset.into();
        n["x"] = x.into();
        n["y"] = 0.into();
        n["sequence"] = "".into();
        n["animation"] = serde_json::Value::Null;
        n
    };
    let mut hero = actor("robot", 0);
    hero["type"] = "AnimatedSprite2D".into();
    hero["animation"] = crete["Hero"]["animation"].clone();
    hero["animation"]["default"] = "marche".into();
    let mut world = crete["World"].clone();
    world["script"] = "".into();
    p["scene"] = serde_json::json!({"crete": {
        "World": world, "Hero": hero, "Grand": actor("grand", -75), "Boss": actor("boss", 64),
    }});
    p["script"] = serde_json::json!({});
    for (name, w, h, color) in [("grand", 32, 48, 2), ("boss", 96, 96, 5)] {
        p["sprite"][name] = serde_json::json!({"width": w, "height": h, "pixels": vec![color; w * h]});
    }
    let e = Essai::launch(&p);
    e.run(90);
    let mut images = vec![];
    for _ in 0..60 {
        e.run(1);
        let screen = e.pixels();
        let pixel = |x: usize, y: usize| screen[y * 240 + x];
        for (x, y, w, h) in [(29, 56, 32, 48), (136, 32, 96, 96)] {
            let color = pixel(x, y);
            assert_ne!(color, pixel(0, 0));
            assert!((y..y + h).all(|j| (x..x + w).all(|i| pixel(i, j) == color)));
            assert_eq!(pixel(x + w, y), pixel(0, 0));
        }
        images.push((72..88).flat_map(|y| screen[y * 240 + 112..][..16].to_vec()).collect::<Vec<_>>());
    }
    let changes: Vec<_> = (1..60).filter(|&i| images[i] != images[i - 1]).collect();
    let clip = &crete["Hero"]["animation"]["clips"]["marche"];
    let model: Vec<_> = (1..60)
        .filter(|&i| crate::animation::frame(clip, i) != crate::animation::frame(clip, i - 1))
        .collect();
    assert!(changes.len() >= model.len());
    for (a, b) in changes.iter().zip(&model) {
        assert_eq!(a - changes[0], *b as usize - model[0] as usize);
    }
}
#[test]
#[ignore = "mGBA"]
fn three_beacons() {
    let mut e = Essai::launch(&template(include_str!("../../templates/balises.json")));
    let run = |e: &Essai, id, n| {
        e.hold(id, n);
        e.run(40);
    };
    // Scène, quatre premières cases de l’inventaire, record.
    let state = |e: &Essai| (e.word(5), [0, 1, 2, 3].map(|i| e.slot(i)), e.word(1));
    e.run(150);
    run(&e, DOWN, 2);
    run(&e, A, 2);
    assert_eq!(e.saved()[432], 2, "choix mémorisé");
    run(&e, RIGHT, 43);
    assert_eq!(state(&e), (1, [1, 0, 0, 0], 0));
    run(&e, LEFT, 6);
    assert_eq!(state(&e).0, 0, "retour au village");
    run(&e, RIGHT, 8);
    assert_eq!(state(&e).0, 1);
    run(&e, RIGHT, 500);
    assert_eq!(state(&e), (1, [1, 1, 0, 0], 0));
    let mut broken = e.saved();
    broken[416] ^= 1;
    assert!(!recognized(&broken));
    e.start();
    e.run(140);
    assert_eq!(state(&e), (1, [1, 1, 0, 0], 0));
    run(&e, RIGHT, 510);
    run(&e, DOWN, 222);
    assert_eq!(state(&e).0, 2, "traversée de la forêt");
    run(&e, RIGHT, 30);
    assert_eq!(state(&e), (2, [1, 1, 1, 1], 0));
    run(&e, RIGHT, 24);
    assert_eq!(state(&e).2, 3, "victoire");
    run(&e, START, 2);
    assert_eq!(state(&e), (0, [0, 0, 0, 0], 3));
}
/// Combat du RPG : quatre attaques donnent dix points, gardés à la reprise.
#[test]
#[ignore = "mGBA"]
fn rpg_campaign() {
    let mut e = Essai::launch(&template(include_str!("../../templates/rpg.json")));
    e.run(110);
    e.hold(RIGHT, 62);
    for _ in 0..4 {
        e.run(90);
        e.hold(A, 1);
        e.run(1);
    }
    keeps(&mut e, 0, 10);
}
/// Salle de l’action-aventure : coups répétés en avançant.
#[test]
#[ignore = "mGBA"]
fn action_campaign() {
    let mut e = Essai::launch(&template(include_str!("../../templates/action.json")));
    e.run(110);
    key(RIGHT, true);
    for i in 0..86 {
        key(A, i % 4 == 0);
        e.run(1);
    }
    clear();
    keeps(&mut e, 1, 1);
}
/// La case vaut `expected`, encore après une nouvelle partie.
fn keeps(e: &mut Essai, slot: usize, expected: i32) {
    e.run(90);
    assert_eq!(e.slot(slot), expected);
    e.start();
    e.run(120);
    assert_eq!(e.slot(slot), expected);
}
/// La ROM F7 publie la scène et ses nœuds, celle de F5 rien. Affiche leur coût.
#[test]
#[ignore = "mGBA"]
fn diagnostic_cost() {
    let p = template(include_str!("../../templates/balises.json"));
    for command in ["--build", "--diagnostic"] {
        let debug = command == "--diagnostic";
        let rom = compile(&p, command);
        let mut e = Essai::new(&rom);
        e.start();
        let mut d = Diagnostics::new(&p);
        e.run(120);
        e.hold(A, 1);
        e.run(20);
        e.m.diagnostic_frame(&mut d);
        assert_eq!(d.frame > 0, debug);
        if debug {
            assert_eq!(d.scene, 0);
            assert_eq!(d.nodes.len(), p["scene"]["village"].as_object().unwrap().len());
        }
        let mut times = [0; 5].map(|_| {
            let start = std::time::Instant::now();
            for _ in 0..120 {
                e.m.step();
                if debug {
                    e.m.diagnostic_frame(&mut d);
                }
            }
            start.elapsed().as_micros()
        });
        times.sort();
        println!("{command} · {} octets · médiane de {} µs pour 120 trames", rom.len(), times[2]);
    }
}
