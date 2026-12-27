//! The elaborator over structure: the analog-structure forms, modules and placements, reach through nested children, generation, generic modules and instances, handles, templates, files read at elaboration, `extern "cosim"` modules, params that read one another, the forms the refusal table once held, the forms that are not lowered yet, and the buck example. Each former target is a module of this one.


mod alias;
mod anonymous;
mod bound_params;
mod buck_converter;
mod choices;
mod extern_cosim;
mod files;
mod generation;
mod generic_modules;
mod generics;
mod handles;
mod hoisted_bundle_ports;
mod instances;
mod nested_reach;
mod param_chains;
mod reach;
mod reference_arguments;
mod structure;
mod structure_choice;
mod structure_forms;
mod templates;
mod value_params;
mod refused_placements;
mod scaling;
