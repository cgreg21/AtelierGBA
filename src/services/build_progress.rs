//! Estimation et légende de la progression d’une compilation, sans interface.

/// Part estimée d’une compilation d’après la précédente du même type,
/// plafonnée tant qu’elle n’est pas finie.
pub(crate) fn estimate(elapsed: f64, previous: Option<f64>) -> Option<f64> {
    let previous = previous.filter(|p| *p > 0.5)?;
    Some((elapsed / previous).min(0.97))
}

/// Texte sous la barre : durée écoulée et estimation.
pub(crate) fn caption(elapsed: f64, previous: Option<f64>) -> String {
    match estimate(elapsed, previous) {
        Some(f) if elapsed <= previous.unwrap_or(0.) => format!(
            "{:.0} %   ·   {:.0} s sur environ {:.0} s",
            f * 100.,
            elapsed,
            previous.unwrap_or(0.)
        ),
        Some(_) => format!("{elapsed:.0} s   ·   plus long que la dernière fois"),
        None => format!("{elapsed:.0} s   ·   première compilation de ce type, durée inconnue"),
    }
}
