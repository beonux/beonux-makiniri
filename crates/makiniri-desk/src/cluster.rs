// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Windows that belong together, and what a person does with them.
//!
//! A window opened by the program of another one joins it. The first is the
//! lead of the cluster; the others came for its sake and go with it.

use crate::{
    Desk, Effect, Line, SHADOWS, Told, ring, shadow,
    status::{By, Offer, PIN, POP_OUT, PUT_BACK, Role, SPAWN, Signal, Status, UNPIN, WIDTH, offers, others},
    step_ms,
};
use makiniri_ipc::{Action, Mark};

/// What the desk knows of a window beside its place.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Kept {
    signal: Signal,
    role: Role,
    /// The window that leads its cluster: itself, when it came alone.
    lead: u32,
    /// It takes the whole screen while it is in use.
    pub(crate) full: bool,
    /// How large it was when a window was last put away.
    pub(crate) size: (i32, i32),
    /// How wide its column was before it was kept in view.
    pub(crate) wide: Option<i32>,
}

impl Desk {
    /// The window that a new one belongs to: the one an agent was started
    /// for, or else the window of the nearest of these processes, the new
    /// program's `own` parents, the nearest first.
    #[must_use]
    pub fn window_from(&self, own: Option<i32>, parents: &[i32]) -> Option<u32> {
        let started = own.iter().chain(parents).find_map(|pid| self.started.get(pid));
        if let Some(from) = started.filter(|id| self.windows.contains_key(id)) {
            return Some(*from);
        }
        let of = |pid: &i32| self.windows.iter().find(|(_, w)| w.pid == Some(*pid));
        parents.iter().find_map(of).map(|(id, _)| *id)
    }

    /// A window opened that `from`, another window, asked for. It stands
    /// beside its cluster. Whoever works in another window keeps the focus.
    ///
    /// # Errors
    ///
    /// When there is no such screen.
    pub fn open_from(&mut self, told: Told, from: u32, at: usize) -> Result<u32, String> {
        let (before, here, away) = self.prepare_open_from(from);
        let agent = self.take_started_agent(told.pid);
        let id = self.open(told, self.home_screen(from, at))?;
        self.join_opened(id, from, agent, away);
        self.restore_focus(before, here);
        Ok(id)
    }

    fn prepare_open_from(&mut self, from: u32) -> (Option<u32>, bool, bool) {
        let before = self.focused();
        let here = before.is_some_and(|w| self.lead(w) == self.lead(from));
        let away = self.away().contains(&from);
        if !here && !away {
            self.focus(from);
        }
        (before, here, away)
    }

    fn take_started_agent(&mut self, pid: Option<i32>) -> bool {
        pid.and_then(|p| self.started.remove(&p)).is_some()
    }

    fn restore_focus(&mut self, before: Option<u32>, here: bool) {
        if let Some(before) = before.filter(|_| !here) {
            self.focus(before);
        }
    }

    fn home_screen(&self, from: u32, fallback: usize) -> usize {
        self.homes()
            .get(&from)
            .and_then(|n| self.screen_of(*n))
            .unwrap_or(fallback)
    }

    fn join_opened(&mut self, id: u32, from: u32, agent: bool, away: bool) {
        self.join(id, from);
        if agent {
            self.kept.entry(id).and_modify(|k| k.role = Role::Agent);
        }
        if away {
            self.put_away(id); // its cluster works in the background
        }
    }

    /// Whether there is a program to start as an agent.
    pub fn set_agent(&mut self, agent: bool) {
        self.agent = agent;
    }

    /// The agent asked for beside this window runs as this process.
    pub fn agent_started(&mut self, pid: i32, beside: u32) {
        self.started.insert(pid, beside);
    }

    /// Which screen the workspace with this number is on.
    fn screen_of(&self, number: u64) -> Option<usize> {
        let space = self.layout.spaces().find(|s| s.number == number);
        let key = space.map(|s| s.key);
        self.layout.keys().position(|k| Some(k) == key)
    }

    /// Note a new window that came alone.
    pub(crate) fn keep(&mut self, id: u32) {
        let (signal, role) = (Signal::default(), Role::default());
        self.kept.insert(
            id,
            Kept {
                signal,
                role,
                lead: id,
                full: false,
                size: (0, 0),
                wide: None,
            },
        );
    }

    /// `id` belongs to the cluster of `from`.
    pub(crate) fn join(&mut self, id: u32, from: u32) {
        let lead = self.lead(from);
        self.kept.entry(id).and_modify(|k| k.lead = lead);
    }

    /// A window closed. When it was the lead, the oldest that is left
    /// leads.
    pub(crate) fn forget(&mut self, id: u32) {
        self.kept.remove(&id);
        let left = self.cluster(id);
        for each in &left {
            self.kept.entry(*each).and_modify(|k| k.lead = left[0]);
        }
    }

    fn lead(&self, id: u32) -> u32 {
        self.kept.get(&id).map_or(id, |k| k.lead)
    }

    /// Every window of the cluster that `lead` leads, the oldest first.
    fn cluster(&self, lead: u32) -> Vec<u32> {
        let all = self.kept.iter().filter(|(_, k)| k.lead == lead);
        all.map(|(id, _)| *id).collect()
    }

    /// The status to draw around this window.
    #[must_use]
    pub fn status(&self, id: u32) -> Status {
        self.kept.get(&id).map(|k| k.signal.status()).unwrap_or_default()
    }

    /// A program says how the work in its window stands, and what the
    /// window is for.
    pub(crate) fn say(&mut self, id: u32, status: &str, role: Option<&str>) -> Result<(), String> {
        let status = Status::named(status).ok_or("no such status")?;
        let role = role.map(|r| Role::named(r).ok_or("no such role")).transpose()?;
        self.kept.entry(id).and_modify(|k| {
            k.signal.say(status);
            k.role = role.unwrap_or(k.role);
        });
        Ok(())
    }

    /// A person has seen the error of this window.
    pub(crate) fn acknowledge(&mut self, id: u32) {
        self.kept.entry(id).and_modify(|k| k.signal.acknowledge());
    }

    /// Whether no other window belongs to this one.
    pub(crate) fn is_alone(&self, id: u32) -> bool {
        self.cluster(self.lead(id)).len() < 2
    }

    /// What the pill of this window offers now.
    fn offers(&self, id: u32) -> Vec<&'static Offer> {
        self.fitting(id, offers(self.role(id), self.status(id)))
    }

    /// The same, and what only the keys and programs ask for.
    fn all_offers(&self, id: u32) -> Vec<&'static Offer> {
        let mut all = self.offers(id);
        let more = self.fitting(id, others(self.role(id)));
        all.extend(more.into_iter().filter(|o| !self.offers(id).contains(o)));
        all
    }

    fn role(&self, id: u32) -> Role {
        self.kept.get(&id).map(|k| k.role).unwrap_or_default()
    }

    /// These offers as they fit the place of the window. One that floats has
    /// any size already, and one that is kept in view stays where it is.
    fn fitting(&self, id: u32, mut offers: Vec<&'static Offer>) -> Vec<&'static Offer> {
        offers.retain(|o| self.agent || **o != SPAWN);
        if self.is_pinned(id) {
            fit_pinned(&mut offers);
        } else if self.floats(id) {
            fit_floating(&mut offers);
        }
        offers
    }

    /// Whether only a person may choose this: it accepts the work of a
    /// program, so that program must not be able to say it for them.
    #[must_use]
    pub fn needs_a_person(action: &Action) -> bool {
        match action {
            Action::WindowAction { name, .. } => name == "approve",
            Action::ClusterAction { name, .. } => name == "commit",
            _ => false,
        }
    }

    /// Do what the pill of a window offers.
    pub(crate) fn take(&mut self, id: u32, name: &str) -> Result<Option<Effect>, String> {
        self.drop_pill();
        let offers = self.all_offers(id);
        let offer = offers.iter().find(|o| o.name == name).ok_or("not offered now")?;
        if offer.by != By::Desk {
            return Ok(Some(Effect::Tell(id, offer.name)));
        }
        self.take_desk_offer(id, offer.name)
    }

    fn take_desk_offer(&mut self, id: u32, name: &str) -> Result<Option<Effect>, String> {
        match name {
            "yield" => self.put_away(id),
            "acknowledge" => self.acknowledge(id),
            "pop_out" => self.pop_out(id),
            "pin" => self.pin(id),
            "archive" => self.park(id),
            _ => return self.take_desk_action(id, name),
        }
        Ok(None)
    }

    fn take_desk_action(&mut self, id: u32, name: &str) -> Result<Option<Effect>, String> {
        match name {
            "width" => {
                self.set_full(id, false);
                self.focus(id);
                self.command(&["cycle-width"]).map(|()| None)
            }
            "spawn_agent" => Ok(Some(Effect::Agent(id))),
            "split_column" => self.split_column(id),
            _ => Ok(Some(Effect::Close(vec![id]))),
        }
    }

    fn split_column(&mut self, id: u32) -> Result<Option<Effect>, String> {
        let first = self.places().get(&id).is_some_and(|(column, _)| *column == 1);
        self.focus(id);
        let way = if first {
            "consume-or-expel-right"
        } else {
            "consume-or-expel-left"
        };
        self.command(&[way]).map(|()| None)
    }

    fn park(&mut self, id: u32) {
        for each in self.cluster(self.lead(id)) {
            self.put_away(each);
        }
    }

    /// Do something with the whole cluster of a window.
    pub(crate) fn take_all(&mut self, id: u32, name: &str) -> Result<Option<Effect>, String> {
        self.drop_pill();
        let lead = self.lead(id);
        match name {
            "park" => self.park(id),
            "promote" => return self.promote(lead).map(|()| None),
            "commit" => {
                let mut close = self.cluster(lead);
                close.retain(|each| *each != lead);
                self.focus(lead);
                return Ok(Some(Effect::Commit { lead, close }));
            }
            _ => return Err("no such action for a cluster".into()),
        }
        Ok(None)
    }

    /// Bring every window of the cluster back, side by side on one screen
    /// when they are four or fewer, and the lead has the focus.
    fn promote(&mut self, lead: u32) -> Result<(), String> {
        let all = self.cluster(lead);
        let share = ["1", "0.5", "0.3333", "0.25"][all.len().clamp(1, 4) - 1];
        for id in all.iter().rev() {
            self.focus(*id);
            // A dialog floats and has no column to size.
            let _ = self.command(&["share", share]);
        }
        self.command(&["center-visible"])
    }

    /// What the pill of the window in use offers for this letter, pressed
    /// with Super and Alt: the window and the offer.
    #[must_use]
    pub fn offer_for(&self, letter: char) -> Option<(u32, &'static str)> {
        let id = self.focused()?;
        let has = |o: &&Offer| o.keys.ends_with(letter.to_ascii_uppercase());
        self.all_offers(id).into_iter().find(has).map(|o| (id, o.name))
    }

    /// The rings to draw, for each window on a screen, the front first, at
    /// `ms` milliseconds since the start; and in how many a moving one
    /// changes, when there is one. What lies behind every window comes last:
    /// the cards of the overview with the number 0, or the shadow of each
    /// window under the number that [`SHADOWS`] gives it.
    #[must_use]
    pub fn rings(&self, ms: u64) -> (Vec<(u32, Vec<Line>)>, Option<u64>) {
        // In the overview the keys can be on a window that was put away.
        let (focused, mut next) = (self.marked.or(self.focused()), None);
        let areas = self.places_of_rings();
        let mut all: Vec<_> = areas
            .iter()
            .map(|(id, area)| {
                let step = self.ring_step(*id, ms, &mut next);
                (*id, self.ring_of(*id, *area, focused == Some(*id), step))
            })
            .collect();
        all.extend(self.part_lines());
        if self.is_small() {
            all.push((0, self.cards()));
        } else if self.look.shadow {
            all.extend(self.shadows(&areas, self.small_radius()));
        }
        (all, next)
    }

    fn ring_step(&self, id: u32, ms: u64, next: &mut Option<u64>) -> Option<u32> {
        let time = step_ms(self.status(id)).filter(|_| !self.is_still()).map(u64::from)?;
        let left = time - ms % time;
        *next = Some(next.map_or(left, |n| n.min(left)));
        // The count may start again after 27 years.
        Some(u32::try_from(ms / time).unwrap_or(0))
    }

    /// Every window with its place, but for those that fill a screen.
    fn places_of_rings(&self) -> Vec<(u32, [i32; 4])> {
        let full = |at| self.full_on(at).filter(|_| !self.overview);
        let full: Vec<u32> = (0..self.screens.len()).filter_map(full).collect();
        let mut areas = self.all_gliding();
        areas.retain(|(id, _)| !full.contains(id));
        areas
    }

    /// The ring of one window at `area`, `used` when the keys are on it.
    fn ring_of(&self, id: u32, area: [i32; 4], used: bool, step: Option<u32>) -> Vec<Line> {
        let lines = ring(area, self.small_radius(), self.status(id), used, step, self.look.ink());
        self.clear(id, lines)
    }

    /// The shadow of each window at these places.
    fn shadows(&self, areas: &[(u32, [i32; 4])], radius: i32) -> Vec<(u32, Vec<Line>)> {
        let one = |(id, area): &(u32, [i32; 4])| (SHADOWS | id, self.clear(*id, vec![shadow(*area, radius)]));
        areas.iter().map(one).collect()
    }

    /// What to tell the shell of a window beside its place.
    pub(crate) fn mark(&self, id: u32) -> Mark {
        let role = self.role(id);
        let offers = self.offers(id);
        Mark {
            status: self.status(id).name(),
            role: role.name(),
            cluster: u64::from(self.lead(id)),
            away: self.is_away(id),
            offers: offers.iter().map(|o| [o.name, o.label, o.keys]).collect(),
        }
    }
}

fn fit_pinned(offers: &mut Vec<&'static Offer>) {
    offers.retain(|o| **o != POP_OUT && **o != WIDTH);
    offers.iter_mut().filter(|o| ***o == PIN).for_each(|o| *o = &UNPIN);
}

fn fit_floating(offers: &mut Vec<&'static Offer>) {
    offers.retain(|o| **o != PIN);
    offers
        .iter_mut()
        .filter(|o| ***o == POP_OUT || ***o == WIDTH)
        .for_each(|o| *o = &PUT_BACK);
}

#[cfg(test)]
#[path = "cluster_tests.rs"]
mod tests;
