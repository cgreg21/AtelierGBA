use super::*;
pub(super) fn begin_function(
    ctx: &mut Context,
    s: &str,
    err: LineError<'_>,
    scope: FunctionScope,
    declared: Option<Option<Ty>>,
    debug: bool,
    idx: usize,
) -> Result<(), String> {
    let FunctionScope {
        events,
        receivers,
        funcs,
        header,
        helper,
        decl,
        signals,
        rkey,
        active,
    } = scope;
    let (owner, nodes, p) = (ctx.owner, ctx.nodes, ctx.p);
    let script = text(&nodes[owner], "script");
    if let Some((name, raw_args)) = s
        .strip_prefix("func ")
        .and_then(|f| f.strip_suffix("):"))
        .and_then(|f| f.split_once('('))
        .filter(|(f, _)| id(f) || f.starts_with("_on_"))
    {
        let receiver = name.starts_with("_on_");
        let raw = if receiver {
            parameters(raw_args).map(|a| a.into_iter().map(|n| (n, Some(Num), None)).collect())
        } else {
            typed_parameters(raw_args)
        }
        .ok_or_else(|| {
            err("paramètres invalides ou dupliqués · 4 au maximum, valeurs par défaut en dernier, exemple : func soigner(points, bonus: bool = false):")
        })?;
        let mut typed: Vec<(&str, Ty)> = vec![];
        let mut defaults = vec![];
        for (n, t, d) in raw {
            let value = match d {
                Some(d) => Some(
                    ctx.expr(d)
                        .filter(|(_, u)| t.is_none_or(|t| t == *u) && !is_arr(*u))
                        .ok_or_else(|| err("valeur par défaut invalide : une constante du type du paramètre"))?,
                ),
                None => None,
            };
            typed.push((n, t.or(value.as_ref().map(|v| v.1)).unwrap_or(Num)));
            defaults.push(value.map(|v| v.0));
        }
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
            || BUILTINS.contains(&name)
            || ctx.consts.contains_key(name)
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
                *signals += &format!("if(event_{event})fn_{owner}_{name}({inputs});\n");
            } else {
                if !args.is_empty() {
                    return Err(err("ce signal intégré ne prend aucun paramètre"));
                }
                let (source, kind, field) = if let Some(source) = event.strip_suffix("_collected") {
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
                        && !(kind == "player" && crate::gameplay::player(&nodes[source])))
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
                                "Player2D" | "ActionHero2D" | "RpgParty" | "Platformer2D"
                            )
                        })
                        .map(|(p, _)| format!("n_{source}.overlaps(n_{p})"))
                        .collect::<Vec<_>>();
                    if players.is_empty() {
                        return Err(err("body_entered requiert un joueur"));
                    }
                    *decl += &format!("bool inside_{owner}_{source}=false;\n");
                    *signals+=&format!("{{bool now={};if(now&&!inside_{owner}_{source})fn_{owner}_{name}();inside_{owner}_{source}=now;}}\n",players.join("||"));
                } else {
                    *signals += &format!("if(n_{source}.{field})fn_{owner}_{name}();\n");
                }
            }
        }
        let params = typed
            .iter()
            .map(|(s, t)| format!("[[maybe_unused]] {} param_{s}", cpp_type(*t)))
            .collect::<Vec<_>>()
            .join(",");
        *header = format!("[[maybe_unused]] auto fn_{owner}_{name}=[&]({params}){RET}{{\n");
        *helper += &header;
        if receivers.contains(name) {
            // Un nouveau signal pendant l’attente est ignoré.
            *rkey = format!("{owner}_{}", &name[4..]);
            *decl += &format!("int stage_{rkey}=0;\nint wait_{rkey}=0;\n");
            *helper += &format!("if(stage_{rkey})return;\n");
            for (n, t) in &typed {
                *decl += &format!("[[maybe_unused]] {} param_{rkey}_{n}{{}};\n", cpp_type(*t));
                *helper += &format!("param_{rkey}_{n}=param_{n};\n");
            }
            ctx.waiting_receiver = Some(rkey.clone());
        }
        if debug && receiver {
            *helper += &format!("atelier_debug.trace(\"{script}.gbs:{} {name}\",0);\n", idx + 1);
        }
        *active = Some((name.to_owned(), typed.iter().map(|(_, t)| *t).collect()));
        ctx.current = Some((
            name.to_owned(),
            Function {
                params: typed.iter().map(|(_, t)| *t).collect(),
                ret: declared.flatten(),
                defaults,
                recursive: false,
            },
        ));
        ctx.recursion.set(false);
        ctx.later.remove(name);
        ctx.ret = None;
        ctx.value_fn = !receiver;
        ctx.process = false;

        return Ok(());
    }
    ctx.process = match s {
        "func _ready():" => false,
        "func _process(delta):" => true,
        _ => return Err(err("attendu : extends, var, func _ready(): ou func _process(delta):")),
    };
    if funcs[ctx.process as usize] {
        return Err(err("fonction déjà définie"));
    }
    funcs[ctx.process as usize] = true;

    Ok(())
}
