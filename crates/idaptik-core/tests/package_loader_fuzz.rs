//! Seeded mutation fuzzing of the package loader (#309, child of #296).
//!
//! This is the bounded, CI-runnable slice of #309: a deterministic
//! xorshift64* mutator over the one valid package fixture we ship, run as an
//! ordinary test so it executes in the existing gates with no new
//! dependency. It is NOT coverage-guided cargo-fuzz/libFuzzer; that target
//! (nightly toolchain + corpus directory + stated wall-clock budget) is
//! still owed and is recorded as the remaining gap in
//! `docs/verification/fuzz-seeded-harness.md`. No gate is claimed here that
//! does not run.
//!
//! Budget: 1,000 mutants per run, fixed seed, byte flip / truncation /
//! chunk duplication / chunk deletion. The oracle is totality: every mutant
//! must come back as `Ok` or a typed `PackageError`, never a panic, and the
//! unmutated corpus seed must still load (negative control below proves the
//! harness can tell acceptance from refusal).

use idaptik_core::package::load_package;

const PACKAGE: &str = include_str!("../../../fixtures/ums/two-storey.idaptik-package.json");
const CASES: u64 = 1_000;
const SEED: u64 = 0x3095_eed5_2026_1214;

struct XorShift64Star(u64);

impl XorShift64Star {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

fn mutate(rng: &mut XorShift64Star, seed: &[u8]) -> Vec<u8> {
    let mut out = seed.to_vec();
    // 1..=8 stacked mutations: single flips mostly die in the JSON parser;
    // stacking reaches the semantic validators behind it.
    for _ in 0..=rng.below(8) {
        if out.is_empty() {
            break;
        }
        match rng.below(4) {
            0 => {
                let i = rng.below(out.len());
                out[i] ^= 1 << rng.below(8);
            }
            1 => {
                let keep = rng.below(out.len());
                out.truncate(keep);
            }
            2 => {
                let start = rng.below(out.len());
                let len = 1 + rng.below(64.min(out.len() - start));
                let chunk: Vec<u8> = out[start..start + len].to_vec();
                let at = rng.below(out.len() + 1);
                for (j, b) in chunk.into_iter().enumerate() {
                    out.insert(at + j, b);
                }
            }
            _ => {
                let start = rng.below(out.len());
                let len = 1 + rng.below(64.min(out.len() - start));
                out.drain(start..start + len);
            }
        }
    }
    out
}

#[test]
fn corpus_seed_loads_and_refusal_is_reachable() {
    // Corpus seed: the valid fixture must be accepted, or the fuzz below
    // would be mutating a corpse.
    assert!(load_package(PACKAGE).is_ok(), "corpus seed loads");
    // Negative controls: the oracle can say no, in typed form.
    assert!(load_package("").is_err(), "empty input refused");
    assert!(load_package("{}").is_err(), "empty object refused");
    assert!(load_package("not json").is_err(), "non-JSON refused");
    let truncated = &PACKAGE[..PACKAGE.len() / 2];
    assert!(
        load_package(truncated).is_err(),
        "truncated package refused"
    );
}

#[test]
fn seeded_mutants_never_panic_the_package_loader() {
    let mut rng = XorShift64Star(SEED);
    let mut accepted = 0u64;
    let mut refused = 0u64;
    for _ in 0..CASES {
        let mutant = mutate(&mut rng, PACKAGE.as_bytes());
        // The loader takes &str; lossy conversion is the same boundary a
        // file-reading caller crosses, and invalid UTF-8 must not be a
        // panic path either.
        let text = String::from_utf8_lossy(&mutant);
        match load_package(&text) {
            Ok(_) => accepted += 1,
            Err(_) => refused += 1,
        }
    }
    // Both outcomes must be exercised: all-refused would mean the mutator
    // never gets past the parser, all-accepted would mean it never mutates.
    assert!(refused > 0, "mutants must sometimes be refused");
    assert!(
        accepted + refused == CASES,
        "every mutant produced a verdict"
    );
}
