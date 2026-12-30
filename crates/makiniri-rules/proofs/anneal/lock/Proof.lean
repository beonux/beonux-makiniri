-- SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
-- SPDX-License-Identifier: GPL-3.0-or-later

module
prelude
import Spec
public import Expected
import Anneal.MirWp
import Anneal.MirWp.V2ReturnMem
import Anneal.MirWp.V2StepShield
import Init.RCases
import Init.Omega
import Init.Tactics

namespace Proof

open Trusted.MirAst Trusted.MirSemantics Anneal.MirWp Spec

noncomputable def lockTy : EnumTy :=
  match Captured.ty_0 with | .enum e => e | _ => ⟨0, .i8, false, .scalar .i8 false, []⟩
noncomputable def eventTy : EnumTy :=
  match Captured.ty_1 with | .enum e => e | _ => ⟨0, .i8, false, .scalar .i8 false, []⟩

def hides : Lock → Bool | .open => false | _ => true
def accepts : Lock → Bool | .open | .orphan => true | _ => false
def after : Lock → Event → Lock
  | .open, .ask => .asked
  | .orphan, .ask => .retaken
  | .asked, .covered | .retaken, .covered => .held
  | .asked, .takeBack | .held, .unlock => .open
  | .held, .takeBack | .retaken, .takeBack
  | .asked, .die | .held, .die | .retaken, .die => .orphan
  | s, _ => s

/-- A run that keeps the memory gives the whole answer. -/
theorem of_run {id : Nat} {body : Body} {args : List Val} {cm : CallerMemory} {v : Val}
    {fuel : Nat} {locals : List LocalSlot}
    (hb : Trusted.MirSemantics.getElem? Captured.program.bodies id = some body)
    (adm : BodyStaticAdmittedV2 (entryProgForBody Captured.program id) body = true)
    (valid : ValidEntryArgsV2 body ⟨args, cm⟩)
    (run : ∀ post : TerminalOut → Prop,
      execStateV2 (entryProgForBody Captured.program id) fuel
        ⟨[⟨id, 0, 0, initLocalsLoop body args 0 body.locals, none, none, none⟩], cm,
          entryMemoryForArgsV2 cm ((body.locals.drop 1).take body.argumentCount) args⟩ post =
      post (.returned ⟨v, extractReturnMemoryV2 cm (entryMemoryWithCaller cm) locals⟩)) :
    WellFormedV2 (entryProgForBody Captured.program id) ⟨args, cm⟩ ∧
    BehaviorV2 (entryProgForBody Captured.program id) ⟨args, cm⟩ (.returned ⟨v, cm⟩) := by
  have init := initStateV2_ok_of_admitted (p := entryProgForBody Captured.program id) hb adm valid
  have exec : execProgV2 (entryProgForBody Captured.program id) fuel ⟨args, cm⟩
      (fun o => o = .returned ⟨v, cm⟩) := by
    unfold execProgV2
    rw [init]
    refine (run _).mpr ?_
    rw [extractReturnMemoryV2_entry_eq _ valid.1]
  have r := spec_and_behaviorV2_of_exec_eq exec
  exact ⟨r.1, r.2.1⟩

theorem lock_ok : enumAdmitted lockTy = true := rfl

/-- Function `id` runs to `v` for these arguments, whatever the caller's memory. -/
def Runs (id : Nat) (args : List Val) (v : Val) : Prop :=
  ∀ cm : CallerMemory, validCallerMemory cm = true →
    WellFormedV2 (entryProgForBody Captured.program id) ⟨args, cm⟩ ∧
    BehaviorV2 (entryProgForBody Captured.program id) ⟨args, cm⟩ (.returned ⟨v, cm⟩)

theorem hides_run (s : Lock) : Runs 0 [.enumVal lockTy s.number] (.bool (hides s)) := by
  intro cm h
  cases s <;>
  exact of_run (body := Captured.body_0) (fuel := 40) rfl rfl
    ⟨h, rfl, rfl, rfl, rfl⟩ (fun _ => rfl)

theorem accepts_run (s : Lock) : Runs 1 [.enumVal lockTy s.number] (.bool (accepts s)) := by
  intro cm h
  cases s <;>
  exact of_run (body := Captured.body_1) (fuel := 40) rfl rfl
    ⟨h, rfl, rfl, rfl, rfl⟩ (fun _ => rfl)

theorem after_run (s : Lock) (e : Event) :
    Runs 2 [.enumVal lockTy s.number, .enumVal eventTy e.number]
      (.enumVal lockTy (after s e).number) := by
  intro cm h
  cases s <;> cases e <;>
  exact of_run (body := Captured.body_2) (fuel := 80) rfl rfl
    ⟨h, rfl, rfl, rfl, rfl⟩ (fun _ => rfl)

/-! ## Every valid argument is one of the five -/

theorem a_lock {v : Val} (h : checkValV2 v (.enum lockTy) = true) :
    ∃ s : Lock, v = .enumVal lockTy s.number := by
  cases v with
  | enumVal ety n =>
    obtain ⟨_, i, e⟩ := checkVal_enum_iff.mp h
    rw [e]
    exact match i with
    | ⟨0, _⟩ => ⟨.open, rfl⟩
    | ⟨1, _⟩ => ⟨.asked, rfl⟩
    | ⟨2, _⟩ => ⟨.held, rfl⟩
    | ⟨3, _⟩ => ⟨.orphan, rfl⟩
    | ⟨4, _⟩ => ⟨.retaken, rfl⟩
    | ⟨_ + 5, l⟩ => absurd l (Nat.not_lt_of_le (Nat.le_add_left 5 _))
  | boxPtr p l => cases l <;> cases h
  | optionVal o => cases o <;> cases h
  | _ => cases h

theorem an_event {v : Val} (h : checkValV2 v (.enum eventTy) = true) :
    ∃ s : Event, v = .enumVal eventTy s.number := by
  cases v with
  | enumVal ety n =>
    obtain ⟨_, i, e⟩ := checkVal_enum_iff.mp h
    rw [e]
    exact match i with
    | ⟨0, _⟩ => ⟨.ask, rfl⟩
    | ⟨1, _⟩ => ⟨.covered, rfl⟩
    | ⟨2, _⟩ => ⟨.unlock, rfl⟩
    | ⟨3, _⟩ => ⟨.takeBack, rfl⟩
    | ⟨4, _⟩ => ⟨.die, rfl⟩
    | ⟨_ + 5, l⟩ => absurd l (Nat.not_lt_of_le (Nat.le_add_left 5 _))
  | boxPtr p l => cases l <;> cases h
  | optionVal o => cases o <;> cases h
  | _ => cases h

theorem both {a b : Bool} (h : (a && b) = true) : a = true ∧ b = true := by
  cases a <;> cases b <;> first | exact ⟨rfl, rfl⟩ | cases h

theorem one_lock {args : List Val} (h : checkArgsMatchV2 args [.enum lockTy] = true) :
    ∃ s : Lock, args = [.enumVal lockTy s.number] := by
  match args, h with
  | [v], h => obtain ⟨s, e⟩ := a_lock (both h).1; exact ⟨s, by rw [e]⟩
  | [], h => cases h
  | v :: w :: r, h => cases (both h).2

theorem lock_and_event {args : List Val}
    (h : checkArgsMatchV2 args [.enum lockTy, .enum eventTy] = true) :
    ∃ (s : Lock) (e : Event), args = [.enumVal lockTy s.number, .enumVal eventTy e.number] := by
  match args, h with
  | [v, w], h =>
    obtain ⟨s, e⟩ := a_lock (both h).1
    obtain ⟨t, f⟩ := an_event (both (both h).2).1
    exact ⟨s, t, by rw [e, f]⟩
  | [], h => cases h
  | [v], h => cases (both h).2
  | v :: w :: x :: r, h => cases (both (both h).2).2

/-! ## The rules -/

/-- Not open, and not merely asked for: only `unlock` leads out. -/
def firm : Lock → Bool | .open | .asked => false | _ => true

theorem firm_after (s : Lock) (e : Event) (h : firm s = true) (n : e ≠ .unlock) :
    firm (after s e) = true := by
  cases s <;> cases e <;> first | rfl | exact absurd rfl n | cases h

theorem firm_runs (es : List Event) : ∀ s, firm s = true →
    (∀ e, List.Mem e es → e ≠ .unlock) → firm (runs after s es) = true := by
  induction es with
  | nil => exact fun _ h _ => h
  | cons e es ih =>
    exact fun s h n => ih _ (firm_after s e h (n e (.head _))) fun f m => n f (.tail _ m)

theorem rules : Rules hides accepts after where
  shows s := by cases s <;> simp [hides]
  free s := by cases s <;> simp [accepts]
  asks s := by cases s <;> simp [accepts, after]
  opens s e := by cases s <;> cases e <;> simp [hides, after]
  stays es n := by
    have h := firm_runs es .held rfl n
    cases r : runs after .held es <;> rw [r] at h <;> first | rfl | cases h
  early s n := by cases s <;> first | rfl | exact absurd rfl n
  back s := by cases s <;> rfl

theorem follow : follows Captured.program :=
  ⟨0, ⟨_, rfl, by decide⟩, 1, ⟨_, rfl, by decide⟩, 2, ⟨_, rfl, by decide⟩,
    lockTy, eventTy, hides, accepts, after,
    fun s cm h => (hides_run s cm h).2, fun s cm h => (accepts_run s cm h).2,
    fun s e cm h => (after_run s e cm h).2, rules⟩

public theorem verify : Expected.claim := by
  refine ⟨rfl, rfl, rfl, rfl, rfl, rfl, ?_, follow⟩
  intro id body found
  match id with
  | 0 =>
    have same : Captured.body_0 = body := Option.some.inj found
    subst body
    refine ⟨rfl, rfl, fun q valid _ => ?_⟩
    obtain ⟨args, cm⟩ := q
    obtain ⟨s, e⟩ := one_lock valid.2.1
    cases e
    exact (hides_run s cm valid.1).1
  | 1 =>
    have same : Captured.body_1 = body := Option.some.inj found
    subst body
    refine ⟨rfl, rfl, fun q valid _ => ?_⟩
    obtain ⟨args, cm⟩ := q
    obtain ⟨s, e⟩ := one_lock valid.2.1
    cases e
    exact (accepts_run s cm valid.1).1
  | 2 =>
    have same : Captured.body_2 = body := Option.some.inj found
    subst body
    refine ⟨rfl, rfl, fun q valid _ => ?_⟩
    obtain ⟨args, cm⟩ := q
    obtain ⟨s, e, f⟩ := lock_and_event valid.2.1
    cases f
    exact (after_run s e cm valid.1).1
  | _ + 3 => cases found

end Proof
