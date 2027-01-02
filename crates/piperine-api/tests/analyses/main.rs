//! `Session::run` and the tables it gives for each analysis. The buck converter held to its accuracy and timed against ngspice on its power stage is the on-demand target `buck_accuracy`.

mod analyses;
mod circuit_faults;
mod default_signals;
mod explicit_forms;
mod fast_mode;
mod float_widths;
mod flow_terms;
mod fourier;
mod fourier_runs;
mod ground;
mod initial_conditions;
mod mixed_analyses;
mod multiplicity;
mod printed_signals;
mod scattering;
mod small_signal;
mod term_outputs;
