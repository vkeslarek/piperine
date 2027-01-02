//! Scope: which declaration forms the standard library can be written in today (design.md "What `std` must be able to write"). Each test declares one form in a `std`-like crate (the prelude of a
//! standard library written in the test, `StdCrate`) and either checks it clean or asserts today's refusal by its code;
//! the refused forms are the ones a later task implements as a general form, named on each test. One test records the
//! field types of §19 rule 11 and checks each is a `Repr` type or `str`. The rest are the ratchet guards of `code-clarity`
//! and AC 2: the builtin table, the string comparisons, Appendix H and the kept special cases, each judged
//! against `allowances/piperine-language/<guard>.tsv` of the guards crate, with planted violations proving each guard fails. Three more are the language items of
//! The five primitives: each found in the embedded `std` at its path, a model's own function shadowing one, and a `std`
//! that lacks one the compiler needs (`P0004`). One is the analysis kind's (S7): a kind of analysis is written with the enum `Analysis` of
//! `std/core.msl` (`Analysis::Dc`), a bare `Dc` names nothing, and `is_static()` tells an equilibrium solve.

use piperine_ir::ValueMethod;
use piperine_language::elaboration::Elaborator;
use std::path::{Path, PathBuf};

use piperine_language::pom::{CalleeMethod, DeclarationId, DeclarationKind, Design, LanguageItem, Reflect, StandardLibrary};
use piperine_language_fixtures::checked::CheckedSource;
use piperine_language_fixtures::std_crate::StdCrate;
use piperine_language_fixtures::spec_tables::SpecTables;
use piperine_repository_guards::{Allowance, RustSource, SourceTree};
use syn::visit::Visit;

/// The nature every module source of this file ports through.
const NATURE: &str = "pub nature E; impl Potential<Voltage> for E { const UNITS: str = \"V\"; const ABSTOL: f64 = 1u; } impl Flow<Current> for E { const UNITS: str = \"A\"; const ABSTOL: f64 = 1p; }\n";

/// The model every source of this file hangs its use on.
const TOP: &str = "module Top() {}\n";

/// What elaborating `Top` of a `std`-like crate refuses, as codes.
struct StdElaboration;

impl StdElaboration {
    /// The codes of the elaboration of `Top`, empty when it elaborates.
    fn codes(source: &StdCrate) -> Vec<String> {
        let design = source.design();
        match Elaborator::new(&design).run("Top") {
            Ok(_) => Vec::new(),
            Err(found) => found.iter().map(|d| d.diagnostic.code.to_string()).collect(),
        }
    }
}

#[test]
fn an_inherent_impl_on_a_primitive_type_checks_in_std() {
    // checks today: `impl f64 { fn double(self) -> f64 }` in std, called as a method from the root crate.
    let source = StdCrate::declaring("impl f64 { pub fn double(self) -> f64 { self + self } }", &format!("{TOP}analog for Top {{ let x = 1.0.double(); }}"));
    assert_eq!(source.findings(), Vec::<(String, String)>::new());
    assert_eq!(StdElaboration::codes(&source), Vec::<String>::new());
}

#[test]
fn an_extern_intrinsic_method_is_found_by_the_ordinary_lookup_and_lowers_by_its_binding() {
    // T100 found `extern "intrinsic"` on a method `P0001`. T112 makes it the general form of §3 rule 10: the methods of
    // `std/numbers.msl` are declared so, found as any method of an `impl` is and typed from their signatures; each lowers
    // by the row of its path (`CalleeMethod`). An intrinsic method the simulator gives no body (`root`, no
    // row) is a defect of `std`.
    let body = "let x = 4.0.sqrt(); let y = 2.0f32.powi(3); let z = 5u8.checked_add(3); let w = (-3i16).abs(); let v = true.then_some(1.0);";
    let declared = StdCrate::declaring("", &format!("{TOP}analog for Top {{ {body} }}")).with_traits();
    assert_eq!(declared.findings(), Vec::<(String, String)>::new());
    assert_eq!(StdElaboration::codes(&declared), Vec::<String>::new());
    let design = declared.design();
    let sqrt = design.language_items().method_declaration(CalleeMethod::Numeric(ValueMethod::Sqrt)).expect("`std::numbers::Float::sqrt` records a row");
    assert!(design.declaration(sqrt).as_function().is_some_and(|function| function.is_intrinsic()));
    // a name the `impl`s do not declare is no method of the type, and `abs` is no method of an unsigned integer
    let absent = StdCrate::declaring("", &format!("{TOP}analog for Top {{ let x = 4.0.root(); let y = 3u8.abs(); }}")).with_traits();
    assert_eq!(absent.codes(), ["E0161", "E0161"]);
    let unbound = StdCrate::declaring("impl f64 { pub extern \"intrinsic\" fn root(self) -> f64; }", &format!("{TOP}analog for Top {{ let x = 4.0.root(); }}")).with_traits();
    // no row runs it: a defect of that standard library, `P0004` at elaboration (re-pinned from `P0001` at the check, finding 33)
    assert_eq!(unbound.codes(), Vec::<String>::new(), "{:?}", unbound.findings());
    assert_eq!(StdElaboration::codes(&unbound), ["P0004"]);
    let in_root = StdCrate::declaring("", &format!("impl f64 {{ extern \"intrinsic\" fn root(self) -> f64; }}\n{TOP}"));
    assert_eq!(in_root.codes(), ["E0125"]);
}

#[test]
fn an_extern_intrinsic_function_declares_in_std_and_only_there_and_an_unbound_one_is_an_internal_error() {
    // An intrinsic of `std` nothing runs is a defect of that library: the guard `every_intrinsic_function_of_std_has_what_runs_it`
    // holds that the real one has none, and a call of one here is `P0004` at elaboration (re-pinned from `P0001` at the check,
    // finding 33: the list of known externs is gone)
    let declared = StdCrate::declaring("pub extern \"intrinsic\" fn root(x: f64) -> f64;", TOP);
    assert_eq!(declared.codes(), Vec::<String>::new(), "{:?}", declared.findings());
    let called = StdCrate::declaring("pub extern \"intrinsic\" fn root(x: f64) -> f64;", &format!("{TOP}analog for Top {{ let x = root(4.0); }}"));
    assert_eq!(called.codes(), Vec::<String>::new(), "{:?}", called.findings());
    assert_eq!(StdElaboration::codes(&called), ["P0004"]);
    let in_root = StdCrate::declaring("", &format!("extern \"intrinsic\" fn root(x: f64) -> f64;\n{TOP}"));
    assert_eq!(in_root.codes(), ["E0125"]);
}

#[test]
fn a_stage_on_a_trait_declares_in_std_and_only_there() {
    // A.1: `#[stage(S)]` stands on a trait of `std` (the stage of a read of a carrier whose nature implements it, §22.8 rule 6);
    // written on a trait elsewhere it is `E0125`, and on an item A.1 does not name it is `E0904`.
    let declared = StdCrate::declaring("#[stage(discrete)] pub trait Staged {}", TOP);
    assert_eq!(declared.codes(), Vec::<String>::new(), "{:?}", declared.findings());
    let in_root = StdCrate::declaring("", &format!("#[stage(discrete)] trait Staged {{}}\n{TOP}"));
    assert_eq!(in_root.codes(), ["E0125"], "{:?}", in_root.findings());
    let on_struct = StdCrate::declaring("#[stage(discrete)] pub struct Staged;", TOP);
    assert_eq!(on_struct.codes(), ["E0904"], "{:?}", on_struct.findings());
}

#[test]
fn an_extern_intrinsic_module_places_when_it_is_a_core_module() {
    // T100 found the declaration parsing and placing it refused (`P0001`). T107 declares `noise` and `at`
    // so (§8.5.17): a core module places, its arguments bound to its ports; an intrinsic module the
    // simulator gives no body (`Probe` here, no language item) stays `P0001`, which names its ABI string since mcu-cosim T3
    // worded the row by it: "`extern "intrinsic" module`".
    let core = StdCrate::declaring("pub use crate::core::*;\npub use crate::core::structure::*;\n", &format!("{TOP}analog for Top {{ let x = noise(1.0, name: \"hiss\"); }}")).with_namespace("core", StandardLibrary::file("std/core.msl").expect("the embedded core")).with_traits();
    assert_eq!(core.findings(), Vec::<(String, String)>::new());
    let declared = StdCrate::declaring(&format!("{NATURE}pub extern \"intrinsic\" module Probe(p: E) {{}}"), "module Top(a: E) {}").with_core();
    assert_eq!(declared.codes(), Vec::<String>::new(), "{:?}", declared.findings());
    let placed = StdCrate::declaring(&format!("{NATURE}pub extern \"intrinsic\" module Probe(p: E) {{}}"), "module Top(a: E) { let probe = Probe(a); }").with_core();
    assert_eq!(placed.codes(), ["P0001"]);
    assert!(placed.findings()[0].1.contains("`extern \"intrinsic\" module`"), "{:?}", placed.findings());
    let plain = StdCrate::declaring(&format!("{NATURE}pub module Probe(p: E) {{}}"), "module Top(a: E) { let probe = Probe(a); }").with_core();
    assert_eq!(plain.codes(), Vec::<String>::new(), "the same module without `extern` places");
}

#[test]
fn a_trait_with_default_type_parameters_declares_and_an_omitted_argument_takes_its_default() {
    // T100 found the omission (`impl BitAnd for Logic<N>`, the form `std/logic.msl` writes) refused `P0001` "`trait` item
    // used as a type": the default `Rhs = Self` named the trait. T103 makes `Self` inside a trait the type it is
    // implemented for, so a left-out argument is its default under `Self = u8` (§3.8.4), for any trait.
    let trait_item = "pub trait Plus<Rhs = Self, Out = Self> { fn plus(self, rhs: Rhs) -> Out; }\n";
    let declared = StdCrate::declaring(trait_item, TOP);
    assert_eq!(declared.codes(), Vec::<String>::new(), "{:?}", declared.findings());
    let explicit = StdCrate::declaring(&format!("{trait_item}impl Plus<u8, u8> for u8 {{ fn plus(self, rhs: u8) -> u8 {{ self }} }}"), &format!("{TOP}analog for Top {{ let x = 1u8.plus(2u8); }}"));
    assert_eq!(explicit.findings(), Vec::<(String, String)>::new());
    let omitted = StdCrate::declaring(&format!("{trait_item}impl Plus for u8 {{ fn plus(self, rhs: u8) -> u8 {{ self }} }}"), &format!("{TOP}analog for Top {{ let x = 1u8.plus(2u8); }}"));
    assert_eq!(omitted.findings(), Vec::<(String, String)>::new());
    // the default is the trait's, so an `impl` whose function takes another type is held to it
    let wrong = StdCrate::declaring(trait_item, &format!("struct W {{ a: u8 }}\nimpl Plus for W {{ fn plus(self, rhs: bool) -> W {{ self }} }}\n{TOP}analog for Top {{ let x = W {{ a: 1 }}.plus(true); }}"));
    assert_eq!(wrong.codes(), ["E0187"]);
    assert!(wrong.findings()[0].1.contains("the trait gives it `fn(struct W, struct W) -> struct W`"), "{:?}", wrong.findings());
}

#[test]
fn a_generic_method_with_an_fn_bound_checks_and_elaborates() {
    // T100 found a generic method `E0180` (any, bound or not) and the closure of a user type's method `E0181`. T113 makes
    // it general (§3.8.1): a method's own parameters are inferred at the call from its arguments, after the `impl`'s from
    // the receiver, a closure or a function passed for an `Fn` bound is the instance's argument (D9), and the method runs
    // for both lists. T113 declares the methods of Appendix H.4 to H.7 that take a closure this way.
    let free = StdCrate::declaring("pub fn apply<F: Fn(f64) -> f64>(x: f64, f: F) -> f64 { f(x) }", &format!("{TOP}analog for Top {{ let x = apply(1.0, |y| y + 1.0); }}"));
    assert_eq!(free.findings(), Vec::<(String, String)>::new());
    let method = StdCrate::declaring("impl f64 { pub fn apply<F: Fn(f64) -> f64>(self, f: F) -> f64 { f(self) } }", &format!("{TOP}analog for Top {{ let g = |y: f64| y + 1.0; let x = 1.0.apply(g); }}"));
    assert_eq!(method.findings(), Vec::<(String, String)>::new());
    assert_eq!(StdElaboration::codes(&method), Vec::<String>::new());
    let on_a_struct = StdCrate::declaring("pub struct Cell { pub a: f64 }\nimpl Cell { pub fn apply<F: Fn(f64) -> f64>(self, f: F) -> f64 { f(self.a) } }", &format!("{TOP}analog for Top {{ let c = Cell {{ a: 1.0 }}; let x = c.apply(|y| y + 1.0); }}"));
    assert_eq!(on_a_struct.findings(), Vec::<(String, String)>::new());
    assert_eq!(StdElaboration::codes(&on_a_struct), Vec::<String>::new());
    let unbounded = StdCrate::declaring("impl f64 { pub fn pick<T>(self, t: T) -> T { t } }", &format!("{TOP}analog for Top {{ let x = 1.0.pick(2u8); }}"));
    assert_eq!(unbounded.findings(), Vec::<(String, String)>::new());
    assert_eq!(StdElaboration::codes(&unbounded), Vec::<String>::new());
    // a generic method of a generic `impl`: the `impl`'s parameter from the receiver, the method's from the closure
    let both = StdCrate::declaring("pub struct Pair<T> { pub a: T, pub b: T }\nimpl<T> Pair<T> { pub fn fold_with<A, F: Fn(A, T) -> A>(self, init: A, f: F) -> A { f(f(init, self.a), self.b) } }", &format!("{TOP}analog for Top {{ let p = Pair {{ a: 1.0, b: 2.0 }}; let x: f64 = p.fold_with(0.5, |s, v| s + v); }}"));
    assert_eq!(both.findings(), Vec::<(String, String)>::new());
    assert_eq!(StdElaboration::codes(&both), Vec::<String>::new());
    // a parameter nothing gives is `E0181`, an argument that breaks the bound `E0187`, as for a generic function
    let open = StdCrate::declaring("impl f64 { pub fn make<T: Default>(self) -> T { T::default() } }", &format!("{TOP}analog for Top {{ let x = 1.0.make(); }}")).with_traits();
    assert_eq!(open.codes(), ["E0181"]);
}

#[test]
fn self_in_a_generic_impl_is_the_type_the_impl_is_written_for() {
    // §1.2.13, §3.7.2: `Self` is the type the `impl` is for. In `impl<T> Maybe<T>` that is `Maybe<T>`, not the bare name
    // (which was `E0187`, "takes 1 generic arguments, found 0"); in `impl<const N: usize> Float<N>` it is the float of that
    // width, which is how `std/numbers.msl` writes its signatures (Appendix H).
    let user = "enum Maybe<T> { No, Yes(T) }\nimpl<T> Maybe<T> { fn same(self) -> Self { self } fn pair(self, o: Self) -> (Self, Self) { (self, o) } }\n";
    let model = format!("{TOP}analog for Top {{ let m = Maybe::Yes(1.0); let n = m.same(); let p = n.pair(Maybe::No); }}");
    let generic = StdCrate::declaring("", &format!("{user}{model}"));
    assert_eq!(generic.findings(), Vec::<(String, String)>::new());
    assert_eq!(StdElaboration::codes(&generic), Vec::<String>::new());
    let family = StdCrate::declaring("impl<const N: usize> Float<N> { pub fn keep(self, o: Self) -> Self { o } }", &format!("{TOP}analog for Top {{ let y = 2.0f32.keep(3.0f32); }}"));
    assert_eq!(family.findings(), Vec::<(String, String)>::new());
    assert_eq!(StdElaboration::codes(&family), Vec::<String>::new());
    let wrong = StdCrate::declaring("impl<const N: usize> Float<N> { pub fn keep(self, o: Self) -> Self { o } }", &format!("{TOP}analog for Top {{ let y = 2.0f32.keep(3.0f64); }}"));
    assert!(!wrong.findings().is_empty());
}

#[test]
fn a_trait_bound_the_compiler_satisfies_checks_and_refuses_by_e0187() {
    // `T: Repr` is satisfied by a type with `Repr` and refused for `str` (`E0187`), the compiler deciding both. T103
    // declares the operator traits in `std`, and `std/numbers.msl` writes their impls for the built-in types (§1.5,
    // H.10): `T: BitAnd` holds for `u8` and `bool`, `T: Shl` for an integer only; the trait is named only where `std`
    // declares it.
    let declared = "pub fn carried<T: Repr>(x: T) -> bool { true }";
    let satisfied = StdCrate::declaring(declared, &format!("{TOP}analog for Top {{ let x = carried(1u8); }}")).with_traits();
    assert_eq!(satisfied.findings(), Vec::<(String, String)>::new());
    let refused = StdCrate::declaring(declared, &format!("{TOP}analog for Top {{ let x = carried(\"text\"); }}")).with_traits();
    assert_eq!(refused.codes(), ["E0187"]);
    let operator = "pub fn both<T: BitAnd>(a: T, b: T) -> T { a }\npub fn shifted<T: Shl>(a: T) -> T { a }";
    let given = StdCrate::declaring(operator, &format!("{TOP}analog for Top {{ let x = both(1u8, 2u8); let y = both(true, false); let z = shifted(3u8); }}")).with_traits();
    assert_eq!(given.findings(), Vec::<(String, String)>::new());
    let not_given = StdCrate::declaring(operator, &format!("{TOP}analog for Top {{ let z = shifted(true); }}")).with_traits();
    assert_eq!(not_given.codes(), ["E0187"]);
    let undeclared = StdCrate::declaring(operator, &format!("{TOP}analog for Top {{ let x = both(1u8, 2u8); }}"));
    assert_eq!(undeclared.codes()[0], "E0161");
}

/// The kinds of value type of part I §1 (the table before rule 1), each with a type that spells it and the `Repr` it has.
struct ValueKind {
    /// The kind's name in the table.
    name: &'static str,
    /// A type of the kind.
    type_text: &'static str,
    /// A value of that type.
    value_text: &'static str,
    /// Whether a type of the kind implements `Repr` today (§1 rule 4, rule 8).
    carried: bool,
}

impl ValueKind {
    /// Every kind a field expression of `emit` may have (§19 rule 11): the five rows of the §1 table, the composites one by one.
    fn all() -> Vec<ValueKind> {
        vec![
            ValueKind { name: "boolean", type_text: "bool", value_text: "true", carried: true },
            ValueKind { name: "integer", type_text: "u8", value_text: "1u8", carried: true },
            ValueKind { name: "signed integer", type_text: "i16", value_text: "1i16", carried: true },
            ValueKind { name: "float", type_text: "f64", value_text: "1.0", carried: true },
            ValueKind { name: "string", type_text: "str", value_text: "\"t\"", carried: false },
            ValueKind { name: "unit", type_text: "()", value_text: "()", carried: false },
            ValueKind { name: "tuple", type_text: "(u8, bool)", value_text: "(1u8, true)", carried: true },
            ValueKind { name: "array", type_text: "[u8; 3]", value_text: "[1u8, 2u8, 3u8]", carried: true },
            ValueKind { name: "struct", type_text: "Pair", value_text: "Pair { a: 1u8, b: true }", carried: true },
            ValueKind { name: "enum", type_text: "Mode", value_text: "Mode::On", carried: true },
            ValueKind { name: "option", type_text: "Option<u8>", value_text: "Some(1u8)", carried: true },
        ]
    }

    /// The items the `type_text` of some kinds names.
    fn items() -> &'static str {
        "#[derive(Repr)] struct Pair { a: u8, b: bool }\n#[derive(Repr)] enum Mode { Off, On }\n"
    }

    /// The carried check: `Bit<type_text>` is the type of an `in` port, which only a type with `Repr` may be.
    fn carried_findings(&self) -> Vec<String> {
        let src = format!("{}module Top(in p: Bit<{}>) {{ }}\n", Self::items(), self.type_text);
        CheckedSource::standard_outcome(&src).into_iter().map(|(code, _)| code).collect()
    }

    /// The field check: a value of this type written as the field of an `emit` in a reaction.
    fn field_findings(&self) -> Vec<String> {
        let body = format!("emit(\"trace\", field: {0});", self.value_text);
        let src = format!("{}module Top(in clk: Bit) {{ }}\ndigital for Top {{ on clk.rise() {{ {body} }} }}\n", Self::items());
        CheckedSource::standard_outcome(&src).into_iter().map(|(code, _)| code).collect()
    }
}

#[test]
fn section_19_rule_11_field_types_are_repr_types_or_str() {
    // §19 rule 11: "A field expression has a value type (§1)": bool, the integers, the floats, `str`, `()`, tuples,
    // arrays, structs, enums and `Option<T>` (`Event`, `Analysis`, closures and templates are values without a field
    // type, §1 rule 9). Today every one is accepted as an `emit` field and every one but one implements `Repr` (an `in`
    // port of type `Bit<type_text>` checks): `str`, which the spec excludes (§1 rule 8). `()` has a `Repr` of width 0 since
    // NAME-08 AC 2 (T194), so it is no longer `E0112`; it is a field of `emit` too since NAME-08 AC 3 (T195).
    let mut without_repr = Vec::new();
    for kind in ValueKind::all() {
        let carried = kind.carried_findings();
        if kind.carried || kind.type_text == "()" {
            assert!(carried.is_empty(), "{} (`{}`) must be a Repr type: {carried:?}", kind.name, kind.type_text);
        } else {
            assert_eq!(carried, ["E0112"], "{} (`{}`) must be one without Repr", kind.name, kind.type_text);
            without_repr.push(kind.type_text);
        }
        assert_eq!(kind.field_findings(), Vec::<String>::new(), "{} (`{}`) as a field of `emit`", kind.name, kind.type_text);
    }
    assert_eq!(without_repr, ["str"], "`str` is outside `Repr` by the spec");
}

#[test]
fn every_language_item_is_found_in_the_embedded_std() {
    // T101: each item the compiler gives meaning to is a declaration of the embedded `std`, at its path.
    let design = Design::builder().source("top.msl", TOP).build();
    for item in LanguageItem::all() {
        let declaration = design.language_items().declaration(item).unwrap_or_else(|| panic!("`std::{}` is not declared", item.path()));
        assert_eq!(design.std_crate().find(item.path()).map(|found| found.id()), Some(declaration), "{item:?}");
        assert_eq!(design.language_items().item(declaration), Some(item));
    }
}

#[test]
fn a_shadowed_intrinsic_is_the_models_own_function() {
    // T101: the model's own `parse_hex` is another declaration than `std::io::parse_hex`, so a call of it is an
    // ordinary call; the std one, called where no model item shadows it, is still the intrinsic (a generic function whose
    // parameters no argument and no expected type give, `E0181`; it was `P0001`, the refusal of a contract row T192 deleted).
    let intrinsic = "pub extern \"intrinsic\" fn parse_hex<T, const N: usize>(text: str) -> [T; N];\n";
    let shadowed = StdCrate::declaring("pub use crate::io::*;\n", &format!("fn parse_hex(x: f64) -> f64 {{ x + x }}\n{TOP}analog for Top {{ let y = parse_hex(2.0); }}"))
        .with_namespace("io", intrinsic);
    assert_eq!(shadowed.findings(), Vec::<(String, String)>::new());
    assert_eq!(StdElaboration::codes(&shadowed), Vec::<String>::new());
    let design = shadowed.design();
    let own = design.root_crate().find("parse_hex").expect("the model's own function").id();
    assert_eq!(design.language_items().item(own), None);
    assert_ne!(design.language_items().declaration(LanguageItem::ParseHex), Some(own));
    let unshadowed = StdCrate::declaring("pub use crate::io::*;\n", &format!("{TOP}analog for Top {{ let y = parse_hex(\"0a\"); }}")).with_namespace("io", intrinsic);
    assert_eq!(unshadowed.codes(), ["E0181"]);
    assert!(unshadowed.findings()[0].1.contains("cannot infer the type parameter `T` of `parse_hex`"), "{:?}", unshadowed.findings());
}

#[test]
fn a_model_may_declare_its_own_ddt() {
    // T109 (S16): a core name `std::core` declares shadows like any prelude name, so a model's own `ddt` is its own function
    // (no `E0457`, §14 rule 1 keeps only `gnd`, `Nature` and `str`), and a call of it is an ordinary call of that function
    let source = format!("{NATURE}fn ddt(x: f64) -> f64 {{ x + x }}\nmodule Top(a: E) {{}}\nanalog for Top {{ v(a) +> ddt(1.0); }}");
    let design = Design::builder().source("top.msl", source.as_str()).build();
    assert_eq!(design.diagnostics().iter().map(|d| d.diagnostic.code.to_string()).collect::<Vec<_>>(), Vec::<String>::new());
    let own = design.root_crate().find("ddt").expect("the model's own function").id();
    assert_eq!(design.language_items().item(own), None);
    assert_ne!(design.language_items().declaration(LanguageItem::Ddt), Some(own));
    assert!(Elaborator::new(&design).run("Top").is_ok());
}

#[test]
fn a_std_without_a_language_item_is_an_internal_error() {
    // T101: a `std` that declares `values::logic` with a `Logic` that is not `logic::Logic` cannot have its call lowered:
    // `P0004`, a defect of that standard library, never a fallback (re-pinned from the check to elaboration, finding 33: the
    // item `Logic` is gone and the declared result type is the check's answer)
    let values = "pub struct Logic<const N: usize> { pub value: UInt<N> }\npub extern \"intrinsic\" fn logic<const N: usize>(pattern: str) -> Logic<N>;\n";
    let source = StdCrate::declaring("pub use crate::values::*;\n", &format!("{TOP}analog for Top {{ let x = logic(\"01\"); }}")).with_namespace("values", values);
    assert_eq!(source.codes(), Vec::<String>::new(), "{:?}", source.findings());
    assert_eq!(StdElaboration::codes(&source), ["P0004"]);
}

#[test]
fn an_analysis_kind_is_written_with_its_enum() {
    // T106 (S7, spec Assumption 16): a kind of analysis is a variant of `Analysis` (`std/core.msl`), written
    // `Analysis::Dc`; the bare `Dc` is the ordinary unresolved name; `is_static()` tells an equilibrium solve;
    // a model that wants the bare names imports them itself.
    let model = |kind: &str, header: &str| {
        format!(
            "{header}module Top() {{ signal a: Electrical; }}\n\
            analog for Top {{\n\
                let k = if analysis({kind}) {{ 1.0 }} else {{ 0.0 }};\n\
                let s = if is_static() {{ 1.0 }} else {{ 0.0 }};\n\
                i(a) +> v(a) * (k + s);\n\
            }}\n"
        )
    };
    let diagnostics = |source: &str| {
        let design = Design::builder().source("top.msl", source).build();
        design.diagnostics().iter().map(|diagnostic| diagnostic.diagnostic.code.to_string()).collect::<Vec<_>>()
    };
    let lowered = |source: &str| {
        let design = Design::builder().source("top.msl", source).build();
        assert!(design.diagnostics().is_empty(), "{source}: {:?}", design.diagnostics());
        let ir = Elaborator::new(&design).run("Top").unwrap_or_else(|found| panic!("{source}: {found:?}"));
        ir.print_structural()
    };
    assert_eq!(diagnostics(&model("Analysis::Dc", "")), Vec::<String>::new());
    let bare = diagnostics(&model("Dc", ""));
    assert_eq!(bare, ["E0161"], "a bare `Dc` names nothing");
    let imported = model("Dc", "use std::core::Analysis::*;\n");
    assert_eq!(diagnostics(&imported), Vec::<String>::new(), "`use std::core::Analysis::*;` brings the bare names back");
    // the three spellings of one kind elaborate to the same IR, the text the generated Rust is printed from
    assert_eq!(lowered(&imported), lowered(&model("Analysis::Dc", "")));
    let printed = lowered(&model("Analysis::Dc", ""));
    assert!(printed.contains("static()") && printed.contains("analysis"), "{printed}");
}

#[test]
fn option_range_and_iterator_are_std_declarations() {
    // T110 (S5): `Range<T>` and `Iterator<T>` are the `extern "intrinsic"` structs of `std/sequences.msl`, found as
    // language items; a range expression has the type `Range<T>` and `iter()` the type `Iterator<T>`.
    let design = Design::builder().source("top.msl", TOP).build();
    for (item, name) in [(LanguageItem::Range, "Range"), (LanguageItem::Iterator, "Iterator")] {
        let declaration = design.language_items().declaration(item).unwrap_or_else(|| panic!("`std::sequences::{name}` is declared"));
        let found = design.declaration(declaration);
        assert_eq!(found.name(), Some(name));
        assert!(found.as_struct().is_some_and(|structure| structure.is_intrinsic()), "`{name}` is an `extern \"intrinsic\"` struct");
        assert_eq!(design.std_crate().find(&format!("sequences::{name}")).map(|found| found.id()), Some(declaration));
    }
    let typed = |body: &str| CheckedSource::standard_findings(&CheckedSource::source("", body));
    let range = typed("let r = 0u8..4u8; let x: u8 = r;");
    assert!(range.len() == 1 && range[0].0 == "E0180" && range[0].1.contains("Range<u8>"), "{range:?}");
    let iterator = typed("let i = [1.0, 2.0].iter(); let x: f64 = i;");
    assert!(iterator.len() == 1 && iterator[0].0 == "E0180" && iterator[0].1.contains("Iterator<f64>"), "{iterator:?}");
    // a model may name either type (H.9), here as a parameter; no struct expression makes either (§3 rule 10)
    for (written, name, argument) in [("Range<u8>", "Range", "0u8..4u8"), ("Iterator<f64>", "Iterator", "[1.0].iter()")] {
        let parameter = CheckedSource::standard_findings(&CheckedSource::source(&format!("fn first(s: {written}) -> u8 {{ 0 }}"), &format!("let x = first({argument});")));
        assert!(parameter.is_empty(), "{parameter:?}");
        let constructed = typed(&format!("let s = {name} {{}};"));
        assert_eq!(constructed.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0186"], "{constructed:?}");
        assert!(constructed[0].1.contains(&format!("`{name}` is an `extern \"intrinsic\"` struct")), "{constructed:?}");
    }
    // the form (§3 rule 10): `"intrinsic"` alone, in `std` alone, with no field
    assert_eq!(StdCrate::declaring("pub extern \"intrinsic\" struct Opaque<T>;", TOP).codes(), Vec::<String>::new());
    assert_eq!(StdCrate::declaring("", &format!("extern \"intrinsic\" struct Opaque;\n{TOP}")).codes(), ["E0125"]);
    assert_eq!(StdCrate::declaring("pub extern \"intrinsic\" struct Opaque { a: f64 }", TOP).codes(), ["E0125"]);
    assert_eq!(StdCrate::declaring("pub extern \"C\" struct Opaque;", TOP).codes(), ["E0125"]);
    // T111 (S6): `Option` is the enum of `std/option.msl`, its variants re-exported by the prelude; reflection lists it as
    // a `std` item, and `Some`, `None`, `?`, a left-out trailing parameter and the implicit `Some` name that declaration
    let option = design.language_items().declaration(LanguageItem::Option).expect("`std::option::Option` is declared");
    let found = design.declaration(option);
    assert!(found.owning_crate().is_std() && found.as_enum().is_some(), "`Option` is an enum of std");
    assert_eq!(design.std_crate().find("option::Option").map(|found| found.id()), Some(option));
    let variants: Vec<_> = found.as_enum().expect("an enum").variants().into_iter().map(|variant| variant.declaration().id()).collect();
    assert_eq!(variants, [LanguageItem::OptionNone, LanguageItem::OptionSome].map(|item| design.language_items().declaration(item).expect("a variant")));
    let optional = "fn first(x: Option<f64>, y: Option<f64>) -> Option<f64> { let a = x?; Some(a + y.unwrap_or(0.0)) }";
    let written = "let a = first(1.0); let b = first(Some(1.0), None); let c = first(Option::Some(1.0), Option::None);";
    assert_eq!(CheckedSource::standard_findings(&CheckedSource::source(optional, written)), Vec::<(String, String)>::new());
    // a model's own `Option` is another enum: none of the three forms is its
    let own = CheckedSource::standard_findings(&CheckedSource::source(&format!("enum Option<T> {{ None, Some(T) }}\n{optional}"), "let a = first(1.0);"));
    assert!(!own.is_empty() && own.iter().all(|(code, _)| code != "P0004"), "{own:?}");
}

// What the guards below judge, one type per finding; each takes its input as an argument, so a test can plant a violation.

/// The language items a standard library leaves undeclared: every name the language gives is a declaration of `std`, so
/// the embedded library declares each language item at its path.
pub struct BuiltinRows;

impl BuiltinRows {
    /// One key per language item of `items` that `design`'s `std` does not declare, as `Item path`.
    pub fn undeclared(design: &Design, items: &[LanguageItem]) -> Vec<String> {
        items.iter().filter(|item| design.language_items().declaration(**item).is_none()).map(|item| format!("{item:?} {}", item.path())).collect()
    }
}

/// The comparisons of the front end's product sources with a string literal, outside the text front end (`src/msl/`) and
/// `pom/language_items.rs`. What counts, each once:
///
/// - an `==` or `!=` with a string literal on a side, and each string literal inside `matches!`;
/// - a pattern that holds a string literal anywhere inside it (`"x"`, `Some("x")`, `("a", "x")`, `S { f: "x" }`, `["x", ..]`,
///   an alternation), in a `match` arm, a `let` (also `let .. else`) and an `if let` or `while let`;
/// - a string literal passed to a lookup helper, a function, method or closure of the front end that compares its string
///   argument with the name of an item the language provides (a builtin, a trait, a derive): `derives`, `builtin`,
///   `builtin_member`, `builtin_method`, `builtin_functions`, `is_listed` and `names`. A later task that
///   meets another helper of that kind adds it to `LOOKUP_HELPERS`.
///
/// A literal counts as a side of a comparison when it is written directly or inside `&`, `*`, parentheses, a call (`Some("x")`),
/// a tuple or an array.
///
/// A test cannot tell an item's name from other text, so every literal of those forms is counted; a literal passed to any
/// other call (`ends_with("f64")`, `format!`) is not, which is why the count measures these forms and is not findings.md
/// 2.1's own figure.
pub struct SpellingComparisons {
    found: usize,
}

impl SpellingComparisons {
    /// The one file allowed to hold the table from a path to a language item.
    const EXEMPT_FILE: &'static str = "crates/piperine-language/src/pom/language_items.rs";

    /// The text front end: the lexer, the parser and the printer compare tokens, keywords and printed text, which are not
    /// lookups of an item the language provides (P16-3).
    const EXEMPT_DIRECTORY: &'static str = "crates/piperine-language/src/msl/";

    /// The lookup helpers whose string-literal arguments are compared with an item's name.
    const LOOKUP_HELPERS: [&'static str; 7] = ["derives", "builtin", "builtin_member", "builtin_method", "builtin_functions", "is_listed", "names"];

    /// One key, the file's path, per comparison in each product source of `piperine-language` of `files`.
    pub fn in_files(files: &[RustSource]) -> Vec<String> {
        let mut keys = Vec::new();
        for file in files.iter().filter(|file| file.crate_name() == "piperine-language" && !file.is_test() && file.path() != Path::new(Self::EXEMPT_FILE) && !file.path().starts_with(Self::EXEMPT_DIRECTORY)) {
            let Ok(syntax) = file.syntax() else { continue };
            let mut scan = SpellingComparisons { found: 0 };
            scan.visit_file(syntax);
            keys.extend(std::iter::repeat_n(file.path().display().to_string(), scan.found));
        }
        keys
    }

    /// The same, over the sources of the workspace.
    pub fn in_workspace() -> Vec<String> {
        SourceTree::with_workspace(|tree| Self::in_files(tree.files()))
    }

    /// Whether `expression` is a string literal, or holds one as the argument of a call, an element of a tuple or an array,
    /// seen through `&`, `*`, parentheses and groups.
    fn is_literal(expression: &syn::Expr) -> bool {
        match expression {
            syn::Expr::Lit(literal) => matches!(literal.lit, syn::Lit::Str(_)),
            syn::Expr::Reference(inner) => Self::is_literal(&inner.expr),
            syn::Expr::Paren(inner) => Self::is_literal(&inner.expr),
            syn::Expr::Group(inner) => Self::is_literal(&inner.expr),
            syn::Expr::Unary(inner) => Self::is_literal(&inner.expr),
            syn::Expr::Call(call) => call.args.iter().any(Self::is_literal),
            syn::Expr::Tuple(tuple) => tuple.elems.iter().any(Self::is_literal),
            syn::Expr::Array(array) => array.elems.iter().any(Self::is_literal),
            _ => false,
        }
    }

    /// Whether a string literal is written anywhere inside `pattern`.
    fn holds_literal(pattern: &syn::Pat) -> bool {
        match pattern {
            syn::Pat::Lit(literal) => matches!(literal.lit, syn::Lit::Str(_)),
            syn::Pat::Or(alternatives) => alternatives.cases.iter().any(Self::holds_literal),
            syn::Pat::Tuple(tuple) => tuple.elems.iter().any(Self::holds_literal),
            syn::Pat::TupleStruct(tuple) => tuple.elems.iter().any(Self::holds_literal),
            syn::Pat::Slice(slice) => slice.elems.iter().any(Self::holds_literal),
            syn::Pat::Struct(structure) => structure.fields.iter().any(|field| Self::holds_literal(&field.pat)),
            syn::Pat::Reference(inner) => Self::holds_literal(&inner.pat),
            syn::Pat::Paren(inner) => Self::holds_literal(&inner.pat),
            syn::Pat::Type(inner) => Self::holds_literal(&inner.pat),
            syn::Pat::Ident(identifier) => identifier.subpat.as_ref().is_some_and(|(_, inner)| Self::holds_literal(inner)),
            _ => false,
        }
    }

    /// How many string literals a token stream holds.
    fn literals_in(tokens: proc_macro2::TokenStream) -> usize {
        tokens
            .into_iter()
            .map(|token| match token {
                proc_macro2::TokenTree::Literal(literal) => usize::from(literal.to_string().starts_with('"')),
                proc_macro2::TokenTree::Group(group) => Self::literals_in(group.stream()),
                _ => 0,
            })
            .sum()
    }

    /// Whether an item is written under `#[cfg(test)]` or `#[cfg(all(test, ..))]`, and under no other cfg.
    fn is_test_only(attributes: &[syn::Attribute]) -> bool {
        attributes.iter().filter(|attribute| attribute.path().is_ident("cfg")).any(|attribute| {
            let Ok(predicates) = attribute.parse_args_with(syn::punctuated::Punctuated::<syn::Meta, syn::Token![,]>::parse_terminated) else { return false };
            predicates.iter().any(|predicate| match predicate {
                syn::Meta::Path(path) => path.is_ident("test"),
                syn::Meta::List(list) if list.path.is_ident("all") => {
                    list.parse_args_with(syn::punctuated::Punctuated::<syn::Meta, syn::Token![,]>::parse_terminated).is_ok_and(|inner| inner.iter().any(|meta| matches!(meta, syn::Meta::Path(path) if path.is_ident("test"))))
                }
                _ => false,
            })
        })
    }

    /// How many of `arguments` are string literals, when the callee is a lookup helper named `callee`.
    fn helper_literals<'a>(callee: &str, arguments: impl Iterator<Item = &'a syn::Expr>) -> usize {
        if Self::LOOKUP_HELPERS.contains(&callee) { arguments.filter(|argument| Self::is_literal(argument)).count() } else { 0 }
    }
}

impl<'ast> Visit<'ast> for SpellingComparisons {
    fn visit_item_mod(&mut self, module: &'ast syn::ItemMod) {
        if !Self::is_test_only(&module.attrs) {
            syn::visit::visit_item_mod(self, module);
        }
    }

    fn visit_expr_binary(&mut self, binary: &'ast syn::ExprBinary) {
        if matches!(binary.op, syn::BinOp::Eq(_) | syn::BinOp::Ne(_)) && (Self::is_literal(&binary.left) || Self::is_literal(&binary.right)) {
            self.found += 1;
        }
        syn::visit::visit_expr_binary(self, binary);
    }

    fn visit_arm(&mut self, arm: &'ast syn::Arm) {
        self.found += usize::from(Self::holds_literal(&arm.pat));
        syn::visit::visit_arm(self, arm);
    }

    fn visit_local(&mut self, local: &'ast syn::Local) {
        self.found += usize::from(Self::holds_literal(&local.pat));
        syn::visit::visit_local(self, local);
    }

    fn visit_expr_let(&mut self, binding: &'ast syn::ExprLet) {
        self.found += usize::from(Self::holds_literal(&binding.pat));
        syn::visit::visit_expr_let(self, binding);
    }

    fn visit_expr_call(&mut self, call: &'ast syn::ExprCall) {
        if let syn::Expr::Path(callee) = &*call.func
            && let Some(segment) = callee.path.segments.last()
        {
            self.found += Self::helper_literals(&segment.ident.to_string(), call.args.iter());
        }
        syn::visit::visit_expr_call(self, call);
    }

    fn visit_expr_method_call(&mut self, call: &'ast syn::ExprMethodCall) {
        self.found += Self::helper_literals(&call.method.to_string(), call.args.iter());
        syn::visit::visit_expr_method_call(self, call);
    }

    fn visit_macro(&mut self, invocation: &'ast syn::Macro) {
        if invocation.path.is_ident("matches") {
            self.found += Self::literals_in(invocation.tokens.clone());
        }
        syn::visit::visit_macro(self, invocation);
    }
}

/// A receiver type of Appendix H and what its inherent `impl` in `std` is written over.
struct Receiver {
    /// The section of Appendix H.
    section: &'static str,
    /// The head of the `impl`'s self type, as written and compared whole: the name before any generic arguments, `[` for an array.
    spellings: &'static [&'static str],
}

/// The rows of Appendix H.1 to H.7, the 111 methods a model may call.
pub struct CatalogueRows;

impl CatalogueRows {
    /// Appendix H's sections of methods and the types their `impl` is written over.
    const RECEIVERS: [Receiver; 7] = [
        Receiver { section: "H.1", spellings: &["UInt", "Int", "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize"] },
        Receiver { section: "H.2", spellings: &["f64", "Float", "f32"] },
        Receiver { section: "H.3", spellings: &["bool"] },
        Receiver { section: "H.4", spellings: &["Option"] },
        Receiver { section: "H.5", spellings: &["["] },
        Receiver { section: "H.6", spellings: &["Range"] },
        Receiver { section: "H.7", spellings: &["Iterator"] },
    ];

    /// The head of a self type's text: `[` for an array, else the name before its generic arguments.
    fn head(receiver: &str) -> &str {
        if receiver.starts_with('[') { "[" } else { receiver.split('<').next().unwrap_or(receiver).trim() }
    }

    /// The text of Appendix H.
    pub fn appendix() -> String {
        std::fs::read_to_string(SourceTree::workspace_root().join("docs/spec/appendix_h_library.md")).expect("docs/spec/appendix_h_library.md")
    }

    /// One key, `section::method`, per method row of H.1 to H.7 of `appendix`.
    pub fn rows(appendix: &str) -> Vec<String> {
        let mut keys = Vec::new();
        for receiver in &Self::RECEIVERS {
            for row in SpecTables::table_rows(&SpecTables::section(appendix, &format!("## {} ", receiver.section))) {
                keys.push(format!("{}::{}", receiver.section, row[0].trim_matches('`')));
            }
        }
        keys
    }

    /// The keys of `rows` that no inherent `impl` of the standard library of `design` declares.
    pub fn undeclared(design: &Design, rows: &[String]) -> Vec<String> {
        let declared = Self::declared(design);
        rows.iter().filter(|row| !declared.contains(row)).cloned().collect()
    }

    /// The `section::name` of every method and associated constant of an `impl` in `std` over a receiver of Appendix H.
    fn declared(design: &Design) -> Vec<String> {
        let Some(standard) = design.crate_named("std") else { return Vec::new() };
        let mut declared = Vec::new();
        for declaration in standard.declarations() {
            let Some(implementation) = declaration.as_impl() else { continue };
            let receiver = implementation.self_value_type().text().trim();
            for section in Self::RECEIVERS.iter().filter(|candidate| candidate.spellings.contains(&Self::head(receiver))) {
                for item in implementation.items() {
                    let named = item.as_function().and_then(|function| function.name()).or_else(|| item.as_const().and_then(|constant| constant.name()));
                    if let Some(name) = named {
                        declared.push(format!("{}::{name}", section.section));
                    }
                }
            }
        }
        declared
    }
}

/// One special case the language keeps, and the id of the design.md case it is.
pub struct KeptCase {
    /// `S19`, `S20`, ...
    pub identifier: &'static str,
    /// What is kept.
    pub subject: &'static str,
}

/// The reasons written in `std` for the cases the language keeps (design.md S19 and S20; S18, the keys of a nature's
/// quantities, left with the nature body; S10, S13 and S17 went with the table of built-in names).
pub struct WrittenReason;

impl WrittenReason {
    /// The words a reason must have at least: a bare name is not a reason.
    const MINIMUM_WORDS: usize = 6;

    /// The kept cases.
    pub fn cases() -> Vec<KeptCase> {
        vec![
            KeptCase { identifier: "S19", subject: "the closed `#[derive]` set" },
            KeptCase { identifier: "S20", subject: "`extern \"intrinsic\"` in `std` only" },
        ]
    }

    /// The directory of the standard library's sources.
    pub fn std_directory() -> PathBuf {
        SourceTree::workspace_root().join("crates/piperine-language/std")
    }

    /// The text of every file of the standard library.
    pub fn std_texts() -> Vec<String> {
        let mut files: Vec<PathBuf> = std::fs::read_dir(Self::std_directory()).expect("std directory").flatten().map(|entry| entry.path()).collect();
        files.sort();
        files.iter().filter(|path| path.extension().is_some_and(|extension| extension == "msl")).map(|path| std::fs::read_to_string(path).expect("std file")).collect()
    }

    /// The cases of `cases` with no doc comment in `texts` of the form `Kept <id>: <reason>`, the reason of at least six words.
    pub fn without_reason(texts: &[String], cases: &[KeptCase]) -> Vec<String> {
        cases.iter().filter(|case| !texts.iter().any(|text| Self::has_reason(text, case.identifier))).map(|case| format!("{} {}", case.identifier, case.subject)).collect()
    }

    /// Whether `text` holds a doc-comment line `Kept <identifier>: <reason>`.
    fn has_reason(text: &str, identifier: &str) -> bool {
        let marker = format!("Kept {identifier}:");
        text.lines().filter(|line| line.trim_start().starts_with("//!") || line.trim_start().starts_with("///")).any(|line| {
            line.split_once(marker.as_str()).is_some_and(|(_, reason)| reason.split_whitespace().count() >= Self::MINIMUM_WORDS)
        })
    }
}

/// The guards' names: the file of each allowance is `allowances/piperine-language/<name>.tsv`.
struct GuardName;

impl GuardName {
    /// The rows of Appendix H with no declaration in `std`.
    const METHODS: &'static str = "appendix_h_methods_not_declared_in_std";
}

/// The allowance of a guard for `piperine-language`, judged against what was found.
struct LangAllowance;

impl LangAllowance {
    /// Fails when `found` differs from `allowances/piperine-language/<guard>.tsv`.
    fn assert_clean(guard: &str, found: &[String]) {
        Allowance::read("piperine-language", guard).judge(found).assert_clean(guard);
    }
}

#[test]
fn every_builtin_is_declared_in_std() {
    // CC-11 AC 1, NAME-01: the resolver returns no builtin; every item the compiler gives a meaning is a declaration of the
    // embedded `std`, found as its language item; no allowance holds a row (T144 emptied it, T151 deleted the file).
    let items: Vec<LanguageItem> = LanguageItem::all().collect();
    assert_eq!(BuiltinRows::undeclared(&Design::builder().source("top.msl", "").build(), &items), Vec::<String>::new());
}

#[test]
fn no_std_item_is_found_by_its_spelling() {
    // CC-11 AC 2: the front end compares no name with a string literal outside `pom/language_items.rs`; today's
    // comparisons are the allowance, by file and count (every comparison with a literal counts: a test cannot tell a
    // name from other text).
    assert_eq!(SpellingComparisons::in_workspace(), Vec::<String>::new());
}

#[test]
fn every_method_of_the_appendix_catalogue_is_declared_in_std() {
    // CC-11 AC 1: each of the 111 rows of H.1 to H.7 (`Option::expect` left H.4, CHK-01 AC 6) is a method of an inherent `impl` in `std` (T112 and T113 declared
    // them all, so the allowance is empty).
    let rows = CatalogueRows::rows(&CatalogueRows::appendix());
    assert_eq!(rows.len(), 111, "Appendix H holds 111 method rows: {rows:?}");
    LangAllowance::assert_clean(GuardName::METHODS, &CatalogueRows::undeclared(&Design::builder().source("top.msl", "").build(), &rows));
}

#[test]
fn every_kept_special_case_has_its_written_reason() {
    // CC-11 AC 1 ("keep it with a written reason the user reviews"): each case the language keeps is a doc comment in
    // `std` of the form `Kept S<n>: <reason>`, in `std/lib.msl`.
    let missing = WrittenReason::without_reason(&WrittenReason::std_texts(), &WrittenReason::cases());
    assert!(missing.is_empty(), "no written reason in std for: {missing:?}");
}

#[test]
fn every_intrinsic_function_of_std_has_what_runs_it() {
    // The checker types any `extern "intrinsic"` function by its declared signature, so this is what holds that the engine
    // runs each one of `std`: a language item, a row of the method table, or a function of a trait (its own or an `impl`'s).
    let design = Design::builder().source("top.msl", "").build();
    let items = design.language_items();
    let unbound: Vec<String> = (0..design.declaration_count() as u32)
        .map(DeclarationId)
        .filter(|declaration| design.is_declared_in_std(*declaration))
        .filter(|declaration| matches!(&design.declaration_data(*declaration).kind, DeclarationKind::Fn(function) if function.is_intrinsic()))
        .filter(|declaration| items.item(*declaration).is_none() && items.method(*declaration).is_none())
        .filter(|declaration| !design.declaration_data(*declaration).parent.is_some_and(|parent| match &design.declaration_data(parent).kind {
            DeclarationKind::Trait(_) => true,
            DeclarationKind::Impl(implementation) => implementation.trait_.is_some(),
            _ => false,
        }))
        .filter_map(|declaration| design.declaration_data(declaration).name.as_ref().map(|name| name.text.clone()))
        .collect();
    assert_eq!(unbound, Vec::<String>::new());
}

#[test]
fn every_language_item_is_found_by_its_declaration_and_no_path_is_on_two_items() {
    // P16-3, P16-7, NAME-01 AC 4: a reader asks what a declaration is (its language item), never its spelling. One path
    // names one item, and the embedded `std` declares one declaration per item, each the item it is.
    let items: Vec<(LanguageItem, &str)> = LanguageItem::PATHS.iter().map(|(item, path, _)| (*item, *path)).collect();
    for (index, (item, path)) in items.iter().enumerate() {
        assert_eq!(items.iter().position(|(_, other)| other == path), Some(index), "`{path}` of {item:?} is the path of an earlier item");
    }
    let design = Design::builder().source("top.msl", "").build();
    for (item, path) in items {
        let declaration = design.language_items().declaration(item).unwrap_or_else(|| panic!("`{path}` is declared"));
        assert_eq!(design.language_items().item(declaration), Some(item), "{path}");
    }
}

#[test]
fn a_new_builtin_row_fails_the_guard() {
    // A language item a library does not declare is a finding, and no allowance lists any.
    let bare = Design::builder().std_source("lib.msl", "pub mod prelude;\n").std_source("prelude.msl", "").source("top.msl", "").build();
    let found = BuiltinRows::undeclared(&bare, &[LanguageItem::Bool, LanguageItem::ChangesChanged]);
    assert_eq!(found, ["Bool core::bool", "ChangesChanged core::Changes::changed"]);
    let verdict = Allowance::parse("no builtin row is allowed", "").judge(&found);
    assert_eq!(verdict.unlisted, ["Bool core::bool\t1", "ChangesChanged core::Changes::changed\t1"]);
    assert!(verdict.stale.is_empty());
}

#[test]
fn a_new_string_comparison_fails_the_guard() {
    // Each form below is one finding (a helper call with two literals, two): a comparison, a comparison with `Some(..)`, a literal arm, a literal under `Some`,
    // in a tuple, a struct pattern and a slice, an `if let`, a `let .. else`, a `while let`, `matches!`, and a literal
    // given to a lookup helper. The exempt file, the text front end (`src/msl/`), another crate, a `#[cfg(test)]` module and a `cfg(not(test))` one are
    // judged as written.
    let forms = [
        "fn f(n: &str) -> bool { n == \"ddt\" }",
        "fn g(n: &str) -> u8 { match n { \"at\" => 1, _ => 0 } }",
        "fn h(n: Option<&str>) -> u8 { match n { Some(\"x\") => 1, _ => 0 } }",
        "fn i(n: (&str, &str)) -> u8 { match n { (\"a\", \"x\") => 1, _ => 0 } }",
        "fn j(n: Option<&str>) -> u8 { if let Some(\"x\") = n { 1 } else { 0 } }",
        "fn k(n: &str) -> bool { matches!(n, \"now\") }",
        "fn l(n: S) -> u8 { match n { S { name: \"x\" } => 1, _ => 0 } }",
        "fn m(n: &[&str]) -> u8 { match n { [\"x\", ..] => 1, _ => 0 } }",
        "fn o(n: Option<&str>) -> u8 { let Some(\"x\") = n else { return 0 }; 1 }",
        "fn q(mut n: Option<&str>) { while let Some(\"x\") = n { n = None; } }",
        "fn r(t: &T, d: D) -> bool { t.derives(d, \"Default\") }",
        "fn s() -> bool { builtin(\"Repr\").is_some() }",
        "fn u(e: &E) -> bool { e.builtin_trait == Some(\"Repr\") }",
        "fn v(t: &T, ty: &Ty) -> bool { t.builtin_functions(\"Default\", \"default\", ty).is_empty() }",
    ];
    let planted = forms.join("\n");
    let not_counted = "fn z(t: &str, d: D) -> bool { t.ends_with(\"f64\") && other(d, \"x\") }\n#[cfg(test)]\nmod tests { fn t(n: &str) -> bool { n == \"x\" } }\n#[cfg(all(test, unix))]\nmod more { fn t(n: &str) -> bool { n == \"x\" } }\n";
    let counted_under_not_test = "#[cfg(not(test))]\nmod product { fn t(n: &str) -> bool { n == \"x\" } }\n";
    let text = format!("{planted}\n{not_counted}{counted_under_not_test}");
    let tree = SourceTree::of_sources(&[
        ("crates/piperine-language/src/planted.rs", &text),
        ("crates/piperine-language/src/pom/language_items.rs", &text),
        ("crates/piperine-ir/src/other_crate.rs", &text),
        ("crates/piperine-language/src/msl/lexer.rs", &text),
        ("crates/piperine-language/src/msl/parser/pattern.rs", &text),
    ]);
    let found = SpellingComparisons::in_files(tree.files());
    assert_eq!(found, ["crates/piperine-language/src/planted.rs"; 16]);
    let no_files: Vec<RustSource> = Vec::new();
    assert!(SpellingComparisons::in_files(&no_files).is_empty());
    let verdict = Allowance::parse("no comparison is allowed", "").judge(&found);
    assert_eq!(verdict.unlisted, ["crates/piperine-language/src/planted.rs\t16"]);
}

#[test]
fn a_stale_allowance_row_fails_each_guard() {
    // A listed row that is no longer found is stale: closing a finding deletes its row. With nothing found, every row of
    // each real allowance is stale; with one unlisted finding, that finding is the only unlisted row.
    // no real allowance of `piperine-language` is left (T113, T144 and T151 deleted them), so only a planted one can go stale
    let planted = Allowance::parse("planted", "crates/piperine-language/src/closed.rs\t2\n");
    assert_eq!(planted.judge(&[]).stale, ["crates/piperine-language/src/closed.rs\t2"]);
}

#[test]
fn a_missing_catalogue_declaration_is_found() {
    // A standard library with an `impl f64 { fn sqrt }` declares `H.2::sqrt` and nothing else of the catalogue.
    let design = Design::builder().std_source("lib.msl", "pub mod prelude;\n").std_source("prelude.msl", "impl f64 { pub fn sqrt(self) -> f64 { self } }").source("top.msl", "").build();
    let rows = CatalogueRows::rows(&CatalogueRows::appendix());
    let undeclared = CatalogueRows::undeclared(&design, &rows);
    assert_eq!(undeclared.len(), 110);
    let near = Design::builder().std_source("lib.msl", "pub mod prelude;\n").std_source("prelude.msl", "impl f64x { pub fn sqrt(self) -> f64 { self } }\nstruct f64x {}").source("top.msl", "").build();
    assert_eq!(CatalogueRows::undeclared(&near, &rows).len(), 111, "a receiver is matched whole, not by its prefix");
    assert!(!undeclared.contains(&"H.2::sqrt".to_string()));
    assert!(undeclared.contains(&"H.2::sin".to_string()));
}

#[test]
fn a_kept_case_without_a_reason_is_found() {
    // A bare name, a marker with a short reason and a marker in an ordinary comment are not reasons.
    let texts = vec![
        "//! Kept S20: because\n".to_string(),
        "// Kept S19: the closed derive set stays closed because there are no macros.\n".to_string(),
    ];
    let missing = WrittenReason::without_reason(&texts, &WrittenReason::cases());
    assert_eq!(missing.iter().map(|case| &case[..3]).collect::<Vec<_>>(), ["S19", "S20"]);
    let reasoned = vec!["//! Kept S19: the closed derive set stays closed because there are no macros.\n".to_string()];
    assert_eq!(WrittenReason::without_reason(&reasoned, &WrittenReason::cases()).iter().map(|case| &case[..3]).collect::<Vec<_>>(), ["S20"]);
}

#[test]
fn include_str_is_a_std_function() {
    // §20 (code-clarity T123): `include_str` is the `extern "intrinsic" fn include_str(#[stage(const)] path: str) -> str` of
    // `std::io`, a language item like `parse_table`; a call of it is a `str` wherever an expression is (`E0610` is retired), a
    // path later than `const` is `E0188`, and the form `include_str!(` is the macro `E0901`. Re-pinned (T620): the parameter
    // is written `#[stage(const)]`, as §20 declares it
    let design = Design::builder().build();
    assert!(design.language_items().declaration(LanguageItem::IncludeStr).is_some(), "std declares include_str");
    let declared = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("std/io.msl")).expect("std/io.msl");
    assert!(declared.contains("pub extern \"intrinsic\" fn include_str(\n    #[stage(const)]\n    path: str,\n) -> str;"), "{declared}");
    let in_const = "const T: str = include_str(\"data.txt\");\nmodule Top() { }\nanalog for Top { let t = T; }\n";
    assert!(CheckedSource::standard_outcome(in_const).is_empty(), "{:?}", CheckedSource::standard_outcome(in_const));
    let outside = "fn read() -> f64 { let t = include_str(\"data.txt\"); 1.0 }\nmodule Top() { signal a: Electrical; let x = read(); }\n";
    assert!(CheckedSource::standard_outcome(outside).is_empty(), "{:?}", CheckedSource::standard_outcome(outside));
    // re-pinned: a path read from the run is later than `const`, so it is `E0188` (from `E0611`, finding 28); the path of a `const` is no fault of the check
    // (the elaborator reads it, T620)
    let not_const = "fn pick() -> str { if now() > 0.0 { \"a\" } else { \"b\" } }\nfn read() -> f64 { let t = include_str(pick()); 1.0 }\nmodule Top() { let x = read(); }\n";
    assert_eq!(CheckedSource::standard_expected_diagnostics(not_const).iter().map(|d| d.diagnostic.code.to_string()).collect::<Vec<_>>(), ["E0188"]);
    let parsed = piperine_language::msl::parser::SourceParser::parse("const T: str = include_str!(\"data.txt\");");
    assert_eq!(parsed.diagnostics.iter().map(|d| d.code.to_string()).collect::<Vec<_>>(), ["E0901"]);
    assert!(parsed.diagnostics[0].help.as_deref().is_some_and(|help| help.contains("include_str(…)")), "{:?}", parsed.diagnostics[0].help);
}
