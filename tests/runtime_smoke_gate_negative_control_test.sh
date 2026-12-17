#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Negative controls for the runtime-smoke gate
# denominator (#296, Refs #296).
#
# The runtime-smoke row in
# docs/verification/negative-controls.md is evidenced
# (fixture) on the stub apps in
# crates/idaptik-tui/tests/runtime_smoke.rs, but no control
# proves the CI gate itself still declares every leg it is
# supposed to run, that `just smoke` still runs that test
# file, or that the file still carries every control.
# Dropping the `just smoke` step, unpinning just, renaming
# the check, pointing the recipe at a different test, or
# deleting one rejects_* stub (say the missing-terminal-
# restore one) would each silently shrink or green-wash
# the gate while the remaining legs stayed green: the
# vacuous-gate shape #296 exists to catch.
#
# Scope, stated plainly: this guards the declared
# denominator of the runtime-smoke job in
# .github/workflows/ci.yml, the smoke /
# runtime-smoke-gate-test wiring in the justfile, and the
# test/control denominator of runtime_smoke.rs -- exactly
# the legs and controls named in check_gate below, in
# order, under the exact check name. It does NOT boot the
# TUI or run cargo: the boot/paint/quit receipt itself and
# a CI receipt link remain owed, and the inventory row is
# not moved by this suite alone.
#
# The checker is deliberately structural (bash + grep/awk,
# no YAML parser dependency beyond what the repo already
# requires) and fail-closed: a shape it cannot recognise is
# a failure naming what it expected, never a pass. If a leg
# is legitimately restructured, update the expectations
# here in the same change -- that is the point.
set -u

cd "$(dirname "$0")/.." || exit 1
WORKFLOW=".github/workflows/ci.yml"
JUSTFILE="justfile"
SMOKE_RS="crates/idaptik-tui/tests/runtime_smoke.rs"
for f in "$WORKFLOW" "$JUSTFILE" "$SMOKE_RS"; do
  [ -f "$f" ] || { echo "runtime-smoke-gate control: $f not found" >&2; exit 2; }
done

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
checks=0
failures=0

# job_section <ci.yml>: the runtime-smoke job only; the
# same line in another job does not count.
job_section() {
  awk '
    /^  [a-z][a-z0-9-]*:$/ {
      job = substr($0, 3, length($0) - 3)
      if (job == "runtime-smoke") jobs++
    }
    job == "runtime-smoke" { print }
    END { if (jobs != 1) exit 3 }
  ' "$1"
}

# require_once <file> <fixed string> <label>
require_once() {
  n=$(grep -cF -- "$2" "$1" || true)
  if [ "$n" != "1" ]; then
    echo "FAIL: $3 must appear exactly once, found $n: $2" >&2
    return 1
  fi
}

# require_absent <file> <fixed string> <label>
require_absent() {
  if grep -qF -- "$2" "$1"; then
    echo "FAIL: $3 must not appear: $2" >&2
    return 1
  fi
}

# first_line <file> <fixed string>: line number or empty.
first_line() {
  grep -nF -- "$2" "$1" | head -1 | cut -d: -f1
}

# check_gate <ci.yml> <justfile> <runtime_smoke.rs>: one
# FAIL line per violated expectation to stderr, return 1
# if any fired; silent and 0 when the declared denominator
# and wiring are exactly as expected.
check_gate() {
  ci=$1
  just=$2
  rs=$3
  bad=0
  section="$tmp/job-section.yml"
  if ! job_section "$ci" > "$section"; then
    echo "FAIL: expected exactly one runtime-smoke job in $ci" >&2
    return 1
  fi

  # --- CI job: exact name, provisioning, pinned just,
  # --- the smoke leg, nothing swallowed.
  require_once "$section" \
    'name: runtime-smoke (real TUI boots, paints, quits)' \
    "runtime-smoke job name" || bad=1
  require_once "$section" 'timeout-minutes: 20' \
    "runtime-smoke timeout" || bad=1
  require_once "$section" 'runs-on: ubuntu-latest' \
    "runtime-smoke runner" || bad=1
  require_once "$section" 'contents: read' \
    "runtime-smoke read-only contents permission" || bad=1
  require_once "$section" \
    'git fetch --no-tags --depth=1 origin "$GITHUB_SHA"' \
    "checkout of the exact SHA" || bad=1
  require_once "$section" 'run: rustup show' \
    "pinned-toolchain provisioning" || bad=1
  require_once "$section" \
    'cargo install just --version 1.46.0 --locked' \
    "pinned just install" || bad=1
  require_once "$section" '- name: just smoke' \
    "smoke leg step name" || bad=1
  require_once "$section" 'run: just smoke' \
    "smoke leg" || bad=1
  require_absent "$section" 'continue-on-error' \
    "continue-on-error" || bad=1
  require_absent "$section" '|| true' \
    "swallowed failure" || bad=1
  require_absent "$section" 'exit 0' \
    "hard-coded success exit" || bad=1

  # Legs in order: checkout, provisioning, pinned just,
  # then smoke. A reordered gate (smoke before the pinned
  # install) is a different gate.
  l_checkout=$(first_line "$section" 'git fetch --no-tags --depth=1 origin "$GITHUB_SHA"')
  l_rustup=$(first_line "$section" 'run: rustup show')
  l_just=$(first_line "$section" 'cargo install just --version 1.46.0 --locked')
  l_smoke=$(first_line "$section" 'run: just smoke')
  if [ -n "$l_checkout" ] && [ -n "$l_rustup" ] && [ -n "$l_just" ] \
     && [ -n "$l_smoke" ]; then
    if ! [ "$l_checkout" -lt "$l_rustup" ] \
       || ! [ "$l_rustup" -lt "$l_just" ] \
       || ! [ "$l_just" -lt "$l_smoke" ]; then
      echo "FAIL: runtime-smoke legs out of order (checkout=$l_checkout rustup=$l_rustup just=$l_just smoke=$l_smoke)" >&2
      bad=1
    fi
  fi

  # --- Justfile: the smoke recipe still runs the
  # --- runtime_smoke integration test (not a narrower
  # --- or filtered leg), and this suite stays in the
  # --- offline fixture lane.
  require_once "$just" 'smoke:' \
    "smoke recipe" || bad=1
  require_once "$just" \
    'cargo test -p idaptik-tui --test runtime_smoke' \
    "smoke recipe body" || bad=1
  require_absent "$just" \
    'cargo test -p idaptik-tui --test runtime_smoke --' \
    "filtered smoke leg" || bad=1
  require_once "$just" 'runtime-smoke-gate-test:' \
    "runtime-smoke-gate-test recipe" || bad=1
  require_once "$just" \
    'bash tests/runtime_smoke_gate_negative_control_test.sh' \
    "runtime-smoke-gate recipe body" || bad=1
  if ! grep -E '^fixture-tests:.*(^| )runtime-smoke-gate-test( |$)' "$just" >/dev/null; then
    echo "FAIL: fixture-tests must include runtime-smoke-gate-test" >&2
    bad=1
  fi

  # --- runtime_smoke.rs: the real-TUI test, the paired
  # --- good stub, and every rejects_* control with its
  # --- matching verdict. Deleting or re-verdicting one
  # --- control shrinks the denominator silently.
  require_once "$rs" 'fn real_tui_boots_paints_and_quits_cleanly()' \
    "real TUI smoke test" || bad=1
  require_once "$rs" 'fn control_good_stub_passes()' \
    "good-stub paired positive" || bad=1
  require_once "$rs" 'fn rejects_exit_during_settle()' \
    "exit-during-settle control" || bad=1
  require_once "$rs" 'Verdict::ExitedEarly(Some(0))' \
    "exit-during-settle verdict" || bad=1
  require_once "$rs" 'fn rejects_never_painting()' \
    "never-painting control" || bad=1
  require_once "$rs" 'fn rejects_ignored_quit()' \
    "ignored-quit control" || bad=1
  require_once "$rs" 'fn rejects_unclean_exit_status()' \
    "unclean-exit control" || bad=1
  require_once "$rs" 'Verdict::BadExit(Some(3))' \
    "unclean-exit verdict" || bad=1
  require_once "$rs" 'fn rejects_missing_terminal_restore()' \
    "missing-terminal-restore control" || bad=1
  require_once "$rs" 'assert_eq!(run.verdict, Verdict::NoLeave,' \
    "missing-terminal-restore verdict" || bad=1
  require_once "$rs" 'assert_eq!(run.verdict, Verdict::NoPaint,' \
    "never-painting verdict" || bad=1
  require_once "$rs" 'assert_eq!(run.verdict, Verdict::IgnoredQuit,' \
    "ignored-quit verdict" || bad=1

  [ "$bad" = "0" ]
}

# expect_pass <label> <ci.yml> <justfile> <runtime_smoke.rs>
expect_pass() {
  checks=$((checks + 1))
  if ! check_gate "$2" "$3" "$4" >"$tmp/out" 2>"$tmp/err"; then
    failures=$((failures + 1))
    echo "FAIL: $1 should pass but was refused:" >&2
    cat "$tmp/err" >&2
  fi
}

# expect_refuse <label> <ci.yml> <justfile> <rs> <named reason>
expect_refuse() {
  checks=$((checks + 1))
  if check_gate "$2" "$3" "$4" >"$tmp/out" 2>"$tmp/err"; then
    failures=$((failures + 1))
    echo "FAIL: $1 should be refused but passed" >&2
  elif ! grep -qF -- "$5" "$tmp/err"; then
    failures=$((failures + 1))
    echo "FAIL: $1 refused without naming '$5':" >&2
    cat "$tmp/err" >&2
  fi
}

# Paired positive: the gate as declared on main.
expect_pass "declared runtime-smoke gate" "$WORKFLOW" "$JUSTFILE" "$SMOKE_RS"

# Single-mutation negatives. Each mutant is a throwaway
# copy; the real files are never touched.
mutant() { # mutant <name> <sed-script> <ci|just|rs>
  case "$3" in
    ci)   sed "$2" "$WORKFLOW" > "$tmp/$1.yml";  echo "$tmp/$1.yml" ;;
    just) sed "$2" "$JUSTFILE" > "$tmp/$1.just"; echo "$tmp/$1.just" ;;
    rs)   sed "$2" "$SMOKE_RS" > "$tmp/$1.rs";   echo "$tmp/$1.rs" ;;
  esac
}

expect_refuse "smoke leg dropped" \
  "$(mutant no-smoke 's|run: just smoke|run: true|' ci)" \
  "$JUSTFILE" "$SMOKE_RS" "smoke leg"
expect_refuse "just version pin dropped" \
  "$(mutant no-just-version 's|cargo install just --version 1.46.0 --locked|cargo install just --locked|' ci)" \
  "$JUSTFILE" "$SMOKE_RS" "pinned just install"
expect_refuse "just --locked dropped (unpinned just)" \
  "$(mutant no-just-locked 's|cargo install just --version 1.46.0 --locked|cargo install just --version 1.46.0|' ci)" \
  "$JUSTFILE" "$SMOKE_RS" "pinned just install"
expect_refuse "renamed check" \
  "$(mutant renamed 's|name: runtime-smoke (real TUI boots, paints, quits)|name: runtime-smoke|' ci)" \
  "$JUSTFILE" "$SMOKE_RS" "runtime-smoke job name"
expect_refuse "dropped toolchain provisioning" \
  "$(mutant no-rustup 's|run: rustup show|run: true|' ci)" \
  "$JUSTFILE" "$SMOKE_RS" "pinned-toolchain provisioning"
expect_refuse "checkout not at the exact SHA" \
  "$(mutant no-sha 's|git fetch --no-tags --depth=1 origin "$GITHUB_SHA"|git fetch --no-tags origin main|' ci)" \
  "$JUSTFILE" "$SMOKE_RS" "checkout of the exact SHA"
expect_refuse "continue-on-error added" \
  "$(mutant coe 's|    timeout-minutes: 20|    timeout-minutes: 20\n    continue-on-error: true|' ci)" \
  "$JUSTFILE" "$SMOKE_RS" "continue-on-error"
expect_refuse "timeout dropped" \
  "$(mutant no-timeout 's|    timeout-minutes: 20|    # timeout removed|' ci)" \
  "$JUSTFILE" "$SMOKE_RS" "runtime-smoke timeout"
expect_refuse "smoke recipe pointed at another test" \
  "$WORKFLOW" \
  "$(mutant just-other-test 's|--test runtime_smoke|--test headless_smoke|' just)" \
  "$SMOKE_RS" "smoke recipe body"
expect_refuse "smoke leg filtered to one test" \
  "$WORKFLOW" \
  "$(mutant just-filtered 's|cargo test -p idaptik-tui --test runtime_smoke|cargo test -p idaptik-tui --test runtime_smoke -- real_tui|' just)" \
  "$SMOKE_RS" "filtered smoke leg"
expect_refuse "suite dropped from fixture-tests" \
  "$WORKFLOW" \
  "$(mutant just-no-lane 's| fixtures-must-test runtime-smoke-gate-test| fixtures-must-test|' just)" \
  "$SMOKE_RS" "fixture-tests must include runtime-smoke-gate-test"
expect_refuse "real TUI test removed" \
  "$WORKFLOW" "$JUSTFILE" \
  "$(mutant rs-no-real 's|fn real_tui_boots_paints_and_quits_cleanly|fn real_tui_smoke|' rs)" \
  "real TUI smoke test"
expect_refuse "good-stub positive removed" \
  "$WORKFLOW" "$JUSTFILE" \
  "$(mutant rs-no-good 's|fn control_good_stub_passes|fn control_stub_passes|' rs)" \
  "good-stub paired positive"
expect_refuse "never-painting control removed" \
  "$WORKFLOW" "$JUSTFILE" \
  "$(mutant rs-no-nopaint 's|fn rejects_never_painting|fn rejects_painting|' rs)" \
  "never-painting control"
expect_refuse "ignored-quit verdict softened" \
  "$WORKFLOW" "$JUSTFILE" \
  "$(mutant rs-quit-ok 's|assert_eq!(run.verdict, Verdict::IgnoredQuit,|assert_eq!(run.verdict, Verdict::Ok,|' rs)" \
  "ignored-quit verdict"
expect_refuse "missing-terminal-restore control removed" \
  "$WORKFLOW" "$JUSTFILE" \
  "$(mutant rs-no-noleave 's|fn rejects_missing_terminal_restore|fn rejects_terminal_restore|' rs)" \
  "missing-terminal-restore control"

echo "runtime-smoke-gate negative controls: $checks checks, $failures failures"
[ "$failures" = "0" ]
