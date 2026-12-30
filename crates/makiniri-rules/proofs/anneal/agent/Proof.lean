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

noncomputable def grantTy : EnumTy :=
  match Captured.ty_0 with | .enum e => e | _ => ⟨0, .i8, false, .scalar .i8 false, []⟩
noncomputable def eventTy : EnumTy :=
  match Captured.ty_1 with | .enum e => e | _ => ⟨0, .i8, false, .scalar .i8 false, []⟩

def works : Grant → Bool | .working => true | _ => false
def accepts : Grant → Bool | .none => true | _ => false
def after : Grant → Event → Grant
  | .none, .ask => .asked
  | .asked, .yes | .paused, .resume => .working
  | .working, .touch => .paused
  | _, .end => .none
  | s, _ => s
def acts (s : Grant) (uses closed same : Bool) : Bool := works s && uses && !closed && same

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

theorem grant_ok : enumAdmitted grantTy = true := rfl

/-- Function `id` runs to `v` for these arguments, whatever the caller's memory. -/
def Runs (id : Nat) (args : List Val) (v : Val) : Prop :=
  ∀ cm : CallerMemory, validCallerMemory cm = true →
    WellFormedV2 (entryProgForBody Captured.program id) ⟨args, cm⟩ ∧
    BehaviorV2 (entryProgForBody Captured.program id) ⟨args, cm⟩ (.returned ⟨v, cm⟩)

theorem works_run (s : Grant) : Runs 0 [.enumVal grantTy s.number] (.bool (works s)) := by
  intro cm h
  cases s <;>
  exact of_run (body := Captured.body_0) (fuel := 40) rfl rfl
    ⟨h, rfl, rfl, rfl, rfl⟩ (fun _ => rfl)

theorem accepts_run (s : Grant) : Runs 1 [.enumVal grantTy s.number] (.bool (accepts s)) := by
  intro cm h
  cases s <;>
  exact of_run (body := Captured.body_1) (fuel := 40) rfl rfl
    ⟨h, rfl, rfl, rfl, rfl⟩ (fun _ => rfl)

theorem after_run (s : Grant) (e : Event) :
    Runs 2 [.enumVal grantTy s.number, .enumVal eventTy e.number]
      (.enumVal grantTy (after s e).number) := by
  intro cm h
  cases s <;> cases e <;>
  exact of_run (body := Captured.body_2) (fuel := 80) rfl rfl
    ⟨h, rfl, rfl, rfl, rfl⟩ (fun _ => rfl)

theorem acts_run (s : Grant) (uses closed same : Bool) :
    Runs 3 [.enumVal grantTy s.number, .bool uses, .bool closed, .bool same]
      (.bool (acts s uses closed same)) := by
  intro cm h
  cases s <;> cases uses <;> cases closed <;> cases same <;>
  exact of_run (body := Captured.body_3) (fuel := 80) rfl rfl
    ⟨h, rfl, rfl, rfl, rfl⟩ (fun _ => rfl)

/-! ## Every valid argument is one of those above -/

theorem a_grant {v : Val} (h : checkValV2 v (.enum grantTy) = true) :
    ∃ s : Grant, v = .enumVal grantTy s.number := by
  cases v with
  | enumVal ety n =>
    obtain ⟨_, i, e⟩ := checkVal_enum_iff.mp h
    rw [e]
    exact match i with
    | ⟨0, _⟩ => ⟨.none, rfl⟩
    | ⟨1, _⟩ => ⟨.asked, rfl⟩
    | ⟨2, _⟩ => ⟨.working, rfl⟩
    | ⟨3, _⟩ => ⟨.paused, rfl⟩
    | ⟨_ + 4, l⟩ => absurd l (Nat.not_lt_of_le (Nat.le_add_left 4 _))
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
    | ⟨1, _⟩ => ⟨.yes, rfl⟩
    | ⟨2, _⟩ => ⟨.touch, rfl⟩
    | ⟨3, _⟩ => ⟨.resume, rfl⟩
    | ⟨4, _⟩ => ⟨.end, rfl⟩
    | ⟨_ + 5, l⟩ => absurd l (Nat.not_lt_of_le (Nat.le_add_left 5 _))
  | boxPtr p l => cases l <;> cases h
  | optionVal o => cases o <;> cases h
  | _ => cases h

theorem a_bool {v : Val} (h : checkValV2 v .bool = true) : ∃ b : Bool, v = .bool b := by
  cases v with
  | bool b => exact ⟨b, rfl⟩
  | boxPtr p l => cases l <;> cases h
  | optionVal o => cases o <;> cases h
  | _ => cases h

theorem both {a b : Bool} (h : (a && b) = true) : a = true ∧ b = true := by
  cases a <;> cases b <;> first | exact ⟨rfl, rfl⟩ | cases h

theorem one_grant {args : List Val} (h : checkArgsMatchV2 args [.enum grantTy] = true) :
    ∃ s : Grant, args = [.enumVal grantTy s.number] := by
  match args, h with
  | [v], h => obtain ⟨s, e⟩ := a_grant (both h).1; exact ⟨s, by rw [e]⟩
  | [], h => cases h
  | v :: w :: r, h => cases (both h).2

theorem grant_and_event {args : List Val}
    (h : checkArgsMatchV2 args [.enum grantTy, .enum eventTy] = true) :
    ∃ (s : Grant) (e : Event), args = [.enumVal grantTy s.number, .enumVal eventTy e.number] := by
  match args, h with
  | [v, w], h =>
    obtain ⟨s, e⟩ := a_grant (both h).1
    obtain ⟨t, f⟩ := an_event (both (both h).2).1
    exact ⟨s, t, by rw [e, f]⟩
  | [], h => cases h
  | [v], h => cases (both h).2
  | v :: w :: x :: r, h => cases (both (both h).2).2

theorem grant_and_bools {args : List Val}
    (h : checkArgsMatchV2 args [.enum grantTy, .bool, .bool, .bool] = true) :
    ∃ (s : Grant) (a b c : Bool),
      args = [.enumVal grantTy s.number, .bool a, .bool b, .bool c] := by
  match args, h with
  | [v, w, x, y], h =>
    obtain ⟨s, e⟩ := a_grant (both h).1
    obtain ⟨a, f⟩ := a_bool (both (both h).2).1
    obtain ⟨b, g⟩ := a_bool (both (both (both h).2).2).1
    obtain ⟨c, i⟩ := a_bool (both (both (both (both h).2).2).2).1
    exact ⟨s, a, b, c, by rw [e, f, g, i]⟩
  | [], h => cases h
  | [v], h => cases (both h).2
  | [v, w], h => cases (both (both h).2).2
  | [v, w, x], h => cases (both (both (both h).2).2).2
  | v :: w :: x :: y :: z :: r, h => cases (both (both (both (both h).2).2).2).2

/-! ## The rules -/

theorem idle_after (s : Grant) (e : Event) (h : works s = false)
    (n : e ≠ .yes ∧ e ≠ .resume) : works (after s e) = false := by
  cases s <;> cases e <;>
    first | rfl | exact absurd rfl n.1 | exact absurd rfl n.2 | cases h

theorem idle_runs (es : List Event) : ∀ s, works s = false →
    (∀ e, List.Mem e es → e ≠ .yes ∧ e ≠ .resume) → works (runs after s es) = false := by
  induction es with
  | nil => exact fun _ h _ => h
  | cons e es ih =>
    exact fun s h n => ih _ (idle_after s e h (n e (.head _))) fun f m => n f (.tail _ m)

theorem rules : Rules works accepts after acts where
  sees s := by cases s <;> simp [works]
  free s := by cases s <;> simp [accepts]
  asks s := by cases s <;> simp [accepts, after]
  begins s e := by cases s <;> cases e <;> simp [works, after]
  waits s es := idle_runs es s
  touch s := by cases s <;> rfl
  ends s := by cases s <;> rfl
  acts s uses closed same := by
    cases s <;> cases uses <;> cases closed <;> cases same <;> simp [acts, works]

theorem follow : follows Captured.program :=
  ⟨0, ⟨_, rfl, by decide⟩, 1, ⟨_, rfl, by decide⟩, 2, ⟨_, rfl, by decide⟩,
    3, ⟨_, rfl, by decide⟩, grantTy, eventTy, works, accepts, after, acts,
    fun s cm h => (works_run s cm h).2, fun s cm h => (accepts_run s cm h).2,
    fun s e cm h => (after_run s e cm h).2,
    fun s a b c cm h => (acts_run s a b c cm h).2, rules⟩

public theorem verify : Expected.claim := by
  refine ⟨rfl, rfl, rfl, rfl, rfl, rfl, ?_, follow⟩
  intro id body found
  match id with
  | 0 =>
    have same : Captured.body_0 = body := Option.some.inj found
    subst body
    refine ⟨rfl, rfl, fun q valid _ => ?_⟩
    obtain ⟨args, cm⟩ := q
    obtain ⟨s, e⟩ := one_grant valid.2.1
    cases e
    exact (works_run s cm valid.1).1
  | 1 =>
    have same : Captured.body_1 = body := Option.some.inj found
    subst body
    refine ⟨rfl, rfl, fun q valid _ => ?_⟩
    obtain ⟨args, cm⟩ := q
    obtain ⟨s, e⟩ := one_grant valid.2.1
    cases e
    exact (accepts_run s cm valid.1).1
  | 2 =>
    have same : Captured.body_2 = body := Option.some.inj found
    subst body
    refine ⟨rfl, rfl, fun q valid _ => ?_⟩
    obtain ⟨args, cm⟩ := q
    obtain ⟨s, e, f⟩ := grant_and_event valid.2.1
    cases f
    exact (after_run s e cm valid.1).1
  | 3 =>
    have same : Captured.body_3 = body := Option.some.inj found
    subst body
    refine ⟨rfl, rfl, fun q valid _ => ?_⟩
    obtain ⟨args, cm⟩ := q
    obtain ⟨s, a, b, c, e⟩ := grant_and_bools valid.2.1
    cases e
    exact (acts_run s a b c cm valid.1).1
  | _ + 4 => cases found

end Proof
