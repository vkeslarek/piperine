//! Function pointers as run-time values (§1.2.10, §1.2.11): what coerces to `fn(..) -> R`, a deferred `let` of that
//! type, and what is refused.

use piperine_language_fixtures::checked::CheckedSource;
use piperine_language_fixtures::elaboration::SourceElaboration;

/// The items of these tests: a function to point at and a function that takes a pointer.
const ITEMS: &str = "fn sq(y: f64) -> f64 { y * y }\nfn apply(f: fn(f64) -> f64, x: f64) -> f64 { f(x) }\n\
    fn chosen(k: f64) -> f64 { let g: fn(f64) -> f64; if k > 1.0 { g = sq; } else { g = |x: f64| x; } g(2.0) }\n\
    fn typed() -> f64 { let g: fn(f64) -> f64 = sq; g(2.0) }";

/// A module of the items above with `body`.
struct Module;

impl Module {
    /// The source of `Top` holding `body`.
    fn of(body: &str) -> String {
        format!("{ITEMS}\nmodule Top() {{ k: f64 = 2.0; {body} }}")
    }
}

#[test]
fn elab10_ac1_function_item_closure_captures_nothing_stands_where() {
    // ELAB-10 AC 1: a function item and a closure that captures nothing stand where `fn(f64) -> f64` is expected, and a
    // deferred `let` of that type is a local the value is assigned to
    for body in [
        "let a = apply(sq, 2.0);",
        "let a = apply(|x: f64| x + 1.0, 2.0);",
        // the `let` of a module body takes no type (Appendix B, `module_item`): a typed one is written in a `fn`
        "let a = typed();",
        "let a = chosen(k);",
    ] {
        let source = Module::of(body);
        CheckedSource::assert_clean(&source);
        let broken = SourceElaboration::ir(&source, "Top").check();
        assert!(broken.is_empty(), "{body}: {broken:?}");
    }
}

#[test]
fn elab10_ac2_closure_captures_stands_where_fn_r_expected() {
    // ELAB-10 AC 2: a closure that captures where a function pointer is expected, and `==` on two function pointers, are
    // `E0180`
    CheckedSource::assert_refused(&Module::of("let a = apply(|x: f64| x * k, 2.0);"), "E0180", "captures");
    CheckedSource::assert_refused(&Module::of("let a = apply(if k > 1.0 { sq } else { |x: f64| x * k }, 2.0);"), "E0180", "captures");
    CheckedSource::assert_refused(&format!("{ITEMS}\nfn same() -> bool {{ let g: fn(f64) -> f64 = sq; g == g }}\nmodule Top() {{ let a = same(); }}"), "E0180", "PartialEq");
}

#[test]
fn elab10_ac3_fn_pointer_called_before_assigned_report_e0183() {
    // ELAB-10 AC 3 (§1.7.5): a call of a function pointer no path assigned is `E0183`
    let source = format!("{ITEMS}\nfn never() -> f64 {{ let g: fn(f64) -> f64; g(2.0) }}\nmodule Top() {{ let a = never(); }}");
    CheckedSource::assert_refused(&source, "E0183", "`g` is read before it is assigned");
}

#[test]
fn a_call_on_a_path_that_skips_the_assignment_is_e0183() {
    // §1.7.5: each path to the call assigns the pointer, else `E0183` at the call: an `if` with no `else`, a `while` and a `for`
    // that may not run, a `match` arm that leaves it out, a `loop` left by a `break` before the assignment, a closure made
    // before it, and a pointer with no written type
    for body in [
        "let g: fn(f64) -> f64; if k > 1.0 { g = sq; } g(2.0)",
        "let g: fn(f64) -> f64; let n = 0; while n < 2 { g = sq; n += 1; } g(2.0)",
        "let g: fn(f64) -> f64; for i in 0..2 { g = sq; } g(2.0)",
        "let g: fn(f64) -> f64; match k > 1.0 { true => { g = sq; }, false => {} } g(2.0)",
        "let g: fn(f64) -> f64; loop { if k > 1.0 { break; } g = sq; break; } g(2.0)",
        "let g: fn(f64) -> f64; let c = |x: f64| g(x); g = sq; c(2.0)",
        "let g; g(2.0)",
    ] {
        let source = format!("{ITEMS}\nfn case(k: f64) -> f64 {{ {body} }}\nmodule Top() {{ k: f64 = 2.0; let a = case(k); }}");
        CheckedSource::assert_refused(&source, "E0183", "`g` is read before it is assigned");
    }
}

#[test]
fn a_pointer_assigned_on_every_path_is_called() {
    // §1.2.10, §1.7.5: assigned by every arm, or with no written type and assigned before the call, the pointer is called
    for body in [
        "let g: fn(f64) -> f64; match k > 1.0 { true => { g = sq; }, false => { g = sq; } } g(2.0)",
        "let g; g = sq; g(2.0)",
    ] {
        let source = format!("{ITEMS}\nfn case(k: f64) -> f64 {{ {body} }}\nmodule Top() {{ k: f64 = 2.0; let a = case(k); }}");
        SourceElaboration::ir(&source, "Top");
    }
}
