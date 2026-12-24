#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Negative controls for the Creusot proof gate
# denominator (#296, Refs #296).
#
# The Creusot proof row in
# docs/verification/negative-controls.md is evidenced
# (fixture) on the planted mutants in
# .github/workflows/creusot-proof.yml, but no control
# proves the required CI gate itself still declares
# every leg it is supposed to run: the proof job must
# keep its exact check name, carry no paths filter
# (or the required check silently never reports),
# build the pinned Creusot ref (and refuse any other),
# name its four provers, translate then prove with a
# non-zero proved-file denominator, match it against
# the sessions the proof ledger names, plant all three
# mutants (trace anti-stall, contrast luminance,
# contrast meets) each required to translate cleanly
# and then fail the PROOF on its named goal, restore
# and re-prove the clean tree, and run the kernel
# tests. Dropping a mutant, softening the zero
# denominator, unpinning the Creusot ref or renaming
# the check would each green-wash the gate while the
# remaining legs stayed green: the vacuous-gate shape
# #296 exists to catch.
#
# Scope, stated plainly: this guards the declared
# denominator of the proof job in
# .github/workflows/creusot-proof.yml and the
# creusot-proof-gate-test wiring in the justfile. It
# does NOT build Creusot, translate or prove the
# kernel, or plant any mutant: a CI receipt link
# remains owed, and the inventory row is not moved by
# this suite alone.
#
# The checker is deliberately structural (bash +
# grep/awk, no YAML parser dependency) and
# fail-closed: a shape it cannot recognise is a
# failure naming what it expected, never a pass. If
# a leg is legitimately restructured, update the
# expectations here in the same change -- that is
# the point.
set -u

cd "$(dirname "$0")/.." || exit 1
WORKFLOW=".github/workflows/creusot-proof.yml"
JUSTFILE="justfile"
for f in "$WORKFLOW" "$JUSTFILE"; do
  [ -f "$f" ] || { echo "creusot-proof-gate control: $f not found" >&2; exit 2; }
done

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
checks=0
failures=0

require_count() {
  n=$(grep -cF -- "$2" "$1" || true)
  if [ "$n" != "$3" ]; then
    echo "FAIL: $4 must appear exactly $3 time(s), found $n: $2" >&2
    return 1
  fi
}
require_once() { require_count "$1" "$2" 1 "$3"; }
require_absent() {
  if grep -qF -- "$2" "$1"; then
    echo "FAIL: $3 must not appear: $2" >&2
    return 1
  fi
}
first_line() { grep -nF -- "$2" "$1" | head -1 | cut -d: -f1; }

# check_gate <workflow> <justfile>
check_gate() {
  wf=$1; just=$2
  bad=0

  # --- Workflow frame: triggers without a paths
  # --- filter, read-only permissions, pinned ref.
  require_once "$wf" 'name: Creusot Proof' "workflow name" || bad=1
  require_once "$wf" '  pull_request:' "pull_request trigger" || bad=1
  require_once "$wf" '    branches: [main]' "push-to-main trigger" || bad=1
  require_count "$wf" 'paths:' 1 "paths: only in the no-filter warning comment" || bad=1
  if grep -qE '^[[:space:]]+paths:' "$wf"; then
    echo "FAIL: workflow must carry no paths filter (required check would never report)" >&2; bad=1
  fi
  require_once "$wf" '  contents: read' "read-only permissions" || bad=1
  require_absent "$wf" 'continue-on-error' "no continue-on-error" || bad=1
  require_once "$wf" \
    '  CREUSOT_REF: bd2a1c60706e73bbf0ab720f2399467d5d22ec8c' \
    "Creusot pinned by full commit SHA, never a moving tag" || bad=1
  require_once "$wf" '  CREUSOT_VERSION: v0.16.0' "Creusot version label" || bad=1

  # --- The proof job block alone, so legs borrowed
  # --- from the ledgers job cannot satisfy it.
  awk '/^  proof:$/{injob=1} injob' "$wf" > "$tmp/job"
  if [ ! -s "$tmp/job" ]; then
    echo "FAIL: proof job block not found" >&2; bad=1
  fi
  job="$tmp/job"
  require_once "$job" '    name: Creusot proof' "exact required check name" || bad=1
  require_once "$job" '    runs-on: ubuntu-latest' "proof runner" || bad=1
  require_once "$job" '    timeout-minutes: 45' "proof timeout" || bad=1
  require_once "$job" '      - uses: actions/checkout@v7.0.1' "checkout leg" || bad=1
  require_once "$job" '          persist-credentials: false' \
    "checkout without persisted credentials" || bad=1

  # --- Toolchain: declared nightly, cache keyed on
  # --- the pin, build only on cache miss, fetched
  # --- ref verified before anything is proved.
  require_count "$job" 'nightly-2026-10-26' 2 \
    "Creusot's declared nightly installed and made default" || bad=1
  require_once "$job" '        id: creusot-cache' "toolchain cache step" || bad=1
  require_once "$job" \
    '          key: creusot-${{ runner.os }}-${{ env.CREUSOT_REF }}' \
    "cache keyed on the pinned ref, so a pin bump rebuilds" || bad=1
  require_once "$job" \
    "        if: steps.creusot-cache.outputs.cache-hit != 'true'" \
    "build leg runs only on a cache miss" || bad=1
  require_once "$job" \
    '          git -C "$RUNNER_TEMP/creusot" checkout --detach "$CREUSOT_REF"' \
    "Creusot checked out at the pinned ref" || bad=1
  require_once "$job" \
    '          [ "$got" = "$CREUSOT_REF" ] || { echo "::error::creusot ref is $got, expected $CREUSOT_REF"; exit 1; }' \
    "any other Creusot ref refused, no silent fallback" || bad=1
  require_once "$job" '          why3 --version' \
    "why3 must be runnable, not tolerated" || bad=1
  require_once "$job" '          for p in alt-ergo cvc4 cvc5 z3; do' \
    "all four provers named" || bad=1
  require_once "$job" \
    '            command -v "$p" >/dev/null || { echo "::error::prover $p is missing"; exit 1; }' \
    "a missing prover fails by name" || bad=1

  # --- Translate, then prove with a denominator:
  # --- no verdict line and zero files both fail.
  require_once "$job" '      - name: Translate the kernel' "translate step" || bad=1
  require_once "$job" '      - name: Prove, and print the denominator' \
    "prove step" || bad=1
  require_count "$job" 'cargo creusot -p idaptik-kernel --only coma' 4 \
    "translate legs: kernel, trace mutant, contrast mutants, restored tree" || bad=1
  require_count "$job" 'cargo creusot --only prove' 5 \
    "prove legs: kernel, trace mutant, contrast mutants, restored tree" || bad=1
  require_count "$job" 'cargo creusot --only prove --no-cache' 4 \
    "every prove leg ignores a committed prover cache" || bad=1
  require_once "$job" \
    "          n=\"\$(sed -n 's/.*Proved (\\([0-9]\\+\\) files).*/\\1/p' prove.log | tail -1)\"" \
    "proved-file denominator extracted" || bad=1
  require_once "$job" '          if [ -z "$n" ]; then' \
    "no verdict line fails" || bad=1
  require_once "$job" '          if [ "$n" -eq 0 ]; then' \
    "zero proved files fails, never a pass" || bad=1
  require_once "$job" '          echo "PROVED $n files"' \
    "denominator printed" || bad=1
  require_once "$job" '      - name: The run proved every session the ledger names' \
    "ledger denominator step" || bad=1
  require_once "$job" \
    '        run: cargo run -q -p idaptik-proof-ledger --bin proof-receipt -- creusot run prove.log' \
    "proved sessions compared with the ledger" || bad=1

  # --- Planted mutants: each must apply, translate
  # --- cleanly, then fail the proof on its named
  # --- goal with an unproved-file verdict.
  require_once "$job" \
    '      - name: Control -- planted mutant must fail the PROOF, not the build' \
    "trace mutant step" || bad=1
  require_once "$job" \
    "          sed -i 's|(base / hops\\.max(1))\\.max(1)|base / hops.max(1)|' crates/idaptik-kernel/src/trace.rs" \
    "anti-stall mutant planted" || bad=1
  require_once "$job" \
    '            echo "::error::mutant did not apply -- the control is vacuous"; exit 1' \
    "unapplied trace mutant is vacuous, not a pass" || bad=1
  require_once "$job" \
    '            echo "::error::THE GATE HAS NO TEETH -- the anti-stall mutant still proved"' \
    "a proving trace mutant fails the gate" || bad=1
  require_once "$job" "          if ! grep -q 'Goal Coma.vc_advance' mutant.log; then" \
    "trace mutant must fail on the advance contract by name" || bad=1
  require_once "$job" \
    '      - name: Control -- contrast mutants must fail the PROOF, not the build' \
    "contrast mutant step" || bad=1
  require_once "$job" \
    "          plant luminance 's|7152 \\* (g as u64)|7153 * (g as u64)|' vc_luminance" \
    "luminance mutant planted against vc_luminance" || bad=1
  require_once "$job" \
    "          plant meets 's|const OFFSET: u64 = LUMINANCE_SCALE / 20;|const OFFSET: u64 = LUMINANCE_SCALE / 21;|' vc_meets" \
    "meets mutant planted against vc_meets" || bad=1
  require_once "$job" \
    '              echo "::error::contrast mutant '\''$name'\'' did not apply -- the control is vacuous"; exit 1' \
    "unapplied contrast mutant is vacuous, not a pass" || bad=1
  require_once "$job" \
    '              echo "::error::THE CONTRAST GATE HAS NO TEETH -- mutant '\''$name'\'' still proved"' \
    "a proving contrast mutant fails the gate" || bad=1
  require_once "$job" \
    '            if ! grep -q "Goal Coma.$goal" "mutant-contrast-$name.log"; then' \
    "contrast mutant must fail on its named goal" || bad=1
  require_count "$job" 'unproved file' 2 \
    "both mutant controls require an unproved-file verdict" || bad=1
  require_count "$job" 'git diff --quiet' 4 \
    "mutant-applied and tree-restored guards" || bad=1

  # --- Positive control and kernel tests, in order
  # --- after the mutants; reporting legs pinned so
  # --- their tolerated failures cannot spread.
  require_once "$job" \
    '      - name: Positive control -- clean tree proves again after revert' \
    "positive control step" || bad=1
  require_once "$job" \
    "          grep -q 'Proved (' restored.log || { echo \"::error::clean tree no longer proves\"; exit 1; }" \
    "restored tree must prove again" || bad=1
  require_once "$job" '      - name: The kernel'\''s own tests' \
    "kernel tests step" || bad=1
  require_once "$job" '        run: cargo test -p idaptik-kernel --lib' \
    "kernel tests leg" || bad=1
  require_count "$job" '|| true' 4 \
    "tolerated failures only where declared (comments + annotate step)" || bad=1
  require_count "$job" 'set +e' 2 \
    "set +e only in the two reporting steps" || bad=1
  require_count "$job" '          exit 0' 2 \
    "exit 0 only ending the two reporting steps" || bad=1
  require_count "$job" '        if: always()' 2 \
    "publish and evidence retention steps" || bad=1
  require_once "$job" '        if: failure()' "failure annotation step" || bad=1
  require_once "$job" '        uses: actions/upload-artifact@v7.0.2' \
    "evidence retention leg" || bad=1
  require_once "$job" '          name: creusot-proof-evidence' \
    "evidence artifact name" || bad=1
  require_once "$job" '          retention-days: 30' "evidence retention" || bad=1

  # --- Leg order: translate, prove, mutants,
  # --- positive control, kernel tests.
  prev=0
  for step in \
    '- name: Translate the kernel' \
    '- name: Prove, and print the denominator' \
    '- name: The run proved every session the ledger names' \
    '- name: Control -- planted mutant' \
    '- name: Control -- contrast mutants' \
    '- name: Positive control' \
    "- name: The kernel's own tests"; do
    ln=$(first_line "$job" "$step")
    if [ -z "$ln" ] || [ "$ln" -le "$prev" ]; then
      echo "FAIL: proof legs out of order at: $step" >&2; bad=1
    else
      prev=$ln
    fi
  done

  # --- Justfile wiring: this suite in fixture-tests.
  require_once "$just" 'creusot-proof-gate-test:' "creusot-proof-gate-test recipe" || bad=1
  require_once "$just" '    bash tests/creusot_proof_gate_negative_control_test.sh' \
    "recipe runs this suite" || bad=1
  if ! grep -E '^fixture-tests:.* creusot-proof-gate-test( |$)' "$just" >/dev/null; then
    echo "FAIL: fixture-tests must include creusot-proof-gate-test" >&2; bad=1
  fi

  return $bad
}

expect_ok() {
  checks=$((checks + 1))
  if ! check_gate "$1" "$2" 2>"$tmp/err"; then
    echo "FAIL: $3 should pass:" >&2; cat "$tmp/err" >&2; failures=$((failures + 1))
  else echo "ok: $3"; fi
}
# expect_refused <workflow> <just> <label>
expect_refused() {
  checks=$((checks + 1))
  if check_gate "$1" "$2" 2>"$tmp/err"; then
    echo "FAIL: $3 mutant was accepted" >&2; failures=$((failures + 1))
  elif [ ! -s "$tmp/err" ]; then
    echo "FAIL: $3 mutant refused without a named reason" >&2; failures=$((failures + 1))
  else echo "ok: $3 refused ($(head -1 "$tmp/err"))"; fi
}

expect_ok "$WORKFLOW" "$JUSTFILE" \
  "declared Creusot proof gate denominator"

mut() { cp "$1" "$tmp/mut"; }
# 1. Renamed required check.
mut "$WORKFLOW"; sed -i 's/name: Creusot proof/name: proof/' "$tmp/mut"
expect_refused "$tmp/mut" "$JUSTFILE" "renamed-check"
# 2. Paths filter added.
mut "$WORKFLOW"; sed -i "s|  pull_request:|  pull_request:\n    paths: ['crates/**']|" "$tmp/mut"
expect_refused "$tmp/mut" "$JUSTFILE" "paths-filter"
# 3. Creusot ref unpinned to a moving tag.
mut "$WORKFLOW"; sed -i 's|CREUSOT_REF: bd2a1c60706e73bbf0ab720f2399467d5d22ec8c|CREUSOT_REF: v0.16.0|' "$tmp/mut"
expect_refused "$tmp/mut" "$JUSTFILE" "ref-unpinned"
# 4. Fetched-ref verification dropped.
mut "$WORKFLOW"; sed -i 's|\[ "$got" = "$CREUSOT_REF" \]|true|' "$tmp/mut"
expect_refused "$tmp/mut" "$JUSTFILE" "ref-check-dropped"
# 5. A prover dropped from the denominator.
mut "$WORKFLOW"; sed -i 's|for p in alt-ergo cvc4 cvc5 z3|for p in alt-ergo cvc5 z3|' "$tmp/mut"
expect_refused "$tmp/mut" "$JUSTFILE" "prover-dropped"
# 6. Zero-denominator guard softened.
mut "$WORKFLOW"; sed -i 's|if \[ "$n" -eq 0 \]|if [ "$n" -lt 0 ]|' "$tmp/mut"
expect_refused "$tmp/mut" "$JUSTFILE" "zero-denominator-softened"
# 7. Trace mutant no longer planted.
mut "$WORKFLOW"; sed -i "s|base / hops.max(1)|base / hops|" "$tmp/mut"
expect_refused "$tmp/mut" "$JUSTFILE" "trace-mutant-changed"
# 8. Trace mutant goal assertion dropped.
mut "$WORKFLOW"; sed -i "s|grep -q 'Goal Coma.vc_advance'|grep -q 'Goal'|" "$tmp/mut"
expect_refused "$tmp/mut" "$JUSTFILE" "trace-goal-dropped"
# 9. Luminance mutant dropped.
mut "$WORKFLOW"; sed -i "/plant luminance/d" "$tmp/mut"
expect_refused "$tmp/mut" "$JUSTFILE" "luminance-mutant-dropped"
# 10. Meets mutant weakened to the stated value.
mut "$WORKFLOW"; sed -i 's|LUMINANCE_SCALE / 21|LUMINANCE_SCALE / 20|' "$tmp/mut"
expect_refused "$tmp/mut" "$JUSTFILE" "meets-mutant-weakened"
# 11. Positive control dropped.
mut "$WORKFLOW"; sed -i 's|name: Positive control -- clean tree proves again after revert|name: Done|' "$tmp/mut"
expect_refused "$tmp/mut" "$JUSTFILE" "positive-control-dropped"
# 12. Kernel tests leg dropped.
mut "$WORKFLOW"; sed -i 's|run: cargo test -p idaptik-kernel --lib|run: true|' "$tmp/mut"
expect_refused "$tmp/mut" "$JUSTFILE" "kernel-tests-dropped"
# 13. Prove verdict swallowed.
mut "$WORKFLOW"; sed -i 's#cargo creusot --only prove --no-cache 2>&1 | tee prove.log#cargo creusot --only prove --no-cache 2>\&1 | tee prove.log || true#' "$tmp/mut"
expect_refused "$tmp/mut" "$JUSTFILE" "prove-swallowed"
# 14. continue-on-error added to the proof job.
mut "$WORKFLOW"; sed -i 's|    timeout-minutes: 45|    timeout-minutes: 45\n    continue-on-error: true|' "$tmp/mut"
expect_refused "$tmp/mut" "$JUSTFILE" "continue-on-error"
# 15. Checkout persists credentials.
mut "$WORKFLOW"; sed -i '0,/persist-credentials: false/{s//persist-credentials: true/}' "$tmp/mut"
# first occurrence is the ledgers job; flip the proof one too via count check below
sed -i 's|          persist-credentials: false|          persist-credentials: true|' "$tmp/mut"
expect_refused "$tmp/mut" "$JUSTFILE" "persisted-credentials"
# 16. Ledger denominator leg turned into a no-op.
mut "$WORKFLOW"; sed -i 's|proof-receipt -- creusot run prove.log|proof-receipt -- creusot inputs|' "$tmp/mut"
expect_refused "$tmp/mut" "$JUSTFILE" "ledger-denominator-dropped"
# 17. One prove leg allowed to trust a committed prover cache.
mut "$WORKFLOW"; sed -i '0,/--only prove --no-cache/s//--only prove/' "$tmp/mut"
expect_refused "$tmp/mut" "$JUSTFILE" "prover-cache-trusted"
# 18. Justfile fixture-tests wiring dropped.
mut "$JUSTFILE"; sed -i 's/ creusot-proof-gate-test//' "$tmp/mut"
expect_refused "$WORKFLOW" "$tmp/mut" "just-wiring-dropped"

echo "creusot-proof-gate control: $checks checks, $failures failures"
[ "$failures" -eq 0 ]
