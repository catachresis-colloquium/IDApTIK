//! Slice 2 of #334: the hand-authored embassy + warehouse package loads
//! through the game's own package loader and replays deterministically.
//! Geometry reuses the proven two-storey envelope; rooms/objectives are the
//! mission's (upstairs key note, warehouse bonus, escape to the van).
//! Single-player flippable AI complement is specified in
//! docs/scenarios/embassy-warehouse-mission.md; this test pins only that
//! the package is playable-shaped, not that the AI complement exists yet.

use idaptik_core::package::{load_package, run_package};

const PACKAGE: &str =
    include_str!("../../../fixtures/ums/embassy-warehouse.idaptik-package.json");

#[test]
fn embassy_warehouse_package_loads_and_replays() {
    let loaded = load_package(PACKAGE).expect("the game accepts the embassy package");
    assert_eq!(loaded.package.scenario_id, "embassy-warehouse-slice2");
    let rooms: Vec<&str> = loaded
        .package
        .scenario
        .rooms
        .iter()
        .map(|r| r.id.as_str())
        .collect();
    for room in [
        "embassy-entrance",
        "embassy-archive-office",
        "warehouse-platform",
        "van-exit",
    ] {
        assert!(rooms.contains(&room), "{room} present");
    }
    let result = run_package(loaded).expect("runs");
    assert!(result.replay_equal, "deterministic replay");
    assert!(result.package_guarantees_met, "its guarantees hold");
}
