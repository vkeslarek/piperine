//! The instances whose analog code rounds what it reads through a cast to `f16`, `f32` or `f128`. The Jacobian has the derivative 0 there,
//! and the partials of the code say nothing of the read, so what such an instance does is told from its reads alone: whatever moves one of
//! them moves all it writes.

use std::collections::BTreeSet;

use piperine_analog_solver::device::{Assembly, CrossingPlace, ObservedValue, SlotMark};

use super::missing::MatrixBlocks;
use super::{ForwardSensitivity, RoundedPlace, RoundedRead};
use crate::circuit::result::Result;

/// One instance that rounds what it reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CastInstance {
    /// Its index in the assembly.
    index: usize,
    /// The entry of the request for its potentials, flows and sites.
    probes: Option<usize>,
    /// The entry for the time or the lag of a kernel.
    time: Option<usize>,
}

impl CastInstance {
    /// An entry of the request that says it rounds a part of the solution.
    fn entry(&self) -> Option<usize> {
        self.probes.or(self.time)
    }
}

/// What has moved with one param, as [`CastInstances::rounding`] is asked of it.
pub(super) struct MovedReads<'a> {
    /// Whether each unknown may move.
    pub(super) unknowns: &'a [bool],
    /// What moved of the slots.
    pub(super) slots: &'a [SlotMark],
    /// Whether an instant of the run moved, and with it every value there that changes with the time.
    pub(super) instant: bool,
}

/// Every such instance of a circuit.
#[derive(Clone, Debug, Default)]
pub(super) struct CastInstances(Vec<CastInstance>);

impl CastInstances {
    /// The instances of `analog` that the entries `rounded` of a request name.
    pub(super) fn of(rounded: &[RoundedRead], analog: &Assembly) -> Result<CastInstances> {
        let mut found = CastInstances::default();
        for (position, rounded) in rounded.iter().enumerate() {
            let (probes, time) = match rounded.place {
                RoundedPlace::Probes => (Some(position), None),
                RoundedPlace::Time => (None, Some(position)),
                RoundedPlace::Pin(_) => (None, None),
                RoundedPlace::Reaction { .. } | RoundedPlace::Definition { .. } | RoundedPlace::Variable(_) => continue,
            };
            match analog.instance_position(&rounded.label) {
                Some(index) => found.add(CastInstance { index, probes, time }),
                None if probes.or(time).is_none() => {}
                None => return Err(ForwardSensitivity::internal(format!("`{}` has no analog code, whose reads a cast rounds", rounded.label))),
            }
        }
        Ok(found)
    }

    /// Adds what `more` says of its instance.
    fn add(&mut self, more: CastInstance) {
        match self.0.iter_mut().find(|known| known.index == more.index) {
            Some(known) => {
                known.probes = known.probes.or(more.probes);
                known.time = known.time.or(more.time);
            }
            None => self.0.push(more),
        }
    }

    /// Whether some instance rounds a potential, a flow, the output of a site or the time.
    pub(super) fn round_the_solution(&self) -> bool {
        self.0.iter().any(|cast| cast.entry().is_some())
    }

    /// The equations of the instances of `analog` that round a potential, a flow or the output of a site, in order.
    pub(super) fn rounding_equations(&self, analog: &Assembly) -> Vec<usize> {
        let rounding = self.0.iter().filter(|cast| cast.probes.is_some());
        rounding.flat_map(|cast| analog.instance_equations(cast.index)).collect::<BTreeSet<_>>().into_iter().collect()
    }

    /// Whether the instance `index` is one of them and reads what is marked.
    fn reads(&self, index: usize, analog: &Assembly, unknowns: &[bool], slots: &[SlotMark]) -> Result<bool> {
        Ok(self.0.iter().any(|cast| cast.index == index) && analog.instance_reads(index, unknowns, slots)?)
    }

    /// [`Assembly::equations_reached`], with every equation of such an instance that reads what is marked.
    pub(super) fn equations_reached(&self, analog: &Assembly, unknowns: &[bool], slots: &[SlotMark]) -> Result<Vec<usize>> {
        let mut equations = analog.equations_reached(unknowns, slots)?;
        for cast in &self.0 {
            if analog.instance_reads(cast.index, unknowns, slots)? {
                equations.extend(analog.instance_equations(cast.index));
            }
        }
        Ok(equations)
    }

    /// [`Assembly::crossing_reads`], where a crossing of such an instance reads all the instance does.
    pub(super) fn crossing_reads(&self, analog: &Assembly, watch: (usize, usize), unknowns: &[bool], slots: &[SlotMark]) -> Result<bool> {
        Ok(analog.crossing_reads(watch, unknowns, slots)? || self.reads(watch.0, analog, unknowns, slots)?)
    }

    /// [`Assembly::observed_reads`], where a flow of such an instance reads all the instance does.
    pub(super) fn observed_reads(&self, analog: &Assembly, observed: ObservedValue<'_>, unknowns: &[bool], slots: &[SlotMark]) -> Result<bool> {
        if analog.observed_reads(observed, unknowns, slots)? {
            return Ok(true);
        }
        match observed {
            ObservedValue::Flow { instance, .. } => analog.instance_position(instance).map_or(Ok(false), |index| self.reads(index, analog, unknowns, slots)),
            ObservedValue::Variable { .. } => Ok(false),
        }
    }

    /// The instances that round something that `moved`, each with the entry of the request that says so.
    pub(super) fn rounding(&self, moved: &MovedReads<'_>, analog: &Assembly) -> Result<Vec<(usize, usize)>> {
        let mut rounding = Vec::new();
        for cast in &self.0 {
            let probes = match cast.probes {
                Some(entry) if Self::probes_moved(cast.index, moved, analog)? => Some(entry),
                _ => None,
            };
            let entry = probes.or(cast.time.filter(|_| moved.instant));
            rounding.extend(entry.map(|entry| (cast.index, entry)));
        }
        Ok(rounding)
    }

    /// Whether a potential or a flow that the instance `index` reads, or the output of a site of it, `moved`.
    fn probes_moved(index: usize, moved: &MovedReads<'_>, analog: &Assembly) -> Result<bool> {
        Ok(moved.instant || analog.instance_reads(index, moved.unknowns, &[])? || analog.instance_keeps(index, moved.unknowns, moved.slots)?)
    }

    /// The entry of an instance whose rounding hides how the expression of a crossing changes with the time, in the instance of the crossing
    /// or in one that feeds what it reads; `None` when the slope of the expression is known.
    pub(super) fn hiding_the_slope(&self, place: &CrossingPlace, blocks: &MatrixBlocks, size: usize, analog: &Assembly) -> Result<Option<usize>> {
        for cast in &self.0 {
            let Some(entry) = cast.entry() else { continue };
            let mut fed = vec![false; size];
            for equation in analog.instance_equations(cast.index) {
                fed[equation] = true;
            }
            let fed = blocks.reached(fed, &[], |unknowns, slots| self.equations_reached(analog, unknowns, slots))?;
            if place.watch.0 == cast.index || self.crossing_reads(analog, place.watch, &fed, &[])? {
                return Ok(Some(entry));
            }
        }
        Ok(None)
    }
}
