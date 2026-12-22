//! Projets récents et emplacement par défaut, sans interface.
use serde_json::Value;
use std::{fs, path::{Path, PathBuf}};

pub(crate) fn config() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(std::env::temp_dir)
        .join("atelier-gba/projets-recents.json")
}

pub(crate) fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Dossiers sources connus, du plus récemment ouvert au plus ancien.
pub(crate) fn recents() -> Vec<(PathBuf, u64)> {
    let v: Value = fs::read(config())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(Value::Null);
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| Some((PathBuf::from(e["chemin"].as_str()?), e["ouvert"].as_u64().unwrap_or(0))))
        .collect()
}

pub(crate) fn store(list: &[(PathBuf, u64)]) {
    let v: Vec<Value> = list
        .iter()
        .map(|(p, t)| serde_json::json!({"chemin": p.display().to_string(), "ouvert": t}))
        .collect();
    let path = config();
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let _ = crate::disk::replace(&path, &serde_json::to_vec_pretty(&v).unwrap_or_default());
}

/// Place le dossier en tête des projets récents.
pub(crate) fn remember(dir: &Path) {
    let mut list = recents();
    list.retain(|(p, _)| p != dir);
    list.insert(0, (dir.to_owned(), now()));
    list.truncate(40);
    store(&list);
}

pub(crate) fn forget(dir: &Path) {
    let mut list = recents();
    list.retain(|(p, _)| p != dir);
    store(&list);
}

pub(crate) fn ago(t: u64) -> String {
    let d = now().saturating_sub(t);
    match d {
        0..=3599 => "il y a moins d’une heure".into(),
        3600..=86399 => format!("il y a {} h", d / 3600),
        _ => format!("il y a {} j", d / 86400),
    }
}

pub(crate) fn default_location() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Projets GBA")
}
