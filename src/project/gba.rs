//! Génération pour la GBA : code C++ pour Butano, Makefile et ressources.
use super::*;
use std::collections::BTreeMap;

/// Une chaîne installée sur la machine remplace le conteneur.
pub fn native() -> bool {
    std::env::var_os("DEVKITARM").is_some() || std::env::var_os("WONDERFUL_TOOLCHAIN").is_some()
}

/// Mots du C++, refusés par Butano : le nom d’une image ou d’un son devient un nom C++.
const RESERVED: [&str; 92] = [
    "alignas", "alignof", "and", "and_eq", "asm", "auto", "bitand", "bitor", "bool", "break", "case", "catch",
    "char", "char16_t", "char32_t", "char8_t", "class", "co_await", "co_return", "co_yield", "compl", "concept",
    "const", "const_cast", "consteval", "constexpr", "constinit", "continue", "decltype", "default", "delete",
    "do", "double", "dynamic_cast", "else", "enum", "explicit", "export", "extern", "false", "float", "for",
    "friend", "goto", "if", "inline", "int", "long", "mutable", "namespace", "new", "noexcept", "not", "not_eq",
    "nullptr", "operator", "or", "or_eq", "private", "protected", "public", "register", "reinterpret_cast",
    "requires", "return", "short", "signed", "sizeof", "static", "static_assert", "static_cast", "struct",
    "switch", "template", "this", "thread_local", "throw", "true", "try", "typedef", "typeid", "typename",
    "union", "unsigned", "using", "virtual", "void", "volatile", "wchar_t", "while", "xor", "xor_eq",
];

/// Une ressource `kind` ne peut pas porter ce nom sur GBA.
pub fn reserved(kind: &str, name: &str) -> bool {
    matches!(kind, "sprite" | "musique" | "son") && RESERVED.contains(&name)
}

/// Code C++ de `p`. Le mode diagnostic passe par les scènes isolées.
pub fn code(p: &Value, debug: bool) -> Result<String, String> {
    for (kind, title, _) in GROUPS {
        if let Some((n, _)) = p[kind].as_object().into_iter().flatten().find(|(n, _)| reserved(kind, n)) {
            return Err(format!("{title} · {n} est un mot réservé du C++ · renommer la ressource"));
        }
    }
    if debug {
        validate(p).and_then(|_| crate::scene::generate(p, true))
    } else {
        super::codegen::code(p)
    }
}

/// Fichiers du dossier de compilation : chemin relatif → contenu.
pub(crate) type Files = BTreeMap<String, Vec<u8>>;

/// Ajoute un fichier. Une carte et un sprite peuvent viser le même : `map_village`.
pub(crate) fn add(files: &mut Files, rel: String, data: impl Into<Vec<u8>>) -> io::Result<()> {
    if files.contains_key(&rel) {
        return Err(io::Error::other(format!("{rel} · nom pris par une carte ou la police · renommer la ressource")));
    }
    files.insert(rel, data.into());
    Ok(())
}

/// Écrit le dossier de compilation `dir` : Makefile, code et ressources.
pub fn ecrire(p: &Value, dir: &str, cpp: &str) -> io::Result<()> {
    let make = fs::read_to_string(crate::library::root().join("vendor/butano/template/Makefile"))?
        .replace(
            "../butano",
            if native() {
                concat!(env!("CARGO_MANIFEST_DIR"), "/vendor/butano/butano")
            } else {
                "../vendor/butano/butano"
            },
        )
        .replace("ROM TITLE", "ATELIER GBA")
        .replace(":=  python\n", ":=  python3\n");
    let mut files = Files::from([("Makefile".into(), make.into()), ("src/main.cpp".into(), cpp.into())]);
    crate::layers::export(p, &mut files)?;
    resources(p, &mut files)?;
    sync(dir, &files)
}

/// Met `dir` à jour. Butano compile tout ce qu’il trouve : les images et les sons
/// d’une ressource supprimée ou renommée sont retirés.
fn sync(dir: &str, files: &Files) -> io::Result<()> {
    for d in ["src", "include", "audio", "graphics", "dmg_audio"] {
        fs::create_dir_all(format!("{dir}/{d}"))?
    }
    for (rel, data) in files {
        let path = format!("{dir}/{rel}");
        // Un fichier identique garde sa date : Butano ne le retraite pas.
        if !fs::read(&path).is_ok_and(|old| old == *data) {
            fs::write(path, data)?;
        }
    }
    for d in ["audio", "graphics"] {
        for entry in fs::read_dir(format!("{dir}/{d}"))? {
            let entry = entry?;
            let rel = format!("{d}/{}", entry.file_name().to_string_lossy());
            if entry.file_type()?.is_file() && !files.contains_key(&rel) {
                fs::remove_file(entry.path())?;
            }
        }
    }
    Ok(())
}

fn resources(p: &Value, files: &mut Files) -> io::Result<()> {
    let group = |k: &str| p[k].as_object().into_iter().flatten();
    for (n, v) in group("sprite") {
        // Morceaux matériels empilés : Butano les lit comme les
        // images successives d’un même sprite_item.
        let img = crate::sprites::image(v).ok_or_else(|| io::Error::other(format!("Sprite invalide : {n}")))?;
        let (l, pixels) = crate::sprites::strip(&img);
        let bmp = bmp_rect(&pixels, l.pw as u32, (l.ph * l.count()) as u32);
        add(files, format!("graphics/{n}.bmp"), bmp)?;
        let info = format!(r#"{{"type":"sprite","bpp_mode":"bpp_4","height":{}}}"#, l.ph);
        add(files, format!("graphics/{n}.json"), info)?;
    }
    for (n, v) in group("musique") {
        let (ext, data) = if let Some(score) = crate::services::score::read(v) {
            ("xm", crate::module::xm(&crate::services::score::to_song(&score)))
        } else if crate::module::is_song(v) {
            let song = crate::module::parse(v).ok_or_else(|| io::Error::other(format!("Musique invalide : {n}")))?;
            ("xm", crate::module::xm(&song))
        } else {
            ("mod", crate::tracker::module(v))
        };
        add(files, format!("audio/{n}.{ext}"), data)?;
    }
    for (n, v) in group("son") {
        let data = if v.is_object() {
            crate::tracker::sample(v)
        } else {
            wav(&bytes(v), false)
        };
        add(files, format!("audio/{n}.wav"), data)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retire_les_ressources_perimees_et_garde_les_dates() {
        let dir = std::env::temp_dir().join(format!("atelier-sync-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let d = dir.to_str().unwrap();
        let file = |rel: &str, data: &str| (rel.to_string(), data.as_bytes().to_vec());
        sync(d, &Files::from([file("audio/a.xm", "1"), file("graphics/b.bmp", "1")])).unwrap();
        fs::write(dir.join("jeu.gba"), "rom").unwrap();
        let date = || fs::metadata(dir.join("graphics/b.bmp")).unwrap().modified().unwrap();
        let before = date();
        std::thread::sleep(Duration::from_millis(20));
        sync(d, &Files::from([file("audio/a.wav", "2"), file("graphics/b.bmp", "1")])).unwrap();
        assert!(!dir.join("audio/a.xm").exists() && dir.join("audio/a.wav").is_file());
        assert_eq!(date(), before);
        assert!(dir.join("jeu.gba").is_file(), "le reste du dossier est gardé");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn refuse_les_noms_impossibles_en_cpp() {
        let mut p: Value = serde_json::from_str(include_str!("../../templates/balises.json")).unwrap();
        let bloc = p["sprite"].as_object().unwrap().values().next().unwrap().clone();
        p["sprite"]["switch"] = bloc.clone();
        assert!(code(&p, false).unwrap_err().contains("switch"));
        assert!(code(&p, true).unwrap_err().contains("switch"));
        p["sprite"].as_object_mut().unwrap().shift_remove("switch");
        // Un script n’a pas de nom C++.
        p["script"]["switch"] = "".into();
        code(&p, false).unwrap();
        // Sprite du même nom que la carte exportée d’une scène.
        p["sprite"]["map_village"] = bloc;
        let mut files = Files::new();
        add(&mut files, "graphics/map_village.bmp".into(), "").unwrap();
        assert!(resources(&p, &mut files).unwrap_err().to_string().contains("map_village"));
    }
}
