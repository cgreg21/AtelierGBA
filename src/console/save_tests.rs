use super::*;
/// Validation 1.4 : un garde déclenche deux fois son alerte dans la même trame.
/// Le journal F7 désigne les deux lignes, la correction n’en laisse qu’une et
/// la ROM F8 ne garde aucune instrumentation. Voir tests/alerte.sh.
#[test]
#[ignore = "Use tests/alerte.sh to compile the guard ROMs"]
fn guard_alert() {
    let Some(folder) = std::env::var_os("ALERTE_ROMS") else {
        return;
    };
    let folder = std::path::PathBuf::from(folder);
    let _guard = TEST_CORE.lock().unwrap_or_else(|e| e.into_inner());
    let p: serde_json::Value =
        serde_json::from_slice(&std::fs::read(folder.join("projet.json")).unwrap()).unwrap();
    let mut m = Console::new().unwrap();
    // Trames (numéro de la ROM) et événements `alerte.emit` relevés en 120 trames.
    let mut run = |name: &str| {
        let rom = folder.join(format!("{name}.gba"));
        let mut d = Diagnostics::new(&p);
        m.open_file(rom.to_str().unwrap(), false).unwrap();
        let mut alerts = vec![];
        for _ in 0..120 {
            m.step();
            if m.diagnostic_frame(&mut d) {
                let emits: Vec<String> = d
                    .latest
                    .iter()
                    .filter(|e| e.ends_with(" alerte.emit"))
                    .cloned()
                    .collect();
                if !emits.is_empty() {
                    alerts.push((d.frame, emits));
                }
            }
        }
        m.stop();
        (d, alerts)
    };
    let (d, alerts) = run("double");
    assert_eq!(
        alerts.iter().map(|(_, e)| e.clone()).collect::<Vec<_>>(),
        [vec![
            "garde.gbs:12 alerte.emit".to_owned(),
            "garde.gbs:15 alerte.emit".to_owned()
        ]],
        "deux émissions dans une seule trame"
    );
    let frame = alerts[0].0;
    // Chaque ligne du journal F7 ouvre le script à la ligne responsable.
    let lines: Vec<_> = d
        .events
        .iter()
        .filter(|e| e.contains("alerte.emit") && e.starts_with(&format!("#{frame:05}")))
        .filter_map(|e| crate::refs::location(e))
        .collect();
    assert_eq!(lines.len(), 2);
    assert!(lines.contains(&("garde", 12)) && lines.contains(&("garde", 15)));
    let (_, alerts) = run("corrige");
    assert_eq!(alerts.len(), 1, "une seule trame d’alerte");
    assert_eq!(alerts[0].1, ["garde.gbs:13 alerte.emit"]);
    assert_eq!(alerts[0].0, frame, "l’alerte reste à la même trame");
    let (d, alerts) = run("distribution");
    assert_eq!(d.frame, 0, "F8 sans zone de diagnostic");
    assert!(alerts.is_empty());
    let rom = std::fs::read(folder.join("distribution.gba")).unwrap();
    assert!(!rom.windows(5).any(|w| w == b".gbs:"), "F8 sans traces");
}
/// Données `@save` : relues dans leur case au démarrage, enregistrées par
/// Save.checkpoint(). Voir tests/sauvegarde.sh.
#[test]
#[ignore = "Use tests/sauvegarde.sh to compile the ROM"]
fn saved_variables() {
    let Some(source) = std::env::var_os("SAUVEGARDE_ROM") else {
        return;
    };
    let _guard = TEST_CORE.lock().unwrap_or_else(|e| e.into_inner());
    let dir = std::env::temp_dir().join(format!("atelier-save-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let rom = dir.join("sauvegarde.gba");
    std::fs::copy(source, &rom).unwrap();
    let mut m = Console::new().unwrap();
    // Cases 3 (visites) et 4 (vu) de l’inventaire, après 60 trames de jeu.
    let mut play = || {
        m.open_file(rom.to_str().unwrap(), false).unwrap();
        for _ in 0..60 {
            m.step();
        }
        m.stop();
        let data = std::fs::read(rom.with_extension("sav")).unwrap();
        assert!(recognized(&data));
        let slot = |i: usize| i32::from_le_bytes(data[416 + i * 4..420 + i * 4].try_into().unwrap());
        (slot(3), slot(4))
    };
    assert_eq!(play(), (1, 1), "première partie");
    assert_eq!(play(), (2, 1), "visites relues au démarrage");
    std::fs::remove_dir_all(dir).unwrap();
}
/// Emplacements de sauvegarde : une partie dans l’emplacement 1 conserve celle
/// de l’emplacement 0, et chacune reprend son propre compteur. Voir tests/sauvegarde.sh.
#[test]
#[ignore = "Use tests/sauvegarde.sh to compile the ROM"]
fn save_slots_in_mgba() {
    let Some(source) = std::env::var_os("EMPLACEMENTS_ROM") else {
        return;
    };
    let _guard = TEST_CORE.lock().unwrap_or_else(|e| e.into_inner());
    let dir = std::env::temp_dir().join(format!("atelier-slots-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let rom = dir.join("emplacements.gba");
    std::fs::copy(source, &rom).unwrap();
    let mut m = Console::new().unwrap();
    // Le titre ouvre l’emplacement 1 si A est maintenu, sinon l’emplacement 0.
    // Renvoie le record, puis la case 3 (visites) des emplacements 0 et 1.
    let mut play = |a: bool| {
        m.open_file(rom.to_str().unwrap(), false).unwrap();
        key(8, a);
        for _ in 0..60 {
            m.step();
        }
        key(8, false);
        m.stop();
        let data = std::fs::read(rom.with_extension("sav")).unwrap();
        assert!(recognized(&data), "sauvegarde reconnue par l’EDI");
        let word = |at: usize| i32::from_le_bytes(data[at..at + 4].try_into().unwrap());
        let visits = |slot: usize| {
            let at = slot * 1024 + 412;
            (word(at) == 0x494e5631).then(|| word(at + 4 + 3 * 4))
        };
        (record(&data).unwrap(), visits(0), visits(1))
    };
    assert_eq!(play(false), (0, Some(1), None), "première partie, emplacement 0");
    assert_eq!(play(true), (0, Some(1), Some(1)), "nouvelle partie, emplacement 1");
    assert_eq!(play(false), (5, Some(2), Some(1)), "reprise de l’emplacement 0");
    assert_eq!(play(true), (5, Some(2), Some(2)), "reprise de l’emplacement 1");
    std::fs::remove_dir_all(dir).unwrap();
}
/// Actions de jeu : `tirer` regroupe B et L, et la gâchette R est lisible en GBS.
/// Voir tests/actions.sh.
#[test]
#[ignore = "Use tests/actions.sh to compile the ROM"]
fn game_actions_in_mgba() {
    let Some(source) = std::env::var_os("ACTIONS_ROM") else {
        return;
    };
    let _guard = TEST_CORE.lock().unwrap_or_else(|e| e.into_inner());
    let dir = std::env::temp_dir().join(format!("atelier-actions-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let rom = dir.join("actions.gba");
    std::fs::copy(source, &rom).unwrap();
    let mut m = Console::new().unwrap();
    m.open_file(rom.to_str().unwrap(), false).unwrap();
    let press = |m: &Console, id| {
        for _ in 0..20 {
            m.step();
        }
        key(id, true);
        for _ in 0..4 {
            m.step();
        }
        key(id, false);
    };
    press(&m, 10); // L
    press(&m, 0); // B
    press(&m, 8); // A, hors de l’action
    press(&m, 11); // R
    for _ in 0..20 {
        m.step();
    }
    m.stop();
    let data = std::fs::read(rom.with_extension("sav")).unwrap();
    assert!(recognized(&data));
    let slot = |i: usize| i32::from_le_bytes(data[416 + i * 4..420 + i * 4].try_into().unwrap());
    assert_eq!((slot(1), slot(2)), (2, 1), "deux tirs, puis R");
    std::fs::remove_dir_all(dir).unwrap();
}
/// Syntaxe proche de GDScript (tests/gdscript.gbs) : la ROM F8 range ses
/// résultats dans l’inventaire, la ROM F7 trace print(). Voir tests/gdscript.sh.
#[test]
#[ignore = "Use tests/gdscript.sh to compile the ROMs"]
fn data_in_mgba() {
    let Some(folder) = std::env::var_os("DONNEES_ROMS") else {
        return;
    };
    let folder = std::path::PathBuf::from(folder);
    let _guard = TEST_CORE.lock().unwrap_or_else(|e| e.into_inner());
    let p: serde_json::Value =
        serde_json::from_slice(&std::fs::read(folder.join("projet.json")).unwrap()).unwrap();
    let mut m = Console::new().unwrap();
    let rom = folder.join("distribution.gba");
    m.open_file(rom.to_str().unwrap(), false).unwrap();
    for _ in 0..30 {
        m.step();
    }
    // Capture en PPM, convertie en PNG par tests/donnees.sh.
    {
        let shot = ImageSurface::create(Format::Rgb24, 240, 160).unwrap();
        {
            let c = gtk::cairo::Context::new(&shot).unwrap();
            c.set_source_surface(frame().unwrap(), 0., 0.).unwrap();
            c.paint().unwrap();
        }
        let stride = shot.stride() as usize;
        let d = shot.take_data().unwrap();
        let mut ppm = b"P6 240 160 255\n".to_vec();
        for y in 0..160 {
            for x in 0..240 {
                let i = y * stride + x * 4;
                ppm.extend([d[i + 2], d[i + 1], d[i]]);
            }
        }
        std::fs::write(folder.join("ecran.ppm"), ppm).unwrap();
    }
    m.stop();
    let data = std::fs::read(rom.with_extension("sav")).unwrap();
    assert!(recognized(&data));
    let slots: Vec<i32> = (0..18)
        .map(|i| i32::from_le_bytes(data[416 + i * 4..420 + i * 4].try_into().unwrap()))
        .collect();
    assert_eq!(slots, [5, 24, 60, 42, 73, 11, 8, 1, 32, 0, 15, 1, 7, 1, 44, 40, 2, 12]);
    let mut d = Diagnostics::new(&p);
    m.open_file(folder.join("diagnostic.gba").to_str().unwrap(), false)
        .unwrap();
    for _ in 0..30 {
        m.step();
        m.diagnostic_frame(&mut d);
    }
    m.stop();
    assert!(
        d.events.iter().any(|e| e.contains("partie.gbs:58 print sac  ·  2")),
        "{:?}",
        d.events
    );
}
#[test]
#[ignore]
fn await_receivers_in_mgba() {
    check_await_receivers("RECEPTION_ROMS", &[1, 2, 111], "partie.gbs:24 print fin  ·  111");
}
#[test]
#[ignore]
fn await_receiver_parameters_in_mgba() {
    check_await_receivers(
        "RECEPTION_PARAMETRES_ROMS",
        &[12, 12, 14, 16, 16, 20, 34, 0, 2, 2],
        "partie.gbs:37 print parametre  ·  7",
    );
}
#[test]
#[ignore]
fn inherited_scenes_in_mgba() {
    check_await_receivers(
        "HERITAGE_ROMS",
        &[77, 55, 30, 1, 7],
        "partie.gbs:12 print heritage  ·  77",
    );
}
