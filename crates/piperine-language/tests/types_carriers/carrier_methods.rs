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
    let hidden = "impl Bit<f64> { fn prev(self) -> bool { true } }\nmodule Top() { signal s: Bit<f64> = 1.0; signal d: Bit = false; }\ndigital for Top { on s.changed() { d <- s.prev(); } }\n";
    clean(hidden);
    let carrier_own = "module Top() { signal s: Bit<f64> = 1.0; signal d: Bit = false; }\ndigital for Top { on s.changed() { d <- s.prev(); } }\n";
    assert!(!CheckedSource::standard_findings(carrier_own).is_empty(), "with no function of the name, `prev` is the carrier's `f64`");
    // the carrier's own stays callable by path
    clean("impl Bit<f64> { fn prev(self) -> bool { true } }\nmodule Top() { signal s: Bit<f64> = 1.0; signal d: Bit<f64> = 1.0; }\ndigital for Top { on s.changed() { d <- Changes::prev(s); } }\n");
    // a function named `changed` hides the event too, and the path form is the event
    clean("impl Bit<f64> { fn changed(self) -> bool { true } }\nmodule Top() { signal s: Bit<f64> = 1.0; signal d: Bit = false; }\ndigital for Top { on Changes::changed(s) { d <- s.changed(); } }\n");
}
