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

/-- Given `args`, function `id` returns `result` and leaves the memory of the
caller as it was. -/
def Returns (program : Program) (id : Nat) (args : List Val) (result : Val) : Prop :=
  ∀ memory : CallerMemory, validCallerMemory memory = true →
    BehaviorV2 (entryProgForBody program id) ⟨args, memory⟩
      (.returned ⟨result, memory⟩)

/-- Where the permission stands, in the order of the Rust type. -/
inductive Grant | «none» | asked | working | paused

/-- What can happen, in the order of the Rust type. -/
inductive Event | ask | yes | touch | resume | «end»

def Grant.number : Grant → Nat
  | .none => 0 | .asked => 1 | .working => 2 | .paused => 3

def Event.number : Event → Nat
  | .ask => 0 | .yes => 1 | .touch => 2 | .resume => 3 | .end => 4

/-- The state after a list of events. -/
def runs (after : Grant → Event → Grant) : Grant → List Event → Grant
  | s, [] => s
  | s, e :: es => runs after (after s e) es

/-- What the four functions compute together. -/
structure Rules (works accepts : Grant → Bool) (after : Grant → Event → Grant)
    (acts : Grant → Bool → Bool → Bool → Bool) : Prop where
  /-- A program sees the desktop in one state only. -/
  sees : ∀ s, works s = true ↔ s = .working
  /-- A program that asks is heard only when none has the permission. -/
  free : ∀ s, accepts s = true ↔ s = .none
  /-- Asking changes something exactly when the program is heard. -/
  asks : ∀ s, after s .ask ≠ s ↔ accepts s = true
  /-- Two answers of the person let it work, and nothing else. -/
  begins : ∀ s e, works s = false →
    (works (after s e) = true ↔ (s = .asked ∧ e = .yes) ∨ (s = .paused ∧ e = .resume))
  /-- A program that does not work stays so through every list of events in
  which the person answers neither, however long it is. -/
  waits : ∀ (s : Grant) (es : List Event), works s = false →
    (∀ e, List.Mem e es → e ≠ .yes ∧ e ≠ .resume) → works (runs after s es) = false
  /-- When the person uses the desktop, the program sees nothing. -/
  touch : ∀ s, works (after s .touch) = false
  /-- The end is the end, in every state. -/
  ends : ∀ s, after s .end = .none
  /-- A program clicks and types only while it may see, when the person
  allowed that too, never in a closed place, and only on what it saw. -/
  acts : ∀ s uses closed same, acts s uses closed same = true ↔
    works s = true ∧ uses = true ∧ closed = false ∧ same = true

/-- The compiled functions follow the rules, for every state and event. -/
def follows (program : Program) : Prop :=
  ∃ idWorks, Named program "rust-path-v1::agent::Grant::works" idWorks ∧
  ∃ idAccepts, Named program "rust-path-v1::agent::Grant::accepts" idAccepts ∧
  ∃ idAfter, Named program "rust-path-v1::agent::Grant::after" idAfter ∧
  ∃ idActs, Named program "rust-path-v1::agent::Grant::may_act" idActs ∧
  ∃ (grant event : EnumTy) (works accepts : Grant → Bool) (after : Grant → Event → Grant)
    (acts : Grant → Bool → Bool → Bool → Bool),
    (∀ s, Returns program idWorks [.enumVal grant s.number] (.bool (works s))) ∧
    (∀ s, Returns program idAccepts [.enumVal grant s.number] (.bool (accepts s))) ∧
    (∀ s e, Returns program idAfter [.enumVal grant s.number, .enumVal event e.number]
      (.enumVal grant (after s e).number)) ∧
    (∀ s uses closed same, Returns program idActs
      [.enumVal grant s.number, .bool uses, .bool closed, .bool same]
      (.bool (acts s uses closed same))) ∧
    Rules works accepts after acts

/-- What Anneal must establish. Nothing is asked of callers. -/
def specs : SpecsV2 := ⟨fun _ _ => True, follows⟩

end Spec

end
