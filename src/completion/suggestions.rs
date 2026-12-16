use super::*;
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
        ("Save.load(", "sauvegarde"),
        ("Save.slot_used(", "sauvegarde"),
        ("var ", "mot-clé"),
        ("@export var ", "mot-clé"),
        ("@save(0) var ", "mot-clé"),
        ("signal ", "mot-clé"),
        ("func ", "mot-clé"),
        ("if ", "mot-clé"),
        ("elif ", "mot-clé"),
        ("else:", "mot-clé"),
        ("while ", "mot-clé"),
        ("match ", "mot-clé"),
        ("const ", "mot-clé"),
        ("enum ", "mot-clé"),
        ("break", "mot-clé"),
        ("continue", "mot-clé"),
        ("print(", "journal F7"),
        ("abs(", "valeur absolue"),
        ("sign(", "signe · -1, 0 ou 1"),
        ("min(", "plus petite valeur"),
        ("max(", "plus grande valeur"),
        ("clamp(", "valeur, minimum, maximum"),
        ("floor(", "arrondi inférieur"),
        ("round(", "arrondi"),
        ("lerp(", "début, fin, proportion"),
        ("randi_range(", "entier aléatoire · début, fin compris"),
        ("randf()", "nombre aléatoire de 0 à 1"),
        ("str(", "texte d’un nombre ou d’un booléen"),
        ("len(", "longueur d’un texte ou d’un tableau"),
        ("Array[int]", "type · tableau de 32 nombres au plus"),
        ("String", "type · texte de 40 caractères au plus"),
        ("append(", "tableau · ajouter à la fin"),
        ("pop_back()", "tableau · retirer le dernier"),
        ("has(", "tableau ou dictionnaire · contient"),
        ("size()", "nombre d’éléments"),
        ("text", "propriété d’un Label"),
        ("@onready var ", "référence à un nœud"),
        ("get_node(\"", "nœud par son chemin"),
        ("get_parent()", "nœud parent"),
        ("queue_free()", "retirer le nœud du jeu"),
        ("is_instance_valid(", "nœud encore présent"),
        ("preload(\"", "scène à instancier"),
        ("instantiate()", "exemplaire libre d’une scène préchargée"),
        ("connect(", "signal · relier une fonction"),
        ("disconnect(", "signal · délier une fonction"),
        ("null", "aucun nœud"),
        ("await ", "attendre un signal dans _ready"),
        ("Vector2(", "vecteur · x, y"),
        ("normalized()", "Vector2 · direction de longueur 1"),
        ("length()", "Vector2 · longueur"),
        ("distance_to(", "Vector2 · distance"),
        ("Input.get_axis(", "axe de -1 à 1 · action négative, positive"),
        ("Input.get_vector(", "direction · gauche, droite, haut, bas"),
        ("global_position", "position dans la scène"),
        ("to_upper()", "texte · en majuscules"),
        ("substr(", "texte · début, longueur"),
        ("begins_with(", "texte · commence par"),
        ("to_int()", "texte · en nombre entier"),
        ("split(", "texte · découper en Array[String]"),
        ("join(", "texte · réunir un Array[String]"),
        ("get_tree().create_timer(", "await · attendre une durée en secondes"),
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
    for k in crate::project::KEYS {
        for event in ["pressed", "just_pressed"] {
            push(format!("Input.is_action_{event}(\"{k}\")"), "touche")
        }
    }
    for k in p["actions"].as_object().into_iter().flat_map(|a| a.keys()) {
        for event in ["pressed", "just_pressed"] {
            push(format!("Input.is_action_{event}(\"{k}\")"), "action")
        }
    }
    for (signal, args) in crate::script::signatures(src) {
        push(format!("{signal}.emit({})", args.join(", ")), "signal")
    }
    for v in locals(src, row) {
        push(v, "paramètre")
    }
    for raw in src.lines() {
        if let Some((name, value)) = crate::script::var_body(raw).and_then(|s| s.split_once('=')) {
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
                    format!("func _on_{event}({}):", script::event_args(p, nodes, &event).join(", ")),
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
                        .find(|path| path.starts_with(prefix) || prefix.starts_with(&format!("{path}.")))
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
                    "RpgParty" => &["value", "running", "health", "score", "picked", "hurt", "invincible"],
                    "Player2D" | "ActionHero2D" => &["running", "health", "score", "picked", "hurt", "invincible"],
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
                    let kind = if s.ends_with(')') { "méthode" } else { "propriété" };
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
    let head = head.strip_prefix("func ").unwrap_or(head).trim_end_matches(':');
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
