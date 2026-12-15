# Oracle echo state model (IDApTIK #287, rungs 1–2)

Idris 2 lifecycle model for the Oracle reservoir (echo state network,
generic AI layer) with actor mini-models alongside.

Status: design-stage. No Oracle/ESN implementation exists in IDApTIK
yet; miniKanren lives in UMS (see AGENTS.md), and the ESM/evidence-ledger
docs are the neighbouring design material. Rung 1 fixes Oracle states,
permitted transitions and invariants. Rung 2 adds the actor mini-model
lifecycle (`ActorStep`): Acting only from Listening, Suspicious only
from Listening/Acting, Offline terminal, Listening re-entry only from
Dormant/Acting/Suspicious. Conformance mechanism (trace tests against
an implementation) is a later rung, once an implementation exists.

Not yet typechecked: the authoring environment has no Idris 2, and no
CI workflow typechecks this model yet (workflow files need the
maintainer; see #312/#315). No conformance or gameplay claim is made.
