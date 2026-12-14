# Oracle echo state model (IDApTIK #287, rung 1)

Idris 2 lifecycle model for the Oracle reservoir (echo state network,
generic AI layer) with actor mini-models alongside.

Status: design-stage. No Oracle/ESN implementation exists in IDApTIK
yet; miniKanren lives in UMS (see AGENTS.md), and the ESM/evidence-ledger
docs are the neighbouring design material. This rung fixes states,
permitted transitions and invariants only. Conformance mechanism
(trace tests against an implementation) is a later rung, once an
implementation exists. Not yet typechecked in CI.
