module OracleEcho

-- Rung 1 model for IDApTIK #287 (unparked 14/12/2026).
-- Target: Oracle reservoir (echo state network, generic AI layer)
-- with actor mini-models alongside. Design-stage: no Oracle/ESN
-- implementation exists in IDApTIK yet; this model fixes the
-- lifecycle states, permitted transitions and invariants first.
-- It does not prove gameplay quality or implementation conformance.

%default total

||| Lifecycle of the Oracle reservoir.
public export
data OracleState
  = Uninitialised
  | Seeding        -- reservoir weights being established
  | Warming        -- washout: state settling, output not trusted
  | Live           -- readout trusted by actor mini-models
  | Degraded       -- drift/instability detected, output discounted
  | Paused
  | Resetting
  | Stopped        -- terminal

||| Lifecycle of one actor mini-model alongside the Oracle.
public export
data ActorState
  = Dormant
  | Listening      -- consuming Oracle readout
  | Acting
  | Suspicious     -- evidence conflicts with readout
  | Offline        -- terminal for the session

public export
data OracleEvent
  = Seed
  | Seeded
  | Warmed
  | DriftDetected
  | Recovered
  | Pause
  | Resume
  | Reset
  | Stop

||| Permitted Oracle transitions. Anything not listed is impossible
||| by construction (no constructor), e.g. Uninitialised -> Live,
||| Warming -> Degraded, or any transition out of Stopped.
public export
data OracleStep : OracleState -> OracleEvent -> OracleState -> Type where
  SeedStep      : OracleStep Uninitialised Seed Seeding
  SeededStep    : OracleStep Seeding Seeded Warming
  WarmedStep    : OracleStep Warming Warmed Live
  DriftStep     : OracleStep Live DriftDetected Degraded
  RecoverStep   : OracleStep Degraded Recovered Warming
  PauseLive     : OracleStep Live Pause Paused
  PauseDegraded : OracleStep Degraded Pause Paused
  ResumeStep    : OracleStep Paused Resume Warming
  ResetLive     : OracleStep Live Reset Resetting
  ResetDegraded : OracleStep Degraded Reset Resetting
  ResetPaused   : OracleStep Paused Reset Resetting
  ReseedStep    : OracleStep Resetting Seed Seeding
  StopStep      : (s : OracleState) -> OracleStep s Stop Stopped

||| Invariant: Live is reachable only via Warming (washout cannot be
||| skipped, including after pause, recovery or reset).
public export
liveOnlyViaWarming : OracleStep s e Live -> s = Warming
liveOnlyViaWarming WarmedStep = Refl

||| Invariant: Stopped is terminal except for the reflexive Stop
||| self-loop recorded above; no event leaves Stopped for another state.
public export
stoppedTerminal : OracleStep Stopped e s -> s = Stopped
stoppedTerminal (StopStep Stopped) = Refl

||| Invariant: Degraded is entered only from Live.
public export
degradedOnlyFromLive : OracleStep s e Degraded -> s = Live
degradedOnlyFromLive DriftStep = Refl

||| Actor mini-models may act only while the Oracle is Live;
||| in Degraded they may listen/suspect but not act on the readout.
public export
data ActorMayAct : OracleState -> ActorState -> Type where
  ActWhenLive : ActorMayAct Live Acting

public export
noActWhenDegraded : ActorMayAct Degraded Acting -> Void
noActWhenDegraded ActWhenLive impossible
