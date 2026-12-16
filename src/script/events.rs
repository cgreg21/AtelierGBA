use super::*;
/// `change_scene("x")` keeps its 1.0 output. `change_scene("x", "Arrivee")` places the
/// target scene's player on a named node; `fade_to_scene(...)` adds a fade through black.
pub(super) fn scene_change(p: &Value, s: &str) -> Option<Result<String, String>> {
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
pub(super) fn arguments(list: &str) -> Option<Vec<&str>> {
    split_list(list).filter(|values| values.len() <= 4)
}
pub(super) fn parameters(list: &str) -> Option<Vec<&str>> {
    let args = arguments(list)?;
    args.iter()
        .enumerate()
        .all(|(i, a)| {
            id(a)
                && !args[..i].contains(a)
                && !matches!(*a, "true" | "false" | "self" | "delta" | "x" | "y" | "visible")
        })
        .then_some(args)
}
pub(super) fn signature(s: &str) -> Option<(&str, Vec<&str>)> {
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
pub(super) fn literal(s: &str) -> Option<Value> {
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
        let (name, val) = line.split('#').next()?.strip_prefix("@export var ")?.split_once('=')?;
        let name = var_name(name).0;
        id(name).then_some((name, literal(val)?))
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
            let var = var_body(code)?;
            let (name, val) = var.split_once('=')?;
            let (name, ann) = var_name(name);
            let v = val.trim();
            // Seuls les nombres et booléens s’affichent dans F7.
            let plain = !(v.starts_with(['"', '[', '{', '$'])
                || ["str(", "self", "get_node", "get_parent", "null", "preload"]
                    .iter()
                    .any(|w| v.starts_with(w))
                || v.contains(".instantiate()")
                || v.starts_with("Vector2")
                || v.contains("position")
                || ann.is_some_and(|a| node_type(a) || a == "Vector2")
                || ann.is_some_and(|a| a == "String" || a == "Dictionary" || a.starts_with("Array")));
            (id(name) && plain).then(|| name.to_owned())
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
pub fn compile(p: &Value, nodes: &Value, owner: &str, src: &str) -> Result<(String, String, String), String> {
    compile_mode(p, nodes, owner, src, false)
}
/// Avec `debug`, le diagnostic F7 trace chaque entrée dans un récepteur et
/// chaque émission, changement de scène ou sauvegarde, avec `script.gbs:ligne`.
/// Ce qu’attend `await` : (préparation, condition testée à chaque image).
pub(super) fn await_condition(
    ctx: &Context,
    events: &[String],
    what: &str,
    owner: &str,
) -> Option<(String, String)> {
    if what == "get_tree().process_frame" {
        return Some((String::new(), "true".into()));
    }
    if let Some(e) = what
        .strip_prefix("get_tree().create_timer(")
        .and_then(|w| w.strip_suffix(").timeout"))
    {
        let (v, Num) = ctx.expr(e)? else { return None };
        return Some((
            format!("wait_{owner}=(bn::fixed({v})*60).round_integer();"),
            format!("--wait_{owner}<=0"),
        ));
    }
    let (obj, signal) = what.rsplit_once('.').unwrap_or(("self", what));
    let n = ctx.node(obj)?;
    if !id(signal) {
        return None;
    }
    let event = format!("{n}_{signal}");
    if events.contains(&event) {
        return Some((String::new(), format!("event_{event}")));
    }
    let v = &ctx.nodes[&n];
    let kind = text(v, "type");
    let player = crate::gameplay::player(v);
    let field = match signal {
        "timeout" if kind == "Timer" => "timeout",
        "collected" if kind == "Pickup2D" => "collected",
        "picked" if player => "picked",
        "hurt" if player => "hurt",
        "finished" if matches!(kind, "DialogBox" | "ChoiceMenu") => "finished",
        "body_entered" if kind == "Area2D" => {
            let players: Vec<String> = ctx
                .nodes
                .as_object()?
                .iter()
                .filter(|(_, w)| crate::gameplay::player(w))
                .map(|(q, _)| format!("n_{n}.overlaps(n_{q})"))
                .collect();
            return (!players.is_empty()).then(|| (String::new(), players.join("||")));
        }
        _ => return None,
    };
    Some((String::new(), format!("n_{n}.{field}")))
}
/// Noms affectés par `nom = …` quelque part dans le script.
pub(super) fn reassigned(src: &str) -> std::collections::HashSet<String> {
    src.lines()
        .filter_map(|l| {
            let code = l.split('#').next()?.trim();
            let (name, rest) = code.split_once('=')?;
            (!rest.starts_with('=') && id(name.trim())).then(|| name.trim().to_owned())
        })
        .collect()
}
