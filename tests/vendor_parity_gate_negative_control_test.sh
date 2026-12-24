#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Negative controls for the vendor-parity gate
# denominator (#296, Refs #296).
#
# The vendor-parity row in
# docs/verification/negative-controls.md is evidenced
# (fixture) on tests/vendor_winit_check_test.sh, but no
# control proves the CI gate itself still declares every
# leg it is supposed to run, that the justfile recipes
# still run the fixture/parity/graph commands, or that
# the fixture suite still carries its full denominator.
# Dropping the graph leg, renaming the check, deleting
# the font-parser firing fixture, or swallowing a
# failure would each silently shrink or green-wash the
# gate while the remaining legs stayed green: the
# vacuous-gate shape #296 exists to catch.
#
# Scope, stated plainly: this guards the declared
# denominator of the vendor-parity job in
# .github/workflows/ci.yml, the vendor-winit-test /
# vendor-winit-check / vendor-parity-gate-test wiring in
# the justfile, and the case denominator of
# tests/vendor_winit_check_test.sh -- exactly the legs
# and cases named in check_gate below, in order, under
# the exact check name. It does NOT fetch the published
# crate, run parity, or resolve the graph: a CI receipt
# link remains owed, and the inventory row is not moved
# by this suite alone.
#
# The job legitimately contains three `|| true` steps
# (best-effort check-run publishing and lock-diff
# display) and `set +e` blocks whose rc is captured and
# re-exited. Those are pinned by exact count, not
# banned: a fourth swallowing step, or a dropped
# re-exit, is a refusal.
#
# The checker is deliberately structural (bash +
# grep/awk, no YAML parser dependency beyond what the
# repo already requires) and fail-closed: a shape it
# cannot recognise is a failure naming what it expected,
# never a pass. If a leg is legitimately restructured,
# update the expectations here in the same change --
# that is the point.
set -u

cd "$(dirname "$0")/.." || exit 1
WORKFLOW=".github/workflows/ci.yml"
JUSTFILE="justfile"
VENDOR_TEST="tests/vendor_winit_check_test.sh"
for f in "$WORKFLOW" "$JUSTFILE" "$VENDOR_TEST"; do
  [ -f "$f" ] || { echo "vendor-parity-gate control: $f not found" >&2; exit 2; }
done

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
checks=0
failures=0

# job_section <ci.yml>: the vendor-parity job only; the
# same line in another job does not count.
job_section() {
  awk '
    /^  [a-z][a-z0-9-]*:$/ {
      job = substr($0, 3, length($0) - 3)
      if (job == "vendor-parity") jobs++
    }
    job == "vendor-parity" { print }
    END { if (jobs != 1) exit 3 }
  ' "$1"
}

# require_count <file> <fixed string> <count> <label>
require_count() {
  n=$(grep -cF -- "$2" "$1" || true)
  if [ "$n" != "$3" ]; then
    echo "FAIL: $4 must appear exactly $3 time(s), found $n: $2" >&2
    return 1
  fi
}

# require_once <file> <fixed string> <label>
require_once() {
  require_count "$1" "$2" 1 "$3"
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

# check_gate <ci.yml> <justfile> <vendor test>: one FAIL
# line per violated expectation to stderr, return 1 if
# any fired; silent and 0 when the declared denominator
# and wiring are exactly as expected.
check_gate() {
  ci=$1
  just=$2
  vt=$3
  bad=0
  section="$tmp/job-section.yml"
  if ! job_section "$ci" > "$section"; then
    echo "FAIL: expected exactly one vendor-parity job in $ci" >&2
    return 1
  fi

  # --- CI job: exact name, permissions, provisioning,
  # --- fixture/parity/graph legs, rc re-exit, and only
  # --- the three declared best-effort swallowing steps.
  require_once "$section" \
    'name: vendor-parity (bevy_winit patch gate)' \
    "vendor-parity job name" || bad=1
  require_once "$section" 'timeout-minutes: 20' \
    "vendor-parity timeout" || bad=1
  require_once "$section" 'runs-on: ubuntu-latest' \
    "vendor-parity runner" || bad=1
  require_once "$section" '      contents: read' \
    "vendor-parity read-only contents permission" || bad=1
  require_once "$section" '      actions: read' \
    "vendor-parity read-only actions permission" || bad=1
  require_once "$section" '      checks: write' \
    "vendor-parity checks-write permission" || bad=1
  require_once "$section" \
    'git fetch --no-tags --depth=1 origin "$GITHUB_SHA"' \
    "checkout of the exact SHA" || bad=1
  require_once "$section" 'run: rustup show' \
    "pinned-toolchain provisioning" || bad=1
  require_once "$section" \
    '- name: Fixture self-test (clean + firing fixtures, no network)' \
    "fixture leg step name" || bad=1
  require_once "$section" \
    'run: bash tests/vendor_winit_check_test.sh' \
    "fixture leg" || bad=1
  require_once "$section" \
    '- name: Vendored copy matches the published crate' \
    "parity leg step name" || bad=1
  require_once "$section" \
    'bash scripts/vendor_bevy_winit_check.sh parity 2>&1 | tee /tmp/parity_out.txt' \
    "parity leg" || bad=1
  require_once "$section" 'rc=${PIPESTATUS[0]}' \
    "parity rc capture" || bad=1
  require_once "$section" \
    '- name: Font-parser-free graph with title-free CSD active' \
    "graph leg step name" || bad=1
  require_once "$section" \
    'bash scripts/vendor_bevy_winit_check.sh graph > /tmp/vendor-graph.log 2>&1' \
    "graph leg" || bad=1
  require_count "$section" 'exit "$rc"' 2 \
    "rc re-exit" || bad=1
  require_count "$section" '|| true' 3 \
    "declared best-effort swallowing steps" || bad=1
  require_absent "$section" 'continue-on-error' \
    "continue-on-error" || bad=1
  require_absent "$section" 'exit 0' \
    "hard-coded success exit" || bad=1

  # Legs in order: checkout, provisioning, fixture,
  # parity, graph. A reordered gate is a different gate.
  l_checkout=$(first_line "$section" 'git fetch --no-tags --depth=1 origin "$GITHUB_SHA"')
  l_rustup=$(first_line "$section" 'run: rustup show')
  l_fixture=$(first_line "$section" 'run: bash tests/vendor_winit_check_test.sh')
  l_parity=$(first_line "$section" 'bash scripts/vendor_bevy_winit_check.sh parity')
  l_graph=$(first_line "$section" 'bash scripts/vendor_bevy_winit_check.sh graph')
  if [ -n "$l_checkout" ] && [ -n "$l_rustup" ] \
     && [ -n "$l_fixture" ] && [ -n "$l_parity" ] \
     && [ -n "$l_graph" ]; then
    if ! [ "$l_checkout" -lt "$l_rustup" ] \
       || ! [ "$l_rustup" -lt "$l_fixture" ] \
       || ! [ "$l_fixture" -lt "$l_parity" ] \
       || ! [ "$l_parity" -lt "$l_graph" ]; then
      echo "FAIL: vendor-parity legs out of order (checkout=$l_checkout rustup=$l_rustup fixture=$l_fixture parity=$l_parity graph=$l_graph)" >&2
      bad=1
    fi
  fi

  # --- Justfile: fixture recipe, parity+graph check
  # --- recipe, and this suite in the offline lane.
  require_once "$just" 'vendor-winit-test:' \
    "vendor-winit-test recipe" || bad=1
  require_once "$just" \
    'bash tests/vendor_winit_check_test.sh' \
    "vendor-winit-test recipe body" || bad=1
  require_once "$just" 'vendor-winit-check:' \
    "vendor-winit-check recipe" || bad=1
  require_once "$just" \
    'bash scripts/vendor_bevy_winit_check.sh parity' \
    "vendor-winit-check parity leg" || bad=1
  require_once "$just" \
    'bash scripts/vendor_bevy_winit_check.sh graph' \
    "vendor-winit-check graph leg" || bad=1
  require_once "$just" 'vendor-parity-gate-test:' \
    "vendor-parity-gate-test recipe" || bad=1
  require_once "$just" \
    'bash tests/vendor_parity_gate_negative_control_test.sh' \
    "vendor-parity-gate recipe body" || bad=1
  if ! grep -E '^fixture-tests:.*(^| )vendor-winit-test( |$)' "$just" >/dev/null; then
    echo "FAIL: fixture-tests must include vendor-winit-test" >&2
    bad=1
  fi
  if ! grep -E '^fixture-tests:.*(^| )vendor-parity-gate-test( |$)' "$just" >/dev/null; then
    echo "FAIL: fixture-tests must include vendor-parity-gate-test" >&2
    bad=1
  fi

  # --- Fixture suite denominator: 11 expect_pass cases
  # --- and 19 expect_fail cases (18 at line start plus
  # --- the looped annotation case), with the load-
  # --- bearing cases named. Deleting or renaming one
  # --- shrinks the denominator silently.
  n_pass=$(grep -cE '^expect_pass ' "$vt" || true)
  if [ "$n_pass" != "11" ]; then
    echo "FAIL: fixture expect_pass denominator must be 11, found $n_pass" >&2
    bad=1
  fi
  n_fail=$(grep -cE '^[[:space:]]*expect_fail ' "$vt" || true)
  if [ "$n_fail" != "19" ]; then
    echo "FAIL: fixture expect_fail denominator must be 19, found $n_fail" >&2
    bad=1
  fi
  require_once "$vt" \
    'expect_pass "vendored copy matches the published crate"' \
    "clean fixture paired positive" || bad=1
  require_once "$vt" \
    'expect_fail "source drift is rejected"' \
    "source-drift firing fixture" || bad=1
  require_once "$vt" \
    'expect_fail "a nested src/Cargo.lock is still drift"' \
    "nested-lock firing fixture" || bad=1
  require_once "$vt" \
    'expect_fail "manifest drift beyond the split is rejected"' \
    "manifest-drift firing fixture" || bad=1
  require_once "$vt" \
    'expect_fail "missing tar fails parity"' \
    "missing-tar firing fixture" || bad=1
  require_once "$vt" \
    'expect_fail "missing jq fails watch"' \
    "missing-jq firing fixture" || bad=1
  require_once "$vt" \
    'expect_fail "a notitle feature upstream triggers retirement"' \
    "retirement firing fixture" || bad=1
  require_once "$vt" \
    'expect_fail "missing cargo fails graph"' \
    "missing-cargo firing fixture" || bad=1
  require_once "$vt" \
    'expect_pass "title-free CSD alone is accepted"' \
    "title-free CSD paired positive" || bad=1
  require_once "$vt" \
    'expect_fail "titled wayland-csd-adwaita is rejected"' \
    "titled-CSD firing fixture" || bad=1
  require_once "$vt" \
    'expect_fail "absent CSD feature is rejected"' \
    "absent-CSD firing fixture" || bad=1
  require_once "$vt" \
    'expect_fail "a bevy_winit with no resolved node is rejected"' \
    "no-node firing fixture" || bad=1
  require_once "$vt" \
    'expect_fail "font-parser crates back in the graph are rejected"' \
    "font-parser firing fixture" || bad=1
  require_once "$vt" \
    "expect_pass 'metadata is requested with the lockfile enforced'" \
    "locked-metadata paired positive" || bad=1
  require_once "$vt" \
    'set -euo pipefail' \
    "fixture suite fail-closed shell options" || bad=1

  [ "$bad" = "0" ]
}

# expect_pass <label> <ci.yml> <justfile> <vendor test>
expect_pass() {
  checks=$((checks + 1))
  if ! check_gate "$2" "$3" "$4" >"$tmp/out" 2>"$tmp/err"; then
    failures=$((failures + 1))
    echo "FAIL: $1 should pass but was refused:" >&2
    cat "$tmp/err" >&2
  fi
}

# expect_refuse <label> <ci.yml> <justfile> <vt> <reason>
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

# Paired positive: the gate as declared on main.
expect_pass "declared vendor-parity gate" \
  "$WORKFLOW" "$JUSTFILE" "$VENDOR_TEST"

# Single-mutation negatives. Each mutant is a throwaway
# copy; the real files are never touched.
mutant() { # mutant <name> <sed-script> <ci|just|vt>
  case "$3" in
    ci)   sed "$2" "$WORKFLOW" > "$tmp/$1.yml";  echo "$tmp/$1.yml" ;;
    just) sed "$2" "$JUSTFILE" > "$tmp/$1.just"; echo "$tmp/$1.just" ;;
    vt)   sed "$2" "$VENDOR_TEST" > "$tmp/$1.sh"; echo "$tmp/$1.sh" ;;
  esac
}

expect_refuse "fixture leg dropped" \
  "$(mutant no-fixture 's|run: bash tests/vendor_winit_check_test.sh|run: true|' ci)" \
  "$JUSTFILE" "$VENDOR_TEST" "fixture leg"
expect_refuse "parity leg dropped" \
  "$(mutant no-parity 's|bash scripts/vendor_bevy_winit_check.sh parity|true # parity|' ci)" \
  "$JUSTFILE" "$VENDOR_TEST" "parity leg"
expect_refuse "graph leg dropped" \
  "$(mutant no-graph 's|bash scripts/vendor_bevy_winit_check.sh graph|true # graph|' ci)" \
  "$JUSTFILE" "$VENDOR_TEST" "graph leg"
expect_refuse "renamed check" \
  "$(mutant renamed 's|name: vendor-parity (bevy_winit patch gate)|name: vendor-parity|' ci)" \
  "$JUSTFILE" "$VENDOR_TEST" "vendor-parity job name"
expect_refuse "dropped toolchain provisioning" \
  "$(mutant no-rustup 's|run: rustup show|run: true|g' ci)" \
  "$JUSTFILE" "$VENDOR_TEST" "pinned-toolchain provisioning"
expect_refuse "checkout not at the exact SHA" \
  "$(mutant no-sha 's|git fetch --no-tags --depth=1 origin "$GITHUB_SHA"|git fetch --no-tags origin main|g' ci)" \
  "$JUSTFILE" "$VENDOR_TEST" "checkout of the exact SHA"
expect_refuse "continue-on-error added" \
  "$(mutant coe 's|    timeout-minutes: 20|    timeout-minutes: 20\n    continue-on-error: true|' ci)" \
  "$JUSTFILE" "$VENDOR_TEST" "continue-on-error"
expect_refuse "timeout dropped" \
  "$(mutant no-timeout 's|    timeout-minutes: 20|    # timeout removed|g' ci)" \
  "$JUSTFILE" "$VENDOR_TEST" "vendor-parity timeout"
expect_refuse "extra swallowing step added" \
  "$(mutant extra-swallow 's|run: bash tests/vendor_winit_check_test.sh|run: bash tests/vendor_winit_check_test.sh \|\| true|' ci)" \
  "$JUSTFILE" "$VENDOR_TEST" "declared best-effort swallowing steps"
expect_refuse "rc re-exit dropped" \
  "$(mutant no-reexit 's|exit "$rc"|true|g' ci)" \
  "$JUSTFILE" "$VENDOR_TEST" "rc re-exit"
expect_refuse "justfile graph leg dropped" \
  "$WORKFLOW" \
  "$(mutant just-no-graph 's|bash scripts/vendor_bevy_winit_check.sh graph|true # graph|' just)" \
  "$VENDOR_TEST" "vendor-winit-check graph leg"
expect_refuse "suite dropped from fixture-tests" \
  "$WORKFLOW" \
  "$(mutant just-no-lane 's| fixtures-must-test vendor-parity-gate-test| fixtures-must-test|' just)" \
  "$VENDOR_TEST" "fixture-tests must include vendor-parity-gate-test"
expect_refuse "clean fixture positive removed" \
  "$WORKFLOW" "$JUSTFILE" \
  "$(mutant vt-no-clean 's|expect_pass "vendored copy matches the published crate"|expect_pass "vendored copy"|' vt)" \
  "clean fixture paired positive"
expect_refuse "font-parser firing fixture removed" \
  "$WORKFLOW" "$JUSTFILE" \
  "$(mutant vt-no-font 's|expect_fail "font-parser crates back in the graph are rejected"|expect_fail "font-parser crates"|' vt)" \
  "font-parser firing fixture"
expect_refuse "missing-cargo firing fixture removed" \
  "$WORKFLOW" "$JUSTFILE" \
  "$(mutant vt-no-cargo 's|expect_fail "missing cargo fails graph"|expect_fail "missing cargo"|' vt)" \
  "missing-cargo firing fixture"
expect_refuse "fixture denominator shrunk" \
  "$WORKFLOW" "$JUSTFILE" \
  "$(mutant vt-shrunk 's|^expect_pass "yanked split releases are ignored"|# expect_pass "yanked split releases are ignored"|' vt)" \
  "fixture expect_pass denominator"

echo "vendor-parity-gate negative controls: $checks checks, $failures failures"
[ "$failures" = "0" ]
