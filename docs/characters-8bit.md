# The player characters at 8-bit

Refs #334. Jonathan's call (15/12/2026): target 8-bit now, and make the
actual player characters the indicative upgrade — when Joshua opens the
game it should feel close to the finished product, not a thrown-together
test. The hacker and infiltrator already had painted pixel sprites
(walk/sneak/crouch/jump/type/sit, nearest-neighbour at `SPRITE_PX`, three
screen pixels per art pixel); this slice completes the trio and wires the
missing figure in.

## Hacker

Painted set: sit, type (4), walk (6), and now stand — `hacker_stand.png`
existed in assets but was never loaded, so every non-walking hacker pose
fell back to sitting. `Pose::Stand` now draws him standing (the van/rescue
seat needs it).

## Infiltrator

Painted set unchanged: stand, crouch, sneak (6), walk (6), jump (3),
type/interact (4). Distinct silhouette and palette from the hacker and
guard; hidden fades by alpha.

## Molter

A mole named after Voltaire; the core's hosted companion is Moletaire
(`crates/idaptik-core/src/companion/`, ADR-0014). He had no figure at all:
canonical state carried him, the scene never drew him. Now he is drawn
from an original code-drawn 28 x 18 pixel map (`sprites::MOLTER_IDLE`,
`molter_frame`): snout, whiskers, digging claws, cream belly, and a brass
collar with one teal frame-light. Frames: idle, walk (4), dig (4),
think/interact (4), nearest-neighbour at the shared sprite density.
`scene::sync_molter` places him from canonical state only — hidden on
floors hosting no mole, sunk and faded by depth underground, posed by
`MoleState`. He is not the robot vacuum (a separate prop) and must not be
developed as one.

Design note, Jonathan 15/12/2026 — **not yet canonical in repo lore**
(no Herbert Simon / bounded-rationality material was found in the repo):
Molter is a futuristic familiar with special internal governing logic,
locked within a Herbert Simon frame of bounded rationality that limits a
much larger potential and needs control; almost complete cognition, a
long-scale series plan. The collar's single lit frame-light is that idea
at 8-bit: bounded, visible, his. Canonical lore still needs writing —
name (Molter vs Moletaire), the frame's rules, and what rupturing it
would mean — before any mechanic claims it.

## Honest limits

- No screenshot/render proof is claimed here; CI tests pin Molter's
  palette, frame distinctness and pose coverage, and the existing
  frontend smoke tests cover scene spawn. A human playtest screenshot is
  still owed.
- The embassy/warehouse package (#338) does not yet host Molter; he
  appears on floors whose definition declares a mole host.
- 16-bit remains a later, optional re-cut at higher density; nothing
  here blocks it.
