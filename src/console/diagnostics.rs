use super::*;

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
        let Some((x, y)) = names.iter().position(|n| n == focus).and_then(|i| self.nodes.get(i)) else {
            return Some(format!("{scene} · trame {}", self.frame));
        };
        let values: String = watched
            .iter()
            .zip(&self.slots)
            .filter(|((node, _), _)| node == focus)
            .map(|((_, var), &(value, kind))| format!(" · {var} {}", show_value(value, kind)))
            .collect();
        Some(format!("{scene} · trame {} · {focus} {x}, {y}{values}", self.frame))
    }
    pub(super) fn read(&mut self, ram: &[u8]) -> bool {
        let header = [0x44, 0x42, 0x47, 0x41, 0x42, 0x47, 0x37, 0x32];
        const START: usize = 20 + 64 * 12;
        const PLACES: usize = START + 32 * 68;
        const SLOTS: usize = PLACES + 8 + 64 * 8;
        const LEN: usize = SLOTS + 4 + 128 * 8;
        let found = self.offset.filter(|&o| ram.get(o..o + 8) == Some(&header)).or_else(|| {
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
            // i32::MIN : print d’un texte, sans valeur à afficher.
            self.events.push_front(match word(i) as i32 {
                i32::MIN => format!("#{:05}   {}", self.frame, String::from_utf8_lossy(name)),
                v => format!("#{:05}   {}  ·  {}", self.frame, String::from_utf8_lossy(name), v),
            });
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
