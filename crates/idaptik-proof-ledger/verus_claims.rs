//! What the proof ledger's Verus rows claim, written as callers of the kernel.
//!
//! Not shipped. `scripts/verus_check.sh` compiles it beside a copy of
//! `crates/idaptik-kernel`, one function per claimed kernel function, named
//! after it (`trace::Trace::advance` is `trace_Trace_advance`).
//!
//! A function's own contract is what Verus checks its body against, so a
//! weaker contract makes a weaker proof and still passes. A caller sees only
//! the contract. Each one here takes every argument its row covers and needs
//! the whole result its row states, so it fails when the contract asks for
//! more, promises less, or belongs to another function of the same name.
#![allow(non_snake_case)]

use crate::contrast::{luminance, meets};
use crate::{Alert, Mulberry32, Trace};
use vstd::prelude::*;

verus! {

fn trace_Trace_new(threshold: u32) -> (t: Trace)
    ensures
        t.progress_model() == 0,
        t.threshold_model() == threshold,
{
    Trace::new(threshold)
}

fn trace_Trace_advance(t: &mut Trace, base: u32, hops: u32)
    ensures
        final(t).threshold_model() == old(t).threshold_model(),
        final(t).progress_model() <= old(t).threshold_model(),
        base > 0 && old(t).progress_model() < old(t).threshold_model()
            ==> final(t).progress_model() > old(t).progress_model(),
{
    t.advance(base, hops)
}

fn trace_Trace_traced(t: &Trace) -> (r: bool)
    ensures
        r == (t.progress_model() >= t.threshold_model()),
{
    t.traced()
}

fn trace_Trace_progress(t: &Trace) -> (r: u32)
    ensures
        r == t.progress_model(),
{
    t.progress()
}

fn trace_Trace_threshold(t: &Trace) -> (r: u32)
    ensures
        r == t.threshold_model(),
{
    t.threshold()
}

fn trace_Trace_eq(a: &Trace, b: &Trace) -> (r: bool)
    ensures
        r == (a.progress_model() == b.progress_model() && a.threshold_model() == b.threshold_model()),
{
    a == b
}

fn trace_Alert_eq(a: &Alert, b: &Alert) -> (r: bool)
    ensures
        r == (*a == *b),
{
    a == b
}

fn rng_Mulberry32_new(seed: u32) -> (r: Mulberry32)
    ensures
        r.state == seed,
{
    Mulberry32::new(seed)
}

// No postcondition: the row claims only that no state makes it panic.
fn rng_Mulberry32_next_u32(r: &mut Mulberry32) -> u32 {
    r.next_u32()
}

fn rng_Mulberry32_eq(a: &Mulberry32, b: &Mulberry32) -> (r: bool)
    ensures
        r == (a.state == b.state),
{
    a == b
}

fn contrast_luminance(r: u32, g: u32, b: u32) -> (l: u64)
    requires
        r <= 1_000_000,
        g <= 1_000_000,
        b <= 1_000_000,
    ensures
        l == 2126 * r + 7152 * g + 722 * b,
        l <= 10_000_000_000,
{
    luminance(r, g, b)
}

fn contrast_meets(a: u64, b: u64, num: u32, den: u32) -> (r: bool)
    requires
        a <= 10_000_000_000,
        b <= 10_000_000_000,
        0 < den <= 1_000_000,
        num <= 1_000_000,
    ensures
        a >= b ==> r == ((a + 500_000_000) * den >= (b + 500_000_000) * num),
        a < b ==> r == ((b + 500_000_000) * den >= (a + 500_000_000) * num),
{
    meets(a, b, num, den)
}

} // verus!
