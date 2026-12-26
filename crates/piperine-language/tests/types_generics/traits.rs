//! Scope: the checker's traits and `impl`s (part I §3.1, §3.7): the
//! table that answers the inherent item, the trait item visible on a type, the implementation of a
//! trait item and whether a type implements a trait.



use piperine_language_fixtures::checked::CheckedSource;
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_language_fixtures::elaboration_forms::{ElaborationForms, IrReading};
use piperine_language_fixtures::generic_sources::GenericSources;
use piperine_language_fixtures::pom::PomSource;
/// The natures every source places in the open.
const HEAD: &str = GenericSources::HEAD;

use piperine_language::pom::{DeclarationId, DeclarationKind, Design, Reflect};
use piperine_language::types::{BoundOracle, GenericBound, ImplTable, CheckedType, MethodLookup, MethodRank};

/// Answers every question of the table about a type alike.
struct EveryType {
    /// The answer.
    admitted: bool,
}

impl BoundOracle for EveryType {
    fn satisfies(&mut self, _: &CheckedType, _: &GenericBound) -> bool {
        self.admitted
    }

    fn every_part_has(&mut self, _: &CheckedType, _: DeclarationId) -> bool {
        self.admitted
    }
}

/// The declarations of a source, looked up by their owner and name.
struct Items<'d> {
    design: &'d Design,
}

impl Items<'_> {
    /// The declaration of kind `kind` named `name` whose parent is named `parent` (`None`: any parent).
    fn find(&self, parent: Option<&str>, name: &str, kind: fn(&DeclarationKind) -> bool) -> DeclarationId {
        (0..self.design.declaration_count())
            .map(|i| DeclarationId(i as u32))
            .find(|decl| {
                let data = self.design.declaration_data(*decl);
                let parent_ok = parent.is_none_or(|wanted| data.parent.is_some_and(|p| self.design.declaration_data(p).name.as_ref().is_some_and(|n| n.text == wanted)));
                kind(&data.kind) && parent_ok && data.name.as_ref().is_some_and(|n| n.text == name)
            })
            .unwrap_or_else(|| panic!("no `{name}`"))
    }

    /// The trait `name`.
    fn trait_(&self, name: &str) -> DeclarationId {
        self.find(None, name, |k| matches!(k, DeclarationKind::Trait(_)))
    }

    /// The function `name` declared in the trait `owner`.
    fn trait_fn(&self, owner: &str, name: &str) -> DeclarationId {
        self.find(Some(owner), name, |k| matches!(k, DeclarationKind::Fn(_)))
    }

    /// The struct `name`, as a type.
    fn structure(&self, name: &str) -> CheckedType {
        CheckedType::structure(self.find(None, name, |k| matches!(k, DeclarationKind::Struct(_))))
    }
}

const SOURCE: &str = "trait Shape { fn area(self) -> f64; fn sides(self) -> u32 { 3 } }\n\
trait Solid: Shape { fn volume(self) -> f64; }\n\
struct Sq { a: f64 }\n\
impl Sq { fn make() -> Sq { Sq { a: 1.0 } } const KIND: u32 = 4; }\n\
impl Shape for Sq { fn area(self) -> f64 { self.a } }\n\
trait Known { fn known(self) -> bool { true } }\n\
impl<T: Repr> Known for T {}\n\
trait Describe { fn describe(self) -> f64; }\n\
impl Describe for f64 { fn describe(self) -> f64 { self } }\n";

#[test]
fn the_impl_table_answers_inherent_visible_and_implementation() {
    // §3.1.7, §3.7.4, §3.7.5, §3.7.8: the inherent item of a type, the trait item visible on it (the
    // `impl`'s own, else the trait's default), the implementation of a trait item for a type, and
    // whether a type implements a trait, a blanket `impl` included where its bound holds
    let design = PomSource::with_core(SOURCE);
    assert!(design.diagnostics().is_empty(), "{:?}", PomSource::codes(&design));
    let items = Items { design: &design };
    let table = ImplTable::new(&design);
    let lookup = MethodLookup::new(&design, std::rc::Rc::new(ImplTable::new(&design)));
    let root = design.root_crate().id();
    let sq = items.structure("Sq");
    let admits = &mut EveryType { admitted: true };
    let refuses = &mut EveryType { admitted: false };

    // rank 1 (inherent): the functions of `impl Sq`, an associated function included; a constant is no method (§3.7.8
    // rank 1 holds functions, re-pinned with the lookup by rank from the table's `inherent`, which also answered `KIND`), and a trait
    // item is not inherent
    assert_eq!(lookup.rank_candidates(MethodRank::Inherent, &sq, "make", root, admits).len(), 1);
    assert!(lookup.rank_candidates(MethodRank::Inherent, &sq, "KIND", root, admits).is_empty());
    assert!(lookup.rank_candidates(MethodRank::Inherent, &sq, "area", root, admits).is_empty());
    assert!(lookup.rank_candidates(MethodRank::Inherent, &CheckedType::F64, "make", root, admits).is_empty());

    // rank 2 (traits): the `impl`'s own item, the trait's default, and a blanket `impl` only where its bound holds
    let own = lookup.rank_candidates(MethodRank::Trait, &sq, "area", root, admits);
    assert_eq!(own.len(), 1);
    assert_ne!(own[0], items.trait_fn("Shape", "area"), "the impl's own `area`, not the declaration");
    assert_eq!(lookup.rank_candidates(MethodRank::Trait, &sq, "sides", root, admits), [items.trait_fn("Shape", "sides")], "no override: the trait's default");
    assert_eq!(lookup.rank_candidates(MethodRank::Trait, &sq, "known", root, admits), [items.trait_fn("Known", "known")], "the blanket impl");
    assert_eq!(lookup.rank_candidates(MethodRank::Trait, &sq, "known", root, refuses), Vec::<DeclarationId>::new(), "a bound that fails leaves the blanket impl out");
    assert_eq!(lookup.rank_candidates(MethodRank::Trait, &CheckedType::F64, "describe", root, refuses).len(), 1, "an impl for a scalar needs no bound");

    // implementation: the `impl`'s item, else the default; nothing for a type that does not implement the trait
    assert_eq!(table.implementation(items.trait_fn("Shape", "area"), &sq, admits), Some(own[0]));
    assert_eq!(table.implementation(items.trait_fn("Shape", "sides"), &sq, admits), Some(items.trait_fn("Shape", "sides")));
    assert_eq!(table.implementation(items.trait_fn("Shape", "area"), &CheckedType::Bool, admits), None);
    assert_eq!(table.implementation(items.trait_fn("Solid", "volume"), &sq, admits), None);

    // implements, and the supertraits a trait requires
    assert!(table.implements(&sq, items.trait_("Shape"), admits) && !table.implements(&CheckedType::F64, items.trait_("Shape"), admits));
    assert!(table.implements(&CheckedType::F64, items.trait_("Describe"), admits) && !table.implements(&CheckedType::Bool, items.trait_("Describe"), admits));
    assert!(table.implements(&CheckedType::Bool, items.trait_("Known"), admits) && !table.implements(&CheckedType::Bool, items.trait_("Known"), refuses));
    assert_eq!(table.supertraits(items.trait_("Solid")), [items.trait_("Shape")]);
    assert!(table.supertraits(items.trait_("Shape")).is_empty());
    // the model's four traits, beside the library traits of `std`
    assert_eq!(table.traits().iter().filter(|tr| !design.declaration(**tr).owning_crate().is_std()).count(), 4);
}

#[test]
fn methods_associated_functions_and_constants_type_check() {
    // §3.1, §3.7: a method resolves through the inherent `impl` and then through a trait (its own item or
    // its default), `Type::f(..)` and `Type::NAME` are an associated function and a constant, and `Self`
    // is the type of the `impl`
    let items = "struct Sq { a: f64 }\n\
                 impl Sq { fn make(side: f64) -> Self { Sq { a: side } } const SIDES: u32 = 4; fn area(self) -> f64 { self.a * self.a } fn scaled(self, k: f64) -> Sq { Sq { a: self.a * k } } }\n\
                 trait Shape { fn perimeter(self) -> f64; fn double(self) -> f64 { 2.0 } }\n\
                 impl Shape for Sq { fn perimeter(self) -> f64 { 4.0 * self.a } }\n";
    let body = "let s = Sq::make(2.0); let a = s.area(); let t = s.scaled(2.0); let n = Sq::SIDES; let p = s.perimeter(); let d = s.double();";
    let found = GenericSources::analog_types(items, body, &["s", "a", "t", "n", "p", "d"]).unwrap_or_else(|errors| panic!("{errors:?}"));
    assert_eq!(found, ["s = struct `Sq`", "a = f64", "t = struct `Sq`", "n = u32", "p = f64", "d = f64"]);
    // an argument of another type (`E0161`, no candidate takes it, §3.2.18; it was `E0180` until the decision of
    // 2026-12-24), and a call of an associated function as a method, are refused
    let wrong = GenericSources::analog_types(items, "let s = Sq::make(2.0); let t = s.scaled(true);", &["t"]).expect_err("a bool for an f64");
    assert_eq!(wrong[0].0, "E0161", "{wrong:?}");
    let no_self = GenericSources::analog_types(items, "let s = Sq::make(2.0); let t = s.make(1.0);", &["t"]).expect_err("`make` has no `self`");
    assert!(no_self[0].0 == "E0161" && no_self[0].1.contains("associated function with no `self`"), "{no_self:?}");
}

#[test]
fn self_outside_an_impl_or_not_first_is_e0187() {
    // §3.7: `self` is the first parameter of a function in an `impl` or a trait
    let design = PomSource::with_core(&format!("{HEAD}fn loose(self) -> f64 {{ 1.0 }}\nstruct S {{ a: f64 }}\nimpl S {{ fn late(k: f64, self) -> f64 {{ 1.0 }} }}\n"));
    let found = piperine_language::types::Types::check_model(&design).expect_err("both are refused");
    let codes: Vec<String> = found.iter().map(|d| d.diagnostic.code.to_string()).collect();
    assert_eq!(codes, ["E0187", "E0187"], "{found:?}");
    assert!(found[0].diagnostic.message.contains("neither"), "{:?}", found[0]);
    assert!(found[1].diagnostic.message.contains("must be the first parameter"), "{:?}", found[1]);
}

#[test]
fn an_impl_on_a_module_type_is_accepted() {
    // §3.1.4 (the user's decision of 2026-11-22, replaces `an_impl_on_a_module_is_e0130`): a module type takes an inherent `impl`
    assert_eq!(GenericSources::standard_codes("module M() { }\nimpl M { fn f(self) -> f64 { 1.0 } }\n"), Vec::<String>::new());
}

#[test]
fn a_method_named_like_a_carrier_method_is_e0131() {
    // §3.1.3: `E0131` is retired (the name of this test is what the proof ledger of the generics feature cites): `changed`, `prev`,
    // `others` and `inflow` are free names in any `impl`, and the four below were `E0131` before
    let codes = GenericSources::standard_codes("struct S { a: f64 }\nimpl S { fn changed(self) -> bool { true } fn prev(self) -> f64 { 1.0 } fn others(self) -> f64 { 1.0 } fn inflow(self) -> f64 { 1.0 } fn fine(self) -> f64 { 1.0 } }\n");
    assert_eq!(codes, Vec::<String>::new());
}

#[test]
fn a_non_function_item_in_an_impl_on_a_nature_is_e0132() {
    // §3.1.9: `E0132` is retired (the name of this test is what the proof ledger cites): an `impl` holds any item its type
    // allows, so a constant on a nature, a bundle or a value type is legal
    assert_eq!(GenericSources::standard_codes("nature N;\nimpl Discrete<bool> for N {}\nimpl N { const K: u32 = 1; fn f(self) -> f64 { 1.0 } }\n"), Vec::<String>::new());
    assert_eq!(GenericSources::standard_codes("struct Bn { out a: Bit }\nimpl Bn { const K: u32 = 1; }\n"), Vec::<String>::new());
    assert_eq!(GenericSources::standard_codes("struct S { a: f64 }\nimpl S { const K: u32 = 1; }\n"), Vec::<String>::new());
}

#[test]
fn impl_trait_for_a_bundle_is_e0134() {
    // §3.1.9: `E0134` is retired (the name of this test is what the proof ledger cites): `impl Trait for` a bundle is an `impl`
    // like any
    let found = GenericSources::standard_found("trait Tr { fn f(self) -> f64; }\nstruct Bn { out a: Bit }\nimpl Tr for Bn { fn f(self) -> f64 { 1.0 } }\n");
    assert_eq!(GenericSources::codes_of(&found), Vec::<String>::new(), "{found:?}");
}

#[test]
fn impl_trait_for_a_nature_is_accepted() {
    // §3.1.9, MD-78: a nature takes trait impls, its `self` a handle; a trait that a nature implements is a capability
    assert_eq!(GenericSources::standard_codes("trait Cap { fn cap(self) -> f64; }\nimpl Cap for E { fn cap(self) -> f64 { 1.0 } }\n"), Vec::<String>::new());
}

#[test]
fn a_trait_impl_missing_an_item_is_e0187_naming_trait_and_type() {
    // §3.7.4: every item of the trait without a default is defined; the one with a default may be left out
    let found = GenericSources::e0187_messages("trait Shape { fn area(self) -> f64; fn sides(self) -> u32 { 3 } }\nstruct Sq { a: f64 }\nimpl Shape for Sq { }\n");
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("`impl Shape for Sq` leaves out `area`"), "{}", found[0]);
    assert!(GenericSources::e0187_messages("trait Shape { fn sides(self) -> u32 { 3 } }\nstruct Sq { a: f64 }\nimpl Shape for Sq { }\n").is_empty());
}

#[test]
fn extra_items_signatures_supertraits_crate_and_pub_are_e0187() {
    let shape = "trait Shape { fn area(self) -> f64; }\nstruct Sq { a: f64 }\n";
    // §3.7.4: an item the trait lacks, and an item of another signature
    let extra = GenericSources::e0187_messages(&format!("{shape}impl Shape for Sq {{ fn area(self) -> f64 {{ 1.0 }} fn extra(self) -> f64 {{ 1.0 }} }}\n"));
    assert!(extra.len() == 1 && extra[0].contains("`impl Shape for Sq` defines `extra`, which the trait does not have"), "{extra:?}");
    let signature = GenericSources::e0187_messages(&format!("{shape}impl Shape for Sq {{ fn area(self) -> bool {{ true }} }}\n"));
    assert!(signature.len() == 1 && signature[0].contains("`area` has the type `fn(struct `Sq`) -> bool`, the trait gives it `fn(struct `Sq`) -> f64`"), "{signature:?}");
    // §3.7.3: a supertrait the type does not implement
    let supertrait = GenericSources::e0187_messages(&format!("{shape}trait Solid: Shape {{ fn volume(self) -> f64; }}\nimpl Solid for Sq {{ fn volume(self) -> f64 {{ 1.0 }} }}\n"));
    assert!(supertrait.len() == 1 && supertrait[0].contains("does not implement the supertrait `Shape`"), "{supertrait:?}");
    // §3.7.11: no `pub` on an item of a trait impl
    let public = GenericSources::e0187_messages(&format!("{shape}impl Shape for Sq {{ pub fn area(self) -> f64 {{ 1.0 }} }}\n"));
    assert!(public.len() == 1 && public[0].contains("written `pub`"), "{public:?}");
    // §3.7.8, MD-78: the arguments a trait takes are named by the `impl`, and each item is checked under them
    let generic = "trait Conv<X, Y = X> { fn conv(self, x: X) -> Y; }\nstruct S { a: f64 }\n";
    assert!(GenericSources::e0187_messages(&format!("{generic}impl Conv<f64> for S {{ fn conv(self, x: f64) -> f64 {{ x }} }}\n")).is_empty(), "the default Y = X is f64");
    let under = GenericSources::e0187_messages(&format!("{generic}impl Conv<f64, u8> for S {{ fn conv(self, x: f64) -> f64 {{ x }} }}\n"));
    assert!(under.len() == 1 && under[0].contains("`conv`"), "{under:?}");
}

#[test]
fn an_impl_is_written_in_the_crate_of_the_trait_or_of_the_type() {
    // §3.7.7: `impl Tr for T` is in the crate that declares `Tr` or the one that declares `T`
    use piperine_language::pom::CrateGraph;
    let mut graph = CrateGraph::new();
    let app = graph.add_crate("app", "app/lib.msl").unwrap();
    let util = graph.add_crate("util", "util/lib.msl").unwrap();
    graph.add_dependency(app, "util", util).unwrap();
    let lib = "pub trait Tr { fn f(self) -> f64; }\n";
    let own_type = "use util::Tr;\nstruct S { a: f64 }\nimpl Tr for S { fn f(self) -> f64 { 1.0 } }\n";
    let foreign = "use util::Tr;\nimpl Tr for f64 { fn f(self) -> f64 { 1.0 } }\n";
    for (src, expected) in [(own_type, 0), (foreign, 1)] {
        let design = PomSource::primitive_library(Design::builder()).source("app/lib.msl", src).source("util/lib.msl", lib).crates(graph.clone()).build();
        assert!(design.diagnostics().is_empty(), "{:?}", PomSource::codes(&design));
        let found = piperine_language::types::Types::check_model(&design).err().unwrap_or_default();
        assert_eq!(found.len(), expected, "{src}: {found:?}");
        assert!(found.iter().all(|d| d.diagnostic.message.contains("declares neither the trait nor the type")), "{found:?}");
    }
}

#[test]
fn an_impl_of_repr_or_resolve_is_held_to_the_crate_rule() {
    // §3.7.7: `Repr` and `Resolve` are traits like any other, so an `impl` in a crate that declares neither the trait nor the
    // type is `E0187`
    use piperine_language::pom::CrateGraph;
    let mut graph = CrateGraph::new();
    let app = graph.add_crate("app", "app/lib.msl").unwrap();
    let util = graph.add_crate("util", "util/lib.msl").unwrap();
    graph.add_dependency(app, "util", util).unwrap();
    let lib = "pub enum E { A, B }\npub nature Pad;\nimpl Discrete<bool> for Pad {}\n";
    let repr = "use util::E;\nimpl Repr for E { const WIDTH: u32 = 1; fn encode(self) -> [bool; 1] { [match self { E::A => false, E::B => true }] } fn decode(b: [bool; 1]) -> Option<E> { if b[0] { Some(E::B) } else { Some(E::A) } } }\n";
    let resolve = "use util::Pad;\nimpl Resolve<bool> for Pad { fn resolve<const N: usize>(d: [bool; N]) -> bool { false } }\n";
    for src in [repr, resolve] {
        let design = Design::builder().source("app/lib.msl", src).source("util/lib.msl", lib).crates(graph.clone()).build();
        assert!(design.diagnostics().is_empty(), "{:?}", PomSource::codes(&design));
        let found = piperine_language::types::Types::check_model(&design).err().unwrap_or_default();
        assert_eq!(found.iter().map(|d| d.diagnostic.code.as_ref()).collect::<Vec<_>>(), ["E0187"], "{src}: {found:?}");
        assert!(found[0].diagnostic.message.contains("declares neither the trait nor the type"), "{found:?}");
    }
}

#[test]
fn an_item_of_an_impl_of_repr_or_resolve_is_not_pub() {
    // §3.7.11: an item of a trait impl has the visibility of the trait, `Repr` and `Resolve` as any other
    let repr = "#[derive(PartialEq)] enum Pick { A, B }\nimpl Repr for Pick { const WIDTH: u32 = 1; pub fn encode(self) -> [bool; 1] { [self == Pick::B] } fn decode(b: [bool; 1]) -> Option<Pick> { if b[0] { Some(Pick::B) } else { Some(Pick::A) } } }\n";
    let resolve = "nature Pad; impl Discrete<bool> for Pad {}\nimpl Resolve<bool> for Pad { pub fn resolve<const N: usize>(d: [bool; N]) -> bool { false } }\n";
    for (src, name) in [(repr, "encode"), (resolve, "resolve")] {
        let found = GenericSources::e0187_messages(src);
        assert_eq!(found.len(), 1, "{src}: {found:?}");
        assert!(found[0].contains(&format!("the item `{name}` is written `pub`")), "{}", found[0]);
    }
}

#[test]
fn trait_methods_resolve_on_values_through_bounds_and_by_path() {
    // §3.7.8: a trait's method on a value is the impl's item or the trait's default (`Callee::Method`), through a
    // bound it is the trait's function (`Callee::Bound`), and `Tr::f(x)` and `T::f(x)` call a trait item by path
    let items = "trait Shape { fn area(self) -> f64; fn doubled(self) -> f64 { 2.0 * self.area() } }\n\
                 struct Sq { a: f64 }\n\
                 impl Shape for Sq { fn area(self) -> f64 { self.a } }\n\
                 fn through<T: Shape>(x: T) -> f64 { x.area() + T::area(x) + Shape::area(x) + x.doubled() }\n";
    let body = "let s = Sq { a: 2.0 }; let a = s.area(); let b = s.doubled(); let c = Shape::area(s); let d = through(s);";
    let found = GenericSources::analog_types(items, body, &["a", "b", "c", "d"]).unwrap_or_else(|errors| panic!("{errors:?}"));
    assert_eq!(found, ["a = f64", "b = f64", "c = f64", "d = f64"]);
    let design = PomSource::with_core(&format!("{HEAD}{items}\nmodule Top() {{ }}\nanalog for Top {{ {body} }}"));
    let types = piperine_language::types::Types::check(&design, "Top").expect("the source checks");
    let table = Items { design: &design };
    let (area, doubled) = (table.trait_fn("Shape", "area"), table.trait_fn("Shape", "doubled"));
    let callees: Vec<_> = (0..design.expression_count()).filter_map(|i| types.callee(piperine_language::pom::BodyExpressionId(i as u32))).collect();
    let bound = callees.iter().filter(|callee| matches!(callee, piperine_language::types::Callee::Bound { item } if *item == area || *item == doubled)).count();
    assert_eq!(bound, 5, "x.area(), T::area(x), Shape::area(x) and x.doubled() inside `through`, and self.area() in the default: {callees:?}");
    assert!(callees.iter().any(|callee| matches!(callee, piperine_language::types::Callee::Method(item) if *item == doubled)), "s.doubled() is the trait's default");
    let own = callees.iter().filter(|callee| matches!(callee, piperine_language::types::Callee::Method(item) if *item != doubled)).count();
    assert_eq!(own, 2, "s.area() and Shape::area(s) are the impl's own item: {callees:?}");
    let missing = GenericSources::analog_types(items, "let s = 1.0; let c = Shape::area(s);", &["c"]).expect_err("f64 does not implement Shape");
    assert_eq!(missing[0].0, "E0187", "{missing:?}");
}

#[test]
fn a_bound_with_trait_arguments_is_met_by_the_impl_naming_them() {
    // MD-78: `T: Conv<u8>` is satisfied by `impl Conv<u8> for S` and not by an impl for other arguments
    let items = "trait Conv<X> { fn conv(self, x: X) -> X; }\nstruct S { a: f64 }\n\
                 impl Conv<u8> for S { fn conv(self, x: u8) -> u8 { x } }\n\
                 fn takes_u8<T: Conv<u8>>(t: T) -> u8 { 1 }\nfn takes_bool<T: Conv<bool>>(t: T) -> u8 { 1 }\n";
    let met = GenericSources::analog_types(items, "let s = S { a: 1.0 }; let r = takes_u8(s);", &["r"]);
    assert_eq!(met, Ok(vec!["r = u8".to_string()]));
    let unmet = GenericSources::analog_types(items, "let s = S { a: 1.0 }; let r = takes_bool(s);", &["r"]).expect_err("an impl for u8 is not one for bool");
    assert!(unmet[0].0 == "E0187" && unmet[0].1.contains("does not satisfy the bound `Conv<bool>`"), "{unmet:?}");
}

#[test]
fn a_blanket_impl_applies_to_every_type_its_bound_admits() {
    // §3.7.5: `impl<T: Repr> Known for T` gives `known()` to every type with a layout and to none without one
    let items = "trait Known { fn known(self) -> bool { true } }\nimpl<T: Repr> Known for T {}\n#[derive(PartialEq, Repr)] enum Mode { A, B }\nstruct Plain { a: f64 }\n";
    let met = GenericSources::analog_types(items, "let x = 3u8; let y = true; let z = 1.5; let m = Mode::A; let a = x.known(); let b = y.known(); let d = z.known(); let c = m.known();", &["a", "b", "d", "c"]);
    assert_eq!(met, Ok(["a = bool", "b = bool", "d = bool", "c = bool"].map(String::from).to_vec()));
    // a struct with no layout is not admitted
    let refused = GenericSources::analog_types(items, "let p = Plain { a: 1.0 }; let e = p.known();", &["e"]).expect_err("a struct without Repr");
    assert_eq!(refused[0].0, "E0161", "{refused:?}");
    let design = PomSource::with_core(&format!("{HEAD}{items}"));
    let table = piperine_language::types::ImplTable::new(&design);
    let known = Items { design: &design }.trait_("Known");
    let all = &mut EveryType { admitted: true };
    assert!(table.implements(&CheckedType::F64, known, all));
}

#[test]
fn overlapping_impls_are_e0187() {
    // §3.7.6: two `impl`s of one trait that apply to one type are refused used or not; arguments tell
    // impls of one generic trait apart
    let found = GenericSources::e0187_messages("trait Tr { fn f(self) -> f64 { 1.0 } }\nstruct S { a: f64 }\nimpl Tr for S {}\nimpl Tr for S {}\n");
    assert!(found.len() == 1 && found[0].contains("two `impl`s of `Tr` apply to `S`"), "{found:?}");
    let blanket = GenericSources::e0187_messages("trait Tr { fn f(self) -> f64 { 1.0 } }\nstruct S { a: f64 }\nimpl<T: Repr> Tr for T {}\nimpl Tr for u8 {}\n");
    assert!(blanket.len() == 1 && blanket[0].contains("two `impl`s of `Tr` apply to `u8`"), "{blanket:?}");
    let disjoint = "trait Tr { fn f(self) -> f64 { 1.0 } }\nstruct S { a: f64 }\nimpl<T: Repr> Tr for T {}\nimpl Tr for S {}\n";
    assert!(GenericSources::e0187_messages(disjoint).is_empty(), "S has no Repr, so the blanket impl does not apply to it");
    let args = "trait Cv<X> { fn c(self, x: X) -> X { x } }\nstruct S { a: f64 }\nimpl Cv<u8> for S {}\nimpl Cv<bool> for S {}\n";
    assert!(GenericSources::e0187_messages(args).is_empty(), "the trait's arguments tell the impls apart");
}

/// The items of a correct one-hot `impl Repr`.
const ENCODE: &str = "fn encode(self) -> [bool; 4] { [self == OneHot::A, self == OneHot::B, self == OneHot::C, self == OneHot::D] }";
const DECODE: &str = "fn decode(levels: [bool; 4]) -> Option<OneHot> { if levels[0] { Some(OneHot::A) } else if levels[1] { Some(OneHot::B) } else if levels[2] { Some(OneHot::C) } else if levels[3] { Some(OneHot::D) } else { None } }";

/// A one-hot enum whose `Repr` is written by hand, with the items `encode` and `decode` as given.
const ONE_HOT: &str = "#[derive(PartialEq)] enum OneHot { A, B, C, D }\nimpl Repr for OneHot { const WIDTH: u32 = 4; ";

#[test]
fn a_hand_written_repr_type_checks_and_is_carried() {
    // §2 rules 2 and 4: a one-hot `impl Repr` gives the type `WIDTH` levels, so a `Bit<OneHot>` carrier is accepted
    // (E0112 for the same enum without one), `OneHot::WIDTH` reads 4 and `x.encode()` is `[bool; 4]`
    let items = format!("{ONE_HOT}{ENCODE} {DECODE} }}\nfn width() -> u32 {{ OneHot::WIDTH }}\nfn levels(x: OneHot) -> [bool; 4] {{ x.encode() }}\nmodule Top() {{ signal s: Bit<OneHot> = OneHot::A; }}\n");
    let design = Design::builder().source("top.msl", format!("{HEAD}{items}")).build();
    assert!(design.diagnostics().is_empty(), "{:?}", PomSource::codes(&design));
    let types = piperine_language::types::Types::check(&design, "Top").unwrap_or_else(|found| panic!("{:?}", found.iter().map(|d| (&d.diagnostic.code, &d.diagnostic.message)).collect::<Vec<_>>()));
    assert!(!types.reached().is_empty());
    assert_eq!(GenericSources::standard_codes(&items), Vec::<String>::new(), "the whole model checks too");
    let without = Design::builder().source("top.msl", format!("{HEAD}#[derive(PartialEq)] enum OneHot {{ A, B }}\nmodule Top() {{ signal s: Bit<OneHot> = OneHot::A; }}\n")).build();
    let found = piperine_language::types::Types::check(&without, "Top").err().expect("no Repr");
    assert_eq!(found[0].diagnostic.code, "E0112");
}

#[test]
fn a_hand_written_repr_missing_an_item_is_e0187() {
    // §2: `WIDTH`, `encode` and `decode`, no other item, each with the signature §2 gives
    let missing = GenericSources::e0187_messages(&format!("{ONE_HOT}{ENCODE} }}\n"));
    assert!(missing.len() == 1 && missing[0].contains("`impl Repr for OneHot` leaves out `decode`"), "{missing:?}");
    let extra = GenericSources::e0187_messages(&format!("{ONE_HOT}{ENCODE} {DECODE} fn more(self) -> f64 {{ 1.0 }} }}\n"));
    assert!(extra.len() == 1 && extra[0].contains("defines `more`"), "{extra:?}");
    let wrong = GenericSources::e0187_messages(&format!("{ONE_HOT}fn encode(self) -> [bool; 3] {{ [true, false, false] }} {DECODE} }}\n"));
    assert!(wrong.len() == 1 && wrong[0].contains("`encode` has the type"), "{wrong:?}");
}

/// A generic `Pair<T>` whose `Repr` is written by hand: two copies of the levels of `T`, so its `WIDTH` is `2 * T::WIDTH`.
const GENERIC_PAIR: &str = "#[derive(PartialEq)] struct Pair<T> { a: T, b: T }\n\
    impl<T: Repr> Repr for Pair<T> {\n\
        const WIDTH: u32 = 2 * T::WIDTH;\n\
        fn encode(self) -> [bool; 2 * T::WIDTH] { let first = self.a.encode(); let second = self.b.encode(); [false; 2 * T::WIDTH] }\n\
        fn decode(levels: [bool; 2 * T::WIDTH]) -> Option<Pair<T>> { None }\n\
    }\n";

/// The trait `Repr` as Part I §2 prints it, under a name of the model's own, with a type that implements it.
const LAYOUT: &str = "pub trait Layout {\n\
        const WIDTH: u32;\n\
        fn encode(self) -> [bool; Self::WIDTH];\n\
        fn decode(levels: [bool; Self::WIDTH]) -> Option<Self>;\n\
    }\n\
    struct Three { a: bool }\n\
    impl Layout for Three { const WIDTH: u32 = 3; fn encode(self) -> [bool; 3] { [self.a; 3] } fn decode(levels: [bool; 3]) -> Option<Three> { Some(Three { a: levels[0] }) } }\n\
    fn levels<T: Layout>(x: T) -> [bool; T::WIDTH] { x.encode() }\n\
    fn turned<T: Layout>(x: T) -> Option<T> { T::decode(levels(x)) }\n\
    module Top() { }\n";

#[test]
fn a_model_writes_the_trait_repr_under_its_own_name() {
    // §1.2.5, §3.7.1: the constant of any trait is a length, as `WIDTH` of `Repr` is
    let used = "fn three() -> [bool; 3] { levels(Three { a: true }) }\nanalog for Top { let a = three(); let b = turned(Three { a: true }); }\n";
    assert_eq!(CheckedSource::standard_outcome(&format!("{LAYOUT}{used}")), Vec::new());
    // the length is the one the `impl` of the type gives, known where the type is
    let found = CheckedSource::standard_outcome(&format!("{LAYOUT}analog for Top {{ let a: [bool; 4] = levels(Three {{ a: true }}); }}\n"));
    assert!(matches!(found.as_slice(), [(code, message)] if code == "E0180" && message.contains("[bool; 4]") && message.contains("[bool; 3]")), "{found:?}");
}

#[test]
fn a_length_over_a_constant_of_an_open_type_names_the_type() {
    // §1.2.3: `2 * T::WIDTH` and `2 * U::WIDTH` are two lengths of one definition
    let two = "fn mixed<T: Layout, U: Layout>(x: T, y: U) -> [bool; 2 * T::WIDTH] { [true; 2 * U::WIDTH] }\nanalog for Top { let a = mixed(Three { a: true }, Three { a: true }); }\n";
    let found = CheckedSource::standard_outcome(&format!("{LAYOUT}{two}"));
    assert!(matches!(found.as_slice(), [(code, message)] if code == "E0180" && message.contains("2 * T::WIDTH")), "{found:?}");
    // a constant that is no integer counts nothing
    let gain = "trait Gain { const GAIN: f64; }\nstruct One { a: bool }\nimpl Gain for One { const GAIN: f64 = 2.0; }\nfn gained<T: Gain>(x: T) -> [f64; T::GAIN] { [1.0; 2] }\nmodule Top() { }\nanalog for Top { let a = gained(One { a: true }); }\n";
    let found = CheckedSource::standard_outcome(gain);
    assert!(found.iter().any(|(code, message)| code == "E0188" && message.contains("T::GAIN")), "{found:?}");
}

#[test]
fn a_hand_written_repr_on_a_generic_type_is_typed_per_argument() {
    // GN-32 AC 1 (§2 rule 2, §3.8): `impl<T: Repr> Repr for Pair<T>` is accepted with `T` opaque, and `Pair<u8>`, `Pair<bool>`
    // and `Pair<f64>` then satisfy `Repr` through their own `WIDTH` (`2 * T::WIDTH`), so each is a carried type
    let carriers = "module Top() { signal s: Bit<Pair<u8>> = Pair { a: 1u8, b: 2u8 }; signal t: Bit<Pair<bool>> = Pair { a: true, b: false }; signal u: Bit<Pair<f64>> = Pair { a: 1.0, b: 2.0 }; }\n";
    let items = format!("{GENERIC_PAIR}{carriers}");
    let design = Design::builder().source("top.msl", format!("{HEAD}{items}")).build();
    assert!(design.diagnostics().is_empty(), "{:?}", PomSource::codes(&design));
    let checked = piperine_language::types::Types::check(&design, "Top");
    assert!(checked.is_ok(), "{:?}", checked.err().map(|found| found.iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())).collect::<Vec<_>>()));
    assert_eq!(GenericSources::standard_codes(&items), Vec::<String>::new(), "the whole model checks too");
    // an argument with no `Repr` leaves the instance without one: E0112, naming the instance
    let plain = format!("{GENERIC_PAIR}struct Plain {{ x: f64 }}\nmodule Top() {{ signal s: Bit<Pair<Plain>> = Pair {{ a: Plain {{ x: 1.0 }}, b: Plain {{ x: 2.0 }} }}; }}\n");
    let design = Design::builder().source("top.msl", format!("{HEAD}{plain}")).build();
    let found = piperine_language::types::Types::check(&design, "Top").err().expect("Plain has no Repr");
    assert_eq!(found[0].diagnostic.code, "E0112", "{:?}", found.iter().map(|d| d.diagnostic.message.clone()).collect::<Vec<_>>());
}

#[test]
fn a_trait_impl_on_a_module_type_is_accepted_and_binds_self_to_the_template() {
    // §3.1.4, §3.7.4 (the user's decision of 2026-11-22): `impl Mosfet for Bsim4` gives the module type the trait's functions,
    // `self` being the template whose params it reads
    let src = "trait Mosfet { fn vth(self) -> f64; }\nmodule Bsim4(d: Electrical, g: Electrical, s: Electrical, b: Electrical) { vth0: f64 = 0.4; }\nimpl Mosfet for Bsim4 { fn vth(self) -> f64 { self.vth0 } }\nimpl Bsim4 { fn doubled(self) -> f64 { self.vth0 * 2.0 } }\n";
    assert_eq!(GenericSources::standard_codes(src), Vec::<String>::new());
}

#[test]
fn a_module_impl_function_that_reads_the_solve_is_e0122() {
    // §3.1.4: a function of an `impl` on a module type reads what its call site admits (T1 row 24). One that reads time was
    // `E0122` in the function (DD3); since spec-closure T213 it is no error in itself, and a call of it where its position
    // admits less is the code of that position: `E0321` in a param default (Appendix B.2.1, row 7), naming the function. The
    // name of the test is kept, which the ledgers of earlier features cite.
    let src = "module Bsim4(d: Electrical) { vth0: f64 = 0.4; }\nimpl Bsim4 { fn late(self) -> f64 { now() } }\n";
    assert_eq!(GenericSources::standard_codes(src), Vec::<String>::new());
    let called = format!("{src}const N1: Bsim4 = Bsim4 {{ vth0: 0.3 }};\nmodule Top() {{ vt: f64 = N1.late(); }}\n");
    let found = GenericSources::standard_found(&called);
    assert_eq!(GenericSources::codes_of(&found), ["E0321"], "{:?}", found.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
    assert!(found[0].diagnostic.message.contains("`late`"), "names the function: {}", found[0].diagnostic.message);
}

#[test]
fn a_trait_plus_fn_bound_admits_only_a_module_that_implements_the_trait() {
    // §8.4.5 (T88, proven with a real trait): `N: Mosfet + Fn(Electrical)` admits `Bsim4`, which declares `impl Mosfet for`, and
    // refuses `Plain`, which has the ports but not the impl: `E0187` naming the module and the trait
    let head = "trait Mosfet { fn vth(self) -> f64; }\nmodule Bsim4(d: Electrical) { vth0: f64 = 0.4; }\nimpl Mosfet for Bsim4 { fn vth(self) -> f64 { self.vth0 } }\nmodule Plain(d: Electrical) { }\n\
                module Pair<N: Mosfet + Fn(Electrical)>(x: Electrical) { n: N; let one = n(x); }\n";
    assert_eq!(GenericSources::standard_codes(&format!("{head}module Top() {{ signal x: Electrical; let p = Pair::<Bsim4>(x) {{ n: Bsim4 {{ }} }}; }}\n")), Vec::<String>::new());
    let refused = GenericSources::standard_found(&format!("{head}module Top() {{ signal x: Electrical; let p = Pair::<Plain>(x) {{ n: Plain {{ }} }}; }}\n"));
    assert_eq!(GenericSources::codes_of(&refused), ["E0187"], "{:?}", refused.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
    assert!(refused[0].diagnostic.message.contains("Plain") && refused[0].diagnostic.message.contains("Mosfet"), "{}", refused[0].diagnostic.message);
}

#[test]
fn a_trait_method_with_its_own_generic_parameters_is_checked_under_the_impl_s() {
    // §3.7.4, §3.8: the trait's `K` and the `impl`'s `K` are declared apart; the `impl`'s method is checked with the trait's
    // parameters standing for its own, position by position, so two equal signatures are no `E0187`; two lengths swapped still are
    let head = "struct G { a: f64 }\n";
    let constant = "trait Sc { fn sc<const K: usize>(self, a: [f64; K]) -> f64; }\n";
    assert!(GenericSources::e0187_messages(&format!("{head}{constant}impl Sc for G {{ fn sc<const K: usize>(self, a: [f64; K]) -> f64 {{ a[0] }} }}\n")).is_empty());
    assert!(GenericSources::e0187_messages(&format!("{head}{constant}impl Sc for G {{ fn sc<const J: usize>(self, a: [f64; J]) -> f64 {{ a[0] }} }}\n")).is_empty(), "named apart");
    let two = "trait Tw { fn tw<const K: usize, const L: usize>(self, a: [f64; K], b: [f64; L]) -> f64; }\n";
    assert!(GenericSources::e0187_messages(&format!("{head}{two}impl Tw for G {{ fn tw<const K: usize, const L: usize>(self, a: [f64; K], b: [f64; L]) -> f64 {{ a[0] }} }}\n")).is_empty());
    let swapped = GenericSources::e0187_messages(&format!("{head}{two}impl Tw for G {{ fn tw<const K: usize, const L: usize>(self, a: [f64; L], b: [f64; K]) -> f64 {{ a[0] }} }}\n"));
    assert!(swapped.len() == 1 && swapped[0].contains("`tw`"), "{swapped:?}");
    let typed = "trait Pick { fn pick<T>(self, a: T) -> T; }\n";
    assert!(GenericSources::e0187_messages(&format!("{head}{typed}impl Pick for G {{ fn pick<U>(self, a: U) -> U {{ a }} }}\n")).is_empty());
}

/// The engine traits `std::core` declares: each an `extern "intrinsic"` trait the engine implements.
struct EngineTraits;

impl EngineTraits {
    /// The engine traits with the names of their generic parameters.
    const DECLARED: [(&'static str, &'static [&'static str]); 5] = [("Nature", &[]), ("Fn", &[]), ("Probe", &[]), ("RecordFields", &[]), ("As", &["T"])];

    /// The traits whose impls the engine gives: no `impl` of them is written anywhere in `std` (§3 rule 10, §4).
    const ENGINE_GIVEN: [&'static str; 5] = ["EnumWithoutFields", "Fn", "Nature", "Probe", "RecordFields"];

    /// The capabilities of a nature, each a plain trait of `std::core` whose impls are written as MSL text (§4).
    const CAPABILITIES: [&'static str; 5] = ["Discrete", "Potential", "Flow", "Continuous", "Conservative"];

    /// The names of the `extern "intrinsic"` traits of `std::core` that no `impl` written in `std` implements.
    fn engine_given(design: &Design) -> Vec<String> {
        let declarations = design.std_crate().declarations();
        let implemented: Vec<DeclarationId> = declarations.iter().filter_map(|declaration| declaration.as_impl()?.trait_path()?.target()).map(|target| target.id()).collect();
        let mut names: Vec<String> = declarations
            .iter()
            .filter_map(|declaration| declaration.as_trait().filter(|found| found.is_intrinsic()).map(|_| *declaration))
            .filter(|declaration| !implemented.contains(&declaration.id()))
            .filter_map(|declaration| declaration.name().map(str::to_string))
            .collect();
        names.sort();
        names
    }
}

/// C49: the engine gives an impl for exactly five traits, `Fn`, `RecordFields`, `Probe`, `Nature` and `EnumWithoutFields`; the capabilities
/// `Discrete`, `Potential` and `Flow` are impls written as text, and `Continuous` and `Conservative` blanket impls of `std`.
#[test]
fn name03_ac2_give_engine_impl_exactly_four_traits_fn() {
    let design = Design::builder().source("top.msl", "fn main_item() {}\n").build();
    assert_eq!(EngineTraits::engine_given(&design), EngineTraits::ENGINE_GIVEN, "the traits whose impls the engine gives");
    for name in EngineTraits::CAPABILITIES {
        let declared = design.std_crate().find(&format!("core::{name}")).unwrap_or_else(|| panic!("`std::core` declares `{name}`"));
        assert!(!declared.as_trait().unwrap_or_else(|| panic!("`{name}` is a trait")).is_intrinsic(), "`{name}` is a plain trait");
    }
    let blanket: Vec<String> = design
        .std_crate()
        .declarations()
        .iter()
        .filter_map(|declaration| declaration.as_impl())
        .filter(|implementation| implementation.self_value_type().text() == "N")
        .filter_map(|implementation| implementation.trait_path().map(|path| path.text().to_string()))
        .collect();
    for name in ["Continuous", "Conservative"] {
        assert!(blanket.iter().any(|written| written == name), "`std` writes the blanket impl of `{name}`: {blanket:?}");
    }
}

#[test]
fn the_engine_traits_are_declared_in_std() {
    let design = Design::builder().source("top.msl", "fn main_item() {}\n").build();
    for (name, generics) in EngineTraits::DECLARED {
        let declared = design.std_crate().find(&format!("core::{name}")).unwrap_or_else(|| panic!("`std::core` declares `{name}`"));
        let found = declared.as_trait().unwrap_or_else(|| panic!("`{name}` is a trait"));
        assert!(found.is_intrinsic(), "`{name}` is an `extern \"intrinsic\"` trait");
        let written: Vec<String> = found.generics().iter().map(|parameter| parameter.name().unwrap_or_default().to_string()).collect();
        assert_eq!(written, generics, "the generic parameters of `{name}`");
    }
}

/// A trait whose `const` has no value, a module that gives it, and a source generic over the trait reading it.
const GIVEN_ITEMS: &str = "trait Waveform { const GIVEN: bool; }\n\
                           module pulse() -> f64 { 1.0 }\n\
                           impl Waveform for pulse { const GIVEN: bool = true; }\n\
                           module Source<W: Waveform + Fn() -> f64>(a: Electrical) { given: bool = W::GIVEN; }\n";

#[test]
fn a_trait_constant_without_a_value_is_given_by_each_impl() {
    // §3.7.1: "A constant may have a value, its default, or none"; `W::GIVEN` in a module generic over `W: Waveform` reads the impl's
    let source = format!("{GIVEN_ITEMS}module Top() {{ signal a: Electrical; let s = Source::<pulse>(a); }}\n");
    assert_eq!(GenericSources::standard_codes(&source), Vec::<String>::new(), "{:?}", GenericSources::standard_found(&source).iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
}

#[test]
fn an_impl_that_leaves_out_a_trait_constant_is_e0187() {
    // §3.7's errors: an `impl` of a trait with a `const` that has no value gives it, else `E0187` naming the constant
    let source = "trait Waveform { const GIVEN: bool; }\nmodule pulse() -> f64 { 1.0 }\nimpl Waveform for pulse { }\n";
    let found = GenericSources::standard_found(source);
    assert_eq!(GenericSources::codes_of(&found), ["E0187"], "{:?}", found.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
    assert!(found[0].diagnostic.message.contains("GIVEN"), "{}", found[0].diagnostic.message);
}

/// An impl of an intrinsic trait written outside `std` is `E0187`, for each of the nine intrinsic traits §3.7.7 lists.
#[test]
fn name03_ac1_crate_other_than_std_writes_impl_intrinsic() {
    let impls = [
        ("Nature", "struct S { a: f64 }\nimpl Nature for S {}\n"),
        ("Fn", "struct S { a: f64 }\nimpl Fn for S {}\n"),
        ("Integer", "struct S { a: f64 }\nimpl Integer for S {}\n"),
        ("RecordValue", "struct S { a: f64 }\nimpl RecordValue for S {}\n"),
        ("TableRow", "struct S { a: f64 }\nimpl TableRow for S {}\n"),
        ("As", "struct S { a: f64 }\nimpl As<f64> for S { fn cast(self) -> f64 { 1.0 } }\n"),
        ("Changes", "struct S { a: f64 }\nimpl Changes<f64> for S {}\n"),
        ("Shared", "struct S { a: f64 }\nimpl Shared<f64> for S {}\n"),
        ("Conserved", "struct S { a: f64 }\nimpl Conserved for S {}\n"),
    ];
    for (name, source) in impls {
        let messages = GenericSources::e0187_messages(source);
        let needle = format!("`{name}` is an intrinsic trait and takes impls in `std` alone");
        assert!(messages.iter().any(|message| message.contains(&needle)), "{name}: {messages:?}");
    }
    // a trait of the model is no intrinsic trait, and `std` itself writes its impls of them
    assert_eq!(GenericSources::standard_codes("trait Tr {}\nstruct S { a: f64 }\nimpl Tr for S {}\n"), Vec::<String>::new());
}

#[test]
fn vis02_ac1_inherent_impl_written_outside_crate_declares_type() {
    // VIS-02 AC 1, §3.1.9, §3.7.7: an inherent `impl` is written in the crate that declares its type, a nature included; on a
    // primitive type or on a type form it belongs to `std`
    use piperine_language::pom::CrateGraph;
    let own = "nature Own;\nimpl Discrete<bool> for Own {}\nstruct S { a: f64 }\nenum Mode { A, B }\nmodule M() { }\n";
    let accepted = [own.to_string() + "impl S { fn f(self) -> f64 { 1.0 } }\nimpl Own { fn g(self) -> bool { true } }\nimpl Mode { fn h(self) -> bool { true } }\nimpl M { fn k(self) -> f64 { 1.0 } }\n"];
    let refused = [
        "impl f64 { fn f(self) -> f64 { 1.0 } }\n",
        "impl u8 { fn f(self) -> f64 { 1.0 } }\n",
        "impl [f64; 2] { fn f(self) -> f64 { 1.0 } }\n",
        "impl<T> Option<T> { fn f(self) -> f64 { 1.0 } }\n",
        "impl Electrical { fn f(self) -> f64 { 1.0 } }\n",
        "impl Bit<f64> { fn f(self) -> f64 { 1.0 } }\n",
    ];
    let check = |text: &str| GenericSources::standard_codes(text);
    for text in &accepted {
        assert_eq!(check(text), Vec::<String>::new(), "{text}");
    }
    for text in refused {
        assert_eq!(check(text), ["E0187"], "{text}");
    }
    // another crate's struct and enum, reached by `use`, are no type of this crate
    let mut graph = CrateGraph::new();
    let app = graph.add_crate("app", "app/lib.msl").unwrap();
    let util = graph.add_crate("util", "util/lib.msl").unwrap();
    graph.add_dependency(app, "util", util).unwrap();
    let lib = "pub struct Cell { pub a: f64 }\npub enum Mode { A, B }\n";
    for written in ["impl Cell { fn f(self) -> f64 { 1.0 } }\n", "impl Mode { fn f(self) -> f64 { 1.0 } }\n"] {
        let design = PomSource::primitive_library(Design::builder()).source("app/lib.msl", format!("use util::{{Cell, Mode}};\n{written}")).source("util/lib.msl", lib).crates(graph.clone()).build();
        let found = piperine_language::types::Types::check_model(&design).err().unwrap_or_default();
        let foreign: Vec<_> = found.iter().filter(|diagnostic| diagnostic.diagnostic.code == "E0187").collect();
        assert_eq!(foreign.len(), 1, "{written}: {found:?}");
        assert!(foreign[0].diagnostic.message.contains("another crate"), "{found:?}");
    }
}

#[test]
fn vis02_ac2_crate_implements_trait_another_crate_own_module() {
    // VIS-02 AC 2, §3.7.7: a crate implements a trait of another crate for its own module, nature or struct; an `impl`
    // written for an alias of its own module is one for that module (§8.6.11, CALL-05 AC 2)
    use piperine_language::pom::CrateGraph;
    let mut graph = CrateGraph::new();
    let app = graph.add_crate("app", "app/lib.msl").unwrap();
    let util = graph.add_crate("util", "util/lib.msl").unwrap();
    graph.add_dependency(app, "util", util).unwrap();
    let lib = "pub trait Tr { fn f(self) -> f64; }\n";
    let own_types = [
        "module M(x: f64) { }\nimpl Tr for M { fn f(self) -> f64 { 1.0 } }\n",
        "nature N;\nimpl Discrete<bool> for N {}\nimpl Tr for N { fn f(self) -> f64 { 1.0 } }\n",
        "struct S { a: f64 }\nimpl Tr for S { fn f(self) -> f64 { 1.0 } }\n",
    ];
    for own in own_types {
        let src = format!("use util::Tr;\n{own}");
        let design = Design::builder().source("app/lib.msl", src.clone()).source("util/lib.msl", lib).crates(graph.clone()).build();
        let found: Vec<_> = piperine_language::types::Types::check_model(&design).err().unwrap_or_default().into_iter().filter(|diagnostic| diagnostic.diagnostic.message.contains("declares neither the trait nor the type")).collect();
        assert!(found.is_empty(), "{src}: {found:?}");
    }
    let src = "use util::Tr;\nmodule M() { }\nalias A = M;\nimpl Tr for A { fn f(self) -> f64 { 1.0 } }\n";
    let design = Design::builder().source("app/lib.msl", src).source("util/lib.msl", lib).crates(graph.clone()).build();
    let codes: Vec<String> = piperine_language::types::Types::check_model(&design).err().unwrap_or_default().into_iter().map(|diagnostic| diagnostic.diagnostic.code.to_string()).collect();
    assert!(codes.is_empty(), "{src}: {codes:?}");
}

#[test]
fn vis02_ac3_two_impls_one_trait_apply_some_type() {
    // VIS-02 AC 3, §3.7.6: two impls of one trait that apply to some type are `E0187`, a default of the trait's parameters
    // applied to their headers first
    let tr = "trait Tr<T = bool> { fn f(self) -> bool; }\nstruct S { a: f64 }\n";
    let body = "{ fn f(self) -> bool { true } }";
    let codes = |impls: &str| GenericSources::standard_codes(&format!("{tr}{impls}"));
    assert_eq!(codes(&format!("impl Tr for S {body}\nimpl Tr<bool> for S {body}\n")), ["E0187"], "a default is the argument written");
    assert_eq!(codes(&format!("impl Tr for S {body}\nimpl Tr<u8> for S {body}\n")), Vec::<String>::new(), "another argument is another impl");
    assert_eq!(codes(&format!("impl Tr for S {body}\nimpl Tr for S {body}\n")), ["E0187"]);
    // two blanket impls of one trait always have a type in common
    assert_eq!(codes(&format!("impl<T: Repr> Tr for T {body}\nimpl<T: Default> Tr for T {body}\n")), ["E0187"]);
    // a trait of `std` takes its defaults the same way, `Self` read as the type the `impl` is written for: `Add` is
    // `Add<Rhs = Self, Out = Self>`, so `impl Add for S` is `impl Add<S, S> for S`
    let add = |rhs: &str, arm: &str| format!("struct S {{ a: f64 }}\nimpl Add for S {{ fn add(self, rhs: S) -> S {{ S {{ a: self.a }} }} }}\nimpl Add<{rhs}> for S {{ fn add(self, rhs: {rhs}) -> S {{ {arm} }} }}\n");
    assert_eq!(GenericSources::standard_codes(&add("S", "S { a: rhs.a }")), ["E0187"], "`Add` and `Add<S>` for `S` are one impl");
    assert_eq!(GenericSources::standard_codes(&add("f64", "S { a: rhs }")), Vec::<String>::new(), "`Add<f64>` is another impl");
}

/// The derivable traits (P1.12), each with a tuple and an array whose parts have it and a tuple that has a part without it.
struct DerivableTrait {
    /// The trait as a bound is written.
    name: &'static str,
    /// An argument whose type is a tuple of parts that have the trait.
    tuple: &'static str,
    /// An argument whose type is an array of parts that have the trait.
    array: &'static str,
    /// An argument whose type is a tuple with a part that has not.
    broken: &'static str,
    /// An argument whose type is a tuple of `()` and a part that has the trait.
    with_unit: &'static str,
}

impl DerivableTrait {
    /// The ten traits a tuple and an array derive (P1.12).
    const ALL: [DerivableTrait; 10] = [
        DerivableTrait { name: "PartialEq", tuple: "(1u8, true)", array: "[1.5, 2.5]", broken: "(1u8, Plain { x: 1 })", with_unit: "((), 1u8)" },
        DerivableTrait { name: "Eq", tuple: "(1u8, true)", array: "[1u8, 2]", broken: "(1u8, 2.5)", with_unit: "((), 1u8)" },
        DerivableTrait { name: "PartialOrd", tuple: "(1u8, 2.5)", array: "[1.5, 2.5]", broken: "(1u8, true)", with_unit: "((), 1u8)" },
        DerivableTrait { name: "Ord", tuple: "(1u8, 2i8)", array: "[1u8, 2]", broken: "(1u8, 2.5)", with_unit: "((), 1u8)" },
        DerivableTrait { name: "Hash", tuple: "(1u8, true)", array: "[1u8, 2]", broken: "(1u8, 2.5)", with_unit: "((), 1u8)" },
        DerivableTrait { name: "Debug", tuple: "(1u8, 2.5)", array: "[true, false]", broken: "(1u8, Plain { x: 1 })", with_unit: "((), 1u8)" },
        DerivableTrait { name: "Default", tuple: "(Some(1u8), ())", array: "[Some(1u8), None]", broken: "(1u8, 2u8)", with_unit: "((), Some(1u8))" },
        DerivableTrait { name: "Repr", tuple: "(1u8, true)", array: "[1u8, 2]", broken: "(1u8, \"text\")", with_unit: "((), 1u8)" },
        DerivableTrait { name: "RecordValue", tuple: "(1u8, 2.5)", array: "[true, false]", broken: "(1u8, 0u8..3)", with_unit: "((), 1u8)" },
        DerivableTrait { name: "TableRow", tuple: "(1.5, [2.5, 3.5])", array: "[1u8, 2]", broken: "(1.5, \"text\")", with_unit: "((), 1.5)" },
    ];

    /// A source with the function `need` bounded by this trait and `call` as the body of a function that calls it.
    fn source(&self, call: &str) -> String {
        format!("struct Plain {{ x: u8 }}\nfn need<T: {}>(x: T) -> bool {{ true }}\nfn caller() -> bool {{ {call} }}\n", self.name)
    }
}

#[test]
fn name08_ac1_part_tuple_array_implements_derivable_trait_partialeq() {
    // P1.12, H.8 rule 7: a tuple and an array implement each derivable trait every one of their parts does, with no
    // derive written: the bound `T: Tr` is met by `(a, b)` and `[a; N]` of parts that implement `Tr`, and a part that does not
    // implement it breaks the bound of the call (`E0187` at the call, §3.8.7), whatever the other parts are
    for derivable in &DerivableTrait::ALL {
        let name = derivable.name;
        for argument in [derivable.tuple, derivable.array] {
            let found = GenericSources::standard_found(&derivable.source(&format!("need({argument})")));
            assert_eq!(GenericSources::codes_of(&found), Vec::<String>::new(), "{name}: `{argument}` implements it by its parts");
        }
        let refused = GenericSources::standard_found(&derivable.source(&format!("need({})", derivable.broken)));
        assert_eq!(GenericSources::codes_of(&refused), ["E0187"], "{name}: `{}` has a part without it", derivable.broken);
        assert!(refused[0].diagnostic.message.contains(name), "{name}: {}", refused[0].diagnostic.message);
    }
}

#[test]
fn name08_ac2_give_derivable_trait_repr_width_0_so() {
    // P1.12, H.8 rule 7: `()` implements every derivable trait, with a `Repr` of width 0, alone and as a part of a tuple
    // or an array, and `() == ()` is a `bool` (its value, `true`, is the elaborator's: `name08_ac2_unit_equals_unit_is_true` of `elab_values`)
    for derivable in &DerivableTrait::ALL {
        // `()` has no column of a table (§22.6.4 rule 7), so no `TableRow`: the one trait of the ten it lacks, with the tuple holding it
        let unit_arguments: &[&str] = if derivable.name == "TableRow" { &[] } else { &["()", derivable.with_unit, "[(), ()]"] };
        for argument in unit_arguments {
            let found = GenericSources::standard_found(&derivable.source(&format!("need({argument})")));
            assert_eq!(GenericSources::codes_of(&found), Vec::<String>::new(), "{}: `{argument}`", derivable.name);
        }
    }
    let table = GenericSources::standard_found(&DerivableTrait::ALL[9].source("need(())"));
    assert_eq!(GenericSources::codes_of(&table), ["E0187"], "`()` has no column");
    assert_eq!(GenericSources::standard_codes("fn same() -> bool { () == () }\nfn other() -> bool { () != () }\nfn less() -> bool { ((), 1u8) < ((), 2u8) }\n"), Vec::<String>::new());
}

#[test]
fn name08_ac2_option_of_empty_array_is_no_table_row() {
    // §22.6.4: a row part with no leaf has no column, so `Option<[f64; 0]>` is no `TableRow` (its `None` could never be
    // written), and an array of it, in a tuple, breaks the bound too
    let source = |call: &str| format!("fn need<T: TableRow>(x: T) -> bool {{ true }}\nfn caller() -> bool {{ let empty: Option<[f64; 0]> = None; {call} }}\n");
    for call in ["need(empty)", "need((1.5, empty))", "need([empty, empty])"] {
        assert_eq!(GenericSources::codes_of(&GenericSources::standard_found(&source(call))), ["E0187"], "`{call}`");
    }
}

#[test]
fn name08_ac4_recordvalue_written_derive_report_e0904() {
    // P1.12, A.1, §3.2.13: no derive gives `RecordValue`, a type has it when every part of it does; the name in a `#[derive]`
    // is `E0904` at the name, once for each time it is written, and a derive of the traits of H.8 beside it is not one
    let found = GenericSources::standard_found("#[derive(PartialEq, RecordValue)] struct S { x: f64 }\n#[derive(RecordValue)] enum Mark { A, B }\n");
    assert_eq!(GenericSources::codes_of(&found), ["E0904", "E0904"]);
    assert!(found[0].diagnostic.message.contains("`RecordValue` is written in the `#[derive(..)]` of `S`"), "{}", found[0].diagnostic.message);
    assert_eq!(GenericSources::standard_codes("#[derive(PartialEq, Debug)] struct S { x: f64 }\nfn field(s: S) -> f64 { s.x }\n"), Vec::<String>::new());
}

/// §2 rules 2 and 5: explicit discriminants choose the tag, so `#[derive(Repr)] enum E { A = 3, B = 7 }` has a tag of three
/// levels, the ones 7 needs, where its two variants alone would need one: `E::WIDTH` is 3 by value in a param value, the IR
/// lays `E` out with a 3-level tag holding 3 and 7, a `Bit<E>` signal carries it, and `encode` gives `[bool; 3]` in an analog
/// body. (`encode` in a param value is the elaborator's, refused by name until it lands.)
#[test]
fn a_repr_enum_tag_holds_its_largest_discriminant() {
    // re-pinned by T257: the sparse discriminants 3 and 7 need `#[repr(u3)]` (§1.3.7), which gives the 3-level tag the largest discriminant gave
    let items = "#[derive(Repr, PartialEq)] #[repr(u3)] enum E { A = 3, B = 7 }\n\
                 fn levels(x: E) -> [bool; 3] { x.encode() }\n\
                 fn set(l: [bool; 3]) -> f64 { (if l[0] { 1.0 } else { 0.0 }) + (if l[1] { 10.0 } else { 0.0 }) + (if l[2] { 100.0 } else { 0.0 }) }\n";
    let top = "module Top() { w: f64 = E::WIDTH as f64; signal s: Bit<E> = E::B; signal o: Electrical; }\nanalog for Top { i(o) +> set(levels(E::B)) + set(E::A.encode()); }\n";
    let src = format!("{items}{top}");
    assert_eq!(piperine_language_fixtures::elaboration_forms::IrReading::param_values(&src), ["3.0".to_string()]);
    let ir = piperine_language_fixtures::elaboration::SourceElaboration::ir(&src, "Top");
    let (_, data) = piperine_language_fixtures::elaboration_forms::IrReading::arena_entry(&ir, "E");
    let piperine_ir::ModelTypeKind::Enum { tag_levels, variants } = &data.kind else { panic!("`E` is an enum: {:?}", data.kind) };
    assert_eq!((*tag_levels, variants.iter().map(|variant| variant.discriminant).collect::<Vec<_>>()), (3, vec![3, 7]));
}

#[test]
fn a_range_without_both_bounds_is_no_source_of_elements() {
    // H.6 rule 3: ranges over floats and ranges without a lower or an upper bound are not iterators, so none meets `IntoIterator` or
    // `Reversible` (H.7), and none has their methods
    let items = "fn count<T, I: IntoIterator<T>>(i: I) -> usize { i.into_iter().count() }\nfn back<T, I: Reversible<T>>(i: I) -> usize { i.rev().count() }";
    for (value, code) in [
        ("[1u8, 2].iter().zip(0u8..).count()", "E0187"),
        ("[1u8, 2].iter().zip(..3u8).count()", "E0187"),
        ("(0u8..3).zip(0u8..).count()", "E0187"),
        ("count(0u8..)", "E0187"),
        ("count(0.0..1.0)", "E0187"),
        ("back(0u8..)", "E0187"),
        ("(0u8..).into_iter().count()", "E0161"),
        ("Range::into_iter(0u8..).count()", "E0161"),
        ("IntoIterator::into_iter(0u8..).count()", "E0187"),
    ] {
        let found = SourceElaboration::run(&ElaborationForms::with_params(items, &format!("x: usize = {value};")), "Top").expect_err(value);
        assert_eq!(SourceElaboration::codes(&found), [code], "{value}: {found:?}");
    }
    let values = IrReading::param_values(&ElaborationForms::with_params(items, "a: usize = [1u8, 2].iter().zip(0u8..3).count(); b: usize = count(0u8..=3); c: usize = back(0u8..3); d: usize = Range::into_iter(0u8..3).count(); e: usize = count([1u8]);"));
    assert_eq!(values, ["2", "4", "3", "3", "1"]);
}

/// Every derivable trait of H.8 is one entry of the table for a struct that lists it, held at a bound by the derive; a struct that does
/// not list it, and one whose field lacks it, are `E0187` at the call.
#[test]
fn a_derive_meets_the_bound_of_each_trait_it_lists() {
    let head = "#[derive(Repr, PartialEq, Eq, PartialOrd, Ord, Default, Debug, Hash)] struct All { a: () }\nstruct Bare { a: () }\n#[derive(Debug)] struct G<T> { t: T }\n";
    for bound in ["Repr", "PartialEq", "Eq", "PartialOrd", "Ord", "Default", "Debug", "Hash"] {
        let call = |value: &str| GenericSources::standard_codes(&format!("{head}fn needs<T: {bound}>(t: T) -> bool {{ true }}\nfn call() -> bool {{ needs({value}) }}\n"));
        assert_eq!(call("All { a: () }"), Vec::<String>::new(), "{bound}");
        assert_eq!(call("(All { a: () }, [All { a: () }; 2])"), Vec::<String>::new(), "{bound} of a tuple and an array, by their parts");
        assert_eq!(call("Bare { a: () }"), ["E0187"], "{bound}");
        assert_eq!(call("(Bare { a: () }, true)"), ["E0187"], "{bound} of a tuple with a part that lacks it");
    }
    let debug = |value: &str| GenericSources::standard_codes(&format!("{head}fn needs<T: Debug>(t: T) -> bool {{ true }}\nfn call() -> bool {{ needs({value}) }}\n"));
    assert_eq!(debug("G { t: 1u8 }"), Vec::<String>::new());
    assert_eq!(debug("G { t: Bare { a: () } }"), ["E0187"], "a derive of a generic type holds for the arguments that have the trait (H.8 rule 6)");
}

/// A bound that names the supertrait gives it: `impl<T: A> B for T` where `trait B: A`.
#[test]
fn a_bound_gives_the_supertrait_it_names() {
    let traits = "trait A { fn a(self) -> bool { true } }\ntrait B: A { fn b(self) -> bool { self.a() } }\n";
    assert_eq!(GenericSources::standard_codes(&format!("{traits}impl<T: A> B for T {{}}\n")), Vec::<String>::new());
    assert_eq!(GenericSources::standard_codes(&format!("{traits}impl<T: Repr> B for T {{}}\n")), ["E0187"]);
}

#[test]
fn a_derive_is_judged_for_each_type_and_not_once_for_a_declaration() {
    // H.8 rule 6: `G<G<Bare>>` has `Debug` when its field `G<Bare>` has it, which `Bare` denies
    let head = "struct Bare { a: u8 }\n#[derive(Debug)]\nstruct G<T> { t: T }\nfn needs<T: Debug>(x: T) -> u8 { 1 }\n";
    for value in ["G { t: Bare { a: 0 } }", "G { t: G { t: Bare { a: 0 } } }", "G { t: [G { t: (G { t: Bare { a: 0 } }, 1u8) }] }"] {
        assert_eq!(GenericSources::standard_codes(&format!("{head}fn top() -> u8 {{ needs({value}) }}")), ["E0187"], "{value}");
    }
    assert_eq!(GenericSources::standard_codes(&format!("{head}fn top() -> u8 {{ needs(G {{ t: G {{ t: 1u8 }} }}) }}")), Vec::<String>::new());
}

#[test]
fn a_derive_over_a_type_that_contains_itself_ends() {
    // §1.3.8: the type is refused where it is written, and judging its derive ends
    for field in ["Option<L<T>>", "[L<T>; 2]", "Option<L<(T, T)>>"] {
        let source = format!("#[derive(Debug)]\nstruct L<T> {{ v: T, next: {field} }}\nfn needs<T: Debug>(x: T) -> u8 {{ 1 }}\nfn top(x: L<u8>) -> u8 {{ needs(x) }}");
        assert!(GenericSources::standard_codes(&source).iter().any(|code| code == "E0186"), "{field}");
    }
}
