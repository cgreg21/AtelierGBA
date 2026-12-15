// Only validated identifiers, typed expressions and known calls are emitted as C++.
use crate::scene::{id, order, text};
use serde_json::Value;
use std::collections::HashMap;
#[derive(Clone, Copy, PartialEq)]
enum Ty {
    Num,
    Bool,
}
use Ty::*;
type Expr = (String, Ty);
/// Signature of a function defined in the script.
struct Function {
    params: Vec<Ty>,
    ret: Option<Ty>,
}
/// Largest fixed-size array, like the bound of `range`.
const MAX_ARRAY: usize = 128;
/// Placeholder for the return type of the function being compiled, known at its end.
const RET: &str = "@RET@";
struct Context<'a> {
    p: &'a Value,
    nodes: &'a Value,
    owner: &'a str,
    vars: HashMap<String, Ty>,
    arrays: HashMap<String, (Ty, usize)>,
    process: bool,
    functions: HashMap<String, Function>,
    custom: HashMap<String, usize>,
    params: Vec<(String, Ty)>,
    loops: Vec<(usize, String)>,
    /// Return type seen in the current function: `Some(None)` for a bare `return`.
    ret: Option<Option<Ty>>,
    /// The current function may return a value (custom functions, not signal receivers).
    value_fn: bool,
}
fn cpp_type(t: Ty) -> &'static str {
    match t {
        Num => "bn::fixed",
        Bool => "bool",
    }
}
/// `name(args)` where the opening parenthesis matches the final one.
fn invocation(s: &str) -> Option<(&str, &str)> {
    let (name, rest) = s.split_once('(')?;
    let inner = rest.strip_suffix(')')?;
    let receiver = name.len() > 4
        && name.starts_with("_on_")
        && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_');
    ((id(name) || receiver) && balanced(inner)).then_some((name, inner))
}
/// `name[index]` where the opening bracket matches the final one.
fn subscript(s: &str) -> Option<(&str, &str)> {
    let (name, rest) = s.split_once('[')?;
    let inner = rest.strip_suffix(']')?;
    (id(name.trim()) && balanced(inner)).then_some((name.trim(), inner))
}
/// Parentheses and brackets never close more than they open, outside strings.
fn balanced(s: &str) -> bool {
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
fn split_list(list: &str) -> Option<Vec<&str>> {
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
fn array_items(s: &str) -> Option<Result<Vec<&str>, String>> {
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
                    .ok_or(format!(
                        "répétition attendue : un entier de 1 à {MAX_ARRAY}"
                    ))?;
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
/// Closes the function being compiled, now that its return type is known.
fn close_function(helper: &mut String, ret: Option<Ty>) {
    let (sig, fallback) = match ret {
        Some(Num) => ("->bn::fixed", "return bn::fixed(0);\n"),
        Some(Bool) => ("->bool", "return false;\n"),
        None => ("", ""),
    };
    *helper = helper.replacen(RET, sig, 1);
    *helper += fallback;
    *helper += "};\n";
}
/// `a, b: bool` · parameters of a custom function, numbers unless annotated.
fn typed_parameters(list: &str) -> Option<Vec<(&str, Ty)>> {
    let mut names = vec![];
    let mut types = vec![];
    for item in split_list(list)? {
        let (name, ty) = match item.split_once(':') {
            None => (item, Num),
            Some((name, ty)) => (
                name.trim(),
                match ty.trim() {
                    "bool" => Bool,
                    "int" | "float" => Num,
                    _ => return None,
                },
            ),
        };
        names.push(name);
        types.push(ty);
    }
    let valid = names.len() <= 4
        && names.iter().enumerate().all(|(i, a)| {
            id(a)
                && !names[..i].contains(a)
                && !matches!(
                    *a,
                    "true" | "false" | "self" | "delta" | "x" | "y" | "visible"
                )
        });
    valid.then(|| names.into_iter().zip(types).collect())
}
fn save_index(raw: &str) -> Option<usize> {
    raw.trim().parse::<usize>().ok().filter(|n| *n < 32)
}
fn quoted(s: &str) -> Option<&str> {
    s.trim().strip_prefix('"')?.strip_suffix('"')
}
fn call<'a>(s: &'a str, name: &str) -> Option<&'a str> {
    s.strip_prefix(name)?.strip_prefix('(')?.strip_suffix(')')
}
fn split_op<'a>(s: &'a str, ops: &[&str]) -> Option<(&'a str, &'a str, &'a str)> {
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
                && !s[..i].trim_end().ends_with(['+', '-', '*', '<', '>', '='])
            {
                found = Some((&s[..i], &s[i..i + op.len()], &s[i + op.len()..]));
                break;
            }
        }
    }
    found
}
impl Context<'_> {
    fn node(&self, s: &str) -> Option<String> {
        let name = if s == "self" {
            self.owner
        } else {
            s.strip_prefix('$')?
        };
        self.nodes
            .as_object()?
            .contains_key(name)
            .then(|| name.to_owned())
    }
    fn target(&self, s: &str) -> Option<Expr> {
        if let Some(t) = self.vars.get(s) {
            return Some((format!("v_{}_{}", self.owner, s), *t));
        }
        if let Some((name, index)) = subscript(s) {
            let (t, _) = *self.arrays.get(name)?;
            let (i, Num) = self.expr(index)? else {
                return None;
            };
            let owner = self.owner;
            return Some((format!("v_{owner}_{name}[at_{owner}_{name}({i})]"), t));
        }
        let (obj, field) = if s.starts_with("position.") {
            ("self", s)
        } else {
            s.split_once('.').unwrap_or(("self", s))
        };
        let n = self.node(obj)?;
        let (f, t) = match field {
            "position.x" | "x" => ("x", Num),
            "position.y" | "y" => ("y", Num),
            "visible" => ("visible", Bool),
            "value"
                if matches!(
                    text(&self.nodes[&n], "type"),
                    "Label" | "HealthBar" | "RpgParty" | "RpgBattle"
                ) =>
            {
                ("value", Num)
            }
            "running"
                if matches!(
                    text(&self.nodes[&n], "type"),
                    "Timer"
                        | "Path2D"
                        | "AnimatedSprite2D"
                        | "Player2D"
                        | "ActionHero2D"
                        | "RpgParty"
                        | "Platformer2D"
                        | "Enemy2D"
                        | "ActionEnemy2D"
                ) =>
            {
                ("running", Bool)
            }
            _ => return None,
        };
        Some((format!("n_{n}.{f}"), t))
    }
    fn expr(&self, s: &str) -> Option<Expr> {
        let s = s.trim();
        if let Some((_, t)) = self.params.iter().find(|(name, _)| name == s) {
            return Some((format!("param_{s}"), *t));
        }
        if self.loops.iter().any(|(_, name)| name == s) {
            return Some((format!("bn::fixed(loop_{s})"), Num));
        }
        if let Some(v) = self.target(s) {
            return Some(v);
        }
        if let Some(slot) = call(s, "Save.get").and_then(save_index) {
            return Some((format!("bn::fixed(inventory.values[{slot}])"), Num));
        }
        if s == "Save.best()" {
            return Some(("bn::fixed(best_score())".into(), Num));
        }
        if matches!(s, "true" | "false") {
            return Some((s.into(), Bool));
        }
        if s == "delta" && self.process {
            return Some(("(bn::fixed(1)/60)".into(), Num));
        }
        if let Ok(i) = s.parse::<i32>() {
            if (-32000..=32000).contains(&i) {
                return Some((format!("bn::fixed({i})"), Num));
            }
        }
        for ops in [
            &[" or "][..],
            &[" and "],
            &["==", "!=", ">=", "<=", ">", "<"],
            &["+", "-"],
            &["*"],
        ] {
            if let Some((a, op, b)) = split_op(s, ops) {
                let (l, t) = self.expr(a)?;
                let (r, u) = self.expr(b)?;
                if t != u {
                    return None;
                }
                let out = match op {
                    " and " | " or " if t == Bool => Bool,
                    "==" | "!=" => Bool,
                    "+" | "-" | "*" if t == Num => Num,
                    _ if t == Num && !op.contains(' ') => Bool,
                    _ => return None,
                };
                return Some((format!("({l} {op} {r})"), out));
            }
        }
        if let Some(a) = s.strip_prefix("not ") {
            let (v, t) = self.expr(a)?;
            return (t == Bool).then(|| (format!("(!{v})"), Bool));
        }
        if let Some(a) = s.strip_prefix('-') {
            let (v, t) = self.expr(a)?;
            return (t == Num).then(|| (format!("(-{v})"), Num));
        }
        if let Some((name, args)) = invocation(s) {
            if let Some(f) = self.functions.get(name) {
                let ret = f.ret?;
                return Some((self.invoke(name, f, args)?, ret));
            }
        }
        if let Some(name) = s.strip_suffix(".size()") {
            if let Some((_, n)) = self.arrays.get(name) {
                return Some((format!("bn::fixed({n})"), Num));
            }
        }
        if let Some(a) = call(s, "") {
            return self.expr(a);
        }
        for (f, suffix) in [
            ("Input.is_action_pressed", "held"),
            ("Input.is_action_just_pressed", "pressed"),
        ] {
            if let Some(a) = call(s, f) {
                let key = crate::project::key(quoted(a)?)?;
                return Some((format!("bn::keypad::{key}_{suffix}()"), Bool));
            }
        }
        let (obj, method) = s.split_once('.')?;
        let n = self.node(obj)?;
        if crate::gameplay::player(&self.nodes[&n]) {
            match method {
                "health" | "score" => return Some((format!("bn::fixed(n_{n}.{method})"), Num)),
                "hurt" | "picked" => return Some((format!("n_{n}.{method}"), Bool)),
                "invincible" => return Some((format!("(n_{n}.shield>0)"), Bool)),
                _ => (),
            }
        }
        if method == "collected" && self.nodes[&n]["type"] == "Pickup2D" {
            return Some((format!("n_{n}.collected"), Bool));
        }
        if method == "health" && self.nodes[&n]["type"] == "ActionEnemy2D" {
            return Some((format!("bn::fixed(n_{n}.health)"), Num));
        }
        if method == "value" && self.nodes[&n]["type"] == "ChoiceMenu" {
            return Some((format!("n_{n}.value"), Num));
        }
        if method == "finished"
            && matches!(text(&self.nodes[&n], "type"), "DialogBox" | "ChoiceMenu")
        {
            return Some((format!("n_{n}.finished"), Bool));
        }
        if method == "is_on_floor()" && self.nodes[&n]["type"] == "Platformer2D" {
            return Some((format!("n_{n}.grounded"), Bool));
        }
        if method == "timeout" && self.nodes[&n]["type"] == "Timer" {
            return Some((format!("n_{n}.timeout"), Bool));
        }
        let other = self.node(call(method, "overlaps")?.trim())?;
        Some((format!("n_{n}.overlaps(n_{other})"), Bool))
    }
    fn invoke(&self, name: &str, f: &Function, args: &str) -> Option<String> {
        let values = arguments(args)?;
        if values.len() != f.params.len() {
            return None;
        }
        let mut out = vec![];
        for (value, t) in values.iter().zip(&f.params) {
            let (e, u) = self.expr(value)?;
            if u != *t {
                return None;
            }
            out.push(e);
        }
        Some(format!("fn_{}_{name}({})", self.owner, out.join(",")))
    }
    fn action(&self, s: &str) -> Option<String> {
        if let Some((signal, args)) = s.strip_suffix(')').and_then(|v| v.split_once(".emit(")) {
            let arity = *self.custom.get(signal)?;
            let values = arguments(args)?;
            if values.len() != arity {
                return None;
            }
            let mut out = String::new();
            for (i, arg) in values.iter().enumerate() {
                let (expr, Num) = self.expr(arg)? else {
                    return None;
                };
                out += &format!("next_arg{i}_{}_{signal}={expr};", self.owner);
            }
            return Some(out + &format!("pending_{}_{signal}=true;", self.owner));
        }
        if let Some((name, args)) = invocation(s) {
            if let Some(f) = self.functions.get(name) {
                return Some(self.invoke(name, f, args)? + ";");
            }
        }
        if s == "pass" {
            return Some(";".into());
        }
        let percent = |v: &str| v.trim().parse::<u16>().ok().filter(|x| *x <= 100);
        if let Some(v) = call(s, "Audio.music") {
            return Some(format!("atelier_mixer.fade({},0);", percent(v)?));
        }
        if let Some(v) = call(s, "Audio.effects") {
            return Some(format!(
                "bn::sound::set_master_volume(bn::fixed({})/100);",
                percent(v)?
            ));
        }
        if let Some(args) = call(s, "Audio.fade") {
            let (v, d) = args.split_once(',')?;
            let frames = d
                .trim()
                .parse::<u16>()
                .ok()
                .filter(|f| (1..=32000).contains(f))?;
            return Some(format!("atelier_mixer.fade({},{frames});", percent(v)?));
        }
        if let Some(args) = call(s, "Save.set") {
            let (index, expression) = args.split_once(',')?;
            let slot = save_index(index)?;
            let (value, Num) = self.expr(expression.trim())? else {
                return None;
            };
            return Some(format!("inventory.set({slot},({value}).integer());"));
        }
        if s == "Save.checkpoint()" {
            return Some("save_request=1;".into());
        }
        if s == "Save.clear_progress()" {
            return Some("save_request=2;".into());
        }
        if let Some(a) = call(s, "Save.submit") {
            let (value, Num) = self.expr(a)? else {
                return None;
            };
            return Some(format!("submit_score(({value}).integer());"));
        }
        if let Some(change) = scene_change(self.p, s) {
            return change.ok();
        }
        for op in ["+=", "-=", "="] {
            if let Some((lhs, rhs)) = s.split_once(op) {
                let (l, t) = self.target(lhs.trim())?;
                let (r, u) = self.expr(rhs)?;
                if t != u || t == Bool && op != "=" {
                    return None;
                }
                return Some(format!("{l} {op} {r};"));
            }
        }
        let (obj, method) = s.split_once('.')?;
        let n = self.node(obj)?;
        let v = &self.nodes[&n];
        if let Some(clips) = v["animation"]["clips"].as_object() {
            if let Some(arg) = call(method, "play") {
                let name = quoted(arg.trim())?;
                let index = clips.keys().position(|k| k == name)?;
                return Some(format!("if(clip_{n}!={index} || !n_{n}.running){{clip_{n}={index};time_{n}=0;n_{n}.running=true;}}"));
            }
            if method == "stop()" {
                return Some(format!("n_{n}.running=false;"));
            }
        }
        if v["type"] == "Particles2D" {
            if let Some(arg) = call(method, "burst") {
                let origin = if arg.trim().is_empty() {
                    n.clone()
                } else {
                    self.node(arg.trim())?
                };
                return Some(format!("fx_{n}.start(n_{origin});"));
            }
        }
        match method {
            "restart()" if v["type"] == "Timer" => Some(format!(
                "n_{n}.elapsed=0;n_{n}.timeout=false;n_{n}.running=true;"
            )),
            "stop()" if v["type"] == "MusicPlayer" => Some("bn::music::stop();".into()),
            "hide()" => Some(format!("n_{n}.visible=false;")),
            "show()" => Some(format!("n_{n}.visible=true;")),
            "play()" => {
                let module = match text(v, "type") {
                    "AudioPlayer" => "sound",
                    "MusicPlayer" => "music",
                    _ => return None,
                };
                Some(format!("bn::{module}_items::{}.play();", text(v, "asset")))
            }
            _ => None,
        }
    }
}
/// `change_scene("x")` keeps its 1.0 output. `change_scene("x", "Arrivee")` places the
/// target scene's player on a named node; `fade_to_scene(...)` adds a fade through black.
fn scene_change(p: &Value, s: &str) -> Option<Result<String, String>> {
    let (list, fade) = call(s, "change_scene")
        .map(|a| (a, false))
        .or_else(|| call(s, "fade_to_scene").map(|a| (a, true)))?;
    Some((|| {
        let args = arguments(list)
            .filter(|a| (1..=2).contains(&a.len()))
            .ok_or("attendu : change_scene(\"scène\") ou change_scene(\"scène\", \"Arrivee\")")?;
        let scene = quoted(args[0]).ok_or("nom de scène attendu entre guillemets")?;
        let index = p["scene"]
            .as_object()
            .and_then(|m| m.keys().position(|k| k == scene))
            .ok_or_else(|| format!("scène absente · {scene}"))?;
        let mut out = format!("next={index};");
        if let Some(marker) = args.get(1) {
            let marker = quoted(marker).ok_or("point d’arrivée attendu entre guillemets")?;
            out += &format!("scene_arrival={};", arrival_index(p, scene, marker)?);
        }
        if fade {
            out += "scene_fade=true;";
        }
        Ok(out)
    })())
}
/// Position of an arrival node in its scene, which must hold a player to move there.
pub fn arrival_index(p: &Value, scene: &str, marker: &str) -> Result<usize, String> {
    let nodes = &p["scene"][scene];
    let names = order(nodes)?;
    if !names.iter().any(|n| crate::gameplay::player(&nodes[n])) {
        return Err(format!("{scene} · aucun Player2D ou Platformer2D à placer"));
    }
    names
        .iter()
        .position(|n| n == marker)
        .ok_or_else(|| format!("point d’arrivée absent · {scene}/{marker}"))
}
/// Scene changes written in any script: (target scene, arrival node, fade).
pub fn scene_changes(p: &Value) -> Vec<(String, Option<String>, bool)> {
    let mut found = vec![];
    for nodes in p["scene"].as_object().into_iter().flat_map(|m| m.values()) {
        for v in nodes
            .as_object()
            .into_iter()
            .flat_map(|m| m.values())
            .filter(|v| v["type"] == "Portal2D")
        {
            found.push((
                text(v, "destination").to_owned(),
                Some(text(v, "marker").to_owned()),
                v["fade"] == true,
            ));
        }
    }
    for src in p["script"].as_object().into_iter().flat_map(|m| m.values()) {
        let src = src.as_str().unwrap_or("");
        for (word, fade) in [("change_scene(", false), ("fade_to_scene(", true)] {
            for (at, _) in src.match_indices(word) {
                let rest = &src[at + word.len()..];
                let Some(list) = rest.split(')').next() else {
                    continue;
                };
                let args = list.split(',').map(quoted).collect::<Vec<_>>();
                if let Some(Some(scene)) = args.first() {
                    let marker = args.get(1).copied().flatten().map(str::to_owned);
                    found.push((scene.to_string(), marker, fade));
                }
            }
        }
    }
    found
}
fn arguments(list: &str) -> Option<Vec<&str>> {
    split_list(list).filter(|values| values.len() <= 4)
}
fn parameters(list: &str) -> Option<Vec<&str>> {
    let args = arguments(list)?;
    args.iter()
        .enumerate()
        .all(|(i, a)| {
            id(a)
                && !args[..i].contains(a)
                && !matches!(
                    *a,
                    "true" | "false" | "self" | "delta" | "x" | "y" | "visible"
                )
        })
        .then_some(args)
}
fn signature(s: &str) -> Option<(&str, Vec<&str>)> {
    let s = s.trim();
    if id(s) {
        return Some((s, vec![]));
    }
    let (name, args) = s.strip_suffix(')')?.split_once('(')?;
    id(name).then_some((name, parameters(args)?))
}
pub fn signatures(src: &str) -> impl Iterator<Item = (&str, Vec<&str>)> {
    src.lines()
        .filter_map(|line| signature(line.split('#').next()?.strip_prefix("signal ")?))
}
pub fn declared(src: &str) -> impl Iterator<Item = &str> {
    signatures(src).map(|(name, _)| name)
}
pub fn event_args(p: &Value, nodes: &Value, event: &str) -> Vec<String> {
    for (n, v) in nodes.as_object().unwrap() {
        for (signal, args) in signatures(p["script"][text(v, "script")].as_str().unwrap_or("")) {
            if format!("{n}_{signal}") == event {
                return args.into_iter().map(str::to_owned).collect();
            }
        }
    }
    vec![]
}
fn literal(s: &str) -> Option<Value> {
    match s.trim() {
        "true" => Some(true.into()),
        "false" => Some(false.into()),
        s => s
            .parse::<i32>()
            .ok()
            .filter(|n| (-32000..=32000).contains(n))
            .map(Value::from),
    }
}
pub fn exports(src: &str) -> impl Iterator<Item = (&str, Value)> {
    src.lines().filter_map(|line| {
        let (name, val) = line
            .split('#')
            .next()?
            .strip_prefix("@export var ")?
            .split_once('=')?;
        id(name.trim()).then_some((name.trim(), literal(val)?))
    })
}
pub fn event_names(p: &Value, nodes: &Value) -> Result<Vec<String>, String> {
    let mut list = vec![];
    for (n, v) in nodes.as_object().unwrap() {
        let src = p["script"][text(v, "script")].as_str().unwrap_or("");
        for name in declared(src) {
            let e = format!("{n}_{name}");
            if list.contains(&e)
                || [
                    "_timeout",
                    "_finished",
                    "_body_entered",
                    "_collected",
                    "_hurt",
                    "_picked",
                ]
                .iter()
                .any(|x| e.ends_with(x))
            {
                return Err(format!("Signal dupliqué, ambigu ou réservé : {e}"));
            }
            list.push(e);
        }
    }
    Ok(list)
}
/// Variables GBS simples (hors tableaux) déclarées par un script, dans l’ordre.
pub fn variable_names(src: &str) -> Vec<String> {
    src.lines()
        .filter_map(|line| {
            let code = line.split('#').next()?.trim_end();
            let var = code
                .strip_prefix("var ")
                .or_else(|| code.strip_prefix("@export var "))?;
            let (name, val) = var.split_once('=')?;
            (id(name.trim()) && array_items(val).is_none()).then(|| name.trim().to_owned())
        })
        .collect()
}
/// Ce que F7 trace pour une instruction : émission, changement de scène, sauvegarde.
pub fn traced(s: &str) -> Option<String> {
    if let Some((signal, _)) = s.split_once(".emit(") {
        return Some(format!("{signal}.emit"));
    }
    for f in ["change_scene", "fade_to_scene"] {
        if let Some(a) = call(s, f) {
            let scene = arguments(a)?.first().and_then(|x| quoted(x))?;
            return Some(format!("{f} {scene}"));
        }
    }
    s.starts_with("Save.")
        .then(|| s.split('(').next().unwrap_or(s).to_owned())
}
pub fn compile(
    p: &Value,
    nodes: &Value,
    owner: &str,
    src: &str,
) -> Result<(String, String, String), String> {
    compile_mode(p, nodes, owner, src, false)
}
/// Avec `debug`, le diagnostic F7 trace chaque entrée dans un récepteur et
/// chaque émission, changement de scène ou sauvegarde, avec `script.gbs:ligne`.
pub fn compile_mode(
    p: &Value,
    nodes: &Value,
    owner: &str,
    src: &str,
    debug: bool,
) -> Result<(String, String, String), String> {
    let script = text(&nodes[owner], "script");
    let events = event_names(p, nodes)?;
    let mut ctx = Context {
        p,
        nodes,
        owner,
        vars: HashMap::new(),
        arrays: HashMap::new(),
        process: false,
        functions: HashMap::new(),
        custom: HashMap::new(),
        params: vec![],
        loops: vec![],
        ret: None,
        value_fn: false,
    };
    let mut decl = String::new();
    let mut ready = String::new();
    let mut step = String::new();
    let mut blocks: Vec<bool> = Vec::new();
    let mut level = 0;
    let mut pending = false;
    let mut helper = String::new();
    let mut signals = String::new();
    let mut active: Option<(String, Vec<Ty>)> = None;
    let mut funcs = [false; 2];
    let mut extends = false;
    for (idx, line) in src.lines().enumerate() {
        let err = |msg: &str| format!("ligne {} · {msg}\n{line}", idx + 1);
        let expanded = crate::refs::expand(nodes, owner, line).map_err(|msg| err(&msg))?;
        let raw = expanded.split('#').next().unwrap().trim_end();
        if raw.is_empty() {
            continue;
        }
        if raw.len() > 512 {
            return Err(err("ligne trop longue"));
        }
        let s = raw.trim_start();
        let spaces = raw.len() - s.len();
        if raw.contains('\t') || spaces % 4 != 0 {
            return Err(err("utiliser quatre espaces par niveau"));
        }
        let depth = spaces / 4;
        if depth > level || pending && depth != level {
            return Err(err("indentation inattendue ou bloc vide"));
        }
        pending = false;
        let dst = if active.is_some() {
            &mut helper
        } else if ctx.process {
            &mut step
        } else {
            &mut ready
        };
        let mut can_else = false;
        while level > depth {
            if level > 1 {
                can_else = blocks.pop().unwrap_or(false);
                *dst += "}\n"
            }
            level -= 1;
        }
        ctx.loops.retain(|(d, _)| *d <= depth);
        if depth == 0 {
            ctx.params.clear();
            if let Some((name, params)) = active.take() {
                let ret = ctx.ret.take().flatten();
                close_function(&mut helper, ret);
                ctx.functions.insert(name, Function { params, ret });
            }

            if let Some(kind) = s.strip_prefix("extends ") {
                if extends
                    || !ctx.functions.is_empty()
                    || funcs.contains(&true)
                    || !ctx.vars.is_empty()
                    || !(kind == "Node2D" || kind == text(&nodes[owner], "type"))
                {
                    return Err(err("type de nœud incompatible ou extends mal placé"));
                }
                extends = true;
            } else if let Some(signal) = s.strip_prefix("signal ") {
                let (signal, args) = signature(signal).ok_or_else(|| {
                    err("signal attendu · signal points(valeur) · 4 paramètres maximum")
                })?;
                if !id(signal)
                    || !ctx.functions.is_empty()
                    || funcs.contains(&true)
                    || ctx.vars.contains_key(signal)
                {
                    return Err(err("signal invalide ou placé après une fonction"));
                }
                ctx.custom.insert(signal.into(), args.len());
            } else if let Some(var) = s
                .strip_prefix("var ")
                .or_else(|| s.strip_prefix("@export var "))
            {
                let (name, val) = var
                    .split_once('=')
                    .ok_or_else(|| err("exemple : var score = 0"))?;
                let name = name.trim();
                if !ctx.functions.is_empty()
                    || funcs.contains(&true)
                    || !id(name)
                    || ctx.custom.contains_key(name)
                    || ctx.vars.contains_key(name)
                    || ctx.arrays.contains_key(name)
                    || matches!(
                        name,
                        "true" | "false" | "delta" | "self" | "visible" | "x" | "y"
                    )
                {
                    return Err(err("nom ou emplacement de variable invalide"));
                }
                if let Some(items) = array_items(val) {
                    if s.starts_with("@export ") {
                        return Err(err("@export n’accepte pas les tableaux"));
                    }
                    let items = items.map_err(|e| err(&e))?;
                    let mut values = vec![];
                    let mut ty = None;
                    for item in &items {
                        let (v, t) = ctx
                            .expr(item)
                            .ok_or_else(|| err("élément de tableau invalide"))?;
                        if ty.is_some_and(|u| u != t) {
                            return Err(err("les éléments d’un tableau doivent être du même type"));
                        }
                        ty = Some(t);
                        values.push(v);
                    }
                    let t = ty.unwrap_or(Num);
                    let n = values.len();
                    decl += &format!(
                        "[[maybe_unused]] {} v_{owner}_{name}[{n}]={{{}}};\n[[maybe_unused]] auto at_{owner}_{name}=[](bn::fixed i){{int k=i.integer();return k<0?0:(k>{max}?{max}:k);}};\n",
                        cpp_type(t),
                        values.join(","),
                        max = n - 1
                    );
                    ctx.arrays.insert(name.to_owned(), (t, n));
                    continue;
                }
                let value;
                let val = if s.starts_with("@export ") {
                    let base = literal(val).ok_or_else(|| {
                        err("@export attend un entier de -32000 à 32000 ou un booléen")
                    })?;
                    let field = &nodes[owner]["exports"][name];
                    if !field.is_null()
                        && (field.is_boolean() != base.is_boolean()
                            || literal(&field.to_string()).is_none())
                    {
                        return Err(err("valeur incompatible dans l’inspecteur"));
                    }
                    value = if field.is_null() {
                        base.to_string()
                    } else {
                        field.to_string()
                    };
                    value.as_str()
                } else {
                    val
                };
                let (v, t) = ctx
                    .expr(val)
                    .ok_or_else(|| err("valeur initiale invalide"))?;
                decl += &format!("[[maybe_unused]] auto v_{owner}_{name}={v};\n");
                ctx.vars.insert(name.to_owned(), t);
            } else {
                if let Some((name, raw_args)) = s
                    .strip_prefix("func ")
                    .and_then(|f| f.strip_suffix("):"))
                    .and_then(|f| f.split_once('('))
                    .filter(|(f, _)| id(f) || f.starts_with("_on_"))
                {
                    let receiver = name.starts_with("_on_");
                    let typed = if receiver {
                        parameters(raw_args).map(|a| a.into_iter().map(|n| (n, Num)).collect())
                    } else {
                        typed_parameters(raw_args)
                    }
                    .ok_or_else(|| {
                        err("paramètres invalides ou dupliqués · 4 au maximum, exemple : func soigner(points, bonus: bool):")
                    })?;
                    let args: Vec<&str> = typed.iter().map(|(n, _)| *n).collect();
                    if args
                        .iter()
                        .any(|a| ctx.vars.contains_key(*a) || ctx.arrays.contains_key(*a))
                    {
                        return Err(err("paramètre déjà utilisé par une variable"));
                    }
                    ctx.params = typed.iter().map(|(n, t)| (n.to_string(), *t)).collect();
                    if ctx.functions.contains_key(name)
                        || ctx.vars.contains_key(name)
                        || ctx.arrays.contains_key(name)
                        || ctx.custom.contains_key(name)
                        || matches!(name, "change_scene" | "fade_to_scene" | "range")
                    {
                        return Err(err("fonction déjà définie ou réservée"));
                    }
                    if let Some(event) = name.strip_prefix("_on_") {
                        if events.iter().any(|s| s == event) {
                            let arity = event_args(p, nodes, event).len();
                            if arity != args.len() {
                                return Err(err(&format!("ce signal attend {arity} argument(s)")));
                            }
                            let inputs = (0..arity)
                                .map(|i| format!("arg{i}_{event}"))
                                .collect::<Vec<_>>()
                                .join(",");
                            signals += &format!("if(event_{event})fn_{owner}_{name}({inputs});\n");
                        } else {
                            if !args.is_empty() {
                                return Err(err("ce signal intégré ne prend aucun paramètre"));
                            }
                            let (source, kind, field) =
                                if let Some(source) = event.strip_suffix("_collected") {
                                    (source, "Pickup2D", "collected")
                                } else if let Some(source) = event.strip_suffix("_picked") {
                                    (source, "player", "picked")
                                } else if let Some(source) = event.strip_suffix("_hurt") {
                                    (source, "player", "hurt")
                                } else if let Some(source) = event.strip_suffix("_timeout") {
                                    (source, "Timer", "timeout")
                                } else if let Some(source) = event.strip_suffix("_finished") {
                                    (
                                        source,
                                        if nodes[source]["type"] == "ChoiceMenu" {
                                            "ChoiceMenu"
                                        } else {
                                            "DialogBox"
                                        },
                                        "finished",
                                    )
                                } else if let Some(source) = event.strip_suffix("_body_entered") {
                                    (source, "Area2D", "entered")
                                } else {
                                    return Err(err("signal inconnu"));
                                };
                            if !id(source)
                                || (nodes[source]["type"] != kind
                                    && !(kind == "player"
                                        && crate::gameplay::player(&nodes[source])))
                            {
                                return Err(err("nœud de signal absent ou de type incorrect"));
                            }
                            if field == "entered" {
                                let players = nodes
                                    .as_object()
                                    .unwrap()
                                    .iter()
                                    .filter(|(_, v)| {
                                        matches!(
                                            text(v, "type"),
                                            "Player2D"
                                                | "ActionHero2D"
                                                | "RpgParty"
                                                | "Platformer2D"
                                        )
                                    })
                                    .map(|(p, _)| format!("n_{source}.overlaps(n_{p})"))
                                    .collect::<Vec<_>>();
                                if players.is_empty() {
                                    return Err(err("body_entered requiert un joueur"));
                                }
                                decl += &format!("bool inside_{owner}_{source}=false;\n");
                                signals+=&format!("{{bool now={};if(now&&!inside_{owner}_{source})fn_{owner}_{name}();inside_{owner}_{source}=now;}}\n",players.join("||"));
                            } else {
                                signals += &format!("if(n_{source}.{field})fn_{owner}_{name}();\n");
                            }
                        }
                    }
                    let params = typed
                        .iter()
                        .map(|(s, t)| format!("[[maybe_unused]] {} param_{s}", cpp_type(*t)))
                        .collect::<Vec<_>>()
                        .join(",");
                    helper +=
                        &format!("[[maybe_unused]] auto fn_{owner}_{name}=[&]({params}){RET}{{\n");
                    if debug && receiver {
                        helper += &format!(
                            "atelier_debug.trace(\"{script}.gbs:{} {name}\",0);\n",
                            idx + 1
                        );
                    }
                    active = Some((name.to_owned(), typed.iter().map(|(_, t)| *t).collect()));
                    ctx.ret = None;
                    ctx.value_fn = !receiver;
                    ctx.process = false;
                    level = 1;
                    pending = true;
                    continue;
                }
                ctx.process = match s {
                    "func _ready():" => false,
                    "func _process(delta):" => true,
                    _ => {
                        return Err(err(
                            "attendu : extends, var, func _ready(): ou func _process(delta):",
                        ))
                    }
                };
                if funcs[ctx.process as usize] {
                    return Err(err("fonction déjà définie"));
                }
                funcs[ctx.process as usize] = true;
                level = 1;
                pending = true;
            }
        } else if let Some(range) = s.strip_prefix("for ").and_then(|v| v.strip_suffix("):")) {
            let (name, bound) = range
                .split_once(" in range(")
                .ok_or_else(|| err("exemple : for i in range(4):"))?;
            let size = bound
                .strip_suffix(".size()")
                .and_then(|a| ctx.arrays.get(a))
                .map(|(_, n)| *n as u32);
            let limit = size
                .or_else(|| bound.parse::<u32>().ok())
                .filter(|n| (1..=128).contains(n))
                .ok_or_else(|| err("range attend un entier de 1 à 128 ou tableau.size()"))?;
            if !id(name)
                || ctx.vars.contains_key(name)
                || ctx.arrays.contains_key(name)
                || ctx.params.iter().any(|(a, _)| a == name)
                || !ctx.loops.is_empty()
                || matches!(
                    name,
                    "true" | "false" | "delta" | "self" | "x" | "y" | "visible"
                )
            {
                return Err(err("index invalide ou boucle imbriquée"));
            }
            *dst += &format!("for(int loop_{name}=0;loop_{name}<{limit};++loop_{name}){{\n");
            blocks.push(false);
            level += 1;
            ctx.loops.push((level, name.to_owned()));
            pending = true;
        } else if let Some(condition) = s
            .strip_prefix("if ")
            .or_else(|| s.strip_prefix("elif "))
            .and_then(|a| a.strip_suffix(':'))
        {
            if s.starts_with("elif ") {
                if !can_else {
                    return Err(err("elif sans if"));
                }
                *dst += "else ";
            }
            let Some((test, Bool)) = ctx.expr(condition) else {
                return Err(err("condition invalide, vérifier les noms et types"));
            };
            *dst += &format!("if({test}){{\n");
            blocks.push(true);
            level += 1;
            pending = true;
        } else if s == "return" || s.starts_with("return ") {
            if active.is_none() {
                return Err(err("return s’utilise dans une fonction définie avec func, pas dans _ready ni _process"));
            }
            let value = s["return".len()..].trim();
            let result = if value.is_empty() {
                None
            } else if !ctx.value_fn {
                return Err(err("un récepteur de signal ne renvoie pas de valeur"));
            } else {
                Some(
                    ctx.expr(value)
                        .ok_or_else(|| err("valeur de retour invalide"))?,
                )
            };
            let t = result.as_ref().map(|(_, t)| *t);
            if ctx.ret.is_some_and(|r| r != t) {
                return Err(err(
                    "chaque return de la fonction doit renvoyer le même type de valeur",
                ));
            }
            ctx.ret = Some(t);
            *dst += &match result {
                Some((e, _)) => format!("return {e};\n"),
                None => "return;\n".into(),
            };
        } else if s == "else:" {
            if !can_else {
                return Err(err("else sans if"));
            }
            blocks.push(false);
            *dst += "else{\n";
            level += 1;
            pending = true;
        } else {
            let code = ctx.action(s).ok_or_else(|| {
                if let Some((name, _)) = s.split_once(".emit(") {
                    if let Some(count) = ctx.custom.get(name) {
                        return err(&format!(
                            "Le signal {name} attend {count} argument(s) numérique(s)"
                        ));
                    }
                    return err(&format!("Signal non déclaré · {name}"));
                }
                if let Some(Err(e)) = scene_change(p, s) {
                    return err(&e);
                }
                if let Some((name, _)) = invocation(s) {
                    if let Some(f) = ctx.functions.get(name) {
                        let types = f
                            .params
                            .iter()
                            .map(|t| if *t == Bool { "booléen" } else { "nombre" })
                            .collect::<Vec<_>>();
                        return err(&format!(
                            "{name} attend {} argument(s){}{}",
                            types.len(),
                            if types.is_empty() { "" } else { " : " },
                            types.join(", ")
                        ));
                    }
                    return err(&format!("fonction inconnue ou définie plus bas · {name}"));
                }
                err("instruction, nœud, scène ou type incorrect")
            })?;
            if debug {
                if let Some(what) = traced(s) {
                    *dst += &format!(
                        "atelier_debug.trace(\"{script}.gbs:{} {what}\",0);\n",
                        idx + 1
                    );
                }
            }
            *dst += &code;
            *dst += "\n";
        }
    }
    if pending {
        return Err(format!(
            "ligne {} · bloc vide, utiliser pass",
            src.lines().count()
        ));
    }
    let dst = if active.is_some() {
        &mut helper
    } else if ctx.process {
        &mut step
    } else {
        &mut ready
    };
    for _ in 1..level {
        *dst += "}\n"
    }
    if active.is_some() {
        close_function(&mut helper, ctx.ret.flatten());
    }
    decl += &helper;
    Ok((decl, ready, signals + &step))
}

#[cfg(test)]
mod parameters_tests {
    use super::*;
    fn project() -> Value {
        serde_json::from_str(include_str!("../templates/patrouille.json")).unwrap()
    }
    #[test]
    fn inherited_exports() {
        let mut p = project();
        p["scene"]["ennemi"]["Garde"]["exports"]["vitesse"] = 3.into();
        let cpp = crate::scene::code(&p).unwrap();
        assert!(cpp.contains("v_Garde_vitesse=bn::fixed(3)"));
        assert!(cpp.contains("v_Sentinelle_vitesse=bn::fixed(2)"));
        assert!(cpp.contains("v_Sentinelle_clignote=false"));
        p["scene"]["jardin"]["Garde"]["exports"]["vitesse"] = false.into();
        assert!(crate::scene::code(&p).unwrap_err().contains("incompatible"));
    }
    #[test]
    fn arguments_and_diagnostic() {
        let mut p = project();
        let cpp = crate::scene::code(&p).unwrap();
        assert!(cpp.contains("fn_World__on_World_butin(arg0_World_butin,arg1_World_butin)"));
        assert!(!cpp.contains("atelier_debug"));
        assert!(crate::scene::generate(&p, true)
            .unwrap()
            .contains("atelier_debug.trace"));
        for src in [
            "signal alerte(n)\nfunc _ready():\n    alerte.emit()",
            "signal alerte(n)\nfunc _ready():\n    alerte.emit(true)",
            "signal alerte(n)\nfunc _on_World_alerte():\n    pass",
            "signal alerte(a,a)",
            "@export var n = 40000",
        ] {
            p["script"]["partie"] = src.into();
            assert!(crate::scene::code(&p).is_err(), "{src}");
        }
    }
    fn compile_partie(p: &mut Value, src: &str) -> Result<String, String> {
        p["script"]["partie"] = src.into();
        crate::scene::code(p)
    }
    #[test]
    fn functions_with_parameters_and_results() {
        let mut p = project();
        let src = "extends Node2D\nvar points = 0\n\nfunc bonus(n, double: bool):\n    if double:\n        return n * 2\n    return n\n\nfunc vide(n):\n    return n == 0\n\nfunc ajouter(n):\n    points += bonus(n, n > 2)\n    if vide(points):\n        return\n    $Or.value = points\n\nfunc _process(delta):\n    ajouter(3)\n    if vide(bonus(1, false) - 1):\n        $Vie.value = bonus(2, true) + 1\n";
        let cpp = compile_partie(&mut p, src).unwrap();
        assert!(cpp.contains("auto fn_World_bonus=[&]([[maybe_unused]] bn::fixed param_n,[[maybe_unused]] bool param_double)->bn::fixed{"));
        assert!(cpp.contains("return bn::fixed(0);\n};"));
        assert!(cpp.contains("auto fn_World_vide=[&]([[maybe_unused]] bn::fixed param_n)->bool{"));
        assert!(cpp.contains("auto fn_World_ajouter=[&]([[maybe_unused]] bn::fixed param_n){"));
        assert!(cpp.contains("fn_World_bonus(param_n,(param_n > bn::fixed(2)))"));
        assert!(cpp.contains("fn_World_ajouter(bn::fixed(3));"));
        assert!(!cpp.contains(RET));
        for (bad, why) in [
            ("func f(a):\n    pass\nfunc _ready():\n    f()", "attend 1"),
            (
                "func f(a: bool):\n    pass\nfunc _ready():\n    f(1)",
                "booléen",
            ),
            ("func f():\n    return 1\n    return true", "même type"),
            (
                "func f():\n    return 1\nfunc _ready():\n    if f():\n        pass",
                "condition",
            ),
            (
                "func _ready():\n    g()\nfunc g():\n    pass",
                "définie plus bas",
            ),
            ("func f():\n    f()", "définie plus bas"),
            ("func _ready():\n    return", "return"),
            (
                "signal alerte\nfunc _on_World_alerte():\n    return 1",
                "récepteur",
            ),
            ("func f(a, b, c, d, e):\n    pass", "4 au maximum"),
            ("func f(a: texte):\n    pass", "paramètres"),
            ("func f():\n    return\n    return 1", "même type"),
        ] {
            let e = compile_partie(&mut p, bad).unwrap_err();
            assert!(e.contains(why), "{bad}\n→ {e}");
        }
    }
    #[test]
    fn fixed_size_arrays() {
        let mut p = project();
        let src = "extends Node2D\nvar scores = [0, 5, 10]\nvar vus = [false] * 32\nvar total = 0\n\nfunc somme():\n    var_inutile_absente = 0\n";
        assert!(compile_partie(&mut p, src).is_err());
        let src = "extends Node2D\nvar scores = [0, 5, 10]\nvar vus = [false] * 32\nvar total = 0\n\nfunc somme():\n    total = 0\n    for i in range(scores.size()):\n        total += scores[i]\n    return total\n\nfunc _process(delta):\n    scores[1] += 1\n    vus[scores[0] + 1] = not vus[2]\n    if vus[31] and somme() > scores.size():\n        $Or.value = scores[2 - 1]\n";
        let cpp = compile_partie(&mut p, src).unwrap();
        assert!(
            cpp.contains("bn::fixed v_World_scores[3]={bn::fixed(0),bn::fixed(5),bn::fixed(10)};")
        );
        assert!(cpp.contains("bool v_World_vus[32]={false,false,"));
        assert!(cpp.contains(
            "auto at_World_vus=[](bn::fixed i){int k=i.integer();return k<0?0:(k>31?31:k);};"
        ));
        assert!(cpp.contains("for(int loop_i=0;loop_i<3;++loop_i)"));
        assert!(cpp.contains("v_World_scores[at_World_scores(bn::fixed(loop_i))]"));
        assert!(cpp.contains("v_World_vus[at_World_vus((v_World_scores[at_World_scores(bn::fixed(0))] + bn::fixed(1)))] = (!v_World_vus[at_World_vus(bn::fixed(2))]);"));
        assert!(cpp.contains("(fn_World_somme() > bn::fixed(3))"));
        for (bad, why) in [
            ("var a = [0, true]", "même type"),
            ("var a = []", "1 à 128"),
            ("var a = [0] * 129", "1 à 128"),
            ("var a = [0, 1] * 2", "seul élément"),
            ("@export var a = [0]", "@export"),
            (
                "var a = [0]\nfunc _ready():\n    a[true] = 1",
                "instruction",
            ),
            ("var a = [0]\nfunc _ready():\n    a = 1", "instruction"),
            ("var a = [0]\nvar a = 1", "nom ou emplacement"),
            (
                "var a = [true]\nfunc _ready():\n    a[0] += 1",
                "instruction",
            ),
        ] {
            let e = compile_partie(&mut p, bad).unwrap_err();
            assert!(e.contains(why), "{bad}\n→ {e}");
        }
    }
    #[test]
    fn diagnostic_traces_point_to_lines() {
        let p = project();
        let release = crate::scene::code(&p).unwrap();
        assert!(!release.contains(".gbs:"));
        let debug = crate::scene::generate(&p, true).unwrap();
        assert!(debug.contains("atelier_debug.trace(\"partie.gbs:5 _on_World_butin\",0);"));
        assert!(debug.contains("atelier_debug.trace(\"partie.gbs:10 butin.emit\",0);"));
        assert!(debug.contains("atelier_debug.trace(\"partie.gbs:12 Save.submit\",0);"));
        assert!(debug.contains("atelier_debug.trace(\"partie.gbs:32 change_scene victoire\",0);"));
        assert!(debug.contains(",v_World_attente);"));
        assert!(debug.contains("atelier_debug.trace(\"partie.gbs:34 change_scene perdu\",0);"));
    }
    #[test]
    fn watched_variables_skip_arrays() {
        let src = "var a = 0 # compteur\n@export var b = true\nvar c = [0] * 4\nfunc _ready():\n    var_local = 1\n";
        assert_eq!(variable_names(src), vec!["a", "b"]);
    }
    #[test]
    fn lists_respect_nesting() {
        assert_eq!(
            split_list("f(1, 2), a[3], \"x,y\""),
            Some(vec!["f(1, 2)", "a[3]", "\"x,y\""])
        );
        assert_eq!(split_list("1,,2"), None);
        assert_eq!(invocation("f(g(1), 2)"), Some(("f", "g(1), 2")));
        assert_eq!(invocation("f(1) + g(2)"), None);
        assert_eq!(subscript("a[b[1]]"), Some(("a", "b[1]")));
        assert_eq!(subscript("a[1] + b[2]"), None);
    }
    #[test]
    fn parameters_survive_rename() {
        let p = project();
        let next = crate::refs::rename(&p["scene"]["jardin"], "World", "Monde").unwrap();
        let changes = crate::refs::plan(&p, "jardin", &next, Some(("World", "Monde"))).unwrap();
        assert!(changes
            .iter()
            .any(|e| e.after.contains("func _on_Monde_butin(total, vies):")));
    }
}
