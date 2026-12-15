<!-- SPDX-License-Identifier: CC-BY-SA-4.0 -->
# Embassy + warehouse — Slice 2 package (#334)

`fixtures/missions/embassy-warehouse.idaptik-package.json` is the single
reconciled Slice 2 package for the mission in
`embassy-warehouse-mission.md` (PR #337 and #338 were reconciled into one
PR; the richer two-building geometry survived). Embassy basement two-phase
vault, shared ground storey across embassy/street/warehouse, embassy first
and second floors (upstairs key information — the garden path), warehouse
platforms/den (optional bonus), street/van exit, one guard, a lift per
building. Storey levels may repeat across buildings; spans still may not
overlap.

Run it with the existing package route (see `docs/how-to-play.md`):

    --package fixtures/missions/embassy-warehouse.idaptik-package.json

Slice 3 adds objective-room anchoring, the mechanical upstairs-key gate on
the vault door, a route-to-debrief test, derived wiring-panel proof and
hacker-complement groundwork. See `prototype-traceability.md`.

Honest limits: objective kinds are still the existing Note/Misdirect/Exit
vocabulary mapped onto papers/bonus/escape; second guard, asymmetric
radio knowledge, foam/jammer, 15-minute lockdown clock, infiltrator-seat
complement and bonus-risk semantics are later slices. No procedural
generation, no Elixir two-player dependency until Joshua enjoys
single-player.
