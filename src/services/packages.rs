//! Un manifeste local contient uniquement des données, sans archive à extraire.
use crate::*;
use serde_json::json;
use std::path::Path;
pub(crate) const KINDS: [&str; 3] = ["sprite", "musique", "son"];
pub(crate) const LIMIT: usize = 8 * 1024 * 1024;

pub(crate) fn metadata(v: &Value, key: &str) -> Result<String, String> {
    v[key]
        .as_str()
        .filter(|s| !s.trim().is_empty() && s.len() <= 128 && !s.chars().any(char::is_control))
        .map(str::to_owned)
        .ok_or_else(|| format!("Champ incorrect · {key}"))
}
pub(crate) struct Plan {
    pub(crate) id: String,
    pub(crate) project: Value,
    pub(crate) preview: String,
}
pub(crate) fn prepare(p: &Value, bytes: &[u8]) -> Result<Plan, String> {
    if bytes.len() > LIMIT {
        return Err("Paquet trop volumineux · maximum 8 Mio".into());
    }
    let v: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    if v["format"] != 1
        || v.as_object().is_none_or(|m| {
            m.keys()
                .any(|k| !["format", "nom", "version", "auteur", "licence", "contenu"].contains(&k.as_str()))
        })
    {
        return Err("Manifeste inconnu".into());
    }
    let id = metadata(&v, "nom")?;
    let version = metadata(&v, "version")?;
    let author = metadata(&v, "auteur")?;
    let licence = metadata(&v, "licence")?;
    if !project::valid(&id) || !p["paquets"][&id].is_null() {
        return Err("Nom de paquet invalide ou déjà installé".into());
    }
    let contents = v["contenu"].as_object().ok_or("Contenu manquant")?;
    if contents.keys().any(|k| !KINDS.contains(&k.as_str())) {
        return Err("Seuls les sprites, musiques et sons sont admis".into());
    }
    let mut next = p.clone();
    if next["paquets"].is_null() {
        next["paquets"] = json!({});
    }
    if !next["paquets"].is_object() {
        return Err("Registre des paquets illisible".into());
    }
    let mut names = vec![];
    for (kind, items) in contents {
        for (name, data) in items.as_object().ok_or("Liste de ressources invalide")? {
            if !project::valid(name) {
                return Err(format!("Nom de ressource invalide · {name}"));
            }
            let used = |n: &str| {
                ["script", "scene", "sprite", "son", "musique"]
                    .iter()
                    .any(|k| next[*k].get(n).is_some())
            };
            let mut dest = name.clone();
            if used(name) {
                dest = (1..=999)
                    .map(|i| format!("{}_{i}", &name[..name.len().min(20)]))
                    .find(|n| !used(n))
                    .ok_or("Trop de doublons")?;
            }
            if names.len() >= 256 {
                return Err("Maximum de 256 ressources par paquet".into());
            }
            next[kind][&dest] = data.clone();
            usages::set_folder(&mut next, kind, &dest, &format!("Paquets/{id}"))?;
            names.push(format!("{kind} · {name} → {dest}"));
        }
    }
    if names.is_empty() {
        return Err("Paquet vide".into());
    }
    project::validate(&next)?;
    let hash = glib::compute_checksum_for_data(glib::ChecksumType::Sha256, bytes).ok_or("SHA-256 indisponible")?;
    next["paquets"][&id] = json!({"version":version,"auteur":author,"licence":licence,"sha256":hash.as_str()});
    Ok(Plan {
        id: id.clone(),
        project: next,
        preview: format!(
            "{id} {version} · {author}\nLicence · {licence}\nSHA-256 · {hash}\n\n{}",
            names.join("\n")
        ),
    })
}
pub fn credits(p: &Value) -> String {
    p["paquets"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(id, v)| {
            format!(
                "{id} {} · {} · {}\nSHA-256 {}\n",
                scene::text(v, "version"),
                scene::text(v, "auteur"),
                scene::text(v, "licence"),
                scene::text(v, "sha256")
            )
        })
        .collect()
}
pub(crate) fn read(p: &Value, path: &Path) -> Result<Plan, String> {
    let meta = path.metadata().map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.len() > LIMIT as u64 {
        return Err("Fichier JSON de 8 Mio maximum".into());
    }
    prepare(p, &std::fs::read(path).map_err(|e| e.to_string())?)
}
pub fn export_package(p: &Value, mut args: impl Iterator<Item = String>) -> Result<(), String> {
    let mut v = json!({"format":1,"contenu":{}});
    for key in ["nom", "version", "auteur", "licence"] {
        v[key] = args.next().ok_or(format!("Champ manquant · {key}"))?.into();
    }
    for name in args {
        let k = KINDS
            .into_iter()
            .find(|k| !p[*k][&name].is_null())
            .ok_or(format!("Ressource inconnue · {name}"))?;
        v["contenu"][k][&name] = p[k][&name].clone();
    }
    let bytes = serde_json::to_vec(&v).map_err(|e| e.to_string())?;
    prepare(p, &bytes)?;
    use std::io::Write;
    std::fs::File::create_new("atelier-paquet.json")
        .and_then(|mut f| f.write_all(&bytes))
        .map_err(|e| e.to_string())
}
pub(crate) fn github_url(repo: &str, commit: &str, digest: &str) -> Result<String, String> {
    let part = |s: &str| {
        !s.is_empty()
            && s.len() <= 100
            && !s.starts_with('.')
            && s.bytes().all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
    };
    if !repo
        .split_once('/')
        .is_some_and(|(owner, name)| part(owner) && part(name))
    {
        return Err("Saisir propriétaire/dépôt".into());
    }
    let hex = |s: &str, n| s.len() == n && s.bytes().all(|c| c.is_ascii_hexdigit());
    if !hex(commit, 40) || !hex(digest, 64) {
        return Err("Commit de 40 caractères et SHA-256 du manifeste de 64 caractères requis".into());
    }
    Ok(format!(
        "https://raw.githubusercontent.com/{repo}/{commit}/atelier-paquet.json"
    ))
}
pub(crate) fn fetch(url: &str, digest: &str) -> Result<Vec<u8>, String> {
    let output = std::process::Command::new("curl")
        .args([
            "-q",
            "--proto",
            "=https",
            "--fail",
            "--silent",
            "--show-error",
            "--max-time",
            "25",
            "--max-filesize",
            "8388608",
            url,
        ])
        .output()
        .map_err(|e| format!("curl · {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).to_string());
    }
    verify(&output.stdout, digest)?;
    Ok(output.stdout)
}
pub(crate) fn verify(data: &[u8], digest: &str) -> Result<(), String> {
    let got = glib::compute_checksum_for_data(glib::ChecksumType::Sha256, data).ok_or("SHA-256 indisponible")?;
    if !got.eq_ignore_ascii_case(digest) {
        return Err("Empreinte incorrecte · paquet refusé".into());
    }
    Ok(())
}

