use super::*;
#[test]
fn snapping_and_wrapping() {
    assert_eq!(snap_to(22., 15), 15);
    assert_eq!(snap_to(23., 15), 30);
    assert_eq!(snap_to(-7.4, 1), -7);
    assert_eq!(wrap(270), -90);
    assert_eq!(wrap(-190), 170);
    assert_eq!(wrap(180), -180);
    assert_eq!(ruler_step(1.), 64.);
    assert_eq!(ruler_step(8.), 8.);
}
#[test]
fn guides_live_on_the_root() {
    let mut nodes = scene::empty();
    assert_eq!(guides(&nodes), (vec![], vec![]));
    nodes["World"]["editor_guides"] = serde_json::json!({"x": [16, -40], "y": [80]});
    assert_eq!(guides(&nodes), (vec![16, -40], vec![80]));
}
