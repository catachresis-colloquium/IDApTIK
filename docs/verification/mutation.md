# Mutation testing (#310 slice)

Child of #296. Issue #310 asks to run cargo-mutants on idaptik-core and
state a survivor triage policy: "baseline survivor count recorded,
policy written, no vanity score."

## What this slice does

- `.cargo/mutants.toml` scopes cargo-mutants to
  `crates/idaptik-core/src/**/*.rs` and nothing else. Timeout and job
  settings stay at the tool defaults until an observed baseline test
  time justifies tuning them; a guessed timeout multiplier produces
  false timeouts, not evidence.
- This document states the triage policy and the exact baseline
  recording protocol below, so the first run produces a receipt that
  later runs can be compared against.

## What this slice does not do (remaining #310 gap)

No baseline has been run yet, so there is no survivor count to record
and no mutation score of any kind is claimed here. #310 stays open
until a baseline run is recorded under the protocol below and every
survivor in it has a triage outcome. There is also no CI job: whether
mutation runs are one-off, scheduled, or diff-scoped in CI is decided
from the baseline's cost, not before it is measured.

## Baseline run protocol

Pinned tool version for the baseline (record any deviation in the
receipt):

```sh
cargo install --locked --version 27.1.0 cargo-mutants
cargo mutants --version
cargo mutants -p idaptik-core
```

Run from the repository root on a clean checkout. The receipt appended
to this file for each baseline run records:

- date, commit SHA mutated, cargo-mutants version, Rust toolchain
  version;
- the exact command, including any flags beyond the one above;
- counts from `mutants.out`: mutants tested, caught, missed
  (survivors), unviable, timeouts — counts, not a headline percentage;
- wall-clock duration of the run, so the CI question above can be
  decided from a measured cost;
- a triage table with one row per survivor (below).

`mutants.out` itself is a run artefact and is not committed; the
receipt in this file is the record.

## Survivor triage policy

Every surviving mutant gets exactly one outcome, recorded in the
baseline receipt's triage table with the mutant's file, line and
description as cargo-mutants reports them:

1. **Kill** — add or strengthen a test that fails under the mutant.
   The killing test is named in the table. A test that only asserts
   what the mutant also satisfies does not count as a kill.
2. **Equivalent** — the mutant cannot change observable behaviour.
   The table states why, in terms of the code, not "looks fine".
   Equivalent mutants may then be excluded in `.cargo/mutants.toml`
   (`exclude_re`) with the justification repeated in a comment there,
   so the exclusion is auditable without this file.
3. **Accepted debt** — a real gap that is not being fixed now. The
   table names an owner and the issue tracking it. Unowned debt is
   not an outcome; it is an untriaged survivor.

Timeouts are triaged separately: a timeout is either a mutant that
genuinely hangs (a finding, treated as caught only if a test would
also hang on the real bug) or a too-tight timeout (tune
`timeout_multiplier`/`minimum_test_timeout` in `.cargo/mutants.toml`
from the observed baseline time and re-run). Unviable mutants
(compile failures) need no triage but their count is recorded, since
a rising unviable count means the mutation operators no longer fit
the code.

No vanity score: later runs are compared survivor-by-survivor against
the recorded baseline, not by a single kill percentage. A new survivor
in changed code is a finding even if the overall percentage improves.
