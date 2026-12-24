# Zigzag aspect-owned invariants

Status: design-stage, proposed for review. This states in Idris 2 which
aspect owns which invariant in the zigzag harness, before the Rust harness
is claimed to conform. It does not prove conformance.

Grounded in `crates/idaptik-core/tests/zigzag.rs`. Before this model the
harness asserted one set of global range checks after every tick, so a
failure did not say whose invariant broke.

Model (`ZigzagAspects.idr`):

- `Obs`: the values the invariants read after a tick, and nothing else.
- `holds : Aspect -> Obs -> Bool`: the invariant each aspect owns.
- `brokenBy : Obs -> List Aspect`: the owners of whatever an observation
  breaks.

| Aspect | Invariant it owns |
|---|---|
| Security | alert within 0..100 |
| Network | bandwidth within 0..100 |
| Sim | player and Billy positions finite; clock finite and not negative |
| AI | support within 0..1; isolation not negative; phase never goes back |
| Persistence | snapshot, restore, snapshot again reproduces the state |
| UI | a run that has ended is in the Result phase |

Every row but Persistence is one of the harness's former global checks,
shared out. The Persistence row is new: the harness now round-trips the
live state on every tick.

The assignment is a proposal. The measured basis for it is in
zigzag-testing, `docs/experiments/E2-mined-footprints.adoc`; where that
measurement did not decide an owner, the choice here is a judgement and is
open to correction.

Conformance mechanism: shared fixtures, as for the Oracle echo model. The
model carries eight observations, one sound and one per broken invariant,
each with a `Refl` proof of who owns the breakage. The Rust test
`owned_invariants_match_the_idris_fixtures` carries the same eight rows.
The two tables are kept in step by hand; a runner that reads one fixture
file from both sides is a later rung.

Checked locally with Idris 2 0.8.0: the package builds with `--total`, the
escape scan reports no escapes, and a deliberately wrong owner in one
fixture is rejected by the type checker.

## Meter transitions

`alert` and `bandwidth` are clamped by the simulation every tick, so the
two range rows above cannot fail on a state the simulation produced. The
model also states how one tick may move each meter:

- `Tick`, `TickFacts`, `classify`: a tick is frozen, quiet, an uplink, or
  unclassified, from facts the harness can observe.
- `Trans`: the meters before and after the tick.
- `holdsT : Aspect -> Trans -> Bool`, `brokenByT`: Network owns how
  bandwidth moves, Security how alert and its recorded maximum move.

It carries 16 transition fixtures and 7 classification fixtures, each a
`Refl`. The Rust test `meter_transitions_match_the_idris_fixtures` carries
the same rows, kept in step by hand as above.

One rule was changed after it failed on healthy code: the recorded
maximum alert may trail the alert by one tick of decay, because the
simulation takes the maximum before a late rise in the same tick.

Checked locally with Idris 2 0.8.0: builds with `--total`, the escape scan
reports no escapes, and a wrong owner in a transition fixture is rejected.

## Cooldown timers

Each uplink kind's cooldown is a clamped countdown, so its rule is also
on a pair of states:

- `CdTrans`: one kind's timer before and after a tick, whether the clock
  moved, and whether an uplink of that kind was accepted.
- `cooldownMoves : CdTrans -> Bool`, `brokenByCd`: owned by Network.

It carries 14 fixtures, each a `Refl`. The Rust test
`cooldowns_match_the_idris_fixtures` carries the same rows.

Checked locally with Idris 2 0.8.0: builds with `--total`, the escape scan
reports no escapes, and a wrong owner in a cooldown fixture is rejected.

## What a command may do

Two exact rules relating a command or event to the state change across
its tick:

- `PauseTrans`, `pauseObeys`: the run is paused exactly when the last
  pause command said so, else as before. Owned by UI.
- `PhaseTrans`, `phaseObeys`: the tick's phase-change events chain from
  the phase before to the phase after, each link forward, with crisis
  announced once per entry. Owned by AI.

`brokenByCommand` names the owners. It carries 18 fixtures, each a `Refl`;
the Rust test `command_rules_match_the_idris_fixtures` carries the same
rows.

Checked locally with Idris 2 0.8.0: builds with `--total`, the escape scan
reports no escapes, and a wrong owner in a fixture is rejected.

## Bodies, and a frozen clock

`BodyTrans` and `brokenByBody` state six rules on one tick: nothing
changes while the clock stands still; a run that stays paused does not
advance; the player's feet are never below the floor and a grounded
player is on it and not falling; a closed door is not crossed, by the
player or the guard; the guard's state-change events chain from his mode
before to his mode after; and if his speed grew he is moving the way he
faces. Sim owns the player's body, AI the guard's, Persistence a
snapshot step that changed something, UI a paused tick that did.

It carries 17 fixtures, each a `Refl`; the Rust test
`body_rules_match_the_idris_fixtures` carries the same rows.

Checked locally with Idris 2 0.8.0: builds with `--total`, the escape scan
reports no escapes, and a wrong owner in a fixture is rejected.

## Events

The earlier rules read events to classify a tick. These hold the events
themselves to the commands the tick was given and to the state before
and after:

- `EventTrans`: one tick as the event rules read it.
- `startObeys`, `pausedAnswers`, `pauseChains`, `denialObeys`, `hopsObey`,
  `ledgerObeys`, `endObeys`, `alarmObeys`, `causeObeys`: nine rules.
- `brokenByEvents`: Security owns alarms; Network the uplink and the
  session; AI objectives and the crisis; Persistence the run's identity;
  UI the pause and the end. A tick that restarts the run is held only to
  the start rule.

It carries 39 fixtures, each a `Refl`. The Rust test
`event_rules_match_the_idris_fixtures` carries the same rows.

Checked locally with Idris 2 0.8.0: builds with `--total`, the escape
scan reports no escapes, and a wrong owner in an event fixture is
rejected.
