use super::*;

impl Context<'_> {
    pub(super) fn node(&self, s: &str) -> Option<String> {
        let s = s.trim();
        let name = if s == "self" {
            self.owner
        } else if s == "get_parent()" {
            text(&self.nodes[self.owner], "parent")
        } else if let Some(n) = self.aliases.get(s) {
            n.as_str()
        } else {
            s.strip_prefix('$')?
        };
        self.nodes.as_object()?.contains_key(name).then(|| name.to_owned())
    }
    pub(super) fn target(&self, s: &str) -> Option<Expr> {
        if let Some((_, _, t)) = self.locals.iter().rev().find(|(_, n, _)| n == s) {
            return (!is_arr(*t)).then(|| (format!("l_{}_{s}", self.owner), *t));
        }
        if let Some(t) = self.vars.get(s) {
            return (!is_arr(*t)).then(|| (format!("v_{}_{}", self.owner, s), *t));
        }
        if let Some(v) = self.dict_entry(s) {
            return Some(v);
        }
        // v.x et v.y d’un Vector2 ; position.x reste le champ du nœud.
        if let Some((base, f @ ("x" | "y"))) = last_dot(s) {
            if base != "position" && !base.ends_with(".position") {
                if let Some((b, Vec2)) = self.expr(base) {
                    return Some((format!("({b}).{f}"), Num));
                }
            }
        }
        if let Some((name, index)) = subscript(s) {
            let (obj, t, kind) = self.array(name)?;
            let (i, Num) = self.expr(index)? else {
                return None;
            };
            let owner = self.owner;
            return Some(if kind == Kind::Fixed {
                (format!("v_{owner}_{name}[at_{owner}_{name}({i})]"), t)
            } else {
                (format!("atelier_at({obj},{i})"), t)
            });
        }
        let (obj, field) = if s.starts_with("position.") || s.starts_with("scale.") {
            ("self", s)
        } else {
            s.split_once('.').unwrap_or(("self", s))
        };
        let Some(n) = self.node(obj) else {
            // Référence variable : seulement ce que tous les nœuds ont en commun.
            let (f, t) = match field {
                "position.x" | "x" => ("x", Num),
                "position.y" | "y" => ("y", Num),
                "visible" => ("visible", Bool),
                "value" => ("value", Num),
                "running" => ("running", Bool),
                _ => return None,
            };
            let (r, NodeRef) = self.expr(obj)? else { return None };
            return Some((format!("({r})->{f}"), t));
        };
        let (f, t) = match field {
            "position.x" | "x" => ("x", Num),
            "position.y" | "y" => ("y", Num),
            "visible" => ("visible", Bool),
            // Transformation des sprites, comme Node2D et Sprite2D de Godot.
            "rotation_degrees" if crate::scene::transformable(text(&self.nodes[&n], "type")) => ("rotation", Num),
            "scale.x" if crate::scene::transformable(text(&self.nodes[&n], "type")) => ("scale_x", Num),
            "scale.y" if crate::scene::transformable(text(&self.nodes[&n], "type")) => ("scale_y", Num),
            "flip_h" if crate::scene::transformable(text(&self.nodes[&n], "type")) => ("flip_h", Bool),
            "flip_v" if crate::scene::transformable(text(&self.nodes[&n], "type")) => ("flip_v", Bool),
            "text" if self.nodes[&n]["type"] == "Label" && uses_text(self.p) => {
                return Some((format!("text_{n}"), Str))
            }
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
    pub(super) fn expr(&self, s: &str) -> Option<Expr> {
        let s = s.trim();
        if let Some((_, t)) = self.params.iter().find(|(name, _)| name == s) {
            let name = match &self.waiting_receiver {
                Some(key) => format!("param_{key}_{s}"),
                None => format!("param_{s}"),
            };
            return (!is_arr(*t)).then_some((name, *t));
        }
        if let Some(q) = text_literal(s) {
            return Some((format!("atelier_text(\"{q}\")"), Str));
        }
        if let Some(n) = self.node(s) {
            return Some((format!("(&n_{n})"), NodeRef));
        }
        if s == "null" {
            return Some(("atelier_none()".into(), NodeRef));
        }
        if let Some(v) = self.vector(s) {
            return Some(v);
        }
        if let Some(v) = self.format(s) {
            return Some(v);
        }
        // nom[i] : un caractère d’un texte ; -1 désigne le dernier.
        if let Some((name, index)) = subscript(s) {
            if self.array(name).is_none() && !self.dicts.contains_key(name.trim()) {
                if let (Some((v, Str)), Some((i, Num))) = (self.expr(name), self.expr(index)) {
                    return Some((format!("atelier_char({v},{i})"), Str));
                }
            }
        }
        if let Some(spawn) = s.strip_suffix(".instantiate()").and_then(|c| self.preloaded.get(c)) {
            return Some((spawn.clone(), NodeRef));
        }
        if let Some(a) = call(s, "is_instance_valid") {
            let (r, NodeRef) = self.expr(a)? else { return None };
            return Some((format!("(!({r})->freed)"), Bool));
        }
        if let Some((_, _, cpp, t)) = self.loops.iter().rev().find(|(_, n, _, _)| n == s) {
            return Some((cpp.clone(), *t));
        }
        if let Some((cpp, t)) = self.consts.get(s) {
            return Some((cpp.clone(), *t));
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
        if let Some(n) = call(s, "Save.slot_used").and_then(slot_index) {
            return Some((format!("slot_used({n})"), Bool));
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
        if s.contains('.') && s.bytes().all(|c| c.is_ascii_digit() || c == b'.') {
            if s.parse::<f64>().is_ok_and(|v| v <= 32000.0) {
                return Some((format!("bn::fixed({s})"), Num));
            }
        }
        // `a if condition else b`, comme en GDScript.
        if let Some(i) = find_top(s, " if ") {
            let rest = &s[i + 4..];
            let j = find_top(rest, " else ")?;
            let (a, t) = self.expr(&s[..i])?;
            let (Some((c, Bool)), Some((b, u))) = (self.expr(&rest[..j]), self.expr(&rest[j + 6..])) else {
                return None;
            };
            return (t == u).then(|| (format!("(({c})?({a}):({b}))"), t));
        }
        for ops in [
            &[" or ", "||"][..],
            &[" and ", "&&"],
            &["==", "!=", ">=", "<=", ">", "<"],
            &["+", "-"],
            &["*", "/", "%"],
        ] {
            if ops[0] == "==" {
                if let Some(v) = self.membership(s) {
                    return Some(v);
                }
            }
            if let Some((a, op, b)) = split_op(s, ops) {
                let (l, t) = self.expr(a)?;
                let (r, u) = self.expr(b)?;
                // Vector2 : v + w, v - w, v * n, n * v, v / n.
                match (t, op, u) {
                    (Vec2, "+" | "-", Vec2) => return Some((format!("({l} {op} {r})"), Vec2)),
                    (Vec2, "==" | "!=", Vec2) => return Some((format!("({l} {op} {r})"), Bool)),
                    (Vec2, "*", Num) | (Num, "*", Vec2) => return Some((format!("({l} * {r})"), Vec2)),
                    (Vec2, "/", Num) => return Some((format!("atelier_div({l},{r})"), Vec2)),
                    (Vec2, ..) | (_, _, Vec2) => return None,
                    _ => (),
                }
                if t != u {
                    return None;
                }
                let out = match op {
                    " and " | " or " | "&&" | "||" if t == Bool => Bool,
                    " and " | " or " | "&&" | "||" => return None,
                    "==" | "!=" if !is_arr(t) => Bool,
                    // Concaténation, tronquée à 40 caractères.
                    "+" if t == Str => return Some((format!("atelier_cat({l},{r})"), Str)),
                    "+" | "-" | "*" if t == Num => Num,
                    // Une division par zéro donne 0 au lieu de bloquer la console.
                    "/" if t == Num => {
                        return Some((format!("([&](){{bn::fixed d={r};return d==0?bn::fixed(0):bn::fixed({l})/d;}}())"), Num))
                    }
                    "%" if t == Num => {
                        return Some((format!("([&](){{bn::fixed d={r};return d==0?bn::fixed(0):bn::fixed::from_data(bn::fixed({l}).data()%d.data());}}())"), Num))
                    }
                    "/" | "%" => return None,
                    _ if t == Num && !op.contains(' ') => Bool,
                    _ => return None,
                };
                return Some((format!("({l} {op} {r})"), out));
            }
        }
        if let Some(a) = s.strip_prefix("not ").or_else(|| s.strip_prefix('!')) {
            let (v, t) = self.expr(a)?;
            return (t == Bool).then(|| (format!("(!{v})"), Bool));
        }
        if let Some(a) = s.strip_prefix('-') {
            let (v, t) = self.expr(a)?;
            return matches!(t, Num | Vec2).then(|| (format!("(-{v})"), t));
        }
        if let Some((name, args)) = invocation(s) {
            if let Some(f) = self.callee(name) {
                let ret = f.ret?;
                return Some((self.invoke(name, &f, args)?, ret));
            }
            if name == "str" && arguments(args).is_some_and(|a| a.len() > 1) {
                // str(a, b, …) met ses arguments bout à bout, comme en GDScript.
                let mut out = "atelier_text()".to_owned();
                for a in arguments(args)? {
                    let (v, _) = self.expr(&format!("str({a})"))?;
                    out = format!("atelier_cat({out},{v})");
                }
                return Some((out, Str));
            }
            if name == "str" {
                let (v, t) = self.expr(args)?;
                return match t {
                    Vec2 => Some((format!("atelier_vstr({v})"), Str)),
                    Num => Some((format!("atelier_str({v})"), Str)),
                    Bool => Some((format!("atelier_text(({v})?\"true\":\"false\")"), Str)),
                    Str => Some((v, Str)),
                    _ => None,
                };
            }
            if name == "len" {
                if let Some((obj, ..)) = self.array(args) {
                    return Some((format!("bn::fixed(atelier_size({obj}))"), Num));
                }
                let (v, Str) = self.expr(args)? else { return None };
                return Some((format!("bn::fixed(int(({v}).size()))"), Num));
            }
            if BUILTINS.contains(&name) {
                return self.builtin(name, args);
            }
        }
        if let Some(name) = s.strip_suffix(".size()") {
            if let Some((_, n)) = self.arrays.get(name) {
                return Some((format!("bn::fixed({n})"), Num));
            }
        }
        if let Some(v) = self.data_query(s) {
            return Some(v);
        }
        if let Some(v) = self.vector_method(s) {
            return Some(v);
        }
        if let Some(v) = self.text_method(s) {
            return Some(v);
        }
        if let Some(a) = call(s, "") {
            return self.expr(a);
        }
        for (f, suffix) in [
            ("Input.is_action_pressed", "held"),
            ("Input.is_action_just_pressed", "pressed"),
        ] {
            if let Some(a) = call(s, f) {
                let keys = crate::project::action_keys(self.p, quoted(a)?)?;
                let tests: Vec<String> = keys.iter().map(|k| format!("bn::keypad::{k}_{suffix}()")).collect();
                return Some(if tests.len() == 1 {
                    (tests[0].clone(), Bool)
                } else {
                    (format!("({})", tests.join("||")), Bool)
                });
            }
        }
        let (obj, method) = s.split_once('.')?;
        let Some(n) = self.node(obj) else {
            let (r, NodeRef) = self.expr(obj)? else { return None };
            let (q, NodeRef) = self.expr(call(method, "overlaps")?)? else {
                return None;
            };
            return Some((format!("({r})->overlaps(*({q}))"), Bool));
        };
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
        if method == "finished" && matches!(text(&self.nodes[&n], "type"), "DialogBox" | "ChoiceMenu") {
            return Some((format!("n_{n}.finished"), Bool));
        }
        if method == "is_on_floor()" && self.nodes[&n]["type"] == "Platformer2D" {
            return Some((format!("n_{n}.grounded"), Bool));
        }
        if method == "timeout" && self.nodes[&n]["type"] == "Timer" {
            return Some((format!("n_{n}.timeout"), Bool));
        }
        let arg = call(method, "overlaps")?;
        if let Some(other) = self.node(arg) {
            return Some((format!("n_{n}.overlaps(n_{other})"), Bool));
        }
        let (q, NodeRef) = self.expr(arg)? else { return None };
        Some((format!("n_{n}.overlaps(*({q}))"), Bool))
    }
}
