//! `tf` and `pz` answer for the circuit `ac` sweeps: Part V §16.3 builds both from the sweep's linearization, where `is_static()` is
//! false, so an `idt` its `ic` holds at the operating point integrates (§11.1.5). `tf` is the limit at zero frequency: the numbers
//! that have one are given and one that has none is refused. Each run is held to its closed form, and the gain to an `ac` at 1 uHz.

use piperine_api::{Failure, Project, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// The source, the parts and the nodes `a` (driven) and `o` (read) of every design; its `Top` is left open.
const PARTS: &str = "use std::spice::line::{LossyTransmissionLine, SingleLossyTransmissionLine};
module Src(p: Electrical) { dc: f64 = 1.0; }
analog for Src { v(p) +> dc + ac_stim(1.0); }
module Resistor(p: Electrical, n: Electrical) { r: f64; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
module Capacitor(p: Electrical, n: Electrical) { c: f64; ic: Option<f64> = None; signal q: Charge; }
analog for Capacitor {
    charge(q) +> c * v(p, n);
    if ic.is_some() && is_static() { v(p, n) +> ic.unwrap_or(0.0); } else { i(p, n) +> ddt(q); }
}
module Top() {
    signal a: Electrical;
    signal o: Electrical;
    let s = Src(a);
";

/// One design.
struct Transfer {
    /// Its source.
    source: String,
}

impl Transfer {
    /// The design whose `Top` places `parts` and contributes `analog`.
    fn of(parts: &str, analog: &str) -> Transfer {
        Transfer { source: format!("{PARTS}    {parts}\n}}\nanalog for Top {{ {analog} }}\n") }
    }

    /// The table of a run.
    fn run(&self, overrides: RequestOverrides) -> Result<Table, Failure> {
        let directory = tempfile::tempdir().expect("a directory");
        let file = directory.path().join("transfer.msl");
        std::fs::write(&file, &self.source).expect("the design is written");
        let project = Project::file(&file).unwrap_or_else(|failure| panic!("{failure}"));
        let spec = project.request(None, &RequestOverrides { top: Some("Top".into()), ..overrides }).unwrap_or_else(|failure| panic!("{failure}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|failure| panic!("{failure}"));
        session.run(&mut Ignore)
    }

    /// The table of a run from `s` to `o`.
    fn between(&self, analysis: &str) -> Result<Table, Failure> {
        self.between_ends(analysis, "o")
    }

    /// The table of a run from `s` to `output`.
    fn between_ends(&self, analysis: &str, output: &str) -> Result<Table, Failure> {
        self.run(RequestOverrides { analysis: Some(analysis.into()), input: Some("s".into()), output: Some(output.into()), ..RequestOverrides::default() })
    }

    /// The real in `cell`.
    fn real(cell: &TableCell) -> f64 {
        match cell {
            TableCell::Real(value) => *value,
            other => panic!("a real, found {other:?}"),
        }
    }

    /// The gain, the input impedance and the output impedance of `tf`.
    fn numbers(&self) -> [f64; 3] {
        let table = self.between("tf").unwrap_or_else(|failure| panic!("{failure}\n{}", self.source));
        ["gain", "input_impedance", "output_impedance"].map(|quantity| {
            let row = table.rows.iter().find(|row| row[0] == TableCell::Text(quantity.into())).unwrap_or_else(|| panic!("no `{quantity}` in {table:?}"));
            Transfer::real(&row[1])
        })
    }

    /// What `ac` gives at `o` at 1 uHz, in magnitude.
    fn slow_magnitude(&self) -> f64 {
        let sweep = RequestOverrides { analysis: Some("ac".into()), print: vec!["o".into()], from: Some(1e-6), to: Some(1e-6), points: Some(1), ..RequestOverrides::default() };
        Transfer::real(&self.run(sweep).unwrap_or_else(|failure| panic!("{failure}")).rows[0][1])
    }

    /// Requires `tf` to give `expected` (gain, input impedance, output impedance), and `ac` its gain.
    fn assert_transfer(&self, expected: [f64; 3]) {
        let found = self.numbers();
        for (found, expected) in found.iter().zip(expected) {
            assert!((found - expected).abs() <= 1e-9 * expected.abs().max(1e-3), "{found} for {expected}\n{}", self.source);
        }
        let slow = self.slow_magnitude();
        assert!((slow - expected[0].abs()).abs() <= 1e-9 * expected[0].abs().max(1e-3), "`ac` gives {slow}\n{}", self.source);
    }

    /// Requires `pz` to give the real poles `expected`, in order.
    fn assert_poles(&self, expected: &[f64]) {
        self.assert_poles_at("o", expected);
    }

    /// Requires `pz` to `output` to give the real poles `expected`, in order.
    fn assert_poles_at(&self, output: &str, expected: &[f64]) {
        let table = self.between_ends("pz", output).unwrap_or_else(|failure| panic!("{failure}\n{}", self.source));
        let poles: Vec<f64> = table.rows.iter().filter(|row| row[0] == TableCell::Text("pole".into())).map(|row| Transfer::real(&row[1])).collect();
        assert_eq!(poles.len(), expected.len(), "{table:?}");
        for (found, expected) in poles.iter().zip(expected) {
            assert!((found / expected - 1.0).abs() < 1e-9, "{poles:?}");
        }
    }

    /// Requires `analysis` to refuse the design with every text of `parts` in the message.
    fn assert_refused(&self, analysis: &str, parts: &[&str]) {
        self.assert_refused_at(analysis, "o", parts);
    }

    /// Requires `analysis` to `output` to refuse the design with every text of `parts` in the message.
    fn assert_refused_at(&self, analysis: &str, output: &str, parts: &[&str]) {
        let text = match self.between_ends(analysis, output) {
            Err(failure) => failure.to_string(),
            Ok(table) => panic!("{table:?}\n{}", self.source),
        };
        for part in parts {
            assert!(text.contains(part), "`{part}` is not in: {text}");
        }
    }
}

/// An open circuit, as ngspice's `.tf` prints it.
const OPEN: f64 = 1e20;

#[test]
fn an_idt_with_an_initial_value_in_a_loop_has_the_gain_and_the_pole_of_the_loop() {
    // s·o = 1000·(a − o): the same circuit with the `ic` and without it
    for initial in [", 0.25", ""] {
        let follower = Transfer::of("", &format!("v(o) +> idt((v(a) - v(o)) * 1e3{initial});"));
        follower.assert_transfer([1.0, OPEN, 0.0]);
        follower.assert_poles(&[-1e3]);
    }
}

#[test]
fn an_idt_outside_a_loop_has_no_gain_at_zero_frequency() {
    let integrator = Transfer::of("", "v(o) +> idt(v(a) * 1e3, 0.25);");
    integrator.assert_refused("tf", &["E0503", "the gain has no limit at zero frequency", "Top.o"]);
}

#[test]
fn an_integrator_beside_the_path_leaves_the_gain() {
    // the integral of `a` grows without bound, and `o` does not read it
    let beside = Transfer::of("signal w: Electrical; let r1 = Resistor { r: 1k }(a, o); let r2 = Resistor { r: 1k }(o, gnd);", "v(w) +> idt(v(a) * 1e3, 0.25);");
    beside.assert_transfer([0.5, 2e3, 5e2]);
}

#[test]
fn a_branch_is_the_arm_the_sweep_takes() {
    // the static arm holds `o` at 0.3 V; the other is a kilohm to ground
    let arms = Transfer::of("let r1 = Resistor { r: 1k }(a, o);", "if is_static() { v(o) +> 0.3; } else { i(o) +> v(o) / 1k; }");
    arms.assert_transfer([0.5, 2e3, 5e2]);
}

#[test]
fn a_node_only_capacitors_reach_divides_by_their_capacitances() {
    // 3 nF to ground, held at 0.5 V at the operating point, 1 nF from `a`: a quarter at every frequency, behind an impedance that
    // grows without bound
    let parts = |bleed: &str| format!("let c1 = Capacitor {{ c: 1n }}(a, o); let c2 = Capacitor {{ c: 3n, ic: Some(0.5) }}(o, gnd); {bleed}");
    let floating = Transfer::of(&parts(""), "");
    let slow = floating.slow_magnitude();
    assert!((slow - 0.25).abs() < 1e-12, "{slow}");
    floating.assert_refused("tf", &["E0503", "the output resistance has no limit at zero frequency", "Top.o"]);
    // a megohm at `o` makes it a high pass: no gain at zero frequency, and the pole of 4 nF with it
    let bled = Transfer::of(&parts("let r1 = Resistor { r: 1M }(o, gnd);"), "");
    let [gain, input, output] = bled.numbers();
    assert!(gain == 0.0 && input == OPEN && (output / 1e6 - 1.0).abs() < 1e-9, "{gain} {input} {output}");
    bled.assert_poles(&[-250.0]);
}

#[test]
fn a_transition_gives_no_small_signal() {
    // its operand is discrete: a constant of the linearization, in the static arm and in the other
    let stepped = Transfer::of("let r1 = Resistor { r: 1k }(a, o); let r2 = Resistor { r: 1k }(o, gnd);", "i(o) +> 1e-3 * transition(1.0, 0.0, 1n, 1n);");
    stepped.assert_transfer([0.5, 2e3, 5e2]);
}

#[test]
fn a_laplace_filter_has_its_dc_gain_and_its_pole() {
    let filter = Transfer::of("", "v(o) +> laplace_nd::<1, 2>(v(a)) { num: [2.0], den: [1.0, 1e-3] };");
    filter.assert_transfer([2.0, OPEN, 0.0]);
    filter.assert_poles(&[-1e3]);
}

#[test]
fn a_sampled_filter_has_its_gain_at_z_one_and_no_poles_of_a_pencil() {
    // 0.5/(1 − 0.5/z) is 1 at z = 1. Its response is a sum of delays, whatever the period
    for period in ["1e-6", "1e-3"] {
        let filter = Transfer::of("", &format!("v(o) +> zi_nd::<1, 1>(v(a), {period}) {{ num: [0.5], den: [-0.5] }};"));
        filter.assert_transfer([1.0, OPEN, 0.0]);
        filter.assert_refused("pz", &["`delay`", "stands between the input and the output"]);
    }
}

/// A low pass of 1 ms at `r`, its delayed copy at `o`, that copy added to it at `z`, and `r` through a lag of 1 us given as a kernel at `l`.
const HISTORIES: [&str; 2] = [
    "signal r: Electrical; signal l: Electrical; signal z: Electrical;",
    "v(r) +> idt((v(a) - v(r)) * 1e3); v(o) +> delay(r, 1u); v(z) +> v(r) - 0.5 * delay(r, 1u);
     v(l) +> convolve(r, |lag| lag - 1u * (1.0 - (-lag / 1u).exp()), 1.0,
         |f| { let wt = 2.0 * PI * f * 1u; (1.0 / (1.0 + wt * wt), -wt / (1.0 + wt * wt)) });",
];

#[test]
fn a_delay_or_a_convolution_before_the_output_has_no_poles_and_zeros() {
    let [parts, analog] = HISTORIES;
    let histories = Transfer::of(parts, analog);
    for (output, operator) in [("o", "`delay`"), ("z", "`delay`"), ("l", "`convolve`")] {
        histories.assert_refused_at("pz", output, &[operator, "stands between the input and the output"]);
    }
}

#[test]
fn a_delay_and_a_convolution_beside_the_path_leave_the_poles() {
    let [parts, analog] = HISTORIES;
    Transfer::of(parts, analog).assert_poles_at("r", &[-1e3]);
}

#[test]
fn a_delay_in_a_loop_on_the_path_is_refused_and_in_one_beside_it_is_not() {
    let low_pass = "v(o) +> idt((v(a) - v(o)) * 1e3);";
    let beside = Transfer::of("signal w: Electrical;", &format!("{low_pass} v(w) +> v(o) + 0.5 * delay(w, 1u);"));
    beside.assert_poles(&[-1e3]);
    beside.assert_transfer([1.0, OPEN, 0.0]);
    let around = Transfer::of("", "v(o) +> idt((v(a) - delay(o, 1u)) * 1e3);");
    around.assert_refused("pz", &["`delay`", "stands between the input and the output"]);
    around.assert_transfer([1.0, OPEN, 0.0]);
}

#[test]
fn a_delay_in_an_arm_that_is_not_taken_is_no_part_of_the_transfer() {
    let arm = |delayed: bool| Transfer::of("", &format!("let x = if {delayed} {{ delay(a, 1u) }} else {{ v(a) }}; v(o) +> idt((x - v(o)) * 1e3);"));
    arm(false).assert_poles(&[-1e3]);
    arm(true).assert_refused("pz", &["`delay`"]);
}

#[test]
fn a_value_that_reads_the_frequency_has_no_pencil() {
    let reader = Transfer::of("let r1 = Resistor { r: 1k }(a, o);", "i(o) +> v(o) * 1e-3 * (1.0 + freq() / 1G);");
    reader.assert_refused("pz", &["not affine in jω"]);
}

#[test]
fn a_line_with_series_resistance_is_that_resistance_at_zero_frequency() {
    // 50 ohms and the line's 100 into 50: a quarter, and the source sees 200. The admittance of the line, sqrt(jωC/(R + jωL)), has
    // no inverse at 0 Hz
    for line in ["LossyTransmissionLine { r: 100.0, l: 250n, g: 0.0, c: 100p, len: 1.0 }(m, gnd, o, gnd)", "LossyTransmissionLine { r: 100.0, l: 0.0, g: 0.0, c: 100p, len: 1.0 }(m, gnd, o, gnd)", "SingleLossyTransmissionLine { r: 100.0, l: 250n, g: 0.0, c: 100p, length: 1.0 }(m, o)"] {
        let matched = Transfer::of(&format!("signal m: Electrical; let r1 = Resistor {{ r: 50.0 }}(a, m); let y1 = {line}; let r2 = Resistor {{ r: 50.0 }}(o, gnd);"), "");
        let [gain, input, output] = matched.numbers();
        assert!((gain - 0.25).abs() < 1e-9 && (input - 200.0).abs() < 1e-6 && (output - 37.5).abs() < 1e-6, "{line}: {gain} {input} {output}");
        matched.assert_refused("pz", &["stands between the input and the output"]);
    }
}
