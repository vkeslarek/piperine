//! An instance placed with a value input (§8.3): the host reads its branch current by name, sweeps its param in a
//! `dc` analysis and names it as the input of a transfer, as for a module with no value input. The design places
//! `let v1 = VoltageSource(a, gnd) { dc: Some(1.0) };`, the library's source with its waveform template left out (the
//! fixture placed a copy of `main`'s before, whose waveform was a value input).

use piperine_api::{Project, Failure, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// `Top`: the library's source `v1` of `dc` volts and no waveform, from `a` to ground, over 1 kOhm then 3 kOhm to ground.
const DESIGN: &str = "use std::spice::source::VoltageSource;\npub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\n\
    module Top() {\n    signal a: Electrical;\n    signal mid: Electrical;\n    let v1 = VoltageSource(a, gnd) { dc: Some(1.0) };\n    let r1 = Resistor(a, mid) { r: 1k };\n    let r2 = Resistor(mid, gnd) { r: 3k };\n}\n";

/// A run of `DESIGN`.
struct ValueInputRun;

impl ValueInputRun {
    /// The table of `DESIGN` run with `overrides`.
    fn run(overrides: RequestOverrides) -> Result<Table, Failure> {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("bench.msl");
        std::fs::write(&file, DESIGN).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let spec = project.request(None, &RequestOverrides { top: Some("Top".into()), ..overrides }).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings())?;
        session.run(&mut Ignore)
    }

    /// The real a cell holds.
    fn real(cell: &TableCell) -> f64 {
        match cell {
            TableCell::Real(value) => *value,
            other => panic!("a real, found {other:?}"),
        }
    }

    /// The real of the row whose first cell reads `name`.
    fn value(table: &Table, name: &str) -> f64 {
        let row = table.rows.iter().find(|row| row[0] == TableCell::Text(name.into())).unwrap_or_else(|| panic!("no row {name} in {table:?}"));
        Self::real(&row[1])
    }

    /// `DESIGN`'s source read, swept and named: `i(v1)` is 1 V over 4 kOhm, `mid` three quarters of `v1.dc` over a sweep, and the
    /// transfer from `v1` to `mid` has gain 3/4.
    fn reads_sweeps_and_names_the_source() {
        // reads `i(v1)`: 1 V over 4 kOhm, 0.25 mA through the source (its flow from `p` to `n` inside it, so it is negative)
        let op = RequestOverrides { analysis: Some("op".into()), print: vec!["i(v1)".into(), "mid".into()], ..RequestOverrides::default() };
        let table = ValueInputRun::run(op).unwrap_or_else(|f| panic!("i(v1): {f}"));
        assert!((ValueInputRun::value(&table, "i(Top.v1)") + 0.25e-3).abs() < 1e-12, "{table:?}");
        assert!((ValueInputRun::value(&table, "Top.mid") - 0.75).abs() < 1e-9, "{table:?}");
        // sweeps `v1.dc`: `mid` is three quarters of it
        let sweep = RequestOverrides { analysis: Some("dc".into()), sweep: Some("v1.dc".into()), from: Some(0.0), to: Some(2.0), step: Some(1.0), print: vec!["mid".into()], ..RequestOverrides::default() };
        let table = ValueInputRun::run(sweep).unwrap_or_else(|f| panic!("sweep v1.dc: {f}"));
        assert_eq!(table.rows.len(), 3, "{table:?}");
        for (row, dc) in table.rows.iter().zip([0.0, 1.0, 2.0]) {
            let mid = ValueInputRun::real(row.last().expect("a cell"));
            assert!((mid - 0.75 * dc).abs() < 1e-9, "mid = {mid} at dc {dc}");
        }
        // names `v1` as the input of a transfer: gain 3/4
        let transfer = RequestOverrides { analysis: Some("tf".into()), input: Some("v1".into()), output: Some("mid".into()), ..RequestOverrides::default() };
        let table = ValueInputRun::run(transfer).unwrap_or_else(|f| panic!("tf input v1: {f}"));
        let gain = ValueInputRun::value(&table, "gain");
        assert!((gain - 0.75).abs() < 1e-9, "gain = {gain}");
    }
}

#[test]
fn sm11_ac1_let_voltage_source_dc_some_1_0() {
    // SM-11 AC 1: the placement `v1` is an instance the host reads, sweeps and names
    ValueInputRun::reads_sweeps_and_names_the_source();
}

#[test]
fn sm20_ac2_let_v1_voltagesource_a_gnd_dc_some() {
    // SM-20 AC 2: `let v1 = VoltageSource(a, gnd) { dc: Some(1.0) };` of the library, two ports and no waveform, is read as
    // `i(v1)`, swept as `v1.dc` and named as the input of a transfer
    assert!(DESIGN.starts_with("use std::spice::source::VoltageSource;\n") && !DESIGN.contains("module VoltageSource"), "the library's source is placed");
    assert!(DESIGN.contains("let v1 = VoltageSource(a, gnd) { dc: Some(1.0) };"), "with the final signature");
    ValueInputRun::reads_sweeps_and_names_the_source();
}

/// `Top`: a source of 1 V at `vin`, 1 kOhm to `mid` and 3 kOhm to ground, and a behavioural source at `y` that lists its value
/// as a value type in its port list, over 1 kOhm to ground. A module with no result lists carriers only, so the design is
/// `E0324`; the device returns in the sensing form with the sensing closure of the behavioural sources, with its numbers (`y` at 0.5 V).
const SENSED: &str = "use std::spice::source::VoltageSource;\npub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\n\
    pub module BehavioralVoltageSource(p: Electrical, n: Electrical, value: f64) {}\nanalog for BehavioralVoltageSource { v(p, n) +> value; }\n\
    module Top() {\n    signal vin: Electrical;\n    signal mid: Electrical;\n    signal y: Electrical;\n\
    \x20   let v1 = VoltageSource(vin, gnd) { dc: Some(1.0) };\n    let r1 = Resistor(vin, mid) { r: 1k };\n    let r2 = Resistor(mid, gnd) { r: 3k };\n\
    \x20   let b1 = BehavioralVoltageSource {}(y, gnd, 2.0 * v(vin, mid));\n    let r3 = Resistor(y, gnd) { r: 1k };\n}\n";

#[test]
fn a_device_that_lists_a_value_type_is_e0324() {
    // CALL-06 AC 1: the behavioural source that lists `value: f64` has no result, so its list holds carriers only; the project
    // does not check, and no run starts from it (SM-10's numbers return with T481)
    let directory = tempfile::tempdir().expect("tmp");
    let file = directory.path().join("sensed.msl");
    std::fs::write(&file, SENSED).expect("write");
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), print: vec!["y".into()], ..RequestOverrides::default() };
    let refused = project.request(None, &overrides).and_then(|spec| Session::open(&project, &spec, &CompileCache::shared().settings()).map(|_| ()));
    match refused {
        Err(Failure::Diagnostics { found, .. }) => {
            let codes: Vec<&str> = found.iter().map(|d| &*d.diagnostic.code).collect();
            assert_eq!(codes, ["E0324"], "{:?}", found.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        }
        other => panic!("a value type in a device's list is E0324, found {other:?}"),
    }
}

/// `Top`: a source of 1 V at `a` over a placement `let l = Load(a);` of a module with a result, its param `r` of 1 kOhm.
const WITH_RESULT: &str = "pub module Load(p: Electrical) -> f64 { r: f64 = 1k; v(p) / r }\n\
    pub module VoltageSource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for VoltageSource { v(p, n) +> dc; }\n\
    module Top() {\n    signal a: Electrical;\n    let v1 = VoltageSource(a, gnd);\n    let l = Load(a);\n}\n";

#[test]
fn a_param_of_an_instance_of_a_module_with_a_result_is_read_by_path() {
    // CALL-03 AC 1, §8.3: `l` is an instance with its own path and params: `l.r` is its default, 1 kOhm, and `l` its result, 1 V over it
    let table = PlacerRun::open(WITH_RESULT, &["l.r", "l"]).unwrap_or_else(|f| panic!("{f}"));
    assert!((ValueInputRun::value(&table, "Top.l.r") - 1000.0).abs() < 1e-9, "{table:?}");
    assert!((ValueInputRun::value(&table, "Top.l") - 1e-3).abs() < 1e-12, "{table:?}");
}

#[test]
fn a_param_of_an_instance_of_a_module_with_a_result_is_fixed_at_elaboration() {
    // §23.1 rule 7: the value of `l.r` is in the code of the body that holds `l`, so a `set` of it is `E0803` by name, and one of a param
    // `l` has not is `E0801`
    let directory = tempfile::tempdir().expect("tmp");
    let file = directory.path().join("with_result.msl");
    std::fs::write(&file, WITH_RESULT).expect("write");
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    for (param, expected) in [("l.r", "E0803"), ("l.nope", "E0801")] {
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), params: vec![(param.into(), piperine_api::HostValue::Real(2000.0))], print: vec!["a".into()], ..RequestOverrides::default() };
        let refused = project.request(None, &overrides).and_then(|spec| Session::open(&project, &spec, &CompileCache::shared().settings()).map(|_| ()));
        match refused {
            Err(Failure::Host { code, message }) => {
                assert_eq!(code, expected, "{message}");
                assert!(message.contains(&format!("`Top.{param}`")), "{message}");
            }
            other => panic!("a `set` of `{param}` is {expected}, found {other:?}"),
        }
    }
}

/// `Top`: a source of 1 V at `a` over two placements of a module with a result that draws a current: `l` of 1 kOhm and `m` of 4 kOhm,
/// on the same two nodes.
const DRAWING_RESULT: &str = "pub module Load(p: Electrical) -> f64 { r: f64 = 1k; v(p) / r }\nanalog for Load { let drawn = v(p) / r; i(p, gnd) +> drawn; }\n\
    pub module VoltageSource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for VoltageSource { v(p, n) +> dc; }\n\
    module Top() {\n    signal a: Electrical;\n    let v1 = VoltageSource(a, gnd);\n    let l = Load(a);\n    let m = Load(a) { r: 4k };\n}\n";

#[test]
fn the_current_and_the_lets_of_an_instance_of_a_module_with_a_result_are_its_own() {
    // §8.3: `l` and `m` contribute to the branch from `a` to ground, each to its own: `i(l)` is 1 mA and `i(m)` 0.25 mA, and the source
    // carries both; the `let` of each block is read under its instance
    let table = PlacerRun::open(DRAWING_RESULT, &["i(l)", "i(m)", "i(v1)", "l.drawn", "m.drawn"]).unwrap_or_else(|f| panic!("{f}"));
    for (label, expected) in [("i(Top.l)", 1e-3), ("i(Top.m)", 0.25e-3), ("i(Top.v1)", -1.25e-3), ("Top.l.drawn", 1e-3), ("Top.m.drawn", 0.25e-3)] {
        assert!((ValueInputRun::value(&table, label) - expected).abs() < 1e-9, "{label}: {table:?}");
    }
}

/// `Top`: a source of 1.5 V at `a`; a placer `x` that has the param `g` (given the value `1m`) and places a plain
/// resistor `r1` of 1 kOhm from its port to ground, besides its own conductance `g`.
const PLAIN_IN_VALUE_INPUT_PLACER: &str = "pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\n\
    pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\n\
    pub module Placer(p: Electrical) { g: f64 = 1m; let r1 = Resistor { r: 1k }(p, gnd); }\nanalog for Placer { i(p, gnd) +> g * v(p); }\n\
    module Top() {\n    signal a: Electrical;\n    let v1 = Vsource(a, gnd) { dc: 1.5 };\n    let x = Placer { g: 1m }(a);\n}\n";

/// `Top`: the same resistor placed by a placer that has a result.
const PLAIN_IN_RESULT_PLACER: &str = "pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\n\
    pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\n\
    pub module Placer(p: Electrical) -> f64 { let r1 = Resistor { r: 1k }(p, gnd); v(p) }\n\
    module Top() {\n    signal a: Electrical;\n    let v1 = Vsource(a, gnd) { dc: 1.5 };\n    let x = Placer(a);\n}\n";

/// A session over one of the designs above, its file written to a temporary directory.
struct PlacerRun;

impl PlacerRun {
    /// The session of `design`'s `Top`, run as an operating point printing `print`, or the failure that refuses it.
    fn open(design: &str, print: &[&str]) -> Result<Table, Failure> {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("placer.msl");
        std::fs::write(&file, design).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), print: print.iter().map(|p| p.to_string()).collect(), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides)?;
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings())?;
        session.run(&mut Ignore)
    }
}

#[test]
fn a_plain_module_placed_in_a_value_input_placer_that_keeps_its_instance_is_an_instance() {
    // §8.3: `Resistor` has neither a result nor a value input, so it is never inlined; `x` keeps its instance (it has a param
    // and no value input), so `r1` is an instance under it: 1.5 V over 1 kOhm, and its param read by path
    let table = PlacerRun::open(PLAIN_IN_VALUE_INPUT_PLACER, &["i(x.r1)", "x.r1.r"]).unwrap_or_else(|f| panic!("{f}"));
    assert!((ValueInputRun::value(&table, "i(Top.x.r1)") - 1.5e-3).abs() < 1e-12, "{table:?}");
    assert!((ValueInputRun::value(&table, "Top.x.r1.r") - 1000.0).abs() < 1e-9, "{table:?}");
}

#[test]
fn a_plain_module_placed_in_a_placer_with_a_result_is_an_instance_under_it() {
    // §8.3: the placer is an instance of `Top`, and the resistor it places one under it: 1.5 V over 1 kOhm, its param read by path
    let table = PlacerRun::open(PLAIN_IN_RESULT_PLACER, &["i(x.r1)", "x.r1.r"]).unwrap_or_else(|f| panic!("{f}"));
    assert!((ValueInputRun::value(&table, "i(Top.x.r1)") - 1.5e-3).abs() < 1e-12, "{table:?}");
    assert!((ValueInputRun::value(&table, "Top.x.r1.r") - 1000.0).abs() < 1e-9, "{table:?}");
}

/// `Top`: a source of 1.5 V over a placer whose `analog` block places a 1 kOhm resistor, bound by a `let` of the block.
const PLAIN_IN_BLOCK: &str = "pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\n\
    pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\n\
    pub module Placer(p: Electrical) { }\nanalog for Placer { let r1 = Resistor { r: 1k }(p, gnd); }\n\
    module Top() {\n    signal a: Electrical;\n    let v1 = Vsource(a, gnd) { dc: 1.5 };\n    let x = Placer(a);\n}\n";

#[test]
fn a_plain_module_placed_inside_an_analog_block_draws_its_current() {
    // §8.3.4, §10 rule 9: the resistor the block places is an instance under `x`: 1.5 V over 1 kOhm
    let table = PlacerRun::open(PLAIN_IN_BLOCK, &["i(x.r1)", "i(v1)"]).unwrap_or_else(|f| panic!("{f}"));
    assert!((ValueInputRun::value(&table, "i(Top.x.r1)") - 1.5e-3).abs() < 1e-12, "{table:?}");
    assert!((ValueInputRun::value(&table, "i(Top.v1)") + 1.5e-3).abs() < 1e-12, "{table:?}");
}

/// `Top`: `DESIGN`'s library source, which writes its potential contribution under an `if` over the analysis (a switch
/// branch, §11 rule 2), so no contribution is unconditional (the library's own; a copy of it before).
const CONDITIONAL_SOURCE: &str = "use std::spice::source::VoltageSource;\npub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\n\
    module Top() {\n    signal a: Electrical;\n    signal mid: Electrical;\n    let v1 = VoltageSource(a, gnd) { dc: Some(1.0) };\n    let r1 = Resistor(a, mid) { r: 1k };\n    let r2 = Resistor(mid, gnd) { r: 3k };\n}\n";

#[test]
fn a_source_whose_potential_contribution_is_conditional_is_read_and_named_as_the_input_of_a_transfer() {
    // SM-11 AC 1 (spice-models SC11): the branch of `v1` is a switch branch, whose private flow is shaped like a potential
    // branch's, so `i(v1)` is that flow (0.25 mA, negative from `p` to `n` inside the source) and `v1` is the input of a
    // transfer of gain 3/4 and input impedance 4 kOhm; both were E0801 and P0010 for want of a potential branch
    let op = PlacerRun::open(CONDITIONAL_SOURCE, &["i(v1)", "mid"]).unwrap_or_else(|f| panic!("i(v1): {f}"));
    assert!((ValueInputRun::value(&op, "i(Top.v1)") + 0.25e-3).abs() < 1e-12, "{op:?}");
    assert!((ValueInputRun::value(&op, "Top.mid") - 0.75).abs() < 1e-9, "{op:?}");
    let directory = tempfile::tempdir().expect("tmp");
    let file = directory.path().join("conditional.msl");
    std::fs::write(&file, CONDITIONAL_SOURCE).expect("write");
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let transfer = RequestOverrides { top: Some("Top".into()), analysis: Some("tf".into()), input: Some("v1".into()), output: Some("mid".into()), ..RequestOverrides::default() };
    let spec = project.request(None, &transfer).unwrap_or_else(|f| panic!("{f}"));
    let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("tf input v1: {f}"));
    let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    assert!((ValueInputRun::value(&table, "gain") - 0.75).abs() < 1e-9, "{table:?}");
    assert!((ValueInputRun::value(&table, "input_impedance") - 4000.0).abs() < 1e-6, "{table:?}");
}

/// `Top`: a source whose potential contribution is under a condition (a switch branch) and which also has one unconditional flow
/// contribution (a 1 kOhm leak from its `p` to a third pin `q`), over a 2 kOhm load at `p` and a 1 kOhm load at `q`.
const SWITCH_AND_FLOW_SOURCE: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\n\
    pub module LeakySource(p: Electrical, n: Electrical, q: Electrical) { dc: f64 = 1.0; }\n\
    analog for LeakySource {\n    i(p, q) +> v(p, q) / 1k;\n    if dc > 0.0 { v(p, n) +> dc; } else { v(p, n) +> 0.0; }\n}\n\
    module Top() {\n    signal a: Electrical;\n    signal b: Electrical;\n    let x = LeakySource(a, gnd, b);\n    let r1 = Resistor(a, gnd) { r: 2k };\n    let r2 = Resistor(b, gnd) { r: 1k };\n}\n";

#[test]
fn a_source_with_a_switch_branch_and_a_flow_names_one_by_its_ends() {
    // Part III 8.3: the source has a switch branch and one unconditional flow, so `i(x)` names no one current. `i(x.p, x.n)` is the
    // one the source supplies (1 V over 2 kOhm and over the leak and 1 kOhm in series, 0.5 mA through the leak: 1 mA, negative from
    // `p` to `n` inside the source) and `i(x.p, x.q)` the leak's 0.5 mA
    let Err(refused) = PlacerRun::open(SWITCH_AND_FLOW_SOURCE, &["i(x)"]) else { panic!("two branches are refused") };
    assert!(refused.to_string().contains("`i(x.p, x.q)`") && refused.to_string().contains("`i(x.p, x.n)`"), "{refused}");
    let table = PlacerRun::open(SWITCH_AND_FLOW_SOURCE, &["i(x.p, x.n)", "i(x.p, x.q)"]).unwrap_or_else(|f| panic!("{f}"));
    assert!((ValueInputRun::value(&table, "i(Top.x.p,Top.x.n)") + 1.0e-3).abs() < 1e-9, "{table:?}");
    assert!((ValueInputRun::value(&table, "i(Top.x.p,Top.x.q)") - 0.5e-3).abs() < 1e-9, "{table:?}");
}

#[test]
fn the_current_of_a_module_with_one_flow_and_no_other_branch_is_that_flow() {
    // the third case of the rule: `r1` has no potential and no switch branch, so `i(r1)` is its one flow contribution, 1 V over 2 kOhm
    let table = PlacerRun::open(SWITCH_AND_FLOW_SOURCE, &["i(r1)"]).unwrap_or_else(|f| panic!("{f}"));
    assert!((ValueInputRun::value(&table, "i(Top.r1)") - 0.5e-3).abs() < 1e-9, "{table:?}");
}

/// A transfer analysis of `Top.mid` over the input named `input`.
struct TransferRun;

impl TransferRun {
    /// The table of the `tf` of `design`'s `Top` from `input` to `a`, or the failure that refuses it.
    fn open(design: &str, input: &str) -> Result<Table, Failure> {
        TransferRun::analysis(design, "tf", input)
    }

    /// The table of the transfer analysis `analysis` (`tf` or `pz`) of `design`'s `Top` from `input` to `a`.
    fn analysis(design: &str, analysis: &str, input: &str) -> Result<Table, Failure> {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("transfer.msl");
        std::fs::write(&file, design).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some(analysis.into()), input: Some(input.into()), output: Some("a".into()), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides)?;
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings())?;
        session.run(&mut Ignore)
    }

    /// The code and message of the host refusal `result` is.
    fn refusal(result: Result<Table, Failure>) -> (&'static str, String) {
        match result.expect_err("the transfer must be refused") {
            Failure::Host { code, message } => (code, message),
            other => panic!("a host refusal, found {other}"),
        }
    }
}

/// `Top`: a 1 V source of the switch-and-flow kind at `a`, a plain resistor `r1` with one flow contribution, a module `Quiet`
/// with no branch and a module `Twin` with two flow branches.
const TRANSFER_INPUTS: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\n\
    pub module Quiet(p: Electrical) { k: f64 = 1.0; }\n\
    pub module Twin(p: Electrical, n: Electrical, q: Electrical) { r: f64 = 1k; }\nanalog for Twin { i(p, n) +> v(p, n) / r; i(p, q) +> v(p, q) / r; }\n\
    pub module Source(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Source { if dc > 0.0 { v(p, n) +> dc; } else { v(p, n) +> 0.0; } }\n\
    module Top() {\n    signal a: Electrical;\n    signal b: Electrical;\n    let x = Source(a, gnd);\n    let r1 = Resistor(a, gnd) { r: 2k };\n    let q = Quiet(a);\n    let t = Twin(a, gnd, b);\n}\n";

#[test]
fn the_input_of_a_transfer_reads_the_branch_the_current_of_the_instance_reads() {
    // Part III 8.3: one rule gives the branch to `i(x)` and to the input of a `tf`: the switch branch of `x` is excited (gain 1, a source
    // at the output node); the one plain flow contribution of `r1` is the branch `i(r1)` reads, and a current is injected across it
    let table = TransferRun::open(TRANSFER_INPUTS, "x").unwrap_or_else(|f| panic!("{f}"));
    assert!((ValueInputRun::value(&table, "gain") - 1.0).abs() < 1e-9, "{table:?}");
    let current = PlacerRun::open(TRANSFER_INPUTS, &["i(r1)"]).unwrap_or_else(|f| panic!("{f}"));
    assert!((ValueInputRun::value(&current, "i(Top.r1)") - 0.5e-3).abs() < 1e-9, "{current:?}");
    // `a` is held by the source `x`, so the unit current across `r1` develops no voltage at `a`: gain 0, input resistance 0
    let across = TransferRun::open(TRANSFER_INPUTS, "r1").unwrap_or_else(|f| panic!("{f}"));
    assert!(ValueInputRun::value(&across, "gain").abs() < 1e-9 && ValueInputRun::value(&across, "input_impedance").abs() < 1e-9, "{across:?}");
}

/// `Top`: a current source of 1 mA, from ground into `a` (`CURRENT_INTO`) or from `a` into ground (`CURRENT_OUT_OF`), over 2 kOhm
/// and 3 kOhm from `a` to ground, 1.2 kOhm in parallel; and a 1 uF capacitor from `a` to ground for the pole-zero case.
const CURRENT_INTO: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\n\
    pub module Capacitor(p: Electrical, n: Electrical) { c: f64 where c > 0.0; }\nanalog for Capacitor { i(p, n) +> c * ddt(p, n); }\n\
    pub module Isource(p: Electrical, n: Electrical) { dc: f64 = 1m; }\nanalog for Isource { i(p, n) +> dc; }\n\
    module Top() {\n    signal a: Electrical;\n    let s = Isource(gnd, a);\n    let r1 = Resistor(a, gnd) { r: 2k };\n    let r2 = Resistor(a, gnd) { r: 3k };\n    let c1 = Capacitor(a, gnd) { c: 1u };\n}\n";

#[test]
fn a_current_source_is_the_input_of_a_transfer_driven_at_its_two_nodes() {
    // the unit current enters `a` through the source `s`: 1.2 kOhm in volts per ampere, and the same input and output resistance
    let table = TransferRun::open(CURRENT_INTO, "s").unwrap_or_else(|f| panic!("{f}"));
    for quantity in ["gain", "input_impedance", "output_impedance"] {
        assert!((ValueInputRun::value(&table, quantity) - 1200.0).abs() < 1e-6, "{quantity}: {table:?}");
    }
    // turned about, the current leaves `a`: the gain changes sign, the resistance the source sees does not
    let reversed = CURRENT_INTO.replace("Isource(gnd, a)", "Isource(a, gnd)");
    let table = TransferRun::open(&reversed, "s").unwrap_or_else(|f| panic!("{f}"));
    assert!((ValueInputRun::value(&table, "gain") + 1200.0).abs() < 1e-6, "{table:?}");
    assert!((ValueInputRun::value(&table, "input_impedance") - 1200.0).abs() < 1e-6, "{table:?}");
}

#[test]
fn a_current_source_is_the_input_of_a_pole_zero_run() {
    // `H(s) = R / (1 + s R C)` for the unit current into `a`: one pole at -1 / (1.2 kOhm * 1 uF) and no zero
    let table = TransferRun::analysis(CURRENT_INTO, "pz", "s").unwrap_or_else(|f| panic!("{f}"));
    let poles: Vec<f64> = table.rows.iter().filter(|row| row[0] == TableCell::Text("pole".into())).map(|row| ValueInputRun::real(&row[1])).collect();
    assert_eq!(poles.len(), 1, "{table:?}");
    assert!((poles[0] + 1.0 / 1.2e-3).abs() < 1e-3 * (1.0 / 1.2e-3), "{table:?}");
    assert!(table.rows.iter().all(|row| row[0] != TableCell::Text("zero".into())), "no zero: {table:?}");
}

#[test]
fn the_input_of_a_transfer_with_no_branch_or_several_is_e0801_as_the_current_is() {
    // no branch: E0801 for `i(q)` and for the input `q`; more than one: E0801 naming each by its ends
    for (instance, needle) in [("q", "no potential branch and no flow contribution"), ("t", "more than one branch")] {
        let (code, message) = TransferRun::refusal(TransferRun::open(TRANSFER_INPUTS, instance));
        assert_eq!(code, "E0801", "{message}");
        assert!(message.contains(needle), "{message}");
        let probe = PlacerRun::open(TRANSFER_INPUTS, &[&format!("i({instance})")]).expect_err("the probe is refused too");
        assert!(probe.to_string().contains(needle), "the probe says the same: {probe}");
    }
}
