use super::*;
/// Note d’une proposition pour un texte tapé, ou None si elle ne correspond
/// pas. Début exact d’abord, puis lettres dans l’ordre dont la première
/// commence un mot. Après un `.`, la partie qui précède doit être identique.
pub fn score(candidate: &str, query: &str) -> Option<i32> {
    if candidate == query {
        return None;
    }
    let (candidate, query) = match query.rsplit_once('.') {
        Some((base, rest)) => (candidate.strip_prefix(&format!("{base}."))?, rest),
        None => (candidate, query),
    };
    if query.is_empty() {
        return Some(500 - candidate.chars().count() as i32);
    }
    let c: Vec<char> = candidate.chars().collect();
    let lower: Vec<char> = candidate.to_lowercase().chars().collect();
    let q: Vec<char> = query.to_lowercase().chars().collect();
    if lower.len() == c.len() && lower.starts_with(&q) {
        let exact = if candidate.starts_with(query) { 50 } else { 0 };
        return Some(1000 + exact - c.len() as i32);
    }
    if lower.len() != c.len() {
        return None;
    }
    let mut at = 0;
    let mut total = 0;
    let mut last: Option<usize> = None;
    for (n, want) in q.iter().enumerate() {
        let found = (at..c.len())
            .find(|&i| lower[i] == *want && (n > 0 || boundary(i.checked_sub(1).map(|j| c[j]), c[i])))?;
        if boundary(found.checked_sub(1).map(|j| c[j]), c[found]) {
            total += 10;
        }
        if last.is_some_and(|l| l + 1 == found) {
            total += 5;
        }
        total -= (found - at) as i32;
        last = Some(found);
        at = found + 1;
    }
    Some(total.clamp(-400, 400))
}
/// Ce qu’insère une proposition, et la partie à sélectionner ensuite
/// (début, fin en caractères dans le texte inséré).
pub fn expand(text: &str) -> (String, (usize, usize)) {
    let n = text.chars().count();
    if text.ends_with('(') {
        return (format!("{text})"), (n, n));
    }
    if let Some(i) = text.find("range(3)") {
        let at = text[..i].chars().count() + 6;
        return (text.to_owned(), (at, at + 1));
    }
    if let Some(i) = text.find(".emit(") {
        let open = text[..i].chars().count() + 6;
        if text.ends_with(')') && open < n - 1 {
            return (text.to_owned(), (open, n - 1));
        }
    }
    (text.to_owned(), (n, n))
}
/// Paramètres et variables de boucle de la fonction qui contient la ligne `row`.
pub fn locals(src: &str, row: usize) -> Vec<String> {
    let mut found = vec![];
    for line in src.lines().take(row + 1).collect::<Vec<_>>().into_iter().rev() {
        let code = line.split('#').next().unwrap_or("");
        let t = code.trim_start();
        if let Some(v) = t.strip_prefix("for ").and_then(|r| r.split_once(" in ")) {
            found.push(v.0.trim().to_owned());
        }
        if let Some(params) = t
            .strip_prefix("func ")
            .and_then(|r| r.split_once('('))
            .and_then(|(_, r)| r.split_once(')'))
        {
            for p in params.0.split(',') {
                let name = p.split(':').next().unwrap_or("").trim();
                if scene::id(name) {
                    found.push(name.to_owned());
                }
            }
            break;
        }
        if !t.is_empty() && !line.starts_with(' ') {
            break;
        }
    }
    found
}
/// Chaîne ouverte avant le curseur : (appel qui la reçoit, texte déjà tapé).
pub fn string_context(line: &str) -> Option<(String, String)> {
    if line.matches('"').count() % 2 == 0 {
        return None;
    }
    let (before, typed) = line.rsplit_once('"')?;
    let call = before.trim_end().strip_suffix('(')?.trim_end();
    let call = call
        .rsplit(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '$' | '.' | '/')))
        .next()
        .unwrap_or("");
    Some((call.to_owned(), typed.to_owned()))
}
/// Scènes, touches ou animations proposées dans une chaîne.
pub(super) fn quoted(p: &Value, script: &str, call: &str) -> Vec<Item> {
    let item = |text: &str, kind| Item {
        text: text.to_owned(),
        kind,
    };
    if call.ends_with("change_scene") || call.ends_with("fade_to_scene") {
        return p["scene"]
            .as_object()
            .map(|s| s.keys().map(|k| item(k, "scène")).collect())
            .unwrap_or_default();
    }
    if call.starts_with("Input.") {
        let actions = p["actions"].as_object().into_iter().flat_map(|a| a.keys());
        return actions
            .map(|k| item(k, "action"))
            .chain(crate::project::KEYS.iter().map(|k| item(k, "touche")))
            .collect();
    }
    if let Some(node) = call.strip_suffix(".play").and_then(|b| b.strip_prefix('$')) {
        let node = node.rsplit('/').next().unwrap_or(node);
        let mut clips = vec![];
        for nodes in p["scene"].as_object().into_iter().flat_map(|s| s.values()) {
            let Some(map) = nodes.as_object() else {
                continue;
            };
            if !map.values().any(|v| v["script"] == script) {
                continue;
            }
            if let Some(c) = map.get(node).and_then(|v| v["animation"]["clips"].as_object()) {
                clips.extend(c.keys().map(|k| item(k, "animation")));
            }
        }
        clips.sort_by(|a, b| a.text.cmp(&b.text));
        clips.dedup();
        return clips;
    }
    vec![]
}
