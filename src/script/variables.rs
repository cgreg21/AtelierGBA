use super::*;
/// `a, b: bool` · parameters of a custom function, numbers unless annotated.
pub(super) fn typed_parameters(list: &str) -> Option<Vec<(&str, Option<Ty>, Option<&str>)>> {
    let mut names = vec![];
    let mut types = vec![];
    let mut defaults = vec![];
    for item in split_list(list)? {
        // `n: int = 1`, `n := 1` ou `n = 1` : valeur par défaut.
        let (item, default) = match item.split_once('=') {
            Some((head, d)) => (head.trim().trim_end_matches(':').trim(), Some(d.trim())),
            None => (item, None),
        };
        if default.is_none() && defaults.iter().any(Option::is_some) {
            return None;
        }
        let (name, ty) = match item.split_once(':') {
            None => (item, None),
            Some((name, ty)) => (
                name.trim(),
                Some(match ty.trim() {
                    "bool" => Bool,
                    "int" | "float" => Num,
                    "String" => Str,
                    "Vector2" => Vec2,
                    t if node_type(t) => NodeRef,
                    t => arr_of(list_annotation(t)??)?,
                }),
            ),
        };
        names.push(name);
        types.push(ty);
        defaults.push(default);
    }
    let valid = names.len() <= 4
        && names.iter().enumerate().all(|(i, a)| {
            id(a)
                && !names[..i].contains(a)
                && !matches!(*a, "true" | "false" | "self" | "delta" | "x" | "y" | "visible")
        });
    valid.then(|| {
        names
            .into_iter()
            .zip(types)
            .zip(defaults)
            .map(|((n, t), d)| (n, t, d))
            .collect()
    })
}
pub(super) fn slot_index(raw: &str) -> Option<usize> {
    raw.trim().parse::<usize>().ok().filter(|n| *n < SAVE_SLOTS)
}
pub(super) fn save_index(raw: &str) -> Option<usize> {
    raw.trim().parse::<usize>().ok().filter(|n| *n < 32)
}
/// `@save(3) var cle = false` → (« 3 », « cle = false »).
pub(super) fn save_decl(code: &str) -> Option<(&str, &str)> {
    code.strip_prefix("@save(")?.split_once(") var ")
}
/// Ce qui suit `var` dans une déclaration simple, exportée ou persistante.
pub fn var_body(code: &str) -> Option<&str> {
    code.strip_prefix("var ")
        .or_else(|| code.strip_prefix("@export var "))
        .or_else(|| code.strip_prefix("@onready var "))
        .or_else(|| save_decl(code).map(|(_, rest)| rest))
}
/// Données persistantes déclarées dans tout le projet par `@save(N) var nom = 0`
/// ou `= false` : case → (nom, booléen). Plusieurs scripts peuvent partager une
/// case sous le même nom et le même type, jamais sous deux noms.
pub fn saved(p: &Value) -> Result<BTreeMap<usize, (String, bool)>, String> {
    let mut slots: BTreeMap<usize, (String, bool)> = BTreeMap::new();
    for (script, src) in p["script"].as_object().into_iter().flatten() {
        for (i, line) in src.as_str().unwrap_or("").lines().enumerate() {
            let code = line.split('#').next().unwrap_or("").trim_end();
            let Some((slot, rest)) = save_decl(code) else {
                continue;
            };
            let at = format!("{script}.gbs · ligne {}", i + 1);
            let slot = save_index(slot).ok_or(format!("{at} · @save attend une case de 0 à 31"))?;
            let (name, val) = rest
                .split_once('=')
                .ok_or(format!("{at} · exemple : @save(0) var cle = false"))?;
            let name = name.trim();
            let flag = match val.trim() {
                "false" => true,
                "0" => false,
                _ => {
                    return Err(format!(
                        "{at} · @save part de 0 ou false, la valeur d’une case jamais enregistrée"
                    ))
                }
            };
            if let Some((other, _)) = slots.iter().find(|(s, (n, _))| n == name && **s != slot) {
                return Err(format!("{at} · {name} occupe déjà la case {other}"));
            }
            match slots.get(&slot) {
                Some((n, b)) if n != name || *b != flag => {
                    return Err(format!("{at} · case {slot} déjà déclarée pour {n}"))
                }
                _ => {
                    slots.insert(slot, (name.to_owned(), flag));
                }
            }
        }
    }
    Ok(slots)
}
/// Le projet choisit son emplacement de sauvegarde avec `Save.load`.
pub fn uses_slots(p: &Value) -> bool {
    p["script"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.values())
        .any(|s| s.as_str().is_some_and(|s| s.contains("Save.load(")))
}
/// « 3 cases sur 32 · cle 3, balises 0 », ou `None` sans aucune case utilisée.
pub fn save_usage(p: &Value) -> Option<String> {
    let slots = saved(p).ok()?;
    let mut used: std::collections::BTreeSet<usize> = slots.keys().copied().collect();
    for src in p["script"].as_object().into_iter().flatten().map(|(_, s)| s) {
        let src = src.as_str().unwrap_or("");
        for f in ["Save.get(", "Save.set("] {
            for part in src.split(f).skip(1) {
                let raw = part.split([')', ',']).next().unwrap_or("");
                used.extend(save_index(raw));
            }
        }
    }
    if used.is_empty() && !uses_slots(p) {
        return None;
    }
    let names: Vec<String> = slots.iter().map(|(s, (n, _))| format!("{n} {s}")).collect();
    let mut text = format!("{} cases sur 32", used.len());
    if uses_slots(p) {
        text += &format!(" · {SAVE_SLOTS} emplacements");
    }
    if !names.is_empty() {
        text += &format!(" · {}", names.join(", "));
    }
    Some(text)
}
/// Nom et annotation d’une déclaration : `x`, `x: int`, ou `x :` pour `x := 3`.
pub fn var_name(raw: &str) -> (&str, Option<&str>) {
    let raw = raw.trim().trim_end_matches(':').trim_end();
    match raw.split_once(':') {
        Some((n, t)) => (n.trim(), Some(t.trim())),
        None => (raw, None),
    }
}
pub(super) fn annotation(t: &str) -> Option<Ty> {
    match t {
        "int" | "float" => Some(Num),
        "bool" => Some(Bool),
        "String" => Some(Str),
        "Vector2" => Some(Vec2),
        t if node_type(t) => Some(NodeRef),
        _ => None,
    }
}
/// `func f(a: int) -> int:` et `func _process(delta: float) -> void:` ramenés à la
/// forme sans annotation de retour que lit le compilateur.
pub(super) fn plain_func(s: &str) -> Option<String> {
    let body = s.strip_prefix("func ")?.strip_suffix(':')?;
    let close = body.rfind(')')?;
    let tail = body[close + 1..].trim();
    let ret = tail.strip_prefix("->").map(str::trim);
    if !tail.is_empty()
        && !ret.is_some_and(|r| {
            (matches!(r, "int" | "float" | "bool" | "String" | "Vector2" | "void") || node_type(r))
        })
    {
        return None;
    }
    let head = &body[..=close];
    let head = match head {
        "_process(delta: float)" | "_process(_delta)" | "_process(_delta: float)" => "_process(delta)",
        h => h,
    };
    (head != &body[..]).then(|| format!("func {head}:"))
}
/// Première occurrence de `pat` hors parenthèses, crochets et chaînes.
pub(super) fn find_top(s: &str, pat: &str) -> Option<usize> {
    let mut depth = 0;
    let mut quoted = false;
    for (i, c) in s.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '(' | '[' if !quoted => depth += 1,
            ')' | ']' if !quoted => depth -= 1,
            _ => (),
        }
        if !quoted && depth == 0 && s[i..].starts_with(pat) {
            return Some(i);
        }
    }
    None
}
pub(super) fn quoted(s: &str) -> Option<&str> {
    s.trim().strip_prefix('"')?.strip_suffix('"')
}
pub(super) fn call<'a>(s: &'a str, name: &str) -> Option<&'a str> {
    s.strip_prefix(name)?.strip_prefix('(')?.strip_suffix(')')
}
pub(super) fn split_op<'a>(s: &'a str, ops: &[&str]) -> Option<(&'a str, &'a str, &'a str)> {
    let mut depth = 0;
    let mut quoted = false;
    let mut found = None;
    for (i, c) in s.char_indices() {
        if c == '"' {
            quoted = !quoted
        }
        if quoted {
            continue;
        }
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            _ => (),
        }
        if depth != 0 || i == 0 {
            continue;
        }
        for op in ops {
            if s[i..].starts_with(op)
                && !s[..i]
                    .trim_end()
                    .ends_with(['+', '-', '*', '/', '%', '<', '>', '=', '!', '&', '|'])
            {
                found = Some((&s[..i], &s[i..i + op.len()], &s[i + op.len()..]));
                break;
            }
        }
    }
    found
}
