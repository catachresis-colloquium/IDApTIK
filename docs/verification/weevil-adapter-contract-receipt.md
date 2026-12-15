# Weevil-adapter contract receipt (#328)

Cross-link: catachresis-colloquium/evil-weevil#22 (parent evil-weevil#20).
Recorded 2026-12-15 by the IDApTIK ultra-plan watchdog from source read-back
only. This receipt pins versions; it is not a build or test run.

## Pins observed

| Side | Pin | Source |
|---|---|---|
| IDApTIK main | `38ba2b0ea6b09ede6bf7597b32cc69f489ca17e2` | branch head at read time |
| evil-weevil main | `af4b49d1d8f0aaa33cc0ed607ae4592f3e56e0f4` | branch head at read time |
| Kernel ABI | 1.2 (`ABI_MAJOR = 1`, `ABI_MINOR = 2`) | `crates/idaptik-weevil/src/abi.rs` |
| ABI fingerprints | 1.0 structs `18276775`; 1.1 mind `1047490`; 1.2 model `69857` | `crates/idaptik-weevil/src/abi.rs` |
| Profile format | `idaptik-weevil-profile/1`, `PROFILE_VERSION_MAX = 1` | `crates/idaptik-weevil/src/profile.rs` |
| ADR basis | evil-weevil ADR-0014 (ABI 1.2, mind slice 2; CHANGELOG records it as Proposed); ADR-0013 for 1.1 mind | evil-weevil `CHANGELOG.adoc`; IDApTIK `abi.rs` comments |
| Adversarial adapter | `crates/idaptik-evil-weevil`, ADR-0017, sans-IO, `#![forbid(unsafe_code)]` | `crates/idaptik-evil-weevil/src/lib.rs` |
| Link seam | generated `ee.h`, never hand-edited; kernel archive via `EVIL_WEEVIL_LIB_DIR` / `EVIL_WEEVIL_ROOT` / sibling checkout; absent library fails, never silently skips | `crates/idaptik-weevil/build.rs`, `src/lib.rs` |

## What this does not establish

- No build, link, replay or test was run for this receipt; the recurring red
  `weevil-adapter` check on main is not claimed fixed.
- ADR-0014's status on the evil-weevil side is recorded as Proposed in its
  CHANGELOG at the pinned commit; acceptance there is evil-weevil's decision.
- #328 stays open until a recorded run (build/link/replay against the pinned
  evil-weevil commit) is attached as evidence.

Refs #328
