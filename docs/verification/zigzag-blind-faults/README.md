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
