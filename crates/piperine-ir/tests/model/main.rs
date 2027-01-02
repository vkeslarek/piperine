//! The model of `piperine-ir`: the storage, the node set, the handles and the body tables, `Ir::check`, the dependency sets, and the IR forms of each feature (aggregates, the external body of an `extern "cosim"` module, amendments, arrays of carriers, control, digital nodes, generics, number widths, analog operators, resolved nets, analog structure, the tangents of `ddx`), all on hand-built IRs, with `machine`, the reference evaluator of what a tangent is built from. Each former target is a module of this one.

mod aggregates;
mod amendments;
mod carrier_arrays;
mod check;
mod control;
mod dependencies;
mod external_body;
mod digital;
mod generics;
use piperine_ir_fixtures::machine;
mod model;
mod observables;
mod number_widths;
mod operators;
mod partials;
mod printed;
mod resolved;
mod shape;
mod structure;
mod tag_width;
mod tangent_orders;
mod tangent_pass;
mod tangent_powers;
mod tangent_programs;
mod tangents;
