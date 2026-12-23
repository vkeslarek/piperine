//! The printer of `piperine-transpile` on hand-built IR: aggregate values, control flow, the derive functions, the names of generic instances and the number widths, printed, compiled with the runtime by `rustc` and run. The table file of a library, written and read back (`tables`). Each former target is a module of this one.

mod aggregates;
mod block_chunks;
mod control;
mod derive;
mod generics;
mod param_only;
mod number_widths;
mod probe;
mod site_inputs;
mod tables;
mod type_items;
