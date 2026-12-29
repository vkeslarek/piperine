//! Analog behavior run from MSL source: `ddt` (a `ddt` of a `ddt` included) and `ddx`, contributions under control flow, `delay`, `slew`, `limexp`, values read within one instant or by a reaction and the environment functions. Each former target is a module of this one.


mod assigned_derivative;
mod behavioral_sources;
mod bound_locals;
mod bound_params;
mod convolve;
mod decided_selectors;
mod delay;
mod element_assignment;
mod enum_payload;
mod derivative;
mod device_templates;
mod environment;
mod flow_inputs;
mod inner_solves;
mod last_accepted;
mod local_values;
mod multiplicity;
mod nested_derivative;
mod limited_exponential;
mod limited_linearization;
mod loop_exits;
mod noise_density;
mod operands;
mod partial;
mod reactions;
mod recorded_deviations;
mod self_heating_off;
mod slew;
mod steep_junction;
mod spice_temperature;
mod switch;
mod waveform_templates;
mod wraps;
