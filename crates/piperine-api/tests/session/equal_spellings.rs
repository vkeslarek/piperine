//! One construct written two ways gives one result: a contribution in a block that is an operand beside the same one written as a
//! statement, a flow read in a function or behind a trait beside the plain read, a param given through a `Lift` impl, the group of a `noise` given
//! through a `const`, a parenthesized analysis kind, a const parameter whose type is written `UInt<8>`, and a panic of a `const`
//! beside the same one of a reaction. Every value has a closed form.

use piperine_api::{Failure, Project, RequestOverrides, Session, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// A source of 3 V and a resistor.
const PARTS: &str = "module Source(a: Electrical) {} analog for Source { v(a) +> 3.0; }
module Resistor(a: Electrical, b: Electrical) { r: f64 = 1k; } analog for Resistor { i(a, b) +> v(a, b) / r; }
";

/// The runs of a design whose top is `Top`.
struct SpelledDesign;

impl SpelledDesign {
    /// The value of `print` at the operating point of `design`, `PARTS` beside it; the refusal of its opening or of its run.
    fn read(design: &str, print: &str) -> Result<f64, Failure> {
        let directory = tempfile::tempdir().expect("a directory");
        let file = directory.path().join("bench.msl");
        std::fs::write(&file, format!("{PARTS}{design}")).expect("write the design");
        let project = Project::file(&file)?;
        let overrides = RequestOverrides { analysis: Some("op".into()), top: Some("Top".into()), print: vec![print.into()], ..RequestOverrides::default() };
        let mut session = Session::open(&project, &project.request(None, &overrides)?, &CompileCache::shared().settings())?;
        match session.run(&mut Ignore)?.rows[0][1] {
            TableCell::Real(value) => Ok(value),
            TableCell::Integer(value) => Ok(value as f64),
            ref other => panic!("a number, found {other:?}"),
        }
    }

    /// Asserts that `print` is `expected` at the operating point of `design`.
    fn assert_value(design: &str, print: &str, expected: f64) {
        let value = SpelledDesign::read(design, print).unwrap_or_else(|failure| panic!("{design}\n{failure}"));
        assert!((value - expected).abs() <= 1e-9 * expected.abs(), "`{print}` is {value}, not {expected}:\n{design}");
    }

    /// The message the opening or the run of `design` ends in.
    fn failure(design: &str) -> String {
        match SpelledDesign::read(design, "q") {
            Err(failure) => format!("{failure:#}"),
            Ok(value) => panic!("a failure, found {value}:\n{design}"),
        }
    }
}

#[test]
fn a_contribution_in_an_operand_is_the_one_written_as_a_statement() {
    // `s = p²` is contributed to in a block that is an operand, and the parent takes a derivative of a `let` over it: 2 · 2 p
    for contribution in ["v(s) +> v(p) * v(p);", "let k = 1.0 + { v(s) +> v(p) * v(p); 0.0 };", "let k = (1.0).max({ v(s) +> v(p) * v(p); 0.0 });"] {
        let design = format!(
            "module Child(p: Electrical) {{ signal s: VSignal; }} analog for Child {{ {contribution} let d = v(s) * 2.0; }}
module Top() {{ signal p: Electrical; signal o: Electrical; let c = Source(p); let x = Child(p); }}
analog for Top {{ v(o) +> ddx(x.analog.d, v(p)); }}"
        );
        SpelledDesign::assert_value(&design, "o", 12.0);
    }
    // a parent that reads the `let` the contribution stands in reads its value, and the child alone contributes
    let read = "module Child(p: Electrical) {} analog for Child { let k = 1.0 + { v(p) +> 2.0; 4.0 }; }
module Top() { signal p: Electrical; signal o: Electrical; let x = Child(p); } analog for Top { v(o) +> x.analog.k + v(p); }";
    SpelledDesign::assert_value(read, "o", 7.0);
    // under a loop, each turn contributes its own flow: 0 + 1 + 2 mA out of 1 kOhm
    for contribution in ["i(a) +> -1m * (k as f64);", "let z = 1.0 + { i(a) +> -1m * (k as f64); 0.0 };"] {
        let design = format!("module Top() {{ signal a: Electrical; let r = Resistor(a, gnd); }} analog for Top {{ for k in 0..3 {{ {contribution} }} }}");
        SpelledDesign::assert_value(&design, "a", 3.0);
    }
}

#[test]
fn a_flow_read_behind_a_trait_is_the_plain_read() {
    let items = "struct S {}
trait Amps { fn amps(self, a: Electrical, b: Electrical) -> f64; }
impl Amps for S { fn amps(self, a: Electrical, b: Electrical) -> f64 { i(a, b) } }
fn via<T: Amps>(t: T, a: Electrical, b: Electrical) -> f64 { t.amps(a, b) }";
    // the parent reads the `let` of the child: 3 V over 1 kOhm
    for read in ["i(p, gnd)", "s.amps(p, gnd)", "via(s, p, gnd)", "Amps::amps(s, p, gnd)"] {
        for body in [format!("let d = {read}; i(p, gnd) +> v(p, gnd) / 1k;"), format!("i(p, gnd) +> v(p, gnd) / 1k; let d = {read};")] {
            let design = format!(
                "{items}
module Load(p: Electrical) {{}} analog for Load {{ let s = S {{}}; {body} }}
module Top() {{ signal a: Electrical; signal o: Electrical; let c = Source(a); let l = Load(a); }}
analog for Top {{ v(o) +> l.analog.d * 1k; }}"
            );
            SpelledDesign::assert_value(&design, "o", 3.0);
        }
    }
}

#[test]
fn a_function_reads_the_flow_of_the_branch_it_is_given() {
    // the module itself reads the flow it contributes: through a function that computes with it, a method and a closure, before the
    // contribution and after it, and named the other way round
    let items = "struct S {} impl S { fn own(self, a: Electrical, b: Electrical) -> f64 { 2.0 * i(a, b) } }
fn twice(a: Electrical, b: Electrical) -> f64 { 2.0 * i(a, b) }
fn deep(a: Electrical, b: Electrical) -> f64 { twice(b, a) }";
    for (read, sign) in [("2.0 * i(p, gnd)", 1.0), ("twice(p, gnd)", 1.0), ("s.own(p, gnd)", 1.0), ("deep(p, gnd)", -1.0), ("(|a: Electrical| 2.0 * i(a, gnd))(p)", 1.0)] {
        for body in [format!("i(p, gnd) +> v(p, gnd) / 1k; v(o) +> 1k * {read}; i(p, gnd) +> 1m;"), format!("v(o) +> 1k * {read}; i(p, gnd) +> v(p, gnd) / 1k + 1m;")] {
            let design = format!(
                "{items}
module Load(p: Electrical, o: Electrical) {{}} analog for Load {{ let s = S {{}}; {body} }}
module Top() {{ signal a: Electrical; signal o: Electrical; let c = Source(a); let l = Load(a, o); }}"
            );
            // 2 · (3 mA + 1 mA) · 1 kOhm
            SpelledDesign::assert_value(&design, "o", sign * 8.0);
        }
    }
}

#[test]
fn a_call_through_a_bound_runs_the_impl_its_arguments_name() {
    // the `impl` for `[u8; N]` answers, and it reads no time: the call is a constant, as it is with a header that names no parameter
    for (header, argument) in [("impl<const N: usize> Get<[u8; N]> for S { fn get(self, x: [u8; N]) -> f64 { N as f64 } }", "[1u8, 2u8]"), ("impl Get<bool> for S { fn get(self, x: bool) -> f64 { 2.0 } }", "true")] {
        let design = format!(
            "struct S {{}}
trait Get<T> {{ fn get(self, x: T) -> f64; }}
impl Get<u8> for S {{ fn get(self, x: u8) -> f64 {{ now() }} }}
{header}
fn through<T, A: Get<T>>(a: A, x: T) -> f64 {{ a.get(x) }}
const C: f64 = through(S {{}}, {argument});
module Top(out q: Bit<f64>) {{ q = C; }}"
        );
        SpelledDesign::assert_value(&design, "q", 2.0);
    }
}

#[test]
fn a_param_takes_its_value_through_the_lift_of_a_model() {
    // `r: 2e3` is `VR::lift(2e3)`, written out or not, at a placement, in a template and as a default
    let items = "struct VR { ohms: f64 } impl Lift<f64> for VR { fn lift(x: f64) -> VR { VR { ohms: x } } }
module Lifted(a: Electrical, b: Electrical) { r: VR = VR { ohms: 1e3 }; } analog for Lifted { i(a, b) +> v(a, b) / r.ohms; }
module Defaulted(a: Electrical, b: Electrical) { r: VR = 2e3; } analog for Defaulted { i(a, b) +> v(a, b) / r.ohms; }";
    for placed in ["let r = Lifted(a, gnd) { r: VR { ohms: 2e3 } };", "let r = Lifted(a, gnd) { r: 2e3 };", "let t = Lifted { r: 2e3 }; let r = t(a, gnd);", "let r = Defaulted(a, gnd);"] {
        let design = format!("{items}\nmodule Top() {{ signal a: Electrical; {placed} }} analog for Top {{ i(a) +> -1m; }}");
        SpelledDesign::assert_value(&design, "a", 2.0);
    }
}

#[test]
fn the_group_of_a_noise_is_read_whatever_its_form() {
    // the design is compiled and solved: a group no form of the evaluator reads is an internal error at its opening
    let items = "const GROUP: Option<str> = Some(\"thermal\"); const NAME: str = \"thermal\"; const NONE: Option<str> = None;";
    for group in ["\"thermal\"", "Some(\"thermal\")", "GROUP", "NAME", "Some(NAME)", "NONE", "None", "if true { GROUP } else { None }", "label", "Some(label)"] {
        let design = format!(
            "{items}
module Noisy(a: Electrical, b: Electrical) {{ label: str = \"flicker\"; }} analog for Noisy {{ i(a, b) +> v(a, b) / 1k + noise(4.0e-24, {group}); }}
module Top() {{ signal a: Electrical; signal b: Electrical; let s = Source(a); let r1 = Noisy(a, b); let r2 = Noisy(b, gnd); }}"
        );
        SpelledDesign::assert_value(&design, "b", 1.5);
    }
}

#[test]
fn a_parenthesized_analysis_kind_is_the_kind() {
    for kind in ["Analysis::Transient", "(Analysis::Transient)", "((Analysis::Transient))"] {
        let design = format!("module Top() {{ signal a: Electrical; }} analog for Top {{ v(a) +> if analysis({kind}) {{ 1.0 }} else {{ 2.0 }}; }}");
        SpelledDesign::assert_value(&design, "a", 2.0);
    }
}

#[test]
fn a_const_parameter_of_a_width_written_as_an_argument_is_the_one_of_its_name() {
    let design = |ty: &str, value: &str| format!("const BYTE: usize = 8; fn pick<const K: {ty}>() -> i32 {{ K as i32 }} module Top(out q: Bit<i32>) {{ q = pick::<{value}>(); }}");
    for ty in ["u8", "UInt<8>", "UInt<{ 8 }>", "UInt<BYTE>"] {
        SpelledDesign::assert_value(&design(ty, "200"), "q", 200.0);
        // a value the type does not hold is refused in each spelling
        assert!(SpelledDesign::failure(&design(ty, "300")).contains("E0180"), "{ty}");
    }
    SpelledDesign::assert_value(&design("Int<8>", "-100"), "q", -100.0);
    assert!(SpelledDesign::failure(&design("Int<8>", "200")).contains("E0180"));
    assert!(SpelledDesign::failure(&design("Float<64>", "2")).contains("E0187"));
}

#[test]
fn a_panic_of_a_const_says_what_the_same_one_of_the_run_says() {
    for (ty, value, text) in [
        ("u8", "NO.unwrap()", "called `Option::unwrap()` on a `None` value"),
        ("u8", "4u8.clamp(LOW, 3)", "`clamp` with a lower bound 5 above the upper bound 3"),
        ("UInt<70>", "4u70.clamp(WIDE, 3)", "`clamp` with a lower bound 5 above the upper bound 3"),
        ("f64", "(4.0).clamp(REAL, 3.0)", "`clamp` with a lower bound 5.0 above the upper bound 3.0, or a NaN bound"),
        ("f16", "HALF.clamp(HALF, 3.0)", "`clamp` with a lower bound 5.0 above the upper bound 3.0, or a NaN bound"),
        ("f128", "QUAD.clamp(QUAD, 3.0)", "`clamp` with a lower bound 0x40014000000000000000000000000000 above the upper bound 0x40008000000000000000000000000000, or a NaN bound"),
    ] {
        let items = "const NO: Option<u8> = None; const LOW: u8 = 5; const WIDE: UInt<70> = 5; const REAL: f64 = 5.0; const HALF: f16 = 5.0; const QUAD: f128 = 5.0;";
        let of_a_const = SpelledDesign::failure(&format!("{items} const C: {ty} = {value}; module Top(out q: Bit<{ty}>) {{ q = C; }}"));
        assert!(of_a_const.contains("E0104") && of_a_const.contains(text), "{of_a_const}");
        // the same expression over signals, which only the run has
        let of_the_run = value.replace("NO", "no").replace("LOW", "low").replace("WIDE", "wide").replace("REAL", "real").replace("HALF", "half").replace("QUAD", "quad");
        let of_the_run = SpelledDesign::failure(&format!(
            "{items} module Top(out q: Bit<{ty}>) {{ signal no: Bit<Option<u8>> = NO; signal low: Bit<u8> = LOW; signal wide: Bit<UInt<70>> = WIDE; signal real: Bit<f64> = REAL; signal half: Bit<f16> = HALF; signal quad: Bit<f128> = QUAD; q = {of_the_run}; }}"
        ));
        assert!(of_the_run.contains(text), "{of_the_run}");
    }
}
