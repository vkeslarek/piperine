//! An edge a step passed: the step that reads one jump ends past the crossing that makes the next, and is solved again with what that one changes in
//! force from its start. The derivatives by the time of the second edge are those of an edge at its own place in the step, not at the start.
//!
//! With `r` the rate of the states before the second edge and `s` after it, an edge at the time `t` moves the states by `(r - s)(t)` for each second it
//! comes later, and what that does fades on to the end of the step. The jump `r - s` at the start is walked through the retaken step, which gives the edge at the
//! start; an edge at the end moves them by the jump there, and the place of the edge in the step tells how much of each. Everything here is in proportion to the jump:
//! the whole rates, beside which it may be small, are never taken from one another at two different times. Both parts are of the first order in the length of the
//! step. What is left is of the second, and is estimated here.

use piperine_analog_solver::device::HistoryTangents;

use crate::circuit::result::Result;

/// The rates of the states at the two stages of a step, each 1 for a second.
#[derive(Clone, Debug)]
pub(super) struct StageRates {
    /// At the first stage and at the end.
    rates: [HistoryTangents; 2],
    /// The time of the first stage from the start, in lengths of the step.
    first: f64,
}

impl StageRates {
    /// The rates `first_rate` at the stage `first` lengths of the step after its start, and `last_rate` at its end.
    pub(super) fn new(first: f64, first_rate: HistoryTangents, last_rate: HistoryTangents) -> StageRates {
        StageRates { rates: [first_rate, last_rate], first }
    }

    /// What they change by over the whole step.
    fn change(&self) -> Result<HistoryTangents> {
        let mut change = self.rates[1].clone();
        change.add_scaled(&self.rates[0], -1.0)?;
        let mut whole = change.clone();
        whole.add_scaled(&change, 1.0 / (1.0 - self.first) - 1.0)?;
        Ok(whole)
    }

    /// The rates as the start of the step is left.
    pub(super) fn at_the_start(&self) -> Result<HistoryTangents> {
        let mut start = self.rates[1].clone();
        start.add_scaled(&self.change()?, -1.0)?;
        Ok(start)
    }
}

/// Where in a step the edges lie that fire at its end, each as a part of the step from its start.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct EdgePlaces {
    /// The first.
    least: f64,
    /// The last.
    most: f64,
    /// The path of the crossing found first, which a reason names.
    pub(super) event: String,
}

impl EdgePlaces {
    /// The one edge of the crossing `event`, at `at`.
    pub(super) fn new(event: &str, at: f64) -> EdgePlaces {
        EdgePlaces { least: at, most: at, event: event.to_string() }
    }

    /// One more edge at `at`.
    pub(super) fn add(&mut self, at: f64) {
        self.least = self.least.min(at);
        self.most = self.most.max(at);
    }

    /// One more edge, that the retaken solution makes `at` after what it was retaken on, taken for being there from the start: it lies between there and as long after
    /// the last edge.
    pub(super) fn follow(&mut self, at: f64) {
        self.add((self.most + at).min(1.0));
        self.add(at);
    }

    /// The place all of them are taken at.
    fn middle(&self) -> f64 {
        0.5 * (self.least + self.most)
    }

    /// The furthest one of them lies from there.
    fn spread(&self) -> f64 {
        0.5 * (self.most - self.least)
    }
}

/// The jump of the rates an edge makes, and what the edge gives the states at its own place in a retaken step.
pub(super) struct PassedEdge {
    /// The rates before the edge less those after it, at the two stages.
    jump: StageRates,
    /// The same at the start: what an edge there moves the states by, for each second it comes later.
    pub(super) at_the_start: HistoryTangents,
}

impl PassedEdge {
    /// The part of the rate of a charge that a change of it has to be for the edge to change it at all.
    const CHANGES: f64 = 1e-9;

    /// The edge between the rates `before` of the step as it was solved without it and those `after` it.
    pub(super) fn new(before: &StageRates, after: &StageRates) -> Result<PassedEdge> {
        let mut jump = before.clone();
        for (rates, after) in jump.rates.iter_mut().zip(&after.rates) {
            rates.add_scaled(after, -1.0)?;
        }
        Ok(PassedEdge { at_the_start: jump.at_the_start()?, jump })
    }

    /// What an edge at the end gives the states beside one at the start, and what is not known of the motion of an edge at `places`, where `given` is what
    /// the jump at the start comes to at the two stages. `before` are the rates before the edge.
    pub(super) fn shift(&self, given: [HistoryTangents; 2], before: &StageRates, places: &EdgePlaces) -> Result<EdgeShift> {
        let [first, last] = given;
        let mut shift = self.jump.rates[1].clone();
        shift.add_scaled(&last, -1.0)?;
        let fades = StageRates::new(self.jump.first, first, last.clone()).change()?;
        // the jump at the end is read at the states the step has with the edge from its start on; without it they are further by what fades
        shift.add_scaled(&fades, -1.0)?;
        let of = [&before.at_the_start()?, &self.at_the_start, &self.jump.change()?, &fades, &shift, &last];
        let unresolved = Self::unresolved(of, places);
        let mut place = shift.clone();
        place.add_scaled(&shift, places.middle() - 1.0)?;
        Ok(EdgeShift { place, unresolved })
    }

    /// The error left in the motion of each charge: the square of what the step changes it by, as much of it for the place as that is of the step, and the shift
    /// for edges that lie apart from the place they are taken at. `of` is the rate before the edge, the jump of the rate and its change over the step, and how what the edge gives fades,
    /// shifts, and is at the end. A charge whose rate the edge leaves moves by what others give it later, with the error of the run itself.
    fn unresolved(of: [&HistoryTangents; 6], places: &EdgePlaces) -> Vec<UnresolvedCharge> {
        let [rate, jump, change, fades, shift, end] = of.map(HistoryTangents::charges);
        let error = |charge: usize, instance: usize| {
            let at = |charges: &[(usize, f64)]| charges[charge].1.abs();
            let (jump, change, shift) = (at(&jump), at(&change), at(&shift));
            if jump <= Self::CHANGES * at(&rate) || jump <= 0.5 * at(&end) {
                return UnresolvedCharge { instance, apart: 0.0, placed: 0.0 };
            }
            let square = change.max(at(&fades)).max(shift).powi(2) / jump;
            UnresolvedCharge { instance, apart: square, placed: places.middle() * square + places.spread() * shift }
        };
        jump.iter().enumerate().map(|(charge, (instance, _))| error(charge, *instance)).collect()
    }
}

/// What is not known of the motion an edge gives one charge.
struct UnresolvedCharge {
    /// The position of its instance.
    instance: usize,
    /// For each second the edge moves away from the start of the step.
    apart: f64,
    /// For each second the edge moves, by its place in the step.
    placed: f64,
}

/// What the place of an edge in a step adds to the motion it would give at the start.
pub(super) struct EdgeShift {
    /// At the start of the step, for each second.
    pub(super) place: HistoryTangents,
    /// What is not known of the motion of each charge, by its position in [`HistoryTangents::charges`].
    unresolved: Vec<UnresolvedCharge>,
}

impl EdgeShift {
    /// The instances with a charge whose motion `moved`, at a fixed time, is not known to the part `resolved` of it, for a step whose start moves by `start` and the
    /// edge by `edge`.
    pub(super) fn unknown_instances(&self, moved: &HistoryTangents, (start, edge): (f64, f64), resolved: f64) -> Vec<usize> {
        // what is no number is not known
        let known = |charge: &UnresolvedCharge, moved: f64| charge.apart * (edge - start).abs() + charge.placed * edge.abs() <= resolved * moved.abs();
        let charges = self.unresolved.iter().zip(moved.charges());
        charges.filter(|(charge, (_, moved))| !known(charge, *moved)).map(|(charge, _)| charge.instance).collect()
    }
}
