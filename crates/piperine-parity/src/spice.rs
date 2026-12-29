//! The parity of the SPICE model library `std::spice` with ngspice-47: the matrix of a model (`matrix`), the gate on the
//! version of the oracle (`oracle`), the walker that runs a matrix against ngspice (`walker`), the text equal twins share so
//! that they are one compiled library (`shared_twin`), and the walk of a whole matrix in processes of its own
//! (`matrix_walk`), which tell what each case came to (`case_report`), and the set of cases
//! the gate walks in the place of a large matrix (`covering`, from what `twin_facts` reads of each case and
//! `library_devices` of the library).
//! The data a matrix reads lives under `tests/spice/<family>/<model>/` and is no test target.

pub mod case_report;
pub mod compile_keys;
pub mod covering;
pub mod deck;
pub mod exact_rows;
pub mod exceeded_limits;
pub mod generate;
pub mod harmonics;
pub mod library_devices;
pub mod matrix;
pub mod matrix_walk;
pub mod oracle;
pub mod recorded;
pub mod run;
pub mod shared_twin;
pub mod twin_facts;
pub mod twin_trace;
pub mod walker;
