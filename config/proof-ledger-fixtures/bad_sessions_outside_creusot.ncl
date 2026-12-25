# Calling a Creusot row something else must not take it out of the gate.
# expect: only a creusot or verus row may name proof sessions
let S = import "../proof-ledger-schema.ncl" in
let B = import "base.ncl" in
let row = std.record.update "verifier" "idris2" B.proven in
{ schema_version = "1", policy = B.policy, rows = [row] } | S.Ledger
