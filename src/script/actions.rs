use super::*;

impl Context<'_> {
    pub(super) fn action(&self, s: &str) -> Option<String> {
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
            if let Some(f) = self.callee(name) {
                return Some(self.invoke(name, &f, args)? + ";");
            }
        }
        if let Some(c) = self.data_action(s) {
            return Some(c);
        }
        if matches!(s, "queue_free()" | "show()" | "hide()") {
            return self.action(&format!("self.{s}"));
        }
        // Les exemplaires instanciés sont déjà dans la scène.
        if let Some(a) = call(s, "add_child") {
            let (_, NodeRef) = self.expr(a)? else { return None };
            return Some(";".into());
        }
        if let Some((key, _, _, _, on)) = self.connection(s) {
            return Some(format!("{key}={on};"));
        }
        if s == "pass" || s == "randomize()" {
            return Some(";".into());
        }
        let percent = |v: &str| v.trim().parse::<u16>().ok().filter(|x| *x <= 100);
        if let Some(v) = call(s, "Audio.music") {
            return Some(format!("atelier_mixer.fade({},0);", percent(v)?));
        }
        if let Some(v) = call(s, "Audio.effects") {
            return Some(format!("bn::sound::set_master_volume(bn::fixed({})/100);", percent(v)?));
        }
        if let Some(args) = call(s, "Audio.fade") {
            let (v, d) = args.split_once(',')?;
            let frames = d.trim().parse::<u16>().ok().filter(|f| (1..=32000).contains(f))?;
            return Some(format!("atelier_mixer.fade({},{frames});", percent(v)?));
        }
        if let Some(args) = call(s, "Save.set") {
            let (index, expression) = args.split_once(',')?;
            let slot = save_index(index)?;
            if self.slots.contains_key(&slot) {
                return None;
            }
            let (value, Num) = self.expr(expression.trim())? else {
                return None;
            };
            return Some(format!("inventory.set({slot},({value}).integer());"));
        }
        if let Some(args) = call(s, "Save.load") {
            let (n, scene) = args.split_once(',')?;
            let n = slot_index(n)?;
            let scene = quoted(scene.trim())?;
            let index = self.p["scene"].as_object()?.keys().position(|k| k == scene)?;
            return Some(format!("next=load_slot({n},{index});"));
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
        for op in ["+=", "-=", "*=", "/=", "="] {
            let Some((lhs, rhs)) = s.split_once(op) else { continue };
            let lhs = lhs.trim();
            let Some((obj, "position")) = (if lhs == "position" {
                Some(("self", "position"))
            } else {
                last_dot(lhs)
            }) else {
                break;
            };
            let value = if op == "=" {
                self.expr(rhs)?
            } else {
                self.expr(&format!("{lhs} {} ({})", &op[..1], rhs.trim()))?
            };
            let (v, Vec2) = value else { return None };
            let n = match self.node(obj) {
                Some(n) => format!("n_{n}."),
                None => {
                    let (r, NodeRef) = self.expr(obj)? else { return None };
                    format!("({r})->")
                }
            };
            return Some(format!("{{atelier_vec p={v};{n}x=p.x;{n}y=p.y;}}"));
        }
        for op in ["+=", "-=", "*=", "/=", "%=", "="] {
            if let Some((lhs, rhs)) = s.split_once(op) {
                let (l, t) = self.target(lhs.trim())?;
                let (r, u) = match op {
                    "*=" | "/=" | "%=" => self.expr(&format!("{} {} ({})", lhs.trim(), &op[..1], rhs.trim()))?,
                    _ => self.expr(rhs)?,
                };
                if t != u
                    || matches!(t, Bool | NodeRef) && op != "="
                    || t == Str && !matches!(op, "=" | "+=")
                    || t == Vec2 && op == "%="
                {
                    return None;
                }
                let assign = match op {
                    "*=" | "/=" | "%=" => format!("{l} = {r};"),
                    "+=" if t == Str => format!("{l} = atelier_cat({l},{r});"),
                    _ => format!("{l} {op} {r};"),
                };
                let Some(slot) = self.saved.get(lhs.trim()) else {
                    return Some(assign);
                };
                // Une donnée @save est recopiée dans sa case, bornée de 0 à 32000.
                return Some(if t == Bool {
                    format!("{assign}inventory.set({slot},{l}?1:0);")
                } else {
                    format!(
                        "{assign}inventory.set({slot},({l}).integer());{l}=bn::fixed(inventory.values[{slot}]);"
                    )
                });
            }
        }
        let (obj, method) = s.split_once('.')?;
        let Some(n) = self.node(obj) else {
            let (r, NodeRef) = self.expr(obj)? else { return None };
            return match method {
                "show()" => Some(format!("({r})->visible=true;")),
                "hide()" => Some(format!("({r})->visible=false;")),
                "queue_free()" => Some(format!(
                    "{{Node* f={r};f->visible=false;f->running=false;f->freed=true;}}"
                )),
                _ => None,
            };
        };
        let v = &self.nodes[&n];
        if let Some(clips) = v["animation"]["clips"].as_object() {
            if let Some(arg) = call(method, "play") {
                let name = quoted(arg.trim())?;
                let index = clips.keys().position(|k| k == name)?;
                return Some(format!(
                    "if(clip_{n}!={index} || !n_{n}.running){{clip_{n}={index};time_{n}=0;n_{n}.running=true;}}"
                ));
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
            "restart()" if v["type"] == "Timer" => {
                Some(format!("n_{n}.elapsed=0;n_{n}.timeout=false;n_{n}.running=true;"))
            }
            "stop()" if v["type"] == "MusicPlayer" => Some("bn::music::stop();".into()),
            "hide()" => Some(format!("n_{n}.visible=false;")),
            // queue_free() retire le nœud du jeu : caché, arrêté, sans contact.
            "queue_free()" => Some(format!("n_{n}.visible=false;n_{n}.running=false;n_{n}.freed=true;")),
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
