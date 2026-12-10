//! Scope: the bench of a twin runs the modules of a library it built and loaded: the divider's
//! generated source is kept on disk, exports the ABI symbol, holds its two device bodies, and the
//! bench solves it to 7.5 V.

use piperine_parity::bench::Bench;
use piperine_parity::compile_cache::FreshCache;
use piperine_solver::prelude::AnalysisContext;

#[test]
fn the_rust_bench_runs_loaded_modules() {
    // a cache that holds no design, so the build is seen and not a hit of the cache the tests share
    let cache = FreshCache::seeded();
    let mut bench = Bench::load_into("divider", &cache.settings());
    let compiled = bench.compiled();
    // the library was built and loaded: its source and its modules exist
    let source = std::fs::read_to_string(compiled.source_path()).expect("the generated source is kept on disk");
    assert!(source.contains("piperine_abi_1"), "the library exports the ABI symbol");
    assert_eq!(compiled.loaded().names(), vec!["Vsource", "Resistor"], "the divider's two device bodies");
    assert!(compiled.report().rustc_invocations > 0, "the bench built it: {:?}", compiled.report());
    let mid = bench.node("mid");
    let v = bench.circuit().dc(AnalysisContext::default()).expect("dc").solve().expect("solve").get_node(&mid).expect("v(mid)");
    assert!((v - 7.5).abs() < 1e-9, "v(mid) = {v}");
}
