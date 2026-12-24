#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Negative controls for the CodeQL analyze matrix denominator
# (#296, Refs #296).
#
# The analyze (actions, none) and analyze (rust, none) rows in
# docs/verification/negative-controls.md are none-recorded. What the
# existing suites already cover, honestly: tests/ci_security_config_test.sh
# proves the init/analyze refs agree, are recorded in actions.lock under
# this workflow's path, resolve to a sha1-<40hex> commit, and sit on the
# expected step names, with firing fixtures for each. It does not look at
# the matrix at all.
#
# The gap this suite closes: the denominator itself. Deleting the rust
# (or actions) matrix leg, flipping fail-fast on, hardcoding the init
# languages input, or pointing both legs at one SARIF category would
# silently halve or merge the analysis while every existing check stayed
# green -- the check run would simply stop existing, which is the
# vacuous-gate shape #296 exists to catch.
#
# Scope, stated plainly: this guards the workflow's declared matrix and
# wiring (exactly actions+rust, build-mode none, fail-fast false, init
# languages/build-mode taken from the matrix, per-language category).
# It does NOT run CodeQL, does not prove any query fires on bad code,
# and does not prove findings fail anything: the analyze step uploads
# SARIF and the code_scanning ruleset, not this job's exit code, is
# what gates on findings. A query-level control needs a CodeQL CLI
# receipt and remains owed; the inventory rows are not moved by this
# suite alone.
#
# The checker is deliberately structural (bash + awk, no YAML parser
# dependency beyond what the repo already requires) and fail-closed:
# a shape it cannot recognise is a failure naming what it expected,
# never a pass. If the workflow is legitimately restructured, update
# the expectations here in the same change -- that is the point.
set -u

cd "$(dirname "$0")/.." || exit 1
WORKFLOW=".github/workflows/codeql.yml"
[ -f "$WORKFLOW" ] || { echo "codeql-matrix control: $WORKFLOW not found" >&2; exit 2; }

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
checks=0
failures=0

# check_matrix <file>: prints one FAIL line per violated expectation to
# stderr and returns 1 if any fired; silent and 0 when the declared
# denominator and wiring are exactly as expected.
check_matrix() {
  awk '
    function fail(msg) { printf "FAIL: %s\n", msg > "/dev/stderr"; bad = 1 }
    function trim(s) { gsub(/^[ \t]+|[ \t]+$/, "", s); return s }
    /^[ \t]*fail-fast:/ {
      v = trim(substr($0, index($0, ":") + 1)); failfast = v; nfailfast++
    }
    /^[ \t]*- language:/ {
      lang = trim(substr($0, index($0, ":") + 1)); nlegs++
      legs[nlegs] = lang; seen[lang]++
      if (seen[lang] > 1) fail("duplicate matrix language leg: " lang)
      pending = lang; next
    }
    pending != "" && /^[ \t]*build-mode:/ {
      mode = trim(substr($0, index($0, ":") + 1))
      modes[pending] = mode; pending = ""; next
    }
    /^[ \t]*languages:/ {
      init_lang = trim(substr($0, index($0, ":") + 1)); ninitlang++
    }
    /^[ \t]*build-mode:/ && pending == "" {
      init_mode = trim(substr($0, index($0, ":") + 1)); ninitmode++
    }
    /^[ \t]*category:/ {
      category = trim(substr($0, index($0, ":") + 1)); ncategory++
    }
    END {
      if (nfailfast != 1) fail("expected exactly one fail-fast setting, found " nfailfast + 0)
      else if (failfast != "false") fail("fail-fast must be false so one leg cannot cancel the other, found: " failfast)
      if (nlegs != 2) fail("expected exactly 2 matrix legs (actions, rust), found " nlegs + 0)
      if (!("actions" in seen)) fail("matrix leg missing: actions")
      if (!("rust" in seen)) fail("matrix leg missing: rust")
      for (l in seen) {
        if (l != "actions" && l != "rust") fail("unexpected matrix language leg: " l)
        else if (modes[l] != "none") fail("matrix leg " l " must keep build-mode none, found: " (modes[l] == "" ? "(missing)" : modes[l]))
      }
      if (ninitlang != 1) fail("expected exactly one init languages input, found " ninitlang + 0)
      else if (init_lang != "${{ matrix.language }}") fail("init languages must come from the matrix, found: " init_lang)
      if (ninitmode != 1) fail("expected exactly one init build-mode input, found " ninitmode + 0)
      else if (init_mode != "${{ matrix.build-mode }}") fail("init build-mode must come from the matrix, found: " init_mode)
      if (ncategory != 1) fail("expected exactly one analyze category, found " ncategory + 0)
      else if (category != "\"/language:${{ matrix.language }}\"") fail("analyze category must be per-language, found: " category)
      exit bad
    }
  ' "$1"
}

expect_pass() { # $1 label, $2 file
  checks=$((checks + 1))
  if out=$(check_matrix "$2" 2>&1); then
    echo "ok $checks - $1"
  else
    echo "FAIL $checks - $1: checker rejected a good workflow: $out" >&2
    failures=$((failures + 1))
  fi
}

expect_fail() { # $1 label, $2 file, $3 expected reason substring
  checks=$((checks + 1))
  if out=$(check_matrix "$2" 2>&1); then
    echo "FAIL $checks - $1: checker accepted a broken workflow" >&2
    failures=$((failures + 1))
  elif printf '%s' "$out" | grep -qF "$3"; then
    echo "ok $checks - $1 (rejected: $3)"
  else
    echo "FAIL $checks - $1: rejected for the wrong reason, wanted '$3', got: $out" >&2
    failures=$((failures + 1))
  fi
}

mutant() { # $1 name; reads sed script from stdin args... use $2.. as sed args
  name=$1; shift
  sed "$@" "$WORKFLOW" > "$tmp/$name.yml"
  if cmp -s "$WORKFLOW" "$tmp/$name.yml"; then
    echo "FAIL - mutant $name did not change the workflow; the sed pattern no longer matches" >&2
    failures=$((failures + 1)); checks=$((checks + 1))
  fi
  printf '%s' "$tmp/$name.yml"
}

# Paired positive: the real workflow, as committed.
expect_pass "real codeql.yml declares actions+rust, wired per-leg" "$WORKFLOW"

# Each mutant breaks exactly one expectation and must be refused by name.
f=$(mutant no-rust '/- language: rust/,/build-mode: none/d')
expect_fail "dropping the rust leg is refused" "$f" "matrix leg missing: rust"

f=$(mutant no-actions '/- language: actions/,/build-mode: none/d')
expect_fail "dropping the actions leg is refused" "$f" "matrix leg missing: actions"

f=$(mutant dup-rust 's/- language: actions/- language: rust/')
expect_fail "duplicating a leg over the other is refused" "$f" "duplicate matrix language leg: rust"

f=$(mutant failfast 's/fail-fast: false/fail-fast: true/')
expect_fail "fail-fast true is refused" "$f" "fail-fast must be false"

awk '!done && /build-mode: none/ { sub(/build-mode: none/, "build-mode: autobuild"); done = 1 } { print }' \
  "$WORKFLOW" > "$tmp/buildmode.yml"
expect_fail "changing a leg build-mode is refused" "$tmp/buildmode.yml" "must keep build-mode none"

f=$(mutant hardcode-lang 's|languages: ${{ matrix.language }}|languages: rust|')
expect_fail "hardcoding init languages is refused" "$f" "init languages must come from the matrix"

f=$(mutant hardcode-mode 's|build-mode: ${{ matrix.build-mode }}|build-mode: none|')
expect_fail "hardcoding init build-mode is refused" "$f" "init build-mode must come from the matrix"

f=$(mutant shared-category 's|category: "/language:${{ matrix.language }}"|category: "/language:all"|')
expect_fail "merging both legs into one SARIF category is refused" "$f" "analyze category must be per-language"

awk '/- language: rust/ && !done { print "          - language: python"; print "            build-mode: none"; done = 1 } { print }' \
  "$WORKFLOW" > "$tmp/extra-leg.yml"
expect_fail "an unrecorded extra leg is refused" "$tmp/extra-leg.yml" "unexpected matrix language leg: python"

if [ "$failures" -ne 0 ]; then
  echo "codeql-matrix negative controls: $failures failure(s) in $checks checks" >&2
  exit 1
fi
echo "codeql-matrix negative controls: $checks checks, 0 failures"
