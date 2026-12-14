# Accessibility / usability / privacy aspect declarations (#316, child of #296)

Census-format declarations, 14/12/2026. Each states evidence that
exists, evidence that does not, and the next action. No gate is
claimed that does not run.

## Accessibility
- Exists: reduced-motion support (`--reduced-motion`, held still in
  crates/idaptik-bevy/src/art.rs); keyboard + pointer activation
  routed to the same verbs, with activation tests
  (crates/idaptik-bevy/tests/button_activation.rs); TUI frontend as a
  text alternative to the Bevy frontend.
- Does not exist: screen-reader/ARIA evidence, colour-vision
  simulation evidence, contrast audit, remappable-keybinding
  evidence, accessibility CI gate.
- Next action: contrast + colour-vision audit of HUD palette;
  declare results here before claiming any accessibility gate.

## Usability
- Exists: lift use-key hint matrix (#289, PR #303: ride/call/on its
  way/no power), contextual hints in TUI and Bevy prompt caller;
  troubleshooting docs (docs/MULTIPLAYER-TROUBLESHOOTING.md).
- Does not exist: playtest/usability study evidence, onboarding
  completion metrics, usability CI gate.
- Next action: recorded two-client session (#211 receipt harness,
  PR #307) doubles as first usability evidence; log friction points.

## Privacy
- Exists: legacy lane loopback-only so guest identity cannot reach a
  remote endpoint (PR #300); private lane mutual TLS + scoped tickets
  (Burble); no analytics/telemetry exfiltration found in repo search
  14/12/2026 (in-game Telemetry channel is local event rendering);
  GSA projections redaction rule (no per-player secrets/history,
  GSA #125 stage 5, Burble contract metadatastician/burble#333).
- Does not exist: privacy notice/data-retention policy document,
  secret-scanning/push-protection verification via connector,
  privacy CI gate.
- Next action: maintainer confirms secret scanning + push protection
  in repo settings; write retention note when Burble management
  contract (#333) defines projection scope.
