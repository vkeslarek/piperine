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

/// The constants `std::spice::constants` handed to the prelude move no number: the matrices of the models that read
/// them (the temperature of the diode, the transistor, the capacitor and the inductor, the phase of the sources) still agree
/// with ngspice-47 under the one tolerance contract.
#[test]
fn sm21_ac3_parity_suite_runs_move_no_number_moves() {
    for (cells, comparisons) in [diode::DiodeMatrix::walk("currents"), bipolar::BipolarMatrix::walk("currents"), passive::PassiveMatrix::walk("capacitor"), passive::PassiveMatrix::walk("inductor"), source::SourceMatrix::walk("independent"), source::SourceMatrix::walk("waveform")] {
        assert!(cells >= 2 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
    }
}
