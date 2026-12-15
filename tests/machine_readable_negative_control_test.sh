#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Negative controls for the machine-readable gate (#296): the real
# scripts/machine_readable_check.sh, with the real pinned DEED linter and
# K9 validator, must reject malformed DEED and K9 inputs -- and accept the
# unmutated layout in the same run, so red/green is attributable to the
# mutation alone.
#
# The migration suite (tests/machine_readable_migration_test.sh) stubs the
# validators to prove ordering and fail-closed prerequisites; it cannot
# prove the pinned tools themselves reject bad input. This suite runs the
# gate unstubbed against a throwaway copy of the layout it validates, so
# the deliberately bad fixtures never redden the real tree.
#
# Like the gate itself this needs node, git, and network access to fetch
# the pinned standards tools and Nickel (or IDAPTIK_STANDARDS_DIR /
# K9_NICKEL pointing at the pinned revisions, which the gate verifies).
# It is therefore deliberately not part of the offline fixture-tests lane.
# A missing prerequisite is a hard failure, never a skip: a control that
# silently does not run proves nothing.
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
checks=0
failures=0

pass() { checks=$((checks + 1)); printf '  ok: %s\n' "$1"; }
fail() { printf '  FAIL: %s\n' "$1" >&2; failures=$((failures + 1)); }

for tool in node git; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    printf 'machine-readable-negative-control-test: %s is required (same prerequisite as the gate)\n' "$tool" >&2
    exit 2
  fi
done

# Copy exactly the layout the gate validates (plus the files its final
# migration stage inspects) into a fresh throwaway tree.
make_layout() {
  local dir="$1"
  mkdir -p "$dir/scripts" "$dir/tests" "$dir/.well-known" \
    "$dir/.github/workflows" "$dir/docs" "$dir/.machine_readable"
  cp "$ROOT/IDApTIK_chora.deed" "$ROOT/0-AI-MANIFEST.deed" \
    "$ROOT/coordination.k9" "$ROOT/AGENTS.md" "$ROOT/justfile" \
    "$ROOT/launcher.sh" "$dir/"
  cp "$ROOT/.well-known/ai.txt" "$dir/.well-known/"
  cp "$ROOT/.github/workflows/ci.yml" "$dir/.github/workflows/"
  cp "$ROOT/docs/PROJECT-GOVERNANCE-BINDING.adoc" "$dir/docs/"
  cp "$ROOT/scripts/machine_readable_check.sh" \
    "$ROOT/scripts/coordination_k9_check.sh" \
    "$ROOT/scripts/must_check.sh" "$dir/scripts/"
  cp "$ROOT/tests/machine_readable_migration_test.sh" "$dir/tests/"
  cp -r "$ROOT/.machine_readable/contractiles" "$dir/.machine_readable/"
}

OUT=""
RC=0
run_gate() {
  local dir="$1"
  RC=0
  OUT="$(bash "$dir/scripts/machine_readable_check.sh" 2>&1)" || RC=$?
}

expect_contains() {
  local name="$1" needle="$2"
  if [[ "$OUT" == *"$needle"* ]]; then
    pass "$name"
  else
    fail "$name (missing: $needle; gate output was: $OUT)"
  fi
}

expect_absent() {
  local name="$1" needle="$2"
  if [[ "$OUT" == *"$needle"* ]]; then
    fail "$name (unexpected: $needle)"
  else
    pass "$name"
  fi
}

SUCCESS='machine-readable: DEED, K9 components, Nickel runners, and coordination checks passed'

# Paired positive: the unmutated layout passes the whole gate.
POS="$TMP/positive"
make_layout "$POS"
run_gate "$POS"
if [ "$RC" -eq 0 ]; then
  pass 'accepts the unmutated DEED/K9 layout'
else
  fail "accepts the unmutated DEED/K9 layout (status $RC; gate output was: $OUT)"
fi
expect_contains 'positive run reports both deeds OK' "OK   $POS/IDApTIK_chora.deed"
expect_contains 'positive run reports all K9 components conforming' '[k9] 6 file(s) conforming'
expect_contains 'positive run reaches the success line' "$SUCCESS"

# Malformed DEED, syntax: a second form trailing the project deed. A deed
# is exactly one form; the pinned linter must say so, by name.
BAD_DEED="$TMP/bad-deed-trailing"
make_layout "$BAD_DEED"
printf '\n(repo-deed :schema-version "1.0.0")\n' >> "$BAD_DEED/IDApTIK_chora.deed"
run_gate "$BAD_DEED"
if [ "$RC" -eq 1 ]; then
  pass 'rejects a deed with trailing content (status 1)'
else
  fail "rejects a deed with trailing content (status $RC; gate output was: $OUT)"
fi
expect_contains 'trailing-deed rejection names the file' "FAIL $BAD_DEED/IDApTIK_chora.deed:"
expect_contains 'trailing-deed rejection gives the reason' 'trailing content after the form'
expect_absent 'trailing-deed run never reaches K9 validation' '[k9]'
expect_absent 'trailing-deed run never reports success' "$SUCCESS"

# Malformed DEED, semantics: the startup deed without its schema version.
# Guard the mutation itself so fixture drift fails loudly instead of
# silently testing an unmutated file.
BAD_SCHEMA="$TMP/bad-deed-schema"
make_layout "$BAD_SCHEMA"
if grep -q ':schema-version' "$BAD_SCHEMA/0-AI-MANIFEST.deed"; then
  sed -i '/:schema-version/d' "$BAD_SCHEMA/0-AI-MANIFEST.deed"
  run_gate "$BAD_SCHEMA"
  if [ "$RC" -eq 1 ]; then
    pass 'rejects a deed with no schema version (status 1)'
  else
    fail "rejects a deed with no schema version (status $RC; gate output was: $OUT)"
  fi
  expect_contains 'schema rejection names the file' "FAIL $BAD_SCHEMA/0-AI-MANIFEST.deed:"
  expect_contains 'schema rejection gives the reason' 'exactly one :schema-version'
  expect_absent 'schema run never reports success' "$SUCCESS"
else
  fail 'mutation guard: 0-AI-MANIFEST.deed no longer carries :schema-version to remove'
fi

# Malformed K9: the must component without its K9! envelope. The deeds
# must pass first (stage order), then the pinned K9 validator must reject
# the component by rule and name.
BAD_K9="$TMP/bad-k9-envelope"
make_layout "$BAD_K9"
MUST="$BAD_K9/.machine_readable/contractiles/must/must.k9.ncl"
if [ "$(head -n 1 "$MUST")" = 'K9!' ]; then
  sed -i '1d' "$MUST"
  run_gate "$BAD_K9"
  if [ "$RC" -eq 1 ]; then
    pass 'rejects a K9 component with no envelope (status 1)'
  else
    fail "rejects a K9 component with no envelope (status $RC; gate output was: $OUT)"
  fi
  expect_contains 'K9 run passes the deed stage first' "OK   $BAD_K9/IDApTIK_chora.deed"
  expect_contains 'K9 rejection cites the envelope rule' 'K9-S012'
  expect_contains 'K9 rejection names the component' "$MUST"
  expect_absent 'K9 run never reports success' "$SUCCESS"
else
  fail 'mutation guard: must.k9.ncl no longer opens with the K9! envelope to remove'
fi

printf 'machine-readable-negative-control-test: %d checks, %d failure(s)\n' "$checks" "$failures"
[ "$failures" -eq 0 ]
