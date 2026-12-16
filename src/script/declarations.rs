use super::*;
pub(super) fn declaration(
    ctx: &mut Context,
    s: &str,
    err: LineError<'_>,
    decl: &mut String,
    funcs: &[bool; 2],
    extends: &mut bool,
) -> Result<bool, String> {
    let (owner, nodes) = (ctx.owner, ctx.nodes);
    if let Some(kind) = s.strip_prefix("extends ") {
        if *extends
            || !ctx.functions.is_empty()
            || funcs.contains(&true)
            || !ctx.vars.is_empty()
            // Comme GDScript : le type du nœud ou l’une de ses classes parentes.
            || !crate::classes::inherits(text(&nodes[owner], "type"), kind)
        {
            return Err(err("type de nœud incompatible ou extends mal placé"));
        }
        *extends = true;
    } else if let Some(signal) = s.strip_prefix("signal ") {
        let (signal, args) = signature(signal)
            .ok_or_else(|| err("signal attendu · signal points(valeur) · 4 paramètres maximum"))?;
        if !id(signal) || !ctx.functions.is_empty() || funcs.contains(&true) || ctx.vars.contains_key(signal) {
            return Err(err("signal invalide ou placé après une fonction"));
        }
        ctx.custom.insert(signal.into(), args.len());
    } else if let Some(var) = var_body(s) {
        let slot = save_decl(s).map(|(n, _)| save_index(n));
        let (name, val) = match var.split_once('=') {
            Some(pair) => pair,
            None => match var_name(var).1 {
                Some("bool") => (var, "false"),
                Some("int" | "float") => (var, "0"),
                Some("String") => (var, "\"\""),
                Some(a) if a.starts_with("Array[") => (var, "[]"),
                Some(a) if node_type(a) => (var, "null"),
                Some("Vector2") => (var, "Vector2.ZERO"),
                _ => return Err(err("exemple : var score = 0 ou var score: int")),
            },
        };
        let (name, ann) = var_name(name);
        let list = match ann.and_then(list_annotation) {
            Some(None) => return Err(err("type attendu : Array[int], Array[float] ou Array[bool]")),
            Some(e) => e,
            None => None,
        };
        let dict = ann == Some("Dictionary");
        let ann = match ann {
            Some(_) if list.is_some() || dict => None,
            Some(a) => Some(
                annotation(a)
                    .ok_or_else(|| err("type attendu : int, float, bool, String, Array[int] ou Dictionary"))?,
            ),
            None => None,
        };
        if !ctx.functions.is_empty() || funcs.contains(&true) || !id(name) || ctx.taken(name) {
            return Err(err("nom ou emplacement de variable invalide"));
        }
        if let Some(slot) = slot {
            let slot = slot.ok_or_else(|| err("@save attend une case de 0 à 31"))?;
            let t = match val.trim() {
                "0" => Num,
                "false" => Bool,
                _ => return Err(err("@save part de 0 ou false, la valeur d’une case jamais enregistrée")),
            };
            *decl += &if t == Num {
                format!("[[maybe_unused]] bn::fixed v_{owner}_{name}=bn::fixed(inventory.values[{slot}]);\n")
            } else {
                format!("[[maybe_unused]] bool v_{owner}_{name}=inventory.values[{slot}]!=0;\n")
            };
            ctx.vars.insert(name.to_owned(), t);
            ctx.saved.insert(name.to_owned(), slot);
            return Ok(true);
        }
        if (list.is_some() || dict || val.trim().starts_with(['{', '"']) || val.trim() == "[]")
            && s.starts_with("@export ")
        {
            return Err(err("@export accepte un nombre ou un booléen"));
        }
        if list.is_some() || val.trim() == "[]" || ctx.split("_", val).is_some() {
            let (code, elem) = ctx
                .list_decl(&format!("v_{owner}_{name}"), list, val)
                .map_err(|e| err(&e))?;
            *decl += &code;
            ctx.vars.insert(name.to_owned(), arr_of(elem).unwrap_or(NumArr));
            return Ok(true);
        }
        // Une référence jamais réaffectée désigne le nœud lui-même.
        if let Some(n) = ctx.node(val).filter(|_| !ctx.reassigned.contains(name)) {
            if ann.is_some_and(|a| a != NodeRef) || s.starts_with("@export ") {
                return Err(err("la valeur ne correspond pas au type annoncé"));
            }
            ctx.aliases.insert(name.to_owned(), n);
            return Ok(true);
        }
        if dict || val.trim().starts_with('{') {
            let inner = val
                .trim()
                .strip_prefix('{')
                .and_then(|v| v.strip_suffix('}'))
                .filter(|v| balanced(v));
            let items = inner
                .and_then(split_list)
                .filter(|i| !i.is_empty() && i.len() <= LIST_MAX)
                .ok_or_else(|| err("dictionnaire attendu · {\"vie\": 3, \"nom\": \"Ari\"}"))?;
            let mut entries: Vec<(String, Ty)> = vec![];
            for item in items {
                let (k, v) = item
                    .split_once(':')
                    .ok_or_else(|| err("entrée attendue · \"clé\": valeur"))?;
                let key = text_literal(k)
                    .filter(|k| id(k) && !entries.iter().any(|(e, _)| e == k))
                    .ok_or_else(|| err("clé attendue : un nom entre guillemets, sans doublon"))?;
                let (v, t) = ctx
                    .expr(v)
                    .filter(|(_, t)| !is_arr(*t))
                    .ok_or_else(|| err("valeur de dictionnaire invalide"))?;
                *decl += &format!("[[maybe_unused]] {} v_{owner}_{name}__{key}={v};\n", cpp_type(t));
                entries.push((key.to_owned(), t));
            }
            ctx.dicts.insert(name.to_owned(), entries);
            return Ok(true);
        }
        if let Some(items) = array_items(val) {
            if s.starts_with("@export ") {
                return Err(err("@export n’accepte pas les tableaux"));
            }
            let items = items.map_err(|e| err(&e))?;
            let mut values = vec![];
            let mut ty = None;
            for item in &items {
                let (v, t) = ctx.expr(item).ok_or_else(|| err("élément de tableau invalide"))?;
                if ty.is_some_and(|u| u != t) {
                    return Err(err("les éléments d’un tableau doivent être du même type"));
                }
                ty = Some(t);
                values.push(v);
            }
            let t = ty.unwrap_or(Num);
            let n = values.len();
            *decl += &format!(
                "[[maybe_unused]] {} v_{owner}_{name}[{n}]={{{}}};\n[[maybe_unused]] auto at_{owner}_{name}=[](bn::fixed i){{int k=i.integer();return k<0?0:(k>{max}?{max}:k);}};\n",
                cpp_type(t),
                values.join(","),
                max = n - 1
            );
            ctx.arrays.insert(name.to_owned(), (t, n));
            return Ok(true);
        }
        let value;
        let val = if s.starts_with("@export ") {
            let base =
                literal(val).ok_or_else(|| err("@export attend un entier de -32000 à 32000 ou un booléen"))?;
            let field = &nodes[owner]["exports"][name];
            if !field.is_null()
                && (field.is_boolean() != base.is_boolean() || literal(&field.to_string()).is_none())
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
        let (v, t) = ctx.expr(val).ok_or_else(|| err("valeur initiale invalide"))?;
        if ann.is_some_and(|a| a != t) {
            return Err(err("la valeur ne correspond pas au type annoncé"));
        }
        *decl += &format!("[[maybe_unused]] auto v_{owner}_{name}={v};\n");
        ctx.vars.insert(name.to_owned(), t);
    } else if let Some((name, scene, count)) = preload_decl(s) {
        let count = count.unwrap_or(POOL);
        if !(1..=16).contains(&count) {
            return Err(err("@pool attend de 1 à 16 exemplaires"));
        }
        if !id(name) || ctx.taken(name) || !ctx.functions.is_empty() || funcs.contains(&true) {
            return Err(err("nom ou emplacement de preload invalide"));
        }
        let copies: Vec<String> = (1..=count).map(|i| format!("{owner}_{name}{i}")).collect();
        if !copies.iter().all(|c| nodes[c].is_object()) {
            return Err(err(&format!(
                "preload s’emploie dans un script de la scène elle-même, vers une scène existante · {scene}"
            )));
        }
        let list: Vec<String> = copies.iter().map(|c| format!("&n_{c}")).collect();
        ctx.preloaded
            .insert(name.to_owned(), format!("atelier_spawn({{{}}})", list.join(",")));
    } else if let Some(n) = s
        .strip_prefix("const ")
        .and_then(|b| b.split_once('='))
        .and_then(|(_, v)| ctx.node(v))
    {
        let name = var_name(s["const ".len()..].split_once('=').unwrap().0).0;
        if !id(name) || ctx.taken(name) {
            return Err(err("nom de constante invalide ou déjà pris"));
        }
        ctx.aliases.insert(name.to_owned(), n);
    } else if let Some(body) = s.strip_prefix("const ") {
        let (raw, val) = body.split_once('=').ok_or_else(|| err("exemple : const VITESSE = 2"))?;
        let (name, ann) = var_name(raw);
        if !ctx.functions.is_empty() || funcs.contains(&true) || !id(name) || ctx.taken(name) {
            return Err(err("nom ou emplacement de constante invalide"));
        }
        let (v, t) = ctx.expr(val).ok_or_else(|| err("valeur de constante invalide"))?;
        if ann.is_some_and(|a| annotation(a) != Some(t)) {
            return Err(err("la valeur ne correspond pas au type annoncé"));
        }
        *decl += &format!("[[maybe_unused]] const {} c_{owner}_{name}={v};\n", cpp_type(t));
        ctx.consts.insert(name.to_owned(), (format!("c_{owner}_{name}"), t));
    } else if let Some(body) = s.strip_prefix("enum ") {
        let (prefix, list) = match body.trim().split_once('{') {
            Some((n, l)) => (n.trim(), l),
            None => return Err(err("exemple : enum Etat {REPOS, MARCHE}")),
        };
        let list = list
            .trim()
            .strip_suffix('}')
            .ok_or_else(|| err("enum sur une seule ligne : enum Etat {REPOS, MARCHE}"))?;
        if !prefix.is_empty() && (!id(prefix) || ctx.taken(prefix)) {
            return Err(err("nom d’enum invalide"));
        }
        let mut next = 0i32;
        for item in list.split(',').map(str::trim).filter(|i| !i.is_empty()) {
            let (name, value) = match item.split_once('=') {
                Some((n, v)) => (
                    n.trim(),
                    Some(
                        v.trim()
                            .parse::<i32>()
                            .ok()
                            .filter(|v| v.abs() <= 32000)
                            .ok_or_else(|| err("valeur d’enum : entier de -32000 à 32000"))?,
                    ),
                ),
                None => (item, None),
            };
            next = value.unwrap_or(next);
            if !id(name) || ctx.taken(name) {
                return Err(err("nom de valeur d’enum invalide ou déjà pris"));
            }
            let cpp = (format!("bn::fixed({next})"), Num);
            if !prefix.is_empty() {
                ctx.consts.insert(format!("{prefix}.{name}"), cpp.clone());
            }
            ctx.consts.insert(name.to_owned(), cpp);
            next += 1;
        }
    } else {
        return Ok(false);
    }
    Ok(true)
}
