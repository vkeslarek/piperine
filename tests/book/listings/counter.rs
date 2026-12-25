//! The counter with a clock of its own, of the Book's chapter "Writing a device": its registers are private pins, its
//! reaction `run` is written by hand and its other function and reaction with the attributes.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::{BIT, BYTE, F64, LOW};
use piperine_abi::lens::{CommitSiteHandle, FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, ShapeRefused, SharedShape};
use piperine_abi::shape::index::{
    CommitSiteIndex, ContinuousPinIndex, DiscretePinIndex, EventPinIndex, FunctionIndex, ReactionIndex, ReadPosition,
};
use piperine_abi::shape::specification::{CommitSiteSpecification, ReactionSpecification, Read};
use piperine_abi_macros::{device_code, shape_tables};
use piperine_device_fixtures::circuit::{SineSource, VoltageSource};
use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_device_fixtures::digital::Timer;
use piperine_solver::prelude::NetKey;
use piperine_solver::prelude::{AnalysisContext, BindPort, CircuitBuilder, ParamValue, TransientAnalysisOptions};

// listing tables
/// A counter with a clock of its own. Its registers are private pins.
pub struct Counter;

/// Where each entry of a counter's shape is.
#[shape_tables]
pub struct CounterTables {
    #[discrete_pin(linkage = port(0), layout = BIT)]
    reset: DiscretePinIndex,
    #[discrete_pin(linkage = port(1), layout = BIT, initial_value = LOW)]
    out: DiscretePinIndex,
    #[continuous_pin(linkage = port(2))]
    control: ContinuousPinIndex,
    #[discrete_pin(linkage = parameter, layout = F64, initial_value = 1.0e-6_f64)]
    period: DiscretePinIndex,
    #[discrete_pin(linkage = resolution, layout = F64)]
    resolution: DiscretePinIndex,
    #[discrete_pin(linkage = private, layout = BYTE, initial_value = 0_u8)]
    count: DiscretePinIndex,
    #[discrete_pin(linkage = private, layout = F64, initial_value = 0.0_f64)]
    counted_until: DiscretePinIndex,
    #[discrete_pin(linkage = private, layout = BYTE, initial_value = 9_u8)]
    top: DiscretePinIndex,
    #[event_pin(linkage = start)]
    start: EventPinIndex,
    #[event_pin(linkage = private)]
    restart: EventPinIndex,
    #[event_pin(linkage = private)]
    wake: EventPinIndex,
    #[event_pin(linkage = private)]
    sample: EventPinIndex,
}
// end listing

// listing code
#[device_code(tables = CounterTables)]
impl Counter {
    /// Fires `restart` in the microstep in which `reset` goes from low to high.
    #[function]
    fn reset_rose(
        &self,
        #[read(discrete_pin_value(tables.reset))] now: u8,
        #[read(discrete_pin_previous(tables.reset))] before: u8,
        #[read(discrete_pin_changed(tables.reset))] changed: u8,
        #[write(event_pin_fired(tables.restart))] fired: &mut u8,
    ) -> Result<(), Fault> {
        *fired = u8::from(changed == 1 && now == 1 && before == 0);
        Ok(())
    }

    /// Reads the control voltage and programs the top of the count: one count per 100 mV.
    #[reaction(triggering_events(tables.sample))]
    fn program(
        &self,
        #[read(continuous_pin_value(tables.control))] control: f64,
        #[commit_site(discrete_pin_value(tables.top), length = 1)] top: CommitSiteHandle<'_, '_>,
    ) -> Result<ReactionOutcome, Fault> {
        let counts = (control / 0.1).round().clamp(1.0, 255.0) as u8;
        top.commit(&counts, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
}
// end listing

// listing specification
impl Counter {
    /// The position of `run` in `reactions`: after `program`, the one reaction the attributes declared.
    const RUN: ReactionIndex = ReactionIndex::at(1);

    /// What `run` is triggered by, reads and may commit to.
    fn run_specification(tables: &CounterTables) -> ReactionSpecification<'static> {
        let mut specification = ReactionSpecification::new("run");
        specification.triggered_by(tables.start);
        specification.triggered_by(tables.restart);
        specification.triggered_by(tables.wake);
        specification.read::<u8>(Read::discrete_pin_value(tables.count));              // read 0
        specification.read::<f64>(Read::discrete_pin_value(tables.counted_until));     // read 1
        specification.read::<u8>(Read::discrete_pin_value(tables.top));                // read 2
        specification.read::<u8>(Read::discrete_pin_value(tables.out));              // read 3
        specification.read::<f64>(Read::discrete_pin_value(tables.period));            // read 4
        specification.read::<f64>(Read::discrete_pin_value(tables.resolution));        // read 5
        specification.read::<u8>(Read::event_pin_fired(tables.restart));             // read 6
        specification.read::<f64>(Read::time());                                       // read 7
        specification.read::<i64>(Read::tick());                                       // read 8
        specification.read::<i64>(Read::horizon());                                    // read 9
        specification.commit_site(CommitSiteSpecification::discrete_pin(tables.count, 0, 1));          // site 0
        specification.commit_site(CommitSiteSpecification::discrete_pin(tables.counted_until, 0, 8));  // site 1
        specification.commit_site(CommitSiteSpecification::discrete_pin(tables.out, 0, 1));            // site 2
        specification.commit_site(CommitSiteSpecification::event_pin(tables.sample));            // site 3
        specification.commit_site(CommitSiteSpecification::event_pin(tables.wake).replaces_pending()); // site 4
        specification
    }
}
// end listing

// listing frame
impl Counter {
    /// Runs the counter's own clock as far as it safely can, and asks to be woken for the rest.
    fn run_from_frame(&self, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        let mut count = frame.read::<u8>(ReadPosition::at(0))?;
        let mut counted_until = frame.read::<f64>(ReadPosition::at(1))?;
        let top = frame.read::<u8>(ReadPosition::at(2))?;
        let out = frame.read::<u8>(ReadPosition::at(3))?;
        let period = frame.read::<f64>(ReadPosition::at(4))?;
        let resolution = frame.read::<f64>(ReadPosition::at(5))?;
        let restarted = frame.read::<u8>(ReadPosition::at(6))?;
        let time = frame.read::<f64>(ReadPosition::at(7))?;
        let tick = frame.read::<i64>(ReadPosition::at(8))?;
        let horizon = frame.read::<i64>(ReadPosition::at(9))?;

        if restarted == 1 {
            count = 0;
            counted_until = time;
        }

        // Nothing this reaction depends on can change before the horizon,
        // so its own clock may run that far. A commit lands on the nearest tick: allow half of one.
        let safe_until = time + (horizon - tick) as f64 * resolution + 0.5 * resolution;
        let mut wrapped_at = None;
        while wrapped_at.is_none() && counted_until + period <= safe_until {
            counted_until += period;
            if count >= top {
                count = 0;
                wrapped_at = Some(counted_until);      // the first visible action: stop here
            } else {
                count += 1;
            }
        }

        if let Some(at) = wrapped_at {
            frame.commit_site(CommitSiteIndex::at(2)).commit(&(1 - out), at - time)?;   // the edge keeps its exact time
            frame.commit_site(CommitSiteIndex::at(3)).fire(at - time)?;            // sample the control voltage then
        }
        frame.commit_site(CommitSiteIndex::at(0)).commit(&count, 0.0)?;
        frame.commit_site(CommitSiteIndex::at(1)).commit(&counted_until, 0.0)?;
        frame.commit_site(CommitSiteIndex::at(4)).fire(counted_until + period - time)?;   // wake me for the next count
        Ok(ReactionOutcome::Continue)
    }
}
// end listing

// listing wiring
impl Counter {
    /// The shape every counter shares.
    fn shape() -> Result<SharedShape, ShapeRefused> {
        let mut shape = ShapeBuilder::new();
        let tables = CounterTables::declare(&mut shape);
        Counter::declare_code(&mut shape, &tables);              // `reset_rose`, and `program` as reaction 0
        shape.reaction(Counter::run_specification(&tables));     // `run` as reaction 1
        shape.freeze()
    }
}

impl DeviceImplementation for Counter {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        SHAPE.get_or_init(|| Counter::shape().expect("the shape of a counter passes validation"))
    }
    fn create(_values: &ParameterValues<'_>) -> Result<(Counter, SharedShape), Fault> {
        Ok((Counter, Counter::default_shape().clone()))
    }
    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        self.evaluate_function(function, frame)
    }
    fn react(&self, reaction: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        if reaction == Counter::RUN { self.run_from_frame(frame) } else { self.run_reaction(reaction, frame) }
    }
}
// end listing

impl Counter {
    /// The device type the solver instantiates, built once.
    pub fn device_type() -> &'static RawDeviceType {
        static DEVICE_TYPE: OnceLock<RawDeviceType> = OnceLock::new();
        DEVICE_TYPE.get_or_init(|| RawDeviceType::implemented_by::<Counter>("Counter"))
    }
}

/// A counter in a circuit, run for a while, with or without an analog circuit beside it that makes the solver
/// reject steps.
pub struct CounterRun {
    /// Whether the analog circuit that forces rejections is in the circuit.
    pub with_rejections: bool,
    /// The seconds between two toggles of the net that drives `reset`, when one does.
    pub reset_half_period: Option<f64>,
}

/// What a run of the counter leaves.
pub struct CounterOutcome {
    /// The value of `out` at the stop time.
    pub out: u8,
    /// How many steps the solver rejected.
    pub rejected_steps: usize,
}

impl CounterRun {
    /// The control voltage, in volts: five counts at 100 mV each.
    pub const CONTROL: f64 = 0.5;

    /// Runs the counter until `stop` seconds and reads its output.
    pub fn until(&self, stop: f64) -> CounterOutcome {
        let mut builder = CircuitBuilder::new("counter");
        let ground = builder.ground();
        let control = builder.node("control");
        builder.device(VoltageSource::module(), "control_source", &[("dc", ParamValue::Real(Self::CONTROL))], &[BindPort::Node(control.clone()), BindPort::Node(ground.clone())]);
        let net = |name: &str| BindPort::Net(name.to_string());
        builder.device(Counter::device_type(), "counter", &[], &[net("reset"), net("out"), BindPort::Node(control)]);
        if self.with_rejections {
            let top = builder.node("top");
            let middle = builder.node("middle");
            builder.device(SineSource::module(), "sine", &[("amp", ParamValue::Real(1.0)), ("freq", ParamValue::Real(1.0e6))], &[BindPort::Node(top.clone()), BindPort::Node(ground.clone())]);
            CircuitBuilding::add_resistor(&mut builder, "resistor", 1.0e3, &top, &middle);
            CircuitBuilding::add_capacitor(&mut builder, "capacitor", 1.0e-10, &middle, &ground);
        }
        if let Some(half) = self.reset_half_period {
            builder.device(Timer::module(), "reset_clock", &[("half", ParamValue::Real(half))], &[net("reset")]);
        }
        let mut circuit = builder.build().expect("the circuit binds");
        let result = circuit.transient(TransientAnalysisOptions::new(stop, 1.0e-6), AnalysisContext::default()).expect("the analysis starts").solve().expect("the run solves");
        let rejected_steps = result.stats.steps_rejected;
        let bound = circuit.bound();
        CounterOutcome { out: bound.digital.read(bound.names.nets[&NetKey::Wire("out".into())])[0], rejected_steps }
    }
}
