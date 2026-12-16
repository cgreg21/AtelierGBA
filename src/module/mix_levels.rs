/// Niveau du rendu des modules de Butano : ni muet ni saturé.
#[test]
fn butano_songs_render_cleanly() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("vendor/butano/games/butano-fighter/audio");
    for name in [
        "fruit.mod",
        "soda7_xcopy_ohc.s3m",
        "galgox_snowheart_melody.xm",
        "battle_clean.it",
    ] {
        let Ok(b) = std::fs::read(root.join(name)) else {
            continue;
        };
        let s = super::import(&b).unwrap().0;
        let r = super::render(
            &s,
            &super::Options {
                start: 0,
                single: false,
                mute: 0,
                seconds: 20,
            },
        );
        let pcm = &r.wav[44..];
        let clipped = pcm.iter().filter(|&&x| x == 0 || x == 255).count() as f64 / pcm.len() as f64;
        let rms = (pcm.iter().map(|&x| (x as f64 - 128.).powi(2)).sum::<f64>() / pcm.len() as f64).sqrt();
        println!(
            "{name} : rms {rms:.1}, saturé {:.2} %, durée {:.1} s",
            clipped * 100.,
            super::duration(&s)
        );
        assert!(rms > 3., "{name} muet");
        assert!(clipped < 0.02, "{name} saturé");
    }
}
