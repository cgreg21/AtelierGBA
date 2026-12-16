//! Filtre de la palette de commandes, sans GTK.

pub(crate) fn matches_query(text: &str, query: &str) -> bool {
    let key = text.to_lowercase();
    query.split_whitespace().all(|word| key.contains(&word.to_lowercase()))
}
