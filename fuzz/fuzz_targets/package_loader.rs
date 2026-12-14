//! Coverage-guided fuzzing of the package loader (#309, child of #296).
//!
//! Companion to the seeded harness in
//! `crates/idaptik-core/tests/package_loader_fuzz.rs`: same oracle
//! (totality — every input returns `Ok` or a typed `PackageError`, never a
//! panic), but libFuzzer drives the search with coverage feedback and a
//! corpus that grows from findings. Corpus seed:
//! `fuzz/corpus/package_loader/seed-two-storey.json` (the valid fixture).
//! Budget and triage: `docs/verification/fuzz-seeded-harness.md`.

#![no_main]

use idaptik_core::package::load_package;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    // The loader takes &str; lossy conversion is the same boundary a
    // file-reading caller crosses, and invalid UTF-8 must not be a panic
    // path either.
    let text = String::from_utf8_lossy(data);
    let _ = load_package(&text);
});
