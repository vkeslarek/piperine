//! Scope: struct, enum, tuple, array and `Option` values lowered by `piperine_language::elaboration` (docs/spec Part I §1.2 to §1.6, §2). Each test
//! elaborates a design of `Top` and reads the type arena and the expressions of the IR it gives.
//! Run-time values are proven from source in `piperine-parity`'s `source_values`.


use piperine_ir::{Expression, ModelTypeKind, ValueType};
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_language_fixtures::elaboration_forms::{ElaborationForms, IrReading};

#[test]
fn every_reached_struct_and_enum_is_one_arena_type() {
    // CV-20 AC 4, CV-22, §2 rule 5: each struct and enum the design reaches is one entry of the IR's
    // type arena, named as the source names it, with its fields or its variants, their
    // discriminants, the width of the tag and the traits it derives; a unit enum is an IR enum, not
    // its tag, so a value of it is a variant of its entry and a `match` over it tests the variant.
    let items = "#[derive(Repr, PartialEq)]\npub enum Mode { Off, SoftStart, Regulate, Hiccup }\n\
                 #[derive(PartialEq, PartialOrd)]\nstruct Pair { x: f64, n: u8 }\n\
                 #[derive(Repr)]\nenum Never { A, B }\n\
                 fn active() -> Mode { Mode::Regulate }\n\
                 fn pair_x(p: Pair) -> f64 { 1.0 }\n\
                 fn is_hiccup(m: Mode) -> bool { match m { Mode::Hiccup => true, _ => false } }";
    let ir = SourceElaboration::ir(&ElaborationForms::reaching(items, &["active()", "is_hiccup(Mode::Off)", "{ let f = pair_x; 0.0 }"]), "Top");

    // exactly the types the design reaches: `Never` is declared and never reached
    let names: Vec<&str> = ir.types().iter().map(|t| t.name.as_str()).collect();
    assert!(names.contains(&"Mode") && names.contains(&"Pair") && !names.contains(&"Never"), "{names:?}");
    assert_eq!(names.iter().filter(|n| **n == "Mode").count(), 1, "one entry per declaration: {names:?}");

    let (mode, data) = IrReading::arena_entry(&ir, "Mode");
    let ModelTypeKind::Enum { tag_levels, variants } = &data.kind else { panic!("Mode is an enum") };
    assert_eq!(*tag_levels, 2, "four variants: ceil(log2 4) levels (§2 rule 5)");
    assert_eq!(variants.iter().map(|v| (v.name.as_str(), v.discriminant)).collect::<Vec<_>>(), [("Off", 0), ("SoftStart", 1), ("Regulate", 2), ("Hiccup", 3)]);
    assert!(data.derives.repr && data.derives.partial_eq && data.derives.clone && data.derives.copy, "{:?}", data.derives);

    let (_, pair) = IrReading::arena_entry(&ir, "Pair");
    let ModelTypeKind::Struct { fields, .. } = &pair.kind else { panic!("Pair is a struct") };
    assert_eq!(fields.clone(), [("x".to_string(), ValueType::F64), ("n".to_string(), ValueType::UnsignedInteger(8))]);
    assert!(pair.derives.partial_eq && pair.derives.partial_ord && !pair.derives.repr, "{:?}", pair.derives);

    // a value of the enum is the variant of its entry (`Mode::Regulate` is variant 2), and the
    // function's result and parameter have the enum type
    let active = ir.functions().find(|f| f.name() == "active").expect("active");
    assert_eq!(*active.return_type(), ValueType::Enum(piperine_ir::IrTypeId(mode as u32)));
    assert!(ir.expressions().any(|e| matches!(e, Expression::VariantOf { variant: 2, fields, .. } if fields.is_empty())), "Mode::Regulate is VariantOf");
    // a `match` arm over a known enum tests its variant
    assert!(ir.expressions().any(|e| matches!(e, Expression::IsVariant { variant: 3, .. })), "`Mode::Hiccup =>` is IsVariant of variant 3");
    // no unit enum is lowered as its integer tag
    let is_hiccup = ir.functions().find(|f| f.name() == "is_hiccup").expect("is_hiccup");
    assert_eq!(is_hiccup.params()[0].value_type, ValueType::Enum(piperine_ir::IrTypeId(mode as u32)));
}

#[test]
fn struct_fields_are_evaluated_in_written_order() {
    // §1.3.11: the fields of a struct expression run in the order they are written. Written in
    // declaration order, or as plain reads, the parts stand where they are used; written out of order
    // with a part that is more than a read, each is bound to a local in written order first.
    let items = "struct P { x: f64, y: u8 }\nfn half(a: f64) -> f64 { a / 2.0 }\nfn one() -> u8 { 1 }\n\
                 fn ordered() -> P { P { x: half(1.0), y: one() } }\nfn shuffled() -> P { P { y: one(), x: half(1.0) } }";
    let ir = SourceElaboration::ir(&ElaborationForms::reaching(items, &["ordered()", "shuffled()"]), "Top");
    let text = ir.print_structural();
    let function = |name: &str| {
        let start = text.find(&format!("fn {name}(")).unwrap_or_else(|| panic!("no fn {name}"));
        let rest = &text[start..];
        rest[..rest[1..].find("\nfn ").map_or(rest.len(), |at| at + 1)].to_string()
    };
    assert!(!function("ordered").contains("field$"), "{}", function("ordered"));
    let shuffled = function("shuffled");
    let (first, second) = (shuffled.find("let field$").expect("a local per field"), shuffled.rfind("let field$").expect("a second"));
    assert!(first < second && shuffled[first..].find("one()").is_some_and(|at| at < shuffled[first..].find("half(").unwrap_or(usize::MAX)), "`y` runs before `x`: {shuffled}");
}

#[test]
fn aggregates_fold_in_const_contexts() {
    // CV-36 AC 1 (§1.2.4, §1.2.5, §1.3, H.5 to H.8): tuples, arrays, structs and `Option`s evaluate in a `const`, a
    // `const fn`, a param default, a `where` and a generation range with the value they have at run time, and
    // the stdlib's `poly_q`, `den_q` and `conjugate_closed` fold; a composite that is a param's default
    // becomes a `Constant::Aggregate` of the IR. Each expected value is the same expression evaluated by Rust.
    #[derive(Clone, Copy, PartialEq)]
    struct Pair {
        a: f64,
        count: u8,
    }
    let array = [1.0f64, 2.0, 3.0];
    let pair = Pair { a: 0.5, count: 4 };
    let tuple = (1.5f64, 2u8);
    let total = |xs: [f64; 3]| {
        let mut s = 0.0;
        for k in 0..3 {
            s += xs[k];
        }
        s
    };
    let doubled = |xs: [f64; 3]| {
        let mut r = xs;
        for k in 0..3 {
            r[k] = xs[k] * 2.0;
        }
        r
    };
    let items = "#[derive(PartialEq)]\nstruct Pair { a: f64, n: u8 }\n\
                 const A: [f64; 3] = [1.0, 2.0, 3.0];\n\
                 const P: Pair = Pair { a: 0.5, n: 4 };\n\
                 const T: (f64, u8) = (1.5, 2);\n\
                 fn total(xs: [f64; 3]) -> f64 { let s = 0.0; for k in 0..3 { s += xs[k]; } s }\n\
                 fn doubled(xs: [f64; 3]) -> [f64; 3] { let r = xs; for k in 0..3 { r[k] = xs[k] * 2.0; } r }\n\
                 fn head(xs: [f64; 3]) -> Option<f64> { xs.first() }\n\
                 fn pick(p: Pair) -> u8 { match p { Pair { n: 4, .. } => 40, Pair { n, .. } => n } }\n\
                 fn swap(t: (f64, u8)) -> (u8, f64) { let (x, y) = t; (y, x) }";
    let params = "picked: f64 = A[1] + P.a + T.0; summed: f64 = total(A); both: f64 = doubled(A)[2]; counted: f64 = (P.n + T.1) as f64; \
                  swapped: f64 = swap(T).0 as f64; matched: f64 = pick(P) as f64; iterated: f64 = A.iter().map(|x| x * 2.0).fold(0.0, |acc, x| acc + x); \
                  first: f64 = head(A).unwrap_or(9.0); equal: bool = P == P && A != doubled(A); ranged: bool = (1..4).contains(3); \
                  sliced: f64 = A[1..3][0]; checked: f64 = 1.0 where A[0] < A[2] && P.n == 4;";
    let values = IrReading::param_values(&ElaborationForms::with_params(items, params));
    let real = |v: f64| format!("{:?}", v);
    assert_eq!(
        values,
        [
            real(array[1] + pair.a + tuple.0),
            real(total(array)),
            real(doubled(array)[2]),
            real(f64::from(pair.count + tuple.1)),
            real(f64::from(tuple.1)),
            real(40.0),
            real(array.iter().map(|x| x * 2.0).fold(0.0, |acc, x| acc + x)),
            real(*array.first().unwrap_or(&9.0)),
            (pair == pair && array != doubled(array)).to_string(),
            (1..4).contains(&3).to_string(),
            real(array[1..3][0]),
            "1.0".to_string(),
        ]
    );
}

#[test]
fn an_index_out_of_range_in_a_const_is_e0104() {
    // CV-13 AC 3, C58 (§1 rule 11, §1.5.25): an index past the end of an array in a const context is an
    // elaboration error, `E0104`, at the expression; so is a range index whose end is past the array's.
    for (items, at) in [
        ("const A: [f64; 3] = [1.0, 2.0, 3.0];\nconst BAD: f64 = A[5];", "A[5]"),
        ("const A: [f64; 3] = [1.0, 2.0, 3.0];\nfn element(i: usize) -> f64 { A[i] }\nconst BAD: f64 = element(3);", "A[i]"),
        ("const A: [f64; 3] = [1.0, 2.0, 3.0];\nconst BAD: f64 = A[1..4][0];", "A[1..4]"),
    ] {
        let src = ElaborationForms::with_params(items, "x: f64 = BAD;");
        let err = SourceElaboration::run(&src, "Top").expect_err("the index is out of range");
        assert_eq!(SourceElaboration::codes(&err), ["E0104"], "{items}");
        let span = err[0].diagnostic.span();
        assert!(src[span.start..span.end].contains(at), "the error names the expression {at}: {:?}", &src[span.start..span.end]);
    }
}

#[test]
fn the_standard_library_polynomial_helpers_fold() {
    // CV-36 AC 1, C96 (§22.2): `conjugate_closed`, `poly_q` and `den_q` of `std/analog.msl`, their bodies as
    // written there (tuples in arrays, `let (a, b) = ..`, `(1..=n + 1).rev()`, `iter().all(..)`, element
    // assignment) at a fixed length, fold in `const` items to the values Rust gives for the same algorithm.
    // The length stays fixed here because a function generic over `const N` is the `generics` feature's.
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/std/analog.msl")).expect("the stdlib's analog.msl");
    let function = |name: &str| -> String {
        let start = text.find(&format!("fn {name}")).unwrap_or_else(|| panic!("no fn {name} in analog.msl"));
        let end = start + text[start..].find("\n}\n").expect("the end of the function") + 3;
        [("<const N: usize>", ""), ("<const D: usize>", ""), ("N + 1", "3"), ("0..N", "0..2"), ("0..=N", "0..=2"), ("0..D", "0..2"), ("; N]", "; 2]"), ("; D]", "; 2]")].iter().fold(text[start..end].to_string(), |body, (from, to)| body.replace(from, to))
    };
    let items = format!(
        "{}\n{}\n{}\n\
         const ROOTS: [(f64, f64); 2] = [(0.5, 0.0), (0.25, 0.5)];\n\
         const C: [f64; 3] = poly_q(ROOTS);\n\
         const D: [f64; 2] = den_q(ROOTS);\n\
         const CLOSED: bool = conjugate_closed([(1.0, 1.0), (1.0, -1.0)]);\n\
         const OPEN: bool = conjugate_closed([(1.0, 1.0), (2.0, -1.0)]);",
        function("conjugate_closed"),
        function("poly_q"),
        function("den_q")
    );
    let values = IrReading::param_values(&ElaborationForms::with_params(&items, "c1: f64 = C[1]; c2: f64 = C[2]; d0: f64 = D[0]; d1: f64 = D[1]; ok: bool = CLOSED; no: bool = OPEN;"));
    // the same product of `1 - rho * q` over the roots, in Rust
    let roots = [(0.5f64, 0.0f64), (0.25, 0.5)];
    let mut c = [(0.0f64, 0.0f64); 3];
    c[0] = (1.0, 0.0);
    for n in 0..2 {
        let (a, b) = roots[n];
        for k in (1..=n + 1).rev() {
            let (pr, pi) = c[k - 1];
            c[k] = (c[k].0 - (a * pr - b * pi), c[k].1 - (a * pi + b * pr));
        }
    }
    let real = |v: f64| format!("{v:?}");
    assert_eq!(values, [real(c[1].0), real(c[2].0), real(c[1].0), real(c[2].0), "true".to_string(), "false".to_string()]);
}

#[test]
fn a_folded_composite_becomes_an_aggregate_constant() {
    // CV-36 (§1.5.25): a composite that is a param's default is a `Constant::Aggregate` of the IR's arena: its
    // type, and one `Constant` per part, nested through further aggregates.
    use piperine_ir::{TypeConstant, IrReal};
    let items = "struct Pair { a: f64, n: u8 }\nconst A: [f64; 3] = [1.0, 2.0, 3.0];\nconst P: Pair = Pair { a: 0.5, n: 4 };\n\
                 fn doubled(xs: [f64; 3]) -> [f64; 3] { let r = xs; for k in 0..3 { r[k] = xs[k] * 2.0; } r }";
    let ir = SourceElaboration::ir(&ElaborationForms::with_params(items, "table: [f64; 3] = doubled(A); p: Pair = P; t: (f64, bool) = (1.5, true); n: ((f64, f64), [bool; 2]) = ((0.5, 1.5), [true, false]);"), "Top");
    let params: Vec<TypeConstant> = ir.instance_at("Top").expect("the top instance").params().iter().copied().collect();
    let parts = |value: &TypeConstant| match value {
        TypeConstant::Aggregate(id) => ir.aggregate(*id).parts.clone(),
        other => panic!("a composite default is an aggregate, found {other:?}"),
    };
    let real = |v: f64| TypeConstant::Real(IrReal::new(v));
    assert_eq!(parts(&params[0]), [real(2.0), real(4.0), real(6.0)]);
    assert_eq!(parts(&params[1]), [real(0.5), TypeConstant::Integer(4)]);
    assert_eq!(parts(&params[2]), [real(1.5), TypeConstant::Bool(true)]);
    let nested = parts(&params[3]);
    assert_eq!(parts(&nested[0]), [real(0.5), real(1.5)]);
    assert_eq!(parts(&nested[1]), [TypeConstant::Bool(true), TypeConstant::Bool(false)]);
}

#[test]
fn a_composite_const_read_in_value_code_is_written_out() {
    // CV-36 (§1.5.25): a `const` of composite type read in a function or an `analog` block is the expression that
    // builds its value, so `A[2]` indexes an array of the constants and `P.a` reads a field of a struct of them.
    let items = "struct Pair { a: f64, n: u8 }\nconst A: [f64; 3] = [1.0, 2.0, 3.0];\nconst P: Pair = Pair { a: 0.5, n: 4 };\nfn pick(i: usize) -> f64 { A[i] + P.a }";
    let ir = SourceElaboration::ir(&ElaborationForms::reaching(items, &["pick(1)", "A[2]"]), "Top");
    assert!(ir.expressions().any(|e| matches!(e, Expression::Array(parts) if parts.len() == 3)), "the array constant is written out");
    assert!(ir.expressions().any(|e| matches!(e, Expression::StructOf { fields, .. } if fields.len() == 2)), "the struct constant is written out");
}

#[test]
fn a_function_over_an_array_of_options_reads_each_element_as_a_pair() {
    // resolved-nets T28 (Appendix F.4.4: a `resolve` over `[Option<u8>; N]`): an array whose elements are `Option`s is an IR
    // array of the `Option<u8>` enum, and `d[k]` is one element, its variant tested by the `match` (re-pinned by T250, C148:
    // the element was the pair of two halves; the name is the one the proofs of resolved-nets cite)
    let items = "fn first_or(d: [Option<u8>; 3], k: usize) -> u8 { match d[k] { Some(b) => b, None => 0 } }";
    let ir = SourceElaboration::ir(&ElaborationForms::reaching(items, &["{ let f = first_or; 0.0 }"]), "Top");
    assert_eq!(ir.check(), vec![], "{ir}");
    let is_option = |ty: &ValueType| matches!(ty, ValueType::Enum(id) if ir.type_data(*id).path == "std::option::Option<u8>");
    assert!(ir.expressions().zip(ir.expression_types()).any(|(e, ty)| matches!(e, Expression::Index { .. }) && is_option(ty)), "the element read from the array is the `Option<u8>` enum");
    assert!(ir.expressions().any(|e| matches!(e, Expression::IsVariant { .. })), "the `match` tests the element's variant");
}

#[test]
fn a_struct_a_bound_names_is_read_without_being_typed() {
    // A bound reads the plain struct among its arguments by its declaration: `Tag`, named only in `Has<Tag>`, adds no type
    // to the IR, and `Pt`, named first in a bound and then built and read as a value, keeps its fields for that read.
    let items = "struct Tag { k: f64 }\nstruct Pt { x: f64 }\ntrait Has<T> {}\nimpl Has<Tag> for u8 {}\nimpl Has<Pt> for u8 {}\n\
                 fn need<T: Has<Tag>>(n: T) -> f64 { 1.0 }\nfn built<T: Has<Pt>>(n: T) -> f64 { let p = Pt { x: 2.0 }; p.x }";
    let ir = SourceElaboration::ir(&ElaborationForms::reaching(items, &["need(3u8)", "built(3u8)"]), "Top");
    assert_eq!(ir.check(), Vec::new(), "the IR is well formed");
    let text = ir.to_string();
    let types: Vec<&str> = text.lines().filter(|line| line.starts_with("type ")).collect();
    assert!(!types.iter().any(|line| line.contains("Tag")), "a struct only a bound names is no type of the design: {types:?}");
}

#[test]
fn a_generic_struct_in_a_generic_type_has_the_entry_of_its_instance() {
    // T895 (fault F7; §3.8.2, §3.8.3): an instance a function of const generics alone reaches gives an entry to every instance its
    // fields hold, at any depth and in the payload of a variant, and an argument that is an expression over the parameters is a
    // number there: `Outer<2>` holds an `Inner<2>`, `Case<2>` holds an `Outer<2>`, `Wider<2>` an `Inner<3>`
    let items = "struct Inner<const N: usize> { pub a: [f64; N] }\n\
                 struct Outer<const N: usize> { pub inner: Inner<N> }\n\
                 enum Case<const N: usize> { Held(Outer<N>), Empty }\n\
                 struct Wider<const N: usize> { pub held: Inner<{ N + 1 }> }\n\
                 fn make<const N: usize>(x: [f64; N]) -> Outer<N> { Outer { inner: Inner { a: x } } }\n\
                 fn read<const N: usize>(x: [f64; N]) -> f64 { let c = Case::Held(make(x)); match c { Case::Held(o) => o.inner.a[0], Case::Empty => 0.0 } }\n\
                 fn widen() -> f64 { let w: Wider<2> = Wider { held: Inner { a: [1.0, 2.0, 3.0] } }; w.held.a[2] }";
    let ir = SourceElaboration::ir(&ElaborationForms::reaching(items, &["read([1.0, 2.0])", "widen()"]), "Top");
    assert_eq!(ir.check(), vec![], "{ir}");
    let id = |name: &str| piperine_ir::IrTypeId(IrReading::arena_entry(&ir, name).0 as u32);
    let fields = |name: &str| match &IrReading::arena_entry(&ir, name).1.kind {
        ModelTypeKind::Struct { fields, .. } => fields.iter().map(|(_, held)| held.clone()).collect::<Vec<_>>(),
        ModelTypeKind::Enum { variants, .. } => variants.iter().flat_map(|variant| variant.fields.iter().map(|(_, held)| held.clone())).collect(),
    };
    for count in [2, 3] {
        assert_eq!(fields(&format!("Inner<{count}>")), [ValueType::Array(Box::new(ValueType::F64), count)]);
    }
    assert_eq!(fields("Outer<2>"), [ValueType::Struct(id("Inner<2>"))]);
    assert_eq!(fields("Case<2>"), [ValueType::Struct(id("Outer<2>"))]);
    assert_eq!(fields("Wider<2>"), [ValueType::Struct(id("Inner<3>"))]);
    for name in ["Inner<2>", "Outer<2>", "Case<2>"] {
        assert_eq!(ir.types().iter().filter(|data| data.name == name).count(), 1, "one entry for `{name}`");
    }
}

/// A generic struct whose field has a length over the struct's own `N`, read in functions over an `N` of theirs.
struct ReadLength;

impl ReadLength {
    /// `Tail<3>`, which holds four values, given to `last::<2>`, which reads the field as an array of `length` elements; to `opened::<2>`,
    /// which binds it in a pattern the same way; and to `passed::<2>`, which hands it to a function that learns its length.
    fn items(length: &str) -> String {
        format!(
            "struct Tail<const N: usize> {{ pub a: [f64; N + 1] }}\n\
             fn last<const N: usize>(t: Tail<{{ N + 1 }}>) -> f64 {{ let a: [f64; {length}] = t.a; a[N] }}\n\
             fn opened<const N: usize>(t: Tail<{{ N + 1 }}>) -> f64 {{ match t {{ Tail {{ a }} => {{ let b: [f64; {length}] = a; b[N] }} }} }}\n\
             fn end_of<const K: usize>(x: [f64; K]) -> f64 {{ x[K - 1] }}\n\
             fn passed<const N: usize>(t: Tail<{{ N + 1 }}>) -> f64 {{ end_of(t.a) }}\n\
             fn made<const N: usize>(x: [f64; {length}]) -> f64 {{ let t = Tail::<{{ N + 1 }}> {{ a: x }}; t.a[N] }}"
        )
    }

    /// The call of `function` on a `Tail<3>`.
    fn call(function: &str) -> String {
        format!("{function}::<2>(Tail::<3> {{ a: [1.0, 2.0, 3.0, 4.0] }})")
    }
}

#[test]
fn a_field_read_in_a_generic_function_has_the_length_its_struct_was_given() {
    // T895 (§3.8.3, §3.8.9): `Tail<{ N + 1 }>` holds `[f64; N + 1]` over its own `N`, which is 3 where the function's is 2, so the
    // field has four elements there: `N + 2` of the function, whatever way it is read
    let (last, opened, passed) = (ReadLength::call("last"), ReadLength::call("opened"), ReadLength::call("passed"));
    let calls = [last.as_str(), opened.as_str(), passed.as_str(), "made::<2>([1.0, 2.0, 3.0, 4.0])"];
    let ir = SourceElaboration::ir(&ElaborationForms::reaching(&ReadLength::items("N + 2"), &calls), "Top");
    assert_eq!(ir.check(), vec![], "{ir}");
    let four = ValueType::Array(Box::new(ValueType::F64), 4);
    let ModelTypeKind::Struct { fields, .. } = &IrReading::arena_entry(&ir, "Tail<3>").1.kind else { panic!("Tail is a struct") };
    assert_eq!(fields.iter().map(|(_, held)| held.clone()).collect::<Vec<_>>(), [four.clone()]);
    let end_of = ir.functions().find(|function| function.name() == "end_of::<4>").expect("the length passed on is the field's, 4");
    assert_eq!(end_of.params()[0].value_type, four);
}

#[test]
fn a_field_read_in_a_generic_function_as_another_length_is_e0180_naming_the_instance() {
    // T895 (§1.2.3, §3.8.9): the struct's `N + 1` is 4 where the function's `N + 1` is 3; the two are the same text over two
    // parameters, and the instance is refused, never accepted in silence
    let (last, opened) = (ReadLength::call("last"), ReadLength::call("opened"));
    for (function, call, sides) in [
        ("last::<2>", last.as_str(), "an array of 3 elements is expected, found one of 4"),
        ("opened::<2>", opened.as_str(), "an array of 3 elements is expected, found one of 4"),
        ("made::<2>", "made::<2>([1.0, 2.0, 3.0])", "an array of 4 elements is expected, found one of 3"),
    ] {
        let found = SourceElaboration::run(&ElaborationForms::reaching(&ReadLength::items("N + 1"), &[call]), "Top").expect_err("the lengths differ");
        assert!(
            found.iter().any(|fault| fault.diagnostic.code == "E0180" && fault.diagnostic.message.contains(&format!("`{function}`")) && fault.diagnostic.message.contains(sides)),
            "{function}: {:?}",
            found.iter().map(|fault| (&fault.diagnostic.code, &fault.diagnostic.message)).collect::<Vec<_>>()
        );
    }
}

/// A method whose body the engine gives, called by the path of its type or of its trait, is the method call (§3.7.8): in a reaction
/// each form lowers to the IR of the dot.
#[test]
fn an_engine_method_called_by_its_path_lowers_as_the_dot() {
    let printed = |value: &str| SourceElaboration::ir(&ElaborationForms::reacting("", &format!("let n = 5u8; let o = Some(n); q <- {value};")), "Top").print_structural();
    for (dot, paths) in [
        ("[1u8, n].iter().rev().fold(0u8, |a, x| a * 2 + x)", &["Reversible::rev([1u8, n].iter()).fold(0u8, |a, x| a * 2 + x)", "Iterator::fold(Iterator::rev([1u8, n].iter()), 0u8, |a, x| a * 2 + x)"][..]),
        ("(0u8..n).rev().fold(0u8, |a, x| a * 2 + x)", &["Reversible::rev(0u8..n).fold(0u8, |a, x| a * 2 + x)", "Range::rev(0u8..n).fold(0u8, |a, x| a * 2 + x)"]),
        ("[1u8, n].iter().map(|x| x * 2).count() as u8", &["Iterator::count(Iterator::map([1u8, n].iter(), |x| x * 2)) as u8"]),
        ("(0u8..n).contains(2) as u8", &["Range::contains(0u8..n, 2) as u8", "Range::<u8>::contains(0u8..n, 2) as u8"]),
        ("o.unwrap()", &["Option::unwrap(o)", "Option::<u8>::unwrap(o)"]),
    ] {
        let expected = printed(dot);
        for path in paths {
            assert_eq!(printed(path), expected, "{path}");
        }
    }
}

/// The same calls in a const context and through a bound, whose `impl` the instance picks; `rev` applies by every spelling to what
/// runs backwards alone (H.7 rule 3), and a path takes a receiver of the type it writes.
#[test]
fn an_engine_method_called_by_its_path_folds_and_is_refused_as_the_dot() {
    let items = "fn dot<T: Reversible<u8>>(r: T) -> u8 { r.rev().fold(0u8, |a, x| a * 2 + x) }\n\
                 fn path<T: Reversible<u8>>(r: T) -> u8 { Reversible::rev(r).fold(0u8, |a, x| a * 2 + x) }\n\
                 fn last() -> u8 { let s = 0u8; for k in Reversible::rev(0u8..3) { s = k; } s }\n";
    let params = "a: u8 = dot([1u8, 2u8].iter()); b: u8 = path([1u8, 2u8].iter()); c: u8 = dot(0u8..3); d: u8 = path(0u8..3);\n\
                  e: u8 = Reversible::rev([1u8, 2u8].iter()).fold(0u8, |a, x| a * 2 + x); f: usize = Iterator::count([1u8, 2u8].iter());\n\
                  g: u8 = Option::unwrap(Some(3u8)); h: bool = Range::contains(0.0..1.0, 0.5); i: u8 = last();";
    let values = IrReading::param_values(&ElaborationForms::with_params(items, params));
    assert_eq!(values, ["5", "5", "10", "10", "5", "2", "3", "true", "0"]);
    for (value, code) in [
        ("Reversible::rev([1u8, 2u8].iter().filter(|x| x > 1)).fold(0u8, |a, x| a + x)", "E0180"),
        ("dot([1u8, 2u8].iter().filter(|x| x > 1))", "E0187"),
        ("Range::contains(3u8, 2) as u8", "E0180"),
        ("Range::<u8>::contains(0u16..3, 2) as u8", "E0180"),
        ("Range::map(0u8.., |x| x).fold(0u8, |a, x| a + x)", "E0161"),
    ] {
        let found = SourceElaboration::run(&ElaborationForms::with_params(items, &format!("x: u8 = {value};")), "Top").expect_err(value);
        assert_eq!(SourceElaboration::codes(&found), [code], "{value}: {found:?}");
    }
}
