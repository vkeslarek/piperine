//! The environment read by compiled reactions and drives, run end to end on the solver (F-B6, check C109 for the compile half): one hand-built body whose reaction
//! commits `temperature()`, `gmin()` and `source_scale()` and whose three drives hold the same
//! three reads, placed under a top behind the compiled oscillator and run on a session at a
//! host temperature and `gmin` that are not the defaults. Expected values are the session's own
//! numbers written here (docs/spec part_iv §12.1.12; ABI §7.1: `GMIN` holds the session's
//! `gmin` and `SOURCE_SCALE` holds 1.0 at every instant), never read back from the model.
#![cfg(unix)]

use piperine_ir::{BodyId, CarrierRole, Drive, ValueEnvironment, Event, EventSource, Expression, IrBuilder, ValueMethod, ValueType};
use piperine_solver::prelude::AnalysisContext;

use crate::pin_bytes::PinBytes;
use piperine_ir_fixtures::digital;
use piperine_parity::mixed_design;

use digital::{Buck, DigitalExpressionBuilder};
use mixed_design::BuiltDesign;
use piperine_ir_fixtures::mixed_design::TopDesign;

const A: &str = "env.msl";
/// The host's temperature and the session's `gmin`, neither a default.
const KELVIN: f64 = 350.0;
const GMIN: f64 = 3.0e-12;

/// The `Ambient` body, which reads the host environment.
struct AmbientBody;

impl AmbientBody {
    /// ```text
    /// module Ambient(in clk: Bit, out t: Bit<f64>, out g: Bit<f64>, out s: Bit<f64>,
    ///                out dt: Bit<f64>, out dg: Bit<f64>, out ds: Bit<f64>) {}
    /// digital for Ambient {
    ///     dt = temperature(); dg = gmin(); ds = source_scale();                  // line 3
    ///     on clk.changed() { t <- temperature(); g <- gmin(); s <- source_scale(); }  // line 4
    /// }
    /// ```
    fn ambient(b: &mut IrBuilder) -> BodyId {
        let body = b.body(Buck::spec("Ambient", A, 1));
        for (i, name) in ["clk", "t", "g", "s", "dt", "dg", "ds"].into_iter().enumerate() {
            let (ty, role) = if i == 0 { (ValueType::Bool, CarrierRole::In) } else { (ValueType::F64, CarrierRole::Out) };
            b.carrier(body, Buck::carrier(name, ty, role, None, A, 1, 20 + 10 * i as u32)).expect("a body this builder handed out");
        }
        for (carrier, env, col) in [(4, ValueEnvironment::Temperature, 5), (5, ValueEnvironment::Gmin, 25), (6, ValueEnvironment::SourceScale, 40)] {
            let value = b.expression(Expression::Environment(env), ValueType::F64, Buck::origin(A, 3, col));
            b.drive(body, Drive { carrier, value, after: None, origin: Buck::origin(A, 3, col), element: None, path: vec![] }).expect("a body this builder handed out");
        }
        let changed = b.event(body, Event { source: EventSource::Changed(0), guard: None, origin: Buck::origin(A, 4, 8) }).expect("a body this builder handed out");
        let mut commits = Vec::new();
        for (carrier, env, col) in [(1, ValueEnvironment::Temperature, 29), (2, ValueEnvironment::Gmin, 50), (3, ValueEnvironment::SourceScale, 64)] {
            let value = b.expression(Expression::Environment(env), ValueType::F64, Buck::origin(A, 4, col));
            commits.push(b.statement(piperine_ir::Statement::Commit { carrier, value, after: None, target: None }));
        }
        Buck::reaction(b, body, vec![changed], commits, vec![], A, 4);
        body
    }
}

#[test]
fn a_compiled_reaction_and_drive_read_the_hosts_temperature_gmin_and_source_scale() {
    let mut w = TopDesign::new();
    let osc = Buck::oscillator(&mut w.builder);
    w.place("osc", osc, vec![piperine_ir::TypeConstant::Real(piperine_ir::IrReal::new(200e6))], &[("clk", ValueType::Bool)]);
    let body = AmbientBody::ambient(&mut w.builder);
    let nets: Vec<(&str, ValueType)> = ["clk", "t", "g", "s", "dt", "dg", "ds"]
        .into_iter()
        .map(|n| (n, if n == "clk" { ValueType::Bool } else { ValueType::F64 }))
        .collect();
    w.place("amb", body, vec![], &nets);
    let built = BuiltDesign::new(w.finish());
    let mut context = AnalysisContext::default();
    context.tolerances.temperature = KELVIN;
    context.tolerances.gmin = GMIN;
    // 6 ns: the clock changes at 2.5 ns
    let (seen, _) = built.run_in(context, 6e-9, 1e-9);
    let last = |name: &str| PinBytes::real_at(&seen.series(name).last().unwrap_or_else(|| panic!("net {name} has a value")).1);
    // the reaction commits what the solver holds: the host's temperature, the session's gmin and
    // a source scale of 1.0
    // the reaction commits what the solver holds, in the operating point (where `changed()`
    // fires on the initial clock) and again at the clock change at 2.5 ns: three commits, the
    // same three values, so each net holds one value for the whole run
    let made = seen.commits("Top.amb");
    assert_eq!(made.iter().filter(|t| **t == 2_500_000).count(), 3, "three commits at 2.5 ns: {made:?}");
    for net in ["t", "g", "s"] {
        assert_eq!(seen.series(net).len(), 1, "{net} keeps the one value");
    }
    // the host's temperature, the session's gmin and a source scale of 1.0
    assert_eq!([last("t"), last("g"), last("s")], [KELVIN, GMIN, 1.0]);
    // the drives hold the same three reads from the operating point on
    assert_eq!([last("dt"), last("dg"), last("ds")], [KELVIN, GMIN, 1.0]);
}

/// The `Clamped` body: `on clk.changed() { y <- v.clamp(lo, hi); }`, the three operands literals.
struct ClampedBody;

impl ClampedBody {
    /// The body placed as `c` under a top with the oscillator's `clk` and the output `y`.
    fn design(v: f64, lo: f64, hi: f64) -> BuiltDesign {
        let mut w = TopDesign::new();
        let body = w.builder.body(Buck::spec("Clamped", A, 1));
        w.builder.carrier(body, Buck::carrier("clk", ValueType::Bool, CarrierRole::In, None, A, 1, 20)).expect("a body this builder handed out");
        w.builder.carrier(body, Buck::carrier("y", ValueType::F64, CarrierRole::Out, None, A, 1, 30)).expect("a body this builder handed out");
        let changed = w.builder.event(body, Event { source: EventSource::Changed(0), guard: None, origin: Buck::origin(A, 2, 8) }).expect("a body this builder handed out");
        let mut x = DigitalExpressionBuilder::new(&mut w.builder, A, 2, 20);
        let (v, lo, hi) = (x.real(v), x.real(lo), x.real(hi));
        let held = x.method(ValueMethod::Clamp, v, vec![lo, hi], ValueType::F64);
        let commit = x.commit(1, held, None);
        Buck::reaction(&mut w.builder, body, vec![changed], vec![commit], vec![], A, 2);
        let osc = Buck::oscillator(&mut w.builder);
        w.place("osc", osc, vec![piperine_ir::TypeConstant::Real(piperine_ir::IrReal::new(200e6))], &[("clk", ValueType::Bool)]);
        w.place("c", body, vec![], &[("clk", ValueType::Bool), ("y", ValueType::F64)]);
        BuiltDesign::new(w.finish())
    }
}

#[test]
fn core02_ac2_clamp_applied_nan_result_nan() {
    // H.2: `NaN.clamp(1, 2)` is NaN, not the lower bound `min`/`max` would give
    let built = ClampedBody::design(f64::NAN, 1.0, 2.0);
    let (seen, _) = built.run_in(AnalysisContext::default(), 1e-9, 1e-9);
    let bytes = seen.series("y").last().unwrap_or_else(|| panic!("net y has a value")).1.clone();
    assert!(PinBytes::real_at(&bytes).is_nan(), "{bytes:?}");
    // the control: inside the bounds and above them
    for (v, held) in [(1.5, 1.5), (3.0, 2.0)] {
        let (seen, _) = ClampedBody::design(v, 1.0, 2.0).run_in(AnalysisContext::default(), 1e-9, 1e-9);
        assert_eq!(PinBytes::real_at(&seen.series("y").last().expect("y").1), held);
    }
}

#[test]
fn core02_ac3_clamp_called_reaction_crossed_bounds_run_fail() {
    // CORE-02 AC 3: `0.5.clamp(2, 1)` in a reaction fails the run with `E0105` and the runtime's message; the host
    // names it `E0105`, as any model panic with no code of its own
    let built = ClampedBody::design(0.5, 2.0, 1.0);
    let mut circuit = built.compiled.circuit().unwrap_or_else(|e| panic!("{e}"));
    let failed = circuit.dc(AnalysisContext::default()).and_then(|mut solver| solver.solve());
    let text = failed.err().expect("crossed bounds fail the run").to_string();
    assert!(text.contains("panic: `clamp` with a lower bound 2.0 above the upper bound 1.0"), "{text}");
}

