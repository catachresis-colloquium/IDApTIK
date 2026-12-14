# Benchmarks (#311)

Criterion benches live in `crates/idaptik-core/benches/core_benches.rs`:

- `sim_tick_idle_60` — 60 idle ticks of the Ghost Lobby sim.
- `sim_snapshot` — one runtime snapshot.
- `signal_step_60` — 60 signal-network steps on the Ghost Lobby wiring.

Run: `cargo bench -p idaptik-core --bench core_benches -- --quick --noplot`

## Baseline (2026-12-14, local, `--quick`)

| Bench | Median |
|---|---|
| `sim_tick_idle_60` | 25.521 µs |
| `sim_snapshot` | 19.795 µs |
| `signal_step_60` | 11.124 µs |

Criterion intervals: tick [25.436, 25.864] µs, snapshot
[19.598, 19.844] µs, signal [10.922, 11.175] µs. Machine-dependent;
re-baseline on the machine that will judge regressions before
comparing across machines.

## Regression threshold

A median regression over 10% against the recorded baseline on the
same machine requires investigation and a note in the PR; over 25%
blocks merge unless the PR records why the cost is intended. No
vanity score: benches measure these three paths only.
