//! The parameter cone of one device type (ABI §9.3, Annex D): the digital functions whose reads derive from parameters and session nets alone, run in
//! dependency order over a point. It gives the nets the cone writes the values that go with the parameters, and says whether every where condition of the
//! device holds: that is the one place where a shape states the bounds of a parameter, so the kit gives no function a value the cone refuses.

use std::collections::BTreeSet;

use piperine_abi::caller::DeviceHandle;
use piperine_abi::function_kind::FunctionKind;
use piperine_abi::shape::specification::{Aspect, DiscretePinFlag, FunctionSpecification, LinkageKind, Read};
use piperine_abi::shape::view::ShapeView;

use crate::guarded_call::{EntryAnswer, EntryBuffers, PartialDemand, PointReads};
use crate::operands::{OperandGenerator, OperandPoint, OperandScale, OrdinaryParameters};

/// What the cone says of the parameters of a point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConeVerdict {
    /// Every where condition holds.
    Admitted,
    /// A where condition does not hold, or a function of the cone faulted.
    Refused,
    /// A function of the cone asked for another shape.
    NeedsAnotherShape,
}

/// The functions of the cone, each after the ones it reads from, and the where conditions they decide.
#[derive(Clone, Debug)]
pub struct ParameterCone {
    functions: Vec<u32>,
    conditions: Vec<u32>,
}

impl ParameterCone {
    /// The cone of the shape `view` reads.
    pub fn of(view: &ShapeView<'_>) -> ParameterCone {
        let tables = view.tables();
        let given = |kind: LinkageKind| !matches!(kind, LinkageKind::Private | LinkageKind::Port);
        let mut derived: BTreeSet<u32> = view.discrete_pins().filter(|(_, pin)| given(pin.linkage.kind())).map(|(index, _)| index.position()).collect();
        let mut functions: Vec<u32> = Vec::new();
        loop {
            let joins = |(position, function): &(u32, &FunctionSpecification<'_>)| !functions.contains(position) && Self::derives(function, &derived);
            let Some((position, function)) = (0..).zip(&tables.functions).find(joins) else { break };
            derived.extend(function.writes.iter().filter(|typed| typed.write.aspect() == Aspect::DiscretePinValue).map(|typed| typed.write.index()));
            functions.push(position);
        }
        let decided = |position: &u32| derived.contains(position) && tables.discrete_pins[*position as usize].has_flag(DiscretePinFlag::WhereCondition);
        ParameterCone { functions, conditions: (0..tables.discrete_pins.len() as u32).filter(decided).collect() }
    }

    /// Whether `function` is a digital one that reads only nets of `derived` and the environment.
    fn derives(function: &FunctionSpecification<'_>, derived: &BTreeSet<u32>) -> bool {
        let reads = |read: Read| match read.aspect() {
            Aspect::DiscretePinValue => derived.contains(&read.index()),
            Aspect::MinimumConductance | Aspect::SourceScale => true,
            _ => false,
        };
        FunctionKind::of(function) == FunctionKind::Digital && function.reads.iter().all(|typed| reads(typed.read))
    }

    /// Whether the function at `position` is in the cone.
    pub fn holds(&self, position: u32) -> bool {
        self.functions.contains(&position)
    }

    /// Runs the cone over `point`, whose derived nets take the values its functions write.
    pub fn run(&self, handle: &DeviceHandle, view: &ShapeView<'_>, point: &mut OperandPoint) -> ConeVerdict {
        for position in &self.functions {
            let function = &view.tables().functions[*position as usize];
            let mut buffers = EntryBuffers::new(&function.reads, &function.writes, function.partials.len(), 0);
            let answer = buffers.evaluate(handle, *position, PointReads::of(point, &function.reads).bytes(), PartialDemand::None);
            match answer {
                EntryAnswer::Evaluated { writes, .. } => Self::keep(function, &writes, point),
                EntryAnswer::NeedsAnotherShape(_) => return ConeVerdict::NeedsAnotherShape,
                _ => return ConeVerdict::Refused,
            }
        }
        let held = self.conditions.iter().all(|condition| point.discrete_net(*condition).is_some_and(|net| net.holds()));
        if held { ConeVerdict::Admitted } else { ConeVerdict::Refused }
    }

    /// Puts the pins `function` wrote at rest on their new bytes.
    fn keep(function: &FunctionSpecification<'_>, writes: &[Vec<u8>], point: &mut OperandPoint) {
        for (typed, bytes) in function.writes.iter().zip(writes).filter(|(typed, _)| typed.write.aspect() == Aspect::DiscretePinValue) {
            point.rest_pin_on(typed.write.index(), bytes);
        }
    }
}

/// The points one instance is tried at: drawn once, their parameters inside the bounds its where conditions state.
pub struct PointSource<'s> {
    handle: &'s DeviceHandle,
    view: &'s ShapeView<'s>,
    cone: ParameterCone,
    generator: OperandGenerator,
}

impl<'s> PointSource<'s> {
    /// The most values tried for one parameter before it is left as it is.
    const PARAMETER_DRAWS: usize = 12;

    /// The source of the points of `handle`, whose shape `view` reads.
    pub fn new(handle: &'s DeviceHandle, view: &'s ShapeView<'s>) -> PointSource<'s> {
        PointSource { handle, view, cone: ParameterCone::of(view), generator: OperandGenerator::new() }
    }

    /// The cone of the instance.
    pub fn cone(&self) -> &ParameterCone {
        &self.cone
    }

    /// One point per scale of `OperandScale::POINTS`; the parameters named in `given` start from the bytes beside their names.
    pub fn points(&mut self, given: &[(String, Vec<u8>)]) -> Vec<OperandPoint> {
        let mut resting = OperandPoint::resting(self.view, given);
        let admitted = self.cone.run(self.handle, self.view, &mut resting) == ConeVerdict::Admitted;
        OperandScale::POINTS.into_iter().map(|scale| self.point(&resting, scale, admitted)).collect()
    }

    /// A point of `scale`. When the parameters at rest are not `admitted` themselves, no other value of one can be judged, and they stay.
    fn point(&mut self, resting: &OperandPoint, scale: OperandScale, admitted: bool) -> OperandPoint {
        let mut point = self.generator.point(self.view, resting, scale);
        if admitted && scale != OperandScale::Rest {
            self.change(&mut point, &OrdinaryParameters::of(self.view), scale);
        }
        self.cone.run(self.handle, self.view, &mut point);
        point
    }

    /// Gives the parameters at `positions` other values, as many as the cone admits: all at once, else each half by itself.
    fn change(&mut self, point: &mut OperandPoint, positions: &[u32], scale: OperandScale) {
        let mut changed = point.clone();
        for position in positions {
            let present = point.discrete_net(*position).map(|net| net.value().to_vec()).unwrap_or_default();
            let layout = self.view.tables().discrete_pins[*position as usize].layout;
            changed.rest_pin_on(*position, &self.generator.another_value(layout, &present, scale));
        }
        if self.cone.run(self.handle, self.view, &mut changed) == ConeVerdict::Admitted {
            *point = changed;
        } else if positions.len() > 1 {
            let (first, second) = positions.split_at(positions.len() / 2);
            self.change(point, first, scale);
            self.change(point, second, scale);
        }
    }

    /// Another value for the parameter at `position` than the one it has with `given`: one the where conditions admit, or that asks for another shape.
    pub fn another_parameter_value(&mut self, position: u32, given: &[(String, Vec<u8>)]) -> Option<Vec<u8>> {
        let resting = OperandPoint::resting(self.view, given);
        let present = resting.discrete_net(position)?.value().to_vec();
        let layout = self.view.tables().discrete_pins.get(position as usize)?.layout;
        (0..Self::PARAMETER_DRAWS).find_map(|draw| {
            let scale = if draw % 2 == 0 { OperandScale::Ordinary } else { OperandScale::Mixed };
            let value = self.generator.another_value(layout, &present, scale);
            (value != present && self.admits(&resting, position, &value)).then_some(value)
        })
    }

    /// Whether the cone takes `value` for the parameter at `position` of `point`.
    pub fn admits(&self, point: &OperandPoint, position: u32, value: &[u8]) -> bool {
        let mut changed = point.clone();
        changed.rest_pin_on(position, value);
        self.cone.run(self.handle, self.view, &mut changed) != ConeVerdict::Refused
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instance::InstanceRecipe;
    use crate::sample_devices::{SampleDefect, SampleDevice};

    #[test]
    fn a_parameter_never_leaves_the_bounds_its_where_condition_states() {
        let recipe = InstanceRecipe::plain(SampleDevice::device_type(SampleDefect::None));
        let handle = recipe.create().unwrap_or_else(|failure| panic!("{failure:?}"));
        let view = ShapeView::of(handle.shape()).expect("the view reads the shape");
        let mut source = PointSource::new(&handle, &view);
        assert!(source.cone().holds(SampleDevice::CONDITION) && !source.cone().holds(SampleDevice::CURRENT));
        let parameter = SampleDevice::RESISTANCE;
        let resistances: Vec<f64> = source.points(&[]).iter().filter_map(|point| Some(f64::from_le_bytes(point.discrete_net(parameter)?.value().try_into().ok()?))).collect();
        assert_eq!(resistances.len(), OperandScale::POINTS.len());
        assert!(resistances.iter().all(|resistance| *resistance > 0.0), "{resistances:?}");
        assert!(resistances.iter().any(|resistance| *resistance != SampleDevice::DEFAULT_RESISTANCE), "{resistances:?}");
        let resting = OperandPoint::resting(&view, &[]);
        assert!(!source.admits(&resting, parameter, &(-1.0f64).to_le_bytes()));
        let other = source.another_parameter_value(parameter, &[]).expect("another resistance");
        assert!(source.admits(&resting, parameter, &other));
    }
}
