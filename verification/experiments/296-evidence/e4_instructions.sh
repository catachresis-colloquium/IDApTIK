#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# E4b (Refs #296): the same planted slowdowns, counted in instructions instead of
# timed. Criterion's --test mode runs each bench body once, set-up included, so
# +15% loop work shows as less than +15%; what matters is the spread at +0%.
# usage: e4_instructions.sh <checkout with a usable Cargo.lock> [repeats=3]
# Output rows: bench  work  lowest  highest  verdict against the +0% range
set -euo pipefail
tree=$1 reps=${2:-3}
command -v valgrind >/dev/null || { echo "could not check: valgrind missing" >&2; exit 2; }
src=$tree/crates/idaptik-core/benches/core_benches.rs
keep=$(mktemp); cp "$src" "$keep"; trap 'cp "$keep" "$src"; rm -f "$keep"' EXIT
sed -i 's/for _ in 0\.\.60 {/for _ in 0..ticks() {/' "$src"
printf '\nfn ticks() -> u32 {\n    std::env::var("BENCH_TICKS").unwrap().parse().unwrap()\n}\n' >> "$src"
[ "$(grep -c '0\.\.ticks()' "$src")" -eq 2 ] || { echo "could not check: plant did not apply" >&2; exit 2; }
exe=$(cd "$tree" && cargo bench --locked -p idaptik-core --bench core_benches --no-run 2>&1 | sed -n 's/.*(\(.*core_benches-.*\))$/\1/p')
[ -x "$exe" ] || { echo "could not check: bench did not build" >&2; exit 2; }
one() {
  local n
  # a small wrapper process is counted too; the bench itself is the larger count
  n=$(BENCH_TICKS=$2 valgrind --tool=cachegrind --cache-sim=no --cachegrind-out-file=/dev/null "$exe" --bench --test "$1" 2>&1 |
    awk '/I +refs:/ { gsub(",", "", $NF); if ($NF + 0 > m) m = $NF + 0 } END { if (m) printf "%d", m }')
  [ -n "$n" ] || { echo "could not check: no count for $1" >&2; return 2; }
  echo "$n"
}
for b in sim_tick_idle_60 sim_snapshot signal_step_60; do for t in 60 69 78; do
  c=(); for _ in $(seq "$reps"); do c+=("$(one "$b" "$t")"); done
  read -r lo hi < <(printf '%s\n' "${c[@]}" | sort -n | sed -n '1p;$p' | paste -sd' ')
  [ "$t" -eq 60 ] && base=$hi && v=baseline || { [ "$lo" -gt $((base + base / 1000)) ] && v=RED || v=same; }
  printf '%-18s +%d%%\t%s\t%s\t%s\n' "$b" $(((t - 60) * 100 / 60)) "$lo" "$hi" "$v"
done; done
