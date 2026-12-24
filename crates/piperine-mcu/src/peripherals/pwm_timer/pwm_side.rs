//! `PwmSide`: one pad a PWM drives, its dead time and its edges committed ahead.
//!
//! A side turns off at the instant the wave asks, and on once the wave has asked for the whole of its dead time. The two
//! sides of a pair are asked opposite levels, so neither is ever on within the dead time after the other's end.

use crate::peripheral::{DriveCode, PadIndex, PeripheralBus};
use crate::peripherals::pwm_timer::pwm_wave::{DutyPlan, PwmProgram};
use crate::tick::Tick;

/// A level from an instant on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SideEdge {
    /// The instant.
    at: Tick,
    /// Whether the pad is high from it.
    high: bool,
}

/// What a side was before an instant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SideState {
    /// The level driven; `None` before the first.
    high: Option<bool>,
    /// The level asked.
    asked: bool,
    /// Since when it is asked.
    since: Tick,
}

/// A stretch of a side's run.
struct SideRun {
    /// The edges, in increasing instants.
    edges: Vec<SideEdge>,
    /// The state at its end.
    state: SideState,
    /// The first instant after it where the side may change.
    next: Option<Tick>,
}

/// What a side is asked, as a function of time.
pub(crate) struct SideRequest<'a> {
    /// The periods of the counter.
    pub(crate) program: &'a PwmProgram,
    /// The duty of the output.
    pub(crate) duty: &'a DutyPlan,
    /// The level the side is asked while the output is on; the other while it is off.
    pub(crate) active: bool,
    /// The level asked in place of the wave's, while the outputs are held.
    pub(crate) held: Option<bool>,
}

impl SideRequest<'_> {
    /// The level asked at `at`.
    fn level(&self, at: Tick) -> bool {
        self.held.unwrap_or_else(|| self.duty.is_on(self.program, at) == self.active)
    }

    /// The first instant after `at` where that level may change.
    fn change_after(&self, at: Tick) -> Option<Tick> {
        if self.held.is_some() {
            return None;
        }
        self.duty.change_after(self.program, at)
    }
}

/// One pad of an output.
#[derive(Debug)]
pub(crate) struct PwmSide {
    /// The pad.
    pad: PadIndex,
    /// From the instant the side is asked on to the one it turns on.
    dead_time: Tick,
    /// What it was before `cursor`.
    state: SideState,
    /// The instant up to which the state holds: every edge before it is past.
    cursor: Tick,
    /// The edges committed at `cursor` or after.
    committed: Vec<SideEdge>,
}

impl PwmSide {
    /// The side on `pad`, which drives nothing yet.
    pub(crate) fn new(pad: PadIndex, dead_time: Tick) -> PwmSide {
        let state = SideState { high: None, asked: false, since: Tick::ZERO };
        PwmSide { pad, dead_time, state, cursor: Tick::ZERO, committed: Vec::new() }
    }

    /// Whether the side has driven its pad at all.
    pub(crate) fn is_driven(&self) -> bool {
        self.state.high.is_some() || !self.committed.is_empty()
    }

    /// Takes the state to `now`, by the request that held until then. Every edge on the way was committed: the timer asks to
    /// run at the first that was not. One that was not is a defect, and a panic, for it would be an edge lost in silence.
    pub(crate) fn settle(&mut self, request: &SideRequest<'_>, now: Tick) {
        if now <= self.cursor {
            return;
        }
        if self.is_driven() {
            let run = self.run(request, Tick(now.0 - 1));
            let past = self.committed.iter().filter(|edge| edge.at < now);
            assert!(past.eq(run.edges.iter()), "the PWM on pad {} ran at tick {} after an edge it had not committed", self.pad.index(), now.0);
            self.state = run.state;
            self.committed.retain(|edge| edge.at >= now);
        }
        self.cursor = now;
    }

    /// Commits the edges from the cursor to the window of `bus`, in place of those committed that no longer hold. Gives the
    /// first instant after the window where the side may change.
    pub(crate) fn commit(&mut self, request: &SideRequest<'_>, bus: &mut PeripheralBus<'_>) -> Option<Tick> {
        if !self.is_driven() {
            // The counter may have started at this very run, after the sides were settled.
            self.cursor = bus.now();
        }
        let window = bus.window();
        let reached = self.committed.last().map_or(window, |edge| edge.at.max(window));
        let mut run = self.run(request, reached);
        if !run.edges.starts_with(&self.committed) {
            run = self.run(request, window);
        }
        let kept = self.committed.iter().zip(&run.edges).take_while(|(old, new)| old == new).count();
        if let Some(stale) = self.committed.get(kept) {
            // A commit removes those of its pad due at its instant or later. When no new edge comes by the first stale one,
            // the level before it is committed there again, and nothing changes at that instant.
            let from = stale.at.min(window);
            let before = kept.checked_sub(1).map_or(self.state.high, |last| Some(run.edges[last].high));
            if let Some(high) = before.filter(|_| run.edges.get(kept).is_none_or(|edge| edge.at > from)) {
                bus.drive(self.pad, PwmSide::code(high), from);
            }
        }
        for edge in &run.edges[kept..] {
            bus.drive(self.pad, PwmSide::code(edge.high), edge.at);
        }
        self.committed = run.edges;
        run.next
    }

    /// The drive of a level.
    fn code(high: bool) -> DriveCode {
        if high { DriveCode::High } else { DriveCode::Low }
    }

    /// The side from the cursor to `until`, both inclusive.
    fn run(&self, request: &SideRequest<'_>, until: Tick) -> SideRun {
        let mut run = SideRun { edges: Vec::new(), state: self.state, next: None };
        let mut at = self.cursor;
        loop {
            self.step(request.level(at), at, &mut run);
            let turn_on = self.turn_on(&run.state).filter(|_| run.state.high == Some(false));
            run.next = [turn_on, request.change_after(at)].into_iter().flatten().filter(|next| *next > at).min();
            match run.next {
                Some(next) if next <= until => at = next,
                _ => return run,
            }
        }
    }

    /// The side at `at`, where it is asked `asked`.
    fn step(&self, asked: bool, at: Tick, run: &mut SideRun) {
        if run.state.asked != asked {
            run.state.asked = asked;
            run.state.since = at;
        }
        let high = match run.state.high {
            // Nothing was driven before, so there is no other side to wait for: neither was on.
            None => asked,
            Some(high) => asked && (high || self.turn_on(&run.state).is_some_and(|instant| instant <= at)),
        };
        if run.state.high != Some(high) {
            run.state.high = Some(high);
            run.edges.push(SideEdge { at, high });
        }
    }

    /// The instant a side that is asked on turns on; `None` while it is asked off, or past the range of ticks.
    fn turn_on(&self, state: &SideState) -> Option<Tick> {
        state.since.0.checked_add(self.dead_time.0).map(Tick).filter(|_| state.asked)
    }
}
