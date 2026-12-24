//! The derivative through a float of another width than `f64` (§14.2.3): a conversion between floats has the derivative of its operand,
//! rounded to the target, and the arithmetic of a width has the tangent of the same operation in that width. Each value is read at the
//! operating point as a `ddx`, which the elaborated code computes, and as the gain of an AC run, which the dual numbers of the device
//! give; both are held to the derivative worked out by hand, to the resolution of the width.

use std::fmt::Write;

use piperine_api::{Project, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// The runs of designs that compute in another width.
struct FloatWidths;

impl FloatWidths {
    /// The voltage of the node every expression reads.
    const AT: f64 = 0.5;

    /// The functions over an `f32` in each form that holds one.
    const ITEMS: &'static str = "struct Held { n: f32, k: u8 }
fn square(y: f32) -> f32 { y * y + y }
fn field(h: Held) -> f32 { h.n * h.n }
fn chosen(o: Option<f32>) -> f32 { match o { Some(y) => y * y * y, None => 0.0 } }
fn parts(y: f32) -> f32 { let a = [y, y * y]; let t = (a[1], 1u8); t.0 + a[0] }
fn power(y: f16) -> f16 { let p = y; for i in 0..3 { p = p * y; } p }
fn once(f: fn(f32) -> f32, y: f32) -> f32 { f(y) }
";

    /// The table of `analysis` of `source`, the nodes `print`.
    fn table(source: &str, analysis: &str, print: Vec<String>) -> Table {
        let directory = tempfile::tempdir().expect("a directory");
        let file = directory.path().join("float_widths.msl");
        std::fs::write(&file, source).expect("the design is written");
        let project = Project::file(&file).unwrap_or_else(|failure| panic!("{source}: {failure}"));
        let frequency = (analysis == "ac").then_some(10.0);
        let overrides = RequestOverrides { analysis: Some(analysis.into()), top: Some("Top".into()), print, from: frequency, to: frequency, per_decade: frequency.map(|_| 1), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|failure| panic!("{source}: {failure}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|failure| panic!("{source}: {failure}"));
        session.run(&mut Ignore).unwrap_or_else(|failure| panic!("{source}: {failure}"))
    }

    /// The real in `cell`.
    fn real(cell: &TableCell) -> f64 {
        match cell {
            TableCell::Real(value) => *value,
            other => panic!("no real: {other:?}"),
        }
    }

    /// Checks the derivative of each expression of `cases` against `v(x)` at 0.5 V: its `ddx` and its small-signal gain, each within
    /// `tolerance` of the value beside it.
    fn slopes(tolerance: f64, cases: &[(String, f64)]) {
        let (mut nodes, mut terms) = (String::new(), String::new());
        for (at, (expression, _)) in cases.iter().enumerate() {
            write!(nodes, "signal o{at}: Electrical; signal d{at}: Electrical; ").expect("a string");
            writeln!(terms, "v(o{at}) +> {expression}; v(d{at}) +> ddx({expression}, v(x));").expect("a string");
        }
        let source = format!("{}module Top() {{ signal x: Electrical; {nodes} }}\nanalog for Top {{ v(x) +> {:?} + ac_stim(1.0, 0.0);\n{terms} }}\n", Self::ITEMS, Self::AT);
        let names = |letter: &str| (0..cases.len()).map(|at| format!("{letter}{at}")).collect::<Vec<_>>();
        let (point, gains) = (Self::table(&source, "op", names("d")), Self::table(&source, "ac", names("o")));
        for (at, (expression, expected)) in cases.iter().enumerate() {
            let bound = tolerance * expected.abs().max(1.0);
            let slope = Self::real(&point.rows[at][1]);
            assert!((slope - expected).abs() <= bound, "ddx of {expression}: {slope}, by hand {expected}");
            let gain = Self::real(&gains.rows[0][1 + 2 * at]);
            assert!((gain - expected.abs()).abs() <= bound, "gain of {expression}: {gain}, by hand {expected}");
        }
    }
}

#[test]
fn a_function_of_each_width_has_its_derivative() {
    // each at 0.75; beside it, its derivative in closed form. The solve starts at 0 V, where the argument is 0.25: `ln` and `asin`
    // have a slope at both
    let x = FloatWidths::AT + 0.25;
    let root = (1.0 - x * x).sqrt();
    let functions: [(&str, f64); 25] = [
        ("exp()", x.exp()),
        ("ln()", 1.0 / x),
        ("sqrt()", 0.5 / x.sqrt()),
        ("abs()", 1.0),
        ("sin()", x.cos()),
        ("cos()", -x.sin()),
        ("tan()", 1.0 + x.tan().powi(2)),
        ("asin()", 1.0 / root),
        ("acos()", -1.0 / root),
        ("atan()", 1.0 / (1.0 + x * x)),
        ("sinh()", x.cosh()),
        ("cosh()", x.sinh()),
        ("tanh()", 1.0 - x.tanh().powi(2)),
        ("log10()", 1.0 / (x * std::f64::consts::LN_10)),
        ("log2()", 1.0 / (x * std::f64::consts::LN_2)),
        ("fract()", 1.0),
        ("floor()", 0.0),
        ("signum()", 0.0),
        ("to_degrees()", 180.0 / std::f64::consts::PI),
        ("to_radians()", std::f64::consts::PI / 180.0),
        ("cbrt()", 1.0 / (3.0 * x.cbrt().powi(2))),
        ("exp_m1()", x.exp()),
        ("ln_1p()", 1.0 / (1.0 + x)),
        ("powi(3)", 3.0 * x * x),
        ("clamp(0.125, 0.875)", 1.0),
    ];
    // f16 resolves 1 to 2^-10 and its two or three operations each lose half of it; f128 is held to the solver's own f64
    for (width, tolerance) in [("f32", 1e-6), ("f16", 8e-3), ("f128", 1e-12)] {
        let mut cases: Vec<(String, f64)> = functions.iter().map(|(function, slope)| (format!("(((v(x) + 0.25) as {width}).{function}) as f64"), *slope)).collect();
        let y = format!("((v(x) + 0.25) as {width})");
        cases.extend([
            (format!("{y} as f64"), 1.0),
            (format!("({y} * {y}) as f64"), 2.0 * x),
            (format!("({y} / ({y} + {y} * {y})) as f64"), -1.0 / (1.0 + x).powi(2)),
            (format!("(-{y}) as f64"), -1.0),
            (format!("{y}.powf({y}) as f64"), x.powf(x) * (x.ln() + 1.0)),
            (format!("{y}.hypot({y}) as f64"), std::f64::consts::SQRT_2),
            (format!("{y}.atan2({y} * {y}) as f64"), -1.0 / (1.0 + x * x)),
            (format!("{y}.max({y} * {y}) as f64"), 1.0),
            (format!("{y}.min({y} * {y}) as f64"), 2.0 * x),
            (format!("{y}.mul_add({y}, {y}) as f64"), 2.0 * x + 1.0),
            // an integer between the two is a step
            (format!("({y} * 3.0) as i32 as f64"), 0.0),
        ]);
        FloatWidths::slopes(tolerance, &cases);
    }
}

#[test]
fn an_f32_in_every_form_that_holds_one_carries_its_derivative() {
    let y = "(v(x) as f32)";
    FloatWidths::slopes(
        4e-3,
        &[
            (format!("square({y}) as f64"), 2.0),
            (format!("field(Held {{ n: {y}, k: 1 }}) as f64"), 1.0),
            (format!("chosen(Some({y})) as f64"), 0.75),
            (format!("parts({y}) as f64"), 2.0),
            (format!("once(square, {y}) as f64"), 2.0),
            (format!("once(|z: f32| z * z, {y}) as f64"), 1.0),
            (format!("(if v(x) > 0.0 {{ {y} * {y} }} else {{ {y} }}) as f64"), 1.0),
            // f64 to f32 to f16 and back
            (format!("power({y} as f16) as f64"), 0.5),
        ],
    );
}

#[test]
fn a_param_and_a_carrier_of_f32_multiply_a_moving_value() {
    // (v · k · h.n · g + k)' = 1.5 · 2 · 3
    let source = format!(
        "{}module Stage(o: Electrical, x: Electrical) {{ k: f32 = 1.5; h: Held = Held {{ n: 2.0, k: 1 }}; signal g: Bit<f32> = 3.0; }}
analog for Stage {{ v(o) +> ((v(x) as f32) * k * h.n * g + k) as f64; }}
module Top() {{ signal x: Electrical; signal o: Electrical; let s = Stage(o, x); }}
analog for Top {{ v(x) +> 0.5 + ac_stim(1.0, 0.0); }}
",
        FloatWidths::ITEMS
    );
    let gain = FloatWidths::real(&FloatWidths::table(&source, "ac", vec!["o".into()]).rows[0][1]);
    assert!((gain - 9.0).abs() < 1e-6, "{gain}");
}

#[test]
fn newton_solves_a_device_that_computes_in_f32() {
    // i = 2·f32(v) - 1 is 0 at 0.5, and y + y² = 0.75 there too: with no derivative the matrix is singular (`E0507`)
    for current in ["2.0 * ((v(a) as f32) as f64) - 1.0", "(square(v(a) as f32) as f64) - 0.75"] {
        let source = format!("{}module Top() {{ signal a: Electrical; }}\nanalog for Top {{ i(a) +> {current}; }}\n", FloatWidths::ITEMS);
        let found = FloatWidths::real(&FloatWidths::table(&source, "op", vec!["a".into()]).rows[0][1]);
        assert!((found - 0.5).abs() < 1e-6, "{current}: {found}");
    }
}
