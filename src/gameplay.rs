use crate::scene::text;
use serde_json::Value;

pub fn player(v: &Value) -> bool {
    matches!(
        text(v, "type"),
        "Player2D" | "ActionHero2D" | "RpgParty" | "Platformer2D"
    )
}
pub fn settings(kind: &str) -> Vec<(&'static str, &'static str, i64, i64, i64)> {
    match kind {
        "HealthBar" => vec![("hp", "Vie maximale", 1, 99, 3)],
        "RpgBattle" => vec![
            ("party", "Équipe", 1, 4, 3),
            ("initiative", "Initiative", 1, 15, 4),
        ],
        "ActionEnemy2D" => vec![
            ("hp", "Vie", 1, 99, 2),
            ("damage", "Dégâts", 1, 99, 1),
            ("travel", "Trajet", 0, 200, 30),
        ],
        "Enemy2D" => vec![
            ("travel", "Trajet", 0, 200, 40),
            ("damage", "Dégâts", 1, 99, 1),
        ],
        "Pickup2D" => vec![("points", "Points", 1, 999, 1)],
        "RpgParty" => vec![
            ("hp", "Vie", 1, 99, 3),
            ("grace", "Protection", 1, 600, 60),
            ("steps", "Pas par rencontre", 1, 9999, 96),
        ],
        "Player2D" | "ActionHero2D" | "Platformer2D" => {
            vec![("hp", "Vie", 1, 99, 3), ("grace", "Protection", 1, 600, 60)]
        }
        "Particles2D" => vec![
            ("count", "Particules", 2, 12, 6),
            ("life", "Durée", 4, 90, 18),
        ],
        _ => vec![],
    }
}
pub fn emit(
    p: &Value,
    nodes: &Value,
    init: &mut String,
    tick: &mut String,
    render: &mut String,
) -> Result<(), String> {
    let map = nodes.as_object().unwrap();
    let mut budget = 0;
    for (n, v) in map {
        let kind = text(v, "type");
        for (f, title, min, max, _) in settings(kind) {
            if !v[f].is_null() && !v[f].as_i64().is_some_and(|x| (min..=max).contains(&x)) {
                return Err(format!("{n} · {title} doit être entre {min} et {max}"));
            }
        }
        match kind {
            "RpgBattle" => {
                let count = v["party"].as_i64().unwrap_or(3);
                let rate = v["initiative"].as_i64().unwrap_or(4);
                *init += &format!("int gauge_{n}[{count}]={{}};\n");
                *tick+=&format!("if(n_{n}.running && n_{n}.shown() && n_{n}.value<=0){{for(int i=0;i<{count};++i){{gauge_{n}[i]+={rate}+i;if(gauge_{n}[i]>=240 && n_{n}.value<=0){{gauge_{n}[i]-=240;n_{n}.value=i+1;}}}}}}\n");
            }
            "ActionEnemy2D" if text(v, "behavior") == "poursuite" => {
                let hero = map
                    .iter()
                    .find(|(_, v)| player(v))
                    .map(|(name, _)| name)
                    .ok_or("Poursuite sans joueur")?;
                *init += &format!("n_{n}.health={};\n", v["hp"].as_i64().unwrap_or(2));
                *tick+=&format!("if(n_{n}.shown()&&n_{n}.running)n_{n}.approach((n_{hero}.wx()-n_{n}.wx()+n_{n}.x).integer(),(n_{hero}.wy()-n_{n}.wy()+n_{n}.y).integer(),{});\n",v["speed"]);
            }
            "Enemy2D" | "ActionEnemy2D" => {
                if kind == "ActionEnemy2D" {
                    *init += &format!("n_{n}.health={};\n", v["hp"].as_i64().unwrap_or(2));
                }
                let travel = v["travel"].as_i64().unwrap_or(40);
                let axis = if v["along_y"] == true { "y" } else { "x" };
                *init += &format!("Patrol patrol_{n}{{n_{n}.{axis}}};\n");
                *tick+=&format!("if(n_{n}.running && n_{n}.shown())patrol_{n}.advance(n_{n}.{axis},{travel},{});\n",v["speed"]);
            }
            "Particles2D" => {
                let a = text(v, "asset");
                let count = v["count"].as_i64().unwrap_or(6);
                let life = v["life"].as_i64().unwrap_or(18);
                budget += count;
                *init += &format!("Burst<{count}> fx_{n}(bn::sprite_items::{a});\n");
                *tick += &format!("fx_{n}.step();\n");
                *render += &format!(
                    "fx_{n}.draw(view_x,view_y,n_{n}.shown(),{life},{});\n",
                    v["speed"]
                );
            }
            "Label" | "DialogBox" | "HealthBar" | "ChoiceMenu" => budget += 10,
            _ => (),
        }
        if crate::scene::asset(kind) == Some("sprite") && kind != "Particles2D" {
            budget += crate::sprites::pieces(p, v) as i64
        }
    }
    if budget > crate::sprites::HARDWARE as i64 {
        return Err(format!(
            "Budget de sprites dépassé · {budget} sprites matériels sur {} · un grand sprite en compte plusieurs",
            crate::sprites::HARDWARE
        ));
    }
    for (n, v) in map {
        if v["type"] == "Pickup2D" {
            *tick += &format!("n_{n}.collected=false;\n")
        }
    }
    for (n, v) in map.iter().filter(|(_, v)| player(v)) {
        let hp = v["hp"].as_i64().unwrap_or(3);
        let grace = v["grace"].as_i64().unwrap_or(60);
        *init += &format!("n_{n}.health={hp};\n");
        *tick += &format!("n_{n}.begin_frame();\n");
        if v["type"] == "ActionHero2D" {
            *tick += &format!("if(bn::keypad::b_pressed()&&n_{n}.shield==0)n_{n}.shield=18;\n");
        }
        for (other, o) in map {
            match text(o, "type") {
                "Enemy2D" | "ActionEnemy2D" => {
                    if v["type"] == "ActionHero2D" && o["type"] == "ActionEnemy2D" {
                        *tick+=&format!("if(n_{other}.shown()&&n_{n}.shown()&&bn::keypad::a_pressed()){{auto dx=n_{n}.wx()-n_{other}.wx();auto dy=n_{n}.wy()-n_{other}.wy();if(dx>-32&&dx<32&&dy>-32&&dy<32&&--n_{other}.health<=0){{n_{other}.visible=false;n_{n}.score+=10;}}}}\n");
                    }
                    *tick += &format!(
                        "n_{n}.contact(n_{other},{},{grace});\n",
                        o["damage"].as_i64().unwrap_or(1)
                    )
                }
                "Pickup2D" => {
                    *tick += &format!(
                        "n_{n}.collect(n_{other},{});\n",
                        o["points"].as_i64().unwrap_or(1)
                    )
                }
                _ => (),
            }
        }
        *render +=
            &format!("if(n_{n}.health==0 || (n_{n}.shield/4)%2) spr_{n}.set_visible(false);\n");
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::code;
    fn demo() -> Value {
        serde_json::from_str(include_str!("../templates/luciole.json")).unwrap()
    }
    #[test]
    fn callbacks() {
        let mut p = demo();
        let cpp = code(&p).unwrap();
        assert!(cpp.contains("if(n_Piece1.collected)fn_World__on_Piece1_collected()"));
        assert!(cpp.contains("fx_Eclat.start(n_Piece1)"));
        assert!(cpp.contains("n_Hero.contact(n_Garde,1,60)"));
        p["script"]["partie"] = Value::from("func _on_Garde_picked():\n    pass");
        assert!(code(&p).unwrap_err().contains("ligne 1"));
        p["script"]["partie"] = Value::from("func _ready():\n    Save.submit(true)");
        assert!(code(&p).unwrap_err().contains("ligne 2"));
    }
    #[test]
    fn limits() {
        let mut p = demo();
        p["scene"]["jardin"]["Garde"]["damage"] = Value::from(-1);
        assert!(code(&p).unwrap_err().contains("Dégâts"));
        let mut p = demo();
        let effect = p["scene"]["jardin"]["Eclat"].clone();
        for i in 0..15 {
            p["scene"]["jardin"][format!("Fx{i}")] = effect.clone();
        }
        assert!(code(&p).unwrap_err().contains("128"));
    }
}
