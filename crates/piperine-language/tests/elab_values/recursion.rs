//! Scope: recursion that makes no structure (Part I §3 rule 12; EVAL-03, EVAL-07): it lowers as a residual recursive function,
//! in `analog` included, a closure passed down or wrapped at each level too.

use piperine_ir::Ir;
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_language_fixtures::elaboration_forms::{ElaborationForms, IrReading};

/// What the recursion tests read of an IR.
struct RecursiveFunctions;

impl RecursiveFunctions {
    /// The names of the functions of `ir` whose name starts with `prefix` and whose printed body calls them.
    fn calling_themselves(ir: &Ir, prefix: &str) -> Vec<String> {
        let text = ir.print_structural();
        let blocks: Vec<&str> = text.split("\nfn ").map(|block| block.split("\ninstance ").next().unwrap_or(block)).collect();
        ir.functions()
            .map(|function| function.name().to_string())
            .filter(|name| name.starts_with(prefix))
            .filter(|name| {
                let written = [format!("{name}("), format!("\"{name}\"(")];
                blocks.iter().any(|block| written.iter().any(|head| block.starts_with(head)) && written.iter().map(|call| block.matches(call.as_str()).count()).sum::<usize>() == 2)
            })
            .collect()
    }
}

/// C157 (EVAL-03 AC 6): a recursion that passes one closure down and one that wraps it at each level elaborate to one
/// recursive function each and run: `apply` of `x * 2` three times over 1 is 8, `grow` of `x` wrapped three times at 0 is 3.
#[test]
fn eval03_ac6_recursion_passes_one_closure_down_apply_f() {
    let items = "fn apply<F: Fn(u8) -> u8>(f: F, k: u8, x: u8) -> u8 { if k == 0 { x } else { apply(f, k - 1, f(x)) } }\n\
        fn grow<F: Fn(u8) -> u8>(f: F, k: u8) -> u8 { if k == 0 { f(0) } else { grow(|x: u8| f(x) + 1, k - 1) } }";
    let ir = SourceElaboration::ir(&ElaborationForms::reacting(items, "q <- apply(|x: u8| x * 2, q, 1) + grow(|x: u8| x, q);"), "Top");
    for name in ["apply::<", "grow::<"] {
        assert_eq!(RecursiveFunctions::calling_themselves(&ir, name).len(), 1, "`{name}`: {}", ir.print_structural());
    }
    let values = IrReading::param_values(&ElaborationForms::with_params(items, "a: u8 = apply(|x: u8| x * 2, 3, 1); g: u8 = grow(|x: u8| x, 3);"));
    assert_eq!(values, vec!["8".to_string(), "3".to_string()]);
}

/// C173 (EVAL-07 AC 3): a recursion that makes no structure is a residual recursive function in `analog` too, directly and
/// through two functions that call each other.
#[test]
fn eval07_ac3_recursion_makes_no_structure_analog_included_lower() {
    let items = "fn tri(n: u8, x: f64) -> f64 { if n == 0 { 0.0 } else { x + tri(n - 1, x) } }";
    let ir = SourceElaboration::ir(&ElaborationForms::analog_calling(items, "tri(v(a) as u8, v(a))"), "Top");
    assert_eq!(RecursiveFunctions::calling_themselves(&ir, "tri"), ["tri"], "{}", ir.print_structural());

    let items = "fn even(n: u8, x: f64) -> f64 { if n == 0 { x } else { odd(n - 1, x) } }\nfn odd(n: u8, x: f64) -> f64 { if n == 0 { -x } else { even(n - 1, x) } }";
    let ir = SourceElaboration::ir(&ElaborationForms::analog_calling(items, "even(3, v(a))"), "Top");
    assert!(["even", "odd"].iter().all(|name| ir.functions().any(|function| function.name() == *name)), "{}", ir.print_structural());
}
