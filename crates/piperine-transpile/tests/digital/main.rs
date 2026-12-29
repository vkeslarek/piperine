//! Compiled digital and mixed bodies on the solver: the forms the IR amendments add, arrays of carriers, a design whose reactions sit in a body with no carrier, commit semantics, the buck slice in a circuit, the oscillator and the DPWM, the environment, the PID, reactions and drives called through the ABI, resolved nets, and the fused units of the bench cases (their kernels, and the units compiled and called). Each former target is a module of this one.

mod amended;
mod carrier_arrays;
mod carrierless;
mod closures;
mod digital_circuit;
mod dpwm;
mod environment;
mod fused_kernels;
mod fused_library;
mod fused_passes;
mod fused_places;
mod fused_reactions;
mod fused_units;
mod fused_source;
mod fused_tracked;
mod pid;
mod pin_bytes;
mod reaction;
mod resolve;
mod signal_where;
