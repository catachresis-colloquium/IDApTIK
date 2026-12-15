#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Negative controls for the supply-chain gate (#296, Refs #296).
#
# deny.toml bans the font-parser path (ttf-parser, ab_glyph,
# ab_glyph_rasterizer) so it cannot quietly return on a Bevy upgrade
# (issue #105). A ban that has never been seen to fire is not evidence:
# this suite builds throwaway crates in a temp dir -- never in the
# workspace, so the deliberately bad graph cannot redden main -- and
# requires the real cargo-deny, under a copy of this repo's own
# deny.toml taken at run time, to reject each banned name for that
# reason, while the paired crate with no banned dependency passes the
# same `check bans` in the same run.
#
# Only `bans` is checked, deliberately: the control isolates the ban
# list. Advisories, licences and sources have their own rows in
# docs/verification/negative-controls.md and are not claimed here.
#
# A missing cargo-deny is a hard failure, not a skip, mirroring the
# supply-chain recipe: install the pinned version used by CI (0.20.2).
# For that reason this suite is `just supply-chain-test`, not part of
# the offline `fixture-tests` lane; wiring it into the supply-chain CI
# job before the gate itself is part of the maintainer workflow patch.
set -u

cd "$(dirname "$0")/.." || exit 1
REPO_DIR=$PWD

if ! command -v cargo >/dev/null 2>&1 || ! cargo deny --version >/dev/null 2>&1; then
  echo "supply-chain control: cargo-deny is required (pinned CI version 0.20.2); a missing binary is a hard failure, not a skip" >&2
  exit 2
fi

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

failures=0
cases=0

# make_case <case-name> <banned-crate-or-empty>
# Creates $tmp/<case-name>/Cargo.toml plus a local stub crate carrying
# the banned name, so no network or registry access is involved: the
# ban is on the name in the graph, whatever its source.
make_case() {
  case_name=$1
  banned=$2
  mkdir -p "$tmp/$case_name/src"
  cp "$REPO_DIR/deny.toml" "$tmp/$case_name/deny.toml"
  {
    printf '[package]\n'
    printf 'name = "supply-chain-control-%s"\n' "$case_name"
    printf 'version = "0.1.0"\n'
    printf 'edition = "2021"\n'
    printf 'license = "MIT"\n'
    printf '\n[dependencies]\n'
    if [ -n "$banned" ]; then
      mkdir -p "$tmp/stubs/$banned/src"
      {
        printf '[package]\n'
        printf 'name = "%s"\n' "$banned"
        printf 'version = "0.1.0"\n'
        printf 'edition = "2021"\n'
        printf 'license = "MIT"\n'
      } > "$tmp/stubs/$banned/Cargo.toml"
      printf '// Local stub carrying a banned name; never published.\n' \
        > "$tmp/stubs/$banned/src/lib.rs"
      printf '%s = { path = "../stubs/%s" }\n' "$banned" "$banned"
    fi
    # Keep the throwaway crate out of any enclosing workspace.
    printf '\n[workspace]\n'
  } > "$tmp/$case_name/Cargo.toml"
  printf '// Throwaway control crate.\n' > "$tmp/$case_name/src/lib.rs"
}

run_bans() {
  cargo deny --manifest-path "$tmp/$1/Cargo.toml" \
    check bans --hide-inclusion-graph 2>&1
}

# Paired positive: no banned dependency, same policy, must pass.
make_case clean ""
cases=$((cases + 1))
out=$(run_bans clean)
if [ $? -eq 0 ]; then
  echo "ok: clean crate passes check bans"
else
  echo "FAIL: clean crate passes check bans: $out"
  failures=$((failures + 1))
fi

# Negative controls: each banned name must be rejected, for that name.
for banned in ttf-parser ab_glyph ab_glyph_rasterizer; do
  cases=$((cases + 1))
  if ! grep -q "name = \"$banned\"" "$REPO_DIR/deny.toml"; then
    echo "FAIL: $banned is no longer banned in deny.toml; the control cannot fire and the policy change needs recording, not a fixture edit"
    failures=$((failures + 1))
    continue
  fi
  make_case "banned-$banned" "$banned"
  out=$(run_bans "banned-$banned")
  if [ $? -eq 0 ]; then
    echo "FAIL: banned crate $banned was accepted by check bans"
    failures=$((failures + 1))
    continue
  fi
  case "$out" in
    *"$banned"*banned*|*banned*"$banned"*)
      echo "ok: banned crate $banned rejected as banned"
      ;;
    *)
      echo "FAIL: banned crate $banned rejected, but not named as banned; output: $out"
      failures=$((failures + 1))
      ;;
  esac
done

echo "supply-chain banned-crate controls: $cases cases, $failures failures"
[ "$failures" -eq 0 ]
