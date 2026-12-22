use crate::{disk::replace, project, scene};
use serde_json::Value;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

const PREVIOUS: &str = "precedent.json";
/// Copie mise de côté quand elle ne peut plus être relue.
const UNREADABLE: &str = "illisible.json";
pub fn parse(bytes: &[u8]) -> io::Result<Value> {
    let p: Value = serde_json::from_slice(bytes)?;
    project::validate(&p).map_err(io::Error::other)?;
    if !p["scene"].is_null() {
        scene::validate(&p).map_err(io::Error::other)?;
    }
    Ok(p)
}
pub fn previous(folder: &Path) -> io::Result<Value> {
    parse(&fs::read(folder.join(PREVIOUS))?)
}
pub fn save(folder: &Path, p: &Value) -> io::Result<()> {
    let path = folder.join("dernier.json");
    let bytes = serde_json::to_vec_pretty(p)?;
    match fs::read(&path) {
        Ok(old) if old == bytes => return Ok(()),
        Ok(old) => match parse(&old) {
            // JSON object order affects scene indices and the starting node.
            Ok(prior) if serde_json::to_vec_pretty(&prior)? == bytes => return Ok(()),
            Ok(_) => replace(&folder.join(PREVIOUS), &old)?,
            Err(_) => fs::rename(&path, folder.join(UNREADABLE))?,
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => (),
        Err(e) => return Err(e),
    }
    replace(&path, &bytes)?;
    fs::File::open(folder)?.sync_all()
}

#[test]
fn keep_last_distinct_project() {
    let dir = std::env::temp_dir().join(format!("atelier-save-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let mut p: Value = serde_json::from_str(include_str!("../../templates/relais.json")).unwrap();
    save(&dir, &p).unwrap();
    let old = p.clone();
    p["script"]["course"] = "func _ready():\n    pass".into();
    save(&dir, &p).unwrap();
    save(&dir, &p).unwrap();
    assert_eq!(previous(&dir).unwrap(), old);
    // Une copie abîmée est mise de côté sans bloquer l’enregistrement.
    fs::write(dir.join("dernier.json"), b"{").unwrap();
    save(&dir, &p).unwrap();
    assert_eq!(previous(&dir).unwrap(), old);
    assert_eq!(fs::read(dir.join(UNREADABLE)).unwrap(), b"{");
    assert_eq!(parse(&fs::read(dir.join("dernier.json")).unwrap()).unwrap(), p);
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn an_invalid_state_does_not_block_later_saves() {
    let dir = std::env::temp_dir().join(format!("atelier-invalide-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let good: Value = serde_json::from_str(include_str!("../../templates/relais.json")).unwrap();
    let mut bad = good.clone();
    bad["start"] = "absente".into();
    save(&dir, &bad).unwrap();
    let result = save(&dir, &good);
    fs::remove_dir_all(dir).unwrap();
    result.unwrap();
}

fn session_file(folder: &Path) -> PathBuf {
    static SESSION: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    folder.join(SESSION.get_or_init(|| {
        format!(
            "secours.{}.{}.json",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos(),
            std::process::id()
        )
    }))
}
pub fn snapshot(folder: &Path, p: &Value) -> io::Result<()> {
    let bytes = serde_json::to_vec(p)?;
    parse(&bytes)?;
    replace(&session_file(folder), &bytes)
}
pub fn saved(folder: &Path) {
    let _ = fs::remove_file(session_file(folder));
}
/// Copie automatique la plus récente d’une session interrompue, et son fichier.
pub fn latest(folder: &Path) -> io::Result<(PathBuf, Value)> {
    let mut copies = vec![];
    for entry in fs::read_dir(folder)?.flatten() {
        let path = entry.path();
        if entry.file_type().is_ok_and(|t| t.is_file())
            && entry
                .file_name()
                .to_str()
                .is_some_and(|s| s.starts_with("secours.") && s.ends_with(".json"))
            && path != session_file(folder)
        {
            copies.push(path);
        }
    }
    copies.sort();
    copies
        .into_iter()
        .rev()
        .find_map(|path| parse(&fs::read(&path).ok()?).ok().map(|p| (path, p)))
        .ok_or_else(|| io::Error::other("Aucune copie automatique récupérable"))
}
#[test]
fn crash_recovery() {
    let dir = std::env::temp_dir().join(format!("secours-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let mut p: Value = serde_json::from_str(include_str!("../../templates/balises.json")).unwrap();
    save(&dir, &p).unwrap();
    p["scene"]["village"]["Hero"]["x"] = 2.into();
    snapshot(&dir, &p).unwrap();
    assert!(latest(&dir).is_err());
    fs::rename(session_file(&dir), dir.join("secours.1.json")).unwrap();
    assert_eq!(latest(&dir).unwrap().1, p);
    snapshot(&dir, &p).unwrap();
    saved(&dir);
    assert!(!session_file(&dir).exists());
    assert_ne!(parse(&fs::read(dir.join("dernier.json")).unwrap()).unwrap(), p);
    fs::remove_dir_all(dir).unwrap();
}
