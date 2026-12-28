#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Negative controls for the abi-model gate denominator
# (#296, Refs #296).
#
# The abi-model row in docs/verification/negative-controls.md is
# claimed-unverified, partial: the smoke comparator rejects a
# wrong renderer, the escape scan and the proof mutants are
# negative controls inside the gate, but no control proves the
# whole gate still declares every leg it is supposed to run.
# Dropping the header diff, the format-parity check, the proof
# mutants, the clean-build step that makes --total real, or the
# verification-package loop -- or swallowing the CI step with
# `|| true` / continue-on-error -- would each silently shrink
# or green-wash the gate while the remaining legs stayed green:
# the vacuous-gate shape #296 exists to catch.
#
# Scope, stated plainly: this guards the declared denominator
# and failure propagation of the abi-model job in
# .github/workflows/ci.yml and of scripts/abi_model_check.sh --
# exactly the legs named in check_gate below, in order, under
# the exact check name, with the bootstrap pins intact and no
# exit-code swallowing. It does NOT run Idris2, typecheck the
# model, or execute the smoke session: that receipt needs a
# real toolchain run and remains owed. The inventory row is
# not moved by this suite alone.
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
GATE="scripts/abi_model_check.sh"
[ -f "$WORKFLOW" ] || { echo "abi-model control: $WORKFLOW not found" >&2; exit 2; }
[ -f "$GATE" ] || { echo "abi-model control: $GATE not found" >&2; exit 2; }

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
checks=0
failures=0

# job_section <ci.yml>: the abi-model job only; the same line
# in another job does not count.
job_section() {
  awk '
    /^  [a-z][a-z0-9-]*:$/ {
      job = substr($0, 3, length($0) - 3)
      if (job == "abi-model") jobs++
    }
    job == "abi-model" { print }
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

# check_gate <ci.yml> <abi_model_check.sh>: one FAIL line per
# violated expectation to stderr, return 1 if any fired;
# silent and 0 when the declared denominator and wiring are
# exactly as expected.
check_gate() {
  ci=$1
  gate=$2
  bad=0
  section="$tmp/job-section.yml"
  if ! job_section "$ci" > "$section"; then
    echo "FAIL: expected exactly one abi-model job in $ci" >&2
    return 1
  fi

  # --- CI job: exact name, pins, single unswallowed gate run.
  require_once "$section" 'name: abi-model (Idris2 gate)' \
    "abi-model job name" || bad=1
  require_once "$section" 'timeout-minutes: 45' \
    "abi-model timeout" || bad=1
  # Both sources by commit and digest, each compared, and no other way in.
  require_once "$section" \
    'source_at ChezScheme https://github.com/cisco/ChezScheme.git "$CHEZ_REF" "$CHEZ_SHA256"' \
    "Chez bootstrap pin" || bad=1
  require_once "$section" \
    'source_at Idris2 https://github.com/idris-lang/Idris2.git "$IDRIS2_REF" "$IDRIS2_SHA256"' \
    "Idris2 bootstrap pin" || bad=1
  require_once "$section" 'test "$(git -C "$1" rev-parse HEAD)" = "$3"' \
    "fetched commit check" || bad=1
  require_once "$section" 'echo "$4  $1.sha256" | sha256sum --check' \
    "source digest check" || bad=1
  require_once "$section" \
    '--version)" = "Idris 2, version $IDRIS2_VERSION-${IDRIS2_REF:0:9}"' \
    "compiler commit check" || bad=1
  require_absent "$section" 'git clone' \
    "unpinned clone" || bad=1
  require_once "$section" 'test -x build/exec/idris2' \
    "bootstrap failure guard" || bad=1
  require_once "$section" 'run: bash scripts/abi_model_check.sh' \
    "abi-model gate run" || bad=1
  # The digests a ledger receipt records, printed only after the gate.
  require_once "$section" \
    'run: cargo run -q -p idaptik-proof-ledger --bin proof-receipt -- idris2 inputs' \
    "proved-inputs leg" || bad=1
  gate_line=$(first_line "$section" 'run: bash scripts/abi_model_check.sh')
  inputs_line=$(first_line "$section" 'proof-receipt -- idris2 inputs')
  if [ "${inputs_line:-0}" -le "${gate_line:-0}" ]; then
    echo "FAIL: the proved inputs must be printed after the gate" >&2
    bad=1
  fi
  require_absent "$section" 'continue-on-error' \
    "abi-model continue-on-error" || bad=1
  # Not even on the bootstrap make: it left the stage 1 compiler in place and
  # the job went on with it.
  require_absent "$section" '|| true' \
    "abi-model exit-code swallowing" || bad=1

  # --- Gate script: every leg, exactly once, fail-closed.
  require_once "$gate" 'set -uo pipefail' \
    "gate strict mode" || bad=1
  require_absent "$gate" '|| true' \
    "gate exit-code swallowing" || bad=1
  require_absent "$gate" 'set +e' \
    "gate errexit disabling" || bad=1
  require_once "$gate" \
    'bash "$REPO_DIR/scripts/idris_escape_scan.sh" || fail' \
    "escape-scan leg" || bad=1
  require_once "$gate" \
    '[ -n "$IDRIS2" ] && [ -x "$IDRIS2" ] || fail' \
    "toolchain fail-closed leg" || bad=1
  require_once "$gate" '0.8.*)' \
    "Idris2 version leg" || bad=1
  require_once "$gate" 'rm -rf "$ABI_DIR/build"' \
    "clean-build leg (makes --total real)" || bad=1
  require_once "$gate" '"$IDRIS2" --build idaptik-abi.ipkg' \
    "typecheck leg" || bad=1
  require_once "$gate" 'idaptik-abi.ipkg no longer passes --total' \
    "--total leg" || bad=1
  require_once "$gate" 'require_no_holes "$ABI_DIR" src' \
    "no-holes leg (model)" || bad=1
  require_once "$gate" 'require_no_holes "${pkg_dir%/}" .' \
    "no-holes leg (verification packages)" || bad=1
  require_once "$gate" "|| fail \"\$module leaves something unproved" \
    "no-holes failure propagation" || bad=1
  require_once "$gate" '[ "$asked" -gt 0 ]' \
    "no-holes non-vacuous leg" || bad=1
  require_once "$gate" 'session: tick + snapshot + free complete' \
    "smoke session leg" || bad=1
  require_once "$gate" 'smoke: interior NUL rejected' \
    "smoke interior-NUL leg" || bad=1
  require_once "$gate" \
    'smoke: natChars comparator rejects a wrong renderer' \
    "smoke comparator negative control" || bad=1
  require_once "$gate" 'natChars = show over' \
    "smoke natChars agreement leg" || bad=1
  require_once "$gate" '[ "$header_fns" = "$model_fns" ]' \
    "header correspondence leg" || bad=1
  require_once "$gate" '[ -n "$rust_tag" ]' \
    "snapshot format non-empty leg" || bad=1
  require_once "$gate" '[ "$rust_tag" = "$idris_tag" ]' \
    "snapshot format parity leg" || bad=1
  require_once "$gate" '"$REPO_DIR/scripts/abi_proof_mutants.sh"' \
    "proof-mutants leg" || bad=1
  require_absent "$gate" 'bash "$REPO_DIR/scripts/abi_proof_mutants.sh"' \
    "proof-mutants mode bypass" || bad=1
  require_once "$gate" 'no .ipkg in $pkg_dir' \
    "verification package denominator leg" || bad=1
  require_once "$gate" '[ "$verif_count" -gt 0 ]' \
    "verification non-vacuous leg" || bad=1
  require_once "$gate" 'abi-model: ok' \
    "gate success line" || bad=1

  # --- Order: escape scan before toolchain, clean build before
  # typecheck, proof mutants and verification after parity.
  prev=0
  for marker in \
    'bash "$REPO_DIR/scripts/idris_escape_scan.sh" || fail' \
    '[ -n "$IDRIS2" ] && [ -x "$IDRIS2" ] || fail' \
    'rm -rf "$ABI_DIR/build"' \
    '"$IDRIS2" --build idaptik-abi.ipkg' \
    'smoke: natChars comparator rejects a wrong renderer' \
    '[ "$header_fns" = "$model_fns" ]' \
    '[ "$rust_tag" = "$idris_tag" ]' \
    '"$REPO_DIR/scripts/abi_proof_mutants.sh"' \
    '[ "$verif_count" -gt 0 ]' \
    'abi-model: ok'
  do
    line=$(first_line "$gate" "$marker")
    if [ -z "$line" ] || [ "$line" -le "$prev" ]; then
      echo "FAIL: gate legs out of order at: $marker" >&2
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

expect_pass "real abi-model wiring passes" "$WORKFLOW" "$GATE"

mutate "$GATE" "$tmp/g1.sh" \
  '/idris_escape_scan.sh" || fail/d'
expect_reject "dropped escape-scan leg" "$WORKFLOW" "$tmp/g1.sh" \
  "escape-scan leg"

mutate "$GATE" "$tmp/g2.sh" \
  '/\[ -n "\$IDRIS2" \] && \[ -x "\$IDRIS2" \]/d'
expect_reject "dropped toolchain fail-closed leg" "$WORKFLOW" "$tmp/g2.sh" \
  "toolchain fail-closed leg"

mutate "$GATE" "$tmp/g3.sh" \
  '/rm -rf "\$ABI_DIR\/build"/d'
expect_reject "dropped clean-build leg" "$WORKFLOW" "$tmp/g3.sh" \
  "clean-build leg"

mutate "$GATE" "$tmp/g4.sh" \
  '/no longer passes --total/d'
expect_reject "dropped --total leg" "$WORKFLOW" "$tmp/g4.sh" \
  "--total leg"

mutate "$GATE" "$tmp/g4h.sh" \
  '/require_no_holes "\${pkg_dir%\/}" \./d'
expect_reject "verification packages not asked for holes" "$WORKFLOW" "$tmp/g4h.sh" \
  "no-holes leg (verification packages)"

mutate "$GATE" "$tmp/g5.sh" \
  '/natChars comparator rejects a wrong renderer/d'
expect_reject "dropped comparator negative control" "$WORKFLOW" "$tmp/g5.sh" \
  "smoke comparator negative control"

mutate "$GATE" "$tmp/g6.sh" \
  's/\[ "\$header_fns" = "\$model_fns" \]/true/'
expect_reject "header correspondence made vacuous" "$WORKFLOW" "$tmp/g6.sh" \
  "header correspondence leg"

mutate "$GATE" "$tmp/g7.sh" \
  's/\[ "\$rust_tag" = "\$idris_tag" \]/true/'
expect_reject "format parity made vacuous" "$WORKFLOW" "$tmp/g7.sh" \
  "snapshot format parity leg"

mutate "$GATE" "$tmp/g8.sh" \
  '/abi_proof_mutants.sh/d'
expect_reject "dropped proof-mutants leg" "$WORKFLOW" "$tmp/g8.sh" \
  "proof-mutants leg"

mutate "$GATE" "$tmp/g9.sh" \
  's|IDRIS2="\$IDRIS2" "\$REPO_DIR/scripts/abi_proof_mutants.sh"|IDRIS2="$IDRIS2" bash "$REPO_DIR/scripts/abi_proof_mutants.sh"|'
expect_reject "proof mutants invoked via bash (mode bypass)" \
  "$WORKFLOW" "$tmp/g9.sh" "proof-mutants mode bypass"

mutate "$GATE" "$tmp/g10.sh" \
  '/verif_count" -gt 0/d'
expect_reject "dropped verification non-vacuous leg" \
  "$WORKFLOW" "$tmp/g10.sh" "verification non-vacuous leg"

mutate "$WORKFLOW" "$tmp/ci1.yml" \
  's/name: abi-model (Idris2 gate)/name: abi-model/'
expect_reject "renamed abi-model check" "$tmp/ci1.yml" "$GATE" \
  "abi-model job name"

mutate "$WORKFLOW" "$tmp/ci2.yml" \
  's|run: bash scripts/abi_model_check.sh|run: bash scripts/abi_model_check.sh \|\| true|'
expect_reject "gate run swallowed with || true" "$tmp/ci2.yml" "$GATE" \
  "abi-model exit-code swallowing"

mutate "$WORKFLOW" "$tmp/ci3.yml" \
  '/^  abi-model:$/a\    continue-on-error: true'
expect_reject "continue-on-error on abi-model job" "$tmp/ci3.yml" "$GATE" \
  "abi-model continue-on-error"

mutate "$WORKFLOW" "$tmp/ci4.yml" \
  's/"$IDRIS2_REF" "$IDRIS2_SHA256"/main "$IDRIS2_SHA256"/'
expect_reject "unpinned Idris2 bootstrap" "$tmp/ci4.yml" "$GATE" \
  "Idris2 bootstrap pin"

mutate "$WORKFLOW" "$tmp/ci7.yml" \
  '/rev-parse HEAD)" = "$3"/d'
expect_reject "fetched commit not compared" "$tmp/ci7.yml" "$GATE" \
  "fetched commit check"

mutate "$WORKFLOW" "$tmp/ci8.yml" \
  '/echo "$4  $1.sha256" | sha256sum --check/d'
expect_reject "source digest not compared" "$tmp/ci8.yml" "$GATE" \
  "source digest check"

mutate "$WORKFLOW" "$tmp/ci9.yml" \
  '/Idris 2, version $IDRIS2_VERSION/d'
expect_reject "compiler not asked for its commit" "$tmp/ci9.yml" "$GATE" \
  "compiler commit check"

mutate "$WORKFLOW" "$tmp/ci10.yml" \
  's|^          make -C support/c$|          git clone https://github.com/idris-lang/Idris2.git again\n&|'
expect_reject "a second, unpinned source" "$tmp/ci10.yml" "$GATE" \
  "unpinned clone"

mutate "$WORKFLOW" "$tmp/ci11.yml" \
  '/make bootstrap SCHEME=/s/$/ || true/'
expect_reject "bootstrap failure ignored" "$tmp/ci11.yml" "$GATE" \
  "abi-model exit-code swallowing"

mutate "$WORKFLOW" "$tmp/ci5.yml" \
  '/proof-receipt -- idris2 inputs/d'
expect_reject "dropped proved-inputs leg" "$tmp/ci5.yml" "$GATE" \
  "proved-inputs leg"

# The whole leg moved ahead of the gate: digests of nothing checked.
awk '/- name: ABI model gate/ && !done {
    print "      - run: cargo run -q -p idaptik-proof-ledger --bin proof-receipt -- idris2 inputs"
    done = 1
  }
  done && /^        run: cargo run -q -p idaptik-proof-ledger --bin proof-receipt/ { next }
  { print }' "$WORKFLOW" > "$tmp/ci6.yml"
expect_reject "inputs printed before the gate" "$tmp/ci6.yml" "$GATE" \
  "must be printed after the gate"

echo "abi-model negative controls: $checks checks, $failures failures"
[ "$failures" -eq 0 ]
