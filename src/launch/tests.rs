use super::*;

#[test]
fn estimates() {
    assert_eq!(estimate(5., None), None);
    assert_eq!(estimate(5., Some(0.1)), None);
    assert_eq!(estimate(5., Some(10.)), Some(0.5));
    assert_eq!(estimate(30., Some(10.)), Some(0.97));
    assert_eq!(caption(5., Some(10.)), "50 %   ·   5 s sur environ 10 s");
    assert!(caption(12., Some(10.)).contains("plus long"));
    assert!(caption(3., None).contains("durée inconnue"));
}

#[test]
fn every_target_is_described() {
    for t in [Target::Game, Target::Scene, Target::Debug, Target::Release] {
        assert_eq!(entry(t).target, Some(t));
    }
    let keys: Vec<_> = ENTRIES.iter().map(|e| e.key).collect();
    assert_eq!(keys, ["F5", "F6", "F7", "F8", "F4"]);
}
