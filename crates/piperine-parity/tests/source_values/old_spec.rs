//! The tables of the old spec run from source: each expression is computed in a param default and in a reaction, and both
//! commit the value of the table. The models are `tests/old_spec/*.msl`.
#![cfg(unix)]

use piperine_parity::source::widths::ValueBytes;
use piperine_parity::source::run::SourceRun;

/// The model files of `tests/old_spec/`.
const OLD_SPEC: SourceRun = SourceRun::in_directory("tests/old_spec");

/// A table of the old spec as a model holds it.
struct OldSpecTable;

impl OldSpecTable {
    /// Each row of `rows`, `(name, value)`: `k_<name>` (the param default) and `c_<name>` (the reaction) of `file` commit the
    /// value, in two's complement over the carrier's own bytes.
    fn assert(file: &str, rows: &[(&str, i128)]) {
        let names: Vec<String> = rows.iter().flat_map(|(name, _)| [format!("k_{name}"), format!("c_{name}")]).collect();
        let borrowed: Vec<&str> = names.iter().map(String::as_str).collect();
        let committed = OLD_SPEC.first_commits(file, &borrowed);
        for (position, (name, got)) in names.iter().zip(&committed).enumerate() {
            let wanted = rows[position / 2].1;
            assert_eq!(*got, ValueBytes::of_pattern(wanted as u128, got.len()), "{name} holds {wanted}");
        }
    }
}

#[test]
fn proof03_ac1_reaction_param_default_compute_5000_7_u10() {
    // PROOF-03 AC 1 (G4)
    OldSpecTable::assert(
        "casts.msl",
        &[
            ("over", 1023),
            ("below", 0),
            ("nan", 0),
            ("floor", -128),
            ("huge", 9223372036854775807),
            ("half", 0),
            ("cut", 44),
            ("wrapped", 15),
            ("extended", -1),
        ],
    );
}

#[test]
fn proof03_ac2_reaction_param_default_compute_1u8_9_200u8() {
    // PROOF-03 AC 2 (G5)
    OldSpecTable::assert(
        "shifts.msl",
        &[
            ("left", 0),
            ("right", 0),
            ("negative", -1),
            ("positive", 0),
            ("far", 0),
        ],
    );
}
