#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Negative controls for the pull-request closing-keyword
# guard (Refs issue 296).
#
# The failure this pins: GitHub's closing-keyword parser
# is negation-blind, so a body sentence saying an issue
# must stay open, written with a closing keyword before
# the hash reference, auto-closed that issue on merge --
# issue 309 on PR 400, issue 334 on PR 402, and issue 296
# on PR 401, each reopened by hand afterwards.
# scripts/check-pr-closing-keywords.sh must reject every
# such shape unless the exact issue is declared with
# --allow, and must fail closed on no input, a missing
# file, and an unknown option: a guard that passes
# vacuously is the shape issue 296 exists to catch.
#
# Scope, stated plainly: offline fixtures over the
# checker only. This does not read GitHub and does not
# prove any posted body was checked; CI step wiring
# needs the maintainer workflow patch (the
# fixtures-and-must job enumerates steps).
set -u

cd "$(dirname "$0")/.." || exit 1
CHECKER="scripts/check-pr-closing-keywords.sh"
[ -f "$CHECKER" ] || { echo "pr-closing-keyword control: $CHECKER not found" >&2; exit 2; }

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
checks=0
failures=0

# expect_rc <name> <wanted-rc> <args...>: body on stdin
# is written to a fixture file first, so file and stdin
# routes are both exercised by the cases below.
expect_rc() {
  name=$1
  want=$2
  shift 2
  checks=$((checks + 1))
  bash "$CHECKER" "$@" >"$tmp/out" 2>"$tmp/err"
  rc=$?
  if [ "$rc" != "$want" ]; then
    echo "FAIL: $name: wanted exit $want, got $rc" >&2
    cat "$tmp/err" >&2
    failures=$((failures + 1))
  fi
}

fixture() {
  # fixture <name>: body from stdin, path on stdout
  cat >"$tmp/$1.md"
  printf '%s' "$tmp/$1.md"
}

# --- Clean bodies pass ---------------------------------
clean=$(fixture clean <<'BODY'
Refs #296 only; no auto-close intended.
The parent issue stays open until its children land.
BODY
)
expect_rc "clean Refs body passes" 0 "$clean"

spaced=$(fixture spaced <<'BODY'
This change does not close issue 296.
It also does not fix issue 309 or resolve issue 334.
BODY
)
expect_rc "keyword before spelled-out issue passes" 0 "$spaced"

bare=$(fixture bare <<'BODY'
See #296, #309 and #334 for the tracker state.
BODY
)
expect_rc "bare references without keyword pass" 0 "$bare"

prose=$(fixture prose <<'BODY'
The fixture is fixed and the gate is closed to shrinkage.
BODY
)
expect_rc "keywords without a reference pass" 0 "$prose"

# --- The negation trap fails ---------------------------
# Each fixture below is the exact shape that auto-closed
# an issue on merge. The keyword and the hash reference
# are assembled at run time so this test file itself
# never carries the dangerous shape in a posted body.
for kw in close closes closed fix fixes fixed resolve resolves resolved; do
  trap_file=$(printf 'This does not %s #296.\n' "$kw" >"$tmp/trap-$kw.md"; printf '%s' "$tmp/trap-$kw.md")
  expect_rc "negated '$kw' before reference fails" 1 "$trap_file"
done

colon=$(printf 'Closes: #310\n' >"$tmp/colon.md"; printf '%s' "$tmp/colon.md")
expect_rc "colon form fails without --allow" 1 "$colon"

cross=$(printf 'This does not close owner/repo#22.\n' >"$tmp/cross.md"; printf '%s' "$tmp/cross.md")
expect_rc "cross-repository reference fails" 1 "$cross"

url=$(printf 'This does not close https://github.com/owner/repo/issues/22.\n' >"$tmp/url.md"; printf '%s' "$tmp/url.md")
expect_rc "issue URL form fails" 1 "$url"

upper=$(printf 'DOES NOT CLOSE #296\n' >"$tmp/upper.md"; printf '%s' "$tmp/upper.md")
expect_rc "upper-case keyword fails" 1 "$upper"

# --- Declared intentional closure passes ---------------
expect_rc "declared same-repo closure passes" 0 --allow 310 "$colon"
expect_rc "declared cross-repo closure passes" 0 --allow owner/repo#22 "$cross"
expect_rc "declared URL closure passes" 0 --allow owner/repo#22 "$url"

wrong=$(printf 'Closes #311\n' >"$tmp/wrong.md"; printf '%s' "$tmp/wrong.md")
expect_rc "allow for a different issue does not pass" 1 --allow 310 "$wrong"

# --- Fail-closed routes --------------------------------
expect_rc "no input fails closed" 2
expect_rc "missing file fails closed" 2 "$tmp/no-such-body.md"
expect_rc "unknown option fails closed" 2 --bogus "$clean"
expect_rc "bad --allow value fails closed" 2 --allow 'not a ref' "$clean"

printf 'Refs #296 only.\n' | bash "$CHECKER" - >/dev/null 2>&1
rc=$?
checks=$((checks + 1))
[ $rc -eq 0 ] || { echo "FAIL: clean stdin passes" >&2; failures=$((failures + 1)); }

printf 'This does not close #296.\n' | bash "$CHECKER" - >/dev/null 2>&1
rc=$?
checks=$((checks + 1))
[ $rc -eq 1 ] || { echo "FAIL: negated stdin fails" >&2; failures=$((failures + 1)); }

# Multiple files: one clean, one trapping, must fail.
expect_rc "one trapping file among clean fails" 1 "$clean" "$colon"

echo "pr-closing-keyword control: $checks checks, $failures failures"
[ "$failures" -eq 0 ]
