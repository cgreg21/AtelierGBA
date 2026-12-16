use super::*;
#[test]
fn adventure_audio() {
    let mut p: Value = serde_json::from_str(include_str!("../../templates/aventure.json")).unwrap();
    let cpp = code(&p).unwrap();
    assert!(cpp.contains("int current=resume_game("));
    p["_isolated_scene"] = Value::Bool(true);
    assert!(!code(&p).unwrap().contains("int current=resume_game("));
    let song = p["musique"]["orbite"].clone();
    let m = crate::tracker::module(&song);
    assert_eq!(m[950], 2);
    assert_eq!(&m[1080..1084], b"M.K.");
    assert_eq!(m.len(), 1084 + 2 * 1024 + 3 * 32);
    let sound = bytes(&p["son"]["laser"]);
    let wave = wav(&sound, false);
    assert_eq!(wave.len(), 5164);
    assert_eq!(wave[44], 172);
    assert_eq!(*wave.last().unwrap(), 128);
    p["musique"]["orbite"] = Value::from(vec![0; 17]);
    assert!(validate(&p).is_err());
    p["musique"]["orbite"] = song;
    p["son"]["laser"][8] = Value::from(9);
    assert!(validate(&p).is_err());
}
#[test]
fn balises_export() {
    let p: Value = serde_json::from_str(include_str!("../../templates/balises.json")).unwrap();
    assert_eq!(profile(&p).unwrap(), ("balises", "1.0.0"));
    assert!(profile(&serde_json::json!({"distribution":{"name":"../foo"}})).is_err());
    let cpp = code(&p).unwrap();
    for token in [
        "front_village",
        "back_village",
        "map_village",
        "path_Vol",
        "atelier_mixer.fade(70,60)",
        "inventory.set(",
    ] {
        assert!(cpp.contains(token), "{token}");
    }
    let mut q = p.clone();
    q["scene"]["village"]["Herbe"]["layer"] = "terrain".into();
    assert!(code(&q).is_err());
    let mut q = p.clone();
    q["scene"]["village"]["Vol"]["path"] = "0,0".into();
    assert!(code(&q).is_err());
    let layout = |cpp: String| {
        cpp.split("resume_game(")
            .last()
            .unwrap()
            .split(',')
            .next()
            .unwrap()
            .to_owned()
    };
    let mut q = crate::usages::rename(&p, "scene", "village", "bourg").unwrap().project;
    q["scene"]["bourg"] = crate::refs::rename(&q["scene"]["bourg"], "Vol", "Trajet").unwrap();
    assert_eq!(layout(cpp), layout(code(&q).unwrap()));
}
