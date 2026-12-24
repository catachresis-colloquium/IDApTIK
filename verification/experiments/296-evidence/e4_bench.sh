#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# E4 (Refs #296): can the documented bench rule (median >10% investigate, >25%
# block; docs/verification/benchmarks.md) tell a planted slowdown from no change?
#
# Works on a throwaway copy of the bench file: the two 60-iteration loops read
# their count from BENCH_TICKS, so 60 is A/A, 69 is +15% work, 78 is +30% work.
# usage: e4_bench.sh <checkout with a usable Cargo.lock> <raw.tsv> [rounds=8]
# Output rows: round  ticks  bench  median_ns
set -euo pipefail
tree=$1 raw=$2 rounds=${3:-8}
src=$tree/crates/idaptik-core/benches/core_benches.rs
keep=$(mktemp); cp "$src" "$keep"; trap 'cp "$keep" "$src"; rm -f "$keep"' EXIT
sed -i 's/for _ in 0\.\.60 {/for _ in 0..ticks() {/' "$src"
printf '\nfn ticks() -> u32 {\n    std::env::var("BENCH_TICKS").unwrap().parse().unwrap()\n}\n' >> "$src"
[ "$(grep -c '0\.\.ticks()' "$src")" -eq 2 ] || { echo "could not check: plant did not apply" >&2; exit 2; }
exe=$(cd "$tree" && cargo bench --locked -p idaptik-core --bench core_benches --no-run 2>&1 | sed -n 's/.*(\(.*core_benches-.*\))$/\1/p')
[ -x "$exe" ] || { echo "could not check: bench did not build" >&2; exit 2; }
work=$(mktemp -d)
: > "$raw"
for r in $(seq "$rounds"); do
  for t in 60 69 78; do                      # interleaved, so drift hits all arms
    (cd "$work" && BENCH_TICKS=$t CRITERION_HOME=$work/c "$exe" --bench --quick --noplot 2>&1) |
      awk -v r="$r" -v t="$t" '
        /^[a-z_0-9]+ / && NF == 1 { name = $1 } /^[a-z_0-9]+$/ { name = $1 }
        /time:/ { if ($1 != "time:") name = $1
          match($0, /\[.*\]/); split(substr($0, RSTART + 1, RLENGTH - 2), v, " ")
          m = v[3]; u = v[4]; if (u ~ /^ns/) k = 1; else if (u ~ /^ms/) k = 1e6; else k = 1e3
          printf "%s\t%s\t%s\t%.1f\n", r, t, name, m * k }' >> "$raw"
  done
done
rm -rf "$work"
want=$((rounds * 9)); got=$(wc -l < "$raw")
[ "$got" -eq "$want" ] || { echo "could not check: $got of $want samples" >&2; exit 2; }
echo "samples: $got of $want"
