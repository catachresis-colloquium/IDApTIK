# IDApTIK Ultra Plan — Event Chain

**Date:** 14/12/2026 (Wave 2 review) · **Repository:** `catachresis-colloquium/IDApTIK`
**Method:** event-chain — one active implementation chain at a time; each event
has an entry condition, evidence of completion, a blocker, and the decision
needed before the next event fires. No merge, close, ruleset change or public
launch without Jonathan's explicit approval for the exact action. Low-volume
GitHub work; stop on HTTP 429. No test weakening.

## Kenneth's copy of the chain

![IDApTIK Ultra Plan — Event Chain (14/12/2026): tranche zero merged, Gate 1 maintainer application, Idris 2 and game/multiplayer chains, and the #296 Advanced Testing Framework epic in tranches, with Kenneth the singing dog, hand-up waypoint markers, oak and brook](assets/idaptik-ultra-plan-kenneth.svg)

*Kenneth's copy — paw on the chain, hand up at each waypoint. Singing, not
rushing. The picture is the warm flourish (singing dog, oak, brook); the
tables below are the evidence. Where the picture's shorthand and the text
differ — notably #287/#297 and #211/#300, which moved after the picture was
drawn — the text governs. Hand up means: here is the evidence and the
blocker, and I wait for Jonathan's word before the next event fires.*

## Wave 2 current state — 14/12/2026

Jonathan authorised merging the Wave 1 work. Authorisation is not a gate
pass: **none of the three Wave 1 pull requests merged**, because each is
still blocked, and no bypass was used. Verified by direct read on
14/12/2026 (sequential, low-volume):

| Item | State | Checks | Reviews | Verdict |
|---|---|---|---|---|
| [Game-Server-Admin PR #145](https://github.com/catachresis-colloquium/Game-Server-Admin/pull/145) — #125 stages 1–3 | Open, `mergeable_state: blocked`, head `feat/125-burble-relay-fixture-stages-1-3` | 27 success, 1 skipped, 0 failed | 0 | **Green but blocked** — review gate, not code |
| [IDApTIK PR #300](https://github.com/catachresis-colloquium/IDApTIK/pull/300) — #211 Phase A loopback gates | Open, `mergeable_state: blocked`, head `fix/211-test-relay-loopback-gates` | 18 success, 2 neutral, **10 failed** | 0 | **Red and blocked** — do not merge |
| [standards PR #1812](https://github.com/metadatastician/standards/pull/1812) — Mathesis-informed zigzag §5 | Open, `mergeable_state: blocked`, head `docs/zigzag-mathesis-receipts` | 83 success, 15 skipped, 0 failed | 0 | **Green but blocked** — review gate, not code |
| [IDApTIK PR #297](https://github.com/catachresis-colloquium/IDApTIK/pull/297) — #287 Oracle rung 1 | **Merged** 14/12/2026 | — | — | On track; #287 issue itself remains open for later rungs |

The 10 failures on PR #300 are: Creusot verdict, Creusot proofs,
`weevil-adapter`, `bevy-frontend`, `supply-chain (cargo-deny)`, `fmt`,
`fixtures-and-must`, `vendor-parity`, `test-ghost`, and Creusot proof.
Whether each is pre-existing on `main` or introduced by the branch must be
shown check-by-check before any merge decision; a red gate is not waived
because it looks familiar, and no test is weakened to make it pass.

### On track / off track against this plan

| Chain | Evidence | Verdict |
|---|---|---|
| Tranche zero | Docs/BerryWiki/proven-census work merged; but issues #270, #271 and #272 are **still open**, so their contract-ladder/identity work is not closed out | **Partly on track** — merged ≠ issue closed |
| Gate 1 (maintainer application) | Workflow patches, wiki publication and settings sweep still unverified/applied by signed-in route only | **Off track / waiting** — blocks downstream gates |
| Chain 1 — #287 Oracle | PR #297 merged (rung 1); issue #287 open | **On track** |
| Chain 1 — #286 protocol contract | Issue #286 open, parked; inventory not yet evidenced; Elixir side in `metadatastician/burble` | **Waiting, as planned** — after #211 0.8 shape |
| Chain 2 — #289 lifts | Issue #289 open; power/chime/prompt decision still Jonathan/Joshua's | **Waiting on decision** |
| Chain 2 — #211 Burble multiplayer | Issue #211 open (text last updated 31/10/2026 — stale); Phase A is in PR #300, **not merged**, red + zero reviews; recorded two-client secure run and recovered-journal handling still outstanding | **Off track** until PR #300 is green, reviewed and merged |
| #296 Advanced Testing Framework | Issue #296 open, not yet split into child issues with pass criteria | **Not started, as planned** — split first |
| Game-Server-Admin #125 | Issue open; stages 1–3 in green-but-blocked PR #145; live read-only adapter still needs Burble's management contract | **Blocked** on review, then on Burble |
| Burble contract | [Burble #254](https://github.com/metadatastician/burble/issues/254) open but stale (last updated 01/11/2026); no open Burble PR provides a read-only management contract — the only open Burble PRs are Dependabot bumps (#327–#332) | **Absent** — the contract issue needs naming/refreshing, not assuming |
| standards zigzag | PR #1812 green but blocked, zero reviews; not yet in IDApTIK | **Blocked** on review |

Open IDApTIK issues at this review: #211, #270, #271, #272, #286, #287,
#289, #296. The only open IDApTIK pull request is #300; the only open
Game-Server-Admin pull request is #145.

**Next events, in order:** (1) a human review on PR #145 and PR #1812 —
green work should not sit for want of a reviewer, and the author cannot
supply that review; (2) diagnose PR #300's 10 failures against `main`,
fix what is ours, evidence what is pre-existing, then review; (3) name or
refresh the Burble read-only management-contract issue (successor to the
stale #254 text) so GSA #125 and IDApTIK #211 have a real dependency to
point at; (4) only then resume Gate 1 and the chains below. Kenneth's
hand is up at exactly this waypoint.

## The diagram

```mermaid
flowchart TD
    subgraph DONE["✅ Tranche zero — merged 14/12/2026"]
        A["#290 docs cleanup<br/>Crusoe→Creusot, npm removed"]
        B["#294 BerryWiki + encyclopedia<br/>in-repo wiki/ + README routes"]
        C["#295 proven census<br/>.proven.toml + taxonomy doc"]
        D["#291 · #292 · #293 merged<br/>but #270 · #271 · #272<br/>issues still OPEN"]
    end

    subgraph GATE["🚧 Gate 1 — maintainer-only application"]
        E["Workflow patches saved, 403-blocked<br/>timeouts · proven caller · BerryWiki check"]
        F["Enable + publish GitHub Wiki<br/>signed-in route, after #294"]
        G["Settings sweep<br/>Discussions · secret scanning<br/>push protection · required checks"]
    end

    subgraph CHAIN1["🔗 Chain 1 — Idris 2 models"]
        H["#287 Oracle echo rung 1<br/>PR #297 MERGED 14/12/2026<br/>issue #287 still open"]
        H1{"Rung 2 scoped?<br/>model-only until<br/>implementation lands"}
        I["#286 Rust/Elixir protocol contract<br/>inventory first: legacy-json-v1<br/>Phoenix Channels, Elixir in burble"]
        I1["Shared fixtures / contract tests<br/>both sides evidenced"]
    end

    subgraph CHAIN2["🎮 Chain 2 — game + multiplayer"]
        J["#289 lifts<br/>power · chime · prompt<br/>maintainer decision"]
        K["#211 Burble multiplayer<br/>Phase A in PR #300: RED 10, 0 reviews<br/>NOT merged · 0.8 consumer remains"]
    end

    subgraph EPIC["🏔️ #296 Advanced Testing Framework — epic, split first"]
        L["Split into child issues<br/>pass criteria defined"]
        M["Tranche 1: fuzz · mutation<br/>benches · coverage-collect"]
        N["Tranche 2: Justfile · Guix<br/>container · headers · Hypatia"]
        O["Tranche 3: Creusot everywhere<br/>Idris ABIs · Zig FFIs · Mathesis"]
        P["Last, gated: Tauri→Gossamer<br/>only when linear safety proven"]
    end

    A --> E
    B --> F
    C --> E
    E --> G
    D --> K
    H --> H1
    H1 -- "yes" --> I
    H1 -- "no" --> H
    K -. "0.8 versioning feeds" .-> I
    I --> I1
    J --> K
    G --> L
    L --> M --> N --> O --> P
    M -. "closes #295 census gaps" .-> C

    subgraph WAVE2["🌊 Wave 2 — authorised, none merged, no bypass"]
        Q["GSA PR #145 green 27/1<br/>blocked · 0 reviews"]
        R["IDApTIK PR #300 red 10<br/>blocked · 0 reviews"]
        S["standards PR #1812 green 83/15<br/>blocked · 0 reviews"]
        T["Burble #254 stale<br/>read-only management<br/>contract ABSENT"]
    end

    Q -. "needs review, then" .-> T
    R -. "diagnose red, then review" .-> K
    T -. "blocks GSA #125 + #211" .-> K

    classDef done fill:#1a7f37,color:#fff,stroke:#14532d
    classDef gate fill:#bf8700,color:#fff,stroke:#7a5a00
    classDef chain fill:#0969da,color:#fff,stroke:#0a3069
    classDef epic fill:#8250df,color:#fff,stroke:#4c1d95
    class A,B,C,D done
    class E,F,G gate
    class H,H1,I,I1,J,K chain
    class L,M,N,O,P epic
    class Q,R,S,T gate
```

## Why #287 before #286 — the evidence

The diagram on [#286](https://github.com/catachresis-colloquium/IDApTIK/issues/286)
(drawn by the whatproblem-ai bot) makes the protocol contract look like the
easier job: one Idris 2 contract, versioning, invariants, a conformance
mechanism, two implementations. The repository says otherwise:

- **The Elixir half is not in this repository.** `AGENTS.md`: "this repository
  contains no Elixir at all"; the session layer is Bandit + Phoenix Channels in
  `metadatastician/burble`, consumed as a pinned Cargo git dependency. So #286
  conformance is a **cross-repository** mechanism, not a local check.
- **The protocol is mid-flight.** README: clients negotiate `legacy-json-v1`
  and require the relay to confirm protocol, game and role; #211 still has the
  Burble 0.8 session-consumer versioning outstanding. Contracting a protocol
  before its 0.8 shape settles risks modelling the legacy shape.
- **#287 rung 1 already exists.** [PR #297](https://github.com/catachresis-colloquium/IDApTIK/pull/297)
  carries the Oracle reservoir lifecycle model; it has since merged (PR #297, 14/12/2026);
  issue #287 remains open for later rungs.
- **#287 has no implementation to conform to yet** (no Oracle/ESN code in the
  repo), so its rung 1 is honestly model-only; #286's acceptance criteria
  demand evidenced conformance on **both** sides, which is the expensive part.

**Sequence:** finish #287 rung 1 (typecheck gate) → #286 inventory slice
(message catalogue from `legacy-json-v1` + Burble channel, drift-bug history) →
#211 0.8 shape settles → #286 contract + shared fixtures. The #286 inventory
can start any time; the contract should not.

## Event chain

### Gate 1 — maintainer application (blocks everything downstream)

| Event | Entry condition | Evidence of done | Blocker | Decision needed |
|---|---|---|---|---|
| Apply workflow timeouts patch | Saved patch `~/workspace/idaptik-cleanup/workflow-timeouts.patch` | 4 workflows carry `timeout-minutes` on main | Connector 403 on `.github/workflows/*` | Jonathan applies signed-in, or grants workflow permission |
| Apply proven caller patch | Saved patch `~/workspace/idaptik-proven/proven-workflow.patch`, pin `9009d1db` | `proven / verdict` check runs on PRs | Same 403 | Same |
| BerryWiki check workflow | #294 merged | Wiki strict check in CI | Same 403 | Same |
| Publish GitHub Wiki | #294 merged, `has_wiki: true` in settings mirror | Pages live at `/wiki`, sidebar renders | Signed-in browser route | Jonathan approves publish |
| Settings sweep | Proven caller live | Discussions on; secret scanning + push protection confirmed; `proven / verdict` + CI/CodeQL required on main | Rulesets unverified via connector | Jonathan approves exact settings; no admin-bypass weakening |

### Chain 1 — Idris 2 models

| Event | Entry condition | Evidence of done | Blocker | Decision needed |
|---|---|---|---|---|
| #287 rung 1 typecheck | PR #297 merged 14/12/2026 | Model on main; issue #287 still open | Later rungs unscoped | Scope rung 2 (model-only) |
| #287 rung 2 | Rung 1 merged | Actor mini-model composition + trace conformance design | No Oracle implementation exists | Scope: model-only until implementation lands |
| #286 inventory | Any time | Message catalogue, transport + serialisation named, drift history recorded | Elixir side in `metadatastician/burble` | Unpark #286 |
| #286 contract | #211 0.8 shape settled | Idris 2 contract + versioning/invariants stated | Protocol still `legacy-json-v1` | Conformance mechanism choice |
| #286 conformance | Contract merged | Shared fixtures pass in Rust and Elixir CI | Cross-repo wiring | Burble-side PR approval |

### Chain 2 — game and multiplayer

| Event | Entry condition | Evidence of done | Blocker | Decision needed |
|---|---|---|---|---|
| #289 lifts decision | Proposal read | Power rule, arrival chime, use-key prompt accepted/changed/declined | Maintainer decision; frontend caller for `lift_hint()` undecided | Jonathan/Joshua decide the three questions on the issue |
| #289 implementation | Decision made | Patch applied with its 3 tests executed + Billy-rides-car test | Tests in proposal never executed | Frontend prompt in same change or later |
| #211 Phase A | PR #300 open | Loopback bind / fail-closed gates on branch `fix/211-test-relay-loopback-gates` | **10 failed checks, 0 reviews, blocked — not merged** | Diagnose red vs main; human review; no bypass |
| #211 Burble 0.8 | Phase A merged first | Secure hosting + versioned 0.8 session consumer; recorded two-client secure run; recovered-journal handling | Burble read-only management contract absent; #254 stale; #211 text stale (31/10/2026) | Rescope #211; name/refresh Burble contract issue |

### #296 — Advanced Testing Framework (epic; hard, not one job)

~28 release-readiness items. Split before code: one child issue per line item,
each with a definition of done and an inventory/exception list; define or link
the in-house terms (Pons asinorum, Panic attack, Mustfile family, Prat Testing,
atoma, Stapeln, CICD squabbler, k9-deed).

1. **Tranche 1 (easy/medium, high value):** Gate 1 patches; secrets/settings/
   GitHub-security sweep; deprecated-module audit; cargo-fuzz target,
   cargo-mutants, criterion benches/baselines, coverage-collect — closing the
   #295 census gaps (fuzz, mutation, benches, coverage, accessibility/privacy).
2. **Tranche 2 (medium):** Justfile advanced recipes, reproducible Guix
   environment, nerdctl/Wolfi-Chainguard container route, security headers,
   Hypatia/k9-deed conformance runs, MAA-Framework mapping, architectural/seam
   review, receipted adversarial fan-out.
3. **Tranche 3 (hard, long horizon):** Creusot/Pearlite contracts across
   non-Bevy Rust (extend the 14/29 proof ledger incrementally), Idris 2 ABI
   completeness, Zig FFI/API migration, Mathesis reinforcement (types, tropes,
   absolute-zero OND/CNO), dependent-repo security, enaction-engine and
   universal-modding-studio upstream testing.
4. **Last, gated:** Tauri→Gossamer swap only once Gossamer linear safety is
   established — conditional in the issue itself.

**Precondition for meaningful gates:** a green main. Common pre-existing CI
failures (weevil-adapter, vendor-parity, cargo-deny, Creusot proof) were seen
across the tranche-zero PRs; diagnose before adding required checks.

## Waypoint report format

At each event: event reached · evidence · changed state · blocker · decision
needed · next event. Verified, inferred and unverified kept separate.
