#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Negative controls for the Creusot ledgers gate
# denominator (#296, Refs #296).
#
# The Creusot ledgers row in
# docs/verification/negative-controls.md is evidenced
# (fixture) on scripts/creusot_ledger_check.sh
# --self-test, but no control proves the required CI
# gate itself still declares every leg it is supposed
# to run: the ledgers job in creusot-proof.yml must
# keep its exact check name, carry no paths filter
# (or the required check silently never reports), run
# the self-test before the real `all` check (both
# arms, not one narrowed arm), and check out without
# persisted credentials; the script's bidirectional
# compare, zero-denominator refusal, explicit-path
# vendor exclusion, dispatch and self-test probe
# denominator (12 probes: 2 paired positives, 10
# mutants) must not shrink quietly. Dropping the
# self-test leg, narrowing `all` to one arm, renaming
# the check or softening the zero-denominator guard
# would each green-wash the gate while the remaining
# legs stayed green: the vacuous-gate shape #296
# exists to catch.
#
# Scope, stated plainly: this guards the declared
# denominator of the ledgers job in
# .github/workflows/creusot-proof.yml, of
# scripts/creusot_ledger_check.sh, and the
# creusot-ledgers-gate-test wiring in the justfile.
# It does NOT run the ledger checker against the real
# tree or either ledger: a CI receipt link remains
# owed, and the inventory row is not moved by this
# suite alone.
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
SCRIPT="scripts/creusot_ledger_check.sh"
JUSTFILE="justfile"
for f in "$WORKFLOW" "$SCRIPT" "$JUSTFILE"; do
  [ -f "$f" ] || { echo "creusot-ledgers-gate control: $f not found" >&2; exit 2; }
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

# check_gate <workflow> <script> <justfile>
check_gate() {
  wf=$1; script=$2; just=$3
  bad=0

  # --- Workflow frame: triggers without a paths
  # --- filter, read-only permissions.
  require_once "$wf" 'name: Creusot Proof' "workflow name" || bad=1
  require_once "$wf" '  pull_request:' "pull_request trigger" || bad=1
  require_once "$wf" '    branches: [main]' "push-to-main trigger" || bad=1
  require_count "$wf" 'paths:' 1 "paths: only in the no-filter warning comment" || bad=1
  if grep -qE '^[[:space:]]+paths:' "$wf"; then
    echo "FAIL: workflow must carry no paths filter (required check would never report)" >&2; bad=1
  fi
  require_once "$wf" '  contents: read' "read-only permissions" || bad=1
  require_absent "$wf" 'continue-on-error' "no continue-on-error" || bad=1

  # --- The ledgers job block alone, so legs borrowed
  # --- from the proof job cannot satisfy it.
  awk '/^  ledgers:$/{injob=1} /^  proof:$/{injob=0} injob' "$wf" > "$tmp/job"
  if [ ! -s "$tmp/job" ]; then
    echo "FAIL: ledgers job block not found" >&2; bad=1
  fi
  require_once "$tmp/job" '    name: Creusot ledgers' "exact required check name" || bad=1
  require_once "$tmp/job" '    runs-on: ubuntu-latest' "ledgers runner" || bad=1
  require_once "$tmp/job" '    timeout-minutes: 10' "ledgers timeout" || bad=1
  require_once "$tmp/job" '      - uses: actions/checkout@v7.0.1' "checkout leg" || bad=1
  require_once "$tmp/job" '          persist-credentials: false' \
    "checkout without persisted credentials" || bad=1
  require_once "$tmp/job" \
    '      - name: Gate controls (a gate that cannot fail is worse than no gate)' \
    "controls step name" || bad=1
  require_once "$tmp/job" '        run: ./scripts/creusot_ledger_check.sh --self-test' \
    "self-test leg" || bad=1
  require_once "$tmp/job" '      - name: Classification and proof-debt ledgers vs disk' \
    "real check step name" || bad=1
  require_once "$tmp/job" '        run: ./scripts/creusot_ledger_check.sh all' \
    "real check leg, both arms" || bad=1
  require_absent "$tmp/job" '|| true' "no swallowed verdict in ledgers job" || bad=1
  a=$(first_line "$tmp/job" 'run: ./scripts/creusot_ledger_check.sh --self-test')
  b=$(first_line "$tmp/job" 'run: ./scripts/creusot_ledger_check.sh all')
  if [ -z "$a" ] || [ -z "$b" ] || [ "$a" -ge "$b" ]; then
    echo "FAIL: self-test leg must run before the real check leg" >&2; bad=1
  fi

  # --- Script guards: strict mode, explicit-path
  # --- vendor exclusion, bidirectional compare with
  # --- zero-denominator refusal, both arm defaults.
  require_once "$script" 'set -euo pipefail' "strict mode" || bad=1
  require_once "$script" 'VENDOR_EXCLUDE="vendor/bevy_winit"' \
    "vendor exclusion by explicit path, never a wildcard" || bad=1
  require_once "$script" 'missing=$(comm -23 "$disk_f" "$ledger_f")' \
    "unledgered direction of the compare" || bad=1
  require_once "$script" 'extra=$(comm -13 "$disk_f" "$ledger_f")' \
    "orphan-row direction of the compare" || bad=1
  require_once "$script" 'die "$label: zero denominator' \
    "zero denominator is a failure, never an ok" || bad=1
  require_once "$script" 'die "$label: found 0 $what on disk' \
    "empty extractor against a non-empty ledger fails" || bad=1
  require_once "$script" 'die "$label: ledger and disk disagree' \
    "disagreement fails" || bad=1
  require_once "$script" 'say "$label: exact bijection over $n_disk $what. ok"' \
    "paired positive reports the denominator" || bad=1
  require_once "$script" \
    'local CLASS_TSV="${IDAPTIK_CLASS_TSV:-$REPO_DIR/crates/CREUSOT-CLASSIFICATION.tsv}"' \
    "classification ledger default" || bad=1
  require_once "$script" \
    'local DEBT_TSV="${IDAPTIK_DEBT_TSV:-$REPO_DIR/crates/CREUSOT-PROOF-DEBT.tsv}"' \
    "proof-debt ledger default" || bad=1

  # --- Self-test denominator: 12 probes, 2 paired
  # --- positives, 10 named mutants, failure fatal.
  n=$(grep -cF 'probe "' "$script" || true)
  if [ "$n" != 12 ]; then
    echo "FAIL: self-test must declare exactly 12 probes, found $n" >&2; bad=1
  fi
  n=$(grep -cF 'probe "positive control:' "$script" || true)
  if [ "$n" != 2 ]; then
    echo "FAIL: self-test must declare exactly 2 positive controls, found $n" >&2; bad=1
  fi
  n=$(grep -cF 'probe "mutant:' "$script" || true)
  if [ "$n" != 10 ]; then
    echo "FAIL: self-test must declare exactly 10 mutant controls, found $n" >&2; bad=1
  fi
  for p in \
    'positive control: unmodified tree is green" pass debt' \
    'mutant: new #[trusted] fn with no ledger row" fail debt' \
    'mutant: orphan row naming a fn that does not exist" fail debt' \
    'mutant: PD-06 deleted, next_u32 still uncontracted" fail debt' \
    'mutant: empty tree + empty ledger -> zero denominator" fail debt' \
    'mutant: a contract stripped -> fn becomes unledgered debt" fail debt' \
    'mutant: cfg attr stripped from the Hash impl -> row orphaned" fail debt' \
    'mutant: uncontracted fn after the cfg-out impl is still seen" fail debt' \
    'positive control: 1 file, 1 row, vendor held out" pass classification' \
    'mutant: unclassified .rs file added" fail classification' \
    'mutant: row naming a file that does not exist" fail classification' \
    'mutant: empty scan root -> zero denominator" fail classification'; do
    require_once "$script" "probe \"$p" "self-test probe: $p" || bad=1
  done
  require_once "$script" \
    '[ "$fail" -eq 0 ] || die "self-test: $fail control(s) did not behave as specified"' \
    "a misbehaving control fails the self-test" || bad=1

  # --- Dispatch: both arms under `all`, unknown
  # --- invocation refused with exit 2, never a pass.
  require_once "$script" '  classification) check_classification ;;' \
    "classification dispatch" || bad=1
  require_once "$script" '  debt)           check_debt ;;' "debt dispatch" || bad=1
  require_once "$script" '  all)            check_classification; check_debt ;;' \
    "all runs both arms" || bad=1
  require_once "$script" '  --self-test)    self_test ;;' "self-test dispatch" || bad=1
  require_once "$script" 'exit 2 ;;' "unknown invocation exits 2" || bad=1

  # --- Justfile wiring: this suite in fixture-tests.
  require_once "$just" 'creusot-ledgers-gate-test:' "creusot-ledgers-gate-test recipe" || bad=1
  require_once "$just" '    bash tests/creusot_ledgers_gate_negative_control_test.sh' \
    "recipe runs this suite" || bad=1
  if ! grep -E '^fixture-tests:.* creusot-ledgers-gate-test( |$)' "$just" >/dev/null; then
    echo "FAIL: fixture-tests must include creusot-ledgers-gate-test" >&2; bad=1
  fi

  return $bad
}

expect_ok() {
  checks=$((checks + 1))
  if ! check_gate "$1" "$2" "$3" 2>"$tmp/err"; then
    echo "FAIL: $4 should pass:" >&2; cat "$tmp/err" >&2; failures=$((failures + 1))
  else echo "ok: $4"; fi
}
# expect_refused <workflow> <script> <just> <label>
expect_refused() {
  checks=$((checks + 1))
  if check_gate "$1" "$2" "$3" 2>"$tmp/err"; then
    echo "FAIL: $4 mutant was accepted" >&2; failures=$((failures + 1))
  elif [ ! -s "$tmp/err" ]; then
    echo "FAIL: $4 mutant refused without a named reason" >&2; failures=$((failures + 1))
  else echo "ok: $4 refused ($(head -1 "$tmp/err"))"; fi
}

expect_ok "$WORKFLOW" "$SCRIPT" "$JUSTFILE" \
  "declared Creusot ledgers gate denominator"

mut() { cp "$1" "$tmp/mut"; }
# 1. Renamed required check.
mut "$WORKFLOW"; sed -i 's/name: Creusot ledgers/name: ledgers/' "$tmp/mut"
expect_refused "$tmp/mut" "$SCRIPT" "$JUSTFILE" "renamed-check"
# 2. Paths filter added.
mut "$WORKFLOW"; sed -i "s|  pull_request:|  pull_request:\n    paths: ['crates/**']|" "$tmp/mut"
expect_refused "$tmp/mut" "$SCRIPT" "$JUSTFILE" "paths-filter"
# 3. Self-test leg dropped.
mut "$WORKFLOW"; sed -i 's|run: ./scripts/creusot_ledger_check.sh --self-test|run: true|' "$tmp/mut"
expect_refused "$tmp/mut" "$SCRIPT" "$JUSTFILE" "self-test-dropped"
# 4. Real leg narrowed to one arm.
mut "$WORKFLOW"; sed -i 's|run: ./scripts/creusot_ledger_check.sh all|run: ./scripts/creusot_ledger_check.sh debt|' "$tmp/mut"
expect_refused "$tmp/mut" "$SCRIPT" "$JUSTFILE" "real-leg-narrowed"
# 5. continue-on-error added to the ledgers job.
mut "$WORKFLOW"; sed -i 's|    timeout-minutes: 10|    timeout-minutes: 10\n    continue-on-error: true|' "$tmp/mut"
expect_refused "$tmp/mut" "$SCRIPT" "$JUSTFILE" "continue-on-error"
# 6. Checkout persists credentials.
mut "$WORKFLOW"; sed -i '0,/persist-credentials: false/s//persist-credentials: true/' "$tmp/mut"
expect_refused "$tmp/mut" "$SCRIPT" "$JUSTFILE" "persisted-credentials"
# 7. Permissions widened.
mut "$WORKFLOW"; sed -i 's|  contents: read|  contents: write|' "$tmp/mut"
expect_refused "$tmp/mut" "$SCRIPT" "$JUSTFILE" "permissions-widened"
# 8. A mutant probe deleted.
mut "$SCRIPT"; sed -i '/probe "mutant: unclassified .rs file added"/d' "$tmp/mut"
expect_refused "$WORKFLOW" "$tmp/mut" "$JUSTFILE" "mutant-probe-deleted"
# 9. A paired positive deleted.
mut "$SCRIPT"; sed -i '/probe "positive control: 1 file, 1 row, vendor held out"/d' "$tmp/mut"
expect_refused "$WORKFLOW" "$tmp/mut" "$JUSTFILE" "positive-probe-deleted"
# 10. Zero-denominator guard softened.
mut "$SCRIPT"; sed -i 's|die "$label: zero denominator|say "$label: zero denominator|' "$tmp/mut"
expect_refused "$WORKFLOW" "$tmp/mut" "$JUSTFILE" "zero-denominator-softened"
# 11. Vendor exclusion widened to a wildcard.
mut "$SCRIPT"; sed -i 's|VENDOR_EXCLUDE="vendor/bevy_winit"|VENDOR_EXCLUDE="vendor/*"|' "$tmp/mut"
expect_refused "$WORKFLOW" "$tmp/mut" "$JUSTFILE" "vendor-exclusion-widened"
# 12. Compare made one-directional.
mut "$SCRIPT"; sed -i 's|missing=$(comm -23|missing=$(comm -13|' "$tmp/mut"
expect_refused "$WORKFLOW" "$tmp/mut" "$JUSTFILE" "compare-one-directional"
# 13. `all` drops the debt arm.
mut "$SCRIPT"; sed -i 's|all)            check_classification; check_debt ;;|all)            check_classification ;;|' "$tmp/mut"
expect_refused "$WORKFLOW" "$tmp/mut" "$JUSTFILE" "all-drops-debt-arm"
# 14. Unknown invocation passes.
mut "$SCRIPT"; sed -i 's|exit 2 ;;|exit 0 ;;|' "$tmp/mut"
expect_refused "$WORKFLOW" "$tmp/mut" "$JUSTFILE" "unknown-invocation-passes"
# 15. Misbehaving control no longer fatal.
mut "$SCRIPT"; sed -i '/control(s) did not behave/s/|| die.*/|| true/' "$tmp/mut"
expect_refused "$WORKFLOW" "$tmp/mut" "$JUSTFILE" "control-failure-not-fatal"
# 16. Justfile fixture-tests wiring dropped.
mut "$JUSTFILE"; sed -i 's/ creusot-ledgers-gate-test//' "$tmp/mut"
expect_refused "$WORKFLOW" "$SCRIPT" "$tmp/mut" "just-wiring-dropped"

echo "creusot-ledgers-gate control: $checks checks, $failures failures"
[ "$failures" -eq 0 ]
