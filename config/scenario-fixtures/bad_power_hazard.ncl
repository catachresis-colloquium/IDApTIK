# expect: HazardBoundsInverted
let schema = import "../scenario-schema.ncl" in
let base = import "../ghost_lobby_scenario.ncl" in
let good = import "../../crates/idaptik-core/src/scenario/power/power_test_floor.json" in
let invalid = good & {
  hazards | force = good.hazards |> std.array.map (fun item =>
    if item.id == (std.array.first good.hazards).id then item & { x | force = [10, 9] } else item),
} in
(base & { power = invalid }) | schema.ScenarioDefinition
