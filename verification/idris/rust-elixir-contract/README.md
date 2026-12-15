# Rust/Elixir protocol contract (IDApTIK #286, rung 1)

Status: design-stage. This fixes the shared protocol contract in Idris 2
before either side is claimed to conform. It does not prove conformance.

Grounded in `crates/idaptik-net/src/envelope.rs` on main (`38ba2b0`):

- `NET_PROTO = 2`, carried in `net:hello`; control tags `net:hello`,
  `net:digest`, `net:commit`, `net:resync` ride the relay `event`
  pass-through, namespaced so they cannot collide with sim `Event` tags.
- `Hello.compatible_with` compares exactly: proto, seed, difficulty,
  reduced_motion, scenario, supervised, max_ticks. Role is not compared
  (peers hold opposite roles); neither are commands/rejoin/lobby fields.
- `Commit { role, through }` is a per-tick watermark: it must never retreat.
- Envelope `seq` is strictly increasing per seat; the relay
  acknowledges-and-drops duplicates and strips the key (ADR-0005).
  Envelope `at` is the lockstep tick, authored/consumed by clients only.

Model (`ProtocolContract.idr`): distinct seat roles, compat-field equality
as the compatibility relation, version drift incompatible with the current
version, watermark monotonicity, strict seq increase.

Honest caveats: NOT typechecked — authoring environment has no Idris 2 and
no CI workflow typechecks this model yet (workflow files need the
maintainer, #312/#315). Known gaps for later rungs: Burble/Elixir-side
shapes, resync/digest payloads, conformance mechanism (shared fixtures or
contract tests evidenced on both sides). #286 stays open.
