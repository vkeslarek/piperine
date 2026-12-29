//! Scope: the argument of `at(..)` elaborated (part IV §13 rule 4): any `f64` expression, a `let`, an `if` or a `match` over
//! discrete values included. Each test states the rule it proves.

use piperine_language_fixtures::elaboration::SourceElaboration;

#[test]
fn sm15_ac1_argument_holds_let_match_over_discrete_values() {
    // SM-15 AC 1: `at` is armed at the value of the argument expression, whose `let`s are locals of it, as in a body
    let head = "#[derive(Repr, PartialEq)]\nenum Pick { Early, Late }\n";
    let arguments = [
        ("{ let t = 2n; t * 2.0 }", "event E0 at { let t = 2e-9; (t * 2.0) }"),
        ("{ let (t, u) = (2n, 1n); t + u }", "event E0 at { let t = 2e-9; let u = 1e-9; (t + u) }"),
        ("if mode > 1 { 3n } else { 4n }", "event E0 at if (mode > 1u64) { 3e-9 } else { 4e-9 }"),
        ("match pick { Pick::Early => 5n, Pick::Late => 6n }", "event E0 at if matches!(pick, Pick::Early) { 5e-9 } else { 6e-9 }"),
    ];
    for (argument, wanted) in arguments {
        let src = format!("{head}module Top() {{ mode: usize = 2; pick: Pick = Pick::Late; signal s: Bit<u8> = 0; }}\ndigital for Top {{ on at({argument}) {{ s <- 1; }} }}\n");
        let design = SourceElaboration::design(&src);
        let printed = match piperine_language::elaboration::Elaborator::new(&design).run("Top") {
            Ok(ir) => ir.print_structural(),
            Err(found) => panic!("{argument}: {:?}", found.iter().map(|d| (&d.diagnostic.code, &d.diagnostic.message)).collect::<Vec<_>>()),
        };
        let armed = printed.lines().find(|line| line.trim_start().starts_with("event E0 at")).unwrap_or_else(|| panic!("{argument}: no `at` event:\n{printed}"));
        assert_eq!(armed.trim(), wanted, "{argument}: `at` is armed at the value of the expression");
    }
}
