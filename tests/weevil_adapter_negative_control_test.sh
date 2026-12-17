#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Negative controls for the weevil-adapter gate denominator
# (#296, Refs #296).
#
# The weevil-adapter row in docs/verification/negative-controls.md
# is claimed-unverified, partial: the abi_mirror firing_* tests
# are negative controls inside the gate, but no control proves
# the whole gate still declares every leg it is supposed to run.
# Pointing EVIL_WEEVIL_REV at a branch, dropping the Zig SHA-256
# check, the exact-version check, the fetched-head check, the
# kernel build, the ABI mirror, or the test/clippy/fmt legs --
# or swallowing a step with `|| true` / continue-on-error --
# would each silently shrink or green-wash the gate while the
# remaining legs stayed green: the vacuous-gate shape #296
# exists to catch.
#
# Scope, stated plainly: this guards the declared denominator
# and failure propagation of the weevil-adapter job in
# .github/workflows/ci.yml and of scripts/weevil_kernel.sh --
# exactly the legs named in check_gate below, in order, under
# the exact check name, with the kernel rev pinned to a full
# commit SHA, the Zig pin intact and no exit-code swallowing.
# It does NOT fetch evil-weevil, build the kernel, or run the
# abi_mirror firing fixtures: that receipt needs a real
# kernel/Zig run and remains owed. The inventory row is not
# moved by this suite alone.
#
# The checker is deliberately structural (bash + grep/awk, no
# YAML parser dependency beyond what the repo already requires)
# and fail-closed: a shape it cannot recognise is a failure
# naming what it expected, never a pass. If a leg is
# legitimately restructured, update the expectations here in
# the same change -- that is the point.
set -u

cd "$(dirname "$0")/.." || exit 1
WORKFLOW=".github/workflows/ci.yml"
GATE="scripts/weevil_kernel.sh"
[ -f "$WORKFLOW" ] || { echo "weevil-adapter control: $WORKFLOW not found" >&2; exit 2; }
[ -f "$GATE" ] || { echo "weevil-adapter control: $GATE not found" >&2; exit 2; }

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
checks=0
failures=0

# job_section <ci.yml>: the weevil-adapter job only; the same
# line in another job does not count.
job_section() {
  awk '
    /^  [a-z][a-z0-9-]*:$/ {
      job = substr($0, 3, length($0) - 3)
      if (job == "weevil-adapter") jobs++
    }
    job == "weevil-adapter" { print }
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

# require_regex_once <file> <extended regex> <label>
require_regex_once() {
  n=$(grep -cE -- "$2" "$1" || true)
  if [ "$n" != "1" ]; then
    echo "FAIL: $3 must match exactly once, found $n: $2" >&2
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

# check_gate <ci.yml> <weevil_kernel.sh>: one FAIL line per
# violated expectation to stderr, return 1 if any fired;
# silent and 0 when the declared denominator and wiring are
# exactly as expected.
check_gate() {
  ci=$1
  gate=$2
  bad=0
  section="$tmp/job-section.yml"
  if ! job_section "$ci" > "$section"; then
    echo "FAIL: expected exactly one weevil-adapter job in $ci" >&2
    return 1
  fi

  # --- CI job: exact name, pins, every leg unswallowed.
  require_once "$section" \
    'name: weevil-adapter (kernel at pinned rev + idaptik-weevil tests/clippy/fmt)' \
    "weevil-adapter job name" || bad=1
  require_once "$section" 'timeout-minutes: 30' \
    "weevil-adapter timeout" || bad=1
  require_regex_once "$section" \
    'EVIL_WEEVIL_REV: [0-9a-f]{40}$' \
    "kernel rev pin (full commit SHA, not a branch)" || bad=1
  require_once "$section" 'EVIL_WEEVIL_ZIG_VERSION: 0.16.0' \
    "Zig version pin" || bad=1
  require_regex_once "$section" \
    'EVIL_WEEVIL_ZIG_SHA256: [0-9a-f]{64}$' \
    "Zig tarball SHA-256 pin" || bad=1
  require_once "$section" \
    "curl --proto '=https' --proto-redir '=https' -fsSL" \
    "Zig download https-only leg" || bad=1
  require_once "$section" 'sha256sum -c -' \
    "Zig SHA-256 verification leg" || bad=1
  require_once "$section" \
    'if [ "$got" != "$EVIL_WEEVIL_ZIG_VERSION" ]; then' \
    "Zig exact-version leg" || bad=1
  require_once "$section" \
    'fetch -q --no-tags --depth=1 origin "$EVIL_WEEVIL_REV"' \
    "kernel fetch at pinned rev leg" || bad=1
  require_once "$section" \
    'if [ "$head" != "$EVIL_WEEVIL_REV" ]; then' \
    "kernel fetched-head leg" || bad=1
  require_once "$section" 'run: bash scripts/weevil_kernel.sh build' \
    "kernel build leg" || bad=1
  require_once "$section" \
    'run: cargo test --locked -p idaptik-weevil --test abi_mirror -- --nocapture' \
    "ABI mirror leg" || bad=1
  require_regex_once "$section" \
    'run: cargo test --locked -p idaptik-weevil$' \
    "crate test leg" || bad=1
  require_once "$section" \
    'run: cargo clippy --locked -p idaptik-weevil --all-targets -- -D warnings' \
    "crate clippy leg" || bad=1
  require_once "$section" \
    'run: cargo fmt -p idaptik-weevil -- --check' \
    "crate fmt leg" || bad=1
  require_absent "$section" 'continue-on-error' \
    "weevil-adapter continue-on-error" || bad=1
  require_absent "$section" '|| true' \
    "weevil-adapter exit-code swallowing" || bad=1
  require_absent "$section" 'set +e' \
    "weevil-adapter errexit disabling" || bad=1
  if grep -qE '^[[:space:]]+uses:' "$section"; then
    echo "FAIL: weevil-adapter run-only steps (actions.lock) must not appear: uses:" >&2
    bad=1
  fi

  # --- Kernel script: fail-closed locate/Zig/build legs.
  require_once "$gate" 'set -euo pipefail' \
    "kernel script strict mode" || bad=1
  require_once "$gate" 'REQUIRED_ZIG_MINOR=16' \
    "kernel Zig floor leg" || bad=1
  require_once "$gate" '[ -f "$c/include/evil_weevil/ee.h" ]' \
    "kernel header identity leg" || bad=1
  require_once "$gate" '[ -f "$c/src/interface/ffi/build.zig" ]' \
    "kernel build-file identity leg" || bad=1
  require_once "$gate" 'weevil-kernel: no Zig found' \
    "kernel missing-Zig refusal leg" || bad=1
  require_once "$gate" 'if [ "$ok" -ne 1 ]; then' \
    "kernel stale-Zig refusal leg" || bad=1
  require_once "$gate" \
    '"$zig" build --build-file src/interface/ffi/build.zig' \
    "kernel build command leg" || bad=1
  require_once "$gate" \
    'ls -la "$root/src/interface/ffi/zig-out/lib/libevil_weevil.a"' \
    "kernel archive existence leg" || bad=1
  require_absent "$gate" 'set +e' \
    "kernel script errexit disabling" || bad=1

  # --- Order: pin, verify Zig, fetch, verify head, build,
  # mirror, test, clippy, fmt.
  prev=0
  for marker in \
    'EVIL_WEEVIL_REV:' \
    'sha256sum -c -' \
    'if [ "$got" != "$EVIL_WEEVIL_ZIG_VERSION" ]; then' \
    'fetch -q --no-tags --depth=1 origin "$EVIL_WEEVIL_REV"' \
    'if [ "$head" != "$EVIL_WEEVIL_REV" ]; then' \
    'run: bash scripts/weevil_kernel.sh build' \
    '--test abi_mirror' \
    'run: cargo clippy --locked -p idaptik-weevil' \
    'run: cargo fmt -p idaptik-weevil'
  do
    line=$(first_line "$section" "$marker")
    if [ -z "$line" ] || [ "$line" -le "$prev" ]; then
      echo "FAIL: weevil-adapter legs out of order at: $marker" >&2
      bad=1
      break
    fi
    prev=$line
  done

  return $bad
}

expect_pass() { # $1 label, $2 ci.yml, $3 gate script
  checks=$((checks + 1))
  if out=$(check_gate "$2" "$3" 2>&1); then
    echo "ok $checks - $1"
  else
    echo "FAIL $checks - $1: checker rejected the real wiring: $out" >&2
    failures=$((failures + 1))
  fi
}

expect_reject() { # $1 label, $2 ci.yml, $3 gate script, $4 named reason
  checks=$((checks + 1))
  if out=$(check_gate "$2" "$3" 2>&1); then
    echo "FAIL $checks - $1: checker accepted the mutant" >&2
    failures=$((failures + 1))
  elif printf '%s' "$out" | grep -qF -- "$4"; then
    echo "ok $checks - $1 (refused: $4)"
  else
    echo "FAIL $checks - $1: refused for the wrong reason: $out" >&2
    failures=$((failures + 1))
  fi
}

# mutate <src> <dst> <sed expression>: fail the suite if the
# mutation did not change the file (a no-op mutant proves
# nothing).
mutate() {
  sed "$3" "$1" > "$2"
  if cmp -s "$1" "$2"; then
    echo "FAIL: mutation was a no-op: $3" >&2
    failures=$((failures + 1))
  fi
}

expect_pass "real weevil-adapter wiring passes" "$WORKFLOW" "$GATE"

mutate "$WORKFLOW" "$tmp/ci1.yml" \
  's/EVIL_WEEVIL_REV: [0-9a-f]*/EVIL_WEEVIL_REV: main/'
expect_reject "kernel rev unpinned to a branch" "$tmp/ci1.yml" "$GATE" \
  "kernel rev pin"

mutate "$WORKFLOW" "$tmp/ci2.yml" \
  '/sha256sum -c -/d'
expect_reject "dropped Zig SHA-256 verification" "$tmp/ci2.yml" "$GATE" \
  "Zig SHA-256 verification leg"

mutate "$WORKFLOW" "$tmp/ci3.yml" \
  's/if \[ "$got" != "$EVIL_WEEVIL_ZIG_VERSION" \]/if false/'
expect_reject "Zig exact-version check made vacuous" "$tmp/ci3.yml" "$GATE" \
  "Zig exact-version leg"

mutate "$WORKFLOW" "$tmp/ci4.yml" \
  's/if \[ "$head" != "$EVIL_WEEVIL_REV" \]/if false/'
expect_reject "kernel fetched-head check made vacuous" "$tmp/ci4.yml" "$GATE" \
  "kernel fetched-head leg"

mutate "$WORKFLOW" "$tmp/ci5.yml" \
  '/run: bash scripts\/weevil_kernel.sh build/d'
expect_reject "dropped kernel build leg" "$tmp/ci5.yml" "$GATE" \
  "kernel build leg"

mutate "$WORKFLOW" "$tmp/ci6.yml" \
  '/--test abi_mirror/d'
expect_reject "dropped ABI mirror leg" "$tmp/ci6.yml" "$GATE" \
  "ABI mirror leg"

mutate "$WORKFLOW" "$tmp/ci7.yml" \
  '/run: cargo test --locked -p idaptik-weevil$/d'
expect_reject "dropped crate test leg" "$tmp/ci7.yml" "$GATE" \
  "crate test leg"

mutate "$WORKFLOW" "$tmp/ci8.yml" \
  's/--all-targets -- -D warnings/--all-targets/'
expect_reject "clippy warnings no longer denied" "$tmp/ci8.yml" "$GATE" \
  "crate clippy leg"

mutate "$WORKFLOW" "$tmp/ci9.yml" \
  '/run: cargo fmt -p idaptik-weevil/d'
expect_reject "dropped crate fmt leg" "$tmp/ci9.yml" "$GATE" \
  "crate fmt leg"

mutate "$WORKFLOW" "$tmp/ci10.yml" \
  's|run: cargo test --locked -p idaptik-weevil$|run: cargo test --locked -p idaptik-weevil \|\| true|'
expect_reject "crate test swallowed with || true" "$tmp/ci10.yml" "$GATE" \
  "exit-code swallowing"

mutate "$WORKFLOW" "$tmp/ci11.yml" \
  '/^  weevil-adapter:$/a\    continue-on-error: true'
expect_reject "continue-on-error on weevil-adapter job" "$tmp/ci11.yml" "$GATE" \
  "weevil-adapter continue-on-error"

mutate "$WORKFLOW" "$tmp/ci12.yml" \
  's/name: weevil-adapter (kernel at pinned rev + idaptik-weevil tests\/clippy\/fmt)/name: weevil-adapter/'
expect_reject "renamed weevil-adapter check" "$tmp/ci12.yml" "$GATE" \
  "weevil-adapter job name"

mutate "$GATE" "$tmp/g1.sh" \
  's/REQUIRED_ZIG_MINOR=16/REQUIRED_ZIG_MINOR=14/'
expect_reject "kernel Zig floor lowered" "$WORKFLOW" "$tmp/g1.sh" \
  "kernel Zig floor leg"

mutate "$GATE" "$tmp/g2.sh" \
  '/libevil_weevil.a"$/d'
expect_reject "dropped kernel archive existence leg" "$WORKFLOW" "$tmp/g2.sh" \
  "kernel archive existence leg"

echo "weevil-adapter negative controls: $checks checks, $failures failures"
[ "$failures" -eq 0 ]
