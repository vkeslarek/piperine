//! The MCU core as a device, run by the digital engine as the solver runs it: its lifecycle (create, the start of
//! each analysis, the stop) and the timing of its reaction `run` (when a call, a delay, a read, an output, a PWM
//! edge and a wake land, in ticks of the resolution).

mod adc_echo;
mod bench;
mod lifecycle;
mod timing;
