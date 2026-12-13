//! The parity of the SPICE model library with ngspice-47: one module for the scaffold, one for the gates and, from the
//! first model on, one module per family that walks its matrices.

mod controlled;
mod diode;
mod function_grid;
mod gates;
mod mosfet;
mod bipolar;
mod line;
mod passive;
mod scaffold;
mod source;
