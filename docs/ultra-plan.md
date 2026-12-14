# IDApTIK Ultra Plan — Event Chain

**Date:** 14/12/2026 · **Repository:** `catachresis-colloquium/IDApTIK`
**Method:** event-chain — one active implementation chain at a time; each event
has an entry condition, evidence of completion, a blocker, and the decision
needed before the next event fires. No merge, close, ruleset change or public
launch without Jonathan's explicit approval for the exact action. Low-volume
GitHub work; stop on HTTP 429. No test weakening.

## The diagram

```mermaid
flowchart TD
    subgraph DONE["✅ Tranche zero — merged 14/12/2026"]
        A["#290 docs cleanup<br/>Crusoe→Creusot, npm removed"]
        B["#294 BerryWiki + encyclopedia<br/>in-repo wiki/ + README routes"]
        C["#295 proven census<br/>.proven.toml + taxonomy doc"]
        D["#291 · #292 · #293<br/>#272 restore identity<br/>#270 SignalLocked refusal<br/>#271 contract ladder"]
    end

    subgraph GATE["🚧 Gate 1 — maintainer-only application"]
        E["Workflow patches saved, 403-blocked<br/>timeouts · proven caller · BerryWiki check"]
        F["Enable + publish GitHub Wiki<br/>signed-in route, after #294"]
        G["Settings sweep<br/>Discussions · secret scanning<br/>push protection · required checks"]
    end

    subgraph CHAIN1["🔗 Chain 1 — Idris 2 models"]
        H["#287 Oracle echo rung 1<br/>PR #297 open"]
        H1{"Typecheck in CI<br/>wired + green?"}
        I["#286 Rust/Elixir protocol contract<br/>inventory first: legacy-json-v1<br/>Phoenix Channels, Elixir in burble"]
        I1["Shared fixtures / contract tests<br/>both sides evidenced"]
    end

    subgraph CHAIN2["🎮 Chain 2 — game + multiplayer"]
        J["#289 lifts<br/>power · chime · prompt<br/>maintainer decision"]
        K["#211 Burble multiplayer<br/>Phase A fail-closed ✅ on main<br/>0.8 session consumer remains"]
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

    classDef done fill:#1a7f37,color:#fff,stroke:#14532d
    classDef gate fill:#bf8700,color:#fff,stroke:#7a5a00
    classDef chain fill:#0969da,color:#fff,stroke:#0a3069
    classDef epic fill:#8250df,color:#fff,stroke:#4c1d95
    class A,B,C,D done
    class E,F,G gate
    class H,H1,I,I1,J,K chain
    class L,M,N,O,P epic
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
  carries the Oracle reservoir lifecycle model; its only blocker is wiring the
  typecheck into CI. Finishing it is days-scale and sunk-cost-free.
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
| #287 rung 1 typecheck | PR #297 open | Model typechecks in CI, no `postulate`/`believe_me` | Not wired into ABI Idris check | Merge #297 once green |
| #287 rung 2 | Rung 1 merged | Actor mini-model composition + trace conformance design | No Oracle implementation exists | Scope: model-only until implementation lands |
| #286 inventory | Any time | Message catalogue, transport + serialisation named, drift history recorded | Elixir side in `metadatastician/burble` | Unpark #286 |
| #286 contract | #211 0.8 shape settled | Idris 2 contract + versioning/invariants stated | Protocol still `legacy-json-v1` | Conformance mechanism choice |
| #286 conformance | Contract merged | Shared fixtures pass in Rust and Elixir CI | Cross-repo wiring | Burble-side PR approval |

### Chain 2 — game and multiplayer

| Event | Entry condition | Evidence of done | Blocker | Decision needed |
|---|---|---|---|---|
| #289 lifts decision | Proposal read | Power rule, arrival chime, use-key prompt accepted/changed/declined | Maintainer decision; frontend caller for `lift_hint()` undecided | Jonathan/Joshua decide the three questions on the issue |
| #289 implementation | Decision made | Patch applied with its 3 tests executed + Billy-rides-car test | Tests in proposal never executed | Frontend prompt in same change or later |
| #211 Phase A | — | ✅ Done: loopback bind, local-only join refusal, no remote READY | — | — |
| #211 Burble 0.8 | Phase A on main | Secure hosting + versioned 0.8 session consumer | Dependency-scale, partly stale issue | Rescope #211 to remaining work |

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
