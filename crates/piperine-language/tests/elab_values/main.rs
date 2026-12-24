//! The elaborator over values and constants: value code lowered to the IR, number widths, aggregates, control, the explicit model of unknowns, constants and params, the entry point and the run settings. Each former target is a module of this one.


mod aggregates;
mod closures;
mod const_arguments;
mod constants;
mod control;
mod diagnostics;
mod elaboration_values;
mod element_assignment;
mod entry_points;
mod evaluation;
mod explicit;
mod function_pointers;
mod implicit;
mod named_values;
mod number_widths;
mod operators;
mod options;
mod params;
mod recursion;
mod refusals;
mod value_forms;
mod values;
