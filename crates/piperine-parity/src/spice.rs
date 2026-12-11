//! The parity of the SPICE model library `std::spice` with ngspice-47: the matrix of a model (`matrix`), the gate on the
//! version of the oracle (`oracle`) and the walker that runs a matrix on both backends against ngspice (`walker`).
//! The data a matrix reads lives under `tests/spice/<family>/<model>/` and is no test target.

pub mod deck;
pub mod generate;
pub mod harmonics;
pub mod matrix;
pub mod oracle;
pub mod run;
pub mod twin_trace;
pub mod walker;
