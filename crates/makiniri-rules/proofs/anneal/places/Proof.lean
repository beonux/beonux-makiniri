-- SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
-- SPDX-License-Identifier: GPL-3.0-or-later

module
prelude
public import Expected
import Anneal.MirWp
import Anneal.MirSymExec
import Anneal.MirSymExec.SymTree
import Anneal.MirSymExecCall
import Init.Data.BitVec.Bootstrap
import Init.Data.BitVec.Lemmas
import Init.Data.Int.Order
import Init.RCases
import Init.Omega
import Init.Tactics

namespace Proof

open Trusted.MirAst Trusted.MirSemantics
open Anneal.MirWp Anneal.MirTotal Anneal.MirSymExec Anneal.MirSymExec.SymTree
  Anneal.MirSymExecCall Spec

/-! ## Whole numbers in an `i32` -/

noncomputable def num (n : Int) : ScalarVal := ⟨.i32, true, truncateBits .i32 (bvOfInt 128 n)⟩

theorem toNat_small {n : Nat} (h : n < 2 ^ 128) : (BitVec.ofNat 128 n).toNat = n := by
  rw [BitVec.toNat_ofNat]; exact Nat.mod_eq_of_lt h

theorem decode {n : Int} (h : Fits n) : decodeScalar (num n) = n := by
  obtain ⟨lo, hi⟩ := h
  cases n with
  | ofNat m =>
    have b : m < 2147483648 := by
      have : Int.ofNat m = (m : Int) := rfl
      omega
    have e : bvOfInt 128 (Int.ofNat m) = BitVec.ofNat 128 m := by
      show BitVec.ofNat 128 (Nat.mod m _) = _
      exact congrArg _ (Nat.mod_eq_of_lt (Nat.lt_trans b (by decide)))
    have t : (BitVec.ofNat 128 m).toNat = m := toNat_small (Nat.lt_trans b (by decide))
    rw [num, e, truncateBits_of_toNat_lt (by rw [t]; exact Nat.lt_trans b (by decide)),
      decodeScalar_signed_of_lt_half (by rw [t]; exact b), t]
  | negSucc m =>
    have b : m < 2147483648 := by
      have : Int.negSucc m = -((m : Int) + 1) := by omega
      omega
    have t := truncateBits_bvOfInt_negSucc_toNat .i32 m
    have s : Nat.mod m (intWidthModulus .i32) = m :=
      Nat.mod_eq_of_lt (Nat.lt_trans b (by decide))
    have w : intWidthModulus .i32 = 4294967296 := by decide
    have w2 : intWidthHalfModulus .i32 = 2147483648 := by decide
    rw [s, w] at t
    rw [num, decodeScalar_signed_of_ge_half (by rw [t, w2]; omega) (by rw [t, w]; omega), t, w]
    exact congrArg _ (by omega)

theorem fits_val (n : Int) : checkVal (number n) (.int .i32 true) = true :=
  checkVal_scalar_truncateBits .i32 true _

/-! ## What the compiled functions compute -/

noncomputable def v (i : Nat) : SymScalar := .var i .i32 true

noncomputable def lastSym : SymScalar := .binOp .sub (.binOp .add (v 2) (v 3)) (v 1)

noncomputable def tree : SymPathTree :=
  .splitBool (.cmp .lt (v 0) (v 2))
    (.splitBool (.cmp .lt lastSym (v 2))
      (.splitBool (.cmp .gt (v 0) lastSym)
        (.ret (.scalar (v 0)) []) (.ret (.scalar lastSym) []))
      (.ret (.scalar (v 2)) []))
    (.ret (.scalar (v 2)) [])

noncomputable def args4 : List SymVal := [.scalar (v 0), .scalar (v 1), .scalar (v 2), .scalar (v 3)]
noncomputable def args3 : List SymVal := [.scalar (v 0), .scalar (v 1), .scalar (v 2)]

theorem run_within :
    symProgExecTree (entryProgForBody Captured.program 0) [] 90
      (symProgEntry 0 Captured.body_0 args4) = some tree := rfl

noncomputable def one : SymScalar := .lit ⟨.i32, true, BitVec.ofNat 128 1⟩
noncomputable def midSym : SymScalar :=
  .binOp .add (v 1) (.shift .shr (.binOp .sub (v 2) (v 0)) one)

theorem run_centred :
    symRunSteps Captured.body_1 60 (symEntry Captured.body_1 args3) = .ret (.scalar midSym) := rfl

/-! ## What those expressions are worth -/

theorem v_eval {env : SymEnv} {i : Nat} {n : Int} (he : env i = number n) :
    (v i).eval env = num n := by
  have := symScalar_var_eval (env := env) (id := i) (w := .i32) (s := true)
    (by rw [he]; exact fits_val n)
  rw [he] at this
  exact Val.scalar.inj this

theorem add_eval {env : SymEnv} {x y : SymScalar} {a b : Int}
    (hx : x.eval env = num a) (hy : y.eval env = num b) (ha : Fits a) (hb : Fits b) :
    (SymScalar.binOp .add x y).eval env = num (a + b) := by
  have da := decode ha
  have db := decode hb
  unfold num at da db
  rw [SymScalar.eval, hx, hy, num, num, evalBinOpComp_eq, evalBinOp_add_eq, da, db]
  rfl

theorem sub_eval {env : SymEnv} {x y : SymScalar} {a b : Int}
    (hx : x.eval env = num a) (hy : y.eval env = num b) (ha : Fits a) (hb : Fits b) :
    (SymScalar.binOp .sub x y).eval env = num (a - b) := by
  have da := decode ha
  have db := decode hb
  unfold num at da db
  rw [SymScalar.eval, hx, hy, num, num, evalBinOpComp_eq, evalBinOp_sub_eq, da, db]
  rfl

theorem half_eval {env : SymEnv} {x : SymScalar} {a : Int}
    (hx : x.eval env = num a) (ha : Fits a) :
    (SymScalar.shift .shr x one).eval env = num (intShiftRight a 1) := by
  have da := decode ha
  have lit : one.eval env = ⟨.i32, true, BitVec.ofNat 128 1⟩ := symScalar_lit_eval rfl
  have d1 : decodeScalar ⟨.i32, true, BitVec.ofNat 128 1⟩ = 1 := by
    rw [decodeScalar_signed_of_lt_half (by rw [toNat_small (by decide)]; decide),
      toNat_small (by decide)]
    rfl
  unfold num at da
  rw [SymScalar.eval, lit, hx, num, evalBinOpComp_eq, evalBinOp_shr_eq, da, d1]
  rfl

theorem lt_eval {env : SymEnv} {x y : SymScalar} {a b : Int}
    (hx : x.eval env = num a) (hy : y.eval env = num b) (ha : Fits a) (hb : Fits b) :
    (SymBool.cmp .lt x y).eval env = decide (a < b) := by
  have da := decode ha
  have db := decode hb
  unfold num at da db
  rw [SymBool.eval, hx, hy, num, num, evalBinOpComp_eq, (evalBinOp_cmp_eq _ _ _ _).2.2.1, da, db]

theorem gt_eval {env : SymEnv} {x y : SymScalar} {a b : Int}
    (hx : x.eval env = num a) (hy : y.eval env = num b) (ha : Fits a) (hb : Fits b) :
    (SymBool.cmp .gt x y).eval env = decide (a > b) := by
  have da := decode ha
  have db := decode hb
  unfold num at da db
  rw [SymBool.eval, hx, hy, num, num, evalBinOpComp_eq,
    (evalBinOp_cmp_eq _ _ _ _).2.2.2.2.1, da, db]

theorem shift_half (a : Int) : 2 * intShiftRight a 1 ≤ a ∧ a ≤ 2 * intShiftRight a 1 + 1 := by
  cases a with
  | ofNat n =>
    have e : intShiftRight (Int.ofNat n) 1 = ((n / 2 : Nat) : Int) := rfl
    have f : Int.ofNat n = (n : Int) := rfl
    rw [e, f]; omega
  | negSucc n =>
    have e : intShiftRight (Int.negSucc n) 1 = Int.negSucc (n / 2) := rfl
    rw [e, Int.negSucc_eq, Int.negSucc_eq]; omega

/-! ## The claims -/

noncomputable def envOf (a b c d : Int) : SymEnv := fun i =>
  match i with | 0 => number a | 1 => number b | 2 => number c | _ => number d

theorem ok4 (a b c d : Int) :
    ValidEntryArgs Captured.body_0 [number a, number b, number c, number d] :=
  checkArgsMatch_cons_iff.mpr ⟨_, _, rfl, fits_val a,
  checkArgsMatch_cons_iff.mpr ⟨_, _, rfl, fits_val b,
  checkArgsMatch_cons_iff.mpr ⟨_, _, rfl, fits_val c,
  checkArgsMatch_cons_iff.mpr ⟨_, _, rfl, fits_val d, rfl⟩⟩⟩⟩

theorem ok3 (a b c : Int) :
    ValidEntryArgs Captured.body_1 [number a, number b, number c] :=
  checkArgsMatch_cons_iff.mpr ⟨_, _, rfl, fits_val a,
  checkArgsMatch_cons_iff.mpr ⟨_, _, rfl, fits_val b,
  checkArgsMatch_cons_iff.mpr ⟨_, _, rfl, fits_val c, rfl⟩⟩⟩

/-- The answer of `within`, as a formula. -/
def place (start length edge room : Int) : Int :=
  if start < edge then edge
  else if edge + room - length < edge then edge
  else if start > edge + room - length then edge + room - length
  else start

theorem within_good {s l e r : Int} (hl : Length l) (hr : Length r) :
    GoodPlace (place s l e r) s l e r := by
  obtain ⟨l0, _⟩ := hl
  obtain ⟨r0, _⟩ := hr
  unfold GoodPlace Inside place
  refine ⟨fun h => ⟨?_, fun o ho => ?_⟩, fun h => ?_⟩ <;> split <;> try split
  all_goals try split
  all_goals omega

theorem within_runs {s l e r : Int} (hs : Fits s) (hl : Length l) (he : Position e) (hr : Length r) :
    Returns Captured.program 0 [number s, number l, number e, number r]
      (number (place s l e r)) := by
  have he' := he
  unfold Position limit at he'
  have hl' := hl
  unfold Length limit at hl'
  have hr' := hr
  unfold Length limit at hr'
  have fe : Fits e := by unfold Fits; omega
  have fl : Fits l := by unfold Fits; omega
  have fr : Fits r := by unfold Fits; omega
  have fs : Fits (e + r) := by unfold Fits; omega
  have ft : Fits (e + r - l) := by unfold Fits; omega
  let env := envOf s l e r
  have e0 : (v 0).eval env = num s := v_eval rfl
  have e1 : (v 1).eval env = num l := v_eval rfl
  have e2 : (v 2).eval env = num e := v_eval rfl
  have e3 : (v 3).eval env = num r := v_eval rfl
  have el : lastSym.eval env = num (e + r - l) := sub_eval (add_eval e2 e3 fe fr) e1 fs fl
  have eargs : args4.map (SymVal.eval env) = [number s, number l, number e, number r] := by
    dsimp only [args4, List.map, SymVal.eval]
    rw [e0, e1, e2, e3]; rfl
  have holds : SymTreeHolds (entryProgForBody Captured.program 0) env
      (fun x => x = number (place s l e r)) tree := by
    refine ⟨fun c1 => ⟨fun c2 => ⟨fun c3 => ⟨rfl, ?_⟩, fun c3 => ⟨rfl, ?_⟩⟩, fun c2 => ⟨rfl, ?_⟩⟩,
      fun c1 => ⟨rfl, ?_⟩⟩
    all_goals rw [lt_eval e0 e2 hs fe] at c1
    all_goals try rw [lt_eval el e2 ft fe] at c2
    all_goals try rw [gt_eval e0 el hs ft] at c3
    all_goals simp only [decide_eq_true_eq, decide_eq_false_iff_not] at *
    · rw [place, if_neg c1, if_neg c2, if_neg c3]; exact congrArg Val.scalar e0
    · rw [place, if_neg c1, if_neg c2, if_pos c3]; exact congrArg Val.scalar el
    · rw [place, if_neg c1, if_pos c2]; exact congrArg Val.scalar e2
    · rw [place, if_pos c1]; exact congrArg Val.scalar e2
  have b := (symProgExecTree_entry_eq_behavior (p := Captured.program) (defId := 0)
    (body := Captured.body_0) rfl rfl env (by rw [eargs]; exact ok4 s l e r) run_within holds).2.1
  rw [eargs] at b
  exact b

theorem centred_runs {l e r : Int} (hl : Length l) (he : Position e) (hr : Length r) :
    Returns Captured.program 1 [number l, number e, number r]
      (number (e + intShiftRight (r - l) 1)) := by
  unfold Position limit at he
  unfold Length limit at hl hr
  have fe : Fits e := by unfold Fits; omega
  have fl : Fits l := by unfold Fits; omega
  have fr : Fits r := by unfold Fits; omega
  have fd : Fits (r - l) := by unfold Fits; omega
  have fh : Fits (intShiftRight (r - l) 1) := by
    have := shift_half (r - l)
    unfold Fits; omega
  let env := envOf l e r 0
  have e0 : (v 0).eval env = num l := v_eval rfl
  have e1 : (v 1).eval env = num e := v_eval rfl
  have e2 : (v 2).eval env = num r := v_eval rfl
  have eargs : args3.map (SymVal.eval env) = [number l, number e, number r] := by
    dsimp only [args3, List.map, SymVal.eval]
    rw [e0, e1, e2]; rfl
  have b := (symRunSteps_entry_behavior (p := Captured.program) (defId := 1)
    rfl rfl env (by rw [eargs]; exact ok3 l e r) run_centred).2.2.1
  rw [eargs] at b
  have o : (SymVal.scalar midSym).eval env = number (e + intShiftRight (r - l) 1) :=
    congrArg Val.scalar (add_eval e1 (half_eval (sub_eval e2 e0 fr fl) fd) fe fh)
  rw [o] at b
  exact b

theorem places : placesWindows Captured.program := by
  refine ⟨⟨0, ⟨_, rfl, by decide⟩, fun s l e r hs hl he hr =>
      ⟨place s l e r, ?_, within_runs hs hl he hr, within_good hl hr⟩⟩,
    ⟨1, ⟨_, rfl, by decide⟩, fun l e r hl he hr =>
      ⟨e + intShiftRight (r - l) 1, ?_, centred_runs hl he hr, ?_⟩⟩⟩
  · unfold Fits at hs
    unfold Position limit at he
    unfold Length limit at hl hr
    unfold Fits place
    split <;> try split
    all_goals try split
    all_goals omega
  · have := shift_half (r - l)
    unfold Position limit at he
    unfold Length limit at hl hr
    unfold Fits; omega
  · have := shift_half (r - l)
    unfold Middle
    dsimp only
    omega

/-- No input at all makes `within` panic or run for ever. -/
theorem within_safe : BodyVerified Captured.program 0 Captured.body_0 (fun _ => True) := by
  refine bodyVerified_of_symProgExecTree rfl rfl run_within fun xs valid _ => ?_
  obtain ⟨a, _, rfl, ha, r⟩ := checkArgsMatch_cons_iff.mp valid
  obtain ⟨b, _, rfl, hb, r⟩ := checkArgsMatch_cons_iff.mp r
  obtain ⟨c, _, rfl, hc, r⟩ := checkArgsMatch_cons_iff.mp r
  obtain ⟨d, _, rfl, hd, r⟩ := checkArgsMatch_cons_iff.mp r
  cases checkArgsMatch_nil_iff.mp r
  let env : SymEnv := fun i => match i with | 0 => a | 1 => b | 2 => c | _ => d
  refine ⟨env, ?_, ⟨fun _ => ⟨fun _ => ⟨fun _ => ⟨rfl, trivial⟩, fun _ => ⟨rfl, trivial⟩⟩,
    fun _ => ⟨rfl, trivial⟩⟩, fun _ => ⟨rfl, trivial⟩⟩⟩
  dsimp only [args4, List.map, SymVal.eval, v]
  rw [symScalar_var_eval (env := env) (id := 0) ha, symScalar_var_eval (env := env) (id := 1) hb,
    symScalar_var_eval (env := env) (id := 2) hc, symScalar_var_eval (env := env) (id := 3) hd]
  rfl

theorem centred_safe : BodyVerified Captured.program 1 Captured.body_1 (fun _ => True) := by
  refine symRun_bodyVerified rfl rfl (symRunSteps_ret_symRun run_centred) ?_
  intro xs valid _
  obtain ⟨a, _, rfl, ha, r⟩ := checkArgsMatch_cons_iff.mp valid
  obtain ⟨b, _, rfl, hb, r⟩ := checkArgsMatch_cons_iff.mp r
  obtain ⟨c, _, rfl, hc, r⟩ := checkArgsMatch_cons_iff.mp r
  cases checkArgsMatch_nil_iff.mp r
  let env : SymEnv := fun i => match i with | 0 => a | 1 => b | _ => c
  refine ⟨env, ?_⟩
  dsimp only [args3, List.map, SymVal.eval, v]
  rw [symScalar_var_eval (env := env) (id := 0) ha, symScalar_var_eval (env := env) (id := 1) hb,
    symScalar_var_eval (env := env) (id := 2) hc]
  rfl

public theorem verify : Expected.claim := by
  refine ⟨rfl, rfl, rfl, rfl, rfl, rfl, ?_, places⟩
  intro id body found
  match id with
  | 0 =>
    have same : Captured.body_0 = body := Option.some.inj found
    subst body
    exact within_safe
  | 1 =>
    have same : Captured.body_1 = body := Option.some.inj found
    subst body
    exact centred_safe
  | _ + 2 => cases found

end Proof
