//! Moteur de jeu d’un projet. Le champ `moteur` est facultatif : sans lui, le
//! projet cible la GBA, comme avant. Seul `gba` est reconnu pour l’instant.
use serde_json::Value;
use std::io;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moteur {
    Gba,
    Gb,
}

impl Moteur {
    pub fn nom(self) -> &'static str {
        match self {
            Moteur::Gba => "gba",
            Moteur::Gb => "gb",
        }
    }

    /// Moteur déclaré par `p`. Champ absent ou `null` : GBA.
    pub fn lire(p: &Value) -> Result<Moteur, String> {
        match p.get("moteur") {
            None | Some(Value::Null) => Ok(Moteur::Gba),
            Some(Value::String(s)) if s == Moteur::Gba.nom() => Ok(Moteur::Gba),
            Some(Value::String(s)) if s == Moteur::Gb.nom() => Ok(Moteur::Gb),
            Some(Value::String(s)) => Err(format!("Moteur inconnu : {s}")),
            Some(_) => Err("Moteur invalide · un texte est attendu".into()),
        }
    }

    /// Code principal du projet pour ce moteur. `debug` active le mode diagnostic.
    pub fn code(self, p: &Value, debug: bool) -> Result<String, String> {
        match self {
            Moteur::Gba => super::gba::code(p, debug),
            Moteur::Gb => super::gb::code(p),
        }
    }

    /// Écrit dans `dir` le Makefile, le code `cpp` et les ressources du projet.
    pub fn ecrire(self, p: &Value, dir: &str, cpp: &str) -> io::Result<()> {
        match self {
            Moteur::Gba => super::gba::ecrire(p, dir, cpp),
            Moteur::Gb => Err(io::Error::other("Compilation Game Boy pas encore branchée")),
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
