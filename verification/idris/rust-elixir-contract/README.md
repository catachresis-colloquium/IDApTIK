# Rust/Elixir protocol contract (IDApTIK #286, rungs 1–2)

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
maintainer, #312/#315). #286 stays open.

## Rung 2 (15/12/2026, main `128a1df`)

Grounded in `envelope.rs` (`Digest`) and `lockstep.rs` (`Resync`,
`PendingCommand`) on main:

- `net:digest { role, fnv1a64 }`: 16-hex-digit FNV-1a of the serialised
  event log, a drift tripwire not an integrity proof. Model: agreement is
  digest equality; mismatch is observable divergence. The orchestrator's
  artifact byte-diff stays authoritative.
- `net:resync` header: surviving seat's role, executed `step` (distinct
  from snapshot tick), `max_steps`, both sample heads (`survivor_next`,
  `your_next`) and both pending lists. Snapshot/event-log/held tokens are
  opaque payload in the model. Invariants: `step <= max_steps`; every
  pending command has `step <= at`; a rejoiner expects resync from the
  other seat, never itself.
- Conformance mechanism chosen: shared golden fixtures — one canonical
  JSON payload per control tag, checked by both sides. Rust already has
  `crates/idaptik-net/tests/protocol_golden.rs`; the Burble/Elixir side
  does not consume these fixtures yet, so conformance is evidenced on
  neither side by this rung. Model-side example values seed the fixtures.

Remaining gaps: Burble/Elixir-side shapes and fixture consumption,
snapshot/event-log payload structure, typecheck lane (maintainer
workflow patch, #312/#315). NOT typechecked, same caveat as rung 1.
