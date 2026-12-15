//! Aide à l’écriture GBS sans GTK : diagnostic pendant la saisie, définitions,
//! références et signatures. Les positions sont des numéros de ligne à partir
//! de 0 et des colonnes en caractères, comme dans GtkTextBuffer.

use crate::scene::text;
use serde_json::Value;

/// Résultat de la vérification d’un script pendant la saisie.
#[derive(Debug, PartialEq)]
pub enum Diagnosis {
    /// Le script compile pour chacun des nœuds qui le portent.
    Valid { nodes: usize },
    /// Aucun nœud ne porte ce script : il n’est pas vérifiable seul.
    Unattached,
    /// Première erreur trouvée, avec sa ligne (à partir de 0) si elle est connue.
    Error {
        line: Option<usize>,
        message: String,
        place: String,
    },
}

/// Compile `name` pour chaque nœud qui le porte, dans chaque scène, exactement
/// comme F4 et la compilation de la ROM.
pub fn diagnose(p: &Value, name: &str) -> Diagnosis {
    let Some(src) = p["script"][name].as_str() else {
        return Diagnosis::Unattached;
    };
    let mut checked = 0;
    for scene in p["scene"].as_object().into_iter().flat_map(|m| m.keys()) {
        let Ok(flat) = crate::instances::expand(p, scene, true) else {
            continue;
        };
        let Some(nodes) = flat.nodes.as_object() else {
            continue;
        };
        for (n, v) in nodes {
            if text(v, "script") != name {
                continue;
            }
            let src = flat.scripts.get(n).map(String::as_str).unwrap_or(src);
            checked += 1;
            if let Err(e) = crate::script::compile(p, &flat.nodes, n, src) {
                let (line, message) = split_error(&e);
                return Diagnosis::Error {
                    line,
                    message,
                    place: format!("{scene}/{n}"),
                };
            }
        }
    }
    if checked == 0 {
        Diagnosis::Unattached
    } else {
        Diagnosis::Valid { nodes: checked }
    }
}

/// `ligne 4 · message\ncode` → (Some(3), "message").
fn split_error(e: &str) -> (Option<usize>, String) {
    let first = e.lines().next().unwrap_or(e);
    let parsed = first.strip_prefix("ligne ").and_then(|rest| {
        let (n, msg) = rest.split_once(" · ")?;
        let n = n.trim().parse::<usize>().ok().filter(|n| *n > 0)?;
        Some((n - 1, msg.to_owned()))
    });
    match parsed {
        Some((line, msg)) => (Some(line), msg),
        None => (None, first.to_owned()),
    }
}

fn ident_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Identifiant sous la colonne `col` (en caractères) : (début, fin, mot).
pub fn word_at(line: &str, col: usize) -> Option<(usize, usize, String)> {
    let chars: Vec<char> = line.chars().collect();
    let mut start = col.min(chars.len());
    // Curseur juste après un mot : le prendre aussi.
    if (start == chars.len() || !ident_char(chars[start])) && start > 0 && ident_char(chars[start - 1]) {
        start -= 1;
    }
    if start >= chars.len() || !ident_char(chars[start]) {
        return None;
    }
    while start > 0 && ident_char(chars[start - 1]) {
        start -= 1;
    }
    let mut end = start;
    while end < chars.len() && ident_char(chars[end]) {
        end += 1;
    }
    let word: String = chars[start..end].iter().collect();
    word.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        .then_some((start, end, word))
}

/// Partie de la ligne qui n’est ni un commentaire ni une chaîne : chaque
/// caractère masqué est remplacé par une espace, ce qui garde les colonnes.
fn code_only(line: &str) -> Vec<char> {
    let mut quoted = false;
    let mut out = vec![];
    let mut comment = false;
    for c in line.chars() {
        if comment {
            out.push(' ');
            continue;
        }
        match c {
            '"' => {
                quoted = !quoted;
                out.push(' ');
            }
            '#' if !quoted => {
                comment = true;
                out.push(' ');
            }
            _ if quoted => out.push(' '),
            _ => out.push(c),
        }
    }
    out
}

/// Ligne où `word` est défini dans le script : fonction, variable ou signal.
pub fn definition(src: &str, word: &str) -> Option<usize> {
    src.lines().position(|line| {
        let code: String = code_only(line).into_iter().collect();
        let s = code.trim_start();
        let name = s
            .strip_prefix("func ")
            .map(|r| r.split('(').next().unwrap_or(""))
            .or_else(|| {
                s.strip_prefix("@export var ")
                    .or_else(|| s.strip_prefix("var "))
                    .map(|r| r.split('=').next().unwrap_or(""))
            })
            .or_else(|| {
                s.strip_prefix("signal ")
                    .map(|r| r.split('(').next().unwrap_or(""))
            });
        name.is_some_and(|n| n.trim() == word)
    })
}

/// Occurrences de `word` comme identifiant entier, hors commentaires et
/// chaînes : (ligne, début, fin) en caractères. `$Hero` compte pour `Hero`.
pub fn references(src: &str, word: &str) -> Vec<(usize, usize, usize)> {
    let target: Vec<char> = word.chars().collect();
    let mut out = vec![];
    if target.is_empty() {
        return out;
    }
    for (i, line) in src.lines().enumerate() {
        let chars = code_only(line);
        let mut at = 0;
        while at + target.len() <= chars.len() {
            let end = at + target.len();
            if chars[at..end] == target[..]
                && (at == 0 || !ident_char(chars[at - 1]))
                && (end == chars.len() || !ident_char(chars[end]))
            {
                out.push((i, at, end));
                at = end;
            } else {
                at += 1;
            }
        }
    }
    out
}

/// Une ligne peut porter un point d’arrêt si F7 la trace : en-tête d’un
/// récepteur `func _on_…`, émission de signal, changement de scène ou appel à
/// Save. `line` part de 0.
pub fn breakable(src: &str, line: usize) -> bool {
    let Some(text) = src.lines().nth(line) else {
        return false;
    };
    let s = text.split('#').next().unwrap_or("").trim();
    s.starts_with("func _on_") || crate::script::traced(s).is_some()
}

/// Aide affichée pendant la saisie d’un appel.
#[derive(Debug, PartialEq)]
pub struct Signature {
    pub name: String,
    pub params: Vec<String>,
    /// Paramètre en cours de saisie.
    pub active: usize,
    /// Ce que renvoie l’appel, s’il renvoie quelque chose.
    pub returns: Option<&'static str>,
}

impl Signature {
    /// Texte Pango, paramètre courant en gras.
    pub fn markup(&self) -> String {
        let params = self
            .params
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let p = gtk::glib::markup_escape_text(p).to_string();
                if i == self.active {
                    format!("<b>{p}</b>")
                } else {
                    p
                }
            })
            .collect::<Vec<_>>()
            .join(", ");
        let ret = self.returns.map(|r| format!("  →  {r}")).unwrap_or_default();
        format!(
            "  {}({params}){ret}",
            gtk::glib::markup_escape_text(&self.name)
        )
    }
}

const BUILTINS: [(&str, &[&str], Option<&str>); 10] = [
    ("change_scene", &["\"scène\"", "\"Arrivee\" facultatif"], None),
    ("fade_to_scene", &["\"scène\"", "\"Arrivee\" facultatif"], None),
    ("Input.is_action_pressed", &["\"touche\""], Some("booléen")),
    ("Input.is_action_just_pressed", &["\"touche\""], Some("booléen")),
    ("Save.submit", &["score"], None),
    ("range", &["1 à 128 ou tableau.size()"], None),
    ("overlaps", &["$Nœud"], Some("booléen")),
    ("play", &["\"animation\" pour un sprite animé"], None),
    ("burst", &["$Nœud facultatif"], None),
    ("emit", &["arguments du signal"], None),
];

/// Signature de l’appel dans lequel se trouve le curseur. `before` est la
/// ligne jusqu’au curseur et `src` le script entier.
pub fn signature(src: &str, before: &str) -> Option<Signature> {
    let chars = code_only(before);
    // Parenthèse ouvrante non refermée la plus proche, et virgules à son niveau.
    let mut depth = 0i32;
    let mut commas = 0;
    let mut open = None;
    for i in (0..chars.len()).rev() {
        match chars[i] {
            ')' | ']' => depth += 1,
            '[' => depth -= 1,
            '(' if depth == 0 => {
                open = Some(i);
                break;
            }
            '(' => depth -= 1,
            ',' if depth == 0 => commas += 1,
            _ => (),
        }
    }
    let open = open?;
    let mut start = open;
    while start > 0 && (ident_char(chars[start - 1]) || chars[start - 1] == '.' || chars[start - 1] == '$') {
        start -= 1;
    }
    let callee: String = chars[start..open].iter().collect();
    if callee.is_empty() {
        return None;
    }
    let short = callee.rsplit('.').next().unwrap_or(&callee).to_owned();
    // Signal déclaré : `butin.emit(`.
    if short == "emit" {
        let signal = callee.strip_suffix(".emit")?;
        let params = crate::script::signatures(src)
            .find(|(n, _)| *n == signal)
            .map(|(_, a)| a.into_iter().map(str::to_owned).collect::<Vec<_>>())?;
        return Some(Signature {
            name: callee,
            active: commas.min(params.len().saturating_sub(1)),
            params,
            returns: None,
        });
    }
    // Fonction du script.
    if !callee.contains('.') {
        if let Some(line) = definition(src, &callee)
            .and_then(|l| src.lines().nth(l))
            .filter(|l| l.trim_start().starts_with("func "))
        {
            let list = line.split_once('(')?.1.rsplit_once(')')?.0;
            let params: Vec<String> = list
                .split(',')
                .map(|p| p.trim().to_owned())
                .filter(|p| !p.is_empty())
                .collect();
            let returns = function_returns(src, &callee);
            return Some(Signature {
                name: callee,
                active: commas.min(params.len().saturating_sub(1)),
                params,
                returns,
            });
        }
    }
    let (_, params, returns) = BUILTINS
        .iter()
        .find(|(n, _, _)| *n == callee || (!n.contains('.') && *n == short && callee.contains('.')))?;
    Some(Signature {
        name: callee,
        active: commas.min(params.len().saturating_sub(1)),
        params: params.iter().map(|p| p.to_string()).collect(),
        returns: *returns,
    })
}

/// Aide courte sur un mot intégré de GBS.
pub fn builtin_doc(word: &str) -> Option<&'static str> {
    Some(match word {
        "change_scene" => "change_scene(\"scène\", \"Arrivee\") · change de scène en fin d’image, point d’arrivée facultatif",
        "fade_to_scene" => "fade_to_scene(\"scène\", \"Arrivee\") · même transition avec un fondu au noir de 16 trames",
        "Input" => "Input.is_action_pressed(\"touche\") · Input.is_action_just_pressed(\"touche\") · gauche, droite, haut, bas, a, b, start, select",
        "is_action_pressed" => "Input.is_action_pressed(\"touche\") → booléen · touche maintenue",
        "is_action_just_pressed" => "Input.is_action_just_pressed(\"touche\") → booléen · début de la pression",
        "Save" => "Save.checkpoint() · Save.clear_progress() · Save.submit(score) · Save.best()",
        "checkpoint" => "Save.checkpoint() · enregistre le point de reprise",
        "best" => "Save.best() → nombre · meilleur score enregistré",
        "submit" => "Save.submit(score) · propose un nouveau record",
        "range" => "for i in range(n): · n de 1 à 128 ou tableau.size()",
        "overlaps" => "$Zone.overlaps($Hero) → booléen · chevauchement des deux carrés visibles",
        "emit" => "signal.emit(valeurs) · émet un signal déclaré, reçu à l’image suivante",
        "delta" => "delta · environ 1/60 de seconde, dans _process",
        "self" => "self · le nœud qui porte le script",
        "position" => "position.x · position.y · position du nœud",
        "visible" => "visible · booléen, un parent caché masque ses descendants",
        "show" | "hide" => "$Nom.show() · $Nom.hide()",
        "play" => "$Son.play() · $Musique.play() · $Sprite.play(\"animation\")",
        "stop" => "$Musique.stop() · $Sprite.stop()",
        "restart" => "$Horloge.restart() · réinitialise et relance un Timer",
        "running" => "running · booléen, suspend un Timer ou une animation",
        "burst" => "$Particules.burst($Nœud) · émet des particules depuis un nœud",
        "size" => "tableau.size() → nombre d’éléments",
        "return" => "return valeur · renvoie un nombre ou un booléen ; return seul quitte la fonction",
        "pass" => "pass · bloc vide",
        "_ready" => "func _ready(): · une fois à l’entrée dans la scène",
        "_process" => "func _process(delta): · à chaque image",
        _ => return None,
    })
}

/// Aide au survol du mot en (ligne, colonne) : déclaration d’une fonction,
/// d’une variable ou d’un signal du script, nœud, ou mot intégré.
pub fn hover(src: &str, line: usize, col: usize) -> Option<String> {
    let text = src.lines().nth(line)?;
    let (start, _, word) = word_at(text, col)?;
    // Rien dans les commentaires ni les chaînes.
    if code_only(text).get(start) == Some(&' ') {
        return None;
    }
    if start > 0 && text.chars().nth(start - 1) == Some('$') {
        return Some(format!("${word} · nœud de la scène"));
    }
    if let Some(def) = definition(src, &word) {
        let decl = src.lines().nth(def)?.split('#').next()?.trim();
        let decl = match (decl.starts_with("func "), function_returns(src, &word)) {
            (true, Some(r)) => format!("{} → {r}", decl.trim_end_matches(':')),
            _ => decl.trim_end_matches(':').to_owned(),
        };
        return Some(format!("{decl}   ·   ligne {}", def + 1));
    }
    builtin_doc(&word).map(str::to_owned)
}

/// « valeur » si la fonction contient un `return` suivi d’une valeur.
fn function_returns(src: &str, name: &str) -> Option<&'static str> {
    let start = definition(src, name)?;
    src.lines()
        .skip(start + 1)
        .take_while(|l| l.trim().is_empty() || l.starts_with(' '))
        .any(|l| {
            let code: String = code_only(l).into_iter().collect();
            code.trim()
                .strip_prefix("return ")
                .is_some_and(|v| !v.trim().is_empty())
        })
        .then_some("valeur")
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRC: &str = "extends Node2D\nsignal butin(total, vies)\nvar points = 0 # points du joueur\n@export var vitesse = 2\n\nfunc gain(pieces, double: bool):\n    if double:\n        return pieces * 2\n    return pieces\n\nfunc _process(delta):\n    points += gain(points, true)\n    butin.emit(points, 3)\n    $Hero.x += vitesse # \"points\" en commentaire\n";

    #[test]
    fn words_under_cursor() {
        assert_eq!(word_at("    points += 1", 6), Some((4, 10, "points".into())));
        assert_eq!(word_at("    points += 1", 10), Some((4, 10, "points".into())));
        assert_eq!(word_at("    points += 1", 11), None);
        assert_eq!(word_at("$Hero.x", 2), Some((1, 5, "Hero".into())));
        assert_eq!(word_at("é points", 3), Some((2, 8, "points".into())));
        assert_eq!(word_at("x = 12", 5), None);
    }

    #[test]
    fn definitions_and_references() {
        assert_eq!(definition(SRC, "points"), Some(2));
        assert_eq!(definition(SRC, "vitesse"), Some(3));
        assert_eq!(definition(SRC, "gain"), Some(5));
        assert_eq!(definition(SRC, "butin"), Some(1));
        assert_eq!(definition(SRC, "absent"), None);
        let refs = references(SRC, "points");
        assert_eq!(refs.iter().map(|r| r.0).collect::<Vec<_>>(), vec![2, 11, 11, 12]);
        assert_eq!(refs[1], (11, 4, 10));
        assert!(references(SRC, "pieces").iter().all(|r| (5..=8).contains(&r.0)));
        assert_eq!(references(SRC, "Hero"), vec![(13, 5, 9)]);
    }

    #[test]
    fn signatures_follow_the_cursor() {
        let s = signature(SRC, "    points += gain(points, ").unwrap();
        assert_eq!(s.name, "gain");
        assert_eq!(s.params, vec!["pieces", "double: bool"]);
        assert_eq!(s.active, 1);
        assert_eq!(s.returns, Some("valeur"));
        assert!(s.markup().contains("<b>double: bool</b>"));
        let s = signature(SRC, "    butin.emit(").unwrap();
        assert_eq!((s.params.len(), s.active), (2, 0));
        let s = signature(SRC, "    if $Zone.overlaps(").unwrap();
        assert_eq!(s.returns, Some("booléen"));
        let s = signature(SRC, "    change_scene(\"a,b\", ").unwrap();
        assert_eq!(s.active, 1);
        assert!(signature(SRC, "    gain(1, 2)").is_none());
        assert!(signature(SRC, "    x = (1 + ").is_none());
        let s = signature(SRC, "    gain(f(1, 2), ").unwrap();
        assert_eq!(s.active, 1);
    }

    #[test]
    fn hover_help() {
        assert_eq!(
            hover(SRC, 11, 15).unwrap(),
            "func gain(pieces, double: bool) → valeur   ·   ligne 6"
        );
        assert_eq!(hover(SRC, 11, 5).unwrap(), "var points = 0   ·   ligne 3");
        assert_eq!(hover(SRC, 12, 6).unwrap(), "signal butin(total, vies)   ·   ligne 2");
        assert_eq!(hover(SRC, 13, 6).unwrap(), "$Hero · nœud de la scène");
        assert!(hover(SRC, 10, 16).unwrap().starts_with("delta"));
        assert!(hover(SRC, 12, 12).unwrap().starts_with("signal.emit"));
        assert_eq!(hover(SRC, 2, 20), None);
        assert_eq!(hover(SRC, 13, 30), None);
        assert_eq!(hover(SRC, 4, 0), None);
    }

    #[test]
    fn breakpoints_only_on_traced_lines() {
        let src = "signal fin\nfunc _on_Hero_picked():\n    fin.emit()\n    $Bip.play()\n    change_scene(\"victoire\") # bravo\n    Save.checkpoint()\n    $Record.value = Save.best()\n";
        let lines: Vec<usize> = (0..8).filter(|l| breakable(src, *l)).collect();
        assert_eq!(lines, vec![1, 2, 4, 5]);
    }

    #[test]
    fn diagnosis_points_to_the_line() {
        let mut p: Value =
            serde_json::from_str(include_str!("../templates/patrouille.json")).unwrap();
        assert!(matches!(diagnose(&p, "partie"), Diagnosis::Valid { nodes: 1 }));
        p["script"]["partie"] = "extends Node2D\nvar a = 0\n\nfunc _ready():\n    b = 1\n".into();
        match diagnose(&p, "partie") {
            Diagnosis::Error { line, place, .. } => {
                assert_eq!(line, Some(4));
                assert_eq!(place, "jardin/World");
            }
            other => panic!("{other:?}"),
        }
        p["script"]["libre"] = "func _ready():\n    pass\n".into();
        assert_eq!(diagnose(&p, "libre"), Diagnosis::Unattached);
    }
}
