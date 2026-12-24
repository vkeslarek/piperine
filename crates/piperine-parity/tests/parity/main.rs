//! The parity of the solver with ngspice: operating point, DC, AC, noise, transient, temperature, transfer function, pole-zero, sensitivity and periodic steady state, the print grid, the corpus guard, the twins of the fixtures with no model beside them, the deviation table and the bench's loaded library. Each former target is a module of this one.

mod ac;
mod bench_library;
mod corpus;
mod dc;
mod deviation;
mod fixture_twins;
mod fourier;
mod gradients;
mod grid;
mod last_instant;
mod noise;
mod op;
mod pss;
mod pz;
mod sensitivity;
mod sp;
mod spice;
mod temp;
mod tf;
mod tran;
