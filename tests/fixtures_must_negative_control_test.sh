#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Negative controls for the fixtures-and-must lane denominator
# (#296, Refs #296).
#
# The fixtures-and-must row in
# docs/verification/negative-controls.md is claimed-unverified,
# partial: tests/must_check_test.sh runs the real Must dispatcher
# in a minimal repository, but no control proves the whole lane
# still declares every suite and probe it is supposed to run.
# Dropping a step, appending `|| true`, adding continue-on-error,
# or invoking a mode-load-bearing script through `bash` (which
# ignores the executable bit the lane deliberately relies on)
# would each silently shrink or green-wash the gate while every
# remaining suite stayed green -- the vacuous-gate shape #296
# exists to catch, and the exact defect class this lane's own
# comments record twice (suites wired into nothing).
#
# Scope, stated plainly: this guards the declared denominator and
# failure propagation of the fixtures-and-must job in
# .github/workflows/ci.yml -- exactly the 24 gate commands listed
# in EXPECTED below, each exactly once, under the exact check
# name, with no continue-on-error, no `||` swallowing and no
# `set +e` in the job. It does NOT execute those suites and does
# not prove a deliberately failing suite turns the job red: that
# receipt needs a CI run with a planted failure and remains
# owed. The inventory row is not moved by this suite alone.
#
# The checker is deliberately structural (bash + awk, no YAML
# parser dependency beyond what the repo already requires) and
# fail-closed: a shape it cannot recognise is a failure naming
# what it expected, never a pass. If the lane is legitimately
# restructured, update EXPECTED here in the same change -- that
# is the point.
set -u

cd "$(dirname "$0")/.." || exit 1
WORKFLOW=".github/workflows/ci.yml"
[ -f "$WORKFLOW" ] || { echo "fixtures-must control: $WORKFLOW not found" >&2; exit 2; }

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
checks=0
failures=0

# The 24 gate commands the lane declares, in lane order. Checkout,
# toolchain provisioning and the pinned YAML reader are setup, not
# gates, and are deliberately not in this denominator.
EXPECTED='bash tests/runtime_doctor_test.sh
bash tests/launcher_fixture_test.sh
bash tests/vendor_winit_check_test.sh
./tests/windows_client_test.ps1
bash tests/evil_weevil_check_test.sh
bash scripts/toolchain-parity.sh --self-test
bash tests/abi_authority_pin_test.sh
bash tests/ci_security_config_test.sh
bash tests/secret_scan_self_test.sh
bash scripts/asset_size_check.sh --self-test
bash scripts/asset_size_check.sh
bash tests/pons_scan_test.sh
bash tests/pons_summary_test.sh
bash tests/pages_wellknown_test.sh
./scripts/check-lock-sync.sh
bash tests/coordination_k9_check_test.sh
bash tests/machine_readable_migration_test.sh
bash scripts/must_check.sh
bash tests/must_check_test.sh
./scripts/idris_escape_scan.sh --self-test
./scripts/idris_escape_scan.sh
./scripts/doc_claims_check.sh --self-test
./scripts/doc_claims_check.sh
./scripts/run_shell_suites.sh'

# check_lane <ci.yml>: prints one FAIL line per violated
# expectation to stderr and returns 1 if any fired; silent and 0
# when the declared denominator and wiring are exactly as
# expected. Only the fixtures-and-must job section is examined;
# the same command in another job does not count.
check_lane() {
  EXPECTED="$EXPECTED" awk '
    function fail(msg) { printf "FAIL: %s\n", msg > "/dev/stderr"; bad = 1 }
    BEGIN {
      n = split(ENVIRON["EXPECTED"], lines, "\n")
      for (i = 1; i <= n; i++) expected[lines[i]] = 1
    }
    /^  [a-z][a-z0-9-]*:$/ {
      job = substr($0, 3, length($0) - 3)
      if (job == "fixtures-and-must") jobs++
      next
    }
    job == "fixtures-and-must" {
      if ($0 ~ /continue-on-error/) fail("fixtures-and-must must not set continue-on-error")
      if ($0 ~ /name: fixtures-and-must \(shell suites \+ Mustfile probes\)$/) lane_name++
      line = $0
      sub(/^[ \t]+/, "", line)
      sub(/^run: /, "", line)
      if (line ~ /\|\|/) fail("fixtures-and-must must not swallow a gate exit code with ||, found: " line)
      if (line ~ /^set \+e/) fail("fixtures-and-must must not disable errexit with set +e")
      if (line in expected) seen[line]++
    }
    END {
      if (jobs != 1) fail("expected exactly one fixtures-and-must job, found " jobs + 0)
      if (lane_name != 1) fail("fixtures-and-must job name must stay exactly: fixtures-and-must (shell suites + Mustfile probes)")
      for (cmd in expected)
        if (seen[cmd] != 1)
          fail("fixtures-and-must gate command must appear exactly once, found " seen[cmd] + 0 ": " cmd)
      exit bad
    }
  ' "$1"
}

expect_pass() { # $1 label, $2 ci.yml
  checks=$((checks + 1))
  if out=$(check_lane "$2" 2>&1); then
    echo "ok $checks - $1"
  else
    echo "FAIL $checks - $1: checker rejected the real wiring: $out" >&2
    failures=$((failures + 1))
  fi
}

expect_fail() { # $1 label, $2 ci.yml, $3 expected reason substring
  checks=$((checks + 1))
  if out=$(check_lane "$2" 2>&1); then
    echo "FAIL $checks - $1: checker accepted broken wiring" >&2
    failures=$((failures + 1))
  elif printf '%s' "$out" | grep -qF "$3"; then
    echo "ok $checks - $1 (rejected: $3)"
  else
    echo "FAIL $checks - $1: rejected for the wrong reason, wanted '$3', got: $out" >&2
    failures=$((failures + 1))
  fi
}

# mutant <name> <sed args...>: copy with one break; a sed pattern
# that no longer matches is itself a failure.
mutant() {
  name=$1; shift
  sed "$@" "$WORKFLOW" > "$tmp/$name.yml"
  if cmp -s "$WORKFLOW" "$tmp/$name.yml"; then
    echo "FAIL - mutant $name did not change $WORKFLOW; the sed pattern no longer matches" >&2
    failures=$((failures + 1)); checks=$((checks + 1))
  fi
  printf '%s' "$tmp/$name.yml"
}

# Paired positive: the real workflow, as committed.
expect_pass "real ci.yml declares all 24 fixtures-and-must gate commands, wired to fail" "$WORKFLOW"

# Each mutant breaks exactly one expectation and must be refused
# by name. Deletions are scoped to the first matching line so a
# command repeated in another job cannot mask the break.
drop_first() { # $1 name, $2 exact command
  awk -v cmd="$2" '
    {
      line = $0; sub(/^[ \t]+/, "", line)
      if (!done && line == cmd) { done = 1; next }
      print
    }
  ' "$WORKFLOW" > "$tmp/$1.yml"
  printf '%s' "$tmp/$1.yml"
}

f=$(drop_first no-must-probes 'run: bash scripts/must_check.sh')
expect_fail "dropping the Must physical-state probes is refused" "$f" \
  "found 0: bash scripts/must_check.sh"

f=$(drop_first no-must-fixtures 'run: bash tests/must_check_test.sh')
expect_fail "dropping the Must rejection fixtures is refused" "$f" \
  "found 0: bash tests/must_check_test.sh"

f=$(drop_first no-doc-scan 'run: ./scripts/doc_claims_check.sh')
expect_fail "keeping the doc-claims self-test but dropping its scan is refused" "$f" \
  "found 0: ./scripts/doc_claims_check.sh"

f=$(drop_first no-all-suites 'run: ./scripts/run_shell_suites.sh')
expect_fail "dropping the whole-directory suite run is refused" "$f" \
  "found 0: ./scripts/run_shell_suites.sh"

f=$(drop_first no-secret-control 'run: bash tests/secret_scan_self_test.sh')
expect_fail "dropping the secret-gate control is refused" "$f" \
  "found 0: bash tests/secret_scan_self_test.sh"

f=$(mutant swallow-secret 's#run: bash tests/secret_scan_self_test.sh#run: bash tests/secret_scan_self_test.sh || true#')
expect_fail "|| true on a gate step is refused" "$f" \
  "must not swallow a gate exit code with ||"

f=$(mutant lane-continue 's/^  fixtures-and-must:$/  fixtures-and-must:\n    continue-on-error: true/')
expect_fail "continue-on-error on fixtures-and-must is refused" "$f" \
  "fixtures-and-must must not set continue-on-error"

f=$(mutant escape-via-bash 's|run: ./scripts/idris_escape_scan.sh$|run: bash scripts/idris_escape_scan.sh|')
expect_fail "invoking the proof-escape scan via bash (mode bit no longer load-bearing) is refused" "$f" \
  "found 0: ./scripts/idris_escape_scan.sh"

f=$(mutant lane-rename 's/name: fixtures-and-must (shell suites + Mustfile probes)/name: fixtures-and-must/')
expect_fail "renaming the fixtures-and-must check is refused" "$f" \
  "fixtures-and-must job name must stay exactly"

awk '
  /^  fixtures-and-must:$/ { in_lane = 1 }
  in_lane && !done && /^[ \t]+bash tests\/pons_scan_test.sh$/ {
    print; print "          bash tests/pons_scan_test.sh"; done = 1; next
  }
  { print }
' "$WORKFLOW" > "$tmp/duplicate-pons.yml"
expect_fail "duplicating a gate command (denominator drift) is refused" "$tmp/duplicate-pons.yml" \
  "found 2: bash tests/pons_scan_test.sh"

awk '
  /^  fixtures-and-must:$/ { in_lane = 1 }
  in_lane && !done && /run: bash scripts\/must_check.sh/ {
    sub(/run: bash scripts\/must_check.sh/, "run: |\n          set +e\n          bash scripts/must_check.sh")
    done = 1
  }
  { print }
' "$WORKFLOW" > "$tmp/set-plus-e.yml"
expect_fail "set +e before a gate command is refused" "$tmp/set-plus-e.yml" \
  "must not disable errexit with set +e"

if [ "$failures" -ne 0 ]; then
  echo "fixtures-must negative controls: $failures failure(s) in $checks checks" >&2
  exit 1
fi
echo "fixtures-must negative controls: $checks checks, 0 failures"
