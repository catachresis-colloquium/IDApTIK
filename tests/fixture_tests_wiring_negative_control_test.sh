#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Negative controls for the fixture-tests wiring denominator
# (#296, Refs #296).
#
# When PRs #374-#385 merged, their justfile edits overwrote each
# other: on main b579a44 the abi-model, fmt-gate,
# config-scenario-gate, runtime-smoke-gate and creusot-proof-gate
# recipes were absent entirely, and the vendor-parity-gate,
# secret-scan-gate, actions-lock-gate, creusot-ledgers-gate and
# supply-chain-gate recipes existed but were no longer
# fixture-tests dependencies -- ten merged offline suites silently
# out of the lane while their test scripts stayed in the tree.
# That is the vacuous-gate shape #296 exists to catch, one level
# up: the suites were green because nothing ran them.
#
# Scope, stated plainly: this guards the declared wiring only --
# every expected offline suite keeps exactly one recipe and
# exactly one fixture-tests dependency, every dependency is a
# defined recipe, no dependency is duplicated, every defined
# *-gate-test recipe is in the lane, and the restored suites keep
# their exact `bash tests/<script>.sh` body with the script
# present. It does NOT run the suites it guards, and suites
# deliberately outside the offline lane (for example clippy-test
# and the Creusot theatre/verdict/prove/detect controls, which
# need pinned toolchains) are untouched. A new offline suite
# joins EXPECTED_DEPS in the same change that wires it; a
# *-gate-test recipe added without lane wiring fails here even
# before that. CI step wiring needs the maintainer workflow
# patch (the fixtures-and-must job enumerates steps).
#
# The checker is deliberately structural (bash + grep/awk, no
# YAML parser dependency beyond what the repo already requires)
# and fail-closed: a shape it cannot recognise is a failure
# naming what it expected, never a pass.
set -u

cd "$(dirname "$0")/.." || exit 1
JUSTFILE="justfile"
[ -f "$JUSTFILE" ] || { echo "fixture-wiring control: $JUSTFILE not found" >&2; exit 2; }

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
checks=0
failures=0

# The offline fixture-tests lane denominator: the nineteen suites
# already wired on main acee412 (including shared-lock-closure
# from PR #386), the ten restored suites from PRs #374-#385, and
# this guard itself, ci-receipts-test (dated CI receipt
# guard, joined in the same change that wired it), and
# pons-gate-test (Pons gate denominator guard, likewise), and
# pr-closing-keyword-test (negation-blind auto-close guard,
# likewise).
EXPECTED_DEPS="codeql-matrix-test test-legs-test runtime-doctor-test launcher-fixture-test vendor-winit-test evil-weevil-artifact-test abi-authority-pin-test ci-security-config-test pages-wellknown-test lock-sync-check toolchain-parity-test coordination-k9-test machine-readable-migration-test must-check-test coverage-floor-test pons-scan-test pons-summary-test secret-gate-test fixtures-must-test weevil-adapter-test shared-lock-closure-gate-test abi-model-test fmt-gate-test supply-chain-gate-test config-scenario-gate-test runtime-smoke-gate-test vendor-parity-gate-test secret-scan-gate-test actions-lock-gate-test creusot-ledgers-gate-test creusot-proof-gate-test fixture-wiring-test ci-receipts-test pons-gate-test pr-closing-keyword-test"

# Restored suites and this guard: recipe -> exact script body.
EXPECTED_BODIES="abi-model-test:tests/abi_model_negative_control_test.sh
fmt-gate-test:tests/fmt_gate_negative_control_test.sh
supply-chain-gate-test:tests/supply_chain_gate_negative_control_test.sh
config-scenario-gate-test:tests/config_scenario_gate_negative_control_test.sh
runtime-smoke-gate-test:tests/runtime_smoke_gate_negative_control_test.sh
vendor-parity-gate-test:tests/vendor_parity_gate_negative_control_test.sh
secret-scan-gate-test:tests/secret_scan_gate_negative_control_test.sh
actions-lock-gate-test:tests/actions_lock_gate_negative_control_test.sh
creusot-ledgers-gate-test:tests/creusot_ledgers_gate_negative_control_test.sh
creusot-proof-gate-test:tests/creusot_proof_gate_negative_control_test.sh
shared-lock-closure-gate-test:tests/shared_lock_closure_gate_negative_control_test.sh
fixture-wiring-test:tests/fixture_tests_wiring_negative_control_test.sh
ci-receipts-test:tests/ci_receipts_negative_control_test.sh
pons-gate-test:tests/pons_gate_negative_control_test.sh
pr-closing-keyword-test:tests/pr_closing_keyword_negative_control_test.sh"

# check_justfile <file>: 0 only if the wiring denominator holds.
check_justfile() {
  file=$1
  rc=0

  n=$(grep -c '^fixture-tests:' "$file" || true)
  if [ "$n" != "1" ]; then
    echo "FAIL: fixture-tests recipe must appear exactly once, found $n" >&2
    return 1
  fi
  deps=$(sed -n 's/^fixture-tests:[[:space:]]*//p' "$file")
  if [ -z "$deps" ]; then
    echo "FAIL: fixture-tests declares no dependencies" >&2
    return 1
  fi

  dup=$(printf '%s\n' $deps | sort | uniq -d)
  if [ -n "$dup" ]; then
    echo "FAIL: duplicated fixture-tests dependencies: $dup" >&2
    rc=1
  fi

  for want in $EXPECTED_DEPS; do
    count=0
    for dep in $deps; do
      [ "$dep" = "$want" ] && count=$((count + 1))
    done
    if [ "$count" != "1" ]; then
      echo "FAIL: $want must be a fixture-tests dependency exactly once, found $count" >&2
      rc=1
    fi
  done

  for dep in $deps; do
    n=$(grep -c "^$dep:" "$file" || true)
    if [ "$n" != "1" ]; then
      echo "FAIL: fixture-tests dependency $dep must be defined exactly once, found $n" >&2
      rc=1
    fi
  done

  # Every defined *-gate-test recipe belongs in the lane; a gate
  # suite that exists but is not wired is the b579a44 failure.
  for recipe in $(sed -n 's/^\([a-z0-9-]*-gate-test\):.*/\1/p' "$file"); do
    case " $deps " in
      *" $recipe "*) ;;
      *)
        echo "FAIL: $recipe is defined but not a fixture-tests dependency" >&2
        rc=1
        ;;
    esac
  done

  for pair in $EXPECTED_BODIES; do
    recipe=${pair%%:*}
    script=${pair#*:}
    body=$(awk -v r="$recipe" '$0 ~ "^" r ":" { getline; print; exit }' "$file")
    if [ "$body" != "    bash $script" ]; then
      echo "FAIL: $recipe body must be exactly 'bash $script', found '$body'" >&2
      rc=1
    fi
    if [ ! -f "$script" ]; then
      echo "FAIL: $recipe script $script not present in the tree" >&2
      rc=1
    fi
  done

  return $rc
}

# expect_pass <label> <file>
expect_pass() {
  checks=$((checks + 1))
  if ! check_justfile "$2" >"$tmp/out" 2>&1; then
    echo "FAIL: $1 should pass:" >&2
    cat "$tmp/out" >&2
    failures=$((failures + 1))
  fi
}

# expect_refused <label> <file>: a mutant the checker must catch,
# by name, not by crashing.
expect_refused() {
  checks=$((checks + 1))
  if check_justfile "$2" >"$tmp/out" 2>&1; then
    echo "FAIL: mutant not caught: $1" >&2
    failures=$((failures + 1))
  elif ! grep -q '^FAIL:' "$tmp/out"; then
    echo "FAIL: mutant refused without naming the failure: $1" >&2
    cat "$tmp/out" >&2
    failures=$((failures + 1))
  fi
}

expect_pass "real justfile wiring" "$JUSTFILE"

# Mutant 1: a restored suite dropped from the lane (recipe stays).
sed '/^fixture-tests:/s/ abi-model-test//' "$JUSTFILE" >"$tmp/m1"
expect_refused "abi-model-test dropped from fixture-tests" "$tmp/m1"

# Mutant 2: a restored recipe deleted outright (the b579a44 shape).
sed '/^creusot-proof-gate-test:/d' "$JUSTFILE" >"$tmp/m2"
expect_refused "creusot-proof-gate-test recipe deleted" "$tmp/m2"

# Mutant 3: a dependency duplicated to pad the lane.
sed '/^fixture-tests:/s/$/ weevil-adapter-test/' "$JUSTFILE" >"$tmp/m3"
expect_refused "weevil-adapter-test duplicated" "$tmp/m3"

# Mutant 4: a restored suite repointed at a different script.
sed 's|bash tests/fmt_gate_negative_control_test.sh|bash tests/fmt_negative_control_test.sh|' \
  "$JUSTFILE" >"$tmp/m4"
expect_refused "fmt-gate-test body repointed" "$tmp/m4"

# Mutant 5: a new gate suite defined but never wired into the lane.
{ cat "$JUSTFILE"; printf '\nfake-gate-test:\n    bash tests/fake_gate_negative_control_test.sh\n'; } >"$tmp/m5"
expect_refused "unwired fake-gate-test recipe" "$tmp/m5"

# Mutant 6: the lane itself deleted.
sed '/^fixture-tests:/d' "$JUSTFILE" >"$tmp/m6"
expect_refused "fixture-tests recipe deleted" "$tmp/m6"

# Mutant 7: an existing gate recipe unwired (the vendor-parity shape).
sed '/^fixture-tests:/s/ vendor-parity-gate-test//' "$JUSTFILE" >"$tmp/m7"
expect_refused "vendor-parity-gate-test unwired" "$tmp/m7"

# Mutant 8: a gate recipe renamed, leaving its dependency undefined.
sed 's/^secret-scan-gate-test:/secret-scan-gate-check:/' "$JUSTFILE" >"$tmp/m8"
expect_refused "secret-scan-gate-test renamed" "$tmp/m8"

# Mutant 9: this guard dropped from its own lane.
sed '/^fixture-tests:/s/ fixture-wiring-test//' "$JUSTFILE" >"$tmp/m9"
expect_refused "fixture-wiring-test dropped from fixture-tests" "$tmp/m9"

# Mutant 10: the lane emptied but left standing.
sed 's/^fixture-tests:.*/fixture-tests:/' "$JUSTFILE" >"$tmp/m10"
expect_refused "fixture-tests emptied" "$tmp/m10"

if [ "$failures" != "0" ]; then
  echo "fixture-wiring control: $failures of $checks checks failed" >&2
  exit 1
fi
echo "fixture-wiring control: $checks checks, 0 failures"
