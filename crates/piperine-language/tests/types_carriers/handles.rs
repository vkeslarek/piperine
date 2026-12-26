//! Scope: handles in the checker (part I §3.1.5): a function parameter of a nature type, and
//! `self` of an `impl` on a nature, is read, probed, passed on and has carrier methods called on it; a probe of
//! anything else in a function keeps `E0450`.


use piperine_language::pom::{DeclarationId, DeclarationKind, Design, BodyExpressionId};
use piperine_language::types::{GenericValue, Types};
use piperine_language_fixtures::generic_sources::GenericSources;
use piperine_language_fixtures::checked::CheckedSource;

#[test]
fn a_handle_is_read_probed_passed_on_and_has_carrier_methods_in_the_checker() {
    // GN-11 AC 1 and 3, §3.1.5: a parameter of a nature type is probed (`v(a)`), passed to another function, and a
    // discrete one is read as its value and has carrier methods (`a.prev()`); `self` of an `impl` on a nature is a handle
    // (`temp(self)`)
    // `level` scales its probe: a body that is one probe call would make `level` a probe function itself (NAME-03 AC 5),
    // a probe whose operand is the caller's node, not a function with a handle
    let probed = "fn level(a: Electrical) -> f64 { 1.0 * v(a) }\nfn through(a: Electrical) -> f64 { level(a) }\nmodule Top() { signal o: Electrical; }\nanalog for Top { v(o) +> through(o); }\n";
    assert_eq!(CheckedSource::standard_findings(probed), []);
    let discrete = "fn held(a: Bit) -> bool { a }\nfn before(a: Bit) -> bool { a.prev() }\nfn both(a: Bit) -> bool { held(a) && before(a) }\nmodule Top() { signal c: Bit = false; signal d: Bit = false; }\ndigital for Top { on c.rise() { d <- both(c); } }\n";
    assert_eq!(CheckedSource::standard_findings(discrete), []);
    let method = "nature Warm;\nimpl Potential<Temperature> for Warm {}\nimpl Warm { fn celsius(self) -> f64 { temp(self) - 273.15 } }\nmodule Top() { signal t: Warm; signal o: Electrical; }\nanalog for Top { v(o) +> t.celsius(); }\n";
    assert_eq!(CheckedSource::standard_findings(method), []);
    let design = Design::builder().source("top.msl", probed).build();
    let types = Types::check(&design, "Top").unwrap_or_else(|found| panic!("{found:?}"));
    // the parameter `a` of `level` (std's probe functions name theirs `a` too)
    let level = |decl: DeclarationId| (0..design.declaration_count()).map(|index| DeclarationId(index as u32)).any(|function| matches!(design.declaration_data(function).kind, DeclarationKind::Fn(_)) && design.declaration_data(function).name.as_ref().is_some_and(|name| name.text == "level") && design.declaration_data(function).children.contains(&decl));
    let parameter = (0..design.declaration_count()).map(|index| DeclarationId(index as u32)).find(|decl| matches!(design.declaration_data(*decl).kind, DeclarationKind::FnParam(_)) && design.declaration_data(*decl).name.as_ref().is_some_and(|name| name.text == "a") && level(*decl)).expect("a parameter `a`");
    assert!(types.handle(parameter), "a nature-typed parameter is a handle");
}

#[test]
fn a_probe_of_a_handle_in_a_function_is_not_e0450() {
    // GN-12 AC 3, V3: the `E0450` of a probe in a function left for a probe whose operands are handles; since T223 it is no
    // `E0450` for any operand (row 24 of T1)
    let handle = "fn level(a: Electrical) -> f64 { v(a) }\nmodule Top() { signal o: Electrical; }\nanalog for Top { v(o) +> level(o); }\n";
    assert!(CheckedSource::standard_findings(handle).iter().all(|(code, _)| code != "E0450"));
    let other = "fn level(a: Electrical) -> f64 { let h = (a, 1.0); potential(gnd) }\nmodule Top() { signal o: Electrical; }\nanalog for Top { v(o) +> level(o); }\n";
    let found = CheckedSource::standard_findings(other);
    // re-pinned by T223 (row 24 of T1): a probe in a function is no `E0450`, whatever its operands, since a body admits what its
    // call site admits and `analog` admits a probe; what remains is the handle stored in a tuple, `E0133`
    assert!(found.iter().all(|(code, _)| code != "E0450") && found.iter().any(|(code, _)| code == "E0133"), "{found:?}");
    let number = "fn level(x: f64) -> f64 { potential(x) }\nmodule Top() { signal o: Electrical; }\nanalog for Top { v(o) +> level(1.0); }\n";
    let found = CheckedSource::standard_findings(number);
    // re-pinned from `E0450` or `E0180`: a value in the place of a carrier is an unsatisfied bound, `E0187` (§5.3.12)
    assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0187"], "{found:?}");
}

#[test]
fn a_handle_handed_back_as_a_value_is_e0112() {
    // §3 rule 7 (P2.9): a reference handed back as a value of a type with `Repr` is `E0112` at each place that gives it, the tail and
    // a `return` alike, and nothing else is said there
    for (function, count) in [
        ("fn f(a: Electrical) -> f64 { a }", 1),
        ("fn f(a: Electrical) -> f64 { return a; }", 1),
        ("fn f(a: Electrical) -> f64 { return { a }; }", 1),
        ("fn f(a: Electrical, k: bool) -> f64 { if k { a } else { 1.0 } }", 1),
        ("fn f(a: Electrical, k: bool) -> f64 { if k { return a; } a }", 2),
    ] {
        let found = CheckedSource::standard_model_findings(&format!("{function}\nmodule Top() {{ }}\n"));
        assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), vec!["E0112"; count], "{function}: {found:?}");
    }
    let kept = "fn f(a: Electrical) -> Electrical { a }\nfn g(a: Bit<f64>) -> f64 { a }\nmodule Top() { }\n";
    assert_eq!(CheckedSource::standard_model_findings(kept), [], "a reference as a reference, and the value a carrier holds");
}

#[test]
fn a_handle_returned_stored_or_written_is_e0133() {
    // GN-11 AC 2, D12, re-pinned by T282 (§3.1.5, §3.1.6) and by the conformance lane (§3 rule 7: a node returned as an `f64` is
    // `E0112`, `a_handle_handed_back_as_a_value_is_e0112`): a handle returned in a closure, stored in a
    // struct field, a tuple or array element, or written through is `E0133` naming the handle; passing it on, returning it as a
    // reference and binding it to a `let` keep it a reference. A closure may capture it (§1.5.14, §3 rule 7; PARA REVISAO, the
    // closure capture was refused before): one the function returns, itself, by a name or in a part of the result, carries it out
    // of its call, and so does one whose own value it is
    let tail = "module Top() { signal o: Electrical; }\nanalog for Top { v(o) +> call(o); }\n";
    for (function, how) in [
        ("struct Hold { n: f64 }\nfn pick(a: Electrical) -> f64 { let h = (a, 1.0); 1.0 }", "stored in a tuple element"),
        ("fn pick(a: Electrical) -> f64 { let h = [a, a]; 1.0 }", "stored in an array element"),
        ("fn pick(a: Electrical) -> f64 { let f = |x: f64| a; 1.0 }", "returned by a closure"),
        ("fn pick(a: Bit) -> bool { a = true; true }", "written through"),
        ("fn pick(a: Electrical) -> f64 { let h = ({ a }, 1.0); 1.0 }", "stored in a tuple element"),
    ] {
        let found = CheckedSource::standard_findings(&format!("{function}\nfn call(x: Electrical) -> f64 {{ pick(x) }}\n{tail}"));
        let e0133: Vec<&String> = found.iter().filter(|(code, _)| code == "E0133").map(|(_, message)| message).collect();
        assert!(e0133.iter().any(|message| message.contains(&format!("the handle `a` is {how}"))), "{function}: {found:?}");
    }
    // a discrete handle used as a value is its read (§3.1.6): every form of it is clean, and a node kept is not
    for function in [
        "fn pick(a: Bit) -> bool { let c = a; c }",
        "fn pick(a: Bit) -> bool { a }",
        "fn pick(a: Bit) -> bool { return a; }",
        "fn pick(a: Bit) -> bool { if true { a } else { !a } }",
        "fn pick(a: Bit) -> bool { a && true }",
        "fn pick(a: Bit) -> bool { let c = { a }; c }",
        "fn pick(a: Bit) -> bool { let c = match 1 { _ => a }; c }",
        "fn pick(a: Bit) -> bool { let h = (a, 1.0); h.0 }",
    ] {
        let found = CheckedSource::standard_findings(&format!("{function}\nmodule Top(in clk: Bit, out d: Bit = false) {{ }}\ndigital for Top {{ on clk.rise() {{ d <- pick(clk); }} }}\n"));
        assert!(found.iter().all(|(code, _)| code != "E0133"), "{function}: {found:?}");
    }
    for returned in [
        "fn pick(a: Electrical) -> fn(f64) -> f64 { |x: f64| x + v(a) }",
        "fn pick(a: Electrical) -> fn(f64) -> f64 { let f = |x: f64| x + v(a); return f; }",
        "fn pick(a: Electrical) -> fn(f64) -> f64 { let b = a; let f = |x: f64| x + v(b); |x: f64| f(x) }",
        "fn pick(a: Electrical) -> (fn(f64) -> f64, f64) { let f = |x: f64| x + v(a); (f, 1.0) }",
    ] {
        let found = CheckedSource::standard_findings(&format!("{returned}\nmodule Top() {{ signal o: Electrical; }}\nanalog for Top {{ let f = pick(o); v(o) +> 1.0; }}\n"));
        assert!(found.iter().any(|(code, message)| code == "E0133" && message.contains("returned in a closure that captures it")), "{returned}: {found:?}");
    }
    let passed = "fn level(a: Electrical) -> f64 { v(a) }\nfn call(a: Electrical) -> f64 { level(a) + level(a) }\n";
    assert_eq!(CheckedSource::standard_findings(&format!("{passed}{tail}")), []);
    // a node bound to a `let` or returned as a reference is kept a reference, in any value position that yields it
    for function in [
        "fn pick(a: Electrical) -> f64 { let b = a; v(b) }",
        "fn pick(a: Electrical) -> f64 { let c = { a }; v(c) }",
        "fn same(a: Electrical) -> Electrical { a }\nfn pick(a: Electrical) -> f64 { v(same(a)) }",
        "fn pick(a: Electrical) -> f64 { let f = |x: f64| x + v(a); f(1.0) }",
    ] {
        assert_eq!(CheckedSource::standard_findings(&format!("{function}\nfn call(x: Electrical) -> f64 {{ pick(x) }}\n{tail}")), [], "{function}");
    }
}

#[test]
fn a_closure_that_captures_a_node_goes_into_no_carrier() {
    // §3.1.5, §3 rule 6: a carrier holds no function (`E0112`), captured node or not, and a function commits to none (`E0121`)
    let carried = "module Top() { signal c: Bit = false; signal p: Electrical; signal f: Bit<fn(f64) -> f64> = |x: f64| x; }\ndigital for Top { on c.rise() { f <- |x: f64| x + v(p); } }\n";
    assert!(CheckedSource::standard_findings(carried).iter().any(|(code, _)| code == "E0112"), "{:?}", CheckedSource::standard_findings(carried));
    let committed = "fn keep(a: Electrical, f: Bit<fn(f64) -> f64>) -> f64 { f <- |x: f64| x + v(a); 1.0 }\nmodule Top() { }\n";
    assert!(CheckedSource::standard_findings(committed).iter().any(|(code, _)| code == "E0121"), "{:?}", CheckedSource::standard_findings(committed));
}

#[test]
fn a_carrier_method_call_follows_the_lookup_order() {
    // GN-10 / §3.1.7: a method called on a carrier is the carrier's own, then the `impl`s of its nature (inherent and
    // trait, a project nature or a prelude one, `impl Pulse` being `impl Pulse<bool>`), then the methods of the value read;
    // `self` of such an `impl` is a handle
    let clean = |src: &str| assert_eq!(CheckedSource::standard_findings(src), [], "{src}");
    // a trait impl and an inherent impl on a prelude nature
    clean("trait Describe { fn tag(self) -> f64; }\nimpl Describe for Thermal { fn tag(self) -> f64 { temp(self) } }\nmodule Top() { signal t: Thermal; signal o: Electrical; }\nanalog for Top { v(o) +> t.tag(); }\n");
    clean("nature Rail;\nimpl Potential<Voltage> for Rail {}\nimpl Rail { fn volts(self) -> f64 { v(self) } }\nmodule Top() { signal a: Rail; signal o: Electrical; }\nanalog for Top { v(o) +> a.volts(); }\n");
    // `impl Bit` is the carriers of `bool`, `impl Bit<f64>` the carriers of `f64`
    clean("nature Pulse<T: Repr = bool>;\nimpl<T: Repr> Discrete<T> for Pulse<T> {}\nimpl Pulse { fn flipped(self) -> bool { !self } }\nmodule Top() { signal c: Bit = false; signal p: Pulse = false; signal d: Bit = false; }\ndigital for Top { on c.rise() { d <- p.flipped(); } }\n");
    clean("nature Pulse<T: Repr = bool>;\nimpl<T: Repr> Discrete<T> for Pulse<T> {}\nimpl Pulse<f64> { fn doubled(self) -> f64 { self * 2.0 } }\nmodule Top() { signal s: Pulse<f64> = 1.0; signal d: Pulse<f64> = 1.0; }\ndigital for Top { on s.changed() { d <- s.doubled(); } }\n");
    let wrong_value = "nature Pulse<T: Repr = bool>;\nimpl<T: Repr> Discrete<T> for Pulse<T> {}\nimpl Pulse { fn flipped(self) -> bool { !self } }\nmodule Top() { signal s: Pulse<f64> = 1.0; signal d: Bit = false; }\ndigital for Top { on s.changed() { d <- s.flipped(); } }\n";
    assert!(!CheckedSource::standard_findings(wrong_value).is_empty(), "`impl Pulse` is not written for a carrier of `f64`");
    // the impl of the nature comes before the value's own method: the `abs` of `Pulse<f64>` below gives a `bool`, which `f64::abs` never does
    clean("nature Pulse<T: Repr = bool>;\nimpl<T: Repr> Discrete<T> for Pulse<T> {}\nimpl Pulse<f64> { fn abs(self) -> bool { true } }\nmodule Top() { signal s: Pulse<f64> = 1.0; signal d: Bit = false; }\ndigital for Top { on s.changed() { d <- s.abs(); } }\n");
    // with no impl, the value's method answers
    clean("module Top() { signal s: Bit<f64> = 1.0; signal d: Bit<f64> = 1.0; }\ndigital for Top { on s.changed() { d <- s.abs(); } }\n");
    // a project `prev` on a nature is legal (§3.1.3) and hides the carrier's own, which `Changes::prev(c)` still reaches
    let own = "nature Pulse<T: Repr = bool>;\nimpl<T: Repr> Discrete<T> for Pulse<T> {}\nimpl Pulse { fn prev(self) -> bool { true } }\nmodule Top() { signal c: Pulse = false; }\n";
    assert_eq!(GenericSources::standard_codes(own), Vec::<String>::new());
}

#[test]
fn solve_reading_functions_are_accepted_where_the_table_allows() {
    // GN-12 AC 1, D13: a function that probes a handle or reads the environment of the solve is solve-reading, and its
    // calls are accepted in `analog`, a reaction body, a body `let` and a value input
    let level = "fn level(a: Electrical) -> f64 { v(a) }\nfn clock() -> f64 { now() }\nfn through(a: Electrical) -> f64 { level(a) + clock() }\n";
    let in_analog = format!("{level}module Top() {{ signal o: Electrical; }}\nanalog for Top {{ v(o) +> through(o); }}\n");
    assert_eq!(CheckedSource::standard_findings(&in_analog), []);
    let in_let = format!("{level}module Top() {{ signal o: Electrical; let t = clock(); }}\nanalog for Top {{ v(o) +> t; }}\n");
    assert_eq!(CheckedSource::standard_findings(&in_let), []);
    let in_reaction = format!("{level}module Top() {{ signal c: Bit = false; signal d: Bit<f64> = 0.0; }}\ndigital for Top {{ on c.rise() {{ d <- clock(); }} }}\n");
    assert_eq!(CheckedSource::standard_findings(&in_reaction), []);
    let in_input = format!("{level}module Leaf(x: f64) -> f64 {{ x }}\nmodule Top() {{ let l = Leaf(clock()); }}\n");
    assert_eq!(CheckedSource::standard_findings(&in_input), []);
}

#[test]
fn a_solve_reading_call_in_a_const_context_is_e0122() {
    // GN-12 AC 2, D13: a const and a param default refuse a solve-reading call; it was `E0122` naming the function and its
    // class, and since spec-closure T213 it is the code of the position (Appendix B.2.1): the initializer of a `const` is
    // `E0188` (row 1), a param default `E0321` (row 7), the message naming the chain to `now`; a definition that reads the
    // solve keeps `E0336` (§8.2.5)
    let level = "fn level(a: Electrical) -> f64 { v(a) }\nfn clock() -> f64 { now() }\nfn viaclock() -> f64 { clock() }\n";
    for (item, code) in [
        ("const T0: f64 = clock();\nmodule Top() { let x = T0; }\n", "E0188"),
        ("const T0: f64 = viaclock();\nmodule Top() { let x = T0; }\n", "E0188"),
        ("module Top() { p: f64 = clock(); }\n", "E0321"),
    ] {
        let found = CheckedSource::standard_findings(&format!("{level}{item}"));
        assert!(found.iter().any(|(found, message)| found == code && message.contains("`now`") && (message.contains("`clock`") || message.contains("`viaclock`"))), "{item}: {found:?}");
        assert!(!found.iter().any(|(found, _)| found == "E0122"), "{item}: {found:?}");
    }
    // a function that reads nothing of the solve is pure, and a const may call it
    let pure = "fn double(x: f64) -> f64 { x * 2.0 }\nconst T0: f64 = double(1.0);\nmodule Top() { let x = T0; }\n";
    assert_eq!(CheckedSource::standard_findings(pure), []);
}

#[test]
fn a_nature_generic_handle_function_type_checks_and_records_its_nature() {
    // GN-11 AC 4, GN-10 AC 2: `fn f<N: Potential<Voltage>>(a: N)` types `a` as a handle of `N`: it is probed (`v(a)`,
    // `temp(a)`), a bound such as `W: Nature + Drive` is satisfied by the nature's trait `impl`, and the call's nature is
    // inferred from the carrier passed and recorded in its instantiation
    // `level` scales its probe, so it is a generic function and no probe function (NAME-03 AC 5)
    let probe = |nature: &str, bound: &str, probe: &str| format!("fn level<N: {bound}>(a: N) -> f64 {{ 1.0 * {probe} }}\nmodule Top() {{ signal t: {nature}; signal o: Electrical; }}\nanalog for Top {{ v(o) +> level(t); }}\n");
    let electrical = probe("Electrical", "Potential<Voltage>", "v(a)");
    let thermal = probe("Thermal", "Potential<Temperature>", "temp(a)");
    for (src, nature) in [(electrical, "Electrical"), (thermal, "Thermal")] {
        let design = Design::builder().source("top.msl", src.clone()).build();
        assert_eq!(CheckedSource::standard_findings(&src), [], "{src}");
        let types = Types::check(&design, "Top").unwrap_or_else(|found| panic!("{found:?}"));
        // the call of `level` (a call of std's generic functions is an instantiation too)
        let call = (0..design.expression_count()).map(|index| BodyExpressionId(index as u32)).find(|expr| types.instantiation(*expr).is_some_and(|found| design.declaration_data(found.item).name.as_ref().is_some_and(|name| name.text == "level"))).expect("a generic call");
        let instantiation = types.instantiation(call).expect("its instantiation");
        let GenericValue::Type(argument) = &instantiation.arguments[0] else { panic!("a type argument: {instantiation:?}") };
        assert_eq!(argument.name(&design), format!("node of nature {nature}"), "{src}");
    }
    let capability = "trait Drive { fn push(self) -> f64; }\nimpl Drive for Electrical { fn push(self) -> f64 { v(self) } }\nfn go<W: Nature + Drive>(a: W) -> f64 { a.push() }\nmodule Top() { signal o: Electrical; }\nanalog for Top { v(o) +> go(o); }\n";
    assert_eq!(CheckedSource::standard_findings(capability), []);
    let refused = "trait Drive { fn push(self) -> f64; }\nimpl Drive for Electrical { fn push(self) -> f64 { v(self) } }\nfn go<W: Nature + Drive>(a: W) -> f64 { 0.0 }\nmodule Top() { signal t: Thermal; signal o: Electrical; }\nanalog for Top { v(o) +> go(t); }\n";
    assert!(CheckedSource::standard_findings(refused).iter().any(|(code, _)| code == "E0187"), "{:?}", CheckedSource::standard_findings(refused));
    // a discrete carrier is a nature too: the call's nature is the carrier, not the value it reads
    let discrete = "fn tick<N: Nature>(a: N) -> f64 { 1.0 }\nmodule Top() { signal c: Bit = false; signal o: Electrical; }\nanalog for Top { v(o) +> tick(c); }\n";
    assert_eq!(CheckedSource::standard_findings(discrete), []);
}

#[test]
fn a_carrier_generic_over_its_value_type_is_a_handle() {
    // GN-11: `fn earlier<T: Repr>(a: Bit<T>) -> T` is a handle of a carrier whose value type is the parameter; `a.prev()` is a `T`
    let src = "fn earlier<T: Repr>(a: Bit<T>) -> T { a.prev() }\nmodule Top() { signal c: Bit<u8> = 0; signal d: Bit<u8> = 1; }\ndigital for Top { on c.changed() { d <- earlier(c); } }\n";
    assert_eq!(CheckedSource::standard_findings(src), []);
}

#[test]
fn a_let_bound_to_a_node_keeps_its_nature_for_a_probe() {
    // §6 rule 4, §8.2.8, §8.4.8: `let y = x; v(y)` probes `x` by the access of its nature, as `v(x)` does, in a plain module, through a
    // child placed by name and through a template; the flow access of the nature names its flow (`i(y, gnd)` as a target)
    let child = "module Dram(a: Electrical) { pub signal sn: Electrical; }\nanalog for Dram { i(a, gnd) +> v(a, gnd); }\n";
    for src in [
        "module Top() { signal x: Electrical; signal p: Electrical; }\nanalog for Top { let y = x; i(p, gnd) +> v(y) - 1.0; i(y, gnd) +> v(y); }".to_string(),
        format!("{child}module Top() {{ signal x: Electrical; let c0 = Dram(x); signal p: Electrical; }}\nanalog for Top {{ let y = c0.sn; i(p, gnd) +> v(y); }}"),
        format!("{child}module Bank<C: Fn(Electrical)>(a: Electrical) {{ cell: C; let c0 = cell(a); signal p: Electrical; }}\nanalog<C> for Bank<C> {{ let y = c0.sn; i(p, gnd) +> v(y); }}\nmodule Top() {{ signal x: Electrical; let bank = Bank::<_>(x) {{ cell: Dram {{ }} }}; }}"),
    ] {
        assert_eq!(CheckedSource::standard_findings(&src), Vec::<(String, String)>::new(), "{src}");
    }
}

#[test]
fn a_let_bound_to_a_node_is_a_contribution_target() {
    // §6 rule 4, §11: `v(y) +> 1.0` with `let y = x;` contributes to `x` as `v(x) +> 1.0` does, in a plain module and through a
    // template
    let child = "module Dram(a: Electrical) { pub signal sn: Electrical; }\nanalog for Dram { i(a, gnd) +> v(a, gnd); }\n";
    for src in [
        "module Top() { signal x: Electrical; }\nanalog for Top { let y = x; v(y) +> 1.0; }".to_string(),
        format!("{child}module Bank<C: Fn(Electrical)>(a: Electrical) {{ cell: C; let c0 = cell(a); }}\nanalog<C> for Bank<C> {{ let y = c0.sn; v(y) +> 1.0; }}\nmodule Top() {{ signal x: Electrical; let bank = Bank::<_>(x) {{ cell: Dram {{ }} }}; }}"),
    ] {
        assert_eq!(CheckedSource::standard_findings(&src), Vec::<(String, String)>::new(), "{src}");
    }
}

#[test]
fn an_access_a_let_bound_nodes_nature_lacks_is_refused_as_for_the_node() {
    // §6 rule 4, §6 rule 10, §11 rule 11: through `let y = t;` the access is judged on `t`'s nature as it is for `t` named
    // directly: `v(y)` on `Thermal` is `E0187`, and `i(y) +> ..` on a nature without `flow` is `E0413`
    let signal_flow = "struct Te; nature Th; impl Potential<Te> for Th { const UNITS: str = \"K\"; const ABSTOL: f64 = 1u; } fn te<N: Potential<Te>>(a: N, b: Option<N>) -> f64 { potential(a, b) }\n";
    for (direct, alias, code) in [
        ("i(p, gnd) +> v(t);", "let y = t; i(p, gnd) +> v(y);", "E0187"),
        ("i(s) +> 1.0;", "let y = s; i(y) +> 1.0;", "E0413"),
    ] {
        for statement in [direct, alias] {
            let src = format!("{signal_flow}module Top() {{ signal t: Thermal; signal s: Th; signal p: Electrical; }}\nanalog for Top {{ {statement} i(p, gnd) +> v(p); }}");
            let mut codes: Vec<String> = CheckedSource::standard_findings(&src).into_iter().map(|(code, _)| code).collect();
            codes.dedup();
            assert_eq!(codes, [code], "{statement}");
        }
    }
}

#[test]
fn parentheses_around_a_node_argument_name_the_node() {
    // §1.5 (a parenthesized expression is the expression), §6 rule 4: `v((x))`, `v((y))`, `v((c0.sn))` and `v((q)) +> ..` probe and
    // contribute as without the parentheses, in a plain module and through a template
    let child = "module Dram(a: Electrical) { pub signal sn: Electrical; }\nanalog for Dram { i(a, gnd) +> v(a, gnd); }\n";
    for src in [
        format!("{child}module Top() {{ signal x: Electrical; let c0 = Dram(x); signal p: Electrical; signal q: Electrical; }}\nanalog for Top {{ let y = x; i(p, gnd) +> v((x)) + v((y)) + v((c0.sn)) + v((x), (p)); v((q)) +> 1.0; }}"),
        format!("{child}module Bank<C: Fn(Electrical)>(a: Electrical) {{ cell: C; let c0 = cell(a); signal p: Electrical; }}\nanalog<C> for Bank<C> {{ let y = c0.sn; i(p, gnd) +> v((c0.sn)) + v((y)); }}\nmodule Top() {{ signal x: Electrical; let bank = Bank::<_>(x) {{ cell: Dram {{ }} }}; }}"),
    ] {
        assert_eq!(CheckedSource::standard_findings(&src), Vec::<(String, String)>::new(), "{src}");
    }
}

#[test]
fn a_node_chosen_by_the_run_is_e0133() {
    // §1.4.7 (user decision of 2026-11-24): an `if` or a `match` whose result is a node and whose choice reads a probe, a primitive
    // of the run or a variable whose value depends on the run chooses hardware at run time: `E0133` alone, naming the form and
    // what it reads, where the node it names makes structure: here the target of a contribution (re-pinned from the read `v(y)`, which
    // makes none and is accepted by the decision of 2026-12-24)
    for (statement, form) in [
        ("let y = if v(x) > 0.5 { x } else { p };", "an `if`"),
        ("let c = v(x) > 0.0; let y = if c { x } else { p };", "an `if`"),
        ("let c = 1.0; c = v(x); let y = if c > 0.5 { x } else { p };", "an `if`"),
        ("let y = { let s = v(x) > 0.0; if s { x } else { p } };", "an `if`"),
        ("let y = match n { 0 if v(x) > 0.0 => x, _ => p };", "a `match`"),
        ("let y = if now() > 1.0 { x } else { p };", "an `if`"),
    ] {
        let src = format!("module Top() {{ signal x: Electrical; signal p: Electrical; k: f64 = 1.0; n: u8 = 0; }}\nanalog for Top {{ {statement} i(y, gnd) +> v(p); }}");
        let found = CheckedSource::standard_findings(&src);
        assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0133"], "{statement}: {found:?}");
        assert!(found[0].1.starts_with(&format!("{form} whose result is a node chooses it by")), "{statement}: {found:?}");
    }
}

#[test]
fn a_name_of_a_node_the_run_chooses_is_read_and_makes_no_structure() {
    // §1.4.7, P2.4 (decision of 2026-12-24): the name of a node chosen by the run is read as the choice written in the probe is, by a
    // probe, through a second name, by a function and by an arm of another choice; one use that makes structure is `E0133` alone at the
    // choice, and so is a choice that assigns as it chooses, which a read of the name would run again
    let codes = |body: &str| {
        let src = format!("fn volts(n: Electrical) -> f64 {{ v(n) }}\nmodule Top() {{ signal x: Electrical; signal p: Electrical; }}\nanalog for Top {{ let y = if v(x) > 0.5 {{ x }} else {{ p }}; {body} }}");
        CheckedSource::standard_findings(&src).into_iter().map(|(code, _)| code).collect::<Vec<_>>()
    };
    for read in ["i(p, gnd) +> v(y);", "i(p, gnd) +> v(y, x);", "let z = y; i(p, gnd) +> v(z);", "i(p, gnd) +> volts(y);", "i(p, gnd) +> v(if v(p) > 1.0 { y } else { p });", ""] {
        assert_eq!(codes(read), Vec::<String>::new(), "{read}");
    }
    for structure in ["i(y, gnd) +> 1.0;", "v(y) +> 1.0;", "i(p, gnd) +> v(y); i(p, y) +> 1.0;", "let z = y; i(z, gnd) +> 1.0;"] {
        assert_eq!(codes(structure), ["E0133"], "{structure}");
    }
    let assigns = "module Top() { signal x: Electrical; signal p: Electrical; }\nanalog for Top { let s = false; let y = if { s = v(x) > 0.5; s } { x } else { p }; i(p, gnd) +> v(y); }";
    assert_eq!(CheckedSource::standard_findings(assigns).iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0133"]);
}

#[test]
fn a_cycle_of_node_connections_through_any_depth_of_reach_is_hardware() {
    // §8.2.14, §8.3.5 (finding 27): a node reached two or more levels deep (`p.c0.sn` through a template, `p.cells[1].sn` of a
    // generation, `p.mid.c0.sn` three levels deep) is a connection too: the cross pair and the self-connection type; a value
    // read the same way (`p.c0.cs` bound to a param) reads the open `let` itself, `E0332`
    let modules = "module Dram(a: Electrical) { pub cs: f64 = 1.0; pub signal sn: Electrical; }\nanalog for Dram { i(a, gnd) +> v(a, gnd); i(sn, gnd) +> v(sn, gnd); }\n\
                   module Bank<C: Fn(Electrical)>(a: Electrical) { cell: C; pub let c0 = cell(a); }\n\
                   module Row<C: Fn(Electrical)>(a: Electrical) { cell: C; for j in 0..2 { pub let cells = cell(a); } }\n\
                   module Plain(a: Electrical) { pub let c0 = Dram(a); }\nmodule Deep(a: Electrical) { pub let mid = Plain(a); }\n\
                   module VBank<C: Fn(Electrical)>(a: Electrical) { cell: C; g: f64; pub let c0 = cell(a); }\nanalog<C> for VBank<C> { i(a, gnd) +> v(a, gnd) * g; }\n";
    for top in [
        "module Top() { let p = Bank::<_>(q.c0.sn) { cell: Dram { } }; let q = Bank::<_>(p.c0.sn) { cell: Dram { } }; }",
        "module Top() { let p = Bank::<_>(p.c0.sn) { cell: Dram { } }; }",
        "module Top() { let p = Row::<_>(q.cells[1].sn) { cell: Dram { } }; let q = Row::<_>(p.cells[0].sn) { cell: Dram { } }; }",
        "module Top() { let p = Row::<_>(p.cells[1].sn) { cell: Dram { } }; }",
        "module Top() { let p = Deep(q.mid.c0.sn); let q = Deep(p.mid.c0.sn); }",
        "module Top() { let p = Deep(p.mid.c0.sn); }",
    ] {
        assert_eq!(CheckedSource::standard_findings(&format!("{modules}{top}")), Vec::<(String, String)>::new(), "{top}");
    }
    let value = CheckedSource::standard_findings(&format!("{modules}module Top() {{ signal x: Electrical; let p = VBank::<_>(x) {{ cell: Dram {{ }}, g: p.c0.cs }}; }}"));
    assert_eq!(value.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0332"], "{value:?}");
    assert!(value[0].1.contains("the `let` `p` reads its own name"), "{value:?}");
}

#[test]
fn a_let_assigned_only_values_of_elaboration_chooses_a_node() {
    // §1.4.7 (coordinator ruling, finding 26): a `let` is a constant when its initializer, every value assigned to it and every
    // condition around those fold at elaboration, so a choice by it is typed as the node; an assigned value or a condition
    // around an assignment that reads the run is `E0133` alone, naming the read
    let module = "module Top() { signal x: Electrical; signal p: Electrical; k: f64 = 1.0; sel: bool = false; }";
    for statement in [
        "let s = sel; s = !sel;",
        "let s = sel; if k > 0.5 { s = !s; }",
        "let s = sel; for j in 0..3 { s = !s; }",
        "let s = sel; let w = v(x); s = !s;",
        "let s = true; s = sel; s = !s;",
        "let s = sel; let c = { s = !s; s };",
    ] {
        let src = format!("{module}\nanalog for Top {{ {statement} let y = if s {{ x }} else {{ p }}; i(p, gnd) +> v(y); }}");
        assert_eq!(CheckedSource::standard_findings(&src), Vec::<(String, String)>::new(), "{statement}");
    }
    for (statement, read) in [
        ("let s = sel; s = v(x) > 0.5;", "it reads a probe"),
        ("let s = sel; if v(x) > 0.5 { s = !s; }", "it reads a probe in a condition around an assignment"),
        ("let s = sel; for j in 0..3 { if v(x) > 0.0 { break; } s = !s; }", "it reads a probe in a condition around an assignment"),
        ("let s = sel; s = now() > 1.0;", "it reads `now()`"),
        ("let t = v(x) > 0.5; let s = sel; s = t;", "it reads the variable `t`, whose value depends on the run: it reads a probe"),
    ] {
        // the node named is one end of a contribution; read by a probe alone it is accepted (decision of 2026-12-24)
        let src = format!("{module}\nanalog for Top {{ {statement} let y = if s {{ x }} else {{ p }}; i(y, gnd) +> v(p); }}");
        let found = CheckedSource::standard_findings(&src);
        assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0133"], "{statement}: {found:?}");
        assert!(found[0].1.contains(&format!("by the variable `s`, whose value depends on the run: {read}")), "{statement}: {found:?}");
    }
}

#[test]
fn a_node_chosen_at_elaboration_is_typed_as_the_node() {
    // §1.4.7 (user decision of 2026-11-24): a choice over params, constants, generation indexes and `let`s of those names the node
    // it folds to, whatever statements its arms hold: `if` and `match` over a param, a block, `gnd` in an arm, a `let` of a param,
    // at a probe, a target, a placement and an `Fn` bound
    let modules = "module R(a: Electrical, b: Electrical) { }\nanalog for R { i(a, b) +> v(a, b); }\n\
                   module H<C: Fn(Electrical, Electrical)>(a: Electrical) { cell: C; signal b: Electrical; k: f64 = 1.0; let c = cell(a, if k > 0.5 { b } else { gnd }); }\n";
    for (body, analog) in [
        ("", "i(p, gnd) +> v(if k > 0.5 { x } else { p });"),
        ("", "let y = match n { 0 => x, _ => p }; i(p, gnd) +> v(y);"),
        ("", "let y = { x }; i(p, gnd) +> v(y);"),
        ("", "v(if k > 0.5 { x } else { p }) +> 1.0;"),
        ("", "let y = if sel { let z = 1.0; x } else { p }; i(p, gnd) +> v(y);"),
        ("", "let y = if sel { x } else { let z = 1.0; p }; i(p, gnd) +> v(y);"),
        ("", "let y = match sel { true => { let z = 1.0; x }, false => p }; i(p, gnd) +> v(y);"),
        ("", "let y = { let s = sel; if s { x } else { p } }; i(p, gnd) +> v(y);"),
        ("", "let c = k * 2.0; let y = if c > 0.5 { x } else { p }; i(p, gnd) +> v(y);"),
        ("let r = R(x, if k > 0.5 { p } else { gnd });", ""),
        ("for j in 0..2 { let rr = R(x, if j == 0 { p } else { gnd }); }", ""),
        ("let h = H::<_>(x) { cell: R { } };", ""),
    ] {
        let src = format!("{modules}module Top() {{ signal x: Electrical; signal p: Electrical; k: f64 = 1.0; n: u8 = 0; sel: bool = false; {body} }}\nanalog for Top {{ {analog} }}");
        assert_eq!(CheckedSource::standard_findings(&src), Vec::<(String, String)>::new(), "{body}{analog}");
    }
}

#[test]
fn a_node_chosen_at_a_node_argument_is_e0133_alone() {
    // §1.4.7: an `if` written straight where it makes structure (a contribution target of either access, a placement's or an
    // `Fn` bound's connection) is `E0133` and nothing else; a probe read makes none, inside parentheses, as the second node
    // and through `potential` too, and is the probe of either arm
    let modules = "module R(a: Electrical, b: Electrical) { }\nanalog for R { i(a, b) +> v(a, b); }\n\
                   module H<C: Fn(Electrical, Electrical)>(a: Electrical) { cell: C; signal b: Electrical; let c = cell(a, if v(a) > 0.0 { a } else { b }); }\n";
    let choose = "if v(p) > 0.0 { x } else { p }";
    for (body, analog) in [
        ("", format!("v({choose}) +> 1.0;")),
        ("", format!("i({choose}) +> 1.0;")),
        ("let r = R(x, if v(x) > 0.0 { x } else { p });", String::new()),
        ("let h = H::<_>(x) { cell: R { } };", String::new()),
    ] {
        let src = format!("{modules}module Top() {{ signal x: Electrical; signal p: Electrical; k: f64 = 1.0; {body} }}\nanalog for Top {{ {analog} }}");
        let found = CheckedSource::standard_findings(&src);
        assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0133"], "{body}{analog}: {found:?}");
    }
    for read in [format!("v({choose})"), format!("v(({choose}))"), format!("v(x, {choose})"), format!("potential({choose})")] {
        let src = format!("module Top() {{ signal x: Electrical; signal p: Electrical; }}\nanalog for Top {{ i(p, gnd) +> {read}; }}");
        assert_eq!(CheckedSource::standard_findings(&src), Vec::<(String, String)>::new(), "{read}");
    }
}

#[test]
fn a_node_of_a_child_is_a_connection() {
    // §8.2.8, §8.1.10: a child's node, named directly or through a template, is connected to another placement like any node
    let modules = "module Dram(a: Electrical) { pub signal sn: Electrical; }\nanalog for Dram { i(a, gnd) +> v(a, gnd); }\nmodule Th(a: Electrical) { }\nanalog for Th { i(a, gnd) +> v(a, gnd); }\n";
    for top in [
        "module Top() { signal x: Electrical; let c0 = Dram(x); let th = Th(c0.sn); }",
        "module Bank<C: Fn(Electrical)>(a: Electrical) { cell: C; let c0 = cell(a); let th = Th(c0.sn); }\nmodule Top() { signal x: Electrical; let b = Bank::<_>(x) { cell: Dram { } }; }",
    ] {
        assert_eq!(CheckedSource::standard_findings(&format!("{modules}{top}")), Vec::<(String, String)>::new(), "{top}");
    }
}

#[test]
fn a_module_body_is_typed_in_any_order() {
    // §8.2 ("its items appear in any order; every name is visible in the whole body"): a `let` read before it is written is
    // typed where it is read, a placement, a node of a child and a value alike; two `let`s that read each other's values at the
    // value inputs of placements without a result read themselves, `E0332` (§8.2.16), and so do two value `let`s
    let modules = "module Dram(a: Electrical) { pub signal sn: Electrical; }\nanalog for Dram { i(a, gnd) +> v(a, gnd); }\nmodule Th(a: Electrical) { }\nanalog for Th { i(a, gnd) +> v(a, gnd); }\nmodule Gain(a: Electrical) { g: f64; pub k: f64 = 1.0; }\nanalog for Gain { i(a, gnd) +> v(a, gnd) * g * k; }\n";
    for top in [
        "module Top() { signal x: Electrical; let th = Th(c0.sn); let c0 = Dram(x); }",
        "module Top() { let a = b * 2.0; let b = k + 1.0; k: f64 = 1.0; signal p: Electrical; }\nanalog for Top { i(p, gnd) +> v(p) * a; }",
    ] {
        assert_eq!(CheckedSource::standard_findings(&format!("{modules}{top}")), Vec::<(String, String)>::new(), "{top}");
    }
    let through_placements = CheckedSource::standard_findings(&format!("{modules}module Top() {{ signal x: Electrical; let p = Gain(x) {{ g: q.k }}; let q = Gain(x) {{ g: p.k }}; }}"));
    assert_eq!(through_placements.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0332"], "{through_placements:?}");
    // re-pinned by CALL-06 AC 1: `g` is a param read in the block of `p`, so the cycle is named at the read, not through the
    // value input of `Gain` (`through other `let`s, p -> Gain -> Gain -> p`)
    assert!(through_placements[0].1.contains("the `let` `p` reads its own name (§8.2.16)"), "{through_placements:?}");
    let values = CheckedSource::standard_findings(&format!("{modules}module Top() {{ let a = b + 1.0; let b = a * 2.0; signal p: Electrical; }}\nanalog for Top {{ i(p, gnd) +> v(p) * a; }}"));
    assert_eq!(values.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0332"], "{values:?}");
}

#[test]
fn every_site_reads_a_body_let_written_later_as_one_written_before() {
    // §8.2 (finding 33, the class "a body `let` read before its text position"): every site where a name resolves to a module-body
    // `let` goes through one on-demand typing (`ModuleTyping::binding_type`), so the body written in either order gives the same
    // diagnostics. Each row: the site that reads `q`, the `let` of `q`, the codes both orders give.
    let modules = "module R(a: Electrical) { r: f64 = 1.0; }\nanalog for R { i(a, gnd) +> v(a, gnd) / r; }\n\
                   module Dram(a: Electrical) { pub signal sn: Electrical; pub k: f64 = 1.0; }\nanalog for Dram { i(a, gnd) +> v(a, gnd); }\n\
                   fn twice(y: f64) -> f64 { y * 2.0 }\n";
    let sites: [(&str, &str, &str, &[&str]); 16] = [
        ("callee, a closure", "let b = q(1.0);", "let q = |y: f64| y * 2.0;", &[]),
        ("callee, a value", "let b = q(1.0);", "let q = 2.0;", &["E0180"]),
        ("callee, an instance", "let b = q(x);", "let q = R(x);", &["E0333"]),
        ("callee, a template", "let b = q(x);", "let q = R { r: 2.0 };", &[]),
        ("callee, a function value", "let b = q(1.0);", "let q = twice;", &[]),
        ("operand", "let b = q + 1.0;", "let q = 2.0;", &[]),
        ("argument", "let b = twice(q);", "let q = 2.0;", &[]),
        ("`as` operand", "let b = q as i32;", "let q = 2.0;", &[]),
        ("condition", "let b = if q > 1.0 { 1.0 } else { 0.0 };", "let q = 2.0;", &[]),
        ("method receiver", "let b = q.abs();", "let q = -2.0;", &[]),
        ("index base", "let b = q[1];", "let q = [1.0, 2.0];", &[]),
        ("field receiver, a node", "let b = R(q.sn);", "let q = Dram(x);", &[]),
        ("field receiver, a param", "let b = q.k * 2.0;", "let q = Dram(x);", &[]),
        ("connection", "let b = R(q);", "let q = x;", &[]),
        ("template head through a choice", "let b = q(x);", "let q = if true { R { r: 2.0 } } else { R { r: 3.0 } };", &[]),
        ("parameter value", "let b = R(x) { r: q };", "let q = 2.0;", &[]),
    ];
    for (site, read, written, codes) in sites {
        let forward = CheckedSource::standard_findings(&format!("{modules}module Top() {{ signal x: Electrical; {written} {read} }}"));
        let reverse = CheckedSource::standard_findings(&format!("{modules}module Top() {{ signal x: Electrical; {read} {written} }}"));
        assert_eq!(forward.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), codes, "{site}, forward: {forward:?}");
        assert_eq!(reverse, forward, "{site}: the reverse order gives what the forward order gives");
    }
}

#[test]
fn a_cycle_of_node_connections_is_hardware() {
    // §8.2.14, §8.3.5 (coordinator ruling, finding 25): a node of an instance read at a connection is hardware, not a value, so
    // a cycle of such connections holds an unknown (the node) and types: a cross-coupled pair, an instance wired to its own node,
    // a ring of three, and the pair whose first placement reads the node of the second (finding 24)
    let modules = "module D2(a: Electrical) { pub signal sn: Electrical; }\nanalog for D2 { i(a, sn) +> v(a, sn); i(sn, gnd) +> v(sn, gnd); }\n";
    for top in [
        "module Top() { let p = D2(q.sn); let q = D2(p.sn); }",
        "module Top() { let p = D2(p.sn); }",
        "module Top() { let p = D2(r.sn); let q = D2(p.sn); let r = D2(q.sn); }",
        "module Top() { signal x: Electrical; let q = D2(p.sn); let p = D2(x); }",
        "module Top() { let p = D2((q.sn)); let q = D2((p.sn)); }",
        "module Bank(a: Electrical) { pub let c0 = D2(a); }\nmodule Top() { let b = Bank(b.c0.sn); }",
    ] {
        assert_eq!(CheckedSource::standard_findings(&format!("{modules}{top}")), Vec::<(String, String)>::new(), "{top}");
    }
}

#[test]
fn elab07_ac1_reference_discrete_carrier_param_stands_where_expected() {
    // ELAB-07 AC 1 (§3.1.6): a reference to a discrete carrier reads its value where no reference type is named: a `let` with
    // no written type is a `u8`, `id(a)` infers `T = u8`, operands and aggregates read
    let items = "fn id<T>(x: T) -> T { x }\n";
    for reaction in [
        "let c = a; let n: u8 = c; d <- n;",
        "let n: u8 = id(a); d <- n;",
        "d <- a + a;",
        "let pair = (a, a); let n: u8 = pair.0; d <- n;",
        "let list = [a, a]; let n: u8 = list[1]; d <- n;",
        "let held = Some(a); d <- held.unwrap_or(0);",
    ] {
        let src = format!("{items}module Top(in clk: Bit, in a: Bit<u8>, out d: Bit<u8> = 0) {{ }}\ndigital for Top {{ on clk.rise() {{ {reaction} }} }}\n");
        assert_eq!(CheckedSource::standard_findings(&src), [], "{reaction}");
    }
}

#[test]
fn elab07_ac2_position_names_reference_type_let_parameter_result() {
    // ELAB-07 AC 2 (§3.1.6): a `let`, a parameter and a result written with the reference type keep the reference, which is
    // then read, passed on, has carrier methods and is the target of a commit; a choice of references is one too
    let items = "fn same(c: Bit<u8>) -> Bit<u8> { c }\nfn pick(s: bool, c: Bit<u8>, e: Bit<u8>) -> Bit<u8> { if s { c } else { e } }\nfn seen(c: Bit<u8>) -> u8 { c.prev() }\n";
    for reaction in [
        "let c: Bit<u8> = a; d <- c;",
        "let c: Bit<u8> = a; d <- c.prev();",
        "let c: Bit<u8> = same(a); d <- seen(c);",
        "let c: Bit<u8> = d; c <- a;",
        "let c: Bit<u8> = if s { d } else { e }; c <- a;",
        "let c: Bit<u8> = pick(s, d, e); c <- a;",
    ] {
        let src = format!("{items}module Top(in clk: Bit, in s: Bit, in a: Bit<u8>, out d: Bit<u8> = 0, out e: Bit<u8> = 0) {{ }}\ndigital for Top {{ on clk.rise() {{ {reaction} }} }}\n");
        assert_eq!(CheckedSource::standard_findings(&src), [], "{reaction}");
    }
    // a reference is bound where it is declared, is never assigned, and a write through it keeps the rules of the carrier
    for (reaction, code) in [
        ("let c: Bit<u8> = a; c <- 1;", "E0222"),
        ("let c: Bit<u8>; d <- 1;", "E0133"),
        ("let c: Bit<u8> = d; c = 1;", "E0133"),
    ] {
        let src = format!("module Top(in clk: Bit, in a: Bit<u8>, out d: Bit<u8> = 0) {{ }}\ndigital for Top {{ on clk.rise() {{ {reaction} }} }}\n");
        let found = CheckedSource::standard_findings(&src);
        assert_eq!(found.iter().map(|(found, _)| found.as_str()).collect::<Vec<_>>(), [code], "{reaction}: {found:?}");
    }
}

#[test]
fn a_reference_through_a_match_a_method_and_an_early_return_names_its_carriers() {
    // T881 (C123, P2.8): the carriers a commit through the reference may write are those of each arm, of each `return` and of the
    // final expression of the function called, a guard and a `let` on the way
    let items = "fn early(n: u8, x: Bit<u8>, y: Bit<u8>) -> Bit<u8> { if n > 2 { return x; } let z: Bit<u8> = y; z }\n\
                 trait Picked { fn picked(self, n: u8, other: Bit<u8>) -> Bit<u8>; }\n\
                 impl Picked for Bit<u8> { fn picked(self, n: u8, other: Bit<u8>) -> Bit<u8> { match n { 0 => self, k if k > 2 => other, _ => return self } } }\n";
    let reacting = |body: &str| format!("{items}module Top(in clk: Bit, in n: Bit<u8>, in a: Bit<u8>, out d: Bit<u8> = 0, out e: Bit<u8> = 0) {{ }}\ndigital for Top {{ on clk.rise() {{ {body} }} }}\n");
    for body in [
        "let c: Bit<u8> = early(n, d, e); c <- 1;",
        "let c: Bit<u8> = early(n, early(n, d, e), d); c <- 1;",
        "let c: Bit<u8> = d.picked(n, e); c <- 1;",
        "let c: Bit<u8> = match n { 0 => d, k if k > 2 => e, _ => d }; c <- 1;",
    ] {
        assert_eq!(CheckedSource::standard_findings(&reacting(body)), [], "{body}");
    }
    // an `in` port one of them names is refused, once for each place that names it
    let found = CheckedSource::standard_findings(&reacting("let c: Bit<u8> = early(n, d, a); c <- 1;"));
    assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0222"], "{found:?}");
}

#[test]
fn elab07_ac3_event_read_bool_outside_guard_reaction_body() {
    // ELAB-07 AC 3 (§3.1.6, §13 rule 2): an `Event` is a `bool` in a guard and a reaction body, and `E0441` elsewhere
    let accepted = "module Top(in clk: Bit, in a: Bit, out d: Bit = false) { }\ndigital for Top { on clk.rise() { d <- a.rise(); } }\n";
    assert_eq!(CheckedSource::standard_findings(accepted), []);
    let outside = "fn fired(c: Bit) -> bool { c.rise() }\nmodule Top(in clk: Bit, out d: Bit = false) { }\ndigital for Top { on clk.rise() { d <- fired(clk); } }\n";
    let found = CheckedSource::standard_findings(outside);
    assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0441"], "{found:?}");
}

#[test]
fn elab11_ac1_none_some_n_written_parameter_type_option() {
    // ELAB-11 AC 1 (§3.2.10): `None` is written for an optional reference parameter as for any optional one (re-pinned from
    // `E0180`, finding 31), and so is `Some(a)`, the reference lifted (re-pinned from `E0180`: a node took it and a carrier did not);
    // `Some(1)` gives no reference
    let held = |argument: &str| {
        let src = format!("fn held(c: Bit<u8>?) -> u8 {{ 0 }}\nmodule Top(in clk: Bit, in a: Bit<u8>, out d: Bit<u8> = 0) {{ }}\ndigital for Top {{ on clk.rise() {{ d <- held({argument}); }} }}\n");
        CheckedSource::standard_findings(&src).into_iter().map(|(code, _)| code).collect::<Vec<_>>()
    };
    for argument in ["a", "Some(a)", "(Some(a))", "None", "(None)"] {
        assert_eq!(held(argument), Vec::<String>::new(), "{argument}");
    }
    for argument in ["1", "Some(1)", "Some(clk)"] {
        assert_eq!(held(argument), ["E0180"], "{argument}");
    }
}

#[test]
fn elab11_ac1_the_second_node_of_a_branch_is_written_as_an_option() {
    // ELAB-11 AC 1 (§3.2.10): the `b` of `limit`, of the other functions over a carrier, of a probe and of a function of the user
    // is an optional reference: named, left out, `None` or `Some(node)` (re-pinned from `E0180`, finding 31)
    let codes = |call: &str| {
        let source = format!("fn across(a: Electrical, b: Option<Electrical>) -> f64 {{ v(a, b) }}\nmodule Top() {{ signal a: Electrical; signal o: Electrical; }}\nanalog for Top {{ i(a) +> {call}; }}\n");
        CheckedSource::standard_findings(&source).into_iter().map(|(code, _)| code).collect::<Vec<_>>()
    };
    for (left_out, second) in [("limit(a, |new, old| new", ", b: "), ("ddt(a", ", "), ("delay(a, 1n", ", b: "), ("v(a", ", "), ("potential(a", ", "), ("across(a", ", ")] {
        assert_eq!(codes(&format!("{left_out})")), Vec::<String>::new(), "{left_out}");
        for written in ["o", "Some(o)", "(Some(o))", "None", "(None)"] {
            assert_eq!(codes(&format!("{left_out}{second}{written})")), Vec::<String>::new(), "{left_out}{second}{written}");
        }
    }
}

#[test]
fn elab11_ac2_such_parameter_bound_reference_lifted_lift_call() {
    // ELAB-11 AC 2: the parameter takes a reference, lifted, or is left out
    for call in ["held(a)", "held()"] {
        let src = format!("fn held(c: Bit<u8>?) -> u8 {{ 0 }}\nmodule Top(in clk: Bit, in a: Bit<u8>, out d: Bit<u8> = 0) {{ }}\ndigital for Top {{ on clk.rise() {{ d <- {call}; }} }}\n");
        assert_eq!(CheckedSource::standard_findings(&src), [], "{call}");
    }
}

#[test]
fn two_methods_of_one_name_are_each_judged_over_their_own_body() {
    // §3.1.5: `pick` of `Warm` keeps `self` twice in an array and `pick` of `Cool` once in a tuple: three `E0133`, each for the
    // body that holds the use
    let source = "nature Warm;\nimpl Potential<Temperature> for Warm {}\nnature Cool;\nimpl Potential<Temperature> for Cool {}\nimpl Warm { fn pick(self) -> f64 { let h = [self, self]; 1.0 } }\nimpl Cool { fn pick(self) -> f64 { let h = (self, 1.0); 1.0 } }\nmodule Top() { signal t: Warm; signal u: Cool; signal o: Electrical; }\nanalog for Top { v(o) +> t.pick() + u.pick(); }\n";
    let found = CheckedSource::standard_findings(source);
    let kept = |how: &str| found.iter().filter(|(code, message)| code == "E0133" && message.contains(how)).count();
    assert_eq!((kept("stored in an array element"), kept("stored in a tuple element")), (2, 1), "{found:?}");
}
