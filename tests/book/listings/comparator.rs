//! The comparator of the Book's chapter "Writing a device", written with the attributes.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::{BIT, LOW};
use piperine_abi::lens::{CommitSiteHandle, FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{ContinuousPinIndex, CrossingIndex, DiscretePinIndex, EventPinIndex, FunctionIndex, ReactionIndex};
use piperine_abi_macros::{device_code, shape_tables};
use piperine_device_fixtures::circuit::VoltageSource;
use piperine_solver::prelude::NetKey;
use piperine_solver::prelude::{AnalysisContext, BindPort, CircuitBuilder, ParamValue, TransientAnalysisOptions};

// listing code
/// A comparator: `out` is high while `plus` is above `minus`.
pub struct Comparator;

/// Where each entry of a comparator's shape is.
#[shape_tables]
pub struct ComparatorTables {
    #[continuous_pin(linkage = port(0))]
    plus: ContinuousPinIndex,
    #[continuous_pin(linkage = port(1))]
    minus: ContinuousPinIndex,
    #[discrete_pin(linkage = port(2), layout = BIT, initial_value = LOW)]
    out: DiscretePinIndex,
    #[event_pin(linkage = start)]
    start: EventPinIndex,
    #[event_pin(linkage = private)]
    rose: EventPinIndex,
    #[event_pin(linkage = private)]
    fell: EventPinIndex,
    #[crossing(event_pin = rose)]
    rising: CrossingIndex,
    #[crossing(event_pin = fell)]
    falling: CrossingIndex,
}

#[device_code(tables = ComparatorTables)]
impl Comparator {
    /// The two values whose passage through zero the solver locates.
    #[function]
    fn difference(
        &self,
        #[read(continuous_pin_value(tables.plus))] plus: f64,
        #[read(continuous_pin_value(tables.minus))] minus: f64,
        #[write(crossing_value(tables.rising))] rising: &mut f64,
        #[write(crossing_value(tables.falling))] falling: &mut f64,
    ) -> Result<(), Fault> {
        *rising = plus - minus;
        *falling = minus - plus;
        Ok(())
    }

    /// Sets the output: by the direction of the crossing, or at the start by comparing.
    #[reaction(triggering_events(tables.start, tables.rose, tables.fell))]
    fn decide(
        &self,
        #[read(event_pin_fired(tables.rose))] rose: u8,
        #[read(event_pin_fired(tables.fell))] fell: u8,
        #[read(continuous_pin_value(tables.plus))] plus: f64,
        #[read(continuous_pin_value(tables.minus))] minus: f64,
        #[commit_site(discrete_pin_value(tables.out), length = 1)] out: CommitSiteHandle<'_, '_>,
    ) -> Result<ReactionOutcome, Fault> {
        let high = if rose == 1 { 1_u8 } else if fell == 1 { 0_u8 } else { u8::from(plus > minus) };
        out.commit(&high, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
}
// end listing

impl Comparator {
    /// The shape every comparator shares.
    fn shape() -> SharedShape {
        let mut shape = ShapeBuilder::new();
        let tables = ComparatorTables::declare(&mut shape);
        Comparator::declare_code(&mut shape, &tables);
        shape.freeze().expect("the shape follows the rules")
    }

    /// The device type the solver instantiates, built once.
    pub fn device_type() -> &'static RawDeviceType {
        static DEVICE_TYPE: OnceLock<RawDeviceType> = OnceLock::new();
        DEVICE_TYPE.get_or_init(|| RawDeviceType::implemented_by::<Comparator>("Comparator"))
    }
}

impl DeviceImplementation for Comparator {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        SHAPE.get_or_init(Comparator::shape)
    }

    fn create(_values: &ParameterValues<'_>) -> Result<(Comparator, SharedShape), Fault> {
        Ok((Comparator, Comparator::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        self.evaluate_function(function, frame)
    }

    fn react(&self, reaction: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        self.run_reaction(reaction, frame)
    }
}

/// A comparator between two voltage sources, run for a while.
pub struct ComparatorRun;

impl ComparatorRun {
    /// The value of `out` after 2 microseconds with `plus` volts on the first input and `minus` volts on the second.
    pub fn output(plus: f64, minus: f64) -> u8 {
        let mut builder = CircuitBuilder::new("comparator");
        let ground = builder.ground();
        let upper = builder.node("upper");
        let lower = builder.node("lower");
        builder.device(VoltageSource::module(), "plus_source", &[("dc", ParamValue::Real(plus))], &[BindPort::Node(upper.clone()), BindPort::Node(ground.clone())]);
        builder.device(VoltageSource::module(), "minus_source", &[("dc", ParamValue::Real(minus))], &[BindPort::Node(lower.clone()), BindPort::Node(ground)]);
        builder.device(Comparator::device_type(), "comparator", &[], &[BindPort::Node(upper), BindPort::Node(lower), BindPort::Net("out".to_string())]);
        let mut circuit = builder.build().expect("the circuit binds");
        circuit.transient(TransientAnalysisOptions::new(2.0e-6, 1.0e-7), AnalysisContext::default()).expect("the analysis starts").solve().expect("the run solves");
        let bound = circuit.bound();
        bound.digital.read(bound.names.nets[&NetKey::Wire("out".into())])[0]
    }
}
