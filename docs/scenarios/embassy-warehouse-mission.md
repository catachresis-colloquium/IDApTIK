<!-- SPDX-License-Identifier: CC-BY-SA-4.0 -->
# Embassy + warehouse mission

Status: **Slice 2 package as loadable content with a scripted completable
route in tests; not yet a proven playable level.** Reconciled 19/12/2026
against main `e133d5d`. `fixtures/missions/embassy-warehouse.json` pins
Jonathan's 15/12/2026 spec, and
`fixtures/missions/embassy-warehouse.idaptik-package.json` is the
hand-authored two-building package on existing verbs (embassy basement
vault, shared ground storey across embassy/street/warehouse, embassy
first/second floors, warehouse platforms, one guard, a lift per building),
loaded and replay-checked by
`crates/idaptik-core/tests/embassy_warehouse_package.rs`. That file also
now carries `upstairs_key_then_papers_then_street_extraction_with_debrief`:
the scripted route rides to the first floor, holds interact until a gate
unlocks (`Event::GateUnlocked` asserted), reaches the basement, takes the
papers (`has_note` asserted), leaves by the service exit, and
`Route::assert_got_out` asserts extraction with a successful debrief
(`Outcome::Extracted`). `hacker_complement_pivots_and_respects_the_gate`
and `wiring_panel_is_derived_for_the_package` cover the AI hacker pivot
(no fabricated door ask) and the derived van-deck wiring panel.
`vault_gate_refuses_before_upstairs_key_is_read` (PR #391, merged as main
`addc9a8`) is the gate-before-key negative control: going straight to the
basement without the upstairs key information, pressing at the gated vault
door with repeated hacker door-hold uplinks must not open it, release the
gate, or reach the papers. Two failable routes wait at the embassy-entrance
spawn. `waiting_exposed_at_the_entrance_ends_caught` (PR #398, merged as main
`22c576b`; corrected 24/12/2026) has the hacker keep the entrance camera
looped through Billy's arrival and asserts `CrisisBegan`, a run ended with
debrief `success=false`, `Outcome::Caught`, and the papers untaken.
`waiting_in_view_of_the_entrance_camera_ends_in_lockdown` leaves the camera
alone: it sweeps the spawn, and the run ends in `Outcome::Lockdown` before
Billy arrives. As first merged, the caught route omitted the hacker and so
failed on main, because that lockdown came first.

Not yet claimed: a green CI receipt for these routes (`test-ghost` was
among the nine failing gates on the PR #391 head, 30 checks = 19 success /
9 failure / 2 neutral, and among the nine failing gates on the PR #398
head, 30 checks = 19 success / 9 failure / 2 neutral, failures including
`test-ghost`, `bevy-frontend` and Pons, so the route tests are present and
asserting on main but not evidenced green in CI); foam/jammer/clock
mechanics; a second guard; or a playtest. Joshua is free entirely until
16/01/2027 (Jonathan's ruling 17/12/2026), so the playtest receipt in Sequencing
item 8 waits for Jonathan's decision after that date.

## Why this mission, why now

Joshua is fed up with the Billy test scenario and wants a level: buildings, a
character running through them, a mission that can be completed. Jonathan's
decision (15/12/2026): park procedural generation and new theory rungs
(#286/#287) until Joshua has played a hand-authored two-building mission.
Single-player first with a flippable, generally competent AI complement
(see #336); no Elixir two-player or secure remote play dependency
(#211 Phase B stays gated) until Joshua enjoys the single-player mission. Existing machinery is reused: Rust/Creusot core
(`crates/idaptik-core`), Bevy 0.20 frontend (`crates/idaptik-bevy`), Billy's
belief/perception model, hacker camera/door/light/power actions, lifts,
objectives/debrief. ("Perlite" has no match in this repo; the verified stack
terms are Rust + Creusot + Bevy. If Perlite names something elsewhere, it is
not in IDApTIK today.)

## Story brief (shown on entry)

A critical piece of archive information that could destabilise society has
been captured and locked in the embassy safe, under high security. The pair
are archive managers, not soldiers: retrieve the papers before they leak.
No guns. The warehouse next door has been rented by the group plotting to
take the same papers; they may move on the embassy during the mission.

## The two buildings (must not feel like two office blocks)

### Embassy — operational, public, formal
- Three levels: basement, ground, two up (lift serves all). Public milling
  in the front entrance; their panic/agitation when security reacts is a
  hazard, not decoration.
- The papers are in a **two-phase vault in the basement with no obvious
  entrance**. The garden path: security layout draws the infiltrator up the
  building; the key/information that reveals and opens the basement route
  (e.g. a maintenance/security-upgrade note) is upstairs. Replay knowledge
  alone must not trivialise it — the upstairs key step stays required.
- Ambience/dynamic sound: formal, hushed, marble-and-paper; alarms are
  institutional. Distinct from the warehouse in art, sound and guard drill.

### Warehouse — mafia den, flat, booby-trapped
- Flatter, wider; rails/platforms for jumping, hiding, tactical height.
- Heavily booby-trapped (an embassy would not be). Criminals already on
  alert for a bust: harder from the first second, but **no formal lockdown
  clock** — no police/helicopter end-state.
- Optional bonus objective: extra information. Taking it risks losing the
  embassy papers if caught. Tension is the point; it is never required.

## Roles — nobody completes it alone
- **Infiltrator** enters from one side. Embodied; archive kit (below).
- **Hacker** is embodied in a van on the other side (outside the warehouse).
  Mostly on the hacking panel: information, lights, cameras, doors/windows,
  security systems. Can leave the van and act on foot at lower skill —
  including rescuing the infiltrator. Sitting in the van is discoverable if
  suspicion rises. Ideal run: hacker never leaves the van; infiltrator
  escapes to the van.
- Either seat may be AI-autopiloted; one is the player character at start.
- **AI complement character**: generally competent, but human-paced —
  delayed reactions, occasional distraction, occasional recoverable
  mistakes. Never instant-expert (that would play the mission for Joshua)
  and never frustratingly incompetent (that would make the complement the
  obstacle). Its errors must be recoverable by the player and legible in
  the debrief; difficulty tunes delay/distraction/error rates, not
  omniscience.
- If the hacker is caught before doing what the mission needs from them, the
  mission can become impossible — a sealed failure, stated as such, not a
  soft-lock the player grinds against.

## Guard information — asymmetric, communicated, never telepathic
- A guard who sights the infiltrator and completes a radio call raises
  alertness/awareness for **every** guard; they actively search. A guard
  neutralised before radioing shares nothing.
- Direct contact also shares: a guard whose radio is jammed/disabled will
  go and inform others in person.
- Guards share **tactics and items they have witnessed** (e.g. jumping
  attack, room-filling foam) so later guards are ready for them. If the
  witness is neutralised first, later guards know nothing of it.
- Hacker effects (doors/lights/cameras moving on their own) can make guards
  infer a second operator outside — or, if done cleverly, be blamed on the
  warehouse group. Attribution is a designed state, not flavour text.

## Items
- **Foam filler — one use.** Normal archive emergency kit (stabilise a
  threatened/burning archive), carried out of habit. Expanding hardening,
  fireproof foam can stop a person or block a route — including blocking
  the infiltrator's own escape. One charge for this mission.
- **Radio jammer — 60 s on, cooldown, recoverable, cycles.** Brought
  specially. Placed/activated: guards who try to radio discover the failure
  after a delay (time for the infiltrator to act), then seek support in
  person. She can recover it; left in place it cycles on again after
  cooldown. Timing game, never a dead one-shot.

## Clocks and endings
- Embassy: target 5–10 minutes. **Once triggered, a hard 15-minute
  countdown with no extension**: progressive security rise ending in total
  lockdown (police, helicopters, sealed building) — escape impossible.
  The clock exists so nobody spends an hour in an unwinnable state.
- Warehouse: additional ~15 minutes available, target 5–10, no formal
  lockdown end-state; danger is immediate alertness and traps.
- Endings distinguish: papers extracted / caught with papers / caught
  without / lockdown / hacker-caught-sealed / bonus taken or declined.

## Relay-room mockup
Jonathan recalled an HTML mockup ("relay room") of the embassy wiring.
Searched 15/12/2026: no file by that name in this repo; the nearest artefact
is `docs/design/idaptik-landing-page.html` (contains "Cold Relay" /
"Borrowed Embassy" mission cards, not a wiring mockup). If the mockup lives
elsewhere, drop it in `docs/design/` and this section should cite it; the
wiring/signal-network design it sketched maps to ADR-0012 (signal network)
and ADR-0016 (electrical infrastructure) in the meantime. Not invented here.

## Sequencing (bounded slices, each PR-shaped)
0. Maintainer workflow patch / main green (evidence possible) — existing
   blocker, #309/#312/#315.
1. **This definition** (doc + machine-readable fixture) — no gameplay claim.
2. Hand-authored two-building package on existing verbs (spans per floor,
   street between, lift per building, single guard), single-player first,
   completable/failable with debrief. Embassy basement vault + upstairs key.
   Package: `fixtures/missions/embassy-warehouse.idaptik-package.json`;
   run notes in `embassy-warehouse-slice2.md`. State at 19/12/2026: package,
   scripted completable route with debrief, the gate-before-key negative
   control (PR #391, main `addc9a8`), and the failable-route assertion
   (PR #398, main `22c576b`) are in
   `crates/idaptik-core/tests/embassy_warehouse_package.rs` on main
   `e133d5d`. Still owed for this item is a green CI receipt for the
   routes; the failable route itself is merged, with no green claim.
3. Second guard + radio/contact knowledge sharing (delayed, last-known
   position, witnessed tactics/items), deterministic replay/snapshot.
4. Foam (one use) + jammer (60 s/cooldown/recoverable) items; hacker
   van exit/rescue; suspicion/blame attribution.
5. Embassy 15-minute hard clock + progressive lockdown; warehouse traps/
   platforms; public NPCs; distinct ambience/dynamic sound per building.
6. Networked package agreement (hash in hello) for loopback two-seat,
   only after single-player is fun.
7. Procedural variants via UMS only after the hand-authored mission is fun.
8. Joshua playtest receipt: completion/failure, stuck points, whether
   hacker actions mattered, guard communication legibility, tuning changes.

Acceptance for the mission as a whole: Joshua plays single-player
(infiltrator or hacker, AI complement in the other seat), completes or
fails a real mission in 5–10 minutes, reaches a debrief, and says whether
it feels like a level. Two-player follows only if he wants it.
