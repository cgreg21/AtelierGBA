//! Essais mGBA : chaque test décrit son projet, ce module le compile avec le code
//! courant puis le joue. Tout vit dans `target/mgba`, hors des projets de l’utilisateur.
use super::*;
use crate::project::{Moteur, Target};
use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, OnceLock},
};

pub const B: u32 = 0;
pub const START: u32 = 3;
pub const DOWN: u32 = 5;
pub const LEFT: u32 = 6;
pub const RIGHT: u32 = 7;
pub const A: u32 = 8;
pub const L: u32 = 10;
pub const R: u32 = 11;

/// Le cœur mGBA n’accepte qu’une partie à la fois.
static CORE: Mutex<()> = Mutex::new(());

pub fn template(json: &str) -> Value {
    serde_json::from_str(json).unwrap()
}
/// Le modèle Patrouille, dont la scène de départ suit le script `partie` donné.
pub fn partie(src: &str) -> Value {
    let mut p = template(include_str!("../../templates/patrouille.json"));
    p["script"]["partie"] = src.into();
    p
}

/// `target/`, et l’application compilée depuis les mêmes sources que les tests.
fn app() -> &'static (PathBuf, PathBuf) {
    static APP: OnceLock<(PathBuf, PathBuf)> = OnceLock::new();
    APP.get_or_init(|| {
        let target = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
        let ok = Command::new(env!("CARGO"))
            .args(["build", "--locked", "--quiet", "--target-dir"])
            .arg(&target)
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .status()
            .unwrap();
        assert!(ok.success(), "cargo build");
        (target.join("mgba"), target.join("debug/atelier-gba"))
    })
}

/// Compile `p` avec une commande de l’application (`--build`, `--diagnostic`,
/// `--release` ou `--scene nom`) et renvoie la ROM. Chaque sorte de ROM a son dossier,
/// gardé d’un essai à l’autre : Butano n’y est compilé qu’une fois.
pub fn compile(p: &Value, command: &str) -> Vec<u8> {
    static BUSY: [Mutex<()>; 4] = [const { Mutex::new(()) }; 4];
    let (kind, _) = command.split_once(' ').unwrap_or((command, ""));
    let target = match kind {
        "--diagnostic" => Target::Debug,
        "--release" => Target::Release,
        "--scene" => Target::Scene,
        _ => Target::Game,
    };
    let (root, app) = app();
    let _busy = BUSY[target as usize].lock().unwrap_or_else(|e| e.into_inner());
    let dir = root.join(target.dir());
    let _ = std::fs::remove_dir_all(&dir);
    crate::disk::save(&dir, p).unwrap();
    let out = Command::new(app)
        .args(["--sans-plugins", "--project"])
        .arg(&dir)
        .args(command.split(' '))
        .envs(["XDG_CACHE_HOME", "XDG_CONFIG_HOME"].map(|k| (k, root)))
        .output()
        .unwrap();
    let work = crate::disk::work_dir(&dir);
    let work = root.join("atelier-gba/projets").join(work.file_name().unwrap());
    assert!(
        out.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&out.stderr),
        std::fs::read_to_string(work.join("compilation.log")).unwrap_or_default()
    );
    std::fs::read(work.join(target.rom(Moteur::Gba))).unwrap()
}

/// Une ROM insérée dans la console.
pub struct Essai {
    pub m: Console,
    rom: PathBuf,
    _core: MutexGuard<'static, ()>,
}
impl Essai {
    /// Insère la ROM, sans sauvegarde. [`Self::start`] l’allume.
    pub fn new(rom: &[u8]) -> Self {
        let core = CORE.lock().unwrap_or_else(|e| e.into_inner());
        let path = app().0.join("partie.gba");
        std::fs::write(&path, rom).unwrap();
        let _ = std::fs::remove_file(path.with_extension("sav"));
        Self {
            m: Console::new().unwrap(),
            rom: path,
            _core: core,
        }
    }
    /// Compile `p` comme F5 et allume la console.
    pub fn launch(p: &Value) -> Self {
        let mut e = Self::new(&compile(p, "--build"));
        e.start();
        e
    }
    /// Allume ou rallume la console, avec la sauvegarde de la partie précédente.
    pub fn start(&mut self) {
        self.m.open_file(self.rom.to_str().unwrap(), false).unwrap();
    }
    pub fn run(&self, frames: usize) {
        for _ in 0..frames {
            self.m.step();
        }
    }
    pub fn hold(&self, id: u32, frames: usize) {
        key(id, true);
        self.run(frames);
        key(id, false);
    }
    pub fn sav(&self) -> PathBuf {
        self.rom.with_extension("sav")
    }
    pub fn saved(&self) -> Vec<u8> {
        let data = std::fs::read(self.sav()).expect("aucune sauvegarde");
        assert!(recognized(&data), "sauvegarde refusée par l’EDI");
        data
    }
    /// Mot de 32 bits numéro `i` de la sauvegarde.
    pub fn word(&self, i: usize) -> i32 {
        i32::from_le_bytes(self.saved()[i * 4..i * 4 + 4].try_into().unwrap())
    }
    /// Case `i` de `Save.set`.
    pub fn slot(&self, i: usize) -> i32 {
        self.word(104 + i)
    }
    /// L’écran, 240 × 160 pixels.
    pub fn pixels(&self) -> Vec<[u8; 3]> {
        let mut shot = ImageSurface::create(Format::Rgb24, 240, 160).unwrap();
        let c = gtk::cairo::Context::new(&shot).unwrap();
        c.set_source_surface(frame().unwrap(), 0., 0.).unwrap();
        c.paint().unwrap();
        drop(c);
        let data = shot.data().unwrap();
        data.chunks_exact(4).map(|p| [p[2], p[1], p[0]]).collect()
    }
}

/// Joue `p` une seconde, touches `held` tenues : la ROM F5 range `slots` dans la
/// sauvegarde, la ROM F7 écrit chaque trace dans son journal.
pub fn check(p: &Value, held: &[u32], slots: &[i32], traces: &[&str]) {
    let e = Essai::launch(p);
    held.iter().for_each(|&id| key(id, true));
    e.run(60);
    let found: Vec<i32> = (0..slots.len()).map(|i| e.slot(i)).collect();
    assert_eq!(found, slots);
    drop(e);
    if traces.is_empty() {
        return;
    }
    let mut e = Essai::new(&compile(p, "--diagnostic"));
    e.start();
    let mut d = Diagnostics::new(p);
    for _ in 0..60 {
        e.m.step();
        e.m.diagnostic_frame(&mut d);
    }
    for t in traces {
        assert!(d.events.iter().any(|e| e.ends_with(t)), "{t} · {:?}", d.events);
    }
}
