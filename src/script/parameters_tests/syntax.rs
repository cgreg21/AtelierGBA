use super::*;
#[test]
fn node_references() {
    let mut p = with_balle();
    let cpp = compile_partie(&mut p, include_str!("../../../tests/noeuds.gbs")).unwrap();
    for part in [
        "bn::fixed(n_Hero.health)",
        "[[maybe_unused]] auto v_World_cible=(&n_Piece1);",
        "[[maybe_unused]] bn::vector<Node*,32> v_World_gardes;v_World_gardes.push_back((&n_Garde));",
        "auto fn_World_compter=[&]([[maybe_unused]] Node* param_n)->bn::fixed{",
        "if((param_n)->visible){",
        "->Node*{",
        "fn_World_compter((&n_Piece2))",
        "{Node* f=v_World_cible;f->visible=false;f->running=false;f->freed=true;}",
        "(!(v_World_cible)->freed)",
        "atelier_spawn({&n_World_Balle1,&n_World_Balle2,&n_World_Balle3,&n_World_Balle4})",
        "atelier_spawn({&n_World_Tir1,&n_World_Tir2,&n_World_Tir3})",
        "n_World_Tir3.freed=true;",
        "if(!n_World_Tir1.freed){\nif(n_World_Tir1.fresh){\nv_World_Tir1_compte=bn::fixed(0);\n",
        "n_World_Tir1.fresh=false;",
        "bool conn_World_World_fini_compter_fin=false;",
        "if(conn_World_World_fini_compter_fin&&event_World_fini)fn_World_compter_fin();",
        "conn_World_World_fini_compter_fin=false;",
        "(l_World_b)->x = bn::fixed(10);",
    ] {
        assert!(cpp.contains(part), "{part}");
    }
    assert!(!cpp.contains("n_World_Balle5"), "quatre exemplaires par défaut");
    let debug = crate::scene::generate(&p, true).unwrap();
    assert!(debug.contains("atelier_debug.trace(\"partie.gbs:65 print fin\","));
    for (src, why) in [
        (
            "var h = $Hero\nfunc _ready():\n    h = $Piece1\n    Save.set(0, h.health)\n",
            "réaffectée : plus de health",
        ),
        ("func _ready():\n    $Hero.hurt.connect(absente)\n", "fonction inconnue"),
        (
            "func f(n):\n    pass\nfunc _ready():\n    $Hero.hurt.connect(f)\n",
            "signal intégré sans valeur",
        ),
        (
            "func f():\n    pass\nfunc _ready():\n    $Or.timeout.connect(f)\n",
            "type de nœud",
        ),
        ("@pool(0) const B = preload(\"balle\")\n", "@pool"),
        ("const B = preload(\"absente\")\n", "scène absente"),
        ("var v: Node2D = 3\n", "type annoncé"),
        ("func _ready():\n    var e = $Hero\n    e += $Or\n", "addition de nœuds"),
        (
            "func _ready():\n    Save.set(0, $Hero.overlaps(5))\n",
            "overlaps d’un nombre",
        ),
    ] {
        let src = format!("extends Node2D\n{src}");
        assert!(compile_partie(&mut p, &src).is_err(), "{why}");
    }
    // Sans preload, rien ne change dans la scène.
    assert!(!crate::scene::code(&project()).unwrap().contains(".freed=true;"));
}
#[test]
fn data_syntax() {
    let mut p = project();
    let src = include_str!("../../../tests/donnees.gbs");
    let cpp = compile_partie(&mut p, src).unwrap();
    let full = crate::scene::code(&p).unwrap();
    assert!(full.contains("using atelier_text=bn::string<40>;"), "data.hpp inclus");
    for part in [
        "[[maybe_unused]] bn::vector<bn::fixed,32> v_World_sac;v_World_sac.push_back(bn::fixed(3));v_World_sac.push_back(bn::fixed(1));",
        "[[maybe_unused]] bn::vector<bool,32> v_World_drapeaux;",
        "[[maybe_unused]] bn::fixed v_World_stats__vie=bn::fixed(3);",
        "[[maybe_unused]] atelier_text v_World_stats__nom=atelier_text(\"ARI\");",
        "[[maybe_unused]] auto& param_liste",
        "fn_World_total(v_World_sac)",
        "fn_World_total(v_World_fixe)",
        "->atelier_text{",
        "atelier_append(v_World_sac,bn::fixed(4));",
        "atelier_has(v_World_sac,bn::fixed(7))",
        "atelier_at(v_World_sac,bn::fixed(5)) = bn::fixed(8);",
        "v_World_stats__vie += bn::fixed(2);",
        "v_World_nom = atelier_cat(v_World_nom,",
        "atelier_text text_Or(\"OR\"),shown_Or=text_Or;",
        "cap_Or.draw(n_Or,text_Or,true);",
        "(true  and  (!false))",
    ] {
        assert!(cpp.contains(part) || full.contains(part), "{part}");
    }
    let debug = crate::scene::generate(&p, true).unwrap();
    assert!(debug.contains("atelier_debug.trace(\"partie.gbs:58 print sac\","));
    assert!(
        !debug.contains("atelier_debug.watch(1,v_World_nom)"),
        "les chaînes ne sont pas suivies dans F7"
    );
    // Les projets sans données n’incluent rien de plus.
    let plain = crate::scene::code(&project()).unwrap();
    assert!(!plain.contains("atelier_text") && !plain.contains("@ATELIER_DATA@"));
    let head = "extends Node2D\nvar a: Array[int] = [1]\nvar d = {\"k\": 1}\nvar s = \"x\"\nfunc _ready():\n";
    for (body, why) in [
        ("    a.append(true)\n", "type d’élément"),
        ("    s -= \"y\"\n", "soustraction de chaînes"),
        ("    Save.set(0, s)\n", "chaîne comme nombre"),
        ("    d[\"autre\"] = 2\n", "clé inconnue"),
        ("    var e = {\"k\": 1}\n", "dictionnaire local"),
        ("    a = [2]\n", "réaffectation d’un tableau"),
        ("    Save.set(0, s < \"y\")\n", "comparaison de chaînes"),
    ] {
        assert!(compile_partie(&mut p, &format!("{head}{body}")).is_err(), "{why}");
    }
    for (decl, why) in [
        ("var e = {\"k\": 1, \"k\": 2}\n", "clé en double"),
        ("var e = {k: 1}\n", "clé sans guillemets"),
        ("@export var e = \"x\"\n", "@export d’une chaîne"),
        ("var e: Array[int] = [true]\n", "élément d’un autre type"),
    ] {
        let src = format!("extends Node2D\n{decl}func _ready():\n    pass\n");
        assert!(compile_partie(&mut p, &src).is_err(), "{why}");
    }
}
#[test]
fn gdscript_syntax() {
    let mut p = project();
    let src = include_str!("../../../tests/gdscript.gbs");
    let cpp = compile_partie(&mut p, src).unwrap();
    for part in [
        "const bn::fixed c_World_BASE=bn::fixed(3);",
        "for(auto loop_n:v_World_notes){",
        "while(true){",
        "continue;",
        "break;",
        "for(int loop_a=bn::fixed(bn::fixed(1)).integer(),end_a=bn::fixed(bn::fixed(4)).integer();loop_a<end_a;loop_a+=1){",
        "loop_b>end_b;loop_b+=-5){",
        "[[maybe_unused]] auto m_World_1=param_e;",
        "else if(m_World_1==bn::fixed(5)||m_World_1==bn::fixed(6)){",
        "else{",
        "[[maybe_unused]] bn::fixed l_World_v=bn::fixed(7.5);",
        "atelier_rng.get_int(hi-lo+1)",
    ] {
        assert!(cpp.contains(part), "{part}");
    }
    assert!(!cpp.contains("print compte"), "print absent hors F7");
    let debug = crate::scene::generate(&p, true).unwrap();
    assert!(
        debug.contains("atelier_debug.trace(\"partie.gbs:49 print compte\",bn::fixed(l_World_compte).integer());")
    );
    let head = "extends Node2D\nconst N = 2\nenum {A, B}\nfunc _ready():\n";
    for (body, why) in [
        ("    break\n", "boucle"),
        (
            "    if true:\n        var t = 1\n    else:\n        t = 2\n",
            "instruction",
        ),
        ("    var n = 1\n    var n = 2\n", "déjà pris"),
        ("    N = 3\n", "instruction"),
        ("    var b: bool = 1\n", "type annoncé"),
        ("    match 1:\n        true:\n            pass\n", "autre type"),
        (
            "    match 1:\n        _:\n            pass\n        1:\n            pass\n",
            "après _",
        ),
        ("    match 1:\n        pass\n", "motif"),
        ("    var m = min(1)\n", "valeur initiale"),
        ("    for i in range(1, 2, 0):\n        pass\n", "non nul"),
    ] {
        let e = compile_partie(&mut p, &format!("{head}{body}")).unwrap_err();
        assert!(e.contains(why), "{body} → {e}");
    }
    assert!(compile_partie(&mut p, "extends Node2D\nenum {A, B}\nenum {B}\n").is_err());
    // Le même nom de variable locale dans deux blocs voisins.
    assert!(compile_partie(
        &mut p,
        "extends Node2D\nfunc _ready():\n    if true:\n        var t = 1\n    else:\n        var t = 2\n"
    )
    .is_ok());
}
#[test]
fn watched_variables_skip_arrays() {
    let src = "var a = 0 # compteur\n@export var b = true\nvar c = [0] * 4\nfunc _ready():\n    var_local = 1\n";
    assert_eq!(variable_names(src), vec!["a", "b"]);
}
#[test]
fn lists_respect_nesting() {
    assert_eq!(
        split_list("f(1, 2), a[3], \"x,y\""),
        Some(vec!["f(1, 2)", "a[3]", "\"x,y\""])
    );
    assert_eq!(split_list("1,,2"), None);
    assert_eq!(invocation("f(g(1), 2)"), Some(("f", "g(1), 2")));
    assert_eq!(invocation("f(1) + g(2)"), None);
    assert_eq!(subscript("a[b[1]]"), Some(("a", "b[1]")));
    assert_eq!(subscript("a[1] + b[2]"), None);
}
#[test]
fn parameters_survive_rename() {
    let p = project();
    let next = crate::refs::rename(&p["scene"]["jardin"], "World", "Monde").unwrap();
    let changes = crate::refs::plan(&p, "jardin", &next, Some(("World", "Monde"))).unwrap();
    assert!(changes
        .iter()
        .any(|e| e.after.contains("func _on_Monde_butin(total, vies):")));
}
