//! Scope: the `where` of every param of the library `std::spice` that refuses a value: a placement with the value the
//! condition forbids is `E0317` naming the param, and the same placement with a value it allows elaborates.

use piperine_language_fixtures::elaboration::SourceElaboration;

/// A placement of a library module with the value a `where` refuses and one it allows.
struct RefusedValue {
    /// The param the condition is written on.
    param: &'static str,
    /// The placement the design is built around, with the refused value written `{refused}` and the allowed one `{allowed}`.
    placement: &'static str,
}

impl RefusedValue {
    /// The design that holds `placement` with `value` for the param.
    fn design(&self, value: &str) -> String {
        let placement = self.placement.replace("{value}", value);
        format!("module Top() {{\n    signal a: Electrical;\n    signal b: Electrical;\n{placement}\n}}\n")
    }
}

/// Every refusing `where` of the library, with the refused and the allowed value of its param.
struct RefusedValues;

impl RefusedValues {
    /// The cases: (param, placement with `{value}`, refused value, allowed value).
    fn cases() -> Vec<(RefusedValue, &'static str, &'static str)> {
        let line = |param: &'static str, placement: &'static str| RefusedValue { param, placement };
        vec![
            (line("k", "    let l1 = Inductor { l: 1m }(a, gnd);\n    let l2 = Inductor { l: 1m }(b, gnd);\n    let k1 = MutualInductor { k: {value} }(l1.link, l2.link);"), "1.5", "0.5"),
            (line("z0", "    let t1 = LosslessTransmissionLine { z0: {value} }(a, gnd, b, gnd);"), "-50.0", "50.0"),
            (line("td", "    let t1 = LosslessTransmissionLine { z0: 50.0, td: Some({value}) }(a, gnd, b, gnd);"), "-1n", "1n"),
            (line("f", "    let t1 = LosslessTransmissionLine { z0: 50.0, f: {value} }(a, gnd, b, gnd);"), "-1.0", "1G"),
            (line("nl", "    let t1 = LosslessTransmissionLine { z0: 50.0, nl: {value} }(a, gnd, b, gnd);"), "-1.0", "0.5"),
            (line("tr", "    let v1 = VoltageSource(a, gnd) { waveform: pulse { v1: 0.0, v2: 1.0, tr: {value}, tf: 1n } };"), "0.0", "1n"),
            (line("tf", "    let v1 = VoltageSource(a, gnd) { waveform: pulse { v1: 0.0, v2: 1.0, tr: 1n, tf: {value} } };"), "0.0", "1n"),
            (line("pw", "    let v1 = VoltageSource(a, gnd) { waveform: pulse { v1: 0.0, v2: 1.0, tr: 1n, tf: 1n, pw: Some({value}) } };"), "-1n", "0.0"),
            (line("per", "    let v1 = VoltageSource(a, gnd) { waveform: pulse { v1: 0.0, v2: 1.0, tr: 1n, tf: 1n, pw: Some(1n), per: Some({value}) } };"), "0.0", "1u"),
            (line("freq", "    let v1 = VoltageSource(a, gnd) { waveform: sine { vo: 0.0, va: 1.0, freq: {value} } };"), "0.0", "1k"),
            (line("tau1", "    let v1 = VoltageSource(a, gnd) { waveform: exponential { v1: 0.0, v2: 1.0, tau1: {value}, td2: 1u, tau2: 1u } };"), "0.0", "1u"),
            (line("td2", "    let v1 = VoltageSource(a, gnd) { waveform: exponential { v1: 0.0, v2: 1.0, td1: 2u, tau1: 1u, td2: {value}, tau2: 1u } };"), "1u", "3u"),
            (line("tau2", "    let v1 = VoltageSource(a, gnd) { waveform: exponential { v1: 0.0, v2: 1.0, tau1: 1u, td2: 1u, tau2: {value} } };"), "0.0", "1u"),
            (line("points", "    let v1 = VoltageSource(a, gnd) { waveform: piecewise_linear::<2> { points: {value} } };"), "[(1u, 0.0), (1u, 1.0)]", "[(0.0, 0.0), (1u, 1.0)]"),
            (line("r", "    let v1 = VoltageSource(a, gnd) { waveform: piecewise_linear::<3> { points: [(0.0, 0.0), (1u, 1.0), (2u, 0.0)], r: Some({value}) } };"), "0.5u", "1u"),
            (line("fm", "    let v1 = VoltageSource(a, gnd) { waveform: frequency_modulated { vo: 0.0, va: 1.0, fc: 1k, fm: {value} } };"), "0.0", "100.0"),
            (line("ts", "    let v1 = VoltageSource(a, gnd) { waveform: transient_random { kind: RandomKind::Gaussian, ts: {value} } };"), "0.0", "1u"),
            (line("nt", "    let v1 = VoltageSource(a, gnd) { waveform: transient_noise { na: 1.0, nt: {value} } };"), "0.0", "1u"),
        ]
    }

    /// The `use` lines every design of the cases begins with.
    const USES: &'static str = "use std::spice::passive::{Inductor, MutualInductor};\nuse std::spice::line::LosslessTransmissionLine;\nuse std::spice::source::{RandomKind, VoltageSource, exponential, frequency_modulated, piecewise_linear, pulse, sine, transient_noise, transient_random};\n";
}

#[test]
fn a_where_of_the_library_refuses_its_value_and_allows_another() {
    for (case, refused, allowed) in RefusedValues::cases() {
        let with_uses = |value: &str| format!("{}{}", RefusedValues::USES, case.design(value));
        let run = |value: &str| SourceElaboration::run(&with_uses(value), "Top").map(|_| ()).map_err(|error| SourceElaboration::codes(&error));
        assert_eq!(run(allowed), Ok(()), "`{}` = {allowed} is allowed", case.param);
        assert_eq!(run(refused), Err(vec!["E0317".to_string()]), "`{}` = {refused} is refused by its `where`", case.param);
    }
}

#[test]
fn a_list_of_one_corner_is_refused_by_the_where_on_its_length() {
    let design = format!("{}module Top() {{\n    signal a: Electrical;\n{}{}}}\n", RefusedValues::USES, "    let v1 = VoltageSource(a, gnd) { waveform: piecewise_linear::<1> { points: [(0.0, 0.0)] } };\n", "");
    let error = SourceElaboration::run(&design, "Top").expect_err("N >= 2 is false");
    assert!(!SourceElaboration::codes(&error).is_empty(), "a list of one corner is refused");
}

#[test]
fn the_flicker_params_out_of_range_are_refused() {
    let source = |param: &str, value: &str| {
        let others: Vec<String> = [("nalpha", "1.0"), ("namp", "1.0"), ("nfmin", "30.0")].iter().filter(|(name, _)| *name != param).map(|(name, other)| format!("{name}: Some({other})")).collect();
        format!("{}module Top() {{\n    signal a: Electrical;\n    let v1 = VoltageSource(a, gnd) {{ waveform: transient_noise {{ na: 1.0, nt: 1u, {}, {param}: Some({value}) }} }};\n}}\n", RefusedValues::USES, others.join(", "))
    };
    // at `nt` 1u, `nfmin` from 0.1 Hz (a run of 10^7 samples, the widest spacing the bank's bound holds) to under 500 kHz (Nyquist)
    for (param, value) in [("nalpha", "0.0"), ("nalpha", "2.0"), ("namp", "-1.0"), ("nfmin", "0.0"), ("nfmin", "0.05"), ("nfmin", "500k")] {
        let error = SourceElaboration::run(&source(param, value), "Top").expect_err("a value out of range is refused");
        assert_eq!(SourceElaboration::codes(&error), ["E0317"], "{param} = {value}");
    }
    for value in ["30.0", "0.1", "499k"] {
        assert!(SourceElaboration::run(&source("nfmin", value), "Top").is_ok(), "the 1/f part elaborates with nfmin {value}");
    }
}
