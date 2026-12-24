#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Negative controls for the supply-chain gate denominator
# (#296, Refs #296).
#
# The supply-chain row in
# docs/verification/negative-controls.md is
# claimed-unverified: tests/supply_chain_banned_crate_test.sh
# (just supply-chain-test) proves real cargo-deny rejects
# banned crates, but its harness was simulated only at merge
# and no control proves the CI gate itself still declares
# every leg it is supposed to run. Dropping --locked or the
# 0.20.2 pin (an unpinned deny), narrowing the check to one
# leg (e.g. `cargo deny check bans`), renaming the check,
# losing the pinned-toolchain provisioning, or swallowing
# the captured exit code would each silently shrink or
# green-wash the gate while the remaining legs stayed
# green: the vacuous-gate shape #296 exists to catch.
#
# Scope, stated plainly: this guards the declared
# denominator and failure propagation of the supply-chain
# job in .github/workflows/ci.yml and the supply-chain /
# supply-chain-test / fixture-tests wiring in the justfile
# -- exactly the legs named in check_gate below, in order,
# under the exact check name, with the cargo-deny exit code
# captured via PIPESTATUS and re-exited. It does NOT run
# cargo-deny: the first real cargo-deny receipt (just
# supply-chain-test on a machine with the pinned binary)
# remains owed, and the inventory row is not moved by this
# suite alone.
#
# The checker is deliberately structural (bash + grep/awk,
# no YAML parser dependency beyond what the repo already
# requires) and fail-closed: a shape it cannot recognise is
# a failure naming what it expected, never a pass. If a leg
# is legitimately restructured, update the expectations
# here in the same change -- that is the point.
set -u

cd "$(dirname "$0")/.." || exit 1
WORKFLOW=".github/workflows/ci.yml"
JUSTFILE="justfile"
[ -f "$WORKFLOW" ] || { echo "supply-chain-gate control: $WORKFLOW not found" >&2; exit 2; }
[ -f "$JUSTFILE" ] || { echo "supply-chain-gate control: $JUSTFILE not found" >&2; exit 2; }

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
checks=0
failures=0

# job_section <ci.yml>: the supply-chain job only; the same
# line in another job does not count.
job_section() {
  awk '
    /^  [a-z][a-z0-9-]*:$/ {
      job = substr($0, 3, length($0) - 3)
      if (job == "supply-chain") jobs++
    }
    job == "supply-chain" { print }
    END { if (jobs != 1) exit 3 }
  ' "$1"
}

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

# check_gate <ci.yml> <justfile>: one FAIL line per violated
# expectation to stderr, return 1 if any fired; silent and
# 0 when the declared denominator and wiring are exactly as
# expected.
check_gate() {
  ci=$1
  just=$2
  bad=0
  section="$tmp/job-section.yml"
  if ! job_section "$ci" > "$section"; then
    echo "FAIL: expected exactly one supply-chain job in $ci" >&2
    return 1
  fi

  # --- CI job: exact name, provisioning, pinned install,
  # --- the full check itself, exit-code capture and
  # --- re-exit, nothing swallowed.
  require_once "$section" 'name: supply-chain (cargo-deny)' \
    "supply-chain job name" || bad=1
  require_once "$section" 'timeout-minutes: 25' \
    "supply-chain timeout" || bad=1
  require_once "$section" 'runs-on: ubuntu-latest' \
    "supply-chain runner" || bad=1
  require_once "$section" \
    'git fetch --no-tags --depth=1 origin "$GITHUB_SHA"' \
    "checkout of the exact SHA" || bad=1
  require_once "$section" 'run: rustup show' \
    "pinned-toolchain provisioning" || bad=1
  require_once "$section" \
    'cargo install cargo-deny --version 0.20.2 --locked' \
    "pinned cargo-deny install" || bad=1
  require_once "$section" \
    '- name: Check advisories, dependencies, licences, and sources' \
    "supply-chain step name" || bad=1
  require_once "$section" \
    'cargo deny check --hide-inclusion-graph 2>&1 | tee /tmp/deny_out.txt' \
    "full cargo-deny check" || bad=1
  require_once "$section" 'rc=${PIPESTATUS[0]}' \
    "cargo-deny exit-code capture" || bad=1
  require_once "$section" 'if [ "$rc" -ne 0 ]; then' \
    "failure branch on captured rc" || bad=1
  require_once "$section" 'exit "$rc"' \
    "re-exit with the cargo-deny exit code" || bad=1
  require_absent "$section" 'continue-on-error' \
    "continue-on-error" || bad=1
  require_absent "$section" 'cargo deny check bans' \
    "narrowed cargo-deny check" || bad=1
  require_absent "$section" 'exit 0' \
    "hard-coded success exit" || bad=1

  # Legs in order: checkout, provisioning, install, check,
  # capture, re-exit. A reordered gate (check before the
  # pinned install) is a different gate.
  l_checkout=$(first_line "$section" 'git fetch --no-tags --depth=1 origin "$GITHUB_SHA"')
  l_rustup=$(first_line "$section" 'run: rustup show')
  l_install=$(first_line "$section" 'cargo install cargo-deny --version 0.20.2 --locked')
  l_check=$(first_line "$section" 'cargo deny check --hide-inclusion-graph')
  l_rc=$(first_line "$section" 'rc=${PIPESTATUS[0]}')
  l_exit=$(first_line "$section" 'exit "$rc"')
  if [ -n "$l_checkout" ] && [ -n "$l_rustup" ] && [ -n "$l_install" ] \
     && [ -n "$l_check" ] && [ -n "$l_rc" ] && [ -n "$l_exit" ]; then
    if ! [ "$l_checkout" -lt "$l_rustup" ] \
       || ! [ "$l_rustup" -lt "$l_install" ] \
       || ! [ "$l_install" -lt "$l_check" ] \
       || ! [ "$l_check" -lt "$l_rc" ] \
       || ! [ "$l_rc" -lt "$l_exit" ]; then
      echo "FAIL: supply-chain legs out of order (checkout=$l_checkout rustup=$l_rustup install=$l_install check=$l_check rc=$l_rc exit=$l_exit)" >&2
      bad=1
    fi
  fi

  # --- Justfile: local recipes keep the same denominator,
  # --- and this suite stays in the offline fixture lane.
  require_once "$just" 'supply-chain:' "supply-chain recipe" || bad=1
  require_once "$just" 'supply-chain-test:' \
    "supply-chain-test recipe" || bad=1
  require_once "$just" 'bash tests/supply_chain_banned_crate_test.sh' \
    "real-cargo-deny negative-control recipe body" || bad=1
  require_once "$just" \
    'bash tests/supply_chain_gate_negative_control_test.sh' \
    "supply-chain-gate recipe body" || bad=1
  if ! grep -E '^fixture-tests:.*(^| )supply-chain-gate-test( |$)' "$just" >/dev/null; then
    echo "FAIL: fixture-tests must include supply-chain-gate-test" >&2
    bad=1
  fi
  # supply-chain body: the recipe line after 'supply-chain:'
  # must be the full check, not a narrowed leg.
  if ! awk '/^supply-chain:$/{getline; print; exit}' "$just" \
       | grep -qF 'cargo deny check --hide-inclusion-graph'; then
    echo "FAIL: supply-chain recipe body must be 'cargo deny check --hide-inclusion-graph'" >&2
    bad=1
  fi

  [ "$bad" = "0" ]
}

# expect_pass <label> <ci.yml> <justfile>
expect_pass() {
  checks=$((checks + 1))
  if ! check_gate "$2" "$3" >"$tmp/out" 2>"$tmp/err"; then
    failures=$((failures + 1))
    echo "FAIL: $1 should pass but was refused:" >&2
    cat "$tmp/err" >&2
  fi
}

# expect_refuse <label> <ci.yml> <justfile> <named reason>
expect_refuse() {
  checks=$((checks + 1))
  if check_gate "$2" "$3" >"$tmp/out" 2>"$tmp/err"; then
    failures=$((failures + 1))
    echo "FAIL: $1 should be refused but passed" >&2
  elif ! grep -qF -- "$4" "$tmp/err"; then
    failures=$((failures + 1))
    echo "FAIL: $1 refused without naming '$4':" >&2
    cat "$tmp/err" >&2
  fi
}

# Paired positive: the gate as declared on main.
expect_pass "declared supply-chain gate" "$WORKFLOW" "$JUSTFILE"

# Single-mutation negatives. Each mutant is a throwaway
# copy; the real files are never touched.
mutant() { # mutant <name> <sed-script> <ci|just>
  if [ "$3" = "ci" ]; then
    sed "$2" "$WORKFLOW" > "$tmp/$1.yml"
    echo "$tmp/$1.yml"
  else
    sed "$2" "$JUSTFILE" > "$tmp/$1.just"
    echo "$tmp/$1.just"
  fi
}

expect_refuse "dropped --locked (unpinned deny)" \
  "$(mutant no-locked 's|cargo install cargo-deny --version 0.20.2 --locked|cargo install cargo-deny --version 0.20.2|' ci)" \
  "$JUSTFILE" "pinned cargo-deny install"
expect_refuse "version pin dropped" \
  "$(mutant no-version 's|cargo install cargo-deny --version 0.20.2 --locked|cargo install cargo-deny --locked|' ci)" \
  "$JUSTFILE" "pinned cargo-deny install"
expect_refuse "check narrowed to bans leg" \
  "$(mutant narrowed 's|cargo deny check --hide-inclusion-graph|cargo deny check bans --hide-inclusion-graph|' ci)" \
  "$JUSTFILE" "full cargo-deny check"
expect_refuse "renamed check" \
  "$(mutant renamed 's|name: supply-chain (cargo-deny)|name: supply-chain|' ci)" \
  "$JUSTFILE" "supply-chain job name"
expect_refuse "dropped toolchain provisioning" \
  "$(mutant no-rustup 's|run: rustup show|run: true|' ci)" \
  "$JUSTFILE" "pinned-toolchain provisioning"
expect_refuse "checkout not at the exact SHA" \
  "$(mutant no-sha 's|git fetch --no-tags --depth=1 origin "$GITHUB_SHA"|git fetch --no-tags origin main|' ci)" \
  "$JUSTFILE" "checkout of the exact SHA"
expect_refuse "exit code not captured" \
  "$(mutant no-rc 's|rc=${PIPESTATUS\[0\]}|rc=0|' ci)" \
  "$JUSTFILE" "cargo-deny exit-code capture"
expect_refuse "hard-coded success exit" \
  "$(mutant exit-zero 's|exit "$rc"|exit 0|' ci)" \
  "$JUSTFILE" "re-exit with the cargo-deny exit code"
expect_refuse "continue-on-error added" \
  "$(mutant coe 's|    timeout-minutes: 25|    timeout-minutes: 25\n    continue-on-error: true|' ci)" \
  "$JUSTFILE" "continue-on-error"
expect_refuse "timeout dropped" \
  "$(mutant no-timeout 's|    timeout-minutes: 25|    # timeout removed|' ci)" \
  "$JUSTFILE" "supply-chain timeout"
expect_refuse "supply-chain recipe narrowed" \
  "$WORKFLOW" \
  "$(mutant just-narrowed '/^supply-chain:$/{n;s|cargo deny check --hide-inclusion-graph|cargo deny check bans|}' just)" \
  "supply-chain recipe body"
expect_refuse "suite dropped from fixture-tests" \
  "$WORKFLOW" \
  "$(mutant just-no-lane 's| fixtures-must-test supply-chain-gate-test| fixtures-must-test|' just)" \
  "fixture-tests must include supply-chain-gate-test"
expect_refuse "real-cargo-deny suite unwired" \
  "$WORKFLOW" \
  "$(mutant just-no-sctest 's|bash tests/supply_chain_banned_crate_test.sh|bash tests/supply_chain_gate_negative_control_test.sh|' just)" \
  "real-cargo-deny negative-control recipe body"

echo "supply-chain-gate negative controls: $checks checks, $failures failures"
[ "$failures" = "0" ]
