# ADR-0012: A signal network for re-wiring the building lives in `idaptik-core`

- Status: Proposed
- Date: 2026-10-12
- Relates to: ADR-0004 (deterministic event-sourced sim), ADR-0007 (UMS package
  boundary), `docs/level-design.md`, `docs/dev-notes/roadmap-2026-07.md` §D

## Context

The hacker's verbs today are *pick a node, it does its one thing*:
`netsim::Actuation` maps each node to a fixed effect (HoldDoor, LoopCamera,
CutPower …), and cutting a feed cascades along `deps`. That is a good model of
**reach** — who can get to what — and a thin model of **consequence**. Nothing
is conditional and nothing chains: a door cannot be made to open *when* a
terminal is compromised, a camera cannot be told to switch off *while* Billy is
in the hall.

## Decision

Add a signal network to `crates/idaptik-core/src/scenario/signal/` as a
deterministic, definition-as-data runtime, following the building runtime's
shape:

| Piece | Module | Contract |
|---|---|---|
| Definition + validator | `signal/mod.rs` | `SignalNetworkDef`, format `idaptik-signal/2`, `load_signal_network` (the UMS seam) |
| Runtime | `signal/sim.rs` | `SignalSim::apply(cmd, access)` / `step(readout)`; snapshot `idaptik-signal-snapshot/2` |
| Fixture | `signal/ghost_lobby_wiring.rs` + golden JSON | the Ghost Lobby floor's own devices, derived from `ghost_lobby()`, unwired |

### Series circuits only (revised 2026-10-14)

Every device has **one output and at most one input**, and a wire joins one
device's output to another's input. That allows series circuits — camera →
door → light — and nothing wider: no fan-in, no fan-out, no loops (refused by
the validator and at the panel), no inverted wires, no logic gates or relays.
The first cut of this ADR had multi-port devices, relays, inverted wires and
a wire budget; they were removed before any level used them, because the
explicit one-in/one-out rule is what a player can hold in their head.

| Kind | Output | Input |
|---|---|---|
| Door | a one-tick impulse as it starts opening or closing | held open while the signal is on |
| Light | a one-tick impulse as it goes on or off | a wired light is lit only while the signal is on; an unwired one is simply on |
| Vacuum | a one-tick impulse as it starts or ends its route | an off-to-on signal, however short, starts its route; it must finish before another off-to-on signal can start it again |
| Lift | a one-tick impulse as the car sets off and as it arrives | an off-to-on signal sends the car, empty, to its next stop; ignored while the car is under way |
| Camera | on for as long as anyone (infiltrator or Billy) is in view — never while its room or the floor is dark, or its feed looped or dead | none |
| Sensor | on for as long as anyone is in its room | none |

A device with an input **passes it on**: while a wire drives it, its output
carries that signal, so camera → door → door holds both doors open for as long
as the camera sees someone. Its own change impulses add to that (Billy
badging through a door that is in a chain). Signal ids equal grounded-network
node ids, so the two networks line up without a mapping table.

### Both seats wire alike

Who can touch a device is a property of the device network and the vantage
acting on it, never of the seat. The infiltrator touches a device by standing
in its room or at its door, or through a wiring console they sit at (whatever
that console's segment reaches); the hacker by reaching its node from where
they have pivoted. Two seats acting from the same vantage can do exactly the
same. A wire is laid or cut at its **receiving end**. There is no wire budget,
and the building's own wiring can be cut like any other.

The price follows the means, not the seat (`Via`, `SignalTuning`): work done
**by hand** at a device's panel costs time (1.5 s, the hands busy); work done
**remotely** from a deck or a wiring console costs bandwidth (10). An
infiltrator seated at a console works through it; on foot, by hand. These
are the baseline that skills will adjust.

Every door on a wired floor is a signal device: the network is derived from
the floor as played (`floor_wiring`), and the scenario validator's
`signal.doors` check refuses a wired floor with a door outside it.

### What the host owns

The world facts — a door open, a room lit, the vacuum running, someone in a
camera's frame or a sensor's room — reach the network each tick as a
`Readout` (the set of devices that are *on*). What the network decides comes
back as device input state (held doors, unlit rooms) and as a
`VacuumRouted` event the host turns into a route.

### Tick semantics (fixed, tested)

Outputs are read at the start of the tick, from the readout and from each
device's input as it stood last tick; inputs then take their new signal. A
signal crosses exactly one wire per tick. An impulse is on for the one tick in
which the host first reports the device's new state; the first tick of a run
reports no change.

## Hosted in Ghost Lobby

The scenario definition carries an optional `signal` network and the runtime
state an optional `signal` state; both are skipped in serde when absent, so the
canonical floor, its golden and every recorded replay are byte-identical.
`ghost_lobby_wired()` is the canonical floor with the fixture network attached.
`Command::Signal { op }` carries an index-addressed `SignalOp` (`Wire` or
`Cut`, so `Command` stays `Copy`) and is routed to whichever seat `op` names.
Each tick (`sim/signal.rs`, right after the timers) the sim reads the world
into a `Readout`, steps the network, and applies it: a held door stays open, a
dark room hides the infiltrator from cameras and Billy, and a trigger into the
vacuum routes it. Without a signal a door does whatever its routes and badges
make it do.

The Bevy frontend draws the network on a wiring console's schematic and wires
it with the mouse (`crates/idaptik-bevy/src/wiring.rs`; `C` overlay). Dropping
a wire onto a taken input, or dragging from a taken output, replaces the wire
that held it.

## Not decided here (next steps)

1. **Netplay.** burble's relay routes by `cmd` tag; its role table needs
   `Signal` (seat taken from `op.by`) before wiring works over the network.
2. **Jacking in.** An infiltrator at a terminal adds its segment as a hacker
   vantage — a netsim change, not a signal one.
3. **Nickel schema** (`config/signal-schema.ncl`) and `bad_*.ncl` fixtures for
   `just config-scenario-check`.
4. **TUI view** of ports and wires.
5. **Real wiring for real floors** — the fixture starts unwired; the
   Envelope floor's wiring is level design's to author.
6. **Skills** that adjust the by-hand and remote prices.

## Consequences

- Both seats gain conditional, chainable verbs, the same ones; what separates
  them is where they stand. Neither gains omniscience.
- The two networks stay distinct: `netsim` decides reach, `signal` decides
  consequence.
