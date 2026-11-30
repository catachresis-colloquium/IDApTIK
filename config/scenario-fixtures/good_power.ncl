let schema = import "../scenario-schema.ncl" in
let base = import "../ghost_lobby_scenario.ncl" in
let network = import "../../crates/idaptik-core/src/scenario/power/power_test_floor.json" in
let wiring = import "../../crates/idaptik-core/src/scenario/signal/ghost_lobby_wiring.json" in
(base & { power = network, signal = wiring }) | schema.ScenarioDefinition
