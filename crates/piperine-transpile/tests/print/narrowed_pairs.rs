//! A tangent a `ddx` binds is left out of the functions that read its value alone: the block of `terms` of a level 2
//! MOSFET calls no tangent function, and the functions that read `gm`, `gds` and the junction conductances still do. A
//! pair with one arm read whole from the prepared values keeps every part, and the library builds.

use std::sync::Arc;

use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_parity::compile_cache::CompileCache;
use piperine_transpile::Transpiler;

/// The text of the printed source, read function by function.
struct PrintedFunctions(String);

impl PrintedFunctions {
    /// The printed source of one `Mos2`.
    fn of_a_mos2() -> PrintedFunctions {
        let text = "use std::spice::mosfet::Mos2;\nmodule Top() { signal d: Electrical; signal g: Electrical; let x = Mos2 {}(d, g, gnd, gnd); }";
        // of the dual numbers, which a block too large for scalar tangents keeps: the written block has the tangent
        // functions beside its values, and a `ddx` is one of its statements
        PrintedFunctions(Transpiler::new(Arc::new(SourceElaboration::ir(text, "Top"))).expect("checked").with_dual_partials().source().expect("source"))
    }

    /// The lines of every function whose name `wanted` takes, each from its signature to the brace that closes it.
    fn lines_of(&self, wanted: impl Fn(&str) -> bool) -> String {
        let mut taken = String::new();
        let mut closing: Option<String> = None;
        for line in self.0.lines() {
            let code = line.trim_start();
            if closing.is_none()
                && let Some(rest) = code.strip_prefix("fn ")
                && wanted(rest.split(['(', '<']).next().unwrap_or(""))
            {
                closing = Some(format!("{}}}", &line[..line.len() - code.len()]));
            }
            if let Some(end) = &closing {
                taken.push_str(line);
                taken.push('\n');
                if line == end {
                    closing = None;
                }
            }
        }
        taken
    }
}

#[test]
fn the_terms_block_calls_no_tangent_function_and_the_readers_of_the_tangents_do() {
    let printed = PrintedFunctions::of_a_mos2();
    let block = printed.lines_of(|name| name.starts_with("terms_block"));
    assert!(block.contains("fn terms_block"), "no terms block in the source");
    let called: Vec<&str> = block.lines().filter(|line| line.contains("_stangent")).collect();
    assert_eq!(called, Vec::<&str>::new(), "the terms block calls a tangent function");
    let others = printed.lines_of(|name| !name.starts_with("terms_block") && !name.ends_with("_stangent"));
    assert!(others.contains("_stangent"), "no other function calls a tangent function");
}

/// A module whose `ddx` choice has an arm that the params alone give, so that arm's pair is read whole from the prepared
/// values: the tangent part of the other arm may not be left out, or the two arms have different types.
const HELD_ARM: &str = "
pub module Held(p: Electrical, n: Electrical) { k: f64 = 2.0; }
analog for Held {
    let x = v(p, n);
    let y = if x > 0.0 { x.exp() } else { k.exp() };
    let g = ddx(y, v(p, n));
    i(p, n) +> y;
}
module Top() { signal d: Electrical; let u = Held {}(d, gnd); }
";

#[test]
fn a_pair_with_an_arm_read_whole_from_the_prepared_values_builds() {
    let ir = Arc::new(SourceElaboration::ir(HELD_ARM, "Top"));
    Transpiler::new(ir).expect("checked").compile(&CompileCache::shared().settings()).unwrap_or_else(|error| panic!("{error}"));
}

#[test]
fn the_block_at_0_computes_no_charge() {
    // the flow of the branch is affine and its charge is not: the block run at 0 gives the constants and slopes of the flow,
    // and nothing of what the charge alone reads
    let text = "module Junction(p: Electrical, n: Electrical) { signal q: Charge; }
        analog for Junction {
            let filled = (v(p, n) / 0.025).exp();
            charge(q) +> 1e-12 * filled;
            i(p, n) +> ddt(q);
            i(p, n) +> v(p, n) / 1.0e3;
        }
        module Top() { signal d: Electrical; let j = Junction(d, gnd); }";
    let ir = SourceElaboration::ir(text, "Top");
    let source = Transpiler::new(Arc::new(ir)).expect("checked").source().expect("source");
    let block = |name: &str| {
        let from = source.find(&format!("fn {name}<R: RuntimeReal>(")).unwrap_or_else(|| panic!("no {name}:\n{source}"));
        let length = source[from..].find("\n        }\n").expect("the end of the block");
        source[from..from + length].to_string()
    };
    assert!(block("terms_partials_block").contains(".exp()"), "the charge is computed at the iterate:\n{source}");
    assert!(!block("terms_affine_block").contains(".exp()"), "the block at 0 computes the charge:\n{}", block("terms_affine_block"));
}
