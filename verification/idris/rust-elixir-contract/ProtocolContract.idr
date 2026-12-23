module ProtocolContract

-- Rung 1 model for IDApTIK #286 (unparked 14/12/2026, after #287).
-- Target: the Rust/Elixir multiplayer protocol boundary. Grounded in
-- crates/idaptik-net/src/envelope.rs on main (38ba2b0): NET_PROTO = 2,
-- control tags net:hello / net:digest / net:commit / net:resync,
-- Hello.compatible_with, Commit watermark, per-seat "seq" envelope key.
-- Design-stage contract only: this does not prove either side conforms.

import Data.Nat

%default total

||| The lockstep protocol version inside net:hello (NET_PROTO).
public export
netProto : Nat
netProto = 2

||| A playable seat (Role, serialised lowercase).
public export
data Role = Infiltrator | Hacker

||| The two seats in a session hold different roles.
public export
data DistinctRoles : Role -> Role -> Type where
  InfiltratorHacker : DistinctRoles Infiltrator Hacker
  HackerInfiltrator : DistinctRoles Hacker Infiltrator

public export
sameRoleNotDistinct : DistinctRoles r r -> Void
sameRoleNotDistinct InfiltratorHacker impossible
sameRoleNotDistinct HackerInfiltrator impossible

||| Control vocabulary riding the relay "event" pass-through.
||| Namespaced net:* so it cannot collide with sim Event tags.
public export
data ControlTag = HelloTag | DigestTag | CommitTag | ResyncTag

||| The fields Hello.compatible_with actually compares. Role, commands,
||| rejoin and lobby fields are deliberately absent: peers differ there.
public export
record HelloCompat where
  constructor MkHelloCompat
  proto : Nat
  seed : Nat
  difficulty : String
  reducedMotion : Bool
  scenario : Maybe String
  supervised : Bool
  maxTicks : Nat

||| Two hellos are compatible exactly when their compat fields agree.
||| (compatible_with is fieldwise equality; here it is one equality.)
public export
data Compatible : HelloCompat -> HelloCompat -> Type where
  CompatRefl : Compatible h h

||| A hello at any other protocol version is never compatible with a
||| current-version hello: version drift fails closed, not silently.
public export
versionDriftIncompatible :
  (h, g : HelloCompat) -> proto h = ProtocolContract.netProto -> Not (proto g = ProtocolContract.netProto) ->
  Compatible h g -> Void
versionDriftIncompatible h h hp hg CompatRefl = hg hp

||| net:commit watermark: a seat's committed-through tick never retreats.
public export
data WatermarkAdvance : Nat -> Nat -> Type where
  Advance : LTE old new -> WatermarkAdvance old new

public export
watermarkNeverRetreats :
  WatermarkAdvance old new -> LTE old new
watermarkNeverRetreats (Advance lte) = lte

||| Envelope "seq": strictly increasing per seat; the relay drops
||| duplicates, so an equal or lower seq is not a valid next message.
public export
data NextSeq : Nat -> Nat -> Type where
  SeqStep : LT prev next -> NextSeq prev next

public export
seqNeverRepeats : NextSeq n n -> Void
seqNeverRepeats (SeqStep lt) = succNotLTEpred lt

-- Rung 2 (15/12/2026): digest + resync payloads and the conformance
-- mechanism, grounded in envelope.rs / lockstep.rs on main (128a1df).
-- Still design-stage: no conformance is proved or claimed.

||| net:digest: end-of-run cross-check. `fnv1a64` is the 16-hex-digit
||| FNV-1a digest of the serialised event log — a drift tripwire, not a
||| cryptographic integrity proof. Modelled as an opaque string: the
||| contract cares about agreement between seats, not the hash itself.
public export
record DigestMsg where
  constructor MkDigestMsg
  role : Role
  fnv1a64 : String

||| Two seats agree exactly when their digests are equal; disagreement is
||| divergence each seat can observe itself (ADR-0005 mitigation). The
||| authoritative check remains the orchestrator's byte-diff of artifacts.
public export
data DigestAgreement : DigestMsg -> DigestMsg -> Type where
  Agree : (d : DigestMsg) -> DigestAgreement d d

public export
digestMismatchDisagrees :
  (a, b : DigestMsg) -> Not (fnv1a64 a = fnv1a64 b) ->
  DigestAgreement a b -> Void
digestMismatchDisagrees a a neq (Agree a) = neq Refl

||| One committed-but-unexecuted command inside net:resync. The command
||| payload itself is sim vocabulary, modelled opaquely; the contract
||| fixes its schedule tick.
public export
record PendingCmd where
  constructor MkPendingCmd
  at : Nat
  cmd : String

||| net:resync header: the snapshot hand-off from the surviving seat to a
||| rejoining peer. Snapshot, event log and held-button tokens are opaque
||| payload here; the contract fixes the bookkeeping both sides must
||| interpret identically. `step` is executed lockstep steps (distinct
||| from snapshot tick: a paused tick consumes a step); `survivorNext` /
||| `yourNext` are the two seats' sample heads (committed through next-1).
public export
record ResyncHeader where
  constructor MkResyncHeader
  role : Role
  step : Nat
  maxSteps : Nat
  survivorNext : Nat
  yourNext : Nat
  survivorPending : List PendingCmd
  yourPending : List PendingCmd

||| Every pending command is scheduled no earlier than the resync step
||| (lockstep.rs: committed-but-unexecuted means `step <= at`).
public export
data PendingNotPast : Nat -> List PendingCmd -> Type where
  PendingNil : PendingNotPast s []
  PendingCons : LTE s (at p) -> PendingNotPast s ps ->
                PendingNotPast s (p :: ps)

||| A well-formed resync: within the step budget, and neither seat's
||| pending history reaches into already-executed steps.
public export
data ResyncWellFormed : ResyncHeader -> Type where
  MkWellFormed :
    LTE (step r) (maxSteps r) ->
    PendingNotPast (step r) (survivorPending r) ->
    PendingNotPast (step r) (yourPending r) ->
    ResyncWellFormed r

public export
resyncStepWithinBudget :
  ResyncWellFormed r -> LTE (step r) (maxSteps r)
resyncStepWithinBudget (MkWellFormed lte _ _) = lte

||| A rejoining hello (rejoin = True) expects a net:resync from the
||| *other* seat: sender and rejoiner roles are distinct, never equal.
public export
data RejoinExpectation : Role -> ResyncHeader -> Type where
  ExpectFromPeer : DistinctRoles rejoiner (role r) ->
                   RejoinExpectation rejoiner r

public export
noResyncFromSelf :
  RejoinExpectation r (MkResyncHeader r s m sn yn sp yp) -> Void
noResyncFromSelf (ExpectFromPeer distinct) = sameRoleNotDistinct distinct

||| Conformance mechanism (chosen rung 2, evidenced neither side yet):
||| shared golden fixtures — one canonical JSON payload per control tag
||| (hello/digest/commit/resync header), checked byte-for-byte by the
||| Rust side (crates/idaptik-net/tests/protocol_golden.rs already exists
||| there) and by the Burble/Elixir side when it consumes the contract.
||| Fixture values below are the model-side seeds for those payloads;
||| they are examples, not evidence either implementation emits them.
public export
exampleDigest : DigestMsg
exampleDigest = MkDigestMsg Hacker "0123456789abcdef"

public export
exampleResync : ResyncHeader
exampleResync =
  MkResyncHeader Infiltrator 40 600 41 39
    [MkPendingCmd 40 "cmd-token"] []

-- (No well-formedness proof term for the example yet: that arrives with
-- the typecheck lane, rather than a hand-counted LTE chain here.)
