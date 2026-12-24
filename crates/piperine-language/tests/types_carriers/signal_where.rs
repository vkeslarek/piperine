//! The `where` of a signal in the checker (docs/spec part II §5.1.11, Appendix B.2.1 row 11): it reads the value being
//! committed, params and constants, is `bool`, and stands on one discrete carrier (`E0318` for anything else).

use piperine_language_fixtures::checked::CheckedSource;

/// The sources of the signal `where` rules.
struct WhereSource;

impl WhereSource {
    /// A constant of the file.
    const ITEMS: &str = "const LIMIT: u8 = 168;\n";

    /// A `Top` of one param and `body`.
    fn top(body: &str) -> String {
        format!("{}module Top() {{ skip: u8 = 3; {body} }}", Self::ITEMS)
    }

    /// The source is refused by `E0318` alone, once, at `at`.
    fn refused(body: &str, at: &str) {
        let src = Self::top(body);
        let found = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(CheckedSource::codes(&found), ["E0318"], "{:?}\n{src}", CheckedSource::messages(&found));
        assert_eq!(CheckedSource::snippet(&src, &found[0]), at, "{src}");
    }
}

#[test]
fn pos02_ac5_where_signal_reads_anything_but_committed_value() {
    // the committed value, a param, a constant and a body `let` of them
    for body in [
        "signal code: Bit<u8> = 0 where code <= 168;",
        "signal code: Bit<u8> = 0 where code <= LIMIT && code != skip;",
        "let top = skip + 1; signal code: Bit<u8> = 0 where code < top;",
        "signal gain: Bit<f64> = 0.0 where gain >= 0.0;",
    ] {
        let src = WhereSource::top(body);
        assert_eq!(CheckedSource::standard_outcome(&src), Vec::<(String, String)>::new(), "{src}");
    }
    // another carrier, directly or through a `let`, the carrier's own history, and the clock
    WhereSource::refused("signal other: Bit<u8> = 0; signal code: Bit<u8> = 0 where code <= other;", "code <= other");
    WhereSource::refused("signal other: Bit<u8> = 0; let held = other; signal code: Bit<u8> = 0 where code <= held;", "code <= held");
    WhereSource::refused("signal code: Bit<u8> = 0 where code >= code.prev();", "code >= code.prev()");
    WhereSource::refused("signal code: Bit<u8> = 0 where code == 0 || now() > 0.0;", "code == 0 || now() > 0.0");
    // a condition that is not `bool`
    WhereSource::refused("signal code: Bit<u8> = 0 where code;", "code");
    // a signal that is not one discrete carrier of a `bool`, an integer or an `f64`
    WhereSource::refused("signal n: Electrical where true;", "true");
    WhereSource::refused("signal m: [Bit<u8>; 2] = [0; 2] where true;", "true");
}

#[test]
fn chk01_ac7_signal_where_is_not_handed_to_an_instance() {
    // §5.1.11: the module that declares the signal drives it, so no commit escapes the check
    let child = "module Child(out q: Bit<u8> = 1) {}\n";
    let src = format!("{child}{}", WhereSource::top("signal code: Bit<u8> = 0 where code <= 168; let c = Child(code);"));
    let found = CheckedSource::standard_expected_diagnostics(&src);
    assert_eq!(CheckedSource::codes(&found), ["E0318"], "{:?}\n{src}", CheckedSource::messages(&found));
    assert_eq!(CheckedSource::snippet(&src, &found[0]), "code", "{src}");
    // `u8` has no `Default` (§3.3.4), and the refused `out` port was to give the first value: the refusal is the one diagnostic
    let src = format!("module Child(out q: Bit<u8> = 1) {{}}\n{}", WhereSource::top("signal code: Bit<u8> where code <= 168; let c = Child(code);"));
    let found = CheckedSource::standard_expected_diagnostics(&src);
    assert_eq!(CheckedSource::codes(&found), ["E0318"], "{:?}\n{src}", CheckedSource::messages(&found));
}
