#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Negative controls for the shared Creusot theatre gate (#296, Refs #296).
#
# The "Shared kernel proof / Creusot theatre gate" check run is the theatre
# phase of hyperpolymath/proven-cicd-and-workflows' creusot-check, called
# from .github/workflows/creusot-shared-canary.yml with enforce_hollow:
# true over crates/idaptik-kernel. A theatre gate that has never been seen
# to catch theatre is not evidence. This suite fetches the gate script at
# exactly the SHA the canary workflow pins (parsed from that workflow at
# run time, so the control can never drift from the gate it controls) and
# runs its theatre phase over throwaway trees:
#
#   T1  a "verified with Creusot" claim with no obligations behind it must
#       be a hard failure, annotated at the claim's file and line;
#   T2  a creusot-std dependency with no contract must be named hollow --
#       a warning by default, a hard failure under enforce_hollow, which
#       is how this repo calls the gate.
#
# Paired positives in the same run: a silent tree (no claim, no
# obligations) passes and says so, a roadmap sentence is not a claim, and
# the same claim backed by an obligation manifest no longer fires T1, so
# red/green is attributable to the mutation alone.
#
# Scope, stated honestly: the throwaway trees carry no .rs files, so this
# suite needs no cargo and does not cover the contract-bound half of T2
# (a real #[requires] satisfying the gate) or the T3 #[trusted] residue
# listing; both need the gate's pinned Rust source reader. The upstream
# suite (actions/creusot-check/test.sh at the pinned SHA) covers those,
# but this repo's CI does not run it -- wiring either suite into the
# theatre job is part of the maintainer workflow patch. Until then this
# is `just creusot-theatre-test`, not part of the offline fixture-tests
# lane: it needs git and network to fetch the pinned gate, and a missing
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
  echo "creusot-theatre control: git is required to fetch the pinned gate; a missing prerequisite is a hard failure, not a skip" >&2
  exit 2
}

# The pin comes from the caller workflow itself: one uses: line, one SHA.
CANARY="$ROOT/.github/workflows/creusot-shared-canary.yml"
PIN="$(grep -oE 'hyperpolymath/proven-cicd-and-workflows/\.github/workflows/creusot-gate\.yml@[0-9a-f]{40}' "$CANARY" | head -n 1 | sed 's/.*@//')"
if [[ ! "$PIN" =~ ^[0-9a-f]{40}$ ]]; then
  echo "creusot-theatre control: cannot parse the pinned suite SHA from $CANARY -- NO CHECK WAS PERFORMED" >&2
  exit 2
fi

SUITE="$TMP/suite"
git init --quiet "$SUITE" || exit 2
git -C "$SUITE" remote add origin https://github.com/hyperpolymath/proven-cicd-and-workflows.git
if ! git -C "$SUITE" fetch --quiet --no-tags --depth=1 origin "$PIN"; then
  echo "creusot-theatre control: fetching the pinned gate at $PIN failed -- NO CHECK WAS PERFORMED" >&2
  exit 2
fi
git -C "$SUITE" checkout --quiet --detach --force FETCH_HEAD || exit 2
if [[ "$(git -C "$SUITE" rev-parse HEAD)" != "$PIN" ]]; then
  echo "creusot-theatre control: fetched gate is not at the pinned SHA $PIN -- NO CHECK WAS PERFORMED" >&2
  exit 2
fi
CHECKER="$SUITE/actions/creusot-check/check.sh"
[[ -f "$CHECKER" ]] || {
  echo "creusot-theatre control: $CHECKER absent at the pinned SHA -- NO CHECK WAS PERFORMED" >&2
  exit 2
}
printf 'gate under control: proven-cicd-and-workflows@%s actions/creusot-check/check.sh (theatre phase)\n' "$PIN"

OUT=""
RC=0
run_theatre() { # <tree> [enforce_hollow]
  local tree="$1" enforce="${2:-false}"
  RC=0
  OUT="$(CREUSOT_GATE_PHASE=theatre WORKING_DIRECTORY="$tree" \
    ENFORCE_HOLLOW="$enforce" CREUSOT_FACTS="$TMP/facts" \
    bash "$CHECKER" 2>&1)" || RC=$?
}

expect_rc() { # <name> <expected>
  if [[ "$RC" -eq "$2" ]]; then
    pass "$1 (status $RC)"
  else
    fail "$1 (status $RC, expected $2; gate output was: $OUT)"
  fi
}

expect_contains() { # <name> <needle>
  if [[ "$OUT" == *"$2"* ]]; then
    pass "$1"
  else
    fail "$1 (missing: $2; gate output was: $OUT)"
  fi
}

expect_absent() { # <name> <needle>
  if [[ "$OUT" == *"$2"* ]]; then
    fail "$1 (unexpected: $2; gate output was: $OUT)"
  else
    pass "$1"
  fi
}

# Paired positive: a silent tree passes and says it is silent, not
# green-as-assurance.
SILENT="$TMP/silent"
mkdir -p "$SILENT"
printf '# Fixture\n\nNo verification claims here.\n' > "$SILENT/README.md"
run_theatre "$SILENT"
expect_rc 'silent tree passes' 0
expect_contains 'silent tree is named silent' 'this gate is silent, not green-as-assurance'
expect_absent 'silent tree fires no T1' 'T1 Creusot theatre'

# T1: a claim with nothing behind it is a hard failure at its line.
# Guard the mutation itself so fixture drift fails loudly.
T1="$TMP/t1-claim"
mkdir -p "$T1"
printf '# Fixture\n\nThis crate is verified with Creusot.\n' > "$T1/README.md"
grep -qx 'This crate is verified with Creusot.' "$T1/README.md" || {
  echo "creusot-theatre control: T1 fixture drifted -- NO CHECK WAS PERFORMED" >&2
  exit 2
}
run_theatre "$T1"
expect_rc 'T1 claim with no obligations is rejected' 1
expect_contains 'T1 rejection annotates the claim at its line' \
  '::error file=README.md,line=3::T1 Creusot theatre'
expect_contains 'T1 rejection names the missing backing' \
  'no crate depends on creusot-std'

# A roadmap sentence is not a claim.
ROADMAP="$TMP/roadmap"
mkdir -p "$ROADMAP"
printf '# Fixture\n\nPlanned: this crate would be verified with Creusot.\n' \
  > "$ROADMAP/README.md"
run_theatre "$ROADMAP"
expect_rc 'roadmap sentence passes' 0
expect_absent 'roadmap sentence fires no T1' 'T1 Creusot theatre'

# T2: a creusot-std dependency with no contract is hollow. Warning by
# default; a hard failure under enforce_hollow, as this repo calls it.
HOLLOW="$TMP/t2-hollow"
mkdir -p "$HOLLOW"
printf '[package]\nname = "fixture"\nversion = "0.0.0"\n\n[dependencies]\ncreusot-std = "0.15.0"\n' \
  > "$HOLLOW/Cargo.toml"
grep -qx 'creusot-std = "0.15.0"' "$HOLLOW/Cargo.toml" || {
  echo "creusot-theatre control: T2 fixture drifted -- NO CHECK WAS PERFORMED" >&2
  exit 2
}
run_theatre "$HOLLOW"
expect_rc 'T2 hollow dependency warns by default' 0
expect_contains 'T2 hollow dependency is named' '::warning::T2 hollow'
run_theatre "$HOLLOW" true
expect_rc 'T2 hollow dependency fails under enforce_hollow' 1
expect_contains 'T2 enforced rejection is an error' '::error::T2 hollow'

# Paired positive for T1: the same claim, now backed by an obligation
# manifest, no longer fires T1 (T2 still names the missing contract).
BACKED="$TMP/claim-backed"
mkdir -p "$BACKED"
cp "$T1/README.md" "$BACKED/README.md"
cp "$HOLLOW/Cargo.toml" "$BACKED/Cargo.toml"
run_theatre "$BACKED"
expect_rc 'claim backed by obligations passes T1' 0
expect_absent 'backed claim fires no T1' 'T1 Creusot theatre'
expect_contains 'backed claim still names the hollow dependency' \
  '::warning::T2 hollow'

printf 'creusot-theatre control: %s checks, %s failures\n' "$checks" "$failures"
[[ "$failures" -eq 0 ]]
