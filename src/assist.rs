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
        format!("  {}({params}){ret}", gtk::glib::markup_escape_text(&self.name))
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
mod tests;

mod diagnostics;
pub(crate) use self::diagnostics::diagnose;

pub(crate) use self::diagnostics::{breakable, definition, references, word_at};
use self::diagnostics::{code_only, ident_char};
