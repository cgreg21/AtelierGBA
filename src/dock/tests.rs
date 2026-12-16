use super::*;
#[test]
fn relocate_all() {
    let mut state = Layout::default();
    for id in 0..NUM {
        for dest in (0..NUM).map(Some).chain([None]) {
            for side in [Side::Left, Side::Right, Side::Top, Side::Bottom, Side::Tab, Side::Swap] {
                if side == Side::Swap && dest.is_none() {
                    continue;
                }
                state.relocate(id, dest, side);
                let mut seen = [false; NUM];
                assert!(state.tree.valid(&mut seen) && seen.iter().all(|v| *v));
            }
        }
    }
    let bytes = serde_json::to_vec(&state).unwrap();
    let restored: Layout = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(serde_json::to_vec(&restored).unwrap(), bytes);
}
#[test]
fn editing_layout_preserves_every_panel() {
    let layout = Layout::editing();
    let mut seen = [false; NUM];
    assert!(layout.tree.valid(&mut seen) && seen.iter().all(|v| *v));
    let mut restored = Layout::parse(&serde_json::to_vec(&layout).unwrap()).unwrap();
    let (ids, active) = restored.tree.group(GAME).unwrap();
    assert_eq!(*ids, [LOG, ANIM, GAME]);
    assert_eq!(*active, LOG);
    restored.relocate(INSPECT, Some(EDIT), Side::Tab);
    let mut seen = [false; NUM];
    assert!(restored.tree.valid(&mut seen) && seen.iter().all(|v| *v));
}
#[test]
fn grouped_tabs_roundtrip_and_split() {
    let mut layout = Layout::default();
    layout.relocate(PROJECT, Some(GAME), Side::Tab);
    layout.relocate(LOG, Some(PROJECT), Side::Tab);
    layout.tree.select(GAME);
    let mut restored: Layout = serde_json::from_slice(&serde_json::to_vec(&layout).unwrap()).unwrap();
    let (ids, active) = restored.tree.group(GAME).unwrap();
    assert_eq!(*ids, [GAME, PROJECT, LOG]);
    assert_eq!(*active, GAME);
    restored.relocate(GAME, Some(PROJECT), Side::Right);
    assert!(restored.tree.group(GAME).is_none());
    let (ids, active) = restored.tree.group(LOG).unwrap();
    assert_eq!(*ids, [PROJECT, LOG]);
    assert_eq!(*active, PROJECT);
    restored.relocate(LOG, None, Side::Bottom);
    assert!(restored.tree.group(PROJECT).is_none());
}
#[test]
fn reject_incomplete_layout() {
    let mut layout = serde_json::to_value(Layout::default()).unwrap();
    layout["size"].as_array_mut().unwrap().pop();
    assert!(Layout::parse(&serde_json::to_vec(&layout).unwrap()).is_none());
}
#[test]
fn zones() {
    assert_eq!(Side::at(0.5, 0.5), Side::Tab);
    assert_eq!(Side::at(0.1, 0.4), Side::Left);
    assert_eq!(Side::at(0.95, 0.4), Side::Right);
    assert_eq!(Side::at(0.7, 0.92), Side::Bottom);
    assert_eq!(Side::at(0.3, 0.02), Side::Top);
}
