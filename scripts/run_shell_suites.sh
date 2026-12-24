#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
#
# Run every tests/*_test.sh, whether or not anything else names it.
#
# The list of suites is read from the directory, so a new suite is run without
# being wired anywhere. Every suite runs even after one fails; the failures are
# named together at the end and the exit status is non-zero if there was one.
#
# The only way not to run a suite is an EXCEPTIONS entry, "file|reason". It is
# printed as "did not run", never counted as passed. An entry with no reason, or
# naming a file that no longer exists, fails the run.
set -uo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)" || exit 2
cd "$REPO_DIR" || exit 2

EXCEPTIONS=(
)

bad=0
declare -A excepted=()
for entry in "${EXCEPTIONS[@]}"; do
  file="${entry%%|*}"
  reason="${entry#*|}"
  if [[ "$entry" = "$file" || -z "$reason" ]]; then
    printf 'exception without a reason: %s\n' "$entry" >&2
    bad=1
  elif [[ ! -f "tests/$file" ]]; then
    printf 'exception names a file that does not exist: tests/%s\n' "$file" >&2
    bad=1
  else
    excepted["$file"]="$reason"
  fi
done

log="$(mktemp)" || exit 2
trap 'rm -f "$log"' EXIT
passed=0
failed=()
skipped=0
found=0
SECONDS=0

for suite in tests/*_test.sh; do
  [[ -f "$suite" ]] || continue
  found=$((found + 1))
  name="${suite#tests/}"
  if [[ -n "${excepted[$name]:-}" ]]; then
    printf 'did not run  %s -- %s\n' "$suite" "${excepted[$name]}"
    skipped=$((skipped + 1))
    continue
  fi
  start=$SECONDS
  if bash "$suite" >"$log" 2>&1 </dev/null; then
    printf 'passed       %s (%ds)\n' "$suite" "$((SECONDS - start))"
    passed=$((passed + 1))
  else
    rc=$?
    printf 'FAILED       %s (exit %d, %ds)\n' "$suite" "$rc" "$((SECONDS - start))"
    tail -n 30 "$log" | sed 's/^/    | /'
    failed+=("$suite")
  fi
done

printf '\n%d suite(s) found: %d passed, %d failed, %d did not run, in %ds\n' \
  "$found" "$passed" "${#failed[@]}" "$skipped" "$SECONDS"

if [[ "$found" -eq 0 ]]; then
  echo 'no tests/*_test.sh found; refusing to report success' >&2
  bad=1
fi
if [[ "${#failed[@]}" -ne 0 ]]; then
  printf 'failed: %s\n' "${failed[@]}" >&2
  [[ "${GITHUB_ACTIONS:-}" != true ]] || printf '::error::shell suites failed: %s\n' "${failed[*]}"
  bad=1
fi
exit "$bad"
