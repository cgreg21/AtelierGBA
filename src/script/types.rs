use super::*;
pub(super) fn is_arr(t: Ty) -> bool {
    matches!(t, NumArr | BoolArr | NodeArr | VecArr | StrArr)
}
pub(super) fn arr_of(t: Ty) -> Option<Ty> {
    match t {
        Num => Some(NumArr),
        Bool => Some(BoolArr),
        NodeRef => Some(NodeArr),
        Vec2 => Some(VecArr),
        Str => Some(StrArr),
        _ => None,
    }
}
pub(super) fn elem_of(t: Ty) -> Ty {
    match t {
        BoolArr => Bool,
        NodeArr => NodeRef,
        VecArr => Vec2,
        StrArr => Str,
        _ => Num,
    }
}
/// Dernier `.` hors parenthèses, crochets et chaînes : `a.b(c.d)` → (a, b(c.d)).
pub(super) fn last_dot(s: &str) -> Option<(&str, &str)> {
    let (mut depth, mut quoted, mut found) = (0i32, false, None);
    for (i, c) in s.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '(' | '[' if !quoted => depth += 1,
            ')' | ']' if !quoted => depth -= 1,
            '.' if !quoted && depth == 0 => found = Some(i),
            _ => (),
        }
    }
    let i = found?;
    let (a, b) = (&s[..i], &s[i + 1..]);
    (!a.is_empty() && !a.bytes().all(|c| c.is_ascii_digit() || c == b'-')).then_some((a, b))
}
/// `Node`, `Node2D` ou un type de nœud d’Atelier : annotation d’une référence.
pub(super) fn node_type(t: &str) -> bool {
    t == "Node" || crate::scene::TYPES.contains(&t)
}
/// `const Balle = preload("balle")`, précédé ou non de `@pool(N)` :
/// (nom, scène, exemplaires). `res://balle.tscn` désigne aussi la scène balle.
pub fn preload_decl(code: &str) -> Option<(&str, &str, Option<usize>)> {
    let (count, rest) = match code.strip_prefix("@pool(") {
        Some(r) => {
            let (n, rest) = r.split_once(')')?;
            (Some(n.trim().parse::<usize>().unwrap_or(0)), rest.trim_start())
        }
        None => (None, code),
    };
    let (name, val) = rest.strip_prefix("const ")?.split_once('=')?;
    let scene = quoted(call(val.trim(), "preload")?)?;
    let scene = scene.strip_prefix("res://").unwrap_or(scene);
    let scene = scene.strip_suffix(".tscn").unwrap_or(scene);
    Some((name.trim(), scene, count))
}
/// Scènes préchargées par un script : (nom, scène, exemplaires).
pub fn preloads(src: &str) -> Vec<(String, String, usize)> {
    src.lines()
        .filter_map(|l| preload_decl(l.split('#').next()?.trim_end()))
        .map(|(n, s, c)| (n.to_owned(), s.to_owned(), c.unwrap_or(POOL)))
        .collect()
}
