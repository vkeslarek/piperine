//! The entry point, reach and determinism of `piperine_language::types`: what
//! `Types::check` returns for a design with diagnostics, for an unknown top, for the same
//! design twice, and for a `const` read by several expressions. The M1 corpus joins later.


use piperine_ir::ValueMethod;
use piperine_language::pom::{DeclarationKind, Design, Reflect};
use piperine_language::types::{CheckedType, Types};
use piperine_language_fixtures::pom::PomSource;

#[test]
fn a_design_with_diagnostics_gives_them_back() {
    let design = PomSource::with_core("module Top() { x: f64 = ; }");
    assert!(!design.diagnostics().is_empty(), "the source must hold a diagnostic");
    let err = Types::check(&design, "Top").expect_err("no table for a design with diagnostics");
    assert_eq!(err, design.diagnostics().to_vec());
    assert_eq!(err.len(), PomSource::codes(&design).len());
}

#[test]
fn an_unknown_top_is_one_diagnostic() {
    let design = PomSource::with_core("module Top() { }");
    assert!(design.diagnostics().is_empty());
    let err = Types::check(&design, "Missing").expect_err("no such module");
    assert_eq!(err.len(), 1);
    assert!(err[0].diagnostic.message.contains("Missing"), "{}", err[0].diagnostic.message);
    assert_eq!(err[0].diagnostic.code, "P0003", "an unknown top has the compiler-owned code P0003");

    // A module of the standard library is not a module of the root crate.
    let design = Design::builder().std_source("lib.msl", "pub mod prelude;\npub module Lib() { }\n").std_source("prelude.msl", "").source("top.msl", "module Top() { }").build();
    let err = Types::check(&design, "Lib").expect_err("a std module is no top");
    assert_eq!(err.len(), 1);
    assert!(err[0].diagnostic.message.contains("Lib"));
    assert_eq!(err[0].diagnostic.code, "P0003");
}

const SHARED: &str = "const K: f64 = 2.0;\nmodule Top() { }\nanalog for Top { let a = K; let b = a; }";

#[test]
fn checking_twice_gives_equal_tables() {
    let design = PomSource::with_core(SHARED);
    assert!(design.diagnostics().is_empty(), "{:?}", PomSource::codes(&design));
    let first = Types::check(&design, "Top").expect("the source is in the subset");
    let second = Types::check(&design, "Top").expect("the source is in the subset");
    assert_eq!(first, second);
    assert!(!first.reached().is_empty());
}

#[test]
fn a_const_is_typed_once_by_its_declared_type() {
    let design = PomSource::with_core(SHARED);
    let types = Types::check(&design, "Top").expect("the source is in the subset");
    let top = design.module("Top").unwrap().declaration().id();
    let konst = design.find("K").expect("the const").id();
    // Reached in first-reach order: the top, then what its body reads, each once.
    assert_eq!(types.reached().iter().filter(|d| **d == konst).count(), 1);
    assert_eq!(types.reached()[0], top);
    // Its initializer is typed by the declared type.
    let DeclarationKind::Const(data) = &design.declaration_data(konst).kind else { panic!("K is a const") };
    assert_eq!(types.value_type(data.value.expect("a value")), Some(&CheckedType::F64));

    // However many readers it has, a bad initializer is reported once.
    let design = PomSource::with_core("const K: f64 = true;\nmodule Top() { }\nanalog for Top { let a = K; let b = K; }");
    let err = Types::check(&design, "Top").expect_err("a bool initializer of an f64 const");
    assert_eq!(err.len(), 1, "{err:?}");
}

// ---- the M1 corpus (TYP-01, TYP-06) --------------------------------------------------------

use std::collections::BTreeSet;

use piperine_language::pom::{CallClass, DeclarationId, BodyExpressionId, BodyExpressionKind};
use piperine_language_fixtures::twin::TwinSource;

/// The six twins of `tests/e2e/twins/` and the module each places.
const TWINS: &[(&str, &str)] = &[("divider", "Divider"), ("diode_iv", "DiodeIv"), ("diode_series", "DiodeSeries"), ("ac_rc", "AcRc"), ("tran_rc", "TranRc"), ("isrc_r", "IsrcR")];

/// The declarations under one declaration of a design.
struct DeclarationTree;

impl DeclarationTree {
    /// A declaration and everything under it, with the behavior blocks bound to a module. The functions of an `impl` are not
    /// under it: one is reached on its own, and the `impl` comes along with it (`Checker::reach`), so the `impl` of `Option`'s
    /// methods that a twin's `unwrap_or` reaches holds the bodies of the methods it does not call.
    fn with_descendants(design: &Design, decl: DeclarationId, out: &mut BTreeSet<DeclarationId>) {
        if !out.insert(decl) {
            return;
        }
        let data = design.declaration_data(decl);
        let in_impl = matches!(data.kind, DeclarationKind::Impl(_));
        for child in data.children.iter().filter(|child| !(in_impl && matches!(design.declaration_data(**child).kind, DeclarationKind::Fn(_)))) {
            DeclarationTree::with_descendants(design, *child, out);
        }
        if let DeclarationKind::Module(m) = &data.kind {
            for behavior in &m.behaviors {
                DeclarationTree::with_descendants(design, *behavior, out);
            }
        }
    }
}

#[test]
fn the_reachable_set_of_a_twin_is_typed() {
    for (file, top) in TWINS {
        let design = TwinSource::design(file);
        assert!(design.diagnostics().is_empty(), "{file}: {:?}", design.diagnostics().iter().map(|d| (&d.diagnostic.code, &d.diagnostic.message)).collect::<Vec<_>>());
        let types = Types::check(&design, top).unwrap_or_else(|d| panic!("{file}: {:?}", d.iter().map(|d| (&d.diagnostic.code, &d.diagnostic.message)).collect::<Vec<_>>()));

        // Every expression owned by a reached declaration has a type, but the name a probe or a
        // core primitive is called through: that is a name, not a value.
        let mut owned = BTreeSet::new();
        for decl in types.reached() {
            DeclarationTree::with_descendants(&design, *decl, &mut owned);
        }
        let mut names = BTreeSet::new();
        for i in 0..design.expression_count() {
            if let BodyExpressionKind::Call { callee, class, .. } = &design.expression_node(BodyExpressionId(i as u32)).kind {
                let by_name = design.call_is_probe(BodyExpressionId(i as u32)) || matches!(class, CallClass::Instance { module: None, .. }) || types.core_item(BodyExpressionId(i as u32)).is_some();
                if by_name {
                    names.insert(*callee);
                }
            }
        }
        let mut typed = 0;
        for i in 0..design.expression_count() {
            let expr = BodyExpressionId(i as u32);
            if !owned.contains(&design.expression_node(expr).owner) || names.contains(&expr) {
                continue;
            }
            assert!(types.value_type(expr).is_some(), "{file}: no type for the expression at {:?}: {:?}", design.expression_node(expr).span, design.expression_node(expr).kind);
            typed += 1;
        }
        assert!(typed > 0, "{file}: the reachable set holds expressions");
    }

    // The diode's own expressions: the method call is resolved, the limiter closure is typed.
    let design = TwinSource::design("diode_iv");
    let types = Types::check(&design, "DiodeIv").expect("the diode twin");
    let exp = (0..design.expression_count()).map(|i| BodyExpressionId(i as u32)).find(|e| matches!(&design.expression_node(*e).kind, BodyExpressionKind::MethodCall { method, .. } if method.text == "exp")).expect("`.exp()` of the diode");
    assert_eq!(types.method(exp), Some(piperine_language::types::CalleeMethod::Numeric(ValueMethod::Exp)));
    assert_eq!(types.value_type(exp), Some(&CheckedType::F64));

    // For `DiodeIv` the reachable set is the three devices, the two library items they call, the
    // constants those read, the `omitted` of `std`'s `impl<T> Omittable for T?` that an `Option`
    // argument left out takes its value from (§3.2.2; re-pinned by T170, which made the value of a
    // left-out parameter that function), and the `lift` of `std`'s `impl<T> Lift<T> for T?` that a `T`
    // passed for an `Option` parameter is passed through (§3.2.3; re-pinned by T171, which made that
    // `Some` a lift), and the `unwrap_or` of `std`'s `impl<T> Option<T>` that `temperature().unwrap_or(..)` calls (re-pinned by
    // T250, C148: the method runs its MSL body, where it was the lowering's own row of the `Option` pair).
    let names: Vec<&str> = types.reached().iter().filter_map(|d| design.declaration_data(*d).name.as_ref().map(|n| n.text.as_str())).collect();
    assert_eq!(names, ["DiodeIv", "Vsource", "Resistor", "Diode", "omitted", "vt", "unwrap_or", "AMBIENT_TEMPERATURE", "pnjlim", "lift", "BOLTZMANN_CONSTANT", "ELEMENTARY_CHARGE"]);
}

#[test]
fn the_design_is_unchanged_by_the_check() {
    for (file, top) in TWINS {
        let design = TwinSource::design(file);
        let before = design.dump();
        Types::check(&design, top).unwrap_or_else(|d| panic!("{file}: {:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>()));
        assert_eq!(before, design.dump(), "{file}: the POM is read, never written");
    }
}

#[test]
fn every_diagnostic_has_a_span_and_a_code() {
    // One source per rule of the feature, covering every code the checker raises.
    let natures = "nature E; impl Potential<Voltage> for E { const UNITS: str = \"V\"; const ABSTOL: f64 = 1u; } impl Flow<Current> for E { const UNITS: str = \"A\"; const ABSTOL: f64 = 1p; }\nnature T; impl Potential<Temperature> for T { const UNITS: str = \"K\"; const ABSTOL: f64 = 1m; } impl Flow<Power> for T { const UNITS: str = \"W\"; const ABSTOL: f64 = 1n; }\nmodule Resistor(p: E, n: E) { r: f64; }\n";
    let bodies = [
        "module Top() { a: f64 = true; }",
        "module Top() { a: f64 = 1.0 where 1.0; }",
        "module Top() { signal s: E = true; }",
        "module Top(a: E) { let r = Resistor { r: 1.0 }(a); }",
        "module Top(a: E, t: T) { let r = Resistor { r: 1.0 }(a, t); }",
        "module Top(a: E, t: T) { }\nanalog for Top { let x = v(a, t); }",
        "module Top(a: E) { }\nanalog for Top { let x = 1.0; x +> 1.0; }",
        "module Top(a: E) { }\nanalog for Top { v(a) +> true; }",
        "fn f(x: f64) -> f64 { noise(x, None) }\nmodule Top() { }\nanalog for Top { let y = f(1.0); }",
        "module Top() { }\nanalog for Top { let m = match \"a\" { 1 => 1.0, _ => 2.0 }; }",
    ];
    for body in bodies {
        let src = format!("{natures}{body}");
        let design = PomSource::with_core(&src);
        assert!(design.diagnostics().is_empty(), "{:?}\n{src}", PomSource::codes(&design));
        let err = Types::check(&design, "Top").expect_err("the source holds a mistake");
        assert!(!err.is_empty());
        for d in &err {
            let code: &str = &d.diagnostic.code;
            assert!(code.len() == 5 && (code.starts_with('E') || code.starts_with('P')) && code[1..].bytes().all(|b| b.is_ascii_digit()), "a code: {code}");
            let span = d.diagnostic.span();
            assert!(span.end > span.start && span.end <= src.len(), "a non-empty span inside the source: {span:?} in\n{src}");
        }
    }
    // The unknown top has a code and no span to point at: the start of the first file.
    let err = Types::check(&PomSource::with_core("module Top() { }"), "Nope").expect_err("no such top");
    assert_eq!(err[0].diagnostic.code, "P0003");
}
