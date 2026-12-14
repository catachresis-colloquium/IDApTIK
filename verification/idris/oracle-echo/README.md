# Oracle echo state model (IDApTIK #287, rungs 1-2)

Idris 2 lifecycle model for the Oracle reservoir (echo state network,
generic AI layer) with actor mini-models alongside.

- Rung 1 (`OracleEcho.idr`): states, permitted transitions as an
  inductive family, invariants (Live only via Warming washout; Stopped
  terminal; Degraded only from Live; actors act only when Live).
- Rung 2 (`Trace.idr`): executable `step`/`runFrom` trace checker,
  proved sound and complete against the transition relation, with
  golden and invalid traces checked by `Refl`. This is the conformance
  mechanism a future implementation's recorded traces will be checked
  against.

Status: design-stage. No Oracle/ESN implementation exists in IDApTIK
yet, so no implementation conformance is claimed. Typechecked in CI:
`scripts/abi_model_check.sh` step 7 escape-scans and typechecks every
package under `verification/idris/` in the existing abi-model job.
