//! The core of the simulated chip as a device, run by the digital engine as the solver runs it: its lifecycle, the timing of
//! its reaction `run`, and each peripheral on pads that a `CoreEcho` answers or a `PadLoop` ties together.

mod bench;
mod buses;
mod converters;
mod core_echo;
mod coverage;
mod gpio;
mod kernel;
mod lifecycle;
mod modulators;
mod styles;
mod timing;
mod wires;
