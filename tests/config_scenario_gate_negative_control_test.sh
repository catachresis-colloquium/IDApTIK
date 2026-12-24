#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Negative controls for the config-scenario-check gate
# denominator (#296, Refs #296).
#
# The config-scenario-check row in
# docs/verification/negative-controls.md is evidenced
# (fixture) on its Nickel negative fixtures, but no control
# proves the CI gate itself still declares every leg it is
# supposed to run. This job carries three gates, not one:
# the scenario round-trip, the brand-token drift gate and
# the proof-ledger gate. Dropping the brand or
# proof-ledger step, unpinning just or nickel, renaming
# the check, losing the pinned-toolchain provisioning, or
# softening a justfile recipe (a bad-fixture loop removed,
# a missing-nickel guard turned into a skip, the
# `# expect:` reason check dropped) would each silently
# shrink or green-wash the gate while the remaining legs
# stayed green: the vacuous-gate shape #296 exists to
# catch.
#
# Scope, stated plainly: this guards the declared
# denominator of the config-scenario-check job in
# .github/workflows/ci.yml and the config-scenario-check /
# brand-check / proof-ledger-check / fixture-tests wiring
# in the justfile -- exactly the legs named in check_gate
# below, in order, under the exact check name. It does NOT
# run nickel or cargo: the fixture receipts themselves and
# a CI receipt link remain owed, and the inventory row is
# not moved by this suite alone.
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
[ -f "$WORKFLOW" ] || { echo "config-scenario-gate control: $WORKFLOW not found" >&2; exit 2; }
[ -f "$JUSTFILE" ] || { echo "config-scenario-gate control: $JUSTFILE not found" >&2; exit 2; }

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
checks=0
failures=0

# job_section <ci.yml>: the config-scenario-check job
# only; the same line in another job does not count.
job_section() {
  awk '
    /^  [a-z][a-z0-9-]*:$/ {
      job = substr($0, 3, length($0) - 3)
      if (job == "config-scenario-check") jobs++
    }
    job == "config-scenario-check" { print }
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

# require_count <file> <fixed string> <count> <label>
require_count() {
  n=$(grep -cF -- "$2" "$1" || true)
  if [ "$n" != "$3" ]; then
    echo "FAIL: $4 must appear exactly $3 times, found $n: $2" >&2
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

# check_gate <ci.yml> <justfile>: one FAIL line per
# violated expectation to stderr, return 1 if any fired;
# silent and 0 when the declared denominator and wiring
# are exactly as expected.
check_gate() {
  ci=$1
  just=$2
  bad=0
  section="$tmp/job-section.yml"
  if ! job_section "$ci" > "$section"; then
    echo "FAIL: expected exactly one config-scenario-check job in $ci" >&2
    return 1
  fi

  # --- CI job: exact name, provisioning, pinned installs,
  # --- the three gate legs, nothing swallowed.
  require_once "$section" \
    'name: config-scenario-check (Nickel negative fixtures + round-trip)' \
    "config-scenario-check job name" || bad=1
  require_once "$section" 'timeout-minutes: 30' \
    "config-scenario-check timeout" || bad=1
  require_once "$section" 'runs-on: ubuntu-latest' \
    "config-scenario-check runner" || bad=1
  require_once "$section" 'contents: read' \
    "config-scenario-check read-only contents permission" || bad=1
  require_once "$section" \
    'git fetch --no-tags --depth=1 origin "$GITHUB_SHA"' \
    "checkout of the exact SHA" || bad=1
  require_once "$section" 'run: rustup show' \
    "pinned-toolchain provisioning" || bad=1
  require_once "$section" \
    'cargo install just --version 1.46.0 --locked' \
    "pinned just install" || bad=1
  require_once "$section" \
    'cargo install nickel-lang-cli --version 1.16.0 --locked' \
    "pinned nickel install" || bad=1
  require_once "$section" '- name: just config-scenario-check' \
    "scenario leg step name" || bad=1
  require_once "$section" 'run: just config-scenario-check' \
    "scenario leg" || bad=1
  require_once "$section" '- name: just brand-check' \
    "brand leg step name" || bad=1
  require_once "$section" 'run: just brand-check' \
    "brand leg" || bad=1
  require_once "$section" '- name: just proof-ledger-check' \
    "proof-ledger leg step name" || bad=1
  require_once "$section" 'run: just proof-ledger-check' \
    "proof-ledger leg" || bad=1
  require_absent "$section" 'continue-on-error' \
    "continue-on-error" || bad=1
  require_absent "$section" '|| true' \
    "swallowed failure" || bad=1
  require_absent "$section" 'exit 0' \
    "hard-coded success exit" || bad=1

  # Legs in order: checkout, provisioning, installs, then
  # scenario, brand, proof-ledger. A reordered gate (a leg
  # before the pinned installs) is a different gate.
  l_checkout=$(first_line "$section" 'git fetch --no-tags --depth=1 origin "$GITHUB_SHA"')
  l_rustup=$(first_line "$section" 'run: rustup show')
  l_just=$(first_line "$section" 'cargo install just --version 1.46.0 --locked')
  l_nickel=$(first_line "$section" 'cargo install nickel-lang-cli --version 1.16.0 --locked')
  l_scenario=$(first_line "$section" 'run: just config-scenario-check')
  l_brand=$(first_line "$section" 'run: just brand-check')
  l_ledger=$(first_line "$section" 'run: just proof-ledger-check')
  if [ -n "$l_checkout" ] && [ -n "$l_rustup" ] && [ -n "$l_just" ] \
     && [ -n "$l_nickel" ] && [ -n "$l_scenario" ] && [ -n "$l_brand" ] \
     && [ -n "$l_ledger" ]; then
    if ! [ "$l_checkout" -lt "$l_rustup" ] \
       || ! [ "$l_rustup" -lt "$l_just" ] \
       || ! [ "$l_just" -lt "$l_nickel" ] \
       || ! [ "$l_nickel" -lt "$l_scenario" ] \
       || ! [ "$l_scenario" -lt "$l_brand" ] \
       || ! [ "$l_brand" -lt "$l_ledger" ]; then
      echo "FAIL: config-scenario-check legs out of order (checkout=$l_checkout rustup=$l_rustup just=$l_just nickel=$l_nickel scenario=$l_scenario brand=$l_brand ledger=$l_ledger)" >&2
      bad=1
    fi
  fi

  # --- Justfile: the three recipes keep the same
  # --- denominator locally, and this suite stays in the
  # --- offline fixture lane.
  require_once "$just" 'config-scenario-check:' \
    "config-scenario-check recipe" || bad=1
  require_once "$just" 'brand-check:' \
    "brand-check recipe" || bad=1
  require_once "$just" 'proof-ledger-check:' \
    "proof-ledger-check recipe" || bad=1
  require_once "$just" 'config-scenario-gate-test:' \
    "config-scenario-gate-test recipe" || bad=1
  require_once "$just" \
    'bash tests/config_scenario_gate_negative_control_test.sh' \
    "config-scenario-gate recipe body" || bad=1
  if ! grep -E '^fixture-tests:.*(^| )config-scenario-gate-test( |$)' "$just" >/dev/null; then
    echo "FAIL: fixture-tests must include config-scenario-gate-test" >&2
    bad=1
  fi

  # Scenario recipe: both good exports, the Rust
  # round-trip, and every bad fixture rejected (with the
  # named reason for the power fixtures).
  require_once "$just" \
    'nickel export config/ghost_lobby_scenario.ncl --format json' \
    "scenario export" || bad=1
  require_once "$just" \
    'nickel export config/scenario-fixtures/good_power.ncl --format json' \
    "good power fixture export" || bad=1
  require_once "$just" \
    'cargo test -q -p idaptik-core nickel_scenario_round_trips_and_validates -- --ignored' \
    "scenario round-trip test" || bad=1
  require_once "$just" 'for f in config/scenario-fixtures/bad_*.ncl' \
    "scenario bad-fixture loop" || bad=1
  require_once "$just" \
    'echo "FAIL: $f exported but the contract should reject it"; exit 1;' \
    "scenario bad-fixture refusal" || bad=1

  # Brand and proof-ledger recipes: a missing nickel is a
  # failure in both, never a skip.
  require_count "$just" \
    '@command -v nickel >/dev/null 2>&1 || { echo "nickel is not installed: run '\''just setup'\''" >&2; exit 1; }' \
    3 "missing-nickel hard failure" || bad=1
  require_count "$just" \
    'nickel export config/brand-tokens.ncl --format json' \
    2 "brand tokens export (gate + regen)" || bad=1
  require_once "$just" \
    'nickel export config/brand-fixtures/good_minimal.ncl' \
    "brand good fixture" || bad=1
  require_once "$just" 'for f in config/brand-fixtures/bad_*.ncl' \
    "brand bad-fixture loop" || bad=1
  require_once "$just" \
    'IDAPTIK_BRAND_EXPORT='\''{{brand_export}}'\'' cargo test -q -p idaptik-brand tokens_json_matches_nickel_export -- --ignored' \
    "brand drift test" || bad=1
  require_count "$just" 'cargo test -q -p idaptik-brand' \
    4 "brand crate tests (gate + regen)" || bad=1
  require_count "$just" \
    'nickel export config/proof-ledger.ncl --format json' \
    2 "proof-ledger export (gate + regen)" || bad=1
  require_once "$just" \
    'nickel export config/proof-ledger-fixtures/good_minimal.ncl' \
    "proof-ledger good fixture" || bad=1
  require_once "$just" 'for f in config/proof-ledger-fixtures/bad_*.ncl' \
    "proof-ledger bad-fixture loop" || bad=1
  require_once "$just" \
    'if [ -z "$want" ]; then echo "FAIL: $f has no '\''# expect:'\'' line" >&2; exit 1; fi;' \
    "proof-ledger expect-line requirement" || bad=1
  require_once "$just" \
    'IDAPTIK_PROOF_LEDGER_EXPORT='\''{{proof_ledger_export}}'\'' cargo test -q -p idaptik-proof-ledger ledger_json_matches_nickel_export -- --ignored' \
    "proof-ledger drift test" || bad=1
  require_count "$just" 'cargo test -q -p idaptik-proof-ledger' \
    4 "proof-ledger crate tests (gate + regen)" || bad=1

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
expect_pass "declared config-scenario-check gate" "$WORKFLOW" "$JUSTFILE"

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

expect_refuse "brand leg dropped" \
  "$(mutant no-brand 's|run: just brand-check|run: true|' ci)" \
  "$JUSTFILE" "brand leg"
expect_refuse "proof-ledger leg dropped" \
  "$(mutant no-ledger 's|run: just proof-ledger-check|run: true|' ci)" \
  "$JUSTFILE" "proof-ledger leg"
expect_refuse "scenario leg dropped" \
  "$(mutant no-scenario 's|run: just config-scenario-check|run: true|' ci)" \
  "$JUSTFILE" "scenario leg"
expect_refuse "nickel version pin dropped" \
  "$(mutant no-nickel-version 's|cargo install nickel-lang-cli --version 1.16.0 --locked|cargo install nickel-lang-cli --locked|' ci)" \
  "$JUSTFILE" "pinned nickel install"
expect_refuse "just --locked dropped (unpinned just)" \
  "$(mutant no-just-locked 's|cargo install just --version 1.46.0 --locked|cargo install just --version 1.46.0|' ci)" \
  "$JUSTFILE" "pinned just install"
expect_refuse "renamed check" \
  "$(mutant renamed 's|name: config-scenario-check (Nickel negative fixtures + round-trip)|name: config-scenario-check|' ci)" \
  "$JUSTFILE" "config-scenario-check job name"
expect_refuse "dropped toolchain provisioning" \
  "$(mutant no-rustup 's|run: rustup show|run: true|' ci)" \
  "$JUSTFILE" "pinned-toolchain provisioning"
expect_refuse "checkout not at the exact SHA" \
  "$(mutant no-sha 's|git fetch --no-tags --depth=1 origin "$GITHUB_SHA"|git fetch --no-tags origin main|' ci)" \
  "$JUSTFILE" "checkout of the exact SHA"
expect_refuse "continue-on-error added" \
  "$(mutant coe 's|    timeout-minutes: 30|    timeout-minutes: 30\n    continue-on-error: true|' ci)" \
  "$JUSTFILE" "continue-on-error"
expect_refuse "timeout dropped" \
  "$(mutant no-timeout 's|    timeout-minutes: 30|    # timeout removed|' ci)" \
  "$JUSTFILE" "config-scenario-check timeout"
expect_refuse "scenario bad-fixture loop removed" \
  "$WORKFLOW" \
  "$(mutant just-no-bad-loop 's|for f in config/scenario-fixtures/bad_\*.ncl|for f in config/scenario-fixtures/good_*.ncl|' just)" \
  "scenario bad-fixture loop"
expect_refuse "scenario round-trip test removed" \
  "$WORKFLOW" \
  "$(mutant just-no-roundtrip 's|nickel_scenario_round_trips_and_validates|nickel_scenario_smoke|' just)" \
  "scenario round-trip test"
expect_refuse "missing-nickel guard softened to a skip" \
  "$WORKFLOW" \
  "$(mutant just-nickel-skip '0,/command -v nickel/s|exit 1|exit 0|' just)" \
  "missing-nickel hard failure"
expect_refuse "proof-ledger expect-line requirement removed" \
  "$WORKFLOW" \
  "$(mutant just-no-expect 's|has no .# expect:. line|has no expect line|' just)" \
  "proof-ledger expect-line requirement"
expect_refuse "brand drift test removed" \
  "$WORKFLOW" \
  "$(mutant just-no-brand-drift 's|tokens_json_matches_nickel_export|tokens_json_smoke|' just)" \
  "brand drift test"
expect_refuse "suite dropped from fixture-tests" \
  "$WORKFLOW" \
  "$(mutant just-no-lane 's| fixtures-must-test config-scenario-gate-test| fixtures-must-test|' just)" \
  "fixture-tests must include config-scenario-gate-test"

echo "config-scenario-gate negative controls: $checks checks, $failures failures"
[ "$failures" = "0" ]
