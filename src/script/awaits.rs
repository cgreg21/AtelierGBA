use super::*;
/// Repère les en-têtes `func` du script avant la compilation, pour permettre
/// l’appel d’une fonction définie plus bas.
pub(super) fn later_functions(src: &str) -> HashMap<String, Later> {
    let lines: Vec<&str> = src.lines().collect();
    let mut out = HashMap::new();
    for (i, line) in lines.iter().enumerate() {
        let s = line.trim_end();
        if !s.starts_with("func ") {
            continue;
        }
        let declared = s
            .strip_suffix(':')
            .and_then(|b| b.rsplit_once("->"))
            .map(|(_, r)| match r.trim() {
                "void" => None,
                t => annotation(t),
            });
        let plain = plain_func(s).unwrap_or_else(|| s.to_owned());
        let Some((name, args)) = plain
            .strip_prefix("func ")
            .and_then(|f| f.strip_suffix("):"))
            .and_then(|f| f.split_once('('))
        else {
            continue;
        };
        if !id(name) || name.starts_with('_') {
            continue;
        }
        let valued = lines[i + 1..]
            .iter()
            .take_while(|l| l.trim().is_empty() || l.starts_with(' '))
            .any(|l| l.trim().strip_prefix("return ").is_some_and(|v| !v.trim().is_empty()));
        out.insert(
            name.to_owned(),
            Later {
                args: args.to_owned(),
                declared,
                valued,
            },
        );
    }
    out
}
/// Remplace chaque identifiant de `map` hors des chaînes, sauf après `.` ou `$`.
pub(super) fn rename(line: &str, map: &[(String, String)]) -> String {
    let mut out = String::new();
    let chars: Vec<char> = line.chars().collect();
    let (mut i, mut quoted) = (0, false);
    while i < chars.len() {
        let c = chars[i];
        if c == '"' {
            quoted = !quoted;
        }
        if c == '#' && !quoted {
            out.extend(&chars[i..]);
            break;
        }
        if !quoted && (c.is_ascii_alphabetic() || c == '_') {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            let before = out.trim_end().chars().last();
            match map.iter().find(|(a, _)| *a == word) {
                Some((_, b)) if !matches!(before, Some('.' | '$')) => out += b,
                _ => out += &word,
            }
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}
/// `nom(` comme appel, pas comme fin d’un autre nom ni comme membre.
pub(super) fn calls(line: &str, name: &str) -> bool {
    let pat = format!("{name}(");
    line.match_indices(&pat)
        .any(|(i, _)| !line[..i].ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_' || c == '.'))
}
/// `await` dans une fonction : chaque appel seul sur une ligne de `_ready()` est
/// remplacé par le corps de la fonction, paramètres et locales renommés. Chaque ligne
/// garde son numéro d’origine pour les erreurs et le journal F7.
pub fn inline_awaits(src: &str) -> Result<Vec<(usize, String)>, String> {
    Ok(inline_all(src)?.0)
}
/// Récepteurs `_on_…` qui attendent, directement ou par une fonction mise en ligne.
pub fn waiting_receivers(src: &str) -> std::collections::HashSet<String> {
    inline_all(src).map(|r| r.1).unwrap_or_default()
}
pub(super) fn inline_all(src: &str) -> Result<(Vec<(usize, String)>, std::collections::HashSet<String>), String> {
    let lines: Vec<&str> = src.lines().collect();
    let header = |s: &str| -> Option<(String, String)> {
        let plain = plain_func(s.trim_end()).unwrap_or_else(|| s.trim_end().to_owned());
        let (name, args) = plain.strip_prefix("func ")?.strip_suffix("):")?.split_once('(')?;
        Some((name.to_owned(), args.to_owned()))
    };
    let top = |l: &str| !l.trim().is_empty() && !l.starts_with(' ') && !l.trim_start().starts_with('#');
    // Fonction de chaque ligne de corps, et fonctions qui attendent.
    let mut owner: Vec<Option<String>> = vec![None; lines.len()];
    let mut waiting: HashMap<String, Waiting> = HashMap::new();
    let mut receivers = std::collections::HashSet::new();
    let mut current: Option<(String, String, usize)> = None;
    for (i, l) in lines.iter().enumerate() {
        if top(l) {
            current = l
                .starts_with("func ")
                .then(|| header(l))
                .flatten()
                .map(|(n, a)| (n, a, i));
            if let Some((n, _, _)) = &current {
                owner[i] = Some(n.clone());
            }
            continue;
        }
        let Some((name, args, start)) = &current else { continue };
        owner[i] = Some(name.clone());
        let t = l.trim_start();
        if t.starts_with("await ") && name.starts_with("_on_") {
            receivers.insert(name.clone());
        }
        if t.starts_with("await ") && !name.starts_with('_') {
            waiting.entry(name.clone()).or_insert_with(|| Waiting {
                args: args.clone(),
                body: ((start + 1)..lines.len()).take_while(|&j| !top(lines[j])).collect(),
            });
        }
    }
    for (name, w) in &waiting {
        let start = w.body.first().map_or(0, |b| b - 1);
        if lines[start].contains("->") && !lines[start].contains("-> void") {
            return Err(format!(
                "ligne {} · {name} contient await : elle ne renvoie pas de valeur",
                start + 1
            ));
        }
        for &j in &w.body {
            if lines[j].trim_start().starts_with("return") {
                return Err(format!(
                    "ligne {} · return dans une fonction avec await\n{}",
                    j + 1,
                    lines[j]
                ));
            }
        }
    }
    // Un récepteur qui appelle une fonction avec await attend lui aussi.
    for (i, l) in lines.iter().enumerate() {
        if let Some(n) = owner[i].as_deref().filter(|n| n.starts_with("_on_")) {
            let code = l.split('#').next().unwrap_or("");
            if waiting.keys().any(|w| calls(code, w)) {
                receivers.insert(n.to_owned());
            }
        }
    }
    if waiting.is_empty() && receivers.is_empty() {
        return Ok((
            lines.iter().enumerate().map(|(i, l)| (i, l.to_string())).collect(),
            receivers,
        ));
    }
    // Les locales d’un récepteur qui attend sont déclarées pour toute la scène :
    // préfixées du nom du signal, elles ne croisent pas celles des autres fonctions.
    let mut renames: HashMap<String, Vec<(String, String)>> = HashMap::new();
    for (i, l) in lines.iter().enumerate() {
        let Some(n) = owner[i].as_deref().filter(|n| receivers.contains(*n)) else {
            continue;
        };
        let t = l.trim_start();
        let local = t
            .strip_prefix("var ")
            .map(|v| var_name(v.split('=').next().unwrap_or("")).0)
            .or_else(|| {
                t.strip_prefix("for ")
                    .and_then(|v| v.split_once(" in "))
                    .map(|(v, _)| v.trim())
            });
        if let Some(v) = local {
            let map = renames.entry(n.to_owned()).or_default();
            if !map.iter().any(|(a, _)| a == v) {
                map.push((v.to_owned(), format!("{}_{v}", &n[4..])));
            }
        }
    }
    let mut out = vec![];
    let mut count = 0;
    for (i, l) in lines.iter().enumerate() {
        let inside = owner[i].as_deref();
        if inside.is_some_and(|n| waiting.contains_key(n)) {
            continue;
        }
        let line = match inside.and_then(|n| renames.get(n)) {
            Some(map) if !l.starts_with("func ") => rename(l, map),
            _ => l.to_string(),
        };
        let ready = inside.is_some_and(|n| n == "_ready" || receivers.contains(n));
        expand(&lines, &waiting, i, line, ready, &mut vec![], &mut count, &mut out)?;
    }
    Ok((out, receivers))
}
#[allow(clippy::too_many_arguments)]
pub(super) fn expand(
    lines: &[&str],
    waiting: &HashMap<String, Waiting>,
    i: usize,
    line: String,
    ready: bool,
    stack: &mut Vec<String>,
    count: &mut usize,
    out: &mut Vec<(usize, String)>,
) -> Result<(), String> {
    let err = |msg: String| format!("ligne {} · {msg}\n{}", i + 1, lines[i]);
    let code = line.split('#').next().unwrap_or("").trim_end();
    let Some(name) = waiting.keys().find(|n| calls(code, n)) else {
        out.push((i, line));
        return Ok(());
    };
    let w = &waiting[name];
    let args = code
        .strip_prefix("    ")
        .and_then(|c| call(c, name))
        .filter(|_| ready && !code[4..].starts_with(' '));
    let Some(args) = args else {
        return Err(err(format!("{name} contient await : l’appeler seule sur une ligne, au premier niveau de _ready() ou d’un récepteur de signal")));
    };
    if stack.contains(name) {
        return Err(err(format!("{name} contient await et ne peut pas s’appeler elle-même")));
    }
    *count += 1;
    let prefix = format!("{name}_{count}_");
    let given = if args.trim().is_empty() {
        vec![]
    } else {
        arguments(args).ok_or_else(|| err("arguments invalides".into()))?
    };
    let params = if w.args.trim().is_empty() {
        vec![]
    } else {
        split_list(&w.args).ok_or_else(|| err("paramètres invalides".into()))?
    };
    if given.len() > params.len() {
        return Err(err(format!("{name} attend {} argument(s)", params.len())));
    }
    let mut map: Vec<(String, String)> = vec![];
    let mut head = vec![];
    for (k, p) in params.iter().enumerate() {
        let (decl, default) = match p.split_once('=') {
            Some((d, v)) => (d.trim_end_matches(':').trim(), Some(v.trim())),
            None => (p.trim(), None),
        };
        let (pname, ann) = var_name(decl);
        let value = given
            .get(k)
            .copied()
            .or(default)
            .ok_or_else(|| err(format!("{name} · argument {pname} absent")))?;
        let ann = ann.map(|a| format!(": {a}")).unwrap_or_default();
        head.push(format!("    var {prefix}{pname}{ann} = {value}"));
        map.push((pname.to_owned(), format!("{prefix}{pname}")));
    }
    for &j in &w.body {
        let t = lines[j].trim_start();
        let local = t
            .strip_prefix("var ")
            .map(|v| var_name(v.split('=').next().unwrap_or("")).0)
            .or_else(|| {
                t.strip_prefix("for ")
                    .and_then(|v| v.split_once(" in "))
                    .map(|(v, _)| v.trim())
            });
        if let Some(v) = local.filter(|v| !map.iter().any(|(a, _)| a == v)) {
            map.push((v.to_owned(), format!("{prefix}{v}")));
        }
    }
    for h in head {
        out.push((i, h));
    }
    stack.push(name.clone());
    for &j in &w.body {
        expand(lines, waiting, j, rename(lines[j], &map), true, stack, count, out)?;
    }
    stack.pop();
    Ok(())
}
