//! Elaboration equals the run, bit for bit (P3.10, Appendix C.2.4): every `f64` method of Appendix H.2, over operands
//! the `ShiftGenerator` draws, folded at elaboration in a `const` and computed in the run from a carrier, commits the same bytes.
//! The model is written for the operands at each run, compiled and run on the solver on this machine.
#![cfg(unix)]

use piperine_numbers_fixtures::random::ShiftGenerator;
use piperine_parity::buck_fixture::NetChanges;
use piperine_parity::mixed_design::BuiltDesign;
use piperine_parity::project::ParityProject;

/// One row of H.2 written over the operands `x` (in `(-1, 1)`) and `y` (in `(0.5, 4.5)`), each in its domain.
struct MethodRow {
    /// The expression, over `{x}` and `{y}`.
    written: &'static str,
}

impl MethodRow {
    /// Every `f64` method of H.2 that gives an `f64`: the 26 of one operand, the eight of two, `mul_add`, `clamp` and `powi`.
    const ALL: [MethodRow; 37] = [
        MethodRow { written: "{x}.abs()" }, MethodRow { written: "{y}.sqrt()" }, MethodRow { written: "{x}.exp()" },
        MethodRow { written: "{y}.ln()" }, MethodRow { written: "{y}.log10()" }, MethodRow { written: "{y}.log2()" },
        MethodRow { written: "{x}.sin()" }, MethodRow { written: "{x}.cos()" }, MethodRow { written: "{x}.tan()" },
        MethodRow { written: "{x}.asin()" }, MethodRow { written: "{x}.acos()" }, MethodRow { written: "{x}.atan()" },
        MethodRow { written: "{x}.sinh()" }, MethodRow { written: "{x}.cosh()" }, MethodRow { written: "{x}.tanh()" },
        MethodRow { written: "{y}.floor()" }, MethodRow { written: "{y}.ceil()" }, MethodRow { written: "{y}.round()" },
        MethodRow { written: "{y}.trunc()" }, MethodRow { written: "{y}.fract()" }, MethodRow { written: "{x}.signum()" },
        MethodRow { written: "{x}.to_degrees()" }, MethodRow { written: "{x}.to_radians()" }, MethodRow { written: "{x}.cbrt()" },
        MethodRow { written: "{x}.exp_m1()" }, MethodRow { written: "{x}.ln_1p()" },
        MethodRow { written: "{y}.powf({x})" }, MethodRow { written: "{x}.atan2({y})" }, MethodRow { written: "{x}.min({y})" },
        MethodRow { written: "{x}.max({y})" }, MethodRow { written: "{y}.rem_euclid({x})" }, MethodRow { written: "{x}.hypot({y})" },
        MethodRow { written: "{y}.copysign({x})" }, MethodRow { written: "{y}.div_euclid({x})" },
        MethodRow { written: "{x}.mul_add({y}, {x})" }, MethodRow { written: "{x}.clamp(-0.5, 0.5)" }, MethodRow { written: "{y}.powi(7)" },
    ];

    /// The row over the operands named `x` and `y`.
    fn over(&self, x: &str, y: &str) -> String {
        self.written.replace("{x}", x).replace("{y}", y)
    }
}

/// The operands and the model that folds and computes every row over each pair of them.
struct EqualityModel {
    /// The pairs `(x, y)`.
    operands: Vec<(f64, f64)>,
}

impl EqualityModel {
    /// `count` pairs drawn from the generator: `x` uniform in `(-1, 1)`, `y` in `(0.5, 4.5)`.
    fn drawn(count: usize) -> EqualityModel {
        let mut random = ShiftGenerator::new(185);
        let mut unit = || (random.next_bits() >> 11) as f64 / (1u64 << 53) as f64;
        let operands = (0..count).map(|_| (unit() * 2.0 - 1.0, unit() * 4.0 + 0.5)).collect();
        EqualityModel { operands }
    }

    /// The carriers of one case, the `k` one folded at elaboration and the `c` one computed in the run.
    fn names(case: usize) -> (String, String) {
        (format!("k{case}"), format!("c{case}"))
    }

    /// The cases, in order: each row over each pair, as `(case, row over the consts, row over the carriers)`.
    fn cases(&self) -> Vec<(usize, String, String)> {
        let mut cases = Vec::new();
        for (pair, _) in self.operands.iter().enumerate() {
            for row in &MethodRow::ALL {
                cases.push((cases.len(), row.over(&format!("X{pair}"), &format!("Y{pair}")), row.over(&format!("x{pair}"), &format!("y{pair}"))));
            }
        }
        cases
    }

    /// The model: the operands as consts and as carriers, a `const` per case and a carrier per case for each path.
    fn text(&self) -> String {
        let mut text = String::from("pub module Osc(out clk: Bit = false) { f: f64 = 200M where f > 0.0; }\ndigital for Osc { on clk.changed() { clk <- !clk after 0.5 / f; } }\n");
        for (pair, (x, y)) in self.operands.iter().enumerate() {
            text.push_str(&format!("const X{pair}: f64 = {x:?};\nconst Y{pair}: f64 = {y:?};\n"));
        }
        let cases = self.cases();
        for (case, folded, _) in &cases {
            text.push_str(&format!("const K{case}: f64 = {folded};\n"));
        }
        text.push_str("module Bench() {\n    signal clk: Bit;\n");
        for (pair, (x, y)) in self.operands.iter().enumerate() {
            text.push_str(&format!("    signal x{pair}: Bit<f64> = {x:?};\n    signal y{pair}: Bit<f64> = {y:?};\n"));
        }
        for (case, _, _) in &cases {
            let (folded, computed) = Self::names(*case);
            text.push_str(&format!("    signal {folded}: Bit<f64> = 1234.5;\n    signal {computed}: Bit<f64> = 1234.5;\n"));
        }
        text.push_str("    let osc = Osc(clk) { f: 200M };\n}\ndigital for Bench {\n    on clk.rise() {\n");
        for (case, _, computed) in &cases {
            let (folded_name, computed_name) = Self::names(*case);
            text.push_str(&format!("        {folded_name} <- K{case};\n        {computed_name} <- {computed};\n"));
        }
        text.push_str("    }\n}\n");
        text
    }
}

#[test]
fn eval09_ac1_f64_method_appendix_h_evaluated_elaboration_over() {
    // EVAL-09 AC 1: over four pairs of `ShiftGenerator` operands, each of the 37 `f64` rows of H.2 folded in a `const` commits
    // the bytes the same row computes in the run, on this machine (Appendix C.2.4)
    let model = EqualityModel::drawn(4);
    let directory = tempfile::tempdir().expect("a directory for the model");
    let path = directory.path().join("elaboration_equality.msl");
    std::fs::write(&path, model.text()).expect("the model is written");
    let seen = BuiltDesign::of(&ParityProject::new(&path), "Bench").run(10e-9, 1e-9);
    for (case, folded, computed) in model.cases() {
        let (folded_name, computed_name) = EqualityModel::names(case);
        let at_elaboration = NetChanges::first_edge_value(&seen, &format!("Bench.{folded_name}"));
        let in_the_run = NetChanges::first_edge_value(&seen, &format!("Bench.{computed_name}"));
        assert_eq!(at_elaboration, in_the_run, "`{folded}` at elaboration against `{computed}` in the run");
    }
}
