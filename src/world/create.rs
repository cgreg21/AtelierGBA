use super::*;
use crate::classes;

const CATEGORIES: [&str; 7] = [
    "Tous",
    "Organisation",
    "Affichage",
    "Personnages",
    "Interactions",
    "Interface",
    "Audio",
];

fn description(kind: &str) -> (&'static str, &'static str) {
    match kind {
        "Node2D" => (
            "Organisation",
            "Regroupe des enfants avec une position commune. Sert de racine ou de conteneur.",
        ),
        "Camera2D" => (
            "Organisation",
            "Définit le point de vue du jeu. Placée sous un personnage, elle suit ses déplacements.",
        ),
        "Marker2D" => (
            "Organisation",
            "Repère invisible dans le jeu, utilisé notamment comme point d’arrivée entre scènes.",
        ),
        "Path2D" => (
            "Organisation",
            "Décrit un trajet par une liste de points et une vitesse.",
        ),
        "Sprite2D" => (
            "Affichage",
            "Affiche une image du projet : décor, objet ou élément de personnage.",
        ),
        "AnimatedSprite2D" => (
            "Affichage",
            "Affiche une suite d’images. Ses clips se règlent dans le panneau Animation.",
        ),
        "TileMap" => (
            "Affichage",
            "Carte de tuiles à peindre. Jusqu’à trois couches : fond, terrain et avant.",
        ),
        "Particles2D" => (
            "Affichage",
            "Émet une gerbe de particules à partir d’un sprite, avec durée et quantité réglables.",
        ),
        "Player2D" => (
            "Personnages",
            "Personnage contrôlable dans les quatre directions, avec vie et collisions.",
        ),
        "Platformer2D" => (
            "Personnages",
            "Personnage de plateforme avec gravité, saut et collisions avec le terrain.",
        ),
        "ActionHero2D" => (
            "Personnages",
            "Héros de jeu d’action avec attaque, protection et points de vie.",
        ),
        "ActionEnemy2D" => (
            "Personnages",
            "Ennemi de jeu d’action qui patrouille ou poursuit le joueur.",
        ),
        "Enemy2D" => (
            "Personnages",
            "Ennemi qui patrouille sur un axe, avec trajet, vitesse et dégâts réglables.",
        ),
        "RpgParty" => (
            "Personnages",
            "Groupe jouable de RPG avec déplacements et compteur de pas pour les rencontres.",
        ),
        "RpgBattle" => (
            "Interactions",
            "Gère l’initiative et les tours d’une équipe lors d’un combat de RPG.",
        ),
        "Area2D" => (
            "Interactions",
            "Zone de détection qui signale l’entrée du joueur avec body_entered.",
        ),
        "StaticBody2D" => ("Interactions", "Obstacle immobile avec un rayon de collision."),
        "Portal2D" => (
            "Interactions",
            "Passe vers une autre scène, avec un point d’arrivée et un fondu facultatifs.",
        ),
        "Pickup2D" => (
            "Interactions",
            "Objet à ramasser qui ajoute des points et émet un signal de collecte.",
        ),
        "Timer" => (
            "Interactions",
            "Compte une durée en images puis émet timeout. Une seconde correspond à 60 images.",
        ),
        "Label" => ("Interface", "Affiche un texte court ou un compteur dans le jeu."),
        "DialogBox" => (
            "Interface",
            "Affiche des pages de dialogue, séparées par |, à avancer avec le bouton A.",
        ),
        "ChoiceMenu" => (
            "Interface",
            "Affiche des choix séparés par |, sélectionnés aux flèches et confirmés avec A.",
        ),
        "HealthBar" => (
            "Interface",
            "Affiche une jauge de vie avec une valeur maximale réglable.",
        ),
        "AudioPlayer" => (
            "Audio",
            "Joue un effet sonore du projet, par exemple lors d’un saut ou d’une collecte.",
        ),
        "MusicPlayer" => ("Audio", "Joue une musique du projet."),
        _ => ("", ""),
    }
}

fn normalize(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'à' | 'â' => 'a',
            'î' | 'ï' => 'i',
            'ô' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

fn results(query: &str, category: &str) -> Vec<&'static str> {
    let query = normalize(query);
    let mut found: Vec<_> = scene::TYPES
        .into_iter()
        .filter(|kind| {
            let (group, description) = description(kind);
            let text = normalize(&format!("{kind} {group} {description}"));
            (category == "Tous" || group == category) && query.split_whitespace().all(|word| text.contains(word))
        })
        .collect();
    found.sort_by_key(|kind| (!normalize(kind).starts_with(&query), *kind));
    found
}

/// Change le type d’un nœud comme « Changer le type » de Godot : nom, parent,
/// position, visibilité, script et enfants sont conservés.
pub(super) fn retype(p: &Value, scene: &str, n: &str, kind: &str) -> Result<Value, String> {
    let nodes = &p["scene"][scene];
    let old = &nodes[n];
    let before = text(old, "type");
    if old.is_null() {
        return Err("Le nœud n’existe plus.".into());
    }
    if classes::is_abstract(kind) {
        return Err(format!(
            "{kind} est une classe abstraite : choisissez une classe dérivée."
        ));
    }
    if kind == before {
        return Err(format!("{n} est déjà un {kind}."));
    }
    if old["instance"].is_string() {
        return Err("Une instance de scène garde le type de sa racine.".into());
    }
    if kind == "TileMap" || before == "TileMap" {
        return Err("Une TileMap ne change pas de type : ses tuiles seraient perdues.".into());
    }
    let mut node = old.clone();
    node["type"] = kind.into();
    if scene::asset(kind) != scene::asset(before) {
        node["asset"] = scene::asset(kind)
            .and_then(|g| p[g].as_object().and_then(|m| m.keys().next().cloned()))
            .unwrap_or_default()
            .into();
    }
    if kind == "Path2D" && !node["path"].is_string() {
        node["path"] = "0,0 64,0".into();
    }
    let mut next = nodes.clone();
    next[n] = node;
    let mut q = p.clone();
    q["scene"][scene] = next.clone();
    scene::validate(&q)?;
    // Le script attaché doit encore accepter le nœud (extends) : on ne refuse
    // que si le projet se compilait avant.
    if scene::code(p).is_ok() {
        scene::code(&q).map_err(|e| format!("Type refusé · {e}"))?;
    }
    Ok(next)
}

fn available_name(nodes: &Value, kind: &str) -> String {
    if nodes[kind].is_null() {
        return kind.to_owned();
    }
    (2..)
        .map(|i| format!("{kind}{i}"))
        .find(|name| nodes[name].is_null())
        .unwrap()
}

/// Prépare la scène sans toucher au projet ni à son historique.
fn prepare(p: &Value, scene: &str, parent: &str, kind: &str, name: &str) -> Result<Value, String> {
    let nodes = &p["scene"][scene];
    if nodes[parent].is_null() {
        return Err("Le parent n’existe plus. Sélectionnez un nœud dans la scène.".into());
    }
    if !scene::TYPES.contains(&kind) {
        return Err("Choisissez un type de nœud.".into());
    }
    if !scene::id(name) {
        return Err("Nom : 1 à 24 lettres, chiffres ou _, en commençant par une lettre ASCII.".into());
    }
    if !nodes[name].is_null() {
        return Err(format!("Le nom {name} existe déjà dans cette scène."));
    }
    if nodes.as_object().is_none_or(|m| m.len() >= 64) {
        return Err("La scène contient déjà 64 nœuds.".into());
    }
    let mut node = scene::node(kind, parent);
    match kind {
        "ChoiceMenu" => node["text"] = "Oui|Non".into(),
        "HealthBar" => node["text"] = "##########".into(),
        "Path2D" => node["path"] = "0,0 64,0".into(),
        "TileMap" => {
            let maps: Vec<_> = nodes
                .as_object()
                .unwrap()
                .values()
                .filter(|v| v["type"] == "TileMap")
                .collect();
            let layer = ["terrain", "fond", "avant"]
                .into_iter()
                .find(|&layer| {
                    !maps
                        .iter()
                        .any(|m| m["layer"] == layer || (layer == "terrain" && text(m, "layer").is_empty()))
                })
                .ok_or("Les trois couches de tuiles sont déjà présentes : fond, terrain et avant.")?;
            node["layer"] = layer.into();
            if let Some(size) = maps.iter().find_map(|m| layers::custom(m)) {
                layers::resize(&mut node, size)?;
            }
        }
        _ => {}
    }
    if let Some(group) = scene::asset(kind) {
        if let Some(first) = p[group].as_object().and_then(|m| m.keys().next()) {
            node["asset"] = first.clone().into();
        }
    }
    let mut next = nodes.clone();
    next[name] = node;
    Ok(next)
}

pub(super) struct Dialog {
    window: glib::WeakRef<gtk::Window>,
    world: std::rc::Weak<World>,
    parent: String,
    search: gtk::SearchEntry,
    category: gtk::ComboBoxText,
    list: gtk::ListBox,
    name: gtk::Entry,
    title: gtk::Label,
    detail: gtk::Label,
    message: gtk::Label,
    count: gtk::Label,
    create: gtk::Button,
    types: RefCell<Vec<&'static str>>,
    /// Lignes affichées : les types trouvés et leurs classes parentes, en arbre.
    rows: RefCell<Vec<&'static str>>,
    suggestion: RefCell<String>,
    /// Nœud dont on change le type, au lieu d’en créer un.
    change: Option<String>,
}

#[cfg(test)]
mod tests;

mod actions;
mod dialog;
