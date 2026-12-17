use crate::project::{valid, GROUPS};
use serde_json::Value;
use std::collections::HashSet;

pub const FORMAT: u64 = 4;

pub fn validate(p: &Value) -> Result<(), String> {
    if p["format"] != FORMAT {
        return Err(format!("Format de projet incompatible · format {FORMAT} requis"));
    }
    crate::project::moteur::Moteur::lire(p)?;
    if let Some(sets) = p.get("tilesets") {
        for set in sets.as_object().ok_or("Tilesets invalides")?.values() {
            crate::tileset::validate(p, set)?;
        }
    }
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
            } else if k == "musique" && crate::services::score::read(v).is_some() {
                true
            } else if k == "musique" && crate::module::is_song(v) {
                crate::module::check_value(v)
            } else if k == "musique" && v.is_object() {
                crate::tracker::valid_song(v)
            } else if k == "musique" {
                false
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

#[test]
fn rejects_missing_and_foreign_versions() {
    let mut p: Value = serde_json::from_str(include_str!("../../templates/relais.json")).unwrap();
    validate(&p).unwrap();
    for version in [Value::Null, 3.into(), 5.into()] {
        p["format"] = version;
        assert!(validate(&p).is_err());
    }
}
