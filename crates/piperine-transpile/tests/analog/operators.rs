//! The generated code of each `analog-operators` form, on hand-built IR compiled once with
//! `rustc` and evaluated through the device ABI: delay sites, noise sources,
//! session parameters and traces. Every expected value is derived by hand from
//! the rule cited at its assertion (`docs/spec/` part IV §14, the ABI specification), never read back from the
//! printed source.
#![cfg(unix)]

use piperine_abi::raw::status;
use piperine_abi::caller::{DeviceHandle, RequestedCommit};
use piperine_ir::{BinaryOp, IrOrigin, Carrier, CarrierRole, TypeConstant, ValueEnvironment, Event, EventSource, Expression, Ir, NoiseSource, DigitalReaction, Statement, ValueType};
use piperine_plan::Modules;
use piperine_transpile::Transpiler;
use std::sync::Arc;

use piperine_ir_fixtures::operators;

use piperine_parity::compiled::{FedBytes, CompiledDevice};
use operators::{Operators, OperatorWrites};
use piperine_parity::compile_cache::CompileCache;


/// The bodies the tests compile and the bytes they feed them.
struct Bodies;

impl Bodies {
    /// `i(a, gnd) +> 0.5 * delay_within(a, td, <maximum>)` as the body `Op`.
    fn delayed(maximum: Option<f64>) -> Ir {
        Operators::ir(|b| {
            let site = Operators::delay_site(b, maximum);
            OperatorWrites { analog: vec![Operators::contribute_half_the_delay(b, 0)], histories: vec![site], ..OperatorWrites::default() }
        })
    }

    /// `i(a, gnd) +> noise(<density>, "thermal")`, the density being `td` or `freq()`.
    fn noisy(density: Expression) -> Ir {
        Operators::ir(|b| {
            let density = b.expression(density, ValueType::F64, Operators::at());
            let source = NoiseSource { name: "hiss".into(), group: Some("thermal".into()), density, origin: Operators::at() };
            OperatorWrites { analog: vec![Operators::contribute_the_noise(b, 0)], noise_sources: vec![source], ..OperatorWrites::default() }
        })
    }

    /// `i(a, gnd) +> simparam("gmin").unwrap_or(<default>)` as the body `Op`, the read `Option::unwrap_or_default` with none.
    fn parameterised() -> Ir {
        Operators::ir(|b| OperatorWrites { analog: vec![Operators::contribute_the_session_parameter(b, 0)], session_parameters: vec![Operators::gmin()], ..OperatorWrites::default() })
    }

    /// The bytes of a session parameter's pin: the value, then the `known` byte at 8 (all zero when
    /// the host gave none).
    fn option_pin(value: Option<f64>) -> Vec<u8> {
        let mut bytes = vec![0u8; 16];
        if let Some(v) = value {
            bytes[..8].copy_from_slice(&v.to_le_bytes());
            bytes[8] = 1;
        }
        bytes
    }

    /// `if v(a, gnd) > 0.5 { emit("newton", x: v(a, gnd)) }`, the only statement of the `analog` block.
    fn traced_above_half() -> Ir {
        Operators::ir(|b| {
            let (probe, half) = (Operators::expression_builder(b).probe(piperine_ir::Terminal::Node(0), piperine_ir::Terminal::Ground), Operators::expression_builder(b).real(0.5));
            let cond = b.expression(Expression::Binary { operator: BinaryOp::GreaterThan, left: probe, right: half }, ValueType::Bool, Operators::at());
            let trace = Operators::trace_the_probe(b, 0);
            let at = IrOrigin { file: Operators::FILE.into(), line: 3, column: 5 };
            let then = b.expression(Expression::Block { statements: vec![trace], value: None }, ValueType::Unit, at.clone());
            let otherwise = b.expression(Expression::Block { statements: vec![], value: None }, ValueType::Unit, at.clone());
            let branch = b.expression(Expression::If { condition: cond, then, otherwise }, ValueType::Unit, at);
            let statement = b.statement(Statement::Expression(branch));
            OperatorWrites { analog: vec![statement], streams: vec![Operators::newton()], traces: vec![Operators::trace_site()], ..OperatorWrites::default() }
        })
    }
}

#[test]
fn the_delay_terms_clamp_delay_to_max() {
    // §14.6.4: `td` above `max` reads as `max`. `terms` reads `a`, the output `u` of the delay's term and the
    // param `td`, and writes the flow `0.5·u`, the delayed value `x = a` of the term, which names no pin (ABI §6.1.3), and the
    // `TIME` of that term, `min(td, max)`; with `max = 2e-9`:
    //   td = 1e-9 -> TIME 1e-9, td = 5e-9 -> TIME 2e-9 (held to `max`), td = 0 -> TIME 0.
    let device = CompiledDevice::of_body(Bodies::delayed(Some(2e-9)), "Op");
    let (a, u) = (FedBytes::real(0.5), FedBytes::real(0.25));
    for (td, time) in [(1e-9, 1e-9), (5e-9, 2e-9), (0.0, 0.0)] {
        let written = device.run("terms", &[&a, &u, &FedBytes::real(td)]).expect("terms");
        assert_eq!(written, [0.125, 0.5, time], "td = {td}");
    }
}

#[test]
fn the_delay_function_faults_453() {
    // D5: a negative `td` is the fault 453 of `terms`; a `max` that is not positive is the fault
    // 453 of `delay0.max`, and a positive one is written to the bound pin (§14.6.4).
    let device = CompiledDevice::of_body(Bodies::delayed(Some(2e-9)), "Op");
    let (a, u) = (FedBytes::real(0.5), FedBytes::real(0.25));
    let fault = device.run("terms", &[&a, &u, &FedBytes::real(-1e-9)]).expect_err("a negative td");
    assert_eq!(fault.code, 453, "{fault}");
    assert!(fault.message.contains("E0453") && fault.message.contains("delay site 0"), "{fault}");
    assert_eq!(device.run("delay0.max", &[]).expect("a positive max"), [2e-9]);
    for bound in [0.0, -1e-9] {
        let fault = CompiledDevice::of_body(Bodies::delayed(Some(bound)), "Op").run("delay0.max", &[]).expect_err("a max that is not positive");
        assert_eq!(fault.code, 453, "max = {bound}: {fault}");
        assert!(fault.message.contains("max that is not positive"), "{fault}");
    }
    // without a `max` the bound is `td` itself (D4): written as it is, 0 allowed, a negative one a fault
    let unbounded = CompiledDevice::of_body(Bodies::delayed(None), "Op");
    assert_eq!(unbounded.run("delay0.max", &[&FedBytes::real(3e-9)]).expect("td as the bound"), [3e-9]);
    assert_eq!(unbounded.run("delay0.max", &[&FedBytes::real(0.0)]).expect("td = 0 is allowed"), [0.0]);
    assert_eq!(unbounded.run("delay0.max", &[&FedBytes::real(-1e-9)]).expect_err("a negative td").code, 453);
}


#[test]
fn the_noise_function_writes_its_density_and_faults_454() {
    // §14.8: the function `noise` writes the `PSD` of the input; a density that is negative or
    // not finite is the fault 454 naming the source (D9 of the density's own contract).
    let device = CompiledDevice::of_body(Bodies::noisy(Expression::Param(0)), "Op");
    // the function reads the param and the sweep's frequency, which a fault names
    let at = FedBytes::real(2e3);
    assert_eq!(device.run("noise", &[&FedBytes::real(4e-21), &at]).expect("a density"), [4e-21]);
    assert_eq!(device.run("noise", &[&FedBytes::real(0.0), &at]).expect("zero is a density"), [0.0]);
    for bad in [-1e-21, f64::NAN, f64::INFINITY] {
        let fault = device.run("noise", &[&FedBytes::real(bad), &at]).expect_err("a bad density");
        assert_eq!(fault.code, 454, "{bad}: {fault}");
        assert!(fault.message.contains("E0454") && fault.message.contains("`thermal`") && fault.message.contains("at 2000 Hz"), "{bad}: {fault}");
    }
    // a density that reads `freq()` names the frequency it was read at
    let flicker = CompiledDevice::of_body(Bodies::noisy(Expression::Environment(ValueEnvironment::Frequency)), "Op");
    assert_eq!(flicker.run("noise", &[&FedBytes::real(1e3)]).expect("psd = freq"), [1e3]);
    let fault = flicker.run("noise", &[&FedBytes::real(-5.0)]).expect_err("a negative frequency");
    assert!(fault.message.contains("at -5 Hz"), "{fault}");
    // `terms` reads the input's value: 0 in a solve, here whatever the call gives (a partial too)
    let (written, jac) = device.run_cells("terms", &[&FedBytes::real(0.75)]).expect("terms");
    assert_eq!(f64::from_le_bytes(written[0][..8].try_into().expect("an f64")), 0.75);
    assert_eq!(jac, [1.0]);
}

#[test]
fn a_density_reads_a_limited_local_as_its_input() {
    // §14.7.4 and §18: at a solution a `limit` is its input. The density `vd * vd` of `let vd = limit(v(a), |new, old| old)`
    // is evaluated in a sweep, so `noise` reads the potential of `a` and the frequency, and no `limit` site:
    // `v(a) = 0.5` gives `0.25`. The square is computed from the `let`, which the function holds.
    let device = CompiledDevice::of_body(Operators::noise_of_a_limited_value(), "Op");
    assert_eq!(device.run("noise", &[&FedBytes::real(0.5), &FedBytes::real(1e3)]).expect("a density"), [0.25]);
}

#[test]
fn a_state_reads_what_the_block_computed() {
    // §14 rule 9: with `x0 = v(a)` and `x1 = x0 * x0 + x0`, the state of `ddt(x1 * td)` at `v(a) = 0.5`, `td = 2` is
    // `(0.25 + 0.5) * 2 = 1.5`; `terms` writes the flow `D0` and `1.5`, the value of the derivative's term.
    let device = CompiledDevice::of_body(Operators::states_over_a_chain(2, 1), "Op");
    let written = device.run("terms", &[&FedBytes::real(0.5), &FedBytes::real(0.25), &FedBytes::real(2.0)]).expect("terms");
    assert_eq!(written, [0.25, 1.5]);
}

#[test]
fn a_reaction_reads_noise_as_zero() {
    // §14.8.5: a reaction reads a noise source as 0. `on en.changed() { q <- noise > 0.5 }` is a
    // commit of `false`, whatever the source's density, and the reaction reads no input.
    let ir = Operators::ir(|b| {
        let source = {
            let density = b.expression(Expression::Param(0), ValueType::F64, Operators::at());
            NoiseSource { name: "hiss".into(), group: None, density, origin: Operators::at() }
        };
        let (read, half) = (b.expression(Expression::Noise(0), ValueType::F64, Operators::at()), Operators::expression_builder(b).real(0.5));
        let above = b.expression(Expression::Binary { operator: BinaryOp::GreaterThan, left: read, right: half }, ValueType::Bool, Operators::at());
        let commit = b.statement(Statement::Commit { carrier: 1, value: above, after: None, target: None });
        let carrier = |name: &str, role| Carrier { name: name.into(), value_type: ValueType::Bool, role, initial_value: Some(TypeConstant::Bool(false)), origin: Operators::at(), count: None };
        OperatorWrites {
            analog: vec![Operators::contribute_the_noise(b, 0)],
            noise_sources: vec![source],
            carriers: vec![carrier("en", CarrierRole::In), carrier("q", CarrierRole::Out)],
            events: vec![Event { source: EventSource::Changed(0), guard: None, origin: Operators::at() }],
            reactions: vec![DigitalReaction { on: vec![0], statements: vec![commit], locals: vec![], origin: Operators::at() }],
            ..OperatorWrites::default()
        }
    });
    let settings = CompileCache::shared().settings();
    let ir = Arc::new(ir);
    let body = ir.bodies().find(|b| b.name() == "Op").expect("Op").id();
    let compiled = Transpiler::new(ir).unwrap_or_else(|e| panic!("{e}")).compile(&settings).unwrap_or_else(|e| panic!("{e}"));
    let mut handle = DeviceHandle::create(Modules::module(&compiled, body).expect("a module"), &[]).expect("an instance");
    let reaction = *handle.shape().reactions.get(0).expect("one reaction");
    assert_eq!(reaction.reads.len(), 0, "the reaction reads no cell, so no input");
    let mut made = Vec::new();
    handle.react(0, &[], &mut |c: RequestedCommit<'_>| {
        made.push(c.bytes.to_vec());
        status::OK
    }).expect("the reaction runs");
    assert_eq!(made, [vec![0u8]], "q <- 0.0 > 0.5 is false");
}



#[test]
fn a_session_parameter_reads_its_pin_or_none() {
    // §14.4: `simparam(name)` is `Some` of the parameter when the host gave it, else `None`; its
    // `Value` part is the parameter or 0. `terms` reads the pin and writes the flow.
    let device = CompiledDevice::of_body(Bodies::parameterised(), "Op");
    assert_eq!(device.run("terms", &[&Bodies::option_pin(Some(7.0))]).expect("given"), [7.0]);
    assert_eq!(device.run("terms", &[&Bodies::option_pin(Some(-3.5))]).expect("given"), [-3.5]);
    assert_eq!(device.run("terms", &[&Bodies::option_pin(None)]).expect("not given"), [0.0], "None is no value: the part is the default");
}


#[test]
fn a_trace_writes_its_watch_only_where_it_executes() {
    // ABI §6.6: the watch's record is a `BOOL` presence byte, then the stream's fields; where the
    // statement does not execute the record is empty (all zero). With `a = 0.75` the arm runs and
    // the record is presence 1, padding, `x = 0.75` at offset 8; with `a = 0.25` it is all zero.
    let device = CompiledDevice::of_body(Bodies::traced_above_half(), "Op");
    let (written, _) = device.run_cells("terms", &[&FedBytes::real(0.75)]).expect("the arm runs");
    let mut expected = vec![0u8; 16];
    expected[0] = 1;
    expected[8..].copy_from_slice(&0.75f64.to_le_bytes());
    assert_eq!(written, [expected]);
    let (written, _) = device.run_cells("terms", &[&FedBytes::real(0.25)]).expect("the arm does not run");
    assert_eq!(written, [vec![0u8; 16]], "no record where the statement does not execute");
}
