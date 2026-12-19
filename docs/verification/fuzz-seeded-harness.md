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

## Coverage-guided targets (cargo-fuzz)

The `fuzz/` crate (deliberately outside the root workspace: nightly +
libFuzzer must not leak into the stable gates) carries the coverage-guided
counterparts, same oracles:

| Target | Entry point | Corpus seeds |
|---|---|---|
| `package_loader` | `fuzz/fuzz_targets/package_loader.rs` | `fuzz/corpus/package_loader/seed-two-storey.json` (the valid fixture) |
| `envelope_decode` | `fuzz/fuzz_targets/envelope_decode.rs` | `fuzz/corpus/envelope_decode/seed-*.json` (Jump / SetButton / Pivot / ForceCrisis, relay-shaped) |

Run budget: **10 minutes per target per campaign**
(`cargo +nightly fuzz run <target> -- -max_total_time=600`), weekly or
before a release, whichever is sooner; a shorter smoke run is a smoke run,
not the budget. Findings triage: a crash artifact is minimised
(`cargo +nightly fuzz tmin <target> <artifact>`), the minimised input is
committed as a named corpus seed, and the bug gets a regression test in the
seeded harness or the owning crate before the fix merges. Corpus entries
libFuzzer generates during a run are not committed wholesale — only
minimised, named seeds.

## Remaining #309 gap (honest state)

- The cargo-fuzz targets exist but have **not yet been built or run**:
  that needs a nightly toolchain with cargo-fuzz, which the authoring
  environment for this slice did not have, and no CI workflow runs them
  (workflow files need the maintainer — the Muse GitHub App gets 403 on
  `.github/workflows/*`, as with #312/#315). Until a recorded campaign
  runs, no fuzz gate is claimed beyond the seeded harness above.
- Dependabot's cargo ecosystem now covers `/fuzz` as well as `/`
  (weekly, capped at two open pull requests, guarded by
  `tests/ci_security_config_test.sh`), so `fuzz/Cargo.toml`
  (libfuzzer-sys) pins are observed. That is configuration only:
  no Dependabot run receipt and no fuzz campaign are claimed here.

#309 stays open until a recorded cargo-fuzz campaign (build + budget run +
triage of anything found) is evidenced, or the issue is re-scoped. This
document claims the seeded harness as a running gate and the cargo-fuzz
targets as present-but-unrun.
