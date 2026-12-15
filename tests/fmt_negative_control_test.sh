#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Negative controls for the fmt gate (#296, Refs #296).
#
# The fmt check run is `cargo fmt --all -- --check` (justfile `fmt-check`),
# i.e. rustfmt in check mode over the workspace. A formatting gate that has
# never been seen to reject a known-unformatted file is not evidence: it may
# be passing because it stopped looking (wrong paths, empty file set, a
# config that disables the checks). This suite writes throwaway .rs files in
# a temp dir -- never in the workspace, so the deliberately unformatted
# fixtures cannot redden main -- and requires the real rustfmt, in the same
# --check mode and under a run-time copy of this repo's rustfmt config if
# one exists, to reject each unformatted case while the paired formatted
# file passes the same invocation in the same run.
#
# Scope, stated honestly: this proves rustfmt --check itself fires on
# style violations under this repo's config. It does not prove the CI job
# enumerates every workspace file; that enumeration is cargo fmt's, and a
# receipt for the job as a whole still belongs in
# docs/verification/negative-controls.md once this suite runs in CI.
#
# A missing rustfmt is a hard failure, not a skip: rustfmt is a pinned
# component in rust-toolchain.toml. For that reason this suite is
# `just fmt-test`, not part of the offline `fixture-tests` lane; wiring it
# into the fmt CI job before the gate itself is part of the maintainer
# workflow patch.
set -u

cd "$(dirname "$0")/.." || exit 1
REPO_DIR=$PWD

if ! command -v rustfmt >/dev/null 2>&1; then
  echo "fmt control: rustfmt is required (pinned component in rust-toolchain.toml); a missing binary is a hard failure, not a skip" >&2
  exit 2
fi

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

# Carry the repo's own formatting config into the throwaway tree, taken at
# run time, so the control fires under the same rules as the gate. If the
# repo has no config file, rustfmt defaults apply to both gate and control.
for cfg in rustfmt.toml .rustfmt.toml; do
  if [ -f "$REPO_DIR/$cfg" ]; then
    cp "$REPO_DIR/$cfg" "$tmp/$cfg"
  fi
done

failures=0
cases=0

run_check() {
  rustfmt --edition 2021 --check "$tmp/$1" 2>&1
}

expect_pass() {
  cases=$((cases + 1))
  out=$(run_check "$1")
  if [ $? -eq 0 ]; then
    echo "ok: $2 passes rustfmt --check"
  else
    echo "FAIL: $2 passes rustfmt --check: $out"
    failures=$((failures + 1))
  fi
}

expect_reject() {
  cases=$((cases + 1))
  out=$(run_check "$1")
  if [ $? -eq 0 ]; then
    echo "FAIL: $2 was accepted by rustfmt --check"
    failures=$((failures + 1))
    return
  fi
  case "$out" in
    *"$1"*|*Diff*)
      echo "ok: $2 rejected by rustfmt --check"
      ;;
    *)
      echo "FAIL: $2 rejected, but output names neither the file nor a diff; output: $out"
      failures=$((failures + 1))
      ;;
  esac
}

# Paired positive: formatted exactly as rustfmt would emit it.
cat > "$tmp/clean.rs" <<'EOF'
fn main() {
    let answer = 42;
    println!("{answer}");
}
EOF
expect_pass clean.rs "formatted file"

# Negative control 1: indentation rustfmt would rewrite.
cat > "$tmp/bad-indent.rs" <<'EOF'
fn main() {
        let answer = 42;
    println!("{answer}");
}
EOF
expect_reject bad-indent.rs "misindented file"

# Negative control 2: spacing rustfmt would rewrite.
cat > "$tmp/bad-spacing.rs" <<'EOF'
fn main( ) { let answer=42; println!("{answer}"); }
EOF
expect_reject bad-spacing.rs "misspaced file"

echo "fmt negative controls: $cases cases, $failures failures"
[ "$failures" -eq 0 ]
