//! A loop folded at elaboration holds no more than one of its iterations does (§1 rule 11, §1.5.14): a param value whose
//! function runs a loop has the same peak live heap at 20 000 and at 200 000 iterations, measured by a counting allocator
//! around `Session::open`, which folds the params. The loops build in each iteration a struct and a closure capturing one of
//! twelve locals; a struct and a closure that reads a `const` struct first read in the loop; a struct and a named `fn` first
//! held as a value in the loop; a struct of a scalar `const` first read in the loop. An evaluator that kept every
//! iteration's values, a closure that copied every local, or a scope that kept its values because it was the first to fold
//! a `const` or to hold a `fn`, would differ by megabytes.
#![cfg(unix)]

use std::path::Path;

use piperine_api::{ApiProject, RequestOverrides, Session};
use piperine_transpile::Settings;

use crate::HEAP;

/// A loop whose param value is folded: the items it reads, the locals of `f` and one iteration, each count of iterations
/// giving `s - trips` = 0 V, so every count compiles to one design.
struct LoopCase {
    /// The items before `f`.
    items: &'static str,
    /// The statements of `f` before the loop, `s` among them.
    locals: &'static str,
    /// The body of one iteration, adding 1 to `s`.
    iteration: &'static str,
}

impl LoopCase {
    /// Asserts that a loop ten times longer holds no more memory: the peaks at 20 000 and 200 000 iterations differ by at most
    /// 256 KiB.
    fn holds_no_more_memory_ten_times_longer(&'static self) {
        let _turn = HEAP.alone();
        let (directory, cache) = (tempfile::tempdir().expect("tmp"), tempfile::tempdir().expect("tmp"));
        // the device library is built once, unmeasured: both counts below read it from the cache
        LoopedParam { case: self, trips: 10 }.peak(directory.path(), cache.path());
        let short = LoopedParam { case: self, trips: 20_000 }.peak(directory.path(), cache.path());
        let long = LoopedParam { case: self, trips: 200_000 }.peak(directory.path(), cache.path());
        eprintln!("peak live heap: 20 000 iterations {short} B, 200 000 iterations {long} B, difference {} B", long.abs_diff(short));
        assert!(long.abs_diff(short) <= 256 * 1024, "peaks {short} and {long} differ by {} B", long.abs_diff(short));
    }
}

/// A design whose param value is folded by the loop of `case`, run `trips` times.
struct LoopedParam {
    /// The loop.
    case: &'static LoopCase,
    /// The number of iterations.
    trips: u32,
}

impl LoopedParam {
    /// The MSL source: the source of `Top`'s `dc` runs the loop.
    fn source(&self) -> String {
        format!(
            "{items}\n\
             fn f() -> f64 {{ {locals} for i in 0..{trips} {{ {iteration} }} s - {trips}.0 }}\n\
             pub module Vsource(p: Electrical, n: Electrical) {{ dc: f64 = 1.0; }}\nanalog for Vsource {{ v(p, n) +> dc; }}\n\
             module Top() {{\n    signal a: Electrical;\n    let v1 = Vsource(a, gnd) {{ dc: f() }};\n}}\n",
            items = self.case.items,
            locals = self.case.locals,
            iteration = self.case.iteration,
            trips = self.trips
        )
    }

    /// The peak live heap of opening the session of this design, the params folded, its device library already built.
    fn peak(&self, directory: &Path, cache: &Path) -> usize {
        let file = directory.join(format!("looped{}.msl", self.trips));
        std::fs::write(&file, self.source()).expect("write the model");
        let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { analysis: Some("op".into()), top: Some("Top".into()), print: vec!["a".into()], ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let settings = Settings { rustc: None, cache: cache.to_path_buf() };
        let base = HEAP.begin();
        let session = Session::open(&project, &spec, &settings).unwrap_or_else(|f| panic!("{f}"));
        let peak = HEAP.peak_since(base);
        drop(session);
        peak
    }
}

/// A struct and a closure capturing one of twelve locals in each iteration.
static CAPTURING_CLOSURE: LoopCase = LoopCase {
    items: "struct S { a: f64, b: f64 }",
    locals: "let a1 = 1.0; let a2 = 1.0; let a3 = 1.0; let a4 = 1.0; let a5 = 1.0; let a6 = 1.0; let a7 = 1.0; let a8 = 1.0; let a9 = 1.0; let a10 = 1.0; let a11 = 1.0; let a12 = 1.0; let s = 0.0;",
    iteration: "let t = S { a: a2, b: a3 }; let h = |x: f64| x + a1; s = h(s) + t.a - t.b;",
};

/// A struct and a closure that reads a `const` struct, first read in the first iteration.
static CONSTANT_FIRST_READ_IN_THE_LOOP: LoopCase = LoopCase {
    items: "struct S2 { x: f64, y: f64 }\nconst C: S2 = S2 { x: 1.0, y: 2.0 };",
    locals: "let s = 0.0;",
    iteration: "let p = S2 { x: 1.0, y: 0.0 }; let h = |a: f64| a + C.x * p.x; s = h(s);",
};

/// A struct and a named `fn`, first held as a value in the first iteration, in a tuple.
static NAMED_FUNCTION_FIRST_HELD_IN_THE_LOOP: LoopCase = LoopCase {
    items: "struct S2 { x: f64, y: f64 }\nfn h1(a: f64) -> f64 { a + 1.0 }",
    locals: "let s = 0.0;",
    iteration: "let p = S2 { x: 1.0, y: 0.0 }; let g = h1; let t = (g, p); s = (t.0)(s) * t.1.x;",
};

/// A struct of a scalar `const`, first read in the first iteration.
static SCALAR_CONSTANT_IN_A_STRUCT: LoopCase = LoopCase {
    items: "struct S2 { x: f64, y: f64 }\nconst K: f64 = 1.0;",
    locals: "let s = 0.0;",
    iteration: "let p = S2 { x: K, y: 0.0 }; s = s + p.x;",
};

#[test]
fn a_param_folded_by_a_loop_ten_times_longer_holds_no_more_memory() {
    CAPTURING_CLOSURE.holds_no_more_memory_ten_times_longer();
}

#[test]
fn a_loop_that_first_reads_a_constant_holds_no_more_memory_ten_times_longer() {
    CONSTANT_FIRST_READ_IN_THE_LOOP.holds_no_more_memory_ten_times_longer();
}

#[test]
fn a_loop_that_first_holds_a_named_function_holds_no_more_memory_ten_times_longer() {
    NAMED_FUNCTION_FIRST_HELD_IN_THE_LOOP.holds_no_more_memory_ten_times_longer();
}

#[test]
fn a_loop_that_first_reads_a_scalar_constant_into_a_struct_holds_no_more_memory_ten_times_longer() {
    SCALAR_CONSTANT_IN_A_STRUCT.holds_no_more_memory_ten_times_longer();
}
