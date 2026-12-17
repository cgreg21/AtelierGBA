//! Moteur de jeu d’un projet. Le champ `moteur` est facultatif : sans lui, le
//! projet cible la GBA, comme avant. Seul `gba` est reconnu pour l’instant.
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moteur {
    Gba,
}

impl Moteur {
    pub fn nom(self) -> &'static str {
        match self {
            Moteur::Gba => "gba",
        }
    }

    /// Moteur déclaré par `p`. Champ absent ou `null` : GBA.
    pub fn lire(p: &Value) -> Result<Moteur, String> {
        match p.get("moteur") {
            None | Some(Value::Null) => Ok(Moteur::Gba),
            Some(Value::String(s)) if s == Moteur::Gba.nom() => Ok(Moteur::Gba),
            Some(Value::String(s)) => Err(format!("Moteur inconnu : {s}")),
            Some(_) => Err("Moteur invalide · un texte est attendu".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn absent_ou_gba() {
        assert_eq!(Moteur::lire(&json!({})), Ok(Moteur::Gba));
        assert_eq!(Moteur::lire(&json!({"moteur": null})), Ok(Moteur::Gba));
        assert_eq!(Moteur::lire(&json!({"moteur": "gba"})), Ok(Moteur::Gba));
    }

    #[test]
    fn refuse_les_autres_valeurs() {
        assert!(Moteur::lire(&json!({"moteur": "snes"})).unwrap_err().contains("snes"));
        assert!(Moteur::lire(&json!({"moteur": "GBA"})).is_err());
        assert!(Moteur::lire(&json!({"moteur": 4})).is_err());
    }
}
