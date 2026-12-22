pub mod library;
pub mod environment;
pub mod recovery;
pub mod moteur;

use serde_json::Value;
use std::{
    collections::HashSet,
    fs, io,
    os::unix::process::CommandExt,
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

/// Demande d’arrêt de la compilation en cours, lue par `build_mode`.
static CANCEL: AtomicBool = AtomicBool::new(false);

/// À appeler avant de lancer une compilation.
pub fn reset_cancel() {
    CANCEL.store(false, Ordering::SeqCst);
}

/// Arrête la compilation en cours : `make` et ses compilateurs, ou le conteneur.
pub fn cancel_build() {
    CANCEL.store(true, Ordering::SeqCst);
}

/// Nom du conteneur Podman d’une compilation, pour pouvoir l’arrêter.
fn container(target: Target) -> String {
    format!("atelier-{}-{}", std::process::id(), target.dir())
}

pub const COLORS: [u32; 16] = [
    0x242538, 0xfff0c8, 0xff6976, 0xad384b, 0x562750, 0x61e6c6, 0x2c9dba, 0x653fd3, 0xffa845, 0xffffff, 0x101329,
    0xbdaaef, 0x80b448, 0xff99cd, 0x5572ff, 0xa5eeff,
];
pub const GROUPS: [(&str, &str, &str); 4] = [
    ("script", "Scripts", "gbs"),
    ("sprite", "Sprites", "bmp"),
    ("musique", "Musiques", "xm"),
    ("son", "Effets sonores", "wav"),
];
pub fn valid(n: &str) -> bool {
    n.len() <= 24
        && n.starts_with(|c: char| c.is_ascii_lowercase())
        && n.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
}
pub(crate) use crate::services::schema::validate;
pub fn save(p: &Value) -> io::Result<()> {
    // Dossier source : les fichiers du projet, puis une copie interne dans le
    // dossier de travail du cache, qui garde aussi la version précédente.
    if let Some(dir) = crate::disk::source() {
        crate::disk::save(dir, p)?;
    }
    crate::recovery::save(std::path::Path::new("."), p)
}
/// Touches GBA dans l’ordre de l’éditeur d’actions.
pub const KEYS: [&str; 10] = ["a", "b", "l", "r", "haut", "bas", "gauche", "droite", "start", "select"];
pub fn key(k: &str) -> Option<&str> {
    Some(match k {
        "gauche" => "left",
        "droite" => "right",
        "haut" => "up",
        "bas" => "down",
        "a" | "b" | "l" | "r" | "start" | "select" => k,
        _ => return None,
    })
}
/// Touches Butano testées par `Input.is_action_*("nom")` : une touche, ou une
/// action de jeu du projet et ses touches.
pub fn action_keys(p: &Value, name: &str) -> Option<Vec<&'static str>> {
    // Actions standard de Godot.
    let name = match name {
        "ui_left" => "gauche",
        "ui_right" => "droite",
        "ui_up" => "haut",
        "ui_down" => "bas",
        "ui_accept" => "a",
        "ui_cancel" => "b",
        n => n,
    };
    let names: Vec<&str> = if KEYS.contains(&name) {
        vec![name]
    } else {
        p["actions"][name]
            .as_array()?
            .iter()
            .map(|k| k.as_str())
            .collect::<Option<_>>()?
    };
    names
        .into_iter()
        .map(|n| KEYS.iter().find(|k| **k == n).and_then(|k| key(k)))
        .collect()
}
/// Actions de jeu : `{"sauter": ["a", "haut"]}`. Noms en minuscules distincts
/// des touches, une à quatre touches différentes par action.
pub fn actions(p: &Value) -> Result<(), String> {
    let Some(map) = p.get("actions").filter(|a| !a.is_null()) else {
        return Ok(());
    };
    let map = map.as_object().ok_or("Actions de jeu invalides")?;
    for (name, keys) in map {
        if name.is_empty() {
            return Err("Action de jeu · nom manquant".into());
        }
        if !valid(name) || key(name).is_some() {
            return Err(format!("Action de jeu · nom invalide ou réservé à une touche : {name}"));
        }
        let keys = keys
            .as_array()
            .filter(|k| (1..=4).contains(&k.len()))
            .ok_or(format!("Action de jeu {name} · une à quatre touches"))?;
        let mut seen = vec![];
        for k in keys {
            match k.as_str().filter(|k| KEYS.contains(k)) {
                Some(k) if !seen.contains(&k) => seen.push(k),
                _ => return Err(format!("Action de jeu {name} · touche inconnue ou répétée : {k}")),
            }
        }
    }
    Ok(())
}
pub const PERIOD: [u16; 9] = [1, 428, 381, 339, 320, 285, 254, 226, 214];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Game,
    Scene,
    Debug,
    Release,
}
#[cfg(test)]
mod tests;

// Only remove the private build tree after creating it ourselves.

mod build;
#[cfg(test)]
mod build_tests;
mod codegen;
mod gba;
pub(crate) use self::gba::{add, reserved, Files};
pub(crate) use self::moteur::Moteur;
pub(crate) use self::build::{build, build_mode, export_mode};
pub(crate) use self::codegen::{bmp_rect, bytes, export, wav};
mod gb;

/// Code principal du projet, selon son moteur.
pub fn code(p: &Value) -> Result<String, String> {
    Moteur::lire(p)?.code(p, false)
}
mod distribution;
pub(crate) use distribution::{profile, release};
