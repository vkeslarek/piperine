//! Who drives a carrier (docs/spec part III §8.2.10, the ownership table): the module that may define or commit it (`E0222`), a
//! definition and a commit of one carrier (`E0221`), the port a direction may be written on (`E0310`) and the port an initial value
//! may be written on (`E0311`, `E0264`), and an `in` port's written `= value` against a connection (`W0301`). Every source
//! is a design of `Top` over the embedded standard library.

use piperine_language::pom::Design;
use piperine_language::types::Types;
use piperine_language_fixtures::checked::CheckedSource;

/// The sources of the drive rules.
struct DriveSource;

impl DriveSource {
    /// A resolved nature `Total` that sums `f64` drives, and a module with a signal of one driver.
    const ITEMS: &str = "nature Total; impl Discrete<f64> for Total {}\nimpl Resolve<f64> for Total { fn resolve<const N: usize>(d: [f64; N]) -> f64 { d.iter().sum() } }\nmodule Child() { pub signal q: Bit = false; }\n";

    /// The items, a `Top` of `ports` and `body`, and its `digital` block of `reaction`.
    fn top(ports: &str, body: &str, reaction: &str) -> String {
        format!("{}module Top({ports}) {{ {body} }}\ndigital for Top {{ on at(1n) {{ {reaction} }} }}", Self::ITEMS)
    }

    /// The source is refused by `code` alone, once, at `at`; the message.
    fn refused(src: &str, code: &str, at: &str) -> String {
        let found = CheckedSource::standard_expected_diagnostics(src);
        assert_eq!(CheckedSource::codes(&found), [code], "{:?}\n{src}", CheckedSource::messages(&found));
        assert_eq!(CheckedSource::snippet(src, &found[0]), at, "{src}");
        found[0].diagnostic.message.clone()
    }
}

#[test]
fn own01_ac1_module_defines_commits_carrier_does_not_drive() {
    // each row of the table whose driver is not this module: a definition and a commit are each `E0222` at the place, and the
    // message names what the place is
    let ports = "in a: Bit, in w: [Bit; 2], out q: Bit = false";
    for (body, place, value, why) in [
        ("", "a", "true", "an `in` port: a module never writes its own input (§5.2.5)"),
        ("", "w[0]", "true", "an `in` port: a module never writes its own input (§5.2.5)"),
        ("signal n: Electrical;", "n", "1.0", "a node, not a discrete carrier"),
        ("signal n: [Electrical; 2];", "n[0]", "1.0", "a node, not a discrete carrier"),
        ("k: f64 = 1.0;", "k", "2.0", "a param"),
        ("let c = Child();", "c.q", "true", "a carrier of an instance"),
    ] {
        let defined = DriveSource::refused(&DriveSource::top(ports, &format!("{body} {place} = {value};"), ""), "E0222", place);
        assert!(defined.contains("the target of a definition is") && defined.contains(why), "{place}: {defined}");
        let committed = DriveSource::refused(&DriveSource::top(ports, body, &format!("{place} <- {value};")), "E0222", place);
        assert!(committed.contains("the target of a commit is") && committed.contains(why), "{place}: {committed}");
    }
    // the rows this module drives: an `out` port, a signal, an element of one, and a resolved port
    for (place, value) in [("q", "true"), ("s", "true"), ("m[1]", "true"), ("t", "1.0")] {
        let src = DriveSource::top("out q: Bit = false, t: Total = 0.0", "signal s: Bit = false; signal m: [Bit; 2] = [false; 2];", &format!("{place} <- {value};"));
        assert_eq!(CheckedSource::standard_outcome(&src), Vec::<(String, String)>::new(), "{src}");
    }
}

#[test]
fn own01_ac2_one_carrier_driven_both_definitions_commits_report() {
    // one carrier, one element of an array, and this module's one drive of a resolved carrier (§5.2.4)
    for (ports, body, place, value, words) in [
        ("", "signal s: Bit; s = true;", "s", "false", "`s` has a definition and a commit in one module"),
        ("", "signal m: [Bit; 2] = [false; 2]; m[1] = true after 1n;", "m[1]", "false", "`m` has a definition and a commit of one element in one module"),
        ("t: Total", "t = 1.0;", "t", "2.0", "`t` has a definition and a commit in one module"),
    ] {
        let message = DriveSource::refused(&DriveSource::top(ports, body, &format!("{place} <- {value};")), "E0221", place);
        assert!(message.contains(words), "{message}");
    }
    // two elements are two carriers: one defined, the other committed
    let src = DriveSource::top("", "signal m: [Bit; 2] = [false; 2]; m[0] = true after 1n;", "m[1] <- true;");
    assert_eq!(CheckedSource::standard_outcome(&src), Vec::<(String, String)>::new(), "{src}");
}

#[test]
fn own01_ac4_direction_written_port_no_one_driver_port() {
    // a direction says who drives a one-driver port: on any other port it is `E0310` at the type
    for direction in ["in", "out"] {
        for (ty, words) in [
            ("Electrical", "a port of a continuous nature takes no direction (§8.1.5)"),
            ("[Electrical; 2]", "a port of a continuous nature takes no direction (§8.1.5)"),
            ("Total", "a port of a resolved nature takes no direction: its drives are combined by `resolve` (§8.1.5)"),
        ] {
            let message = DriveSource::refused(&DriveSource::top(&format!("{direction} x: {ty}"), "", ""), "E0310", ty);
            assert_eq!(message, words, "{direction} x: {ty}");
        }
    }
    // and a one-driver port has one
    for ty in ["Bit", "[Bit; 2]"] {
        let message = DriveSource::refused(&DriveSource::top(&format!("x: {ty}"), "", ""), "E0310", ty);
        assert_eq!(message, "a port of a discrete nature takes `in` or `out` (§8.1.5)");
    }
}

#[test]
fn own02_ac7_value_written_port_continuous_nature_value_input() {
    // §8.1.7: `= value` is a first commit, and a node port and a value input have none
    let node = "a port of a continuous nature takes no initial value: the module that declares the node gives it (§8.1.7)";
    for (port, value) in [("x: Electrical = 1.0", "1.0"), ("x: [Electrical; 2] = [1.0, 2.0]", "[1.0, 2.0]")] {
        assert_eq!(DriveSource::refused(&DriveSource::top(port, "", ""), "E0311", value), node, "{port}");
    }
    // a module is judged where a placement reaches it
    let operand = "module Twice(x: f64 = 1.0) -> f64 { 2.0 * x }\nmodule Top() { }\nanalog for Top { let y = Twice(2.0); }\n";
    assert_eq!(DriveSource::refused(operand, "E0311", "1.0"), "a value input takes no initial value (§8.1.7)");
    // a bundle port has no value to start: each field's comes from its driver (§7 rule 10)
    let bundle = "struct Pair { out a: Bit, out b: Bit }\nmodule Give(p: Pair = 0) { p.a = false; p.b = true; }\nmodule Top() { }\n";
    // the resolution of bundles reports it, so the source does not resolve far enough for a check
    let design = Design::builder().source("top.msl", bundle).build();
    let codes: Vec<String> = design.diagnostics().iter().map(|d| d.diagnostic.code.to_string()).collect();
    assert_eq!(codes, ["E0264"], "{bundle}");
    // the ports that do take one
    for port in ["out x: Bit = true", "in x: Bit = true", "x: Total = 1.0"] {
        let src = DriveSource::top(port, "", "");
        assert_eq!(CheckedSource::standard_outcome(&src), Vec::<(String, String)>::new(), "{src}");
    }
}

#[test]
fn own02_ac5_port_has_value_instance_connects_connection_give() {
    // §8.1.7: the connection gives the value and the written one is discarded, which is the warning `W0301` naming the port,
    // at the connection; a port with no `= value` and a port nothing connects (the top) are not warned about
    let child = "module Child(in gate: Bit = false, in other: Bit) { }";
    let src = format!("{child}\nmodule Top(in s: Bit = true) {{ let c = Child(s, s); }}");
    let design = CheckedSource::standard_design_of(&src);
    let types = Types::check(&design, "Top").unwrap_or_else(|d| panic!("{:?}", CheckedSource::messages(&d)));
    let warnings = types.warnings();
    assert_eq!(CheckedSource::codes(warnings), ["W0301"], "{:?}", CheckedSource::messages(warnings));
    assert!(warnings[0].diagnostic.message.contains("`gate`"), "{}", warnings[0].diagnostic.message);
    assert_eq!(CheckedSource::snippet(&src, &warnings[0]), "s");
    assert_eq!(warnings[0].diagnostic.span().start, src.find("Child(s,").expect("the placement") + "Child(".len());
}
