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

-- Meter transitions --------------------------------------------------------
-- `alert` and `bandwidth` are clamped to 0..100 by the simulation on every
-- tick, so the range checks above cannot fail on a state the simulation
-- produced. What can fail is how far, and which way, one tick moves a
-- meter. These invariants read a pair of states and the tick between them.

||| What kind of tick separated two observations.
public export
data Tick = TFrozen | TQuiet | TUplink | TOther

||| The facts a tick is classified from.
public export
record TickFacts where
  constructor MkTickFacts
  clockMoved    : Bool
  ||| Events the tick emitted.
  events        : Nat
  ||| Accepted uplink actions among them.
  uplinks       : Nat
  ||| Other bandwidth-spending events among them.
  otherSpend    : Nat
  feedOpen      : Bool
  alarmSounding : Bool

||| Frozen: the clock did not move. Quiet: it moved and nothing happened
||| that could push a meter against its resting direction. Uplink: exactly
||| one accepted uplink action and no other spend. Anything else is left
||| unclassified, and no movement invariant applies to it.
public export
classify : TickFacts -> Tick
classify f =
  if not f.clockMoved then TFrozen
  else if f.events == 0 && not f.feedOpen && not f.alarmSounding then TQuiet
  else if f.uplinks == 1 && f.events >= 1 && f.otherSpend == 0
          && not f.feedOpen then TUplink
  else TOther

||| The meters before and after one tick.
public export
record Trans where
  constructor MkTrans
  tick        : Tick
  bwBefore    : Double
  bwAfter     : Double
  alertBefore : Double
  alertAfter  : Double
  maxBefore   : Double
  maxAfter    : Double
  ||| Cost of the accepted uplink action; read only on an uplink tick.
  cost        : Double
  ||| Most bandwidth one tick can restore.
  regenCap    : Double
  ||| Most alert one tick can shed.
  decayCap    : Double

||| Allowance for floating-point rounding.
public export
eps : Double
eps = 1.0e-9

public export
bandwidthMoves : Trans -> Bool
bandwidthMoves t = case t.tick of
  TFrozen => abs (t.bwAfter - t.bwBefore) <= eps
  TQuiet  => t.bwAfter >= t.bwBefore - eps
             && t.bwAfter - t.bwBefore <= t.regenCap + eps
  TUplink => t.bwBefore >= t.cost - eps
             && t.bwBefore - t.bwAfter <= t.cost + eps
             && t.bwBefore - t.bwAfter >= t.cost - t.regenCap - eps
  TOther  => True

||| The recorded maximum is taken early in a tick, so a rise later in the
||| same tick (the crisis timer firing, for one) reaches it a tick late.
||| It may therefore trail the alert, by no more than one tick of decay.
public export
alertMoves : Trans -> Bool
alertMoves t =
  t.maxAfter >= t.maxBefore
  && t.maxAfter >= t.alertBefore - t.decayCap - eps
  && (case t.tick of
        TFrozen => abs (t.alertAfter - t.alertBefore) <= eps
        TQuiet  => t.alertAfter <= t.alertBefore + eps
                   && t.alertBefore - t.alertAfter <= t.decayCap + eps
        _       => True)

||| The transition invariant each aspect owns. Network owns how bandwidth
||| moves and Security how alert moves; the others own none yet.
public export
holdsT : Aspect -> Trans -> Bool
holdsT Network  t = bandwidthMoves t
holdsT Security t = alertMoves t
holdsT _        _ = True

public export
brokenByT : Trans -> List Aspect
brokenByT t = filter (\a => not (holdsT a t)) aspects

-- Transition fixtures. Values are exact in binary floating point.
-- The Rust harness carries the same rows (`meter_transitions_match_the_idris_fixtures`).

public export
quietT : Trans
quietT = MkTrans TQuiet 50.0 50.125 10.0 9.9921875 12.0 12.0 0.0 0.125 0.0078125

public export
frozenT : Trans
frozenT = { tick := TFrozen, bwAfter := 50.0, alertAfter := 10.0 } quietT

public export
uplinkT : Trans
uplinkT = { tick := TUplink, bwAfter := 42.0, alertAfter := 12.5,
            maxAfter := 12.5, cost := 8.0 } quietT

export
quietHolds : brokenByT ZigzagAspects.quietT = []
quietHolds = Refl

export
frozenHolds : brokenByT ZigzagAspects.frozenT = []
frozenHolds = Refl

export
uplinkHolds : brokenByT ZigzagAspects.uplinkT = []
uplinkHolds = Refl

export
drainIsNetwork : brokenByT ({ bwAfter := 49.5 } ZigzagAspects.quietT) = [Network]
drainIsNetwork = Refl

export
surgeIsNetwork : brokenByT ({ bwAfter := 51.0 } ZigzagAspects.quietT) = [Network]
surgeIsNetwork = Refl

export
riseIsSecurity : brokenByT ({ alertAfter := 10.5 } ZigzagAspects.quietT) = [Security]
riseIsSecurity = Refl

export
plungeIsSecurity : brokenByT ({ alertAfter := 9.0 } ZigzagAspects.quietT) = [Security]
plungeIsSecurity = Refl

export
frozenBandwidthIsNetwork : brokenByT ({ bwAfter := 50.125 } ZigzagAspects.frozenT) = [Network]
frozenBandwidthIsNetwork = Refl

export
frozenAlertIsSecurity : brokenByT ({ alertAfter := 9.9921875 } ZigzagAspects.frozenT) = [Security]
frozenAlertIsSecurity = Refl

export
unaffordableIsNetwork : brokenByT ({ bwBefore := 4.0, bwAfter := 0.0 } ZigzagAspects.uplinkT) = [Network]
unaffordableIsNetwork = Refl

export
doubleChargeIsNetwork : brokenByT ({ bwAfter := 34.0 } ZigzagAspects.uplinkT) = [Network]
doubleChargeIsNetwork = Refl

export
freeActionIsNetwork : brokenByT ({ bwAfter := 50.0 } ZigzagAspects.uplinkT) = [Network]
freeActionIsNetwork = Refl

export
maxFellIsSecurity : brokenByT ({ maxAfter := 11.0 } ZigzagAspects.quietT) = [Security]
maxFellIsSecurity = Refl

export
lateRiseHolds : brokenByT ({ maxAfter := 12.0 } ZigzagAspects.uplinkT) = []
lateRiseHolds = Refl

export
maxLagsTooFarIsSecurity : brokenByT ({ alertBefore := 13.0, alertAfter := 13.5 } ZigzagAspects.uplinkT) = [Security]
maxLagsTooFarIsSecurity = Refl

||| An unclassified tick may move the meters freely, the maximum aside.
export
otherIsUnchecked : brokenByT ({ tick := TOther, bwAfter := 0.0, alertAfter := 90.0,
                                maxAfter := 90.0 } ZigzagAspects.quietT) = []
otherIsUnchecked = Refl

-- Classification fixtures.

public export
Eq Tick where
  TFrozen == TFrozen = True
  TQuiet  == TQuiet  = True
  TUplink == TUplink = True
  TOther  == TOther  = True
  _       == _       = False

export
pausedIsFrozen : classify (MkTickFacts False 1 0 0 False False) = TFrozen
pausedIsFrozen = Refl

export
silentIsQuiet : classify (MkTickFacts True 0 0 0 False False) = TQuiet
silentIsQuiet = Refl

export
alarmIsNotQuiet : classify (MkTickFacts True 0 0 0 False True) = TOther
alarmIsNotQuiet = Refl

export
feedIsNotQuiet : classify (MkTickFacts True 0 0 0 True False) = TOther
feedIsNotQuiet = Refl

export
oneUplinkIsUplink : classify (MkTickFacts True 3 1 0 False False) = TUplink
oneUplinkIsUplink = Refl

export
uplinkWithOtherSpendIsOther : classify (MkTickFacts True 3 1 1 False False) = TOther
uplinkWithOtherSpendIsOther = Refl

export
chatterIsOther : classify (MkTickFacts True 2 0 0 False False) = TOther
chatterIsOther = Refl

-- Cooldown timers ----------------------------------------------------------
-- Each uplink kind has a countdown, max 0 (cd - dt) every tick, set to the
-- kind's cooldown when an uplink of that kind is accepted. Like the meters
-- it is clamped, so the rule is on a pair of states. Unlike the meters,
-- every tick is covered: a timer either was set, or counted down, or the
-- clock stood still.

||| One kind's timer before and after one tick.
public export
record CdTrans where
  constructor MkCdTrans
  clockMoved : Bool
  ||| An uplink of this kind was accepted during the tick.
  accepted   : Bool
  cdBefore   : Double
  cdAfter    : Double
  ||| The kind's configured cooldown.
  cooldown   : Double
  ||| One tick.
  dt         : Double

public export
maxD : Double -> Double -> Double
maxD a b = if a >= b then a else b

||| The rule a cooldown timer obeys across one tick.
public export
cooldownMoves : CdTrans -> Bool
cooldownMoves t =
  t.cdAfter >= 0.0 - eps && t.cdAfter <= t.cooldown + eps
  && (if not t.clockMoved then abs (t.cdAfter - t.cdBefore) <= eps
      else if t.accepted then t.cdBefore <= eps
                              && t.cdAfter >= t.cooldown - t.dt - eps
      else abs (t.cdAfter - maxD 0.0 (t.cdBefore - t.dt)) <= eps)

||| Network owns the cooldown rule, with the bandwidth rule: together they
||| are the price of an uplink. A proposal, as the other assignments are.
public export
brokenByCd : CdTrans -> List Aspect
brokenByCd t = if cooldownMoves t then [] else [Network]

-- Cooldown fixtures. Values are exact in binary floating point.
-- The Rust harness carries the same rows (`cooldowns_match_the_idris_fixtures`).

public export
countingT : CdTrans
countingT = MkCdTrans True False 2.0 1.75 4.0 0.25

public export
acceptedT : CdTrans
acceptedT = MkCdTrans True True 0.0 3.75 4.0 0.25

export
countingHolds : brokenByCd ZigzagAspects.countingT = []
countingHolds = Refl

export
acceptedHolds : brokenByCd ZigzagAspects.acceptedT = []
acceptedHolds = Refl

export
restingHolds : brokenByCd ({ cdBefore := 0.0, cdAfter := 0.0 } ZigzagAspects.countingT) = []
restingHolds = Refl

export
lastTickHolds : brokenByCd ({ cdBefore := 0.125, cdAfter := 0.0 } ZigzagAspects.countingT) = []
lastTickHolds = Refl

export
frozenTimerHolds : brokenByCd ({ clockMoved := False, cdAfter := 2.0 } ZigzagAspects.countingT) = []
frozenTimerHolds = Refl

export
setAtFullHolds : brokenByCd ({ cdAfter := 4.0 } ZigzagAspects.acceptedT) = []
setAtFullHolds = Refl

export
stuckIsNetwork : brokenByCd ({ cdAfter := 2.0 } ZigzagAspects.countingT) = [Network]
stuckIsNetwork = Refl

export
tooFastIsNetwork : brokenByCd ({ cdAfter := 1.5 } ZigzagAspects.countingT) = [Network]
tooFastIsNetwork = Refl

export
roseUnaskedIsNetwork : brokenByCd ({ cdAfter := 3.0 } ZigzagAspects.countingT) = [Network]
roseUnaskedIsNetwork = Refl

export
frozenTimerMovedIsNetwork : brokenByCd ({ clockMoved := False } ZigzagAspects.countingT) = [Network]
frozenTimerMovedIsNetwork = Refl

export
notSetIsNetwork : brokenByCd ({ cdAfter := 0.0 } ZigzagAspects.acceptedT) = [Network]
notSetIsNetwork = Refl

export
acceptedOnCooldownIsNetwork : brokenByCd ({ cdBefore := 1.0 } ZigzagAspects.acceptedT) = [Network]
acceptedOnCooldownIsNetwork = Refl

export
aboveCooldownIsNetwork : brokenByCd ({ cdAfter := 5.0 } ZigzagAspects.acceptedT) = [Network]
aboveCooldownIsNetwork = Refl

export
negativeIsNetwork : brokenByCd ({ cdBefore := 0.0, cdAfter := -1.0 } ZigzagAspects.countingT) = [Network]
negativeIsNetwork = Refl

-- What a command may do ----------------------------------------------------
-- Two exact rules relating a command, or an event, to the change in state
-- across the tick that carried it. Every tick is covered.

public export
Eq Phase where
  Quiet  == Quiet  = True
  Crisis == Crisis = True
  Result == Result = True
  _      == _      = False

||| The paused flag across one tick or one snapshot-and-restore.
public export
record PauseTrans where
  constructor MkPauseTrans
  pausedBefore : Bool
  ||| The last pause command issued, if any: `Just True` pauses.
  command      : Maybe Bool
  pausedAfter  : Bool

||| The run is paused exactly when the last pause command said so; with no
||| pause command, exactly when it was paused before.
public export
pauseObeys : PauseTrans -> Bool
pauseObeys t = t.pausedAfter == (case t.command of
                                   Just on => on
                                   Nothing => t.pausedBefore)

||| The phase across one tick, with the phase-change events it emitted.
public export
record PhaseTrans where
  constructor MkPhaseTrans
  phaseBefore : Phase
  ||| Each phase-change event, as (from, to), in the order emitted.
  links       : List (Phase, Phase)
  ||| Crisis-began events emitted.
  crisisBegan : Nat
  phaseAfter  : Phase

||| The links form a chain from `start`, each strictly forward; returns
||| where the chain ends, or Nothing if it is broken.
public export
chainEnd : Phase -> List (Phase, Phase) -> Maybe Phase
chainEnd start [] = Just start
chainEnd start ((from, to) :: rest) =
  if from == start && rank to > rank from then chainEnd to rest else Nothing

public export
entersCrisis : List (Phase, Phase) -> Nat
entersCrisis [] = 0
entersCrisis ((_, Crisis) :: rest) = S (entersCrisis rest)
entersCrisis (_ :: rest) = entersCrisis rest

||| The events chain from the phase before to the phase after, and crisis
||| is announced once for each time it is entered.
public export
phaseObeys : PhaseTrans -> Bool
phaseObeys t =
  (case chainEnd t.phaseBefore t.links of
     Just end => end == t.phaseAfter
     Nothing  => False)
  && t.crisisBegan == entersCrisis t.links

||| Ui owns the pause rule and Ai the phase rule. A proposal.
public export
brokenByCommand : PauseTrans -> PhaseTrans -> List Aspect
brokenByCommand p q =
  (if phaseObeys q then [] else [Ai]) ++ (if pauseObeys p then [] else [Ui])

-- Fixtures. The Rust harness carries the same rows
-- (`command_rules_match_the_idris_fixtures`).

public export
stillRunning : PauseTrans
stillRunning = MkPauseTrans False Nothing False

public export
stillQuiet : PhaseTrans
stillQuiet = MkPhaseTrans Quiet [] 0 Quiet

export
nothingHappenedHolds : brokenByCommand ZigzagAspects.stillRunning ZigzagAspects.stillQuiet = []
nothingHappenedHolds = Refl

export
pauseHolds : brokenByCommand (MkPauseTrans False (Just True) True) ZigzagAspects.stillQuiet = []
pauseHolds = Refl

export
resumeHolds : brokenByCommand (MkPauseTrans True (Just False) False) ZigzagAspects.stillQuiet = []
resumeHolds = Refl

export
staysPausedHolds : brokenByCommand (MkPauseTrans True Nothing True) ZigzagAspects.stillQuiet = []
staysPausedHolds = Refl

export
cannotResumeIsUi : brokenByCommand (MkPauseTrans True (Just False) True) ZigzagAspects.stillQuiet = [Ui]
cannotResumeIsUi = Refl

export
pauseIgnoredIsUi : brokenByCommand (MkPauseTrans False (Just True) False) ZigzagAspects.stillQuiet = [Ui]
pauseIgnoredIsUi = Refl

export
pauseLostIsUi : brokenByCommand (MkPauseTrans True Nothing False) ZigzagAspects.stillQuiet = [Ui]
pauseLostIsUi = Refl

export
pausedUnaskedIsUi : brokenByCommand (MkPauseTrans False Nothing True) ZigzagAspects.stillQuiet = [Ui]
pausedUnaskedIsUi = Refl

export
crisisHolds : brokenByCommand ZigzagAspects.stillRunning (MkPhaseTrans Quiet [(Quiet, Crisis)] 1 Crisis) = []
crisisHolds = Refl

export
endHolds : brokenByCommand ZigzagAspects.stillRunning (MkPhaseTrans Crisis [(Crisis, Result)] 0 Result) = []
endHolds = Refl

export
crisisThenEndHolds : brokenByCommand ZigzagAspects.stillRunning (MkPhaseTrans Quiet [(Quiet, Crisis), (Crisis, Result)] 1 Result) = []
crisisThenEndHolds = Refl

export
crisisAgainIsAi : brokenByCommand ZigzagAspects.stillRunning (MkPhaseTrans Crisis [(Crisis, Crisis)] 1 Crisis) = [Ai]
crisisAgainIsAi = Refl

export
silentChangeIsAi : brokenByCommand ZigzagAspects.stillRunning (MkPhaseTrans Quiet [] 0 Crisis) = [Ai]
silentChangeIsAi = Refl

export
announcedNotDoneIsAi : brokenByCommand ZigzagAspects.stillRunning (MkPhaseTrans Crisis [(Crisis, Result)] 0 Crisis) = [Ai]
announcedNotDoneIsAi = Refl

export
unannouncedCrisisIsAi : brokenByCommand ZigzagAspects.stillRunning (MkPhaseTrans Quiet [(Quiet, Crisis)] 0 Crisis) = [Ai]
unannouncedCrisisIsAi = Refl

export
wrongStartIsAi : brokenByCommand ZigzagAspects.stillRunning (MkPhaseTrans Crisis [(Quiet, Crisis)] 1 Crisis) = [Ai]
wrongStartIsAi = Refl

export
backwardsIsAi : brokenByCommand ZigzagAspects.stillRunning (MkPhaseTrans Result [(Result, Crisis)] 1 Crisis) = [Ai]
backwardsIsAi = Refl

export
bothBrokenNamesBoth : brokenByCommand (MkPauseTrans True Nothing False) (MkPhaseTrans Quiet [] 0 Crisis) = [Ai, Ui]
bothBrokenNamesBoth = Refl
