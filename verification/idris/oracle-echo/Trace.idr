module Trace

-- Rung 2 for IDApTIK #287: trace conformance for the Oracle echo
-- model. `step` is the executable mirror of the `OracleStep`
-- relation; `stepSound`/`stepComplete` prove the mirror exact, so a
-- recorded event trace from a future implementation can be checked
-- by running it (`runFrom`) with the guarantee that acceptance means
-- every transition was permitted and rejection means some transition
-- was not. Golden and invalid traces below are checked by `Refl`.
-- Still no implementation exists; this is the conformance mechanism
-- ready for one, not a claim about one.

import OracleEcho

%default total

||| Executable transition function mirroring `OracleStep`.
public export
step : OracleState -> OracleEvent -> Maybe OracleState
step _ Stop = Just Stopped
step Uninitialised Seed = Just Seeding
step Seeding Seeded = Just Warming
step Warming Warmed = Just Live
step Live DriftDetected = Just Degraded
step Degraded Recovered = Just Warming
step Live Pause = Just Paused
step Degraded Pause = Just Paused
step Paused Resume = Just Warming
step Live Reset = Just Resetting
step Degraded Reset = Just Resetting
step Paused Reset = Just Resetting
step Resetting Seed = Just Seeding
step _ _ = Nothing

||| Soundness: an accepted step was a permitted transition.
public export
stepSound : (s : OracleState) -> (e : OracleEvent) -> step s e = Just s' -> OracleStep s e s'
stepSound Uninitialised Seed Refl = SeedStep
stepSound Uninitialised Seeded Refl impossible
stepSound Uninitialised Warmed Refl impossible
stepSound Uninitialised DriftDetected Refl impossible
stepSound Uninitialised Recovered Refl impossible
stepSound Uninitialised Pause Refl impossible
stepSound Uninitialised Resume Refl impossible
stepSound Uninitialised Reset Refl impossible
stepSound Uninitialised Stop Refl = (StopStep Uninitialised)
stepSound Seeding Seed Refl impossible
stepSound Seeding Seeded Refl = SeededStep
stepSound Seeding Warmed Refl impossible
stepSound Seeding DriftDetected Refl impossible
stepSound Seeding Recovered Refl impossible
stepSound Seeding Pause Refl impossible
stepSound Seeding Resume Refl impossible
stepSound Seeding Reset Refl impossible
stepSound Seeding Stop Refl = (StopStep Seeding)
stepSound Warming Seed Refl impossible
stepSound Warming Seeded Refl impossible
stepSound Warming Warmed Refl = WarmedStep
stepSound Warming DriftDetected Refl impossible
stepSound Warming Recovered Refl impossible
stepSound Warming Pause Refl impossible
stepSound Warming Resume Refl impossible
stepSound Warming Reset Refl impossible
stepSound Warming Stop Refl = (StopStep Warming)
stepSound Live Seed Refl impossible
stepSound Live Seeded Refl impossible
stepSound Live Warmed Refl impossible
stepSound Live DriftDetected Refl = DriftStep
stepSound Live Recovered Refl impossible
stepSound Live Pause Refl = PauseLive
stepSound Live Resume Refl impossible
stepSound Live Reset Refl = ResetLive
stepSound Live Stop Refl = (StopStep Live)
stepSound Degraded Seed Refl impossible
stepSound Degraded Seeded Refl impossible
stepSound Degraded Warmed Refl impossible
stepSound Degraded DriftDetected Refl impossible
stepSound Degraded Recovered Refl = RecoverStep
stepSound Degraded Pause Refl = PauseDegraded
stepSound Degraded Resume Refl impossible
stepSound Degraded Reset Refl = ResetDegraded
stepSound Degraded Stop Refl = (StopStep Degraded)
stepSound Paused Seed Refl impossible
stepSound Paused Seeded Refl impossible
stepSound Paused Warmed Refl impossible
stepSound Paused DriftDetected Refl impossible
stepSound Paused Recovered Refl impossible
stepSound Paused Pause Refl impossible
stepSound Paused Resume Refl = ResumeStep
stepSound Paused Reset Refl = ResetPaused
stepSound Paused Stop Refl = (StopStep Paused)
stepSound Resetting Seed Refl = ReseedStep
stepSound Resetting Seeded Refl impossible
stepSound Resetting Warmed Refl impossible
stepSound Resetting DriftDetected Refl impossible
stepSound Resetting Recovered Refl impossible
stepSound Resetting Pause Refl impossible
stepSound Resetting Resume Refl impossible
stepSound Resetting Reset Refl impossible
stepSound Resetting Stop Refl = (StopStep Resetting)
stepSound Stopped Seed Refl impossible
stepSound Stopped Seeded Refl impossible
stepSound Stopped Warmed Refl impossible
stepSound Stopped DriftDetected Refl impossible
stepSound Stopped Recovered Refl impossible
stepSound Stopped Pause Refl impossible
stepSound Stopped Resume Refl impossible
stepSound Stopped Reset Refl impossible
stepSound Stopped Stop Refl = (StopStep Stopped)

||| Completeness: a permitted transition is accepted.
public export
stepComplete : OracleStep s e s' -> step s e = Just s'
stepComplete SeedStep = Refl
stepComplete SeededStep = Refl
stepComplete WarmedStep = Refl
stepComplete DriftStep = Refl
stepComplete RecoverStep = Refl
stepComplete PauseLive = Refl
stepComplete PauseDegraded = Refl
stepComplete ResumeStep = Refl
stepComplete ResetLive = Refl
stepComplete ResetDegraded = Refl
stepComplete ResetPaused = Refl
stepComplete ReseedStep = Refl
stepComplete (StopStep _) = Refl

||| Run an event trace from a state; `Nothing` at the first
||| unpermitted transition.
public export
runFrom : OracleState -> List OracleEvent -> Maybe OracleState
runFrom s [] = Just s
runFrom s (e :: es) = case step s e of
                        Just s' => runFrom s' es
                        Nothing => Nothing

||| A permitted path: the trace-level relation.
public export
data Path : OracleState -> List OracleEvent -> OracleState -> Type where
  Done : Path s [] s
  Via  : OracleStep s e s' -> Path s' es s'' -> Path s (e :: es) s''

||| Trace soundness: an accepted trace is a permitted path.
public export
traceSound : (s : OracleState) -> (es : List OracleEvent) ->
             runFrom s es = Just s' -> Path s es s'
traceSound s [] Refl = Done
traceSound s (e :: es) prf with (step s e) proof eq
  traceSound s (e :: es) prf | Just next =
    Via (stepSound s e eq) (traceSound next es prf)
  traceSound s (e :: es) prf | Nothing = absurd prf

||| Trace completeness: a permitted path is accepted.
public export
traceComplete : Path s es s' -> runFrom s es = Just s'
traceComplete Done = Refl
traceComplete (Via st rest) = rewrite stepComplete st in traceComplete rest

-- Golden traces (checked by Refl) -------------------------------------

||| Cold start to Live goes through washout.
public export
goldenColdStart : runFrom Uninitialised [Seed, Seeded, Warmed] = Just Live
goldenColdStart = Refl

||| Drift, recover through Warming, live again, pause, resume, stop.
public export
goldenLifecycle :
  runFrom Uninitialised
    [Seed, Seeded, Warmed, DriftDetected, Recovered, Warmed,
     Pause, Resume, Warmed, Stop] = Just Stopped
goldenLifecycle = Refl

-- Invalid traces (rejected, checked by Refl) --------------------------

||| Washout cannot be skipped.
public export
invalidSkipWarming : runFrom Uninitialised [Seed, Warmed] = Nothing
invalidSkipWarming = Refl

||| Stopped is terminal: nothing after Stop but Stop.
public export
invalidAfterStop : runFrom Live [Stop, Seed] = Nothing
invalidAfterStop = Refl

||| Degraded cannot jump straight back to Live.
public export
invalidDegradedLive : runFrom Degraded [Warmed] = Nothing
invalidDegradedLive = Refl

