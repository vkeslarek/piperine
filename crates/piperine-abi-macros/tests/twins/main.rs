//! The attribute twins: each of six devices of the corpus (resistor, capacitor, diode, D flip-flop,
//! comparator, DAC) written again with the attributes of `piperine-abi-macros` and compared with its
//! hand-written fixture of `piperine-device-fixtures`. Two tests cover them all: the shapes are equal
//! entry by entry (origins aside: an attribute's origin is its own line), and for the same read bytes
//! the functions write the same bytes and partials and the reactions make the same commits.
//! A difference is reported, never normalised.

mod answers;
mod capacitor;
mod comparator;
mod converter;
mod diode;
mod flip_flop;
mod origin;
mod projection;
mod resistor;
mod twin_pair;

use twin_pair::TwinCatalogue;

#[test]
fn every_twin_has_the_shape_of_its_hand_written_form() {
    for pair in TwinCatalogue::all() {
        let twin = pair.twin_shape();
        assert!(twin.len() >= 5, "{} has pins, terms and a function", pair.name);
        assert_eq!(twin, pair.fixture_shape(), "the shape of the twin of {}", pair.name);
    }
}

#[test]
fn every_twin_answers_as_its_hand_written_form() {
    for pair in TwinCatalogue::all() {
        let (twin, fixture) = (pair.twin_answers(), pair.fixture_answers());
        assert!(!twin.is_empty(), "{} answers something", pair.name);
        assert_eq!(twin, fixture, "the answers of the twin of {}", pair.name);
    }
}

#[test]
fn every_twin_passes_the_partials_verifier() {
    for pair in TwinCatalogue::all() {
        pair.verify_partials();
    }
}

#[test]
fn an_entry_declared_by_attribute_has_the_origin_of_its_declaration() {
    for pair in TwinCatalogue::all() {
        let readings = pair.twin_origins();
        assert!(readings.len() >= 5, "{} has entries", pair.name);
        for reading in readings {
            let place = format!("{} {} at `{}`", pair.name, reading.entry, reading.identifier);
            assert!(reading.file.ends_with(&format!("tests/twins/{}.rs", pair.source)), "{place}: the origin names its own file, not `{}`", reading.file);
            assert!(!reading.identifier.is_empty(), "{place}: the origin points at a name");
            if reading.entry.starts_with("function") || reading.entry.starts_with("reaction") {
                assert_eq!((reading.before.as_str(), reading.next), ("fn", '('), "{place}: a function or a reaction is declared at its method");
            } else {
                assert_eq!(reading.next, ':', "{place}: a pin, term or crossing is declared at its field");
            }
        }
    }
}
