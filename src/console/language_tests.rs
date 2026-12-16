use super::*;
#[cfg(test)]
pub(super) fn check_await_receivers(env: &str, expected: &[i32], trace: &str) {
    let Some(folder) = std::env::var_os(env) else {
        return;
    };
    let folder = std::path::PathBuf::from(folder);
    let _guard = TEST_CORE.lock().unwrap_or_else(|e| e.into_inner());
    let p: serde_json::Value =
        serde_json::from_slice(&std::fs::read(folder.join("projet.json")).unwrap()).unwrap();
    let mut m = Console::new().unwrap();
    let rom = folder.join("distribution.gba");
    m.open_file(rom.to_str().unwrap(), false).unwrap();
    for _ in 0..50 {
        m.step();
    }
    m.stop();
    let data = std::fs::read(rom.with_extension("sav")).unwrap();
    assert!(recognized(&data));
    let slots: Vec<i32> = (0..expected.len())
        .map(|i| i32::from_le_bytes(data[416 + i * 4..420 + i * 4].try_into().unwrap()))
        .collect();
    // Les émissions pendant l’attente ne modifient ni les paramètres ni le nombre d’appels.
    assert_eq!(slots, expected);
    let mut d = Diagnostics::new(&p);
    m.open_file(folder.join("diagnostic.gba").to_str().unwrap(), false)
        .unwrap();
    for _ in 0..50 {
        m.step();
        m.diagnostic_frame(&mut d);
    }
    m.stop();
    assert!(d.events.iter().any(|e| e.ends_with(trace)), "{:?}", d.events);
}
#[test]
#[ignore]
fn await_functions_in_mgba() {
    let Some(folder) = std::env::var_os("ATTENTE_ROMS") else {
        return;
    };
    let folder = std::path::PathBuf::from(folder);
    let _guard = TEST_CORE.lock().unwrap_or_else(|e| e.into_inner());
    let p: serde_json::Value =
        serde_json::from_slice(&std::fs::read(folder.join("projet.json")).unwrap()).unwrap();
    let mut m = Console::new().unwrap();
    let rom = folder.join("distribution.gba");
    m.open_file(rom.to_str().unwrap(), false).unwrap();
    for _ in 0..40 {
        m.step();
    }
    m.stop();
    let data = std::fs::read(rom.with_extension("sav")).unwrap();
    assert!(recognized(&data));
    let slots: Vec<i32> = (0..4)
        .map(|i| i32::from_le_bytes(data[416 + i * 4..420 + i * 4].try_into().unwrap()))
        .collect();
    assert_eq!(slots, [26, 13, 17, 111]);
    let mut d = Diagnostics::new(&p);
    m.open_file(folder.join("diagnostic.gba").to_str().unwrap(), false)
        .unwrap();
    for _ in 0..40 {
        m.step();
        m.diagnostic_frame(&mut d);
    }
    m.stop();
    assert!(
        d.events
            .iter()
            .any(|e| e.ends_with("partie.gbs:28 print double  ·  26")),
        "{:?}",
        d.events
    );
}
#[test]
#[ignore]
fn cross_recursion_in_mgba() {
    let Some(folder) = std::env::var_os("CROISEE_ROMS") else {
        return;
    };
    let folder = std::path::PathBuf::from(folder);
    let _guard = TEST_CORE.lock().unwrap_or_else(|e| e.into_inner());
    let mut m = Console::new().unwrap();
    let rom = folder.join("distribution.gba");
    m.open_file(rom.to_str().unwrap(), false).unwrap();
    for _ in 0..20 {
        m.step();
    }
    m.stop();
    let data = std::fs::read(rom.with_extension("sav")).unwrap();
    assert!(recognized(&data));
    let slots: Vec<i32> = (0..7)
        .map(|i| i32::from_le_bytes(data[416 + i * 4..420 + i * 4].try_into().unwrap()))
        .collect();
    assert_eq!(slots, [1, 0, 66, 6, 0, 1, 15]);
}
#[test]
#[ignore]
fn words_in_mgba() {
    let Some(folder) = std::env::var_os("MOTS_ROMS") else {
        return;
    };
    let folder = std::path::PathBuf::from(folder);
    let _guard = TEST_CORE.lock().unwrap_or_else(|e| e.into_inner());
    let p: serde_json::Value =
        serde_json::from_slice(&std::fs::read(folder.join("projet.json")).unwrap()).unwrap();
    let mut m = Console::new().unwrap();
    let rom = folder.join("distribution.gba");
    m.open_file(rom.to_str().unwrap(), false).unwrap();
    for _ in 0..20 {
        m.step();
    }
    m.stop();
    let data = std::fs::read(rom.with_extension("sav")).unwrap();
    assert!(recognized(&data));
    let slots: Vec<i32> = (0..8)
        .map(|i| i32::from_le_bytes(data[416 + i * 4..420 + i * 4].try_into().unwrap()))
        .collect();
    assert_eq!(slots, [4, 1, 3, 1, 7, 1, 11, 12]);
    let mut d = Diagnostics::new(&p);
    m.open_file(folder.join("diagnostic.gba").to_str().unwrap(), false)
        .unwrap();
    for _ in 0..10 {
        m.step();
        m.diagnostic_frame(&mut d);
    }
    m.stop();
    for line in [
        "partie.gbs:26 print Bonjour pomme n=4",
        "partie.gbs:27 print pos(1, 2)",
        "partie.gbs:28 print vies  ·  3",
    ] {
        assert!(d.events.iter().any(|e| e.ends_with(line)), "{line} · {:?}", d.events);
    }
}
#[test]
#[ignore]
fn texts_in_mgba() {
    let Some(folder) = std::env::var_os("TEXTES_ROMS") else {
        return;
    };
    let folder = std::path::PathBuf::from(folder);
    let _guard = TEST_CORE.lock().unwrap_or_else(|e| e.into_inner());
    let mut m = Console::new().unwrap();
    let rom = folder.join("distribution.gba");
    m.open_file(rom.to_str().unwrap(), false).unwrap();
    for _ in 0..20 {
        m.step();
    }
    m.stop();
    let data = std::fs::read(rom.with_extension("sav")).unwrap();
    assert!(recognized(&data));
    let slots: Vec<i32> = (0..19)
        .map(|i| i32::from_le_bytes(data[416 + i * 4..420 + i * 4].try_into().unwrap()))
        .collect();
    assert_eq!(slots, [1, 1, 1, 1, 6, 1, 1, 80, 1, 1, 1, 1, 36, 5, 1, 1, 1, 1, 1]);
}
#[test]
#[ignore]
fn vectors_in_mgba() {
    let Some(folder) = std::env::var_os("VECTEURS_ROMS") else {
        return;
    };
    let folder = std::path::PathBuf::from(folder);
    let _guard = TEST_CORE.lock().unwrap_or_else(|e| e.into_inner());
    let p: serde_json::Value =
        serde_json::from_slice(&std::fs::read(folder.join("projet.json")).unwrap()).unwrap();
    let mut m = Console::new().unwrap();
    let rom = folder.join("distribution.gba");
    m.open_file(rom.to_str().unwrap(), false).unwrap();
    // Droite et bas tenus : une diagonale pour Input.get_vector.
    key(7, true);
    key(5, true);
    for _ in 0..40 {
        m.step();
    }
    key(7, false);
    key(5, false);
    m.stop();
    let data = std::fs::read(rom.with_extension("sav")).unwrap();
    assert!(recognized(&data));
    let slots: Vec<i32> = (0..19)
        .map(|i| i32::from_le_bytes(data[416 + i * 4..420 + i * 4].try_into().unwrap()))
        .collect();
    assert_eq!(
        slots,
        [5, 61, 500, 46, 28, 1, 175, 25, 15, 9, 1, 7, 15, 18, 19, 9, 3, 71, 2]
    );
    let mut d = Diagnostics::new(&p);
    m.open_file(folder.join("diagnostic.gba").to_str().unwrap(), false)
        .unwrap();
    for _ in 0..10 {
        m.step();
        m.diagnostic_frame(&mut d);
    }
    m.stop();
    assert!(
        d.events
            .iter()
            .any(|e| e.contains("partie.gbs:51 print vitesse  ·  21")),
        "{:?}",
        d.events
    );
}
#[test]
#[ignore]
fn functions_in_mgba() {
    let Some(folder) = std::env::var_os("FONCTIONS_ROMS") else {
        return;
    };
    let folder = std::path::PathBuf::from(folder);
    let _guard = TEST_CORE.lock().unwrap_or_else(|e| e.into_inner());
    let p: serde_json::Value =
        serde_json::from_slice(&std::fs::read(folder.join("projet.json")).unwrap()).unwrap();
    let mut m = Console::new().unwrap();
    let rom = folder.join("distribution.gba");
    m.open_file(rom.to_str().unwrap(), false).unwrap();
    for _ in 0..60 {
        m.step();
    }
    m.stop();
    let data = std::fs::read(rom.with_extension("sav")).unwrap();
    assert!(recognized(&data));
    let slots: Vec<i32> = (0..9)
        .map(|i| i32::from_le_bytes(data[416 + i * 4..420 + i * 4].try_into().unwrap()))
        .collect();
    assert_eq!(slots, [720, 55, 64, 5, 7, 14, 8, 29, 40]);
    let mut d = Diagnostics::new(&p);
    m.open_file(folder.join("diagnostic.gba").to_str().unwrap(), false)
        .unwrap();
    for _ in 0..60 {
        m.step();
        m.diagnostic_frame(&mut d);
    }
    m.stop();
    assert!(
        d.events.iter().any(|e| e.contains("partie.gbs:41 print etape  ·  29")),
        "{:?}",
        d.events
    );
}
#[test]
#[ignore]
fn nodes_in_mgba() {
    let Some(folder) = std::env::var_os("NOEUDS_ROMS") else {
        return;
    };
    let folder = std::path::PathBuf::from(folder);
    let _guard = TEST_CORE.lock().unwrap_or_else(|e| e.into_inner());
    let p: serde_json::Value =
        serde_json::from_slice(&std::fs::read(folder.join("projet.json")).unwrap()).unwrap();
    let mut m = Console::new().unwrap();
    let rom = folder.join("distribution.gba");
    m.open_file(rom.to_str().unwrap(), false).unwrap();
    for _ in 0..40 {
        m.step();
    }
    m.stop();
    let data = std::fs::read(rom.with_extension("sav")).unwrap();
    assert!(recognized(&data));
    let slots: Vec<i32> = (0..10)
        .map(|i| i32::from_le_bytes(data[416 + i * 4..420 + i * 4].try_into().unwrap()))
        .collect();
    assert_eq!(slots, [3, 2, 1, 2, 1, 1, 3, 3, 1, 24]);
    let mut d = Diagnostics::new(&p);
    m.open_file(folder.join("diagnostic.gba").to_str().unwrap(), false)
        .unwrap();
    for _ in 0..40 {
        m.step();
        m.diagnostic_frame(&mut d);
    }
    m.stop();
    assert!(
        d.events.iter().any(|e| e.contains("partie.gbs:65 print fin  ·  1")),
        "{:?}",
        d.events
    );
}
#[test]
#[ignore]
fn gdscript_in_mgba() {
    let Some(folder) = std::env::var_os("GDSCRIPT_ROMS") else {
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
    m.stop();
    let data = std::fs::read(rom.with_extension("sav")).unwrap();
    assert!(recognized(&data));
    let slots: Vec<i32> = (0..9)
        .map(|i| i32::from_le_bytes(data[416 + i * 4..420 + i * 4].try_into().unwrap()))
        .collect();
    assert_eq!(slots, [5, 10, 23, 90, 9, 1, 7, 2, 1]);
    let mut d = Diagnostics::new(&p);
    m.open_file(folder.join("diagnostic.gba").to_str().unwrap(), false)
        .unwrap();
    for _ in 0..30 {
        m.step();
        m.diagnostic_frame(&mut d);
    }
    m.stop();
    assert!(
        d.events.iter().any(|e| e.contains("partie.gbs:49 print compte  ·  5")),
        "{:?}",
        d.events
    );
}
