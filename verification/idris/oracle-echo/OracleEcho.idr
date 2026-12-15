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

-- Rung 2 (#287): actor mini-model lifecycle transitions, mirroring
-- OracleStep. Anything not listed is impossible by construction,
-- e.g. Dormant -> Acting (must listen first) or Suspicious -> Acting
-- (must reconcile to Listening first).

public export
data ActorEvent
  = Wake
  | Act
  | Done
  | Conflict
  | Reconcile
  | StandDown
  | GoOffline

public export
data ActorStep : ActorState -> ActorEvent -> ActorState -> Type where
  WakeStep        : ActorStep Dormant Wake Listening
  ActStep         : ActorStep Listening Act Acting
  DoneStep        : ActorStep Acting Done Listening
  ConflictListen  : ActorStep Listening Conflict Suspicious
  ConflictActing  : ActorStep Acting Conflict Suspicious
  ReconcileStep   : ActorStep Suspicious Reconcile Listening
  StandDownListen : ActorStep Listening StandDown Dormant
  StandDownSusp   : ActorStep Suspicious StandDown Dormant
  OfflineStep     : (s : ActorState) -> ActorStep s GoOffline Offline

||| Invariant: Acting is entered only from Listening.
public export
actingOnlyFromListening : ActorStep s e Acting -> s = Listening
actingOnlyFromListening ActStep = Refl

||| Invariant: Suspicious is entered only from Listening or Acting.
public export
suspiciousOnlyFromEngaged :
  ActorStep s e Suspicious -> Either (s = Listening) (s = Acting)
suspiciousOnlyFromEngaged ConflictListen = Left Refl
suspiciousOnlyFromEngaged ConflictActing = Right Refl

||| Invariant: Offline is terminal except for the reflexive
||| GoOffline self-loop; no event leaves Offline for another state.
public export
offlineTerminal : ActorStep Offline e s -> s = Offline
offlineTerminal (OfflineStep Offline) = Refl

||| Invariant: Listening is re-entered from Acting, Suspicious or
||| Dormant only; never directly from Offline.
public export
listeningEntry :
  ActorStep s e Listening ->
  Either (s = Dormant) (Either (s = Acting) (s = Suspicious))
listeningEntry WakeStep = Left Refl
listeningEntry DoneStep = Right (Left Refl)
listeningEntry ReconcileStep = Right (Right Refl)

-- Rung 3 (#287): traces. A trace is a chain of permitted steps, so
-- a recorded implementation run conforms to this model exactly when
-- its event sequence can be exhibited as an OracleTrace/ActorTrace
-- value; an impossible sequence (e.g. Uninitialised -> Live, or any
-- event leaving Stopped/Offline for another state) has no such
-- value. This fixes the conformance mechanism as shared trace
-- fixtures checked against these types; the fixture parser/runner
-- is a later rung, once an implementation exists to record traces
-- from. No conformance claim is made here.

public export
data OracleTrace : OracleState -> OracleState -> Type where
  OracleDone : OracleTrace s s
  OracleCons : OracleStep s e t -> OracleTrace t u -> OracleTrace s u

public export
oracleSingle : OracleStep s e t -> OracleTrace s t
oracleSingle step = OracleCons step OracleDone

public export
oracleTraceAppend :
  OracleTrace s t -> OracleTrace t u -> OracleTrace s u
oracleTraceAppend OracleDone ys = ys
oracleTraceAppend (OracleCons step rest) ys =
  OracleCons step (oracleTraceAppend rest ys)

||| Invariant: no trace leaves Stopped for another state.
public export
stoppedTraceTerminal : OracleTrace Stopped s -> s = Stopped
stoppedTraceTerminal OracleDone = Refl
stoppedTraceTerminal (OracleCons step rest) with (stoppedTerminal step)
  stoppedTraceTerminal (OracleCons step rest) | Refl =
    stoppedTraceTerminal rest

||| Example fixture: seed, washout, live, drift, recover through
||| washout again, pause, resume through washout, stop. Note every
||| entry to Live is preceded by Warming, as liveOnlyViaWarming
||| requires.
public export
exampleOracleLifecycle : OracleTrace Uninitialised Stopped
exampleOracleLifecycle =
  OracleCons SeedStep
  (OracleCons SeededStep
  (OracleCons WarmedStep
  (OracleCons DriftStep
  (OracleCons RecoverStep
  (OracleCons WarmedStep
  (OracleCons PauseLive
  (OracleCons ResumeStep
  (OracleCons WarmedStep
  (OracleCons (StopStep Live) OracleDone)))))))))

public export
data ActorTrace : ActorState -> ActorState -> Type where
  ActorDone : ActorTrace s s
  ActorCons : ActorStep s e t -> ActorTrace t u -> ActorTrace s u

public export
actorSingle : ActorStep s e t -> ActorTrace s t
actorSingle step = ActorCons step ActorDone

public export
actorTraceAppend :
  ActorTrace s t -> ActorTrace t u -> ActorTrace s u
actorTraceAppend ActorDone ys = ys
actorTraceAppend (ActorCons step rest) ys =
  ActorCons step (actorTraceAppend rest ys)

||| Invariant: no trace leaves Offline for another state.
public export
offlineTraceTerminal : ActorTrace Offline s -> s = Offline
offlineTraceTerminal ActorDone = Refl
offlineTraceTerminal (ActorCons step rest) with (offlineTerminal step)
  offlineTraceTerminal (ActorCons step rest) | Refl =
    offlineTraceTerminal rest

||| Example fixture: wake, act, conflict while acting, reconcile to
||| Listening (never straight back to Acting), act again, stand
||| down, go offline.
public export
exampleActorLifecycle : ActorTrace Dormant Offline
exampleActorLifecycle =
  ActorCons WakeStep
  (ActorCons ActStep
  (ActorCons ConflictActing
  (ActorCons ReconcileStep
  (ActorCons ActStep
  (ActorCons DoneStep
  (ActorCons StandDownListen
  (ActorCons (OfflineStep Dormant) ActorDone)))))))
