//! Seeded mutation fuzzing of envelope decode (#309, child of #296).
//!
//! Companion to `crates/idaptik-core/tests/package_loader_fuzz.rs`: the
//! same deterministic xorshift64* mutator, aimed at the relay envelope
//! (`encode_command` output with `seq` stripped, as the relay delivers it)
//! and at `decode_command`, the first parser untrusted wire bytes meet.
//! Ordinary test, existing gates, no new dependency. NOT coverage-guided
//! cargo-fuzz/libFuzzer; that remains the recorded #309 gap in
//! `docs/verification/fuzz-seeded-harness.md`.
//!
//! Budget: 4,000 mutants per run, fixed seed. Oracle is totality plus the
//! scheduling invariant: any mutant that decodes must carry the `at` it
//! claims (a decoded command with a guessed schedule would be a lockstep
//! divergence, not a parse success).

use idaptik_core::Command;
use idaptik_core::scenario::command::{Button, PivotTarget};
use idaptik_net::envelope::{decode_command, encode_command};

const CASES: u64 = 4_000;
const SEED: u64 = 0x3095_eed5_2026_1215;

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

fn corpus() -> Vec<String> {
    // One seed per command shape family: unit variant, struct variant with
    // enum fields, struct variant with a nested target.
    [
        Command::Jump,
        Command::SetButton {
            button: Button::Right,
            down: true,
        },
        Command::Pivot {
            target: PivotTarget::Bridge,
        },
        Command::ForceCrisis,
    ]
    .iter()
    .enumerate()
    .map(|(i, cmd)| {
        let mut wire = encode_command(cmd, i as u64 + 1, 30 + i as u64).expect("encode seed");
        // The relay strips `seq` before relaying; decode sees this shape.
        wire.as_object_mut().expect("object").remove("seq");
        wire.to_string()
    })
    .collect()
}

fn mutate(rng: &mut XorShift64Star, seed: &[u8]) -> Vec<u8> {
    let mut out = seed.to_vec();
    for _ in 0..=rng.below(6) {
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
                let len = 1 + rng.below(32.min(out.len() - start));
                let chunk: Vec<u8> = out[start..start + len].to_vec();
                let at = rng.below(out.len() + 1);
                for (j, b) in chunk.into_iter().enumerate() {
                    out.insert(at + j, b);
                }
            }
            _ => {
                let start = rng.below(out.len());
                let len = 1 + rng.below(32.min(out.len() - start));
                out.drain(start..start + len);
            }
        }
    }
    out
}

#[test]
fn corpus_seeds_decode_and_refusal_is_reachable() {
    for seed in corpus() {
        let value: serde_json::Value = serde_json::from_str(&seed).expect("seed parses");
        assert!(
            decode_command(&value).is_ok(),
            "corpus seed decodes: {seed}"
        );
    }
    // Negative controls: missing schedule and unknown command are refused,
    // never guessed.
    let no_at = serde_json::json!({"cmd": "Jump"});
    assert!(decode_command(&no_at).is_err(), "missing at refused");
    let bad_cmd = serde_json::json!({"cmd": "NoSuchCommand", "at": 1});
    assert!(decode_command(&bad_cmd).is_err(), "unknown cmd refused");
    let negative_at = serde_json::json!({"cmd": "Jump", "at": -1});
    assert!(decode_command(&negative_at).is_err(), "negative at refused");
}

#[test]
fn seeded_mutants_never_panic_envelope_decode() {
    let seeds = corpus();
    let mut rng = XorShift64Star(SEED);
    let mut decoded = 0u64;
    let mut refused = 0u64;
    for _ in 0..CASES {
        let seed = &seeds[rng.below(seeds.len())];
        let mutant = mutate(&mut rng, seed.as_bytes());
        let text = String::from_utf8_lossy(&mutant);
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
            refused += 1;
            continue;
        };
        match decode_command(&value) {
            Ok((at, _cmd)) => {
                // Scheduling invariant: the decoded `at` is the payload's
                // own unsigned `at`, never a default.
                assert_eq!(
                    Some(at),
                    value.get("at").and_then(serde_json::Value::as_u64),
                    "decoded at must be the payload at: {text}"
                );
                decoded += 1;
            }
            Err(_) => refused += 1,
        }
    }
    assert!(refused > 0, "mutants must sometimes be refused");
    assert!(
        decoded + refused == CASES,
        "every mutant produced a verdict"
    );
}
