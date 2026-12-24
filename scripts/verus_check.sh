#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
#
# Verify the shipped kernel (crates/idaptik-kernel) with Verus.
#
# The contracts sit on the shipped functions as `cfg_attr(verus_keep_ghost, ..)`
# attributes, beside Creusot's. Verus reads the crate's own source, so no
# function body is written for the prover. What the proof ledger says about each
# function is written once more, as a caller of it, in
# crates/idaptik-proof-ledger/verus_claims.rs.
#
#   1. verify     Verus on the kernel with the claims beside it, and with
#                 --no-cheating: no assume, admit or external_body.
#   2. contracts  the kernel with its contracts taken away. Every claim must
#                 fail, or it does not say what it seems to.
#   3. faults     one planted fault per claimed function. Each must fail, in
#                 that function, on the proof and not on the build.
#   4. ledger     every function the proof ledger's Verus rows name passed all
#                 three, and nothing else is claimed.
#
# Step 4 is the point. Verus passes over a function that carries no contract
# without a word, and a weakened contract verifies as well as a strong one, so
# "0 errors" also describes a crate that proves nothing the ledger says.
#
# usage: verus_check.sh            run the check
#        verus_check.sh --install  fetch the pinned release and its Rust
#
# The pinned release is used from where --install puts it. A missing tool is a
# failure, never a skip.

set -euo pipefail

# Verus reads its solver and its own library from these when they are set.
unset "${!VERUS_@}"

# The release archive holds Verus, its library and its Z3, so one digest pins
# all three. The commit is in the release's name.
VERUS_RELEASE=0.2026.12.20.7c69201
VERUS_SHA256=eadaef1792343e7bb8c220d63411d228d898085f5a66bca79e15754cf443b365
# The compiler that release is built for (`verus --version`).
VERUS_RUST=1.100.1

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
KERNEL="$REPO_DIR/crates/idaptik-kernel"
CLAIMS="$REPO_DIR/crates/idaptik-proof-ledger/verus_claims.rs"
HOME_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/idaptik-verus/$VERUS_RELEASE"
VERUS="$HOME_DIR/verus-x86-linux/verus"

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
  *) sed -n '3,29p' "${BASH_SOURCE[0]}" >&2; exit 2 ;;
esac

command -v jq >/dev/null || fail "jq is not installed"
[ -x "$VERUS" ] || fail "no Verus at $VERUS: run $0 --install"
version="$("$VERUS" --version --output-json 2>/dev/null)"
got="$(jq -r .verus.version <<<"$version")"
[ "$got" = "$VERUS_RELEASE" ] || fail "$VERUS is $got, not $VERUS_RELEASE"
got="$(jq -r .verus.toolchain <<<"$version")"
case "$got" in
  "$VERUS_RUST"-*) ;;
  *) fail "$VERUS runs Rust $got, not $VERUS_RUST" ;;
esac
edition="$(sed -n 's/^edition = "\(.*\)"$/\1/p' "$REPO_DIR/Cargo.toml")"
[ -n "$edition" ] || fail "no edition in Cargo.toml"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# Verify a copy of the kernel with the claims beside it. The copy is made anew
# each time, and each <sed expression> is applied to one <file> of it.
verify() { # <report> [<file> <sed expression>]...
  local report="$1" src="$work/src"
  shift
  rm -rf "$src"
  cp -r "$KERNEL/src" "$src"
  while [ $# -gt 0 ]; do
    cp "$src/$1" "$work/before"
    sed -i "$2" "$src/$1"
    if cmp -s "$work/before" "$src/$1"; then
      fail "the edit $2 did not apply to $1, so it shows nothing"
    fi
    shift 2
  done
  cp "$CLAIMS" "$src/claims.rs"
  printf 'mod claims;\n' >> "$src/lib.rs"
  "$VERUS" --crate-type=lib --crate-name idaptik_kernel --edition="$edition" \
    --no-cheating --output-json --time-expanded "$src/lib.rs" >"$report" 2>"$report.err"
}

# The functions whose proof failed. No answer when the crate did not get as far
# as a proof: a mutant that does not compile, or that Verus cannot translate,
# would be refused by a checker that proves nothing.
failed() { # <report>
  jq -er 'select(."verification-results" | ."encountered-vir-error" == false and .errors > 0)
          | ."times-ms".smt."smt-run-module-times"[]."function-breakdown"[]
          | select(.success == false) | .function | ltrimstr("idaptik_kernel::")' "$1" 2>/dev/null
}

# --- 1. the shipped crate and the claims about it ----------------------------
if ! verify "$work/kernel.json"; then
  cat "$work/kernel.json.err" >&2
  fail "the kernel does not verify, or does not keep a claim"
fi

# --- 2. the claims without the contracts -------------------------------------
# A contract is one line, or a block that ends in a line of `))]`.
contracts() { # <what stands in their place>
  local all='^ *#\[cfg_attr(verus_keep_ghost, verus_spec('
  printf '%s' "/$all.*))\\]\$/{s/verus_spec(.*/verus_spec($1))]/;b};/$all/,/^ *))\\]\$/c\\#[cfg_attr(verus_keep_ghost, verus_spec($1))]"
}
: > "$work/dropped"
drop() { # <edits as verify takes them>
  if verify "$work/dropped.json" "$@"; then
    fail "the claims hold without the contracts"
  fi
  failed "$work/dropped.json" | sed -n 's/^claims:://p' >> "$work/dropped" \
    || { cat "$work/dropped.json.err" >&2; fail "taking the contracts away broke the build, not the claims"; }
}
# Nothing promised: a claim about a result must fail. `eq` promises through its
# specification instead of a contract.
promise='/fn obeys_eq_spec/,/}/s/true/false/'
drop trace.rs "$(contracts '')" rng.rs "$(contracts '')" contrast.rs "$(contracts '')" \
  trace.rs "$promise" rng.rs "$promise"
# Nothing accepted: a claim must fail when its call is not allowed. This is the
# one that shows next_u32's claim, which is about no result.
drop trace.rs "$(contracts 'requires false')" rng.rs "$(contracts 'requires false')" \
  contrast.rs "$(contracts 'requires false')"

# --- 3. one planted fault per claimed function -------------------------------
: > "$work/killed"
plant() { # <function> <file> <sed expression>
  local function="$1"
  if verify "$work/mutant.json" "$2" "$3"; then
    fail "a fault in $function still verifies"
  fi
  [ "$(failed "$work/mutant.json")" = "$function" ] \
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

# An assumption is refused, even where it would hide a fault.
if verify "$work/assumed.json" trace.rs \
  's|(base / hops\.max(1))\.max(1)|proof! { assume(false); } base / hops.max(1)|'; then
  fail "a proof that assumes its result was accepted"
fi
grep -q 'not allowed with `--no-cheating`' "$work/assumed.json.err" \
  || { cat "$work/assumed.json.err" >&2; fail "the planted assumption failed for another reason"; }
echo 'verus-check: refused an assumption'

# --- 4. what the ledger claims ------------------------------------------------
cd "$REPO_DIR"
cargo run -q -p idaptik-proof-ledger --bin proof-receipt -- \
  verus run "$work/kernel.json" "$work/dropped" "$work/killed"
