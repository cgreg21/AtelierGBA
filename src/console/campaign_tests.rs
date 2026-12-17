use super::*;
#[test]
#[ignore = "Set AVENTURE_ROM to a compiled Aventure ROM, run with --test-threads=1"]
fn adventure_resume() {
    let _guard = TEST_CORE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(source) = std::env::var_os("AVENTURE_ROM") else {
        return;
    };
    let dir = std::env::temp_dir().join(format!("atelier-aventure-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let rom = dir.join("aventure.gba");
    std::fs::copy(source, &rom).unwrap();
    let path = rom.to_str().unwrap();
    let sav = rom.with_extension("sav");
    let mut old = vec![0xff; 32768];
    for (i, w) in [0x41474237u32, 99, 0x41474237 ^ 99].into_iter().enumerate() {
        old[i * 4..i * 4 + 4].copy_from_slice(&w.to_le_bytes());
    }
    std::fs::write(&sav, &old).unwrap();
    let mut m = Console::new().unwrap();
    m.open_file(path, false).unwrap();
    let (tx, rx) = sync_channel(1024);
    AUDIO.replace(Some(tx));
    let step = |m: &Console, n| {
        for _ in 0..n {
            m.step()
        }
    };
    step(&m, 170);
    let pcm: Vec<i16> = rx
        .try_iter()
        .flat_map(|chunk| {
            chunk
                .chunks_exact(4)
                .map(|p| i16::from_le_bytes([p[0], p[1]]))
                .collect::<Vec<_>>()
        })
        .collect();
    let mut av = Av::default();
    unsafe { (m.av)(&mut av) };
    let start = pcm.iter().position(|v| v.unsigned_abs() > 300).unwrap();
    let pitch = |seconds: f64| {
        let i = start + (seconds * av.rate) as usize;
        pcm[i..i + (0.075 * av.rate) as usize]
            .windows(2)
            .filter(|pair| pair[0] <= 0 && pair[1] > 0)
            .count() as f64
            / 0.075
    };
    let template: serde_json::Value = serde_json::from_str(include_str!("../../templates/aventure.json")).unwrap();
    let preview = crate::project::wav(&crate::project::bytes(&template["musique"]["orbite"]), true);
    for t in [0.02, 1.94] {
        let i = 44 + (t * 16000.0) as usize;
        let hz = preview[i..i + 1200]
            .windows(2)
            .filter(|p| p[0] <= 128 && p[1] > 128)
            .count() as f64
            / 0.075;
        assert!((pitch(t) - hz).abs() < 20.0, "mGBA {} Hz, préécoute {hz} Hz", pitch(t));
    }
    let walk = |m: &Console| {
        key(7, true);
        step(m, 21);
        key(7, false);
        step(m, 65);
    };
    let state = || {
        let data = std::fs::read(&sav).unwrap();
        assert_eq!(record(&data), Some(99));
        assert!(recognized(&data));
        let word = |i: usize| u32::from_le_bytes(data[i * 4..i * 4 + 4].try_into().unwrap());
        (word(5), word(8), word(20))
    };
    assert_eq!(state(), (0, 0, 0));
    walk(&m);
    assert_eq!(state(), (4, 10, 0));
    walk(&m);
    assert_eq!(state(), (4, 10, 10));
    m.stop();
    m.open_file(path, false).unwrap();
    step(&m, 90);
    walk(&m);
    assert_eq!(state(), (4, 10, 10));
    key(7, true);
    step(&m, 34);
    key(7, false);
    assert_eq!(state(), (4, 10, 20));
    m.stop();
    old[50] = 35;
    std::fs::write(&sav, &old).unwrap();
    m.open_file(path, false).unwrap();
    assert!(m.warning().is_some());
    step(&m, 90);
    m.stop();
    assert_eq!(std::fs::read(&sav).unwrap(), old);
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
#[ignore = "Use tests/distribution.sh to compile both ROMs"]
fn separate_roms() {
    let Some(project) = std::env::var_os("AVENTURE_PROJECT") else {
        return;
    };
    let _guard = TEST_CORE.lock().unwrap_or_else(|e| e.into_inner());
    let dir = std::env::temp_dir().join(format!("atelier-roms-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let run = |target: crate::project::Target| {
        let src = std::path::Path::new(&project).join(target.rom(crate::project::Moteur::Gba));
        let rom = dir.join(format!("{}.gba", target.dir()));
        std::fs::copy(src, &rom).unwrap();
        let mut m = Console::new().unwrap();
        m.open_file(rom.to_str().unwrap(), false).unwrap();
        for _ in 0..100 {
            m.step()
        }
        let picture = frame().unwrap();
        let mut piece = Vec::new();
        // Piece2 at world x=12, y=0 exists only in Bosquet.
        let size = if picture.format() == Format::Rgb16_565 { 2 } else { 4 };
        picture
            .with_data(|pixels| {
                for y in 76..84 {
                    let i = y * picture.stride() as usize + 128 * size;
                    piece.extend_from_slice(&pixels[i..i + 8 * size]);
                }
            })
            .unwrap();
        m.stop();
        (piece, rom.with_extension("sav"))
    };
    let (bosquet, test_save) = run(crate::project::Target::Scene);
    assert!(!test_save.exists());
    let (jardin, save) = run(crate::project::Target::Release);
    assert!(bosquet != jardin);
    let data = std::fs::read(save).unwrap();
    assert!(recognized(&data));
    assert_eq!(&data[20..24], &0u32.to_le_bytes(), "checkpoint initial du Jardin");
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
#[ignore = "Requires libretro-mgba and the Relais example"]
fn relay_campaign() {
    let _guard = TEST_CORE.lock().unwrap_or_else(|e| e.into_inner());
    let dir = std::env::temp_dir().join(format!("atelier-relay-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let rom = dir.join("relais.gba");
    std::fs::copy(
        std::env::var("RELAIS_ROM").unwrap_or_else(|_| "exemples/relais.gba".into()),
        &rom,
    )
    .unwrap();
    let path = rom.to_str().unwrap();
    let mut m = Console::new().unwrap();
    let run = |m: &Console, n| {
        for _ in 0..n {
            m.step()
        }
    };
    let press = |m: &Console, id| {
        key(id, true);
        run(m, 1);
        key(id, false);
        run(m, 2);
    };
    let level = |m: &Console| {
        key(7, true);
        run(m, 65);
        press(m, 8);
        run(m, 101);
        press(m, 8);
        run(m, 80);
        key(7, false);
        press(m, 8);
        press(m, 8);
        run(m, 30);
    };
    let state = || {
        let data = std::fs::read(rom.with_extension("sav")).unwrap();
        assert!(recognized(&data));
        let word = |i: usize| u32::from_le_bytes(data[i * 4..i * 4 + 4].try_into().unwrap());
        (word(5), word(8), word(14))
    };
    m.open_file(path, false).unwrap();
    run(&m, 120);
    assert_eq!(state(), (0, 0, 0));
    level(&m);
    assert_eq!(state(), (2, 10, 0));
    m.stop();
    m.open_file(path, false).unwrap();
    run(&m, 120);
    assert_eq!(state(), (2, 10, 0));
    level(&m);
    assert_eq!(state(), (2, 10, 10));
    press(&m, 3);
    run(&m, 30);
    assert_eq!(state(), (0, 0, 0));
    assert_eq!(m.best.get(), 10);
    m.stop();
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
#[ignore = "Set FADE_ROM to Relais built with fade_to_scene(\"vallee\", \"Garde\"), run with --test-threads=1"]
fn relay_fade() {
    let fade_rom = std::env::var_os("FADE_ROM").expect("FADE_ROM requise pour le test de fondu");
    let dir = std::env::temp_dir().join(format!("atelier-fade-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let rom = dir.join("relais.gba");
    std::fs::copy(fade_rom, &rom).unwrap();
    let _guard = TEST_CORE.lock().unwrap_or_else(|e| e.into_inner());
    let mut m = Console::new().unwrap();
    let light = RefCell::new(vec![]);
    let run = |m: &Console, n| {
        for _ in 0..n {
            m.step();
            let shot = ImageSurface::create(Format::Rgb24, 240, 160).unwrap();
            {
                let c = gtk::cairo::Context::new(&shot).unwrap();
                c.set_source_surface(frame().unwrap(), 0., 0.).unwrap();
                c.paint().unwrap();
            }
            let data = shot.take_data().unwrap();
            let sum: u64 = data
                .chunks_exact(4)
                .map(|p| p[0] as u64 + p[1] as u64 + p[2] as u64)
                .sum();
            light.borrow_mut().push(sum / (240 * 160));
        }
    };
    let press = |m: &Console, id| {
        key(id, true);
        run(m, 1);
        key(id, false);
        run(m, 2);
    };
    m.open_file(rom.to_str().unwrap(), false).unwrap();
    run(&m, 120);
    key(7, true);
    run(&m, 65);
    press(&m, 8);
    run(&m, 101);
    press(&m, 8);
    run(&m, 80);
    key(7, false);
    press(&m, 8);
    let before = light.borrow().len();
    press(&m, 8);
    run(&m, 60);
    let series = light.borrow()[before - 2..].to_vec();
    if let Some(path) = std::env::var_os("FADE_SHOT") {
        let shot = ImageSurface::create(Format::Rgb24, 240, 160).unwrap();
        {
            let c = gtk::cairo::Context::new(&shot).unwrap();
            c.set_source_surface(frame().unwrap(), 0., 0.).unwrap();
            c.paint().unwrap();
        }
        let stride = shot.stride() as usize;
        let data = shot.take_data().unwrap();
        let rgb: Vec<u8> = (0..160)
            .flat_map(|y| (0..240).map(move |x| y * stride + x * 4))
            .flat_map(|i| [data[i + 2], data[i + 1], data[i]])
            .collect();
        let mut encoder = png::Encoder::new(std::fs::File::create(path).unwrap(), 240, 160);
        encoder.set_color(png::ColorType::Rgb);
        encoder.write_header().unwrap().write_image_data(&rgb).unwrap();
    }
    eprintln!("lumière {series:?}");
    // 16 darkening frames down to black, then 16 frames back to the new scene.
    let darkest = series.iter().enumerate().min_by_key(|(_, v)| **v).unwrap().0;
    assert!(series[darkest] <= 2, "{series:?}");
    assert!(series[..darkest].windows(2).rev().take(14).all(|w| w[0] >= w[1]));
    assert!(series[darkest..].windows(2).take(14).all(|w| w[0] <= w[1]));
    assert!(*series.last().unwrap() > 20);
    let data = std::fs::read(rom.with_extension("sav")).unwrap();
    let word = |i: usize| u32::from_le_bytes(data[i * 4..i * 4 + 4].try_into().unwrap());
    assert_eq!((word(5), word(8), word(14)), (2, 10, 0));
    m.stop();
    std::fs::remove_dir_all(dir).unwrap();
}
