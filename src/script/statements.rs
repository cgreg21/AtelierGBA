use super::*;
pub(super) fn control_flow(
    ctx: &mut Context,
    s: &str,
    err: LineError<'_>,
    depth: usize,
    dst: &mut String,
    scope: BlockScope,
) -> Result<bool, String> {
    let owner = ctx.owner;
    let BlockScope { level, pending, blocks } = scope;
    if let Some(&(_, ref var, ty, count, wild)) = ctx.matches.last().filter(|m| m.0 == depth) {
        // Motif d’un match : `1:`, `REPOS, MARCHE:` ou `_:`.
        let pattern = s
            .strip_suffix(':')
            .map(str::trim)
            .ok_or_else(|| err("motif attendu, par exemple 1: ou _:"))?;
        if wild {
            return Err(err("aucun motif après _"));
        }
        let var = var.clone();
        let code = if pattern == "_" {
            if count == 0 {
                "if(true){\n".to_owned()
            } else {
                "else{\n".to_owned()
            }
        } else {
            let mut tests = vec![];
            for value in split_list(pattern).ok_or_else(|| err("motif invalide"))? {
                match ctx.expr(value) {
                    Some((v, t)) if t == ty => tests.push(format!("{var}=={v}")),
                    _ => return Err(err("motif invalide ou d’un autre type que la valeur testée")),
                }
            }
            format!("{}if({}){{\n", if count == 0 { "" } else { "else " }, tests.join("||"))
        };
        *dst += &code;
        if let Some(m) = ctx.matches.last_mut() {
            m.3 += 1;
            m.4 = pattern == "_";
        }
        blocks.push(false);
        *level += 1;
        *pending = true;
    } else if let Some(value) = s.strip_prefix("match ").and_then(|v| v.strip_suffix(':')) {
        let (v, t) = ctx.expr(value).ok_or_else(|| err("valeur de match invalide"))?;
        ctx.counter += 1;
        let var = format!("m_{owner}_{}", ctx.counter);
        *dst += &format!("{{[[maybe_unused]] auto {var}={v};\n");
        blocks.push(false);
        *level += 1;
        ctx.matches.push((*level, var, t, 0, false));
        *pending = true;
    } else if let Some(condition) = s.strip_prefix("while ").and_then(|v| v.strip_suffix(':')) {
        let Some((test, Bool)) = ctx.expr(condition) else {
            return Err(err("condition invalide, vérifier les noms et types"));
        };
        *dst += &format!("while({test}){{\n");
        blocks.push(false);
        *level += 1;
        ctx.breakable.push(*level);
        *pending = true;
    } else if s == "break" || s == "continue" {
        if ctx.breakable.is_empty() {
            return Err(err("break et continue s’utilisent dans une boucle for ou while"));
        }
        *dst += &format!("{s};\n");
    } else if let Some(header) = s.strip_prefix("for ").and_then(|v| v.strip_suffix(':')) {
        let (name, source) = header
            .split_once(" in ")
            .ok_or_else(|| err("exemple : for i in range(4): ou for valeur in tableau:"))?;
        let name = name.trim();
        let source = source.trim();
        if !id(name) || ctx.taken(name) {
            return Err(err("nom de variable de boucle invalide ou déjà pris"));
        }
        let int = |e: &str| -> Result<String, String> {
            match ctx.expr(e) {
                Some((v, Num)) => Ok(format!("bn::fixed({v}).integer()")),
                _ => Err(err("borne de range invalide · nombre attendu")),
            }
        };
        let dict = ctx
            .dicts
            .get(source.trim_end_matches(".keys()"))
            .map(|e| (false, e))
            .or_else(|| {
                ctx.dicts
                    .get(source.strip_suffix(".values()").unwrap_or(""))
                    .map(|e| (true, e))
            });
        let (head, cpp, t) = if let Some((values, entries)) = dict {
            let dname = source.split('.').next().unwrap_or(source);
            if values {
                let t = entries[0].1;
                if entries.iter().any(|(_, u)| *u != t) {
                    return Err(err("values() demande des valeurs du même type"));
                }
                let list: Vec<String> = entries.iter().map(|(k, _)| format!("v_{owner}_{dname}__{k}")).collect();
                (
                    format!("for(auto loop_{name}:{{{}}}){{\n", list.join(",")),
                    format!("loop_{name}"),
                    t,
                )
            } else {
                let list: Vec<String> = entries.iter().map(|(k, _)| format!("atelier_text(\"{k}\")")).collect();
                (
                    format!("for(atelier_text loop_{name}:{{{}}}){{\n", list.join(",")),
                    format!("loop_{name}"),
                    Str,
                )
            }
        } else if let Some(fill) = ctx.split("v", source) {
            // for mot in texte.split(","): un tableau temporaire, vivant le temps de la boucle.
            (
                format!(
                    "for(auto loop_{name}:([&](){{bn::vector<atelier_text,{LIST_MAX}> v;{fill}return v;}}())){{\n"
                ),
                format!("loop_{name}"),
                Str,
            )
        } else if let Some((obj, t, _)) = ctx.array(source) {
            (format!("for(auto loop_{name}:{obj}){{\n"), format!("loop_{name}"), t)
        } else {
            let bounds = match call(source, "range") {
                Some(args) => arguments(args)
                    .filter(|a| (1..=3).contains(&a.len()))
                    .ok_or_else(|| err("range(fin), range(début, fin) ou range(début, fin, pas)"))?,
                None => vec![source],
            };
            let (from, to) = match bounds.len() {
                1 => ("0".to_owned(), int(bounds[0])?),
                _ => (int(bounds[0])?, int(bounds[1])?),
            };
            let step = match bounds.get(2) {
                Some(v) => v
                    .trim()
                    .parse::<i32>()
                    .ok()
                    .filter(|v| *v != 0 && v.abs() <= 32000)
                    .ok_or_else(|| err("le pas de range est un entier non nul"))?,
                None => 1,
            };
            let cmp = if step > 0 { "<" } else { ">" };
            // range(5) et range(tableau.size()) gardent le C++ de la 1.0.
            let fixed = bounds.first().filter(|_| bounds.len() == 1).and_then(|b| {
                let b = b.trim();
                b.parse::<u32>().ok().or_else(|| {
                    b.strip_suffix(".size()")
                        .and_then(|a| ctx.arrays.get(a))
                        .map(|(_, n)| *n as u32)
                })
            });
            (
                match fixed {
                    Some(limit) => format!("for(int loop_{name}=0;loop_{name}<{limit};++loop_{name}){{\n"),
                    None => format!("for(int loop_{name}={from},end_{name}={to};loop_{name}{cmp}end_{name};loop_{name}+={step}){{\n"),
                },
                format!("bn::fixed(loop_{name})"),
                Num,
            )
        };
        *dst += &head;
        blocks.push(false);
        *level += 1;
        ctx.loops.push((*level, name.to_owned(), cpp, t));
        ctx.breakable.push(*level);
        *pending = true;
    } else {
        return Ok(false);
    }
    Ok(true)
}
pub(super) fn statement(
    ctx: &mut Context,
    s: &str,
    err: LineError<'_>,
    dst: &mut String,
    scope: BlockScope,
    in_function: bool,
    rstage: usize,
    can_else: bool,
    debug: bool,
    idx: usize,
) -> Result<(), String> {
    let (p, script) = (ctx.p, text(&ctx.nodes[ctx.owner], "script"));
    let BlockScope { level, pending, blocks } = scope;
    if let Some(args) = call(s, "print") {
        // print("texte", valeur) écrit dans le journal F7 ; rien en F5, F6 et F8.
        let items = if args.trim().is_empty() {
            vec![]
        } else {
            arguments(args).ok_or_else(|| err("exemple : print(\"vie\", vie)"))?
        };
        // Un texte, un vecteur ou plusieurs valeurs : le message entier passe dans le journal,
        // mis bout à bout comme print de GDScript. Sinon, la forme de la 1.0.
        let text = items.iter().filter(|i| quoted(i).is_none()).count() > 1
            || items
                .iter()
                .any(|i| quoted(i).is_none() && matches!(ctx.expr(i), Some((_, Str | Vec2))));
        if text {
            let message = ctx
                .expr(&format!("str({})", items.join(", ")))
                .filter(|(_, t)| *t == Str)
                .ok_or_else(|| err("print affiche des textes, des nombres, des booléens et des Vector2"))?
                .0;
            if debug {
                *dst += &format!("atelier_debug.say(\"{script}.gbs:{} print \",{message});\n", idx + 1);
            }
        } else {
            let mut label = vec![];
            let mut value = None;
            for item in items {
                if let Some(q) = quoted(item) {
                    label.push(q.replace(['"', '\\'], ""));
                } else if value.is_none() {
                    let (e, t) = ctx.expr(item).filter(|(_, t)| matches!(t, Num | Bool)).ok_or_else(|| {
                        err("print affiche un texte entre guillemets et un nombre ou un booléen")
                    })?;
                    if label.is_empty() {
                        label.push(item.trim().to_owned());
                    }
                    value = Some(if t == Num {
                        format!("bn::fixed({e}).integer()")
                    } else {
                        format!("(({e})?1:0)")
                    });
                } else {
                    return Err(err("print affiche un texte et une seule valeur"));
                }
            }
            if debug {
                *dst += &format!(
                    "atelier_debug.trace(\"{script}.gbs:{} print {}\",{});\n",
                    idx + 1,
                    label.join(" "),
                    value.unwrap_or_else(|| "0".into())
                );
            }
        }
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
        *level += 1;
        *pending = true;
    } else if s == "return" || s.starts_with("return ") {
        if !in_function {
            return Err(err(
                "return s’utilise dans une fonction définie avec func, pas dans _ready ni _process",
            ));
        }
        if rstage > 0 {
            return Err(err("return après un await : la fin du récepteur termine l’attente"));
        }
        let value = s["return".len()..].trim();
        let result = if value.is_empty() {
            None
        } else if !ctx.value_fn {
            return Err(err("un récepteur de signal ne renvoie pas de valeur"));
        } else {
            Some(ctx.expr(value).ok_or_else(|| err("valeur de retour invalide"))?)
        };
        let t = result.as_ref().map(|(_, t)| *t);
        if ctx.ret.is_some_and(|r| r != t) {
            return Err(err("chaque return de la fonction doit renvoyer le même type de valeur"));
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
        *level += 1;
        *pending = true;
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
                if let Some(l) = ctx.later.get(name) {
                    if l.valued && l.declared.is_none() {
                        return err(&format!("{name} est définie plus bas : annoncer son retour, par exemple func {name}() -> int:"));
                    }
                    return err(&format!("{name} est définie plus bas · vérifier les arguments ; un tableau ne se passe qu’à une fonction définie plus haut"));
                }
                return err(&format!("fonction inconnue · {name}"));
            }
            err("instruction, nœud, scène ou type incorrect")
        })?;
        if debug {
            if let Some(what) = traced(s) {
                *dst += &format!("atelier_debug.trace(\"{script}.gbs:{} {what}\",0);\n", idx + 1);
            }
        }
        if let Some((key, n, signal, f, _)) = ctx.connection(s) {
            ctx.connections.push((key, n, signal, f, idx + 1));
        }
        *dst += &code;
        *dst += "\n";
    }
    Ok(())
}
