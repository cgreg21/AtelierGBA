use crate::sheet::{import, Cell};
use serde_json::Value;

/// Une importation préparée entièrement avant de modifier le projet ouvert.
pub enum Output<'a> {
    Sprites,
    Animation {
        scene: &'a str,
        node: &'a str,
        clip: &'a str,
        fps: u32,
        repeat: bool,
    },
    Tileset {
        target: Option<(&'a str, &'a str)>,
        terrain: bool,
    },
}
pub fn prepare(
    p: &Value,
    base: &str,
    cells: &[&Cell],
    folder: &str,
    output: Output<'_>,
) -> Result<(Value, Vec<String>), String> {
    let mut next = p.clone();
    let names = import(&mut next, base, cells, folder)?;
    match output {
        Output::Sprites => {}
        Output::Animation {
            scene,
            node,
            clip,
            fps,
            repeat,
        } => {
            let v = &next["scene"][scene][node];
            if v["instance"].is_string()
                || !matches!(
                    v["type"].as_str(),
                    Some(
                        "Sprite2D"
                            | "AnimatedSprite2D"
                            | "Player2D"
                            | "ActionHero2D"
                            | "RpgParty"
                            | "Platformer2D"
                    )
                )
            {
                return Err("Sélectionner un sprite ou un personnage local dans la scène".into());
            }
            if !(1..=60).contains(&fps) {
                return Err("Cadence de 1 à 60 images/s".into());
            }
            let duration = (60 + fps / 2) / fps;
            let updated = crate::animation::compose(&next, v, clip, &names, duration, repeat)?;
            next["scene"][scene][node] = updated;
        }
        Output::Tileset { target, terrain } => {
            crate::tileset::create(&mut next, base, &names, terrain)?;
            if let Some((scene, node)) = target {
                if next["scene"][scene][node]["type"] != "TileMap"
                    || next["scene"][scene][node]["instance"].is_string()
                {
                    return Err("Sélectionner une TileMap locale".into());
                }
                next["scene"][scene][node]["tileset"] = base.into();
            }
        }
    }
    Ok((next, names))
}
