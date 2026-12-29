//! Scope: the checker's generic items (part I §3.8): the type
//! parameter as a type, a generic item's parameter list, substitution, and the check of a generic
//! body once at its definition against its bounds (Q1 (c)).



use piperine_language::pom::{DeclarationId, DeclarationKind, Design, LanguageItem, BodyTypeId};
use piperine_language::types::{Capture, GenericBound, ConstTerm, ConstType, GenericSignature, GenericValue, Length, Instantiation, Nominal, Obligation, ParameterDefault, ParameterKind, Substitution, CheckedType, Types};
use piperine_language_fixtures::generic_sources::GenericSources;
use piperine_language_fixtures::pom::PomSource;
use piperine_language_fixtures::checked::CheckedSource;
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_language_fixtures::elaboration_forms::{ElaborationForms, IrReading};

/// The natures every source below places in the open.
const HEAD: &str = GenericSources::HEAD;

/// The declarations of a source, looked up by name.
struct Declarations<'d> {
    design: &'d Design,
}

impl<'d> Declarations<'d> {
    /// The generic parameter named `name` of the design.
    fn parameter(&self, name: &str) -> DeclarationId {
        (0..self.design.declaration_count())
            .map(|i| DeclarationId(i as u32))
            .find(|decl| matches!(self.design.declaration_data(*decl).kind, DeclarationKind::GenericParam(_)) && self.design.declaration_data(*decl).name.as_ref().is_some_and(|n| n.text == name))
            .unwrap_or_else(|| panic!("no generic parameter `{name}`"))
    }
}

impl Declarations<'_> {
    /// The item (a function, a struct or an enum) named `name`.
    fn item(&self, name: &str) -> DeclarationId {
        (0..self.design.declaration_count())
            .map(|i| DeclarationId(i as u32))
            .find(|decl| matches!(self.design.declaration_data(*decl).kind, DeclarationKind::Fn(_) | DeclarationKind::Struct(_) | DeclarationKind::Enum(_)) && self.design.declaration_data(*decl).name.as_ref().is_some_and(|n| n.text == name))
            .unwrap_or_else(|| panic!("no item `{name}`"))
    }
}

#[test]
fn a_type_parameter_prints_its_name() {
    // §3.8: a type parameter is a type of the generic body, named as its author wrote it; `CheckedType` is
    // ordered so an instantiation can key a map
    let design = PomSource::with_core("fn first<T, U>(a: T, b: U) -> T { a }\n");
    let declarations = Declarations { design: &design };
    let (t, u) = (CheckedType::Param(declarations.parameter("T")), CheckedType::Param(declarations.parameter("U")));
    assert_eq!(t.name(&design), "T");
    assert_eq!(CheckedType::array(u.clone(), 2).name(&design), "[U; 2]");
    assert!(t < u, "parameters order by declaration");
    assert!(t.is_value(), "a parameter is a value type in a generic body");
    let key = vec![GenericValue::Type(t), GenericValue::Const(ConstTerm::Value(4))];
    assert!(key < vec![GenericValue::Type(u), GenericValue::Const(ConstTerm::Value(4))]);
}

#[test]
fn an_array_length_may_name_a_const_parameter() {
    // D14: a generic length is legal inside a generic item, prints as the parameter, and is no number
    let design = PomSource::with_core("fn first<T, const N: usize>(a: [T; N]) -> T { a[0] }\n");
    let declarations = Declarations { design: &design };
    let (t, n) = (declarations.parameter("T"), declarations.parameter("N"));
    let generic = CheckedType::Array(Box::new(CheckedType::Param(t)), Length::Generic(ConstTerm::Param(n)));
    assert_eq!(generic.name(&design), "[T; N]");
    assert_eq!(Length::Generic(ConstTerm::Param(n)).fixed(), None);
    assert_eq!(CheckedType::array(CheckedType::F64, 3), CheckedType::Array(Box::new(CheckedType::F64), Length::Fixed(3)));
    assert_eq!(Length::Fixed(3).fixed(), Some(3));
}

#[test]
fn generic_parameter_lists_are_read_with_their_bounds_and_defaults() {
    // §3.8.1 to §3.8.4, §3.8.6: type, nature and const parameters, the bounds of each in order
    // (a library trait, `Repr`, a project trait, `Fn(A) -> R`), and the defaults
    let design = PomSource::with_core(
        "trait Shape { fn area(self) -> f64; }\n\
         fn f<T: PartialEq + Repr, G: Shape, F: Fn(T, T) -> bool, N: Nature, const K: u32, U = bool, const B: bool = true>(a: T) -> T { a }\n",
    );
    let declarations = Declarations { design: &design };
    let signature = GenericSignature::of(&design, declarations.item("f"));
    let list: Vec<(&str, &ParameterKind)> = signature.parameters().iter().map(|p| (p.name.as_str(), &p.kind)).collect();
    assert_eq!(
        list,
        [
            ("T", &ParameterKind::Type),
            ("G", &ParameterKind::Type),
            ("F", &ParameterKind::Type),
            ("N", &ParameterKind::Nature),
            ("K", &ParameterKind::Const(ConstType::Integer("u32".into()))),
            ("U", &ParameterKind::Type),
            ("B", &ParameterKind::Const(ConstType::Bool)),
        ]
    );
    let parameters = signature.parameters();
    // re-pinned: a trait of `std` is a trait bound like any other, with no arm per spelling
    let library = |item| GenericBound::Trait { declaration: design.language_items().declaration(item).expect("a trait of std"), arguments: Vec::new() };
    assert_eq!(parameters[0].bounds, [library(LanguageItem::PartialEq), library(LanguageItem::Repr)]);
    assert!(matches!(parameters[1].bounds.as_slice(), [GenericBound::Trait { .. }]), "{:?}", parameters[1].bounds);
    assert!(matches!(parameters[2].bounds.as_slice(), [GenericBound::Callable { inputs, output: Some(_) }] if inputs.len() == 2), "{:?}", parameters[2].bounds);
    assert_eq!(parameters[3].bounds, [GenericBound::Nature]);
    assert!(matches!(parameters[5].default, Some(ParameterDefault::Type(_))) && matches!(parameters[6].default, Some(ParameterDefault::Const(_))));
    assert_eq!(signature.required(), 5, "the parameters before the first default");
}

#[test]
fn usize_and_u64_are_one_const_type() {
    // `usize` is `UInt<64>` (§1 Resolution), so `const N: usize` and `const N: u64` are one const type, and `isize` is `i64`;
    // a literal may be suffixed `usize` too (A.8).
    let design = PomSource::with_core("fn f<const A: usize, const B: u64, const C: isize, const D: i64>() {}\nconst K: usize = 3usize + 1;\n");
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
    let declarations = Declarations { design: &design };
    let signature = GenericSignature::of(&design, declarations.item("f"));
    let kinds: Vec<&ParameterKind> = signature.parameters().iter().map(|p| &p.kind).collect();
    assert_eq!(kinds[0], kinds[1], "`usize` is `u64`");
    assert_eq!(kinds[2], kinds[3], "`isize` is `i64`");
    assert_ne!(kinds[0], kinds[2]);
    assert_eq!(Types::check_model(&design), Ok(()), "a `usize` suffix is a literal of `UInt<64>`");
}

#[test]
fn a_wrong_number_of_generic_arguments_is_e0187() {
    // §3.8.7: a use writes every parameter without a default and no more than the list has
    let found = GenericSources::model_errors("struct Pair<T, U = T> { a: T, b: U }\nfn too_many(p: Pair<f64, f64, f64>) -> f64 { 1.0 }\nfn too_few(p: Pair) -> f64 { 1.0 }\n");
    assert_eq!(GenericSources::codes_of(&found), ["E0187", "E0187"], "{found:?}");
    assert!(found[0].diagnostic.message.contains("`Pair` takes 1 to 2 generic arguments, found 3"), "{:?}", found[0]);
    assert!(found[1].diagnostic.message.contains("found 0"), "{:?}", found[1]);
    let right = PomSource::with_core(&format!("{HEAD}struct Pair<T, U = T> {{ a: T, b: U }}\nfn ok(p: Pair<f64>) -> f64 {{ 1.0 }}\nfn also(p: Pair<f64, u8>) -> f64 {{ 1.0 }}\n"));
    assert_eq!(Types::check_model(&right), Ok(()), "a default may be left out");
}

#[test]
fn a_parameter_list_that_breaks_the_rules_of_3_8_is_refused() {
    // §3.8.4: a default is never followed by a parameter without one; §3.8.3: a const parameter is an
    // integer or `bool`; §3.8.6: a bound names a trait
    let list = GenericSources::model_errors("struct Late<T = bool, U> { a: U }\nfn use_late(p: Late<f64>) -> f64 { 1.0 }\n");
    assert_eq!(GenericSources::codes_of(&list)[0], "E0187", "{list:?}");
    assert!(list[0].diagnostic.message.contains("`U` has no default but follows `T`"), "{:?}", list[0]);
    let constant = GenericSources::model_errors("struct Scaled<const K: f64> { a: f64 }\nfn use_scaled(p: Scaled<1>) -> f64 { 1.0 }\n");
    assert_eq!(GenericSources::codes_of(&constant)[0], "E0187", "{constant:?}");
    assert!(constant[0].diagnostic.message.contains("neither an integer nor `bool`"), "{:?}", constant[0]);
    let bound = GenericSources::model_errors("struct Plain { a: f64 }\nstruct Bounded<T: Plain> { a: T }\nfn use_bounded(p: Bounded<f64>) -> f64 { 1.0 }\n");
    assert_eq!(GenericSources::codes_of(&bound)[0], "E0161", "{bound:?}");
}

#[test]
fn written_generic_types_lower_with_their_arguments() {
    // §3.8.5 to §3.8.7: a type argument, a const argument, a default filled from an earlier parameter
    // (`U = T`) and a use nested in another are the types the message names; a wrong kind of argument
    // is `E0187`
    let items = "struct Pair<T, U = T> { a: T, b: U }\nenum Maybe<T> { No, Yes(T) }\nstruct Delay<T, const N: usize> { v: T }\n";
    let named = |signature: &str| {
        let found = GenericSources::model_errors(&format!("{items}fn f({signature}) -> f64 {{ p }}\n"));
        assert_eq!(GenericSources::codes_of(&found), ["E0180"], "{signature}: {found:?}");
        found[0].diagnostic.message.clone()
    };
    assert!(named("p: Pair<f64>").contains("Pair<f64, f64>"), "the default U = T is f64");
    assert!(named("p: Pair<u8, bool>").contains("Pair<u8, bool>"));
    assert!(named("p: Maybe<Pair<f64>>").contains("Maybe<Pair<f64, f64>>"), "a use nested in another");
    assert!(named("p: Delay<u8, 4>").contains("Delay<u8, 4>"), "a const argument");
    assert!(named("p: Delay<bool, { 2 + 2 }>").contains("Delay<bool, 4>"), "a constant expression is folded");
    let kinds = GenericSources::model_errors(&format!("{items}fn g(a: Delay<u8, bool>, b: Pair<4, f64>) -> f64 {{ 1.0 }}\n"));
    assert!(GenericSources::codes_of(&kinds).iter().all(|code| code == "E0187"), "{kinds:?}");
    assert!(kinds[0].diagnostic.message.contains("takes a constant here"), "{:?}", kinds[0]);
}

#[test]
fn a_substitution_replaces_parameters_through_every_part_of_a_type() {
    // §3.8.9: a parameter is replaced in an argument, a tuple, an option, a function type and an
    // array length; composing applies the second substitution to what the first gave
    let design = PomSource::with_core("struct Pair<T, U = T> { a: T, b: U }\nfn f<T, U, const N: usize>(x: T) -> T { x }\n");
    let declarations = Declarations { design: &design };
    let (t, u, n) = (declarations.parameter("T"), declarations.parameter("U"), declarations.parameter("N"));
    let pair = declarations.item("Pair");
    let generic = CheckedType::Struct(Nominal { declaration: pair, arguments: vec![GenericValue::Type(CheckedType::Param(t)), GenericValue::Type(CheckedSource::optional_in(&design, CheckedType::Param(u)))] });
    let array = CheckedType::Array(Box::new(generic.clone()), Length::Generic(ConstTerm::Param(n)));
    let mut inner = Substitution::new();
    inner.bind(t, GenericValue::Type(CheckedType::UnsignedInteger(8)));
    inner.bind(n, GenericValue::Const(ConstTerm::Value(4)));
    let once = inner.apply(&array);
    let expected_pair = CheckedType::Struct(Nominal { declaration: pair, arguments: vec![GenericValue::Type(CheckedType::UnsignedInteger(8)), GenericValue::Type(CheckedSource::optional_in(&design, CheckedType::Param(u)))] });
    assert_eq!(once, CheckedType::Array(Box::new(expected_pair), Length::Fixed(4)), "a generic length that becomes a number is fixed");
    let mut outer = Substitution::new();
    outer.bind(u, GenericValue::Type(CheckedType::Bool));
    let both = inner.compose(&outer);
    assert_eq!(both.apply(&array).name(&design), "[struct `Pair<u8, Option<bool>>`; 4]");
    assert_eq!(outer.apply(&CheckedType::Fn(vec![CheckedType::Param(u), CheckedType::Tuple(vec![CheckedType::Param(t)])], Box::new(CheckedType::Param(u)), Capture::Pointer)), CheckedType::Fn(vec![CheckedType::Bool, CheckedType::Tuple(vec![CheckedType::Param(t)])], Box::new(CheckedType::Bool), Capture::Pointer));
    assert!(Substitution::new().is_empty() && !both.is_empty());
    let signature = GenericSignature::of(&design, pair);
    let given = Substitution::of(&signature, &[GenericValue::Type(CheckedType::F64)]);
    assert_eq!(given.get(t), Some(&GenericValue::Type(CheckedType::F64)));
    assert_eq!(given.get(u), None, "a parameter with no argument stays unbound");
}

#[test]
fn a_written_use_is_recorded_as_an_instantiation() {
    // GN-06: `Types::written_instantiation` gives the generic item and its arguments for a type node
    // that writes a use of it, and nothing for any other
    let src = "struct Pair<T, U = T> { a: T, b: U }\nmodule Top() { }\nanalog for Top { let p: Pair<u8>; let q: f64; }";
    let design = PomSource::with_core(src);
    let types = Types::check(&design, "Top").unwrap_or_else(|found| panic!("{:?}", found.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>()));
    let declared: Vec<_> = (0..design.declaration_count()).map(|i| DeclarationId(i as u32)).filter(|d| matches!(design.declaration_data(*d).kind, DeclarationKind::Binding(_)) && !design.is_declared_in_std(*d)).collect();
    assert_eq!(declared.len(), 2, "two bindings");
    let pair = (0..design.declaration_count()).map(|i| DeclarationId(i as u32)).find(|d| matches!(design.declaration_data(*d).kind, DeclarationKind::Struct(_))).expect("Pair");
    let ty = types.local(declared[0]).expect("p has a type");
    assert_eq!(*ty, CheckedType::Struct(Nominal { declaration: pair, arguments: vec![GenericValue::Type(CheckedType::UnsignedInteger(8)), GenericValue::Type(CheckedType::UnsignedInteger(8))] }));
    assert_eq!(types.local(declared[1]), Some(&CheckedType::F64));
    let uses: Vec<Instantiation> = (0..design.type_count()).filter_map(|i| types.written_instantiation(BodyTypeId(i as u32))).collect();
    assert_eq!(uses, [Instantiation { item: pair, arguments: vec![GenericValue::Type(CheckedType::UnsignedInteger(8)), GenericValue::Type(CheckedType::UnsignedInteger(8))] }], "the one use of a generic type, defaults filled");
}

#[test]
fn a_generic_body_is_checked_once_at_its_definition() {
    // Q1 (c), GN-07 AC 1: a generic function nothing calls is typed against its own parameters, each an
    // opaque type, so a body that returns what it is given is clean and one that returns it as another
    // type is refused at the definition, once, naming the parameter
    let clean = PomSource::with_core(&format!("{HEAD}fn id<T>(x: T) -> T {{ x }}\nfn first<T, const N: usize>(a: [T; N]) -> T {{ a[0] }}\nfn pick<T>(c: bool, a: T, b: T) -> T {{ if c {{ a }} else {{ b }} }}\n"));
    assert_eq!(Types::check_model(&clean), Ok(()), "a generic body that fits its signature checks");
    let found = GenericSources::model_errors("fn wrong<T>(x: T) -> f64 { x }\nfn twice<T>(x: T) -> T { let y: bool = x; x }\n");
    assert_eq!(GenericSources::codes_of(&found), ["E0180", "E0180"], "{found:?}");
    assert!(found[0].diagnostic.message.contains("expected `f64`, found `T`"), "{:?}", found[0]);
    // the `where` ranges over the const parameters and is a `bool` (§3 rule 8)
    let guarded = PomSource::with_core(&format!("{HEAD}fn wide<const N: usize>(x: f64) -> f64 where N > 2 {{ x }}\nfn flagged<const B: bool>(x: f64) -> f64 where B {{ x }}\n"));
    assert_eq!(Types::check_model(&guarded), Ok(()), "a const parameter is a const expression of its type");
    let unguarded = GenericSources::model_errors("fn bad<const N: usize>(x: f64) -> f64 where 1.0 { x }\n");
    assert_eq!(GenericSources::codes_of(&unguarded), ["E0180"], "{unguarded:?}");
}

#[test]
fn a_generic_argument_that_does_not_satisfy_its_bound_is_e0187() {
    // §3.8.7: `T: Repr` takes a type with a layout, `T: Ord` a type that derives `Ord`
    let items = "struct Held<T: Repr> { a: T }\nstruct Sorted<T: Ord> { a: T }\n";
    let found = GenericSources::model_errors(&format!("{items}fn f(a: Held<str>, b: Sorted<f64>) -> f64 {{ 1.0 }}\n"));
    assert_eq!(GenericSources::codes_of(&found), ["E0187", "E0187"], "{found:?}");
    assert!(found[0].diagnostic.message.contains("`str` does not satisfy the bound `Repr` of `T` in `Held`"), "{:?}", found[0]);
    assert!(found[1].diagnostic.message.contains("`f64` does not satisfy the bound `Ord` of `T` in `Sorted`"), "{:?}", found[1]);
    let met = PomSource::with_core(&format!("{HEAD}{items}fn g(a: Held<u8>, b: Sorted<u8>, c: Held<(f64, bool)>) -> f64 {{ 1.0 }}\n"));
    assert_eq!(Types::check_model(&met), Ok(()), "a bound that holds");
}

#[test]
fn bounds_give_operators_width_and_codecs() {
    // §3 rule 9, §2: `T: PartialEq` gives `==`, `T: PartialOrd` gives `<`, `T: Repr` gives `T::WIDTH`,
    // `encode` and `decode`, `T: Default` gives `T::default()`, `F: Fn(A) -> R` gives a call; each is
    // checked at the definition with nothing instantiating it
    let design = PomSource::with_core(&format!(
        "{HEAD}fn same<T: PartialEq>(a: T, b: T) -> bool {{ a == b }}\n\
         fn less<T: Ord>(a: T, b: T) -> bool {{ a < b }}\n\
         fn width<T: Repr>(a: T) -> u32 {{ T::WIDTH }}\n\
         fn round<T: Repr>(a: T) -> Option<T> {{ T::decode(a.encode()) }}\n\
         fn made<T: Default>() -> T {{ T::default() }}\n\
         fn twice<F: Fn(f64) -> f64>(f: F, x: f64) -> f64 {{ f(f(x)) }}\n\
         fn both<T: Ord + Repr>(a: T, b: T) -> bool {{ a == b && T::WIDTH > 1 }}\n"
    ));
    assert_eq!(Types::check_model(&design), Ok(()), "every member a bound gives is typed");
}

#[test]
fn a_member_no_bound_gives_is_refused_at_the_definition() {
    // GN-07 AC 2: a method or an operator the bounds do not give is refused at the definition, naming the
    // method, the parameter and the bound that would give it, with nothing instantiating the function
    let found = GenericSources::model_errors(
        "fn no_eq<T>(a: T, b: T) -> bool { a == b }\n\
         fn no_order<T: PartialEq>(a: T, b: T) -> bool { a < b }\n\
         fn no_encode<T: PartialEq>(a: T) -> bool { let l = a.encode(); true }\n\
         fn no_method<T: Repr>(a: T) -> T { a.sqrt() }\n\
         fn no_clone<T: Repr>(a: T) -> T { a.clone() }\n",
    );
    assert_eq!(GenericSources::codes_of(&found), ["E0180", "E0180", "E0161", "E0161", "E0161"], "{found:?}");
    let messages: Vec<&str> = found.iter().map(|d| d.diagnostic.message.as_str()).collect();
    assert!(messages[0].contains("`T` has no `PartialEq`") && messages[0].contains("add `T: PartialEq`"), "{}", messages[0]);
    assert!(messages[1].contains("`T` has no `PartialOrd`"), "{}", messages[1]);
    assert!(messages[2].contains("no method `encode` on `T`") && messages[2].contains("the bounds PartialEq of `T`") && messages[2].contains("comes from `Repr`"), "{}", messages[2]);
    assert!(messages[3].contains("no method `sqrt` on `T`") && messages[3].contains("the bounds Repr of `T`"), "{}", messages[3]);
    assert!(messages[4].contains("every value is copied"), "{}", messages[4]);
    // `T::WIDTH` with no `Repr` bound does not resolve: the POM refuses it before the check
    assert_eq!(PomSource::codes(&PomSource::with_core(&format!("{HEAD}fn no_width<T>(a: T) -> u32 {{ T::WIDTH }}\n"))), ["E0161"]);
}

#[test]
fn a_length_over_const_parameters_fits_until_the_item_is_instantiated() {
    // §3.8.9, Q1 (c): `[f64; N + 1]` built in a body is the declared `[f64; N + 1]` at the definition (the
    // two lengths are compared by value at each instantiation), but `N` is not another parameter `M`
    let clean = PomSource::with_core(&format!(
        "{HEAD}fn widened<const N: usize>(xs: [f64; N]) -> [f64; N + 1] {{\n    let wide = [0.0; N + 1];\n    for k in 0..N {{ wide[k] = xs[k]; }}\n    wide\n}}\n\
         fn dot<const N: usize>(a: [f64; N], b: [f64; N]) -> f64 {{ let sum = 0.0; for k in 0..N {{ sum += a[k] * b[k]; }} sum }}\n\
         fn mean_of<const N: usize>(xs: [f64; N]) -> f64 where N >= 1 {{ let sum = 0.0; for x in xs {{ sum += x; }} sum / N as f64 }}\n"
    ));
    assert_eq!(Types::check_model(&clean), Ok(()), "{:?}", Types::check_model(&clean));
    let found = GenericSources::model_errors("fn mixed<const N: usize, const M: usize>(a: [f64; N]) -> [f64; M] { a }\n");
    assert_eq!(GenericSources::codes_of(&found), ["E0180"], "two different parameters are two lengths: {found:?}");
}

#[test]
fn generic_arguments_are_explicit_or_inferred() {
    // §3.8.5, §3.8.7, §1.4.4: written with `::<..>`, read from an argument (a literal takes the type
    // another argument gives it), from an array's length, from the expected type, or from a default
    let items = "fn id<T>(x: T) -> T { x }\n\
                 fn larger<T: PartialOrd>(a: T, b: T) -> T { if a < b { b } else { a } }\n\
                 fn first<T, const N: usize>(a: [T; N]) -> T { a[0] }\n\
                 fn zeros<const N: usize>() -> [f64; N] { [0.0; N] }\n\
                 fn made<T: Default>() -> T { T::default() }\n\
                 fn pick<T, U = bool>(a: T, b: Option<U>) -> U { b.unwrap_or(false) }\n";
    let body = "let a = id(1.5); let b = id::<u8>(3); let c = larger(3u8, 200); let d = first([1.0, 2.0, 3.0]); \
                let e: [f64; 4] = zeros(); let f = zeros::<2>(); let g: Option<u8> = made(); let h = id(id(true));";
    let found = GenericSources::analog_types(items, body, &["a", "b", "c", "d", "e", "f", "g", "h"]).unwrap_or_else(|errors| panic!("{errors:?}"));
    assert_eq!(found, ["a = f64", "b = u8", "c = u8", "d = f64", "e = [f64; 4]", "f = [f64; 2]", "g = Option<u8>", "h = bool"]);
}

#[test]
fn an_uninferred_generic_argument_is_e0181_naming_the_parameter() {
    // §3.8.7, D6: nothing gives `T`, so the call is refused naming it and the way to write it
    let items = "fn made<T: Default>() -> T { T::default() }\nfn zeros<const N: usize>() -> [f64; N] { [0.0; N] }\n";
    let errors = GenericSources::analog_types(items, "let a = made();", &["a"]).expect_err("T has no argument");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].0, "E0181");
    assert!(errors[0].1.contains("cannot infer the type parameter `T` of `made`") && errors[0].1.contains("made::<..>"), "{}", errors[0].1);
    let constant = GenericSources::analog_types(items, "let a = zeros();", &["a"]).expect_err("N has no argument");
    assert!(constant[0].1.contains("cannot infer the const parameter `N` of `zeros`"), "{constant:?}");
    let many = GenericSources::analog_types(items, "let a = zeros::<1, 2>();", &["a"]).expect_err("too many arguments");
    assert_eq!(many[0].0, "E0187", "{many:?}");
}

#[test]
fn an_argument_that_misses_a_bound_is_e0187() {
    // §3.8.7: an inferred or written argument satisfies every bound of its parameter, else E0187 naming
    // the argument and the bound
    let items = "fn sorted<T: Ord>(a: T, b: T) -> T { if a < b { a } else { b } }\nfn held<T: Repr>(a: T) -> T { a }\n";
    let errors = GenericSources::analog_types(items, "let a = sorted(1.5, 2.5);", &["a"]).expect_err("f64 is not Ord");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].0, "E0187");
    assert!(errors[0].1.contains("`f64` does not satisfy the bound `Ord` of `T` in `sorted`"), "{}", errors[0].1);
    let written = GenericSources::analog_types(items, "let a = held::<str>(\"x\");", &["a"]).expect_err("str has no Repr");
    assert!(written[0].1.contains("`str` does not satisfy the bound `Repr` of `T` in `held`"), "{written:?}");
    let met = GenericSources::analog_types(items, "let a = sorted(1u8, 2); let b = held(true);", &["a", "b"]);
    assert_eq!(met, Ok(vec!["a = u8".to_string(), "b = bool".to_string()]));
}

#[test]
fn each_generic_call_records_its_instantiation() {
    // §3.8.10: `Types::instantiation(call)` is the function and the argument of each parameter, in order,
    // defaults filled in; a call of a plain function has none
    let src = "fn pick<T, U = bool>(a: T, b: Option<U>) -> T { a }\nfn plain(x: f64) -> f64 { x }\nmodule Top() { }\nanalog for Top { let a = pick(1.5, Some(2u8)); let b = pick::<u8, f64>(1, Some(2.0)); let c = plain(1.0); }";
    let design = PomSource::with_core(&format!("{HEAD}{src}"));
    assert!(design.diagnostics().is_empty(), "{:?}", PomSource::codes(&design));
    let types = Types::check(&design, "Top").unwrap_or_else(|found| panic!("{:?}", found.iter().map(|d| (&d.diagnostic.code, &d.diagnostic.message)).collect::<Vec<_>>()));
    let declarations = Declarations { design: &design };
    let pick = declarations.item("pick");
    let calls: Vec<_> = (0..design.expression_count()).map(|i| piperine_language::pom::BodyExpressionId(i as u32)).filter_map(|e| types.instantiation(e).map(|i| (e, i.clone()))).collect();
    assert_eq!(calls.len(), 2, "two calls of the generic function, none of the plain one: {calls:?}");
    assert_eq!(calls[0].1.item, pick);
    assert_eq!(calls[0].1.arguments, [GenericValue::Type(CheckedType::F64), GenericValue::Type(CheckedType::UnsignedInteger(8))]);
    assert_eq!(calls[1].1.arguments, [GenericValue::Type(CheckedType::UnsignedInteger(8)), GenericValue::Type(CheckedType::F64)]);
}

#[test]
fn fn_bounds_take_closures_and_function_names() {
    // §3.8.6, GN-01 AC 2: a closure (capturing or not, its parameters typed by the bound) and a `fn` name
    // pass for `F: Fn(f64) -> f64`; the instantiation records the closure or the function (D9)
    let items = "fn twice<F: Fn(f64) -> f64>(f: F, x: f64) -> f64 { f(f(x)) }\n\
                 fn halve(v: f64) -> f64 { v * 0.5 }\n\
                 fn apply<T, U, F: Fn(T) -> U>(f: F, x: T) -> U { f(x) }\n";
    let src = format!("{items}\nmodule Top() {{ }}\nanalog for Top {{ let k = 3.0; let a = twice(|v| v * 2.0, 1.0); let b = twice(|v| v + k, 1.0); let c = twice(halve, 4.0); let d = apply(|n: u8| n > 1, 3u8); }}");
    let design = PomSource::with_core(&format!("{HEAD}{src}"));
    assert!(design.diagnostics().is_empty(), "{:?}", PomSource::codes(&design));
    let types = Types::check(&design, "Top").unwrap_or_else(|found| panic!("{:?}", found.iter().map(|d| (&d.diagnostic.code, &d.diagnostic.message)).collect::<Vec<_>>()));
    let declarations = Declarations { design: &design };
    assert_eq!(types.local(GenericSources::binding(&design, "a")), Some(&CheckedType::F64));
    assert_eq!(types.local(GenericSources::binding(&design, "d")), Some(&CheckedType::Bool), "U is found from the closure's result");
    let calls: Vec<_> = (0..design.expression_count()).filter_map(|i| types.instantiation(piperine_language::pom::BodyExpressionId(i as u32)).cloned()).collect();
    assert_eq!(calls.len(), 4, "{calls:?}");
    assert!(matches!(calls[0].arguments[0], GenericValue::Closure(_)), "a plain closure: {:?}", calls[0].arguments);
    assert!(matches!(calls[1].arguments[0], GenericValue::Closure(_)), "a capturing closure: {:?}", calls[1].arguments);
    assert_eq!(calls[2].arguments, [GenericValue::Function(declarations.item("halve"))], "a function name");
    assert_eq!(calls[3].arguments[..2], [GenericValue::Type(CheckedType::UnsignedInteger(8)), GenericValue::Type(CheckedType::Bool)]);
    // an argument whose signature is not the bound's is refused
    let errors = GenericSources::analog_types(items, "let a = twice(|v: bool| v, 1.0);", &["a"]).expect_err("a closure over bool is no Fn(f64) -> f64");
    assert!(errors.iter().any(|(code, _)| code == "E0187" || code == "E0180"), "{errors:?}");
}

#[test]
fn a_call_through_an_fn_bound_is_positional_only() {
    // §3.2.16: the arguments of `f(x)` through `F: Fn(f64) -> f64` are positional; a named one is E0140. Re-pinned by T172:
    // a function value binds by the one binder, whose `E0140` for a callee with no parameter names says it is positional
    let found = GenericSources::model_errors("fn twice<F: Fn(f64) -> f64>(f: F, x: f64) -> f64 { f(v: x) }\n");
    assert_eq!(GenericSources::codes_of(&found), ["E0140"], "{found:?}");
    assert_eq!(found[0].diagnostic.message, "`f` is a function value, which has no parameter names: its arguments are positional (§3.2.4)");
}

#[test]
fn array_lengths_and_where_are_deferred_to_the_instantiation() {
    // Q1 (c), §3.8.9: the definition holds `[f64; N + 1]` and `[f64; N + 1]` to be one length (the same expression token for token, §1.2.3) and records the `where` and the
    // expression; a call substitutes the lengths it infers, so a table of three and a table of four are a type error there
    let items = "fn widened<const N: usize>(xs: [f64; N]) -> [f64; N + 1] { let wide = [0.0; N + 1]; wide }\n\
                 fn mean_of<const N: usize>(xs: [f64; N]) -> f64 where N >= 1 { 1.0 }\n\
                 fn dot<const N: usize>(a: [f64; N], b: [f64; N]) -> f64 { 1.0 }\n";
    let src = format!("{HEAD}{items}\nmodule Top() {{ }}\nanalog for Top {{ let a = widened([1.0, 2.0]); let m = mean_of([1.0]); let d = dot([1.0, 2.0], [3.0, 4.0]); }}");
    let design = PomSource::with_core(&src);
    assert!(design.diagnostics().is_empty(), "{:?}", PomSource::codes(&design));
    let types = Types::check(&design, "Top").unwrap_or_else(|found| panic!("{:?}", found.iter().map(|d| (&d.diagnostic.code, &d.diagnostic.message)).collect::<Vec<_>>()));
    let declarations = Declarations { design: &design };
    assert_eq!(types.local(GenericSources::binding(&design, "a")), Some(&CheckedType::array(CheckedType::F64, 3)), "N = 2 from the argument folds N + 1");
    let widened = types.obligations(declarations.item("widened"));
    assert!(widened.iter().any(|o| matches!(o, Obligation::Constant { .. })), "{widened:?}");
    assert!(!widened.iter().any(|o| matches!(o, Obligation::SameLength { .. })), "the length of `wide` is the declared one token for token (§1.2.3): nothing is owed: {widened:?}");
    let mean = types.obligations(declarations.item("mean_of"));
    assert!(matches!(mean, [Obligation::Where { .. }]), "the `where` is deferred: {mean:?}");
    assert!(types.obligations(declarations.item("dot")).is_empty(), "the same parameter is the same length: nothing is owed");
    let found = GenericSources::analog_types(items, "let d = dot([1.0, 2.0, 3.0], [1.0, 2.0, 3.0, 4.0]);", &["d"]).expect_err("three and four");
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "E0180");
    assert!(found[0].1.contains("expected `[f64; 3]`, found `[f64; 4]`"), "{}", found[0].1);
}

#[test]
fn generic_structs_and_enums_type_check_per_instance() {
    // §3.8, §1.3: a constructor finds its arguments from its fields or the expected type, a field read and a
    // pattern see the field types substituted, a derive holds for the arguments that implement it, and a
    // generic body builds and reads values of its own parameters
    let items = "struct Pair<T> { a: T, b: T }\nenum Maybe<T> { No, Yes(T) }\n#[derive(PartialEq)] struct Wrap<T> { v: T }\n\
                 fn swap<T>(p: Pair<T>) -> Pair<T> { Pair { a: p.b, b: p.a } }\n\
                 fn first_or<T>(m: Maybe<T>, d: T) -> T { match m { Maybe::Yes(v) => v, Maybe::No => d } }\n";
    let body = "let p = Pair { a: 1.0, b: 2.0 }; let x = p.a; let q = swap(p); let m = Maybe::Yes(3u8); let n: Maybe<bool> = Maybe::No; let r = first_or(m, 0); \
                let e = Wrap { v: 1.0 } == Wrap { v: 2.0 }; let w = Wrap { v: Maybe::Yes(true) };";
    let found = GenericSources::analog_types(items, body, &["p", "x", "q", "m", "n", "r", "e", "w"]).unwrap_or_else(|errors| panic!("{errors:?}"));
    assert_eq!(found, ["p = struct `Pair<f64>`", "x = f64", "q = struct `Pair<f64>`", "m = Maybe<u8>", "n = Maybe<bool>", "r = u8", "e = bool", "w = struct `Wrap<Maybe<bool>>`"]);
    // a field of the wrong type for the argument the others gave, and a name nothing gives
    let wrong = GenericSources::analog_types(items, "let p = Pair { a: 1.0, b: true };", &["p"]).expect_err("T is f64 and b is bool");
    assert_eq!(wrong[0].0, "E0180", "{wrong:?}");
    let open = GenericSources::analog_types(items, "let n = Maybe::No;", &["n"]).expect_err("nothing gives T");
    assert_eq!(open[0].0, "E0181", "{open:?}");
    // an instance compares only if its arguments do: `f64` has `PartialEq`, a derive over `Maybe` (which derives nothing) does not
    let unordered = GenericSources::analog_types(items, "let e = Wrap { v: Maybe::Yes(true) } == Wrap { v: Maybe::Yes(false) };", &["e"]).expect_err("Maybe has no PartialEq");
    assert_eq!(unordered[0].0, "E0180", "{unordered:?}");
}

#[test]
fn a_generic_repr_type_over_an_argument_without_repr_is_refused_where_a_repr_is_needed() {
    // §2 rule 3, H.8 rule 6: `#[derive(Repr)]` on a generic type holds for the arguments that have a `Repr`. Re-pinned by T188:
    // `Option<str>` is written in `std`, and `Option` is an ordinary generic enum, so `Cell<str>` is a legal type to write and
    // the missing `Repr` is judged where a `Repr` is needed: a carrier holding it is `E0112`, not `E0110` at every written use.
    let items = "#[derive(PartialEq, Repr)] struct Cell<T> { v: T }\n";
    let found = GenericSources::model_errors(&format!("{items}module Top() {{ signal s: Bit<Cell<str>>; }}\n"));
    assert_eq!(GenericSources::codes_of(&found), ["E0112"], "{found:?}");
    assert!(found[0].diagnostic.message.contains("has no `Repr`"), "{:?}", found[0]);
    let design = PomSource::with_core(&format!("{HEAD}{items}fn g(c: Cell<u8>) -> f64 {{ 1.0 }}\nfn h(c: Cell<(f64, bool)>) -> f64 {{ 1.0 }}\nfn k(c: Cell<str>) -> f64 {{ 1.0 }}\n"));
    assert_eq!(Types::check_model(&design), Ok(()), "u8 and a tuple of a float and a bool have layouts; a function may take a `Cell<str>`");
}

/// The forms of generics phases C, D and E that stay refused by name.
struct RefusedForms;

impl RefusedForms {
    /// Whether the check of `src` holds `P0001` with a message that contains `form`.
    fn refuses(src: &str, form: &str) -> bool {
        CheckedSource::standard_findings(src).iter().any(|(code, message)| code == "P0001" && message.contains(form))
    }
}

#[test]
fn a_form_a_later_phase_delivers_stays_p0001_by_name() {
    // GN-29 AC 2: a form that a later phase delivers stays `P0001` naming the form, never run by another rule: a template
    // value and a placement through one (phase D, GN-21 to GN-23); the generic module and generation (a body and a `digital`
    // block) left this list when generics T71, T77 and T80 typed and lowered them
    let generic_module = "module Hold<T: Repr>(in d: Bit<T>) {}\nmodule Top() { signal d: Bit<u8> = 0; let h = Hold::<u8>(d); }\n";
    assert!(!RefusedForms::refuses(generic_module, "generic module"), "{:?}", CheckedSource::standard_findings(generic_module));
    let generation = "module Top() { signal o: Electrical; for k in 0..2 { let r = 1; } }\n";
    assert!(!RefusedForms::refuses(generation, "generation"), "{:?}", CheckedSource::standard_findings(generation));
    let template = "module Cell(a: Electrical) {}\nmodule Top() { signal a: Electrical; let c = Cell { }; }\n";
    // a template is a value from generics T84 on (GN-21): it is no longer refused
    assert!(!RefusedForms::refuses(template, "module template"), "{:?}", CheckedSource::standard_findings(template));
    let through = "module Cell(a: Electrical) {}\nmodule Top(cell: Cell) { signal a: Electrical; let p = cell(a); }\n";
    // a placement through a value input of module type is refused by the input's type alone: the phase-C message
    // "placement through a template value or a function" is gone (finding 35), and no cascade follows the refusal. Re-pinned by
    // T475: the input is in the port list of a module with no result, so the refusal is `E0324` (§8.1.4), not `P0001`
    let found = CheckedSource::standard_findings(through);
    assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0324"], "{found:?}");
    // a template parameter (`C: Fn(..)`, GN-23): a module whose ports differ from `P` is `E0360` (T88), and one left to inference is `E0181`
    let bound = "module Cell(a: Electrical) {}\nmodule Inner<C: Fn(f64)>() {}\nmodule Top() { let i = Inner::<Cell>(); }\n";
    assert!(CheckedSource::standard_findings(bound).iter().all(|(code, _)| code == "E0360"), "{:?}", CheckedSource::standard_findings(bound));
    assert_eq!(CheckedSource::standard_findings(bound).len(), 1, "{:?}", CheckedSource::standard_findings(bound));
    let open = "module Inner<C: Fn(f64)>() {}\nmodule Top() { let i = Inner(); }\n";
    assert!(CheckedSource::standard_findings(open).iter().all(|(code, _)| code == "E0181"), "{:?}", CheckedSource::standard_findings(open));
    assert_eq!(CheckedSource::standard_findings(open).len(), 1, "{:?}", CheckedSource::standard_findings(open));
}

#[test]
fn multiplicity_and_dtemp_bound_in_a_param_block_are_e0320_like_any_unknown_param() {
    // GN-25 AC 3 (phase D): `m` and `dtemp` are ordinary names, so binding one the module does not declare is `E0320`,
    // `no param`, as for any unknown param
    let src = "module Resistor(a: Electrical, b: Electrical) { r: f64 = 1k; }\nmodule Top() { signal a: Electrical; let r1 = Resistor(a, gnd) { r: 1k, m: 4.0 }; }\n";
    let found = CheckedSource::standard_findings(src);
    assert!(found.iter().any(|(code, message)| code == "E0320" && message == "no param `m` in `Resistor`"), "{found:?}");
}

#[test]
fn an_unreached_method_of_a_generic_impl_is_checked_at_its_definition() {
    // S3 / GN-07 (Q1 (c)): the whole-model check seeds a method of a generic `impl` as it seeds a generic function, so an
    // error in one nothing reaches is reported where it is written
    let src = "struct Pair<T> { a: T, b: T }\nimpl<T> Pair<T> { fn wrong(self) -> bool { 1.0 } }\n";
    let codes = GenericSources::standard_codes(src);
    assert!(!codes.is_empty() && codes.iter().all(|code| code != "P0001"), "{codes:?}");
    assert!(GenericSources::standard_codes("struct Pair<T> { a: T, b: T }\nimpl<T> Pair<T> { fn first(self) -> T { self.a } }\n").is_empty());
}

#[test]
fn a_call_of_an_extern_intrinsic_types_over_the_logic_of_std() {
    // replaces `a_call_of_a_generic_extern_intrinsic_types_through_the_generic_path` (explicit-unknowns T45): `logic` and
    // `matches_bits` are `extern "intrinsic"` over `Logic<N>` (§22.1.4); a call finds `N` from the expected type, from a
    // literal pattern or from the subject, never as "generic function is not supported yet", and a subject that is no
    // `Logic` is a mismatch
    let typed = |src: &str| GenericSources::standard_found(src);
    let messages = |src: &str| typed(src).iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())).collect::<Vec<_>>();
    let clean = "module Top() { signal a: Bit<Logic<4>> = logic(\"1x01\"); }\nfn matches(x: Logic<2>) -> bool { matches_bits(x, \"1x\") }\nfn inferred() -> bool { let x = logic(\"10\"); matches_bits(x, \"1x\") }\n";
    assert_eq!(messages(clean), []);
    let unread = messages("fn nothing(p: str) -> bool { let x = logic(p); true }\n");
    assert!(unread.iter().all(|(_, message)| !message.contains("generic function")), "{unread:?}");
    let mismatch = messages("fn bad(x: u8) -> bool { matches_bits(x, \"1\") }\n");
    assert!(mismatch.iter().any(|(code, message)| code == "E0180" && message.contains("Logic")), "a subject that is no `Logic` is a mismatch: {mismatch:?}");
}

/// A source whose calls of the standard library's `cast` and `same` are looked up by what the checker recorded.
struct StdCalls;

impl StdCalls {
    /// The name of the function each call of `src` resolves to when it is a function of the project or the standard library.
    fn function_names(src: &str) -> Vec<String> {
        let design = Design::builder().source("top.msl", src).build();
        assert!(design.diagnostics().is_empty(), "{:?}", PomSource::codes(&design));
        let types = Types::check(&design, "Top").unwrap_or_else(|found| panic!("{:?}", found.iter().map(|d| d.diagnostic.message.clone()).collect::<Vec<_>>()));
        (0..design.expression_count())
            .filter_map(|index| match types.callee(piperine_language::pom::BodyExpressionId(index as u32)) {
                Some(piperine_language::types::Callee::Function(function)) => design.declaration_data(function).name.as_ref().map(|name| name.text.clone()),
                _ => None,
            })
            .collect()
    }
}

#[test]
fn no_intrinsic_stands_for_cast_or_same() {
    // GN-27 AC 1, GN-01 AC 1 (T55): `cast` and `same` are ordinary generic functions of `std/values.msl`, so the checker
    // records a `Callee::Function` of each call, never an intrinsic callee (the enum has no variant for either)
    let names = StdCalls::function_names("module Top() { }\nanalog for Top { let a = same(3_u8, 4_u8); let b = cast::<u8, i8>(3_u8); }\n");
    assert!(names.iter().any(|name| name == "same") && names.iter().any(|name| name == "cast"), "{names:?}");
}

#[test]
fn a_length_over_const_generics_folds_at_an_instantiation() {
    // SM-06 (§1.2.3): `c: [f64; N * (N + 1) / 2]` at `N = 3` is `[f64; 6]`; six values fit it
    let module = "module Tri<const N: usize>(p: Electrical, n: Electrical) { c: [f64; N * (N + 1) / 2]; }\n";
    let placed = format!("{module}module Top() {{ signal a: Electrical; let t = Tri::<3>(a, gnd) {{ c: [1.0, 2.0, 3.0, 4.0, 5.0, 6.0] }}; }}\n");
    let found = GenericSources::standard_found(&placed);
    assert_eq!(GenericSources::codes_of(&found), Vec::<String>::new(), "six values fit a length of six: {found:?}");
}

#[test]
fn sm06_ac2_placement_ac_1_gives_five_values_report() {
    // SM-06 AC 2: the module of AC 1 placed at `N = 3` with five values is `E0180` naming the declared length 6 and the given 5
    let module = "module Tri<const N: usize>(p: Electrical, n: Electrical) { c: [f64; N * (N + 1) / 2]; }\n";
    let placed = format!("{module}module Top() {{ signal a: Electrical; let t = Tri::<3>(a, gnd) {{ c: [1.0, 2.0, 3.0, 4.0, 5.0] }}; }}\n");
    let found = GenericSources::standard_found(&placed);
    assert_eq!(GenericSources::codes_of(&found), ["E0180"], "{found:?}");
    let message = &found[0].diagnostic.message;
    assert!(message.contains("[f64; 6]") && message.contains("[f64; 5]"), "both lengths are named: {message}");
}

#[test]
fn sm06_ac3_while_length_read_inside_generic_definition_hold() {
    // SM-06 AC 3: inside a generic definition `N + 1` and `N + 1` are one length; `1 + N` is another, though equal at every N
    let same = GenericSources::model_errors("fn same<const N: usize>(a: [f64; N + 1]) -> [f64; N + 1] { a }\nfn broken<const N: usize>(a: [f64; N + 1]) -> [f64; 1 + N] { a }\n");
    assert_eq!(GenericSources::codes_of(&same), ["E0180"], "only the reordered length is another type: {same:?}");
    let message = &same[0].diagnostic.message;
    assert!(message.contains("N + 1") && message.contains("1 + N"), "both lengths are named: {message}");
}

#[test]
fn two_lengths_with_a_cast_in_the_same_tokens_are_one_type() {
    // §1.2.3: `N as usize + 1` written twice is the same expression token for token, the type `u8` named at two sites alike
    let source = "fn f<const N: u8>(a: [f64; N as usize + 1]) -> [f64; N as usize + 1] { a }\n";
    assert_eq!(GenericSources::standard_codes(source), Vec::<String>::new());
}

#[test]
fn two_lengths_with_a_path_of_two_segments_in_the_same_tokens_are_one_type() {
    // `k::K` resolves to one const, whatever its segment count
    let source = "mod k { pub const K: usize = 2; }\nfn f<const N: usize>(a: [f64; N + k::K]) -> [f64; N + k::K] { a }\n";
    assert_eq!(GenericSources::standard_codes(source), Vec::<String>::new());
}

#[test]
fn a_cast_to_another_type_is_another_length() {
    // the key reads the type, so `as usize` and `as u32` are two lengths; `usize` is `UInt<64>` (§1.1.3, NAME-02), so
    // `as usize` and `as u64` cast to one type and are one length
    let source = "fn f<const N: u8>(a: [f64; N as usize + 1]) -> [f64; N as u32 + 1] { a }\n";
    assert_eq!(GenericSources::standard_codes(source), ["E0180"]);
    let same = "fn f<const N: u8>(a: [f64; N as usize + 1]) -> [f64; N as u64 + 1] { a }\n";
    assert_eq!(GenericSources::standard_codes(same), Vec::<String>::new());
}

#[test]
fn a_bare_param_and_the_same_param_plus_zero_are_two_lengths_of_the_definition() {
    // §1.2.3 narrowed: two lengths of the definition being checked are one type only token for token; `N` is one token
    let source = "fn f<const N: usize>(a: [f64; N]) -> [f64; N + 0] { a }\n";
    assert_eq!(GenericSources::standard_codes(source), ["E0180"]);
}

#[test]
fn a_callee_length_not_yet_substituted_is_compared_by_value_at_the_instantiation() {
    // §1.2.3 narrowed: the callee's `N + 1` is not a length of `g`, so `f::<M>(y)` with `y: [f64; 1 + M]` is judged at the
    // instantiation, where `M + 1` and `1 + M` are equal
    let source = "fn f<const N: usize>(x: [f64; N + 1]) -> f64 { x[0] }\nfn g<const M: usize>(y: [f64; 1 + M]) -> f64 { f::<M>(y) }\n";
    assert_eq!(GenericSources::standard_codes(source), Vec::<String>::new());
}

#[test]
fn written_generic_arguments_on_an_item_with_no_generics_are_e0187_for_every_call_kind() {
    // §3.8.5, §3.8.7: one rule for a `std` method, a sequence method, a project method, a bound method and a `fn`
    let project = "struct G { g: f64 }\nimpl G { fn twice(self, x: f64) -> f64 { 2.0 * x * self.g } }\n";
    let bound = "trait Plain { fn plain(self, x: f64) -> f64; }\nstruct H { h: f64 }\nimpl Plain for H { fn plain(self, x: f64) -> f64 { x * self.h } }\n";
    let cases = [
        ("std method", "fn f(x: f64) -> f64 { x.abs::<3>() }\n".to_string()),
        ("sequence method", "fn f(a: [f64; 2]) -> f64 { a.iter().sum::<u8>() }\n".to_string()),
        ("project method", format!("{project}fn f(g: G) -> f64 {{ g.twice::<2>(1.0) }}\n")),
        ("bound method", format!("{bound}fn f<T: Plain>(t: T) -> f64 {{ t.plain::<2>(1.0) }}\n")),
        ("function", "fn twice(x: f64) -> f64 { 2.0 * x }\nfn f(x: f64) -> f64 { twice::<2>(x) }\n".to_string()),
    ];
    for (kind, source) in cases {
        let found = GenericSources::model_errors(&source);
        assert_eq!(GenericSources::codes_of(&found), ["E0187"], "{kind}: {found:?}");
    }
}

#[test]
fn lengths_over_the_params_of_an_impl_are_one_type_only_token_for_token() {
    // §1.2.3: the params of the item being checked include the `impl`'s
    let head = "struct S<const N: usize> { a: [f64; N] }\n";
    let signature = format!("{head}impl<const N: usize> S<N> {{ fn f(self, x: [f64; N + 1]) -> [f64; 1 + N] {{ x }} }}\n");
    assert_eq!(GenericSources::codes_of(&GenericSources::model_errors(&signature)), ["E0180"]);
    let local = format!("{head}impl<const N: usize> S<N> {{ fn f(self, x: [f64; N + 1]) -> f64 {{ let y: [f64; 1 + N] = x; y[0] }} }}\n");
    assert_eq!(GenericSources::codes_of(&GenericSources::model_errors(&local)), ["E0180"]);
    let same = format!("{head}impl<const N: usize> S<N> {{ fn f(self, x: [f64; N + 1]) -> [f64; N + 1] {{ x }} }}\n");
    assert_eq!(GenericSources::standard_codes(&same), Vec::<String>::new());
}

#[test]
fn name03_ac4_generic_parameter_list_repeats_name_report_e0162() {
    // a generic parameter list that repeats a name is `E0162` at the second: a function, an `impl` and a struct, a type
    // parameter beside a const one included
    for items in ["fn f<T, T>(x: T) -> T { x }\n", "fn f<N: Repr, const N: usize>() -> u8 { 1 }\n", "struct S<T, T> { a: f64 }\n", "struct W<T> { a: T }\nimpl<T, T> W<T> { fn f(self) -> f64 { 1.0 } }\n"] {
        assert_eq!(GenericSources::standard_codes(items), ["E0162"], "{items}");
    }
    assert_eq!(GenericSources::standard_codes("fn f<T, U>(x: T, y: U) -> T { x }\n"), Vec::<String>::new());
}

#[test]
fn call02_ac2_infer_generic_const_arguments_arguments_param_block() {
    // CALL-02 AC 2, §1.4.4 (D-5): generic and const arguments come from everything the use gives, so a written argument
    // beats the literal: `W::<16>::mk(192)` types `192` as `Int<16>` and the call as `W<16>`, not `W<32>` (`E0210`)
    let items = "pub struct W<const N: usize>(Int<N>);\nimpl<const N: usize> W<N> { fn mk(b: Int<N>) -> W<N> { W(b) } }\n\
                 fn wide<const N: usize>(b: Int<N>) -> Int<N> { b }\n";
    let body = "let a = W::<16>::mk(192); let b = wide::<16>(192); let c: W<8> = W::mk(5); let d = wide(7i16);";
    let found = GenericSources::analog_types(items, body, &["a", "b", "c", "d"]).unwrap_or_else(|errors| panic!("{errors:?}"));
    assert_eq!(found, ["a = struct `W<16>`", "b = i16", "c = struct `W<8>`", "d = i16"]);
}

/// Every row of the `Generics` family runs or is refused by the code of its rule, and the family is gone
/// from the refusal table. A discriminant written as an expression, a method of a generic `impl`, `Option::default()` and
/// `Default::default()` with the payload given by the position, and a placement of a generic module run, read by value; a
/// method through a bound no `impl` gives is `E0187`, an operator on two `Option`s is `E0180`, `#[repr(i8)]` is `E0904`,
/// `Self` outside an `impl` or a trait is `E0161`, and a value that is no module at a parameter bounded by `Fn(..)` is `E0187`.
#[test]
fn ref08_ac1_row_generics_family_reached_run_form_default() {
    let items = "#[repr(u4)]\nenum E { A = 1 << 2, B }\nstruct W<T> { v: T }\nimpl<T> W<T> { fn get(self) -> T { self.v } }\nfn none_default() -> f64 { let o: Option<f64> = Option::default(); let d: Option<f64> = Default::default(); if o.is_none() && d.is_none() { 1.0 } else { 0.0 } }";
    let values = IrReading::param_values(&ElaborationForms::with_params(items, "b: f64 = (E::B as u8) as f64; g: f64 = (W { v: 2.5 }).get(); n: f64 = none_default();"));
    assert_eq!(values, ["5.0", "2.5", "1.0"], "the discriminant `1 << 2` and the next, a generic impl's method, and both defaults of an `Option`");
    let placed = "pub module Res(p: Electrical, n: Electrical) { r: f64 = 2.0; }\nanalog for Res { i(p, n) +> v(p, n) / r; }\nmodule Wrap<C: Fn(Electrical, Electrical)>(p: Electrical, n: Electrical) { cell: C; let c1 = cell(p, n); }\nmodule Top() { signal a: Electrical; let w = Wrap(a, gnd) { cell: Res {} }; }";
    let ir = SourceElaboration::ir(placed, "Top");
    assert!(ir.instance_at("Top.w.c1").is_some(), "the generic module places its template");
    let refused = [
        ("trait Tr { fn m(self) -> f64; }\nstruct S { v: f64 }\nfn c<T: Tr>(x: T) -> f64 { x.m() }\nmodule Top() { p: f64 = c(S { v: 1.0 }); }", "E0187", "`S` does not satisfy the bound `Tr` of `T` in `c`"),
        ("fn f() -> bool { Some(1.0) + Some(2.0) == Some(3.0) }\nmodule Top() { p: bool = f(); }", "E0180", "`Option<f64>` has no `Add`"),
        ("#[repr(i8)]\nenum E { A, B }\nmodule Top() { p: u8 = E::B as u8; }", "E0904", "`#[repr(..)]` takes `uN`"),
        ("fn f(x: f64) -> Self { x }\nmodule Top() { p: f64 = f(1.0); }", "E0161", "cannot find `Self`"),
        ("fn ap<F: Fn(f64) -> f64>(f: F, x: f64) -> f64 { f(x) }\nmodule Top() { p: f64 = ap(2.0, 3.0); }", "E0187", "`f64` does not satisfy the bound `Fn` of `F` in `ap`"),
        ("fn ap<F: Fn(u8) -> u8>(f: F) -> u8 { f(1) }\nfn no(x: bool) -> bool { x }\nmodule Top() { p: u8 = ap(no); }", "E0187", "does not satisfy the bound `Fn(u8) -> u8` of `F`"),
        ("fn ap<F: Fn(u8) -> u8>(f: F) -> u8 { f(1) }\nfn no(x: u8) -> bool { x == 1 }\nmodule Top() { p: u8 = ap(no); }", "E0187", "does not satisfy the bound `Fn(u8) -> u8` of `F`"),
        ("#[repr(u4)]\nenum E { A = 1.5, B }\nmodule Top() { p: u8 = E::B as u8; }", "E0180", "expected `a constant integer discriminant`"),
        ("module Top() { p: f64 = { let x: f64 = Default::default(); x }; }", "E0187", "`f64` does not implement `Default`"),
    ];
    for (src, code, words) in refused {
        // the resolver and the check each read the source: one finding, whichever of them reports it
        let mut found = CheckedSource::standard_findings(src);
        found.dedup();
        assert!(found.len() == 1 && found[0].0 == code && found[0].1.contains(words), "{src}\nwanted one {code} saying {words:?}, found {found:?}");
    }
}

#[test]
fn an_expected_type_never_beats_an_argument_that_has_its_own() {
    // §1.4.4, §3.8.7: the type a position expects helps an argument that is open; one that has its type and misses it is the mismatch,
    // once, at that argument, and no function is blamed for a bound the expected type wrote
    let held = "held: [u8; 3], x0: u16, up: fn(u16, u8) -> u16, small: fn(u8, u8) -> u8, flag: fn(bool, u8) -> bool";
    let body = |written: &str| format!("fn result<T, F: Fn(u8) -> T>(g: F) -> T {{ g(1) }}\nfn f({held}, of: fn(u8) -> u16) {{ {written} }}\nmodule Top() {{ }}");
    // nothing calls `f`, so the whole model is checked
    let found_in = |written: &str| CheckedSource::messages(&GenericSources::standard_found(&body(written)));
    let refused = [
        ("let given: bool = held.iter().fold(x0, up);", "E0180", "expected `bool`, found `u16`"),
        ("let given: bool = held.iter().fold(x0, |sum, x| sum + x as u16);", "E0180", "expected `bool`, found `u16`"),
        ("let given: bool = held.iter().fold(x0, flag);", "E0180", "expected `bool`, found `u16`"),
        // a literal takes the `u16`, the function has its `u8`
        ("let given: u16 = held.iter().fold(0, small);", "E0180", "expected `fn(u16, u8) -> u16`, found `fn(u8, u8) -> u8`"),
        ("let given: bool = result(of);", "E0180", "expected `fn(u8) -> bool`, found `fn(u8) -> u16`"),
        // the other argument gives the `u16` too, so the function is at fault, and once
        ("let given: u16 = held.iter().fold(x0, flag);", "E0187", "`fn(bool, u8) -> bool` does not satisfy the bound"),
        ("let given = held.iter().fold(x0, flag);", "E0187", "`fn(bool, u8) -> bool` does not satisfy the bound"),
    ];
    for (written, code, words) in refused {
        let found = found_in(written);
        assert!(found.len() == 1 && found[0].0 == code && found[0].1.contains(words), "{written}\nwanted one {code} saying {words:?}, found {found:?}");
    }
    for written in ["let given: u16 = held.iter().fold(x0, up);", "let given: u16 = held.iter().fold(0, up);", "let given: u8 = held.iter().fold(0, small);", "let given: u16 = result(of);"] {
        assert_eq!(found_in(written), [], "{written}");
    }
}

impl Declarations<'_> {
    /// The `let` binding named `name`.
    fn binding(&self, name: &str) -> DeclarationId {
        (0..self.design.declaration_count())
            .map(|i| DeclarationId(i as u32))
            .find(|decl| matches!(self.design.declaration_data(*decl).kind, DeclarationKind::Binding(_)) && self.design.declaration_data(*decl).name.as_ref().is_some_and(|n| n.text == name))
            .unwrap_or_else(|| panic!("no binding `{name}`"))
    }
}

#[test]
fn eval02_ac2_checker_needs_array_length_const_argument_call() {
    // EVAL-02 AC 2: a length and a const argument the folder cannot read off the expression (a call of a function with a
    // `let` and an `if`) are typed, then evaluated by the one evaluator, the functions they call checked first; the value is
    // kept in the type the checker builds (`Types`), never in the POM.
    let items = "fn four() -> usize { let n: usize = 2; if n > 1 { n * 2 } else { 1 } }\n\
                 fn width<const N: usize>() -> usize { N }\n\
                 fn use_it() -> f64 { let a: [f64; four()] = [1.0, 2.0, 3.0, 4.0]; a[3] + (width::<{ four() + 1 }>() as f64) }";
    let src = ElaborationForms::with_params(items, "q: f64 = use_it();");
    let design = SourceElaboration::design(&src);
    assert!(design.diagnostics().is_empty(), "{:?}", SourceElaboration::codes(design.diagnostics()));
    let types = Types::check(&design, "Top").unwrap_or_else(|found| panic!("{:?}", found.iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())).collect::<Vec<_>>()));
    let declarations = Declarations { design: &design };
    assert_eq!(types.local(declarations.binding("a")), Some(&CheckedType::array(CheckedType::F64, 4)), "the length `four()` is 4 in the type");
    // the const argument `{ four() + 1 }` is 5: `use_it()` gives 4.0 + 5
    let ir = SourceElaboration::ir(&src, "Top");
    assert_eq!(IrReading::default_of(&ir, "q"), piperine_ir::TypeConstant::Real(piperine_ir::IrReal::new(9.0)), "{}", ir.print_structural());

    // the length is part of the type: an array of two elements is not an array of `four()`
    let wrong = ElaborationForms::with_params("fn four() -> usize { let n: usize = 2; n * 2 }\nfn short() -> f64 { let a: [f64; four()] = [1.0, 2.0]; a[0] }", "q: f64 = short();");
    let found = Types::check(&SourceElaboration::design(&wrong), "Top").expect_err("a length mismatch");
    assert!(SourceElaboration::codes(&found).contains(&"E0180".to_string()), "{:?}", SourceElaboration::codes(&found));
}

/// A source whose `Top` reads `p` from the generic item the const argument `argument` is given to.
struct ConstArgumentSource;

impl ConstArgumentSource {
    /// The source of a `Top` whose param `p` is `value`, with the constants and generic items every position uses.
    fn with(value: &str) -> String {
        format!(
            "const K: usize = 4;\nconst L: usize = K + 1;\nmod sizes {{ pub const M: usize = 6; pub mod deeper {{ pub const D: usize = 7; }} }}\nuse sizes::M as ALIASED;\nstruct Buf<const N: usize> {{ cells: [u8; N] }}\n\
             fn width<const N: usize>() -> usize {{ N }}\nfn size(b: Buf<K>) -> usize {{ b.cells.len() }}\n\
             module Top() {{ p: usize = {value}; }}"
        )
    }
}

#[test]
fn eval04_ac3_path_resolves_const_item_const_generic_argument() {
    // EVAL-04 AC 3 (§3.8.5): a path that resolves to a `const` item is a const generic argument, a lone name or a longer path,
    // in a call, in a type and next to a literal; it is read through the one evaluator, so a `const` that reads another is.
    for (value, wanted) in [
        ("width::<K>()", "4"),
        ("width::<L>()", "5"),
        ("size(Buf::<K> { cells: [0; 4] })", "4"),
        ("width::<{ K * 2 }>()", "8"),
        ("width::<self::K>()", "4"),
        ("width::<sizes::M>()", "6"),
        ("width::<sizes::deeper::D>()", "7"),
        ("width::<ALIASED>()", "6"),
        ("width::<crate::sizes::M>()", "6"),
    ] {
        let source = ConstArgumentSource::with(value);
        let design = SourceElaboration::design(&source);
        assert!(design.diagnostics().is_empty(), "{value}: {:?}", design.diagnostics().iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())).collect::<Vec<_>>());
        let ir = piperine_language::elaboration::Elaborator::new(&design).run("Top").unwrap_or_else(|found| panic!("{value}: {:?}", found.iter().map(|d| d.diagnostic.message.clone()).collect::<Vec<_>>()));
        assert_eq!(ir.instance_at("Top").expect("the top instance").params().first().expect("the param p").to_string(), wanted, "{value}");
    }
}

#[test]
fn a_const_expression_of_a_result_type_folds_at_the_call() {
    // §3.8.3, §3.8.5: the result `S<{ N + N }>` of a call with `N = 16` is `S<32>`, so it binds to a `let` of that type, and the
    // body's `Int<{ N + N }>` is `Int<32>` in the instance: 30000 + 30000 = 60000, which `Int<16>` does not hold
    let items = "struct S<const N: usize> { raw: Int<N> }\n\
                 fn d<const N: usize>(a: S<N>) -> S<{ N + N }> { let w = a.raw as Int<{ N + N }>; S { raw: w + w } }\n\
                 fn twice() -> i64 { let c: S<32> = d(S::<16> { raw: 30000i16 }); c.raw as i64 }\n";
    let ir = SourceElaboration::ir(&format!("{items}module Top() {{ p: i64 = twice(); }}"), "Top");
    let top = ir.instance_at("Top").expect("the top instance");
    assert_eq!(top.params().first().expect("the param p").to_string(), "60000");
}

/// The function of the review whose lengths differ by the label of one argument alone.
const LABELLED: &str = "fn area(a: Option<usize>, b: Option<usize>) -> usize { a.unwrap_or(1) * 10 + b.unwrap_or(2) }\n\
                        fn both<const N: usize>(p: [f64; {area(a: Some(N))}], q: [f64; {area(b: Some(N))}]) -> usize { p.len() * 1000 + q.len() }\n";

#[test]
fn two_lengths_that_differ_by_a_name_are_two_lengths_of_the_definition() {
    // §1.2.3: the type a constant is read through, the label of an argument and the type a call names are tokens of the expression
    for source in [
        "fn copy<T: Repr, U: Repr>(p: [f64; {T::WIDTH * 2}]) -> [f64; {U::WIDTH * 2}] { p }\n".to_string(),
        format!("{LABELLED}fn swap<const N: usize>(p: [f64; {{area(a: Some(N))}}]) -> [f64; {{area(b: Some(N))}}] {{ p }}\n"),
        "fn bits<T: Repr>() -> usize { T::WIDTH as usize }\nfn turn<T: Repr, U: Repr>(p: [f64; {bits::<T>()}]) -> [f64; {bits::<U>()}] { p }\n".to_string(),
    ] {
        assert_eq!(GenericSources::standard_codes(&source), ["E0180"], "{source}");
    }
}

#[test]
fn a_length_of_any_form_in_the_same_tokens_is_one_type() {
    // §1.2.3: the comments and the spaces are no tokens; the names a block binds are its own
    for source in [
        "fn f<const N: usize>(p: [f64; {if N > 2 { N } else { 2 }}]) -> [f64; {if N>2 {N} else /* two */ {2}}] { p }\n".to_string(),
        "fn f<const N: usize>(p: [f64; {let m = N + 1; m * 2}]) -> [f64; {let m = N + 1; m * 2}] { p }\n".to_string(),
        format!("{LABELLED}fn same<const N: usize>(p: [f64; {{area(a: Some(N))}}]) -> [f64; {{area(a: Some(N))}}] {{ p }}\n"),
        "fn bits<T: Repr>() -> usize { T::WIDTH as usize }\nfn keep<T: Repr>(p: [f64; {bits::<T>()}]) -> [f64; {bits::<T>()}] { p }\n".to_string(),
    ] {
        assert_eq!(GenericSources::standard_codes(&source), Vec::<String>::new(), "{source}");
    }
}

#[test]
fn each_of_two_lengths_that_differ_by_a_name_is_folded_for_itself() {
    // `area(a: Some(3))` is 32 and `area(b: Some(3))` 13; `u8` has 8 levels and `u16` 16
    let refused = |items: &str, call: &str| match SourceElaboration::run(&format!("{items}module Top() {{ w: usize = {call}; }}\n"), "Top") {
        Ok(_) => panic!("{call} is accepted"),
        Err(found) => SourceElaboration::codes(&found),
    };
    assert!(refused(LABELLED, "both::<3>([0.0; 32], [0.0; 32])").contains(&"E0180".to_string()));
    let two = "fn two<T: Repr, U: Repr>(p: [u8; {T::WIDTH + 1}], q: [u8; {U::WIDTH + 1}]) -> usize { p.len() * 1000 + q.len() }\n";
    assert!(refused(two, "two::<u8, u16>([0u8; 9], [0u8; 9])").contains(&"E0180".to_string()));
    for (items, call, value) in [(LABELLED, "both::<3>([0.0; 32], [0.0; 13])", "32013"), (two, "two::<u8, u16>([0u8; 9], [0u8; 17])", "9017")] {
        let ir = SourceElaboration::ir(&format!("{items}module Top() {{ w: usize = {call}; }}\n"), "Top");
        assert_eq!(ir.instance_at("Top").expect("the top instance").params().first().expect("the param w").to_string(), value, "{call}");
    }
}

#[test]
fn a_length_that_reads_a_value_of_the_body_is_refused_where_it_is_written() {
    // §1.2.3: a length is over literals, constants and const generics; `x` is none, whatever stands beside it, so the definition is
    // refused whether or not it is ever instantiated, with the code of an array length that is no const expression (Appendix B.2.1 row 1)
    for length in ["x + N", "if x > 2 { N } else { 2 }"] {
        let source = format!("fn f<const N: usize>(x: usize) -> usize {{ let a = [1.0; {{{length}}}]; a.len() }}\n");
        assert_eq!(GenericSources::standard_codes(&source), ["E0188"], "{length}");
    }
}

#[test]
fn a_length_over_a_let_that_reads_a_value_of_the_run_is_refused() {
    // Appendix B.2.1, row 1: `m` reads the carrier `b`, by its name alone and inside an expression; a `let` of params is no such value
    let module = |value: &str, length: &str| format!("module D() {{ k: usize = 3; signal b: Bit<usize> = 2; let m = {value}; let a = [1.0; {length}]; }}\n");
    for length in ["m", "m + k"] {
        let found = GenericSources::standard_found(&module("b + 1", length));
        assert_eq!(GenericSources::codes_of(&found), ["E0188"], "{length}: {found:?}");
        assert!(found[0].diagnostic.message.contains("it reads `b` through `m`"), "{length}: {}", found[0].diagnostic.message);
        assert_eq!(GenericSources::standard_codes(&module("k + 1", length)), Vec::<String>::new(), "{length}");
    }
    // two elements where three are wanted, the length a `let` of a constant alone
    let top = "fn first(x: [f64; 3]) -> f64 { x[0] }\nmodule Top() { let m = 2; let y = first([1.0; m]); }\n";
    let found = SourceElaboration::run(top, "Top").expect_err("two elements for three");
    assert!(SourceElaboration::codes(&found).contains(&"E0180".to_string()), "{found:?}");
}

#[test]
fn a_length_over_an_item_of_an_instance_is_a_constant_or_says_why_not() {
    // §8.2.8, Appendix B.2.1 rows 1 and 8: a param and a `let` of `g` have the values its placement gives, in a length and in the value of
    // a param; two instances that give each other their param have none, and a `let` that reads a carrier is none
    let child = "module G() { pub n: usize = 3; signal b: Bit<usize> = 2; pub let m = n + 1; pub let read = b + 1; }\n";
    let codes = |body: &str| match SourceElaboration::run(&format!("{child}module Top() {{ signal o: Electrical; {body} }}\nanalog for Top {{ v(o, gnd) +> a.len() as f64; }}\n"), "Top") {
        Ok(_) => Vec::new(),
        Err(found) => SourceElaboration::codes(&found),
    };
    for body in ["let g = G(); let a = [1.0; {g.n + 1}];", "let g = G { n: 4 }(); let m = g.m; let a = [1.0; m];", "let h = G { n: g.m }(); let g = G(); let a = [1.0; {h.n}];"] {
        assert_eq!(codes(body), Vec::<String>::new(), "{body}");
    }
    let cycle = codes("let g = G { n: h.n }(); let h = G { n: g.n }(); let a = [1.0; {g.n}];");
    assert!(cycle.contains(&"E0332".to_string()), "{cycle:?}");
    let of_the_run = codes("let g = G(); let a = [1.0; {g.read}];");
    assert!(of_the_run.contains(&"E0188".to_string()), "{of_the_run:?}");
}

#[test]
fn a_fault_of_a_declaration_nothing_uses_is_reported() {
    // §3.8.3, §3.8.4: the generic list of a type keeps its rules used or not; §3.9.5, §3.9.7: a `const` is evaluated at elaboration,
    // read or not, so one that panics is `E0104` and one that depends on itself `E0188`, once for its chain
    for (items, code) in [
        ("struct P<const N: f64> { }", "E0187"),
        ("struct P<T = u8, U> { a: T, b: U }", "E0187"),
        ("enum P<T = u8, U> { A(T), B(U) }", "E0187"),
        ("const Z: u8 = 0;\nconst N: u8 = 1u8 / Z;", "E0104"),
        ("const XS: [u8; 2] = [1, 2];\nconst BAD: u8 = XS[2];", "E0104"),
        ("const A: usize = B + 1;\nconst B: usize = A + 1;", "E0188"),
    ] {
        let found = GenericSources::standard_found(&format!("{items}\nmodule Top() {{ }}"));
        assert_eq!(GenericSources::codes_of(&found), [code], "{items}: {found:?}");
        // the check of a top that reaches none of them says the same: the fault is the design's
        let reached = GenericSources::reached_found(&format!("{items}\nmodule Top() {{ }}"), "Top");
        assert_eq!(GenericSources::codes_of(&reached), [code], "{items}: {reached:?}");
    }
    let sound = "struct P<T, U = u8> { a: T, b: U }\nconst XS: [u8; 2] = [1, 2];\nconst LAST: u8 = XS[1];\nmodule Top() { }";
    assert_eq!(GenericSources::codes_of(&GenericSources::standard_found(sound)), Vec::<String>::new());
}

#[test]
fn a_trait_function_by_path_needs_the_bound_the_dot_needs() {
    // §3.7.8, §3 rule 9: `Tick::tick(a)` on a value of a type parameter is `a.tick()`: only a bound gives it, `E0161` without one,
    // even where some `impl` takes every type; with the bound, or a bound that requires the trait, both forms check
    let items = "trait Tick { fn tick(self) -> u8; }\ntrait Clocked: Tick {}\nimpl Tick for u8 { fn tick(self) -> u8 { self } }\n";
    for call in ["Tick::tick(a)", "a.tick()"] {
        for bounds in [": Tick", ": Clocked"] {
            let found = GenericSources::standard_found(&format!("{items}fn reads<T{bounds}>(a: T) -> u8 {{ {call} }}\n"));
            assert!(found.is_empty(), "{call} with {bounds}: {found:?}");
        }
        let found = GenericSources::standard_found(&format!("{items}fn reads<T>(a: T) -> u8 {{ {call} }}\n"));
        assert_eq!(GenericSources::codes_of(&found), ["E0161"], "{call}: {found:?}");
        let unrelated = GenericSources::standard_found(&format!("{items}fn reads<T: Zero>(a: T) -> u8 {{ {call} }}\n"));
        assert_eq!(GenericSources::codes_of(&unrelated), ["E0161"], "{call}: {unrelated:?}");
    }
    let blanket = "trait Sized { fn size(self) -> u8; }\nimpl<T> Sized for T { fn size(self) -> u8 { 1 } }\n";
    let found = GenericSources::standard_found(&format!("{blanket}fn reads<T>(a: T) -> u8 {{ Sized::size(a) }}\n"));
    assert_eq!(GenericSources::codes_of(&found), ["E0161"], "{found:?}");
    assert!(found[0].diagnostic.message.contains("add `T: Sized`"), "{}", found[0].diagnostic.message);
}

#[test]
fn a_method_no_bound_gives_says_so_once() {
    // §3 rule 9: the message names the parameter and what its bounds are, with one reason
    let found = GenericSources::model_errors("fn f<T>(x: T) -> f64 { x.nothing() }\nmodule Top() { }");
    assert_eq!(GenericSources::codes_of(&found), ["E0161"], "{found:?}");
    assert_eq!(found[0].diagnostic.message, "no method `nothing` on `T`: `T` has no bound that gives it (§3 rule 9)");
}

#[test]
fn an_array_or_a_tuple_with_a_part_without_repr_has_none() {
    // §2 rules 1 and 3: the layout is the parts', so a part without one is refused as a struct without `Repr` is: `E0161` by the
    // dot, `E0187` at a bound and by the trait's path; the layout is the built-in one, so a written `impl` beside it is `E0187`
    let items = "struct N { a: u2 }\nfn levels<T: Repr>(x: T) -> usize { x.encode().len() }";
    for (body, code) in [
        ("[N { a: 1 }].encode()[0]", "E0161"),
        ("(1u2, N { a: 1 }).encode()[0]", "E0161"),
        ("levels([N { a: 1 }]) == 1", "E0187"),
        ("levels((1u2, [N { a: 1 }])) == 1", "E0187"),
        ("{ let back: Option<[N; 1]> = Repr::decode([true, false]); back.is_some() }", "E0187"),
    ] {
        let found = GenericSources::standard_found(&format!("{items}\nfn f() -> bool {{ {body} }}\nmodule Top() {{ }}"));
        assert_eq!(GenericSources::codes_of(&found), [code], "{body}: {found:?}");
    }
    let written = "impl Repr for [u8; 2] {\n    const WIDTH: u32 = 1;\n    fn encode(self) -> [bool; 1] { [true] }\n    fn decode(levels: [bool; 1]) -> Option<[u8; 2]> { None }\n}\nmodule Top() { }";
    let found = GenericSources::standard_found(written);
    assert!(GenericSources::codes_of(&found).contains(&"E0187".to_string()), "{found:?}");
}

/// The items of the calls by a path: a generic `impl` whose functions have parameters of their own.
const PATHS: &str = "struct G<T> { v: T }\nstruct P<T, U> { a: T, b: U }\n\
                     impl<T> G<T> {\n    fn with<U, F: Fn(T) -> U>(self, f: F) -> U { f(self.v) }\n    fn both<U>(self, o: U) -> P<T, U> { P { a: self.v, b: o } }\n\
                     \x20   fn make<U>(a: T, b: U) -> P<T, U> { P { a: a, b: b } }\n    fn applied<U, F: Fn(T) -> U>(a: T, f: F) -> U { f(a) }\n}\n";

#[test]
fn a_generic_method_called_by_the_path_of_its_type_is_the_call_by_the_dot() {
    // §3.7.8 and §3.8.5: the receiver gives the parameters of the `impl`, the other arguments or the turbofish the method's own
    for (value, wanted) in [
        ("Option::map(Some(3u8), |x| x + 1).unwrap_or(0)", "4"),
        ("Option::<u8>::map(Some(3u8), |x| x + 1).unwrap_or(0)", "4"),
        ("G::with(G { v: 1u8 }, |x| x + 1)", "2"),
        ("G::both(G { v: 1u16 }, 2u8).b", "2"),
        ("G::both::<u8>(G { v: 1u16 }, 2).b", "2"),
        ("G::<u16>::both::<u8>(G { v: 1u16 }, 2).b", "2"),
    ] {
        let values = IrReading::param_values(&ElaborationForms::with_params(PATHS, &format!("x: u8 = {value};")));
        assert_eq!(values, [wanted], "{value}");
    }
    for value in ["G::both(1u8, 2u8).b", "G::<u8>::both(G { v: 1u16 }, 2u8).b"] {
        let found = SourceElaboration::run(&ElaborationForms::with_params(PATHS, &format!("x: u8 = {value};")), "Top").expect_err(value);
        assert_eq!(SourceElaboration::codes(&found), ["E0180"], "{value}: {found:?}");
    }
}

#[test]
fn a_generic_function_with_no_receiver_finds_the_parameters_of_its_impl_and_its_own() {
    // §3.8.5: the arguments, the expected type and what the path writes on each segment give both lists
    for (value, wanted) in [
        ("G::make(1u16, 2u8).b", "2"),
        ("G::<u16>::make(1, 2u8).b", "2"),
        ("G::<u16>::make::<u8>(1, 2).b", "2"),
        ("{ let p: P<u16, u8> = G::make(1, 2); p.b }", "2"),
        ("G::applied(3u16, |x| (x + 1) as u8)", "4"),
    ] {
        let constant = IrReading::param_values(&ElaborationForms::with_params(PATHS, &format!("x: u8 = {value};")));
        assert_eq!(constant, [wanted], "{value}");
    }
    // and lowered, one function for each pair of arguments
    let printed = SourceElaboration::ir(&ElaborationForms::reacting(PATHS, "let n = 5u8; q <- G::make(n, n).b + G::make(1u16, n).b;"), "Top").print_structural();
    assert_eq!(printed.lines().filter(|line| line.starts_with("fn ") && line.contains("make")).count(), 2, "{printed}");
}

#[test]
fn the_arguments_of_a_bundle_are_judged_at_the_port_and_the_signal_that_write_them() {
    // §3.8.7: a wrong number of arguments and an argument of the wrong kind are `E0187`, whether or not a field has an initial value
    for initial in ["", " = 1"] {
        for written in ["P", "P<2, 3>", "P<u8>", "[P<u8>; 2]"] {
            for module in [format!("module Top() {{ signal p: {written}; }}"), format!("module Top(p: {written}) {{ }}")] {
                let found = CheckedSource::standard_outcome(&format!("struct P<const N: usize> {{ in a: Bit<u8>{initial} }}\n{module}\n"));
                assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0187"], "{module}: {found:?}");
            }
        }
    }
    let typed = CheckedSource::standard_outcome("struct P<T: Repr> { in a: Bit<T> }\nmodule Top() { n: usize = 2; signal p: P<n>; }\n");
    assert!(matches!(typed.as_slice(), [(code, message)] if code == "E0187" && message.contains("`T` takes a type here, found the constant `n`")), "{typed:?}");
}
