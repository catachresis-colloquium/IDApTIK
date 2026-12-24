#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Negative controls for the actions.lock gate
# denominator (#296, Refs #296).
#
# The actions.lock row in
# docs/verification/negative-controls.md is evidenced
# (fixture) on scripts/check-lock-sync.sh --self-test,
# but no control proves the required CI gate itself
# still declares every leg it is supposed to run: the
# dedicated lock-sync-gate workflow must stay free of
# any `uses:` ref (or it can die the startup-failure
# death it detects), carry no paths filter (or the
# required check silently never reports), run the
# self-test before the real check, and keep its exact
# check name; the duplicate step in ci.yml, the
# lock-sync-check justfile wiring, the self-test case
# denominator and the lockfile's own workflow /
# dependency denominator must not shrink quietly.
# Dropping the self-test leg, adding a `uses:`,
# filtering paths, renaming the check or swallowing
# the verdict would each green-wash the gate while
# the remaining legs stayed green: the vacuous-gate
# shape #296 exists to catch.
#
# Scope, stated plainly: this guards the declared
# denominator of .github/workflows/lock-sync-gate.yml,
# the duplicate lock-sync step in
# .github/workflows/ci.yml, the lock-sync-check /
# actions-lock-gate-test wiring in the justfile, the
# case denominator of scripts/check-lock-sync.sh
# --self-test, and the recorded denominator of
# .github/workflows/actions.lock (13 workflows, 11
# dependencies). It does NOT run the checker against
# the real tree or regenerate the lockfile: a CI
# receipt link remains owed, and the inventory row
# is not moved by this suite alone.
#
# The checker is deliberately structural (bash +
# grep, no YAML parser dependency beyond what the
# repo already requires) and fail-closed: a shape it
# cannot recognise is a failure naming what it
# expected, never a pass. If a leg is legitimately
# restructured, update the expectations here in the
# same change -- that is the point.
set -u

cd "$(dirname "$0")/.." || exit 1
GATE=".github/workflows/lock-sync-gate.yml"
WORKFLOW=".github/workflows/ci.yml"
LOCK=".github/workflows/actions.lock"
SCRIPT="scripts/check-lock-sync.sh"
JUSTFILE="justfile"
for f in "$GATE" "$WORKFLOW" "$LOCK" "$SCRIPT" "$JUSTFILE"; do
  [ -f "$f" ] || { echo "actions-lock-gate control: $f not found" >&2; exit 2; }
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

# check_gate <gate> <ci> <lock> <script> <justfile>
check_gate() {
  gate=$1; ci=$2; lock=$3; script=$4; just=$5
  bad=0

  # --- Dedicated gate: triggers without a paths
  # --- filter, exact required check name, read-only
  # --- permissions, no uses: ref of its own,
  # --- self-test before the real check, fail-closed
  # --- lockfile/executable guards, no swallowing.
  require_once "$gate" 'name: Lock Sync Gate' "gate workflow name" || bad=1
  require_once "$gate" '  pull_request:' "pull_request trigger" || bad=1
  require_once "$gate" '    branches: [main]' "push-to-main trigger" || bad=1
  require_count "$gate" 'paths:' 1 "paths: only in the no-filter warning comment" || bad=1
  if grep -qE '^[[:space:]]+paths:' "$gate"; then
    echo "FAIL: gate must carry no paths filter (required check would never report)" >&2; bad=1
  fi
  require_once "$gate" '  contents: read' "read-only permissions" || bad=1
  require_once "$gate" '    name: actions.lock is in sync with the workflow YAML' \
    "exact required check name" || bad=1
  require_once "$gate" '    runs-on: ubuntu-latest' "gate runner" || bad=1
  require_once "$gate" '    timeout-minutes: 5' "gate timeout" || bad=1
  if grep -qE '^[[:space:]]*(-[[:space:]]+)?uses:' "$gate"; then
    echo "FAIL: gate must carry no uses: ref of its own (it would desync like its targets)" >&2; bad=1
  fi
  require_once "$gate" '      - name: Check out without actions/checkout' "git checkout leg" || bad=1
  require_once "$gate" '          git fetch -q --no-tags --depth 1 origin "${SHA}"' "exact-SHA fetch" || bad=1
  require_once "$gate" '        run: bash scripts/install-ci-yq.sh' "pinned YAML reader leg" || bad=1
  require_once "$gate" '        run: ./scripts/check-lock-sync.sh --self-test' "self-test leg" || bad=1
  require_once "$gate" '          test -f .github/workflows/actions.lock' "lockfile presence guard" || bad=1
  require_once "$gate" '          test -x scripts/check-lock-sync.sh' "executable-bit guard" || bad=1
  require_count "$gate" '          ./scripts/check-lock-sync.sh' 1 "real check leg" || bad=1
  require_absent "$gate" 'continue-on-error' "no continue-on-error" || bad=1
  require_absent "$gate" '|| true' "no swallowed verdict" || bad=1
  a=$(first_line "$gate" 'run: ./scripts/check-lock-sync.sh --self-test')
  b=$(first_line "$gate" '          ./scripts/check-lock-sync.sh')
  if [ -z "$a" ] || [ -z "$b" ] || [ "$a" -ge "$b" ]; then
    echo "FAIL: self-test leg must run before the real check leg" >&2; bad=1
  fi

  # --- Duplicate leg in ci.yml fixtures-and-must.
  require_once "$ci" '      - name: Actions lockfile synchronisation (issue #142 class of failure)' \
    "ci.yml duplicate lock-sync step" || bad=1
  require_once "$ci" '        run: ./scripts/check-lock-sync.sh' "ci.yml duplicate run" || bad=1

  # --- Lockfile denominator: every workflow recorded
  # --- (empty lists included), every dependency with
  # --- a resolvable sha1 commit.
  require_once "$lock" "version: 'v0.0.3'" "lockfile version" || bad=1
  n=$(grep -cE "^    '\.github/workflows/[^']+':" "$lock" || true)
  if [ "$n" != 13 ]; then
    echo "FAIL: lockfile must record exactly 13 workflows, found $n" >&2; bad=1
  fi
  for w in abi-conformance arena-feedback ci codeql creusot-proof \
           creusot-shared-canary label-triage labels lock-sync-gate \
           pages pons-scan secret-scanner vendor-winit-watch; do
    require_once "$lock" "    '.github/workflows/$w.yml':" "lockfile records $w.yml" || bad=1
  done
  require_count "$lock" ': []' 4 "four workflows recorded with no refs" || bad=1
  n=$(grep -cE "^        commit: 'sha1-[0-9a-f]{40}'$" "$lock" || true)
  if [ "$n" != 11 ]; then
    echo "FAIL: lockfile must record exactly 11 dependencies with sha1 commits, found $n" >&2; bad=1
  fi

  # --- Self-test denominator: 17 cases, 3 paired
  # --- passes, 16 named-reason failures.
  n=$(grep -cF 'new_case ' "$script" || true)
  if [ "$n" != 17 ]; then
    echo "FAIL: self-test must declare exactly 17 cases, found $n" >&2; bad=1
  fi
  n=$(grep -cF 'expect_pass ' "$script" || true)
  if [ "$n" != 3 ]; then
    echo "FAIL: self-test must declare exactly 3 expect_pass controls, found $n" >&2; bad=1
  fi
  n=$(grep -cF 'expect_fail ' "$script" || true)
  if [ "$n" != 16 ]; then
    echo "FAIL: self-test must declare exactly 16 expect_fail controls, found $n" >&2; bad=1
  fi
  for c in clean duplicate-uses duplicate-lock-key kyaml bump-without-lock \
           sha-for-tag stale-entry movable-unonboarded dollar-rewrite \
           no-commit missing-dep undeclared-step-ref stale-jobref \
           recorded-jobref deleted-workflow no-lockfile no-workflows; do
    require_once "$script" "new_case $c" "self-test case $c" || bad=1
  done
  require_once "$script" 'examined 3 workflow file(s), 2 step-level ref(s), 1 job-level ref(s)' \
    "denominator line control" || bad=1

  # --- Justfile wiring: self-test before check in
  # --- lock-sync-check, both recipes in fixture-tests.
  require_once "$just" 'lock-sync-check:' "lock-sync-check recipe" || bad=1
  require_once "$just" '    ./scripts/check-lock-sync.sh --self-test' "recipe self-test leg" || bad=1
  require_once "$just" 'actions-lock-gate-test:' "actions-lock-gate-test recipe" || bad=1
  require_once "$just" '    bash tests/actions_lock_gate_negative_control_test.sh' \
    "recipe runs this suite" || bad=1
  if ! grep -E '^fixture-tests:.* lock-sync-check( |$)' "$just" >/dev/null; then
    echo "FAIL: fixture-tests must include lock-sync-check" >&2; bad=1
  fi
  if ! grep -E '^fixture-tests:.* actions-lock-gate-test( |$)' "$just" >/dev/null; then
    echo "FAIL: fixture-tests must include actions-lock-gate-test" >&2; bad=1
  fi

  return $bad
}

expect_ok() {
  checks=$((checks + 1))
  if ! check_gate "$1" "$2" "$3" "$4" "$5" 2>"$tmp/err"; then
    echo "FAIL: $6 should pass:" >&2; cat "$tmp/err" >&2; failures=$((failures + 1))
  else echo "ok: $6"; fi
}
# expect_refused <gate> <ci> <lock> <script> <just> <label>
expect_refused() {
  checks=$((checks + 1))
  if check_gate "$1" "$2" "$3" "$4" "$5" 2>"$tmp/err"; then
    echo "FAIL: $6 mutant was accepted" >&2; failures=$((failures + 1))
  elif [ ! -s "$tmp/err" ]; then
    echo "FAIL: $6 mutant refused without a named reason" >&2; failures=$((failures + 1))
  else echo "ok: $6 refused ($(head -1 "$tmp/err"))"; fi
}

expect_ok "$GATE" "$WORKFLOW" "$LOCK" "$SCRIPT" "$JUSTFILE" \
  "declared actions.lock gate denominator"

mut() { cp "$1" "$tmp/mut"; }
# 1. Renamed required check.
mut "$GATE"; sed -i 's/name: actions.lock is in sync.*/name: lock sync/' "$tmp/mut"
expect_refused "$tmp/mut" "$WORKFLOW" "$LOCK" "$SCRIPT" "$JUSTFILE" "renamed-check"
# 2. Gate gains a uses: ref of its own.
mut "$GATE"; sed -i 's|      - name: Check out without actions/checkout|      - uses: actions/checkout@v7.0.1|' "$tmp/mut"
expect_refused "$tmp/mut" "$WORKFLOW" "$LOCK" "$SCRIPT" "$JUSTFILE" "gate-uses-ref"
# 3. Paths filter added.
mut "$GATE"; sed -i "s|  pull_request:|  pull_request:\n    paths: ['.github/workflows/**']|" "$tmp/mut"
expect_refused "$tmp/mut" "$WORKFLOW" "$LOCK" "$SCRIPT" "$JUSTFILE" "paths-filter"
# 4. Self-test leg dropped.
mut "$GATE"; sed -i 's|run: ./scripts/check-lock-sync.sh --self-test|run: true|' "$tmp/mut"
expect_refused "$tmp/mut" "$WORKFLOW" "$LOCK" "$SCRIPT" "$JUSTFILE" "self-test-dropped"
# 5. Verdict swallowed.
mut "$GATE"; sed -i 's#          ./scripts/check-lock-sync.sh$#          ./scripts/check-lock-sync.sh || true#' "$tmp/mut"
expect_refused "$tmp/mut" "$WORKFLOW" "$LOCK" "$SCRIPT" "$JUSTFILE" "verdict-swallowed"
# 6. continue-on-error added.
mut "$GATE"; sed -i 's|    timeout-minutes: 5|    timeout-minutes: 5\n    continue-on-error: true|' "$tmp/mut"
expect_refused "$tmp/mut" "$WORKFLOW" "$LOCK" "$SCRIPT" "$JUSTFILE" "continue-on-error"
# 7. ci.yml duplicate step dropped.
mut "$WORKFLOW"; sed -i 's|run: ./scripts/check-lock-sync.sh$|run: true|' "$tmp/mut"
expect_refused "$GATE" "$tmp/mut" "$LOCK" "$SCRIPT" "$JUSTFILE" "ci-duplicate-dropped"
# 8. Lockfile workflow entry dropped.
mut "$LOCK"; sed -i "/lock-sync-gate.yml/d" "$tmp/mut"
expect_refused "$GATE" "$WORKFLOW" "$tmp/mut" "$SCRIPT" "$JUSTFILE" "lock-workflow-dropped"
# 9. Dependency commit made unresolvable.
mut "$LOCK"; sed -i "0,/commit: 'sha1-/s//commit: 'sha1-zzzz/" "$tmp/mut"
expect_refused "$GATE" "$WORKFLOW" "$tmp/mut" "$SCRIPT" "$JUSTFILE" "dep-commit-corrupt"
# 10. Self-test case renamed away.
mut "$SCRIPT"; sed -i 's/new_case bump-without-lock/new_case bump/' "$tmp/mut"
expect_refused "$GATE" "$WORKFLOW" "$LOCK" "$tmp/mut" "$JUSTFILE" "self-test-case-dropped"
# 11. A firing control deleted.
mut "$SCRIPT"; sed -i "/expect_fail 'a missing lockfile/d" "$tmp/mut"
expect_refused "$GATE" "$WORKFLOW" "$LOCK" "$tmp/mut" "$JUSTFILE" "firing-control-deleted"
# 12. Justfile fixture-tests wiring dropped.
mut "$JUSTFILE"; sed -i 's/ actions-lock-gate-test//' "$tmp/mut"
expect_refused "$GATE" "$WORKFLOW" "$LOCK" "$SCRIPT" "$tmp/mut" "just-wiring-dropped"

echo "actions-lock-gate control: $checks checks, $failures failures"
[ "$failures" -eq 0 ]
