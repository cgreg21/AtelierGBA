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
    0x242538, 0xfff0c8, 0xff6976, 0xad384b, 0x562750, 0x61e6c6, 0x2c9dba, 0x653fd3, 0xffa845,
    0xffffff, 0x101329, 0xbdaaef, 0x80b448, 0xff99cd, 0x5572ff, 0xa5eeff,
];
pub const GROUPS: [(&str, &str, &str); 4] = [
    ("script", "Scripts", "gbs"),
    ("sprite", "Sprites", "bmp"),
    ("musique", "Musiques", "mod"),
    ("son", "Effets sonores", "wav"),
];
pub fn valid(n: &str) -> bool {
    n.len() <= 24
        && n.starts_with(|c: char| c.is_ascii_lowercase())
        && n.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
}
pub fn validate(p: &Value) -> Result<(), String> {
    let mut names = HashSet::new();
    for (k, _, _) in GROUPS {
        for (n, v) in p[k].as_object().ok_or(format!("Groupe absent : {k}"))? {
            if !valid(n) || !names.insert(n) {
                return Err(format!("Nom incorrect ou doublon : {n}"));
            }
            let ok = if k == "script" {
                v.is_string()
            } else if k == "son" && v.is_object() {
                crate::tracker::sample_valid(v)
            } else if k == "musique" && v.is_object() {
                crate::tracker::valid(v)
            } else if k == "sprite" {
                crate::sprites::valid(v)
            } else {
                v.as_array().is_some_and(|a| {
                    let len = match k {
                        "son" => matches!(a.len(), 8 | 16),
                        _ => (16..=256).contains(&a.len()) && a.len() % 16 == 0,
                    };
                    len && a.iter().all(|b| b.as_u64().is_some_and(|x| x <= 8))
                })
            };
            if !ok {
                return Err(format!("Données invalides : {n}"));
            }
        }
    }
    Ok(())
}
pub fn save(p: &Value) -> io::Result<()> {
    crate::recovery::save(std::path::Path::new("."), p)
}
pub fn key(k: &str) -> Option<&str> {
    Some(match k {
        "gauche" => "left",
        "droite" => "right",
        "haut" => "up",
        "bas" => "down",
        "a" | "b" | "start" | "select" => k,
        _ => return None,
    })
}
pub fn code(p: &Value) -> Result<String, String> {
    validate(p)?;
    if !p["scene"].is_null() {
        return crate::scene::code(p);
    }
    let mut init = String::new();
    let mut tick = String::new();
    let mut objects = HashSet::new();
    for (name, s) in p["script"].as_object().unwrap() {
        for (i, line) in s.as_str().unwrap().lines().enumerate() {
            let t: Vec<_> = line.split('#').next().unwrap().split_whitespace().collect();
            let err = || {
                format!(
                    "{name}.gbs · ligne {} · commande, touche ou ressource incorrecte\n{line}",
                    i + 1
                )
            };
            let number = |x: &str, b: i32| {
                x.parse::<i32>()
                    .ok()
                    .filter(|v| (-b..=b).contains(v))
                    .ok_or_else(err)
            };
            match t.as_slice() {
                [] => (),
                ["placer", n, x, y] if !p["sprite"][*n].is_null() && objects.insert(*n) => {
                    let (x, y) = (number(x, 112)?, number(y, 72)?);
                    init +=
                        &format!("auto obj_{n}=bn::sprite_items::{n}.create_sprite({x},{y});\n");
                }
                ["musique", n] if !p["musique"][*n].is_null() => {
                    init += &format!("bn::music_items::{n}.play();\n")
                }
                ["appuyer", k, n] if !p["son"][*n].is_null() => {
                    tick += &format!(
                        "if(bn::keypad::{}_pressed()) bn::sound_items::{n}.play();\n",
                        key(k).ok_or_else(err)?
                    )
                }
                ["tenir", k, n, x, y] if objects.contains(n) => {
                    tick += &format!("if(bn::keypad::{}_held()) {{\n", key(k).ok_or_else(err)?);
                    for (axis, d, b) in [("x", x, 112), ("y", y, 72)] {
                        let v = number(d, 16)?;
                        tick+=&format!("obj_{n}.set_{axis}(limite(obj_{n}.{axis}()+({v}),bn::fixed(-{b}),bn::fixed({b})));\n");
                    }
                    tick += "}\n";
                }
                _ => return Err(err()),
            }
        }
    }
    let mut headers = String::new();
    for h in [
        "core",
        "keypad",
        "sprite_ptr",
        "algorithm",
        "music_items",
        "sound_items",
    ] {
        headers += &format!("#include \"bn_{h}.h\"\n");
    }
    for n in p["sprite"].as_object().unwrap().keys() {
        headers += &format!("#include \"bn_sprite_items_{n}.h\"\n");
    }
    Ok(format!(
        "{headers}bn::fixed limite(bn::fixed x,bn::fixed a,bn::fixed b){{return x<a?a:x>b?b:x;}}
int main(){{
bn::core::init();
{init}while(true){{
{tick}bn::core::update();
}}}}"
    ))
}
pub fn bytes(v: &Value) -> Vec<u8> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_u64().unwrap() as u8)
        .collect()
}
/// BMP 8 bits de `width × height`, largeur multiple de 4.
pub fn bmp_rect(v: &[u8], width: u32, height: u32) -> Vec<u8> {
    let mut b = vec![0; 1078];
    b[..2].copy_from_slice(b"BM");
    for (offset, val) in [
        (2, 1078 + width * height),
        (10, 1078),
        (14, 40),
        (18, width),
        (22, height),
        (26, 0x80001),
        (34, width * height),
        (46, 256),
    ] {
        b[offset..offset + 4].copy_from_slice(&val.to_le_bytes());
    }
    for (i, c) in COLORS.iter().enumerate() {
        b[54 + i * 4..58 + i * 4].copy_from_slice(&c.to_le_bytes());
    }
    for row in v.chunks(width as usize).rev() {
        b.extend(row)
    }
    b
}
pub const PERIOD: [u16; 9] = [1, 428, 381, 339, 320, 285, 254, 226, 214];
pub fn module(v: &[u8]) -> Vec<u8> {
    let count = v.len() / 16;
    let mut b = vec![0; 1084 + 1024 * count];
    b[43] = 16;
    b[45] = 40;
    b[49] = 16;
    b[950] = count as u8;
    for i in 0..count {
        b[952 + i] = i as u8;
    }
    b[951] = 127;
    b[1080..1084].copy_from_slice(b"M.K.");
    for pattern in 0..count {
        for i in 0..if count == 1 { 64 } else { 16 } {
            let pos = 1084 + pattern * 1024 + i * 16;
            let n = v[pattern * 16 + i % 16] as usize;
            let note = if n == 0 {
                0xc00
            } else {
                (PERIOD[n] as u32) << 16 | 0x1000
            };
            b[pos..pos + 4].copy_from_slice(&note.to_be_bytes());
        }
        if count > 1 {
            b[1084 + pattern * 1024 + 15 * 16 + 6] = 0x0d;
        }
    }
    b.extend([60; 16]);
    b.extend([196; 16]);
    b
}
pub fn wav(v: &[u8], music: bool) -> Vec<u8> {
    let (v, volume) = if !music && v.len() == 16 {
        v.split_at(8)
    } else {
        (v, &[][..])
    };
    let len = if music { 1920 } else { 640 };
    let size = (v.len() * len) as u32;
    let mut b = b"RIFF".to_vec();
    b.extend((size + 36).to_le_bytes());
    b.extend(b"WAVEfmt ");
    for x in [16u32, 65537, 16000, 16000, 0x80001] {
        b.extend(x.to_le_bytes())
    }
    b.extend(b"data");
    b.extend(size.to_le_bytes());
    for (step, &n) in v.iter().enumerate() {
        let f = 3546895.0 / PERIOD[n as usize] as f64 / 32.0 * if music { 1.0 } else { 3.0 };
        for i in 0..len {
            let amplitude = if volume.is_empty() {
                44
            } else {
                let a = volume[step] as usize;
                let b = volume.get(step + 1).copied().unwrap_or(0) as usize;
                (44 * (a * (len - i) + b * i) / (8 * len)) as u8
            };
            b.push(if n == 0 {
                128
            } else if (i as f64 * f / 16000.0).fract() < 0.5 {
                128 + amplitude
            } else {
                128 - amplitude
            })
        }
    }
    b
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Game,
    Scene,
    Debug,
    Release,
}
impl Target {
    pub fn dir(self) -> &'static str {
        match self {
            Self::Game => "jeu",
            Self::Scene => "essai",
            Self::Debug => "diagnostic",
            Self::Release => "distribution",
        }
    }
    pub fn rom(self) -> String {
        let d = self.dir();
        format!("{d}/{d}.gba")
    }
    fn work(self) -> String {
        if self == Self::Release {
            format!(".atelier-{}/distribution", std::process::id())
        } else {
            self.dir().into()
        }
    }
    pub fn report(self) -> io::Result<String> {
        let path = self.rom();
        let size = fs::metadata(&path)?.len();
        Ok(format!(
            "{path}  ·  {size} octets  ·  {:.2} Mio sur 32 Mio",
            size as f64 / 1048576.
        ))
    }
}
pub fn export(p: &Value) -> io::Result<()> {
    export_mode(p, Target::Game, None)
}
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
            if std::env::var_os("DEVKITARM").is_some()
                || std::env::var_os("WONDERFUL_TOOLCHAIN").is_some()
            {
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
                let img = crate::sprites::image(v)
                    .ok_or_else(|| io::Error::other(format!("Sprite invalide : {n}")))?;
                let (l, pixels) = crate::sprites::strip(&img);
                fs::write(
                    format!("{dir}/graphics/{n}.bmp"),
                    bmp_rect(&pixels, l.pw as u32, (l.ph * l.count()) as u32),
                )?;
                fs::write(
                    format!("{dir}/graphics/{n}.json"),
                    format!(
                        r#"{{"type":"sprite","bpp_mode":"bpp_4","height":{}}}"#,
                        l.ph
                    ),
                )?;
                continue;
            }
            if k == "son" && v.is_object() {
                fs::write(format!("{dir}/audio/{n}.wav"), crate::tracker::sample(v))?;
                continue;
            }
            if k == "musique" && v.is_object() {
                fs::write(format!("{dir}/audio/{n}.mod"), crate::tracker::module(v))?;
                continue;
            }
            let a = bytes(v);
            match k {
                "musique" => fs::write(format!("{dir}/audio/{n}.mod"), module(&a))?,
                _ => fs::write(format!("{dir}/audio/{n}.wav"), wav(&a, false))?,
            }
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
    let native = std::env::var_os("DEVKITARM").is_some()
        || std::env::var_os("WONDERFUL_TOOLCHAIN").is_some();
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
            include_str!("../devkitarm.lock").trim(),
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
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "Compilation annulée",
            ));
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
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn demo() {
        let mut p: Value = serde_json::from_str(include_str!("../tests/orbite.json")).unwrap();
        assert!(code(&p).unwrap().contains("right_held"));
        assert_eq!(module(&bytes(&p["musique"]["orbite"])).len(), 2140);
        assert_eq!(wav(&bytes(&p["son"]["laser"]), false).len(), 5164);
        p["script"]["depart"] = Value::from("# test\ntenir haut vide 0 1");
        assert!(code(&p).unwrap_err().contains("ligne 2"));
        assert!(!valid("../bad"));
    }
}

#[test]
fn adventure_audio() {
    let mut p: Value = serde_json::from_str(include_str!("../templates/aventure.json")).unwrap();
    let cpp = code(&p).unwrap();
    assert!(cpp.contains("int current=resume_game("));
    p["_isolated_scene"] = Value::Bool(true);
    assert!(!code(&p).unwrap().contains("int current=resume_game("));
    let song = bytes(&p["musique"]["orbite"]);
    let m = module(&song);
    assert_eq!(&m[950..954], &[2, 127, 0, 1]);
    assert_eq!(m[1084 + 15 * 16 + 6], 13);
    assert_eq!(m.len(), 1084 + 2 * 1024 + 32);
    let sound = bytes(&p["son"]["laser"]);
    let wave = wav(&sound, false);
    assert_eq!(wave.len(), 5164);
    assert_eq!(wave[44], 172);
    assert_eq!(*wave.last().unwrap(), 128);
    p["musique"]["orbite"] = Value::from(vec![0; 17]);
    assert!(validate(&p).is_err());
    p["musique"]["orbite"] = Value::from(song);
    p["son"]["laser"][8] = Value::from(9);
    assert!(validate(&p).is_err());
}

// Only remove the private build tree after creating it ourselves.
pub fn release(p: &Value) -> io::Result<bool> {
    let (name, version) = profile(p)?;
    let base = format!(".atelier-{}", std::process::id());
    fs::create_dir(&base)?;
    let result = export_mode(p, Target::Release, None).and_then(|_| build_mode(Target::Release));
    let result=result.and_then(|ok|{
        if ok{
            let rom=fs::read(Target::Release.rom())?;
            let digest=gtk::glib::compute_checksum_for_data(gtk::glib::ChecksumType::Sha256,&rom).ok_or_else(||io::Error::other("SHA-256 indisponible"))?;
            let mut scenes=serde_json::Map::new();
            for scene in p["scene"].as_object().into_iter().flat_map(|s|s.keys()){
                let flat=crate::instances::expand(p,scene,true).map_err(io::Error::other)?;
                let budget=crate::sprites::budget(p,&flat.nodes);
                scenes.insert(scene.clone(),serde_json::json!({"sprites_estimes":budget.hardware,"vram_sprites_estimee":budget.vram}));
            }
            let report=serde_json::json!({"edi":env!("CARGO_PKG_VERSION"),"fichier":format!("{name}.gba"),"version":version,"octets":rom.len(),"sha256":digest.as_str(),"scenes":scenes});
            if name!="distribution"{
                fs::write(format!("{base}/copie.gba"),&rom)?;
                fs::rename(format!("{base}/copie.gba"),format!("distribution/{name}.gba"))?;
            }
            fs::write(format!("{base}/credits.txt"),crate::packages::credits(p))?;
            fs::rename(format!("{base}/credits.txt"),"distribution/credits.txt")?;
            fs::write(format!("{base}/rapport.json"),serde_json::to_vec_pretty(&report)?)?;
            fs::rename(format!("{base}/rapport.json"),"distribution/rapport.json")?;
        }
        Ok(ok)
    });
    let _ = fs::remove_dir_all(base);
    result
}

pub fn profile(p: &Value) -> io::Result<(&str, &str)> {
    let name = p["distribution"]["name"].as_str().unwrap_or("distribution");
    let version = p["distribution"]["version"].as_str().unwrap_or("1.0.0");
    if !valid(name)
        || version.is_empty()
        || version.len() > 32
        || !version
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b".-_".contains(&c))
    {
        return Err(io::Error::other(
            "Profil invalide · nom en minuscules sans extension, version de 1 à 32 caractères",
        ));
    }
    Ok((name, version))
}

#[test]
fn balises_export() {
    let p: Value = serde_json::from_str(include_str!("../templates/balises.json")).unwrap();
    assert_eq!(profile(&p).unwrap(), ("balises", "1.0.0"));
    assert!(profile(&serde_json::json!({"distribution":{"name":"../foo"}})).is_err());
    let cpp = code(&p).unwrap();
    for token in [
        "front_village",
        "back_village",
        "map_village",
        "path_Vol",
        "atelier_mixer.fade(70,60)",
        "inventory.set(",
    ] {
        assert!(cpp.contains(token), "{token}");
    }
    let mut q = p.clone();
    q["scene"]["village"]["Herbe"]["layer"] = "terrain".into();
    assert!(code(&q).is_err());
    let mut q = p.clone();
    q["scene"]["village"]["Vol"]["path"] = "0,0".into();
    assert!(code(&q).is_err());
    let layout = |cpp: String| {
        cpp.split("resume_game(")
            .last()
            .unwrap()
            .split(',')
            .next()
            .unwrap()
            .to_owned()
    };
    let mut q = crate::usages::rename(&p, "scene", "village", "bourg")
        .unwrap()
        .project;
    q["scene"]["bourg"] = crate::refs::rename(&q["scene"]["bourg"], "Vol", "Trajet").unwrap();
    assert_eq!(layout(cpp), layout(code(&q).unwrap()));
}
