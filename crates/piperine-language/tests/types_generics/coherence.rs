//! A derive is an `impl` of its trait for the type (Appendix H.8 rule 6), so one beside a written `impl` of the same trait is the overlap of
//! §3.7.6: `E0187` at the written `impl`, in whichever order the two are written.

use piperine_language_fixtures::generic_sources::GenericSources;

/// `#[derive(Default)]` and a written `impl Default`, and `#[derive(PartialEq)]` and a written `impl PartialEq`, are `E0187`
/// at the written `impl` in both declaration orders; a written `impl` of a trait the type does not derive, and one of another `Rhs`, are not.
#[test]
fn a_derive_and_a_written_impl_overlap() {
    let defined = "#[derive(Repr)] struct Q { x: f64 }\nimpl Default for Q { fn default() -> Q { Q { x: 4.0 } } }\n";
    let derive_default = "#[derive(Repr, Default)] struct S(Q);\n";
    let written_default = "impl Default for S { fn default() -> S { S(Q { x: 9.0 }) } }\n";
    for (first, second) in [(derive_default, written_default), (written_default, derive_default)] {
        let found = GenericSources::standard_found(&format!("{defined}{first}{second}"));
        assert_eq!(GenericSources::codes_of(&found), ["E0187"], "{first}{second}");
        assert!(found[0].diagnostic.message.contains("Default") && found[0].diagnostic.message.contains("derive"), "{}", found[0].diagnostic.message);
    }
    let derive_equal = "#[derive(Repr, PartialEq)] struct P { x: u8 }\n";
    let written_equal = "impl PartialEq for P { fn eq(self, other: P) -> bool { self.x == other.x } fn ne(self, other: P) -> bool { self.x != other.x } }\n";
    for (first, second) in [(derive_equal, written_equal), (written_equal, derive_equal)] {
        assert_eq!(GenericSources::standard_codes(&format!("{first}{second}")), ["E0187"], "{first}{second}");
    }
    // no derive of the trait, or a `Rhs` the derive does not give: no overlap
    let plain = "#[derive(Repr)] struct P { x: u8 }\n";
    assert_eq!(GenericSources::standard_codes(&format!("{plain}{written_equal}")), Vec::<String>::new());
    let other_rhs = "impl PartialEq<u8> for P { fn eq(self, other: u8) -> bool { self.x == other } fn ne(self, other: u8) -> bool { self.x != other } }\n";
    assert_eq!(GenericSources::standard_codes(&format!("{derive_equal}{other_rhs}")), Vec::<String>::new());
}

/// A derive on a generic type is an `impl` for its instances, so an `impl` for one of them is the overlap; for another `Rhs` it is not.
#[test]
fn a_derive_on_a_generic_type_overlaps_an_impl_for_one_instance() {
    let derived = "#[derive(PartialEq)] struct G<T> { t: T }\n";
    let written = |rhs: &str, of: &str| format!("{derived}impl PartialEq{rhs} for G<f32> {{ fn eq(self, other: {of}) -> bool {{ true }} fn ne(self, other: {of}) -> bool {{ false }} }}\n");
    assert_eq!(GenericSources::standard_codes(&written("", "G<f32>")), ["E0187"]);
    assert_eq!(GenericSources::standard_codes(&written("<u8>", "u8")), Vec::<String>::new());
}
