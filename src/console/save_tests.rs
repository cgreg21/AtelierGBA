use super::essai::*;
use super::*;
/// Un garde déclenche deux fois son alerte dans la même trame. Le journal F7 désigne
/// les deux lignes, la correction n’en laisse qu’une et le jeu F5 n’a aucune trace.
#[test]
#[ignore = "mGBA"]
fn guard_alert() {
    let double = "extends Node2D\nsignal alerte\nvar vu = false\nvar image = 0\n\nfunc _process(delta):\n    image += 1\n    \
        if image >= 30 and not vu:\n        alerte.emit()\n    \
        if image >= 30 and not vu:\n        alerte.emit()\n        vu = true\n";
    let fixed = double.replacen("    if image >= 30 and not vu:\n        alerte.emit()\n", "", 1);
    // Trames (numéro de la ROM) et événements `alerte.emit` relevés en 120 trames.
    let run = |src: &str, command: &str| {
        let mut p = partie("extends Node2D\n");
        p["script"]["garde"] = src.into();
        p["scene"]["jardin"]["World"]["script"] = "garde".into();
        let rom = compile(&p, command);
        let mut e = Essai::new(&rom);
        e.start();
        let mut d = Diagnostics::new(&p);
        let mut alerts = vec![];
        for _ in 0..120 {
            e.m.step();
            if e.m.diagnostic_frame(&mut d) {
                let mut emits = d.latest.clone();
                emits.retain(|e| e.ends_with(" alerte.emit"));
                if !emits.is_empty() {
                    alerts.push((d.frame, emits));
                }
            }
        }
        (d, alerts, rom)
    };
    let (d, alerts, _) = run(double, "--diagnostic");
    let frame = alerts[0].0;
    let lines = ["garde.gbs:9 alerte.emit".to_owned(), "garde.gbs:11 alerte.emit".to_owned()];
    assert_eq!(alerts, [(frame, lines.to_vec())], "deux émissions dans une seule trame");
    // Chaque ligne du journal F7 ouvre le script à la ligne responsable.
    let places: Vec<_> = d
        .events
        .iter()
        .filter(|e| e.contains("alerte.emit") && e.starts_with(&format!("#{frame:05}")))
        .filter_map(|e| crate::refs::location(e))
        .collect();
    assert_eq!(places.len(), 2);
    assert!(places.contains(&("garde", 9)) && places.contains(&("garde", 11)));
    let (_, alerts, _) = run(&fixed, "--diagnostic");
    assert_eq!(alerts, [(frame, lines[..1].to_vec())], "une seule alerte, à la même trame");
    let (d, alerts, rom) = run(&fixed, "--build");
    assert_eq!(d.frame, 0, "F5 sans zone de diagnostic");
    assert!(alerts.is_empty());
    assert!(!rom.windows(5).any(|w| w == b".gbs:"), "F5 sans traces");
}
/// Compte ses parties dans une donnée `@save`, relue au démarrage.
const VISITES: &str = "extends Node2D\n@save(3) var visites = 0\n@save(4) var vu = false\n\nfunc _ready():\n    \
    visites += 1\n    vu = true\n    if Save.slot_used(1):\n        Save.submit(5)\n    Save.checkpoint()\n";
#[test]
#[ignore = "mGBA"]
fn saved_variables() {
    let mut e = Essai::launch(&partie(&VISITES.replace("Save.slot_used(1)", "false")));
    e.run(60);
    assert_eq!((e.slot(3), e.slot(4)), (1, 1), "première partie");
    e.start();
    e.run(60);
    assert_eq!((e.slot(3), e.slot(4)), (2, 1), "visites relues au démarrage");
}
/// Une partie dans l’emplacement 1 conserve celle de l’emplacement 0, et chacune
/// reprend son propre compteur.
#[test]
#[ignore = "mGBA"]
fn save_slots_in_mgba() {
    let mut p = partie(VISITES);
    p["script"]["accueil"] = "extends Node2D\nvar image = 0\n\nfunc _process(delta):\n    image += 1\n    if image == 20:\n        \
        if Input.is_action_pressed(\"a\"):\n            Save.load(1, \"jardin\")\n        \
        else:\n            Save.load(0, \"jardin\")\n"
        .into();
    let mut root = p["scene"]["victoire"]["World"].clone();
    root["script"] = "accueil".into();
    p["scene"]["titre"] = serde_json::json!({ "World": root });
    p["start"] = "titre".into();
    let mut e = Essai::new(&compile(&p, "--build"));
    // Le titre ouvre l’emplacement 1 si A est maintenu, sinon l’emplacement 0.
    // Renvoie le record, puis la case 3 (visites) des emplacements 0 et 1.
    let mut play = |a: bool| {
        e.start();
        key(A, a);
        e.run(60);
        let visits = |slot: usize| {
            let at = slot * 256 + 103;
            (e.word(at) == 0x494e5631).then(|| e.word(at + 4))
        };
        (record(&e.saved()).unwrap(), visits(0), visits(1))
    };
    assert_eq!(play(false), (0, Some(1), None), "première partie, emplacement 0");
    assert_eq!(play(true), (0, Some(1), Some(1)), "nouvelle partie, emplacement 1");
    assert_eq!(play(false), (5, Some(2), Some(1)), "reprise de l’emplacement 0");
    assert_eq!(play(true), (5, Some(2), Some(2)), "reprise de l’emplacement 1");
}
/// `tirer` regroupe B et L, et la gâchette R est lisible en GBS.
#[test]
#[ignore = "mGBA"]
fn game_actions_in_mgba() {
    let mut p = partie(
        "extends Node2D\n\nfunc _process(delta):\n    if Input.is_action_just_pressed(\"tirer\"):\n        \
         Save.set(1, Save.get(1) + 1)\n        Save.checkpoint()\n    if Input.is_action_just_pressed(\"r\"):\n        \
         Save.set(2, Save.get(2) + 1)\n        Save.checkpoint()\n",
    );
    p["actions"] = serde_json::json!({"tirer": ["b", "l"]});
    let e = Essai::launch(&p);
    for id in [L, B, A, R] {
        e.run(20);
        e.hold(id, 4);
    }
    e.run(20);
    assert_eq!((e.slot(1), e.slot(2)), (2, 1), "deux tirs, puis R");
}
