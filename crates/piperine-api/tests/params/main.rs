//! The session options and parameters of a run: the keys of `reltol`, `abstol`, `temp` and the rest, their reach into every analysis, the session parameters a design reads with `simparam`, the keys and faults of the noise request, and a param that an operand reads. Each former target is a module of this one.

mod noise;
mod operands;
mod option_reach;
mod options;
mod session_parameters;
