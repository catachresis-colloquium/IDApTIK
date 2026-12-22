-- SPDX-License-Identifier: AGPL-3.0-or-later
-- E3 theory (Refs #296). True of any aggregator, in any language, so Agda.
--
-- No function of the arrived receipts alone can be all three of:
--   live   it passes on some list
--   veto   a bad receipt anywhere blocks
--   loss-safe  losing a receipt never turns a block into a pass
-- So a verdict needs something declared before the run (a registry of attempts).
{-# OPTIONS --safe --without-K #-}
module ReceiptLoss where

open import Agda.Builtin.Bool
open import Agda.Builtin.Equality
open import Agda.Builtin.List

data ⊥ : Set where

data _∈_ {A : Set} (x : A) : List A → Set where
  here  : ∀ {xs} → x ∈ (x ∷ xs)
  there : ∀ {y xs} → x ∈ xs → x ∈ (y ∷ xs)

module _ {Receipt : Set} (judge : List Receipt → Bool) where

  Veto : Receipt → Set
  Veto bad = ∀ xs → bad ∈ xs → judge xs ≡ false

  LossSafe : Set
  LossSafe = ∀ r xs → judge xs ≡ true → judge (r ∷ xs) ≡ true

  true≢false : ∀ {b} → b ≡ true → b ≡ false → ⊥
  true≢false refl ()

  impossible : ∀ passing bad → judge passing ≡ true → Veto bad → LossSafe → ⊥
  impossible passing bad live veto safe =
    true≢false (safe bad passing live) (veto (bad ∷ passing) here)
