module ProtocolContract

-- Rung 1 model for IDApTIK #286 (unparked 14/12/2026, after #287).
-- Target: the Rust/Elixir multiplayer protocol boundary. Grounded in
-- crates/idaptik-net/src/envelope.rs on main (38ba2b0): NET_PROTO = 2,
-- control tags net:hello / net:digest / net:commit / net:resync,
-- Hello.compatible_with, Commit watermark, per-seat "seq" envelope key.
-- Design-stage contract only: this does not prove either side conforms.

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
  (h, g : HelloCompat) -> proto h = netProto -> Not (proto g = netProto) ->
  Compatible h g -> Void
versionDriftIncompatible h g hp hg CompatRefl = hg hp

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
seqNeverRepeats (SeqStep lt) = absurd lt
