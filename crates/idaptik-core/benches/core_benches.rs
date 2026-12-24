// SPDX-License-Identifier: AGPL-3.0-or-later
//! Criterion benches for IDApTIK #311: sim tick, snapshot, signal step.
//! Baselines and regression threshold: docs/verification/benchmarks.md.

use criterion::{Criterion, criterion_group, criterion_main};
use idaptik_core::scenario::command::{Buttons, fold};
use idaptik_core::scenario::ghost_lobby::ghost_lobby;
use idaptik_core::scenario::signal::ghost_lobby_wiring::ghost_lobby_wiring;
use idaptik_core::scenario::signal::sim::{Readout, SignalSim};
use idaptik_core::scenario::{GhostLobbySim, RunConfig};
use std::hint::black_box;

fn sim() -> GhostLobbySim {
    GhostLobbySim::new(ghost_lobby(), RunConfig::standard(), 123456).expect("valid definition")
}

fn benches(c: &mut Criterion) {
    c.bench_function("sim_tick_idle_60", |b| {
        b.iter_batched(
            sim,
            |mut s| {
                let mut held = Buttons::default();
                let input = fold(&[], &mut held);
                for _ in 0..60 {
                    black_box(s.tick(&input));
                }
                s
            },
            criterion::BatchSize::SmallInput,
        )
    });
    c.bench_function("sim_snapshot", |b| {
        let s = sim();
        b.iter(|| black_box(s.snapshot()))
    });
    c.bench_function("signal_step_60", |b| {
        b.iter_batched(
            || SignalSim::new(ghost_lobby_wiring()).expect("valid wiring"),
            |mut s| {
                let readout = Readout::default();
                for _ in 0..60 {
                    black_box(s.step(&readout));
                }
                s
            },
            criterion::BatchSize::SmallInput,
        )
    });
}

criterion_group!(core, benches);
criterion_main!(core);
