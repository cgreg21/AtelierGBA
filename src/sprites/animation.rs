use crate::scene::{id, text};
use serde_json::{json, Value};

#[cfg(test)]
pub fn parse(p: &Value, seq: &str, repeat: bool) -> Result<Value, String> {
    let mut frames = vec![];
    for token in seq.split_whitespace() {
        let (asset, len) = token.split_once(':').ok_or("Format attendu · robot:8 pas:6")?;
        let duration = len
            .parse::<u32>()
            .ok()
            .filter(|d| (1..=3600).contains(d))
            .ok_or("Durée attendue de 1 à 3600 images")?;
        if !crate::sprites::valid(&p["sprite"][asset]) {
            return Err(format!("Sprite absent · {asset}"));
        }
        frames.push(json!([asset, duration]));
    }
    if !(1..=16).contains(&frames.len()) {
        return Err("Choisir de 1 à 16 images".into());
    }
    Ok(json!({"frames":frames,"loop":repeat}))
}
pub fn validate(p: &Value, v: &Value) -> Result<(), String> {
    let anim = &v["animation"];
    if anim.is_null() {
        return Ok(());
    }
    if !matches!(
        text(v, "type"),
        "Player2D" | "ActionHero2D" | "RpgParty" | "Platformer2D" | "AnimatedSprite2D"
    ) {
        return Err("Animation non prise en charge".into());
    }
    let clips = anim["clips"].as_object().ok_or("Animations incorrectes")?;
    if !clips.contains_key(text(anim, "default")) {
        return Err("Animation initiale absente".into());
    }
    for (name, clip) in clips {
        let frames = clip["frames"].as_array().ok_or("Séquence absente")?;
        if !id(name) || !clip["loop"].is_boolean() || !(1..=16).contains(&frames.len()) {
            return Err(format!("Animation invalide · {name}"));
        }
        for f in frames {
            if !f[0].as_str().is_some_and(|s| crate::sprites::valid(&p["sprite"][s]))
                || !f[1].as_u64().is_some_and(|d| (1..=3600).contains(&d))
            {
                return Err(format!("{name} · sprite ou durée invalide · {f}"));
            }
        }
    }
    Ok(())
}
pub fn frame(clip: &Value, at: usize) -> Option<&str> {
    clip["frames"][position(clip, at)?][0].as_str()
}
/// Length of a clip in 60 Hz frames.
pub fn total(clip: &Value) -> usize {
    clip["frames"].as_array().map_or(0, |frames| {
        frames
            .iter()
            .map(|f| f[1].as_u64().unwrap_or(0).min(3600) as usize)
            .sum()
    })
}
/// Index of the image shown at frame `at`, following the ROM's loop rule.
pub fn position(clip: &Value, at: usize) -> Option<usize> {
    let frames = clip["frames"].as_array()?;
    let total = total(clip);
    if total == 0 {
        return None;
    }
    let mut index = if clip["loop"] == true {
        at % total
    } else {
        at.min(total - 1)
    };
    for (i, f) in frames.iter().enumerate() {
        let time = f[1].as_u64()? as usize;
        if index < time {
            return Some(i);
        }
        index -= time;
    }
    None
}
/// First 60 Hz frame of image `index`.
pub fn start(clip: &Value, index: usize) -> usize {
    clip["frames"].as_array().map_or(0, |frames| {
        frames
            .iter()
            .take(index)
            .map(|f| f[1].as_u64().unwrap_or(0) as usize)
            .sum()
    })
}
pub enum Edit {
    Reverse,
    PingPong,
    Uniform(u32),
    Move(usize, usize),
    Duplicate(usize),
    Remove(usize),
    Duration(usize, u32),
    Insert(usize, String, u32),
    Asset(usize, String),
}
/// Apply one timeline edit. Returns the image to select afterwards.
pub fn apply(clip: &mut Value, edit: Edit) -> Result<usize, String> {
    let frames = clip["frames"].as_array_mut().ok_or("Séquence absente")?;
    let len = frames.len();
    let check = |i: usize| (i < len).then_some(()).ok_or("Image absente");
    match edit {
        Edit::Reverse => {
            frames.reverse();
            Ok(0)
        }
        Edit::PingPong => {
            if !(3..=9).contains(&len) {
                return Err("Aller-retour · choisir entre 3 et 9 images pour tenir en 16 images".into());
            }
            for i in (1..len - 1).rev() {
                frames.push(frames[i].clone());
            }
            Ok(0)
        }
        Edit::Uniform(d) => {
            if !(1..=3600).contains(&d) {
                return Err("Durée attendue de 1 à 3600 trames".into());
            }
            for f in frames {
                f[1] = d.into();
            }
            Ok(0)
        }
        Edit::Move(from, to) => {
            check(from)?;
            let to = to.min(len - 1);
            let f = frames.remove(from);
            frames.insert(to, f);
            Ok(to)
        }
        Edit::Duplicate(i) => {
            check(i)?;
            if len >= 16 {
                return Err("Limite de 16 images".into());
            }
            let f = frames[i].clone();
            frames.insert(i + 1, f);
            Ok(i + 1)
        }
        Edit::Remove(i) => {
            check(i)?;
            if len == 1 {
                return Err("Une animation garde au moins une image".into());
            }
            frames.remove(i);
            Ok(i.min(len - 2))
        }
        Edit::Duration(i, d) => {
            check(i)?;
            if !(1..=3600).contains(&d) {
                return Err("Durée attendue de 1 à 3600 images".into());
            }
            frames[i][1] = d.into();
            Ok(i)
        }
        Edit::Insert(i, asset, d) => {
            if len >= 16 {
                return Err("Limite de 16 images".into());
            }
            let i = i.min(len);
            frames.insert(i, json!([asset, d.clamp(1, 3600)]));
            Ok(i)
        }
        Edit::Asset(i, asset) => {
            check(i)?;
            frames[i][0] = asset.into();
            Ok(i)
        }
    }
}
pub fn emit(n: &str, v: &Value, init: &mut String, render: &mut String) {
    let anim = &v["animation"];
    let clips = anim["clips"].as_object().unwrap();
    let default = clips.keys().position(|k| k == text(anim, "default")).unwrap();
    *init += &format!("int clip_{n}={default}, time_{n}=0;\n");
    *render += &format!("switch(clip_{n}){{\n");
    for (i, c) in clips.values().enumerate() {
        *render += &format!("case {i}:switch(time_{n}){{");
        let mut time = 0;
        for f in c["frames"].as_array().unwrap() {
            let name = f[0].as_str().unwrap();
            *render += &format!("case {time}:spr_{n}.set_item(bn::sprite_items::{name});break;");
            time += f[1].as_u64().unwrap();
        }
        *render += &format!("default:break;}}if(n_{n}.running && ++time_{n}>={time}){{");
        if c["loop"] == true {
            *render += &format!("time_{n}=0;")
        } else {
            *render += &format!("time_{n}={};n_{n}.running=false;", time - 1);
        }
        *render += "}break;\n";
    }
    *render += "default:break;}\n";
}
#[test]
fn edits() {
    let mut c = json!({"frames":[["a",3],["b",2],["c",1]],"loop":true});
    assert_eq!(apply(&mut c, Edit::Move(0, 2)), Ok(2));
    assert_eq!(c["frames"], json!([["b", 2], ["c", 1], ["a", 3]]));
    assert_eq!(apply(&mut c, Edit::Duplicate(1)), Ok(2));
    assert_eq!(apply(&mut c, Edit::Duration(2, 7)), Ok(2));
    assert_eq!(c["frames"][2], json!(["c", 7]));
    assert_eq!(start(&c, 2), 3);
    assert_eq!(position(&c, 3), Some(2));
    assert_eq!(apply(&mut c, Edit::Remove(3)), Ok(2));
    assert!(apply(&mut c, Edit::Duration(0, 0)).is_err());
    assert!(apply(&mut c, Edit::Move(9, 0)).is_err());
    let mut one = json!({"frames":[["a",1]],"loop":false});
    assert!(apply(&mut one, Edit::Remove(0)).is_err());
    for _ in 0..15 {
        apply(&mut one, Edit::Duplicate(0)).unwrap();
    }
    assert!(apply(&mut one, Edit::Duplicate(0)).is_err());
    assert_eq!(total(&one), 16);
}
#[test]
fn timeline() {
    let p: Value = serde_json::from_str(include_str!("../../templates/sommet.json")).unwrap();
    let mut c = parse(&p, "robot:3 pas:2", true).unwrap();
    assert_eq!(frame(&c, 2), Some("robot"));
    assert_eq!(frame(&c, 3), Some("pas"));
    assert_eq!(frame(&c, 5), Some("robot"));
    c["loop"] = false.into();
    assert_eq!(frame(&c, 200), Some("pas"));
    assert!(parse(&p, "robot:0", true).is_err());
    assert!(parse(&p, "missing:4", true).is_err());
    let cpp = crate::scene::code(&p).unwrap();
    assert!(cpp.contains("clip_Hero") && cpp.contains("time_Hero"));
}

pub fn compose(
    project: &Value,
    node: &Value,
    id: &str,
    assets: &[String],
    duration: u32,
    repeat: bool,
) -> Result<Value, String> {
    if !crate::scene::id(id) {
        return Err("Choisir un nom commençant par une lettre ASCII".into());
    }
    if !(1..=16).contains(&assets.len()) {
        return Err("Sélectionner de 1 à 16 images".into());
    }
    let mut next = node.clone();
    if next["type"] == "Sprite2D" {
        next["type"] = "AnimatedSprite2D".into();
    }
    if next["asset"] == "" {
        next["asset"] = assets[0].clone().into();
    }
    let anim = &mut next["animation"];
    if anim.is_null() {
        *anim = json!({"default":id,"clips":{}});
    }
    if !anim["clips"][id].is_null() {
        return Err("Nom d’animation déjà utilisé".into());
    }
    let frames = assets.iter().map(|name| json!([name, duration])).collect::<Vec<_>>();
    anim["clips"][id] = json!({"frames":frames,"loop":repeat});
    validate(project, &next)?;
    crate::sprites::check_node(project, id, &next)?;
    Ok(next)
}
#[test]
fn compose_clip() {
    let p: Value = serde_json::from_str(include_str!("../../templates/relais.json")).unwrap();
    let node = crate::scene::node("Sprite2D", "World");
    let list = vec!["robot".into(), "pas".into(), "robot".into()];
    let mut v = compose(&p, &node, "marche", &list, 6, true).unwrap();
    assert_eq!(v["type"], "AnimatedSprite2D");
    assert_eq!(v["asset"], "robot");
    assert!(compose(&p, &v, "marche", &list, 6, true).is_err());
    let clip = &mut v["animation"]["clips"]["marche"];
    apply(clip, Edit::PingPong).unwrap();
    assert_eq!(total(clip), 24);
    apply(clip, Edit::Reverse).unwrap();
    assert_eq!(frame(clip, 0), Some("pas"));
    apply(clip, Edit::Uniform(3)).unwrap();
    assert_eq!(total(clip), 12);
    let mut long = json!({"frames":vec![json!(["robot",1]);10]});
    let before = long.clone();
    assert!(apply(&mut long, Edit::PingPong).is_err());
    assert_eq!(long, before);
}
