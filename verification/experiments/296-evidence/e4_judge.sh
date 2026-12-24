#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Judge e4_bench.sh output two ways over the same samples.
#   single  the documented rule: one run against one recorded baseline run
#           (every ordered pair of rounds)
#   paired  interleaved: median over rounds of the within-round ratio, called a
#           regression only if a sign test over the rounds also agrees
#           (at least 9 of 10 rounds above threshold/2; p <= 11/1024 under no change)
set -euo pipefail
awk -F'\t' '
  { x[$3, $2, $1] = $4; b[$3]; if ($1 > R) R = $1 }
  function med(a, n,  i, j, t) { for (i = 1; i < n; i++) for (j = i + 1; j <= n; j++) if (a[j] < a[i]) { t = a[i]; a[i] = a[j]; a[j] = t }
    return n % 2 ? a[(n + 1) / 2] : (a[n / 2] + a[n / 2 + 1]) / 2 }
  END {
    printf "%-18s %-6s %10s %10s %10s  %-14s %-14s %-9s %s\n", "bench", "work", "min_us", "median_us", "max_us", "single>10%", "single>25%", "paired", "rounds up"
    for (n in b) for (t = 60; t <= 78; t += 9) {
      a10 = a25 = p = up = 0; delete s; delete q
      for (i = 1; i <= R; i++) { s[i] = x[n, t, i]; q[i] = x[n, t, i] / x[n, 60, i]; if (q[i] > 1.05) up++
        for (j = 1; j <= R; j++) if (i != j) { p++; r = x[n, t, i] / x[n, 60, j]; if (r > 1.10) a10++; if (r > 1.25) a25++ } }
      m = med(s, R); mq = med(q, R)
      printf "%-18s %+4d%% %10.2f %10.2f %10.2f  %-14s %-14s %-9s %s\n", n, (t - 60) * 100 / 60, s[1] / 1e3, m / 1e3, s[R] / 1e3, a10 " of " p, a25 " of " p, sprintf("%.3f%s", mq, (t > 60 && mq > 1.10 && up >= R * 0.9) ? " RED" : ""), (t == 60 ? "-" : up " of " R)
    }
  }' "$1" | (read -r h; echo "$h"; sort)
