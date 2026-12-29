//! Scope: the names of an alias (§8.6.1, §8.6.2, §8.6.5, §8.6.11 to §8.6.13): it is imported, re-exported and reached
//! by path as a module is and kept private across crates; `E0380`, `E0381` and `E0382` at the path that offends; a
//! generic alias gives its module the arguments its target writes, and a wrong argument is the bound error of the
//! module's parameter.

use piperine_language::pom::{CrateGraph, Design, DesignDiagnostic, Reflect};
use piperine_language::types::Types;

/// The designs of this target, and what they report.
struct AliasNames;

impl AliasNames {
    /// The module the aliases of this target name.
    const CELL: &'static str = "pub module Cell() {\n    a: f64 = 1.0;\n    r: f64;\n}\n";

    /// A design of one file over the embedded standard library.
    fn design(src: &str) -> Design {
        Design::builder().source("top.msl", src).build()
    }

    /// A design of two crates, `app -> util`.
    fn crates(app: &str, util: &str) -> Design {
        let mut graph = CrateGraph::new();
        let application = graph.add_crate("app", "app/lib.msl").unwrap();
        let utility = graph.add_crate("util", "util/lib.msl").unwrap();
        graph.add_dependency(application, "util", utility).unwrap();
        Design::builder().source("app/lib.msl", app).source("util/lib.msl", util).crates(graph).build()
    }

    /// The diagnostics with `code`, each with the text of the span it is at.
    fn at(design: &Design, code: &str) -> Vec<String> {
        design.diagnostics().iter().filter(|d| d.diagnostic.code == code).map(|d| Self::text(design, d)).collect()
    }

    /// The source text under the diagnostic's span.
    fn text(design: &Design, d: &DesignDiagnostic) -> String {
        let file = design.files().into_iter().find(|f| f.id() == d.file).expect("the diagnostic's file");
        file.text()[d.diagnostic.span().range()].to_string()
    }

    /// What the head of the placement `instance` of `Top` names.
    fn head(design: &Design, instance: &str) -> Option<String> {
        design.module("Top")?.instance(instance)?.head().map(|d| d.qualified_name())
    }

    /// The diagnostics of checking `Top`, as `(code, message)`.
    fn checked(src: &str) -> Vec<(String, String)> {
        let design = Self::design(src);
        assert!(design.diagnostics().is_empty(), "the source resolves: {:?}", design.diagnostics());
        Types::check(&design, "Top").err().unwrap_or_default().iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())).collect()
    }
}

#[test]
fn an_alias_is_imported_published_again_and_reached_by_path_as_a_module_is() {
    let src = format!("mod lib {{\n{}    pub alias Big = Cell {{ r: 1k }};\n}}\nmod shelf {{\n    pub use super::lib::Big as Shelved;\n}}\nuse lib::Big;\nmodule Top() {{\n    let a = Big();\n    let b = lib::Big();\n    let c = shelf::Shelved();\n}}\n", AliasNames::CELL.replace("pub module", "    pub module"));
    let design = AliasNames::design(&src);
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
    for instance in ["a", "b", "c"] {
        assert_eq!(AliasNames::head(&design, instance).as_deref(), Some("lib::Big"), "`{instance}` is placed through the alias");
        assert_eq!(design.module("Top").unwrap().instance(instance).unwrap().module(), design.module("Cell"));
    }
    let across = AliasNames::crates("use util::Big;\nmodule Top() {\n    let a = Big();\n    let b = util::Big();\n}\n", &format!("{}pub alias Big = Cell {{ r: 1k }};\n", AliasNames::CELL));
    assert!(across.diagnostics().is_empty(), "{:?}", across.diagnostics());
    assert_eq!(AliasNames::head(&across, "a"), AliasNames::head(&across, "b"));
}

#[test]
fn a_private_alias_is_invisible_from_another_crate() {
    let design = AliasNames::crates("module Top() {\n    let a = util::Big();\n}\n", &format!("{}alias Big = Cell {{ r: 1k }};\n", AliasNames::CELL));
    let found: Vec<(String, String)> = design.diagnostics().iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())).collect();
    assert!(found.iter().any(|(code, message)| code == "E0161" && message.contains("private") && message.contains("`Big`")), "{found:?}");
}

#[test]
fn a_target_that_is_no_module_or_alias_is_e0380_at_the_target() {
    let design = AliasNames::design("fn helper() -> f64 { 1.0 }\nstruct Point { x: f64 }\nalias A = helper;\nalias B = Point { x: 1.0 };\nalias C = f64;\n");
    assert_eq!(AliasNames::at(&design, "E0380"), ["helper", "Point", "f64"]);
    let message = design.diagnostics().iter().find(|d| d.diagnostic.code == "E0380").unwrap().diagnostic.message.clone();
    assert!(message.contains("`helper` is a `fn` item"), "{message}");
}

#[test]
fn an_alias_that_depends_on_itself_is_e0381_at_its_target() {
    let design = AliasNames::design("alias Same = Same;\nalias A = B;\nalias B = A { r: 1.0 };\n");
    assert_eq!(AliasNames::at(&design, "E0381"), ["Same", "B", "A"]);
    let message = design.diagnostics().iter().filter(|d| d.diagnostic.code == "E0381").nth(1).unwrap().diagnostic.message.clone();
    assert!(message.contains("`A` -> `B` -> `A`"), "the message names the chain: {message}");
    assert!(design.alias("A").unwrap().module().is_none());
}

#[test]
fn an_alias_in_a_type_position_is_e0382_at_the_path() {
    let design = AliasNames::design(&format!("{}alias Big = Cell {{ r: 1k }};\nmodule Holder(t: Big) {{\n    p: Big = Big;\n}}\nfn make() -> Big {{ Big }}\n", AliasNames::CELL));
    assert_eq!(AliasNames::at(&design, "E0382"), ["Big", "Big", "Big"], "the port, the param and the result type; the values `Big` are templates");
    assert!(AliasNames::at(&design, "E0380").is_empty());
}

#[test]
fn a_generic_alias_gives_its_module_the_arguments_its_target_writes() {
    let fifo = "module Fifo<T: Repr, const N: u32>(in d: Bit<T>) {\n    almost_full: u32 = 1;\n}\nalias Fifo8<T: Repr> = Fifo::<T, 3> { almost_full: 6 };\n";
    let clean = format!("{fifo}module Top() {{\n    signal d: Bit<u8> = 0;\n    let f = Fifo8::<u8>(d);\n}}\n");
    assert_eq!(AliasNames::checked(&clean), Vec::<(String, String)>::new());
    let written_out = format!("{fifo}module Top() {{\n    signal d: Bit<u8> = 0;\n    let f = Fifo::<u8, 3>(d);\n}}\n");
    let [through, direct] = [clean.as_str(), written_out.as_str()].map(|src| {
        let design = AliasNames::design(src);
        let types = Types::check(&design, "Top").expect("the placement checks");
        let placement = design.module("Top").unwrap().instance("f").unwrap().expression().id();
        let instantiation = types.instantiation(placement).expect("the placement of the generic module is instantiated");
        assert_eq!(instantiation.item, design.module("Fifo").unwrap().declaration().id());
        format!("{:?}", instantiation.arguments)
    });
    assert_eq!(through, direct, "the alias's `T` and the target's `3` are the module's arguments");
    let wrong = format!("{fifo}module Top() {{\n    signal d: Bit<u8> = 0;\n    let f = Fifo8::<str>(d);\n}}\n");
    let found = AliasNames::checked(&wrong);
    assert!(found.iter().any(|(code, message)| code == "E0187" && message.contains("`str` does not satisfy the bound `Repr` of `T` in `Fifo8`")), "{found:?}");
}

#[test]
fn call05_ac2_impl_attribute_written_alias_accept_module() {
    // CALL-05 AC 2 (§8.6.2, §8.6.11): an `impl` and a doc comment written on an alias are accepted as on a module, and the
    // `impl` is one of the alias's module: its placements satisfy the bound
    let items = format!(
        "{}pub trait Tagged {{}}\n/// The big cell.\nalias Big = Cell {{ r: 1k }};\nalias Bigger = Big {{ a: 2.0 }};\nimpl Tagged for Bigger {{}}\nimpl Big {{ fn twice(x: f64) -> f64 {{ 2.0 * x }} }}\nmodule Bank<C: Tagged + Fn()>() {{ cell: C; let first = cell(); }}\n",
        AliasNames::CELL
    );
    let placed = AliasNames::checked(&format!("{items}module Top() {{ let a = Bank {{ cell: Big {{}} }}(); let b = Bank {{ cell: Cell {{ r: 1.0 }} }}(); }}"));
    assert_eq!(placed, [], "the bound is met through the alias and through the module");
    let twice = AliasNames::checked(&format!("{items}impl Tagged for Cell {{}}\nmodule Top() {{ let a = Big(); }}"));
    assert!(twice.iter().map(|(code, _)| code.as_str()).eq(["E0187"]), "the `impl` of the alias and the module's overlap: {twice:?}");
}

#[test]
fn call05_ac4_alias_declared_check_block_where_declared_under() {
    // CALL-05 AC 4 (§8.6.4): the block of an alias is checked where the alias is declared, under the alias's own generics,
    // though nothing places through it; a param whose type names a module parameter no target writes waits for a placement
    let good = format!(
        "{}module Sized<const N: u32>() {{ depth: u32 = 1; }}\nmodule Reg<T: Repr>() {{ reset: T; }}\nalias Deep<const D: u32> = Sized::<1> {{ depth: D }};\nalias Cleared = Reg {{ reset: 0 }};\nmodule Top() {{}}\n",
        AliasNames::CELL
    );
    assert_eq!(AliasNames::checked(&good), []);
    let bad = format!("{}alias Good = Cell {{ r: 1k }};\nalias Flag = Cell {{ r: true }};\nalias Over = Good {{ a: false }};\nalias Own<const N: u32> = Cell {{ r: N > 0 }};\nmodule Top() {{}}\n", AliasNames::CELL);
    let codes: Vec<String> = AliasNames::checked(&bad).into_iter().map(|(code, _)| code).collect();
    assert_eq!(codes, ["E0180", "E0180", "E0180"]);
    let model = Types::check_model(&AliasNames::design(&bad)).err().unwrap_or_default();
    assert_eq!(model.iter().map(|d| d.diagnostic.code.to_string()).collect::<Vec<_>>(), ["E0180", "E0180", "E0180"], "the check of the crate holds them too");
}

#[test]
fn call05_ac5_target_alias_intrinsic_module_function_type_nature() {
    // CALL-05 AC 5 (§8.6.2): a core module, a function, a type and a nature are no targets of an alias
    let design = AliasNames::design("nature Heat;\nfn helper() -> f64 { 1.0 }\nalias D = ddt {};\nalias C = cross;\nalias F = helper;\nalias T = f64;\nalias N = Heat;\n");
    assert_eq!(AliasNames::at(&design, "E0380"), ["ddt", "cross", "helper", "f64", "Heat"]);
}

#[test]
fn an_impl_on_an_alias_is_one_for_the_type_with_the_arguments_it_fixes() {
    // §8.6.11: `impl Tagged for F8` is `impl Tagged for Fifo<u8>`, so two aliases of one generic module give two `impl`s
    // that do not overlap, each bound is met by its own arguments alone, and one written for the type itself overlaps
    let items = "pub trait Tagged {}\nmodule Fifo<T>() { depth: u32 = 1; }\nalias F8 = Fifo::<u8>;\nalias F16 = Fifo::<u16>;\nimpl Tagged for F8 {}\nimpl Tagged for F16 {}\nmodule Bank<C: Tagged + Fn()>() { cell: C; let first = cell(); }\n";
    let met = AliasNames::checked(&format!("{items}module Top() {{ let a = Bank {{ cell: F8 {{}} }}(); let b = Bank {{ cell: F16 {{}} }}(); }}"));
    assert_eq!(met, [], "each alias meets the bound with its own arguments");
    for unmet in ["Bank { cell: Fifo::<u32> {} }()", "Bank { cell: Fifo::<bool> {} }()"] {
        let found = AliasNames::checked(&format!("{items}module Top() {{ let a = {unmet}; }}"));
        assert!(found.iter().map(|(code, _)| code.as_str()).eq(["E0187"]), "{unmet}: {found:?}");
    }
    let twice = AliasNames::checked(&format!("{items}impl Tagged for Fifo<u8> {{}}\nmodule Top() {{}}"));
    assert!(twice.iter().map(|(code, _)| code.as_str()).eq(["E0187"]), "`Fifo<u8>` has the `impl` of `F8`: {twice:?}");
}

#[test]
fn a_bound_value_of_an_alias_that_reads_a_param_is_e0321() {
    // §8.6.4: "A namespace has no params, so a bound value never reads one (`E0321`)": a param of the module, through a chain of
    // aliases and inside a larger expression too; a name that is no param is the one nothing declares, and a constant or a const
    // generic of that name is read
    let read = |items: &str| {
        let design = AliasNames::design(&format!("{}{items}\nmodule Top() {{}}\n", AliasNames::CELL));
        design.diagnostics().iter().map(|d| d.diagnostic.code.to_string()).collect::<Vec<_>>()
    };
    for (items, codes) in [
        ("alias A = Cell { r: r };", &["E0321"][..]),
        ("alias A = Cell { r: 2.0 * a };", &["E0321"]),
        ("alias B = A { a: r };\nalias A = Cell { r: 1k };", &["E0321"]),
        ("alias A = Cell { r: missing };", &["E0161"]),
        ("const r: f64 = 2.0;\nalias A = Cell { r: r };", &[]),
    ] {
        assert_eq!(read(items), codes, "{items}");
    }
    let design = AliasNames::design(&format!("{}alias A = Cell {{ r: r }};\n", AliasNames::CELL));
    assert_eq!(AliasNames::at(&design, "E0321"), ["r"]);
}
