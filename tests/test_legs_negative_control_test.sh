#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Negative controls for the test-ghost / bevy-frontend test legs
# (#296, Refs #296).
#
# The test-ghost (core/tui/ffi + clippy + fmt) and bevy-frontend
# (tests + clippy) rows in docs/verification/negative-controls.md are
# none-recorded. What neighbouring suites already cover, honestly:
# the fmt suite (#355) proves rustfmt --check rejects unformatted
# files, and the clippy suite (PR #365, not yet merged) targets the
# clippy legs. Neither looks at the cargo-test legs or at how the
# two jobs propagate a failure.
#
# The gap this suite closes: the declared test denominator and its
# failure propagation. Dropping a package from the justfile
# test-ghost recipe, pointing bevy-frontend at the wrong package,
# appending `|| true`, adding continue-on-error, or losing the
# PIPESTATUS capture in the bevy job would each silently shrink or
# green-wash the gate while every existing check stayed green --
# the vacuous-gate shape #296 exists to catch.
#
# Scope, stated plainly: this guards the declared denominator and
# wiring (exactly the eight test-ghost packages, --no-fail-fast, seven clippy
# packages, fmt check; bevy test+clippy on idaptik-bevy with
# -D warnings; exit-code propagation in both jobs; no
# continue-on-error, no `|| true` on a gate line). It does NOT run
# cargo test and does not prove a deliberately failing test turns
# either job red: that receipt needs a cargo run and remains owed.
# The inventory rows are not moved by this suite alone.
#
# The checker is deliberately structural (bash + awk, no YAML
# parser dependency beyond what the repo already requires) and
# fail-closed: a shape it cannot recognise is a failure naming what
# it expected, never a pass. If the jobs or recipe are legitimately
# restructured, update the expectations here in the same change --
# that is the point.
set -u

cd "$(dirname "$0")/.." || exit 1
WORKFLOW=".github/workflows/ci.yml"
JUSTFILE="justfile"
[ -f "$WORKFLOW" ] || { echo "test-legs control: $WORKFLOW not found" >&2; exit 2; }
[ -f "$JUSTFILE" ] || { echo "test-legs control: $JUSTFILE not found" >&2; exit 2; }

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
checks=0
failures=0

# check_legs <ci.yml> <justfile>: prints one FAIL line per violated
# expectation to stderr and returns 1 if any fired; silent and 0
# when the declared denominator and wiring are exactly as expected.
check_legs() {
  awk '
    function fail(msg) { printf "FAIL: %s\n", msg > "/dev/stderr"; bad = 1 }
    FNR == NR {
      # First file: ci.yml. Track the current 2-space job section.
      if ($0 ~ /^  [a-z][a-z0-9-]*:$/) {
        job = substr($0, 3, length($0) - 3)
        jobs[job]++
        next
      }
      if (job == "test-ghost" || job == "bevy-frontend") {
        if ($0 ~ /continue-on-error/) fail(job " must not set continue-on-error")
        if ($0 ~ /name: test-ghost \(core\/tui\/ffi \+ clippy \+ fmt\)$/) ghost_name++
        if ($0 ~ /name: bevy-frontend \(tests \+ clippy\)$/) bevy_name++
      }
      if (job == "test-ghost") {
        if ($0 ~ /just test-ghost > \/tmp\/test-ghost\.log/) {
          ghost_run++
          if ($0 ~ /\|\|/) fail("test-ghost step must not swallow the recipe exit code with ||")
        }
        if ($0 ~ /exit "\$rc"/) ghost_exit++
      }
      if (job == "bevy-frontend") {
        if ($0 ~ /^[ \t]*cargo test /) {
          bevy_test++
          if ($0 !~ /cargo test -p idaptik-bevy( |$)/) fail("bevy-frontend test leg must run cargo test -p idaptik-bevy, found: " $0)
          if ($0 ~ /\|\| true/) fail("bevy-frontend test leg must not swallow failure with || true")
        }
        if ($0 ~ /^[ \t]*cargo clippy /) {
          bevy_clippy++
          if ($0 !~ /cargo clippy -p idaptik-bevy --all-targets -- -D warnings/) fail("bevy-frontend clippy leg must keep -p idaptik-bevy --all-targets -- -D warnings, found: " $0)
          if ($0 ~ /\|\| true/) fail("bevy-frontend clippy leg must not swallow failure with || true")
        }
        if ($0 ~ /rc=\$\{PIPESTATUS\[0\]\}/) bevy_pipestatus++
        if ($0 ~ /exit "\$rc"/) bevy_exit++
      }
      next
    }
    {
      # Second file: justfile. Track the test-ghost recipe body.
      if ($0 ~ /^test-ghost:$/) { recipe = 1; recipes++; next }
      if (recipe && $0 !~ /^    /) { recipe = 0 }
      if (recipe) {
        if ($0 ~ /\|\|/) fail("test-ghost recipe must not swallow a gate exit code with ||, found: " $0)
        if ($0 ~ /^    cargo test /) { test_line = $0; ntest++ }
        else if ($0 ~ /^    cargo clippy /) { clippy_line = $0; nclippy++ }
        else if ($0 ~ /^    cargo fmt --all -- --check$/) { nfmt++ }
        else fail("unexpected line in test-ghost recipe: " $0)
      }
    }
    function check_packages(line, expected, label,    n, parts, i, pkg, seen) {
      n = split(expected, parts, " ")
      for (i = 1; i <= n; i++) {
        pkg = parts[i]
        if (line !~ ("-p " pkg "( |$)")) fail(label " package missing: " pkg)
        seen[pkg] = 1
      }
      # Any -p token not in the expected set is an unrecorded
      # denominator change.
      rest = line
      while (match(rest, /-p [a-z0-9-]+/)) {
        pkg = substr(rest, RSTART + 3, RLENGTH - 3)
        if (!(pkg in seen)) fail(label " unexpected package: " pkg)
        rest = substr(rest, RSTART + RLENGTH)
      }
    }
    END {
      if (jobs["test-ghost"] != 1) fail("expected exactly one test-ghost job, found " jobs["test-ghost"] + 0)
      if (jobs["bevy-frontend"] != 1) fail("expected exactly one bevy-frontend job, found " jobs["bevy-frontend"] + 0)
      if (ghost_name != 1) fail("test-ghost job name must stay exactly: test-ghost (core/tui/ffi + clippy + fmt)")
      if (bevy_name != 1) fail("bevy-frontend job name must stay exactly: bevy-frontend (tests + clippy)")
      if (ghost_run != 1) fail("test-ghost job must run just test-ghost exactly once, found " ghost_run + 0)
      if (ghost_exit < 1) fail("test-ghost job must propagate the recipe exit code with exit \"$rc\"")
      if (bevy_test != 1) fail("bevy-frontend job must run cargo test exactly once, found " bevy_test + 0)
      if (bevy_clippy != 1) fail("bevy-frontend job must run cargo clippy exactly once, found " bevy_clippy + 0)
      if (bevy_pipestatus != 2) fail("bevy-frontend test and clippy legs must both capture rc=${PIPESTATUS[0]}, found " bevy_pipestatus + 0)
      if (bevy_exit != 2) fail("bevy-frontend test and clippy legs must both propagate with exit \"$rc\", found " bevy_exit + 0)
      if (recipes != 1) fail("expected exactly one test-ghost recipe, found " recipes + 0)
      if (ntest != 1) fail("test-ghost recipe must have exactly one cargo test line, found " ntest + 0)
      else {
        check_packages(test_line, "idaptik-core idaptik-tui idaptik-ffi idaptik-net idaptik-evil-weevil idaptik-persist idaptik-brand idaptik-proof-ledger", "test-ghost cargo test")
        if (test_line !~ / --no-fail-fast$/) fail("test-ghost cargo test line must end with --no-fail-fast")
      }
      if (nclippy != 1) fail("test-ghost recipe must have exactly one cargo clippy line, found " nclippy + 0)
      else {
        check_packages(clippy_line, "idaptik-core idaptik-tui idaptik-net idaptik-evil-weevil idaptik-persist idaptik-brand idaptik-proof-ledger", "test-ghost cargo clippy")
        if (clippy_line !~ /--all-targets -- -D warnings$/) fail("test-ghost clippy line must end with --all-targets -- -D warnings")
      }
      if (nfmt != 1) fail("test-ghost recipe must keep the cargo fmt --all -- --check line, found " nfmt + 0)
      exit bad
    }
  ' "$1" "$2"
}

expect_pass() { # $1 label, $2 ci.yml, $3 justfile
  checks=$((checks + 1))
  if out=$(check_legs "$2" "$3" 2>&1); then
    echo "ok $checks - $1"
  else
    echo "FAIL $checks - $1: checker rejected the real wiring: $out" >&2
    failures=$((failures + 1))
  fi
}

expect_fail() { # $1 label, $2 ci.yml, $3 justfile, $4 expected reason substring
  checks=$((checks + 1))
  if out=$(check_legs "$2" "$3" 2>&1); then
    echo "FAIL $checks - $1: checker accepted broken wiring" >&2
    failures=$((failures + 1))
  elif printf '%s' "$out" | grep -qF "$4"; then
    echo "ok $checks - $1 (rejected: $4)"
  else
    echo "FAIL $checks - $1: rejected for the wrong reason, wanted '$4', got: $out" >&2
    failures=$((failures + 1))
  fi
}

# mutant_ci / mutant_just <name> <sed args...>: copy with one break;
# a sed pattern that no longer matches is itself a failure.
mutant_ci() {
  name=$1; shift
  sed "$@" "$WORKFLOW" > "$tmp/$name.yml"
  if cmp -s "$WORKFLOW" "$tmp/$name.yml"; then
    echo "FAIL - mutant $name did not change $WORKFLOW; the sed pattern no longer matches" >&2
    failures=$((failures + 1)); checks=$((checks + 1))
  fi
  printf '%s' "$tmp/$name.yml"
}

mutant_just() {
  name=$1; shift
  sed "$@" "$JUSTFILE" > "$tmp/$name.just"
  if cmp -s "$JUSTFILE" "$tmp/$name.just"; then
    echo "FAIL - mutant $name did not change $JUSTFILE; the sed pattern no longer matches" >&2
    failures=$((failures + 1)); checks=$((checks + 1))
  fi
  printf '%s' "$tmp/$name.just"
}

# Paired positive: the real workflow and recipe, as committed.
expect_pass "real ci.yml + justfile declare both test legs, wired to fail" "$WORKFLOW" "$JUSTFILE"

# Each mutant breaks exactly one expectation and must be refused by name.
f=$(mutant_just drop-ffi 's/ -p idaptik-ffi//')
expect_fail "dropping idaptik-ffi from cargo test is refused" "$WORKFLOW" "$f" "test-ghost cargo test package missing: idaptik-ffi"

f=$(mutant_just extra-bevy 's/^    cargo test -p idaptik-core/    cargo test -p idaptik-bevy -p idaptik-core/')
expect_fail "an unrecorded extra package is refused" "$WORKFLOW" "$f" "test-ghost cargo test unexpected package: idaptik-bevy"

f=$(mutant_just swallow-test '/^    cargo test /s/$/ || true/')
expect_fail "|| true on the cargo test line is refused" "$WORKFLOW" "$f" "must not swallow a gate exit code"

f=$(mutant_just fail-fast '/^    cargo test /s/ --no-fail-fast$//')
expect_fail "dropping --no-fail-fast is refused" "$WORKFLOW" "$f" "must end with --no-fail-fast"

awk '/^test-ghost:$/ { r = 1 } r && /^    cargo fmt/ { r = 0; next } { print }' \
  "$JUSTFILE" > "$tmp/no-fmt.just"
expect_fail "dropping the fmt line is refused" "$WORKFLOW" "$tmp/no-fmt.just" "must keep the cargo fmt"

f=$(mutant_just clippy-no-deny '/^    cargo clippy -p idaptik-core/s/ -- -D warnings$//')
expect_fail "dropping -D warnings from test-ghost clippy is refused" "$WORKFLOW" "$f" "must end with --all-targets -- -D warnings"

f=$(mutant_ci bevy-wrong-pkg 's/cargo test -p idaptik-bevy/cargo test -p idaptik-core/')
expect_fail "pointing bevy test at the wrong package is refused" "$f" "$JUSTFILE" "bevy-frontend test leg must run cargo test -p idaptik-bevy"

f=$(mutant_ci bevy-continue 's/^  bevy-frontend:$/  bevy-frontend:\n    continue-on-error: true/')
expect_fail "continue-on-error on bevy-frontend is refused" "$f" "$JUSTFILE" "bevy-frontend must not set continue-on-error"

awk '/^  bevy-frontend:$/ { in_bevy = 1 } /^  [a-z][a-z0-9-]*:$/ && $0 !~ /bevy-frontend/ { in_bevy = 0 } in_bevy && !done && /rc=\$\{PIPESTATUS\[0\]\}/ { sub(/rc=\$\{PIPESTATUS\[0\]\}/, "rc=0"); done = 1 } { print }' \
  "$WORKFLOW" > "$tmp/no-pipestatus.yml"
expect_fail "losing a PIPESTATUS capture is refused" "$tmp/no-pipestatus.yml" "$JUSTFILE" "must both capture rc="

awk '/just test-ghost > \/tmp\/test-ghost\.log/ { $0 = $0 " || true" } { print }' \
  "$WORKFLOW" > "$tmp/ghost-swallow.yml"
expect_fail "|| true on the test-ghost step is refused" "$tmp/ghost-swallow.yml" "$JUSTFILE" "test-ghost step must not swallow"

f=$(mutant_ci bevy-clippy-soft 's/cargo clippy -p idaptik-bevy --all-targets -- -D warnings/cargo clippy -p idaptik-bevy --all-targets/')
expect_fail "dropping -D warnings from bevy clippy is refused" "$f" "$JUSTFILE" "bevy-frontend clippy leg must keep"

f=$(mutant_ci ghost-rename 's/name: test-ghost (core\/tui\/ffi + clippy + fmt)/name: test-ghost/')
expect_fail "renaming the test-ghost check is refused" "$f" "$JUSTFILE" "test-ghost job name must stay exactly"

if [ "$failures" -ne 0 ]; then
  echo "test-legs negative controls: $failures failure(s) in $checks checks" >&2
  exit 1
fi
echo "test-legs negative controls: $checks checks, 0 failures"
