-- SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
-- SPDX-License-Identifier: GPL-3.0-or-later

module
prelude
public import Trusted.MirSemantics

@[expose] public section

namespace Spec

open Trusted.MirAst Trusted.MirSemantics

/-- `id` is the number Anneal gave the function called `name`. -/
def Named (program : Program) (name : String) (id : Nat) : Prop :=
  ∃ body, Trusted.MirSemantics.getElem? program.bodies id = some body ∧
    body.identity = name

/-- Given `args`, function `id` returns `result`. -/
def Returns (program : Program) (id : Nat) (args : List Val) (result : Val) : Prop :=
  Behavior (entryProgForBody program id) { args := args }
    (.returned ⟨result, ⟨[]⟩⟩)

/-- An `i32` holding the whole number `n`. -/
noncomputable def number (n : Int) : Val :=
  .scalar ⟨.i32, true, truncateBits .i32 (bvOfInt 128 n)⟩

/-- `n` fits in an `i32`. -/
def Fits (n : Int) : Prop := -2147483648 ≤ n ∧ n ≤ 2147483647

/-- `LIMIT` in the Rust code: a million points of 256 units. -/
def limit : Int := 256000000

/-- A yes or a no. -/
def flag (b : Bool) : Val := .bool b

/-- A length: not negative, and at most the limit. -/
def Length (n : Int) : Prop := 0 ≤ n ∧ n ≤ limit

/-- A place: at most the limit to either side. -/
def Position (n : Int) : Prop := -limit ≤ n ∧ n ≤ limit

/-- What `length` returns: as much as was wished for, but at most the lesser
golden share of the room, 400520 parts of 2^20 (0.381966, rounded down). When
it is less than the wish, not one unit more would fit in that share. -/
def GoodLength (got wish room : Int) : Prop :=
  got ≤ wish ∧ got * 1048576 ≤ room * 400520 ∧
  (got < wish → room * 400520 < (got + 1) * 1048576) ∧
  (0 ≤ wish → 0 ≤ got)

/-- The pinned window touches its side but for the gap. -/
def AtSide (start length edge room gap : Int) (first : Bool) : Prop :=
  if first then start - edge = gap else edge + room - (start + length) = gap

/-- The space from `rest` on, `room - length - gap` long, begins where the
window ends, or ends where the window with its gap on the far side begins. -/
def Beside (rest start length edge room gap : Int) (first : Bool) : Prop :=
  if first then rest = start + length
  else rest = edge ∧ rest + (room - length - gap) = start

/-- When the window and its two gaps fit, window and others lie within the
room, and they are apart. -/
def Shared (rest start length edge room gap : Int) : Prop :=
  length + 2 * gap ≤ room →
    edge + gap ≤ start ∧ start + length + gap ≤ edge + room ∧
    edge ≤ rest ∧ rest + (room - length - gap) ≤ edge + room ∧
    (start + length ≤ rest ∨ rest + (room - length - gap) ≤ start)

def pinsWindows (program : Program) : Prop :=
  (∃ id, Named program "rust-path-v1::pin::length" id ∧
    ∀ wish room : Int, Fits wish → Length room →
      ∃ got, Fits got ∧ Returns program id [number wish, number room] (number got) ∧
        GoodLength got wish room) ∧
  (∃ id other, Named program "rust-path-v1::pin::start" id ∧
    Named program "rust-path-v1::pin::rest" other ∧
    ∀ (length edge room gap : Int) (first : Bool),
      Length length → Position edge → Length room → Length gap →
      ∃ start rest, Fits start ∧ Fits rest ∧
        Returns program id
          [number length, number edge, number room, number gap, flag first] (number start) ∧
        Returns program other [number length, number edge, number gap, flag first]
          (number rest) ∧
        AtSide start length edge room gap first ∧
        Beside rest start length edge room gap first ∧
        Shared rest start length edge room gap)

/-- What Anneal must establish. Nothing is asked of callers for safety. -/
def specs : Specs := ⟨fun _ _ => True, pinsWindows⟩

end Spec

end
