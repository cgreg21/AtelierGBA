use super::*;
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
            let number = |x: &str, b: i32| x.parse::<i32>().ok().filter(|v| (-b..=b).contains(v)).ok_or_else(err);
            match t.as_slice() {
                [] => (),
                ["placer", n, x, y] if !p["sprite"][*n].is_null() && objects.insert(*n) => {
                    let (x, y) = (number(x, 112)?, number(y, 72)?);
                    init += &format!("auto obj_{n}=bn::sprite_items::{n}.create_sprite({x},{y});\n");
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
                        tick += &format!(
                            "obj_{n}.set_{axis}(limite(obj_{n}.{axis}()+({v}),bn::fixed(-{b}),bn::fixed({b})));\n"
                        );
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
/// Effet sonore de huit notes, suivies ou non de leurs huit volumes.
pub fn wav(v: &[u8]) -> Vec<u8> {
    const LEN: usize = 640;
    let (v, volume) = if v.len() == 16 {
        v.split_at(8)
    } else {
        (v, &[][..])
    };
    let size = (v.len() * LEN) as u32;
    let mut b = b"RIFF".to_vec();
    b.extend((size + 36).to_le_bytes());
    b.extend(b"WAVEfmt ");
    for x in [16u32, 65537, 16000, 16000, 0x80001] {
        b.extend(x.to_le_bytes())
    }
    b.extend(b"data");
    b.extend(size.to_le_bytes());
    for (step, &n) in v.iter().enumerate() {
        let f = 3546895.0 / PERIOD[n as usize] as f64 / 32.0 * 3.0;
        for i in 0..LEN {
            let amplitude = if volume.is_empty() {
                44
            } else {
                let a = volume[step] as usize;
                let b = volume.get(step + 1).copied().unwrap_or(0) as usize;
                (44 * (a * (LEN - i) + b * i) / (8 * LEN)) as u8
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

impl Target {
    pub fn dir(self) -> &'static str {
        match self {
            Self::Game => "jeu",
            Self::Scene => "essai",
            Self::Debug => "diagnostic",
            Self::Release => "distribution",
        }
    }
    pub fn rom(self, moteur: Moteur) -> String {
        let d = self.dir();
        format!("{d}/{d}.{}", moteur.extension())
    }
    pub(super) fn work(self) -> String {
        if self == Self::Release {
            format!(".atelier-{}/distribution", std::process::id())
        } else {
            self.dir().into()
        }
    }
    pub fn report(self, moteur: Moteur) -> io::Result<String> {
        let path = self.rom(moteur);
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
