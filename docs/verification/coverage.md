# Coverage collection and floor (#312 slice)

Child of #296. Issue #312 asks for a coverage-collect workflow plus a
floor, "no vanity percentage", with acceptance: "coverage collected,
floor enforced by a check that can fail."

## What this slice does

- `scripts/coverage_floor_check.sh` is the enforcement check. It reads a
  `cargo llvm-cov --json --summary-only` summary and a floor file
  containing one number (minimum line-coverage percent), and exits
  non-zero if the summary is missing or unparsable, if no floor has been
  recorded, or if measured line coverage is below the floor. It never
  passes on absent evidence.
- This document states the baseline protocol that produces the floor, so
  the floor is an observed value, not a guessed target.

## What this slice does not do (remaining #312 gaps)

1. **No baseline yet.** No coverage run has been recorded, so there is
   deliberately no floor file in the repository and no coverage
   percentage is claimed here. Until a baseline is recorded under the
   protocol below, the check fails closed by design.
2. **No workflow.** Workflow files under `.github/workflows/*` cannot be
   written by the Muse GitHub App (403); a maintainer must apply the
   coverage-collect workflow that runs the collection command below and
   then this check. #312 stays open until that workflow runs and the
   floor check is wired into it.

## Baseline protocol

Pinned tool for the baseline (record any deviation in the receipt):

```sh
cargo install --locked cargo-llvm-cov
cargo llvm-cov --version
cargo llvm-cov --workspace --json --summary-only --output-path coverage-summary.json
```

Run from the repository root on a clean checkout. The receipt appended
to this file for the baseline records:

- date, commit SHA measured, cargo-llvm-cov and Rust toolchain versions;
- the exact command, including any flags beyond the one above and any
  packages excluded, with the reason for each exclusion;
- line, function and region counts covered/total from the summary —
  counts first, percentages derived, not a headline vanity figure;
- wall-clock duration, so the workflow's cost is known before it is
  made a required check.

The floor file (`docs/verification/coverage-floor.txt`, one number) is
then set at or marginally below the observed line percentage — the
margin, if any, stated in the receipt — and only ever raised from a
later observed run, never lowered to make a red check green. Lowering
the floor is a reviewed decision recorded here with its reason, not a
fix for a failing run.

## Maintainer workflow patch (to apply)

The workflow a maintainer applies should, on the same triggers as the
existing Rust checks: install the pinned cargo-llvm-cov, run the
collection command above, upload `coverage-summary.json` as an artefact,
and run:

```sh
sh scripts/coverage_floor_check.sh coverage-summary.json docs/verification/coverage-floor.txt
```

It becomes a required check only after it has run green on main with a
recorded floor, mirroring the #315 rule for `proven / verdict`.

## Coverage denominator (recorded 2026-12-15)

Recorded against main `012c8ab` so the eventual baseline percentage
has a stated denominator before any number exists. This section
records scope only: still no baseline, no floor file and no coverage
percentage claimed.

- **In scope: 11 workspace members** (root `Cargo.toml` `members`),
  measured by the `--workspace` command above:
  `idaptik-kernel`, `idaptik-brand`, `idaptik-proof-ledger`,
  `idaptik-core`, `idaptik-ffi`, `idaptik-tui`, `idaptik-net`,
  `idaptik-evil-weevil`, `idaptik-persist`, `idaptik-bevy`,
  `idaptik-weevil`.
- **Categories:** lines, functions and regions, counts covered/total
  per member and for the workspace total. File-level counts come
  from the baseline summary itself; they are not estimated here.
- **No workspace member is pre-excluded.** If a baseline run omits a
  member (for example a frontend that cannot build in the collection
  environment), the receipt names the member, gives the reason, and
  restates the denominator as N of 11 — the omitted member is never
  silently dropped from the fraction.
- **Outside this denominator, named rather than hidden:**
  `fuzz/` (separate cargo-fuzz crate outside the root workspace,
  #309 — its targets are evidence under fuzz, not coverage);
  `vendor/bevy_winit` (patched third-party crate, `[patch.crates-io]`
  in root `Cargo.toml`); and all non-Rust surfaces (Idris 2 models,
  Zig adapter, Elixir/Burble side, docs and fixtures), which
  `cargo llvm-cov` does not measure and which carry their own
  evidence lanes under #296.
- **Denominator drift:** adding or removing a workspace member
  changes the denominator. The baseline receipt records the member
  list it measured; a later floor comparison against a different
  member list must restate both denominators before claiming the
  floor still holds.
