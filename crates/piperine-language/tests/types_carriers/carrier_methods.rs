//! Scope: the carrier methods `changed`, `prev`, `others` and `inflow` as ordinary functions of the lookup (part I §3.1.3,
//! §3.7.8): their names are free in any `impl`, and on a nature a function of one of them hides the carrier's own, which
//! stays reachable by path (`Changes::changed(x)`).

use piperine_language_fixtures::checked::CheckedSource;

#[test]
fn name06_ac5_function_named_changed_prev_others_inflow_declared() {
    let clean = |src: &str| assert_eq!(CheckedSource::standard_findings(src), [], "{src}");
    // a value type declares all four, and calls them
    clean("struct S { a: f64 }\nimpl S { fn changed(self) -> bool { true } fn prev(self) -> f64 { self.a } fn others(self) -> f64 { 1.0 } fn inflow(self) -> f64 { 2.0 } }\nmodule Top() { signal o: Electrical; }\nanalog for Top { let s = S { a: 1.0 }; let t = s.changed(); let u = s.prev(); v(o) +> s.others() + s.inflow() + u; }\n");
    // a trait of the project too, for a value type
    clean("trait Past { fn prev(self) -> f64; }\nimpl Past for f64 { fn prev(self) -> f64 { self } }\nmodule Top() { signal o: Electrical; }\nanalog for Top { let x: f64 = 2.0; v(o) +> x.prev(); }\n");
    // on a nature the function hides the carrier method: `prev` of a `Bit<f64>` is the carrier's `f64`, which a `Bit` cannot
    // take, and the function written here gives the `bool` it can
    let hidden = "nature Pulse<T: Repr = bool>;\nimpl<T: Repr> Discrete<T> for Pulse<T> {}\nimpl Pulse<f64> { fn prev(self) -> bool { true } }\nmodule Top() { signal s: Pulse<f64> = 1.0; signal d: Bit = false; }\ndigital for Top { on s.changed() { d <- s.prev(); } }\n";
    clean(hidden);
    let carrier_own = "nature Pulse<T: Repr = bool>;\nimpl<T: Repr> Discrete<T> for Pulse<T> {}\nmodule Top() { signal s: Pulse<f64> = 1.0; signal d: Bit = false; }\ndigital for Top { on s.changed() { d <- s.prev(); } }\n";
    assert!(!CheckedSource::standard_findings(carrier_own).is_empty(), "with no function of the name, `prev` is the carrier's `f64`");
    // the carrier's own stays callable by path
    clean("nature Pulse<T: Repr = bool>;\nimpl<T: Repr> Discrete<T> for Pulse<T> {}\nimpl Pulse<f64> { fn prev(self) -> bool { true } }\nmodule Top() { signal s: Pulse<f64> = 1.0; signal d: Pulse<f64> = 1.0; }\ndigital for Top { on s.changed() { d <- Changes::prev(s); } }\n");
    // a function named `changed` hides the event too, and the path form is the event
    clean("nature Pulse<T: Repr = bool>;\nimpl<T: Repr> Discrete<T> for Pulse<T> {}\nimpl Pulse<f64> { fn changed(self) -> bool { true } }\nmodule Top() { signal s: Pulse<f64> = 1.0; signal d: Bit = false; }\ndigital for Top { on Changes::changed(s) { d <- s.changed(); } }\n");
}

#[test]
fn name04_ac3_carrier_method_called_receiver_no_impl_report() {
    // a carrier method on a receiver with no impl of its trait is a code of its own, never a refusal: `changed` and `prev` on a
    // node `E0230` (a plain value has no such method, `E0161`: a value has no memory), `others` on a one-driver carrier `E0224`, `inflow` on what has no flow `E0243`, and any of
    // them on an array of carriers `E0211`
    let cases = [
        ("changed on a node", "module Top() { signal o: Electrical; }\nanalog for Top { let a = o.changed(); }\n", "E0230"),
        ("prev on a node", "module Top() { signal o: Electrical; }\nanalog for Top { let a = o.prev(); }\n", "E0230"),
        ("prev on a plain value", "module Top() { signal s: Bit<u8> = 0; }\ndigital for Top { on s.changed() { let x: u8 = 1; let a = x.prev(); } }\n", "E0161"),
        ("changed on a plain value", "module Top() { signal s: Bit<u8> = 0; }\ndigital for Top { on s.changed() { let x: u8 = 1; let a = x.changed(); } }\n", "E0161"),
        ("others on a one-driver carrier", "module Top() { signal s: Bit<u8> = 0; }\ndigital for Top { on s.changed() { let a = s.others(); } }\n", "E0224"),
        ("others on a plain value", "module Top() { signal s: Bit<u8> = 0; }\ndigital for Top { on s.changed() { let x: u8 = 1; let a = x.others(); } }\n", "E0161"),
        ("inflow on a signal", "module Top() { signal o: Electrical; }\nanalog for Top { let a = o.inflow(); }\n", "E0243"),
        ("inflow on a child's port", "module Child(p: Electrical) {}\nmodule Top() { signal o: Electrical; let c = Child(o); }\nanalog for Top { let a = c.p.inflow(); }\n", "E0243"),
        ("changed on an array of carriers", "module Top() { signal m: [Bit<u8>; 2] = [0; 2]; }\ndigital for Top { on m[0].changed() { let a = m.changed(); } }\n", "E0211"),
    ];
    for (what, source, code) in cases {
        let found = CheckedSource::standard_findings(source);
        assert!(found.iter().all(|(found_code, _)| found_code != "P0001"), "{what}: no refusal: {found:?}");
        assert!(found.iter().any(|(found_code, _)| found_code == code), "{what}: {code} in {found:?}");
        // the code comes from the one lookup, once: a nature without the impl is refused by the method's own row and by no other
        assert_eq!(found.iter().filter(|(found_code, _)| found_code == code).count(), 1, "{what}: {code} once in {found:?}");
    }
}

#[test]
fn a_carrier_method_on_a_nature_parameter_is_given_by_the_impls_its_bounds_reach() {
    // §3.7.8, §4 rules 8 and 11: `Resolve<X, V>: Discrete<V>`, so a bound `Resolve<Driven>` reaches the blanket
    // `impl<V, N: Discrete<V>> Changes<V> for N` and `impl<X, V, N: Resolve<X, V>> Shared<V> for N`: `prev`, `changed` and
    // `others` check through those impls and by no spelling of their names
    let nature = "pub nature Sda; impl Discrete<Driven> for Sda {}\nimpl Resolve<Driven> for Sda { fn resolve<const N: usize>(drives: [Driven; N]) -> Driven { Driven::strongest(drives) } }\n";
    let placed = |bounds: &str, port: &str, body: &str| format!("module M<W: {bounds}>({port}, in clk: Bit) {{}}\ndigital<W> for M<W> {{ on clk.rise() {{ {body} }} }}\n{nature}module Top() {{ signal n: Sda; signal c: Bit = false; let m = M(n, c); }}\n");
    for body in ["let x: Driven = w.prev();", "let x = w.changed();", "let x: Driven = w.others();"] {
        assert_eq!(CheckedSource::standard_findings(&placed("Nature + Resolve<Driven>", "w: W", body)), [], "{body}");
    }
    // `Nature` alone gives none of the three: a capability no bound of `W` gives is an unsatisfied bound, at the definition
    for body in ["let x: Driven = w.prev();", "let x = w.changed();", "let x: Driven = w.others();"] {
        let found = CheckedSource::standard_findings(&placed("Nature", "w: W", body));
        assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0187"], "{body}: {found:?}");
    }
    // a parameter bounded by `Discrete<V>` is a nature whose carriers hold a `V` (§4 rule 11): a port of it takes a direction
    // and `prev()` reads a `V`
    let discrete = "module M<W: Discrete<u8>>(in w: W, in clk: Bit) {}\ndigital<W> for M<W> { on clk.rise() { let x: u8 = w.prev(); } }\nnature Ub; impl Discrete<u8> for Ub {}\nmodule Top() { signal n: Ub = 3; signal c: Bit = false; let m = M(n, c); }\n";
    assert_eq!(CheckedSource::standard_findings(discrete), []);
    // the library's `Keeper` reads `changed()` and `others()` of its nature parameter through the same impls
    let keeper = format!("{}module Top() {{ signal n: TriBus; let k = Keeper(n); }}\n", nature.replace("Sda", "TriBus"));
    assert_eq!(CheckedSource::standard_findings(&keeper), []);
}

#[test]
fn a_carrier_method_on_a_param_is_looked_up_in_changes() {
    // §3.7.7, §5.3.1: the engine gives a param its impl of `Changes<V>` and nothing else, so `changed()` and `prev()` read its
    // history and `others()` is no method of its value
    let with = |body: &str| format!("module Top() {{ r: f64 = 1.0; signal s: Bit<u8> = 0; }}\ndigital for Top {{ on r.changed() {{ {body} }} }}\n");
    assert_eq!(CheckedSource::standard_findings(&with("let p: f64 = r.prev();")), []);
    let found = CheckedSource::standard_findings(&with("let p: f64 = r.others();"));
    assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0161"], "{found:?}");
}
