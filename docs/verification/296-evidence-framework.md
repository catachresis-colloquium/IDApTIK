<!-- SPDX-License-Identifier: CC-BY-SA-4.0 -->
# When does a check count as evidence? (#296, proposal)

Status: **decided 22/12/2026: option A first, and red should block merges once `main`
is green.** This document is the case that was put. The judge is
hyperpolymath/proven-cicd-and-workflows#277. Since 25/12/2026 it judges three CI jobs
(`fmt`, `supply-chain`, `runtime-smoke`) in `evidence verdict`; `just evidence` runs the
same thing locally. The experiments below are wired into nothing. It ticks no #296 box. Measured at
`main` `8c843fb` on a 4-core cloud container, except where a CI run is named.

## The finding

IDApTIK does not lack tests. It lacks a rule for when a green result means
anything. Four measurements:

| Measured | Result |
|---|---|
| Can a red CI run stop a merge to `main`? | No. Required status checks are off, with 0 contexts, and no ruleset has a `required_status_checks` rule. |
| CI on `main` since its last success (04/12/2026) | 98 of 98 runs were not successful. 107 pull requests merged after 04/12. |
| `tests/*_negative_control_test.sh` suites run by any workflow | 0 of 27. `just fixture-tests` lists 17 of them, but no workflow runs that recipe. |
| Gates sabotaged so they cannot go red, noticed by the control recorded for them | 21 of 61 (experiment E2) |

So `negative-controls.md` says 24 of 30 gates have an evidenced control, and its
receipts were accurate when written. But those controls read the *text* of
the gate. They do not run it. E2 shows what that misses.

## The rule proposed

A check's result counts as evidence only if all five answers are yes.

| | Question | Without it you get |
|---|---|---|
| 1 | **Ran:** did it finish on this commit? | skipped, disabled, dead or billing-blocked checks read as fine |
| 2 | **Looked:** how many items did it examine, and is that more than 0? | empty globs, zero tests, "0 findings" on an unparsed file |
| 3 | **Can go red:** was a planted fault run through it on this commit, and did it go red for that fault's own reason? | checks that cannot fail |
| 4 | **Binds:** does its red stop anything? | a dashboard, not a gate |
| 5 | **Trusts:** which tool versions, and what is assumed? | a pass inherited from an unpinned or unsound checker |

A result is therefore one of `green(n)`, `red` or `could-not-check(reason)`. An
expected check with no result is `missing`. Only `green(n)` with n above 0 and a
fresh planted-fault result can count towards a pass. A benchmark is the same
thing with a noisy oracle: a different machine is `could-not-check`, and its
planted fault is a slowdown.

## The concerns, tested

| Concern | Verdict | Evidence |
|---|---|---|
| Fail-open checks, silent green | Confirmed | During this work a wrapper returned 0 over a `cargo` exit of 101; no test had compiled. |
| `if fn` disables `set -e` | Real, but not live in the scripts read | Reproduced: a backup function fails, prints success and exits 0. Default ShellCheck is silent; its optional rule `check-set-e-suppressed` finds it. idaptik has 162 such calls in 15 scripts that use `set -e`. I read the functions in 4 of those scripts and found 0 masked failures, so a blanket lint would mostly be noise. |
| Checks that never ran counted as evidence | Confirmed, and wider than billing | On `main`, 13 of the 24 `fixtures-and-must` steps were skipped behind one failure, including the secret-gate control. Billing did not block this repository on 22/12: all 12 CI jobs ran. |
| Gates with no negative control | Confirmed in a sharper form | Controls exist but test the gate's text (E2). |
| Tests that cannot go red | Confirmed, including in the controls | 6 suites carry a planted fault that no longer changes anything, because PR #387 reordered the line its `sed` matched. All 6 fail on `main`; nothing runs them. |
| Verifier shares an author | **Challenge: demote it** | It is not a reason to reject a result. My own E2 judge missed 16 of 16 disabled jobs, and a planted fault exposed that, not a second author. Record who chose the fault; do not gate on authorship. |
| "Could not check" confused with "absent" | Confirmed in five tools | `yq`'s `//` reads an explicit `false` as absent (the E2 judge bug above). `panic-attack assail --fail-on-incomplete` on 4000 random bytes named `.py`: `complete`, 0 weak points, exit 0. The kit's `mutate.sh` drops a fault that did not apply from its denominator. `aspect.sh` exits 0 when every aspect is N/A. The coverage ruleset asks for 100% and merges proceed with no coverage ever collected. |
| Dead gates | Confirmed | 4 of 82 scripts are invoked by nothing. Two are cited in `negative-controls.md` through `just` recipes that do not exist (PR #406 adds them). In proven-tests-and-benches, 55 of 74 scripts are not reachable from CI or the Justfile. |
| Denominators, never percentages | Confirmed, not sufficient | The estate already requires this. A count of controls hid that they were the wrong kind. |
| Mutation as the test of the tests | Confirmed, extend it to gates | See E2 and E5. No estate standard asks for it on gates. |
| Proofs trust the compiler or an unpinned checker | Confirmed for echidna, handled here | 24 of 24 solver hashes in echidna's manifest are `PLACEHOLDER_COMPUTE_ON_FIRST_RUN`. idaptik's proof ledger names checker versions and trust boundaries. |
| Benchmarks without baseline, spread or environment | Confirmed | See E4. |
| **Missing from the list: red that does not bind** | Added | First table above. It outranks the rest. |

## Tool inventory

"Ran" means run for this document. Counts are passes of total.

| Tool | Revision | What it gives | Ran | Gap that matters here |
|---|---|---|---|---|
| idaptik `just fixture-tests` | `8c843fb` | 33 offline recipes | 24 of 33 pass. 6 fail on inert faults, 1 on repository defects, 1 only in my sandbox (it passes in CI), 1 undetermined for the same likely cause | no workflow runs it |
| idaptik-core tests | `8c843fb` + #408 | 40 test binaries | 644 pass, 1 fails, 9 ignored | `waiting_exposed_at_the_entrance_ends_caught` fails. Without #408's lock fix, `--locked` stops before compiling. |
| proven-tests-and-benches | `d362627` | Idris2 harness, 23 bash checkers, a 0/1/2 exit convention | 10 of 10 kit suites; 56 of 60 applied mutants killed, of 61 written | baseline has no environment and the gate never compares it |
| proven-cicd-and-workflows | `912cf7e` | Idris2-proved verdict kernel, granular lanes; `required-job-verdict.sh` already separates pass, fail and not-run | gate tool 45 of 45; 85 test scripts: 69 pass, 16 did not at first. Reruns cleared 9; the other 7 are listed under Limits | the kernel's input has no check name and no item count (E3) |
| zigzag-testing | `3930a11` | aspect-crossing routes, receipts, proofs in 4 provers | Agda 5 of 5 modules, Idris2 2 of 2, no escapes found; Rocq and Lean not run (no toolchain) | its own receipts README says no machine receipt exists, so no grade can be claimed |
| cicd-squabbler | `b034fbf` | gate disputes and verdicts; already has an exit code for "no required checks" | 530 of 530 Rust tests; 7 of 10 scripts | `tests/e2e.sh` ran 0 tests and exited 0, and CI runs it; `diagnose` calls a lone skipped check Green by design, mirroring GitHub |
| pons-asinorum | `7284bd6` | scanner for elementary mistakes; best outcome vocabulary of the set | 266 of 269 (3 need a non-root user) | shell and Idris unsupported: 255 of 914 idaptik entries |
| panic-attack | `ffbc6b7` | static scan and stress | 839 of 843, 4 ignored; 50 weak points in idaptik | incomplete scans exit 0 by default; garbage reads as complete |
| echidna | `c193f1b` | prover orchestration with trust levels | `echidna-core` 20 of 20 only | exit code cannot separate "disproved" from "prover missing" |
| Prat testing | in proven-cicd | placeholder for property testing (the catalogue says "stub") | its script, twice | cannot go red: exit 0 with an empty `tests/` folder and with no tests at all |
| estate standards | `78f4a6b` | 18 categories, 14 aspects, proof policy | read | silent on gates invoked by nothing, faults planted in gates, fail-open shell and benchmark environment |

## Options

**A. Judge receipts against a registry, in the proved kernel. Most elegant and correct.**
The estate kernel (`Assurance.Verdict`) already proves that skipped, stale and
never-started results block. It decides over the results that *arrived*, so a
dropped check is invisible to it. (The one adapter built so far does refuse a missing
job, but in unproved `jq` ahead of the kernel.) Give each result a name, a count and a planted-fault
flag, and judge against a registry written before the run. The prototype
`Evidence.idr` proves the missing-check, zero-item and uncontrolled cases cannot
pass. This belongs upstream, not here.
*Costs:* needs Idris2 where it is built, and its proofs say nothing about whether
receipts are honest.

**B. A local runner over the checks that exist. Most dependable and private.**
One bash script, a registry file and `just evidence`. For each row it runs the
check, runs its planted fault through the same command, and writes a receipt with
commit, count and tool versions. Exit 0, 1 or 2. No network, account or Actions
minutes, so it works when billing does not.
*Costs:* only as good as the faults, and local runs do not bind a merge.

**C. Keep a ledger of faults instead of a list of tests. The different path.**
Stop asking "which tests do we have?" and ask "which faults do we catch?". Every
past incident becomes a replayable patch: the lost lock entry, the disabled job,
the backup that was not written. Each check earns its place by the faults only it
catches. A check that catches none is a candidate to retire, which is the one
route here that could make the suite smaller. A solver (Z3, or the miniKanren
in Universal Modding Studio) can later pick the smallest set covering the ledger.
*Costs:* it only knows the faults someone thought to record.

**Recommendation:** B's runner, with C's ledger as its input and A's rule as its
judge, starting with the 17 CI jobs in E2. Then move the judge upstream (A) once it
has survived here. Before any of it, decide whether red should bind: the runner
improves the signal, and today nothing acts on the signal.

## Which concerns a proof can settle

| Concern | Route | State |
|---|---|---|
| Missing, empty, uncontrolled or unchecked result passes | Idris2, by construction | Proved in the prototype; 5 weakenings each break the matching proof |
| Losing a receipt turns a block into a pass | Agda | Proved: no judge that sees only the arrived receipts can pass something, block on any bad receipt and be loss-safe. So attempts must be registered before they run. Rocq and Lean rechecks are not done, so under PROOF-POLICY no grade is claimed. |
| A named check can go red | None in general | Whether a program ever fails is undecidable. Plant a fault and run it. |
| The CI runner honours exit codes, `if:` and `shell:` | None | The runner is not modelled. Execute the step. |
| Benchmark regression | Counting, not proof | Instruction counts for a gate; wall time only as a trend on one named machine. Counts miss cache and memory slowdowns. |

## Experiments

Sources: `verification/experiments/296-evidence/`. They are experiments, not
gates: nothing invokes them, and this table is their only claim.

| | Would falsify the proposal if | Result |
|---|---|---|
| **E2** Sabotage 17 CI jobs, one inserted line each | the text controls noticed about as often as running the step | Text controls: 21 of 61. By kind: `continue-on-error` 16 of 17, exit trap 5 of 11, `if: false` 0 of 17, `shell: true {0}` 0 of 16. Running the step: 43 of 43 of the last three; it does not judge `continue-on-error`. Neither replaces the other. |
| **E3** Prototype judge and proofs | a weakened judge still typechecked, or the estate kernel noticed a lost failure | 10 of 10 predictions held, including `decide [good, bad] = Blocked` and `decide [good] = Passed` on the estate kernel |
| **E4** Documented bench rule on unchanged code, 10 rounds | it rarely fired on no change | Falsified the rule **and my first replacement**. With no code change the 10% limit fired on 156 of 540 run pairs and the 25% limit on 54 of 540. The recorded baseline came from a slower machine: `sim_tick` with 30% more work still measured below it, so it would pass. A paired sign test caught only 4 of 8 planted slowdowns (0 of 4 false alarms). Counting instructions caught 4 of 4 with 0 of 2 false alarms, and repeats differed by under 0.06%. |
| **E5** First mutation sample, `signal/sim.rs` | the tests caught every fault | 32 of 67 faults tried: 16 caught, 5 missed, 11 did not compile. 3 of the 5 are in `SignalState::is_driven`; forcing it to `true` or to `false` still survives the whole core suite (the third was not rerun): whether a device has a wire into it is untested there. The other 2 are in `Access::can`, which only feeds the Bevy display (not tested here); the simulation enforces access through `via`, which has tests. Each fault costs 1 to 3 minutes and the crate has 5,263, so run it on changed code only. |

GitHub reports a job skipped by `if:` as successful, which is why `if: false`
matters: it is also what a person writes to switch a job off "for now".

Limits: the 7 unresolved proven-cicd scripts are 2 that need arguments, 1 missing its inputs, 1 still timing out at 900 s, 1 C file that differs under a newer Idris2, and 2 blocked by this sandbox's `rm` guard. E2 stubs every tool to fail, so it shows a red tool reaches the job's
result, not that the tool finds real defects. `codeql` has no shell step, so the
executing judge covers 16 of 17 jobs. I wrote the sabotages and one of the judges.

Re-run (E2 needs `yq` 4; E3 needs Idris2 0.8.0 and Agda; E4 needs a checkout whose
lock file resolves, and Valgrind for the counts):

```sh
cd verification/experiments/296-evidence
./e2_sabotage.sh
ESTATE_KERNEL=/path/to/proven-cicd-and-workflows ./e3_kernel.sh
./e4_bench.sh /path/to/checkout raw.tsv 10 && ./e4_judge.sh raw.tsv
./e4_instructions.sh /path/to/checkout 5
```

## If the recommendation is accepted: next experiments, in order

1. Runner over 3 jobs (`fmt`, `supply-chain`, `runtime-smoke`) with real tools.
   *Drop it if* it finds nothing E2 did not, or is slower than people will run
   before a push.
2. Replay 10 past incidents as faults. *Drop the ledger if* most cannot be
   replayed as a patch.
3. Put instruction counts on the three existing benches. *Drop it if* counts change
   between machines with the same toolchain.
4. Give the E2 sabotages to someone else to extend. *Revise the judge if* they
   find a one-line sabotage it misses.

## Beyond this repository

Not filed anywhere yet.

| Where | What |
|---|---|
| Organisation rulesets | Decide required checks, and whether a 100% coverage rule with no coverage data should exist |
| proven-cicd-and-workflows | `Assurance.Verdict`: add check identity and item count; judge against a registry |
| proven-tests-and-benches | `kit/lib/mutate.sh`: count a fault that does not apply as an error. Bench gate: refuse to compare across environments. 55 of 74 scripts unreachable from CI |
| panic-attack | An undecodable file should not be `complete`; reconsider exit 0 on incomplete scans |
| echidna | 24 placeholder solver hashes; separate exit code for "could not check" |
| pons-asinorum | Shell support, or say plainly that shell is out of scope |
| standards | Add the five questions, planted faults for gates, and benchmark environment to the testing policy |
| cicd-squabbler | `tests/e2e.sh` should fail on zero tests; `verdict --json` on `[]` exits 0 |
| proven-cicd-and-workflows | `actions/prat-check` cannot fail; `scripts/ci-gate-caller.sh:94` returns 0 with empty output if its `sed` fails (latent: the caller rejects the input that triggers it) |
