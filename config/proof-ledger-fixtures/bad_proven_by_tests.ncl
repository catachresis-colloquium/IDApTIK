# Tests check the cases they run; the word for that is tested-only.
# expect: a check that runs cases is not a proof
let S = import "../proof-ledger-schema.ncl" in
let B = import "base.ncl" in
let row = std.record.update "verifier" "tests" (std.record.remove "sessions" B.proven) in
{ schema_version = "1", policy = B.policy, rows = [row] } | S.Ledger
