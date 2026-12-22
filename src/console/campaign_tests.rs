use super::essai::*;
use super::*;
/// Scène, points et record : ce qu’un point de reprise retient de Relais et d’Aventure.
fn progress(e: &Essai, third: usize) -> (i32, i32, i32) {
    (e.word(5), e.word(8), e.word(third))
}
/// Franchit un niveau de Relais jusqu’au drapeau, puis ouvre le message de fin.
fn relay_level(press: impl Fn(u32), run: impl Fn(usize)) {
    key(RIGHT, true);
    run(65);
    press(A);
    run(101);
    press(A);
    run(80);
    key(RIGHT, false);
    press(A);
}
#[test]
#[ignore = "mGBA"]
fn adventure_resume() {
    let template = template(include_str!("../../templates/aventure.json"));
    let mut e = Essai::new(&compile(&template, "--build"));
    let mut old = vec![0xff; 32768];
    for (i, w) in [0x41474237u32, 99, 0x41474237 ^ 99].into_iter().enumerate() {
        old[i * 4..i * 4 + 4].copy_from_slice(&w.to_le_bytes());
    }
    std::fs::write(e.sav(), &old).unwrap();
    e.start();
    let (tx, rx) = sync_channel(1024);
    AUDIO.replace(Some(tx));
    e.run(170);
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
    unsafe { (e.m.av)(&mut av) };
    let start = pcm.iter().position(|v| v.unsigned_abs() > 300).unwrap();
    let pitch = |seconds: f64| {
        let i = start + (seconds * av.rate) as usize;
        pcm[i..i + (0.075 * av.rate) as usize]
            .windows(2)
            .filter(|pair| pair[0] <= 0 && pair[1] > 0)
            .count() as f64
            / 0.075
    };
    let preview = crate::tracker::preview(&template["musique"]["orbite"]);
    for t in [0.02, 1.94] {
        let i = 44 + (t * 16000.0) as usize;
        let hz = preview[i..i + 1200]
            .windows(2)
            .filter(|p| p[0] <= 128 && p[1] > 128)
            .count() as f64
            / 0.075;
        assert!((pitch(t) - hz).abs() < 20.0, "mGBA {} Hz, préécoute {hz} Hz", pitch(t));
    }
    let walk = |e: &Essai| {
        e.hold(RIGHT, 21);
        e.run(65);
    };
    let state = |e: &Essai| {
        assert_eq!(record(&e.saved()), Some(99));
        progress(e, 20)
    };
    assert_eq!(state(&e), (0, 0, 0));
    walk(&e);
    assert_eq!(state(&e), (4, 10, 0));
    walk(&e);
    assert_eq!(state(&e), (4, 10, 10));
    e.start();
    e.run(90);
    walk(&e);
    assert_eq!(state(&e), (4, 10, 10));
    e.hold(RIGHT, 34);
    assert_eq!(state(&e), (4, 10, 20));
    e.m.stop();
    // Une sauvegarde inconnue est signalée et conservée telle quelle.
    old[50] = 35;
    std::fs::write(e.sav(), &old).unwrap();
    e.start();
    assert!(e.m.warning().is_some());
    e.run(90);
    e.m.stop();
    assert_eq!(std::fs::read(e.sav()).unwrap(), old);
}
/// F6 joue la scène demandée sans toucher à la sauvegarde ; F8 part du Jardin.
#[test]
#[ignore = "mGBA"]
fn separate_roms() {
    let p = template(include_str!("../../templates/aventure.json"));
    let run = |command: &str| {
        let mut e = Essai::new(&compile(&p, command));
        e.start();
        e.run(100);
        // Piece2, en x = 12, n’existe que dans Bosquet.
        let screen = e.pixels();
        let piece: Vec<_> = (76..84).flat_map(|y| screen[y * 240 + 128..][..8].to_vec()).collect();
        e.m.stop();
        (piece, e.sav().exists().then(|| e.word(5)))
    };
    let (bosquet, save) = run("--scene bosquet");
    assert_eq!(save, None);
    let (jardin, save) = run("--release");
    assert!(bosquet != jardin);
    assert_eq!(save, Some(0), "checkpoint initial du Jardin");
}
#[test]
#[ignore = "mGBA"]
fn relay_campaign() {
    let mut e = Essai::launch(&template(include_str!("../../templates/relais.json")));
    let level = |e: &Essai| {
        let press = |id| {
            e.hold(id, 1);
            e.run(2);
        };
        relay_level(press, |n| e.run(n));
        press(A);
        e.run(30);
    };
    e.run(120);
    assert_eq!(progress(&e, 14), (0, 0, 0));
    level(&e);
    assert_eq!(progress(&e, 14), (2, 10, 0));
    e.start();
    e.run(120);
    assert_eq!(progress(&e, 14), (2, 10, 0));
    level(&e);
    assert_eq!(progress(&e, 14), (2, 10, 10));
    e.hold(START, 1);
    e.run(32);
    assert_eq!(progress(&e, 14), (0, 0, 0));
    assert_eq!(e.m.best.get(), 10);
}
/// Relais, avec un fondu entre les deux niveaux.
#[test]
#[ignore = "mGBA"]
fn relay_fade() {
    let mut p = template(include_str!("../../templates/relais.json"));
    let src = p["script"]["course"].as_str().unwrap();
    let faded = src.replace("change_scene(\"vallee\")", "fade_to_scene(\"vallee\", \"Garde\")");
    assert_ne!(src, faded);
    p["script"]["course"] = faded.into();
    let e = Essai::launch(&p);
    // Luminosité moyenne de chaque trame.
    let light = RefCell::new(vec![]);
    let run = |n| {
        for _ in 0..n {
            e.run(1);
            let sum: u64 = e.pixels().iter().flatten().map(|&v| v as u64).sum();
            light.borrow_mut().push(sum / (240 * 160));
        }
    };
    let press = |id| {
        key(id, true);
        run(1);
        key(id, false);
        run(2);
    };
    run(120);
    relay_level(press, run);
    let before = light.borrow().len();
    press(A);
    run(60);
    let series = light.borrow()[before - 2..].to_vec();
    // 16 trames vers le noir, puis 16 trames de retour sur la nouvelle scène.
    let darkest = series.iter().enumerate().min_by_key(|(_, v)| **v).unwrap().0;
    assert!(series[darkest] <= 2, "{series:?}");
    assert!(series[..darkest].windows(2).rev().take(14).all(|w| w[0] >= w[1]), "{series:?}");
    assert!(series[darkest..].windows(2).take(14).all(|w| w[0] <= w[1]), "{series:?}");
    assert!(*series.last().unwrap() > 20, "{series:?}");
    assert_eq!(progress(&e, 14), (2, 10, 0));
}
