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

/-- A length: not negative, and at most the limit. -/
def Length (n : Int) : Prop := 0 ≤ n ∧ n ≤ limit

/-- A place: at most the limit to either side. -/
def Position (n : Int) : Prop := -limit ≤ n ∧ n ≤ limit

/-- Something `length` long that starts at `at_` lies within the space. -/
def Inside (at_ length edge room : Int) : Prop :=
  edge ≤ at_ ∧ at_ + length ≤ edge + room

/-- What `within` returns when it returns `got`: something that fits ends up
whole within the space, and no other place within it is closer to `start`.
Something too long starts at the edge. -/
def GoodPlace (got start length edge room : Int) : Prop :=
  (length ≤ room → Inside got length edge room ∧
    ∀ other, Inside other length edge room →
      (got - start).natAbs ≤ (other - start).natAbs) ∧
  (room < length → got = edge)

/-- What `centred` returns: the space after is the space before, or one unit
more. This also holds for something longer than the space. -/
def Middle (got length edge room : Int) : Prop :=
  let before := got - edge
  let rest := edge + room - (got + length)
  rest = before ∨ rest = before + 1

def placesWindows (program : Program) : Prop :=
  (∃ id, Named program "rust-path-v1::within" id ∧
    ∀ start length edge room : Int,
      Fits start → Length length → Position edge → Length room →
      ∃ got, Fits got ∧
        Returns program id [number start, number length, number edge, number room]
          (number got) ∧
        GoodPlace got start length edge room) ∧
  (∃ id, Named program "rust-path-v1::centred" id ∧
    ∀ length edge room : Int, Length length → Position edge → Length room →
      ∃ got, Fits got ∧
        Returns program id [number length, number edge, number room] (number got) ∧
        Middle got length edge room)

/-- What Anneal must establish. Nothing is asked of callers for safety. -/
def specs : Specs := ⟨fun _ _ => True, placesWindows⟩

end Spec

end
