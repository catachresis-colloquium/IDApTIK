<!-- SPDX-License-Identifier: CC-BY-SA-4.0 -->
# CI receipt — 17/12/2026 (PR #388 head)

Refs #296 (negative controls for every gate), next step 1 in
`docs/verification/negative-controls.md`: link CI run receipts for the
evidenced fixtures, partial rows first. This file is that receipt for
one dated head; it does not tick the #296 box, move any inventory row,
or claim a gate green that reported failure.

- Head: PR #388 `9fec69bc470c9457a436fd5c9396432be1c4a73b`
  (`feat/296-inventory-rows-merged-suites-3`, docs-only inventory update)
- Base: `main` `9543f212828569807bc7702e3d38c332c4a0e01c`
- Read: 17/12/2026, check runs as reported for that head
- Denominator: 29 check runs = 19 success / 8 failure / 2 neutral.
  That matches the negative-controls inventory denominator
  (29 gates = 23 evidenced-fixture + 6 external, PR #388 recount):
  of the 23 evidenced gates, 15 reported success and 8 failure;
  of the 6 external app-owned checks, 4 reported success and
  2 neutral (both Mergify). No check was still running at read.

## What this receipt does and does not evidence

- A success below is a dated CI run receipt for that gate on this
  head — for example `supply-chain (cargo-deny)`,
  `session-loopback`, `weevil-adapter`, `runtime-smoke`,
  `config-scenario-check`, `machine-readable`, `scan / gitleaks`,
  `vendor-parity`, `actions.lock`, `Creusot ledgers`,
  `Shared gate lock closure`, both `analyze` legs, and the Creusot
  theatre/detect shared-kernel legs each ran and reported success
  in CI on this head, which is stronger than the local-only receipts
  recorded for several of them in the inventory.
- It is not, by itself, a negative-control execution receipt: the
  deliberately bad fixture for a gate is evidenced only where the
  lane actually runs that control. In particular
  `fixtures-and-must` reported failure on this head, so the offline
  fixture suites are not evidenced green in CI by this receipt.
- The 8 failures are named, not hidden: `abi-model (Idris2 gate)`; `bevy-frontend (tests + clippy)`; `Creusot proof`; `fixtures-and-must (shell suites + Mustfile probes)`; `fmt (rustfmt --check)`; `Shared kernel proof / Creusot proofs (cargo creusot prove)`; `Shared kernel proof / Creusot verdict`; `test-ghost (core/tui/ffi + clippy + fmt)`.
  PR #388 changes only the inventory document, so these failures
  are recorded here as the state of the gates on this head, not
  attributed to that document; fixing them at the cause, or a
  maintainer workflow patch for CI wiring, remains separate work.
  No bypass, no test weakening, no red merge is proposed here.
- First real-tool receipts still owed after this receipt: rustfmt
  (`fmt` reported failure, so no green rustfmt receipt yet) and
  clippy (inside the failing `bevy-frontend` / `test-ghost` legs).
  `supply-chain (cargo-deny)` reporting success is a real
  cargo-deny CI receipt for the gate; the banned-crate negative
  control itself is still not CI-wired.

## Check runs (29)

| Gate | Conclusion | Run |
|---|---|---|
| abi-model (Idris2 gate) | failure | https://github.com/catachresis-colloquium/IDApTIK/actions/runs/50154444715/job/154660475808 |
| actions.lock is in sync with the workflow YAML | success | https://github.com/catachresis-colloquium/IDApTIK/actions/runs/50154444898/job/154660476092 |
| analyze (actions, none) | success | https://github.com/catachresis-colloquium/IDApTIK/actions/runs/50154445140/job/154660475529 |
| analyze (rust, none) | success | https://github.com/catachresis-colloquium/IDApTIK/actions/runs/50154445140/job/154660476307 |
| bevy-frontend (tests + clippy) | failure | https://github.com/catachresis-colloquium/IDApTIK/actions/runs/50154444715/job/154660475863 |
| CodeQL | success | https://github.com/catachresis-colloquium/IDApTIK/runs/154660815714 |
| config-scenario-check (Nickel negative fixtures + round-trip) | success | https://github.com/catachresis-colloquium/IDApTIK/actions/runs/50154444715/job/154660475882 |
| Creusot ledgers | success | https://github.com/catachresis-colloquium/IDApTIK/actions/runs/50154444852/job/154660476369 |
| Creusot proof | failure | https://github.com/catachresis-colloquium/IDApTIK/actions/runs/50154444852/job/154660475800 |
| fixtures-and-must (shell suites + Mustfile probes) | failure | https://github.com/catachresis-colloquium/IDApTIK/actions/runs/50154444715/job/154660476032 |
| fmt (rustfmt --check) | failure | https://github.com/catachresis-colloquium/IDApTIK/actions/runs/50154444715/job/154660476125 |
| GitGuardian Security Checks | success | https://github.com/catachresis-colloquium/IDApTIK/runs/154660463087 |
| machine-readable (DEED, K9, Nickel, coordination) | success | https://github.com/catachresis-colloquium/IDApTIK/actions/runs/50154444715/job/154660475900 |
| Mergify Merge Protections | neutral | https://github.com/catachresis-colloquium/IDApTIK/runs/154660457942 |
| Mergify Merge Queue | neutral | https://github.com/catachresis-colloquium/IDApTIK/runs/154660464432 |
| runtime-smoke (real TUI boots, paints, quits) | success | https://github.com/catachresis-colloquium/IDApTIK/actions/runs/50154444715/job/154660475843 |
| scan / gitleaks | success | https://github.com/catachresis-colloquium/IDApTIK/actions/runs/50154444791/job/154660475946 |
| session-loopback (Burble relay + two-seat determinism gate) | success | https://github.com/catachresis-colloquium/IDApTIK/actions/runs/50154444715/job/154660475624 |
| Shared gate lock closure | success | https://github.com/catachresis-colloquium/IDApTIK/actions/runs/50154445736/job/154660477403 |
| Shared kernel proof / Creusot proofs (cargo creusot prove) | failure | https://github.com/catachresis-colloquium/IDApTIK/actions/runs/50154445736/job/154660821810 |
| Shared kernel proof / Creusot theatre gate | success | https://github.com/catachresis-colloquium/IDApTIK/actions/runs/50154445736/job/154660601741 |
| Shared kernel proof / Creusot verdict | failure | https://github.com/catachresis-colloquium/IDApTIK/actions/runs/50154445736/job/154662523961 |
| Shared kernel proof / Detect Creusot obligations | success | https://github.com/catachresis-colloquium/IDApTIK/actions/runs/50154445736/job/154660478189 |
| SonarCloud Code Analysis | success | https://github.com/catachresis-colloquium/IDApTIK/runs/154660989063 |
| Summary | success | https://github.com/catachresis-colloquium/IDApTIK/runs/154660857817 |
| supply-chain (cargo-deny) | success | https://github.com/catachresis-colloquium/IDApTIK/actions/runs/50154444715/job/154660475251 |
| test-ghost (core/tui/ffi + clippy + fmt) | failure | https://github.com/catachresis-colloquium/IDApTIK/actions/runs/50154444715/job/154660475721 |
| vendor-parity (bevy_winit patch gate) | success | https://github.com/catachresis-colloquium/IDApTIK/actions/runs/50154444715/job/154660475628 |
| weevil-adapter (kernel at pinned rev + idaptik-weevil tests/clippy/fmt) | success | https://github.com/catachresis-colloquium/IDApTIK/actions/runs/50154444715/job/154660475838 |

## Next steps in order

1. Jonathan merge decision on PR #388 and on the PR carrying this
   receipt (no Joshua review until after 16/01/2027, and then only
   if Jonathan decides).
2. Fix the 8 failing gates at the cause, or maintainer workflow
   patch for CI wiring of the offline suites; then re-read the
   denominator on the new head and record a fresh receipt — do
   not edit this dated receipt to agree with a later state.
3. Link this receipt from the inventory rows once PR #388 has
   merged, so the two changes do not conflict on the same file.
