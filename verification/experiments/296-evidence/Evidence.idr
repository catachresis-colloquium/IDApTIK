-- SPDX-License-Identifier: AGPL-3.0-or-later
||| E3 prototype (Refs #296): judge receipts against a registry, not against the
||| receipts that happened to arrive. Engineering properties, so Idris2.
module Evidence

import Data.List.Elem
import Decidable.Equality

%default total

||| Green carries how many items were examined. There is no bare "pass".
public export
data Outcome = Green Nat | Red | CouldNotCheck

public export
record Receipt where
  constructor MkReceipt
  check   : Nat      -- identity of the registered check (or attempt)
  outcome : Outcome
  seenRed : Bool     -- its planted fault went red, for its own reason, at this revision

public export
ok : Receipt -> Bool
ok (MkReceipt _ (Green (S _)) True) = True
ok _ = False

public export
matching : Nat -> List Receipt -> List Receipt
matching i [] = []
matching i (r :: rs) with (decEq i (check r))
  _ | Yes _ = r :: matching i rs
  _ | No _  = matching i rs

||| Exactly one receipt, and it is ok. None is not a pass; two is a conflict.
public export
settled : List Receipt -> Bool
settled [r] = ok r
settled _   = False

public export
allSettled : List Nat -> List Receipt -> Bool
allSettled [] rs = True
allSettled (i :: is) rs = settled (matching i rs) && allSettled is rs

public export
passes : (registry : List Nat) -> List Receipt -> Bool
passes [] rs = False
passes (i :: is) rs = allSettled (i :: is) rs

export
emptyRegistryCannotPass : (rs : List Receipt) -> passes [] rs = False
emptyRegistryCannotPass rs = Refl

export
zeroItemsCannotPass : (i : Nat) -> (c : Bool) -> ok (MkReceipt i (Green 0) c) = False
zeroItemsCannotPass i c = Refl

export
uncontrolledCannotPass : (i, n : Nat) -> ok (MkReceipt i (Green n) False) = False
uncontrolledCannotPass i 0 = Refl
uncontrolledCannotPass i (S k) = Refl

export
couldNotCheckCannotPass : (i : Nat) -> (c : Bool) -> ok (MkReceipt i CouldNotCheck c) = False
couldNotCheckCannotPass i c = Refl

andLeft : (a, b : Bool) -> (a && b) = True -> a = True
andLeft True b prf = Refl
andLeft False b prf = absurd prf

andRight : (a, b : Bool) -> (a && b) = True -> b = True
andRight True b prf = prf
andRight False b prf = absurd prf

andBoth : {a, b : Bool} -> a = True -> b = True -> (a && b) = True
andBoth Refl Refl = Refl

allSettledMember : (is : List Nat) -> (rs : List Receipt) -> allSettled is rs = True ->
                   Elem i is -> settled (matching i rs) = True
allSettledMember (i :: is) rs prf Here = andLeft _ _ prf
allSettledMember (j :: is) rs prf (There later) =
  allSettledMember is rs (andRight (settled (matching j rs)) _ prf) later

||| Soundness: a pass means every registered check settled.
export
passMeansEverySettled : (reg : List Nat) -> (rs : List Receipt) -> passes reg rs = True ->
                        Elem i reg -> settled (matching i rs) = True
passMeansEverySettled [] rs prf mem = absurd prf
passMeansEverySettled (j :: js) rs prf mem = allSettledMember (j :: js) rs prf mem

||| The dropped-check theorem: a registered check with no receipt blocks a pass.
export
missingCannotPass : (reg : List Nat) -> (rs : List Receipt) -> Elem i reg ->
                    matching i rs = [] -> Not (passes reg rs = True)
missingCannotPass reg rs mem none prf =
  absurd (trans (sym (cong settled none)) (passMeansEverySettled reg rs prf mem))

-- Loss safety ---------------------------------------------------------------

matchingAppend : (i : Nat) -> (xs, ys : List Receipt) ->
                 matching i (xs ++ ys) = matching i xs ++ matching i ys
matchingAppend i [] ys = Refl
matchingAppend i (x :: xs) ys with (decEq i (check x))
  _ | Yes _ = cong (x ::) (matchingAppend i xs ys)
  _ | No _  = matchingAppend i xs ys

matchingSkip : (i : Nat) -> (r : Receipt) -> (ys : List Receipt) -> Not (i = check r) ->
               matching i (r :: ys) = matching i ys
matchingSkip i r ys no with (decEq i (check r))
  _ | Yes yes = absurd (no yes)
  _ | No _    = Refl

settledStep : (i : Nat) -> (xs : List Receipt) -> (r : Receipt) -> (ys : List Receipt) ->
              matching (check r) (xs ++ ys) = [] ->
              settled (matching i (xs ++ ys)) = True ->
              settled (matching i (xs ++ r :: ys)) = True
settledStep i xs r ys only prf with (decEq i (check r))
  settledStep .(check r) xs r ys only prf | Yes Refl =
    absurd (trans (sym (cong settled only)) prf)
  settledStep i xs r ys only prf | No no =
    rewrite matchingAppend i xs (r :: ys) in
    rewrite matchingSkip i r ys no in
    rewrite sym (matchingAppend i xs ys) in prf

lossSafeAll : (is : List Nat) -> (xs : List Receipt) -> (r : Receipt) -> (ys : List Receipt) ->
              matching (check r) (xs ++ ys) = [] ->
              allSettled is (xs ++ ys) = True -> allSettled is (xs ++ r :: ys) = True
lossSafeAll [] xs r ys only prf = Refl
lossSafeAll (i :: is) xs r ys only prf =
  andBoth (settledStep i xs r ys only (andLeft _ _ prf))
          (lossSafeAll is xs r ys only (andRight (settled (matching i (xs ++ ys))) _ prf))

||| If r is the only receipt for its check, losing r never turns a non-pass into
||| a pass. Uniqueness is needed: see ReceiptLoss.agda and `retryLoss` below.
export
losingAReceiptCannotUpgrade :
  (reg : List Nat) -> (xs : List Receipt) -> (r : Receipt) -> (ys : List Receipt) ->
  matching (check r) (xs ++ ys) = [] ->
  passes reg (xs ++ ys) = True -> passes reg (xs ++ r :: ys) = True
losingAReceiptCannotUpgrade [] xs r ys only prf = absurd prf
losingAReceiptCannotUpgrade (i :: is) xs r ys only prf = lossSafeAll (i :: is) xs r ys only prf

||| The hole that remains if retries share an identity: a red and a green for
||| check 0 block, and losing the red passes. Hence: register attempts first.
export
retryLoss : ( passes [0] [MkReceipt 0 (Green 5) True, MkReceipt 0 Red True] = False
            , passes [0] [MkReceipt 0 (Green 5) True] = True )
retryLoss = (Refl, Refl)

||| Paired positive: the judge is not simply always false.
export
positiveControl : passes [0, 1] [MkReceipt 1 (Green 3) True, MkReceipt 0 (Green 33) True] = True
positiveControl = Refl
