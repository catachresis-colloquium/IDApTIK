# The same for the other prover: an Idris2 receipt must say what it proved.
# expect: receipt must name the inputs it proved
let S = import "../proof-ledger-schema.ncl" in
let B = import "base.ncl" in
let row =
  std.record.remove "sessions" B.proven
  |> std.record.update "verifier" "idris2"
  |> std.record.update "receipt" (std.record.remove "inputs" B.receipt)
in
{ schema_version = "1", policy = B.policy, rows = [row] } | S.Ledger
