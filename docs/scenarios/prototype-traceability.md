<!-- SPDX-License-Identifier: CC-BY-SA-4.0 -->
# Prototype traceability — HTML/JS explorations (#334)

Audit of `main` at `012c8aba` (15/12/2026). Exactly two HTML files and no
standalone JS/CSS/TS files exist in this repository. Nothing was deleted;
cleanup recommendations need Jonathan's approval.

| Prototype | Path / evidence | Last touched | Status | Recommendation |
|---|---|---|---|---|
| Startup-interface mockup | `docs/design/idaptik-landing-page.html` (54,203 bytes, inline JS) | Added 24/07/2026 `4b805e62`; entity fix 30/11/2026 `fbc4f349` | Current design reference; simulated status/online co-op/12–18 min contracts superseded | Keep; carry IA, premise, cutaway concept, accessibility, deterministic seed/replay ritual into Bevy with real loader status. Do not carry simulated values. |
| Launch/diagnostic flow | `docs/player-launch-flow.html` (6,627 bytes, no JS) | 05/11/2026 `25ac732b` (#219) | Current for local two-seat testing; superseded as mission entry by single-player-first (#336) | Keep as operator/diagnostic reference for later two-seat work. |
| Ghost Lobby HTML/JS toy (~2,500 lines) | Absent; ADR-0004 + `docs/scenarios/ghost-lobby.md` record the port | ADR accepted 11/07/2026 | Mechanics ported to Rust (Billy belief, misdirect, support envelope, debrief); scenario superseded by embassy mission | Do not re-import for correctness; drop in only as design reference if recovered. |
| Mistral Phase 1 JS prototypes | Absent; `docs/dev-notes/mistral-handover-triage-2026-08-10.md` | Triage 10/08/2026 | Wiring topologies/Relay House adopted via ADR-0012/0016; geometry/cast superseded; export question Q3 unanswered | Jonathan ruling: export HTML to `docs/prototypes/` or let triage stand. |
| Relay-room embassy wiring mockup | Not found anywhere in repo | Searched 15/12/2026 | Uncertain — may live in Jonathan's notes | If recovered, drop into `docs/design/` and cite; until then wiring proceeds from ADR-0012/0016. |
| Cold Relay / Borrowed Embassy | Contract names inside landing page only | 24/07/2026 | Uncertain flavour vs agreed contracts; Borrowed Embassy is thematic precursor only | Do not compose as missions without Jonathan confirming; rename/adopt explicitly. |
| Training Ground / Exchange House | Code comments + ADR-0004 pattern only | — | Pattern current (definition-as-data, snapshot/debrief exports); no prototype file | Keep pattern; no file to clean. |

## Uncertain — needs Jonathan's ruling

1. Relay-room mockup existence/location.
2. Mistral HTML export (Q3) and Moletaire third-seat (Q2).
3. Cold Relay/Borrowed Embassy/Quiet Switchboard/Dead Camera Society canon.
4. Moletaire identity: landing-page operative vs Molter mole familiar (#339)
   vs triage drone.
5. Landing-page Dual-switch and Remote-only role modes: future or dropped?

## This slice's prototype debts honoured

- Ghost Lobby belief/debrief mechanics reused through Rust authority.
- Objective-room anchoring replaces Ghost Lobby room-id literals, so the
  embassy package's papers/bonus/street objectives actually complete.
- Upstairs-key gate makes the garden path mechanical, not flavour.
- Hacker wiring panel is derived (`ready_to_play`), per ADR-0012, not
  re-authored content that would drift.
- Hacker complement groundwork emits existing commands after a human-paced
  delay (#336 character); infiltrator-seat policy remains a later slice.
