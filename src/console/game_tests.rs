use super::*;
#[test]
#[ignore = "ROM de mesure créée par tests/validation_sprites.py"]
fn timeline_and_pieces() {
    let path = std::env::var_os("MESURE_ROM").expect("MESURE_ROM requise pour le test des grands sprites");
    let _guard = TEST_CORE.lock().unwrap_or_else(|e| e.into_inner());
    let mut m = Console::new().unwrap();
    m.open_file(path.to_str().unwrap(), false).unwrap();
    for _ in 0..90 {
        m.step();
    }
    let p: serde_json::Value = serde_json::from_str(include_str!("../../templates/relais.json")).unwrap();
    let clip = &p["scene"]["crete"]["Hero"]["animation"]["clips"]["marche"];
    let mut images = vec![];
    for _ in 0..60 {
        m.step();
        let f = frame().unwrap();
        let bpp = if f.format() == Format::Rgb16_565 { 2 } else { 4 };
        let stride = f.stride() as usize;
        f.with_data(|pixels| {
            let pixel = |x: usize, y: usize| &pixels[y * stride + x * bpp..y * stride + (x + 1) * bpp];
            for (x, y, w, h) in [(29, 56, 32, 48), (136, 32, 96, 96)] {
                let color = pixel(x, y);
                assert_ne!(color, pixel(0, 0));
                for j in y..y + h {
                    for i in x..x + w {
                        assert_eq!(pixel(i, j), color);
                    }
                }
                assert_eq!(pixel(x + w, y), pixel(0, 0));
            }
            let mut center = vec![];
            for y in 72..88 {
                for x in 112..128 {
                    center.extend_from_slice(pixel(x, y));
                }
            }
            images.push(center);
        })
        .unwrap();
    }
    let changes = images
        .windows(2)
        .enumerate()
        .filter_map(|(i, f)| (f[0] != f[1]).then_some(i + 1))
        .collect::<Vec<_>>();
    let model = (1..60)
        .filter(|&i| crate::animation::frame(clip, i) != crate::animation::frame(clip, i - 1))
        .collect::<Vec<_>>();
    assert!(changes.len() >= model.len());
    for (a, b) in changes.iter().zip(&model) {
        assert_eq!(a - changes[0], b - model[0]);
    }
}
#[test]
#[ignore = "Nécessite la ROM de campagne Les Trois Balises"]
fn three_beacons() {
    let _guard = TEST_CORE.lock().unwrap_or_else(|e| e.into_inner());
    let dir = std::env::temp_dir().join(format!(
        "atelier-balises-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&dir).unwrap();
    let rom = dir.join("balises.gba");
    std::fs::copy(
        std::env::var("BALISES_ROM").unwrap_or_else(|_| "exemples/balises.gba".into()),
        &rom,
    )
    .unwrap();
    let path = rom.to_str().unwrap();
    let sav = rom.with_extension("sav");
    let mut m = Console::new().unwrap();
    let run = |m: &Console, id, n| {
        if id != 0 {
            key(id, true);
        }
        for _ in 0..n {
            m.step();
        }
        if id != 0 {
            key(id, false);
        }
        for _ in 0..40 {
            m.step();
        }
    };
    let state = || {
        let data = std::fs::read(&sav).expect("aucun point de reprise");
        assert!(recognized(&data));
        let word = |i: usize| u32::from_le_bytes(data[i * 4..i * 4 + 4].try_into().unwrap());
        (word(5), [word(104), word(105), word(106), word(107)], word(1))
    };
    m.open_file(path, false).unwrap();
    run(&m, 0, 110);
    run(&m, 5, 2);
    run(&m, 8, 2);
    assert_eq!(std::fs::read(&sav).unwrap()[432], 2, "choix mémorisé");
    run(&m, 7, 43);
    assert_eq!(state(), (1, [1, 0, 0, 0], 0));
    run(&m, 6, 6);
    assert_eq!(state().0, 0, "retour au village");
    run(&m, 7, 8);
    assert_eq!(state().0, 1);
    run(&m, 7, 500);
    assert_eq!(state(), (1, [1, 1, 0, 0], 0));
    let mut broken = std::fs::read(&sav).unwrap();
    broken[416] ^= 1;
    assert!(!recognized(&broken));
    m.stop();
    m.open_file(path, false).unwrap();
    run(&m, 0, 100);
    assert_eq!(state(), (1, [1, 1, 0, 0], 0));
    run(&m, 7, 510);
    run(&m, 5, 222);
    assert_eq!(state().0, 2, "traversée de la forêt");
    run(&m, 7, 30);
    assert_eq!(state(), (2, [1, 1, 1, 1], 0));
    run(&m, 7, 24);
    assert_eq!(state().2, 3, "victoire");
    run(&m, 3, 2);
    assert_eq!(state(), (0, [0, 0, 0, 0], 3));
    m.stop();
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
#[ignore = "Modèles RPG et action compilés, mGBA requis"]
fn genre_campaigns() {
    let _guard = TEST_CORE.lock().unwrap_or_else(|e| e.into_inner());
    let dir = std::env::temp_dir().join(format!(
        "atelier-genres-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&dir).unwrap();
    let mut m = Console::new().unwrap();
    for (name, slot, expected) in [("rpg", 0usize, 10u32), ("action", 1, 1)] {
        let rom = dir.join(format!("{name}.gba"));
        std::fs::copy(
            std::env::var(format!("{}_ROM", name.to_uppercase()))
                .unwrap_or_else(|_| format!("exemples/{name}.gba")),
            &rom,
        )
        .unwrap();
        m.open_file(rom.to_str().unwrap(), false).unwrap();
        for _ in 0..110 {
            m.step();
        }
        if name == "rpg" {
            key(7, true);
            for _ in 0..62 {
                m.step();
            }
            key(7, false);
            for _ in 0..4 {
                for _ in 0..90 {
                    m.step();
                }
                key(8, true);
                m.step();
                key(8, false);
                m.step();
            }
        } else {
            key(7, true);
            for i in 0..86 {
                key(8, i % 4 == 0);
                m.step();
            }
            key(8, false);
            key(7, false);
        }
        for _ in 0..90 {
            m.step();
        }
        m.stop();
        let data = std::fs::read(rom.with_extension("sav")).unwrap();
        assert!(recognized(&data));
        let at = 416 + slot * 4;
        assert_eq!(
            u32::from_le_bytes(data[at..at + 4].try_into().unwrap()),
            expected,
            "{name}"
        );
        m.open_file(rom.to_str().unwrap(), false).unwrap();
        for _ in 0..120 {
            m.step();
        }
        m.stop();
        assert_eq!(
            &std::fs::read(rom.with_extension("sav")).unwrap()[at..at + 4],
            &data[at..at + 4]
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
#[ignore = "Comparer la ROM F7 des Trois Balises à la distribution, libretro-mGBA requis"]
fn diagnostic_cost() {
    let _guard = TEST_CORE.lock().unwrap_or_else(|e| e.into_inner());
    let dir = std::env::temp_dir().join(format!(
        "atelier-traces-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&dir).unwrap();
    let p = serde_json::from_str(include_str!("../../templates/balises.json")).unwrap();
    let mut m = Console::new().unwrap();
    for (name, src, debug) in [
        ("F8", "exemples/balises.gba".to_owned(), false),
        (
            "F7",
            std::env::var("BALISES_DEBUG").expect("BALISES_DEBUG doit contenir le chemin de diagnostic.gba"),
            true,
        ),
    ] {
        let path = dir.join(format!("{name}.gba"));
        let size = std::fs::copy(src, &path).unwrap();
        let mut d = Diagnostics::new(&p);
        m.open_file(path.to_str().unwrap(), false).unwrap();
        for _ in 0..120 {
            m.step();
        }
        key(8, true);
        m.step();
        key(8, false);
        for _ in 0..20 {
            m.step();
        }
        m.diagnostic_frame(&mut d);
        assert_eq!(d.frame > 0, debug);
        if debug {
            assert_eq!(d.scene, 0);
            assert_eq!(d.nodes.len(), p["scene"]["village"].as_object().unwrap().len());
        }
        let mut times = vec![];
        for _ in 0..5 {
            let start = std::time::Instant::now();
            for _ in 0..120 {
                m.step();
                if debug {
                    m.diagnostic_frame(&mut d);
                }
            }
            times.push(start.elapsed().as_micros());
        }
        times.sort();
        println!("{name} · {size} octets · médiane de {} µs pour 120 trames", times[2]);
        m.stop();
    }
    std::fs::remove_dir_all(dir).unwrap();
}
