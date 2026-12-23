//! Scope: events as values, elaborated: held by a name, passed, returned, assigned, stored in an aggregate and chosen (part IV §13
//! rule 8), and `cross`/`at` placed in an `analog` block (rules 3 and 10).

use super::digital::Head;
use piperine_language_fixtures::elaboration::SourceElaboration;

/// The structural print of the elaboration of `src`, with no diagnostic.
struct EventValueSource;

impl EventValueSource {
    /// The printed `Ir` of the module `Top` of `src`.
    fn printed(src: &str) -> String {
        let design = SourceElaboration::design(src);
        match piperine_language::elaboration::Elaborator::new(&design).run("Top") {
            Ok(ir) => ir.print_structural(),
            Err(found) => panic!("{src}: {:?}", found.iter().map(|d| (&d.diagnostic.code, &d.diagnostic.message)).collect::<Vec<_>>()),
        }
    }

    /// The lines of `printed` that declare an event, trimmed.
    fn events(printed: &str) -> Vec<&str> {
        printed.lines().map(str::trim).filter(|line| line.starts_with("event E")).collect()
    }
}

#[test]
fn elab06_ac3_let_c_cross_x_written_body_c() {
    // ELAB-06 AC 3 (§13 rule 3): `on c` runs at the crossing `c` names, as `on cross(..)` written in the head does
    let named = "module Top(inp: Electrical) { signal s: Bit<u8> = 0; let c = cross(v(inp) - 0.5); }\ndigital for Top { on c { s <- 1; } }\n";
    let written = "module Top(inp: Electrical) { signal s: Bit<u8> = 0; }\ndigital for Top { on cross(v(inp) - 0.5) { s <- 1; } }\n";
    let (named, written) = (EventValueSource::printed(named), EventValueSource::printed(written));
    let events = EventValueSource::events(&named);
    assert_eq!(events.len(), 1, "{named}");
    assert!(events[0].starts_with("event E0 cross"), "{named}");
    assert_eq!(events, EventValueSource::events(&written), "{named}\n{written}");
}

#[test]
fn elab06_ac4_cross_placed_analog_block_accept_e0443_retired() {
    // ELAB-06 AC 4 (§13 rule 10): placed in an `analog` block they are accepted, watched by no reaction
    for placed in ["let c = cross(v(p));", "let c = at(1.0);", "let c = (cross(v(p)));", "cross(v(p));", "at(1u);", "(cross(v(p)));"] {
        let src = format!("module Top(p: Electrical) {{ }}\nanalog for Top {{ {placed} i(p) +> v(p); }}\n");
        let printed = EventValueSource::printed(&src);
        assert_eq!(EventValueSource::events(&printed), Vec::<&str>::new(), "{placed}: {printed}");
    }
}

#[test]
fn an_event_goes_through_a_name_a_call_and_an_aggregate_as_the_event_it_is() {
    // §13 rule 8: an `Event` is bound, assigned, passed, returned and stored like any value; the reaction is the one of the event
    // written in the head
    let items = "struct Pair { a: Event, b: Event }\n\
        fn same(e: Event) -> Event { e }\n\
        fn second(p: Pair) -> Event { p.b }\n\
        fn both(c: Bit) -> (Event, Event) { (c.rise(), c.fall()) }\n\
        fn paired(c: Bit) -> Pair { Pair { a: c.rise(), b: c.fall() } }\n\
        fn renamed(e: Event, f: Event) -> Event { let held = e; let e = f; e || held }\n\
        fn last(c: Bit) -> Event { let e = c.rise(); e = c.fall(); e }\n\
        fn picked(all: [Event; 2]) -> Event { all[1] }\n";
    let (rise, fall) = (Head::reaction("", "clk.rise()"), Head::reaction("", "clk.fall()"));
    for head in ["same(clk.rise())", "same(same(clk.rise()))", "both(clk).0", "paired(clk).a", "same(both(clk).0)"] {
        assert_eq!(Head::reaction(items, head), rise, "{head}");
    }
    for head in ["second(Pair { a: clk.rise(), b: clk.fall() })", "second(paired(clk))", "both(clk).1", "last(clk)", "picked([clk.rise(), clk.fall()])"] {
        assert_eq!(Head::reaction(items, head), fall, "{head}");
    }
    assert_eq!(Head::reaction(items, "renamed(clk.rise(), en.rise())"), Head::reaction("", "en.rise() || clk.rise()"), "a name keeps the event it was bound to");
    assert_eq!(Head::reaction(items, "same(clk.rise() && en)"), Head::reaction("", "clk.rise() && en"), "an event is passed with its guard");
}

#[test]
fn an_event_chosen_by_an_if_or_a_match_fires_as_the_chosen_one() {
    // §13 rule 8: the selector of an `Event` the run chooses is read in the microstep the event fires in, so each arm's event is
    // guarded by what selects the arm; a choice that folds is its arm
    let items = "fn same(e: Event) -> Event { e }\nfn pick(c: Bit, s: Bit) -> Event { match s { true => c.rise(), false => c.fall() } }\n";
    let written = Head::reaction("", "(clk.rise() && en) || (clk.fall() && !en)");
    for head in ["(if en { clk.rise() } else { clk.fall() })", "same(if en { clk.rise() } else { clk.fall() })", "(if en { (clk.rise(), clk.fall()) } else { (clk.fall(), clk.rise()) }).0"] {
        assert_eq!(Head::reaction(items, head), written, "{head}");
    }
    assert_eq!(Head::reaction(items, "(match en { true => clk.rise(), false => clk.fall() })"), Head::reaction(items, "pick(clk, en)"));
    assert_eq!(Head::reaction(items, "(if true { clk.rise() } else { clk.fall() })"), Head::reaction("", "clk.rise()"));
    // held by a module-body `let`
    let held = "module Top(in clk: Bit, in en: Bit, out q: Bit = false) { let e = if en { clk.rise() } else { clk.fall() }; }\ndigital for Top { on e { q <- true; } }\n";
    let direct = "module Top(in clk: Bit, in en: Bit, out q: Bit = false) { }\ndigital for Top { on (clk.rise() && en) || (clk.fall() && !en) { q <- true; } }\n";
    let (held, direct) = (EventValueSource::printed(held), EventValueSource::printed(direct));
    assert_eq!(EventValueSource::events(&held), EventValueSource::events(&direct));
}

#[test]
fn an_event_held_in_a_reaction_is_whether_it_fired() {
    // §13 rule 2: in a reaction body an `Event` reads as a `bool`, so one stored in a struct there is that `bool`, read once
    let source = "struct Pair { a: Event, b: Event }\n\
        module Top(in clk: Bit, out q: Bit = false) { }\n\
        digital for Top { on clk.changed() { let p = Pair { a: clk.rise(), b: clk.fall() }; if p.b { q <- true; } } }\n";
    let printed = EventValueSource::printed(source);
    assert_eq!(EventValueSource::events(&printed).len(), 3, "the head and the two events read: {printed}");
    assert_eq!(printed.matches("fired(").count(), 2, "each is read once, where it is stored: {printed}");
}
