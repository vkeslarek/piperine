//! `LAST_ACCEPTED` terms (ABI §6.1.2, Annex C "Term histories", Annex D "A transient step"): each keeps one real, the
//! value its function wrote in the last accepted solution, replaced by `accept` and by nothing else. A Newton
//! iteration, a rejected step, a retaken step and the internal TR stage of TR-BDF2 store nothing: they never reach
//! `accept`, and a rejection restores the kept real with the other histories. A transient stage adds the kept real as a
//! constant of the solve, with no partial; an equilibrium solve, and a stage before any accepted solution, add `0`.

use crate::math::linear::StampList;
use crate::netlist::AnalogReference;

use crate::device::flow::{FlowStamp, Linear};
use crate::device::plan::TermPlan;

/// The real one `LAST_ACCEPTED` term keeps: the value its function wrote in the last accepted solution, `None` before
/// the first.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct LastAccepted {
    kept: Option<f64>,
}

impl LastAccepted {
    /// Keeps `value`, the term's value in the solution being accepted, in place of the one kept before.
    pub fn accept(&mut self, value: f64) {
        self.kept = Some(value);
    }

    /// What the term adds to its equation in a solve: the kept real in a transient stage, and `0` in an equilibrium
    /// solve or before any solution was accepted (ABI §6.1.2).
    pub fn contribution(&self, transient: bool) -> f64 {
        match self.kept {
            Some(value) if transient => value,
            _ => 0.0,
        }
    }
}

/// The stamps of one `LAST_ACCEPTED` term in a solve: the part of the assembly it reads.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LastAcceptedStamp<'a> {
    /// The term whose rows are stamped.
    pub term: &'a TermPlan,
    /// The term at the iterate: only the positions of its partials are read, each stamped as `0`.
    pub linear: Linear<'a>,
    /// The real the term keeps.
    pub kept: &'a LastAccepted,
    /// Whether the solve is a transient stage.
    pub transient: bool,
}

impl LastAcceptedStamp<'_> {
    /// The rows of the term: its contribution on the right side of `plus` (and its negative on `minus`), and a `0` at
    /// the position of every partial its function declares, which the solver ignores (ABI §6.1.2) while the pattern
    /// built at bind stays the same in every solve.
    pub fn stamp(&self, out: &mut StampList<AnalogReference, f64>) {
        FlowStamp::new(self.term, self.linear).rows(0.0, -self.kept.contribution(self.transient), out);
    }
}

