<!--
SPDX-FileCopyrightText: 2026 IDApTIK contributors
SPDX-License-Identifier: CC-BY-SA-4.0
-->

# How to play — Ghost Lobby, split-screen

Two players, one keyboard and one mouse. The **infiltrator** goes in through
the roof of a small office; the **hacker** sits in a van across the street
and works the building's systems. A night guard, **Billy**, turns up for a
snack partway through. Get the contact note off the kitchen fridge and get
out — ideally while Billy is convinced you came for something else.

This page is for players. The model behind it is in
[`scenarios/ghost-lobby.md`](scenarios/ghost-lobby.md); the floor's layout
and wiring are in [`level-design.md`](level-design.md).

## The screen

By default the screen is split: the infiltrator's floor on one side, the van
on the other. **The keyboard is the infiltrator's; the mouse is the hacker's.**

`B` cycles **both → floor only → van only**. With the van alone on screen the
keyboard belongs to the hacker too (the infiltrator lets go of everything
they were holding).

## Infiltrator

| Key | Does |
|---|---|
| `A` / `D` (or arrows) | move |
| `Shift` | sprint — fast, loud, and it looks urgent |
| `W` / `Space` / `↑` | jump |
| `S` / `↓` | crouch; crouched and still at a hiding spot, you are hidden |
| `E` | interact — tap or **hold**, depending on the thing |
| `Q` | throw the USB |
| `Esc` | stand up from a computer |

Things you hold `E` for: picking the front door's lock, peeling the note off
the fridge, searching for the laundry chute, lifting the note back off Billy.
Let go and the progress drains away, slowly.

## Hacker

The hacker starts **cold**: from the van, nothing in the building answers.
First get onto the building's network:

| Key | Does |
|---|---|
| `P` | pivot onto the building's maintenance bridge |
| `Shift+P` | pivot onto the ISP's operations host |
| `G` | the grid's jump host (only once you are through the ISP) |
| `X` | back out one hop |

Then the four **quick actions**, each aimed by where the infiltrator is:

| Key | Action | Aimed at | Costs |
|---|---|---|---|
| `1` | loop a camera | the camera in the infiltrator's room | 18 bandwidth |
| `2` | hold a door open | the door nearest the infiltrator | 17 |
| `3` | run the vacuum | the robot vacuum | 25 |
| `4` | cut the lights | the infiltrator's room | 15 |

Bandwidth refills on its own, faster while the infiltrator is somewhere the
van can support well. Each action also has a short cooldown.

### The deck

`H` opens the van's **deck**: a schematic of every device the hacker can
reach. Click a device to see what it is, what it does, and what it costs;
the card's button does it.

| Key | Does |
|---|---|
| click | select a device |
| `C` | show / hide the **wiring** |
| `F` | tap the selected camera's live feed (again to close) |
| `H` / `Esc` | close the deck |

A **tapped feed** shows the camera's view — everyone in it, as it is right
now — in a window on the deck. It drains 9 bandwidth a second, more than you
regain, so it is a look, not a babysitter. A dark room shows dark; a camera
without power shows no signal.

Devices with a faint double frame and **HIDDEN** are ones the infiltrator
cannot see or touch: the building's hidden sensors. Only the network reaches
them.

## The wiring

Every door, light, camera, sensor and the vacuum is a device with **one
input and one output**. Drag from one device's output to another's input to
lay a wire; right-click a wire to cut it. Laying a wire onto an input
that already has one replaces it.

- **Grey** wires came with the building. Coloured ones are yours. Either kind
  can be cut.
- Hover a device to see what it does and what it is wired to.
- A **door** stands open while its input is on. Opening or closing sends a
  blip out of its output.
- A **light** flips (on → off, off → on) each time its input comes on. Cut its
  wire and it stays as it is.
- A **camera** or **sensor** sends a steady signal while it sees someone. A
  camera in a dark room sees nothing.
- The **vacuum** starts its run when its input comes on, and needs a fresh
  signal for the next one.
- A device passes its input straight on, so wires chain: sensor → door →
  light opens the door and flips the light.

Wiring costs by **how you reach it**, not who you are: over the network it
costs bandwidth (10); by hand, at the device, it costs time (the infiltrator
is busy for a second and a half). On foot, the infiltrator can rewire the
devices in the room they are standing in and the door beside them — never a
hidden one. Sat at the office PC, they reach whatever the PC reaches, over
the network, the same as the hacker would.

### What the building does on its own

- The **kitchen starts dark**. The front door is wired to the kitchen light:
  opening it flips the light on, closing it flips it off.
- A hidden **exit sensor** holds the service door open for anyone standing at
  it.
- There are hidden presence sensors in the hall and office, wired to nothing
  — yet.

## The floor and the ways through

From the roof, two ways in:

- **The rope**, down the front of the building to the street, then the
  **front door**. It is locked: hold `E` to pick it (four seconds, a little
  noise), or have the hacker open it. Picking unlocks it without opening it,
  so the kitchen stays dark; opening it lights the kitchen up.
- **The hatch** over the laundry, at the far end: quiet to reach, but the
  drop is heard.

Two ways out:

- **The service exit**, past the last door at the far end.
- **The laundry chute** — but it is hidden. Search the laundry (hold `E` in
  the right spot) to find it, or let the vacuum run into it.

Outside — roof, rope, street — no camera sees you and Billy cannot reach you.
His clock starts once you are inside.

## Lifts

Some buildings have more than one storey, joined by a **lift**. Its landing
doors stand open where the car is waiting.

- Stand at the landing doors and tap `E`. If the car is here you get in and
  it takes you to the next storey; if not, `E` calls it, and a second `E`
  once it has arrived gets you in.
- Nobody sees you in the car, and you see nobody: it is a closed box.
- The car **chimes** when it arrives. Anyone near the landing hears it.
- Billy uses the lift too, when what he is after is on another floor.
- From the van the lift is a device like any other: **SEND CAR** on the deck
  sends it on, empty, and it can be wired — a sensor wired to the lift sends
  the car whenever someone walks in.

Play the two-storey building with:

```bash
cargo run -p idaptik-bevy -- --package fixtures/ums/two-storey.idaptik-package.json
```

## Billy

Billy does not know what you came for. He **reads your behaviour**: what he
sees you sprinting at, carrying or reaching for, he decides is the point.
Once he decides, he goes to secure it, then calls his boss.

- He is blocked by closed doors like anyone — then he badges through.
- Hide (crouch, still, at a hiding spot) and he walks past.
- If he takes the note, you can lift it back off him: in the dark, from
  close, hold `E`.
- On the easier difficulties the van can bail you out of one grab, if it has
  the support and the bandwidth.

## Winning

Getting out is a win. Getting out **well** is:

- with the **note**;
- with Billy **believing it was the USB** — the shiny decoy in the office.
  Let him see you go for it, or throw it where he will find it;
- with no camera flags, no boss called, and the van never losing you.

The debrief grades the run.

## Session keys

| Key | Does |
|---|---|
| `Tab` | pause |
| `R` | restart — everything back as it was at launch |
| `N` | the network view |
| `Esc` | quit (or step out of a screen) |
