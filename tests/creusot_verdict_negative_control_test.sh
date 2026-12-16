#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Negative controls for the shared Creusot verdict gate (#296, Refs #296).
#
# The "Shared kernel proof / Creusot verdict" check run is the verdict job
# of hyperpolymath/proven-cicd-and-workflows' creusot-gate workflow, called
# from .github/workflows/creusot-shared-canary.yml. It reduces the detect,
# theatre and prove job results plus the prove step's execution receipt to
# one class: Verified only when every observation agrees, a named refusal
# otherwise. A verdict gate that has never been seen to refuse a bad
# combination is not evidence -- it could be printing Verified for
# anything. This suite fetches verdict.sh at exactly the SHA the canary
# workflow pins (parsed from that workflow at run time, so the control can
# never drift from the gate it controls) and feeds it observation sets:
#
#   paired positive  a fully consistent successful execution is Verified,
#                    and a consistent caller failure is PolicyStepFailed
#                    (status 1), so the gate can say both yes and no;
#   refusals         each single mutation of the positive set -- failed
#                    detect, failed theatre, cancelled prove, proof step
#                    skipped, controls not passed, receipt bound to a
#                    different revision, incomplete crate count, outcome
#                    disagreeing with exit code, invalid obligation
#                    scope -- must be refused with its named class and
#                    status 2, never Verified;
#   scope honesty    no obligations plus a skipped prove is
#                    NotApplicable and claims no proof success, while no
#                    obligations plus a successful prove is a conflict
#                    and is refused, not celebrated.
#
# Scope, stated honestly: verdict.sh is a pure reducer over environment
# observations, so this suite covers the reduction completely without
# cargo or a prover; it does not cover whether the workflow wires the
# real job results into those variables, which only a CI run of the
# canary itself evidences. Wiring this suite into the verdict job is part
# of the maintainer workflow patch. Until then this is
# `just creusot-verdict-test`, not part of the offline fixture-tests lane:
# it needs git and network to fetch the pinned gate, and a missing
# prerequisite or a failed fetch is a hard failure, never a skip.
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
checks=0
failures=0

pass() { checks=$((checks + 1)); printf '  ok: %s\n' "$1"; }
fail() { printf '  FAIL: %s\n' "$1" >&2; failures=$((failures + 1)); }

command -v git >/dev/null 2>&1 || {
  echo "creusot-verdict control: git is required to fetch the pinned gate; a missing prerequisite is a hard failure, not a skip" >&2
  exit 2
}

# The pin comes from the caller workflow itself: one uses: line, one SHA.
CANARY="$ROOT/.github/workflows/creusot-shared-canary.yml"
PIN="$(grep -oE 'hyperpolymath/proven-cicd-and-workflows/\.github/workflows/creusot-gate\.yml@[0-9a-f]{40}' "$CANARY" | head -n 1 | sed 's/.*@//')"
if [[ ! "$PIN" =~ ^[0-9a-f]{40}$ ]]; then
  echo "creusot-verdict control: cannot parse the pinned suite SHA from $CANARY -- NO CHECK WAS PERFORMED" >&2
  exit 2
fi

SUITE="$TMP/suite"
git init --quiet "$SUITE" || exit 2
git -C "$SUITE" remote add origin https://github.com/hyperpolymath/proven-cicd-and-workflows.git
if ! git -C "$SUITE" fetch --quiet --no-tags --depth=1 origin "$PIN"; then
  echo "creusot-verdict control: fetching the pinned gate at $PIN failed -- NO CHECK WAS PERFORMED" >&2
  exit 2
fi
git -C "$SUITE" checkout --quiet --detach --force FETCH_HEAD || exit 2
if [[ "$(git -C "$SUITE" rev-parse HEAD)" != "$PIN" ]]; then
  echo "creusot-verdict control: fetched gate is not at the pinned SHA $PIN -- NO CHECK WAS PERFORMED" >&2
  exit 2
fi
VERDICT="$SUITE/actions/creusot-check/verdict.sh"
[[ -f "$VERDICT" ]] || {
  echo "creusot-verdict control: $VERDICT absent at the pinned SHA -- NO CHECK WAS PERFORMED" >&2
  exit 2
}
printf 'gate under control: proven-cicd-and-workflows@%s actions/creusot-check/verdict.sh\n' "$PIN"

SRC_REV="aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
SUITE_REV="bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"

# The paired-positive observation set: every job succeeded, the receipt is
# bound to the expected revisions, controls passed, one crate expected,
# attempted and completed, outcome and exit code agree. Each refusal case
# below mutates exactly one observation of this set (named in its label),
# so red/green is attributable to the mutation alone.
declare -A BASE=(
  [R_DETECT]=success
  [R_THEATRE]=success
  [OBLIGATIONS]=true
  [R_PROVE]=success
  [PROOF_STEP_OUTCOME]=success
  [EXPECTED_SOURCE_REVISION]="$SRC_REV"
  [SOURCE_REVISION]="$SRC_REV"
  [EXPECTED_SUITE_REVISION]="$SUITE_REV"
  [SUITE_REVISION]="$SUITE_REV"
  [EXECUTION_STAGE]=substantive
  [EXECUTION_OUTCOME]=passed
  [CONTROLS_PASSED]=true
  [PROOF_STARTED]=true
  [PROOF_COMPLETED]=true
  [CRATES_EXPECTED]=1
  [CRATES_ATTEMPTED]=1
  [CRATES_COMPLETED]=1
  [PROOF_EXIT_CODE]=0
)

OUT=""
RC=0
GH_OUT=""
run_verdict() { # [KEY=VALUE ...] mutations over BASE
  local -A env=()
  local k kv
  for k in "${!BASE[@]}"; do env["$k"]="${BASE[$k]}"; done
  for kv in "$@"; do env["${kv%%=*}"]="${kv#*=}"; done
  GH_OUT="$TMP/github-output"
  : > "$GH_OUT"
  local -a args=()
  for k in "${!env[@]}"; do args+=("$k=${env[$k]}"); done
  RC=0
  OUT="$(env -i PATH="$PATH" GITHUB_OUTPUT="$GH_OUT" "${args[@]}" \
    bash "$VERDICT" 2>&1)" || RC=$?
}

expect() { # <name> <expected-status> <expected-class>
  if [[ "$RC" -eq "$2" && "$OUT" == *"Creusot execution: $3 "* ]] \
     && grep -qx "execution_class=$3" "$GH_OUT"; then
    pass "$1 (status $RC, $3)"
  else
    fail "$1 (status $RC, expected $2/$3; gate output was: $OUT; GITHUB_OUTPUT was: $(cat "$GH_OUT"))"
  fi
}

# Paired positives: the gate can say yes, and can say a caller no.
run_verdict
expect 'consistent successful execution is Verified' 0 Verified
run_verdict EXECUTION_OUTCOME=failed PROOF_EXIT_CODE=1 \
  PROOF_STEP_OUTCOME=failure R_PROVE=failure
expect 'consistent caller failure is PolicyStepFailed' 1 PolicyStepFailed

# Scope honesty: nothing to prove is NotApplicable, not Verified; a prove
# success with no obligations is a conflict, not a celebration.
run_verdict OBLIGATIONS=false R_PROVE=skipped
expect 'no obligations, prove skipped is NotApplicable' 0 NotApplicable
if [[ "$OUT" == *'no proof success is claimed'* ]]; then
  pass 'NotApplicable claims no proof success'
else
  fail "NotApplicable claims no proof success (gate output was: $OUT)"
fi
run_verdict OBLIGATIONS=false
expect 'no obligations but prove succeeded is refused' 2 Unclassified

# Refusals: one mutation each from the Verified set.
run_verdict R_DETECT=failure
expect 'failed detect is refused' 2 PreflightFailed
run_verdict R_THEATRE=failure
expect 'failed theatre is refused' 2 PrerequisiteMissing
run_verdict R_PROVE=cancelled
expect 'cancelled prove is refused' 2 Unclassified
run_verdict R_PROVE=skipped PROOF_STEP_OUTCOME=skipped
expect 'skipped proof step with obligations is refused' 2 PrerequisiteMissing
run_verdict CONTROLS_PASSED=false
expect 'controls not passed is refused' 2 Unclassified
run_verdict SOURCE_REVISION=cccccccccccccccccccccccccccccccccccccccc
expect 'receipt for a different source revision is refused' 2 Unclassified
run_verdict CRATES_EXPECTED=2 CRATES_ATTEMPTED=2
expect 'incomplete crate execution is refused' 2 Unclassified
run_verdict PROOF_EXIT_CODE=1
expect 'passed outcome with nonzero exit is refused' 2 Unclassified
run_verdict OBLIGATIONS=yes
expect 'invalid obligation scope is refused' 2 Unclassified

printf 'creusot-verdict control: %s checks, %s failures\n' "$checks" "$failures"
[[ "$failures" -eq 0 ]]
