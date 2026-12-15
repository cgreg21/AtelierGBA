// libretro invokes callbacks synchronously on the GTK thread.
use gtk::cairo::{Format, ImageSurface};
use libloading::Library;
use std::{
    cell::{Cell, RefCell},
    ffi::{c_char, c_void, CString},
    io::Write,
    process::{Command, Stdio},
    sync::mpsc::{sync_channel, SyncSender},
};
type Ptr = *mut c_void;
thread_local! {
    static KEYS:Cell<u16>=const{Cell::new(0)};
    static FORMAT:Cell<u32>=const{Cell::new(2)};
    static VIDEO:RefCell<Option<ImageSurface>>=const{RefCell::new(None)};
    static AUDIO:RefCell<Option<SyncSender<Vec<u8>>>>=const{RefCell::new(None)};
}
#[repr(C)]
struct Game {
    path: *const c_char,
    data: *const u8,
    size: usize,
    meta: *const c_char,
}
#[repr(C)]
#[derive(Default)]
struct Av {
    geometry: [u32; 4],
    aspect: f32,
    fps: f64,
    rate: f64,
}
unsafe extern "C" fn env(cmd: u32, data: Ptr) -> bool {
    if cmd == 10 && !data.is_null() {
        let f = *data.cast::<u32>();
        if matches!(f, 1 | 2) {
            FORMAT.set(f);
            return true;
        }
    }
    false
}
unsafe extern "C" fn video(data: *const u8, w: u32, h: u32, pitch: usize) {
    if data.is_null() || w > 1024 || h > 1024 || pitch > 8192 {
        return;
    }
    let bytes = std::slice::from_raw_parts(data, pitch * h as usize).to_vec();
    let fmt = if FORMAT.get() == 2 {
        Format::Rgb16_565
    } else {
        Format::Rgb24
    };
    VIDEO.replace(ImageSurface::create_for_data(bytes, fmt, w as i32, h as i32, pitch as i32).ok());
}
unsafe extern "C" fn audio(data: *const i16, n: usize) -> usize {
    if !data.is_null() {
        AUDIO.with_borrow(|a| {
            if let Some(tx) = a {
                let _ = tx.try_send(std::slice::from_raw_parts(data.cast::<u8>(), n * 4).to_vec());
            }
        });
    }
    n
}
extern "C" fn sample(_: i16, _: i16) {}
extern "C" fn poll() {}
extern "C" fn input(port: u32, _: u32, _: u32, id: u32) -> i16 {
    (port == 0 && id < 16 && KEYS.get() & (1 << id) != 0) as i16
}
pub fn key(id: u32, down: bool) {
    let mask = 1 << id;
    KEYS.set(if down {
        KEYS.get() | mask
    } else {
        KEYS.get() & !mask
    });
}
pub fn clear() {
    KEYS.set(0)
}
pub fn frame() -> Option<ImageSurface> {
    VIDEO.with_borrow(Clone::clone)
}
fn record(bytes: &[u8]) -> Option<u32> {
    if bytes.len() < 12 {
        return None;
    }
    let word = |i: usize| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
    let score = word(4);
    (word(0) == 0x41474237 && score <= 32000 && word(8) == word(0) ^ score).then_some(score)
}
fn recognized(bytes: &[u8]) -> bool {
    if bytes.len() != 32768 || record(bytes).is_none() {
        return false;
    }
    let blank = |a: &[u8]| a.iter().all(|&b| b == 0xff) || a.iter().all(|&b| b == 0);
    if blank(&bytes[12..]) {
        return true;
    }

    let word = |i: usize| u32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
    if !blank(&bytes[412..])
        && !(blank(&bytes[548..])
            && word(103) == 0x494e5631
            && (104..136).all(|i| word(i) <= 32000)
            && (104..136).fold(word(103), |sum, i| (sum ^ word(i)).wrapping_mul(16777619))
                == word(136))
    {
        return false;
    }
    word(3) == 0x50524731
        && (word(5) < 32 || word(5) == u32::MAX)
        && (6..102).all(|i| i % 3 != 2 || word(i) <= 32000)
        && (6..102).fold(word(3) ^ word(4) ^ word(5), |sum, i| {
            (sum ^ word(i)).wrapping_mul(16777619)
        }) == word(102)
}
type Action = unsafe extern "C" fn();
pub struct Console {
    run: Action,
    unload: Action,
    deinit: Action,
    load: unsafe extern "C" fn(*const Game) -> bool,
    av: unsafe extern "C" fn(*mut Av),
    memory: unsafe extern "C" fn(u32) -> *mut u8,
    size: unsafe extern "C" fn(u32) -> usize,
    save: Option<std::path::PathBuf>,
    best: Cell<u32>,
    saved: RefCell<Vec<u8>>,
    failure: RefCell<Option<String>>,
    rom: Vec<u8>,
    path: CString,
    _lib: Library,
}
impl Console {
    pub fn new() -> Result<Self, libloading::Error> {
        unsafe {
            let l = Library::new(crate::environment::core())?;
            macro_rules! callback {
                ($name:literal,$ty:ty,$func:ident) => {
                    l.get::<unsafe extern "C" fn($ty)>($name)?($func)
                };
            }
            callback!(
                b"retro_set_environment",
                unsafe extern "C" fn(u32, Ptr) -> bool,
                env
            );
            callback!(
                b"retro_set_video_refresh",
                unsafe extern "C" fn(*const u8, u32, u32, usize),
                video
            );
            callback!(
                b"retro_set_audio_sample_batch",
                unsafe extern "C" fn(*const i16, usize) -> usize,
                audio
            );
            callback!(b"retro_set_audio_sample", extern "C" fn(i16, i16), sample);
            callback!(b"retro_set_input_poll", extern "C" fn(), poll);
            callback!(
                b"retro_set_input_state",
                extern "C" fn(u32, u32, u32, u32) -> i16,
                input
            );
            let init = *l.get::<Action>(b"retro_init")?;
            let result = Self {
                run: *l.get(b"retro_run")?,
                unload: *l.get(b"retro_unload_game")?,
                deinit: *l.get(b"retro_deinit")?,
                load: *l.get(b"retro_load_game")?,
                av: *l.get(b"retro_get_system_av_info")?,
                memory: *l.get(b"retro_get_memory_data")?,
                size: *l.get(b"retro_get_memory_size")?,
                save: None,
                best: Cell::new(0),
                saved: RefCell::default(),
                failure: RefCell::new(None),
                rom: vec![],
                path: CString::new("jeu/jeu.gba").unwrap(),
                _lib: l,
            };
            init();
            Ok(result)
        }
    }
    pub fn open_file(&mut self, path: &str, sound: bool) -> Result<(), String> {
        self.stop();
        self.path = CString::new(path).map_err(|e| e.to_string())?;
        let data =
            std::fs::read(path).map_err(|e| format!("Compiler le jeu avant la lecture · {e}"))?;
        let game = Game {
            path: self.path.as_ptr(),
            data: data.as_ptr(),
            size: data.len(),
            meta: std::ptr::null(),
        };
        if data.is_empty() || !unsafe { (self.load)(&game) } {
            return Err("ROM refusée par mGBA".into());
        }
        self.rom = data;
        self.best.set(0);
        self.saved.borrow_mut().clear();
        self.failure.replace(None);
        let file = std::path::Path::new(path).with_extension("sav");
        match std::fs::read(&file) {
            Ok(bytes) if recognized(&bytes) => {
                if let Some(ptr) = self.sram() {
                    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len()) };
                    self.best.set(record(&bytes).unwrap());
                    self.saved.replace(bytes[..548].to_vec());
                    self.save = Some(file);
                } else {
                    self.failure.replace(Some("SRAM indisponible".into()));
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => self.save = Some(file),
            _ => {
                self.failure.replace(Some(format!(
                    "Sauvegarde non reconnue, fichier conservé · {}",
                    file.display()
                )));
            }
        }
        if sound {
            let mut av = Av::default();
            unsafe { (self.av)(&mut av) };
            let (tx, rx) = sync_channel::<Vec<u8>>(6);
            AUDIO.replace(Some(tx));
            std::thread::spawn(move || {
                if let Ok(mut child) = Command::new("aplay")
                    .args([
                        "-q",
                        "-t",
                        "raw",
                        "-f",
                        "S16_LE",
                        "-c",
                        "2",
                        "-r",
                        &av.rate.round().to_string(),
                    ])
                    .stdin(Stdio::piped())
                    .spawn()
                {
                    let mut pipe = child.stdin.take().unwrap();
                    for chunk in rx {
                        if pipe.write_all(&chunk).is_err() {
                            break;
                        }
                    }
                    drop(pipe);
                    let _ = child.wait();
                }
            });
        }
        Ok(())
    }
    // Libretro memory 0 is cartridge save RAM. Access it only between frames.
    fn sram(&self) -> Option<*mut u8> {
        if self.rom.is_empty() {
            return None;
        }
        unsafe {
            let ptr = (self.memory)(0);
            if ptr.is_null() || (self.size)(0) < 32768 {
                None
            } else {
                Some(ptr)
            }
        }
    }
    pub fn warning(&self) -> Option<String> {
        self.failure.take()
    }
    fn persist(&self) {
        let Some(file) = &self.save else { return };
        let Some(ptr) = self.sram() else { return };
        let bytes = unsafe { std::slice::from_raw_parts(ptr, 32768) };
        let Some(score) = record(bytes) else { return };
        if score < self.best.get() || *self.saved.borrow() == bytes[..548] || !recognized(bytes) {
            return;
        }
        let tmp = file.with_extension("sav.tmp");
        match std::fs::write(&tmp, bytes).and_then(|_| std::fs::rename(tmp, file)) {
            Ok(()) => {
                self.best.set(score);
                self.saved.replace(bytes[..548].to_vec());
            }
            Err(e) => {
                self.failure
                    .replace(Some(format!("Échec de sauvegarde · {e}")));
            }
        }
    }
    pub fn step(&self) {
        if !self.rom.is_empty() {
            unsafe { (self.run)() };
            self.persist();
        }
    }
    pub fn stop(&mut self) {
        if !self.rom.is_empty() {
            self.persist();
            self.save = None;
            unsafe { (self.unload)() };
            self.rom.clear();
        }
        clear();
        AUDIO.replace(None);
        VIDEO.replace(None);
    }
}
impl Drop for Console {
    fn drop(&mut self) {
        self.stop();
        unsafe { (self.deinit)() }
    }
}
#[test]
#[ignore = "Requires the original compiled ROM and libretro-mgba"]
fn movement() {
    let _guard = TEST_CORE.lock().unwrap();
    let mut m = Console::new().unwrap();
    m.open_file("tests/orbite-reference/jeu/jeu.gba", false)
        .unwrap();
    for _ in 0..120 {
        m.step()
    }
    let before = frame().unwrap();
    assert_eq!(before.width(), 240);
    key(7, true);
    for _ in 0..25 {
        m.step()
    }
    before
        .with_data(|a| frame().unwrap().with_data(|b| assert_ne!(a, b)).unwrap())
        .unwrap();
    // After 25 rightward frames the bonus has jumped to the other side.
    fn lit(x: usize, y: usize) -> bool {
        let mut found = false;
        let f = frame().unwrap();
        let stride = f.stride() as usize;
        let size = if f.format() == Format::Rgb16_565 {
            2
        } else {
            4
        };
        f.with_data(|pixels| {
            let i = y * stride + x * size;
            found = pixels[i..i + size.min(3)].iter().any(|b| *b != 0)
        })
        .unwrap();
        found
    }
    assert!(lit(57, 80), "bonus à gauche");
    key(7, false);
    key(6, true);
    for _ in 0..60 {
        m.step()
    }
    key(6, false);
    assert!(
        lit(86, 80) && lit(154, 80),
        "deux fusées dans la scène victoire"
    );
    key(3, true);
    m.step();
    key(3, false);
    for _ in 0..5 {
        m.step()
    }
    assert!(
        !lit(86, 80) && lit(120, 80) && lit(181, 80),
        "retour au niveau"
    );
    key(4, true);
    for _ in 0..35 {
        m.step()
    }
    key(4, false);
    assert!(
        lit(120, 56) && !lit(120, 16),
        "le joueur doit rester sous la tuile solide"
    );
    m.open_file("projets/sommet/jeu/jeu.gba", false).unwrap();
    let run = |n| {
        for _ in 0..n {
            m.step()
        }
    };
    let press = |id| {
        key(id, true);
        run(1);
        key(id, false);
        run(2);
    };
    let snapshot = || {
        let mut b = vec![];
        frame()
            .unwrap()
            .with_data(|p| b.extend_from_slice(p))
            .unwrap();
        b
    };
    run(120);
    assert!(lit(32, 136) && lit(149, 136), "départ et premier obstacle");
    key(7, true);
    run(65);
    assert!(lit(120, 136), "arrêt contre le premier bloc");
    press(8);
    run(16);
    assert!(lit(120, 89) && !lit(120, 115), "sommet du saut");
    run(85);
    assert!(lit(120, 136) && lit(135, 136), "caméra au second obstacle");
    press(8);
    run(80);
    key(7, false);
    let dialogue = snapshot();
    run(15);
    assert!(dialogue == snapshot(), "pause du jeu pendant le dialogue");
    press(8);
    assert!(dialogue != snapshot(), "deuxième page");
    press(8);
    run(6);
    assert!(lit(120, 80) && !lit(32, 150), "écran de victoire");
    press(3);
    run(5);
    assert!(lit(32, 136) && lit(149, 136), "reprise du niveau");
    m.open_file(
        &std::env::var("ASCENSION_ROM").unwrap_or_else(|_| "projets/ascension/jeu/jeu.gba".into()),
        false,
    )
    .unwrap();
    let run = |n| {
        for _ in 0..n {
            m.step()
        }
    };
    let press = |id| {
        key(id, true);
        run(1);
        key(id, false);
        run(2);
    };
    let jump = || {
        key(7, true);
        press(8);
        run(25);
        key(7, false);
        run(12);
    };
    run(120);
    assert!(lit(32, 136), "départ en bas de la carte");
    jump();
    assert!(lit(88, 104), "première plateforme");
    key(5, true);
    run(25);
    key(5, false);
    assert!(lit(88, 136), "descente à travers la plateforme");
    key(6, true);
    run(28);
    key(6, false);
    for _ in 0..3 {
        jump()
    }
    assert!(lit(120, 80), "caméra au centre de la carte");
    for _ in 0..3 {
        jump()
    }
    assert!(lit(128, 80), "plateforme supérieure");
    key(7, true);
    run(40);
    key(7, false);
    press(8);
    press(8);
    run(5);
    assert!(
        lit(120, 80) && !lit(168, 105),
        "signal de la clé et victoire"
    );
    press(3);
    run(5);
    assert!(lit(32, 136), "retour au pied de la tour");

    let dir = std::env::temp_dir().join(format!(
        "luciole-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&dir).unwrap();
    let rom = dir.join("luciole.gba");
    let sav = rom.with_extension("sav");
    std::fs::copy("projets/luciole/jeu/jeu.gba", &rom).unwrap();
    let path = rom.to_str().unwrap();
    m.open_file(path, false).unwrap();
    for _ in 0..120 {
        m.step()
    }
    key(7, true);
    for _ in 0..24 {
        m.step()
    }
    assert_eq!(
        m.best.get(),
        10,
        "mémoire {} / {:?}",
        unsafe { (m.size)(0) },
        m.warning()
    );
    for _ in 0..48 {
        m.step()
    }
    key(7, false);
    for _ in 0..320 {
        m.step()
    }
    assert_eq!(record(&std::fs::read(&sav).unwrap()), Some(20));
    assert!(
        !lit(28, 80) && !lit(20, 149),
        "défaite après trois contacts"
    );
    m.open_file(path, false).unwrap();
    for _ in 0..120 {
        m.step()
    }
    let memory = unsafe { std::slice::from_raw_parts(m.sram().unwrap(), 12) };
    assert_eq!(record(memory), Some(20), "record rechargé");
    key(7, true);
    for _ in 0..92 {
        m.step()
    }
    key(7, false);
    key(4, true);
    for _ in 0..16 {
        m.step()
    }
    key(4, false);
    key(7, false);
    for _ in 0..40 {
        m.step()
    }
    assert_eq!(record(&std::fs::read(&sav).unwrap()), Some(30));
    assert!(!lit(20, 149), "victoire après les trois pièces");
    m.stop();
    std::fs::remove_file(rom).unwrap();
    std::fs::remove_file(sav).unwrap();
    std::fs::remove_dir(dir).unwrap();
}
#[test]
fn validate_record() {
    let mut bytes = Vec::new();
    for word in [0x41474237u32, 20, 0x41474237 ^ 20] {
        bytes.extend(word.to_le_bytes())
    }
    assert_eq!(record(&bytes), Some(20));
    bytes[4] = 30;
    assert_eq!(record(&bytes), None);
    assert_eq!(record(&bytes[..8]), None);
}

/// A bool as oui/non, a bn::fixed (12 fractional bits) with at most two decimals.
fn show_value(value: i32, kind: i32) -> String {
    if kind == 0 {
        return if value != 0 { "oui" } else { "non" }.into();
    }
    if value % 4096 == 0 {
        return (value / 4096).to_string();
    }
    let text = format!("{:.2}", value as f64 / 4096.);
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}
#[test]
fn watched_values_are_readable() {
    assert_eq!(show_value(1, 0), "oui");
    assert_eq!(show_value(0, 0), "non");
    assert_eq!(show_value(12 * 4096, 1), "12");
    assert_eq!(show_value(-3 * 4096, 1), "-3");
    assert_eq!(show_value(6144, 1), "1.5");
    assert_eq!(show_value(68, 1), "0.02");
    let d = Diagnostics {
        layout: vec![(
            "jardin".into(),
            vec!["World".into(), "Hero".into()],
            vec![
                ("World".into(), "points".into()),
                ("Hero".into(), "actif".into()),
            ],
        )],
        nodes: vec![(0, 0), (40, 56)],
        slots: vec![(12 * 4096, 1), (1, 0)],
        frame: 7,
        ..Default::default()
    };
    assert_eq!(
        d.describe("Hero").unwrap(),
        "jardin · trame 7 · Hero 40, 56 · actif oui"
    );
    assert_eq!(
        d.describe("World").unwrap(),
        "jardin · trame 7 · World 0, 0 · points 12"
    );
}
#[derive(Default)]
pub struct Diagnostics {
    offset: Option<usize>,
    pub frame: u32,
    pub boxes: Vec<(i32, i32, i32)>,
    pub events: std::collections::VecDeque<String>,
    /// Event names of the latest frame only, as the ROM wrote them.
    pub latest: Vec<String>,
    /// Scene index and world positions of its nodes, in generation order.
    pub scene: usize,
    pub nodes: Vec<(i32, i32)>,
    /// Values of the scene's GBS variables: raw value and kind (0 bool, 1 fixed).
    pub slots: Vec<(i32, i32)>,
    /// Scene names, node names and watched GBS variables, in the order the
    /// generator emitted them.
    pub layout: Vec<(String, Vec<String>, Vec<(String, String)>)>,
}
impl Diagnostics {
    pub fn new(p: &serde_json::Value) -> Self {
        let layout = p["scene"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(scene, _)| {
                let flat = crate::instances::expand(p, scene, true).ok();
                let names = flat
                    .as_ref()
                    .and_then(|flat| crate::scene::order(&flat.nodes).ok())
                    .unwrap_or_default();
                let watched = flat
                    .as_ref()
                    .map(|flat| crate::scene::watched(p, flat, &names))
                    .unwrap_or_default();
                (scene.clone(), names, watched)
            })
            .collect();
        Self {
            layout,
            ..Default::default()
        }
    }
    /// "crete · Hero 40, 56 · points 12": the running scene, then the selected
    /// node and its GBS variables when it exists there.
    pub fn describe(&self, focus: &str) -> Option<String> {
        let (scene, names, watched) = self.layout.get(self.scene)?;
        let Some((x, y)) = names
            .iter()
            .position(|n| n == focus)
            .and_then(|i| self.nodes.get(i))
        else {
            return Some(format!("{scene} · trame {}", self.frame));
        };
        let values: String = watched
            .iter()
            .zip(&self.slots)
            .filter(|((node, _), _)| node == focus)
            .map(|((_, var), &(value, kind))| format!(" · {var} {}", show_value(value, kind)))
            .collect();
        Some(format!(
            "{scene} · trame {} · {focus} {x}, {y}{values}",
            self.frame
        ))
    }
    fn read(&mut self, ram: &[u8]) -> bool {
        let header = [0x44, 0x42, 0x47, 0x41, 0x42, 0x47, 0x37, 0x32];
        const START: usize = 20 + 64 * 12;
        const PLACES: usize = START + 32 * 68;
        const SLOTS: usize = PLACES + 8 + 64 * 8;
        const LEN: usize = SLOTS + 4 + 128 * 8;
        let found = self
            .offset
            .filter(|&o| ram.get(o..o + 8) == Some(&header))
            .or_else(|| {
                ram.chunks_exact(4)
                    .enumerate()
                    .find(|(i, b)| *b == &header[..4] && ram.get(i * 4..i * 4 + 8) == Some(&header))
                    .map(|(i, _)| i * 4)
            });
        let Some(o) = found else { return false };
        let Some(data) = ram.get(o..o + LEN) else {
            return false;
        };
        self.offset = Some(o);
        let word = |i: usize| u32::from_le_bytes(data[i..i + 4].try_into().unwrap());
        if self.frame == word(8) {
            return false;
        }
        self.frame = word(8);
        self.latest.clear();
        self.boxes.clear();
        for j in 0..word(12).min(64) as usize {
            let i = 20 + 12 * j;
            self.boxes
                .push((word(i) as i32, word(i + 4) as i32, word(i + 8) as i32));
        }
        for j in 0..word(16).min(32) as usize {
            let i = START + j * 68;
            let name = data[i + 4..i + 68].split(|b| *b == 0).next().unwrap();
            self.latest.push(String::from_utf8_lossy(name).into_owned());
            self.events.push_front(format!(
                "#{:05}   {}  ·  {}",
                self.frame,
                String::from_utf8_lossy(name),
                word(i) as i32
            ));
            self.events.truncate(100);
        }
        self.scene = word(PLACES) as usize;
        self.nodes = (0..word(PLACES + 4).min(64) as usize)
            .map(|j| {
                let i = PLACES + 8 + j * 8;
                (word(i) as i32, word(i + 4) as i32)
            })
            .collect();
        self.slots = (0..word(SLOTS).min(128) as usize)
            .map(|j| {
                let i = SLOTS + 4 + j * 8;
                (word(i) as i32, word(i + 4) as i32)
            })
            .collect();
        word(16) > 0
    }
}
impl Console {
    pub fn diagnostic_frame(&self, d: &mut Diagnostics) -> bool {
        if self.rom.is_empty() {
            return false;
        }
        // libretro memory 2 is the core's system RAM. Read between retro_run calls.
        unsafe {
            let ptr = (self.memory)(2);
            let len = (self.size)(2);
            if ptr.is_null() || len == 0 || len > 1024 * 1024 {
                return false;
            }
            d.read(std::slice::from_raw_parts(ptr, len))
        }
    }
}

#[test]
#[ignore = "Set AVENTURE_ROM to a compiled Aventure ROM, run with --test-threads=1"]
fn adventure_resume() {
    let _guard = TEST_CORE.lock().unwrap();
    let Some(source) = std::env::var_os("AVENTURE_ROM") else {
        return;
    };
    let dir = std::env::temp_dir().join(format!("atelier-aventure-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let rom = dir.join("aventure.gba");
    std::fs::copy(source, &rom).unwrap();
    let path = rom.to_str().unwrap();
    let sav = rom.with_extension("sav");
    let mut old = vec![0xff; 32768];
    for (i, w) in [0x41474237u32, 99, 0x41474237 ^ 99].into_iter().enumerate() {
        old[i * 4..i * 4 + 4].copy_from_slice(&w.to_le_bytes());
    }
    std::fs::write(&sav, &old).unwrap();
    let mut m = Console::new().unwrap();
    m.open_file(path, false).unwrap();
    let (tx, rx) = sync_channel(1024);
    AUDIO.replace(Some(tx));
    let step = |m: &Console, n| {
        for _ in 0..n {
            m.step()
        }
    };
    step(&m, 170);
    let pcm: Vec<i16> = rx
        .try_iter()
        .flat_map(|chunk| {
            chunk
                .chunks_exact(4)
                .map(|p| i16::from_le_bytes([p[0], p[1]]))
                .collect::<Vec<_>>()
        })
        .collect();
    let mut av = Av::default();
    unsafe { (m.av)(&mut av) };
    let start = pcm.iter().position(|v| v.unsigned_abs() > 300).unwrap();
    let pitch = |seconds: f64| {
        let i = start + (seconds * av.rate) as usize;
        pcm[i..i + (0.075 * av.rate) as usize]
            .windows(2)
            .filter(|pair| pair[0] <= 0 && pair[1] > 0)
            .count() as f64
            / 0.075
    };
    let template: serde_json::Value =
        serde_json::from_str(include_str!("../templates/aventure.json")).unwrap();
    let preview = crate::project::wav(&crate::project::bytes(&template["musique"]["orbite"]), true);
    for t in [0.02, 1.94] {
        let i = 44 + (t * 16000.0) as usize;
        let hz = preview[i..i + 1200]
            .windows(2)
            .filter(|p| p[0] <= 128 && p[1] > 128)
            .count() as f64
            / 0.075;
        assert!(
            (pitch(t) - hz).abs() < 20.0,
            "mGBA {} Hz, préécoute {hz} Hz",
            pitch(t)
        );
    }
    let walk = |m: &Console| {
        key(7, true);
        step(m, 21);
        key(7, false);
        step(m, 65);
    };
    let state = || {
        let data = std::fs::read(&sav).unwrap();
        assert_eq!(record(&data), Some(99));
        assert!(recognized(&data));
        let word = |i: usize| u32::from_le_bytes(data[i * 4..i * 4 + 4].try_into().unwrap());
        (word(5), word(8), word(20))
    };
    assert_eq!(state(), (0, 0, 0));
    walk(&m);
    assert_eq!(state(), (4, 10, 0));
    walk(&m);
    assert_eq!(state(), (4, 10, 10));
    m.stop();
    m.open_file(path, false).unwrap();
    step(&m, 90);
    walk(&m);
    assert_eq!(state(), (4, 10, 10));
    key(7, true);
    step(&m, 34);
    key(7, false);
    assert_eq!(state(), (4, 10, 20));
    m.stop();
    old[50] = 35;
    std::fs::write(&sav, &old).unwrap();
    m.open_file(path, false).unwrap();
    assert!(m.warning().is_some());
    step(&m, 90);
    m.stop();
    assert_eq!(std::fs::read(&sav).unwrap(), old);
    std::fs::remove_dir_all(dir).unwrap();
}

#[cfg(test)]
static TEST_CORE: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
#[ignore = "Use tests/distribution.sh to compile both ROMs"]
fn separate_roms() {
    let Some(project) = std::env::var_os("AVENTURE_PROJECT") else {
        return;
    };
    let _guard = TEST_CORE.lock().unwrap();
    let dir = std::env::temp_dir().join(format!("atelier-roms-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let run = |target: crate::project::Target| {
        let src = std::path::Path::new(&project).join(target.rom());
        let rom = dir.join(format!("{}.gba", target.dir()));
        std::fs::copy(src, &rom).unwrap();
        let mut m = Console::new().unwrap();
        m.open_file(rom.to_str().unwrap(), false).unwrap();
        for _ in 0..100 {
            m.step()
        }
        let picture = frame().unwrap();
        let mut piece = Vec::new();
        // Piece2 at world x=12, y=0 exists only in Bosquet.
        let size = if picture.format() == Format::Rgb16_565 {
            2
        } else {
            4
        };
        picture
            .with_data(|pixels| {
                for y in 76..84 {
                    let i = y * picture.stride() as usize + 128 * size;
                    piece.extend_from_slice(&pixels[i..i + 8 * size]);
                }
            })
            .unwrap();
        m.stop();
        (piece, rom.with_extension("sav"))
    };
    let (bosquet, test_save) = run(crate::project::Target::Scene);
    assert!(!test_save.exists());
    let (jardin, save) = run(crate::project::Target::Release);
    assert!(bosquet != jardin);
    let data = std::fs::read(save).unwrap();
    assert!(recognized(&data));
    assert_eq!(
        &data[20..24],
        &0u32.to_le_bytes(),
        "checkpoint initial du Jardin"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "Requires libretro-mgba and the Relais example"]
fn relay_campaign() {
    let _guard = TEST_CORE.lock().unwrap();
    let dir = std::env::temp_dir().join(format!("atelier-relay-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let rom = dir.join("relais.gba");
    std::fs::copy(
        std::env::var("RELAIS_ROM").unwrap_or_else(|_| "exemples/relais.gba".into()),
        &rom,
    )
    .unwrap();
    let path = rom.to_str().unwrap();
    let mut m = Console::new().unwrap();
    let run = |m: &Console, n| {
        for _ in 0..n {
            m.step()
        }
    };
    let press = |m: &Console, id| {
        key(id, true);
        run(m, 1);
        key(id, false);
        run(m, 2);
    };
    let level = |m: &Console| {
        key(7, true);
        run(m, 65);
        press(m, 8);
        run(m, 101);
        press(m, 8);
        run(m, 80);
        key(7, false);
        press(m, 8);
        press(m, 8);
        run(m, 30);
    };
    let state = || {
        let data = std::fs::read(rom.with_extension("sav")).unwrap();
        assert!(recognized(&data));
        let word = |i: usize| u32::from_le_bytes(data[i * 4..i * 4 + 4].try_into().unwrap());
        (word(5), word(8), word(14))
    };
    m.open_file(path, false).unwrap();
    run(&m, 120);
    assert_eq!(state(), (0, 0, 0));
    level(&m);
    assert_eq!(state(), (2, 10, 0));
    m.stop();
    m.open_file(path, false).unwrap();
    run(&m, 120);
    assert_eq!(state(), (2, 10, 0));
    level(&m);
    assert_eq!(state(), (2, 10, 10));
    press(&m, 3);
    run(&m, 30);
    assert_eq!(state(), (0, 0, 0));
    assert_eq!(m.best.get(), 10);
    m.stop();
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "Set FADE_ROM to Relais built with fade_to_scene(\"vallee\", \"Garde\"), run with --test-threads=1"]
fn relay_fade() {
    let _guard = TEST_CORE.lock().unwrap();
    let dir = std::env::temp_dir().join(format!("atelier-fade-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let rom = dir.join("relais.gba");
    std::fs::copy(std::env::var("FADE_ROM").unwrap(), &rom).unwrap();
    let mut m = Console::new().unwrap();
    let light = RefCell::new(vec![]);
    let run = |m: &Console, n| {
        for _ in 0..n {
            m.step();
            let shot = ImageSurface::create(Format::Rgb24, 240, 160).unwrap();
            {
                let c = gtk::cairo::Context::new(&shot).unwrap();
                c.set_source_surface(frame().unwrap(), 0., 0.).unwrap();
                c.paint().unwrap();
            }
            let data = shot.take_data().unwrap();
            let sum: u64 = data
                .chunks_exact(4)
                .map(|p| p[0] as u64 + p[1] as u64 + p[2] as u64)
                .sum();
            light.borrow_mut().push(sum / (240 * 160));
        }
    };
    let press = |m: &Console, id| {
        key(id, true);
        run(m, 1);
        key(id, false);
        run(m, 2);
    };
    m.open_file(rom.to_str().unwrap(), false).unwrap();
    run(&m, 120);
    key(7, true);
    run(&m, 65);
    press(&m, 8);
    run(&m, 101);
    press(&m, 8);
    run(&m, 80);
    key(7, false);
    press(&m, 8);
    let before = light.borrow().len();
    press(&m, 8);
    run(&m, 60);
    let series = light.borrow()[before - 2..].to_vec();
    if let Some(path) = std::env::var_os("FADE_SHOT") {
        let shot = ImageSurface::create(Format::Rgb24, 240, 160).unwrap();
        {
            let c = gtk::cairo::Context::new(&shot).unwrap();
            c.set_source_surface(frame().unwrap(), 0., 0.).unwrap();
            c.paint().unwrap();
        }
        let stride = shot.stride() as usize;
        let data = shot.take_data().unwrap();
        let rgb: Vec<u8> = (0..160)
            .flat_map(|y| (0..240).map(move |x| y * stride + x * 4))
            .flat_map(|i| [data[i + 2], data[i + 1], data[i]])
            .collect();
        let mut encoder = png::Encoder::new(std::fs::File::create(path).unwrap(), 240, 160);
        encoder.set_color(png::ColorType::Rgb);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&rgb)
            .unwrap();
    }
    eprintln!("lumière {series:?}");
    // 16 darkening frames down to black, then 16 frames back to the new scene.
    let darkest = series
        .iter()
        .enumerate()
        .min_by_key(|(_, v)| **v)
        .unwrap()
        .0;
    assert!(series[darkest] <= 2, "{series:?}");
    assert!(series[..darkest]
        .windows(2)
        .rev()
        .take(14)
        .all(|w| w[0] >= w[1]));
    assert!(series[darkest..].windows(2).take(14).all(|w| w[0] <= w[1]));
    assert!(*series.last().unwrap() > 20);
    let data = std::fs::read(rom.with_extension("sav")).unwrap();
    let word = |i: usize| u32::from_le_bytes(data[i * 4..i * 4 + 4].try_into().unwrap());
    assert_eq!((word(5), word(8), word(14)), (2, 10, 0));
    m.stop();
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "ROM de mesure créée par tests/validation_sprites.py"]
fn timeline_and_pieces() {
    let path =
        std::env::var_os("MESURE_ROM").expect("MESURE_ROM requise pour le test des grands sprites");
    let _guard = TEST_CORE.lock().unwrap();
    let mut m = Console::new().unwrap();
    m.open_file(path.to_str().unwrap(), false).unwrap();
    for _ in 0..90 {
        m.step();
    }
    let p: serde_json::Value =
        serde_json::from_str(include_str!("../templates/relais.json")).unwrap();
    let clip = &p["scene"]["crete"]["Hero"]["animation"]["clips"]["marche"];
    let mut images = vec![];
    for _ in 0..60 {
        m.step();
        let f = frame().unwrap();
        let bpp = if f.format() == Format::Rgb16_565 {
            2
        } else {
            4
        };
        let stride = f.stride() as usize;
        f.with_data(|pixels| {
            let pixel =
                |x: usize, y: usize| &pixels[y * stride + x * bpp..y * stride + (x + 1) * bpp];
            for (x, y, w, h) in [(29, 56, 32, 48), (136, 32, 96, 96)] {
                let color = pixel(x, y);
                assert_ne!(color, pixel(0, 0));
                for j in y..y + h {
                    for i in x..x + w {
                        assert_eq!(pixel(i, j), color);
                    }
                }
                assert_eq!(pixel(x + w, y), pixel(0, 0));
            }
            let mut center = vec![];
            for y in 72..88 {
                for x in 112..128 {
                    center.extend_from_slice(pixel(x, y));
                }
            }
            images.push(center);
        })
        .unwrap();
    }
    let changes = images
        .windows(2)
        .enumerate()
        .filter_map(|(i, f)| (f[0] != f[1]).then_some(i + 1))
        .collect::<Vec<_>>();
    let model = (1..60)
        .filter(|&i| crate::animation::frame(clip, i) != crate::animation::frame(clip, i - 1))
        .collect::<Vec<_>>();
    assert!(changes.len() >= model.len());
    for (a, b) in changes.iter().zip(&model) {
        assert_eq!(a - changes[0], b - model[0]);
    }
}

#[test]
#[ignore = "Nécessite la ROM de campagne Les Trois Balises"]
fn three_beacons() {
    let _guard = TEST_CORE.lock().unwrap();
    let dir = std::env::temp_dir().join(format!(
        "atelier-balises-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&dir).unwrap();
    let rom = dir.join("balises.gba");
    std::fs::copy(
        std::env::var("BALISES_ROM").unwrap_or_else(|_| "exemples/balises.gba".into()),
        &rom,
    )
    .unwrap();
    let path = rom.to_str().unwrap();
    let sav = rom.with_extension("sav");
    let mut m = Console::new().unwrap();
    let run = |m: &Console, id, n| {
        if id != 0 {
            key(id, true);
        }
        for _ in 0..n {
            m.step();
        }
        if id != 0 {
            key(id, false);
        }
        for _ in 0..40 {
            m.step();
        }
    };
    let state = || {
        let data = std::fs::read(&sav).expect("aucun point de reprise");
        assert!(recognized(&data));
        let word = |i: usize| u32::from_le_bytes(data[i * 4..i * 4 + 4].try_into().unwrap());
        (
            word(5),
            [word(104), word(105), word(106), word(107)],
            word(1),
        )
    };
    m.open_file(path, false).unwrap();
    run(&m, 0, 110);
    run(&m, 5, 2);
    run(&m, 8, 2);
    assert_eq!(std::fs::read(&sav).unwrap()[432], 2, "choix mémorisé");
    run(&m, 7, 43);
    assert_eq!(state(), (1, [1, 0, 0, 0], 0));
    run(&m, 6, 6);
    assert_eq!(state().0, 0, "retour au village");
    run(&m, 7, 8);
    assert_eq!(state().0, 1);
    run(&m, 7, 500);
    assert_eq!(state(), (1, [1, 1, 0, 0], 0));
    let mut broken = std::fs::read(&sav).unwrap();
    broken[416] ^= 1;
    assert!(!recognized(&broken));
    m.stop();
    m.open_file(path, false).unwrap();
    run(&m, 0, 100);
    assert_eq!(state(), (1, [1, 1, 0, 0], 0));
    run(&m, 7, 510);
    run(&m, 5, 222);
    assert_eq!(state().0, 2, "traversée de la forêt");
    run(&m, 7, 30);
    assert_eq!(state(), (2, [1, 1, 1, 1], 0));
    run(&m, 7, 24);
    assert_eq!(state().2, 3, "victoire");
    run(&m, 3, 2);
    assert_eq!(state(), (0, [0, 0, 0, 0], 3));
    m.stop();
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "Modèles RPG et action compilés, mGBA requis"]
fn genre_campaigns() {
    let _guard = TEST_CORE.lock().unwrap();
    let dir = std::env::temp_dir().join(format!(
        "atelier-genres-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&dir).unwrap();
    let mut m = Console::new().unwrap();
    for (name, slot, expected) in [("rpg", 0usize, 10u32), ("action", 1, 1)] {
        let rom = dir.join(format!("{name}.gba"));
        std::fs::copy(
            std::env::var(format!("{}_ROM", name.to_uppercase()))
                .unwrap_or_else(|_| format!("exemples/{name}.gba")),
            &rom,
        )
        .unwrap();
        m.open_file(rom.to_str().unwrap(), false).unwrap();
        for _ in 0..110 {
            m.step();
        }
        if name == "rpg" {
            key(7, true);
            for _ in 0..62 {
                m.step();
            }
            key(7, false);
            for _ in 0..4 {
                for _ in 0..90 {
                    m.step();
                }
                key(8, true);
                m.step();
                key(8, false);
                m.step();
            }
        } else {
            key(7, true);
            for i in 0..86 {
                key(8, i % 4 == 0);
                m.step();
            }
            key(8, false);
            key(7, false);
        }
        for _ in 0..90 {
            m.step();
        }
        m.stop();
        let data = std::fs::read(rom.with_extension("sav")).unwrap();
        assert!(recognized(&data));
        let at = 416 + slot * 4;
        assert_eq!(
            u32::from_le_bytes(data[at..at + 4].try_into().unwrap()),
            expected,
            "{name}"
        );
        m.open_file(rom.to_str().unwrap(), false).unwrap();
        for _ in 0..120 {
            m.step();
        }
        m.stop();
        assert_eq!(
            &std::fs::read(rom.with_extension("sav")).unwrap()[at..at + 4],
            &data[at..at + 4]
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "Comparer la ROM F7 des Trois Balises à la distribution, libretro-mGBA requis"]
fn diagnostic_cost() {
    let _guard = TEST_CORE.lock().unwrap();
    let dir = std::env::temp_dir().join(format!(
        "atelier-traces-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&dir).unwrap();
    let p = serde_json::from_str(include_str!("../templates/balises.json")).unwrap();
    let mut m = Console::new().unwrap();
    for (name, src, debug) in [
        ("F8", "exemples/balises.gba".to_owned(), false),
        (
            "F7",
            std::env::var("BALISES_DEBUG")
                .expect("BALISES_DEBUG doit contenir le chemin de diagnostic.gba"),
            true,
        ),
    ] {
        let path = dir.join(format!("{name}.gba"));
        let size = std::fs::copy(src, &path).unwrap();
        let mut d = Diagnostics::new(&p);
        m.open_file(path.to_str().unwrap(), false).unwrap();
        for _ in 0..120 {
            m.step();
        }
        key(8, true);
        m.step();
        key(8, false);
        for _ in 0..20 {
            m.step();
        }
        m.diagnostic_frame(&mut d);
        assert_eq!(d.frame > 0, debug);
        if debug {
            assert_eq!(d.scene, 0);
            assert_eq!(
                d.nodes.len(),
                p["scene"]["village"].as_object().unwrap().len()
            );
        }
        let mut times = vec![];
        for _ in 0..5 {
            let start = std::time::Instant::now();
            for _ in 0..120 {
                m.step();
                if debug {
                    m.diagnostic_frame(&mut d);
                }
            }
            times.push(start.elapsed().as_micros());
        }
        times.sort();
        println!(
            "{name} · {size} octets · médiane de {} µs pour 120 trames",
            times[2]
        );
        m.stop();
    }
    std::fs::remove_dir_all(dir).unwrap();
}
