//! Places and copies run from MSL source: one test per run-time criterion, each model written in `tests/value_semantics/`,
//! elaborated by the front end, compiled and run on the solver. Every
//! expected value is computed here by Rust from the rule the test cites, never read back from the
//! model.
#![cfg(unix)]

use piperine_api::ApiRecordField;

use piperine_parity::source::bytes;
use piperine_parity::source::operators;
use piperine_parity::source::run;

use bytes::CarrierBytes;
use operators::PlaceOperators;
use run::SourceRun;

/// The model files of `tests/value_semantics/`.
const RUN: SourceRun = SourceRun::in_directory("tests/value_semantics");

/// How far the solver may move a value it was given as a current into 1 ohm: its `gmin` and
/// round-off, not a tolerance of the rules (a reaction's values are bit for bit).
const SOLVE: f64 = 1e-9;

#[test]
fn a_let_without_mut_runs_in_a_function_a_reaction_and_analog() {
    // VS-03 AC 1 (§1.5.12): `x = e` and every compound operator on a `let` with no marker, in a function, in a
    // reaction (bit for bit) and in an `analog` block (after the solve); a name a `match` arm or an `if let`
    // binds is assigned too (AC 3).
    let names = ["f", "g", "local_n", "in_arm", "in_if"];
    let committed = RUN.first_commits("places.msl", &names);
    let wanted = [CarrierBytes::real(PlaceOperators::real(2.0)), CarrierBytes::byte(PlaceOperators::integer(20)), CarrierBytes::byte(PlaceOperators::integer(20)), CarrierBytes::byte(4 + 1), CarrierBytes::byte(4 * 3)];
    for (k, name) in names.iter().enumerate() {
        assert_eq!(committed[k], wanted[k], "{name} is the value Rust gives");
    }
    let currents = RUN.operating_point("places.msl", "AnalogBench", &["a", "b"]);
    let analog = [PlaceOperators::real(2.0), 20.0f64 - 7.0 + 1.0];
    for (k, want) in analog.iter().enumerate() {
        assert!((currents[k] - want).abs() <= SOLVE * want.abs().max(1.0), "analog node {k}: {want:?}, the operating point has {:?}", currents[k]);
    }
}

#[test]
fn an_assigned_loop_variable_does_not_change_the_loop() {
    // VS-03 AC 3, VS-12 (§1.6.9): `for i in 0..n { i += 10; .. }` changes the copy the body names, not the
    // loop: the body runs for 0, 1, 2 and 3, and sees each of them plus ten.
    let committed = RUN.first_commits("places.msl", &["loop_sum", "loop_again"]);
    let sum: u8 = (0..4u8).map(|i| i + 10).sum();
    assert_eq!(committed[0], CarrierBytes::byte(sum), "the body of shifted_sum sees 10, 11, 12, 13");
    let steps = (0..4u8).count() as u8;
    assert_eq!(committed[1], CarrierBytes::byte(steps), "the loop counts 0 to 3 whatever the body does to its variable");
}

#[test]
fn a_closure_keeps_the_value_it_captured() {
    // VS-04 AC 1 (§1.5.14): the closure holds the value where it was written; the later assignment does not
    // reach it, and the local itself changes.
    let committed = RUN.first_commits("places.msl", &["kept", "latest"]);
    let captured = 3u8;
    let plus = move |x: u8| x + captured;
    let local = 10u8;
    assert_eq!(committed[0], CarrierBytes::byte(plus(1)), "the closure read 3");
    assert_eq!(committed[1], CarrierBytes::byte(local), "the local reads 10");
}

#[test]
fn a_callee_cannot_change_the_callers_local() {
    // VS-04 AC 2 (§1.4.6, §3.1.10): the argument is a copy; a `let` of it assigned in the callee leaves the
    // caller's local as it was.
    let committed = RUN.first_commits("places.msl", &["callee", "caller"]);
    assert_eq!(committed[0], CarrierBytes::byte(5 + 1), "the callee returns its own changed copy");
    assert_eq!(committed[1], CarrierBytes::byte(5), "the caller's local is as it was");
}

#[test]
fn a_value_is_read_twice() {
    // VS-04 AC 3 (§1.4.6): a value of any type is read twice with no move; a copy that is assigned leaves the
    // other reads of the original as they were.
    let committed = RUN.first_commits("places.msl", &["twice", "copied"]);
    assert_eq!(committed[0], CarrierBytes::byte(7 + 7), "x is read twice by read_twice");
    assert_eq!(committed[1], CarrierBytes::byte(6 + 5 + 5), "p changed to 6; q and a are 5");
}

#[test]
fn an_enum_without_copy_is_carried_and_compared() {
    // VS-05 AC 2 (§1.4.6, H.8): an enum that derives `Repr` and `PartialEq` and not `Clone` or `Copy` is carried
    // on a signal, compared with `==` and copied into a second local, as before: `Mode::Run` is variant 1 of
    // three, equal to its copy and not to `Mode::Hold`.
    let committed = RUN.first_commits("enums.msl", &["m", "same", "differs"]);
    let variant_run = 1u8;
    assert_eq!(committed[0], CarrierBytes::byte(variant_run), "the carried enum is its variant");
    assert_eq!(committed[1], CarrierBytes::byte((variant_run == variant_run) as u8), "a value equals its copy");
    assert_eq!(committed[2], CarrierBytes::byte((variant_run == 2) as u8), "Run is not Hold");
}

#[test]
fn a_string_is_passed_and_compared_by_value() {
    // VS-07 AC 1 (§1.2.9): a `str` is passed to a function, held by a `let` and a `const`, and compared with `==`
    // and `!=`; the comparison is the one Rust makes of the same two strings.
    let names = ["same", "other", "named", "held", "unlike"];
    let committed = RUN.first_commits("strings.msl", &names);
    let wanted = [u8::from("a" == "a"), u8::from("a" == "b"), u8::from("ab" == "ab"), u8::from("held" == "held"), u8::from("x" != "y")];
    for (k, label) in names.iter().enumerate() {
        assert_eq!(committed[k], CarrierBytes::byte(wanted[k]), "{label} is the comparison Rust makes");
    }
}

#[test]
fn the_reporting_functions_emit_the_same_records() {
    // VS-07 AC 2 (§22.6, §19): `log`, `require`, `cover` and `target` take a `str` and write the records the
    // standard library gave them: the text fields stay on the site, the values are the call's.
    let records = RUN.records_of("reports.msl", "ReportBench");
    let first = |stream: &str| records.iter().filter(|r| r.stream == stream).map(|r| r.fields.clone()).collect::<Vec<_>>();
    let text = |value: &str| ApiRecordField::Text(value.to_string());
    let field = |name: &str, value: ApiRecordField| (name.to_string(), value);
    assert_eq!(first("log")[0], vec![field("severity", ApiRecordField::Variant("Warning".to_string())), field("msg", text("hello"))], "log: Severity::Warning is read by its name (CV-22)");
    let checks = first("checks");
    assert_eq!(checks[0], vec![field("kind", text("require")), field("name", text("held")), field("pass", ApiRecordField::Bool(true))]);
    assert_eq!(checks[1], vec![field("kind", text("cover")), field("name", text("seen")), field("pass", ApiRecordField::Bool(true))]);
    assert_eq!(checks[2], vec![field("kind", text("target")), field("name", text("margin")), field("margin", ApiRecordField::Real(0.25))]);
}


/// The rows of `surveyed.msl`: each surveyed method of H.1 and H.2 (and `Zero`, `IntoIterator` behind `sum` and `zip`) with the value its
/// Rust original gives, written here from Rust, never read back from the model.
struct SurveyedRows;

impl SurveyedRows {
    /// Every row in the order of `surveyed.msl`; an unsigned or signed result is converted as the model converts it.
    fn all() -> Vec<(&'static str, f64)> {
        let rule_fourteen = -2.569716131047673e16;
        vec![
            ("u_abs_diff", f64::from(200u8.abs_diff(77u8))),
            ("u_wadd", f64::from(200u8.wrapping_add(77u8))),
            ("u_wsub", f64::from(77u8.wrapping_sub(200u8))),
            ("u_wmul", f64::from(200u8.wrapping_mul(77u8))),
            ("u_lz", f64::from(5u8.leading_zeros())),
            ("u_tz", f64::from(40u8.trailing_zeros())),
            ("u_ones", f64::from(181u8.count_ones())),
            ("u_rotl", f64::from(129u8.rotate_left(3))),
            ("u_rotr", f64::from(129u8.rotate_right(3))),
            ("u_div", f64::from(200u8.div_euclid(7u8))),
            ("i_abs_diff", f64::from((-100i8).abs_diff(100i8))),
            ("i_wadd", f64::from(100i8.wrapping_add(100i8))),
            ("i_wsub", f64::from((-100i8).wrapping_sub(100i8))),
            ("i_wmul", f64::from((-100i8).wrapping_mul(3i8))),
            ("i_lz", f64::from(5i8.leading_zeros())),
            ("i_tz", f64::from((-8i8).trailing_zeros())),
            ("i_ones", f64::from((-1i8).count_ones())),
            ("i_rotl", f64::from((-127i8).rotate_left(3))),
            ("i_rotr", f64::from((-127i8).rotate_right(3))),
            ("i_div_neg", f64::from((-7i8).div_euclid(2i8))),
            ("i_div_negd", f64::from((-7i8).div_euclid(-2i8))),
            ("f_copysign", 2.5f64.copysign(-1.0)),
            ("f_mul_add", 2.0f64.mul_add(3.0, 0.1)),
            ("f_degrees", 1.0f64.to_degrees()),
            ("f_radians", 90.0f64.to_radians()),
            ("f_cbrt", (-27.0f64).cbrt() + 10.0f64.cbrt()),
            ("f_exp_m1", 1.0e-5f64.exp_m1()),
            ("f_ln_1p", 1.0e-5f64.ln_1p()),
            ("f_div_agree", (-7.5f64).div_euclid(2.0)),
            // H.2 rule 14: the exact floor quotient (ceiling for a negative divisor) rounded once; Rust's method truncates the rounded quotient
            ("f_div_rule14", rule_fourteen),
            ("f_div_zero", 7.0),
            ("sum_zero", 0.0),
            ("sum_array", 1.5 + 2.5 + 4.0),
            ("zip_range", f64::from(3u8 * 0 + 1 * 1 + 4 * 2)),
        ]
    }
}

#[test]
fn every_surveyed_method_equals_its_rust_original() {
    // H.1 and H.2: each surveyed method gives the value of its Rust original, in a reaction (bit for bit), in an analog block and
    // in a param value (after the solve), except the float `div_euclid`, which is rule 14 and not Rust's method: the row `x = 3.924921247727865e16`,
    // `d = -1.5273754171935228` tells the two apart, and a zero divisor gives NaN.
    let native = 3.924921247727865e16f64.div_euclid(-1.5273754171935228);
    let rows = SurveyedRows::all();
    let rule_fourteen = rows.iter().find(|row| row.0 == "f_div_rule14").expect("the row").1;
    assert_ne!(native, rule_fourteen, "the row tells Rust's method from rule 14");
    let names: Vec<&str> = rows.iter().map(|row| row.0).collect();
    let committed = RUN.first_commits("surveyed.msl", &names);
    for (k, (name, value)) in rows.iter().enumerate() {
        assert_eq!(committed[k], CarrierBytes::real(1000.0 + value), "{name} in a reaction");
    }
    let nodes: Vec<String> = (0..rows.len()).map(|k| format!("a{k}")).collect();
    let node_names: Vec<&str> = nodes.iter().map(String::as_str).collect();
    for (bench, place) in [("AnalogBench", "an analog block"), ("ParamBench", "a param value")] {
        let solved = RUN.operating_point("surveyed.msl", bench, &node_names);
        for (k, (name, value)) in rows.iter().enumerate() {
            let want = 1000.0 + value;
            assert!((solved[k] - want).abs() <= SOLVE * want.abs().max(1.0), "{name} in {place}: {want:?}, the operating point has {:?}", solved[k]);
        }
    }
}

#[test]
fn the_arguments_of_a_call_run_in_the_order_written() {
    // §3.2.17. `n` starts at 1: `a` makes it 2 and gives 1, `c` adds one (3), `b` triples it (9), so `a` 1, `b` 9 and `c` 3
    // (run in the order of the parameters, `b` would be 6 and `c` 7). With two arguments, `c` then `b` give 2 and 6 (the other
    // way 4 and 3). The inlined call gives 7 and leaves its local at 6 (else 4), written `600 + 7`; the statement call and the
    // variadic call, whose `o` is named after the field `x`, leave theirs at 6 (else 4).
    let names = ["called", "inlined", "method", "statement", "variadic", "constant"];
    let wanted = [10903.0, 607.0, 602.0, 6.0, 6.0, 10903.0].map(CarrierBytes::real);
    RUN.assert_commits("argument_order.msl", &names, &wanted);
}

#[test]
fn a_call_runs_each_of_its_operands_once_however_its_value_is_read() {
    // §1.5.18: each operand adds one to a local of its own, so the tens digit is the number of times it ran, 1; the units digit
    // is what the form read: 1, and 2 for the value `map` adds one to.
    let names = ["bound", "asked", "unwrapped", "matched", "tested", "nested", "method", "mapped", "either", "parts"];
    let wanted = [11, 11, 11, 11, 11, 11, 11, 12, 11, 11].map(CarrierBytes::byte);
    RUN.assert_commits("operands_once.msl", &names, &wanted);
}

#[test]
fn a_method_on_a_real_made_of_literals_builds_and_gives_its_value() {
    // the ceilings of 1.5, 2.25, 2.5 (`n` never is 200), 6.25 and 6.25
    let names = ["divided", "local", "chosen", "element", "part"];
    let wanted = [2.0, 3.0, 3.0, 7.0, 7.0].map(CarrierBytes::real);
    RUN.assert_commits("untyped_reals.msl", &names, &wanted);
}
