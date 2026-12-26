//! The shape of each `analog-operators` form: delay sites, noise
//! inputs, session parameter pins and trace watches. Each test builds the body `Op(a)` by hand
//! (`piperine-ir`'s `tests/support/operators.rs`) and reads its shape entry by entry; every
//! expected entry is written from the design (mechanisms 2 to 6) and the ABI, and every shape
//! passes the validator.

use super::shape_entry::ShapeEntry;
use piperine_abi::raw::{
    RawDeviceType, GROUND, RawRead, RawShape, RawWrite, SESSION_DEFAULT, aspect, linkage_flag, linkage_kind, small_signal_source_kind, term_operator,
};
use piperine_abi::validate::Validator;
use piperine_ir::{BodyId, ValueEnvironment, Expression, Ir, NoiseSource, ValueType, HistoryOperator, HistoryRole};
use piperine_plan::{BodyPlan, FunctionPlan, PlanMode, Modules, PlanNetlist, PlanSource, PlanTarget, PlanTerm, TraceLog};

use piperine_ir_fixtures::operators;

use operators::{Operators, OperatorWrites};

/// Entries of a shape the operator tests read by name: the plan, pin, term and function names, and the terms function.
struct Find;

impl Find {
    /// The plan of the only body of `ir`.
    fn plan(ir: &Ir) -> BodyPlan {
        BodyPlan::build(ir.bodies().next().expect("a body")).expect("the body plans")
    }

    /// The names of the continuous pins and of the discrete pins of a shape, each in table order.
    fn pin_names<'s>(shape: &'s RawShape<'_>) -> (Vec<&'s str>, Vec<&'s str>) {
        (shape.continuous_pins.iter().map(|p| p.name.as_str()).collect(), shape.discrete_pins.iter().map(|p| p.name.as_str()).collect())
    }

    /// The names of the terms of a shape, in order.
    fn term_names<'s>(shape: &'s RawShape<'_>) -> Vec<&'s str> {
        shape.terms.iter().map(|t| t.name.as_str()).collect()
    }

    /// The names of the functions of a shape, in order.
    fn function_names<'s>(shape: &'s RawShape<'_>) -> Vec<&'s str> {
        shape.functions.iter().map(|f| f.name.as_str()).collect()
    }

    /// The read of a discrete pin's value.
    fn value(pin: u32) -> RawRead {
        RawRead { aspect: aspect::DISCRETE_PIN_VALUE, index: pin, element: 0 }
    }

    /// The plan of the `terms` function.
    fn terms_plan(plan: &BodyPlan) -> &FunctionPlan {
        plan.functions().iter().find(|f| f.mode == PlanMode::Terms).expect("a terms function")
    }
}

/// The bodies the tests shape.
struct Bodies;

impl Bodies {
    /// `i(a, gnd) +> 0.5 * delay_within(a, td, 2e-9)`.
    fn delayed() -> Ir {
        Operators::ir(|b| {
            let site = Operators::delay_site(b, Some(2e-9));
            OperatorWrites { analog: vec![Operators::contribute_half_the_delay(b, 0)], histories: vec![site], ..OperatorWrites::default() }
        })
    }

    /// `i(a, gnd) +> noise(<density>, "thermal")`, the density being `freq()` when `on_freq`, else `4e-21`.
    fn noisy(on_freq: bool) -> Ir {
        Operators::ir(|b| {
            let source = if on_freq {
                let density = b.expression(Expression::Environment(ValueEnvironment::Frequency), ValueType::F64, Operators::at());
                NoiseSource { name: "n".into(), group: Some("thermal".into()), density, origin: Operators::at() }
            } else {
                Operators::noise_site(b, Some("thermal"))
            };
            OperatorWrites { analog: vec![Operators::contribute_the_noise(b, 0)], noise_sources: vec![source], ..OperatorWrites::default() }
        })
    }

    /// `i(a, gnd) +> simparam("gmin").unwrap_or_default()`.
    fn parameterised() -> Ir {
        Operators::ir(|b| OperatorWrites { analog: vec![Operators::contribute_the_session_parameter(b, 0)], session_parameters: vec![Operators::gmin()], ..OperatorWrites::default() })
    }
}

#[test]
fn a_delay_site_has_its_pin_terms_and_maximum() {
    let ir = Bodies::delayed();
    let plan = Find::plan(&ir);
    let shape = plan.shape();
    // pins: the param `td`, the node `a`, the output `delay0.value` after the derivative pins,
    // and the `max` pin `delay0.max` after the derivative `abstol` pins
    assert_eq!(Find::pin_names(shape), (vec!["a", "delay0.value"], vec!["td", "delay0.max"]));
    let (output, max) = (ShapeEntry::continuous_pin(shape, "delay0.value"), ShapeEntry::discrete_pin(shape, "delay0.max"));
    let (pin, bound) = (shape.continuous_pins.get(output as usize).expect("output"), shape.discrete_pins.get(max as usize).expect("max"));
    assert_eq!(pin.linkage.linkage_kind, linkage_kind::PRIVATE, "the output is a private continuous pin");
    assert_eq!(bound.linkage.linkage_kind, linkage_kind::PRIVATE, "the bound is a private discrete pin");
    // terms: the branch's flow, then DIRECT {u, gnd} and DELAY {u, gnd} naming the `max` pin
    assert_eq!(Find::term_names(shape), ["b0.flow", "delay0.value", "delay0.history"]);
    let terms: Vec<_> = shape.terms.iter().map(|t| (t.operator, t.positive, t.negative, t.maximum_delay)).collect();
    let a = ShapeEntry::continuous_pin(shape, "a");
    assert_eq!(
        terms,
        [
            (term_operator::DIRECT, a, GROUND, SESSION_DEFAULT),
            (term_operator::DIRECT, output, GROUND, SESSION_DEFAULT),
            (term_operator::DELAY, output, GROUND, max)
        ]
    );
    // `terms` reads the node the input reads, the output pin (a tangent slot) and the param `td`;
    // it writes the three terms and then the `TIME` of the history term
    let function = Find::terms_plan(&plan);
    assert_eq!(function.reads, [PlanSource::Node(0), PlanSource::History(HistoryOperator::Delay.site(0)), PlanSource::Param(0)]);
    assert_eq!(function.slots, 2);
    assert_eq!(function.writes, [PlanTarget::Term(PlanTerm::Flow(0)), PlanTarget::Term(PlanTerm::HistoryOutput(HistoryOperator::Delay.site(0))), PlanTarget::Term(PlanTerm::History(HistoryOperator::Delay.site(0))), PlanTarget::HistoryArgument(HistoryOperator::Delay.site(0), HistoryRole::Time)]);
    // partials as (write, slot): the flow reads the output, the output term is the output, the
    // history term `-x` reads the node `x` reads
    assert_eq!(function.partials, [(0, 1), (1, 1), (2, 0)]);
    let f = shape.functions.iter().find(|f| f.name.as_str() == "terms").expect("terms");
    let writes: Vec<RawWrite> = f.writes.iter().copied().collect();
    assert_eq!(writes[3], RawWrite { aspect: aspect::TERM_DELAY, index: 2 });
    // `delay0.max`: a literal bound reads nothing and writes the pin
    assert_eq!(Find::function_names(shape), ["terms", "delay0.max"]);
    let bound_function = plan.functions().iter().find(|f| f.mode.history().is_some_and(|(site, function)| site == HistoryOperator::Delay.site(0) && function.name == "max")).expect("the max function");
    assert!(bound_function.reads.is_empty());
    assert_eq!(bound_function.writes, [PlanTarget::HistoryArgument(HistoryOperator::Delay.site(0), HistoryRole::Maximum)]);
    let g = shape.functions.iter().find(|f| f.name.as_str() == "delay0.max").expect("max");
    assert_eq!(g.writes.iter().copied().collect::<Vec<_>>(), [RawWrite { aspect: aspect::DISCRETE_PIN_VALUE, index: max }]);
    assert_eq!(Validator::check(shape), Ok(()));
}

#[test]
fn a_delay_without_a_maximum_bounds_the_history_by_delay() {
    // D4: the `max` function of a site with no `max` reads `td`'s cone and writes the pin.
    let ir = Operators::ir(|b| {
        let site = Operators::delay_site(b, None);
        OperatorWrites { analog: vec![Operators::contribute_half_the_delay(b, 0)], histories: vec![site], ..OperatorWrites::default() }
    });
    let plan = Find::plan(&ir);
    let bound_function = plan.functions().iter().find(|f| f.mode.history().is_some_and(|(site, function)| site == HistoryOperator::Delay.site(0) && function.name == "max")).expect("the max function");
    assert_eq!(bound_function.reads, [PlanSource::Param(0)]);
    assert_eq!(Validator::check(plan.shape()), Ok(()));
}

#[test]
fn a_body_without_a_new_form_keeps_its_shape() {
    // The pins, terms and functions of a body that uses none of the new forms are what they were.
    let ir = Operators::ir(|b| {
        let value = Operators::expression_builder(b).real(1.0);
        OperatorWrites { analog: vec![Operators::contribute(b, value)], ..OperatorWrites::default() }
    });
    let plan = Find::plan(&ir);
    let shape = plan.shape();
    assert_eq!(Find::pin_names(shape), (vec!["a"], vec!["td"]));
    assert_eq!(Find::term_names(shape), ["b0.flow"]);
    assert_eq!(Find::function_names(shape), ["terms"]);
    assert_eq!(Validator::check(shape), Ok(()));
}

#[test]
fn a_noise_source_is_an_input_with_its_density_function() {
    // ABI §5: one `NOISE` small-signal source after the stimuli; the density is a function that writes its
    // strength; `terms` reads the source's value as a tangent slot.
    let ir = Bodies::noisy(false);
    let plan = Find::plan(&ir);
    let shape = plan.shape();
    let inputs: Vec<(&str, u32)> = shape.small_signal_sources.iter().map(|i| (i.name.as_str(), i.small_signal_source_kind)).collect();
    // the source is named by its group (`thermal`), and is the only input: no limit
    assert_eq!(inputs, [("thermal", small_signal_source_kind::NOISE)]);
    assert!(shape.limits.is_empty());
    let function = Find::terms_plan(&plan);
    assert_eq!(function.reads, [PlanSource::NoiseValue(0)]);
    assert!(PlanSource::NoiseValue(0).is_differentiable() && !PlanSource::NoiseValue(0).is_pin());
    assert_eq!(function.slots, 1);
    assert_eq!(function.partials, [(0, 0)]);
    let noise = plan.functions().iter().find(|f| f.mode == PlanMode::Noise).expect("the density function");
    // the density function always reads the sweep's frequency, so that a fault names it
    assert_eq!(noise.reads, [PlanSource::Frequency]);
    assert_eq!(noise.writes, [PlanTarget::NoiseDensity(0)]);
    let f = shape.functions.iter().find(|f| f.name.as_str() == "noise").expect("noise");
    assert_eq!(f.writes.iter().copied().collect::<Vec<_>>(), [RawWrite { aspect: aspect::SMALL_SIGNAL_SOURCE_STRENGTH, index: 0 }]);
    assert_eq!(Validator::check(shape), Ok(()));
    // a density that reads `freq()` reads the ambient `FREQ`, in the density function only
    let plan = Find::plan(&Bodies::noisy(true));
    let noise = plan.functions().iter().find(|f| f.mode == PlanMode::Noise).expect("the density function");
    assert_eq!(noise.reads, [PlanSource::Frequency]);
    assert_eq!(Find::terms_plan(&plan).reads, [PlanSource::NoiseValue(0)]);
    assert_eq!(Validator::check(plan.shape()), Ok(()));
}

#[test]
fn a_session_parameter_is_a_named_global_optional_pin() {
    // D12: a discrete pin linked to the session parameter of its name, after every other pin, always optional; the read is a discrete `PlanSource::SessionParameter`.
    let ir = Bodies::parameterised();
    let plan = Find::plan(&ir);
    let shape = plan.shape();
    assert_eq!(Find::pin_names(shape), (vec!["a"], vec!["td", "gmin"]));
    let pin = shape.discrete_pins.get(1).expect("the session pin");
    assert_eq!(pin.linkage.linkage_kind, linkage_kind::SESSION_PARAMETER);
    assert_eq!(pin.linkage.flags & linkage_flag::OPTIONAL, linkage_flag::OPTIONAL);
    let function = Find::terms_plan(&plan);
    assert_eq!(function.reads, [PlanSource::SessionParameter(0)]);
    assert_eq!(function.slots, 0);
    let reads: Vec<RawRead> = shape.functions.iter().find(|f| f.name.as_str() == "terms").expect("terms").reads.iter().copied().collect();
    assert_eq!(reads, [Find::value(1)]);
    assert_eq!(Validator::check(shape), Ok(()));
}

/// A supplier with no module: every body has nothing to run.
struct Nothing;

impl Modules for Nothing {
    fn module(&self, _: BodyId) -> Option<&'static RawDeviceType> {
        None
    }
}

#[test]
fn the_netlist_hands_its_session_parameters_to_the_builder() {
    // The netlist keeps the parameters in the order given and the circuit it builds accepts them
    // (their effect on a bound pin is proved with the host, `piperine-api`'s `session_parameters`).
    let ir = Bodies::parameterised();
    let given = [("gmin".to_string(), 1e-9), ("tnom".to_string(), 27.0)];
    let netlist = PlanNetlist::new(&ir).with_session_parameters(&given);
    assert_eq!(netlist.session_parameters(), given);
    assert!(netlist.circuit(&Nothing).is_ok());
    assert!(PlanNetlist::new(&ir).session_parameters().is_empty());
}

#[test]
fn a_trace_site_is_a_trace_watch_written_by_terms() {
    // ABI §6: one trace `trace:<k>` per site, its layout a `BOOL` presence byte then the stream's record layout
    // (`x: f64`), written by `terms` where the statement executes.
    let ir = Operators::tracing();
    let plan = Find::plan(&ir);
    let shape = plan.shape();
    assert_eq!((shape.traces.len(), shape.crossings.len(), shape.operating_point_variables.len()), (1, 0, 0), "one watch, a trace");
    let watch = shape.traces.get(0).expect("the trace");
    assert_eq!(watch.name.as_str(), "trace:0");
    let fields: Vec<(&str, u32)> = watch.layout.fields.iter().map(|f| (f.name.as_str(), f.offset)).collect();
    assert_eq!(fields, [("present", 0), ("x", 8)]);
    assert_eq!((watch.layout.size, watch.layout.align), (16, 8));
    // `terms` has no term, reads the node the field reads, and writes the watch
    let function = Find::terms_plan(&plan);
    assert_eq!(function.reads, [PlanSource::Node(0)]);
    assert_eq!(function.writes, [PlanTarget::Trace(0)]);
    let f = shape.functions.iter().find(|f| f.name.as_str() == "terms").expect("terms");
    assert_eq!(f.writes.iter().copied().collect::<Vec<_>>(), [RawWrite { aspect: aspect::TRACE_RECORD, index: 0 }]);
    assert_eq!(Validator::check(shape), Ok(()));
}

#[test]
fn the_traces_of_a_body_that_writes_records_in_a_loop_are_one_log() {
    // ABI §6.6: a call has one buffer per trace, so the records of a loop share it: the column `site` (`U32`, 4096 rows, 16384 bytes),
    // then the column of `x`, an `F64` per record at 16384, 16384 + 4096 * 8 = 49152 bytes in all
    let ir = Operators::tracing_in_a_loop();
    let plan = Find::plan(&ir);
    let shape = plan.shape();
    assert_eq!(shape.traces.len(), 1);
    let watch = shape.traces.get(0).expect("the log");
    assert_eq!(watch.name.as_str(), "trace:log");
    let fields: Vec<(&str, u32, u32)> = watch.layout.fields.iter().map(|f| (f.name.as_str(), f.offset, f.count)).collect();
    assert_eq!(fields, [("site", 0, 4096), ("newton.x", 16384, 4096)]);
    assert_eq!((watch.layout.size, watch.layout.align), (49152, 8));
    assert_eq!(Find::terms_plan(&plan).writes, [PlanTarget::Trace(0)]);
    assert_eq!(Validator::check(shape), Ok(()));
    // two records of site 0, read back as the trace of one site holds each: presence 1, padding, `x` at 8
    let log = TraceLog::of(ir.bodies().next().expect("a body")).expect("a log");
    let mut bytes = vec![0u8; 49152];
    for (row, x) in [0.5f64, -2.0].into_iter().enumerate() {
        bytes[4 * row..4 * row + 4].copy_from_slice(&1u32.to_le_bytes());
        bytes[16384 + 8 * row..16392 + 8 * row].copy_from_slice(&x.to_le_bytes());
    }
    let record = |x: f64| [&[1u8, 0, 0, 0, 0, 0, 0, 0][..], &x.to_le_bytes()].concat();
    assert_eq!(log.records(&bytes), Some(vec![(0, record(0.5)), (0, record(-2.0))]));
    assert_eq!(log.records(&bytes[1..]), None, "bytes of another size are no log");
}
