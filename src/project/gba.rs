//! Génération pour la GBA : code C++ pour Butano, Makefile et ressources.
use super::*;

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
            if std::env::var_os("DEVKITARM").is_some() || std::env::var_os("WONDERFUL_TOOLCHAIN").is_some() {
                concat!(env!("CARGO_MANIFEST_DIR"), "/vendor/butano/butano")
            } else {
                "../vendor/butano/butano"
            },
        )
        .replace("ROM TITLE", "ATELIER GBA")
        .replace(":=  python\n", ":=  python3\n");
    fs::write(format!("{dir}/Makefile"), make)?;
    fs::write(format!("{dir}/src/main.cpp"), cpp)?;
    for k in ["sprite", "musique", "son"] {
        for (n, v) in p[k].as_object().unwrap() {
            if k == "sprite" {
                // Morceaux matériels empilés : Butano les lit comme les
                // images successives d’un même sprite_item.
                let img =
                    crate::sprites::image(v).ok_or_else(|| io::Error::other(format!("Sprite invalide : {n}")))?;
                let (l, pixels) = crate::sprites::strip(&img);
                fs::write(
                    format!("{dir}/graphics/{n}.bmp"),
                    bmp_rect(&pixels, l.pw as u32, (l.ph * l.count()) as u32),
                )?;
                fs::write(
                    format!("{dir}/graphics/{n}.json"),
                    format!(r#"{{"type":"sprite","bpp_mode":"bpp_4","height":{}}}"#, l.ph),
                )?;
                continue;
            }
            if k == "son" && v.is_object() {
                fs::write(format!("{dir}/audio/{n}.wav"), crate::tracker::sample(v))?;
                continue;
            }
            if k == "musique" {
                // Un ancien fichier du même nom sous une autre extension ferait
                // un doublon dans bn::music_items.
                for ext in ["mod", "xm", "s3m", "it"] {
                    let _ = fs::remove_file(format!("{dir}/audio/{n}.{ext}"));
                }
            }
            if let ("musique", Some(score)) = (k, crate::services::score::read(v)) {
                fs::write(format!("{dir}/audio/{n}.xm"), crate::module::xm(&crate::services::score::to_song(&score)))?;
                continue;
            }
            if k == "musique" && crate::module::is_song(v) {
                let song =
                    crate::module::parse(v).ok_or_else(|| io::Error::other(format!("Musique invalide : {n}")))?;
                fs::write(format!("{dir}/audio/{n}.xm"), crate::module::xm(&song))?;
                continue;
            }
            if k == "musique" && v.is_object() {
                fs::write(format!("{dir}/audio/{n}.mod"), crate::tracker::module(v))?;
                continue;
            }
            fs::write(format!("{dir}/audio/{n}.wav"), wav(&bytes(v), false))?;
        }
    }
    Ok(())
}
