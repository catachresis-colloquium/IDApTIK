# Electrical infrastructure (ADR-0016), as serialized by PowerNetworkDef.
fun U32 Nullable Pair has_duplicate =>
let one_of = fun choices => std.contract.from_predicate
  (fun value => std.array.elem value choices) in
let Backup = { runtime_ticks | U32, serves | Array String, mode | one_of ["automatic", "manual"] } in
let source = {
  room | Nullable String | optional, node | Nullable String | optional,
  id | String, label | String, kind | one_of ["mains", "genset", "battery"],
  start_on | Bool, startup_ticks | U32, backup | Nullable Backup | optional,
  remote | Bool | optional,
} in
let feed = {
  room | Nullable String | optional, node | Nullable String | optional,
  id | String, label | String, source | String, capacity | U32, breaker | String,
} in
let breaker = {
  room | Nullable String | optional, node | Nullable String | optional,
  id | String, label | String, feed | String, remote | Bool | optional, start_open | Bool | optional,
} in
let load = {
  room | Nullable String | optional, node | Nullable String | optional,
  id | String, label | String, kind | one_of ["door", "camera", "light", "sensor", "fan", "pump", "terminal", "vacuum", "other"],
  feed | String, draw | U32, signal | Nullable String | optional,
  restart | one_of ["fail_safe", "resume", "hold"], start_on | Bool,
  condition | one_of ["intact", "damaged", "disconnected"] | optional,
  restart_ticks | Nullable U32 | optional,
} in
let when = std.contract.from_predicate (fun w =>
  std.is_record w && std.array.length (std.record.fields w) == 1 &&
  std.array.any (fun k => std.record.has_field k w && std.is_string w."%{k}")
    ["load_operating", "signal_active", "signal_locked"]
) in
let interlock = { id | String, label | String, load | String, holds_when | when } in
let hazard = {
  id | String, label | String, feed | String, room | String, x | Pair,
  live | one_of ["feed_energized", "feed_cut"], shock_ticks | U32,
} in
let costs = {
  cut_busy_ticks | U32, cut_noise | Number, route_bandwidth | U32, route_busy_ticks | U32,
  isolate_bandwidth | U32, isolate_busy_ticks | U32, source_bandwidth | U32,
  source_busy_ticks | U32, command_bandwidth | U32, command_busy_ticks | U32,
} in
let shape = {
  format | one_of ["idaptik-power/1"], name | String, network_id | String,
  sources | Array source, feeds | Array feed, breakers | Array breaker, loads | Array load,
  interlocks | Array interlock | optional, hazards | Array hazard | optional,
  tuning | { infiltrator | costs, hacker | costs, restart_ticks | U32, trip_ticks | U32 } | optional,
} in
let references = std.contract.from_validator (fun p =>
  let ids = fun xs => std.array.map (fun x => x.id) xs in
  let interlocks = std.record.get_or "interlocks" [] p in
  let hazards = std.record.get_or "hazards" [] p in
  let has_feed = fun id => std.array.elem id (ids p.feeds) in
  let has_load = fun id => std.array.elem id (ids p.loads) in
  let backup_of = fun s => std.record.get_or "backup" null s in
  if std.array.length p.sources == 0 || std.array.length p.feeds == 0 then 'Error {message = "EmptyNetwork"}
  else if has_duplicate (ids (p.sources @ p.feeds @ p.loads @ p.breakers @ hazards @ interlocks)) then 'Error {message = "DuplicateId"}
  else if !(p.feeds |> std.array.all (fun f => p.sources |> std.array.any (fun s => s.id == f.source && backup_of s == null))) then 'Error {message = "FeedSourceMissing or BackupDrivesFeed"}
  else if !(p.feeds |> std.array.all (fun f => p.breakers |> std.array.any (fun b => b.id == f.breaker && b.feed == f.id))) ||
          !(p.breakers |> std.array.all (fun b => p.feeds |> std.array.any (fun f => f.breaker == b.id && f.id == b.feed))) then 'Error {message = "BreakerFeedMismatch"}
  else if !(p.loads |> std.array.all (fun l => has_feed l.feed)) then 'Error {message = "LoadFeedMissing"}
  else if !(interlocks |> std.array.all (fun i => has_load i.load)) then 'Error {message = "InterlockLoadMissing"}
  else if !(interlocks |> std.array.all (fun i =>
    let other = std.record.get_or "load_operating" null i.holds_when in
    other == null || (has_load other && other != i.load))) then 'Error {message = "Invalid interlock dependency"}
  else if !(hazards |> std.array.all (fun h => has_feed h.feed && h.shock_ticks > 0)) then 'Error {message = "Invalid hazard feed or duration"}
  else if !(hazards |> std.array.all (fun h => std.array.first h.x < std.array.last h.x)) then 'Error {message = "HazardBoundsInverted"}
  else if !(p.sources |> std.array.all (fun s =>
    let b = backup_of s in b == null ||
      (b.runtime_ticks > 0 && std.array.length b.serves > 0 && std.array.all has_load b.serves))) then 'Error {message = "Invalid backup runtime or loads"}
  else 'Ok
) in
std.contract.Sequence [shape, references]
