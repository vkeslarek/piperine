//! A function that returns an `Event` whose body chooses by a `match` with a guarded or a binding arm (part IV §13 rule 7).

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
