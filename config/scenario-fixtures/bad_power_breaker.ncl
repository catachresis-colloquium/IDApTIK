# expect: BreakerFeedMismatch
let schema = import "../scenario-schema.ncl" in
let base = import "../ghost_lobby_scenario.ncl" in
let good = import "../../crates/idaptik-core/src/scenario/power/power_test_floor.json" in
let invalid = good & {
  breakers | force = good.breakers |> std.array.map (fun item =>
    if item.id == (std.array.first good.breakers).id then item & { feed | force = "feed-b" } else item),
} in
(base & { power = invalid }) | schema.ScenarioDefinition
