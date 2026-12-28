# Negative controls for gates (#296)

Refs #296, section 1: "Negative controls for every gate (a deliberately
failing fixture proves the gate can go red)."

A gate that has never been seen to fail on a known-bad input is not evidence;
it may be passing because it stopped looking. This file is the inventory that
maps each gate to its negative control, or records honestly that none is yet
evidenced. It does not tick the #296 box: the box ticks only when every gate
in the denominator below has a recorded control with a receipt.

## Denominator

The denominator is the set of check runs reporting on a pull request against
`main`, enumerated dated, never from memory. First enumeration:
15/12/2026, PR #343 head `c502bc9` against main `012c8ab` — 29 check runs:
21 success, 6 failure, 2 neutral. The 6 failures are the known main-red set
(Creusot proof, Shared kernel proof / Creusot proofs, Shared kernel proof /
Creusot verdict, abi-model, fixtures-and-must, test-ghost); a red gate is not
itself a negative control, because nobody chose that input to be bad.

Re-enumerate when checks are added, renamed, or removed; a renamed gate is a
new denominator entry until its control is re-evidenced under the new name.
External app checks (CodeQL, SonarCloud, GitGuardian, Mergify) are listed for
completeness but their controls belong to the app, not this repo; mark them
`external`, do not claim them.

## Inventory at 15/12/2026

Status meanings: `evidenced` = control exists in repo and is named below;
`claimed-unverified` = a document asserts a control but no run receipt is
linked here yet; `none-recorded` = no control found in this pass — that is a
gap to close, not proof none exists.

| Gate (check run name) | Negative control | Status |
|---|---|---|
| config-scenario-check (Nickel negative fixtures + round-trip) | Negative fixtures named in the check itself; `negative fixtures` also referenced in `.github/workflows/ci.yml`; plus `tests/config_scenario_gate_negative_control_test.sh` (merged PR #378): fail-closed structural checker over the ci.yml job legs and justfile recipes (good exports, round-trip, bad-fixture refusals, missing-nickel hard failure); declared denominator/wiring only — no nickel/cargo run by this control | evidenced (fixture), partial — local receipt 17/12/2026: 17 checks, 0 failures, always-pass mutant caught (16 failures, exit 1, local only); CI receipt to link |
| runtime-smoke (real TUI boots, paints, quits) | Stub apps that each break one of the four checks and must be rejected with the matching verdict (`justfile` smoke recipe; `crates/idaptik-tui/tests/runtime_smoke.rs`); plus `tests/runtime_smoke_gate_negative_control_test.sh` (merged PR #379): fail-closed structural checker over the ci.yml job, justfile smoke wiring and the `runtime_smoke.rs` denominator (real-TUI test, good-stub positive, five `rejects_*` controls); declared denominator/wiring only — no TUI boot/cargo run by this control | evidenced (fixture), partial — local receipt 17/12/2026: 17 checks, 0 failures, always-pass mutant caught (16 failures, exit 1, local only); CI receipt to link |
| weevil-adapter (kernel at pinned rev + idaptik-weevil tests/clippy/fmt) | `firing_*` tests: one exact edit per case (widened field, reorder, signedness, dropped field, missing struct, array member, wrong/missing define), check must fail for that reason (`docs/dev-notes/weevil-integration.md`); plus `tests/weevil_adapter_negative_control_test.sh` (merged PR #375): fail-closed structural checker over the ci.yml job + `scripts/weevil_kernel.sh` (full-SHA kernel pin, Zig version/SHA-256 pins, https-only download, ABI mirror, crate test/clippy `-D warnings`/fmt, no swallowing); declared denominator/wiring only — no evil-weevil fetch, kernel build or `firing_*` run by this control | evidenced (fixture), partial — local receipt 16/12/2026: 15 checks, 0 failures, always-pass mutant caught (14 failures, exit 1, local only); CI receipt to link |
| abi-model (Idris2 gate) | Smoke comparator negative control first: a wrong renderer must be rejected (`crates/idaptik-ffi/abi/smoke/Main.idr`) — covers the comparator, not the whole gate; plus `tests/abi_model_negative_control_test.sh` (merged PR #374): fail-closed structural checker over the abi-model ci.yml job + `scripts/abi_model_check.sh` (escape scan, fail-closed toolchain, clean-build `--total`, smoke comparator, header/format parity, proof mutants, Chez 10.4.1 and Idris2 0.8.0 pinned by commit and SHA-256, no swallowing); declared denominator/wiring only — no Idris2 run by this control | evidenced (fixture), partial — local receipt 16/12/2026: 15 checks, 0 failures, always-pass mutant caught (14 failures, exit 1, local only); CI receipt to link |
| bevy-frontend (tests + clippy) | `tests/test_legs_negative_control_test.sh` (`just test-legs-test`, merged PR #370 `6e229bc`): structural fail-closed checker over `ci.yml` + justfile for the bevy test/clippy legs (exact check names, `-D warnings`, exit propagation, no `continue-on-error`/`|| true`), 11 mutants refused by name; plus `tests/clippy_negative_control_test.sh` (`just clippy-test`, merged PR #365 `e76d4e4`) for the clippy leg itself — harness simulated only, first real clippy receipt owed; declared denominator/wiring only, no cargo run | evidenced (fixture), partial — local receipt 16/12/2026: 12 checks, 0 failures, always-pass mutant caught (11 failures, exit 1, local only); clippy leg claimed-unverified (simulated); CI receipt to link |
| Creusot ledgers | `scripts/creusot_ledger_check.sh --self-test`: positive controls plus mutants (unledgered `#[trusted]`, orphan row, deleted row, zero denominator, stripped contract, cfg-out impl forms, unclassified/orphan classification rows), run in CI before the gate itself (`.github/workflows/creusot-proof.yml`); plus `tests/creusot_ledgers_gate_negative_control_test.sh` (merged PR #384): fail-closed structural checker over the ledgers job block, script guards (bidirectional compare, zero-denominator/empty-extractor/disagreement refusals) and self-test denominator (12 probes); declared denominator/wiring only — no ledger checker run against the real tree by this control | evidenced (fixture), partial — local receipt 17/12/2026: 17 checks, 0 failures, always-pass mutant caught (16 failures, exit 1, local only); CI receipt to link |
| Creusot proof | Planted anti-stall mutant plus contrast mutants in `.github/workflows/creusot-proof.yml`: each must translate cleanly, then fail the proof (not the build) on the named contract; a mutant that proves, or fails for the wrong reason, fails the gate. The gate being red on main is separate and is not itself the control; plus `tests/creusot_proof_gate_negative_control_test.sh` (merged PR #385): fail-closed structural checker over the proof job (Creusot full-SHA pin + fetched-ref verification, four provers, translate/prove leg counts, non-zero proved-file denominator, proved sessions compared with the proof ledger, trace/luminance/meets mutants, restored-tree positive control); declared denominator/wiring only — no Creusot build/translation/proof run by this control. Whether the ledger's `proven` rows are about this tree is held by `cargo test -p idaptik-proof-ledger`, whose planted faults include the #285 bump (crate ahead of toolchain) and one edit per proof input, for Creusot and Idris2 alike | evidenced (fixture), partial — local receipt 17/12/2026: 17 checks, 0 failures, always-pass mutant caught (16 failures, exit 1, local only); CI receipt to link |
| Shared gate lock closure | Pinned standards regression corpus `scripts/tests/check-reusable-closure-test.sh` (metadatastician/standards `d3e4b485a2af90c92a8e18af0888cd19cb132cd9`) run in the `lock-closure` job before the checker itself (`.github/workflows/creusot-shared-canary.yml`, step "Closure checker controls and the reviewed caller graph"): paired shapes that must pass plus failures that must be caught (e.g. a depth-2 ref recorded nowhere, dropped closure); plus `tests/shared_lock_closure_gate_negative_control_test.sh` (merged PR #386, main `acee412`): fail-closed structural checker over the lock-closure job (exact check name, exact event-SHA checkout, canonical standards checker full-SHA pin + fetched-revision verification, regression corpus before checker, no `uses:`/swallowing); declared denominator/wiring only — no standards fetch/corpus/checker run by this control | evidenced (fixture), partial — local receipt 17/12/2026: 17 checks, 0 failures, always-pass mutant caught (16 failures, exit 1, local only); CI receipt to link |
| Shared kernel proof / Creusot proofs (cargo creusot prove) | `tests/creusot_prove_negative_control_test.sh` (`just creusot-prove-test`, merged PR #371 `edf68e3`): fetches real `check.sh` at canary-pinned SHA `47616cb5`, prove phase over throwaway caller trees with stub cargo — bad provers, zero denominator, missing cargo-creusot, scope-narrowing `PROVE_ARGS`, no obligations and missing/malformed `why3find.json` refused status 2, caller failure status 1, paired positives pass; gate refusal logic covered, real Creusot/kernel proof not covered; not yet CI-wired | evidenced (fixture), partial — local unstubbed receipt 16/12/2026: 14 checks, 0 failures, always-pass mutant caught (12 failures, exit 1, local only); CI receipt to link |
| Shared kernel proof / Creusot theatre gate | `tests/creusot_theatre_negative_control_test.sh` (`just creusot-theatre-test`, merged PR #362 `e6f75df`): fetches the real gate at the SHA parsed from the canary workflow — T1 claim with no obligations rejected status 1 annotated `README.md:3`, T2 hollow warning by default / status 1 under `enforce_hollow`, paired positives silent/roadmap/backed-claim; no `.rs` trees, so contract-bound T2/T3 trusted counting is not covered; not yet CI-wired | evidenced (fixture), partial — local unstubbed receipt 16/12/2026: 15 checks, 0 failures, always-pass mutant caught (8 failures, exit 1, local only); CI receipt to link |
| Shared kernel proof / Creusot verdict | `tests/creusot_verdict_negative_control_test.sh` (`just creusot-verdict-test`, merged PR #363 `9ed07b9`): fetches real `verdict.sh` at canary-pinned SHA `47616cb5` — paired Verified/PolicyStepFailed positives, NotApplicable scope honesty, 9 single-mutation refusals with named classes; reduction covered, workflow wiring of real job results not covered; not yet CI-wired | evidenced (fixture), partial — local unstubbed receipt 16/12/2026: 14 checks, 0 failures, always-Verified mutant caught (13 failures, exit 1, local only); CI receipt to link |
| Shared kernel proof / Detect Creusot obligations | `tests/creusot_detect_negative_control_test.sh` (`just creusot-detect-test`, merged PR #364 `16251b4`): fetches real `check.sh` at canary-pinned SHA `47616cb5`, detect phase over throwaway trees — silent, unbacked claim, roadmap not a claim, inline/table-header/dev/target spellings select, 5 lookalikes select nothing, missing tree status 2; no `.rs` trees, contract/trusted counting not covered; not yet CI-wired | evidenced (fixture), partial — local unstubbed receipt 16/12/2026: 27 checks, 0 failures, always-silent mutant caught (9 failures, exit 1, local only); CI receipt to link |
| actions.lock is in sync with the workflow YAML | `scripts/check-lock-sync.sh --self-test` clean and firing fixtures, run by the `lock-sync-check` recipe in `fixture-tests` before the check itself; plus `tests/actions_lock_gate_negative_control_test.sh` (merged PR #382): fail-closed structural checker over `lock-sync-gate.yml`, the ci.yml duplicate step, lockfile denominator (13 workflows, 11 sha1 dependencies) and self-test denominator (17 cases); declared denominator/wiring only — no lock-sync run by this control | evidenced (fixture), partial — local receipt 17/12/2026: 13 checks, 0 failures, always-pass mutant caught (12 failures, exit 1, local only); CI receipt to link |
| analyze (actions, none) | `tests/codeql_matrix_negative_control_test.sh` (`just codeql-matrix-test`, merged PR #369 `5f8e7dc`): fail-closed structural checker requiring exactly the actions+rust legs (build-mode none), fail-fast false, matrix-sourced init inputs, per-language SARIF category; 9 mutants refused by name; declared denominator only — no CodeQL run, query-level receipt still owed | evidenced (fixture), partial — local receipt 16/12/2026: 10 checks, 0 failures, always-pass mutant caught (9 failures, exit 1, local only); CI receipt to link |
| analyze (rust, none) | Same `tests/codeql_matrix_negative_control_test.sh` as the actions leg above (merged PR #369 `5f8e7dc`): the checker refuses a dropped, renamed or re-moded rust leg by name; declared denominator only — no CodeQL run, query-level receipt still owed | evidenced (fixture), partial — same local receipt 16/12/2026: 10 checks, 0 failures; CI receipt to link |
| fixtures-and-must (shell suites + Mustfile probes) | `tests/must_check_test.sh` offline fixtures run the real Must dispatcher in a minimal repository, plus `tests/fixtures_must_negative_control_test.sh` (`just fixtures-must-test`, merged PR #372 `513fdcd`): fail-closed structural checker requiring exactly the 24 declared gate commands of the fixtures-and-must job, each once, exact check name, no `continue-on-error`/`||`/`set +e`; 11 mutants refused by name; declared denominator/wiring only — lane suites not executed by this control, planted-failure CI receipt still owed | evidenced (fixture), partial — local receipt 16/12/2026: 11 checks, 0 failures, always-pass mutant caught (10 failures, exit 1, local only); CI receipt to link |
| fmt (rustfmt --check) | `tests/fmt_negative_control_test.sh` (`just fmt-test`, merged PR #355 `aad0e6e`): misindented/misspaced throwaway files must be rejected by real `rustfmt --check`, paired formatted file passes, missing rustfmt hard-fails; not in offline `fixture-tests`, not yet CI-wired; plus `tests/fmt_gate_negative_control_test.sh` (merged PR #376): fail-closed structural checker over the fmt ci.yml job + justfile wiring (`cargo fmt --all -- --check`, rc capture/diff/re-exit, exact check name, no swallowing); declared denominator/wiring only — no rustfmt run by this control | evidenced (fixture), partial — local receipt 16/12/2026: 14 checks, 0 failures, always-pass mutant caught (13 failures, exit 1, local only); real-tool harness simulated only, first real rustfmt receipt still owed; CI receipt to link |
| machine-readable (DEED, K9, Nickel, coordination) | `tests/machine_readable_negative_control_test.sh` (`just machine-readable-negative-control-test`, merged PR #354 `7f88d74`): real pinned DEED linter/K9 validator through `scripts/machine_readable_check.sh` on a throwaway layout — paired positive passes, trailing-form deed, schema-less deed and envelope-less Must K9 (K9-S012) rejected with named diagnostics, mutation guards; plus earlier offline structural/coordination suites. Not yet CI-wired | evidenced (fixture), partial — local receipt 15/12/2026: 18 checks, 0 failures, pinned and fully unstubbed; CI receipt to link |
| Pons first-party Rust evidence | In-script controls in `scripts/pons_scan.sh`: a planted `x = x;` positive control must yield a `self-assignment` finding and a paired `x = y;` negative control must yield none, both reports validated (`pons validate-report`), before the exhaustive first-party inventory scan (tracked-vs-classified `.rs` denominator compared with `cmp`, `--fail-on-skips`, coverage failures fail); workflow `.github/workflows/pons-scan.yml` is path-triggered (`crates/**`, `scripts/pons_scan.sh`, itself), which is why docs-only PRs do not report it; plus `tests/pons_gate_negative_control_test.sh` (`just pons-gate-test`, in offline `fixture-tests`, merged PR #397 `80e40ac`): fail-closed structural checker over `pons-scan.yml` (path triggers, read-only permissions, scanner pinned `84f58f9` full revision, exact check name, locked scanner test/build, provenance, retention, no `continue-on-error`), `scripts/pons_scan.sh` (ledger first, tracked-vs-classified `cmp`, planted `x=x`/`x=y` controls before partition scans, `--fail-on-skips` x3, scanned/coverage assertions) and justfile wiring; declared denominator/wiring only — no pons run by this control, dated real-scanner receipt still owed | evidenced (fixture), partial — local receipt 18/12/2026: 17 checks, 0 failures vs main `884db89` files, always-pass mutant caught (16 failures, exit 1, local only); CI receipt to link |
| scan / gitleaks | `tests/secret_scan_self_test.sh` (`just secret-gate-test`, in `fixture-tests`): planted fake value (never a real secret), cache and history mutations must each change the verdict; runs offline against `tests/fixtures/fake-gitleaks.sh` or a real scanner; plus `tests/secret_scan_gate_negative_control_test.sh` (merged PR #381): fail-closed structural checker over `secret-scanner.yml` (exact check name, full-history checkout, pinned checksum-verified gitleaks 8.18.4, control-before-scan order, one `|| true` + two `exit 0` pinned by count) and the self-test denominator (12 ok cases); declared denominator/wiring only — no gitleaks run by this control | evidenced (fixture), partial — local receipt 17/12/2026: 17 checks, 0 failures, always-pass mutant caught (16 failures, exit 1, local only); CI receipt to link |
| session-loopback (Burble relay + two-seat determinism gate) | `tests/session_loopback_negative_control_test.sh` (`just session-loopback-test`, merged PR #366 `ba22667`): real `scripts/loopback_check.sh` must refuse missing mix/cargo/capture/live/burble by name before any build/relay start (logging stubs assert non-invocation), refuse already-answering relay port 4002 as unverified, paired positive proceeds to build stage; preflight + unverified-relay refusal only, determinism/digest/PeerLost/resync legs still need a real burble+cargo receipt; not yet CI-wired | evidenced (fixture), partial — local receipt 16/12/2026: 7 checks, 0 failures vs real gate script, always-pass mutant caught (7 failures, exit 1, local only); CI receipt to link |
| supply-chain (cargo-deny) | `tests/supply_chain_banned_crate_test.sh` (`just supply-chain-test`, merged PR #353 `dccfedf`): throwaway crates carrying ttf-parser/ab_glyph/ab_glyph_rasterizer must be rejected as banned by real cargo-deny under a run-time copy of `deny.toml`, paired clean crate passes; missing cargo-deny hard-fails; not in offline `fixture-tests`, not yet CI-wired; plus `tests/supply_chain_gate_negative_control_test.sh` (merged PR #377): fail-closed structural checker over the supply-chain ci.yml job + justfile wiring (cargo-deny 0.20.2 `--locked` install, full `cargo deny check`, PIPESTATUS capture/re-exit, exact check name, no narrowed leg); declared denominator/wiring only — no cargo-deny run by this control | evidenced (fixture), partial — local receipt 16/12/2026: 14 checks, 0 failures, always-pass mutant caught (13 failures, exit 1, local only); real-tool harness simulated only, first real cargo-deny receipt still owed; CI receipt to link |
| test-ghost (core/tui/ffi + clippy + fmt) | `tests/test_legs_negative_control_test.sh` (`just test-legs-test`, merged PR #370 `6e229bc`): structural fail-closed checker for the test-ghost legs (8 test packages, 7 clippy packages `-D warnings`, fmt line, exit/PIPESTATUS propagation, exact check names, no `continue-on-error`/`|| true`), 11 mutants refused by name; plus clippy-leg suite PR #365 `e76d4e4` (simulated only, real clippy receipt owed); declared denominator/wiring only, no cargo run, failing-test receipt still owed | evidenced (fixture), partial — local receipt 16/12/2026: 12 checks, 0 failures, always-pass mutant caught (11 failures, exit 1, local only); CI receipt to link |
| vendor-parity (bevy_winit patch gate) | `tests/vendor_winit_check_test.sh` (`just vendor-winit-test`, in `fixture-tests`): clean fixture passes, firing fixtures fail for the intended reason, offline against a staged published crate and sparse-index JSONL; plus `tests/vendor_parity_gate_negative_control_test.sh` (merged PR #380): fail-closed structural checker over the ci.yml job, justfile wiring and fixture denominator (11 expect_pass / 19 expect_fail), three declared best-effort `|| true` steps pinned by count; declared denominator/wiring only — no published-crate fetch or parity run by this control | evidenced (fixture), partial — local receipt 17/12/2026: 17 checks, 0 failures, always-pass mutant caught (16 failures, exit 1, local only); CI receipt to link |
| CodeQL | app-owned | external |
| SonarCloud Code Analysis | app-owned | external |
| GitGuardian Security Checks | app-owned | external |
| Mergify Merge Protections | app-owned | external |
| Mergify Merge Queue | app-owned | external |
| Summary | app-owned | external |

Count at first enumeration: 29 gates = 2 evidenced-fixture, 2
claimed-unverified, 19 none-recorded, 6 external. No percentage without this
denominator; recount on every update.

Correction, 15/12/2026 (watchdog, after PR #346 merged as `985d208`): the
first pass missed controls already in the repo. Seven rows above are
corrected from `none-recorded` on evidence read on `main` that day — five to
evidenced-fixture (Creusot ledgers, Creusot proof, actions.lock sync,
scan/gitleaks, vendor-parity) and two to claimed-unverified partial
(fixtures-and-must, machine-readable). Recount over the same denominator:
29 gates = 7 evidenced-fixture, 4 claimed-unverified, 12 none-recorded,
6 external. No gate was added or removed, and no receipt is claimed here:
linking dated run receipts for the evidenced fixtures is still step 1 below.
The coverage floor gate (`scripts/coverage_floor_check.sh`) gained a
committed negative control in PR #348 (`4340d07`,
`tests/coverage_floor_check_test.sh`, 9 cases) the same day; it is not in
this denominator because it is not yet a reporting check run, and it joins
the denominator when the maintainer workflow patch wires it into CI.

Second correction, 15/12/2026 (watchdog, after PR #349 merged as
`547987d`): the Shared gate lock closure row was also wrong. That job
already runs the pinned standards closure-checker regression corpus
before the checker, with paired pass/fail cases; it is corrected above
from `none-recorded` to evidenced-fixture on evidence read on `main`
and at the pinned standards revision that day. Recount over the same
denominator: 29 gates = 8 evidenced-fixture, 4 claimed-unverified,
11 none-recorded, 6 external. No gate was added or removed, and no
dated run receipt is claimed here yet.

Third update, 15/12/2026 (watchdog, after PRs #351-#355 merged; main
`058d03b`): the three security-shaped suites above landed. Machine-readable
moves claimed-unverified to evidenced-fixture on its dated local receipt;
fmt and supply-chain move none-recorded to claimed-unverified because their
harnesses were simulated only at merge — no real rustfmt/cargo-deny receipt
exists yet, and neither suite is CI-wired (maintainer workflow patch).
Recount over the same denominator: 29 gates = 9 evidenced-fixture,
5 claimed-unverified, 9 none-recorded, 6 external. No gate added or removed.

Fourth update, 16/12/2026 (watchdog, after PRs #361-#363 and #366 merged;
main `ba22667`): the Creusot theatre, verdict and session-loopback suites
landed. All three rows move
none-recorded to evidenced-fixture (partial) on their dated local
unstubbed receipts; neither suite is CI-wired yet (maintainer workflow
patch), and their scope limits are stated in the rows. Recount over the
same denominator: 29 gates = 12 evidenced-fixture, 5 claimed-unverified,
6 none-recorded, 6 external. No gate added or removed. Detect and clippy
suites are in open PRs #364-#365 at this update; their rows stay
none-recorded until merged with receipts.

Fifth update, 16/12/2026 (watchdog, after PRs #364-#365 and #369-#372
merged; main `edf68e3`, 0 open PRs): the detect, clippy, CodeQL-matrix,
test-legs, prove and fixtures-must suites landed. The six remaining
none-recorded rows (bevy-frontend, Shared kernel Creusot proofs, Detect
Creusot obligations, analyze actions, analyze rust, test-ghost) move to
evidenced-fixture (partial) on their dated local receipts, and
fixtures-and-must moves claimed-unverified to evidenced-fixture (partial).
Scope limits are stated in each row: structural/denominator controls do not
execute cargo, clippy or CodeQL, the prove control uses stub cargo, and the
clippy harness was simulated only. Recount over the same denominator,
verified by row count: 29 gates = 19 evidenced-fixture, 4
claimed-unverified, 0 none-recorded, 6 external. No gate added or removed.
Zero none-recorded is not the #296 box ticked: partial rows, claimed rows
and CI receipts/wiring (maintainer workflow patch) remain.

Sixth update, 17/12/2026 (watchdog, after PRs #374-#382 and #384-#386
merged; main `acee412`, wiring restored at `9543f21`): the abi-model, weevil-adapter, fmt and
supply-chain rows move claimed-unverified to evidenced-fixture (partial)
on the dated local receipts of their gate-denominator suites, and the
config-scenario-check, runtime-smoke, vendor-parity, scan/gitleaks,
actions.lock, Creusot ledgers, Creusot proof and Shared gate lock closure
rows gain their gate-denominator suites with dated local receipts. Scope
limits are stated in each row: these are structural/denominator controls,
not executions of Idris2, evil-weevil, rustfmt, cargo-deny, nickel, the
TUI, gitleaks, lock-sync, the ledger checker, Creusot or the standards
closure checker; first real rustfmt and cargo-deny receipts are still
owed. Wiring caveat, verified 17/12/2026: the merges of #374-#385
overwrote each other's justfile wiring, so on `acee412` ten merged offline
suites were out of the `fixture-tests` lane (five recipes absent, five
unwired) while their scripts remained in the tree; PR #387, merged to main
`9543f21` the same day, restored the wiring (19 to 30 lane dependencies)
and added `tests/fixture_tests_wiring_negative_control_test.sh` guarding
the wiring denominator itself (local receipt 17/12/2026: 11 checks, 0
failures, always-pass mutant caught; CI receipt to link).
Recount over the same denominator, verified by row count: 29 gates = 23
evidenced-fixture, 0 claimed-unverified, 0 none-recorded, 6 external. No
gate added or removed. Zero claimed/none-recorded is not the #296 box
ticked: partial rows, CI receipts and CI wiring (maintainer workflow
patch) remain.

Seventh update, 18/12/2026 (watchdog): re-enumeration on PR #391 head
`6ce6fce` (a `crates/**` change) reported 30 check runs at read
(15 success, 6 failure, 3 neutral, 6 in progress), one more than the
29 on docs-only PRs #388/#389. The extra gate is `Pons first-party Rust
evidence`, path-triggered by `.github/workflows/pons-scan.yml`, so the
29-gate denominator was incomplete for Rust-touching PRs; it is not a
newly added gate. Its row above is claimed-unverified: the positive/
negative controls exist in `scripts/pons_scan.sh` (read 18/12/2026)
but no dated passing receipt is linked here, and its red result on
#391 at read is not claimed as the control. Recount verified by row
count: 30 gates = 23 evidenced-fixture, 1 claimed-unverified,
0 none-recorded, 6 external. Enumerations must state whether the PR
touched `crates/**`, or the denominator silently shrinks.

Eighth update, 19/12/2026 (watchdog, after PRs #396 and #397 merged;
main `e133d5d`): the Pons row moves claimed-unverified to
evidenced-fixture (partial) on the dated local receipt of its
gate-denominator suite (merged PR #397 `80e40ac`; local receipt
18/12/2026: 17 checks, 0 failures, always-pass mutant caught, local
only). Scope limit stated in the row: this is a structural/denominator
control, not an execution of the pons scanner; a dated passing
real-scanner receipt is still owed, and the red Pons result on PR #391
is still not claimed as the control. Recount over the same denominator,
verified by row count: 30 gates = 24 evidenced-fixture,
0 claimed-unverified, 0 none-recorded, 6 external. No gate added or
removed. Zero claimed/none-recorded is not the #296 box ticked: partial
rows, CI receipts and CI wiring (maintainer workflow patch) remain.

## Recording protocol

For each gate, a control counts only with all of:

1. The deliberately bad input, committed as a fixture or generated by a named
   test — never a real secret, never a weakened production check.
2. The expected failure: which gate goes red, and the reason it must give.
   Failing for the wrong reason is a failed control.
3. A dated receipt: commit SHA, CI run or local command, tool versions.
4. The paired positive: the same gate green on the unmutated input in the
   same run, so red/green is attributable to the mutation alone.

Controls must not be wired so the deliberately bad fixture reddens `main`:
run them as tests asserting rejection, or in a lane whose expected outcome is
the failure. If a control starts passing (gate accepts the bad input), that
is a gate defect to fix at the cause — never edit the fixture to agree.

## Next steps in order

1. Link CI run receipts for the 24 evidenced fixtures (partial rows
   first), and a dated passing real-scanner receipt for the Pons
   controls. First real receipts owed: rustfmt (fmt), cargo-deny
   (supply-chain), clippy and pons; CI wiring waits on the maintainer
   workflow patch.
2. Every gate in the denominator now has a committed control; remaining
   work is receipts, CI wiring and closing the partial scopes (real
   cargo/clippy/CodeQL/Creusot runs), not new denominator fixtures.
3. Re-enumerate the denominator when checks are added, renamed or
   removed, updating the count above each time.
