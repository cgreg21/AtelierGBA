use super::*;
pub fn export_mode(p: &Value, target: Target, scene: Option<&str>) -> io::Result<()> {
    let mut snapshot = p.clone();
    if let Some(obj) = snapshot.as_object_mut() {
        obj.remove("_isolated_scene");
    }
    if target == Target::Scene {
        let name = scene
            .filter(|n| !p["scene"][*n].is_null())
            .ok_or_else(|| io::Error::other("Scène de test introuvable"))?;
        snapshot["start"] = Value::from(name);
        snapshot["_isolated_scene"] = Value::Bool(true);
    }
    let p = &snapshot;
    let debug = target == Target::Debug;
    let dir = &target.work();
    let cpp = if debug {
        validate(p).and_then(|_| crate::scene::generate(p, true))
    } else {
        code(p)
    }
    .map_err(io::Error::other)?;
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
pub fn build() -> io::Result<bool> {
    build_mode(Target::Game)
}
pub fn build_mode(target: Target) -> io::Result<bool> {
    let work = target.work();
    let dir = target.dir();
    let native = std::env::var_os("DEVKITARM").is_some() || std::env::var_os("WONDERFUL_TOOLCHAIN").is_some();
    let name = container(target);
    let mut cmd = if native {
        Command::new("make")
    } else {
        let root = std::env::current_dir()?.display().to_string();
        let mut c = Command::new("podman");
        c.args([
            "run",
            "--rm",
            "--network=none",
            "--userns=keep-id",
            "--name",
            &name,
            "-v",
            &format!(
                "{}/vendor/butano:/atelier/vendor/butano:ro,z",
                crate::library::root().display()
            ),
            "-v",
            &format!("{root}/{work}:/atelier/{dir}:Z"),
            "-w",
            &format!("/atelier/{dir}"),
            include_str!("../../devkitarm.lock").trim(),
            "make",
        ]);
        c
    };
    let log = fs::File::create("compilation.log")?;
    // Un groupe de processus à part : Annuler arrête aussi les compilateurs.
    let mut child = cmd
        .current_dir(&work)
        .arg("-j6")
        .stdout(log.try_clone()?)
        .stderr(log)
        .process_group(0)
        .spawn()?;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if CANCEL.load(Ordering::SeqCst) {
            if !native {
                let _ = Command::new("podman")
                    .args(["kill", &name])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
            let _ = Command::new("kill")
                .args(["-TERM", &format!("-{}", child.id())])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            std::thread::sleep(Duration::from_millis(300));
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::Error::new(io::ErrorKind::Interrupted, "Compilation annulée"));
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let success = status.success();
    if success && target == Target::Release {
        fs::create_dir_all(dir)?;
        let src = format!("{work}/{dir}.gba");
        let size = fs::metadata(&src)?.len();
        if !(192..=32 * 1024 * 1024).contains(&size) {
            return Err(io::Error::other("Taille de ROM GBA invalide"));
        }
        fs::rename(src, target.rom())?;
    }
    Ok(success)
}
