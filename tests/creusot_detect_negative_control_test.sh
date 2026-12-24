#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Negative controls for the shared Creusot detect gate (#296, Refs #296).
#
# Detect is the first phase of hyperpolymath/proven-cicd-and-workflows'
# creusot-check, called from .github/workflows/creusot-shared-canary.yml
# over crates/idaptik-kernel. Every later phase trusts its facts:
# theatre fires T1 only when claims=true and obligations=false, prove
# runs only when obligations=true, and the verdict reducer refuses a
# prove success when obligations=false. A detector that under-reports
# obligations silently skips proof; one that over-reports lookalikes
# manufactures obligations no crate carries. This suite fetches the
# gate script at exactly the SHA the canary workflow pins (parsed from
# that workflow at run time, so the control can never drift from the
# gate it controls) and runs its detect phase over throwaway trees:
#
#   paired positives  a silent tree reports obligations=false,
#                     claims=false and an empty crate list; a package
#                     depending on creusot-std reports
#                     obligations=true, its version, and itself in
#                     the crate list, so the gate can say both;
#   claim honesty     a "verified with Creusot" claim with nothing
#                     behind it is claims=true/obligations=false
#                     (the exact pair theatre T1 consumes), while a
#                     roadmap sentence is not a claim;
#   lookalikes        creusot-std named under [features], commented
#                     out, under [workspace.dependencies] in a
#                     package root, under [package.metadata], or in
#                     a virtual workspace root selects nothing;
#   spellings         table-header, dev-dependencies dotted-key and
#                     target-table forms select their package, and a
#                     nested crate is listed by its directory.
#
# Scope, stated honestly: the throwaway trees carry no .rs files, so
# this suite needs no cargo and does not cover contract/trusted
# counting from Rust source, which needs the gate's pinned source
# reader; contract_count/trusted_count are asserted zero here, not
# evidenced as counters. The upstream suite
# (actions/creusot-check/test.sh at the pinned SHA) covers the reader,
# but this repo's CI does not run it -- wiring either suite into the
# detect job is part of the maintainer workflow patch. Until then this
# is `just creusot-detect-test`, not part of the offline fixture-tests
# lane: it needs git and network to fetch the pinned gate, and a
# missing prerequisite or a failed fetch is a hard failure, never a
# skip.
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
checks=0
failures=0

pass() { checks=$((checks + 1)); printf '  ok: %s\n' "$1"; }
fail() { printf '  FAIL: %s\n' "$1" >&2; failures=$((failures + 1)); }

command -v git >/dev/null 2>&1 || {
  echo "creusot-detect control: git is required to fetch the pinned gate; a missing prerequisite is a hard failure, not a skip" >&2
  exit 2
}

# The pin comes from the caller workflow itself: one uses: line, one SHA.
CANARY="$ROOT/.github/workflows/creusot-shared-canary.yml"
PIN="$(grep -oE 'hyperpolymath/proven-cicd-and-workflows/\.github/workflows/creusot-gate\.yml@[0-9a-f]{40}' "$CANARY" | head -n 1 | sed 's/.*@//')"
if [[ ! "$PIN" =~ ^[0-9a-f]{40}$ ]]; then
  echo "creusot-detect control: cannot parse the pinned suite SHA from $CANARY -- NO CHECK WAS PERFORMED" >&2
  exit 2
fi

SUITE="$TMP/suite"
git init --quiet "$SUITE" || exit 2
git -C "$SUITE" remote add origin https://github.com/hyperpolymath/proven-cicd-and-workflows.git
if ! git -C "$SUITE" fetch --quiet --no-tags --depth=1 origin "$PIN"; then
  echo "creusot-detect control: fetching the pinned gate at $PIN failed -- NO CHECK WAS PERFORMED" >&2
  exit 2
fi
git -C "$SUITE" checkout --quiet --detach --force FETCH_HEAD || exit 2
if [[ "$(git -C "$SUITE" rev-parse HEAD)" != "$PIN" ]]; then
  echo "creusot-detect control: fetched gate is not at the pinned SHA $PIN -- NO CHECK WAS PERFORMED" >&2
  exit 2
fi
CHECKER="$SUITE/actions/creusot-check/check.sh"
[[ -f "$CHECKER" ]] || {
  echo "creusot-detect control: $CHECKER absent at the pinned SHA -- NO CHECK WAS PERFORMED" >&2
  exit 2
}
printf 'gate under control: proven-cicd-and-workflows@%s actions/creusot-check/check.sh (detect phase)\n' "$PIN"

OUT=""
RC=0
FACTS=""
run_detect() { # <tree>
  FACTS="$TMP/facts-$(basename "$1")"
  RC=0
  OUT="$(CREUSOT_GATE_PHASE=detect WORKING_DIRECTORY="$1" \
    CREUSOT_FACTS="$FACTS" bash "$CHECKER" 2>&1)" || RC=$?
}

expect_fact() { # <name> <exact key=value line>
  if [[ "$RC" -eq 0 ]] && grep -qx "$2" <<< "$OUT"; then
    pass "$1 ($2)"
  else
    fail "$1 (status $RC, missing fact: $2; gate output was: $OUT)"
  fi
}

expect_crates() { # <name> <expected crate list, possibly empty>
  local got=""
  [[ -f "$FACTS/crates" ]] && got="$(cat "$FACTS/crates")"
  if [[ "$got" = "$2" ]]; then
    pass "$1 (crates: ${2:-<empty>})"
  else
    fail "$1 (crates file was: ${got:-<empty>}, expected: ${2:-<empty>})"
  fi
}

tree() { # <name> <cargo-toml body or -> [readme body]
  local dir="$TMP/$1"
  mkdir -p "$dir"
  [[ "$2" = "-" ]] || printf '%s\n' "$2" > "$dir/Cargo.toml"
  [[ $# -lt 3 ]] || printf '%s\n' "$3" > "$dir/README.md"
  printf '%s' "$dir"
}

PKG='[package]
name = "fixture"
version = "0.0.0"'

# Paired positive, silent half: nothing claimed, nothing owed.
SILENT="$(tree silent - '# Fixture

No verification claims here.')"
run_detect "$SILENT"
expect_fact 'silent tree has no obligations' 'obligations=false'
expect_fact 'silent tree has no claims' 'claims=false'
expect_fact 'silent tree has no version' 'creusot_version='
expect_fact 'silent tree counts no contracts' 'contract_count=0'
expect_fact 'silent tree counts no trusted' 'trusted_count=0'
expect_crates 'silent tree lists no crates' ''

# Claim honesty: the exact pair theatre T1 consumes, and a roadmap
# sentence is not a claim.
CLAIM="$(tree claim - '# Fixture

This crate is verified with Creusot.')"
grep -qx 'This crate is verified with Creusot.' "$CLAIM/README.md" || {
  echo "creusot-detect control: claim fixture drifted -- NO CHECK WAS PERFORMED" >&2
  exit 2
}
run_detect "$CLAIM"
expect_fact 'unbacked claim is seen' 'claims=true'
expect_fact 'unbacked claim creates no obligations' 'obligations=false'
ROADMAP="$(tree roadmap - '# Fixture

Planned: this crate would be verified with Creusot.')"
run_detect "$ROADMAP"
expect_fact 'roadmap sentence is not a claim' 'claims=false'

# Paired positive, obligated half: inline dependency selects the
# package, reports its version and lists the crate directory.
INLINE="$(tree inline "$PKG

[dependencies]
creusot-std = \"0.15.0\"")"
grep -qx 'creusot-std = "0.15.0"' "$INLINE/Cargo.toml" || {
  echo "creusot-detect control: inline fixture drifted -- NO CHECK WAS PERFORMED" >&2
  exit 2
}
run_detect "$INLINE"
expect_fact 'inline dependency is an obligation' 'obligations=true'
expect_fact 'inline dependency reports its version' 'creusot_version=0.15.0'
expect_crates 'inline dependency lists the root crate' '.'

# Spellings that must select: table header in a nested crate,
# dev-dependencies dotted key, target table.
NESTED="$TMP/nested"
mkdir -p "$NESTED/crates/kernel"
printf '%s\n\n[dependencies.creusot-std]\nversion = "0.15.0"\n' "$PKG" \
  > "$NESTED/crates/kernel/Cargo.toml"
run_detect "$NESTED"
expect_fact 'table-header dependency is an obligation' 'obligations=true'
expect_crates 'nested crate is listed by directory' 'crates/kernel'
DEV="$(tree dev "$PKG

[dev-dependencies]
creusot-std.version = \"0.15.0\"")"
run_detect "$DEV"
expect_fact 'dev-dependencies dotted key is an obligation' 'obligations=true'
TARGET="$(tree target "$PKG

[target.'cfg(unix)'.dependencies]
creusot-std = \"0.15.0\"")"
run_detect "$TARGET"
expect_fact 'target-table dependency is an obligation' 'obligations=true'

# Lookalikes that must select nothing: the name in the wrong table, a
# comment, or a virtual workspace root is not an obligation.
for spec in \
  "features|$PKG

[features]
creusot-std = []" \
  "commented|$PKG

[dependencies]
# creusot-std = \"0.15.0\"" \
  "workspace-deps|$PKG

[workspace.dependencies]
creusot-std = \"0.15.0\"" \
  "metadata|$PKG

[package.metadata.docs]
creusot-std = \"0.15.0\"" \
  "virtual|[workspace]
members = []

[dependencies]
creusot-std = \"0.15.0\""
do
  name="${spec%%|*}"
  dir="$(tree "lookalike-$name" "${spec#*|}")"
  run_detect "$dir"
  expect_fact "lookalike $name selects nothing" 'obligations=false'
  expect_crates "lookalike $name lists no crates" ''
done

# A missing tree is no check performed, never obligations=false.
run_detect "$TMP/does-not-exist"
if [[ "$RC" -eq 2 && "$OUT" == *'NO CHECK WAS PERFORMED'* ]]; then
  pass 'missing tree is refused (status 2)'
else
  fail "missing tree is refused (status $RC, expected 2; gate output was: $OUT)"
fi

printf 'creusot-detect control: %s checks, %s failures\n' "$checks" "$failures"
[[ "$failures" -eq 0 ]]
