use super::*;
fn demo() -> Song {
    let mut s = new_song();
    s.patterns[0].set(0, 0, [49, 1, 0x30, 0, 0]);
    s.patterns[0].set(4, 1, [56, 2, 0, 0xc, 0x20]);
    s.patterns[0].set(8, 3, [KEY_OFF, 0, 0, 0, 0]);
    s.patterns.push(Pattern::empty(32));
    s.patterns[1].set(31, 2, [61, 3, 0, 0xf, 140]);
    s.order = vec![0, 1, 0];
    s
}
#[test]
fn base64_roundtrip() {
    for n in 0..10 {
        let b: Vec<u8> = (0..n).map(|i| (i * 37 + 200) as u8).collect();
        assert_eq!(decode64(&encode64(&b)), b);
    }
    assert_eq!(encode64(b"Man"), "TWFu");
}
#[test]
fn song_json_and_checks() {
    let s = demo();
    let v = value(&s);
    assert!(is_song(&v));
    assert_eq!(parse(&v).unwrap(), s);
    let mut bad = s.clone();
    bad.channels = 17;
    assert!(check(&bad).is_err());
    let mut bad = s.clone();
    bad.patterns[0].steps.push(Step(64, 0, 1, 0, 0, 0, 0));
    assert!(check(&bad).is_err());
    assert_eq!(note_name(49), "C-4");
    assert_eq!(note_name(58), "A-4");
    assert_eq!(effect_char(15), 'F');
}
#[test]
fn xm_roundtrip() {
    let s = demo();
    let b = xm(&s);
    assert!(b.starts_with(b"Extended Module: "));
    let (back, notes) = import(&b).unwrap();
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(back.patterns, s.patterns);
    assert_eq!(back.order, s.order);
    assert_eq!(back.instruments, s.instruments);
    assert_eq!((back.channels, back.speed, back.bpm), (4, 6, 125));
}
#[test]
fn render_timing_and_flow() {
    let s = demo();
    let r = render(
        &s,
        &Options {
            start: 0,
            single: true,
            mute: 0,
            seconds: 60,
        },
    );
    // 64 lignes × 6 ticks × 320 échantillons à 125 BPM.
    assert_eq!(r.wav.len() - 44, 64 * 6 * 320);
    assert_eq!(r.rows.len(), 64);
    let full = render(
        &s,
        &Options {
            start: 0,
            single: false,
            mute: 0,
            seconds: 60,
        },
    );
    assert_eq!(full.rows.len(), 64 + 32 + 64);
    assert!(full.wav[44..].iter().any(|&x| x != 128));
    let silent = render(
        &s,
        &Options {
            start: 0,
            single: false,
            mute: 0xf,
            seconds: 60,
        },
    );
    assert!(silent.wav[44..].iter().all(|&x| x == 128));
    assert!(preview_note(&s, 1, 49).len() > 44);
    assert!((duration(&s) - (full.wav.len() - 44) as f64 / RATE).abs() < 0.01);
}
#[test]
fn butano_examples_import() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("vendor/butano/games/butano-fighter/audio");
    let mut seen = 0;
    for name in [
        "fruit.mod",
        "soda7_xcopy_ohc.s3m",
        "galgox_snowheart_melody.xm",
        "battle_clean.it",
    ] {
        let Ok(b) = std::fs::read(root.join(name)) else {
            continue;
        };
        let (s, notes) = import(&b).unwrap_or_else(|e| panic!("{name} : {e}"));
        check(&s).unwrap();
        assert!(s.patterns.iter().any(|p| !p.steps.is_empty()), "{name}");
        assert!(sample_bytes(&s) > 0, "{name}");
        let (again, _) = import(&xm(&s)).unwrap();
        assert_eq!(again.patterns, s.patterns, "{name}");
        println!(
            "{name} : {} pistes, {} motifs, {} instruments · {notes:?}",
            s.channels,
            s.patterns.len(),
            s.instruments.len()
        );
        seen += 1;
    }
    assert!(seen == 0 || seen == 4);
}
