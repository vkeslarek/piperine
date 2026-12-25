//! The streams of a design (§19): a stream is global, so its fields have one type each at every site of the design.

use piperine_language_fixtures::checked::CheckedSource;
use piperine_language_fixtures::elaboration::SourceElaboration;

#[test]
fn strm01_ac2_two_sites_anywhere_design_write_one_stream() {
    // STRM-01 AC 2 (§19 rule 12): two modules write the stream `conv`. A field of one name and two types is `E0605`,
    // which names both sites
    let src = "module A(in clk: Bit) { }\ndigital for A { on clk.rise() { emit(\"conv\", x: 1.0); } }\n\
               module Top(in clk: Bit) { let a = A(clk); }\ndigital for Top { on clk.rise() { emit(\"conv\", x: true); } }";
    let found = CheckedSource::standard_expected_diagnostics(src);
    assert_eq!(CheckedSource::codes(&found), ["E0605"], "{found:?}");
    let diagnostic = &found[0].diagnostic;
    let other = diagnostic.secondary.first().map(|(span, _)| &src[span.start..span.end]);
    let mut sites = [Some(CheckedSource::snippet(src, &found[0])), other];
    sites.sort_unstable();
    assert_eq!(sites, [Some("1.0"), Some("true")], "{found:?}");

    // sites with disjoint field names are one stream, the union of their fields
    let disjoint = "module A(in clk: Bit) { }\ndigital for A { on clk.rise() { emit(\"conv\", x: 1.0); } }\n\
                    module Top(in clk: Bit) { let a = A(clk); }\ndigital for Top { on clk.rise() { emit(\"conv\", y: true); } }";
    CheckedSource::assert_standard_top_clean(disjoint, "Top");

    // a stream named by a parameter is known at elaboration, which judges it
    let given = "fn note(stream: str) { emit(stream, x: 1.0); }\n\
                 module Top(in clk: Bit) { }\ndigital for Top { on clk.rise() { note(\"conv\"); emit(\"conv\", x: true); } }";
    let errors = SourceElaboration::run(given, "Top").expect_err("a field of two types");
    assert_eq!(SourceElaboration::codes(&errors), ["E0605"], "{errors:?}");
}

#[test]
fn strm01_ac3_stream_name_identifiers_joined_by_dots_accept() {
    // STRM-01 AC 3 (§19 rule 16): identifiers joined by `.` are one flat name, a keyword among them; any other spelling is `E0607`, at the site
    let module = |name: &str| format!("module Top(in clk: Bit) {{ }}\ndigital for Top {{ on clk.rise() {{ emit(\"{name}\", x: 1.0); }} }}");
    for name in ["mylib.trace", "trace", "a.b_2._c", "module", "loop", "mylib.flip"] {
        CheckedSource::assert_standard_top_clean(&module(name), "Top");
    }
    for name in ["", "a-b", "a..b", ".a", "a.", "1st", "a b", "a[0]", "r#loop"] {
        let src = module(name);
        let found = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(CheckedSource::codes(&found), ["E0607"], "{name:?}: {found:?}");
    }

    // a name given by a parameter is judged where elaboration knows it
    let given = "fn note(stream: str) { emit(stream, x: 1.0); }\n\
                 module Top(in clk: Bit) { }\ndigital for Top { on clk.rise() { note(\"a-b\"); } }";
    let errors = SourceElaboration::run(given, "Top").expect_err("no stream name");
    assert_eq!(SourceElaboration::codes(&errors), ["E0607"], "{errors:?}");
}

#[test]
fn pos01_ac3_stream_name_emit_later_than_const_report() {
    // POS-01 AC 3 (B.2.1 row 5): a stream name chosen by a signal, written at the site or returned by a function, is `E0188` (re-pinned from `E0602`, finding 28)
    let chosen = "module Top(in clk: Bit) { signal k: Bit<u8> = 0; }\n\
                  digital for Top { on clk.rise() { emit(if k > 3 { \"a\" } else { \"b\" }, x: 1.0); } }";
    let returned = "fn pick(m: u8) -> str { if m > 3 { \"a\" } else { \"b\" } }\n\
                    module Top(in clk: Bit) { signal k: Bit<u8> = 0; }\ndigital for Top { on clk.rise() { emit(pick(k), x: 1.0); } }";
    for src in [chosen, returned] {
        let errors = SourceElaboration::run(src, "Top").expect_err("a stream name later than const");
        assert_eq!(SourceElaboration::codes(&errors), ["E0188"], "{src}: {errors:?}");
    }
}
