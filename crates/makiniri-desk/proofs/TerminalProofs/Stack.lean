-- SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
-- SPDX-License-Identifier: GPL-3.0-or-later

/-! # The window in use is seen

A model of `send_behind`, `covering` and `each_in_order` in
`crates/makiniri-layout/src/strip_stack.rs`, written by hand from the code. A column window has
the focus. That columns never share a place is not proved here: the tests of the strip try it. -/

namespace Stack

/-- `Loose`: a floating window, the window its dialogs belong to at last, whether it is behind
the columns, and whether it shares a place with the window in use. -/
structure Loose where
  window : Nat
  owner : Nat
  behind : Bool
  covers : Bool

/-- `Strip::covering`: whose floating windows lie over the window in use. -/
def covering (used : Nat) (loose : List Loose) : List Nat :=
  ((loose.filter fun l => !l.behind && l.covers).map (·.owner)).filter (· ≠ used)

/-- The new place of one floating window, in front or behind. -/
def Loose.moved (used : Nat) (all : List Loose) (l : Loose) : Loose :=
  { l with behind := (l.behind || (covering used all).contains l.owner) && l.owner ≠ used }

/-- A sort that keeps the order of equals, for a key of two values. -/
def sorted (loose : List Loose) : List Loose :=
  loose.filter (·.behind) ++ loose.filter (!·.behind)

/-- `Strip::send_behind` -/
def sendBehind (used : Nat) (loose : List Loose) : List Loose :=
  sorted (loose.map (·.moved used loose))

theorem mem_sorted {l : Loose} {loose : List Loose} : l ∈ sorted loose ↔ l ∈ loose := by
  cases h : l.behind <;> simp [sorted, h]

theorem of_mem_sendBehind {used : Nat} {loose : List Loose} {l : Loose}
    (h : l ∈ sendBehind used loose) : ∃ old ∈ loose, old.moved used loose = l := by
  simpa [sendBehind, mem_sorted] using h

/-- What still lies over the window in use belongs to it. -/
theorem only_its_own_cover_it {used : Nat} {loose : List Loose} {l : Loose}
    (h : l ∈ sendBehind used loose) (front : l.behind = false) (covers : l.covers = true) :
    l.owner = used := by
  obtain ⟨old, there, rfl⟩ := of_mem_sendBehind h
  apply Classical.byContradiction
  intro other
  have other : old.owner ≠ used := other
  have covers : old.covers = true := covers
  have front : ((old.behind || (covering used loose).contains old.owner)
    && decide (old.owner ≠ used)) = false := front
  have isBehind : old.behind = false := by
    cases hb : old.behind with
    | false => rfl
    | true => simp [hb, other] at front
  have found : old.owner ∈ covering used loose := by
    simp only [covering, List.mem_filter, List.mem_map]
    exact ⟨⟨old, ⟨there, by simp [isBehind, covers]⟩, rfl⟩, by simp [other]⟩
  simp [isBehind, found, other] at front

/-- Its own dialogs come to the front. -/
theorem its_own_come_to_the_front {used : Nat} {loose : List Loose} {l : Loose}
    (h : l ∈ sendBehind used loose) (own : l.owner = used) : l.behind = false := by
  obtain ⟨old, _, rfl⟩ := of_mem_sendBehind h
  have own : old.owner = used := own
  simp [Loose.moved, own]

/-- Windows of one owner that were together stay together. -/
theorem a_family_stays_together {used : Nat} {loose : List Loose} {a b : Loose}
    (owner : a.owner = b.owner) (behind : a.behind = b.behind) :
    (a.moved used loose).behind = (b.moved used loose).behind := by
  simp [Loose.moved, owner, behind]

/-- No window is lost, and none is added. -/
theorem none_is_lost (used : Nat) (loose : List Loose) :
    ((sendBehind used loose).map (·.window)).Perm (loose.map (·.window)) := by
  have h : (sendBehind used loose).Perm (loose.map (·.moved used loose)) :=
    List.filter_append_perm (fun l : Loose => l.behind) _
  have k := h.map (·.window)
  simpa [Loose.moved, Function.comp_def] using k

/-- What is drawn: a column window by its name, or a floating window. -/
inductive Drawn where
  | column (window : Nat)
  | loose (l : Loose)

/-- `Strip::has_behind` -/
def hasBehind (loose : List Loose) (window : Nat) : Bool :=
  loose.any fun l => l.behind && l.owner == window

/-- `Strip::each_in_order`: the front last. -/
def order (columns : List Nat) (loose : List Loose) : List Drawn :=
  ((columns.filter (hasBehind loose)).map .column ++ (loose.filter (·.behind)).map .loose) ++
    ((columns.filter (!hasBehind loose ·)).map .column ++ (loose.filter (!·.behind)).map .loose)

/-- A thing that is not in the first part has only the second part after it. -/
theorem after_is_in_the_second {α : Type} {first second before after : List α} {x : α}
    (h : first ++ second = before ++ x :: after) (no : x ∉ first) : ∀ y ∈ after, y ∈ second := by
  rcases List.append_eq_append_iff.mp h with ⟨mid, _, hs⟩ | ⟨mid, hf, hs⟩
  · intro y hy; rw [hs]; simp [hy]
  · cases mid with
    | nil => intro y hy; simp at hs; rw [← hs]; simp [hy]
    | cons z rest =>
      simp only [List.cons_append, List.cons.injEq] at hs
      exact absurd (by rw [hf, ← hs.1]; simp) no

/-- **The window in use is seen**: of all floating windows that are drawn after it, those that
share a place with it are its own dialogs. -/
theorem the_window_in_use_is_seen {used : Nat} {columns : List Nat} {loose : List Loose}
    {before after : List Drawn}
    (h : order columns (sendBehind used loose) = before ++ .column used :: after) :
    ∀ l, .loose l ∈ after → l.covers = true → l.owner = used := by
  intro l hl covers
  have no : Drawn.column used ∉
      ((columns.filter (hasBehind (sendBehind used loose))).map Drawn.column ++
        ((sendBehind used loose).filter (·.behind)).map Drawn.loose) := by
    simp only [List.mem_append, List.mem_map, List.mem_filter, not_or]
    constructor
    · rintro ⟨w, ⟨_, hw⟩, e⟩
      cases e
      simp only [hasBehind, List.any_eq_true, Bool.and_eq_true, beq_iff_eq] at hw
      obtain ⟨d, hd, isBehind, own⟩ := hw
      rw [its_own_come_to_the_front hd own] at isBehind
      cases isBehind
    · rintro ⟨_, _, e⟩; cases e
  have hs := after_is_in_the_second h no _ hl
  simp only [List.mem_append, List.mem_map, List.mem_filter] at hs
  rcases hs with ⟨_, _, e⟩ | ⟨d, ⟨hd, front⟩, e⟩
  · cases e
  · cases e
    exact only_its_own_cover_it hd (by simpa using front) covers

end Stack
