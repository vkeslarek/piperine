//! The record leaves of `std` (§3.2.13, §22.9.1): `RecordValue` is implemented for the numbers, `bool` and `str` by impls
//! of `std/records.msl`, and structurally (P1.12) for a tuple, an array, a struct and an enum whose parts have it, with
//! no `#[derive]`.

use piperine_language_fixtures::checked::CheckedSource;

/// One `emit` of a field, in a reaction of a module `Top`, over the embedded standard library.
struct RecordField;

impl RecordField {
    /// The codes of checking `emit("trace", field: <value>)` where the items are `items`.
    fn codes(items: &str, value: &str) -> Vec<String> {
        let src = format!("{items}\nmodule Top(in clk: Bit) {{ }}\ndigital for Top {{ on clk.rise() {{ emit(\"trace\", field: {value}); }} }}\n");
        CheckedSource::standard_outcome(&src).into_iter().map(|(code, _)| code).collect()
    }
}

#[test]
fn name03_ac3_tuple_array_struct_enum_has_part_implementing() {
    let items = "struct Pair { a: u8, b: str }\nenum Mode { Idle, Busy(str) }\n";
    for value in ["(1u8, \"text\")", "[\"a\", \"b\"]", "Some(\"a\")", "Pair { a: 1u8, b: \"x\" }", "Mode::Busy(\"x\")", "Mode::Idle", "true", "1.5", "\"t\""] {
        assert_eq!(RecordField::codes(items, value), Vec::<String>::new(), "`{value}` is a record field");
    }
    assert_eq!(RecordField::codes(items, "()"), ["E0606"], "`()` alone is no field");
}
