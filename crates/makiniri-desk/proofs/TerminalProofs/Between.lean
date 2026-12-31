-- SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
-- SPDX-License-Identifier: GPL-3.0-or-later

/-!
# A window on its way is always between the goals it had

`motion.rs` adds a step for each new goal, and the steps before it go on. The
place is the last goal, and of each step what is `left` of it. Here `left`
counts from 0 to `whole`, so the place is counted in parts of `whole` too.

What the proof takes for given, and tests in `motion.rs` look at: an older
step has no more left than a newer one, and none has more than the whole way.
Rust counts with `f64` and rounds at the end; the proof is about whole
numbers.
-/

namespace Between

/-- A step: the goal it led to, and how much of it is left. -/
structure Step where
  goal : Int
  left : Int

/-- The place, `whole` times: from the goal `at`, along the steps, the oldest
first. -/
def place (whole : Int) (at_ : Int) : List Step → Int
  | [] => whole * at_
  | step :: rest => place whole step.goal rest + step.left * at_ - step.left * step.goal

/-- No step has less left than the one before it, and none more than all. -/
def Ordered (whole : Int) (before : Int) : List Step → Prop
  | [] => before ≤ whole
  | step :: rest => before ≤ step.left ∧ Ordered whole step.left rest

/-- Every goal is at `low` or above it. -/
def Above (low : Int) (steps : List Step) : Prop := ∀ step ∈ steps, low ≤ step.goal

/-- Every goal is at `high` or below it. -/
def Below (high : Int) (steps : List Step) : Prop := ∀ step ∈ steps, step.goal ≤ high

theorem above_with_what_is_left (whole low : Int) (steps : List Step) :
    ∀ at_ before : Int, Ordered whole before steps → low ≤ at_ → Above low steps →
      before * at_ + (whole * low - before * low) ≤ place whole at_ steps := by
  induction steps with
  | nil =>
    intro at_ before ordered start _
    have key := Int.mul_nonneg (Int.sub_nonneg.mpr ordered) (Int.sub_nonneg.mpr start)
    simp only [Int.sub_mul, Int.mul_sub] at key
    simp only [place]
    omega
  | cons step rest ih =>
    intro at_ before ordered start goals
    have next := ih step.goal step.left ordered.2 (goals step (List.mem_cons_self ..))
      (fun other isIn => goals other (List.mem_cons_of_mem _ isIn))
    have key := Int.mul_nonneg (Int.sub_nonneg.mpr ordered.1) (Int.sub_nonneg.mpr start)
    simp only [Int.sub_mul, Int.mul_sub] at key
    simp only [place]
    omega

theorem below_with_what_is_left (whole high : Int) (steps : List Step) :
    ∀ at_ before : Int, Ordered whole before steps → at_ ≤ high → Below high steps →
      place whole at_ steps ≤ before * at_ + (whole * high - before * high) := by
  induction steps with
  | nil =>
    intro at_ before ordered start _
    have key := Int.mul_nonneg (Int.sub_nonneg.mpr ordered) (Int.sub_nonneg.mpr start)
    simp only [Int.sub_mul, Int.mul_sub] at key
    simp only [place]
    omega
  | cons step rest ih =>
    intro at_ before ordered start goals
    have next := ih step.goal step.left ordered.2 (goals step (List.mem_cons_self ..))
      (fun other isIn => goals other (List.mem_cons_of_mem _ isIn))
    have key := Int.mul_nonneg (Int.sub_nonneg.mpr ordered.1) (Int.sub_nonneg.mpr start)
    simp only [Int.sub_mul, Int.mul_sub] at key
    simp only [place]
    omega

/-- However often somebody changes their mind on the way, the window is never
past the lowest or the highest of the goals it had. -/
theorem a_window_never_goes_past_its_goals (whole low high at_ : Int) (steps : List Step)
    (ordered : Ordered whole 0 steps) (startLow : low ≤ at_) (startHigh : at_ ≤ high)
    (above : Above low steps) (below : Below high steps) :
    whole * low ≤ place whole at_ steps ∧ place whole at_ steps ≤ whole * high := by
  have one := above_with_what_is_left whole low steps at_ 0 ordered startLow above
  have two := below_with_what_is_left whole high steps at_ 0 ordered startHigh below
  simp only [Int.zero_mul] at one two
  omega

/-- The last goal there was, from the goal `at` on. -/
def last (at_ : Int) : List Step → Int
  | [] => at_
  | step :: rest => last step.goal rest

/-- When nothing is left of any step, the window is at the last goal. -/
theorem it_comes_to_rest_at_the_last_goal (whole : Int) (steps : List Step) :
    ∀ at_ : Int, (∀ step ∈ steps, step.left = 0) → place whole at_ steps = whole * last at_ steps := by
  induction steps with
  | nil => intro at_ _; rfl
  | cons step rest ih =>
    intro at_ none
    have rests := ih step.goal (fun other isIn => none other (List.mem_cons_of_mem _ isIn))
    have nothing := none step (List.mem_cons_self ..)
    simp only [place, last, rests, nothing, Int.zero_mul, Int.add_zero, Int.sub_zero]

end Between
