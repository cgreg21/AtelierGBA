use super::*;
pub fn compile_mode(
    p: &Value,
    nodes: &Value,
    owner: &str,
    src: &str,
    debug: bool,
) -> Result<(String, String, String), String> {
    let events = event_names(p, nodes)?;
    let mut ctx = Context::new(p, nodes, owner, src);
    let mut decl = String::new();
    let mut ready = String::new();
    let mut step = String::new();
    let mut blocks: Vec<bool> = Vec::new();
    let mut level = 0;
    let mut pending = false;
    let mut helper = String::new();
    let mut signals = String::new();
    let mut active: Option<(String, Vec<Ty>)> = None;
    // En-tête C++ de la fonction en cours, et retour annoncé par `->`.
    let mut header = String::new();
    // await dans _ready : étape en cours, code des étapes, locales de l’étape 0.
    let mut stage = 0usize;
    let mut staged = String::new();
    let mut stage_base: Option<usize> = None;
    // Locales du premier niveau déclarées après un await : déclarées pour toute la scène,
    // elles restent visibles aux étapes suivantes.
    let mut hoisted: Vec<(usize, String, Ty)> = vec![];
    // Récepteur de signal qui attend : ses étapes, reprises par la boucle de jeu.
    let receivers = waiting_receivers(src);
    let mut rstage = 0usize;
    let mut rstaged = String::new();
    let mut rkey = String::new();
    let mut funcs = [false; 2];
    let mut extends = false;
    let inlined = crate::groups::expand(nodes, owner, inline_awaits(src)?)?;
    for (idx, line) in inlined.iter().map(|(i, l)| (*i, l.as_str())) {
        // Une fonction définie plus bas, qui renvoie une valeur sans l’annoncer par `->`.
        let hint: String = ctx
            .later
            .iter()
            .filter(|(n, l)| l.valued && l.declared.is_none() && line.contains(&format!("{n}(")))
            .map(|(n, _)| {
                format!(" · {n} est définie plus bas : annoncer son retour, par exemple func {n}() -> int:")
            })
            .next()
            .unwrap_or_default();
        let err = |msg: &str| format!("ligne {} · {msg}{hint}\n{line}", idx + 1);
        let expanded =
            crate::refs::expand(nodes, owner, &crate::refs::node_paths(line)).map_err(|msg| err(&msg))?;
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
        let declared = s
            .strip_prefix("func ")
            .and_then(|b| b.strip_suffix(':'))
            .and_then(|b| b.rsplit_once("->"))
            .map(|(_, r)| match r.trim() {
                "void" => None,
                t => annotation(t),
            });
        let normal;
        let s = match plain_func(s) {
            Some(n) => {
                normal = n;
                normal.as_str()
            }
            None => s,
        };
        let dst = if active.is_some() && rstage > 0 {
            &mut rstaged
        } else if active.is_some() {
            &mut helper
        } else if ctx.process {
            &mut step
        } else if stage > 0 {
            &mut staged
        } else {
            &mut ready
        };
        let mut can_else = false;
        while level > depth {
            if level > 1 {
                can_else = blocks.pop().unwrap_or(false);
                *dst += "}\n"
            }
            ctx.locals.retain(|(d, _, _)| *d < level);
            ctx.matches.retain(|m| m.0 < level);
            ctx.breakable.retain(|d| *d < level);
            level -= 1;
        }
        ctx.loops.retain(|(d, ..)| *d <= depth);
        if depth == 0 {
            ctx.params.clear();
            ctx.waiting_receiver = None;
            if active.take().is_some() {
                finish_function(&mut ctx, &mut helper, &header).map_err(|e| err(&e))?;
            }
            if rstage > 0 {
                staged += &std::mem::take(&mut rstaged);
                staged += "}\n";
                rstage = 0;
            }
            if stage > 0 {
                staged += "}\n";
                stage = 0;
            }

            if !declaration(&mut ctx, s, &err, &mut decl, &funcs, &mut extends)? {
                let scope = FunctionScope {
                    events: &events,
                    receivers: &receivers,
                    funcs: &mut funcs,
                    header: &mut header,
                    helper: &mut helper,
                    decl: &mut decl,
                    signals: &mut signals,
                    rkey: &mut rkey,
                    active: &mut active,
                };
                begin_function(&mut ctx, s, &err, scope, declared, debug, idx)?;
                level = 1;
                pending = true;
            }
        } else if control_flow(
            &mut ctx,
            s,
            &err,
            depth,
            dst,
            BlockScope {
                level: &mut level,
                pending: &mut pending,
                blocks: &mut blocks,
            },
        )? {
            continue;
        } else if let Some(body) = s.strip_prefix("var ") {
            // Variable locale, visible jusqu’à la fin de son bloc.
            let (raw, val) = match body.split_once('=') {
                Some((n, v)) => (n, Some(v)),
                None => (body, None),
            };
            let (name, ann) = var_name(raw);
            if !id(name) || ctx.taken(name) {
                return Err(err("nom de variable locale invalide ou déjà pris"));
            }
            let list = match ann.and_then(list_annotation) {
                Some(None) => return Err(err("type attendu : Array[int], Array[float] ou Array[bool]")),
                other => other.flatten(),
            };
            if list.is_some() || val.is_some_and(|v| v.trim().starts_with('[') || ctx.split("_", v).is_some()) {
                let (code, elem) = ctx
                    .list_decl(&format!("l_{owner}_{name}"), list, val.unwrap_or("[]"))
                    .map_err(|e| err(&e))?;
                *dst += &code;
                ctx.locals
                    .push((depth, name.to_owned(), arr_of(elem).unwrap_or(NumArr)));
                continue;
            }
            if val.is_some_and(|v| v.trim().starts_with('{')) {
                return Err(err("les dictionnaires se déclarent en tête du script"));
            }
            let ann = match ann {
                Some(a) => Some(
                    annotation(a).ok_or_else(|| err("type attendu : int, float, bool, String ou Array[int]"))?,
                ),
                None => None,
            };
            let (v, t) = match (val, ann) {
                (Some(v), _) => ctx.expr(v).ok_or_else(|| err("valeur initiale invalide"))?,
                (None, Some(Bool)) => ("false".into(), Bool),
                (None, Some(Num)) => ("bn::fixed(0)".into(), Num),
                (None, Some(NodeRef)) => ("atelier_none()".into(), NodeRef),
                (None, Some(Vec2)) => ("atelier_vec{}".into(), Vec2),
                (None, Some(_)) => ("atelier_text()".into(), Str),
                (None, None) => return Err(err("exemple : var n = 0 ou var n: int")),
            };
            if ann.is_some_and(|a| a != t) {
                return Err(err("la valeur ne correspond pas au type annoncé"));
            }
            let in_receiver = active.as_ref().is_some_and(|(n, _)| receivers.contains(n));
            if depth == 1 && (in_receiver || stage > 0 && active.is_none() && !ctx.process) {
                decl += &format!("[[maybe_unused]] {} l_{owner}_{name}{{}};\n", cpp_type(t));
                *dst += &format!("l_{owner}_{name}={v};\n");
                hoisted.push((depth, name.to_owned(), t));
            } else {
                *dst += &format!("[[maybe_unused]] {} l_{owner}_{name}={v};\n", cpp_type(t));
            }
            ctx.locals.push((depth, name.to_owned(), t));
        } else if let Some(what) = s.strip_prefix("await ") {
            // await dans _ready : la suite devient une étape, reprise par _process
            // dès que l’attente se termine. Les locales d’avant le premier await restent visibles.
            let waiting = active.as_ref().is_some_and(|(n, _)| receivers.contains(n));
            if (active.is_some() && !waiting) || ctx.process || depth != 1 {
                return Err(err("await s’écrit au premier niveau de _ready(), d’un récepteur de signal ou d’une fonction qu’ils appellent"));
            }
            if waiting {
                let (setup, cond) = await_condition(&ctx, &events, what.trim(), &rkey)
                    .ok_or_else(|| err("await attend un signal : $Horloge.timeout, fini, get_tree().create_timer(1.5).timeout ou get_tree().process_frame"))?;
                let next = rstage + 1;
                *dst += &format!("{setup}stage_{rkey}={next};\n");
                let open = format!("if(stage_{rkey}=={next}&&({cond})){{stage_{rkey}=0;\n");
                if rstage > 0 {
                    *dst += "}\n";
                }
                rstaged += &open;
                rstage = next;
                continue;
            }
            let (setup, cond) = await_condition(&ctx, &events, what.trim(), owner)
                .ok_or_else(|| err("await attend un signal : $Horloge.timeout, fini, get_tree().create_timer(1.5).timeout ou get_tree().process_frame"))?;
            if stage_base.is_none() {
                decl += &format!("int stage_{owner}=0;\nint wait_{owner}=0;\n");
            }
            let base = *stage_base.get_or_insert(ctx.locals.len());
            ctx.locals.truncate(base);
            ctx.locals.extend(hoisted.iter().cloned());
            let next = stage + 1;
            *dst += &format!("{setup}stage_{owner}={next};\n");
            let open = format!("if(stage_{owner}=={next}&&({cond})){{stage_{owner}=0;\n");
            if stage > 0 {
                *dst += "}\n";
                *dst += &open;
            } else {
                staged += &open;
            }
            stage = next;
        } else {
            let scope = BlockScope {
                level: &mut level,
                pending: &mut pending,
                blocks: &mut blocks,
            };
            statement(
                &mut ctx,
                s,
                &err,
                dst,
                scope,
                active.is_some(),
                rstage,
                can_else,
                debug,
                idx,
            )?;
        }
    }
    if pending {
        return Err(format!("ligne {} · bloc vide, utiliser pass", src.lines().count()));
    }
    let dst = if active.is_some() && rstage > 0 {
        &mut rstaged
    } else if active.is_some() {
        &mut helper
    } else if ctx.process {
        &mut step
    } else if stage > 0 {
        &mut staged
    } else {
        &mut ready
    };
    for _ in 1..level {
        *dst += "}\n"
    }
    if active.take().is_some() {
        finish_function(&mut ctx, &mut helper, &header)?;
    }
    if rstage > 0 {
        staged += &rstaged;
        staged += "}\n";
    }
    if stage > 0 {
        staged += "}\n";
    }
    let mut seen = std::collections::HashSet::new();
    for (key, n, signal, f, line) in std::mem::take(&mut ctx.connections) {
        if !seen.insert(key.clone()) {
            continue;
        }
        let err = |msg: &str| format!("ligne {line} · {msg}");
        let fun = ctx
            .functions
            .get(&f)
            .ok_or_else(|| err(&format!("fonction inconnue pour connect · {f}")))?;
        decl += &format!("bool {key}=false;\n");
        let event = format!("{n}_{signal}");
        if events.contains(&event) {
            let arity = event_args(p, nodes, &event).len();
            if fun.params.len() != arity || fun.params.iter().any(|t| *t != Num) {
                return Err(err(&format!("ce signal passe {arity} nombre(s) à la fonction")));
            }
            let inputs = (0..arity)
                .map(|i| format!("arg{i}_{event}"))
                .collect::<Vec<_>>()
                .join(",");
            signals += &format!("if({key}&&event_{event})fn_{owner}_{f}({inputs});\n");
            continue;
        }
        if !fun.params.is_empty() {
            return Err(err("ce signal intégré ne passe aucune valeur"));
        }
        let v = &nodes[&n];
        let kind = text(v, "type");
        let player = crate::gameplay::player(v);
        let field = match signal.as_str() {
            "timeout" if kind == "Timer" => "timeout",
            "collected" if kind == "Pickup2D" => "collected",
            "picked" if player => "picked",
            "hurt" if player => "hurt",
            "finished" if matches!(kind, "DialogBox" | "ChoiceMenu") => "finished",
            "body_entered" if kind == "Area2D" => {
                let players: Vec<String> = nodes
                    .as_object()
                    .unwrap()
                    .iter()
                    .filter(|(_, w)| {
                        matches!(
                            text(w, "type"),
                            "Player2D" | "ActionHero2D" | "RpgParty" | "Platformer2D"
                        )
                    })
                    .map(|(q, _)| format!("n_{n}.overlaps(n_{q})"))
                    .collect();
                if players.is_empty() {
                    return Err(err("body_entered requiert un joueur"));
                }
                decl += &format!("bool inside_{key}=false;\n");
                signals += &format!(
                    "{{bool now={};if(now&&!inside_{key}&&{key})fn_{owner}_{f}();inside_{key}=now;}}\n",
                    players.join("||")
                );
                continue;
            }
            _ => return Err(err(&format!("signal inconnu ou de type incorrect · {n}.{signal}"))),
        };
        signals += &format!("if({key}&&n_{n}.{field})fn_{owner}_{f}();\n");
    }
    // Fonctions appelées avant leur définition : une référence déclarée avant toutes
    // les fonctions, liée après elles, avec une garde de profondeur pour la récursion croisée.
    let mut refs = String::new();
    for name in ctx.forward.take() {
        let f = ctx
            .functions
            .get(&name)
            .ok_or_else(|| format!("fonction {name} appelée mais jamais définie"))?;
        let r = f.ret.map_or("void", cpp_type);
        let types: Vec<&str> = f.params.iter().map(|t| cpp_type(*t)).collect();
        let plist: Vec<String> = types.iter().enumerate().map(|(i, t)| format!("{t} a{i}")).collect();
        let mut call: Vec<String> = (0..types.len()).map(|i| format!("a{i}")).collect();
        if f.recursive {
            call.insert(0, format!("fn_{owner}_{name}"));
        }
        refs += &format!("atelier_ref<{r}({})> ref_{owner}_{name};\n", types.join(","));
        helper += &format!(
            "int depth_ref_{owner}_{name}=0;\nauto bound_{owner}_{name}=[&]({})->{r}{{atelier_depth guard(depth_ref_{owner}_{name});if(depth_ref_{owner}_{name}>{MAX_DEPTH}){}return fn_{owner}_{name}({});}};\nref_{owner}_{name}.bind(bound_{owner}_{name});\n",
            plist.join(","),
            fallback(f.ret),
            call.join(",")
        );
    }
    decl += &refs;
    decl += &helper;
    Ok((decl, ready, signals + &staged + &step))
}
