//! The Book, chapter by chapter, run through `piperine::`: each chapter's models
//! run through `Project` and `Session`, a model the Book shows refused is asserted refused with the codes and messages
//! the tool gives, and the two guards read the Book's text itself: `inventory_guard` (every block has one row of
//! `tests/book/inventory.tsv`) and `claims_guard` (every sentence that states a value or an outcome has a row).
//! One module per chapter; the support modules the chapters share are declared once, here. The files under
//! `tests/book/listings/` are the Rust listings of the Book: each is a module of this target, so a listing the Book
//! prints is a region of a file that compiled (`listing_guard` holds the two to each other).

#[path = "support"]
mod support {
    pub mod book;
    pub mod chapter;
    pub mod decisions;
    pub mod faulty;
    pub mod firmware;
    pub mod followed;
    pub mod gaps;
    pub mod inventory;
    pub mod manifests;
    pub mod model;
    pub mod printed;
    pub mod records;
    pub mod refusal;
    pub mod rust_listing;
    pub mod sampler;
    pub mod shape_text;
    pub mod spies;
    pub mod standard_library;
    pub mod value_file;
}

mod abi;
mod abi_msl_rows;
mod abi_reference;
mod abi_structures;
mod analog;
mod cheat_sheet;
mod claims_guard;
mod cli;
mod compiler;
mod core_std;
mod device_authoring;
mod digital;
mod errors;
mod generics;
mod host;
mod inventory_guard;
mod language;
mod listing_guard;
mod listings;
mod mcu_buses;
mod mcu_first;
mod mcu_measure;
mod mcu_targets;
mod mcu_time;
mod mixed_design;
mod modules;
mod moves;
mod natures;
mod packages;
mod pom;
mod references;
mod rubric;
mod simulation;
mod sizing;
mod solver;
mod spice_bipolar;
mod spice_bsim;
mod spice_bsim_family;
mod spice_diode;
mod spice_gummel_poon;
mod spice_jfet;
mod spice_library;
mod spice_lines;
mod spice_mos;
mod spice_passive;
mod spice_reference;
mod spice_soi;
mod spice_sources;
mod structure;
mod types;
mod values;
mod welcome;
