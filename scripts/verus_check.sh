#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
#
# Verify the shipped kernel (crates/idaptik-kernel) with Verus.
#
# The contracts sit on the shipped functions as `cfg_attr(verus_keep_ghost, ..)`
# attributes, beside Creusot's. Verus reads the crate's own source, so nothing
# is copied and no function body is written for the prover.
#
#   1. verify    Verus on src/lib.rs, with --no-cheating: no assume, admit or
#                external_body.
#   2. mutants   one planted fault per claimed function. Each must fail, in
#                that function, on the proof and not on the build.
#   3. claims    every function the proof ledger's Verus rows name was verified
#                in step 1 and had its fault rejected in step 2.
#
# Step 3 is the point. Verus passes over a function that carries no contract
# without a word, so "0 errors" also describes a crate whose contracts are gone.
#
# usage: verus_check.sh            run the check
#        verus_check.sh --install  fetch the pinned release and its Rust
#
# $VERUS names the binary; without it the pinned release is looked for where
# --install puts it. A missing tool is a failure, never a skip.

set -euo pipefail

# The release archive holds Verus, its library and its Z3, so one digest pins
# all three. The commit is in the release's name.
VERUS_RELEASE=0.2026.12.20.7c69201
VERUS_SHA256=eadaef1792343e7bb8c220d63411d228d898085f5a66bca79e15754cf443b365
# The compiler that release is built for (`verus --version`).
VERUS_RUST=1.100.1

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
KERNEL="$REPO_DIR/crates/idaptik-kernel"
HOME_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/idaptik-verus/$VERUS_RELEASE"
VERUS="${VERUS:-$HOME_DIR/verus-x86-linux/verus}"

fail() { printf 'verus-check: FAIL %s\n' "$1" >&2; exit 1; }

install_verus() {
  local work
  work="$(mktemp -d)"
  trap 'rm -rf "$work"' RETURN
  curl --proto '=https' --proto-redir '=https' --fail --silent --show-error --location --retry 3 \
    "https://github.com/verus-lang/verus/releases/download/release/$VERUS_RELEASE/verus-$VERUS_RELEASE-x86-linux.zip" \
    -o "$work/verus.zip"
  printf '%s  %s\n' "$VERUS_SHA256" "$work/verus.zip" | sha256sum --check
  mkdir -p "$HOME_DIR"
  unzip -q -o "$work/verus.zip" -d "$HOME_DIR"
  rustup toolchain install "$VERUS_RUST" --profile minimal
}

case "${1:-}" in
  --install) install_verus; exit 0 ;;
  "") ;;
  *) sed -n '3,27p' "${BASH_SOURCE[0]}" >&2; exit 2 ;;
esac

command -v jq >/dev/null || fail "jq is not installed"
[ -x "$VERUS" ] || fail "no Verus at $VERUS: run $0 --install"
got="$("$VERUS" --version --output-json 2>/dev/null | jq -r .verus.version)"
[ "$got" = "$VERUS_RELEASE" ] || fail "$VERUS is $got, not $VERUS_RELEASE"
edition="$(sed -n 's/^edition = "\(.*\)"$/\1/p' "$REPO_DIR/Cargo.toml")"
[ -n "$edition" ] || fail "no edition in Cargo.toml"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

verify() { # <crate dir> <report>
  "$VERUS" --crate-type=lib --crate-name idaptik_kernel --edition="$edition" \
    --no-cheating --output-json --time-expanded "$1/src/lib.rs" >"$2" 2>"$2.err"
}

# --- 1. the shipped crate ----------------------------------------------------
if ! verify "$KERNEL" "$work/kernel.json"; then
  cat "$work/kernel.json.err" >&2
  fail "the kernel does not verify"
fi

# --- 2. one planted fault per claimed function -------------------------------
: > "$work/killed"
plant() { # <function> <file> <sed expression>
  local function="$1" file="$2" expr="$3" m="$work/mutant"
  rm -rf "$m"
  mkdir "$m"
  cp -r "$KERNEL/src" "$m/src"
  sed -i "$expr" "$m/src/$file"
  if cmp -s "$KERNEL/src/$file" "$m/src/$file"; then
    fail "the fault for $function did not apply, so it shows nothing"
  fi
  if verify "$m" "$work/mutant.json"; then
    fail "a fault in $function still verifies"
  fi
  # Failed, but on what? A mutant that does not compile, or that Verus cannot
  # translate, would be refused by a checker that proves nothing.
  jq -e --arg f "idaptik_kernel::$function" '
      (."verification-results" | ."encountered-vir-error" == false and .errors > 0)
      and ([."times-ms".smt."smt-run-module-times"[]."function-breakdown"[]
            | select(.success == false) | .function] == [$f])
    ' "$work/mutant.json" >/dev/null 2>&1 \
    || { cat "$work/mutant.json.err" >&2; fail "the fault in $function did not fail the proof of $function alone"; }
  printf '%s\n' "$function" >> "$work/killed"
  printf 'verus-check: rejected a fault in %s\n' "$function"
}
plant trace::Trace::new trace.rs 's/^            progress: 0,$/            progress: threshold,/'
plant trace::Trace::advance trace.rs 's|(base / hops\.max(1))\.max(1)|base / hops.max(1)|'
plant trace::Trace::traced trace.rs '/pub fn traced(/,/^    }/s/>=/>/'
plant trace::Trace::progress trace.rs '/pub fn progress(/,/^    }/s/self\.progress/self.threshold/'
plant trace::Trace::threshold trace.rs '/pub fn threshold(/,/^    }/s/self\.threshold/self.progress/'
plant trace::Trace::eq trace.rs '/^impl PartialEq for Trace/,/^}/s/ && self\.threshold == rhs\.threshold//'
plant trace::Alert::eq trace.rs '/^impl PartialEq for Alert/,/^}/{/(Alert::PowerCut, Alert::PowerCut)/d}'
plant rng::Mulberry32::new rng.rs 's/Self { state: seed }/Self { state: 0 }/'
plant rng::Mulberry32::next_u32 rng.rs 's/self\.state\.wrapping_add(0x6D2B_79F5)/self.state + 0x6D2B_79F5/'
plant rng::Mulberry32::eq rng.rs '/^impl PartialEq for Mulberry32/,/^}/s/self\.state == rhs\.state/true/'
plant contrast::luminance contrast.rs 's/7152 \* (g as u64)/7153 * (g as u64)/'
plant contrast::meets contrast.rs 's|LUMINANCE_SCALE / 20;|LUMINANCE_SCALE / 21;|'

# --- 3. what the ledger claims ------------------------------------------------
cd "$REPO_DIR"
cargo run -q -p idaptik-proof-ledger --bin proof-receipt -- \
  verus run "$work/kernel.json" "$work/killed"
