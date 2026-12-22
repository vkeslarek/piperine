//! Function pointers as run-time values (§1.2.10, §1.2.11): what coerces to `fn(..) -> R`, a deferred `let` of that
//! type, and what is refused.

use piperine_language_fixtures::checked::CheckedSource;
use piperine_language_fixtures::elaboration::SourceElaboration;

/// The items of these tests: a function to point at and a function that takes a pointer.
const ITEMS: &str = "fn sq(y: f64) -> f64 { y * y }\nfn apply(f: fn(f64) -> f64, x: f64) -> f64 { f(x) }\n\
    fn chosen(k: f64) -> f64 { let g: fn(f64) -> f64; if k > 1.0 { g = sq; } else { g = |x: f64| x; } g(2.0) }";

/// A module of the items above with `body`.
struct Module;

impl Module {
    /// The source of `Top` holding `body`.
    fn of(body: &str) -> String {
        format!("{ITEMS}\nmodule Top() {{ param k: f64 = 2.0; {body} }}")
    }
}

#[test]
fn elab10_ac1_function_item_closure_captures_nothing_stands_where() {
    // ELAB-10 AC 1: a function item and a closure that captures nothing stand where `fn(f64) -> f64` is expected, and a
    // deferred `let` of that type is a local the value is assigned to
    for body in [
        "let a = apply(sq, 2.0);",
        "let a = apply(|x: f64| x + 1.0, 2.0);",
        "let g: fn(f64) -> f64 = sq; let a = g(2.0);",
        "let a = chosen(k);",
    ] {
        let source = Module::of(body);
        CheckedSource::assert_clean(&source);
        SourceElaboration::ir(&source, "Top").check().unwrap_or_else(|errors| panic!("{body}: {errors:?}"));
    }
}

#[test]
fn elab10_ac2_closure_captures_stands_where_fn_r_expected() {
    // ELAB-10 AC 2: a closure that captures where a function pointer is expected, and `==` on two function pointers, are
    // `E0180`
    CheckedSource::assert_refused(&Module::of("let a = apply(|x: f64| x * k, 2.0);"), "E0180", "captures");
    CheckedSource::assert_refused(&Module::of("let a = apply(if k > 1.0 { sq } else { |x: f64| x * k }, 2.0);"), "E0180", "captures");
    CheckedSource::assert_refused(&Module::of("let g: fn(f64) -> f64 = sq; let same = g == g;"), "E0180", "PartialEq");
}

#[test]
fn elab10_ac3_fn_pointer_called_before_assigned_report_e0183() {
    // ELAB-10 AC 3 (§1.7.5): a call of a function pointer no path assigned is `E0183`
    CheckedSource::assert_refused(&Module::of("let g: fn(f64) -> f64; let a = g(2.0);"), "E0183", "`g` is read before it is assigned");
}
