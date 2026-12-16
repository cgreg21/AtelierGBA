//! Transformations de texte de l’éditeur GBS, sans GTK.

/// Sens de recherche depuis une position.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Seek {
    /// Première occurrence à partir de la position, pendant la saisie.
    Here,
    Next,
    Previous,
}

const STEP: usize = 4;

pub(crate) fn indent_of(line: &str) -> usize {
    line.chars().take_while(|c| *c == ' ').count()
}

/// Commente les lignes avec `# `, ou les décommente si elles le sont toutes.
pub(crate) fn toggle_comment(lines: &str) -> String {
    let rows: Vec<&str> = lines.split('\n').collect();
    let filled: Vec<&&str> = rows.iter().filter(|l| !l.trim().is_empty()).collect();
    if filled.is_empty() {
        return lines.to_owned();
    }
    let commented = filled.iter().all(|l| l.trim_start().starts_with('#'));
    let margin = filled.iter().map(|l| indent_of(l)).min().unwrap_or(0);
    rows.iter()
        .map(|l| {
            if l.trim().is_empty() {
                return l.to_string();
            }
            if commented {
                let at = indent_of(l);
                let rest = &l[at + 1..];
                format!("{}{}", &l[..at], rest.strip_prefix(' ').unwrap_or(rest))
            } else {
                format!("{}# {}", &l[..margin], &l[margin..])
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Indentation de la ligne suivante après Entrée : un niveau de plus après
/// `:`, un de moins après une instruction qui termine un bloc.
pub(crate) fn enter_indent(before: &str) -> usize {
    let current = indent_of(before);
    let code = before.split('#').next().unwrap_or("").trim();
    if code.ends_with(':') {
        current + STEP
    } else if code == "pass" || code == "return" || code.starts_with("return ") {
        current.saturating_sub(STEP)
    } else {
        current
    }
}

/// Caractère fermant associé à un caractère ouvrant.
pub(crate) fn closing(c: char) -> Option<char> {
    match c {
        '(' => Some(')'),
        '[' => Some(']'),
        '"' => Some('"'),
        _ => None,
    }
}

/// Fermer automatiquement seulement devant une fin de ligne, une espace ou
/// un caractère fermant, pour ne pas gêner la saisie au milieu d’un mot.
pub(crate) fn autoclose_before(next: Option<char>) -> bool {
    matches!(next, None | Some(' ' | ')' | ']' | ',' | ':' | '\n'))
}

/// Positions (en caractères) de `query` dans `text`, sans tenir compte de la casse.
pub(crate) fn occurrences(text: &str, query: &str) -> Vec<usize> {
    let hay: Vec<char> = text.chars().collect();
    let needle: Vec<char> = query.chars().collect();
    if needle.is_empty() || needle.len() > hay.len() {
        return vec![];
    }
    let same = |a: &char, b: &char| a == b || a.to_lowercase().eq(b.to_lowercase());
    (0..=hay.len() - needle.len())
        .filter(|&i| hay[i..i + needle.len()].iter().zip(&needle).all(|(a, b)| same(a, b)))
        .collect()
}

/// Occurrence choisie depuis `from`, en revenant au début ou à la fin.
pub(crate) fn pick(found: &[usize], from: usize, seek: Seek) -> Option<usize> {
    let wrap_first = found.first().copied();
    let wrap_last = found.last().copied();
    match seek {
        Seek::Here => found.iter().copied().find(|&f| f >= from).or(wrap_first),
        Seek::Next => found.iter().copied().find(|&f| f > from).or(wrap_first),
        Seek::Previous => found.iter().rev().copied().find(|&f| f < from).or(wrap_last),
    }
}

/// `:12` dans la barre de recherche : aller à la ligne 12.
pub(crate) fn goto_line(query: &str) -> Option<i32> {
    query
        .trim()
        .strip_prefix(':')?
        .trim()
        .parse::<i32>()
        .ok()
        .filter(|n| *n >= 1)
}
