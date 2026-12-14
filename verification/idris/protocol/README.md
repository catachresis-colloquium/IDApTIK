# Rust/Elixir protocol contract (IDApTIK #286, rung 1)

Inventory of the boundary as it exists, and the Idris 2 contract over it.

| Piece | Rust consumer | Burble (Elixir) side |
|---|---|---|
| Handshake | `net:hello`, `NET_PROTO = 2`, `Hello::compatible_with` (`crates/idaptik-net/src/envelope.rs`) | `game:` lane / private-session admission; roster + epoch issued by Burble |
| Command envelope | `seq` strictly increasing per seat (relay ack-drops duplicates, strips `seq`), `at` lockstep tick (relay-transparent) | journal writer sequence + durable receipt (0.8 profile) |
| Seat ownership | `seat_for` exhaustive routing table | relay `command_roles()` enforcement; journal sender check in `phoenix.rs` |
| Watermark | `net:commit` through-tick, monotonic per seat | ordered transport makes arrival prove completeness |
| Cross-check | `net:digest` FNV-1a of event log | pass-through event lane |
| Resync | `net:resync` snapshot hand-off, `rejoin` hello flag | replay from delivered cursor; recovered journal re-admission (#211) |
| Session identity | (session_id, epoch); foreign epoch refused | epoch issued per roster revision |

Contract: `Protocol.idr` — version gate (accepted ⇒ proto = 2), hello
compatibility, seat ownership (wrong-seat sends uninhabited), seq
strictly-after relation (duplicates uninhabited), session/epoch
identity, watermark monotonicity, golden fixtures.

Conformance evidence: Rust golden tests
(`crates/idaptik-net/tests/protocol_golden.rs`) pin the model's values;
typecheck + escape scan run in the existing abi-model CI job
(`scripts/abi_model_check.sh` step 7). Elixir conformance is Burble's
own gate plus the two-seat loopback/private-session checks — recorded
here as a gap this repo cannot close alone, not duplicated. The model
does not prove either implementation conforms.
