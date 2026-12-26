//! A statement of an `analog` block that computes a value and throws it away is refused (`E0404`, Part IV §10 rule 8); a
//! statement that does something (a record, a step bound, a placement, an early exit, an assignment) is not.

use piperine_language_fixtures::checked::CheckedSource;

/// A top with two nodes whose `analog` block is one statement or a few.
struct Statements;

impl Statements {
    /// The items a body may name: a function that records and yields, one that bounds the step, a pure one.
    const ITEMS: &'static str = "fn noisy(x: f64) -> f64 { emit(\"seen\", x: x); x }\n\
        fn outer(x: f64) -> f64 { noisy(x) }\n\
        fn bounded(x: f64) -> f64 { bound_step(x); x }\n\
        fn twice(x: f64) -> f64 { 2.0 * x }\n\
        fn quotient(d: i32) -> i32 { 7 / d }";

    /// The codes of the check of `Top` with `body` as its `analog` block.
    fn codes(body: &str) -> Vec<String> {
        let source = format!("{}\nmodule Top(a: Electrical) {{ }}\nanalog for Top {{ {body} }}", Self::ITEMS);
        CheckedSource::standard_outcome(&source).into_iter().map(|(code, _)| code).collect()
    }
}

#[test]
fn a_value_nothing_reads_is_refused() {
    for body in [
        "v(a, gnd) == 0.5 * v(a, gnd) + 1.0;",
        "1.0;",
        "let x = 1.0; x;",
        "-v(a, gnd);",
        "v(a, gnd);",
        "twice(1.0);",
        "noisy(1.0) + 1.0;",
        "if true { v(a, gnd) == 1.0; }",
        "if true { v(a, gnd) == 1.0 }",
        "if true { 1.0 } else { 2.0 };",
        "match 1 { 0 => 1.0, _ => 2.0 };",
        "for k in 0..2 { k == 1; }",
        "let y = { v(a, gnd) == 1.0; 2.0 };",
        "let xs = [1.0, 2.0]; v(a, gnd) == xs[1];",
        "{ (1.0, 2.0) };",
    ] {
        assert!(Statements::codes(body).contains(&"E0404".to_string()), "{body}: {:?}", Statements::codes(body));
    }
}

#[test]
fn a_statement_that_does_something_is_accepted() {
    for body in [
        "v(a, gnd) +> 0.0;",
        "emit(\"tick\", x: 1.0);",
        "bound_step(1.0);",
        "noisy(1.0);",
        "outer(1.0);",
        "bounded(1.0);",
        "let f = |x: f64| { bound_step(x); x }; f(1.0);",
        "let x = 0.0; x = 1.0; x += 1.0;",
        "if true { emit(\"tick\", x: 1.0); }",
        "let _ = twice(1.0);",
        "cross(a);",
        // an operation that can fault runs whether or not anything reads it (§1 rule 11)
        "let xs = [1.0, 2.0]; xs[1];",
        "let d = 1; 7 / d;",
        "let d = 1; 7 % d;",
        "1u8 << 1;",
        "let o = Some(1.0); o.unwrap();",
        "quotient(1);",
    ] {
        assert_eq!(Statements::codes(body), Vec::<String>::new(), "{body}");
    }
}
