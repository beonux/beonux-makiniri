-- SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
-- SPDX-License-Identifier: GPL-3.0-or-later

/-! # Without a yes to this window, nothing of a terminal is shown or used

A model of `src/terminals.rs`, and of `judge` and `agent_may_read` in `linux/src/terminals.rs`,
written by hand from the code. That the number of a window is never used again is not proved
here: the desk only counts upwards. A test in `src/terminals.rs` tries the code itself with
every short row of the same events. -/

namespace Terminals

/-- `Terminals`: the open question, and what the person said about each window. -/
structure State where
  asked : Option Nat
  said : Nat → Option Bool

/-- `Terminals::default`: nothing is asked, and nothing was said. -/
def start : State := ⟨none, fun _ => none⟩

/-- What can happen: an agent asks, the person answers, and windows close. -/
inductive Event where
  | ask (window : Nat)
  | answer (yes : Bool)
  | keep (isThere : Nat → Bool)

def State.after (state : State) : Event → State
  | .ask window =>
    if state.asked = none ∧ state.said window = none then { state with asked := some window }
    else state
  | .answer yes =>
    match state.asked with
    | none => state
    | some asked => ⟨none, fun window => if window = asked then some yes else state.said window⟩
  | .keep isThere =>
    ⟨state.asked.filter isThere, fun window => if isThere window then state.said window else none⟩

/-- `Terminals::may`. -/
def State.may (state : State) (window : Nat) : Prop := state.said window = some true

/-- What follows from a row of events. -/
def State.run (state : State) (events : List Event) : State := events.foldl State.after state

/-- The event leaves this window open. -/
def Event.leaves (window : Nat) : Event → Prop
  | .keep isThere => isThere window = true
  | _ => True

/-- Only one event opens a window: a yes, while the person is asked about this very window. -/
theorem only_a_yes_opens {state : State} {event : Event} {window : Nat}
    (before : ¬ state.may window) (now : (state.after event).may window) :
    event = .answer true ∧ state.asked = some window := by
  unfold State.may at *
  cases event with
  | ask other => simp only [State.after] at now; split at now <;> exact absurd now before
  | answer yes =>
    cases ha : state.asked with
    | none => simp only [State.after, ha] at now; exact absurd now before
    | some asked =>
      simp only [State.after, ha] at now
      split at now
      · next h => cases now; exact ⟨rfl, by rw [h]⟩
      · exact absurd now before
  | keep isThere =>
    simp only [State.after] at now
    split at now
    · exact absurd now before
    · cases now

/-- A window that closes takes its yes along. -/
theorem a_closed_window_is_shut {state : State} {event : Event} {window : Nat}
    (now : (state.after event).may window) : event.leaves window := by
  cases event with
  | ask => trivial
  | answer => trivial
  | keep isThere =>
    simp only [State.may, State.after] at now
    split at now
    · assumption
    · cases now

/-- Induction from the last event backwards. -/
theorem reverse_induction {motive : List Event → Prop} (nil : motive [])
    (append_singleton : ∀ events event, motive events → motive (events ++ [event]))
    (events : List Event) : motive events := by
  have all : ∀ events : List Event, motive events.reverse := by
    intro events
    induction events with
    | nil => exact nil
    | cons event events ih => simpa using append_singleton _ event ih
  simpa using all events.reverse

/-- The whole of the past: if an agent may use a window, the person was asked about this very
window and said yes, and the window has not closed since. -/
theorem every_open_window_had_its_yes (events : List Event) (window : Nat)
    (now : (start.run events).may window) :
    ∃ before since, events = before ++ .answer true :: since ∧
      (start.run before).asked = some window ∧ ∀ event ∈ since, event.leaves window := by
  induction events using reverse_induction with
  | nil => simp [State.run, start, State.may] at now
  | append_singleton events event ih =>
    have step : start.run (events ++ [event]) = (start.run events).after event := by
      simp [State.run]
    rw [step] at now
    by_cases earlier : (start.run events).may window
    · obtain ⟨before, since, rfl, asked, open_since⟩ := ih earlier
      refine ⟨before, since ++ [event], by simp, asked, ?_⟩
      intro one h
      rcases List.mem_append.mp h with h | h
      · exact open_since one h
      · rw [List.mem_singleton.mp h]; exact a_closed_window_is_shut now
    · obtain ⟨rfl, asked⟩ := only_a_yes_opens earlier now
      exact ⟨events, [], rfl, asked, by simp⟩

/-- While a question is open, there is no answer about its window, and no other is asked. -/
def State.Sound (state : State) : Prop := ∀ window, state.asked = some window → state.said window = none

theorem always_sound (events : List Event) : (start.run events).Sound := by
  have step : ∀ (state : State) (event : Event), state.Sound → (state.after event).Sound := by
    intro state event sound window
    cases event with
    | ask other =>
      simp only [State.after]
      split
      · next h => intro e; cases e; exact h.2
      · exact sound window
    | answer yes =>
      cases ha : state.asked with
      | none => simp [State.after, ha]
      | some asked => simp [State.after, ha]
    | keep isThere =>
      simp only [State.after, Option.filter_eq_some_iff]
      rintro ⟨e, _⟩
      simp [sound window e]
  have all : ∀ (events : List Event) (state : State), state.Sound → (state.run events).Sound := by
    intro events
    induction events with
    | nil => exact fun _ h => h
    | cons event events ih => exact fun state h => ih _ (step state event h)
  exact all events start (by intro window h; cases h)

/-- An agent that asks again does not change the question that the person reads. -/
theorem an_open_question_stays {state : State} {window : Nat} (reads : state.asked = some window)
    (other : Nat) : state.after (.ask other) = state := by
  simp [State.after, reads]

/-- A no stays a no, whatever an agent asks after it, as long as the window is there. -/
theorem a_no_is_not_asked_again {events : List Event} {event : Event} {window : Nat}
    (no : (start.run events).said window = some false) (there : event.leaves window) :
    ((start.run events).after event).said window = some false := by
  cases event with
  | ask other => simp only [State.after]; split <;> exact no
  | answer yes =>
    cases ha : (start.run events).asked with
    | none => simpa [State.after, ha] using no
    | some asked =>
      have : window ≠ asked := by
        rintro rfl
        rw [always_sound events window ha] at no
        cases no
      simpa [State.after, ha, this] using no
  | keep isThere =>
    simp only [Event.leaves] at there
    simpa [State.after, there] using no

/-- What a window is to an agent. -/
inductive Kind where
  | isOpen
  | persons
  | terminal
  | hidden
  deriving DecidableEq

/-- `judge`: `holds` says whether its program holds a terminal, or nothing if nobody knows. -/
def judge (isSecret isPersons isNamed : Bool) (holds : Option Bool) : Kind :=
  if isSecret || (isPersons && isNamed) then .hidden
  else if isNamed then .terminal
  else match holds with
    | some false => if isPersons then .persons else .isOpen
    | some true => if isPersons then .hidden else .terminal
    | none => .hidden

/-- `agent_may_read`: whether an agent may see what is in the window. -/
def State.reads (state : State) (window : Nat) : Kind → Prop
  | .isOpen | .persons => True
  | .terminal => state.may window
  | .hidden => False

/-- What an agent sees of a window that has the name of a terminal, holds one, or cannot be
read: nothing, unless the person was asked about this very window and said yes. -/
theorem no_terminal_without_its_yes (events : List Event) (window : Nat)
    (isSecret isPersons isNamed : Bool) (holds : Option Bool)
    (terminal : isNamed = true ∨ holds ≠ some false)
    (sees : (start.run events).reads window (judge isSecret isPersons isNamed holds)) :
    ∃ before since, events = before ++ .answer true :: since ∧
      (start.run before).asked = some window ∧ ∀ event ∈ since, event.leaves window := by
  apply every_open_window_had_its_yes
  revert sees terminal
  rcases holds with _ | _ | _ <;> cases isSecret <;> cases isPersons <;> cases isNamed <;>
    simp [judge, State.reads]

end Terminals
