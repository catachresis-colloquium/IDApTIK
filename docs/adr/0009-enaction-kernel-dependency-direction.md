# ADR-0009: Enaction kernel dependency direction

- Status: Accepted
- Date: 2026-07-27
- Relates to: ADR-0003 (engine-agnostic core), ADR-0007 (versioned UMS package
  boundary), `docs/ENGINE_EXTRACTION_NOTES.md`

## Context

Four repositories now hold pieces of one platform: IDApTIK, Chronicles of
Slavia, Universal Modding Studio, and the Enaction Engine. Until now the
relationships between them existed only as prose, in four documents that agreed
with each other and bound nothing.

`docs/architecture/esm-contract-and-repo-boundaries.md` §5 assigns kernel event
and state semantics to the Enaction Engine. `docs/ENGINE_EXTRACTION_NOTES.md`
records the interpolation layer as extraction provenance rather than a
dependency. Neither states the conditions under which IDApTIK would actually
link the kernel, so the absence of a dependency reads as an oversight rather
than a decision.

The estate has now settled a two-layer shape: the Enaction Engine is the
runtime kernel a shipped game links; Universal Modding Studio is the authoring
studio that emits packages. They are separate repositories because a released
game must build and run with neither UMS source nor UMS binaries present.

## Decision

IDApTIK is a **proving ground** for the Enaction kernel. The dependency
direction is one-way and conditional.

IDApTIK may take a build dependency on an `enaction-*` crate when that crate:

1. satisfies the Enaction determinism contract, including byte-identical
   canonical encoding across the targets IDApTIK ships;
2. ships conformance fixtures with expected outputs, which IDApTIK vendors with
   a recorded digest; and
3. has been extracted under the Enaction extraction trigger, not merely
   published.

IDApTIK never depends on `idaptik-ums` or on `slavia-core`, in any
configuration, including dev-dependencies and feature-gated paths. UMS consumes
`contracts/idaptik/v1/*.json` as **data**, by path; that
`ums_profiles::compile_idaptik()` takes an `--idaptik-root` argument rather than
a Cargo dependency is the architecture, not an implementation detail.

The Elixir session relay orders and relays envelopes. It never becomes semantic
authority: canonical ordering is carried in the event envelope and reduced by
the authoritative runtime.

IDApTIK publishes `idaptik/esm/v1` as a profile over the shared kernel. A
profile supplies propositions, actor roles and transition policy; it does not
redefine kernel field meaning.

The local half of this boundary is enforced by the `no-authoring-dependency`
invariant in `.machine_readable/contractiles/must/must.k9.ncl`, executed by
`scripts/must_check.sh` against this repository's own manifests. The probe
checks `idaptik-ums`, `ums-*`, and `slavia-*` package identities, including
renamed `package` declarations, dependency subtables, dev/build dependencies,
and target-specific declarations. Its rejection fixtures live in
`tests/must_check_test.sh`; the gate runs without a sibling repository present.
The cross-repository half lives in
[Universal Modding Studio’s architecture check](https://github.com/catachresis-colloquium/universal-modding-studio/blob/dd77789bca365ecf9d0bc01a5fe868b1d0f8d32a/scripts/check-architecture-boundaries.sh).

## Consequences

- The absence of an Enaction dependency becomes a recorded state with stated
  exit conditions, rather than an unexplained gap.
- Conditions 1–3 are currently unmet by every `enaction-*` crate, so no
  dependency is added by this ADR.
- Vendoring fixtures with digests means a kernel change that alters behaviour
  fails IDApTIK's build rather than drifting silently.
- Anyone tempted to convert `--idaptik-root` into a Cargo dependency to "clean
  up" the compiler must supersede this ADR first.

## Implementation evidence, 2026-11-30

The Enaction workspace built on Linux x86_64 with `cargo build --workspace
--locked` and Zig 0.16.0. Its `enaction-validate` binary is an external
consumer of the game's replay output. The game continues to build without a
UMS or Enaction Cargo dependency. The four-repository architecture check
passed with Chronicles of Slavia present.

Two paths exercised the ownership decisions in this ADR and [ADR-0007](0007-versioned-ums-package-boundary.md).

- **Authored package.** In UMS, `just roundtrip-idaptik /path/to/IDApTIK`
  compiled Ghost Lobby twice. The outputs were byte-identical. IDApTIK
  accepted the package, executed it, restored the snapshot and replayed it
  identically. The comparison recovered all eight authored fields, including
  nine taxonomy terms, two actors and two commands.
- **Weevil preview.** UMS invoked IDApTIK’s real `idaptik-weevil-replay`,
  linked to the game's pinned Evil Weevil kernel. With the engine’s
  `enaction-validate` and the game runner selected as documented in the
  [UMS recipe](https://github.com/catachresis-colloquium/universal-modding-studio/blob/dd77789bca365ecf9d0bc01a5fe868b1d0f8d32a/justfile),
  `just preview-weevil SCENARIO 200 7` produced identical replays and
  validator-accepted documents for `the-grudge`, `the-stalker`, and their
  respective `-control` scenarios. UMS owns the explain view, IDApTIK
  produces the replay, and Enaction owns the validator.

The runs used IDApTIK `0004144`, UMS `dd77789`, Enaction `d596a02` and
Evil Weevil `6c7864e`. They establish interoperability on that host.
Adopting a runtime crate still requires the three conditions above, including
cross-target byte determinism.
