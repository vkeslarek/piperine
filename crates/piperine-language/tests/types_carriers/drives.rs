//! The drives a placement gives a port: an `in` port's written `= value` against a connection (§8.1.7, `W0301`).

use piperine_language::types::Types;
use piperine_language_fixtures::checked::CheckedSource;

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
