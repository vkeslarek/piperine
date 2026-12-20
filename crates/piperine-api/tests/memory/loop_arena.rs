//! A loop folded at elaboration holds no more than one of its iterations does (§1 rule 11, §1.5.14): a param value whose
//! function runs a loop that builds a struct and a closure capturing one of twelve locals in each iteration has the same
//! peak live heap at 20 000 and at 200 000 iterations, measured by a counting allocator around `Session::open`, which folds
//! the params. An evaluator that kept every iteration's struct and closure, or a closure that copied every local, would
//! differ by megabytes.
#![cfg(unix)]

use std::path::Path;

use piperine_api::{ApiProject, RequestOverrides, Session};
use piperine_transpile::Settings;

use crate::HEAP;

/// A design whose param value is folded by a loop of `trips` iterations.
struct LoopedParam {
    trips: u32,
}

impl LoopedParam {
    /// The MSL source: the source of `Top`'s `dc` runs the loop and gives 0 V whatever the count, so every count compiles
    /// to one design.
    fn source(&self) -> String {
        format!(
            "struct S {{ a: f64, b: f64 }}\n\
             fn f() -> f64 {{ let a1 = 1.0; let a2 = 1.0; let a3 = 1.0; let a4 = 1.0; let a5 = 1.0; let a6 = 1.0; let a7 = 1.0; let a8 = 1.0; let a9 = 1.0; let a10 = 1.0; let a11 = 1.0; let a12 = 1.0;\n\
             let s = 0.0; for i in 0..{trips} {{ let t = S {{ a: a2, b: a3 }}; let h = |x: f64| x + a1; s = h(s) + t.a - t.b; }} s - {trips}.0 }}\n\
             pub module Vsource(p: Electrical, n: Electrical) {{ dc: f64 = 1.0; }}\nanalog for Vsource {{ v(p, n) +> dc; }}\n\
             module Top() {{\n    signal a: Electrical;\n    let v1 = Vsource(a, gnd) {{ dc: f() }};\n}}\n",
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

#[test]
fn a_param_folded_by_a_loop_ten_times_longer_holds_no_more_memory() {
    let _turn = HEAP.alone();
    let (directory, cache) = (tempfile::tempdir().expect("tmp"), tempfile::tempdir().expect("tmp"));
    // the device library is built once, unmeasured: both counts below read it from the cache
    LoopedParam { trips: 10 }.peak(directory.path(), cache.path());
    let short = LoopedParam { trips: 20_000 }.peak(directory.path(), cache.path());
    let long = LoopedParam { trips: 200_000 }.peak(directory.path(), cache.path());
    eprintln!("peak live heap: 20 000 iterations {short} B, 200 000 iterations {long} B, difference {} B", long.abs_diff(short));
    assert!(long.abs_diff(short) <= 256 * 1024, "peaks {short} and {long} differ by {} B", long.abs_diff(short));
}
