/// `ATELIER_XM=<fichier.json> cargo test write_song -- --ignored` : remplace chaque musique
/// du projet par un module de Butano importé, pour vérifier la compilation.
#[test]
#[ignore]
fn write_song() {
    let Some(path) = std::env::var_os("ATELIER_XM") else {
        return;
    };
    let mut p: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("vendor/butano/games/butano-fighter/audio");
    let files = [
        "galgox_snowheart_melody.xm",
        "battle_clean.it",
        "soda7_xcopy_ohc.s3m",
        "fruit.mod",
    ];
    let names: Vec<String> = p["musique"].as_object().unwrap().keys().cloned().collect();
    for (i, n) in names.iter().enumerate() {
        let b = std::fs::read(root.join(files[i % 4])).unwrap();
        p["musique"][n] = super::value(&super::import(&b).unwrap().0);
    }
    std::fs::write(&path, serde_json::to_vec(&p).unwrap()).unwrap();
    for n in &names {
        let r: Result<super::Song, _> = serde_json::from_value(p["musique"][n].clone());
        println!("{n} : {:?}", r.map(|s| super::check(&s)));
    }
}
