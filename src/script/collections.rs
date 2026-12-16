use super::*;

impl Context<'_> {
    /// `stats[cle]` avec une clé calculée : toutes les entrées doivent avoir le même type.
    /// Une clé inconnue désigne une valeur neutre.
    pub(super) fn dict_lookup(&self, name: &str, index: &str) -> Option<Expr> {
        let entries = self.dicts.get(name.trim())?;
        let t = entries.first()?.1;
        if entries.iter().any(|(_, u)| *u != t) {
            return None;
        }
        let (k, Str) = self.expr(index)? else { return None };
        let owner = self.owner;
        let name = name.trim();
        let mut body = format!("atelier_text k={k};");
        for (key, _) in entries {
            body += &format!("if(k==\"{key}\")return v_{owner}_{name}__{key};");
        }
        let none = if t == NodeRef { "atelier_none()" } else { "{}" };
        let ty = cpp_type(t);
        body += &format!("static {ty} none{{}};none={ty}{none};return none;");
        if t == NodeRef {
            body = body.replace("none=Node*atelier_none();", "none=atelier_none();");
        }
        Some((format!("([&]()->{ty}&{{{body}}}())"), t))
    }
    /// `[1, 2, 3]` en tableau de taille variable nommé `cpp`.
    pub(super) fn list_decl(&self, cpp: &str, elem: Option<Ty>, val: &str) -> Result<(String, Ty), String> {
        if let Some(split) = self.split(cpp, val) {
            if elem.is_some_and(|e| e != Str) {
                return Err("split() donne un Array[String]".into());
            }
            return Ok((
                format!("[[maybe_unused]] bn::vector<atelier_text,{LIST_MAX}> {cpp};{split}\n"),
                Str,
            ));
        }
        let inner = val
            .trim()
            .strip_prefix('[')
            .and_then(|v| v.strip_suffix(']'))
            .filter(|v| balanced(v))
            .ok_or("valeur attendue : [] ou [1, 2, 3]")?;
        let items = split_list(inner).ok_or("élément vide dans le tableau")?;
        if items.len() > LIST_MAX {
            return Err(format!("un tableau Array contient {LIST_MAX} éléments au plus"));
        }
        let mut values = vec![];
        let mut elem = elem;
        for item in items {
            match self.expr(item) {
                Some((v, t)) if elem.unwrap_or(t) == t && arr_of(t).is_some() => {
                    elem = Some(t);
                    values.push(format!("{cpp}.push_back({v});"));
                }
                _ => return Err("élément de tableau invalide ou d’un autre type".into()),
            }
        }
        let elem = elem.unwrap_or(Num);
        Ok((
            format!(
                "[[maybe_unused]] bn::vector<{},{LIST_MAX}> {cpp};{}\n",
                cpp_type(elem),
                values.concat()
            ),
            elem,
        ))
    }
    /// `x in tableau` et `"clé" in dictionnaire`.
    pub(super) fn membership(&self, s: &str) -> Option<Expr> {
        let i = find_top(s, " in ")?;
        let (a, b) = (s[..i].trim(), s[i + 4..].trim());
        if let Some(entries) = self.dicts.get(b) {
            if let Some(key) = text_literal(a) {
                return Some((entries.iter().any(|(k, _)| k == key).to_string(), Bool));
            }
            let (k, Str) = self.expr(a)? else { return None };
            let tests: Vec<String> = entries.iter().map(|(e, _)| format!("k==\"{e}\"")).collect();
            return Some((
                format!("([&](){{atelier_text k={k};return {};}}())", tests.join("||")),
                Bool,
            ));
        }
        if self.array(b).is_none() {
            let ((x, Str), (y, Str)) = (self.expr(a)?, self.expr(b)?) else {
                return None;
            };
            return Some((format!("(atelier_tfind({y},{x},0)>=0)"), Bool));
        }
        let (obj, t, _) = self.array(b)?;
        let (v, u) = self.expr(a)?;
        (t == u).then(|| (format!("atelier_has({obj},{v})"), Bool))
    }
    /// Méthodes de tableau et de dictionnaire qui renvoient une valeur.
    pub(super) fn data_query(&self, s: &str) -> Option<Expr> {
        let (name, method) = s.split_once('.')?;
        if let Some(entries) = self.dicts.get(name.trim()) {
            if method == "size()" {
                return Some((format!("bn::fixed({})", entries.len()), Num));
            }
            if method == "is_empty()" {
                return Some(("false".into(), Bool));
            }
            let key = text_literal(call(method, "has")?)?;
            return Some((entries.iter().any(|(k, _)| k == key).to_string(), Bool));
        }
        let (obj, t, kind) = self.array(name)?;
        match method {
            "size()" => return Some((format!("bn::fixed(atelier_size({obj}))"), Num)),
            "is_empty()" => return Some((format!("(atelier_size({obj})==0)"), Bool)),
            "back()" => return Some((format!("atelier_at({obj},bn::fixed(atelier_size({obj})-1))"), t)),
            "front()" => return Some((format!("atelier_at({obj},bn::fixed(0))"), t)),
            "pop_back()" if kind == Kind::List => return Some((format!("atelier_pop_back({obj})"), t)),
            "pop_front()" if kind == Kind::List => return Some((format!("atelier_pop_front({obj})"), t)),
            _ => (),
        }
        for (m, f, out) in [("has", "atelier_has", Bool), ("find", "atelier_find", Num)] {
            if let Some(a) = call(method, m) {
                let (v, u) = self.expr(a)?;
                return (u == t).then(|| (format!("{f}({obj},{v})"), out));
            }
        }
        None
    }
    /// Méthodes de tableau employées comme instruction.
    /// `texte.split(",")` rempli dans le tableau `cpp` ; 32 morceaux au plus.
    pub(super) fn split(&self, cpp: &str, val: &str) -> Option<String> {
        let (base, method) = last_dot(val.trim())?;
        let (name, args) = invocation(method)?;
        if name != "split" {
            return None;
        }
        let a = arguments(args)?;
        let (v, Str) = self.expr(base)? else { return None };
        let (sep, keep) = match a.as_slice() {
            [sep] => (sep, "true".to_owned()),
            [sep, keep] => match self.expr(keep)? {
                (k, Bool) => (sep, k),
                _ => return None,
            },
            _ => return None,
        };
        let (sep, Str) = self.expr(sep)? else { return None };
        Some(format!("atelier_split({cpp},{v},{sep},{keep});"))
    }
    pub(super) fn data_action(&self, s: &str) -> Option<String> {
        // mots = texte.split(" ")
        if let Some((lhs, rhs)) = s.split_once(" = ") {
            if let Some((obj, Str, Kind::List)) = self.array(lhs.trim()) {
                return self.split(&obj, rhs);
            }
        }
        let (name, method) = s.split_once('.')?;
        let (obj, t, kind) = self.array(name)?;
        if let Some((v, _)) = self.data_query(s) {
            return Some(format!("{v};"));
        }
        if kind != Kind::List {
            return None;
        }
        if method == "clear()" {
            return Some(format!("{obj}.clear();"));
        }
        for (m, f) in [
            ("append", "atelier_append"),
            ("push_back", "atelier_append"),
            ("push_front", "atelier_push_front"),
            ("erase", "atelier_erase"),
        ] {
            if let Some(a) = call(method, m) {
                let (v, u) = self.expr(a)?;
                return (u == t).then(|| format!("{f}({obj},{v});"));
            }
        }
        if let Some(a) = call(method, "remove_at") {
            let (i, Num) = self.expr(a)? else { return None };
            return Some(format!("atelier_remove_at({obj},{i});"));
        }
        let args = arguments(call(method, "insert")?)?;
        let [i, v] = args.as_slice() else { return None };
        let ((i, Num), (v, u)) = (self.expr(i)?, self.expr(v)?) else {
            return None;
        };
        (u == t).then(|| format!("atelier_insert({obj},{i},{v});"))
    }
}
