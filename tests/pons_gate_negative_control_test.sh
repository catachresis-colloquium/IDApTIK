#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Negative controls for the Pons gate denominator
# (#296, Refs #296).
#
# The Pons row in docs/verification/negative-controls.md
# is claimed-unverified (PR #396): scripts/pons_scan.sh
# carries in-script positive/negative controls and
# tests/pons_scan_test.sh exercises the orchestration
# against a scanner double, but no control proves the CI
# gate itself still declares every leg it is supposed to
# run. Shrinking the path trigger (Rust changes no longer
# scanned), unpinning the scanner revision, renaming the
# check, dropping --locked from the scanner build/test,
# dropping --fail-on-skips, losing the tracked-vs-
# classified inventory comparison, or widening the
# workflow permissions would each silently shrink or
# green-wash the gate while the remaining legs stayed
# green: the vacuous-gate shape #296 exists to catch.
#
# Scope, stated plainly: this guards the declared
# denominator and failure propagation of
# .github/workflows/pons-scan.yml, the control and
# inventory legs of scripts/pons_scan.sh, and the
# pons-scan-test / pons-summary-test / pons-gate-test
# wiring in the justfile -- exactly the legs named in
# check_gate below, in order, under the exact check
# name, with the scanner pinned by full revision. It
# does NOT run pons: the dated passing receipt for the
# real scanner controls remains owed, and the inventory
# row is not moved by this suite alone.
#
# The checker is deliberately structural (bash + grep,
# no YAML parser dependency beyond what the repo already
# requires) and fail-closed: a shape it cannot recognise
# is a failure naming what it expected, never a pass.
# If a leg is legitimately restructured, update the
# expectations here in the same change -- that is the
# point.
set -u

cd "$(dirname "$0")/.." || exit 1
WORKFLOW=".github/workflows/pons-scan.yml"
SCRIPT="scripts/pons_scan.sh"
JUSTFILE="justfile"
for f in "$WORKFLOW" "$SCRIPT" "$JUSTFILE"; do
  [ -f "$f" ] || { echo "pons-gate control: $f not found" >&2; exit 2; }
done

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
checks=0
failures=0

# require_once <file> <fixed string> <label>
require_once() {
  n=$(grep -cF -- "$2" "$1" || true)
  if [ "$n" != "1" ]; then
    echo "FAIL: $3 must appear exactly once, found $n: $2" >&2
    return 1
  fi
}

# require_absent <file> <fixed string> <label>
require_absent() {
  if grep -qF -- "$2" "$1"; then
    echo "FAIL: $3 must not appear: $2" >&2
    return 1
  fi
}

# first_line <file> <fixed string>: line number or empty.
first_line() {
  grep -nF -- "$2" "$1" | head -1 | cut -d: -f1
}

# check_gate <pons-scan.yml> <pons_scan.sh> <justfile>:
# one FAIL line per violated expectation to stderr,
# return 1 if any fired; silent and 0 when the declared
# denominator and wiring are exactly as expected.
check_gate() {
  wf=$1
  script=$2
  just=$3
  bad=0

  # --- Workflow: trigger denominator, least privilege,
  # --- pinned scanner, exact check name, locked build,
  # --- provenance, scan, summary and evidence retention.
  require_once "$wf" 'name: Pons Rust Inventory' \
    "workflow name" || bad=1
  require_once "$wf" "      - 'crates/**'" \
    "crates path trigger" || bad=1
  require_once "$wf" "      - 'scripts/pons_scan.sh'" \
    "scan-script path trigger" || bad=1
  require_once "$wf" "      - '.github/workflows/pons-scan.yml'" \
    "workflow path trigger" || bad=1
  require_once "$wf" '  workflow_dispatch:' \
    "manual dispatch trigger" || bad=1
  require_once "$wf" '  contents: read' \
    "read-only contents permission" || bad=1
  require_absent "$wf" ': write' \
    "write permission" || bad=1
  require_once "$wf" \
    'PONS_REF: 84f58f910de7020b79450f2c2643599fe7760f73' \
    "scanner pinned by full revision" || bad=1
  require_once "$wf" "RUSTUP_TOOLCHAIN: 1.97.1" \
    "pinned Rust toolchain" || bad=1
  require_once "$wf" 'name: Pons first-party Rust evidence' \
    "Pons job name" || bad=1
  require_once "$wf" 'runs-on: ubuntu-24.04' \
    "Pons runner" || bad=1
  require_once "$wf" 'timeout-minutes: 25' \
    "Pons timeout" || bad=1
  require_once "$wf" \
    'test "$(git rev-parse HEAD)" = "$SOURCE_SHA"' \
    "checkout of the exact source SHA" || bad=1
  require_once "$wf" \
    'test "$(git -C "$tool" rev-parse HEAD)" = "$PONS_REF"' \
    "scanner checkout at the pinned revision" || bad=1
  require_once "$wf" 'cargo test --workspace --locked' \
    "scanner tests with locked dependencies" || bad=1
  require_once "$wf" 'cargo build --release --locked -p pons-cli' \
    "scanner build with locked dependencies" || bad=1
  require_once "$wf" 'pons --version' \
    "scanner version provenance" || bad=1
  require_once "$wf" 'pons catalogue > "$out/catalogue.txt"' \
    "scanner catalogue provenance" || bad=1
  require_once "$wf" './scripts/pons_scan.sh "$out"' \
    "scan invocation" || bad=1
  require_once "$wf" 'uses: actions/upload-artifact@v7.0.2' \
    "evidence artifact upload" || bad=1
  require_once "$wf" 'retention-days: 7' \
    "evidence retention" || bad=1
  require_once "$wf" 'if-no-files-found: warn' \
    "missing evidence warning" || bad=1
  require_absent "$wf" 'continue-on-error' \
    "continue-on-error" || bad=1

  # Workflow legs in order: exact checkout, pinned
  # scanner, locked test/build, scan, evidence upload.
  l_checkout=$(first_line "$wf" 'test "$(git rev-parse HEAD)" = "$SOURCE_SHA"')
  l_pin=$(first_line "$wf" 'test "$(git -C "$tool" rev-parse HEAD)" = "$PONS_REF"')
  l_test=$(first_line "$wf" 'cargo test --workspace --locked')
  l_build=$(first_line "$wf" 'cargo build --release --locked -p pons-cli')
  l_scan=$(first_line "$wf" './scripts/pons_scan.sh "$out"')
  l_upload=$(first_line "$wf" 'uses: actions/upload-artifact@v7.0.2')
  if [ -n "$l_checkout" ] && [ -n "$l_pin" ] && [ -n "$l_test" ] \
     && [ -n "$l_build" ] && [ -n "$l_scan" ] && [ -n "$l_upload" ]; then
    if ! [ "$l_checkout" -lt "$l_pin" ] \
       || ! [ "$l_pin" -lt "$l_test" ] \
       || ! [ "$l_test" -lt "$l_build" ] \
       || ! [ "$l_build" -lt "$l_scan" ] \
       || ! [ "$l_scan" -lt "$l_upload" ]; then
      echo "FAIL: Pons workflow legs out of order (checkout=$l_checkout pin=$l_pin test=$l_test build=$l_build scan=$l_scan upload=$l_upload)" >&2
      bad=1
    fi
  fi

  # --- Scan script: fail-closed shell, ledger first,
  # --- exhaustive inventory, planted controls before
  # --- the partition scans, no skipped/coverage-failed
  # --- file accepted, honest evidence boundary.
  require_once "$script" 'set -euo pipefail' \
    "fail-closed shell options" || bad=1
  require_once "$script" './scripts/creusot_ledger_check.sh all' \
    "ledger check before scanning" || bad=1
  require_once "$script" 'cmp "$out/tracked.txt" "$out/classified.txt"' \
    "tracked-vs-classified inventory comparison" || bad=1
  require_once "$script" 'git ls-files crates fuzz' \
    "tracked inventory includes fuzz targets" || bad=1
  require_once "$script" "printf 'fn f() { x = x; }\\n'" \
    "planted positive control" || bad=1
  require_once "$script" "printf 'fn f() { x = y; }\\n'" \
    "planted negative control" || bad=1
  require_once "$script" \
    '--rule self-assignment --format json \' \
    "control scan rule" || bad=1
  require_once "$script" \
    "jq -e '.findings | any(.rule_id == \"self-assignment\")'" \
    "positive control must yield a finding" || bad=1
  require_once "$script" \
    "jq -e '.findings | length == 0'" \
    "negative control must yield no finding" || bad=1
  require_once "$script" 'pons validate-report "$out/control-$control.json"' \
    "control report validation" || bad=1
  require_once "$script" \
    'pons scan "$out/$partition" --format json --no-speculative \' \
    "partition JSON scan" || bad=1
  require_once "$script" \
    'pons scan "$out/$partition" --format sarif --no-speculative \' \
    "partition SARIF scan" || bad=1
  # Both partition scans and the control scan fail on
  # skips: three occurrences, no fewer.
  n=$(grep -cF -- '--fail-on-skips' "$script" || true)
  if [ "$n" != "3" ]; then
    echo "FAIL: --fail-on-skips must appear exactly three times, found $n" >&2
    bad=1
  fi
  require_once "$script" \
    "'.scanned.files == \$n and (.scanned.skipped | length == 0) and" \
    "scanned-file denominator assertion" || bad=1
  require_once "$script" \
    "(.scanned.coverage_failures | length == 0)'" \
    "coverage-failure assertion" || bad=1
  require_once "$script" \
    'Heuristic scan evidence, not a correctness proof.' \
    "evidence boundary statement" || bad=1
  require_absent "$script" '|| true' \
    "swallowed scan failure" || bad=1

  # Script legs in order: ledger, inventory comparison,
  # controls, partition scans.
  l_ledger=$(first_line "$script" './scripts/creusot_ledger_check.sh all')
  l_cmp=$(first_line "$script" 'cmp "$out/tracked.txt" "$out/classified.txt"')
  l_pos=$(first_line "$script" "printf 'fn f() { x = x; }\\n'")
  l_part=$(first_line "$script" 'pons scan "$out/$partition" --format json --no-speculative \')
  if [ -n "$l_ledger" ] && [ -n "$l_cmp" ] && [ -n "$l_pos" ] \
     && [ -n "$l_part" ]; then
    if ! [ "$l_ledger" -lt "$l_cmp" ] \
       || ! [ "$l_cmp" -lt "$l_pos" ] \
       || ! [ "$l_pos" -lt "$l_part" ]; then
      echo "FAIL: Pons script legs out of order (ledger=$l_ledger cmp=$l_cmp positive=$l_pos partition=$l_part)" >&2
      bad=1
    fi
  fi

  # --- Justfile: the offline Pons suites and this suite
  # --- stay wired into the fixture lane.
  require_once "$just" 'pons-scan-test:' "pons-scan-test recipe" || bad=1
  require_once "$just" 'bash tests/pons_scan_test.sh' \
    "pons scan fixture recipe body" || bad=1
  require_once "$just" 'pons-summary-test:' "pons-summary-test recipe" || bad=1
  require_once "$just" 'bash tests/pons_summary_test.sh' \
    "pons summary fixture recipe body" || bad=1
  require_once "$just" 'pons-gate-test:' "pons-gate-test recipe" || bad=1
  require_once "$just" 'bash tests/pons_gate_negative_control_test.sh' \
    "pons-gate recipe body" || bad=1
  if ! grep -E '^fixture-tests:.*(^| )pons-gate-test( |$)' "$just" >/dev/null; then
    echo "FAIL: fixture-tests must include pons-gate-test" >&2
    bad=1
  fi
  if ! grep -E '^fixture-tests:.*(^| )pons-scan-test( |$)' "$just" >/dev/null; then
    echo "FAIL: fixture-tests must include pons-scan-test" >&2
    bad=1
  fi

  [ "$bad" = "0" ]
}

# expect_pass <label> <workflow> <script> <justfile>
expect_pass() {
  checks=$((checks + 1))
  if ! check_gate "$2" "$3" "$4" >"$tmp/out" 2>"$tmp/err"; then
    failures=$((failures + 1))
    echo "FAIL: $1 should pass but was refused:" >&2
    cat "$tmp/err" >&2
  fi
}

# expect_refuse <label> <workflow> <script> <justfile> <reason>
expect_refuse() {
  checks=$((checks + 1))
  if check_gate "$2" "$3" "$4" >"$tmp/out" 2>"$tmp/err"; then
    failures=$((failures + 1))
    echo "FAIL: $1 should be refused but passed" >&2
  elif ! grep -qF -- "$5" "$tmp/err"; then
    failures=$((failures + 1))
    echo "FAIL: $1 refused without naming '$5':" >&2
    cat "$tmp/err" >&2
  fi
}

# Paired positive: the gate as declared on main, with
# this suite wired in.
expect_pass "declared Pons gate" "$WORKFLOW" "$SCRIPT" "$JUSTFILE"

# Single-mutation negatives. Each mutant is a throwaway
# copy; the real files are never touched.
mutant() { # mutant <name> <sed-script> <wf|script|just>
  case "$3" in
    wf) sed "$2" "$WORKFLOW" > "$tmp/$1.yml"; echo "$tmp/$1.yml" ;;
    script) sed "$2" "$SCRIPT" > "$tmp/$1.sh"; echo "$tmp/$1.sh" ;;
    just) sed "$2" "$JUSTFILE" > "$tmp/$1.just"; echo "$tmp/$1.just" ;;
  esac
}

expect_refuse "crates path trigger dropped" \
  "$(mutant no-crates-path "s|- 'crates/\*\*'|- 'docs/**'|" wf)" \
  "$SCRIPT" "$JUSTFILE" "crates path trigger"
expect_refuse "scanner revision unpinned" \
  "$(mutant unpinned 's|PONS_REF: 84f58f910de7020b79450f2c2643599fe7760f73|PONS_REF: main|' wf)" \
  "$SCRIPT" "$JUSTFILE" "scanner pinned by full revision"
expect_refuse "check renamed" \
  "$(mutant renamed 's|name: Pons first-party Rust evidence|name: Pons|' wf)" \
  "$SCRIPT" "$JUSTFILE" "Pons job name"
expect_refuse "permissions widened" \
  "$(mutant write-perm 's|  contents: read|  contents: write|' wf)" \
  "$SCRIPT" "$JUSTFILE" "read-only contents permission"
expect_refuse "scanner tests unlocked" \
  "$(mutant unlocked-test 's|cargo test --workspace --locked|cargo test --workspace|' wf)" \
  "$SCRIPT" "$JUSTFILE" "scanner tests with locked dependencies"
expect_refuse "scanner build unlocked" \
  "$(mutant unlocked-build 's|cargo build --release --locked -p pons-cli|cargo build --release -p pons-cli|' wf)" \
  "$SCRIPT" "$JUSTFILE" "scanner build with locked dependencies"
expect_refuse "timeout dropped" \
  "$(mutant no-timeout 's|    timeout-minutes: 25|    # timeout removed|' wf)" \
  "$SCRIPT" "$JUSTFILE" "Pons timeout"
expect_refuse "continue-on-error added" \
  "$(mutant coe 's|    timeout-minutes: 25|    timeout-minutes: 25\n    continue-on-error: true|' wf)" \
  "$SCRIPT" "$JUSTFILE" "continue-on-error"
expect_refuse "evidence retention dropped" \
  "$(mutant no-retention 's|retention-days: 7|retention-days: 1|' wf)" \
  "$SCRIPT" "$JUSTFILE" "evidence retention"
expect_refuse "inventory comparison dropped" \
  "$WORKFLOW" \
  "$(mutant no-cmp 's|cmp "$out/tracked.txt" "$out/classified.txt"|true|' script)" \
  "$JUSTFILE" "tracked-vs-classified inventory comparison"
expect_refuse "fuzz targets dropped from tracked inventory" \
  "$WORKFLOW" \
  "$(mutant no-fuzz-scope 's|git ls-files crates fuzz|git ls-files crates|' script)" \
  "$JUSTFILE" "tracked inventory includes fuzz targets"
expect_refuse "positive control defused" \
  "$WORKFLOW" \
  "$(mutant defused "s|x = x|x = y|" script)" \
  "$JUSTFILE" "planted positive control"
expect_refuse "fail-on-skips dropped" \
  "$WORKFLOW" \
  "$(mutant no-fail-skips '0,/--fail-on-skips/s|--fail-on-skips|--allow-skips|' script)" \
  "$JUSTFILE" "--fail-on-skips must appear exactly three times"
expect_refuse "coverage assertion dropped" \
  "$WORKFLOW" \
  "$(mutant no-coverage "s|coverage_failures|coverage_notes|" script)" \
  "$JUSTFILE" "coverage-failure assertion"
expect_refuse "scan failure swallowed" \
  "$WORKFLOW" \
  "$(mutant swallowed 's|./scripts/creusot_ledger_check.sh all|./scripts/creusot_ledger_check.sh all \|\| true|' script)" \
  "$JUSTFILE" "swallowed scan failure"
expect_refuse "suite dropped from fixture-tests" \
  "$WORKFLOW" "$SCRIPT" \
  "$(mutant just-no-lane '/^fixture-tests:/s| pons-gate-test||' just)" \
  "fixture-tests must include pons-gate-test"
expect_refuse "scan fixture unwired" \
  "$WORKFLOW" "$SCRIPT" \
  "$(mutant just-no-scan 's|bash tests/pons_scan_test.sh|bash tests/pons_gate_negative_control_test.sh|' just)" \
  "pons scan fixture recipe body"

echo "pons-gate negative controls: $checks checks, $failures failures"
[ "$failures" = "0" ]
