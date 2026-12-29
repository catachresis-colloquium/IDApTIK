<!-- SPDX-License-Identifier: CC-BY-SA-4.0 -->
# Blind fault set for the zigzag harness

Twenty deliberate faults in `crates/idaptik-core/src/scenario/`, kept as
patches so that one experiment can be repeated. **They are faults. Do not
apply one to any branch that ships.**

## What they are for

The zigzag harness (`crates/idaptik-core/tests/zigzag.rs`) checks
invariants that each aspect owns. Its rules were written by the same
author as the faults used to test them, so a count of faults caught said
little about faults nobody had thought of.

These twenty were written by a separate agent that was given this
repository with the harness, the Idris aspect model, `docs/` and `wiki/`
removed, and was told nothing about what the harness checks. Its brief is
quoted in full in zigzag-testing,
`docs/experiments/E3-blind-faults.adoc`, and was committed there before
any fault was written.

## What happened

Against the harness as it stands in PR #357, on the commit below:

- 16 of the 20 change some run; 4 change nothing the runs can see
  (B02, B07, B10, B13).
- Owned invariants flag 4 of those 16: B05, B06, B18, B19.
- 12 are missed: B01, B03, B04, B08, B09, B11, B12, B14, B15, B16, B17,
  B20.

The criterion set in advance was half. It was not met. The write-up
sorts the misses by kind: events that say the wrong thing, amounts
inside what a rule allows, state no aspect owns a rule over, a timer
that never fires, and a field dropped on serialisation (B20: the
round-trip check never goes through bytes).

## Using them

Each patch applies with `patch -p1` from the repository root, against
commit `058d03b`. The text above the first `---` line in each file is a
header that `patch` ignores. `FAULTS.tsv` is the author's own
description of each.

They are data for an experiment, not tests. Nothing in CI reads them.
A later change to the simulation may stop a patch applying; that is
expected, and the commit above is the one they were written against.

## Limits

- The author was told to work only inside its copy and reported that it
  did. That was not enforced.
- The author is a model of the same family as the one that wrote the
  harness rules. Three of the twenty closely resemble faults used
  earlier (B05, B06, B19).
- One-site faults only.

## A second set

`set-2/` holds twenty more (`C01` to `C20`), written the same way by a
second author who was also given the first set's list and told to choose
different sites. They were used to test whether the ownership inventory
(`docs/verification/zigzag-ownership.tsv`, PR #359) predicts which faults
the harness misses; the write-up is zigzag-testing,
`docs/experiments/E3-ownership-inventory.adoc`.

- 17 of the 20 change some run (not C06, C16, C17).
- Owned invariants flag 4 of those 17: C01, C03, C10, C12.
- 13 are missed.

Two of the misses and one of the catches point at something specific:

- **C01** lets the game advance while paused. It is flagged on the
  four-action sequences and on none of the seeded routes, because the
  rule that the clock stands still while paused is checked only on the
  sequences.
- Eight of the thirteen misses disturb the guard, the player or the
  support value, where the harness checks only that a number is finite
  or in range.
- **C10** (restore loses the agents' sessions) is caught at once by the
  in-memory round-trip.

## How blind the authors were: a correction

"Told nothing about what the harness checks" is true of what the authors
were given on purpose. It is not the whole truth about what they could
see. A later author reported that its context carried, without its
opening anything:

- the zigzag-testing repository's `CLAUDE.md`, which names the zigzag
  method and that repository's proof files; and
- a list of short titles from the session that ran the experiment, among
  them "Clamped-meter invariants", "Cooldown invariants", "Command rules
  F2 F3" and "Guard and player rules".

Neither describes a rule. The titles do name the areas the rules cover.
The authors of both sets here very probably had the titles that existed
when they wrote. So these faults were written without sight of the
rules' content, and not without a hint of their topics. Which way that
moves the counts above is not known. A set from an author with no shared
context, or from a person, would settle it.

## A third set

`set-3/` holds twenty more (`D01` to `D20`), written the same way by a
third author who was given the lists of both earlier sets and told to
choose different sites. They were written after six one-tick rules for
the player, the guard and a frozen clock had been frozen (PR #360), to
test those rules on faults their author had not seen. The write-up is
zigzag-testing, `docs/experiments/E3-body-rules.adoc`.

- 14 of the 20 change some run (not D06, D09, D11, D14, D15, D18).
- Owned invariants flag 3 of those 14: D03, D12, D20. None of the three
  is flagged by one of the six new rules.
- 11 are missed.

The criterion set in advance was two in five. It was not met. Over the
three sets the harness flags 11 of 47 faults that change some run, and
the share has not moved as rules were added. Six of this set's misses
send a wrong event while leaving the state right or nearly so.

The correction above applies to this author too: it was started from
the zigzag-testing directory, and the session titles in its context
included "Guard and player rules".

## A fourth set

`set-4/` holds twenty more (`E01` to `E20`), written against `f4fa44e`
by an author in a separate session whose checkout held none of the
harness, the Idris model or the documents, and who was given the lists
of the first three sets. They were used to test nine rules on events
(PR #425). The write-up is zigzag-testing,
`docs/experiments/E3-event-rules.adoc`.

- 12 of the 20 change some run (not E02, E04, E11, E12, E13, E14, E18,
  E20).
- Owned invariants flag 5 of those 12: E01, E03, E06, E07, E19. None of
  the five needs one of the nine new rules.
- 7 are missed.

The line set in advance was two in five, and it was met on the older
rules alone.

The patches are rebuilt. The author's message arrived with characters
altered, so each was made again by applying the one edit it showed to
clean source. The hunk positions and changed lines agree with what was
sent.

## A fifth set

`set-5/` holds thirty more (`F01` to `F30`), written against `ecd17c1`
by an author in a separate session whose checkout held none of the
harness, the Idris model or the documents. It was given the list of the
eighty earlier faults and told to choose different sites. The file names
in its `FAULTS.tsv` are relative to `crates/idaptik-core/src/scenario/`.

They were used to test something other than the rules: when a changed
build first differs from the unchanged one, does the owner of whatever
differs match the owner of the code that was changed? The write-up is
zigzag-testing, `docs/experiments/E3-triage.adoc`.

- 23 of the 30 change some run (not F01, F05, F09, F12, F17, F18, F19).
- The owner was named correctly for 18 of those 23. The line set in
  advance was two in three.
- Owned invariants stop 6 of the 23: F02, F03, F04, F15, F27, F28.

"Change some run" is wider here than for the sets above: it counts a
difference at any step, not only at the end.
