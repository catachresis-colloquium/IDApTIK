# A Creusot row that names no session cannot be checked against a run.
# expect: a proven Creusot row needs the inputs its receipt proved
let S = import "../proof-ledger-schema.ncl" in
let B = import "base.ncl" in
{ schema_version = "1", policy = B.policy, rows = [(std.record.remove "sessions" B.proven), B.verus] } | S.Ledger
