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
