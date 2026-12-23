//! Scope: events held by a name and `cross`/`at` placed in an `analog` block, elaborated (part IV §13 rules 3 and 10).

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
fn an_event_placed_in_an_analog_block_is_judged_where_it_is_placed() {
    // §13 rule 10, §17.3: a tolerance known to be out of range is `E0510` though no reaction watches the event, in an `analog` block and
    // in a module body; a `cross` in a loop with no trip count is `E0416` (Appendix B.2.1, row 18), and in a `for` it is placed once per
    // iteration. A `fn` places its `cross` where it is called, which is judged alike.
    let source = |module: &str, analog: &str| format!("fn crossed(x: f64) -> Event {{ cross(x) }}\nfn wrong(x: f64) -> Event {{ cross(x, -1.0) }}\nmodule Top(p: Electrical) {{ {module} }}\nanalog for Top {{ {analog} i(p) +> v(p); }}\n");
    for (module, analog, codes) in [
        ("", "let c = cross(v(p), -1.0);", vec!["E0510"]),
        ("", "cross(v(p), 1n, 0.0);", vec!["E0510"]),
        ("let c = cross(v(p), -1.0);", "", vec!["E0510"]),
        ("", "let c = wrong(v(p));", vec!["E0510"]),
        ("", "let n = 0; while n < 2 { let c = cross(v(p)); n += 1; }", vec!["E0416"]),
        ("", "let n = 0; while n < 2 { at(1u); n += 1; }", vec!["E0416"]),
        ("", "let n = 0; while n < 2 { crossed(v(p)); n += 1; }", vec!["E0416"]),
        ("let c = cross(v(p), 1n);", "let d = crossed(v(p)); crossed(v(p)); for k in 0..2 { let e = cross(v(p)); }", vec![]),
    ] {
        let found = SourceElaboration::run(&source(module, analog), "Top").err().unwrap_or_default();
        assert_eq!(SourceElaboration::codes(&found), codes, "{module} {analog}: {found:?}");
    }
}
