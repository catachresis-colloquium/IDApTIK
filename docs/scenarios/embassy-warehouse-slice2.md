<!-- SPDX-License-Identifier: CC-BY-SA-4.0 -->
# Embassy + warehouse — Slice 2 playable package (#334)

`fixtures/ums/embassy-warehouse.idaptik-package.json` is the first
hand-authored playable-shaped package for the mission in
`embassy-warehouse-mission.md`. It reuses the proven two-storey envelope
geometry (lift, cameras, doors, hide spots, Billy) with mission rooms:
embassy entrance/hall/lift lobby, upstairs archive office (vault key
note — the garden path), warehouse platform (optional bonus), van exit.

Run it with the existing package route (see `docs/how-to-play.md`):

    --package fixtures/ums/embassy-warehouse.idaptik-package.json

Honest limits: objective kinds are still the existing Note/Misdirect/Exit
vocabulary mapped onto key/bonus/escape; second guard, asymmetric radio
knowledge, foam/jammer, 15-minute lockdown clock and the single-player
flippable AI complement are later slices. No procedural generation, no
Elixir two-player dependency.
