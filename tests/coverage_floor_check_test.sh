#!/bin/bash
# Negative controls for scripts/coverage_floor_check.sh (#312, Refs #296).
#
# The coverage floor check is an enforcement gate: it must be seen to go
# red on known-bad inputs, for the stated reason, and green on the paired
# good input in the same run. A gate that has never failed on a deliberate
# bad input is not evidence. This suite is that control; it does not record
# a coverage baseline and does not claim a floor (see
# docs/verification/coverage.md). Wiring this suite into CI is part of the
# maintainer workflow patch that #312 still needs; until then it runs via
# `just coverage-floor-test` / `just fixture-tests`.
set -u

cd "$(dirname "$0")/.." || exit 1
CHECK=scripts/coverage_floor_check.sh
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

failures=0
cases=0

summary_with_percent() {
  printf '{"data":[{"totals":{"lines":{"percent":%s}}}]}\n' "$1" > "$tmp/summary.json"
}

# expect <name> <expected-exit> <expected-substring> <args...>
expect() {
  name=$1; want_exit=$2; want_text=$3; shift 3
  cases=$((cases + 1))
  out=$(sh "$CHECK" "$@" 2>&1)
  got_exit=$?
  if [ "$got_exit" -ne "$want_exit" ]; then
    echo "FAIL: $name: exit $got_exit, want $want_exit; output: $out"
    failures=$((failures + 1))
    return
  fi
  case "$out" in
    *"$want_text"*) echo "ok: $name" ;;
    *)
      echo "FAIL: $name: output lacks '$want_text'; output: $out"
      failures=$((failures + 1))
      ;;
  esac
}

printf '80\n' > "$tmp/floor.txt"

# Paired positives: above the floor, and exactly at it, must pass.
summary_with_percent 90.5
expect "above floor passes" 0 "meets recorded floor" "$tmp/summary.json" "$tmp/floor.txt"
summary_with_percent 80
expect "exactly at floor passes" 0 "meets recorded floor" "$tmp/summary.json" "$tmp/floor.txt"

# Negative controls: each must fail, for its own stated reason.
summary_with_percent 79.99
expect "below floor fails" 1 "below recorded floor" "$tmp/summary.json" "$tmp/floor.txt"

summary_with_percent 90.5
expect "missing summary fails" 1 "coverage summary not found" "$tmp/absent.json" "$tmp/floor.txt"
expect "missing floor fails (no baseline, no guessed percentage)" 1 \
  "no coverage floor recorded" "$tmp/summary.json" "$tmp/absent-floor.txt"

printf 'eighty\n' > "$tmp/bad-floor.txt"
expect "non-numeric floor fails" 1 "does not contain a single number" \
  "$tmp/summary.json" "$tmp/bad-floor.txt"

printf 'not json\n' > "$tmp/bad-summary.json"
expect "unparsable summary fails" 1 "could not read line coverage" \
  "$tmp/bad-summary.json" "$tmp/floor.txt"

printf '{"data":[{"totals":{}}]}\n' > "$tmp/wrong-shape.json"
expect "wrong-shape summary fails" 1 "could not read line coverage" \
  "$tmp/wrong-shape.json" "$tmp/floor.txt"

expect "no arguments is a usage error" 2 "usage:"

echo "coverage floor negative controls: $cases cases, $failures failures"
[ "$failures" -eq 0 ]
