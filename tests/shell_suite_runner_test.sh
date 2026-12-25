#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Negative controls for scripts/run_shell_suites.sh: planted failures turn it
# red and are all named, exceptions are reported as not run, and a stale or
# unexplained exception is refused. Offline; each case is a throwaway tree with
# a copy of the real runner, so the repository's own suites are not run.
set -u

cd "$(dirname "$0")/.." || exit 1
RUNNER="$PWD/scripts/run_shell_suites.sh"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
checks=0
failures=0
OUT=""
RC=0

new_tree() { # $1 name
  tree="$tmp/$1"
  mkdir -p "$tree/scripts" "$tree/tests"
  cp "$RUNNER" "$tree/scripts/"
}
plant() { # $1 suite name, $2 body
  printf '%s\n' "$2" > "$tree/tests/$1"
}
except() { # $1 exception entry
  sed -i "/^EXCEPTIONS=($/a\\  \"$1\"" "$tree/scripts/run_shell_suites.sh"
  grep -qF -- "\"$1\"" "$tree/scripts/run_shell_suites.sh" \
    || check "exception '$1' was planted" false
}
run() {
  RC=0
  OUT=$(env -u GITHUB_ACTIONS bash "$tree/scripts/run_shell_suites.sh" 2>&1) || RC=$?
}
check() { # $1 label, rest = command
  local label=$1
  shift
  checks=$((checks + 1))
  if "$@"; then
    echo "ok: $label"
  else
    failures=$((failures + 1))
    printf 'FAIL: %s\n%s\n' "$label" "$OUT" >&2
  fi
}
says() { grep -qF -- "$1" <<< "$OUT"; }

new_tree green
plant a_test.sh 'exit 0'
plant b_test.sh 'exit 0'
run
check "two passing suites succeed" test "$RC" -eq 0
check "both are counted" says '2 suite(s) found: 2 passed, 0 failed, 0 did not run'

new_tree one-red
plant a_test.sh 'echo planted-evidence; exit 1'
run
check "one planted failing suite turns the run red" test "$RC" -eq 1
check "it is named" says 'failed: tests/a_test.sh'
check "its output is shown" says 'planted-evidence'

new_tree two-red
plant a_test.sh 'exit 1'
plant b_test.sh 'exit 0'
plant c_test.sh 'exit 3'
run
check "two failures turn the run red" test "$RC" -eq 1
check "the first is named" says 'failed: tests/a_test.sh'
check "the second is named" says 'failed: tests/c_test.sh'
check "the suite between them still ran" says 'passed       tests/b_test.sh'

new_tree excepted
plant a_test.sh 'exit 0'
plant b_test.sh "touch '$tmp/excepted-ran'; exit 0"
except 'b_test.sh|planted reason'
run
check "an excepted suite does not fail the run" test "$RC" -eq 0
check "it is reported as not run, with its reason" says 'did not run  tests/b_test.sh -- planted reason'
check "it is not counted as passed" says '2 suite(s) found: 1 passed, 0 failed, 1 did not run'
check "it really did not run" test ! -e "$tmp/excepted-ran"

new_tree stale
plant a_test.sh 'exit 0'
except 'gone_test.sh|planted reason'
run
check "an exception naming a missing file is refused" test "$RC" -eq 1
check "it says which" says 'does not exist: tests/gone_test.sh'

new_tree unexplained
plant a_test.sh 'exit 0'
except 'a_test.sh|'
run
check "an exception with no reason is refused" test "$RC" -eq 1
check "the suite it named still ran" says 'passed       tests/a_test.sh'

new_tree empty
run
check "no suites at all is a failure" test "$RC" -eq 1

echo "shell-suite runner controls: $checks checks, $failures failures"
[[ "$failures" = 0 ]]
