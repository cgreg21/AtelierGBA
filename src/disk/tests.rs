use super::*;

fn temp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("atelier-disk-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    d
}

#[test]
fn round_trip_every_template() {
    for (i, src) in [
        include_str!("../../templates/luciole.json"),
        include_str!("../../templates/rpg.json"),
        include_str!("../../templates/aventure.json"),
        include_str!("../../templates/balises.json"),
    ]
    .into_iter()
    .enumerate()
    {
        let p: Value = serde_json::from_str(src).unwrap();
        let dir = temp(&format!("rt{i}"));
        create(&dir, &p).unwrap();
        let back = load(&dir).unwrap();
        assert_eq!(back, p, "modèle {i}");
        // L’ordre compte aussi : ressources, scènes et nœuds.
        for (kind, _) in KINDS {
            assert_eq!(
                serde_json::to_string(&back[kind]).unwrap(),
                serde_json::to_string(&p[kind]).unwrap(),
                "modèle {i} · {kind}"
            );
        }
        // Rien que des sources : le réglage et les ressources.
        for e in fs::read_dir(&dir).unwrap().flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            assert!(
                n == MANIFEST || KINDS.iter().any(|(_, x)| n.ends_with(&format!(".{x}"))),
                "{n}"
            );
        }
        fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn folders_rename_and_delete_follow_the_disk() {
    let mut p: Value = serde_json::from_str(include_str!("../../templates/luciole.json")).unwrap();
    let dir = temp("dossiers");
    create(&dir, &p).unwrap();
    usages::set_folder(&mut p, "sprite", "pilote", "persos/heros").unwrap();
    save(&dir, &p).unwrap();
    assert!(dir.join("persos/heros/pilote.bmp").is_file());
    assert!(!dir.join("pilote.bmp").exists());
    assert_eq!(load(&dir).unwrap(), p);
    usages::set_folder(&mut p, "sprite", "pilote", "").unwrap();
    p["script"].as_object_mut().unwrap().shift_remove("fin");
    save(&dir, &p).unwrap();
    assert!(!dir.join("persos").exists(), "dossier vidé retiré");
    assert!(!dir.join("fin.gbs").exists());
    assert_eq!(load(&dir).unwrap(), p);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn foreign_bmp_and_bad_names() {
    let dir = temp("import");
    let p: Value = serde_json::from_str(include_str!("../../templates/luciole.json")).unwrap();
    create(&dir, &p).unwrap();
    // BMP 24 bits d’un autre logiciel : couleurs ramenées à la palette.
    let (w, h) = (8u32, 8u32);
    let mut b = vec![0u8; 54];
    b[..2].copy_from_slice(b"BM");
    for (o, v) in [(10, 54u32), (14, 40), (18, w), (22, h), (26, 0x180001)] {
        b[o..o + 4].copy_from_slice(&v.to_le_bytes());
    }
    for _ in 0..w * h {
        b.extend([0xfe, 0xfe, 0xfe]); // presque blanc
    }
    fs::write(dir.join("etoile.bmp"), &b).unwrap();
    let back = load(&dir).unwrap();
    let img = sprites::image(&back["sprite"]["etoile"]).unwrap();
    assert!(img.px.iter().all(|&i| project::COLORS[i as usize] == 0xffffff));
    fs::write(dir.join("Mauvais.gbs"), "").unwrap();
    assert!(load(&dir).unwrap_err().to_string().contains("Mauvais.gbs"));
    fs::remove_file(dir.join("Mauvais.gbs")).unwrap();
    fs::write(dir.join("etoile.gbs"), "").unwrap();
    assert!(load(&dir).unwrap_err().to_string().contains("déjà pris"));
    fs::remove_dir_all(dir).unwrap();
}

fn luciole() -> Value {
    serde_json::from_str(include_str!("../../templates/luciole.json")).unwrap()
}

#[test]
fn failed_move_keeps_the_original() {
    let mut p = luciole();
    let dir = temp("echec");
    create(&dir, &p).unwrap();
    // Un fichier occupe le nom du dossier de destination.
    fs::write(dir.join("persos"), "").unwrap();
    usages::set_folder(&mut p, "sprite", "pilote", "persos").unwrap();
    assert!(save(&dir, &p).is_err());
    assert!(dir.join("pilote.bmp").is_file());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn outside_changes_survive_a_save() {
    let mut p = luciole();
    let dir = temp("exterieur");
    create(&dir, &p).unwrap();
    // git pull pendant que le projet est ouvert : un script de plus, un autre modifié.
    fs::write(dir.join("nouveau.gbs"), "func _ready():\n    pass\n").unwrap();
    fs::write(dir.join("fin.gbs"), "# modifié ailleurs\n").unwrap();
    p["distribution"] = json!({"name": "essai", "version": "2"});
    save(&dir, &p).unwrap();
    assert!(dir.join("nouveau.gbs").is_file());
    assert_eq!(fs::read_to_string(dir.join("fin.gbs")).unwrap(), "# modifié ailleurs\n");
    // À la réouverture, l’EDI les connaît : il peut les modifier et les supprimer.
    let mut p = open(&dir).unwrap();
    assert_eq!(p["script"]["fin"], "# modifié ailleurs\n");
    p["script"]["fin"] = "# modifié ici\n".into();
    p["script"].as_object_mut().unwrap().shift_remove("nouveau");
    save(&dir, &p).unwrap();
    assert!(!dir.join("nouveau.gbs").exists());
    assert_eq!(load(&dir).unwrap(), p);
    fs::remove_dir_all(dir).unwrap();
}
