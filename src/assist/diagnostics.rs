use super::*;
/// Compile `name` pour chaque nœud qui le porte, dans chaque scène, exactement
/// comme F4 et la compilation de la ROM.
pub fn diagnose(p: &Value, name: &str) -> Diagnosis {
    let Some(src) = p["script"][name].as_str() else {
        return Diagnosis::Unattached;
    };
    let mut checked = 0;
    for scene in p["scene"].as_object().into_iter().flat_map(|m| m.keys()) {
        let Ok(flat) = crate::instances::expand(p, scene, true) else {
            continue;
        };
        let Some(nodes) = flat.nodes.as_object() else {
            continue;
        };
        for (n, v) in nodes {
            if text(v, "script") != name {
                continue;
            }
            let src = flat.scripts.get(n).map(String::as_str).unwrap_or(src);
            checked += 1;
            if let Err(e) = crate::script::compile(p, &flat.nodes, n, src) {
                let (line, message) = split_error(&e);
                return Diagnosis::Error {
                    line,
                    message,
                    place: format!("{scene}/{n}"),
                };
            }
        }
    }
    if checked == 0 {
        Diagnosis::Unattached
    } else {
        Diagnosis::Valid { nodes: checked }
    }
}
/// `ligne 4 · message\ncode` → (Some(3), "message").
pub(super) fn split_error(e: &str) -> (Option<usize>, String) {
    let first = e.lines().next().unwrap_or(e);
    let parsed = first.strip_prefix("ligne ").and_then(|rest| {
        let (n, msg) = rest.split_once(" · ")?;
        let n = n.trim().parse::<usize>().ok().filter(|n| *n > 0)?;
        Some((n - 1, msg.to_owned()))
    });
    match parsed {
        Some((line, msg)) => (Some(line), msg),
        None => (None, first.to_owned()),
    }
}
pub(super) fn ident_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}
/// Identifiant sous la colonne `col` (en caractères) : (début, fin, mot).
pub fn word_at(line: &str, col: usize) -> Option<(usize, usize, String)> {
    let chars: Vec<char> = line.chars().collect();
    let mut start = col.min(chars.len());
    // Curseur juste après un mot : le prendre aussi.
    if (start == chars.len() || !ident_char(chars[start])) && start > 0 && ident_char(chars[start - 1]) {
        start -= 1;
    }
    if start >= chars.len() || !ident_char(chars[start]) {
        return None;
    }
    while start > 0 && ident_char(chars[start - 1]) {
        start -= 1;
    }
    let mut end = start;
    while end < chars.len() && ident_char(chars[end]) {
        end += 1;
    }
    let word: String = chars[start..end].iter().collect();
    word.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        .then_some((start, end, word))
}
/// Partie de la ligne qui n’est ni un commentaire ni une chaîne : chaque
/// caractère masqué est remplacé par une espace, ce qui garde les colonnes.
pub(super) fn code_only(line: &str) -> Vec<char> {
    let mut quoted = false;
    let mut out = vec![];
    let mut comment = false;
    for c in line.chars() {
        if comment {
            out.push(' ');
            continue;
        }
        match c {
            '"' => {
                quoted = !quoted;
                out.push(' ');
            }
            '#' if !quoted => {
                comment = true;
                out.push(' ');
            }
            _ if quoted => out.push(' '),
            _ => out.push(c),
        }
    }
    out
}
/// Ligne où `word` est défini dans le script : fonction, variable ou signal.
pub fn definition(src: &str, word: &str) -> Option<usize> {
    src.lines().position(|line| {
        let code: String = code_only(line).into_iter().collect();
        let s = code.trim_start();
        let name = s
            .strip_prefix("func ")
            .map(|r| r.split('(').next().unwrap_or(""))
            .or_else(|| crate::script::var_body(s).map(|r| r.split('=').next().unwrap_or("")))
            .or_else(|| s.strip_prefix("signal ").map(|r| r.split('(').next().unwrap_or("")));
        name.is_some_and(|n| n.trim() == word)
    })
}
/// Occurrences de `word` comme identifiant entier, hors commentaires et
/// chaînes : (ligne, début, fin) en caractères. `$Hero` compte pour `Hero`.
pub fn references(src: &str, word: &str) -> Vec<(usize, usize, usize)> {
    let target: Vec<char> = word.chars().collect();
    let mut out = vec![];
    if target.is_empty() {
        return out;
    }
    for (i, line) in src.lines().enumerate() {
        let chars = code_only(line);
        let mut at = 0;
        while at + target.len() <= chars.len() {
            let end = at + target.len();
            if chars[at..end] == target[..]
                && (at == 0 || !ident_char(chars[at - 1]))
                && (end == chars.len() || !ident_char(chars[end]))
            {
                out.push((i, at, end));
                at = end;
            } else {
                at += 1;
            }
        }
    }
    out
}
/// Une ligne peut porter un point d’arrêt si F7 la trace : en-tête d’un
/// récepteur `func _on_…`, émission de signal, changement de scène ou appel à
/// Save. `line` part de 0.
pub fn breakable(src: &str, line: usize) -> bool {
    let Some(text) = src.lines().nth(line) else {
        return false;
    };
    let s = text.split('#').next().unwrap_or("").trim();
    s.starts_with("func _on_") || crate::script::traced(s).is_some()
}
