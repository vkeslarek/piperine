//! Scope: arguments of a parameter whose written type names a reference over an open type (§3.1.6, §3.8.7): `Bit<T>` takes the reference the
//! argument names and `T` from what it holds; a plain `T` takes the value.

use piperine_ir::ValueType;
use piperine_language::elaboration::Elaborator;
use piperine_language::pom::Design;
use piperine_language_fixtures::checked::CheckedSource;

/// A `Top` with carriers of a `u8`, a `bool`, an option, a tuple and an array, the arguments of the calls below.
struct ReferenceArguments;

impl ReferenceArguments {
    /// The carriers of `Top`.
    const SIGNALS: &str = "signal b: Bit<u8> = 3; signal c: Bit<u8> = 4; signal w: Bit<u16> = 5; signal clk: Bit = false; \
        signal o: Bit<Option<u8>> = None; signal t: Bit<(u16, bool)> = (1, true); signal m: [Bit<u8>; 3] = [1, 2, 3];";

    /// The codes, each with its message, of the items `items` and a `Top` that holds the carriers and `body`.
    fn found(items: &str, body: &str) -> Vec<(String, String)> {
        let source = format!("{items}\nmodule Top() {{ {} {body} }}\n", Self::SIGNALS);
        let design = Design::builder().source("top.msl", &source).build();
        let mut found: Vec<(String, String)> = design.diagnostics().iter().map(|found| (found.diagnostic.code.to_string(), found.diagnostic.message.to_string())).collect();
        if found.is_empty() {
            match Elaborator::new(&design).run("Top") {
                Ok(ir) => assert!(ir.check().is_empty(), "{items} {body}: {:?}", ir.check()),
                Err(refused) => found.extend(refused.into_iter().map(|found| (found.diagnostic.code.to_string(), found.diagnostic.message.to_string()))),
            }
        }
        found
    }

    /// Asserts that `call`, over `items`, gives a value of the type `held`: a carrier of `held` takes it.
    fn gives(items: &str, call: &str, held: &str) {
        assert_eq!(Self::found(items, &format!("signal q: Bit<{held}>; q = {call};")), [], "{items} {call}");
    }

    /// The refusals, over `items`, of a commit of the `f64` `call` gives in a reaction of a `Top` with the params `x`, `z` and `y`, a `bool`:
    /// each code with its message.
    fn among_params(items: &str, call: &str) -> Vec<String> {
        let source = format!("{items}\nmodule Top() {{ x: f64 = 1.0; z: f64 = 2.0; y: bool = true; {} signal q: Bit<f64> = 0.0; }}\ndigital for Top {{ on clk.rise() {{ let local = 2.0f64; q <- {call}; }} }}\n", Self::SIGNALS);
        let design = Design::builder().source("top.msl", &source).build();
        let mut found: Vec<String> = design.diagnostics().iter().map(|found| format!("{} {}", found.diagnostic.code, found.diagnostic.message)).collect();
        if found.is_empty() {
            match Elaborator::new(&design).run("Top") {
                Ok(ir) => assert!(ir.check().is_empty(), "{items} {call}: {:?}", ir.check()),
                Err(refused) => found.extend(refused.into_iter().map(|found| format!("{} {}", found.diagnostic.code, found.diagnostic.message))),
            }
        }
        found
    }

    /// Asserts that `call`, over `items`, is refused with `code` alone where [`Self::among_params`] writes it.
    fn refused_among_params(items: &str, call: &str, code: &str) {
        let found = Self::among_params(items, call);
        assert!(matches!(found.as_slice(), [only] if only.split(' ').next() == Some(code)), "{items} {call}: {found:?}");
    }

    /// Asserts that `call`, over `items`, is refused with `code` alone.
    fn refused(items: &str, call: &str, code: &str) {
        let found = Self::found(items, &format!("let k = {call};"));
        assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), [code], "{items} {call}: {found:?}");
    }
}

#[test]
fn a_parameter_of_a_carrier_of_an_open_type_learns_it_from_the_carrier() {
    for (items, call, held) in [
        ("fn f<T: Repr>(a: Bit<T>) -> T { a }", "f(b)", "u8"),
        ("fn f<T: Repr>(a: Bit<T>) -> T { a }", "f((w))", "u16"),
        ("fn f<T: Repr>(a: Bit<T>) -> T { a }", "f(m[1])", "u8"),
        ("fn f<T: Repr>(a: Bit<T>) -> T { a }", "f(if clk { b } else { c })", "u8"),
        ("fn f<T: Repr>(a: Bit<Option<T>>, x: T) -> T { match a { Some(held) => held, None => x } }", "f(o, 4)", "u8"),
        ("fn f<T: Repr, U: Repr>(a: Bit<(T, U)>) -> U { a.1 }", "f(t)", "bool"),
        ("fn f<T: Repr, U: Repr>(a: Bit<T>, d: Bit<U>) -> (U, T) { (d, a) }", "f(b, w)", "(u16, u8)"),
        // a generic function hands its own reference on
        ("fn g<T: Repr>(a: Bit<T>) -> T { a }\nfn f<U: Repr>(a: Bit<U>) -> U { g(a) }", "f(b)", "u8"),
    ] {
        ReferenceArguments::gives(items, call, held);
    }
}

#[test]
fn a_literal_beside_a_carrier_takes_the_type_the_carrier_holds() {
    // §1.4.4: in either order
    ReferenceArguments::gives("fn f<T: Repr>(a: Bit<T>, x: T) -> T { if true { x } else { a } }", "f(b, 4)", "u8");
    ReferenceArguments::gives("fn f<T: Repr>(x: T, a: Bit<T>) -> T { if true { x } else { a } }", "f(4, b)", "u8");
}

#[test]
fn a_parameter_of_an_array_of_carriers_learns_from_a_named_and_a_written_array() {
    let items = "fn f<T: Repr, const N: usize>(a: [Bit<T>; N]) -> T { a[0] }";
    for call in ["f(m)", "f([b, c])", "f([b; 2])"] {
        ReferenceArguments::gives(items, call, "u8");
    }
}

#[test]
fn a_parameter_of_a_carrier_that_may_be_left_out_learns_from_the_carrier() {
    ReferenceArguments::gives("fn f<T: Repr>(x: T, a: Bit<T>?) -> T { match a { Some(held) => held, None => x } }", "f(1u8, b)", "u8");
    ReferenceArguments::gives("fn f<T: Repr>(a: Bit<T>?) -> bool { true }", "f(b)", "bool");
}

#[test]
fn a_nature_parameter_bounded_by_discrete_is_a_carrier_of_its_value() {
    // §4 rule 11: as at a port of a module, `a` reads a `T`
    for (items, call, held) in [
        ("fn f<N: Discrete<u8>>(a: N) -> u8 { a }", "f(b)", "u8"),
        ("fn f<T: Repr, N: Discrete<T>>(a: N) -> T { a }", "f(b)", "u8"),
        ("fn f<T: Repr, N: Discrete<T>>(a: N) -> T { a }", "f(w)", "u16"),
        ("fn f<T: Repr, N: Discrete<T>>(a: [N; 3]) -> T { a[1] }", "f(m)", "u8"),
        ("fn g<T: Repr, M: Discrete<T>>(a: M) -> T { a }\nfn f<T: Repr, N: Discrete<T>>(a: N) -> T { g(a) }", "f(b)", "u8"),
    ] {
        ReferenceArguments::gives(items, call, held);
    }
}

#[test]
fn a_port_of_a_carrier_of_an_open_type_learns_it_from_the_carrier() {
    for (items, connected) in [
        ("module M<T: Repr>(in a: Bit<T>, out q: Bit<T>) { q = a; }", "M(b, q)"),
        ("module M<T: Repr>(in a: Bit<Option<T>>, in d: Bit<T>, out q: Bit<T>) { q = d; }", "M(o, b, q)"),
        ("module M<T: Repr, const N: usize>(in a: [Bit<T>; N], out q: Bit<T>) { q = a[0]; }", "M(m, q)"),
        ("module M<T: Repr, D: Discrete<T>>(in a: D, out q: Bit<T>) { q = a; }", "M(b, q)"),
    ] {
        assert_eq!(ReferenceArguments::found(items, &format!("signal q: Bit<u8>; let k = {connected};")), [], "{items}");
    }
}

#[test]
fn a_method_learns_from_its_receiver_and_from_its_arguments() {
    for (items, call) in [
        // the receiver is the reference
        ("trait Read<T> { fn take(self) -> T; }\nimpl<T: Repr> Read<T> for Bit<T> { fn take(self) -> T { self } }", "b.take()"),
        // the method's own parameter
        ("struct G { }\nimpl G { fn g<T: Repr>(self, a: Bit<T>) -> T { a } }", "G { }.g(b)"),
        // the parameter of the `impl`, by the receiver and by the argument
        ("struct G<T> { v: T }\nimpl<T: Repr> G<T> { fn two(self, a: Bit<T>) -> T { a } }", "G { v: 1u8 }.two(b)"),
        ("struct G<T> { v: T }\nimpl<T: Repr> G<T> { fn mk(a: Bit<T>) -> T { a } }", "G::mk(b)"),
        ("trait K<T: Repr> { fn k(self, a: Bit<T>) -> T; }\nimpl<T: Repr> K<T> for u8 { fn k(self, a: Bit<T>) -> T { a } }", "1u8.k(b)"),
        // the default a trait gives
        ("trait K<T: Repr> { fn k(self, a: Bit<T>) -> T { a } }\nimpl<T: Repr> K<T> for u8 { }", "1u8.k(b)"),
    ] {
        ReferenceArguments::gives(items, call, "u8");
    }
}

#[test]
fn an_impl_is_chosen_by_what_the_carrier_given_holds() {
    let items = "trait Tr<X, R> { fn m(self, a: X) -> R; }\nstruct G { }\n\
        impl Tr<Bit<u8>, u8> for G { fn m(self, a: Bit<u8>) -> u8 { a } }\nimpl Tr<Bit<u16>, u16> for G { fn m(self, a: Bit<u16>) -> u16 { a } }\n";
    ReferenceArguments::gives(items, "G { }.m(b)", "u8");
    ReferenceArguments::gives(items, "G { }.m(w)", "u16");
    // beside an `impl` for the value, a carrier is its value
    let both = "trait Tr<X, R> { fn m(self, a: X) -> R; }\nstruct G { }\n\
        impl Tr<Bit<u8>, u8> for G { fn m(self, a: Bit<u8>) -> u8 { a } }\nimpl Tr<u8, bool> for G { fn m(self, a: u8) -> bool { true } }\n";
    ReferenceArguments::gives(both, "G { }.m(b)", "bool");
}

#[test]
fn a_plain_parameter_takes_the_value_a_carrier_holds() {
    // `T` is `u8` and never `Bit<u8>`: a tuple holds the value and a `u8` beside it is of the same type
    ReferenceArguments::gives("fn f<T: Repr>(x: T) -> (T, bool) { (x, true) }", "f(b)", "(u8, bool)");
    ReferenceArguments::gives("fn f<T: Repr>(x: T, y: T) -> T { if true { x } else { y } }", "f(b, 7u8)", "u8");
    ReferenceArguments::gives("fn f<T: Repr>(x: [T; 2]) -> T { x[0] }", "f([b, c])", "u8");
}

#[test]
fn a_value_is_no_carrier_of_an_open_type() {
    let items = "fn f<T: Repr>(a: Bit<T>) -> T { a }";
    ReferenceArguments::refused(items, "f(b + 1)", "E0180");
    ReferenceArguments::refused(items, "f(3u8)", "E0180");
    ReferenceArguments::refused("fn f<T: Repr>(a: [Bit<T>; 2]) -> T { a[0] }", "f([b, 4])", "E0180");
    ReferenceArguments::refused("fn f<T: Repr, U: Repr>(a: Bit<(T, U)>) -> T { a.0 }", "f(b)", "E0180");
    // a nature the bound writes: what is no carrier does not satisfy it (§5.3.12)
    ReferenceArguments::refused("fn f<N: Discrete<u8>>(a: N) -> u8 { a }", "f(b + 1)", "E0187");
    // two carriers that hold different types give one `T`
    ReferenceArguments::refused("fn f<T: Repr>(a: Bit<T>, d: Bit<T>) -> T { a }", "f(b, w)", "E0180");
}

#[test]
fn an_expression_at_a_generic_port_is_a_carrier_of_the_type_the_placement_gives() {
    // §8.2.9 under §3.8.7: the carrier the parent makes for the expression has the port's type at the arguments of the placement,
    // and not at those of the module that places it
    for (items, placed, held, count) in [
        ("module M<T: Repr>(in a: Bit<T>) { }", "M(b + 1)", ValueType::UnsignedInteger(8), None),
        ("module M<T: Repr>(in a: Bit<T>) { }", "M::<u16>(w + 1)", ValueType::UnsignedInteger(16), None),
        ("module M<T: Repr>(in a: [Bit<T>; 2]) { }", "M([b, c])", ValueType::UnsignedInteger(8), Some(2)),
        ("module M<T: Repr, const N: usize>(in a: [Bit<T>; N]) { }", "M([b, c, b])", ValueType::UnsignedInteger(8), Some(3)),
    ] {
        let source = format!("{items}\nmodule Top() {{ {} let k = {placed}; }}\n", ReferenceArguments::SIGNALS);
        let design = Design::builder().source("top.msl", &source).build();
        assert!(design.diagnostics().is_empty(), "{items} {placed}: {:?}", design.diagnostics());
        let ir = Elaborator::new(&design).run("Top").unwrap_or_else(|found| panic!("{items} {placed}: {found:?}"));
        assert!(ir.check().is_empty(), "{items} {placed}: {:?}", ir.check());
        let top = ir.bodies().find(|body| body.name() == "Top").expect("the top");
        let given = top.carriers().iter().find(|carrier| carrier.name.starts_with("k.")).unwrap_or_else(|| panic!("{items} {placed}: no carrier for the expression"));
        assert_eq!((&given.value_type, given.count), (&held, count), "{items} {placed}");
    }
}

#[test]
fn a_port_of_a_module_that_places_itself_is_read_under_the_arguments_of_the_inner_placement() {
    let items = "module M<const N: usize>(in a: [Bit<u8>; N]) { if N > 1 { let k = M::<1>([a[0]]); } }";
    assert_eq!(ReferenceArguments::found(items, "let k = M::<2>([b, c]);"), []);
}

#[test]
fn a_function_value_that_takes_a_carrier_is_called_where_a_call_names_one() {
    for (items, call, held) in [
        ("fn f(a: Bit<u8>) -> bool { a == 3 }\nfn g<F: Fn(Bit<u8>) -> bool>(h: F, a: Bit<u8>) -> bool { h(a) }", "g(f, b)", "bool"),
        ("fn g<F: Fn(Bit<u8>) -> bool>(h: F, a: Bit<u8>) -> bool { h(a) }", "g(|x| x == 3, b)", "bool"),
        ("fn f(a: Bit<u8>) -> bool { a == 3 }\nfn g(h: fn(Bit<u8>) -> bool, a: Bit<u8>) -> bool { h(a) }", "g(f, b)", "bool"),
        // one never called
        ("fn f(a: Bit<u8>) -> bool { true }\nfn g<F: Fn(Bit<u8>) -> bool>(h: F) -> bool { true }", "g(f)", "bool"),
    ] {
        ReferenceArguments::gives(items, call, held);
    }
    // a function of the carrier is no function of its value
    ReferenceArguments::refused("fn f(a: Bit<u8>) -> bool { a == 3 }\nfn g<F: Fn(u8) -> bool>(h: F) -> bool { h(4) }", "g(f)", "E0187");
}

#[test]
fn a_parameter_bounded_by_changes_alone_has_the_history_and_no_value() {
    // §5.3, §3 rule 9: the bound gives `prev` and `changed`, by the dot and by the path; a value is what `Discrete<V>` gives
    let within = |items: &str, call: &str| {
        let source = format!("{items}\nmodule Top() {{ {} signal q: Bit<u8> = 0; }}\ndigital for Top {{ on clk.rise() {{ q <- {call}; }} }}\n", ReferenceArguments::SIGNALS);
        let design = Design::builder().source("top.msl", &source).build();
        let mut found: Vec<(String, String)> = design.diagnostics().iter().map(|found| (found.diagnostic.code.to_string(), found.diagnostic.message.to_string())).collect();
        if found.is_empty() {
            found.extend(Elaborator::new(&design).run("Top").err().into_iter().flatten().map(|found| (found.diagnostic.code.to_string(), found.diagnostic.message.to_string())));
        }
        found
    };
    for items in [
        "fn f<N: Changes<u8>>(a: N) -> u8 { a.prev() }",
        "fn f<N: Changes<u8>>(a: N) -> u8 { Changes::prev(a) }",
        "fn f<T: Repr, N: Changes<T>>(a: N) -> T { a.prev() }",
        "fn g<T: Repr, M: Changes<T>>(a: M) -> T { a.prev() }\nfn f<T: Repr, N: Changes<T>>(a: N) -> T { g(a) }",
        "fn f<T: Repr, N: Discrete<T>>(a: N) -> T { a.prev() }",
    ] {
        assert_eq!(within(items, "f(b)"), [], "{items}");
    }
    ReferenceArguments::refused("fn f<N: Changes<u8>>(a: N) -> u8 { a }", "f(b)", "E0112");
    // such a parameter is no nature, so it is the type of no carrier port (§8.1.4)
    ReferenceArguments::refused("module M<T: Repr, N: Changes<T>>(in a: N) { }", "M(b)", "E0324");
}

#[test]
fn the_receiver_of_an_impl_for_a_discrete_nature_parameter_is_its_carrier() {
    let items = "trait Read<T> { fn take(self) -> T; }\nimpl<T: Repr, N: Discrete<T>> Read<T> for N { fn take(self) -> T { self } }";
    for (call, held) in [("b.take()", "u8"), ("w.take()", "u16"), ("Read::take(b)", "u8")] {
        ReferenceArguments::gives(items, call, held);
    }
    // a function generic over the nature hands its own reference to the method
    ReferenceArguments::gives(&format!("{items}\nfn f<T: Repr, N: Discrete<T>>(a: N) -> T {{ a.take() }}"), "f(b)", "u8");
    // `Self` and the parameter are one carrier in the signature the trait gives
    let same = "trait Same<T> { fn first(self, other: Self) -> T; }\nimpl<T: Repr, N: Discrete<T>> Same<T> for N { fn first(self, other: N) -> T { other } }";
    ReferenceArguments::gives(same, "b.first(c)", "u8");
}

#[test]
fn an_array_at_a_port_of_a_module_with_a_result_is_defined_element_by_element() {
    // §8.2.9: the module placed as a value is hoisted, and its port is a carrier of the parent as any other is
    for (items, call) in [
        ("module R(in a: [Bit<u8>; 2]) -> u8 { a[0] }", "R([b, c])"),
        ("module R(in a: [Bit<u8>; 3]) -> u8 { a[0] }", "R(m)"),
        ("module R<T: Repr, const N: usize>(in a: [Bit<T>; N]) -> T { a[0] }", "R([b, c])"),
        ("module R(in a: [[Bit<u8>; 2]; 2]) -> u8 { a[1][0] }", "R([[b, c], [c, b]])"),
    ] {
        ReferenceArguments::gives(items, call, "u8");
    }
    // each element is driven by its own item
    let source = format!("module R(in a: [Bit<u8>; 2]) -> u8 {{ a[0] }}\nmodule Top() {{ {} signal q: Bit<u8>; q = R([b, c]); }}\n", ReferenceArguments::SIGNALS);
    let design = Design::builder().source("top.msl", &source).build();
    let ir = Elaborator::new(&design).run("Top").unwrap_or_else(|found| panic!("{found:?}"));
    let top = ir.bodies().find(|body| body.name() == "Top").expect("the top");
    let port = top.carriers().iter().position(|carrier| carrier.name == "R#[0].a").expect("the carrier of the port") as u32;
    let driven: Vec<Option<u64>> = top.drives().iter().filter(|drive| drive.carrier == port).map(|drive| drive.element).collect();
    assert_eq!(driven, [Some(0), Some(1)]);
}

#[test]
fn a_bundle_literal_at_a_port_gives_the_arguments_of_the_bundle() {
    // §3.8.7 with §7 rule 8: a literal teaches what a bundle carrier of the same `struct` does
    let pair = "struct P<T: Repr> { in a: Bit<T> }\nmodule M<T: Repr>(p: P<T>, out q: Bit<T>) { q = p.a; }";
    let nested = "struct I<T: Repr> { in a: Bit<T> }\nstruct P<T: Repr, const N: usize> { i: I<T>, in d: [Bit<T>; N] }\nmodule M<T: Repr, const N: usize>(p: P<T, N>, out q: Bit<T>) { q = p.d[0]; }";
    for (items, placed) in [
        (pair, "M(P { a: b }, q)"),
        (pair, "M((P { a: b }), q)"),
        (pair, "M(P::<u8> { a: b }, q)"),
        (nested, "M(P { i: I { a: b }, d: m }, q)"),
    ] {
        assert_eq!(ReferenceArguments::found(items, &format!("signal q: Bit<u8>; let k = {placed};")), [], "{items} {placed}");
    }
    // the head and the field, and two fields, give one `T`
    let two = "struct P<T: Repr> { in a: Bit<T>, in d: Bit<T> }\nmodule M<T: Repr>(p: P<T>) { }";
    ReferenceArguments::refused(two, "M(P { a: b, d: w })", "E0263");
    ReferenceArguments::refused(two, "M(P::<u16> { a: w, d: b })", "E0263");
}

#[test]
fn a_function_value_that_takes_a_carrier_that_may_be_left_out_is_called_where_a_call_names_one() {
    // §3.2.8: the body reads the optional of the value
    let function = "fn f(a: Bit<u8>?) -> bool { match a { Some(x) => x == 3, None => false } }";
    let caller = "fn g<F: Fn(Bit<u8>?) -> bool>(h: F, a: Bit<u8>) -> bool { h(a) }";
    let written = "fn g(h: fn(Bit<u8>?) -> bool, a: Bit<u8>) -> bool { h(a) }";
    for (items, call) in [
        (format!("{function}\n{caller}"), "g(f, b)"),
        (format!("{function}\n{written}"), "g(f, b)"),
        (caller.to_string(), "g(|a| match a { Some(x) => x == 3, None => false }, b)"),
        // the caller may write the reference lifted (§3.2.10)
        (function.to_string(), "f(Some(b))"),
    ] {
        ReferenceArguments::gives(&items, call, "bool");
    }
}

#[test]
fn a_parameter_bounded_by_shared_alone_has_the_other_drives() {
    // §5.2.7, §3 rule 9: the bound gives `others`, by the dot and by the path
    let total = "nature Total;\nimpl Discrete<f64> for Total { }\nimpl Resolve<f64> for Total { fn resolve<const N: usize>(d: [f64; N]) -> f64 { d.iter().sum() } }";
    for items in [
        "fn f<N: Shared<f64>>(a: N) -> f64 { a.others() }",
        "fn f<N: Shared<f64>>(a: N) -> f64 { Shared::others(a) }",
        "fn f<T: Repr, N: Shared<T>>(a: N) -> T { a.others() }",
        "fn g<T: Repr, M: Shared<T>>(a: M) -> T { a.others() }\nfn f<T: Repr, N: Shared<T>>(a: N) -> T { g(a) }",
        "fn f<T: Repr, N: Discrete<T> + Shared<T>>(a: N) -> T { a.others() }",
    ] {
        assert_eq!(ReferenceArguments::found(&format!("{total}\n{items}"), "signal s: Total; signal q: Bit<f64>; s = 1.0; q = f(s);"), [], "{items}");
    }
    // a carrier of one drive has no other, and the bound says nothing of a history or of a value
    ReferenceArguments::refused("fn f<T: Repr, N: Shared<T>>(a: N) -> T { a.others() }", "f(b)", "E0187");
    // nothing calls the function, so the check of every item judges it
    let handed_back = CheckedSource::standard_model_findings("fn f<N: Shared<u8>>(a: N) -> u8 { a }\nmodule Top() { }\n");
    assert_eq!(handed_back.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0112"], "{handed_back:?}");
}

#[test]
fn a_param_name_is_a_reference_with_the_history_of_its_type() {
    // §3.1.6, §3.7.7, §5.3.1: the engine gives a param name `Changes<V>`
    let within = ReferenceArguments::among_params;
    let plain = "fn f<N: Changes<f64>>(a: N) -> f64 { a.prev() }";
    let open = "fn f<T: Repr, N: Changes<T>>(a: N) -> T { a.prev() }";
    let handed = "fn g<T: Repr, M: Changes<T>>(a: M) -> T { a.prev() }\nfn f<T: Repr, N: Changes<T>>(a: N) -> T { g(a) }";
    for items in [plain, open, handed] {
        assert_eq!(within(items, "f(x)"), Vec::<String>::new(), "{items}");
    }
    // a value is no param, a param holds the type it is declared with, and has no other trait of a nature
    ReferenceArguments::refused_among_params(plain, "f(x + 1.0)", "E0187");
    ReferenceArguments::refused_among_params(plain, "f(local)", "E0187");
    ReferenceArguments::refused_among_params("fn f<N: Changes<f64>>(a: N) -> f64 { 1.0 }", "f(y)", "E0187");
    ReferenceArguments::refused_among_params("fn f<N: Discrete<f64>>(a: N) -> f64 { a }", "f(x)", "E0187");
}

#[test]
fn an_array_written_in_place_of_param_names_is_an_array_of_references() {
    // §3.1.6: a reference to a param, or an array of them element by element
    let first = "fn f<N: Changes<f64>>(a: [N; 2]) -> f64 { a[0].prev() + a[1].prev() }";
    let open = "fn f<T: Repr, N: Changes<T>, const L: usize>(a: [N; L]) -> T { a[1].prev() }";
    // an index the run computes names one of them
    let chosen = "fn f<N: Changes<f64>>(a: [N; 2], at: u8) -> f64 { a[at].prev() }";
    for (items, call) in [(first, "f([x, z])"), (first, "f([x; 2])"), (open, "f([x, z])"), (chosen, "f([x, z], b)")] {
        assert_eq!(ReferenceArguments::among_params(items, call), Vec::<String>::new(), "{items} {call}");
    }
    ReferenceArguments::refused_among_params(first, "f([x, local])", "E0187");
    ReferenceArguments::refused_among_params(first, "f([1.0, 2.0])", "E0187");
}

#[test]
fn the_name_of_a_param_has_the_methods_of_an_impl_for_what_has_a_history() {
    // §3.7.7, §3.7.8: the two ranks of the reference, then those of the value it reads
    let past = "trait Past<T> { fn past(self) -> T; }\nimpl<T: Repr, N: Changes<T>> Past<T> for N { fn past(self) -> T { self.prev() } }";
    let plain = "trait Past { fn past(self) -> f64; }\nimpl<N: Changes<f64>> Past for N { fn past(self) -> f64 { self.prev() } }";
    for (items, call) in [(past, "x.past()"), (past, "Past::past(x)"), (plain, "x.past()"), (plain, "Past::past(x)")] {
        assert_eq!(ReferenceArguments::among_params(items, call), Vec::<String>::new(), "{items} {call}");
    }
    // a method of the value is reached after, and a value has no history
    assert_eq!(ReferenceArguments::among_params(past, "x.abs()"), Vec::<String>::new());
    ReferenceArguments::refused_among_params(plain, "local.past()", "E0161");
    ReferenceArguments::refused_among_params(plain, "Past::past(local)", "E0187");
    ReferenceArguments::refused_among_params(plain, "y.past()", "E0161");
}

#[test]
fn a_bundle_literal_is_of_the_bundle_the_port_takes() {
    // §7 rules 8 and 14: the arguments on the head, and those of a nested literal, are the ones of the port
    let open = "struct P<T: Repr> { in a: Bit<T> }\nmodule M<T: Repr>(p: P<T>) { }";
    let closed = "struct P<T: Repr> { in a: Bit<T> }\nmodule M(p: P<u8>) { }";
    let nested = "struct I<T: Repr> { in a: Bit<T> }\nstruct P<T: Repr> { i: I<T> }\nmodule M<T: Repr>(p: P<T>) { }";
    let length = "struct P<const N: usize> { in a: [Bit<u8>; 3] }\nmodule M<const N: usize>(p: P<N>) { }";
    for (items, placed) in [(open, "M::<u8>(P::<u8> { a: b })"), (closed, "M(P::<u8> { a: b })"), (closed, "M(P { a: b })"), (nested, "M::<u8>(P { i: I::<u8> { a: b } })"), (length, "M::<2>(P::<2> { a: m })")] {
        assert_eq!(ReferenceArguments::found(items, &format!("let k = {placed};")), [], "{items} {placed}");
    }
    for (items, placed) in [(open, "M::<u8>(P::<u16> { a: b })"), (closed, "M(P::<u16> { a: b })"), (nested, "M::<u8>(P { i: I::<u16> { a: b } })"), (length, "M::<2>(P::<3> { a: m })")] {
        ReferenceArguments::refused(items, placed, "E0251");
    }
    // a nested literal of another `struct` with the same fields
    ReferenceArguments::refused("struct I { in a: Bit<u8> }\nstruct J { in a: Bit<u8> }\nstruct P { i: I }\nmodule M(p: P) { }", "M(P { i: J { a: b } })", "E0251");
}

#[test]
fn a_field_of_a_bundle_literal_takes_an_array_of_carriers_written_in_place() {
    // §7 rule 8 with §8.1.10: each element is a carrier of the field's nature, as at an array port
    let pair = "struct P { in a: [Bit<u8>; 2] }\nmodule M(p: P, out q: Bit<u8>) { q = p.a[1]; }";
    let open = "struct P<T: Repr, const N: usize> { in a: [Bit<T>; N] }\nmodule M<T: Repr, const N: usize>(p: P<T, N>, out q: Bit<T>) { q = p.a[1]; }";
    for (items, placed) in [(pair, "M(P { a: [b, c] }, q)"), (pair, "M(P { a: [b; 2] }, q)"), (open, "M(P { a: [b, c] }, q)")] {
        assert_eq!(ReferenceArguments::found(items, &format!("signal q: Bit<u8>; let k = {placed};")), [], "{items} {placed}");
    }
    let nodes = "struct P { a: [Electrical; 2] }\nmodule M(p: P) { }";
    assert_eq!(ReferenceArguments::found(nodes, "signal x: Electrical; signal y: Electrical; let k = M(P { a: [x, y] });"), []);
    // a value is no carrier, and neither is one of another type
    let alone = "struct P { in a: [Bit<u8>; 2] }\nmodule M(p: P) { }";
    ReferenceArguments::refused(alone, "M(P { a: [b, 3] })", "E0263");
    ReferenceArguments::refused(alone, "M(P { a: [w, w] })", "E0263");
}

#[test]
fn a_whole_array_at_an_out_field_of_a_bundle_literal_is_handed_over() {
    // §7 rule 8 with §8.1.11: the module placed drives every element, as at an array port
    let items = "struct P { out a: [Bit<u8>; 2] = [0, 0] }\nmodule M(p: P) { }\nmodule In(in x: [Bit<u8>; 2]) { let k = M(P { a: x }); }";
    assert_eq!(ReferenceArguments::found(items, "signal x: [Bit<u8>; 2]; let k = M(P { a: x });"), [], "the array needs no initial value of its own");
    for (body, code) in [
        ("signal x: [Bit<u8>; 2]; let k = M(P { a: x }); let l = M(P { a: x });", "E0220"),
        ("signal x: [Bit<u8>; 2]; let k = M(P { a: x }); x[1] = b;", "E0220"),
        ("signal x: [Bit<u8>; 2] = [0, 0]; let k = In(x);", "E0314"),
    ] {
        let found = ReferenceArguments::found(items, body);
        assert!(!found.is_empty() && found.iter().all(|(found, _)| found == code), "{body}: {found:?}");
    }
}

#[test]
fn a_bundle_at_the_input_of_an_fn_bound_has_the_arguments_the_bound_writes() {
    // §7 rule 14 with §8.4.5, of a named bundle, of an element of an array of them and of a literal
    let items = |body: &str| format!("struct Q<T: Repr> {{ out a: Bit<Option<T>>, in b: Bit<Option<T>> }}\nmodule S(p: Q<u8>) {{ }}\nmodule W<K: Fn(Q<u8>)>(in e: Bit) {{ k: K; {body} }}");
    let placed = "let placed = W::<_>(clk) { k: S { } };";
    for body in ["signal q: Q<u8>; let s = k(q);", "signal q: [Q<u8>; 2]; let s = k(q[1]);", "signal q: Q<u8>; let s = k(Q { a: q.a, b: q.b });"] {
        assert_eq!(ReferenceArguments::found(&items(body), placed), [], "{body}");
    }
    for (body, code) in [("signal q: Q<u16>; let s = k(q);", "E0251"), ("signal q: [Q<u16>; 2]; let s = k(q[1]);", "E0251"), ("signal q: Q<u8>; signal r: Bit<Option<u16>>; let s = k(Q { a: r, b: q.b });", "E0263")] {
        let found = ReferenceArguments::found(&items(body), placed);
        assert!(!found.is_empty() && found.iter().all(|(found, _)| found == code), "{body}: {found:?}");
    }
}

#[test]
fn a_bundle_literal_is_written_only_as_a_connection() {
    // §7 rule 8: neither the element of an array nor the value of an arm is one
    for (items, placed) in [
        ("struct P { in a: Bit<u8> }\nmodule M(p: [P; 2]) { }", "M([P { a: b }, P { a: c }])"),
        ("struct P { in a: Bit<u8> }\nmodule M(p: P) { }", "M(if true { P { a: b } } else { P { a: c } })"),
    ] {
        let found = ReferenceArguments::found(items, &format!("let k = {placed};"));
        assert!(!found.is_empty() && found.iter().all(|(code, _)| code == "E0264"), "{items} {placed}: {found:?}");
    }
}
