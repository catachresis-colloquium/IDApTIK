<!-- SPDX-License-Identifier: CC-BY-SA-4.0 -->
# Recorded cargo-fuzz campaign (#309, child of #296)

Date: 20/12/2026. Base: `main` at `8c843fb`.
Budget per `docs/verification/fuzz-seeded-harness.md`: 10 minutes per
target (`cargo +nightly fuzz run <target> -- -max_total_time=600`).
This receipt records a campaign that was actually built and run; it
claims nothing beyond the measured rows below.

## Toolchain

- rustc 1.103.0-nightly (1e69bab43 2026-12-19)
- cargo 1.103.0-nightly (27b02cce6 2026-12-18)
- cargo-fuzz 0.13.2
- Both targets built release with AddressSanitizer + sanitizer
  coverage (`cargo +nightly fuzz build <target>`; first target build
  9m 47s, second 6.55s on shared dependencies).

## Results

| Target | Window (UTC) | Runs | Time | Exit | Coverage (cov/ft) | Corpus files after | Crash artifacts |
|---|---|---|---|---|---|---|---|
| `package_loader` | 14:10:24–14:20:25 | 2,510,431 | 601 s | 0 | 2,793/2,793 → 8,475/17,036 | 4,678 (from 1 seed) | 0 |
| `envelope_decode` | 14:20:30–14:30:34 | 12,331,136 | 601 s | 0 | 355/477 → 2,204/10,615 | 2,392 (from 4 seeds) | 0 |

Final libFuzzer lines:

- `package_loader`: `#2510431 DONE cov: 8475 ft: 17036 corp: 4680/25Mb exec/s: 4177 rss: 477Mb`; `Done 2510431 runs in 601 second(s)`.
- `envelope_decode`: `#12331136 DONE cov: 2204 ft: 10615 corp: 2414/769Kb exec/s: 20517 rss: 541Mb`; `Done 12331136 runs in 601 second(s)`.

(Corpus file counts on disk differ slightly from libFuzzer's `corp:`
counts, which include in-memory entries; both are recorded as
measured.)

## Triage

- Crashes: none in either target. No artifacts to minimise, no
  regression seeds or regression tests owed from this campaign.
- Oracles held for every executed input: package-loader totality
  (`Ok` or typed error, never panic) and envelope-decode totality
  plus the scheduling invariant on `at`.
- Generated corpus entries were not committed wholesale, per the
  harness convention; only the original named seeds remain in
  `fuzz/corpus/`. The generated corpus is reproducible by rerunning
  the campaign, not preserved.

## Honest limits

- One campaign at the stated budget on one machine; this is the
  recorded run #309 asked for, not a standing CI gate. No workflow
  runs these targets (workflow files need the maintainer).
- Coverage figures are libFuzzer edge/feature counts for the fuzz
  build, not a line-coverage percentage.
- Closing #309 is Jonathan's decision; this receipt is the evidence.
