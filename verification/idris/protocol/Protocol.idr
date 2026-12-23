module Protocol

-- Rung 1 contract for IDApTIK #286: the Rust/Elixir multiplayer
-- protocol boundary, modelled in Idris 2. Vocabulary mirrors the Rust
-- consumer (`crates/idaptik-net/src/envelope.rs`) and the Burble
-- session fabric it talks to: `net:hello` handshake with a protocol
-- version gate, per-seat strictly-increasing `seq`, lockstep `at`
-- scheduling, `net:commit` watermarks, `net:digest` cross-check and
-- `net:resync` hand-off. Session identity is (session, epoch): an
-- envelope from another session or epoch is not this session's.
--
-- Conformance, honestly: the Rust side is evidenced by golden-fixture
-- tests (`crates/idaptik-net/tests/protocol_golden.rs`) pinning the
-- same values this model states. The Elixir side lives in Burble and
-- is NOT duplicated here; its conformance evidence is Burble's own
-- gate plus the two-seat loopback/private-session checks. This model
-- alone proves neither implementation conforms.

%default total

||| A playable seat.
public export
data Role = Infiltrator | Hacker

||| Which seat may send a command (mirror of `seat_for`).
public export
data Seat = InfiltratorSeat | HackerSeat | EitherSeat

||| Seat ownership: either-seat commands may come from both seats;
||| a seat-owned command only from its seat.
public export
data MaySend : Seat -> Role -> Type where
  InfiltratorOwns : MaySend InfiltratorSeat Infiltrator
  HackerOwns      : MaySend HackerSeat Hacker
  EitherInfiltrator : MaySend EitherSeat Infiltrator
  EitherHacker      : MaySend EitherSeat Hacker

public export
hackerCannotSendInfiltratorCommand :
  MaySend InfiltratorSeat Hacker -> Void
hackerCannotSendInfiltratorCommand InfiltratorOwns impossible

public export
infiltratorCannotSendHackerCommand :
  MaySend HackerSeat Infiltrator -> Void
infiltratorCannotSendHackerCommand HackerOwns impossible

-- Control vocabulary (values of the "event" key) -----------------------

public export
helloTag : String
helloTag = "net:hello"

public export
commitTag : String
commitTag = "net:commit"

public export
digestTag : String
digestTag = "net:digest"

public export
resyncTag : String
resyncTag = "net:resync"

||| Control tags cannot collide with sim Event tags: they carry the
||| `net:` namespace prefix, and are pairwise distinct.
public export
helloIsNotCommit : Protocol.helloTag = Protocol.commitTag -> Void
-- String literals are primitive, so distinctness goes through `==`.
helloIsNotCommit same = absurd (cong (== Protocol.commitTag) same)

-- Version gate ----------------------------------------------------------

||| The lockstep protocol version inside `net:hello` (NET_PROTO).
public export
netProto : Nat
netProto = 2

||| Versions this contract accepts. Explicit, like the package
||| contract ladder (#271): widening is a deliberate act.
public export
supportedProtos : List Nat
supportedProtos = [2]

public export
acceptProto : Nat -> Bool
acceptProto p = elem p supportedProtos

||| An accepted hello speaks exactly the current protocol: a v1 batch
||| seat and a v2 live seat refuse the pairing up front.
public export
acceptedIsCurrent : {p : Nat} -> acceptProto p = True -> p = Protocol.netProto
acceptedIsCurrent {p = 0} prf = absurd prf
acceptedIsCurrent {p = 1} prf = absurd prf
acceptedIsCurrent {p = 2} prf = Refl
acceptedIsCurrent {p = S (S (S _))} prf = absurd prf

-- Hello handshake ---------------------------------------------------------

||| Mirror of the Rust `Hello` fields that decide compatibility.
public export
record Hello where
  constructor MkHello
  proto : Nat
  role : Role
  seed : Nat
  difficulty : String
  reducedMotion : Bool
  maxTicks : Nat
  commands : Nat
  rejoin : Bool

||| Seats must be playing the same run: role/commands/rejoin may
||| differ, everything else must not (mirror of `compatible_with`).
public export
data Compatible : Hello -> Hello -> Type where
  MkCompatible :
    (protoEq : a.proto = b.proto) ->
    (seedEq : a.seed = b.seed) ->
    (difficultyEq : a.difficulty = b.difficulty) ->
    (motionEq : a.reducedMotion = b.reducedMotion) ->
    (ticksEq : a.maxTicks = b.maxTicks) ->
    Compatible a b

public export
compatibleProtosEqual : Compatible a b -> a.proto = b.proto
compatibleProtosEqual (MkCompatible protoEq _ _ _ _) = protoEq

-- Envelope: seq, at, session identity -------------------------------------

||| Strictly greater, as a relation: `SeqAfter last seq` means `seq`
||| may follow `last` in one seat's stream. Duplicates and reordering
||| have no constructor.
public export
data SeqAfter : Nat -> Nat -> Type where
  NextSeq : (d : Nat) -> SeqAfter last (S (last + d))

public export
noDuplicateSeq : SeqAfter n n -> Void
noDuplicateSeq (NextSeq {last = Z} d) impossible
noDuplicateSeq (NextSeq {last = S _} d) impossible

||| A command envelope: who sent it, in which session and epoch, its
||| per-seat sequence number and its lockstep schedule tick.
public export
record Envelope where
  constructor MkEnvelope
  session : String
  epoch : String
  sender : Role
  seq : Nat
  at : Nat

||| An envelope belongs to a session only under the same session id
||| AND epoch: a recovered journal from an older epoch is a different
||| session for protocol purposes until re-admitted (#211).
public export
data InSession : String -> String -> Envelope -> Type where
  MkInSession : InSession s e (MkEnvelope s e sender seq at)

public export
foreignEpochRefused :
  InSession s e (MkEnvelope s e' sender seq at) -> e = e'
foreignEpochRefused MkInSession = Refl

-- Commit watermark ----------------------------------------------------------

||| `net:commit` watermarks only move forward per seat.
public export
data WatermarkAfter : Nat -> Nat -> Type where
  Advance : (d : Nat) -> WatermarkAfter through (through + d)

public export
watermarkNeverRetreats :
  WatermarkAfter through through' -> (d : Nat ** through' = through + d)
watermarkNeverRetreats (Advance d) = (d ** Refl)

-- Golden fixtures (mirrored by the Rust golden tests) ----------------------

||| The golden hello: infiltrator, seed 123456, proto 2.
public export
goldenHello : Hello
goldenHello = MkHello netProto Infiltrator 123456 "standard" False 3600 0 False

public export
goldenHelloAccepted : acceptProto (proto Protocol.goldenHello) = True
goldenHelloAccepted = Refl

||| The golden envelope: seq 1 scheduled at tick 30.
public export
goldenEnvelope : Envelope
goldenEnvelope = MkEnvelope "match-a" "epoch-1" Infiltrator 1 30

public export
goldenSeqFollowsZero : SeqAfter 0 (seq Protocol.goldenEnvelope)
goldenSeqFollowsZero = NextSeq 0

public export
goldenInSession : InSession "match-a" "epoch-1" Protocol.goldenEnvelope
goldenInSession = MkInSession
