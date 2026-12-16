use super::*;

#[test]
fn template_has_no_placeholder_left() {
    let toml = TEMPLATE_TOML.replace("{name}", "essai").replace("{sdk}", "/x");
    let lib = TEMPLATE_LIB.replace("{name}", "essai");
    assert!(!toml.contains("{name}") && !toml.contains("{sdk}"));
    assert!(!lib.contains("{name}"));
    assert!(lib.contains("const ID: &'static str = \"essai\""));
}

#[test]
fn invalid_names_are_refused() {
    for name in ["", "Majuscule", "1chiffre", "a b", "../evasion"] {
        assert!(create(name).is_err(), "{name}");
    }
}

#[test]
fn non_plugin_library_is_refused() {
    match unsafe { open_library(Path::new("/chemin/absent.so")) } {
        Ok(_) => panic!("une bibliothèque absente ne doit pas se charger"),
        Err(err) => assert!(!err.is_empty()),
    }
}
