use super::*;
fn project() -> Value {
    serde_json::from_str(include_str!("../../templates/patrouille.json")).unwrap()
}
#[test]
fn inherited_exports() {
    let mut p = project();
    p["scene"]["ennemi"]["Garde"]["exports"]["vitesse"] = 3.into();
    let cpp = crate::scene::code(&p).unwrap();
    assert!(cpp.contains("v_Garde_vitesse=bn::fixed(3)"));
    assert!(cpp.contains("v_Sentinelle_vitesse=bn::fixed(2)"));
    assert!(cpp.contains("v_Sentinelle_clignote=false"));
    p["scene"]["jardin"]["Garde"]["exports"]["vitesse"] = false.into();
    assert!(crate::scene::code(&p).unwrap_err().contains("incompatible"));
}
#[test]
fn arguments_and_diagnostic() {
    let mut p = project();
    let cpp = crate::scene::code(&p).unwrap();
    assert!(cpp.contains("fn_World__on_World_butin(arg0_World_butin,arg1_World_butin)"));
    assert!(!cpp.contains("atelier_debug"));
    assert!(crate::scene::generate(&p, true)
        .unwrap()
        .contains("atelier_debug.trace"));
    for src in [
        "signal alerte(n)\nfunc _ready():\n    alerte.emit()",
        "signal alerte(n)\nfunc _ready():\n    alerte.emit(true)",
        "signal alerte(n)\nfunc _on_World_alerte():\n    pass",
        "signal alerte(a,a)",
        "@export var n = 40000",
    ] {
        p["script"]["partie"] = src.into();
        assert!(crate::scene::code(&p).is_err(), "{src}");
    }
}
fn compile_partie(p: &mut Value, src: &str) -> Result<String, String> {
    p["script"]["partie"] = src.into();
    crate::scene::code(p)
}
#[test]
fn sprite_transform_properties() {
    let mut p = project();
    p["scene"]["jardin"]["Hero"]["rotation"] = 30.into();
    p["scene"]["jardin"]["Hero"]["scale_x"] = 150.into();
    p["scene"]["jardin"]["Hero"]["flip_h"] = true.into();
    let src = "extends Node2D\nfunc _process(delta):\n    $Hero.rotation_degrees += 5\n    $Hero.scale.y = 2\n    $Piece1.flip_v = not $Piece1.flip_v\n    if $Hero.scale.x > 1:\n        $Hero.flip_h = false\n";
    let cpp = compile_partie(&mut p, src).unwrap();
    for part in [
        "n_Hero.rotation=30;",
        "n_Hero.scale_x=bn::fixed(150)/100;",
        "n_Hero.flip_h=true;",
        "spr_Hero.place(n_Hero.wx()-view_x,n_Hero.wy()-view_y,n_Hero);",
        "n_Hero.rotation",
        "n_Hero.scale_y",
        "n_Piece1.flip_v",
        "n_Hero.scale_x",
    ] {
        assert!(cpp.contains(part), "{part}");
    }
    assert!(!cpp.contains("n_Hero.scale_y=bn::fixed"));
    // Un Label ne tourne pas ; une valeur hors limites est refusée.
    assert!(compile_partie(
        &mut p,
        "extends Node2D\nfunc _process(delta):\n    $Or.rotation_degrees = 3\n"
    )
    .is_err());
    p["scene"]["jardin"]["Hero"]["scale_x"] = 0.into();
    assert!(crate::scene::validate(&p).unwrap_err().contains("scale_x"));
}
#[test]
fn functions_with_parameters_and_results() {
    let mut p = project();
    let src = "extends Node2D\nvar points = 0\n\nfunc bonus(n, double: bool):\n    if double:\n        return n * 2\n    return n\n\nfunc vide(n):\n    return n == 0\n\nfunc ajouter(n):\n    points += bonus(n, n > 2)\n    if vide(points):\n        return\n    $Or.value = points\n\nfunc _process(delta):\n    ajouter(3)\n    if vide(bonus(1, false) - 1):\n        $Vie.value = bonus(2, true) + 1\n";
    let cpp = compile_partie(&mut p, src).unwrap();
    assert!(cpp.contains("auto fn_World_bonus=[&]([[maybe_unused]] bn::fixed param_n,[[maybe_unused]] bool param_double)->bn::fixed{"));
    assert!(cpp.contains("return bn::fixed(0);\n};"));
    assert!(cpp.contains("auto fn_World_vide=[&]([[maybe_unused]] bn::fixed param_n)->bool{"));
    assert!(cpp.contains("auto fn_World_ajouter=[&]([[maybe_unused]] bn::fixed param_n){"));
    assert!(cpp.contains("fn_World_bonus(param_n,(param_n > bn::fixed(2)))"));
    assert!(cpp.contains("fn_World_ajouter(bn::fixed(3));"));
    assert!(!cpp.contains(RET));
    for (bad, why) in [
        ("func f(a):\n    pass\nfunc _ready():\n    f()", "attend 1"),
        ("func f(a: bool):\n    pass\nfunc _ready():\n    f(1)", "booléen"),
        ("func f():\n    return 1\n    return true", "même type"),
        (
            "func f():\n    return 1\nfunc _ready():\n    if f():\n        pass",
            "condition",
        ),
        (
            "func _ready():\n    var x = g()\nfunc g():\n    return 1",
            "annoncer son retour",
        ),
        ("func _ready():\n    g()\nfunc h():\n    pass", "fonction inconnue · g"),
        (
            "var t = [1, 2]\nfunc _ready():\n    g(t)\nfunc g(l: Array[int]):\n    pass",
            "définie plus haut",
        ),
        ("func _ready():\n    return", "return"),
        ("signal alerte\nfunc _on_World_alerte():\n    return 1", "récepteur"),
        ("func f(a, b, c, d, e):\n    pass", "4 au maximum"),
        ("func f(a: texte):\n    pass", "paramètres"),
        ("func f():\n    return\n    return 1", "même type"),
    ] {
        let e = compile_partie(&mut p, bad).unwrap_err();
        assert!(e.contains(why), "{bad}\n→ {e}");
    }
}
#[test]
fn fixed_size_arrays() {
    let mut p = project();
    let src = "extends Node2D\nvar scores = [0, 5, 10]\nvar vus = [false] * 32\nvar total = 0\n\nfunc somme():\n    var_inutile_absente = 0\n";
    assert!(compile_partie(&mut p, src).is_err());
    let src = "extends Node2D\nvar scores = [0, 5, 10]\nvar vus = [false] * 32\nvar total = 0\n\nfunc somme():\n    total = 0\n    for i in range(scores.size()):\n        total += scores[i]\n    return total\n\nfunc _process(delta):\n    scores[1] += 1\n    vus[scores[0] + 1] = not vus[2]\n    if vus[31] and somme() > scores.size():\n        $Or.value = scores[2 - 1]\n";
    let cpp = compile_partie(&mut p, src).unwrap();
    assert!(cpp.contains("bn::fixed v_World_scores[3]={bn::fixed(0),bn::fixed(5),bn::fixed(10)};"));
    assert!(cpp.contains("bool v_World_vus[32]={false,false,"));
    assert!(cpp.contains("auto at_World_vus=[](bn::fixed i){int k=i.integer();return k<0?0:(k>31?31:k);};"));
    assert!(cpp.contains("for(int loop_i=0;loop_i<3;++loop_i)"));
    assert!(cpp.contains("v_World_scores[at_World_scores(bn::fixed(loop_i))]"));
    assert!(cpp.contains("v_World_vus[at_World_vus((v_World_scores[at_World_scores(bn::fixed(0))] + bn::fixed(1)))] = (!v_World_vus[at_World_vus(bn::fixed(2))]);"));
    assert!(cpp.contains("(fn_World_somme() > bn::fixed(3))"));
    for (bad, why) in [
        ("var a = [0, true]", "même type"),
        ("var a = [0] * 129", "1 à 128"),
        ("var a = [0, 1] * 2", "seul élément"),
        ("@export var a = [0]", "@export"),
        ("var a = [0]\nfunc _ready():\n    a[true] = 1", "instruction"),
        ("var a = [0]\nfunc _ready():\n    a = 1", "instruction"),
        ("var a = [0]\nvar a = 1", "nom ou emplacement"),
        ("var a = [true]\nfunc _ready():\n    a[0] += 1", "instruction"),
    ] {
        let e = compile_partie(&mut p, bad).unwrap_err();
        assert!(e.contains(why), "{bad}\n→ {e}");
    }
}
#[test]
fn diagnostic_traces_point_to_lines() {
    let p = project();
    let release = crate::scene::code(&p).unwrap();
    assert!(!release.contains(".gbs:"));
    let debug = crate::scene::generate(&p, true).unwrap();
    assert!(debug.contains("atelier_debug.trace(\"partie.gbs:5 _on_World_butin\",0);"));
    assert!(debug.contains("atelier_debug.trace(\"partie.gbs:10 butin.emit\",0);"));
    assert!(debug.contains("atelier_debug.trace(\"partie.gbs:12 Save.submit\",0);"));
    assert!(debug.contains("atelier_debug.trace(\"partie.gbs:32 change_scene victoire\",0);"));
    assert!(debug.contains(",v_World_attente);"));
    assert!(debug.contains("atelier_debug.trace(\"partie.gbs:34 change_scene perdu\",0);"));
}
#[test]
fn saved_variables_live_in_slots() {
    let mut p = project();
    let src = "extends Node2D\n@save(3) var cle = false\n@save(0) var balises = 0 # feux allumés\n\nfunc _process(delta):\n    if not cle:\n        cle = true\n        balises += 1\n    $Or.value = balises + Save.get(5)\n";
    let cpp = compile_partie(&mut p, src).unwrap();
    assert!(cpp.contains("bool v_World_cle=inventory.values[3]!=0;"));
    assert!(cpp.contains("bn::fixed v_World_balises=bn::fixed(inventory.values[0]);"));
    assert!(cpp.contains("v_World_cle = true;inventory.set(3,v_World_cle?1:0);"));
    assert!(cpp.contains(
        ";inventory.set(0,(v_World_balises).integer());v_World_balises=bn::fixed(inventory.values[0]);"
    ));
    assert_eq!(save_usage(&p).as_deref(), Some("3 cases sur 32 · balises 0, cle 3"));
    assert_eq!(variable_names(src), ["cle", "balises"]);
    // Un autre script peut partager une case sous le même nom et le même type.
    p["script"]["autre"] = "@save(3) var cle = false\n".into();
    assert!(crate::scene::code(&p).is_ok());
    for (other, why) in [
        ("@save(3) var porte = false", "case 3 déjà déclarée pour cle"),
        ("@save(3) var cle = 0", "case 3 déjà déclarée pour cle"),
        ("@save(4) var cle = false", "cle occupe déjà la case 3"),
        ("@save(32) var trop = 0", "case de 0 à 31"),
        ("@save(6) var vies = 3", "0 ou false"),
    ] {
        p["script"]["autre"] = other.into();
        let e = crate::scene::code(&p).unwrap_err();
        assert!(
            e.starts_with("autre.gbs · ligne 1 · ") && e.contains(why),
            "{other} → {e}"
        );
    }
    p["script"]["autre"] = "".into();
    // La case 3 n’est plus accessible par son numéro en écriture.
    let e = compile_partie(&mut p, &format!("{src}    Save.set(3, 1)\n")).unwrap_err();
    assert!(e.contains("ligne 10"), "{e}");
    assert!(compile_partie(&mut p, "extends Node2D\n@save(1) var a = [0]\n").is_err());
}
#[test]
fn save_slots() {
    let mut p = project();
    let before = crate::scene::code(&p).unwrap();
    assert!(!before.contains("#define ATELIER_SLOTS"));
    let src = "extends Node2D\nfunc _process(delta):\n    if Input.is_action_just_pressed(\"a\") and not Save.slot_used(2):\n        Save.load(2, \"jardin\")\n";
    let cpp = compile_partie(&mut p, src).unwrap();
    assert!(cpp.starts_with("#define ATELIER_SLOTS\n"));
    assert!(cpp.contains("slot_used(2)"));
    let jardin = p["scene"]
        .as_object()
        .unwrap()
        .keys()
        .position(|k| k == "jardin")
        .unwrap();
    assert!(cpp.contains(&format!("next=load_slot(2,{jardin});")));
    assert!(cpp.contains("int current=(save_layout="));
    assert!(!cpp.contains("int current=resume_game("));
    assert_eq!(save_usage(&p).as_deref(), Some("0 cases sur 32 · 3 emplacements"));
    p["_isolated_scene"] = true.into();
    assert!(crate::scene::code(&p)
        .unwrap()
        .contains("int current=(slots_locked=true,writable=false,"));
    p["_isolated_scene"] = Value::Null;
    for bad in [
        "Save.load(3, \"jardin\")",
        "Save.load(0, \"absente\")",
        "Save.load(0)",
        "x = Save.slot_used(3)",
    ] {
        let src = format!("extends Node2D\nvar x = false\nfunc _ready():\n    {bad}\n");
        assert!(compile_partie(&mut p, &src).is_err(), "{bad}");
    }
}
#[test]
fn game_actions() {
    let mut p = project();
    p["actions"] = serde_json::json!({"tirer": ["b", "l"], "sauter": ["haut"]});
    let src = "extends Node2D\nfunc _process(delta):\n    if Input.is_action_just_pressed(\"tirer\"):\n        $Or.value = 1\n    if Input.is_action_pressed(\"sauter\") or Input.is_action_pressed(\"r\"):\n        $Or.value = 2\n";
    let cpp = compile_partie(&mut p, src).unwrap();
    assert!(cpp.contains("(bn::keypad::b_pressed()||bn::keypad::l_pressed())"));
    assert!(cpp.contains("bn::keypad::up_held()"));
    assert!(cpp.contains("bn::keypad::r_held()"));
    assert!(compile_partie(
        &mut p,
        "extends Node2D\nfunc _process(delta):\n    if Input.is_action_pressed(\"courir\"):\n        pass\n"
    )
    .is_err());
    for (actions, why) in [
        (serde_json::json!({"a": ["b"]}), "réservé"),
        (serde_json::json!({"": ["b"]}), "nom manquant"),
        (serde_json::json!({"tirer": []}), "une à quatre"),
        (serde_json::json!({"tirer": ["b", "b"]}), "répétée"),
        (serde_json::json!({"tirer": ["x"]}), "inconnue"),
        (
            serde_json::json!({"tirer": ["a", "b", "l", "r", "start"]}),
            "une à quatre",
        ),
    ] {
        p["actions"] = actions;
        let e = crate::scene::code(&p).unwrap_err();
        assert!(e.contains(why), "{e}");
    }
}
/// Patrouille avec une scène balle à précharger.
fn with_balle() -> Value {
    let mut p = project();
    let mut root = p["scene"]["victoire"]["World"].clone();
    root["script"] = "projectile".into();
    p["scene"]["balle"] = serde_json::json!({ "Balle": root });
    p["script"]["projectile"] = include_str!("../../tests/projectile.gbs").into();
    p
}
#[test]
fn vectors_inputs_and_keys() {
    let mut p = project();
    let cpp = compile_partie(&mut p, include_str!("../../tests/vecteurs.gbs")).unwrap();
    for part in [
            "[[maybe_unused]] auto v_World_vitesse=atelier_vec{bn::fixed(bn::fixed(3)),bn::fixed(bn::fixed(4))};",
            "[[maybe_unused]] bn::vector<atelier_text,32> v_World_noms;",
            "[[maybe_unused]] bn::vector<atelier_vec,32> v_World_points;",
            "atelier_len(v_World_vitesse)",
            "atelier_norm(v_World_vitesse)",
            "auto fn_World_milieu=[&]([[maybe_unused]] atelier_vec param_a,[[maybe_unused]] atelier_vec param_b)->atelier_vec{",
            "atelier_div((param_a + param_b),bn::fixed(2))",
            "(v_World_vitesse).x = bn::fixed(10);",
            "{atelier_vec p=atelier_vec{bn::fixed(bn::fixed(10)),bn::fixed(bn::fixed(20))};n_World.x=p.x;n_World.y=p.y;}",
            "atelier_vec{n_Hero.wx(),n_Hero.wy()}",
            "for(atelier_text loop_k:{atelier_text(\"vie\"),atelier_text(\"or\")}){",
            "for(auto loop_v:{v_World_stats__vie,v_World_stats__or}){",
            "if(k==\"or\")return v_World_stats__or;",
            "atelier_dir(int(bn::keypad::right_held())-int(bn::keypad::left_held()),int(bn::keypad::down_held())-int(bn::keypad::up_held()))",
            "bn::fixed(int(bn::keypad::right_held())-int(bn::keypad::left_held()))",
            "atelier_toward(",
            "atelier_vstr(",
        ] {
            assert!(cpp.contains(part), "{part}");
        }
    let debug = crate::scene::generate(&p, true).unwrap();
    assert!(debug.contains("atelier_debug.trace(\"partie.gbs:51 print vitesse\","));
    assert!(
        !debug.contains("watch(0,v_World_vitesse)"),
        "les vecteurs ne sont pas suivis dans F7"
    );
    for (src, why) in [
        (
            "func _ready():\n    Save.set(0, Vector2(1, 2) + 3)\n",
            "vecteur plus nombre",
        ),
        (
            "func _ready():\n    Save.set(0, Vector2(1, 2) * Vector2(1, 2))\n",
            "vecteur fois vecteur",
        ),
        (
            "func _ready():\n    var v = Vector2(1, 2)\n    v %= 2\n",
            "reste d’un vecteur",
        ),
        ("func _ready():\n    position = 3\n", "position d’un nombre"),
        (
            "func _ready():\n    Save.set(0, Vector2(true, 2).x)\n",
            "composante booléenne",
        ),
        (
            "var d = {\"a\": 1, \"b\": true}\nfunc _ready():\n    var k = \"a\"\n    Save.set(0, d[k])\n",
            "clé calculée, types mêlés",
        ),
        (
            "func _ready():\n    Save.set(0, Input.get_axis(\"gauche\"))\n",
            "get_axis à un argument",
        ),
    ] {
        let src = format!("extends Node2D\n{src}");
        assert!(compile_partie(&mut p, &src).is_err(), "{why}");
    }
}

mod language;
mod syntax;
