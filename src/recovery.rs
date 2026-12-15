use crate::{project, scene};
use serde_json::Value;
use std::{
    fs,
    io::{self, Write},
    path::Path,
};

const PREVIOUS: &str = "projet.precedent.json";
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
fn replace(path: &Path, data: &[u8]) -> io::Result<()> {
    let temp = path.with_extension(format!("json.{}.tmp", std::process::id()));
    let mut file = fs::File::create_new(&temp)?;
    let result = (|| {
        file.write_all(data)?;
        file.sync_all()?;
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}
pub fn save(folder: &Path, p: &Value) -> io::Result<()> {
    let path = folder.join("projet.json");
    let bytes = serde_json::to_vec_pretty(p)?;
    match fs::read(&path) {
        Ok(old) => {
            if old == bytes {
                return Ok(());
            }
            let prior = parse(&old).map_err(|e| {
                io::Error::other(format!(
                    "Fichier sur disque illisible, copie conservée · {e}"
                ))
            })?;
            // JSON object order affects scene indices and the starting node.
            if serde_json::to_vec_pretty(&prior)? == bytes {
                return Ok(());
            }
            replace(&folder.join(PREVIOUS), &old)?;
        }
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
    let mut p: Value = serde_json::from_str(include_str!("../templates/relais.json")).unwrap();
    save(&dir, &p).unwrap();
    let old = p.clone();
    p["script"]["course"] = "func _ready():\n    pass".into();
    save(&dir, &p).unwrap();
    save(&dir, &p).unwrap();
    assert_eq!(previous(&dir).unwrap(), old);
    fs::write(dir.join("projet.json"), b"{").unwrap();
    assert!(save(&dir, &p).is_err());
    assert_eq!(previous(&dir).unwrap(), old);
    assert_eq!(fs::read(dir.join("projet.json")).unwrap(), b"{");
    fs::remove_dir_all(dir).unwrap();
}

fn session_file(folder: &Path) -> std::path::PathBuf {
    static SESSION: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    folder.join(SESSION.get_or_init(|| {
        format!(
            "projet.secours.{}.{}.json",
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
pub fn latest(folder: &Path) -> io::Result<Value> {
    let mut copies = vec![];
    for entry in fs::read_dir(folder)?.flatten() {
        let path = entry.path();
        if entry.file_type().is_ok_and(|t| t.is_file())
            && entry
                .file_name()
                .to_str()
                .is_some_and(|s| s.starts_with("projet.secours.") && s.ends_with(".json"))
            && path != session_file(folder)
        {
            copies.push(path);
        }
    }
    copies.sort();
    copies
        .into_iter()
        .rev()
        .find_map(|path| parse(&fs::read(path).ok()?).ok())
        .ok_or_else(|| io::Error::other("Aucune copie automatique récupérable"))
}
#[test]
fn crash_recovery() {
    let dir = std::env::temp_dir().join(format!("secours-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let mut p: Value = serde_json::from_str(include_str!("../templates/balises.json")).unwrap();
    save(&dir, &p).unwrap();
    p["scene"]["village"]["Hero"]["x"] = 2.into();
    snapshot(&dir, &p).unwrap();
    assert!(latest(&dir).is_err());
    fs::rename(session_file(&dir), dir.join("projet.secours.1.json")).unwrap();
    assert_eq!(latest(&dir).unwrap(), p);
    snapshot(&dir, &p).unwrap();
    saved(&dir);
    assert!(!session_file(&dir).exists());
    assert_ne!(
        parse(&fs::read(dir.join("projet.json")).unwrap()).unwrap(),
        p
    );
    fs::remove_dir_all(dir).unwrap();
}
