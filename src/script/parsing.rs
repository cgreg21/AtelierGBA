use super::*;
pub(super) fn fallback(ret: Option<Ty>) -> &'static str {
    match ret {
        Some(Num) => "return bn::fixed(0);",
        Some(Bool) => "return false;",
        Some(Str) => "return atelier_text();",
        Some(NodeRef) => "return atelier_none();",
        Some(Vec2) => "return atelier_vec{};",
        _ => "return;",
    }
}
pub(super) fn cpp_type(t: Ty) -> &'static str {
    match t {
        Num => "bn::fixed",
        Bool => "bool",
        Str => "atelier_text",
        NodeRef => "Node*",
        Vec2 => "atelier_vec",
        NumArr | BoolArr | NodeArr | VecArr | StrArr => "auto&",
    }
}
/// Texte entre guillemets utilisable comme chaîne : ASCII imprimable, 40 caractères au plus.
pub(super) fn text_literal(s: &str) -> Option<&str> {
    let q = s.trim().strip_prefix('"')?.strip_suffix('"')?;
    (q.len() <= 40 && q.bytes().all(|c| (0x20..0x7f).contains(&c) && c != b'"' && c != b'\\')).then_some(q)
}
/// `Array[int]` → Some(Some(Num)) ; `Array[truc]` → Some(None).
pub(super) fn list_annotation(t: &str) -> Option<Option<Ty>> {
    let inner = t.strip_prefix("Array[")?.strip_suffix(']')?;
    Some(match inner.trim() {
        "int" | "float" => Some(Num),
        "bool" => Some(Bool),
        "String" => Some(Str),
        "Vector2" => Some(Vec2),
        t if node_type(t) => Some(NodeRef),
        _ => None,
    })
}
/// Le projet change le texte de ses Labels depuis un script.
pub fn uses_text(p: &Value) -> bool {
    p["script"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.values())
        .any(|s| s.as_str().is_some_and(|s| s.contains(".text")))
}
/// `name(args)` where the opening parenthesis matches the final one.
pub(super) fn invocation(s: &str) -> Option<(&str, &str)> {
    let (name, rest) = s.split_once('(')?;
    let inner = rest.strip_suffix(')')?;
    let receiver =
        name.len() > 4 && name.starts_with("_on_") && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_');
    ((id(name) || receiver) && balanced(inner)).then_some((name, inner))
}
/// `name[index]` where the opening bracket matches the final one.
pub(super) fn subscript(s: &str) -> Option<(&str, &str)> {
    let (name, rest) = s.split_once('[')?;
    let inner = rest.strip_suffix(']')?;
    (id(name.trim()) && balanced(inner)).then_some((name.trim(), inner))
}
/// Parentheses and brackets never close more than they open, outside strings.
pub(super) fn balanced(s: &str) -> bool {
    let mut depth = 0i32;
    let mut quoted = false;
    for c in s.chars() {
        match c {
            '"' => quoted = !quoted,
            '(' | '[' if !quoted => depth += 1,
            ')' | ']' if !quoted => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            _ => (),
        }
    }
    depth == 0 && !quoted
}
/// Splits on commas outside parentheses, brackets and strings.
pub(super) fn split_list(list: &str) -> Option<Vec<&str>> {
    if list.trim().is_empty() {
        return Some(vec![]);
    }
    let mut out = vec![];
    let (mut depth, mut quoted, mut start) = (0i32, false, 0);
    for (i, c) in list.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '(' | '[' if !quoted => depth += 1,
            ')' | ']' if !quoted => depth -= 1,
            ',' if !quoted && depth == 0 => {
                out.push(list[start..i].trim());
                start = i + 1;
            }
            _ => (),
        }
    }
    out.push(list[start..].trim());
    out.iter().all(|v| !v.is_empty()).then_some(out)
}
/// `[a, b, c]` or `[a] * n`: the expressions of each element.
pub(super) fn array_items(s: &str) -> Option<Result<Vec<&str>, String>> {
    let s = s.trim();
    if !s.starts_with('[') {
        return None;
    }
    let (list, count) = match s.rsplit_once('*') {
        Some((list, count)) if list.trim_end().ends_with(']') => (list.trim(), Some(count.trim())),
        _ => (s, None),
    };
    Some((|| {
        let inner = list
            .strip_prefix('[')
            .and_then(|l| l.strip_suffix(']'))
            .filter(|l| balanced(l))
            .ok_or("tableau attendu · [0, 0, 0] ou [0] * 8")?;
        let items = split_list(inner).ok_or("élément vide dans le tableau")?;
        let items = match count {
            None => items,
            Some(count) => {
                let n = count
                    .parse::<usize>()
                    .ok()
                    .filter(|n| (1..=MAX_ARRAY).contains(n))
                    .ok_or(format!("répétition attendue : un entier de 1 à {MAX_ARRAY}"))?;
                if items.len() != 1 {
                    return Err("la répétition attend un seul élément · [0] * 8".into());
                }
                vec![items[0]; n]
            }
        };
        if !(1..=MAX_ARRAY).contains(&items.len()) {
            return Err(format!("un tableau contient de 1 à {MAX_ARRAY} éléments"));
        }
        Ok(items)
    })())
}
/// Termine la fonction en cours : type de retour, garde de profondeur si elle est
/// récursive, puis enregistrement de sa signature.
pub(super) fn finish_function(ctx: &mut Context, helper: &mut String, header: &str) -> Result<(), String> {
    let Some((name, mut f)) = ctx.current.take() else {
        return Ok(());
    };
    let found = ctx.ret.take().flatten();
    if f.ret.is_some() && found.is_some() && f.ret != found {
        return Err(format!("{name} · le type renvoyé ne correspond pas à l’annotation ->"));
    }
    let ret = found.or(f.ret);
    if ctx.recursion.replace(false) {
        let owner = ctx.owner;
        let fallback = fallback(ret);
        let open = header
            .replacen("=[&](", "=[&](auto& self_fn,", 1)
            .replace("self_fn,)", "self_fn)");
        let patched = format!(
            "int depth_{owner}_{name}=0;\n{open}atelier_depth guard(depth_{owner}_{name});if(depth_{owner}_{name}>{MAX_DEPTH}){fallback}\n"
        );
        *helper = helper.replacen(header, &patched, 1);
        f.recursive = true;
    }
    close_function(helper, ret);
    f.ret = ret;
    ctx.functions.insert(name, f);
    Ok(())
}
/// Closes the function being compiled, now that its return type is known.
pub(super) fn close_function(helper: &mut String, ret: Option<Ty>) {
    let (sig, fallback) = match ret {
        Some(Num) => ("->bn::fixed", "return bn::fixed(0);\n"),
        Some(Bool) => ("->bool", "return false;\n"),
        Some(Str) => ("->atelier_text", "return atelier_text();\n"),
        Some(NodeRef) => ("->Node*", "return atelier_none();\n"),
        Some(Vec2) => ("->atelier_vec", "return atelier_vec{};\n"),
        _ => ("", ""),
    };
    *helper = helper.replacen(RET, sig, 1);
    *helper += fallback;
    *helper += "};\n";
}
