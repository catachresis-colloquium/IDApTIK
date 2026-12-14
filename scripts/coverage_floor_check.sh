#!/bin/sh
# Coverage floor check (#312). Fail-closed: any missing input, unparsable
# summary, or coverage below the recorded floor exits non-zero.
#
# Usage: coverage_floor_check.sh <llvm-cov-summary.json> <floor-file>
#   summary: output of `cargo llvm-cov --json --summary-only`
#   floor:   file containing one number, the minimum line-coverage percent
#            recorded from an observed baseline (see
#            docs/verification/coverage.md). No floor file = no baseline
#            recorded = fail, never a guessed vanity percentage.
set -eu

summary=${1:-}
floor_file=${2:-}

if [ -z "$summary" ] || [ -z "$floor_file" ]; then
  echo "usage: $0 <llvm-cov-summary.json> <floor-file>" >&2
  exit 2
fi
if [ ! -f "$summary" ]; then
  echo "FAIL: coverage summary not found: $summary" >&2
  exit 1
fi
if [ ! -f "$floor_file" ]; then
  echo "FAIL: no coverage floor recorded ($floor_file missing); record a baseline first, see docs/verification/coverage.md" >&2
  exit 1
fi

floor=$(tr -d ' \t\r\n' < "$floor_file")
case "$floor" in
  ''|*[!0-9.]*)
    echo "FAIL: floor file does not contain a single number: '$floor'" >&2
    exit 1
    ;;
esac

# Extract totals.lines.percent from the llvm-cov JSON summary without
# assuming jq is installed; python3 is already a repo tooling dependency.
percent=$(python3 - "$summary" <<'PY'
import json, sys
try:
    with open(sys.argv[1], encoding="utf-8") as fh:
        data = json.load(fh)
    print(data["data"][0]["totals"]["lines"]["percent"])
except Exception as exc:  # fail closed on any shape we do not recognise
    print(f"unparsable coverage summary: {exc}", file=sys.stderr)
    sys.exit(1)
PY
) || { echo "FAIL: could not read line coverage from $summary" >&2; exit 1; }

awk -v pct="$percent" -v floor="$floor" 'BEGIN {
  if (pct + 0 < floor + 0) {
    printf "FAIL: line coverage %.2f%% is below recorded floor %.2f%%\n", pct, floor
    exit 1
  }
  printf "OK: line coverage %.2f%% meets recorded floor %.2f%%\n", pct, floor
}'
