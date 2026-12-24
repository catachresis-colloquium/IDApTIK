#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Negative controls for the Shared gate lock closure
# denominator (#296, Refs #296).
#
# The Shared gate lock closure row in
# docs/verification/negative-controls.md is evidenced
# (fixture) on the pinned standards regression corpus
# run in the lock-closure job of
# .github/workflows/creusot-shared-canary.yml before
# the checker itself, but no control proves the
# required CI gate still declares every leg it is
# supposed to run: the job must keep its exact check
# name, carry no paths filter (or the required check
# silently never reports), check out the exact event
# SHA, provision the pinned YAML reader, fetch the
# canonical closure checker at its reviewed full-SHA
# revision and refuse any other, run the regression
# corpus BEFORE the checker, then close-lock --check
# and check-reusable-closure against this repository.
# Dropping the corpus, reordering it after the
# checker, unpinning the standards ref or renaming
# the check would each green-wash the gate while the
# remaining legs stayed green: the vacuous-gate shape
# #296 exists to catch.
#
# Scope, stated plainly: this guards the declared
# denominator of the lock-closure job in
# .github/workflows/creusot-shared-canary.yml and the
# shared-lock-closure-gate-test wiring in the
# justfile. It does NOT fetch the standards repo, run
# the regression corpus or the closure checker, or
# inspect the caller graph: a CI receipt link remains
# owed, and the inventory row is not moved by this
# suite alone. The sibling kernel job (Shared kernel
# proof) is a separate inventory row and is excluded
# from this denominator on purpose.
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
WORKFLOW=".github/workflows/creusot-shared-canary.yml"
JUSTFILE="justfile"
for f in "$WORKFLOW" "$JUSTFILE"; do
  [ -f "$f" ] || { echo "shared-lock-closure-gate control: $f not found" >&2; exit 2; }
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
  # --- filter, read-only permissions.
  require_once "$wf" 'name: Shared Creusot Kernel Canary' "workflow name" || bad=1
  require_once "$wf" '  pull_request:' "pull_request trigger" || bad=1
  require_once "$wf" '    branches: [main]' "push-to-main trigger" || bad=1
  if grep -qE '^[[:space:]]+paths:' "$wf"; then
    echo "FAIL: workflow must carry no paths filter (required check would never report)" >&2; bad=1
  fi
  require_once "$wf" '  contents: read' "read-only permissions" || bad=1
  require_absent "$wf" 'contents: write' "no write permission" || bad=1
  require_absent "$wf" 'continue-on-error' "no continue-on-error" || bad=1

  # --- The lock-closure job block alone, so legs
  # --- borrowed from the kernel job cannot satisfy it.
  awk '/^  lock-closure:$/{injob=1} /^  kernel:$/{injob=0} injob' "$wf" > "$tmp/job"
  if [ ! -s "$tmp/job" ]; then
    echo "FAIL: lock-closure job block not found" >&2; bad=1
  fi
  job="$tmp/job"
  require_once "$job" '    name: Shared gate lock closure' "exact required check name" || bad=1
  require_once "$job" '    runs-on: ubuntu-latest' "lock-closure runner" || bad=1
  require_once "$job" '    timeout-minutes: 5' "lock-closure timeout" || bad=1
  require_once "$job" \
    '      STANDARDS_REF: d3e4b485a2af90c92a8e18af0888cd19cb132cd9' \
    "standards checker pinned by full commit SHA, never a moving ref" || bad=1
  require_absent "$job" 'uses:' \
    "no third-party action in this job (checkout is exact-SHA git)" || bad=1
  require_absent "$job" '|| true' "no swallowed failure" || bad=1
  require_absent "$job" 'exit 0' "no early success exit" || bad=1
  require_count "$job" 'set -euo pipefail' 2 \
    "strict mode in fetch and closure steps" || bad=1

  # --- Checkout of the exact event SHA, then the
  # --- pinned YAML reader the checker parses with.
  require_once "$job" '      - name: Checkout' "checkout step" || bad=1
  require_once "$job" \
    '          git remote add origin "$GITHUB_SERVER_URL/$GITHUB_REPOSITORY.git"' \
    "checkout from this repository" || bad=1
  require_once "$job" \
    '          git fetch --no-tags --depth=1 origin "$GITHUB_SHA"' \
    "exact event SHA fetched, never a branch tip" || bad=1
  require_once "$job" \
    '          git checkout --detach --force FETCH_HEAD' \
    "fetched SHA checked out detached" || bad=1
  require_once "$job" '      - name: Provision pinned YAML reader (Y-1)' \
    "YAML reader step" || bad=1
  require_once "$job" '        run: bash scripts/install-ci-yq.sh' \
    "pinned YAML reader leg" || bad=1

  # --- Canonical checker fetched at the reviewed
  # --- revision, and any other revision refused.
  require_once "$job" \
    '      - name: Fetch the canonical closure checker at its reviewed revision' \
    "checker fetch step" || bad=1
  require_once "$job" \
    '          git -C "$RUNNER_TEMP/standards" remote add origin https://github.com/metadatastician/standards.git' \
    "canonical standards repository" || bad=1
  require_once "$job" \
    '          git -C "$RUNNER_TEMP/standards" fetch --no-tags --depth=1 origin "$STANDARDS_REF"' \
    "checker fetched at the pinned ref" || bad=1
  require_once "$job" \
    '          test "$(git -C "$RUNNER_TEMP/standards" rev-parse HEAD)" = "$STANDARDS_REF"' \
    "any other checker revision refused, no silent fallback" || bad=1

  # --- Controls before the checker, then both
  # --- closure legs against this repository.
  require_once "$job" \
    '      - name: Closure checker controls and the reviewed caller graph' \
    "closure step" || bad=1
  require_once "$job" '          GH_TOKEN:' \
    "token supplied for the caller-graph read" || bad=1
  require_once "$job" \
    '          bash "$RUNNER_TEMP/standards/scripts/tests/check-reusable-closure-test.sh"' \
    "pinned regression corpus leg" || bad=1
  require_once "$job" \
    '          bash "$RUNNER_TEMP/standards/scripts/close-lock.sh" --check' \
    "close-lock check leg" || bad=1
  require_once "$job" \
    '          bash "$RUNNER_TEMP/standards/scripts/check-reusable-closure.sh" \' \
    "reusable-closure checker leg" || bad=1
  require_once "$job" '            --repo "$GITHUB_REPOSITORY"' \
    "closure checked for this repository, not another" || bad=1

  # --- Leg order: checkout, YAML reader, fetch,
  # --- corpus, close-lock, closure checker. The
  # --- corpus after the checker would prove nothing
  # --- about the run that just happened.
  prev=0
  for step in \
    '- name: Checkout' \
    '- name: Provision pinned YAML reader (Y-1)' \
    '- name: Fetch the canonical closure checker' \
    'check-reusable-closure-test.sh' \
    'close-lock.sh" --check' \
    'check-reusable-closure.sh'; do
    ln=$(first_line "$job" "$step")
    if [ -z "$ln" ] || [ "$ln" -le "$prev" ]; then
      echo "FAIL: lock-closure legs out of order at: $step" >&2; bad=1
    else
      prev=$ln
    fi
  done

  # --- Justfile wiring: this suite in fixture-tests.
  require_once "$just" 'shared-lock-closure-gate-test:' \
    "shared-lock-closure-gate-test recipe" || bad=1
  require_once "$just" \
    '    bash tests/shared_lock_closure_gate_negative_control_test.sh' \
    "recipe runs this suite" || bad=1
  if ! grep -E '^fixture-tests:.* shared-lock-closure-gate-test( |$)' "$just" >/dev/null; then
    echo "FAIL: fixture-tests must include shared-lock-closure-gate-test" >&2; bad=1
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
  "declared Shared gate lock closure denominator"

mut() { cp "$1" "$tmp/mut"; }
# 1. Renamed required check.
mut "$WORKFLOW"; sed -i 's/name: Shared gate lock closure/name: lock closure/' "$tmp/mut"
expect_refused "$tmp/mut" "$JUSTFILE" "renamed-check"
# 2. Paths filter added.
mut "$WORKFLOW"; sed -i "s|  pull_request:|  pull_request:\n    paths: ['.github/**']|" "$tmp/mut"
expect_refused "$tmp/mut" "$JUSTFILE" "paths-filter"
# 3. Standards ref unpinned to a moving ref.
mut "$WORKFLOW"; sed -i 's|STANDARDS_REF: d3e4b485a2af90c92a8e18af0888cd19cb132cd9|STANDARDS_REF: main|' "$tmp/mut"
expect_refused "$tmp/mut" "$JUSTFILE" "ref-unpinned"
# 4. Fetched-revision verification dropped.
mut "$WORKFLOW"; sed -i 's|test "$(git -C "$RUNNER_TEMP/standards" rev-parse HEAD)" = "$STANDARDS_REF"|true|' "$tmp/mut"
expect_refused "$tmp/mut" "$JUSTFILE" "ref-check-dropped"
# 5. Regression corpus dropped.
mut "$WORKFLOW"; sed -i '/check-reusable-closure-test.sh/d' "$tmp/mut"
expect_refused "$tmp/mut" "$JUSTFILE" "corpus-dropped"
# 6. Corpus moved after the checker (order swapped).
mut "$WORKFLOW"; python3 - "$tmp/mut" <<'PYEOF'
import sys
p = sys.argv[1]
lines = open(p).read().splitlines(keepends=True)
corpus = [l for l in lines if 'check-reusable-closure-test.sh' in l]
lines = [l for l in lines if 'check-reusable-closure-test.sh' not in l]
idx = next(i for i, l in enumerate(lines) if '--repo "$GITHUB_REPOSITORY"' in l)
lines[idx + 1:idx + 1] = corpus
open(p, 'w').write(''.join(lines))
PYEOF
expect_refused "$tmp/mut" "$JUSTFILE" "corpus-after-checker"
# 7. close-lock check leg dropped.
mut "$WORKFLOW"; sed -i '/close-lock.sh/d' "$tmp/mut"
expect_refused "$tmp/mut" "$JUSTFILE" "close-lock-dropped"
# 8. Closure checked for a different repository.
mut "$WORKFLOW"; sed -i 's|--repo "$GITHUB_REPOSITORY"|--repo "example/other"|' "$tmp/mut"
expect_refused "$tmp/mut" "$JUSTFILE" "wrong-repo"
# 9. Checkout follows a branch tip, not the event SHA.
mut "$WORKFLOW"; sed -i 's|origin "$GITHUB_SHA"|origin main|' "$tmp/mut"
expect_refused "$tmp/mut" "$JUSTFILE" "branch-tip-checkout"
# 10. Pinned YAML reader dropped.
mut "$WORKFLOW"; sed -i 's|run: bash scripts/install-ci-yq.sh|run: true|' "$tmp/mut"
expect_refused "$tmp/mut" "$JUSTFILE" "yq-dropped"
# 11. Checker fetched from a non-canonical fork.
mut "$WORKFLOW"; sed -i 's|github.com/metadatastician/standards.git|github.com/example/standards.git|' "$tmp/mut"
expect_refused "$tmp/mut" "$JUSTFILE" "fork-checker"
# 12. Closure verdict swallowed.
mut "$WORKFLOW"; sed -i 's#--repo "$GITHUB_REPOSITORY"#--repo "$GITHUB_REPOSITORY" || true#' "$tmp/mut"
expect_refused "$tmp/mut" "$JUSTFILE" "closure-swallowed"
# 13. continue-on-error added to the job.
mut "$WORKFLOW"; sed -i 's|    timeout-minutes: 5|    timeout-minutes: 5\n    continue-on-error: true|' "$tmp/mut"
expect_refused "$tmp/mut" "$JUSTFILE" "continue-on-error"
# 14. Write permission granted.
mut "$WORKFLOW"; sed -i 's|  contents: read|  contents: write|' "$tmp/mut"
expect_refused "$tmp/mut" "$JUSTFILE" "write-permission"
# 15. Strict mode dropped from the closure step.
mut "$WORKFLOW"; sed -i '0,/set -euo pipefail/{s//set -u/}' "$tmp/mut"
sed -i 's|          set -euo pipefail|          set -u|' "$tmp/mut"
expect_refused "$tmp/mut" "$JUSTFILE" "strict-mode-dropped"
# 16. Justfile fixture-tests wiring dropped.
mut "$JUSTFILE"; sed -i 's/ shared-lock-closure-gate-test//' "$tmp/mut"
expect_refused "$WORKFLOW" "$tmp/mut" "just-wiring-dropped"

echo "shared-lock-closure-gate control: $checks checks, $failures failures"
[ "$failures" -eq 0 ]
