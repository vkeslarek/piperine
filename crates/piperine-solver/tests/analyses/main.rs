//! The small-signal and periodic analyses over devices: the adjoint against direct sensitivities, the
//! noise report, periodic steady state, the cancel flag of a steady state and of an operating point, the pole-zero
//! device fault, the scattering solve that fails, sensitivity and its fallback, the flow of a term, where a sweep
//! point starts, the options of a run in each small-signal analysis. Each former target is a module of this one.

mod adjoint_dc;
mod adjoint_against_sensitivity;
mod flow_terms;
mod cancel;
mod noise_report;
mod operating_point_gradients;
mod pss;
mod pz_device_fault;
mod run_options;
mod scattering_fault;
mod sensitivity;
mod sensitivity_fallback;
mod sweep_start;
