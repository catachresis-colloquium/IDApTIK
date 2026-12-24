# A Creusot receipt that does not say what it proved stays green forever.
# expect: a proven Creusot row needs the inputs its receipt proved
let S = import "../proof-ledger-schema.ncl" in
let B = import "base.ncl" in
let row = std.record.update "receipt" (std.record.remove "inputs" B.receipt) B.proven in
{ schema_version = "1", policy = B.policy, rows = [row, B.verus] } | S.Ledger
