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
    let named = "module Top(inp: Electrical) { signal s: Bit<u8> = 0; signal over: Tracked; let c = cross(potential(over)); }\nanalog for Top { potential(over) +> v(inp) - 0.5; }\ndigital for Top { on c { s <- 1; } }\n";
    let written = "module Top(inp: Electrical) { signal s: Bit<u8> = 0; signal over: Tracked; }\nanalog for Top { potential(over) +> v(inp) - 0.5; }\ndigital for Top { on cross(potential(over)) { s <- 1; } }\n";
    let (named, written) = (EventValueSource::printed(named), EventValueSource::printed(written));
    let events = EventValueSource::events(&named);
    assert_eq!(events.len(), 1, "{named}");
    assert!(events[0].starts_with("event E0 cross"), "{named}");
    assert_eq!(events, EventValueSource::events(&written), "{named}\n{written}");
}

#[test]
fn elab06_ac4_cross_placed_analog_block_accept_e0443_retired() {
    // ELAB-06 AC 4 (§13 rule 10): placed in an `analog` block they are accepted, watched by no reaction
    for placed in ["let c = cross(v(p));", "let c = at(1.0);", "let c = (cross(v(p)));"] {
        let src = format!("module Top(p: Electrical) {{ }}\nanalog for Top {{ {placed} i(p) +> v(p); }}\n");
        let printed = EventValueSource::printed(&src);
        assert_eq!(EventValueSource::events(&printed), Vec::<&str>::new(), "{placed}: {printed}");
    }
}
