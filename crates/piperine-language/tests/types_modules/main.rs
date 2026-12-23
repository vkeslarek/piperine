//! The type checker over modules: the entry point and its determinism, params, nodes and placements, modules with a result, the analog structure forms, the run settings, reach through nested children, the subset boundary, the ports of an `extern "cosim"` module, the whole-model check and the buck example. Each former target is a module of this one.


mod alias;
mod bound_values;
mod buck;
mod entry_points;
mod extern_cosim;
mod implicit;
mod model;
mod modules;
mod nested_reach;
mod ports;
mod results;
mod structural_params;
mod structure;
mod subset;
