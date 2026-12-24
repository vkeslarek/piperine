//! The host library's session over MSL on disk: `Session::open` and its choice of the top, the compiler's refusals and one compile per design, whether a run is fused, which commit of a microstep wins, what an element an `out` port holds starts at, what each form of carrier and type of value starts at under an `out` port, a `limit` that reads another or a small-signal source, before-run bindings, `Probe` over elaborated MSL, `ApiProject` over packages on disk, what `print` can name beyond a node, a function of params where the solver reads a value once, and a user nature's tolerances, an operating-point variable named by path, an instance with a value input read, swept and named by the host, the `impl` a call through a bound runs, the place of a compound assignment, and what a run computes with and without a printed value. The names of an or-pattern are run in `or_patterns`. A timer the host moves by a param, and one an element of an array moves, are run in `timer_params`. The corners of the library's waveforms are in `waveform_corners`. Each former target is a module of this one.

mod aliases;
mod bindings;
mod bound_dispatch;
mod commit_order;
mod compound_assignment;
mod cosim;
mod generic_mcu;
mod deferred_where;
mod element_starts;
mod event_arguments;
mod fusion;
mod limit_chains;
mod metadata;
mod natures;
mod observation;
mod option_unwrap;
mod or_patterns;
mod operating_point_lets;
mod port_starts;
mod probes;
mod project;
mod session;
mod site_functions;
mod timer_params;
mod value_input_instances;
mod waveform_corners;
