//! Complétion contextuelle de l’éditeur GBS : une liste qui reste ouverte
//! pendant la saisie, filtrée de façon approximative (`hof` trouve
//! `$Hero.is_on_floor()`), ouverte d’elle-même après `.`, `$` ou `"`.
use super::*;
use std::cell::Cell;

/// Une proposition et sa nature, affichée à droite dans la liste.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub text: String,
    pub kind: &'static str,
}

/// Ce que la liste remplace et propose.
#[derive(Debug, Default)]
pub struct Found {
    /// Texte tapé que la proposition remplace.
    pub token: String,
    /// Curseur dans une chaîne : scène, touche ou animation.
    pub quoted: bool,
    pub items: Vec<Item>,
}

fn boundary(prev: Option<char>, c: char) -> bool {
    match prev {
        None => true,
        Some(p) => {
            matches!(p, '_' | '.' | '$' | '/' | ' ') || (p.is_lowercase() && c.is_uppercase())
        }
    }
}

/// Note d’une proposition pour un texte tapé, ou None si elle ne correspond
/// pas. Début exact d’abord, puis lettres dans l’ordre dont la première
/// commence un mot. Après un `.`, la partie qui précède doit être identique.
pub fn score(candidate: &str, query: &str) -> Option<i32> {
    if candidate == query {
        return None;
    }
    let (candidate, query) = match query.rsplit_once('.') {
        Some((base, rest)) => (candidate.strip_prefix(&format!("{base}."))?, rest),
        None => (candidate, query),
    };
    if query.is_empty() {
        return Some(500 - candidate.chars().count() as i32);
    }
    let c: Vec<char> = candidate.chars().collect();
    let lower: Vec<char> = candidate.to_lowercase().chars().collect();
    let q: Vec<char> = query.to_lowercase().chars().collect();
    if lower.len() == c.len() && lower.starts_with(&q) {
        let exact = if candidate.starts_with(query) { 50 } else { 0 };
        return Some(1000 + exact - c.len() as i32);
    }
    if lower.len() != c.len() {
        return None;
    }
    let mut at = 0;
    let mut total = 0;
    let mut last: Option<usize> = None;
    for (n, want) in q.iter().enumerate() {
        let found = (at..c.len()).find(|&i| {
            lower[i] == *want && (n > 0 || boundary(i.checked_sub(1).map(|j| c[j]), c[i]))
        })?;
        if boundary(found.checked_sub(1).map(|j| c[j]), c[found]) {
            total += 10;
        }
        if last.is_some_and(|l| l + 1 == found) {
            total += 5;
        }
        total -= (found - at) as i32;
        last = Some(found);
        at = found + 1;
    }
    Some(total.clamp(-400, 400))
}

/// Ce qu’insère une proposition, et la partie à sélectionner ensuite
/// (début, fin en caractères dans le texte inséré).
pub fn expand(text: &str) -> (String, (usize, usize)) {
    let n = text.chars().count();
    if text.ends_with('(') {
        return (format!("{text})"), (n, n));
    }
    if let Some(i) = text.find("range(3)") {
        let at = text[..i].chars().count() + 6;
        return (text.to_owned(), (at, at + 1));
    }
    if let Some(i) = text.find(".emit(") {
        let open = text[..i].chars().count() + 6;
        if text.ends_with(')') && open < n - 1 {
            return (text.to_owned(), (open, n - 1));
        }
    }
    (text.to_owned(), (n, n))
}

/// Paramètres et variables de boucle de la fonction qui contient la ligne `row`.
pub fn locals(src: &str, row: usize) -> Vec<String> {
    let mut found = vec![];
    for line in src
        .lines()
        .take(row + 1)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
    {
        let code = line.split('#').next().unwrap_or("");
        let t = code.trim_start();
        if let Some(v) = t.strip_prefix("for ").and_then(|r| r.split_once(" in ")) {
            found.push(v.0.trim().to_owned());
        }
        if let Some(params) = t
            .strip_prefix("func ")
            .and_then(|r| r.split_once('('))
            .and_then(|(_, r)| r.split_once(')'))
        {
            for p in params.0.split(',') {
                let name = p.split(':').next().unwrap_or("").trim();
                if scene::id(name) {
                    found.push(name.to_owned());
                }
            }
            break;
        }
        if !t.is_empty() && !line.starts_with(' ') {
            break;
        }
    }
    found
}

/// Chaîne ouverte avant le curseur : (appel qui la reçoit, texte déjà tapé).
pub fn string_context(line: &str) -> Option<(String, String)> {
    if line.matches('"').count() % 2 == 0 {
        return None;
    }
    let (before, typed) = line.rsplit_once('"')?;
    let call = before.trim_end().strip_suffix('(')?.trim_end();
    let call = call
        .rsplit(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '$' | '.' | '/')))
        .next()
        .unwrap_or("");
    Some((call.to_owned(), typed.to_owned()))
}

const KEYS: [&str; 8] = [
    "a", "b", "haut", "bas", "gauche", "droite", "start", "select",
];

/// Scènes, touches ou animations proposées dans une chaîne.
fn quoted(p: &Value, script: &str, call: &str) -> Vec<Item> {
    let item = |text: &str, kind| Item {
        text: text.to_owned(),
        kind,
    };
    if call.ends_with("change_scene") || call.ends_with("fade_to_scene") {
        return p["scene"]
            .as_object()
            .map(|s| s.keys().map(|k| item(k, "scène")).collect())
            .unwrap_or_default();
    }
    if call.starts_with("Input.") {
        return KEYS.iter().map(|k| item(k, "touche")).collect();
    }
    if let Some(node) = call.strip_suffix(".play").and_then(|b| b.strip_prefix('$')) {
        let node = node.rsplit('/').next().unwrap_or(node);
        let mut clips = vec![];
        for nodes in p["scene"].as_object().into_iter().flat_map(|s| s.values()) {
            let Some(map) = nodes.as_object() else {
                continue;
            };
            if !map.values().any(|v| v["script"] == script) {
                continue;
            }
            if let Some(c) = map
                .get(node)
                .and_then(|v| v["animation"]["clips"].as_object())
            {
                clips.extend(c.keys().map(|k| item(k, "animation")));
            }
        }
        clips.sort_by(|a, b| a.text.cmp(&b.text));
        clips.dedup();
        return clips;
    }
    vec![]
}

/// Propositions pour la ligne `line` (texte avant le curseur) de la ligne
/// `row` du script, triées de la meilleure à la moins bonne.
pub fn suggestions(p: &Value, script: &str, row: usize, line: &str, recent: &[String]) -> Found {
    if let Some((call, typed)) = string_context(line) {
        let mut items: Vec<(i32, Item)> = quoted(p, script, &call)
            .into_iter()
            .filter_map(|i| Some((score(&i.text, &typed)?, i)))
            .collect();
        items.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.text.cmp(&b.1.text)));
        return Found {
            token: typed,
            quoted: true,
            items: items.into_iter().map(|(_, i)| i).collect(),
        };
    }
    let before = line.trim_start();
    let prefix = if before.starts_with("func ") || before.starts_with("extends ") {
        before
    } else {
        before
            .rsplit(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '$' | '.' | '/')))
            .next()
            .unwrap_or("")
    };
    let mut scored: Vec<(i32, Item)> = vec![];
    let mut push = |s: String, kind: &'static str| {
        if let Some(n) = score(&s, prefix) {
            let bonus = if recent.contains(&s) { 200 } else { 0 };
            scored.push((n + bonus, Item { text: s, kind }))
        }
    };
    let src = p["script"][script].as_str().unwrap_or("");
    for (s, kind) in [
        ("func _process(delta):", "rappel"),
        ("func _ready():", "rappel"),
        ("Save.get(", "sauvegarde"),
        ("Audio.music(", "volume musique · 0 à 100"),
        ("Audio.effects(", "volume effets · 0 à 100"),
        ("Audio.fade(", "volume cible, images"),
        ("Save.set(", "sauvegarde"),
        ("Save.best()", "sauvegarde"),
        ("Save.submit(", "sauvegarde"),
        ("Save.checkpoint()", "sauvegarde"),
        ("Save.clear_progress()", "sauvegarde"),
        ("var ", "mot-clé"),
        ("@export var ", "mot-clé"),
        ("signal ", "mot-clé"),
        ("func ", "mot-clé"),
        ("if ", "mot-clé"),
        ("elif ", "mot-clé"),
        ("else:", "mot-clé"),
        ("while ", "mot-clé"),
        ("for i in range(3):", "boucle"),
        ("pass", "mot-clé"),
        ("return ", "mot-clé"),
        ("and ", "mot-clé"),
        ("or ", "mot-clé"),
        ("not ", "mot-clé"),
        ("true", "valeur"),
        ("false", "valeur"),
        ("delta", "valeur"),
        ("visible", "propriété"),
        ("position.x", "propriété"),
        ("position.y", "propriété"),
    ] {
        push(s.into(), kind)
    }
    for t in scene::TYPES {
        push(format!("extends {t}"), "type")
    }
    for k in KEYS {
        for event in ["pressed", "just_pressed"] {
            push(format!("Input.is_action_{event}(\"{k}\")"), "touche")
        }
    }
    for (signal, args) in crate::script::signatures(src) {
        push(format!("{signal}.emit({})", args.join(", ")), "signal")
    }
    for v in locals(src, row) {
        push(v, "paramètre")
    }
    for raw in src.lines() {
        if let Some((name, value)) = raw
            .strip_prefix("@export ")
            .unwrap_or(raw)
            .strip_prefix("var ")
            .and_then(|s| s.split_once('='))
        {
            let name = name.split(':').next().unwrap_or("").trim();
            if value.trim_start().starts_with('[') {
                push(format!("{name}.size()"), "tableau");
                push(name.into(), "tableau")
            } else {
                push(name.into(), "variable")
            }
        }
        if let Some((f, args)) = raw
            .strip_prefix("func ")
            .and_then(|s| s.split_once(')').map(|(head, _)| head))
            .and_then(|s| s.split_once('('))
            .filter(|(f, _)| scene::id(f) && !f.starts_with("_on_") && !f.starts_with('_'))
        {
            push(
                if args.trim().is_empty() {
                    format!("{f}()")
                } else {
                    format!("{f}(")
                },
                "fonction",
            )
        }
    }
    if let Some(scenes) = p["scene"].as_object() {
        for (name, nodes) in scenes {
            push(format!("change_scene(\"{name}\")"), "scène");
            push(format!("fade_to_scene(\"{name}\")"), "scène");
            let Some(map) = nodes.as_object() else {
                continue;
            };
            if !map.values().any(|v| v["script"] == script) {
                continue;
            }
            for event in crate::script::event_names(p, nodes).unwrap_or_default() {
                push(
                    format!(
                        "func _on_{event}({}):",
                        script::event_args(p, nodes, &event).join(", ")
                    ),
                    "récepteur",
                )
            }
            for (n, v) in map {
                let mut base = format!("${n}");
                if prefix.contains('/') {
                    let Some(path) = map
                        .iter()
                        .filter(|(_, v)| v["script"] == script)
                        .map(|(owner, _)| format!("${}", refs::relative(nodes, owner, n)))
                        .find(|path| {
                            path.starts_with(prefix) || prefix.starts_with(&format!("{path}."))
                        })
                    else {
                        continue;
                    };
                    base = path;
                }
                push(base.clone(), "nœud");
                let kind = scene::text(v, "type");
                let event = match kind {
                    "Area2D" => Some("body_entered"),
                    "Timer" => Some("timeout"),
                    "Pickup2D" => Some("collected"),
                    "Player2D" | "ActionHero2D" | "RpgParty" | "Platformer2D" => {
                        push(format!("func _on_{n}_picked():"), "récepteur");
                        Some("hurt")
                    }
                    "DialogBox" | "ChoiceMenu" => Some("finished"),
                    _ => None,
                };
                if let Some(e) = event {
                    push(format!("func _on_{n}_{e}():"), "récepteur")
                }
                if !prefix.starts_with(&format!("{base}.")) {
                    continue;
                }
                for s in ["position.x", "position.y", "visible", "show()", "hide()"] {
                    push(format!("{base}.{s}"), "propriété")
                }
                if let Some(clips) = v["animation"]["clips"].as_object() {
                    for clip in clips.keys() {
                        push(format!("{base}.play(\"{clip}\")"), "animation");
                    }
                    push(format!("{base}.stop()"), "méthode");
                }
                let methods: &[&str] = match kind {
                    "Platformer2D" => &[
                        "is_on_floor()",
                        "running",
                        "health",
                        "score",
                        "picked",
                        "hurt",
                        "invincible",
                    ],
                    "Pickup2D" => &["collected"],
                    "Particles2D" => &["burst()"],
                    "RpgParty" => &[
                        "value",
                        "running",
                        "health",
                        "score",
                        "picked",
                        "hurt",
                        "invincible",
                    ],
                    "Player2D" | "ActionHero2D" => {
                        &["running", "health", "score", "picked", "hurt", "invincible"]
                    }
                    "AudioPlayer" => &["play()"],
                    "MusicPlayer" => &["play()", "stop()"],
                    "Label" | "HealthBar" | "RpgBattle" => &["value"],
                    "ChoiceMenu" => &["value", "finished"],
                    "DialogBox" => &["finished"],
                    "Timer" => &["restart()", "timeout", "running"],
                    "ActionEnemy2D" => &["running", "health"],
                    "AnimatedSprite2D" | "Enemy2D" | "Path2D" => &["running"],
                    _ => &[],
                };
                for s in methods {
                    let kind = if s.ends_with(')') {
                        "méthode"
                    } else {
                        "propriété"
                    };
                    push(format!("{base}.{s}"), kind)
                }
                if kind == "Area2D" {
                    for other in map.keys().filter(|o| *o != n) {
                        push(format!("{base}.overlaps(${other})"), "méthode")
                    }
                }
            }
        }
    }
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.text.cmp(&b.1.text)));
    scored.dedup_by(|a, b| a.1.text == b.1.text);
    Found {
        token: prefix.into(),
        quoted: false,
        items: scored.into_iter().map(|(_, i)| i).collect(),
    }
}

/// Aide affichée sous la liste pour la proposition choisie.
pub fn describe(src: &str, item: &Item) -> Option<String> {
    let head = item.text.split('(').next().unwrap_or("");
    let head = head
        .strip_prefix("func ")
        .unwrap_or(head)
        .trim_end_matches(':');
    let word = head.rsplit(['.', '$', '/', ' ']).next().unwrap_or(head);
    if word.is_empty() {
        return None;
    }
    if let Some(line) = crate::assist::definition(src, word) {
        let decl = src.lines().nth(line)?.split('#').next()?.trim();
        return Some(format!("{decl}   ·   ligne {}", line + 1));
    }
    crate::assist::builtin_doc(word)
        .or_else(|| crate::assist::builtin_doc(head.split('.').next().unwrap_or("")))
        .map(str::to_owned)
}

/// Liste ouverte : la fenêtre, ses lignes et l’endroit du texte remplacé.
struct Open {
    pop: gtk::Popover,
    list: gtk::ListBox,
    items: Rc<RefCell<Vec<Item>>>,
    start: i32,
}

/// Complétion d’un éditeur de script. Le clavier reste dans l’éditeur ;
/// ↑ ↓ choisissent, Entrée ou Tab insèrent, Échap ferme.
pub struct Completer {
    view: glib::WeakRef<gtk::TextView>,
    studio: Rc<Studio>,
    name: String,
    /// Complétion des mots de GtkSourceView, suspendue pendant celle-ci.
    words: Option<sourceview5::Completion>,
    open: RefCell<Option<Open>>,
    /// Garde contre la réouverture pendant une insertion.
    busy: Cell<bool>,
}

thread_local! {
    static RECENT: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

impl Completer {
    pub fn new(
        view: &gtk::TextView,
        studio: &Rc<Studio>,
        name: &str,
        words: Option<sourceview5::Completion>,
    ) -> Rc<Self> {
        let c = Rc::new(Self {
            view: view.downgrade(),
            studio: studio.clone(),
            name: name.to_owned(),
            words,
            open: RefCell::new(None),
            busy: Cell::new(false),
        });
        let buf = view.buffer();
        // Ouverture automatique après `.`, `$` ou `"` tapés.
        let weak = Rc::downgrade(&c);
        buf.connect_insert_text(move |_, _, text| {
            let Some(c) = weak.upgrade() else { return };
            if c.busy.get() || !matches!(text, "." | "$" | "\"") {
                return;
            }
            let weak = Rc::downgrade(&c);
            glib::idle_add_local_once(move || {
                if let Some(c) = weak.upgrade() {
                    c.show(false)
                }
            });
        });
        // Filtrer pendant la saisie, fermer si le curseur part ailleurs.
        let weak = Rc::downgrade(&c);
        buf.connect_changed(move |_| {
            let Some(c) = weak.upgrade() else { return };
            if c.open.borrow().is_some() && !c.busy.get() {
                let weak = Rc::downgrade(&c);
                glib::idle_add_local_once(move || {
                    if let Some(c) = weak.upgrade() {
                        c.refresh()
                    }
                });
            }
        });
        let weak = Rc::downgrade(&c);
        buf.connect_mark_set(move |b, _, mark| {
            let Some(c) = weak.upgrade() else { return };
            if mark == &b.get_insert() && !c.busy.get() {
                let start = c.open.borrow().as_ref().map(|o| o.start);
                if start.is_some_and(|s| b.cursor_position() < s) {
                    c.close();
                }
            }
        });
        let focus = gtk::EventControllerFocus::new();
        let weak = Rc::downgrade(&c);
        focus.connect_leave(move |_| {
            if let Some(c) = weak.upgrade() {
                c.close()
            }
        });
        view.add_controller(focus);
        c
    }

    pub fn is_open(&self) -> bool {
        self.open.borrow().is_some()
    }

    fn refresh(self: &Rc<Self>) {
        if self.is_open() {
            self.show(false)
        }
    }

    /// Ouvre ou met à jour la liste. `explicit` : demandé par Ctrl + Espace.
    pub fn show(self: &Rc<Self>, explicit: bool) {
        let Some(view) = self.view.upgrade() else {
            return;
        };
        let b = view.buffer();
        if b.has_selection() {
            return self.close();
        }
        let cursor = b.iter_at_offset(b.cursor_position());
        let mut start = cursor;
        start.set_line_offset(0);
        let line = b.text(&start, &cursor, false).to_string();
        let found = {
            let Ok(p) = self.studio.data.try_borrow() else {
                return;
            };
            RECENT.with(|r| suggestions(&p, &self.name, cursor.line() as usize, &line, &r.borrow()))
        };
        if found.items.is_empty() || (!explicit && found.token.is_empty() && !found.quoted) {
            if explicit {
                self.studio.status.set_text("Aucune suggestion ici");
            }
            return self.close();
        }
        let from = cursor.offset() - found.token.chars().count() as i32;
        let Some(open) = self.open.borrow_mut().take().or_else(|| self.build(&view)) else {
            return;
        };
        // Les mots de GtkSourceView se taisent tant que cette liste est ouverte.
        if let Some(words) = &self.words {
            words.hide();
        }
        // La liste s’aligne sur le début du texte remplacé.
        let anchor = b.iter_at_offset(from);
        let rect = view.iter_location(&anchor);
        let (x, y) = view.buffer_to_window_coords(gtk::TextWindowType::Widget, rect.x(), rect.y());
        open.pop
            .set_pointing_to(Some(&gdk::Rectangle::new(x, y, 1, rect.height())));
        while let Some(child) = open.list.first_child() {
            open.list.remove(&child);
        }
        for item in found.items.iter().take(200) {
            let r = row(12);
            let text = label(&item.text, "suggestion");
            text.set_hexpand(true);
            text.set_xalign(0.);
            let kind = label(item.kind, "dim-label");
            kind.set_xalign(1.);
            r.append(&text);
            r.append(&kind);
            open.list.append(&r);
        }
        *open.items.borrow_mut() = found.items;
        if let Some(first) = open.list.row_at_index(0) {
            open.list.select_row(Some(&first));
        }
        let shown = open.pop.is_visible();
        let pop = open.pop.clone();
        *self.open.borrow_mut() = Some(Open {
            start: from,
            ..open
        });
        if !shown {
            pop.popup();
        }
    }

    fn build(self: &Rc<Self>, view: &gtk::TextView) -> Option<Open> {
        let pop = gtk::Popover::new();
        pop.set_parent(view);
        pop.set_position(gtk::PositionType::Bottom);
        pop.set_has_arrow(false);
        // Sans saisie du clavier : la frappe continue dans l’éditeur.
        pop.set_autohide(false);
        pop.set_can_focus(false);
        let list = gtk::ListBox::new();
        list.set_can_focus(false);
        let scroll = gtk::ScrolledWindow::builder()
            .child(&list)
            .min_content_width(380)
            .min_content_height(7 * 30)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .build();
        list.set_adjustment(Some(&scroll.vadjustment()));
        let detail = label("", "hint");
        detail.set_wrap(true);
        detail.set_xalign(0.);
        detail.set_max_width_chars(48);
        let body = col(4);
        body.append(&scroll);
        body.append(&detail);
        pop.set_child(Some(&body));
        let items: Rc<RefCell<Vec<Item>>> = Rc::default();
        let (st, name, shown, info) = (
            self.studio.clone(),
            self.name.clone(),
            items.clone(),
            detail.clone(),
        );
        list.connect_row_selected(move |_, r| {
            let text = r
                .and_then(|r| shown.borrow().get(r.index() as usize).cloned())
                .and_then(|item| {
                    let p = st.data.try_borrow().ok()?;
                    describe(p["script"][&name].as_str().unwrap_or(""), &item)
                });
            info.set_visible(text.is_some());
            info.set_text(&text.unwrap_or_default());
        });
        let weak = Rc::downgrade(self);
        list.connect_row_activated(move |_, r| {
            if let Some(c) = weak.upgrade() {
                c.accept(r.index())
            }
        });
        pop.connect_closed(|p| p.unparent());
        Some(Open {
            pop,
            list,
            items,
            start: 0,
        })
    }

    pub fn close(&self) {
        if let Some(open) = self.open.borrow_mut().take() {
            open.pop.popdown();
        }
    }

    /// Insère la proposition `index` à la place du texte tapé.
    fn accept(&self, index: i32) {
        let Some(open) = self.open.borrow_mut().take() else {
            return;
        };
        open.pop.popdown();
        let Some(item) = open.items.borrow().get(index as usize).cloned() else {
            return;
        };
        let Some(view) = self.view.upgrade() else {
            return;
        };
        let b = view.buffer();
        let (text, (from, to)) = expand(&item.text);
        self.busy.set(true);
        b.begin_user_action();
        let mut a = b.iter_at_offset(open.start);
        let mut z = b.iter_at_offset(b.cursor_position());
        b.delete(&mut a, &mut z);
        let mut at = b.iter_at_offset(open.start);
        b.insert(&mut at, &text);
        b.end_user_action();
        let sel_a = b.iter_at_offset(open.start + from as i32);
        let sel_z = b.iter_at_offset(open.start + to as i32);
        b.select_range(&sel_z, &sel_a);
        self.busy.set(false);
        view.scroll_mark_onscreen(&b.get_insert());
        RECENT.with(|r| {
            let mut r = r.borrow_mut();
            r.retain(|t| t != &item.text);
            r.insert(0, item.text.clone());
            r.truncate(30);
        });
    }

    /// Touches de la liste ouverte. Renvoie vrai si la touche est consommée.
    pub fn key(&self, k: gdk::Key) -> bool {
        let (list, count) = match self.open.borrow().as_ref() {
            Some(o) => (o.list.clone(), o.items.borrow().len().min(200) as i32),
            None => return false,
        };
        let current = list.selected_row().map_or(0, |r| r.index());
        let go = |i: i32| {
            if let Some(r) = list.row_at_index(i.rem_euclid(count.max(1))) {
                list.select_row(Some(&r));
                // Faire défiler jusqu’à la ligne choisie.
                if let Some(adj) = list.adjustment() {
                    let (_, y) = r.translate_coordinates(&list, 0., 0.).unwrap_or((0., 0.));
                    let h = r.height() as f64;
                    if y < adj.value() {
                        adj.set_value(y);
                    } else if y + h > adj.value() + adj.page_size() {
                        adj.set_value(y + h - adj.page_size());
                    }
                }
            }
        };
        match k {
            gdk::Key::Down => go(current + 1),
            gdk::Key::Up => go(current - 1),
            gdk::Key::Page_Down => go((current + 7).min(count - 1)),
            gdk::Key::Page_Up => go((current - 7).max(0)),
            gdk::Key::Return | gdk::Key::KP_Enter | gdk::Key::Tab => self.accept(current),
            gdk::Key::Escape => self.close(),
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(f: &Found) -> Vec<&str> {
        f.items.iter().map(|i| i.text.as_str()).collect()
    }

    #[test]
    fn contextual() {
        let p: Value = serde_json::from_str(include_str!("../templates/sommet.json")).unwrap();
        let f = suggestions(&p, "course", 0, "    if $Hero.is", &[]);
        assert_eq!(f.token, "$Hero.is");
        assert_eq!(texts(&f)[0], "$Hero.is_on_floor()");
        assert_eq!(
            texts(&suggestions(&p, "course", 0, "if $./Hero.is", &[]))[0],
            "$./Hero.is_on_floor()"
        );
        let f = suggestions(&p, "course", 0, "func _on_", &[]);
        let mut first: Vec<&str> = texts(&f).into_iter().take(4).collect();
        first.sort();
        assert_eq!(
            first,
            [
                "func _on_Arrivee_body_entered():",
                "func _on_Guide_finished():",
                "func _on_Hero_hurt():",
                "func _on_Hero_picked():"
            ]
        );
        assert!(f
            .items
            .iter()
            .all(|i| i.kind == "récepteur" || !i.text.starts_with("func _on_")));
        assert!(suggestions(&p, "rejouer", 0, "$Hero.", &[])
            .items
            .is_empty());
        // Approximatif : les initiales suffisent.
        assert_eq!(
            texts(&suggestions(&p, "course", 0, "    $Hero.iof", &[]))[0],
            "$Hero.is_on_floor()"
        );
        // Un choix récent passe devant.
        assert_eq!(
            texts(&suggestions(&p, "course", 0, "    $Hero.h", &[]))[0],
            "$Hero.hurt"
        );
        let recent = ["$Hero.health".to_owned()];
        assert_eq!(
            texts(&suggestions(&p, "course", 0, "    $Hero.h", &recent))[0],
            "$Hero.health"
        );
    }

    #[test]
    fn inside_strings() {
        let p: Value = serde_json::from_str(include_str!("../templates/sommet.json")).unwrap();
        let f = suggestions(&p, "course", 0, "    if Input.is_action_pressed(\"ga", &[]);
        assert!(f.quoted);
        assert_eq!(f.token, "ga");
        assert_eq!(texts(&f), ["gauche"]);
        let f = suggestions(&p, "course", 0, "    change_scene(\"", &[]);
        assert!(!f.items.is_empty() && f.items.iter().all(|i| i.kind == "scène"));
        assert_eq!(
            string_context("x = \"a\" + f(\"b"),
            Some(("f".into(), "b".into()))
        );
        assert_eq!(
            string_context("$Hero.play(\"co"),
            Some(("$Hero.play".into(), "co".into()))
        );
        assert_eq!(string_context("x = \"a\""), None);
    }

    #[test]
    fn scoring() {
        assert!(score("points", "po").unwrap() > score("position.x", "po").unwrap() - 100);
        assert!(score("points", "Po").is_some());
        assert!(score("points", "points").is_none());
        assert!(score("is_on_floor()", "iof").is_some());
        assert!(score("is_on_floor()", "sof").is_none());
        assert!(score("isOnFloor", "iof").is_some());
        assert!(
            score("$Hero.health", "$Hero.h").unwrap()
                > score("$Hero.health", "$Hero.lth").unwrap_or(-1000)
        );
        assert!(score("$Hero.health", "$Zone.h").is_none());
        assert!(score("abc", "abc").is_none());
        assert!(score("abcdef", "abc").unwrap() > score("a_b_c", "abc").unwrap());
    }

    #[test]
    fn snippets() {
        assert_eq!(expand("gain("), ("gain()".into(), (5, 5)));
        assert_eq!(
            expand("for i in range(3):"),
            ("for i in range(3):".into(), (15, 16))
        );
        assert_eq!(
            expand("butin.emit(total, vies)"),
            ("butin.emit(total, vies)".into(), (11, 22))
        );
        assert_eq!(expand("fin.emit()"), ("fin.emit()".into(), (10, 10)));
        assert_eq!(expand("Save.best()"), ("Save.best()".into(), (11, 11)));
    }

    #[test]
    fn scope() {
        let src = "var a = 1\nfunc f(x, n: int):\n    for i in range(n):\n        pass\nfunc g():\n    pass\n";
        assert_eq!(locals(src, 3), ["i", "x", "n"]);
        assert!(locals(src, 5).is_empty());
        assert!(locals(src, 0).is_empty());
        let item = Item {
            text: "f(".into(),
            kind: "fonction",
        };
        assert_eq!(
            describe(src, &item).unwrap(),
            "func f(x, n: int):   ·   ligne 2"
        );
        let item = Item {
            text: "change_scene(\"fin\")".into(),
            kind: "scène",
        };
        assert!(describe(src, &item).unwrap().starts_with("change_scene"));
    }
}
