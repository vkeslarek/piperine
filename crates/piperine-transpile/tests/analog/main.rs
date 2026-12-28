//! The generated code of the analog forms, on hand-built IR compiled once with `rustc` and evaluated through the device ABI, and the written partials held to the dual numbers of the runtime: an `if` on a carrier in an `analog` block, the compiled functions, the analog operators, the linear-term rule, the analog structure forms and the `terms` function of a body. Each former target is a module of this one.

mod analog_if;
mod carrier_elements;
mod compiled_bodies;
mod compiled_functions;
mod limit_site;
mod operators;
mod option_unwrap;
mod param_partials;
mod partial_rules;
mod residue;
mod stimulus_site;
mod structure;
mod terms_function;
mod written_partials;
