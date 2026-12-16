use super::*;

impl Context<'_> {
    /// `$Horloge.timeout.connect(fin)` : (clé, nœud, signal, fonction, connecté).
    pub(super) fn connection(&self, s: &str) -> Option<(String, String, String, String, bool)> {
        for (verb, on) in [(".connect(", true), (".disconnect(", false)] {
            if let Some((left, f)) = s.strip_suffix(')').and_then(|v| v.rsplit_once(verb)) {
                let (obj, signal) = left.rsplit_once('.').unwrap_or(("self", left));
                let n = self.node(obj)?;
                let f = f.trim();
                if !id(f) || !id(signal) {
                    return None;
                }
                let key = format!("conn_{}_{n}_{signal}_{f}", self.owner);
                return Some((key, n, signal.to_owned(), f.to_owned(), on));
            }
        }
        None
    }
    /// Un nom déjà pris dans la portée courante, ou réservé.
    pub(super) fn taken(&self, n: &str) -> bool {
        self.vars.contains_key(n)
            || self.arrays.contains_key(n)
            || self.consts.contains_key(n)
            || self.custom.contains_key(n)
            || self.functions.contains_key(n)
            || self.params.iter().any(|(a, _)| a == n)
            || self.loops.iter().any(|(_, a, _, _)| a == n)
            || self.locals.iter().any(|(_, a, _)| a == n)
            || self.dicts.contains_key(n)
            || self.aliases.contains_key(n)
            || self.preloaded.contains_key(n)
            || BUILTINS.contains(&n)
            || matches!(n, "true" | "false" | "delta" | "self" | "visible" | "x" | "y" | "range")
    }
    /// Fonction appelable sous ce nom : déjà compilée, ou celle en cours (récursion).
    pub(super) fn callee(&self, name: &str) -> Option<Function> {
        if let Some(f) = self.functions.get(name) {
            return Some(f.clone());
        }
        if let Some(l) = self.later.get(name) {
            if self.current.as_ref().is_none_or(|(n, _)| n != name) {
                return self.signature(l);
            }
        }
        let (current, f) = self.current.as_ref().filter(|(n, _)| n == name)?;
        let mut f = f.clone();
        f.ret = f.ret.or(self.ret.flatten());
        let _ = current;
        Some(f)
    }
    /// Signature d’une fonction définie plus bas, lue dans son en-tête.
    pub(super) fn signature(&self, l: &Later) -> Option<Function> {
        let mut f = Function::default();
        for (_, t, d) in typed_parameters(&l.args)? {
            let value = match d {
                Some(d) => Some(self.expr(d).filter(|(_, u)| t.is_none_or(|t| t == *u) && !is_arr(*u))?),
                None => None,
            };
            f.params.push(t.or(value.as_ref().map(|v| v.1)).unwrap_or(Num));
            f.defaults.push(value.map(|v| v.0));
        }
        f.ret = l.declared.flatten();
        Some(f)
    }
    pub(super) fn invoke(&self, name: &str, f: &Function, args: &str) -> Option<String> {
        let mut values = if args.trim().is_empty() {
            vec![]
        } else {
            arguments(args)?
        };
        let required = f.defaults.iter().filter(|d| d.is_none()).count();
        if values.len() < required || values.len() > f.params.len() {
            return None;
        }
        let mut out = vec![];
        let given = values.len();
        values.extend(f.defaults[given..].iter().map(|_| ""));
        for (i, (value, t)) in values.iter().zip(&f.params).enumerate() {
            if i >= given {
                out.push(f.defaults[i].clone()?);
                continue;
            }
            if is_arr(*t) {
                let (obj, e, _) = self.array(value)?;
                if e != elem_of(*t) {
                    return None;
                }
                out.push(obj);
                continue;
            }
            let (e, u) = self.expr(value)?;
            if u != *t {
                return None;
            }
            out.push(e);
        }
        let own = self.current.as_ref().is_some_and(|(n, _)| n == name) && !self.functions.contains_key(name);
        if own {
            self.recursion.set(true);
            out.insert(0, "self_fn".into());
            return Some(format!("self_fn({})", out.join(",")));
        }
        // Définie plus bas : appel par une référence liée une fois toutes les fonctions créées.
        if !self.functions.contains_key(name) && self.later.contains_key(name) {
            if f.params.iter().any(|t| is_arr(*t)) {
                return None;
            }
            self.forward.borrow_mut().insert(name.to_owned());
            return Some(format!("ref_{}_{name}({})", self.owner, out.join(",")));
        }
        if f.recursive {
            out.insert(0, format!("fn_{}_{name}", self.owner));
        }
        Some(format!("fn_{}_{name}({})", self.owner, out.join(",")))
    }
}
