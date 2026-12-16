//! Projet « dossier source », comme un projet Godot : le dossier ne contient
//! que les sources. `projet.atelier` garde les réglages, chaque ressource est un
//! fichier, et les dossiers du panneau Système de fichiers sont de vrais dossiers.
//! Compilations, journaux, disposition et copies de secours vivent dans le cache
//! (voir [`work_dir`]).
use crate::{project, sprites, usages};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
    sync::OnceLock,
};

/// Fichier de réglages d’un dossier source, l’équivalent de `project.godot`.
pub const MANIFEST: &str = "projet.atelier";
/// Genres de ressources et extension de leur fichier source.
pub const KINDS: [(&str, &str); 5] = [
    ("scene", "scene"),
    ("script", "gbs"),
    ("sprite", "bmp"),
    ("musique", "musique"),
    ("son", "son"),
];

static SOURCE: OnceLock<PathBuf> = OnceLock::new();

/// Dossier source du projet ouvert, s’il s’agit d’un dossier source.
pub fn source() -> Option<&'static Path> {
    SOURCE.get().map(PathBuf::as_path)
}
pub fn set_source(dir: &Path) {
    let _ = SOURCE.set(dir.to_owned());
}
pub fn is_source(dir: &Path) -> bool {
    dir.join(MANIFEST).is_file()
}

/// Dossier de travail hors du projet : `~/.cache/atelier-gba/projets/<nom>-<empreinte>`.
pub fn work_dir(dir: &Path) -> PathBuf {
    let cache = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .unwrap_or_else(std::env::temp_dir);
    let path = dir.to_string_lossy();
    // FNV-1a : stable d’une version à l’autre, contrairement au hachage de std.
    let hash = path
        .bytes()
        .fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    cache
        .join("atelier-gba/projets")
        .join(format!("{}-{hash:016x}", slug(dir)))
}
/// Élément d’identifiant d’application propre à ce dossier.
pub fn app_key(dir: &Path) -> String {
    work_dir(dir)
        .file_name()
        .map(|n| n.to_string_lossy().replace('-', "_"))
        .unwrap_or_else(|| slug(dir))
}
/// Nom court du dossier, utilisable dans un identifiant d’application.
pub fn slug(dir: &Path) -> String {
    let s: String = dir
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    if s.starts_with(|c: char| c.is_ascii_alphabetic()) {
        s
    } else {
        format!("p{s}")
    }
}

fn kind_of(ext: &str) -> Option<&'static str> {
    KINDS.iter().find(|(_, e)| *e == ext).map(|(k, _)| *k)
}

/// Fichiers sources trouvés sous `dir` : (chemin relatif du dossier, nom, genre, chemin).
fn scan(dir: &Path) -> io::Result<Vec<(String, String, &'static str, PathBuf)>> {
    let mut found = vec![];
    let mut stack = vec![(dir.to_owned(), String::new())];
    while let Some((here, rel)) = stack.pop() {
        for entry in fs::read_dir(&here)?.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            let path = entry.path();
            if entry.file_type()?.is_dir() {
                let sub = if rel.is_empty() { name } else { format!("{rel}/{name}") };
                stack.push((path, sub));
            } else if let Some((stem, ext)) = name.rsplit_once('.') {
                if let Some(kind) = kind_of(&ext.to_ascii_lowercase()) {
                    found.push((rel.clone(), stem.to_owned(), kind, path));
                }
            }
        }
    }
    found.sort();
    Ok(found)
}

/// Lit un dossier source en projet en mémoire, au même format que `projet.json`.
pub fn load(dir: &Path) -> io::Result<Value> {
    let manifest = fs::read(dir.join(MANIFEST))?;
    let mut p: Value =
        serde_json::from_slice(&manifest).map_err(|e| io::Error::other(format!("{MANIFEST} illisible · {e}")))?;
    if !p.is_object() {
        return Err(io::Error::other(format!("{MANIFEST} doit contenir un objet JSON")));
    }
    let order: Value = p
        .as_object_mut()
        .unwrap()
        .shift_remove("ordre")
        .unwrap_or_else(|| json!({}));
    let mut items: BTreeMap<&str, Vec<(String, Value)>> = BTreeMap::new();
    let mut seen = BTreeSet::new();
    let mut folders = json!({});
    for (rel, name, kind, path) in scan(dir)? {
        let shown = path.strip_prefix(dir).unwrap_or(&path).display().to_string();
        if !project::valid(&name) {
            return Err(io::Error::other(format!(
                "{shown} : nom invalide · lettres minuscules, chiffres et _, 24 caractères au plus"
            )));
        }
        if !seen.insert(name.clone()) {
            return Err(io::Error::other(format!(
                "{shown} : le nom {name} est déjà pris par un autre fichier"
            )));
        }
        let bytes = fs::read(&path)?;
        let value = match kind {
            "script" => Value::String(
                String::from_utf8(bytes)
                    .map_err(|_| io::Error::other(format!("{shown} : texte UTF-8 attendu")))?,
            ),
            "sprite" => sprites::value(&read_bmp(&bytes).map_err(|e| io::Error::other(format!("{shown} : {e}")))?),
            _ => serde_json::from_slice(&bytes).map_err(|e| io::Error::other(format!("{shown} : {e}")))?,
        };
        if !rel.is_empty() {
            let folder = usages::normalize(&rel).map_err(|e| io::Error::other(format!("{shown} : {e}")))?;
            folders[kind][&name] = Value::from(folder);
        }
        items.entry(kind).or_default().push((name, value));
    }
    for (kind, _) in KINDS {
        // L’ordre enregistré compte : la première scène, les indices de nœuds…
        let mut list = items.remove(kind).unwrap_or_default();
        let rank = |n: &str| {
            order[kind]
                .as_array()
                .and_then(|a| a.iter().position(|x| x == n))
                .unwrap_or(usize::MAX)
        };
        list.sort_by(|a, b| rank(&a.0).cmp(&rank(&b.0)).then(a.0.cmp(&b.0)));
        p[kind] = Value::Object(list.into_iter().collect());
    }
    if folders.as_object().is_some_and(|m| !m.is_empty()) {
        p[usages::KEY] = folders;
    }
    crate::project::validate(&p).map_err(io::Error::other)?;
    Ok(p)
}

/// Fichiers voulus pour `p` : chemin relatif → contenu.
fn files(p: &Value) -> io::Result<BTreeMap<PathBuf, Vec<u8>>> {
    let mut out = BTreeMap::new();
    let mut manifest = p.clone();
    let obj = manifest
        .as_object_mut()
        .ok_or_else(|| io::Error::other("Projet invalide"))?;
    let mut order = json!({});
    for (kind, _) in KINDS {
        obj.shift_remove(kind);
        order[kind] = Value::from(
            p[kind]
                .as_object()
                .map(|m| m.keys().cloned().collect::<Vec<_>>())
                .unwrap_or_default(),
        );
    }
    obj.shift_remove(usages::KEY);
    obj.insert("ordre".into(), order);
    out.insert(PathBuf::from(MANIFEST), serde_json::to_vec_pretty(&manifest)?);
    for (kind, ext) in KINDS {
        for (name, v) in p[kind].as_object().into_iter().flatten() {
            let folder = usages::folder(p, kind, name);
            let rel = Path::new(folder).join(format!("{name}.{ext}"));
            let bytes = match kind {
                "script" => v.as_str().unwrap_or_default().as_bytes().to_vec(),
                "sprite" => {
                    let img =
                        sprites::image(v).ok_or_else(|| io::Error::other(format!("Sprite invalide : {name}")))?;
                    project::bmp_rect(&img.px, img.w as u32, img.h as u32)
                }
                _ => {
                    let mut b = serde_json::to_vec_pretty(v)?;
                    b.push(b'\n');
                    b
                }
            };
            out.insert(rel, bytes);
        }
    }
    Ok(out)
}

/// Écrit `p` dans le dossier source : seuls les fichiers modifiés sont réécrits, et
/// les sources d’une ressource supprimée, renommée ou déplacée sont retirées.
pub fn save(dir: &Path, p: &Value) -> io::Result<()> {
    let wanted = files(p)?;
    let mut emptied = BTreeSet::new();
    for (_, _, _, path) in scan(dir)? {
        let rel = path.strip_prefix(dir).unwrap_or(&path).to_owned();
        if !wanted.contains_key(&rel) {
            fs::remove_file(&path)?;
            if let Some(parent) = path.parent() {
                emptied.insert(parent.to_owned());
            }
        }
    }
    for (rel, bytes) in &wanted {
        let path = dir.join(rel);
        if fs::read(&path).is_ok_and(|old| old == *bytes) {
            continue;
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let temp = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&temp, bytes)?;
        fs::rename(&temp, &path)?;
    }
    // Un dossier vidé par un déplacement disparaît, sauf la racine.
    for d in emptied.into_iter().rev() {
        let mut d = d.as_path();
        while d != dir && d.starts_with(dir) && fs::remove_dir(d).is_ok() {
            match d.parent() {
                Some(up) => d = up,
                None => break,
            }
        }
    }
    Ok(())
}

/// Crée un dossier source neuf à partir d’un projet en mémoire. Le dossier doit
/// être absent ou vide.
pub fn create(dir: &Path, p: &Value) -> io::Result<()> {
    if dir.exists() && fs::read_dir(dir)?.next().is_some() {
        return Err(io::Error::other(format!("{} n’est pas vide", dir.display())));
    }
    fs::create_dir_all(dir)?;
    save(dir, p)
}

#[cfg(test)]
mod tests;

mod assets;
pub(crate) use self::assets::read_bmp;
