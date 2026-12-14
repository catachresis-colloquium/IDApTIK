//! Coverage-guided fuzzing of envelope decode (#309, child of #296).
//!
//! Companion to the seeded harness in
//! `crates/idaptik-net/tests/envelope_decode_fuzz.rs`: same oracles
//! (totality, plus the scheduling invariant that a decoded command's `at`
//! is the payload's own unsigned `at`, never a guessed default), but
//! libFuzzer drives the search with coverage feedback. Corpus seeds in
//! `fuzz/corpus/envelope_decode/` are relay-shaped payloads (`seq`
//! stripped, as the relay delivers). Budget and triage:
//! `docs/verification/fuzz-seeded-harness.md`.

#![no_main]

use idaptik_net::envelope::decode_command;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let text = String::from_utf8_lossy(data);
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
        return;
    };
    if let Ok((at, _cmd)) = decode_command(&value) {
        // Scheduling invariant: a decoded command with a guessed schedule
        // would be a lockstep divergence, not a parse success.
        assert_eq!(
            Some(at),
            value.get("at").and_then(serde_json::Value::as_u64),
            "decoded at must be the payload at: {text}"
        );
    }
});
