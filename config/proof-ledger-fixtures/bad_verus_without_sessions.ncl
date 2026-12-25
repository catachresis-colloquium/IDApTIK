# Verus passes over a function with no contract, so a row must say which it
# claims.
# expect: a proven verus row needs the sessions it rests on
let S = import "../proof-ledger-schema.ncl" in
let B = import "base.ncl" in
let row = std.record.update "verifier" "verus" (std.record.remove "sessions" B.proven) in
{ schema_version = "1", policy = B.policy, rows = [row] } | S.Ledger
