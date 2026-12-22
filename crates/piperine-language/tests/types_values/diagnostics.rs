//! The code a form the specification forbids is refused with (§0.3): the spec's own, never `P0001`.

use piperine_language_fixtures::checked::CheckedSource;
use piperine_language_fixtures::pom::PomSource;

#[test]
fn diag02_ac2_form_spec_forbids_written_report_spec_s() {
    // DIAG-02 AC 2 (the six forms of CD-81 and those of CD-83): each is one diagnostic with the code of its rule
    for (src, code) in [
        ("module Top() { p: u8 = u8::NOPE; }", "E0161"),
        ("module Top() { } analog for Top { let a = 1.0; let y = a & a; }", "E0180"),
        ("module Top() { } analog for Top { let a = 1.0; let y = a << 2; }", "E0180"),
        ("module Top() { } analog for Top { let b = [0u8; 4]; b[1..3] = [1, 2]; }", "E0183"),
        ("fn f(x: UInt<{0 - 1}>) -> f64 { 1.0 } module Top() { } analog for Top { let y = f(0); }", "E0103"),
        ("fn f(x: UInt<true>) -> f64 { 1.0 } module Top() { } analog for Top { let y = f(0); }", "E0103"),
        ("module Top() { } analog for Top { let a = [1u8, 2u8, 3u8]; let y = match a { [x, .., z, ..] => x, _ => 0 }; }", "E0184"),
        ("module Top() { } analog for Top { let y = gnd.inflow(); }", "E0243"),
        ("module R(a: Electrical = 0.0) { } module Top() { }", "E0311"),
    ] {
        let found = CheckedSource::standard_findings(src);
        assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), [code], "{src}: {found:?}");
    }
    // a bundle as the value type of a nature is refused with the code of a bundle used as a value
    let design = PomSource::with_core("struct Inner { out a: bool }\nnature N2;\nimpl Discrete<Inner> for N2 {}\nmodule Top() { }\n");
    let codes = PomSource::codes(&design);
    assert!(codes.iter().any(|code| code == "E0264") && codes.iter().all(|code| code != "P0001"), "{codes:?}");
}
