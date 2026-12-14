<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

# Mutation triage (#310 slice)

Child of #296. Issue #310 asks for cargo-mutants on idaptik-core, a
recorded baseline survivor count, and a survivor triage policy: each
survivor is killed, justified as an equivalent mutant, or accepted
as debt with a named owner. No vanity score.

## What this slice does

- `.cargo/mutants.toml` scopes cargo-mutants to
  `crates/idaptik-core/src/**/*.rs` (`examine_globs`), so a run from
  the repository root mutates idaptik-core only.
- `docs/verification/mutation-triage-ledger.tsv` is the triage
  ledger. One tab-separated row per survivor:
  `outcome`, `owner`, `justification`, then the exact
  `mutants.out/missed.txt` line for that mutant.
- `scripts/mutation_triage_check.sh` validates a run against the
  ledger and can fail: it rejects missing evidence, untriaged
  survivors, stale ledger entries that are not in the run,
  duplicate entries, outcomes outside the policy, and rows with an
  empty owner or justification. It reports counts by outcome only —
  no percentage, no headline score. Its `--self-test` mode exercises
  each of those failures plus the zero-survivor pass.

## Survivor triage policy

Every survivor (`missed.txt` line) gets exactly one outcome:

- **kill** — a test is added or strengthened so the mutant is
  caught. The justification names the test. Weakening or deleting
  an existing assertion to make a mutant pass is not a kill.
- **equivalent** — the mutant is semantically indistinguishable
  from the original code. The justification must argue the
  equivalence (for example, an unreachable branch or a value that
  is overwritten before use). "Hard to test" is not equivalence;
  that is accepted debt.
- **accepted-debt** — the gap is real and is being carried. The
  row names an owner and a justification that states what would
  trigger revisiting it (a date, a release, or a named change).

Timeouts (`mutants.out/timeout.txt`) are not survivors and are not
in the ledger, but they are not ignored either: a timeout is
investigated as a possible hang or a too-low timeout before the
run is recorded as a baseline.

Because ledger rows quote the exact `missed.txt` line including
`path:line:col`, entries go stale when code moves. That is
deliberate: `scripts/mutation_triage_check.sh` fails on a stale
entry, so a new baseline run forces re-triage instead of silently
carrying forward a justification written against different code.

## Recording a baseline (intended)

No baseline run has been recorded yet. The survivor count is
unknown — it is not zero, and the empty ledger must not be read as
one. **(intended)** The first recorded run, and each re-baseline,
records in this document: the date, the commit, the
`cargo mutants --version` output, the exact command, and the counts
of caught, missed, unviable and timeout mutants from
`mutants.out/`. Counts only; no score is derived from them.

Suggested run shape, from the repository root:

```sh
cargo mutants --list          # preview the mutant set and scope first
cargo mutants --no-shuffle    # baseline run; exit code 2 means survivors found
scripts/mutation_triage_check.sh mutants.out/missed.txt \
  docs/verification/mutation-triage-ledger.tsv
```

The check is expected to fail after a first run until every
survivor has a ledger row. That failure is the triage queue, not a
reason to trim the mutant scope.

## What this slice does not do (remaining #310 gap)

- No baseline run: cargo-mutants has not been run against
  idaptik-core in this slice, so there is no recorded survivor
  count and the config above is unexercised. The first run may
  surface scope or cost problems (for example, test-suite scope
  per mutant) that this document cannot predict.
- No CI job: nothing here runs in CI. `scripts/mutation_triage_check.sh`
  is run by hand against a recorded run. Whether mutation testing
  becomes a CI gate, a scheduled job, or a per-release manual run
  is a maintainer decision, as is pinning a cargo-mutants version.
- No `#[mutants::skip]` annotations: skipping a function is a
  triage outcome that must be justified in the ledger first, not a
  way to shrink the survivor list before triage.

#310 stays open until a baseline run is recorded above with every
survivor triaged in the ledger, or the issue is re-scoped. This
document claims only the config, ledger and check described above.
