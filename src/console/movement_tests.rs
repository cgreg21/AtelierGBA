use super::*;
#[test]
fn validate_record() {
    let mut bytes = Vec::new();
    for word in [0x41474237u32, 20, 0x41474237 ^ 20] {
        bytes.extend(word.to_le_bytes())
    }
    assert_eq!(record(&bytes), Some(20));
    bytes[4] = 30;
    assert_eq!(record(&bytes), None);
    assert_eq!(record(&bytes[..8]), None);
}
#[test]
fn watched_values_are_readable() {
    assert_eq!(show_value(1, 0), "oui");
    assert_eq!(show_value(0, 0), "non");
    assert_eq!(show_value(12 * 4096, 1), "12");
    assert_eq!(show_value(-3 * 4096, 1), "-3");
    assert_eq!(show_value(6144, 1), "1.5");
    assert_eq!(show_value(68, 1), "0.02");
    let d = Diagnostics {
        layout: vec![(
            "jardin".into(),
            vec!["World".into(), "Hero".into()],
            vec![("World".into(), "points".into()), ("Hero".into(), "actif".into())],
        )],
        nodes: vec![(0, 0), (40, 56)],
        slots: vec![(12 * 4096, 1), (1, 0)],
        frame: 7,
        ..Default::default()
    };
    assert_eq!(
        d.describe("Hero").unwrap(),
        "jardin · trame 7 · Hero 40, 56 · actif oui"
    );
    assert_eq!(
        d.describe("World").unwrap(),
        "jardin · trame 7 · World 0, 0 · points 12"
    );
}
