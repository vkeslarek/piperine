//! Scope: the buck-converter example (`examples/buck`) elaborated from source.
//! Each module `ir-rust` transcribed by hand prints as its fixture
//! (`crates/piperine-ir/tests/golden/buck/*.txt`, never edited) except the differences named in
//! this file, one constant each; `Buck` elaborates with no diagnostic, an empty `check()` and the
//! structural print pinned in `tests/fixtures/elab/buck.txt`.


use piperine_ir::Ir;
use piperine_language_fixtures::buck::BuckSource;
use piperine_language_fixtures::elaboration::SourceElaboration;

/// The buck converter elaborated to an IR.
struct BuckElaboration;

impl BuckElaboration {
    fn buck_ir() -> Ir {
        let design = BuckSource::library_design();
        assert!(design.diagnostics().is_empty(), "{:?}", SourceElaboration::codes(design.diagnostics()));
        piperine_language::elaboration::Elaborator::new(&design).run("Buck").unwrap_or_else(|e| panic!("{:?}", SourceElaboration::codes(&e)))
    }
}

/// Compares an elaborated print with a hand fixture, naming each listed difference once.
struct FixtureComparison;

impl FixtureComparison {
    /// The lines of the item of a print whose header line is `header` (`body Osc`, `fn name(..`): the
    /// header and the indented lines under it.
    fn item(print: &str, header: &str) -> Vec<String> {
        let mut lines = print.lines().skip_while(|l| !l.starts_with(header));
        let first = lines.next().unwrap_or_else(|| panic!("no `{header}` in:\n{print}"));
        std::iter::once(first).chain(lines.take_while(|l| l.starts_with("  "))).map(str::to_string).collect()
    }

    /// The first difference listed in the `ir-rust` rulings (ruling 2, A7): the fixtures guard a `rise` with
    /// a read of `c`; the source gives the stdlib's form over the previous value (`!c.prev() && c`, D9).
    fn standard_library_rise_guard(carrier: &str) -> (String, String) {
        (format!("guard {carrier}"), format!("guard ((!{carrier}.prev()) && {carrier})"))
    }

    /// Replace `from` by `to` in `lines`, which must hold `from` exactly once: a listed difference is
    /// one place, never a blanket rewrite.
    fn replace_once(lines: &[String], (from, to): &(String, String)) -> Vec<String> {
        let hits = lines.iter().filter(|l| l.contains(from.as_str())).count();
        assert_eq!(hits, 1, "the listed difference `{from}` must occur in exactly one line:\n{}", lines.join("\n"));
        lines.iter().map(|l| l.replacen(from.as_str(), to, 1)).collect()
    }

    fn pair(difference: (&str, &str)) -> (String, String) {
        (difference.0.to_string(), difference.1.to_string())
    }

    fn assert_same(case: &str, expected: &[String], actual: &[String]) {
        assert_eq!(expected, actual, "{case}: the elaborated print differs from the fixture\n--- fixture\n{}\n--- elaborated\n{}", expected.join("\n"), actual.join("\n"));
    }

    /// Remove each listed line from `lines`, asserting it is present exactly once.
    fn without(lines: &[String], extras: &[Extra]) -> Vec<String> {
        let mut out = lines.to_vec();
        for Extra(line) in extras {
            let hits = out.iter().filter(|l| l.as_str() == *line).count();
            assert_eq!(hits, 1, "the listed item `{line}` must be present exactly once:\n{}", lines.join("\n"));
            out.retain(|l| l != line);
        }
        out
    }
}

/// The second: `Dpwm` lowers `N_PERIOD - 1` and `N_PERIOD - DEAD_COUNTS` as written over the constants' values, where the
/// fixture writes the folded numbers. A reaction asks no known value, so no value the elaborator could compute takes the
/// place of an operator (P3.3); `Pid`'s `DUTY_MAX as i32`, once folded, is the fixture's cast since.
const DPWM_RESIDUALS: [(&str, &str); 2] = [("(count == 399u9)", "(count == (400u9 - 1u9))"), ("(next < 396u9)", "(next < (400u9 - 4u9))")];

/// The one difference of `GateDriver`: its delayed definitions give no value to its `out` ports, so each writes its
/// initial value (§3.3.4) and the fixture, the earlier transcription, has none.
const GATE_DRIVER_INITIAL_VALUES: [(&str, &str); 2] = [("carrier hs_gate: bool out", "carrier hs_gate: bool out init false"), ("carrier ls_gate: bool out", "carrier ls_gate: bool out init false")];

#[test]
fn six_slice_bodies_equal_their_hand_built_fixtures() {
    // DIG-14 AC 1, C128. Osc prints exactly and GateDriver by its two initial values; the others differ by the rise guard
    // (SetpointReg `wr`, RefRamp `tick`, Adc `sample`, Pid `tick`).
    let ir = BuckElaboration::buck_ir();
    let print = ir.print_structural();
    let pid = vec![FixtureComparison::standard_library_rise_guard("tick")];
    let integer_pid_source = format!("{}\n{}", BuckSource::spec(), BuckSource::module_with_digital(BuckSource::INTEGER_CONTROL, "Pid"));
    let integer_pid = SourceElaboration::ir(&integer_pid_source, "Pid").print_structural();
    let cases: [(&str, &str, Vec<(String, String)>); 6] = [
        ("osc", "Osc", vec![]),
        ("gate_driver", "GateDriver", GATE_DRIVER_INITIAL_VALUES.map(FixtureComparison::pair).to_vec()),
        ("setpoint_reg", "SetpointReg", vec![FixtureComparison::standard_library_rise_guard("wr")]),
        ("ref_ramp", "RefRamp", vec![FixtureComparison::standard_library_rise_guard("tick")]),
        ("adc", "Adc", vec![FixtureComparison::standard_library_rise_guard("sample")]),
        ("pid", "Pid", pid),
    ];
    for (file, body, differences) in cases {
        let header = format!("body {body}");
        let mut expected = FixtureComparison::item(&BuckSource::golden(file), &header);
        // the fixture of `Pid` is the integer compensator, which the package writes in fixed point (FIX-01)
        let elaborated = if body == "Pid" { &integer_pid } else { &print };
        for difference in &differences {
            expected = FixtureComparison::replace_once(&expected, difference);
        }
        FixtureComparison::assert_same(body, &expected, &FixtureComparison::item(elaborated, &header));
    }
}

/// An item the source has and the fixture has not, a line of the body print.
struct Extra(&'static str);

#[test]
fn dpwm_and_analog_to_digital_differ_only_as_listed() {
    // DIG-14 AC 2, C129.
    let ir = BuckElaboration::buck_ir();
    let print = ir.print_structural();

    // Dpwm adds the `Never` monitor the source places (child, its carrier, the drive of that
    // carrier); its reaction equals the fixture's, the rise guard of `clk` and the two residuals of `DPWM_RESIDUALS` apart.
    let dpwm_extras = [
        Extra("  carrier no_shoot_through.bad: bool signal"),
        Extra("  child no_shoot_through: Never  nodes ()  params ()  carriers (clk, no_shoot_through.bad)"),
        Extra("  drive no_shoot_through.bad = (hs & ls)"),
    ];
    let elaborated = FixtureComparison::item(&print, "body Dpwm");
    let mut expected = FixtureComparison::replace_once(&FixtureComparison::item(&BuckSource::golden("dpwm"), "body Dpwm"), &FixtureComparison::standard_library_rise_guard("clk"));
    for difference in DPWM_RESIDUALS {
        expected = FixtureComparison::replace_once(&expected, &FixtureComparison::pair(difference));
    }
    FixtureComparison::assert_same("Dpwm", &expected, &FixtureComparison::without(&elaborated, &dpwm_extras));
    // Its two functions are the fixture's.
    FixtureComparison::assert_same("dithered_width", &FixtureComparison::item(&BuckSource::golden("dpwm"), "fn dithered_width"), &FixtureComparison::item(&print, "fn dithered_width"));
    FixtureComparison::assert_same("rev3", &FixtureComparison::item(&BuckSource::golden("dpwm"), "fn rev3"), &FixtureComparison::item(&print, "fn rev3"));

    // A2D (the fixture `comparator`) adds the four operators and the `init` of each `above`: two signals and an event for
    // each, numbered after the cross, so the second cross is E2 where the fixture has E1. Each
    // `above` is one reaction on both its events (FIX-13: `cross(e) || (init() && e > 0.0)` is a
    // head split per disjunct), its body under the `fired` guard, where the fixture has one
    // reaction per cross and no `init`. The two values the crossings watch are explicit nodes the host reads by name,
    // each bound once (T777) by the `analog` block, which every solve evaluates (§10 rule 10).
    let a2d_extras = [
        Extra("  observable \"rising\" Signal Tracked = rising"),
        Extra("  observable \"falling\" Signal Tracked = falling"),
        Extra("  local falling: f64"),
        Extra("  local rising: f64"),
        Extra("  analog"),
        Extra("    let rising = ((probe(a, gnd) - vth) - (hyst / 2.0))"),
        Extra("    let falling = ((vth - (hyst / 2.0)) - probe(a, gnd))"),
        Extra("  carrier above#[0].init#[0].up: bool signal init true"),
        Extra("  carrier above#[1].init#[0].up: bool signal init true"),
        Extra("  hoisted above#[0]: above"),
        Extra("  hoisted above#[0].init#[0]: init"),
        Extra("  hoisted above#[1]: above"),
        Extra("  hoisted above#[1].init#[0]: init"),
        Extra("  event E1 changed above#[0].init#[0].up"),
        Extra("  event E3 changed above#[1].init#[0].up"),
        Extra("  reaction R0 on (E0, E1)"),
        Extra("    if (fired(E0) || (fired(E1) && (((probe(a, gnd) - vth) - (hyst / 2.0)) > 0.0))) { d <- true } else { () }"),
        Extra("  reaction R1 on (E2, E3)"),
        Extra("    if (fired(E2) || (fired(E3) && (((vth - (hyst / 2.0)) - probe(a, gnd)) > 0.0))) { d <- false } else { () }"),
    ];
    let fixture_reactions = [Extra("  reaction R0 on (E0)"), Extra("    d <- true"), Extra("  reaction R1 on (E1)"), Extra("    d <- false")];
    let mut survivors = FixtureComparison::without(&FixtureComparison::item(&print, "body A2D"), &a2d_extras);
    survivors = survivors.iter().map(|l| if l.starts_with("  event E2 cross") { l.replacen("  event E2 cross", "  event E1 cross", 1) } else { l.clone() }).collect();
    FixtureComparison::assert_same("A2D", &FixtureComparison::without(&FixtureComparison::item(&BuckSource::golden("comparator"), "body A2D"), &fixture_reactions), &survivors);
}

#[test]
fn the_buck_elaborates_with_no_diagnostic_and_a_sound_ir() {
    // DIG-15 AC 1, C143: 22 bodies, the 20 modules of the package and the stdlib's `A2D` and
    // `Never`; `transition`, `above` and `init` are hoisted and have none.
    let design = BuckSource::library_design();
    assert!(design.diagnostics().is_empty(), "{:?}", SourceElaboration::codes(design.diagnostics()));
    let ir = piperine_language::elaboration::Elaborator::new(&design).run("Buck").unwrap_or_else(|e| panic!("{:?}", SourceElaboration::codes(&e)));
    assert!(ir.check().is_empty(), "{:?}", ir.check());
    let mut names: Vec<&str> = ir.bodies().map(|b| b.name()).collect();
    names.sort_unstable();
    assert_eq!(names.len(), 22, "{names:?}");
    for hoisted in ["transition", "above", "init"] {
        assert!(!names.contains(&hoisted), "{hoisted} is hoisted and has no body");
    }
    for stdlib in ["A2D", "Never"] {
        assert!(names.contains(&stdlib), "{stdlib}");
    }
}

#[test]
fn the_buck_ir_is_pinned() {
    // DIG-15 AC 2, C144.
    let path = format!("{}/tests/fixtures/elab/buck.txt", env!("CARGO_MANIFEST_DIR"));
    let golden = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    assert_eq!(BuckElaboration::buck_ir().print_structural(), golden, "the elaborated Buck differs from tests/fixtures/elab/buck.txt");
}
