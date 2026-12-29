//! The number widths in the transpiler (item 1):
//! the runtime every design gets (`Runtime::files`), and the generated code of `f32`, `f16`,
//! `f128` and integers wider than 64 bits compiled by `rustc` and run. The oracle for a result is
//! Rust's own `f32` arithmetic evaluated in the test and `piperine-numbers` called in the test.

use piperine_ir_fixtures::digital;
use piperine_ir_fixtures::single_body;

use std::ops::{Add, BitAnd, BitOr, BitXor, Div, Mul, Neg, Not, Rem, Shl, Shr, Sub};
use std::process::Command;

use single_body::Alone;
use digital::DigitalExpressionBuilder;
use piperine_ir::{BinaryOp, Expression, ExpressionId, BuildFunctionSpec, Ir, IrBuilder, Local, ValueMethod, IrOrigin, UnaryOp, ValueType, WideData};
use piperine_transpile::print::ExpressionPrinter;
use piperine_transpile::runtime::integer::{Integer, UnsignedInteger};
use piperine_transpile::runtime::numbers::half::Float16;
use piperine_transpile::runtime::numbers::quad::Float128;
use piperine_transpile::runtime::numbers::wide::{WideInteger, WideUnsignedInteger};
use piperine_transpile::runtime::widths::{Convert, FloatRepr};
use piperine_transpile::runtime::{NUMBER_FILES, Runtime};
use piperine_transpile::Rustc;

/// The paths of the files a runtime is made of.
struct EmbeddedPaths;

impl EmbeddedPaths {
    /// The paths of runtime files.
    fn paths(files: Vec<(&'static str, &'static str)>) -> Vec<&'static str> {
        files.into_iter().map(|(path, _)| path).collect()
    }
}

#[test]
fn every_design_gets_the_whole_runtime() {
    // the round 4 ruling (R4-2): one rule, the whole runtime for every design, so no printed form names a part the design was not
    // given; the root first, then the files of `runtime` (the rows of a shape among them), `runtime/numbers.rs`, every library file, `runtime/widths.rs`,
    // `runtime/float_width.rs` (a float of another width with its tangent) and `runtime/fused.rs`, and a root that re-exports the types the printer spells (`IndexPosition`, the saturated read of a wide
    // index, since T716)
    let files = Runtime::files();
    let paths = EmbeddedPaths::paths(files.clone());
    assert_eq!(
        paths[..10],
        ["runtime.rs", "runtime/real.rs", "runtime/integer.rs", "runtime/pin.rs", "runtime/control.rs", "runtime/commits.rs", "runtime/array.rs", "runtime/table.rs", "runtime/prepared.rs", "runtime/shape_table.rs"],
        "the root, then the files of `runtime`"
    );
    assert_eq!(paths.len(), 10 + 1 + NUMBER_FILES.len() + 3, "{paths:?}");
    assert!(paths.contains(&"runtime/numbers.rs") && paths.contains(&"runtime/widths.rs") && paths.contains(&"runtime/float_width.rs") && paths.contains(&"runtime/fused.rs"), "{paths:?}");
    for (path, text) in NUMBER_FILES {
        assert!(files.iter().any(|(file, body)| *file == path && *body == text), "{path} is embedded verbatim");
    }
    let root = files[0].1;
    for spelled in ["pub use control::{ControlDepth, ControlIndex, Panic, Trips};", "pub use integer::{Integer, UnsignedInteger};", "pub use numbers::half::Float16;", "pub use numbers::quad::Float128;", "pub use numbers::wide::{WideInteger, WideUnsignedInteger};", "pub use widths::{Convert, FloatRepr, IndexPosition, IntegerRepr};", "pub mod fused;"] {
        assert!(root.contains(spelled), "the root re-exports `{spelled}`:\n{root}");
    }
    // the library's own files are what the leaf crate holds on disk: verbatim, not a copy that can drift
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../piperine-numbers/src");
    for (path, text) in NUMBER_FILES {
        let name = path.trim_start_matches("runtime/numbers/");
        assert_eq!(std::fs::read_to_string(directory.join(name)).expect("a library file"), text, "{name}");
    }
}

// ---- T116: the printed code, compiled by rustc and run ------------------------------------------------------------

/// The root of the probe's runtime: the files that need no ABI crate, and the numeric library.
const PROBE_ROOT: &str = "\
pub mod control;
pub mod float_width;
pub mod integer;
pub mod pin;
pub mod real;
pub mod numbers;
pub mod widths;

#[allow(unused_imports)]
pub use control::{ControlDepth, ControlIndex, Panic, Trips};
#[allow(unused_imports)]
pub use pin::{Carried, LevelWords};
#[allow(unused_imports)]
pub use integer::{Integer, UnsignedInteger};
#[allow(unused_imports)]
pub use real::{RealDual, RuntimeReal};
#[allow(unused_imports)]
pub use float_width::{FloatFunction, FloatOperation, PlainFloat, WidthDual, WidthReal};
#[allow(unused_imports)]
pub use numbers::half::Float16;
#[allow(unused_imports)]
pub use numbers::quad::Float128;
#[allow(unused_imports)]
pub use numbers::wide::{WideInteger, WideUnsignedInteger};
#[allow(unused_imports)]
pub use widths::{Convert, FloatRepr, IntegerRepr};
";

/// A program built from printed functions and a `main`, compiled by `rustc` against the numeric runtime.
struct NumberProbe;

impl NumberProbe {
    /// What `main` writes to standard output; a failed build or run is a panic naming the standard error.
    fn run(functions: &[String], main: &str) -> String {
        let dir = tempfile::tempdir().expect("a temp dir");
        let root = dir.path();
        std::fs::create_dir_all(root.join("runtime/numbers")).expect("rt dirs");
        std::fs::write(root.join("runtime.rs"), PROBE_ROOT).expect("runtime.rs");
        for (path, text) in Runtime::files() {
            if !matches!(path, "runtime.rs" | "runtime/commits.rs" | "runtime/array.rs" | "runtime/table.rs" | "runtime/fused.rs") {
                std::fs::write(root.join(path), text).expect("a runtime file");
            }
        }
        let program = format!("mod runtime;\n#[allow(unused_imports)]\nuse runtime::RuntimeReal;\n\n{}\n\n{main}\n", functions.join("\n\n"));
        std::fs::write(root.join("main.rs"), &program).expect("main.rs");
        let compiler = std::env::var_os("PIPERINE_RUSTC").unwrap_or_else(|| "rustc".into());
        let built = Command::new(compiler)
            .args(Rustc::FLAGS)
            .args(["--crate-type", "bin", "--crate-name", "probe", "-A", "warnings"])
            .arg(root.join("main.rs"))
            .arg("-o")
            .arg(root.join("probe"))
            .output()
            .expect("rustc runs");
        assert!(built.status.success(), "rustc failed:\n{}\n--- source ---\n{program}", String::from_utf8_lossy(&built.stderr));
        let ran = Command::new(root.join("probe")).output().expect("the program runs");
        assert!(ran.status.success(), "the program failed: {}", String::from_utf8_lossy(&ran.stderr));
        String::from_utf8_lossy(&ran.stdout).into_owned()
    }
}

/// A float type of the printer and the oracle that computes what its code must compute: Rust's own
/// `f32`, or `piperine-numbers` called directly in the test (each call is the library's own
/// function, so a difference is the printer's).
trait Sample: Copy + FloatRepr + Add<Output = Self> + Sub<Output = Self> + Mul<Output = Self> + Div<Output = Self> + Neg<Output = Self> + PartialOrd {
    /// The width in bits.
    const BITS: u32;
    /// The IR type.
    fn ir_type() -> ValueType;
    /// The Rust spelling of the type in generated code.
    fn spelled() -> &'static str;
    /// The bit pattern.
    fn bits(self) -> u128;
    /// The nearest value to `x`, rounded once.
    fn of(x: f64) -> Self {
        Convert::float_to_float::<f64, Self>(x)
    }
    /// `self.min(other)`.
    fn minimum(self, other: Self) -> Self;
    /// `self.max(other)`.
    fn maximum(self, other: Self) -> Self;
    /// `self.floor()`.
    fn floor(self) -> Self;
    /// `self.sin()`.
    fn sin(self) -> Self;
    /// `self.sqrt()`.
    fn sqrt(self) -> Self;
    /// `self.exp()`.
    fn exp(self) -> Self;
    /// `self.abs()`.
    fn abs(self) -> Self;
    /// `self.powi(n)`.
    fn powi(self, n: i32) -> Self;
    /// `self.atan2(x)`.
    fn atan2(self, x: Self) -> Self;
    /// `self.is_nan()`.
    fn is_nan(self) -> bool;
    /// `self.clamp(lo, hi)`.
    fn clamp(self, lo: Self, hi: Self) -> Self;
    /// The quiet NaN.
    fn nan() -> Self;
}

impl Sample for f32 {
    const BITS: u32 = 32;
    fn ir_type() -> ValueType { ValueType::F32 }
    fn spelled() -> &'static str { "f32" }
    fn bits(self) -> u128 { u128::from(self.to_bits()) }
    fn minimum(self, other: Self) -> Self { self.min(other) }
    fn maximum(self, other: Self) -> Self { self.max(other) }
    fn floor(self) -> Self { f32::floor(self) }
    fn sin(self) -> Self { f32::sin(self) }
    fn sqrt(self) -> Self { f32::sqrt(self) }
    fn exp(self) -> Self { f32::exp(self) }
    fn abs(self) -> Self { f32::abs(self) }
    fn powi(self, n: i32) -> Self { f32::powi(self, n) }
    fn atan2(self, x: Self) -> Self { f32::atan2(self, x) }
    fn is_nan(self) -> bool { f32::is_nan(self) }
    fn clamp(self, lo: Self, hi: Self) -> Self { f32::clamp(self, lo, hi) }
    fn nan() -> Self { f32::NAN }
}

impl Sample for Float16 {
    const BITS: u32 = 16;
    fn ir_type() -> ValueType { ValueType::F16 }
    fn spelled() -> &'static str { "runtime::Float16" }
    fn bits(self) -> u128 { u128::from(self.to_bits()) }
    fn minimum(self, other: Self) -> Self { self.min(other) }
    fn maximum(self, other: Self) -> Self { self.max(other) }
    fn floor(self) -> Self { Float16::floor(self) }
    fn sin(self) -> Self { Float16::sin(self) }
    fn sqrt(self) -> Self { Float16::sqrt(self) }
    fn exp(self) -> Self { Float16::exp(self) }
    fn abs(self) -> Self { Float16::abs(self) }
    fn powi(self, n: i32) -> Self { Float16::powi(self, n) }
    fn atan2(self, x: Self) -> Self { Float16::atan2(self, x) }
    fn is_nan(self) -> bool { Float16::is_nan(self) }
    fn clamp(self, lo: Self, hi: Self) -> Self { Float16::clamp(self, lo, hi) }
    fn nan() -> Self { Float16::NAN }
}

impl Sample for Float128 {
    const BITS: u32 = 128;
    fn ir_type() -> ValueType { ValueType::F128 }
    fn spelled() -> &'static str { "runtime::Float128" }
    fn bits(self) -> u128 { self.to_bits() }
    fn minimum(self, other: Self) -> Self { self.min(other) }
    fn maximum(self, other: Self) -> Self { self.max(other) }
    fn floor(self) -> Self { Float128::floor(self) }
    fn sin(self) -> Self { Float128::sin(self) }
    fn sqrt(self) -> Self { Float128::sqrt(self) }
    fn exp(self) -> Self { Float128::exp(self) }
    fn abs(self) -> Self { Float128::abs(self) }
    fn powi(self, n: i32) -> Self { Float128::powi(self, n) }
    fn atan2(self, x: Self) -> Self { Float128::atan2(self, x) }
    fn is_nan(self) -> bool { Float128::is_nan(self) }
    fn clamp(self, lo: Self, hi: Self) -> Self { Float128::clamp(self, lo, hi) }
    fn nan() -> Self { Float128::NAN }
}

/// An integer type wider than 64 bits, and the oracle of what its printed code computes: the
/// library called directly in the test.
trait WideSample: Copy + Ord + Add<Output = Self> + Sub<Output = Self> + Mul<Output = Self> + Div<Output = Self> + Rem<Output = Self> + BitAnd<Output = Self> + BitOr<Output = Self> + BitXor<Output = Self> + Neg<Output = Self> + Not<Output = Self> + Shl<UnsignedInteger<8>, Output = Self> + Shr<UnsignedInteger<8>, Output = Self> + piperine_transpile::runtime::widths::IntegerRepr {
    /// The IR type.
    fn ir_type() -> ValueType;
    /// The Rust spelling of the type in generated code.
    fn spelled() -> &'static str;
    /// The limbs, low first, of the value `seed` builds (two's complement at the width).
    fn limbs(seed: u64) -> Vec<u64>;
    /// The value of those limbs.
    fn of(limbs: &[u64]) -> Self;
    /// The exact decimal text.
    fn decimal(self) -> String;
    /// `self.pow(e)`.
    fn power(self, exponent: u32) -> Self;
    /// `self.rem_euclid(d)`.
    fn euclid(self, divisor: Self) -> Self;
    /// `self.saturating_add(other)`.
    fn saturated(self, other: Self) -> Self;
    /// `self.add_overflows(other)`.
    fn overflows(self, other: Self) -> bool;
    /// `self.clamp(lo, hi)`.
    fn clamped(self, lo: Self, hi: Self) -> Self;
}

impl WideSample for WideUnsignedInteger<200, 4> {
    fn ir_type() -> ValueType { ValueType::UnsignedInteger(200) }
    fn spelled() -> &'static str { "runtime::WideUnsignedInteger::<200, 4>" }
    fn limbs(seed: u64) -> Vec<u64> { vec![0x1234_5678_9abc_def0 ^ seed, 0xfedc_ba98_7654_3210, 0x0f0f_0f0f_0f0f_0f0f, seed & 0xff] }
    fn of(limbs: &[u64]) -> Self { WideUnsignedInteger::from_limbs(limbs) }
    fn decimal(self) -> String { self.to_decimal_string() }
    fn power(self, exponent: u32) -> Self { self.pow(exponent) }
    fn euclid(self, divisor: Self) -> Self { self.rem_euclid(divisor) }
    fn saturated(self, other: Self) -> Self { self.saturating_add(other) }
    fn overflows(self, other: Self) -> bool { self.add_overflows(other) }
    fn clamped(self, lo: Self, hi: Self) -> Self { self.clamp(lo, hi) }
}

impl WideSample for WideInteger<100, 2> {
    fn ir_type() -> ValueType { ValueType::Integer(100) }
    fn spelled() -> &'static str { "runtime::WideInteger::<100, 2>" }
    fn limbs(seed: u64) -> Vec<u64> { vec![0xdead_beef_0bad_f00d ^ seed, 0x0000_0007_bcde_f012] }
    fn of(limbs: &[u64]) -> Self { WideInteger::from_limbs(limbs) }
    fn decimal(self) -> String { self.to_decimal_string() }
    fn power(self, exponent: u32) -> Self { self.pow(exponent) }
    fn euclid(self, divisor: Self) -> Self { self.rem_euclid(divisor) }
    fn saturated(self, other: Self) -> Self { self.saturating_add(other) }
    fn overflows(self, other: Self) -> bool { self.add_overflows(other) }
    fn clamped(self, lo: Self, hi: Self) -> Self { self.clamp(lo, hi) }
}

impl WideSample for WideUnsignedInteger<65, 2> {
    fn ir_type() -> ValueType { ValueType::UnsignedInteger(65) }
    fn spelled() -> &'static str { "runtime::WideUnsignedInteger::<65, 2>" }
    fn limbs(seed: u64) -> Vec<u64> { vec![0xffff_ffff_ffff_fff0 ^ seed, 1] }
    fn of(limbs: &[u64]) -> Self { WideUnsignedInteger::from_limbs(limbs) }
    fn decimal(self) -> String { self.to_decimal_string() }
    fn power(self, exponent: u32) -> Self { self.pow(exponent) }
    fn euclid(self, divisor: Self) -> Self { self.rem_euclid(divisor) }
    fn saturated(self, other: Self) -> Self { self.saturating_add(other) }
    fn overflows(self, other: Self) -> bool { self.add_overflows(other) }
    fn clamped(self, lo: Self, hi: Self) -> Self { self.clamp(lo, hi) }
}

/// The functions of one design, built by hand, and the lines of the `main` that calls them with the
/// text each call must print.
struct Library {
    builder: IrBuilder,
    main: Vec<String>,
    expected: Vec<String>,
}

impl Library {
    const FILE: &'static str = "number_widths.msl";

    fn new() -> Library {
        Library { builder: IrBuilder::new(), main: Vec::new(), expected: Vec::new() }
    }

    fn origin() -> IrOrigin {
        IrOrigin { file: Self::FILE.into(), line: 1, column: 1 }
    }

    /// `fn name(a: p0, b: p1, ...) -> ret { <build> }`, the body built from the param reads.
    fn function(&mut self, name: &str, params: &[ValueType], ret: ValueType, build: impl FnOnce(&mut DigitalExpressionBuilder, &[ExpressionId]) -> ExpressionId) {
        let locals: Vec<Local> = params.iter().enumerate().map(|(i, ty)| Local { name: format!("p{i}"), value_type: ty.clone(), mutable: false }).collect();
        let mut x = DigitalExpressionBuilder::new(&mut self.builder, Self::FILE, 1, 1);
        let reads: Vec<ExpressionId> = params.iter().enumerate().map(|(i, ty)| x.local(i as u32, ty.clone())).collect();
        let body = build(&mut x, &reads);
        self.builder.function(BuildFunctionSpec { name: name.into(), origin: Self::origin(), params: locals.clone(), return_type: ret, locals, body });
    }

    /// A `main` line printing `call` (whose type is `ret`) as `shown`, and the text it must print.
    fn expect(&mut self, call: &str, ret: &ValueType, expected: String) {
        let shown = match ret {
            ValueType::F32 | ValueType::F16 | ValueType::F128 => format!("({call}).to_bits()"),
            ValueType::F64 => format!("({call}).value().to_bits()"),
            ValueType::Bool => format!("({call})"),
            ValueType::UnsignedInteger(n) | ValueType::Integer(n) if *n > 64 => format!("({call}).to_decimal_string()"),
            _ => format!("({call}).get()"),
        };
        self.main.push(format!("    println!(\"{{}}\", {shown});"));
        self.expected.push(expected);
    }

    /// The printed text of every function, and the `main` that runs the calls.
    fn program(self) -> (Vec<String>, String, Vec<String>) {
        let ir: Ir = Alone::finish(self.builder);
        let texts: Vec<String> = ir.functions().map(|f| ExpressionPrinter::function(&ir, f.id()).unwrap_or_else(|e| panic!("{e}"))).collect();
        let mut main = format!("fn main() {{\n{}\n}}", self.main.join("\n"));
        // a function over a float is generic in the real its derivatives are carried by: called here with none, `f64`
        for name in texts.iter().filter_map(|text| text.split_once("<R: RuntimeReal>")?.0.rsplit("fn ").next()) {
            main = main.replace(&format!("({name}("), &format!("({name}::<f64>("));
        }
        (texts, main, self.expected)
    }

    /// Builds and runs the program, comparing every printed line with the oracle's.
    fn check(self) {
        let (texts, main, expected) = self.program();
        let out = NumberProbe::run(&texts, &main);
        let got: Vec<&str> = out.lines().collect();
        assert_eq!(got.len(), expected.len(), "one line per call:\n{out}\n{main}");
        for (i, (g, e)) in got.iter().zip(&expected).enumerate() {
            assert_eq!(g, e, "call {i}: {}", Self::main_line(&main, i));
        }
    }

    /// The `i`th call line of `main`, for a failure message.
    fn main_line(main: &str, i: usize) -> String {
        main.lines().nth(i + 1).unwrap_or_default().to_string()
    }

    /// The Rust text of the value of `limbs` of the wide type `T`.
    fn wide_text<T: WideSample>(limbs: &[u64]) -> String {
        let list: Vec<String> = limbs.iter().map(|limb| format!("0x{limb:x}_u64")).collect();
        format!("{}::from_limbs(&[{}])", T::spelled(), list.join(", "))
    }

    /// Operators, shifts, comparisons, methods, literals and `as` of one wide integer type.
    fn wide_cases<T: WideSample>(&mut self, prefix: &str) {
        let ty = T::ir_type();
        let (la, lb) = (T::limbs(0x55), T::limbs(0x3));
        let (a, b) = (T::of(&la), T::of(&lb));
        let divisor = T::of(&[0x1_0000_0001, 0]);
        let (at, bt, dt) = (Self::wide_text::<T>(&la), Self::wide_text::<T>(&lb), Self::wide_text::<T>(&[0x1_0000_0001, 0]));
        let operators = [
            ("add", BinaryOp::Add, a + b, bt.clone()),
            ("sub", BinaryOp::Sub, a - b, bt.clone()),
            ("mul", BinaryOp::Mul, a * b, bt.clone()),
            ("div", BinaryOp::Div, a / divisor, dt.clone()),
            ("rem", BinaryOp::Rem, a % divisor, dt.clone()),
            ("and", BinaryOp::BitAnd, a & b, bt.clone()),
            ("or", BinaryOp::BitOr, a | b, bt.clone()),
            ("xor", BinaryOp::BitXor, a ^ b, bt.clone()),
        ];
        for (name, op, want, rhs) in operators {
            let ty_a = ty.clone();
            self.function(&format!("{prefix}_{name}"), &[ty_a.clone(), ty_a.clone()], ty_a.clone(), |x, p| x.bin(op, p[0], p[1], ty_a));
            self.expect(&format!("{prefix}_{name}({at}, {rhs})"), &ty, want.decimal());
        }
        for (name, op, want) in [("lt", BinaryOp::LessThan, a < b), ("ge", BinaryOp::GreaterEqual, a >= b), ("eq", BinaryOp::Eq, a == b), ("ne", BinaryOp::Ne, a != b)] {
            let ty_a = ty.clone();
            self.function(&format!("{prefix}_{name}"), &[ty_a.clone(), ty_a], ValueType::Bool, |x, p| x.bin(op, p[0], p[1], ValueType::Bool));
            self.expect(&format!("{prefix}_{name}({at}, {bt})"), &ValueType::Bool, want.to_string());
        }
        for (name, op, want) in [("neg", UnaryOp::Neg, -a), ("not", UnaryOp::Not, !a)] {
            let ty_a = ty.clone();
            self.function(&format!("{prefix}_{name}"), &[ty_a.clone()], ty_a.clone(), |x, p| x.unary(op, p[0], ty_a));
            self.expect(&format!("{prefix}_{name}({at})"), &ty, want.decimal());
        }
        // shifts: by an `runtime::UnsignedInteger<8>`, and by a wide integer (§1.4.3)
        for (name, op, want) in [("shl", BinaryOp::Shl, a << UnsignedInteger::<8>::new(70)), ("shr", BinaryOp::Shr, a >> UnsignedInteger::<8>::new(70))] {
            let ty_a = ty.clone();
            self.function(&format!("{prefix}_{name}"), &[ty_a.clone(), ValueType::UnsignedInteger(8)], ty_a.clone(), |x, p| x.bin(op, p[0], p[1], ty_a));
            self.expect(&format!("{prefix}_{name}({at}, runtime::UnsignedInteger::<8>::new(70))"), &ty, want.decimal());
            let (ty_a, amount) = (ty.clone(), ValueType::UnsignedInteger(70));
            self.function(&format!("{prefix}_{name}_wide"), &[ty_a.clone(), amount], ty_a.clone(), |x, p| x.bin(op, p[0], p[1], ty_a));
            self.expect(&format!("{prefix}_{name}_wide({at}, runtime::WideUnsignedInteger::<70, 2>::from_u64(70))"), &ty, want.decimal());
        }
        for (name, method, want) in [("min", ValueMethod::Min, a.min(b)), ("max", ValueMethod::Max, a.max(b)), ("rem_euclid", ValueMethod::RemEuclid, a.euclid(divisor)), ("saturating_add", ValueMethod::SaturatingAdd, a.saturated(b))] {
            let ty_a = ty.clone();
            let rhs = if name == "rem_euclid" { &dt } else { &bt };
            self.function(&format!("{prefix}_{name}"), &[ty_a.clone(), ty_a.clone()], ty_a.clone(), |x, p| x.method(method, p[0], vec![p[1]], ty_a));
            self.expect(&format!("{prefix}_{name}({at}, {rhs})"), &ty, want.decimal());
        }
        let ty_a = ty.clone();
        self.function(&format!("{prefix}_add_overflows"), &[ty_a.clone(), ty_a.clone()], ValueType::Bool, |x, p| x.method(ValueMethod::AddOverflows, p[0], vec![p[1]], ValueType::Bool));
        self.expect(&format!("{prefix}_add_overflows({at}, {bt})"), &ValueType::Bool, a.overflows(b).to_string());
        let ty_a = ty.clone();
        self.function(&format!("{prefix}_pow"), &[ty_a.clone(), ValueType::UnsignedInteger(32)], ty_a.clone(), |x, p| x.method(ValueMethod::Pow, p[0], vec![p[1]], ty_a));
        self.expect(&format!("{prefix}_pow({at}, runtime::UnsignedInteger::<32>::new(3))"), &ty, a.power(3).decimal());
        let ty_a = ty.clone();
        self.function(&format!("{prefix}_clamp"), &[ty_a.clone(), ty_a.clone(), ty_a.clone()], ty_a.clone(), |x, p| x.method(ValueMethod::Clamp, p[0], vec![p[1], p[2]], ty_a));
        self.expect(&format!("{prefix}_clamp({at}, {dt}, {bt})"), &ty, if divisor <= b { a.clamped(divisor, b) } else { a.clamped(b, divisor) }.decimal());
        // §1 rule 11: a zero divisor panics naming the operation; the printed `/` raises it
        self.main.push(format!("    println!(\"{{}}\", std::panic::catch_unwind(|| {prefix}_div({at}, {})).err().and_then(|p| p.downcast_ref::<String>().cloned()).is_some_and(|m| m.contains(\"integer division by zero\")));", Self::wide_text::<T>(&[0])));
        self.expected.push("true".to_string());
        // literals: `Expr::Wide` holds the limbs, `Expr::Int` a small value
        let (ty_a, id) = (ty.clone(), self.builder.wide(WideData { limbs: la.clone() }));
        self.function(&format!("{prefix}_literal"), &[], ty_a.clone(), |x, _| {
            let origin = x.origin();
            x.builder.expression(Expression::Wide(id), ty_a, origin)
        });
        self.expect(&format!("{prefix}_literal()"), &ty, a.decimal());
        let ty_a = ty.clone();
        self.function(&format!("{prefix}_small"), &[], ty_a.clone(), |x, _| x.integer(1234, ty_a));
        self.expect(&format!("{prefix}_small()"), &ty, T::of(&[1234, 0, 0, 0]).decimal());
        self.wide_casts::<T>(prefix, &at);
    }

    /// Every `as` of a wide integer type: to and from narrow integers, `bool`, other wide integers and floats.
    fn wide_casts<T: WideSample>(&mut self, prefix: &str, at: &str) {
        let (ty, a) = (T::ir_type(), T::of(&T::limbs(0x55)));
        let to_u8 = (ValueType::UnsignedInteger(8), Convert::integer_to_integer::<T, UnsignedInteger<8>>(a).get().to_string());
        let ty_a = ty.clone();
        self.function(&format!("{prefix}_to_u8"), &[ty_a.clone()], to_u8.0.clone(), |x, p| x.cast(p[0], ValueType::UnsignedInteger(8), ValueType::UnsignedInteger(8)));
        self.expect(&format!("{prefix}_to_u8({at})"), &to_u8.0, to_u8.1);
        let ty_a = ty.clone();
        self.function(&format!("{prefix}_from_i8"), &[ValueType::Integer(8)], ty_a.clone(), |x, p| x.cast(p[0], ty_a.clone(), ty_a));
        self.expect(&format!("{prefix}_from_i8(runtime::Integer::<8>::new(-3))"), &ty, Convert::integer_to_integer::<Integer<8>, T>(Integer::new(-3)).decimal());
        let ty_a = ty.clone();
        self.function(&format!("{prefix}_from_bool"), &[ValueType::Bool], ty_a.clone(), |x, p| x.cast(p[0], ty_a.clone(), ty_a));
        self.expect(&format!("{prefix}_from_bool(true)"), &ty, T::of(&[1, 0, 0, 0]).decimal());
        let (other, ty_a) = (ValueType::Integer(130), ty.clone());
        self.function(&format!("{prefix}_to_i130"), &[ty_a.clone()], other.clone(), |x, p| x.cast(p[0], ValueType::Integer(130), ValueType::Integer(130)));
        self.expect(&format!("{prefix}_to_i130({at})"), &other, Convert::integer_to_integer::<T, WideInteger<130, 3>>(a).to_decimal_string());
        let ty_a = ty.clone();
        self.function(&format!("{prefix}_to_f32"), &[ty_a.clone()], ValueType::F32, |x, p| x.cast(p[0], ValueType::F32, ValueType::F32));
        self.expect(&format!("{prefix}_to_f32({at})"), &ValueType::F32, Convert::integer_to_float::<T, f32>(a).bits().to_string());
        let ty_a = ty.clone();
        self.function(&format!("{prefix}_to_f128"), &[ty_a.clone()], ValueType::F128, |x, p| x.cast(p[0], ValueType::F128, ValueType::F128));
        self.expect(&format!("{prefix}_to_f128({at})"), &ValueType::F128, Convert::integer_to_float::<T, Float128>(a).bits().to_string());
        let ty_a = ty.clone();
        self.function(&format!("{prefix}_to_f64"), &[ty_a.clone()], ValueType::F64, |x, p| x.cast(p[0], ValueType::F64, ValueType::F64));
        self.expect(&format!("{prefix}_to_f64::<f64>({at})"), &ValueType::F64, Convert::integer_to_float::<T, f64>(a).to_bits().to_string());
        let ty_a = ty.clone();
        self.function(&format!("{prefix}_from_f64"), &[ValueType::F64], ty_a.clone(), |x, p| x.cast(p[0], ty_a.clone(), ty_a));
        self.expect(&format!("{prefix}_from_f64(1.5e30_f64)"), &ty, Convert::float_to_integer::<f64, T>(1.5e30).decimal());
    }

    /// A float literal of type `ty` holding `bits`.
    fn float_bits(x: &mut DigitalExpressionBuilder, bits: u128, ty: ValueType) -> ExpressionId {
        let origin = x.origin();
        x.builder.expression(Expression::FloatBits(bits), ty, origin)
    }

    /// The operations of every float type: operators, comparisons, `-`, methods, math functions, the literal and every `as`.
    fn float_cases<T: Sample>(&mut self) {
        let (ty, rust) = (T::ir_type(), T::spelled());
        let (a, b, c) = (T::of(2.5), T::of(0.1), T::of(-3.75));
        let text = |v: T| format!("{rust}::from_bits({}_u{})", v.bits(), T::BITS);
        let prefix = rust.replace("runtime::", "").to_lowercase();
        let (at, bt, ct) = (text(a), text(b), text(c));
        for (name, op, want) in [("add", BinaryOp::Add, a + b), ("sub", BinaryOp::Sub, a - b), ("mul", BinaryOp::Mul, a * b), ("div", BinaryOp::Div, a / b)] {
            let (ty_a, ty_b) = (ty.clone(), ty.clone());
            self.function(&format!("{prefix}_{name}"), &[ty_a.clone(), ty_b], ty_a.clone(), |x, p| x.bin(op, p[0], p[1], ty_a));
            self.expect(&format!("{prefix}_{name}({at}, {bt})"), &ty, want.bits().to_string());
        }
        for (name, op, want) in [("lt", BinaryOp::LessThan, a < b), ("ge", BinaryOp::GreaterEqual, a >= b), ("eq", BinaryOp::Eq, a == b), ("ne", BinaryOp::Ne, a != b)] {
            let ty_a = ty.clone();
            self.function(&format!("{prefix}_{name}"), &[ty_a.clone(), ty_a], ValueType::Bool, |x, p| x.bin(op, p[0], p[1], ValueType::Bool));
            self.expect(&format!("{prefix}_{name}({at}, {bt})"), &ValueType::Bool, want.to_string());
        }
        let ty_a = ty.clone();
        self.function(&format!("{prefix}_neg"), &[ty_a.clone()], ty_a.clone(), |x, p| x.unary(UnaryOp::Neg, p[0], ty_a));
        self.expect(&format!("{prefix}_neg({at})"), &ty, (-a).bits().to_string());
        for (name, method, want) in [("min", ValueMethod::Min, a.minimum(b)), ("max", ValueMethod::Max, a.maximum(b)), ("atan2", ValueMethod::Atan2, a.atan2(b))] {
            let ty_a = ty.clone();
            self.function(&format!("{prefix}_{name}"), &[ty_a.clone(), ty_a.clone()], ty_a.clone(), |x, p| x.method(method, p[0], vec![p[1]], ty_a));
            self.expect(&format!("{prefix}_{name}({at}, {bt})"), &ty, want.bits().to_string());
        }
        for (name, method, want) in [("floor", ValueMethod::Floor, c.floor()), ("sin", ValueMethod::Sin, c.sin())] {
            let ty_a = ty.clone();
            self.function(&format!("{prefix}_{name}"), &[ty_a.clone()], ty_a.clone(), |x, p| x.method(method, p[0], vec![], ty_a));
            self.expect(&format!("{prefix}_{name}({ct})"), &ty, want.bits().to_string());
        }
        for (name, f, want) in [("sqrt", ValueMethod::Sqrt, a.sqrt()), ("exp", ValueMethod::Exp, a.exp()), ("abs", ValueMethod::Abs, c.abs())] {
            let ty_a = ty.clone();
            let arg = if name == "abs" { &ct } else { &at };
            self.function(&format!("{prefix}_{name}"), &[ty_a.clone()], ty_a.clone(), |x, p| x.math(f, p[0], ty_a));
            self.expect(&format!("{prefix}_{name}({arg})"), &ty, want.bits().to_string());
        }
        let ty_a = ty.clone();
        self.function(&format!("{prefix}_powi"), &[ty_a.clone(), ValueType::Integer(32)], ty_a.clone(), |x, p| x.method(ValueMethod::Powi, p[0], vec![p[1]], ty_a));
        self.expect(&format!("{prefix}_powi({at}, runtime::Integer::<32>::new(3))"), &ty, a.powi(3).bits().to_string());
        let ty_a = ty.clone();
        self.function(&format!("{prefix}_clamp"), &[ty_a.clone(), ty_a.clone(), ty_a.clone()], ty_a.clone(), |x, p| x.method(ValueMethod::Clamp, p[0], vec![p[1], p[2]], ty_a));
        self.expect(&format!("{prefix}_clamp({ct}, {bt}, {at})"), &ty, c.clamp(b, a).bits().to_string());
        let ty_a = ty.clone();
        self.function(&format!("{prefix}_is_nan"), &[ty_a.clone()], ValueType::Bool, |x, p| x.method(ValueMethod::IsNan, p[0], vec![], ValueType::Bool));
        self.expect(&format!("{prefix}_is_nan({})", text(T::nan())), &ValueType::Bool, T::nan().is_nan().to_string());
        self.expect(&format!("{prefix}_is_nan({at})"), &ValueType::Bool, a.is_nan().to_string());
        // a literal of the position's type: `FloatBits` is read by it
        let (ty_a, bits) = (ty.clone(), b.bits());
        self.function(&format!("{prefix}_literal"), &[], ty_a.clone(), |x, _| Self::float_bits(x, bits, ty_a));
        self.expect(&format!("{prefix}_literal()"), &ty, b.bits().to_string());
        self.float_casts::<T>(&prefix, &at, &ct);
    }

    /// Every `as` of a float type: to and from `f64`, an integer of each width, and the other floats.
    fn float_casts<T: Sample>(&mut self, prefix: &str, at: &str, ct: &str) {
        let (ty, a, c) = (T::ir_type(), T::of(2.5), T::of(-3.75));
        let ty_a = ty.clone();
        self.function(&format!("{prefix}_to_f64"), &[ty_a.clone()], ValueType::F64, |x, p| x.cast(p[0], ValueType::F64, ValueType::F64));
        self.expect(&format!("{prefix}_to_f64::<f64>({at})"), &ValueType::F64, Convert::float_to_float::<T, f64>(a).to_bits().to_string());
        let ty_a = ty.clone();
        self.function(&format!("{prefix}_from_f64"), &[ValueType::F64], ty_a.clone(), |x, p| x.cast(p[0], ty_a.clone(), ty_a));
        self.expect(&format!("{prefix}_from_f64(0.1_f64)"), &ty, T::of(0.1).bits().to_string());
        let ty_a = ty.clone();
        self.function(&format!("{prefix}_to_u8"), &[ty_a.clone()], ValueType::UnsignedInteger(8), |x, p| x.cast(p[0], ValueType::UnsignedInteger(8), ValueType::UnsignedInteger(8)));
        self.expect(&format!("{prefix}_to_u8({at})"), &ValueType::UnsignedInteger(8), Convert::float_to_integer::<T, UnsignedInteger<8>>(a).get().to_string());
        self.expect(&format!("{prefix}_to_u8({ct})"), &ValueType::UnsignedInteger(8), Convert::float_to_integer::<T, UnsignedInteger<8>>(c).get().to_string());
        let ty_a = ty.clone();
        self.function(&format!("{prefix}_from_i32"), &[ValueType::Integer(32)], ty_a.clone(), |x, p| x.cast(p[0], ty_a.clone(), ty_a));
        self.expect(&format!("{prefix}_from_i32(runtime::Integer::<32>::new(-7))"), &ty, Convert::integer_to_float::<Integer<32>, T>(Integer::new(-7)).bits().to_string());
        let (wide_ty, ty_a) = (ValueType::UnsignedInteger(200), ty.clone());
        self.function(&format!("{prefix}_to_u200"), &[ty_a.clone()], wide_ty.clone(), |x, p| x.cast(p[0], wide_ty.clone(), wide_ty));
        self.expect(&format!("{prefix}_to_u200({at})"), &ValueType::UnsignedInteger(200), Convert::float_to_integer::<T, WideUnsignedInteger<200, 4>>(a).to_decimal_string());
        let (wide_ty, ty_a) = (ValueType::Integer(100), ty.clone());
        self.function(&format!("{prefix}_from_i100"), &[wide_ty.clone()], ty_a.clone(), |x, p| x.cast(p[0], ty_a.clone(), ty_a));
        self.expect(&format!("{prefix}_from_i100(runtime::WideInteger::<100, 2>::from_i128(-123456789012345678))"), &ty, Convert::integer_to_float::<WideInteger<100, 2>, T>(WideInteger::from_i128(-123456789012345678)).bits().to_string());
        self.float_pair::<T, f32>(prefix, at, a);
        self.float_pair::<T, Float16>(prefix, at, a);
        self.float_pair::<T, Float128>(prefix, at, a);
    }

    /// `as` from `T` to `U`, `U` being another float type.
    fn float_pair<T: Sample, U: Sample>(&mut self, prefix: &str, at: &str, a: T) {
        if T::ir_type() == U::ir_type() {
            return;
        }
        let (from, to) = (T::ir_type(), U::ir_type());
        let name = format!("{prefix}_to_{}", U::spelled().replace("runtime::", "").to_lowercase());
        let to_a = to.clone();
        self.function(&name, &[from], to.clone(), |x, p| x.cast(p[0], to_a.clone(), to_a));
        self.expect(&format!("{name}({at})"), &to, Convert::float_to_float::<T, U>(a).bits().to_string());
    }
}

#[test]
fn number_widths_compile_and_compute_as_their_library() {
    // CV-29, CV-30, CV-31 AC 1: the printed `f32` code computes what Rust's `f32` computes, the printed `f16` and `f128` code what the library does
    let mut library = Library::new();
    library.float_cases::<f32>();
    library.float_cases::<Float16>();
    library.float_cases::<Float128>();
    // CV-32 AC 1: every operator, shift, `as` and method of a wide integer wraps modulo 2^N as the library does
    library.wide_cases::<WideUnsignedInteger<200, 4>>("u200");
    library.wide_cases::<WideInteger<100, 2>>("i100");
    library.wide_cases::<WideUnsignedInteger<65, 2>>("u65");
    library.check();
}
