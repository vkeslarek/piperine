//! Analog behavior run from MSL source: `ddt` and `ddx`, contributions under control flow, `delay`, `slew`, `limexp`, values read within one instant and the environment functions. Each former target is a module of this one.


mod convolve;
mod delay;
mod derivative;
mod environment;
mod flow_inputs;
mod limited_exponential;
mod noise_density;
mod partial;
mod slew;
mod spice_temperature;
mod switch;
mod wraps;
