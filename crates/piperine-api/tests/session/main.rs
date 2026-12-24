//! The host library's session over MSL on disk: `Session::open` and its choice of the top, the compiler's refusals and one compile per design, whether a run is fused, which commit of a microstep wins, what an element an `out` port holds starts at, before-run bindings, `Probe` over elaborated MSL, `ApiProject` over packages on disk, what `print` can name beyond a node, a function of params where the solver reads a value once, and a user nature's tolerances, an operating-point variable named by path, an instance with a value input read, swept and named by the host, and the `impl` a call through a bound runs. Each former target is a module of this one.

mod aliases;
mod bindings;
mod bound_dispatch;
mod commit_order;
mod cosim;
mod generic_mcu;
mod deferred_where;
mod element_starts;
mod event_arguments;
mod fusion;
mod metadata;
mod natures;
mod option_unwrap;
mod operating_point_lets;
mod probes;
mod project;
mod session;
mod site_functions;
mod value_input_instances;
