//! Génération pour la GBA : code C++ pour Butano, Makefile et ressources.
use super::*;

/// Une chaîne installée sur la machine remplace le conteneur.
pub fn native() -> bool {
    std::env::var_os("DEVKITARM").is_some() || std::env::var_os("WONDERFUL_TOOLCHAIN").is_some()
}

/// Code C++ de `p`. Le mode diagnostic passe par les scènes isolées.
pub fn code(p: &Value, debug: bool) -> Result<String, String> {
    if debug {
        validate(p).and_then(|_| crate::scene::generate(p, true))
    } else {
        super::codegen::code(p)
    }
}

/// Écrit le dossier de compilation `dir` : Makefile, code et ressources.
pub fn ecrire(p: &Value, dir: &str, cpp: &str) -> io::Result<()> {
    for d in ["src", "include", "audio", "graphics", "dmg_audio"] {
        fs::create_dir_all(format!("{dir}/{d}"))?
    }
    crate::layers::export(p, dir)?;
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
    fs::write(format!("{dir}/Makefile"), make)?;
    fs::write(format!("{dir}/src/main.cpp"), cpp)?;
    let group = |k: &str| p[k].as_object().into_iter().flatten();
    for (n, v) in group("sprite") {
        // Morceaux matériels empilés : Butano les lit comme les
        // images successives d’un même sprite_item.
        let img = crate::sprites::image(v).ok_or_else(|| io::Error::other(format!("Sprite invalide : {n}")))?;
        let (l, pixels) = crate::sprites::strip(&img);
        fs::write(
            format!("{dir}/graphics/{n}.bmp"),
            bmp_rect(&pixels, l.pw as u32, (l.ph * l.count()) as u32),
        )?;
        fs::write(
            format!("{dir}/graphics/{n}.json"),
            format!(r#"{{"type":"sprite","bpp_mode":"bpp_4","height":{}}}"#, l.ph),
        )?;
    }
    for (n, v) in group("musique") {
        // Un ancien fichier du même nom sous une autre extension ferait
        // un doublon dans bn::music_items.
        for ext in ["mod", "xm", "s3m", "it"] {
            let _ = fs::remove_file(format!("{dir}/audio/{n}.{ext}"));
        }
        let (ext, data) = if let Some(score) = crate::services::score::read(v) {
            ("xm", crate::module::xm(&crate::services::score::to_song(&score)))
        } else if crate::module::is_song(v) {
            let song = crate::module::parse(v).ok_or_else(|| io::Error::other(format!("Musique invalide : {n}")))?;
            ("xm", crate::module::xm(&song))
        } else {
            ("mod", crate::tracker::module(v))
        };
        fs::write(format!("{dir}/audio/{n}.{ext}"), data)?;
    }
    for (n, v) in group("son") {
        let data = if v.is_object() {
            crate::tracker::sample(v)
        } else {
            wav(&bytes(v), false)
        };
        fs::write(format!("{dir}/audio/{n}.wav"), data)?;
    }
    Ok(())
}
