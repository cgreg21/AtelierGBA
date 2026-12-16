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
    KEYS.set(if down { KEYS.get() | mask } else { KEYS.get() & !mask });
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
/// Octets de la SRAM écrits par le jeu : record et emplacements de sauvegarde.
const SAVED: usize = crate::script::SAVE_SLOTS * 1024;
fn blank(a: &[u8]) -> bool {
    a.iter().all(|&b| b == 0xff) || a.iter().all(|&b| b == 0)
}
/// Un emplacement à partir de sa progression : vide, ou progression valide
/// suivie d’un inventaire facultatif.
fn slot_recognized(a: &[u8]) -> bool {
    if blank(a) {
        return true;
    }
    let word = |i: usize| u32::from_le_bytes(a[i * 4..i * 4 + 4].try_into().unwrap());
    if !blank(&a[400..])
        && !(blank(&a[536..])
            && word(100) == 0x494e5631
            && (101..133).all(|i| word(i) <= 32000)
            && (101..133).fold(word(100), |sum, i| (sum ^ word(i)).wrapping_mul(16777619)) == word(133))
    {
        return false;
    }
    word(0) == 0x50524731
        && (word(2) < 32 || word(2) == u32::MAX)
        && (3..99).all(|i| i % 3 != 2 || word(i) <= 32000)
        && (3..99).fold(word(0) ^ word(1) ^ word(2), |sum, i| {
            (sum ^ word(i)).wrapping_mul(16777619)
        }) == word(99)
}
fn recognized(bytes: &[u8]) -> bool {
    if bytes.len() != 32768 || record(bytes).is_none() || !blank(&bytes[SAVED..]) {
        return false;
    }
    (0..crate::script::SAVE_SLOTS).all(|n| {
        let base = n * 1024;
        (n == 0 || blank(&bytes[base..base + 12])) && slot_recognized(&bytes[base + 12..base + 1024])
    })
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
            callback!(b"retro_set_environment", unsafe extern "C" fn(u32, Ptr) -> bool, env);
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
        let data = std::fs::read(path).map_err(|e| format!("Compiler le jeu avant la lecture · {e}"))?;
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
                    self.saved.replace(bytes[..SAVED].to_vec());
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
        if score < self.best.get() || *self.saved.borrow() == bytes[..SAVED] || !recognized(bytes) {
            return;
        }
        let tmp = file.with_extension("sav.tmp");
        match std::fs::write(&tmp, bytes).and_then(|_| std::fs::rename(tmp, file)) {
            Ok(()) => {
                self.best.set(score);
                self.saved.replace(bytes[..SAVED].to_vec());
            }
            Err(e) => {
                self.failure.replace(Some(format!("Échec de sauvegarde · {e}")));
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

#[cfg(test)]
static TEST_CORE: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
mod campaign_tests;
mod diagnostics;
#[cfg(test)]
mod game_tests;
#[cfg(test)]
mod language_tests;
#[cfg(test)]
mod movement_tests;
#[cfg(test)]
mod save_tests;
#[cfg(test)]
use self::language_tests::check_await_receivers;
