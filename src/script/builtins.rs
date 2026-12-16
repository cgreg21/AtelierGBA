use super::*;

impl Context<'_> {
    /// abs, min, max, clamp… : arguments numériques évalués une seule fois.
    pub(super) fn builtin(&self, name: &str, args: &str) -> Option<Expr> {
        let values = if args.trim().is_empty() {
            vec![]
        } else {
            arguments(args)?
        };
        let mut v = vec![];
        for a in &values {
            let (e, Num) = self.expr(a)? else {
                return None;
            };
            v.push(e);
        }
        let body = match (name, v.as_slice()) {
            ("abs", [x]) => format!("bn::fixed a={x};return a<0?-a:a;"),
            ("sign", [x]) => format!("bn::fixed a={x};return bn::fixed(a<0?-1:(a>0?1:0));"),
            ("min", [a, b]) => format!("bn::fixed a={a},b={b};return a<b?a:b;"),
            ("max", [a, b]) => format!("bn::fixed a={a},b={b};return a>b?a:b;"),
            ("clamp", [x, a, b]) => {
                format!("bn::fixed x={x},a={a},b={b};return x<a?a:(x>b?b:x);")
            }
            ("floor", [x]) => format!("return bn::fixed(bn::fixed({x}).floor_integer());"),
            ("ceil", [x]) => format!("return bn::fixed(bn::fixed({x}).ceil_integer());"),
            ("round", [x]) => format!("return bn::fixed(bn::fixed({x}).round_integer());"),
            ("int", [x]) => format!("return bn::fixed(bn::fixed({x}).integer());"),
            ("float", [x]) => return Some((x.clone(), Num)),
            ("lerp", [a, b, t]) => format!("bn::fixed a={a},b={b};return a+(b-a)*bn::fixed({t});"),
            ("randi_range", [a, b]) => format!(
                "int lo=bn::fixed({a}).integer(),hi=bn::fixed({b}).integer();return bn::fixed(hi<lo?lo:lo+atelier_rng.get_int(hi-lo+1));"
            ),
            ("randf", []) => return Some(("atelier_rng.get_fixed(1)".into(), Num)),
            _ => return None,
        };
        Some((format!("([&](){{{body}}}())"), Num))
    }
    /// Tableau visible sous ce nom : objet C++, type des éléments, genre.
    pub(super) fn array(&self, name: &str) -> Option<(String, Ty, Kind)> {
        let name = name.trim();
        let owner = self.owner;
        if let Some((_, _, t)) = self.locals.iter().rev().find(|(_, n, _)| n == name) {
            return is_arr(*t).then(|| (format!("l_{owner}_{name}"), elem_of(*t), Kind::List));
        }
        if let Some((_, t)) = self.params.iter().find(|(n, _)| n == name) {
            return is_arr(*t).then(|| (format!("param_{name}"), elem_of(*t), Kind::Param));
        }
        if let Some((t, _)) = self.arrays.get(name) {
            return Some((format!("v_{owner}_{name}"), *t, Kind::Fixed));
        }
        let t = *self.vars.get(name)?;
        is_arr(t).then(|| (format!("v_{owner}_{name}"), elem_of(t), Kind::List))
    }
    /// `stats["vie"]` ou `stats.vie` : la variable C++ de cette clé.
    pub(super) fn dict_entry(&self, s: &str) -> Option<Expr> {
        let (name, key) = match subscript(s) {
            Some((name, index)) => match text_literal(index) {
                Some(k) => (name, k),
                None => return self.dict_lookup(name, index),
            },
            None => s.split_once('.')?,
        };
        let entries = self.dicts.get(name.trim())?;
        let (_, t) = entries.iter().find(|(k, _)| k == key)?;
        Some((format!("v_{}_{}__{key}", self.owner, name.trim()), *t))
    }
    /// Vector2 : constructeur, constantes, position des nœuds, méthodes, et entrées.
    pub(super) fn vector(&self, s: &str) -> Option<Expr> {
        if let Some(args) = call(s, "Vector2") {
            if args.trim().is_empty() {
                return Some(("atelier_vec{}".into(), Vec2));
            }
            let a = arguments(args)?;
            let [x, y] = a.as_slice() else { return None };
            let ((x, Num), (y, Num)) = (self.expr(x)?, self.expr(y)?) else {
                return None;
            };
            return Some((format!("atelier_vec{{bn::fixed({x}),bn::fixed({y})}}"), Vec2));
        }
        let constant = match s {
            "Vector2.ZERO" => Some("0,0"),
            "Vector2.ONE" => Some("1,1"),
            "Vector2.LEFT" => Some("-1,0"),
            "Vector2.RIGHT" => Some("1,0"),
            "Vector2.UP" => Some("0,-1"),
            "Vector2.DOWN" => Some("0,1"),
            _ => None,
        };
        if let Some(c) = constant {
            let (x, y) = c.split_once(',').unwrap();
            return Some((format!("atelier_vec{{bn::fixed({x}),bn::fixed({y})}}"), Vec2));
        }
        // Les entrées de Godot : un axe de -1 à 1, ou une direction de longueur 1 au plus.
        let keys = |a: &str| -> Option<String> {
            let k = crate::project::action_keys(self.p, quoted(a)?)?;
            Some(format!(
                "int({})",
                k.iter()
                    .map(|k| format!("bn::keypad::{k}_held()"))
                    .collect::<Vec<_>>()
                    .join("||")
            ))
        };
        if let Some(args) = call(s, "Input.get_axis") {
            let a = arguments(args)?;
            let [neg, pos] = a.as_slice() else { return None };
            return Some((format!("bn::fixed({}-{})", keys(pos)?, keys(neg)?), Num));
        }
        if let Some(args) = call(s, "Input.get_vector") {
            let a = arguments(args)?;
            let [l, r, u, d] = a.as_slice() else { return None };
            return Some((
                format!("atelier_dir({}-{},{}-{})", keys(r)?, keys(l)?, keys(d)?, keys(u)?),
                Vec2,
            ));
        }
        // position et global_position : du nœud, d’une référence fixe ou variable.
        let (obj, field) = match s {
            "position" | "global_position" => ("self", s),
            _ => last_dot(s).filter(|(_, f)| matches!(*f, "position" | "global_position"))?,
        };
        if matches!(field, "position" | "global_position") {
            let n = match self.node(obj) {
                Some(n) => format!("n_{n}."),
                None => {
                    let (r, NodeRef) = self.expr(obj)? else { return None };
                    format!("({r})->")
                }
            };
            return Some(if field == "position" {
                (format!("atelier_vec{{{n}x,{n}y}}"), Vec2)
            } else {
                (format!("atelier_vec{{{n}wx(),{n}wy()}}"), Vec2)
            });
        }
        None
    }
    /// `"Score %03d · %s" % [score, nom]` : le format est un texte entre guillemets,
    /// découpé à la compilation. %d, %s, %f, %.2f, %5d, %05d et %%.
    pub(super) fn format(&self, s: &str) -> Option<Expr> {
        let end = s.strip_prefix('"')?.find('"')? + 1;
        let fmt = text_literal(&s[..=end])?;
        let rest = s[end + 1..].trim().strip_prefix('%')?.trim();
        if rest.starts_with('=') {
            return None;
        }
        let values: Vec<&str> = match rest.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
            Some(inner) => arguments(inner)?,
            None => vec![rest],
        };
        let mut values = values.into_iter();
        let mut parts: Vec<String> = vec![];
        let mut plain = String::new();
        let mut chars = fmt.chars().peekable();
        while let Some(c) = chars.next() {
            if c != '%' {
                plain.push(c);
                continue;
            }
            if chars.peek() == Some(&'%') {
                chars.next();
                plain.push('%');
                continue;
            }
            let mut spec = String::new();
            while let Some(&d) = chars.peek() {
                if d.is_ascii_digit() || d == '.' {
                    spec.push(d);
                    chars.next();
                } else {
                    break;
                }
            }
            let kind = chars.next()?;
            if !plain.is_empty() {
                parts.push(format!("atelier_text(\"{plain}\")"));
                plain.clear();
            }
            let (v, t) = self.expr(values.next()?)?;
            let (zero, rest) = match spec.strip_prefix('0') {
                Some(r) if !r.starts_with('.') => (true, r),
                _ => (false, spec.as_str()),
            };
            let (width, decimals) = match rest.split_once('.') {
                Some((w, d)) => (w, Some(d)),
                None => (rest, None),
            };
            let width: u32 = if width.is_empty() {
                0
            } else {
                width.parse().ok().filter(|w| *w <= 20)?
            };
            let text = match (kind, t) {
                ('d', Num) if decimals.is_none() => format!("atelier_fint({v})"),
                ('f', Num) => {
                    let d: u32 = decimals.map_or(Some(6), |d| d.parse().ok())?;
                    format!("atelier_ffix({v},{})", d.min(3))
                }
                ('s', _) if decimals.is_none() => match t {
                    Num => format!("atelier_str({v})"),
                    Bool => format!("atelier_text(({v})?\"true\":\"false\")"),
                    Str => v,
                    Vec2 => format!("atelier_vstr({v})"),
                    _ => return None,
                },
                _ => return None,
            };
            parts.push(if width > 0 {
                format!("atelier_pad({text},{width},{})", if zero { "'0'" } else { "' '" })
            } else {
                text
            });
        }
        if values.next().is_some() {
            return None;
        }
        if !plain.is_empty() || parts.is_empty() {
            parts.push(format!("atelier_text(\"{plain}\")"));
        }
        let mut out = parts.remove(0);
        for p in parts {
            out = format!("atelier_cat({out},{p})");
        }
        Some((out, Str))
    }
    /// Méthodes d’un texte : length, to_upper, substr, begins_with, find, to_int…
    pub(super) fn text_method(&self, s: &str) -> Option<Expr> {
        let (base, method) = last_dot(s)?;
        let (v, Str) = self.expr(base)? else { return None };
        let text = |a: &str| match self.expr(a) {
            Some((w, Str)) => Some(w),
            _ => None,
        };
        let num = |a: &str| match self.expr(a) {
            Some((w, Num)) => Some(w),
            _ => None,
        };
        let simple = match method {
            "length()" => Some((format!("bn::fixed(int(({v}).size()))"), Num)),
            "is_empty()" => Some((format!("({v}).empty()"), Bool)),
            "to_upper()" => Some((format!("atelier_case({v},true)"), Str)),
            "to_lower()" => Some((format!("atelier_case({v},false)"), Str)),
            "strip_edges()" => Some((format!("atelier_strip({v})"), Str)),
            "to_int()" => Some((format!("bn::fixed(atelier_num({v}).integer())"), Num)),
            "to_float()" => Some((format!("atelier_num({v})"), Num)),
            "is_valid_int()" => Some((format!("atelier_isnum({v},false)"), Bool)),
            "is_valid_float()" => Some((format!("atelier_isnum({v},true)"), Bool)),
            _ => None,
        };
        if simple.is_some() {
            return simple;
        }
        let (name, args) = invocation(method)?;
        let a = if args.trim().is_empty() {
            vec![]
        } else {
            arguments(args)?
        };
        Some(match (name, a.as_slice()) {
            ("substr", [from]) => (format!("atelier_sub({v},{},bn::fixed(-1))", num(from)?), Str),
            ("substr", [from, len]) => (format!("atelier_sub({v},{},{})", num(from)?, num(len)?), Str),
            ("left", [n]) => (format!("atelier_sub({v},bn::fixed(0),{})", num(n)?), Str),
            ("right", [n]) => (format!("atelier_right({v},{})", num(n)?), Str),
            ("begins_with", [t]) => (format!("atelier_tfind({v},{},0)", text(t)?) + "==0", Bool),
            ("ends_with", [t]) => (format!("atelier_ends({v},{})", text(t)?), Bool),
            ("contains", [t]) => (format!("(atelier_tfind({v},{},0)>=0)", text(t)?), Bool),
            ("find", [t]) => (format!("bn::fixed(atelier_tfind({v},{},0))", text(t)?), Num),
            ("find", [t, from]) => (
                format!("bn::fixed(atelier_tfind({v},{},({}).integer()))", text(t)?, num(from)?),
                Num,
            ),
            ("count", [t]) => (format!("bn::fixed(atelier_count({v},{}))", text(t)?), Num),
            ("replace", [a, b]) => (format!("atelier_replace({v},{},{})", text(a)?, text(b)?), Str),
            ("repeat", [n]) => (format!("atelier_repeat({v},{})", num(n)?), Str),
            ("join", [list]) => match self.array(list)? {
                (obj, Str, _) => (format!("atelier_join({v},{obj})"), Str),
                _ => return None,
            },
            _ => return None,
        })
    }
    /// Méthodes d’un Vector2 : length, normalized, distance_to…
    pub(super) fn vector_method(&self, s: &str) -> Option<Expr> {
        let (base, method) = last_dot(s)?;
        let (v, Vec2) = self.expr(base)? else { return None };
        let vec = |a: &str| match self.expr(a) {
            Some((w, Vec2)) => Some(w),
            _ => None,
        };
        let num = |a: &str| match self.expr(a) {
            Some((w, Num)) => Some(w),
            _ => None,
        };
        Some(match method {
            "length()" => (format!("atelier_len({v})"), Num),
            "length_squared()" => (format!("([&](){{atelier_vec a={v};return atelier_dot(a,a);}}())"), Num),
            "normalized()" => (format!("atelier_norm({v})"), Vec2),
            "abs()" => (
                format!("([&](){{atelier_vec a={v};return atelier_vec{{a.x<0?-a.x:a.x,a.y<0?-a.y:a.y}};}}())"),
                Vec2,
            ),
            m => {
                if let Some(a) = call(m, "distance_to") {
                    (format!("atelier_len(({}) - ({v}))", vec(a)?), Num)
                } else if let Some(a) = call(m, "dot") {
                    (format!("atelier_dot({v},{})", vec(a)?), Num)
                } else if let Some(a) = call(m, "lerp") {
                    let a = arguments(a)?;
                    let [w, t] = a.as_slice() else { return None };
                    (
                        format!(
                            "([&](){{atelier_vec a={v};return a+(({})-a)*bn::fixed({});}}())",
                            vec(w)?,
                            num(t)?
                        ),
                        Vec2,
                    )
                } else if let Some(a) = call(m, "move_toward") {
                    let a = arguments(a)?;
                    let [w, d] = a.as_slice() else { return None };
                    (format!("atelier_toward({v},{},{})", vec(w)?, num(d)?), Vec2)
                } else {
                    return None;
                }
            }
        })
    }
}
