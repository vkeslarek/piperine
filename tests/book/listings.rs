//! The Rust listings of the Book: one file per device of the chapter "Writing a device", each a module of the `book`
//! target, so the code a chapter prints is code that compiled. The regions between `// listing <id>` and
//! `// end listing` of a file are the blocks the chapter prints (`listing_guard` holds the two to each other), and the
//! tests of `device_authoring` run the devices.

pub mod comparator;
pub mod counter;
pub mod diode;
pub mod flip_flop_by_hand;
pub mod flip_flop_with_attributes;
pub mod resistor_by_hand;
pub mod resistor_with_attributes;
