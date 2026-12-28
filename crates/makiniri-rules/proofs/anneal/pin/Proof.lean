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
import Init.SimpLemmas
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

noncomputable def share : SymScalar := .lit ⟨.i64, true, BitVec.ofNat 128 400520⟩
noncomputable def parts : SymScalar := .lit ⟨.i32, false, BitVec.ofNat 128 20⟩
noncomputable def wide : SymScalar := .cast .i64 true (v 1)
noncomputable def product : SymScalar := .binOp .mul wide share
noncomputable def shifted : SymScalar := .shift .shr product parts
noncomputable def most : SymScalar := .cast .i32 true shifted

noncomputable def args2 : List SymVal := [.scalar (v 0), .scalar (v 1)]
noncomputable def args5 : List SymVal :=
  [.scalar (v 0), .scalar (v 1), .scalar (v 2), .scalar (v 3), .bool (.var 4)]
noncomputable def args4 : List SymVal := [.scalar (v 0), .scalar (v 1), .scalar (v 2), .bool (.var 3)]

noncomputable def lengthTree : SymPathTree :=
  .splitBool (.cmp .lt (v 0) most) (.ret (.scalar most) []) (.ret (.scalar (v 0)) [])

noncomputable def near : SymScalar := .binOp .add (v 1) (v 3)
noncomputable def far : SymScalar :=
  .binOp .sub (.binOp .sub (.binOp .add (v 1) (v 2)) (v 3)) (v 0)
noncomputable def startTree : SymPathTree :=
  .splitBool (.var 4) (.ret (.scalar far) []) (.ret (.scalar near) [])

noncomputable def after : SymScalar := .binOp .add (.binOp .add (v 1) (v 2)) (v 0)
noncomputable def restTree : SymPathTree :=
  .splitBool (.var 3) (.ret (.scalar (v 1)) []) (.ret (.scalar after) [])

theorem run_length :
    symProgExecTree (entryProgForBody Captured.program 0) [] 90
      (symProgEntry 0 Captured.body_0 args2) = some lengthTree := rfl

theorem run_start :
    symProgExecTree (entryProgForBody Captured.program 1) [] 90
      (symProgEntry 1 Captured.body_1 args5) = some startTree := rfl

theorem run_rest :
    symProgExecTree (entryProgForBody Captured.program 2) [] 90
      (symProgEntry 2 Captured.body_2 args4) = some restTree := rfl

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

theorem lt_eval {env : SymEnv} {x y : SymScalar} {a b : Int}
    (hx : x.eval env = num a) (hy : y.eval env = num b) (ha : Fits a) (hb : Fits b) :
    (SymBool.cmp .lt x y).eval env = decide (a < b) := by
  have da := decode ha
  have db := decode hb
  unfold num at da db
  rw [SymBool.eval, hx, hy, num, num, evalBinOpComp_eq, (evalBinOp_cmp_eq _ _ _ _).2.2.1, da, db]

/-! ## The step through an `i64` -/

/-- An `i64` holding the natural number `m`. -/
noncomputable def big (m : Nat) : ScalarVal := ⟨.i64, true, BitVec.ofNat 128 m⟩

theorem half64 : intWidthHalfModulus .i64 = 9223372036854775808 := by decide
theorem half32 : intWidthHalfModulus .i32 = 2147483648 := by decide
theorem mod64 : intWidthModulus .i64 = 18446744073709551616 := by decide
theorem mod32 : intWidthModulus .i32 = 4294967296 := by decide

theorem bits_nat (m : Nat) (h : m < 2 ^ 128) : bvOfInt 128 (m : Int) = BitVec.ofNat 128 m := by
  show BitVec.ofNat 128 (Nat.mod m _) = _
  exact congrArg _ (Nat.mod_eq_of_lt h)

theorem num_nat {m : Nat} (h : m < 2147483648) : num (m : Int) = ⟨.i32, true, BitVec.ofNat 128 m⟩ := by
  have big128 : m < 2 ^ 128 := Nat.lt_trans h (by decide)
  rw [num, bits_nat m big128, truncateBits_of_toNat_lt]
  rw [toNat_small big128, mod32]; omega

theorem big_decode {m : Nat} (h : m < 9223372036854775808) : decodeScalar (big m) = (m : Int) := by
  have s := toNat_small (Nat.lt_trans h (by decide))
  rw [big, decodeScalar_signed_of_lt_half (by rw [s, half64]; exact h), s]
  rfl

theorem big_bits {m : Nat} (h : m < 9223372036854775808) :
    truncateBits .i64 (bvOfInt 128 (m : Int)) = BitVec.ofNat 128 m := by
  have big128 : m < 2 ^ 128 := Nat.lt_trans h (by decide)
  rw [bits_nat m big128, truncateBits_of_toNat_lt]
  rw [toNat_small big128, mod64]; omega

theorem wide_eval {env : SymEnv} {m : Nat} (he : env 1 = number (m : Int)) (h : m < 2147483648) :
    wide.eval env = big m := by
  have e := v_eval he
  have big128 : m < 2 ^ 128 := Nat.lt_trans h (by decide)
  rw [wide, SymScalar.eval, e, num_nat h, evalIntToIntCastComp_eq,
    evalIntToIntCast_signed_of_nonneg _ _ _ (by rw [toNat_small big128, half32]; exact h),
    truncateBits_of_toNat_lt (by rw [toNat_small big128, mod64]; omega)]
  rfl

theorem product_eval {env : SymEnv} {m : Nat} (hw : wide.eval env = big m)
    (h : m * 400520 < 9223372036854775808) : product.eval env = big (m * 400520) := by
  have lit : share.eval env = big 400520 := symScalar_lit_eval rfl
  have dm := big_decode (m := m) (by omega)
  have ds := big_decode (m := 400520) (by decide)
  unfold big at dm ds
  rw [product, SymScalar.eval, hw, lit, big, big, evalBinOpComp_eq, evalBinOp_mul_eq, dm, ds]
  have e : (m : Int) * ((400520 : Nat) : Int) = ((m * 400520 : Nat) : Int) := by omega
  rw [e, big_bits h]
  rfl

theorem shifted_eval {env : SymEnv} {m : Nat} (hp : product.eval env = big m)
    (h : m < 9223372036854775808) : shifted.eval env = big (m / 1048576) := by
  have lit : parts.eval env = ⟨.i32, false, BitVec.ofNat 128 20⟩ := symScalar_lit_eval rfl
  have dm := big_decode h
  unfold big at dm
  have dp : decodeScalar ⟨.i32, false, BitVec.ofNat 128 20⟩ = 20 := by decide
  rw [shifted, SymScalar.eval, hp, lit, big, evalBinOpComp_eq, evalBinOp_shr_eq, dm, dp]
  have e : intShiftRight (m : Int) 20 = ((m / 1048576 : Nat) : Int) :=
    congrArg Int.ofNat (Nat.shiftRight_eq_div_pow m 20)
  have s : (intEmod 20 (Int.ofNat IntWidth.i64.bitWidth)).toNat = 20 := by decide
  rw [s, e, big_bits (by omega)]
  rfl

theorem most_eval {env : SymEnv} {m : Nat} (hs : shifted.eval env = big m)
    (h : m < 2147483648) : most.eval env = num (m : Int) := by
  have big128 : m < 2 ^ 128 := Nat.lt_trans h (by decide)
  rw [most, SymScalar.eval, hs, big, evalIntToIntCastComp_eq,
    evalIntToIntCast_signed_of_nonneg _ _ _ (by rw [toNat_small big128, half64]; omega),
    truncateBits_of_toNat_lt (by rw [toNat_small big128, mod32]; omega), num_nat h]

/-! ## The claims -/

noncomputable def envOf (a b c d : Int) (e : Val) : SymEnv := fun i =>
  match i with | 0 => number a | 1 => number b | 2 => number c | 3 => number d | _ => e

theorem ok2 (a b : Int) : ValidEntryArgs Captured.body_0 [number a, number b] :=
  checkArgsMatch_cons_iff.mpr ⟨_, _, rfl, fits_val a,
  checkArgsMatch_cons_iff.mpr ⟨_, _, rfl, fits_val b, rfl⟩⟩

theorem ok5 (a b c d : Int) (e : Bool) :
    ValidEntryArgs Captured.body_1 [number a, number b, number c, number d, flag e] :=
  checkArgsMatch_cons_iff.mpr ⟨_, _, rfl, fits_val a,
  checkArgsMatch_cons_iff.mpr ⟨_, _, rfl, fits_val b,
  checkArgsMatch_cons_iff.mpr ⟨_, _, rfl, fits_val c,
  checkArgsMatch_cons_iff.mpr ⟨_, _, rfl, fits_val d,
  checkArgsMatch_cons_iff.mpr ⟨_, _, rfl, rfl, rfl⟩⟩⟩⟩⟩

theorem ok4 (a b c : Int) (e : Bool) :
    ValidEntryArgs Captured.body_2 [number a, number b, number c, flag e] :=
  checkArgsMatch_cons_iff.mpr ⟨_, _, rfl, fits_val a,
  checkArgsMatch_cons_iff.mpr ⟨_, _, rfl, fits_val b,
  checkArgsMatch_cons_iff.mpr ⟨_, _, rfl, fits_val c,
  checkArgsMatch_cons_iff.mpr ⟨_, _, rfl, rfl, rfl⟩⟩⟩⟩

/-- The answer of `length`, as a formula. -/
def pinned (wish : Int) (room : Nat) : Int :=
  if wish < ((room * 400520 / 1048576 : Nat) : Int) then wish
  else ((room * 400520 / 1048576 : Nat) : Int)

theorem length_runs {w : Int} {r : Nat} (hw : Fits w) (hr : r ≤ 256000000) :
    Returns Captured.program 0 [number w, number (r : Int)] (number (pinned w r)) := by
  let env := envOf w r 0 0 (flag false)
  have e0 : (v 0).eval env = num w := v_eval rfl
  have e1 : (v 1).eval env = num (r : Int) := v_eval rfl
  have em : most.eval env = num ((r * 400520 / 1048576 : Nat) : Int) :=
    most_eval (shifted_eval (product_eval (wide_eval rfl (by omega)) (by omega)) (by omega))
      (by omega)
  have fm : Fits ((r * 400520 / 1048576 : Nat) : Int) := by unfold Fits; omega
  have eargs : args2.map (SymVal.eval env) = [number w, number (r : Int)] := by
    dsimp only [args2, List.map, SymVal.eval]
    rw [e0, e1]; rfl
  have holds : SymTreeHolds (entryProgForBody Captured.program 0) env
      (fun x => x = number (pinned w r)) lengthTree := by
    refine ⟨fun c => ⟨rfl, ?_⟩, fun c => ⟨rfl, ?_⟩⟩
    all_goals rw [lt_eval e0 em hw fm] at c
    all_goals simp only [decide_eq_true_eq, decide_eq_false_iff_not] at c
    · rw [pinned, ite_eq_right c]; exact congrArg Val.scalar em
    · rw [pinned, ite_eq_left c]; exact congrArg Val.scalar e0
  have b := (symProgExecTree_entry_eq_behavior (p := Captured.program) (defId := 0)
    (body := Captured.body_0) rfl rfl env (by rw [eargs]; exact ok2 w r) run_length holds).2.1
  rw [eargs] at b
  exact b

/-- The answers of `start` and `rest`, as formulas. -/
def startAt (l e r g : Int) (first : Bool) : Int :=
  if first = true then e + g else e + r - g - l

def restAt (l e g : Int) (first : Bool) : Int :=
  if first = true then e + g + l else e

theorem start_runs {l e r g : Int} (hl : Length l) (he : Position e) (hr : Length r)
    (hg : Length g) (first : Bool) :
    Returns Captured.program 1 [number l, number e, number r, number g, flag first]
      (number (startAt l e r g first)) := by
  unfold Position limit at he
  unfold Length limit at hl hr hg
  have fl : Fits l := by unfold Fits; omega
  have fe : Fits e := by unfold Fits; omega
  have fr : Fits r := by unfold Fits; omega
  have fg : Fits g := by unfold Fits; omega
  have f1 : Fits (e + r) := by unfold Fits; omega
  have f2 : Fits (e + r - g) := by unfold Fits; omega
  let env := envOf l e r g (flag first)
  have e0 : (v 0).eval env = num l := v_eval rfl
  have e1 : (v 1).eval env = num e := v_eval rfl
  have e2 : (v 2).eval env = num r := v_eval rfl
  have e3 : (v 3).eval env = num g := v_eval rfl
  have en : near.eval env = num (e + g) := add_eval e1 e3 fe fg
  have ef : far.eval env = num (e + r - g - l) :=
    sub_eval (sub_eval (add_eval e1 e2 fe fr) e3 f1 fg) e0 f2 fl
  have eargs : args5.map (SymVal.eval env) =
      [number l, number e, number r, number g, flag first] := by
    dsimp only [args5, List.map, SymVal.eval]
    rw [e0, e1, e2, e3]; rfl
  have holds : SymTreeHolds (entryProgForBody Captured.program 1) env
      (fun x => x = number (startAt l e r g first)) startTree := by
    refine ⟨fun c => ⟨rfl, ?_⟩, fun c => ⟨rfl, ?_⟩⟩
    all_goals have c : first = _ := c
    all_goals subst c
    · exact congrArg Val.scalar ef
    · exact congrArg Val.scalar en
  have b := (symProgExecTree_entry_eq_behavior (p := Captured.program) (defId := 1)
    (body := Captured.body_1) rfl rfl env (by rw [eargs]; exact ok5 l e r g first)
    run_start holds).2.1
  rw [eargs] at b
  exact b

theorem rest_runs {l e g : Int} (hl : Length l) (he : Position e) (hg : Length g)
    (first : Bool) :
    Returns Captured.program 2 [number l, number e, number g, flag first]
      (number (restAt l e g first)) := by
  unfold Position limit at he
  unfold Length limit at hl hg
  have fl : Fits l := by unfold Fits; omega
  have fe : Fits e := by unfold Fits; omega
  have fg : Fits g := by unfold Fits; omega
  have f1 : Fits (e + g) := by unfold Fits; omega
  let env : SymEnv := fun i =>
    match i with | 0 => number l | 1 => number e | 2 => number g | _ => flag first
  have e0 : (v 0).eval env = num l := v_eval rfl
  have e1 : (v 1).eval env = num e := v_eval rfl
  have e2 : (v 2).eval env = num g := v_eval rfl
  have ea : after.eval env = num (e + g + l) := add_eval (add_eval e1 e2 fe fg) e0 f1 fl
  have eargs : args4.map (SymVal.eval env) = [number l, number e, number g, flag first] := by
    dsimp only [args4, List.map, SymVal.eval]
    rw [e0, e1, e2]; rfl
  have holds : SymTreeHolds (entryProgForBody Captured.program 2) env
      (fun x => x = number (restAt l e g first)) restTree := by
    refine ⟨fun c => ⟨rfl, ?_⟩, fun c => ⟨rfl, ?_⟩⟩
    all_goals have c : first = _ := c
    all_goals subst c
    · exact congrArg Val.scalar e1
    · exact congrArg Val.scalar ea
  have b := (symProgExecTree_entry_eq_behavior (p := Captured.program) (defId := 2)
    (body := Captured.body_2) rfl rfl env (by rw [eargs]; exact ok4 l e g first)
    run_rest holds).2.1
  rw [eargs] at b
  exact b

theorem pins : pinsWindows Captured.program := by
  refine ⟨⟨0, ⟨_, rfl, by decide⟩, fun w r hw hr => ?_⟩,
    ⟨1, 2, ⟨_, rfl, by decide⟩, ⟨_, rfl, by decide⟩, fun l e r g first hl he hr hg =>
      ⟨startAt l e r g first, restAt l e g first, ?_, ?_, start_runs hl he hr hg first,
        rest_runs hl he hg first, ?_, ?_, ?_⟩⟩⟩
  · obtain ⟨r0, r1⟩ := hr
    unfold limit at r1
    obtain ⟨n, rfl⟩ := Int.eq_ofNat_of_zero_le r0
    refine ⟨pinned w n, ?_, length_runs hw (by omega), ?_⟩
    · unfold Fits at hw
      unfold Fits pinned
      split <;> omega
    · unfold GoodLength pinned
      split <;> refine ⟨?_, ?_, ?_, ?_⟩ <;> omega
  all_goals unfold Position limit at he
  all_goals unfold Length limit at hl hr hg
  · unfold Fits startAt; cases first <;> simp only [ite_true, ite_false, Bool.false_eq_true] <;> omega
  · unfold Fits restAt; cases first <;> simp only [ite_true, ite_false, Bool.false_eq_true] <;> omega
  · unfold AtSide startAt; cases first <;> simp only [ite_true, ite_false, Bool.false_eq_true] <;> omega
  · unfold Beside startAt restAt
    cases first <;> simp only [ite_true, ite_false, Bool.false_eq_true, true_and] <;> omega
  · unfold Shared startAt restAt
    cases first <;> simp only [ite_true, ite_false, Bool.false_eq_true] <;> omega

/-! ## No input at all makes them panic or run for ever -/

theorem length_safe : BodyVerified Captured.program 0 Captured.body_0 (fun _ => True) := by
  refine bodyVerified_of_symProgExecTree rfl rfl run_length fun xs valid _ => ?_
  obtain ⟨a, _, rfl, ha, r⟩ := checkArgsMatch_cons_iff.mp valid
  obtain ⟨b, _, rfl, hb, r⟩ := checkArgsMatch_cons_iff.mp r
  cases checkArgsMatch_nil_iff.mp r
  let env : SymEnv := fun i => match i with | 0 => a | _ => b
  refine ⟨env, ?_, ⟨fun _ => ⟨rfl, trivial⟩, fun _ => ⟨rfl, trivial⟩⟩⟩
  dsimp only [args2, List.map, SymVal.eval, v]
  rw [symScalar_var_eval (env := env) (id := 0) ha, symScalar_var_eval (env := env) (id := 1) hb]
  rfl

theorem start_safe : BodyVerified Captured.program 1 Captured.body_1 (fun _ => True) := by
  refine bodyVerified_of_symProgExecTree rfl rfl run_start fun xs valid _ => ?_
  obtain ⟨a, _, rfl, ha, r⟩ := checkArgsMatch_cons_iff.mp valid
  obtain ⟨b, _, rfl, hb, r⟩ := checkArgsMatch_cons_iff.mp r
  obtain ⟨c, _, rfl, hc, r⟩ := checkArgsMatch_cons_iff.mp r
  obtain ⟨d, _, rfl, hd, r⟩ := checkArgsMatch_cons_iff.mp r
  obtain ⟨e, _, rfl, he, r⟩ := checkArgsMatch_cons_iff.mp r
  cases checkArgsMatch_nil_iff.mp r
  obtain ⟨f, rfl⟩ := checkVal_bool_iff.mp he
  let env : SymEnv := fun i => match i with | 0 => a | 1 => b | 2 => c | 3 => d | _ => .bool f
  refine ⟨env, ?_, ⟨fun _ => ⟨rfl, trivial⟩, fun _ => ⟨rfl, trivial⟩⟩⟩
  dsimp only [args5, List.map, SymVal.eval, v]
  rw [symScalar_var_eval (env := env) (id := 0) ha, symScalar_var_eval (env := env) (id := 1) hb,
    symScalar_var_eval (env := env) (id := 2) hc, symScalar_var_eval (env := env) (id := 3) hd]
  rfl

theorem rest_safe : BodyVerified Captured.program 2 Captured.body_2 (fun _ => True) := by
  refine bodyVerified_of_symProgExecTree rfl rfl run_rest fun xs valid _ => ?_
  obtain ⟨a, _, rfl, ha, r⟩ := checkArgsMatch_cons_iff.mp valid
  obtain ⟨b, _, rfl, hb, r⟩ := checkArgsMatch_cons_iff.mp r
  obtain ⟨c, _, rfl, hc, r⟩ := checkArgsMatch_cons_iff.mp r
  obtain ⟨e, _, rfl, he, r⟩ := checkArgsMatch_cons_iff.mp r
  cases checkArgsMatch_nil_iff.mp r
  obtain ⟨f, rfl⟩ := checkVal_bool_iff.mp he
  let env : SymEnv := fun i => match i with | 0 => a | 1 => b | 2 => c | _ => .bool f
  refine ⟨env, ?_, ⟨fun _ => ⟨rfl, trivial⟩, fun _ => ⟨rfl, trivial⟩⟩⟩
  dsimp only [args4, List.map, SymVal.eval, v]
  rw [symScalar_var_eval (env := env) (id := 0) ha, symScalar_var_eval (env := env) (id := 1) hb,
    symScalar_var_eval (env := env) (id := 2) hc]
  rfl

public theorem verify : Expected.claim := by
  refine ⟨rfl, rfl, rfl, rfl, rfl, rfl, ?_, pins⟩
  intro id body found
  match id with
  | 0 =>
    have same : Captured.body_0 = body := Option.some.inj found
    subst body
    exact length_safe
  | 1 =>
    have same : Captured.body_1 = body := Option.some.inj found
    subst body
    exact start_safe
  | 2 =>
    have same : Captured.body_2 = body := Option.some.inj found
    subst body
    exact rest_safe
  | _ + 3 => cases found

end Proof
