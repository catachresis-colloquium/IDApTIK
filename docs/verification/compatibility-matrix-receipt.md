# Compatibility matrix receipt (#314, child of #296)

Generated from measured test output, not hand-asserted.
Date: 14/12/2026. Base: wave-3 stack top (#308).

## Package contract versions (#271)
Source: `SUPPORTED_CONTRACT_VERSIONS = ["1.0.0", CONTRACT_VERSION]`,
`CONTRACT_VERSION = "1.1.0"` in `crates/idaptik-core/src/package.rs`.
Test: `package::tests::contract_version_matrix` — run 14/12/2026:
`1 passed; 0 failed` (cargo test -p idaptik-core --lib
contract_version_matrix).

| Version | Result |
|---|---|
| 1.0.0 | loads |
| 1.1.0 | loads |
| 0.9.0 | refused (UnsupportedContract) |
| 1.2.0 | refused (UnsupportedContract) |
| 2.0.0 | refused (UnsupportedContract) |
| "" (empty) | refused (UnsupportedContract) |

## Net protocol matrix
| Lane | Version | Evidence |
|---|---|---|
| Legacy Phoenix relay | legacy-json-v1 (`LEGACY_PROTOCOL`, crates/idaptik-net/src/phoenix.rs), loopback-only | #211 Phase A gates, PR #300 |
| Private journal lane (Burble) | protocol "0.8", binary_format "msgpack-v1", tier "private-journal-v1", exact-match or fail-closed refusal | Burble audit 14/12/2026; Idris contract rung 1 PR #306, Rust golden fixtures 3/3 |
| Elixir/Burble conformance of Idris contract | NOT yet evidenced | gap recorded in PR #306 README; no duplicate Elixir implementation in IDApTIK |

Unknowns stated: no version-range negotiation exists (exact-match
only); recovered-journal/two-client recorded run still required
(#211, PR #307 harness). This receipt claims nothing beyond the
measured rows above.
