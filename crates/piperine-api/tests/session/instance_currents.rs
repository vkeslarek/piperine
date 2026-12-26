//! The current of an instance, `i(<instance>)`, and the input of a transfer analysis (Part III §8.3). For an instance of two
//! terminals the current is what enters its first one, whatever branches are inside, the instances it places included. For any other
//! it is the flow of the one branch the `analog` blocks of its own module write, with an end on a port where one has; the input of a
//! transfer analysis is one branch in both cases.

use piperine_api::{Failure, Project, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// The devices every design below places: a resistor of 1 kOhm by default.
const RESISTOR: &str = "use std::spice::source::*;\nmodule Resistor(p: Electrical, n: Electrical) { r: f64 = 1k; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\n";

/// A design of this file, run.
struct CurrentRun;

impl CurrentRun {
    /// The table of the analysis `overrides` asks for of `Top` in `design`, which `RESISTOR` precedes.
    fn table(design: &str, overrides: RequestOverrides) -> Result<Table, Failure> {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("currents.msl");
        std::fs::write(&file, format!("{RESISTOR}{design}")).expect("write");
        let project = Project::file(&file).unwrap_or_else(|failure| panic!("{failure}"));
        let spec = project.request(None, &RequestOverrides { top: Some("Top".into()), ..overrides })?;
        Session::open(&project, &spec, &CompileCache::shared().settings())?.run(&mut Ignore)
    }

    /// The request of `analysis` that prints `print`.
    fn printing(analysis: &str, print: &[&str]) -> RequestOverrides {
        RequestOverrides { analysis: Some(analysis.into()), print: print.iter().map(|entry| entry.to_string()).collect(), ..RequestOverrides::default() }
    }

    /// The real a cell holds.
    fn real(cell: &TableCell) -> f64 {
        match cell {
            TableCell::Real(value) => *value,
            other => panic!("a real, found {other:?}"),
        }
    }

    /// The value beside `name` in a table of names and values.
    fn value(table: &Table, name: &str) -> f64 {
        let row = table.rows.iter().find(|row| row[0] == TableCell::Text(name.into())).unwrap_or_else(|| panic!("no row {name} in {table:?}"));
        Self::real(&row[1])
    }

    /// Holds `i(<instance>)` at the operating point of `design` to each current of `expected`, to 1 nA.
    fn holds_at_the_operating_point(design: &str, expected: &[(&str, f64)]) {
        let print: Vec<String> = expected.iter().map(|(instance, _)| format!("i({instance})")).collect();
        let print: Vec<&str> = print.iter().map(String::as_str).collect();
        let table = Self::table(design, Self::printing("op", &print)).unwrap_or_else(|failure| panic!("{failure}"));
        for (instance, current) in expected {
            let found = Self::value(&table, &format!("i(Top.{instance})"));
            assert!((found - current).abs() < 1e-9, "i({instance}) is {found}, expected {current}");
        }
    }
}

/// A waveform of `std::spice::source`, whose value over the first 4 ns is not 0: the two modulated ones are 0 until their delay has
/// passed, so theirs is before time 0.
const WAVEFORMS: [&str; 8] = [
    "pulse { v1: 0.5, v2: 1.5, td: 1n, tr: 1n, tf: 1n, pw: 1n }",
    "sine { vo: 1.0, va: 0.5, freq: 100M }",
    "exponential { v1: 0.5, v2: 2.0, td1: 1n, tau1: 1n, td2: 3n, tau2: 1n }",
    "piecewise_linear::<3> { points: [(0.0, 0.5), (2n, 1.5), (4n, 1.0)] }",
    "frequency_modulated { vo: 1.0, va: 0.5, fc: 100M, mdi: 1.0, fm: 50M, td: -1n }",
    "amplitude_modulated { vo: 1.0, vmo: 0.5, vma: 0.2, fm: 50M, fc: 200M, td: -1n }",
    "transient_random { kind: RandomKind::Uniform, ts: 1n, param1: 0.1, param2: 1.0 }",
    "transient_noise { na: 0.1, nt: 1n, dc: 1.0 }",
];

#[test]
fn the_current_of_a_source_with_a_waveform_is_the_one_its_load_draws() {
    // the source and the load are in one loop: `i(s)`, from `p` to `n` through the source, is minus the current of 1 kOhm, at the
    // operating point and at every point of a transient. It read 0, the flow of the waveform's own state
    for waveform in WAVEFORMS {
        for given in ["", "dc: 2.0, "] {
            let design = format!("module Top() {{ signal a: Electrical; let s = VoltageSource(a, gnd) {{ {given}waveform: {waveform} }}; let r1 = Resistor(a, gnd); }}\n");
            let print = ["i(s)", "a"];
            let op = CurrentRun::table(&design, CurrentRun::printing("op", &print)).unwrap_or_else(|failure| panic!("{waveform}: {failure}"));
            let (current, potential) = (CurrentRun::value(&op, "i(Top.s)"), CurrentRun::value(&op, "Top.a"));
            assert!(potential > 0.4 && (current + potential / 1e3).abs() < 1e-9, "{given}{waveform}: {current} A at {potential} V");
            let request = RequestOverrides { stop: Some(4e-9), print_step: Some(1e-9), ..CurrentRun::printing("transient", &print) };
            let table = CurrentRun::table(&design, request).unwrap_or_else(|failure| panic!("{waveform}: {failure}"));
            assert!(table.rows.len() >= 5, "{table:?}");
            for row in &table.rows {
                let (current, potential) = (CurrentRun::real(&row[1]), CurrentRun::real(&row[2]));
                assert!(potential > 0.1 && (current + potential / 1e3).abs() < 1e-9, "{given}{waveform}: {row:?}");
            }
        }
    }
}

#[test]
fn the_current_of_a_current_source_with_a_waveform_is_the_waveform() {
    CurrentRun::holds_at_the_operating_point(
        "module Top() { signal a: Electrical; let s = CurrentSource(gnd, a) { waveform: sine { vo: 1m, va: 1m, freq: 1M, phase: 30.0 } }; let r1 = Resistor(a, gnd); }\n",
        &[("s", 1.5e-3), ("r1", 1.5e-3)],
    );
}

#[test]
fn a_source_with_a_waveform_is_the_input_of_a_transfer_and_answers_a_small_signal() {
    let source = |kind: &str, ends: &str| format!("module Top() {{ signal a: Electrical; signal mid: Electrical; let s = {kind}({ends}) {{ acmag: 2.0, waveform: sine {{ vo: 1.0, va: 0.5, freq: 1M }} }}; let r1 = Resistor(a, mid); let r2 = Resistor(mid, gnd) {{ r: 3k }}; }}\n");
    let transfer = |design: &str| {
        let request = RequestOverrides { analysis: Some("tf".into()), input: Some("s".into()), output: Some("mid".into()), ..RequestOverrides::default() };
        let table = CurrentRun::table(design, request).unwrap_or_else(|failure| panic!("{failure}"));
        (CurrentRun::value(&table, "gain"), CurrentRun::value(&table, "input_impedance"))
    };
    // 1 kOhm and 3 kOhm in series: the input resistance was 1e20 and the gain 0
    let (gain, resistance) = transfer(&source("VoltageSource", "a, gnd"));
    assert!((gain - 0.75).abs() < 1e-9 && (resistance - 4000.0).abs() < 1e-6, "gain {gain}, input resistance {resistance}");
    let (gain, resistance) = transfer(&source("CurrentSource", "gnd, a"));
    assert!((gain - 3000.0).abs() < 1e-6 && (resistance - 4000.0).abs() < 1e-6, "gain {gain}, input resistance {resistance}");
    // 2 V of small signal over 4 kOhm
    let request = RequestOverrides { from: Some(1e3), to: Some(1e4), points: Some(2), ..CurrentRun::printing("ac", &["i(s)"]) };
    let table = CurrentRun::table(&source("VoltageSource", "a, gnd"), request).unwrap_or_else(|failure| panic!("{failure}"));
    for row in &table.rows {
        assert!((CurrentRun::real(&row[1]) - 0.5e-3).abs() < 1e-9, "{row:?}");
    }
}

/// Modules whose `analog` places an operator with a state, before or beside the contribution of their own.
const PLACERS: &str = "module Integrating(p: Electrical, n: Electrical) { }\nanalog for Integrating { let y = idt(v(p, n), ic: 0.0); i(p, n) +> v(p, n) / 1k + 0.0 * y; }\n\
    module Slewed(p: Electrical, n: Electrical) { }\nanalog for Slewed { i(p, n) +> slew(v(p, n) / 1k, rise: 1.0, fall: 1.0); }\n\
    module Driven(p: Electrical, n: Electrical) { }\nanalog for Driven { let y = idt(v(p, n), ic: 0.0); if is_static() { v(p, n) +> 1.0 + 0.0 * y; } else { v(p, n) +> 1.0; } }\n\
    module Parent(p: Electrical, n: Electrical) { let inner = Slewed(p, n); }\nanalog for Parent { let y = idt(v(p, n), ic: 0.0); i(p, n) +> v(p, n) / 500.0 + 0.0 * y; }\n\
    module Top() { signal a: Electrical; let s = Driven(a, gnd); let first = Integrating(a, gnd); let second = Slewed(a, gnd); let third = Parent(a, gnd); }\n";

#[test]
fn the_current_of_a_module_that_places_an_instance_holds_its_childs() {
    // 1 V: 1 mA, 1 mA, and 3 mA into `third`, its own 2 mA and its child's 1 mA, which the child's path reads alone; the source
    // carries the 5 mA. The state of an `idt` or a `slew` draws nothing from the port
    CurrentRun::holds_at_the_operating_point(PLACERS, &[("first", 1e-3), ("second", 1e-3), ("third", 3e-3), ("third.inner", 1e-3), ("s", -5e-3)]);
}

/// Modules that read the `inflow()` of their second port, one of them in an operator it places.
const METERED: &str = "module Metered(p: Electrical, n: Electrical) { }\nanalog for Metered { let back = n.inflow(); i(p, n) +> v(p, n) / 1k + 0.0 * back; }\n\
    module Back(p: Electrical, n: Electrical) -> f64 { n.inflow() }\nanalog for Back { i(p, n) +> v(p, n) / 1k; }\n\
    module Placer(p: Electrical, n: Electrical) { }\nanalog for Placer { let back = Back(p, n); i(p, n) +> v(p, n) / 500.0 + 0.0 * back; }\n\
    module Top() { signal a: Electrical; let s = VoltageSource(a, gnd) { dc: 1.0 }; let first = Metered(a, gnd); let second = Placer(a, gnd); }\n";

#[test]
fn a_port_whose_inflow_is_read_leaves_the_current_of_the_instance_as_it_is() {
    // the flow entering at `n` is minus the current from `p` to `n`: a read of it does not turn `i(first)` round, and the one an
    // operator reads is the operator's; `second` draws its own 2 mA and the 1 mA of the operator it places
    CurrentRun::holds_at_the_operating_point(METERED, &[("first", 1e-3), ("second", 3e-3), ("second.back", 1e-3), ("s", -4e-3)]);
}

#[test]
fn a_module_that_writes_no_branch_has_no_current_though_its_operator_has_one() {
    let design = "module Load(p: Electrical) -> f64 { v(p) }\nanalog for Load { i(p, gnd) +> v(p) / 1k; }\nmodule Placer(p: Electrical) { }\nanalog for Placer { let l = Load(p); }\n\
        module Top() { signal a: Electrical; let s = VoltageSource(a, gnd) { dc: 1.0 }; let x = Placer(a); }\n";
    CurrentRun::holds_at_the_operating_point(design, &[("x.l", 1e-3)]);
    match CurrentRun::table(design, CurrentRun::printing("op", &["i(x)"])) {
        Err(Failure::Host { code: "E0801", message }) => assert!(message.contains("no potential branch and no flow contribution"), "{message}"),
        other => panic!("`x` writes no branch: E0801, found {other:?}"),
    }
}

/// Modules that declare a state of their own and define it before they contribute between their ports: the end on a port is written as
/// the port, as an element of an array of ports, as a field of a bundle, as a node a branch of 0 V joins to the port, through an alias
/// of the module, and beside a read of the port's `inflow()`.
const OWN_STATES: &str = "struct Pair { p: Electrical, n: Electrical }\n\
    module Driven(p: Electrical, n: Electrical) { volts: f64 = 1.0; signal y: State; }\nanalog for Driven { potential(y) +> volts - ddt(y); v(p, n) +> potential(y); }\n\
    alias Renamed = Driven { volts: 2.0 };\n\
    module Drawing(p: Electrical, n: Electrical) { signal y: State; }\nanalog for Drawing { potential(y) +> v(p, n) - ddt(y); i(p, n) +> potential(y) / 1k; }\n\
    module Arrayed(ends: [Electrical; 2]) { signal y: State; }\nanalog for Arrayed { potential(y) +> 3.0 - ddt(y); v(ends[1], ends[0]) +> potential(y); }\n\
    module Bundled(ends: Pair) { signal y: State; }\nanalog for Bundled { potential(y) +> 4.0 - ddt(y); v(ends.p, ends.n) +> potential(y); }\n\
    module Joined(p: Electrical, n: Electrical) { signal y: State; signal inside: Electrical; }\nanalog for Joined { potential(y) +> 5.0 - ddt(y); v(p, inside) +> 0.0; v(inside, n) +> potential(y); }\n\
    module Metered(p: Electrical, n: Electrical) { signal y: State; }\nanalog for Metered { let back = n.inflow() + p.inflow(); potential(y) +> 6.0 - ddt(y); v(p, n) +> potential(y) + 0.0 * back; }\n\
    module Answering(p: Electrical, n: Electrical) -> f64 { signal y: State; potential(y) }\nanalog for Answering { potential(y) +> 7.0 - ddt(y); v(p, n) +> potential(y); }\n\
    module Top() {\n    signal a: Electrical;\n    signal b: Electrical;\n    signal d: Electrical;\n    signal e: Electrical;\n    signal f: Electrical;\n    signal g: Electrical;\n\
    let first = Driven(a, gnd); let ra = Resistor(a, gnd); let drawing = Drawing(a, gnd);\n    let second = Renamed(b, gnd); let rb = Resistor(b, gnd);\n\
    signal c: [Electrical; 2]; let third = Arrayed(c); let rc = Resistor(c[1], c[0]); let low = Resistor(c[0], gnd);\n    let fourth = Bundled(Pair { p: d, n: gnd }); let rd = Resistor(d, gnd);\n\
    let fifth = Joined(e, gnd); let re = Resistor(e, gnd);\n    let sixth = Metered(f, gnd); let rf = Resistor(f, gnd);\n    let seventh = Answering(g, gnd); let rg = Resistor(g, gnd);\n}\n";

#[test]
fn a_state_the_module_declares_is_not_its_current_whatever_way_the_port_is_reached() {
    // `y` is the first potential branch of each body and has no end on a port: each `i(<instance>)` read its flow, 0.
    // `third` writes its one branch from its second terminal to its first: 3 mA enter the first
    let expected = [("first", -2e-3), ("drawing", 1e-3), ("second", -2e-3), ("third", 3e-3), ("fourth", -4e-3), ("fifth", -5e-3), ("sixth", -6e-3), ("seventh", -7e-3)];
    CurrentRun::holds_at_the_operating_point(OWN_STATES, &expected);
}

#[test]
fn a_module_with_no_branch_at_a_port_has_the_first_of_those_it_writes() {
    // none of the branches of `x` ends on its port: all of them count, and the order of §8.3 chooses the potential one, 1 V over 1 kOhm
    let design = "module Closed(p: Electrical) { signal a: Electrical; let r1 = Resistor(a, gnd); }\nanalog for Closed { v(a, gnd) +> 1.0; }\n\
        module Top() { signal t: Electrical; let r1 = Resistor(t, gnd); let x = Closed(t); }\n";
    CurrentRun::holds_at_the_operating_point(design, &[("x", -1e-3)]);
}

/// Modules of two terminals whose current is more than one branch of their own: a junction behind its series resistance, a
/// resistor and a capacitor in line, a leak to ground inside, a branch written from the second terminal, a module with a result that
/// places a resistor beside its own branch, and a source in line with a resistor beside another.
const INSIDE: &str = "use std::spice::diode::*;\nuse std::spice::passive::*;\n\
    module Series(p: Electrical, n: Electrical) { signal m: Electrical; let r = Resistor(p, m) { r: 100.0 }; let d = Diode(m, n) { cjo: 10p }; }\n\
    module Leak(p: Electrical, n: Electrical) { signal m: Electrical; let r1 = Resistor(p, m); let r2 = Resistor(m, n) { r: 2k }; let r3 = Resistor(m, gnd) { r: 3k }; }\n\
    module Back(p: Electrical, n: Electrical) { }\nanalog for Back { i(n, p) +> v(n, p) / 1k; }\n\
    module Load(p: Electrical, n: Electrical) -> f64 { let r = Resistor(p, n); v(p, n) }\nanalog for Load { i(p, n) +> v(p, n) / 500.0; }\n\
    module Branchy(p: Electrical, n: Electrical) { signal m: Electrical; let e = VoltageSource(m, p) { dc: Some(0.5) }; let r1 = Resistor(m, n); let r2 = Resistor(p, n) { r: 2k }; }\n\
    module Probed(p: Electrical, n: Electrical) { }\nanalog for Probed { let back = p.inflow(); i(p, n) +> v(p, n) / 1k; }\n\
    module Holder(p: Electrical, n: Electrical) { let inner = Probed(p, n); let extra = Resistor(p, n) { r: 500.0 }; }\n";

/// One source of 0.75 V and 1 V of small signal on the instance `x` of `module` alone: what enters `x` is what leaves the source.
struct Alone;

impl Alone {
    /// The design.
    fn design(module: &str) -> String {
        format!("{INSIDE}module Top() {{ signal a: Electrical; let v1 = VoltageSource(a, gnd) {{ dc: Some(0.75), acmag: 1.0, waveform: sine {{ vo: 0.6, va: 0.2, freq: 10M }} }}; let x = {module}(a, gnd); }}\n")
    }

    /// Holds `i(x)` to minus `i(v1)` in every row of the `analysis`, to 1 pA, or 1 part in 1e9 of a larger current.
    fn holds(module: &str, request: RequestOverrides, columns: usize) {
        let table = CurrentRun::table(&Self::design(module), request).unwrap_or_else(|failure| panic!("{module}: {failure}"));
        assert!(!table.rows.is_empty(), "{module}: {table:?}");
        for row in &table.rows {
            for column in 0..columns {
                let (x, source) = (CurrentRun::real(&row[1 + column]), CurrentRun::real(&row[1 + columns + column]));
                // `ac` prints magnitudes and phases, half a turn apart
                let expected = match (columns, column) {
                    (1, _) => -source,
                    (_, 0) => source,
                    _ => source + if source > 0.0 { -180.0 } else { 180.0 },
                };
                assert!((x - expected).abs() <= 1e-12 + 1e-9 * expected.abs(), "{module}: {row:?}");
            }
        }
    }
}

#[test]
fn the_current_of_two_terminals_is_what_enters_the_first_in_every_analysis() {
    for module in ["Series", "Back", "Load", "Branchy", "Probed", "Holder", "Diode"] {
        let print = ["i(x)", "i(v1)"];
        let op = CurrentRun::table(&Alone::design(module), CurrentRun::printing("op", &print)).unwrap_or_else(|failure| panic!("{module}: {failure}"));
        let (x, source) = (CurrentRun::value(&op, "i(Top.x)"), CurrentRun::value(&op, "i(Top.v1)"));
        assert!(x > 1e-9 && (x + source).abs() <= 1e-9 * x, "{module}: {x} A against {source} A");
        Alone::holds(module, RequestOverrides { from: Some(1e6), to: Some(1e8), points: Some(2), ..CurrentRun::printing("ac", &print) }, 2);
        Alone::holds(module, RequestOverrides { stop: Some(1e-7), print_step: Some(2.5e-8), ..CurrentRun::printing("transient", &print) }, 1);
        Alone::holds(module, RequestOverrides { sweep: Some("v1.dc".into()), from: Some(0.7), to: Some(0.75), step: Some(0.05), ..CurrentRun::printing("dc", &print) }, 1);
    }
}

#[test]
fn what_leaves_to_ground_inside_is_counted_at_the_first_terminal_alone() {
    // `p` 1 V, `n` 0: 1 k to `m`, 2 k and 3 k from `m` to ground are 1.2 k, so 1 / 2.2 k enters `p`; `ports` is `inflow()`'s reading
    let design = format!("{INSIDE}module Top() {{ signal a: Electrical; let v1 = VoltageSource(a, gnd) {{ dc: Some(1.0) }}; let x = Leak(a, gnd); let h = Holder(a, gnd); }}\n");
    CurrentRun::holds_at_the_operating_point(&design, &[("x", 1.0 / 2200.0), ("h", 3e-3), ("h.inner", 1e-3)]);
}

#[test]
fn the_sensitivity_of_a_summed_current_is_the_sum_of_its_branches() {
    // 1 V: `r1` sees 1.5 V and `r2` 1 V, so `i(x)` is 1.5 / r1 + 1 / r2, a source's unknown and a resistor's term
    let design = format!("{INSIDE}module Top() {{ signal a: Electrical; let v1 = VoltageSource(a, gnd) {{ dc: Some(1.0) }}; let x = Branchy(a, gnd); }}\n");
    let request = RequestOverrides { with_respect_to: vec!["x.r1.r".into(), "x.r2.r".into()], ..CurrentRun::printing("sens", &["i(x)", "i(x.r1.p, x.r1.n)"]) };
    let table = CurrentRun::table(&design, request).unwrap_or_else(|failure| panic!("{failure}"));
    let expected = [[-1.5e-6, -1.5e-6], [-2.5e-7, 0.0]];
    for (row, wanted) in table.rows.iter().zip(expected) {
        for (cell, wanted) in row[1..].iter().zip(wanted) {
            assert!((CurrentRun::real(cell) - wanted).abs() < 1e-12, "{row:?}");
        }
    }
}

#[test]
fn the_noise_of_a_summed_current_is_that_of_its_branches() {
    // `i(x)` into two resistors to the 0 V of a source: 1 k and 2 k in parallel, `sqrt(4 k T / R)`; into a capacitor, which
    // makes none and has a charge and no flow, 0. It was `has no term b0.flow`
    let design = "module Noisy(p: Electrical, n: Electrical) { r: f64 = 1k; }\nanalog for Noisy { i(p, n) +> v(p, n) / r + white_noise(4.0 * 1.380649e-23 * 300.15 / r, \"t\"); }\n\
        module Both(p: Electrical, n: Electrical) { let r1 = Noisy(p, n); let r2 = Noisy(p, n) { r: 2k }; }\n\
        module Cap(p: Electrical, n: Electrical) { }\nanalog for Cap { i(p, n) +> 1n * ddt(p, n); }\n\
        module Top() { signal a: Electrical; let v1 = VoltageSource(a, gnd) { acmag: 1.0 }; let x = Both(a, gnd); let c = Cap(a, gnd); }\n";
    let density = |output: &str| {
        let request = RequestOverrides { from: Some(1e3), to: Some(1e4), points: Some(2), output: Some(output.into()), ..CurrentRun::printing("noise", &[]) };
        let table = CurrentRun::table(&design, request).unwrap_or_else(|failure| panic!("{output}: {failure}"));
        CurrentRun::real(&table.rows[0][1])
    };
    // 27 degrees Celsius, the exact Boltzmann constant of the SI
    let expected = (4.0 * 1.380649e-23 * 300.15 * 1.5e-3_f64).sqrt();
    let found = density("i(x)");
    assert!((found - expected).abs() <= 1e-4 * expected, "{found} against {expected}");
    assert_eq!(density("i(c)"), 0.0);
}

#[test]
fn a_current_no_branch_says_is_refused() {
    let design = "module Shorted(p: Electrical, n: Electrical) { }\nanalog for Shorted { v(p, n) +> 0.0; }\n\
        module Sensing(p: Electrical, n: Electrical) { }\nanalog for Sensing { i(n, gnd) +> v(n) / 1k; }\n\
        module Top() { signal a: Electrical; signal b: Electrical; let v1 = VoltageSource(a, gnd) { dc: Some(1.0) }; let s = Shorted(a, b); let r = Resistor(b, gnd); let t = Sensing(a, b); }\n";
    for (entry, why) in [("i(s)", "its two terminals are one node inside it"), ("i(t)", "no branch of it reaches its first terminal")] {
        match CurrentRun::table(design, CurrentRun::printing("op", &[entry])) {
            Err(Failure::Host { code: "E0801", message }) => assert!(message.contains(why), "{entry}: {message}"),
            other => panic!("{entry}: E0801, found {other:?}"),
        }
    }
}

/// A current-controlled current source on a sense branch of 1 mA: `i(p, n)` is twice the current `cp` to `cn` senses.
const CONTROLLED: &str = "module Cccs(cp: Electrical, cn: Electrical, p: Electrical, n: Electrical) { gain: f64 = 2.0; }\nanalog for Cccs { v(cp, cn) +> 0.0; i(p, n) +> gain * i(cp, cn); }\nmodule Top() { signal a: Electrical; signal b: Electrical; signal c: Electrical; let v1 = VoltageSource(a, gnd) { dc: Some(1.0) }; let r1 = Resistor(a, b); let f = Cccs(b, gnd, c, gnd); let r2 = Resistor(c, gnd); }\n";

#[test]
fn the_current_of_an_instance_with_two_branches_is_refused_and_each_is_named_by_its_ends() {
    let Err(Failure::Host { code, message }) = CurrentRun::table(CONTROLLED, CurrentRun::printing("op", &["i(f)"])) else { panic!("two branches are refused") };
    assert_eq!(code, "E0801");
    assert!(message.contains("`i(f.cp, f.cn)`") && message.contains("`i(f.p, f.n)`"), "{message}");
    let print = ["i(f.cp, f.cn)", "i(f.p, f.n)"];
    let op = CurrentRun::table(CONTROLLED, CurrentRun::printing("op", &print)).unwrap_or_else(|failure| panic!("{failure}"));
    let sensed = CurrentRun::value(&op, "i(Top.f.cp,Top.f.cn)");
    let driven = CurrentRun::value(&op, "i(Top.f.p,Top.f.n)");
    assert!((sensed - 1e-3).abs() < 1e-9 && (driven - 2e-3).abs() < 1e-9, "sensed {sensed}, driven {driven}");
    // the same names in a transient and an `ac` run
    let request = RequestOverrides { stop: Some(2e-9), print_step: Some(1e-9), ..CurrentRun::printing("transient", &print) };
    let tran = CurrentRun::table(CONTROLLED, request).unwrap_or_else(|failure| panic!("{failure}"));
    assert!(tran.rows.iter().all(|row| (CurrentRun::real(&row[2]) - 2e-3).abs() < 1e-9), "{tran:?}");
    let request = RequestOverrides { from: Some(1e3), to: Some(1e4), points: Some(2), ..CurrentRun::printing("ac", &print) };
    CurrentRun::table(CONTROLLED, request).unwrap_or_else(|failure| panic!("ac: {failure}"));
}

#[test]
fn a_pair_of_ends_that_bounds_no_branch_is_refused() {
    for entry in ["i(f.n, f.p)", "i(f.p, f.cn)", "i(f.p, r2.n)", "i(gnd, gnd)"] {
        let Err(Failure::Host { code, message }) = CurrentRun::table(CONTROLLED, CurrentRun::printing("op", &[entry])) else { panic!("{entry} is refused") };
        assert_eq!(code, "E0801", "{entry}: {message}");
    }
}

#[test]
fn a_noise_output_and_a_transfer_input_name_one_branch_by_its_ends() {
    let noisy = RequestOverrides { from: Some(1e3), to: Some(1e4), points: Some(2), output: Some("i(f.p, f.n)".into()), input: Some("v1".into()), ..CurrentRun::printing("noise", &[]) };
    CurrentRun::table(CONTROLLED, noisy).unwrap_or_else(|failure| panic!("noise: {failure}"));
    let transfer = RequestOverrides { analysis: Some("tf".into()), input: Some("v1.p, v1.n".into()), output: Some("c".into()), ..RequestOverrides::default() };
    let table = CurrentRun::table(CONTROLLED, transfer).unwrap_or_else(|failure| panic!("tf: {failure}"));
    let ambiguous = RequestOverrides { analysis: Some("tf".into()), input: Some("f".into()), output: Some("c".into()), ..RequestOverrides::default() };
    assert!(matches!(CurrentRun::table(CONTROLLED, ambiguous), Err(Failure::Host { code: "E0801", .. })), "{table:?}");
}
