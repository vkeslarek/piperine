//! A function that returns an `Event` whose body runs any form of a function body: a `match` with a guarded or a binding arm, `if let`,
//! `let .. else`, loops and their exits, patterns and assignments (part IV §13 rules 7 and 8).

use piperine_language_fixtures::elaboration::SourceElaboration;

use super::digital::Head;

#[test]
fn ref03_ac1_function_returning_event_has_guarded_binding_match() {
    // a binding arm that is the only one has no test: its event is the body's
    let binding = "fn only(c: Bit, s: Bit) -> Event { match s { x => c.rise() } }\n";
    assert_eq!(Head::reaction(binding, "only(clk, en)"), Head::reaction("", "clk.rise()"));
    // a guarded arm and the arm after it are two events, the second with the first's test negated
    let guarded = "fn pick(c: Bit, s: Bit) -> Event { match s { true if c => c.rise(), _ => c.fall() } }\n";
    let found = SourceElaboration::ir(&Head::source(guarded, "pick(clk, en)"), "M");
    let body = found.bodies().find(|body| body.name() == "M").unwrap_or_else(|| panic!("no body `M`"));
    assert_eq!(body.events().len(), 2, "{}", found.print_structural());
    // a guard reads the name its pattern binds
    let both = "fn both(c: Bit, s: Bit) -> Event { match s { x if x => c.rise(), y => c.fall() } }\n";
    let found = SourceElaboration::ir(&Head::source(both, "both(clk, en)"), "M");
    let body = found.bodies().find(|body| body.name() == "M").unwrap_or_else(|| panic!("no body `M`"));
    assert_eq!(body.events().len(), 2, "{}", found.print_structural());
}

#[test]
fn an_event_function_runs_a_loop_that_folds() {
    // §1.8.7 to §1.8.12: the loop runs at elaboration, so the event is the one the last value chooses
    let rise = Head::reaction("", "clk.rise()");
    for body in [
        "let n = 0; while n < 3 { n += 1; } if n == 3 { c.rise() } else { c.fall() }",
        "let n = 0; loop { n += 1; if n == 2 { continue; } if n == 3 { break c.rise(); } }",
        "while false { } c.rise()",
        "for i in 0..5 { if i == 3 { return c.rise(); } } c.fall()",
    ] {
        assert_eq!(Head::reaction(&format!("fn f(c: Bit) -> Event {{ {body} }}\n"), "f(clk)"), rise, "{body}");
    }
    // an event the loop assigns is the one of the last pass, over the ones before it
    let joined = "fn f(c: Bit) -> Event { let e = c.rise(); for i in 0..2 { e = e || c.fall(); } e }\n";
    assert_eq!(Head::reaction(joined, "f(clk)"), Head::reaction("", "clk.rise() || clk.fall() || clk.fall()"));
}

#[test]
fn an_exit_the_run_decides_guards_the_event_after_it() {
    // §13 rule 1: each way the run may go gives its event, guarded by the choices that lead to it, read in the order the run meets them (§1.8.3)
    let returning = "fn f(c: Bit, a: bool, b: bool) -> Event { for x in [a, b] { if x { return c.rise(); } } c.fall() }\n";
    let guards = ["((en && (!clk.prev())) && clk)", "((((!en) && en) && (!clk.prev())) && clk)", "((((!en) && (!en)) && clk.prev()) && (!clk))"];
    let written = Head::guarded_by("(clk.rise() && en) || (clk.rise() && en && !en) || (clk.fall() && !en && !en)", &guards);
    assert_eq!(Head::reaction(returning, "f(clk, en, en)"), written);
    let chosen = Head::chosen_by_enable();
    for body in [
        "while s { return c.rise(); } c.fall()",
        "match s { true => { return c.rise(); } false => {} } c.fall()",
        "let e; if s { e = c.rise(); } else { e = c.fall(); } e",
        "let x = if s { return c.rise(); } else { 2 }; if x == 2 { c.fall() } else { c.changed() }",
    ] {
        assert_eq!(Head::reaction(&format!("fn f(c: Bit, s: bool) -> Event {{ {body} }}\n"), "f(clk, en)"), chosen, "{body}");
    }
}

#[test]
fn an_event_function_runs_an_operand_up_to_its_exit() {
    // §1.5.16 and §1.5.18: an exit ends the run where it stands in an operand, after the operands before it
    let rise = Head::reaction("", "clk.rise()");
    for body in [
        "let n = 1 + (if true { return c.rise(); } else { 2 }); c.fall()",
        "let n = two(return c.rise()); c.fall()",
        "return (return c.rise())",
        "let n = 0; for i in 0..4 { n = n + (if i == 2 { break } else { 1 }); } if n == 2 { c.rise() } else { c.fall() }",
        "let n = 0; for i in 0..4 { n = { n += 10; n } + (if i == 1 { break } else { 1 }); } if n == 21 { c.rise() } else { c.fall() }",
        "let n = 0; for i in 0..4 { while (if i == 1 { break } else { n < 3 }) { n += 1; } } if n == 3 { c.rise() } else { c.fall() }",
        "if (if true { return c.rise() } else { false }) { c.fall() } else { c.changed() }",
        "let Some(x) = (if true { return c.rise() } else { Some(1) }) else { return c.fall(); }; c.changed()",
        "let e = c.changed(); e = if true { return c.rise() } else { c.fall() }; e",
    ] {
        let printed = Head::reaction(&format!("fn two(x: i32) -> i32 {{ 2 * x }}\nfn f(c: Bit) -> Event {{ {body} }}\n"), "f(clk)");
        // the `Option` a body names stays in the types of the design, and the event is judged without it
        let events: String = printed.lines().filter(|line| !line.starts_with("type ")).map(|line| format!("{line}\n")).collect();
        assert_eq!(events, rise, "{body}");
    }
    // the right operand of `||` is a closure, which its own `return` leaves (H.10)
    for right in ["return c.rise()", "if true { return c.rise() } else { c.fall() }"] {
        assert_eq!(Head::reaction(&format!("fn f(c: Bit) -> Event {{ c.fall() || ({right}) }}\n"), "f(clk)"), Head::reaction("", "clk.fall() || clk.rise()"), "{right}");
    }
    // one the run decides guards what follows it, whatever expression holds it
    let chosen = Head::chosen_by_enable();
    let body = "let n = 1 + (if s { return c.rise(); } else { 2 }); if n == 3 { c.fall() } else { c.changed() }";
    assert_eq!(Head::reaction(&format!("fn f(c: Bit, s: bool) -> Event {{ {body} }}\n"), "f(clk, en)"), chosen);
}

#[test]
fn an_event_function_takes_its_values_apart() {
    // §1.7.3 with §13 rule 8: a name of a pattern holds the part it takes, an event among them, and an assigned part is the new one
    let expected = [
        ("fn f(c: Bit) -> Event { let (a, b) = (1, 2); if a < b { c.rise() } else { c.fall() } }", "clk.rise()"),
        ("fn f(c: Bit) -> Event { let n = 2; if let 2 = n { c.rise() } else { c.fall() } }", "clk.rise()"),
        ("fn f(c: Bit) -> Event { let p = (c.rise(), c.fall()); let (up, down) = p; down || up }", "clk.fall() || clk.rise()"),
        ("fn f(c: Bit) -> Event { let p = (c.rise(), c.fall()); p.0 = c.changed(); p.0 || p.1 }", "clk.changed() || clk.fall()"),
    ];
    for (function, head) in expected {
        assert_eq!(Head::reaction(&format!("{function}\n"), "f(clk)"), Head::reaction("", head), "{function}");
    }
    let guarded = "fn f(c: Bit, e: bool) -> Event { let (a, b) = (c.rise(), e); a && b }\n";
    assert_eq!(Head::reaction(guarded, "f(clk, en)"), Head::reaction("", "clk.rise() && en"));
}

#[test]
fn an_event_function_chooses_by_the_pattern_of_an_option() {
    // §1.7.6 and §1.8.3: the test of the pattern guards the event, and its names are read in the arm it leads to
    let events = |function: &str| {
        let found = SourceElaboration::ir(&Head::source(function, "f(clk, en)"), "M");
        found.bodies().find(|body| body.name() == "M").map(|body| body.events().len())
    };
    assert_eq!(events("fn f(c: Bit, o: Option<bool>) -> Event { if let Some(x) = o { if x { c.rise() } else { c.changed() } } else { c.fall() } }\n"), Some(3), "one event per arm");
    assert_eq!(events("fn f(c: Bit, o: Option<bool>) -> Event { let Some(x) = o else { return c.fall(); }; c.rise() && x }\n"), Some(2), "the `else` returns its own");
}

#[test]
fn a_loop_the_run_decides_is_read_in_the_guard_as_the_loop_it_is() {
    // §13 rule 1: a loop that only computes runs where the guard does, over locals of the reaction
    let function = "fn f(c: Bit, s: bool) -> Event { let n = 0; while n < 5 { if s { break; } n += 1; } if n == 5 { c.rise() } else { c.fall() } }\n";
    let found = SourceElaboration::ir(&Head::source(function, "f(clk, en)"), "M");
    let body = found.bodies().find(|body| body.name() == "M").unwrap_or_else(|| panic!("no body `M`"));
    assert_eq!(body.events().len(), 2, "{}", found.print_structural());
    // a part assigned before the choice, the same way
    let part = "fn f(c: Bit, s: bool) -> Event { let p = (1, s); p.0 = 2; if p.1 { c.rise() } else { c.fall() } }\n";
    let found = SourceElaboration::ir(&Head::source(part, "f(clk, en)"), "M");
    let body = found.bodies().find(|body| body.name() == "M").unwrap_or_else(|| panic!("no body `M`"));
    assert_eq!(body.events().len(), 2, "{}", found.print_structural());
}
