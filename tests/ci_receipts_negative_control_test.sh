#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Negative controls for the dated CI receipt (#296, Refs #296).
#
# docs/verification/ci-receipts-2026-12-17.md records the 29 check
# runs read for PR #388 head 9fec69b on 17/12/2026: 19 success /
# 8 failure / 2 neutral, matching the negative-controls inventory
# denominator (23 evidenced-fixture + 6 external). A receipt that
# silently drops a failing gate, flips a failure to success, or
# claims all green would be exactly the vacuous-evidence shape
# #296 exists to catch, so the receipt is guarded like a gate.
#
# Scope, stated plainly: this checks the declared receipt only --
# exactly the 29 named gates, each once, with the recorded
# conclusions, run URLs, head/base SHAs and counts, and every
# failing gate also named in prose. It does NOT re-read GitHub,
# re-run any gate, or evidence a negative-control execution; a
# fresh head needs a fresh dated receipt, not an edit to this one.
# CI step wiring needs the maintainer workflow patch (the
# fixtures-and-must job enumerates steps); the recipe joins the
# offline fixture-tests lane in the same change.
set -u

cd "$(dirname "$0")/.." || exit 1
RECEIPT="docs/verification/ci-receipts-2026-12-17.md"
[ -f "$RECEIPT" ] || { echo "ci-receipts control: $RECEIPT not found" >&2; exit 2; }

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
checks=0
failures=0

# gate|conclusion for the 29 check runs read 17/12/2026.
EXPECTED="abi-model (Idris2 gate)|failure
actions.lock is in sync with the workflow YAML|success
analyze (actions, none)|success
analyze (rust, none)|success
bevy-frontend (tests + clippy)|failure
CodeQL|success
config-scenario-check (Nickel negative fixtures + round-trip)|success
Creusot ledgers|success
Creusot proof|failure
fixtures-and-must (shell suites + Mustfile probes)|failure
fmt (rustfmt --check)|failure
GitGuardian Security Checks|success
machine-readable (DEED, K9, Nickel, coordination)|success
Mergify Merge Protections|neutral
Mergify Merge Queue|neutral
runtime-smoke (real TUI boots, paints, quits)|success
scan / gitleaks|success
session-loopback (Burble relay + two-seat determinism gate)|success
Shared gate lock closure|success
Shared kernel proof / Creusot proofs (cargo creusot prove)|failure
Shared kernel proof / Creusot theatre gate|success
Shared kernel proof / Creusot verdict|failure
Shared kernel proof / Detect Creusot obligations|success
SonarCloud Code Analysis|success
Summary|success
supply-chain (cargo-deny)|success
test-ghost (core/tui/ffi + clippy + fmt)|failure
vendor-parity (bevy_winit patch gate)|success
weevil-adapter (kernel at pinned rev + idaptik-weevil tests/clippy/fmt)|success"

# check_receipt <file>: 0 only if the receipt denominator holds.
check_receipt() {
  file=$1
  rc=0

  rows=$(grep -c '^| .* | \(success\|failure\|neutral\) | https://github.com/catachresis-colloquium/IDApTIK/' "$file" || true)
  if [ "$rows" != "29" ]; then
    echo "FAIL: receipt must have exactly 29 gate rows with run URLs, found $rows" >&2
    rc=1
  fi
  for pair in success:19 failure:8 neutral:2; do
    word=${pair%%:*}; want=${pair##*:}
    n=$(grep -c "^| .* | $word | https://" "$file" || true)
    if [ "$n" != "$want" ]; then
      echo "FAIL: receipt must record $want $word rows, found $n" >&2
      rc=1
    fi
  done

  while IFS='|' read -r gate conclusion; do
    [ -n "$gate" ] || continue
    n=$(grep -c -F "| $gate | $conclusion | https://github.com/catachresis-colloquium/IDApTIK/" "$file" || true)
    if [ "$n" != "1" ]; then
      echo "FAIL: $gate must appear exactly once as $conclusion with a run URL, found $n" >&2
      rc=1
    fi
    if [ "$conclusion" = "failure" ]; then
      # Failing gates are named in prose too, not only in the table.
      n=$(grep -c -F "$gate" "$file" || true)
      if [ "$n" -lt 2 ]; then
        echo "FAIL: failing gate $gate must also be named in prose" >&2
        rc=1
      fi
    fi
  done <<EOF
$EXPECTED
EOF

  for needle in \
    "9fec69bc470c9457a436fd5c9396432be1c4a73b" \
    "9543f212828569807bc7702e3d38c332c4a0e01c" \
    "29 check runs = 19 success / 8 failure / 2 neutral" \
    "23 evidenced-fixture + 6 external" \
    "not evidenced green in CI by this receipt"; do
    if ! grep -q -F "$needle" "$file"; then
      echo "FAIL: receipt must state: $needle" >&2
      rc=1
    fi
  done

  if grep -qi "all green\|all checks pass\|29 success" "$file"; then
    echo "FAIL: receipt must not claim all green / all checks pass" >&2
    rc=1
  fi
  return $rc
}

expect_pass() {
  checks=$((checks + 1))
  if ! check_receipt "$1" >"$tmp/out" 2>&1; then
    echo "FAIL: $2 should pass:" >&2; cat "$tmp/out" >&2
    failures=$((failures + 1))
  fi
}
expect_fail() {
  checks=$((checks + 1))
  if check_receipt "$1" >"$tmp/out" 2>&1; then
    echo "FAIL: $2 should be refused but passed" >&2
    failures=$((failures + 1))
  elif ! grep -q -F "$3" "$tmp/out"; then
    echo "FAIL: $2 refused for the wrong reason (want: $3):" >&2; cat "$tmp/out" >&2
    failures=$((failures + 1))
  fi
}

expect_pass "$RECEIPT" "recorded receipt"

# Mutants: each deliberately bad receipt must be refused by name.
grep -v '^| fmt (rustfmt' "$RECEIPT" > "$tmp/drop-row.md"
expect_fail "$tmp/drop-row.md" "dropped failing gate row" "exactly 29 gate rows"

sed 's/| fmt (rustfmt --check) | failure |/| fmt (rustfmt --check) | success |/' "$RECEIPT" > "$tmp/flip.md"
expect_fail "$tmp/flip.md" "failure flipped to success" "must record 8 failure rows"

sed 's/| Summary | success |/| CodeQL | success |/' "$RECEIPT" > "$tmp/dup.md"
expect_fail "$tmp/dup.md" "duplicated gate replacing another" "Summary must appear exactly once"

sed 's|https://github.com/catachresis-colloquium/IDApTIK/actions/runs/50154444715/job/154660475251|not-a-url|' "$RECEIPT" > "$tmp/no-url.md"
expect_fail "$tmp/no-url.md" "run URL stripped" "exactly 29 gate rows"

cp "$RECEIPT" "$tmp/all-green.md"; printf '\nAll green.\n' >> "$tmp/all-green.md"
expect_fail "$tmp/all-green.md" "all-green claim appended" "must not claim all green"

sed 's/29 check runs = 19 success \/ 8 failure \/ 2 neutral/29 check runs, all reported/' "$RECEIPT" > "$tmp/no-counts.md"
expect_fail "$tmp/no-counts.md" "denominator counts removed" "must state: 29 check runs"

sed 's/9fec69bc470c9457a436fd5c9396432be1c4a73b/HEAD/' "$RECEIPT" > "$tmp/no-head.md"
expect_fail "$tmp/no-head.md" "head SHA removed" "must state: 9fec69b"

sed 's/| Mergify Merge Queue | neutral |/| Mergify Merge Queue | success |/' "$RECEIPT" > "$tmp/neutral-flip.md"
expect_fail "$tmp/neutral-flip.md" "neutral flipped to success" "must record 2 neutral rows"

sed 's/| Creusot proof | failure |/| Creusot proof | failed |/' "$RECEIPT" > "$tmp/typo.md"
expect_fail "$tmp/typo.md" "conclusion typo" "exactly 29 gate rows"

: > "$tmp/empty.md"
expect_fail "$tmp/empty.md" "empty receipt" "exactly 29 gate rows"

echo "ci-receipts negative controls: $checks checks, $failures failures"
[ "$failures" = "0" ]
