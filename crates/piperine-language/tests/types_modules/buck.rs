//! The subset after `msl-digital`, and the buck: every form of the digital subset that is still
//! outside is `P0001` naming the construct, and `Buck` of `examples/buck`, loaded from disk as
//! `buck_example.rs` loads it, type-checks with no diagnostic.


use piperine_language::pom::{Design, DesignDiagnostic};
use piperine_language_fixtures::buck::BuckSource;
use piperine_language::types::Types;

/// One construct of the digital subset: its name, a source that reaches it from `Top` and the words the
/// diagnostic must contain. The sources are over the embedded standard library and keep the
/// construct where it matters: most are written in a reaction body.
struct Row {
    construct: &'static str,
    source: &'static str,
    names: &'static str,
}

const NODE: &str = "nature E; impl Potential<Voltage> for E { const UNITS: str = \"V\"; const ABSTOL: f64 = 1u; } impl Flow<Current> for E { const UNITS: str = \"A\"; const ABSTOL: f64 = 1p; }\n";

const ROWS: &[Row] = &[
    // `an element commit` and `a field commit` left this table when composite-values T76 typed them
    // (`types_carrier_arrays::element_and_field_targets_type_their_levels`).
    // `an array type` (`signal s: [Bit; 4]`) left this table when composite-values T74 typed it
    // (`types_carrier_arrays::arrays_of_carriers_type_as_signals_and_ports`).
    // `a user trait and impl` left this table when generics T25 typed methods (`types_traits::methods_associated_functions_and_constants_type_check`).
    // `a generic module` left this table when generics T71 typed it (`types_generic_modules`).
    // `a generation for`, `a generation if` and `a generation in a digital block` left this table when generics T77 and T80 typed
    // and lowered generation (`types_generation`).
    // a generic function held by a `let` left this table when phase 6 typed it as a function value: one no call instantiates
    // is `E0181` (`types_values::an_unsupported_form_does_not_hide_an_independent_error`).
    // `a resolved nature` left this table when resolved-nets T16 typed it (`types_natures::an_impl_resolve_makes_a_discrete_nature_resolved`); the elaborator still refuses it by name (`elab_unlowered`) until T18.
    // `a bundle` left this table when resolved-nets-bundles T6 typed it (`types_bundles`).
    // `others()` on a one-driver carrier left this table when resolved-nets T3 typed it (`types_natures::others_on_a_one_driver_carrier_is_e0224`).
    // `settle` left this table when unknown-semantics-events T5 typed it (`types_events::settle_is_an_event_in_every_event_position`).
    // `delay`, `noise`, `ddx` and `simparam` left this table when analog-operators T22 and T23 typed them (`types_analog_operators`).
    // `bound_step`, `freq()` and `analysis(Dc | Transient | Ac | Noise)` left this table when
    // FIX-09 to FIX-11 typed them (`types_analog::frequency_analysis_kinds_and_bound_step_type`).
    // a template left this table when generics T84 typed it as a value (`types_templates::a_template_is_a_value_of_its_modules_type`).
    // re-pinned by mcu-cosim T3: the refusal names the ABI string, since `"cosim"` runs and `"osdi"` alone is refused (EXT-10)
    Row { construct: "an extern module", source: "#[link(\"x.osdi\", model = \"x\")]\nextern \"osdi\" module X(a: Electrical) { }\nmodule Top(a: Electrical) { let x = X(a); }", names: "`extern \"osdi\" module`" },
];

impl Row {
    /// The source of the row after `NODE`, and the diagnostics of checking it, which must not check clean.
    fn check(&self) -> (String, Vec<DesignDiagnostic>) {
        let src = format!("{NODE}{}", self.source);
        let design = Design::builder().source("top.msl", &src).build();
        assert!(design.diagnostics().is_empty(), "{}: the source must parse and resolve: {:?}\n{src}", self.construct, design.diagnostics().iter().map(|d| (&d.diagnostic.code, &d.diagnostic.message)).collect::<Vec<_>>());
        match Types::check(&design, "Top") {
            Ok(_) => panic!("{}: expected a P0001, the check passed\n{src}", self.construct),
            Err(d) => (src, d),
        }
    }
}

#[test]
fn what_stays_outside_is_p0001_by_name() {
    // DIG-07 AC 1: each construct is one `P0001` that names it, at the construct.
    for row in ROWS {
        let (src, d) = row.check();
        assert_eq!(d.len(), 1, "{}: one diagnostic per construct, got {:?}\n{src}", row.construct, d.iter().map(|d| (&d.diagnostic.code, &d.diagnostic.message)).collect::<Vec<_>>());
        assert_eq!(d[0].diagnostic.code, "P0001", "{}: {}", row.construct, d[0].diagnostic.message);
        assert!(d[0].diagnostic.message.contains(row.names), "{}: `{}` does not name `{}`", row.construct, d[0].diagnostic.message, row.names);
        let span = d[0].diagnostic.span();
        assert!(span.end > span.start && span.end <= src.len(), "{}: a span of the construct", row.construct);
    }
}

#[test]
fn the_buck_type_checks_with_no_diagnostic() {
    // DIG-07 AC 3: `Buck` of the flagship package, every module, function and constant it reaches,
    // the stdlib items among them, checks with no diagnostic.
    // The inductor reads the flow of a branch it drives with a potential (`flux(phi) +> l * i(p, n)`),
    // which is a value; the flow of a branch the module does not drive so is a value to the checker, and the elaborator refuses it (GAPS L73).
    let rl = format!("{NODE}module Top(p: E, n: E) {{ signal phi: Flux; l: f64 = 1u; }}\nanalog for Top {{ flux(phi) +> l * i(p, n); v(p, n) +> ddt(phi) + 2.0 * i(p, n); }}");
    let design = Design::builder().source("top.msl", &rl).build();
    assert!(Types::check(&design, "Top").is_ok(), "the flow of a potential branch is a value");
    let other = format!("{NODE}module Top(p: E, n: E) {{ }}\nanalog for Top {{ v(p, n) +> 2.0 * i(p, gnd); }}");
    let design = Design::builder().source("top.msl", &other).build();
    assert!(Types::check(&design, "Top").is_ok(), "the flow of another branch is a value to the checker (spec-closure T66)");
    let design = BuckSource::design();
    assert!(design.diagnostics().is_empty(), "the package must parse and resolve: {:?}", design.diagnostics().iter().map(|d| (&d.diagnostic.code, &d.diagnostic.message)).collect::<Vec<_>>());
    match Types::check(&design, "Buck") {
        Ok(types) => {
            let names: Vec<String> = types.reached().iter().filter_map(|d| design.declaration_data(*d).name.as_ref().map(|n| n.text.clone())).collect();
            for module in ["Buck", "Controller", "PowerStage", "Sensing", "Supervisor", "Dpwm", "Pid", "RefRamp", "SetpointReg", "Adc", "PowerSwitch", "GateDriver", "Load", "A2D", "transition", "above", "init", "Never", "log", "require"] {
                assert!(names.iter().any(|n| n == module), "`{module}` is reached from Buck: {names:?}");
            }
        }
        Err(d) => {
            let files = design.files();
            let lines: Vec<String> = d
                .iter()
                .map(|d| {
                    let file = &files[d.file.0 as usize];
                    let span = d.diagnostic.span();
                    let line = file.text()[..span.start.min(file.text().len())].lines().count().max(1);
                    format!("{}:{line}: {} {} `{}`", file.name(), d.diagnostic.code, d.diagnostic.message, file.text().get(span.range()).unwrap_or("?"))
                })
                .collect();
            panic!("Buck does not type-check:\n{}", lines.join("\n"));
        }
    }
}
