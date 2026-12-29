//! The parity of the SPICE model library with ngspice-47: one module for the scaffold, one for the gates and, from the
//! first model on, one module per family that walks its matrices.

mod bipolar;
mod bsim;
mod controlled;
mod covering;
mod diode;
mod family_matrix;
mod function_grid;
mod gates;
mod hisim;
mod host_operating_point;
mod jfet;
mod line;
mod matrix_walk;
mod mesfet;
mod mosfet;
mod multiplicity;
mod passive;
mod scaffold;
mod soi;
mod source;
mod switch;

#[test]
fn sm19_ac4_twin_b_family_runs_match_ngspice_tolerancecontract() {
    // SM-19 AC 4: every twin of the `B` family, its law a module over its controls, matches ngspice-47 under its contract,
    // `tc1`, `tc2`, `reciproctc`, `m` and `reciprocm` included
    let (cells, comparisons) = source::SourceMatrix::walk("behavioral");
    assert!(cells >= 1 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}
