//! The gradients of a design with a reaction that may be called once only (`IRREVERSIBLE`, ABI §8.5): what it writes from what moves has none, by name (C28), and the rest keeps its own.

use piperine_api::{GradientEntry, Project, RequestOverrides, Session};
use piperine_mcu_fixtures::fixture_library::McuFixtureLibrary;
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::sinks::Ignore;

/// A divider sampled at 1 us into `level`, which the cosim device doubles into `held`, and a source beside them that no reaction reads:
///
/// ```text
/// mid  = dc r2 / (r1 + r2)     1.5 V at dc = 2 V, r1 = 1k, r2 = 3k; dmid/d(dc) = 0.75, dmid/dr1 = -dc r2 / (r1 + r2)^2 = -3.75e-4 V/ohm
/// held = 2 mid                 3 V
/// ```
///
/// A reaction that reads a value with no derivative loses all it writes (part VIII, §23.3), so what the device writes is recorded by reactions of its own.
struct DoubledSample {
    /// The entries of the run.
    entries: Vec<GradientEntry>,
}

impl DoubledSample {
    /// The voltage of the divider's source.
    const SOURCE: &'static str = "Top.source.dc";
    /// The upper resistance of the divider.
    const UPPER: &'static str = "Top.upper.r";
    /// The voltage of the source beside it.
    const BESIDE: &'static str = "Top.beside.dc";

    /// The design over the library of the device.
    fn design() -> String {
        format!(
            "\
module Vdc(p: Electrical) {{ dc: f64 = 1.0; }}
analog for Vdc {{ v(p) +> dc; }}
module Resistor(p: Electrical, n: Electrical) {{ r: f64 = 1k; }}
analog for Resistor {{ i(p, n) +> v(p, n) / r; }}
module Follower(in level: Bit<f64>, p: Electrical) {{ }}
analog for Follower {{ v(p) +> level; }}
#[link(\"{}\")]
extern \"cosim\" module Doubler(in level: Bit<f64>, out held: Bit<f64> = 0.0) {{}}
module Top() {{
    signal top: Electrical;
    signal mid: Electrical;
    signal apart: Electrical;
    signal follower: Electrical;
    signal level: Bit<f64> = 0.0;
    signal held: Bit<f64>;
    let source = Vdc(top) {{ dc: 2.0 }};
    let upper = Resistor(top, mid) {{ r: 1k }};
    let lower = Resistor(mid, gnd) {{ r: 3k }};
    let beside = Vdc(apart) {{ dc: 1.5 }};
    let doubler = Doubler(level, held);
    let reader = Follower(held, follower);
}}
digital for Top {{
    on at(1u) {{ level <- v(mid); }}
    on at(2u) {{ emit(\"end\", level: level, mid: v(mid), apart: v(apart)); }}
    on at(2u) {{ emit(\"end_held\", held: held); }}
    on at(2u) {{ emit(\"end_follower\", follower: v(follower)); }}
}}
",
            McuFixtureLibrary::path(McuFixtureLibrary::LEVEL).display()
        )
    }

    /// The run with the derivatives by `params`.
    fn by(params: &[&str]) -> DoubledSample {
        let directory = tempfile::tempdir().expect("a directory for the design");
        let file = directory.path().join("top.msl");
        std::fs::write(&file, DoubledSample::design()).expect("the design is written");
        let project = Project::file(&file).unwrap_or_else(|failure| panic!("{failure}"));
        let overrides = RequestOverrides {
            top: Some("Top".into()),
            analysis: Some("transient".into()),
            stop: Some(3e-6),
            max_step: Some(1e-7),
            gradients: params.iter().map(|param| param.to_string()).collect(),
            ..RequestOverrides::default()
        };
        let spec = project.request(None, &overrides).unwrap_or_else(|failure| panic!("{failure}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|failure| panic!("{}", failure.report()));
        session.run(&mut Ignore).unwrap_or_else(|failure| panic!("the run goes on: {}", failure.report()));
        DoubledSample { entries: session.outcome().gradients.as_ref().expect("a run with `gradients`").entries.clone() }
    }

    /// The one entry of the field `field` of the record by `param`.
    fn entry(&self, field: &str, param: &str) -> &GradientEntry {
        let found: Vec<&GradientEntry> = self.entries.iter().filter(|entry| entry.field == field && entry.param == param).collect();
        assert_eq!(found.len(), 1, "one d({field})/d({param}) in {:?}", self.entries);
        found[0]
    }

    /// Holds the derivative of `field` by `param` to `expected`.
    fn holds(&self, field: &str, param: &str, expected: f64) {
        let actual = self.entry(field, param).value.as_ref().unwrap_or_else(|reason| panic!("d({field})/d({param}): {reason}"));
        ToleranceContract::GRADIENT.assert(&Point::new("doubled sample", field, Coordinate::OperatingPoint), expected, *actual);
    }

    /// Holds the derivative of `field` by `param` to none, `P0010`, for the reaction of the device.
    fn is_lost(&self, field: &str, param: &str) {
        match &self.entry(field, param).value {
            Ok(number) => panic!("d({field})/d({param}) has no number to give, found {number:e}"),
            Err(reason) => {
                assert_eq!(reason.code(), "P0010", "d({field})/d({param}): {reason}");
                let text = reason.to_string();
                assert!(text.contains("Top.doubler") && text.contains("IRREVERSIBLE"), "it names the instance and why: {text}");
            }
        }
    }
}

#[test]
fn what_an_irreversible_reaction_writes_from_what_moves_has_no_derivative() {
    // `held` is 2 mid, so its true derivatives are 1.5 by the source and -7.5e-4 by the resistance: none can be taken, and a 0 would be wrong. The node that
    // follows it has none either. The level it read and the divider keep theirs
    let run = DoubledSample::by(&[DoubledSample::SOURCE, DoubledSample::UPPER]);
    for (param, expected) in [(DoubledSample::SOURCE, 0.75), (DoubledSample::UPPER, -3.75e-4)] {
        run.is_lost("held", param);
        run.is_lost("follower", param);
        run.holds("level", param, expected);
        run.holds("mid", param, expected);
        run.holds("apart", param, 0.0);
    }
}

#[test]
fn an_irreversible_reaction_that_reads_nothing_that_moves_costs_no_derivative() {
    // the source beside the divider moves neither the level nor what is written from it: every one is a number, and 0 is the true one of all but its own node
    let run = DoubledSample::by(&[DoubledSample::BESIDE]);
    for (field, expected) in [("held", 0.0), ("follower", 0.0), ("level", 0.0), ("mid", 0.0), ("apart", 1.0)] {
        run.holds(field, DoubledSample::BESIDE, expected);
    }
}
