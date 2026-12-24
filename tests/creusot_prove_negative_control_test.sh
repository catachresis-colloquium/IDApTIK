#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Negative controls for the shared Creusot prove gate (#296, Refs #296).
#
# The "Shared kernel proof / Creusot proofs (cargo creusot prove)" check
# run is the prove job of hyperpolymath/proven-cicd-and-workflows'
# creusot-gate workflow, called from
# .github/workflows/creusot-shared-canary.yml. It is the last
# none-recorded row among the shared-kernel jobs: detect, theatre and
# verdict already have suites. A prove gate that has never been seen to
# refuse a bad prover is not evidence -- it could be reporting success
# for a prover that proves anything, or for zero proved files.
#
# This suite fetches check.sh at exactly the SHA the canary workflow
# pins (parsed from that workflow at run time, so the control can never
# drift from the gate it controls) and runs its prove phase over
# throwaway caller trees with a stub `cargo` whose prover behaviour is
# selected per case:
#
#   paired positive  a prover that refuses the planted false contract,
#                    proves the planted true one with a nonzero
#                    proved-file denominator, and proves the caller
#                    crate likewise: the gate exits 0;
#   bad provers      a prover that proves the planted FALSE contract, one
#                    that cannot prove the planted TRUE contract, and
#                    one whose positive control reports no proved
#                    files must each be refused with status 2 (no proof
#                    performed), never celebrated;
#   bad caller runs  a caller proof exiting nonzero is status 1, and a
#                    caller proof exiting zero with no proved-file
#                    denominator is status 2, not a pass;
#   scope guards     no obligations, scope-narrowing PROVE_ARGS
#                    (--skip-prove, a positional pattern, -j 0), a
#                    missing cargo-creusot, and a missing or malformed
#                    workspace why3find.json must each refuse with
#                    status 2 before any caller proof is claimed;
#   allowed options  --no-cache -j 2 (scope-preserving) still passes.
#
# Scope, stated honestly: the stub stands in for cargo/cargo-creusot, so
# this suite covers the gate's own refusal logic completely without a
# prover; it does not cover whether the real Creusot proves the real
# kernel, which only a CI run of the canary itself evidences. The
# caller tree carries a creusot-std dependency and no .rs files, so the
# gate's source-facts reader is not exercised here. Wiring this suite
# into CI is part of the maintainer workflow patch. Until then this is
# `just creusot-prove-test`, not part of the offline fixture-tests lane:
# it needs git, jq and network to fetch the pinned gate, and a missing
# prerequisite or a failed fetch is a hard failure, never a skip.
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
checks=0
failures=0

pass() { checks=$((checks + 1)); printf '  ok: %s\n' "$1"; }
fail() { printf '  FAIL: %s\n' "$1" >&2; failures=$((failures + 1)); }

for tool in git jq; do
  command -v "$tool" >/dev/null 2>&1 || {
    echo "creusot-prove control: $tool is required; a missing prerequisite is a hard failure, not a skip" >&2
    exit 2
  }
done

# The pin comes from the caller workflow itself: one uses: line, one SHA.
CANARY="$ROOT/.github/workflows/creusot-shared-canary.yml"
PIN="$(grep -oE 'hyperpolymath/proven-cicd-and-workflows/\.github/workflows/creusot-gate\.yml@[0-9a-f]{40}' "$CANARY" | head -n 1 | sed 's/.*@//')"
if [[ ! "$PIN" =~ ^[0-9a-f]{40}$ ]]; then
  echo "creusot-prove control: cannot parse the pinned suite SHA from $CANARY -- NO CHECK WAS PERFORMED" >&2
  exit 2
fi

SUITE="$TMP/suite"
git init --quiet "$SUITE" || exit 2
git -C "$SUITE" remote add origin https://github.com/hyperpolymath/proven-cicd-and-workflows.git
if ! git -C "$SUITE" fetch --quiet --no-tags --depth=1 origin "$PIN"; then
  echo "creusot-prove control: fetching the pinned gate at $PIN failed -- NO CHECK WAS PERFORMED" >&2
  exit 2
fi
git -C "$SUITE" checkout --quiet --detach --force FETCH_HEAD || exit 2
if [[ "$(git -C "$SUITE" rev-parse HEAD)" != "$PIN" ]]; then
  echo "creusot-prove control: fetched gate is not at the pinned SHA $PIN -- NO CHECK WAS PERFORMED" >&2
  exit 2
fi
CHECK="$SUITE/actions/creusot-check/check.sh"
[[ -f "$CHECK" ]] || {
  echo "creusot-prove control: $CHECK absent at the pinned SHA -- NO CHECK WAS PERFORMED" >&2
  exit 2
}

# Stub cargo: metadata resolves the caller manifest; `creusot init`
# supplies why3find.json; proof runs behave per $STUB_MODE and per
# directory (planted failing/passing control, or the caller crate).
mkdir -p "$TMP/bin"
cat > "$TMP/bin/cargo" <<'STUB'
#!/usr/bin/env bash
mode="${STUB_MODE:-good}"
case "${1:-}" in
  metadata)
    manifest=""
    while [[ $# -gt 0 ]]; do
      [[ "$1" == "--manifest-path" ]] && manifest="$2"
      shift
    done
    printf '{"workspace_root":"%s","packages":[{"name":"caller","manifest_path":"%s"}]}\n' \
      "$(dirname "$manifest")" "$manifest"
    ;;
  creusot)
    shift
    case "${1:-}" in
      --help)
        [[ "$mode" == "no-creusot" ]] && exit 1
        exit 0
        ;;
      init)
        printf '{}\n' > why3find.json
        exit 0
        ;;
      *)
        case "$(basename "$PWD")" in
          creusot-control-failing)
            if [[ "$mode" == "always-pass" ]]; then
              echo 'Proved (1 files)'
              exit 0
            fi
            echo 'planted false contract refused by stub prover' >&2
            exit 1
            ;;
          creusot-control-passing)
            case "$mode" in
              always-fail) echo 'stub prover cannot prove' >&2; exit 1 ;;
              positive-zero) echo 'done, nothing proved'; exit 0 ;;
              *) echo 'Proved (1 files)'; exit 0 ;;
            esac
            ;;
          *)
            case "$mode" in
              caller-fail) echo 'caller proof failed in stub' >&2; exit 3 ;;
              caller-zero) echo 'done, nothing proved'; exit 0 ;;
              *) echo 'Proved (1 files)'; exit 0 ;;
            esac
            ;;
        esac
        ;;
    esac
    ;;
  *)
    echo "stub cargo: unexpected invocation: $*" >&2
    exit 1
    ;;
esac
STUB
chmod +x "$TMP/bin/cargo"

# Caller tree: one package depending on creusot-std, no .rs files (so
# the source-facts reader stays out of scope), valid why3find.json.
make_caller() { # <dir>
  mkdir -p "$1"
  cat > "$1/Cargo.toml" <<'TOML'
[package]
name = "caller"
version = "0.0.0"
edition = "2021"
[dependencies]
creusot-std = "0.15.0"
TOML
  printf '{}\n' > "$1/why3find.json"
}

case_no=0
run_case() { # <label> <tree> <mode> <prove_args> <want_status> <want_substring>
  local label="$1" tree="$2" mode="$3" prove_args="$4" want="$5" needle="$6"
  case_no=$((case_no + 1))
  local out status
  out="$(CREUSOT_GATE_PHASE=prove WORKING_DIRECTORY="$tree" \
    CREUSOT_FACTS="$TMP/facts-$case_no" STUB_MODE="$mode" \
    PROVE_ARGS="$prove_args" PATH="$TMP/bin:$PATH" \
    bash "$CHECK" 2>&1)"
  status=$?
  if [[ "$status" -eq "$want" && "$out" == *"$needle"* ]]; then
    pass "$label (status $status)"
  else
    fail "$label: wanted status $want containing '$needle', got status $status"
    printf '%s\n' "$out" | sed 's/^/    /' >&2
  fi
}

CALLER="$TMP/caller-tree"
make_caller "$CALLER"

run_case "paired positive: refusing/proving prover, caller proved" \
  "$CALLER" good "" 0 "controls passed and all 1 selected crate"
run_case "scope-preserving PROVE_ARGS still pass" \
  "$CALLER" good "--no-cache -j 2" 0 "controls passed"
run_case "prover that proves the planted FALSE contract is refused" \
  "$CALLER" always-pass "" 2 "planted FALSE contract was reported proved"
run_case "prover that cannot prove the planted TRUE contract is refused" \
  "$CALLER" always-fail "" 2 "planted TRUE contract did not prove"
run_case "positive control with no proved files is refused" \
  "$CALLER" positive-zero "" 2 "positive control reported no nonzero proved-file denominator"
run_case "caller proof exiting nonzero is a failure, not unavailable" \
  "$CALLER" caller-fail "" 1 "'cargo creusot' exited 3"
run_case "caller proof with zero proved files is not a pass" \
  "$CALLER" caller-zero "" 2 "reported no nonzero proved-file denominator; proof coverage is unavailable"
run_case "missing cargo-creusot refuses before proving" \
  "$CALLER" no-creusot "" 2 "'cargo creusot' is not available"
run_case "scope-narrowing --skip-prove is refused" \
  "$CALLER" good "--skip-prove" 2 "unsupported PROVE_ARGS"
run_case "positional proof pattern is refused" \
  "$CALLER" good "caller" 2 "unsupported PROVE_ARGS"
run_case "-j 0 is refused" \
  "$CALLER" good "-j 0" 2 "unsupported PROVE_ARGS"

EMPTY="$TMP/empty-tree"
mkdir -p "$EMPTY"
run_case "no obligations: prove phase refuses, claims nothing" \
  "$EMPTY" good "" 2 "no Creusot obligations in this tree"

NOWHY="$TMP/no-why3find-tree"
make_caller "$NOWHY"
rm "$NOWHY/why3find.json"
run_case "missing workspace why3find.json is refused" \
  "$NOWHY" good "" 2 "missing Cargo workspace Why3find configuration"

BADWHY="$TMP/bad-why3find-tree"
make_caller "$BADWHY"
printf '[]\n' > "$BADWHY/why3find.json"
run_case "malformed workspace why3find.json is refused" \
  "$BADWHY" good "" 2 "malformed Why3find configuration"

echo "creusot-prove control: $checks checks, $failures failures (pinned gate $PIN)"
[[ "$failures" -eq 0 ]]
