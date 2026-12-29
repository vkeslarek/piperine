//! Modules, params, nodes and placements of `piperine_language::types`: params of `f64` and
//! `bool` with their defaults and `where`, ports and signals as nodes of a conservative nature,
//! `gnd`, node initial values, and the checks on a placement (count, nature, param values). Every
//! source declares its own natures: the support design has an empty standard library.


use piperine_language::pom::{DeclarationId, DesignDiagnostic, Reflect};
use piperine_language::types::{Callee, CheckedType, Types};
use piperine_language_fixtures::pom::PomSource;
use piperine_language_fixtures::checked::CheckedSource;

const NATURES: &str = "nature E; impl Potential<Voltage> for E { const UNITS: str = \"V\"; const ABSTOL: f64 = 1u; } impl Flow<Current> for E { const UNITS: str = \"A\"; const ABSTOL: f64 = 1p; }\n\
nature T; impl Potential<Temperature> for T { const UNITS: str = \"K\"; const ABSTOL: f64 = 1m; } impl Flow<Power> for T { const UNITS: str = \"W\"; const ABSTOL: f64 = 1n; }\n\
module Resistor(p: E, n: E) { r: f64; }\n";

/// The sources of modules over the natures of `NATURES`, checked from `Top`.
struct NatureSource;

impl NatureSource {
    /// The diagnostics of checking `Top` in `NATURES` followed by `body`, and the source.
    fn diagnostics(body: &str) -> (String, Vec<DesignDiagnostic>) {
        let src = format!("{NATURES}{body}");
        let design = CheckedSource::design_of(&src);
        let err = Types::check(&design, "Top").expect_err("expected diagnostics");
        (src, err)
    }

    /// The diagnostics of checking every item of `NATURES` followed by `body`, placed or not, and the source.
    fn model_diagnostics(body: &str) -> (String, Vec<DesignDiagnostic>) {
        let src = format!("{NATURES}{body}");
        let err = Types::check_model(&CheckedSource::design_of(&src)).expect_err("expected diagnostics");
        (src, err)
    }
}

#[test]
fn params_are_f64_or_bool() {
    let src = format!("{NATURES}module Top() {{ a: f64 = 1.0; b: bool = true; }}");
    let design = CheckedSource::design_of(&src);
    let types = Types::check(&design, "Top").expect("f64 and bool params are in the subset");
    assert_eq!(types.value_type(CheckedSource::expression_of(&design, &src, "1.0")), Some(&CheckedType::F64));
    assert_eq!(types.value_type(CheckedSource::expression_of(&design, &src, "true")), Some(&CheckedType::Bool));

    // An integer, enum or `Option` param is accepted since params-and-io T30
    // (`integer_enum_and_option_params_type_check`); a `str` param is an elaboration value and checks (§8.1.19); an `Event`
    // is no value type a param may hold (§8.1.15), `E0180`.
    let design = CheckedSource::design_of(&format!("{NATURES}module Top() {{ a: str; }}"));
    Types::check(&design, "Top").expect("a `str` param is an elaboration value");
    for ty in ["Event"] {
        let (src, d) = NatureSource::diagnostics(&format!("module Top() {{ a: {ty}; }}"));
        assert_eq!(CheckedSource::codes(&d), ["E0180"], "{ty}");
        assert!(CheckedSource::snippet(&src, &d[0]).starts_with(ty.split('<').next().unwrap_or(ty)), "{ty}: {}", CheckedSource::snippet(&src, &d[0]));
    }
}

#[test]
fn a_default_of_the_wrong_type_is_rejected() {
    let (src, d) = NatureSource::diagnostics("module Top() { a: f64 = true; }");
    assert_eq!(CheckedSource::codes(&d), ["E0180"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "true");
    let message = &d[0].diagnostic.message;
    assert!(message.contains("f64") && message.contains("bool"), "{message}");

    let (src, d) = NatureSource::diagnostics("module Top() { a: bool = 1.0; }");
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "1.0");
}

#[test]
fn a_where_that_is_not_bool_is_e0318() {
    let (src, d) = NatureSource::diagnostics("module Top() { a: f64 = 1.0 where a + 1.0; }");
    assert_eq!(CheckedSource::codes(&d), ["E0318"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "a + 1.0");

    // A `bool` condition checks.
    let src = format!("{NATURES}module Top() {{ a: f64 = 1.0 where a > 0.0; }}");
    let design = CheckedSource::design_of(&src);
    Types::check(&design, "Top").expect("a bool where");
}

#[test]
fn ports_and_signals_are_nodes_and_gnd_fits_any() {
    let src = format!("{NATURES}module Top(a: E, b: T) {{ signal s: E; let r1 = Resistor {{ r: 1.0 }}(a, gnd); let r2 = Resistor {{ r: 1.0 }}(s, gnd); }}");
    let design = CheckedSource::design_of(&src);
    let types = Types::check(&design, "Top").expect("ports, signals and gnd are nodes");
    let nature = design.find("E").expect("nature E").id();
    assert_eq!(types.value_type(CheckedSource::expression_of(&design, &src, "a")), Some(&CheckedType::Node(nature)));
    assert_eq!(types.value_type(CheckedSource::expression_of(&design, &src, "s")), Some(&CheckedType::Node(nature)));
    assert_eq!(types.value_type(CheckedSource::expression_of(&design, &src, "gnd")), Some(&CheckedType::AnyNode));
    // `gnd` fits a node of the other nature as well.
    let src = format!("{NATURES}module Top(b: T) {{ let r1 = Resistor {{ r: 1.0 }}(gnd, gnd); }}");
    let design = CheckedSource::design_of(&src);
    Types::check(&design, "Top").expect("gnd of any nature");

    // A discrete nature is a carrier, not a node: its port takes a direction (`E0310`, §8.1.5; the
    // carriers of a project's nature are `types_natures.rs`). A value type in the list of a module with
    // no result is `E0324` (CALL-06 AC 1).
    let (_, d) = NatureSource::diagnostics("nature Bit2; impl Discrete<bool> for Bit2 {}\nmodule Top(a: Bit2) { }");
    assert_eq!(CheckedSource::codes(&d), ["E0310"]);
    let (_, d) = NatureSource::diagnostics("module Top(a: str) { }");
    assert_eq!(CheckedSource::codes(&d), ["E0324"]);
}

#[test]
fn a_node_initial_value_that_is_not_f64_is_e0210() {
    let (src, d) = NatureSource::diagnostics("module Top() { signal s: E = true; }");
    assert_eq!(CheckedSource::codes(&d), ["E0210"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "true");

    let src = format!("{NATURES}module Top() {{ signal s: E = 0.5; }}");
    let design = CheckedSource::design_of(&src);
    Types::check(&design, "Top").expect("an f64 initial value");
}

#[test]
fn a_placement_checks_nodes_count_and_params() {
    let src = format!("{NATURES}module Top(a: E, b: E) {{ let r1 = Resistor {{ r: 1k }}(a, b); }}");
    let design = CheckedSource::design_of(&src);
    let types = Types::check(&design, "Top").expect("a well-formed placement");
    let placement = CheckedSource::expression_of(&design, &src, "Resistor { r: 1k }(a, b)");
    let resistor: DeclarationId = design.module("Resistor").expect("Resistor").declaration().id();
    assert_eq!(types.callee(placement), Some(Callee::Module(resistor)));
    assert_eq!(types.value_type(placement), Some(&CheckedType::module(resistor)));
    assert!(types.reached().contains(&resistor));

    // A param of the wrong type: at the value.
    let (src, d) = NatureSource::diagnostics("module Top(a: E, b: E) { let r1 = Resistor { r: true }(a, b); }");
    assert_eq!(CheckedSource::codes(&d), ["E0180"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "true");

    // Too few and too many connections are `E0312`, at the placement.
    for args in ["a", "a, b, b"] {
        let (src, d) = NatureSource::diagnostics(&format!("module Top(a: E, b: E) {{ let r1 = Resistor {{ r: 1k }}({args}); }}"));
        assert_eq!(CheckedSource::codes(&d), ["E0312"], "{args}");
        assert!(CheckedSource::snippet(&src, &d[0]).starts_with("Resistor"), "{}", CheckedSource::snippet(&src, &d[0]));
    }

    // A param the module does not have, and one written twice, are `E0320`: the POM reports
    // them, and a design with diagnostics is given back as it is.
    for block in ["{ q: 1.0 }", "{ r: 1.0, r: 2.0 }"] {
        let src = format!("{NATURES}module Top(a: E, b: E) {{ let r1 = Resistor {block}(a, b); }}");
        let design = PomSource::with_core(&src);
        assert_eq!(PomSource::codes(&design), ["E0320"], "{block}");
        let err = Types::check(&design, "Top").expect_err("a design with diagnostics");
        assert_eq!(CheckedSource::codes(&err), ["E0320"], "{block}");
    }
}

#[test]
fn a_node_of_another_nature_is_e0251() {
    let (src, d) = NatureSource::diagnostics("module Top(a: E, t: T) { let r1 = Resistor { r: 1.0 }(a, t); }");
    assert_eq!(CheckedSource::codes(&d), ["E0251"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "t");

    // A value where a node is wanted is `E0315` (§8.1.11), proved by
    // `an_expression_on_a_carrier_port_that_is_not_in_is_e0315`; no longer a plain mismatch.
    let (src, d) = NatureSource::diagnostics("module Top(a: E) { let r1 = Resistor { r: 1.0 }(a, 1.0); }");
    assert_eq!(CheckedSource::codes(&d), ["E0315"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "1.0");
}

#[test]
fn a_where_on_a_module_or_fn_is_bool() {
    // Part III §8 errors: the `where` after the port list that is not a `bool` const expression.
    let (src, d) = NatureSource::diagnostics("module Top() where 1.0 { }");
    assert_eq!(CheckedSource::codes(&d), ["E0304"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "1.0");

    // Part I §3 rule 8: a `fn` `where` is a boolean const expression over const generics and
    // associated consts only; M1 has neither, so a read of a value parameter is outside it.
    for cond in ["x", "x > 0.0"] {
        let (src, d) = NatureSource::diagnostics(&format!("fn f(x: f64) -> f64 where {cond} {{ x }}\nmodule Top() {{ }}\nanalog for Top {{ let y = f(1.0); }}"));
        assert_eq!(CheckedSource::codes(&d), ["E0188"], "{cond}");
        assert_eq!(CheckedSource::snippet(&src, &d[0]), "x", "{cond}");
    }
    // A `fn` `where` that is not `bool` is a plain mismatch (the specification gives it no code).
    let (src, d) = NatureSource::diagnostics("fn f(x: f64) -> f64 where 1.0 { x }\nmodule Top() { }\nanalog for Top { let y = f(1.0); }");
    assert_eq!(CheckedSource::codes(&d), ["E0180"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "1.0");

    // A `bool` const condition on each checks.
    let src = format!("{NATURES}fn f(x: f64) -> f64 where true {{ x }}\nmodule Top() where true {{ }}\nanalog for Top {{ let y = f(1.0); }}");
    let design = CheckedSource::design_of(&src);
    Types::check(&design, "Top").expect("bool where clauses");
}

#[test]
fn pos02_ac3_module_where_reads_const_generics_params_check() {
    // POS-02 AC 3, row 9: the `where` of a module is checked at instantiation, over const generics and consts: `E0304` for a
    // read later than `param`, written there or reached through a `fn`, with the chain; a `where` over consts checks
    let items = "fn clock() -> f64 { now() }\nconst LIMIT: usize = 4;\n";
    for (body, text) in [("module Top() where now() > 0.0 { }", "now() > 0.0"), ("module Top() where clock() > 0.0 { }", "clock() > 0.0")] {
        let (src, d) = NatureSource::diagnostics(&format!("{items}{body}"));
        assert_eq!(CheckedSource::codes(&d), ["E0304"], "{body}");
        assert_eq!(CheckedSource::snippet(&src, &d[0]), text, "{body}");
        assert!(d[0].diagnostic.message.contains("row 9") && d[0].diagnostic.message.contains("`now`"), "{body}: {}", d[0].diagnostic.message);
    }
    let src = format!("{NATURES}const LIMIT: usize = 4;\nmodule Top<const N: usize>() where N < LIMIT {{ }}");
    let design = CheckedSource::design_of(&src);
    Types::check(&design, "Top").expect("a where over a const generic and a const checks");
}

#[test]
fn a_core_primitive_is_checked_where_it_is_written() {
    // §14 "Allowed in": `ac_stim` stands wherever the module computes a run-time value (SM-23), so a reaction alone refuses it.
    // `noise` is a core module: a placement in a const context is `E0352` (§8.3.4). `limit` is a function over a carrier, whose
    // result reads the solve: the default of a param refuses it as it refuses a probe, `E0321` (§14.7.6).
    // the reaction needs a discrete port, so it is written over the standard library
    let reaction = "module Top(in clk: Bit) { }\ndigital for Top { on clk.rise() { let x = ac_stim(1.0); } }";
    let d = CheckedSource::standard_expected_diagnostics(reaction);
    assert_eq!(CheckedSource::codes(&d), ["E0450"], "{reaction}");
    assert_eq!(CheckedSource::snippet(reaction, &d[0]), "ac_stim(1.0)", "{reaction}");
    for (body, text, code) in [
        ("module Top() { a: f64 = noise(1.0); }", "noise(1.0)", "E0352"),
        ("fn l(n: f64, o: f64) -> f64 { n }\nmodule Top(p: E) { a: f64 = limit(p, l); }", "limit(p, l)", "E0321"),
        // re-pinned: the `where` of a param is row 9 of T1, whose code is `E0318`, reported at the whole condition
        ("module Top() { a: f64 = 1.0 where ac_stim(1.0) > 0.0; }", "ac_stim(1.0) > 0.0", "E0318"),
    ] {
        let (src, d) = NatureSource::diagnostics(body);
        assert_eq!(CheckedSource::codes(&d), [code], "{body}");
        assert_eq!(CheckedSource::snippet(&src, &d[0]), text, "{body}");
    }
    // re-pinned: `noise` in the `where` of a module is a placement where row 9 of T1 admits none and names no code of its own, so it
    // is the row's `E0304`, at the placement, once
    let (src, d) = NatureSource::diagnostics("module Top() where noise(1.0) > 0.0 { }");
    assert_eq!(CheckedSource::codes(&d), ["E0304"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "noise(1.0)");

    // A probe is not allowed in a param default either: re-pinned, the default of a param is row 7 of T1 and a probe reads
    // the solve, so it is `E0321`.
    let (src, d) = NatureSource::diagnostics("module Top(a: E) { x: f64 = v(a); }");
    assert_eq!(CheckedSource::codes(&d), ["E0321"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "v(a)");

    // Where the table allows them they check: `noise` and a probe in a module-body `let`.
    let src = format!("{NATURES}module Top(a: E) {{ let x = noise(1.0); let y = v(a); }}");
    let design = CheckedSource::design_of(&src);
    Types::check(&design, "Top").expect("noise and a probe in a module-body let");
}

#[test]
fn an_environment_function_in_a_const_context_is_e0323() {
    // re-pinned: each position answers with the code of its row of T1 (Appendix B.2.1), at the expression it holds: the default
    // of a param gives `E0323` for an `analysis`-stage read (row 7), the `where` of a param `E0318` (row 9), the `where` of a
    // module `E0304` (row 9) and the initializer of a `const` `E0188` (row 1)
    for (body, text, code) in [
        ("module Top() { t: Option<f64> = temperature(); }", "temperature()", "E0323"),
        ("module Top() { a: f64 = 1.0 where temperature().unwrap_or(1.0) > 0.0; }", "temperature().unwrap_or(1.0) > 0.0", "E0318"),
        ("module Top() where gmin() > 0.0 { }", "gmin() > 0.0", "E0304"),
        ("const T0: f64 = source_scale();\nmodule Top() { a: f64 = T0; }", "source_scale()", "E0188"),
    ] {
        let (src, d) = NatureSource::diagnostics(body);
        assert_eq!(CheckedSource::codes(&d), [code], "{body}");
        assert_eq!(CheckedSource::snippet(&src, &d[0]), text, "{body}");
    }

    // A run-time position takes it: a module-body `let` and an `analog` block.
    let src = format!("{NATURES}module Top() {{ let x = temperature(); }}\nanalog for Top {{ let y = temperature(); }}");
    let design = CheckedSource::design_of(&src);
    Types::check(&design, "Top").expect("the environment at run time");
}

#[test]
fn a_where_that_reads_a_later_param_is_e0318() {
    // FIX-03 AC 1: whatever the two values, a `where` over a param declared after it is E0318.
    for d_value in ["0.0", "5.0"] {
        let body = format!("module Top() {{ c: f64 = 1.0 where c > d; d: f64 = {d_value}; }}");
        let (src, d) = NatureSource::diagnostics(&body);
        assert_eq!(CheckedSource::codes(&d), ["E0318"], "d = {d_value}");
        assert_eq!(CheckedSource::snippet(&src, &d[0]), "d", "d = {d_value}");
        assert!(d[0].diagnostic.message.contains("the param `d`"), "names the later param: {}", d[0].diagnostic.message);
    }
}

#[test]
fn a_where_over_its_own_and_earlier_params_is_accepted() {
    // FIX-03 AC 2.
    let src = format!("{NATURES}module Top() {{ a: f64 = 1.0; c: f64 = 2.0 where c > a && c > 0.0; }}");
    let design = CheckedSource::design_of(&src);
    Types::check(&design, "Top").expect("a where over its own and earlier params");
}

#[test]
fn an_expression_on_a_carrier_port_that_is_not_in_is_e0315() {
    // §8.1.11 (`E0315`): an expression connected to a node port, which is no `in` port of a
    // discrete nature, names the port; a node and `gnd` stay accepted.
    for args in ["2.0 * v(a), gnd", "a, 1.0", "true, gnd"] {
        let (src, d) = NatureSource::diagnostics(&format!("module Top(a: E) {{ let r1 = Resistor {{ r: 1k }}({args}); }}\nanalog for Top {{ }}"));
        assert_eq!(CheckedSource::codes(&d), ["E0315"], "{args}");
        assert!(d[0].diagnostic.message.contains("`p`") || d[0].diagnostic.message.contains("`n`"), "{}", d[0].diagnostic.message);
        assert!(["2.0 * v(a)", "1.0", "true"].contains(&CheckedSource::snippet(&src, &d[0])), "{}", CheckedSource::snippet(&src, &d[0]));
    }
}

#[test]
fn a_default_that_reads_itself_or_a_later_param_is_e0321_in_a_module_never_placed() {
    // §8.1.16: the default is an expression over earlier params, a rule of the module as written: `Cell` has no instance
    let cell = |params: &str| format!("module Cell(a: E) {{ {params} }}\nmodule Top(a: E) {{ }}");
    for (params, at, read) in [
        ("x: f64 = y; y: f64 = 1.0;", "y", "`y`"),
        ("x: f64 = x;", "x", "`x`"),
        ("w: f64 = 1.0; x: f64 = 2.0 * (w + y); y: f64 = 1.0;", "2.0 * (w + y)", "`y`"),
        ("x: f64 = { let t = y; t }; y: f64 = 1.0;", "{ let t = y; t }", "`y`"),
    ] {
        let (src, d) = NatureSource::model_diagnostics(&cell(params));
        assert_eq!(CheckedSource::codes(&d), ["E0321"], "{params}: {:?}", CheckedSource::messages(&d));
        assert_eq!(CheckedSource::snippet(&src, &d[0]), at, "{params}");
        assert!(d[0].diagnostic.message.contains(read), "{params}: {}", d[0].diagnostic.message);
    }
    // an earlier param, and a param of one name of another module bound in a template's block
    let design = CheckedSource::design_of(&format!("{NATURES}{CELLS}{}", cell("x: f64 = 1.0; y: f64 = x + 1.0; part: Other = Other { cs: y }; cs: f64 = 2.0;").replace("module Cell(", "module Holder(")));
    if let Err(found) = Types::check_model(&design) {
        panic!("{:?}", CheckedSource::messages(&found));
    }
}

#[test]
fn an_instance_without_a_result_used_as_a_value_is_e0333() {
    // §8.2.14 (`E0333`): the name of an instance of a module without a result read as a value
    // names the instance.
    let (src, d) = NatureSource::diagnostics("module Top(a: E, b: E) { let r1 = Resistor { r: 1k }(a, b); let q = r1; }");
    assert_eq!(CheckedSource::codes(&d), ["E0333"], "{:?}", d.iter().map(|x| &x.diagnostic.message).collect::<Vec<_>>());
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "r1");
    assert!(d[0].diagnostic.message.contains("`r1`"), "{}", d[0].diagnostic.message);
}

/// Two modules with one param each, and a top with a param of module type `Cell`.
const CELLS: &str = "module Cell(a: E) { cs: f64 = 1.0; }\nmodule Other(a: E) { cs: f64 = 1.0; }\n";

#[test]
fn a_module_typed_param_takes_a_template() {
    // PI-04 AC 1, §8.4.4: a param of module type has a template `Cell { cs: 30.0 }` as its default
    // and as its binding, and `cell(x)` places it, its ports checked like `Cell(x)`
    let src = format!("{NATURES}{CELLS}module Top(x: E) {{ cell: Cell = Cell {{ cs: 30.0 }}; let c1 = cell(x); }}\nmodule Parent(y: E) {{ let t = Top {{ cell: Cell {{ cs: 10.0 }} }}(y); }}");
    let design = CheckedSource::design_of(&src);
    let types = Types::check(&design, "Top").expect("a param of module type, placed through");
    let cell = types.value_type(CheckedSource::expression_of(&design, &src, "Cell { cs: 30.0 }")).cloned();
    assert!(matches!(cell, Some(CheckedType::Module(_))), "the template is typed as its module: {cell:?}");
    // a wrong connection through the param is a port error, as for `Cell(..)`
    let (_, d) = NatureSource::diagnostics(&format!("{CELLS}module Top(x: E, y: E) {{ cell: Cell = Cell {{ cs: 30.0 }}; let c1 = cell(x, y); }}"));
    assert_eq!(CheckedSource::codes(&d), ["E0312"], "the count of connections is the module's");
}

#[test]
fn a_param_block_on_a_placement_through_a_param_is_e0361() {
    // §8.4.4 (CALL-05 AC 1, P5.5): the code `E0361` of the name is retired, a template applied again binds again: `cell(x) { cs: 2.0 }` is `cell { cs: 2.0 }(x)`
    let design = CheckedSource::design_of(&format!("{NATURES}{CELLS}module Top(x: E) {{ cell: Cell = Cell {{ cs: 30.0 }}; let c1 = cell(x) {{ cs: 2.0 }}; }}"));
    if let Err(found) = Types::check(&design, "Top") {
        panic!("{:?}", CheckedSource::codes(&found));
    }
}

#[test]
fn a_template_of_another_module_is_e0180_naming_both() {
    // PI-04 AC 5, Q2 (a): `Other { .. }` bound to a param of type `Cell` names both modules
    let (_, d) = NatureSource::diagnostics(&format!("{CELLS}module Top(x: E) {{ cell: Cell = Other {{ cs: 1.0 }}; let c1 = cell(x); }}"));
    assert_eq!(CheckedSource::codes(&d), ["E0180"]);
    let message = &d[0].diagnostic.message;
    assert!(message.contains("Cell") && message.contains("Other"), "{message}");
}

#[test]
fn integer_enum_and_option_params_type_check() {
    // PI-01 to PI-03 (§8.1.15): `UInt<N>`/`Int<N>`, a unit enum and `Option<T>` are param types,
    // with a default and a `where`, and each binds at a placement.
    let src = format!(
        "{NATURES}#[derive(Repr, PartialEq)]\nenum Mode {{ Fast, Slow }}\n\
         module Child(o: E) {{ n: u8 = 4 where n >= 1; s: i16 = 0 - 3; md: Mode = Mode::Fast; rs: Option<f64>; k: Option<u4> = None; }}\n\
         module Top() {{ signal x: E; let c = Child(x) {{ n: 7, md: Mode::Slow, rs: Some(10.0), k: None }}; }}"
    );
    let design = CheckedSource::design_of(&src);
    if let Err(found) = Types::check(&design, "Top") {
        panic!("{:?}", found.iter().map(|d| (&d.diagnostic.code, &d.diagnostic.message)).collect::<Vec<_>>());
    }
}

#[test]
fn an_option_param_read_as_a_number_is_e0180() {
    // PI-03: an `Option<f64>` is not a number, so a `where` reading it as one is the plain mismatch.
    let (src, d) = NatureSource::diagnostics("module Top() { rs: Option<f64> where rs > 0.0; }");
    assert_eq!(CheckedSource::codes(&d), ["E0180"], "{d:?}");
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "0.0", "the mismatch is at the number compared with the `Option`");
    assert!(d[0].diagnostic.message.contains("Option<f64>"), "names the `Option` type: {}", d[0].diagnostic.message);
}

#[test]
fn a_trailing_option_value_input_passed_by_name_binds_it() {
    // GN-13, GN-28 (§8.1.9, §8.3.7): `M(1.0, y: 2.0)` binds the trailing `Option` input `y` by its name; an input left out
    // is `None`, a name given in any order binds the same port
    let items = "module M(x: f64, y: Option<f64>, z: Option<f64>) -> f64 { x }\n";
    for call in ["M(1.0, y: 2.0)", "M(1.0, z: 3.0, y: 2.0)", "M(1.0, z: 3.0)", "M(1.0, 2.0, z: 3.0)"] {
        let body = format!("{items}module Top() {{ let m = {call}; }}\n");
        let design = CheckedSource::design_of(&format!("{NATURES}{body}"));
        assert!(Types::check(&design, "Top").is_ok(), "{call}: {:?}", Types::check(&design, "Top").err().map(|d| CheckedSource::codes(&d)));
    }
    // the argument is held to the input's type: an `f64` for `Option<f64>` is `Some` of it, a `bool` is not
    let wrong = format!("{items}module Top() {{ let m = M(1.0, y: true); }}\n");
    let (_, found) = NatureSource::diagnostics(&wrong);
    assert!(CheckedSource::codes(&found).iter().any(|code| code == "E0180" || code == "E0432"), "{:?}", CheckedSource::codes(&found));
}

#[test]
fn a_named_connection_that_is_no_trailing_option_input_is_e0140() {
    // §8.1.9: a name that is no port, a required input, or one already given by position is `E0140`; a required input
    // left out is `E0141`
    let items = "module M(x: f64, y: Option<f64>) -> f64 { x }\n";
    // the checker's one binder reports each bad name (§3.2.9; the resolver links the name and judges nothing): no such port,
    // a required input, a name twice
    for call in ["M(1.0, w: 2.0)", "M(y: 2.0, x: 1.0)", "M(1.0, 2.0, y: 3.0)"] {
        let (_, found) = NatureSource::diagnostics(&format!("{items}module Top() {{ let m = {call}; }}\n"));
        assert_eq!(CheckedSource::codes(&found), ["E0140"], "{call}");
    }
    let (_, found) = NatureSource::diagnostics(&format!("{items}module Top() {{ let m = M(y: 2.0); }}\n"));
    assert!(CheckedSource::codes(&found).iter().any(|code| code == "E0141" || code == "E0140"), "{:?}", CheckedSource::codes(&found));
}
