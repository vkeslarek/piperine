//! Scope: the standard library as shipped, read through the POM of the embedded design: which files exist and are embedded, what each namespace declares, that the prelude
//! makes the library visible by its single names, and that the library builds clean (no
//! diagnostic, a sound design, no member slot left unresolved). Every test builds its design from
//! text written in the test or from the embedded library; nothing here restates the library.

use std::collections::BTreeSet;
use std::path::PathBuf;

use piperine_language::pom::{Design, Impl, BodyExpressionKind, LanguageItem, NatureKind, ReflectedReference, Reflect, PomResolution};
use piperine_language::types::Stage;
use piperine_language_fixtures::checked::CheckedSource;
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_language_fixtures::pom::PomSource;
use piperine_language_fixtures::spec_tables::SpecTables;

use crate::on_demand::WholeLibrary;





/// The embedded standard library as a design, and what it declares.
struct StdDesign;

impl StdDesign {
    /// The embedded library under a root file that reaches every namespace of it, so every file is read.
    fn embedded() -> Design {
        Design::builder().source("top.msl", WholeLibrary::top()).build()
    }

    fn codes(design: &Design) -> Vec<String> {
        design.diagnostics().iter().map(|d| d.diagnostic.code.to_string()).collect()
    }

    /// Every `.msl` file under `directory`, at any depth.
    fn msl_files(directory: &std::path::Path) -> Vec<PathBuf> {
        let mut found = Vec::new();
        for entry in std::fs::read_dir(directory).unwrap_or_else(|error| panic!("{}: {error}", directory.display())) {
            let path = entry.expect("a directory entry").path();
            if path.is_dir() {
                found.extend(StdDesign::msl_files(&path));
            } else if path.extension().is_some_and(|extension| extension == "msl") {
                found.push(path);
            }
        }
        found
    }

    fn std_directory() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("std")
    }

    /// The text of the initializer of the constant `std::<path>`.
    fn const_text(design: &Design, path: &str) -> String {
        let decl = design.std_crate().find(path).unwrap_or_else(|| panic!("std declares `{path}`"));
        decl.as_const().and_then(|c| c.value()).unwrap_or_else(|| panic!("`{path}` is a constant with a value")).text().to_string()
    }

    /// The names of the `pub` items of a namespace.
    /// The `pub` named items of the namespace at `namespace` (`core::solve`), its own namespaces aside.
    fn pub_names(design: &Design, namespace: &str) -> BTreeSet<String> {
        let ns = namespace
            .split("::")
            .try_fold(design.std_crate().root(), |at, segment| at.submodules().into_iter().find(|n| n.name() == Some(segment)))
            .unwrap_or_else(|| panic!("std declares the namespace `{namespace}`"));
        ns.items().into_iter().filter(|i| i.is_pub() && i.as_namespace().is_none()).filter_map(|i| i.name().map(str::to_string)).collect()
    }

    /// The names a glob import of `path` brings: the `pub` items of a namespace, or the variants of an enum (`option::Option`).
    fn glob_names(design: &Design, path: &str) -> BTreeSet<String> {
        match design.std_crate().find(path).and_then(|found| found.as_enum()) {
            Some(enumeration) => enumeration.variants().into_iter().filter_map(|variant| variant.name().map(str::to_string)).collect(),
            None => StdDesign::pub_names(design, path),
        }
    }

    /// The name the engine table gives the item `decl`: `impl <type>` for a method of an inherent `impl` (one row for all
    /// the intrinsic methods of the `impl`, §22.12), the item's own name for any other.
    fn engine_name(decl: piperine_language::pom::Declaration<'_>) -> Option<String> {
        match decl.declared_in().and_then(|owner| owner.as_impl()) {
            Some(implementation) => Some(format!("impl {}", implementation.self_value_type().text())),
            None => decl.name().map(str::to_string),
        }
    }

    /// The declarations of `std` named `name` that are written in the file of `namespace`.
    fn declared_in_file<'d>(design: &'d Design, namespace: &str, name: &str) -> Vec<piperine_language::pom::Declaration<'d>> {
        let file = format!("{namespace}.msl");
        design.std_crate().declarations().into_iter().filter(|d| d.name() == Some(name) && d.file().name().ends_with(&file)).collect()
    }
}

/// Finds declarations of the standard library by call, name or placement.
struct StdDeclarations;

impl StdDeclarations {
    /// The declaration the method call `text` of the model `top.msl` resolves to.
    fn called_declaration<'d>(design: &'d Design, text: &str) -> piperine_language::pom::Declaration<'d> {
        let call = design
            .root_crate()
            .declarations()
            .into_iter()
            .flat_map(|d| d.expressions())
            .find(|e| e.text() == text && matches!(e.kind(), BodyExpressionKind::MethodCall { .. }))
            .unwrap_or_else(|| panic!("the model calls `{text}`"));
        match call.resolution() {
            PomResolution::Declaration(id) => design.declaration(id),
            other => panic!("`{text}` resolves to {other:?}, not to a declaration"),
        }
    }

    /// The expressions of a declaration, with the design they belong to.
    fn calls_named<'d>(design: &'d Design, decl: piperine_language::pom::Declaration<'d>, name: &str) -> Vec<piperine_language::pom::ReflectedExpression<'d>> {
        decl.expressions()
            .into_iter()
            .filter(|e| matches!(e.kind(), BodyExpressionKind::Call { callee, .. } if design.expression(*callee).text().split("::<").next() == Some(name)))
            .collect()
    }

    /// The modules of `std::analog` whose name starts with `prefix`, with their names.
    fn analog_modules<'d>(design: &'d Design, prefix: &str) -> Vec<(String, piperine_language::pom::ReflectedModule<'d>)> {
        design
            .std_crate()
            .modules()
            .into_iter()
            .filter_map(|m| {
                let name = m.name()?;
                (name.starts_with(prefix) && m.file().name() == "analog.msl").then(|| (name.to_string(), m))
            })
            .collect()
    }

    /// The declaration the expression of the root crate with text `text` resolves to, if it does.
    fn resolved_declaration<'d>(design: &'d Design, text: &str) -> Option<piperine_language::pom::Declaration<'d>> {
        let expr = design.root_crate().declarations().into_iter().flat_map(|d| d.expressions()).find(|e| e.text() == text)?;
        match expr.resolution() {
            PomResolution::Declaration(id) => Some(design.declaration(id)),
            _ => None,
        }
    }

    /// The module of `std` that the placement `name(...)` of the root crate resolves to.
    fn placed_module<'d>(design: &'d Design, name: &str) -> piperine_language::pom::Declaration<'d> {
        let decl = StdDeclarations::resolved_declaration(design, name).unwrap_or_else(|| panic!("`{name}` resolves to a declaration"));
        assert!(decl.as_module().is_some(), "`{name}` is a module");
        assert!(decl.owning_crate().is_std(), "`{name}` is a module of std");
        decl
    }
}

/// The index of the standard library chapter of the specification.
struct StdSpecIndex;

impl StdSpecIndex {
    fn part_seven() -> String {
        std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/spec/part_vii_stdlib.md")).expect("part VII exists")
    }

    /// Every backtick name of the first column of the §22 Index, with the namespace of its entry.
    fn index_names() -> Vec<IndexName> {
        let part = StdSpecIndex::part_seven();
        let mut names = Vec::new();
        for row in SpecTables::table_rows(&SpecTables::section(&part, "### Index")) {
            let namespace = IndexName::namespace_of_entry(&row[2]);
            let (mut depth, mut open, mut word) = (0, false, String::new());
            for c in row[0].chars() {
                match c {
                    '`' if open => {
                        open = false;
                        let member = depth > 0 || word.contains("::");
                        let name = word.rsplit("::").next().unwrap().to_string();
                        names.push(IndexName { name, member, namespace });
                        word.clear();
                    }
                    '`' => open = true,
                    '(' if !open => depth += 1,
                    ')' if !open => depth -= 1,
                    c if open => word.push(c),
                    _ => {}
                }
            }
        }
        names
    }

    /// The table "Implemented by the engine" of §22, as the names of its first column.
    fn engine_table() -> BTreeSet<String> {
        StdSpecIndex::engine_rows().into_iter().map(|row| row[0].trim_matches('`').to_string()).take_while(|n| !n.is_empty()).collect()
    }

    /// The items of the table of the engine whose reason is that they read the characters of a `str`.
    fn engine_items_reading_a_str() -> BTreeSet<String> {
        StdSpecIndex::engine_rows().into_iter().filter(|row| row.get(2).is_some_and(|reason| reason.contains("characters of a `str`"))).map(|row| row[0].trim_matches('`').to_string()).collect()
    }

    /// The rows of the table "Implemented by the engine" of §22.
    fn engine_rows() -> Vec<Vec<String>> {
        let part = StdSpecIndex::part_seven();
        let s22 = SpecTables::section(&part, "## 22.");
        let at = s22.find("**Implemented by the engine.**").expect("§22 has the engine table");
        let table = &s22[at..];
        let table = &table[..table.find("\n>").expect("a note follows the engine table")];
        SpecTables::table_rows(table)
    }
}

#[test]
fn no_std_function_is_written_const() {
    // EVAL-04 (§3.9.4): `const fn` leaves the language, so no `fn` of the library is written `const`, and the whole library parses clean.
    for path in StdDesign::msl_files(&StdDesign::std_directory()) {
        let text = std::fs::read_to_string(&path).expect("a std file is UTF-8");
        let written: Vec<&str> = text.lines().filter(|line| line.contains("const fn ") || line.contains("const extern ")).collect();
        assert!(written.is_empty(), "{}: {written:?}", path.display());
    }
    assert!(StdDesign::codes(&StdDesign::embedded()).is_empty(), "the library builds clean");
}

#[test]
fn every_std_file_is_embedded() {
    let design = StdDesign::embedded();
    let embedded: BTreeSet<String> = design
        .std_crate()
        .files()
        .iter()
        .map(|f| f.name().rsplit('/').next().unwrap().to_string())
        .collect();
    let mut on_disk: Vec<String> = std::fs::read_dir(StdDesign::std_directory())
        .expect("the std directory exists")
        .map(|e| e.expect("directory entry").file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".msl"))
        .collect();
    on_disk.sort();
    let missing: Vec<&String> = on_disk.iter().filter(|n| !embedded.contains(*n)).collect();
    assert!(missing.is_empty(), "std files that the embedded list does not name: {missing:?}");
    assert_eq!(design.std_crate().files()[0].name(), "std/lib.msl", "the root is first");
}

#[test]
fn constants_have_the_values_of_the_standard() {
    let design = StdDesign::embedded();
    let value = |name: &str| -> f64 { StdDesign::const_text(&design, &format!("constants::{name}")).parse().unwrap_or_else(|e| panic!("{name}: {e}")) };
    assert_eq!(value("ELEMENTARY_CHARGE"), 1.602176634e-19);
    assert_eq!(value("BOLTZMANN_CONSTANT"), 1.380649e-23);
    assert_eq!(value("ELECTRIC_CONSTANT"), 8.8541878128e-12);
    assert_eq!(value("PI"), std::f64::consts::PI);
    assert_eq!(value("EULER_NUMBER"), std::f64::consts::E);
    assert_eq!(StdDesign::const_text(&design, "constants::inf"), "1.0 / 0.0");
    for name in ["PI", "EULER_NUMBER", "ELEMENTARY_CHARGE", "BOLTZMANN_CONSTANT", "PLANCK_CONSTANT", "SPEED_OF_LIGHT", "ELECTRIC_CONSTANT", "MAGNETIC_CONSTANT", "CELSIUS_TO_KELVIN", "inf"] {
        assert!(design.std_crate().find(&format!("constants::{name}")).unwrap().is_pub(), "{name} is pub");
    }
}

#[test]
fn a_std_item_resolves_by_its_single_name() {
    let design = Design::builder().source("top.msl", "module M(a: Electrical, b: Bit) { }\nconst X: f64 = BOLTZMANN_CONSTANT;\n").build();
    assert_eq!(StdDesign::codes(&design), Vec::<String>::new(), "{:?}", design.diagnostics());
    for path in ["carriers::Electrical", "carriers::Bit", "constants::BOLTZMANN_CONSTANT"] {
        let item = design.std_crate().find(path).unwrap_or_else(|| panic!("std declares `{path}`"));
        assert!(item.owning_crate().is_std());
        let single = path.rsplit("::").next().unwrap();
        let uses = item.references();
        assert!(uses.iter().any(|r| matches!(r, ReflectedReference::Path(p) if p.text() == single)), "`{path}` is referenced by its single name `{single}`: {} uses", uses.len());
    }
}

#[test]
fn no_export_has_a_core_name() {
    let design = StdDesign::embedded();
    let core: BTreeSet<&str> = StdItem::LANGUAGE_NAMES.into_iter().collect();
    let mut clashes = Vec::new();
    for namespace in design.std_crate().root().submodules() {
        if namespace.name() == Some("prelude") {
            continue;
        }
        for item in namespace.items().into_iter().filter(|i| i.is_pub()) {
            if let Some(name) = item.name() {
                if core.contains(name) {
                    clashes.push(format!("{}::{name}", namespace.name().unwrap_or("?")));
                }
            }
        }
    }
    assert!(clashes.is_empty(), "std exports named like a core name: {clashes:?}");
}

#[test]
fn embedded_std_has_no_diagnostics() {
    let design = StdDesign::embedded();
    assert_eq!(StdDesign::codes(&design), Vec::<String>::new(), "{:?}", design.diagnostics());
}

/// Member slots of `std` that the POM leaves `Unresolved` because the receiver is a carrier whose value has the
/// method (a known receiver with no linking rule stays `Unresolved`; the type checker finds the method of the carried value). Part VII writes `base.unwrap_or(start)` over a `Bit<Option<f64>>` (§22.2.9) and `self.is_high()` over
/// a `Bit<Logic>` (§22.1.5).
const UNRESOLVED_METHODS_OF_A_CARRIED_VALUE: [&str; 4] = [
    "analog::idtmod: `base.unwrap_or(start)`",
    "analog::idtmod: `base.unwrap_or(start)`",
    "values::impl Bit<Logic>.rise: `self.is_high()`",
    "values::impl Bit<Logic>.fall: `self.is_low()`",
];

#[test]
fn std_has_no_unresolved_member() {
    let design = StdDesign::embedded();
    let mut unresolved = Vec::new();
    for decl in design.std_crate().declarations() {
        for expr in decl.expressions() {
            if matches!(expr.kind(), BodyExpressionKind::Field { .. } | BodyExpressionKind::MethodCall { .. }) && expr.resolution() == PomResolution::Unresolved {
                unresolved.push(format!("{}: `{}`", decl.qualified_name(), expr.text()));
            }
        }
    }
    let mut allowed: Vec<String> = UNRESOLVED_METHODS_OF_A_CARRIED_VALUE.iter().map(|m| m.to_string()).collect();
    allowed.sort();
    let mut listed = unresolved.clone();
    listed.sort();
    let unexpected: Vec<&String> = unresolved.iter().filter(|u| !UNRESOLVED_METHODS_OF_A_CARRIED_VALUE.contains(&u.as_str())).collect();
    assert!(unexpected.is_empty(), "member slots left Unresolved in std: {unexpected:?}");
    assert_eq!(listed, allowed, "every allowed slot is still unresolved: drop the stale entry");
}

#[test]
fn embedded_std_passes_check() {
    let design = StdDesign::embedded();
    assert_eq!(design.check(), Vec::<String>::new());
}

#[test]
fn a_replaced_std_without_an_item_is_e0161() {
    let design = Design::builder()
        .std_source("lib.msl", "pub mod prelude;\n")
        .std_source("prelude.msl", "")
        .source("top.msl", "module M(a: Electrical) { }\n")
        .build();
    assert_eq!(StdDesign::codes(&design), ["E0161"]);
    assert!(design.module("M").is_some(), "the build completes");
}

#[test]
fn a_std_file_sees_another_namespace_through_the_prelude() {
    let design = Design::builder()
        .std_source("std/lib.msl", format!("pub mod a;\npub mod b;\npub mod prelude;\n{}", PomSource::inline_core()))
        .std_source("std/a.msl", "pub const A: u32 = 1;\n")
        .std_source("std/b.msl", "pub const B: u32 = A;\n")
        .std_source("std/prelude.msl", "pub use crate::a::*;\npub use crate::b::*;\npub use crate::core::*;\n")
        .source("top.msl", "const C: u32 = B;\n")
        .build();
    assert_eq!(StdDesign::codes(&design), Vec::<String>::new(), "{:?}", design.diagnostics());
    assert!(design.std_crate().find("a::A").unwrap().references().len() >= 1, "b.msl reads A by its single name");
}

#[test]
fn bit_rise_resolves_into_std_values() {
    let design = Design::builder().source("top.msl", "module M(in clk: Bit) { let e = clk.rise(); }\n").build();
    assert_eq!(StdDesign::codes(&design), Vec::<String>::new(), "{:?}", design.diagnostics());
    let rise = StdDeclarations::called_declaration(&design, "clk.rise()");
    assert_eq!(rise.name(), Some("rise"));
    assert!(rise.owning_crate().is_std());
    assert_eq!(rise.file().name(), "values.msl");
    assert!(rise.declared_in().and_then(|d| d.as_impl()).is_some(), "rise is a function of an `impl`");
}

#[test]
fn noise_table_is_noise_of_table_model() {
    let design = StdDesign::embedded();
    let table = design.std_crate().find("analog::noise_table").expect("std declares noise_table");
    let module = table.as_module().expect("noise_table is a module");
    // The module places `noise` (a core module of `std::core::structure`) and its result is that call.
    let noise = StdDeclarations::calls_named(&design, table, "noise");
    assert_eq!(noise.len(), 1, "one placement of noise");
    assert_eq!(module.result(), Some(noise[0]), "the result is the noise call");
    let BodyExpressionKind::Call { callee, .. } = noise[0].kind() else { unreachable!() };
    let PomResolution::Declaration(placed) = design.expression(*callee).resolution() else { panic!("noise resolves to its declaration") };
    assert!(design.declaration(placed).as_module().is_some_and(|m| m.is_intrinsic()));
    assert_eq!(design.language_items().item(placed), Some(piperine_language::pom::LanguageItem::Noise));
    // Its first argument calls `table_model`, the intrinsic function of std.
    let model = StdDeclarations::calls_named(&design, table, "table_model");
    assert_eq!(model.len(), 1, "one call of table_model");
    let BodyExpressionKind::Call { callee, .. } = model[0].kind() else { unreachable!() };
    let PomResolution::Declaration(id) = design.expression(*callee).resolution() else { panic!("table_model resolves to a declaration") };
    assert!(design.declaration(id).as_function().is_some_and(|f| f.is_intrinsic()));
}

#[test]
fn pure_bodies_name_no_primitive() {
    let design = StdDesign::embedded();
    let mut named = Vec::new();
    for name in ["values::same", "analog::deltalim", "analog::pnjlim", "analog::fetlim", "analog::limvds", "analog::db10", "analog::db20", "analog::normal"] {
        let item = design.std_crate().find(name).unwrap_or_else(|| panic!("std declares {name}"));
        assert!(item.as_function().is_some_and(|f| f.body().is_some()), "{name} has a body");
        for expr in item.expressions() {
            // a carrier method or `gnd`, which only a model's carriers and nodes give a value
            let carrier_method = design.language_items().resolved(expr.resolution()).is_some_and(|item| item.is_carrier_method());
            if carrier_method || expr.resolution() == PomResolution::Ground {
                named.push(format!("{name}: {}", expr.text()));
            }
            // a core primitive `std::core` declares (`ddt`, `settle`) is named by its declaration
            if design.language_items().resolved(expr.resolution()).is_some_and(|item| item.is_core_function() || item.is_core_module()) {
                named.push(format!("{name}: {}", expr.text()));
            }
        }
    }
    assert!(named.is_empty(), "bodies that name a core primitive: {named:?}");
}

#[test]
fn a_private_std_item_is_e0161() {
    let design = Design::builder()
        .source("top.msl", "fn f(s: std::analog::Slewing) {}\nfn g(s: Slewing) {}\n")
        .build();
    assert_eq!(StdDesign::codes(&design), ["E0161", "E0161"], "{:?}", design.diagnostics());
}

#[test]
fn root_forms_place_their_coefficient_form() {
    let design = StdDesign::embedded();
    for (prefix, placed, forms) in [("zi_", "zi_nd", ["zi_np", "zi_zd", "zi_zp"]), ("laplace_", "laplace_nd", ["laplace_np", "laplace_zd", "laplace_zp"])] {
        let modules = StdDeclarations::analog_modules(&design, prefix);
        for form in forms {
            let (_, module) = modules.iter().find(|(n, _)| n == form).unwrap_or_else(|| panic!("std::analog declares {form}"));
            let calls = StdDeclarations::calls_named(&design, module.declaration(), placed);
            assert_eq!(calls.len(), 1, "{form} places exactly one {placed}");
            let BodyExpressionKind::Call { callee, .. } = calls[0].kind() else { unreachable!() };
            let PomResolution::Declaration(id) = design.expression(*callee).resolution() else { panic!("{placed} resolves in {form}") };
            assert_eq!(design.declaration(id).name(), Some(placed));
            assert!(design.declaration(id).owning_crate().is_std());
        }
    }
}

#[test]
fn root_params_carry_a_where() {
    let design = StdDesign::embedded();
    let mut roots = 0;
    for prefix in ["zi_", "laplace_"] {
        for (name, module) in StdDeclarations::analog_modules(&design, prefix) {
            for param in module.params().into_iter().filter(|p| matches!(p.name(), Some("zeros" | "poles"))) {
                roots += 1;
                assert!(param.where_clause().is_some(), "{name}.{} has a where", param.name().unwrap());
            }
        }
    }
    assert_eq!(roots, 8, "the six root forms declare eight lists of roots");
}

#[test]
fn hist02_ac6_declare_charge_flux_tracked_operators_keep_operands() {
    // HIST-02 AC 6, §22.2.18: the three natures have a potential and no flow, so each is a signal-flow nature
    let design = StdDesign::embedded();
    for (nature, quantity) in [("Charge", "Coulomb"), ("Flux", "Weber"), ("Tracked", "Value")] {
        let declaration = design.std_crate().find(&format!("analog::{nature}")).unwrap_or_else(|| panic!("std declares {nature}"));
        assert_eq!(design.nature_kind(declaration.id()), NatureKind::SignalFlow, "{nature}");
        assert!(design.std_crate().find(&format!("analog::{quantity}")).is_some(), "std declares {quantity}");
    }
    for probe in ["charge", "flux"] {
        let function = design.std_crate().find(&format!("analog::{probe}")).and_then(|d| d.as_function()).unwrap_or_else(|| panic!("std declares {probe}"));
        assert!(!function.is_intrinsic(), "{probe} has a body over `potential`");
    }
    // the operators that read the past of their operand keep it on a signal of `Tracked`, contributed once in one `analog` block
    for (operator, held) in [
        ("limexp", &["held"][..]),
        ("absdelta", &["rising", "falling"]),
        ("idtmod", &["over", "under"]),
        ("slew", &["xin", "climb", "fall_away", "gap", "gap_back"]),
        ("zi_nd", &["xin"]),
    ] {
        let module = design.std_crate().find(&format!("analog::{operator}")).and_then(|d| d.as_module()).unwrap_or_else(|| panic!("std declares {operator}"));
        let tracked: Vec<String> = module.signals().iter().filter(|signal| signal.value_type().text() == "Tracked").map(|signal| signal.name().unwrap_or_default().to_string()).collect();
        assert_eq!(tracked, held, "{operator}");
        assert_eq!(module.analog_blocks().len(), 1, "{operator} contributes them in one block");
    }
}

#[test]
fn laplace_nd_has_state_signals_and_an_analog_block() {
    let design = StdDesign::embedded();
    let module = design.std_crate().find("analog::laplace_nd").and_then(|d| d.as_module()).expect("std declares laplace_nd");
    assert!(module.signals().iter().any(|s| s.value_type().text().starts_with("[State;")), "a signal that is an array of State");
    assert_eq!(module.analog_blocks().len(), 1, "one analog block");
}

#[test]
fn laplace_nd_requires_a_nonzero_leading_denominator_coefficient() {
    // STD-02 AC 8 (F3): `den: [1.0, 0.0]` makes H(s) = s, improper and with fewer poles than the
    // D - 1 states promise, so the `where` of `den` tests the top coefficient `den[D - 1]`, not
    // "some coefficient". The POM evaluates no `where`: the guard is on the written clause.
    let design = StdDesign::embedded();
    let module = design.std_crate().find("analog::laplace_nd").and_then(|d| d.as_module()).expect("std declares laplace_nd");
    let den = module.params().into_iter().find(|p| p.name() == Some("den")).expect("laplace_nd has den");
    let clause = den.where_clause().expect("den has a where").text().to_string();
    assert_eq!(clause.replace(' ', ""), "den[D-1]!=0.0", "the where of den: {clause}");
}

/// A tiny evaluator of the f64 subset the limiter bodies use (`let`, `if`, arithmetic,
/// comparisons, `abs`, `ln`), over the parsed body: no other construct is accepted.
mod f64_eval {
    use piperine_language::msl::ast::*;
    use std::collections::BTreeMap;

    #[derive(Clone, Copy)]
    pub enum StandardValue {
        Float(f64),
        Boolean(bool),
    }

    /// Evaluates a function body of the standard library over `f64` and `bool` values.
    pub struct BodyEvaluator;

    impl BodyEvaluator {
        fn number(v: StandardValue) -> f64 {
            match v {
                StandardValue::Float(x) => x,
                StandardValue::Boolean(_) => panic!("a number was expected"),
            }
        }

        fn truth(v: StandardValue) -> bool {
            match v {
                StandardValue::Boolean(b) => b,
                StandardValue::Float(_) => panic!("a bool was expected"),
            }
        }

        pub fn block(b: &SyntaxBlock, env: &mut BTreeMap<String, StandardValue>) -> StandardValue {
            let mut last = StandardValue::Float(f64::NAN);
            for stmt in &b.statements {
                match &stmt.kind {
                    SyntaxStatementKind::Let { pattern: pat, initial_value: Some(init), .. } => {
                        let SyntaxPatternKind::Identifier { name, .. } = &pat.kind else { panic!("a plain `let` name") };
                        let v = BodyEvaluator::expression(init, env);
                        env.insert(name.name.clone(), v);
                    }
                    SyntaxStatementKind::Expression { expression: e, semi: false } => last = BodyEvaluator::expression(e, env),
                    other => panic!("unsupported statement {other:?}"),
                }
            }
            last
        }

        pub fn expression(e: &SyntaxExpression, env: &mut BTreeMap<String, StandardValue>) -> StandardValue {
            match &e.kind {
                SyntaxExpressionKind::Literal(Literal { kind: LiteralKind::Float { value, .. }, .. }) => StandardValue::Float(*value),
                SyntaxExpressionKind::Literal(Literal { kind: LiteralKind::Integer(t), .. }) => StandardValue::Float(t.parse().expect("an integer literal")),
                SyntaxExpressionKind::Path(p) if p.segments.len() == 1 => *env.get(&p.segments[0].identifier.name).unwrap_or_else(|| panic!("unbound `{}`", p.segments[0].identifier.name)),
                SyntaxExpressionKind::Parenthesized(inner) => BodyEvaluator::expression(inner, env),
                SyntaxExpressionKind::Block(b) => BodyEvaluator::block(b, env),
                SyntaxExpressionKind::Unary { op: SyntaxUnaryOperator::Not, expression: inner } => StandardValue::Boolean(!BodyEvaluator::truth(BodyEvaluator::expression(inner, env))),
                SyntaxExpressionKind::Unary { op: SyntaxUnaryOperator::Neg, expression: inner } => StandardValue::Float(-BodyEvaluator::number(BodyEvaluator::expression(inner, env))),
                SyntaxExpressionKind::MethodCall { receiver: recv, method, arguments: args, .. } if args.is_empty() => {
                    let x = BodyEvaluator::number(BodyEvaluator::expression(recv, env));
                    StandardValue::Float(match method.name.as_str() {
                        "abs" => x.abs(),
                        "ln" => x.ln(),
                        other => panic!("unsupported method {other}"),
                    })
                }
                SyntaxExpressionKind::If { condition: cond, then, else_ } => {
                    if BodyEvaluator::truth(BodyEvaluator::expression(cond, env)) {
                        BodyEvaluator::block(then, env)
                    } else {
                        BodyEvaluator::expression(else_.as_deref().expect("an `else`"), env)
                    }
                }
                SyntaxExpressionKind::Binary { op, left: lhs, right: rhs } => {
                    let (l, r) = (BodyEvaluator::expression(lhs, env), BodyEvaluator::expression(rhs, env));
                    match op {
                        BinaryOperator::And => StandardValue::Boolean(BodyEvaluator::truth(l) && BodyEvaluator::truth(r)),
                        BinaryOperator::Or => StandardValue::Boolean(BodyEvaluator::truth(l) || BodyEvaluator::truth(r)),
                        BinaryOperator::Add => StandardValue::Float(BodyEvaluator::number(l) + BodyEvaluator::number(r)),
                        BinaryOperator::Sub => StandardValue::Float(BodyEvaluator::number(l) - BodyEvaluator::number(r)),
                        BinaryOperator::Mul => StandardValue::Float(BodyEvaluator::number(l) * BodyEvaluator::number(r)),
                        BinaryOperator::Div => StandardValue::Float(BodyEvaluator::number(l) / BodyEvaluator::number(r)),
                        BinaryOperator::LessThan => StandardValue::Boolean(BodyEvaluator::number(l) < BodyEvaluator::number(r)),
                        BinaryOperator::LessEqual => StandardValue::Boolean(BodyEvaluator::number(l) <= BodyEvaluator::number(r)),
                        BinaryOperator::GreaterThan => StandardValue::Boolean(BodyEvaluator::number(l) > BodyEvaluator::number(r)),
                        BinaryOperator::GreaterEqual => StandardValue::Boolean(BodyEvaluator::number(l) >= BodyEvaluator::number(r)),
                        other => panic!("unsupported operator {other:?}"),
                    }
                }
                other => panic!("unsupported expression {other:?}"),
            }
        }
    }

}

#[test]
fn pnjlim_follows_ngspice_device_pnjlim_branch_by_branch() {
    // F4: every branch of the ngspice `DEVpnjlim` as ngspice devsup.c has it, evaluated on
    // the body of `std::analog::pnjlim` as shipped.
    use std::collections::BTreeMap;
    let file = piperine_language::msl::parser::SourceParser::parse(&std::fs::read_to_string(StdDesign::std_directory().join("analog.msl")).expect("analog.msl")).file;
    let body = file
        .items
        .iter()
        .find_map(|i| match &i.kind {
            piperine_language::msl::ast::ItemKind::Fn(f) if f.name.name == "pnjlim" => f.body.clone(),
            _ => None,
        })
        .expect("analog.msl declares pnjlim with a body");
    let run = |new: f64, old: f64| -> f64 {
        let mut env = BTreeMap::from([("new".to_string(), f64_eval::StandardValue::Float(new)), ("old".to_string(), f64_eval::StandardValue::Float(old)), ("nvt".to_string(), f64_eval::StandardValue::Float(0.025)), ("vcrit".to_string(), f64_eval::StandardValue::Float(0.6))]);
        match f64_eval::BodyEvaluator::block(&body, &mut env) {
            f64_eval::StandardValue::Float(x) => x,
            f64_eval::StandardValue::Boolean(_) => panic!("pnjlim returns a number"),
        }
    };
    let (vt, vcrit) = (0.025_f64, 0.6_f64);
    // 1. forward step above vcrit, old > 0, arg > 0: vold + vt * (2 + ln(arg - 2)).
    assert!((run(0.9, 0.7) - (0.7 + vt * (2.0 + (0.2 / vt - 2.0).ln()))).abs() < 1e-15);
    // 2. the same, arg <= 0 (old = 5.0, new = 0.7: arg = (0.7 - 5)/vt): vold - vt * (2 + ln(2 - arg)).
    assert!((run(0.7, 5.0) - (5.0 - vt * (2.0 + (2.0 - (0.7 - 5.0) / vt).ln()))).abs() < 1e-12);
    let _ = vcrit;
    // 3. forward step above vcrit, old <= 0: vt * ln(new / vt).
    assert!((run(0.9, -0.1) - vt * (0.9 / vt).ln()).abs() < 1e-15);
    assert!((run(0.9, 0.0) - vt * (0.9 / vt).ln()).abs() < 1e-15);
    // 4. new <= vcrit or a small step: unchanged.
    assert_eq!(run(0.5, 0.0), 0.5);
    assert_eq!(run(0.62, 0.6), 0.62);
    // 5. reverse bias, new < 0, old > 0: limited to -old - 1.
    assert_eq!(run(-3.0, 0.5), -1.5);
    assert_eq!(run(-1.0, 0.5), -1.0);
    // 6. reverse bias, new < 0, old <= 0: limited to 2 * old - 1.
    assert_eq!(run(-5.0, -1.0), -3.0);
    assert_eq!(run(-2.0, -1.0), -2.0);
    // 7. new == 0 is not reverse bias; the vnew > vcrit test fails: unchanged.
    assert_eq!(run(0.0, 1.0), 0.0);
}

#[test]
fn tgate_places_two_tran() {
    let design = StdDesign::embedded();
    let tran = design.std_crate().find("nets::Tran").expect("std declares Tran in nets");
    assert!(tran.as_module().is_some(), "Tran is a module");
    let tgate = design.std_crate().find("nets::Tgate").expect("std declares Tgate in nets");
    let calls = StdDeclarations::calls_named(&design, tgate, "Tran");
    assert_eq!(calls.len(), 2, "Tgate places two Tran");
    for call in calls {
        let BodyExpressionKind::Call { callee, .. } = call.kind() else { unreachable!() };
        let PomResolution::Declaration(id) = design.expression(*callee).resolution() else { panic!("Tran resolves to a declaration") };
        assert_eq!(design.declaration(id).qualified_name(), tran.qualified_name());
    }
}

#[test]
fn a_std_path_names_the_same_declaration() {
    let design = Design::builder().source("top.msl", "fn f(a: std::nets::Strength, b: Strength) { }\n").build();
    assert_eq!(StdDesign::codes(&design), Vec::<String>::new(), "{:?}", design.diagnostics());
    let wire = design.std_crate().find("nets::Strength").expect("std declares Strength in nets");
    let uses: Vec<String> = wire.references().iter().filter_map(|r| if let ReflectedReference::Path(p) = r { Some(p.text().to_string()) } else { None }).collect();
    assert!(uses.iter().any(|t| t == "std::nets::Strength"), "the long path resolves to Strength: {uses:?}");
    assert!(uses.iter().any(|t| t == "Strength"), "the single name resolves to Strength: {uses:?}");
}

#[test]
fn transient_is_the_kind_and_tran_the_module() {
    let design = Design::builder()
        .source("top.msl", "nature Line; impl Discrete<Driven> for Line {}\nimpl Resolve<Driven> for Line { fn resolve<const N: usize>(d: [Driven; N]) -> Driven { Driven::strongest(d) } }\nmodule M(a: Line, b: Line, in en: Bit) { let k = analysis(Analysis::Transient); let g = Tran(a, b, en); }\n")
        .build();
    assert_eq!(StdDesign::codes(&design), Vec::<String>::new(), "{:?}", design.diagnostics());
    let tran = StdDeclarations::resolved_declaration(&design, "Tran").expect("Tran resolves to a declaration");
    assert!(tran.as_module().is_some() && tran.owning_crate().is_std());
    assert_eq!(tran.file().name(), "nets.msl");
    let kind = design.root_crate().declarations().into_iter().flat_map(|d| d.expressions()).find(|e| e.text() == "Analysis::Transient").expect("the model writes Analysis::Transient");
    assert!(matches!(kind.resolution(), PomResolution::Declaration(_)), "{:?}", kind.resolution());
}

#[test]
fn converters_resolve_into_std_convert() {
    let design = Design::builder()
        .source("top.msl", "module M(in d: Bit, a: Electrical, vdd: Electrical, q: Bit) { let x = D2A(d, a, vdd); let y = A2D(a, q); }\n")
        .build();
    assert_eq!(StdDesign::codes(&design), Vec::<String>::new(), "{:?}", design.diagnostics());
    for name in ["D2A", "A2D"] {
        assert_eq!(StdDeclarations::placed_module(&design, name).file().name(), "convert.msl", "{name}");
    }
}

#[test]
fn monitors_resolve_into_std_monitor() {
    let design = Design::builder()
        .source("top.msl", "module M(in clk: Bit, in d: Bit, in x: Bit) { tpd: f64; let s = Setup(clk, d) { ts: 1n }; let y = inertial(x, tpd); }\n")
        .build();
    assert_eq!(StdDesign::codes(&design), Vec::<String>::new(), "{:?}", design.diagnostics());
    for name in ["Setup", "inertial"] {
        assert_eq!(StdDeclarations::placed_module(&design, name).file().name(), "monitor.msl", "{name}");
    }
}

// ---- the library as a whole (STD-07 to STD-09, STD-17): layout, Index, intrinsics ----

/// The seventeen namespaces of the library, the prelude last.
const NAMESPACES: [&str; 17] = ["constants", "carriers", "values", "logic", "analog", "nets", "convert", "monitor", "io", "records", "traits", "core", "sequences", "option", "numbers", "complex", "prelude"];

/// The namespaces the root declares and the prelude does not re-export: the SPICE model library (§22.13), the
/// microcontroller (§22.15) and the far ends of its wires (§22.16).
const OUTSIDE_THE_PRELUDE: [&str; 3] = ["spice", "mcu", "bus"];

/// The namespaces declared inside one of [`NAMESPACES`]: the classes of the core functions and modules (§22.8).
const NESTED_NAMESPACES: [&str; 3] = ["core::solve", "core::analog", "core::structure"];

/// The enums whose variants the prelude re-exports: `Option` (§3.3, `Some` and `None` written bare).
const REEXPORTED_VARIANTS: [&str; 1] = ["option::Option"];

/// One backtick name of the first column of the Index.
#[derive(Debug)]
struct IndexName {
    name: String,
    /// Written inside parentheses (a member of the item before it) or as `Type::member`.
    member: bool,
    /// The namespace its entry's section maps to.
    namespace: &'static str,
}

impl IndexName {
    /// The namespace that holds the entry `entry` of the Index of Part VII (`§22.1.2`): `logic` for §22.1.1 and §22.1.2,
    /// `core::solve` for §22.8.2, `core::analog` for §22.8.3 and `core::structure` for §22.8.4, the namespace of its section
    /// for every other.
    fn namespace_of_entry(entry: &str) -> &'static str {
        if entry.starts_with("§22.1.1") || entry.starts_with("§22.1.2") {
            return "logic";
        }
        if entry.starts_with("§22.8.2") {
            return "core::solve";
        }
        if entry.starts_with("§22.8.3") {
            return "core::analog";
        }
        if entry.starts_with("§22.8.4") {
            return "core::structure";
        }
        let k: usize = entry.strip_prefix("§22.").and_then(|r| r.split(|c: char| !c.is_ascii_digit()).next()).and_then(|n| n.parse().ok()).unwrap_or_else(|| panic!("entry `{entry}` names a §22 section"));
        ["values", "analog", "nets", "convert", "monitor", "io", "traits", "core", "records", "sequences", "option", "numbers", "spice", "complex"][k - 1]
    }
}

/// Pub items of `std` that the Index no longer lists: none since `resolved-nets` removed `Drive`, `Wire` and `SumNet`.
const STD_BEHIND_THE_INDEX: [(&str, &str); 0] = [];

/// Index items of §22 that `std` does not declare yet: none since `resolved-nets` gave `nets` `Driven`; a stale entry
/// fails `the_index_lists_stay_honest`.
const INDEX_AHEAD_OF_STD: [(&str, &str); 0] = [];

/// Members the Index lists under the items above: none since `Driven::strongest` is declared.
const INDEX_MEMBERS_AHEAD_OF_STD: [(&str, &str); 0] = [];

#[test]
fn std_root_declares_its_namespaces() {
    let design = StdDesign::embedded();
    let root = &design.std_crate().files()[0];
    let parsed = piperine_language::msl::parser::SourceParser::parse(root.text());
    let mut declared = Vec::new();
    for item in &parsed.file.items {
        let piperine_language::msl::ast::ItemKind::Mod(m) = &item.kind else { panic!("the root declares only namespaces, found {:?}", item.kind) };
        assert!(root.text()[item.span.0.start..item.span.0.end].contains("pub mod"), "`{}` is `pub`", m.name.name);
        declared.push(m.name.name.clone());
    }
    declared.sort();
    let mut expected: Vec<String> = NAMESPACES.iter().chain(OUTSIDE_THE_PRELUDE.iter()).map(|n| n.to_string()).collect();
    expected.sort();
    assert_eq!(declared, expected);
}

#[test]
fn each_namespace_holds_its_section() {
    let design = StdDesign::embedded();
    let names = |ns: &str| StdDesign::pub_names(&design, ns);
    let set = |xs: &[&str]| xs.iter().map(|s| s.to_string()).collect::<BTreeSet<String>>();
    assert_eq!(names("constants"), set(&["PI", "EULER_NUMBER", "ELEMENTARY_CHARGE", "BOLTZMANN_CONSTANT", "PLANCK_CONSTANT", "SPEED_OF_LIGHT", "ELECTRIC_CONSTANT", "MAGNETIC_CONSTANT", "CELSIUS_TO_KELVIN", "inf", "AMBIENT_TEMPERATURE", "DEFAULT_MULTIPLICITY"]), "constants: §1 rule 3");
    assert_eq!(names("carriers"), set(&["Bit", "Electrical", "Thermal", "VSignal", "Voltage", "Current", "Temperature", "Power", "v", "i", "temp", "pwr", "Short"]), "carriers: §4 and §11");
    for ns in ["values", "logic", "analog", "nets", "convert", "monitor", "io", "traits", "core", "core::solve", "core::analog", "core::structure", "records", "sequences", "option", "numbers", "complex"] {
        let mut wanted: BTreeSet<String> = StdSpecIndex::index_names().into_iter().filter(|n| !n.member && n.namespace == ns).map(|n| n.name).collect();
        for (space, name) in INDEX_AHEAD_OF_STD.iter().filter(|(space, _)| *space == ns) {
            assert!(wanted.remove(*name), "{space}::{name} is not an Index row any more: drop it from INDEX_AHEAD_OF_STD");
        }
        wanted.extend(STD_BEHIND_THE_INDEX.iter().filter(|(space, _)| *space == ns).map(|(_, name)| name.to_string()));
        assert_eq!(names(ns), wanted, "{ns}: the pub items are the Index rows of its section");
    }
}

#[test]
fn prelude_reexports_every_namespace() {
    let design = StdDesign::embedded();
    let prelude = design.std_crate().root().submodules().into_iter().find(|n| n.name() == Some("prelude")).expect("std declares the prelude");
    let mut globbed = BTreeSet::new();
    for item in prelude.items() {
        let u = item.as_use().unwrap_or_else(|| panic!("the prelude holds only `use`: found `{}`", item.text()));
        assert!(item.is_pub(), "`{}` is pub", item.text());
        let imports = u.imports();
        assert_eq!(imports.len(), 1, "{}", item.text());
        assert!(imports[0].glob && imports[0].alias.is_none(), "{}", item.text());
        let path = imports[0].path.text().to_string();
        globbed.insert(path.strip_prefix("crate::").unwrap_or_else(|| panic!("`{path}` starts with crate::")).to_string());
    }
    let expected: BTreeSet<String> = NAMESPACES.iter().filter(|n| **n != "prelude").chain(NESTED_NAMESPACES.iter()).chain(REEXPORTED_VARIANTS.iter()).map(|n| n.to_string()).collect();
    assert_eq!(globbed, expected);
    assert_eq!(prelude.items().len(), 20, "one re-export per namespace, and the variants of `Option`");
}

#[test]
fn embedded_list_names_every_file_once() {
    let design = StdDesign::embedded();
    let names: Vec<String> = design.std_crate().files().iter().map(|f| f.path().map(|path| path.display().to_string()).unwrap_or_default()).collect();
    assert_eq!(names[0], "std/lib.msl", "the root is first");
    let directory = StdDesign::std_directory();
    let mut on_disk: Vec<String> = StdDesign::msl_files(&directory).into_iter().map(|path| format!("std/{}", path.strip_prefix(&directory).expect("under std").display())).collect();
    on_disk.sort();
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(sorted, on_disk, "every file of the directory tree once, and no other");
}

#[test]
fn every_index_item_is_declared() {
    let design = StdDesign::embedded();
    let missing: Vec<String> = StdSpecIndex::index_names()
        .into_iter()
        .filter(|n| !INDEX_AHEAD_OF_STD.iter().chain(INDEX_MEMBERS_AHEAD_OF_STD.iter()).any(|(space, name)| *space == n.namespace && *name == n.name))
        .filter(|n| {
            if n.member { StdDesign::declared_in_file(&design, n.namespace, &n.name).is_empty() } else { design.std_crate().find(&format!("{}::{}", n.namespace, n.name)).is_none() }
        })
        .map(|n| format!("{}::{}", n.namespace, n.name))
        .collect();
    assert!(missing.is_empty(), "Index items that std does not declare in the namespace of their entry: {missing:?}");
}

#[test]
fn every_item_but_the_intrinsics_has_a_body() {
    let design = StdDesign::embedded();
    let engine = StdSpecIndex::engine_table();
    let mut bodiless = Vec::new();
    for decl in design.std_crate().declarations() {
        if let Some(f) = decl.as_function() {
            let name = StdDesign::engine_name(decl).unwrap_or_else(|| "?".to_string());
            // a function of a trait without a body is an item every `impl` defines (§3.7.4)
            let of_a_trait = decl.declared_in().is_some_and(|owner| owner.as_trait().is_some());
            if !engine.contains(&name) && !of_a_trait && f.body().is_none() {
                bodiless.push(format!("fn {}", decl.qualified_name()));
            }
        }
        // a core module's body is the simulator's (`extern "intrinsic" module`, §8.5.17)
        if let Some(m) = decl.as_module().filter(|m| !m.is_intrinsic()) {
            if m.result_type().is_some() && m.result().is_none() {
                bodiless.push(format!("module {} has a result type but no result expression", decl.qualified_name()));
            }
        }
    }
    assert!(bodiless.is_empty(), "{bodiless:?}");
}

#[test]
fn intrinsics_are_exactly_the_engine_table() {
    let design = StdDesign::embedded();
    // the intrinsic functions, modules (the core modules, code-clarity T107), structs (`Range`, `Iterator`, T110) and the
    // `impl`s whose methods are intrinsic (the numbers and `bool`, T112; `Option`, arrays, ranges and iterators, T113), one
    // row each
    let intrinsic = |d: &piperine_language::pom::Declaration<'_>| d.as_function().is_some_and(|f| f.is_intrinsic()) || d.as_module().is_some_and(|m| m.is_intrinsic()) || d.as_struct().is_some_and(|s| s.is_intrinsic());
    let intrinsics: BTreeSet<String> = design.std_crate().declarations().into_iter().filter(intrinsic).filter_map(StdDesign::engine_name).collect();
    assert_eq!(intrinsics, StdSpecIndex::engine_table());
    assert_eq!(intrinsics.len(), 54);
}

#[test]
fn every_intrinsic_reads_a_str() {
    // the intrinsics the engine table gives that reason; the core functions of §22.8 have their value from the simulator
    let design = StdDesign::embedded();
    let reading = StdSpecIndex::engine_items_reading_a_str();
    let mut without = Vec::new();
    for decl in design.std_crate().declarations() {
        let Some(f) = decl.as_function().filter(|f| f.is_intrinsic()) else { continue };
        if !decl.name().is_some_and(|name| reading.contains(name)) {
            continue;
        }
        if !f.params().iter().any(|p| p.value_type().is_some_and(|t| t.text().contains("str"))) {
            without.push(decl.qualified_name());
        }
    }
    assert!(without.is_empty(), "intrinsics with no `str` parameter: {without:?}");
}

#[test]
fn every_index_item_is_pub() {
    let design = StdDesign::embedded();
    let mut private = Vec::new();
    for n in StdSpecIndex::index_names() {
        // A member of a trait is public by its trait; a member of an `impl` or a top-level item states `pub`.
        let decls = if n.member { StdDesign::declared_in_file(&design, n.namespace, &n.name) } else { design.std_crate().find(&format!("{}::{}", n.namespace, n.name)).into_iter().collect() };
        for d in decls {
            let in_trait = d.declared_in().is_some_and(|p| p.as_trait().is_some());
            if !in_trait && !d.is_pub() {
                private.push(format!("{}::{}", n.namespace, n.name));
            }
        }
    }
    assert!(private.is_empty(), "Index items declared without `pub`: {private:?}");
}

#[test]
fn std_declares_no_core_name() {
    let design = StdDesign::embedded();
    let core: BTreeSet<&str> = StdItem::LANGUAGE_NAMES.into_iter().collect();
    let mut clashes = Vec::new();
    for namespace in design.std_crate().root().submodules() {
        for item in namespace.items() {
            if let Some(name) = item.name().filter(|n| core.contains(n)) {
                clashes.push(format!("{}::{name}", namespace.name().unwrap_or("?")));
            }
        }
    }
    assert!(clashes.is_empty(), "std items named like a core name: {clashes:?}");
}

#[test]
fn prelude_exports_equal_the_index() {
    let design = StdDesign::embedded();
    let prelude = design.std_crate().root().submodules().into_iter().find(|n| n.name() == Some("prelude")).expect("std declares the prelude");
    let mut exported = BTreeSet::new();
    for item in prelude.items() {
        for import in item.as_use().expect("the prelude holds only `use`").imports() {
            assert!(import.glob, "{}", item.text());
            let ns = import.path.text().strip_prefix("crate::").expect("a crate path").to_string();
            exported.extend(StdDesign::glob_names(&design, &ns));
        }
    }
    let mut wanted: BTreeSet<String> = StdSpecIndex::index_names().into_iter().filter(|n| !n.member).map(|n| n.name).collect();
    wanted.extend(["Bit", "Electrical", "Thermal", "VSignal", "Voltage", "Current", "Temperature", "Power", "v", "i", "temp", "pwr", "Short", "PI", "EULER_NUMBER", "ELEMENTARY_CHARGE", "BOLTZMANN_CONSTANT", "PLANCK_CONSTANT", "SPEED_OF_LIGHT", "ELECTRIC_CONSTANT", "MAGNETIC_CONSTANT", "CELSIUS_TO_KELVIN", "inf", "AMBIENT_TEMPERATURE", "DEFAULT_MULTIPLICITY"].map(String::from));
    // the variants of `Option`, which the prelude re-exports beside the enum (§22.10)
    wanted.extend(["Some", "None"].map(String::from));
    // spec-ahead and std-behind entries (explicit-unknowns, the lists above): by name across namespaces
    for (_, name) in INDEX_AHEAD_OF_STD {
        wanted.remove(name);
    }
    for (_, name) in STD_BEHIND_THE_INDEX {
        exported.remove(name);
    }
    let extra: Vec<&String> = exported.difference(&wanted).collect();
    let missing: Vec<&String> = wanted.difference(&exported).collect();
    assert!(extra.is_empty() && missing.is_empty(), "exported but not in the Index: {extra:?}; in the Index but not exported: {missing:?}");
}

#[test]
fn std_root_comment_names_the_namespaces() {
    let design = StdDesign::embedded();
    let root = design.std_crate().root();
    let comment: String = root.docs().iter().map(|d| d.text.clone()).collect::<Vec<_>>().join("\n");
    for ns in NAMESPACES {
        assert!(comment.contains(&format!("`{ns}`")), "the file comment of lib.msl names `{ns}`: {comment}");
    }
    for stale in ["future", "later", "not yet", "empty", "TODO"] {
        assert!(!comment.to_lowercase().contains(&stale.to_lowercase()), "the file comment says `{stale}`: {comment}");
    }
}

#[test]
fn the_fixture_prelude_is_gone() {
    // STD-16 AC 1: the file does not exist and no test file of the crate names it.
    let name = format!("{}/{}", "fixtures/pom", "prelude.msl");
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    assert!(!manifest.join("tests").join(&name).exists(), "tests/{name} is deleted");
    let mut naming = Vec::new();
    let mut directories = vec![manifest.join("tests")];
    while let Some(directory) = directories.pop() {
        for entry in std::fs::read_dir(&directory).expect("tests directory") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                directories.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") && std::fs::read_to_string(&path).expect("test source").contains(&name) {
                naming.push(path.file_name().unwrap().to_string_lossy().into_owned());
            }
        }
    }
    assert!(naming.is_empty(), "test files that still name the fixture prelude: {naming:?}");
}

#[test]
fn no_pom_test_was_removed() {
    // STD-16 AC 2: the three targets keep at least the tests they had before the fixture left. `classify` is one fewer since
    // spec-closure T474: its test of an access alias of another nature (`E0206` at the classifier) went with the alias table,
    // the probe of a nature without the capability being the checker's (`elab_analog/probes.rs`).
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for (target, floor) in [("classify", 38), ("reflect", 31), ("resolve", 48)] {
        let text = std::fs::read_to_string(manifest.join("tests/pom").join(format!("{target}.rs"))).expect("target source");
        let count = text.lines().filter(|l| l.trim() == "#[test]").count();
        assert!(count >= floor, "{target} holds {count} tests, at least {floor} are required");
    }
}

#[test]
fn std_holds_no_removed_form() {
    // VS-08 AC 1 (§1.2.6, §1.4.6, §1.5.12): the files of `std` write no `&` borrow, no `*x` dereference, no `mut`,
    // no `Clone` or `Copy` and no lifetime; the drives of a resolved net are an array under a const parameter.
    // the `.msl` files of the directory and of the directories under it (`spice/` holds its notice beside its models)
    let mut directories = vec![StdDesign::std_directory()];
    let mut files = Vec::new();
    while let Some(directory) = directories.pop() {
        for entry in std::fs::read_dir(&directory).expect("a std directory") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                directories.push(path);
            } else if path.extension().is_some_and(|extension| extension == "msl") {
                files.push(path);
            }
        }
    }
    for path in files {
        let text = std::fs::read_to_string(&path).expect("a std file");
        for (number, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            for removed in ["&str", "&[", "&'", "let mut ", "Clone", "Copy", "(&", ", &", "= &", " *x", "(*"] {
                assert!(!code.contains(removed), "{}:{} writes `{removed}`: {line}", path.display(), number + 1);
            }
        }
    }
    let nets = std::fs::read_to_string(StdDesign::std_directory().join("nets.msl")).expect("nets.msl");
    for item in ["pub fn strongest<const N: usize>(d: [Driven; N]) -> Driven", "pub fn sum<const N: usize>(d: [f64; N]) -> f64"] {
        assert!(nets.contains(item), "nets.msl holds `{item}`");
    }
}

#[test]
fn the_index_lists_stay_honest() {
    // A stale entry would hide a divergence the day `std` catches up: each spec-ahead item is still absent
    // from `std`, and each std-behind item is still declared there and no longer in the Index.
    let design = StdDesign::embedded();
    for (space, name) in INDEX_AHEAD_OF_STD {
        assert!(!StdDesign::pub_names(&design, space).contains(name), "{space}::{name} is declared now: drop it from INDEX_AHEAD_OF_STD");
    }
    for (space, name) in INDEX_MEMBERS_AHEAD_OF_STD {
        assert!(StdDesign::declared_in_file(&design, space, name).is_empty(), "{space}::{name} is declared now: drop it from INDEX_MEMBERS_AHEAD_OF_STD");
    }
    let listed: Vec<String> = StdSpecIndex::index_names().into_iter().filter(|n| !n.member).map(|n| format!("{}::{}", n.namespace, n.name)).collect();
    for (space, name) in STD_BEHIND_THE_INDEX {
        assert!(StdDesign::pub_names(&design, space).contains(name), "{space}::{name} is gone from std: drop it from STD_BEHIND_THE_INDEX");
        assert!(!listed.contains(&format!("{space}::{name}")), "{space}::{name} is an Index row again: drop it from STD_BEHIND_THE_INDEX");
    }
}

/// The items of L58's generics group, each placed or called once in `GROUP_SOURCE`.
const GENERICS_GROUP: [(&str, &str); 20] = [
    ("Short", "carriers.msl"),
    ("since", "values.msl"),
    ("cast", "values.msl"),
    ("same", "values.msl"),
    ("idt", "analog.msl"),
    ("idtmod", "analog.msl"),
    ("zi_nd", "analog.msl"),
    ("zi_np", "analog.msl"),
    ("zi_zd", "analog.msl"),
    ("zi_zp", "analog.msl"),
    ("laplace_nd", "analog.msl"),
    ("laplace_np", "analog.msl"),
    ("laplace_zd", "analog.msl"),
    ("laplace_zp", "analog.msl"),
    ("noise_table", "analog.msl"),
    ("Stable", "monitor.msl"),
    ("Setup", "monitor.msl"),
    ("Hold", "monitor.msl"),
    ("inertial", "monitor.msl"),
    ("MinPulse", "monitor.msl"),
];

/// A module of the root crate that places or calls every item of [`GENERICS_GROUP`].
const GROUP_SOURCE: &str = "\
module Top(a: Electrical, b: Electrical, in clk: Bit, in en: Bit, in d: Bit, in v: Bit<u8>) {
    x: f64;
    n: u8;
    tpd: f64;
    period: f64;
    let s = Short(a, b);
    let age = since(d);
    let c = cast::<u8, i8>(n);
    let e = same(n, n);
    let i = idt(x, Some(0.0), None);
    let m = idtmod(x, Some(0.0), 1.0, Some(-0.5));
    let zn = zi_nd::<2, 1>(x, period) { num: [1.0, 0.5], den: [0.25] };
    let znp = zi_np::<2, 1>(x, period) { num: [1.0, 0.5], poles: [(0.5, 0.0)] };
    let zzd = zi_zd::<1, 1>(x, period) { zeros: [(0.5, 0.0)], den: [0.25] };
    let zzp = zi_zp::<1, 1>(x, period) { zeros: [(0.5, 0.0)], poles: [(0.5, 0.0)] };
    let ln = laplace_nd::<1, 2>(x) { num: [1.0], den: [1.0, 1.0] };
    let lnp = laplace_np::<1, 1>(x) { num: [1.0], poles: [(-1.0, 0.0)] };
    let lzd = laplace_zd::<1, 2>(x) { zeros: [(-1.0, 0.0)], den: [1.0, 1.0] };
    let lzp = laplace_zp::<1, 1>(x) { zeros: [(-1.0, 0.0)], poles: [(-2.0, 0.0)] };
    let nt = noise_table::<2>(None) { table: [(1.0, 1e-18), (1e3, 1e-20)] };
    let st = Stable(en, d);
    let su = Setup(clk, d) { ts: 1n };
    let ho = Hold(clk, d) { th: 1n };
    let ine = inertial(v, tpd);
    let mp = MinPulse(d) { w: 1n };
}
";

/// What the generics group's placement test reads from the root crate's call and placement expressions.
struct GroupItems;

impl GroupItems {
    /// The declaration the callee `name` (with or without a turbofish) of the root crate resolves to.
    fn resolved<'d>(design: &'d Design, name: &str) -> Option<piperine_language::pom::Declaration<'d>> {
        let expr = design.root_crate().declarations().into_iter().flat_map(|d| d.expressions()).find(|e| e.text().split("::<").next() == Some(name) && matches!(e.resolution(), PomResolution::Declaration(_)))?;
        match expr.resolution() {
            PomResolution::Declaration(id) => Some(design.declaration(id)),
            _ => None,
        }
    }
}

#[test]
fn each_generics_group_item_resolves_to_its_std_declaration() {
    // GN-27 AC 1: no item of L58's generics group stands for a checker intrinsic: each one written in a
    // project resolves to the declaration written in its `std` file, and the project builds clean
    let design = Design::builder().source("top.msl", GROUP_SOURCE).build();
    assert_eq!(StdDesign::codes(&design), Vec::<String>::new(), "{:?}", design.diagnostics());
    for (name, file) in GENERICS_GROUP {
        let decl = GroupItems::resolved(&design, name).unwrap_or_else(|| panic!("`{name}` resolves to a declaration"));
        assert!(decl.owning_crate().is_std(), "`{name}` is declared in std");
        assert_eq!(decl.file().name().rsplit('/').next(), Some(file), "`{name}` is declared in {file}");
        assert!(decl.as_module().is_some() || decl.as_function().is_some_and(|f| !f.is_intrinsic()), "`{name}` has a source body");
    }
}

/// The items of L58's generics group, each placed or called by a source of its own under `Top`: the placement is the
/// source a user writes for the item, over the real standard library.
struct GenericsGroup;

impl GenericsGroup {
    /// The head every source shares: a mode enum with a `Default` for `inertial`.
    const HEAD: &'static str = "#[derive(Repr, PartialEq)]\nenum Mode { Idle, Run }\nimpl Default for Mode { fn default() -> Mode { Mode::Idle } }\n";

    /// `(item, source)`: the source places the item from `Top`.
    fn sources() -> Vec<(&'static str, String)> {
        let top = |items: &str| format!("{}module Top() {{ signal a: Electrical; signal b: Electrical; signal clk: Bit = false; signal d: Bit<u8> = 0; signal m: Bit<Mode> = Mode::Idle; {items} }}\n", Self::HEAD);
        vec![
            ("Short", top("let s = Short(a, b);")),
            ("since", top("let w = since(d);")),
            ("idt", top("let i = idt(1.0, Some(0.0));")),
            ("idtmod", top("let i = idtmod(1.0, Some(0.0), 1.0, Some(0.0));")),
            ("zi_nd", top("let z = zi_nd::<1, 1>(1.0, 1u) { num: [0.5], den: [-0.5] };")),
            ("zi_np", top("let z = zi_np::<1, 1>(1.0, 1u) { num: [0.5], poles: [(0.5, 0.0)] };")),
            ("zi_zd", top("let z = zi_zd::<1, 1>(1.0, 1u) { zeros: [(0.5, 0.0)], den: [-0.5] };")),
            ("zi_zp", top("let z = zi_zp::<1, 1>(1.0, 1u) { zeros: [(0.5, 0.0)], poles: [(0.5, 0.0)] };")),
            ("laplace_nd", top("let l = laplace_nd::<1, 2>(1.0) { num: [1.0], den: [1.0, 1u] };")),
            ("laplace_np", top("let l = laplace_np::<1, 1>(1.0) { num: [1.0], poles: [(-1M, 0.0)] };")),
            ("laplace_zd", top("let l = laplace_zd::<0, 2>(1.0) { zeros: [], den: [1.0, 1u] };")),
            ("laplace_zp", top("let l = laplace_zp::<0, 1>(1.0) { zeros: [], poles: [(-1M, 0.0)] };")),
            ("noise_table", format!("{}module Top() {{ signal a: Electrical; }}\nanalog for Top {{ i(a, gnd) +> v(a, gnd) / 1k + noise_table::<2>(\"t\") {{ table: [(1k, 1e-18), (10k, 4e-18)] }}; }}\n", Self::HEAD)),
            ("Stable", top("let s = Stable(clk, d);")),
            ("Setup", top("signal viol: Bit; let s = Setup(clk, d, viol) { ts: 1n };")),
            ("Hold", top("let h = Hold(clk, d) { th: 1n };")),
            ("MinPulse", top("let p = MinPulse(clk) { w: 1n };")),
            ("inertial", top("let i = inertial(m, 1n);")),
            // `inertial::<Driven>` of an expression over a net the model declares
            ("TribufDelayed", format!("{}nature Line; impl Discrete<Driven> for Line {{}}\nimpl Resolve<Driven> for Line {{ fn resolve<const N: usize>(drives: [Driven; N]) -> Driven {{ Driven::strongest(drives) }} }}\nmodule Top() {{ signal n: Line; let t = TribufDelayed(n, true, true); }}\n", Self::HEAD)),
            ("cast", format!("{}\ndigital for Top {{ on at(1n) {{ let c = cast::<u8, u8>(d); }} }}\n", top(""))),
            ("same", format!("{}\ndigital for Top {{ on at(1n) {{ let e = same(d, d); }} }}\n", top(""))),
        ]
    }
}

#[test]
fn no_generics_group_item_is_refused_because_generic() {
    // GN-27 AC 1: every item of the group places or is called, and nothing it is refused for names "generic": a form that
    // is still refused would name its own form (`a_blocked_item_is_refused_naming_its_form`)
    for (item, source) in GenericsGroup::sources() {
        let design = SourceElaboration::design(&source);
        assert!(design.diagnostics().is_empty(), "{item}: the source must be clean: {:?}", design.diagnostics().iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())).collect::<Vec<_>>());
        if let Err(found) = piperine_language::elaboration::Elaborator::new(&design).run("Top") {
            let messages: Vec<String> = found.iter().map(|d| d.diagnostic.message.clone()).collect();
            assert!(messages.iter().all(|message| !message.to_lowercase().contains("generic")), "{item} is refused because it is generic: {messages:?}");
            panic!("{item} does not elaborate: {messages:?}");
        }
    }
}

#[test]
fn a_blocked_item_is_refused_naming_its_form() {
    // GN-27 AC 2 (DE1, L33): a generic module that places an `extern` module is refused naming the `extern` module, never
    // "generic": the refusal names the form that blocks the item
    let source = "#[link(\"x.osdi\", model = \"x\")]\nextern \"osdi\" module Foreign(a: Electrical) { }\nmodule Wrap<N: Nature>(a: N) { let f = Foreign(a); }\nmodule Top() { signal a: Electrical; let w = Wrap::<Electrical>(a); }\n";
    let design = SourceElaboration::design(source);
    let refused = match piperine_language::elaboration::Elaborator::new(&design).run("Top") {
        Ok(_) => panic!("an extern module is not placed yet (L33)"),
        Err(found) => found.iter().map(|d| d.diagnostic.message.clone()).collect::<Vec<_>>(),
    };
    let text = refused.join(" | ");
    assert!(text.to_lowercase().contains("extern"), "the refusal names the form: {text}");
    assert!(!text.to_lowercase().contains("generic"), "never `generic`: {text}");
}

/// The functions over a carrier as `std::core` declares them.
struct CarrierFunction;

impl CarrierFunction {
    /// The function `name` of `core.msl`: its result, its stage, and each parameter with its type.
    fn declared(design: &Design, name: &str) -> (String, Option<Stage>, Vec<(String, String)>) {
        let found = StdDesign::declared_in_file(design, "core", name);
        assert_eq!(found.len(), 1, "one declaration of `{name}` in core.msl");
        let function = found[0].as_function().unwrap_or_else(|| panic!("`{name}` is a function"));
        assert!(function.is_intrinsic() && function.body().is_none(), "`{name}` is an `extern \"intrinsic\"` function");
        let bounds: Vec<String> = function.generics().first().map_or_else(Vec::new, |carrier| carrier.bounds().iter().map(|bound| bound.text().to_string()).collect());
        assert_eq!(bounds, ["Continuous"], "the first parameter of `{name}` is a carrier");
        let result = function.return_type().map_or_else(String::new, |result| result.text().to_string());
        let parameters = function.params().into_iter().map(|parameter| (parameter.name().unwrap_or_default().to_string(), parameter.value_type().map_or_else(String::new, |ty| ty.text().to_string()))).collect();
        (result, Stage::declared_by(design, found[0].id()), parameters)
    }

    /// `parameters` as owned pairs.
    fn pairs(parameters: &[(&str, &str)]) -> Vec<(String, String)> {
        parameters.iter().map(|(name, ty)| (name.to_string(), ty.to_string())).collect()
    }
}

#[test]
fn hist01_ac1_declare_ddt_delay_last_accepted_convolve_functions_over_carrier() {
    // HIST-01 AC 1 (§14 rule 3a, §22.8.1): the five are intrinsic functions bounded by `N: Continuous`, the first parameter the
    // carrier and `b` the second node; `ddt` takes no tolerance
    let design = StdDesign::embedded();
    assert_eq!(CarrierFunction::declared(&design, "ddt"), ("f64".to_string(), Some(Stage::Continuous), CarrierFunction::pairs(&[("a", "N"), ("b", "Option<N>")])));
    let delay = CarrierFunction::pairs(&[("a", "N"), ("td", "f64"), ("order", "Option<DelayInterpolation>"), ("b", "Option<N>")]);
    assert_eq!(CarrierFunction::declared(&design, "delay"), ("f64".to_string(), Some(Stage::Continuous), delay));
    let within = CarrierFunction::pairs(&[("a", "N"), ("td", "f64"), ("max", "f64"), ("order", "Option<DelayInterpolation>"), ("b", "Option<N>")]);
    assert_eq!(CarrierFunction::declared(&design, "delay_within"), ("f64".to_string(), Some(Stage::Continuous), within));
    let convolve = CarrierFunction::pairs(&[("a", "N"), ("second_integral", "K"), ("steady", "f64"), ("response", "R"), ("reltol", "Option<f64>"), ("abstol", "Option<f64>"), ("b", "Option<N>")]);
    assert_eq!(CarrierFunction::declared(&design, "convolve"), ("f64".to_string(), Some(Stage::Continuous), convolve));
    // the language items name functions, so a call of one places nothing
    for item in [LanguageItem::Ddt, LanguageItem::Delay, LanguageItem::Convolve, LanguageItem::LastAccepted] {
        assert!(item.is_core_function() && !item.is_core_module() && item.reads_a_carrier_history(), "{item:?}");
    }
}

#[test]
fn hist01_ac6_declare_cross_limit_functions_and_above_absdelta_last_crossing_modules() {
    // HIST-01 AC 6 (§13 rule 22, §14.7, §22.2.5 to §22.2.7): `cross` and `limit` are intrinsic functions over a carrier, `b` the second
    // node of the branch; the three operators built on them are modules whose first parameter is one carrier
    let design = StdDesign::embedded();
    let cross = CarrierFunction::pairs(&[("a", "N"), ("b", "Option<N>"), ("ttol", "Option<f64>"), ("etol", "Option<f64>")]);
    assert_eq!(CarrierFunction::declared(&design, "cross"), ("Event".to_string(), Some(Stage::Continuous), cross));
    let limit = CarrierFunction::pairs(&[("a", "N"), ("f", "F"), ("seed", "Option<f64>"), ("b", "Option<N>")]);
    assert_eq!(CarrierFunction::declared(&design, "limit"), ("f64".to_string(), Some(Stage::Continuous), limit));
    for item in [LanguageItem::Cross, LanguageItem::Limit] {
        assert!(item.is_core_function() && !item.is_core_module() && item.reads_a_carrier() && !item.reads_a_carrier_history(), "{item:?}");
    }
    let core: Vec<LanguageItem> = LanguageItem::all().filter(|item| item.is_core_module()).collect();
    assert_eq!(core, [LanguageItem::At, LanguageItem::Noise], "the two core modules left");
    for (operator, result) in [("above", "Event"), ("absdelta", "Event"), ("last_crossing", "f64")] {
        let module = design.std_crate().find(&format!("analog::{operator}")).and_then(|found| found.as_module()).unwrap_or_else(|| panic!("std declares the module {operator}"));
        let first = module.ports().into_iter().next().unwrap_or_else(|| panic!("{operator} has a first port"));
        assert_eq!((first.name(), first.value_type().text()), (Some("a"), "N"), "{operator}");
        assert_eq!(module.result_type().map(|ty| ty.text()), Some(result), "{operator}");
    }
}

#[test]
fn sm18_ac1_declare_std_core_function_last_accepted_over_carrier() {
    // SM-18 AC 1 (§14.15): `#[stage(solve)] fn last_accepted<N: Continuous>(a: N, b: Option<N>) -> Option<f64>`
    let design = StdDesign::embedded();
    let declared = ("Option<f64>".to_string(), Some(Stage::Solve), CarrierFunction::pairs(&[("a", "N"), ("b", "Option<N>")]));
    assert_eq!(CarrierFunction::declared(&design, "last_accepted"), declared);
}

/// What `std` declares of a named item, read through the POM of the embedded library.
struct StdItem;

impl StdItem {
    /// The names no namespace item of `std` takes: the spellings of the prelude families (`uN`, `iN`, `fN`, `usize`, `isize`),
    /// the keyword `gnd` and the methods of the carrier traits, which `std::core` declares inside its traits only.
    const LANGUAGE_NAMES: [&'static str; 10] = ["uN", "iN", "fN", "usize", "isize", "gnd", "changed", "prev", "others", "inflow"];

    /// The generic parameter names of the struct `std::<path>`, and whether it is an intrinsic struct.
    fn intrinsic_struct(design: &Design, path: &str) -> (Vec<String>, bool) {
        let declared = design.std_crate().find(path).unwrap_or_else(|| panic!("std declares `{path}`"));
        let structure = declared.as_struct().unwrap_or_else(|| panic!("`{path}` is a struct"));
        let generics = structure.generics().iter().map(|g| g.name().unwrap_or_default().to_string()).collect();
        (generics, structure.is_intrinsic())
    }
}

#[test]
fn name02_ac1_declare_bool_str_event_uint_const_n() {
    let design = StdDesign::embedded();
    for name in ["bool", "str", "Event"] {
        assert_eq!(StdItem::intrinsic_struct(&design, &format!("core::{name}")), (Vec::new(), true), "`{name}` is a plain intrinsic struct");
    }
    for name in ["UInt", "Int", "Float"] {
        assert_eq!(StdItem::intrinsic_struct(&design, &format!("core::{name}")), (vec!["N".to_string()], true), "`{name}` is an intrinsic struct over `const N: usize`");
    }
}

#[test]
fn name04_ac1_declare_changed_prev_changes_v_others_shared() {
    let design = StdDesign::embedded();
    let traits: [(&str, &[&str], &[&str]); 3] = [("Changes", &["V"], &["changed", "prev"]), ("Shared", &["V"], &["others"]), ("Conserved", &[], &["inflow"])];
    for (name, generics, methods) in traits {
        let declared = design.std_crate().find(&format!("core::{name}")).unwrap_or_else(|| panic!("std declares `{name}`"));
        let found = declared.as_trait().unwrap_or_else(|| panic!("`{name}` is a trait"));
        assert!(found.is_intrinsic(), "`{name}` is an intrinsic trait");
        let written: Vec<String> = found.generics().iter().map(|parameter| parameter.name().unwrap_or_default().to_string()).collect();
        assert_eq!(written, generics, "the generic parameters of `{name}`");
        let declared_methods: Vec<String> = found.items().iter().filter_map(|item| item.name().map(String::from)).collect();
        assert_eq!(declared_methods, methods, "the methods of `{name}`");
        assert_eq!(found.impls().len(), 1, "`{name}` has one blanket impl in std");
    }
}

/// What a trait of `std::traits` declares: its generic parameters and its functions or constants, in order.
struct TraitShape {
    /// The path of the trait from the root of `std`.
    path: &'static str,
    /// The names of its generic parameters.
    generics: &'static [&'static str],
    /// The names of its items.
    items: &'static [&'static str],
}

impl TraitShape {
    /// The operator traits of H.10, the ordering functions of H.8 and the iterator traits of H.7.
    const OPERATORS: [TraitShape; 12] = [
        TraitShape { path: "traits::Add", generics: &["Rhs", "Out"], items: &["add"] },
        TraitShape { path: "traits::Sub", generics: &["Rhs", "Out"], items: &["sub"] },
        TraitShape { path: "traits::Mul", generics: &["Rhs", "Out"], items: &["mul"] },
        TraitShape { path: "traits::Div", generics: &["Rhs", "Out"], items: &["div"] },
        TraitShape { path: "traits::Rem", generics: &["Rhs", "Out"], items: &["rem"] },
        TraitShape { path: "traits::Neg", generics: &["Out"], items: &["neg"] },
        TraitShape { path: "traits::PartialOrd", generics: &["Rhs"], items: &["lt", "le", "gt", "ge"] },
        TraitShape { path: "traits::Zero", generics: &[], items: &["ZERO"] },
        TraitShape { path: "traits::IntoIterator", generics: &["T"], items: &["into_iter"] },
        TraitShape { path: "traits::Try", generics: &["T", "R"], items: &["branch"] },
        TraitShape { path: "traits::Omittable", generics: &[], items: &["omitted"] },
        TraitShape { path: "traits::Lift", generics: &["U"], items: &["lift"] },
    ];

    /// The shape `std` declares for this trait.
    fn declared(&self, design: &Design) -> (Vec<String>, Vec<String>) {
        let declared = design.std_crate().find(self.path).unwrap_or_else(|| panic!("std declares `{}`", self.path));
        let found = declared.as_trait().unwrap_or_else(|| panic!("`{}` is a trait", self.path));
        let generics = found.generics().iter().map(|parameter| parameter.name().unwrap_or_default().to_string()).collect();
        let items = found.items().iter().filter_map(|item| item.name().map(String::from)).collect();
        (generics, items)
    }
}

#[test]
fn the_operator_traits_are_declared_with_their_signatures() {
    let design = StdDesign::embedded();
    for shape in TraitShape::OPERATORS {
        let (generics, items) = shape.declared(&design);
        assert_eq!(generics, shape.generics, "the generic parameters of `{}`", shape.path);
        assert_eq!(items, shape.items, "the items of `{}`", shape.path);
    }
}

#[test]
fn name11_ac1_declare_logicalor_rhs_self_out_self_logicaland() {
    let design = StdDesign::embedded();
    for (path, method) in [("traits::LogicalOr", "logical_or"), ("traits::LogicalAnd", "logical_and")] {
        let declared = design.std_crate().find(path).unwrap_or_else(|| panic!("std declares `{path}`"));
        let found = declared.as_trait().unwrap_or_else(|| panic!("`{path}` is a trait"));
        let generics: Vec<String> = found.generics().iter().map(|parameter| parameter.name().unwrap_or_default().to_string()).collect();
        assert_eq!(generics, ["Rhs", "Out"], "the generic parameters of `{path}`");
        let items: Vec<String> = found.items().iter().filter_map(|item| item.name().map(String::from)).collect();
        assert_eq!(items, [method], "the function of `{path}`");
        assert_eq!(found.impls().len(), 2, "`{path}` is implemented for `bool` and for `Event`");
    }
}

#[test]
fn try_and_control_flow_are_declared() {
    let design = StdDesign::embedded();
    let (generics, items) = TraitShape { path: "traits::Try", generics: &[], items: &[] }.declared(&design);
    assert_eq!((generics, items), (vec!["T".to_string(), "R".to_string()], vec!["branch".to_string()]));
    let control_flow = design.std_crate().find("traits::ControlFlow").expect("std declares `ControlFlow`");
    let found = control_flow.as_enum().expect("`ControlFlow` is an enum");
    let variants: Vec<String> = found.variants().iter().filter_map(|variant| variant.name().map(String::from)).collect();
    assert_eq!(variants, ["Continue", "Break"]);
}

#[test]
fn omittable_and_lift_are_declared() {
    let design = StdDesign::embedded();
    for (path, generics, item) in [("traits::Omittable", Vec::<String>::new(), "omitted"), ("traits::Lift", vec!["U".to_string()], "lift")] {
        let (found_generics, items) = TraitShape { path, generics: &[], items: &[] }.declared(&design);
        assert_eq!(found_generics, generics, "the generic parameters of `{path}`");
        assert_eq!(items, [item], "the function of `{path}`");
    }
}

#[test]
fn name12_ac1_declare_std_trait_try_t_r_fn() {
    let design = StdDesign::embedded();
    let declared = design.std_crate().find("traits::Try").expect("std declares `Try`");
    let found = declared.as_trait().expect("`Try` is a trait");
    let generics: Vec<String> = found.generics().iter().map(|parameter| parameter.name().unwrap_or_default().to_string()).collect();
    assert_eq!(generics, ["T", "R"]);
    let branch = found.items().into_iter().next().expect("`Try` declares `branch`");
    assert_eq!(branch.name(), Some("branch"));
    assert!(branch.as_function().is_some_and(|function| function.body().is_none()), "`branch` is declared without a body: every impl writes it");
}

#[test]
fn name13_ac1_declare_option_t_std_enum_derive_appendix() {
    let design = StdDesign::embedded();
    let declared = design.std_crate().find("option::Option").expect("std declares `Option`");
    let found = declared.as_enum().expect("`Option` is an ordinary enum");
    let derived: Vec<&str> = declared.attribute("derive").expect("`Option` has a derive").paths().into_iter().map(|path| path.text()).collect();
    assert_eq!(derived, ["Repr", "PartialEq", "Eq", "PartialOrd", "Ord", "Hash", "Debug"]);
    let variants: Vec<String> = found.variants().iter().filter_map(|variant| variant.name().map(String::from)).collect();
    assert_eq!(variants, ["None", "Some"]);
    let appendix = std::fs::read_to_string(piperine_repository_guards::SourceTree::workspace_root().join("docs/spec/appendix_h_library.md")).expect("appendix H");
    assert!(appendix.contains("#[derive(..)] pub enum Option<T> { None, Some(T) }"), "Appendix H.4 states the declaration");
}

/// The types a number operator trait is implemented for, read from the impls `std` writes.
struct OperatorImpls;

impl OperatorImpls {
    /// The self types of the impls of the trait `std::<path>`, as written; those of a device model's own types (`std::spice`) are
    /// left out, as its file alone names them.
    fn self_types(design: &Design, path: &str) -> BTreeSet<String> {
        let declared = design.std_crate().find(path).unwrap_or_else(|| panic!("std declares `{path}`"));
        declared.as_trait().unwrap_or_else(|| panic!("`{path}` is a trait")).impls().iter().filter(|implementation| !Self::of_a_device_model(**implementation)).map(|implementation| implementation.self_value_type().text().to_string()).collect()
    }

    /// Whether `implementation` stands in a file of `std::spice`.
    fn of_a_device_model(implementation: Impl<'_>) -> bool {
        implementation.file().path().is_some_and(|path| path.components().any(|part| part.as_os_str() == "spice"))
    }
}

#[test]
fn every_number_type_implements_its_operators() {
    let design = StdDesign::embedded();
    let wanted = |types: &[&str]| types.iter().map(|name| name.to_string()).collect::<BTreeSet<String>>();
    // `SFix` and `UFix` add, subtract and multiply, and declare no `Div` (§22.1.9 rule 3)
    for operator in ["Add", "Sub", "Mul"] {
        assert_eq!(OperatorImpls::self_types(&design, &format!("traits::{operator}")), wanted(&["UInt<N>", "Int<N>", "Float<N>", "Complex", "SFix<N, F>", "UFix<N, F>"]), "`{operator}` is implemented for each number family, `Complex` (§22.14) and the fixed-point types");
    }
    assert_eq!(OperatorImpls::self_types(&design, "traits::Div"), wanted(&["UInt<N>", "Int<N>", "Float<N>", "Complex"]), "`Div` is implemented for each number family and for `Complex` (§22.14)");
    assert_eq!(OperatorImpls::self_types(&design, "traits::Rem"), wanted(&["UInt<N>", "Int<N>", "Float<N>"]), "`Rem` is implemented for each number family");
    assert_eq!(OperatorImpls::self_types(&design, "traits::Neg"), wanted(&["UInt<N>", "Int<N>", "Float<N>", "Complex", "SFix<N, F>"]), "`Neg` is implemented for each number family (§1.5.20) and the signed types");
    assert_eq!(OperatorImpls::self_types(&design, "traits::PartialEq"), wanted(&["UInt<N>", "Int<N>", "Float<N>", "Logic<N>", "bool", "str"]), "the numbers, `bool` and `str` in `std::numbers`, and `Logic<N>` in `std::logic`");
    assert_eq!(OperatorImpls::self_types(&design, "traits::PartialOrd"), wanted(&["UInt<N>", "Int<N>", "Float<N>", "str"]), "`bool` has no ordering");
}

#[test]
fn reversible_is_declared_with_its_impls() {
    let design = StdDesign::embedded();
    let (generics, items) = TraitShape { path: "sequences::Reversible", generics: &[], items: &[] }.declared(&design);
    assert_eq!((generics, items), (vec!["T".to_string()], vec!["rev".to_string()]));
    let wanted = |types: &[&str]| types.iter().map(|name| name.to_string()).collect::<BTreeSet<String>>();
    assert_eq!(OperatorImpls::self_types(&design, "sequences::Reversible"), wanted(&["Iterator<T>", "Range<T>"]), "the reversible iterators are one type, whose reversibility the core tracks, and the ranges over an integer");
    assert_eq!(OperatorImpls::self_types(&design, "traits::IntoIterator"), wanted(&["[T; N]", "Range<T>", "Iterator<T>"]));
    assert_eq!(OperatorImpls::self_types(&design, "traits::Zero"), wanted(&["UInt<N>", "Int<N>", "Float<N>"]));
}

#[test]
fn every_iterator_method_of_a_range_is_declared_in_std() {
    // NAME-09 (§1.5.11, H.6): the inherent impls of `Range<T>` declare each method of `Iterator<T>` (H.7), so a method of a range is
    // found by the one lookup of any method, with no rule of its own.
    let design = StdDesign::embedded();
    // the methods an impl for the type declares, the inherent ones and those of a trait the type implements (`rev` of `Reversible`)
    let methods_of = |self_type: &str| -> BTreeSet<String> {
        design
            .std_crate()
            .declarations()
            .into_iter()
            .filter_map(|declaration| declaration.as_impl().filter(|implementation| implementation.self_value_type().text() == self_type))
            .flat_map(|implementation| implementation.items())
            .filter(|item| item.as_function().is_some())
            .filter_map(|item| item.name().map(String::from))
            .collect()
    };
    let iterator = methods_of("Iterator<T>");
    assert!(iterator.len() >= 10, "the iterator methods: {iterator:?}");
    let range = methods_of("Range<T>");
    let missing: Vec<&String> = iterator.iter().filter(|name| !range.contains(*name)).collect();
    assert!(missing.is_empty(), "Iterator methods a range does not declare: {missing:?}");
}

#[test]
fn every_number_type_declares_its_constants() {
    let design = StdDesign::embedded();
    let constants_of = |self_type: &str| -> Vec<String> {
        design
            .std_crate()
            .declarations()
            .into_iter()
            .filter_map(|declaration| declaration.as_impl().filter(|implementation| implementation.trait_path().is_none() && implementation.self_value_type().text() == self_type))
            .flat_map(|implementation| implementation.items())
            .filter(|item| item.as_const().is_some())
            .filter_map(|item| item.name().map(String::from))
            .collect()
    };
    for integer in ["UInt<N>", "Int<N>"] {
        assert_eq!(constants_of(integer), ["MIN", "MAX", "BITS"], "{integer}");
    }
    for width in ["Float<16>", "Float<32>", "Float<64>", "Float<128>"] {
        assert_eq!(constants_of(width), ["EPSILON", "MIN_POSITIVE", "MAX", "MIN", "INFINITY", "NEG_INFINITY", "NAN", "PI", "TAU", "E", "SQRT_2", "LN_2", "LN_10", "LOG2_E", "LOG10_E", "FRAC_1_SQRT_2"], "{width}");
    }
}

/// The math constants of the float types, each the correctly rounded value of its width.
#[test]
fn name14_ac1_declare_pi_tau_e_associated_constants_float() {
    use piperine_numbers::decimal::DecimalText;
    use piperine_numbers::format::BinaryFormat;
    let source = include_str!("../../std/numbers.msl");
    // each constant with fifty digits (longer than the 36 the library writes and than the 34 an `f128` holds) and the
    // values of Rust's own `f32` and `f64` constants, which are correctly rounded
    let wanted = [
        ("PI", "3.14159265358979323846264338327950288419716939937510", std::f32::consts::PI, std::f64::consts::PI),
        ("TAU", "6.28318530717958647692528676655900576839433879875021", std::f32::consts::TAU, std::f64::consts::TAU),
        ("E", "2.71828182845904523536028747135266249775724709369995", std::f32::consts::E, std::f64::consts::E),
        ("SQRT_2", "1.41421356237309504880168872420969807856967187537694", std::f32::consts::SQRT_2, std::f64::consts::SQRT_2),
        ("LN_2", "0.69314718055994530941723212145817656807550013436025", std::f32::consts::LN_2, std::f64::consts::LN_2),
        ("LN_10", "2.30258509299404568401799145468436420760110148862877", std::f32::consts::LN_10, std::f64::consts::LN_10),
        ("LOG2_E", "1.44269504088896340735992468100189213742664595415298", std::f32::consts::LOG2_E, std::f64::consts::LOG2_E),
        ("LOG10_E", "0.43429448190325182765112891891660508229439700580366", std::f32::consts::LOG10_E, std::f64::consts::LOG10_E),
        ("FRAC_1_SQRT_2", "0.70710678118654752440084436210484903928483593768847", std::f32::consts::FRAC_1_SQRT_2, std::f64::consts::FRAC_1_SQRT_2),
    ];
    for (width, format) in [(16, BinaryFormat::HALF), (32, BinaryFormat::SINGLE), (64, BinaryFormat::DOUBLE), (128, BinaryFormat::QUAD)] {
        let start = source.find(&format!("impl Float<{width}> {{")).expect("the impl of the width");
        let block = &source[start..start + source[start..].find("\n}\n").expect("the end of the impl")];
        for (name, reference, single, double) in wanted {
            let line = block.lines().find(|line| line.trim_start().starts_with(&format!("pub const {name}: Self = "))).unwrap_or_else(|| panic!("f{width} declares {name}"));
            let text = line.split('=').nth(1).expect("a value").trim().trim_end_matches(';');
            let declared = DecimalText::nearest(text, format).expect("a decimal literal");
            let correct = DecimalText::nearest(reference, format).expect("the reference");
            assert_eq!(declared, correct, "f{width}::{name} is the correctly rounded value of its width");
            match width {
                32 => assert_eq!(declared, u128::from(single.to_bits()), "f32::{name} is Rust's"),
                64 => assert_eq!(declared, u128::from(double.to_bits()), "f64::{name} is Rust's"),
                _ => {}
            }
        }
    }
}

#[test]
fn every_cast_row_has_its_impl() {
    let design = StdDesign::embedded();
    let declared = design.std_crate().find("core::As").expect("std declares As");
    let pairs = declared
        .as_trait()
        .expect("As is a trait")
        .impls()
        .iter()
        .map(|implementation| format!("{} -> {}", implementation.self_value_type().text(), implementation.trait_path().map(|path| path.text().to_string()).unwrap_or_default()))
        .collect::<BTreeSet<String>>();
    let mut rows = BTreeSet::new();
    for from in ["UInt<N>", "Int<N>"] {
        for to in ["UInt<M>", "Int<M>", "Float<M>"] {
            rows.insert(format!("{from} -> As<{to}>"));
        }
    }
    for to in ["UInt<M>", "Int<M>", "Float<M>"] {
        rows.insert(format!("Float<N> -> As<{to}>"));
    }
    for to in ["UInt<M>", "Int<M>"] {
        rows.insert(format!("bool -> As<{to}>"));
        // the enum row: an enum without fields, by the engine's `EnumWithoutFields` (`impl<T: EnumWithoutFields, ..> As<..> for T`)
        rows.insert(format!("T -> As<{to}>"));
    }
    assert_eq!(pairs, rows, "one impl per row of 1.4.5 that a type can write, the enum row over `EnumWithoutFields`; the identity row a definition");
}

#[test]
fn name14_ac2_declare_std_constants_names_values() {
    let design = StdDesign::embedded();
    let value = |name: &str| -> f64 { StdDesign::const_text(&design, &format!("constants::{name}")).parse().unwrap_or_else(|e| panic!("{name}: {e}")) };
    let wanted = [
        ("PI", std::f64::consts::PI),
        ("EULER_NUMBER", std::f64::consts::E),
        ("ELEMENTARY_CHARGE", 1.602176634e-19),
        ("BOLTZMANN_CONSTANT", 1.380649e-23),
        ("PLANCK_CONSTANT", 6.62607015e-34),
        ("SPEED_OF_LIGHT", 299792458.0),
        ("ELECTRIC_CONSTANT", 8.8541878128e-12),
        ("MAGNETIC_CONSTANT", 1.25663706212e-6),
        ("CELSIUS_TO_KELVIN", 273.15),
        ("AMBIENT_TEMPERATURE", 300.15),
        ("DEFAULT_MULTIPLICITY", 1.0),
    ];
    for (name, expected) in wanted {
        assert_eq!(value(name), expected, "{name}");
    }
    assert_eq!(StdDesign::const_text(&design, "constants::inf"), "1.0 / 0.0");
    for removed in ["Q", "K_B", "EPS0", "E"] {
        assert!(design.std_crate().find(&format!("constants::{removed}")).is_none(), "`{removed}` is removed with no second name");
    }
}

#[test]
fn sm21_ac1_keep_std_spice_constants_exactly_ten_names() {
    let design = crate::spice::SpiceLibrary::design();
    let namespace = design.std_crate().find("spice::constants").and_then(|found| found.as_namespace()).expect("the namespace");
    let mut names: Vec<String> = namespace.items().into_iter().filter(|item| item.is_pub()).filter_map(|item| item.name().map(str::to_string)).collect();
    names.sort();
    let mut wanted: Vec<String> = ["CHARGE", "BOLTZMANN", "PLANCK", "VACUUM_PERMEABILITY", "VACUUM_PERMITTIVITY", "SILICON_DIOXIDE_RELATIVE_PERMITTIVITY", "SILICON_DIOXIDE_PERMITTIVITY", "REFERENCE_TEMPERATURE", "BOLTZMANN_OVER_CHARGE", "VT0"].map(String::from).to_vec();
    wanted.sort();
    assert_eq!(names, wanted, "std::spice::constants keeps the ten names that have ngspice-47's digits");
}

#[test]
fn name14_ac4_hold_no_constant_name_prelude_std_spice() {
    let design = crate::spice::SpiceLibrary::design();
    let names_of = |path: &str| -> BTreeSet<String> {
        let namespace = design.std_crate().find(path).and_then(|found| found.as_namespace()).unwrap_or_else(|| panic!("{path} is a namespace"));
        namespace.items().into_iter().filter(|item| item.is_pub()).filter_map(|item| item.name().map(str::to_string)).collect()
    };
    let shared: Vec<String> = names_of("constants").intersection(&names_of("spice::constants")).cloned().collect();
    assert!(shared.is_empty(), "a name in both the prelude constants and std::spice::constants: {shared:?}");
}

#[test]
fn the_capability_traits_of_a_nature_are_declared() {
    let design = StdDesign::embedded();
    let declared = |path: &str| design.std_crate().find(path).and_then(|found| found.as_trait()).unwrap_or_else(|| panic!("std declares the trait `{path}`"));
    for (path, generics) in [("core::Potential", 1), ("core::Flow", 1), ("core::Continuous", 0), ("core::Conservative", 0), ("core::Discrete", 1)] {
        assert_eq!(declared(path).generics().len(), generics, "{path}");
    }
    for path in ["core::Potential", "core::Flow"] {
        let constants: Vec<String> = declared(path).items().into_iter().filter(|item| item.as_const().is_some()).filter_map(|item| item.name().map(String::from)).collect();
        assert_eq!(constants, ["UNITS", "ABSTOL"], "{path} declares its two constants with defaults");
    }
    // the defaults a nature without its own takes (Appendix C.2): no units, an absolute tolerance of 1u for a potential and 1p for a flow
    let core = include_str!("../../std/core.msl");
    for (header, tolerance) in [("pub trait Potential<", "const ABSTOL: f64 = 1u;"), ("pub trait Flow<", "const ABSTOL: f64 = 1p;")] {
        let start = core.find(header).unwrap_or_else(|| panic!("core.msl declares `{header}`"));
        let block = &core[start..start + core[start..].find("\n}\n").expect("the end of the trait")];
        assert!(block.contains("const UNITS: str = \"\";") && block.contains(tolerance), "{header}: the defaults are no units and `{tolerance}`");
    }
    let continuous: BTreeSet<String> = OperatorImpls::self_types(&design, "core::Continuous");
    let conservative: BTreeSet<String> = OperatorImpls::self_types(&design, "core::Conservative");
    assert_eq!(continuous, BTreeSet::from(["N".to_string()]), "the blanket impl of Continuous");
    assert_eq!(conservative, BTreeSet::from(["N".to_string()]), "the blanket impl of Conservative");
}

#[test]
fn name15_ac1_declare_v_i_temp_pwr_functions_bounded() {
    let design = StdDesign::embedded();
    for (name, bound) in [("v", "Potential<Voltage>"), ("i", "Flow<Current>"), ("temp", "Potential<Temperature>"), ("pwr", "Flow<Power>")] {
        let function = design.std_crate().find(&format!("carriers::{name}")).and_then(|found| found.as_function()).unwrap_or_else(|| panic!("std::carriers declares the function `{name}`"));
        let generics = function.generics();
        assert_eq!(generics.len(), 1, "`{name}` is generic over its nature");
        let bounds: Vec<&str> = generics[0].bounds().into_iter().map(|path| path.text()).collect();
        assert_eq!(bounds, [bound], "`{name}` is bounded by its quantity");
        assert_eq!(function.params().len(), 2, "`{name}` takes a node and an optional second one");
    }
    for nature in ["Electrical", "Thermal", "VSignal", "Bit"] {
        let declared = design.std_crate().find(&format!("carriers::{nature}")).and_then(|found| found.as_nature()).unwrap_or_else(|| panic!("std::carriers declares `{nature}`"));
        assert!(declared.declaration().children().iter().all(|child| child.as_generic_param().is_some()), "`{nature}` has no body, so no attribute of it names a probe");
    }
    for quantity in ["Voltage", "Current", "Temperature", "Power"] {
        assert!(design.std_crate().find(&format!("carriers::{quantity}")).and_then(|found| found.as_struct()).is_some(), "the quantity `{quantity}` is a unit struct");
    }
}

/// The integer and float methods of the survey: H.1 rules 9 to 13 and H.2 rules 12 to 14.
struct SurveyedMethods;

impl SurveyedMethods {
    /// The integer methods, in both the `UInt` and the `Int` impl.
    const INTEGER: [&'static str; 10] = ["abs_diff", "wrapping_add", "wrapping_sub", "wrapping_mul", "leading_zeros", "trailing_zeros", "count_ones", "rotate_left", "rotate_right", "div_euclid"];
    /// The float methods of the survey.
    const FLOAT: [&'static str; 8] = ["copysign", "mul_add", "to_degrees", "to_radians", "div_euclid", "cbrt", "exp_m1", "ln_1p"];

    /// The names of the functions of the inherent impl of `self_type` in `std`.
    fn declared(design: &Design, self_type: &str) -> Vec<String> {
        design
            .std_crate()
            .declarations()
            .into_iter()
            .filter_map(|declaration| declaration.as_impl().filter(|implementation| implementation.trait_path().is_none() && implementation.self_value_type().text() == self_type))
            .flat_map(|implementation| implementation.items())
            .filter(|item| item.as_function().is_some())
            .filter_map(|item| item.name().map(String::from))
            .collect()
    }
}

#[test]
fn the_surveyed_methods_are_declared() {
    let design = StdDesign::embedded();
    for (self_type, wanted) in [("UInt<N>", &SurveyedMethods::INTEGER[..]), ("Int<N>", &SurveyedMethods::INTEGER[..]), ("Float<N>", &SurveyedMethods::FLOAT[..])] {
        let declared = SurveyedMethods::declared(&design, self_type);
        for name in wanted {
            assert!(declared.iter().any(|found| found == name), "`{name}` is declared on {self_type}: {declared:?}");
        }
    }
    assert!(StdDesign::codes(&design).is_empty(), "the library has no diagnostic: {:?}", StdDesign::codes(&design));
}
#[test]
fn sm20_ac1_declare_voltagesource_currentsource_two_ports_template_param() {
    // SM-20 AC 1: `VoltageSource` and `CurrentSource` have the two ports `p` and `n` and the template param `waveform: W`,
    // `W: Waveform + Fn() -> f64 = no_waveform`, whose default `no_waveform {}` is none (the `GIVEN` of `Waveform` false)
    let design = StdDesign::embedded();
    for name in ["VoltageSource", "CurrentSource"] {
        let module = design.std_crate().find(&format!("spice::source::{}::{name}", if name == "VoltageSource" { "voltage_source" } else { "current_source" })).and_then(|d| d.as_module()).unwrap_or_else(|| panic!("std declares {name}"));
        let ports: Vec<(String, String)> = module.ports().iter().map(|port| (port.name().unwrap_or("").to_string(), port.value_type().text().to_string())).collect();
        assert_eq!(ports, [("p".to_string(), "Electrical".to_string()), ("n".to_string(), "Electrical".to_string())], "{name} lists two carriers");
        let generics = module.generics();
        assert_eq!(generics.len(), 1, "{name} has one generic parameter");
        assert_eq!(generics[0].name(), Some("W"));
        let bounds: Vec<&str> = generics[0].bounds().iter().map(|bound| bound.text()).collect();
        assert_eq!(bounds, ["Waveform", "Fn() -> f64"], "{name}'s template is a waveform with a value");
        assert!(generics[0].text().ends_with("= no_waveform"), "{name}'s template defaults to none: {}", generics[0].text());
        let waveform = module.param("waveform").unwrap_or_else(|| panic!("{name} has the param `waveform`"));
        assert_eq!(waveform.value_type().text(), "W");
        assert_eq!(waveform.default().map(|default| default.text()), Some("no_waveform {}"), "{name}'s waveform left out is none");
        let params: Vec<&str> = module.params().iter().filter_map(|param| param.name()).collect();
        assert!(["dc", "acmag", "acphase"].iter().all(|kept| params.contains(kept)), "{name} keeps its params: {params:?}");
    }
    // a placement that leaves the waveform out places `no_waveform`; one that binds `pulse` places `pulse`
    let source = "use std::spice::source::{CurrentSource, VoltageSource, pulse};\nmodule Top() {\n    signal a: Electrical;\n    signal b: Electrical;\n    let v1 = VoltageSource(a, gnd) { dc: Some(1.0) };\n    let i1 = CurrentSource(b, gnd) { waveform: pulse { v1: 0.0, v2: 1.0, tr: 1n, tf: 1n } };\n}\n";
    let ir = SourceElaboration::ir(source, "Top");
    let placed: Vec<String> = ir.instances().map(|instance| format!("{} {}", instance.path(), instance.body().name())).collect();
    let body = |path: &str| ir.instance_at(path).map(|instance| instance.body().name().to_string()).unwrap_or_else(|| panic!("no instance {path}: {placed:?}"));
    assert!(body("Top.v1").contains("module `no_waveform`"), "a source with no waveform places none: {placed:?}");
    assert!(body("Top.i1").contains("module `pulse`"), "a bound waveform is placed in its source: {placed:?}");
}

#[test]
fn the_sources_placed_as_written_on_main_are_refused() {
    // COMPAT-01, the row of the sources' placements as written on `main`: `VoltageSource {}(a, gnd, None)` and
    // `CurrentSource {}(a, gnd, Some(pulse { .. }()))` give a third connection to a source that lists two carriers (SM-20,
    // `E0312`); `BehavioralVoltageSource {}(y, gnd, 2.0 * v(a))` connects a number where the controls are an array of nodes,
    // which gives no length for `V` (SM-19, `E0181`)
    let source = "use std::spice::source::{BehavioralVoltageSource, CurrentSource, VoltageSource, pulse};\nmodule Top() {\n    signal a: Electrical;\n    signal b: Electrical;\n    signal y: Electrical;\n    let v1 = VoltageSource { dc: Some(1.0) }(a, gnd, None);\n    let i1 = CurrentSource {}(b, gnd, Some(pulse { v1: 0.0, v2: 1.0, tr: 1n, tf: 1n }()));\n    let b1 = BehavioralVoltageSource {}(y, gnd, 2.0 * v(a));\n}\n";
    let design = SourceElaboration::design(source);
    let mut found: Vec<(String, String)> = design.diagnostics().iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())).collect();
    if let Err(refused) = piperine_language::elaboration::Elaborator::new(&design).run("Top") {
        found.extend(refused.iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())));
    }
    let arity: Vec<&str> = found.iter().filter(|(code, _)| code == "E0312").map(|(_, message)| message.as_str()).collect();
    assert_eq!(arity, ["`VoltageSource` has 2 port(s), found 3 connection(s)", "`CurrentSource` has 2 port(s), found 3 connection(s)"], "{found:?}");
    let length: Vec<&str> = found.iter().filter(|(code, _)| code == "E0181").map(|(_, message)| message.as_str()).collect();
    let wanted = "cannot infer the const parameter `V` of `BehavioralVoltageSource`: no argument or expected type gives it; write it as `BehavioralVoltageSource::<..>` (§3.8.7)";
    // the third connection of `VoltageSource`, `None`, is read with no `Option` expected (§1.4.4, T175): its type is fixed by
    // no position, `E0181`, after the count it breaks
    // `None` is a variant of a generic enum like any other: its type parameter is the general `E0181` (no rule of its own, NAME-13)
    let none = "cannot infer the type parameter `T` of `Option`: no argument or expected type gives it; write it as `Option::<..>` (§3.8.7)";
    assert_eq!(length, [none, wanted], "{found:?}");
}

#[test]
fn the_behavioral_sources_take_a_law_over_their_controls() {
    // SM-19 AC 1 (the two sources of T519): `p`, `n` and `controls: [Electrical; V]`, the param `value: F` with
    // `F: Fn([Electrical; V], BehavioralEnvironment) -> f64`, the params of `asrcload.c` kept; `BehavioralEnvironment` holds
    // ngspice's `time`, `temper` and `hertz`
    let design = StdDesign::embedded();
    for name in ["BehavioralVoltageSource", "BehavioralCurrentSource"] {
        let module = design.std_crate().find(&format!("spice::source::behavioral::{name}")).and_then(|d| d.as_module()).unwrap_or_else(|| panic!("std declares {name}"));
        let ports: Vec<(String, String)> = module.ports().iter().map(|port| (port.name().unwrap_or("").to_string(), port.value_type().text().to_string())).collect();
        let wanted = [("p", "Electrical"), ("n", "Electrical"), ("controls", "[Electrical; V]")].map(|(port, ty)| (port.to_string(), ty.to_string()));
        assert_eq!(ports, wanted, "{name} lists two carriers and its controls");
        let generics: Vec<&str> = module.generics().iter().map(|generic| generic.text()).collect();
        assert_eq!(generics, ["const V: usize", "F: Fn([Electrical; V], BehavioralEnvironment) -> f64"], "{name}'s law is a function of its controls");
        let value = module.param("value").unwrap_or_else(|| panic!("{name} has the param `value`"));
        assert_eq!((value.value_type().text(), value.default().is_none()), ("F", true), "{name}'s law is required");
        let params: Vec<&str> = module.params().iter().filter_map(|param| param.name()).collect();
        assert_eq!(params, ["value", "temp", "dtemp", "tc1", "tc2", "reciproctc", "m", "reciprocm"], "{name} keeps its params");
    }
    let environment = design.std_crate().find("spice::source::behavioral::BehavioralEnvironment").expect("std declares BehavioralEnvironment");
    let fields: Vec<String> = environment.as_struct().expect("a struct").fields().iter().filter_map(|field| field.name().map(str::to_string)).collect();
    assert_eq!(fields, ["time", "temper", "hertz"]);
    // a module with a result bound to `value` is the law the source places, its params bound in the template
    // (`integral { gain: 2k }`, a law with memory); `V` is inferred from the controls
    let source = "use std::spice::source::{BehavioralCurrentSource, BehavioralEnvironment, BehavioralVoltageSource};\n\
                  pub module product(c: [Electrical; 2], _environment: BehavioralEnvironment) -> f64 { v(c[0]) * v(c[1]) }\n\
                  pub module integral(nets: [Electrical; 1], _environment: BehavioralEnvironment) -> f64 {\n    gain: f64 = 1k;\n    gain * idt(v(nets[0]))\n}\n\
                  module Top() {\n    signal a: Electrical;\n    signal b: Electrical;\n    signal y: Electrical;\n\
                  \x20   let b1 = BehavioralVoltageSource(y, gnd, [a, b]) { value: product };\n    let b2 = BehavioralCurrentSource(gnd, y, [a, b]) { value: product, m: Some(2.0) };\n\
                  \x20   let b3 = BehavioralVoltageSource(y, gnd, [a]) { value: integral { gain: 2k } };\n}\n";
    let ir = SourceElaboration::ir(source, "Top");
    for (path, law) in [("Top.b1", "module `product`"), ("Top.b2", "module `product`"), ("Top.b3", "module `integral`")] {
        let body = ir.instance_at(path).map(|instance| instance.body().name().to_string()).unwrap_or_else(|| panic!("no instance {path}"));
        assert!(body.contains(law), "{path} is the source over its law: {body}");
    }
}

#[test]
fn sm19_ac1_declare_behavioral_sources_controls_param_value_f() {
    // SM-19 AC 1: the two behavioural sources take `controls: [Electrical; V]` and `value: F` over them; the two sensing
    // sources take `controls`, `sense_p` and `sense_n` too, and their law takes the three lists and the environment
    let design = StdDesign::embedded();
    let plain = ("const V: usize, F: Fn([Electrical; V], BehavioralEnvironment) -> f64", &["p", "n", "controls"][..]);
    let sensing = ("const V: usize, const I: usize, F: Fn([Electrical; V], [Electrical; I], [Electrical; I], BehavioralEnvironment) -> f64", &["p", "n", "controls", "sense_p", "sense_n"][..]);
    for (name, (generics, ports)) in [("BehavioralVoltageSource", plain), ("BehavioralCurrentSource", plain), ("SensingBehavioralVoltageSource", sensing), ("SensingBehavioralCurrentSource", sensing)] {
        let module = design.std_crate().find(&format!("spice::source::behavioral::{name}")).and_then(|d| d.as_module()).unwrap_or_else(|| panic!("std declares {name}"));
        let found: Vec<&str> = module.ports().iter().filter_map(|port| port.name()).collect();
        assert_eq!(found, ports, "{name}");
        let declared: Vec<&str> = module.generics().iter().map(|generic| generic.text()).collect();
        assert_eq!(declared.join(", "), generics, "{name}");
        let value = module.param("value").unwrap_or_else(|| panic!("{name} has the param `value`"));
        assert_eq!((value.value_type().text(), value.default().is_none()), ("F", true), "{name}'s law is required");
    }
}

#[test]
fn sm25_ac1_delay_declares_its_order() {
    // SM-25 AC 1: `std::core` declares `DelayInterpolation { Linear, Quadratic, Mixed }`, the prelude makes it visible by its
    // single name, and `delay` takes it as its third parameter, `#[stage(const)] order: Option<DelayInterpolation>`
    let design = StdDesign::embedded();
    let enumeration = design.std_crate().find("core::DelayInterpolation").and_then(|found| found.as_enum()).expect("std::core declares DelayInterpolation");
    let variants: Vec<String> = enumeration.variants().into_iter().filter_map(|variant| variant.name().map(str::to_string)).collect();
    assert_eq!(variants, ["Linear", "Quadratic", "Mixed"]);
    assert!(StdDesign::pub_names(&design, "core").contains("DelayInterpolation"));
    let delay = design.std_crate().find("core::solve::delay").and_then(|found| found.as_function()).expect("std::core::solve declares delay");
    let names: Vec<String> = delay.params().into_iter().filter_map(|parameter| parameter.name().map(str::to_string)).collect();
    assert_eq!(names, ["a", "td", "order", "b"]);
    let order = delay.params().into_iter().find(|parameter| parameter.name() == Some("order")).expect("the parameter order");
    assert_eq!(order.value_type().expect("a declared type").text(), "Option<DelayInterpolation>");
    assert_eq!(order.attribute("stage").map(|stage| stage.text()), Some("#[stage(const)]"));
    // the prelude names the enum by its single name, and a call that gives the order checks clean
    let model = "module Top(a: Electrical, b: Electrical) { }\nanalog for Top { v(b) +> delay(a, 1n, Some(DelayInterpolation::Quadratic)); }\n";
    assert_eq!(CheckedSource::standard_findings(model), Vec::<(String, String)>::new());
}

#[test]
fn sm27_ac1_complex_is_declared_with_its_operators_and_methods() {
    // SM-27 AC 1: `std::complex` declares `Complex { re: f64, im: f64 }` and the four matrix functions, the prelude makes them
    // visible by their single names, `Complex` implements `Add`, `Sub`, `Mul`, `Div` and `Neg`, and a model that
    // calls every method and function checks clean
    let design = StdDesign::embedded();
    let wanted: BTreeSet<String> = ["Complex", "matrix_exponential", "matrix_inverse", "matrix_product", "matrix_square_root"].iter().map(|name| name.to_string()).collect();
    assert_eq!(StdDesign::pub_names(&design, "complex"), wanted);
    let complex = design.std_crate().find("complex::Complex").and_then(|found| found.as_struct()).expect("std::complex declares Complex");
    let fields: Vec<(String, String)> = complex.fields().into_iter().map(|field| (field.name().unwrap_or_default().to_string(), field.value_type().text().to_string())).collect();
    assert_eq!(fields, [("re".to_string(), "f64".to_string()), ("im".to_string(), "f64".to_string())]);
    for operator in ["Add", "Sub", "Mul", "Div", "Neg"] {
        assert!(OperatorImpls::self_types(&design, &format!("traits::{operator}")).contains("Complex"), "`Complex` implements `{operator}`");
    }
    let model = "fn methods(z: Complex) -> f64 {
    let w = Complex::from_polar(2.0, 0.5) + Complex::new(1.0, -1.0) - z * z / z;
    let v = -w.conj().scale(2.0).exp().ln().sqrt();
    v.abs() + v.arg()
}
fn matrices(m: [[Complex; 2]; 2]) -> f64 {
    let p = matrix_exponential(matrix_product(m, m));
    match matrix_inverse(p) {
        Some(inverse) => match matrix_square_root(inverse) {
            Some(root) => root[0][0].re,
            None => 0.0,
        },
        None => 0.0,
    }
}
module Top(a: Electrical) { }
analog for Top { i(a) +> methods(Complex::new(v(a), 1.0)) + matrices([[Complex::new(v(a), 0.0); 2]; 2]); }
";
    assert_eq!(CheckedSource::standard_findings(model), Vec::<(String, String)>::new());
}

#[test]
fn sm27_complex_is_read_only_by_a_design_that_names_it() {
    // §3.6.2: `std::complex` is `#[on_demand]`: the re-export of the prelude reads no file, and a design that writes the
    // name of the namespace or of one of its items reads `complex.msl`; `#[on_demand]` outside `std` is `E0904`
    let reads = |body: &str| {
        let design = Design::builder().source("top.msl", body).build();
        assert_eq!(StdDesign::codes(&design), Vec::<String>::new(), "{body}: {:?}", design.diagnostics());
        design.std_crate().files().iter().any(|file| file.path().is_some_and(|path| path.ends_with("complex.msl")))
    };
    assert!(!reads("module Top(a: Electrical) { }\nanalog for Top { i(a) +> 1m * v(a).sqrt(); }\n"));
    for named in [
        "fn f(z: Complex) -> f64 { z.re }\n",
        "fn f() -> bool { matrix_inverse([[1.0]]).is_some() }\n",
        "use std::complex::*;\n",
    ] {
        let design = Design::builder().source("top.msl", named).build();
        assert!(design.std_crate().files().iter().any(|file| file.path().is_some_and(|path| path.ends_with("complex.msl"))), "{named}");
    }
    let misplaced = CheckedSource::standard_findings("#[on_demand]\nmod own { }\nmodule Top(a: Electrical) { }\n");
    assert_eq!(misplaced.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0904"], "{misplaced:?}");
}

/// The devices of `std::spice` that take a multiplicity `m`, and the row of §22.13 rule 11 each has.
struct MultiplicityAdoption;

impl MultiplicityAdoption {
    /// The modules of `std::spice` with a param `m`.
    const WITH_MULTIPLIER: [&str; 81] = [
        "BehavioralCurrentSource",
        "BehavioralVoltageSource",
        "Bjt",
        "Bsim1",
        "Bsim2",
        "Bsim3",
        "Bsim3SoiDd",
        "Bsim3SoiDdBodyContact",
        "Bsim3SoiDdBodyContactSelfHeating",
        "Bsim3SoiDdBodyNode",
        "Bsim3SoiDdBodyNodeSelfHeating",
        "Bsim3SoiDdSelfHeating",
        "Bsim3SoiFd",
        "Bsim3SoiFdBodyContact",
        "Bsim3SoiFdBodyContactSelfHeating",
        "Bsim3SoiFdBodyNode",
        "Bsim3SoiFdBodyNodeSelfHeating",
        "Bsim3SoiFdSelfHeating",
        "Bsim3SoiPd",
        "Bsim3SoiPdBodyContact",
        "Bsim3SoiPdBodyContactSelfHeating",
        "Bsim3SoiPdBodyNode",
        "Bsim3SoiPdBodyNodeSelfHeating",
        "Bsim3SoiPdSelfHeating",
        "Bsim3V0",
        "Bsim3V1",
        "Bsim3V32",
        "Bsim4",
        "Bsim4Soi",
        "Bsim4SoiBodyContact",
        "Bsim4SoiBodyContactSelfHeating",
        "Bsim4SoiBodyNode",
        "Bsim4SoiBodyNodeSelfHeating",
        "Bsim4SoiSelfHeating",
        "Bsim4V5",
        "Bsim4V6",
        "Bsim4V7",
        "Capacitor",
        "CurrentControlledCurrentSource",
        "CurrentSource",
        "Diode",
        "DiodeSelfHeating",
        "GeometricDiode",
        "GeometricDiodeSelfHeating",
        "GeometricInductor",
        "Hfet1",
        "Hfet2",
        "Hicum2",
        "Hicum2SelfHeating",
        "Hisim2",
        "HisimHv1",
        "HisimHv1SelfHeating",
        "HisimHv1Substrate",
        "HisimHv1SubstrateSelfHeating",
        "HisimHv2",
        "HisimHv2SelfHeating",
        "HisimHv2Substrate",
        "HisimHv2SubstrateSelfHeating",
        "Inductor",
        "Jfet",
        "Jfet2",
        "Mesa",
        "Mesfet",
        "Mos1",
        "Mos2",
        "Mos3",
        "Mos6",
        "Mos9",
        "Resistor",
        "SemiconductorCapacitor",
        "SemiconductorResistor",
        "SensingBehavioralCurrentSource",
        "SensingBehavioralVoltageSource",
        "Soi3",
        "Soi3Body",
        "Soi3BodySelfHeating",
        "Vbic",
        "VbicSelfHeating",
        "Vdmos",
        "VdmosSelfHeating",
        "VoltageControlledCurrentSource",
    ];

    /// The `.msl` sources under `directory`, their texts joined.
    fn sources(directory: &std::path::Path) -> String {
        let mut paths: Vec<PathBuf> = std::fs::read_dir(directory).expect("a directory of the library").map(|entry| entry.expect("an entry").path()).collect();
        paths.sort();
        paths.iter().map(|path| if path.is_dir() { Self::sources(path) } else if path.extension().is_some_and(|extension| extension == "msl") { std::fs::read_to_string(path).expect("a source") } else { String::new() }).collect()
    }

    /// The rows of the adoption table of §22.13 rule 11 as `(devices cell, adopts cell, reason cell)`.
    fn rows() -> Vec<(String, String, String)> {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/spec/part_vii_stdlib.md");
        let page = std::fs::read_to_string(path).expect("part VII");
        let from = page.find("| Device | Adopts `InstanceMultiplicity` | Why |").expect("the adoption table");
        page[from..]
            .lines()
            .skip(2)
            .map(str::trim)
            .take_while(|line| line.starts_with('|'))
            .filter_map(|line| {
                let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
                match cells[..] {
                    [devices, adopts, why] => Some((devices.to_string(), adopts.to_string(), why.to_string())),
                    _ => None,
                }
            })
            .collect()
    }
}

#[test]
fn sm22_ac2_device_without_instancemultiplicity_has_row_reason() {
    let sources = MultiplicityAdoption::sources(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("std/spice"));
    let rows = MultiplicityAdoption::rows();
    for device in MultiplicityAdoption::WITH_MULTIPLIER {
        let adopts = sources.contains(&format!("InstanceMultiplicity for {device} ")) || sources.contains(&format!("InstanceMultiplicity for {device}<"));
        let row = rows.iter().find(|(devices, _, _)| devices.contains(&format!("`{device}`"))).unwrap_or_else(|| panic!("`{device}` has no row of §22.13 rule 11"));
        assert_eq!(row.1 == "yes", adopts, "`{device}`: the table and the sources differ");
        assert!(!row.2.is_empty(), "`{device}` has no reason");
    }
}

#[test]
fn no_msl_source_calls_expect() {
    // CHK-01 AC 6: `Option::expect` left the library, so no `.msl` source of the workspace, of its tests or of its examples
    // calls it
    let repository = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let calls: Vec<PathBuf> = ["crates", "tests", "examples"]
        .into_iter()
        .flat_map(|directory| StdDesign::msl_files(&repository.join(directory)))
        .filter(|path| std::fs::read_to_string(path).expect("an msl source is UTF-8").contains(".expect("))
        .collect();
    assert_eq!(calls, Vec::<PathBuf>::new(), "`.msl` sources that call `Option::expect`");
}
