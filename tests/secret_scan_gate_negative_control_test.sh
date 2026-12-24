#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Negative controls for the scan / gitleaks gate
# denominator (#296, Refs #296).
#
# The scan / gitleaks row in
# docs/verification/negative-controls.md is evidenced
# (fixture) on tests/secret_scan_self_test.sh, but no
# control proves the required CI gate itself still
# declares every leg it is supposed to run, that the
# control still runs before the scan with the real
# pinned scanner, that history is still fetched in
# full, or that the self-test still carries its full
# denominator. Dropping the control leg, fetching a
# shallow history, renaming the required check, or
# swallowing the scan rc would each silently shrink
# or green-wash the gate while the remaining legs
# stayed green: the vacuous-gate shape #296 exists
# to catch.
#
# Scope, stated plainly: this guards the declared
# denominator of .github/workflows/secret-scanner.yml
# (triggers, exact required check name, full-history
# checkout, pinned checksum-verified gitleaks, ledger
# cache, control-before-scan order, rc re-exits), the
# duplicate control step in the fixtures-and-must job
# of .github/workflows/ci.yml, the secret-gate-test /
# secret-gate / secret-scan-gate-test wiring in the
# justfile, and the case denominator of
# tests/secret_scan_self_test.sh. It does NOT run
# gitleaks or scan any blob: a CI receipt link
# remains owed, and the inventory row is not moved
# by this suite alone.
#
# The workflow legitimately contains one `|| true`
# (best-effort evidence publishing) and two `exit 0`
# steps (publish/annotate, which must never mask the
# scan verdict). Those are pinned by exact count,
# not banned: a further swallowing step is a refusal.
#
# The checker is deliberately structural (bash +
# grep/awk, no YAML parser dependency beyond what
# the repo already requires) and fail-closed: a shape
# it cannot recognise is a failure naming what it
# expected, never a pass. If a leg is legitimately
# restructured, update the expectations here in the
# same change -- that is the point.
set -u

cd "$(dirname "$0")/.." || exit 1
SCANNER=".github/workflows/secret-scanner.yml"
WORKFLOW=".github/workflows/ci.yml"
JUSTFILE="justfile"
SELF_TEST="tests/secret_scan_self_test.sh"
for f in "$SCANNER" "$WORKFLOW" "$JUSTFILE" "$SELF_TEST"; do
  [ -f "$f" ] || { echo "secret-scan-gate control: $f not found" >&2; exit 2; }
done

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
checks=0
failures=0

# require_count <file> <fixed string> <count> <label>
require_count() {
  n=$(grep -cF -- "$2" "$1" || true)
  if [ "$n" != "$3" ]; then
    echo "FAIL: $4 must appear exactly $3 time(s), found $n: $2" >&2
    return 1
  fi
}

# require_once <file> <fixed string> <label>
require_once() {
  require_count "$1" "$2" 1 "$3"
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

# check_gate <secret-scanner.yml> <ci.yml> <justfile>
# <self-test>: one FAIL line per violated expectation
# to stderr, return 1 if any fired; silent and 0 when
# the declared denominator and wiring are exactly as
# expected.
check_gate() {
  scanner=$1
  ci=$2
  just=$3
  st=$4
  bad=0

  # --- Required gate: triggers, exact check name,
  # --- read-only permissions, full history, pinned
  # --- checksum-verified scanner, ledger cache,
  # --- control before scan, rc re-exits, and only
  # --- the declared best-effort swallowing steps.
  require_once "$scanner" 'name: Secret Scanner' \
    "secret scanner workflow name" || bad=1
  require_once "$scanner" '  pull_request:' \
    "pull_request trigger" || bad=1
  require_once "$scanner" '    branches: [main]' \
    "push-to-main trigger" || bad=1
  require_once "$scanner" '    name: scan / gitleaks' \
    "scan / gitleaks required check name" || bad=1
  require_once "$scanner" '    runs-on: ubuntu-latest' \
    "scan runner" || bad=1
  require_once "$scanner" '    timeout-minutes: 20' \
    "scan timeout" || bad=1
  require_count "$scanner" 'contents: read' 2 \
    "read-only contents permission" || bad=1
  require_once "$scanner" 'uses: actions/checkout@v7.0.1' \
    "checkout step" || bad=1
  require_once "$scanner" 'fetch-depth: 0' \
    "full-history checkout" || bad=1
  require_once "$scanner" 'persist-credentials: false' \
    "checkout without persisted credentials" || bad=1
  require_once "$scanner" 'GITLEAKS_VERSION=8.18.4' \
    "pinned gitleaks version" || bad=1
  require_once "$scanner" \
    'SHA256=ba6dbb656933921c775ee5a2d1c13a91046e7952e9d919f9bac4cec61d628e7d' \
    "pinned gitleaks checksum" || bad=1
  require_once "$scanner" 'sha256sum -c -' \
    "gitleaks checksum verification" || bad=1
  require_once "$scanner" "curl --proto '=https'" \
    "https-only gitleaks download" || bad=1
  require_once "$scanner" 'uses: actions/cache@v6.1.0' \
    "scan ledger cache step" || bad=1
  require_once "$scanner" 'path: .cache/secret-scan' \
    "scan ledger cache path" || bad=1
  require_count "$scanner" \
    "hashFiles('.gitleaks.toml', 'scripts/secret_scan.sh', 'scripts/lib/content-cache.sh')" 2 \
    "scan ledger cache ruleset key" || bad=1
  require_once "$scanner" \
    '- name: Control -- a planted secret must fail the scan' \
    "control leg step name" || bad=1
  require_once "$scanner" \
    './tests/secret_scan_self_test.sh --scanner "$(command -v gitleaks)"' \
    "control leg with real scanner" || bad=1
  require_once "$scanner" 'exit "${PIPESTATUS[0]}"' \
    "control rc re-exit" || bad=1
  require_once "$scanner" '- name: Scan every blob in history' \
    "scan leg step name" || bad=1
  require_once "$scanner" \
    './scripts/secret_scan.sh --cache .cache/secret-scan' \
    "scan leg" || bad=1
  require_once "$scanner" 'rc="${PIPESTATUS[0]}"' \
    "scan rc capture" || bad=1
  require_once "$scanner" 'exit "$rc"' \
    "scan rc re-exit" || bad=1
  require_once "$scanner" 'if: always()' \
    "evidence publishing step" || bad=1
  require_once "$scanner" 'if: failure()' \
    "failure annotation step" || bad=1
  require_count "$scanner" '|| true' 1 \
    "declared best-effort swallowing steps" || bad=1
  require_count "$scanner" 'exit 0' 2 \
    "declared publish/annotate success exits" || bad=1
  require_absent "$scanner" 'continue-on-error' \
    "continue-on-error" || bad=1

  # Legs in order: checkout, install, cache, control,
  # scan. The control must precede the scan, or a
  # gate that cannot go red reports green first.
  l_checkout=$(first_line "$scanner" 'uses: actions/checkout@v7.0.1')
  l_install=$(first_line "$scanner" 'GITLEAKS_VERSION=8.18.4')
  l_cache=$(first_line "$scanner" 'uses: actions/cache@v6.1.0')
  l_control=$(first_line "$scanner" './tests/secret_scan_self_test.sh --scanner')
  l_scan=$(first_line "$scanner" './scripts/secret_scan.sh --cache')
  if [ -n "$l_checkout" ] && [ -n "$l_install" ] \
     && [ -n "$l_cache" ] && [ -n "$l_control" ] \
     && [ -n "$l_scan" ]; then
    if ! [ "$l_checkout" -lt "$l_install" ] \
       || ! [ "$l_install" -lt "$l_cache" ] \
       || ! [ "$l_cache" -lt "$l_control" ] \
       || ! [ "$l_control" -lt "$l_scan" ]; then
      echo "FAIL: scan / gitleaks legs out of order (checkout=$l_checkout install=$l_install cache=$l_cache control=$l_control scan=$l_scan)" >&2
      bad=1
    fi
  fi

  # --- Duplicate control in fixtures-and-must: the
  # --- control also runs where a broken change is
  # --- first seen, not only inside the scan itself.
  require_once "$ci" \
    '- name: Secret-gate control (a planted secret must fail the scan)' \
    "fixtures-and-must secret control step name" || bad=1
  require_once "$ci" 'run: bash tests/secret_scan_self_test.sh' \
    "fixtures-and-must secret control leg" || bad=1

  # --- Justfile: control recipe, gate recipe, and
  # --- this suite in the offline lane.
  require_once "$just" 'secret-gate-test:' \
    "secret-gate-test recipe" || bad=1
  require_once "$just" 'bash tests/secret_scan_self_test.sh' \
    "secret-gate-test recipe body" || bad=1
  require_once "$just" 'secret-gate:' \
    "secret-gate recipe" || bad=1
  require_once "$just" \
    './scripts/secret_scan.sh --cache .cache/secret-scan' \
    "secret-gate recipe body" || bad=1
  require_once "$just" 'secret-scan-gate-test:' \
    "secret-scan-gate-test recipe" || bad=1
  require_once "$just" \
    'bash tests/secret_scan_gate_negative_control_test.sh' \
    "secret-scan-gate recipe body" || bad=1
  if ! grep -E '^fixture-tests:.*(^| )secret-gate-test( |$)' "$just" >/dev/null; then
    echo "FAIL: fixture-tests must include secret-gate-test" >&2
    bad=1
  fi
  if ! grep -E '^fixture-tests:.*(^| )secret-scan-gate-test( |$)' "$just" >/dev/null; then
    echo "FAIL: fixture-tests must include secret-scan-gate-test" >&2
    bad=1
  fi

  # --- Self-test denominator: 12 ok cases, with the
  # --- load-bearing cases named. Deleting or
  # --- renaming one shrinks the denominator silently.
  n_ok=$(grep -cE '(then ok "|^    ok ")' "$st" || true)
  if [ "$n_ok" != "12" ]; then
    echo "FAIL: self-test ok denominator must be 12, found $n_ok" >&2
    bad=1
  fi
  require_once "$st" 'ok "a clean history passes"' \
    "clean-history paired positive" || bad=1
  require_once "$st" 'ok "a planted secret fails the run"' \
    "planted-secret firing case" || bad=1
  require_once "$st" \
    'ok "a secret deleted from the tree is still caught in history"' \
    "deleted-secret history case" || bad=1
  require_once "$st" \
    'ok "a warm cache rescans only the blob that still fails"' \
    "warm-cache finding case" || bad=1
  require_once "$st" 'ok "a corrupt cache still fails on the planted secret"' \
    "corrupt-cache case" || bad=1
  require_once "$st" 'ok "a missing scanner is a hard failure"' \
    "missing-scanner case" || bad=1
  require_once "$st" 'ok "a missing ruleset is a hard failure"' \
    "missing-ruleset case" || bad=1
  require_once "$st" \
    'ok "a finding with an unattributable path fails closed"' \
    "unattributable-path case" || bad=1
  require_once "$st" \
    'ok "rewriting the secret out of history restores a pass"' \
    "history-rewrite paired positive" || bad=1

  [ "$bad" = "0" ]
}

# expect_pass <label> <scanner> <ci> <just> <self-test>
expect_pass() {
  checks=$((checks + 1))
  if ! check_gate "$2" "$3" "$4" "$5" >"$tmp/out" 2>"$tmp/err"; then
    failures=$((failures + 1))
    echo "FAIL: $1 should pass but was refused:" >&2
    cat "$tmp/err" >&2
  fi
}

# expect_refuse <label> <scanner> <ci> <just> <st> <reason>
expect_refuse() {
  checks=$((checks + 1))
  if check_gate "$2" "$3" "$4" "$5" >"$tmp/out" 2>"$tmp/err"; then
    failures=$((failures + 1))
    echo "FAIL: $1 should be refused but passed" >&2
  elif ! grep -qF -- "$6" "$tmp/err"; then
    failures=$((failures + 1))
    echo "FAIL: $1 refused without naming '$6':" >&2
    cat "$tmp/err" >&2
  fi
}

# Paired positive: the gate as declared on main.
expect_pass "declared scan / gitleaks gate" \
  "$SCANNER" "$WORKFLOW" "$JUSTFILE" "$SELF_TEST"

# Single-mutation negatives. Each mutant is a throwaway
# copy; the real files are never touched.
mutant() { # mutant <name> <sed-script> <scanner|ci|just|st>
  case "$3" in
    scanner) sed "$2" "$SCANNER" > "$tmp/$1.yml";  echo "$tmp/$1.yml" ;;
    ci)      sed "$2" "$WORKFLOW" > "$tmp/$1.yml"; echo "$tmp/$1.yml" ;;
    just)    sed "$2" "$JUSTFILE" > "$tmp/$1.just"; echo "$tmp/$1.just" ;;
    st)      sed "$2" "$SELF_TEST" > "$tmp/$1.sh";   echo "$tmp/$1.sh" ;;
  esac
}

expect_refuse "control leg dropped" \
  "$(mutant no-control 's|./tests/secret_scan_self_test.sh --scanner|true # --scanner|' scanner)" \
  "$WORKFLOW" "$JUSTFILE" "$SELF_TEST" "control leg with real scanner"
expect_refuse "scan leg dropped" \
  "$(mutant no-scan 's|./scripts/secret_scan.sh --cache|true # --cache|' scanner)" \
  "$WORKFLOW" "$JUSTFILE" "$SELF_TEST" "scan leg"
expect_refuse "renamed required check" \
  "$(mutant renamed 's|name: scan / gitleaks|name: scan|' scanner)" \
  "$WORKFLOW" "$JUSTFILE" "$SELF_TEST" "scan / gitleaks required check name"
expect_refuse "shallow history checkout" \
  "$(mutant shallow 's|fetch-depth: 0|fetch-depth: 1|' scanner)" \
  "$WORKFLOW" "$JUSTFILE" "$SELF_TEST" "full-history checkout"
expect_refuse "checksum verification dropped" \
  "$(mutant no-checksum 's|sha256sum -c -|true|' scanner)" \
  "$WORKFLOW" "$JUSTFILE" "$SELF_TEST" "gitleaks checksum verification"
expect_refuse "gitleaks version unpinned" \
  "$(mutant unpinned 's|GITLEAKS_VERSION=8.18.4|GITLEAKS_VERSION=latest|' scanner)" \
  "$WORKFLOW" "$JUSTFILE" "$SELF_TEST" "pinned gitleaks version"
expect_refuse "ledger cache dropped" \
  "$(mutant no-cache 's|uses: actions/cache@v6.1.0|uses: actions/cache@v6|' scanner)" \
  "$WORKFLOW" "$JUSTFILE" "$SELF_TEST" "scan ledger cache step"
expect_refuse "continue-on-error added" \
  "$(mutant coe 's|    timeout-minutes: 20|    timeout-minutes: 20\n    continue-on-error: true|' scanner)" \
  "$WORKFLOW" "$JUSTFILE" "$SELF_TEST" "continue-on-error"
expect_refuse "timeout dropped" \
  "$(mutant no-timeout 's|    timeout-minutes: 20|    # timeout removed|' scanner)" \
  "$WORKFLOW" "$JUSTFILE" "$SELF_TEST" "scan timeout"
expect_refuse "extra swallowing step added" \
  "$(mutant extra-swallow 's|./scripts/secret_scan.sh --cache .cache/secret-scan|./scripts/secret_scan.sh --cache .cache/secret-scan \|\| true|' scanner)" \
  "$WORKFLOW" "$JUSTFILE" "$SELF_TEST" "declared best-effort swallowing steps"
expect_refuse "scan rc re-exit dropped" \
  "$(mutant no-reexit 's|exit "$rc"|true|' scanner)" \
  "$WORKFLOW" "$JUSTFILE" "$SELF_TEST" "scan rc re-exit"
expect_refuse "fixtures-and-must control dropped" \
  "$SCANNER" \
  "$(mutant ci-no-control 's|run: bash tests/secret_scan_self_test.sh|run: true|' ci)" \
  "$JUSTFILE" "$SELF_TEST" "fixtures-and-must secret control leg"
expect_refuse "justfile gate body dropped" \
  "$SCANNER" "$WORKFLOW" \
  "$(mutant just-no-gate 's|./scripts/secret_scan.sh --cache .cache/secret-scan|true|' just)" \
  "$SELF_TEST" "secret-gate recipe body"
expect_refuse "suite dropped from fixture-tests" \
  "$SCANNER" "$WORKFLOW" \
  "$(mutant just-no-lane 's| fixtures-must-test secret-scan-gate-test| fixtures-must-test|' just)" \
  "$SELF_TEST" "fixture-tests must include secret-scan-gate-test"
expect_refuse "planted-secret case removed" \
  "$SCANNER" "$WORKFLOW" "$JUSTFILE" \
  "$(mutant st-no-planted 's|ok "a planted secret fails the run"|ok "a planted secret"|' st)" \
  "planted-secret firing case"
expect_refuse "self-test denominator shrunk" \
  "$SCANNER" "$WORKFLOW" "$JUSTFILE" \
  "$(mutant st-shrunk 's|^    ok "the pass reports|    # ok "the pass reports|' st)" \
  "self-test ok denominator"

echo "secret-scan-gate negative controls: $checks checks, $failures failures"
[ "$failures" = "0" ]
