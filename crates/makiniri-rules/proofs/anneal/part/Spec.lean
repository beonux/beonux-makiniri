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

/-- `n` fits in an `i64`. -/
def Fits64 (n : Int) : Prop := -9223372036854775808 ≤ n ∧ n ≤ 9223372036854775807

/-- `LIMIT` in the Rust code: a million points of 256 units. -/
def limit : Int := 256000000

/-- `FULL` in the Rust code: the whole of a way. -/
def full : Int := 4096

/-- A length: not negative, and at most the limit. -/
def Length (n : Int) : Prop := 0 ≤ n ∧ n ≤ limit

/-- How much of the way is done: none of it, all of it, or between. -/
def Far (n : Int) : Prop := 0 ≤ n ∧ n ≤ full

/-- How far a half can go at all: `max(length - stays, 0)`. -/
def room (length stays : Int) : Int := if length ≤ stays then 0 else length - stays

/-- The two halves are the whole: the second is as long as the first, or one
unit longer. -/
def Halves (first length : Int) : Prop :=
  0 ≤ first ∧ (length - first = first ∨ length - first = first + 1)

/-- What `way` computes, `gone length stays far`. -/
structure Parts (gone : Int → Int → Int → Int) : Prop where
  /-- At rest nothing has moved. -/
  rest : ∀ length stays, Length length → Length stays → gone length stays 0 = 0
  /-- At the end exactly a piece `stays` long is in sight. -/
  done : ∀ length stays, Length length → Length stays →
    gone length stays full = room length stays
  /-- Never less than that piece is in sight, and a half never goes to the
  wrong side. -/
  within : ∀ length stays far, Length length → Length stays → Far far →
    0 ≤ gone length stays far ∧ gone length stays far ≤ room length stays
  /-- A half never goes back on its way out. -/
  onward : ∀ length stays far more, Length length → Length stays → Far far → Far more →
    far ≤ more → gone length stays far ≤ gone length stays more
  /-- The answer is the exact part of the way, rounded down. -/
  exact : ∀ length stays far, Length length → Length stays → Far far →
    gone length stays far * full ≤ room length stays * far ∧
    room length stays * far < (gone length stays far + 1) * full
  /-- The product in the middle fits in an `i64`, the difference in an `i32`. -/
  noOverflow : ∀ length stays far, Length length → Length stays → Far far →
    Fits (length - stays) ∧ Fits64 ((length - stays) * far)

def partsWindows (program : Program) : Prop :=
  (∃ id, Named program "rust-path-v1::part::half" id ∧
    ∀ length : Int, Length length →
      ∃ got, Fits got ∧ Returns program id [number length] (number got) ∧
        Halves got length) ∧
  (∃ id gone, Named program "rust-path-v1::part::way" id ∧
    (∀ length stays far : Int, Length length → Length stays → Far far →
      Fits (gone length stays far) ∧
      Returns program id [number length, number stays, number far]
        (number (gone length stays far))) ∧
    Parts gone)

/-- What Anneal must establish. Nothing is asked of callers for safety. -/
def specs : Specs := ⟨fun _ _ => True, partsWindows⟩

end Spec

end
