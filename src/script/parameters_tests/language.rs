use super::*;
#[test]
fn text_format_and_methods() {
    let mut p = project();
    let cpp = compile_partie(&mut p, include_str!("../../../tests/textes.gbs")).unwrap();
    for part in [
        "atelier_cat(atelier_text(\"Score \"),atelier_pad(atelier_fint(v_World_score),3,'0'))",
        "atelier_ffix(bn::fixed(1.5),2)",
        "atelier_case(v_World_nom,true)",
        "atelier_sub(",
        "atelier_right(",
        "atelier_char(",
        "atelier_replace(",
        "atelier_num(atelier_text(\"12\")).integer()",
        "atelier_isnum(atelier_text(\"1.5\"),true)",
    ] {
        assert!(cpp.contains(part), "{part}\n{cpp}");
    }
    for (src, why) in [
        ("func _ready():\n    var t = \"%d %d\" % 3\n", "trop peu de valeurs"),
        ("func _ready():\n    var t = \"%d\" % [1, 2]\n", "trop de valeurs"),
        ("func _ready():\n    var t = \"%d\" % \"x\"\n", "%d d’un texte"),
        ("func _ready():\n    var t = \"%q\" % 1\n", "format inconnu"),
        ("func _ready():\n    var n = \"ab\".find(3)\n", "find d’un nombre"),
        (
            "func _ready():\n    var n = \"ab\".substr(\"a\")\n",
            "substr d’un texte",
        ),
    ] {
        let src = format!("extends Node2D\n{src}");
        assert!(compile_partie(&mut p, &src).is_err(), "{why}");
    }
}
#[test]
fn split_join_and_text_print() {
    let mut p = project();
    let src = include_str!("../../../tests/mots.gbs");
    let cpp = compile_partie(&mut p, src).unwrap();
    for part in [
        "[[maybe_unused]] bn::vector<atelier_text,32> v_World_mots;atelier_split(v_World_mots,v_World_csv,atelier_text(\",\"),true);",
        "atelier_split(l_World_pleins,v_World_csv,atelier_text(\",\"),false);",
        "atelier_split(v_World_liste,atelier_text(\"a b c d e f\"),atelier_text(\" \"),true);",
        "atelier_join(atelier_text(\" / \"),l_World_pleins)",
    ] {
        assert!(cpp.contains(part), "{part}\n{cpp}");
    }
    assert!(!cpp.contains("atelier_debug"), "print reste absent en F8");
    let debug = crate::scene::generate(&p, true).unwrap();
    assert!(debug.contains("atelier_debug.say(\"partie.gbs:26 print \","));
    assert!(debug.contains("atelier_debug.trace(\"partie.gbs:28 print vies\",bn::fixed(bn::fixed(3)).integer());"));
    for (src, why) in [
        (
            "func _ready():\n    var n: Array[int] = \"1,2\".split(\",\")\n",
            "split vers Array[int]",
        ),
        (
            "var n: Array[int] = []\nfunc _ready():\n    n = \"1,2\".split(\",\")\n",
            "affectation à Array[int]",
        ),
        (
            "var n = [1, 2]\nfunc _ready():\n    var t = \",\".join(n)\n",
            "join de nombres",
        ),
        ("func _ready():\n    var t = \"a\".split(3)\n", "séparateur numérique"),
        ("func _ready():\n    print(\"x\", $Hero)\n", "print d’un nœud"),
    ] {
        let src = format!("extends Node2D\n{src}");
        assert!(compile_partie(&mut p, &src).is_err(), "{why}");
    }
}
#[test]
fn await_in_receivers() {
    let mut p = project();
    let cpp = compile_partie(&mut p, include_str!("../../../tests/reception.gbs")).unwrap();
    for part in [
        "int stage_World_World_go=0;\nint wait_World_World_go=0;\n",
        "if(stage_World_World_go)return;",
        "[[maybe_unused]] bn::fixed l_World_World_go_depart{};",
        "l_World_World_go_depart=(v_World_etapes + bn::fixed(1));",
        "stage_World_World_go=1;",
        "if(stage_World_World_go==1&&(true)){stage_World_World_go=0;",
        "wait_World_World_go=(bn::fixed(bn::fixed(0.1))*60).round_integer();stage_World_World_go=2;",
        "if(stage_World_World_go==2&&(--wait_World_World_go<=0)){stage_World_World_go=0;",
        "l_World_suite_1_n=l_World_World_go_depart;",
    ] {
        assert!(cpp.contains(part), "{part}\n{cpp}");
    }
    let debug = crate::scene::generate(&p, true).unwrap();
    assert!(debug.contains("atelier_debug.trace(\"partie.gbs:24 print fin\","));
    for (src, why) in [
        (
            "signal go(n)\nfunc _on_World_go():\n    await get_tree().process_frame\n",
            "paramètre absent",
        ),
        (
            "signal go\nfunc _on_World_go():\n    await get_tree().process_frame\n    return\n",
            "return après await",
        ),
        (
            "signal go\nfunc _on_World_go():\n    if true:\n        await get_tree().process_frame\n",
            "await imbriqué",
        ),
        (
            "func _process(delta):\n    await get_tree().process_frame\n",
            "await dans _process",
        ),
    ] {
        let src = format!("extends Node2D\n{src}");
        assert!(compile_partie(&mut p, &src).is_err(), "{why}");
    }
}
#[test]
fn await_receiver_parameters() {
    let mut p = project();
    compile_partie(&mut p, include_str!("../../../tests/reception-parametres.gbs")).unwrap();
    for src in [
        "signal go(n)\nfunc _on_World_go(n, m):\n    await get_tree().process_frame\n",
        "signal go(n)\nfunc _on_World_go(n, n):\n    await get_tree().process_frame\n",
        "signal go(n)\nfunc _on_World_go(n):\n    await get_tree().process_frame\nfunc _process(delta):\n    Save.set(0, n)\n",
    ] {
        assert!(compile_partie(&mut p, &format!("extends Node2D\n{src}")).is_err());
    }
}
#[test]
fn await_in_called_functions() {
    let mut p = project();
    let cpp = compile_partie(&mut p, include_str!("../../../tests/attente.gbs")).unwrap();
    for part in [
        "[[maybe_unused]] bn::fixed l_World_patienter_1_n=bn::fixed(2);",
        "[[maybe_unused]] bn::fixed l_World_patienter_1_depart=l_World_base;",
        "[[maybe_unused]] bn::fixed l_World_doubler_2_valeur{};",
        "l_World_doubler_2_valeur=l_World_patienter_1_total;",
        "[[maybe_unused]] bn::fixed l_World_fin{};",
        "l_World_fin=bn::fixed(7);",
        "stage_World=5;",
    ] {
        assert!(cpp.contains(part), "{part}\n{cpp}");
    }
    assert!(
        !cpp.contains("fn_World_patienter") && !cpp.contains("stage_World=6;"),
        "une fonction avec await est mise en ligne"
    );
    let debug = crate::scene::generate(&p, true).unwrap();
    assert!(debug.contains("atelier_debug.trace(\"partie.gbs:28 print double\","));
    for (src, why) in [
        (
            "func f():\n    await get_tree().process_frame\nfunc _process(delta):\n    f()\n",
            "appel depuis _process",
        ),
        (
            "func f():\n    await get_tree().process_frame\nfunc _ready():\n    if true:\n        f()\n",
            "appel imbriqué",
        ),
        (
            "func f():\n    await get_tree().process_frame\nfunc _ready():\n    var x = f()\n",
            "appel dans une expression",
        ),
        (
            "func f():\n    await get_tree().process_frame\n    return\nfunc _ready():\n    f()\n",
            "return",
        ),
        (
            "func f() -> int:\n    await get_tree().process_frame\nfunc _ready():\n    f()\n",
            "valeur renvoyée",
        ),
        (
            "func f():\n    await get_tree().process_frame\n    f()\nfunc _ready():\n    f()\n",
            "récursion",
        ),
        (
            "func f(a):\n    await get_tree().process_frame\nfunc _ready():\n    f()\n",
            "argument absent",
        ),
    ] {
        let src = format!("extends Node2D\n{src}");
        assert!(compile_partie(&mut p, &src).is_err(), "{why}");
    }
    assert_eq!(
        rename("var a = a + \"a\" + b.a + $a + aa # a", &[("a".into(), "x".into())]),
        "var x = x + \"a\" + b.a + $a + aa # a"
    );
}
#[test]
fn forward_calls_and_cross_recursion() {
    let mut p = project();
    let cpp = compile_partie(&mut p, include_str!("../../../tests/croisee.gbs")).unwrap();
    for part in [
        "atelier_ref<bool(bn::fixed)> ref_World_est_pair;",
        "atelier_ref<bool(bn::fixed)> ref_World_est_impair;",
        "atelier_ref<atelier_text(bn::fixed,atelier_text)> ref_World_nom_de;",
        "atelier_ref<void(bn::fixed)> ref_World_noter;",
        "auto bound_World_est_impair=[&](bn::fixed a0)->bool{atelier_depth guard(depth_ref_World_est_impair);if(depth_ref_World_est_impair>64)return false;return fn_World_est_impair(a0);};",
        "ref_World_est_impair.bind(bound_World_est_impair);",
        "return fn_World_total(fn_World_total,a0);",
        "ref_World_nom_de(bn::fixed(2),atelier_text(\"\"))",
        "return ref_World_est_impair((param_n - bn::fixed(1)));",
    ] {
        assert!(cpp.contains(part), "{part}\n{cpp}");
    }
    // est_impair appelle est_pair, déjà définie : appel direct.
    assert!(cpp.contains("return fn_World_est_pair((param_n - bn::fixed(1)));"));
    // hofstadter_m appelle hofstadter_f, récursive et définie plus haut.
    assert!(cpp.contains("fn_World_hofstadter_f(fn_World_hofstadter_f,"), "{cpp}");
}
#[test]
fn functions_recursion_defaults_await() {
    let mut p = project();
    let cpp = compile_partie(&mut p, include_str!("../../../tests/fonctions.gbs")).unwrap();
    for part in [
        "int depth_World_fact=0;\n[[maybe_unused]] auto fn_World_fact=[&](auto& self_fn,[[maybe_unused]] bn::fixed param_n)->bn::fixed{\natelier_depth guard(depth_World_fact);if(depth_World_fact>64)return bn::fixed(0);",
        "self_fn(self_fn,(param_n - bn::fixed(1)))",
        "fn_World_fact(fn_World_fact,bn::fixed(6))",
        "fn_World_soin(bn::fixed(3),bn::fixed(2),false)",
        "fn_World_soin(bn::fixed(3),bn::fixed(4),true)",
        "int stage_World=0;",
        "stage_World=1;",
        "if(stage_World==1&&(true)){stage_World=0;",
        "wait_World=(bn::fixed(bn::fixed(0.5))*60).round_integer();stage_World=2;\n}\nif(stage_World==2&&(--wait_World<=0)){stage_World=0;",
        "if(stage_World==3&&(event_World_pret)){stage_World=0;",
        "(l_World_debut + v_World_etapes)",
        "using atelier_text",
    ] {
        assert!(cpp.contains(part), "{part}");
    }
    assert!(
        !cpp.contains("depth_World_soin"),
        "seules les fonctions récursives ont une garde"
    );
    let debug = crate::scene::generate(&p, true).unwrap();
    assert!(debug.contains("atelier_debug.trace(\"partie.gbs:41 print etape\","));
    for (src, why) in [
        (
            "func _process(delta):\n    await get_tree().process_frame\n",
            "await dans _process",
        ),
        (
            "func _ready():\n    if true:\n        await get_tree().process_frame\n",
            "await imbriqué",
        ),
        ("func _ready():\n    await $Or.timeout\n", "signal absent"),
        ("func f(a = 1, b):\n    pass\n", "défaut avant un paramètre requis"),
        ("func f(a: bool = 3):\n    pass\n", "défaut d’un autre type"),
        (
            "func f(a, b = 1):\n    pass\nfunc _ready():\n    f()\n",
            "paramètre requis absent",
        ),
        (
            "func f(a = 1):\n    pass\nfunc _ready():\n    f(1, 2)\n",
            "trop d’arguments",
        ),
        ("func f() -> int:\n    return true\n", "annotation de retour"),
        ("func f(n):\n    return f(n - 1)\n", "récursion sans type de retour"),
    ] {
        let src = format!("extends Node2D\n{src}");
        assert!(compile_partie(&mut p, &src).is_err(), "{why}");
    }
    // Une scène préchargée ne peut pas attendre.
    let mut p = with_balle();
    p["script"]["projectile"] = "extends Node2D\nfunc _ready():\n    await get_tree().process_frame\n".into();
    let src = "extends Node2D\nconst B = preload(\"balle\")\n";
    assert!(compile_partie(&mut p, src).unwrap_err().contains("await"));
}
