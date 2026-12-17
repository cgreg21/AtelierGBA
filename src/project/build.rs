use super::*;
pub fn export_mode(p: &Value, target: Target, scene: Option<&str>) -> io::Result<()> {
    let moteur = Moteur::lire(p).map_err(io::Error::other)?;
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
    if moteur == Moteur::Gb && matches!(target, Target::Debug | Target::Release) {
        return Err(io::Error::other(
            "Diagnostic et distribution ne sont pas encore pris en charge par la Game Boy",
        ));
    }
    let cpp = moteur
        .code(p, target == Target::Debug)
        .map_err(io::Error::other)?;
    moteur.ecrire(p, &target.work(), &cpp)
}
pub fn build(moteur: Moteur) -> io::Result<bool> {
    build_mode(Target::Game, moteur)
}
pub fn build_mode(target: Target, moteur: Moteur) -> io::Result<bool> {
    let work = target.work();
    let dir = target.dir();
    // La chaîne native n’existe que pour la GBA ; la Game Boy passe par son conteneur.
    let native = moteur == Moteur::Gba
        && (std::env::var_os("DEVKITARM").is_some() || std::env::var_os("WONDERFUL_TOOLCHAIN").is_some());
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
            moteur.image(),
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
        let src = format!("{work}/{dir}.{}", moteur.extension());
        let size = fs::metadata(&src)?.len();
        if !(192..=32 * 1024 * 1024).contains(&size) {
            return Err(io::Error::other("Taille de ROM GBA invalide"));
        }
        fs::rename(src, target.rom(moteur))?;
    }
    Ok(success)
}
