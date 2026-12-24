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

    /// The print of the module reacting on `head`, with `items` before it, without the entry of `Pair`. The design lists every struct the
    /// check reached, used or not (`Types::aggregate_types`), before any body is lowered; the check reaches `Pair` through the
    /// signature of `paired` and `second`. The entry is no error for a struct of events: one held in a reaction body is a value of this type,
    /// whose fields are the `bool`s its events read as (§13 rule 2, `an_event_held_in_a_reaction_is_whether_it_fired`).
    fn reaction(items: &str, head: &str) -> String {
        Head::reaction(items, head).lines().filter(|line| !(line.starts_with("type ") && line.contains("Pair"))).map(|line| format!("{line}\n")).collect()
    }

    /// The lines of `printed` that declare an event, trimmed.
    fn events(printed: &str) -> Vec<&str> {
        printed.lines().map(str::trim).filter(|line| line.starts_with("event E")).collect()
    }

    /// The kind of each event of `printed`, in order: `cross`, `changed` or `at`.
    fn kinds(printed: &str) -> Vec<&str> {
        EventValueSource::events(printed).into_iter().filter_map(|event| event.split_whitespace().nth(2)).collect()
    }
}

#[test]
fn elab06_ac3_let_c_cross_x_written_body_c() {
    // ELAB-06 AC 3 (§13 rule 3): `on c` runs at the crossing `c` names, as `on cross(..)` written in the head does
    let named = "module Top(inp: Electrical) { signal s: Bit<u8> = 0; signal over: Tracked; let c = cross(over); }\nanalog for Top { potential(over) +> v(inp) - 0.5; }\ndigital for Top { on c { s <- 1; } }\n";
    let written = "module Top(inp: Electrical) { signal s: Bit<u8> = 0; signal over: Tracked; }\nanalog for Top { potential(over) +> v(inp) - 0.5; }\ndigital for Top { on cross(over) { s <- 1; } }\n";
    let (named, written) = (EventValueSource::printed(named), EventValueSource::printed(written));
    let events = EventValueSource::events(&named);
    assert_eq!(events.len(), 1, "{named}");
    assert!(events[0].starts_with("event E0 cross"), "{named}");
    assert_eq!(events, EventValueSource::events(&written), "{named}\n{written}");
}

#[test]
fn elab06_ac4_cross_placed_analog_block_accept_e0443_retired() {
    // ELAB-06 AC 4 (§13 rule 10): placed in an `analog` block they are accepted, watched by no reaction
    for placed in ["let c = cross(p);", "let c = at(1.0);", "let c = (cross(p));", "cross(p);", "at(1u);", "(cross(p));"] {
        let src = format!("module Top(p: Electrical) {{ }}\nanalog for Top {{ {placed} i(p) +> v(p); }}\n");
        let printed = EventValueSource::printed(&src);
        assert_eq!(EventValueSource::events(&printed), Vec::<&str>::new(), "{placed}: {printed}");
    }
}

#[test]
fn an_event_placed_in_an_analog_block_is_judged_where_it_is_placed() {
    // §13 rule 10, §17.3: a tolerance known to be out of range is `E0510` though no reaction watches the event, in an `analog` block and
    // in a module body; a `cross` in a loop with no trip count is `E0416` (Appendix B.2.1, row 18), and in a `for` it is placed once per
    // iteration. A `fn` places its `cross` where it is called, which is judged alike.
    let source = |module: &str, analog: &str| format!("fn crossed(x: Electrical) -> Event {{ cross(x) }}\nfn wrong(x: Electrical) -> Event {{ cross(x, ttol: -1.0) }}\nmodule Top(p: Electrical) {{ {module} }}\nanalog for Top {{ {analog} i(p) +> v(p); }}\n");
    for (module, analog, codes) in [
        ("", "let c = cross(p, ttol: -1.0);", vec!["E0510"]),
        ("", "cross(p, ttol: 1n, etol: 0.0);", vec!["E0510"]),
        ("let c = cross(p, ttol: -1.0);", "", vec!["E0510"]),
        ("", "let c = wrong(p);", vec!["E0510"]),
        ("", "let n = 0; while n < 2 { let c = cross(p); n += 1; }", vec!["E0416"]),
        ("", "let n = 0; while n < 2 { at(1u); n += 1; }", vec!["E0416"]),
        ("", "let n = 0; while n < 2 { crossed(p); n += 1; }", vec!["E0416"]),
        ("let c = cross(p, ttol: 1n);", "let d = crossed(p); crossed(p); for k in 0..2 { let e = cross(p); }", vec![]),
    ] {
        let found = SourceElaboration::run(&source(module, analog), "Top").err().unwrap_or_default();
        assert_eq!(SourceElaboration::codes(&found), codes, "{module} {analog}: {found:?}");
    }
}

#[test]
fn an_event_placed_through_a_trait_bound_is_judged_as_the_function_of_the_instance() {
    // §13 rule 10, §3.7.8: a call through a bound places what the function of the instance places. `Placing` places an `at`: `E0350`
    // where a reaction body calls it, through a bound, through two of them and as a method, and accepted in an `analog` block. `Still`
    // places none: read in a reaction as the `bool` of its event, and out of place in an `analog` block (rule 8).
    let items = "trait Watched { fn watched(self, x: f64, c: Bit) -> Event; }\n#[derive(Repr)] struct Placing { k: f64 }\n#[derive(Repr)] struct Still { k: f64 }\n\
        impl Watched for Placing { fn watched(self, x: f64, c: Bit) -> Event { at(1u) } }\nimpl Watched for Still { fn watched(self, x: f64, c: Bit) -> Event { c.rise() } }\n\
        fn watch<W: Watched>(w: W, x: f64, c: Bit) -> Event { w.watched(x, c) }\nfn twice<W: Watched>(w: W, x: f64, c: Bit) -> Event { watch(w, x, c) }\n\
        module Top(p: Electrical) { signal clk: Bit = false; signal q: Bit = false; }\n";
    for called in ["watch(W { k: 0.5 }, v(p), clk)", "twice(W { k: 0.5 }, v(p), clk)", "(W { k: 0.5 }).watched(v(p), clk)"] {
        for (structure, reaction, analog) in [("Placing", vec!["E0350"], vec![]), ("Still", vec![], vec!["E0441"])] {
            let called = called.replace('W', structure);
            for (body, codes) in [
                (format!("digital for Top {{ on clk.rise() {{ q <- {called}; }} }}"), &reaction),
                (format!("digital for Top {{ on clk.rise() {{ if {called} {{ q <- true; }} }} }}"), &reaction),
                (format!("analog for Top {{ let e = {called}; i(p) +> v(p); }}"), &analog),
                (format!("analog for Top {{ {called}; i(p) +> v(p); }}"), &analog),
            ] {
                let found = SourceElaboration::run(&format!("{items}{body}"), "Top").err().unwrap_or_default();
                assert_eq!(&SourceElaboration::codes(&found), codes, "{body}: {found:?}");
            }
        }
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
        assert_eq!(EventValueSource::reaction(items, head), rise, "{head}");
    }
    for head in ["second(Pair { a: clk.rise(), b: clk.fall() })", "second(paired(clk))", "both(clk).1", "last(clk)", "picked([clk.rise(), clk.fall()])"] {
        assert_eq!(EventValueSource::reaction(items, head), fall, "{head}");
    }
    assert_eq!(Head::reaction(items, "renamed(clk.rise(), en.rise())"), Head::reaction("", "en.rise() || clk.rise()"), "a name keeps the event it was bound to");
    assert_eq!(Head::reaction(items, "same(clk.rise() && en)"), Head::reaction("", "clk.rise() && en"), "an event is passed with its guard");
}

#[test]
fn an_event_given_to_a_generic_function_keeps_the_type_it_was_written_under() {
    // §3.8.2 with §13 rule 8: `w` is the `W` of the function that writes the call, whatever the `W` of the function it is given to is
    let items = "trait Watched { fn watched(self, c: Bit) -> Event; }\n#[derive(Repr)] struct Rising { k: f64 }\n#[derive(Repr)] struct Falling { k: f64 }\n\
        impl Watched for Rising { fn watched(self, c: Bit) -> Event { c.rise() } }\nimpl Watched for Falling { fn watched(self, c: Bit) -> Event { c.fall() } }\n\
        fn own<W: Watched>(w: W, c: Bit) -> Event { w.watched(c) }\nfn given<W: Watched>(w: W, e: Event) -> Event { e }\nfn both<W: Watched>(w: W, e: Event, c: Bit) -> Event { e || w.watched(c) }\n\
        fn passed<W: Watched>(w: W, c: Bit) -> Event { own(w, c) }\nfn held<W: Watched>(w: W, c: Bit) -> Event { given(Falling { k: 0.5 }, w.watched(c)) }\n\
        fn joined<W: Watched>(w: W, c: Bit) -> Event { both(Falling { k: 0.5 }, w.watched(c), c) }\n";
    for (head, written) in [("passed(Rising { k: 0.5 }, clk)", "clk.rise()"), ("held(Rising { k: 0.5 }, clk)", "clk.rise()"), ("joined(Rising { k: 0.5 }, clk)", "clk.rise() || clk.fall()")] {
        let (found, written) = (Head::reaction(items, head), Head::reaction("", written));
        assert_eq!(EventValueSource::events(&found), EventValueSource::events(&written), "{head}");
    }
}

#[test]
fn an_event_chosen_by_an_if_or_a_match_fires_as_the_chosen_one() {
    // §13 rule 8: the selector of an `Event` the run chooses is read in the microstep the event fires in, so each arm's event is
    // guarded by what selects the arm; a choice that folds is its arm
    let items = "fn same(e: Event) -> Event { e }\nfn pick(c: Bit, s: Bit) -> Event { match s { true => c.rise(), false => c.fall() } }\n";
    let written = Head::chosen_by_enable();
    for head in ["(if en { clk.rise() } else { clk.fall() })", "same(if en { clk.rise() } else { clk.fall() })", "(if en { (clk.rise(), clk.fall()) } else { (clk.fall(), clk.rise()) }).0"] {
        assert_eq!(Head::reaction(items, head), written, "{head}");
    }
    assert_eq!(Head::reaction(items, "(match en { true => clk.rise(), false => clk.fall() })"), Head::reaction(items, "pick(clk, en)"));
    assert_eq!(Head::reaction(items, "(if true { clk.rise() } else { clk.fall() })"), Head::reaction("", "clk.rise()"));
    // held by a module-body `let`
    let held = "module Top(in clk: Bit, in en: Bit, out q: Bit = false) { let e = if en { clk.rise() } else { clk.fall() }; }\ndigital for Top { on e { q <- true; } }\n";
    let held = EventValueSource::printed(held);
    assert_eq!(EventValueSource::events(&held), EventValueSource::events(&written));
}

#[test]
fn an_or_pattern_takes_an_event_from_one_part_of_the_value() {
    // §1.6.8 with Appendix B.2.1, row 4: which event a guard waits for is structure, so alternatives that take the name from different
    // parts are `E0188`, whether the run or a constant decides between them; alternatives that take it from one part name that event
    let function = |choice: &str| format!("fn pick(c: Bit, s: bool) -> Event {{ let p = (s, c.rise(), c.fall()); {choice} }}\n");
    for choice in ["match p { (true, e, _) | (_, _, e) => e }", "let ((true, e, _) | (_, _, e)) = p; e", "if let (true, e, _) | (false, _, e) = p { e } else { c.changed() }"] {
        for head in ["pick(clk, en)", "pick(clk, true)"] {
            let found = SourceElaboration::run(&Head::source(&function(choice), head), "M").expect_err(choice);
            assert_eq!(SourceElaboration::codes(&found), ["E0188"], "{choice} {head}");
            assert!(found[0].diagnostic.message.contains("different parts of the value"), "{choice}: {}", found[0].diagnostic.message);
        }
    }
    let one_part = Head::reaction(&function("match p { (true, _, e) | (_, _, e) => e }"), "pick(clk, en)");
    let fall = Head::reaction("", "clk.fall()");
    assert_eq!(EventValueSource::events(&one_part), EventValueSource::events(&fall));
}

#[test]
fn an_or_pattern_of_a_module_body_let_takes_an_event_from_one_part_of_the_value() {
    // as in a function (Appendix B.2.1, row 4), of a `let` of the module body (§8.2.13): alternatives that take the name from one part
    // name its event, and from different parts are `E0188`
    let source = |pattern: &str| {
        format!("module Top(in clk: Bit, out q: Bit = false) {{ wide: bool = true; let {pattern} = (wide, clk.rise(), clk.fall()); }}\ndigital for Top {{ on e {{ q <- true; }} }}\n")
    };
    let printed = EventValueSource::printed(&source("((true, _, e) | (_, _, e))"));
    let written = EventValueSource::printed("module Top(in clk: Bit, out q: Bit = false) { }\ndigital for Top { on clk.fall() { q <- true; } }\n");
    assert_eq!(EventValueSource::events(&printed), EventValueSource::events(&written));
    let found = SourceElaboration::run(&source("((true, e, _) | (_, _, e))"), "Top").expect_err("different parts");
    assert_eq!(SourceElaboration::codes(&found), ["E0188"]);
    assert!(found[0].diagnostic.message.contains("different parts of the value"), "{}", found[0].diagnostic.message);
}

#[test]
fn every_pattern_of_a_module_body_let_names_the_event_of_its_part() {
    // §13 rule 8 with §1.6: `e` is the rise wherever the pattern takes it from; a value no name takes places no watched event
    let items = "struct Q { up: Event, down: Event }\n";
    let source = |written: &str, head: &str| format!("{items}module Top(in clk: Bit, out q: Bit = false) {{ {written} }}\ndigital for Top {{ on {head} {{ q <- true; }} }}\n");
    let rise = EventValueSource::printed(&source("", "clk.rise()"));
    let edges = "Q { up: clk.rise(), down: clk.fall() }";
    for (written, head) in [
        (format!("let Q {{ up: e, .. }} = {edges};"), "e"),
        ("let [e, _] = [clk.rise(), clk.fall()];".to_string(), "e"),
        ("let whole @ (e, _) = (clk.rise(), clk.fall());".to_string(), "e"),
        ("let whole @ (e, _) = (clk.rise(), clk.fall());".to_string(), "whole.0"),
        ("let _ = clk.fall(); let e @ _ = clk.rise();".to_string(), "e"),
    ] {
        let printed = EventValueSource::printed(&source(&written, head));
        assert_eq!(EventValueSource::events(&printed), EventValueSource::events(&rise), "{written} {head}");
    }
}

#[test]
fn an_event_a_pattern_takes_in_generation_is_the_one_of_its_iteration() {
    // §8.2.23: outside the loop `e[1]` is the event of iteration 1, as with a plain `let`
    let source = |written: &str| format!("module Top() {{ signal n: Bit<u8> = 0; for i in 0..2 {{ let {written}; }} }}\ndigital for Top {{ on e[1] {{ n <- 1; }} }}\n");
    let plain = EventValueSource::printed(&source("e = at(1n * (i as f64 + 1.0))"));
    let taken = EventValueSource::printed(&source("(e, _) = (at(1n * (i as f64 + 1.0)), 0u8)"));
    assert_eq!(EventValueSource::events(&plain).len(), 1, "{plain}");
    assert_eq!(EventValueSource::events(&taken), EventValueSource::events(&plain));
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

#[test]
fn an_aggregate_with_an_assigned_event_part_is_read_whole_as_what_it_holds_now() {
    // §1.5.12 with §13 rule 8: the aggregate the call takes holds the event assigned last, `en.rise()`, whichever part it is of: of a
    // tuple, of a tuple in a struct, of an array, of what a pattern took out of an `Option`; an assignment of the whole takes the
    // place of the ones before it. No head of `M` reads `en` as an event otherwise
    let items = "struct Held { n: i32, pair: (Event, bool) }\n\
        fn given(p: (Event, bool)) -> bool { p.1 }\n\
        fn first(all: [Event; 2], e: bool) -> bool { e }\n";
    for body in [
        "let p = (c.rise(), e); p.0 = s.rise(); if given(p) { c.rise() } else { c.fall() }",
        "let h = Held { n: 1, pair: (c.rise(), e) }; h.pair.0 = s.rise(); if given(h.pair) { c.rise() } else { c.fall() }",
        "let h = Held { n: 1, pair: (c.rise(), e) }; h.pair = (s.rise(), e); h.pair.1 = !e; if given(h.pair) { c.rise() } else { c.fall() }",
        "let all = [c.rise(), c.fall()]; all[1] = s.rise(); if first(all, e) { c.rise() } else { c.fall() }",
        "let o = Some((c.rise(), e)); match o { Some(p) => { p.0 = s.rise(); if given(p) { c.rise() } else { c.fall() } } None => c.fall() }",
        "let p = (c.rise(), e); p.0 = c.fall(); p = (s.rise(), e); if given(p) { c.rise() } else { c.fall() }",
    ] {
        let printed = Head::reaction(&format!("{items}fn f(c: Bit, s: Bit, e: bool) -> Event {{ {body} }}\n"), "f(clk, en, en)");
        let events = EventValueSource::events(&printed);
        // the declarations of the events the body reads: `fired(E<k>)`
        let read: Vec<&str> = printed
            .split("fired(E")
            .skip(1)
            .filter_map(|rest| rest.split(')').next())
            .map(|k| *events.iter().find(|event| event.starts_with(&format!("event E{k} "))).unwrap_or_else(|| panic!("no event E{k}: {printed}")))
            .collect();
        assert!(read.iter().any(|event| event.contains("changed en")), "`en.rise()` is read for {body}: {printed}");
        // `c.rise()` and `c.fall()` are read only where the aggregate still holds them: the first element of the array
        let kept = |event: &str| body.starts_with("let all") && event.contains("!clk.prev()");
        assert!(read.iter().all(|event| event.contains("changed en") || kept(event)), "an event that was replaced is read for {body}: {printed}");
    }
}

/// A design whose event watches an analog value, the definition of an explicit node.
struct WatchedValue;

impl WatchedValue {
    /// The analog values that bind a name of their own: the parameter of a closure, an assigned `let` of a loop, a `let` whose
    /// value is such a loop.
    const VALUES: [&str; 4] = [
        "hold.map(|h| v(a) - h).unwrap_or(-1.0)",
        "[1.0, 2.0].iter().map(|k| k * v(a)).sum() - 1.0",
        "{ let s = 0.0; for k in 0..3 { s += v(a) * (k as f64); } s - 1.0 }",
        "{ let z = { let s = 0.0; for k in 0..3 { s += v(a); } s }; z - 1.0 }",
    ];

    /// The `Top` whose explicit node `t` is defined by `defined`, and whose reaction runs on `head`.
    fn source(defined: &str, head: &str) -> String {
        format!(
            "module Top() {{ hold: Option<f64> = Some(0.5); signal a: Electrical; signal t: Tracked; signal n: Bit<u8> = 0; }}\n\
             analog for Top {{ v(a) +> now(); potential(t) +> {defined}; }}\ndigital for Top {{ on {head} {{ n <- 1; }} }}\n"
        )
    }
}

#[test]
fn a_watched_node_whose_definition_binds_a_name_is_watched() {
    // §13 rules 1, 3 and 12: `above` and `cross` watch the definition of an explicit node; what the
    // definition binds is the event's own, in the table the drives of the body share. `above` is the crossing or the start with the
    // potential above 0, so it has the event of its `init()` beside the crossing. `SourceElaboration::ir` checks the `Ir`.
    for value in WatchedValue::VALUES {
        for (event, watched) in [("above", &["cross", "changed"][..]), ("cross", &["cross"])] {
            let source = WatchedValue::source(value, &format!("{event}(t)"));
            let printed = SourceElaboration::ir(&source, "Top").print_structural();
            assert_eq!(EventValueSource::kinds(&printed), watched, "{source}\n{printed}");
        }
    }
}

#[test]
fn a_watched_derivative_is_taken() {
    // §14.2.1: a `ddx` is the derivative it names wherever it is written, a watched definition included, in the crossing and in the
    // test of the start `above` makes of the same potential, alone, under another guard and in a choice between events
    let choice = "fn chosen(e: Event, f: Event, x: f64) -> Event { if x > 0.0 { e } else { f } }\n";
    for (head, watched) in [
        ("above(t)", &["cross", "changed"][..]),
        ("above(t) && n == 0", &["cross", "changed"]),
        ("n.changed() && potential(t) > 0.0", &["changed"]),
        ("chosen(cross(a), n.changed(), potential(t))", &["cross", "changed"]),
    ] {
        let source = format!("{choice}{}", WatchedValue::source("ddx(v(a) * v(a), v(a)) - 1.0", head));
        let printed = SourceElaboration::ir(&source, "Top").print_structural();
        assert_eq!(EventValueSource::kinds(&printed), watched, "{source}\n{printed}");
        assert!(!printed.contains("ddx("), "a derivative was not taken: {source}\n{printed}");
    }
}

#[test]
fn a_waited_time_and_a_tolerance_that_bind_a_name_are_the_events_own() {
    // §13 rules 3, 4 and 21: the argument of `at` is any expression of stage `discrete`, and a tolerance of `cross` one of stage `param`,
    // named by a `let` of the module or not; a tolerance that reads a carrier through the `let` is `E0444`
    let values: [fn(&str) -> String; 2] = [
        |read| format!("[1n, 2n].iter().map(|k| k * {read}).sum()"),
        |read| format!("{{ let s = 1n; for k in 0..3 {{ s += {read} * 1n; }} s }}"),
    ];
    for value in values {
        let (discrete, fixed) = (value("(c as f64)"), value("gain"));
        let clean: &[&str] = &["at"];
        for (name, head, watched) in [
            ("", format!("at({discrete})"), Ok(clean)),
            (&discrete, "at(z)".to_string(), Ok(clean)),
            ("", format!("cross(t, etol: {fixed})"), Ok(&["cross"][..])),
            (&fixed, "cross(t, etol: z)".to_string(), Ok(&["cross"])),
            (&fixed, "cross(t, ttol: z)".to_string(), Ok(&["cross"])),
            (&discrete, "cross(t, etol: z)".to_string(), Err("E0444")),
        ] {
            let named = if name.is_empty() { String::new() } else { format!("let z = {name};") };
            let source = format!(
                "module Top() {{ gain: f64 = 3.0; signal a: Electrical; signal t: Tracked; signal c: Bit<u8> = 3; signal n: Bit<u8> = 0; {named} }}\n\
                 analog for Top {{ v(a) +> now(); potential(t) +> v(a) - 1.0; }}\ndigital for Top {{ on {head} {{ n <- 1; }} }}\n"
            );
            match (SourceElaboration::run(&source, "Top"), watched) {
                (Ok(ir), Ok(watched)) => {
                    assert!(ir.check().is_empty(), "{:?}", ir.check());
                    let printed = ir.print_structural();
                    assert_eq!(EventValueSource::kinds(&printed), watched, "{source}\n{printed}");
                }
                (found, Err(code)) => assert_eq!(found.err().map(|found| SourceElaboration::codes(&found)), Some(vec![code.to_string()]), "{source}"),
                (Err(found), Ok(_)) => panic!("{source}: {found:?}"),
            }
        }
    }
}

#[test]
fn an_event_a_let_of_a_child_names_is_the_event_written_over_the_child() {
    // §13 rules 3 and 22 with §8.2.8: `child.c` and `child.analog.d` name the `cross` over the child's node, a child of a child's alike,
    // and the reader's body holds the event once, whatever the statements of the block around the `let`
    let source = |head: &str| {
        format!(
            "module Child(x: Electrical) {{ pub signal later: Tracked; pub let c = cross(later); }}\n\
            analog for Child {{ let gain = 2.0; potential(later) +> gain * v(x); let d = cross(later); i(x) +> v(x); }}\n\
            module Mid(x: Electrical) {{ pub let c0 = Child(x); }}\n\
            module Top(x: Electrical) {{ signal n: Bit<u8> = 0; let child = Child(x); let mid = Mid(x); let named = child.analog.d; }}\n\
            digital for Top {{ on {head} {{ n <- 1; }} }}\n"
        )
    };
    for (heads, written) in [(["child.c", "child.analog.d", "named"], "cross(child.later)"), (["mid.c0.c", "mid.c0.analog.d", "(mid.c0.c)"], "cross(mid.c0.later)")] {
        let written = EventValueSource::printed(&source(written));
        assert_eq!(EventValueSource::events(&written).len(), 1, "{written}");
        for head in heads {
            let named = EventValueSource::printed(&source(head));
            assert_eq!(EventValueSource::events(&named), EventValueSource::events(&written), "{head}: {named}");
        }
    }
}

#[test]
fn an_event_a_child_does_not_give_is_refused_where_it_is_read() {
    // §8.2.8: a `let` of the body that is not `pub` is the child's own; §8.2.23: an array written in generation has the elements its loop made
    let source = |head: &str| {
        format!(
            "module Child(x: Electrical) {{ let hidden = at(1n); for i in 0..2 {{ pub let e = at(1n * (i as f64 + 1.0)); }} }}\n\
            module Top(x: Electrical) {{ signal n: Bit<u8> = 0; let child = Child(x); for i in 0..2 {{ let own = at(1n * (i as f64 + 1.0)); }} }}\n\
            digital for Top {{ on {head} {{ n <- 1; }} }}\n"
        )
    };
    assert_eq!(SourceElaboration::codes(&SourceElaboration::design(&source("child.hidden")).diagnostics()), ["E0343"]);
    for head in ["child.e[2]", "own[2]"] {
        let found = SourceElaboration::run(&source(head), "Top").expect_err(head);
        assert_eq!(SourceElaboration::codes(&found), ["E0342"], "{head}");
    }
}
