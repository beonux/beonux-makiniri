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

noncomputable def one : SymScalar := .lit ⟨.i32, true, BitVec.ofNat 128 1⟩
noncomputable def zero : SymVal := .conc (.scalar ⟨.i32, true, BitVec.ofNat 128 0⟩)
noncomputable def parts : SymScalar := .lit ⟨.i32, false, BitVec.ofNat 128 12⟩
noncomputable def halfSym : SymScalar := .shift .shr (v 0) one
noncomputable def space : SymScalar := .binOp .sub (v 0) (v 1)
noncomputable def product : SymScalar :=
  .binOp .mul (.cast .i64 true space) (.cast .i64 true (v 2))
noncomputable def shifted : SymScalar := .shift .shr product parts
noncomputable def goneSym : SymScalar := .cast .i32 true shifted

noncomputable def args1 : List SymVal := [.scalar (v 0)]
noncomputable def args3 : List SymVal := [.scalar (v 0), .scalar (v 1), .scalar (v 2)]

noncomputable def wayTree : SymPathTree :=
  .splitBool (.cmp .le (v 0) (v 1)) (.ret (.scalar goneSym) []) (.ret zero [])

theorem run_half :
    symRunSteps Captured.body_0 60 (symEntry Captured.body_0 args1) = .ret (.scalar halfSym) := rfl

theorem run_way :
    symProgExecTree (entryProgForBody Captured.program 1) [] 90
      (symProgEntry 1 Captured.body_1 args3) = some wayTree := rfl

/-! ## What those expressions are worth -/

theorem v_eval {env : SymEnv} {i : Nat} {n : Int} (he : env i = number n) :
    (v i).eval env = num n := by
  have := symScalar_var_eval (env := env) (id := i) (w := .i32) (s := true)
    (by rw [he]; exact fits_val n)
  rw [he] at this
  exact Val.scalar.inj this

theorem sub_eval {env : SymEnv} {x y : SymScalar} {a b : Int}
    (hx : x.eval env = num a) (hy : y.eval env = num b) (ha : Fits a) (hb : Fits b) :
    (SymScalar.binOp .sub x y).eval env = num (a - b) := by
  have da := decode ha
  have db := decode hb
  unfold num at da db
  rw [SymScalar.eval, hx, hy, num, num, evalBinOpComp_eq, evalBinOp_sub_eq, da, db]
  rfl

theorem le_eval {env : SymEnv} {x y : SymScalar} {a b : Int}
    (hx : x.eval env = num a) (hy : y.eval env = num b) (ha : Fits a) (hb : Fits b) :
    (SymBool.cmp .le x y).eval env = decide (a ≤ b) := by
  have da := decode ha
  have db := decode hb
  unfold num at da db
  rw [SymBool.eval, hx, hy, num, num, evalBinOpComp_eq, (evalBinOp_cmp_eq _ _ _ _).2.2.2.1, da, db]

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

theorem wide_eval {env : SymEnv} {x : SymScalar} {m : Nat} (e : x.eval env = num (m : Int))
    (h : m < 2147483648) : (SymScalar.cast .i64 true x).eval env = big m := by
  have big128 : m < 2 ^ 128 := Nat.lt_trans h (by decide)
  rw [SymScalar.eval, e, num_nat h, evalIntToIntCastComp_eq,
    evalIntToIntCast_signed_of_nonneg _ _ _ (by rw [toNat_small big128, half32]; exact h),
    truncateBits_of_toNat_lt (by rw [toNat_small big128, mod64]; omega)]
  rfl

theorem mul_eval {env : SymEnv} {x y : SymScalar} {a b : Nat} (hx : x.eval env = big a)
    (hy : y.eval env = big b) (ha : a < 9223372036854775808) (hb : b < 9223372036854775808)
    (h : a * b < 9223372036854775808) : (SymScalar.binOp .mul x y).eval env = big (a * b) := by
  have da := big_decode ha
  have db := big_decode hb
  unfold big at da db
  rw [SymScalar.eval, hx, hy, big, big, evalBinOpComp_eq, evalBinOp_mul_eq, da, db]
  have e : (a : Int) * (b : Int) = ((a * b : Nat) : Int) := rfl
  rw [e, big_bits h]
  rfl

theorem shifted_eval {env : SymEnv} {m : Nat} (hp : product.eval env = big m)
    (h : m < 9223372036854775808) : shifted.eval env = big (m / 4096) := by
  have lit : parts.eval env = ⟨.i32, false, BitVec.ofNat 128 12⟩ := symScalar_lit_eval rfl
  have dm := big_decode h
  unfold big at dm
  have dp : decodeScalar ⟨.i32, false, BitVec.ofNat 128 12⟩ = 12 := by decide
  rw [shifted, SymScalar.eval, hp, lit, big, evalBinOpComp_eq, evalBinOp_shr_eq, dm, dp]
  have e : intShiftRight (m : Int) 12 = ((m / 4096 : Nat) : Int) :=
    congrArg Int.ofNat (Nat.shiftRight_eq_div_pow m 12)
  have s : (intEmod 12 (Int.ofNat IntWidth.i64.bitWidth)).toNat = 12 := by decide
  rw [s, e, big_bits (by omega)]
  rfl

theorem gone_eval {env : SymEnv} {m : Nat} (hs : shifted.eval env = big m)
    (h : m < 2147483648) : goneSym.eval env = num (m : Int) := by
  have big128 : m < 2 ^ 128 := Nat.lt_trans h (by decide)
  rw [goneSym, SymScalar.eval, hs, big, evalIntToIntCastComp_eq,
    evalIntToIntCast_signed_of_nonneg _ _ _ (by rw [toNat_small big128, half64]; omega),
    truncateBits_of_toNat_lt (by rw [toNat_small big128, mod32]; omega), num_nat h]

/-! ## The claims -/

/-- The answer of `way`, as a formula. -/
def gone (length stays far : Int) : Int :=
  if length ≤ stays then 0
  else (((length - stays).toNat * far.toNat / 4096 : Nat) : Int)

theorem shift_half (n : Nat) : intShiftRight (n : Int) 1 = ((n / 2 : Nat) : Int) := rfl

theorem product_small {d f : Nat} (hd : d ≤ 256000000) (hf : f ≤ 4096) :
    d * f ≤ 1048576000000 :=
  Nat.le_trans (Nat.mul_le_mul hd hf) (by decide)

theorem share_small {d f : Nat} (hf : f ≤ 4096) : d * f / 4096 ≤ d :=
  Nat.div_le_of_le_mul (by rw [Nat.mul_comm 4096 d]; exact Nat.mul_le_mul_left d hf)

theorem ok1 (a : Int) : ValidEntryArgs Captured.body_0 [number a] :=
  checkArgsMatch_cons_iff.mpr ⟨_, _, rfl, fits_val a, rfl⟩

theorem ok3 (a b c : Int) :
    ValidEntryArgs Captured.body_1 [number a, number b, number c] :=
  checkArgsMatch_cons_iff.mpr ⟨_, _, rfl, fits_val a,
  checkArgsMatch_cons_iff.mpr ⟨_, _, rfl, fits_val b,
  checkArgsMatch_cons_iff.mpr ⟨_, _, rfl, fits_val c, rfl⟩⟩⟩

theorem half_runs {n : Nat} (h : n ≤ 256000000) :
    Returns Captured.program 0 [number (n : Int)] (number ((n / 2 : Nat) : Int)) := by
  let env : SymEnv := fun _ => number (n : Int)
  have fn : Fits (n : Int) := by unfold Fits; omega
  have e0 : (v 0).eval env = num (n : Int) := v_eval rfl
  have eargs : args1.map (SymVal.eval env) = [number (n : Int)] := by
    dsimp only [args1, List.map, SymVal.eval]
    rw [e0]; rfl
  have b := (symRunSteps_entry_behavior (p := Captured.program) (defId := 0)
    rfl rfl env (by rw [eargs]; exact ok1 n) run_half).2.2.1
  rw [eargs] at b
  have o : (SymVal.scalar halfSym).eval env = number ((n / 2 : Nat) : Int) := by
    rw [← shift_half n]
    exact congrArg Val.scalar (half_eval e0 fn)
  rw [o] at b
  exact b

theorem way_runs {l s f : Int} (hl : Length l) (hs : Length s) (hf : Far f) :
    Returns Captured.program 1 [number l, number s, number f] (number (gone l s f)) := by
  unfold Length limit at hl hs
  unfold Far full at hf
  have fl : Fits l := by unfold Fits; omega
  have fs : Fits s := by unfold Fits; omega
  let env : SymEnv := fun i => match i with | 0 => number l | 1 => number s | _ => number f
  have e0 : (v 0).eval env = num l := v_eval rfl
  have e1 : (v 1).eval env = num s := v_eval rfl
  have e2 : (v 2).eval env = num f := v_eval rfl
  have eargs : args3.map (SymVal.eval env) = [number l, number s, number f] := by
    dsimp only [args3, List.map, SymVal.eval]
    rw [e0, e1, e2]; rfl
  have holds : SymTreeHolds (entryProgForBody Captured.program 1) env
      (fun x => x = number (gone l s f)) wayTree := by
    refine ⟨fun c => ⟨rfl, ?_⟩, fun c => ⟨rfl, ?_⟩⟩
    all_goals rw [le_eval e0 e1 fl fs] at c
    all_goals simp only [decide_eq_true_eq, decide_eq_false_iff_not] at c
    · have d : ((l - s).toNat : Int) = l - s := Int.toNat_of_nonneg (by omega)
      have g : (f.toNat : Int) = f := Int.toNat_of_nonneg hf.1
      have dm : (l - s).toNat ≤ 256000000 := by omega
      have gm : f.toNat ≤ 4096 := by omega
      have p := product_small dm gm
      have q := share_small (d := (l - s).toNat) gm
      have es : space.eval env = num ((l - s).toNat : Int) := by
        rw [d]; exact sub_eval e0 e1 fl fs
      have ef : (v 2).eval env = num (f.toNat : Int) := by rw [g]; exact e2
      have ep : product.eval env = big ((l - s).toNat * f.toNat) :=
        mul_eval (wide_eval es (by omega)) (wide_eval ef (by omega)) (by omega) (by omega)
          (by omega)
      rw [gone, ite_eq_right c]
      exact congrArg Val.scalar (gone_eval (shifted_eval ep (by omega)) (by omega))
    · rw [gone, ite_eq_left c]
      rfl
  have b := (symProgExecTree_entry_eq_behavior (p := Captured.program) (defId := 1)
    (body := Captured.body_1) rfl rfl env (by rw [eargs]; exact ok3 l s f) run_way holds).2.1
  rw [eargs] at b
  exact b

/-- `gone` in whole numbers that are not negative, once the half does move. -/
theorem gone_moves {l s : Int} (h : ¬ l ≤ s) (f : Int) :
    gone l s f = (((l - s).toNat * f.toNat / 4096 : Nat) : Int) := ite_eq_right h

theorem partsRules : Parts gone where
  rest l s _ _ := by
    unfold gone
    split
    · rfl
    · show (((l - s).toNat * 0 / 4096 : Nat) : Int) = 0
      rw [Nat.mul_zero, Nat.zero_div]; rfl
  done l s _ _ := by
    unfold gone room full
    split
    · rfl
    · show (((l - s).toNat * 4096 / 4096 : Nat) : Int) = l - s
      rw [Nat.mul_div_cancel _ (by decide)]
      omega
  within l s f _ _ hf := by
    unfold Far full at hf
    have q := share_small (d := (l - s).toNat) (f := f.toNat) (by omega)
    unfold gone room
    split <;> omega
  onward l s f g _ _ hf hg h := by
    unfold Far full at hf hg
    have m : (l - s).toNat * f.toNat / 4096 ≤ (l - s).toNat * g.toNat / 4096 :=
      Nat.div_le_div_right (Nat.mul_le_mul_left _ (by omega))
    unfold gone
    split <;> omega
  exact l s f _ _ hf := by
    unfold Far full at hf
    unfold gone room full
    split
    · rw [Int.zero_mul]; omega
    · have d : ((l - s).toNat : Int) = l - s := Int.toNat_of_nonneg (by omega)
      have g : (f.toNat : Int) = f := Int.toNat_of_nonneg hf.1
      have e : (l - s) * f = (((l - s).toNat * f.toNat : Nat) : Int) := by
        rw [Int.natCast_mul, d, g]
      rw [e]
      omega
  noOverflow l s f hl hs hf := by
    unfold Length limit at hl hs
    unfold Far full at hf
    refine ⟨by unfold Fits; omega, ?_⟩
    have g : (f.toNat : Int) = f := Int.toNat_of_nonneg hf.1
    have gm : f.toNat ≤ 4096 := by omega
    unfold Fits64
    rcases Int.le_total s l with c | c
    · have d : ((l - s).toNat : Int) = l - s := Int.toNat_of_nonneg (by omega)
      have e : (l - s) * f = (((l - s).toNat * f.toNat : Nat) : Int) := by
        rw [Int.natCast_mul, d, g]
      have p := product_small (d := (l - s).toNat) (by omega) gm
      rw [e]; omega
    · have d : ((s - l).toNat : Int) = s - l := Int.toNat_of_nonneg (by omega)
      have e : (l - s) * f = -(((s - l).toNat * f.toNat : Nat) : Int) := by
        rw [Int.natCast_mul, d, g, ← Int.neg_mul, Int.neg_sub]
      have p := product_small (d := (s - l).toNat) (by omega) gm
      rw [e]; omega

theorem partsAll : partsWindows Captured.program := by
  refine ⟨⟨0, ⟨_, rfl, by decide⟩, fun l hl => ?_⟩,
    ⟨1, gone, ⟨_, rfl, by decide⟩, fun l s f hl hs hf => ⟨?_, way_runs hl hs hf⟩, partsRules⟩⟩
  · obtain ⟨l0, l1⟩ := hl
    unfold limit at l1
    obtain ⟨n, rfl⟩ := Int.eq_ofNat_of_zero_le l0
    refine ⟨((n / 2 : Nat) : Int), ?_, half_runs (by omega), ?_⟩
    · unfold Fits; omega
    · unfold Halves; omega
  · have w := partsRules.within l s f hl hs hf
    unfold room at w
    unfold Length limit at hl hs
    unfold Fits
    split at w <;> omega

/-! ## No input at all makes them panic or run for ever -/

theorem half_safe : BodyVerified Captured.program 0 Captured.body_0 (fun _ => True) := by
  refine symRun_bodyVerified rfl rfl (symRunSteps_ret_symRun run_half) ?_
  intro xs valid _
  obtain ⟨a, _, rfl, ha, r⟩ := checkArgsMatch_cons_iff.mp valid
  cases checkArgsMatch_nil_iff.mp r
  let env : SymEnv := fun _ => a
  refine ⟨env, ?_⟩
  dsimp only [args1, List.map, SymVal.eval, v]
  rw [symScalar_var_eval (env := env) (id := 0) ha]

theorem way_safe : BodyVerified Captured.program 1 Captured.body_1 (fun _ => True) := by
  refine bodyVerified_of_symProgExecTree rfl rfl run_way fun xs valid _ => ?_
  obtain ⟨a, _, rfl, ha, r⟩ := checkArgsMatch_cons_iff.mp valid
  obtain ⟨b, _, rfl, hb, r⟩ := checkArgsMatch_cons_iff.mp r
  obtain ⟨c, _, rfl, hc, r⟩ := checkArgsMatch_cons_iff.mp r
  cases checkArgsMatch_nil_iff.mp r
  let env : SymEnv := fun i => match i with | 0 => a | 1 => b | _ => c
  refine ⟨env, ?_, ⟨fun _ => ⟨rfl, trivial⟩, fun _ => ⟨rfl, trivial⟩⟩⟩
  dsimp only [args3, List.map, SymVal.eval, v]
  rw [symScalar_var_eval (env := env) (id := 0) ha, symScalar_var_eval (env := env) (id := 1) hb,
    symScalar_var_eval (env := env) (id := 2) hc]
  rfl

public theorem verify : Expected.claim := by
  refine ⟨rfl, rfl, rfl, rfl, rfl, rfl, ?_, partsAll⟩
  intro id body found
  match id with
  | 0 =>
    have same : Captured.body_0 = body := Option.some.inj found
    subst body
    exact half_safe
  | 1 =>
    have same : Captured.body_1 = body := Option.some.inj found
    subst body
    exact way_safe
  | _ + 2 => cases found

end Proof
