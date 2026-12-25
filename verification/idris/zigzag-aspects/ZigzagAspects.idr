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

-- Bodies, and a frozen clock -------------------------------------------------
-- Rules on what one tick may do to the player's body and the guard's, and
-- on a tick in which the clock stands still. Each is a law of the
-- simulation's tick, stated on the state before and after it.

||| The guard's modes.
public export
data Mode = Offsite | Entering | Shock | Assess | Investigate | Secure
          | Guard | CallBoss | Pursue

public export
modeCode : Mode -> Nat
modeCode Offsite     = 0
modeCode Entering    = 1
modeCode Shock       = 2
modeCode Assess      = 3
modeCode Investigate = 4
modeCode Secure      = 5
modeCode Guard       = 6
modeCode CallBoss    = 7
modeCode Pursue      = 8

||| One tick, as the body rules read it.
public export
record BodyTrans where
  constructor MkBodyTrans
  clockMoved     : Bool
  ||| The whole state is the same after the tick as before.
  stateSame      : Bool
  ||| Paused before the tick, paused after it, and no resume was issued.
  staysPaused    : Bool
  ||| The tick was a snapshot-and-restore step.
  snapStep       : Bool
  ||| The player is on the floor before and after.
  onFloor        : Bool
  ||| Player's feet after the tick, and the floor line (y grows downward).
  feet           : Double
  floorLine      : Double
  grounded       : Bool
  vy             : Double
  ||| The player's centre changed sides of a door closed before and after.
  playerCrossed  : Bool
  ||| The same for the guard.
  guardCrossed   : Bool
  ||| The guard's state-change events, as (from, to), in order.
  modeLinks      : List (Mode, Mode)
  modeBefore     : Mode
  modeAfter      : Mode
  ||| The guard's speed before and after, his velocity after, his facing after.
  speedBefore    : Double
  speedAfter     : Double
  vxAfter        : Double
  facing         : Double
  ||| The guard is in a lift.
  riding         : Bool

||| Nothing changes while the clock stands still.
public export
frozenFrame : BodyTrans -> Bool
frozenFrame t = t.clockMoved || t.stateSame

||| A run that stays paused does not advance.
public export
pausedStill : BodyTrans -> Bool
pausedStill t = not (t.staysPaused && t.clockMoved)

||| Feet never below the floor line; grounded means on it and not falling.
public export
groundHolds : BodyTrans -> Bool
groundHolds t =
  not t.onFloor
  || (t.feet <= t.floorLine + eps
      && (not t.grounded
          || (abs (t.feet - t.floorLine) <= eps && abs t.vy <= eps)))

public export
modeChainEnd : Mode -> List (Mode, Mode) -> Maybe Mode
modeChainEnd start [] = Just start
modeChainEnd start ((from, to) :: rest) =
  if modeCode from == modeCode start && modeCode to /= modeCode from
     then modeChainEnd to rest
     else Nothing

||| The guard's state-change events chain from his mode before to his mode
||| after, and none goes from a mode to itself.
public export
modeObeys : BodyTrans -> Bool
modeObeys t = case modeChainEnd t.modeBefore t.modeLinks of
  Just end => modeCode end == modeCode t.modeAfter
  Nothing  => False

||| If the guard's speed grew, he is moving the way he faces.
public export
headingHolds : BodyTrans -> Bool
headingHolds t =
  t.riding
  || t.speedAfter <= t.speedBefore + eps
  || t.vxAfter * t.facing > 0.0

||| Owners, in the harness's order of aspects: Sim owns the player's body,
||| Ai the guard's, Persistence a snapshot step that changed something, Ui a
||| paused tick that did. A proposal, as the other assignments are.
public export
brokenByBody : BodyTrans -> List Aspect
brokenByBody t =
  (if groundHolds t && not t.playerCrossed then [] else [Sim])
  ++ (if modeObeys t && headingHolds t && not t.guardCrossed then [] else [Ai])
  ++ (if frozenFrame t || not t.snapStep then [] else [Persistence])
  ++ (if pausedStill t && (frozenFrame t || t.snapStep) then [] else [Ui])

-- Fixtures. The Rust harness carries the same rows
-- (`body_rules_match_the_idris_fixtures`).

public export
walking : BodyTrans
walking = MkBodyTrans True False False False True 100.0 100.0 True 0.0
                      False False [] Guard Guard 1.0 1.5 1.5 1.0 False

export
walkingHolds : brokenByBody ZigzagAspects.walking = []
walkingHolds = Refl

export
midJumpHolds : brokenByBody ({ feet := 80.0, grounded := False, vy := -3.0 } ZigzagAspects.walking) = []
midJumpHolds = Refl

export
modeChangeHolds : brokenByBody ({ modeLinks := [(Guard, Assess), (Assess, Pursue)], modeAfter := Pursue } ZigzagAspects.walking) = []
modeChangeHolds = Refl

export
slowingHolds : brokenByBody ({ speedAfter := 0.5, vxAfter := -0.5 } ZigzagAspects.walking) = []
slowingHolds = Refl

export
pausedTickHolds : brokenByBody ({ clockMoved := False, stateSame := True, staysPaused := True } ZigzagAspects.walking) = []
pausedTickHolds = Refl

export
offFloorIsUnchecked : brokenByBody ({ onFloor := False, feet := 500.0 } ZigzagAspects.walking) = []
offFloorIsUnchecked = Refl

export
sunkIsSim : brokenByBody ({ feet := 120.0 } ZigzagAspects.walking) = [Sim]
sunkIsSim = Refl

export
groundedInAirIsSim : brokenByBody ({ feet := 80.0, vy := -3.0 } ZigzagAspects.walking) = [Sim]
groundedInAirIsSim = Refl

export
playerThroughDoorIsSim : brokenByBody ({ playerCrossed := True } ZigzagAspects.walking) = [Sim]
playerThroughDoorIsSim = Refl

export
guardThroughDoorIsAi : brokenByBody ({ guardCrossed := True } ZigzagAspects.walking) = [Ai]
guardThroughDoorIsAi = Refl

export
modeToItselfIsAi : brokenByBody ({ modeLinks := [(Guard, Guard)] } ZigzagAspects.walking) = [Ai]
modeToItselfIsAi = Refl

export
silentModeChangeIsAi : brokenByBody ({ modeAfter := Pursue } ZigzagAspects.walking) = [Ai]
silentModeChangeIsAi = Refl

export
backwardsIsAiToo : brokenByBody ({ facing := -1.0 } ZigzagAspects.walking) = [Ai]
backwardsIsAiToo = Refl

export
ridingIsUnchecked : brokenByBody ({ facing := -1.0, riding := True } ZigzagAspects.walking) = []
ridingIsUnchecked = Refl

export
pausedButMovedIsUi : brokenByBody ({ staysPaused := True } ZigzagAspects.walking) = [Ui]
pausedButMovedIsUi = Refl

export
frozenButChangedIsUi : brokenByBody ({ clockMoved := False } ZigzagAspects.walking) = [Ui]
frozenButChangedIsUi = Refl

export
snapChangedIsPersistence : brokenByBody ({ clockMoved := False, snapStep := True } ZigzagAspects.walking) = [Persistence]
snapChangedIsPersistence = Refl

-- Events ---------------------------------------------------------------------
-- Rules on what one tick may report. The earlier rules read events to
-- classify a tick; these hold the events themselves to the commands given
-- and to the state before and after. A tick that restarts the run is held
-- only to the first rule.

||| Why an uplink was denied.
public export
data Deny = OnCooldown | NoBandwidth | VacuumFallen | NoRoute

||| Why the floor went into crisis.
public export
data Reason = Timer | Usb | Test

public export
reasonCode : Reason -> Nat
reasonCode Timer = 0
reasonCode Usb   = 1
reasonCode Test  = 2

public export
sameNats : List Nat -> List Nat -> Bool
sameNats [] [] = True
sameNats (x :: xs) (y :: ys) = x == y && sameNats xs ys
sameNats _ _ = False

||| One tick, as the event rules read it.
public export
record EventTrans where
  constructor MkEventTrans
  ||| The tick restarted the run.
  restart        : Bool
  ||| These events open a run: they are the first of a new log, or follow a
  ||| `Restarted`.
  opensRun       : Bool
  ||| The first two events of the run are `RunStarted` then `SeedAnnounced`.
  startInOrder   : Bool
  startSeed      : Nat
  announcedSeed  : Nat
  runSeed        : Nat
  ||| `RunStarted` carries the configured difficulty and reduced-motion flag.
  startConfig    : Bool
  startOutside   : Bool
  hasExterior    : Bool
  pausedBefore   : Bool
  pausedAfter    : Bool
  ||| The tick's `Paused` (True) and `Resumed` (False) events, in order.
  pauseEvents    : List Bool
  ||| Events other than `Paused`, `Resumed` and `HackerInputPaused`.
  otherEvents    : Nat
  ||| The commands the `HackerInputPaused` events name, and the tick's
  ||| commands that are hacker inputs, both in order, as codes.
  noticed        : List Nat
  hackerInputs   : List Nat
  ||| The tick's one command is an uplink, on a run neither paused nor ended.
  uplinkTick     : Bool
  ||| The kind commanded, and the kinds the uplink events name.
  commanded      : Nat
  named          : List Nat
  ||| `UplinkAction` events in the tick.
  acted          : Nat
  denials        : List Deny
  ||| The commanded kind's cooldown and cost, and the bandwidth, before.
  cdBefore       : Double
  bwBefore       : Double
  cost           : Double
  vacuumKind     : Bool
  ||| Hops carried by the tick's last `PivotOpened` or `PivotClosed`.
  lastHops       : Maybe Nat
  hopsAfter      : Nat
  ||| The objective ledger is the same after the tick as before.
  ledgerSame     : Bool
  updates        : Nat
  ||| The last `ObjectivesUpdated` carries the ledger after the tick.
  lastIsLedger   : Bool
  endedBefore    : Bool
  endedAfter     : Bool
  runEnded       : Nat
  ||| `PhaseChanged` events into the result phase.
  toResult       : Nat
  ||| Each `AlarmChanged` reports the opposite of what its alarm was.
  alarmsFlip     : Bool
  ||| The alarms sounding, followed through the events, are the state's.
  alarmsAgree    : Bool
  ||| Reasons on `CrisisBegan`, and on `PhaseChanged` into crisis, in order.
  beganReasons   : List Reason
  phaseReasons   : List Reason
  usbTaken       : Bool
  forced         : Bool
  quietRemaining : Double

||| E1. The run announces itself truly.
public export
startObeys : EventTrans -> Bool
startObeys t =
  not t.opensRun
  || (t.startInOrder
      && t.startSeed == t.runSeed
      && t.announcedSeed == t.runSeed
      && t.startConfig
      && t.startOutside == t.hasExterior)

||| E2. A paused run answers hacker inputs and does nothing else.
public export
pausedAnswers : EventTrans -> Bool
pausedAnswers t =
  not t.pausedAfter
  || (t.otherEvents == 0 && sameNats t.noticed t.hackerInputs)

public export
pauseChainEnd : Bool -> List Bool -> Maybe Bool
pauseChainEnd now [] = Just now
pauseChainEnd now (to :: rest) =
  if now == to then Nothing else pauseChainEnd to rest

||| E3. `Paused` and `Resumed` chain from the flag before to the flag after.
public export
pauseChains : EventTrans -> Bool
pauseChains t = case pauseChainEnd t.pausedBefore t.pauseEvents of
  Just end => end == t.pausedAfter
  Nothing  => False

public export
gateOpen : EventTrans -> Bool
gateOpen t = t.cdBefore <= 0.0 && t.bwBefore >= t.cost

public export
denialFits : EventTrans -> Deny -> Bool
denialFits t OnCooldown   = t.cdBefore > 0.0
denialFits t NoBandwidth  = t.cdBefore <= 0.0 && t.bwBefore < t.cost
denialFits t NoRoute      = gateOpen t
denialFits t VacuumFallen = t.vacuumKind && t.acted >= 1

||| E4. An uplink's events name its kind, and a denial names the gate that
||| closed.
public export
denialObeys : EventTrans -> Bool
denialObeys t =
  not t.uplinkTick
  || (all (\k => k == t.commanded) t.named
      && (t.acted == 0 || gateOpen t)
      && all (denialFits t) t.denials)

||| E5. A pivot event reports the session.
public export
hopsObey : EventTrans -> Bool
hopsObey t = case t.lastHops of
  Nothing => True
  Just h  => h == t.hopsAfter

||| E6. Objectives are announced when they change, and as they are.
public export
ledgerObeys : EventTrans -> Bool
ledgerObeys t =
  if t.ledgerSame then t.updates == 0 else t.updates >= 1 && t.lastIsLedger

||| E7. The end is announced once and nothing follows.
public export
endObeys : EventTrans -> Bool
endObeys t =
  (if not t.endedBefore && t.endedAfter
      then t.runEnded == 1 && t.toResult == 1
      else t.runEnded == 0 && t.toResult == 0)
  && (not t.endedBefore || t.otherEvents == 0)

||| E8. An alarm event flips the alarm.
public export
alarmObeys : EventTrans -> Bool
alarmObeys t = t.alarmsFlip && t.alarmsAgree

public export
causeFits : EventTrans -> Reason -> Bool
causeFits t Usb   = t.usbTaken
causeFits t Test  = t.forced
causeFits t Timer = not t.usbTaken && not t.forced && t.quietRemaining <= 0.0

||| E9. A crisis names its cause.
public export
causeObeys : EventTrans -> Bool
causeObeys t =
  sameNats (map ZigzagAspects.reasonCode t.beganReasons)
           (map ZigzagAspects.reasonCode t.phaseReasons)
  && all (causeFits t) t.beganReasons

||| Owners, in the harness's order of aspects. Security owns alarms; Network
||| the uplink and the session; Ai objectives and the crisis; Persistence
||| the run's identity; Ui the pause and the end. A proposal, as the others
||| are.
public export
brokenByEvents : EventTrans -> List Aspect
brokenByEvents t =
  let live = not t.restart in
  (if live && not (alarmObeys t) then [Security] else [])
  ++ (if live && not (denialObeys t && hopsObey t) then [Network] else [])
  ++ (if live && not (ledgerObeys t && causeObeys t) then [Ai] else [])
  ++ (if startObeys t then [] else [Persistence])
  ++ (if live && not (pausedAnswers t && pauseChains t && endObeys t) then [Ui] else [])

-- Fixtures. The Rust harness carries the same rows
-- (`event_rules_match_the_idris_fixtures`).

||| A tick in which nothing is reported.
public export
silent : EventTrans
silent = MkEventTrans False False False 0 0 0 False False False
                      False False [] 0 [] []
                      False 0 [] 0 [] 0.0 0.0 0.0 False
                      Nothing 0 True 0 False
                      False False 0 0 True True [] [] False False 5.0

export
silentHolds : brokenByEvents ZigzagAspects.silent = []
silentHolds = Refl

export
startHolds : brokenByEvents ({ opensRun := True, startInOrder := True, startSeed := 7, announcedSeed := 7, runSeed := 7, startConfig := True, otherEvents := 2 } ZigzagAspects.silent) = []
startHolds = Refl

export
wrongSeedIsPersistence : brokenByEvents ({ opensRun := True, startInOrder := True, startSeed := 8, announcedSeed := 7, runSeed := 7, startConfig := True, otherEvents := 2 } ZigzagAspects.silent) = [Persistence]
wrongSeedIsPersistence = Refl

export
wrongOutsideIsPersistence : brokenByEvents ({ opensRun := True, startInOrder := True, startSeed := 7, announcedSeed := 7, runSeed := 7, startConfig := True, startOutside := True, otherEvents := 2 } ZigzagAspects.silent) = [Persistence]
wrongOutsideIsPersistence = Refl

export
restartIsHeldToTheStart : brokenByEvents ({ restart := True, opensRun := True, startInOrder := False, otherEvents := 3, pausedBefore := True } ZigzagAspects.silent) = [Persistence]
restartIsHeldToTheStart = Refl

export
pausedNoticeHolds : brokenByEvents ({ pausedBefore := True, pausedAfter := True, noticed := [3], hackerInputs := [3] } ZigzagAspects.silent) = []
pausedNoticeHolds = Refl

export
pausingHolds : brokenByEvents ({ pausedAfter := True, pauseEvents := [True] } ZigzagAspects.silent) = []
pausingHolds = Refl

export
missingNoticeIsUi : brokenByEvents ({ pausedBefore := True, pausedAfter := True, hackerInputs := [3] } ZigzagAspects.silent) = [Ui]
missingNoticeIsUi = Refl

export
noticeForNothingIsUi : brokenByEvents ({ pausedBefore := True, pausedAfter := True, noticed := [9] } ZigzagAspects.silent) = [Ui]
noticeForNothingIsUi = Refl

export
busyWhilePausedIsUi : brokenByEvents ({ pausedBefore := True, pausedAfter := True, otherEvents := 1 } ZigzagAspects.silent) = [Ui]
busyWhilePausedIsUi = Refl

export
swappedPauseEventIsUi : brokenByEvents ({ pausedAfter := True, pauseEvents := [False] } ZigzagAspects.silent) = [Ui]
swappedPauseEventIsUi = Refl

export
silentPauseIsUi : brokenByEvents ({ pausedAfter := True } ZigzagAspects.silent) = [Ui]
silentPauseIsUi = Refl

export
uplinkReportHolds : brokenByEvents ({ uplinkTick := True, commanded := 2, named := [2], acted := 1, bwBefore := 30.0, cost := 20.0, otherEvents := 1 } ZigzagAspects.silent) = []
uplinkReportHolds = Refl

export
cooldownDenialHolds : brokenByEvents ({ uplinkTick := True, commanded := 2, named := [2], denials := [OnCooldown], cdBefore := 1.5, bwBefore := 30.0, cost := 20.0, otherEvents := 1 } ZigzagAspects.silent) = []
cooldownDenialHolds = Refl

export
throttledDenialHolds : brokenByEvents ({ uplinkTick := True, commanded := 2, cdBefore := 1.5 } ZigzagAspects.silent) = []
throttledDenialHolds = Refl

export
wrongGateIsNetwork : brokenByEvents ({ uplinkTick := True, commanded := 2, named := [2], denials := [NoBandwidth], cdBefore := 1.5, bwBefore := 30.0, cost := 20.0, otherEvents := 1 } ZigzagAspects.silent) = [Network]
wrongGateIsNetwork = Refl

export
wrongKindIsNetwork : brokenByEvents ({ uplinkTick := True, commanded := 2, named := [1], acted := 1, bwBefore := 30.0, cost := 20.0, otherEvents := 1 } ZigzagAspects.silent) = [Network]
wrongKindIsNetwork = Refl

export
actedThroughAGateIsNetwork : brokenByEvents ({ uplinkTick := True, commanded := 2, named := [2], acted := 1, bwBefore := 10.0, cost := 20.0, otherEvents := 1 } ZigzagAspects.silent) = [Network]
actedThroughAGateIsNetwork = Refl

export
vacuumFallenHolds : brokenByEvents ({ uplinkTick := True, commanded := 3, named := [3, 3], acted := 1, denials := [VacuumFallen], bwBefore := 30.0, cost := 20.0, vacuumKind := True, otherEvents := 2 } ZigzagAspects.silent) = []
vacuumFallenHolds = Refl

export
pivotHolds : brokenByEvents ({ lastHops := Just 1, hopsAfter := 1, otherEvents := 1 } ZigzagAspects.silent) = []
pivotHolds = Refl

export
wrongHopsIsNetwork : brokenByEvents ({ lastHops := Just 0, hopsAfter := 1, otherEvents := 1 } ZigzagAspects.silent) = [Network]
wrongHopsIsNetwork = Refl

export
ledgerChangeHolds : brokenByEvents ({ ledgerSame := False, updates := 1, lastIsLedger := True, otherEvents := 1 } ZigzagAspects.silent) = []
ledgerChangeHolds = Refl

export
repeatedUpdateIsAi : brokenByEvents ({ updates := 1, lastIsLedger := True, otherEvents := 1 } ZigzagAspects.silent) = [Ai]
repeatedUpdateIsAi = Refl

export
silentLedgerChangeIsAi : brokenByEvents ({ ledgerSame := False } ZigzagAspects.silent) = [Ai]
silentLedgerChangeIsAi = Refl

export
staleUpdateIsAi : brokenByEvents ({ ledgerSame := False, updates := 1, otherEvents := 1 } ZigzagAspects.silent) = [Ai]
staleUpdateIsAi = Refl

export
endingHolds : brokenByEvents ({ endedAfter := True, runEnded := 1, toResult := 1, otherEvents := 3 } ZigzagAspects.silent) = []
endingHolds = Refl

export
endedTwiceIsUi : brokenByEvents ({ endedAfter := True, runEnded := 2, toResult := 1, otherEvents := 4 } ZigzagAspects.silent) = [Ui]
endedTwiceIsUi = Refl

export
unannouncedEndIsUi : brokenByEvents ({ endedAfter := True } ZigzagAspects.silent) = [Ui]
unannouncedEndIsUi = Refl

export
noiseAfterTheEndIsUi : brokenByEvents ({ endedBefore := True, endedAfter := True, otherEvents := 1 } ZigzagAspects.silent) = [Ui]
noiseAfterTheEndIsUi = Refl

export
pausedAfterTheEndHolds : brokenByEvents ({ endedBefore := True, endedAfter := True, pausedAfter := True, pauseEvents := [True] } ZigzagAspects.silent) = []
pausedAfterTheEndHolds = Refl

export
alarmNotFlippedIsSecurity : brokenByEvents ({ alarmsFlip := False, otherEvents := 1 } ZigzagAspects.silent) = [Security]
alarmNotFlippedIsSecurity = Refl

export
alarmsDisagreeIsSecurity : brokenByEvents ({ alarmsAgree := False } ZigzagAspects.silent) = [Security]
alarmsDisagreeIsSecurity = Refl

export
timerCrisisHolds : brokenByEvents ({ beganReasons := [Timer], phaseReasons := [Timer], quietRemaining := 0.0, otherEvents := 3 } ZigzagAspects.silent) = []
timerCrisisHolds = Refl

export
usbCrisisHolds : brokenByEvents ({ beganReasons := [Usb], phaseReasons := [Usb], usbTaken := True, otherEvents := 4 } ZigzagAspects.silent) = []
usbCrisisHolds = Refl

export
forcedCrisisHolds : brokenByEvents ({ beganReasons := [Test], phaseReasons := [Test], forced := True, otherEvents := 3 } ZigzagAspects.silent) = []
forcedCrisisHolds = Refl

export
wrongCauseIsAi : brokenByEvents ({ beganReasons := [Usb], phaseReasons := [Usb], quietRemaining := 0.0, otherEvents := 3 } ZigzagAspects.silent) = [Ai]
wrongCauseIsAi = Refl

export
earlyTimerIsAi : brokenByEvents ({ beganReasons := [Timer], phaseReasons := [Timer], otherEvents := 3 } ZigzagAspects.silent) = [Ai]
earlyTimerIsAi = Refl

export
reasonsDisagreeIsAi : brokenByEvents ({ beganReasons := [Timer], phaseReasons := [Usb], quietRemaining := 0.0, otherEvents := 3 } ZigzagAspects.silent) = [Ai]
reasonsDisagreeIsAi = Refl

export
twoBrokenNamesBoth : brokenByEvents ({ lastHops := Just 0, hopsAfter := 1, endedAfter := True } ZigzagAspects.silent) = [Network, Ui]
twoBrokenNamesBoth = Refl
