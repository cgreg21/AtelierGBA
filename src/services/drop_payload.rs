//! Charge utile du glisser-déposer des nœuds, sans interface.

/// Contenu glissé depuis le panneau : `genre:nom`, par exemple `scene:victoire`.
pub(crate) fn payload(kind: &str, name: &str) -> String {
    format!("atelier:{kind}:{name}")
}

pub(crate) fn parse(s: &str) -> Option<(&str, &str)> {
    s.strip_prefix("atelier:")?.split_once(':')
}
