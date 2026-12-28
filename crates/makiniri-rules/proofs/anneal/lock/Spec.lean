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

/-- Where the lock stands, in the order of the Rust type. -/
inductive Lock | «open» | asked | held | orphan | retaken

/-- What can happen, in the order of the Rust type. -/
inductive Event | ask | covered | unlock | takeBack | die

def Lock.number : Lock → Nat
  | .open => 0 | .asked => 1 | .held => 2 | .orphan => 3 | .retaken => 4

def Event.number : Event → Nat
  | .ask => 0 | .covered => 1 | .unlock => 2 | .takeBack => 3 | .die => 4

/-- The state after a list of events. -/
def runs (after : Lock → Event → Lock) : Lock → List Event → Lock
  | s, [] => s
  | s, e :: es => runs after (after s e) es

/-- What the three functions compute together. -/
structure Rules (hides accepts : Lock → Bool) (after : Lock → Event → Lock) : Prop where
  /-- Only the open state shows the desktop. -/
  shows : ∀ s, hides s = false ↔ s = .open
  /-- A program gets the lock only when none has it. -/
  free : ∀ s, accepts s = true ↔ s = .open ∨ s = .orphan
  /-- Asking changes something exactly when the program gets the lock. -/
  asks : ∀ s, after s .ask ≠ s ↔ accepts s = true
  /-- A hidden desktop opens in two ways only. -/
  opens : ∀ s e, hides s = true →
    (hides (after s e) = false ↔ (s = .held ∧ e = .unlock) ∨ (s = .asked ∧ e = .takeBack))
  /-- Once a lock is confirmed, no list of events without `unlock` shows the
  desktop, however long it is. -/
  stays : ∀ es : List Event, (∀ e, List.Mem e es → e ≠ .unlock) →
    hides (runs after .held es) = true
  /-- `unlock` does nothing before the lock is confirmed. -/
  early : ∀ s, s ≠ .held → after s .unlock = s
  /-- When the program stops, a new one can always bring the password back. -/
  back : ∀ s, after (after (after (after s .die) .ask) .covered) .unlock = .open

/-- The compiled functions follow the rules, for every state and event. -/
def follows (program : Program) : Prop :=
  ∃ idHides, Named program "rust-path-v1::lock::Lock::hides" idHides ∧
  ∃ idAccepts, Named program "rust-path-v1::lock::Lock::accepts" idAccepts ∧
  ∃ idAfter, Named program "rust-path-v1::lock::Lock::after" idAfter ∧
  ∃ (lock event : EnumTy) (hides accepts : Lock → Bool) (after : Lock → Event → Lock),
    (∀ s, Returns program idHides [.enumVal lock s.number] (.bool (hides s))) ∧
    (∀ s, Returns program idAccepts [.enumVal lock s.number] (.bool (accepts s))) ∧
    (∀ s e, Returns program idAfter [.enumVal lock s.number, .enumVal event e.number]
      (.enumVal lock (after s e).number)) ∧
    Rules hides accepts after

/-- What Anneal must establish. Nothing is asked of callers. -/
def specs : SpecsV2 := ⟨fun _ _ => True, follows⟩

end Spec

end
