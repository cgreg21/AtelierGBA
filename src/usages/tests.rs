use super::*;

fn sommet() -> Value {
    serde_json::from_str(include_str!("../../templates/sommet.json")).unwrap()
}

#[test]
fn sprite_usages() {
    let p = sommet();
    let scene = p["start"].as_str().unwrap().to_owned();
    let robot = of(&p, "sprite", "robot");
    let texts: Vec<_> = robot.iter().map(|u| u.text.as_str()).collect();
    assert!(
        texts
            .iter()
            .any(|t| t.starts_with(&format!("{scene}/Hero · ressource"))),
        "{texts:?}"
    );
    assert!(texts.iter().any(|t| t.contains("animation repos")), "{texts:?}");
    assert_eq!(
        robot[0].place,
        Place::Node {
            scene: scene.clone(),
            node: "Hero".into()
        }
    );
    let sol = of(&p, "sprite", "sol");
    assert!(
        sol.iter()
            .any(|u| u.text.contains("Terrain") && u.text.contains("tuiles")),
        "{sol:?}"
    );
    assert!(of(&p, "son", "laser").iter().any(|u| u.text.contains("AudioPlayer")));
    assert!(of(&p, "sprite", "inconnu").is_empty());
}

#[test]
fn scene_and_script_usages() {
    let mut p = sommet();
    let scene = p["start"].as_str().unwrap().to_owned();
    assert_eq!(of(&p, "scene", &scene)[0].text, "Scène initiale du projet");
    let script = p["scene"][&scene]["World"]["script"].as_str().unwrap_or("").to_owned();
    if !script.is_empty() {
        assert!(of(&p, "script", &script).iter().any(|u| u.text.contains("World")));
    }
    p["script"]["porte"] = Value::from(
        "func _ready():\n    # change_scene(\"cible\")\n    change_scene( \"cible\", \"Arrivee\")\n    fade_to_scene(\"cible\")\n",
    );
    let lines: Vec<_> = of(&p, "scene", "cible").into_iter().map(|u| u.place).collect();
    assert_eq!(
        lines,
        [2, 3].map(|l| Place::Script {
            name: "porte".into(),
            line: Some(l)
        })
    );
    assert!(unused(&p).contains(&("script".to_owned(), "porte".to_owned())));
    assert!(!unused(&p).contains(&("sprite".to_owned(), "robot".to_owned())));
}

#[test]
fn folders_and_search() {
    let mut p = sommet();
    let before = crate::project::code(&p);
    assert_eq!(normalize(" Personnages / Héros /"), Ok("Personnages/Héros".to_string()));
    assert!(normalize("a/b/c/d/e").is_err());
    set_folder(&mut p, "sprite", "robot", "Personnages/Héros").unwrap();
    set_folder(&mut p, "sprite", "pas", "Personnages/Héros").unwrap();
    set_folder(&mut p, "sprite", "sol", "Décor").unwrap();
    assert_eq!(folders(&p, "sprite"), ["Décor", "Personnages", "Personnages/Héros"]);
    assert_eq!(crate::project::code(&p), before, "les dossiers ne changent pas le jeu");
    crate::project::validate(&p).unwrap();
    let g = grouped(&p, "sprite", "héros");
    assert_eq!(g.keys().collect::<Vec<_>>(), ["Personnages/Héros"]);
    assert_eq!(grouped(&p, "sprite", "rob pers")["Personnages/Héros"], ["robot"]);
    assert!(grouped(&p, "sprite", "").contains_key(""));
    // Renommer un dossier déplace son contenu et ses sous-dossiers.
    assert_eq!(rename_folder(&mut p, "sprite", "Personnages", "Acteurs").unwrap(), 2);
    assert_eq!(folder(&p, "sprite", "robot"), "Acteurs/Héros");
    // Dissoudre : le contenu remonte au parent.
    rename_folder(&mut p, "sprite", "Acteurs/Héros", "").unwrap();
    assert_eq!(folder(&p, "sprite", "pas"), "Acteurs");
    // Retour à la racine et ressource supprimée : la clé disparaît.
    set_folder(&mut p, "sprite", "robot", "").unwrap();
    set_folder(&mut p, "sprite", "pas", "/").unwrap();
    p["sprite"].as_object_mut().unwrap().shift_remove("sol");
    tidy(&mut p);
    assert!(p.get(KEY).is_none());
}

#[test]
fn renaming_updates_every_reference() {
    let mut p = sommet();
    let scene = p["start"].as_str().unwrap().to_owned();
    set_folder(&mut p, "sprite", "robot", "Héros").unwrap();
    let plan = rename(&p, "sprite", "robot", "pilote").unwrap();
    let q = &plan.project;
    assert!(q["sprite"]["robot"].is_null() && !q["sprite"]["pilote"].is_null());
    assert_eq!(
        q["sprite"].as_object().unwrap().keys().position(|k| k == "pilote"),
        p["sprite"].as_object().unwrap().keys().position(|k| k == "robot"),
        "l’ordre des ressources est conservé"
    );
    assert_eq!(q["scene"][&scene]["Hero"]["asset"], "pilote");
    assert_eq!(folder(q, "sprite", "pilote"), "Héros");
    assert_eq!(of(q, "sprite", "pilote").len(), of(&p, "sprite", "robot").len());
    assert!(of(q, "sprite", "robot").is_empty());
    assert!(
        plan.lines.iter().any(|l| l.contains("animation marche")),
        "{:?}",
        plan.lines
    );
    // Toutes les scènes qui utilisent robot, et elles seules.
    let scenes: BTreeSet<String> = of(&p, "sprite", "robot")
        .into_iter()
        .filter_map(|u| match u.place {
            Place::Node { scene, .. } => Some(scene),
            _ => None,
        })
        .collect();
    assert!(scenes.contains(&scene));
    assert_eq!(plan.touched, scenes);
    // Tuiles : les préfixes ! et ^ sont gardés.
    let tiles = rename(&p, "sprite", "sol", "terre").unwrap();
    let before = &p["scene"][&scene]["Terrain"]["tiles"];
    let after = &tiles.project["scene"][&scene]["Terrain"]["tiles"];
    for (a, b) in before.as_array().unwrap().iter().zip(after.as_array().unwrap()) {
        assert_eq!(a.as_str().unwrap().replace("sol", "terre"), b.as_str().unwrap());
    }
    assert!(rename(&p, "sprite", "robot", "pas").unwrap_err().contains("déjà"));
    assert!(rename(&p, "sprite", "robot", "Pilote").is_err());
    assert!(rename(&p, "sprite", "robot", &scene).is_err());
}

#[test]
fn renaming_a_scene_rewrites_scripts() {
    let mut p = sommet();
    let scene = p["start"].as_str().unwrap().to_owned();
    p["script"]["porte"] = Value::from(format!(
        "func _ready():\n    # change_scene(\"{scene}\")\n    change_scene( \"{scene}\", \"Hero\")\n    fade_to_scene(\"{scene}x\")\n"
    ));
    let plan = rename(&p, "scene", &scene, "sommet2").unwrap();
    assert_eq!(plan.project["start"], "sommet2");
    let src = plan.project["script"]["porte"].as_str().unwrap();
    assert!(
        src.contains(&format!("# change_scene(\"{scene}\")")),
        "commentaire intact"
    );
    assert!(src.contains("change_scene( \"sommet2\", \"Hero\")"));
    assert!(
        src.contains(&format!("fade_to_scene(\"{scene}x\")")),
        "autre scène intacte"
    );
    assert!(plan.touched.contains("porte") && !plan.touched.contains(&scene));
    assert_eq!(
        rewrite_scene_calls("a change_scene(\"x\") b fade_to_scene(\"x\")", "x", "y"),
        "a change_scene(\"y\") b fade_to_scene(\"y\")"
    );
}

#[test]
fn removing_asks_for_a_replacement() {
    let mut p = sommet();
    let scene = p["start"].as_str().unwrap().to_owned();
    assert!(remove(&p, "sprite", "robot", None)
        .unwrap_err()
        .contains("remplacement"));
    let choices = replacements(&p, "sprite", "robot");
    assert!(choices.contains(&"pas".to_owned()) && !choices.contains(&"robot".to_owned()));
    let plan = remove(&p, "sprite", "robot", Some("pas")).unwrap();
    assert!(plan.project["sprite"]["robot"].is_null());
    assert_eq!(plan.project["scene"][&scene]["Hero"]["asset"], "pas");
    assert!(remove(&p, "sprite", "robot", Some("robot")).is_err());
    // Une ressource inutilisée part sans remplacement.
    p["sprite"]["chute"] = crate::sprites::value(&crate::sprites::Image::blank(16, 16));
    set_folder(&mut p, "sprite", "chute", "Brouillons").unwrap();
    let plan = remove(&p, "sprite", "chute", None).unwrap();
    assert!(plan.lines.is_empty() && plan.project.get(KEY).is_none());
    // Une taille différente casserait l’animation : refusé.
    p["sprite"]["grand"] = crate::sprites::value(&crate::sprites::Image::blank(32, 32));
    assert!(!replacements(&p, "sprite", "robot").contains(&"grand".to_owned()));
    assert!(remove(&p, "sprite", "robot", Some("grand"))
        .unwrap_err()
        .contains("plus valide"));
}
