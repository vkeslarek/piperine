//! What moves in a design whatever its values are: from the params of a request, the samples and the time, through every definition
//! and reaction, to the reals they write. It is told before a run what the run could only find out too late: that a tangent reaches
//! a reaction that may be called once only, or a carrier that holds none.

use piperine_abi::shape::specification::Aspect;

use crate::error::DigitalError;
use crate::net::DigitalNetId;
use crate::plan::{DigitalBinding, DigitalPlan};
use crate::reading::{CellReading, CellSource, PinAspect};

use super::ParamSeeds;
use super::leaves::RealTable;

/// The nets whose reals can move with some param of a request.
pub(crate) struct TangentReach<'p> {
    /// The plan of the engine.
    plan: &'p DigitalPlan,
    /// Where its nets hold reals.
    reals: &'p RealTable,
    /// By net: whether it moves.
    moving: Vec<bool>,
}

impl<'p> TangentReach<'p> {
    /// Refuses by name what a run of `plan` with gradients of `seeds` cannot carry.
    pub(crate) fn check(plan: &'p DigitalPlan, reals: &'p RealTable, seeds: &[ParamSeeds]) -> Result<(), DigitalError> {
        if plan.holds_units() {
            let units: Vec<&str> = plan.fused.unit_paths(&plan.instances).collect();
            return Err(DigitalError::gradients(format!("a run with gradients is unfused, and the design holds the units {}", units.join(", "))));
        }
        let mut reach = TangentReach { plan, reals, moving: vec![false; plan.nets.len()] };
        for seed in seeds.iter().flat_map(|param| &param.nets) {
            reach.moving[seed.net.0 as usize] = true;
        }
        while reach.grow() {}
        reach.refuse_once_only()?;
        reach.refuse_narrow()
    }

    /// Adds what the definitions and the reactions write from what moves; whether that was anything new.
    fn grow(&mut self) -> bool {
        let plan = self.plan;
        let mut written: Vec<DigitalNetId> = Vec::new();
        for node in (0..plan.dag().len()).map(|index| plan.dag().function(index)) {
            let instance = node.instance as usize;
            if self.moves(instance, &plan.readings[instance].functions[node.function_index as usize].reads) {
                written.extend(&node.writes);
            }
        }
        for (instance, reading) in plan.readings.iter().enumerate() {
            for reaction in reading.reactions.iter().filter(|reaction| self.moves(instance, &reaction.reads)) {
                written.extend(reaction.statements.iter().filter_map(|statement| plan.instances[instance].pins[statement.pin].net()));
            }
        }
        let mut grew = false;
        for net in written {
            let leaves = self.reals.leaves(net);
            if leaves.is_real() || leaves.is_narrow() {
                grew |= !std::mem::replace(&mut self.moving[net.0 as usize], true);
            }
        }
        grew
    }

    /// Whether a real among the reads `cells` of `instance` moves: a sample, the time, or a net that does.
    fn moves(&self, instance: usize, cells: &[CellReading]) -> bool {
        cells.iter().any(|cell| match cell.source {
            CellSource::Pin { aspect: PinAspect::Changed, .. } => false,
            CellSource::Pin { pin, .. } => match self.plan.instances[instance].pins[pin] {
                DigitalBinding::Sample(_) => true,
                binding => binding.net().is_some_and(|net| self.moving[net.0 as usize]),
            },
            CellSource::Ambient(read) => read == Aspect::Time,
            CellSource::Nothing => false,
        })
    }

    /// Refuses an `IRREVERSIBLE` reaction that reads what moves and writes a real carrier: it cannot be called again for the
    /// difference. A record it makes is no carrier, and its reals are missing by name.
    fn refuse_once_only(&self) -> Result<(), DigitalError> {
        for (place, (instance, reading)) in self.plan.instances.iter().zip(self.plan.readings.iter().enumerate()) {
            for reaction in reading.reactions.iter().filter(|reaction| reaction.irreversible && self.moves(instance, &reaction.reads)) {
                let mut written = reaction.statements.iter().filter_map(|statement| place.pins[statement.pin].net());
                if let Some(net) = written.find(|net| self.reals.leaves(*net).is_real() && !self.plan.nets[net.0 as usize].record) {
                    return Err(DigitalError::gradients(format!(
                        "reaction `{}` of `{}` is IRREVERSIBLE and writes the real net `{}` from what moves with a param: it cannot be called again to take its derivative",
                        reaction.name, place.path, self.plan.nets[net.0 as usize].name
                    )));
                }
            }
        }
        Ok(())
    }

    /// Refuses a carrier of single precision that moves: only an `f64` holds a derivative (design D23).
    fn refuse_narrow(&self) -> Result<(), DigitalError> {
        let mut nets = self.plan.nets.iter().enumerate().filter(|(net, _)| self.moving[*net]);
        match nets.find(|(net, _)| self.reals.leaves(DigitalNetId(*net as u32)).is_narrow()) {
            Some((_, spec)) => Err(DigitalError::gradients(format!("the net `{}` holds an f32 that moves with a param, and only an f64 carries a derivative", spec.name))),
            None => Ok(()),
        }
    }
}
