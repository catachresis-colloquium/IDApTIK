#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Negative controls for the clippy leg of the test-ghost and bevy-frontend
# gates (#296, Refs #296).
#
# Both gates run `cargo clippy ... --all-targets -- -D warnings` (justfile
# `test-ghost` and `lint`; the bevy-frontend CI job runs the same form over
# idaptik-bevy). A lint gate that has never been seen to reject a known
# lint violation is not evidence: it may be passing because clippy stopped
# looking (wrong package set, a dropped `-D warnings`, a config that allows
# everything). This suite writes throwaway crates in a temp dir -- never in
# the workspace, so the deliberately linty fixtures cannot redden main --
# and requires the real clippy, under the same `--all-targets -- -D
# warnings` invocation, to reject each violation for the named reason while
# the paired clean crate passes the same invocation in the same run.
#
# The three violations are chosen to separate the ways this gate can
# silently stop firing:
#   1. a clippy::all style lint (bool_comparison) -- clippy itself runs;
#   2. a second, unrelated clippy::all lint (needless_range_loop) -- the
#      first lint is not a lone survivor of an allow-everything config;
#   3. a plain rustc warning (unused variable) -- `-D warnings` is really
#      wired, so warnings are errors, not decoration.
#
# Scope, stated honestly: this proves clippy with `-D warnings` fires on
# known violations under this repo's toolchain pin. It does not prove the
# CI jobs enumerate every package they claim to; that enumeration is the
# justfile/CI package list, and a receipt for either job as a whole still
# belongs in docs/verification/negative-controls.md once this suite runs
# in CI. There is no clippy.toml in this repo, so no config needs carrying
# into the throwaway tree; if one is added, copy it here at run time the
# way the fmt suite copies the rustfmt config.
#
# A missing cargo or clippy component is a hard failure, not a skip:
# clippy is a pinned component in rust-toolchain.toml. For that reason this
# suite is `just clippy-test`, not part of the offline `fixture-tests`
# lane; wiring it into the test-ghost/bevy-frontend CI jobs before the
# gate itself is part of the maintainer workflow patch.
set -u

cd "$(dirname "$0")/.." || exit 1

if ! command -v cargo >/dev/null 2>&1; then
  echo "clippy control: cargo is required; a missing binary is a hard failure, not a skip" >&2
  exit 2
fi
if ! cargo clippy --version >/dev/null 2>&1; then
  echo "clippy control: the clippy component is required (pinned in rust-toolchain.toml); a missing component is a hard failure, not a skip" >&2
  exit 2
fi

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

# Throwaway crates must not reach the network or the workspace target dir.
export CARGO_NET_OFFLINE=true
export CARGO_TARGET_DIR="$tmp/target"

make_crate() {
  # $1 = crate dir name; lib.rs arrives on stdin.
  mkdir -p "$tmp/$1/src"
  cat > "$tmp/$1/Cargo.toml" <<EOF
[package]
name = "clippy-control-$1"
version = "0.0.0"
edition = "2021"

[workspace]
EOF
  cat > "$tmp/$1/src/lib.rs"
}

failures=0
cases=0

run_clippy() {
  cargo clippy --manifest-path "$tmp/$1/Cargo.toml" --all-targets -- -D warnings 2>&1
}

expect_pass() {
  cases=$((cases + 1))
  out=$(run_clippy "$1")
  if [ $? -eq 0 ]; then
    echo "ok: $2 passes cargo clippy --all-targets -- -D warnings"
  else
    echo "FAIL: $2 passes cargo clippy --all-targets -- -D warnings: $out"
    failures=$((failures + 1))
  fi
}

expect_reject() {
  # $1 = crate, $2 = label, $3 = text the diagnostic must name.
  cases=$((cases + 1))
  out=$(run_clippy "$1")
  if [ $? -eq 0 ]; then
    echo "FAIL: $2 was accepted by cargo clippy --all-targets -- -D warnings"
    failures=$((failures + 1))
    return
  fi
  case "$out" in
    *"$3"*)
      echo "ok: $2 rejected, diagnostic names $3"
      ;;
    *)
      echo "FAIL: $2 rejected, but diagnostic does not name $3; output: $out"
      failures=$((failures + 1))
      ;;
  esac
}

# Paired positive: no lint, no warning.
make_crate clean <<'EOF'
pub fn is_ready(flag: bool) -> bool {
    flag
}

pub fn total(values: &[i32]) -> i32 {
    values.iter().sum()
}
EOF
expect_pass clean "clean crate"

# Negative control 1: clippy::bool_comparison.
make_crate bool-comparison <<'EOF'
pub fn is_ready(flag: bool) -> bool {
    flag == true
}
EOF
expect_reject bool-comparison "bool_comparison crate" "bool_comparison"

# Negative control 2: clippy::needless_range_loop.
make_crate needless-range-loop <<'EOF'
pub fn total(values: &[i32]) -> i32 {
    let mut sum = 0;
    for i in 0..values.len() {
        sum += values[i];
    }
    sum
}
EOF
expect_reject needless-range-loop "needless_range_loop crate" "needless_range_loop"

# Negative control 3: a plain rustc unused-variable warning, denied only
# if `-D warnings` is really in the invocation.
make_crate unused-variable <<'EOF'
pub fn noop() {
    let unused_value = 42;
}
EOF
expect_reject unused-variable "unused-variable crate" "unused"

echo "clippy negative controls: $cases cases, $failures failures"
[ "$failures" -eq 0 ]
