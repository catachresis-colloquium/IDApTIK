module ZigzagAspects

-- Aspect-owned invariants for the zigzag harness
-- (crates/idaptik-core/tests/zigzag.rs). Design-stage: this fixes which
-- aspect owns which invariant, and what each invariant says, before the
-- Rust harness is claimed to conform. The harness mirrors `holds` and
-- carries the same fixtures; nothing here proves that mirror correct.
-- The assignment of invariants to aspects is a proposal for review.

%default total

||| The aspects a zigzag route crosses, in the harness's order.
public export
data Aspect = Security | Network | Sim | Ai | Persistence | Ui

public export
aspects : List Aspect
aspects = [Security, Network, Sim, Ai, Persistence, Ui]

public export
data Phase = Quiet | Crisis | Result

public export
rank : Phase -> Nat
rank Quiet  = 0
rank Crisis = 1
rank Result = 2

||| What the harness observes after one tick: exactly the values the
||| invariants read, and nothing else.
public export
record Obs where
  constructor MkObs
  alert      : Double
  bandwidth  : Double
  support    : Double
  isolation  : Double
  playerX    : Double
  billyX     : Double
  clock      : Double
  phase      : Phase
  ||| Highest phase rank seen earlier on this route.
  prevRank   : Nat
  ended      : Bool
  ||| Snapshot, restore, snapshot again reproduced the same state.
  roundTrips : Bool

||| Finite: not NaN (x == x) and not infinite (x - x == 0).
public export
finite : Double -> Bool
finite x = x == x && x - x == 0.0

public export
within : Double -> Double -> Double -> Bool
within lo hi x = lo <= x && x <= hi

public export
isResult : Phase -> Bool
isResult Result = True
isResult _      = False

||| The invariant each aspect owns.
public export
holds : Aspect -> Obs -> Bool
holds Security    o = within 0.0 100.0 o.alert
holds Network     o = within 0.0 100.0 o.bandwidth
holds Sim         o = finite o.playerX && finite o.billyX
                    && finite o.clock && o.clock >= 0.0
holds Ai          o = within 0.0 1.000000001 o.support
                    && o.isolation >= 0.0
                    && rank o.phase >= o.prevRank
holds Persistence o = o.roundTrips
holds Ui          o = not o.ended || isResult o.phase

||| The aspects whose invariant an observation breaks, in order.
public export
brokenBy : Obs -> List Aspect
brokenBy o = filter (\a => not (holds a o)) aspects

public export
Eq Aspect where
  Security    == Security    = True
  Network     == Network     = True
  Sim         == Sim         = True
  Ai          == Ai          = True
  Persistence == Persistence = True
  Ui          == Ui          = True
  _           == _           = False

-- Fixtures ---------------------------------------------------------------
-- One sound observation, then one observation per aspect that breaks that
-- aspect's invariant and no other. The Rust harness carries the same rows
-- (`OWNED_INVARIANT_FIXTURES`); the two are kept in step by hand until a
-- shared fixture runner exists.

public export
sound : Obs
sound = MkObs 10.0 50.0 0.5 0.0 100.0 200.0 3.5 Crisis 1 False True

public export
badAlert : Obs
badAlert = { alert := 150.0 } sound

public export
badBandwidth : Obs
badBandwidth = { bandwidth := -1.0 } sound

public export
badPosition : Obs
badPosition = { playerX := 0.0 / 0.0 } sound

public export
badSupport : Obs
badSupport = { support := 2.0 } sound

public export
phaseWentBack : Obs
phaseWentBack = { phase := Quiet, prevRank := 1 } sound

public export
badRoundTrip : Obs
badRoundTrip = { roundTrips := False } sound

public export
endedEarly : Obs
endedEarly = { ended := True } sound

||| Every invariant holds on the sound observation.
export
soundHolds : brokenBy ZigzagAspects.sound = []
soundHolds = Refl

||| Each broken observation is charged to its owner and to no one else.
export
alertIsSecurity : brokenBy ZigzagAspects.badAlert = [Security]
alertIsSecurity = Refl

export
bandwidthIsNetwork : brokenBy ZigzagAspects.badBandwidth = [Network]
bandwidthIsNetwork = Refl

export
positionIsSim : brokenBy ZigzagAspects.badPosition = [Sim]
positionIsSim = Refl

export
supportIsAi : brokenBy ZigzagAspects.badSupport = [Ai]
supportIsAi = Refl

export
phaseIsAi : brokenBy ZigzagAspects.phaseWentBack = [Ai]
phaseIsAi = Refl

export
roundTripIsPersistence : brokenBy ZigzagAspects.badRoundTrip = [Persistence]
roundTripIsPersistence = Refl

export
endedIsUi : brokenBy ZigzagAspects.endedEarly = [Ui]
endedIsUi = Refl
