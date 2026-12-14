# Seeded fuzz harness (#309 slice)

Child of #296. Issue #309 asks for cargo-fuzz targets for the package
loader and envelope decode, with corpus seeding and a stated run budget:
"targets build and run, findings triaged, no gate claimed that does not
run."

## What this slice does

Two deterministic mutation-fuzz tests that run in the existing CI gates
with no new dependency and no nightly toolchain:

| Target | Harness | Corpus seed | Budget per run |
|---|---|---|---|
| Package loader (`load_package`) | `crates/idaptik-core/tests/package_loader_fuzz.rs` | `fixtures/ums/two-storey.idaptik-package.json` (valid, loads) | 1,000 mutants |
| Envelope decode (`decode_command`) | `crates/idaptik-net/tests/envelope_decode_fuzz.rs` | `encode_command` output for Jump / SetButton / Pivot / ForceCrisis, `seq` stripped as the relay delivers | 4,000 mutants |

Mutator: xorshift64*, fixed seeds recorded in each file, stacked byte
flip / truncation / chunk duplication / chunk deletion. Same seed, same
mutants, every run: a failure replays exactly.

Oracles:

- Totality: every mutant returns `Ok` or a typed error, never a panic.
- Corpus seeds still accepted; empty/truncated/non-JSON packages and
  missing-`at`/unknown-`cmd`/negative-`at` envelopes refused (negative
  controls, so the harness can tell acceptance from refusal).
- Envelope scheduling invariant: a decoded command's `at` is the
  payload's own unsigned `at`, never a guessed default.

## What this slice does not do (remaining #309 gap)

- No coverage-guided fuzzing: no libFuzzer/cargo-fuzz target, no corpus
  directory that grows from findings, no coverage feedback. A mutant that
  only a coverage-guided search would find is still unfound.
- No wall-clock campaign budget (e.g. nightly 10-minute runs); the budget
  above is per-CI-run case counts.
- Findings triage is therefore: any panic or invariant break fails the
  ordinary test gate with the fixed seed needed to replay it. There is no
  separate findings queue yet.

#309 stays open until the cargo-fuzz targets exist or the issue is
re-scoped to accept this harness as the gate. This document claims only
the seeded harness above.
