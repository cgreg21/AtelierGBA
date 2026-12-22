//! Création et récupération des dossiers de projet, sans interface.
use crate::{disk, project, recovery};
use serde_json::Value;
use std::{
    fs,
    io::{self, Error},
    path::{Path, PathBuf},
};

/// Dossier d’un projet nommé, sous `projects`.
pub fn folder_in(projects: &Path, name: &str) -> io::Result<PathBuf> {
    if !project::valid(name) {
        return Err(Error::other("Nom de projet invalide"));
    }
    Ok(projects.join(name))
}

/// Crée un dossier source neuf sous `projects`. Un nom déjà utilisé est refusé.
pub fn create_in(projects: &Path, name: &str, p: &Value) -> io::Result<PathBuf> {
    project::validate(p).map_err(Error::other)?;
    let path = folder_in(projects, name)?;
    fs::create_dir_all(projects)?;
    fs::create_dir(&path)?;
    disk::create(&path, p)?;
    Ok(path)
}

/// Premier nom `secoursN` libre sous `projects`.
pub fn rescue_name(projects: &Path) -> String {
    (1..)
        .map(|i| format!("secours{i}"))
        .find(|n| !projects.join(n).exists())
        .unwrap_or_default()
}

/// Crée un projet à partir de la version précédente enregistrée dans `work`.
pub fn recover_in(projects: &Path, name: &str, work: &Path) -> io::Result<PathBuf> {
    let p = recovery::previous(work)
        .map_err(|e| Error::other(format!("Version précédente indisponible · {e}")))?;
    create_in(projects, name, &p)
}

/// Crée un projet à partir de la dernière copie automatique de `work`, puis retire
/// cette copie : elle n’est plus proposée à l’ouverture.
pub fn rescue_in(projects: &Path, name: &str, work: &Path) -> io::Result<PathBuf> {
    let (copy, p) = recovery::latest(work)?;
    let dir = create_in(projects, name, &p)?;
    fs::remove_file(copy)?;
    Ok(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("atelier-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }
    fn relay() -> Value {
        serde_json::from_str(include_str!("../../templates/relais.json")).unwrap()
    }

    #[test]
    fn create_then_load_round_trip() {
        let base = temp("projets-creer");
        let p = relay();
        let dir = create_in(&base, "mon_jeu", &p).unwrap();
        assert_eq!(disk::load(&dir).unwrap(), p);
        assert!(create_in(&base, "mon_jeu", &p).is_err());
        assert!(folder_in(&base, "../ailleurs").is_err());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn a_rescued_copy_is_offered_only_once() {
        let base = temp("projets-secours");
        let work = temp("travail-secours");
        let p = relay();
        let copy = work.join("secours.1.1.json");
        fs::write(&copy, p.to_string()).unwrap();
        fs::create_dir(base.join("pris")).unwrap();
        assert!(rescue_in(&base, "pris", &work).is_err());
        assert!(copy.is_file(), "un échec garde la copie");
        let dir = rescue_in(&base, "sauve", &work).unwrap();
        assert_eq!(disk::load(&dir).unwrap(), p);
        assert!(recovery::latest(&work).is_err());
        fs::remove_dir_all(base).unwrap();
        fs::remove_dir_all(work).unwrap();
    }

    #[test]
    fn recover_previous_version() {
        let base = temp("projets-recuperer");
        let work = temp("travail-recuperer");
        let mut p = relay();
        recovery::save(&work, &p).unwrap();
        let old = p.clone();
        p["script"]["course"] = "func _ready():\n    pass".into();
        recovery::save(&work, &p).unwrap();
        let dir = recover_in(&base, "copie", &work).unwrap();
        assert_eq!(disk::load(&dir).unwrap(), old);
        assert_eq!(rescue_name(&base), "secours1");
        fs::remove_dir_all(base).unwrap();
        fs::remove_dir_all(work).unwrap();
    }
}
