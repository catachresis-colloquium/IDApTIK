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

Honest limits: objective kinds are still the existing Note/Misdirect/Exit
vocabulary mapped onto papers/bonus/escape; a proven completable/failable
route with debrief, mechanical upstairs-key gate, second guard, asymmetric
radio knowledge, foam/jammer, 15-minute lockdown clock and the
single-player flippable AI complement are later slices. No procedural
generation, no Elixir two-player dependency until Joshua enjoys
single-player.
