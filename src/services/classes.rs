//! Hiérarchie des classes de nœuds, comme dans Godot : chaque type hérite d’une
//! classe parente jusqu’à `Node`. Les classes abstraites (Node, CanvasItem,
//! Control, CharacterBody2D) servent à ranger les types et à écrire `extends`,
//! mais ne se créent pas directement.
use crate::scene::TYPES;

/// (classe, parente). L’ordre est celui du dialogue de création.
pub const CLASSES: [(&str, &str); 30] = [
    ("Node", ""),
    ("Timer", "Node"),
    ("AudioPlayer", "Node"),
    ("MusicPlayer", "Node"),
    ("RpgBattle", "Node"),
    ("CanvasItem", "Node"),
    ("Node2D", "CanvasItem"),
    ("Camera2D", "Node2D"),
    ("Marker2D", "Node2D"),
    ("Path2D", "Node2D"),
    ("Sprite2D", "Node2D"),
    ("AnimatedSprite2D", "Sprite2D"),
    ("Particles2D", "Node2D"),
    ("TileMap", "Node2D"),
    ("StaticBody2D", "Node2D"),
    ("Area2D", "Node2D"),
    ("Portal2D", "Area2D"),
    ("Pickup2D", "Area2D"),
    ("CharacterBody2D", "Node2D"),
    ("Player2D", "CharacterBody2D"),
    ("Platformer2D", "CharacterBody2D"),
    ("ActionHero2D", "CharacterBody2D"),
    ("RpgParty", "CharacterBody2D"),
    ("Enemy2D", "CharacterBody2D"),
    ("ActionEnemy2D", "CharacterBody2D"),
    ("Control", "CanvasItem"),
    ("Label", "Control"),
    ("DialogBox", "Control"),
    ("ChoiceMenu", "Control"),
    ("HealthBar", "Control"),
];

pub fn parent(class: &str) -> Option<&'static str> {
    CLASSES
        .iter()
        .find(|c| c.0 == class)
        .map(|c| c.1)
        .filter(|p| !p.is_empty())
}

/// La classe puis ses ancêtres : `Sprite2D, Node2D, CanvasItem, Node`.
pub fn chain(class: &str) -> Vec<&'static str> {
    let mut out = vec![];
    let mut current = CLASSES.iter().find(|c| c.0 == class).map(|c| c.0);
    while let Some(c) = current {
        out.push(c);
        current = parent(c);
    }
    out
}

pub fn is_abstract(class: &str) -> bool {
    !TYPES.contains(&class)
}

pub fn depth(class: &str) -> usize {
    chain(class).len().saturating_sub(1)
}

/// `kind` est-il `class` ou l’une de ses classes dérivées ?
pub fn inherits(kind: &str, class: &str) -> bool {
    chain(kind).contains(&class)
}

/// Description des classes abstraites, pour le dialogue de création.
pub fn abstract_description(class: &str) -> &'static str {
    match class {
        "Node" => "Classe de base de tous les nœuds : un nom, un parent, des enfants et un script.",
        "CanvasItem" => "Tout ce qui se dessine à l’écran. Porte la visibilité.",
        "CharacterBody2D" => "Personnages qui se déplacent avec des collisions : joueurs et ennemis.",
        "Control" => "Interface collée à l’écran : textes, dialogues, menus et jauges. Suit la caméra.",
        _ => "",
    }
}

/// Classes à afficher en arbre : `shown` et tous leurs ancêtres, dans l’ordre de
/// `CLASSES`, avec leur profondeur.
pub fn tree(shown: &[&str]) -> Vec<(&'static str, usize)> {
    CLASSES
        .iter()
        .map(|c| c.0)
        .filter(|c| shown.iter().any(|s| inherits(s, c)))
        .map(|c| (c, depth(c)))
        .collect()
}

/// Ordre d’un parcours en profondeur : chaque classe suit sa parente.
#[cfg(test)]
fn depth_first() -> bool {
    CLASSES.iter().enumerate().all(|(i, (c, p))| {
        p.is_empty()
            || CLASSES[..i].iter().any(|x| x.0 == *p)
                && CLASSES[CLASSES.iter().position(|x| x.0 == *p).unwrap() + 1..i]
                    .iter()
                    .all(|x| inherits(x.0, p))
            || c.is_empty()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_type_has_a_class_and_reaches_node() {
        for kind in TYPES {
            let c = chain(kind);
            assert_eq!(c.first(), Some(&kind), "{kind}");
            assert_eq!(c.last(), Some(&"Node"), "{kind}");
            assert!(!is_abstract(kind));
        }
        let abstracts: Vec<_> = CLASSES.iter().map(|c| c.0).filter(|c| is_abstract(c)).collect();
        assert_eq!(abstracts, ["Node", "CanvasItem", "CharacterBody2D", "Control"]);
        for a in abstracts {
            assert!(!abstract_description(a).is_empty());
        }
        assert_eq!(CLASSES.len(), TYPES.len() + 4);
        assert!(depth_first());
    }
    #[test]
    fn inheritance() {
        assert_eq!(
            chain("AnimatedSprite2D"),
            ["AnimatedSprite2D", "Sprite2D", "Node2D", "CanvasItem", "Node"]
        );
        assert!(inherits("Portal2D", "Area2D"));
        assert!(inherits("Label", "CanvasItem"));
        assert!(!inherits("Label", "Node2D"));
        assert!(!inherits("Timer", "CanvasItem"));
        assert_eq!(
            tree(&["Pickup2D", "Timer"]),
            [
                ("Node", 0),
                ("Timer", 1),
                ("CanvasItem", 1),
                ("Node2D", 2),
                ("Area2D", 3),
                ("Pickup2D", 4)
            ]
        );
    }
}
